// Devtools Agent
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

//! # The devtools agent
//!
//! **Development only.**  The agent lets a tool on the same computer, such as Chassis, look into
//! the running application: its widget tree, its widgets' properties, its events, and its frame
//! statistics.  It can also change a property, outline a widget, and swap a changed form into
//! the window.
//!
//! The module exists only with the `devtools` feature **and** in a build with debug assertions
//! (`cargo build`).  A release build has none of this code, whether the feature is on or not, so
//! call [`start`] under `#[cfg(debug_assertions)]`:
//!
//! ```rust,no_run
//! // Cargo.toml: pushrod = { version = "1", features = ["devtools"] }
//!
//! // First thing in `main`:
//! #[cfg(debug_assertions)]
//! pushrod::devtools::start();
//!
//! // Then build the engine and run it as usual.
//! ```
//!
//! # How a tool connects
//!
//! [`start`] opens a local socket (a Unix domain socket, or a named pipe on Windows; TCP on
//! `127.0.0.1` when neither can be made) and writes `target/chassis/devtools.json`, in the Cargo
//! target directory the program was built in:
//!
//! ```json
//! {
//!   "protocol": 1,
//!   "pid": 4242,
//!   "transport": "local_socket",
//!   "name": "pushrod-devtools-4242.sock",
//!   "namespaced": true,
//!   "token": "5f1c…"
//! }
//! ```
//!
//! With `"transport": "tcp"` the file has `"address": "127.0.0.1:<port>"` instead of `name` and
//! `namespaced`.  Nothing listens on the network.  The token is random, new each run, and the
//! file is readable only by its owner where the system allows that.
//!
//! # Messages
//!
//! Each message is one JSON object on one line.  A request names a `method`, and may carry an
//! `id` (repeated in the reply) and `params`:
//!
//! ```json
//! {"id": 1, "method": "hello", "params": {"token": "5f1c…", "protocol": 1}}
//! {"id": 1, "ok": true, "result": {"protocol": 1, "pushrod": "1.2.2", "pid": 4242, "windows": [1]}}
//! {"id": 2, "method": "set_property", "params": {"widget": 3, "name": "text", "value": "Save"}}
//! {"id": 2, "ok": true, "result": {"widget": 3, "name": "text", "changed": true}}
//! {"id": 3, "method": "tree", "params": {"window": 9}}
//! {"id": 3, "ok": false, "error": {"code": "unknown_window", "message": "no window has ID 9"}}
//! ```
//!
//! | Method | Parameters | Result |
//! | --- | --- | --- |
//! | `hello` | `token`, `protocol` (optional) | `protocol`, `pushrod`, `pid`, `windows` |
//! | `tree` | | `window`, `focused`, `widgets`: each with `id`, `parent`, `children`, `type`, `name`, `bounds`, `origin`, `flags` |
//! | `get_properties` | `widget` | `widget`, `properties`: each with `name`, `kind`, `value` |
//! | `set_property` | `widget`, `name`, `value` | `widget`, `name`, `changed` |
//! | `subscribe_events` | `enabled` (optional), `kinds` (optional) | `subscribed`, `kinds` |
//! | `stats` | `since` (optional) | `window`, `widgets`, `frames`, `frame_time_us`, `average_frame_time_us`, `longest_frame_time_us`, `invalidations`, `texture_count`, `texture_bytes`, `texture_budget`, `recent` |
//! | `highlight` | `widget` (or `null`) | `highlighted` |
//! | `pick` | `enabled` (optional) | `picking` |
//! | `repaint_overlay` | `enabled` (optional) | `enabled` |
//! | `reload_form` | `bytes` (base64) or `path`, `form` (optional) | `forms`: each with `form`, `kept`, `added`, `removed`, `unbound_events` |
//! | `snapshot` | | `forms`, `window` (`x`, `y`, `w`, `h`, `maximized`, `display`), `focus` (`form`, `name`), `values`: each with `form`, `name`, `property`, `value` |
//! | `restore` | `snapshot`: what `snapshot` answered | `forms`, `window`, `focus`, `values`: what was restored |
//!
//! Every method but `hello` takes an optional `window`, the ID of one of the `windows` that
//! `hello` lists; without it the request goes to the first window.  A request before a `hello`
//! with the right token is refused with `unauthorized`.  The other error codes are
//! `invalid_request`, `unknown_method`, `unsupported_version`, `unknown_window`,
//! `unknown_widget`, `invalid_property`, and `reload_failed`.
//!
//! After `subscribe_events`, the agent also sends a line for each event of the engine's event
//! stream, in every window (only the kinds listed in `kinds`, when given):
//!
//! ```json
//! {"event": "Clicked", "window": 1, "widget": 3, "debug": "Clicked { id: 3, … }"}
//! ```
//!
//! After `pick`, the pointer belongs to the client: the `Widget` under it is outlined, and the
//! press that picks one never reaches the application.  The agent then sends one line and stops
//! picking; `picked` is `null` when Escape was pressed instead:
//!
//! ```json
//! {"picked": 3, "window": 1}
//! ```
//!
//! `recent` lists the window's last frames (at most 600) after the frame numbered `since`: each
//! with `frame`, `age_ms`, `time_us`, the IDs of the `invalidated` `Widget`s it painted (those
//! that asked to be repainted), and `repainted`, how many it painted with those that share a
//! texture with them.  `repaint_overlay` makes every invalidated `Widget` flash with a dithered
//! outline for 250 ms, until it is turned off or the client that turned it on goes away.
//!
//! `reload_form` swaps a changed form file into the window, as `Engine::reload_form` does: a
//! `Widget` the new file still has stays, with what the user typed into it, and only what the
//! file changed is applied.  The file comes as `bytes`, in base64, or as `path`, a file the
//! application reads; a request line holds at most 1 MiB, so a larger file needs `path`.  With
//! `form`, that one form is reloaded; without it, every form loaded in the window that the file
//! has.  The reply lists, for each form, the `Widget`s `kept`, `added`, and `removed` (each
//! with `id` and `name`), and the `unbound_events` of added `Widget`s that no callback is
//! registered for (each with `widget`, `name`, and `event`).  A file that cannot be loaded is
//! refused with `reload_failed`, and the window is unchanged.
//!
//! # Threads
//!
//! The socket threads read requests and write replies; they never touch a `Widget`.  Each
//! request waits in a queue until the engine of its window takes it, between two frames, on the
//! UI thread:
//!
//! ```mermaid
//! sequenceDiagram
//!   participant C as Client (Chassis)
//!   participant A as Agent (socket threads)
//!   participant E as Engine (UI thread)
//!   C->>A: hello {token}
//!   A-->>C: protocol, windows
//!   C->>A: tree
//!   A->>E: queue the request, wake the loop
//!   E-->>A: widget tree (between frames)
//!   A-->>C: tree reply
//! ```

