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

//! # Model providers
//!
//! The [chat](super::chat) talks to a model through a [`Provider`]: it hands over the whole
//! conversation and the tools, and gets one reply back, whose text arrives as it is written.
//! [`Claude`] is the first provider, for Anthropic's Claude API.  Another one, or a model that
//! runs on this computer, is another type that implements the trait; the chat knows nothing of
//! any provider's own format.
//!
//! ```mermaid
//! flowchart LR
//!     chat[chat: the conversation so far] -->|Request| provider[Provider::reply]
//!     provider -->|Progress: text, a tool being chosen| chat
//!     provider -->|Reply: Done| finished[The reply is finished]
//!     provider -->|Reply: Tools| run[Chassis runs the calls]
//!     run -->|Message::Results| chat
//! ```
//!
//! A provider never runs a tool.  It returns the [calls](Call) the model asks for, and the chat
//! runs them in the window as an MCP client's.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use anthropic::Client;
use anthropic::error::{ApiErrorKind, CallError, StreamError};
use anthropic::types::beta::messages::{
    BetaBase64ImageSourceMediaType, BetaCacheControl, BetaContentBlockStartEventContentBlock,
    BetaEffortLevel, BetaFallbacksParam, BetaImageBlockParam, BetaMessage, BetaMessageParam,
    BetaMessageStreamEvent, BetaOutputConfig, BetaStopReason, BetaTool, BetaToolInputSchema,
    BetaToolResultBlockParam, BetaToolResultBlockParamContentItem, BetaUserMessageParam,
    MessageCreateParams,
};
use anthropic::types::messages::Model;
use serde_json::Value;

use super::keychain::ApiKey;

/// A tool the model may call.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolDefinition {
    /// Its name in Chassis, such as `form.add_widget`.
    pub name: String,
    /// What it does and when to use it.
    pub description: String,
    /// The JSON schema of its arguments, an object's.
    pub schema: Value,
}

/// One message of the conversation, oldest first in [`Request::messages`].
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// What the person sent, with the context Chassis attached.
    User(String),
    /// A reply, in the provider's own form, which is sent back to it unchanged.
    Assistant(Value),
    /// The results of the calls the reply before it asked for, in the same order.
    Results(Vec<ToolResult>),
}

/// What a tool call answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolResult {
    /// The call's [ID](Call::id).
    pub id: String,
    /// The result, as text the model reads.
    pub text: String,
    /// A picture, as a base64 PNG; `None` for most tools.
    pub png: Option<String>,
    /// The call failed, and `text` says why.
    pub failed: bool,
}

/// All a provider needs for one reply.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    /// What the model is told about Chassis and its part in it.
    pub system: String,
    /// The tools it may call.
    pub tools: Vec<ToolDefinition>,
    /// The conversation so far.  Every request repeats the messages of the one before it
    /// unchanged and adds to their end.
    pub messages: Vec<Message>,
}

/// Something that happened while a reply was being written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress<'a> {
    /// More of the reply's text.
    Text(&'a str),
    /// The model started to write a call of this tool, by its name in Chassis.
    Tool(&'a str),
}

/// A tool call the model asks for.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    /// Pairs the call with its [result](ToolResult::id).
    pub id: String,
    /// The tool's name in Chassis.
    pub name: String,
    /// Its arguments, as a JSON object; the message to answer the model with when they are not
    /// valid JSON.
    pub arguments: Result<Value, String>,
}

/// Why a reply ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// The model has said all it wants to.
    Done,
    /// It waits for the results of its calls.
    Tools,
    /// The provider paused it: send the conversation again, with this reply at its end.
    Continue,
    /// The model declined to answer; the message says so to the person.
    Refused(String),
    /// It ended early; the message says why to the person.
    Cut(String),
}

/// One reply from the model.
#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
    /// The reply in the provider's own form, for [`Message::Assistant`].
    pub message: Value,
    /// The tool calls to run; empty unless `end` is [`End::Tools`].
    pub calls: Vec<Call>,
    /// Why it ended.
    pub end: End,
}

