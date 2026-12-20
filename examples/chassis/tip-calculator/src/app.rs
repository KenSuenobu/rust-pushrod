//! Loads the `Main` form, holds the application's state, and shows the results.

use crate::generated::{self, ids};
use crate::{calculate, format_amount, format_count};
use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::error::{Error, Result};
use pushrod::form::FormFile;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The resource file, built into the program.
pub const RESOURCES: &[u8] = include_bytes!("../tip-calculator.prsc");

/// The window's width, the form's width.
pub const WINDOW_W: u32 = 400;
/// The window's height, the form's height.
pub const WINDOW_H: u32 = 270;

/// The format strings the results are shown with, from the resource file.
#[derive(Debug, Default, Clone)]
pub struct Formats {
    /// The format of an amount: `{}` is the number with two decimals.
    pub currency: String,
    /// The format of the People label.
    pub people: String,
    /// The format of the Custom label.
    pub custom: String,
}

/// The application's state, passed to every handler.
#[derive(Debug, Default)]
pub struct AppState {
    /// The bill, or `None` while the field does not hold a valid amount.
    pub bill: Option<f64>,
    /// The tip percentage of the 10%, 15% and 20% radio buttons.
    pub preset: f64,
    /// Whether Custom is checked, so the custom slider sets the tip.
    pub custom: bool,
    /// The custom tip percentage.
    pub custom_percent: u32,
    /// How many people split the total.
    pub people: u32,
    /// The formats from the resource file.
    pub formats: Formats,
    /// The bill field.
    pub bill_field: WidgetId,
    /// The people slider.
    pub people_slider: WidgetId,
    /// The custom percentage slider.
    pub custom_slider: WidgetId,
    /// The `People: n` label.
    pub people_label: WidgetId,
    /// The `Custom: n%` label.
    pub custom_label: WidgetId,
    /// The tip amount.
    pub tip_value: WidgetId,
    /// The total amount.
    pub total_value: WidgetId,
    /// The amount for each person.
    pub each_value: WidgetId,
}

impl AppState {
    /// Returns the tip percentage in effect.
    ///
    /// # Returns
    ///
    /// The custom percentage while Custom is checked, otherwise the checked preset.
    pub fn percent(&self) -> f64 {
        if self.custom {
            f64::from(self.custom_percent)
        } else {
            self.preset
        }
    }
}

/// Creates the engine, loads the `Main` form, and wires its handlers.
///
/// # Returns
///
/// The engine and the state, ready to run or to drive with `Engine::dispatch`.
///
/// # Errors
///
/// Returns the error of loading the resource file or the form.
pub fn build() -> Result<(Engine<AppState>, AppState)> {
    let file = FormFile::from_bytes(RESOURCES)
        .map_err(|e| Error::form_file("tip-calculator.prsc", e.to_string()))?;
    let mut engine: Engine<AppState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);

    pushrod_widgets::register(engine.widget_registry());

    let form = engine.load_form(&file, "Main")?;
    let widget = |index| form.widget(index).unwrap_or_default();
    let text = |id: pushrod::resource::StringId| {
        file.resources
            .strings
            .get(id.0)
            .map(|entry| entry.value.clone())
            .unwrap_or_default()
    };
    let mut state = AppState {
        bill: None,
        preset: 20.0,
        custom: false,
        custom_percent: 25,
        people: 3,
        formats: Formats {
            currency: text(ids::strings::CURRENCY_FORMAT),
            people: text(ids::strings::PEOPLE_FORMAT),
            custom: text(ids::strings::CUSTOM_FORMAT),
        },
        bill_field: widget(ids::main::BILL_FIELD),
        people_slider: widget(ids::main::PEOPLE_SLIDER),
        custom_slider: widget(ids::main::CUSTOM_SLIDER),
        people_label: widget(ids::main::PEOPLE_LABEL),
        custom_label: widget(ids::main::CUSTOM_LABEL),
        tip_value: widget(ids::main::TIP_VALUE),
        total_value: widget(ids::main::TOTAL_VALUE),
        each_value: widget(ids::main::EACH_VALUE),
    };

    // A form with no color of its own gets the light gray it is designed on in Chassis.
    if let Some(root) = engine.widgets().get_mut(form.root())
        && root.get_color().a == 0
    {
        root.set_color(pushrod::color::Color::RGB(235, 235, 235));
    }

    generated::main_wiring::wire(&mut engine, &form);

    let cache = engine.widgets();

    state.bill = cache
        .get_as::<TextField>(state.bill_field)
        .and_then(|field| crate::parse_bill(&field.text()));
    refresh(&state, cache);
    Ok((engine, state))
}

/// Checks a preset percentage, as the handler of one of the 10%, 15% and 20% buttons does.
///
/// # Arguments
///
/// * `state` - The application's state.
/// * `cache` - The widgets.
/// * `checked` - Whether the radio button became checked; an unchecked one changes nothing.
/// * `percent` - The percentage of the radio button.
pub fn choose_preset(state: &mut AppState, cache: &mut WidgetCache, checked: bool, percent: f64) {
    if checked {
        state.preset = percent;
        state.custom = false;
        refresh(state, cache);
    }
}

/// Sets the text of a label, if it exists.
///
/// # Arguments
///
/// * `cache` - The widgets.
/// * `id` - The label.
/// * `text` - What it shows.
fn set_label(cache: &mut WidgetCache, id: WidgetId, text: String) {
    if let Some(label) = cache.get_as_mut::<Text>(id) {
        label.set_text(text);
    }
}

/// Shows the state: the labels next to the sliders, whether the custom slider is visible, and
/// the tip, total, and each person's share.  The results read `--` while the bill is not a
/// valid amount.
///
/// # Arguments
///
/// * `state` - The application's state.
/// * `cache` - The widgets.
pub fn refresh(state: &AppState, cache: &mut WidgetCache) {
    let formats = &state.formats;
    let (tip, total, each) = match state.bill {
        Some(bill) => {
            let amounts = calculate(bill, state.percent(), state.people);

            (
                format_amount(&formats.currency, amounts.tip),
                format_amount(&formats.currency, amounts.total),
                format_amount(&formats.currency, amounts.each),
            )
        }
        None => ("--".to_string(), "--".to_string(), "--".to_string()),
    };

    set_label(
        cache,
        state.people_label,
        format_count(&formats.people, state.people),
    );
    set_label(
        cache,
        state.custom_label,
        format_count(&formats.custom, state.custom_percent),
    );
    set_label(cache, state.tip_value, tip);
    set_label(cache, state.total_value, total);
    set_label(cache, state.each_value, each);

    // The custom slider and its label only show while Custom is checked.
    for id in [state.custom_label, state.custom_slider] {
        if let Some(widget) = cache.get_mut(id) {
            widget.set_hidden(!state.custom);
        }
    }
}