mod inspect;
mod pick;
mod protocol;
mod reload;
mod snapshot;
mod transport;

use crate::backend::Waker;
use crate::cache::{FramePaint, WidgetCache};
use crate::event::Event;
use crate::input::InputEvent;
use crate::window::WindowId;
use inspect::FrameTimes;
use pick::Picker;
use protocol::{Call, Failure};
pub(crate) use reload::Reload;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak, mpsc};
use std::time::Duration;

/// The agent of this process, once [`start`] has run; `None` inside when it could not start.
static AGENT: OnceLock<Option<Arc<Agent>>> = OnceLock::new();

/// Starts the devtools agent, so a tool on the same computer can inspect this application.
///
/// Call it once, early in `main`, before the engine runs, and only in a development build: see
/// the [module documentation](self) for the `#[cfg(debug_assertions)]` to put on the call, and
/// for how a tool finds and talks to the agent.  The agent then serves every window of the
/// process until it exits.  Calling it again does nothing.
///
/// If the socket or `target/chassis/devtools.json` cannot be made, the application runs without
/// the agent, and a warning is logged through the [`log`] crate.
///
/// # Examples
///
/// ```rust,no_run
/// #[cfg(debug_assertions)]
/// pushrod::devtools::start();
/// ```
pub fn start() {
    AGENT.get_or_init(|| match transport::listen() {
        Ok((agent, file)) => {
            log::info!(
                "devtools agent started (development only): {}",
                file.display()
            );
            Some(agent)
        }
        Err(error) => {
            log::warn!("the devtools agent did not start: {error}");
            None
        }
    });
}

/// Returns the running agent.
///
/// # Returns
///
/// The agent, or `None` if [`start`] has not run or could not start it.
fn agent() -> Option<&'static Arc<Agent>> {
    AGENT.get().and_then(Option::as_ref)
}

/// Tells the subscribed clients of an event of the engine's event stream.  Costs one atomic
/// read while nobody is subscribed.
///
/// # Arguments
///
/// * `window` - The window the event happened in.
/// * `event` - The event.
pub(crate) fn observe(window: WindowId, event: &Event) {
    if let Some(agent) = agent() {
        agent.publish(window.number(), event);
    }
}

/// Locks a mutex, going on with the data if another thread panicked while holding it: the agent
/// must not take the application down.
///
/// # Arguments
///
/// * `mutex` - The mutex.
///
/// # Returns
///
/// The guard.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One connected tool.
struct Client {
    /// The lines waiting to be written to the client, by its writer thread.
    out: mpsc::Sender<String>,
    /// The events the client subscribed to: `None` for none, an empty list for every kind, or
    /// the names of the kinds it wants.
    kinds: Mutex<Option<Vec<String>>>,
}

