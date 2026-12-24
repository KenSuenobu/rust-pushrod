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

//! # Code intelligence
//!
//! Connects the Code tab's editor to the [language server](super::lsp): rust-analyzer, run for
//! the open project.
//!
//! * **Completion.**  Ctrl+Space, `.`, or `::` in the editor asks the server for completions,
//!   which open in a list below the word being typed.
//! * **Hover.**  Resting the pointer on a name shows what the server says about it, and the
//!   errors and warnings there.
//! * **Signature help.**  Typing `(` or `,` shows the signature of the call.
//! * **Errors and warnings** are underlined (red and amber) and marked in the gutter as the
//!   server reports them, while typing.
//!
//! The server is optional.  [`CodeIntelligence::program`] is `None` until the `chassis` command
//! sets it to [`RUST_ANALYZER`](super::lsp::RUST_ANALYZER), so tests and tools that build the
//! window never start one.  When it cannot be started (it is not installed) or it stops, the
//! status bar says so once, and the Code tab works as before.
//!
//! ```mermaid
//! flowchart LR
//!     load[Code tab shows a form] --> sync[sync]
//!     typed[Code edited] --> sync
//!     sync -->|start, didOpen, didChange| server[rust-analyzer]
//!     editor[CodeEditor requests] --> request[request] --> server
//!     server -->|LspEvent| handle[handle]
//!     handle -->|show_completions, show_info| editor2[CodeEditor]
//!     handle -->|underlines, gutter markers| editor2
//! ```

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;

use chassis_code_editor::{
    CodeEditor, CompletionRequested, DecorationId, DecorationKind, HoverRequested, InfoKind,
    SignatureRequested,
};
use pushrod::cache::WidgetCache;
use pushrod::engine::{Engine, Sender};

use super::lsp::{
    LanguageServer, LspEvent, RequestKind, ServerDiagnostic, Severity, byte_offset, file_uri,
};
use crate::app::ChassisState;
use crate::commands::CommandHost;

/// The document the server has open: the Code tab's form.
#[derive(Debug, Clone, PartialEq, Eq)]
struct OpenDocument {
    /// The handler file's URI.
    uri: String,
    /// The version last sent.
    version: i32,
    /// The text last sent.
    text: String,
}

/// The Code tab's link to the language server.
#[derive(Debug, Clone)]
pub struct CodeIntelligence {
    /// The server program; `None` (the default) turns code intelligence off.  The `chassis`
    /// command sets [`RUST_ANALYZER`](super::lsp::RUST_ANALYZER).
    pub program: Option<PathBuf>,
    /// Posts the server's events to the window.
    sender: Sender,
    /// The running server; `None` when there is none.
    server: Option<LanguageServer>,
    /// The project directory the server runs for, or last failed for: it is not started again
    /// for the same project.
    root: Option<PathBuf>,
    /// Why there is no server for the project, once it failed to start or stopped.
    unavailable: Option<String>,
    /// The document the server has open.
    document: Option<OpenDocument>,
    /// The errors and warnings last reported, by document URI.
    diagnostics: HashMap<String, Vec<ServerDiagnostic>>,
    /// The editor decorations that show the open document's errors and warnings.
    decorations: Vec<DecorationId>,
}

impl CodeIntelligence {
    /// Creates the link, off, with no server.
    ///
    /// # Arguments
    ///
    /// * `sender` - Posts events to the window, from [`Engine::sender`].
    ///
    /// # Returns
    ///
    /// The link.
    pub fn new(sender: Sender) -> Self {
        Self {
            program: None,
            sender,
            server: None,
            root: None,
            unavailable: None,
            document: None,
            diagnostics: HashMap::new(),
            decorations: Vec::new(),
        }
    }

    /// Returns whether a language server is running and connected.
    ///
    /// # Returns
    ///
    /// `true` while completion, hover, and diagnostics come from it.
    pub fn is_running(&self) -> bool {
        self.server
            .as_ref()
            .is_some_and(LanguageServer::is_connected)
    }

    /// Returns why there is no language server for the open project.
    ///
    /// # Returns
    ///
    /// The reason, such as that rust-analyzer was not found; `None` while one runs, or before
    /// one was tried.
    pub fn unavailable(&self) -> Option<&str> {
        self.unavailable.as_deref()
    }

    /// Returns the errors and warnings last reported for a document.
    ///
    /// # Arguments
    ///
    /// * `uri` - The document's URI.
    ///
    /// # Returns
    ///
    /// The diagnostics; empty when there are none.
    pub fn diagnostics(&self, uri: &str) -> &[ServerDiagnostic] {
        self.diagnostics.get(uri).map_or(&[], Vec::as_slice)
    }

