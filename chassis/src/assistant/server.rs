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

use std::collections::HashSet;
use std::convert::Infallible;
use std::io;
use std::net::{SocketAddr, TcpListener};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use bytes::Bytes;
use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper::header::{self, HeaderMap, HeaderValue};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use pushrod::engine::Sender;
use pushrod::event::EventTarget;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ListResourcesResult, ListToolsResult, PaginatedRequestParams, ReadResourceRequestParams,
    ReadResourceResponse, ReadResourceResult, Resource, ResourceContents, ServerCapabilities,
    ServerConfig, Tool,
};
use rmcp::service::{NotificationContext, Peer, RequestContext};
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt};
use serde_json::Value;
use tokio::sync::{mpsc, oneshot};

use super::policy::AssistantPolicy;
use super::{tools_code, tools_read, tools_view, tools_write};
use crate::commands::catalog::Catalog;

/// The path the Streamable HTTP transport answers at, as in `http://127.0.0.1:47821/mcp`.
pub const PATH: &str = "/mcp";

/// The name the server gives clients.
pub const SERVER_NAME: &str = "chassis";

/// The pseudo tool that asks the window which tools the person offers.
pub(crate) const LIST_TOOLS: &str = "tools/list";

/// The media type of a resource read as JSON.
const JSON: &str = "application/json";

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

/// Returns the name a client gave when it connected: its title, or else its name.
///
/// # Arguments
///
/// * `peer` - The client.
///
/// # Returns
///
/// The name, such as `Claude Code`; `None` before it has said who it is.
fn client_name(peer: &Peer<RoleServer>) -> Option<String> {
    peer.peer_info().map(|info| {
        let client = &info.client_info;

        client
            .title
            .clone()
            .filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| client.name.clone())
    })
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

/// The MCP side of Chassis: lists the tools and passes each call to the UI thread.
#[derive(Debug, Clone)]
struct Chassis {
    /// Posts tool calls to the UI thread.
    sender: Sender,
    /// The tools the server advertises.
    tools: Arc<Vec<Tool>>,
}

impl Chassis {
    /// Makes the handler, with the tools of the [command catalog](crate::commands::catalog).
    ///
    /// # Arguments
    ///
    /// * `sender` - Posts tool calls to the UI thread.
    ///
    /// # Returns
    ///
    /// The handler.
    fn new(sender: Sender) -> Self {
        Self {
            sender,
            tools: Arc::new(tools()),
        }
    }

    /// Posts a tool call to the UI thread and waits for its answer, without blocking either
    /// thread.
    ///
    /// # Arguments
    ///
    /// * `name` - The tool's name.
    /// * `arguments` - Its arguments.
    /// * `client` - The name of the client that asked; `None` when not known.
    ///
    /// # Returns
    ///
    /// The answer; `None` if the window dropped the call unanswered (it closed).
    async fn ask(
        &self,
        name: String,
        arguments: Value,
        client: Option<String>,
    ) -> Option<ToolReply> {
        let (mut call, mut answer) = ToolCall::new(name, arguments);

        call.client = client;
        self.sender.post(EventTarget::ApplicationOnly, call);
        answer.recv().await
    }
}