impl Client {
    /// Creates a client.
    ///
    /// # Arguments
    ///
    /// * `out` - Where its lines go.
    ///
    /// # Returns
    ///
    /// The client, subscribed to nothing.
    fn new(out: mpsc::Sender<String>) -> Self {
        Self {
            out,
            kinds: Mutex::new(None),
        }
    }

    /// Queues a line for the client.  A client that has gone is ignored.
    ///
    /// # Arguments
    ///
    /// * `line` - The line, without a line feed.
    fn send(&self, line: String) {
        let _ = self.out.send(line);
    }

    /// Returns whether the client subscribed to an event kind.
    ///
    /// # Arguments
    ///
    /// * `kind` - The kind's name.
    ///
    /// # Returns
    ///
    /// `true` if the client wants events of that kind.
    fn wants(&self, kind: &str) -> bool {
        match locked(&self.kinds).as_ref() {
            None => false,
            Some(kinds) => kinds.is_empty() || kinds.iter().any(|wanted| wanted == kind),
        }
    }
}

/// A request waiting for the UI thread.
struct Request {
    /// Who asked, and gets the reply.
    client: Arc<Client>,
    /// The request.
    call: Call,
    /// The number of the window whose engine answers it.
    window: u64,
}

/// A window whose engine answers requests.
struct AttachedWindow {
    /// The window's number.
    id: u64,
    /// Wakes the window's run loop while it waits for input.
    waker: Option<Waker>,
}

/// What the socket threads and the UI threads share.
pub(crate) struct Agent {
    /// The token a client must give in `hello`.
    token: String,
    /// The windows whose engines answer requests, first attached first.
    windows: Mutex<Vec<AttachedWindow>>,
    /// The requests waiting for the UI thread, in order.
    requests: Mutex<Vec<Request>>,
    /// The connected clients.
    clients: Mutex<Vec<Arc<Client>>>,
    /// How many clients subscribed to events, so an event costs nothing when none did.
    subscribers: AtomicUsize,
}

impl Agent {
    /// Creates an agent with no windows and no clients.
    ///
    /// # Arguments
    ///
    /// * `token` - The token a client must give.
    ///
    /// # Returns
    ///
    /// The agent.
    fn new(token: String) -> Self {
        Self {
            token,
            windows: Mutex::new(Vec::new()),
            requests: Mutex::new(Vec::new()),
            clients: Mutex::new(Vec::new()),
            subscribers: AtomicUsize::new(0),
        }
    }

    /// Answers `hello`: checks the protocol version and the token.
    ///
    /// # Arguments
    ///
    /// * `params` - The request's parameters: `token`, and optionally `protocol`.
    ///
    /// # Returns
    ///
    /// `{"protocol":…,"pushrod":…,"pid":…,"windows":[…]}`.
    ///
    /// # Errors
    ///
    /// [`UNSUPPORTED_VERSION`](protocol::UNSUPPORTED_VERSION) if the client speaks another
    /// version, and [`UNAUTHORIZED`](protocol::UNAUTHORIZED) if the token is missing or wrong.
    fn greet(&self, params: &Value) -> Result<Value, Failure> {
        if let Some(version) = params.get("protocol")
            && version.as_u64() != Some(protocol::PROTOCOL_VERSION)
        {
            return Err(Failure::new(
                protocol::UNSUPPORTED_VERSION,
                format!(
                    "this agent speaks protocol {}, not {version}",
                    protocol::PROTOCOL_VERSION
                ),
            ));
        }

        let given = params.get("token").and_then(Value::as_str).unwrap_or("");

        if !same_token(given, &self.token) {
            return Err(Failure::new(
                protocol::UNAUTHORIZED,
                "the token is missing or wrong",
            ));
        }

        let windows: Vec<u64> = locked(&self.windows).iter().map(|w| w.id).collect();

        Ok(json!({
            "protocol": protocol::PROTOCOL_VERSION,
            "pushrod": env!("CARGO_PKG_VERSION"),
            "pid": std::process::id(),
            "windows": windows,
        }))
    }

