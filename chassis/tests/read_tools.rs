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

//! Tests for the assistant's read tools, driven headless on a sample project: every tool returns
//! compact JSON, a form is read whole or by subtree, every registered widget type is described,
//! and no read tool changes anything.

use std::fs;
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::assistant::tools_read::{self, DEFAULT_DEPTH};
use chassis::build::errors::{CompileError, ErrorEntry};
use chassis::project::{new_project, open_project, save_project};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FileResource, FormValue, IconResource, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::size;
use serde_json::{Value, json};
use tempfile::TempDir;

/// The form's handler file.
const FILE: &str = "src/forms/main_window.rs";

/// The handler of the OK button's click.
const CODE: &str = "pub fn on_ok_button_clicked() {}\n";

/// Every read tool, with arguments that suit the sample project.
const CALLS: [(&str, &str); 11] = [
    ("project_info", "null"),
    ("list_forms", "null"),
    ("get_form", "{}"),
    ("list_widget_types", "null"),
    ("describe_widget_type", r#"{"type":"button"}"#),
    ("get_selection", "null"),
    ("list_resources", "{}"),
    ("get_resource", r#"{"kind":"strings","id":1}"#),
    ("get_resource", r#"{"kind":"files","id":1}"#),
    ("get_resource", r#"{"kind":"icons","id":1}"#),
    ("get_build_errors", "null"),
];

/// The window with the sample project open.
struct Fixture {
    /// Keeps the project's folder.
    _dir: TempDir,
    /// The engine.
    engine: Engine<ChassisState>,
    /// The application state.
    state: ChassisState,
}

impl Fixture {
    /// Opens a project whose form `MainWindow` holds a panel `Box` with a `Label`, and an
    /// `OkButton` whose click has a handler; it has a string, an image, an icon, a file, and one
    /// build error.
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("sample-app");
        let mut project = new_project(&root, &app::registry()).unwrap();
        let mut file = project.resource_file().unwrap().clone();
        let widgets = [
            ("pushrod.panel", "Box", 0, None),
            ("pushrod.text", "Greeting", 1, Some("Hello")),
            ("pushrod.button", "OkButton", 0, Some("OK")),
        ];

        for (number, (type_name, name, parent, text)) in (1u32..).zip(widgets) {
            let mut widget = ObjectRecord::new(type_name);

            (widget.x, widget.y) = (10, 20 * number as i32);
            (widget.width, widget.height) = (120, 36);

            if let Some(text) = text {
                widget
                    .properties
                    .push(Property::named("text", FormValue::Text(text.into())));
            }

            assert_eq!(file.add_object(Some(parent), widget), number);
            file.add_symbol(SymbolKind::Id, number, name);
        }

        let hello = file
            .resources
            .strings
            .add("HELLO", "Hello".to_string())
            .unwrap();
        let logo = file
            .resources
            .images
            .add("LOGO", vec![0x89, b'P', b'N', b'G', 1, 2])
            .unwrap();

        file.resources
            .icons
            .add("SAVE", IconResource::new(logo, None, None, "Save".into()))
            .unwrap();
        file.resources
            .files
            .add(
                "NOTES",
                FileResource::new("text/plain".into(), b"Remember the milk".to_vec()),
            )
            .unwrap();
        assert_eq!(hello, 1);

        save_project(&mut project, file, &app::registry()).unwrap();
        fs::write(root.join(FILE), CODE).unwrap();

        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());
        state.build.errors.push(ErrorEntry {
            error: CompileError {
                file: FILE.into(),
                line: 1,
                column: 5,
                code: Some("E0425".into()),
                message: "cannot find value `total` in this scope".into(),
            },
            form: Some(1),
            handler: Some("on_ok_button_clicked".into()),
        });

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

    /// Runs a read tool.
    fn call(&mut self, name: &str, arguments: Value) -> Result<Value, String> {
        tools_read::run(&self.state, self.engine.widgets(), name, &arguments)
            .unwrap_or_else(|| panic!("`{name}` is not a read tool"))
    }

    /// Runs a read tool that must succeed.
    fn ok(&mut self, name: &str, arguments: Value) -> Value {
        self.call(name, arguments)
            .unwrap_or_else(|error| panic!("{name}: {error}"))
    }
}

/// Returns a node's children's names.
fn child_names(node: &Value) -> Vec<&str> {
    node["children"]
        .as_array()
        .map(|children| children.iter().filter_map(|c| c["name"].as_str()).collect())
        .unwrap_or_default()
}

#[test]
fn every_tool_returns_compact_json_for_the_sample_project() {
    let mut f = Fixture::new();

    for (name, arguments) in CALLS {
        let arguments: Value = serde_json::from_str(arguments).unwrap();
        let result = f.ok(name, arguments);
        let text = result.to_string();

        assert!(!text.contains('\n'), "{name}: {text}");
        assert!(serde_json::from_str::<Value>(&text).is_ok(), "{name}");
    }

    let names: Vec<_> = tools_read::tools().iter().map(|tool| tool.name).collect();

    for (name, _) in CALLS {
        assert!(names.contains(&name), "{name} is not advertised");
    }
}

#[test]
fn the_project_and_its_forms_are_listed() {
    let mut f = Fixture::new();
    let info = f.ok("project_info", Value::Null);
    let forms = f.ok("list_forms", Value::Null);

    assert_eq!(info["name"], "sample-app");
    assert_eq!(info["forms"], 1);
    assert_eq!(info["resources"]["strings"], 1);
    assert_eq!(forms[0]["name"], "MainWindow");
    assert_eq!(forms[0]["widgets"], 4);
    assert_eq!(forms[0]["open"], true);
}

#[test]
fn a_form_is_a_tree_of_what_differs_from_a_new_widget() {
    let mut f = Fixture::new();
    let form = f.ok("get_form", json!({}));

    assert_eq!(form["form"], "MainWindow");
    assert_eq!(form["name"], "MainWindow");
    assert_eq!(child_names(&form), ["Box", "OkButton"]);

    let button = &form["children"][1];

    assert_eq!(button["type"], "pushrod.button");
    assert_eq!(button["width"], 120);
    assert_eq!(button["properties"]["text"], "OK");
    assert_eq!(
        button["events"],
        json!([{ "event": "Clicked", "handler": "on_ok_button_clicked" }])
    );
    assert!(form["children"][0].get("events").is_none());
}

#[test]
fn a_large_form_is_read_by_subtree() {
    let mut f = Fixture::new();
    let shallow = f.ok("get_form", json!({ "depth": 0 }));

    assert_eq!(shallow["truncated"], true);
    assert_eq!(shallow["child_count"], 2);
    assert!(shallow.get("children").is_none());

    let one = f.ok("get_form", json!({ "depth": 1 }));

    assert_eq!(child_names(&one["children"][0]), Vec::<&str>::new());
    assert_eq!(one["children"][0]["truncated"], true);
    assert_eq!(one["children"][0]["child_count"], 1);

    let subtree = f.ok("get_form", json!({ "root": "Box" }));

    assert_eq!(subtree["name"], "Box");
    assert_eq!(child_names(&subtree), ["Greeting"]);
    assert_eq!(DEFAULT_DEPTH, 3);
    assert!(f.call("get_form", json!({ "root": "Nonesuch" })).is_err());
    assert!(f.call("get_form", json!({ "form": "Other" })).is_err());
}

#[test]
fn every_registered_type_is_listed_and_described() {
    let mut f = Fixture::new();
    let mut registered = app::registry();

    pushrod_extra_widgets::register(&mut registered);
    let sections = f.ok("list_widget_types", Value::Null);
    let listed: Vec<&str> = sections
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|section| section["types"].as_array().unwrap())
        .filter_map(|entry| entry["type"].as_str())
        .collect();

    assert!(
        listed.contains(&"extra.canvas_view"),
        "extra widgets are listed"
    );

    for type_name in registered.names() {
        assert!(listed.contains(&type_name), "{type_name} is not listed");

        let described = f.ok("describe_widget_type", json!({ "type": type_name }));

        assert_eq!(described["type"], type_name);
        assert!(described["properties"].is_array(), "{type_name}");
        assert!(described["events"].is_array(), "{type_name}");
    }

    let button = f.ok("describe_widget_type", json!({ "type": "Button" }));
    let properties = button["properties"].as_array().unwrap();

    assert!(
        properties
            .iter()
            .any(|p| p["name"] == "text" && p["kind"] == "text")
    );
    assert!(
        button["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["name"] == "Clicked")
    );
    assert_eq!(button["container"], false);
    assert!(
        f.call("describe_widget_type", json!({ "type": "Nonesuch" }))
            .is_err()
    );
}

#[test]
fn the_selection_is_read() {
    let mut f = Fixture::new();

    assert_eq!(f.ok("get_selection", Value::Null)["widgets"], json!([]));

    let id = f.state.designer.form().unwrap().id(3).unwrap();

    assert!(f.engine.widgets().set_design_selection(&[id]));
    f.settle();

    let selection = f.ok("get_selection", Value::Null);

    assert_eq!(selection["form"], "MainWindow");
    assert_eq!(
        selection["widgets"],
        json!([{ "name": "OkButton", "type": "pushrod.button" }])
    );
    assert_eq!(selection["bounds"]["width"], 120);
}

#[test]
fn resources_are_listed_and_read_by_id() {
    let mut f = Fixture::new();
    let all = f.ok("list_resources", json!({}));
    let icons = f.ok("list_resources", json!({ "kind": "icons" }));

    assert_eq!(all.as_array().unwrap().len(), 4);
    assert_eq!(icons, json!([{ "kind": "icons", "id": 1, "name": "SAVE" }]));

    let string = f.ok("get_resource", json!({ "kind": "strings", "id": 1 }));
    let image = f.ok("get_resource", json!({ "kind": "images", "id": 1 }));
    let icon = f.ok("get_resource", json!({ "kind": "icons", "id": 1 }));
    let file = f.ok("get_resource", json!({ "kind": "files", "id": 1 }));

    assert_eq!(string["value"], "Hello");
    assert_eq!(image["format"], "png");
    assert_eq!(icon["image"]["name"], "LOGO");
    assert_eq!(icon["caption"], "Save");
    assert_eq!(file["text"], "Remember the milk");
    assert!(
        f.call("get_resource", json!({ "kind": "strings", "id": 9 }))
            .is_err()
    );
    assert!(
        f.call("get_resource", json!({ "kind": "strings" }))
            .is_err()
    );
}

#[test]
fn build_errors_name_their_form_and_handler() {
    let mut f = Fixture::new();
    let errors = f.ok("get_build_errors", Value::Null);

    assert_eq!(errors[0]["code"], "E0425");
    assert_eq!(errors[0]["line"], 1);
    assert_eq!(errors[0]["form"], "MainWindow");
    assert_eq!(errors[0]["handler"], "on_ok_button_clicked");
}

#[test]
fn bad_arguments_are_refused_with_a_message() {
    let mut f = Fixture::new();

    assert!(f.call("list_forms", json!({ "extra": 1 })).is_err());
    assert!(f.call("get_form", json!({ "depth": "deep" })).is_err());
    assert!(
        tools_read::run(
            &f.state,
            f.engine.widgets(),
            "form.add_widget",
            &Value::Null
        )
        .is_none()
    );
}

#[test]
fn no_read_tool_changes_anything() {
    let mut f = Fixture::new();
    let file = f.state.resources.clone();
    let (can_undo, can_redo) = (f.state.can_undo, f.state.can_redo);

    for (name, arguments) in CALLS {
        f.ok(name, serde_json::from_str(arguments).unwrap());
    }

    f.ok("get_form", json!({ "root": "Box", "depth": 1 }));
    f.settle();

    assert_eq!(f.state.resources, file);
    assert_eq!((f.state.can_undo, f.state.can_redo), (can_undo, can_redo));
    assert!(!f.state.status.modified);
}

#[test]
fn mcp_resources_offer_the_same_data() {
    let mut f = Fixture::new();
    let listed = tools_read::resources(&f.state);
    let uris: Vec<&str> = listed.iter().map(|(uri, ..)| uri.as_str()).collect();

    for uri in [
        "chassis://project",
        "chassis://forms",
        "chassis://form/MainWindow",
        "chassis://widget-types",
        "chassis://widget-type/pushrod.button",
        "chassis://selection",
        "chassis://resources/strings",
        "chassis://build-errors",
    ] {
        assert!(uris.contains(&uri), "{uri} is not listed");

        let read = f.ok("resources/read", json!({ "uri": uri }));

        assert!(!read.is_null(), "{uri}");
    }

    let form = f.ok(
        "resources/read",
        json!({ "uri": "chassis://form/MainWindow" }),
    );

    assert_eq!(form, f.ok("get_form", json!({ "form": "MainWindow" })));
    assert_eq!(
        f.ok("resources/list", Value::Null)
            .as_array()
            .unwrap()
            .len(),
        listed.len()
    );
    assert!(
        f.call("resources/read", json!({ "uri": "chassis://nothing" }))
            .is_err()
    );
    assert!(
        f.call("resources/read", json!({ "uri": "file:///etc/passwd" }))
            .is_err()
    );
}
