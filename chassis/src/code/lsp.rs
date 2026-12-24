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

//! # The language server
//!
//! Chassis runs [rust-analyzer](https://rust-analyzer.github.io/) for the open project and
//! talks to it with the Language Server Protocol: JSON-RPC messages, each after a
//! `Content-Length` header, over the server's standard input and output.  The Code tab uses it
//! for completion, hover text, signature help, and errors and warnings (see
//! [`intelligence`](super::intelligence)).
//!
//! * [`LanguageServer::start`] starts the program and sends `initialize`.  Everything sent
//!   before the server answers waits, and goes once it has (then `initialized` is sent).
//! * A reader thread reads the server's messages and posts an [`LspEvent`] to the window for
//!   each answer and each set of diagnostics, through the engine's [`Sender`].  It answers the
//!   few requests the server makes of Chassis itself (its configuration, progress tokens) with
//!   empty results.
//! * The documents are sent whole on every change (full text synchronization): handler files
//!   are small.
//! * Positions are lines and UTF-16 code units, as the protocol counts them; [`lsp_position`]
//!   and [`byte_offset`] convert between them and the editor's byte offsets.
//!
//! When rust-analyzer is not installed, [`LanguageServer::start`] fails and Chassis works as
//! before, without code intelligence.  When it stops, the reader posts [`LspEvent::Stopped`].
//!
//! ```mermaid
//! sequenceDiagram
//!     participant C as Chassis
//!     participant R as Reader thread
//!     participant S as rust-analyzer
//!     C->>S: initialize
//!     S->>R: result
//!     R->>S: initialized, then what waited
//!     C->>S: textDocument/didOpen, didChange
//!     S->>R: textDocument/publishDiagnostics
//!     R->>C: LspEvent::Diagnostics
//!     C->>S: textDocument/completion
//!     S->>R: result
//!     R->>C: LspEvent::Completion
//! ```

use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command as Process, Stdio};
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use chassis_code_editor::CompletionItem;
use lsp_types::{
    CompletionResponse, CompletionTextEdit, DiagnosticSeverity, Hover, HoverContents, MarkedString,
    Position, PublishDiagnosticsParams, SignatureHelp,
};
use pushrod::engine::Sender;
use pushrod::event::EventTarget;
use serde_json::{Value, json};

/// The program Chassis runs as the language server, found through `PATH`.
pub const RUST_ANALYZER: &str = "rust-analyzer";

/// The most completions shown for one request; rust-analyzer can offer thousands.
pub const MAX_COMPLETIONS: usize = 200;

/// The ID of the `initialize` request.
const INITIALIZE: i64 = 0;

/// The ID of the next server started.
static NEXT_SERVER: AtomicU64 = AtomicU64::new(1);

/// How serious a diagnostic is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Severity {
    /// An error: the code does not compile.
    Error,
    /// A warning, or a hint or note shown as one.
    Warning,
}

/// An error or a warning the language server reported in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerDiagnostic {
    /// Where it starts, as the protocol counts.
    pub start: Position,
    /// Where it ends, as the protocol counts.
    pub end: Position,
    /// How serious it is.
    pub severity: Severity,
    /// What it says.
    pub message: String,
}

/// What a request asked, so its answer can be shown where it was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RequestKind {
    /// `textDocument/completion`.
    Completion,
    /// `textDocument/hover`.
    Hover,
    /// `textDocument/signatureHelp`.
    Signature,
}