    /// Queues a request for the engine of its window, and wakes that engine.  Called by a socket
    /// thread; a request for a window that does not exist is refused at once.
    ///
    /// # Arguments
    ///
    /// * `client` - Who asked.
    /// * `call` - The request.
    fn submit(&self, client: &Arc<Client>, call: Call) {
        let asked = match protocol::window_param(&call.params) {
            Ok(asked) => asked,
            Err(failure) => return client.send(protocol::reply(&call.id, Err(failure))),
        };
        // Held until the request is queued, so a window that closes meanwhile still refuses it.
        let windows = locked(&self.windows);
        let target = match asked {
            Some(id) => windows.iter().find(|window| window.id == id),
            None => windows.first(),
        };
        let Some(target) = target else {
            let message = match asked {
                Some(id) => format!("no window has ID {id}"),
                None => "no window is open yet".to_string(),
            };

            return client.send(protocol::reply(
                &call.id,
                Err(Failure::new(protocol::UNKNOWN_WINDOW, message)),
            ));
        };
        let waker = target.waker.clone();

        locked(&self.requests).push(Request {
            client: client.clone(),
            call,
            window: target.id,
        });
        drop(windows);

        if let Some(waker) = waker {
            waker();
        }
    }

    /// Takes the requests waiting for a window.  Called by the window's UI thread.
    ///
    /// # Arguments
    ///
    /// * `window` - The window's number.
    ///
    /// # Returns
    ///
    /// The requests, in the order they arrived.
    fn take(&self, window: u64) -> Vec<Request> {
        let mut requests = locked(&self.requests);

        if !requests.iter().any(|request| request.window == window) {
            return Vec::new();
        }

        let (taken, kept) = std::mem::take(&mut *requests)
            .into_iter()
            .partition(|request| request.window == window);

        *requests = kept;
        taken
    }

    /// Adds a window, or gives a window that is already attached a new waker.
    ///
    /// # Arguments
    ///
    /// * `id` - The window's number.
    /// * `waker` - Wakes the window's run loop, if its backend can be woken.
    fn attach(&self, id: u64, waker: Option<Waker>) {
        let mut windows = locked(&self.windows);

        match windows.iter_mut().find(|window| window.id == id) {
            Some(window) => window.waker = waker,
            None => windows.push(AttachedWindow { id, waker }),
        }
    }

    /// Removes a window whose engine is gone, and refuses the requests still waiting for it.
    ///
    /// # Arguments
    ///
    /// * `id` - The window's number.
    fn detach(&self, id: u64) {
        let mut windows = locked(&self.windows);

        windows.retain(|window| window.id != id);

        let orphans = self.take(id);

        drop(windows);

        for request in orphans {
            request.client.send(protocol::reply(
                &request.call.id,
                Err(Failure::new(
                    protocol::UNKNOWN_WINDOW,
                    format!("window {id} closed"),
                )),
            ));
        }
    }

    /// Adds a connected client.
    ///
    /// # Arguments
    ///
    /// * `client` - The client.
    fn add_client(&self, client: &Arc<Client>) {
        locked(&self.clients).push(client.clone());
    }

    /// Removes a client that disconnected.
    ///
    /// # Arguments
    ///
    /// * `client` - The client.
    fn remove_client(&self, client: &Arc<Client>) {
        let mut clients = locked(&self.clients);

        clients.retain(|other| !Arc::ptr_eq(other, client));
        self.count_subscribers(&clients);
    }

    /// Answers `subscribe_events`: starts or stops sending a client the engine's events.
    ///
    /// # Arguments
    ///
    /// * `client` - Who asked.
    /// * `params` - The request's parameters: `enabled` (`true` unless given), and `kinds`, the
    ///   names of the event kinds wanted (every kind unless given).
    ///
    /// # Returns
    ///
    /// `{"subscribed":…,"kinds":[…]}`.
    ///
    /// # Errors
    ///
    /// [`INVALID_REQUEST`](protocol::INVALID_REQUEST) if `enabled` is not a boolean or `kinds`
    /// is not a list of strings.
    fn subscribe(&self, client: &Client, params: &Value) -> Result<Value, Failure> {
        let invalid = |message: &str| Failure::new(protocol::INVALID_REQUEST, message);
        let enabled = match params.get("enabled") {
            None | Some(Value::Null) => true,
            Some(enabled) => enabled
                .as_bool()
                .ok_or_else(|| invalid("enabled is true or false"))?,
        };
        let kinds = match params.get("kinds") {
            None | Some(Value::Null) => Vec::new(),
            Some(kinds) => kinds
                .as_array()
                .and_then(|kinds| {
                    kinds
                        .iter()
                        .map(|kind| kind.as_str().map(str::to_string))
                        .collect::<Option<Vec<String>>>()
                })
                .ok_or_else(|| invalid("kinds is a list of event kind names"))?,
        };
        let clients = locked(&self.clients);

        *locked(&client.kinds) = enabled.then(|| kinds.clone());
        self.count_subscribers(&clients);

        Ok(json!({ "subscribed": enabled, "kinds": kinds }))
    }

    /// Counts the subscribed clients again.
    ///
    /// # Arguments
    ///
    /// * `clients` - The connected clients, locked so the count matches the list.
    fn count_subscribers(&self, clients: &[Arc<Client>]) {
        let count = clients
            .iter()
            .filter(|client| locked(&client.kinds).is_some())
            .count();

        self.subscribers.store(count, Ordering::Release);
    }

