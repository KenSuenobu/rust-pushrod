// Tray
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

//! # Tray icon
//!
//! A [`Tray`] is an icon in the system tray (the notification area on Windows, the menu bar on
//! macOS, the status icons on Linux) with a menu, so that a program can be reached while all its
//! windows are closed.
//!
//! The tray has an [`Engine`](crate::engine::Engine) of its own, without a window.  Its actions
//! are what the menu runs, and its timers and [`Sender`](crate::engine::Sender) keep working
//! while no window is open:
//!
//! ```text
//!   MenuResource           the menu: labels, separators, submenus, action names
//!     + Engine's actions   label, enabled and checked state, on_action callbacks
//!     = the tray's menu    choosing an item triggers its action
//! ```
//!
//! Open it with [`App::open_tray`](crate::window::App::open_tray) from a callback, or with the
//! backend crate's `Application::open_tray` before the loop runs.  Keep a clone of the `Tray` in
//! the application state to change the icon from any callback.
//!
//! The system draws the menu.  [`EngineEvent::ActionInvoked`](crate::event::EngineEvent) reports
//! each choice, as it does for any control bound to an action.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::action::Action;
//! use pushrod::desktop::tray::Tray;
//! use pushrod::form::{MenuItem, MenuKind, MenuResource};
//! use pushrod::prelude::*;
//!
//! // The tray's engine draws nothing, so its size doesn't matter.
//! let mut engine: Engine<u32> = Engine::new(size(1, 1), 30);
//! let pause = engine.add_action(Action::new("Pause syncing").named("pause"));
//!
//! engine.on_action(pause, |pauses, _ui| *pauses += 1);
//!
//! let tray = Tray::new("assets/tray/idle.png", "Sync Tool").menu(MenuResource::new(
//!     MenuKind::Context,
//!     vec![
//!         MenuItem::command("Pause syncing", "pause"),
//!         MenuItem::Separator,
//!         MenuItem::command("Quit", "quit"),
//!     ],
//! ));
//!
//! // Later, from any callback:
//! tray.set_icon("assets/tray/paused.png");
//! ```

use crate::action::{ActionId, Actions};
use crate::backend::{Backend, Waker};
use crate::color::Color;
use crate::event::{EngineEvent, EventMask};
use crate::form::{MenuItem, MenuResource};
use crate::geometry::{Rect, Size};
use crate::input::{InputEvent, TextInputPurpose};
use crate::paint::{CachePolicy, Painter, parse_mnemonic};
use crate::widget::WidgetId;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

thread_local! {
    /// Asks the current application's window system whether there is a tray.
    static SUPPORTED: Cell<fn() -> bool> = const { Cell::new(|| false) };
}

/// Notes how to ask the application's window system for a tray, for [`Tray::is_supported`].
///
/// # Arguments
///
/// * `supported` - The window system's `supports_tray`.
pub(crate) fn set_support(supported: fn() -> bool) {
    SUPPORTED.set(supported);
}

/// What a [`Tray`] and its clones share.
#[derive(Debug, Default)]
struct Shared {
    icon: String,
    tooltip: String,
    items: Vec<MenuItem>,
    /// Whether [`Tray::close`] was called since the tray was opened.
    closed: bool,
}

/// An icon in the system tray, with a tooltip and a menu.
///
/// It is a handle: clones name the same icon, so the application state can keep one while the
/// application shows it.  An application has one tray icon at a time.  See the
/// [module documentation](self) for an example.
#[derive(Debug, Clone)]
pub struct Tray {
    shared: Rc<RefCell<Shared>>,
}

impl Tray {
    /// Describes a tray icon without a menu.  Nothing shows until it is opened.
    ///
    /// # Arguments
    ///
    /// * `icon` - The picture: an image file's path, an image resource's
    ///   [`key`](crate::resource::ImageHandle::key), or an [`image_data`](crate::image_data) key.
    ///   The system scales it to its tray, so give one square picture big enough for a 2x
    ///   display: 44 by 44 pixels on macOS, 32 by 32 or more elsewhere.
    /// * `tooltip` - The text shown while the pointer rests on the icon.  Linux shows none.
    ///
    /// # Returns
    ///
    /// The tray.
    pub fn new(icon: impl Into<String>, tooltip: impl Into<String>) -> Self {
        Self {
            shared: Rc::new(RefCell::new(Shared {
                icon: icon.into(),
                tooltip: tooltip.into(),
                ..Shared::default()
            })),
        }
    }

    /// Sets the menu a click on the icon opens.
    ///
    /// Each command names an action of the tray's engine
    /// ([`Action::named`](crate::action::Action::named)) and follows it: the item shows the
    /// action's label, and is enabled and checked as the action is.  A command whose action the
    /// engine doesn't have is shown disabled.
    ///
    /// # Arguments
    ///
    /// * `menu` - The menu, built in code or loaded from a resource file
    ///   ([`Resources::menu`](crate::resource::Resources::menu)).
    ///
    /// # Returns
    ///
    /// The tray.
    pub fn menu(self, menu: MenuResource) -> Self {
        self.shared.borrow_mut().items = menu.items;
        self
    }

