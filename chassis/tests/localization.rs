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

//! Localization (issue #218): the project's languages (adding, removing, translating, and the
//! missing translations report), the Strings editor's language columns, **View ▸ Preview
//! Language** in the designer, and saving the translations.  Sample data is fictional.

use std::time::Instant;

use chassis::app::{self, ChassisState, Command, WINDOW_H, WINDOW_W};
use chassis::designer::language_menu;
use chassis::editors::strings::{self, EditColumn};
use chassis::project::languages::{self, MAX_LANGUAGES, MissingTranslations};
use chassis::project::resources::{self, ResourceKind};
use chassis::project::{new_project, open_project, save_project};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::log_view::LogView;
use pushrod_widgets::menu::MenuItem;
use pushrod_widgets::table_view::TableView;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use tempfile::TempDir;

/// The registry with the standard widgets.
fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    registry
}

/// Adds the sample strings to a file whose first form has a root panel, and a label on the form
/// that shows `SAVE_LABEL`, named `SAVE_TEXT`.
fn add_samples(file: &mut FormFile) {
    for (name, text) in [
        ("SAVE_LABEL", "Save"),
        ("QUIT_LABEL", "Quit"),
        ("EMPTY_HINT", ""),
    ] {
        resources::add(file, ResourceKind::Strings, name).unwrap();
        strings::set_text(file, name, text).unwrap();
    }

    let save = resources::id_of(file, ResourceKind::Strings, "SAVE_LABEL").unwrap();
    let mut label = ObjectRecord::new("pushrod.text");

    label
        .properties
        .push(Property::named("text", FormValue::String(save)));

    let root = file.forms[0].root;
    let number = file.add_object(Some(root), label);

    file.add_symbol(SymbolKind::Id, number, "SAVE_TEXT");
}

/// A resource file with the sample strings, not in a project.
fn sample_file() -> FormFile {
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("pushrod.panel"));

    file.add_form("MainWindow", root);
    add_samples(&mut file);
    file
}

/// Runs the engine a few frames.
fn settle(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), state);
    }
}

/// Opens the window on a new project holding the sample strings and the form open.
fn start(dir: &TempDir) -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);
    let root = dir.path().join("notes");
    let mut project = new_project(&root, &registry()).unwrap();
    let mut file = project.resource_file().unwrap().clone();

    add_samples(&mut file);
    save_project(&mut project, file, &registry()).unwrap();
    app::set_project(&mut state, &mut engine, open_project(&root).unwrap());
    settle(&mut engine, &mut state);
    (engine, state)
}

/// Opens the Strings editor.
fn open_strings(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    assert!(app::open_resource(
        state,
        engine,
        ResourceKind::Strings,
        "SAVE_LABEL"
    ));
    settle(engine, state);
}

