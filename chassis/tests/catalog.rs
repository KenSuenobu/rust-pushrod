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

//! Tests for the command catalog: every command by name with a schema and a description, and
//! running commands by name with JSON arguments in the window, driven headless: checking,
//! undo, what changed, readable errors with suggestions, and groups as one undo step.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use chassis::app::{self, ChassisState, OpenForm, WINDOW_H, WINDOW_W};
use chassis::commands::Command;
use chassis::commands::catalog::{
    ADD_RESOURCE, ADD_WIDGET, CREATE_FORM, Catalog, Change, CommandError, DELETE_WIDGET,
    MOVE_WIDGET, OPEN_FORM, Outcome, RENAME_WIDGET, SET_LAYOUT, SET_PROPERTY, SET_STRING, Step,
    name_of,
};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::event::EventTarget;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::size;
use serde_json::{Value, json};

/// The form the tests design.
const FORM: &str = "ContactDialog";

/// What a test asks the window to run.
enum Request {
    /// One command, by name, with its arguments.
    Run(String, Value),
    /// A group of commands, with the undo step's name.
    Group(String, Vec<Step>),
}

/// What the last request returned.
type Answer = Rc<RefCell<Option<Result<Vec<Outcome>, CommandError>>>>;

/// Builds the window, opens [`contact_file`]'s form, and has the window run [`Request`]s
/// through the catalog.
fn start() -> (Engine<ChassisState>, ChassisState, Answer) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);
    let answer: Answer = Rc::new(RefCell::new(None));
    let written = answer.clone();

    engine.on_custom::<Request, _>(move |state: &mut ChassisState, ui, _, request| {
        let catalog = Catalog::new();
        let result = match request {
            Request::Run(name, arguments) => catalog
                .run(state, ui, name, arguments)
                .map(|outcome| vec![outcome]),
            Request::Group(description, steps) => catalog.run_group(state, ui, description, steps),
        };

        *written.borrow_mut() = Some(result);
    });
    settle(&mut engine, &mut state);
    state.resources = Some(contact_file());
    app::set_open_form(
        &mut state,
        &mut engine,
        Some(OpenForm {
            name: FORM.into(),
            widgets: 2,
        }),
    );
    settle(&mut engine, &mut state);
    (engine, state, answer)
}

/// Draws and runs a few frames, so layout and callbacks are up to date.
fn settle(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), state);
    }
}

/// A resource file with one form: a 320 by 200 panel holding an empty panel (object 1, named
/// `Box1`) and an OK button (object 2, named `Button1`).
fn contact_file() -> FormFile {
    let mut file = FormFile::new();
    let mut dialog = ObjectRecord::new("pushrod.panel");

    dialog.width = 320;
    dialog.height = 200;

    let dialog = file.add_object(None, dialog);
    let mut inner = ObjectRecord::new("pushrod.panel");

    inner.x = 180;
    inner.y = 10;
    inner.width = 120;
    inner.height = 80;
    file.add_object(Some(dialog), inner);

    let mut button = ObjectRecord::new("pushrod.button");

    button.x = 200;
    button.y = 150;
    button.width = 90;
    button.height = 28;
    button
        .properties
        .push(Property::named("text", FormValue::Text("OK".into())));
    file.add_object(Some(dialog), button);
    file.add_symbol(SymbolKind::Id, 1, "Box1");
    file.add_symbol(SymbolKind::Id, 2, "Button1");
    file.add_form(FORM, dialog);
    file
}

/// Runs one command through the window.
fn run(
    engine: &mut Engine<ChassisState>,
    state: &mut ChassisState,
    answer: &Answer,
    name: &str,
    arguments: Value,
) -> Result<Outcome, CommandError> {
    engine.sender().post(
        EventTarget::ApplicationOnly,
        Request::Run(name.into(), arguments),
    );
    settle(engine, state);
    answer
        .borrow_mut()
        .take()
        .expect("the window ran the request")
        .map(|mut outcomes| outcomes.remove(0))
}