    /// Returns whether the icon can be shown, so an application without a tray can keep a window
    /// open instead.  Ask after creating the application.
    ///
    /// # Returns
    ///
    /// `false` with a backend that has no tray (`pushrod-sdl2`), on a system without one, and
    /// before an application exists.  On Linux it is `true` when the libraries for status icons
    /// are installed; a desktop that hides those icons, such as GNOME without an extension, can't
    /// be told apart.
    pub fn is_supported() -> bool {
        SUPPORTED.get()()
    }

    /// Changes the picture, for example to show that the program is paused.
    ///
    /// If the picture can't be loaded, the icon stays as it was and the tray's engine gets
    /// [`EngineEvent::Error`].
    ///
    /// # Arguments
    ///
    /// * `icon` - The picture, as in [`Tray::new`].
    pub fn set_icon(&self, icon: impl Into<String>) {
        self.shared.borrow_mut().icon = icon.into();
    }

    /// Changes the text shown while the pointer rests on the icon.
    ///
    /// # Arguments
    ///
    /// * `tooltip` - The new text.
    pub fn set_tooltip(&self, tooltip: impl Into<String>) {
        self.shared.borrow_mut().tooltip = tooltip.into();
    }

    /// Takes the icon out of the tray, which ends the tray's engine.  The tray can be opened again
    /// with a new engine.
    pub fn close(&self) {
        self.shared.borrow_mut().closed = true;
    }

    /// Returns whether [`Tray::close`] was called since the tray was opened.
    ///
    /// # Returns
    ///
    /// `true` if the icon should go away.
    pub(crate) fn is_closed(&self) -> bool {
        self.shared.borrow().closed
    }

    /// Forgets an earlier [`Tray::close`], as the tray opens.
    pub(crate) fn reopen(&self) {
        self.shared.borrow_mut().closed = false;
    }

    /// Works out what the system should show now.
    ///
    /// # Arguments
    ///
    /// * `actions` - The actions of the tray's engine.
    ///
    /// # Returns
    ///
    /// The icon, tooltip, and menu.
    pub(crate) fn content(&self, actions: &Actions) -> TrayContent {
        let shared = self.shared.borrow();

        TrayContent {
            icon: shared.icon.clone(),
            tooltip: shared.tooltip.clone(),
            items: resolve(&shared.items, actions),
        }
    }
}

/// Gives each menu item the state of its action.
///
/// # Arguments
///
/// * `items` - The menu's items.
/// * `actions` - The actions of the tray's engine.
///
/// # Returns
///
/// The items to show.
fn resolve(items: &[MenuItem], actions: &Actions) -> Vec<TrayItem> {
    items
        .iter()
        .map(|item| match item {
            MenuItem::Command { label, action, .. } => {
                let found = actions
                    .find_by_name(action)
                    .and_then(|action| actions.get(action));

                TrayItem::Command {
                    label: parse_mnemonic(found.map_or(label, |action| &action.label)).0,
                    action: found.map(|action| action.id),
                    enabled: found.is_some_and(|action| action.enabled),
                    checked: found
                        .filter(|action| action.checkable)
                        .map(|action| action.checked),
                }
            }
            MenuItem::Separator => TrayItem::Separator,
            MenuItem::Submenu { label, items } => TrayItem::Submenu {
                label: parse_mnemonic(label).0,
                items: resolve(items, actions),
            },
        })
        .collect()
}

/// What a backend shows in the system tray; see
/// [`WindowSystem::show_tray`](crate::window::WindowSystem::show_tray).  Only a backend crate
/// needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TrayContent {
    /// The picture: an [`image_data`](crate::image_data) key or a file's path.
    pub icon: String,
    /// The text shown while the pointer rests on the icon.
    pub tooltip: String,
    /// The menu, top to bottom; empty for an icon without one.
    pub items: Vec<TrayItem>,
}

/// One item of the tray's menu, as a backend shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TrayItem {
    /// An item that runs an action.
    #[non_exhaustive]
    Command {
        /// The text shown.
        label: String,
        /// The action to report when the user chooses the item
        /// ([`WindowSystem::take_tray_choices`](crate::window::WindowSystem::take_tray_choices));
        /// `None` if the tray's engine doesn't have it.
        action: Option<ActionId>,
        /// Whether the item can be chosen.
        enabled: bool,
        /// Whether a check mark shows; `None` for an item that never has one.
        checked: Option<bool>,
    },
    /// A divider line.
    Separator,
    /// An item that opens a submenu.
    #[non_exhaustive]
    Submenu {
        /// The text shown.
        label: String,
        /// The submenu's items.
        items: Vec<TrayItem>,
    },
}

/// The backend of a tray's engine, which has no window: it draws nothing and has no input.
pub(crate) struct TrayBackend {
    /// The icon the engine belongs to.
    pub(crate) tray: Tray,
    /// What the system was last told to show.
    pub(crate) shown: TrayContent,
    /// Whether the system's menu may differ from `shown`: choosing a check item flips the
    /// system's check mark, whatever the action does.
    pub(crate) stale: bool,
    /// Wakes the loop from another thread.
    pub(crate) waker: Option<Waker>,
}

