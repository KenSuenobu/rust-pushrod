//! Opens the Temperature converter window: `cargo run -p chassis-example-temperature`.
//!
//! * `--screenshot <file>` writes the window as a PNG instead of opening it.

use chassis_example_temperature::screenshot;
use chassis_example_temperature::{build, window_size};
use pushrod::engine::Engine;
use pushrod_sdl2::WindowSettings;
use std::path::Path;

/// Loads the form and runs the window until it is closed.
fn main() {
    let mut args = std::env::args().skip(1);

    if let (Some("--screenshot"), Some(path)) = (args.next().as_deref(), args.next()) {
        screenshot::prepare_sdl();

        if let Err(message) = screenshot::render(Path::new(&path)) {
            eprintln!("{message}");
            std::process::exit(1);
        }

        return;
    }

    let mut engine = Engine::new(window_size(), 30);
    let state = match build(&mut engine) {
        Ok(state) => state,
        Err(error) => {
            eprintln!("temperature.prsc: {error}");
            std::process::exit(1);
        }
    };
    let window = WindowSettings::new("Temperature", window_size());

    if let Err(error) = pushrod_sdl2::run(engine, window, state) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
