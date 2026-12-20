//! The handlers of the `Main` form.  Chassis adds a function here for each event you
//! handle, and never changes what you write inside one.

use crate::AppState;
use pushrod::engine::Ui;
use pushrod_widgets::slider::Slider;

/// Rolls the dice in play, then shows their faces and the total.
pub fn on_roll_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    state.dice.roll();
    state.show(ui);
}

/// Shows or hides dice to match the slider, and updates the labels.
pub fn on_dice_value_changed(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    let Some(value) = ui
        .widgets()
        .get_as::<Slider>(state.slider)
        .map(Slider::get_value)
    else {
        return;
    };

    state.dice.set_count(value.round() as usize);
    state.show(ui);
}
