// HeadlessWindows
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

//! A [`WindowSystem`] without a display, for testing applications with several windows.
//!
//! Give it to a [`WindowSet`](super::WindowSet), script each window's input on its
//! [`HeadlessBackend`] ([`WindowSet::backend`](super::WindowSet::backend)), and run the loop a
//! pass at a time with [`WindowSet::step`](super::WindowSet::step).

use super::{LiveEvents, WindowId, WindowOptions, WindowSystem};
use crate::backend::headless::HeadlessBackend;
use crate::error::Error;
use std::time::Duration;

/// Opens pretend windows, each a [`HeadlessBackend`].
///
/// The windows stay open until they are closed.  Nothing waits for input, so a loop that has no
/// scripted way to end runs forever; queue [`InputEvent::Quit`](crate::input::InputEvent::Quit)
/// on a window's backend to close it as the user would, or set [`HeadlessWindows::quit`].
///
/// # Examples
///
/// ```rust
/// use pushrod::engine::Engine;
/// use pushrod::geometry::size;
/// use pushrod::input::InputEvent;
/// use pushrod::window::headless::HeadlessWindows;
/// use pushrod::window::{WindowOptions, WindowSet};
///
/// let mut windows = WindowSet::new(HeadlessWindows::new(), ());
/// let id = windows
///     .open_window(
///         Engine::new(size(100, 100), 60),
///         WindowOptions::new("Notes", size(100, 100)),
///     )
///     .unwrap();
///
/// windows.backend(id).unwrap().push_event(InputEvent::Quit);
///
/// assert!(!windows.step(), "the last window closed");
/// ```
#[derive(Debug, Default)]
#[non_exhaustive]
pub struct HeadlessWindows {
    /// Set it to `true` to ask the whole application to quit, as the system's Quit command does;
    /// the next pass takes it.
    pub quit: bool,
    /// While set, opening a window fails with this message, as when a system refuses one.
    pub refuse: Option<String>,
    /// The options of every window opened, in order.
    pub opened: Vec<(WindowId, WindowOptions)>,
}

impl HeadlessWindows {
    /// Creates a window system without windows.
    ///
    /// # Returns
    ///
    /// The window system.
    pub fn new() -> Self {
        Self::default()
    }
}

impl WindowSystem for HeadlessWindows {
    type Backend = HeadlessBackend;

    /// Opens a pretend window and records its options in [`HeadlessWindows::opened`].
    ///
    /// # Arguments
    ///
    /// * `id` - The window's ID.
    /// * `options` - How to create it.
    ///
    /// # Returns
    ///
    /// The window's backend.
    ///
    /// # Errors
    ///
    /// [`Error::Backend`] while [`HeadlessWindows::refuse`] is set.
    fn open(&mut self, id: WindowId, options: &WindowOptions) -> Result<HeadlessBackend, Error> {
        if let Some(message) = &self.refuse {
            return Err(Error::backend(message.clone()));
        }

        let mut backend = HeadlessBackend::new(options.size);

        backend.stay_open = true;
        self.opened.push((id, options.clone()));

        Ok(backend)
    }

    /// Returns at once: the input is scripted on each window's backend.
    ///
    /// # Arguments
    ///
    /// * `_wait` - Ignored.
    /// * `_live` - Ignored.
    ///
    /// # Returns
    ///
    /// Whether [`HeadlessWindows::quit`] was set since the last call.
    fn collect(&mut self, _wait: Option<Duration>, _live: &mut LiveEvents<'_>) -> bool {
        std::mem::take(&mut self.quit)
    }
}
