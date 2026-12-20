//! Opens the Dice window.  Run it with `cargo run -p chassis-dice`, or open
//! `examples/chassis/dice/Cargo.toml` in Chassis and press **F5**.

use chassis_dice::app;
use chassis_dice::{WINDOW_H, WINDOW_W};
use pushrod::geometry::size;
use pushrod_sdl2::WindowSettings;

/// Builds the window and runs it until it is closed.
fn main() {
    // The clock seeds the dice, so every run rolls differently.
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |t| t.as_nanos() as u64);
    let (engine, state) = match app::build(seed) {
        Ok(built) => built,
        Err(error) => {
            eprintln!("dice.prsc: {error}");
            std::process::exit(1);
        }
    };

    if let Err(error) = pushrod_sdl2::run(
        engine,
        WindowSettings::new("Dice", size(WINDOW_W, WINDOW_H)),
        state,
    ) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
