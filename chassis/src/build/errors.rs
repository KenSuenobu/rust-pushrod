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

//! # The error list
//!
//! A build that fails lists its errors above the output panel's lines, one row per error, so
//! nobody has to read the compiler's output to find them:
//!
//! ```text
//!   OUTPUT · 2 errors                                        [Stop]
//!   src/forms/main_window.rs:12:5  error[E0425]: cannot find value `total` in this scope
//!   src/main.rs:4:9  error[E0308]: mismatched types
//!   ──────────────────────────────────────────────────────────────
//!   Building contacts…                                        the log, as before
//! ```
//!
//! * **The errors are Cargo's.**  Each JSON `compiler-message` of level `error` that points at a
//!   place in the code becomes a [`CompileError`] ([`parse_error`]): its file, line, column, and
//!   message.  Warnings, and errors with no place (such as `aborting due to 2 previous errors`),
//!   stay in the log only.
//! * **A click opens the place** ([`open`]): an error in a form's handler file,
//!   `src/forms/<form>.rs`, opens that form in the Code tab with the caret at the error's line
//!   and column.  The Code tab shows handler files only, so for any other file the status bar
//!   says where the error is.
//! * **Errors in a handler are marked on its event.**  When the errors arrive, each one in a
//!   handler file is matched to the function it is in ([`locate`]).  The inspector's Events tab
//!   then shows `!` instead of the dot on that event, and how many errors it has.
//! * **The list empties on the next Run**, and hides when there is nothing in it.
//!
//! ```mermaid
//! flowchart LR
//!     cargo[cargo build JSON] --> parse[parse_error] --> event[BuildEvent::Errors]
//!     event --> locate[locate: form and handler] --> list[Error list]
//!     locate --> events[Events tab: ! on the event]
//!     list -->|click| open[open] --> code[Code tab at the line]
//! ```

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::form::FormFile;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::list_view::ListView;
use pushrod_widgets::text::Text;
use serde_json::Value;

use crate::app::{self, ChassisState};
use crate::code::{handlers, view};
use crate::codegen::wiring::form_handler_names;
use crate::commands::CommandHost;
use crate::designer::selection;
use crate::inspector::{self, events};
use crate::output_panel::{self, OutputPanelIds};
use crate::project::Project;
use crate::project::handlers::scan_functions;
use crate::project_drawer::ResourceKind;

/// One compiler error with the place in the code it points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileError {
    /// The file, as Cargo names it: relative to the workspace, such as `src/forms/main_window.rs`,
    /// or absolute for a file outside it.
    pub file: PathBuf,
    /// The line, from 1.
    pub line: usize,
    /// The column, from 1, in characters.
    pub column: usize,
    /// The error's code, such as `E0425`; `None` when it has none.
    pub code: Option<String>,
    /// The message, such as ``cannot find value `total` in this scope``.
    pub message: String,
}

impl CompileError {
    /// Returns the error's row in the list.
    ///
    /// # Returns
    ///
    /// The place and the message, such as
    /// ``src/main.rs:4:9  error[E0308]: mismatched types``.
    pub fn text(&self) -> String {
        let kind = match &self.code {
            Some(code) => format!("error[{code}]"),
            None => "error".to_string(),
        };

        format!(
            "{}:{}:{}  {kind}: {}",
            self.file.display(),
            self.line,
            self.column,
            self.message
        )
    }
}

