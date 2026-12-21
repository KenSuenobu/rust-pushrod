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

//! The Showcase in the browser: an **experimental** WebAssembly build.
//!
//! Build it for `wasm32-unknown-emscripten` with the `web` feature (SDL2 through Emscripten);
//! `scripts/build_web_showcase.sh` builds it and gathers the page.  The `web` feature turns on
//! what this module does on any target, so a desktop build with `--features web` shows the same
//! notes and can be tested:
//!
//! * Each page whose behavior differs in a browser shows its [`Page::browser_note`] under its
//!   description ([`note_for`]).
//! * The **Copy** button of the source view also writes the code to the browser's clipboard
//!   ([`copy_to_browser_clipboard`]).
//!
//! On Emscripten only, `run` replaces the blocking event loop with the browser's main loop.
//!
//! ```mermaid
//! flowchart LR
//!     B[Browser animation frame] -->|emscripten_set_main_loop_arg| S[Application::step]
//!     S -->|poll, never wait| SDL[SDL2 Emscripten port]
//!     S --> D[Draw the due frame to the canvas]
//! ```

use crate::page::Page;

/// Whether the Showcase was built for the browser: the `web` feature is on.
pub const BROWSER: bool = cfg!(feature = "web");

/// In the browser: files.  Shown on the File Chooser page.
pub const FILES: &str = "In the browser: no native file chooser and no files from your computer; Pushrod's own chooser browses the page's in-memory file system.";

/// In the browser: windows.  Shown on the Dialogs and Alerts page.
pub const WINDOWS: &str = "In the browser: one window, drawn in the page's canvas. Dialogs work, as they are drawn inside it, but no second operating system window opens.";

/// In the browser: the clipboard.  Shown on the Text Field and Text Area pages.
pub const CLIPBOARD: &str = "In the browser: Cut, Copy and Paste use a clipboard inside the page; the Source view's Copy button also writes to the browser's clipboard.";

/// In the browser: the system's preferences.  Shown on the System Preferences page.
pub const PREFERENCES: &str = "In the browser: the system's display preferences aren't passed on; only this page's check boxes change them.";

/// In the browser: remembered state.  Shown on the Split View page.
pub const REMEMBERED: &str = "In the browser: divider positions, like the last page, are remembered only until the page is reloaded.";

/// What differs in the browser, for the documentation and the tests: each topic and its note.
pub const DIFFERENCES: [(&str, &str); 5] = [
    ("Files", FILES),
    ("Windows", WINDOWS),
    ("Clipboard", CLIPBOARD),
    ("System preferences", PREFERENCES),
    ("Remembered state", REMEMBERED),
];

/// Returns the note a page shows under its description, in the browser only.
///
/// # Arguments
///
/// * `page` - The page.
///
/// # Returns
///
/// The page's [`Page::browser_note`] when [`BROWSER`] is on, else `None`.
pub fn note_for(page: &dyn Page) -> Option<&'static str> {
    page.browser_note().filter(|_| BROWSER)
}

/// Writes text as a JavaScript string literal, so it can be passed to the browser's script.
///
/// Quotes, backslashes, control characters, the line and paragraph separators, and `<` are
/// escaped, so the literal never ends early, never contains a NUL byte, and never closes a
/// `<script>` element.
///
/// # Arguments
///
/// * `text` - Any text.
///
/// # Returns
///
/// The literal, in double quotes.
pub fn js_string(text: &str) -> String {
    let mut literal = String::with_capacity(text.len() + 2);

    literal.push('"');

    for c in text.chars() {
        match c {
            '"' => literal.push_str("\\\""),
            '\\' => literal.push_str("\\\\"),
            '\n' => literal.push_str("\\n"),
            '\r' => literal.push_str("\\r"),
            '\t' => literal.push_str("\\t"),
            '<' | '\u{2028}' | '\u{2029}' => literal.push_str(&format!("\\u{:04x}", c as u32)),
            c if c.is_control() => literal.push_str(&format!("\\u{:04x}", c as u32)),
            c => literal.push(c),
        }
    }

    literal.push('"');
    literal
}

