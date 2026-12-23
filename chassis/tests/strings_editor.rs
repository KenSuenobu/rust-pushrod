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

//! The string table editor: the model functions (rows, search, add, edit, string references,
//! and what uses a string), and the editor in the window (opening, searching, editing in place,
//! adding, renaming, deleting, and undo).

use std::time::Instant;

use chassis::app::{self, ChassisState, Command, WINDOW_H, WINDOW_W};
use chassis::editors::strings::{self, EditColumn, NEW_STRING, StringRow};
use chassis::project::resources::{self, ResourceKind};
use chassis::project::{new_project, open_project, save_project};
use pushrod::backend::headless::{HeadlessBackend, PaintCall};
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::form::{AlertKind, AlertResource, FormFile, FormValue, Property, SymbolKind};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::WidgetId;
use pushrod_widgets::alert::Alert;
use pushrod_widgets::table_view::{TableModel, TableView, VecTable};
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use tempfile::TempDir;

/// The registry with the standard widgets.
fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    registry
}

/// Adds the sample strings: one an alert uses, one a widget uses, and one nothing uses.
///
/// # Returns
///
/// The object number of the widget that uses `WELCOME_TITLE`.
fn add_samples(file: &mut FormFile) -> u32 {
    for (name, text) in [
        ("SAVE_FAILED", "The file could not be saved."),
        ("WELCOME_TITLE", "Welcome to Acme Notes"),
        ("OK_LABEL", "OK"),
        ("UNUSED_HINT", "Type a note"),
    ] {
        resources::add(file, ResourceKind::Strings, name).unwrap();
        strings::set_text(file, name, text).unwrap();
    }

    let id = |file: &FormFile, name| resources::id_of(file, ResourceKind::Strings, name).unwrap();
    let alert = AlertResource::new(
        AlertKind::Error,
        id(file, "SAVE_FAILED"),
        id(file, "SAVE_FAILED"),
        vec![id(file, "OK_LABEL")],
    );

    file.resources.alerts.add("SAVE_ERROR", alert).unwrap();

    let root = file.forms[0].root;

    file.add_symbol(SymbolKind::Id, root, "MAIN_PANEL");
    strings::set_string_ref(file, root, "title", "WELCOME_TITLE").unwrap();
    root
}

/// A resource file with the sample strings, not in a project.
fn sample_file() -> FormFile {
    let mut file = FormFile::new();
    let root = file.add_object(None, pushrod::form::ObjectRecord::new("pushrod.panel"));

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

/// Opens the window on a new project holding the sample strings, with the Strings editor open.
fn start(dir: &TempDir) -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);
    let root = dir.path().join("notes");
    let mut project = new_project(&root, &registry()).unwrap();
    let mut file = project.resource_file().unwrap().clone();

    add_samples(&mut file);
    save_project(&mut project, file, &registry()).unwrap();
    app::set_project(&mut state, &mut engine, open_project(&root).unwrap());
    assert!(app::open_resource(
        &mut state,
        &mut engine,
        ResourceKind::Strings,
        "SAVE_FAILED"
    ));
    settle(&mut engine, &mut state);
    (engine, state)
}

/// Runs a command.
fn run(engine: &mut Engine<ChassisState>, state: &mut ChassisState, command: Command) {
    assert!(engine.trigger_action(state.action(command).unwrap()));
    settle(engine, state);
}

/// Types text into the focused field.
fn type_text(engine: &mut Engine<ChassisState>, state: &mut ChassisState, text: &str) {
    engine.dispatch(InputEvent::Text(text.into()), state);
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
    settle(engine, state);
}

/// Clicks the middle of a widget.
fn click(engine: &mut Engine<ChassisState>, state: &mut ChassisState, id: WidgetId) {
    settle(engine, state);

    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();
    let position = point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    );

    engine.dispatch(InputEvent::MouseMove { position }, state);

    for (down, clicks) in [(true, 1), (false, 1)] {
        let event = if down {
            InputEvent::MouseDown {
                position,
                button: MouseButton::Left,
                clicks,
            }
        } else {
            InputEvent::MouseUp {
                position,
                button: MouseButton::Left,
                clicks,
            }
        };

        engine.dispatch(event, state);
    }

    settle(engine, state);
}

