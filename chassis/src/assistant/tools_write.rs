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

//! # Assistant tools: edit forms and resources
//!
//! An assistant's edits are exactly as safe as the person's: each write tool is made of
//! [command catalog](crate::commands::catalog) commands, so it is checked the same way, goes
//! through the same undo history, and shows on the canvas at once, with what it changed
//! selected.  The tools are coarse, so a form takes a few calls, not hundreds.
//!
//! | Tool | Arguments | Catalog commands |
//! |---|---|---|
//! | `create_form` | [`CreateFormInput`] | `form.create`, `form.open` |
//! | `add_widget` | [`AddWidgetInput`] | `form.add_widget`, `widget.move`, `widget.set_property` |
//! | `set_properties` | [`SetPropertiesInput`] | `widget.set_property`, one per property |
//! | `move_widget` | [`MoveWidgetInput`] | `widget.move` |
//! | `delete_widget` | [`DeleteWidgetInput`] | `widget.delete` |
//! | `set_layout` | [`SetLayoutInput`] | `widget.set_layout` |
//! | `rename` | [`RenameInput`] | `widget.rename` |
//! | `add_resource` | [`AddResourceInput`] | `resource.add`, `resource.set_string` |
//! | `set_string` | [`SetStringInput`] | `resource.set_string` |
//! | `apply_form` | [`ApplyFormInput`] | All of the above, as one group |
//!
//! * **All or nothing.**  A call's commands run as a group: when one is refused, the ones before
//!   it are taken back, and the error says which and why.  `apply_form` also checks the whole
//!   description (types, names, properties, containers) before anything changes.
//! * **One turn, one undo step.**  Every write tool takes `request`: the person's request it is
//!   part of, in a few words.  The edits of the calls made for one request are one undo step
//!   named for it, such as `Assistant: add a Cancel button`, so **Edit ▸ Undo**, or the turn's
//!   **Undo** in the Assistant panel, takes them back together.  With **Group each turn as one
//!   undo step** off, each call is a step of its own (see [the activity log](super::activity)).
//! * **What changed comes back,** as the catalog reports it, with the undo step's name.
//! * **Review.**  While **Review changes before applying** is on, a call's edits stay on the
//!   canvas but out of the undo history until the person applies or discards them; the result
//!   then has no `undo_step` and says so under `review` (see [`review`]).
//!
//! ```mermaid
//! flowchart LR
//!     call[Write tool call] --> steps[Catalog commands]
//!     steps --> group[Catalog::apply_steps: all or nothing]
//!     group -->|refused| error[Error: nothing changed]
//!     group --> step[AssistantEdit: Assistant: request, one undo step a turn]
//!     step --> turn[Listed under the call, in its turn]
//!     turn --> select[Canvas selects what changed]
//! ```

use std::any::Any;
use std::cell::Cell;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

use pushrod::engine::Ui;
use pushrod::form::{FormFile, NO_OBJECT, SymbolKind};
use pushrod::undo::Command as UndoCommand;
use schemars::JsonSchema;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use super::activity::{self, SharedEdits};
use super::review;
use super::server::ToolReply;
use crate::app::{self, ChassisState};
use crate::commands::catalog::{
    ADD_RESOURCE, ADD_WIDGET, CREATE_FORM, Catalog, Change, CommandError, DELETE_WIDGET,
    LayoutName, MOVE_WIDGET, OPEN_FORM, Outcome, RENAME_WIDGET, ResourceType, SET_LAYOUT,
    SET_PROPERTY, SET_STRING, Step, check_new_property, find_type_for, find_widget, is_lenient,
};
use crate::designer::layouts::{self, LayoutKind};
use crate::designer::placement;
use crate::designer::selection;
use crate::designer::structure;
use crate::inspector::names;

/// What every assistant undo step's name starts with, as in `Assistant: add a Cancel button`.
pub const UNDO_PREFIX: &str = "Assistant: ";

/// One write tool: its name, what it does, and the JSON schema of its arguments.
#[derive(Debug, Clone, PartialEq)]
pub struct WriteTool {
    /// The tool's name, such as `add_widget`.
    pub name: &'static str,
    /// What it does, in a sentence or two.
    pub description: &'static str,
    /// The JSON schema of its arguments.
    pub schema: Value,
}

/// The arguments of `create_form`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateFormInput {
    /// The person's request this call is part of, in a few words, such as `add a login dialog`.
    pub request: String,
    /// The new form's name, in UpperCamelCase, such as `LoginDialog`.
    pub name: String,
}

