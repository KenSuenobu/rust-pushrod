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

//! GL canvas (issue #793): the textured cube of the `gl_cube` example renders with OpenGL
//! offscreen and is copied into the widget, the right way up, stays inside it, follows its size
//! and the scale factor, lets another widget draw over it, and reports its frame time.
//!
//! The test needs OpenGL 3.2 and a display.  Where `SDL2` cannot open a window or an OpenGL
//! context (a machine with no display, or the `dummy` video driver), it says so and passes
//! without drawing: the placeholder shown there is covered by the unit tests in
//! `pushrod-sdl2/src/gl_canvas.rs`.  CI runs it under Xvfb, with Mesa's software OpenGL.
//!
//! The checks share one test function because SDL's video subsystem is initialized once.

use glow::HasContext;
use pushrod::backend::Backend;
use pushrod::cache::WidgetCache;
use pushrod::geometry::{Size, point, size};
use pushrod::root_widget::RootWidget;
use pushrod_sdl2::gl_canvas::{GlCanvas, GlFrame};
use pushrod_sdl2::sdl_canvas::SdlCanvas;
use pushrod_sdl2::sdl2::pixels::Color as SdlColor;
use pushrod_sdl2::{Sdl2Backend, WindowSettings};
use scene::Cube;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use support::golden::{Pixels, load_png};

#[allow(dead_code)] // Only `load_png` is used here.
mod support;

#[allow(dead_code)] // The scene's own tests are not part of this binary.
#[path = "../examples/gl_cube/scene.rs"]
mod scene;

/// The window's size.
const WINDOW: Size = Size { w: 240, h: 180 };

/// The color the cube's draw call clears the canvas to.
const BACKGROUND: [u8; 3] = [230, 230, 230];

