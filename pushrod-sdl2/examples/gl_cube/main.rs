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

//! A spinning textured cube, rendered with OpenGL offscreen and copied into a Pushrod window on
//! `SDL2`.
//!
//! Run it with `cargo run -p pushrod-sdl2 --example gl_cube`.
//!
//! * The cube is drawn by a [`GlCanvas`] in continuous mode: its draw closure draws with OpenGL
//!   into the canvas's framebuffer, in a context of its own, and the canvas copies the picture
//!   into the window.
//! * The line under the canvas shows how long the last frame took: rendering, and the copy.
//! * **Spin** stops and starts the cube.  The check box is drawn over the canvas's corner, like
//!   any `Widget` over another.
//! * Resize the window: the canvas follows it, and the cube keeps its proportions.
//! * Press Tab to focus the canvas, then Left and Right turn the cube by hand.
//!
//! `cargo run --release -p pushrod-sdl2 --example gl_cube -- --measure` measures instead: it
//! renders 300 frames at 640 x 480 and at 1280 x 960 as fast as it can, and prints the frame
//! times.
//!
//! On a machine with no OpenGL 3.2, the canvas shows a placeholder instead.

mod scene;

use pushrod::backend::Backend;
use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::event::{Event, Propagation};
use pushrod::geometry::{Size, point, size};
use pushrod::input::Key;
use pushrod::layout::Anchors;
use pushrod::root_widget::RootWidget;
use pushrod::widget::Widget;
use pushrod_sdl2::gl_canvas::{FrameTime, GlCanvas};
use pushrod_sdl2::{Sdl2Backend, WindowSettings, run};
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::text::Text;
use scene::Cube;
use std::time::Duration;

/// The window's size when it opens.
const WINDOW: (u32, u32) = (480, 400);

/// The space between the window's edges and the canvas.
const MARGIN: u32 = 12;

/// The height of the lines of text above and below the canvas.
const CAPTION: u32 = 24;

/// How far the cube turns each second, in turns.
const TURNS_PER_SECOND: f32 = 0.25;

/// How far Left and Right turn the cube, in turns.
const KEY_STEP: f32 = 1.0 / 32.0;

/// How often the frame time under the canvas is brought up to date.
const SHOW_EVERY: Duration = Duration::from_millis(500);

/// The window sizes `--measure` renders at, in logical pixels.
const MEASURED: [(u32, u32); 2] = [(640, 480), (1280, 960)];

/// How many frames `--measure` times at each size.
const FRAMES: usize = 300;

/// How many frames `--measure` renders first, untimed, while the driver settles.
const WARM_UP: usize = 30;

/// What the canvas's closures share.
#[derive(Debug, Clone, Copy)]
struct Spin {
    /// How far the cube has turned, in turns.
    turn: f32,
    /// Whether the cube turns by itself.
    spinning: bool,
}

/// Creates the canvas that draws the cube.
///
/// # Arguments
///
/// * `x`, `y` - The canvas's upper left-hand corner.
/// * `canvas_size` - Its size in logical pixels.
///
/// # Returns
///
/// The canvas, spinning, but not yet in continuous mode.
fn cube_canvas(x: i32, y: i32, canvas_size: Size) -> GlCanvas<Spin> {
    // The cube is created by the first frame, when the canvas's context exists, and kept.
    let mut cube: Option<Cube> = None;

    GlCanvas::with_data(
        point(x, y),
        canvas_size,
        Spin {
            turn: 0.1,
            spinning: true,
        },
        move |frame, spin: &Spin| {
            if cube.is_none() {
                cube = Some(Cube::new(frame)?);
            }

            if let Some(cube) = &cube {
                cube.draw(frame, spin.turn);
            }

            Ok(())
        },
    )
}

/// Describes a frame time in a line of text.
///
/// # Arguments
///
/// * `time` - The canvas's last frame time, if it has rendered one.
///
/// # Returns
///
/// The line.
fn describe(time: Option<FrameTime>) -> String {
    let ms = |duration: Duration| duration.as_secs_f64() * 1000.0;

    match time {
        Some(time) => format!(
            "Last frame: {:.2} ms (render {:.2} ms, copy {:.2} ms)",
            ms(time.total()),
            ms(time.render),
            ms(time.copy)
        ),
        None => "No frame rendered: this machine has no OpenGL 3.2".to_string(),
    }
}

/// Returns the mean and the 95th percentile of some times, in milliseconds.
///
/// # Arguments
///
/// * `times` - The times; at least one.
///
/// # Returns
///
/// The mean and the 95th percentile.
fn statistics(times: &[Duration]) -> (f64, f64) {
    let mut ms: Vec<f64> = times.iter().map(|t| t.as_secs_f64() * 1000.0).collect();

    ms.sort_by(f64::total_cmp);

    let mean = ms.iter().sum::<f64>() / ms.len() as f64;
    let at = ((ms.len() as f64 * 0.95).ceil() as usize).clamp(1, ms.len()) - 1;

    (mean, ms[at])
}

