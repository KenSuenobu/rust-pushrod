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

//! # Common actions, written as Rust
//!
//! "This button opens the Settings form" is chosen in the inspector's Events tab, from a list of
//! common actions ([`CommonAction`]), and lives in the form's code, never in the form file
//! ([decision 1]).  Chassis writes the event's handler: short, commented Rust that a beginner can
//! read, such as
//!
//! ```text
//! pub fn on_open_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
//!     // Chassis action: show form Settings, modal
//!     // Chassis wrote this from the Events tab.  Change it, and it is yours: Chassis leaves it alone.
//!     use crate::generated::{common_actions, ids};
//!
//!     // Open the Settings form in a window of its own.  `true` makes it modal: this window
//!     // takes no input until that one closes.
//!     common_actions::show_form(ui, ids::forms::SETTINGS, true);
//! }
//! ```
//!
//! * **The first line says which action it is** ([`MARKER`]), so Chassis reads it back from the
//!   code ([`read`]) and the Events tab can show it, also after the project is opened again.
//! * **A handler is Chassis's while its body reads as Chassis writes it**, whatever its spacing.
//!   Once someone changes it, it is **edited** ([`HandlerCode::Edited`]): it is theirs, and
//!   choosing another action never overwrites it ([`set`]).
//! * **The generated `common_actions` module** ([`common_actions_source`]) does what Rust alone
//!   cannot do in one line: open any form in a window of its own, close one and report whether it
//!   was accepted or canceled, and find a widget of the handler's own form.  It is written only
//!   when a form's code uses it ([`uses_common_actions`]), and the generated wiring tells it
//!   which form each window shows.
//!
//! ```mermaid
//! flowchart LR
//!     row[Events tab row] --> dialog[Action dialog]
//!     dialog --> set[set: the handler written]
//!     set --> code[The form's handler file]
//!     code --> read[read: written, edited, or code]
//!     read --> row
//!     code --> module[Generated common_actions module]
//! ```
//!
//! [decision 1]: https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/decisions/0001-the-form-describes-rust-decides.md

use std::path::PathBuf;

use pushrod::form::FormValue;
use pushrod::form::codegen::constant_name;
use pushrod::form::{FormFile, MenuItem, Property, SymbolKind};
use pushrod::properties::PropertyKind;

use crate::code::handlers::{Param, stub};
use crate::code::imports;
use crate::project::handlers::scan_functions;
use crate::project::resources::ResourceError;
use crate::project::{Project, form_module};

/// The comment that starts every handler Chassis writes for a common action, followed by the
/// action ([`CommonAction::spec`]).
pub const MARKER: &str = "// Chassis action: ";

/// The comment under [`MARKER`], which says whose the handler is.
pub const OWNERSHIP: &str = "// Chassis wrote this from the Events tab.  Change it, and it is yours: Chassis leaves it alone.";

/// The generated module the handlers call, relative to the project.
pub const MODULE_FILE: &str = "src/generated/common_actions.rs";

/// The generated module's name, as `src/generated/mod.rs` lists it.
pub const MODULE: &str = "common_actions";

/// What a row of the Events tab says for a handler someone changed.
pub const EDITED: &str = "edited in code";

/// How a form is closed, as [`CommonAction::CloseForm`] reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The form's work was accepted, as an OK button does.
    Accepted,
    /// The form's work was canceled, as a Cancel button does.
    Canceled,
}

impl Outcome {
    /// Returns the outcome as the action's description and the Action dialog write it.
    ///
    /// # Returns
    ///
    /// `accepted` or `canceled`.
    pub fn label(self) -> &'static str {
        match self {
            Outcome::Accepted => "accepted",
            Outcome::Canceled => "canceled",
        }
    }

    /// Returns the variant of the generated module's `Outcome` the handler names.
    ///
    /// # Returns
    ///
    /// `Accepted` or `Canceled`.
    fn variant(self) -> &'static str {
        match self {
            Outcome::Accepted => "Accepted",
            Outcome::Canceled => "Canceled",
        }
    }

    /// Finds the outcome a label names.
    ///
    /// # Arguments
    ///
    /// * `label` - `accepted` or `canceled`.
    ///
    /// # Returns
    ///
    /// The outcome; `None` for any other text.
    pub fn from_label(label: &str) -> Option<Self> {
        [Outcome::Accepted, Outcome::Canceled]
            .into_iter()
            .find(|o| o.label() == label)
    }
}

/// The value a [`CommonAction::SetProperty`] gives a property.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// True or false.
    Bool(bool),
    /// A whole number.
    Int(i64),
    /// A number with a fractional part.
    Float(f64),
    /// Text.
    Text(String),
    /// The value another widget's property has when the event happens.
    Property {
        /// The other widget's name, such as `VolumeSlider`.
        widget: String,
        /// Its property, such as `value`.
        property: String,
    },
}

