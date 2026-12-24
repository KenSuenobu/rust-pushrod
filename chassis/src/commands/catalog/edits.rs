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

//! The catalog's edits of widgets and resources that the menus make with the mouse or a prompt:
//! `widget.move`, `widget.delete`, `widget.set_layout`, `widget.rename`, `resource.add`, and
//! `resource.set_string`.  Each checks its arguments and builds the same undoable edit as the
//! designer does, without applying it; [`Catalog::run`](super::Catalog::run) applies and records
//! it.

use pushrod::engine::Ui;
use pushrod::form::{FormFile, NO_OBJECT};

use super::{
    AddResourceArgs, Change, CommandError, LayoutName, MoveWidgetArgs, RenameWidgetArgs,
    SetLayoutArgs, SetStringArgs, Staged, WidgetArgs, find_widget, open_form_name,
};
use crate::app::ChassisState;
use crate::designer::history::FormEdit;
use crate::designer::inheritance;
use crate::designer::layouts::{self, LayoutEdit};
use crate::designer::placement;
use crate::designer::structure;
use crate::editors::references::widget_name;
use crate::editors::strings;
use crate::inspector::names::RenameWidget;
use crate::project::resources::{self, ResourceKind};
use crate::resource_commands::ResourceEdit;

/// Returns a refusal of a command.
///
/// # Arguments
///
/// * `command` - The command's name.
/// * `message` - Why it was refused.
///
/// # Returns
///
/// The error.
fn refused(command: &str, message: impl Into<String>) -> CommandError {
    CommandError::Refused {
        command: command.to_string(),
        message: message.into(),
    }
}

/// Returns the open project's resource file and the open form's name and root object.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `command` - The command's name, for the error.
///
/// # Returns
///
/// The file, the form's name, and its root object.
///
/// # Errors
///
/// [`CommandError::NotAvailable`] when no form is open.
fn open_form<'a>(
    state: &'a ChassisState,
    command: &str,
) -> Result<(&'a FormFile, String, u32), CommandError> {
    let form = open_form_name(state, command)?;
    let not_available = || CommandError::NotAvailable {
        command: command.to_string(),
        reason: "no form is open".to_string(),
    };
    let file = state.resources.as_ref().ok_or_else(not_available)?;
    let root = file.form(&form).map(|f| f.root).ok_or_else(not_available)?;

    Ok((file, form, root))
}

/// Returns an object's name as the tools write it: the form's name for its root.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `form` - The form's name.
/// * `root` - The form's root object.
/// * `object` - The object.
///
/// # Returns
///
/// The name.
fn object_name(file: &FormFile, form: &str, root: u32, object: u32) -> String {
    if object == root {
        form.to_string()
    } else {
        widget_name(file, object)
    }
}

/// Returns the names of an object and every object inside it, each before its children.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The object.
///
/// # Returns
///
/// The names.
fn subtree_names(file: &FormFile, object: u32) -> Vec<String> {
    let mut names = vec![widget_name(file, object)];

    for child in file.children(object) {
        names.extend(subtree_names(file, child));
    }

    names
}

/// Returns whether an object is another one or inside it.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The object to look up from.
/// * `ancestor` - The object it may be inside.
///
/// # Returns
///
/// `true` if `object` is `ancestor` or one of its descendants.
fn is_within(file: &FormFile, object: u32, ancestor: u32) -> bool {
    let mut at = object;

    loop {
        if at == ancestor {
            return true;
        }

        match file.objects.get(at as usize).map(|record| record.parent) {
            Some(parent) if parent != NO_OBJECT && parent != at => at = parent,
            _ => return false,
        }
    }
}