/// Returns the script that writes text to the browser's clipboard.
///
/// It does nothing where the browser has no clipboard API, and ignores a refusal (a browser may
/// allow it only right after a click).
///
/// # Arguments
///
/// * `text` - The text to copy.
///
/// # Returns
///
/// The JavaScript.
pub fn clipboard_script(text: &str) -> String {
    format!(
        "if (navigator.clipboard && navigator.clipboard.writeText) {{ navigator.clipboard.writeText({}).catch(function () {{}}); }}",
        js_string(text)
    )
}

/// Writes text to the browser's clipboard as well as Pushrod's.  It does nothing outside a
/// browser.
///
/// # Arguments
///
/// * `text` - The text to copy.
pub fn copy_to_browser_clipboard(text: &str) {
    #[cfg(target_os = "emscripten")]
    {
        // `js_string` escapes NUL, so the script always converts.
        if let Ok(script) = std::ffi::CString::new(clipboard_script(text)) {
            // SAFETY: the script is a valid C string that lives until the call returns.
            unsafe { emscripten::emscripten_run_script(script.as_ptr()) };
        }
    }

    #[cfg(not(target_os = "emscripten"))]
    let _ = text;
}

#[cfg(all(target_os = "emscripten", not(feature = "web")))]
compile_error!("build the Showcase for the browser with `--no-default-features --features web`");

#[cfg(all(target_os = "emscripten", feature = "sdl3"))]
compile_error!("the browser build runs on SDL2: leave out the `sdl3` feature");

#[cfg(all(target_os = "emscripten", feature = "web"))]
pub use emscripten::run;

/// The Emscripten main loop and script calls.
#[cfg(target_os = "emscripten")]
mod emscripten {
    use std::ffi::{c_char, c_int, c_void};

    unsafe extern "C" {
        /// Calls `func(arg)` once per animation frame (`fps` 0) until cancelled.
        pub fn emscripten_set_main_loop_arg(
            func: extern "C" fn(*mut c_void),
            arg: *mut c_void,
            fps: c_int,
            simulate_infinite_loop: c_int,
        );

        /// Stops the main loop.
        pub fn emscripten_cancel_main_loop();

        /// Runs a script in the page.
        pub fn emscripten_run_script(script: *const c_char);
    }

    #[cfg(feature = "web")]
    pub use main_loop::run;

    /// The Showcase's window, driven by the browser's main loop.
    #[cfg(feature = "web")]
    mod main_loop {
        use super::{emscripten_cancel_main_loop, emscripten_set_main_loop_arg};
        use crate::shell::ShowcaseState;
        use pushrod::engine::Engine;
        use pushrod::error::Error;
        use pushrod_sdl2::{Application, WindowSettings};
        use std::ffi::c_void;

        /// Opens the window and hands its loop to the browser.  It returns at once; the
        /// application lives on in the page and runs one [`Application::step`] per animation
        /// frame.
        ///
        /// # Arguments
        ///
        /// * `engine` - The engine holding the Showcase.
        /// * `settings` - How to create the window (the page's canvas).
        /// * `state` - The Showcase's state.
        ///
        /// # Returns
        ///
        /// `Ok` once the loop is set up.
        ///
        /// # Errors
        ///
        /// Returns the backend's error when SDL or the window can't be created.
        pub fn run(
            engine: Engine<ShowcaseState>,
            settings: WindowSettings,
            state: ShowcaseState,
        ) -> Result<(), Error> {
            let mut app = Application::new(state)?;

            app.open_window(engine, settings)?;

            let app = Box::into_raw(Box::new(app));

            // SAFETY: `app` stays valid until `frame` frees it, after cancelling the loop.  With
            // `simulate_infinite_loop` 0 the call returns, and `main` ends with the runtime kept
            // alive (Emscripten's default), so the loop goes on.
            unsafe { emscripten_set_main_loop_arg(frame, app.cast(), 0, 0) };

            Ok(())
        }

        /// One animation frame: one pass of the loop.  Once the application has ended, the loop
        /// is cancelled and the application dropped.
        ///
        /// # Arguments
        ///
        /// * `arg` - The application, as `run` leaked it.
        extern "C" fn frame(arg: *mut c_void) {
            let app = arg.cast::<Application<ShowcaseState>>();

            // SAFETY: `arg` is the application `run` leaked; the browser calls this on the one
            // thread, never re-entered, and never again after the loop is cancelled.
            if !unsafe { (*app).step() } {
                unsafe {
                    emscripten_cancel_main_loop();
                    drop(Box::from_raw(app));
                }
            }
        }
    }
}