impl Value {
    /// Reads a value typed for a property of a kind.
    ///
    /// # Arguments
    ///
    /// * `kind` - The property's kind.
    /// * `text` - What was typed: `true` or `false`, a number, or any text.
    ///
    /// # Returns
    ///
    /// The value; `None` when the text is not a value of that kind (a color is never one).
    pub fn parse(kind: PropertyKind, text: &str) -> Option<Self> {
        let trimmed = text.trim();

        match kind {
            PropertyKind::Bool => match trimmed {
                "true" => Some(Value::Bool(true)),
                "false" => Some(Value::Bool(false)),
                _ => None,
            },
            PropertyKind::Int => trimmed.parse().ok().map(Value::Int),
            PropertyKind::Float => trimmed
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite())
                .map(Value::Float),
            PropertyKind::Text => Some(Value::Text(text.to_string())),
            _ => None,
        }
    }

    /// Returns the value as the action's description writes it.
    ///
    /// # Returns
    ///
    /// `true`, `4`, `2.5`, a quoted text such as `"Hello"`, or `VolumeSlider.value`.
    fn spec(&self) -> String {
        match self {
            Value::Bool(on) => on.to_string(),
            Value::Int(n) => n.to_string(),
            Value::Float(n) => format!("{n:?}"),
            Value::Text(text) => quote(text),
            Value::Property { widget, property } => format!("{widget}.{property}"),
        }
    }

    /// Reads a value as [`Value::spec`] writes it.
    ///
    /// # Arguments
    ///
    /// * `text` - The value's description.
    ///
    /// # Returns
    ///
    /// The value; `None` when the text is none.
    fn from_spec(text: &str) -> Option<Self> {
        if text.starts_with('"') {
            let (value, rest) = unquote(text)?;

            return rest.is_empty().then_some(Value::Text(value));
        }

        match text {
            "true" => return Some(Value::Bool(true)),
            "false" => return Some(Value::Bool(false)),
            _ => {}
        }

        if let Ok(n) = text.parse::<i64>() {
            return Some(Value::Int(n));
        }

        if text.contains(['.', 'e', 'E'])
            && let Ok(n) = text.parse::<f64>()
        {
            return Some(Value::Float(n));
        }

        let (widget, property) = text.split_once('.')?;

        (is_name(widget) && is_name(property)).then(|| Value::Property {
            widget: widget.to_string(),
            property: property.to_string(),
        })
    }

    /// Returns the Rust expression of a fixed value.
    ///
    /// # Returns
    ///
    /// Such as `PropertyValue::Text("Hello".to_string())`; `None` for [`Value::Property`].
    fn rust(&self) -> Option<String> {
        match self {
            Value::Bool(on) => Some(format!("PropertyValue::Bool({on})")),
            Value::Int(n) => Some(format!("PropertyValue::Int({n})")),
            Value::Float(n) => Some(format!("PropertyValue::Float({n:?})")),
            Value::Text(text) => Some(format!("PropertyValue::Text({}.to_string())", quote(text))),
            Value::Property { .. } => None,
        }
    }
}

/// An action an event can take with no code typed, chosen in the Events tab.
#[derive(Debug, Clone, PartialEq)]
pub enum CommonAction {
    /// Opens a form in a window of its own.
    ShowForm {
        /// The form's name, such as `Settings`.
        form: String,
        /// Whether the window that shows it takes no input until it closes.
        modal: bool,
    },
    /// Closes the handler's own form, and reports how.
    CloseForm {
        /// Whether it was accepted or canceled.
        outcome: Outcome,
    },
    /// Shows a message over the window, with an OK button.
    ShowMessage {
        /// The message.
        text: String,
    },
    /// Sets a property of a widget of the handler's form.
    SetProperty {
        /// The widget's name, such as `NameLabel`.
        widget: String,
        /// The property, such as `text`.
        property: String,
        /// The value it gets.
        value: Value,
    },
    /// Runs an action from the action list, as its menu item or button would.
    RunAction {
        /// The action's name, such as `save`.
        action: String,
    },
    /// Opens a URL in the system browser.
    OpenUrl {
        /// The URL.
        url: String,
    },
}

/// The kinds of common action, in the order the Action dialog lists them.
pub const KINDS: [&str; 6] = [
    "Show a form",
    "Close this form",
    "Show a message",
    "Set a property",
    "Run an action",
    "Open a URL",
];