/// What the reader thread tells the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LspEvent {
    /// The server answered `initialize`, and is ready.
    Ready,
    /// The completions at an offset.
    Completion {
        /// The document's URI.
        uri: String,
        /// The byte offset they were asked for.
        offset: usize,
        /// The completions; empty when there are none.
        items: Vec<CompletionItem>,
    },
    /// The hover text at an offset, as plain text.
    Hover {
        /// The document's URI.
        uri: String,
        /// The byte offset it was asked for.
        offset: usize,
        /// The text; empty when there is nothing to say.
        text: String,
    },
    /// The signature of the call around an offset.
    Signature {
        /// The document's URI.
        uri: String,
        /// The byte offset it was asked for.
        offset: usize,
        /// The signature, such as `fn push_str(&mut self, string: &str)`; empty outside a call.
        text: String,
    },
    /// The errors and warnings of a file, replacing those reported before.
    Diagnostics {
        /// The document's URI.
        uri: String,
        /// Its errors and warnings.
        diagnostics: Vec<ServerDiagnostic>,
    },
    /// The server stopped, or could not be talked to.
    Stopped {
        /// Which server: its [`LanguageServer::id`].
        server: u64,
        /// Why, for the status bar.
        reason: String,
    },
}

/// A request waiting for its answer.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Pending {
    /// What it asked.
    kind: RequestKind,
    /// The document's URI.
    uri: String,
    /// The byte offset it was asked for.
    offset: usize,
}

/// What the window and the reader thread share.
struct Shared {
    /// Where messages to the server are written; `None` once it is closed.
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    /// Whether the server answered `initialize`, and the messages waiting until it does.
    ready: Mutex<(bool, Vec<Value>)>,
    /// The requests waiting for their answer, by ID.
    pending: Mutex<HashMap<i64, Pending>>,
    /// The next request's ID.
    next_id: AtomicI64,
    /// The server's process; `None` for a server on other streams (the tests').
    child: Mutex<Option<Child>>,
    /// The server's ID, unique in the process.
    id: u64,
}

impl Shared {
    /// Writes one message to the server now.  A write that fails closes the writer: the reader
    /// then sees the server end.
    ///
    /// # Arguments
    ///
    /// * `message` - The message.
    fn write_now(&self, message: &Value) {
        let mut writer = self.writer.lock().unwrap_or_else(PoisonError::into_inner);

        if let Some(stream) = writer.as_mut()
            && write_message(stream, message).is_err()
        {
            *writer = None;
        }
    }

    /// Sends a message: now if the server is ready, otherwise once it is.
    ///
    /// # Arguments
    ///
    /// * `message` - The message.
    fn send(&self, message: Value) {
        {
            let mut ready = self.ready.lock().unwrap_or_else(PoisonError::into_inner);

            if !ready.0 {
                ready.1.push(message);
                return;
            }
        }

        self.write_now(&message);
    }

    /// Notes that the server is ready: sends `initialized`, then what waited.
    fn become_ready(&self) {
        let waiting = {
            let mut ready = self.ready.lock().unwrap_or_else(PoisonError::into_inner);

            ready.0 = true;
            std::mem::take(&mut ready.1)
        };

        self.write_now(&notification("initialized", json!({})));

        for message in &waiting {
            self.write_now(message);
        }
    }
}

/// A running language server.  Clones share it.
#[derive(Clone)]
pub struct LanguageServer {
    shared: Arc<Shared>,
}

impl std::fmt::Debug for LanguageServer {
    /// Formats the server for debugging: whether it is still connected.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LanguageServer")
            .field("connected", &self.is_connected())
            .finish()
    }
}

impl LanguageServer {
    /// Starts a language server for a project and sends `initialize`.
    ///
    /// # Arguments
    ///
    /// * `program` - The server program, such as [`RUST_ANALYZER`].
    /// * `root` - The project's directory, the workspace the server analyzes.
    /// * `sender` - Posts the server's [`LspEvent`]s to the window.
    ///
    /// # Returns
    ///
    /// The running server.
    ///
    /// # Errors
    ///
    /// The error starting the program: `NotFound` when it is not installed.
    pub fn start(program: &Path, root: &Path, sender: Sender) -> io::Result<Self> {
        let mut child = Process::new(program)
            .current_dir(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return Err(io::Error::other("the language server has no pipes"));
        };
        let server = Self::connect(stdout, stdin, root, move |event| {
            sender.post(EventTarget::ApplicationOnly, event);
        });

        *server
            .shared
            .child
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(child);
        Ok(server)
    }

