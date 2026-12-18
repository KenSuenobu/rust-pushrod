//! The `SliderPage` form: plain, stepped, disabled, and vertical sliders.
//!
//! The form holds every slider with its range, step, and value.  Tick marks and the value shown
//! beside the knob are not properties yet, so [`setup`] sets them on the stepped slider.

use crate::app::{AppState, rebuild};
use crate::generated::ids::slider_page as w;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod_widgets::slider::Slider;

/// Gives the stepped slider its tick marks and its value readout.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    if let Some(id) = form.widget(w::STEPPED) {
        rebuild(engine.widgets(), id, Slider::new(0.0, 1.0), |slider| {
            slider.ticks(1.0).show_value(true)
        });
    }
}
