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

//! macOS: `NSOpenPanel` and `NSSavePanel`.

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSModalResponse, NSModalResponseOK, NSOpenPanel, NSOpenSavePanelDelegate,
    NSSavePanel, NSWindow,
};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSPredicate, NSString, NSURL};
use pushrod::file_dialog::FileDialog;
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::NonNull;

/// Shows an Open or Save panel as a sheet of the window and waits until it closes.
///
/// # Arguments
///
/// * `parent` - The `NSWindow`; it must be alive.
/// * `dialog` - What the panel shows.
///
/// # Returns
///
/// The chosen path, or `None` if the user cancelled.
///
/// # Errors
///
/// Returns the reason the panel could not be shown.
pub(super) fn show(
    parent: NonNull<c_void>,
    dialog: &FileDialog,
) -> Result<Option<PathBuf>, String> {
    let main = MainThreadMarker::new().ok_or("file panels open only on the main thread")?;
    // SAFETY: the pointer is the `NSWindow` that `SDL2` reported for a window that is alive (the
    // caller's contract), and this is the main thread.
    let window: &NSWindow = unsafe { parent.cast().as_ref() };
    let panel = if dialog.save {
        NSSavePanel::savePanel(main)
    } else {
        // An open panel starts out choosing one existing file, never a folder.
        Retained::into_super(NSOpenPanel::openPanel(main))
    };

    if let Some(folder) = NSURL::from_directory_path(&dialog.folder) {
        panel.setDirectoryURL(Some(&folder));
    }

    if !dialog.name.is_empty() {
        panel.setNameFieldStringValue(&NSString::from_str(&dialog.name));
    }

    // The panel keeps only a weak reference, so the delegate lives here until the panel closes.
    // A save panel never asks it: there every existing file is disabled.
    let filter = PanelFilter::new(main, predicates(&dialog.patterns));

    // SAFETY: the delegate implements the protocol and outlives the panel's run below.
    unsafe { panel.setDelegate(Some(ProtocolObject::from_ref(&*filter))) };

    let app = NSApplication::sharedApplication(main);
    let ended = {
        let app = app.clone();

        RcBlock::new(move |response: NSModalResponse| app.stopModalWithCode(response))
    };

    // The sheet returns at once; the modal session waits for it and keeps every other window
    // of the application inert.
    panel.beginSheetModalForWindow_completionHandler(window, &ended);

    let response = app.runModalForWindow(&panel);

    // SAFETY: clearing the delegate needs nothing.
    unsafe { panel.setDelegate(None) };
    panel.orderOut(None);

    if response != NSModalResponseOK {
        return Ok(None);
    }

    panel
        .URL()
        .and_then(|url| url.to_file_path())
        .map(Some)
        .ok_or_else(|| "the panel chose something that is not a file".to_string())
}

/// Turns patterns into predicates that test a file name.
///
/// # Arguments
///
/// * `patterns` - The patterns, with `*` and `?`.
///
/// # Returns
///
/// One predicate for each pattern.
fn predicates(patterns: &[String]) -> Vec<Retained<NSPredicate>> {
    patterns
        .iter()
        .map(|pattern| {
            // `LIKE` treats a backslash as an escape; Pushrod's patterns have none.
            let pattern = NSString::from_str(&pattern.replace('\\', "\\\\"));
            let format = NSString::from_str("SELF LIKE[c] %@");
            let arguments = NSArray::from_slice(&[&*pattern]);

            // SAFETY: the format has one `%@`, and the array holds the one string it takes.
            unsafe {
                NSPredicate::predicateWithFormat_argumentArray(
                    &format,
                    Some(arguments.cast_unchecked()),
                )
            }
        })
        .collect()
}

/// Returns whether a file name matches any predicate.
///
/// # Arguments
///
/// * `predicates` - The predicates from [`predicates`]; with none, every name matches.
/// * `name` - The file name.
///
/// # Returns
///
/// `true` if the file may be chosen.
fn matches(predicates: &[Retained<NSPredicate>], name: &NSString) -> bool {
    predicates.is_empty()
        || predicates.iter().any(|predicate| {
            // SAFETY: the predicate compares a string, which is what it is given.
            unsafe { predicate.evaluateWithObject(Some(name)) }
        })
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements, and the class has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PushrodPanelFilter"]
    #[ivars = Vec<Retained<NSPredicate>>]
    /// The panel's delegate: grays out the files that don't match the dialog's patterns.
    struct PanelFilter;

    // SAFETY: `NSObjectProtocol` has no requirements.
    unsafe impl NSObjectProtocol for PanelFilter {}

    // SAFETY: the method has the signature the protocol declares.
    unsafe impl NSOpenSavePanelDelegate for PanelFilter {
        #[unsafe(method(panel:shouldEnableURL:))]
        fn panel_should_enable_url(&self, _panel: &AnyObject, url: &NSURL) -> bool {
            // Folders stay enabled, so the user can enter them.
            url.hasDirectoryPath()
                || url
                    .lastPathComponent()
                    .is_none_or(|name| matches(self.ivars(), &name))
        }
    }
);

impl PanelFilter {
    /// Creates the delegate.
    ///
    /// # Arguments
    ///
    /// * `main` - Proof that this is the main thread.
    /// * `predicates` - The predicates a file name must match any of.
    ///
    /// # Returns
    ///
    /// The delegate.
    fn new(main: MainThreadMarker, predicates: Vec<Retained<NSPredicate>>) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(predicates);

        // SAFETY: `init` is `NSObject`'s initializer.
        unsafe { msg_send![super(this), init] }
    }
}

#[cfg(test)]
mod tests {
    use super::{matches, predicates};
    use objc2_foundation::NSString;
    use pushrod_widgets::file_chooser::listing::matches_pattern;

    #[test]
    fn the_panel_matches_names_as_pushrods_chooser_does() {
        let patterns = [
            "*.rs", "*", "m??n.*", "*.tar.*", "PHOTO.*", "a\\b", "[a].txt",
        ];
        let names = [
            "main.rs",
            "MAIN.RS",
            "a.tar.gz",
            "photo.png",
            "a\\b",
            "[a].txt",
            "a.txt",
            "été.rs",
        ];

        for pattern in patterns {
            let predicate = predicates(&[pattern.to_string()]);

            for name in names {
                assert_eq!(
                    matches(&predicate, &NSString::from_str(name)),
                    matches_pattern(name, pattern),
                    "{name} against {pattern}"
                );
            }
        }
    }

    #[test]
    fn any_pattern_is_enough_and_none_allows_every_file() {
        let images = predicates(&["*.png".to_string(), "*.bmp".to_string()]);

        assert!(matches(&images, &NSString::from_str("a.bmp")));
        assert!(!matches(&images, &NSString::from_str("a.txt")));
        assert!(matches(&[], &NSString::from_str("a.txt")));
    }
}
