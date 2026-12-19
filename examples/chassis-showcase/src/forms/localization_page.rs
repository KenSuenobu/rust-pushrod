//! The `LocalizationPage` form: numbers, dates, the first day of the week, and Pushrod's own
//! text in three locales, and a line that follows the application's locale.
//!
//! The form holds the three panels as each locale writes them, the summary, and the buttons.
//! [`setup`] adds what a form file cannot hold yet: each panel's number check and the number
//! field.  A click on a panel's button switches the application to that panel's locale.

use crate::app::{AppState, float, put, rebuild};
use crate::generated::ids::localization_page as w;
use pushrod::engine::{Engine, Ui};
use pushrod::event::{EngineEvent, Event};
use pushrod::form::{FormHandle, FormIndex};
use pushrod::locale::Locale;
use pushrod_widgets::alert::{AlertExt, AlertKind};
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::validate::{Validator, Validity};
use pushrod_widgets::text_field::{NumberField, TextField};

/// The amount every panel shows.
const AMOUNT: f64 = 1234.56;

/// The date every panel shows: year, month, day.
const DUE: (i32, u8, u8) = (2026, 11, 24);

/// How many digits follow the decimal separator.
const DECIMALS: usize = 2;

/// Each panel's locale, its amount field, and the note under it.
const PANELS: [(&str, FormIndex, FormIndex); 3] = [
    ("en-US", w::EN_AMOUNT, w::EN_NOTE),
    ("de-DE", w::DE_AMOUNT, w::DE_NOTE),
    ("fr-FR", w::FR_AMOUNT, w::FR_NOTE),
];

/// Accepts a number written the way one locale writes it, whatever the application's locale.
#[derive(Debug)]
struct PanelNumber {
    /// The panel's locale.
    locale: Locale,
}

impl Validator for PanelNumber {
    /// Judges the text as a number of the panel's locale with at most [`DECIMALS`] decimals.
    ///
    /// # Arguments
    ///
    /// * `text` - What the field holds.
    ///
    /// # Returns
    ///
    /// Whether the text is a number, could become one, or cannot.
    fn validate(&self, text: &str) -> Validity {
        match self.locale.normalize_number(text) {
            None => Validity::Invalid,
            Some(plain) if plain.split('.').nth(1).is_some_and(|f| f.len() > DECIMALS) => {
                Validity::Invalid
            }
            Some(_) if self.locale.parse_number(text).is_some() => Validity::Valid,
            Some(_) => Validity::Intermediate,
        }
    }
}

/// Describes a locale on the summary line.
///
/// # Arguments
///
/// * `locale` - The application's locale.
///
/// # Returns
///
/// The line, such as `en-US: due 11/24/2026, weeks start on Sunday`.
pub fn live_summary(locale: &Locale) -> String {
    let (year, month, day) = DUE;

    format!(
        "{}: due {}, weeks start on {}",
        locale.tag(),
        locale.format_date(year, month, day),
        locale.weekday_name(locale.first_weekday())
    )
}

/// Gives each panel's amount field its number check, and adds the number field.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let current = engine.locale();
    let cache = engine.widgets();

    for (tag, amount, note) in PANELS {
        let locale = Locale::new(tag).unwrap_or_default();

        if let Some(id) = form.widget(amount) {
            rebuild(cache, id, TextField::new(), |field| {
                field.with_validator(PanelNumber { locale })
            });
        }

        if let Some(note) = form.widget(note).and_then(|id| cache.get_mut(id)) {
            note.set_hidden(tag != current.tag());
        }
    }

    // A number field is a text field made by `NumberField::range`, which a form file cannot
    // ask for.
    let mut amount = NumberField::range(0.0, 1_000_000.0, DECIMALS).with_label("Amount:");

    amount.set_number(AMOUNT);
    put(cache, form, w::AMOUNT_HOST, amount);

    if let Some(text) = form
        .widget(w::SUMMARY)
        .and_then(|id| cache.get_as_mut::<Text>(id))
    {
        text.set_text(live_summary(&current));
    }
}

/// Switches the application to a locale.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `tag` - The locale's tag, such as `de-DE`.
fn switch(ui: &mut Ui<AppState>, tag: &str) {
    if let Err(error) = ui.set_locale(tag) {
        log::warn!("[localization_page::switch] Cannot switch the locale: {error}");
    }
}

/// The English panel's Open button was clicked.
pub fn on_en_open_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    switch(ui, "en-US");
}

/// The English panel's Cancel button was clicked.
pub fn on_en_cancel_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    switch(ui, "en-US");
}

/// The German panel's Open button was clicked.
pub fn on_de_open_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    switch(ui, "de-DE");
}

/// The German panel's Cancel button was clicked.
pub fn on_de_cancel_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    switch(ui, "de-DE");
}

/// The French panel's Open button was clicked.
pub fn on_fr_open_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    switch(ui, "fr-FR");
}

/// The French panel's Cancel button was clicked.
pub fn on_fr_cancel_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    switch(ui, "fr-FR");
}

/// "Show an alert" was clicked: an alert whose button is Pushrod's own, in the application's
/// language.
pub fn on_alert_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    let alert = ui.alert(
        AlertKind::Info,
        "Report saved",
        "The button below is Pushrod's own, in the application's language.",
        &[],
        0,
        |_, _, _| {},
    );

    // The alert centers itself; keep the window's row from placing it.
    float(ui.widgets(), alert.id());
}

/// Moves the `LocaleChanged` note under the panel of the application's locale, and rewrites
/// the summary.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback handle.
fn follow_locale(state: &AppState, ui: &mut Ui<AppState>) {
    let current = ui.locale();

    for (tag, _, note) in PANELS {
        if let Some(note) = state.widget(note).and_then(|id| ui.widgets().get_mut(id)) {
            note.set_hidden(tag != current.tag());
        }
    }

    if let Some(text) = state
        .widget(w::SUMMARY)
        .and_then(|id| ui.get_mut::<Text>(id))
    {
        text.set_text(live_summary(&current));
    }
}

/// The application's locale changed: the note and the summary follow.
pub fn event(state: &mut AppState, ui: &mut Ui<AppState>, event: &Event) {
    if let Event::Engine(EngineEvent::LocaleChanged { .. }) = event {
        follow_locale(state, ui);
    }
}

/// The page is showing: the note and the summary are as the locale is now.
pub fn enter(state: &mut AppState, ui: &mut Ui<AppState>) {
    follow_locale(state, ui);
}