impl CommonAction {
    /// Returns the kind of action, as [`KINDS`] lists it.
    ///
    /// # Returns
    ///
    /// Such as `Show a form`.
    pub fn kind(&self) -> &'static str {
        KINDS[match self {
            CommonAction::ShowForm { .. } => 0,
            CommonAction::CloseForm { .. } => 1,
            CommonAction::ShowMessage { .. } => 2,
            CommonAction::SetProperty { .. } => 3,
            CommonAction::RunAction { .. } => 4,
            CommonAction::OpenUrl { .. } => 5,
        }]
    }

    /// Describes the action: what the first line of its handler says after [`MARKER`], and the
    /// Events tab shows.
    ///
    /// # Returns
    ///
    /// Such as `show form Settings, modal`, `close this form, accepted`, `show message "Saved."`,
    /// `set NameLabel.text to "Hello"`, `run action "save"`, or `open URL "https://example.com"`.
    pub fn spec(&self) -> String {
        match self {
            CommonAction::ShowForm { form, modal: true } => format!("show form {form}, modal"),
            CommonAction::ShowForm { form, modal: false } => format!("show form {form}"),
            CommonAction::CloseForm { outcome } => format!("close this form, {}", outcome.label()),
            CommonAction::ShowMessage { text } => format!("show message {}", quote(text)),
            CommonAction::SetProperty {
                widget,
                property,
                value,
            } => format!("set {widget}.{property} to {}", value.spec()),
            CommonAction::RunAction { action } => format!("run action {}", quote(action)),
            CommonAction::OpenUrl { url } => format!("open URL {}", quote(url)),
        }
    }

    /// Reads an action as [`CommonAction::spec`] writes it.
    ///
    /// # Arguments
    ///
    /// * `spec` - The description.
    ///
    /// # Returns
    ///
    /// The action; `None` when the text describes none.
    pub fn from_spec(spec: &str) -> Option<Self> {
        let quoted = |text: &str| {
            let (value, rest) = unquote(text)?;

            rest.is_empty().then_some(value)
        };

        if let Some(rest) = spec.strip_prefix("show form ") {
            let (form, modal) = match rest.strip_suffix(", modal") {
                Some(form) => (form, true),
                None => (rest, false),
            };

            return is_name(form).then(|| CommonAction::ShowForm {
                form: form.to_string(),
                modal,
            });
        }

        if let Some(rest) = spec.strip_prefix("close this form, ") {
            return Outcome::from_label(rest).map(|outcome| CommonAction::CloseForm { outcome });
        }

        if let Some(rest) = spec.strip_prefix("show message ") {
            return quoted(rest).map(|text| CommonAction::ShowMessage { text });
        }

        if let Some(rest) = spec.strip_prefix("run action ") {
            return quoted(rest).map(|action| CommonAction::RunAction { action });
        }

        if let Some(rest) = spec.strip_prefix("open URL ") {
            return quoted(rest).map(|url| CommonAction::OpenUrl { url });
        }

        let rest = spec.strip_prefix("set ")?;
        let (target, value) = rest.split_once(" to ")?;
        let (widget, property) = target.split_once('.')?;

        (is_name(widget) && is_name(property)).then_some(())?;

        Some(CommonAction::SetProperty {
            widget: widget.to_string(),
            property: property.to_string(),
            value: Value::from_spec(value)?,
        })
    }

    /// Writes the body of the handler that does the action: commented Rust, between the braces.
    ///
    /// # Arguments
    ///
    /// * `module` - The module of the handler's form in the generated `ids`, such as
    ///   `main_window`, for the widgets it names.
    ///
    /// # Returns
    ///
    /// The lines, each indented four spaces and ending in a line break; `None` when a name it
    /// needs is not a usable Rust identifier.
    pub fn body(&self, module: &str) -> Option<String> {
        let constant = |name: &str| constant_name(name).ok();
        let mut lines = vec![format!("{MARKER}{}", self.spec()), OWNERSHIP.to_string()];

        match self {
            CommonAction::ShowForm { form, modal } => {
                let modal_note = if *modal {
                    "`true` makes it modal: this window\n// takes no input until that one closes."
                } else {
                    "`false`: this window keeps working\n// while it is open."
                };

                lines.extend([
                    "use crate::generated::{common_actions, ids};".to_string(),
                    String::new(),
                    format!("// Open the {form} form in a window of its own.  {modal_note}"),
                    format!(
                        "common_actions::show_form(ui, ids::forms::{}, {modal});",
                        constant(form)?
                    ),
                ]);
            }
            CommonAction::CloseForm { outcome } => lines.extend([
                "use crate::generated::common_actions::{self, Outcome};".to_string(),
                String::new(),
                format!(
                    "// Close this form, and report that it was {}.  The program reads the report\n\
                     // with `common_actions::outcome` and decides what it means.",
                    outcome.label()
                ),
                format!("common_actions::close_form(ui, Outcome::{});", outcome.variant()),
            ]),
            CommonAction::ShowMessage { text } => lines.extend([
                "use pushrod_widgets::alert::{AlertExt, AlertKind};".to_string(),
                String::new(),
                "// Show a message over this window, with an OK button that closes it.".to_string(),
                format!(
                    "ui.alert(AlertKind::Info, {}, \"\", &[], 0, |_, _, _| {{}});",
                    quote(text)
                ),
            ]),
            CommonAction::SetProperty {
                widget,
                property,
                value: Value::Property {
                    widget: source,
                    property: source_property,
                },
            } => lines.extend([
                "use crate::generated::{common_actions, ids};".to_string(),
                String::new(),
                format!(
                    "// Give the `{property}` of {widget} the `{source_property}` of {source}."
                ),
                format!(
                    "if let Some(value) = common_actions::property(ui, ids::{module}::{}, {source_property:?}) {{",
                    constant(source)?
                ),
                format!(
                    "    common_actions::set_property(ui, ids::{module}::{}, {property:?}, &value);",
                    constant(widget)?
                ),
                "}".to_string(),
            ]),
            CommonAction::SetProperty {
                widget,
                property,
                value,
            } => lines.extend([
                "use crate::generated::{common_actions, ids};".to_string(),
                "use pushrod::registry::PropertyValue;".to_string(),
                String::new(),
                format!("// Give the `{property}` of {widget} a new value."),
                format!(
                    "common_actions::set_property(ui, ids::{module}::{}, {property:?}, &{});",
                    constant(widget)?,
                    value.rust()?
                ),
            ]),
            CommonAction::RunAction { action } => lines.extend([
                String::new(),
                "// Run the action, as its menu item, shortcut, or button would.  Nothing happens\n\
                 // when no action of that name is registered, or it is disabled."
                    .to_string(),
                format!("if let Some(action) = ui.actions().find_by_name({}) {{", quote(action)),
                "    ui.trigger_action(action);".to_string(),
                "}".to_string(),
            ]),
            CommonAction::OpenUrl { url } => lines.extend([
                String::new(),
                "// Open the page in the system browser once this handler returns.".to_string(),
                format!("ui.open_url({});", quote(url)),
            ]),
        }

        let mut out = String::new();

        for line in lines.iter().flat_map(|l| l.split('\n')) {
            if line.is_empty() {
                out.push('\n');
            } else {
                out.push_str(&format!("    {line}\n"));
            }
        }

        Some(out)
    }
}

/// Says whether a text is a name an action's description can hold: a widget's, form's, or
/// property's.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// `true` for letters, digits, and `_`, at least one.
fn is_name(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// Writes text as a Rust string literal, which is also how an action's description quotes it.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// The literal, with `"`, `\`, and control characters escaped.
pub fn quote(text: &str) -> String {
    let mut out = String::from('"');

    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => out.push(c),
        }
    }

    out.push('"');
    out
}

/// Reads a string literal as [`quote()`] writes it, from the start of a text.
///
/// # Arguments
///
/// * `text` - The text, starting with `"`.
///
/// # Returns
///
/// The string and the rest of the text; `None` when the text does not start with a literal.
pub fn unquote(text: &str) -> Option<(String, &str)> {
    let mut chars = text.strip_prefix('"')?.char_indices();
    let mut out = String::new();

    while let Some((at, c)) = chars.next() {
        match c {
            '"' => return Some((out, &text[at + 2..])),
            '\\' => match chars.next()?.1 {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'u' => {
                    let mut hex = String::new();

                    if chars.next()?.1 != '{' {
                        return None;
                    }

                    for (_, c) in chars.by_ref() {
                        if c == '}' {
                            break;
                        }

                        hex.push(c);
                    }

                    out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                }
                c => out.push(c),
            },
            c => out.push(c),
        }
    }

    None
}

