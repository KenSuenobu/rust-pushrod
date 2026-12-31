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

//! # Command catalog
//!
//! Every designer command by name, with typed arguments, so something other than the menus, the
//! keys, and the mouse can drive Chassis: an AI assistant, a script, a test.  Each entry has a
//! name, a one-line description, and a JSON schema of its arguments, derived from the
//! argument struct.  [`Catalog::run`] takes a name and JSON arguments, checks them, runs the
//! command through the same undo stack as the menus, and reports what changed.
//!
//! | Name | Arguments | What it does |
//! |---|---|---|
//! | `form.create` | [`CreateFormArgs`] | Adds an empty form to the project |
//! | `form.open` | [`OpenFormArgs`] | Opens a form in the Designer |
//! | `form.add_widget` | [`AddWidgetArgs`] | Places a widget on the open form |
//! | `widget.set_property` | [`SetPropertyArgs`] | Sets one property of a widget on the open form |
//! | `widget.move` | [`MoveWidgetArgs`] | Moves, resizes, or reparents a widget on the open form |
//! | `widget.delete` | [`WidgetArgs`] | Deletes a widget, and the widgets inside it; its handlers stay |
//! | `widget.set_layout` | [`SetLayoutArgs`] | Gives a container, or the open form, a layout |
//! | `widget.rename` | [`RenameWidgetArgs`] | Renames a widget, and its handlers with it |
//! | `resource.add` | [`AddResourceArgs`] | Adds an empty menu, string, image, icon, or file |
//! | `resource.set_string` | [`SetStringArgs`] | Sets a string's text, adding the string when missing |
//! | `<menu>.<command>` | [`NoArgs`] | Runs a menu command, such as `edit.undo` or `form.align_left` |
//!
//! Every [`Command`] of the menus is in the catalog, named from its menu and its name in
//! lower case with underscores: `file.save`, `edit.select_all`, `view.toggle_grid`,
//! `form.bring_to_front`, `project.add_form`, `run.backend_sdl3`, `help.about`.  A menu command
//! runs as its menu item does, and only when the menu item is enabled ([`Command::applies`]).
//!
//! * **Arguments are checked first.**  An unknown command, a missing or extra argument, a widget
//!   type that is not registered, a property the widget does not have, or a value of the wrong
//!   kind is refused before anything changes, and the error says what was wrong and, for a near
//!   miss, what was meant: "`Buton` is not a widget type; did you mean `Button`?"
//! * **Edits go through undo.**  Each edit (every command above but `form.open` and the menu
//!   commands) is one undo step, which **Edit ▸ Undo** (or `edit.undo`) takes back.  An edit
//!   that would change nothing, such as a layout the container already has, records none.
//! * **A group is one step.**  [`Catalog::run_group`] runs several commands in order and records
//!   them as one undo step; if one fails, the ones before it are taken back and nothing is
//!   recorded.  A group holds edits and `form.open`; menu commands are run on their own.
//! * **What changed comes back.**  Each run returns an [`Outcome`]: the new widget's name and
//!   object number, a property's old and new values, where a widget moved, what was deleted, a
//!   layout's or a string's old and new values, the form or resource added, or the undo step a
//!   menu command made.
//!
//! ```mermaid
//! flowchart LR
//!     caller[Assistant, script, or test] -->|name and JSON| run[Catalog::run]
//!     run --> check[Check the arguments against the registry and the form]
//!     check -->|refused| error[CommandError with a suggestion]
//!     check --> edit[Undoable edit]
//!     check --> menu[Menu command]
//!     edit --> undo[Undo stack]
//!     menu --> undo
//!     undo --> outcome[Outcome: what changed]
//! ```

mod edits;

use std::fmt;

use pushrod::color::Color;
use pushrod::engine::Ui;
use pushrod::form::{FormFile, FormValue, Property, SymbolKind};
use pushrod::geometry::{Rect, size};
use pushrod::properties::PropertyKind;
use pushrod::registry::{Properties, PropertyValue};
use pushrod::undo::Command as UndoCommand;
use pushrod::widget::WidgetId;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::app::{self, ChassisState};
use crate::assistant::settings::Validation;
use crate::assistant::tools_write::undo_name;
use crate::assistant::{activity, policy, review};
use crate::commands::{Command, MENUS};
use crate::designer::layouts::{self, LayoutKind};
use crate::designer::palette::{self, PaletteEntry};
use crate::designer::placement::{self, PlaceWidget};
use crate::designer::structure;
use crate::inspector::editors;
use crate::inspector::grid::{EditedObject, InspectorEdit, edit_record};
use crate::inspector::names;
use crate::project::resources::{self, ResourceKind};
use crate::resource_commands::{self, ResourceEdit};

/// The name of the command that adds an empty form.
pub const CREATE_FORM: &str = "form.create";

/// The name of the command that opens a form in the Designer.
pub const OPEN_FORM: &str = "form.open";

/// The name of the command that places a widget on the open form.
pub const ADD_WIDGET: &str = "form.add_widget";

/// The name of the command that sets a property of a widget on the open form.
pub const SET_PROPERTY: &str = "widget.set_property";

/// The name of the command that moves, resizes, or reparents a widget on the open form.
pub const MOVE_WIDGET: &str = "widget.move";

/// The name of the command that deletes a widget, and the widgets inside it, from the open form.
pub const DELETE_WIDGET: &str = "widget.delete";

/// The name of the command that gives a container, or the open form, a layout.
pub const SET_LAYOUT: &str = "widget.set_layout";

/// The name of the command that renames a widget on the open form, with its handlers.
pub const RENAME_WIDGET: &str = "widget.rename";

/// The name of the command that adds an empty menu, string, image, icon, or file.
pub const ADD_RESOURCE: &str = "resource.add";

/// The name of the command that sets a string's text, adding the string when there is none.
pub const SET_STRING: &str = "resource.set_string";

/// Edits already applied, in the order made, not yet recorded in the undo history.
pub(crate) type Applied = Vec<Box<dyn UndoCommand<ChassisState>>>;

/// The arguments of a command that takes none, such as every menu command.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoArgs {}

/// The arguments of `form.create`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateFormArgs {
    /// The new form's name, such as `ContactDialog`.
    pub name: String,
}

/// The arguments of `form.open`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenFormArgs {
    /// The form's name, such as `ContactDialog`.
    pub name: String,
}

/// The arguments of `form.add_widget`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddWidgetArgs {
    /// The widget type: its palette name, such as `Button` or `Text Field`, or its registered
    /// name, such as `pushrod.button`.
    #[serde(rename = "type")]
    pub type_name: String,
    /// The left edge, in pixels from the container's left edge.
    pub x: i32,
    /// The top edge, in pixels from the container's top edge.
    pub y: i32,
    /// The width in pixels; the type's own width when left out.
    #[serde(default)]
    pub width: Option<u32>,
    /// The height in pixels; the type's own height when left out.
    #[serde(default)]
    pub height: Option<u32>,
    /// The widget's name, such as `OkButton`; numbered from the type's name, such as `Button1`,
    /// when left out.
    #[serde(default)]
    pub name: Option<String>,
    /// The name of the container to place it in, such as `DetailsBox`; the form itself when
    /// left out.
    #[serde(default)]
    pub container: Option<String>,
}

/// The arguments of `widget.set_property`.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPropertyArgs {
    /// The widget's name, such as `OkButton`, or the open form's name for the form itself.
    pub widget: String,
    /// The property's name, such as `text` or `enabled`.
    pub property: String,
    /// The new value: `true` or `false`, a number, text, a color as `#rrggbb` or `#rrggbbaa`,
    /// or a resource reference such as `@strings.OK_TEXT`.
    pub value: Value,
}

