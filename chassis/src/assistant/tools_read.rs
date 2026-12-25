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

//! # Assistant tools: read the project
//!
//! An assistant can only help with what it can see.  These tools show it the project, and above
//! all the widget types and properties that exist, so it doesn't invent them.  They only read:
//! each takes the application state and the widget cache by shared reference, so none can change
//! anything, and none goes through the undo history.
//!
//! | Tool | Arguments | What it returns |
//! |---|---|---|
//! | `project_info` | none | The package, its resource file, and how many of each resource it has |
//! | `list_forms` | none | Each form: name, ID, root widget, number of widgets, and whether it is open |
//! | `get_form` | [`FormArgs`] | A form's widget tree, whole or from one widget down |
//! | `list_widget_types` | none | Every widget type the palette offers, by section |
//! | `describe_widget_type` | [`TypeArgs`] | One type's properties, defaults, and events |
//! | `get_selection` | none | The widgets selected on the design surface |
//! | `list_resources` | [`ListResourcesArgs`] | The strings, images, icons, or files of the project |
//! | `get_resource` | [`GetResourceArgs`] | One resource, by ID |
//! | `get_build_errors` | none | The compiler errors of the last build |
//! | `read_file` | [`ReadFileArgs`] | A text file, or a folder's entries, in the project or a folder the person listed |
//!
//! Every result is compact JSON.  A form's tree lists only what differs from a new widget of
//! its type (properties) or what exists (events with a handler), and stops `depth` levels below
//! where it starts, so a large form is read one subtree at a time: a node cut short says how many
//! children it has, and `get_form` with that node's name as `root` reads them.
//!
//! The same data is offered as MCP resources, for clients that browse: [`resources`] lists them
//! and `run` reads one with the pseudo tool `resources/read`, each by a `chassis://` address.
//! `chassis://api` is the summary of Pushrod's API for handlers, from the [code
//! tools](super::tools_code).
//!
//! ```mermaid
//! flowchart LR
//!     call[Tool call or resource read] --> run[tools_read::run]
//!     run --> state[ChassisState: project, forms, resources, build errors]
//!     run --> registry[Widget registry: types, properties, events]
//!     run --> cache[Widget cache: the selection]
//!     state --> json[Compact JSON]
//!     registry --> json
//!     cache --> json
//! ```

use std::collections::{HashMap, HashSet};
use std::path::Path;

use pushrod::cache::WidgetCache;
use pushrod::form::{FormFile, FormValue, Property, SymbolKind};
use pushrod::properties::PropertyKind;
use pushrod::registry::{Properties, PropertyValue, WidgetRegistry};
use schemars::JsonSchema;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use super::server::{MARKDOWN, ToolReply};
use super::{policy, tools_code};
use crate::app::{self, ChassisState};
use crate::codegen::wiring::form_handler_names;
use crate::commands::catalog::{NoArgs, json_of};
use crate::designer::layouts::{self, LayoutKind};
use crate::designer::palette::{self, PaletteEntry};
use crate::designer::placement;
use crate::designer::selection;
use crate::designer::structure;
use crate::editors::references::widget_name;
use crate::project::storage::{EntryKind, FolderStorage, ProjectStorage};

/// How many levels below its starting widget `get_form` reads when `depth` is not given.
pub const DEFAULT_DEPTH: u32 = 3;

/// The most bytes of a file resource `get_resource` shows as text.
pub const MAX_TEXT: usize = 8192;

/// The address every MCP resource starts with.
const SCHEME: &str = "chassis://";

/// The pseudo tool that lists the MCP resources.
const LIST_RESOURCES: &str = "resources/list";

/// The pseudo tool that reads one MCP resource.
const READ_RESOURCE: &str = "resources/read";

/// One read-only tool: its name, what it does, and the JSON schema of its arguments.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadTool {
    /// The tool's name, such as `get_form`.
    pub name: &'static str,
    /// What it does, in a sentence or two.
    pub description: &'static str,
    /// The JSON schema of its arguments.
    pub schema: Value,
}

/// The arguments of `get_form`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FormArgs {
    /// The form's name; the open form when left out.
    pub form: Option<String>,
    /// The name of the widget to start from; the form itself when left out.  Use it to read a
    /// large form one subtree at a time.
    pub root: Option<String>,
    /// How many levels to read below the starting widget; 3 when left out.  A widget cut short
    /// has `truncated` and its `child_count`.
    pub depth: Option<u32>,
}

/// The arguments of `describe_widget_type`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TypeArgs {
    /// The type, by its registered name (`pushrod.button`) or its palette name (`Button`),
    /// whatever the case.
    #[serde(rename = "type")]
    pub type_name: String,
}

