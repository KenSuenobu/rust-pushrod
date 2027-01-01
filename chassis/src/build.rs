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

//! # Build and run
//!
//! **Run** (**F5**, the toolbar's **Run ▶**) saves the project's unsaved changes, builds it with
//! `cargo build`, and launches the application.  **Stop** (**Shift+F5**) ends the build or the
//! application.  Everything Cargo and the application print goes to the [output
//! panel](crate::output_panel) below the editor.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Idle
//!     Idle --> Building: Run (save, then cargo build)
//!     Building --> Running: built, application launched
//!     Building --> Idle: build failed, or Stop
//!     Building --> Idle: built, when only a build was asked for
//!     Running --> Idle: application exited, or Stop
//! ```
//!
//! The build and the application are child processes, watched by a worker thread, so the window
//! keeps responding.  The worker posts [`BuildEvent`]s to the window through the engine's
//! [`Sender`]; [`handle`] applies them:
//!
//! ```mermaid
//! flowchart LR
//!     run[run] --> worker[Worker thread]
//!     worker --> cargo[cargo build]
//!     worker --> app[The application]
//!     cargo -->|JSON messages, progress| worker
//!     app -->|stdout, stderr| worker
//!     worker -->|BuildEvent| handle[handle]
//!     handle --> panel[Output panel]
//!     handle --> status[Status bar and commands]
//! ```
//!
//! Cargo is asked for JSON messages (`--message-format=json`), which [`parse_message`] reads: the
//! compiler's diagnostics with their level, and the program that was built.  Cargo's progress
//! (`Compiling …`) comes as plain text.
//!
//! The errors among the diagnostics are also listed above the panel's lines, each one opening
//! its place in the Code tab; see [`errors`].
//!
//! An assistant's `build` tool builds without launching ([`build_only`]): the same save and
//! the same `cargo build`, ending with [`Outcome::Built`] when it works.
//!
//! The person can also list commands the tool may run instead, such as `cargo test`
//! ([`run_listed`]): each runs in the project's folder, without a shell, and ends with
//! [`Outcome::CommandRan`].
//!
//! **Project ▸ Package as Flatpak** ([`package_flatpak`]) runs the programs that build a
//! [Flatpak](crate::package::flatpak) the same way, one after the other, and ends with
//! [`Outcome::Packaged`].
//!
//! The project's backend, SDL2 or SDL3, is a feature of its `Cargo.toml`, chosen next to **Run**
//! (see [`backend`]).  The build says which backend it uses, and where the program it built is
//! (`Built <program> with SDL3`).
//!
//! An application built with the `devtools` feature can be looked into while it runs: once it has
//! started, the worker posts [`BuildEvent::Started`], and the [live inspector](crate::live)
//! connects to it.
//!
//! The application starts with the project's [run settings](crate::project::run): its arguments,
//! its environment, and its working directory, chosen in **Run ▸ Debug Settings…**.

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command as Process, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pushrod::engine::{Engine, Sender, Ui};
use pushrod::event::EventTarget;
use pushrod_extra_widgets::log_view::LogLevel;
use serde_json::Value;

use crate::app::{self, ChassisState};
use crate::designer::sample_data;
use crate::live;
use crate::output_panel::{self, LOG_LINES};
use crate::package::flatpak::{self, Flatpak, Step};
use crate::project::run::RunSettings;

pub mod backend;
pub mod catalog;
pub mod errors;
pub mod restart;

use backend::Backend;
use errors::CompileError;

/// The program that builds projects, found through `PATH`.
pub const CARGO: &str = "cargo";

/// How often the worker checks whether to stop, and whether its process has ended.
const POLL: Duration = Duration::from_millis(30);

/// The least time between two [`BuildEvent::Output`]s, so a chatty process cannot flood the
/// window with events.
const FLUSH: Duration = Duration::from_millis(50);

/// How long to wait for the last output after a process ended.  Its output normally ends with
/// it, but a process it started may keep the pipes open.
const GRACE: Duration = Duration::from_millis(500);

/// How many lines may wait between the threads reading a process's output and the worker.
const PIPE_LINES: usize = 1024;

/// How many of a command's last lines [`Outcome::CommandRan`] holds.
pub const COMMAND_LINES: usize = 200;

/// What Run is doing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Phase {
    /// Nothing is running.
    #[default]
    Idle,
    /// Cargo is building the project.
    Building,
    /// The application is running.
    Running,
}

/// A line for the output panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputLine {
    /// The text; a diagnostic has several lines in it.
    pub text: String,
    /// How serious it is.
    pub level: LogLevel,
}