    /// Sends an event to the clients that subscribed to its kind.
    ///
    /// # Arguments
    ///
    /// * `window` - The number of the window the event happened in.
    /// * `event` - The event.
    fn publish(&self, window: u64, event: &Event) {
        if self.subscribers.load(Ordering::Acquire) == 0 {
            return;
        }

        let kind = protocol::event_kind(event);
        let wanting: Vec<Arc<Client>> = locked(&self.clients)
            .iter()
            .filter(|client| client.wants(&kind))
            .cloned()
            .collect();

        if wanting.is_empty() {
            return;
        }

        let line = protocol::event_line(window, event);

        for client in wanting {
            client.send(line.clone());
        }
    }
}

/// Compares a given token with the agent's, in time that does not depend on where they differ.
///
/// # Arguments
///
/// * `given` - The token the client gave.
/// * `token` - The agent's token.
///
/// # Returns
///
/// `true` if they are the same and not empty.
fn same_token(given: &str, token: &str) -> bool {
    if token.is_empty() || given.len() != token.len() {
        return false;
    }

    given
        .bytes()
        .zip(token.bytes())
        .fold(0, |differences, (a, b)| differences | (a ^ b))
        == 0
}

/// An engine's side of the agent: which window it is, and how long its frames take.
#[derive(Default)]
pub(crate) struct Link {
    /// The window's number, once the engine has a backend.
    window: Option<u64>,
    /// Wakes the engine's run loop, if its backend can be woken.
    waker: Option<Waker>,
    /// Whether the agent knows this window.
    registered: bool,
    /// The drawing times of the window's frames.
    frames: FrameTimes,
    /// The client picking a `Widget` in the window, if one is.
    picker: Picker,
    /// The client that turned the repaint overlay on.  Weak, so the overlay goes when the client
    /// disconnects.
    overlay: Option<Weak<Client>>,
    /// The requests taken from the agent and not answered yet: those behind a `reload_form`
    /// the engine is answering.
    waiting: VecDeque<Request>,
}

impl Link {
    /// Notes the engine's window and waker, when its run loop starts.
    ///
    /// # Arguments
    ///
    /// * `window` - The engine's window.
    /// * `waker` - Wakes the run loop, if the backend can be woken.
    pub(crate) fn attach(&mut self, window: WindowId, waker: Option<Waker>) {
        self.window = Some(window.number());
        self.waker = waker;
        self.registered = false;
        self.register();
    }

    /// Tells the agent of this window, once the agent runs and the window is known.
    ///
    /// # Returns
    ///
    /// The agent and the window's number, or `None` while there is no agent or no window.
    fn register(&mut self) -> Option<(&'static Arc<Agent>, u64)> {
        let agent = agent()?;
        let window = self.window?;

        if !self.registered {
            agent.attach(window, self.waker.clone());
            self.registered = true;
        }

        Some((agent, window))
    }

    /// Answers the requests waiting for this window.  The engine calls it between frames, on the
    /// UI thread, before it draws: a changed property is painted in the frame that follows.
    ///
    /// A `reload_form`, `snapshot`, or `restore` needs the whole engine, not only its widget tree: answering stops there,
    /// and goes on, in order, when the engine calls again after it answered the reload.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widget tree.
    ///
    /// # Returns
    ///
    /// A `reload_form` request for the engine to answer before it calls again, or `None` once
    /// every request is answered.
    pub(crate) fn serve(&mut self, cache: &mut WidgetCache) -> Option<Reload> {
        let (agent, window) = self.register()?;

        self.serve_with(agent, window, cache)
    }

    /// Answers the requests an agent holds for a window.
    ///
    /// # Arguments
    ///
    /// * `agent` - The agent.
    /// * `window` - The window's number.
    /// * `cache` - The window's widget tree.
    ///
    /// # Returns
    ///
    /// The next `reload_form` request, as [`serve`](Link::serve) describes.
    fn serve_with(
        &mut self,
        agent: &Agent,
        window: u64,
        cache: &mut WidgetCache,
    ) -> Option<Reload> {
        if self
            .overlay
            .as_ref()
            .is_some_and(|client| client.strong_count() == 0)
        {
            self.overlay = None;
            cache.set_devtools_overlay(false);
        }

        self.waiting.extend(agent.take(window));

        while let Some(request) = self.waiting.pop_front() {
            let Call { id, method, params } = &request.call;

            if matches!(method.as_str(), "reload_form" | "snapshot" | "restore") {
                return Some(Reload::new(
                    request.client.clone(),
                    id.clone(),
                    method.clone(),
                    params.clone(),
                ));
            }

            let outcome = match method.as_str() {
                "tree" => Ok(inspect::tree(cache, window)),
                "get_properties" => inspect::get_properties(cache, params),
                "set_property" => inspect::set_property(cache, params),
                "subscribe_events" => agent.subscribe(&request.client, params),
                "stats" => Ok(inspect::stats(cache, &self.frames, window, params)),
                "repaint_overlay" => self.repaint_overlay(&request.client, params, cache),
                "highlight" => inspect::highlight(cache, params),
                "pick" => self.picker.request(&request.client, params, cache),
                other => Err(Failure::new(
                    protocol::UNKNOWN_METHOD,
                    format!("there is no method {other}"),
                )),
            };

            request.client.send(protocol::reply(id, outcome));
        }

        None
    }

