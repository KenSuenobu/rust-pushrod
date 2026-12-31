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

//! # Chassis in the browser
//!
//! An **experimental** WebAssembly build: the desktop program compiled for
//! `wasm32-unknown-emscripten` with the `web` feature (SDL2 through Emscripten), drawn in one
//! canvas of a page.  `scripts/build_web_chassis.sh` builds it and gathers the page.
//!
//! The designer, the inspector, the events, the resource editors, and the code editor are the
//! desktop's, and so is the generated code, byte for byte: both format it with the same Rust
//! ([`format_source`](crate::codegen::format_source)), as a page can't start `rustfmt`.  What differs:
//!
//! * **Run** becomes [**Try It**](TRY_IT), which shows the open form, with live widgets, over the
//!   designer ([`preview::open_in_page`](crate::designer::preview::open_in_page)).  **Preview**
//!   does the same, as a page has no second window.
//! * A command that needs a compiler or another program is disabled, never missing, and its
//!   tooltip says why ([`blocked`]).
//! * There is no worker thread, child process, Git, or rust-analyzer.
//! * Projects are kept in the browser's storage as you work, and come and go as zips
//!   ([`projects`]).
//! * The browser keeps some keys, so **New**, **Try It**, **Switch Tab**, and the command palette
//!   have others, which the menus show.
//! * The clipboard is the page's: each animation frame passes on what was pasted into the page,
//!   and hands the page what Chassis copied.  `chassis/web/browser.js` is the other side.
//!
//! The `web` feature turns these on for any target, so they can be tested on the desktop with
//! `cargo test -p pushrod-chassis --features web --test web`.  On Emscripten, `run` also hands
//! the event loop to the browser.
//!
//! ```mermaid
//! flowchart LR
//!     B[Browser animation frame] -->|emscripten_set_main_loop_arg| S[Application::step]
//!     S -->|poll, never wait| SDL[SDL2 Emscripten port]
//!     S --> D[Draw Chassis to the canvas]
//!     P[Project] -->|files| M[The home folder] -->|projects.js| I[(IndexedDB)]
//! ```

use pushrod::action::Shortcut;
use pushrod::input::{Key, Modifiers};

#[cfg(any(test, all(target_os = "emscripten", feature = "web")))]
use pushrod::backend::Backend;

use crate::commands::Command;
#[cfg(any(test, all(target_os = "emscripten", feature = "web")))]
use crate::project::browser_storage::BrowserStorage;

pub mod projects;

/// Whether Chassis was built for the browser: the `web` feature is on.
pub const BROWSER: bool = cfg!(feature = "web");

/// The label of **Run** in the browser, which tries the open form in the page.
pub const TRY_IT: &str = "Try It";

/// The tooltip of **Try It**.
pub const TRY_IT_TOOLTIP: &str =
    "Tries the form in the page. To run the whole program, build it on a computer";

/// The category the command palette shows for a command that is disabled in the browser.
pub const UNAVAILABLE: &str = "Not in a browser";

/// Why **Stop** and **Pick Widget** are disabled: nothing is built or run in a page.
pub const COMPILER: &str =
    "Not in a browser: it has no Rust compiler, so no program runs here to stop";

/// Why **Package as Flatpak** is disabled: it runs programs of the computer.
pub const PACKAGING: &str =
    "Not in a browser: a page can't build a Flatpak. Use Chassis on a Linux computer";

/// Why **Debug Settings…** is disabled: there is no IDE in a page to debug in.
pub const DEBUGGING: &str =
    "Not in a browser: a page has no IDE to debug in. Use Chassis on a computer";

/// Why **Quit** is disabled: a page can't close itself.
pub const QUIT: &str = "Not in a browser: close the tab to leave Chassis";

/// Why **Tools ▸ Assistant** is disabled: it needs sockets, threads, and the system keychain.
pub const ASSISTANT: &str =
    "Not in a browser: a page can't let other programs connect. Use Chassis on a computer";

