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

//! Tests for Find in project (issue #216): the search over forms, resources, and code, the
//! grouped results, the panel below the editor, and opening each result's source, driven
//! headless.  All sample data is fictional.

use std::fs;
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::commands::Command;
use chassis::editor_tabs::EditorTab;
use chassis::editors::strings;
use chassis::output_panel::{self, HEADER_H, OVERLAY, OutputLayout};
use chassis::project::{new_project, open_project, save_project};
use chassis::project_drawer::ResourceKind;
use chassis::search::{self, MAX_RESULTS, ResultGroup, SearchLayout, SearchResult, Target};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{
    FileResource, FormFile, FormValue, IconResource, MenuKind, MenuResource, ObjectRecord,
    Property, SymbolKind,
};
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::layout::{ChildInfo, Layout, LayoutParams, SizeHint};
use pushrod::widget::WidgetId;
use pushrod_widgets::list_view::{DEFAULT_ROW_HEIGHT, ListModel, ListView, VecModel};
use pushrod_widgets::text::Text;
use tempfile::TempDir;

/// The form's handler file.
const FILE: &str = "src/forms/main_window.rs";

/// The handler file: a line on the contact on line 5.
const SOURCE: &str = "//! The handlers of the form.
//! Write code inside the function bodies.

pub fn on_ok_button_clicked(state: &mut crate::AppState) {
    let greeting = \"Hello, Contact\";
}
";

/// The OK button's object.
const OK: u32 = 1;

/// The label's object, whose text is the string [`NAME_LABEL`].
const LABEL: u32 = 2;

/// The string the label shows.
const NAME_LABEL: &str = "NAME_LABEL";

/// A resource file with one form, `MainWindow`, holding an OK button and a label whose text is
/// a string, and one resource of each other kind.
fn sample_file() -> FormFile {
    let mut file = FormFile::new();
    let mut root = ObjectRecord::new("pushrod.panel");

    root.properties.push(Property::named(
        "title",
        FormValue::Text("Contact Card".to_string()),
    ));

    let root = file.add_object(None, root);

    file.add_form("MainWindow", root);
    add_widgets(&mut file);
    file.resources
        .menus
        .add(
            "ContactMenu",
            MenuResource::new(MenuKind::Context, Vec::new()),
        )
        .unwrap();
    file.resources.images.add("LOGO", Vec::new()).unwrap();
    file.resources
        .icons
        .add(
            "CONTACT_ICON",
            IconResource::new(0, None, None, String::new()),
        )
        .unwrap();
    file.resources
        .files
        .add(
            "README",
            FileResource::new("text/plain".to_string(), Vec::new()),
        )
        .unwrap();
    file
}

/// Adds the OK button and the label, with the string the label shows, to the form at object 0.
fn add_widgets(file: &mut FormFile) {
    let string = file
        .resources
        .strings
        .add(NAME_LABEL, "Contact name".to_string())
        .unwrap();
    let mut ok = ObjectRecord::new("pushrod.button");

    (ok.x, ok.y, ok.width, ok.height) = (20, 40, 120, 36);
    ok.properties
        .push(Property::named("text", FormValue::Text("OK".to_string())));
    assert_eq!(file.add_object(Some(0), ok), OK);
    file.add_symbol(SymbolKind::Id, OK, "OkButton");

    let mut label = ObjectRecord::new("pushrod.text");

    (label.x, label.y, label.width, label.height) = (20, 90, 160, 24);
    label
        .properties
        .push(Property::named("text", FormValue::String(string)));
    assert_eq!(file.add_object(Some(0), label), LABEL);
}

/// The texts of results.
fn texts(results: &[SearchResult]) -> Vec<&str> {
    results.iter().map(|r| r.text.as_str()).collect()
}

#[test]
fn the_forms_are_searched_by_name_widget_name_and_property_value() {
    let file = sample_file();
    let results = search::search_forms(&file, "ok");

    assert_eq!(
        texts(&results),
        [
            "MainWindow ▸ OkButton  name: OkButton",
            "MainWindow ▸ OkButton  text: OK"
        ]
    );
    assert_eq!(
        results[0].target,
        Target::Form {
            form: "MainWindow".to_string(),
            object: Some(OK),
        }
    );

    // The form's name, and a property of the form's root.
    let results = search::search_forms(&file, "main");

    assert_eq!(texts(&results), ["MainWindow  form"]);
    assert_eq!(
        results[0].target,
        Target::Form {
            form: "MainWindow".to_string(),
            object: None,
        }
    );
    assert_eq!(
        texts(&search::search_forms(&file, "card")),
        ["MainWindow  title: Contact Card"]
    );
}