/// The arguments of `widget.move`.  Only what is given changes; at least one of the fields
/// after `widget` must be.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveWidgetArgs {
    /// The widget's name, such as `OkButton`.
    pub widget: String,
    /// The new left edge, in pixels from the container's left edge.
    #[serde(default)]
    pub x: Option<i32>,
    /// The new top edge, in pixels from the container's top edge.
    #[serde(default)]
    pub y: Option<i32>,
    /// The new width in pixels.
    #[serde(default)]
    pub width: Option<u32>,
    /// The new height in pixels.
    #[serde(default)]
    pub height: Option<u32>,
    /// The name of the container to move it into, such as `DetailsBox`, or the open form's
    /// name for the form itself.  It stays in its container when left out.
    #[serde(default)]
    pub container: Option<String>,
    /// Its place among the container's widgets, from 0: the order a layout arranges them in,
    /// and the Tab order.  Last when left out and the container changes; unchanged otherwise.
    #[serde(default)]
    pub index: Option<usize>,
}

/// The arguments of a command on one widget, such as `widget.delete`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WidgetArgs {
    /// The widget's name, such as `OkButton`.
    pub widget: String,
}

/// A layout a container can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum LayoutName {
    /// No layout: the widgets keep the positions they are given.
    None,
    /// The widgets top to bottom.
    Column,
    /// The widgets left to right.
    Row,
    /// Aligned "Label: field" rows.
    Form,
}

impl LayoutName {
    /// Returns the designer's layout of this name.
    ///
    /// # Returns
    ///
    /// The layout kind.
    pub fn kind(self) -> LayoutKind {
        match self {
            LayoutName::None => LayoutKind::None,
            LayoutName::Column => LayoutKind::Column,
            LayoutName::Row => LayoutKind::Row,
            LayoutName::Form => LayoutKind::Form,
        }
    }

    /// Returns the name of a designer's layout.
    ///
    /// # Arguments
    ///
    /// * `kind` - The layout kind.
    ///
    /// # Returns
    ///
    /// The layout's name.
    pub fn of(kind: LayoutKind) -> Self {
        match kind {
            LayoutKind::None => LayoutName::None,
            LayoutKind::Column => LayoutName::Column,
            LayoutKind::Row => LayoutName::Row,
            LayoutKind::Form => LayoutName::Form,
        }
    }
}

/// The arguments of `widget.set_layout`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetLayoutArgs {
    /// The container's name, such as `DetailsBox`; the open form itself when left out.
    #[serde(default)]
    pub widget: Option<String>,
    /// The layout: `none`, `column`, `row`, or `form`.
    pub layout: LayoutName,
}

/// The arguments of `widget.rename`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenameWidgetArgs {
    /// The widget's name now, such as `Button1`.
    pub widget: String,
    /// Its new name, in UpperCamelCase, such as `CancelButton`.
    pub name: String,
}

/// A kind of resource `resource.add` adds.  Forms are added with `form.create`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ResourceType {
    /// A menu bar or pop-up menu, with no items.
    Menus,
    /// A string of the string table, with no text.
    Strings,
    /// An image, with no picture.
    Images,
    /// An icon, showing the project's first image.
    Icons,
    /// A file, with no bytes.
    Files,
}

impl ResourceType {
    /// Returns the project's kind of resource.
    ///
    /// # Returns
    ///
    /// The kind.
    pub fn kind(self) -> ResourceKind {
        match self {
            ResourceType::Menus => ResourceKind::Menus,
            ResourceType::Strings => ResourceKind::Strings,
            ResourceType::Images => ResourceKind::Images,
            ResourceType::Icons => ResourceKind::Icons,
            ResourceType::Files => ResourceKind::Files,
        }
    }
}

/// The arguments of `resource.add`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddResourceArgs {
    /// The kind: `menus`, `strings`, `images`, `icons`, or `files`.
    pub kind: ResourceType,
    /// The new resource's name, in capitals, such as `SAVE_FAILED`.
    pub name: String,
}

/// The arguments of `resource.set_string`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetStringArgs {
    /// The string's name, such as `SAVE_FAILED`; added when the project has none of the name.
    pub name: String,
    /// Its text, in the project's own language.
    pub text: String,
}

/// One command of a group, for [`Catalog::run_group`].
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// The command's name, such as `form.add_widget`.
    pub command: String,
    /// Its arguments; none when left out.
    #[serde(default)]
    pub arguments: Value,
}

/// Returns whether a flag is off, so it can be left out of the JSON.
///
/// # Arguments
///
/// * `flag` - The flag.
///
/// # Returns
///
/// `true` when it is `false`.
fn is_false(flag: &bool) -> bool {
    !flag
}

/// One thing a command changed.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Change {
    /// A form was added to the project.
    FormCreated {
        /// The form's name.
        name: String,
    },
    /// A form was opened in the Designer.
    FormOpened {
        /// The form's name.
        name: String,
    },
    /// A widget was placed on a form.
    WidgetAdded {
        /// The form it was placed on.
        form: String,
        /// Its name, such as `Button1`.
        name: String,
        /// Its registered type, such as `pushrod.button`.
        #[serde(rename = "type")]
        type_name: String,
        /// Its object number in the resource file.
        object: u32,
        /// The widget registry has no such type; written only when it is so.
        #[serde(skip_serializing_if = "is_false")]
        unknown: bool,
    },
    /// A property of a widget was set.
    PropertyChanged {
        /// The widget's name.
        widget: String,
        /// The property's name.
        property: String,
        /// The value before, as JSON.
        old: Value,
        /// The value after, as JSON.
        new: Value,
        /// The widget has no such property; written only when it is so.
        #[serde(skip_serializing_if = "is_false")]
        unknown: bool,
    },
    /// A widget was moved, resized, or put in another container or place.
    WidgetMoved {
        /// The widget's name.
        widget: String,
        /// The container it is in now: a container's name, or the form's.
        container: String,
        /// Its place among the container's widgets, from 0.
        index: usize,
        /// Its left edge, in pixels from the container's.
        x: i32,
        /// Its top edge, in pixels from the container's.
        y: i32,
        /// Its width in pixels.
        width: u32,
        /// Its height in pixels.
        height: u32,
    },
    /// A widget, and the widgets inside it, were deleted from a form.
    WidgetDeleted {
        /// The form it was on.
        form: String,
        /// Its name.
        widget: String,
        /// The names of every widget deleted with it, itself first.
        deleted: Vec<String>,
    },
    /// A container, or a form, was given a layout.
    LayoutSet {
        /// The container's name, or the form's.
        widget: String,
        /// The layout before.
        old: LayoutName,
        /// The layout after.
        new: LayoutName,
    },
    /// A widget was renamed, with its handlers.
    WidgetRenamed {
        /// Its name before.
        old: String,
        /// Its name now.
        new: String,
    },
    /// A resource was added to the project.
    ResourceAdded {
        /// Its kind, such as `strings`.
        #[serde(rename = "resource")]
        kind: ResourceType,
        /// Its name.
        name: String,
        /// Its ID.
        id: u32,
    },
    /// A form or another resource was deleted from the project.
    ResourceDeleted {
        /// What it was, such as `form` or `string`.
        #[serde(rename = "resource")]
        kind: String,
        /// Its name.
        name: String,
    },
    /// A string's text was set.
    StringSet {
        /// The string's name.
        name: String,
        /// The text before; `None` when the string was added.
        old: Option<String>,
        /// The text after.
        new: String,
    },
    /// A menu command ran.
    Ran {
        /// The undo step it made, such as `Delete Button1`; `None` when it made none.
        undo_step: Option<String>,
    },
}

/// What one command changed, as [`Catalog::run`] reports it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Outcome {
    /// The command's name.
    pub command: String,
    /// What it changed.
    pub changes: Vec<Change>,
}

