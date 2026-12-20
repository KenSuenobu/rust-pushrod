//! The handlers of the `MAIN` form.  Chassis adds a function here for each event you
//! handle, and never changes what you write inside one.
//!
//! The three handlers keep the Celsius field, the Fahrenheit field, and the slider in step.
//! Each one writes the *other two* widgets with `set_text` and `set_value`, which emit no
//! event, so the handlers never call each other and nothing loops.

use crate::AppState;
use crate::convert;
use crate::generated::ids::main as w;
use crate::generated::ids::strings;
use pushrod::engine::Ui;
use pushrod_widgets::slider::Slider;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// Reads the field that was typed in and shows its value in the other widgets.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The widgets.
/// * `typed` - The field the user typed in.
/// * `other` - The other field.
/// * `to_other` - Converts the typed field's unit to the other field's unit.
/// * `to_celsius` - Converts the typed field's unit to Celsius, for the slider.
fn field_changed(
    state: &AppState,
    ui: &mut Ui<AppState>,
    typed: pushrod::form::FormIndex,
    other: pushrod::form::FormIndex,
    to_other: fn(f64) -> f64,
    to_celsius: fn(f64) -> f64,
) {
    let (Some(typed), Some(other)) = (state.widget(typed), state.widget(other)) else {
        return;
    };
    let text = ui
        .get::<TextField>(typed)
        .map(TextField::text)
        .unwrap_or_default();

    // An empty field is not an error: the other widgets keep what they show.
    if text.trim().is_empty() {
        show_note(state, ui, None);
        return;
    }

    let Some(degrees) = convert::parse(&text) else {
        show_note(
            state,
            ui,
            ui.resources()
                .string(strings::INVALID_NUMBER)
                .map(str::to_string),
        );
        return;
    };

    show_note(state, ui, None);

    if let Some(field) = ui.get_mut::<TextField>(other) {
        field.set_text(&convert::format(to_other(degrees)));
    }

    set_slider(state, ui, to_celsius(degrees));
}

/// Moves the slider's knob.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The widgets.
/// * `celsius` - The temperature, in degrees Celsius; the slider keeps it within its range.
fn set_slider(state: &AppState, ui: &mut Ui<AppState>, celsius: f64) {
    if let Some(slider) = state
        .widget(w::SLIDER)
        .and_then(|id| ui.get_mut::<Slider>(id))
    {
        slider.set_value(celsius);
    }
}

/// Writes the note label.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The widgets.
/// * `message` - The text to show; `None` clears the note.
fn show_note(state: &AppState, ui: &mut Ui<AppState>, message: Option<String>) {
    if let Some(note) = state.widget(w::NOTE).and_then(|id| ui.get_mut::<Text>(id)) {
        note.set_text(message.unwrap_or_default());
    }
}

/// The Celsius field's text changed: shows Fahrenheit and moves the slider.
pub fn on_celsius_text_changed(state: &mut AppState, ui: &mut Ui<AppState>) {
    field_changed(
        state,
        ui,
        w::CELSIUS,
        w::FAHRENHEIT,
        convert::celsius_to_fahrenheit,
        |celsius| celsius,
    );
}

/// The Fahrenheit field's text changed: shows Celsius and moves the slider.
pub fn on_fahrenheit_text_changed(state: &mut AppState, ui: &mut Ui<AppState>) {
    field_changed(
        state,
        ui,
        w::FAHRENHEIT,
        w::CELSIUS,
        convert::fahrenheit_to_celsius,
        convert::fahrenheit_to_celsius,
    );
}

/// The slider moved: shows its degrees in both fields.
pub fn on_slider_value_changed(state: &mut AppState, ui: &mut Ui<AppState>) {
    let Some(celsius) = state
        .widget(w::SLIDER)
        .and_then(|id| ui.get::<Slider>(id))
        .map(Slider::get_value)
    else {
        return;
    };

    show_note(state, ui, None);

    for (field, degrees) in [
        (w::CELSIUS, celsius),
        (w::FAHRENHEIT, convert::celsius_to_fahrenheit(celsius)),
    ] {
        if let Some(field) = state
            .widget(field)
            .and_then(|id| ui.get_mut::<TextField>(id))
        {
            field.set_text(&convert::format(degrees));
        }
    }
}