    /// Talks to a language server over any two streams, and sends `initialize`.  A reader
    /// thread reads `from` until it ends.
    ///
    /// # Arguments
    ///
    /// * `from` - What the server writes.
    /// * `to` - Where to write to the server.
    /// * `root` - The project's directory.
    /// * `post` - Receives the server's events, on the reader thread.
    ///
    /// # Returns
    ///
    /// The connection.
    fn connect(
        from: impl Read + Send + 'static,
        to: impl Write + Send + 'static,
        root: &Path,
        post: impl Fn(LspEvent) + Send + 'static,
    ) -> Self {
        let shared = Arc::new(Shared {
            writer: Mutex::new(Some(Box::new(to))),
            ready: Mutex::new((false, Vec::new())),
            pending: Mutex::new(HashMap::new()),
            next_id: AtomicI64::new(INITIALIZE + 1),
            child: Mutex::new(None),
            id: NEXT_SERVER.fetch_add(1, Ordering::Relaxed),
        });

        shared.write_now(&initialize_request(root));

        let reader = Arc::clone(&shared);

        thread::spawn(move || read_loop(BufReader::new(from), &reader, &post));

        Self { shared }
    }

    /// Returns the server's ID, which its [`LspEvent::Stopped`] names, so the event of a server
    /// already replaced is told apart.
    ///
    /// # Returns
    ///
    /// The ID, unique in the process.
    pub fn id(&self) -> u64 {
        self.shared.id
    }

    /// Returns whether messages can still be sent to the server.
    ///
    /// # Returns
    ///
    /// `false` once writing to it failed or it was shut down.
    pub fn is_connected(&self) -> bool {
        self.shared
            .writer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some()
    }

    /// Tells the server a document is open, with its text.
    ///
    /// # Arguments
    ///
    /// * `uri` - The document's URI, from [`file_uri`].
    /// * `version` - Its version; each change raises it.
    /// * `text` - Its text.
    pub fn open(&self, uri: &str, version: i32, text: &str) {
        self.shared.send(notification(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": uri,
                    "languageId": "rust",
                    "version": version,
                    "text": text,
                }
            }),
        ));
    }

    /// Sends a document's new text.
    ///
    /// # Arguments
    ///
    /// * `uri` - The document's URI.
    /// * `version` - Its new version, higher than the last.
    /// * `text` - Its whole text.
    pub fn change(&self, uri: &str, version: i32, text: &str) {
        self.shared.send(notification(
            "textDocument/didChange",
            json!({
                "textDocument": { "uri": uri, "version": version },
                "contentChanges": [{ "text": text }],
            }),
        ));
    }

    /// Tells the server a document is closed: it reads the file from disk again.
    ///
    /// # Arguments
    ///
    /// * `uri` - The document's URI.
    pub fn close(&self, uri: &str) {
        self.shared.send(notification(
            "textDocument/didClose",
            json!({ "textDocument": { "uri": uri } }),
        ));
    }

    /// Asks for completions, hover text, or a signature at an offset.  The answer comes as an
    /// [`LspEvent`].
    ///
    /// # Arguments
    ///
    /// * `kind` - What to ask.
    /// * `uri` - The document's URI.
    /// * `text` - The document's text, as last sent.
    /// * `offset` - The byte offset.
    pub fn request(&self, kind: RequestKind, uri: &str, text: &str, offset: usize) {
        let id = self.shared.next_id.fetch_add(1, Ordering::Relaxed);
        let method = match kind {
            RequestKind::Completion => "textDocument/completion",
            RequestKind::Hover => "textDocument/hover",
            RequestKind::Signature => "textDocument/signatureHelp",
        };

        self.shared
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(
                id,
                Pending {
                    kind,
                    uri: uri.to_string(),
                    offset,
                },
            );
        self.shared.send(json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": {
                "textDocument": { "uri": uri },
                "position": lsp_position(text, offset),
            },
        }));
    }

    /// Asks the server to stop, and ends its process.  Nothing more is sent.
    pub fn shutdown(&self) {
        self.shared.write_now(&json!({
            "jsonrpc": "2.0",
            "id": self.shared.next_id.fetch_add(1, Ordering::Relaxed),
            "method": "shutdown",
        }));
        self.shared.write_now(&notification("exit", Value::Null));
        *self
            .shared
            .writer
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;

        if let Some(mut child) = self
            .shared
            .child
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Builds a notification: a message with no ID, which gets no answer.
///
/// # Arguments
///
/// * `method` - The method.
/// * `params` - Its parameters.
///
/// # Returns
///
/// The message.
fn notification(method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "method": method, "params": params })
}

