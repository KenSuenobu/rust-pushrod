// Pushrod
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! # The connection to the running application
//!
//! A worker thread that talks to the devtools agent of the application **Run** started.  It never
//! touches the window: it takes [`Request`]s from it and posts [`LiveMessage`]s to it.
//!
//! ```mermaid
//! sequenceDiagram
//!   participant W as Window
//!   participant C as Worker (this module)
//!   participant A as Agent in the application
//!   C->>C: wait for target/chassis/devtools.json with the application's process ID
//!   C->>A: hello {token}
//!   C-->>W: Connected
//!   W->>C: Watch(true): the Live tab shows
//!   loop every POLL while the tab or the Performance panel shows
//!     C->>A: hello, tree, get_properties, stats
//!     C-->>W: Tree, Properties, Events: only what changed; Stats
//!   end
//!   W->>C: Select, Set, Pick, Overlay
//!   W->>C: Reload: the project was saved, or edited with Live
//!   C->>A: reload_form {path}, in each window
//!   C-->>W: Reloaded: the forms and the time it took, or why not
//! ```
//!
//! While neither the Live tab nor the Performance panel is showing, the worker asks the application for nothing, so an
//! application nobody inspects runs as if Chassis were not there.

use std::collections::{BTreeMap, VecDeque};
// storage-check: allow (the connection file is not part of a project)
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
#[cfg(not(target_os = "emscripten"))]
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use pushrod::engine::Sender;
use pushrod::event::{EventKind, EventTarget};
use pushrod::properties::Property;
use pushrod::registry::PropertyValue;
use serde_json::{Value, json};

use super::hot_reload::{LIVE_FILE, ReloadSource, Reloaded};
use super::protocol::{self, LiveWindow, Target, WindowStats};
use crate::build::restart::Restored;

/// The version of the agent's protocol this client speaks.
const PROTOCOL: u32 = 1;

/// The agent's connection file, in the Cargo target directory.
const CONNECTION_FILE: &str = "chassis/devtools.json";

/// The files Cargo keeps at the top of a target directory.
const TARGET_MARKERS: [&str; 2] = ["CACHEDIR.TAG", ".rustc_info.json"];

/// How often the worker looks for the connection file while the application starts.
const RETRY: Duration = Duration::from_millis(100);

/// How often the trees, the selected widget's properties, and its events are brought up to date
/// while the Live tab shows.
pub const POLL: Duration = Duration::from_millis(250);

/// The most events kept between two updates; older ones are dropped.
const MOST_EVENTS: usize = super::LOG_LINES;

/// The events the log follows: every kind but `PointerMoved` and `Tick`, which come many times a
/// second and would push the others out, and those that concern no single widget, such as engine
/// events.
const EVENTS: [EventKind; 33] = [
    EventKind::PointerEntered,
    EventKind::PointerExited,
    EventKind::PointerPressed,
    EventKind::PointerReleased,
    EventKind::Clicked,
    EventKind::Scrolled,
    EventKind::Touch,
    EventKind::KeyPressed,
    EventKind::KeyReleased,
    EventKind::TextEntered,
    EventKind::TextComposing,
    EventKind::PasteText,
    EventKind::PasteImage,
    EventKind::FocusGained,
    EventKind::FocusLost,
    EventKind::Activated,
    EventKind::Toggled,
    EventKind::ValueChanged,
    EventKind::SelectionChanged,
    EventKind::TextChanged,
    EventKind::EditingFinished,
    EventKind::UndoStepEnded,
    EventKind::AccessoryClicked,
    EventKind::Dropped,
    EventKind::Triggered,
    EventKind::ContextMenuRequested,
    EventKind::PropertyChanged,
    EventKind::ViewportChanged,
    EventKind::Shown,
    EventKind::Hidden,
    EventKind::Resized,
    EventKind::Moved,
    EventKind::Removed,
];

/// What the window asks of the running application.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// The Live tab shows (`true`), so keep it up to date; or it no longer does.
    Watch(bool),
    /// Follow this widget: outline it, and report its properties and events.  `None` follows
    /// nothing.
    Select(Option<Target>),
    /// Change a property of a widget.
    Set {
        /// The widget.
        target: Target,
        /// The property's name.
        name: String,
        /// The new value.
        value: PropertyValue,
    },
    /// Let the person pick a widget in the application, or stop.
    Pick(bool),
    /// The Performance panel shows (`true`), so report the frame statistics; or it no longer
    /// does.
    Measure(bool),
    /// Flash the application's repainted widgets, or stop.
    Overlay(bool),
    /// Swap a changed resource file's forms into the application's windows.  Of several waiting
    /// in a row, only the last is sent.
    Reload(ReloadSource),
    /// Ask every window of the application for a snapshot of its forms, window, focus, and field
    /// values, before a rebuild stops it.
    Snapshot,
    /// Give a snapshot ([`LiveEvent::Snapshot`]) to the rebuilt application's windows.
    Restore(Value),
}