/// The kinds of resource the tools read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The string table.
    Strings,
    /// The images.
    Images,
    /// The icons.
    Icons,
    /// The bundled files.
    Files,
}

impl Kind {
    /// Every kind, in the order the project drawer lists them.
    const ALL: [Kind; 4] = [Kind::Strings, Kind::Images, Kind::Icons, Kind::Files];

    /// Returns the kind's name in the tools' arguments and results.
    ///
    /// # Returns
    ///
    /// `strings`, `images`, `icons`, or `files`.
    fn word(self) -> &'static str {
        match self {
            Kind::Strings => "strings",
            Kind::Images => "images",
            Kind::Icons => "icons",
            Kind::Files => "files",
        }
    }

    /// Reads a kind from its name.
    ///
    /// # Arguments
    ///
    /// * `word` - Such as `strings`.
    ///
    /// # Returns
    ///
    /// The kind; `None` for any other word.
    fn from_word(word: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|kind| kind.word() == word)
    }
}

/// The arguments of `list_resources`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListResourcesArgs {
    /// Which resources to list; all four kinds when left out.
    pub kind: Option<Kind>,
}

/// The arguments of `get_resource`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetResourceArgs {
    /// The kind of resource.
    pub kind: Kind,
    /// The resource's ID, as `list_resources` shows it.
    pub id: u32,
}

/// The arguments of `read_file`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadFileArgs {
    /// The file or folder: relative to the project's folder, such as `src/main.rs`, or the full
    /// path of one in a folder the person lets assistants reach.
    pub path: String,
}

/// Returns the read-only tools.
///
/// # Returns
///
/// The tools, in the order of the module's table.
pub fn tools() -> Vec<ReadTool> {
    fn tool<T: JsonSchema>(name: &'static str, description: &'static str) -> ReadTool {
        ReadTool {
            name,
            description,
            schema: schemars::schema_for!(T).to_value(),
        }
    }

    vec![
        tool::<NoArgs>(
            "project_info",
            "Reads the open project: its package, resource file, form count, open form, and how many resources it has.",
        ),
        tool::<NoArgs>(
            "list_forms",
            "Lists the forms of the project with their IDs, widget counts, and which one is open.",
        ),
        tool::<FormArgs>(
            "get_form",
            "Reads a form's widget tree: names, types, bounds, the properties that differ from a new widget's, layout, and the events that have handlers. Read a large form by subtree with root and depth.",
        ),
        tool::<NoArgs>(
            "list_widget_types",
            "Lists every widget type that exists, by palette section. Only these types can be added to a form.",
        ),
        tool::<TypeArgs>(
            "describe_widget_type",
            "Describes one widget type: whether it holds other widgets, its properties with kinds and defaults, and its events.",
        ),
        tool::<NoArgs>(
            "get_selection",
            "Reads the widgets selected on the design surface.",
        ),
        tool::<ListResourcesArgs>(
            "list_resources",
            "Lists the project's strings, images, icons, and files with their IDs.",
        ),
        tool::<GetResourceArgs>(
            "get_resource",
            "Reads one string, image, icon, or file by ID.",
        ),
        tool::<NoArgs>(
            "get_build_errors",
            "Lists the compiler errors of the last build, with the form and handler each is in.",
        ),
        tool::<ReadFileArgs>(
            "read_file",
            "Reads a text file, or lists a folder, in the project's folder or another folder the person lets assistants reach. Unsaved edits in Chassis are not in the file.",
        ),
    ]
}

/// Runs a read-only tool, or an MCP resource request, which the server passes on as the pseudo
/// tools `resources/list` and `resources/read`.
///
/// # Arguments
///
/// * `state` - The application state; read, never changed.
/// * `cache` - The widget cache, for the selection; read, never changed.
/// * `name` - The tool's name.
/// * `arguments` - Its arguments, as a JSON object; `null` for none.
///
/// # Returns
///
/// `None` when no read tool has the name, so the caller can look further; otherwise the result as
/// JSON, or a message saying what was wrong.
pub fn run(
    state: &ChassisState,
    cache: &WidgetCache,
    name: &str,
    arguments: &Value,
) -> Option<ToolReply> {
    let reply = match name {
        "project_info" => no_args(arguments).and_then(|()| project_info(state)),
        "list_forms" => no_args(arguments).and_then(|()| list_forms(state)),
        "get_form" => parse(arguments).and_then(|args| get_form(state, args)),
        "list_widget_types" => no_args(arguments).map(|()| list_widget_types()),
        "describe_widget_type" => parse(arguments).and_then(describe_widget_type),
        "get_selection" => no_args(arguments).and_then(|()| get_selection(state, cache)),
        "list_resources" => {
            parse::<ListResourcesArgs>(arguments).and_then(|args| list_resources(state, args.kind))
        }
        "get_resource" => parse(arguments).and_then(|args| get_resource(state, args)),
        "get_build_errors" => no_args(arguments).and_then(|()| get_build_errors(state)),
        "read_file" => parse(arguments).and_then(|args| read_file(state, args)),
        LIST_RESOURCES => Ok(json!(
            resources(state)
                .into_iter()
                .map(|(uri, name, description)| json!({
                    "mimeType": if uri == tools_code::API_URI { MARKDOWN } else { "application/json" },
                    "uri": uri,
                    "name": name,
                    "description": description,
                }))
                .collect::<Vec<_>>()
        )),
        READ_RESOURCE => read_resource(state, cache, arguments),
        _ => return None,
    };

    Some(reply)
}

