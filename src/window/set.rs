// WindowSet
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

//! The [`WindowSet`]: an application's windows and state, run in one loop, and the
//! [`WindowSystem`] a backend crate implements to open windows and collect their input.

use super::{AppLink, Request, WindowId, WindowInfo, WindowOptions};
use crate::action::ActionId;
use crate::backend::{Backend, Waker};
use crate::desktop::tray::{Tray, TrayBackend, TrayContent, set_support};
use crate::engine::{Engine, EventQueue};
use crate::error::Error;
use crate::event::{EngineEvent, Event, EventMask};
use crate::input::{InputEvent, TouchPhase};
use crate::locale::{LocaleShare, has_changes, take_changes};
use std::collections::VecDeque;
use std::fmt;
use std::thread::sleep;
use std::time::{Duration, Instant};

/// How long the loop waits for input while the application has no window.
const NO_WINDOW_WAIT: Duration = Duration::from_secs(1);

/// Receives a window's resize events while the user is still dragging its edge; see
/// [`WindowSystem::collect`].
pub type LiveEvents<'a> = dyn FnMut(WindowId, Vec<InputEvent>) + 'a;

/// The part of a backend crate that opens windows and collects the input of all of them.
///
/// It owns what a windowing library has one of per process (its context, its event queue).  Each
/// window it opens is a [`Backend`] of its own.
pub trait WindowSystem {
    /// The backend of one window.  Its [`poll_events`](Backend::poll_events) must return only
    /// that window's input, and at once: [`WindowSystem::collect`] does the waiting.
    type Backend: Backend;

    /// Opens a window.
    ///
    /// # Arguments
    ///
    /// * `id` - The window's ID, with which its events are reported.
    /// * `options` - How to create the window.  The parent, if any, is open.
    ///
    /// # Returns
    ///
    /// The window's backend.  Dropping it closes the window.
    ///
    /// # Errors
    ///
    /// Returns why the window can't be created.
    fn open(&mut self, id: WindowId, options: &WindowOptions) -> Result<Self::Backend, Error>;

    /// Collects the waiting input and sorts it by window, for each window's
    /// [`poll_events`](Backend::poll_events) to return.  The user closing one window is that
    /// window's [`InputEvent::Quit`].
    ///
    /// # Arguments
    ///
    /// * `wait` - How long to block for the first event; `None` returns at once.
    /// * `live` - Called with a window's resize events while the user drags its edge, on
    ///   platforms that don't return from the wait until the drag ends (see
    ///   [`Backend::poll_events_live`]).
    ///
    /// # Returns
    ///
    /// `true` if the user asked the whole application to quit.
    fn collect(&mut self, wait: Option<Duration>, live: &mut LiveEvents<'_>) -> bool;

    /// Returns whether the system has a tray to show an icon in, which
    /// [`Tray::is_supported`] reports.  A window system that returns `true` implements the other
    /// tray methods too.
    ///
    /// # Returns
    ///
    /// `false` unless the window system says otherwise.
    fn supports_tray() -> bool
    where
        Self: Sized,
    {
        false
    }

    /// Shows the application's tray icon, or changes the one that shows.  It is called again
    /// after each change, and after each choice from the menu.
    ///
    /// # Arguments
    ///
    /// * `content` - The icon, tooltip, and menu to show from now on.
    ///
    /// # Returns
    ///
    /// `Ok` once it shows.
    ///
    /// # Errors
    ///
    /// Returns why it can't be shown.  A picture that can't be loaded leaves the old one, with
    /// the rest changed.
    fn show_tray(&mut self, content: &TrayContent) -> Result<(), Error> {
        let _ = content;

        Err(Error::backend("this backend has no system tray"))
    }

    /// Takes the tray icon away.
    fn hide_tray(&mut self) {}

    /// Returns what the user chose from the tray's menu since the last call, during
    /// [`WindowSystem::collect`].
    ///
    /// # Returns
    ///
    /// The actions of the chosen items, in order.
    fn take_tray_choices(&mut self) -> Vec<ActionId> {
        Vec::new()
    }

    /// Returns a function other threads call to end a [`WindowSystem::collect`] wait early, for
    /// the tray's engine, which has no window to wake.
    ///
    /// # Returns
    ///
    /// The waker, or `None` if the window system can't be woken: the tray's engine then notices
    /// what other threads send within a second.
    fn waker(&self) -> Option<Waker> {
        None
    }
}

/// How the loop hands events to the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    /// To callbacks only ([`WindowSet::step`]).
    Callbacks,
    /// To callbacks, and then returned one at a time ([`WindowSet::next_event`]).
    Events,
}

