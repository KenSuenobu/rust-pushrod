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
use pushrod::form::{FormValue, Property, SymbolKind};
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
use super::server::{ClientConnected, LIST_TOOLS, ToolCall, ToolReply};
use super::settings::{
    AssistantSettings, ConfirmDestructive, DEFAULT_ADDRESS, EXPOSED, KeepLog, ReviewChanges,
    ToolGroup, ToolGroups, Validation,
};
use super::{policy, review, tools_write};
use crate::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use crate::project::{new_project, open_project};
use crate::project_drawer::ResourceKind;

/// Work to run in the window, with its `Ui` handle.
type Work = Box<dyn FnOnce(&mut ChassisState, &mut Ui<ChassisState>) + Send>;

/// Work posted to the window, run once.
struct Run(Mutex<Option<Work>>);

/// The window with a new project open on its form `MainWindow`, and a client connected.
pub(super) struct Fixture {
    /// Keeps the project's folder.
    _dir: TempDir,
    /// The engine.
    pub(super) engine: Engine<ChassisState>,
    /// The application state.
    pub(super) state: ChassisState,
}

impl Fixture {
    /// Creates a project, opens it, and connects a client named `Claude Code`.
    ///
    /// # Returns
    ///
    /// The fixture.
    pub(super) fn new() -> Self {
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
    pub(super) fn settle(&mut self) {
        let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut backend);
            self.engine.advance(Instant::now(), &mut self.state);
        }
    }

    /// Runs work in the window, with its `Ui` handle.
    ///
    /// # Arguments
    ///
    /// * `work` - The work.
    pub(super) fn run(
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
    ///
    /// # Arguments
    ///
    /// * `name` - The name.
    ///
    /// # Returns
    ///
    /// `true` when it has.
    pub(super) fn has(&self, name: &str) -> bool {
        self.state.resources.as_ref().is_some_and(|file| {
            file.symbols
                .iter()
                .any(|s| s.kind == SymbolKind::Id && s.name == name)
                || file.form(name).is_some()
        })
    }

    /// Returns the undo history's last step.
    ///
    /// # Returns
    ///
    /// Its name; `None` when there is none.
    pub(super) fn last_step(&self) -> Option<String> {
        self.engine.undo_stack().undo_description()
    }

    /// Returns the person's assistant settings, to change them.
    fn settings(&mut self) -> &mut AssistantSettings {
        &mut self.state.settings.assistant
    }

    /// Turns review mode on or off.
    ///
    /// # Arguments
    ///
    /// * `on` - Whether forms and code are reviewed.
    pub(super) fn review(&mut self, on: bool) {
        self.settings().review_changes = ReviewChanges::of(on, on);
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
    ///
    /// # Arguments
    ///
    /// * `id` - The widget.
    pub(super) fn click(&mut self, id: WidgetId) {
        self.settle();

        let origin = self.engine.widgets().absolute_origin(id);
        let extent = self.engine.widgets().get(id).unwrap().get_size();

        self.click_at(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        );
    }

    /// Returns the status bar's fields' text, left to right, the message last.
    ///
    /// # Returns
    ///
    /// The texts.
    pub(super) fn status(&mut self) -> Vec<String> {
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
///
/// # Arguments
///
/// * `request` - The request's name.
/// * `name` - The button's name.
/// * `text` - The button's text.
///
/// # Returns
///
/// The arguments of `add_widget`.
pub(super) fn add_button(request: &str, name: &str, text: &str) -> Value {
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

    let rows = panel::rows(&f.state.assistant.activity, &f.state.assistant.review, true);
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

    // The list draws a link for each turn that can still be undone; its calls are one step.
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
                undo: UndoLink::None
            },
            &RowKind::Turn {
                turn: 1,
                undo: UndoLink::Available
            },
            &RowKind::Call {
                turn: 1,
                call: 0,
                undo: UndoLink::None
            },
        ]
    );
}