/// Lists the MCP resources: the same data as the tools, at `chassis://` addresses.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// `(address, name, description)` for the project, the forms, the widget types, the selection,
/// the resources, the build errors, and the summary of Pushrod's API that handlers call.
pub fn resources(state: &ChassisState) -> Vec<(String, String, String)> {
    let mut list = vec![
        entry("project", "Project", "The open project"),
        entry("forms", "Forms", "The forms of the project"),
    ];

    if let Some(file) = &state.resources {
        for form in &file.forms {
            list.push((
                format!("{SCHEME}form/{}", form.name),
                form.name.clone(),
                format!("The widget tree of the form {}", form.name),
            ));
        }
    }

    list.push(entry(
        "widget-types",
        "Widget types",
        "Every widget type that exists",
    ));

    for name in read_registry().names() {
        list.push((
            format!("{SCHEME}widget-type/{name}"),
            name.to_string(),
            format!("The properties and events of {name}"),
        ));
    }

    list.push(entry(
        "selection",
        "Selection",
        "The widgets selected on the design surface",
    ));

    for kind in Kind::ALL {
        list.push((
            format!("{SCHEME}resources/{}", kind.word()),
            format!("Resources: {}", kind.word()),
            format!("The project's {}", kind.word()),
        ));
    }

    list.push(entry(
        "build-errors",
        "Build errors",
        "The compiler errors of the last build",
    ));
    list.push((
        tools_code::API_URI.to_string(),
        "Pushrod API summary".to_string(),
        "The methods of Pushrod's Ui and of the common widgets, for writing handlers".to_string(),
    ));
    list
}

/// Makes the list entry of a fixed address.
///
/// # Arguments
///
/// * `path` - What follows `chassis://`.
/// * `name` - The resource's name.
/// * `description` - What it holds.
///
/// # Returns
///
/// `(address, name, description)`.
fn entry(path: &str, name: &str, description: &str) -> (String, String, String) {
    (
        format!("{SCHEME}{path}"),
        name.to_string(),
        description.to_string(),
    )
}

/// Reads one MCP resource: the tool its address stands for.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `arguments` - An object with the address in `uri`.
///
/// # Returns
///
/// The same JSON the tool returns.
///
/// # Errors
///
/// A message when the address is not one of [`resources`].
fn read_resource(state: &ChassisState, cache: &WidgetCache, arguments: &Value) -> ToolReply {
    let uri = arguments
        .get("uri")
        .and_then(Value::as_str)
        .ok_or("read_resource needs a `uri`")?;
    let path = uri
        .strip_prefix(SCHEME)
        .ok_or_else(|| format!("`{uri}` is not a Chassis resource"))?;
    let (tool, arguments) = match path.split_once('/') {
        None => match path {
            "project" => ("project_info", Value::Null),
            "forms" => ("list_forms", Value::Null),
            "widget-types" => ("list_widget_types", Value::Null),
            "selection" => ("get_selection", Value::Null),
            "build-errors" => ("get_build_errors", Value::Null),
            "api" => return Ok(json!(tools_code::API_SUMMARY)),
            _ => return Err(format!("`{uri}` is not a Chassis resource")),
        },
        Some(("form", form)) => ("get_form", json!({ "form": form })),
        Some(("widget-type", name)) => ("describe_widget_type", json!({ "type": name })),
        Some(("resources", kind)) if Kind::from_word(kind).is_some() => {
            ("list_resources", json!({ "kind": kind }))
        }
        Some(_) => return Err(format!("`{uri}` is not a Chassis resource")),
    };

    run(state, cache, tool, &arguments).unwrap_or_else(|| Err(format!("no tool `{tool}`")))
}

/// Reads a tool's arguments.
///
/// # Arguments
///
/// * `arguments` - The JSON object; `null` for none, which takes every default.
///
/// # Returns
///
/// The arguments.
///
/// # Errors
///
/// A message saying what is wrong with them.
pub(super) fn parse<T: DeserializeOwned>(arguments: &Value) -> Result<T, String> {
    let arguments = if arguments.is_null() {
        json!({})
    } else {
        arguments.clone()
    };

    serde_json::from_value(arguments).map_err(|error| format!("bad arguments: {error}"))
}