/// Selects a string's row and gives the table the focus.
fn select(engine: &mut Engine<ChassisState>, state: &mut ChassisState, name: &str) {
    strings::select(engine.widgets(), &state.ids.strings, name);
    engine.widgets().set_focus(state.ids.strings.table);
    app::refresh(engine, state);
    settle(engine, state);
}

/// Replaces the edit field's text, as selecting all and typing would.
fn set_field(engine: &mut Engine<ChassisState>, state: &mut ChassisState, text: &str) {
    engine
        .widgets()
        .get_as_mut::<TextField>(state.ids.strings.field)
        .unwrap()
        .set_text(text);
    settle(engine, state);
}

/// The names in the table, in its order.
fn table_names(engine: &mut Engine<ChassisState>, state: &ChassisState) -> Vec<String> {
    let model = engine
        .widgets()
        .get_as::<TableView>(state.ids.strings.table)
        .unwrap()
        .model::<VecTable>()
        .unwrap();

    (0..model.row_count())
        .map(|row| model.cell(row, strings::NAME_COLUMN))
        .collect()
}

/// A string's text in the edited resource file.
fn text_of(state: &ChassisState, name: &str) -> Option<String> {
    let file = state.resources.as_ref().unwrap();
    let id = resources::id_of(file, ResourceKind::Strings, name)?;

    file.resources.strings.get(id).map(|e| e.value.clone())
}

/// Whether a widget is hidden.
fn hidden(engine: &mut Engine<ChassisState>, id: WidgetId) -> bool {
    engine.widgets().get(id).unwrap().is_hidden()
}

/// The open alert's message.
fn alert_message(engine: &mut Engine<ChassisState>) -> String {
    let alert = engine.widgets().top_modal().expect("an alert is open");
    let message = engine
        .widgets()
        .get_as::<Alert>(alert)
        .unwrap()
        .typed_parts()
        .message;

    engine.widgets().get_as::<Text>(message).unwrap().get_text()
}

/// The open alert's button, by index.
fn alert_button(engine: &mut Engine<ChassisState>, index: usize) -> WidgetId {
    let alert = engine.widgets().top_modal().expect("an alert is open");

    engine
        .widgets()
        .get_as::<Alert>(alert)
        .unwrap()
        .typed_parts()
        .buttons[index]
}

#[test]
fn rows_are_in_id_order_and_search_matches_name_or_text_ignoring_case() {
    let file = sample_file();
    let all = strings::rows(&file, "");

    assert_eq!(
        all.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
        ["SAVE_FAILED", "WELCOME_TITLE", "OK_LABEL", "UNUSED_HINT"]
    );
    assert_eq!(
        all[0],
        StringRow {
            id: 1,
            name: "SAVE_FAILED".into(),
            text: "The file could not be saved.".into(),
            translations: Vec::new(),
        }
    );
    assert_eq!(all[0].cells()[1], "1");

    let by_name: Vec<String> = strings::rows(&file, "welcome")
        .into_iter()
        .map(|r| r.name)
        .collect();
    let by_text: Vec<String> = strings::rows(&file, "  NOTE ")
        .into_iter()
        .map(|r| r.name)
        .collect();

    assert_eq!(by_name, ["WELCOME_TITLE"]);
    assert_eq!(by_text, ["WELCOME_TITLE", "UNUSED_HINT"]);
    assert!(strings::rows(&file, "nothing like this").is_empty());
}

#[test]
fn new_strings_get_unused_names() {
    let mut file = sample_file();

    assert_eq!(strings::add_string(&mut file).unwrap(), NEW_STRING);
    assert_eq!(strings::add_string(&mut file).unwrap(), "NEW_STRING_2");
    assert_eq!(strings::new_string_name(&file), "NEW_STRING_3");
    assert_eq!(text_of_file(&file, "NEW_STRING_2"), "");
}