/// Runs a group of commands through the window.
fn run_group(
    engine: &mut Engine<ChassisState>,
    state: &mut ChassisState,
    answer: &Answer,
    steps: Vec<(&str, Value)>,
) -> Result<Vec<Outcome>, CommandError> {
    let steps = steps
        .into_iter()
        .map(|(command, arguments)| Step {
            command: command.into(),
            arguments,
        })
        .collect();

    engine.sender().post(
        EventTarget::ApplicationOnly,
        Request::Group("Add a field".into(), steps),
    );
    settle(engine, state);
    answer
        .borrow_mut()
        .take()
        .expect("the window ran the request")
}

/// Returns the object number of a widget's ID symbol.
fn object_named(state: &ChassisState, name: &str) -> Option<u32> {
    state
        .resources
        .as_ref()?
        .symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.name == name)
        .map(|s| s.id)
}

/// Returns a text property of an object in the resource file.
fn text_of(state: &ChassisState, object: u32, property: &str) -> Option<String> {
    state.resources.as_ref()?.objects[object as usize]
        .properties
        .iter()
        .find_map(|p| match p {
            Property::Named {
                name,
                value: FormValue::Text(text),
            } if name == property => Some(text.clone()),
            _ => None,
        })
}

#[test]
fn every_menu_command_is_in_the_catalog_with_a_name_schema_and_description() {
    let catalog = Catalog::new();

    for command in Command::ALL {
        let entry = catalog
            .entries()
            .iter()
            .find(|entry| entry.command() == Some(command))
            .unwrap_or_else(|| panic!("{command:?} is in the catalog"));

        assert_eq!(entry.name, name_of(command));
        assert!(
            !entry.description.is_empty(),
            "{command:?} has a description"
        );
        assert_eq!(entry.schema["type"], "object", "{command:?} has a schema");
    }

    let edits = [
        CREATE_FORM,
        OPEN_FORM,
        ADD_WIDGET,
        SET_PROPERTY,
        MOVE_WIDGET,
        DELETE_WIDGET,
        SET_LAYOUT,
        RENAME_WIDGET,
        ADD_RESOURCE,
        SET_STRING,
    ];

    for name in edits {
        let entry = catalog.entry(name).expect("the edit is in the catalog");

        assert!(!entry.description.is_empty());
        assert_eq!(entry.schema["type"], "object");
        assert_eq!(entry.command(), None);
    }

    let mut names: Vec<&str> = catalog.entries().iter().map(|e| e.name.as_str()).collect();

    assert_eq!(names.len(), Command::ALL.len() + edits.len());
    names.sort_unstable();
    names.dedup();
    assert_eq!(
        names.len(),
        Command::ALL.len() + edits.len(),
        "every name is unique"
    );
}

#[test]
fn menu_commands_are_named_from_their_menu() {
    assert_eq!(name_of(Command::Undo), "edit.undo");
    assert_eq!(name_of(Command::SelectAll), "edit.select_all");
    assert_eq!(name_of(Command::AlignLeft), "form.align_left");
    assert_eq!(name_of(Command::AddForm), "project.add_form");
    assert_eq!(name_of(Command::BackendSdl2), "run.backend_sdl2");
    assert_eq!(name_of(Command::About), "help.about");
}

