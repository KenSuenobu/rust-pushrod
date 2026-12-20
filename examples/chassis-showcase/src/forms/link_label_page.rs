//! The `LinkLabelPage` form: underlined text that activates on a click, Return, or Space.
//!
//! The form holds every link with its text, target, and visited state.  Keeping a link from
//! turning visited is not a property yet, so [`setup`] sets it.

use crate::app::{AppState, rebuild};
use crate::generated::ids::link_label_page as w;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod_widgets::link_label::LinkLabel;

/// Keeps the "Not tracked" link from marking itself visited.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    if let Some(id) = form.widget(w::NOT_TRACKED) {
        rebuild(engine.widgets(), id, LinkLabel::new(""), |link| {
            link.track_visited(false)
        });
    }
}