impl ServerHandler for Chassis {
    /// Describes the server: it has tools, its name and version, and [`INSTRUCTIONS`].
    ///
    /// # Returns
    ///
    /// The server's configuration, sent as the answer to `initialize`.
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .build(),
        )
        .with_server_info(Implementation::new(SERVER_NAME, env!("CARGO_PKG_VERSION")))
        .with_instructions(INSTRUCTIONS)
    }

    /// Tells the window a client has connected, with the name it gave, so the status bar says
    /// `Assistant connected: <client>`.
    ///
    /// # Arguments
    ///
    /// * `context` - The notification's context, which names the client.
    async fn on_initialized(&self, context: NotificationContext<RoleServer>) {
        let name = client_name(&context.peer).unwrap_or_default();

        self.sender.post(
            EventTarget::ApplicationOnly,
            ClientConnected { name: Some(name) },
        );
    }

    /// Lists the tools the person offers now: those whose
    /// [groups](super::policy::AssistantPolicy::offers) are on.
    ///
    /// # Arguments
    ///
    /// * `_request` - The page asked for; the list is always whole.
    /// * `_context` - The request's context.
    ///
    /// # Returns
    ///
    /// The tools.
    ///
    /// # Errors
    ///
    /// An internal error when the window closed before answering.
    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let offered = self
            .ask(LIST_TOOLS.into(), Value::Null, None)
            .await
            .ok_or_else(closed)?
            .map_err(|message| ErrorData::internal_error(message, None))?;
        let offered: HashSet<&str> = offered
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let tools = self
            .tools
            .iter()
            .filter(|tool| offered.contains(tool.name.as_ref()))
            .cloned()
            .collect();

        Ok(ListToolsResult::with_all_items(tools))
    }

    /// Returns one tool by name.
    ///
    /// # Arguments
    ///
    /// * `name` - The tool's name.
    ///
    /// # Returns
    ///
    /// The tool; `None` when no tool has the name.
    fn get_tool(&self, name: &str) -> Option<Tool> {
        self.tools.iter().find(|tool| tool.name == name).cloned()
    }

    /// Lists the MCP resources: the project, forms, widget types, selection, resources, and build
    /// errors that the read tools show, at `chassis://` addresses.
    ///
    /// # Arguments
    ///
    /// * `_request` - The page asked for; the list is always whole.
    /// * `_context` - The request's context.
    ///
    /// # Returns
    ///
    /// The resources.
    ///
    /// # Errors
    ///
    /// An internal error when the window closed before answering.
    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        let list = self
            .ask("resources/list".into(), Value::Null, None)
            .await
            .ok_or_else(closed)?
            .map_err(|message| ErrorData::internal_error(message, None))?;
        let resources = list
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| {
                let text = |key: &str| item.get(key)?.as_str().map(str::to_string);

                Some(
                    Resource::new(text("uri")?, text("name")?)
                        .with_description(text("description")?)
                        .with_mime_type(text("mimeType").unwrap_or_else(|| JSON.to_string())),
                )
            })
            .collect();

        Ok(ListResourcesResult::with_all_items(resources))
    }

    /// Reads one MCP resource, as the tool of the same data would.  A resource whose data is a
    /// JSON string, such as the [API summary](super::tools_code::API_URI), is sent as that
    /// Markdown text; any other as JSON.
    ///
    /// # Arguments
    ///
    /// * `request` - The resource's address.
    /// * `_context` - The request's context.
    ///
    /// # Returns
    ///
    /// The resource's JSON as text.
    ///
    /// # Errors
    ///
    /// Resource-not-found for an address Chassis does not offer, and an internal error when the
    /// window closed before answering.
    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        let uri = request.uri;

        match self
            .ask(
                "resources/read".into(),
                serde_json::json!({ "uri": uri }),
                None,
            )
            .await
        {
            Some(Ok(Value::String(text))) => Ok(ReadResourceResult::new(vec![
                ResourceContents::text(text, uri).with_mime_type(MARKDOWN),
            ])
            .into()),
            Some(Ok(result)) => Ok(ReadResourceResult::new(vec![
                ResourceContents::text(result.to_string(), uri).with_mime_type(JSON),
            ])
            .into()),
            Some(Err(message)) => Err(ErrorData::resource_not_found(message, None)),
            None => Err(closed()),
        }
    }

    /// Runs a tool on the UI thread and returns its result.  A command the catalog refused
    /// is a tool error the client sees, with the catalog's message.
    ///
    /// # Arguments
    ///
    /// * `request` - The tool's name and arguments.
    /// * `context` - The request's context, which names the client.
    ///
    /// # Returns
    ///
    /// The result: the command's outcome as JSON text, or the error's message.
    ///
    /// # Errors
    ///
    /// An internal error when the window closed before running the call.
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let arguments = request.arguments.map_or(Value::Null, Value::Object);
        let client = client_name(&context.peer);

        match self.ask(request.name.into_owned(), arguments, client).await {
            Some(Ok(result)) => Ok(CallToolResult::success(content(result)).into()),
            Some(Err(message)) => {
                Ok(CallToolResult::error(vec![ContentBlock::text(message)]).into())
            }
            None => Err(closed()),
        }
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

/// Turns a tool's result into the content a client receives: the result as JSON text and, when
/// it holds a [picture](tools_view::PNG_KEY), the picture as an image ahead of it, without its
/// base64 repeated in the text.
///
/// # Arguments
///
/// * `result` - The result as JSON.
///
/// # Returns
///
/// The content blocks.
fn content(result: Value) -> Vec<ContentBlock> {
    let (png, result) = split_picture(result);
    let mut blocks = Vec::new();

    if let Some(png) = png {
        blocks.push(ContentBlock::image(png, "image/png"));
    }

    blocks.push(ContentBlock::text(result.to_string()));
    blocks
}

