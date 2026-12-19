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

//! Opens the Chassis Showcase window.  Run it with `cargo run -p chassis-showcase`, or open
//! `examples/chassis-showcase/Cargo.toml` in Chassis and press **F5**.
//!
//! * `--screenshots <dir>` writes one image per page instead of opening the window.

use chassis_showcase::app::{self, AppState, WINDOW_H, WINDOW_W};
use chassis_showcase::{settings, tour};
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod_sdl2::WindowSettings;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    // Silent unless `RUST_LOG` is set, e.g. `RUST_LOG=pushrod=debug`.
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("off")).init();

    let mut args = std::env::args().skip(1);
    let result = match (args.next().as_deref(), args.next()) {
        (None, _) => open_window().map_err(|error| error.to_string()),
        (Some("--screenshots"), Some(dir)) => {
            tour::write_screenshots(&PathBuf::from(&dir)).map(|count| {
                println!("screenshots: {count} images written to {dir}");
            })
        }
        _ => Err("usage: chassis-showcase [--screenshots <dir>]".to_string()),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// Opens the interactive window.
///
/// # Returns
///
/// `Ok` when the window closes.
///
/// # Errors
///
/// Returns the error of loading the forms, or the backend's error.
fn open_window() -> Result<(), pushrod::error::Error> {
    let mut engine: Engine<AppState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut window = WindowSettings::new("Chassis Showcase", size(WINDOW_W, WINDOW_H));

    window.resizable = true;

    // The window's size and position, and each page's split positions, column widths, tabs, and
    // expanders, are remembered between launches (issue #467).
    engine.set_application_name("Chassis Showcase");

    let state = app::build(&mut engine, settings::default_path())?;

    pushrod_sdl2::run(engine, window, state)?;

    Ok(())
}
