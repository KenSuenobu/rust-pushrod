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

//! GPU canvas (issue #792): the textured cube of the `gpu_cube` example renders inside the
//! widget through `SDL3`'s GPU API, stays inside it, follows its size and the scale factor, and
//! lets another widget draw over it.
//!
//! The test needs a real GPU device and a display.  Where `SDL3` cannot open a window or create
//! a device (a machine with no display, or the `dummy` video driver), it says so and passes
//! without drawing: the placeholder shown there is covered by the unit tests in
//! `pushrod-sdl3/src/gpu_canvas.rs`.
//!
//! The checks share one test function because SDL's video subsystem is initialized once.

use pushrod::backend::Backend;
use pushrod::cache::WidgetCache;
use pushrod::geometry::{Size, point, size};
use pushrod::root_widget::RootWidget;
use pushrod_sdl3::gpu_canvas::{GpuCanvas, use_gpu_device};
use pushrod_sdl3::sdl_canvas::SdlCanvas;
use pushrod_sdl3::sdl3::pixels::Color as SdlColor;
use pushrod_sdl3::{Sdl3Backend, WindowSettings};
use scene::Cube;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use support::golden::{Pixels, load_png};

#[allow(dead_code)] // Only `load_png` is used here.
#[path = "../../pushrod-sdl2/tests/support/mod.rs"]
mod support;

#[allow(dead_code)] // The scene's own tests are not part of this binary.
#[path = "../examples/gpu_cube/scene.rs"]
mod scene;

/// The window's size.
const WINDOW: Size = Size { w: 240, h: 180 };

/// The color the cube's render pass clears the canvas to.
const BACKGROUND: [u8; 3] = [230, 230, 230];

/// What the draw closure saw, for the checks.
#[derive(Debug, Default)]
struct Seen {
    /// How many times the closure ran.
    runs: Cell<u32>,
    /// The size of the textures it was last given, in physical pixels.
    pixels: Cell<(u32, u32)>,
    /// The logical size it was last given.
    size: Cell<Size>,
    /// The first error the cube reported.
    error: RefCell<Option<String>>,
}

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

/// Saves the window and reads the picture back.
///
/// # Arguments
///
/// * `backend` - The backend whose window is saved.
///
/// # Returns
///
/// The window's pixels.
fn screenshot(backend: &mut Sdl3Backend) -> Pixels {
    let path = std::env::temp_dir().join(format!("pushrod-gpu-canvas-{}.png", std::process::id()));

    backend.save_screenshot(path.to_str().unwrap()).unwrap();

    let shot = load_png(&path).unwrap();

    std::fs::remove_file(&path).unwrap();
    shot
}

