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

//! Tests of the assistant's safeguards, driven headless on a new project: each tool call is
//! posted to the window as the MCP server posts it, so it goes through the activity log, Stop,
//! the safety checks, and review mode, and the panel and status bar are drawn from the result.

use std::sync::Mutex;
use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::TypedParts;
use pushrod::engine::{Engine, Ui};
use pushrod::event::EventTarget;
use pushrod::form::SymbolKind;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_widgets::alert::Alert;
use pushrod_widgets::status_bar::StatusBar;
use pushrod_widgets::text::Text;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::mpsc::error::TryRecvError;

use super::activity::{self, STOPPED};
use super::panel::{self, ActivityList, RowKind, UndoLink};
use super::server::{ClientConnected, ToolCall, ToolReply};
use super::{review, tools_write};
use crate::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use crate::project::{new_project, open_project};
use crate::project_drawer::ResourceKind;

/// Work to run in the window, with its `Ui` handle.
type Work = Box<dyn FnOnce(&mut ChassisState, &mut Ui<ChassisState>) + Send>;

/// Work posted to the window, run once.
struct Run(Mutex<Option<Work>>);

/// The window with a new project open on its form `MainWindow`, and a client connected.
struct Fixture {
    /// Keeps the project's folder.
    _dir: TempDir,
    /// The engine.
    engine: Engine<ChassisState>,
    /// The application state.
    state: ChassisState,
}

impl Fixture {
    /// Creates a project, opens it, and connects a client named `Claude Code`.
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("sample-app");

        new_project(&root, &app::registry()).unwrap();

        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());
        engine.on_custom::<Run, _>(|state: &mut ChassisState, ui, _, Run(work)| {
            if let Some(work) = work.lock().unwrap().take() {
                work(state, ui);
            }
        });

        let mut fixture = Self {
            _dir: dir,
            engine,
            state,
        };

        fixture.engine.sender().post(
            EventTarget::ApplicationOnly,
            ClientConnected {
                name: Some("Claude Code".into()),
            },
        );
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

    /// Runs work in the window, with its `Ui` handle.
    fn run(
        &mut self,
        work: impl FnOnce(&mut ChassisState, &mut Ui<ChassisState>) + Send + 'static,
    ) {
        self.engine.sender().post(
            EventTarget::ApplicationOnly,
            Run(Mutex::new(Some(Box::new(work)))),
        );
        self.settle();
    }

    /// Posts a tool call as the server does, and returns its answer; `None` while it waits
    /// (for the person, say).
    fn call(&mut self, name: &str, arguments: Value) -> Option<ToolReply> {
        let (mut call, mut answer) = ToolCall::new(name.to_string(), arguments);

        call.client = Some("Claude Code".into());
        self.engine
            .sender()
            .post(EventTarget::ApplicationOnly, call);
        self.settle();

        match answer.try_recv() {
            Ok(reply) => Some(reply),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => panic!("{name} was dropped unanswered"),
        }
    }

    /// Posts a tool call that must succeed at once.
    fn ok(&mut self, name: &str, arguments: Value) -> Value {
        self.call(name, arguments)
            .expect("answered at once")
            .unwrap_or_else(|error| panic!("{name}: {error}"))
    }

    /// Returns whether the project has a widget or a form of a name.
    fn has(&self, name: &str) -> bool {
        self.state.resources.as_ref().is_some_and(|file| {
            file.symbols
                .iter()
                .any(|s| s.kind == SymbolKind::Id && s.name == name)
                || file.form(name).is_some()
        })
    }

    /// Returns the undo history's last step.
    fn last_step(&self) -> Option<String> {
        self.engine.undo_stack().undo_description()
    }

    /// Turns review mode on or off.
    fn review(&mut self, on: bool) {
        self.state.settings.assistant.review_changes = on;
    }

    /// Clicks a place in the window.
    fn click_at(&mut self, x: i32, y: i32) {
        let position = point(x, y);

        self.engine
            .dispatch(InputEvent::MouseMove { position }, &mut self.state);

        for down in [true, false] {
            let event = if down {
                InputEvent::MouseDown {
                    position,
                    button: MouseButton::Left,
                    clicks: 1,
                }
            } else {
                InputEvent::MouseUp {
                    position,
                    button: MouseButton::Left,
                    clicks: 1,
                }
            };

            self.engine.dispatch(event, &mut self.state);
        }

        self.settle();
    }

    /// Clicks the middle of a widget.
    fn click(&mut self, id: WidgetId) {
        self.settle();

        let origin = self.engine.widgets().absolute_origin(id);
        let extent = self.engine.widgets().get(id).unwrap().get_size();

        self.click_at(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        );
    }

    /// Returns the status bar's fields' text, left to right, the message last.
    fn status(&mut self) -> Vec<String> {
        let bar = self.state.ids.status_bar;
        let fields = self
            .engine
            .widgets()
            .get_as::<StatusBar>(bar)
            .unwrap()
            .fields();

        fields
            .iter()
            .map(|&id| self.engine.widgets().get_as::<Text>(id).unwrap().get_text())
            .collect()
    }

    /// Returns how many proposed widgets the canvas outlines.
    fn outlines(&mut self) -> usize {
        let content = self.state.ids.surface.content;
        let cache = self.engine.widgets();

        cache
            .children_of(content)
            .iter()
            .filter(|&&id| cache.get_as::<review::ProposedOutline>(id).is_some())
            .count()
    }
}

