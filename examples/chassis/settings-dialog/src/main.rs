//! Opens the Settings dialog example's window.  Run it with `cargo run -p chassis-settings-dialog`,
//! or open `examples/chassis/settings-dialog/Cargo.toml` in Chassis and press **F5**.

use chassis_settings_dialog::app;
use chassis_settings_dialog::{WINDOW_H, WINDOW_W};
use pushrod::geometry::size;
use pushrod_sdl2::WindowSettings;

/// Builds the window and runs it until it is closed.
fn main() {
    let (engine, state) = match app::build() {
        Ok(built) => built,
        Err(error) => {
            eprintln!("settings.prsc: {error}");
            std::process::exit(1);
        }
    };

    if let Err(error) = pushrod_sdl2::run(
        engine,
        WindowSettings::new("Settings dialog", size(WINDOW_W, WINDOW_H)),
        state,
    ) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