/// The folder projects and settings are in, which the page copies to the browser's storage.
/// `chassis/web/projects.js` names it too.
pub const HOME: &str = "/home/user";

/// The folder Chassis and the page pass files through, in the page's memory only.
/// `chassis/web/projects.js` names it too.
pub const MAILBOX: &str = "/tmp/chassis";

/// Says why a command can't work in a browser.
///
/// # Arguments
///
/// * `command` - The command.
///
/// # Returns
///
/// The reason, for the command's tooltip; `None` for a command that works there.
pub fn blocked(command: Command) -> Option<&'static str> {
    match command {
        Command::Stop | Command::PickWidget | Command::Performance => Some(COMPILER),
        Command::Quit => Some(QUIT),
        Command::PackageFlatpak => Some(PACKAGING),
        Command::DebugSettings | Command::OpenInIde | Command::DebugInIde => Some(DEBUGGING),
        _ => None,
    }
}

/// Returns the keys a command has in a browser, where the browser keeps its desktop keys:
/// Ctrl+N opens a window, F5 reloads the page, and F12 opens the developer tools.
///
/// # Arguments
///
/// * `command` - The command.
///
/// # Returns
///
/// Alt+Shift and a letter; `None` for a command whose keys are the desktop's.
pub(crate) fn shortcut(command: Command) -> Option<Shortcut> {
    let letter = match command {
        Command::New => 'n',
        Command::Run => 'r',
        Command::SwitchTab => 's',
        _ => return None,
    };

    Some(alt_shift(letter))
}

/// Returns the keys that open the command palette in a browser: Firefox keeps Ctrl+Shift+P.
///
/// # Returns
///
/// Alt+Shift+P.
pub(crate) fn palette_shortcut() -> Shortcut {
    alt_shift('p')
}

/// Returns the shortcut Alt+Shift and a letter.
///
/// # Arguments
///
/// * `letter` - The letter, in lowercase.
///
/// # Returns
///
/// The shortcut.
fn alt_shift(letter: char) -> Shortcut {
    Shortcut::new(Key::Char(letter), Modifiers::ALT | Modifiers::SHIFT)
}

/// What passes between Chassis's clipboard and the page's.  SDL2 in a browser has a clipboard of
/// its own, which other programs can't see.
#[cfg(any(test, all(target_os = "emscripten", feature = "web")))]
#[derive(Debug, Default)]
struct Clipboard {
    /// The backend's count of clipboard writes after the last step, so a later write is a copy,
    /// even of the same text.
    writes: u64,
    /// Chassis's text, set aside while a key that copies is handled.
    held: Option<String>,
}

#[cfg(any(test, all(target_os = "emscripten", feature = "web")))]
impl Clipboard {
    /// Takes in what the page left in the mailbox, before the frame's input is handled.
    ///
    /// # Arguments
    ///
    /// * `backend` - The window's backend.
    /// * `storage` - The mailbox.
    fn before_step(&mut self, backend: &mut impl Backend, storage: &BrowserStorage) {
        if let Some(text) = storage.take_pasted() {
            backend.set_clipboard_text(&text);
        }

        // A key that copies or cuts was pressed.  Emptied, the clipboard shows whether it copies
        // anything, even the same text.
        if storage.take_copying() {
            self.held = Some(backend.clipboard_text().unwrap_or_default());
            backend.set_clipboard_text("");
        }

        // What the page wrote above is not Chassis's copy.
        self.writes = backend.clipboard_writes();
    }

    /// Looks for text Chassis copied, after the frame's input is handled.
    ///
    /// # Arguments
    ///
    /// * `backend` - The window's backend.
    ///
    /// # Returns
    ///
    /// The text the page should copy; `None` if Chassis copied nothing.
    fn after_step(&mut self, backend: &mut impl Backend) -> Option<String> {
        let copied = backend.clipboard_writes() != self.writes;
        let now = backend.clipboard_text().unwrap_or_default();

        if let Some(held) = self.held.take()
            && now.is_empty()
        {
            backend.set_clipboard_text(&held);
        }

        self.writes = backend.clipboard_writes();
        (copied && !now.is_empty()).then_some(now)
    }
}