/// Adds a button with its text, for a request.
fn add_button(request: &str, name: &str, text: &str) -> Value {
    json!({ "request": request, "type": "Button", "name": name, "x": 8, "y": 8,
            "properties": { "text": text } })
}

#[test]
fn the_indicator_names_the_client_and_opens_the_panel() {
    let mut f = Fixture::new();
    let status = f.status();

    assert!(
        status.contains(&"Assistant connected: Claude Code".to_string()),
        "{status:?}"
    );

    let indicator = panel::indicator(f.engine.widgets(), &f.state).expect("an indicator");

    assert!(
        f.engine
            .widgets()
            .get(f.state.ids.assistant.root)
            .unwrap()
            .is_hidden()
    );
    f.click(indicator);
    assert!(f.state.assistant.panel_open);
    assert!(
        !f.engine
            .widgets()
            .get(f.state.ids.assistant.root)
            .unwrap()
            .is_hidden()
    );

    // Turning connections off disconnects every client.
    f.state.assistant.stop();
    f.state.assistant.activity.set_client(None);
    app::refresh_status(f.engine.widgets(), &f.state);
    assert!(
        !f.status()
            .iter()
            .any(|text| text.starts_with("Assistant connected"))
    );
    assert_eq!(panel::indicator(f.engine.widgets(), &f.state), None);
}

