//! The `GlCanvasPage` form: a spinning textured cube rendered with OpenGL offscreen and copied
//! into a widget each frame, with a check box drawn over it.
//!
//! [`setup`] puts the canvas in its host panel when `PUSHROD_SHOWCASE_GPU` is `1`, as in the
//! hand-written Showcase.  Otherwise, and in the tour, the page shows the placeholder a GL canvas
//! draws without OpenGL.

use crate::app::{AppState, put};
use crate::custom::{CanvasPlaceholder, gpu_asked};
use crate::generated::ids::gl_canvas_page as w;
use pushrod::engine::{Engine, Ui};
use pushrod::event::{Event, Propagation};
use pushrod::form::FormHandle;
use pushrod::geometry::{point, size};
use pushrod_sdl2::gl_canvas::GlCanvas;

/// The cube of `pushrod-sdl2`'s `gl_cube` example: its shaders, mesh, texture, and draw call.
#[allow(dead_code)] // The scene's own tests are not part of this crate.
#[path = "../../../../pushrod-sdl2/examples/gl_cube/scene.rs"]
mod scene;

/// The name the canvas is recorded under in [`AppState::built`].
const CANVAS: &str = "gl_canvas.canvas";

/// How far the cube turns each second, in turns.
const TURNS_PER_SECOND: f32 = 0.25;

/// What the canvas's closures share.
#[derive(Debug, Clone, Copy)]
struct Spin {
    /// How far the cube has turned, in turns.
    turn: f32,
    /// Whether the cube turns by itself.
    spinning: bool,
}

/// Puts the canvas, or its placeholder, in the host panel.
pub fn setup(engine: &mut Engine<AppState>, state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();

    if !gpu_asked() {
        put(
            cache,
            form,
            w::CANVAS_HOST,
            CanvasPlaceholder::new("GL canvas"),
        );
        return;
    }

    // The cube is made in the canvas's OpenGL context the first time the canvas is drawn.
    let mut cube: Option<scene::Cube> = None;
    let canvas = GlCanvas::with_data(
        point(0, 0),
        size(320, 200),
        Spin {
            turn: 0.1,
            spinning: true,
        },
        move |frame, spin: &Spin| {
            if cube.is_none() {
                cube = Some(scene::Cube::new(frame)?);
            }

            if let Some(cube) = &cube {
                cube.draw(frame, spin.turn);
            }

            Ok(())
        },
    )
    .on_event(|spin, event, _| {
        if let Event::Tick { elapsed } = event
            && spin.spinning
        {
            spin.turn = (spin.turn + elapsed.as_secs_f32() * TURNS_PER_SECOND).fract();
        }

        Propagation::Continue
    })
    .continuous();

    if let Some(canvas) = put(cache, form, w::CANVAS_HOST, canvas) {
        cache.request_animation(canvas);
        state.built.insert(CANVAS, canvas);
    }
}

/// Spin was checked or cleared: the cube turns, or stops.
pub fn on_spin_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    if let Some(canvas) = state
        .built(CANVAS)
        .and_then(|id| ui.get_mut::<GlCanvas<Spin>>(id))
    {
        canvas.data_mut().spinning = checked;
    }
}
