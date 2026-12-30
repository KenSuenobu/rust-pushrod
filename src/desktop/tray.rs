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

//! A tray icon: how an application that keeps running in the background (a sync tool, a timer, a
//! monitor, a chat client) stays within reach while its window is closed.
//!
//! The tray lives outside the application's window, where the operating system is in charge, so
//! Pushrod works with the system there and supplies its own artwork where it can:
//!
//! * The icon is the application's own artwork, an image resource or file, given at 1x and 2x so
//!   it is sharp at every scale factor ([`TrayIcon`]).  [`Tray::set_icon`] changes it, to show a
//!   status (syncing, paused, error).
//! * The menu is built from the same [`MenuItem`]s as the application's other menus, so its items
//!   are bound to the application's actions by name.  Choosing an item triggers the registered
//!   [`Action`](crate::action::Action) of that name
//!   ([`EngineEvent::ActionInvoked`](crate::event::EngineEvent::ActionInvoked), and its
//!   `on_action` callbacks), and emits [`Event::Triggered`](crate::event::Event::Triggered) with
//!   the name either way.
//! * A backend that reports clicks on the icon delivers them as
//!   [`EngineEvent::TrayClicked`](crate::event::EngineEvent::TrayClicked) and
//!   [`EngineEvent::TrayDoubleClicked`](crate::event::EngineEvent::TrayDoubleClicked).
//!
//! | Backend | Tray |
//! |---|---|
//! | `pushrod-sdl3` | Shown with `SDL3`'s tray API; the menu is the system's tray menu, built from the same items, because `SDL3` (3.4) reports no left click on the icon |
//! | `pushrod-sdl2` | Not supported: [`Tray::is_supported`] is `false` |
//! | Headless | Recorded, for tests; supported when the test turns it on |
//!
//! On Linux, tray support varies by desktop (some hide status icons without an extension).
//! [`Tray::is_supported`] tells an application whether the icon is shown, so it can keep its
//! window open instead.
//!
//! ```text
//!   Tray::new(icon, tooltip)      the application's artwork and tooltip
//!     -> Tray::set_menu(items)    the menu, from menu resources
//!     -> Engine::set_tray(tray)   the run loop gives it to the backend
//!     -> Tray::is_supported()     whether the icon is showing
//!     -> Tray::set_icon(icon)     a status change; shown on the next frame
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::backend::headless::HeadlessBackend;
//! use pushrod::desktop::{Tray, TrayIcon};
//! use pushrod::engine::Engine;
//! use pushrod::form::MenuItem;
//! use pushrod::geometry::size;
//! use pushrod::input::InputEvent;
//!
//! let tray = Tray::new(
//!     TrayIcon::new("assets/sync.png").with_high_density("assets/sync@2x.png"),
//!     "Sync Tool",
//! );
//!
//! tray.set_menu(vec![
//!     MenuItem::command("Pause syncing", "pause"),
//!     MenuItem::Separator,
//!     MenuItem::command("Quit", "quit"),
//! ]);
//!
//! let mut engine: Engine<()> = Engine::new(size(320, 200), 30);
//!
//! engine.set_tray(tray.clone());
//!
//! let mut backend = HeadlessBackend::new(size(320, 200));
//!
//! backend.tray_supported = true;
//! backend.push_event(InputEvent::Quit);
//! engine.run(&mut backend, ());
//!
//! assert!(tray.is_supported());
//! assert_eq!(backend.tray_tooltip.as_deref(), Some("Sync Tool"));
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use crate::form::MenuItem;

/// The scale factor from which a tray icon's high-density image is used.
const HIGH_DENSITY_SCALE: f32 = 1.5;

/// A tray icon's artwork: an image at 1x, and optionally the same picture drawn at twice the
/// size for high-density displays.
///
/// Each image is named the way every Pushrod image is: a file path, or a key from
/// [`image_data`](crate::image_data) for an image resource.  The backend picks the image for the
/// display's scale factor with [`TrayIcon::image_for_scale`].
///
/// ```rust
/// use pushrod::desktop::TrayIcon;
///
/// let icon = TrayIcon::new("assets/sync.png").with_high_density("assets/sync@2x.png");
///
/// assert_eq!(icon.image_for_scale(1.0), "assets/sync.png");
/// assert_eq!(icon.image_for_scale(2.0), "assets/sync@2x.png");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayIcon {
    /// The image at 1x.
    image: String,
    /// The image at 2x, if there is one.
    high_density: Option<String>,
}

impl TrayIcon {
    /// Builds a tray icon from one image, used at every scale factor.
    ///
    /// # Arguments
    ///
    /// * `image` - The image at 1x: a file path, or an [`image_data`](crate::image_data) key.
    ///
    /// # Returns
    ///
    /// The icon.
    pub fn new(image: &str) -> Self {
        Self {
            image: image.to_string(),
            high_density: None,
        }
    }