/// Writes Rust without its spaces, line breaks, and trailing commas, outside string literals,
/// so two ways to lay out the same code compare equal.  `cargo fmt` changes only those.
///
/// # Arguments
///
/// * `text` - The code.
///
/// # Returns
///
/// The code, compacted.
fn compact(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut quoted = false;

    while let Some(c) = chars.next() {
        if quoted {
            out.push(c);

            match c {
                '\\' => out.extend(chars.next()),
                '"' => quoted = false,
                _ => {}
            }
        } else if c == '"' {
            quoted = true;
            out.push(c);
        } else if !c.is_whitespace() {
            out.push(c);
        }

        // A comma right before a closing bracket is `cargo fmt`'s.
        if !quoted && matches!(c, ')' | ']' | '}') && out.len() >= 2 {
            let before = out.len() - 2;

            if out.as_bytes()[before] == b',' {
                out.remove(before);
            }
        }
    }

    out
}

/// What a handler's code is, as the Events tab shows it.
#[derive(Debug, Clone, PartialEq)]
pub enum HandlerCode {
    /// The body is empty: an action can be written into it.
    Empty,
    /// Chassis wrote the body for this action, and nobody changed it.
    Written(CommonAction),
    /// Chassis wrote the body, and someone changed it: it is theirs.  The action is the one its
    /// first line names, when that can still be read.
    Edited(Option<CommonAction>),
    /// Someone wrote the body.
    Code,
}

impl HandlerCode {
    /// Says whether Chassis may write an action into the handler.
    ///
    /// # Returns
    ///
    /// `true` for an empty handler, and for one Chassis wrote that nobody changed.
    pub fn replaceable(&self) -> bool {
        matches!(self, HandlerCode::Empty | HandlerCode::Written(_))
    }

    /// Returns what the Events tab says about the handler after its name.
    ///
    /// # Returns
    ///
    /// The action's description, [`EDITED`], or nothing.
    pub fn note(&self) -> String {
        match self {
            HandlerCode::Written(action) => action.spec(),
            HandlerCode::Edited(_) => EDITED.to_string(),
            HandlerCode::Empty | HandlerCode::Code => String::new(),
        }
    }
}

/// Reads what a function's body holds.
///
/// # Arguments
///
/// * `source` - The form's code.
/// * `module` - The form's module in the generated `ids`.
/// * `handler` - The handler's name.
///
/// # Returns
///
/// What the handler is; `None` when the code has no such function, or it has no body.
pub fn read(source: &str, module: &str, handler: &str) -> Option<HandlerCode> {
    let (functions, _) = scan_functions(source)?;
    let body = functions.into_iter().find(|f| f.name == handler)?.body?;
    let inside = source.get(body.start + 1..body.end.saturating_sub(1))?;

    Some(classify(inside, module))
}

/// Reads what a body holds; see [`read`].
///
/// # Arguments
///
/// * `inside` - The body, without its braces.
/// * `module` - The form's module in the generated `ids`.
///
/// # Returns
///
/// What the handler is.
fn classify(inside: &str, module: &str) -> HandlerCode {
    let trimmed = inside.trim();

    if trimmed.is_empty() {
        return HandlerCode::Empty;
    }

    let Some(first) = trimmed.lines().next() else {
        return HandlerCode::Code;
    };
    let Some(spec) = first.trim().strip_prefix(MARKER.trim_end()) else {
        return HandlerCode::Code;
    };
    let Some(action) = CommonAction::from_spec(spec.trim()) else {
        return HandlerCode::Edited(None);
    };
    let written = action
        .body(module)
        .is_some_and(|body| compact(&body) == compact(inside));

    if written {
        HandlerCode::Written(action)
    } else {
        HandlerCode::Edited(Some(action))
    }
}

/// Writes an action into a form's code: the handler's body is replaced, or the handler is added
/// at the end of the file with the `use` lines its signature needs.
///
/// # Arguments
///
/// * `source` - The form's code.
/// * `module` - The form's module, such as `main_window`.
/// * `handler` - The handler's name.
/// * `params` - Its parameters after `state` and `ui`, for a handler that is added.
/// * `action` - The action.
///
/// # Returns
///
/// The new code.
///
/// # Errors
///
/// A [`ResourceError`] when the code has syntax errors, the handler was written or changed by
/// hand, or a name the action needs is not a usable Rust identifier.
pub fn set(
    source: &str,
    module: &str,
    handler: &str,
    params: &[Param],
    action: &CommonAction,
) -> Result<String, ResourceError> {
    let Some((functions, true)) = scan_functions(source) else {
        return Err(ResourceError(format!(
            "Fix the syntax errors in {module}.rs, then choose the action"
        )));
    };
    let body = action
        .body(module)
        .ok_or_else(|| ResourceError(format!("{} has a name Rust cannot use", action.spec())))?;

    if let Some(function) = functions.into_iter().find(|f| f.name == handler) {
        let Some(range) = function.body else {
            return Err(ResourceError(format!("{handler} has no body")));
        };
        let inside = &source[range.start + 1..range.end - 1];

        if !classify(inside, module).replaceable() {
            return Err(ResourceError(format!(
                "{handler} was changed in code: change it there"
            )));
        }

        let mut text = source.to_string();

        text.replace_range(range, &format!("{{\n{body}}}"));
        return Ok(text);
    }

    let (function, needed) = stub(source, handler, params);
    let function = function.replace("{\n    \n}", &format!("{{\n{body}}}"));
    let mut text = source.to_string();

    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }

    text.push('\n');
    text.push_str(&function);
    text.push('\n');

    if let Some((at, lines)) = imports::insertion(&text, &needed) {
        text.insert_str(at, &lines);
    }

    Ok(text)
}