#[test]
fn a_property_that_refers_to_a_string_is_matched_by_the_strings_text() {
    let file = sample_file();
    let results = search::search_forms(&file, "contact name");

    // The label has no name, so it is named by its type and number.
    assert_eq!(texts(&results), ["MainWindow ▸ Text 2  text: Contact name"]);
    assert_eq!(
        results[0].target,
        Target::Form {
            form: "MainWindow".to_string(),
            object: Some(LABEL),
        }
    );
}

#[test]
fn values_are_seen_as_text() {
    let file = sample_file();

    assert_eq!(
        search::value_text(&file, &FormValue::Int(42)).as_deref(),
        Some("42")
    );
    assert_eq!(
        search::value_text(&file, &FormValue::Bool(true)).as_deref(),
        Some("true")
    );
    assert_eq!(
        search::value_text(&file, &FormValue::String(1)).as_deref(),
        Some("Contact name")
    );
    assert_eq!(
        search::value_text(&file, &FormValue::ImageResource(1)).as_deref(),
        Some("LOGO")
    );
    assert_eq!(
        search::value_text(&file, &FormValue::IconResource(1)).as_deref(),
        Some("CONTACT_ICON")
    );
    // A missing resource has no text.
    assert_eq!(search::value_text(&file, &FormValue::String(99)), None);
}

#[test]
fn the_resources_are_searched_by_name_and_string_text() {
    let file = sample_file();
    let results = search::search_resources(&file, "contact");

    assert_eq!(
        texts(&results),
        [
            "Menu ContactMenu",
            "String NAME_LABEL: Contact name",
            "Icon CONTACT_ICON",
        ]
    );
    assert_eq!(
        results[1].target,
        Target::Resource {
            kind: ResourceKind::Strings,
            name: NAME_LABEL.to_string(),
        }
    );
    assert_eq!(
        texts(&search::search_resources(&file, "logo")),
        ["Image LOGO"]
    );
    assert_eq!(
        texts(&search::search_resources(&file, "readme")),
        ["File README"]
    );
}

#[test]
fn code_is_searched_line_by_line_ignoring_case() {
    let results = search::search_code("MainWindow", FILE, SOURCE, "contact");

    assert_eq!(
        texts(&results),
        [format!("{FILE}:5  let greeting = \"Hello, Contact\";").as_str()]
    );
    assert_eq!(
        results[0].target,
        Target::Code {
            form: "MainWindow".to_string(),
            line: 5,
            column: 28,
        }
    );

    // Columns count characters, not bytes.
    let results = search::search_code("MainWindow", FILE, "let é = \"Find\";", "find");

    assert_eq!(
        results[0].target,
        Target::Code {
            form: "MainWindow".to_string(),
            line: 1,
            column: 10,
        }
    );
}

#[test]
fn an_empty_query_finds_nothing() {
    let file = sample_file();
    let code = |_: &pushrod::form::FormEntry| Some((FILE.to_string(), SOURCE.to_string()));

    assert_eq!(search::search(&file, code, ""), (Vec::new(), false));
    assert_eq!(search::search(&file, code, "   "), (Vec::new(), false));
    assert!(search::search_forms(&file, "").is_empty());
    assert!(search::search_resources(&file, "").is_empty());
    assert!(search::search_code("MainWindow", FILE, SOURCE, "").is_empty());
}

#[test]
fn one_search_covers_forms_resources_and_code_in_groups() {
    let file = sample_file();
    let code = |_: &pushrod::form::FormEntry| Some((FILE.to_string(), SOURCE.to_string()));
    let (results, truncated) = search::search(&file, code, "  CONTACT ");
    let groups: Vec<ResultGroup> = results.iter().map(|r| r.target.group()).collect();

    assert!(!truncated);
    assert_eq!(
        groups,
        [
            ResultGroup::Forms,
            ResultGroup::Forms,
            ResultGroup::Resources,
            ResultGroup::Resources,
            ResultGroup::Resources,
            ResultGroup::Code,
        ]
    );

    let rows = search::rows(&results);

    assert_eq!(rows[0], ("FORMS · 2".to_string(), None));
    assert_eq!(
        rows[1],
        ("  MainWindow  title: Contact Card".to_string(), Some(0))
    );
    assert_eq!(rows[3], ("RESOURCES · 3".to_string(), None));
    assert_eq!(rows[7], ("CODE · 1".to_string(), None));
    assert_eq!(rows[8].1, Some(5));
    assert_eq!(rows.len(), 9);
}