#[test]
fn schemas_are_derived_from_the_argument_structs() {
    let catalog = Catalog::new();
    let add = &catalog.entry(ADD_WIDGET).unwrap().schema;
    let required: Vec<&str> = add["required"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();

    assert_eq!(required, ["type", "x", "y"]);
    assert!(add["properties"]["container"].is_object());
    assert!(add["properties"]["type"]["description"].is_string());
    assert_eq!(
        catalog.entry(SET_PROPERTY).unwrap().schema["required"],
        json!(["widget", "property", "value"])
    );

    let listed = catalog.to_json();

    assert_eq!(listed.as_array().unwrap().len(), catalog.entries().len());
    assert_eq!(listed[0]["name"], CREATE_FORM);
    assert!(listed[0]["input_schema"].is_object());
}

#[test]
fn add_widget_places_it_through_undo_and_reports_it() {
    let (mut engine, mut state, answer) = start();
    let outcome = run(
        &mut engine,
        &mut state,
        &answer,
        ADD_WIDGET,
        json!({ "type": "Button", "x": 16, "y": 24 }),
    )
    .unwrap();

    assert_eq!(outcome.command, ADD_WIDGET);
    assert_eq!(
        outcome.changes,
        [Change::WidgetAdded {
            form: FORM.into(),
            name: "Button2".into(),
            type_name: "pushrod.button".into(),
            object: 3,
            unknown: false,
        }]
    );

    let record = &state.resources.as_ref().unwrap().objects[3];

    assert_eq!((record.x, record.y), (16, 24));
    assert!(
        state.designer.form().unwrap().id(3).is_some(),
        "it is on the surface"
    );
    assert_eq!(
        engine.undo_stack().undo_description().as_deref(),
        Some("Add Button2")
    );

    // Undo, by name too, takes it back.
    let undone = run(&mut engine, &mut state, &answer, "edit.undo", Value::Null).unwrap();

    assert_eq!(undone.changes, [Change::Ran { undo_step: None }]);
    assert_eq!(object_named(&state, "Button2"), None);
    assert!(engine.undo_stack().can_redo());
}

#[test]
fn add_widget_takes_a_name_a_size_and_a_container() {
    let (mut engine, mut state, answer) = start();
    let outcome = run(
        &mut engine,
        &mut state,
        &answer,
        ADD_WIDGET,
        json!({
            "type": "pushrod.text_field",
            "x": 8,
            "y": 8,
            "width": 100,
            "height": 24,
            "name": "EmailField",
            "container": "Box1",
        }),
    )
    .unwrap();
    let Change::WidgetAdded { object, .. } = outcome.changes[0] else {
        panic!("a widget was added");
    };
    let record = &state.resources.as_ref().unwrap().objects[object as usize];

    assert_eq!(object_named(&state, "EmailField"), Some(object));
    assert_eq!(record.parent, 1, "it is inside Box1");
    assert_eq!((record.width, record.height), (100, 24));
}

#[test]
fn a_misspelled_widget_type_is_refused_with_a_suggestion() {
    let (mut engine, mut state, answer) = start();
    let undo_before = engine.undo_stack().undo_len();
    let error = run(
        &mut engine,
        &mut state,
        &answer,
        ADD_WIDGET,
        json!({ "type": "Buton", "x": 0, "y": 0 }),
    )
    .unwrap_err();

    assert_eq!(
        error.to_string(),
        "`Buton` is not a widget type; did you mean `Button`?"
    );
    assert_eq!(
        engine.undo_stack().undo_len(),
        undo_before,
        "nothing changed"
    );
}

#[test]
fn unknown_commands_widgets_forms_and_containers_are_refused_readably() {
    let (mut engine, mut state, answer) = start();
    let mut error = |name: &str, arguments: Value| {
        run(&mut engine, &mut state, &answer, name, arguments)
            .unwrap_err()
            .to_string()
    };

    assert_eq!(
        error("form.add_widgte", json!({})),
        "`form.add_widgte` is not a command; did you mean `form.add_widget`?"
    );
    assert_eq!(
        error(
            SET_PROPERTY,
            json!({ "widget": "Buton1", "property": "text", "value": "Save" })
        ),
        "`Buton1` is not a widget on the open form; did you mean `Button1`?"
    );
    assert_eq!(
        error(OPEN_FORM, json!({ "name": "ContactDialg" })),
        "`ContactDialg` is not a form; did you mean `ContactDialog`?"
    );
    assert_eq!(
        error(
            ADD_WIDGET,
            json!({ "type": "Label", "x": 0, "y": 0, "container": "Button1" })
        ),
        "`form.add_widget`: `Button1` is not a container, so it cannot hold widgets"
    );
    assert!(
        error(
            ADD_WIDGET,
            json!({ "type": "Label", "x": 0, "y": 0, "name": "Button1" })
        )
        .contains("Another widget on this form is named Button1")
    );
    assert_eq!(
        error("xyzzy", json!({})),
        "`xyzzy` is not a command",
        "no suggestion when nothing is near"
    );
}

#[test]
fn arguments_that_do_not_match_the_schema_are_refused() {
    let (mut engine, mut state, answer) = start();
    let missing = run(
        &mut engine,
        &mut state,
        &answer,
        ADD_WIDGET,
        json!({ "type": "Button", "x": 0 }),
    )
    .unwrap_err();
    let extra = run(
        &mut engine,
        &mut state,
        &answer,
        "edit.select_all",
        json!({ "all": true }),
    )
    .unwrap_err();

    assert!(matches!(missing, CommandError::BadArguments { .. }));
    assert!(
        missing.to_string().contains("missing field `y`"),
        "{missing}"
    );
    assert!(matches!(extra, CommandError::BadArguments { .. }));
    assert!(extra.to_string().contains("unknown field `all`"), "{extra}");
}

#[test]
fn set_property_reports_old_and_new_values_and_undoes() {
    let (mut engine, mut state, answer) = start();
    let outcome = run(
        &mut engine,
        &mut state,
        &answer,
        SET_PROPERTY,
        json!({ "widget": "Button1", "property": "text", "value": "Save" }),
    )
    .unwrap();

    assert_eq!(
        outcome.changes,
        [Change::PropertyChanged {
            widget: "Button1".into(),
            property: "text".into(),
            old: json!("OK"),
            new: json!("Save"),
            unknown: false,
        }]
    );
    assert_eq!(text_of(&state, 2, "text").as_deref(), Some("Save"));

    run(&mut engine, &mut state, &answer, "edit.undo", Value::Null).unwrap();
    assert_eq!(text_of(&state, 2, "text").as_deref(), Some("OK"));
}

#[test]
fn set_property_checks_the_property_and_its_kind() {
    let (mut engine, mut state, answer) = start();
    let unknown = run(
        &mut engine,
        &mut state,
        &answer,
        SET_PROPERTY,
        json!({ "widget": "Button1", "property": "txet", "value": "Save" }),
    )
    .unwrap_err();
    let wrong_kind = run(
        &mut engine,
        &mut state,
        &answer,
        SET_PROPERTY,
        json!({ "widget": "Button1", "property": "enabled", "value": "yes" }),
    )
    .unwrap_err();

    assert_eq!(
        unknown.to_string(),
        "`txet` is not a property of `Button1`; did you mean `text`?"
    );
    assert_eq!(
        wrong_kind.to_string(),
        "`widget.set_property`: `enabled` takes true or false, not \"yes\""
    );
}

#[test]
fn a_group_is_one_undo_step() {
    let (mut engine, mut state, answer) = start();
    let undo_before = engine.undo_stack().undo_len();
    let outcomes = run_group(
        &mut engine,
        &mut state,
        &answer,
        vec![
            (
                ADD_WIDGET,
                json!({ "type": "Button", "x": 16, "y": 16, "name": "SaveButton" }),
            ),
            (
                SET_PROPERTY,
                json!({ "widget": "SaveButton", "property": "text", "value": "Save" }),
            ),
        ],
    )
    .unwrap();

    assert_eq!(outcomes.len(), 2);
    assert_eq!(engine.undo_stack().undo_len(), undo_before + 1);
    assert_eq!(
        engine.undo_stack().undo_description().as_deref(),
        Some("Add a field")
    );

    let object = object_named(&state, "SaveButton").unwrap();

    assert_eq!(text_of(&state, object, "text").as_deref(), Some("Save"));

    // One undo takes both back.
    run(&mut engine, &mut state, &answer, "edit.undo", Value::Null).unwrap();
    assert_eq!(object_named(&state, "SaveButton"), None);
    assert_eq!(engine.undo_stack().undo_len(), undo_before);
}

#[test]
fn a_failed_group_takes_its_earlier_steps_back() {
    let (mut engine, mut state, answer) = start();
    let undo_before = engine.undo_stack().undo_len();
    let error = run_group(
        &mut engine,
        &mut state,
        &answer,
        vec![
            (
                ADD_WIDGET,
                json!({ "type": "Button", "x": 16, "y": 16, "name": "SaveButton" }),
            ),
            (
                SET_PROPERTY,
                json!({ "widget": "SaveButton", "property": "colour", "value": "#336699" }),
            ),
        ],
    )
    .unwrap_err();

    assert_eq!(
        error.to_string(),
        "step 2: `colour` is not a property of `SaveButton`; did you mean `color`?"
    );
    assert_eq!(object_named(&state, "SaveButton"), None);
    assert_eq!(
        engine.undo_stack().undo_len(),
        undo_before,
        "nothing recorded"
    );
}

#[test]
fn menu_commands_run_by_name_only_when_they_apply_and_are_not_grouped() {
    let (mut engine, mut state, answer) = start();
    let unavailable = run(&mut engine, &mut state, &answer, "edit.redo", Value::Null).unwrap_err();

    assert_eq!(
        unavailable.to_string(),
        "`edit.redo` cannot run now: its menu item is disabled"
    );

    let grid = state.designer.grid_visible();
    let ran = run(
        &mut engine,
        &mut state,
        &answer,
        "view.toggle_grid",
        json!({}),
    )
    .unwrap();

    assert_eq!(ran.changes, [Change::Ran { undo_step: None }]);
    assert_ne!(state.designer.grid_visible(), grid);

    let grouped = run_group(
        &mut engine,
        &mut state,
        &answer,
        vec![("edit.select_all", Value::Null)],
    )
    .unwrap_err();

    assert_eq!(
        grouped.to_string(),
        "step 1: `edit.select_all` cannot be part of a group: only edits and `form.open` can"
    );
}

#[test]
fn create_open_and_fill_a_form_by_name() {
    let (mut engine, mut state, answer) = start();
    let created = run(
        &mut engine,
        &mut state,
        &answer,
        CREATE_FORM,
        json!({ "name": "LoginDialog" }),
    )
    .unwrap();

    assert_eq!(
        created.changes,
        [Change::FormCreated {
            name: "LoginDialog".into()
        }]
    );
    assert!(
        state
            .resources
            .as_ref()
            .unwrap()
            .form("LoginDialog")
            .is_some()
    );

    let opened = run(
        &mut engine,
        &mut state,
        &answer,
        OPEN_FORM,
        json!({ "name": "LoginDialog" }),
    )
    .unwrap();

    assert_eq!(
        opened.changes,
        [Change::FormOpened {
            name: "LoginDialog".into()
        }]
    );
    assert_eq!(state.designer.form().unwrap().name(), "LoginDialog");

    let added = run(
        &mut engine,
        &mut state,
        &answer,
        ADD_WIDGET,
        json!({ "type": "Label", "x": 8, "y": 8 }),
    )
    .unwrap();

    assert!(matches!(
        &added.changes[0],
        Change::WidgetAdded { form, .. } if form == "LoginDialog"
    ));

    let taken = run(
        &mut engine,
        &mut state,
        &answer,
        CREATE_FORM,
        json!({ "name": "LoginDialog" }),
    )
    .unwrap_err();

    assert!(matches!(taken, CommandError::Refused { .. }), "{taken}");
}

#[test]
fn edits_need_a_project_and_a_form() {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);
    let answer: Answer = Rc::new(RefCell::new(None));
    let written = answer.clone();

    engine.on_custom::<Request, _>(move |state: &mut ChassisState, ui, _, request| {
        if let Request::Run(name, arguments) = request {
            *written.borrow_mut() = Some(
                Catalog::new()
                    .run(state, ui, name, arguments)
                    .map(|outcome| vec![outcome]),
            );
        }
    });
    settle(&mut engine, &mut state);

    let error = run(
        &mut engine,
        &mut state,
        &answer,
        ADD_WIDGET,
        json!({ "type": "Button", "x": 0, "y": 0 }),
    )
    .unwrap_err();

    assert_eq!(
        error.to_string(),
        "`form.add_widget` cannot run now: no project is open"
    );
}