/// The arguments of `add_widget`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddWidgetInput {
    /// The person's request this call is part of, in a few words, such as `add a Cancel button`.
    pub request: String,
    /// The widget type: its palette name, such as `Button` or `Text Field`, or its registered
    /// name, such as `pushrod.button`.
    #[serde(rename = "type")]
    pub type_name: String,
    /// The widget's name, in UpperCamelCase, such as `CancelButton`; numbered from the type's
    /// name, such as `Button1`, when left out.
    #[serde(default)]
    pub name: Option<String>,
    /// The name of the container to put it in, such as `DetailsBox`; the open form itself when
    /// left out.
    #[serde(default)]
    pub parent: Option<String>,
    /// The left edge, in pixels from the container's left edge; 0 when left out.  A layout
    /// places the widget itself.
    #[serde(default)]
    pub x: Option<i32>,
    /// The top edge, in pixels from the container's top edge; 0 when left out.
    #[serde(default)]
    pub y: Option<i32>,
    /// The width in pixels; the type's own width when left out.
    #[serde(default)]
    pub width: Option<u32>,
    /// The height in pixels; the type's own height when left out.
    #[serde(default)]
    pub height: Option<u32>,
    /// Its place among the container's widgets, from 0: the order a layout arranges them in.
    /// Last when left out.
    #[serde(default)]
    pub index: Option<usize>,
    /// Properties to set, by name, such as `{"text": "Cancel"}`.
    #[serde(default)]
    pub properties: BTreeMap<String, Value>,
}

/// The arguments of `set_properties`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPropertiesInput {
    /// The person's request this call is part of, in a few words, such as `rename OK to Save`.
    pub request: String,
    /// The widget's name, such as `OkButton`, or the open form's name for the form itself.
    pub widget: String,
    /// The properties to set, by name, such as `{"text": "Save", "enabled": true}`.
    pub properties: BTreeMap<String, Value>,
}

/// The arguments of `move_widget`.  Only what is given changes.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveWidgetInput {
    /// The person's request this call is part of, in a few words, such as `line up the buttons`.
    pub request: String,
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
    /// The name of the container to move it into, or the open form's name for the form itself.
    #[serde(default)]
    pub parent: Option<String>,
    /// Its place among the container's widgets, from 0.
    #[serde(default)]
    pub index: Option<usize>,
}

/// The arguments of `delete_widget`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteWidgetInput {
    /// The person's request this call is part of, in a few words, such as `remove the logo`.
    pub request: String,
    /// The widget's name, such as `LogoImage`.  The widgets inside it go with it.
    pub widget: String,
}

/// The arguments of `set_layout`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetLayoutInput {
    /// The person's request this call is part of, in a few words, such as `stack the fields`.
    pub request: String,
    /// The container's name, such as `DetailsBox`; the open form itself when left out.
    #[serde(default)]
    pub widget: Option<String>,
    /// The layout: `none`, `column`, `row`, or `form`.
    pub layout: LayoutName,
}

/// The arguments of `rename`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenameInput {
    /// The person's request this call is part of, in a few words, such as `name the buttons`.
    pub request: String,
    /// The widget's name now, such as `Button1`.
    pub widget: String,
    /// Its new name, in UpperCamelCase, such as `CancelButton`.  Its handlers are renamed too.
    pub name: String,
}

/// The arguments of `add_resource`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddResourceInput {
    /// The person's request this call is part of, in a few words, such as `add an error message`.
    pub request: String,
    /// The kind: `menus`, `strings`, `images`, `icons`, or `files`.
    pub kind: ResourceType,
    /// The new resource's name, in capitals, such as `SAVE_FAILED`.
    pub name: String,
    /// For a string, its text.
    #[serde(default)]
    pub text: Option<String>,
}

/// The arguments of `set_string`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetStringInput {
    /// The person's request this call is part of, in a few words, such as `reword the error`.
    pub request: String,
    /// The string's name, such as `SAVE_FAILED`; added when the project has none of the name.
    pub name: String,
    /// Its text.
    pub text: String,
}

/// One widget of an `apply_form` description, with the widgets inside it.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WidgetSpec {
    /// The widget type: its palette name, such as `Button`, `Text Field`, `Group Box`, or
    /// `Column`, or its registered name.
    #[serde(rename = "type")]
    pub type_name: String,
    /// Its name, in UpperCamelCase, such as `NameField`; numbered from the type's name when
    /// left out.
    #[serde(default)]
    pub name: Option<String>,
    /// The left edge, in pixels from its container's; 0 when left out.
    #[serde(default)]
    pub x: Option<i32>,
    /// The top edge, in pixels from its container's; 0 when left out.
    #[serde(default)]
    pub y: Option<i32>,
    /// The width in pixels; the type's own when left out.
    #[serde(default)]
    pub width: Option<u32>,
    /// The height in pixels; the type's own when left out.
    #[serde(default)]
    pub height: Option<u32>,
    /// Properties to set, by name, such as `{"text": "Name:"}`.
    #[serde(default)]
    pub properties: BTreeMap<String, Value>,
    /// For a container, its layout: `none`, `column`, `row`, or `form`.
    #[serde(default)]
    pub layout: Option<LayoutName>,
    /// For a container, the widgets inside it, in order.
    #[serde(default)]
    pub children: Vec<WidgetSpec>,
}