/// Rewrites the body of every handler Chassis wrote whose action the function `change` changes.
/// Edited handlers and code are left as they are.
///
/// # Arguments
///
/// * `source` - The form's code.
/// * `module` - The form's module, as the bodies were written.
/// * `new_module` - The form's module the new bodies are written for.
/// * `change` - Returns the action as it becomes, or `None` to leave it.
///
/// # Returns
///
/// The new code.
fn rewrite(
    source: &str,
    module: &str,
    new_module: &str,
    change: impl Fn(&CommonAction) -> Option<CommonAction>,
) -> String {
    let Some((functions, _)) = scan_functions(source) else {
        return source.to_string();
    };
    let mut text = source.to_string();

    for range in functions.into_iter().rev().filter_map(|f| f.body) {
        let inside = &source[range.start + 1..range.end - 1];
        let HandlerCode::Written(action) = classify(inside, module) else {
            continue;
        };
        let changed = change(&action).unwrap_or(action);

        if let Some(body) = changed.body(new_module) {
            let body = format!("{{\n{body}}}");

            if source[range.clone()] != body {
                text.replace_range(range, &body);
            }
        }
    }

    text
}

/// Renames a widget in the actions Chassis wrote: every one that names it names its new name.
/// An edited handler is left as it is, so the build stops on the old constant.
///
/// # Arguments
///
/// * `source` - The form's code.
/// * `module` - The form's module.
/// * `old` - The widget's old name, such as `OkButton`.
/// * `new` - Its new name.
///
/// # Returns
///
/// The new code.
pub fn rename_widget(source: &str, module: &str, old: &str, new: &str) -> String {
    let swap = |name: &mut String| {
        let hit = name == old;

        if hit {
            *name = new.to_string();
        }

        hit
    };

    rewrite(source, module, module, |action| {
        let CommonAction::SetProperty {
            widget,
            property,
            value,
        } = action
        else {
            return None;
        };
        let (mut widget, mut value) = (widget.clone(), value.clone());
        let mut hit = swap(&mut widget);

        if let Value::Property { widget: source, .. } = &mut value {
            hit |= swap(source);
        }

        hit.then(|| CommonAction::SetProperty {
            widget,
            property: property.clone(),
            value,
        })
    })
}

/// Points the actions Chassis wrote at a renamed form's ID module: a property they set is
/// `ids::<new>::...`.  Nothing outside those handlers changes.
///
/// # Arguments
///
/// * `source` - The form's code.
/// * `old` - The form's old module, such as `main_window`.
/// * `new` - Its new module.
///
/// # Returns
///
/// The new code.
pub fn rename_module(source: &str, old: &str, new: &str) -> String {
    rewrite(source, old, new, |_| None)
}

/// Says whether any form's code calls the generated `common_actions` module, which is then
/// written.
///
/// # Arguments
///
/// * `project` - The project; its handler files are read.
///
/// # Returns
///
/// `true` when a handler file names `common_actions::`.
pub fn uses_common_actions(project: &Project) -> bool {
    project.forms().iter().any(|form| {
        project
            .storage()
            .read_to_string(&form.handler_file)
            .is_ok_and(|text| text.contains("common_actions::"))
    })
}

/// Lists the names of the actions in the action list: those menu items trigger, those widgets
/// are bound to, and those the symbol table names.
///
/// # Arguments
///
/// * `file` - The resource file.
///
/// # Returns
///
/// The names, sorted, each once.
pub fn action_names(file: &FormFile) -> Vec<String> {
    /// Adds the actions of menu items and their submenus.
    fn menu(items: &[MenuItem], out: &mut Vec<String>) {
        for item in items {
            match item {
                MenuItem::Command { action, .. } => out.push(action.clone()),
                MenuItem::Submenu { items, .. } => menu(items, out),
                _ => {}
            }
        }
    }

    let mut out: Vec<String> = file
        .symbols
        .iter()
        .filter(|s| s.kind == SymbolKind::Action)
        .map(|s| s.name.clone())
        .collect();

    for entry in file.resources.menus.iter() {
        menu(&entry.value.items, &mut out);
    }

    for object in &file.objects {
        for property in &object.properties {
            if let Property::Named {
                name,
                value: FormValue::Text(text),
            } = property
                && name == "action"
            {
                out.push(text.clone());
            }
        }
    }

    out.retain(|name| !name.trim().is_empty());
    out.sort();
    out.dedup();
    out
}

/// Returns the path of the generated module.
///
/// # Returns
///
/// [`MODULE_FILE`], as a path.
pub fn module_path() -> PathBuf {
    PathBuf::from(MODULE_FILE)
}