impl OutputLine {
    /// Creates a line.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    /// * `level` - How serious it is.
    ///
    /// # Returns
    ///
    /// The line.
    pub fn new(text: impl Into<String>, level: LogLevel) -> Self {
        Self {
            text: text.into(),
            level,
        }
    }
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The project did not build: Cargo could not be started, reported errors, or built no
    /// program to launch.  Holds the reason.
    BuildFailed(String),
    /// The project was built, but the application could not be started.  Holds the reason.
    LaunchFailed(String),
    /// The application ended by itself, with its exit code; `None` if a signal ended it.
    Exited(Option<i32>),
    /// **Stop** ended the build or the application.
    Stopped,
    /// The project was built and, as asked, not launched: an assistant's `build` tool.
    Built,
    /// A command the person lets assistants run has ended.
    CommandRan {
        /// The command.
        command: String,
        /// Its exit code; `None` if a signal ended it.
        code: Option<i32>,
        /// The last lines it printed, at most [`COMMAND_LINES`].
        output: String,
    },
    /// The project was packaged.  Holds the bundle, relative to the project.
    Packaged(PathBuf),
    /// The project could not be packaged.  Holds the reason.
    PackageFailed(String),
}

/// What the worker thread tells the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildEvent {
    /// Lines to add to the output panel.
    Output(Vec<OutputLine>),
    /// The build reported errors with a place in the code, for the [error list](errors).  Sent
    /// once, when the build has ended, before [`BuildEvent::Finished`].
    Errors(Vec<CompileError>),
    /// The project was built and the application is running.
    Launched,
    /// The application, built with the `devtools` feature, has a process.
    Started {
        /// The program file.
        program: PathBuf,
        /// The process ID.
        pid: u32,
    },
    /// The run ended; always the last event of a run.
    Finished(Outcome),
}

/// One line of `cargo build --message-format=json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CargoMessage {
    /// A compiler error, warning, or note, as the compiler shows it.
    Diagnostic(OutputLine),
    /// A program was built.
    Program {
        /// The program file.
        path: PathBuf,
        /// Its source is the package's `src/main.rs`, the application Chassis creates.
        is_main: bool,
    },
    /// Text that is not a JSON message, such as something a macro printed.
    Text(String),
    /// A message with nothing to show, such as a library that was built.
    Other,
}

/// Reads one line of Cargo's JSON messages.
///
/// # Arguments
///
/// * `line` - The line, as Cargo wrote it to standard output.
///
/// # Returns
///
/// What it says.
pub fn parse_message(line: &str) -> CargoMessage {
    let Ok(Value::Object(message)) = serde_json::from_str::<Value>(line) else {
        return CargoMessage::Text(line.to_string());
    };

    match message.get("reason").and_then(Value::as_str) {
        Some("compiler-message") => {
            let diagnostic = &message["message"];
            let text = diagnostic["rendered"]
                .as_str()
                .or_else(|| diagnostic["message"].as_str())
                .unwrap_or_default()
                .trim_end();
            let level = match diagnostic["level"].as_str() {
                Some(level) if level.starts_with("error") => LogLevel::Error,
                Some("warning") => LogLevel::Warning,
                _ => LogLevel::Info,
            };

            CargoMessage::Diagnostic(OutputLine::new(text, level))
        }
        Some("compiler-artifact") => {
            let Some(target) = message.get("target") else {
                return CargoMessage::Other;
            };
            let is_program = target["kind"]
                .as_array()
                .is_some_and(|kinds| kinds.iter().any(|kind| kind == "bin"));

            match message.get("executable").and_then(Value::as_str) {
                Some(path) if is_program => CargoMessage::Program {
                    path: PathBuf::from(path),
                    is_main: target["src_path"]
                        .as_str()
                        .is_some_and(|source| Path::new(source).ends_with("src/main.rs")),
                },
                _ => CargoMessage::Other,
            }
        }
        _ => CargoMessage::Other,
    }
}

/// Returns how serious a line of Cargo's own text is.
///
/// # Arguments
///
/// * `line` - A line Cargo wrote to standard error.
///
/// # Returns
///
/// Error or warning for a line that starts with `error` or `warning`, otherwise plain.
pub fn progress_level(line: &str) -> LogLevel {
    if line.starts_with("error:") || line.starts_with("error[") {
        LogLevel::Error
    } else if line.starts_with("warning:") {
        LogLevel::Warning
    } else {
        LogLevel::Plain
    }
}

/// A run in progress.
#[derive(Debug, Clone)]
struct Job {
    /// Tells the worker to end its process.
    stop: Arc<AtomicBool>,
    /// The worker, until [`BuildState::shutdown`] waits for it.
    worker: Arc<Mutex<Option<JoinHandle<()>>>>,
}