/// A string's text in a resource file.
fn text_of_file(file: &FormFile, name: &str) -> String {
    let id = resources::id_of(file, ResourceKind::Strings, name).unwrap();

    file.resources.strings.get(id).unwrap().value.clone()
}

#[test]
fn set_text_keeps_the_name_and_id() {
    let mut file = sample_file();
    let id = resources::id_of(&file, ResourceKind::Strings, "OK_LABEL");

    strings::set_text(&mut file, "OK_LABEL", "Okay").unwrap();
    assert_eq!(text_of_file(&file, "OK_LABEL"), "Okay");
    assert_eq!(
        resources::id_of(&file, ResourceKind::Strings, "OK_LABEL"),
        id
    );
    assert!(strings::set_text(&mut file, "MISSING", "x").is_err());
}

#[test]
fn a_widget_can_refer_to_a_string_and_show_it_as_a_reference() {
    let mut file = sample_file();
    let root = file.forms[0].root;
    let welcome = resources::id_of(&file, ResourceKind::Strings, "WELCOME_TITLE").unwrap();

    assert_eq!(
        strings::reference_label(&file, welcome).as_deref(),
        Some("@strings.WELCOME_TITLE")
    );
    assert_eq!(strings::reference_label(&file, 999), None);

    strings::set_string_ref(&mut file, root, "text", "SAVE_FAILED").unwrap();
    strings::set_string_ref(&mut file, root, "text", "OK_LABEL").unwrap();

    let ok = resources::id_of(&file, ResourceKind::Strings, "OK_LABEL").unwrap();
    let texts: Vec<&FormValue> = file.objects[root as usize]
        .properties
        .iter()
        .filter_map(|p| match p {
            Property::Named { name, value } if name == "text" => Some(value),
            _ => None,
        })
        .collect();

    assert_eq!(texts, [&FormValue::String(ok)], "the reference replaces");
    assert!(file.to_bytes().is_ok(), "the file stays valid");

    strings::clear_string_ref(&mut file, root, "text", "Fine").unwrap();
    assert!(strings::widget_users(&file, "OK_LABEL").is_empty());
    assert!(strings::set_string_ref(&mut file, root, "text", "MISSING").is_err());
    assert!(strings::set_string_ref(&mut file, 99, "text", "OK_LABEL").is_err());
}

#[test]
fn users_list_alerts_and_widgets_and_block_deleting() {
    let mut file = sample_file();

    assert_eq!(
        strings::widget_users(&file, "WELCOME_TITLE"),
        ["widget MAIN_PANEL (title)"]
    );
    assert_eq!(
        resources::users(&file, ResourceKind::Strings, "SAVE_FAILED"),
        ["alert SAVE_ERROR"]
    );
    assert_eq!(
        resources::users(&file, ResourceKind::Strings, "WELCOME_TITLE"),
        ["widget MAIN_PANEL (title)"]
    );

    let refused = resources::delete(&mut file, ResourceKind::Strings, "WELCOME_TITLE");

    assert_eq!(
        refused.unwrap_err().to_string(),
        "WELCOME_TITLE is used by widget MAIN_PANEL (title); change or delete that first"
    );
    assert!(resources::delete(&mut file, ResourceKind::Strings, "UNUSED_HINT").is_ok());
}