    /// Adds the image drawn at twice the size, used on displays with a scale factor of 1.5 or
    /// more, so the icon stays sharp there.
    ///
    /// # Arguments
    ///
    /// * `image` - The image at 2x: a file path, or an [`image_data`](crate::image_data) key.
    ///
    /// # Returns
    ///
    /// The icon.
    pub fn with_high_density(mut self, image: &str) -> Self {
        self.high_density = Some(image.to_string());
        self
    }

    /// Returns the image to show on a display with the given scale factor: the high-density
    /// image from a scale of 1.5, when there is one, and the 1x image otherwise.
    ///
    /// # Arguments
    ///
    /// * `scale` - Physical pixels per logical pixel.
    ///
    /// # Returns
    ///
    /// The image's name.
    pub fn image_for_scale(&self, scale: f32) -> &str {
        match &self.high_density {
            Some(image) if scale >= HIGH_DENSITY_SCALE => image,
            _ => &self.image,
        }
    }
}

/// What a [`Tray`] handle shares with its clones.
#[derive(Debug)]
struct TrayState {
    /// The artwork.
    icon: TrayIcon,
    /// The text shown when the pointer rests on the icon.
    tooltip: String,
    /// The menu's items.
    menu: Vec<MenuItem>,
    /// Whether the backend showed the icon the last time it was given the tray.
    supported: bool,
    /// Whether something changed since the backend was last given the tray.
    changed: bool,
}

/// An icon in the system tray, with Pushrod's own artwork, a tooltip, and a menu.  See the
/// [module documentation](self).
///
/// A `Tray` is a handle: its clones share one icon, so an application keeps a clone (in a
/// callback, a timer, its state) and calls [`Tray::set_icon`] when its status changes.  Give one
/// clone to the window with [`Engine::set_tray`](crate::engine::Engine::set_tray) or
/// [`Ui::set_tray`](crate::engine::Ui::set_tray); the run loop shows the tray, and every change,
/// before the next frame.  A tray belongs to one window.
#[derive(Clone)]
pub struct Tray {
    shared: Rc<RefCell<TrayState>>,
}

impl std::fmt::Debug for Tray {
    /// Formats the tray's icon, tooltip, menu size, and support for debugging.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = self.shared.borrow();

        f.debug_struct("Tray")
            .field("icon", &state.icon)
            .field("tooltip", &state.tooltip)
            .field("menu_items", &state.menu.len())
            .field("supported", &state.supported)
            .finish()
    }
}

impl Tray {
    /// Builds a tray icon with no menu.  It is shown once given to a window with
    /// [`Engine::set_tray`](crate::engine::Engine::set_tray).
    ///
    /// # Arguments
    ///
    /// * `icon` - The application's artwork.
    /// * `tooltip` - The text shown when the pointer rests on the icon (not every system shows
    ///   it).
    ///
    /// # Returns
    ///
    /// The tray.
    pub fn new(icon: TrayIcon, tooltip: &str) -> Self {
        Self {
            shared: Rc::new(RefCell::new(TrayState {
                icon,
                tooltip: tooltip.to_string(),
                menu: Vec::new(),
                supported: false,
                changed: true,
            })),
        }
    }

    /// Changes the artwork, for a status change (syncing, paused, error).  The run loop shows it
    /// before the next frame.
    ///
    /// # Arguments
    ///
    /// * `icon` - The new artwork.
    pub fn set_icon(&self, icon: TrayIcon) {
        let mut state = self.shared.borrow_mut();

        if state.icon != icon {
            state.icon = icon;
            state.changed = true;
        }
    }

    /// Changes the tooltip.  The run loop shows it before the next frame.
    ///
    /// # Arguments
    ///
    /// * `tooltip` - The new text.
    pub fn set_tooltip(&self, tooltip: &str) {
        let mut state = self.shared.borrow_mut();

        if state.tooltip != tooltip {
            state.tooltip = tooltip.to_string();
            state.changed = true;
        }
    }

    /// Replaces the menu.  Use the items of a menu resource
    /// ([`MenuResource::items`](crate::form::MenuResource::items)) to share the application's
    /// other menus.  Choosing a command triggers the registered action of its `action` name; a
    /// disabled command can't be chosen; a check item's mark flips each time it is chosen.
    ///
    /// # Arguments
    ///
    /// * `items` - The menu's items, top to bottom.
    pub fn set_menu(&self, items: Vec<MenuItem>) {
        let mut state = self.shared.borrow_mut();

        if state.menu != items {
            state.menu = items;
            state.changed = true;
        }
    }

    /// Returns the artwork.
    ///
    /// # Returns
    ///
    /// The icon last set.
    pub fn icon(&self) -> TrayIcon {
        self.shared.borrow().icon.clone()
    }

    /// Returns the tooltip.
    ///
    /// # Returns
    ///
    /// The text last set.
    pub fn tooltip(&self) -> String {
        self.shared.borrow().tooltip.clone()
    }