#[test]
fn review_holds_edits_until_apply_makes_one_undo_step() {
    let mut f = Fixture::new();
    let steps = f.engine.undo_stack().undo_len();
    let result = f.ok(
        "add_widget",
        add_button("add a Help button", "HelpButton", "Help"),
    );

    assert_eq!(result["review"], review::WAITING);
    assert_eq!(result["undo_step"], Value::Null);
    // On the canvas, outlined, but not in the undo history.
    assert!(f.has("HelpButton"));
    assert_eq!(f.engine.undo_stack().undo_len(), steps);
    assert_eq!(f.outlines(), 1);
    assert!(
        f.status()
            .contains(&"1 change waiting for review".to_string())
    );
    assert!(
        !f.engine
            .widgets()
            .get(f.state.ids.assistant.banner)
            .unwrap()
            .is_hidden()
    );
    assert_eq!(
        f.state.assistant.review.changes[0].summary,
        "+ Button  HelpButton  \"Help\""
    );

    f.ok(
        "set_properties",
        json!({ "request": "add a Help button", "widget": "HelpButton",
                                   "properties": { "enabled": false } }),
    );
    assert_eq!(f.state.assistant.review.count(), 2);

    let apply = f.state.ids.assistant.apply;

    f.click(apply);

    assert!(f.has("HelpButton"));
    assert!(!f.state.assistant.review.is_pending());
    assert_eq!(f.outlines(), 0);
    assert_eq!(f.engine.undo_stack().undo_len(), steps + 1);
    assert_eq!(
        f.last_step().as_deref(),
        Some("Assistant: add a Help button")
    );
    assert!(
        f.engine
            .widgets()
            .get(f.state.ids.assistant.banner)
            .unwrap()
            .is_hidden()
    );

    // The turn's Undo takes the whole step back.
    assert!(f.state.assistant.activity.turns()[0].can_undo());
    f.run(|state, ui| assert_eq!(activity::undo(state, ui, 0, None), 1));
    assert!(!f.has("HelpButton"));
    assert!(!f.state.assistant.activity.turns()[0].can_undo());
}

#[test]
fn discard_takes_every_held_edit_back() {
    let mut f = Fixture::new();
    let steps = f.engine.undo_stack().undo_len();

    f.ok("add_widget", add_button("add Help", "HelpButton", "Help"));
    f.ok(
        "form.add_widget",
        json!({ "type": "Button", "name": "OtherButton", "x": 40, "y": 40 }),
    );
    assert!(f.has("HelpButton") && f.has("OtherButton"));
    assert_eq!(f.state.assistant.review.count(), 2);

    let discard = f.state.ids.assistant.discard;

    f.click(discard);

    assert!(!f.has("HelpButton"));
    assert!(!f.has("OtherButton"));
    assert_eq!(f.engine.undo_stack().undo_len(), steps);
    assert_eq!(f.outlines(), 0);
}

#[test]
fn an_unticked_change_is_left_out_of_apply() {
    let mut f = Fixture::new();

    f.ok(
        "add_widget",
        add_button("add buttons", "HelpButton", "Help"),
    );
    f.ok(
        "add_widget",
        add_button("add buttons", "OtherButton", "Other"),
    );
    f.state.assistant.review.toggle(0);
    f.run(|state, ui| assert_eq!(review::apply(state, ui), 1));

    assert!(!f.has("HelpButton"));
    assert!(f.has("OtherButton"));
    assert_eq!(f.last_step().as_deref(), Some("Assistant: add buttons"));
}