#[test]
fn a_search_stops_at_the_most_results() {
    let file = sample_file();
    let text = "contact\n".repeat(MAX_RESULTS + 10);
    let code = |_: &pushrod::form::FormEntry| Some((FILE.to_string(), text.clone()));
    let (results, truncated) = search::search(&file, code, "contact");

    assert_eq!(results.len(), MAX_RESULTS);
    assert!(truncated);
    assert_eq!(
        search::caption("contact", MAX_RESULTS, true),
        format!("SEARCH · {MAX_RESULTS}+ results")
    );
}

#[test]
fn the_caption_counts_the_results() {
    assert_eq!(search::caption("", 0, false), "SEARCH");
    assert_eq!(search::caption("x", 0, false), "SEARCH · No results");
    assert_eq!(search::caption("x", 1, false), "SEARCH · 1 result");
    assert_eq!(search::caption("x", 4, false), "SEARCH · 4 results");
}

#[test]
fn a_multi_line_value_shows_its_first_line() {
    let mut file = sample_file();

    file.resources
        .strings
        .add("ADDRESS", "1 Example Road\nSampletown".to_string())
        .unwrap();

    assert_eq!(
        texts(&search::search_resources(&file, "sampletown")),
        ["String ADDRESS: 1 Example Road…"]
    );
}

/// A child for a layout.
fn child(id: WidgetId, stretch: u32) -> ChildInfo {
    ChildInfo {
        id,
        hint: SizeHint::new(size(0, 0), size(0, 0), size(0, 0)),
        params: LayoutParams {
            stretch,
            ..LayoutParams::default()
        },
    }
}

#[test]
fn the_search_panel_covers_the_output_pane_and_the_rest_keeps_its_place() {
    let bounds = Rect::new(0, 0, 600, 400);
    let plain = OutputLayout.arrange(&[child(1, 0), child(2, 0), child(3, 0)], bounds);
    let covered = OutputLayout.arrange(
        &[child(1, 0), child(2, 0), child(3, 0), child(4, OVERLAY)],
        bounds,
    );

    assert_eq!(&covered[..3], &plain[..]);
    assert_eq!(covered[3], bounds);
}

#[test]
fn the_panel_puts_the_field_between_the_caption_and_close() {
    let bounds = Rect::new(0, 0, 600, 200);
    let places = SearchLayout.arrange(
        &[child(1, 0), child(2, 0), child(3, 0), child(4, 0)],
        bounds,
    );
    let (caption, field, close, list) = (places[0], places[1], places[2], places[3]);

    assert!(caption.x + caption.w as i32 <= field.x);
    assert!(field.x + field.w as i32 <= close.x);
    assert_eq!(close.x + close.w as i32, 600 - 4);
    assert_eq!(list, Rect::new(0, HEADER_H as i32, 600, 200 - HEADER_H));
}

/// The window with a project holding the sample widgets and [`SOURCE`].
struct Fixture {
    /// Keeps the project's folder.
    _dir: TempDir,
    /// The engine.
    engine: Engine<ChassisState>,
    /// The application state.
    state: ChassisState,
}

impl Fixture {
    /// Opens a project with the OK button, the label, and its string on its form.
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("sample-app");
        let mut project = new_project(&root, &app::registry()).unwrap();
        let mut file = project.resource_file().unwrap().clone();