/// What the worker tells the window.
#[derive(Debug, Clone, PartialEq)]
pub enum LiveEvent {
    /// The application's agent answered.
    Connected,
    /// The widget trees changed: every window's.
    Tree(Vec<LiveWindow>),
    /// The followed widget's properties changed.
    Properties(Target, Vec<Property>),
    /// The application answered a [`Request::Set`].
    Answered {
        /// The widget.
        target: Target,
        /// The property's name.
        name: String,
        /// Why it was refused; `None` when it was changed.
        refused: Option<String>,
    },
    /// The person picked a widget, or `None` after Escape.
    Picked(Option<Target>),
    /// The application can't let the person pick.  Holds the reason.
    PickRefused(String),
    /// Every window's statistics, with the frames drawn since the last report.
    Stats(Vec<WindowStats>),
    /// The application can't flash its repainted widgets.  Holds the reason.
    OverlayRefused(String),
    /// Events of the followed widget, oldest first.
    Events(Target, Vec<String>),
    /// The application answered a [`Request::Reload`]: what it reloaded, or why it did not.
    Reloaded(Result<Reloaded, String>),
    /// The application answered a [`Request::Snapshot`]: one snapshot for each window, or why it
    /// gave none.
    Snapshot(Result<Value, String>),
    /// The application answered a [`Request::Restore`]: what it put back, or why it did not.
    Restored(Result<Restored, String>),
    /// The connection ended.
    Closed,
}

/// A [`LiveEvent`] with the run it is about, so what a run that has ended still posted is not
/// taken for the next one's.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveMessage {
    /// The run, as [`Link::start`] was given it.
    pub session: u64,
    /// What happened.
    pub event: LiveEvent,
}

/// What reaches the worker.
#[derive(Debug)]
enum Message {
    /// A line from the agent.
    Line(String),
    /// The agent closed the connection.
    Closed,
    /// The window asks for something.
    Request(Request),
    /// The run ended: stop.
    Stop,
}

/// The window's end of the worker.  Dropping it does not stop the worker; [`Link::stop`] does.
#[derive(Debug, Clone)]
pub struct Link {
    /// Reaches the worker.
    messages: mpsc::Sender<Message>,
}

impl Link {
    /// Starts a worker that waits for the application's agent, then talks to it.
    ///
    /// # Arguments
    ///
    /// * `sender` - Posts to the window.
    /// * `session` - The run, which every [`LiveMessage`] repeats.
    /// * `program` - The application's program file; its agent writes the connection file in the
    ///   target directory around it.
    /// * `pid` - The application's process ID, which the connection file must name.
    ///
    /// # Returns
    ///
    /// The link.
    ///
    /// # Errors
    ///
    /// The operating system's error if the thread could not be started, or
    /// [`io::ErrorKind::NotFound`] when the program is in no Cargo target directory.
    pub fn start(sender: Sender, session: u64, program: &Path, pid: u32) -> io::Result<Self> {
        let file = connection_file(program).ok_or(io::ErrorKind::NotFound)?;
        let (messages, received) = mpsc::channel();
        let lines = messages.clone();

        std::thread::Builder::new()
            .name("chassis-live".to_string())
            .spawn(move || {
                let mut waiting = VecDeque::new();
                let post = Post { sender, session };

                if let Some(connection) = wait_for(&file, pid, &received, &mut waiting)
                    && let Ok(output) = open(&connection, lines)
                {
                    let mut worker =
                        Worker::new(post.clone(), received, waiting, output, connection);

                    worker.folder = file.parent().map(Path::to_path_buf).unwrap_or_default();
                    // Why it ended doesn't matter: the application is gone, or Chassis let go.
                    let _ = worker.run();
                    post.event(LiveEvent::Closed);
                }
            })?;

        Ok(Self { messages })
    }

    /// Asks something of the application.  Nothing happens once the worker has ended.
    ///
    /// # Arguments
    ///
    /// * `request` - What to ask.
    pub fn ask(&self, request: Request) {
        let _ = self.messages.send(Message::Request(request));
    }

    /// Ends the worker.
    pub fn stop(&self) {
        let _ = self.messages.send(Message::Stop);
    }
}

/// Posts to the window.
#[derive(Clone)]
struct Post {
    /// Posts events.
    sender: Sender,
    /// The run they are about.
    session: u64,
}