#[test]
fn outcomes_serialize_to_json() {
    let outcome = Outcome {
        command: ADD_WIDGET.into(),
        changes: vec![Change::WidgetAdded {
            form: FORM.into(),
            name: "Button2".into(),
            type_name: "pushrod.button".into(),
            object: 3,
            unknown: false,
        }],
    };

    assert_eq!(
        serde_json::to_value(&outcome).unwrap(),
        json!({
            "command": "form.add_widget",
            "changes": [{
                "kind": "widget_added",
                "form": "ContactDialog",
                "name": "Button2",
                "type": "pushrod.button",
                "object": 3,
            }],
        })
    );
}

#[test]
fn set_property_takes_a_color_as_hex() {
    let (mut engine, mut state, answer) = start();
    let outcome = run(
        &mut engine,
        &mut state,
        &answer,
        SET_PROPERTY,
        json!({ "widget": "Button1", "property": "color", "value": "#336699" }),
    )
    .unwrap();
    let bad = run(
        &mut engine,
        &mut state,
        &answer,
        SET_PROPERTY,
        json!({ "widget": "Button1", "property": "color", "value": "blue" }),
    )
    .unwrap_err();

    assert!(matches!(
        &outcome.changes[0],
        Change::PropertyChanged { new, .. } if *new == json!("#336699")
    ));
    assert_eq!(
        bad.to_string(),
        "`widget.set_property`: `color` takes a color such as \"#336699\", not \"blue\""
    );
}

