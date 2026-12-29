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

//! The tray icon, on `SDL3`'s tray API: the icon, its tooltip, and the system's own menu.
//!
//! `SDL3` 3.4 doesn't report a click on the icon, only a choice from the menu, so the system draws
//! the menu.

use crate::image_cache::load_surface;
use pushrod::action::ActionId;
use pushrod::backend::Waker;
use pushrod::desktop::tray::{TrayContent, TrayItem};
use pushrod::error::Error;
use sdl3::sys::surface::SDL_Surface;
use sdl3::sys::tray::{
    SDL_CreateTray, SDL_CreateTrayMenu, SDL_CreateTraySubmenu, SDL_DestroyTray,
    SDL_InsertTrayEntryAt, SDL_RemoveTrayEntry, SDL_SetTrayEntryCallback, SDL_SetTrayIcon,
    SDL_SetTrayTooltip, SDL_TRAYENTRY_BUTTON, SDL_TRAYENTRY_CHECKBOX, SDL_TRAYENTRY_CHECKED,
    SDL_TRAYENTRY_DISABLED, SDL_TRAYENTRY_SUBMENU, SDL_Tray, SDL_TrayEntry, SDL_TrayMenu,
};
use std::cell::RefCell;
use std::ffi::{CString, c_void};
use std::rc::Rc;

/// The choices from the menu that the application hasn't taken yet.
type Choices = Rc<RefCell<Vec<ActionId>>>;

/// What a menu entry's callback needs.
struct Choice {
    action: ActionId,
    choices: Choices,
    /// Ends the wait for input: a choice is not an event of `SDL3`'s queue.
    waker: Option<Waker>,
}

/// Called by `SDL3` when the user chooses a menu entry.
///
/// # Arguments
///
/// * `userdata` - The entry's [`Choice`].
/// * `_entry` - The entry.
unsafe extern "C" fn chosen(userdata: *mut c_void, _entry: *mut SDL_TrayEntry) {
    // SAFETY: `SdlTray::insert` gave the entry a pointer to a `Choice`, which `SdlTray`
    // keeps until the entry is removed.  `SDL3` calls this on the main thread, while it pumps
    // events, so nothing else uses the `Choice`.
    let choice = unsafe { &*userdata.cast::<Choice>() };

    // A panic must not unwind into C, so a borrow that can't happen drops the choice instead.
    if let Ok(mut choices) = choice.choices.try_borrow_mut() {
        choices.push(choice.action);
    }

    if let Some(waker) = &choice.waker {
        waker();
    }
}

/// Converts text for `SDL3`, leaving out NUL characters, which C strings can't hold.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// The C string.
fn c_string(text: &str) -> CString {
    CString::new(text.replace('\0', "")).unwrap_or_default()
}

/// The icon in the system tray, removed when dropped.  It must be dropped before `SDL3` shuts
/// down.
pub(crate) struct SdlTray {
    tray: *mut SDL_Tray,
    menu: *mut SDL_TrayMenu,
    /// The top-level entries, in order; a submenu's go away with the entry that opens it.
    entries: Vec<*mut SDL_TrayEntry>,
    /// What the entries' callbacks point to.  Each is allocated on its own, so that it stays
    /// where it is as the list grows.
    targets: Vec<Rc<Choice>>,
    choices: Choices,
    waker: Option<Waker>,
    /// What shows now.
    shown: TrayContent,
}