/// The arguments of `apply_form`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApplyFormInput {
    /// The person's request this call is part of, in a few words, such as `build a login form`.
    pub request: String,
    /// The form's name, such as `LoginDialog`; created when the project has none of the name.
    /// It is opened in the Designer.
    pub form: String,
    /// The container whose widgets are replaced, such as `DetailsBox`; the form itself when left
    /// out.
    #[serde(default)]
    pub root: Option<String>,
    /// The layout of the form, or of `root`: `none`, `column`, `row`, or `form`; unchanged when
    /// left out.
    #[serde(default)]
    pub layout: Option<LayoutName>,
    /// The widgets that replace those in the form, or in `root`, in order.
    pub widgets: Vec<WidgetSpec>,
}

/// Returns the write tools.
///
/// # Returns
///
/// The tools, in the order of the module's table.
pub fn tools() -> Vec<WriteTool> {
    fn tool<T: JsonSchema>(name: &'static str, description: &'static str) -> WriteTool {
        WriteTool {
            name,
            description,
            schema: schemars::schema_for!(T).to_value(),
        }
    }

    vec![
        tool::<CreateFormInput>(
            "create_form",
            "Adds an empty form to the project and opens it in the Designer. Every write tool takes `request`: the person's request in a few words; the calls of one request are one undo step.",
        ),
        tool::<AddWidgetInput>(
            "add_widget",
            "Adds a widget to the open form, in the form or a container, at a position or a place in the container's layout, with its properties set.",
        ),
        tool::<SetPropertiesInput>(
            "set_properties",
            "Sets several properties of one widget on the open form at once, as the inspector does.",
        ),
        tool::<MoveWidgetInput>(
            "move_widget",
            "Moves or resizes a widget on the open form, or puts it in another container or place.",
        ),
        tool::<DeleteWidgetInput>(
            "delete_widget",
            "Deletes a widget, and the widgets inside it, from the open form. Its handlers stay in the code.",
        ),
        tool::<SetLayoutInput>(
            "set_layout",
            "Gives a container, or the open form, a column, row, or form layout, or none.",
        ),
        tool::<RenameInput>(
            "rename",
            "Renames a widget on the open form, and its handlers with it.",
        ),
        tool::<AddResourceInput>(
            "add_resource",
            "Adds a menu, string (with its text), image, icon, or file to the project.",
        ),
        tool::<SetStringInput>(
            "set_string",
            "Sets a string's text, adding the string when the project has none of the name. Use it with a text property set to `@strings.NAME`.",
        ),
        tool::<ApplyFormInput>(
            "apply_form",
            "Builds a whole form in one call: creates the form when it is missing, opens it, and replaces its widgets (or a container's) with the described tree. The description is checked first; if anything is wrong, nothing changes.",
        ),
    ]
}

/// Returns whether a tool is a write tool.
///
/// # Arguments
///
/// * `name` - The tool's name.
///
/// # Returns
///
/// `true` for the tools [`tools`] lists.
pub fn is_write_tool(name: &str) -> bool {
    tools().iter().any(|tool| tool.name == name)
}

/// Runs a write tool: its catalog commands as one group, recorded in the turn's undo step, with
/// what changed selected on the canvas.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `name` - The tool's name.
/// * `arguments` - Its arguments, as a JSON object.
///
/// # Returns
///
/// `None` when no write tool has the name, so the caller can look further; otherwise what
/// changed, with the undo step's name, as JSON, or a message saying what was wrong, when
/// nothing has changed.
pub fn run(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    name: &str,
    arguments: &Value,
) -> Option<ToolReply> {
    let planned = match name {
        "create_form" => parse(name, arguments).map(create_form),
        "add_widget" => parse(name, arguments).and_then(|args| add_widget(state, args)),
        "set_properties" => parse(name, arguments).map(set_properties),
        "move_widget" => parse(name, arguments).map(move_widget),
        "delete_widget" => parse(name, arguments).map(delete_widget),
        "set_layout" => parse(name, arguments).map(set_layout),
        "rename" => parse(name, arguments).map(rename),
        "add_resource" => parse(name, arguments).map(add_resource),
        "set_string" => parse(name, arguments).map(set_string),
        "apply_form" => parse(name, arguments).and_then(|args| apply_form(state, args)),
        _ => return None,
    };

    Some(planned.and_then(|plan| run_plan(state, ui, name, plan)))
}