/// Why the catalog refused or could not finish a command.  Its message, from
/// [`Display`](fmt::Display), says what was wrong, and for a near miss what was meant.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CommandError {
    /// No command has this name.
    UnknownCommand {
        /// The name given.
        name: String,
        /// The closest command's name, for a near miss.
        suggestion: Option<String>,
    },
    /// The arguments do not match the command's schema.
    BadArguments {
        /// The command.
        command: String,
        /// What was wrong, as the JSON reader says it.
        message: String,
    },
    /// The command does not apply now, as its menu item would be disabled.
    NotAvailable {
        /// The command.
        command: String,
        /// Why not, such as `no form is open`.
        reason: String,
    },
    /// No widget type has this name.
    UnknownWidgetType {
        /// The name given.
        name: String,
        /// The closest type's palette name, for a near miss.
        suggestion: Option<String>,
    },
    /// The open form has no widget of this name.
    UnknownWidget {
        /// The name given.
        name: String,
        /// The closest widget's name, for a near miss.
        suggestion: Option<String>,
    },
    /// The project has no form of this name.
    UnknownForm {
        /// The name given.
        name: String,
        /// The closest form's name, for a near miss.
        suggestion: Option<String>,
    },
    /// The widget has no property of this name.
    UnknownProperty {
        /// The widget's name.
        widget: String,
        /// The property's name given.
        property: String,
        /// The closest property's name, for a near miss.
        suggestion: Option<String>,
    },
    /// The command was understood but refused: a name already taken, a value of the wrong
    /// kind, a container that holds no widgets.
    Refused {
        /// The command.
        command: String,
        /// Why.
        message: String,
    },
    /// A menu command was put in a group; only edits and `form.open` can be grouped.
    NotGroupable {
        /// The command.
        command: String,
    },
    /// A command of a group failed; the steps before it were taken back.
    InStep {
        /// The step's place in the group, from 1.
        step: usize,
        /// Why it failed.
        error: Box<CommandError>,
    },
}

impl fmt::Display for CommandError {
    /// Writes the error's message.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        /// Writes "; did you mean `x`?" for a suggestion.
        fn hint(suggestion: &Option<String>) -> String {
            suggestion
                .as_ref()
                .map(|s| format!("; did you mean `{s}`?"))
                .unwrap_or_default()
        }

        match self {
            CommandError::UnknownCommand { name, suggestion } => {
                write!(f, "`{name}` is not a command{}", hint(suggestion))
            }
            CommandError::BadArguments { command, message } => {
                write!(f, "`{command}`: {message}")
            }
            CommandError::NotAvailable { command, reason } => {
                write!(f, "`{command}` cannot run now: {reason}")
            }
            CommandError::UnknownWidgetType { name, suggestion } => {
                write!(f, "`{name}` is not a widget type{}", hint(suggestion))
            }
            CommandError::UnknownWidget { name, suggestion } => {
                write!(
                    f,
                    "`{name}` is not a widget on the open form{}",
                    hint(suggestion)
                )
            }
            CommandError::UnknownForm { name, suggestion } => {
                write!(f, "`{name}` is not a form{}", hint(suggestion))
            }
            CommandError::UnknownProperty {
                widget,
                property,
                suggestion,
            } => write!(
                f,
                "`{property}` is not a property of `{widget}`{}",
                hint(suggestion)
            ),
            CommandError::Refused { command, message } => write!(f, "`{command}`: {message}"),
            CommandError::NotGroupable { command } => write!(
                f,
                "`{command}` cannot be part of a group: only edits and `{OPEN_FORM}` can"
            ),
            CommandError::InStep { step, error } => write!(f, "step {step}: {error}"),
        }
    }
}

impl std::error::Error for CommandError {}

/// What a catalog entry runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// `form.create`.
    CreateForm,
    /// `form.open`.
    OpenForm,
    /// `form.add_widget`.
    AddWidget,
    /// `widget.set_property`.
    SetProperty,
    /// `widget.move`.
    MoveWidget,
    /// `widget.delete`.
    DeleteWidget,
    /// `widget.set_layout`.
    SetLayout,
    /// `widget.rename`.
    RenameWidget,
    /// `resource.add`.
    AddResource,
    /// `resource.set_string`.
    SetString,
    /// A menu command.
    Menu(Command),
}

/// One command in the catalog: its name, what it does, and the JSON schema of its arguments.
#[derive(Debug, Clone, PartialEq)]
pub struct CatalogEntry {
    /// The command's name, such as `form.add_widget` or `edit.undo`.
    pub name: String,
    /// What it does, in one line.
    pub description: String,
    /// The JSON schema of its arguments, derived from the argument struct.
    pub schema: Value,
    /// What it runs.
    kind: Kind,
}

impl CatalogEntry {
    /// Returns the menu command the entry runs.
    ///
    /// # Returns
    ///
    /// The command; `None` for an edit or `form.open`, which no menu item runs.
    pub fn command(&self) -> Option<Command> {
        match self.kind {
            Kind::Menu(command) => Some(command),
            _ => None,
        }
    }

    /// Returns the entry as JSON, as a tool list shows it: `name`, `description`, and
    /// `input_schema`.
    ///
    /// # Returns
    ///
    /// The JSON object.
    pub fn to_json(&self) -> Value {
        json!({
            "name": self.name,
            "description": self.description,
            "input_schema": self.schema,
        })
    }
}

/// Every designer command by name.  See the [module documentation](self).
///
/// Make one with [`Catalog::new`], list it with [`Catalog::entries`], and run a command with
/// [`Catalog::run`] or several as one undo step with [`Catalog::run_group`].
#[derive(Debug, Clone, PartialEq)]
pub struct Catalog {
    /// The entries: the edits, then the menu commands in menu order.
    entries: Vec<CatalogEntry>,
}

impl Default for Catalog {
    /// Builds the catalog, as [`Catalog::new`] does.
    ///
    /// # Returns
    ///
    /// The catalog.
    fn default() -> Self {
        Self::new()
    }
}

impl Catalog {
    /// Builds the catalog: the edits, `form.open`, and every menu command.
    ///
    /// # Returns
    ///
    /// The catalog.
    pub fn new() -> Self {
        let mut entries = vec![
            entry::<CreateFormArgs>(
                CREATE_FORM,
                "Adds an empty form to the project, as Project > Add Form does.",
                Kind::CreateForm,
            ),
            entry::<OpenFormArgs>(
                OPEN_FORM,
                "Opens a form of the project in the Designer.",
                Kind::OpenForm,
            ),
            entry::<AddWidgetArgs>(
                ADD_WIDGET,
                "Places a widget of a palette type on the open form, in the form or a container.",
                Kind::AddWidget,
            ),
            entry::<SetPropertyArgs>(
                SET_PROPERTY,
                "Sets one property of a widget on the open form, as the inspector does.",
                Kind::SetProperty,
            ),
            entry::<MoveWidgetArgs>(
                MOVE_WIDGET,
                "Moves or resizes a widget on the open form, or puts it in another container or place.",
                Kind::MoveWidget,
            ),
            entry::<WidgetArgs>(
                DELETE_WIDGET,
                "Deletes a widget, and the widgets inside it, from the open form; its handlers stay.",
                Kind::DeleteWidget,
            ),
            entry::<SetLayoutArgs>(
                SET_LAYOUT,
                "Gives a container, or the open form, a Column, Row, or Form layout, or none.",
                Kind::SetLayout,
            ),
            entry::<RenameWidgetArgs>(
                RENAME_WIDGET,
                "Renames a widget on the open form, and its handlers with it.",
                Kind::RenameWidget,
            ),
            entry::<AddResourceArgs>(
                ADD_RESOURCE,
                "Adds an empty menu, string, image, icon, or file to the project.",
                Kind::AddResource,
            ),
            entry::<SetStringArgs>(
                SET_STRING,
                "Sets a string's text, adding the string when the project has none of the name.",
                Kind::SetString,
            ),
        ];

        entries.extend(Command::ALL.iter().map(|&command| {
            entry::<NoArgs>(&name_of(command), describe(command), Kind::Menu(command))
        }));
        Self { entries }
    }

    /// Returns every entry: the edits, then the menu commands in menu order.
    ///
    /// # Returns
    ///
    /// The entries.
    pub fn entries(&self) -> &[CatalogEntry] {
        &self.entries
    }

    /// Returns the entry of a name.
    ///
    /// # Arguments
    ///
    /// * `name` - The command's name, such as `form.add_widget`.
    ///
    /// # Returns
    ///
    /// The entry; `None` when no command has the name.
    pub fn entry(&self, name: &str) -> Option<&CatalogEntry> {
        self.entries.iter().find(|entry| entry.name == name)
    }

