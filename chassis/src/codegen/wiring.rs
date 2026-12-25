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

//! # Event wiring generation
//!
//! Connects the developer's handlers to the engine without registration code.  A handler is a
//! function in `src/forms/<form>.rs` named `on_<widget>_<event>` in snake case, such as
//! `on_ok_button_clicked` for the `Clicked` event of the widget whose ID symbol is `OK_BUTTON`.
//! [`generate_wiring`] finds those functions, matches each to its widget and event through the
//! widget registry's event metadata, and writes `src/generated/<form>_wiring.rs`:
//!
//! ```text
//! pub fn wire(engine: &mut Engine<AppState>, form: &FormHandle) {
//!     if let Some(id) = form.widget(ids::main_window::OK_BUTTON) {
//!         engine.on_click(id, on_ok_button_clicked);
//!     }
//! }
//! ```
//!
//! The output depends only on the form file, the handler names, and the registry, and entries are
//! sorted, so the same input always gives the same file.  Functions whose names match no widget
//! and event (helpers) are left alone.
//!
//! **Custom checks.**  Each custom check the form's validators name gets a function in the same
//! file, `check_<name>` in snake case ([`check_function`]), and the wiring binds the check to it:
//!
//! ```text
//! if let Some(validation) = engine.widgets().validation_mut(form.root()) {
//!     validation.bind_custom("strong", check_strong);
//! }
//! ```
//!
//! The wiring imports every such function, so a missing one stops the build, and a check is never
//! left without a function.  Saving adds a stub for a new check ([`insert_check_stubs`]), as
//! choosing an event adds a handler.  Checks named `chassis.` ([`CHASSIS_CHECK_PREFIX`]) belong
//! to forms made from structs, whose generated binding binds them.
//!
//! **Property bindings.**  When the form's code has the function the inspector's bind buttons
//! write ([`bindings`](crate::inspector::bindings)), `bind_properties`, the wiring calls it last
//! ([`has_bindings`]):
//!
//! ```text
//! bind_properties(engine, form);
//! ```
//!
//! **Common actions.**  When a form's code calls the generated `common_actions` module, which the
//! Events tab's common actions write ([`behaviors`](crate::inspector::behaviors)), every wiring
//! first tells it which form the window shows, so a handler can find the form's widgets:
//!
//! ```text
//! super::common_actions::remember(engine, form);
//! ```

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use pushrod::file_dialog::FileChooserStyle;
use pushrod::form::{FormFile, Property, SymbolKind};
use pushrod::registry::WidgetRegistry;

use super::{insert_handler_stub, write_generated};
use crate::inspector::behaviors::{MODULE as COMMON_ACTIONS, uses_common_actions};
use crate::inspector::bindings::FUNCTION as BINDINGS_FUNCTION;
use crate::project::{GENERATED_DIR, Project, ProjectError, form_module};

/// One handler matched to a widget and event.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Wiring {
    /// The handler function's name.
    pub handler: String,
    /// The widget's constant in the generated ID module, such as `OK_BUTTON`.
    pub widget: String,
    /// The event's name, such as `Clicked`.
    pub event: String,
    /// The engine registration method, such as `on_click`.
    pub callback: String,
}

/// The prefix of the custom checks Chassis names itself, for forms made from structs; their
/// binding files bind them, so the wiring leaves them alone.
pub const CHASSIS_CHECK_PREFIX: &str = "chassis.";

/// The kind code a form file stores for a custom check.
const CUSTOM_KIND: u8 = 5;

/// One custom check matched to the function the wiring binds it to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CheckWiring {
    /// The check's name, as the form file stores it.
    pub name: String,
    /// The function's name, such as `check_strong`.
    pub function: String,
}

/// Returns the name of the function a custom check is bound to.
///
/// # Arguments
///
/// * `name` - The check's name, such as `strong` or `Strong Password`.
///
/// # Returns
///
/// `check_` and the name in snake case, such as `check_strong_password`; `None` when the name has
/// no letter or digit.
pub fn check_function(name: &str) -> Option<String> {
    let words = form_module(name);

    (!words.is_empty()).then(|| format!("check_{words}"))
}

