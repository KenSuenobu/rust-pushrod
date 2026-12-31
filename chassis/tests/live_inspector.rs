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

//! Tests for the live inspector: the Live tab, picking, live edits and **Apply to form**, and the
//! event log, driven headless against a stand-in for the devtools agent that speaks its protocol
//! over TCP.

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chassis::app::{self, ChassisState, OpenForm, WINDOW_H, WINDOW_W};
use chassis::build::{BuildEvent, Outcome, Phase};
use chassis::commands::Command;
use chassis::designer::layouts::{self, LayoutKind};
use chassis::live::inspector::MARK;
use chassis::live::protocol::Target;
use chassis::project::{new_project, open_project};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::event::EventTarget;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::log_view::LogView;
use pushrod_extra_widgets::property_grid::{GridProperty, PropertyGrid};
use pushrod_extra_widgets::tree_view::TreeView;
use pushrod_widgets::list_view::{ListModel, ListView, VecModel};
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use serde_json::{Value, json};
use tempfile::TempDir;

/// The longest an answer of the stand-in agent may take before a test fails.
const PATIENCE: Duration = Duration::from_secs(20);

/// The process ID the stand-in application has.
const PID: u32 = 4120;

/// The form the tests design.
const FORM: &str = "ContactDialog";

/// The running OK button's widget ID.
const OK: u32 = 7;

/// The running Cancel button's widget ID, inside a Row layout on the form.
const CANCEL: u32 = 9;

/// The OK button's object in the form file.
const OK_OBJECT: u32 = 1;

/// One widget of the stand-in application.
struct Fake {
    /// The widget it is in; `None` for the root.
    parent: Option<u32>,
    /// Its Rust type.
    type_name: &'static str,
    /// Its name.
    name: Option<&'static str>,
    /// Its properties: kind and value, by name.
    properties: BTreeMap<&'static str, (&'static str, Value)>,
}

/// The stand-in application.
#[derive(Default)]
struct Running {
    /// Its widgets.
    widgets: BTreeMap<u32, Fake>,
    /// The methods asked for, with their parameters.
    asked: Vec<(String, Value)>,
    /// `true` for a Pushrod from before `pick` and the repaint overlay.
    old: bool,
    /// The number of the last frame reported by `stats`.
    frames: u64,
    /// The connection, for the lines the agent sends by itself.
    connection: Option<TcpStream>,
}

impl Running {
    /// Answers one request as the agent does.
    fn answer(&mut self, method: &str, params: &Value) -> Result<Value, (&'static str, String)> {
        self.asked.push((method.to_string(), params.clone()));

        let id = params["widget"].as_u64().map(|id| id as u32);
        let unknown = || ("unknown_widget", "no such widget".to_string());

        match method {
            "hello" if params["token"] == json!("secret") => {
                Ok(json!({ "protocol": 1, "pid": PID, "windows": [1] }))
            }
            "hello" => Err(("unauthorized", "wrong token".into())),
            "tree" => {
                let widgets: Vec<Value> = self
                    .widgets
                    .iter()
                    .map(|(id, widget)| {
                        let children: Vec<u32> = self
                            .widgets
                            .iter()
                            .filter(|(_, other)| other.parent == Some(*id))
                            .map(|(id, _)| *id)
                            .collect();

                        json!({
                            "id": id, "parent": widget.parent, "children": children,
                            "type": widget.type_name, "name": widget.name,
                        })
                    })
                    .collect();

                Ok(json!({ "window": 1, "focused": null, "widgets": widgets }))
            }
            "get_properties" => {
                let widget = id
                    .and_then(|id| self.widgets.get(&id))
                    .ok_or_else(unknown)?;
                let properties: Vec<Value> = widget
                    .properties
                    .iter()
                    .map(
                        |(name, (kind, value))| json!({"name": name, "kind": kind, "value": value}),
                    )
                    .collect();

                Ok(json!({ "widget": id, "properties": properties }))
            }
            "set_property" => {
                let widget = id
                    .and_then(|id| self.widgets.get_mut(&id))
                    .ok_or_else(unknown)?;
                let name = params["name"].as_str().unwrap_or_default();

                if params["value"] == json!("refuse me") {
                    return Err(("invalid_property", "not a caption".into()));
                }

                widget.properties.get_mut(name).ok_or_else(unknown)?.1 = params["value"].clone();
                Ok(json!({ "widget": id, "name": name, "changed": true }))
            }
            "pick" | "repaint_overlay" if self.old => {
                Err(("unknown_method", format!("there is no method {method}")))
            }
            // Each time: one new frame that the OK button asked for.
            "stats" => {
                self.frames += 1;

                Ok(json!({
                    "window": 1, "texture_count": 3, "texture_bytes": 2 << 20,
                    "texture_budget": 64 << 20,
                    "recent": [{
                        "frame": self.frames, "age_ms": 0, "time_us": 2500,
                        "invalidated": [OK], "repainted": 2,
                    }],
                }))
            }
            "repaint_overlay" => Ok(json!({})),
            "subscribe_events" | "highlight" | "pick" => Ok(json!({})),
            other => Err(("unknown_method", format!("there is no method {other}"))),
        }
    }
}

