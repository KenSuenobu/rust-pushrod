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

//! Tests for keeping handlers in sync: what deleting a widget does to its handlers, the Orphaned
//! Handlers dialog, and that the project still saves, driven headless.

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::cli::{ProblemKind, check};
use chassis::code::handlers;
use chassis::code::orphans::{CHOOSE, NO_TARGETS, NONE};
use chassis::code::sync::{
    DELETE_CHOICE, KEEP_CHOICE, Removal, keep_message, orphans, remove_functions, targets,
};
use chassis::commands::Command;
use chassis::debug::event_breakpoints;
use chassis::editor_tabs::EditorTab;
use chassis::inspector::names;
use chassis::project::{Project, new_project, open_project, save_project};
use chassis_code_editor::CodeEditor;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::form::{FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_widgets::alert::Alert;
use pushrod_widgets::list_view::ListView;
use pushrod_widgets::text::Text;
use tempfile::TempDir;

/// The widgets on the form, as objects 1, 2, and so on: type and name.
const WIDGETS: [(&str, &str); 4] = [
    ("pushrod.button", "OkButton"),
    ("pushrod.button", "CancelButton"),
    ("pushrod.check_box", "Accept"),
    ("pushrod.group_box", "Details"),
];

/// The OK button's object.
const OK: u32 = 1;

/// The Cancel button's object.
const CANCEL: u32 = 2;

/// The check box's object.
const ACCEPT: u32 = 3;

/// The group box's object.
const DETAILS: u32 = 4;

/// The button in the group box.
const HELP: u32 = 5;

/// The cancel button of the alert.
const CANCEL_CHOICE: usize = 2;

/// The form's handler file.
const FILE: &str = "src/forms/main_window.rs";

/// The form's wiring.
const WIRING: &str = "src/generated/main_window_wiring.rs";

/// A handler file: two handlers of the OK button, one with docs and an attribute, one of the check
/// box, one of the button in the group box, and a helper.
const CODE: &str = "//! Handlers.

use crate::AppState;
use pushrod::engine::Ui;

/// Saves the contact.
#[inline]
pub fn on_ok_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    save(state);
}

pub fn on_ok_button_focus_gained(state: &mut AppState, ui: &mut Ui<'_, AppState>, focused: bool) {
    save(state);
}

