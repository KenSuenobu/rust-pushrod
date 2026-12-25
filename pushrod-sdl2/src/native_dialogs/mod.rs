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

//! The operating system's Open and Save dialogs, for applications that chose
//! [`FileChooserStyle::NativeWhereAvailable`](pushrod::file_dialog::FileChooserStyle::NativeWhereAvailable).
//!
//! | Platform | Dialogs |
//! |---|---|
//! | Windows | `IFileOpenDialog` and `IFileSaveDialog` |
//! | macOS | `NSOpenPanel` and `NSSavePanel`, as a sheet of the window |
//! | Every other system | None: Pushrod's own chooser is always used |

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

use pushrod::file_dialog::FileDialog;
use std::path::PathBuf;

/// Whether this platform has dialogs that [`show`] can open.
pub(crate) const AVAILABLE: bool = cfg!(any(target_os = "macos", target_os = "windows"));

/// Shows the system's Open or Save dialog, modal to a window, and waits until it closes.
///
/// # Arguments
///
/// * `window` - The parent window; it must be alive.
/// * `dialog` - What the dialog shows.
///
/// # Returns
///
/// The chosen path, or `None` if the user cancelled.
///
/// # Errors
///
/// Returns the reason the dialog could not be shown.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn show(
    window: *mut sdl2::sys::SDL_Window,
    dialog: &FileDialog,
) -> Result<Option<PathBuf>, String> {
    let parent = native_window(window).ok_or("SDL2 did not name the window's native handle")?;

    #[cfg(target_os = "macos")]
    return macos::show(parent, dialog);
    #[cfg(target_os = "windows")]
    return self::windows::show(parent, dialog);
}

/// Fails: this platform has no dialogs of its own that Pushrod uses.
///
/// # Arguments
///
/// * `_window` - Ignored.
/// * `_dialog` - Ignored.
///
/// # Returns
///
/// Always an error.
///
/// # Errors
///
/// Always.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(crate) fn show(
    _window: *mut sdl2::sys::SDL_Window,
    _dialog: &FileDialog,
) -> Result<Option<PathBuf>, String> {
    Err("this platform has no native file dialog".to_string())
}

/// Returns the operating system's own handle of an `SDL2` window: the `NSWindow` on macOS, the
/// `HWND` on Windows.
///
/// # Arguments
///
/// * `window` - The `SDL2` window; it must be alive.
///
/// # Returns
///
/// The handle, or `None` if `SDL2` uses another video driver (such as `dummy`).
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn native_window(
    window: *mut sdl2::sys::SDL_Window,
) -> Option<std::ptr::NonNull<std::ffi::c_void>> {
    use sdl2::sys::{SDL_SYSWM_TYPE, SDL_SysWMinfo, SDL_bool};

    let expected = if cfg!(target_os = "macos") {
        SDL_SYSWM_TYPE::SDL_SYSWM_COCOA
    } else {
        SDL_SYSWM_TYPE::SDL_SYSWM_WINDOWS
    };

    // SAFETY: the window is alive (the caller's contract).  `SDL_SysWMinfo` is plain data that
    // `SDL2` fills in, so zeroes are a valid start.  On both platforms the first member of the
    // window-manager information is the window's handle, which is read only once `SDL2` has
    // reported the matching subsystem.
    unsafe {
        let mut info: SDL_SysWMinfo = std::mem::zeroed();

        info.version.major = sdl2::sys::SDL_MAJOR_VERSION as u8;
        info.version.minor = sdl2::sys::SDL_MINOR_VERSION as u8;
        info.version.patch = sdl2::sys::SDL_PATCHLEVEL as u8;

        if sdl2::sys::SDL_GetWindowWMInfo(window, &mut info) != SDL_bool::SDL_TRUE
            || info.subsystem as u32 != expected as u32
        {
            return None;
        }

        std::ptr::NonNull::new(*(&raw const info.info).cast::<*mut std::ffi::c_void>())
    }
}
