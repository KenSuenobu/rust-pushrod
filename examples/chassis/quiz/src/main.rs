//! Opens the Quiz window.  Run it with `cargo run -p chassis-quiz`, or open
//! `examples/chassis/quiz/Cargo.toml` in Chassis and press **F5**.

use chassis_quiz::app;
use chassis_quiz::{WINDOW_H, WINDOW_W};
use pushrod::geometry::size;
use pushrod_sdl2::WindowSettings;

/// Builds the window and runs it until it is closed.
fn main() {
    let (engine, state) = match app::build() {
        Ok(built) => built,
        Err(error) => {
            eprintln!("quiz.prsc: {error}");
            std::process::exit(1);
        }
    };

    if let Err(error) = pushrod_sdl2::run(
        engine,
        WindowSettings::new("Quiz", size(WINDOW_W, WINDOW_H)),
        state,
    ) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
