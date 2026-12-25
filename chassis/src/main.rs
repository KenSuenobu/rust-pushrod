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
//! subcommand, it runs the command-line generator: `chassis generate [project]`,
//! `chassis check [project]`, and `chassis import <file or folder> [project]`.  `chassis --mcp-stdio <project>` opens the project in the window
//! and serves MCP on standard input and output, for an AI assistant's client.

use std::path::{Path, PathBuf};

use pushrod::engine::Engine;
use pushrod::registry::WidgetRegistry;
use pushrod_sdl2::WindowSettings;

/// Opens the window when there are no arguments; otherwise runs the command line with every
/// Pushrod widget registered.  Exits with the command's code.
fn main() {
    let code = if std::env::args_os().len() <= 1 {
        open_window(None)
    } else if let Some(project) = chassis::cli::mcp_stdio_project(std::env::args_os()) {
        open_window(Some(project))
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
/// # Arguments
///
/// * `mcp_stdio` - For `chassis --mcp-stdio <project>`, the project to open, served over MCP on
///   standard input and output; `None` to reopen the last project, and to listen for assistants
///   when the person left **Tools ▸ Assistant ▸ Allow Connections** on.
///
/// # Returns
///
/// [`chassis::cli::EXIT_OK`], or [`chassis::cli::EXIT_FAILURE`] with the error printed if the
/// window or the project could not be opened.
fn open_window(mcp_stdio: Option<PathBuf>) -> i32 {
    let settings = chassis::settings::Settings::load();
    let window_size = chassis::settings::opening_size(&settings);
    let mut engine = Engine::new(window_size, 30);
    let mut window = WindowSettings::new(chassis::app::TITLE, window_size);

    window.resizable = true;

    let mut state = chassis::app::build(&mut engine);

    state.settings = settings;
    // Code intelligence, when rust-analyzer is installed; without it the Code tab works as before.
    state.intelligence.program = Some(chassis::code::lsp::RUST_ANALYZER.into());

    if mcp_stdio.is_some() {
        // The client's project opens, not the last one.
        state.settings.last_project = None;
    }

    chassis::app::restore_session(&mut state, &mut engine);

    match &mcp_stdio {
        Some(project) => {
            if let Err(error) = serve_stdio(&mut state, &mut engine, project) {
                eprintln!("{error}");
                return chassis::cli::EXIT_FAILURE;
            }
        }
        None => chassis::assistant::restore(&mut state, &mut engine),
    }

    match pushrod_sdl2::run(engine, window, state) {
        Ok(mut state) => {
            // An application started with Run ends with Chassis.
            state.build.shutdown();
            state.intelligence.shutdown();
            // Assistants are disconnected when Chassis ends.
            state.assistant.stop();
            chassis::cli::EXIT_OK
        }
        Err(error) => {
            eprintln!("{error}");
            chassis::cli::EXIT_FAILURE
        }
    }
}

/// Opens the project of `chassis --mcp-stdio <project>` and serves MCP on standard input and
/// output.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `engine` - The engine, whose UI thread runs the tool calls.
/// * `project` - The project's directory.
///
/// # Returns
///
/// `Ok` once the project is open and the serving has started.
///
/// # Errors
///
/// The message when the project can't be opened or the serving can't start.
fn serve_stdio(
    state: &mut chassis::app::ChassisState,
    engine: &mut Engine<chassis::app::ChassisState>,
    project: &Path,
) -> Result<(), String> {
    let opened = chassis::project::io::open_project(project).map_err(|error| error.to_string())?;

    chassis::app::set_project(state, engine, opened);
    chassis::assistant::server::serve_stdio(engine.sender())
        .map_err(|error| format!("MCP on standard input and output could not start: {error}"))?;
    Ok(())
}