/// A reply that is still being written: its result, or a message for the person.
pub type PendingReply<'a> = Pin<Box<dyn Future<Output = Result<Reply, String>> + 'a>>;

/// A service, or a program on this computer, that runs a model.  The chat calls it on a worker
/// thread with a Tokio runtime, so a reply never blocks the window; dropping the future stops
/// the reply.
pub trait Provider: Send + Sync + fmt::Debug {
    /// Returns the name its key is kept under in the [keychain](super::keychain::KeyStore).
    ///
    /// # Returns
    ///
    /// The name, such as `claude`.
    fn account(&self) -> &str;

    /// Returns who receives what the chat sends, for the notice.
    ///
    /// # Returns
    ///
    /// The name, such as `Anthropic's Claude API`.
    fn receiver(&self) -> &str;

    /// Returns the web page where the person gets a key.
    ///
    /// # Returns
    ///
    /// The address.
    fn key_page(&self) -> &str;

    /// Asks the model for its next reply.
    ///
    /// # Arguments
    ///
    /// * `key` - The person's API key.
    /// * `request` - The conversation and the tools.
    /// * `progress` - Called with the reply's text as it arrives.
    ///
    /// # Returns
    ///
    /// The reply once it has ended; a message for the person when it failed.
    fn reply<'a>(
        &'a self,
        key: &'a ApiKey,
        request: &'a Request,
        progress: &'a mut dyn FnMut(Progress<'_>),
    ) -> PendingReply<'a>;
}

/// The Claude model the chat asks.
const MODEL: Model = Model::ClaudeOpus5_6;

/// The most tokens one reply may have, thinking included.
const MAX_TOKENS: i64 = 64_000;

/// Lets a declined request be answered by another Claude model instead.
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";

/// Anthropic's Claude API, reached through its official SDK.
#[derive(Debug, Clone, Default)]
pub struct Claude {
    /// The client the tests answer; `None` to make one with the person's key.
    client: Option<Client>,
}

impl Claude {
    /// Creates the provider.
    ///
    /// # Returns
    ///
    /// The provider.
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks for a reply; see [`Provider::reply`].
    ///
    /// # Arguments
    ///
    /// * `key` - The person's API key.
    /// * `request` - The conversation and the tools.
    /// * `progress` - Called with the reply's text as it arrives.
    ///
    /// # Returns
    ///
    /// The reply.
    ///
    /// # Errors
    ///
    /// A message for the person.
    async fn ask(
        &self,
        key: &ApiKey,
        request: &Request,
        progress: &mut dyn FnMut(Progress<'_>),
    ) -> Result<Reply, String> {
        let client = match &self.client {
            Some(client) => client.clone(),
            None => Client::builder()
                .api_key(key.reveal())
                .build()
                .map_err(|_| BAD_KEY.to_string())?,
        };
        let params = params(request)?;
        let mut stream = client
            .beta()
            .messages()
            .create_stream(&params)
            .accumulate()
            .await
            .map_err(|error| call_message(&error))?;
        // The text block being written; a later one starts a new paragraph.
        let mut block = None;

        while let Some(event) = stream
            .try_next()
            .await
            .map_err(|error| stream_message(&error))?
        {
            match &event {
                BetaMessageStreamEvent::ContentBlockStart(start) => {
                    if let BetaContentBlockStartEventContentBlock::ToolUse(call) =
                        &start.content_block
                    {
                        progress(Progress::Tool(&tool_name(request, &call.name)));
                    }
                }
                BetaMessageStreamEvent::ContentBlockDelta(delta) => {
                    if let Some(text) = event.text_delta().filter(|text| !text.is_empty()) {
                        if block.is_some_and(|block| block != delta.index) {
                            progress(Progress::Text("\n\n"));
                        }

                        block = Some(delta.index);
                        progress(Progress::Text(text));
                    }
                }
                _ => {}
            }
        }

        let message = stream
            .final_message()
            .await
            .map_err(|error| stream_message(&error))?;

        reply_of(request, message)
    }
}

impl Provider for Claude {
    /// Returns the name its key is kept under.
    ///
    /// # Returns
    ///
    /// `claude`.
    fn account(&self) -> &str {
        "claude"
    }

