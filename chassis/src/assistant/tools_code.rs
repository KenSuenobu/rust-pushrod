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

//! # Assistant tools: events, handler code, and builds
//!
//! Half of a form is its behavior.  These tools let an assistant attach a handler to a widget's
//! event, write its body, and check that it compiles, using Chassis's own model of which event
//! belongs to which widget: the handler of `OkButton`'s `Clicked` is `on_ok_button_clicked`, in
//! the form's handler file (`src/forms/<form>.rs`), as the [Code tab](crate::code::view) shows it.
//!
//! | Tool | Arguments | What it does |
//! |---|---|---|
//! | `list_events` | [`WidgetArgs`] | A widget's events: each one's handler name, parameters, and whether the handler exists |
//! | `get_handler` | [`HandlerArgs`] | The body of one event's handler, with its signature and line |
//! | `set_handler` | [`SetHandlerArgs`] | Replaces the body of one event's handler on the open form, adding the handler first if there is none |
//! | `get_state_type` | none | The application state the handlers receive, `AppState`, as the project defines it |
//! | `build` | [`BuildArgs`] | Saves and builds the project, or runs a command the person listed, and answers when it is done |
//!
//! `get_build_errors` (a [read tool](super::tools_read)) reads the last build's errors again.
//!
//! `set_handler` works as choosing the event in the inspector does
//! ([`handlers::open`]): the Code tab shows the form's code, a
//! missing handler is added with the parameters its event passes, and the body is then replaced
//! in the editor.  Each is one step of the Code tab's undo history, and the code is unsaved until
//! **Save** (or `build`, which saves first).  A body that would not parse, or that would end the
//! function early, is refused and nothing changes.
//!
//! A handler's body goes in and out without the braces and without the function's own
//! indentation: `get_handler` takes four spaces off each line, and `set_handler` puts them back.
//!
//! `build` answers when the build has ended, not when it starts: the window keeps running, and the
//! tool call waits.  Instead of the project's build it runs a command, such as `cargo test`, only
//! when the person listed exactly that command
//! ([`AssistantPolicy::check_command`](super::policy::AssistantPolicy::check_command)).
//!
//! The [API summary](API_SUMMARY), at the MCP resource [`API_URI`], lists the methods of Pushrod's
//! `Ui` and of the common widgets, so a handler calls functions that exist.  It is generated from
//! Pushrod's source by this module's test `the_api_summary_matches_the_source`; rerun it with
//! `UPDATE_API_SUMMARY=1` to write it again after Pushrod's API changes.
//!
//! An assistant that edits the handler files itself, such as Claude Code, needs none of this:
//! the Code tab reads a changed file again ([`reload_changed`](crate::code::view::reload_changed)).
//!
//! ```mermaid
//! flowchart LR
//!     list[list_events] --> name[Handler name from the widget and event]
//!     name --> get[get_handler: body from the form's code]
//!     name --> set[set_handler]
//!     set --> open[handlers::open: add it if missing]
//!     open --> body[Replace the body in the Code tab]
//!     body --> build[build: save, cargo build]
//!     build -->|when done| errors[Errors, each with its handler]
//! ```

use std::ops::Range;
use std::path::{Path, PathBuf};

use chassis_code_editor::CodeEditor;
use pushrod::engine::Ui;
use pushrod::form::{FormEntry, FormFile, SymbolKind};
use pushrod::registry::EventInfo;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use tree_sitter::{Node, Parser};

use super::server::{LaterReply, ToolReply};
use super::tools_read::{descendants, file_of, get_build_errors, no_args, open_form, parse};
use super::{policy, review};
use crate::app::{self, ChassisState};
use crate::build::{self, Outcome};
use crate::code::handlers::{self, Opened, callback_params};
use crate::code::view::{self, code_of};
use crate::codegen::wiring::handler_names;
use crate::commands::CommandHost;
use crate::commands::catalog::NoArgs;
use crate::project::handlers::{FunctionSource, scan_functions};

/// The name of the tool that builds the project.  It answers later, so the window runs it apart
/// from the others; see [`build`].
pub const BUILD: &str = "build";

/// The name of the `set_handler` tool, whose new body waits for review while review is on.
pub const SET_HANDLER: &str = "set_handler";

/// The address of the MCP resource that holds the [API summary](API_SUMMARY).
pub const API_URI: &str = "chassis://api";

/// The methods of Pushrod's `Ui` and of the common widgets, in Markdown, for writing handlers.
/// Generated from Pushrod's source; see the module's documentation.
pub const API_SUMMARY: &str = include_str!("api_summary.md");

/// The name of the application state the handlers receive.
const STATE_TYPE: &str = "AppState";

/// How a handler's body is indented in the handler file.
const INDENT: &str = "    ";

/// One code tool: its name, what it does, and the JSON schema of its arguments.
#[derive(Debug, Clone, PartialEq)]
pub struct CodeTool {
    /// The tool's name, such as `set_handler`.
    pub name: &'static str,
    /// What it does, in a sentence or two.
    pub description: &'static str,
    /// The JSON schema of its arguments.
    pub schema: Value,
}

/// The arguments of `list_events`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WidgetArgs {
    /// The widget's name, such as `OkButton`, as `get_form` shows it.
    pub widget: String,
    /// The form's name; the open form when left out.
    pub form: Option<String>,
}

/// The arguments of `get_handler`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HandlerArgs {
    /// The widget's name, such as `OkButton`.
    pub widget: String,
    /// The event's name, such as `Clicked`, as `list_events` shows it; whatever the case.
    pub event: String,
    /// The form's name; the open form when left out.
    pub form: Option<String>,
}

/// The arguments of `set_handler`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetHandlerArgs {
    /// The name of a widget on the open form, such as `OkButton`.
    pub widget: String,
    /// The event's name, such as `Clicked`; whatever the case.
    pub event: String,
    /// The handler's new body: the statements inside its braces, without the braces and without
    /// the function's indentation.  An empty body leaves the handler empty.
    pub body: String,
}

