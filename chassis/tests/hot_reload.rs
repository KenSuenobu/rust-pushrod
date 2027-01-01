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

//! Tests for hot reload: saving, or editing with Live, sends the resource file to the running
//! application, and a change its code can't show asks for a rebuild.  Driven headless against a
//! stand-in for the devtools agent that speaks its protocol over TCP.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chassis::app::{self, ChassisState, OpenForm, WINDOW_H, WINDOW_W};
use chassis::build::{BuildEvent, Outcome, Phase};
use chassis::codegen::insert_handler_stub;
use chassis::commands::Command;
use chassis::live::hot_reload::{self, LIVE_FILE, RebuildReason, Trigger};
use chassis::project::{new_project, open_project};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::event::EventTarget;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod_widgets::status_bar::StatusBar;
use pushrod_widgets::text::Text;
use serde_json::{Value, json};
use tempfile::TempDir;

/// The longest an answer of the stand-in agent may take before a test fails.
const PATIENCE: Duration = Duration::from_secs(20);

/// The process ID the stand-in application has.
const PID: u32 = 4120;

/// The form the tests design.
const FORM: &str = "ContactDialog";

/// The OK button's object in the form file.
const OK_OBJECT: usize = 1;

/// Runs a stand-in agent that answers `hello` and `reload_form`, records every request, and
/// writes its connection file into a target directory.
fn start_agent(asked: Arc<Mutex<Vec<(String, Value)>>>, target: &Path) {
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
        let mut output = stream.try_clone().unwrap();

        for line in BufReader::new(stream).lines().map_while(Result::ok) {
            let request: Value = serde_json::from_str(&line).unwrap();
            let method = request["method"].as_str().unwrap().to_string();
            let params = request["params"].clone();
            let result = match method.as_str() {
                "hello" => json!({ "protocol": 1, "pid": PID, "windows": [1] }),
                "reload_form" => {
                    // As the agent does, the file is read: it must be a form file.
                    let path = params["path"].as_str().unwrap();
                    let file = FormFile::from_bytes(&fs::read(path).unwrap()).unwrap();
                    let forms: Vec<Value> = file
                        .forms
                        .iter()
                        .map(|form| {
                            json!({ "form": form.name, "kept": [], "added": [],
                                            "removed": [], "unbound_events": [] })
                        })
                        .collect();

                    json!({ "forms": forms })
                }
                "snapshot" => json!({
                    "forms": [FORM],
                    "window": { "x": 120, "y": 80, "w": 640, "h": 480, "maximized": false, "display": 0 },
                    "focus": { "form": FORM, "name": "OkButton" },
                    "values": [],
                }),
                "restore" => json!({ "forms": [FORM], "values": 1, "window": true, "focus": true }),
                _ => json!({}),
            };

            asked.lock().unwrap().push((method, params));

            let reply = json!({ "id": request["id"], "ok": true, "result": result });

            // Chassis hangs up when the run ends.
            let _ = writeln!(output, "{reply}");
        }
    });
}

/// A dialog with an OK button.
fn contact_file() -> FormFile {
    let mut file = FormFile::new();
    let mut dialog = ObjectRecord::new("pushrod.panel");

    (dialog.width, dialog.height) = (400, 300);

    let dialog = file.add_object(None, dialog);
    let mut button = ObjectRecord::new("pushrod.button");

    (button.width, button.height) = (90, 28);
    button
        .properties
        .push(Property::named("text", FormValue::Text("OK".into())));

    let ok = file.add_object(Some(dialog), button);

    file.add_symbol(SymbolKind::Id, ok, "OkButton");
    file.add_form(FORM, dialog);
    file
}

/// Chassis with a project whose application runs, built from the project as saved.
struct Window {
    engine: Engine<ChassisState>,
    state: ChassisState,
    asked: Arc<Mutex<Vec<(String, Value)>>>,
    target: PathBuf,
    _dir: TempDir,
}

impl Window {
    /// Opens a project with the contact dialog saved, and starts its application.
    fn open(trigger: Trigger) -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("contacts");
        let target = root.join("target");
        let asked = Arc::new(Mutex::new(Vec::new()));

