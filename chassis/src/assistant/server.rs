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

//! # The MCP server
//!
//! An MCP client talks to the running Chassis through this server, which uses `rmcp`, the
//! official Rust SDK for the Model Context Protocol.  It has two transports:
//!
//! * **Streamable HTTP** ([`Server`]): a socket on this computer (`127.0.0.1` by default), at
//!   the path [`PATH`], behind a bearer token.  **Tools ▸ Assistant ▸ Allow Connections**
//!   starts and stops it.
//! * **stdio** ([`serve_stdio`]): standard input and output, for a client that launches
//!   `chassis --mcp-stdio <project>` itself.
//!
//! The server runs on a thread of its own, with its own Tokio runtime.  The window's engine
//! stays single-threaded: each tool call is posted to the UI thread as a custom event
//! ([`pushrod::engine::Sender`]), run there between frames, and its result sent back.  The
//! server waits for the result without holding up the UI thread, so painting never waits for a
//! client.
//!
//! ```mermaid
//! sequenceDiagram
//!     participant Client as MCP client
//!     participant Server as Server thread
//!     participant UI as UI thread
//!     Client->>Server: tools/call, with the token
//!     Server->>Server: check the token
//!     Server->>UI: custom event (the tool call)
//!     UI->>UI: run the command between frames
//!     UI-->>Server: the result
//!     Server-->>Client: the tool result
//! ```

use rmcp::model::Tool;
use serde_json::Value;
use tokio::sync::mpsc;

use super::policy::AssistantPolicy;
use super::{tools_code, tools_read, tools_view, tools_write};
use crate::commands::catalog::Catalog;

#[cfg(target_os = "emscripten")]
mod browser;
#[cfg(not(target_os = "emscripten"))]
mod network;

#[cfg(target_os = "emscripten")]
pub use browser::Server;
#[cfg(not(target_os = "emscripten"))]
pub use network::{Server, serve_stdio};

/// The path the Streamable HTTP transport answers at, as in `http://127.0.0.1:47821/mcp`.
pub const PATH: &str = "/mcp";

/// The name the server gives clients.
pub const SERVER_NAME: &str = "chassis";

/// The pseudo tool that asks the window which tools the person offers.
pub(crate) const LIST_TOOLS: &str = "tools/list";

/// The media type of a resource read as Markdown text.
pub(crate) const MARKDOWN: &str = "text/markdown";

/// What the server tells a client about Chassis when it connects: what Chassis is, and how
/// Pushrod's forms are made.
pub const INSTRUCTIONS: &str = "Chassis is the visual form designer for Pushrod, a Rust GUI \
library. A Chassis project is a Cargo project with a resource file that holds its forms. A \
form is a window or dialog: a tree of widgets, each with a type (such as pushrod.button), a \
unique name (such as SaveButton), a position and size, and properties (such as text, color, \
or enabled). Containers (group boxes, frames, panels) hold other widgets and may give them a \
layout (column, row, or form). Events, such as a button's click, are handled by Rust \
functions in the project's handler files; Chassis writes the code that wires them. list_events, \
get_handler, and set_handler read and write a handler's body; read the chassis://api resource \
for the real methods of Pushrod's Ui and widgets before writing one, and call build to check \
that it compiles. Each tool is a Chassis command: it runs in the open window, through the same \
undo history as the menus, so the person can see and undo every change. The write tools \
(create_form, add_widget, set_properties, move_widget, delete_widget, set_layout, rename, \
add_resource, set_string, and apply_form) each take `request`: the person's request in a few \
words; pass the same request to every call made for it, so they are one undo step. Use \
apply_form to build a whole form in one call.";

/// A tool call, posted to the UI thread as a custom event.  The window runs it between frames
/// and answers it with [`ToolCall::answer`].
#[derive(Debug)]
pub(crate) struct ToolCall {
    /// The tool's name, such as `form.add_widget`.
    pub(crate) name: String,
    /// Its arguments, as a JSON object; `null` for none.
    pub(crate) arguments: Value,
    /// The name of the client that made the call, as it gave it when it connected; `None` when
    /// it is not known.
    pub(crate) client: Option<String>,
    /// The reply of the [chat](super::chat) that made the call, by its number; `None` for an MCP
    /// client's.
    pub(crate) chat: Option<u64>,
    /// Where the answer goes; the server thread waits on the other end.
    reply: mpsc::UnboundedSender<ToolReply>,
}

/// An MCP client connected, or the one connected over standard input and output went away;
/// posted to the UI thread, so the status bar can say so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClientConnected {
    /// The client's name, such as `Claude Code`; empty when it gave none, and `None` when it
    /// went away.
    pub(crate) name: Option<String>,
}

/// The answer to a tool call: its result as JSON, or the error's message.
pub(crate) type ToolReply = Result<Value, String>;

impl ToolCall {
    /// Makes a tool call, and the receiver its answer arrives on.
    ///
    /// # Arguments
    ///
    /// * `name` - The tool's name.
    /// * `arguments` - Its arguments, as a JSON object; `null` for none.
    ///
    /// # Returns
    ///
    /// The call, to post to the UI thread, and where its answer arrives.
    pub(crate) fn new(
        name: String,
        arguments: Value,
    ) -> (Self, mpsc::UnboundedReceiver<ToolReply>) {
        let (reply, answer) = mpsc::unbounded_channel();

        (
            Self {
                name,
                arguments,
                client: None,
                chat: None,
                reply,
            },
            answer,
        )
    }