/// What Run needs to build and launch, and what it is doing.
#[derive(Debug, Clone)]
pub struct BuildState {
    /// The program that builds the project; [`CARGO`] unless changed.
    pub cargo: PathBuf,
    /// The folder of the programs that build a Flatpak; `None` to find them through `PATH`.
    pub package_tools: Option<PathBuf>,
    /// What Run is doing.
    pub phase: Phase,
    /// The name of the package being built or run, for messages.
    package: String,
    /// Posts the worker's events to the window.
    sender: Sender,
    /// The run in progress; `None` before the first.
    job: Option<Job>,
    /// The last build's errors, as the [error list](errors) shows them.
    pub errors: Vec<errors::ErrorEntry>,
}

impl BuildState {
    /// Creates the state with nothing running.
    ///
    /// # Arguments
    ///
    /// * `sender` - Posts events to the window, from [`Engine::sender`].
    ///
    /// # Returns
    ///
    /// The state.
    pub fn new(sender: Sender) -> Self {
        Self {
            cargo: PathBuf::from(CARGO),
            package_tools: None,
            phase: Phase::Idle,
            package: String::new(),
            sender,
            job: None,
            errors: Vec::new(),
        }
    }

    /// Returns what posts events to the window, for another worker.
    ///
    /// # Returns
    ///
    /// The sender.
    pub(crate) fn sender(&self) -> Sender {
        self.sender.clone()
    }

    /// Returns whether a build or the application is running.
    ///
    /// # Returns
    ///
    /// `true` unless the phase is [`Phase::Idle`].
    pub fn is_active(&self) -> bool {
        self.phase != Phase::Idle
    }

    /// Starts building a project on a worker thread, which launches the application when the
    /// build succeeds and `launch` asks for it.
    ///
    /// # Arguments
    ///
    /// * `root` - The project's folder.
    /// * `package` - The package's name, for messages.
    /// * `backend` - The backend the project's `Cargo.toml` chooses, for messages.
    /// * `run` - The arguments, environment, and working directory the application starts with.
    /// * `devtools` - Whether the project has the `devtools` feature, which the build then turns
    ///   on (see [`devtools`](crate::project::devtools)).
    /// * `launch` - `true` to launch the application once it is built; `false` to stop there.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the worker runs.
    ///
    /// # Errors
    ///
    /// The operating system's error if the thread could not be started.
    fn start(
        &mut self,
        root: &Path,
        package: &str,
        backend: Backend,
        run: RunSettings,
        devtools: bool,
        launch: bool,
    ) -> io::Result<()> {
        let (cargo, root) = (self.cargo.clone(), root.to_path_buf());
        let plan = BuildPlan {
            backend,
            run,
            devtools,
            launch,
        };

        self.start_worker(package, move |stop, reporter| {
            build_and_launch(&cargo, &root, &plan, stop, reporter)
        })
    }

    /// Starts a worker thread, which posts what it reports and then how it ended.
    ///
    /// # Arguments
    ///
    /// * `package` - The package's name, for messages.
    /// * `work` - What it does, given the flag that stops it and where it reports.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the worker runs.
    ///
    /// # Errors
    ///
    /// The operating system's error if the thread could not be started.
    fn start_worker(
        &mut self,
        package: &str,
        work: impl FnOnce(&AtomicBool, &mut Reporter) -> Outcome + Send + 'static,
    ) -> io::Result<()> {
        let stop = Arc::new(AtomicBool::new(false));
        let (sender, stopping) = (self.sender.clone(), stop.clone());
        let worker = std::thread::Builder::new()
            .name("chassis-run".to_string())
            .spawn(move || {
                let mut reporter = Reporter::new(sender);
                let outcome = work(&stopping, &mut reporter);

                reporter.flush();
                reporter.post(BuildEvent::Finished(outcome));
            })?;

        self.package = package.to_string();
        self.phase = Phase::Building;
        self.job = Some(Job {
            stop,
            worker: Arc::new(Mutex::new(Some(worker))),
        });
        Ok(())
    }

    /// Asks the worker to end the build or the application.  The run ends when its
    /// [`BuildEvent::Finished`] arrives.
    fn request_stop(&self) {
        if let Some(job) = &self.job {
            job.stop.store(true, Ordering::Relaxed);
        }
    }

    /// Ends the build or the application and waits until it has ended.  Chassis calls this as it
    /// closes: an application left behind would have nowhere to write its output.
    pub fn shutdown(&self) {
        self.request_stop();

        let worker = self
            .job
            .as_ref()
            .and_then(|job| job.worker.lock().ok()?.take());

        if let Some(worker) = worker {
            let _ = worker.join();
        }
    }
}

/// Collects output lines and posts them in batches.
struct Reporter {
    /// Posts to the window.
    sender: Sender,
    /// The lines not posted yet.
    lines: Vec<OutputLine>,
    /// When lines were last posted.
    posted: Instant,
}