/// Builds the `initialize` request: the project as the workspace, and the features Chassis uses.
///
/// # Arguments
///
/// * `root` - The project's directory.
///
/// # Returns
///
/// The message.
fn initialize_request(root: &Path) -> Value {
    let uri = file_uri(root);

    json!({
        "jsonrpc": "2.0",
        "id": INITIALIZE,
        "method": "initialize",
        "params": {
            "processId": std::process::id(),
            "clientInfo": { "name": "Chassis" },
            "rootUri": uri,
            "workspaceFolders": [{ "uri": uri, "name": "project" }],
            "capabilities": {
                "general": { "positionEncodings": ["utf-16"] },
                "textDocument": {
                    "synchronization": { "dynamicRegistration": false },
                    "completion": {
                        "completionItem": { "snippetSupport": false },
                    },
                    "hover": { "contentFormat": ["plaintext", "markdown"] },
                    "signatureHelp": {
                        "signatureInformation": {
                            "parameterInformation": { "labelOffsetSupport": true },
                        },
                    },
                    "publishDiagnostics": { "relatedInformation": false },
                },
            },
        },
    })
}

/// Reads the server's messages until it ends, posting what they say.
///
/// # Arguments
///
/// * `reader` - What the server writes.
/// * `shared` - The connection.
/// * `post` - Receives the events.
fn read_loop(mut reader: impl BufRead, shared: &Shared, post: &dyn Fn(LspEvent)) {
    let reason = loop {
        match read_message(&mut reader) {
            Ok(Some(message)) => {
                if let Some(event) = dispatch(&message, shared) {
                    post(event);
                }
            }
            Ok(None) => break "rust-analyzer stopped".to_string(),
            Err(error) => break format!("rust-analyzer could not be read: {error}"),
        }
    };

    *shared.writer.lock().unwrap_or_else(PoisonError::into_inner) = None;
    post(LspEvent::Stopped {
        server: shared.id,
        reason,
    });
}

/// Handles one message from the server.
///
/// # Arguments
///
/// * `message` - The message.
/// * `shared` - The connection, to answer the server's requests and find the pending ones.
///
/// # Returns
///
/// The event for the window, if the message has news for it.
fn dispatch(message: &Value, shared: &Shared) -> Option<LspEvent> {
    let id = message.get("id");
    let method = message.get("method").and_then(Value::as_str);

    match (id, method) {
        // A request from the server: answer it, with as little as it accepts.
        (Some(id), Some(method)) => {
            let result = match method {
                "workspace/configuration" => {
                    let items = message["params"]["items"].as_array().map_or(0, Vec::len);

                    Value::Array(vec![Value::Null; items])
                }
                _ => Value::Null,
            };

            shared.write_now(&json!({ "jsonrpc": "2.0", "id": id, "result": result }));
            None
        }
        (None, Some("textDocument/publishDiagnostics")) => {
            let params: PublishDiagnosticsParams =
                serde_json::from_value(message["params"].clone()).ok()?;

            Some(LspEvent::Diagnostics {
                uri: params.uri.as_str().to_string(),
                diagnostics: diagnostics_of(&params),
            })
        }
        (Some(id), None) => {
            let id = id.as_i64()?;

            if id == INITIALIZE {
                shared.become_ready();
                return Some(LspEvent::Ready);
            }

            let pending = shared
                .pending
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&id)?;
            let result = message.get("result").cloned().unwrap_or(Value::Null);

            Some(answer(pending, &result))
        }
        _ => None,
    }
}