/// What an engine of the application runs on.
enum Surface<B> {
    /// A window.
    Window(B),
    /// The tray icon.
    Tray(TrayBackend),
}

impl<B: Backend> Surface<B> {
    /// Returns the backend, whichever it is.
    fn backend(&mut self) -> &mut dyn Backend {
        match self {
            Surface::Window(backend) => backend,
            Surface::Tray(backend) => backend,
        }
    }

    /// Returns the current time, as the backend tells it.
    fn now(&self) -> Instant {
        match self {
            Surface::Window(backend) => backend.now(),
            Surface::Tray(backend) => backend.now(),
        }
    }

    /// Returns whether this is a window.
    fn is_window(&self) -> bool {
        matches!(self, Surface::Window(_))
    }
}

/// One open window, or the tray icon, which has an engine but no window.
struct OpenWindow<S, B> {
    id: WindowId,
    parent: Option<WindowId>,
    engine: Engine<S>,
    surface: Surface<B>,
    /// The mask the backend is configured for.
    applied_mask: EventMask,
    /// The events waiting to be returned, in the event-loop style.
    queue: EventQueue,
    /// Whether the engine's `on_start` callbacks have run.
    begun: bool,
    /// Whether the window has stopped and its last events are being returned.
    closing: bool,
    /// When the last frame began; `None` before the first.
    last_frame: Option<Instant>,
    /// Whether input arrived since the last frame.
    had_events: bool,
}

/// An application's windows and its state, run in one loop.
///
/// Every window has its own [`Engine`] and [`Backend`]; all of them share the state `S`.  Run
/// them with callbacks ([`WindowSet::run`]) or take the events one at a time
/// ([`WindowSet::next_event`]).  Most applications use a backend crate's wrapper, such as
/// `pushrod_sdl2::Application`; use this type directly for a backend of your own, or with
/// [`HeadlessWindows`](super::headless::HeadlessWindows) in tests.
///
/// Create it before the engines: the windows share the locale and Pushrod's replaced strings,
/// and creating an engine puts them back to their defaults unless a `WindowSet` exists.
///
/// See the [module documentation](super) for an example.
pub struct WindowSet<S, W: WindowSystem> {
    // Declared before `system`, so every window closes before what they share.
    windows: Vec<OpenWindow<S, W::Backend>>,
    system: W,
    state: S,
    app: AppLink<S>,
    /// Whether the loop ends when the last window closes.
    quit_on_last: bool,
    /// The windows still to be asked to close, after the whole application was asked to quit.
    quit_queue: VecDeque<WindowId>,
    /// Whether the application was asked to quit, so that it ends once no window is left.
    quitting: bool,
    /// Whether `Ui::quit` is closing every window, so no more may open.
    stopping: bool,
    /// Whether the operating system's locale was considered, which only the first window does.
    locale_adopted: bool,
    /// Keeps the locale shared by the windows.
    _share: LocaleShare,
}

impl<S, W: WindowSystem> fmt::Debug for WindowSet<S, W> {
    /// Formats the value for debugging.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WindowSet")
            .field("windows", &self.app.borrow().windows)
            .field("quit_on_last", &self.quit_on_last)
            .finish_non_exhaustive()
    }
}

impl<S, W: WindowSystem> WindowSet<S, W> {
    /// Creates an application without windows.
    ///
    /// # Arguments
    ///
    /// * `system` - Opens the windows and collects their input.
    /// * `state` - The application state, passed to every window's callbacks.
    ///
    /// # Returns
    ///
    /// The application.  Open its first window with [`WindowSet::open_window`].
    pub fn new(system: W, state: S) -> Self {
        set_support(W::supports_tray);

        Self {
            windows: Vec::new(),
            system,
            state,
            app: AppLink::default(),
            quit_on_last: true,
            quit_queue: VecDeque::new(),
            quitting: false,
            stopping: false,
            locale_adopted: false,
            _share: LocaleShare::new(),
        }
    }