#[cfg(all(target_os = "emscripten", not(feature = "web")))]
compile_error!("build Chassis for the browser with `--features web`");

#[cfg(all(target_os = "emscripten", feature = "web"))]
pub use main_loop::run;

/// Chassis's window, driven by the browser's main loop.
#[cfg(all(target_os = "emscripten", feature = "web"))]
mod main_loop {
    use std::ffi::{CString, c_char, c_int, c_void};

    use pushrod::engine::Engine;
    use pushrod::error::Error;
    use pushrod::window::WindowId;
    use pushrod_sdl2::{Application, WindowSettings};

    use super::BrowserStorage;
    use super::Clipboard;
    use crate::app::ChassisState;

    /// What the browser's loop runs.
    struct Running {
        /// The application.
        app: Application<ChassisState>,
        /// Chassis's window.
        window: WindowId,
        /// Where the page leaves what it received.
        storage: Option<BrowserStorage>,
        /// The clipboard, shared with the page.
        clipboard: Clipboard,
    }

    unsafe extern "C" {
        /// Calls `func(arg)` once per animation frame (`fps` 0) until cancelled.
        fn emscripten_set_main_loop_arg(
            func: extern "C" fn(*mut c_void),
            arg: *mut c_void,
            fps: c_int,
            simulate_infinite_loop: c_int,
        );

        /// Stops the main loop.
        fn emscripten_cancel_main_loop();

        /// Runs a script in the page.
        fn emscripten_run_script(script: *const c_char);
    }

    /// Opens the window and hands its loop to the browser.  It returns at once; the application
    /// lives on in the page and runs one [`Application::step`] per animation frame.
    ///
    /// # Arguments
    ///
    /// * `engine` - The engine holding Chassis's window.
    /// * `settings` - How to create the window (the page's canvas).
    /// * `state` - Chassis's state.
    ///
    /// # Returns
    ///
    /// `Ok` once the loop is set up.
    ///
    /// # Errors
    ///
    /// Returns the backend's error when SDL or the window can't be created.
    pub fn run(
        engine: Engine<ChassisState>,
        settings: WindowSettings,
        state: ChassisState,
    ) -> Result<(), Error> {
        let storage = state.keep.storage.clone();
        let mut app = Application::new(state)?;
        let window = app.open_window(engine, settings)?;
        let running = Box::into_raw(Box::new(Running {
            app,
            window,
            storage,
            clipboard: Clipboard::default(),
        }));

        // SAFETY: `running` stays valid until `frame` frees it, after cancelling the loop.  With
        // `simulate_infinite_loop` 0 the call returns, and `main` ends with the runtime kept
        // alive (Emscripten's default), so the loop goes on.
        unsafe { emscripten_set_main_loop_arg(frame, running.cast(), 0, 0) };

        Ok(())
    }

    /// One animation frame: one pass of the loop.  Once the application has ended, the loop is
    /// cancelled and the application dropped.
    ///
    /// # Arguments
    ///
    /// * `arg` - What [`run`] leaked.
    extern "C" fn frame(arg: *mut c_void) {
        // SAFETY: `arg` is what `run` leaked; the browser calls this on the one thread, never
        // re-entered, and never again after the loop is cancelled.
        let running = unsafe { &mut *arg.cast::<Running>() };

        if let Some(storage) = &running.storage
            && let Some(backend) = running.app.backend(running.window)
        {
            running.clipboard.before_step(backend, storage);
        }

        let going = running.app.step();

        if let Some(backend) = running.app.backend(running.window)
            && let Some(text) = running.clipboard.after_step(backend)
        {
            copy_to_page(text);
        }

        if !going {
            // SAFETY: the loop is cancelled, so nothing reads `arg` again.
            unsafe {
                emscripten_cancel_main_loop();
                drop(Box::from_raw(arg.cast::<Running>()));
            }
        }
    }

