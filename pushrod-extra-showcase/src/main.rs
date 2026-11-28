// Pushrod Extra Showcase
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

//! Opens the Pushrod Extra Showcase window: `cargo run -p pushrod-extra-showcase`.

use std::process::ExitCode;

use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod_sdl2::WindowSettings;
use pushrod_showcase::settings;
use pushrod_showcase::shell::{ShowcaseState, WINDOW_H, WINDOW_W};

/// Opens the window and runs until it is closed.
///
/// # Returns
///
/// Success, or failure with the error printed.
fn main() -> ExitCode {
    let mut engine: Engine<ShowcaseState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut window = WindowSettings::new(pushrod_extra_showcase::TITLE, size(WINDOW_W, WINDOW_H));

    window.resizable = true;

    let state =
        pushrod_extra_showcase::build(&mut engine, settings::path_for("pushrod-extra-showcase"));

    match pushrod_sdl2::run(engine, window, state) {
        Ok(_) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