/// Stages `widget.move`: the new position, size, container, and place are written to a copy of
/// the resource file, which the edit installs.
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
/// A [`CommandError`] for no open form, an unknown widget or container, the form itself, a
/// container that holds no widgets or is inside the widget, or nothing to change.
pub(super) fn move_widget(
    state: &ChassisState,
    command: &str,
    args: MoveWidgetArgs,
) -> Result<Staged, CommandError> {
    let (file, form, root) = open_form(state, command)?;
    let object = find_widget(state, &args.widget)?;

    if object == root {
        return Err(refused(
            command,
            format!("`{}` is the form itself, which does not move", args.widget),
        ));
    }

    let unchanged = MoveWidgetArgs {
        widget: args.widget.clone(),
        ..MoveWidgetArgs::default()
    };

    if args == unchanged {
        return Err(refused(
            command,
            "say what changes: `x`, `y`, `width`, `height`, `container`, or `index`",
        ));
    }

    let parent_now = file.objects[object as usize].parent;
    let parent = match &args.container {
        Some(container) => {
            let parent = find_widget(state, container)?;
            let type_name = file.objects[parent as usize].type_name.as_str();

            if parent != root && !structure::is_container_type(type_name) {
                return Err(refused(
                    command,
                    format!("`{container}` is not a container, so it cannot hold widgets"),
                ));
            }

            if is_within(file, parent, object) {
                return Err(refused(
                    command,
                    format!("`{container}` is inside `{}`", args.widget),
                ));
            }

            parent
        }
        None => parent_now,
    };
    let mut after = file.clone();

    if parent != parent_now || args.index.is_some() {
        placement::unlink(&mut after, object);
        layouts::move_child(&mut after, parent, object, args.index.unwrap_or(usize::MAX));
    }

    let record = &mut after.objects[object as usize];

    record.x = args.x.unwrap_or(record.x);
    record.y = args.y.unwrap_or(record.y);
    record.width = args
        .width
        .map_or(record.width, |w| w.max(placement::MIN_PLACED_SIZE));
    record.height = args
        .height
        .map_or(record.height, |h| h.max(placement::MIN_PLACED_SIZE));

    let (x, y, width, height) = (record.x, record.y, record.width, record.height);
    let index = after
        .children(parent)
        .iter()
        .position(|&child| child == object)
        .unwrap_or_default();

    Ok(Staged {
        command: command.to_string(),
        change: Change::WidgetMoved {
            widget: args.widget.clone(),
            container: object_name(&after, &form, root, parent),
            index,
            x,
            y,
            width,
            height,
        },
        edit: Some(Box::new(ResourceEdit {
            description: format!("Move {}", args.widget),
            before: file.clone(),
            after,
            select: None,
            selected_before: None,
        })),
    })
}

/// Stages `widget.delete`, as **Edit ▸ Delete** does for the widget alone: the widgets inside it
/// go with it, and their handlers stay in the form's code.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window; the widget is selected, as the delete works on the selection.
/// * `command` - The command's name.
/// * `args` - The arguments.
///
/// # Returns
///
/// The staged edit.
///
/// # Errors
///
/// A [`CommandError`] for no open form, an unknown widget, the form itself, or a widget the
/// form inherits from its base form.
pub(super) fn delete_widget(
    state: &ChassisState,
    ui: &mut Ui<ChassisState>,
    command: &str,
    args: WidgetArgs,
) -> Result<Staged, CommandError> {
    let (file, form, root) = open_form(state, command)?;
    let object = find_widget(state, &args.widget)?;

    if object == root {
        return Err(refused(
            command,
            format!(
                "`{}` is the form itself; delete a form in the project drawer",
                args.widget
            ),
        ));
    }

    if inheritance::any_inherited(file, &[object]) {
        return Err(refused(
            command,
            format!(
                "`{}` comes from the base form; delete it there",
                args.widget
            ),
        ));
    }

    let id = state
        .designer
        .form()
        .and_then(|handle| handle.id(object))
        .ok_or_else(|| refused(command, format!("`{}` is not on the surface", args.widget)))?;
    let deleted = subtree_names(file, object);

    ui.widgets().set_design_selection(&[id]);

    let edit = FormEdit::delete(ui.widgets(), state, "Delete")
        .ok_or_else(|| refused(command, format!("`{}` cannot be deleted", args.widget)))?;

    Ok(Staged {
        command: command.to_string(),
        edit: Some(Box::new(edit)),
        change: Change::WidgetDeleted {
            form,
            widget: args.widget,
            deleted,
        },
    })
}