    /// Hands the page text for its clipboard.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    fn copy_to_page(text: String) {
        // As JSON, the text is a string literal whatever is in it.
        let script = format!("chassisBrowser.copied({})", serde_json::Value::from(text));

        if let Ok(script) = CString::new(script) {
            // SAFETY: `script` is a NUL-terminated string that outlives the call.
            unsafe { emscripten_run_script(script.as_ptr()) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pushrod::backend::headless::HeadlessBackend;
    use pushrod::geometry::size;
    use tempfile::TempDir;

    #[test]
    fn every_reason_says_it_is_the_browser() {
        for command in Command::ALL {
            if let Some(reason) = blocked(command) {
                assert!(reason.starts_with(UNAVAILABLE), "{command:?}: {reason}");
            }
        }

        assert!(ASSISTANT.starts_with(UNAVAILABLE));
    }

    #[test]
    fn designing_and_trying_are_not_blocked() {
        for command in [
            Command::New,
            Command::Open,
            Command::Save,
            Command::Preview,
            Command::Run,
            Command::SwitchTab,
            Command::BackendSdl3,
        ] {
            assert_eq!(blocked(command), None, "{command:?}");
        }
    }

    /// The window's backend, the clipboard shared with the page, and the mailbox.
    struct Page {
        backend: HeadlessBackend,
        clipboard: Clipboard,
        storage: BrowserStorage,
        dir: TempDir,
    }

    impl Page {
        fn new() -> Self {
            let dir = TempDir::new().unwrap();
            let storage =
                BrowserStorage::new(dir.path().join("home"), dir.path().join("mailbox")).unwrap();

            Self {
                backend: HeadlessBackend::new(size(10, 10)),
                clipboard: Clipboard::default(),
                storage,
                dir,
            }
        }

        /// Leaves a file in the mailbox, as the page does.
        fn leave(&self, name: &str, text: &str) {
            // storage-check: allow (the test stands in for the page, outside any project)
            std::fs::write(self.dir.path().join("mailbox").join(name), text).unwrap();
        }

        /// Runs a frame in which Chassis copies `copied`, if anything, and returns what the page
        /// is given.
        fn frame(&mut self, copied: Option<&str>) -> Option<String> {
            self.clipboard.before_step(&mut self.backend, &self.storage);

            if let Some(text) = copied {
                self.backend.set_clipboard_text(text);
            }

            self.clipboard.after_step(&mut self.backend)
        }
    }

    #[test]
    fn pasted_text_reaches_chassis_and_is_not_sent_back() {
        let mut page = Page::new();

        page.leave("paste", "outside");
        assert_eq!(page.frame(None), None);
        assert_eq!(page.backend.clipboard_text().as_deref(), Some("outside"));
    }

    #[test]
    fn what_chassis_copies_is_given_to_the_page_once() {
        let mut page = Page::new();

        assert_eq!(
            page.frame(Some("from a menu")).as_deref(),
            Some("from a menu")
        );
        assert_eq!(page.frame(None), None);
    }

    #[test]
    fn copying_the_same_text_again_with_a_key_gives_it_again() {
        let mut page = Page::new();

        for _ in 0..2 {
            page.leave("copy", "");
            assert_eq!(page.frame(Some("same")).as_deref(), Some("same"));
        }
    }

    #[test]
    fn copying_the_same_text_again_without_a_key_gives_it_again() {
        let mut page = Page::new();

        for _ in 0..2 {
            assert_eq!(page.frame(Some("same")).as_deref(), Some("same"));
            assert_eq!(page.frame(None), None);
        }
    }

    #[test]
    fn a_key_that_copies_nothing_leaves_the_clipboard_as_it_was() {
        let mut page = Page::new();

        page.leave("paste", "kept");
        page.frame(None);
        page.leave("copy", "");
        assert_eq!(page.frame(None), None);
        assert_eq!(page.backend.clipboard_text().as_deref(), Some("kept"));
    }
}
