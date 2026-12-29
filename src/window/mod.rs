// Windows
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

//! # Windows
//!
//! An application can have several operating-system windows: documents, tool palettes,
//! inspectors, dialogs.  Each window has its own [`Engine`] (its own widget tree, widget IDs,
//! focus, timers, and title) and its own [`Backend`](crate::backend::Backend); all of them share
//! one application state `S`.  The model is written down in `docs/specs/windows.md`.
//!
//! * [`WindowId`] names a window.  Every engine has one from the moment it is created
//!   ([`Engine::window_id`]); a callback reads its own with
//!   [`Ui::window`](crate::engine::Ui::window).
//! * [`App`], from [`Ui::app`](crate::engine::Ui::app), opens, finds, and closes windows from a
//!   callback.
//! * [`WindowSet`] owns the windows and the state and runs them in one loop, on any
//!   [`WindowSystem`].  An application normally uses a backend crate's wrapper, such as
//!   `pushrod_sdl2::Application`.
//! * [`headless`] has a window system without a display, for tests.
//!
//! # Examples
//!
//! A button that opens a second window; both count in the same state:
//!
//! ```rust
//! use pushrod::prelude::*;
//! use pushrod::window::headless::HeadlessWindows;
//! use pushrod::window::{WindowOptions, WindowSet};
//!
//! let mut main: Engine<u32> = Engine::new(size(320, 200), 60);
//!
//! main.on_start(|_, ui| {
//!     let mut palette: Engine<u32> = Engine::new(size(160, 240), 60);
//!
//!     palette.on_start(|opened, _| *opened += 1);
//!     ui.app().open_window(palette, WindowOptions::new("Palette", size(160, 240)));
//! });
//!
//! let mut windows = WindowSet::new(HeadlessWindows::new(), 0);
//!
//! windows
//!     .open_window(main, WindowOptions::new("Main", size(320, 200)))
//!     .unwrap();
//! windows.step();
//!
//! assert_eq!(windows.windows().len(), 2);
//! assert_eq!(*windows.state(), 1);
//! ```

pub mod headless;
mod set;

pub use set::{LiveEvents, WindowSet, WindowSystem};

use crate::cache::WidgetCache;
use crate::desktop::tray::Tray;
use crate::engine::{Engine, Sender};
use crate::error::Error;
use crate::event::{EngineEvent, Event};
use crate::file_dialog::FileChooserStyle;
use crate::geometry::Size;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::fmt;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

/// The ID the next window gets.
static NEXT_WINDOW: AtomicU64 = AtomicU64::new(1);

/// Names one window of the application.
///
/// An ID is unique in the process and never reused, so one kept in the application state after
/// its window closed simply finds no window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WindowId(u64);

impl WindowId {
    /// Returns an ID no other window has.
    ///
    /// # Returns
    ///
    /// The ID.
    pub(crate) fn next() -> Self {
        Self(NEXT_WINDOW.fetch_add(1, Ordering::Relaxed))
    }
}

impl fmt::Display for WindowId {
    /// Writes the ID's number.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// How a window is created, for any backend.
///
/// A backend crate's own settings convert into it: `pushrod_sdl2::WindowSettings` can be given
/// wherever a `WindowOptions` is taken.
///
/// # Examples
///
/// ```rust
/// use pushrod::geometry::size;
/// use pushrod::window::WindowOptions;
///
/// let mut options = WindowOptions::new("Inspector", size(240, 400));
///
/// options.resizable = true;
/// assert_eq!(options.title, "Inspector");
/// assert_eq!(options.parent, None);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct WindowOptions {
    /// The window title.
    pub title: String,
    /// The size of the window's drawing area, in logical pixels.
    pub size: Size,
    /// Whether the window opens centered on the screen.
    pub centered: bool,
    /// Whether the user can resize the window.
    pub resizable: bool,
    /// The window this one is a dialog of.  While the dialog is open its parent is inert (it
    /// takes no pointer, key, or text input, and the user can't close it) and the dialog stays
    /// above it; other windows keep working.  A dialog closes with its parent.
    pub parent: Option<WindowId>,
}

impl WindowOptions {
    /// Creates options for a centered, fixed-size window without a parent.
    ///
    /// # Arguments
    ///
    /// * `title` - The window title.
    /// * `size` - The size of the drawing area in logical pixels.
    ///
    /// # Returns
    ///
    /// The options.
    pub fn new(title: impl Into<String>, size: Size) -> Self {
        Self {
            title: title.into(),
            size,
            centered: true,
            resizable: false,
            parent: None,
        }
    }