/// Checks that a tool without arguments was given none.
///
/// # Arguments
///
/// * `arguments` - The JSON object; `null` for none.
///
/// # Returns
///
/// `Ok(())` when there are none.
///
/// # Errors
///
/// A message when there are arguments.
pub(super) fn no_args(arguments: &Value) -> Result<(), String> {
    parse::<NoArgs>(arguments).map(|_| ())
}

/// Returns the resource file, or says no project is open.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// The file.
///
/// # Errors
///
/// A message when no project is open.
pub(super) fn file_of(state: &ChassisState) -> Result<&FormFile, String> {
    state
        .resources
        .as_ref()
        .ok_or_else(|| "no project is open".to_string())
}

/// Implements `project_info`.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// The package, resource file, forms, and resource counts.
///
/// # Errors
///
/// A message when no project is open.
fn project_info(state: &ChassisState) -> ToolReply {
    let project = state
        .project
        .as_ref()
        .ok_or_else(|| "no project is open".to_string())?;
    let package = project.package();
    let counts = project.resource_counts();

    Ok(json!({
        "name": package.name,
        "version": package.version,
        "resource_file": project.resource_path().map(|path| path.display().to_string()),
        "forms": project.forms().len(),
        "open_form": open_form(state),
        "modified": state.status.modified,
        "resources": {
            "strings": counts.strings,
            "images": counts.images,
            "icons": counts.icons,
            "files": counts.files,
            "menus": counts.menus,
            "alerts": counts.alerts,
        },
    }))
}

/// Returns the name of the form open in the designer.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// The name; `None` when no form is open.
pub(super) fn open_form(state: &ChassisState) -> Option<String> {
    state
        .designer
        .form()
        .map(|form| form.name().to_string())
        .or_else(|| state.editor.form().map(str::to_string))
}

/// Implements `list_forms`.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// One object per form.
///
/// # Errors
///
/// A message when no project is open.
fn list_forms(state: &ChassisState) -> ToolReply {
    let file = file_of(state)?;
    let open = open_form(state);
    let forms: Vec<Value> = file
        .forms
        .iter()
        .map(|form| {
            json!({
                "name": form.name,
                "id": form.id,
                "root": widget_name(file, form.root),
                "widgets": descendants(file, form.root).len(),
                "open": open.as_deref() == Some(form.name.as_str()),
            })
        })
        .collect();

    Ok(json!(forms))
}

/// Returns a widget and everything below it.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `root` - The widget's object number.
///
/// # Returns
///
/// The object numbers, parents before children; the root is first.
pub(super) fn descendants(file: &FormFile, root: u32) -> Vec<u32> {
    let mut found = Vec::new();
    let mut pending = vec![root];

    while let Some(object) = pending.pop() {
        if found.contains(&object) || found.len() > file.objects.len() {
            continue;
        }

        found.push(object);
        pending.extend(file.children(object).into_iter().rev());
    }

    found
}

/// What `get_form` needs while it writes the tree.
struct Tree<'a> {
    /// The resource file.
    file: &'a FormFile,
    /// The widget registry.
    registry: WidgetRegistry,
    /// The events with a handler in the form's code: the handler's name and event, by object.
    events: HashMap<u32, Vec<(String, String)>>,
    /// What a new widget of each type holds, by type, found when first needed: the properties
    /// that must be given, and the others' values.
    defaults: HashMap<String, Defaults>,
}

/// What a new widget of a type holds.
#[derive(Default)]
struct Defaults {
    /// The properties a widget cannot be made without; they are always listed.
    required: HashSet<String>,
    /// The value of each property of a new widget.
    values: HashMap<String, Value>,
}

