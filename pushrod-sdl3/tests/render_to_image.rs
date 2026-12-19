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

//! Render to image (issue #473): a form rendered with `WidgetCache::render_to_image` matches what
//! the window shows (compared with the golden-image harness), scale 2 doubles the resolution, and
//! rendering leaves no texture behind.
//!
//! Both renders happen on the same machine, so this runs on every `cargo test`.  The SDL checks
//! share one test function because SDL's video subsystem is initialized once.

use pushrod::backend::Backend;
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::geometry::Size;
use pushrod::image::Image;
use pushrod::widget::Widget;
use pushrod_sdl3::{Sdl3Backend, WindowSettings};
use pushrod_widgets::prelude::*;
use support::golden::{Pixels, compare, load_png};

#[allow(dead_code)] // Only `compare` and `load_png` are used here.
#[path = "../../pushrod-sdl2/tests/support/mod.rs"]
mod support;

/// The window's size.
const WINDOW: Size = Size { w: 320, h: 200 };

/// Converts a rendered image to the harness's pixels.
///
/// # Arguments
///
/// * `image` - The rendered image.
///
/// # Returns
///
/// The same pixels, for [`compare`].
fn pixels_of(image: &Image) -> Pixels {
    Pixels {
        w: image.width(),
        h: image.height(),
        rgba: image.pixels().to_vec(),
    }
}

#[test]
fn a_form_renders_to_what_the_window_shows() {
    if std::env::var_os("SDL_VIDEODRIVER").is_none() {
        // SAFETY: set before any other thread in this test binary reads the environment.
        unsafe { std::env::set_var("SDL_VIDEODRIVER", "dummy") };
    }

    if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
        // SAFETY: as above.
        unsafe { std::env::set_var("SDL_RENDER_DRIVER", "software") };
    }

    let mut backend = Sdl3Backend::new(&WindowSettings::new("render to image", WINDOW)).unwrap();
    let mut cache = WidgetCache::new();
    let mut panel = Panel::new().at(0, 0).size(WINDOW.w, WINDOW.h);

    panel.set_color(Color::RGBA(225, 225, 225, 255));

    let panel = cache.add(Box::new(panel));

    cache.add_child(
        panel,
        Box::new(Text::new("Sample text").at(10, 10).size(200, 18)),
    );
    cache.add_child(
        panel,
        Box::new(Button::new("Press me").at(10, 36).size(120, 24)),
    );
    cache.add_child(
        panel,
        Box::new(CheckBox::new("Remember me").at(140, 36).size(150, 24)),
    );
    cache.add_child(
        panel,
        Box::new(ProgressBar::new(100.0).at(10, 70).size(200, 16).value(40.0)),
    );
    cache.draw_loop(&mut backend);

    let path = std::env::temp_dir().join(format!("pushrod-render-{}.png", std::process::id()));

    backend.save_screenshot(path.to_str().unwrap()).unwrap();

    let on_screen = load_png(&path).unwrap();

    std::fs::remove_file(&path).unwrap();

    let textures = backend.live_textures();
    let image = cache.render_to_image(panel, 1.0, &mut backend).unwrap();

    assert_eq!((image.width(), image.height()), (WINDOW.w, WINDOW.h));
    assert!(
        compare(&pixels_of(&image), &on_screen).matches,
        "the rendered image differs from the window"
    );

    let double = cache.render_to_image(panel, 2.0, &mut backend).unwrap();

    assert_eq!(
        (double.width(), double.height()),
        (WINDOW.w * 2, WINDOW.h * 2)
    );
    assert_eq!(
        backend.live_textures(),
        textures,
        "rendering leaked a texture"
    );
}