    /// Makes the window a dialog of another one.  See [`WindowOptions::parent`].
    ///
    /// # Arguments
    ///
    /// * `parent` - The window the dialog belongs to; a callback's own is
    ///   [`Ui::window`](crate::engine::Ui::window).
    ///
    /// # Returns
    ///
    /// The options.
    pub fn with_parent(mut self, parent: WindowId) -> Self {
        self.parent = Some(parent);
        self
    }
}

/// What the application knows of one of its windows; see [`App::window`].
#[derive(Debug, Clone)]
pub struct WindowInfo {
    id: WindowId,
    title: String,
    parent: Option<WindowId>,
    sender: Sender,
}

impl WindowInfo {
    /// Returns the window's ID.
    ///
    /// # Returns
    ///
    /// The ID.
    pub fn id(&self) -> WindowId {
        self.id
    }

    /// Returns the window's title.
    ///
    /// # Returns
    ///
    /// The title it was opened with, or the one
    /// [`Ui::set_window_title`](crate::engine::Ui::set_window_title) last gave it.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns the window this one is a dialog of.
    ///
    /// # Returns
    ///
    /// The parent's ID, or `None` for a window of its own.
    pub fn parent(&self) -> Option<WindowId> {
        self.parent
    }

    /// Returns a handle that posts custom events to the window, so a callback in one window can
    /// have another update its `Widget`s.
    ///
    /// # Returns
    ///
    /// The window's [`Sender`].
    pub fn sender(&self) -> Sender {
        self.sender.clone()
    }
}

/// Something a callback asked the application to do once it has returned.
pub(crate) enum Request<S> {
    /// Open a window.
    Open {
        /// The new window's engine.
        engine: Box<Engine<S>>,
        /// How to create the window.
        options: WindowOptions,
        /// The window whose callback asked, which hears of a failure.
        by: WindowId,
    },
    /// Show an icon in the system tray.
    OpenTray {
        /// The tray's engine.
        engine: Box<Engine<S>>,
        /// The icon and its menu.
        tray: Tray,
        /// The window whose callback asked, which hears of a failure.
        by: WindowId,
    },
    /// Close a window, after asking its close-request callbacks.
    Close(WindowId),
}

/// The part of an application its windows' callbacks can reach.
pub(crate) struct AppState<S> {
    /// The open windows, and those about to open, in the order they were opened.
    pub(crate) windows: Vec<WindowInfo>,
    /// What the callbacks asked for, in order.
    pub(crate) requests: VecDeque<Request<S>>,
    /// Whether a callback ended the application with [`Ui::quit`](crate::engine::Ui::quit).
    pub(crate) quit: bool,
    /// The file chooser style, once the application chose one through any of its windows.
    pub(crate) file_chooser_style: Option<FileChooserStyle>,
}

/// The application's window list, shared with each of its engines.
pub(crate) type AppLink<S> = Rc<RefCell<AppState<S>>>;

impl<S> Default for AppState<S> {
    /// Creates the state of an application without windows.
    ///
    /// # Returns
    ///
    /// The state.
    fn default() -> Self {
        Self {
            windows: Vec::new(),
            requests: VecDeque::new(),
            quit: false,
            file_chooser_style: None,
        }
    }
}

impl<S> AppState<S> {
    /// Finds a window.
    ///
    /// # Arguments
    ///
    /// * `id` - The window.
    ///
    /// # Returns
    ///
    /// The window, or `None` if it is not open.
    pub(crate) fn find(&self, id: WindowId) -> Option<&WindowInfo> {
        self.windows.iter().find(|window| window.id == id)
    }

    /// Adds a window to the list.
    ///
    /// # Arguments
    ///
    /// * `engine` - The window's engine.
    /// * `options` - How the window is created.
    pub(crate) fn add(&mut self, engine: &Engine<S>, options: &WindowOptions) {
        self.windows.push(WindowInfo {
            id: engine.window_id(),
            title: options.title.clone(),
            parent: options.parent,
            sender: engine.sender(),
        });
    }

    /// Removes a window from the list.
    ///
    /// # Arguments
    ///
    /// * `id` - The window.
    pub(crate) fn remove(&mut self, id: WindowId) {
        self.windows.retain(|window| window.id != id);
    }

    /// Records a window's new title.
    ///
    /// # Arguments
    ///
    /// * `id` - The window.
    /// * `title` - The title.
    pub(crate) fn rename(&mut self, id: WindowId, title: &str) {
        if let Some(window) = self.windows.iter_mut().find(|window| window.id == id) {
            window.title = title.to_string();
        }
    }
}

/// A callback's handle to the application and its windows, from
/// [`Ui::app`](crate::engine::Ui::app).
///
/// What it asks for happens after the callback returns, so no callback ever holds two engines at
/// once.  An engine that runs without an application ([`Engine::run`] or [`Engine::event_loop`]
/// on a single backend, or [`Engine::dispatch`] in a test) has no windows to offer: `window`
/// finds nothing, and `open_window` fails with [`EngineEvent::Error`].
pub struct App<'a, S> {
    widgets: &'a mut WidgetCache,
    window: WindowId,
    link: Option<&'a AppLink<S>>,
}

