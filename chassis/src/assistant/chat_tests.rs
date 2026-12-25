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

//! Tests of the chat, driven headless on a new project: a scripted provider answers instead of
//! a model, and the key is kept in memory instead of the system's keychain, so nothing leaves
//! the computer.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::super::flow_tests::{Fixture, add_button};
use super::super::policy::ProjectRules;
use super::super::provider::{PendingReply, Reply};
use super::*;
use crate::editor_tabs::EditorTab;

/// What the provider does when it is asked for a reply.
enum Step {
    /// Says something, and is done.
    Say(&'static str),
    /// Says something, then calls a tool.
    Call(&'static str, &'static str, Value),
    /// Says something, waits for the test, then says more.
    Wait(&'static str, Arc<Notify>, &'static str),
    /// Fails with a message.
    Fail(&'static str),
    /// Declines with a message.
    Refuse(&'static str),
}

/// A provider that follows a script, and keeps what it was sent.
#[derive(Default)]
struct Script {
    /// What it does next.
    steps: Mutex<VecDeque<Step>>,
    /// The requests it got, oldest first.
    asked: Mutex<Vec<Request>>,
}

impl std::fmt::Debug for Script {
    /// Writes the provider's name.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Script")
    }
}

impl Provider for Script {
    /// Returns the name its key is kept under.
    ///
    /// # Returns
    ///
    /// `sample`.
    fn account(&self) -> &str {
        "sample"
    }

    /// Returns who receives what is sent.
    ///
    /// # Returns
    ///
    /// `Sample Models`.
    fn receiver(&self) -> &str {
        "Sample Models"
    }

    /// Returns where to get a key.
    ///
    /// # Returns
    ///
    /// A page that doesn't exist.
    fn key_page(&self) -> &str {
        "https://example.com/keys"
    }

    /// Takes the script's next step.
    ///
    /// # Arguments
    ///
    /// * `key` - The key, which must be the sample one.
    /// * `request` - The request, which is kept.
    /// * `progress` - Called with the step's text.
    ///
    /// # Returns
    ///
    /// The step's reply.
    fn reply<'a>(
        &'a self,
        key: &'a ApiKey,
        request: &'a Request,
        progress: &'a mut dyn FnMut(Progress<'_>),
    ) -> PendingReply<'a> {
        assert_eq!(key.reveal(), "sample-key");
        self.asked.lock().unwrap().push(request.clone());

        let step = self.steps.lock().unwrap().pop_front().expect("a step");
        let count = self.asked.lock().unwrap().len();
        let done = move |end, calls| {
            Ok(Reply {
                message: json!({ "reply": count }),
                calls,
                end,
            })
        };

        Box::pin(async move {
            match step {
                Step::Say(text) => {
                    progress(Progress::Text(text));
                    done(End::Done, Vec::new())
                }
                Step::Call(text, name, arguments) => {
                    progress(Progress::Text(text));
                    progress(Progress::Tool(name));
                    done(
                        End::Tools,
                        vec![Call {
                            id: format!("call-{count}"),
                            name: name.to_string(),
                            arguments: Ok(arguments),
                        }],
                    )
                }
                Step::Wait(text, go_on, rest) => {
                    progress(Progress::Text(text));
                    go_on.notified().await;
                    progress(Progress::Text(rest));
                    done(End::Done, Vec::new())
                }
                Step::Fail(message) => Err(message.to_string()),
                Step::Refuse(message) => done(End::Refused(message.to_string()), Vec::new()),
            }
        })
    }
}

/// A place for the key, in memory, and whether it is locked, so the key can't be removed.
#[derive(Debug, Default)]
struct Keys(Mutex<Option<ApiKey>>, AtomicBool);

impl KeyStore for Keys {
    /// Reads the key.
    ///
    /// # Arguments
    ///
    /// * `account` - Whose key: the script's.
    ///
    /// # Returns
    ///
    /// The key, if one was saved.
    fn load(&self, account: &str) -> Result<Option<ApiKey>, String> {
        assert_eq!(account, "sample");
        Ok(self.0.lock().unwrap().clone())
    }

    /// Keeps the key.
    ///
    /// # Arguments
    ///
    /// * `_account` - Whose key.
    /// * `key` - The key.
    ///
    /// # Returns
    ///
    /// `Ok`, always.
    fn save(&self, _account: &str, key: &ApiKey) -> Result<(), String> {
        *self.0.lock().unwrap() = Some(key.clone());
        Ok(())
    }