    /// Returns the catalog as JSON: one object per entry, as [`CatalogEntry::to_json`] writes
    /// it.
    ///
    /// # Returns
    ///
    /// The JSON array.
    pub fn to_json(&self) -> Value {
        Value::Array(self.entries.iter().map(CatalogEntry::to_json).collect())
    }

    /// Runs a command by name: checks its arguments, runs it through the undo stack, and
    /// reports what changed.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    /// * `name` - The command's name, such as `form.add_widget`.
    /// * `arguments` - Its arguments as a JSON object; `null` for none.
    ///
    /// # Returns
    ///
    /// What changed.
    ///
    /// # Errors
    ///
    /// A [`CommandError`] when the name is unknown, the arguments are wrong, or the command
    /// does not apply now; nothing has changed then.
    pub fn run(
        &self,
        state: &mut ChassisState,
        ui: &mut Ui<ChassisState>,
        name: &str,
        arguments: &Value,
    ) -> Result<Outcome, CommandError> {
        let entry = self.find(name)?;

        if let Kind::Menu(command) = entry.kind {
            parse::<NoArgs>(name, arguments)?;
            return run_menu(state, ui, name, command);
        }

        let Staged {
            command: name,
            edit,
            change,
        } = stage(state, ui, entry, arguments)?;

        let Some(mut command) = edit else {
            return Ok(outcome(state, name, change));
        };

        command.apply(state, ui);

        let done = outcome(state, name, change);

        // An assistant's edit waits for review when the person asked to review them, and is
        // otherwise an undo step of its own, listed under its call with an Undo.
        if review::is_holding(state) {
            let tool = done.command.clone();

            review::hold_edits(state, &tool, "", vec![command], std::slice::from_ref(&done));
        } else if let Some(call) = activity::running_call(state) {
            let description = undo_name("", &command.description());

            activity::record(state, ui, description, "", Some(call), vec![command], 1);
        } else {
            ui.record_command(Edits {
                description: command.description(),
                steps: vec![command],
            });
            resource_commands::sync_history(state, ui);
        }

        Ok(done)
    }

    /// Runs several commands in order as one undo step.  When one fails, the ones before it are
    /// taken back, and nothing is recorded.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    /// * `description` - The undo step's name in the Edit menu, such as `Add login fields`.
    /// * `steps` - The commands, each an edit or `form.open`.
    ///
    /// # Returns
    ///
    /// What each command changed, in order.
    ///
    /// # Errors
    ///
    /// [`CommandError::InStep`] with the failing step's error, or [`CommandError::NotGroupable`]
    /// for a menu command.
    pub fn run_group(
        &self,
        state: &mut ChassisState,
        ui: &mut Ui<ChassisState>,
        description: &str,
        steps: &[Step],
    ) -> Result<Vec<Outcome>, CommandError> {
        let (outcomes, applied) = self.apply_steps(state, ui, steps)?;

        if !applied.is_empty() {
            ui.record_command(Edits {
                description: description.to_string(),
                steps: applied,
            });
            resource_commands::sync_history(state, ui);
        }

        Ok(outcomes)
    }

    /// Runs several commands in order, as [`Catalog::run_group`] does, but records nothing: the
    /// caller records the edits it gets back, as one undo step of its own.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    /// * `steps` - The commands, each an edit or `form.open`.
    ///
    /// # Returns
    ///
    /// What each command changed, in order, and the edits made, already applied, in order.
    ///
    /// # Errors
    ///
    /// As [`Catalog::run_group`]; the steps before the failing one are taken back.
    pub(crate) fn apply_steps(
        &self,
        state: &mut ChassisState,
        ui: &mut Ui<ChassisState>,
        steps: &[Step],
    ) -> Result<(Vec<Outcome>, Applied), CommandError> {
        let mut applied: Applied = Vec::new();
        let mut outcomes = Vec::new();

        for (index, step) in steps.iter().enumerate() {
            let staged = self.find(&step.command).and_then(|entry| {
                if entry.command().is_some() {
                    return Err(CommandError::NotGroupable {
                        command: entry.name.clone(),
                    });
                }

                stage(state, ui, entry, &step.arguments)
            });

            match staged {
                Ok(Staged {
                    command: name,
                    edit,
                    change,
                }) => {
                    if let Some(mut command) = edit {
                        command.apply(state, ui);
                        applied.push(command);
                    }

                    outcomes.push(outcome(state, name, change));
                }
                Err(error) => {
                    for mut command in applied.into_iter().rev() {
                        command.revert(state, ui);
                    }

                    resource_commands::sync_history(state, ui);
                    return Err(CommandError::InStep {
                        step: index + 1,
                        error: Box::new(error),
                    });
                }
            }
        }

        Ok((outcomes, applied))
    }

    /// Finds the entry of a name.
    ///
    /// # Arguments
    ///
    /// * `name` - The command's name.
    ///
    /// # Returns
    ///
    /// The entry.
    ///
    /// # Errors
    ///
    /// [`CommandError::UnknownCommand`], with the closest name.
    fn find(&self, name: &str) -> Result<&CatalogEntry, CommandError> {
        self.entry(name)
            .ok_or_else(|| CommandError::UnknownCommand {
                name: name.to_string(),
                suggestion: closest(name, self.entries.iter().map(|e| e.name.as_str())),
            })
    }
}

/// Makes a catalog entry.
///
/// # Arguments
///
/// * `name` - The command's name.
/// * `description` - What it does.
/// * `kind` - What it runs.
///
/// # Returns
///
/// The entry, with the schema of `T`.
fn entry<T: JsonSchema>(name: &str, description: &str, kind: Kind) -> CatalogEntry {
    CatalogEntry {
        name: name.to_string(),
        description: description.to_string(),
        schema: schemars::schema_for!(T).to_value(),
        kind,
    }
}

/// Returns a menu command's catalog name: its menu and its name, in lower case with
/// underscores.
///
/// # Arguments
///
/// * `command` - The command.
///
/// # Returns
///
/// Such as `edit.select_all` or `run.backend_sdl2`.
pub fn name_of(command: Command) -> String {
    let menu = MENUS
        .iter()
        .find(|(_, items)| items.contains(&crate::commands::MenuEntry::Item(command)))
        .map_or("designer", |(title, _)| title);
    let mut name = String::new();

    for (index, c) in format!("{command:?}").chars().enumerate() {
        if c.is_ascii_uppercase() && index > 0 {
            name.push('_');
        }

        name.push(c.to_ascii_lowercase());
    }

    format!("{}.{name}", menu.to_ascii_lowercase())
}