/// The arguments of `build`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BuildArgs {
    /// A command to run in the project's folder instead of the project's build, such as
    /// `cargo test`, exactly as the person listed it in Chassis's settings; the project's build
    /// when left out.
    pub command: Option<String>,
}

/// Returns the code tools, `build` among them.
///
/// # Returns
///
/// The tools, in the order of the module's table.
pub fn tools() -> Vec<CodeTool> {
    fn tool<T: JsonSchema>(name: &'static str, description: &'static str) -> CodeTool {
        CodeTool {
            name,
            description,
            schema: schemars::schema_for!(T).to_value(),
        }
    }

    vec![
        tool::<WidgetArgs>(
            "list_events",
            "Lists a widget's events: for each, the handler's name, the parameters it receives after state and ui, and whether the handler exists in the form's code.",
        ),
        tool::<HandlerArgs>(
            "get_handler",
            "Reads the body of the handler of a widget's event, with its signature, file, and line, including unsaved edits.",
        ),
        tool::<SetHandlerArgs>(
            "set_handler",
            "Replaces the body of the handler of a widget's event on the open form, adding the handler with the right signature if there is none. Give the statements inside the braces. Undoable in the Code tab; unsaved until file.save or build. Read the chassis://api resource for Pushrod's real methods first.",
        ),
        tool::<NoArgs>(
            "get_state_type",
            "Reads the application state every handler receives as `state`: AppState, its fields, and its methods, as the project defines it.",
        ),
        tool::<BuildArgs>(
            BUILD,
            "Saves the project and builds it with cargo, without running it, and answers when the build is done: whether it built, and each compiler error with its file, line, message, form, and handler. With `command`, runs a command the person has allowed instead, and answers with its exit code and output.",
        ),
    ]
}

/// Runs a code tool, other than [`BUILD`], which answers later; see [`build`].
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `name` - The tool's name.
/// * `arguments` - Its arguments, as a JSON object; `null` for none.
///
/// # Returns
///
/// `None` when no code tool has the name, so the caller can look further; otherwise the result as
/// JSON, or a message saying what was wrong.
pub fn run(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    name: &str,
    arguments: &Value,
) -> Option<ToolReply> {
    let reply = match name {
        "list_events" => parse(arguments).and_then(|args| list_events(state, args)),
        "get_handler" => parse(arguments).and_then(|args| get_handler(state, args)),
        SET_HANDLER if review::is_holding(state) => parse(arguments)
            .and_then(|args| propose_handler(state, &args))
            .and_then(|(handler, before, after)| {
                review::hold_code(state, &handler, arguments, before, after)
            }),
        SET_HANDLER => parse(arguments).and_then(|args| set_handler(state, host, args)),
        "get_state_type" => no_args(arguments).and_then(|()| get_state_type(state)),
        _ => return None,
    };

    Some(reply)
}

/// Starts the `build` tool: saves and builds the project, as **Run** does but without launching
/// it, or runs a command the person listed.  The call is answered when it ends
/// ([`build_finished`]), or now if it can't start.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `arguments` - The tool's arguments, a [`BuildArgs`].
/// * `reply` - Answers the tool call.
pub(crate) fn build(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    arguments: &Value,
    reply: LaterReply,
) {
    let started = parse::<BuildArgs>(arguments).and_then(|args| match args.command {
        None => build::build_only(state, ui),
        Some(command) => {
            policy::of(state).check_command(&command)?;
            build::run_listed(state, ui, &command)
        }
    });

    match started {
        Ok(()) => state.assistant.builds.push(reply),
        Err(message) => reply.answer(Err(message)),
    }
}

/// Answers every `build` call waiting for the build that just ended.
///
/// # Arguments
///
/// * `state` - The application state; the build's errors have arrived.
/// * `outcome` - How the build ended.
pub(crate) fn build_finished(state: &mut ChassisState, outcome: &Outcome) {
    let waiting = std::mem::take(&mut state.assistant.builds);

    if waiting.is_empty() {
        return;
    }

    let result = build_result(state, outcome);

    for reply in waiting {
        reply.answer(Ok(result.clone()));
    }
}

/// Describes how a build ended, as the `build` tool answers.
///
/// # Arguments
///
/// * `state` - The application state, with the build's errors.
/// * `outcome` - How the build ended.
///
/// # Returns
///
/// `built` (whether it worked), `summary` (the status bar's line), and `errors`, as
/// `get_build_errors` lists them.  For a command, its `command`, `exit_code`, `summary`, and the
/// end of its `output`.
fn build_result(state: &ChassisState, outcome: &Outcome) -> Value {
    let package = state
        .project
        .as_ref()
        .map(|project| project.package().name.clone())
        .unwrap_or_default();
    let (summary, _) = build::describe(outcome, &package);

    if let Outcome::CommandRan {
        command,
        code,
        output,
    } = outcome
    {
        return json!({
            "command": command,
            "exit_code": code,
            "summary": summary,
            "output": output,
        });
    }

    let errors = get_build_errors(state).unwrap_or_else(|_| json!([]));

    json!({
        "built": *outcome == Outcome::Built,
        "summary": summary,
        "errors": errors,
    })
}

/// Finds a form by name, or the open form.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `form` - The form's name; `None` for the open form.
///
/// # Returns
///
/// The resource file and the form.
///
/// # Errors
///
/// A message for no project, no open form, or a name no form has.
fn find_form<'a>(
    state: &'a ChassisState,
    form: Option<&str>,
) -> Result<(&'a FormFile, &'a FormEntry), String> {
    let file = file_of(state)?;
    let name = match form {
        Some(name) => name.to_string(),
        None => open_form(state).ok_or("no form is open; give `form`")?,
    };
    let entry = file.form(&name).ok_or_else(|| {
        let names: Vec<&str> = file.forms.iter().map(|f| f.name.as_str()).collect();

        format!("no form named `{name}`; the forms are {}", names.join(", "))
    })?;

    Ok((file, entry))
}