/// Returns the generated `common_actions` module, before formatting.
///
/// # Arguments
///
/// * `file` - The resource file: every form can be shown.
/// * `include` - The resource file's path from `src/generated`, such as `../../demo.prsc`.
///
/// # Returns
///
/// The source of [`MODULE_FILE`]; `None` when a form's name is not a usable Rust identifier.
pub fn common_actions_source(file: &FormFile, include: &str) -> Option<String> {
    let mut arms = String::new();
    let mut names = String::new();

    for form in &file.forms {
        let constant = constant_name(&form.name).ok()?;
        let module = form_module(&form.name);
        let (width, height) = file.objects.get(form.root as usize).map_or(
            (
                crate::project::io::FORM_WIDTH,
                crate::project::io::FORM_HEIGHT,
            ),
            |root| (root.width, root.height),
        );

        arms.push_str(&format!(
            "        ids::forms::{constant} => Some(({:?}, {width}, {height}, super::{module}_wiring::wire as Wire)),\n",
            form.name
        ));
        names.push_str(&format!(
            "        {:?} => Some(ids::forms::{constant}),\n",
            form.name
        ));
    }

    let background = crate::designer::surface::FORM_BACKGROUND;
    let (red, green, blue) = (background.r, background.g, background.b);
    let loader = crate::project::devtools::loader_source(include.trim_start_matches("../../"));

    Some(format!(
        r#"// Generated by Chassis.  Do not edit: this file is rewritten in full.

//! What the handlers Chassis writes from the Events tab call: show a form, close one, and find
//! a widget of the form a handler belongs to.  Every form can be shown, each in a window of its
//! own with its handlers wired.

#![allow(dead_code)]

use std::cell::RefCell;

use super::ids;
use crate::AppState;
use pushrod::color::Color;
use pushrod::engine::{{Engine, Ui}};
use pushrod::error::Error;
use pushrod::form::{{FormFile, FormHandle, FormIndex}};
use pushrod::geometry::size;
use pushrod::registry::PropertyValue;
use pushrod::resource::FormId;
use pushrod::widget::WidgetId;
use pushrod::window::{{WindowId, WindowOptions}};

/// The resource file, built into the program.
const RESOURCES: &[u8] = include_bytes!("{include}");

{loader}
/// A form's wiring function.
type Wire = fn(&mut Engine<AppState>, &FormHandle);

/// How a form was closed: what `close_form` reports, for the program to decide what it means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {{
    /// The form's work was accepted, as an OK button does.
    Accepted,
    /// The form's work was canceled, as a Cancel button does.
    Canceled,
}}

thread_local! {{
    /// The forms each window shows, as the wiring reports them.
    static SHOWN: RefCell<Vec<(WindowId, FormId, FormHandle)>> = const {{ RefCell::new(Vec::new()) }};
    /// How each form was last closed.
    static OUTCOMES: RefCell<Vec<(FormId, Outcome)>> = const {{ RefCell::new(Vec::new()) }};
}}

/// Returns what a form is: its name, its size, and its wiring.
///
/// # Arguments
///
/// * `form` - The form's ID.
///
/// # Returns
///
/// The form; `None` for an ID no form has.
fn form_info(form: FormId) -> Option<(&'static str, u32, u32, Wire)> {{
    match form {{
{arms}        _ => None,
    }}
}}

/// Finds a form's ID by its name.
///
/// # Arguments
///
/// * `name` - The form's name.
///
/// # Returns
///
/// The ID; `None` for a name no form has.
fn form_id(name: &str) -> Option<FormId> {{
    match name {{
{names}        _ => None,
    }}
}}

/// Remembers which form a window shows, so the form's handlers can find its widgets.  The
/// generated wiring calls it.
///
/// # Arguments
///
/// * `engine` - The window's engine.
/// * `form` - The form loaded into it.
pub fn remember(engine: &Engine<AppState>, form: &FormHandle) {{
    let (window, Some(id)) = (engine.window_id(), form_id(form.name())) else {{
        return;
    }};

    SHOWN.with_borrow_mut(|shown| {{
        shown.retain(|(w, f, _)| !(*w == window && *f == id));
        shown.push((window, id, form.clone()));
    }});
}}

/// Builds the engine of a window that shows a form: the form loaded, with its handlers wired.
///
/// # Arguments
///
/// * `form` - The form's ID.
///
/// # Returns
///
/// The engine, and the options to open its window with.
///
/// # Errors
///
/// [`Error::FormFile`] if no form has the ID or the resource file cannot be read, and the errors
/// of [`Engine::load_form`].
pub fn window(form: FormId) -> Result<(Engine<AppState>, WindowOptions), Error> {{
    let fail = |message: String| Error::FormFile {{
        path: "{include}".to_string(),
        message,
    }};
    let (name, width, height, wire) =
        form_info(form).ok_or_else(|| fail(format!("no form has the ID {{}}", form.0)))?;
    let file = resource_file().map_err(|error| fail(error.to_string()))?;
    let mut engine: Engine<AppState> = Engine::new(size(width, height), 30);

    pushrod_widgets::register(engine.widget_registry());

    let handle = engine.load_form(&file, name)?;

    // A form with no color of its own gets the light gray it is designed on in Chassis.
    if let Some(root) = engine.widgets().get_mut(handle.root())
        && root.get_color().a == 0
    {{
        root.set_color(Color::RGB({red}, {green}, {blue}));
    }}

    wire(&mut engine, &handle);

    Ok((engine, WindowOptions::new(name, size(width, height))))
}}

/// Shows a form in a window of its own, after the handler returns.
///
/// # Arguments
///
/// * `ui` - The handler's `Ui` handle.
/// * `form` - The form's ID, such as `ids::forms::SETTINGS`.
/// * `modal` - `true` makes the new window a dialog of this one: this one takes no input until
///   it closes.
///
/// # Returns
///
/// The new window's ID; `None`, after printing why, when the form cannot be loaded.
pub fn show_form(ui: &mut Ui<'_, AppState>, form: FormId, modal: bool) -> Option<WindowId> {{
    let (engine, options) = match window(form) {{
        Ok(built) => built,
        Err(error) => {{
            eprintln!("the form did not open: {{error}}");
            return None;
        }}
    }};
    let options = if modal {{
        options.with_parent(ui.window())
    }} else {{
        options
    }};

    Some(ui.app().open_window(engine, options))
}}