/// Returns what a menu command does, in one line.
///
/// # Arguments
///
/// * `command` - The command.
///
/// # Returns
///
/// The description.
fn describe(command: Command) -> &'static str {
    match command {
        Command::New => "Creates a project, asking where.",
        Command::NewFromTemplate => "Creates a project from a template, asking which.",
        Command::Open => "Opens a project, asking which.",
        Command::NewFormFromStruct => {
            "Makes a form from one of the project's structs, asking which."
        }
        Command::ImportForm => "Imports forms another tool saved, asking for the file.",
        Command::SuggestLayout => {
            "Puts the widgets of the selected container, or the form, in rows and columns."
        }
        Command::Save => "Saves the project.",
        #[cfg(feature = "web")]
        Command::DownloadProject => "Saves the project and downloads it as a zip.",
        Command::Quit => "Ends Chassis, asking to save first when the project has changes.",
        Command::Undo => "Undoes the last change.",
        Command::Redo => "Redoes the last undone change.",
        Command::Cut => "Cuts the selected widgets to the clipboard.",
        Command::Copy => "Copies the selected widgets to the clipboard.",
        Command::Paste => "Pastes the clipboard's widgets onto the open form.",
        Command::Delete => "Deletes the selected widgets.",
        Command::Duplicate => "Copies the selected widgets and pastes the copy at once.",
        Command::SelectAll => "Selects every widget on the open form.",
        Command::FindInProject => "Opens the search panel, to find text in the project.",
        Command::ToggleInspector => "Shows or hides the inspector.",
        Command::ToggleOutput => "Opens or collapses the output panel.",
        Command::SwitchTab => "Switches between the Designer and Code tabs.",
        Command::ToggleGrid => "Shows or hides the design surface's grid.",
        Command::LargerGrid => "Makes the design surface's grid the next size up.",
        Command::SmallerGrid => "Makes the design surface's grid the next size down.",
        Command::BringToFront => "Brings the selected widgets in front of the others.",
        Command::SendToBack => "Sends the selected widgets behind the others.",
        Command::TabOrder => "Turns Tab Order mode on or off.",
        Command::Preview => "Opens the form in a preview window with live widgets.",
        Command::CheckAccessibility => "Checks every form for accessibility problems.",
        Command::LayoutNone => "Takes the layout away from the selected container, or the form.",
        Command::LayoutColumn => "Gives the selected container, or the form, a Column layout.",
        Command::LayoutRow => "Gives the selected container, or the form, a Row layout.",
        Command::LayoutForm => "Gives the selected container, or the form, a Form layout.",
        Command::AlignLeft => "Lines the selected widgets' left edges up.",
        Command::AlignRight => "Lines the selected widgets' right edges up.",
        Command::AlignTop => "Lines the selected widgets' top edges up.",
        Command::AlignBottom => "Lines the selected widgets' bottom edges up.",
        Command::AlignCenters => "Lines the selected widgets' centers up on one vertical line.",
        Command::AlignMiddles => "Lines the selected widgets' centers up on one horizontal line.",
        Command::SameWidth => "Gives the selected widgets the width of the first selected.",
        Command::SameHeight => "Gives the selected widgets the height of the first selected.",
        Command::DistributeHorizontally => "Spaces the selected widgets evenly from left to right.",
        Command::DistributeVertically => "Spaces the selected widgets evenly from top to bottom.",
        Command::OrphanedHandlers => "Lists the form's handlers that no widget has.",
        Command::Recipes => "Opens the list of handler recipes for the Code tab.",
        Command::AddForm => "Adds a form, asking for its name.",
        Command::AddDerivedForm => "Adds a form derived from the open form, asking for its name.",
        Command::AddMenu => "Adds a menu, asking for its name.",
        Command::AddString => "Adds a string, asking for its name.",
        Command::AddImage => "Adds an image, asking for its name.",
        Command::AddIcon => "Adds an icon, asking for its name.",
        Command::AddFile => "Adds a file, asking for its name.",
        Command::RenameResource => {
            "Renames the resource selected in the project drawer, asking for the name."
        }
        Command::DuplicateResource => "Copies the resource selected in the project drawer.",
        Command::DeleteResource => {
            "Deletes the resource selected in the project drawer, after asking."
        }
        Command::CopyIdConstant => {
            "Copies the ID constant of the resource selected in the project drawer."
        }
        Command::GenerateCode => "Regenerates the project's generated code.",
        Command::CheckProject => "Checks the project for missing or orphaned handlers.",
        Command::Run => "Saves, builds, and runs the project.",
        Command::Stop => "Ends the build or the running application.",
        Command::PickWidget => {
            "Lets the person click a widget in the running application to inspect it."
        }
        Command::Performance => {
            "Shows the running application's frame times, repaints, and texture memory."
        }
        Command::BackendSdl2 => "Chooses SDL2 as the project's backend.",
        Command::BackendSdl3 => "Chooses SDL3 as the project's backend.",
        Command::DebugSettings => {
            "Opens the run arguments and environment, and the IDE debug configurations."
        }
        Command::OpenInIde => "Saves, and opens the code at the caret in the preferred IDE.",
        Command::DebugInIde => "Saves, and opens the project in the preferred IDE to debug it.",
        Command::ProjectSettings => "Opens the project's settings, such as its file chooser.",
        Command::PackageFlatpak => "Saves the project and packages it as a Flatpak, for Linux.",
        Command::FlatpakPermissions => "Lists the Flatpak's permissions, and why each is there.",
        Command::About => "Shows what Chassis is.",
    }
}

/// Reads a command's arguments into its argument struct.
///
/// # Arguments
///
/// * `command` - The command's name, for the error.
/// * `arguments` - The arguments; `null` reads as no arguments.
///
/// # Returns
///
/// The arguments.
///
/// # Errors
///
/// [`CommandError::BadArguments`] with the JSON reader's message.
pub(crate) fn parse<T: DeserializeOwned>(
    command: &str,
    arguments: &Value,
) -> Result<T, CommandError> {
    let arguments = if arguments.is_null() {
        Value::Object(serde_json::Map::new())
    } else {
        arguments.clone()
    };

    serde_json::from_value(arguments).map_err(|error| CommandError::BadArguments {
        command: command.to_string(),
        message: error.to_string(),
    })
}

/// Runs a menu command as its menu item does, and reports the undo step it made.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `name` - The command's catalog name.
/// * `command` - The command.
///
/// # Returns
///
/// What changed.
///
/// # Errors
///
/// [`CommandError::NotAvailable`] when the command does not apply now.
fn run_menu(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    name: &str,
    command: Command,
) -> Result<Outcome, CommandError> {
    if !command.applies(&state.context()) {
        return Err(CommandError::NotAvailable {
            command: name.to_string(),
            reason: "its menu item is disabled".to_string(),
        });
    }

    let before = (
        ui.undo_stack().undo_len(),
        ui.undo_stack().undo_description(),
    );

    app::run_command(state, ui, command);

    let after = (
        ui.undo_stack().undo_len(),
        ui.undo_stack().undo_description(),
    );
    let undo_step = (before != after && command != Command::Undo)
        .then_some(after.1)
        .flatten();

    Ok(Outcome {
        command: name.to_string(),
        changes: vec![Change::Ran { undo_step }],
    })
}

/// A command checked and ready: the edit to apply, and what it changes.
struct Staged {
    /// The command's name.
    command: String,
    /// The undoable edit; `None` for `form.open`, which has already run.
    edit: Option<Box<dyn UndoCommand<ChassisState>>>,
    /// What it changes.
    change: Change,
}

/// Reports what a command changed, once it has run.
///
/// # Arguments
///
/// * `state` - The application state, for the object number a placement took.
/// * `command` - The command's name.
/// * `change` - What it changed, as staged.
///
/// # Returns
///
/// The outcome.
fn outcome(state: &ChassisState, command: String, mut change: Change) -> Outcome {
    if let Change::WidgetAdded { name, object, .. } = &mut change
        && let Some(symbol) = state.resources.as_ref().and_then(|file| {
            file.symbols
                .iter()
                .find(|s| s.kind == SymbolKind::Id && s.name == *name)
        })
    {
        *object = symbol.id;
    }

    Outcome {
        command,
        changes: vec![change],
    }
}

/// Checks an edit's or `form.open`'s arguments and builds the edit; `form.open` runs at once.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `entry` - The command.
/// * `arguments` - Its arguments.
///
/// # Returns
///
/// The staged command.
///
/// # Errors
///
/// A [`CommandError`] saying what was wrong; nothing has changed then.
fn stage(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    entry: &CatalogEntry,
    arguments: &Value,
) -> Result<Staged, CommandError> {
    let name = entry.name.as_str();

    if state.resources.is_none() {
        return Err(CommandError::NotAvailable {
            command: name.to_string(),
            reason: "no project is open".to_string(),
        });
    }

    match entry.kind {
        Kind::CreateForm => create_form(state, name, parse(name, arguments)?),
        Kind::OpenForm => open_form(state, ui, name, parse(name, arguments)?),
        Kind::AddWidget => add_widget(state, name, parse(name, arguments)?),
        Kind::SetProperty => set_property(state, ui, name, parse(name, arguments)?),
        Kind::MoveWidget => edits::move_widget(state, name, parse(name, arguments)?),
        Kind::DeleteWidget => edits::delete_widget(state, ui, name, parse(name, arguments)?),
        Kind::SetLayout => edits::set_layout(state, ui, name, parse(name, arguments)?),
        Kind::RenameWidget => edits::rename_widget(state, name, parse(name, arguments)?),
        Kind::AddResource => edits::add_resource(state, name, parse(name, arguments)?),
        Kind::SetString => edits::set_string(state, name, parse(name, arguments)?),
        Kind::Menu(_) => Err(CommandError::NotGroupable {
            command: name.to_string(),
        }),
    }
}

