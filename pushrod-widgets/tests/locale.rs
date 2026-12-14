// Pushrod
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! The widgets follow the locale (issue #468): the file chooser and alert show Pushrod's own
//! text in the locale's language and relabel when it changes, an application can replace any of
//! those strings, and numeric fields show and accept numbers with the locale's separators.
//!
//! Number and date formats depend on the `locale` feature (English formats without it), so the
//! expected text is written by the same `Locale`; the translations do not.

use pushrod::accessibility::AccessInfo;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::locale::Locale;
use pushrod::widget::WidgetId;
use pushrod_widgets::alert::{Alert, AlertKind};
use pushrod_widgets::button::Button;
use pushrod_widgets::file_chooser::{FileChooser, FileChooserMode};
use pushrod_widgets::status_bar::StatusBar;
use pushrod_widgets::strings::{self, CANCEL};
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::validate::{NumberValidator, Validator, Validity};
use pushrod_widgets::text_field::{IntegerField, NumberField, TextField};

/// Builds a 640x480 window.
///
/// # Returns
///
/// The engine and a headless backend to draw it with.
fn window() -> (Engine, HeadlessBackend) {
    (
        Engine::new(size(640, 480), 30),
        HeadlessBackend::new(size(640, 480)),
    )
}

/// Returns the label of a button part.
///
/// # Arguments
///
/// * `engine` - The engine holding the button.
/// * `id` - The button.
///
/// # Returns
///
/// The label.
fn button_text(engine: &mut Engine, id: WidgetId) -> String {
    engine.widgets().get_as::<Button>(id).unwrap().get_text()
}

/// Returns the text of a `Text` part.
///
/// # Arguments
///
/// * `engine` - The engine holding the text.
/// * `id` - The text.
///
/// # Returns
///
/// The text.
fn label_text(engine: &mut Engine, id: WidgetId) -> String {
    engine.widgets().get_as::<Text>(id).unwrap().get_text()
}

#[test]
fn the_file_chooser_is_built_in_the_locale_language() {
    let (mut engine, _backend) = window();

    engine.set_locale("fr-FR").unwrap();

    let id = engine.add_widget(FileChooser::new(FileChooserMode::Open, "."));
    let parts = engine
        .widgets()
        .get_as::<FileChooser>(id)
        .unwrap()
        .typed_parts();

    assert_eq!(button_text(&mut engine, parts.buttons[0]), "Ouvrir");
    assert_eq!(button_text(&mut engine, parts.buttons[1]), "Annuler");
}

#[test]
fn the_file_chooser_relabels_when_the_locale_changes() {
    let (mut engine, mut backend) = window();
    let id = engine.add_widget(FileChooser::new(FileChooserMode::Open, "."));
    let parts = engine
        .widgets()
        .get_as::<FileChooser>(id)
        .unwrap()
        .typed_parts();
    let title = engine.widgets().part(id, "title").unwrap();
    let folder_label = engine.widgets().part(id, "folder_label").unwrap();

    engine.widgets().draw_loop(&mut backend);
    assert_eq!(button_text(&mut engine, parts.buttons[0]), "Open");
    assert_eq!(button_text(&mut engine, parts.buttons[1]), "Cancel");

    engine.set_locale("de-DE").unwrap();
    engine.widgets().draw_loop(&mut backend);

    assert_eq!(button_text(&mut engine, parts.buttons[0]), "Öffnen");
    assert_eq!(button_text(&mut engine, parts.buttons[1]), "Abbrechen");
    assert_eq!(label_text(&mut engine, title), "Öffnen");
    assert_eq!(label_text(&mut engine, folder_label), "Ordner:");
    assert_eq!(
        engine.widgets().get(id).unwrap().accessibility().name,
        "Öffnen"
    );
}

#[test]
fn an_application_replaces_a_built_in_string() {
    let (mut engine, mut backend) = window();
    let id = engine.add_widget(FileChooser::new(FileChooserMode::Save, "."));
    let cancel = engine
        .widgets()
        .get_as::<FileChooser>(id)
        .unwrap()
        .typed_parts()
        .buttons[1];

    engine.set_string(CANCEL, Some("Dismiss"));
    engine.widgets().draw_loop(&mut backend);
    assert_eq!(button_text(&mut engine, cancel), "Dismiss");

    // The replacement holds in every language.
    engine.set_locale("de-DE").unwrap();
    engine.widgets().draw_loop(&mut backend);
    assert_eq!(button_text(&mut engine, cancel), "Dismiss");

    engine.set_string(CANCEL, None);
    engine.widgets().draw_loop(&mut backend);
    assert_eq!(button_text(&mut engine, cancel), "Abbrechen");
}

#[test]
fn the_alert_translates_only_its_own_ok_button() {
    let (mut engine, mut backend) = window();
    let own = engine.add_widget(Alert::new(AlertKind::Info, "Saved", "", &[], 0));
    let named = engine.add_widget(Alert::new(
        AlertKind::Warning,
        "Delete?",
        "",
        &["Delete", "Cancel"],
        0,
    ));
    let own_ok = engine
        .widgets()
        .get_as::<Alert>(own)
        .unwrap()
        .typed_parts()
        .buttons[0];
    let named_buttons = engine
        .widgets()
        .get_as::<Alert>(named)
        .unwrap()
        .typed_parts()
        .buttons;

    assert_eq!(button_text(&mut engine, own_ok), "OK");

    engine.set_locale("es-ES").unwrap();
    engine.widgets().draw_loop(&mut backend);

    assert_eq!(button_text(&mut engine, own_ok), "Aceptar");
    assert_eq!(button_text(&mut engine, named_buttons[0]), "Delete");
    assert_eq!(button_text(&mut engine, named_buttons[1]), "Cancel");
}

#[test]
fn every_shipped_language_translates_the_dialog_buttons() {
    for language in strings::languages() {
        for key in [strings::OK, strings::CANCEL, strings::OPEN, strings::SAVE] {
            assert!(!strings::text_in(language, key).is_empty());
        }
    }

    assert_eq!(strings::text_in("es", strings::SAVE), "Guardar");
}

#[test]
fn accessible_names_follow_the_language() {
    let (mut engine, _backend) = window();
    let bar = engine.add_widget(StatusBar::new());

    engine.set_locale("de-DE").unwrap();

    let info: AccessInfo = engine.widgets().get(bar).unwrap().accessibility();

    assert_eq!(info.name, "Statusleiste");
}

#[test]
fn a_numeric_field_shows_and_reads_numbers_in_the_locale_form() {
    let (mut engine, _backend) = window();
    let id = engine.add_widget(NumberField::range(0.0, 1_000_000.0, 2));
    let us = Locale::new("en-US").unwrap();
    let de = Locale::new("de-DE").unwrap();

    let field = engine.widgets().get_as_mut::<TextField>(id).unwrap();

    assert!(field.set_number(1234.56));
    assert_eq!(field.text(), "1,234.56");
    assert_eq!(field.value_f64(), Some(1234.56));
    assert_eq!(field.validity(), Validity::Valid);

    engine.set_locale("de-DE").unwrap();

    let field = engine.widgets().get_as::<TextField>(id).unwrap();

    assert_eq!(field.text(), de.format_number(1234.56, 2));
    assert_eq!(field.value_f64(), Some(1234.56));
    assert_eq!(field.validity(), Validity::Valid);

    engine.set_locale("en-US").unwrap();
    assert_eq!(
        engine.widgets().get_as::<TextField>(id).unwrap().text(),
        us.format_number(1234.56, 2)
    );
}

#[test]
fn a_whole_number_field_groups_its_digits() {
    let (mut engine, _backend) = window();
    let id = engine.add_widget(IntegerField::range(-100_000, 100_000));
    let field = engine.widgets().get_as_mut::<TextField>(id).unwrap();

    assert!(field.set_number(-12345.4));
    assert_eq!(field.text(), "-12,345");
    assert_eq!(field.value_i64(), Some(-12345));
    assert_eq!(field.validity(), Validity::Valid);
}

#[test]
fn a_plain_field_does_not_take_a_number() {
    let mut field = TextField::new().with_text("hello");

    assert!(!field.set_number(1.0));
    assert_eq!(field.text(), "hello");
    assert!(!NumberField::range(0.0, 1.0, 1).set_number(f64::NAN));
}

#[test]
fn a_plain_field_keeps_its_text_when_the_locale_changes() {
    let (mut engine, _backend) = window();
    let id = engine.add_widget(TextField::new().with_text("1,234.56"));

    engine.set_locale("de-DE").unwrap();

    assert_eq!(
        engine.widgets().get_as::<TextField>(id).unwrap().text(),
        "1,234.56"
    );
}

#[test]
fn the_validator_accepts_the_locale_separators() {
    let price = NumberValidator::new(0.0, 99_999.99, 2);

    // en-US: the thread's locale until the engine changes it.
    assert_eq!(price.validate("1,234.56"), Validity::Valid);
    assert_eq!(price.validate("1234.5"), Validity::Valid);
    assert_eq!(price.validate("1.234.56"), Validity::Invalid);
    assert_eq!(price.validate("12a"), Validity::Invalid);

    let (mut engine, _backend) = window();

    engine.set_locale("de-DE").unwrap();

    let de = Locale::new("de-DE").unwrap();
    let typed = de.format_number(1234.56, 2);

    assert_eq!(price.validate(&typed), Validity::Valid);

    if de.decimal_separator() == ',' {
        // With the `locale` feature: the German form, and the English one refused.
        assert_eq!(typed, "1.234,56");
        assert_eq!(price.validate("1234,5"), Validity::Valid);
        assert_eq!(price.validate("1,234.56"), Validity::Invalid);
    }
}

#[test]
fn rewriting_keeps_the_typed_decimals() {
    let price = NumberValidator::new(0.0, 99_999.99, 2);
    let us = Locale::new("en-US").unwrap();
    let de = Locale::new("de-DE").unwrap();

    assert_eq!(
        price.rewrite("1,234.5", &us, &de).as_deref(),
        Some(de.format_number(1234.5, 1).as_str())
    );
    assert_eq!(price.rewrite("", &us, &de), None);
    assert_eq!(price.rewrite("-", &us, &de), None);
}