    /// Answers `repaint_overlay`: turns the flashing outlines of repainted `Widget`s on or off.
    ///
    /// # Arguments
    ///
    /// * `client` - Who asked.
    /// * `params` - The request's parameters: `enabled` (`true` unless given).
    /// * `cache` - The window's widget tree.
    ///
    /// # Returns
    ///
    /// `{"enabled":…}`.
    ///
    /// # Errors
    ///
    /// [`INVALID_REQUEST`](protocol::INVALID_REQUEST) if `enabled` is not a boolean.
    fn repaint_overlay(
        &mut self,
        client: &Arc<Client>,
        params: &Value,
        cache: &mut WidgetCache,
    ) -> Result<Value, Failure> {
        let enabled = match params.get("enabled") {
            None | Some(Value::Null) => true,
            Some(enabled) => enabled.as_bool().ok_or_else(|| {
                Failure::new(protocol::INVALID_REQUEST, "enabled is true or false")
            })?,
        };

        self.overlay = enabled.then(|| Arc::downgrade(client));
        cache.set_devtools_overlay(enabled);

        Ok(json!({ "enabled": enabled }))
    }

    /// Gives an input event to the client picking a `Widget`, if one is.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widget tree.
    /// * `event` - The event.
    ///
    /// # Returns
    ///
    /// `true` if the event was the client's, so the application must not see it.
    pub(crate) fn pick_input(&mut self, cache: &mut WidgetCache, event: &InputEvent) -> bool {
        self.window
            .is_some_and(|window| self.picker.input(cache, window, event))
    }

    /// Adds a drawn frame to the window's statistics.
    ///
    /// # Arguments
    ///
    /// * `elapsed` - How long the frame took to paint and present.
    /// * `paint` - What it painted.
    pub(crate) fn frame_drawn(&mut self, elapsed: Duration, paint: FramePaint) {
        self.frames.record(elapsed, paint);
    }
}