/// Writes the stub of a custom check's function, which accepts nothing until it is filled in.
///
/// # Arguments
///
/// * `check` - The check's name.
/// * `function` - The function's name, from [`check_function`].
///
/// # Returns
///
/// The function's source.
pub fn check_stub(check: &str, function: &str) -> String {
    let doc = format!("/// The custom check {check:?}: returns `true` when `value` is acceptable.");
    let body =
        "    // Nothing is accepted until this check is written.\n    let _ = value;\n    false";

    format!("{doc}\npub fn {function}(value: &str) -> bool {{\n{body}\n}}")
}

/// Lists the custom checks the validators of one form name, leaving out Chassis's own
/// ([`CHASSIS_CHECK_PREFIX`]).
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `root` - The form's root object.
///
/// # Returns
///
/// Each name once, sorted.
pub fn custom_checks(file: &FormFile, root: u32) -> Vec<String> {
    let mut names: Vec<String> = form_objects(file, root)
        .into_iter()
        .filter_map(|number| file.objects.get(number as usize))
        .flat_map(|object| object.properties.iter())
        .filter_map(|property| match property {
            Property::Validator(record)
                if record.kind == CUSTOM_KIND && !record.text.starts_with(CHASSIS_CHECK_PREFIX) =>
            {
                Some(record.text.clone())
            }
            _ => None,
        })
        .collect();

    names.sort();
    names.dedup();
    names
}

/// Matches a form's custom checks to the functions the wiring binds them to.  The functions need
/// not exist yet: the wiring names them anyway, so a missing one stops the build.
///
/// # Arguments
///
/// * `project` - The project; its resource file and handler files are read.
/// * `form` - The form's name in the resource file.
///
/// # Returns
///
/// One [`CheckWiring`] per check, sorted by check name.
///
/// # Errors
///
/// [`ProjectError::Handlers`] if the project has no resource file or no such form, a check's name
/// cannot name a function, two checks would share one function, or the function is not `pub`.
pub fn match_checks(project: &Project, form: &str) -> Result<Vec<CheckWiring>, ProjectError> {
    let file: &FormFile = project.resource_file().ok_or_else(|| {
        fail(
            project,
            form,
            "the project has no resource file".to_string(),
        )
    })?;
    let Some(entry) = file.forms.iter().find(|f| f.name == form) else {
        return Err(fail(
            project,
            form,
            "the project has no such form".to_string(),
        ));
    };
    let mut out: Vec<CheckWiring> = Vec::new();

    for name in custom_checks(file, entry.root) {
        let Some(function) = check_function(&name) else {
            return Err(fail(
                project,
                form,
                format!("the custom check {name:?} cannot name a function; rename it"),
            ));
        };

        if let Some(other) = out.iter().find(|c| c.function == function) {
            return Err(fail(
                project,
                form,
                format!(
                    "the custom checks {:?} and {name:?} would both use `{function}`; rename one",
                    other.name
                ),
            ));
        }

        if let Some(handler) = project.handlers_for(form).find(|h| h.name == function)
            && !handler.signature.trim_start().starts_with("pub")
        {
            return Err(fail(
                project,
                form,
                format!("`{function}` must be `pub` so the generated wiring can use it"),
            ));
        }

        out.push(CheckWiring { name, function });
    }

    Ok(out)
}

/// Adds a stub ([`check_stub`]) to a form's handler file for each custom check that has no
/// function yet, leaving every existing byte as it was.  A form with no handler file is left
/// alone: its wiring names the functions, so the build says what is missing.
///
/// # Arguments
///
/// * `project` - The project, which is reloaded after each stub.
/// * `form` - The form's name in the resource file.
///
/// # Returns
///
/// The names of the functions added.
///
/// # Errors
///
/// The errors of [`match_checks`] and [`insert_handler_stub`].
pub fn insert_check_stubs(project: &mut Project, form: &str) -> Result<Vec<String>, ProjectError> {
    let has_file = project
        .forms()
        .iter()
        .find(|f| f.name == form)
        .is_some_and(|f| project.has_file(&f.handler_file));

    if !has_file {
        return Ok(Vec::new());
    }

    let mut added = Vec::new();

    for check in match_checks(project, form)? {
        if project.handlers_for(form).any(|h| h.name == check.function) {
            continue;
        }

        added.push(insert_handler_stub(
            project,
            form,
            &check_stub(&check.name, &check.function),
        )?);
    }

    Ok(added)
}