/// The error for a window that closed before it ran a call.
///
/// # Returns
///
/// An internal error.
fn closed() -> ErrorData {
    ErrorData::internal_error("Chassis closed before the tool ran", None)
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

/// The Streamable HTTP server, listening on its own thread until [`Server::stop`] or until it
/// is dropped.
#[derive(Debug)]
pub struct Server {
    /// The address it listens on, with the port chosen.
    address: SocketAddr,
    /// Tells the server thread to stop; `None` once told.
    shutdown: Mutex<Option<oneshot::Sender<()>>>,
    /// The server thread; `None` once it has ended.
    thread: Mutex<Option<JoinHandle<()>>>,
    /// How many requests carried the token (or needed none) and reached the MCP path.
    requests: Arc<AtomicU64>,
}

impl Server {
    /// Starts listening.  Requests must carry `Authorization: Bearer <token>` when `token` is
    /// given; others get `401 Unauthorized`.  On a loopback address, requests whose `Host`
    /// header names another computer are refused too, so a web page can't reach the server
    /// through DNS rebinding.
    ///
    /// # Arguments
    ///
    /// * `address` - The address and port to listen on; port 0 takes any free port.
    /// * `token` - The token requests must carry; `None` lets any request in.
    /// * `sender` - Posts tool calls to the window's UI thread, from [`Engine::sender`].
    ///
    /// [`Engine::sender`]: pushrod::engine::Engine::sender
    ///
    /// # Returns
    ///
    /// The running server.
    ///
    /// # Errors
    ///
    /// The error when the address can't be listened on (the port is taken, say) or the thread
    /// can't start.
    pub fn start(address: SocketAddr, token: Option<String>, sender: Sender) -> io::Result<Self> {
        let listener = TcpListener::bind(address)?;

        listener.set_nonblocking(true)?;

        let address = listener.local_addr()?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let mut config = StreamableHttpServerConfig::default();

        // The default lets in loopback host names only, which is right for a loopback address.
        if !address.ip().is_loopback() {
            config = config.disable_allowed_hosts();
        }

        let sessions = config.cancellation_token.clone();
        let handler = Chassis::new(sender);
        let service = StreamableHttpService::new(
            move || Ok(handler.clone()),
            Arc::new(LocalSessionManager::default()),
            config,
        );
        let token: Option<Arc<str>> = token.map(Arc::from);
        let requests = Arc::new(AtomicU64::new(0));
        let counted = requests.clone();
        let (shutdown, stopped) = oneshot::channel();
        let thread = std::thread::Builder::new()
            .name("chassis-mcp".into())
            .spawn(move || {
                runtime.block_on(accept(listener, service, token, counted, stopped));
                sessions.cancel();
                // Dropping the runtime drops every connection and session at once.
                drop(runtime);
            })?;

        Ok(Self {
            address,
            shutdown: Mutex::new(Some(shutdown)),
            thread: Mutex::new(Some(thread)),
            requests,
        })
    }

    /// Returns how many requests an MCP client has made: those that carried the token (or
    /// needed none) and asked for the MCP path.  The Connect dialog's **Test** button uses it
    /// to tell whether a client has connected.
    ///
    /// # Returns
    ///
    /// The count since the server started.
    pub(crate) fn requests(&self) -> u64 {
        self.requests.load(Ordering::Relaxed)
    }

    /// Returns the address the server listens on, with the port it chose.
    ///
    /// # Returns
    ///
    /// The address, such as `127.0.0.1:47821`.
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Returns the address a client connects to.
    ///
    /// # Returns
    ///
    /// The URL, such as `http://127.0.0.1:47821/mcp`.
    pub fn url(&self) -> String {
        format!("http://{}{PATH}", self.address)
    }

    /// Stops listening and closes every connection at once; a client's next request fails.
    /// Returns when the server thread has ended.  Stopping a stopped server does nothing.
    pub fn stop(&self) {
        if let Some(shutdown) = self.shutdown.lock().ok().and_then(|mut s| s.take()) {
            let _ = shutdown.send(());
        }

        if let Some(thread) = self.thread.lock().ok().and_then(|mut t| t.take()) {
            let _ = thread.join();
        }
    }
}

impl Drop for Server {
    /// Stops the server, so it never outlives its handle.
    fn drop(&mut self) {
        self.stop();
    }
}

/// Accepts connections until told to stop, serving each on a task of its own.
///
/// # Arguments
///
/// * `listener` - The socket, already bound.
/// * `service` - rmcp's Streamable HTTP service.
/// * `token` - The token requests must carry, if any.
/// * `requests` - Counts the requests that reach the MCP path.
/// * `stopped` - Resolves when the server is told to stop, or its handle is dropped.
async fn accept(
    listener: TcpListener,
    service: StreamableHttpService<Chassis, LocalSessionManager>,
    token: Option<Arc<str>>,
    requests: Arc<AtomicU64>,
    mut stopped: oneshot::Receiver<()>,
) {
    let Ok(listener) = tokio::net::TcpListener::from_std(listener) else {
        return;
    };

    loop {
        tokio::select! {
            _ = &mut stopped => break,
            accepted = listener.accept() => {
                let Ok((stream, _)) = accepted else {
                    continue;
                };
                let service = service.clone();
                let token = token.clone();
                let requests = requests.clone();

                tokio::spawn(async move {
                    let respond = service_fn(move |request| {
                        let service = service.clone();
                        let token = token.clone();
                        let requests = requests.clone();

                        async move {
                            Ok::<_, Infallible>(
                                respond(&service, token.as_deref(), &requests, request).await,
                            )
                        }
                    });

                    let _ = http1::Builder::new()
                        .serve_connection(TokioIo::new(stream), respond)
                        .await;
                });
            }
        }
    }
}

/// Answers one HTTP request: `401` without the token, `404` off [`PATH`], and otherwise
/// whatever rmcp's service answers.
///
/// # Arguments
///
/// * `service` - rmcp's Streamable HTTP service.
/// * `token` - The token the request must carry, if any.
/// * `requests` - Counts the request when it reaches the MCP path.
/// * `request` - The request.
///
/// # Returns
///
/// The response.
async fn respond(
    service: &StreamableHttpService<Chassis, LocalSessionManager>,
    token: Option<&str>,
    requests: &AtomicU64,
    request: Request<Incoming>,
) -> Response<BoxBody<Bytes, Infallible>> {
    if let Some(token) = token
        && !authorized(request.headers(), token)
    {
        let mut response = plain(StatusCode::UNAUTHORIZED, "A valid bearer token is required");

        response
            .headers_mut()
            .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        return response;
    }

    if request.uri().path() != PATH {
        return plain(StatusCode::NOT_FOUND, "Chassis answers MCP at /mcp");
    }

    requests.fetch_add(1, Ordering::Relaxed);
    service.handle(request).await
}

/// Returns a plain-text response.
///
/// # Arguments
///
/// * `status` - Its status.
/// * `text` - Its body.
///
/// # Returns
///
/// The response.
fn plain(status: StatusCode, text: &'static str) -> Response<BoxBody<Bytes, Infallible>> {
    let mut response = Response::new(Full::new(Bytes::from_static(text.as_bytes())).boxed());

    *response.status_mut() = status;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    response
}

/// Returns whether a request's headers carry the token, as `Authorization: Bearer <token>`.
/// The comparison takes the same time wherever the first difference is, so the time it takes
/// tells nothing about the token.
///
/// # Arguments
///
/// * `headers` - The request's headers.
/// * `token` - The token.
///
/// # Returns
///
/// `true` if the token matches.
fn authorized(headers: &HeaderMap, token: &str) -> bool {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .is_some_and(|given| {
            given.len() == token.len()
                && given
                    .bytes()
                    .zip(token.bytes())
                    .fold(0, |difference, (a, b)| difference | (a ^ b))
                    == 0
        })
}

/// Serves MCP on standard input and output, for a client that launched `chassis --mcp-stdio
/// <project>`, on a thread of its own.  The serving ends when standard input closes.  Nothing
/// else may write to standard output while it runs.
///
/// # Arguments
///
/// * `sender` - Posts tool calls to the window's UI thread, from [`Engine::sender`].
///
/// [`Engine::sender`]: pushrod::engine::Engine::sender
///
/// # Returns
///
/// The thread, which ends when the client closes standard input.
///
/// # Errors
///
/// The error when the runtime or the thread can't start.
pub fn serve_stdio(sender: Sender) -> io::Result<JoinHandle<()>> {
    serve_streams(sender, rmcp::transport::stdio)
}

/// Serves MCP, as newline-separated JSON-RPC messages, on a pair of streams, on a thread of
/// its own.  [`serve_stdio`] serves standard input and output this way.
///
/// # Arguments
///
/// * `sender` - Posts tool calls to the window's UI thread.
/// * `streams` - Opens the streams to read from and write to, on the server thread.
///
/// # Returns
///
/// The thread, which ends when the input closes.
///
/// # Errors
///
/// The error when the runtime or the thread can't start.
fn serve_streams<R, W>(
    sender: Sender,
    streams: impl FnOnce() -> (R, W) + Send + 'static,
) -> io::Result<JoinHandle<()>>
where
    R: tokio::io::AsyncRead + Send + Unpin + 'static,
    W: tokio::io::AsyncWrite + Send + Unpin + 'static,
{
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;

    std::thread::Builder::new()
        .name("chassis-mcp-stdio".into())
        .spawn(move || {
            runtime.block_on(async move {
                if let Ok(running) = Chassis::new(sender.clone()).serve(streams()).await {
                    let _ = running.waiting().await;
                }

                // The client closed the streams: it is gone.
                sender.post(EventTarget::ApplicationOnly, ClientConnected { name: None });
            });
        })
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use pushrod::engine::Engine;
    use pushrod::geometry::size;
    use serde_json::json;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    use super::*;

    /// Returns headers with one `Authorization` value.
    fn with_authorization(value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();

        headers.insert(header::AUTHORIZATION, HeaderValue::from_str(value).unwrap());
        headers
    }

    #[test]
    fn only_the_exact_bearer_token_is_authorized() {
        assert!(authorized(&with_authorization("Bearer s3cret"), "s3cret"));
        assert!(!authorized(&with_authorization("Bearer s3cre"), "s3cret"));
        assert!(!authorized(&with_authorization("Bearer s3cretx"), "s3cret"));
        assert!(!authorized(&with_authorization("Bearer S3CRET"), "s3cret"));
        assert!(!authorized(&with_authorization("Basic s3cret"), "s3cret"));
        assert!(!authorized(&with_authorization("s3cret"), "s3cret"));
        assert!(!authorized(&HeaderMap::new(), "s3cret"));
    }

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

    #[test]
    fn a_picture_is_sent_as_an_image_and_not_as_text() {
        let blocks = content(json!({"width": 2, "png": "AAAA"}));

        assert_eq!(blocks.len(), 2);
        assert!(matches!(blocks[0], ContentBlock::Image(_)));

        let ContentBlock::Text(text) = &blocks[1] else {
            panic!("the second block is text");
        };

        assert!(!text.text.contains("AAAA"));
        assert_eq!(content(json!({"ok": true})).len(), 1);
    }

    #[test]
    fn the_server_describes_chassis_and_offers_tools() {
        let engine: Engine = Engine::new(size(10, 10), 30);
        let info = Chassis::new(engine.sender()).get_info();

        assert!(info.capabilities.tools.is_some());
        assert_eq!(info.server_info.name, SERVER_NAME);
        assert_eq!(info.instructions.as_deref(), Some(INSTRUCTIONS));
    }

    #[test]
    fn the_streams_transport_runs_tool_calls_on_the_ui_thread() {
        let mut engine: Engine<Vec<String>> = Engine::new(size(10, 10), 30);

        engine.on_custom::<ToolCall, _>(|ran, _ui, _source, call| {
            ran.push(call.name.clone());
            call.answer(Ok(json!({ "ran": call.name })));
        });

        let (client, server) = tokio::io::duplex(1 << 16);
        let _serving = serve_streams(engine.sender(), move || tokio::io::split(server)).unwrap();
        let (sent, answer) = std::sync::mpsc::channel();

        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();

            runtime.block_on(async move {
                let (read, mut write) = tokio::io::split(client);
                let mut lines = BufReader::new(read).lines();
                let messages = [
                    r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test-client","version":"1.0"}}}"#,
                    r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
                    r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"help.about","arguments":{}}}"#,
                ];

                for message in messages {
                    write.write_all(message.as_bytes()).await.unwrap();
                    write.write_all(b"\n").await.unwrap();
                }

                while let Ok(Some(line)) = lines.next_line().await {
                    let message: Value = serde_json::from_str(&line).unwrap();

                    if message["id"] == 2 {
                        let _ = sent.send(message);
                        break;
                    }
                }
            });
        });

        let mut ran = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(20);
        let message = loop {
            engine.advance(Instant::now(), &mut ran);

            if let Ok(message) = answer.try_recv() {
                break message;
            }

            assert!(Instant::now() < deadline, "no answer to tools/call");
            std::thread::sleep(Duration::from_millis(5));
        };

        assert_eq!(ran, ["help.about"]);
        assert_eq!(message["result"]["isError"], false, "{message}");
        assert_eq!(
            message["result"]["content"][0]["text"],
            r#"{"ran":"help.about"}"#
        );
    }
}