pub fn on_accept_toggled(state: &mut AppState, ui: &mut Ui<'_, AppState>, checked: bool) {}

pub fn on_help_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {}

fn save(_state: &mut AppState) {}
";

/// The window with a project open.
struct Fixture {
    /// Keeps the project's folder.
    _dir: TempDir,
    /// The project's folder.
    root: PathBuf,
    /// The engine.
    engine: Engine<ChassisState>,
    /// The application state.
    state: ChassisState,
}

impl Fixture {
    /// Opens a project with [`WIDGETS`] on its first form, the given handler file, and a second
    /// form that has an `OkButton` too.
    fn new(code: &str) -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("sample-app");
        let mut project = new_project(&root, &app::registry()).unwrap();
        let mut file = project.resource_file().unwrap().clone();
        let widget = |type_name: &str, at: i32| {
            let mut widget = ObjectRecord::new(type_name);

            (widget.x, widget.y) = (20, at);
            (widget.width, widget.height) = (120, 36);

            let property = match type_name {
                "pushrod.group_box" => "title",
                _ => "text",
            };
            let text = FormValue::Text("Text".to_string());

            widget.properties.push(Property::named(property, text));

            widget
        };

        for (number, (type_name, name)) in (1u32..).zip(WIDGETS) {
            let at = 44 * number as i32;

            assert_eq!(file.add_object(Some(0), widget(type_name, at)), number);
            file.add_symbol(SymbolKind::Id, number, name);
        }

        let help = file.add_object(Some(DETAILS), widget("pushrod.button", 4));

        assert_eq!(help, HELP);
        file.add_symbol(SymbolKind::Id, help, "HelpButton");

        let mut panel = ObjectRecord::new("pushrod.panel");

        (panel.width, panel.height) = (200, 200);

        let panel = file.add_object(None, panel);
        let other = file.add_object(Some(panel), widget("pushrod.button", 4));

        file.add_symbol(SymbolKind::Id, other, "OkButton");
        file.add_form("OtherWindow", panel);
        save_project(&mut project, file, &app::registry()).unwrap();
        fs::write(root.join(FILE), code).unwrap();

        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());

        let mut fixture = Self {
            _dir: dir,
            root,
            engine,
            state,
        };

        fixture.settle();
        assert_eq!(fixture.state.message, "");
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

        self.engine.trigger_action(action);
        self.settle();
    }

    /// Selects widgets in the Designer.
    fn select(&mut self, objects: &[u32]) {
        let form = self.state.designer.form().unwrap();
        let ids: Vec<WidgetId> = objects.iter().map(|&o| form.id(o).unwrap()).collect();

        self.engine.widgets().set_design_selection(&ids);
        self.settle();
    }

    /// Clicks a point of a widget, given from its corner.
    fn click_at(&mut self, id: WidgetId, x: i32, y: i32) {
        let origin = self.engine.widgets().absolute_origin(id);
        let position = point(origin.x + x, origin.y + y);
        let (button, clicks) = (MouseButton::Left, 1);

        for event in [
            InputEvent::MouseDown {
                position,
                button,
                clicks,
            },
            InputEvent::MouseUp {
                position,
                button,
                clicks,
            },
        ] {
            self.engine.dispatch(event, &mut self.state);
        }

        self.settle();
    }

    /// Clicks the middle of a widget.
    fn click(&mut self, id: WidgetId) {
        let extent = self.engine.widgets().get(id).unwrap().get_size();

        self.click_at(id, extent.w as i32 / 2, extent.h as i32 / 2);
    }

    /// The open alert's title and message.
    fn alert(&mut self) -> Option<(String, String)> {
        let id = self.engine.widgets().top_modal()?;
        let parts = self.engine.widgets().get_as::<Alert>(id)?.typed_parts();

        Some((self.text(parts.title), self.text(parts.message)))
    }

    /// Answers the open alert.
    fn answer(&mut self, choice: usize) {
        let id = self.engine.widgets().top_modal().expect("an alert is open");
        let alert = self.engine.widgets().get_as::<Alert>(id).unwrap();
        let button = alert.typed_parts().buttons[choice];

        self.click(button);
        assert!(self.engine.widgets().top_modal().is_none());
    }

    /// Deletes widgets and answers the alert.
    fn delete(&mut self, objects: &[u32], choice: usize) {
        self.select(objects);
        self.run(Command::Delete);
        self.answer(choice);
    }

    /// What a text widget says.
    fn text(&mut self, id: WidgetId) -> String {
        let text = self.engine.widgets().get_as::<Text>(id).unwrap();

        text.get_text().to_string()
    }

    /// Whether a widget is enabled.
    fn enabled(&mut self, id: WidgetId) -> bool {
        self.engine.widgets().get(id).unwrap().is_enabled()
    }

    /// Clicks a row of one of the dialog's lists.
    fn pick(&mut self, list: WidgetId, row: usize) {
        let view = self.engine.widgets().get_as::<ListView>(list).unwrap();
        let height = view.get_row_height() as i32;

        self.click_at(list, 20, row as i32 * height + height / 2 + 1);

        let view = self.engine.widgets().get_as::<ListView>(list).unwrap();

        assert_eq!(view.selected_rows(), [row]);
    }

    /// The form's code in the editor.
    fn code(&mut self) -> String {
        let id = self.state.ids.code;

        self.engine
            .widgets()
            .get_as::<CodeEditor>(id)
            .unwrap()
            .text()
    }

    /// Whether the form still has an object.
    fn has(&self, object: u32) -> bool {
        self.state.designer.form().unwrap().id(object).is_some()
    }

    /// Saves, and checks that the project is sound but for orphaned handlers, which are returned.
    fn save(&mut self) -> Vec<String> {
        self.run(Command::Save);
        assert!(!self.state.status.modified, "{}", self.state.message);

        let project = Project::load(&self.root).unwrap();

        check(&project, &app::registry())
            .into_iter()
            .map(|problem| {
                assert_eq!(problem.kind, ProblemKind::Orphaned, "{problem}");
                problem.message.split('`').nth(1).unwrap().to_string()
            })
            .collect()
    }

    /// A file of the project.
    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.root.join(file)).unwrap()
    }
}