/// Clicks the middle of a widget.
fn click(engine: &mut Engine<ChassisState>, state: &mut ChassisState, id: WidgetId) {
    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();
    let position = point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    );

    engine.dispatch(InputEvent::MouseMove { position }, state);
    engine.dispatch(
        InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    engine.dispatch(
        InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    settle(engine, state);
}

/// Presses a key.
fn press(engine: &mut Engine<ChassisState>, state: &mut ChassisState, key: Key) {
    engine.dispatch(
        InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        state,
    );
    engine.dispatch(
        InputEvent::KeyUp {
            key,
            modifiers: Modifiers::empty(),
        },
        state,
    );
    settle(engine, state);
}

/// Types text into the focused field.
fn type_text(engine: &mut Engine<ChassisState>, state: &mut ChassisState, text: &str) {
    engine.dispatch(InputEvent::Text(text.into()), state);
    settle(engine, state);
}

/// Runs a command.
fn run(engine: &mut Engine<ChassisState>, state: &mut ChassisState, command: Command) {
    assert!(engine.trigger_action(state.action(command).unwrap()));
    settle(engine, state);
}

/// Adds a language through the Strings editor's **Add Language** button and the name prompt.
fn add_language(engine: &mut Engine<ChassisState>, state: &mut ChassisState, tag: &str) {
    let button = state.ids.strings.add_language;

    click(engine, state, button);
    assert_eq!(
        engine.widgets().top_modal(),
        Some(state.ids.name_prompt.root)
    );
    type_text(engine, state, tag);
    press(engine, state, Key::Return);
}

/// Chooses an entry of **View ▸ Preview Language**, as its callback does.
fn choose_language(engine: &mut Engine<ChassisState>, state: &mut ChassisState, slot: usize) {
    let languages = languages::languages(state.resources.as_ref().unwrap());
    let language = language_menu::language_of(slot, &languages).expect("an entry");

    app::set_preview_language(state, engine, language);
    settle(engine, state);
}

/// The text of the label on the design surface.
fn surface_label(engine: &mut Engine<ChassisState>, state: &ChassisState) -> String {
    let label = state.designer.form().unwrap().named("SAVE_TEXT").unwrap();

    engine.widgets().get_as::<Text>(label).unwrap().get_text()
}

/// The table's column titles.
fn column_titles(engine: &mut Engine<ChassisState>, state: &ChassisState) -> Vec<String> {
    engine
        .widgets()
        .get_as::<TableView>(state.ids.strings.table)
        .unwrap()
        .columns()
        .iter()
        .map(|c| c.title.clone())
        .collect()
}

/// The output panel's lines.
fn log(engine: &mut Engine<ChassisState>, state: &ChassisState) -> Vec<String> {
    let log = engine
        .widgets()
        .get_as::<LogView>(state.ids.output.log)
        .unwrap();
    let first = log.first_number();

    (first..first + log.len() as u64)
        .filter_map(|n| log.get_line(n))
        .map(|(text, _)| text.to_string())
        .collect()
}

#[test]
fn languages_are_added_checked_and_removed() {
    let mut file = sample_file();

    assert!(languages::languages(&file).is_empty());
    languages::add_language(&mut file, "fr").unwrap();
    languages::add_language(&mut file, "pt-BR").unwrap();
    assert_eq!(languages::languages(&file), ["fr", "pt-BR"]);

    assert!(languages::validate_language(&file, "FR").is_err(), "taken");
    assert!(languages::validate_language(&file, "fr_FR").is_err());
    assert!(languages::validate_language(&file, "").is_err());
    assert!(languages::validate_language(&file, "de").is_ok());

    languages::remove_language(&mut file, "FR").unwrap();
    assert_eq!(languages::languages(&file), ["pt-BR"]);
    assert!(languages::remove_language(&mut file, "fr").is_err());
}

#[test]
fn a_project_has_at_most_sixteen_languages() {
    let mut file = sample_file();

    for n in 0..MAX_LANGUAGES {
        languages::add_language(&mut file, &format!("xx-a{n}")).unwrap();
    }

    let error = languages::validate_language(&file, "zz").unwrap_err();

    assert!(error.to_string().contains("at most 16"), "{error}");
}

#[test]
fn translations_are_set_cleared_and_saved() {
    let mut file = sample_file();

    languages::add_language(&mut file, "fr").unwrap();
    languages::set_translation(&mut file, "fr", "SAVE_LABEL", "Enregistrer").unwrap();
    assert_eq!(
        languages::translation(&file, "fr", "SAVE_LABEL").as_deref(),
        Some("Enregistrer")
    );

    let back = FormFile::from_bytes(&file.to_bytes().unwrap()).unwrap();

    assert_eq!(
        languages::translation(&back, "fr", "SAVE_LABEL").as_deref(),
        Some("Enregistrer")
    );

    languages::set_translation(&mut file, "fr", "SAVE_LABEL", "").unwrap();
    assert_eq!(languages::translation(&file, "fr", "SAVE_LABEL"), None);
    assert!(languages::set_translation(&mut file, "de", "SAVE_LABEL", "x").is_err());
    assert!(languages::set_translation(&mut file, "fr", "NOTHING", "x").is_err());
}

#[test]
fn translations_follow_their_string() {
    let mut file = sample_file();

    languages::add_language(&mut file, "fr").unwrap();
    languages::set_translation(&mut file, "fr", "QUIT_LABEL", "Quitter").unwrap();

    resources::rename(&mut file, ResourceKind::Strings, "QUIT_LABEL", "EXIT_LABEL").unwrap();
    assert_eq!(
        languages::translation(&file, "fr", "EXIT_LABEL").as_deref(),
        Some("Quitter")
    );

    let copy = resources::duplicate(&mut file, ResourceKind::Strings, "EXIT_LABEL").unwrap();

    assert_eq!(
        languages::translation(&file, "fr", &copy).as_deref(),
        Some("Quitter")
    );

    resources::delete(&mut file, ResourceKind::Strings, "EXIT_LABEL").unwrap();
    assert!(
        file.to_bytes().is_ok(),
        "no translation of a deleted string"
    );
    assert_eq!(file.resources.translations[0].strings.len(), 1);
}

#[test]
fn the_report_lists_untranslated_strings_per_language() {
    let mut file = sample_file();

    assert_eq!(
        languages::missing_report(&file),
        ["The project has no languages besides its default text"]
    );

    languages::add_language(&mut file, "fr").unwrap();
    languages::add_language(&mut file, "de").unwrap();
    languages::set_translation(&mut file, "fr", "SAVE_LABEL", "Enregistrer").unwrap();
    languages::set_translation(&mut file, "de", "SAVE_LABEL", "Speichern").unwrap();
    languages::set_translation(&mut file, "de", "QUIT_LABEL", "Beenden").unwrap();

    assert_eq!(
        languages::missing(&file),
        [
            MissingTranslations {
                language: "fr".into(),
                strings: vec!["QUIT_LABEL".into()],
            },
            MissingTranslations {
                language: "de".into(),
                strings: Vec::new(),
            },
        ],
        "EMPTY_HINT has no text to translate"
    );
    assert_eq!(
        languages::missing_report(&file),
        ["fr: 1 missing: QUIT_LABEL", "de: every string translated"]
    );
}

#[test]
fn rows_have_a_cell_per_language_and_search_matches_translations() {
    let mut file = sample_file();

    languages::add_language(&mut file, "fr").unwrap();
    languages::add_language(&mut file, "de").unwrap();
    languages::set_translation(&mut file, "de", "QUIT_LABEL", "Beenden").unwrap();

    let rows = strings::rows(&file, "");

    assert_eq!(rows[1].cells(), ["QUIT_LABEL", "2", "Quit", "", "Beenden"]);
    assert_eq!(
        strings::rows(&file, "beend")
            .into_iter()
            .map(|r| r.name)
            .collect::<Vec<_>>(),
        ["QUIT_LABEL"]
    );
    assert_eq!(strings::activated_column(&file, None), EditColumn::Text);
    assert_eq!(
        strings::activated_column(&file, Some("de")),
        EditColumn::Translation(1)
    );
    assert_eq!(
        strings::activated_column(&file, Some("es")),
        EditColumn::Text
    );
    assert_eq!(EditColumn::Translation(1).index(), 4);
}

#[test]
fn the_strings_editor_adds_a_language_column_and_edits_it() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    open_strings(&mut engine, &mut state);
    assert_eq!(column_titles(&mut engine, &state), ["Name", "ID", "Text"]);
    assert!(
        !engine
            .widgets()
            .get(state.ids.strings.remove_language)
            .unwrap()
            .is_enabled()
    );

    add_language(&mut engine, &mut state, "fr");
    assert_eq!(
        column_titles(&mut engine, &state),
        ["Name", "ID", "Text", "fr"]
    );
    assert_eq!(
        state.designer.language(),
        Some("fr"),
        "the new language is previewed"
    );

    // Return on a row edits the previewed language's cell.
    strings::select(engine.widgets(), &state.ids.strings, "SAVE_LABEL");
    engine.widgets().set_focus(state.ids.strings.table);
    press(&mut engine, &mut state, Key::Return);
    assert_eq!(
        state.strings.editing.as_ref().map(|e| e.column),
        Some(EditColumn::Translation(0))
    );
    engine
        .widgets()
        .get_as_mut::<TextField>(state.ids.strings.field)
        .unwrap()
        .set_text("Enregistrer");
    press(&mut engine, &mut state, Key::Return);

    let file = state.resources.as_ref().unwrap();

    assert_eq!(
        languages::translation(file, "fr", "SAVE_LABEL").as_deref(),
        Some("Enregistrer")
    );
    assert_eq!(
        strings::rows(file, "")[0].text,
        "Save",
        "the default text stays"
    );

    run(&mut engine, &mut state, Command::Undo);
    assert_eq!(
        languages::translation(state.resources.as_ref().unwrap(), "fr", "SAVE_LABEL"),
        None
    );

    // Remove Language takes the column away, and Undo brings it back.
    let remove = state.ids.strings.remove_language;

    click(&mut engine, &mut state, remove);
    assert_eq!(column_titles(&mut engine, &state), ["Name", "ID", "Text"]);
    assert_eq!(state.designer.language(), None);
    run(&mut engine, &mut state, Command::Undo);
    assert_eq!(
        column_titles(&mut engine, &state),
        ["Name", "ID", "Text", "fr"]
    );
}