impl Tree<'_> {
    /// Finds what a new widget of a type holds.
    ///
    /// # Arguments
    ///
    /// * `type_name` - The registered type name.
    ///
    /// # Returns
    ///
    /// The defaults; empty for a type that cannot be made.
    fn defaults(&mut self, type_name: &str) -> &Defaults {
        if !self.defaults.contains_key(type_name) {
            let found = defaults_of(&self.registry, type_name);

            self.defaults.insert(type_name.to_string(), found);
        }

        &self.defaults[type_name]
    }

    /// Writes one widget and, down to a depth, what is below it.
    ///
    /// # Arguments
    ///
    /// * `object` - The widget's object number.
    /// * `name` - The widget's name.
    /// * `depth` - How many levels to write below this widget.
    ///
    /// # Returns
    ///
    /// The widget as a JSON object.
    fn node(&mut self, object: u32, name: String, depth: u32) -> Value {
        let file = self.file;
        let record = &file.objects[object as usize];
        let mut node = Map::new();
        let mut properties = Map::new();

        node.insert("name".into(), json!(name));
        node.insert("type".into(), json!(record.type_name));
        node.insert("x".into(), json!(record.x));
        node.insert("y".into(), json!(record.y));
        node.insert("width".into(), json!(record.width));
        node.insert("height".into(), json!(record.height));

        for property in &record.properties {
            match property {
                Property::Named { name, value } => {
                    let value = form_value_json(value);
                    let defaults = self.defaults(&record.type_name);

                    if defaults.required.contains(name) || defaults.values.get(name) != Some(&value)
                    {
                        properties.insert(name.clone(), value);
                    }
                }
                Property::ChildLayout(child) => {
                    node.insert(
                        "child_layout".into(),
                        json!({
                            "stretch": child.stretch,
                            "horizontal": child.horizontal,
                            "vertical": child.vertical,
                            "margins": child.margins,
                            "cell": child.cell,
                        }),
                    );
                }
                _ => {}
            }
        }

        let layout = layouts::kind_of(file, object);

        if layout != LayoutKind::None {
            let params = record
                .properties
                .iter()
                .find_map(|property| match property {
                    Property::Layout(spec) => Some(spec.params.clone()),
                    _ => None,
                });

            node.insert(
                "layout".into(),
                json!({ "kind": layout.name(), "params": params.unwrap_or_default() }),
            );
        }

        if !properties.is_empty() {
            node.insert("properties".into(), Value::Object(properties));
        }

        if let Some(events) = self.events.get(&object) {
            node.insert(
                "events".into(),
                json!(
                    events
                        .iter()
                        .map(|(event, handler)| json!({ "event": event, "handler": handler }))
                        .collect::<Vec<_>>()
                ),
            );
        }

        let children = file.children(object);

        if depth == 0 && !children.is_empty() {
            node.insert("truncated".into(), json!(true));
            node.insert("child_count".into(), json!(children.len()));
        } else if !children.is_empty() {
            let children: Vec<Value> = children
                .into_iter()
                .map(|child| self.node(child, widget_name(file, child), depth - 1))
                .collect();

            node.insert("children".into(), json!(children));
        }

        Value::Object(node)
    }
}

/// Finds what a new widget of a type holds.
///
/// # Arguments
///
/// * `registry` - The widget registry.
/// * `type_name` - The registered type name.
///
/// # Returns
///
/// The defaults; empty for a type that cannot be made.
fn defaults_of(registry: &WidgetRegistry, type_name: &str) -> Defaults {
    let (given, required) = starting(registry, type_name);

    match registry.create(type_name, &given) {
        Ok(widget) => Defaults {
            required,
            values: widget
                .properties()
                .into_iter()
                .map(|property| (property.name, json_of(&property.value)))
                .collect(),
        },
        Err(_) => Defaults::default(),
    }
}

/// Writes a stored property value as JSON.  A color is `#rrggbb`; a reference to a resource is an
/// object naming its kind and ID, such as `{"string": 3}`.
///
/// # Arguments
///
/// * `value` - The stored value.
///
/// # Returns
///
/// The JSON value.
fn form_value_json(value: &FormValue) -> Value {
    match value {
        FormValue::Bool(b) => json_of(&PropertyValue::Bool(*b)),
        FormValue::Int(n) => json_of(&PropertyValue::Int(*n)),
        FormValue::Float(x) => json_of(&PropertyValue::Float(*x)),
        FormValue::Text(text) => json_of(&PropertyValue::Text(text.clone())),
        FormValue::Color(color) => json_of(&PropertyValue::Color(*color)),
        FormValue::Image(n) => json!({ "image": n }),
        FormValue::String(id) => json!({ "string": id }),
        FormValue::ImageResource(id) => json!({ "image_resource": id }),
        FormValue::IconResource(id) => json!({ "icon_resource": id }),
        _ => Value::Null,
    }
}