impl Drop for Link {
    /// Tells the agent the window is gone.
    fn drop(&mut self) {
        if let (true, Some(window), Some(agent)) = (self.registered, self.window, agent()) {
            agent.detach(window);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::size;
    use crate::root_widget::RootWidget;
    use crate::widget::Widget;
    use std::io::Cursor;

    /// The token of the test agents.
    const TOKEN: &str = "0123456789abcdef";

    /// A client whose lines the test reads.
    fn client() -> (Arc<Client>, mpsc::Receiver<String>) {
        let (out, lines) = mpsc::channel();

        (Arc::new(Client::new(out)), lines)
    }

    /// Reads the next line a client was sent, as JSON.
    fn next(lines: &mpsc::Receiver<String>) -> Value {
        serde_json::from_str(&lines.try_recv().expect("a line was sent")).unwrap()
    }

    /// Makes a request.
    fn call(id: u64, method: &str, params: Value) -> Call {
        Call {
            id: json!(id),
            method: method.to_string(),
            params,
        }
    }

    /// A tree with a root and a named child.
    fn cache() -> WidgetCache {
        let mut cache = WidgetCache::new();
        let mut child = RootWidget::new(size(40, 20));

        child.set_name(Some("panel"));
        cache.add(Box::new(RootWidget::new(size(200, 100))));
        cache.add(Box::new(child));
        cache
    }

    #[test]
    fn hello_needs_the_token() {
        let agent = Agent::new(TOKEN.to_string());

        for params in [
            json!({}),
            json!({ "token": "" }),
            // As long as the token, and wrong in its last character only.
            json!({ "token": format!("{}X", &TOKEN[..TOKEN.len() - 1]) }),
            json!({ "token": "0123" }),
            json!({ "token": 5 }),
            Value::Null,
        ] {
            assert_eq!(
                agent.greet(&params).unwrap_err().code,
                protocol::UNAUTHORIZED,
                "{params}"
            );
        }

        let greeting = agent.greet(&json!({ "token": TOKEN })).unwrap();

        assert_eq!(greeting["protocol"], json!(protocol::PROTOCOL_VERSION));
        assert_eq!(greeting["pushrod"], json!(env!("CARGO_PKG_VERSION")));
        assert_eq!(greeting["windows"], json!([]));
    }

    #[test]
    fn an_agent_without_a_token_lets_nobody_in() {
        let agent = Agent::new(String::new());

        assert_eq!(
            agent.greet(&json!({ "token": "" })).unwrap_err().code,
            protocol::UNAUTHORIZED
        );
    }

    #[test]
    fn hello_refuses_another_protocol_version() {
        let agent = Agent::new(TOKEN.to_string());
        let params = json!({ "token": TOKEN, "protocol": 2 });

        assert_eq!(
            agent.greet(&params).unwrap_err().code,
            protocol::UNSUPPORTED_VERSION
        );
        assert!(
            agent
                .greet(&json!({ "token": TOKEN, "protocol": 1 }))
                .is_ok()
        );
    }

    #[test]
    fn a_connection_is_refused_until_it_says_hello_with_the_token() {
        let agent = Arc::new(Agent::new(TOKEN.to_string()));
        let (client, lines) = client();
        let input = format!(
            "{}\n{}\n{}\n{}\n",
            r#"{"id": 1, "method": "tree"}"#,
            r#"{"id": 2, "method": "set_property", "params": {"widget": 0, "name": "x", "value": 9}}"#,
            r#"{"id": 3, "method": "hello", "params": {"token": "wrong"}}"#,
            // The connection closed at the wrong token: this is never read.
            format_args!(r#"{{"id": 4, "method": "hello", "params": {{"token": "{TOKEN}"}}}}"#),
        );

        agent.attach(1, None);
        transport::converse(&agent, Cursor::new(input), &client);

        for id in 1..=3 {
            let reply = next(&lines);

            assert_eq!(reply["id"], json!(id));
            assert_eq!(reply["ok"], json!(false));
            assert_eq!(reply["error"]["code"], json!(protocol::UNAUTHORIZED));
        }

        assert!(lines.try_recv().is_err(), "nothing after the wrong token");
        assert!(agent.take(1).is_empty(), "nothing reached the UI thread");
    }

    #[test]
    fn after_hello_requests_are_queued_for_the_ui_thread() {
        let agent = Arc::new(Agent::new(TOKEN.to_string()));
        let (client, lines) = client();
        let input = format!(
            "{}\n\nnot json\n{}\n",
            format_args!(r#"{{"id": 1, "method": "hello", "params": {{"token": "{TOKEN}"}}}}"#),
            r#"{"id": 2, "method": "tree"}"#,
        );

        agent.attach(7, None);
        transport::converse(&agent, Cursor::new(input), &client);

        assert_eq!(next(&lines)["result"]["windows"], json!([7]));
        assert_eq!(
            next(&lines)["error"]["code"],
            json!(protocol::INVALID_REQUEST)
        );
        assert!(lines.try_recv().is_err(), "the tree waits for a frame");

        let mut link = Link::default();
        let mut cache = cache();

        assert!(link.serve_with(&agent, 7, &mut cache).is_none());

        let reply = next(&lines);

        assert_eq!(reply["id"], json!(2));
        assert_eq!(reply["result"]["widgets"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn a_request_goes_to_the_first_window_unless_it_names_one() {
        let agent = Agent::new(TOKEN.to_string());
        let (client, lines) = client();

        agent.submit(&client, call(1, "tree", Value::Null));
        assert_eq!(
            next(&lines)["error"]["code"],
            json!(protocol::UNKNOWN_WINDOW)
        );

        agent.attach(3, None);
        agent.attach(4, None);
        agent.submit(&client, call(2, "tree", Value::Null));
        agent.submit(&client, call(3, "tree", json!({ "window": 4 })));
        agent.submit(&client, call(4, "tree", json!({ "window": 9 })));

        assert_eq!(next(&lines)["id"], json!(4), "window 9 does not exist");
        assert_eq!(agent.take(4).len(), 1);
        assert_eq!(agent.take(3).len(), 1);
        assert!(agent.take(3).is_empty());
    }

    #[test]
    fn a_new_request_wakes_the_window() {
        let agent = Agent::new(TOKEN.to_string());
        let (client, _lines) = client();
        let woken = Arc::new(AtomicUsize::new(0));
        let count = woken.clone();

        agent.attach(
            1,
            Some(Arc::new(move || {
                count.fetch_add(1, Ordering::SeqCst);
            })),
        );
        agent.submit(&client, call(1, "stats", Value::Null));

        assert_eq!(woken.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_closed_window_refuses_what_waited_for_it() {
        let agent = Agent::new(TOKEN.to_string());
        let (client, lines) = client();

        agent.attach(1, None);
        agent.submit(&client, call(1, "tree", Value::Null));
        agent.detach(1);

        assert_eq!(
            next(&lines)["error"]["code"],
            json!(protocol::UNKNOWN_WINDOW)
        );
        assert_eq!(
            agent.greet(&json!({ "token": TOKEN })).unwrap()["windows"],
            json!([])
        );
    }

    #[test]
    fn the_ui_thread_answers_each_method() {
        let agent = Agent::new(TOKEN.to_string());
        let (client, lines) = client();
        let mut link = Link::default();
        let mut cache = cache();

        agent.attach(1, None);
        link.frame_drawn(Duration::from_micros(250), FramePaint::default());

        for (id, method, params) in [
            (1, "get_properties", json!({ "widget": 1 })),
            (
                2,
                "set_property",
                json!({ "widget": 1, "name": "width", "value": 77 }),
            ),
            (3, "stats", Value::Null),
            (4, "highlight", json!({ "widget": 1 })),
            (5, "reload_form", json!({ "form": "Main" })),
            (6, "no_such_method", Value::Null),
        ] {
            agent.submit(&client, call(id, method, params));
        }

        // The reload is the engine's to answer; the requests behind it wait their turn.
        assert!(link.serve_with(&agent, 1, &mut cache).is_some());

        assert_eq!(next(&lines)["result"]["widget"], json!(1));
        assert_eq!(next(&lines)["result"]["changed"], json!(true));
        assert_eq!(cache.get(1).unwrap().get_size(), size(77, 20));

        let stats = next(&lines);

        assert_eq!(stats["result"]["frames"], json!(1));
        assert_eq!(stats["result"]["frame_time_us"], json!(250));
        assert_eq!(next(&lines)["result"]["highlighted"], json!(1));
        assert!(lines.try_recv().is_err(), "nothing overtakes the reload");
        assert!(link.serve_with(&agent, 1, &mut cache).is_none());
        assert_eq!(
            next(&lines)["error"]["code"],
            json!(protocol::UNKNOWN_METHOD)
        );
    }

    #[test]
    fn only_subscribed_clients_get_events_of_the_kinds_they_asked_for() {
        let agent = Agent::new(TOKEN.to_string());
        let (all, all_lines) = client();
        let (clicks, click_lines) = client();
        let (silent, silent_lines) = client();
        let click = Event::Clicked {
            id: 3,
            button: crate::input::MouseButton::Left,
            count: 1,
        };

        for client in [&all, &clicks, &silent] {
            agent.add_client(client);
        }

        agent.publish(1, &click);
        assert!(all_lines.try_recv().is_err(), "nobody subscribed yet");

        agent.subscribe(&all, &Value::Null).unwrap();
        agent
            .subscribe(&clicks, &json!({ "kinds": ["Clicked"] }))
            .unwrap();
        agent.publish(1, &click);
        agent.publish(1, &Event::FocusGained { id: 3 });

        assert_eq!(next(&all_lines)["event"], json!("Clicked"));
        assert_eq!(next(&all_lines)["event"], json!("FocusGained"));

        let line = next(&click_lines);

        assert_eq!(line["event"], json!("Clicked"));
        assert_eq!(line["widget"], json!(3));
        assert!(click_lines.try_recv().is_err(), "no focus events");
        assert!(silent_lines.try_recv().is_err());

        agent.subscribe(&all, &json!({ "enabled": false })).unwrap();
        agent.remove_client(&clicks);
        agent.publish(1, &click);

        assert!(all_lines.try_recv().is_err(), "unsubscribed");
        assert_eq!(agent.subscribers.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn the_repaint_overlay_goes_with_its_client() {
        let agent = Agent::new(TOKEN.to_string());
        let (client, lines) = client();
        let mut link = Link::default();
        let mut cache = cache();

        agent.attach(1, None);
        agent.submit(
            &client,
            call(1, "repaint_overlay", json!({ "enabled": "yes" })),
        );
        agent.submit(&client, call(2, "repaint_overlay", Value::Null));
        assert!(link.serve_with(&agent, 1, &mut cache).is_none());

        assert_eq!(
            next(&lines)["error"]["code"],
            json!(protocol::INVALID_REQUEST)
        );
        assert_eq!(next(&lines)["result"]["enabled"], json!(true));
        assert!(link.overlay.is_some());

        drop(client);
        assert!(link.serve_with(&agent, 1, &mut cache).is_none());

        assert!(link.overlay.is_none());
    }

    #[test]
    fn a_bad_subscription_is_refused() {
        let agent = Agent::new(TOKEN.to_string());
        let (client, _lines) = client();

        for params in [json!({ "enabled": "yes" }), json!({ "kinds": [1] })] {
            assert_eq!(
                agent.subscribe(&client, &params).unwrap_err().code,
                protocol::INVALID_REQUEST
            );
        }
    }
}