    /// Opens a window now.  A callback opens one with
    /// [`App::open_window`](super::App::open_window) instead.
    ///
    /// Its `on_start` callbacks run, and [`EngineEvent::WindowOpened`] is emitted, when the loop
    /// next runs.
    ///
    /// # Arguments
    ///
    /// * `engine` - The window's engine, with its `Widget`s and callbacks.
    /// * `options` - How to create the window: a [`WindowOptions`], or the backend crate's own
    ///   settings.
    ///
    /// # Returns
    ///
    /// The window's ID, the same as the engine's [`window_id`](Engine::window_id).
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWindow`] if the parent is not open, or the backend's error if it can't
    /// create the window.  The engine is dropped then.
    pub fn open_window(
        &mut self,
        mut engine: Engine<S>,
        options: impl Into<WindowOptions>,
    ) -> Result<WindowId, Error> {
        let id = engine.window_id();
        let options = options.into();

        if let Some(parent) = options.parent
            && self.index(parent).is_none()
        {
            return Err(Error::UnknownWindow { id: parent });
        }

        let backend = self.system.open(id, &options)?;

        // An application that had ended starts over.
        if !self.has_window() {
            self.quitting = false;
            self.stopping = false;
        }

        engine.join_app(self.app.clone());

        // A window a callback asked for is listed already.
        if self.app.borrow().find(id).is_none() {
            self.app.borrow_mut().add(&engine, &options);
        }

        log::debug!("[WindowSet::open_window] Opened window {id}");

        self.windows.push(OpenWindow {
            id,
            parent: options.parent,
            engine,
            surface: Surface::Window(backend),
            applied_mask: EventMask::ALL,
            queue: EventQueue::default(),
            begun: false,
            closing: false,
            last_frame: None,
            had_events: false,
        });

        Ok(id)
    }

    /// Shows an icon in the system tray.  A callback does it with
    /// [`App::open_tray`](super::App::open_tray) instead.
    ///
    /// The tray's engine runs without a window, so its actions, timers, and
    /// [`Sender`](crate::engine::Sender) work while every window is closed.  It gets
    /// [`EngineEvent::WindowOpened`] when the icon shows and [`EngineEvent::WindowClosed`] when it
    /// is taken away.  Its `Widget`s are never drawn, and its frame rate counts only while
    /// something in it is animated.
    ///
    /// The icon stays until [`Tray::close`], until a callback of the engine calls
    /// [`Ui::shutdown`](crate::engine::Ui::shutdown), or until the application ends.  It does not
    /// keep the application running by itself: see
    /// [`WindowSet::set_quit_on_last_window_closed`].
    ///
    /// # Arguments
    ///
    /// * `engine` - The tray's own engine, with the actions its menu names.
    /// * `tray` - The icon and its menu.
    ///
    /// # Returns
    ///
    /// `Ok` once the icon shows.
    ///
    /// # Errors
    ///
    /// [`Error::Backend`] if there is no tray ([`Tray::is_supported`]) or the application already
    /// has an icon in it, or the backend's error if the picture can't be loaded.
    pub fn open_tray(&mut self, mut engine: Engine<S>, tray: &Tray) -> Result<(), Error> {
        if !W::supports_tray() {
            return Err(Error::backend("there is no system tray to show an icon in"));
        }

        if self.windows.iter().any(|w| !w.surface.is_window()) {
            return Err(Error::backend("the application already has a tray icon"));
        }

        let shown = tray.content(engine.actions());

        if let Err(error) = self.system.show_tray(&shown) {
            self.system.hide_tray();
            return Err(error);
        }

        tray.reopen();
        engine.join_app(self.app.clone());
        // There is no input, and nothing here needs a tick every frame: without `TIMER`, the loop
        // sleeps until a timer is due.
        engine.set_event_mask(
            EventMask::WINDOW | EventMask::LIFECYCLE | EventMask::CUSTOM | EventMask::ENGINE,
        );

        self.windows.push(OpenWindow {
            id: engine.window_id(),
            parent: None,
            engine,
            surface: Surface::Tray(TrayBackend {
                tray: tray.clone(),
                shown,
                stale: false,
                waker: self.system.waker(),
            }),
            applied_mask: EventMask::ALL,
            queue: EventQueue::default(),
            begun: false,
            closing: false,
            last_frame: None,
            had_events: false,
        });

        Ok(())
    }

    /// Asks a window to close, as if the user had: its
    /// [`on_close_request`](Engine::on_close_request) callbacks run when the loop next does, and
    /// can keep it open.
    ///
    /// # Arguments
    ///
    /// * `id` - The window.
    ///
    /// # Returns
    ///
    /// `true` if the window is open.
    pub fn close_window(&mut self, id: WindowId) -> bool {
        let open = self.index(id).is_some();

        if open {
            self.app.borrow_mut().requests.push_back(Request::Close(id));
        }

        open
    }

    /// Finds a window.
    ///
    /// # Arguments
    ///
    /// * `id` - The window.
    ///
    /// # Returns
    ///
    /// What is known of it, or `None` if it is not open.
    pub fn window(&self, id: WindowId) -> Option<WindowInfo> {
        self.app.borrow().find(id).cloned()
    }

    /// Returns every open window.
    ///
    /// # Returns
    ///
    /// The windows, in the order they were opened.
    pub fn windows(&self) -> Vec<WindowInfo> {
        self.app.borrow().windows.clone()
    }

    /// Returns a window's engine, to reach its `Widget`s between events in the event-loop style.
    ///
    /// # Arguments
    ///
    /// * `id` - The window.
    ///
    /// # Returns
    ///
    /// The engine, or `None` if the window is not open.
    pub fn engine(&mut self, id: WindowId) -> Option<&mut Engine<S>> {
        self.index(id).map(|index| &mut self.windows[index].engine)
    }

    /// Returns a window's backend, for what only that backend offers.
    ///
    /// # Arguments
    ///
    /// * `id` - The window.
    ///
    /// # Returns
    ///
    /// The backend, or `None` if the window is not open.
    pub fn backend(&mut self, id: WindowId) -> Option<&mut W::Backend> {
        match &mut self.windows.iter_mut().find(|w| w.id == id)?.surface {
            Surface::Window(backend) => Some(backend),
            Surface::Tray(_) => None,
        }
    }

    /// Returns the window system.
    ///
    /// # Returns
    ///
    /// The system given to [`WindowSet::new`].
    pub fn system(&mut self) -> &mut W {
        &mut self.system
    }

    /// Returns the application state.
    ///
    /// # Returns
    ///
    /// The state.
    pub fn state(&self) -> &S {
        &self.state
    }

    /// Returns the application state, to change it between events.
    ///
    /// # Returns
    ///
    /// The state.
    pub fn state_mut(&mut self) -> &mut S {
        &mut self.state
    }

    /// Ends the application and returns its state.  Windows still open are destroyed without
    /// being asked or told.
    ///
    /// # Returns
    ///
    /// The state.
    pub fn into_state(self) -> S {
        self.state
    }

    /// Sets whether the loop ends when the last window closes (the default).
    ///
    /// Turn it off for a program that keeps running with no window.  It then ends when a callback
    /// calls [`Ui::quit`](crate::engine::Ui::quit), or when the user quits the whole application
    /// and no window stays open.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to end with the last window.
    pub fn set_quit_on_last_window_closed(&mut self, on: bool) {
        self.quit_on_last = on;
    }

    /// Runs the application until it ends: when the last window closes (see
    /// [`WindowSet::set_quit_on_last_window_closed`]) or a callback calls
    /// [`Ui::quit`](crate::engine::Ui::quit).
    ///
    /// # Returns
    ///
    /// The application state, after the last callback has run.
    pub fn run(mut self) -> S {
        while self.step() {}

        self.state
    }

    /// Runs one pass of the callback-style loop: opens and closes the windows that were asked
    /// for, waits for input if every window is idle, dispatches it, and draws each window whose
    /// next frame is due.  [`WindowSet::run`] calls it until it returns `false`; a test calls it
    /// directly to look at the windows in between.  In a browser (the `wasm32-unknown-emscripten`
    /// target) a pass never waits or sleeps, so the page can call it once per animation frame.
    ///
    /// # Returns
    ///
    /// `false` once the application has ended.
    pub fn step(&mut self) -> bool {
        self.settle_all();

        if self.has_ended() {
            return false;
        }

        let start = Instant::now();

        for window in &mut self.windows {
            window.engine.begin_frame(
                window.surface.backend(),
                &mut window.applied_mask,
                &mut self.state,
            );
        }

        self.sync_tray();

        let wait = self.step_wait();
        let windows = &mut self.windows;
        let state = &mut self.state;
        let quit = self.system.collect(wait, &mut |id, events| {
            if let Some(window) = windows.iter_mut().find(|w| w.id == id && w.begun) {
                window
                    .engine
                    .handle_live(window.surface.backend(), events, state);
            }
        });

        self.take_tray_choices();

        for index in 0..self.windows.len() {
            let batch = self.take_input(index);
            let window = &mut self.windows[index];

            window.had_events |= !batch.is_empty();
            window
                .engine
                .handle_batch(window.surface.backend(), batch, &mut self.state);

            // Windows can have different frame rates; one that drew too recently waits.
            let due = window
                .last_frame
                .is_none_or(|last| start.duration_since(last) >= window.engine.frame_time());

            if due {
                let had_events = std::mem::take(&mut window.had_events);
                let now = window.surface.backend().now();

                window
                    .engine
                    .advance_frame(now, had_events, &mut self.state);
                window.last_frame = Some(start);

                if window.engine.is_running() {
                    window
                        .engine
                        .draw_frame(window.surface.backend(), &mut window.applied_mask);
                }
            }

            // `Ui::quit` closes every window at once.
            if self.app.borrow().quit {
                break;
            }
        }

        if quit {
            self.ask_all_to_close();
        }

        self.settle_all();

        if self.has_ended() {
            return false;
        }

        if wait.is_none()
            && let Some(rest) = self.time_to_next_frame()
        {
            sleep(rest);
        }

        true
    }

    /// Returns the next event of any window, waiting for input as needed.
    ///
    /// This is the event-loop style for several windows.  As
    /// [`Engine::next_event_with`] does for one, it first runs the window's callbacks for the
    /// event, if it has any.  Reach the window's `Widget`s with [`WindowSet::engine`]; every
    /// window is redrawn while this method waits.
    ///
    /// # Returns
    ///
    /// The window the event belongs to and the event, or `None` once the application has ended.
    /// A window's last event is [`EngineEvent::WindowClosed`]; its engine can still be reached
    /// until the next call.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::engine::Engine;
    /// use pushrod::event::{EngineEvent, Event};
    /// use pushrod::geometry::size;
    /// use pushrod::input::InputEvent;
    /// use pushrod::window::headless::HeadlessWindows;
    /// use pushrod::window::{WindowOptions, WindowSet};
    ///
    /// let mut windows = WindowSet::new(HeadlessWindows::new(), ());
    /// let mut closed = Vec::new();
    ///
    /// for title in ["First", "Second"] {
    ///     let engine = Engine::new(size(100, 100), 60);
    ///     let id = windows
    ///         .open_window(engine, WindowOptions::new(title, size(100, 100)))
    ///         .unwrap();
    ///
    ///     windows.backend(id).unwrap().push_event(InputEvent::Quit);
    /// }
    ///
    /// while let Some((id, event)) = windows.next_event() {
    ///     if matches!(event, Event::Engine(EngineEvent::WindowClosed)) {
    ///         closed.push(id);
    ///     }
    /// }
    ///
    /// assert_eq!(closed.len(), 2);
    /// ```
    pub fn next_event(&mut self) -> Option<(WindowId, Event)> {
        loop {
            for window in self.windows.iter_mut().filter(|window| window.begun) {
                if let Some(event) = window.engine.take_queued(
                    &mut window.queue,
                    window.surface.backend(),
                    &mut self.state,
                ) {
                    return Some((window.id, event));
                }
            }

            if self.settle(Style::Events) {
                continue;
            }

            if self.has_ended() {
                return None;
            }

            let now = Instant::now();
            let mut waiting = false;

            for window in &mut self.windows {
                waiting |= window
                    .engine
                    .show_file_dialog(window.surface.backend(), &mut self.state);
                window
                    .engine
                    .draw_frame(window.surface.backend(), &mut window.applied_mask);
                waiting |= window
                    .engine
                    .tick_queued(&mut window.queue, now, &mut self.state);
            }

            if waiting || self.has_requests() {
                continue;
            }

            for window in &mut self.windows {
                window.engine.idle_queued(&mut self.state);
            }

            self.sync_tray();

            // An idle application waits long; otherwise it wakes at most once per frame.
            let wait = self.wait_time().unwrap_or_else(|| self.shortest_frame());

            if self.system.collect(Some(wait), &mut |_, _| {}) {
                self.ask_all_to_close();
            }

            self.take_tray_choices();

            for index in 0..self.windows.len() {
                let batch = self.take_input(index);

                self.windows[index].queue.push_input(batch);
            }
        }
    }