/// What a write tool will run: the request it is part of, and its catalog commands.
struct Plan {
    /// The person's request, for the undo step's name.
    request: String,
    /// The catalog commands, in order.
    steps: Vec<Step>,
}

/// Reads a tool's arguments into its argument struct.
///
/// # Arguments
///
/// * `tool` - The tool's name, for the error.
/// * `arguments` - The arguments; `null` reads as none.
///
/// # Returns
///
/// The arguments.
///
/// # Errors
///
/// The JSON reader's message, naming the tool.
fn parse<T: DeserializeOwned>(tool: &str, arguments: &Value) -> Result<T, String> {
    let arguments = if arguments.is_null() {
        Value::Object(Map::new())
    } else {
        arguments.clone()
    };

    serde_json::from_value(arguments).map_err(|error| format!("`{tool}`: {error}"))
}

/// Makes a catalog command of a group.
///
/// # Arguments
///
/// * `command` - The command's name.
/// * `arguments` - Its arguments.
///
/// # Returns
///
/// The step.
fn step(command: &str, arguments: Value) -> Step {
    Step {
        command: command.to_string(),
        arguments,
    }
}

/// Makes one `widget.set_property` step per property.
///
/// # Arguments
///
/// * `widget` - The widget's name.
/// * `properties` - The properties, by name.
///
/// # Returns
///
/// The steps, in the properties' order.
fn property_steps(widget: &str, properties: &BTreeMap<String, Value>) -> Vec<Step> {
    properties
        .iter()
        .map(|(property, value)| {
            step(
                SET_PROPERTY,
                json!({ "widget": widget, "property": property, "value": value }),
            )
        })
        .collect()
}

/// Plans `create_form`: the form is added, then opened.
///
/// # Arguments
///
/// * `args` - The arguments.
///
/// # Returns
///
/// The plan.
fn create_form(args: CreateFormInput) -> Plan {
    Plan {
        request: args.request,
        steps: vec![
            step(CREATE_FORM, json!({ "name": args.name })),
            step(OPEN_FORM, json!({ "name": args.name })),
        ],
    }
}

/// Plans `add_widget`: the widget is placed under a name chosen now, so the later steps can
/// name it, then put in its place, then given its properties.
///
/// # Arguments
///
/// * `state` - The application state, for the names already taken.
/// * `args` - The arguments.
///
/// # Returns
///
/// The plan.
///
/// # Errors
///
/// The catalog's message for a type that does not exist.
fn add_widget(state: &ChassisState, args: AddWidgetInput) -> Result<Plan, String> {
    let name = match args.name {
        Some(name) => name,
        None => {
            let (entry, _) =
                find_type_for(state, &args.type_name).map_err(|error| error.to_string())?;
            let file = state.resources.clone().unwrap_or_default();

            placement::unique_name(&file, &entry.name)
        }
    };
    let mut place = json!({
        "type": args.type_name,
        "x": args.x.unwrap_or_default(),
        "y": args.y.unwrap_or_default(),
        "name": name,
    });

    if let Some(width) = args.width {
        place["width"] = json!(width);
    }

    if let Some(height) = args.height {
        place["height"] = json!(height);
    }

    if let Some(parent) = &args.parent {
        place["container"] = json!(parent);
    }

    let mut steps = vec![step(ADD_WIDGET, place)];

    if let Some(index) = args.index {
        steps.push(step(MOVE_WIDGET, json!({ "widget": name, "index": index })));
    }

    steps.extend(property_steps(&name, &args.properties));
    Ok(Plan {
        request: args.request,
        steps,
    })
}

/// Plans `set_properties`: one `widget.set_property` per property.
///
/// # Arguments
///
/// * `args` - The arguments.
///
/// # Returns
///
/// The plan.
fn set_properties(args: SetPropertiesInput) -> Plan {
    Plan {
        request: args.request,
        steps: property_steps(&args.widget, &args.properties),
    }
}

