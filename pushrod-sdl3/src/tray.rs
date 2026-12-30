// pushrod-sdl3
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

//! The tray icon ([`pushrod::desktop::Tray`]) on `SDL3`'s tray API, which `SDL3` has had since
//! 3.2 and the safe `sdl3` crate does not wrap yet.
//!
//! The icon is the application's own artwork, the image for the window's scale factor.  `SDL3`
//! 3.4 reports no left click on the icon, so the menu is the system's tray menu, built from the
//! same items as the application's other menus.  Choosing an entry queues the item's action
//! name, which [`SdlTray::take_events`] hands to the engine as
//! [`InputEvent::TrayItemChosen`], and wakes a waiting loop.
//!
//! When the desktop has no tray (on Linux, without the AppIndicator library or a status icon
//! host), `SDL_CreateTray` fails, and the tray is reported as unsupported.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_void};
use std::rc::Rc;

use pushrod::accessibility::strip_mnemonic;
use pushrod::backend::Waker;
use pushrod::desktop::Tray;
use pushrod::form::MenuItem;
use pushrod::input::InputEvent;
use sdl3::sys::surface::SDL_Surface;
use sdl3::sys::tray::{
    SDL_CreateTray, SDL_CreateTrayMenu, SDL_CreateTraySubmenu, SDL_DestroyTray, SDL_GetTrayEntries,
    SDL_GetTrayMenu, SDL_InsertTrayEntryAt, SDL_RemoveTrayEntry, SDL_SetTrayEntryCallback,
    SDL_SetTrayIcon, SDL_SetTrayTooltip, SDL_Tray, SDL_TrayEntry, SDL_TrayEntryFlags, SDL_TrayMenu,
};

use crate::image_cache::load_surface;

/// The menu choices waiting for the engine, by action name.
type Chosen = Rc<RefCell<Vec<String>>>;

/// What one menu entry's callback needs.  Kept behind an `Rc`, so its address stays the same
/// while the entry lives.
struct EntryTarget {
    /// The command's action name.
    action: String,
    /// Where the choice is queued.
    chosen: Chosen,
    /// Wakes the loop, so a choice is handled at once even while the loop waits.
    wake: Option<Waker>,
}

/// The tray icon this backend shows.
pub(crate) struct SdlTray {
    /// The `SDL3` tray; never null.
    raw: *mut SDL_Tray,
    /// The menu items as last built, so the menu is rebuilt only when they change.
    menu: Vec<MenuItem>,
    /// The targets of the entries' callbacks, kept until the entries are removed.
    targets: Vec<Rc<EntryTarget>>,
    /// The menu choices waiting for the engine.
    chosen: Chosen,
    /// Wakes the loop when an entry is chosen.
    wake: Option<Waker>,
}

impl std::fmt::Debug for SdlTray {
    /// Formats the tray's menu size and waiting choices for debugging.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SdlTray")
            .field("menu_items", &self.menu.len())
            .field("chosen", &self.chosen.borrow().len())
            .finish()
    }
}

impl SdlTray {
    /// Creates the tray icon and its menu.
    ///
    /// # Arguments
    ///
    /// * `tray` - What to show.
    /// * `scale` - The window's scale factor, which picks the image.
    /// * `wake` - Wakes the loop when an entry is chosen.
    ///
    /// # Returns
    ///
    /// The tray icon.
    ///
    /// # Errors
    ///
    /// Returns `SDL3`'s message when the desktop has no tray.
    pub(crate) fn create(tray: &Tray, scale: f32, wake: Option<Waker>) -> Result<Self, String> {
        let icon = load_icon(tray, scale);
        let tooltip = c_text(&tray.tooltip());
        let surface = icon
            .as_ref()
            .map_or(std::ptr::null_mut(), |surface| surface.raw());

        // SAFETY: called on the main thread, where the backend lives; the surface (or null) and
        // the tooltip outlive the call, and `SDL3` copies both.
        let raw = unsafe { SDL_CreateTray(surface, tooltip.as_ptr()) };

        if raw.is_null() {
            return Err(sdl_error());
        }

        let mut created = Self {
            raw,
            menu: Vec::new(),
            targets: Vec::new(),
            chosen: Chosen::default(),
            wake,
        };

        created.build_menu(tray.menu());
        Ok(created)
    }

    /// Changes the icon, the tooltip, and (when it changed) the menu to the tray's.
    ///
    /// # Arguments
    ///
    /// * `tray` - What to show.
    /// * `scale` - The window's scale factor, which picks the image.
    pub(crate) fn update(&mut self, tray: &Tray, scale: f32) {
        let icon = load_icon(tray, scale);
        let tooltip = c_text(&tray.tooltip());
        let surface: *mut SDL_Surface = icon
            .as_ref()
            .map_or(std::ptr::null_mut(), |surface| surface.raw());

        // SAFETY: `raw` is a live tray created on this thread; `SDL3` copies the surface and the
        // tooltip, which outlive the calls.
        unsafe {
            SDL_SetTrayIcon(self.raw, surface);
            SDL_SetTrayTooltip(self.raw, tooltip.as_ptr());
        }

        let menu = tray.menu();

        if menu != self.menu {
            self.build_menu(menu);
        }
    }

