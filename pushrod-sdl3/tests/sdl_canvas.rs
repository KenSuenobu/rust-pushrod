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

//! SDL canvas (issue #790): plain `SDL3` drawing code renders inside the widget, through the
//! renderer the widget hands it, and stays inside the widget's texture.
//!
//! The checks share one test function because SDL's video subsystem is initialized once.

use pushrod::cache::WidgetCache;
use pushrod::geometry::{Size, point, size};
use pushrod::preferences::{Preferences, SystemPreferences};
use pushrod::root_widget::RootWidget;
use pushrod_sdl3::sdl_canvas::SdlCanvas;
use pushrod_sdl3::sdl3::pixels::Color as SdlColor;
use pushrod_sdl3::sdl3::rect::Rect as SdlRect;
use pushrod_sdl3::sdl3::render::FRect;
use pushrod_sdl3::{Sdl3Backend, WindowSettings};
use support::golden::{Pixels, load_png};

#[allow(dead_code)] // Only `load_png` is used here.
#[path = "../../pushrod-sdl2/tests/support/mod.rs"]
mod support;

/// The window's size.
const WINDOW: Size = Size { w: 200, h: 120 };

/// Returns the color of one pixel.
///
/// # Arguments
///
/// * `pixels` - The picture.
/// * `x`, `y` - The pixel.
///
/// # Returns
///
/// Its red, green, and blue.
fn rgb(pixels: &Pixels, x: u32, y: u32) -> [u8; 3] {
    let at = ((y * pixels.w + x) * 4) as usize;

    [pixels.rgba[at], pixels.rgba[at + 1], pixels.rgba[at + 2]]
}

#[test]
fn sdl_drawing_renders_inside_the_canvas_and_nowhere_else() {
    if std::env::var_os("SDL_VIDEODRIVER").is_none() {
        // SAFETY: set before any other thread in this test binary reads the environment.
        unsafe { std::env::set_var("SDL_VIDEODRIVER", "dummy") };
    }

    if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
        // SAFETY: as above.
        unsafe { std::env::set_var("SDL_RENDER_DRIVER", "software") };
    }

    let mut backend = Sdl3Backend::new(&WindowSettings::new("sdl canvas", WINDOW)).unwrap();
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(WINDOW)));

    // Red over far more than the canvas, then a blue square in its top left-hand corner; the
    // closure also changes the renderer's state, which the canvas puts back.
    let canvas = SdlCanvas::new(point(40, 30), size(80, 50), |canvas, size, scale, _| {
        assert_eq!(size, Size { w: 80, h: 50 });
        assert!(scale > 0.0);

        canvas.set_draw_color(SdlColor::RGB(255, 0, 0));
        canvas
            .fill_rect(FRect::new(-500.0, -500.0, 2000.0, 2000.0))
            .unwrap();
        canvas.set_draw_color(SdlColor::RGB(0, 0, 255));
        canvas.fill_rect(FRect::new(0.0, 0.0, 10.0, 10.0)).unwrap();
        canvas.set_clip_rect(SdlRect::new(0, 0, 1, 1));
        canvas.set_scale(3.0, 3.0).unwrap();
    });
    let id = cache.add_child(0, Box::new(canvas));

    cache.draw_loop(&mut backend);

    let path = std::env::temp_dir().join(format!("pushrod-sdl-canvas-{}.png", std::process::id()));

    backend.save_screenshot(path.to_str().unwrap()).unwrap();

    let shot = load_png(&path).unwrap();

    std::fs::remove_file(&path).unwrap();

    assert_eq!(rgb(&shot, 41, 31), [0, 0, 255], "the corner of the canvas");
    assert_eq!(rgb(&shot, 100, 60), [255, 0, 0], "the middle of the canvas");
    assert_eq!(
        rgb(&shot, 119, 79),
        [255, 0, 0],
        "the far corner of the canvas"
    );

    for (x, y) in [(39, 31), (41, 29), (120, 60), (100, 80), (5, 5)] {
        assert_ne!(
            rgb(&shot, x, y),
            [255, 0, 0],
            "the drawing left the canvas at {x}, {y}"
        );
    }

    // Rendering the canvas to an image runs the same closure.
    let image = cache.render_to_image(id, 1.0, &mut backend).unwrap();
    let pixels = Pixels {
        w: image.width(),
        h: image.height(),
        rgba: image.pixels().to_vec(),
    };

    assert_eq!((pixels.w, pixels.h), (80, 50));
    assert_eq!(rgb(&pixels, 1, 1), [0, 0, 255]);
    assert_eq!(rgb(&pixels, 60, 30), [255, 0, 0]);

    // Under high contrast the painter is wrapped; the renderer still comes through, and what
    // the closure draws is left as it is.
    cache.follow_preferences(Preferences::all());
    cache.set_system_preferences(SystemPreferences::default().with_high_contrast(true));
    cache.draw_loop(&mut backend);

    let image = cache.render_to_image(id, 1.0, &mut backend).unwrap();
    let pixels = Pixels {
        w: image.width(),
        h: image.height(),
        rgba: image.pixels().to_vec(),
    };

    assert_eq!(
        rgb(&pixels, 60, 30),
        [255, 0, 0],
        "drawn under high contrast"
    );
}