/// Plans `move_widget`.
///
/// # Arguments
///
/// * `args` - The arguments.
///
/// # Returns
///
/// The plan.
fn move_widget(args: MoveWidgetInput) -> Plan {
    let mut arguments = json!({ "widget": args.widget });
    let fields = [
        ("x", args.x.map(Value::from)),
        ("y", args.y.map(Value::from)),
        ("width", args.width.map(Value::from)),
        ("height", args.height.map(Value::from)),
        ("container", args.parent.map(Value::from)),
        ("index", args.index.map(Value::from)),
    ];

    for (field, value) in fields {
        if let Some(value) = value {
            arguments[field] = value;
        }
    }

    Plan {
        request: args.request,
        steps: vec![step(MOVE_WIDGET, arguments)],
    }
}

/// Plans `delete_widget`.
///
/// # Arguments
///
/// * `args` - The arguments.
///
/// # Returns
///
/// The plan.
fn delete_widget(args: DeleteWidgetInput) -> Plan {
    Plan {
        request: args.request,
        steps: vec![step(DELETE_WIDGET, json!({ "widget": args.widget }))],
    }
}

/// Plans `set_layout`.
///
/// # Arguments
///
/// * `args` - The arguments.
///
/// # Returns
///
/// The plan.
fn set_layout(args: SetLayoutInput) -> Plan {
    Plan {
        request: args.request,
        steps: vec![step(
            SET_LAYOUT,
            json!({ "widget": args.widget, "layout": args.layout }),
        )],
    }
}

/// Plans `rename`.
///
/// # Arguments
///
/// * `args` - The arguments.
///
/// # Returns
///
/// The plan.
fn rename(args: RenameInput) -> Plan {
    Plan {
        request: args.request,
        steps: vec![step(
            RENAME_WIDGET,
            json!({ "widget": args.widget, "name": args.name }),
        )],
    }
}

/// Plans `add_resource`: the resource is added, and a string's text set.
///
/// # Arguments
///
/// * `args` - The arguments.
///
/// # Returns
///
/// The plan.
fn add_resource(args: AddResourceInput) -> Plan {
    let mut steps = vec![step(
        ADD_RESOURCE,
        json!({ "kind": args.kind, "name": args.name }),
    )];

    if let Some(text) = args.text.filter(|_| args.kind == ResourceType::Strings) {
        steps.push(step(SET_STRING, json!({ "name": args.name, "text": text })));
    }

    Plan {
        request: args.request,
        steps,
    }
}

/// Plans `set_string`.
///
/// # Arguments
///
/// * `args` - The arguments.
///
/// # Returns
///
/// The plan.
fn set_string(args: SetStringInput) -> Plan {
    Plan {
        request: args.request,
        steps: vec![step(
            SET_STRING,
            json!({ "name": args.name, "text": args.text }),
        )],
    }
}

/// Plans `apply_form`, after checking the whole description: the form is created when missing
/// and opened, the widgets in it (or in `root`) are deleted, the layout is set, and each
/// described widget is placed, given its layout and properties, and filled, in order.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `args` - The arguments.
///
/// # Returns
///
/// The plan.
///
/// # Errors
///
/// What is wrong with the description, when anything is; nothing has changed then.
fn apply_form(state: &ChassisState, args: ApplyFormInput) -> Result<Plan, String> {
    let fail = |message: String| format!("`apply_form`: {message}");
    let file = state
        .resources
        .as_ref()
        .ok_or_else(|| fail("no project is open".to_string()))?;
    let mut steps = Vec::new();
    let (target, replaced) = match file.form(&args.form) {
        Some(form) => {
            let target = match &args.root {
                Some(root) => container_on_form(file, form.root, root).map_err(fail)?,
                None => form.root,
            };

            (Some(target), descendants(file, target))
        }
        None => {
            if let Some(root) = &args.root {
                return Err(fail(format!(
                    "`{root}` cannot be on `{}`, which does not exist yet",
                    args.form
                )));
            }

            let mut created = file.clone();

            crate::project::resources::add(
                &mut created,
                crate::project::resources::ResourceKind::Forms,
                &args.form,
            )
            .map_err(|error| fail(error.to_string()))?;
            steps.push(step(CREATE_FORM, json!({ "name": args.form })));
            (None, Vec::new())
        }
    };

    steps.push(step(OPEN_FORM, json!({ "name": args.form })));

    // The names the new widgets may not take: every symbol but those of the widgets replaced.
    let mut taken: HashSet<String> = file
        .symbols
        .iter()
        .filter(|s| !(s.kind == SymbolKind::Id && replaced.contains(&s.id)))
        .map(|s| s.name.clone())
        .collect();

    taken.insert(args.form.clone());

    if let Some(target) = target {
        for child in file.children(target) {
            let name = symbol_of(file, child).ok_or_else(|| {
                fail(format!(
                    "`{}` holds a widget with no name, which cannot be replaced",
                    args.root.as_deref().unwrap_or(&args.form)
                ))
            })?;

            steps.push(step(DELETE_WIDGET, json!({ "widget": name })));
        }
    }

    if let Some(layout) = args.layout {
        steps.push(step(
            SET_LAYOUT,
            json!({ "widget": args.root, "layout": layout }),
        ));
    }

    for spec in &args.widgets {
        plan_widget(state, spec, args.root.as_deref(), &mut taken, &mut steps).map_err(fail)?;
    }

    Ok(Plan {
        request: args.request,
        steps,
    })
}