#[test]
fn a_textured_cube_renders_inside_the_canvas_and_other_widgets_draw_over_it() {
    use_gpu_device(scene::shader_formats());

    let mut backend = match Sdl3Backend::new(&WindowSettings::new("gpu canvas", WINDOW)) {
        Ok(backend) => backend,
        Err(error) => {
            eprintln!("skipped: no window can be opened here ({error})");
            return;
        }
    };
    let scale = backend.scale_factor();
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(WINDOW)));

    let seen = Rc::new(Seen::default());
    let report = Rc::clone(&seen);
    let mut cube: Option<Cube> = None;
    let canvas = GpuCanvas::new(point(40, 30), size(120, 90), move |frame, _| {
        report.runs.set(report.runs.get() + 1);
        report.pixels.set(frame.pixel_size());
        report.size.set(frame.size());

        let drawn = (|| {
            if cube.is_none() {
                cube = Some(Cube::new(frame.device())?);
            }

            if let Some(cube) = &cube {
                cube.draw(frame, 0.1)?;
            }

            Ok::<(), Box<dyn std::error::Error>>(())
        })();

        if let Err(error) = &drawn {
            *report.error.borrow_mut() = Some(error.to_string());
        }

        drawn
    });
    let id = cache.add_child(0, Box::new(canvas));

    // A red square over the canvas's top left-hand corner, drawn with the same renderer.
    let over = SdlCanvas::new(point(30, 20), size(30, 30), |canvas, _, _, _| {
        canvas.set_draw_color(SdlColor::RGB(255, 0, 0));
        canvas.clear();
    });

    cache.add_child(0, Box::new(over));
    cache.draw_loop(&mut backend);

    if seen.runs.get() == 0 {
        eprintln!("skipped: SDL3 has no GPU device here, so the canvas shows its placeholder");
        return;
    }

    assert_eq!(
        seen.error.borrow_mut().take(),
        None,
        "the cube draws without an error"
    );
    assert_eq!(seen.size.get(), Size { w: 120, h: 90 });
    assert_eq!(
        seen.pixels.get(),
        (
            (120.0 * scale).round() as u32,
            (90.0 * scale).round() as u32
        ),
        "the textures have the canvas's size in physical pixels"
    );

    let shot = screenshot(&mut backend);
    // The screenshot is in physical pixels.
    let at = |x: u32, y: u32| ((x as f32 * scale) as u32, (y as f32 * scale) as u32);
    let color = |x: u32, y: u32| {
        let (x, y) = at(x, y);

        rgb(&shot, x, y)
    };

    // Inside the canvas, around the cube: the render pass's clear color.
    for (x, y) in [(70, 32), (158, 32), (42, 118), (158, 118)] {
        assert_eq!(color(x, y), BACKGROUND, "the canvas at {x}, {y}");
    }

    // The cube, in the middle, shows the black and the white squares of its texture.
    let cube_pixels: Vec<[u8; 3]> = (80..120)
        .flat_map(|x| (55..95).map(move |y| (x, y)))
        .map(|(x, y)| color(x, y))
        .collect();

    assert!(
        cube_pixels.contains(&[0, 0, 0]),
        "the cube shows its black squares"
    );
    assert!(
        cube_pixels.contains(&[255, 255, 255]),
        "the cube shows its white squares"
    );

    // Nothing the render pass drew left the canvas.
    for (x, y) in [(38, 60), (162, 60), (100, 28), (100, 122), (5, 5)] {
        assert_ne!(color(x, y), BACKGROUND, "outside the canvas at {x}, {y}");
        assert_ne!(color(x, y), [0, 0, 0], "outside the canvas at {x}, {y}");
    }

    // The other widget is drawn over the canvas where they overlap, and beside it.
    assert_eq!(color(45, 35), [255, 0, 0], "over the canvas's corner");
    assert_eq!(color(32, 22), [255, 0, 0], "beside the canvas");

    // On demand: a frame with nothing invalidated does not run the closure again.
    let runs = seen.runs.get();

    cache.draw_loop(&mut backend);
    assert_eq!(seen.runs.get(), runs, "the canvas's texture is reused");

    // Resized: the textures follow, and the picture fills the new size.
    if let Some(canvas) = cache.get_mut(id) {
        canvas.set_size(size(160, 120));
        canvas.set_invalidated(true);
    }

    cache.draw_loop(&mut backend);
    assert_eq!(seen.runs.get(), runs + 1);
    assert_eq!(seen.size.get(), Size { w: 160, h: 120 });
    assert_eq!(
        seen.pixels.get(),
        (
            (160.0 * scale).round() as u32,
            (120.0 * scale).round() as u32
        )
    );

    let shot = screenshot(&mut backend);
    let (x, y) = at(197, 147);

    assert_eq!(
        rgb(&shot, x, y),
        BACKGROUND,
        "the far corner of the resized canvas"
    );

    // Rendering the canvas to an image runs the same closure, at the scale asked for: twice
    // the pixels for a scale factor of two.
    let image = cache.render_to_image(id, 2.0, &mut backend).unwrap();

    assert_eq!((image.width(), image.height()), (320, 240));
    assert_eq!(seen.pixels.get(), (320, 240), "high-DPI textures");

    let pixels = Pixels {
        w: image.width(),
        h: image.height(),
        rgba: image.pixels().to_vec(),
    };

    assert_eq!(rgb(&pixels, 4, 4), BACKGROUND);
    assert_eq!(rgb(&pixels, 316, 236), BACKGROUND);
    assert_eq!(seen.error.borrow_mut().take(), None);
}