impl SdlTray {
    /// Shows an icon in the tray.
    ///
    /// # Arguments
    ///
    /// * `content` - The icon, tooltip, and menu.
    /// * `waker` - Ends a wait for input.
    ///
    /// # Returns
    ///
    /// The tray.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Image`] if the picture can't be loaded, or [`Error::Backend`] with the
    /// `SDL3` message if there is no tray.
    pub(crate) fn new(content: &TrayContent, waker: Option<Waker>) -> Result<Self, Error> {
        let icon = load_surface(&content.icon).map_err(|m| Error::image(&content.icon, m))?;
        let tooltip = c_string(&content.tooltip);

        // SAFETY: the surface and the string live through the call, which copies both.  The
        // window system calls this on the main thread, with `SDL3`'s video subsystem running.
        let tray = unsafe { SDL_CreateTray(icon.raw(), tooltip.as_ptr()) };

        if tray.is_null() {
            return Err(Error::backend(sdl3::get_error().to_string()));
        }

        // SAFETY: the tray was just created and has no menu yet.
        let menu = unsafe { SDL_CreateTrayMenu(tray) };
        let mut tray = Self {
            tray,
            menu,
            entries: Vec::new(),
            targets: Vec::new(),
            choices: Choices::default(),
            waker,
            shown: content.clone(),
        };

        if menu.is_null() {
            return Err(Error::backend(sdl3::get_error().to_string()));
        }

        tray.fill(&content.items);
        Ok(tray)
    }

    /// Changes what shows.
    ///
    /// # Arguments
    ///
    /// * `content` - The icon, tooltip, and menu to show.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Image`] if the picture can't be loaded; the old one stays, and the rest
    /// is changed.
    pub(crate) fn update(&mut self, content: &TrayContent) -> Result<(), Error> {
        // Even when the items are the same: a check mark flips when its entry is chosen, whatever
        // the application makes of it.
        self.fill(&content.items);

        if content.tooltip != self.shown.tooltip {
            let tooltip = c_string(&content.tooltip);

            // SAFETY: the tray exists until `self` is dropped; the string is copied.
            unsafe { SDL_SetTrayTooltip(self.tray, tooltip.as_ptr()) };
        }

        let old = std::mem::replace(&mut self.shown, content.clone());

        if content.icon != old.icon {
            let icon = match load_surface(&content.icon) {
                Ok(icon) => icon,
                Err(message) => return Err(Error::image(&content.icon, message)),
            };
            let icon: *mut SDL_Surface = icon.raw();

            // SAFETY: the tray exists until `self` is dropped, and the surface until the end of
            // this block; the picture is copied.
            unsafe { SDL_SetTrayIcon(self.tray, icon) };
        }

        Ok(())
    }

    /// Returns what the user chose since the last call.
    ///
    /// # Returns
    ///
    /// The actions, in order.
    pub(crate) fn take_choices(&mut self) -> Vec<ActionId> {
        self.choices.take()
    }

    /// Replaces the menu's entries.
    ///
    /// # Arguments
    ///
    /// * `items` - The new items.
    fn fill(&mut self, items: &[TrayItem]) {
        for entry in self.entries.drain(..) {
            // SAFETY: the entry is in the menu, and is forgotten here.  No menu callback is
            // running: they run only while the window system waits for events.
            unsafe { SDL_RemoveTrayEntry(entry) };
        }

        // No entry points to these any more.
        self.targets.clear();
        self.entries = self.insert(self.menu, items);
    }

