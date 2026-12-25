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

//! The screenshots of the chat, on the mockup's fictional contacts project.  A scripted
//! provider answers in place of a model, and the key is a sample kept in memory, so nothing is
//! sent and the system's keychain is not touched.  The changes it makes are real ones, made
//! through the assistant's tools.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chassis::app::{self, ChassisState};
use chassis::assistant::keychain::{ApiKey, KeyStore};
use chassis::assistant::provider::{
    Call, Claude, End, Message, PendingReply, Progress, Provider, Reply, Request,
};
use chassis::assistant::settings::ReviewChanges;
use chassis::project_drawer::ResourceKind;
use pushrod::form::SymbolKind;
use pushrod_sdl2::Sdl2Backend;
use pushrod_widgets::tab_view::TabView;
use pushrod_widgets::text_area::TextArea;
use serde_json::{Value, json};

use super::choose;
use crate::sample::{SAMPLE_OK_BUTTON, sample_project, sample_resources};
use crate::tutorial::Tutorial;
use crate::{click, open_window, save_window};

/// How long a step of the conversation may take.
const PATIENCE: Duration = Duration::from_secs(20);

/// A provider that follows the mockup's conversation.
#[derive(Debug)]
struct Sample;

/// Returns a reply that calls one tool.
///
/// # Arguments
///
/// * `name` - The tool.
/// * `arguments` - Its arguments.
///
/// # Returns
///
/// The reply.
fn call(name: &str, arguments: Value) -> Reply {
    Reply {
        message: Value::Null,
        calls: vec![Call {
            id: "sample".to_string(),
            name: name.to_string(),
            arguments: Ok(arguments),
        }],
        end: End::Tools,
    }
}

impl Provider for Sample {
    fn account(&self) -> &str {
        "sample"
    }

    fn receiver(&self) -> &str {
        "Sample Models"
    }

    fn key_page(&self) -> &str {
        "https://example.com/keys"
    }

    fn reply<'a>(
        &'a self,
        _key: &'a ApiKey,
        request: &'a Request,
        progress: &'a mut dyn FnMut(Progress<'_>),
    ) -> PendingReply<'a> {
        let sent = request
            .messages
            .iter()
            .filter(|message| matches!(message, Message::User(_)))
            .count();
        let ran = matches!(request.messages.last(), Some(Message::Results(_)));

        Box::pin(async move {
            Ok(match (sent, ran) {
                (1, false) => call(
                    "add_widget",
                    json!({ "request": "", "type": "Button", "name": "HelpButton", "x": 22,
                            "y": 220, "width": 86, "height": 28,
                            "properties": { "text": "Help" } }),
                ),
                (1, true) => {
                    progress(Progress::Text(
                        "Added a button named HelpButton at the bottom left, aligned with Cancel \
                         and OK.",
                    ));
                    Reply {
                        message: Value::Null,
                        calls: Vec::new(),
                        end: End::Done,
                    }
                }
                (_, false) => call(
                    "set_handler",
                    json!({ "widget": "OkButton", "event": "Clicked",
                            "body": "ui.close_form();" }),
                ),
                // The picture is taken while the reply is still being written.
                (_, true) => std::future::pending().await,
            })
        })
    }
}

/// A keychain in memory, with a sample key or without one.
#[derive(Debug)]
struct SampleKeys(Option<ApiKey>);

impl KeyStore for SampleKeys {
    fn load(&self, _account: &str) -> Result<Option<ApiKey>, String> {
        Ok(self.0.clone())
    }

    fn save(&self, _account: &str, _key: &ApiKey) -> Result<(), String> {
        Ok(())
    }

    fn remove(&self, _account: &str) -> Result<(), String> {
        Ok(())
    }
}