impl Reporter {
    /// Creates a reporter with nothing to post.
    fn new(sender: Sender) -> Self {
        Self {
            sender,
            lines: Vec::new(),
            posted: Instant::now(),
        }
    }

    /// Adds a line, forgetting the oldest ones the output panel would not keep anyway.
    fn line(&mut self, line: OutputLine) {
        self.lines.push(line);

        if self.lines.len() >= 2 * LOG_LINES {
            self.lines.drain(..LOG_LINES);
        }
    }

    /// Posts the collected lines if the last ones were posted long enough ago.
    fn tick(&mut self) {
        if self.posted.elapsed() >= FLUSH {
            self.flush();
        }
    }

    /// Posts the collected lines now.
    fn flush(&mut self) {
        if !self.lines.is_empty() {
            let lines = std::mem::take(&mut self.lines);

            self.post(BuildEvent::Output(lines));
        }

        self.posted = Instant::now();
    }

    /// Posts an event to the window.
    fn post(&self, event: BuildEvent) {
        self.sender.post(EventTarget::ApplicationOnly, event);
    }
}

/// Which of a process's outputs a line came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stream {
    /// Standard output.
    Out,
    /// Standard error.
    Err,
}

/// How a watched process ended.
enum Ended {
    /// By itself.
    Exited(ExitStatus),
    /// Because it was stopped.
    Stopped,
}

/// What one build does: how the project is built, and whether and how it then runs.
struct BuildPlan {
    /// The backend the project's `Cargo.toml` chooses, for messages.
    backend: Backend,
    /// The arguments, environment, and working directory the application starts with.
    run: RunSettings,
    /// Whether the build turns on the project's `devtools` feature.
    devtools: bool,
    /// `true` to launch the application once it is built; `false` to stop there.
    launch: bool,
}

/// Returns the arguments of the `cargo build` behind **Run** and **Build**.
///
/// # Arguments
///
/// * `devtools` - Whether the project has the `devtools` feature.
///
/// # Returns
///
/// A debug build that reports as JSON, with `--features=devtools,pushrod/devtools` when the
/// project has the feature, so the application starts Pushrod's devtools agent.
pub fn cargo_build_args(devtools: bool) -> Vec<String> {
    crate::project::devtools::with_feature(
        ["build", "--message-format=json", "--color=never"]
            .map(str::to_string)
            .to_vec(),
        devtools,
    )
}

/// Builds the project and, when that works and the plan asks for it, runs the application until
/// it ends, with the project's [run settings](crate::project::run).
fn build_and_launch(
    cargo: &Path,
    root: &Path,
    plan: &BuildPlan,
    stop: &AtomicBool,
    reporter: &mut Reporter,
) -> Outcome {
    let BuildPlan {
        backend,
        run,
        devtools,
        launch,
    } = plan;
    let mut main = None;
    let mut others = Vec::new();
    let mut compile_errors = Vec::new();
    let mut build = Process::new(cargo);

    build.args(cargo_build_args(*devtools)).current_dir(root);

    let ended = watch(&mut build, stop, reporter, |stream, line| {
        if stream == Stream::Err {
            let level = progress_level(&line);

            return Some(OutputLine::new(line, level));
        }

        if let Some(error) = errors::parse_error(&line) {
            compile_errors.push(error);
        }

        match parse_message(&line) {
            CargoMessage::Diagnostic(line) => Some(line),
            CargoMessage::Text(text) => Some(OutputLine::new(text, LogLevel::Plain)),
            CargoMessage::Program { path, is_main } => {
                if is_main {
                    main = Some(path);
                } else {
                    others.push(path);
                }

                None
            }
            CargoMessage::Other => None,
        }
    });

    if !compile_errors.is_empty() {
        reporter.flush();
        reporter.post(BuildEvent::Errors(compile_errors));
    }

    match ended {
        // storage-check: allow (Cargo builds a project folder on disk; there is none without one)
        Err(error) if error.kind() == io::ErrorKind::NotFound && root.is_dir() => {
            return Outcome::BuildFailed(format!(
                "{} was not found: install Rust from https://rustup.rs, then start Chassis again",
                cargo.display()
            ));
        }
        Err(error) => return Outcome::BuildFailed(format!("{}: {error}", cargo.display())),
        Ok(Ended::Stopped) => return Outcome::Stopped,
        Ok(Ended::Exited(status)) if !status.success() => {
            return Outcome::BuildFailed("the errors are listed above".to_string());
        }
        Ok(Ended::Exited(_)) => {}
    }

    // Stop may have been chosen just as the build ended.
    if stop.load(Ordering::Relaxed) {
        return Outcome::Stopped;
    }

    let Some(program) = main.or_else(|| others.into_iter().next()) else {
        return Outcome::BuildFailed("the project has no program to run".to_string());
    };

    reporter.line(OutputLine::new(
        format!("Built {} with {}", program.display(), backend.label()),
        LogLevel::Info,
    ));

    if !launch {
        return Outcome::Built;
    }

    reporter.line(OutputLine::new(
        format!("Running {}", program.display()),
        LogLevel::Info,
    ));
    reporter.flush();
    reporter.post(BuildEvent::Launched);

    let mut application = Process::new(&program);
    let directory = match &run.working_directory {
        Some(folder) => root.join(folder),
        None => root.to_path_buf(),
    };

    application
        .args(&run.arguments)
        .envs(run.environment.iter().map(|(name, text)| (name, text)))
        .current_dir(directory);

    let running = spawn(&mut application).and_then(|child| {
        if *devtools {
            reporter.post(BuildEvent::Started {
                program: program.clone(),
                pid: child.id(),
            });
        }

        watch_child(child, stop, reporter, |_, line| {
            Some(OutputLine::new(line, LogLevel::Plain))
        })
    });

    match running {
        Err(error) => Outcome::LaunchFailed(format!("{}: {error}", program.display())),
        Ok(Ended::Stopped) => Outcome::Stopped,
        Ok(Ended::Exited(status)) => Outcome::Exited(status.code()),
    }
}