#[test]
fn opening_strings_shows_the_editor_in_place_of_the_tabs() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    assert!(state.strings.open);
    assert!(!hidden(&mut engine, state.ids.strings.root));
    assert!(hidden(&mut engine, state.ids.editor_tabs.tabs));
    assert_eq!(
        table_names(&mut engine, &state),
        ["SAVE_FAILED", "WELCOME_TITLE", "OK_LABEL", "UNUSED_HINT"]
    );

    let pane = engine
        .widgets()
        .get(state.ids.workspace.editor)
        .unwrap()
        .get_size();
    let page = engine
        .widgets()
        .get(state.ids.strings.root)
        .unwrap()
        .get_size();

    assert_eq!(page, pane, "the editor fills the pane");

    assert!(app::open_resource(
        &mut state,
        &mut engine,
        ResourceKind::Forms,
        "MainWindow"
    ));
    settle(&mut engine, &mut state);
    assert!(!state.strings.open);
    assert!(hidden(&mut engine, state.ids.strings.root));
    assert!(!hidden(&mut engine, state.ids.editor_tabs.tabs));
}

#[test]
fn search_shows_only_the_matching_strings() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    engine.widgets().set_focus(state.ids.strings.search);
    type_text(&mut engine, &mut state, "save");
    assert_eq!(state.strings.search, "save");
    assert_eq!(table_names(&mut engine, &state), ["SAVE_FAILED"]);
}

#[test]
fn return_edits_the_text_in_place_and_undo_takes_it_back() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    select(&mut engine, &mut state, "OK_LABEL");
    press(&mut engine, &mut state, Key::Return);

    let field = state.ids.strings.field;

    assert!(!hidden(&mut engine, field), "the field is open");
    assert_eq!(
        state.strings.editing.as_ref().map(|e| e.column),
        Some(EditColumn::Text)
    );
    assert_eq!(
        engine.widgets().get_as::<TextField>(field).unwrap().text(),
        "OK"
    );

    let row = 2;
    let cell = strings::cell_rect(
        engine.widgets(),
        &state.ids.strings,
        row,
        strings::TEXT_COLUMN,
    )
    .unwrap();

    assert_eq!(
        engine.widgets().get(field).unwrap().get_origin(),
        point(cell.x - 2, cell.y - 2),
        "the field's edit area, 2 px inside it, covers the cell"
    );

    set_field(&mut engine, &mut state, "Okay");
    press(&mut engine, &mut state, Key::Return);

    assert!(hidden(&mut engine, field));
    assert_eq!(text_of(&state, "OK_LABEL").as_deref(), Some("Okay"));
    assert!(state.status.modified);

    run(&mut engine, &mut state, Command::Undo);
    assert_eq!(text_of(&state, "OK_LABEL").as_deref(), Some("OK"));
    assert!(state.strings.open, "undo keeps the editor open");
}

#[test]
fn escape_throws_the_edit_away() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    select(&mut engine, &mut state, "OK_LABEL");
    press(&mut engine, &mut state, Key::Return);
    set_field(&mut engine, &mut state, "Nope");
    press(&mut engine, &mut state, Key::Escape);

    assert!(state.strings.editing.is_none());
    assert!(hidden(&mut engine, state.ids.strings.field));
    assert_eq!(text_of(&state, "OK_LABEL").as_deref(), Some("OK"));
    assert!(!state.status.modified);
}

#[test]
fn rename_checks_the_name_in_place() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    select(&mut engine, &mut state, "UNUSED_HINT");
    let target = state.ids.strings.rename;
    click(&mut engine, &mut state, target);
    assert_eq!(
        state.strings.editing.as_ref().map(|e| e.column),
        Some(EditColumn::Name)
    );

    set_field(&mut engine, &mut state, "OK_LABEL");
    press(&mut engine, &mut state, Key::Return);
    assert!(
        state.strings.editing.is_some(),
        "a taken name keeps it open"
    );
    assert!(!state.message.is_empty(), "the status bar says why");

    set_field(&mut engine, &mut state, "NOTE_HINT");
    press(&mut engine, &mut state, Key::Return);
    assert!(state.strings.editing.is_none());
    assert_eq!(text_of(&state, "NOTE_HINT").as_deref(), Some("Type a note"));
    assert_eq!(text_of(&state, "UNUSED_HINT"), None);
    assert_eq!(
        strings::selected_name(engine.widgets(), &state.ids.strings).as_deref(),
        Some("NOTE_HINT")
    );
}

