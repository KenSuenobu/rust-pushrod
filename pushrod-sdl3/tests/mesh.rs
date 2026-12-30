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

//! The mesh primitive (issue #789): the mesh scene of `pushrod-sdl2/tests/mesh.rs` drawn by
//! `SDL3` matches its goldens, at 1x and 2x.  The scene reaches past the surface and draws
//! through a clip rectangle, so clipping is compared too.
//!
//! `SDL3` has goldens of its own (`mesh-sdl3`), because its software renderer samples a textured
//! triangle differently: `SDL2` pulls the largest texture coordinate in by one texel, and
//! `SDL3` 3.4 does not, so only `SDL3` shows the texture's last column there.  The rest of the
//! scene is the same.
//!
//! The SDL checks share one test function because SDL's video subsystem is initialized once.

use pushrod::backend::Backend;
use pushrod::image::Image;
use pushrod_sdl3::{Sdl3Backend, WindowSettings};
use support::golden::{Pixels, check_golden};

#[allow(dead_code)] // Only `golden` and `mesh` are used here.
#[path = "../../pushrod-sdl2/tests/support/mod.rs"]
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
fn the_mesh_scene_matches_its_goldens_on_sdl3() {
    if std::env::var_os("SDL_VIDEODRIVER").is_none() {
        // SAFETY: set before any other thread in this test binary reads the environment.
        unsafe { std::env::set_var("SDL_VIDEODRIVER", "dummy") };
    }

    if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
        // SAFETY: as above.
        unsafe { std::env::set_var("SDL_RENDER_DRIVER", "software") };
    }

    let mut sdl3 = Sdl3Backend::new(&WindowSettings::new("mesh", support::mesh::SIZE)).unwrap();
    let textures = sdl3.live_textures();
    let failures: Vec<String> = [("mesh-sdl3", 1.0), ("mesh-sdl3-2x", 2.0)]
        .into_iter()
        .filter_map(|(name, scale)| check_golden(name, &render(&mut sdl3, scale)))
        .collect();

    assert!(failures.is_empty(), "{failures:#?}");
    assert_eq!(
        sdl3.live_textures(),
        textures,
        "a freed mesh texture was left behind"
    );
}