        new_project(&root, &app::registry()).unwrap();

        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());
        state.settings.hot_reload.trigger = trigger;
        state.resources = Some(contact_file());
        app::set_open_form(
            &mut state,
            &mut engine,
            Some(OpenForm {
                name: FORM.into(),
                widgets: 2,
            }),
        );

        let mut window = Self {
            engine,
            state,
            asked: asked.clone(),
            target: target.clone(),
            _dir: dir,
        };

        // Run saves first: the application is built from the saved project.
        window.run(Command::Save);
        start_agent(asked, &target);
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

    /// Runs a command through its action, as its menu item does.
    fn run(&mut self, command: Command) {
        assert!(
            self.engine
                .trigger_action(self.state.action(command).unwrap()),
            "{command:?}"
        );
        self.settle();
    }

    /// Changes the OK button's text, as an edit in the designer does.
    fn edit_text(&mut self, text: &str) {
        let file = self.state.resources.as_mut().unwrap();

        file.objects[OK_OBJECT].properties =
            vec![Property::named("text", FormValue::Text(text.into()))];
        app::set_modified(&mut self.state, &mut self.engine, true);
        self.settle();
    }

    /// Returns the parameters of every `reload_form` asked for.
    fn reloads(&self) -> Vec<Value> {
        self.asked
            .lock()
            .unwrap()
            .iter()
            .filter(|(method, _)| method == "reload_form")
            .map(|(_, params)| params.clone())
            .collect()
    }

    /// Returns the parameters of every request of a method the agent was asked.
    fn requests(&self, wanted: &str) -> Vec<Value> {
        self.asked
            .lock()
            .unwrap()
            .iter()
            .filter(|(method, _)| method == wanted)
            .map(|(_, params)| params.clone())
            .collect()
    }

    /// Returns the texts of the status bar's fields, the message last.
    fn status(&mut self) -> Vec<String> {
        let fields = self
            .engine
            .widgets()
            .get_as::<StatusBar>(self.state.ids.status_bar)
            .unwrap()
            .fields();

        fields
            .into_iter()
            .map(|field| {
                self.engine
                    .widgets()
                    .get_as::<Text>(field)
                    .map(|text| text.get_text().to_string())
                    .unwrap_or_default()
            })
            .collect()
    }

    /// Clicks the middle of a widget.
    fn click(&mut self, id: pushrod::widget::WidgetId) {
        let area = self.engine.widgets().visible_rect(id).expect("visible");
        let position = point(area.x + area.w as i32 / 2, area.y + area.h as i32 / 2);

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
            self.engine.dispatch(event, &mut self.state);
        }

        self.settle();
    }
}

#[test]
fn saving_a_property_change_reloads_the_running_form_without_a_rebuild() {
    let mut window = Window::open(Trigger::OnSave);

    window.edit_text("Send");
    assert!(window.reloads().is_empty(), "an edit waits for the save");

    window.run(Command::Save);
    window.wait("the reload", |w| w.state.message.starts_with("Reloaded"));

    let reloads = window.reloads();
    let saved = window.state.project.as_ref().unwrap();
    let path = saved.root().join(saved.resource_path().unwrap());

    assert_eq!(reloads.len(), 1);
    assert_eq!(reloads[0]["path"], json!(path.to_string_lossy()));
    assert!(
        window
            .state
            .message
            .starts_with(&format!("Reloaded {FORM} in ")),
        "{}",
        window.state.message
    );
    assert!(window.state.message.ends_with(" ms"));
    assert_eq!(window.state.build.phase, Phase::Running, "no rebuild");
    assert!(window.state.hot_reload.rebuild_reasons().is_empty());
    assert!(
        !window
            .status()
            .contains(&hot_reload::REBUILD_LABEL.to_string())
    );

    // A save with nothing new for the application sends nothing.
    window.run(Command::Save);
    std::thread::sleep(Duration::from_millis(100));
    window.settle();
    assert_eq!(window.reloads().len(), 1);
}

#[test]
fn adding_a_handler_asks_for_a_rebuild_that_one_click_runs() {
    let mut window = Window::open(Trigger::OnSave);

    insert_handler_stub(
        window.state.project.as_mut().unwrap(),
        FORM,
        "pub fn on_ok_button_clicked(_state: &mut AppState, _ui: &mut Ui<'_, AppState>) {}\n",
    )
    .unwrap();
    window.edit_text("Send");
    window.run(Command::Save);

    assert_eq!(
        window.state.hot_reload.rebuild_reasons(),
        [RebuildReason::NewHandler("on_ok_button_clicked".into())]
    );
    assert_eq!(
        window.state.message,
        "Rebuild needed: new handler on_ok_button_clicked"
    );
    assert!(window.reloads().is_empty(), "a rebuild is not sent");

    let status = window.status();

    assert_eq!(status[status.len() - 2], hot_reload::REBUILD_LABEL);

    // A Cargo that can't start: the rebuild's build fails at once, and nothing is compiled.
    window.state.build.cargo = PathBuf::from("/nonexistent/cargo");

    let field = hot_reload::button(window.engine.widgets(), &window.state).expect("the field");

    window.click(field);
    assert_eq!(window.state.message, "Rebuilding…");

    // What the worker posts once Stop has ended the application.
    window.post(BuildEvent::Finished(Outcome::Stopped));
    assert!(
        window.state.build.phase == Phase::Building
            || window.state.message.starts_with("Build failed"),
        "Run starts again: {}",
        window.state.message
    );
    assert!(window.state.hot_reload.rebuild_reasons().is_empty());
}