        add_widgets(&mut file);
        save_project(&mut project, file, &app::registry()).unwrap();
        fs::write(root.join(FILE), SOURCE).unwrap();

        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());

        let mut fixture = Self {
            _dir: dir,
            engine,
            state,
        };

        fixture.settle();
        fixture
    }

    /// Draws and runs a few frames.
    fn settle(&mut self) {
        let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut backend);
            self.engine.advance(Instant::now(), &mut self.state);
        }
    }

    /// Runs a command, as its menu item does.
    fn run(&mut self, command: Command) {
        let action = self.state.action(command).unwrap();

        assert!(self.engine.trigger_action(action), "{command:?}");
        self.settle();
    }

    /// Presses a command's shortcut.
    fn press(&mut self, command: Command) {
        let shortcut = command.shortcut().unwrap();

        self.engine.dispatch(
            InputEvent::KeyDown {
                key: shortcut.key,
                modifiers: shortcut.modifiers,
                repeat: false,
            },
            &mut self.state,
        );
        self.engine.dispatch(
            InputEvent::KeyUp {
                key: shortcut.key,
                modifiers: shortcut.modifiers,
            },
            &mut self.state,
        );
        self.settle();
    }

    /// Types text into the focused widget.
    fn type_text(&mut self, text: &str) {
        self.engine
            .dispatch(InputEvent::Text(text.to_string()), &mut self.state);
        self.settle();
    }

    /// Whether a widget is hidden.
    fn hidden(&mut self, id: WidgetId) -> bool {
        self.engine.widgets().get(id).unwrap().is_hidden()
    }

    /// Whether the search panel shows.
    fn panel_open(&mut self) -> bool {
        search::is_open(self.engine.widgets(), &self.state)
    }

    /// Whether the pane below the editor is open.
    fn pane_open(&mut self) -> bool {
        output_panel::visible(self.engine.widgets(), &self.state.ids.workspace)
    }

    /// The rows of the results list.
    fn rows(&mut self) -> Vec<String> {
        let id = self.state.ids.search.list;
        let list = self.engine.widgets().get_as::<ListView>(id).unwrap();
        let model = list.model::<VecModel>().unwrap();

        (0..model.len()).map(|i| model.item(i)).collect()
    }

    /// The panel's caption.
    fn caption(&mut self) -> String {
        let id = self.state.ids.search.caption;

        self.engine.widgets().get_as::<Text>(id).unwrap().get_text()
    }

    /// The row of the list whose text holds some text.
    fn row_of(&mut self, text: &str) -> usize {
        self.rows()
            .iter()
            .position(|row| row.contains(text))
            .unwrap_or_else(|| panic!("no row holds {text}"))
    }

    /// Clicks a row of the results list with the mouse.
    fn click_row(&mut self, row: usize) {
        let id = self.state.ids.search.list;
        let origin = self.engine.widgets().absolute_origin(id);
        let y = row as u32 * DEFAULT_ROW_HEIGHT + DEFAULT_ROW_HEIGHT / 2;
        let position = point(origin.x + 20, origin.y + y as i32);
        let button = MouseButton::Left;

        for event in [
            InputEvent::MouseMove { position },
            InputEvent::MouseDown {
                position,
                button,
                clicks: 1,
            },
            InputEvent::MouseUp {
                position,
                button,
                clicks: 1,
            },
        ] {
            self.engine.dispatch(event, &mut self.state);
        }

        self.settle();
    }

    /// Opens the panel and searches for a query.
    fn find(&mut self, query: &str) {
        self.run(Command::FindInProject);
        self.type_text(query);
    }

    /// The caret's line and column in the Code tab, from 1.
    fn caret(&self) -> (usize, usize) {
        let caret = self.state.editor.views().unwrap().code.caret;

        (caret.line, caret.column)
    }
}

#[test]
fn find_in_project_is_in_the_edit_menu_with_its_shortcut() {
    let shortcut = Command::FindInProject.shortcut().unwrap();

    assert_eq!(Command::FindInProject.category(), "Edit");
    assert_eq!(Command::FindInProject.label(), "Find in Project…");
    assert_eq!(shortcut.key, chassis::commands::FIND_KEY);
    assert!(
        shortcut
            .modifiers
            .contains(pushrod::input::Modifiers::SHIFT)
    );
}

#[test]
fn the_shortcut_opens_the_panel_below_the_editor_with_the_field_focused() {
    let mut f = Fixture::new();
    let root = f.state.ids.search.root;

    assert!(f.hidden(root));
    assert!(!f.pane_open());

    f.press(Command::FindInProject);

    assert!(f.panel_open());
    assert!(f.pane_open());
    assert_eq!(f.caption(), "SEARCH");
    assert_eq!(f.engine.widgets().focused(), Some(f.state.ids.search.field));
    assert_eq!(f.state.last_command, Some(Command::FindInProject));
}

#[test]
fn typing_searches_forms_resources_and_code() {
    let mut f = Fixture::new();

    f.find("contact");

    assert_eq!(f.state.search.query, "contact");
    assert_eq!(f.caption(), "SEARCH · 3 results");
    assert_eq!(
        f.rows(),
        [
            "FORMS · 1".to_string(),
            "  MainWindow ▸ Text 2  text: Contact name".to_string(),
            "RESOURCES · 1".to_string(),
            "  String NAME_LABEL: Contact name".to_string(),
            "CODE · 1".to_string(),
            format!("  {FILE}:5  let greeting = \"Hello, Contact\";"),
        ]
    );
}

#[test]
fn a_widget_result_opens_the_form_with_the_widget_selected() {
    let mut f = Fixture::new();

    f.state.editor.select(EditorTab::Code);
    f.find("okbutton");

    let row = f.row_of("name: OkButton");

    f.click_row(row);

    let widget = f.state.designer.form().unwrap().id(OK).unwrap();

    assert_eq!(f.state.editor.active(), EditorTab::Designer);
    assert_eq!(f.engine.widgets().design_selection(), [widget]);
    // The search stays open for the next result.
    assert!(f.panel_open());
}