/// Reads a compiler error from one line of `cargo build --message-format=json`.
///
/// # Arguments
///
/// * `line` - The line, as Cargo wrote it to standard output.
///
/// # Returns
///
/// The error; `None` for anything else: a line that is not a compiler message, a warning or a
/// note, or an error that points at no place in the code.
pub fn parse_error(line: &str) -> Option<CompileError> {
    let message: Value = serde_json::from_str(line).ok()?;

    if message.get("reason")?.as_str()? != "compiler-message" {
        return None;
    }

    let diagnostic = message.get("message")?;

    if !diagnostic.get("level")?.as_str()?.starts_with("error") {
        return None;
    }

    let spans = diagnostic.get("spans")?.as_array()?;
    let span = spans
        .iter()
        .find(|span| span["is_primary"].as_bool() == Some(true))
        .or_else(|| spans.first())?;
    let number = |key: &str| {
        span.get(key)
            .and_then(Value::as_u64)
            .and_then(|n| usize::try_from(n).ok())
    };

    Some(CompileError {
        file: PathBuf::from(span.get("file_name")?.as_str()?),
        line: number("line_start")?.max(1),
        column: number("column_start").unwrap_or(1).max(1),
        code: diagnostic["code"]["code"].as_str().map(str::to_string),
        message: diagnostic
            .get("message")?
            .as_str()?
            .lines()
            .next()
            .unwrap_or_default()
            .to_string(),
    })
}

/// A listed error, with the form and the handler it is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorEntry {
    /// The error.
    pub error: CompileError,
    /// The stable ID of the form whose handler file it is in; `None` for any other file.
    pub form: Option<u32>,
    /// The widget's handler it is in, such as `on_ok_button_clicked`; `None` outside every
    /// handler.
    pub handler: Option<String>,
}

/// Finds the form and the handler of each error.
///
/// # Arguments
///
/// * `errors` - The errors, in the order Cargo reported them.
/// * `project` - The project that was built.
/// * `file` - Its resource file.
/// * `code_of` - Returns a form's code as it was built, from its stable ID and name; `None` if
///   it cannot be read.
///
/// # Returns
///
/// One entry per error, in the same order.
pub fn locate(
    errors: &[CompileError],
    project: &Project,
    file: &FormFile,
    code_of: impl Fn(u32, &str) -> Option<String>,
) -> Vec<ErrorEntry> {
    let registry = app::registry();

    errors
        .iter()
        .map(|error| {
            let form = file
                .forms
                .iter()
                .find(|form| error.file.ends_with(project.code_path(form.id, &form.name)));
            let handler = form.and_then(|form| {
                let text = code_of(form.id, &form.name)?;
                let (functions, _) = scan_functions(&text)?;
                let function = functions.into_iter().find(|function| {
                    let last = function.line + text[function.range.clone()].matches('\n').count();

                    (function.line..=last).contains(&error.line)
                })?;
                let is_handler = form_handler_names(file, &registry, form.root)
                    .iter()
                    .any(|(_, name, _)| *name == function.name);

                is_handler.then_some(function.name)
            });

            ErrorEntry {
                error: error.clone(),
                form: form.map(|form| form.id),
                handler,
            }
        })
        .collect()
}

/// Counts the errors in each handler of one form.
///
/// # Arguments
///
/// * `entries` - The listed errors.
/// * `form` - The form's stable ID.
///
/// # Returns
///
/// The number of errors by handler name; handlers with none are left out.
pub fn handler_errors(entries: &[ErrorEntry], form: u32) -> HashMap<String, usize> {
    let mut counts = HashMap::new();

    for entry in entries.iter().filter(|entry| entry.form == Some(form)) {
        if let Some(handler) = &entry.handler {
            *counts.entry(handler.clone()).or_insert(0) += 1;
        }
    }

    counts
}

/// Returns the output panel's caption for a number of errors.
///
/// # Arguments
///
/// * `count` - How many errors are listed.
///
/// # Returns
///
/// `OUTPUT` with none, otherwise `OUTPUT · 1 error` or `OUTPUT · 2 errors`.
pub fn caption(count: usize) -> String {
    match count {
        0 => output_panel::CAPTION.to_string(),
        1 => format!("{} · 1 error", output_panel::CAPTION),
        n => format!("{} · {n} errors", output_panel::CAPTION),
    }
}