/// Runs a command in a folder, without a shell: its words are separated by spaces, and nothing in
/// it is expanded.
fn run_command(command: &str, root: &Path, stop: &AtomicBool, reporter: &mut Reporter) -> Outcome {
    let mut words = command.split_whitespace();
    let mut process = Process::new(words.next().unwrap_or_default());
    let mut last: VecDeque<String> = VecDeque::new();

    process.args(words).current_dir(root);

    match watch(&mut process, stop, reporter, |_, line| {
        if last.len() == COMMAND_LINES {
            last.pop_front();
        }

        last.push_back(line.clone());
        Some(OutputLine::new(line, LogLevel::Plain))
    }) {
        Err(error) => Outcome::CommandRan {
            command: command.to_string(),
            code: None,
            output: format!("could not be started: {error}"),
        },
        Ok(Ended::Stopped) => Outcome::Stopped,
        Ok(Ended::Exited(status)) => Outcome::CommandRan {
            command: command.to_string(),
            code: status.code(),
            output: Vec::from(last).join("\n"),
        },
    }
}

/// Runs the programs that build a package, one after the other, until one fails.
///
/// # Arguments
///
/// * `steps` - Each step, with the program file to run.
/// * `bundle` - What the last step makes, relative to the project.
/// * `root` - The project's folder.
/// * `stop` - Ends the running step.
/// * `reporter` - Where the output goes.
///
/// # Returns
///
/// [`Outcome::Packaged`], [`Outcome::PackageFailed`], or [`Outcome::Stopped`].
fn run_steps(
    steps: &[(Step, PathBuf)],
    bundle: PathBuf,
    root: &Path,
    stop: &AtomicBool,
    reporter: &mut Reporter,
) -> Outcome {
    for (step, program) in steps {
        let mut process = Process::new(program);

        process.args(&step.arguments).current_dir(root);
        reporter.line(OutputLine::new(step.to_string(), LogLevel::Info));

        match watch(&mut process, stop, reporter, |_, line| {
            let level = progress_level(&line);

            Some(OutputLine::new(line, level))
        }) {
            Err(error) => return Outcome::PackageFailed(step.not_started(&error)),
            Ok(Ended::Stopped) => return Outcome::Stopped,
            Ok(Ended::Exited(status)) if !status.success() => {
                return Outcome::PackageFailed(format!(
                    "{} failed; its output is listed above",
                    step.program
                ));
            }
            Ok(Ended::Exited(_)) => {}
        }
    }

    Outcome::Packaged(bundle)
}

/// Starts a process and reports its output until it ends or is stopped.  `read` turns each line
/// into the line to report, or `None` for nothing.
fn watch(
    command: &mut Process,
    stop: &AtomicBool,
    reporter: &mut Reporter,
    read: impl FnMut(Stream, String) -> Option<OutputLine>,
) -> io::Result<Ended> {
    watch_child(spawn(command)?, stop, reporter, read)
}

/// Starts a process whose output [`watch_child`] reads.
fn spawn(command: &mut Process) -> io::Result<Child> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
}