/// Runs a stand-in agent, and writes its connection file into a target directory.
fn start_agent(running: Arc<Mutex<Running>>, target: &std::path::Path) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let file = json!({
        "protocol": 1, "pid": PID, "transport": "tcp",
        "address": listener.local_addr().unwrap().to_string(), "token": "secret",
    });

    fs::create_dir_all(target.join("chassis")).unwrap();
    fs::write(target.join("CACHEDIR.TAG"), "").unwrap();
    fs::write(target.join("chassis/devtools.json"), file.to_string()).unwrap();

    std::thread::spawn(move || {
        let Ok((stream, _)) = listener.accept() else {
            return;
        };

        running.lock().unwrap().connection = Some(stream.try_clone().unwrap());

        for line in BufReader::new(stream).lines().map_while(Result::ok) {
            let request: Value = serde_json::from_str(&line).unwrap();
            let mut running = running.lock().unwrap();
            let method = request["method"].as_str().unwrap();
            let reply = match running.answer(method, &request["params"]) {
                Ok(result) => json!({ "id": request["id"], "ok": true, "result": result }),
                Err((code, message)) => json!({
                    "id": request["id"], "ok": false,
                    "error": { "code": code, "message": message },
                }),
            };

            // Chassis hangs up when the run ends.
            let _ = writeln!(running.connection.as_mut().unwrap(), "{reply}");
        }
    });
}

/// A dialog with an OK button placed by position, and a Row layout holding a Cancel button.
fn contact_file() -> FormFile {
    let mut file = FormFile::new();
    let mut dialog = ObjectRecord::new("pushrod.panel");

    (dialog.width, dialog.height) = (400, 300);

    let dialog = file.add_object(None, dialog);
    let button = |text: &str| {
        let mut button = ObjectRecord::new("pushrod.button");

        (button.width, button.height) = (90, 28);
        button
            .properties
            .push(Property::named("text", FormValue::Text(text.into())));
        button
    };
    let ok = file.add_object(Some(dialog), button("OK"));
    let mut row = ObjectRecord::new(layouts::LAYOUT_PANEL);

    (row.y, row.width, row.height) = (220, 300, 40);
    layouts::set_spec(&mut row, Some(LayoutKind::Row.default_spec()));

    let row = file.add_object(Some(dialog), row);
    let cancel = file.add_object(Some(row), button("Cancel"));

    file.add_symbol(SymbolKind::Id, ok, "OkButton");
    file.add_symbol(SymbolKind::Id, cancel, "CancelButton");
    file.add_form(FORM, dialog);
    file
}

