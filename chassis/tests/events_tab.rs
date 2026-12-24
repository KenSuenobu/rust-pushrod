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

//! Tests for the inspector's Events tab: every event listed with its handler or `add...`, the
//! count on the tab, and a click on a row, driven headless.

use std::fs;
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::code::handlers::{self, Opened};
use chassis::commands::Command;
use chassis::editor_tabs::EditorTab;
use chassis::inspector::InspectorTab;
use chassis::inspector::events;
use chassis::project::{new_project, open_project, save_project};
use chassis_code_editor::CodeEditor;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod_widgets::button::Button;
use pushrod_widgets::list_view::{DEFAULT_ROW_HEIGHT, ListModel, ListView, VecModel};
use pushrod_widgets::tab_view::TabView;
use tempfile::TempDir;

/// The application state the stubs name.
#[derive(Debug, Default)]
pub struct AppState {}

/// The widgets on the form, as objects 1, 2, and so on: type and name.
const WIDGETS: [(&str, &str); 2] = [
    ("pushrod.button", "OkButton"),
    ("pushrod.button", "CancelButton"),
];

/// The OK button's object.
const OK: u32 = 1;

/// The form's handler file.
const FILE: &str = "src/forms/main_window.rs";

/// The window with a project open.
struct Fixture {
    /// Keeps the project's folder.
    _dir: TempDir,
    /// The engine.
    engine: Engine<ChassisState>,
    /// The application state.
    state: ChassisState,
}

impl Fixture {
    /// Opens a project with [`WIDGETS`] on its form, and its handler file as Chassis made it.
    fn new() -> Self {
        Self::with_code(None)
    }

    /// Opens the project with the given handler file.
    fn with_code(code: Option<&str>) -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("sample-app");
        let mut project = new_project(&root, &app::registry()).unwrap();
        let mut file = project.resource_file().unwrap().clone();

        for (number, (type_name, name)) in (1u32..).zip(WIDGETS) {
            let mut widget = ObjectRecord::new(type_name);

            (widget.x, widget.y) = (20, 44 * number as i32);
            (widget.width, widget.height) = (120, 36);

            if type_name == "pushrod.button" || type_name == "pushrod.check_box" {
                let text = FormValue::Text(name.to_string());

                widget.properties.push(Property::named("text", text));
            }

            assert_eq!(file.add_object(Some(0), widget), number);

            if !name.is_empty() {
                file.add_symbol(SymbolKind::Id, number, name);
            }
        }

        save_project(&mut project, file, &app::registry()).unwrap();

        if let Some(code) = code {
            fs::write(root.join(FILE), code).unwrap();
        }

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

    /// Opens the handler of a widget's event.
    fn open(&mut self, object: u32, event: &str) -> Option<Opened> {
        let opened = handlers::open(&mut self.state, &mut self.engine, object, event);

        self.settle();
        opened
    }

    /// Selects one widget on the surface.
    fn select(&mut self, object: u32) {
        let id = self.state.designer.form().unwrap().id(object).unwrap();

        assert!(self.engine.widgets().set_design_selection(&[id]));
        self.settle();
    }

    /// The Events tab's label.
    fn label(&mut self) -> String {
        let view = self
            .engine
            .widgets()
            .get_as::<TabView>(self.state.ids.inspector.tabs);
        let tab = view.unwrap().tabs()[InspectorTab::Events.index()];

        self.engine
            .widgets()
            .get_as::<Button>(tab)
            .unwrap()
            .get_text()
            .to_string()
    }

    /// The rows of the event list.
    fn rows(&mut self) -> Vec<String> {
        let list = self
            .engine
            .widgets()
            .get_as::<ListView>(self.state.ids.inspector.event_list);
        let model = list.unwrap().model::<VecModel>().unwrap();

        (0..model.len()).map(|i| model.item(i)).collect()
    }

    /// Clicks a point.
    fn click(&mut self, position: Point) {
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

    /// Shows the Events page, as a click on its tab does.
    fn show_events(&mut self) {
        let view = self
            .engine
            .widgets()
            .get_as::<TabView>(self.state.ids.inspector.tabs);
        let tab = view.unwrap().tabs()[InspectorTab::Events.index()];
        let origin = self.engine.widgets().absolute_origin(tab);
        let extent = self.engine.widgets().get(tab).unwrap().get_size();

        self.click(point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        ));
    }

    /// Clicks a row of the event list with the mouse.
    fn click_row(&mut self, row: usize) {
        let id = self.state.ids.inspector.event_list;
        let origin = self.engine.widgets().absolute_origin(id);
        let y = row as u32 * DEFAULT_ROW_HEIGHT + DEFAULT_ROW_HEIGHT / 2;

        self.click(point(origin.x + 20, origin.y + y as i32));
    }