    /// Returns who receives what the chat sends.
    ///
    /// # Returns
    ///
    /// `Anthropic's Claude API`.
    fn receiver(&self) -> &str {
        "Anthropic's Claude API"
    }

    /// Returns the page of the Claude Console where keys are made.
    ///
    /// # Returns
    ///
    /// The address.
    fn key_page(&self) -> &str {
        "https://platform.claude.com/settings/keys"
    }

    /// Asks Claude for its next reply.
    ///
    /// # Arguments
    ///
    /// * `key` - The person's API key.
    /// * `request` - The conversation and the tools.
    /// * `progress` - Called with the reply's text as it arrives.
    ///
    /// # Returns
    ///
    /// The reply once it has ended; a message for the person when it failed.
    fn reply<'a>(
        &'a self,
        key: &'a ApiKey,
        request: &'a Request,
        progress: &'a mut dyn FnMut(Progress<'_>),
    ) -> PendingReply<'a> {
        Box::pin(self.ask(key, request, progress))
    }
}

/// Returns a tool's name as the Claude API takes it: only letters, digits, `_`, and `-`.
///
/// # Arguments
///
/// * `name` - The name in Chassis, such as `form.add_widget`.
///
/// # Returns
///
/// The name, such as `form-add_widget`.
fn api_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

/// Returns the name in Chassis of a tool the model named.
///
/// # Arguments
///
/// * `request` - The request, with the tools.
/// * `name` - The name the model gave.
///
/// # Returns
///
/// The tool's name; `name` itself when no tool has it, which Chassis then refuses.
fn tool_name(request: &Request, name: &str) -> String {
    request
        .tools
        .iter()
        .find(|tool| api_name(&tool.name) == name)
        .map_or_else(|| name.to_string(), |tool| tool.name.clone())
}

/// Writes a request in the Claude API's form.
///
/// # Arguments
///
/// * `request` - The conversation and the tools.
///
/// # Returns
///
/// The request's parameters.
///
/// # Errors
///
/// A message when a tool's schema or a kept reply is not what the API takes.
fn params(request: &Request) -> Result<MessageCreateParams, String> {
    let messages = request
        .messages
        .iter()
        .map(message_param)
        .collect::<Result<Vec<_>, _>>()?;
    let mut params = MessageCreateParams::new(MODEL, messages, MAX_TOKENS)
        .system(request.system.as_str())
        .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Medium))
        .cache_control(BetaCacheControl::ephemeral())
        .add_beta(FALLBACK_BETA)
        .fallbacks(BetaFallbacksParam::Default);

    for tool in &request.tools {
        let schema = BetaToolInputSchema::try_from(tool.schema.clone())
            .map_err(|error| format!("the tool {} can't be offered: {error}", tool.name))?;

        params = params.add_tool(
            BetaTool::new(api_name(&tool.name), schema)
                .description(tool.description.as_str())
                .eager_input_streaming(true),
        );
    }

    Ok(params)
}

/// Writes one message in the Claude API's form.
///
/// # Arguments
///
/// * `message` - The message.
///
/// # Returns
///
/// The message's parameter.
///
/// # Errors
///
/// A message when a kept reply can't be sent back.
fn message_param(message: &Message) -> Result<BetaMessageParam, String> {
    Ok(match message {
        Message::User(text) => BetaMessageParam::User(BetaUserMessageParam::new(text.as_str())),
        Message::Assistant(reply) => BetaMessageParam::try_from(reply.clone())
            .map_err(|error| format!("an earlier reply can't be sent back: {error}"))?,
        Message::Results(results) => BetaMessageParam::User(BetaUserMessageParam::new(
            results.iter().map(result_param).collect::<Vec<_>>(),
        )),
    })
}

