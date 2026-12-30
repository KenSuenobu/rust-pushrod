//! The `SdlCanvasPage` form: a wave drawn with plain SDL renderer calls, redrawn on every frame
//! while "Continuous" is checked, and a canvas that takes the focus and answers keys.
//!
//! A canvas needs a drawing function, which is code, so [`setup`] puts both in their host panels.

use crate::app::{AppState, put};
use crate::generated::ids::sdl_canvas_page as w;
use pushrod::engine::{Engine, Ui};
use pushrod::event::{Event, Propagation};
use pushrod::form::FormHandle;
use pushrod::geometry::{Size, point, size};
use pushrod::input::Key;
use pushrod_sdl2::sdl_canvas::SdlCanvas;
use pushrod_sdl2::sdl2::pixels::Color;
use pushrod_sdl2::sdl2::rect::Point;
use pushrod_sdl2::sdl2::render::Canvas;
use pushrod_sdl2::sdl2::video::Window;
use std::f32::consts::TAU;

/// The name the animated canvas is recorded under in [`AppState::built`].
const WAVE: &str = "sdl_canvas.wave";

/// How far the wave moves each second, in turns.
const TURNS_PER_SECOND: f32 = 0.5;

/// The wave the canvases draw.
#[derive(Debug, Clone, Copy)]
struct Wave {
    /// How many whole waves fit across the canvas.
    cycles: u32,
    /// Where the wave starts, in turns.
    phase: f32,
}

/// Puts the two canvases in their host panels, and starts the first one's animation.
pub fn setup(engine: &mut Engine<AppState>, state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();
    let canvas = |cycles| {
        SdlCanvas::with_data(
            point(0, 0),
            size(320, 110),
            Wave { cycles, phase: 0.0 },
            draw_wave,
        )
    };

    let moving = canvas(2)
        .on_event(|wave, event, _| {
            if let Event::Tick { elapsed } = event {
                wave.phase = (wave.phase + elapsed.as_secs_f32() * TURNS_PER_SECOND).fract();
            }

            Propagation::Continue
        })
        .continuous();

    if let Some(moving) = put(cache, form, w::WAVE_HOST, moving) {
        cache.request_animation(moving);
        state.built.insert(WAVE, moving);
    }

    let keyed = canvas(3).on_event(|wave, event, _| match event {
        Event::KeyPressed { key: Key::Up, .. } => {
            wave.cycles = (wave.cycles + 1).min(8);
            Propagation::Stop
        }
        Event::KeyPressed { key: Key::Down, .. } => {
            wave.cycles = wave.cycles.saturating_sub(1).max(1);
            Propagation::Stop
        }
        _ => Propagation::Continue,
    });

    put(cache, form, w::KEYED_HOST, keyed);
}

/// Continuous was checked or cleared: the wave moves, or stops.
pub fn on_continuous_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    let Some(wave) = state.built(WAVE) else {
        return;
    };

    if let Some(canvas) = ui.get_mut::<SdlCanvas<Wave>>(wave) {
        canvas.set_continuous(checked);
    }

    if checked {
        ui.widgets().request_animation(wave);
    }
}

/// Draws a wave across the canvas over a gray axis, inside a black border, in physical pixels.
///
/// # Arguments
///
/// * `canvas` - The SDL renderer, targeting the widget's texture.
/// * `size` - The widget's size in logical pixels.
/// * `scale` - Physical pixels per logical pixel.
/// * `wave` - The wave to draw.
fn draw_wave(canvas: &mut Canvas<Window>, size: Size, scale: f32, wave: &Wave) {
    let (w, h) = (size.w as f32 * scale, size.h as f32 * scale);
    let middle = h / 2.0;
    let height = middle - 8.0 * scale;
    let points: Vec<Point> = (0..=w as u32)
        .map(|x| {
            let turn = x as f32 / w * wave.cycles as f32 + wave.phase;

            Point::new(x as i32, (middle - (turn * TAU).sin() * height) as i32)
        })
        .collect();
    let (right, bottom) = (w as i32 - 1, h as i32 - 1);
    let border = [
        Point::new(0, 0),
        Point::new(right, 0),
        Point::new(right, bottom),
        Point::new(0, bottom),
        Point::new(0, 0),
    ];

    canvas.set_draw_color(Color::RGB(150, 150, 150));
    let _ = canvas.draw_line(
        Point::new(0, middle as i32),
        Point::new(w as i32, middle as i32),
    );
    canvas.set_draw_color(Color::RGB(0, 0, 0));
    let _ = canvas.draw_lines(&points[..]);
    let _ = canvas.draw_lines(&border[..]);
}