impl<S> fmt::Debug for App<'_, S> {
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
        f.debug_struct("App")
            .field("windows", &self.windows())
            .finish_non_exhaustive()
    }
}

impl<'a, S> App<'a, S> {
    /// Creates the handle for one callback.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The `Widget`s of the callback's window, which report a failure.
    /// * `window` - The callback's window.
    /// * `link` - The application, if the engine's window belongs to one.
    ///
    /// # Returns
    ///
    /// The handle.
    pub(crate) fn new(
        widgets: &'a mut WidgetCache,
        window: WindowId,
        link: Option<&'a AppLink<S>>,
    ) -> Self {
        Self {
            widgets,
            window,
            link,
        }
    }

    /// Opens a window after the callback returns.
    ///
    /// The new window is listed at once ([`App::window`]), so a button pressed twice quickly can
    /// tell that its window is already on the way.  It emits
    /// [`EngineEvent::WindowOpened`] to its own engine once it is open.  If it can't be opened
    /// (the backend refuses, or its parent is not open), this callback's window gets
    /// [`EngineEvent::Error`] instead.
    ///
    /// # Arguments
    ///
    /// * `engine` - The new window's engine, with its `Widget`s and callbacks.  It takes the same
    ///   application state as this one.
    /// * `options` - How to create the window: a [`WindowOptions`], or the backend crate's own
    ///   settings.
    ///
    /// # Returns
    ///
    /// The new window's ID.
    pub fn open_window(
        &mut self,
        engine: Engine<S>,
        options: impl Into<WindowOptions>,
    ) -> WindowId {
        let id = engine.window_id();
        let options = options.into();
        let Some(link) = self.link else {
            self.refuse("this engine runs without an application, so it can't open windows");

            return id;
        };
        let mut app = link.borrow_mut();

        app.add(&engine, &options);
        app.requests.push_back(Request::Open {
            engine: Box::new(engine),
            options,
            by: self.window,
        });

        id
    }

    /// Shows an icon in the system tray after the callback returns, for example when the user
    /// turns it on in the settings.  [`Tray::close`] takes it away again.
    ///
    /// If it can't be shown (there is no tray, the application already has an icon in it, or the
    /// picture can't be loaded), this callback's window gets [`EngineEvent::Error`].
    ///
    /// # Arguments
    ///
    /// * `engine` - The tray's own engine, with the actions its menu names; see
    ///   [`WindowSet::open_tray`].
    /// * `tray` - The icon and its menu.
    pub fn open_tray(&mut self, engine: Engine<S>, tray: &Tray) {
        let Some(link) = self.link else {
            self.refuse("this engine runs without an application, so it can't open a tray icon");
            return;
        };

        link.borrow_mut().requests.push_back(Request::OpenTray {
            engine: Box::new(engine),
            tray: tray.clone(),
            by: self.window,
        });
    }

    /// Reports something the callback asked for that can't be done.
    ///
    /// # Arguments
    ///
    /// * `why` - The reason.
    fn refuse(&mut self, why: &str) {
        self.widgets.queue_event(Event::Engine(EngineEvent::Error {
            error: Error::backend(why),
        }));
    }

    /// Finds a window.
    ///
    /// # Arguments
    ///
    /// * `id` - The window.
    ///
    /// # Returns
    ///
    /// What is known of it, or `None` if it is not open (any more).
    pub fn window(&self, id: WindowId) -> Option<WindowInfo> {
        self.link?.borrow().find(id).cloned()
    }

    /// Returns every open window, for example to fill a Window menu.
    ///
    /// # Returns
    ///
    /// The windows, in the order they were opened.
    pub fn windows(&self) -> Vec<WindowInfo> {
        self.link
            .map(|link| link.borrow().windows.clone())
            .unwrap_or_default()
    }

    /// Closes a window after the callback returns, as if the user had: its
    /// [`on_close_request`](Engine::on_close_request) callbacks are asked, and can keep it open.
    /// To close the callback's own window without asking, use
    /// [`Ui::shutdown`](crate::engine::Ui::shutdown).
    ///
    /// # Arguments
    ///
    /// * `id` - The window.
    ///
    /// # Returns
    ///
    /// `true` if the window is open, and so was asked to close.
    pub fn close_window(&mut self, id: WindowId) -> bool {
        let Some(link) = self.link else {
            return false;
        };
        let mut app = link.borrow_mut();
        let open = app.find(id).is_some();

        if open {
            app.requests.push_back(Request::Close(id));
        }

        open
    }
}