    /// Forgets the key.
    ///
    /// # Arguments
    ///
    /// * `_account` - Whose key.
    ///
    /// # Returns
    ///
    /// `Ok`, or a message while it is locked.
    fn remove(&self, _account: &str) -> Result<(), String> {
        if self.1.load(Ordering::Relaxed) {
            return Err("it is locked".into());
        }

        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

/// The window with a new project open, no MCP client, and the chat open over the inspector.
struct Chat {
    /// The window.
    window: Fixture,
    /// The provider.
    script: Arc<Script>,
    /// The key's place.
    keys: Arc<Keys>,
}

impl Chat {
    /// Opens the chat, with a key in the keychain or without one.
    fn new(key: Option<&str>, steps: impl IntoIterator<Item = Step>) -> Self {
        let mut window = Fixture::new();
        let script = Arc::new(Script {
            steps: Mutex::new(steps.into_iter().collect()),
            ..Script::default()
        });
        let keys = Arc::new(Keys(
            Mutex::new(key.and_then(ApiKey::new)),
            AtomicBool::new(false),
        ));

        window.state.assistant.activity.set_client(None);
        window
            .state
            .assistant
            .chat
            .set_service(script.clone(), keys.clone());
        window.review(false);
        window.run(open);

        let mut chat = Self {
            window,
            script,
            keys,
        };

        chat.until(|state| state.assistant.chat.key != KeyState::Waiting);
        chat
    }

    /// Runs frames until something is so; the worker threads need a moment.
    fn until(&mut self, so: impl Fn(&ChassisState) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);

        while !so(&self.window.state) {
            assert!(Instant::now() < end, "it never happened");
            std::thread::sleep(Duration::from_millis(2));
            self.window.settle();
        }

        self.window.settle();
    }

    /// Returns the pane's widgets.
    fn ids(&self) -> ChatIds {
        self.window.state.ids.inspector.chat
    }

    /// Types a message and clicks **Send**.
    fn send(&mut self, text: &str) {
        let ids = self.ids();
        let text = text.to_string();

        self.window.run(move |state, ui| {
            ui.get_mut::<TextArea>(ids.input).unwrap().set_text(&text);
            show(ui.widgets(), state);
        });
        self.window.click(ids.send);
    }

    /// Sends a message, and waits for the reply to end.
    fn ask(&mut self, text: &str) {
        self.send(text);
        self.until(|state| !state.assistant.chat.is_replying());
    }

    /// Sends a message whose reply is still being written: the provider waits.
    fn begin(&mut self, text: &str) {
        self.send(text);
        self.until(|state| {
            let shown = &state.assistant.chat.shown;

            shown.last().is_some_and(|reply| !reply.text.is_empty())
        });
    }

    /// Posts a tool call, of the reply being written or of an MCP client, that must succeed.
    fn call(&mut self, of_reply: bool, name: &str, arguments: Value) {
        let (mut call, mut answer) = ToolCall::new(name.into(), arguments);

        call.chat = of_reply.then_some(self.window.state.assistant.chat.runs);
        self.window
            .engine
            .sender()
            .post(EventTarget::ApplicationOnly, call);
        self.window.settle();
        answer.try_recv().unwrap().unwrap();
    }

    /// Returns what the provider was sent.
    fn asked(&self) -> Vec<Request> {
        self.script.asked.lock().unwrap().clone()
    }

    /// Returns the last message shown.
    fn last(&self) -> &Shown {
        self.window.state.assistant.chat.shown.last().unwrap()
    }

    /// Returns what is under the last message.
    fn footer(&self) -> Footer {
        footer(&self.window.state, self.last())
    }

    /// Returns the last message's widget.
    fn view(&mut self) -> (WidgetId, WidgetId) {
        let list = self.ids().list;
        let cache = self.window.engine.widgets();
        let content = cache.get_as::<Container>(list).unwrap().content();
        let view = *cache.children_of(content).last().unwrap();
        let view = cache.get_as::<MessageView>(view).unwrap();

        (view.first, view.second)
    }

    /// Returns whether a widget is hidden.
    fn hidden(&mut self, id: WidgetId) -> bool {
        self.window.engine.widgets().get(id).unwrap().is_hidden()
    }

    /// Returns a text widget's text.
    fn text(&mut self, id: WidgetId) -> String {
        let cache = self.window.engine.widgets();

        cache.get_as::<Text>(id).unwrap().get_text()
    }
}

/// Returns a step that adds a Help button.
fn add_help() -> Step {
    Step::Call(
        "Adding it.",
        "add_widget",
        add_button("something else", "HelpButton", "Help"),
    )
}

#[test]
fn nothing_is_sent_until_a_key_is_entered() {
    let mut chat = Chat::new(None, [Step::Say("Hello.")]);
    let ids = chat.ids();

    assert!(!chat.window.state.assistant.chat.is_on());
    assert!(chat.hidden(ids.input) && chat.hidden(ids.send) && !chat.hidden(ids.key));
    assert_eq!(chat.text(ids.context), "Your API key:");

    let shown = items(&chat.window.state);

    assert_eq!(shown[0].label, NOTICE_LABEL);
    assert_eq!(
        shown[0].blocks,
        parse_markdown(&notice(chat.script.as_ref()))
    );
    assert!(notice(chat.script.as_ref()).contains("Sample Models"));

    chat.window.run(move |state, ui| {
        ui.get_mut::<TextArea>(ids.input).unwrap().set_text("Hi");
        send(state, ui);
    });
    assert!(chat.asked().is_empty());
    assert!(chat.window.state.assistant.chat.shown.is_empty());

    chat.window.run(move |state, ui| {
        ui.get_mut::<TextField>(ids.key)
            .unwrap()
            .set_text(" sample-key ");
        show(ui.widgets(), state);
    });
    chat.window.click(ids.save);
    chat.until(|state| state.assistant.chat.is_on());

    assert_eq!(*chat.keys.0.lock().unwrap(), ApiKey::new("sample-key"));
    assert!(!chat.hidden(ids.input) && chat.hidden(ids.key));
    // The key does not stay in the field.
    let field = chat.window.engine.widgets().get_as::<TextField>(ids.key);
    assert_eq!(field.unwrap().text(), "");
    assert!(
        chat.window
            .status()
            .contains(&activity::BUILT_IN.to_string())
    );

    // The key alone sends nothing either.
    assert!(chat.asked().is_empty());
    chat.window.click(ids.send);
    chat.until(|state| !state.assistant.chat.is_replying());
    assert_eq!(chat.asked().len(), 1);
}

#[test]
fn a_request_edits_the_form_through_the_same_tools() {
    let mut chat = Chat::new(
        Some("sample-key"),
        [add_help(), Step::Say("Added **HelpButton**.")],
    );

    chat.ask("Add a Help button");

    assert!(chat.window.has("HelpButton"));
    // The reply's calls are one turn, named for the message whatever the model called it.
    assert_eq!(
        chat.window.last_step().as_deref(),
        Some("Assistant: Add a Help button")
    );
    assert_eq!(chat.last().text, "Adding it.\n\nAdded **HelpButton**.");
    assert_eq!(chat.last().status, None);

    let turn = chat.window.state.assistant.activity.current().unwrap();

    assert_eq!(turn.request, "Add a Help button");
    assert_eq!(turn.calls[0].tool, "add_widget");

    let asked = chat.asked();
    let Message::User(sent) = &asked[0].messages[0] else {
        panic!("{:?}", asked[0].messages);
    };

    assert!(sent.starts_with("<context>\nOpen form: MainWindow"));
    assert!(sent.contains("get_form: {"), "{sent}");
    assert!(sent.ends_with("</context>\n\nAdd a Help button"));
    assert_eq!(asked[0].tools, definitions(&policy::of(&chat.window.state)));

    // The next round repeats the first and adds the reply and the result.
    assert_eq!(asked[1].messages[0], asked[0].messages[0]);
    assert_eq!(
        asked[1].messages[1],
        Message::Assistant(json!({ "reply": 1 }))
    );

    let Message::Results(results) = &asked[1].messages[2] else {
        panic!("{:?}", asked[1].messages);
    };

    assert_eq!(results[0].id, "call-1");
    assert!(!results[0].failed && results[0].text.contains("HelpButton"));

    assert_eq!(chat.footer(), Footer::Applied(1));

    let (undo, _) = chat.view();

    chat.window.click(undo);
    assert!(!chat.window.has("HelpButton"));
    assert_eq!(chat.footer(), Footer::Undone);
}

#[test]
fn a_reply_streams_while_the_window_goes_on() {
    let go_on = Arc::new(Notify::new());
    let mut chat = Chat::new(
        Some("sample-key"),
        [Step::Wait("The form ", go_on.clone(), "is a dialog.")],
    );
    let ids = chat.ids();

    chat.send("What is this?");
    assert!(chat.window.state.assistant.chat.is_replying());
    chat.until(|state| {
        let shown = &state.assistant.chat.shown;

        shown.last().is_some_and(|reply| reply.text == "The form ")
    });
    assert_eq!(chat.last().status, None);

    // The window still answers: the person can type the next message, but not send it yet.
    chat.window.run(move |state, ui| {
        ui.get_mut::<TextArea>(ids.input).unwrap().set_text("Next");
        show(ui.widgets(), state);
        assert!(!ui.widgets().get(ids.send).unwrap().is_enabled());
        assert!(ui.widgets().get(ids.stop).unwrap().is_enabled());
    });

    go_on.notify_one();
    chat.until(|state| !state.assistant.chat.is_replying());
    assert_eq!(chat.last().text, "The form is a dialog.");
    assert_eq!(chat.footer(), Footer::None);
}

#[test]
fn changes_wait_for_review_under_their_reply() {
    let mut chat = Chat::new(
        Some("sample-key"),
        [
            add_help(),
            Step::Say("I propose a Help button."),
            Step::Call("", "add_widget", add_button("", "CancelButton", "Cancel")),
            Step::Say("I propose a Cancel button."),
        ],
    );

    chat.window.review(true);
    chat.ask("Add a Help button");
    assert_eq!(chat.footer(), Footer::Waiting(1));

    let (apply, _) = chat.view();

    chat.window.click(apply);
    assert!(chat.window.has("HelpButton"));
    assert_eq!(
        chat.window.last_step().as_deref(),
        Some("Assistant: Add a Help button")
    );
    assert_eq!(chat.footer(), Footer::Applied(1));

    chat.ask("Add a Cancel button");
    assert_eq!(chat.footer(), Footer::Waiting(1));

    let (_, discard) = chat.view();

    chat.window.click(discard);
    assert!(!chat.window.has("CancelButton"));
    assert_eq!(chat.footer(), Footer::None);
}

#[test]
fn apply_credits_each_reply_with_its_own_changes() {
    let mut chat = Chat::new(
        Some("sample-key"),
        [
            add_help(),
            Step::Say("I propose a Help button."),
            Step::Call("", "add_widget", add_button("", "CancelButton", "Cancel")),
            Step::Say("I propose a Cancel button."),
        ],
    );

    chat.window.review(true);
    chat.ask("Add a Help button");
    chat.ask("Add a Cancel button");

    let (apply, _) = chat.view();

    chat.window.click(apply);

    let first = |chat: &Chat| {
        let state = &chat.window.state;

        footer(state, &state.assistant.chat.shown[1])
    };

    assert_eq!(first(&chat), Footer::Applied(1));
    assert_eq!(chat.footer(), Footer::Applied(1));
    assert_eq!(
        chat.window.last_step().as_deref(),
        Some("Assistant: Add a Cancel button")
    );

    let (undo, _) = chat.view();

    chat.window.click(undo);
    assert!(chat.window.has("HelpButton") && !chat.window.has("CancelButton"));
    assert_eq!(first(&chat), Footer::Applied(1));
    assert_eq!(chat.footer(), Footer::Undone);
}

#[test]
fn a_clients_changes_stay_out_of_the_reply() {
    let mut chat = Chat::new(
        Some("sample-key"),
        [Step::Wait("Let me", Arc::new(Notify::new()), " see.")],
    );
    let ids = chat.ids();

    chat.begin("Add a Help button");
    // A client changes the form, then the reply looks at it and changes it too.
    chat.call(
        false,
        "add_widget",
        add_button("add Cancel", "CancelButton", "Cancel"),
    );
    chat.call(true, "get_form", json!({}));
    chat.call(
        true,
        "add_widget",
        add_button("Add a Help button", "HelpButton", "Help"),
    );
    chat.call(
        false,
        "add_widget",
        add_button("add Cancel", "OtherButton", "Other"),
    );

    let turns = chat.window.state.assistant.activity.turns();

    assert_eq!(turns.len(), 2);
    assert_eq!((turns[0].calls.len(), turns[1].calls.len()), (2, 2));
    assert_eq!(chat.footer(), Footer::Applied(1));

    // Stop stops the reply, and leaves the client's turn under way.
    chat.window.click(ids.stop);

    let activity = &chat.window.state.assistant.activity;

    assert!(activity.turns()[0].stopped && !activity.turns()[1].stopped);
    assert!(activity.can_stop());

    let (undo, _) = chat.view();

    chat.window.click(undo);
    assert!(!chat.window.has("HelpButton"));
    assert!(chat.window.has("CancelButton") && chat.window.has("OtherButton"));
}

#[test]
fn stop_keeps_a_request_whose_changes_were_made() {
    let mut chat = Chat::new(
        Some("sample-key"),
        [
            Step::Wait("Let me", Arc::new(Notify::new()), " see."),
            Step::Say("Wider."),
        ],
    );
    let ids = chat.ids();

    chat.begin("Add a Help button");
    chat.call(
        true,
        "add_widget",
        add_button("Add a Help button", "HelpButton", "Help"),
    );
    chat.window.click(ids.stop);
    chat.ask("Make it wider");

    let messages = chat.asked()[1].messages.clone();
    let [Message::User(first), Message::User(second)] = messages.as_slice() else {
        panic!("{messages:?}");
    };

    assert!(first.ends_with("Add a Help button"));
    assert!(second.contains("may already be made"), "{second}");
}

#[test]
fn the_status_bar_says_the_key_is_gone_only_once_it_is() {
    let mut chat = Chat::new(Some("sample-key"), []);

    for (locked, said) in [
        (
            true,
            "The chat's API key could not be removed: it is locked",
        ),
        (false, "The chat's API key was removed"),
    ] {
        chat.keys.1.store(locked, Ordering::Relaxed);
        chat.window.run(remove_key);
        chat.until(|state| state.assistant.chat.key != KeyState::Waiting);
        assert_eq!(chat.window.state.message, said);
        assert_eq!(chat.keys.0.lock().unwrap().is_some(), locked);
    }
}

#[test]
fn stop_ends_the_reply_and_refuses_its_late_calls() {
    let mut chat = Chat::new(
        Some("sample-key"),
        [
            Step::Wait("Let me", Arc::new(Notify::new()), " see."),
            Step::Say("Yes."),
        ],
    );
    let ids = chat.ids();

    chat.begin("Add a Help button");

    let run = chat.window.state.assistant.chat.runs;

    chat.window.click(ids.stop);
    assert!(!chat.window.state.assistant.chat.is_replying());
    assert_eq!(chat.last().problem.as_deref(), Some("Stopped."));

    let (mut late, mut answer) = ToolCall::new(
        "add_widget".into(),
        add_button("Add a Help button", "HelpButton", "Help"),
    );

    late.chat = Some(run);
    chat.window
        .engine
        .sender()
        .post(EventTarget::ApplicationOnly, late);
    chat.window.settle();
    assert_eq!(answer.try_recv().unwrap(), Err(STOPPED.to_string()));
    assert!(!chat.window.has("HelpButton"));

    // Nothing was done for that message, so the next request goes without it.
    chat.ask("Are you there?");
    assert_eq!(chat.asked()[1].messages.len(), 1);
    assert_eq!(chat.last().text, "Yes.");
}

#[test]
fn a_failure_keeps_what_was_done_and_tells_the_model() {
    let mut chat = Chat::new(
        Some("sample-key"),
        [
            add_help(),
            Step::Fail("The service is busy."),
            Step::Say("Done."),
            Step::Refuse("Declined."),
            Step::Say("Sure."),
        ],
    );

    chat.ask("Add a Help button");
    assert_eq!(chat.last().problem.as_deref(), Some("The service is busy."));
    assert_eq!(chat.footer(), Footer::Applied(1));

    chat.ask("Go on");

    let asked = chat.asked();
    let Message::User(sent) = &asked[2].messages[3] else {
        panic!("{:?}", asked[2].messages);
    };

    assert!(sent.contains("broke off"), "{sent}");
    // Every request starts with the one before it.
    assert_eq!(asked[2].messages[..3], asked[1].messages[..]);
    assert_eq!(asked[2].tools, asked[0].tools);

    // A declined message leaves the conversation, so the next one can be answered.
    chat.ask("Something else");
    assert_eq!(chat.last().problem.as_deref(), Some("Declined."));
    chat.ask("Then this");
    assert_eq!(chat.asked()[4].messages.len(), 6);
}

#[test]
fn a_project_that_keeps_assistants_off_sends_nothing() {
    let mut chat = Chat::new(Some("sample-key"), []);
    let ids = chat.ids();

    chat.window.state.assistant.rules = ProjectRules::parse("allow_connections = false").unwrap();
    chat.send("Add a Help button");

    let send = chat.window.engine.widgets().get(ids.send).unwrap();

    assert!(!send.is_enabled());
    assert!(chat.asked().is_empty());
    assert_eq!(items(&chat.window.state).len(), 2);
}

#[test]
fn a_new_chat_and_another_project_start_over_and_the_key_can_go() {
    let mut chat = Chat::new(
        Some("sample-key"),
        [Step::Say("One."), Step::Say("Two."), Step::Say("Three.")],
    );

    chat.ask("First");
    chat.window.run(start_over);
    assert!(chat.window.state.assistant.chat.shown.is_empty());
    chat.ask("Second");
    assert_eq!(chat.asked()[1].messages.len(), 1);

    let project = chat.window.state.project.clone().unwrap();

    chat.window
        .run(move |state, ui| crate::app::set_project(state, ui, project));
    assert!(chat.window.state.assistant.chat.shown.is_empty());
    assert!(chat.window.state.assistant.chat.is_on());

    chat.window.run(remove_key);
    chat.until(|state| state.assistant.chat.key == KeyState::Missing);
    assert_eq!(*chat.keys.0.lock().unwrap(), None);
    assert!(
        !chat
            .window
            .status()
            .contains(&activity::BUILT_IN.to_string())
    );
}

#[test]
fn the_assistant_tab_opens_the_chat_and_close_goes_back() {
    let mut chat = Chat::new(Some("sample-key"), []);
    let ids = chat.ids();
    let tabs = chat.window.state.ids.inspector.tabs;

    assert!(!chat.hidden(ids.root) && chat.hidden(tabs));
    chat.window.click(ids.close);
    assert!(chat.hidden(ids.root) && !chat.hidden(tabs));

    let tab = {
        let view = chat.window.engine.widgets().get_as::<TabView>(tabs);

        view.unwrap().tabs()[InspectorTab::Assistant.index()]
    };

    chat.window.click(tab);
    assert!(!chat.hidden(ids.root) && chat.hidden(tabs));

    // Closing it shows the properties, not an empty page.
    chat.window.click(ids.close);

    let view = chat.window.engine.widgets().get_as::<TabView>(tabs);

    assert_eq!(
        view.unwrap().selected_page(),
        Some(InspectorTab::Properties.index())
    );
}

#[test]
fn the_context_line_follows_the_selection() {
    let mut chat = Chat::new(Some("sample-key"), [add_help(), Step::Say("Added.")]);
    let ids = chat.ids();

    assert_eq!(chat.text(ids.context), "Context: MainWindow");
    // The write tools select what they add.
    chat.ask("Add a Help button");
    assert_eq!(chat.window.state.editor.active(), EditorTab::Designer);
    assert_eq!(chat.text(ids.context), "Context: MainWindow, HelpButton");
}

#[test]
fn the_messages_fit_the_list_and_its_end_stays_in_view() {
    let long = "A sentence that is long enough to wrap in the narrow pane. ";
    let mut chat = Chat::new(
        Some("sample-key"),
        (0..6).map(|_| Step::Say(long)).collect::<Vec<_>>(),
    );
    let ids = chat.ids();

    for _ in 0..6 {
        chat.ask(&long.repeat(3));
    }

    let cache = chat.window.engine.widgets();
    let list = cache.get_as::<Container>(ids.list).unwrap();
    let (content, viewport) = (list.content_size(), list.viewport());

    assert!(content.h > viewport.h, "{content:?} {viewport:?}");
    assert_eq!(content.w, viewport.w);
    assert_eq!(list.scroll_offset().y, content.h as i32 - viewport.h as i32);

    let views = cache.children_of(list.content()).to_vec();
    let mut top = 0;

    for view in views {
        let view = cache.get_as::<MessageView>(view).unwrap();
        let text = cache.get_as::<RichTextView>(view.text).unwrap();

        // Each box is as tall as its text, and starts under the one before it.
        assert_eq!(view.get_origin().y, top);
        assert_eq!(text.get_size().h, text.content_height() + 2);
        top += view.get_size().h as i32 + GAP;
    }
}