/// Reports a started process's output until it ends or is stopped, as [`watch`] does.
fn watch_child(
    mut child: Child,
    stop: &AtomicBool,
    reporter: &mut Reporter,
    mut read: impl FnMut(Stream, String) -> Option<OutputLine>,
) -> io::Result<Ended> {
    // Bounded, so a process that prints faster than its output is read waits.
    let (sender, lines) = sync_channel(PIPE_LINES);

    if let Some(out) = child.stdout.take() {
        forward_lines(out, Stream::Out, sender.clone());
    }

    if let Some(err) = child.stderr.take() {
        forward_lines(err, Stream::Err, sender.clone());
    }

    drop(sender);

    let mut ended: Option<(ExitStatus, Instant)> = None;

    loop {
        if ended.is_none() && stop.load(Ordering::Relaxed) {
            end(&mut child)?;
            return Ok(Ended::Stopped);
        }

        let closed = match lines.recv_timeout(POLL) {
            Ok((stream, line)) => {
                if let Some(line) = read(stream, line) {
                    reporter.line(line);
                }

                false
            }
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => true,
        };

        reporter.tick();

        match ended {
            Some((status, at)) if closed || at.elapsed() >= GRACE => {
                return Ok(Ended::Exited(status));
            }
            Some(_) => {}
            None => {
                ended = child.try_wait()?.map(|status| (status, Instant::now()));

                // Both outputs are closed but the process still runs: nothing to wait on.
                if closed && ended.is_none() {
                    std::thread::sleep(POLL);
                }
            }
        }
    }
}

/// Ends a process and waits for it, so it does not linger.
fn end(child: &mut Child) -> io::Result<()> {
    child.kill()?;
    child.wait()?;
    Ok(())
}

/// Reads a process's output line by line on a thread of its own, until it closes or nobody
/// reads the lines any more.  Bytes that are not UTF-8 are replaced.
fn forward_lines(
    output: impl Read + Send + 'static,
    stream: Stream,
    lines: SyncSender<(Stream, String)>,
) {
    std::thread::spawn(move || {
        let mut output = BufReader::new(output);
        let mut bytes = Vec::new();

        while output.read_until(b'\n', &mut bytes).is_ok_and(|n| n > 0) {
            let text = String::from_utf8_lossy(&bytes);
            let line = text.trim_end_matches(['\r', '\n']).to_string();

            if lines.send((stream, line)).is_err() {
                return;
            }

            bytes.clear();
        }
    });
}

/// Applies the worker's events as they arrive.
///
/// # Arguments
///
/// * `engine` - The engine.
pub fn connect(engine: &mut Engine<ChassisState>) {
    engine.on_custom::<BuildEvent, _>(|state, ui, _, event| handle(state, ui, event));
}

/// Runs **Run**: saves the unsaved changes and any shipped sample rows that differ from their
/// files, then builds the project and launches it, with the
/// output in the output panel, which opens.  Nothing is built if the save fails, which an alert
/// reports.  While a build or the application is running, it does nothing.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback's `Ui` handle.
pub fn run(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    if state.build.is_active() {
        return;
    }

    // Why it did not start is already in the status bar, or in an alert.
    let _ = start(state, ui, true);
}

/// Builds the project without launching it, as an assistant's `build` tool asks: saves the
/// unsaved changes first, as **Run** does, and shows the build in the output panel.  The build
/// ends with a [`BuildEvent::Finished`], holding [`Outcome::Built`] when it worked.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback's `Ui` handle.
///
/// # Returns
///
/// `Ok(())` once the build runs.
///
/// # Errors
///
/// What stopped it from starting: a build or the application already running, no project, a
/// save that failed, or a worker that could not start.  No [`BuildEvent::Finished`] follows.
pub fn build_only(state: &mut ChassisState, ui: &mut Ui<ChassisState>) -> Result<(), String> {
    if state.build.is_active() {
        return Err(BUSY.into());
    }

    start(state, ui, false)
}

/// Runs a command the person lets assistants run, in the project's folder, after saving what needs
/// saving.  Its output goes to the output panel, and **Stop** ends it.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback's `Ui` handle.
/// * `command` - The command, already checked against the person's list.
///
/// # Returns
///
/// `Ok(())` once the command's worker runs.
///
/// # Errors
///
/// What stopped it from starting, as for [`build_only`].
pub fn run_listed(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    command: &str,
) -> Result<(), String> {
    if state.build.is_active() {
        return Err(BUSY.into());
    }

    let (root, package) = prepare(state, ui)?;
    let line = command.to_string();
    let started = state.build.start_worker(&package, move |stop, reporter| {
        run_command(&line, &root, stop, reporter)
    });

    report_start(state, ui, started, format!("Running {command}…"))
}