/// Finds the widgets an `apply_form` call would replace: those directly in the form, or in its
/// `root`.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `arguments` - The call's arguments.
///
/// # Returns
///
/// The widgets' objects; none for a form that does not exist yet, or wrong arguments.
pub(crate) fn replaced(file: &FormFile, arguments: &Value) -> Vec<u32> {
    let Ok(args) = parse::<ApplyFormInput>("apply_form", arguments) else {
        return Vec::new();
    };

    file.form(&args.form)
        .and_then(|form| match &args.root {
            Some(root) => container_on_form(file, form.root, root).ok(),
            None => Some(form.root),
        })
        .map(|target| file.children(target))
        .unwrap_or_default()
}

/// Checks one described widget and those inside it, and adds the steps that build them.
///
/// # Arguments
///
/// * `state` - The application state, for the person's settings.
/// * `spec` - The described widget.
/// * `parent` - The container's name; `None` for the form itself.
/// * `taken` - The names in use; the widget's name is added.
/// * `steps` - The steps so far; the widget's are added.
///
/// # Errors
///
/// What is wrong: a type that does not exist, a name that is taken or refused, a property the
/// type does not have or a value it does not take, or children or a layout on a widget that
/// holds none.
fn plan_widget(
    state: &ChassisState,
    spec: &WidgetSpec,
    parent: Option<&str>,
    taken: &mut HashSet<String>,
    steps: &mut Vec<Step>,
) -> Result<(), String> {
    let (entry, _) = find_type_for(state, &spec.type_name).map_err(|error| error.to_string())?;
    let name = match &spec.name {
        Some(name) => {
            let others: Vec<String> = taken.iter().cloned().collect();

            names::check_name(name, &others).map_err(|error| format!("`{name}`: {error}"))?;
            name.clone()
        }
        None => {
            let base = placement::base_name(&entry.name);

            (1u32..)
                .map(|n| format!("{base}{n}"))
                .find(|name| !taken.contains(name))
                .unwrap_or(base)
        }
    };

    taken.insert(name.clone());

    let layout_type = LayoutKind::of_type(&entry.type_name).is_some();
    let record_type = if layout_type {
        layouts::LAYOUT_PANEL.to_string()
    } else {
        entry.type_name.clone()
    };
    let container = layout_type || structure::is_container_type(&record_type);

    if !container && (!spec.children.is_empty() || spec.layout.is_some()) {
        return Err(format!(
            "`{name}` is a {}, which holds no widgets and has no layout",
            entry.name
        ));
    }

    for (property, value) in &spec.properties {
        match check_new_property(&record_type, &name, property, value) {
            Err(CommandError::UnknownProperty { .. }) if is_lenient(state) => {}
            checked => checked.map_err(|error| error.to_string())?,
        }
    }

    let mut place = json!({
        "type": entry.type_name,
        "x": spec.x.unwrap_or_default(),
        "y": spec.y.unwrap_or_default(),
        "name": name,
    });

    if let Some(width) = spec.width {
        place["width"] = json!(width);
    }

    if let Some(height) = spec.height {
        place["height"] = json!(height);
    }

    if let Some(parent) = parent {
        place["container"] = json!(parent);
    }

    steps.push(step(ADD_WIDGET, place));

    if let Some(layout) = spec.layout {
        steps.push(step(
            SET_LAYOUT,
            json!({ "widget": name, "layout": layout }),
        ));
    }

    steps.extend(property_steps(&name, &spec.properties));
    for child in &spec.children {
        plan_widget(state, child, Some(&name), taken, steps)?;
    }

    Ok(())
}

/// Finds a container on a form by name, in the resource file.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `root` - The form's root object.
/// * `name` - The container's name.
///
/// # Returns
///
/// Its object.
///
/// # Errors
///
/// A message for a name not on the form, or a widget that is not a container.
fn container_on_form(file: &FormFile, root: u32, name: &str) -> Result<u32, String> {
    let on_form = descendants(file, root);
    let object = file
        .symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.name == name && on_form.contains(&s.id))
        .map(|s| s.id)
        .ok_or_else(|| format!("`{name}` is not a widget on the form"))?;
    let type_name = file.objects[object as usize].type_name.as_str();

    if structure::is_container_type(type_name) {
        Ok(object)
    } else {
        Err(format!(
            "`{name}` is not a container, so it cannot hold widgets"
        ))
    }
}