/// Turns the answer to a request into an event.
///
/// # Arguments
///
/// * `pending` - The request.
/// * `result` - The answer's result; `null` (or an error, read as `null`) for none.
///
/// # Returns
///
/// The event, with an empty answer when the result says nothing.
fn answer(pending: Pending, result: &Value) -> LspEvent {
    let Pending { kind, uri, offset } = pending;

    match kind {
        RequestKind::Completion => LspEvent::Completion {
            uri,
            offset,
            items: completion_items(result),
        },
        RequestKind::Hover => LspEvent::Hover {
            uri,
            offset,
            text: hover_text(result).unwrap_or_default(),
        },
        RequestKind::Signature => LspEvent::Signature {
            uri,
            offset,
            text: signature_text(result).unwrap_or_default(),
        },
    }
}

/// Writes one message: the `Content-Length` header, a blank line, and the JSON.
///
/// # Arguments
///
/// * `to` - Where to write.
/// * `message` - The message.
///
/// # Returns
///
/// `Ok(())` once the message is written and flushed.
///
/// # Errors
///
/// The error writing it.
pub fn write_message(to: &mut dyn Write, message: &Value) -> io::Result<()> {
    let body = message.to_string();

    write!(to, "Content-Length: {}\r\n\r\n{body}", body.len())?;
    to.flush()
}

/// Reads one message: its headers, then as many bytes of JSON as `Content-Length` says.
///
/// # Arguments
///
/// * `from` - What the server writes.
///
/// # Returns
///
/// The message; `None` when the stream ended between messages.
///
/// # Errors
///
/// `InvalidData` for a message with no `Content-Length` or with a body that is not JSON, and
/// the error reading the stream.
pub fn read_message(from: &mut impl BufRead) -> io::Result<Option<Value>> {
    let mut length = None;
    let mut line = String::new();

    loop {
        line.clear();

        if from.read_line(&mut line)? == 0 {
            return Ok(None);
        }

        let header = line.trim_end();

        if header.is_empty() {
            if length.is_some() {
                break;
            }
            continue;
        }

        if let Some((name, value)) = header.split_once(':')
            && name.trim().eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse::<usize>().ok();
        }
    }

    let mut body = vec![0; length.unwrap_or_default()];

    from.read_exact(&mut body)?;
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

/// Returns the `file:` URI of a path, as the protocol names documents.
///
/// # Arguments
///
/// * `path` - An absolute path.
///
/// # Returns
///
/// The URI, such as `file:///home/user/My%20App/src/main.rs`.
pub fn file_uri(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let mut uri = String::from("file://");

    if !text.starts_with('/') {
        uri.push('/');
    }

    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' | b':' => {
                uri.push(byte as char);
            }
            _ => uri.push_str(&format!("%{byte:02X}")),
        }
    }

    uri
}

/// Converts a byte offset to a protocol position: a line, and a column in UTF-16 code units.
///
/// # Arguments
///
/// * `text` - The document's text.
/// * `offset` - A byte offset; past the end is the end.
///
/// # Returns
///
/// The position.
pub fn lsp_position(text: &str, offset: usize) -> Position {
    let offset = floor_boundary(text, offset);
    let before = &text[..offset];
    let line = before.matches('\n').count();
    let line_start = before.rfind('\n').map_or(0, |at| at + 1);
    let column = text[line_start..offset].encode_utf16().count();

    Position::new(line as u32, column as u32)
}

/// Converts a protocol position to a byte offset.
///
/// # Arguments
///
/// * `text` - The document's text.
/// * `position` - A line and a column in UTF-16 code units.
///
/// # Returns
///
/// The byte offset; a column past the end of its line gives the line's end, and a line past
/// the last gives the end of the text.
pub fn byte_offset(text: &str, position: Position) -> usize {
    let mut line_start = 0;

    for _ in 0..position.line {
        match text[line_start..].find('\n') {
            Some(at) => line_start += at + 1,
            None => return text.len(),
        }
    }

    let line = text[line_start..].split('\n').next().unwrap_or_default();
    let mut units = 0;

    for (at, c) in line.char_indices() {
        if units >= position.character as usize {
            return line_start + at;
        }
        units += c.len_utf16();
    }

    line_start + line.trim_end_matches('\r').len()
}