/// Finds a widget of a form by name.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `form` - The form.
/// * `widget` - The widget's name.
///
/// # Returns
///
/// The widget's object number.
///
/// # Errors
///
/// A message when the form has no widget of that name.
fn find_widget(file: &FormFile, form: &FormEntry, widget: &str) -> Result<u32, String> {
    let objects = descendants(file, form.root);

    file.symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.name == widget && objects.contains(&s.id))
        .map(|s| s.id)
        .ok_or_else(|| {
            format!(
                "no widget named `{widget}` in the form `{}`; get_form shows the names",
                form.name
            )
        })
}

/// One event of a widget, with its handler's name.
struct WidgetEvent {
    /// The event, from the widget registry.
    info: &'static EventInfo,
    /// The name its handler has, such as `on_ok_button_clicked`.
    handler: String,
}

/// Lists a widget's events with their handlers' names, in the order the inspector shows them.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The widget's object number.
///
/// # Returns
///
/// The events; empty for a widget without a name or of a type with no events.
fn widget_events(file: &FormFile, object: u32) -> Vec<WidgetEvent> {
    let registry = app::registry();
    let Some(record) = file.objects.get(object as usize) else {
        return Vec::new();
    };
    let events = registry.all_events(&record.type_name).unwrap_or_default();
    let names = handler_names(file, &registry);

    events
        .into_iter()
        .filter_map(|info| {
            let (_, handler, _) = names
                .iter()
                .find(|(number, _, wiring)| *number == object && wiring.event == info.name)?;

            Some(WidgetEvent {
                info,
                handler: handler.clone(),
            })
        })
        .collect()
}

/// Finds one of a widget's events by name, whatever its case.
///
/// # Arguments
///
/// * `events` - The widget's events.
/// * `widget` - The widget's name, for the message.
/// * `event` - The event's name.
///
/// # Returns
///
/// The event.
///
/// # Errors
///
/// A message listing the widget's events.
fn find_event<'a>(
    events: &'a [WidgetEvent],
    widget: &str,
    event: &str,
) -> Result<&'a WidgetEvent, String> {
    events
        .iter()
        .find(|e| e.info.name.eq_ignore_ascii_case(event.trim()))
        .ok_or_else(|| {
            let names: Vec<&str> = events.iter().map(|e| e.info.name).collect();

            format!(
                "`{widget}` has no event `{event}`; its events are {}",
                names.join(", ")
            )
        })
}

/// Writes an event's parameters, after `state` and `ui`, as JSON.
///
/// # Arguments
///
/// * `info` - The event.
///
/// # Returns
///
/// One `{name, type}` per parameter; `None` for an event that gets no handler of its own.
fn params_json(info: &EventInfo) -> Option<Value> {
    let params = callback_params(info.callback?)?;

    Some(json!(
        params
            .iter()
            .map(|p| json!({ "name": p.name, "type": p.type_path }))
            .collect::<Vec<_>>()
    ))
}

/// Implements `list_events`.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `args` - The widget, and its form.
///
/// # Returns
///
/// The form, the widget, its type, and its events.
///
/// # Errors
///
/// A message for no project, an unknown form, or an unknown widget.
fn list_events(state: &ChassisState, args: WidgetArgs) -> ToolReply {
    let (file, form) = find_form(state, args.form.as_deref())?;
    let object = find_widget(file, form, &args.widget)?;
    let code = code_of(state, form.id, &form.name).map_err(|error| error.to_string())?;
    let functions = scan_functions(&code).map(|(f, _)| f).unwrap_or_default();
    let exists = |name: &str| functions.iter().any(|f| f.name == name);
    let events: Vec<Value> = widget_events(file, object)
        .iter()
        .map(|event| {
            json!({
                "event": event.info.name,
                "description": event.info.description,
                "default": event.info.is_default,
                "handler": event.handler,
                "has_handler": exists(&event.handler),
                "can_have_handler": params_json(event.info).is_some(),
                "params": params_json(event.info).unwrap_or_else(|| json!([])),
            })
        })
        .collect();

    Ok(json!({
        "form": form.name,
        "widget": args.widget,
        "type": file.objects[object as usize].type_name,
        "events": events,
    }))
}

