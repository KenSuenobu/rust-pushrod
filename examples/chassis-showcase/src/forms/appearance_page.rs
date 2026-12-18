//! The `AppearancePage` form: how widgets look when normal, checked, and disabled.
//!
//! The form holds every widget and its state.  A text field's label is not a property yet, so
//! [`setup`] sets the two labels.

use crate::app::{AppState, rebuild};
use crate::generated::ids::appearance_page as w;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod_widgets::text_field::TextField;

/// Labels the two fields.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();

    for (index, label) in [(w::NAME, "Name"), (w::LOCKED, "Locked")] {
        if let Some(id) = form.widget(index) {
            rebuild(cache, id, TextField::new(), |field| field.with_label(label));
        }
    }
}
