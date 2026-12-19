//! The `ProgressBarPage` form: empty, part done, and busy progress bars.
//!
//! The form holds every bar.  A busy bar moves only while the engine animates it, which a form
//! file cannot ask for, so [`setup`] does.

use crate::app::AppState;
use crate::generated::ids::progress_bar_page as w;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;

/// Starts the busy bar's animation.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    if let Some(busy) = form.widget(w::BUSY) {
        engine.widgets().request_animation(busy);
    }
}