    /// Finds an open window's place in the list.
    ///
    /// # Arguments
    ///
    /// * `id` - The window.
    ///
    /// # Returns
    ///
    /// Its index, or `None` if it is not open.
    fn index(&self, id: WindowId) -> Option<usize> {
        self.windows.iter().position(|window| window.id == id)
    }

    /// Returns whether a window is open; the tray icon doesn't count.
    fn has_window(&self) -> bool {
        self.windows.iter().any(|w| w.surface.is_window())
    }

    /// Brings the system's tray icon up to date with the [`Tray`] and its engine's actions, or
    /// ends the engine if the tray was closed.
    fn sync_tray(&mut self) {
        for window in &mut self.windows {
            let Surface::Tray(shown) = &mut window.surface else {
                continue;
            };

            if !window.engine.is_running() {
                continue;
            }

            if shown.tray.is_closed() {
                window.engine.shutdown();
                continue;
            }

            let content = shown.tray.content(window.engine.actions());

            if !shown.stale && content == shown.shown {
                continue;
            }

            if let Err(error) = self.system.show_tray(&content) {
                window
                    .engine
                    .queue_engine_event(EngineEvent::Error { error });
            }

            shown.stale = false;
            shown.shown = content;
        }
    }

    /// Triggers the actions the user chose from the tray's menu.
    fn take_tray_choices(&mut self) {
        let choices = self.system.take_tray_choices();

        if choices.is_empty() {
            return;
        }

        for window in &mut self.windows {
            if let Surface::Tray(shown) = &mut window.surface {
                shown.stale = true;

                for action in &choices {
                    window.engine.trigger_action(*action);
                }
            }
        }
    }