/// Returns the character boundary at or before an offset.
///
/// # Arguments
///
/// * `text` - The text.
/// * `offset` - A byte offset.
///
/// # Returns
///
/// The offset, moved back to a boundary, and at most the text's length.
fn floor_boundary(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());

    while !text.is_char_boundary(offset) {
        offset -= 1;
    }

    offset
}

/// Reads the completions of a `textDocument/completion` answer.
///
/// # Arguments
///
/// * `result` - The answer's result: a list or an array of items, or `null`.
///
/// # Returns
///
/// At most [`MAX_COMPLETIONS`] items, in the server's order (its `sortText`): each shows its
/// label and detail, and inserts its edit's text, or its `insertText`, or its label.
pub fn completion_items(result: &Value) -> Vec<CompletionItem> {
    let Ok(response) = serde_json::from_value::<CompletionResponse>(result.clone()) else {
        return Vec::new();
    };
    let mut items = match response {
        CompletionResponse::Array(items) => items,
        CompletionResponse::List(list) => list.items,
    };

    items.sort_by(|a, b| {
        let key = |item: &lsp_types::CompletionItem| {
            item.sort_text.clone().unwrap_or_else(|| item.label.clone())
        };

        key(a).cmp(&key(b))
    });
    items
        .into_iter()
        .take(MAX_COMPLETIONS)
        .map(|item| {
            let insert = match &item.text_edit {
                Some(CompletionTextEdit::Edit(edit)) => edit.new_text.clone(),
                Some(CompletionTextEdit::InsertAndReplace(edit)) => edit.new_text.clone(),
                None => item
                    .insert_text
                    .clone()
                    .unwrap_or_else(|| item.label.clone()),
            };
            let detail = item
                .detail
                .clone()
                .or_else(|| item.label_details.as_ref()?.description.clone())
                .unwrap_or_default();

            CompletionItem::new(item.label.trim())
                .with_detail(detail)
                .with_insert(insert)
        })
        .collect()
}

/// Reads the text of a `textDocument/hover` answer, as plain text: Markdown code fences are
/// left out, and the code in them kept.
///
/// # Arguments
///
/// * `result` - The answer's result, or `null`.
///
/// # Returns
///
/// The text; `None` when there is none.
pub fn hover_text(result: &Value) -> Option<String> {
    let hover: Hover = serde_json::from_value(result.clone()).ok()?;
    let marked = |marked: MarkedString| match marked {
        MarkedString::String(text) => text,
        MarkedString::LanguageString(code) => code.value,
    };
    let text = match hover.contents {
        HoverContents::Scalar(text) => marked(text),
        HoverContents::Array(texts) => texts
            .into_iter()
            .map(marked)
            .collect::<Vec<_>>()
            .join("\n\n"),
        HoverContents::Markup(markup) => markup.value,
    };
    let plain: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim_start().starts_with("```") && line.trim() != "---")
        .collect();
    let plain = plain.join("\n").trim().to_string();

    (!plain.is_empty()).then_some(plain)
}

/// Reads the active signature of a `textDocument/signatureHelp` answer.
///
/// # Arguments
///
/// * `result` - The answer's result, or `null`.
///
/// # Returns
///
/// The signature's label, such as `fn push_str(&mut self, string: &str)`; `None` when there is
/// none.
pub fn signature_text(result: &Value) -> Option<String> {
    let help: SignatureHelp = serde_json::from_value(result.clone()).ok()?;
    let active = help.active_signature.unwrap_or(0) as usize;
    let signature = help
        .signatures
        .get(active)
        .or_else(|| help.signatures.first())?;

    Some(signature.label.clone())
}