/// The stand-in application's widgets: the running form.
fn widgets() -> BTreeMap<u32, Fake> {
    let widget = |parent, type_name, name| Fake {
        parent,
        type_name,
        name,
        properties: BTreeMap::new(),
    };
    let button = |parent, name, text: &str| Fake {
        properties: BTreeMap::from([
            ("text", ("text", json!(text))),
            ("x", ("int", json!(0))),
            ("width", ("int", json!(90))),
        ]),
        ..widget(Some(parent), "pushrod_widgets::button::Button", Some(name))
    };

    BTreeMap::from([
        (0, widget(None, "pushrod::root_widget::RootWidget", None)),
        (2, widget(Some(0), "pushrod_widgets::panel::Panel", None)),
        (OK, button(2, "OkButton", "OK")),
        (CANCEL, button(2, "CancelButton", "Cancel")),
    ])
}

/// The Chassis window with a project whose application runs.
struct Window {
    engine: Engine<ChassisState>,
    state: ChassisState,
    running: Arc<Mutex<Running>>,
    _dir: TempDir,
}

impl Window {
    /// Opens a project, starts its stand-in application, and waits until Chassis has connected.
    fn open() -> Self {
        Self::open_with(Running {
            widgets: widgets(),
            ..Running::default()
        })
    }

    /// Opens a project whose application is the one given.
    fn open_with(running: Running) -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("contacts");
        let target = root.join("target");
        let running = Arc::new(Mutex::new(running));