#[test]
fn each_change_of_a_turn_is_undone_on_its_own() {
    let mut f = Fixture::new();

    f.review(false);
    f.settings().group_turns = false;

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
    f.settings().group_turns = false;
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
    f.settings().group_turns = false;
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
    f.settings().group_turns = false;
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
    f.settings().group_turns = false;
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

impl Fixture {
    /// Returns the open alert's title and its buttons; `None` when none asks.
    fn alert(&mut self) -> Option<(String, Vec<WidgetId>)> {
        let alert = self.engine.widgets().top_modal()?;
        let ask = self.state.ids.assistant_ask;

        if alert == ask.root {
            let title = self.engine.widgets().get_as::<Text>(ask.title)?.get_text();

            return Some((title, vec![ask.cancel, ask.go_on]));
        }

        let cache = self.engine.widgets();
        let parts = cache.get_as::<Alert>(alert)?.typed_parts();
        let title = cache.get_as::<Text>(parts.title)?.get_text();

        Some((title, parts.buttons))
    }

    /// Clicks a button of the open alert.
    fn choose(&mut self, button: usize) {
        let (_, buttons) = self.alert().expect("an alert asks");

        self.click(buttons[button]);
    }

    /// Returns the names of the tools a client is told of.
    fn listed(&mut self) -> Vec<String> {
        self.ok(LIST_TOOLS, Value::Null)
            .as_array()
            .expect("a list of names")
            .iter()
            .map(|name| name.as_str().unwrap().to_string())
            .collect()
    }

    /// Adds a group box named `Group` with a button inside, with review off.
    fn add_tree(&mut self) {
        self.review(false);
        self.ok(
            "add_widget",
            json!({ "request": "add a group", "type": "Panel", "name": "Group", "x": 8, "y": 8,
                    "width": 200, "height": 100 }),
        );
        self.ok(
            "add_widget",
            json!({ "request": "add a group", "type": "Button", "name": "InsideButton",
                    "parent": "Group", "x": 8, "y": 8 }),
        );
    }
}

/// A call that deletes the widget [`Fixture::add_tree`] adds.
fn delete_tree() -> Value {
    json!({ "request": "tidy up", "widget": "Group" })
}

#[test]
fn review_can_hold_forms_only_or_code_only() {
    let handler = json!({ "widget": "OkButton", "event": "Clicked",
                          "body": "ui.close();" });

    for (choice, form_waits, code_waits) in [
        (ReviewChanges::FormsOnly, true, false),
        (ReviewChanges::CodeOnly, false, true),
    ] {
        let mut f = Fixture::new();

        f.review(false);
        f.ok("add_widget", add_button("add OK", "OkButton", "OK"));
        f.settings().review_changes = choice;

        let result = f.ok("add_widget", add_button("add Help", "HelpButton", "Help"));

        assert_eq!(
            result["review"] == review::WAITING,
            form_waits,
            "{choice:?}"
        );
        f.state.assistant.review = review::Review::default();

        let result = f.ok("set_handler", handler.clone());

        assert_eq!(
            result["review"] == review::WAITING,
            code_waits,
            "{choice:?}"
        );
    }
}

#[test]
fn deleting_a_widget_with_others_inside_asks_as_the_setting_says() {
    // (setting, review on, asks)
    for (confirm, review, asks) in [
        (ConfirmDestructive::Always, false, true),
        (ConfirmDestructive::Always, true, true),
        (ConfirmDestructive::OutsideReview, false, true),
        (ConfirmDestructive::OutsideReview, true, false),
        (ConfirmDestructive::Never, false, false),
        (ConfirmDestructive::Never, true, false),
    ] {
        let mut f = Fixture::new();

        f.add_tree();
        f.review(review);
        f.settings().confirm_destructive = confirm;

        let reply = f.call("delete_widget", delete_tree());

        assert_eq!(reply.is_none(), asks, "{confirm:?}, review {review}");
        assert_eq!(f.alert().is_some(), asks, "{confirm:?}, review {review}");

        if asks {
            assert!(f.has("Group"));
            f.choose(0);
        }

        assert!(!f.has("Group") && !f.has("InsideButton"));
        assert_eq!(f.state.assistant.review.is_pending(), review);
    }
}

#[test]
fn a_menu_deletion_that_cannot_wait_for_review_asks_outside_review() {
    for tool in ["edit.delete", "edit.cut"] {
        let mut f = Fixture::new();

        f.add_tree();
        f.review(true);
        f.settings().confirm_destructive = ConfirmDestructive::OutsideReview;
        f.run(|state, ui| {
            let object = crate::commands::catalog::find_widget(state, "Group").unwrap();
            let group = state.designer.form().unwrap().id(object).unwrap();

            ui.widgets().set_design_selection(&[group]);
        });

        assert!(f.call(tool, Value::Null).is_none(), "{tool}");
        assert!(f.alert().is_some() && f.has("Group"), "{tool}");
        f.choose(0);
        assert!(!f.has("Group"), "{tool}");
    }
}

#[test]
fn a_resource_is_deleted_without_asking_as_the_setting_says() {
    for (confirm, review) in [
        (ConfirmDestructive::Never, false),
        (ConfirmDestructive::Never, true),
        (ConfirmDestructive::OutsideReview, true),
    ] {
        let mut f = Fixture::new();

        f.review(false);
        f.ok(
            "create_form",
            json!({ "request": "add About", "name": "AboutDialog" }),
        );
        f.state.drawer_selection = Some((ResourceKind::Forms, "AboutDialog".into()));
        f.review(review);
        f.settings().confirm_destructive = confirm;

        let result = f.ok("project.delete_resource", Value::Null);

        assert_eq!(result["deleted"], "AboutDialog", "{confirm:?}");
        assert!(f.alert().is_none() && !f.has("AboutDialog"), "{confirm:?}");
        assert_eq!(f.state.assistant.review.is_pending(), review);
    }
}

#[test]
fn deleting_a_single_widget_never_asks() {
    let mut f = Fixture::new();

    f.add_tree();
    f.ok(
        "delete_widget",
        json!({ "request": "tidy up", "widget": "InsideButton" }),
    );
    assert!(!f.has("InsideButton"));
}

#[test]
fn a_turn_is_one_undo_step_unless_the_setting_is_off() {
    for (grouped, steps) in [(true, 1), (false, 3)] {
        let mut f = Fixture::new();

        f.review(false);
        f.settings().group_turns = grouped;

        let before = f.engine.undo_stack().undo_len();

        for name in ["OneButton", "TwoButton", "ThreeButton"] {
            f.ok("add_widget", add_button("add three", name, "Go"));
        }

        assert_eq!(f.engine.undo_stack().undo_len(), before + steps);

        // Edit ▸ Undo takes back the whole turn, or its last change.
        f.engine.undo(&mut f.state);
        f.settle();
        assert_eq!(f.has("OneButton"), !grouped);
        assert!(!f.has("ThreeButton"));
        f.engine.redo(&mut f.state);
        f.settle();
        assert!(f.has("OneButton") && f.has("ThreeButton"));
    }
}

#[test]
fn applying_a_review_follows_the_undo_setting() {
    for (grouped, steps) in [(true, 1), (false, 2)] {
        let mut f = Fixture::new();

        f.settings().group_turns = grouped;

        let before = f.engine.undo_stack().undo_len();

        for name in ["OneButton", "TwoButton"] {
            f.ok("add_widget", add_button("add two", name, "Go"));
        }

        f.run(|state, ui| {
            review::apply(state, ui);
        });
        assert_eq!(f.engine.undo_stack().undo_len(), before + steps);
        assert!(f.has("OneButton") && f.has("TwoButton"));
    }
}

#[test]
fn only_the_tools_offered_are_listed_and_run() {
    let mut f = Fixture::new();

    f.review(false);
    assert!(f.listed().contains(&"add_widget".to_string()));

    f.settings().tool_groups = ToolGroups::of(&[ToolGroup::Read]);

    let listed = f.listed();

    assert!(listed.contains(&"get_form".to_string()));

    for tool in [
        "add_widget",
        "set_string",
        "set_handler",
        "build",
        "view.render_form",
    ] {
        assert!(!listed.contains(&tool.to_string()), "{tool}");
    }

    let refused = f
        .call("add_widget", add_button("add Help", "HelpButton", "Help"))
        .expect("answered at once")
        .unwrap_err();

    assert!(refused.contains("turned off"), "{refused}");
    assert!(!f.has("HelpButton"));
    f.ok("get_form", json!({}));
}

#[test]
fn an_unknown_type_or_property_is_refused_or_marked() {
    let gauge = json!({ "request": "add a gauge", "type": "acme.gauge", "name": "SpeedGauge",
                        "x": 8, "y": 8, "properties": { "needle": 40 } });
    let mut f = Fixture::new();

    f.review(false);

    let refused = f.call("add_widget", gauge.clone()).unwrap().unwrap_err();

    assert!(refused.contains("not a widget type"), "{refused}");
    assert!(!f.has("SpeedGauge"));

    f.settings().validation = Validation::Lenient;

    let changes = f.ok("add_widget", gauge)["changes"].clone();

    assert_eq!(changes[0]["type"], "acme.gauge");
    assert_eq!(changes[0]["unknown"], true);
    assert_eq!(changes[1]["property"], "needle");
    assert_eq!(changes[1]["unknown"], true);

    // It is in the file as it was given, and the form still draws, and opens again.
    let stored = |f: &Fixture| {
        f.state
            .resources
            .as_ref()
            .unwrap()
            .objects
            .iter()
            .find(|object| object.type_name == "acme.gauge")
            .cloned()
    };
    let object = stored(&f).expect("the gauge");

    assert_eq!(
        object.properties,
        [Property::named("needle", FormValue::Int(40))]
    );
    f.ok("view.render_form", json!({}));
    f.settings().validation = Validation::Strict;
    f.ok("form.open", json!({ "name": "MainWindow" }));
    assert!(f.state.designer.form().is_some());

    // A known property's value is still checked, and nothing unknown is taken any more.
    let set = |name: &str, value: Value| json!({ "request": "change", "widget": "SpeedGauge", "properties": { name: value } });

    assert!(
        f.call("set_properties", set("needle", json!(1)))
            .unwrap()
            .is_err()
    );
    f.settings().validation = Validation::Lenient;
    assert!(
        f.call("set_properties", set("enabled", json!("x")))
            .unwrap()
            .is_err()
    );

    let changed = f.ok("set_properties", set("needle", json!(55)));

    assert_eq!(changed["changes"][0]["old"], 40);

    // Undo takes the gauge away with the rest of its turn.
    f.run(|state, ui| {
        activity::undo(state, ui, 0, None);
    });
    assert!(stored(&f).is_none());
}

#[test]
fn a_described_form_may_have_unknown_parts_when_lenient() {
    let mut f = Fixture::new();
    let form = json!({ "request": "a dashboard", "form": "MainWindow", "widgets": [
        { "type": "acme.gauge", "name": "SpeedGauge", "properties": { "needle": 40 } },
        { "type": "Button", "name": "GoButton", "properties": { "sparkle": true } },
    ] });

    f.review(false);
    f.settings().confirm_destructive = ConfirmDestructive::Never;
    assert!(f.call("apply_form", form.clone()).unwrap().is_err());
    f.settings().validation = Validation::Lenient;
    f.ok("apply_form", form);
    assert!(f.has("SpeedGauge") && f.has("GoButton"));
}

#[test]
fn files_are_read_from_the_project_and_the_listed_folders_only() {
    let shared = TempDir::new().unwrap();
    // The system's temporary folder may be a link; the tools follow none out of a folder.
    // storage-check: allow (a test's own files, written behind Chassis's back)
    let folder = shared.path().canonicalize().unwrap();
    let note = folder.join("note.txt");

    // storage-check: allow (a test's own files, written behind Chassis's back)
    std::fs::write(&note, "remember").unwrap();

    let mut f = Fixture::new();
    let read = |path: &std::path::Path| json!({ "path": path });

    assert!(
        f.ok("read_file", json!({ "path": "Cargo.toml" }))["text"]
            .as_str()
            .unwrap()
            .contains("[package]")
    );

    let refused = f.call("read_file", read(&note)).unwrap().unwrap_err();

    assert!(refused.contains("outside the folders"), "{refused}");
    f.settings().folders = vec![folder.clone()];
    assert_eq!(f.ok("read_file", read(&note))["text"], "remember");
    assert_eq!(
        f.ok("read_file", read(&folder))["entries"][0]["name"],
        "note.txt"
    );
}

#[test]
fn the_build_tool_runs_only_the_listed_commands() {
    let mut f = Fixture::new();
    let refused = f
        .call("build", json!({ "command": "cargo --version" }))
        .expect("refused at once")
        .unwrap_err();

    assert!(refused.contains("cargo --version"), "{refused}");
    assert!(!f.state.build.is_active());

    f.settings().commands = vec!["cargo --version".into()];
    assert!(
        f.call("build", json!({ "command": "cargo --list" }))
            .unwrap()
            .is_err()
    );

    let (call, mut answer) = ToolCall::new("build".into(), json!({ "command": "cargo --version" }));

    f.engine.sender().post(EventTarget::ApplicationOnly, call);

    let result = (0..600)
        .find_map(|_| {
            f.settle();
            std::thread::sleep(std::time::Duration::from_millis(50));
            answer.try_recv().ok()
        })
        .expect("the command ends")
        .unwrap();

    assert_eq!(result["exit_code"], 0, "{result}");
    assert!(result["output"].to_string().contains("cargo"), "{result}");
}

#[test]
fn listening_beyond_this_computer_without_a_token_asks_every_time() {
    let mut f = Fixture::new();

    f.settings().address = "0.0.0.0".parse().unwrap();
    f.settings().require_token = false;

    for _ in 0..2 {
        f.run(|state, ui| super::request_connections(state, ui, true));
        assert_eq!(f.alert().expect("an alert asks").0, EXPOSED.title);
        f.choose(0);
        assert!(!f.state.assistant.is_listening());
        assert!(!f.state.settings.assistant.allow_connections);
    }

    // Chassis doesn't start it by itself either.
    f.settings().allow_connections = true;
    super::restore(&mut f.state, &mut f.engine);
    assert!(!f.state.assistant.is_listening());

    // Going on listens; here on this computer only, so the test opens nothing.
    f.run(|state, ui| super::request_connections(state, ui, true));
    f.settings().address = DEFAULT_ADDRESS;
    f.choose(1);
    assert!(f.state.assistant.is_listening());

    // With the token, it does not ask.
    f.state.assistant.stop();
    f.settings().require_token = true;
    f.run(|state, ui| super::request_connections(state, ui, true));
    assert!(f.alert().is_none() && f.state.assistant.is_listening());
    f.state.assistant.stop();
}

#[test]
fn the_indicator_can_be_hidden() {
    let mut f = Fixture::new();
    let shown = |f: &mut Fixture| {
        f.status()
            .iter()
            .any(|s| s.starts_with("Assistant connected"))
    };

    assert!(shown(&mut f));
    f.settings().show_indicator = false;
    f.run(|state, ui| panel::refresh(state, ui));
    assert!(!shown(&mut f));
    assert!(panel::indicator(f.engine.widgets(), &f.state).is_none());
}

#[test]
fn the_log_is_kept_as_the_setting_says() {
    let listed = |f: &Fixture| {
        panel::rows(
            &f.state.assistant.activity,
            &f.state.assistant.review,
            f.state.settings.assistant.keep_log != KeepLog::Off,
        )
        .len()
    };
    let mut f = Fixture::new();

    f.review(false);
    f.settings().keep_log = KeepLog::Off;
    f.ok("add_widget", add_button("add One", "OneButton", "One"));
    f.ok("add_widget", add_button("add Two", "TwoButton", "Two"));
    assert!(f.state.assistant.activity.turns()[0].calls.is_empty());
    assert_eq!(listed(&f), 0);

    // Only a log kept with the workspace is saved, and comes back with the project.
    for (keep, saved) in [(KeepLog::Session, 0), (KeepLog::Workspace, 1)] {
        let mut f = Fixture::new();
        let root = f._dir.path().join("sample-app");

        f.review(false);
        f.settings().keep_log = keep;
        f.ok("add_widget", add_button("add One", "OneButton", "One"));
        assert_eq!(listed(&f), 2);
        app::set_project(&mut f.state, &mut f.engine, open_project(&root).unwrap());

        let remembered = f.state.settings.project(&root);

        assert_eq!(remembered.map_or(0, |p| p.log.len()), saved, "{keep:?}");
        assert_eq!(f.state.assistant.activity.turns().len(), 1);
    }
}

#[test]
fn the_limits_are_the_persons() {
    let mut f = Fixture::new();

    f.review(false);
    f.settings().max_calls = 2;
    f.settings().max_picture = 100;

    for name in ["OneButton", "TwoButton"] {
        f.ok("add_widget", add_button("add buttons", name, "Go"));
    }

    assert!(
        f.call("add_widget", add_button("add buttons", "ThreeButton", "Go"))
            .unwrap()
            .is_err()
    );
    f.ok("add_widget", add_button("three more", "ThreeButton", "Go"));
    f.settings().max_calls = 200;
    assert!(
        f.call("view.render_form", json!({ "max_size": 101 }))
            .unwrap()
            .is_err()
    );
    f.ok("view.render_form", json!({ "max_size": 100 }));
}

#[test]
fn a_project_tightens_the_settings_and_never_loosens_them() {
    let mut f = Fixture::new();
    let root = f._dir.path().join("sample-app");
    let open = |f: &mut Fixture, rules: &str| {
        // storage-check: allow (a test's own files, written behind Chassis's back)
        std::fs::write(root.join(policy::RULES_FILE), rules).unwrap();
        app::set_project(&mut f.state, &mut f.engine, open_project(&root).unwrap());
        f.settle();
    };

    // The person has review off; the project asks for it.
    f.review(false);
    open(
        &mut f,
        "review_changes = \"on\"\ntools = [\"read\", \"edit-forms\"]\n",
    );

    let result = f.ok("add_widget", add_button("add Help", "HelpButton", "Help"));

    assert_eq!(result["review"], review::WAITING);
    assert!(f.call("build", json!({})).unwrap().is_err());
    f.run(|state, ui| {
        review::discard(state, ui);
    });

    // The person has review on; the project can't switch it off.
    f.review(true);
    open(
        &mut f,
        "review_changes = \"off\"\nconfirm_destructive = \"never\"\n",
    );

    let result = f.ok("add_widget", add_button("add Help", "HelpButton", "Help"));

    assert_eq!(result["review"], review::WAITING);
    f.run(|state, ui| {
        review::discard(state, ui);
    });

    // A rule Chassis doesn't know is reported, and the safe defaults apply.
    f.review(false);
    open(&mut f, "reviews = \"on\"\n");
    assert!(
        f.state.message.contains(policy::RULES_FILE),
        "{}",
        f.state.message
    );
    assert_eq!(policy::of(&f.state).review_changes, ReviewChanges::On);
}

#[test]
fn a_project_can_keep_connections_off_while_it_is_open() {
    let mut f = Fixture::new();
    let root = f._dir.path().join("sample-app");
    let rules = root.join(policy::RULES_FILE);

    f.run(|state, ui| super::request_connections(state, ui, true));
    assert!(f.state.assistant.is_listening());

    // storage-check: allow (a test's own files, written behind Chassis's back)
    std::fs::write(&rules, "allow_connections = false\n").unwrap();
    app::set_project(&mut f.state, &mut f.engine, open_project(&root).unwrap());
    assert!(!f.state.assistant.is_listening());
    // The person's own choice stays, so the next project has connections again.
    assert!(f.state.settings.assistant.allow_connections);

    // A client on standard input and output needs no server; its calls are refused too.
    for tool in ["get_form", LIST_TOOLS] {
        let refused = f.call(tool, json!({})).unwrap().unwrap_err();

        assert!(refused.contains(policy::RULES_FILE), "{refused}");
    }

    // storage-check: allow (a test's own files, written behind Chassis's back)
    std::fs::remove_file(&rules).unwrap();
    app::set_project(&mut f.state, &mut f.engine, open_project(&root).unwrap());
    assert!(f.state.assistant.is_listening());
    f.ok("get_form", json!({}));
    f.state.assistant.stop();
}