/// Implements `get_form`.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `args` - Which form, where to start, and how deep.
///
/// # Returns
///
/// The tree, as one JSON object.
///
/// # Errors
///
/// A message for no project, no form, an unknown form, or a widget not in the form.
fn get_form(state: &ChassisState, args: FormArgs) -> ToolReply {
    let file = file_of(state)?;
    let name = args
        .form
        .or_else(|| open_form(state))
        .ok_or("no form is open; give `form`")?;
    let form = file.form(&name).ok_or_else(|| {
        let names: Vec<&str> = file.forms.iter().map(|f| f.name.as_str()).collect();

        format!("no form named `{name}`; the forms are {}", names.join(", "))
    })?;
    let (start, start_name) = match &args.root {
        Some(root) if *root != form.name => {
            let object = file
                .symbols
                .iter()
                .find(|s| s.kind == SymbolKind::Id && s.name == *root)
                .map(|s| s.id)
                .filter(|object| descendants(file, form.root).contains(object))
                .ok_or_else(|| format!("no widget named `{root}` in the form `{name}`"))?;

            (object, root.clone())
        }
        _ => (form.root, form.name.clone()),
    };
    let registry = read_registry();
    let known: HashSet<&str> = state
        .project
        .as_ref()
        .map(|project| {
            project
                .handlers_for(&name)
                .map(|h| h.name.as_str())
                .collect()
        })
        .unwrap_or_default();
    let mut events: HashMap<u32, Vec<(String, String)>> = HashMap::new();

    for (object, handler, wiring) in form_handler_names(file, &registry, form.root) {
        if known.contains(handler.as_str()) {
            events
                .entry(object)
                .or_default()
                .push((wiring.event, handler));
        }
    }

    let mut tree = Tree {
        file,
        registry,
        events,
        defaults: HashMap::new(),
    };
    let mut result = tree.node(start, start_name, args.depth.unwrap_or(DEFAULT_DEPTH));

    if let Some(object) = result.as_object_mut() {
        object.insert("form".into(), json!(name));
    }

    Ok(result)
}

/// The registry the read tools describe: the standard widgets the palette offers, and the
/// extra widgets of `pushrod-extra-widgets`.
///
/// # Returns
///
/// A new registry.
fn read_registry() -> WidgetRegistry {
    let mut registry = app::registry();

    pushrod_extra_widgets::register(&mut registry);
    registry
}

/// Implements `list_widget_types`.
///
/// # Returns
///
/// The palette's sections, each with its types' registered names and palette names.
fn list_widget_types() -> Value {
    let groups: Vec<Value> = palette::groups(&read_registry())
        .into_iter()
        .map(|group| {
            json!({
                "section": group.category.title(),
                "types": group
                    .entries
                    .iter()
                    .map(|entry| json!({ "type": entry.type_name, "name": entry.name }))
                    .collect::<Vec<_>>(),
            })
        })
        .collect();

    json!(groups)
}

