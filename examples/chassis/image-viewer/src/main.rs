//! Opens the Image viewer window.  Run it with `cargo run -p chassis-image-viewer`, or open
//! `examples/chassis/image-viewer/Cargo.toml` in Chassis and press **F5**.

use chassis_image_viewer::app;
use chassis_image_viewer::{WINDOW_H, WINDOW_W};
use pushrod::geometry::size;
use pushrod_sdl2::WindowSettings;

/// Builds the window and runs it until it is closed.
fn main() {
    let (engine, state) = match app::build() {
        Ok(built) => built,
        Err(error) => {
            eprintln!("image-viewer.prsc: {error}");
            std::process::exit(1);
        }
    };

    if let Err(error) = pushrod_sdl2::run(
        engine,
        WindowSettings::new("Image Viewer", size(WINDOW_W, WINDOW_H)),
        state,
    ) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