/// Writes a project-relative path the way the tools give it: with `/` between its parts on
/// every platform, so an assistant sees the same path on Windows as elsewhere.
///
/// # Arguments
///
/// * `path` - The path, relative to the project's folder.
///
/// # Returns
///
/// The path with `/` separators.
fn slash_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Writes a handler's body as the tools give it: without the braces, the blank lines at its
/// ends, or the indentation every line shares.
///
/// # Arguments
///
/// * `source` - The handler file.
/// * `body` - The body's bytes, braces included.
///
/// # Returns
///
/// The body's statements.
fn body_text(source: &str, body: Range<usize>) -> String {
    let inside = source
        .get(body.start + 1..body.end.saturating_sub(1))
        .unwrap_or_default();
    let lines: Vec<&str> = inside.lines().map(|line| line.trim_end()).collect();
    let first = lines.iter().position(|line| !line.trim().is_empty());
    let last = lines.iter().rposition(|line| !line.trim().is_empty());
    let (Some(first), Some(last)) = (first, last) else {
        return String::new();
    };
    let lines = &lines[first..=last];
    let shared = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or_default();

    lines
        .iter()
        .map(|line| line.get(shared..).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Writes a body the tools were given as the text between a handler's braces: each line indented
/// as a function's body is, on lines of its own.
///
/// # Arguments
///
/// * `body` - The statements, without braces.
///
/// # Returns
///
/// The text to put between the braces.
fn body_source(body: &str) -> String {
    let lines: Vec<&str> = body.lines().map(str::trim_end).collect();
    let first = lines.iter().position(|line| !line.trim().is_empty());
    let last = lines.iter().rposition(|line| !line.trim().is_empty());
    let (Some(first), Some(last)) = (first, last) else {
        return format!("\n{INDENT}\n");
    };
    let indented: Vec<String> = lines[first..=last]
        .iter()
        .map(|line| {
            if line.is_empty() {
                String::new()
            } else {
                format!("{INDENT}{line}")
            }
        })
        .collect();

    format!("\n{}\n", indented.join("\n"))
}

/// Implements `get_handler`.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `args` - The widget, the event, and the form.
///
/// # Returns
///
/// The handler's name, whether it exists, and when it does its file, line, signature, and body.
/// An event whose registration method another event's handler already has names that handler
/// as `handled_by`.
///
/// # Errors
///
/// A message for no project, an unknown form, widget, or event, or a handler file that can't be
/// read.
fn get_handler(state: &ChassisState, args: HandlerArgs) -> ToolReply {
    let (file, form) = find_form(state, args.form.as_deref())?;
    let object = find_widget(file, form, &args.widget)?;
    let events = widget_events(file, object);
    let event = find_event(&events, &args.widget, &args.event)?;
    let code = code_of(state, form.id, &form.name).map_err(|error| error.to_string())?;
    let functions = scan_functions(&code).map(|(f, _)| f).unwrap_or_default();
    let path = state
        .project
        .as_ref()
        .map(|project| project.code_path(form.id, &form.name))
        .unwrap_or_default();
    let mut result = json!({
        "form": form.name,
        "widget": args.widget,
        "event": event.info.name,
        "handler": event.handler,
        "file": slash_path(&path),
        "exists": false,
    });

    match functions.iter().find(|f| f.name == event.handler) {
        Some(function) => {
            result["exists"] = json!(true);
            result["line"] = json!(function.line);
            result["signature"] = json!(function.signature);
            result["body"] = json!(
                function
                    .body
                    .clone()
                    .map(|body| body_text(&code, body))
                    .unwrap_or_default()
            );
        }
        None => {
            // FocusGained and FocusLost share a registration method, and so one handler.
            let shared = events.iter().find(|other| {
                other.info.callback.is_some()
                    && other.info.callback == event.info.callback
                    && functions.iter().any(|f| f.name == other.handler)
            });

            if let Some(other) = shared {
                result["handled_by"] = json!(other.handler);
            }

            result["can_have_handler"] = json!(params_json(event.info).is_some());
        }
    }

    Ok(result)
}

/// Replaces a function's body in a handler file, refusing a body that would not parse or that
/// would end the function early.
///
/// # Arguments
///
/// * `source` - The handler file.
/// * `name` - The function.
/// * `body` - The statements, as the tools are given them.
///
/// # Returns
///
/// The range to replace (inside the braces) and the text to put there.
///
/// # Errors
///
/// A message when the function is missing, has no body, or the new body would break the file.
fn replace_body(source: &str, name: &str, body: &str) -> Result<(Range<usize>, String), String> {
    let (functions, _) = scan_functions(source).ok_or("the handler file could not be read")?;
    let function = functions
        .iter()
        .find(|f| f.name == name)
        .ok_or_else(|| format!("the code has no function `{name}`"))?;
    let braces = function
        .body
        .clone()
        .ok_or_else(|| format!("`{name}` has no body"))?;
    let range = braces.start + 1..braces.end - 1;
    let text = body_source(body);
    let mut after = source.to_string();

    after.replace_range(range.clone(), &text);

    let refused = || {
        format!("the body does not fit in `{name}`: it must parse, and keep its braces balanced")
    };
    let (functions_after, clean) = scan_functions(&after).ok_or_else(refused)?;
    let same: Option<&FunctionSource> = functions_after.iter().find(|f| f.name == name);
    let fits =
        same.and_then(|f| f.body.clone()) == Some(braces.start..range.start + text.len() + 1);

    if !clean || functions_after.len() != functions.len() || !fits {
        return Err(refused());
    }

    Ok((range, text))
}

/// Implements `set_handler`: opens the handler as the inspector does, adding it if missing, and
/// replaces its body in the Code tab.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `args` - The widget, the event, and the new body.
///
/// # Returns
///
/// The handler, whether it was `created`, its file and line, and its body now.
///
/// # Errors
///
/// A message for no open form, an unknown widget or event, an event that gets no handler of its
/// own, code with syntax errors, or a body that would not parse.  Nothing changes then, except
/// that the Code tab shows the form's code; a body that would not parse is refused before a
/// missing handler is added.
fn set_handler(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    args: SetHandlerArgs,
) -> ToolReply {
    let (object, form_name, event, _) = check_handler(state, &args)?;
    let opened = handlers::open(state, host, object, event).ok_or_else(|| state.message.clone())?;
    let (handler, created) = match opened {
        Opened::Existing(name) => (name, false),
        Opened::Created(name) => (name, true),
    };
    let text = state
        .code
        .buffer()
        .map(|buffer| buffer.text.clone())
        .ok_or("the form's code is not open")?;
    let (range, body) = replace_body(&text, &handler, &args.body)?;
    let editor = host
        .widgets()
        .get_as_mut::<CodeEditor>(state.ids.code)
        .ok_or("the Code tab has no editor")?;

    editor
        .replace_range(range, &body)
        .map_err(|error| format!("the body could not be written: {error:?}"))?;
    view::added(state, host);

    let code = state
        .code
        .buffer()
        .map(|buffer| buffer.text.clone())
        .unwrap_or_default();
    let function = scan_functions(&code)
        .and_then(|(functions, _)| functions.into_iter().find(|f| f.name == handler));
    let path = state
        .project
        .as_ref()
        .zip(file_of(state).ok().and_then(|file| file.form(&form_name)))
        .map(|(project, form)| project.code_path(form.id, &form.name))
        .unwrap_or_default();

    state.message = format!("The assistant wrote {handler}");
    app::refresh_status(host.widgets(), state);

    Ok(json!({
        "form": form_name,
        "widget": args.widget,
        "event": event,
        "handler": handler,
        "created": created,
        "file": slash_path(&path),
        "line": function.as_ref().map(|f| f.line),
        "body": function
            .and_then(|f| f.body)
            .map(|braces| body_text(&code, braces))
            .unwrap_or_default(),
        "saved": false,
    }))
}

/// Checks a `set_handler` call before anything changes: the open form has the widget, the
/// widget has the event, the event gets a handler of its own, and the body parses.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `args` - The widget, the event, and the new body.
///
/// # Returns
///
/// The widget's object number, the form's name, the event's name, and the handler's name.
///
/// # Errors
///
/// A message for no open form, an unknown widget or event, an event that gets no handler of its
/// own, or a body that would not parse.
fn check_handler(
    state: &ChassisState,
    args: &SetHandlerArgs,
) -> Result<(u32, String, &'static str, String), String> {
    let (file, form) = find_form(state, None)?;
    let object = find_widget(file, form, &args.widget)?;
    let events = widget_events(file, object);
    let event = find_event(&events, &args.widget, &args.event)?;

    if params_json(event.info).is_none() {
        return Err(format!(
            "{} has no handler of its own: use Engine::on_event",
            event.info.name
        ));
    }

    // Check the body before the handler is added, so a refused body leaves no stub behind.
    replace_body("fn handler() {\n}\n", "handler", &args.body).map_err(|_| {
        format!(
            "the body does not fit in `{}`: it must parse, and keep its braces balanced",
            event.handler
        )
    })?;

    Ok((
        object,
        form.name.clone(),
        event.info.name,
        event.handler.clone(),
    ))
}

/// Returns the name of the handler a `set_handler` call writes.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `arguments` - The call's arguments.
///
/// # Returns
///
/// The name, such as `on_ok_button_clicked`; `None` for a call that would be refused.
pub(crate) fn handler_named(state: &ChassisState, arguments: &Value) -> Option<String> {
    let args = serde_json::from_value(arguments.clone()).ok()?;

    check_handler(state, &args)
        .ok()
        .map(|(_, _, _, handler)| handler)
}

/// Works out what a `set_handler` call would change, for review, without changing anything.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `args` - The widget, the event, and the new body.
///
/// # Returns
///
/// The handler's name, its body now (empty when there is no handler yet), and the new body.
///
/// # Errors
///
/// The messages of `set_handler`'s checks.
fn propose_handler(
    state: &ChassisState,
    args: &SetHandlerArgs,
) -> Result<(String, String, String), String> {
    let (_, form, event, handler) = check_handler(state, args)?;
    let before = get_handler(
        state,
        HandlerArgs {
            widget: args.widget.clone(),
            event: event.to_string(),
            form: Some(form),
        },
    )
    .ok()
    .and_then(|current| current["body"].as_str().map(str::to_string))
    .unwrap_or_default();

    Ok((handler, before, args.body.clone()))
}

/// A type found in Rust source.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TypeSource {
    /// The line it starts on, from 1, with its doc comments and attributes.
    line: usize,
    /// Its definition as written, with its doc comments and attributes.
    definition: String,
    /// The signatures of the methods of its `impl` blocks in the same file, as written.
    methods: Vec<String>,
}

/// Finds a struct or enum at the top level of Rust source, with the methods the same file gives
/// it.
///
/// # Arguments
///
/// * `source` - The Rust source.
/// * `name` - The type's name, such as `AppState`.
///
/// # Returns
///
/// The type; `None` when the source does not define it.
fn find_type(source: &str, name: &str) -> Option<TypeSource> {
    let mut parser = Parser::new();

    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .ok()?;

    let tree = parser.parse(source, None)?;
    let root = tree.root_node();
    let mut cursor = root.walk();
    let items: Vec<Node<'_>> = root.children(&mut cursor).collect();
    let named = |node: &Node<'_>| {
        node.child_by_field_name("name")
            .and_then(|n| source.get(n.byte_range()))
            == Some(name)
    };
    let found = items
        .iter()
        .find(|node| matches!(node.kind(), "struct_item" | "enum_item") && named(node))?;
    let start = attached_start(source, *found);
    let mut methods = Vec::new();

    for item in items.iter().filter(|node| node.kind() == "impl_item") {
        let own = item.child_by_field_name("trait").is_none()
            && item
                .child_by_field_name("type")
                .and_then(|t| source.get(t.byte_range()))
                .is_some_and(|t| t.split('<').next() == Some(name));
        let Some(body) = item.child_by_field_name("body").filter(|_| own) else {
            continue;
        };
        let mut inner = body.walk();

        for function in body
            .children(&mut inner)
            .filter(|n| n.kind() == "function_item")
        {
            let end = function
                .child_by_field_name("body")
                .map_or(function.end_byte(), |b| b.start_byte());

            if let Some(signature) = source.get(function.start_byte()..end) {
                methods.push(one_line(signature));
            }
        }
    }

    Some(TypeSource {
        line: source[..start].matches('\n').count() + 1,
        definition: source.get(start..found.end_byte())?.to_string(),
        methods,
    })
}

