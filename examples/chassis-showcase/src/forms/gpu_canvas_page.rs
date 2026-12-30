//! The `GpuCanvasPage` form: where a cube rendered with `SDL3`'s GPU API goes, under a check box.
//!
//! This application runs on `SDL2`, which has no GPU canvas, so [`setup`] puts the placeholder a
//! GPU canvas draws without a device in the host panel.  The hand-written Showcase draws the
//! cube when it is built for `SDL3`.

use crate::app::{AppState, put};
use crate::custom::CanvasPlaceholder;
use crate::generated::ids::gpu_canvas_page as w;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;

/// Puts the placeholder in the canvas's host panel.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    put(
        engine.widgets(),
        form,
        w::CANVAS_HOST,
        CanvasPlaceholder::new("GPU canvas"),
    );
}