/// Stages `form.create`.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `command` - The command's name.
/// * `args` - The arguments.
///
/// # Returns
///
/// The staged edit.
///
/// # Errors
///
/// [`CommandError::Refused`] for a name a form cannot have or one already taken.
fn create_form(
    state: &ChassisState,
    command: &str,
    args: CreateFormArgs,
) -> Result<Staged, CommandError> {
    let before = state.resources.clone().unwrap_or_default();
    let mut after = before.clone();

    resources::add(&mut after, ResourceKind::Forms, &args.name).map_err(|error| {
        CommandError::Refused {
            command: command.to_string(),
            message: error.to_string(),
        }
    })?;

    Ok(Staged {
        command: command.to_string(),
        edit: Some(Box::new(ResourceEdit {
            description: format!("Add form {}", args.name),
            before,
            after,
            select: Some((ResourceKind::Forms, args.name.clone())),
            selected_before: state.drawer_selection.clone(),
        })),
        change: Change::FormCreated { name: args.name },
    })
}

/// Runs `form.open`.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `command` - The command's name.
/// * `args` - The arguments.
///
/// # Returns
///
/// The staged command, already run.
///
/// # Errors
///
/// [`CommandError::UnknownForm`], with the closest form's name.
fn open_form(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    command: &str,
    args: OpenFormArgs,
) -> Result<Staged, CommandError> {
    let forms: Vec<String> = state
        .resources
        .as_ref()
        .map(|file| file.forms.iter().map(|form| form.name.clone()).collect())
        .unwrap_or_default();

    if !forms.contains(&args.name) {
        return Err(CommandError::UnknownForm {
            suggestion: closest(&args.name, forms.iter().map(String::as_str)),
            name: args.name,
        });
    }

    app::open_resource(state, ui, ResourceKind::Forms, &args.name);
    Ok(Staged {
        command: command.to_string(),
        edit: None,
        change: Change::FormOpened { name: args.name },
    })
}

/// Returns the open form's name.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `command` - The command's name, for the error.
///
/// # Returns
///
/// The name.
///
/// # Errors
///
/// [`CommandError::NotAvailable`] when no form is open.
pub(crate) fn open_form_name(state: &ChassisState, command: &str) -> Result<String, CommandError> {
    state
        .designer
        .form()
        .map(|form| form.name().to_string())
        .ok_or_else(|| CommandError::NotAvailable {
            command: command.to_string(),
            reason: format!("no form is open; run `{OPEN_FORM}` first"),
        })
}

/// Finds a widget of the open form by name; the form's own name finds the form.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `name` - The widget's name.
///
/// # Returns
///
/// Its object number.
///
/// # Errors
///
/// [`CommandError::UnknownWidget`], with the closest widget's name.
pub(crate) fn find_widget(state: &ChassisState, name: &str) -> Result<u32, CommandError> {
    let (Some(file), Some(form)) = (state.resources.as_ref(), state.designer.form()) else {
        return Err(CommandError::UnknownWidget {
            name: name.to_string(),
            suggestion: None,
        });
    };
    let root = file.form(form.name()).map(|entry| entry.root);

    if name == form.name()
        && let Some(root) = root
    {
        return Ok(root);
    }

    let widgets: Vec<(&str, u32)> = file
        .symbols
        .iter()
        .filter(|symbol| symbol.kind == SymbolKind::Id && form.id(symbol.id).is_some())
        .map(|symbol| (symbol.name.as_str(), symbol.id))
        .collect();

    widgets
        .iter()
        .find(|(widget, _)| *widget == name)
        .map(|(_, object)| *object)
        .ok_or_else(|| CommandError::UnknownWidget {
            name: name.to_string(),
            suggestion: closest(
                name,
                widgets
                    .iter()
                    .map(|(widget, _)| *widget)
                    .chain(std::iter::once(form.name())),
            ),
        })
}

/// Finds a palette type by its palette name or its registered name, ignoring case.
///
/// # Arguments
///
/// * `name` - Such as `Button`, `text field`, or `pushrod.button`.
///
/// # Returns
///
/// The palette entry.
///
/// # Errors
///
/// [`CommandError::UnknownWidgetType`], with the closest palette name.
pub(crate) fn find_type(name: &str) -> Result<PaletteEntry, CommandError> {
    let entries: Vec<PaletteEntry> = palette::groups(&app::registry())
        .into_iter()
        .flat_map(|group| group.entries)
        .collect();
    let wanted = name.trim().to_lowercase();

    entries
        .iter()
        .find(|entry| {
            entry.type_name.to_lowercase() == wanted || entry.name.to_lowercase() == wanted
        })
        .cloned()
        .ok_or_else(|| CommandError::UnknownWidgetType {
            name: name.to_string(),
            suggestion: closest(name, entries.iter().map(|entry| entry.name.as_str())),
        })
}

/// Finds a widget type as the person's settings have it: with
/// [`Validation::Lenient`], a type the registry does not have is taken as it is.
///
/// # Arguments
///
/// * `state` - The application state, for the settings.
/// * `name` - The type's palette name or registered name.
///
/// # Returns
///
/// The palette entry, and `true` when the registry has no such type.
///
/// # Errors
///
/// [`CommandError::UnknownWidgetType`] for an unknown type with [`Validation::Strict`], or for
/// a name that no type could have.
pub(crate) fn find_type_for(
    state: &ChassisState,
    name: &str,
) -> Result<(PaletteEntry, bool), CommandError> {
    match find_type(name) {
        Ok(entry) => Ok((entry, false)),
        Err(error) => {
            let word = name.trim();
            let possible = word.starts_with(|c: char| c.is_ascii_alphabetic())
                && word.ends_with(|c: char| c.is_ascii_alphanumeric())
                && word
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));

            if possible && is_lenient(state) {
                Ok((PaletteEntry::of(word), true))
            } else {
                Err(error)
            }
        }
    }
}

/// Returns whether the person's settings accept types and properties the widget registry does
/// not have.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// `true` when they do.
pub(crate) fn is_lenient(state: &ChassisState) -> bool {
    policy::of(state).validation == Validation::Lenient
}