    /// Takes the menu choices made since the last call.
    ///
    /// # Returns
    ///
    /// One [`InputEvent::TrayItemChosen`] for each, in order.
    pub(crate) fn take_events(&self) -> Vec<InputEvent> {
        self.chosen
            .borrow_mut()
            .drain(..)
            .map(|action| InputEvent::TrayItemChosen { action })
            .collect()
    }

    /// Replaces the menu's entries with the items.
    ///
    /// # Arguments
    ///
    /// * `items` - The menu's items.
    fn build_menu(&mut self, items: Vec<MenuItem>) {
        // SAFETY: `raw` is a live tray created on this thread.
        let menu = unsafe {
            let existing = SDL_GetTrayMenu(self.raw);

            if existing.is_null() {
                SDL_CreateTrayMenu(self.raw)
            } else {
                existing
            }
        };

        if menu.is_null() {
            log::warn!(
                target: crate::LOG_TARGET,
                "[tray::build_menu] Could not create the tray menu: {}",
                sdl_error()
            );
            return;
        }

        clear_menu(menu);
        // The entries that pointed at the old targets are gone.
        self.targets.clear();
        self.add_items(menu, &items);
        self.menu = items;
    }

    /// Adds entries for items, and their submenus, to the end of a menu.
    ///
    /// # Arguments
    ///
    /// * `menu` - The `SDL3` menu.
    /// * `items` - The items.
    fn add_items(&mut self, menu: *mut SDL_TrayMenu, items: &[MenuItem]) {
        for item in items {
            match item {
                MenuItem::Command {
                    label,
                    action,
                    enabled,
                    checkable,
                    checked,
                    ..
                } => {
                    let flags = command_flags(*enabled, *checkable, *checked);
                    let entry = insert_entry(menu, Some(label), flags);

                    if !entry.is_null() {
                        self.connect(entry, action);
                    }
                }
                MenuItem::Separator => {
                    insert_entry(menu, None, SDL_TrayEntryFlags::BUTTON);
                }
                MenuItem::Submenu { label, items, .. } => {
                    let entry = insert_entry(menu, Some(label), SDL_TrayEntryFlags::SUBMENU);

                    if entry.is_null() {
                        continue;
                    }

                    // SAFETY: `entry` was just created with the submenu flag on this thread.
                    let submenu = unsafe { SDL_CreateTraySubmenu(entry) };

                    if !submenu.is_null() {
                        self.add_items(submenu, items);
                    }
                }
                _ => {}
            }
        }
    }

    /// Makes choosing an entry queue its action name.
    ///
    /// # Arguments
    ///
    /// * `entry` - The entry.
    /// * `action` - The command's action name.
    fn connect(&mut self, entry: *mut SDL_TrayEntry, action: &str) {
        let target = Rc::new(EntryTarget {
            action: action.to_string(),
            chosen: Rc::clone(&self.chosen),
            wake: self.wake.clone(),
        });
        let userdata = Rc::as_ptr(&target).cast_mut().cast::<c_void>();

        // SAFETY: `entry` is a live entry; the target is shared and kept in `targets` until the
        // entry is removed (`build_menu`) or the tray destroyed (`Drop`), so the pointer stays
        // valid for as long as `SDL3` may call back with it.
        unsafe { SDL_SetTrayEntryCallback(entry, Some(entry_chosen), userdata) };
        self.targets.push(target);
    }
}

impl Drop for SdlTray {
    /// Destroys the tray, with its menu, before the callback targets are freed.
    fn drop(&mut self) {
        // SAFETY: `raw` is a live tray created on this thread, destroyed only here.
        unsafe { SDL_DestroyTray(self.raw) };
    }
}

/// Called by `SDL3`, on the main thread while it pumps events, when an entry is chosen.
///
/// # Arguments
///
/// * `userdata` - The entry's [`EntryTarget`].
/// * `_entry` - The entry.
unsafe extern "C" fn entry_chosen(userdata: *mut c_void, _entry: *mut SDL_TrayEntry) {
    if userdata.is_null() {
        return;
    }

    // SAFETY: `userdata` is the `EntryTarget` given in `SdlTray::connect`, alive until the
    // entry is removed or the tray destroyed, after which `SDL3` no longer calls back.
    let target = unsafe { &*userdata.cast::<EntryTarget>() };

    // Never panic across the C boundary: a choice made while the queue is borrowed is dropped.
    if let Ok(mut chosen) = target.chosen.try_borrow_mut() {
        chosen.push(target.action.clone());
    }

    if let Some(wake) = &target.wake {
        wake();
    }
}

/// Returns the flags of a command's entry.
///
/// # Arguments
///
/// * `enabled` - Whether it can be chosen.
/// * `checkable` - Whether it is a check item.
/// * `checked` - Whether a check item starts checked.
///
/// # Returns
///
/// The flags.
fn command_flags(enabled: bool, checkable: bool, checked: bool) -> SDL_TrayEntryFlags {
    let mut flags = if checkable {
        SDL_TrayEntryFlags::CHECKBOX
    } else {
        SDL_TrayEntryFlags::BUTTON
    };

    if checkable && checked {
        flags = SDL_TrayEntryFlags(flags.0 | SDL_TrayEntryFlags::CHECKED.0);
    }

    if !enabled {
        flags = SDL_TrayEntryFlags(flags.0 | SDL_TrayEntryFlags::DISABLED.0);
    }

    flags
}