/// Implements `describe_widget_type`.
///
/// # Arguments
///
/// * `args` - The type.
///
/// # Returns
///
/// The type's section, whether it holds widgets, its properties, and its events.
///
/// # Errors
///
/// A message naming the nearest types when none has the name.
fn describe_widget_type(args: TypeArgs) -> ToolReply {
    let registry = read_registry();
    let entries: Vec<PaletteEntry> = palette::groups(&registry)
        .into_iter()
        .flat_map(|group| group.entries)
        .collect();
    let wanted = args.type_name.trim().to_lowercase();
    let entry = entries
        .iter()
        .find(|entry| {
            entry.type_name.to_lowercase() == wanted || entry.name.to_lowercase() == wanted
        })
        .ok_or_else(|| {
            format!(
                "`{}` is not a widget type; `list_widget_types` shows the ones that exist",
                args.type_name
            )
        })?;
    let display = entry.name.clone();
    let (given, _) = starting(&registry, &entry.type_name);
    let properties = match registry.create(&entry.type_name, &given) {
        Ok(widget) => widget
            .properties()
            .into_iter()
            .map(|property| {
                json!({
                    "name": property.name,
                    "kind": kind_word(property.kind),
                    "default": json_of(&property.value),
                })
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    let events: Vec<Value> = registry
        .events(&entry.type_name)
        .unwrap_or_default()
        .iter()
        .map(|event| {
            json!({
                "name": event.name,
                "description": event.description,
                "default": event.is_default,
                "payload": event
                    .payload
                    .iter()
                    .map(|field| json!({ "name": field.name, "type": field.type_name }))
                    .collect::<Vec<_>>(),
            })
        })
        .collect();

    Ok(json!({
        "type": entry.type_name,
        "name": display,
        "section": entry.category.title(),
        "container": structure::is_container_type(&entry.type_name)
            || LayoutKind::of_type(&entry.type_name).is_some(),
        "properties": properties,
        "events": events,
    }))
}

/// Gives the properties a type cannot be made without, so a fresh widget of it can be asked what
/// it holds.
///
/// # Arguments
///
/// * `registry` - The widget registry.
/// * `type_name` - The registered type name.
///
/// # Returns
///
/// The properties to make a widget with, and their names.
fn starting(registry: &WidgetRegistry, type_name: &str) -> (Properties, HashSet<String>) {
    let mut given = Properties::new();
    let mut names = HashSet::new();
    let display = PaletteEntry::of(type_name).name;

    if let Ok((required, _)) = placement::starting_properties(registry, type_name, &display) {
        for (name, text) in required {
            names.insert(name.clone());
            given.set(name, PropertyValue::Text(text));
        }
    }

    (given, names)
}

/// Returns what a kind of property is called in the results.
///
/// # Arguments
///
/// * `kind` - The property's kind.
///
/// # Returns
///
/// `bool`, `int`, `float`, `text`, or `color`.
fn kind_word(kind: PropertyKind) -> &'static str {
    match kind {
        PropertyKind::Bool => "bool",
        PropertyKind::Int => "int",
        PropertyKind::Float => "float",
        PropertyKind::Color => "color",
        _ => "text",
    }
}

/// Implements `get_selection`.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
///
/// # Returns
///
/// The selected widgets, and the rectangle around them; an empty list when nothing is selected.
///
/// # Errors
///
/// A message when no project is open.
fn get_selection(state: &ChassisState, cache: &WidgetCache) -> ToolReply {
    let file = file_of(state)?;
    let Some(form) = state.designer.form() else {
        return Ok(json!({ "form": null, "widgets": [] }));
    };
    let widgets: Vec<Value> = cache
        .design_selection()
        .iter()
        .filter_map(|&id| selection::object_of(file, form, id))
        .map(|object| {
            let record = &file.objects[object as usize];

            json!({
                "name": widget_name(file, object),
                "type": record.type_name,
            })
        })
        .collect();
    let bounds = selection::current(cache, state).map(|summary| {
        json!({
            "x": summary.bounds.x,
            "y": summary.bounds.y,
            "width": summary.bounds.w,
            "height": summary.bounds.h,
        })
    });

    Ok(json!({ "form": form.name(), "widgets": widgets, "bounds": bounds }))
}

/// Implements `list_resources`.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `kind` - The kind to list; `None` for all.
///
/// # Returns
///
/// One object per resource: its kind, ID, and name.
///
/// # Errors
///
/// A message when no project is open.
fn list_resources(state: &ChassisState, kind: Option<Kind>) -> ToolReply {
    let resources = &file_of(state)?.resources;
    let mut list = Vec::new();

    for wanted in Kind::ALL
        .into_iter()
        .filter(|k| kind.is_none_or(|w| w == *k))
    {
        let mut add = |id: u32, name: &str| {
            list.push(json!({ "kind": wanted.word(), "id": id, "name": name }));
        };

        match wanted {
            Kind::Strings => resources.strings.iter().for_each(|r| add(r.id, &r.name)),
            Kind::Images => resources.images.iter().for_each(|r| add(r.id, &r.name)),
            Kind::Icons => resources.icons.iter().for_each(|r| add(r.id, &r.name)),
            Kind::Files => resources.files.iter().for_each(|r| add(r.id, &r.name)),
        }
    }

    Ok(json!(list))
}

/// Implements `get_resource`.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `args` - The kind and ID.
///
/// # Returns
///
/// The resource: a string's text and translations, an image's size and format, an icon's images
/// and caption, a file's type, size, and (when short text) contents.
///
/// # Errors
///
/// A message when no project is open or no resource has the ID.
fn get_resource(state: &ChassisState, args: GetResourceArgs) -> ToolReply {
    let resources = &file_of(state)?.resources;
    let missing = || format!("no {} with the ID {}", args.kind.word(), args.id);
    let image_name = |id: u32| resources.images.get(id).map(|image| image.name.clone());

    match args.kind {
        Kind::Strings => {
            let string = resources.strings.get(args.id).ok_or_else(missing)?;
            let translations: Map<String, Value> = resources
                .translations
                .iter()
                .filter_map(|t| Some((t.language.clone(), json!(t.strings.get(&args.id)?))))
                .collect();

            Ok(json!({
                "kind": "strings",
                "id": string.id,
                "name": string.name,
                "value": string.value,
                "translations": translations,
            }))
        }
        Kind::Images => {
            let image = resources.images.get(args.id).ok_or_else(missing)?;

            Ok(json!({
                "kind": "images",
                "id": image.id,
                "name": image.name,
                "bytes": image.value.len(),
                "format": image_format(&image.value),
            }))
        }
        Kind::Icons => {
            let icon = resources.icons.get(args.id).ok_or_else(missing)?;

            Ok(json!({
                "kind": "icons",
                "id": icon.id,
                "name": icon.name,
                "image": { "id": icon.value.image, "name": image_name(icon.value.image) },
                "mask": icon.value.mask,
                "selected": icon.value.selected,
                "caption": icon.value.caption,
            }))
        }
        Kind::Files => {
            let file = resources.files.get(args.id).ok_or_else(missing)?;
            let mut result = json!({
                "kind": "files",
                "id": file.id,
                "name": file.name,
                "mime": file.value.mime,
                "bytes": file.value.data.len(),
            });

            if file.value.data.len() <= MAX_TEXT
                && let Ok(text) = std::str::from_utf8(&file.value.data)
            {
                result["text"] = json!(text);
            }

            Ok(result)
        }
    }
}

/// Implements `read_file`.  Where it may look is the
/// [policy](policy::AssistantPolicy::folder_of)'s to say; a link that leads out of the folder is
/// refused too.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `args` - The path.
///
/// # Returns
///
/// A file's path, size, and (when short text) contents; or a folder's entries.
///
/// # Errors
///
/// A message when no project is open, the path is outside the folders the tools may reach, or
/// it can't be read.
fn read_file(state: &ChassisState, args: ReadFileArgs) -> ToolReply {
    let project = state.project.as_ref().ok_or("no project is open")?;
    let path = Path::new(args.path.trim());
    let (folder, rel) = policy::of(state).folder_of(project.root(), path)?;
    let storage = FolderStorage::new(folder);
    let failed = |error: std::io::Error| format!("`{}`: {error}", args.path);

    if !storage.stays_inside(&rel) {
        return Err(policy::outside(path));
    }

    if storage.is_dir(&rel) {
        let entries: Vec<Value> = storage
            .list(&rel)
            .map_err(failed)?
            .into_iter()
            .map(|entry| {
                json!({
                    "name": entry.path.file_name().unwrap_or_default().to_string_lossy(),
                    "folder": entry.kind == EntryKind::Folder,
                })
            })
            .collect();

        return Ok(json!({ "path": args.path, "entries": entries }));
    }

    let bytes = storage.info(&rel).map_err(failed)?.len;
    let mut result = json!({ "path": args.path, "bytes": bytes });

    if bytes > MAX_TEXT as u64 {
        result["note"] = json!(format!("longer than {MAX_TEXT} bytes, so not shown"));
    } else {
        match String::from_utf8(storage.read(&rel).map_err(failed)?) {
            Ok(text) => result["text"] = json!(text),
            Err(_) => result["note"] = json!("not text, so not shown"),
        }
    }

    Ok(result)
}

/// Names the format of an encoded image from its first bytes.
///
/// # Arguments
///
/// * `data` - The encoded image.
///
/// # Returns
///
/// `png`, `jpeg`, `gif`, `bmp`, or `unknown`.
fn image_format(data: &[u8]) -> &'static str {
    match data {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xFF, 0xD8, 0xFF, ..] => "jpeg",
        [b'G', b'I', b'F', ..] => "gif",
        [b'B', b'M', ..] => "bmp",
        _ => "unknown",
    }
}