#[test]
fn widget_and_resource_edits_run_by_name_through_undo() {
    let (mut engine, mut state, answer) = start();
    let calls = [
        (
            MOVE_WIDGET,
            json!({ "widget": "Button1", "x": 4, "y": 6, "container": "Box1" }),
        ),
        (MOVE_WIDGET, json!({ "widget": "Box1", "index": 1 })),
        (DELETE_WIDGET, json!({ "widget": "Box1" })),
        (SET_LAYOUT, json!({ "widget": "Box1", "layout": "row" })),
        (SET_LAYOUT, json!({ "layout": "column" })),
        (
            RENAME_WIDGET,
            json!({ "widget": "Button1", "name": "OkButton" }),
        ),
        (ADD_RESOURCE, json!({ "kind": "strings", "name": "TITLE" })),
        (SET_STRING, json!({ "name": "TITLE", "text": "Contact" })),
    ];

    for (name, arguments) in calls {
        let before = state.resources.clone();
        let steps = engine.undo_stack().undo_len();
        let outcome = run(&mut engine, &mut state, &answer, name, arguments.clone())
            .unwrap_or_else(|error| panic!("{name} {arguments}: {error}"));

        assert_eq!(outcome.command, name);
        assert_ne!(state.resources, before, "{name} {arguments}");
        assert_eq!(engine.undo_stack().undo_len(), steps + 1, "{name}");

        run(&mut engine, &mut state, &answer, "edit.undo", Value::Null).unwrap();
        assert_eq!(state.resources, before, "{name} {arguments} is undone");
    }

    let moved = run(
        &mut engine,
        &mut state,
        &answer,
        MOVE_WIDGET,
        json!({ "widget": "Button1", "x": 4, "y": 6, "container": "Box1" }),
    )
    .unwrap();

    assert_eq!(
        moved.changes,
        [Change::WidgetMoved {
            widget: "Button1".into(),
            container: "Box1".into(),
            index: 0,
            x: 4,
            y: 6,
            width: 90,
            height: 28,
        }]
    );
    assert_eq!(
        state.resources.as_ref().unwrap().objects[2].parent,
        object_named(&state, "Box1").unwrap()
    );
}