impl Backend for TrayBackend {
    /// Returns [`CachePolicy::TextureCache`]; nothing is cached.
    ///
    /// # Returns
    ///
    /// The policy.
    fn cache_policy(&self) -> CachePolicy {
        CachePolicy::TextureCache
    }

    /// Returns a size of one pixel.
    ///
    /// # Returns
    ///
    /// The size.
    fn window_size(&self) -> Size {
        Size::new(1, 1)
    }

    /// Does nothing: there is no window.
    ///
    /// # Arguments
    ///
    /// * `_size` - Ignored.
    fn resize_window(&mut self, _size: Size) {}

    /// Does nothing: there is no input.
    ///
    /// # Arguments
    ///
    /// * `_mask` - Ignored.
    fn set_event_mask(&mut self, _mask: EventMask) {}

    /// Does nothing: there is no text input.
    ///
    /// # Arguments
    ///
    /// * `_active` - Ignored.
    /// * `_purpose` - Ignored.
    fn set_text_input(&mut self, _active: bool, _purpose: TextInputPurpose) {}

    /// Returns no input.
    ///
    /// # Arguments
    ///
    /// * `_wait` - Ignored: this returns at once.
    ///
    /// # Returns
    ///
    /// An empty list.
    fn poll_events(&mut self, _wait: Option<Duration>) -> Vec<InputEvent> {
        Vec::new()
    }

    /// Returns the window system's waker.
    ///
    /// # Returns
    ///
    /// The waker, if the window system has one.
    fn waker(&self) -> Option<Waker> {
        self.waker.clone()
    }

    /// Paints nothing.
    ///
    /// # Arguments
    ///
    /// * `_id` - Ignored.
    /// * `_size` - Ignored.
    /// * `_paint` - Never called.
    fn paint_widget(
        &mut self,
        _id: WidgetId,
        _size: Size,
        _paint: &mut dyn FnMut(&mut dyn Painter),
    ) {
    }

    /// Measures nothing.
    ///
    /// # Arguments
    ///
    /// * `_measure` - Never called.
    fn measure(&mut self, _measure: &mut dyn FnMut(&mut dyn Painter)) {}

    /// Draws nothing.
    ///
    /// # Arguments
    ///
    /// * `_clear` - Ignored.
    fn begin_frame(&mut self, _clear: Color) {}

    /// Draws nothing.
    ///
    /// # Arguments
    ///
    /// * `_id` - Ignored.
    /// * `_source` - Ignored.
    /// * `_dest` - Ignored.
    fn draw_widget(&mut self, _id: WidgetId, _source: Rect, _dest: Rect) {}

    /// Shows nothing.
    fn present(&mut self) {}

    /// Returns no notices.
    ///
    /// # Returns
    ///
    /// An empty list.
    fn take_notices(&mut self) -> Vec<EngineEvent> {
        Vec::new()
    }

    /// Returns no text: the clipboard belongs to the windows.
    ///
    /// # Returns
    ///
    /// `None`.
    fn clipboard_text(&mut self) -> Option<String> {
        None
    }

    /// Returns `false`.
    ///
    /// # Returns
    ///
    /// `false`.
    fn has_clipboard_text(&mut self) -> bool {
        false
    }

    /// Does nothing.
    ///
    /// # Arguments
    ///
    /// * `_text` - Ignored.
    fn set_clipboard_text(&mut self, _text: &str) {}

    /// Refuses: only a window opens addresses.
    ///
    /// # Arguments
    ///
    /// * `url` - The address.
    ///
    /// # Returns
    ///
    /// Always an error, which says what to do instead.
    fn open_url(&mut self, url: &str) -> Result<(), String> {
        Err(format!(
            "the tray's engine can't open {url}; open it from a window's callback"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::form::MenuKind;

    #[test]
    fn items_follow_their_actions() {
        let mut actions = Actions::default();
        let pause = actions.add(Action::new("_Resume").named("pause").checkable(true));
        let tray = Tray::new("icon", "Tip").menu(MenuResource::new(
            MenuKind::Context,
            vec![
                MenuItem::command("Pause", "pause"),
                MenuItem::Separator,
                MenuItem::submenu("_More", vec![MenuItem::command("_Lost", "missing")]),
            ],
        ));

        assert_eq!(
            tray.content(&actions).items,
            [
                TrayItem::Command {
                    label: "Resume".into(),
                    action: Some(pause),
                    enabled: true,
                    checked: Some(true),
                },
                TrayItem::Separator,
                TrayItem::Submenu {
                    label: "More".into(),
                    items: vec![TrayItem::Command {
                        label: "Lost".into(),
                        action: None,
                        enabled: false,
                        checked: None,
                    }],
                },
            ]
        );
    }

    #[test]
    fn clones_name_the_same_icon() {
        let tray = Tray::new("idle", "Idle");
        let kept = tray.clone();

        kept.set_icon("paused");
        kept.set_tooltip("Paused");

        let content = tray.content(&Actions::default());

        assert_eq!((&*content.icon, &*content.tooltip), ("paused", "Paused"));
    }
}