    /// Adds items to the end of a menu.
    ///
    /// # Arguments
    ///
    /// * `menu` - The menu, or a submenu.
    /// * `items` - The items.
    ///
    /// # Returns
    ///
    /// The entries added.  One that `SDL3` refuses, for lack of memory, is left out.
    fn insert(&mut self, menu: *mut SDL_TrayMenu, items: &[TrayItem]) -> Vec<*mut SDL_TrayEntry> {
        let mut entries = Vec::with_capacity(items.len());

        for item in items {
            let (label, flags) = match item {
                TrayItem::Command {
                    label,
                    enabled,
                    checked,
                    ..
                } => {
                    let mut flags = match checked {
                        None => SDL_TRAYENTRY_BUTTON,
                        Some(false) => SDL_TRAYENTRY_CHECKBOX,
                        Some(true) => SDL_TRAYENTRY_CHECKBOX | SDL_TRAYENTRY_CHECKED,
                    };

                    if !enabled {
                        flags |= SDL_TRAYENTRY_DISABLED;
                    }

                    (Some(c_string(label)), flags)
                }
                TrayItem::Submenu { label, .. } => (Some(c_string(label)), SDL_TRAYENTRY_SUBMENU),
                // `SDL3` draws an entry without a label as a divider.
                _ => (None, SDL_TRAYENTRY_BUTTON),
            };
            let label = label.as_ref().map_or(std::ptr::null(), |l| l.as_ptr());

            // SAFETY: the menu belongs to the tray, which exists; the label is null or a string
            // that lives through the call, which copies it.
            let entry = unsafe { SDL_InsertTrayEntryAt(menu, -1, label, flags) };

            if entry.is_null() {
                log::warn!(
                    target: crate::LOG_TARGET,
                    "[tray::insert] Could not add a menu entry: {}",
                    sdl3::get_error()
                );
                continue;
            }

            entries.push(entry);

            match item {
                TrayItem::Command {
                    action: Some(action),
                    ..
                } => {
                    let target = Rc::new(Choice {
                        action: *action,
                        choices: Rc::clone(&self.choices),
                        waker: self.waker.clone(),
                    });
                    let userdata = Rc::as_ptr(&target).cast_mut().cast::<c_void>();

                    self.targets.push(target);
                    // SAFETY: the entry was just added.  The target doesn't move and is kept until the
                    // entry is removed (`fill`) or the tray destroyed (`drop`).
                    unsafe { SDL_SetTrayEntryCallback(entry, Some(chosen), userdata) };
                }
                TrayItem::Submenu { items, .. } => {
                    // SAFETY: the entry was just added as a submenu entry and has no submenu yet.
                    let submenu = unsafe { SDL_CreateTraySubmenu(entry) };

                    if !submenu.is_null() {
                        self.insert(submenu, items);
                    }
                }
                _ => {}
            }
        }

        entries
    }
}

impl Drop for SdlTray {
    /// Takes the icon out of the tray.
    fn drop(&mut self) {
        // SAFETY: the tray was created by `new` and is destroyed only here, with its menu, before
        // the callbacks' targets are freed and before `SDL3` shuts down (see `Sdl3Windows`).
        unsafe { SDL_DestroyTray(self.tray) };
    }
}

/// Returns whether the system has a tray.
///
/// # Returns
///
/// `true` on macOS and Windows, and on Linux and BSD when the libraries `SDL3` shows status icons
/// with are installed; `false` with a video driver that has no display.
pub(crate) fn is_supported() -> bool {
    // SAFETY: returns null or a string that `SDL3` keeps while the video subsystem runs, which is
    // read here at once.
    let driver = unsafe {
        let name = sdl3::sys::video::SDL_GetCurrentVideoDriver();

        if name.is_null() {
            return false;
        }

        std::ffi::CStr::from_ptr(name).to_bytes().to_vec()
    };

    !matches!(driver.as_slice(), b"dummy" | b"offscreen") && has_libraries()
}

/// Returns whether the system's own tray can be used: always, on macOS and Windows.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn has_libraries() -> bool {
    true
}

/// Returns whether the libraries `SDL3` shows status icons with can be loaded.  They stay loaded:
/// GTK can't be unloaded safely, and the tray needs them next.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn has_libraries() -> bool {
    use std::sync::OnceLock;

    /// The names `SDL3` tries, GTK first; one of each row is needed.
    #[cfg(target_os = "openbsd")]
    const LIBRARIES: [&[&std::ffi::CStr]; 2] = [
        &[c"libgtk-3.so"],
        &[c"libayatana-appindicator3.so", c"libappindicator3.so"],
    ];
    #[cfg(not(target_os = "openbsd"))]
    const LIBRARIES: [&[&std::ffi::CStr]; 2] = [
        &[c"libgtk-3.so.0"],
        &[c"libayatana-appindicator3.so.1", c"libappindicator3.so.1"],
    ];

    static FOUND: OnceLock<bool> = OnceLock::new();

    *FOUND.get_or_init(|| {
        LIBRARIES.iter().all(|names| {
            names.iter().any(|name| {
                // SAFETY: the name is a C string; loading these libraries only runs their own
                // initializers, as `SDL3` does when it creates a tray.
                unsafe { !sdl3::sys::loadso::SDL_LoadObject(name.as_ptr()).is_null() }
            })
        })
    })
}