        new_project(&root, &app::registry()).unwrap();

        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());
        state.resources = Some(contact_file());
        app::set_open_form(
            &mut state,
            &mut engine,
            Some(OpenForm {
                name: FORM.into(),
                widgets: 3,
            }),
        );
        start_agent(running.clone(), &target);

        let mut window = Self {
            engine,
            state,
            running,
            _dir: dir,
        };

        window.settle();
        assert!(window.hidden(window.state.ids.project_drawer.tabs));

        // What the build's worker posts for a project with the `devtools` feature.
        window.post(BuildEvent::Launched);
        window.post(BuildEvent::Started {
            program: target.join("debug/contacts"),
            pid: PID,
        });
        window.wait("the agent", |w| w.state.live.app().is_some());
        window
    }

    /// Posts an event as the build's worker does.
    fn post(&mut self, event: BuildEvent) {
        self.engine
            .sender()
            .post(EventTarget::ApplicationOnly, event);
        self.settle();
    }

    /// Draws and runs a few frames.
    fn settle(&mut self) {
        let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut backend);
            self.engine.advance(Instant::now(), &mut self.state);
        }
    }

    /// Runs frames until a condition holds.
    fn wait(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let start = Instant::now();

        while !done(self) {
            assert!(start.elapsed() < PATIENCE, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(5));
            self.settle();
        }
    }

    /// Clicks a point of the window.
    fn click_at(&mut self, x: i32, y: i32) {
        for event in [
            InputEvent::MouseMove {
                position: point(x, y),
            },
            InputEvent::MouseDown {
                position: point(x, y),
                button: MouseButton::Left,
                clicks: 1,
            },
            InputEvent::MouseUp {
                position: point(x, y),
                button: MouseButton::Left,
                clicks: 1,
            },
        ] {
            self.engine.dispatch(event, &mut self.state);
        }

        self.settle();
    }

    /// Clicks a place in a widget, as a share of its width from its left edge.
    fn click(&mut self, id: WidgetId, across: f32) {
        let area = self.engine.widgets().visible_rect(id).expect("visible");

        self.click_at(
            area.x + (area.w as f32 * across) as i32,
            area.y + area.h as i32 / 2,
        );
    }

    /// Opens the Live tab with the drawer's switch, and waits for the tree.
    fn open_live(&mut self) {
        self.click(self.state.ids.project_drawer.tabs, 0.75);
        self.wait("the tree", |w| !w.state.live.windows().is_empty());
    }

    /// Clicks a widget's row in the Live tab, and waits for its values.
    fn select(&mut self, widget: u32) {
        let tree = self.state.ids.project_drawer.live.tree;
        let origin = self.engine.widgets().absolute_origin(tree);
        let view = self.engine.widgets().get_as::<TreeView>(tree).unwrap();
        let row = view.row_rect(target(widget).item()).expect("in view");

        self.click_at(
            origin.x + row.x + row.w as i32 / 2,
            origin.y + row.y + row.h as i32 / 2,
        );
        assert_eq!(self.state.live.selected(), Some(target(widget)));
        self.wait("the values", |w| !w.grid().properties().is_empty());
    }

    /// Returns the rows of the Live tab's tree.
    fn rows(&mut self) -> Vec<String> {
        let tree = self.state.ids.project_drawer.live.tree;
        let items = self
            .engine
            .widgets()
            .get_as::<TreeView>(tree)
            .unwrap()
            .shown_items();

        items
            .into_iter()
            .map(|item| self.state.live.node(Target::of_item(item)).unwrap().label())
            .collect()
    }

    /// Returns the live inspector's property grid.
    fn grid(&mut self) -> &mut PropertyGrid {
        let grid = self.state.ids.inspector.live.grid;

        self.engine.widgets().get_as_mut(grid).unwrap()
    }

    /// Returns a row of the live inspector, marked or not.
    fn row(&mut self, name: &str) -> GridProperty {
        self.grid()
            .properties()
            .iter()
            .find(|row| row.name.strip_prefix(MARK).unwrap_or(&row.name) == name)
            .cloned()
            .unwrap_or_else(|| panic!("no row {name}"))
    }

    /// Commits a value in the live inspector, as the user would.
    fn edit(&mut self, name: &str, value: PropertyValue) {
        self.grid().set_value(name, value);
        self.settle();
    }

    /// Returns a property of a widget in the stand-in application.
    fn value(&self, widget: u32, name: &str) -> Value {
        self.running.lock().unwrap().widgets[&widget].properties[name]
            .1
            .clone()
    }

    /// Returns the parameters of every request made with a method.
    fn asked(&self, method: &str) -> Vec<Value> {
        self.running
            .lock()
            .unwrap()
            .asked
            .iter()
            .filter(|(name, _)| name == method)
            .map(|(_, params)| params.clone())
            .collect()
    }

    /// Sends a line the agent sends by itself.
    fn tell(&self, line: Value) {
        let mut running = self.running.lock().unwrap();

        writeln!(running.connection.as_mut().unwrap(), "{line}").unwrap();
    }

    /// Returns whether a widget of Chassis is hidden.
    fn hidden(&mut self, id: WidgetId) -> bool {
        self.engine.widgets().get(id).unwrap().is_hidden()
    }

    /// Returns a line of text of Chassis.
    fn text(&mut self, id: WidgetId) -> String {
        self.engine
            .widgets()
            .get_as::<Text>(id)
            .unwrap()
            .get_text()
            .to_string()
    }

    /// Returns the event log's lines.
    fn log(&mut self) -> Vec<String> {
        let log = self.state.ids.inspector.live.log;
        let log = self.engine.widgets().get_as::<LogView>(log).unwrap();
        let first = log.first_number();

        (first..first + log.len() as u64)
            .filter_map(|line| log.get_line(line))
            .map(|(text, _)| text.to_string())
            .collect()
    }

    /// Runs a command through its action, as its menu item does.
    fn run(&mut self, command: Command) {
        assert!(
            self.engine
                .trigger_action(self.state.action(command).unwrap()),
            "{command:?}"
        );
        self.settle();
    }

    /// Returns a named property of the OK button in the form file.
    fn form_text(&self) -> Option<FormValue> {
        self.state.resources.as_ref().unwrap().objects[OK_OBJECT as usize]
            .properties
            .iter()
            .find_map(|property| match property {
                Property::Named { name, value } if name == "text" => Some(value.clone()),
                _ => None,
            })
    }
}

/// Returns a widget of the stand-in application's one window.
fn target(widget: u32) -> Target {
    Target { window: 1, widget }
}

/// Returns a text value.
fn text(text: &str) -> PropertyValue {
    PropertyValue::Text(text.into())
}