/// Returns every object inside an object, not the object itself.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The object.
///
/// # Returns
///
/// The objects, each before its children.
fn descendants(file: &FormFile, object: u32) -> Vec<u32> {
    let mut found = Vec::new();

    for child in file.children(object) {
        if child != NO_OBJECT {
            found.push(child);
            found.extend(descendants(file, child));
        }
    }

    found
}

/// Returns an object's ID symbol's name.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The object.
///
/// # Returns
///
/// The name; `None` when it has none.
fn symbol_of(file: &FormFile, object: u32) -> Option<String> {
    file.symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.id == object)
        .map(|s| s.name.clone())
}

/// Returns the name of a turn's undo step.
///
/// # Arguments
///
/// * `request` - The person's request.
/// * `tool` - The tool's name, used when the request is empty.
///
/// # Returns
///
/// Such as `Assistant: add a Cancel button`.
pub fn undo_name(request: &str, tool: &str) -> String {
    let request = request.trim();

    format!(
        "{UNDO_PREFIX}{}",
        if request.is_empty() { tool } else { request }
    )
}

/// Runs a plan's catalog commands as one group, records them as the call's own undo step, and
/// selects what changed.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `tool` - The tool's name.
/// * `plan` - The plan.
///
/// # Returns
///
/// What changed, with the undo step's name.
///
/// # Errors
///
/// The catalog's message, naming the tool; nothing has changed then.
fn run_plan(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    tool: &str,
    plan: Plan,
) -> ToolReply {
    let (outcomes, applied) = Catalog::new()
        .apply_steps(state, ui, &plan.steps)
        .map_err(|error| format!("`{tool}`: {}", explain(&plan.steps, error)))?;
    let description = undo_name(&plan.request, tool);
    let changed = !applied.is_empty();
    let held = changed && review::is_holding(state);

    if held {
        review::hold_edits(state, tool, &plan.request, applied, &outcomes);
    } else if changed {
        let call = activity::running_call(state);

        activity::record(
            state,
            ui,
            description.clone(),
            &plan.request,
            call,
            applied,
            1,
        );
    }

    select_changes(state, ui, &outcomes);

    let changes: Vec<&Change> = outcomes.iter().flat_map(|o| &o.changes).collect();
    let mut result = json!({
        "undo_step": (changed && !held).then_some(description),
        "changes": changes,
    });

    if held {
        result["review"] = json!(review::WAITING);
    }

    Ok(result)
}

/// Writes a group's error with the command of the failing step, so the message names what was
/// being done, such as `step 3 (widget.set_property): ...`.
///
/// # Arguments
///
/// * `steps` - The group's steps.
/// * `error` - The error.
///
/// # Returns
///
/// The message.
fn explain(steps: &[Step], error: CommandError) -> String {
    match error {
        CommandError::InStep { step, error } if steps.len() > 1 => {
            let command = steps.get(step - 1).map_or("", |s| s.command.as_str());

            format!("step {step} ({command}): {error}")
        }
        CommandError::InStep { error, .. } => error.to_string(),
        error => error.to_string(),
    }
}

/// Selects the widgets a call added or changed on the canvas, and brings the inspector up to
/// date.  The form itself is never selected.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `outcomes` - What the call changed.
fn select_changes(state: &mut ChassisState, ui: &mut Ui<ChassisState>, outcomes: &[Outcome]) {
    let names: Vec<&str> = outcomes
        .iter()
        .flat_map(|outcome| &outcome.changes)
        .filter_map(|change| match change {
            Change::WidgetAdded { name, .. } => Some(name.as_str()),
            Change::PropertyChanged { widget, .. }
            | Change::WidgetMoved { widget, .. }
            | Change::LayoutSet { widget, .. } => Some(widget.as_str()),
            Change::WidgetRenamed { new, .. } => Some(new.as_str()),
            _ => None,
        })
        .collect();

    if names.is_empty() {
        return;
    }

    let Some(form) = state.designer.form() else {
        return;
    };
    let root = form.root();
    let mut selected = Vec::new();

    for name in names {
        if let Some(id) = find_widget(state, name)
            .ok()
            .and_then(|object| form.id(object))
            .filter(|&id| id != root && !selected.contains(&id))
        {
            selected.push(id);
        }
    }

    ui.widgets().set_design_selection(&selected);
    selection::follow(state, ui);
}