/// Shows errors in the list, and their number in the caption.  The list hides while it is empty.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The output panel's widgets.
/// * `entries` - The errors.
pub fn show(cache: &mut WidgetCache, ids: &OutputPanelIds, entries: &[ErrorEntry]) {
    let rows = entries.iter().map(|entry| entry.error.text()).collect();

    events::set_items(cache, ids.errors, rows);

    if let Some(list) = cache.get_as_mut::<ListView>(ids.errors)
        && list.is_hidden() != entries.is_empty()
    {
        list.set_hidden(entries.is_empty());
    }

    let caption = caption(entries.len());

    if let Some(text) = cache.get_as_mut::<Text>(ids.caption)
        && text.get_text() != caption
    {
        text.set_text(caption);
    }
}

/// Takes a build's errors: finds their forms and handlers, lists them, and marks the handlers'
/// events in the inspector.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `errors` - The errors, in the order Cargo reported them.
pub fn receive(state: &mut ChassisState, host: &mut impl CommandHost, errors: &[CompileError]) {
    let entries = match (&state.project, &state.resources) {
        (Some(project), Some(file)) => locate(errors, project, file, |form, name| {
            view::code_of(state, form, name).ok()
        }),
        _ => errors
            .iter()
            .map(|error| ErrorEntry {
                error: error.clone(),
                form: None,
                handler: None,
            })
            .collect(),
    };

    state.build.errors.extend(entries);
    show_all(state, host);
}

/// Empties the list and takes the marks off the events, as a new Run does.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
pub fn clear(state: &mut ChassisState, host: &mut impl CommandHost) {
    if state.build.errors.is_empty() {
        return;
    }

    state.build.errors.clear();
    show_all(state, host);
}

/// Shows the listed errors in the output panel and the inspector's Events tab.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
fn show_all(state: &ChassisState, host: &mut impl CommandHost) {
    show(host.widgets(), &state.ids.output, &state.build.errors);

    let summary = selection::current(host.widgets(), state);

    inspector::refresh(host.widgets(), state, summary);
}

/// Opens a listed error's place: its form in the Code tab, with the caret at the error.  For an
/// error outside the forms' handler files, the status bar says where it is.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `index` - The error's row in the list.
///
/// # Returns
///
/// `true` if the Code tab shows the error.
pub fn open(state: &mut ChassisState, host: &mut impl CommandHost, index: usize) -> bool {
    let Some(entry) = state.build.errors.get(index).cloned() else {
        return false;
    };
    let form = entry
        .form
        .and_then(|id| state.resources.as_ref()?.form_by_id(id))
        .map(|form| form.name.clone());
    let Some(form) = form else {
        state.message = format!(
            "{} is not a form's code: open it in your editor",
            place(&entry.error.file, entry.error.line)
        );
        app::refresh_status(host.widgets(), state);
        return false;
    };

    if state.editor.form() != Some(form.as_str()) {
        app::open_resource(state, host, ResourceKind::Forms, &form);
    }

    handlers::show_code(state, host);

    let shown = view::go_to(state, host, entry.error.line, entry.error.column);

    state.message = entry.error.text();
    app::refresh_status(host.widgets(), state);
    shown
}

/// Writes a file and line as `file:line`.
///
/// # Arguments
///
/// * `file` - The file.
/// * `line` - The line, from 1.
///
/// # Returns
///
/// The place.
fn place(file: &Path, line: usize) -> String {
    format!("{}:{line}", file.display())
}

/// Makes a click on a row of the error list open the error's place.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `list` - The error list, [`OutputPanelIds::errors`].
pub fn connect(engine: &mut Engine<ChassisState>, list: WidgetId) {
    engine.on_selection_change(list, move |state: &mut ChassisState, ui| {
        let Some(view) = ui.widgets().get_as_mut::<ListView>(list) else {
            return;
        };
        let Some(&row) = view.selected_rows().first() else {
            return;
        };

        view.clear_selection();
        open(state, ui, row);
    });
}