/// Runs frames until something is so, then a few more to lay it out.
///
/// # Arguments
///
/// * `window` - The window.
/// * `so` - Tells whether it is so.
///
/// # Errors
///
/// A message when it takes too long.
fn until(
    window: &mut Tutorial<Sdl2Backend>,
    so: impl Fn(&ChassisState) -> bool,
) -> Result<(), String> {
    let end = Instant::now() + PATIENCE;

    while !so(&window.state) {
        if Instant::now() > end {
            return Err("the chat took too long".to_string());
        }

        std::thread::sleep(Duration::from_millis(5));
        window.settle();
    }

    window.settle();
    Ok(())
}

/// Types a message in the chat and clicks **Send**.
///
/// # Arguments
///
/// * `window` - The window.
/// * `text` - The message.
///
/// # Errors
///
/// A message when the chat has no text area.
fn send(window: &mut Tutorial<Sdl2Backend>, text: &str) -> Result<(), String> {
    let chat = window.state.ids.inspector.chat;

    window
        .engine
        .widgets()
        .get_as_mut::<TextArea>(chat.input)
        .ok_or("the chat has no text area")?
        .set_text(text);
    chassis::assistant::chat::show(window.engine.widgets(), &window.state);
    click(&mut window.engine, &mut window.state, chat.send);
    window.settle();
    Ok(())
}

/// Selects the sample dialog's OK button.
///
/// # Arguments
///
/// * `window` - The window.
fn select_ok(window: &mut Tutorial<Sdl2Backend>) {
    if let Some(ok) = window
        .state
        .designer
        .form()
        .and_then(|form| form.id(SAMPLE_OK_BUTTON))
    {
        window.engine.widgets().set_design_selection(&[ok]);
        window.settle();
    }
}

/// Renders the chat.
///
/// # Arguments
///
/// * `path` - Where to save the PNG.
/// * `folder` - An empty folder for the project.
/// * `with_key` - `true` for the mockup's conversation; `false` for the notice and the field for
///   the key, as they are before one is entered.
///
/// # Errors
///
/// A message if the project, the window, or the file fails.
pub fn render(path: &str, folder: &Path, with_key: bool) -> Result<(), String> {
    let mut window = open_window(folder)?;
    let mut resources = sample_resources();

    resources.add_symbol(SymbolKind::Id, SAMPLE_OK_BUTTON, "OkButton");
    resources.add_symbol(SymbolKind::Id, SAMPLE_OK_BUTTON - 1, "CancelButton");

    let project = sample_project(folder, &resources)?;

    app::set_project(&mut window.state, &mut window.engine, project);
    app::open_resource(
        &mut window.state,
        &mut window.engine,
        ResourceKind::Forms,
        "ContactDialog",
    );
    window.settle();

    window.state.settings.assistant.review_changes = ReviewChanges::Off;

    // The notice names the real provider; without a key it is never asked.
    let provider: Arc<dyn Provider> = if with_key {
        Arc::new(Sample)
    } else {
        Arc::new(Claude::new())
    };
    let key = ApiKey::new("sample-key").filter(|_| with_key);

    window
        .state
        .assistant
        .chat
        .set_service(provider, Arc::new(SampleKeys(key)));

    let item = window.state.assistant.chat_item;

    choose(&mut window, item)?;
    select_ok(&mut window);

    if with_key {
        until(&mut window, |state| state.assistant.chat.is_on())?;
        send(&mut window, "Add a Help button at the bottom left")?;
        until(&mut window, |state| !state.assistant.chat.is_replying())?;
        select_ok(&mut window);
        send(
            &mut window,
            "When OK is clicked, check that the e-mail contains an @",
        )?;
        until(&mut window, |state| {
            state
                .assistant
                .activity
                .current()
                .is_some_and(|turn| turn.calls.iter().any(|call| call.tool == "set_handler"))
        })?;

        // Writing the handler showed the Code tab; the picture shows the form.
        let tabs = window.state.ids.editor_tabs.tabs;

        if let Some(tabs) = window.engine.widgets().get_as_mut::<TabView>(tabs) {
            tabs.select_page(0);
        }
    }

    // The text's height is known once it has been drawn.
    window.settle();
    window.settle();
    save_window(&mut window, path)
}