#[test]
fn a_bad_language_tag_keeps_ok_disabled() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    open_strings(&mut engine, &mut state);

    let button = state.ids.strings.add_language;

    click(&mut engine, &mut state, button);
    type_text(&mut engine, &mut state, "fr_FR");
    assert!(
        !engine
            .widgets()
            .get(state.ids.name_prompt.ok)
            .unwrap()
            .is_enabled()
    );
    press(&mut engine, &mut state, Key::Escape);
    assert!(languages::languages(state.resources.as_ref().unwrap()).is_empty());
}

#[test]
fn the_designer_previews_any_language() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let mut file = state.resources.clone().unwrap();

    languages::add_language(&mut file, "fr").unwrap();
    languages::add_language(&mut file, "de").unwrap();
    languages::set_translation(&mut file, "fr", "SAVE_LABEL", "Enregistrer").unwrap();
    chassis::resource_commands::install(&mut state, &mut engine, file, None);
    settle(&mut engine, &mut state);

    assert_eq!(surface_label(&mut engine, &state), "Save");

    // The submenu lists Default Text, then each language; the one shown is marked.
    let texts: Vec<(String, bool, bool)> = state.language_items[..4]
        .iter()
        .map(|&id| {
            let item = engine.widgets().get_as::<MenuItem>(id).unwrap();

            (item.get_text(), item.is_checked(), item.is_hidden())
        })
        .collect();

    assert_eq!(
        texts,
        [
            (language_menu::DEFAULT_TEXT.to_string(), true, false),
            ("fr".to_string(), false, false),
            ("de".to_string(), false, false),
            (String::new(), false, true),
        ]
    );

    choose_language(&mut engine, &mut state, 1);
    assert_eq!(state.designer.language(), Some("fr"));
    assert_eq!(surface_label(&mut engine, &state), "Enregistrer");
    assert_eq!(state.message, "Previewing fr");
    assert!(
        engine
            .widgets()
            .get_as::<MenuItem>(state.language_items[1])
            .unwrap()
            .is_checked()
    );

    choose_language(&mut engine, &mut state, 2);
    assert_eq!(
        surface_label(&mut engine, &state),
        "Save",
        "an untranslated string shows its default text"
    );

    choose_language(&mut engine, &mut state, 0);
    assert_eq!(state.designer.language(), None);
    assert_eq!(surface_label(&mut engine, &state), "Save");

    // The file itself never holds the previewed text.
    assert_eq!(
        strings::rows(state.resources.as_ref().unwrap(), "")[0].text,
        "Save"
    );
}

#[test]
fn missing_lists_the_report_in_the_output_panel() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    open_strings(&mut engine, &mut state);
    assert!(
        !engine
            .widgets()
            .get(state.ids.strings.missing)
            .unwrap()
            .is_enabled(),
        "nothing to report without languages"
    );
    add_language(&mut engine, &mut state, "fr");

    let missing = state.ids.strings.missing;

    click(&mut engine, &mut state, missing);

    let lines = log(&mut engine, &state);

    assert!(
        lines.contains(&"Missing translations".to_string()),
        "{lines:?}"
    );
    assert!(
        lines.contains(&"fr: 2 missing: SAVE_LABEL, QUIT_LABEL".to_string()),
        "{lines:?}"
    );
    assert!(chassis::output_panel::visible(
        engine.widgets(),
        &state.ids.workspace
    ));
}

#[test]
fn translations_are_saved_with_the_project() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    open_strings(&mut engine, &mut state);
    add_language(&mut engine, &mut state, "fr");
    run(&mut engine, &mut state, Command::Save);

    let project = open_project(dir.path().join("notes")).unwrap();

    assert_eq!(
        languages::languages(project.resource_file().unwrap()),
        ["fr"]
    );
}