/// Reads the errors and warnings of a `textDocument/publishDiagnostics` notification.
///
/// # Arguments
///
/// * `params` - The notification's parameters.
///
/// # Returns
///
/// The diagnostics: errors (and those with no severity) as errors, everything else as
/// warnings.
pub fn diagnostics_of(params: &PublishDiagnosticsParams) -> Vec<ServerDiagnostic> {
    params
        .diagnostics
        .iter()
        .map(|diagnostic| ServerDiagnostic {
            start: diagnostic.range.start,
            end: diagnostic.range.end,
            severity: match diagnostic.severity {
                None | Some(DiagnosticSeverity::ERROR) => Severity::Error,
                Some(_) => Severity::Warning,
            },
            message: diagnostic.message.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn messages_are_framed_with_their_length() {
        let mut bytes = Vec::new();
        let message = json!({ "jsonrpc": "2.0", "method": "exit" });

        write_message(&mut bytes, &message).unwrap();
        assert!(bytes.starts_with(b"Content-Length: "));

        bytes.extend_from_slice(b"Content-Type: x\r\nContent-Length: 2\r\n\r\n{}");

        let mut reader = io::Cursor::new(bytes);

        assert_eq!(read_message(&mut reader).unwrap(), Some(message));
        assert_eq!(read_message(&mut reader).unwrap(), Some(json!({})));
        assert_eq!(read_message(&mut reader).unwrap(), None);
    }

    #[test]
    fn positions_count_utf16_units() {
        let text = "fn a() {}\nlet é = \"😀x\";\nend";

        // `x` is after a 2-byte é and a 4-byte emoji (two UTF-16 units).
        let x = text.find('x').unwrap();
        let position = lsp_position(text, x);

        assert_eq!(position, Position::new(1, 11));
        assert_eq!(byte_offset(text, position), x);
        assert_eq!(byte_offset(text, Position::new(2, 99)), text.len());
        assert_eq!(byte_offset(text, Position::new(9, 0)), text.len());
        assert_eq!(byte_offset(text, Position::new(0, 3)), 3);
        assert_eq!(lsp_position(text, text.len() + 5), Position::new(2, 3));
    }

    #[test]
    fn paths_become_file_uris() {
        assert_eq!(
            file_uri(Path::new("/home/user/My App/src/a.rs")),
            "file:///home/user/My%20App/src/a.rs"
        );
        assert_eq!(file_uri(Path::new("C:\\work\\app")), "file:///C:/work/app");
    }

    #[test]
    fn completions_are_read_in_sort_order() {
        let result = json!({
            "isIncomplete": false,
            "items": [
                { "label": "push_str", "sortText": "2", "detail": "fn(&mut self, &str)",
                  "textEdit": { "range": { "start": { "line": 0, "character": 6 },
                                           "end": { "line": 0, "character": 8 } },
                                "newText": "push_str" } },
                { "label": "len", "sortText": "1", "insertText": "len" },
            ],
        });
        let items = completion_items(&result);

        assert_eq!(items.len(), 2);
        assert_eq!(items[0].label, "len");
        assert_eq!(items[1].detail, "fn(&mut self, &str)");
        assert_eq!(items[1].insert, "push_str");
        assert!(completion_items(&Value::Null).is_empty());
    }

    #[test]
    fn hover_text_drops_the_code_fences() {
        let result = json!({
            "contents": { "kind": "markdown",
                          "value": "```rust\nlet total: u32\n```\n---\nThe sum." },
        });

        assert_eq!(
            hover_text(&result).as_deref(),
            Some("let total: u32\nThe sum.")
        );
        assert_eq!(hover_text(&Value::Null), None);
    }

    #[test]
    fn the_active_signature_is_read() {
        let result = json!({
            "signatures": [{ "label": "fn a()" }, { "label": "fn b(x: u32)" }],
            "activeSignature": 1,
        });

        assert_eq!(signature_text(&result).as_deref(), Some("fn b(x: u32)"));
        assert_eq!(signature_text(&Value::Null), None);
    }

    #[test]
    fn diagnostics_are_errors_or_warnings() {
        let params: PublishDiagnosticsParams = serde_json::from_value(json!({
            "uri": "file:///p/src/forms/main.rs",
            "diagnostics": [
                { "range": { "start": { "line": 1, "character": 4 },
                             "end": { "line": 1, "character": 9 } },
                  "severity": 1, "message": "cannot find value `x`" },
                { "range": { "start": { "line": 2, "character": 0 },
                             "end": { "line": 2, "character": 1 } },
                  "severity": 2, "message": "unused variable" },
                { "range": { "start": { "line": 3, "character": 0 },
                             "end": { "line": 3, "character": 1 } },
                  "severity": 4, "message": "a hint" },
            ],
        }))
        .unwrap();
        let read = diagnostics_of(&params);

        assert_eq!(read[0].severity, Severity::Error);
        assert_eq!(read[0].start, Position::new(1, 4));
        assert_eq!(read[1].severity, Severity::Warning);
        assert_eq!(read[2].severity, Severity::Warning);
    }

    #[test]
    fn a_missing_program_cannot_start() {
        let missing = Path::new("chassis-test-no-such-language-server");
        let (engine_sender, root) = (
            pushrod::engine::Engine::<()>::new(pushrod::geometry::size(10, 10), 1).sender(),
            std::env::temp_dir(),
        );
        let error = LanguageServer::start(missing, &root, engine_sender).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }

    /// Reads the next message the client wrote.
    fn next(from: &mut impl BufRead) -> Value {
        read_message(from).unwrap().unwrap()
    }

    #[test]
    fn a_conversation_with_a_server() {
        let (server_reads, client_writes) = io::pipe().unwrap();
        let (client_reads, mut server_writes) = io::pipe().unwrap();
        let (events, received) = mpsc::channel();
        let server =
            LanguageServer::connect(client_reads, client_writes, Path::new("/p"), move |event| {
                let _ = events.send(event);
            });
        let mut from_client = BufReader::new(server_reads);
        let wait = || received.recv_timeout(Duration::from_secs(5)).unwrap();

        let initialize = next(&mut from_client);

        assert_eq!(initialize["method"], "initialize");
        assert_eq!(initialize["params"]["rootUri"], "file:///p");

        // Sent before the server is ready: it waits.
        server.open("file:///p/src/a.rs", 1, "let s = String::new();\ns.");
        server.request(
            RequestKind::Completion,
            "file:///p/src/a.rs",
            "let s = String::new();\ns.",
            25,
        );

        write_message(
            &mut server_writes,
            &json!({ "jsonrpc": "2.0", "id": 0, "result": { "capabilities": {} } }),
        )
        .unwrap();
        assert_eq!(wait(), LspEvent::Ready);
        assert_eq!(next(&mut from_client)["method"], "initialized");
        assert_eq!(next(&mut from_client)["method"], "textDocument/didOpen");

        let completion = next(&mut from_client);

        assert_eq!(completion["method"], "textDocument/completion");
        assert_eq!(
            completion["params"]["position"],
            json!({ "line": 1, "character": 2 })
        );

        // The server asks for its configuration: it gets one empty answer per item.
        write_message(
            &mut server_writes,
            &json!({ "jsonrpc": "2.0", "id": 7, "method": "workspace/configuration",
                     "params": { "items": [{}, {}] } }),
        )
        .unwrap();

        let reply = next(&mut from_client);

        assert_eq!(reply["id"], 7);
        assert_eq!(reply["result"], json!([null, null]));

        write_message(
            &mut server_writes,
            &json!({ "jsonrpc": "2.0", "id": completion["id"],
                     "result": [{ "label": "len" }] }),
        )
        .unwrap();
        assert_eq!(
            wait(),
            LspEvent::Completion {
                uri: "file:///p/src/a.rs".into(),
                offset: 25,
                items: vec![CompletionItem::new("len")],
            }
        );

        drop(server_writes);
        assert!(matches!(wait(), LspEvent::Stopped { server: id, .. } if id == server.id()));
        assert!(!server.is_connected());
    }
}