#[test]
fn the_live_tab_shows_the_running_widgets_and_follows_what_is_added_and_removed() {
    let mut window = Window::open();
    let ids = window.state.ids.project_drawer;

    assert!(!window.hidden(ids.tabs), "the switch appears");
    assert!(!window.hidden(ids.scroller), "the resources stay in front");

    window.open_live();
    assert!(window.hidden(ids.scroller));
    assert_eq!(window.text(ids.live.heading), "contacts, pid 4120");
    assert_eq!(
        window.rows(),
        [
            "RootWidget",
            "Panel",
            "OkButton (Button)",
            "CancelButton (Button)"
        ]
    );

    window.running.lock().unwrap().widgets.insert(
        12,
        Fake {
            parent: Some(2),
            type_name: "pushrod_widgets::text::Text",
            name: Some("Greeting"),
            properties: BTreeMap::new(),
        },
    );
    window.wait("the added widget", |w| {
        w.rows().contains(&"Greeting (Text)".to_string())
    });

    window.select(OK);
    window.running.lock().unwrap().widgets.remove(&OK);
    window.wait("the removed widget to go", |w| {
        !w.rows().contains(&"OkButton (Button)".to_string())
    });
    assert_eq!(window.state.live.selected(), None);
    assert_eq!(window.state.message, "OkButton (Button) was removed");
    assert!(window.hidden(window.state.ids.inspector.live.root));
}

#[test]
fn an_application_nobody_looks_into_is_asked_for_nothing() {
    let mut window = Window::open();

    std::thread::sleep(Duration::from_millis(600));
    window.settle();
    assert_eq!(window.running.lock().unwrap().asked.len(), 1, "only hello");

    window.open_live();
    window.select(OK);
    window.click(window.state.ids.project_drawer.tabs, 0.25);
    assert!(!window.state.live.is_showing());
    assert!(window.hidden(window.state.ids.inspector.live.root));
    window.wait("the outline to go", |w| {
        w.asked("highlight")
            .last()
            .is_some_and(|p| p["widget"].is_null())
            && w.asked("subscribe_events")
                .last()
                .is_some_and(|p| p["enabled"] == json!(false))
    });

    std::thread::sleep(Duration::from_millis(100));

    let trees = window.asked("tree").len();

    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(window.asked("tree").len(), trees);
}

#[test]
fn picking_in_the_application_selects_the_widget_in_chassis() {
    let mut window = Window::open();

    // From the resources: the shortcut opens the Live tab.
    let modifiers = if cfg!(target_os = "macos") {
        Modifiers::GUI
    } else {
        Modifiers::CTRL
    } | Modifiers::SHIFT;

    window.engine.dispatch(
        InputEvent::KeyDown {
            key: Key::Char('c'),
            modifiers,
            repeat: false,
        },
        &mut window.state,
    );
    window.settle();
    assert_eq!(window.state.last_command, Some(Command::PickWidget));
    assert!(window.state.live.is_showing() && window.state.live.is_picking());
    window.wait("the pick to start", |w| !w.asked("pick").is_empty());

    window.tell(json!({ "picked": CANCEL, "window": 1 }));
    window.wait("the pick", |w| {
        w.state.live.selected() == Some(target(CANCEL))
    });
    window.settle();

    let ids = window.state.ids;

    assert!(!window.state.live.is_picking());
    assert_eq!(window.state.message, "Picked CancelButton (Button)");
    assert_eq!(
        window
            .engine
            .widgets()
            .get_as::<TreeView>(ids.project_drawer.live.tree)
            .unwrap()
            .selected_items(),
        [target(CANCEL).item()]
    );
    assert_eq!(window.text(ids.inspector.live.name), "CancelButton (live)");
    assert_eq!(
        window.text(ids.inspector.live.details),
        "Button · ID 9 · window 1"
    );
    assert!(!window.hidden(ids.inspector.live.root));
    assert!(window.hidden(ids.inspector.tabs), "it takes the drawer");
    window.wait("the outline", |w| {
        w.asked("highlight")
            .last()
            .is_some_and(|p| p["widget"] == json!(CANCEL))
    });
}