    /// Returns whether the application has ended: no window is left, and nothing keeps it
    /// running without one.
    fn has_ended(&self) -> bool {
        self.windows.is_empty() && (self.quit_on_last || self.quitting)
    }

    /// Returns whether [`WindowSet::settle`] has something to do.
    fn has_requests(&self) -> bool {
        let app = self.app.borrow();

        app.quit
            || !app.requests.is_empty()
            || has_changes()
            || self.windows.iter().any(|w| !w.engine.is_running())
    }

    /// Returns how long the loop may block: the shortest wait of the windows, or `None` if one of
    /// them is not idle.  It does not block at all while a callback's request waits.
    fn wait_time(&self) -> Option<Duration> {
        if self.has_requests() {
            return Some(Duration::ZERO);
        }

        self.windows
            .iter()
            .map(|window| window.engine.idle_wait(window.surface.now()))
            .try_fold(NO_WINDOW_WAIT, |shortest, wait| {
                wait.map(|wait| wait.min(shortest))
            })
    }

    /// Returns how long one pass of [`WindowSet::step`] waits for input.
    ///
    /// In a browser (the `wasm32-unknown-emscripten` target) a pass never blocks: the page calls
    /// `step` once per animation frame, and the tab stops drawing and taking input while Rust
    /// waits or sleeps.  There a pass only polls, and the browser paces the frames.
    ///
    /// # Returns
    ///
    /// No wait in a browser; elsewhere, [`WindowSet::wait_time`].
    fn step_wait(&self) -> Option<Duration> {
        if cfg!(target_os = "emscripten") {
            Some(Duration::ZERO)
        } else {
            self.wait_time()
        }
    }