#[test]
fn a_heading_row_leads_nowhere() {
    let mut f = Fixture::new();

    f.find("contact");
    f.click_row(0);

    assert!(f.engine.widgets().design_selection().is_empty());
    assert!(!search::go_to_row(&mut f.state, &mut f.engine, 99));
}

#[test]
fn a_string_result_opens_the_string_table_with_the_string_selected() {
    let mut f = Fixture::new();

    // A search in the string table that would hide it is cleared.
    f.state.strings.search = "nothing".to_string();
    f.find("contact name");

    let row = f.row_of("String NAME_LABEL");

    f.click_row(row);

    assert!(f.state.strings.open);
    assert!(f.state.strings.search.is_empty());
    assert_eq!(
        strings::selected_name(f.engine.widgets(), &f.state.ids.strings).as_deref(),
        Some(NAME_LABEL)
    );
}

#[test]
fn a_code_result_opens_the_code_tab_at_the_line() {
    let mut f = Fixture::new();

    f.find("hello");

    let row = f.row_of("CODE");

    f.click_row(row + 1);

    assert_eq!(f.state.editor.active(), EditorTab::Code);
    assert_eq!(f.caret(), (5, 21));
}

#[test]
fn unsaved_code_is_searched_as_the_code_tab_has_it() {
    let mut f = Fixture::new();

    f.state.editor.select(EditorTab::Code);
    chassis::code::view::switched(&mut f.state, &mut f.engine);
    f.settle();
    f.engine.widgets().set_focus(f.state.ids.code);
    f.type_text("// Sample note\n");

    f.find("sample note");

    assert_eq!(f.caption(), "SEARCH · 1 result");
    assert!(
        f.rows()[1].starts_with(&format!("  {FILE}:")),
        "{:?}",
        f.rows()
    );
}

#[test]
fn a_result_whose_source_is_gone_says_so() {
    let mut f = Fixture::new();
    let gone = Target::Form {
        form: "Missing".to_string(),
        object: None,
    };

    assert!(!search::go_to(&mut f.state, &mut f.engine, &gone));
    assert_eq!(
        f.state.message,
        "Missing is no longer in the project: search again"
    );

    let widget = Target::Form {
        form: "MainWindow".to_string(),
        object: Some(99),
    };

    assert!(!search::go_to(&mut f.state, &mut f.engine, &widget));

    let string = Target::Resource {
        kind: ResourceKind::Strings,
        name: "MISSING".to_string(),
    };

    assert!(!search::go_to(&mut f.state, &mut f.engine, &string));
}

#[test]
fn close_brings_the_output_back_and_collapses_the_pane_it_opened() {
    let mut f = Fixture::new();
    let close = f.state.ids.search.close;

    f.find("ok");
    assert!(f.pane_open());

    let origin = f.engine.widgets().absolute_origin(close);
    let position = point(origin.x + 8, origin.y + 8);

    for event in [
        InputEvent::MouseMove { position },
        InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
    ] {
        f.engine.dispatch(event, &mut f.state);
    }

    f.settle();

    assert!(!f.panel_open());
    assert!(!f.pane_open());

    // Opened over an open output panel, Close leaves the pane open.
    f.run(Command::ToggleOutput);
    assert!(f.pane_open());
    f.run(Command::FindInProject);
    search::close(&mut f.state, &mut f.engine);
    f.settle();

    assert!(!f.panel_open());
    assert!(f.pane_open());
}

#[test]
fn toggle_output_brings_the_output_back() {
    let mut f = Fixture::new();

    f.find("ok");
    f.run(Command::ToggleOutput);

    assert!(!f.pane_open());

    f.run(Command::ToggleOutput);

    assert!(f.pane_open());
    assert!(!f.panel_open());
}

#[test]
fn opening_again_searches_the_project_as_it_is_now() {
    let mut f = Fixture::new();

    f.find("contact");
    assert_eq!(f.caption(), "SEARCH · 3 results");

    let mut file = f.state.resources.clone().unwrap();

    file.resources
        .strings
        .add("CONTACT_TITLE", "Contact".to_string())
        .unwrap();
    f.state.resources = Some(file);
    f.run(Command::FindInProject);

    assert_eq!(f.caption(), "SEARCH · 4 results");
}

#[test]
fn find_in_project_needs_a_project() {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let state = app::build(&mut engine);

    assert!(!Command::FindInProject.applies(&state.context()));
}