#[test]
fn a_pick_can_be_cancelled_on_either_side() {
    let mut window = Window::open();

    window.open_live();
    // The button in the Live tab, this time.
    window.click(window.state.ids.project_drawer.live.pick, 0.5);
    assert!(window.state.live.is_picking());
    window.wait("the pick to start", |w| !w.asked("pick").is_empty());
    window.tell(json!({ "picked": null, "window": 1 }));
    window.wait("Escape", |w| !w.state.live.is_picking());
    assert_eq!(window.state.message, "Nothing was picked");
    assert_eq!(window.state.live.selected(), None);

    window.run(Command::PickWidget);
    window.run(Command::PickWidget);
    assert!(!window.state.live.is_picking());
    window.wait("the pick to stop", |w| {
        w.asked("pick")
            .last()
            .is_some_and(|p| p["enabled"] == json!(false))
    });
}

#[test]
fn an_application_with_an_older_pushrod_says_why_it_cannot_pick() {
    let mut window = Window::open_with(Running {
        widgets: widgets(),
        old: true,
        ..Running::default()
    });

    window.run(Command::PickWidget);
    window.wait("the refusal", |w| !w.state.live.is_picking());
    assert!(
        window.state.message.contains("update pushrod"),
        "{}",
        window.state.message
    );
}

#[test]
fn a_live_edit_changes_the_application_and_is_applied_to_the_form_as_one_undo_step() {
    let mut window = Window::open();
    let ids = window.state.ids.inspector.live;

    window.open_live();
    window.select(OK);
    assert_eq!(window.row("text").value, text("OK"));
    assert!(!window.engine.widgets().get(ids.apply).unwrap().is_enabled());

    window.edit("text", text("Send"));
    window.edit("width", PropertyValue::Int(120));
    window.wait("the application to change", |w| {
        w.value(OK, "text") == json!("Send") && w.value(OK, "width") == json!(120)
    });
    assert_eq!(window.row("text").name, format!("{MARK}text"));
    assert_eq!(window.row("text").default, Some(text("OK")));
    assert_eq!(
        window.text(ids.note),
        "• live: only in the running application"
    );
    assert_eq!(window.form_text(), Some(FormValue::Text("OK".into())));
    assert!(!window.state.status.modified, "the form is as it was");

    // A marked row can be changed again, under its marked name.
    window.edit(&format!("{MARK}text"), text("Go"));
    window.wait("the second change", |w| w.value(OK, "text") == json!("Go"));

    window.click(ids.apply, 0.5);
    assert_eq!(window.form_text(), Some(FormValue::Text("Go".into())));
    assert_eq!(
        window.state.resources.as_ref().unwrap().objects[OK_OBJECT as usize].width,
        120
    );
    assert!(window.state.status.modified);
    assert_eq!(window.row("text").name, "text", "no longer live only");
    assert!(
        window.state.message.starts_with("Applied "),
        "{}",
        window.state.message
    );

    let widget = window.state.designer.form().unwrap().id(OK_OBJECT).unwrap();

    assert_eq!(window.engine.widgets().design_selection(), [widget]);
    assert_eq!(
        window.engine.widgets().get(widget).unwrap().get_size().w,
        120
    );

    window.run(Command::Undo);
    assert_eq!(window.form_text(), Some(FormValue::Text("OK".into())));
    assert_eq!(
        window.engine.widgets().get(widget).unwrap().get_size().w,
        90
    );
    assert_eq!(window.value(OK, "text"), json!("Go"), "undo is the form's");
    window.run(Command::Redo);
    assert_eq!(window.form_text(), Some(FormValue::Text("Go".into())));
}