    /// The code in the editor.
    fn code(&mut self) -> String {
        let id = self.state.ids.code;

        self.engine
            .widgets()
            .get_as_mut::<CodeEditor>(id)
            .unwrap()
            .text()
    }
}

#[test]
fn every_event_is_listed_with_add_when_it_has_no_code() {
    let mut f = Fixture::new();

    f.select(OK);

    let rows = f.rows();
    let events = app::registry().all_events("pushrod.button").unwrap();

    assert_eq!(rows.len(), events.len());
    assert!(rows.iter().all(|row| row.ends_with(events::ADD)));
    assert!(rows[0].contains(events[0].name));
    assert_eq!(f.label(), "Events");
}

#[test]
fn every_row_is_visible_without_scrolling() {
    let mut f = Fixture::new();

    f.select(OK);
    f.show_events();

    let rows = f.rows().len();
    let list = f
        .engine
        .widgets()
        .get_as::<ListView>(f.state.ids.inspector.event_list)
        .unwrap();

    assert!(rows > 1);
    assert!(list.visible_rows() >= rows, "{}", list.visible_rows());
}

#[test]
fn a_handler_shows_its_name_and_a_dot_and_the_count_follows() {
    let mut f = Fixture::new();

    // The other button has none.
    f.select(OK + 1);
    assert_eq!(f.label(), "Events");

    f.select(OK);
    assert_eq!(
        f.open(OK, "Clicked"),
        Some(Opened::Created("on_ok_button_clicked".into()))
    );

    // The caret is in the handler, so its widget is still the inspector's target.
    let rows = f.rows();
    let clicked = rows.iter().find(|row| row.contains("Clicked")).unwrap();

    assert_eq!(
        clicked,
        &format!("{}  Clicked   on_ok_button_clicked", events::DOT)
    );
    assert_eq!(
        rows.iter()
            .filter(|row| row.starts_with(events::DOT))
            .count(),
        1
    );
    assert_eq!(f.label(), "Events (1)");

    // Undoing the stub takes the count away again.
    f.engine
        .trigger_action(f.state.action(Command::Undo).unwrap());
    f.settle();
    assert_eq!(f.label(), "Events");
    assert!(f.rows().iter().all(|row| row.ends_with(events::ADD)));
}

#[test]
fn a_click_on_a_row_opens_or_adds_its_handler() {
    let mut f = Fixture::new();

    f.select(OK);
    f.show_events();

    let row = f
        .rows()
        .iter()
        .position(|row| row.contains("Clicked"))
        .unwrap();

    // An event with no code offers its common actions first; OK keeps "Write the code myself".
    f.click_row(row);

    let dialog = f.state.ids.action_dialog;

    assert_eq!(f.engine.widgets().top_modal(), Some(dialog.root));

    let ok = f.engine.widgets().absolute_origin(dialog.ok);
    let extent = f.engine.widgets().get(dialog.ok).unwrap().get_size();

    f.click(point(
        ok.x + extent.w as i32 / 2,
        ok.y + extent.h as i32 / 2,
    ));
    assert_eq!(f.state.editor.active(), EditorTab::Code);
    assert!(f.code().contains("pub fn on_ok_button_clicked("));
    assert_eq!(f.label(), "Events (1)");

    // A handler with code of its own opens at once.
    // Typed with the caret in the handler's body, where opening it left it.
    f.engine
        .dispatch(InputEvent::Text("println!(\"ok\");".into()), &mut f.state);
    f.settle();
    assert!(f.code().contains("println!(\"ok\");"));
    f.click_row(row);
    assert_eq!(f.engine.widgets().top_modal(), None);
    assert_eq!(f.state.editor.active(), EditorTab::Code);
}

#[test]
fn rows_of_a_shared_registration_method_show_the_same_handler() {
    let registry = app::registry();
    let mut file = FormFile::new();
    let mut widget = ObjectRecord::new("pushrod.button");

    widget.width = 10;
    let panel = file.add_object(None, ObjectRecord::new("pushrod.panel"));
    let id = file.add_object(Some(panel), widget);

    file.add_symbol(SymbolKind::Id, id, "OkButton");

    let known = |name: &str| name == "on_ok_button_focus_gained";
    let rows = events::rows(&file, &registry, id, known);
    let lost = rows.iter().find(|row| row.event == "FocusLost").unwrap();

    assert!(lost.has_code);
    assert_eq!(lost.handler, "on_ok_button_focus_gained");
    assert_eq!(events::count(&rows), 2);
    assert_eq!(events::label(2), "Events (2)");
    assert_eq!(events::label(0), "Events");

    // A widget with no name has no handler names.
    assert!(events::rows(&file, &registry, panel, |_| false).is_empty());
}
