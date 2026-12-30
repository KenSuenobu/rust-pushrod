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

//! The mesh primitive (issue #789): one mesh scene drawn by `SDL2` matches its golden image, and
//! the headless backend's software rasterizer matches the same golden, at 1x and 2x.  The scene
//! reaches past the surface and draws through a clip rectangle, so the goldens also show that
//! clipping holds.  `pushrod-sdl3/tests/mesh.rs` compares `SDL3` with the same goldens.
//!
//! The SDL checks share one test function because SDL's video subsystem is initialized once.

use pushrod::backend::Backend;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::image::Image;
use pushrod_sdl2::{Sdl2Backend, WindowSettings};
use support::golden::{Pixels, check_golden, compare, golden_dir, load_png};

#[allow(dead_code)] // Only `golden` and `mesh` are used here.
mod support;

/// Converts a rendered image to the harness's pixels.
///
/// # Arguments
///
/// * `image` - The rendered image.
///
/// # Returns
///
/// The same pixels.
fn pixels_of(image: &Image) -> Pixels {
    Pixels {
        w: image.width(),
        h: image.height(),
        rgba: image.pixels().to_vec(),
    }
}

/// Renders the mesh scene with a backend.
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
    let image = backend
        .render_to_image(support::mesh::SIZE, scale, &mut support::mesh::paint)
        .unwrap();

    pixels_of(&image)
}

#[test]
fn the_same_mesh_draws_the_same_on_sdl2_and_headless() {
    if std::env::var_os("SDL_VIDEODRIVER").is_none() {
        // SAFETY: set before any other thread in this test binary reads the environment.
        unsafe { std::env::set_var("SDL_VIDEODRIVER", "dummy") };
    }

    if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
        // SAFETY: as above.
        unsafe { std::env::set_var("SDL_RENDER_DRIVER", "software") };
    }

    let mut sdl2 = Sdl2Backend::new(&WindowSettings::new("mesh", support::mesh::SIZE)).unwrap();
    let mut headless = HeadlessBackend::new(support::mesh::SIZE);
    let textures = sdl2.live_textures();
    let mut failures = Vec::new();

    for (name, scale) in [("mesh", 1.0), ("mesh-2x", 2.0)] {
        let drawn = render(&mut sdl2, scale);

        failures.extend(check_golden(name, &drawn));

        let golden = load_png(&golden_dir().join(format!("{name}.png"))).unwrap();
        let soft = render(&mut headless, scale);
        let result = compare(&soft, &golden);

        if !result.matches {
            failures.push(format!(
                "{name}: the headless picture differs from the golden in {} pixels",
                result.bad
            ));
        }
    }

    assert!(failures.is_empty(), "{failures:#?}");
    assert_eq!(
        sdl2.live_textures(),
        textures,
        "a freed mesh texture was left behind"
    );
}