#[test]
fn add_creates_a_string_and_edits_its_name() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    let target = state.ids.strings.add;

    click(&mut engine, &mut state, target);

    assert_eq!(text_of(&state, NEW_STRING).as_deref(), Some(""));
    assert_eq!(
        state
            .strings
            .editing
            .as_ref()
            .map(|e| (e.name.as_str(), e.column)),
        Some((NEW_STRING, EditColumn::Name))
    );

    set_field(&mut engine, &mut state, "GOODBYE");
    press(&mut engine, &mut state, Key::Return);
    assert!(table_names(&mut engine, &state).contains(&"GOODBYE".to_string()));

    run(&mut engine, &mut state, Command::Undo);
    run(&mut engine, &mut state, Command::Undo);
    assert_eq!(text_of(&state, "GOODBYE"), None);
    assert_eq!(text_of(&state, NEW_STRING), None);
}

#[test]
fn deleting_a_used_string_warns_and_lists_the_users() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    select(&mut engine, &mut state, "SAVE_FAILED");
    let target = state.ids.strings.delete;
    click(&mut engine, &mut state, target);

    let message = alert_message(&mut engine);

    assert!(message.contains("alert SAVE_ERROR"), "{message}");
    assert!(
        message.contains("Change or delete those first"),
        "{message}"
    );

    let target = alert_button(&mut engine, 0);

    click(&mut engine, &mut state, target);
    assert_eq!(engine.widgets().top_modal(), None);
    assert!(text_of(&state, "SAVE_FAILED").is_some());

    select(&mut engine, &mut state, "WELCOME_TITLE");
    let target = state.ids.strings.delete;
    click(&mut engine, &mut state, target);
    assert!(alert_message(&mut engine).contains("widget MAIN_PANEL (title)"));
    let target = alert_button(&mut engine, 0);
    click(&mut engine, &mut state, target);
    assert!(text_of(&state, "WELCOME_TITLE").is_some());
}

#[test]
fn deleting_an_unused_string_asks_first() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    select(&mut engine, &mut state, "UNUSED_HINT");
    let target = state.ids.strings.delete;
    click(&mut engine, &mut state, target);
    let target = alert_button(&mut engine, 0);
    click(&mut engine, &mut state, target);

    assert_eq!(text_of(&state, "UNUSED_HINT"), None);
    assert!(!table_names(&mut engine, &state).contains(&"UNUSED_HINT".to_string()));
}

#[test]
fn rename_and_delete_need_a_selection() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let enabled =
        |engine: &mut Engine<ChassisState>, id| engine.widgets().get(id).unwrap().is_enabled();

    assert!(!enabled(&mut engine, state.ids.strings.rename));
    assert!(!enabled(&mut engine, state.ids.strings.delete));

    select(&mut engine, &mut state, "OK_LABEL");
    assert!(enabled(&mut engine, state.ids.strings.rename));
    assert!(enabled(&mut engine, state.ids.strings.delete));
}

#[test]
fn underscores_are_drawn_as_themselves() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    select(&mut engine, &mut state, "SAVE_FAILED");

    let delete = state.ids.strings.delete;

    click(&mut engine, &mut state, delete);

    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

    engine.widgets().repaint_all();
    engine.widgets().draw_loop(&mut backend);

    let drawn: Vec<String> = backend
        .painted
        .into_iter()
        .flat_map(|(_, calls)| calls)
        .filter_map(|call| match call {
            PaintCall::Text(_, text, _) => Some(text),
            _ => None,
        })
        .collect();

    for wanted in [
        "SAVE_FAILED",
        "WELCOME_TITLE",
        "The string SAVE_FAILED is in use",
    ] {
        assert!(
            drawn.iter().any(|t| t == wanted),
            "{wanted} is not drawn as itself: {drawn:?}"
        );
    }

    assert!(!drawn.iter().any(|t| t == "SAVEFAILED"));
}
