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

//! An egui panel beside Pushrod widgets, on `SDL3`: the same window as
//! the `egui_panel` example of `pushrod-sdl2`, compiled from the same file.
//!
//! - Type in the panel's field, or move its slider: the line on the left follows.
//! - Type in the Pushrod field and click **Send to egui**: the panel follows.
//! - Copy and paste between the two fields; they share the system clipboard.
//! - Press Tab to go through both, and drag the egui window by its title.
//!
//! Run it with `cargo run -p pushrod-sdl3 --example egui_panel_sdl3`.  Pass `--screenshot <file.png>` to
//! draw one frame, save it, and exit.  All sample data is fictional.

#[path = "../../../pushrod-sdl2/examples/egui_panel/scene.rs"]
mod scene;

use pushrod::engine::Engine;
use pushrod_sdl3::{Sdl3Backend, WindowSettings};

pub fn main() -> Result<(), pushrod::error::Error> {
    let settings = WindowSettings::new(scene::TITLE, scene::WINDOW);
    let mut engine: Engine = Engine::new(scene::WINDOW, 60);
    let args: Vec<String> = std::env::args().collect();

    scene::build(&mut engine);

    if let Some(index) = args.iter().position(|a| a == "--screenshot")
        && let Some(path) = args.get(index + 1)
    {
        let mut backend = Sdl3Backend::new(&settings)?;

        engine.widgets().draw_loop(&mut backend);
        return backend.save_screenshot(path);
    }

    pushrod_sdl3::run(engine, settings, ())?;
    Ok(())
}