/// Returns the object numbers of a form: its root and everything under it.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `root` - The form's root object.
///
/// # Returns
///
/// The objects, parents before their children.
fn form_objects(file: &FormFile, root: u32) -> Vec<u32> {
    let mut objects = vec![root];
    let mut at = 0;

    while let Some(&object) = objects.get(at) {
        objects.extend(file.children(object));
        at += 1;
    }

    objects
}

/// Returns the project-relative path of a form's wiring file.
///
/// # Arguments
///
/// * `form` - The form's name in the resource file.
///
/// # Returns
///
/// `src/generated/<form module>_wiring.rs`.
pub fn wiring_path(form: &str) -> PathBuf {
    Path::new(GENERATED_DIR).join(format!("{}_wiring.rs", form_module(form)))
}

/// Builds an error that names the form's handler file.
///
/// # Arguments
///
/// * `project` - The project.
/// * `form` - The form's name.
/// * `message` - What is wrong.
///
/// # Returns
///
/// The error.
fn fail(project: &Project, form: &str, message: String) -> ProjectError {
    let path = project
        .forms()
        .iter()
        .find(|f| f.name == form)
        .map(|f| f.handler_file.clone())
        .unwrap_or_else(|| PathBuf::from(GENERATED_DIR));

    ProjectError::Handlers { path, message }
}

/// Lists every handler name a resource file's widgets can have: one per widget with an ID symbol
/// and event of its type.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `registry` - The widget registry that knows each widget type's events.
///
/// # Returns
///
/// `(object number, handler name, wiring)` for each, such as `on_ok_button_clicked` for the
/// `Clicked` event of `OK_BUTTON`.  The wiring's own `handler` is empty until a function matches.
pub fn handler_names(file: &FormFile, registry: &WidgetRegistry) -> Vec<(u32, String, Wiring)> {
    let mut names = Vec::new();

    for symbol in file.symbols.iter().filter(|s| s.kind == SymbolKind::Id) {
        let Some(events) = file
            .objects
            .get(symbol.id as usize)
            .and_then(|object| registry.all_events(&object.type_name))
        else {
            continue;
        };
        let widget = form_module(&symbol.name);

        for event in events {
            names.push((
                symbol.id,
                format!("on_{widget}_{}", form_module(event.name)),
                Wiring {
                    handler: String::new(),
                    widget: widget.to_ascii_uppercase(),
                    event: event.name.to_string(),
                    callback: event.callback.unwrap_or_default().to_string(),
                },
            ));
        }
    }

    names
}

/// Lists every handler name one form's widgets can have, as [`handler_names`] does for all.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `registry` - The widget registry that knows each widget type's events.
/// * `root` - The form's root object.
///
/// # Returns
///
/// `(object number, handler name, wiring)` for each.
pub fn form_handler_names(
    file: &FormFile,
    registry: &WidgetRegistry,
    root: u32,
) -> Vec<(u32, String, Wiring)> {
    let objects = form_objects(file, root);

    handler_names(file, registry)
        .into_iter()
        .filter(|(object, ..)| objects.contains(object))
        .collect()
}

