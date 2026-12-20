//! Opens the Hello window.  Run it with `cargo run -p chassis-hello`, or open
//! `examples/chassis/hello/Cargo.toml` in Chassis and press **F5**.

use chassis_hello::app;
use chassis_hello::{WINDOW_H, WINDOW_W};
use pushrod::geometry::size;
use pushrod_sdl2::WindowSettings;

/// Builds the window and runs it until it is closed.
fn main() {
    let (engine, state) = match app::build() {
        Ok(built) => built,
        Err(error) => {
            eprintln!("hello.prsc: {error}");
            std::process::exit(1);
        }
    };

    if let Err(error) = pushrod_sdl2::run(
        engine,
        WindowSettings::new("Hello, Chassis", size(WINDOW_W, WINDOW_H)),
        state,
    ) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