/// Stages `form.add_widget`.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `command` - The command's name.
/// * `args` - The arguments.
///
/// # Returns
///
/// The staged placement.
///
/// # Errors
///
/// A [`CommandError`] for no open form, an unknown type or container, a container that holds
/// no widgets, or a name that cannot be used.
fn add_widget(
    state: &ChassisState,
    command: &str,
    args: AddWidgetArgs,
) -> Result<Staged, CommandError> {
    let form = open_form_name(state, command)?;
    let (entry, unknown) = find_type_for(state, &args.type_name)?;
    let file = state
        .resources
        .as_ref()
        .ok_or_else(|| CommandError::NotAvailable {
            command: command.to_string(),
            reason: "no project is open".to_string(),
        })?;
    let container = match &args.container {
        Some(container) => {
            let object = find_widget(state, container)?;
            let type_name = file
                .objects
                .get(object as usize)
                .map(|record| record.type_name.as_str())
                .unwrap_or_default();
            let is_root = file.form(&form).is_some_and(|f| f.root == object);

            if !is_root && !structure::is_container_type(type_name) {
                return Err(CommandError::Refused {
                    command: command.to_string(),
                    message: format!("`{container}` is not a container, so it cannot hold widgets"),
                });
            }

            object
        }
        None => {
            file.form(&form)
                .map(|entry| entry.root)
                .ok_or_else(|| CommandError::UnknownForm {
                    name: form.clone(),
                    suggestion: None,
                })?
        }
    };
    let name = match args.name {
        Some(name) => {
            let taken: Vec<String> = file.symbols.iter().map(|s| s.name.clone()).collect();

            names::check_name(&name, &taken).map_err(|error| CommandError::Refused {
                command: command.to_string(),
                message: error.to_string(),
            })?;
            name
        }
        None => placement::unique_name(file, &entry.name),
    };
    let start = if unknown {
        placement::UNKNOWN_SIZE
    } else {
        layouts::new_record(&entry.type_name, &entry.name, false)
            .map(|(record, _)| size(record.width, record.height))
            .ok_or_else(|| CommandError::Refused {
                command: command.to_string(),
                message: format!("`{}` cannot be built", entry.name),
            })?
    };
    let bounds = Rect::new(
        args.x,
        args.y,
        args.width
            .unwrap_or(start.w)
            .max(placement::MIN_PLACED_SIZE),
        args.height
            .unwrap_or(start.h)
            .max(placement::MIN_PLACED_SIZE),
    );
    let placed =
        PlaceWidget::at(state, container, &entry.type_name, &name, bounds).ok_or_else(|| {
            CommandError::Refused {
                command: command.to_string(),
                message: format!("`{}` cannot be built", entry.name),
            }
        })?;
    let type_name = if LayoutKind::of_type(&entry.type_name).is_some() {
        layouts::LAYOUT_PANEL.to_string()
    } else {
        entry.type_name.clone()
    };

    Ok(Staged {
        command: command.to_string(),
        edit: Some(Box::new(placed)),
        change: Change::WidgetAdded {
            form,
            name,
            type_name,
            // Filled in once placed.
            object: 0,
            unknown,
        },
    })
}

/// Stages `widget.set_property`.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window, for the widget's properties.
/// * `command` - The command's name.
/// * `args` - The arguments.
///
/// # Returns
///
/// The staged edit.
///
/// # Errors
///
/// A [`CommandError`] for no open form, an unknown widget or property, or a value the
/// property does not take.
fn set_property(
    state: &ChassisState,
    ui: &mut Ui<ChassisState>,
    command: &str,
    args: SetPropertyArgs,
) -> Result<Staged, CommandError> {
    open_form_name(state, command)?;

    let object = find_widget(state, &args.widget)?;
    let refused = |message: String| CommandError::Refused {
        command: command.to_string(),
        message,
    };
    let (Some(file), Some(form)) = (state.resources.as_ref(), state.designer.form()) else {
        return Err(refused("no form is open".to_string()));
    };
    let widget = form
        .id(object)
        .ok_or_else(|| refused(format!("`{}` is not on the surface", args.widget)))?;
    let properties = ui
        .widgets()
        .get(widget)
        .map(|w| w.properties())
        .unwrap_or_default();
    let Some(property) = properties.iter().find(|p| p.name == args.property) else {
        if is_lenient(state) {
            return set_unknown_property(file, object, widget, command, args);
        }

        return Err(CommandError::UnknownProperty {
            widget: args.widget,
            suggestion: closest(&args.property, properties.iter().map(|p| p.name.as_str())),
            property: args.property,
        });
    };
    let new = value_of(&args.value, property.kind).ok_or_else(|| {
        refused(format!(
            "`{}` takes {}, not {}",
            args.property,
            kind_noun(property.kind),
            args.value
        ))
    })?;
    let record = file
        .objects
        .get(object as usize)
        .ok_or_else(|| refused(format!("`{}` is not in the resource file", args.widget)))?;
    let is_reference =
        matches!(&new, PropertyValue::Text(text) if editors::looks_like_reference(text));

    // A fresh widget of the type must take the value, as the inspector's editors only commit
    // values the widget accepts.
    if !is_reference && let Err(error) = fresh_accepts(&record.type_name, &args.property, &new) {
        return Err(refused(error));
    }

    let root = file
        .form(form.name())
        .is_some_and(|entry| entry.root == object);
    let parent = (!root)
        .then(|| layouts::kind_of(file, record.parent))
        .filter(|kind| *kind != LayoutKind::None);
    let mut after = file.clone();

    edit_record(&mut after, object, parent, &args.property, &new)
        .map_err(|error| refused(error.to_string()))?;

    let edit = InspectorEdit {
        description: format!("{} on {}", args.property, args.widget),
        before: file.clone(),
        after,
        objects: vec![EditedObject {
            object,
            widget,
            old: property.value.clone(),
        }],
        name: args.property.clone(),
        new: new.clone(),
    };

    Ok(Staged {
        command: command.to_string(),
        edit: Some(Box::new(edit)),
        change: Change::PropertyChanged {
            widget: args.widget,
            property: args.property,
            old: json_of(&property.value),
            new: json_of(&new),
            unknown: false,
        },
    })
}

/// Stages setting a property the widget does not have, which
/// [`Validation::Lenient`] accepts: it is written to the resource file as it is, for the
/// application's own widget to read.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The widget's object.
/// * `widget` - The widget on the surface.
/// * `command` - The command's name.
/// * `args` - The arguments.
///
/// # Returns
///
/// The staged edit, marked as unknown.
///
/// # Errors
///
/// [`CommandError::Refused`] for a value that is not text, a number, true, or false, a property
/// without a name, or a resource that does not exist.
fn set_unknown_property(
    file: &FormFile,
    object: u32,
    widget: WidgetId,
    command: &str,
    args: SetPropertyArgs,
) -> Result<Staged, CommandError> {
    let refused = |message: String| CommandError::Refused {
        command: command.to_string(),
        message,
    };

    if args.property.trim().is_empty() {
        return Err(refused("a property needs a name".to_string()));
    }

    let new = match &args.value {
        Value::Bool(on) => PropertyValue::Bool(*on),
        Value::String(text) => PropertyValue::Text(text.clone()),
        Value::Number(number) => match number.as_i64() {
            Some(whole) => PropertyValue::Int(whole),
            None => PropertyValue::Float(number.as_f64().unwrap_or_default()),
        },
        other => {
            return Err(refused(format!(
                "`{}` takes text, a number, true, or false, not {other}",
                args.property
            )));
        }
    };
    let old = file.objects[object as usize]
        .properties
        .iter()
        .find_map(|property| match property {
            Property::Named { name, value } if *name == args.property => match value {
                FormValue::Bool(on) => Some(json!(on)),
                FormValue::Int(whole) => Some(json!(whole)),
                FormValue::Float(number) => Some(json!(number)),
                FormValue::Text(text) => Some(json!(text)),
                _ => None,
            },
            _ => None,
        })
        .unwrap_or(Value::Null);
    let mut after = file.clone();

    edit_record(&mut after, object, None, &args.property, &new)
        .map_err(|error| refused(error.to_string()))?;

    let edit = InspectorEdit {
        description: format!("{} on {}", args.property, args.widget),
        before: file.clone(),
        after,
        // The widget on the surface does not have the property, so it keeps what it shows.
        objects: vec![EditedObject {
            object,
            widget,
            old: new.clone(),
        }],
        name: args.property.clone(),
        new: new.clone(),
    };

    Ok(Staged {
        command: command.to_string(),
        edit: Some(Box::new(edit)),
        change: Change::PropertyChanged {
            widget: args.widget,
            property: args.property,
            old,
            new: args.value,
            unknown: true,
        },
    })
}

