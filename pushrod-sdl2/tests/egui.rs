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

//! egui inside a `Widget` (issue #791): the panel drawn by `SDL2` matches the goldens in
//! `pushrod-sdl2/tests/golden`, at 1x, 1.5x and 2x, which the headless backend and the other SDL match
//! too, so egui looks the same on all three.

use pushrod::backend::Backend;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::widget::Widget;
use pushrod_sdl2::{Sdl2Backend, WindowSettings};
use support::golden::{Pixels, check_golden};

#[allow(dead_code)] // Only `golden` and `egui` are used here.
#[path = "../../pushrod-sdl2/tests/support/mod.rs"]
mod support;

#[path = "../../pushrod-sdl2/tests/support/egui.rs"]
mod scene;

/// Renders the panel with a backend.
///
/// # Arguments
///
/// * `backend` - The backend.
/// * `scale` - Physical pixels per logical pixel.
///
/// # Returns
///
/// The picture.
fn render(backend: &mut dyn Backend, scale: f32) -> Pixels {
    let panel = scene::panel();
    let image = backend
        .render_to_image(scene::SIZE, scale, &mut |p| panel.paint(p))
        .unwrap();

    Pixels {
        w: image.width(),
        h: image.height(),
        rgba: image.pixels().to_vec(),
    }
}

#[test]
fn an_egui_panel_looks_the_same_on_sdl2_and_headless() {
    if std::env::var_os("SDL_VIDEODRIVER").is_none() {
        // SAFETY: set before any other thread in this test binary reads the environment.
        unsafe { std::env::set_var("SDL_VIDEODRIVER", "dummy") };
    }

    if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
        // SAFETY: as above.
        unsafe { std::env::set_var("SDL_RENDER_DRIVER", "software") };
    }

    let mut sdl = Sdl2Backend::new(&WindowSettings::new("egui", scene::SIZE)).unwrap();
    let mut headless = HeadlessBackend::new(scene::SIZE);
    let mut failures = Vec::new();

    for (name, scale) in [("egui", 1.0), ("egui-1.5x", 1.5), ("egui-2x", 2.0)] {
        failures.extend(check_golden(name, &render(&mut sdl, scale)));
        failures.extend(check_golden(name, &render(&mut headless, scale)));
    }

    assert!(failures.is_empty(), "{failures:#?}");
}