/// Renders the cube [`FRAMES`] times at each of the [`MEASURED`] sizes, filling the window, and
/// prints the canvas's frame times.
///
/// # Errors
///
/// Returns the error if a window cannot be opened.
fn measure() -> Result<(), Box<dyn std::error::Error>> {
    println!("GL canvas frame times, {FRAMES} frames each (after {WARM_UP} untimed):");

    for (w, h) in MEASURED {
        let window = size(w, h);
        let mut backend = Sdl2Backend::new(&WindowSettings::new("GL cube: measuring", window))?;
        let mut cache = WidgetCache::new();

        cache.add(Box::new(RootWidget::new(window)));

        let id = cache.add_child(0, Box::new(cube_canvas(0, 0, window)));
        let mut times: Vec<FrameTime> = Vec::with_capacity(FRAMES);

        for frame in 0..WARM_UP + FRAMES {
            if let Some(canvas) = cache.get_as_mut::<GlCanvas<Spin>>(id) {
                canvas.data_mut().turn = frame as f32 / 120.0;
            }

            cache.draw_loop(&mut backend);

            let time = cache
                .get_as::<GlCanvas<Spin>>(id)
                .and_then(GlCanvas::frame_time);

            match time {
                Some(time) if frame >= WARM_UP => times.push(time),
                Some(_) => {}
                None => return Err("no frame was rendered: this machine has no OpenGL 3.2".into()),
            }
        }

        let part = |pick: fn(&FrameTime) -> Duration| {
            statistics(&times.iter().map(pick).collect::<Vec<_>>())
        };
        let (total, total_95) = part(FrameTime::total);
        let (render, _) = part(|time| time.render);
        let (copy, copy_95) = part(|time| time.copy);
        let scale = backend.scale_factor();

        println!(
            "  {w} x {h} ({:.0} x {:.0} pixels): {total:.2} ms on average (p95 {total_95:.2} ms); \
             render {render:.2} ms, copy {copy:.2} ms (p95 {copy_95:.2} ms)",
            w as f32 * scale,
            h as f32 * scale,
        );
    }

    Ok(())
}

pub fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().any(|arg| arg == "--measure") {
        return measure();
    }

    let mut engine: Engine<()> = Engine::new(size(WINDOW.0, WINDOW.1), 60);

    engine.add_widget(
        Text::new("A cube drawn with OpenGL, offscreen.  Tab, then Left and Right, turn it.")
            .at(MARGIN as i32, MARGIN as i32)
            .size(WINDOW.0 - MARGIN * 2, CAPTION),
    );

    let top = MARGIN + CAPTION;
    let canvas_size = size(WINDOW.0 - MARGIN * 2, WINDOW.1 - top - CAPTION - MARGIN);
    let mut canvas = cube_canvas(MARGIN as i32, top as i32, canvas_size)
        .on_event(|spin, event, _| match event {
            Event::Tick { elapsed } if spin.spinning => {
                spin.turn = (spin.turn + elapsed.as_secs_f32() * TURNS_PER_SECOND).fract();
                Propagation::Continue
            }
            Event::KeyPressed { key: Key::Left, .. } => {
                spin.turn = (spin.turn - KEY_STEP).rem_euclid(1.0);
                Propagation::Stop
            }
            Event::KeyPressed {
                key: Key::Right, ..
            } => {
                spin.turn = (spin.turn + KEY_STEP).rem_euclid(1.0);
                Propagation::Stop
            }
            _ => Propagation::Continue,
        })
        .continuous();

    canvas.set_name(Some("Cube"));
    // The canvas grows and shrinks with the window.
    canvas.set_anchors(Anchors::LEFT | Anchors::RIGHT | Anchors::TOP | Anchors::BOTTOM);

    let canvas = engine.add_widget(canvas);

    engine.widgets().request_animation(canvas);

    // Under the canvas: how long the last frame took.
    let mut timing = Text::new(describe(None))
        .at(MARGIN as i32, (WINDOW.1 - MARGIN - CAPTION) as i32)
        .size(WINDOW.0 - MARGIN * 2, CAPTION);

    timing.set_anchors(Anchors::LEFT | Anchors::RIGHT | Anchors::BOTTOM);

    let timing = engine.add_widget(timing);

    engine.on_timer(SHOW_EVERY, true, move |_, ui| {
        let time = ui
            .widgets()
            .get_as::<GlCanvas<Spin>>(canvas)
            .and_then(GlCanvas::frame_time);

        if let Some(text) = ui.widgets().get_as_mut::<Text>(timing) {
            text.set_text(describe(time));
        }
    });

    // Drawn over the canvas's top left-hand corner.
    let spin = engine.add_widget(
        CheckBox::new("Spin")
            .checked(true)
            .at(MARGIN as i32 + 8, top as i32 + 8)
            .size(64, 20),
    );

    engine.on_toggle(spin, move |_, ui, checked| {
        if let Some(cube) = ui.widgets().get_as_mut::<GlCanvas<Spin>>(canvas) {
            cube.data_mut().spinning = checked;
        }
    });

    let mut settings = WindowSettings::new("GL cube", size(WINDOW.0, WINDOW.1));

    settings.resizable = true;

    run(engine, settings, ())?;

    Ok(())
}