impl Post {
    /// Posts one event.
    fn event(&self, event: LiveEvent) {
        self.sender.post(
            EventTarget::ApplicationOnly,
            LiveMessage {
                session: self.session,
                event,
            },
        );
    }
}

/// Returns where the agent of a program writes its connection file.
///
/// # Arguments
///
/// * `program` - The program file.
///
/// # Returns
///
/// The path; `None` when no folder around the program is a Cargo target directory.
fn connection_file(program: &Path) -> Option<PathBuf> {
    program
        .ancestors()
        .skip(1)
        .find(|folder| {
            TARGET_MARKERS
                .iter()
                // storage-check: allow (Cargo's target directory of a running program is on disk)
                .any(|marker| folder.join(marker).is_file())
        })
        .map(|folder| folder.join(CONNECTION_FILE))
}

/// Waits until the application has written its connection file.  A file an earlier run left names
/// another process, and is passed over.
///
/// # Arguments
///
/// * `file` - The connection file.
/// * `pid` - The application's process ID.
/// * `messages` - What reaches the worker.
/// * `waiting` - Where the window's requests are kept meanwhile.
///
/// # Returns
///
/// The connection file's content; `None` once the run has ended.
fn wait_for(
    file: &Path,
    pid: u32,
    messages: &Receiver<Message>,
    waiting: &mut VecDeque<Message>,
) -> Option<Value> {
    loop {
        // storage-check: allow (the agent of the running program writes it to disk)
        let written = fs::read_to_string(file)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .filter(|connection| connection["pid"].as_u64() == Some(u64::from(pid)));

        if written.is_some() {
            return written;
        }

        match messages.recv_timeout(RETRY) {
            Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => return None,
            Ok(message) => waiting.push_back(message),
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

/// The two directions of a connection.
type Halves = (Box<dyn Read + Send>, Box<dyn Write + Send>);

/// Connects to the agent, and reads its lines on a thread of their own.
///
/// # Arguments
///
/// * `connection` - The connection file's content.
/// * `lines` - Where the lines go.
///
/// # Returns
///
/// Where requests are written.
///
/// # Errors
///
/// The I/O error of connecting, or of starting the thread.
fn open(connection: &Value, lines: mpsc::Sender<Message>) -> io::Result<Box<dyn Write + Send>> {
    let (input, output) = connect(connection)?;

    std::thread::Builder::new()
        .name("chassis-live-read".to_string())
        .spawn(move || {
            for line in BufReader::new(input).lines().map_while(Result::ok) {
                if lines.send(Message::Line(line)).is_err() {
                    return;
                }
            }

            let _ = lines.send(Message::Closed);
        })?;

    Ok(output)
}

/// A local socket shared by the thread that reads it and the thread that writes it.
#[cfg(not(target_os = "emscripten"))]
struct SharedStream(Arc<interprocess::local_socket::Stream>);

#[cfg(not(target_os = "emscripten"))]
impl Read for SharedStream {
    /// Reads from the connection.
    ///
    /// # Arguments
    ///
    /// * `buffer` - Where the bytes go.
    ///
    /// # Returns
    ///
    /// How many bytes were read; `0` at the end of the connection.
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        (&*self.0).read(buffer)
    }
}

#[cfg(not(target_os = "emscripten"))]
impl Write for SharedStream {
    /// Writes to the connection.
    ///
    /// # Arguments
    ///
    /// * `buffer` - The bytes to write.
    ///
    /// # Returns
    ///
    /// How many bytes were written.
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        (&*self.0).write(buffer)
    }

    /// Sends what was written.
    ///
    /// # Returns
    ///
    /// `Ok(())` once it is sent.
    fn flush(&mut self) -> io::Result<()> {
        (&*self.0).flush()
    }
}

/// Opens the socket a connection file names: a local socket, or TCP on this computer.
#[cfg(not(target_os = "emscripten"))]
fn connect(connection: &Value) -> io::Result<Halves> {
    use interprocess::local_socket::traits::Stream as _;
    use interprocess::local_socket::{
        GenericFilePath, GenericNamespaced, Stream, ToFsName, ToNsName,
    };

    if let Some(address) = connection["address"].as_str() {
        let address: std::net::SocketAddr = address.parse().map_err(io::Error::other)?;

        // The agent listens on this computer only; a file that says otherwise is not its own.
        if !address.ip().is_loopback() {
            return Err(io::ErrorKind::AddrNotAvailable.into());
        }

        let stream = std::net::TcpStream::connect(address)?;

        stream.set_nodelay(true)?;
        return Ok((Box::new(stream.try_clone()?), Box::new(stream)));
    }

    let name = connection["name"].as_str().unwrap_or_default();
    let name = if connection["namespaced"] == json!(true) {
        name.to_ns_name::<GenericNamespaced>()?
    } else {
        name.to_fs_name::<GenericFilePath>()?
    };
    // A shared stream reads and writes at once, from two threads.
    let stream = Arc::new(Stream::connect(name)?);

    Ok((
        Box::new(SharedStream(stream.clone())),
        Box::new(SharedStream(stream)),
    ))
}

/// A page has no sockets, and runs no application to connect to.
#[cfg(target_os = "emscripten")]
fn connect(_connection: &Value) -> io::Result<Halves> {
    Err(io::ErrorKind::Unsupported.into())
}

/// Why a request got no result.
enum Failure {
    /// The connection or the run ended.
    Ended,
    /// The agent refused it.
    Refused {
        /// The agent's error code.
        code: String,
        /// Its reason.
        message: String,
    },
}

impl From<io::Error> for Failure {
    /// Writing failed, so the application is gone.
    ///
    /// # Arguments
    ///
    /// * `_` - The error.
    ///
    /// # Returns
    ///
    /// [`Failure::Ended`].
    fn from(_: io::Error) -> Self {
        Failure::Ended
    }
}

/// The agent's code for a method it does not have.
const UNKNOWN_METHOD: &str = "unknown_method";

/// What the person is told when the application's Pushrod is older than picking.
const TOO_OLD: &str = "this application's Pushrod can't pick: update pushrod in its Cargo.toml";

/// What a refusal of `snapshot` or `restore` says when the application's Pushrod has neither.
/// The code of the refusal the worker makes itself when the application does not answer in time.
const TIMED_OUT: &str = "timed_out";

/// How long a rebuild waits for the running application's snapshot before it stops it anyway:
/// a hung handler or a breakpoint cannot answer.
const SNAPSHOT_WAIT: Duration = Duration::from_secs(5);

/// What a refusal of `snapshot` or `restore` says when the application's Pushrod has neither.
const NO_SNAPSHOT: &str =
    "the application's Pushrod has no fast restart: build it with a newer Pushrod";

/// What the person is told when the application's Pushrod is older than reloading forms.
const NO_RELOAD: &str =
    "this application's Pushrod can't reload forms: update pushrod in its Cargo.toml";

/// What the person is told when the application's Pushrod is older than the repaint overlay.
const NO_OVERLAY: &str =
    "this application's Pushrod can't flash repaints: update pushrod in its Cargo.toml";

/// Talks to the agent.
struct Worker {
    /// Posts to the window.
    post: Post,
    /// What reaches the worker.
    messages: Receiver<Message>,
    /// What arrived while a reply was awaited, to be handled next.
    waiting: VecDeque<Message>,
    /// Where requests are written.
    output: Box<dyn Write + Send>,
    /// The connection file's token.
    token: Value,
    /// The ID of the last request.
    request: u64,
    /// The Live tab shows.
    watching: bool,
    /// The Performance panel shows.
    measuring: bool,
    /// The repaint overlay is wanted.
    overlay: bool,
    /// The windows it is on in.
    overlaid: Vec<u64>,
    /// The number of each window's last frame reported.
    seen: BTreeMap<u64, u64>,
    /// The widget followed.
    selected: Option<Target>,
    /// The windows a pick is under way in.
    picking: Vec<u64>,
    /// The trees last posted.
    trees: Option<Vec<LiveWindow>>,
    /// The properties last posted.
    properties: Option<(Target, Vec<Property>)>,
    /// The followed widget's events, not posted yet.
    events: VecDeque<String>,
    /// The folder of the connection file, where a Live reload writes the edited file.
    folder: PathBuf,
    /// When a reply stops being awaited; `None` waits for as long as the application lives.
    deadline: Option<Instant>,
}

impl Worker {
    /// Creates the worker.
    fn new(
        post: Post,
        messages: Receiver<Message>,
        waiting: VecDeque<Message>,
        output: Box<dyn Write + Send>,
        connection: Value,
    ) -> Self {
        Self {
            post,
            messages,
            waiting,
            output,
            token: connection["token"].clone(),
            request: 0,
            watching: false,
            measuring: false,
            overlay: false,
            overlaid: Vec::new(),
            seen: BTreeMap::new(),
            selected: None,
            picking: Vec::new(),
            trees: None,
            properties: None,
            events: VecDeque::new(),
            folder: PathBuf::new(),
            deadline: None,
        }
    }

    /// Talks to the agent until the run ends.
    fn run(&mut self) -> Result<(), Failure> {
        self.windows()?;
        self.post.event(LiveEvent::Connected);

        let mut next = Instant::now();

        loop {
            let polling = self.watching || self.measuring;

            if polling && Instant::now() >= next {
                self.update()?;
                next = Instant::now() + POLL;
            }

            let message = match self.waiting.pop_front() {
                Some(message) => message,
                None if polling => {
                    let left = next.saturating_duration_since(Instant::now());

                    match self.messages.recv_timeout(left) {
                        Ok(message) => message,
                        Err(RecvTimeoutError::Timeout) => continue,
                        Err(RecvTimeoutError::Disconnected) => return Ok(()),
                    }
                }
                None => match self.messages.recv() {
                    Ok(message) => message,
                    Err(_) => return Ok(()),
                },
            };

            match message {
                Message::Closed | Message::Stop => return Ok(()),
                Message::Line(line) => self.line(&line)?,
                Message::Request(Request::Watch(on)) => {
                    self.watching = on;
                    self.trees = None;
                    self.follow()?;

                    if !on {
                        self.pick(false)?;
                    }

                    next = Instant::now();
                }
                Message::Request(Request::Measure(on)) => {
                    self.measuring = on;
                    // The panel starts empty: it takes every frame the application kept.
                    self.seen.clear();
                    self.trees = None;
                    next = Instant::now();
                }
                Message::Request(request) => self.request(request)?,
            }
        }
    }

    /// Sends a request and waits for its reply; what else arrives meanwhile waits its turn.
    ///
    /// # Arguments
    ///
    /// * `method` - The method.
    /// * `params` - Its parameters.
    ///
    /// # Returns
    ///
    /// The result.
    ///
    /// # Errors
    ///
    /// [`Failure::Refused`] when the agent refuses it, [`Failure::Ended`] when nobody answers.
    fn ask(&mut self, method: &str, params: Value) -> Result<Value, Failure> {
        self.request += 1;

        let request = json!({ "id": self.request, "method": method, "params": params });

        writeln!(self.output, "{request}")?;
        self.output.flush()?;

        loop {
            let next = match self.deadline {
                None => self.messages.recv().map_err(|_| Failure::Ended)?,
                Some(deadline) => match self
                    .messages
                    .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                {
                    Ok(message) => message,
                    Err(RecvTimeoutError::Timeout) => {
                        return Err(Failure::Refused {
                            code: TIMED_OUT.to_string(),
                            message: "the application did not answer in time".to_string(),
                        });
                    }
                    Err(RecvTimeoutError::Disconnected) => return Err(Failure::Ended),
                },
            };

            match next {
                Message::Closed | Message::Stop => return Err(Failure::Ended),
                Message::Line(line) => {
                    let Ok(mut reply) = serde_json::from_str::<Value>(&line) else {
                        continue;
                    };

                    if reply["id"].as_u64() != Some(self.request) {
                        self.waiting.push_back(Message::Line(line));
                    } else if reply["ok"] == json!(true) {
                        return Ok(reply["result"].take());
                    } else {
                        let text = |name: &str| {
                            reply["error"][name]
                                .as_str()
                                .unwrap_or_default()
                                .to_string()
                        };

                        return Err(Failure::Refused {
                            code: text("code"),
                            message: text("message"),
                        });
                    }
                }
                message => self.waiting.push_back(message),
            }
        }
    }

    /// Sends a request whose refusal changes nothing, such as one for a widget that has just been
    /// removed.
    ///
    /// # Errors
    ///
    /// [`Failure::Ended`] when nobody answers.
    fn try_ask(&mut self, method: &str, params: Value) -> Result<Option<Value>, Failure> {
        match self.ask(method, params) {
            Ok(result) => Ok(Some(result)),
            Err(Failure::Refused { .. }) => Ok(None),
            Err(ended) => Err(ended),
        }
    }

    /// Says hello, which lists the application's windows.
    fn windows(&mut self) -> Result<Vec<u64>, Failure> {
        let token = self.token.clone();
        let hello = self.ask("hello", json!({ "token": token, "protocol": PROTOCOL }))?;

        Ok(hello["windows"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .collect())
    }

    /// Reads the trees and the followed widget, and posts what changed.
    fn update(&mut self) -> Result<(), Failure> {
        let mut trees = Vec::new();
        let windows = self.windows()?;

        for &window in &windows {
            let tree = self.try_ask("tree", json!({ "window": window }))?;

            trees.extend(tree.as_ref().and_then(LiveWindow::read));
        }

        if self.trees.as_ref() != Some(&trees) {
            self.trees = Some(trees.clone());
            self.post.event(LiveEvent::Tree(trees));
        }

        if self.overlay {
            self.overlay_windows(&windows)?;
        }

        if self.measuring {
            self.read_stats(&windows)?;
        }

        if !self.watching {
            return Ok(());
        }

        self.read_selected()?;

        if let Some(target) = self.selected
            && !self.events.is_empty()
        {
            let events = std::mem::take(&mut self.events);

            self.post
                .event(LiveEvent::Events(target, Vec::from(events)));
        }

        Ok(())
    }

    /// Reads each window's statistics, and posts them.
    fn read_stats(&mut self, windows: &[u64]) -> Result<(), Failure> {
        let mut all = Vec::new();

        for &window in windows {
            let since = self.seen.get(&window).copied().unwrap_or(0);
            let read = self.try_ask("stats", json!({ "window": window, "since": since }))?;
            let Some(stats) = read.as_ref().and_then(WindowStats::read) else {
                continue;
            };

            if let Some(last) = stats.frames.iter().flatten().last() {
                self.seen.insert(window, last.number);
            }

            all.push(stats);
        }

        self.post.event(LiveEvent::Stats(all));
        Ok(())
    }

    /// Turns the repaint overlay on in the windows that don't have it yet.
    fn overlay_windows(&mut self, windows: &[u64]) -> Result<(), Failure> {
        for &window in windows {
            if self.overlaid.contains(&window) {
                continue;
            }

            match self.ask("repaint_overlay", json!({ "window": window })) {
                Ok(_) => self.overlaid.push(window),
                Err(Failure::Refused { code, .. }) if code == UNKNOWN_METHOD => {
                    self.overlay = false;
                    self.post
                        .event(LiveEvent::OverlayRefused(NO_OVERLAY.to_string()));
                    break;
                }
                // The window has just closed.
                Err(Failure::Refused { .. }) => {}
                Err(ended) => return Err(ended),
            }
        }

        Ok(())
    }

    /// Reads the followed widget's properties, and posts them if they changed.
    fn read_selected(&mut self) -> Result<(), Failure> {
        let Some(target) = self.selected else {
            return Ok(());
        };
        let read = self.try_ask(
            "get_properties",
            json!({ "window": target.window, "widget": target.widget }),
        )?;

        if let Some(read) = read {
            let now = (target, protocol::read_properties(&read));

            if self.properties.as_ref() != Some(&now) {
                self.post
                    .event(LiveEvent::Properties(target, now.1.clone()));
                self.properties = Some(now);
            }
        }

        Ok(())
    }

    /// Carries out one of the window's requests.
    fn request(&mut self, request: Request) -> Result<(), Failure> {
        match request {
            // Handled by `run`, which keeps the time of the next update.
            Request::Watch(_) | Request::Measure(_) => Ok(()),
            Request::Overlay(on) => {
                self.overlay = on;

                if on {
                    let windows = self.windows()?;

                    return self.overlay_windows(&windows);
                }

                for window in std::mem::take(&mut self.overlaid) {
                    self.try_ask(
                        "repaint_overlay",
                        json!({ "window": window, "enabled": false }),
                    )?;
                }

                Ok(())
            }
            Request::Select(selected) => {
                if let Some(old) = self.selected
                    && selected.is_none_or(|new| new.window != old.window)
                {
                    self.outline(old.window, None)?;
                }

                self.selected = selected;
                self.properties = None;
                self.events.clear();
                self.follow()?;
                self.read_selected()
            }
            Request::Set {
                target,
                name,
                value,
            } => {
                let answer = self.ask(
                    "set_property",
                    json!({
                        "window": target.window,
                        "widget": target.widget,
                        "name": name,
                        "value": protocol::write_value(&value),
                    }),
                );

                let refused = match answer {
                    Ok(_) => None,
                    Err(Failure::Refused { message, .. }) => Some(message),
                    Err(ended) => return Err(ended),
                };

                self.post.event(LiveEvent::Answered {
                    target,
                    name,
                    refused,
                });
                // The window shows what was typed: give it what the application made of it.
                self.properties = None;
                self.read_selected()
            }
            Request::Pick(on) => self.pick(on),
            Request::Reload(source) => {
                let source = self.latest(source);

                self.reload(source)
            }
            Request::Snapshot => self.snapshot(),
            Request::Restore(snapshot) => self.restore(&snapshot),
        }
    }

    /// Asks every window for a snapshot, and posts them, in the order of the windows.
    ///
    /// # Errors
    ///
    /// [`Failure::Ended`] when nobody answers.  A refusal is posted, not returned.
    fn snapshot(&mut self) -> Result<(), Failure> {
        self.deadline = Some(Instant::now() + SNAPSHOT_WAIT);

        let outcome = self.snapshots();

        self.deadline = None;

        match outcome {
            Ok(snapshots) => self
                .post
                .event(LiveEvent::Snapshot(Ok(Value::Array(snapshots)))),
            Err(Failure::Refused { code, message }) => {
                let reason = if code == UNKNOWN_METHOD {
                    NO_SNAPSHOT.to_string()
                } else {
                    message
                };

                self.post.event(LiveEvent::Snapshot(Err(reason)));
            }
            Err(ended) => return Err(ended),
        }

        Ok(())
    }

    /// Asks each window for its snapshot, within [`SNAPSHOT_WAIT`] in all.
    fn snapshots(&mut self) -> Result<Vec<Value>, Failure> {
        let mut snapshots = Vec::new();

        for window in self.windows()? {
            snapshots.push(self.ask("snapshot", json!({ "window": window }))?);
        }

        Ok(snapshots)
    }

    /// Gives each window the snapshot its number in the order of the windows had, and posts
    /// what they restored.  A window the last run did not have gets none.
    ///
    /// # Arguments
    ///
    /// * `snapshots` - The snapshots [`snapshot`](Worker::snapshot) posted.
    ///
    /// # Errors
    ///
    /// [`Failure::Ended`] when nobody answers.  A refusal is posted, not returned.
    fn restore(&mut self, snapshots: &Value) -> Result<(), Failure> {
        let windows = self.windows()?;
        let mut answers = Vec::new();

        for (window, snapshot) in windows
            .into_iter()
            .zip(snapshots.as_array().into_iter().flatten())
        {
            match self.ask("restore", json!({ "window": window, "snapshot": snapshot })) {
                Ok(answer) => answers.push(answer),
                Err(Failure::Refused { code, message }) => {
                    let reason = if code == UNKNOWN_METHOD {
                        NO_SNAPSHOT.to_string()
                    } else {
                        message
                    };

                    self.post.event(LiveEvent::Restored(Err(reason)));
                    return Ok(());
                }
                Err(ended) => return Err(ended),
            }
        }

        self.post
            .event(LiveEvent::Restored(Ok(Restored::of(&answers))));
        // The widgets changed: post the trees again.
        self.trees = None;
        Ok(())
    }

    /// Passes over the reloads waiting behind one, as the last has every change.
    ///
    /// # Arguments
    ///
    /// * `source` - The reload taken.
    ///
    /// # Returns
    ///
    /// The last of the reloads waiting in a row.
    fn latest(&mut self, mut source: ReloadSource) -> ReloadSource {
        while let Ok(message) = self.messages.try_recv() {
            match message {
                Message::Request(Request::Reload(next)) => source = next,
                other => {
                    self.waiting.push_back(other);
                    break;
                }
            }
        }

        source
    }

    /// Has every window of the application reload a resource file, and posts what it did.
    ///
    /// # Arguments
    ///
    /// * `source` - The file.
    ///
    /// # Errors
    ///
    /// [`Failure::Ended`] when nobody answers.  A refusal is posted, not returned.
    fn reload(&mut self, source: ReloadSource) -> Result<(), Failure> {
        let path = match source {
            ReloadSource::Saved(path) => path,
            ReloadSource::Edited(bytes) => {
                let path = self.folder.join(LIVE_FILE);

                // storage-check: allow (Cargo's target directory of the running program, not the project)
                if let Err(error) = fs::write(&path, bytes) {
                    self.post.event(LiveEvent::Reloaded(Err(format!(
                        "cannot write {}: {error}",
                        path.display()
                    ))));
                    return Ok(());
                }

                path
            }
        };
        let start = Instant::now();
        let mut forms = Vec::new();
        let mut refused = None;

        for window in self.windows()? {
            let params = json!({ "window": window, "path": path.to_string_lossy() });

            match self.ask("reload_form", params) {
                Ok(result) => forms.extend(
                    result["forms"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|form| form["form"].as_str())
                        .map(str::to_string),
                ),
                Err(Failure::Refused { code, message }) => {
                    let reason = if code == UNKNOWN_METHOD {
                        NO_RELOAD.to_string()
                    } else {
                        message
                    };

                    refused.get_or_insert(reason);
                }
                Err(ended) => return Err(ended),
            }
        }

        // A window without the file's forms refuses; only when every window did is it a failure.
        let outcome = if forms.is_empty() {
            Err(refused.unwrap_or_else(|| "no window is open".to_string()))
        } else {
            Ok(Reloaded {
                forms,
                elapsed: start.elapsed(),
            })
        };

        self.post.event(LiveEvent::Reloaded(outcome));
        // The widgets changed: post the trees again.
        self.trees = None;
        Ok(())
    }

    /// Outlines the followed widget and subscribes to its events, or does neither while the Live
    /// tab is not showing.
    fn follow(&mut self) -> Result<(), Failure> {
        let kinds: Vec<String> = EVENTS.iter().map(|kind| format!("{kind:?}")).collect();
        let following = self.watching && self.selected.is_some();
        let mut params = json!({ "enabled": following, "kinds": kinds });

        if let Some(target) = self.selected {
            params["window"] = json!(target.window);
            self.outline(target.window, self.watching.then_some(target.widget))?;
        }

        self.try_ask("subscribe_events", params).map(|_| ())
    }

    /// Outlines a widget of a window, or nothing.
    fn outline(&mut self, window: u64, widget: Option<u32>) -> Result<(), Failure> {
        self.try_ask("highlight", json!({ "window": window, "widget": widget }))
            .map(|_| ())
    }

    /// Starts a pick in every window, or ends the one under way.
    fn pick(&mut self, on: bool) -> Result<(), Failure> {
        if !on {
            for window in std::mem::take(&mut self.picking) {
                self.try_ask("pick", json!({ "window": window, "enabled": false }))?;
            }

            return self.follow();
        }

        for window in self.windows()? {
            match self.ask("pick", json!({ "window": window })) {
                Ok(_) => self.picking.push(window),
                Err(Failure::Refused { code, .. }) if code == UNKNOWN_METHOD => {
                    self.post.event(LiveEvent::PickRefused(TOO_OLD.to_string()));
                    return Ok(());
                }
                // The window has just closed.
                Err(Failure::Refused { .. }) => {}
                Err(ended) => return Err(ended),
            }
        }

        if self.picking.is_empty() {
            self.post
                .event(LiveEvent::PickRefused("no window is open".to_string()));
        }

        Ok(())
    }

    /// Reads a line that is no reply: an event, or what was picked.
    fn line(&mut self, line: &str) -> Result<(), Failure> {
        let Ok(line) = serde_json::from_str::<Value>(line) else {
            return Ok(());
        };
        let Some(window) = line["window"].as_u64() else {
            return Ok(());
        };

        if let Some(picked) = line.get("picked") {
            let picked = protocol::read_id(picked).map(|widget| Target { window, widget });

            self.picking.retain(|&other| other != window);
            self.pick(false)?;
            // The tree may not have the widget yet.
            self.update()?;
            self.post.event(LiveEvent::Picked(picked));
        } else if let Some(target) = self.selected
            && target.window == window
            && protocol::read_id(&line["widget"]) == Some(target.widget)
            && let Some(text) = line["debug"].as_str()
        {
            if self.events.len() == MOST_EVENTS {
                self.events.pop_front();
            }

            self.events.push_back(text.to_string());
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_connection_file_is_in_the_target_directory_around_the_program() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("target");
        let program = target.join("debug/contacts");

        // storage-check: allow (a stand-in for a target directory)
        fs::create_dir_all(target.join("debug")).unwrap();
        assert_eq!(connection_file(&program), None);

        // storage-check: allow (a stand-in for a target directory)
        fs::write(target.join("CACHEDIR.TAG"), "").unwrap();
        assert_eq!(
            connection_file(&program),
            Some(target.join("chassis/devtools.json"))
        );
    }

    #[test]
    fn the_file_of_another_run_is_passed_over_until_the_run_ends() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("devtools.json");
        let (sender, messages) = mpsc::channel();
        let mut waiting = VecDeque::new();

        // storage-check: allow (a stand-in for a target directory)
        fs::write(&file, r#"{"pid": 7}"#).unwrap();
        assert!(wait_for(&file, 7, &messages, &mut waiting).is_some());

        sender.send(Message::Request(Request::Watch(true))).unwrap();
        sender.send(Message::Stop).unwrap();
        assert!(wait_for(&file, 8, &messages, &mut waiting).is_none());
        assert_eq!(waiting.len(), 1, "the window's requests are kept");
    }

    #[cfg(not(target_os = "emscripten"))]
    #[test]
    fn only_this_computer_is_connected_to() {
        let error = connect(&json!({ "address": "192.0.2.1:9" })).err().unwrap();

        assert_eq!(error.kind(), io::ErrorKind::AddrNotAvailable);
        assert!(connect(&json!({ "address": "nonsense" })).is_err());
        assert!(connect(&json!({})).is_err());
    }

    #[test]
    fn the_log_leaves_out_the_events_that_never_stop() {
        assert!(!EVENTS.contains(&EventKind::PointerMoved));
        assert!(!EVENTS.contains(&EventKind::Tick));
        assert!(EVENTS.contains(&EventKind::Clicked));
    }
}