/// Writes a tool's result in the Claude API's form: its picture, if it has one, then its text.
///
/// # Arguments
///
/// * `result` - The result.
///
/// # Returns
///
/// The result's block.
fn result_param(result: &ToolResult) -> BetaToolResultBlockParam {
    let mut items: Vec<BetaToolResultBlockParamContentItem> = Vec::new();

    if let Some(png) = &result.png {
        items.push(
            BetaImageBlockParam::from_base64(png.as_str(), BetaBase64ImageSourceMediaType::Png)
                .into(),
        );
    }

    items.push(BetaToolResultBlockParamContentItem::text(
        result.text.as_str(),
    ));
    BetaToolResultBlockParam::new(result.id.as_str())
        .content(items)
        .is_error(result.failed)
}

/// Reads a finished message: its calls, why it ended, and the form to send it back in.
///
/// # Arguments
///
/// * `request` - The request it answers.
/// * `message` - The message.
///
/// # Returns
///
/// The reply.
///
/// # Errors
///
/// A message when the reply can't be kept.
fn reply_of(request: &Request, message: BetaMessage) -> Result<Reply, String> {
    let end = match &message.stop_reason {
        Some(BetaStopReason::ToolUse) => End::Tools,
        Some(BetaStopReason::PauseTurn) => End::Continue,
        Some(BetaStopReason::EndTurn | BetaStopReason::StopSequence) => End::Done,
        Some(BetaStopReason::Refusal) => End::Refused(
            "Claude declined to answer this. Ask in another way, or for something else.".into(),
        ),
        Some(BetaStopReason::MaxTokens) => {
            End::Cut("The reply grew too long and was cut off. Ask for less at a time.".into())
        }
        Some(BetaStopReason::ModelContextWindowExceeded) => End::Cut(
            "This conversation is too long for the model. Start another with Tools ▸ Assistant ▸ \
             New Chat."
                .into(),
        ),
        _ => End::Cut("The reply ended early. Send your message again.".into()),
    };
    // After any other end, a call may be cut off, so none is run.
    let calls = if end == End::Tools {
        message
            .tool_uses()
            .map(|call| Call {
                id: call.id.clone(),
                name: tool_name(request, &call.name),
                arguments: call
                    .parse_input::<serde_json::Map<String, Value>>()
                    .map(Value::Object)
                    .map_err(|_| {
                        "INVALID_JSON: the arguments were not a JSON object. Call the tool again."
                            .to_string()
                    }),
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut kept = serde_json::to_value(BetaMessageParam::from(message))
        .map_err(|error| format!("the reply can't be kept: {error}"))?;

    if let Some(blocks) = kept.get_mut("content").and_then(Value::as_array_mut) {
        *blocks = sendable(std::mem::take(blocks));
    }

    Ok(Reply {
        message: kept,
        calls,
        end,
    })
}

/// Leaves out the blocks of a reply the API does not take back: empty text, and the thinking
/// and calls of a model that declined, which come before the last `fallback` block.  Every
/// other block stays as it is, in its place.
///
/// # Arguments
///
/// * `blocks` - The reply's blocks.
///
/// # Returns
///
/// The blocks to send back.
fn sendable(blocks: Vec<Value>) -> Vec<Value> {
    let fallback = blocks
        .iter()
        .rposition(|block| block["type"] == "fallback")
        .unwrap_or(0);

    blocks
        .into_iter()
        .enumerate()
        .filter(|(index, block)| match block["type"].as_str() {
            Some("text") => block["text"].as_str().is_some_and(|text| !text.is_empty()),
            Some("thinking" | "redacted_thinking" | "tool_use") => *index >= fallback,
            _ => true,
        })
        .map(|(_, block)| block)
        .collect()
}

/// What the person reads when the key is not accepted.
const BAD_KEY: &str = "The API key was not accepted. Remove it with Tools ▸ Assistant ▸ Remove \
Chat Key, then enter another.";

/// What the person reads when the service can't be reached.
const OFFLINE: &str = "The Claude API could not be reached. Check the network connection.";

/// What the person reads when no answer came in time.
const TIMEOUT: &str = "The Claude API did not answer in time. Send your message again.";

/// What the person reads when the service is too busy.
const BUSY: &str = "The Claude API is busy. Wait a moment, then send your message again.";

/// Returns the message for a request that failed.
///
/// # Arguments
///
/// * `error` - The error.
///
/// # Returns
///
/// The message for the person.
fn call_message(error: &CallError) -> String {
    match error {
        CallError::Api(error) => match error.kind() {
            ApiErrorKind::Authentication => BAD_KEY.to_string(),
            ApiErrorKind::RateLimit => "The API key's rate limit is reached. Wait a moment, then \
                                        send your message again."
                .to_string(),
            ApiErrorKind::Overloaded
            | ApiErrorKind::ServiceUnavailable
            | ApiErrorKind::InternalServerError => BUSY.to_string(),
            _ => format!("The Claude API refused the request: {error}"),
        },
        CallError::Timeout(_) => TIMEOUT.to_string(),
        CallError::Connection(_) => OFFLINE.to_string(),
        error => format!("The Claude API could not be asked: {error}"),
    }
}

/// Returns the message for a reply that broke off.
///
/// # Arguments
///
/// * `error` - The error.
///
/// # Returns
///
/// The message for the person.
fn stream_message(error: &StreamError) -> String {
    match error {
        StreamError::Timeout(_) => TIMEOUT.to_string(),
        StreamError::Connection(_) => {
            "The connection was lost during the reply. Send your message again.".to_string()
        }
        error => format!("The reply broke off: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anthropic::transport::mock::MockHttpClient;
    use anthropic::types::shared::ErrorType;
    use serde_json::json;
    use std::collections::HashSet;

    /// Returns a request with one tool and one message.
    fn request() -> Request {
        Request {
            system: "Be brief.".into(),
            tools: vec![ToolDefinition {
                name: "form.add_widget".into(),
                description: "Adds a widget.".into(),
                schema: json!({ "type": "object", "properties": { "name": { "type": "string" } } }),
            }],
            messages: vec![Message::User("Add a Help button".into())],
        }
    }

    /// Asks a provider answered by `mock`, and returns the reply and what was reported.
    fn ask(mock: &MockHttpClient, request: &Request) -> (Result<Reply, String>, Vec<String>) {
        let claude = Claude {
            client: Some(mock.client()),
        };
        let key = ApiKey::new("sample-key").unwrap();
        let mut reported = Vec::new();
        let reply = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(claude.reply(&key, request, &mut |progress| {
                reported.push(match progress {
                    Progress::Text(text) => text.to_string(),
                    Progress::Tool(name) => format!("<{name}>"),
                });
            }));

        (reply, reported)
    }

    /// Returns a message as the API sends it, with blocks and a stop reason.
    fn message(blocks: Value, stop_reason: &str) -> BetaMessage {
        serde_json::from_value(json!({
            "id": "msg_1", "type": "message", "role": "assistant", "model": "claude-opus-5-6",
            "content": blocks, "stop_reason": stop_reason, "stop_sequence": null,
            "usage": { "input_tokens": 1, "output_tokens": 1 },
        }))
        .unwrap()
    }

    /// Returns the last request's body.
    fn body(mock: &MockHttpClient) -> Value {
        serde_json::from_slice(&mock.last_request().body).unwrap()
    }

    #[test]
    fn a_reply_streams_its_text() {
        let mock = MockHttpClient::new();

        mock.push_message_stream(BetaMessage::mock("Added a Help button."));

        let (reply, reported) = ask(&mock, &request());
        let reply = reply.unwrap();

        assert!(reported.len() > 1, "{reported:?}");
        assert_eq!(reported.concat(), "Added a Help button.");
        assert_eq!(reply.end, End::Done);
        assert!(reply.calls.is_empty());

        let sent = body(&mock);

        assert_eq!(sent["model"], "claude-opus-5-6");
        assert_eq!(sent["stream"], true);
        assert_eq!(sent["fallbacks"], "default");
        assert_eq!(sent["output_config"]["effort"], "medium");
        assert_eq!(sent["tools"][0]["name"], "form-add_widget");
        assert_eq!(sent["tools"][0]["eager_input_streaming"], true);
    }

    #[test]
    fn a_tool_call_comes_back_by_its_name_in_chassis_and_its_result_is_sent() {
        let mock = MockHttpClient::new();
        let thinking = json!({ "type": "thinking", "thinking": "", "signature": "c2ln" });
        let call = json!({ "type": "tool_use", "id": "toolu_1", "name": "form-add_widget",
                           "input": { "name": "HelpButton" } });

        mock.push_message_stream(message(json!([thinking, call]), "tool_use"));
        mock.push_message_stream(BetaMessage::mock("Done."));

        let mut request = request();
        let (reply, reported) = ask(&mock, &request);
        let reply = reply.unwrap();

        assert_eq!(reported, ["<form.add_widget>"]);
        assert_eq!(reply.end, End::Tools);
        assert_eq!(
            reply.calls,
            [Call {
                id: "toolu_1".into(),
                name: "form.add_widget".into(),
                arguments: Ok(json!({ "name": "HelpButton" })),
            }]
        );

        request.messages.push(Message::Assistant(reply.message));
        request.messages.push(Message::Results(vec![ToolResult {
            id: "toolu_1".into(),
            text: "added".into(),
            png: Some("cG5n".into()),
            failed: false,
        }]));
        ask(&mock, &request).0.unwrap();

        let sent = body(&mock);

        // The reply goes back as it came, its thinking and signature with it.
        assert_eq!(sent["messages"][1]["content"], json!([thinking, call]));

        let result = &sent["messages"][2]["content"][0];

        assert_eq!(result["tool_use_id"], "toolu_1");
        assert_eq!(result["content"][0]["source"]["data"], "cG5n");
        assert_eq!(result["content"][1]["text"], "added");
    }

    #[test]
    fn a_cut_off_or_declined_reply_runs_no_call() {
        let call = json!([{ "type": "tool_use", "id": "toolu_1", "name": "form-add_widget",
                            "input": {} }]);

        for reason in ["max_tokens", "refusal", "model_context_window_exceeded"] {
            let reply = reply_of(&request(), message(call.clone(), reason)).unwrap();

            assert!(reply.calls.is_empty(), "{reason}");
            assert!(
                matches!(reply.end, End::Cut(_) | End::Refused(_)),
                "{reason}"
            );
        }

        let paused = reply_of(&request(), message(json!([]), "pause_turn")).unwrap();

        assert_eq!(paused.end, End::Continue);
    }

    #[test]
    fn a_declined_attempt_is_not_sent_back() {
        let text = json!({ "type": "text", "text": "Adding it." });
        let fallback = json!({ "type": "fallback" });
        let call = json!({ "type": "tool_use", "id": "toolu_2" });

        assert_eq!(
            sendable(vec![
                json!({ "type": "thinking" }),
                text.clone(),
                json!({ "type": "tool_use", "id": "toolu_1" }),
                fallback.clone(),
                json!({ "type": "text", "text": "" }),
                call.clone(),
            ]),
            [text, fallback, call]
        );
    }

    #[test]
    fn errors_say_what_to_do() {
        let mock = MockHttpClient::new();

        mock.push_api_error(401, ErrorType::Authentication, "invalid x-api-key");

        let (reply, _) = ask(&mock, &request());

        assert_eq!(reply, Err(BAD_KEY.to_string()));
    }

    #[test]
    fn every_tool_of_chassis_can_be_offered() {
        let tools =
            super::super::chat::definitions(&crate::assistant::policy::AssistantPolicy::new(
                &crate::assistant::AssistantSettings::default(),
                &crate::assistant::ProjectRules::default(),
            ));
        let mut names = HashSet::new();

        assert!(tools.len() > 20);

        for tool in &tools {
            let name = api_name(&tool.name);

            assert!(name.len() <= 64, "{name}");
            assert!(names.insert(name), "{} twice", tool.name);
            assert_eq!(tool.schema["type"], "object", "{}", tool.name);

            for key in ["oneOf", "anyOf", "allOf"] {
                assert!(tool.schema.get(key).is_none(), "{}: {key}", tool.name);
            }
        }

        params(&Request { tools, ..request() }).unwrap();
    }
}
