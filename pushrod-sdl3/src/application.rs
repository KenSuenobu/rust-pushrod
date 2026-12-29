// Application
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

//! The [`Application`]: several `SDL3` windows with one shared state, and [`run`], its one-window
//! short form.

use crate::backend::{Sdl3Backend, WindowSettings};
use crate::windows::Sdl3Windows;
use pushrod::desktop::tray::Tray;
use pushrod::engine::Engine;
use pushrod::error::Error;
use pushrod::event::Event;
use pushrod::window::{WindowId, WindowInfo, WindowOptions, WindowSet};

/// An application with any number of windows.
///
/// Each window is an operating-system window with its own [`Engine`]; all of them share the
/// application state `S`.  Open the first windows with [`Application::open_window`], then call
/// [`Application::run`] (callbacks) or [`Application::next_event`] (a loop of your own).  A
/// callback opens, finds, and closes windows with [`Ui::app`](pushrod::engine::Ui::app).
///
/// Create the `Application` before the engines: the windows share the locale and Pushrod's
/// replaced strings, which creating an engine otherwise puts back to their defaults.
///
/// With the display synchronized, each window that draws in a pass waits for the display, so
/// animating several windows at once lowers the frame rate of each.
///
/// # Examples
///
/// ```rust,no_run
/// use pushrod::prelude::*;
/// use pushrod_sdl3::{Application, WindowSettings};
///
/// # fn main() -> Result<(), Error> {
/// let mut app: Application<u32> = Application::new(0)?;
/// let mut notes = Engine::new(size(400, 300), 60);
///
/// // Any event shared by both windows works on the same count.
/// notes.on_click(0, |clicks, _ui| *clicks += 1);
///
/// app.open_window(notes, WindowSettings::new("Notes", size(400, 300)))?;
/// app.open_window(
///     Engine::new(size(200, 300), 60),
///     WindowSettings::new("Inspector", size(200, 300)),
/// )?;
///
/// let clicks = app.run();
/// # let _ = clicks;
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
pub struct Application<S> {
    windows: WindowSet<S, Sdl3Windows>,
}

impl<S> Application<S> {
    /// Initializes `SDL3`, without opening a window.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state, passed to every window's callbacks.
    ///
    /// # Returns
    ///
    /// The application.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Backend`] if `SDL3` cannot be initialized.  A process has one
    /// application at a time.
    pub fn new(state: S) -> Result<Self, Error> {
        Ok(Self {
            windows: WindowSet::new(Sdl3Windows::new()?, state),
        })
    }