    /// Stops the language server, if one runs.
    pub fn shutdown(&mut self) {
        if let Some(server) = self.server.take() {
            server.shutdown();
        }

        self.document = None;
    }
}

/// Answers the editor's requests and the server's events.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `editor` - The Code tab's editor.
pub fn connect(engine: &mut Engine<ChassisState>, editor: pushrod::widget::WidgetId) {
    engine.on_custom::<CompletionRequested, _>(move |state: &mut ChassisState, _, _, asked| {
        if asked.id == editor {
            request(state, RequestKind::Completion, asked.offset);
        }
    });
    engine.on_custom::<HoverRequested, _>(move |state: &mut ChassisState, _, _, asked| {
        if asked.id == editor {
            request(state, RequestKind::Hover, asked.offset);
        }
    });
    engine.on_custom::<SignatureRequested, _>(move |state: &mut ChassisState, _, _, asked| {
        if asked.id == editor {
            request(state, RequestKind::Signature, asked.offset);
        }
    });
    engine.on_custom::<LspEvent, _>(|state: &mut ChassisState, ui, _, event| {
        handle(state, ui, event);
    });
}

/// Keeps the server in step with the Code tab: starts it for the open project (once per
/// project), opens the shown form's handler file, and sends its text when it changed.  Does
/// nothing while code intelligence is off.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
pub fn sync(state: &mut ChassisState, host: &mut impl CommandHost) {
    let Some(program) = state.intelligence.program.clone() else {
        return;
    };
    let root = state
        .project
        .as_ref()
        .map(|project| project.root().to_path_buf())
        // storage-check: allow (rust-analyzer reads a project folder on disk; there is none without one)
        .filter(|root| root.is_dir());

    if state.intelligence.root != root {
        state.intelligence.shutdown();
        state.intelligence.diagnostics.clear();
        state.intelligence.unavailable = None;
        state.intelligence.root.clone_from(&root);

        if let Some(root) = &root {
            match LanguageServer::start(&program, root, state.intelligence.sender.clone()) {
                Ok(server) => state.intelligence.server = Some(server),
                Err(error) => {
                    let reason = if error.kind() == std::io::ErrorKind::NotFound {
                        format!(
                            "{} not found: completion and inline errors are off",
                            program.display()
                        )
                    } else {
                        format!("{} could not start: {error}", program.display())
                    };

                    state.message.clone_from(&reason);
                    state.intelligence.unavailable = Some(reason);
                }
            }
        }
    }

    send_document(state);

    // Drawn again only when the editor lost them (its text was replaced, or another form is
    // shown): while typing, they move with the text until the server reports again.
    let shown = host
        .widgets()
        .get_as::<CodeEditor>(state.ids.code)
        .map(|editor| {
            state
                .intelligence
                .decorations
                .iter()
                .all(|id| editor.decorations().iter().any(|drawn| drawn.id == *id))
        })
        .unwrap_or(true);
    let expected = state.intelligence.document.as_ref().map_or(0, |document| {
        2 * state.intelligence.diagnostics(&document.uri).len()
    });

    if !shown || state.intelligence.decorations.len() != expected {
        show_diagnostics(state, host.widgets());
    }
}

/// Opens the shown form's handler file in the server, or sends its new text.
///
/// # Arguments
///
/// * `state` - The application state.
fn send_document(state: &mut ChassisState) {
    let shown = state.code.shown;
    let wanted = match (
        shown,
        state.editor.form(),
        &state.project,
        &state.intelligence.root,
    ) {
        (Some(form), Some(name), Some(project), Some(root)) => state.code.buffer().map(|buffer| {
            (
                file_uri(&root.join(project.code_path(form, name))),
                buffer.text.clone(),
            )
        }),
        _ => None,
    };
    let intelligence = &mut state.intelligence;
    let Some(server) = intelligence.server.clone() else {
        intelligence.document = None;
        return;
    };

    match (&mut intelligence.document, wanted) {
        (Some(open), Some((uri, text))) if open.uri == uri => {
            if open.text != text {
                open.version += 1;
                server.change(&uri, open.version, &text);
                open.text = text;
            }
        }
        (open, wanted) => {
            if let Some(old) = open.take() {
                server.close(&old.uri);
            }

            if let Some((uri, text)) = wanted {
                server.open(&uri, 1, &text);
                *open = Some(OpenDocument {
                    uri,
                    version: 1,
                    text,
                });
            }
        }
    }
}

/// Asks the server about the open document.  Nothing is asked without a server, or when the
/// Code tab shows no form.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `kind` - What to ask.
/// * `offset` - The byte offset in the editor.
fn request(state: &mut ChassisState, kind: RequestKind, offset: usize) {
    send_document(state);

    let intelligence = &state.intelligence;

    if let (Some(server), Some(document)) = (&intelligence.server, &intelligence.document) {
        server.request(kind, &document.uri, &document.text, offset);
    }
}

