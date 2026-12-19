//! The handlers of the `Main` form.  Chassis adds a function here for each event you
//! handle, and never changes what you write inside one.

use crate::AppState;
use crate::app;
use pushrod::engine::Ui;
use pushrod_widgets::slider::Slider;
use pushrod_widgets::text_field::TextField;

/// Recalculates when the bill is edited.
pub fn on_bill_field_text_changed(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    if let Some(field) = ui.widgets().get_as::<TextField>(state.bill_field) {
        state.bill = crate::parse_bill(&field.text());
    }

    app::refresh(state, ui.widgets());
}

/// Picks 10% when its radio button is checked.
pub fn on_tip_10_toggled(state: &mut AppState, ui: &mut Ui<'_, AppState>, checked: bool) {
    app::choose_preset(state, ui.widgets(), checked, 10.0);
}

/// Picks 15% when its radio button is checked.
pub fn on_tip_15_toggled(state: &mut AppState, ui: &mut Ui<'_, AppState>, checked: bool) {
    app::choose_preset(state, ui.widgets(), checked, 15.0);
}

/// Picks 20% when its radio button is checked.
pub fn on_tip_20_toggled(state: &mut AppState, ui: &mut Ui<'_, AppState>, checked: bool) {
    app::choose_preset(state, ui.widgets(), checked, 20.0);
}

/// Switches to the custom percentage, and shows its slider, when Custom is checked.
pub fn on_tip_custom_toggled(state: &mut AppState, ui: &mut Ui<'_, AppState>, checked: bool) {
    state.custom = checked;
    app::refresh(state, ui.widgets());
}

/// Splits the total between the number of people the slider shows.
pub fn on_people_slider_value_changed(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    if let Some(slider) = ui.widgets().get_as::<Slider>(state.people_slider) {
        state.people = slider.get_value().round() as u32;
    }

    app::refresh(state, ui.widgets());
}

/// Sets the custom tip percentage from its slider.
pub fn on_custom_slider_value_changed(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    if let Some(slider) = ui.widgets().get_as::<Slider>(state.custom_slider) {
        state.custom_percent = slider.get_value().round() as u32;
    }

    app::refresh(state, ui.widgets());
}