    /// Opens a window.
    ///
    /// # Arguments
    ///
    /// * `engine` - The window's engine, with its `Widget`s and callbacks.
    /// * `settings` - How to create the window: a [`WindowSettings`] or a [`WindowOptions`].
    ///
    /// # Returns
    ///
    /// The window's ID, the same as the engine's [`window_id`](Engine::window_id).
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnknownWindow`] if the parent in the settings is not open, or
    /// [`Error::Backend`] if the window cannot be created.
    pub fn open_window(
        &mut self,
        engine: Engine<S>,
        settings: impl Into<WindowOptions>,
    ) -> Result<WindowId, Error> {
        self.windows.open_window(engine, settings)
    }

    /// Shows an icon with a menu in the system tray; see [`pushrod::desktop::tray`].
    ///
    /// The icon stays while no window is open, if the application may outlive its last window
    /// ([`Application::set_quit_on_last_window_closed`]).  Create it on the main thread.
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
    /// Returns [`Error::Backend`] if there is no tray or it already has the application's icon, or
    /// [`Error::Image`] if the picture can't be loaded.
    pub fn open_tray(&mut self, engine: Engine<S>, tray: &Tray) -> Result<(), Error> {
        self.windows.open_tray(engine, tray)
    }

    /// Asks a window to close, as if the user had: its
    /// [`on_close_request`](Engine::on_close_request) callbacks can keep it open.
    ///
    /// # Arguments
    ///
    /// * `id` - The window.
    ///
    /// # Returns
    ///
    /// `true` if the window is open.
    pub fn close_window(&mut self, id: WindowId) -> bool {
        self.windows.close_window(id)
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
        self.windows.window(id)
    }

    /// Returns every open window, in the order they were opened.
    ///
    /// # Returns
    ///
    /// The windows.
    pub fn windows(&self) -> Vec<WindowInfo> {
        self.windows.windows()
    }

    /// Returns a window's engine, to reach its `Widget`s between events.
    ///
    /// # Arguments
    ///
    /// * `id` - The window.
    ///
    /// # Returns
    ///
    /// The engine, or `None` if the window is not open.
    pub fn engine(&mut self, id: WindowId) -> Option<&mut Engine<S>> {
        self.windows.engine(id)
    }

    /// Returns a window's backend, for what only `SDL3` offers, such as
    /// [`save_screenshot`](Sdl3Backend::save_screenshot).
    ///
    /// # Arguments
    ///
    /// * `id` - The window.
    ///
    /// # Returns
    ///
    /// The backend, or `None` if the window is not open.
    pub fn backend(&mut self, id: WindowId) -> Option<&mut Sdl3Backend> {
        self.windows.backend(id)
    }

    /// Returns the application state.
    ///
    /// # Returns
    ///
    /// The state.
    pub fn state(&self) -> &S {
        self.windows.state()
    }

    /// Returns the application state, to change it between events.
    ///
    /// # Returns
    ///
    /// The state.
    pub fn state_mut(&mut self) -> &mut S {
        self.windows.state_mut()
    }

    /// Ends the application and returns its state, for use after the last
    /// [`Application::next_event`].  Windows still open are destroyed without being asked.
    ///
    /// # Returns
    ///
    /// The state.
    pub fn into_state(self) -> S {
        self.windows.into_state()
    }

    /// Sets whether the application ends when its last window closes (the default).
    ///
    /// Turn it off for a program that keeps running with no window.  It then ends when a callback
    /// calls [`Ui::quit`](pushrod::engine::Ui::quit), or when the user quits it (Cmd-Q on macOS)
    /// and no window stays open.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to end with the last window.
    pub fn set_quit_on_last_window_closed(&mut self, on: bool) {
        self.windows.set_quit_on_last_window_closed(on);
    }

    /// Runs the application until it ends, calling the callbacks.
    ///
    /// # Returns
    ///
    /// The application state, after the last callback has run.
    pub fn run(self) -> S {
        log::info!(
            target: crate::LOG_TARGET,
            "[application::run] Starting the event loop"
        );

        let state = self.windows.run();

        log::info!(
            target: crate::LOG_TARGET,
            "[application::run] Event loop stopped"
        );

        state
    }

    /// Runs one pass of the callback-style loop, for an application that has work of its own
    /// between passes.  [`Application::run`] calls it until it returns `false`.
    ///
    /// # Returns
    ///
    /// `false` once the application has ended.
    pub fn step(&mut self) -> bool {
        self.windows.step()
    }

    /// Returns the next event of any window, waiting for input as needed: the event-loop style
    /// for several windows.  The window's callbacks, if it has any, run first.
    ///
    /// # Returns
    ///
    /// The window and the event, or `None` once the application has ended.
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use pushrod::prelude::*;
    /// use pushrod_sdl3::{Application, WindowSettings};
    ///
    /// # fn main() -> Result<(), Error> {
    /// let mut app = Application::new(())?;
    ///
    /// for title in ["First", "Second"] {
    ///     let engine = Engine::new(size(300, 200), 60);
    ///
    ///     app.open_window(engine, WindowSettings::new(title, size(300, 200)))?;
    /// }
    ///
    /// while let Some((window, event)) = app.next_event() {
    ///     println!("window {window}: {event:?}");
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn next_event(&mut self) -> Option<(WindowId, Event)> {
        self.windows.next_event()
    }
}

/// Opens a window and runs the application until it ends: when the window is closed or a callback
/// calls `shutdown`.
///
/// It is the short form of an [`Application`] with one window.  Callbacks may open more windows
/// with [`Ui::app`](pushrod::engine::Ui::app); the application then ends with the last one.
///
/// It takes the same arguments as `pushrod_sdl2::run`, so an application moves to `SDL3` by
/// depending on `pushrod-sdl3` and calling this function instead:
///
/// ```rust,no_run
/// use pushrod::prelude::*;
/// use pushrod_sdl3::WindowSettings;
/// use pushrod_widgets::prelude::*;
///
/// # fn main() -> Result<(), Error> {
/// let mut engine: Engine<u32> = Engine::new(size(400, 300), 60);
/// let button = engine.add_widget(Button::new("Press").at(20, 20).size(100, 26));
///
/// engine.on_click(button, |clicks, _ui| *clicks += 1);
///
/// let clicks = pushrod_sdl3::run(engine, WindowSettings::new("My app", size(400, 300)), 0)?;
///
/// println!("{clicks}");
/// # Ok(())
/// # }
/// ```
///
/// # Arguments
///
/// * `engine` - The engine holding the `Widget`s and callbacks.
/// * `settings` - How to create the window.
/// * `state` - The application state, passed to every callback.
///
/// # Returns
///
/// The application state, after the last callback has run.
///
/// # Errors
///
/// Returns [`Error::Backend`] if the window cannot be created (see [`Sdl3Backend::new`]).
/// Failures after that point do not stop the loop; they arrive as
/// [`EngineEvent::Error`](pushrod::event::EngineEvent::Error).
pub fn run<S>(engine: Engine<S>, settings: WindowSettings, state: S) -> Result<S, Error> {
    let mut app = Application::new(state)?;

    app.open_window(engine, settings)?;

    Ok(app.run())
}
