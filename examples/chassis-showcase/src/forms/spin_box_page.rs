//! The `SpinBoxPage` form: whole numbers, decimals, a disabled spin box, and two fields that take
//! a calculation.
//!
//! The form holds every field with its range and value.  Taking a calculation is not a property,
//! so [`setup`] turns it on.

use crate::app::{AppState, rebuild};
use crate::generated::ids::spin_box_page as w;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod_widgets::spin_box::SpinBox;
use pushrod_widgets::text_field::TextField;
use pushrod_widgets::text_field::validate::IntegerValidator;

/// Lets the last two fields work out a typed calculation, such as `730/2`.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();

    if let Some(id) = form.widget(w::EXPRESSION) {
        rebuild(cache, id, SpinBox::new(0.0, 1.0), |spin| {
            spin.accepts_expressions(true)
        });
    }

    if let Some(id) = form.widget(w::WHOLE_NUMBER) {
        rebuild(cache, id, TextField::new(), |field| {
            field
                .with_validator(IntegerValidator::new(0, 1000))
                .accepts_expressions(true)
        });
    }
}