#[test]
fn values_follow_the_application() {
    let mut window = Window::open();

    window.open_live();
    window.select(OK);
    window
        .running
        .lock()
        .unwrap()
        .widgets
        .get_mut(&OK)
        .unwrap()
        .properties
        .get_mut("text")
        .unwrap()
        .1 = json!("Sent");
    window.wait("the new value", |w| w.row("text").value == text("Sent"));
    assert_eq!(window.row("text").name, "text", "nobody edited it here");
}

#[test]
fn what_the_layout_places_is_not_copied_and_the_status_bar_says_so() {
    let mut window = Window::open();

    window.open_live();
    window.select(CANCEL);
    window.edit("x", PropertyValue::Int(30));
    window.edit("text", text("Close"));
    window.wait("the changes", |w| w.value(CANCEL, "text") == json!("Close"));
    window.click(window.state.ids.inspector.live.apply, 0.5);
    assert_eq!(
        window.state.message,
        "Applied text to CancelButton; the form can't set x"
    );
    assert_eq!(window.row("x").name, format!("{MARK}x"), "still live only");
}

#[test]
fn a_value_the_application_refuses_is_taken_back() {
    let mut window = Window::open();

    window.open_live();
    window.select(OK);
    window.edit("text", text("refuse me"));
    window.wait("the old value", |w| w.row("text").value == text("OK"));
    window.settle();
    assert_eq!(window.row("text").name, "text");
    assert_eq!(window.state.message, "text was not changed: not a caption");
}

#[test]
fn the_selected_widgets_events_stream_into_the_log_and_are_filtered() {
    let mut window = Window::open();
    let event = |widget: u32, text: &str| json!({ "event": "E", "window": 1, "widget": widget, "debug": text });

    window.open_live();
    window.select(OK);
    window.wait("the subscription", |w| {
        w.asked("subscribe_events")
            .last()
            .is_some_and(|p| p["enabled"] == json!(true))
    });
    window.tell(event(OK, "PointerPressed { id: 7 }"));
    window.tell(event(CANCEL, "Clicked { id: 9 }"));
    window.tell(event(OK, "Clicked { id: 7 }"));
    window.wait("the events", |w| w.log().len() >= 2);
    assert_eq!(
        window.log(),
        ["PointerPressed { id: 7 }", "Clicked { id: 7 }"],
        "only the selected widget's"
    );

    let filter = window.state.ids.inspector.live.filter;

    window.click(filter, 0.5);

    window
        .engine
        .dispatch(InputEvent::Text("click".into()), &mut window.state);
    window.settle();
    assert_eq!(
        window
            .engine
            .widgets()
            .get_as::<TextField>(filter)
            .unwrap()
            .text(),
        "click"
    );
    assert_eq!(window.log(), ["Clicked { id: 7 }"]);
    window.tell(event(OK, "PointerPressed { id: 7 }"));
    window.tell(event(OK, "Clicked { id: 7, clicks: 2 }"));
    window.wait("the next click", |w| w.log().len() == 2);
    assert_eq!(window.log()[1], "Clicked { id: 7, clicks: 2 }");

    window.select(CANCEL);
    assert!(window.log().is_empty(), "another widget's log starts empty");
}

#[test]
fn the_live_tab_goes_when_the_application_ends() {
    let mut window = Window::open();
    let ids = window.state.ids;

    window.open_live();
    window.select(OK);
    window.post(BuildEvent::Finished(Outcome::Exited(Some(0))));
    assert_eq!(window.state.build.phase, Phase::Idle);
    assert_eq!(window.state.live.app(), None);
    assert!(window.hidden(ids.project_drawer.tabs));
    assert!(!window.hidden(ids.project_drawer.scroller));
    assert!(window.hidden(ids.inspector.live.root));
    assert!(!window.hidden(ids.inspector.tabs));
    assert!(!Command::PickWidget.applies(&window.state.context()));
}

#[test]
fn the_live_tab_goes_when_the_connection_ends() {
    let mut window = Window::open();

    window.open_live();
    window
        .running
        .lock()
        .unwrap()
        .connection
        .as_ref()
        .unwrap()
        .shutdown(std::net::Shutdown::Both)
        .unwrap();
    window.wait("the tab to go", |w| w.state.live.app().is_none());
    assert!(window.hidden(window.state.ids.project_drawer.tabs));
}

