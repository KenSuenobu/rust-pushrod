// Sdl3Windows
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

//! The `SDL3` [`WindowSystem`]: opens a window per engine on one shared `SDL3` context, and sorts
//! `SDL3`'s single event queue by window.

use crate::backend::Sdl3Backend;
use crate::context::SdlContext;
use crate::input::DROP_POSITION;
use crate::input::Wake;
use crate::tray::{self, SdlTray};
use pushrod::action::ActionId;
use pushrod::backend::Waker;
use pushrod::desktop::tray::TrayContent;
use pushrod::error::Error;
use pushrod::preferences::SystemPreferences;
use pushrod::window::{LiveEvents, WindowId, WindowOptions, WindowSystem};
use sdl3::event::Event;
use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::time::Duration;

/// The input sorted out for one window, until its backend is polled.
#[derive(Default)]
pub(crate) struct Inbox {
    /// The window's `SDL3` events, in order.
    pub(crate) events: Vec<Event>,
    /// The newest system preferences, if they changed.
    pub(crate) preferences: Option<SystemPreferences>,
}

/// An open window, as the event queue knows it.
struct Entry {
    id: WindowId,
    /// The `SDL3` window ID.
    sdl_id: u32,
    /// The inbox, which the window's backend owns: it goes away when the window closes.
    inbox: Weak<RefCell<Inbox>>,
}

/// Opens the windows of a [`WindowSet`](pushrod::window::WindowSet) with `SDL3`.  An application
/// uses it through [`Application`](crate::Application).
pub struct Sdl3Windows {
    // Declared first so the icon is removed before `SDL3` shuts down.
    tray: Option<SdlTray>,
    context: Rc<SdlContext>,
    entries: Vec<Entry>,
}

impl std::fmt::Debug for Sdl3Windows {
    /// Formats the value for debugging.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sdl3Windows")
            .field("open", &self.entries.len())
            .finish_non_exhaustive()
    }
}

impl Sdl3Windows {
    /// Initializes `SDL3`.
    ///
    /// # Returns
    ///
    /// The window system, without windows.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Backend`] with the `SDL3` message if it cannot be initialized.  `SDL3`
    /// allows one event queue, so it fails while an [`Sdl3Backend`] or another `Sdl3Windows`
    /// exists.
    pub fn new() -> Result<Self, Error> {
        Ok(Self {
            tray: None,
            context: SdlContext::new().map_err(Error::backend)?,
            entries: Vec::new(),
        })
    }
}

impl WindowSystem for Sdl3Windows {
    type Backend = Sdl3Backend;

    fn open(&mut self, id: WindowId, options: &WindowOptions) -> Result<Sdl3Backend, Error> {
        let inbox = Rc::new(RefCell::new(Inbox::default()));
        let backend = Sdl3Backend::open(Rc::clone(&self.context), options, Some(Rc::clone(&inbox)))
            .map_err(Error::backend)?;
        let parent = options
            .parent
            .and_then(|parent| self.entries.iter().find(|entry| entry.id == parent));

        if let Some(parent) = parent {
            backend.set_parent(parent.sdl_id);
        }

        self.entries.push(Entry {
            id,
            sdl_id: backend.sdl_window_id(),
            inbox: Rc::downgrade(&inbox),
        });

        Ok(backend)
    }

    fn collect(&mut self, wait: Option<Duration>, live: &mut LiveEvents<'_>) -> bool {
        self.entries.retain(|entry| entry.inbox.strong_count() > 0);

        let entries = &self.entries;
        let context = &self.context;
        let raw = context.gather(
            &mut |sdl_id, events| {
                if let Some(entry) = entries.iter().find(|entry| entry.sdl_id == sdl_id) {
                    live(entry.id, events);
                }
            },
            || context.poll(wait),
        );
        let windows: Vec<u32> = entries.iter().map(|entry| entry.sdl_id).collect();
        let focused = context
            .sdl
            .mouse()
            .focused_window_id()
            .or_else(|| context.sdl.keyboard().focused_window_id());
        let sorted = sort_events(raw, &windows, focused);
        let preferences = context.take_preferences();

        for (entry, events) in entries.iter().zip(sorted.windows) {
            if let Some(inbox) = entry.inbox.upgrade() {
                let mut inbox = inbox.borrow_mut();

                inbox.events.extend(events);
                inbox.preferences = preferences.or(inbox.preferences);
            }
        }

        sorted.quit
    }

    fn supports_tray() -> bool {
        tray::is_supported()
    }

    fn show_tray(&mut self, content: &TrayContent) -> Result<(), Error> {
        match &mut self.tray {
            Some(tray) => tray.update(content),
            None => {
                self.tray = Some(SdlTray::new(content, self.waker())?);
                Ok(())
            }
        }
    }

    fn hide_tray(&mut self) {
        self.tray = None;
    }

    fn take_tray_choices(&mut self) -> Vec<ActionId> {
        self.tray
            .as_mut()
            .map(SdlTray::take_choices)
            .unwrap_or_default()
    }

    fn waker(&self) -> Option<Waker> {
        self.context.waker.clone()
    }
}