/// Applies an event from the server: shows completions, hover text, and signatures in the
/// editor, and the errors and warnings of the open document.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `event` - The event.
pub fn handle(state: &mut ChassisState, host: &mut impl CommandHost, event: &LspEvent) {
    let current = state
        .intelligence
        .document
        .as_ref()
        .map(|document| document.uri.clone());
    let is_current = |uri: &String| current.as_ref() == Some(uri);

    match event {
        LspEvent::Ready => {}
        LspEvent::Completion { uri, offset, items } if is_current(uri) => {
            if let Some(editor) = host.widgets().get_as_mut::<CodeEditor>(state.ids.code) {
                editor.show_completions(*offset, items.clone());
            }
        }
        LspEvent::Hover { uri, offset, text } if is_current(uri) => {
            let mut lines: Vec<String> = diagnostics_at(state, *offset)
                .into_iter()
                .map(|diagnostic| diagnostic.message.clone())
                .collect();

            if !text.is_empty() {
                lines.push(text.clone());
            }

            if let Some(editor) = host.widgets().get_as_mut::<CodeEditor>(state.ids.code) {
                editor.show_info(*offset, &lines.join("\n"), InfoKind::Hover);
            }
        }
        LspEvent::Signature { uri, offset, text } if is_current(uri) && !text.is_empty() => {
            if let Some(editor) = host.widgets().get_as_mut::<CodeEditor>(state.ids.code) {
                editor.show_info(*offset, text, InfoKind::Signature);
            }
        }
        LspEvent::Diagnostics { uri, diagnostics } => {
            state
                .intelligence
                .diagnostics
                .insert(uri.clone(), diagnostics.clone());

            if is_current(uri) {
                show_diagnostics(state, host.widgets());
            }
        }
        // The event of a server already replaced, or shut down, changes nothing.
        LspEvent::Stopped { server, reason }
            if state
                .intelligence
                .server
                .as_ref()
                .is_some_and(|running| running.id() == *server) =>
        {
            state.intelligence.server = None;
            state.intelligence.document = None;
            state.intelligence.diagnostics.clear();
            state.intelligence.unavailable = Some(reason.clone());
            state.message.clone_from(reason);
            show_diagnostics(state, host.widgets());
        }
        _ => {}
    }
}

/// Returns the errors and warnings of the open document at an offset.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `offset` - A byte offset in the editor.
///
/// # Returns
///
/// Those whose range holds the offset, in the order reported.
fn diagnostics_at(state: &ChassisState, offset: usize) -> Vec<&ServerDiagnostic> {
    let Some(document) = &state.intelligence.document else {
        return Vec::new();
    };

    state
        .intelligence
        .diagnostics(&document.uri)
        .iter()
        .filter(|diagnostic| {
            let range = byte_range(&document.text, diagnostic);

            range.start <= offset && offset <= range.end
        })
        .collect()
}

/// Returns where a diagnostic is in a text.
///
/// # Arguments
///
/// * `text` - The document's text.
/// * `diagnostic` - The diagnostic.
///
/// # Returns
///
/// Its byte range.
pub fn byte_range(text: &str, diagnostic: &ServerDiagnostic) -> Range<usize> {
    let start = byte_offset(text, diagnostic.start);

    start..byte_offset(text, diagnostic.end).max(start)
}

/// Draws the open document's errors and warnings in the editor: a red or amber underline and a
/// gutter marker each, replacing those drawn before.  Without a server, or for another
/// document, nothing is drawn.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
fn show_diagnostics(state: &mut ChassisState, cache: &mut WidgetCache) {
    let Some(editor) = cache.get_as_mut::<CodeEditor>(state.ids.code) else {
        return;
    };
    let intelligence = &mut state.intelligence;

    for id in intelligence.decorations.drain(..) {
        editor.remove_decoration(id);
    }

    let Some(document) = &intelligence.document else {
        return;
    };

    // The server's positions are in the text it was sent, which is the editor's.
    let text = editor.text();

    if text != document.text {
        return;
    }

    for diagnostic in intelligence.diagnostics(&document.uri).to_vec() {
        let range = byte_range(&text, &diagnostic);
        let (underline, marker) = match diagnostic.severity {
            Severity::Error => (DecorationKind::ErrorUnderline, DecorationKind::ErrorMarker),
            Severity::Warning => (
                DecorationKind::WarningUnderline,
                DecorationKind::WarningMarker,
            ),
        };

        intelligence
            .decorations
            .push(editor.add_decoration(range.clone(), underline));
        intelligence
            .decorations
            .push(editor.add_decoration(range, marker));
    }
}
