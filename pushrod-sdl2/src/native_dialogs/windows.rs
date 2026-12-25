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

//! Windows: the `IFileOpenDialog` and `IFileSaveDialog` COM dialogs.

use pushrod::file_dialog::FileDialog;
use std::ffi::{OsStr, OsString, c_void};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;
use std::ptr::NonNull;
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
    CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FILEOPENDIALOGOPTIONS, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR,
    FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST, FileOpenDialog, FileSaveDialog, IFileDialog,
    IFileOpenDialog, IFileSaveDialog, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
};
use windows::core::{Interface, PCWSTR, Result};

/// Keeps COM started on this thread; each start must be paired with a stop.
struct Com;

impl Com {
    /// Starts COM the way dialogs need it (a single-threaded apartment).
    ///
    /// # Returns
    ///
    /// The guard that stops it again.
    ///
    /// # Errors
    ///
    /// Returns the system's error, such as when the thread already uses COM in another way.
    fn start() -> Result<Self> {
        // SAFETY: the call takes no pointers; the guard pairs a success with `CoUninitialize`.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.ok()?;

        Ok(Self)
    }
}

impl Drop for Com {
    /// Stops COM.
    fn drop(&mut self) {
        // SAFETY: `start` succeeded on this thread, and the guard never leaves it.
        unsafe { CoUninitialize() };
    }
}

/// Shows an Open or Save dialog, modal to the window, and waits until it closes.
///
/// # Arguments
///
/// * `parent` - The `HWND`; it must be alive.
/// * `dialog` - What the dialog shows.
///
/// # Returns
///
/// The chosen path, or `None` if the user cancelled.
///
/// # Errors
///
/// Returns the reason the dialog could not be shown.
pub(super) fn show(
    parent: NonNull<c_void>,
    dialog: &FileDialog,
) -> std::result::Result<Option<PathBuf>, String> {
    match run(HWND(parent.as_ptr()), dialog) {
        Ok(path) => Ok(Some(path)),
        Err(error) if error.code() == ERROR_CANCELLED.to_hresult() => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

/// Does the work of [`show`], with cancelling as an error, as Windows reports it.
///
/// # Arguments
///
/// * `parent` - The parent window.
/// * `dialog` - What the dialog shows.
///
/// # Returns
///
/// The chosen path.
///
/// # Errors
///
/// Returns the system's error; `ERROR_CANCELLED` when the user cancelled.
fn run(parent: HWND, dialog: &FileDialog) -> Result<PathBuf> {
    // Declared first, so it is dropped after every COM object below.
    let _com = Com::start()?;

    // SAFETY: COM is started on this thread for as long as the objects live.  Every string is
    // null-terminated and outlives the call it is passed to, and the path `GetDisplayName`
    // returns is copied before it is freed, once.
    unsafe {
        let window: IFileDialog = if dialog.save {
            CoCreateInstance::<_, IFileSaveDialog>(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?
                .cast()?
        } else {
            CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?
                .cast()?
        };

        window.SetOptions(options(dialog.save, window.GetOptions()?))?;

        let spec = wide(filter_spec(&dialog.patterns));

        if !dialog.patterns.is_empty() {
            window.SetFileTypes(&[COMDLG_FILTERSPEC {
                pszName: PCWSTR(spec.as_ptr()),
                pszSpec: PCWSTR(spec.as_ptr()),
            }])?;
        }

        if !dialog.name.is_empty() {
            let name = wide(&dialog.name);

            window.SetFileName(PCWSTR(name.as_ptr()))?;
        }

        let folder = wide(&dialog.folder);

        // A folder that doesn't exist is no reason to fail: the dialog picks one itself.
        if let Ok(folder) =
            SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(folder.as_ptr()), None)
        {
            window.SetFolder(&folder)?;
        }

        window.Show(Some(parent))?;

        let path = window.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let chosen = PathBuf::from(OsString::from_wide(path.as_wide()));

        CoTaskMemFree(Some(path.as_ptr().cast()));

        Ok(chosen)
    }
}

/// Returns the dialog's options: only real files, the process's current folder left alone, and
/// for Open only a file that exists.
///
/// Save doesn't ask before overwriting, because Pushrod's chooser doesn't either: the
/// application does.
///
/// # Arguments
///
/// * `save` - Whether it is a Save dialog.
/// * `defaults` - The options the dialog starts with.
///
/// # Returns
///
/// The options to set.
fn options(save: bool, defaults: FILEOPENDIALOGOPTIONS) -> FILEOPENDIALOGOPTIONS {
    let common = defaults | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR | FOS_PATHMUSTEXIST;

    if save {
        FILEOPENDIALOGOPTIONS(common.0 & !FOS_OVERWRITEPROMPT.0)
    } else {
        common | FOS_FILEMUSTEXIST
    }
}

/// Joins patterns the way a Windows dialog expects them.
///
/// # Arguments
///
/// * `patterns` - The patterns, such as `*.png` and `*.bmp`.
///
/// # Returns
///
/// One filter, such as `*.png;*.bmp`.
fn filter_spec(patterns: &[String]) -> String {
    patterns.join(";")
}

/// Converts text to the null-terminated UTF-16 that Windows takes.
///
/// # Arguments
///
/// * `text` - The text or path.
///
/// # Returns
///
/// The UTF-16 code units, ending in `0`.
fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_become_one_filter() {
        assert_eq!(
            filter_spec(&["*.png".to_string(), "*.bmp".to_string()]),
            "*.png;*.bmp"
        );
    }

    #[test]
    fn text_is_null_terminated() {
        assert_eq!(wide("ab"), [97, 98, 0]);
    }

    #[test]
    fn open_needs_an_existing_file_and_save_never_asks_to_overwrite() {
        let open = options(false, FILEOPENDIALOGOPTIONS(0));
        let save = options(true, FOS_OVERWRITEPROMPT);

        assert!(open.contains(FOS_FILEMUSTEXIST));
        assert!(!save.contains(FOS_OVERWRITEPROMPT));
        assert!(!save.contains(FOS_FILEMUSTEXIST));
    }
}