/// Implements `get_build_errors`.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// One object per error of the last build: file, line, column, code, message, and the form and
/// handler it is in, when it is in one.
///
/// # Errors
///
/// Never; the signature matches the other tools'.
pub(super) fn get_build_errors(state: &ChassisState) -> ToolReply {
    let file = state.resources.as_ref();
    let errors: Vec<Value> = state
        .build
        .errors
        .iter()
        .map(|entry| {
            let form = entry.form.and_then(|id| {
                file?
                    .forms
                    .iter()
                    .find(|form| form.id == id)
                    .map(|form| form.name.clone())
            });

            json!({
                "file": entry.error.file.display().to_string(),
                "line": entry.error.line,
                "column": entry.error.column,
                "code": entry.error.code,
                "message": entry.error.message,
                "form": form,
                "handler": entry.handler,
            })
        })
        .collect();

    Ok(json!(errors))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_an_object_schema_and_a_description() {
        let tools = tools();
        let names: HashSet<_> = tools.iter().map(|tool| tool.name).collect();

        assert_eq!(names.len(), tools.len());

        for tool in tools {
            assert_eq!(tool.schema.get("type"), Some(&json!("object")));
            assert!(!tool.description.is_empty());
        }
    }

    #[test]
    fn a_kind_is_read_from_its_word() {
        for kind in Kind::ALL {
            assert_eq!(Kind::from_word(kind.word()), Some(kind));
        }

        assert_eq!(Kind::from_word("forms"), None);
    }

    #[test]
    fn images_are_told_by_their_first_bytes() {
        assert_eq!(image_format(&[0x89, b'P', b'N', b'G', 0]), "png");
        assert_eq!(image_format(&[0xFF, 0xD8, 0xFF, 0]), "jpeg");
        assert_eq!(image_format(b"hello"), "unknown");
    }

    #[test]
    fn a_widget_type_is_described_whatever_its_case() {
        let reply = describe_widget_type(TypeArgs {
            type_name: "BUTTON".into(),
        })
        .unwrap();

        assert_eq!(reply["type"], "pushrod.button");
        assert!(reply["properties"].as_array().unwrap().len() > 1);
        assert!(
            describe_widget_type(TypeArgs {
                type_name: "Nonesuch".into()
            })
            .is_err()
        );
    }
}