    /// Returns the menu's items.
    ///
    /// # Returns
    ///
    /// The items last set; empty when the tray has no menu.
    pub fn menu(&self) -> Vec<MenuItem> {
        self.shared.borrow().menu.clone()
    }

    /// Returns whether the icon is showing in the system tray.
    ///
    /// It is `false` on a backend without a tray (`pushrod-sdl2`), on a desktop without one (some
    /// Linux desktops hide status icons without an extension), and until the run loop has given
    /// the tray to the backend.  A tray given with
    /// [`Engine::set_tray`](crate::engine::Engine::set_tray) before the loop starts is shown
    /// before the `on_start` callbacks run, so they can read it and keep the window open when it
    /// is `false`.  [`EngineEvent::TrayUpdated`](crate::event::EngineEvent::TrayUpdated) reports
    /// it too.
    ///
    /// # Returns
    ///
    /// `true` if the icon is showing.
    pub fn is_supported(&self) -> bool {
        self.shared.borrow().supported
    }

    /// Takes the changed flag: whether the backend must be given the tray again.
    ///
    /// # Returns
    ///
    /// `true` once after each change.
    pub(crate) fn take_changed(&self) -> bool {
        std::mem::take(&mut self.shared.borrow_mut().changed)
    }

    /// Marks the tray changed, so the next pass gives it to the backend.
    pub(crate) fn mark_changed(&self) {
        self.shared.borrow_mut().changed = true;
    }

    /// Records whether the backend showed the icon.
    ///
    /// # Arguments
    ///
    /// * `supported` - What the backend answered.
    pub(crate) fn set_supported(&self, supported: bool) {
        self.shared.borrow_mut().supported = supported;
    }

    /// Returns whether the menu has an enabled command with the given action name, at any depth,
    /// so a stale choice (an item removed or disabled since the menu opened) is ignored.
    ///
    /// # Arguments
    ///
    /// * `action` - The action name.
    ///
    /// # Returns
    ///
    /// `true` if such a command exists.
    pub(crate) fn has_enabled_command(&self, action: &str) -> bool {
        has_enabled_command(&self.shared.borrow().menu, action)
    }
}

/// Looks for an enabled command with the given action name in a list of items and their
/// submenus.
///
/// # Arguments
///
/// * `items` - The items.
/// * `name` - The action name.
///
/// # Returns
///
/// `true` if such a command exists.
fn has_enabled_command(items: &[MenuItem], name: &str) -> bool {
    items.iter().any(|item| match item {
        MenuItem::Command {
            action, enabled, ..
        } => *enabled && action == name,
        MenuItem::Submenu { items, .. } => has_enabled_command(items, name),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_picks_the_image_for_the_scale() {
        let plain = TrayIcon::new("a.png");

        assert_eq!(plain.image_for_scale(2.0), "a.png");

        let both = plain.with_high_density("a@2x.png");

        assert_eq!(both.image_for_scale(1.0), "a.png");
        assert_eq!(both.image_for_scale(1.25), "a.png");
        assert_eq!(both.image_for_scale(1.5), "a@2x.png");
        assert_eq!(both.image_for_scale(3.0), "a@2x.png");
    }

    #[test]
    fn clones_share_one_tray() {
        let tray = Tray::new(TrayIcon::new("idle.png"), "Sync");
        let clone = tray.clone();

        assert!(tray.take_changed());
        clone.set_icon(TrayIcon::new("syncing.png"));
        clone.set_tooltip("Syncing");

        assert_eq!(tray.icon(), TrayIcon::new("syncing.png"));
        assert_eq!(tray.tooltip(), "Syncing");
        assert!(tray.take_changed());
        assert!(!tray.take_changed());
    }

    #[test]
    fn setting_the_same_value_changes_nothing() {
        let tray = Tray::new(TrayIcon::new("idle.png"), "Sync");

        tray.take_changed();
        tray.set_icon(TrayIcon::new("idle.png"));
        tray.set_tooltip("Sync");
        tray.set_menu(Vec::new());

        assert!(!tray.take_changed());
    }

    #[test]
    fn finds_enabled_commands_in_submenus_only() {
        let tray = Tray::new(TrayIcon::new("idle.png"), "Sync");

        tray.set_menu(vec![
            MenuItem::command("Pause", "pause"),
            MenuItem::command("Resume", "resume").with_enabled(false),
            MenuItem::Separator,
            MenuItem::submenu("More", vec![MenuItem::command("Settings…", "settings")]),
        ]);

        assert!(tray.has_enabled_command("pause"));
        assert!(tray.has_enabled_command("settings"));
        assert!(!tray.has_enabled_command("resume"));
        assert!(!tray.has_enabled_command("quit"));
    }

    #[test]
    fn unsupported_until_a_backend_shows_it() {
        let tray = Tray::new(TrayIcon::new("idle.png"), "Sync");

        assert!(!tray.is_supported());
        tray.set_supported(true);
        assert!(tray.is_supported());
        assert!(format!("{tray:?}").contains("supported: true"));
    }
}