/// Finds where an item starts with the doc comments and attributes right above it.
///
/// # Arguments
///
/// * `source` - The Rust source.
/// * `item` - The item.
///
/// # Returns
///
/// The byte offset.
fn attached_start(source: &str, item: Node<'_>) -> usize {
    let mut start = item.start_byte();
    let mut above = item.prev_sibling();

    while let Some(node) = above {
        let text = &source[node.byte_range()];
        let attached = node.kind() == "attribute_item"
            || (node.kind() == "line_comment"
                && text.starts_with("///")
                && !text.starts_with("////"));

        if !attached {
            break;
        }

        start = node.start_byte();
        above = node.prev_sibling();
    }

    start
}

/// Writes code spread over several lines on one, as a signature reads in a list.
///
/// # Arguments
///
/// * `text` - The code.
///
/// # Returns
///
/// The code with each run of whitespace one space, and none just inside brackets.
fn one_line(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace("( ", "(")
        .replace(", )", ")")
        .replace(" )", ")")
        .replace(",)", ")")
}

/// Implements `get_state_type`: finds `AppState` in the project's sources, the crate root first.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// The type's name, the path the handlers name it by, its file, line, definition, and methods,
/// and the signature every handler has.
///
/// # Errors
///
/// A message for no project, or sources that do not define the type.
fn get_state_type(state: &ChassisState) -> ToolReply {
    let project = state.project.as_ref().ok_or("no project is open")?;
    let storage = project.storage();
    let roots = [PathBuf::from("src/main.rs"), PathBuf::from("src/lib.rs")];
    let mut sources: Vec<PathBuf> = roots.to_vec();
    let mut others: Vec<PathBuf> = storage
        .files()
        .unwrap_or_default()
        .into_iter()
        .filter(|path| path.starts_with("src") && path.extension().is_some_and(|e| e == "rs"))
        .filter(|path| !roots.contains(path))
        .collect();

    others.sort();
    sources.extend(others);

    for path in sources {
        let Ok(text) = storage.read_to_string(Path::new(&path)) else {
            continue;
        };
        let Some(found) = find_type(&text, STATE_TYPE) else {
            continue;
        };

        return Ok(json!({
            "name": STATE_TYPE,
            "path": format!("crate::{STATE_TYPE}"),
            "file": slash_path(&path),
            "line": found.line,
            "definition": found.definition,
            "methods": found.methods,
            "handler_signature": format!(
                "pub fn on_<widget>_<event>(state: &mut {STATE_TYPE}, ui: &mut Ui<'_, {STATE_TYPE}>)"
            ),
        }));
    }

    Err(format!(
        "the project's sources under src/ define no {STATE_TYPE}; handlers receive crate::{STATE_TYPE}"
    ))
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use pushrod::engine::Engine;
    use pushrod::event::EventTarget;
    use pushrod::geometry::size;

    use super::*;
    use crate::app::{WINDOW_H, WINDOW_W};
    use crate::assistant::server::ToolCall;
    use crate::project::{new_project, open_project};

    /// Where the API summary's sections come from, relative to Chassis's folder: the file, the
    /// type, and the section's heading.
    const API_SOURCES: [(&str, &str, &str); 13] = [
        (
            "../src/engine.rs",
            "Ui",
            "`pushrod::engine::Ui`: the `ui` every handler receives",
        ),
        (
            "../src/cache.rs",
            "WidgetCache",
            "`pushrod::cache::WidgetCache`: `ui.widgets()`, every widget of the window",
        ),
        (
            "../pushrod-widgets/src/button.rs",
            "Button",
            "`pushrod_widgets::button::Button`",
        ),
        (
            "../pushrod-widgets/src/check_box.rs",
            "CheckBox",
            "`pushrod_widgets::check_box::CheckBox`",
        ),
        (
            "../pushrod-widgets/src/radio_button.rs",
            "RadioButton",
            "`pushrod_widgets::radio_button::RadioButton`",
        ),
        (
            "../pushrod-widgets/src/text.rs",
            "Text",
            "`pushrod_widgets::text::Text` (a label)",
        ),
        (
            "../pushrod-widgets/src/text_field.rs",
            "TextField",
            "`pushrod_widgets::text_field::TextField`",
        ),
        (
            "../pushrod-widgets/src/text_area.rs",
            "TextArea",
            "`pushrod_widgets::text_area::TextArea`",
        ),
        (
            "../pushrod-widgets/src/slider.rs",
            "Slider",
            "`pushrod_widgets::slider::Slider`",
        ),
        (
            "../pushrod-widgets/src/spin_box.rs",
            "SpinBox",
            "`pushrod_widgets::spin_box::SpinBox`",
        ),
        (
            "../pushrod-widgets/src/combo_box.rs",
            "ComboBox",
            "`pushrod_widgets::combo_box::ComboBox`",
        ),
        (
            "../pushrod-widgets/src/list_view.rs",
            "ListView",
            "`pushrod_widgets::list_view::ListView`",
        ),
        (
            "../pushrod-widgets/src/progress_bar.rs",
            "ProgressBar",
            "`pushrod_widgets::progress_bar::ProgressBar`",
        ),
    ];

    /// Turns doc links into their text: `[`Foo`](crate::Foo)` and `[`Foo`]` become `` `Foo` ``.
    fn unlink(text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;

        while let Some(open) = rest.find('[') {
            let Some(close) = rest[open..].find(']').map(|at| open + at) else {
                break;
            };

            out.push_str(&rest[..open]);
            out.push_str(&rest[open + 1..close]);
            rest = &rest[close + 1..];

            let target = match rest.chars().next() {
                Some('(') => rest.find(')'),
                Some('[') => rest.find(']'),
                _ => None,
            };

            if let Some(end) = target {
                rest = &rest[end + 1..];
            }
        }

        out.push_str(rest);
        out
    }

    /// Returns the first sentence of the doc comments above an item.
    fn first_sentence(source: &str, item: Node<'_>) -> String {
        let mut lines = Vec::new();
        let mut above = item.prev_sibling();

        while let Some(node) = above {
            match node.kind() {
                "attribute_item" => {}
                "line_comment" => match source[node.byte_range()].strip_prefix("///") {
                    Some(line) => lines.push(line.strip_prefix(' ').unwrap_or(line).trim_end()),
                    None => break,
                },
                _ => break,
            }

            above = node.prev_sibling();
        }

        lines.reverse();

        let paragraph: Vec<&str> = lines
            .into_iter()
            .take_while(|line| !line.is_empty())
            .collect();
        let text = unlink(&paragraph.join(" "));

        match text.find(". ") {
            Some(end) => text[..=end].to_string(),
            None => text,
        }
    }

    /// Returns whether an item is hidden from the documentation or deprecated.
    fn hidden(source: &str, item: Node<'_>) -> bool {
        let mut above = item.prev_sibling();

        while let Some(node) = above {
            match node.kind() {
                "attribute_item" => {
                    let text = &source[node.byte_range()];

                    if text.contains("doc(hidden)") || text.contains("deprecated") {
                        return true;
                    }
                }
                "line_comment" => {}
                _ => break,
            }

            above = node.prev_sibling();
        }

        false
    }

    /// Lists the public methods with a `self` borrow in a type's own `impl` blocks: one Markdown
    /// line each, its signature and the first sentence of its docs.
    fn methods_of(source: &str, type_name: &str) -> Vec<String> {
        let mut parser = Parser::new();

        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .unwrap();

        let tree = parser.parse(source, None).unwrap();
        let root = tree.root_node();
        let mut cursor = root.walk();
        let mut lines = Vec::new();

        for item in root
            .children(&mut cursor)
            .filter(|n| n.kind() == "impl_item")
        {
            let own = item.child_by_field_name("trait").is_none()
                && item
                    .child_by_field_name("type")
                    .map(|t| &source[t.byte_range()])
                    .is_some_and(|t| t.split('<').next() == Some(type_name));
            let Some(body) = item.child_by_field_name("body").filter(|_| own) else {
                continue;
            };
            let mut inner = body.walk();

            for function in body
                .children(&mut inner)
                .filter(|n| n.kind() == "function_item")
            {
                let mut parts = function.walk();
                let public = function
                    .children(&mut parts)
                    .any(|n| n.kind() == "visibility_modifier" && &source[n.byte_range()] == "pub");
                let borrows_self = function
                    .child_by_field_name("parameters")
                    .map(|p| &source[p.byte_range()])
                    .is_some_and(|p| p.contains("&self") || p.contains("&mut self"));

                if !public || !borrows_self || hidden(source, function) {
                    continue;
                }

                let end = function
                    .child_by_field_name("body")
                    .map_or(function.end_byte(), |b| b.start_byte());
                let signature = one_line(&source[function.start_byte()..end]);
                let signature = signature.strip_prefix("pub ").unwrap_or(&signature);
                let summary = first_sentence(source, function);

                lines.push(if summary.is_empty() {
                    format!("- `{signature}`")
                } else {
                    format!("- `{signature}`: {summary}")
                });
            }
        }

        lines
    }

    /// Writes the API summary from the sources of Pushrod and its widgets.
    fn summary_from_source(chassis: &Path) -> String {
        let mut text = String::from(
            "<!-- Generated from Pushrod's source by the test `the_api_summary_matches_the_source` \
in chassis/src/assistant/tools_code.rs. Do not edit: run \
`UPDATE_API_SUMMARY=1 cargo test -p pushrod-chassis api_summary` to write it again. -->\n\n\
# Pushrod API for handlers\n\n\
A handler is `pub fn on_<widget>_<event>(state: &mut AppState, ui: &mut Ui<'_, AppState>)`, \
with the event's own parameters after `ui`. It finds a widget by the ID the generated code \
keeps for it, as in `ui.widgets().get_as_mut::<TextField>(id)`, and changes it with the \
methods below. Only these methods exist; each line is the signature as Pushrod declares it, \
and the first sentence of its documentation.\n",
        );

        for (file, type_name, heading) in API_SOURCES {
            // storage-check: allow (Pushrod's own source, not a project)
            let source = std::fs::read_to_string(chassis.join(file))
                .unwrap_or_else(|error| panic!("{file}: {error}"));
            let methods = methods_of(&source, type_name);

            assert!(
                !methods.is_empty(),
                "{file} has no public methods of {type_name}"
            );
            text.push_str(&format!("\n## {heading}\n\n"));

            for line in methods {
                text.push_str(&line);
                text.push('\n');
            }
        }

        text
    }

    #[test]
    fn the_api_summary_matches_the_source() {
        let chassis = Path::new(env!("CARGO_MANIFEST_DIR"));

        // The published package holds Chassis only; the summary is checked in the repository.
        // storage-check: allow (Pushrod's own source, not a project)
        if !chassis.join("../src/engine.rs").is_file() {
            return;
        }

        let generated = summary_from_source(chassis);

        if std::env::var_os("UPDATE_API_SUMMARY").is_some() {
            // storage-check: allow (Pushrod's own source, not a project)
            std::fs::write(chassis.join("src/assistant/api_summary.md"), &generated).unwrap();
            return;
        }

        assert!(
            API_SUMMARY == generated,
            "the API summary is out of date: run UPDATE_API_SUMMARY=1 cargo test -p pushrod-chassis api_summary"
        );
    }

    #[test]
    fn the_api_summary_names_the_calls_handlers_make() {
        for call in [
            "fn widgets(&mut self) -> &mut WidgetCache",
            "fn get_as_mut<",
            "fn set_text(&mut self",
            "fn get_value(&self) -> f64",
        ] {
            assert!(API_SUMMARY.contains(call), "{call}");
        }
    }

    #[test]
    fn doc_links_become_their_text() {
        assert_eq!(
            unlink("Returns the [`Ui`](crate::Ui)."),
            "Returns the `Ui`."
        );
        assert_eq!(unlink("See [`Foo`] and [bar][baz]."), "See `Foo` and bar.");
        assert_eq!(unlink("no links"), "no links");
    }

    #[test]
    fn every_tool_has_an_object_schema_and_a_description() {
        for tool in tools() {
            assert_eq!(
                tool.schema.get("type"),
                Some(&json!("object")),
                "{}",
                tool.name
            );
            assert!(!tool.description.is_empty());
        }
    }

    #[test]
    fn a_body_loses_its_braces_and_indentation_and_gets_them_back() {
        let source = "fn f() {\n    let a = 1;\n\n    if a > 0 {\n        go();\n    }\n}\n";
        let body = 7..source.len() - 1;

        assert_eq!(
            body_text(source, body),
            "let a = 1;\n\nif a > 0 {\n    go();\n}"
        );
        assert_eq!(
            body_source("let a = 1;\n\nif a > 0 {\n    go();\n}"),
            "\n    let a = 1;\n\n    if a > 0 {\n        go();\n    }\n"
        );
        assert_eq!(body_source("  \n"), "\n    \n");
        assert_eq!(body_text("fn f() {\n    \n}", 7..15), "");
    }

    #[test]
    fn a_body_that_breaks_the_function_is_refused() {
        let source = "pub fn on_ok_clicked() {\n    \n}\n\npub fn other() {}\n";
        let (range, text) = replace_body(source, "on_ok_clicked", "go();").unwrap();
        let mut after = source.to_string();

        after.replace_range(range, &text);
        assert_eq!(
            after,
            "pub fn on_ok_clicked() {\n    go();\n}\n\npub fn other() {}\n"
        );

        for broken in ["go(", "}\npub fn sneaky() {", "let x = ;"] {
            assert!(
                replace_body(source, "on_ok_clicked", broken).is_err(),
                "{broken}"
            );
        }

        assert!(replace_body(source, "missing", "go();").is_err());
    }

    #[test]
    fn the_state_type_is_found_with_its_docs_and_methods() {
        let source = "use x;\n\n/// The state.\n#[derive(Default)]\npub struct AppState {\n    pub count: u32,\n}\n\nimpl AppState {\n    pub fn add(\n        &mut self,\n        n: u32,\n    ) {\n        self.count += n;\n    }\n}\n\nimpl Default for Other {}\n";
        let found = find_type(source, "AppState").unwrap();

        assert_eq!(found.line, 3);
        assert!(
            found
                .definition
                .starts_with("/// The state.\n#[derive(Default)]")
        );
        assert!(found.definition.ends_with("pub count: u32,\n}"));
        assert_eq!(found.methods, ["pub fn add(&mut self, n: u32)"]);
        assert!(find_type(source, "Missing").is_none());
    }

    /// Opens Chassis on a new project, in a folder that lives as long as the engine.
    fn window() -> (tempfile::TempDir, Engine<ChassisState>, ChassisState) {
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path().join("hello");
        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        new_project(&root, &app::registry()).unwrap();
        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());
        (dir, engine, state)
    }

    #[test]
    fn a_build_that_cannot_start_is_answered_at_once() {
        let (_dir, mut engine, mut state) = window();
        let (call, mut answer) = ToolCall::new(BUILD.into(), json!({ "now": true }));

        engine.sender().post(EventTarget::ApplicationOnly, call);

        let deadline = Instant::now() + Duration::from_secs(10);
        let reply = loop {
            engine.advance(Instant::now(), &mut state);

            if let Ok(reply) = answer.try_recv() {
                break reply;
            }

            assert!(Instant::now() < deadline, "no answer");
        };

        assert!(reply.unwrap_err().contains("bad arguments"));
        assert!(state.assistant.builds.is_empty());
    }

    #[test]
    fn build_answers_when_done_with_each_errors_handler() {
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path().join("hello");
        let mut project = new_project(&root, &app::registry()).unwrap();
        let mut file = project.resource_file().unwrap().clone();
        let mut button = pushrod::form::ObjectRecord::new("pushrod.button");

        (button.width, button.height) = (120, 36);

        let ok = file.add_object(Some(0), button);

        file.add_symbol(SymbolKind::Id, ok, "OkButton");
        crate::project::save_project(&mut project, file, &app::registry()).unwrap();

        // A project with no dependencies, so it builds quickly.
        // storage-check: allow (the test writes a project for Chassis to open)
        let write = |rel: &str, text: &str| std::fs::write(root.join(rel), text).unwrap();

        write(
            "Cargo.toml",
            "[package]\nname = \"hello\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
             [package.metadata.chassis]\nresources = \"hello.prsc\"\n\n[workspace]\n",
        );
        write(
            "src/main.rs",
            "mod forms;\n\npub struct AppState;\n\nfn main() {}\n",
        );
        write("src/forms/mod.rs", "pub mod main_window;\n");
        write(
            "src/forms/main_window.rs",
            "pub fn on_ok_button_clicked(state: &mut crate::AppState) {}\n",
        );

        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        state.build.cargo = env!("CARGO").into();
        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());
        run(
            &mut state,
            &mut engine,
            "set_handler",
            &json!({ "widget": "OkButton", "event": "Clicked", "body": "let total: u32 = \"three\";" }),
        )
        .unwrap()
        .unwrap();

        let build = |engine: &mut Engine<ChassisState>, state: &mut ChassisState| {
            let (call, mut answer) = ToolCall::new(BUILD.into(), Value::Null);

            engine.sender().post(EventTarget::ApplicationOnly, call);

            let deadline = Instant::now() + Duration::from_secs(180);

            loop {
                engine.advance(Instant::now(), state);

                if let Ok(reply) = answer.try_recv() {
                    break reply.unwrap();
                }

                assert!(Instant::now() < deadline, "the build did not answer");
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        let reply = build(&mut engine, &mut state);

        assert_eq!(reply["built"], false, "{reply}");
        assert!(
            reply["summary"]
                .as_str()
                .unwrap()
                .starts_with("Build failed")
        );

        let errors = reply["errors"].as_array().unwrap();
        let mismatch = errors
            .iter()
            .find(|error| error["code"] == "E0308")
            .unwrap_or_else(|| panic!("no type error in {reply}"));

        assert_eq!(mismatch["handler"], "on_ok_button_clicked");
        assert_eq!(mismatch["form"], "MainWindow");
        assert!(
            mismatch["file"]
                .as_str()
                .unwrap()
                .ends_with("main_window.rs")
        );
        assert!(mismatch["line"].as_u64().unwrap() > 0);
        assert!(!mismatch["message"].as_str().unwrap().is_empty());
        assert!(!state.status.modified, "build saved the handler first");
        assert!(state.assistant.builds.is_empty());

        // Fixed, it builds, and nothing is launched.
        run(
            &mut state,
            &mut engine,
            "set_handler",
            &json!({ "widget": "OkButton", "event": "Clicked", "body": "let _ = state;" }),
        )
        .unwrap()
        .unwrap();

        let reply = build(&mut engine, &mut state);

        assert_eq!(reply["built"], true, "{reply}");
        assert_eq!(reply["errors"], json!([]));
        assert_eq!(state.build.phase, build::Phase::Idle);
    }

    #[test]
    fn a_finished_build_answers_every_waiting_call() {
        let (_dir, _engine, mut state) = window();
        let (first, mut first_answer) = ToolCall::new(BUILD.into(), Value::Null);
        let (second, mut second_answer) = ToolCall::new(BUILD.into(), Value::Null);

        state.assistant.builds = vec![first.later(), second.later()];
        build_finished(&mut state, &Outcome::Built);

        for answer in [&mut first_answer, &mut second_answer] {
            let reply = answer.try_recv().unwrap().unwrap();

            assert_eq!(reply["built"], true);
            assert_eq!(reply["summary"], "Built hello");
            assert_eq!(reply["errors"], json!([]));
        }

        assert!(state.assistant.builds.is_empty());
        build_finished(&mut state, &Outcome::Stopped);
    }
}
