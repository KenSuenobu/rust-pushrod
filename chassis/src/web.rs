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

use crate::commands::Command;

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

/// Why **Stop** is disabled: nothing is built or run in a page.
pub const COMPILER: &str =
    "Not in a browser: it has no Rust compiler, so no program runs here to stop";

/// Why **Package as Flatpak** is disabled: it runs programs of the computer.
pub const PACKAGING: &str =
    "Not in a browser: a page can't build a Flatpak. Use Chassis on a Linux computer";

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
        Command::Stop => Some(COMPILER),
        Command::Quit => Some(QUIT),
        Command::PackageFlatpak => Some(PACKAGING),
        _ => None,
    }
}

#[cfg(all(target_os = "emscripten", not(feature = "web")))]
compile_error!("build Chassis for the browser with `--features web`");

#[cfg(all(target_os = "emscripten", feature = "web"))]
pub use main_loop::run;

/// Chassis's window, driven by the browser's main loop.
#[cfg(all(target_os = "emscripten", feature = "web"))]
mod main_loop {
    use std::ffi::{c_int, c_void};

    use pushrod::engine::Engine;
    use pushrod::error::Error;
    use pushrod_sdl2::{Application, WindowSettings};

    use crate::app::ChassisState;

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
        let mut app = Application::new(state)?;

        app.open_window(engine, settings)?;

        let app = Box::into_raw(Box::new(app));

        // SAFETY: `app` stays valid until `frame` frees it, after cancelling the loop.  With
        // `simulate_infinite_loop` 0 the call returns, and `main` ends with the runtime kept
        // alive (Emscripten's default), so the loop goes on.
        unsafe { emscripten_set_main_loop_arg(frame, app.cast(), 0, 0) };

        Ok(())
    }

    /// One animation frame: one pass of the loop.  Once the application has ended, the loop is
    /// cancelled and the application dropped.
    ///
    /// # Arguments
    ///
    /// * `arg` - The application, as [`run`] leaked it.
    extern "C" fn frame(arg: *mut c_void) {
        let app = arg.cast::<Application<ChassisState>>();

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