/// `SDL3`'s events, sorted by window.
#[derive(Debug, PartialEq)]
struct Sorted {
    /// Each window's events, in the order of the windows given.
    windows: Vec<Vec<Event>>,
    /// Whether the user quit the whole application.
    quit: bool,
}

/// Sorts `SDL3` events by the window they belong to.
///
/// * The user closing a window stays that window's event.  A `Quit` is for the whole application:
///   `SDL3` is told not to add one when the last window closes (see `SdlContext::new`).
/// * A GPU reset names no window and goes to every one.
/// * A finger or a drop goes to the window in use when the platform doesn't name its window.
///
/// # Arguments
///
/// * `events` - The events, in order.
/// * `windows` - The `SDL3` IDs of the open windows.
/// * `focused` - The window in use, if any.
///
/// # Returns
///
/// The sorted events.  Those of a window that is already closed are dropped.
fn sort_events(
    events: impl IntoIterator<Item = Event>,
    windows: &[u32],
    focused: Option<u32>,
) -> Sorted {
    let mut sorted = Sorted {
        windows: vec![Vec::new(); windows.len()],
        quit: false,
    };
    let place = |id: Option<u32>| windows.iter().position(|window| Some(*window) == id);

    for event in events {
        let index = match &event {
            Event::Quit { .. } => {
                sorted.quit = true;
                continue;
            }
            Event::RenderTargetsReset { .. } | Event::RenderDeviceReset { .. } => {
                for window in &mut sorted.windows {
                    window.push(event.clone());
                }
                continue;
            }
            // A drag of files from the system, carried as a user event (see `hovered_event`).
            Event::User {
                window_id, type_, ..
            } if *type_ == DROP_POSITION => place(Some(*window_id)).or_else(|| place(focused)),
            // A wake-up only ends the wait.  Reading it frees what it carries.
            Event::User { .. } => {
                let _ = event.as_user_event_type::<Wake>();
                continue;
            }
            Event::FingerDown { window_id, .. }
            | Event::FingerMotion { window_id, .. }
            | Event::FingerUp { window_id, .. }
            | Event::FingerCanceled { window_id, .. }
            | Event::DropBegin { window_id, .. }
            | Event::DropFile { window_id, .. }
            | Event::DropComplete { window_id, .. } => {
                place(Some(*window_id)).or_else(|| place(focused))
            }
            _ => place(event.get_window_id()),
        };
        let Some(index) = index else {
            continue;
        };

        sorted.windows[index].push(event);
    }

    sorted
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::hovered_event;
    use sdl3::event::WindowEvent;

    /// A window event of one window.
    fn window(window_id: u32, win_event: WindowEvent) -> Event {
        Event::Window {
            timestamp: 0,
            window_id,
            win_event,
        }
    }

    /// Typed text in one window.
    fn text(window_id: u32) -> Event {
        Event::TextInput {
            timestamp: 0,
            window_id,
            text: "a".into(),
        }
    }

    const QUIT: Event = Event::Quit { timestamp: 0 };

    #[test]
    fn events_go_to_the_window_they_name() {
        let sorted = sort_events([text(7), text(5), text(9), text(5)], &[5, 7], None);

        assert_eq!(sorted.windows, [vec![text(5), text(5)], vec![text(7)]]);
        assert!(!sorted.quit);
    }

    #[test]
    fn closing_a_window_is_that_windows_event() {
        let close = window(7, WindowEvent::CloseRequested);
        let sorted = sort_events([close.clone()], &[5, 7], None);

        assert_eq!(sorted.windows, [vec![], vec![close]]);
        assert!(!sorted.quit);
    }

    #[test]
    fn a_quit_is_for_the_application() {
        assert!(sort_events([QUIT], &[5], None).quit);
        assert!(sort_events([QUIT], &[], None).quit);
    }

    #[test]
    fn a_gpu_reset_reaches_every_window() {
        let reset = Event::RenderDeviceReset { timestamp: 0 };
        let sorted = sort_events([reset.clone()], &[5, 7], None);

        assert_eq!(sorted.windows, [vec![reset.clone()], vec![reset]]);
    }

    #[test]
    fn a_drag_of_files_goes_to_the_window_it_is_over() {
        let drag = hovered_event(7, 1.0, 2.0);

        assert_eq!(
            sort_events([drag.clone()], &[5, 7], Some(5)).windows,
            [vec![], vec![drag]]
        );
    }

    #[test]
    fn events_without_a_window_go_to_the_one_in_use() {
        let finger = |window_id| Event::FingerUp {
            timestamp: 0,
            touch_id: 1,
            finger_id: 1,
            x: 0.5,
            y: 0.5,
            dx: 0.0,
            dy: 0.0,
            pressure: 0.0,
            window_id,
        };
        let drop = Event::DropComplete {
            timestamp: 0,
            window_id: 0,
        };
        let sorted = sort_events([finger(0), drop.clone()], &[5, 7], Some(7));

        assert_eq!(sorted.windows, [vec![], vec![finger(0), drop]]);
        assert_eq!(sort_events([finger(0)], &[5], None).windows, [vec![]]);
        assert_eq!(
            sort_events([finger(5)], &[5, 7], Some(7)).windows,
            [vec![finger(5)], vec![]]
        );
    }
}