/// Checks, before a widget of a type is placed, what `widget.set_property` checks once it is:
/// that it has the property and takes the value.
///
/// # Arguments
///
/// * `type_name` - The registered type name, such as `pushrod.button`.
/// * `widget` - The widget's name to be, for the error.
/// * `property` - The property's name.
/// * `value` - The value, as JSON.
///
/// # Returns
///
/// `Ok(())` when it does, or when no fresh widget of the type can be made to ask.
///
/// # Errors
///
/// [`CommandError::UnknownProperty`] with the closest property's name, or
/// [`CommandError::Refused`] for a value of the wrong kind or one the widget refuses.
pub(crate) fn check_new_property(
    type_name: &str,
    widget: &str,
    property: &str,
    value: &Value,
) -> Result<(), CommandError> {
    let registry = app::registry();
    let display = PaletteEntry::of(type_name).name;
    let Ok((required, _)) = placement::starting_properties(&registry, type_name, &display) else {
        return Ok(());
    };
    let mut props = Properties::new();

    for (name, text) in required {
        props.set(name, PropertyValue::Text(text));
    }

    let Ok(fresh) = registry.create(type_name, &props) else {
        return Ok(());
    };
    let properties = fresh.properties();
    let refused = |message: String| CommandError::Refused {
        command: SET_PROPERTY.to_string(),
        message,
    };
    let Some(found) = properties.iter().find(|p| p.name == property) else {
        return Err(CommandError::UnknownProperty {
            widget: widget.to_string(),
            property: property.to_string(),
            suggestion: closest(property, properties.iter().map(|p| p.name.as_str())),
        });
    };
    let new = value_of(value, found.kind).ok_or_else(|| {
        refused(format!(
            "`{property}` takes {}, not {value}",
            kind_noun(found.kind)
        ))
    })?;
    let is_reference =
        matches!(&new, PropertyValue::Text(text) if editors::looks_like_reference(text));

    if is_reference {
        return Ok(());
    }

    fresh_accepts(type_name, property, &new).map_err(refused)
}

/// Checks that a widget of a type, made fresh, takes a value for a property.
///
/// # Arguments
///
/// * `type_name` - The registered type name.
/// * `property` - The property's name.
/// * `value` - The value.
///
/// # Returns
///
/// `Ok(())` when it does, or when no fresh widget of the type can be made to ask.
///
/// # Errors
///
/// The widget's reason for refusing.
fn fresh_accepts(type_name: &str, property: &str, value: &PropertyValue) -> Result<(), String> {
    let registry = app::registry();
    let display = PaletteEntry::of(type_name).name;
    let Ok((required, _)) = placement::starting_properties(&registry, type_name, &display) else {
        return Ok(());
    };
    let mut props = Properties::new();

    for (name, text) in required {
        props.set(name, PropertyValue::Text(text));
    }

    match registry.create(type_name, &props) {
        Ok(mut fresh) => fresh
            .set_property(property, value)
            .map(|_| ())
            .map_err(|error| error.to_string()),
        Err(_) => Ok(()),
    }
}

/// Reads a JSON value as a property value of a kind.
///
/// # Arguments
///
/// * `value` - The JSON value.
/// * `kind` - The property's kind.
///
/// # Returns
///
/// The property value; `None` when the JSON is not of that kind.
fn value_of(value: &Value, kind: PropertyKind) -> Option<PropertyValue> {
    match kind {
        PropertyKind::Bool => value.as_bool().map(PropertyValue::Bool),
        PropertyKind::Int => value.as_i64().map(PropertyValue::Int),
        PropertyKind::Float => value.as_f64().map(PropertyValue::Float),
        PropertyKind::Color => value
            .as_str()
            .and_then(parse_color)
            .map(PropertyValue::Color),
        _ => value
            .as_str()
            .map(|text| PropertyValue::Text(text.to_string())),
    }
}

/// Returns what a kind of property takes, for an error message.
///
/// # Arguments
///
/// * `kind` - The property's kind.
///
/// # Returns
///
/// Such as `a whole number`.
fn kind_noun(kind: PropertyKind) -> &'static str {
    match kind {
        PropertyKind::Bool => "true or false",
        PropertyKind::Int => "a whole number",
        PropertyKind::Float => "a number",
        PropertyKind::Color => "a color such as \"#336699\"",
        _ => "text",
    }
}

/// Reads a color written `#rrggbb` or `#rrggbbaa`.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// The color; `None` for anything else.
fn parse_color(text: &str) -> Option<Color> {
    let hex = text.strip_prefix('#')?;

    if !(hex.len() == 6 || hex.len() == 8) || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }

    let channel = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    let alpha = if hex.len() == 8 { channel(6)? } else { 255 };

    Some(Color::RGBA(channel(0)?, channel(2)?, channel(4)?, alpha))
}

/// Writes a property value as JSON: a color as `#rrggbb`, or `#rrggbbaa` when not opaque.
///
/// # Arguments
///
/// * `value` - The property value.
///
/// # Returns
///
/// The JSON value.
pub(crate) fn json_of(value: &PropertyValue) -> Value {
    match value {
        PropertyValue::Bool(b) => json!(b),
        PropertyValue::Int(n) => json!(n),
        PropertyValue::Float(x) => json!(x),
        PropertyValue::Text(text) => json!(text),
        PropertyValue::Color(c) if c.a == 255 => {
            json!(format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b))
        }
        PropertyValue::Color(c) => {
            json!(format!("#{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a))
        }
        #[allow(unreachable_patterns)]
        _ => Value::Null,
    }
}

/// Returns the candidate closest to a name, for "did you mean": the one with the fewest edits
/// (ignoring case), when that is few enough to be a near miss.
///
/// # Arguments
///
/// * `name` - The name given.
/// * `candidates` - The names it could have meant.
///
/// # Returns
///
/// The closest candidate; `None` when none is near.
pub(crate) fn closest<'a>(
    name: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<String> {
    let wanted = name.to_lowercase();
    let limit = (wanted.chars().count() / 3).max(1);

    candidates
        .into_iter()
        .map(|candidate| (distance(&wanted, &candidate.to_lowercase()), candidate))
        .filter(|(edits, _)| *edits <= limit)
        .min_by_key(|(edits, _)| *edits)
        .map(|(_, candidate)| candidate.to_string())
}

/// Counts the single-character insertions, deletions, substitutions, and swaps of two
/// neighbors between two strings (the optimal string alignment distance), so `txet` is one edit
/// from `text`.
///
/// # Arguments
///
/// * `a` - One string.
/// * `b` - The other.
///
/// # Returns
///
/// The number of edits.
fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];

    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }

    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }

    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);

            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(d[i - 2][j - 2] + 1);
            }

            d[i][j] = best;
        }
    }

    d[a.len()][b.len()]
}

/// Several edits recorded as one undo step: applied in order, taken back in reverse.
struct Edits {
    /// The step's name in the Edit menu.
    description: String,
    /// The edits.
    steps: Vec<Box<dyn UndoCommand<ChassisState>>>,
}

impl UndoCommand<ChassisState> for Edits {
    /// Returns the step's name.
    ///
    /// # Returns
    ///
    /// The description.
    fn description(&self) -> String {
        self.description.clone()
    }

    /// Makes every edit, in order.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn apply(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        for step in &mut self.steps {
            step.apply(state, ui);
        }
    }

    /// Takes every edit back, last first.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn revert(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        for step in self.steps.iter_mut().rev() {
            step.revert(state, ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_misses_are_found_and_far_ones_are_not() {
        let types = ["Button", "Label", "Text Field"];

        assert_eq!(closest("Buton", types).as_deref(), Some("Button"));
        assert_eq!(closest("button", types).as_deref(), Some("Button"));
        assert_eq!(closest("Text Feild", types).as_deref(), Some("Text Field"));
        assert_eq!(closest("Lable", types).as_deref(), Some("Label"));
        assert_eq!(closest("Slider", types), None);
    }

    #[test]
    fn colors_read_and_write_as_hex() {
        assert_eq!(parse_color("#336699"), Some(Color::RGB(0x33, 0x66, 0x99)));
        assert_eq!(
            parse_color("#33669980"),
            Some(Color::RGBA(0x33, 0x66, 0x99, 0x80))
        );
        assert_eq!(parse_color("336699"), None);
        assert_eq!(parse_color("#3366"), None);
        assert_eq!(
            json_of(&PropertyValue::Color(Color::RGB(0x33, 0x66, 0x99))),
            json!("#336699")
        );
        assert_eq!(
            json_of(&PropertyValue::Color(Color::RGBA(0x33, 0x66, 0x99, 0x80))),
            json!("#33669980")
        );
        assert_eq!(json_of(&PropertyValue::Int(4)), json!(4));
    }
}