/// Returns the rows of the Performance panel's hot list.
fn hot_rows(window: &mut Window) -> Vec<String> {
    let hot = window.state.ids.performance.hot;
    let list = window.engine.widgets().get_as::<ListView>(hot).unwrap();
    let model = list.model::<VecModel>().unwrap();

    (0..model.len()).map(|row| model.item(row)).collect()
}

#[test]
fn the_performance_panel_shows_the_frames_and_selects_from_the_hot_list() {
    let mut window = Window::open();
    let ids = window.state.ids.performance;

    assert!(window.hidden(ids.root));
    window.run(Command::Performance);
    assert!(!window.hidden(ids.root));
    window.wait("a row", |w| !hot_rows(w).is_empty());

    assert!(hot_rows(&mut window)[0].starts_with("OkButton (Button) · "));
    assert!(
        window
            .text(ids.figures)
            .contains("textures 3 (2.0 MB / 64.0 MB)")
    );
    assert!(window.text(ids.figures).contains("max 2.5"));
    assert_eq!(
        window.text(ids.last),
        "last frame: 1 invalidated, 2 repainted"
    );
    window.wait("frames asked for since the last", |w| {
        w.asked("stats").iter().any(|params| params["since"] == 2)
    });

    // A click on the first row opens the Live tab with the widget selected.
    let list = window.engine.widgets().visible_rect(ids.hot).unwrap();

    window.click_at(list.x + 20, list.y + 10);
    assert!(window.state.live.is_showing());
    assert_eq!(window.state.live.selected(), Some(target(OK)));
    window.wait("the values", |w| !w.grid().properties().is_empty());

    window.run(Command::Performance);
    assert!(window.hidden(ids.root));
}

#[test]
fn flash_repaints_turns_the_overlay_on_and_closing_turns_it_off() {
    let mut window = Window::open();
    let ids = window.state.ids.performance;

    window.run(Command::Performance);
    window.click(ids.flash, 0.1);
    window.wait("the overlay", |w| !w.asked("repaint_overlay").is_empty());
    assert!(window.state.live.performance.is_flashing());

    window.click(ids.close, 0.5);
    assert!(window.hidden(ids.root));
    window.wait("the overlay to go", |w| {
        w.asked("repaint_overlay")
            .iter()
            .any(|params| params["enabled"] == json!(false))
    });
}

#[test]
fn an_older_pushrod_cannot_flash_repaints_and_says_why() {
    let mut window = Window::open_with(Running {
        widgets: widgets(),
        old: true,
        ..Running::default()
    });

    window.run(Command::Performance);
    window.click(window.state.ids.performance.flash, 0.1);
    window.wait("the reason", |w| !w.state.live.performance.is_flashing());

    assert!(window.state.message.contains("update pushrod"));
}

#[test]
fn the_performance_panel_goes_when_the_application_ends() {
    let mut window = Window::open();
    let ids = window.state.ids.performance;

    window.run(Command::Performance);
    window.post(BuildEvent::Finished(Outcome::Exited(Some(0))));
    window.wait("the panel to go", |w| w.hidden(ids.root));
}

#[test]
fn the_other_panels_of_the_pane_and_toggle_output_take_over() {
    let mut window = Window::open();
    let ids = window.state.ids.performance;

    for command in [
        Command::FindInProject,
        Command::CheckAccessibility,
        Command::ToggleOutput,
    ] {
        window.run(Command::Performance);
        assert!(!window.hidden(ids.root));
        window.run(command);
        assert!(window.hidden(ids.root), "{command:?}");
    }

    // Opening it again takes over from the search.
    window.run(Command::FindInProject);
    window.run(Command::Performance);
    assert!(window.hidden(window.state.ids.search.root));
    assert!(!window.hidden(ids.root));
}