    /// Returns a handle that answers the call later, after its event has been handled: a tool
    /// such as `build` answers when its work is done.  The client waits until then.
    ///
    /// # Returns
    ///
    /// The handle.
    pub(crate) fn later(&self) -> LaterReply {
        LaterReply {
            reply: self.reply.clone(),
        }
    }

    /// Sends the answer back to the server thread.  An answer nobody waits for any more (the
    /// client went away, or the server stopped) is dropped.
    ///
    /// # Arguments
    ///
    /// * `reply` - The result as JSON, or the error's message.
    pub(crate) fn answer(&self, reply: ToolReply) {
        let _ = self.reply.send(reply);
    }
}

/// Answers a tool call after its event has been handled; see [`ToolCall::later`].
#[derive(Debug, Clone)]
pub(crate) struct LaterReply {
    /// Where the answer goes; the server thread waits on the other end.
    reply: mpsc::UnboundedSender<ToolReply>,
}

impl LaterReply {
    /// Sends the answer back to the server thread.  An answer nobody waits for any more is
    /// dropped.
    ///
    /// # Arguments
    ///
    /// * `reply` - The result as JSON, or the error's message.
    pub(crate) fn answer(&self, reply: ToolReply) {
        let _ = self.reply.send(reply);
    }
}

/// Takes the [picture](tools_view::PNG_KEY) out of a tool's result.
///
/// # Arguments
///
/// * `result` - The result as JSON.
///
/// # Returns
///
/// The picture, a PNG in base64, if the result holds one; and the rest of the result.
pub(crate) fn split_picture(mut result: Value) -> (Option<String>, Value) {
    let png = result
        .as_object_mut()
        .and_then(|object| object.remove(tools_view::PNG_KEY))
        .and_then(|png| png.as_str().map(str::to_string));

    (png, result)
}

/// Returns the tools the server advertises: the [read tools](tools_read), the [code
/// tools](tools_code), the [write tools](tools_write), one per command of the [command
/// catalog](crate::commands::catalog),
/// then the [view tools](tools_view), each with its name, description, and argument schema.
///
/// # Returns
///
/// The tools.
pub(crate) fn tools() -> Vec<Tool> {
    let read = tools_read::tools().into_iter().map(|tool| {
        let schema = tool.schema.as_object().cloned().unwrap_or_default();

        Tool::new(tool.name, tool.description, schema)
    });
    let code = tools_code::tools().into_iter().map(|tool| {
        let schema = tool.schema.as_object().cloned().unwrap_or_default();

        Tool::new(tool.name, tool.description, schema)
    });
    let write = tools_write::tools().into_iter().map(|tool| {
        let schema = tool.schema.as_object().cloned().unwrap_or_default();

        Tool::new(tool.name, tool.description, schema)
    });
    let catalog = Catalog::new();
    let commands = catalog.entries().iter().map(|entry| {
        let schema = entry.schema.as_object().cloned().unwrap_or_default();

        Tool::new(entry.name.clone(), entry.description.clone(), schema)
    });

    let views = tools_view::tools().into_iter().map(|tool| {
        let schema = tool.schema.as_object().cloned().unwrap_or_default();

        Tool::new(tool.name, tool.description, schema)
    });

    read.chain(code)
        .chain(write)
        .chain(commands)
        .chain(views)
        .collect()
}

/// Returns the names of the tools a policy offers, as [`LIST_TOOLS`] answers.
///
/// # Arguments
///
/// * `policy` - The policy now.
///
/// # Returns
///
/// The names, as a JSON array.
pub(crate) fn offered(policy: &AssistantPolicy) -> Value {
    tools()
        .iter()
        .filter(|tool| policy.offers(&tool.name))
        .map(|tool| Value::from(tool.name.as_ref()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tools_are_the_catalog_commands() {
        let tools = tools();
        let catalog = Catalog::new();

        let read =
            tools_read::tools().len() + tools_code::tools().len() + tools_write::tools().len();
        let views = tools_view::tools().len();

        assert_eq!(tools.len(), read + catalog.entries().len() + views);

        for (tool, entry) in tools[read..].iter().zip(catalog.entries()) {
            assert_eq!(tool.name, entry.name);
            assert_eq!(
                tool.description.as_deref(),
                Some(entry.description.as_str())
            );
            assert_eq!(tool.input_schema.get("type"), Some(&Value::from("object")));
        }
    }

    #[test]
    fn the_view_tools_are_listed_after_the_commands() {
        let names: Vec<String> = tools().iter().map(|t| t.name.to_string()).collect();

        assert!(names.ends_with(&[
            tools_view::RENDER_FORM.to_string(),
            tools_view::RENDER_WIDGET.to_string()
        ]));
    }

    #[test]
    fn the_code_tools_follow_the_read_tools() {
        let names: Vec<String> = tools().iter().map(|t| t.name.to_string()).collect();
        let read = tools_read::tools().len();
        let code: Vec<&str> = tools_code::tools().iter().map(|t| t.name).collect();

        assert_eq!(names[read..read + code.len()], code);
        assert!(code.contains(&tools_code::BUILD));
        assert!(code.contains(&"set_handler"));
    }
}