/// Matches a form's handlers to its widgets' events.  A handler named after a widget of another
/// form matches nothing: the form's generated IDs have no constant for it.
///
/// # Arguments
///
/// * `project` - The project; its resource file and handler files are read.
/// * `registry` - The widget registry that knows each widget type's events.
/// * `form` - The form's name in the resource file.
///
/// # Returns
///
/// One [`Wiring`] per matched handler, sorted by handler name.
///
/// # Errors
///
/// [`ProjectError::Handlers`] if the project has no resource file or no such form, a handler is
/// not `pub`, a name matches two widget and event pairs, or it names an event the engine only
/// delivers through `Engine::on_event` (it has no registration method).
pub fn match_handlers(
    project: &Project,
    registry: &WidgetRegistry,
    form: &str,
) -> Result<Vec<Wiring>, ProjectError> {
    let file: &FormFile = project.resource_file().ok_or_else(|| {
        fail(
            project,
            form,
            "the project has no resource file".to_string(),
        )
    })?;

    let Some(entry) = file.forms.iter().find(|f| f.name == form) else {
        return Err(fail(
            project,
            form,
            "the project has no such form".to_string(),
        ));
    };

    let mut candidates: Vec<(String, Wiring)> = form_handler_names(file, registry, entry.root)
        .into_iter()
        .map(|(_, name, wiring)| (name, wiring))
        .collect();

    candidates.sort();
    candidates.dedup();

    let mut out = Vec::new();

    for handler in project.handlers_for(form) {
        let mut found: Vec<&Wiring> = candidates
            .iter()
            .filter(|(name, _)| *name == handler.name)
            .map(|(_, w)| w)
            .collect();

        found.dedup();

        let Some(first) = found.first() else {
            continue;
        };

        if found.len() > 1 {
            return Err(fail(
                project,
                form,
                format!(
                    "`{}` could be wired to more than one widget or event",
                    handler.name
                ),
            ));
        }

        if first.callback.is_empty() {
            return Err(fail(
                project,
                form,
                format!(
                    "`{}` names the {} event, which has no registration method; handle it with Engine::on_event",
                    handler.name, first.event
                ),
            ));
        }

        if !handler.signature.trim_start().starts_with("pub") {
            return Err(fail(
                project,
                form,
                format!(
                    "`{}` must be `pub` so the generated wiring can use it",
                    handler.name
                ),
            ));
        }

        out.push(Wiring {
            handler: handler.name.clone(),
            ..(*first).clone()
        });
    }

    out.sort();

    // Two events can share one registration method (focus gained and lost both use
    // `on_focus_change`); wiring both would register that method twice and fire each handler on
    // both events.
    let mut used: HashMap<(&str, &str), &str> = HashMap::new();

    for w in &out {
        if let Some(first) = used.insert((&w.widget, &w.callback), &w.handler) {
            return Err(fail(
                project,
                form,
                format!(
                    "`{first}` and `{}` both use `Engine::{}` on `{}`; keep one",
                    w.handler, w.callback, w.widget
                ),
            ));
        }
    }

    Ok(out)
}