#[test]
fn widget_and_resource_edits_are_refused_readably() {
    let (mut engine, mut state, answer) = start();
    let mut error = |name: &str, arguments: Value| {
        run(&mut engine, &mut state, &answer, name, arguments)
            .unwrap_err()
            .to_string()
    };

    assert_eq!(
        error(MOVE_WIDGET, json!({ "widget": "Box1" })),
        "`widget.move`: say what changes: `x`, `y`, `width`, `height`, `container`, or `index`"
    );
    assert_eq!(
        error(
            MOVE_WIDGET,
            json!({ "widget": "Box1", "container": "Button1" })
        ),
        "`widget.move`: `Button1` is not a container, so it cannot hold widgets"
    );
    assert_eq!(
        error(
            MOVE_WIDGET,
            json!({ "widget": "Box1", "container": "Box1" })
        ),
        "`widget.move`: `Box1` is inside `Box1`"
    );
    assert_eq!(
        error(MOVE_WIDGET, json!({ "widget": FORM, "x": 3 })),
        format!("`widget.move`: `{FORM}` is the form itself, which does not move")
    );
    assert_eq!(
        error(DELETE_WIDGET, json!({ "widget": "Buton1" })),
        "`Buton1` is not a widget on the open form; did you mean `Button1`?"
    );
    assert_eq!(
        error(SET_LAYOUT, json!({ "widget": "Button1", "layout": "row" })),
        "`widget.set_layout`: `Button1` is not a container, so it cannot have a layout"
    );
    assert!(error(SET_LAYOUT, json!({ "layout": "grid" })).starts_with("`widget.set_layout`: "));
    assert!(
        error(
            ADD_RESOURCE,
            json!({ "kind": "strings", "name": "two words" })
        )
        .starts_with("`resource.add`: ")
    );
}