#[test]
fn with_hot_reload_off_nothing_is_sent() {
    let mut window = Window::open(Trigger::Off);

    window.edit_text("Send");
    window.run(Command::Save);
    std::thread::sleep(Duration::from_millis(200));
    window.settle();

    assert!(window.reloads().is_empty());
    assert!(
        window.state.message.starts_with("Saved"),
        "{}",
        window.state.message
    );
}

#[test]
fn live_sends_every_edit_and_can_be_turned_off() {
    let mut window = Window::open(Trigger::Live);

    window.edit_text("Send");
    window.wait("the live reload", |w| {
        w.state.message.starts_with("Reloaded")
    });

    let reloads = window.reloads();
    let live = window.target.join("chassis").join(LIVE_FILE);

    assert_eq!(reloads.len(), 1);
    assert_eq!(reloads[0]["path"], json!(live.to_string_lossy()));

    let sent = FormFile::from_bytes(&fs::read(&live).unwrap()).unwrap();

    assert_eq!(
        &sent,
        window.state.resources.as_ref().unwrap(),
        "the edited file"
    );

    // Saving what the application already shows sends nothing more.
    window.run(Command::Save);
    std::thread::sleep(Duration::from_millis(100));
    window.settle();
    assert_eq!(window.reloads().len(), 1);

    window.state.settings.hot_reload.trigger = Trigger::OnSave;
    window.edit_text("Go");
    std::thread::sleep(Duration::from_millis(100));
    window.settle();
    assert_eq!(
        window.reloads().len(),
        1,
        "an edit waits for the save again"
    );
}

/// Makes the rebuild's build fail at once, and clicks **Rebuild**.
fn click_rebuild(window: &mut Window) {
    window.state.build.cargo = PathBuf::from("/nonexistent/cargo");

    let field = hot_reload::button(window.engine.widgets(), &window.state).expect("the field");

    window.click(field);
}

/// Adds a handler so that the next save needs a rebuild.
fn need_rebuild(window: &mut Window) {
    insert_handler_stub(
        window.state.project.as_mut().unwrap(),
        FORM,
        "pub fn on_ok_button_clicked(_state: &mut AppState, _ui: &mut Ui<'_, AppState>) {}\n",
    )
    .unwrap();
    window.edit_text("Send");
    window.run(Command::Save);
}

#[test]
fn a_rebuild_takes_a_snapshot_and_the_next_application_gets_it_back() {
    let mut window = Window::open(Trigger::OnSave);

    need_rebuild(&mut window);
    click_rebuild(&mut window);
    assert_eq!(window.state.message, "Rebuilding…");

    // The application is stopped once its snapshot has come.
    window.wait("the snapshot", |w| w.state.hot_reload.restart.is_waiting());
    assert_eq!(window.requests("snapshot").len(), 1);
    assert!(window.requests("restore").is_empty());

    window.post(BuildEvent::Finished(Outcome::Stopped));

    // The rebuilt application connects, and is given what the old one had.
    start_agent(window.asked.clone(), &window.target.clone());
    window.post(BuildEvent::Launched);
    window.post(BuildEvent::Started {
        program: window.target.join("debug/contacts"),
        pid: PID,
    });
    window.wait("the restore", |w| !w.requests("restore").is_empty());

    let restores = window.requests("restore");

    assert_eq!(restores.len(), 1);
    assert_eq!(restores[0]["snapshot"]["forms"][0], json!(FORM));
    assert_eq!(restores[0]["snapshot"]["window"]["x"], json!(120));
    assert_eq!(restores[0]["snapshot"]["focus"]["name"], json!("OkButton"));
    window.wait("the status", |w| w.state.message.starts_with("Restored"));
    assert_eq!(
        window.state.message,
        "Restored 1 form, 1 value, window, focus"
    );
    assert!(!window.state.hot_reload.restart.is_waiting());
}

#[test]
fn with_fast_restart_off_a_rebuild_takes_no_snapshot() {
    let mut window = Window::open(Trigger::OnSave);

    window.state.settings.hot_reload.fast_restart = false;
    need_rebuild(&mut window);
    click_rebuild(&mut window);
    assert_eq!(window.state.message, "Rebuilding…");
    window.post(BuildEvent::Finished(Outcome::Stopped));

    assert!(window.requests("snapshot").is_empty());
    assert!(!window.state.hot_reload.restart.is_waiting());
}