/// Runs **Package as Flatpak**: saves the unsaved changes, writes the packaging files, lists the
/// permissions, and builds the bundle, with the output in the output panel.  **Stop** ends it.
/// While a build or the application is running, it does nothing.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback's `Ui` handle.
pub fn package_flatpak(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    if state.build.is_active() {
        return;
    }

    // Why it could not be saved is already in the status bar, or in an alert.
    let Ok((root, package)) = prepare(state, ui) else {
        return;
    };
    let Some(project) = &state.project else {
        return;
    };
    let ready = flatpak::prepare(project).and_then(|flatpak| {
        flatpak.write(project)?;
        Ok(flatpak)
    });
    let flatpak = match ready {
        Ok(flatpak) => flatpak,
        Err(error) => {
            state.build.package = package;
            finish(state, ui, &Outcome::PackageFailed(error.to_string()));
            return;
        }
    };

    report_permissions(state, ui, &flatpak);

    let steps: Vec<(Step, PathBuf)> = flatpak
        .steps()
        .into_iter()
        .map(|step| {
            let program = if step.program == CARGO {
                state.build.cargo.clone()
            } else {
                match &state.build.package_tools {
                    Some(folder) => folder.join(&step.program),
                    None => PathBuf::from(&step.program),
                }
            };

            (step, program)
        })
        .collect();
    let bundle = flatpak.bundle();
    let started = state.build.start_worker(&package, move |stop, reporter| {
        run_steps(&steps, bundle, &root, stop, reporter)
    });

    // Why it did not start is already in the status bar.
    let _ = report_start(
        state,
        ui,
        started,
        format!("Packaging {package} as a Flatpak…"),
    );
}

/// Runs **Check Flatpak Permissions**: lists each permission of the project's Flatpak and why it
/// is there, and what to look at before publishing, in the output panel.  Nothing is saved or
/// written, so it shows the project as it was last saved.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback's `Ui` handle.
pub fn show_permissions(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let Some(project) = &state.project else {
        return;
    };
    let checked = flatpak::prepare(project);

    show_output(state, ui);

    match checked {
        Ok(flatpak) => {
            report_permissions(state, ui, &flatpak);
            state.message = match flatpak.warnings.len() {
                0 => "The Flatpak's permissions are listed below".to_string(),
                1 => "The Flatpak's permissions are listed below, with 1 warning".to_string(),
                n => format!("The Flatpak's permissions are listed below, with {n} warnings"),
            };
        }
        Err(error) => {
            state.message = format!("The project can't be packaged: {error}");
            output_panel::append(
                ui.widgets(),
                &state.ids.output,
                &[OutputLine::new(&state.message, LogLevel::Error)],
            );
        }
    }

    app::refresh(ui, state);
}

/// Adds a Flatpak's permissions and warnings to the output panel.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback's `Ui` handle.
/// * `flatpak` - The Flatpak.
fn report_permissions(state: &ChassisState, ui: &mut Ui<ChassisState>, flatpak: &Flatpak) {
    let lines: Vec<OutputLine> = flatpak
        .report()
        .into_iter()
        .map(|(text, warning)| {
            let level = if warning {
                LogLevel::Warning
            } else {
                LogLevel::Plain
            };

            OutputLine::new(text, level)
        })
        .collect();

    output_panel::append(ui.widgets(), &state.ids.output, &lines);
}

/// Clears the output panel and shows it, in place of the search and the checks.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback's `Ui` handle.
fn show_output(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    output_panel::clear(ui.widgets(), &state.ids.output);
    errors::clear(state, ui);
    crate::search::hide(state, ui.widgets());
    crate::designer::checks_panel::hide(state, ui.widgets());
    output_panel::show(ui.widgets(), &state.ids.workspace, true);
}

/// Why nothing else can be built or run now.
const BUSY: &str = "a build or the application is running: stop it with run.stop, then build";

/// Saves what needs saving, then starts the build, launching the application after it when
/// `launch` asks for it.
///
/// # Arguments
///
/// * `state` - The application state; nothing is running.
/// * `ui` - The callback's `Ui` handle.
/// * `launch` - `true` to launch the application once it is built.
///
/// # Returns
///
/// `Ok(())` once the build runs.
///
/// # Errors
///
/// Why it did not start; the status bar or an alert says so too.
fn start(state: &mut ChassisState, ui: &mut Ui<ChassisState>, launch: bool) -> Result<(), String> {
    let (root, package) = prepare(state, ui)?;
    let backend = state
        .project
        .as_ref()
        .and_then(|project| project.package().backend)
        .unwrap_or_default();
    let run = state
        .project
        .as_ref()
        .map(|project| project.package().run.clone())
        .unwrap_or_default();
    let devtools = state
        .project
        .as_ref()
        .is_some_and(|project| project.package().devtools);
    let started = state
        .build
        .start(&root, &package, backend, run, devtools, launch);

    report_start(
        state,
        ui,
        started,
        format!("Building {package} with {}…", backend.label()),
    )
}