/// Generates the Rust source of a form's wiring file, before formatting.
///
/// # Arguments
///
/// * `project` - The project; its resource file and handler files are read.
/// * `registry` - The widget registry that knows each widget type's events.
/// * `form` - The form's name in the resource file.
///
/// # Returns
///
/// The source text of `src/generated/<form>_wiring.rs`.
///
/// # Errors
///
/// The errors of [`match_handlers`] and [`match_checks`].
pub fn generate_wiring(
    project: &Project,
    registry: &WidgetRegistry,
    form: &str,
) -> Result<String, ProjectError> {
    let wiring = match_handlers(project, registry, form)?;
    let checks = match_checks(project, form)?;
    let bindings = has_bindings(project, form);
    let remember = uses_common_actions(project);
    let module = form_module(form);
    let mut out = format!(
        "// Generated by Chassis from the form `{}`.  Do not edit: this file is rewritten in full.\n\n",
        form.replace(['\n', '\r'], " ")
    );

    // The project's file chooser setting, when it is not Pushrod's default.
    let native = project.package().file_chooser == FileChooserStyle::NativeWhereAvailable;
    let file_dialog = if native {
        "use pushrod::file_dialog::FileChooserStyle;\n"
    } else {
        ""
    };
    let choose_chooser = if native {
        "    engine.set_file_chooser_style(FileChooserStyle::NativeWhereAvailable);\n"
    } else {
        ""
    };

    out.push_str(&format!(
        "use crate::AppState;\nuse pushrod::engine::Engine;\n{file_dialog}use pushrod::form::FormHandle;\n",
    ));

    if wiring.is_empty() && checks.is_empty() && !bindings && !remember {
        if native {
            out.push_str(&format!(
                "\n/// Chooses the project's file chooser; the form has no handlers yet.\npub fn wire(engine: &mut Engine<AppState>, _form: &FormHandle) {{\n{choose_chooser}}}\n",
            ));

            return Ok(out);
        }

        out.push_str(
            "\n/// Registers the form's handlers; the form has none yet.\npub fn wire(_engine: &mut Engine<AppState>, _form: &FormHandle) {}\n",
        );

        return Ok(out);
    }

    let mut names: Vec<&str> = wiring
        .iter()
        .map(|w| w.handler.as_str())
        .chain(checks.iter().map(|c| c.function.as_str()))
        .chain(bindings.then_some(BINDINGS_FUNCTION))
        .collect();

    names.sort_unstable();

    if !names.is_empty() {
        out.push_str(&format!(
            "use crate::forms::{module}::{{{}}};\n",
            names.join(", ")
        ));
    }

    if !wiring.is_empty() {
        out.push_str("use super::ids;\n");
    }

    out.push_str(match (checks.is_empty(), bindings) {
        (true, false) => {
            "\n/// Registers each of the form's handlers with the engine, by widget ID and event.\npub fn wire(engine: &mut Engine<AppState>, form: &FormHandle) {\n"
        }
        (false, false) => {
            "\n/// Registers each of the form's handlers with the engine, by widget ID and event, and binds\n/// each of its custom checks to its function.\npub fn wire(engine: &mut Engine<AppState>, form: &FormHandle) {\n"
        }
        (true, true) => {
            "\n/// Registers each of the form's handlers with the engine, by widget ID and event, and makes\n/// its property bindings.\npub fn wire(engine: &mut Engine<AppState>, form: &FormHandle) {\n"
        }
        (false, true) => {
            "\n/// Registers each of the form's handlers with the engine, by widget ID and event, binds\n/// each of its custom checks to its function, and makes its property bindings.\npub fn wire(engine: &mut Engine<AppState>, form: &FormHandle) {\n"
        }
    });

    out.push_str(choose_chooser);

    if remember {
        out.push_str(&format!(
            "    super::{COMMON_ACTIONS}::remember(engine, form);\n"
        ));
    }

    for w in &wiring {
        out.push_str(&format!(
            "    if let Some(id) = form.widget(ids::{module}::{}) {{\n        engine.{}(id, {});\n    }}\n",
            w.widget, w.callback, w.handler
        ));
    }

    if !checks.is_empty() {
        out.push_str(
            "    if let Some(validation) = engine.widgets().validation_mut(form.root()) {\n",
        );

        for c in &checks {
            out.push_str(&format!(
                "        validation.bind_custom({:?}, {});\n",
                c.name, c.function
            ));
        }

        out.push_str("    }\n");
    }

    if bindings {
        out.push_str(&format!("    {BINDINGS_FUNCTION}(engine, form);\n"));
    }

    out.push_str("}\n");

    Ok(out)
}

/// Says whether a form's code has its property bindings function
/// ([`bindings::FUNCTION`](crate::inspector::bindings::FUNCTION)), which the wiring then calls.
///
/// # Arguments
///
/// * `project` - The project; its handler files are read.
/// * `form` - The form's name in the resource file.
///
/// # Returns
///
/// `true` when the form's handler file has the function.
pub fn has_bindings(project: &Project, form: &str) -> bool {
    project
        .handlers_for(form)
        .any(|handler| handler.name == BINDINGS_FUNCTION)
}

/// Generates a form's wiring file and writes it under `src/generated`, replacing the old one.
///
/// # Arguments
///
/// * `project` - The project.
/// * `registry` - The widget registry that knows each widget type's events.
/// * `form` - The form's name in the resource file.
///
/// # Returns
///
/// The path of the file, relative to the project.
///
/// # Errors
///
/// The errors of [`generate_wiring`] and [`write_generated`].
pub fn write_wiring(
    project: &Project,
    registry: &WidgetRegistry,
    form: &str,
) -> Result<PathBuf, ProjectError> {
    let rel = wiring_path(form);

    write_generated(project, &rel, &generate_wiring(project, registry, form)?)?;

    Ok(rel)
}