/// Closes the window of the handler's form, and reports how it was closed.  Closing the last
/// window ends the program.
///
/// # Arguments
///
/// * `ui` - The handler's `Ui` handle.
/// * `outcome` - Whether the form's work was accepted or canceled; read it with [`outcome`].
pub fn close_form(ui: &mut Ui<'_, AppState>, outcome: Outcome) {{
    let window = ui.window();

    SHOWN.with_borrow_mut(|shown| {{
        OUTCOMES.with_borrow_mut(|outcomes| {{
            for (_, form, _) in shown.iter().filter(|(w, _, _)| *w == window) {{
                outcomes.retain(|(f, _)| f != form);
                outcomes.push((*form, outcome));
            }}
        }});
        shown.retain(|(w, _, _)| *w != window);
    }});

    ui.shutdown();
}}

/// Returns how a form was last closed by `close_form`.
///
/// # Arguments
///
/// * `form` - The form's ID, such as `ids::forms::SETTINGS`.
///
/// # Returns
///
/// The outcome; `None` when the form was not closed that way yet.
pub fn outcome(form: FormId) -> Option<Outcome> {{
    OUTCOMES.with_borrow(|outcomes| {{
        outcomes
            .iter()
            .rfind(|(f, _)| *f == form)
            .map(|(_, outcome)| *outcome)
    }})
}}

/// Finds a widget of a form the handler's window shows.
///
/// # Arguments
///
/// * `ui` - The handler's `Ui` handle.
/// * `index` - The widget's constant, such as `ids::main_window::NAME_LABEL`.
///
/// # Returns
///
/// The widget's ID; `None` when the window shows no form with it.
pub fn widget(ui: &Ui<'_, AppState>, index: FormIndex) -> Option<WidgetId> {{
    let window = ui.window();

    SHOWN.with_borrow(|shown| {{
        shown
            .iter()
            .filter(|(w, _, _)| *w == window)
            .find_map(|(_, _, form)| form.widget(index))
    }})
}}

/// Returns the value of a property of a widget of the handler's form.
///
/// # Arguments
///
/// * `ui` - The handler's `Ui` handle.
/// * `index` - The widget's constant.
/// * `name` - The property, such as `value`.
///
/// # Returns
///
/// The value; `None` when there is no such widget or property.
pub fn property(ui: &mut Ui<'_, AppState>, index: FormIndex, name: &str) -> Option<PropertyValue> {{
    let id = widget(ui, index)?;

    ui.widgets()
        .get(id)?
        .properties()
        .into_iter()
        .find(|property| property.name == name)
        .map(|property| property.value)
}}