    /// Returns the frame time of the fastest window, at least a millisecond.
    fn shortest_frame(&self) -> Duration {
        self.windows
            .iter()
            .map(|window| window.engine.frame_time())
            .min()
            .unwrap_or(NO_WINDOW_WAIT)
            .max(Duration::from_millis(1))
    }

    /// Returns how long until the next window that is not idle draws, or `None` if one is due
    /// now or all are idle.
    fn time_to_next_frame(&self) -> Option<Duration> {
        let now = Instant::now();

        self.windows
            .iter()
            .filter(|window| window.engine.idle_wait(now).is_none())
            .map(|window| match window.last_frame {
                Some(last) => (last + window.engine.frame_time()).saturating_duration_since(now),
                None => Duration::ZERO,
            })
            .min()
            .filter(|rest| !rest.is_zero())
    }

    /// Takes one window's input from its backend.  A window with an open dialog is inert, so what
    /// would act on it is dropped; pressing, focusing, or closing it brings the dialog forward.
    ///
    /// # Arguments
    ///
    /// * `index` - The window's place in the list.
    ///
    /// # Returns
    ///
    /// The events to dispatch, in order.
    fn take_input(&mut self, index: usize) -> Vec<InputEvent> {
        let mut batch = self.windows[index].surface.backend().poll_events(None);

        let Some(dialog) = self.top_dialog(self.windows[index].id) else {
            return batch;
        };

        if batch.iter().any(wants_attention) {
            self.windows[dialog].surface.backend().raise_window();
        }

        let pressing = self.windows[index].engine.widgets().is_pressing();

        batch.retain(|event| passes_to_inert(event, pressing));
        batch
    }