#[test]
fn a_widget_without_handlers_is_deleted_at_once() {
    let mut f = Fixture::new(CODE);

    f.select(&[CANCEL]);
    f.run(Command::Delete);
    assert!(f.engine.widgets().top_modal().is_none());
    assert!(!f.has(CANCEL));
    assert_eq!(f.code(), CODE);
}

#[test]
fn deleting_a_widget_asks_and_cancel_changes_nothing() {
    let mut f = Fixture::new(CODE);

    for command in [Command::Delete, Command::Cut] {
        f.select(&[OK]);
        f.run(command);

        let (title, message) = f.alert().unwrap();

        assert_eq!(title, "Keep the handlers of OkButton?");
        assert_eq!(message, keep_message(2));
        assert!(f.has(OK));
        f.answer(CANCEL_CHOICE);
        assert!(f.has(OK));
        assert!(f.state.clipboard.is_none());
        assert!(!f.state.can_undo && !f.state.status.modified);
        assert_eq!(f.code(), CODE);
    }

    // Return keeps the code.
    f.run(Command::Delete);
    f.engine.dispatch(
        InputEvent::KeyDown {
            key: Key::Return,
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        &mut f.state,
    );
    f.settle();
    assert!(!f.has(OK));
    assert_eq!(f.code(), CODE);
}

#[test]
fn kept_handlers_are_orphaned_unwired_and_editable() {
    let mut f = Fixture::new(CODE);
    let guards = |f: &mut Fixture| {
        let id = f.state.ids.code;

        f.engine
            .widgets()
            .get_as::<CodeEditor>(id)
            .unwrap()
            .guarded_ranges()
            .len()
    };
    let before = guards(&mut f);

    assert!(f.save().is_empty());
    assert!(f.read(WIRING).contains("on_ok_button_clicked"));
    f.delete(&[OK], KEEP_CHOICE);
    assert!(!f.has(OK));
    assert_eq!(f.code(), CODE);
    // The signature and closing brace of both are the developer's now.
    assert_eq!(guards(&mut f), before - 4);

    // The other form has an OkButton, but this form's IDs have none, so nothing is wired to it.
    assert_eq!(
        f.save(),
        ["on_ok_button_clicked", "on_ok_button_focus_gained"]
    );
    assert_eq!(f.read(FILE), CODE);
    assert!(!f.read(WIRING).contains("ok_button"));
    assert!(!f.read(WIRING).contains("OK_BUTTON"));

    // An undo brings the widget back, with its handlers.
    f.run(Command::Undo);
    assert!(f.has(OK));
    assert_eq!(guards(&mut f), before);
    assert!(f.save().is_empty());
    assert!(f.read(WIRING).contains("on_ok_button_clicked"));
}

#[test]
fn deleted_handlers_go_with_the_widget_in_one_undo_step() {
    let mut f = Fixture::new(CODE);

    f.delete(&[OK], DELETE_CHOICE);

    let after = f.code();

    assert!(!f.has(OK));
    assert!(!after.contains("on_ok_button") && !after.contains("Saves the contact"));
    assert!(!after.contains("inline"));
    assert!(after.contains("Ui;\n\npub fn on_accept_toggled"));
    assert!(f.save().is_empty());

    f.run(Command::Undo);
    assert!(f.has(OK));
    assert_eq!(f.code(), CODE);
    assert!(f.save().is_empty());
    assert!(f.read(WIRING).contains("on_ok_button_clicked"));

    f.run(Command::Redo);
    assert!(!f.has(OK));
    assert_eq!(f.code(), after);
}

#[test]
fn a_container_takes_the_handlers_of_the_widgets_inside_it() {
    let mut f = Fixture::new(CODE);

    f.select(&[DETAILS, ACCEPT]);
    f.run(Command::Cut);

    let (title, message) = f.alert().unwrap();

    assert_eq!(title, "Keep the handlers of 2 widgets?");
    assert_eq!(message, keep_message(2));
    f.answer(DELETE_CHOICE);
    assert!(!f.has(HELP) && !f.has(ACCEPT));
    assert_eq!(f.state.message, "Cut 2 widgets");
    assert!(f.state.clipboard.is_some());
    assert!(!f.code().contains("on_help_button") && !f.code().contains("on_accept"));
    assert!(f.save().is_empty());
}

#[test]
fn a_handler_other_code_uses_is_kept() {
    let code = CODE.replace("fn save(_state: &mut AppState) {}", "fn again(state: &mut AppState, ui: &mut Ui<'_, AppState>) {\n    on_ok_button_clicked(state, ui);\n}\n\nfn save(_state: &mut AppState) {}");
    let mut f = Fixture::new(&code);

    f.delete(&[OK], DELETE_CHOICE);
    assert!(!f.has(OK));
    assert!(f.code().contains("pub fn on_ok_button_clicked"));
    assert!(!f.code().contains("on_ok_button_focus_gained"));
    assert_eq!(
        f.state.message,
        "Kept on_ok_button_clicked: main_window.rs still uses it"
    );

    // Nor can the dialog take it away.
    f.run(Command::OrphanedHandlers);

    let (ids, before) = (f.state.ids.orphans, f.code());

    f.click(ids.delete);
    assert!(f.text(ids.message).contains("uses on_ok_button_clicked"));
    f.pick(ids.targets, 0);
    f.click(ids.reattach);
    assert!(f.text(ids.message).contains("uses on_ok_button_clicked"));
    assert_eq!(f.code(), before);
}

#[test]
fn code_that_still_uses_the_widget_is_named() {
    let code = CODE.replace(
        "    save(state);\n}\n\npub fn on_ok_button_focus",
        "    ui.focus(ids::main_window::CANCEL_BUTTON);\n}\n\npub fn on_ok_button_focus",
    );
    let mut f = Fixture::new(&code);

    f.select(&[CANCEL]);
    f.run(Command::Delete);
    assert_eq!(
        f.state.message,
        "Line 9 of main_window.rs still uses CANCEL_BUTTON"
    );
}

#[test]
fn code_with_syntax_errors_is_never_deleted() {
    let mut f = Fixture::new(CODE);

    handlers::open(&mut f.state, &mut f.engine, OK, "Clicked");
    f.settle();
    f.engine
        .dispatch(InputEvent::Text("foo((".to_string()), &mut f.state);
    f.settle();
    f.run(Command::SwitchTab);

    let code = f.code();

    assert!(code.contains("foo(("));
    f.delete(&[OK], DELETE_CHOICE);
    assert!(!f.has(OK));
    assert_eq!(f.code(), code);
    assert_eq!(
        f.state.message,
        "Kept the handlers: main_window.rs has syntax errors"
    );

    f.run(Command::OrphanedHandlers);
    assert!(f.engine.widgets().top_modal().is_none());
    assert_eq!(
        f.state.message,
        "Fix the syntax errors in main_window.rs first"
    );
}

#[test]
fn the_dialog_reattaches_an_orphan_to_an_event_that_fits() {
    let mut f = Fixture::new(CODE);
    let root = f.state.project.as_ref().unwrap().root().to_path_buf();

    f.delete(&[OK], KEEP_CHOICE);
    f.run(Command::OrphanedHandlers);

    let ids = f.state.ids.orphans;

    assert_eq!(f.engine.widgets().top_modal(), Some(ids.root));
    assert_eq!(f.text(ids.title), "Orphaned handlers of MainWindow");
    assert_eq!(
        f.state.orphans.handlers,
        ["on_ok_button_clicked", "on_ok_button_focus_gained"]
    );
    assert_eq!(f.text(ids.message), CHOOSE);
    assert!(f.enabled(ids.delete) && !f.enabled(ids.reattach));

    // Only events whose handler takes one `bool`, which keeps the name `focused`.
    f.pick(ids.handlers, 1);

    let events: Vec<&str> = f
        .state
        .orphans
        .targets
        .iter()
        .map(|t| t.event.as_str())
        .collect();

    assert!(events.contains(&"FocusGained") && events.contains(&"PointerExited"));
    assert!(!events.contains(&"Clicked") && !events.contains(&"KeyPressed"));

    // Not HelpButton's Clicked, which has a handler.
    f.pick(ids.handlers, 0);

    let targets = f.state.orphans.targets.clone();
    let row = targets
        .iter()
        .position(|t| t.widget == "CancelButton" && t.event == "Clicked")
        .unwrap();

    assert!(
        !targets
            .iter()
            .any(|t| t.object == HELP && t.event == "Clicked")
    );
    assert!(!targets.iter().any(|t| t.event == "Toggled"));
    f.pick(ids.targets, row);
    assert!(f.enabled(ids.reattach));

    // The handler has an event breakpoint, which goes where the handler goes.
    let set = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();

    f.state
        .settings
        .set_breakpoints(&root, set(&["on_ok_button_clicked"]));
    f.click(ids.reattach);
    assert_eq!(
        event_breakpoints::handlers(&f.state),
        ["on_cancel_button_clicked"]
    );

    let code = CODE.replace("on_ok_button_clicked", "on_cancel_button_clicked");

    assert_eq!(f.code(), code);
    assert_eq!(f.state.orphans.handlers, ["on_ok_button_focus_gained"]);
    assert!(!f.enabled(ids.reattach));
    f.click(ids.close);
    assert!(f.engine.widgets().top_modal().is_none());
    assert_eq!(f.save(), ["on_ok_button_focus_gained"]);
    assert!(
        f.read(WIRING)
            .contains("engine.on_click(id, on_cancel_button_clicked)")
    );

    f.run(Command::Undo);
    assert_eq!(f.code(), CODE);
    assert_eq!(
        event_breakpoints::handlers(&f.state),
        ["on_ok_button_clicked"]
    );
    f.run(Command::Redo);
    assert_eq!(f.code(), code);
    assert_eq!(
        event_breakpoints::handlers(&f.state),
        ["on_cancel_button_clicked"]
    );
}

#[test]
fn the_dialog_deletes_an_orphan_and_undo_restores_it() {
    let mut f = Fixture::new(CODE);

    f.delete(&[OK], KEEP_CHOICE);
    f.run(Command::OrphanedHandlers);

    let ids = f.state.ids.orphans;

    f.click(ids.delete);
    assert!(!f.code().contains("on_ok_button_clicked"));
    f.click(ids.delete);
    assert!(!f.code().contains("on_ok_button"));
    assert_eq!(f.text(ids.message), NONE);
    assert!(!f.enabled(ids.delete) && !f.enabled(ids.reattach));
    f.click(ids.close);

    for _ in 0..3 {
        f.run(Command::Undo);
    }

    assert!(f.has(OK));
    assert_eq!(f.code(), CODE);
}

#[test]
fn the_command_needs_a_form_and_works_in_the_code_tab() {
    let mut f = Fixture::new(CODE);

    assert_eq!(Command::OrphanedHandlers.category(), "Form");
    f.run(Command::SwitchTab);
    assert_eq!(f.state.editor.active(), EditorTab::Code);
    f.run(Command::OrphanedHandlers);

    let ids = f.state.ids.orphans;

    assert_eq!(f.engine.widgets().top_modal(), Some(ids.root));
    assert_eq!(f.text(ids.message), NONE);
}

#[test]
fn a_rename_updates_the_handlers_and_the_wiring() {
    let mut f = Fixture::new(CODE);
    let command = names::RenameWidget::new(&f.state, OK, "SaveButton").unwrap();

    f.engine.push_command(command, &mut f.state);
    f.settle();
    assert_eq!(f.code(), CODE.replace("on_ok_button", "on_save_button"));
    assert!(f.save().is_empty());

    let wiring = f.read(WIRING);

    assert!(wiring.contains("ids::main_window::SAVE_BUTTON"));
    assert!(wiring.contains("on_save_button_clicked") && !wiring.contains("on_ok_button"));
}

#[test]
fn a_new_handler_can_be_added_after_a_deletion() {
    let mut f = Fixture::new(CODE);

    f.delete(&[OK], DELETE_CHOICE);
    assert!(handlers::open(&mut f.state, &mut f.engine, CANCEL, "Clicked").is_some());
    f.settle();
    // The code changed since, so the deleted handlers come back at its end.
    f.run(Command::SwitchTab);
    f.run(Command::Undo);
    assert!(f.has(OK));

    let names: Vec<String> = f
        .state
        .code
        .buffer()
        .unwrap()
        .functions
        .iter()
        .map(|function| function.name.clone())
        .collect();

    assert_eq!(names.len(), 6, "{names:?}");
    assert_eq!(
        names[4..],
        ["on_ok_button_clicked", "on_ok_button_focus_gained"]
    );
    assert!(f.code().contains("/// Saves the contact.\n#[inline]\npub"));
    assert!(f.save().is_empty());
}

#[test]
fn only_functions_the_wiring_can_call_have_targets() {
    let f = Fixture::new(CODE);
    let file = f.state.resources.as_ref().unwrap();
    let form = file.form("MainWindow").unwrap();
    let uses = "use crate::AppState as State;\nuse pushrod::engine::Ui;\n";
    let fits = |signature: &str| {
        let code = format!("{uses}{signature} {{}}\n");

        assert_eq!(orphans(file, form, &code), ["on_gone_clicked"]);
        !targets(file, form, &code, "on_gone_clicked").is_empty()
    };

    for signature in [
        "pub fn on_gone_clicked(_: &mut State, _: &mut Ui<State>)",
        "pub fn on_gone_clicked(s: &mut State, ui: &mut pushrod::engine::Ui<'_, State>)",
        "pub fn on_gone_clicked(\n    s: &mut State,\n    ui: &mut Ui<'_, State>,\n    checked: bool,\n)",
    ] {
        assert!(fits(signature), "{signature}");
    }

    for signature in [
        "fn on_gone_clicked(s: &mut State, ui: &mut Ui<State>)",
        "pub fn on_gone_clicked()",
        "pub fn on_gone_clicked(s: &State, ui: &mut Ui<State>)",
        "pub fn on_gone_clicked(s: &mut State, ui: &mut Ui<State>, n: u8)",
        "pub fn on_gone_clicked(s: &mut State, ui: &mut Ui<State>) -> bool",
        "pub async fn on_gone_clicked(s: &mut State, ui: &mut Ui<State>)",
        "pub fn on_gone_clicked<T>(s: &mut State, ui: &mut Ui<State>)",
    ] {
        assert!(!fits(signature), "{signature}");
    }

    assert!(!NO_TARGETS.is_empty());
    // A helper is not a handler.
    assert!(orphans(file, form, "fn once() {}\nfn helper() {}\n").is_empty());
}

#[test]
fn a_function_goes_with_what_belongs_to_it() {
    let remove = |source: &str| remove_functions(source, &["f".to_string()]).0;

    for (source, left) in [
        ("fn f() {}\n", ""),
        ("//! Top.\n\nfn f() {}\n", "//! Top.\n"),
        ("// Top.\nfn f() {}\n", "// Top.\n"),
        (
            "fn a() {}\n\nfn f() {}\n\nfn b() {}\n",
            "fn a() {}\n\nfn b() {}\n",
        ),
        (
            "fn a() {}\n\n/// Doc.\n\n#[x]\n// Note.\nfn f() {}\n",
            "fn a() {}\n",
        ),
        (
            "fn a() {}\n\n// Section.\n\nfn f() {}\n",
            "fn a() {}\n\n// Section.\n",
        ),
        (
            "use a; // why\nfn f() {}\nfn b() {}\n",
            "use a; // why\nfn b() {}\n",
        ),
        ("fn a() {} fn f() {} fn b() {}", "fn a() {}  fn b() {}"),
        (
            "fn a() {}\r\n\r\nfn f() {}\r\n\r\nfn b() {}\r\n",
            "fn a() {}\r\n\r\nfn b() {}\r\n",
        ),
    ] {
        assert_eq!(remove(source), left, "{source:?}");
    }
}

#[test]
fn a_function_put_back_never_doubles_another() {
    let mut removal = Removal::new(vec!["f".to_string()]);
    let (left, used) = removal.take("fn a() {}\n\nfn f() {}\n");

    assert_eq!((left.as_str(), used), ("fn a() {}\n", None));
    assert_eq!(removal.put_back(&left), "fn a() {}\n\nfn f() {}\n");
    assert_eq!(removal.put_back("fn b() {}"), "fn b() {}\n\nfn f() {}\n");
    assert_eq!(removal.put_back("fn f() { b() }\n"), "fn f() { b() }\n");
}