/// What the draw closure saw, for the checks.
#[derive(Debug, Default)]
struct Seen {
    /// How many times the closure ran.
    runs: Cell<u32>,
    /// The size of the framebuffer it was last given, in physical pixels.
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
fn screenshot(backend: &mut Sdl2Backend) -> Pixels {
    let path = std::env::temp_dir().join(format!("pushrod-gl-canvas-{}.png", std::process::id()));

    backend.save_screenshot(path.to_str().unwrap()).unwrap();

    let shot = load_png(&path).unwrap();

    std::fs::remove_file(&path).unwrap();
    shot
}

/// Clears the framebuffer to blue, and a ten-pixel square at its top left-hand corner to red,
/// in OpenGL's own coordinates, where the first row is the bottom one.
///
/// # Arguments
///
/// * `gl` - The OpenGL functions of the canvas's context.
/// * `frame` - What the draw closure received.
fn mark_the_top_left(gl: &glow::Context, frame: &GlFrame<'_>) {
    let (_, height) = frame.pixel_size();

    // SAFETY: the canvas's context is current while its draw closure runs.
    unsafe {
        gl.disable(glow::SCISSOR_TEST);
        gl.clear_color(0.0, 0.0, 1.0, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT);
        gl.enable(glow::SCISSOR_TEST);
        gl.scissor(0, height as i32 - 10, 10, 10);
        gl.clear_color(1.0, 0.0, 0.0, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT);
        gl.disable(glow::SCISSOR_TEST);
    }
}

#[test]
fn a_textured_cube_renders_inside_the_canvas_and_other_widgets_draw_over_it() {
    let mut backend = match Sdl2Backend::new(&WindowSettings::new("gl canvas", WINDOW)) {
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
    let canvas = GlCanvas::new(point(40, 30), size(120, 90), move |frame, _| {
        report.runs.set(report.runs.get() + 1);
        report.pixels.set(frame.pixel_size());
        report.size.set(frame.size());

        if cube.is_none() {
            match Cube::new(frame) {
                Ok(created) => cube = Some(created),
                Err(error) => {
                    *report.error.borrow_mut() = Some(error.clone());
                    return Err(error.into());
                }
            }
        }

        if let Some(cube) = &cube {
            cube.draw(frame, 0.1);
        }

        Ok(())
    });
    let id = cache.add_child(0, Box::new(canvas));

    // A red square over the canvas's top left-hand corner, drawn with the window's renderer.
    let over = SdlCanvas::new(point(30, 20), size(30, 30), |canvas, _, _, _| {
        canvas.set_draw_color(SdlColor::RGB(255, 0, 0));
        canvas.clear();
    });

    cache.add_child(0, Box::new(over));

    // A second canvas, in its own context, marks its top left-hand corner the OpenGL way.
    let mut gl: Option<glow::Context> = None;
    let marked = GlCanvas::new(point(180, 120), size(40, 40), move |frame, _| {
        // SAFETY: the canvas's context is current while its draw closure runs.
        let gl = gl.get_or_insert_with(|| unsafe {
            glow::Context::from_loader_function(|name| frame.get_proc_address(name))
        });

        mark_the_top_left(gl, frame);
        Ok(())
    });
    let marked = cache.add_child(0, Box::new(marked));

    cache.draw_loop(&mut backend);

    if seen.runs.get() == 0 {
        eprintln!("skipped: SDL2 has no OpenGL 3.2 here, so the canvas shows its placeholder");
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
        ((120.0 * scale).ceil() as u32, (90.0 * scale).ceil() as u32),
        "the framebuffer has the canvas's size in physical pixels"
    );

    let time = cache
        .get_as::<GlCanvas>(id)
        .and_then(GlCanvas::frame_time)
        .expect("a rendered frame has a frame time");

    assert_eq!(time.total(), time.render + time.copy);
    assert!(time.copy > std::time::Duration::ZERO, "the copy is timed");

    let shot = screenshot(&mut backend);
    // The screenshot is in physical pixels.
    let at = |x: u32, y: u32| ((x as f32 * scale) as u32, (y as f32 * scale) as u32);
    let color = |x: u32, y: u32| {
        let (x, y) = at(x, y);

        rgb(&shot, x, y)
    };

    // Inside the canvas, around the cube: the color it was cleared to.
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

    // Nothing the closure drew left the canvas.
    for (x, y) in [(38, 60), (162, 60), (100, 28), (100, 122), (5, 5)] {
        assert_ne!(color(x, y), BACKGROUND, "outside the canvas at {x}, {y}");
        assert_ne!(color(x, y), [0, 0, 0], "outside the canvas at {x}, {y}");
    }

    // The other widget is drawn over the canvas where they overlap, and beside it.
    assert_eq!(color(45, 35), [255, 0, 0], "over the canvas's corner");
    assert_eq!(color(32, 22), [255, 0, 0], "beside the canvas");

    // The picture is the right way up: OpenGL's top rows are the canvas's top rows.
    assert_eq!(
        color(182, 122),
        [255, 0, 0],
        "the marked top left-hand corner"
    );
    assert_eq!(color(182, 158), [0, 0, 255], "the bottom left-hand corner");
    assert_eq!(color(218, 122), [0, 0, 255], "the top right-hand corner");
    assert!(
        cache
            .get_as::<GlCanvas>(marked)
            .is_some_and(|canvas| canvas.frame_time().is_some())
    );

    // On demand: a frame with nothing invalidated does not run the closure again.
    let runs = seen.runs.get();

    cache.draw_loop(&mut backend);
    assert_eq!(seen.runs.get(), runs, "the canvas's texture is reused");

    // Resized: the framebuffer follows, and the picture fills the new size.
    if let Some(canvas) = cache.get_mut(id) {
        canvas.set_size(size(160, 120));
        canvas.set_invalidated(true);
    }

    cache.draw_loop(&mut backend);
    assert_eq!(seen.runs.get(), runs + 1);
    assert_eq!(seen.size.get(), Size { w: 160, h: 120 });
    assert_eq!(
        seen.pixels.get(),
        ((160.0 * scale).ceil() as u32, (120.0 * scale).ceil() as u32)
    );

    let shot = screenshot(&mut backend);
    let (x, y) = at(178, 147);

    assert_eq!(
        rgb(&shot, x, y),
        BACKGROUND,
        "the far corner of the resized canvas"
    );

    // Rendering the canvas to an image runs the same closure, at the scale asked for: twice
    // the pixels for a scale factor of two.
    let image = cache.render_to_image(id, 2.0, &mut backend).unwrap();

    assert_eq!((image.width(), image.height()), (320, 240));
    assert_eq!(seen.pixels.get(), (320, 240), "a high-DPI framebuffer");

    let pixels = Pixels {
        w: image.width(),
        h: image.height(),
        rgba: image.pixels().to_vec(),
    };

    assert_eq!(rgb(&pixels, 4, 4), BACKGROUND);
    assert_eq!(rgb(&pixels, 316, 236), BACKGROUND);
    assert_eq!(seen.error.borrow_mut().take(), None);

    // Dropping the canvases frees their contexts, and the window still draws.
    cache.remove(id).unwrap();
    cache.remove(marked).unwrap();
    cache.draw_loop(&mut backend);
}