/// Stages `widget.set_layout`, as the **Form** menu's layout commands do for the container.
/// Asking for the layout it already has changes nothing.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window, for where the children are now.
/// * `command` - The command's name.
/// * `args` - The arguments.
///
/// # Returns
///
/// The staged edit; none when the layout is already the one asked for.
///
/// # Errors
///
/// A [`CommandError`] for no open form, an unknown widget, or one that is not a container.
pub(super) fn set_layout(
    state: &ChassisState,
    ui: &mut Ui<ChassisState>,
    command: &str,
    args: SetLayoutArgs,
) -> Result<Staged, CommandError> {
    let (file, form, root) = open_form(state, command)?;
    let (object, name) = match &args.widget {
        Some(widget) => (find_widget(state, widget)?, widget.clone()),
        None => (root, form.clone()),
    };
    let can_have_layout = state
        .designer
        .form()
        .is_some_and(|handle| layouts::can_have_layout(file, handle, object));

    if !can_have_layout {
        return Err(refused(
            command,
            format!("`{name}` is not a container, so it cannot have a layout"),
        ));
    }

    let old = layouts::kind_of(file, object);
    let new = args.layout.kind();
    let edit = if old == new {
        None
    } else {
        let edit = LayoutEdit::for_object(ui.widgets(), state, object, new)
            .ok_or_else(|| refused(command, format!("`{name}` cannot have that layout")))?;

        Some(Box::new(edit) as Box<_>)
    };

    Ok(Staged {
        command: command.to_string(),
        edit,
        change: Change::LayoutSet {
            widget: name,
            old: LayoutName::of(old),
            new: args.layout,
        },
    })
}

/// Stages `widget.rename`, as the inspector's name row does: its handlers are renamed with it.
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
/// A [`CommandError`] for no open form, an unknown widget, the form itself, or a name the
/// widget cannot have.
pub(super) fn rename_widget(
    state: &ChassisState,
    command: &str,
    args: RenameWidgetArgs,
) -> Result<Staged, CommandError> {
    open_form(state, command)?;

    let object = find_widget(state, &args.widget)?;
    let edit = RenameWidget::new(state, object, &args.name)
        .map_err(|error| refused(command, error.to_string()))?;

    Ok(Staged {
        command: command.to_string(),
        edit: Some(Box::new(edit)),
        change: Change::WidgetRenamed {
            old: args.widget,
            new: args.name,
        },
    })
}

/// Stages `resource.add`, as **Project ▸ Add String…** and the others do.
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
/// [`CommandError::Refused`] for a name the resource cannot have or one already taken, or an
/// icon in a project with no image.
pub(super) fn add_resource(
    state: &ChassisState,
    command: &str,
    args: AddResourceArgs,
) -> Result<Staged, CommandError> {
    let kind = args.kind.kind();
    let before = state.resources.clone().unwrap_or_default();
    let mut after = before.clone();
    let id = resources::add(&mut after, kind, &args.name)
        .map_err(|error| refused(command, error.to_string()))?;

    Ok(Staged {
        command: command.to_string(),
        edit: Some(Box::new(ResourceEdit {
            description: format!("Add {} {}", kind.noun(), args.name),
            before,
            after,
            select: Some((kind, args.name.clone())),
            selected_before: state.drawer_selection.clone(),
        })),
        change: Change::ResourceAdded {
            kind: args.kind,
            name: args.name,
            id,
        },
    })
}

/// Stages `resource.set_string`: the string's text is set, as the strings editor does, and the
/// string is added first when the project has none of the name.  Setting the text it already
/// has changes nothing.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `command` - The command's name.
/// * `args` - The arguments.
///
/// # Returns
///
/// The staged edit; none when the text is already the one asked for.
///
/// # Errors
///
/// [`CommandError::Refused`] for a name a string cannot have.
pub(super) fn set_string(
    state: &ChassisState,
    command: &str,
    args: SetStringArgs,
) -> Result<Staged, CommandError> {
    let before = state.resources.clone().unwrap_or_default();
    let old = resources::id_of(&before, ResourceKind::Strings, &args.name)
        .and_then(|id| before.resources.strings.get(id))
        .map(|entry| entry.value.clone());
    let change = Change::StringSet {
        name: args.name.clone(),
        old: old.clone(),
        new: args.text.clone(),
    };

    if old.as_deref() == Some(args.text.as_str()) {
        return Ok(Staged {
            command: command.to_string(),
            edit: None,
            change,
        });
    }

    let mut after = before.clone();

    if old.is_none() {
        resources::add(&mut after, ResourceKind::Strings, &args.name)
            .map_err(|error| refused(command, error.to_string()))?;
    }

    strings::set_text(&mut after, &args.name, &args.text)
        .map_err(|error| refused(command, error.to_string()))?;

    Ok(Staged {
        command: command.to_string(),
        edit: Some(Box::new(ResourceEdit {
            description: format!("Set string {}", args.name),
            before,
            after,
            select: Some((ResourceKind::Strings, args.name)),
            selected_before: state.drawer_selection.clone(),
        })),
        change,
    })
}