/// An assistant's edits as one undo step: a turn's, one call's, or those an **Apply** kept,
/// named for the request.  Applying it again or taking it back builds the form on the canvas
/// from the resource file, so the canvas matches the file whatever the edits did to it.
pub(crate) struct AssistantEdit {
    /// The step's name, such as `Assistant: add a Cancel button`.
    pub(crate) description: String,
    /// The edits, in the order made, shared with the turn the Assistant panel lists, so its
    /// **Undo** can take them back.
    pub(crate) steps: SharedEdits,
    /// The step's flag: `true` while its edits are in the project.
    pub(crate) live: Rc<Cell<bool>>,
    /// The turn whose changes are one undo step, by its position; `None` when this step stays
    /// on its own.
    pub(crate) group: Option<usize>,
    /// The description is the turn's request, not a change's own name.
    pub(crate) named: bool,
}

impl UndoCommand<ChassisState> for AssistantEdit {
    /// Returns the step's name.
    ///
    /// # Returns
    ///
    /// The description.
    fn description(&self) -> String {
        self.description.clone()
    }

    /// Makes every edit of the step again, in order.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn apply(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        self.steps.apply(state, ui);
        self.live.set(true);
        rebuild(state, ui);
    }

    /// Takes every edit of the step back, the last first.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn revert(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        self.steps.revert(state, ui);
        self.live.set(false);
        rebuild(state, ui);
    }

    /// Takes in the edits of the step recorded after it, when both are of one turn whose
    /// changes are grouped.  The other step's edits are left empty.
    ///
    /// # Arguments
    ///
    /// * `next` - The step just recorded.
    ///
    /// # Returns
    ///
    /// `true` when its edits are in this step now.
    fn merge(&mut self, next: &dyn UndoCommand<ChassisState>) -> bool {
        let Some(next) = next.as_any().and_then(|any| any.downcast_ref::<Self>()) else {
            return false;
        };

        if self.group.is_none() || self.group != next.group {
            return false;
        }

        let mut edits = next.steps.0.borrow_mut();

        self.steps.0.borrow_mut().append(&mut edits);

        // A later call may be the first to name the turn's request.
        if next.named {
            self.named = true;
            self.description = next.description.clone();
        }

        true
    }

    /// Lets the step before this one read it in [`merge`](UndoCommand::merge).
    ///
    /// # Returns
    ///
    /// The step.
    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// Builds the open form on the canvas again from the resource file, and brings the window up to
/// date.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub(crate) fn rebuild(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let form = state.status.form.clone();

    app::set_open_form(state, ui, form);
    placement::finish(state, ui);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_an_object_schema_with_a_request() {
        for tool in tools() {
            assert_eq!(tool.schema["type"], "object", "{}", tool.name);
            assert!(!tool.description.is_empty(), "{}", tool.name);

            let required = tool.schema["required"]
                .as_array()
                .cloned()
                .unwrap_or_default();

            assert!(required.contains(&json!("request")), "{}", tool.name);
        }
    }

    #[test]
    fn the_undo_step_is_named_for_the_request() {
        assert_eq!(
            undo_name(" add a Cancel button ", "add_widget"),
            "Assistant: add a Cancel button"
        );
        assert_eq!(undo_name("", "add_widget"), "Assistant: add_widget");
    }

    #[test]
    fn write_tools_are_known_by_name() {
        assert!(is_write_tool("apply_form"));
        assert!(!is_write_tool("get_form"));
    }

    #[test]
    fn a_move_names_only_what_changes() {
        let plan = move_widget(MoveWidgetInput {
            request: "r".into(),
            widget: "OkButton".into(),
            x: Some(4),
            y: None,
            width: None,
            height: None,
            parent: Some("Box".into()),
            index: None,
        });

        assert_eq!(
            plan.steps[0].arguments,
            json!({ "widget": "OkButton", "x": 4, "container": "Box" })
        );
    }

    #[test]
    fn a_string_resource_gets_its_text_and_others_ignore_it() {
        let plan = add_resource(AddResourceInput {
            request: "r".into(),
            kind: ResourceType::Strings,
            name: "HELLO".into(),
            text: Some("Hello".into()),
        });

        assert_eq!(plan.steps.len(), 2);
        assert_eq!(plan.steps[1].command, SET_STRING);

        let plan = add_resource(AddResourceInput {
            request: "r".into(),
            kind: ResourceType::Files,
            name: "NOTES".into(),
            text: Some("ignored".into()),
        });

        assert_eq!(plan.steps.len(), 1);
    }
}