/// Saves what needs saving, and clears the output panel for what runs next.
///
/// # Arguments
///
/// * `state` - The application state; nothing is running.
/// * `ui` - The callback's `Ui` handle.
///
/// # Returns
///
/// The project's folder and its package's name.
///
/// # Errors
///
/// A message when the project can't be saved, or none is open.
fn prepare(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
) -> Result<(PathBuf, String), String> {
    // A sample file edited outside Chassis leaves the shipped rows behind, with nothing unsaved.
    let stale = matches!(
        (&state.project, &state.resources),
        (Some(project), Some(file)) if sample_data::shipped_is_stale(file, project.root())
    );

    if (state.status.modified || stale) && !app::save(state, ui) {
        return Err("the project could not be saved, so it was not built".to_string());
    }

    let Some(project) = &state.project else {
        state.message = "Run: no project is open".to_string();
        app::refresh(ui, state);
        return Err("no project is open".to_string());
    };
    let found = (project.root().to_path_buf(), project.package().name.clone());

    show_output(state, ui);
    Ok(found)
}

/// Says that a worker started, or why it could not, in the output panel and the status bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback's `Ui` handle.
/// * `started` - Whether the worker started.
/// * `message` - What it does, such as `Building sample-app with SDL2…`.
///
/// # Errors
///
/// The message saying why it did not start.
fn report_start(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    started: io::Result<()>,
    message: String,
) -> Result<(), String> {
    if let Err(error) = started {
        finish(state, ui, &Outcome::BuildFailed(error.to_string()));
        return Err(state.message.clone());
    }

    state.message = message;
    output_panel::append(
        ui.widgets(),
        &state.ids.output,
        &[OutputLine::new(&state.message, LogLevel::Info)],
    );
    app::refresh(ui, state);
    Ok(())
}

/// Runs **Stop**: ends the build or the application.  The status bar says so once it has ended.
///
/// # Arguments
///
/// * `state` - The application state.
pub fn stop(state: &ChassisState) {
    state.build.request_stop();
}

/// Applies one of the worker's events: adds its lines to the output panel, or follows the run
/// in the status bar and the commands.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback's `Ui` handle.
/// * `event` - The event.
pub fn handle(state: &mut ChassisState, ui: &mut Ui<ChassisState>, event: &BuildEvent) {
    match event {
        BuildEvent::Output(lines) => {
            output_panel::append(ui.widgets(), &state.ids.output, lines);
        }
        BuildEvent::Errors(list) => errors::receive(state, ui, list),
        BuildEvent::Launched => {
            state.build.phase = Phase::Running;
            state.message = format!("Running {}", state.build.package);
            app::refresh(ui, state);
        }
        BuildEvent::Started { program, pid } => live::started(state, program, *pid),
        BuildEvent::Finished(outcome) => {
            live::ended(state, ui);
            finish(state, ui, outcome);
            // A rebuild stopped the application: build and run it again.
            live::hot_reload::finished(state, ui);
        }
    }
}

/// Ends a run: says how it ended in the output panel and the status bar, and opens the panel if
/// it failed.
fn finish(state: &mut ChassisState, ui: &mut Ui<ChassisState>, outcome: &Outcome) {
    let (summary, failed) = describe(outcome, &state.build.package);
    let level = if failed {
        LogLevel::Error
    } else {
        LogLevel::Info
    };

    output_panel::append(
        ui.widgets(),
        &state.ids.output,
        &[OutputLine::new(&summary, level)],
    );

    if failed {
        crate::search::hide(state, ui.widgets());
        crate::designer::checks_panel::hide(state, ui.widgets());
        output_panel::show(ui.widgets(), &state.ids.workspace, true);
    }

    state.build.phase = Phase::Idle;
    state.message = summary;
    app::refresh(ui, state);
}

/// Says how a run ended, in one line.
///
/// # Arguments
///
/// * `outcome` - How it ended.
/// * `package` - The package's name.
///
/// # Returns
///
/// The line, and whether it is a failure.
pub fn describe(outcome: &Outcome, package: &str) -> (String, bool) {
    match outcome {
        Outcome::BuildFailed(reason) => (format!("Build failed: {reason}"), true),
        Outcome::LaunchFailed(reason) => {
            (format!("{package} could not be started: {reason}"), true)
        }
        Outcome::Exited(Some(0)) => (format!("{package} exited"), false),
        Outcome::Exited(Some(code)) => (format!("{package} exited with code {code}"), true),
        Outcome::Exited(None) => (format!("{package} was ended by a signal"), true),
        Outcome::Stopped => (format!("{package} stopped"), false),
        Outcome::Built => (format!("Built {package}"), false),
        Outcome::CommandRan { command, code, .. } => match code {
            Some(0) => (format!("{command} finished"), false),
            Some(code) => (format!("{command} failed with code {code}"), true),
            None => (format!("{command} did not finish"), true),
        },
        Outcome::Packaged(bundle) => (format!("Packaged {package}: {}", bundle.display()), false),
        Outcome::PackageFailed(reason) => (format!("{package} was not packaged: {reason}"), true),
    }
}
