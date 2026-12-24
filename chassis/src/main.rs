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

//! The `chassis` command.  Run without arguments, it opens the Chassis window; with a
//! subcommand, it runs the command-line generator: `chassis generate [project]` and
//! `chassis check [project]`.

use pushrod::engine::Engine;
use pushrod::registry::WidgetRegistry;
use pushrod_sdl2::WindowSettings;

/// Opens the window when there are no arguments; otherwise runs the command line with every
/// Pushrod widget registered.  Exits with the command's code.
fn main() {
    let code = if std::env::args_os().len() <= 1 {
        open_window()
    } else {
        let mut registry = WidgetRegistry::new();

        pushrod_widgets::register(&mut registry);

        chassis::cli::run(
            std::env::args_os(),
            &registry,
            &mut std::io::stdout(),
            &mut std::io::stderr(),
        )
    };

    std::process::exit(code);
}

/// Opens the Chassis window and runs until it is closed.
///
/// # Returns
///
/// [`chassis::cli::EXIT_OK`], or [`chassis::cli::EXIT_FAILURE`] with the error printed if the
/// window could not be opened.
fn open_window() -> i32 {
    let settings = chassis::settings::Settings::load();
    let window_size = chassis::settings::opening_size(&settings);
    let mut engine = Engine::new(window_size, 30);
    let mut window = WindowSettings::new(chassis::app::TITLE, window_size);

    window.resizable = true;

    let mut state = chassis::app::build(&mut engine);

    state.settings = settings;
    // Code intelligence, when rust-analyzer is installed; without it the Code tab works as before.
    state.intelligence.program = Some(chassis::code::lsp::RUST_ANALYZER.into());
    chassis::app::restore_session(&mut state, &mut engine);

    match pushrod_sdl2::run(engine, window, state) {
        Ok(mut state) => {
            // An application started with Run ends with Chassis.
            state.build.shutdown();
            state.intelligence.shutdown();
            chassis::cli::EXIT_OK
        }
        Err(error) => {
            eprintln!("{error}");
            chassis::cli::EXIT_FAILURE
        }
    }
}