    /// Finds the dialog that makes a window inert.
    ///
    /// # Arguments
    ///
    /// * `id` - The window.
    ///
    /// # Returns
    ///
    /// The index of the dialog on top: the window's own, or that dialog's, and so on; `None` if
    /// the window has none.
    fn top_dialog(&self, id: WindowId) -> Option<usize> {
        let index = self
            .windows
            .iter()
            .rposition(|window| window.parent == Some(id))?;

        // A parent is open before its dialog, so this ends.
        Some(self.top_dialog(self.windows[index].id).unwrap_or(index))
    }

    /// Asks every window to close, the newest first, so that a dialog is asked before its parent.
    fn ask_all_to_close(&mut self) {
        self.quitting = true;
        self.quit_queue = self
            .windows
            .iter()
            .rev()
            .filter(|window| window.surface.is_window())
            .map(|window| window.id)
            .collect();
    }

    /// Does everything the callbacks asked for, in the callback style.
    fn settle_all(&mut self) {
        while self.settle(Style::Callbacks) {}
    }

    /// Does the next thing that changes the windows, if there is one: closes a window that
    /// stopped, starts one that opened, or does what a callback asked for.
    ///
    /// # Arguments
    ///
    /// * `style` - How the events this causes reach the application.
    ///
    /// # Returns
    ///
    /// `true` if something was done, so there may be more to do.
    fn settle(&mut self, style: Style) -> bool {
        self.relay_changes();

        if std::mem::take(&mut self.app.borrow_mut().quit) {
            self.quitting = true;
            self.stopping = true;
            self.quit_queue.clear();

            for window in &mut self.windows {
                window.engine.shutdown();
            }
        }

        if self.close_stopped(style) || self.begin_opened() {
            return true;
        }

        let request = self.app.borrow_mut().requests.pop_front();

        if let Some(request) = request {
            self.answer(request, style);
            return true;
        }

        if let Some(id) = self.quit_queue.pop_front() {
            // A dialog that stayed open keeps its parent open too.
            if self.top_dialog(id).is_none() {
                self.ask_to_close(id, style);
            }

            return true;
        }

        if self.has_window() {
            // Everyone was asked, and someone stays: the application keeps running.
            self.quitting = false;
        } else if (self.quit_on_last || self.quitting)
            && let Some(tray) = self.windows.first_mut()
        {
            // Only the tray icon is left, and it doesn't keep the application running.
            tray.engine.shutdown();
            return true;
        }

        false
    }

    /// Tells every window of the locale and string changes the others made.
    fn relay_changes(&mut self) {
        for (by, change) in take_changes() {
            for window in self.windows.iter_mut().filter(|window| window.id != by) {
                window.engine.hear_change(&change);
            }
        }
    }

    /// Closes one window that has stopped, after its dialogs.
    ///
    /// # Arguments
    ///
    /// * `style` - How its last events reach the application.
    ///
    /// # Returns
    ///
    /// `true` if a window was closed, or its last events are waiting to be returned.
    fn close_stopped(&mut self, style: Style) -> bool {
        // Dialogs close with their parent.  They come after it in the list.
        for index in 0..self.windows.len() {
            if self.windows[index].engine.is_running() {
                continue;
            }

            let id = self.windows[index].id;

            for dialog in self.windows.iter_mut().filter(|w| w.parent == Some(id)) {
                dialog.engine.shutdown();
            }
        }

        // The last one that stopped has no dialogs left.
        let Some(index) = self
            .windows
            .iter()
            .rposition(|window| !window.engine.is_running())
        else {
            return false;
        };
        let window = &mut self.windows[index];

        if !window.closing {
            window.closing = true;
            self.app.borrow_mut().remove(window.id);

            // `on_start` never ran, so nothing that opened is closed.
            if window.begun {
                window.engine.queue_closed(window.surface.backend());
            }

            if style == Style::Events {
                return true;
            }

            window.engine.deliver_waiting(&mut self.state);
        }

        let closed = self.windows.remove(index);

        log::debug!("[WindowSet::close_stopped] Closed window {}", closed.id);

        let parent = closed.parent.and_then(|parent| self.index(parent));

        if !closed.surface.is_window() {
            self.system.hide_tray();
        }

        drop(closed);

        // The system may give the focus to another window, or to another program.
        if let Some(parent) = parent
            && self.windows[parent].engine.is_running()
        {
            self.windows[parent].surface.backend().raise_window();
        }

        true
    }