/// Sets a property of a widget of the handler's form.  A widget or property that is not there,
/// or a value of the wrong kind, is printed and otherwise ignored.
///
/// # Arguments
///
/// * `ui` - The handler's `Ui` handle.
/// * `index` - The widget's constant.
/// * `name` - The property, such as `text`.
/// * `value` - Its new value.
pub fn set_property(ui: &mut Ui<'_, AppState>, index: FormIndex, name: &str, value: &PropertyValue) {{
    let Some(id) = widget(ui, index) else {{
        eprintln!("no widget {{}} on this form", index.0);
        return;
    }};

    if let Err(error) = ui.set_widget_property(id, name, value) {{
        eprintln!("{{name}} was not set: {{error}}");
    }}
}}
"#
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every kind of action once.
    fn all() -> Vec<CommonAction> {
        vec![
            CommonAction::ShowForm {
                form: "Settings".into(),
                modal: true,
            },
            CommonAction::ShowForm {
                form: "Settings".into(),
                modal: false,
            },
            CommonAction::CloseForm {
                outcome: Outcome::Accepted,
            },
            CommonAction::CloseForm {
                outcome: Outcome::Canceled,
            },
            CommonAction::ShowMessage {
                text: "Saved \"report.txt\".\nDone\\".into(),
            },
            CommonAction::SetProperty {
                widget: "NameLabel".into(),
                property: "text".into(),
                value: Value::Text("Hello".into()),
            },
            CommonAction::SetProperty {
                widget: "OkButton".into(),
                property: "enabled".into(),
                value: Value::Bool(false),
            },
            CommonAction::SetProperty {
                widget: "Counter".into(),
                property: "value".into(),
                value: Value::Int(-4),
            },
            CommonAction::SetProperty {
                widget: "Volume".into(),
                property: "value".into(),
                value: Value::Float(2.0),
            },
            CommonAction::SetProperty {
                widget: "VolumeLabel".into(),
                property: "text".into(),
                value: Value::Property {
                    widget: "VolumeSlider".into(),
                    property: "value".into(),
                },
            },
            CommonAction::RunAction {
                action: "save".into(),
            },
            CommonAction::OpenUrl {
                url: "https://example.com/help".into(),
            },
        ]
    }

    #[test]
    fn every_action_reads_back_from_its_description() {
        for action in all() {
            assert_eq!(
                CommonAction::from_spec(&action.spec()),
                Some(action.clone()),
                "{}",
                action.spec()
            );
        }
    }

    #[test]
    fn every_body_reads_back_as_written_and_parses() {
        for action in all() {
            let code = set("", "main_window", "on_ok_button_clicked", &[], &action).unwrap();

            assert!(scan_functions(&code).unwrap().1, "{code}");
            assert_eq!(
                read(&code, "main_window", "on_ok_button_clicked"),
                Some(HandlerCode::Written(action))
            );
        }
    }

    #[test]
    fn a_reformatted_body_is_still_chassis_s() {
        let action = CommonAction::SetProperty {
            widget: "VolumeLabel".into(),
            property: "text".into(),
            value: Value::Property {
                widget: "VolumeSlider".into(),
                property: "value".into(),
            },
        };
        let code = set("", "volume", "on_ok_button_clicked", &[], &action).unwrap();
        let spread = code
            .replace("(ui, ", "(\n        ui,\n        ")
            .replace("\"value\")", "\"value\",\n    )");

        assert_eq!(
            read(&spread, "volume", "on_ok_button_clicked"),
            Some(HandlerCode::Written(action))
        );
    }

    #[test]
    fn a_changed_body_is_edited_and_never_overwritten() {
        let show = all().remove(0);
        let code = set("", "main_window", "on_ok_button_clicked", &[], &show).unwrap();
        let changed = code.replace("SETTINGS, true", "SETTINGS, false");

        assert_eq!(
            read(&changed, "main_window", "on_ok_button_clicked"),
            Some(HandlerCode::Edited(Some(show)))
        );

        let close = CommonAction::CloseForm {
            outcome: Outcome::Accepted,
        };

        assert!(set(&changed, "main_window", "on_ok_button_clicked", &[], &close).is_err());
    }

    #[test]
    fn choosing_another_action_replaces_the_body() {
        let code = set("", "main_window", "on_ok_button_clicked", &[], &all()[0]).unwrap();
        let close = all().remove(2);
        let replaced = set(&code, "main_window", "on_ok_button_clicked", &[], &close).unwrap();

        assert_eq!(
            read(&replaced, "main_window", "on_ok_button_clicked"),
            Some(HandlerCode::Written(close))
        );
        assert_eq!(replaced.matches("pub fn ").count(), 1);
    }

    #[test]
    fn an_empty_handler_takes_an_action_but_one_with_code_does_not() {
        let empty = "use crate::AppState;\nuse pushrod::engine::Ui;\n\npub fn on_ok_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {\n    \n}\n";
        let action = all().remove(2);

        assert_eq!(
            read(empty, "main_window", "on_ok_button_clicked"),
            Some(HandlerCode::Empty)
        );

        let written = set(empty, "main_window", "on_ok_button_clicked", &[], &action).unwrap();

        assert!(written.starts_with("use crate::AppState;\nuse pushrod::engine::Ui;\n"));
        assert_eq!(written.matches("use crate::AppState;").count(), 1);

        let code = empty.replace("{\n    \n}", "{\n    println!(\"hi\");\n}");

        assert_eq!(
            read(&code, "main_window", "on_ok_button_clicked"),
            Some(HandlerCode::Code)
        );
        assert!(set(&code, "main_window", "on_ok_button_clicked", &[], &action).is_err());
    }

    #[test]
    fn a_new_handler_imports_what_its_signature_names() {
        let code = set(
            "//! Handlers.\n",
            "main_window",
            "on_ok_button_clicked",
            &[],
            &all()[2],
        )
        .unwrap();

        assert!(code.contains("use crate::AppState;"));
        assert!(code.contains("use pushrod::engine::Ui;"));
        assert!(code.starts_with("//! Handlers.\n"));
    }

    #[test]
    fn code_with_syntax_errors_is_refused() {
        assert!(set("pub fn broken( {", "main_window", "on_x", &[], &all()[2]).is_err());
    }

    #[test]
    fn values_are_read_for_their_kind() {
        assert_eq!(
            Value::parse(PropertyKind::Bool, " true"),
            Some(Value::Bool(true))
        );
        assert_eq!(Value::parse(PropertyKind::Bool, "yes"), None);
        assert_eq!(Value::parse(PropertyKind::Int, "42"), Some(Value::Int(42)));
        assert_eq!(Value::parse(PropertyKind::Int, "4.2"), None);
        assert_eq!(
            Value::parse(PropertyKind::Float, "3"),
            Some(Value::Float(3.0))
        );
        assert_eq!(Value::parse(PropertyKind::Float, "inf"), None);
        assert_eq!(
            Value::parse(PropertyKind::Text, " hi "),
            Some(Value::Text(" hi ".into()))
        );
        assert_eq!(Value::parse(PropertyKind::Color, "red"), None);
    }

    #[test]
    fn quoting_reads_back() {
        for text in ["", "plain", "a \"b\" \\ c", "tab\tline\nend", "bell\u{7}"] {
            assert_eq!(unquote(&quote(text)), Some((text.to_string(), "")));
        }
    }

    #[test]
    fn handlers_without_the_marker_are_code() {
        assert_eq!(
            classify("\n    // Chassis action\n    x();\n", "m"),
            HandlerCode::Code
        );
        assert_eq!(
            classify("\n    // Chassis action: fly away\n", "m"),
            HandlerCode::Edited(None)
        );
    }

    #[test]
    fn renaming_a_widget_renames_the_actions_chassis_wrote_but_not_edited_ones() {
        let copy = all().remove(9);
        let code = set("", "volume", "on_ok_button_clicked", &[], &copy).unwrap();
        let renamed = rename_widget(&code, "volume", "VolumeSlider", "LevelSlider");

        assert!(renamed.contains("LEVEL_SLIDER"));
        assert!(!renamed.contains("VOLUME_SLIDER"));
        assert!(matches!(
            read(&renamed, "volume", "on_ok_button_clicked"),
            Some(HandlerCode::Written(_))
        ));

        let edited = code.replace("&value);", "&value);\n    println!(\"copied\");");

        assert_eq!(
            rename_widget(&edited, "volume", "VolumeSlider", "LevelSlider"),
            edited
        );
    }

    #[test]
    fn a_renamed_form_s_actions_name_its_new_ids() {
        let code = set("", "volume", "on_ok_button_clicked", &[], &all()[5]).unwrap();
        let renamed = rename_module(&code, "volume", "level");

        assert!(renamed.contains("ids::level::NAME_LABEL"));
        assert!(matches!(
            read(&renamed, "level", "on_ok_button_clicked"),
            Some(HandlerCode::Written(_))
        ));
    }

    #[test]
    fn the_action_list_has_menus_widgets_and_symbols() {
        let mut file = FormFile::new();
        let mut button = pushrod::form::ObjectRecord::new("pushrod.button");

        button.properties.push(Property::Named {
            name: "action".into(),
            value: FormValue::Text("save".into()),
        });
        file.add_object(None, button);
        file.add_symbol(SymbolKind::Action, 1, "quit");

        assert_eq!(action_names(&file), ["quit", "save"]);
    }
}