#[test]
fn handler_code_waits_for_review_with_before_and_after() {
    let mut f = Fixture::new();

    f.review(false);
    f.ok("add_widget", add_button("add OK", "OkButton", "OK"));
    f.review(true);

    let result = f.ok(
        "set_handler",
        json!({ "widget": "OkButton", "event": "Clicked", "body": "ui.close();" }),
    );

    assert_eq!(result["review"], review::WAITING);

    let written = |f: &mut Fixture| {
        f.ok(
            "get_handler",
            json!({ "widget": "OkButton", "event": "Clicked" }),
        )["body"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };

    assert_eq!(written(&mut f), "");

    let rows = panel::rows(&f.state.assistant.activity, &f.state.assistant.review);
    let texts: Vec<&str> = rows.iter().map(|row| row.text.as_str()).collect();

    assert!(texts.contains(&"Before: (empty)"), "{texts:?}");
    assert!(texts.contains(&"After:"), "{texts:?}");
    assert!(texts.contains(&"  ui.close();"), "{texts:?}");

    f.run(|state, ui| assert_eq!(review::apply(state, ui), 1));
    assert_eq!(written(&mut f).trim(), "ui.close();");
}

#[test]
fn with_review_off_each_turn_is_undone_on_its_own() {
    let mut f = Fixture::new();

    f.review(false);

    let result = f.ok("add_widget", add_button("add Help", "HelpButton", "Help"));

    assert_eq!(result["undo_step"], "Assistant: add Help");
    f.ok(
        "add_widget",
        add_button("add Cancel", "CancelButton", "Cancel"),
    );
    assert_eq!(f.state.assistant.activity.turns().len(), 2);
    assert_eq!(f.outlines(), 0);

    // The first turn is not the last step: going back to it, then making the second turn's
    // call again, takes only the first back.
    f.run(|state, ui| assert_eq!(activity::undo(state, ui, 0, None), 2));
    assert!(!f.has("HelpButton"));
    assert!(f.has("CancelButton"));
    assert_eq!(f.state.message, "Undid add Help");
    assert!(!f.state.assistant.activity.turns()[0].can_undo());
    assert!(f.state.assistant.activity.turns()[1].can_undo());

    // The list draws a link for each turn and call that can still be undone.
    panel::show(f.engine.widgets(), &f.state);

    let list = f.state.ids.assistant.list;
    let rows = f
        .engine
        .widgets()
        .get_as::<ActivityList>(list)
        .unwrap()
        .rows()
        .to_vec();
    let links: Vec<&RowKind> = rows.iter().map(|row| &row.kind).collect();

    assert_eq!(
        links,
        [
            &RowKind::Turn {
                turn: 0,
                undo: UndoLink::Undone
            },
            &RowKind::Call {
                turn: 0,
                call: 0,
                undo: UndoLink::Undone
            },
            &RowKind::Turn {
                turn: 1,
                undo: UndoLink::Available
            },
            &RowKind::Call {
                turn: 1,
                call: 0,
                undo: UndoLink::Available
            },
        ]
    );
}

#[test]
fn each_change_of_a_turn_is_undone_on_its_own() {
    let mut f = Fixture::new();

    f.review(false);

    for (name, text) in [
        ("HelpButton", "Help"),
        ("CancelButton", "Cancel"),
        ("OkButton", "OK"),
    ] {
        f.ok("add_widget", add_button("add buttons", name, text));
    }

    let steps = f.engine.undo_stack().undo_len();
    let turn = &f.state.assistant.activity.turns()[0];

    assert_eq!(f.state.assistant.activity.turns().len(), 1);
    assert!((0..3).all(|call| turn.can_undo_call(call)));

    // The middle change goes; the ones before and after it stay, each still undoable.
    f.run(|state, ui| assert_eq!(activity::undo(state, ui, 0, Some(1)), 2));
    assert!(f.has("HelpButton"));
    assert!(!f.has("CancelButton"));
    assert!(f.has("OkButton"));
    assert_eq!(
        f.state.message,
        "Undid add_widget  Button  CancelButton  text"
    );
    assert_eq!(f.engine.undo_stack().undo_len(), steps - 1);

    let turn = &f.state.assistant.activity.turns()[0];

    assert!(turn.can_undo_call(0));
    assert!(!turn.can_undo_call(1) && turn.call_changed(1));
    assert!(turn.can_undo_call(2));

    // The oldest goes too, alone.
    f.run(|state, ui| assert_eq!(activity::undo(state, ui, 0, Some(0)), 2));
    assert!(!f.has("HelpButton"));
    assert!(f.has("OkButton"));

    // A click on a call's Undo in the panel does the same.
    f.state.assistant.panel_open = true;
    panel::show(f.engine.widgets(), &f.state);
    f.settle();

    let list = f.state.ids.assistant.list;
    let origin = f.engine.widgets().absolute_origin(list);
    let width = f.engine.widgets().get(list).unwrap().get_size().w as i32;
    let (x, y) = {
        let widget = f.engine.widgets().get_as::<ActivityList>(list).unwrap();
        let y = (0..400)
            .find(|&y| {
                widget.hit(width - 20, y)
                    == Some(Ok(panel::UndoClicked {
                        turn: 0,
                        call: Some(2),
                    }))
            })
            .expect("the last call has an Undo");

        (origin.x + width - 20, origin.y + y)
    };

    f.click_at(x, y);
    assert!(!f.has("OkButton"));
    assert!(!f.state.assistant.activity.turns()[0].can_undo());
}

#[test]
fn a_change_a_later_one_needed_says_so() {
    let mut f = Fixture::new();

    f.review(false);
    f.ok("add_widget", add_button("add Help", "HelpButton", "Help"));
    f.ok(
        "set_properties",
        json!({ "request": "add Help", "widget": "HelpButton",
                "properties": { "enabled": false } }),
    );

    f.run(|state, ui| assert_eq!(activity::undo(state, ui, 0, Some(0)), 2));
    assert!(!f.has("HelpButton"));
    assert!(
        f.state
            .message
            .starts_with("Undid add_widget  Button  HelpButton  text; a later change could not"),
        "{}",
        f.state.message
    );
}

#[test]
fn a_persons_edit_after_a_change_waits_on_redo() {
    let mut f = Fixture::new();

    f.review(false);
    f.ok("add_widget", add_button("add Help", "HelpButton", "Help"));
    // The person's own edit, not the assistant's.
    f.run(|state, ui| {
        crate::commands::catalog::Catalog::new()
            .run(
                state,
                ui,
                "form.add_widget",
                &json!({ "type": "Button", "name": "MineButton", "x": 40, "y": 40 }),
            )
            .unwrap();
    });
    assert!(f.has("MineButton"));

    f.run(|state, ui| assert_eq!(activity::undo(state, ui, 0, Some(0)), 2));
    assert!(!f.has("HelpButton"));
    assert!(!f.has("MineButton"));
    assert!(
        f.state.message.contains("Redo brings them back"),
        "{}",
        f.state.message
    );

    // Redo brings both back, with the call's Undo.
    f.engine.redo(&mut f.state);
    f.engine.redo(&mut f.state);
    f.settle();
    assert!(f.has("HelpButton") && f.has("MineButton"));
    assert!(f.state.assistant.activity.turns()[0].can_undo_call(0));
}

#[test]
fn stop_refuses_the_rest_of_the_turn() {
    let mut f = Fixture::new();

    f.review(false);
    f.ok("add_widget", add_button("add Help", "HelpButton", "Help"));

    let stop = f.state.ids.assistant.stop;

    f.state.assistant.panel_open = true;
    panel::show(f.engine.widgets(), &f.state);
    assert!(f.engine.widgets().get(stop).unwrap().is_enabled());
    f.click(stop);
    assert!(!f.engine.widgets().get(stop).unwrap().is_enabled());

    assert_eq!(
        f.call("add_widget", add_button("add Help", "OtherButton", "Other")),
        Some(Err(STOPPED.to_string()))
    );
    assert!(!f.has("OtherButton"));
    assert_eq!(f.call("build", json!({})), Some(Err(STOPPED.to_string())));
    // Looking still works.
    assert!(f.call("get_form", json!({})).unwrap().is_ok());

    // A new request is a new turn.
    f.ok(
        "add_widget",
        add_button("add Other", "OtherButton", "Other"),
    );
    assert!(f.has("OtherButton"));
}

#[test]
fn tools_outside_the_project_are_refused() {
    let mut f = Fixture::new();

    for tool in ["file.open", "file.new", "file.new_from_template", "run.run"] {
        let reply = f.call(tool, Value::Null).expect("answered at once");

        assert!(reply.is_err(), "{tool}");
    }

    // Refused before anything else: nothing is listed.
    assert!(f.state.assistant.activity.turns().is_empty());
    assert!(!f.state.build.is_active());
}

#[test]
fn quitting_and_saving_held_changes_are_refused() {
    let mut f = Fixture::new();
    let quit = f.call("file.quit", Value::Null).expect("answered at once");

    assert!(quit.unwrap_err().contains("ends Chassis"));

    f.ok(
        "add_widget",
        add_button("add a Help button", "HelpButton", "Help"),
    );
    assert!(f.state.assistant.review.is_pending());

    let save = f.call("file.save", Value::Null).expect("answered at once");

    assert!(save.unwrap_err().contains("review"));
    assert!(f.state.assistant.review.is_pending());
}

#[test]
fn deleting_a_form_asks_the_person_first() {
    let mut f = Fixture::new();

    f.review(false);
    f.ok(
        "create_form",
        json!({ "request": "add About", "name": "AboutDialog" }),
    );
    assert!(f.has("AboutDialog"));
    f.state.drawer_selection = Some((ResourceKind::Forms, "AboutDialog".into()));

    // Cancel, the default, keeps it, and tells the assistant.
    let (mut call, mut answer) = ToolCall::new("project.delete_resource".into(), Value::Null);

    call.client = Some("Claude Code".into());
    f.engine.sender().post(EventTarget::ApplicationOnly, call);
    f.settle();
    assert!(matches!(answer.try_recv(), Err(TryRecvError::Empty)));

    let alert = f.engine.widgets().top_modal().expect("an alert asks");
    let parts = f
        .engine
        .widgets()
        .get_as::<Alert>(alert)
        .unwrap()
        .typed_parts();
    let title = f
        .engine
        .widgets()
        .get_as::<Text>(parts.title)
        .unwrap()
        .get_text();

    assert_eq!(title, "Claude Code wants to delete the form AboutDialog");
    f.click(parts.buttons[1]);
    assert!(f.has("AboutDialog"));
    assert!(answer.try_recv().unwrap().unwrap_err().contains("declined"));

    // Delete deletes it, as one undo step.
    let (call, mut answer) = ToolCall::new("project.delete_resource".into(), Value::Null);

    f.engine.sender().post(EventTarget::ApplicationOnly, call);
    f.settle();

    let alert = f.engine.widgets().top_modal().expect("an alert asks");
    let delete = f
        .engine
        .widgets()
        .get_as::<Alert>(alert)
        .unwrap()
        .typed_parts()
        .buttons[0];

    f.click(delete);
    assert!(!f.has("AboutDialog"));
    assert_eq!(
        answer.try_recv().unwrap().unwrap()["deleted"],
        "AboutDialog"
    );

    // The deletion is listed under its call, and its Undo brings the form back.
    let (turn, call) = f.state.assistant.activity.last_call().unwrap();

    assert!(f.state.assistant.activity.turns()[turn].can_undo_call(call));
    f.run(move |state, ui| assert_eq!(activity::undo(state, ui, turn, Some(call)), 1));
    assert!(f.has("AboutDialog"));
}

#[test]
fn a_catalog_edit_is_listed_with_its_own_undo() {
    let mut f = Fixture::new();

    f.review(false);
    f.ok(
        "form.add_widget",
        json!({ "type": "Button", "name": "OtherButton", "x": 40, "y": 40 }),
    );
    assert!(f.has("OtherButton"));
    assert!(f.last_step().unwrap().starts_with(tools_write::UNDO_PREFIX));

    let turn = &f.state.assistant.activity.turns()[0];

    assert!(turn.can_undo_call(0));
    f.run(|state, ui| assert_eq!(activity::undo(state, ui, 0, Some(0)), 1));
    assert!(!f.has("OtherButton"));
}

#[test]
fn a_tool_run_outside_a_call_is_still_one_undo_step() {
    let mut f = Fixture::new();

    f.run(|state, ui| {
        let reply = super::run_tool(
            state,
            ui,
            "add_widget",
            &add_button("add Help", "HelpButton", "Help"),
        );

        assert_eq!(reply.unwrap()["undo_step"], "Assistant: add Help");
    });
    assert!(f.has("HelpButton"));
    assert_eq!(
        f.last_step().as_deref(),
        Some(tools_write::undo_name("add Help", "add_widget").as_str())
    );
}