    /// Starts one window that was opened: runs its `on_start` callbacks and queues
    /// [`EngineEvent::WindowOpened`].
    ///
    /// # Returns
    ///
    /// `true` if a window was started.
    fn begin_opened(&mut self) -> bool {
        let Some(index) = self.windows.iter().position(|window| !window.begun) else {
            return false;
        };

        // The locale is shared, so it is taken from the system once, and not if the application
        // chose one through any window.  Only a window's backend knows the system's.
        let is_window = self.windows[index].surface.is_window();
        let adopt_locale = is_window
            && !self.locale_adopted
            && !self
                .windows
                .iter()
                .any(|window| window.engine.chose_locale());
        let window = &mut self.windows[index];

        self.locale_adopted |= is_window;
        window.begun = true;
        window
            .engine
            .begin(window.surface.backend(), adopt_locale, &mut self.state);
        window.engine.queue_engine_event(EngineEvent::WindowOpened);

        true
    }

    /// Does what a callback asked for.
    ///
    /// # Arguments
    ///
    /// * `request` - What to do.
    /// * `style` - How the events this causes reach the application.
    fn answer(&mut self, request: Request<S>, style: Style) {
        match request {
            Request::Open {
                engine,
                options,
                by,
            } => {
                let id = engine.window_id();

                if self.stopping {
                    self.app.borrow_mut().remove(id);
                    return;
                }

                if let Err(error) = self.open_window(*engine, options) {
                    log::warn!("[WindowSet::answer] Could not open window {id}: {error}");
                    self.app.borrow_mut().remove(id);
                    self.report(by, error);
                }
            }
            Request::OpenTray { engine, tray, by } => {
                if self.stopping {
                    return;
                }

                if let Err(error) = self.open_tray(*engine, &tray) {
                    log::warn!("[WindowSet::answer] Could not open the tray icon: {error}");
                    self.report(by, error);
                }
            }
            Request::Close(id) => self.ask_to_close(id, style),
        }
    }

    /// Tells the window that asked for something that it can't be done.
    ///
    /// # Arguments
    ///
    /// * `by` - The window; nothing happens if it closed meanwhile.
    /// * `error` - What went wrong.
    fn report(&mut self, by: WindowId, error: Error) {
        if let Some(index) = self.index(by) {
            self.windows[index]
                .engine
                .queue_engine_event(EngineEvent::Error { error });
        }
    }

    /// Asks one window to close, as the user closing it does.
    ///
    /// # Arguments
    ///
    /// * `id` - The window; nothing happens if it is not open.
    /// * `style` - How the events this causes reach the application.
    fn ask_to_close(&mut self, id: WindowId, style: Style) {
        let Some(index) = self.index(id) else {
            return;
        };
        let window = &mut self.windows[index];

        match style {
            Style::Callbacks => window.engine.dispatch(InputEvent::Quit, &mut self.state),
            Style::Events => window.queue.push_input([InputEvent::Quit]),
        }
    }
}

/// Returns whether an event on an inert window shows that the user wants to use it, so that its
/// dialog should come forward.
///
/// # Arguments
///
/// * `event` - The event.
///
/// # Returns
///
/// `true` for a press, the focus, and a close request.
fn wants_attention(event: &InputEvent) -> bool {
    matches!(
        event,
        InputEvent::MouseDown { .. }
            | InputEvent::Touch {
                phase: TouchPhase::Down,
                ..
            }
            | InputEvent::FocusChanged(true)
            | InputEvent::Quit
    )
}

/// Returns whether a window with an open dialog still receives an event.  It keeps drawing and
/// resizing, and a release that ends an earlier press goes through, so nothing stays pressed.
///
/// # Arguments
///
/// * `event` - The event.
/// * `pressing` - Whether a mouse button pressed in the window is still held.
///
/// # Returns
///
/// `true` if the event is delivered.
fn passes_to_inert(event: &InputEvent, pressing: bool) -> bool {
    match event {
        InputEvent::MouseUp { .. } => pressing,
        InputEvent::Touch { phase, .. } => !matches!(phase, TouchPhase::Down | TouchPhase::Moved),
        InputEvent::Quit
        | InputEvent::MouseDown { .. }
        | InputEvent::MouseMove { .. }
        | InputEvent::Wheel { .. }
        | InputEvent::KeyDown { .. }
        | InputEvent::Text(_)
        | InputEvent::Composition { .. }
        | InputEvent::FilesDropped { .. }
        | InputEvent::FilesHovered { position: Some(_) }
        | InputEvent::AccessAction { .. } => false,
        _ => true,
    }
}