/// Adds an entry to the end of a menu.
///
/// # Arguments
///
/// * `menu` - The `SDL3` menu.
/// * `label` - The label, with any `_` mnemonic marker (removed, as the system menu has its
///   own), or `None` for a separator.
/// * `flags` - The entry's flags.
///
/// # Returns
///
/// The entry, or null if `SDL3` could not add it.
fn insert_entry(
    menu: *mut SDL_TrayMenu,
    label: Option<&str>,
    flags: SDL_TrayEntryFlags,
) -> *mut SDL_TrayEntry {
    let text = label.map(|label| c_text(&strip_mnemonic(label)));
    let pointer = text.as_ref().map_or(std::ptr::null(), |text| text.as_ptr());

    // SAFETY: `menu` is a live menu of a tray created on this thread; the label (or null, for a
    // separator) outlives the call, and `SDL3` copies it.
    let entry = unsafe { SDL_InsertTrayEntryAt(menu, -1, pointer, flags) };

    if entry.is_null() {
        log::warn!(
            target: crate::LOG_TARGET,
            "[tray::insert_entry] Could not add {label:?} to the tray menu: {}",
            sdl_error()
        );
    }

    entry
}

/// Removes every entry of a menu, with their submenus.
///
/// # Arguments
///
/// * `menu` - The `SDL3` menu.
fn clear_menu(menu: *mut SDL_TrayMenu) {
    loop {
        let mut count = 0;

        // SAFETY: `menu` is a live menu; the returned array is read before the menu changes.
        let first = unsafe {
            let entries = SDL_GetTrayEntries(menu, &mut count);

            if entries.is_null() || count <= 0 {
                break;
            }

            *entries
        };

        if first.is_null() {
            break;
        }

        // SAFETY: `first` is a live entry of the menu; removing it frees it and its submenu.
        unsafe { SDL_RemoveTrayEntry(first.cast_mut()) };
    }
}

/// Loads the tray's image for the scale factor.  An image that can't be loaded is logged, and
/// the icon is shown without artwork.
///
/// # Arguments
///
/// * `tray` - The tray.
/// * `scale` - The window's scale factor.
///
/// # Returns
///
/// The image, or `None` if it could not be loaded.
fn load_icon(tray: &Tray, scale: f32) -> Option<sdl3::surface::Surface<'static>> {
    let icon = tray.icon();
    let image = icon.image_for_scale(scale);

    load_surface(image)
        .inspect_err(|error| {
            log::warn!(
                target: crate::LOG_TARGET,
                "[tray::load_icon] Could not load the tray icon {image:?}: {error}"
            );
        })
        .ok()
}

/// Converts text for `SDL3`, dropping any NUL characters, which C strings can't hold.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// The C string.
fn c_text(text: &str) -> CString {
    CString::new(text.replace('\0', "")).unwrap_or_default()
}

/// Returns `SDL3`'s last error message.
///
/// # Returns
///
/// The message.
fn sdl_error() -> String {
    // SAFETY: `SDL_GetError` always returns a valid, NUL-terminated string owned by `SDL3`.
    unsafe { CStr::from_ptr(sdl3::sys::error::SDL_GetError()) }
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_flags_follow_the_item() {
        assert_eq!(
            command_flags(true, false, false).0,
            SDL_TrayEntryFlags::BUTTON.0
        );
        assert_eq!(
            command_flags(false, false, false).0,
            SDL_TrayEntryFlags::BUTTON.0 | SDL_TrayEntryFlags::DISABLED.0
        );
        assert_eq!(
            command_flags(true, true, true).0,
            SDL_TrayEntryFlags::CHECKBOX.0 | SDL_TrayEntryFlags::CHECKED.0
        );
        assert_eq!(
            command_flags(true, true, false).0,
            SDL_TrayEntryFlags::CHECKBOX.0
        );
    }

    #[test]
    fn text_for_sdl_drops_nul_characters() {
        assert_eq!(c_text("Sync\0 Tool").as_bytes(), b"Sync Tool");
    }

    #[test]
    fn a_choice_is_queued_and_wakes_the_loop() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};

        let woken = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&woken);
        let chosen = Chosen::default();
        let target = Rc::new(EntryTarget {
            action: "pause".to_string(),
            chosen: Rc::clone(&chosen),
            wake: Some(Arc::new(move || {
                counter.fetch_add(1, Ordering::SeqCst);
            })),
        });
        let userdata = Rc::as_ptr(&target).cast_mut().cast::<c_void>();

        // SAFETY: the target outlives the call; the entry isn't read.
        unsafe { entry_chosen(userdata, std::ptr::null_mut()) };

        assert_eq!(*chosen.borrow(), ["pause"]);
        assert_eq!(woken.load(Ordering::SeqCst), 1);
    }
}
