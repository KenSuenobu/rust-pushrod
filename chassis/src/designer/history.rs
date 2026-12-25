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

//! # Clipboard and undo
//!
//! Every change made in the designer is one command on Pushrod's undo stack, so **Undo** and
//! **Redo** (Ctrl+Z, Ctrl+Y) take it back and make it again exactly.  This module adds the
//! clipboard commands and the commands that delete widgets, and merges consecutive nudges.
//!
//! | Command | Shortcut | What it does |
//! |---|---|---|
//! | Cut | Ctrl+X | Copies the selected widgets, then deletes them, as one undo step |
//! | Copy | Ctrl+C | Copies the selected widgets, with their properties and the widgets inside them |
//! | Paste | Ctrl+V | Adds a copy of the copied widgets, one grid step down and right, and selects it |
//! | Duplicate | Ctrl+D | Copies the selected widgets and pastes them at once, leaving the clipboard alone |
//! | Delete | Del | Deletes the selected widgets, and the widgets inside them |
//!
//! * **Which change is which command.**  Adding a widget is a
//!   [`PlaceWidget`](super::placement::PlaceWidget); moving, resizing, reparenting, reordering,
//!   aligning, and distributing are Pushrod `DesignEdit`s; a nudge is a [`NudgeEdit`]; and
//!   deleting, cutting, pasting, and duplicating are each one [`FormEdit`].  Each is written back
//!   to the resource file.
//! * **Consecutive nudges merge.**  A run of arrow-key nudges of the same widgets is one undo
//!   step ([`NudgeEdit::merge`](pushrod::undo::Command::merge)); any other change in between
//!   starts a new one.
//! * **Deleted widgets wait for an undo.**  A [`FormEdit`] keeps the resource file before and
//!   after the change.  The widgets it takes off the form are put aside, hidden, so an undo puts
//!   the very same widgets back in the same place among their siblings, and the moves and
//!   resizes recorded before the change still find them.  A deleted object stays in the
//!   resource file's object table, unlinked, so no other object's number changes.
//! * **Deleting never silently deletes code.**  When a widget being deleted or cut has handlers, an
//!   alert asks first: **Keep** leaves them in the form's code without a widget, **Delete** deletes
//!   them in the same undo step, and **Cancel** deletes nothing (see [`sync`]).
//! * **Pasted widgets get unique names.**  A copy of `TextField1` is named `TextField2`, and a
//!   copy of `OK_BUTTON` is named `OK_BUTTON1`: the name without its trailing digits, and the
//!   first number that no symbol in the resource file has yet ([`copy_name`]).  A widget with
//!   no name is copied without one.
//! * **Handlers are not copied.**  A handler is code named after its widget, so the copy, under
//!   its own name, has none until one is written for it.
//! * **The keyboard belongs to the text being typed.**  While a text field outside the design
//!   surface has the keyboard, or the Designer page is not showing, these commands leave the
//!   form alone ([`designer_has_keyboard`]).
//!
//! ```mermaid
//! flowchart LR
//!     copy[Copy] --> clip[Clipboard]
//!     cut[Cut] --> clip
//!     cut --> remove[FormEdit: remove]
//!     del[Delete] --> remove
//!     clip --> paste[Paste]
//!     dup[Duplicate] --> add[FormEdit: add]
//!     paste --> add
//!     remove --> undo[Undo stack]
//!     add --> undo
//!     nudge[Arrow keys] --> merge[NudgeEdit: consecutive nudges merge]
//!     merge --> undo
//!     undo --> file[Resource file and surface]
//! ```

use std::any::Any;
use std::collections::HashMap;

use pushrod::cache::WidgetCache;
use pushrod::design::DesignEdit;
use pushrod::engine::Ui;
use pushrod::form::loader::load_object;
use pushrod::form::{FormFile, FormHandle, NO_OBJECT, ObjectRecord, SymbolKind};
use pushrod::undo::Command as UndoCommand;
use pushrod::widget::WidgetId;
use pushrod_widgets::alert::{AlertExt, AlertKind};

use crate::app::{self, ChassisState};
use crate::code::sync::{self, DeletedWidgets};
use crate::code::view;
use crate::commands::Command;
use crate::designer::inheritance;
use crate::designer::placement;
use crate::designer::selection::object_of;
use crate::designer::surface;
use crate::resource_commands;

/// One object copied to the clipboard.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipObject {
    /// The object, with its links cleared.
    pub record: ObjectRecord,
    /// Its ID symbol's name, such as `OK_BUTTON`; `None` when it has none.
    pub name: Option<String>,
    /// The copied object it sits in, as an index into [`ClipItem::objects`]; `None` for the
    /// widget that was selected.
    pub parent: Option<usize>,
}

/// One selected widget copied to the clipboard, with the widgets inside it.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipItem {
    /// The object number of the container it was copied from.
    pub container: u32,
    /// The widget and every widget inside it, the widget first, each before its children.
    pub objects: Vec<ClipObject>,
}

/// What Copy and Cut put on Chassis's clipboard: the selected widgets of one form.
#[derive(Debug, Clone, PartialEq)]
pub struct Clipboard {
    /// The name of the form they were copied from.
    pub form: String,
    /// The copied widgets, in the order they were selected.
    pub items: Vec<ClipItem>,
}

impl Clipboard {
    /// Moves every copied widget, so the next paste lands somewhere else.
    ///
    /// # Arguments
    ///
    /// * `(dx, dy)` - How far, in pixels.
    pub fn shift(&mut self, (dx, dy): (i32, i32)) {
        for item in &mut self.items {
            if let Some(top) = item.objects.first_mut() {
                top.record.x += dx;
                top.record.y += dy;
            }
        }
    }
}

/// Returns whether the clipboard and delete commands act on the form: the Designer page is
/// showing, and no text field outside the design surface has the keyboard.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
///
/// # Returns
///
/// `true` if they act on the form.
pub fn designer_has_keyboard(cache: &WidgetCache, state: &ChassisState) -> bool {
    let canvas = state.ids.surface.canvas;

    if cache.visible_rect(canvas).is_none() {
        return false;
    }

    let Some(focused) = cache.focused() else {
        return true;
    };

    // The inspector's property grid keeps its keys, such as Delete, which resets a value.
    if within(cache, focused, state.ids.inspector.grid) {
        return false;
    }

    if !cache
        .get(focused)
        .is_some_and(|widget| widget.accepts_text_input())
    {
        return true;
    }

    // A text field on the form itself is a widget being designed.
    within(cache, focused, canvas)
}

/// Returns whether a widget is another, or inside it.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The widget.
/// * `ancestor` - The other widget.
///
/// # Returns
///
/// `true` if `id` is `ancestor` or one of its descendants.
fn within(cache: &WidgetCache, id: WidgetId, ancestor: WidgetId) -> bool {
    let mut at = Some(id);

    while let Some(id) = at {
        if id == ancestor {
            return true;
        }

        at = cache
            .get(id)
            .map(|widget| widget.get_parent())
            .filter(|&parent| parent != id);
    }

    false
}

/// Returns the selected widgets the clipboard and delete commands work on: every selected
/// widget of the form except the form itself and those inside another selected widget (they
/// go with it).
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `file` - The resource file.
/// * `form` - The form built on the surface.
///
/// # Returns
///
/// Each widget and its object number, in the order selected.
pub fn selected_widgets(
    cache: &WidgetCache,
    file: &FormFile,
    form: &FormHandle,
) -> Vec<(WidgetId, u32)> {
    let root = form.root();
    let selection = cache.design_selection();
    let parent_of = |id: WidgetId| cache.get(id).map(|widget| widget.get_parent());

    selection
        .iter()
        .copied()
        .filter(|&id| id != root)
        .filter(|&id| {
            let mut at = parent_of(id);

            while let Some(parent) = at.filter(|&parent| parent != root && parent != id) {
                if selection.contains(&parent) {
                    return false;
                }

                at = parent_of(parent).filter(|&up| up != parent);
            }

            true
        })
        .filter_map(|id| object_of(file, form, id).map(|object| (id, object)))
        .collect()
}

/// What the status bar says when Delete or Cut is refused for an inherited widget.
pub const INHERITED_LOCKED: &str = "Inherited widgets belong to the base form: delete them there";

/// Says whether a selected widget of the open form is inherited from its base form, so it
/// cannot be deleted or cut.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
///
/// # Returns
///
/// `true` if at least one selected widget is inherited.
fn inherited_selected(cache: &WidgetCache, state: &ChassisState) -> bool {
    let (Some(file), Some(form)) = (state.resources.as_ref(), state.designer.form()) else {
        return false;
    };
    let numbers: Vec<u32> = selected_widgets(cache, file, form)
        .into_iter()
        .map(|(_, number)| number)
        .collect();

    inheritance::any_inherited(file, &numbers)
}

/// Returns an object and every object inside it.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `number` - The object.
///
/// # Returns
///
/// The object numbers, the object first, each before its children.
pub fn subtree(file: &FormFile, number: u32) -> Vec<u32> {
    let mut numbers = vec![number];
    let mut index = 0;

    // Each object's children go right after it, so each comes before its own children.
    while index < numbers.len() {
        let children = file.children(numbers[index]);

        numbers.splice(index + 1..index + 1, children);
        index += 1;
    }

    numbers
}

/// Returns an object's ID symbol's name.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `number` - The object.
///
/// # Returns
///
/// The name, such as `OK_BUTTON`; `None` when it has none.
fn symbol_name(file: &FormFile, number: u32) -> Option<String> {
    file.symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.id == number)
        .map(|s| s.name.clone())
}

/// Returns the name a pasted widget gets: its name without trailing digits, and the first
/// number from 1 that no symbol in the resource file has.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The copied widget's name, such as `TextField1` or `OK_BUTTON`.
///
/// # Returns
///
/// A name no symbol has, such as `TextField2` or `OK_BUTTON1`.
pub fn copy_name(file: &FormFile, name: &str) -> String {
    let base = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let base = if base.is_empty() { "Widget" } else { base };

    (1u32..)
        .map(|n| format!("{base}{n}"))
        .find(|candidate| !file.symbols.iter().any(|s| &s.name == candidate))
        .unwrap_or_else(|| base.to_string())
}

/// Copies the selected widgets, with their properties and the widgets inside them.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state: the resource file and the open form.
///
/// # Returns
///
/// The clipboard; `None` when no form is open or no widget of it (other than the form itself)
/// is selected.
pub fn copy(cache: &WidgetCache, state: &ChassisState) -> Option<Clipboard> {
    let file = state.resources.as_ref()?;
    let form = state.designer.form()?;
    let items: Vec<ClipItem> = selected_widgets(cache, file, form)
        .into_iter()
        .map(|(_, number)| {
            let numbers = subtree(file, number);
            let objects = numbers
                .iter()
                .map(|&n| {
                    let mut record = file.objects[n as usize].clone();
                    let parent = numbers.iter().position(|&p| p == record.parent);

                    // A pasted widget is the form's own, even when it copies an inherited one.
                    inheritance::detach(&mut record);

                    record.parent = NO_OBJECT;
                    record.first_child = NO_OBJECT;
                    record.next_sibling = NO_OBJECT;

                    ClipObject {
                        record,
                        name: symbol_name(file, n),
                        parent: if n == number { None } else { parent },
                    }
                })
                .collect();

            ClipItem {
                container: file.objects[number as usize].parent,
                objects,
            }
        })
        .collect();

    (!items.is_empty()).then(|| Clipboard {
        form: form.name().to_string(),
        items,
    })
}

/// Describes a change to some widgets for the Edit menu.
///
/// # Arguments
///
/// * `verb` - What was done, such as `Delete`.
/// * `names` - The widgets' names.
///
/// # Returns
///
/// `Delete OK_BUTTON` for one widget, `Delete 3 widgets` for several.
fn describe(verb: &str, names: &[String]) -> String {
    match names {
        [one] => format!("{verb} {one}"),
        _ => format!("{verb} {} widgets", names.len()),
    }
}

/// One widget a [`FormEdit`] takes off the form or puts on it, with the widgets inside it.
#[derive(Debug, Clone, PartialEq)]
pub struct Subtree {
    /// The object number of its container.
    pub container: u32,
    /// Its place among the container's widgets; `None` until it is first built.
    pub index: Option<usize>,
    /// The widget's object and those of the widgets inside it, each with its ID symbol's name,
    /// the widget first, each before its children.
    pub objects: Vec<(u32, Option<String>)>,
    /// The widgets, matching `objects`, once built; empty when there are none to reuse.
    widgets: Vec<WidgetId>,
    /// Whether the widget was hidden on the form before it was taken off.
    hidden: bool,
}

impl Subtree {
    /// Describes a widget a change puts on the form: one not built yet, with the widgets inside
    /// it.
    ///
    /// # Arguments
    ///
    /// * `container` - The object number of its container.
    /// * `index` - Its place among the container's widgets; `None` for the end.
    /// * `objects` - Its object and those of the widgets inside it, each with its ID symbol's
    ///   name, the widget first, each before its children.
    ///
    /// # Returns
    ///
    /// The subtree.
    pub fn new(container: u32, index: Option<usize>, objects: Vec<(u32, Option<String>)>) -> Self {
        Self {
            container,
            index,
            objects,
            widgets: Vec::new(),
            hidden: false,
        }
    }

    /// Describes a widget on the form, ready to be taken off.
    ///
    /// # Arguments
    ///
    /// * `cache` - The widget cache.
    /// * `file` - The resource file.
    /// * `id` - The widget.
    /// * `number` - Its object.
    ///
    /// # Returns
    ///
    /// The subtree.
    fn on_form(cache: &WidgetCache, file: &FormFile, id: WidgetId, number: u32) -> Self {
        Self {
            container: file.objects[number as usize].parent,
            index: cache.stacking_index(id),
            objects: subtree(file, number)
                .into_iter()
                .map(|n| (n, symbol_name(file, n)))
                .collect(),
            widgets: Vec::new(),
            hidden: cache.get(id).is_some_and(|widget| widget.is_hidden()),
        }
    }

    /// Returns the widget's object number.
    ///
    /// # Returns
    ///
    /// The object.
    pub fn object(&self) -> u32 {
        self.objects
            .first()
            .map_or(NO_OBJECT, |&(number, _)| number)
    }

    /// Takes the widget off the form and puts it aside, hidden, keeping the widgets inside it.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `cache` - The widget cache.
    /// * `parking` - Where widgets taken off the form wait.
    ///
    /// # Returns
    ///
    /// `true` if it was taken off.
    fn take_off(
        &mut self,
        state: &mut ChassisState,
        cache: &mut WidgetCache,
        parking: WidgetId,
    ) -> bool {
        let Some(form) = state.designer.form_mut() else {
            return false;
        };
        let widgets: Vec<Option<WidgetId>> = self
            .objects
            .iter()
            .map(|&(number, _)| form.remove(number))
            .collect();

        self.widgets = widgets.into_iter().flatten().collect();

        let Some(&top) = self.widgets.first() else {
            return false;
        };

        if self.widgets.len() != self.objects.len() {
            self.widgets.clear();
            return false;
        }

        if self.index.is_none() {
            self.index = cache.stacking_index(top);
        }

        if let Some(widget) = cache.get_mut(top) {
            self.hidden = widget.is_hidden();
            widget.set_hidden(true);
        }

        if cache.reparent(top, parking).is_err() {
            self.widgets.clear();
            return false;
        }

        true
    }

    /// Puts the widget on the form: the one put aside before, or a new one built through the
    /// registry from the resource file, with the widgets inside it.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state; its resource file holds the objects.
    /// * `cache` - The widget cache.
    /// * `parking` - Where widgets taken off the form wait.
    ///
    /// # Returns
    ///
    /// `true` if it is on the form.
    fn put_on(
        &mut self,
        state: &mut ChassisState,
        cache: &mut WidgetCache,
        parking: WidgetId,
    ) -> bool {
        let Some(container) = state.designer.form().and_then(|f| f.id(self.container)) else {
            return false;
        };
        let parked = self.widgets.len() == self.objects.len()
            && self
                .widgets
                .first()
                .and_then(|&top| cache.get(top))
                .is_some_and(|widget| widget.get_parent() == parking);

        if parked {
            let top = self.widgets[0];

            if cache.reparent(top, container).is_err() {
                return false;
            }

            if let Some(widget) = cache.get_mut(top) {
                widget.set_hidden(self.hidden);
            }
        } else if !self.build(state, cache, container) {
            return false;
        }

        let top = self.widgets[0];

        match self.index {
            Some(index) => {
                let _ = cache.set_stacking_index(top, index);
            }
            None => self.index = cache.stacking_index(top),
        }

        let Some(form) = state.designer.form_mut() else {
            return false;
        };

        for (&(number, ref name), &id) in self.objects.iter().zip(&self.widgets) {
            form.insert(number, id, name.as_deref());
        }

        true
    }

    /// Builds the widget and the widgets inside it from the resource file.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `cache` - The widget cache.
    /// * `container` - The container's widget.
    ///
    /// # Returns
    ///
    /// `true` if every widget was built.
    fn build(
        &mut self,
        state: &ChassisState,
        cache: &mut WidgetCache,
        container: WidgetId,
    ) -> bool {
        let (Some(file), Some(form)) = (state.resources.as_ref(), state.designer.form()) else {
            return false;
        };
        let registry = app::registry_for(file);
        let mut built: HashMap<u32, WidgetId> = HashMap::new();

        self.widgets.clear();

        for &(number, _) in &self.objects {
            let parent = if number == self.object() {
                Some(container)
            } else {
                built.get(&file.objects[number as usize].parent).copied()
            };
            let Some(id) = parent.and_then(|parent| {
                load_object(cache, &registry, parent, file, form.name(), number).ok()
            }) else {
                return false;
            };

            built.insert(number, id);
            self.widgets.push(id);
        }

        true
    }
}

/// One undoable change to the widgets of the open form: Delete, Cut, Paste, or Duplicate.
///
/// It keeps the resource file before and after the change, and the widgets it takes off the
/// form or puts on it.  Applying it installs the file after the change and moves the widgets;
/// taking it back installs the file before and moves them back.  A widget taken off the form
/// is put aside, hidden, so the same widget comes back.  When the surface no longer shows the
/// form the change was made on, it is built again from the file.
#[derive(Debug, Clone, PartialEq)]
pub struct FormEdit {
    /// What the change was, such as `Delete OK_BUTTON`.
    pub description: String,
    /// The resource file before the change.
    pub before: FormFile,
    /// The resource file after the change.
    pub after: FormFile,
    /// The widgets the change takes off the form, in the order they go back.
    pub removed: Vec<Subtree>,
    /// The widgets the change puts on the form.
    pub added: Vec<Subtree>,
    /// What deleting widgets does to the form's code; `None` for a change that deletes none.
    pub code: Option<DeletedWidgets>,
    /// The form's root widget when the change was made.
    form_root: WidgetId,
    /// Where widgets taken off the form wait.
    parking: WidgetId,
}

impl FormEdit {
    /// Describes deleting the selected widgets, and the widgets inside them, without doing it.
    ///
    /// # Arguments
    ///
    /// * `cache` - The widget cache.
    /// * `state` - The application state: the resource file, the open form, and the parking.
    /// * `verb` - `Delete` or `Cut`, for the Edit menu.
    ///
    /// # Returns
    ///
    /// The command to push; `None` when no form is open or no widget of it is selected.
    pub fn delete(cache: &WidgetCache, state: &ChassisState, verb: &str) -> Option<Self> {
        let before = state.resources.clone()?;
        let form = state.designer.form()?;
        let selected = selected_widgets(cache, &before, form);

        if selected.is_empty() {
            return None;
        }

        let mut after = before.clone();
        let mut removed: Vec<Subtree> = selected
            .iter()
            .map(|&(id, number)| Subtree::on_form(cache, &before, id, number))
            .collect();
        let names: Vec<String> = selected
            .iter()
            .map(|&(_, number)| crate::editors::references::widget_name(&before, number))
            .collect();

        for subtree in &removed {
            placement::unlink(&mut after, subtree.object());

            let numbers: Vec<u32> = subtree.objects.iter().map(|&(n, _)| n).collect();

            after
                .symbols
                .retain(|s| !(s.kind == SymbolKind::Id && numbers.contains(&s.id)));
        }

        // Put back from the lowest place up, so each lands where it was.
        removed.sort_by_key(|subtree| subtree.index);

        let code = before
            .form(form.name())
            .map(|entry| DeletedWidgets::new(&before, &after, entry));

        Some(Self {
            description: describe(verb, &names),
            before,
            after,
            removed,
            added: Vec::new(),
            code,
            form_root: form.root(),
            parking: state.ids.placement,
        })
    }

    /// Describes pasting a clipboard onto the open form, without doing it.  Each widget goes
    /// into the container it was copied from when that is on the open form, or else onto the
    /// form itself, moved by `offset`; each gets a unique name ([`copy_name`]).
    ///
    /// # Arguments
    ///
    /// * `state` - The application state: the resource file, the open form, and the parking.
    /// * `clipboard` - What to paste.
    /// * `offset` - How far from the copied widgets, in pixels.
    /// * `verb` - `Paste` or `Duplicate`, for the Edit menu.
    ///
    /// # Returns
    ///
    /// The command to push; `None` when no form is open or the clipboard is empty.
    pub fn paste(
        state: &ChassisState,
        clipboard: &Clipboard,
        offset: (i32, i32),
        verb: &str,
    ) -> Option<Self> {
        let before = state.resources.clone()?;
        let form = state.designer.form()?;
        let root = object_of(&before, form, form.root())?;
        let mut after = before.clone();
        let mut added = Vec::new();
        let mut names = Vec::new();

        for item in &clipboard.items {
            let container = if clipboard.form == form.name() && form.id(item.container).is_some() {
                item.container
            } else {
                root
            };
            let mut numbers: Vec<u32> = Vec::new();
            let mut objects = Vec::new();

            for (index, object) in item.objects.iter().enumerate() {
                let mut record = object.record.clone();
                let parent = match object.parent {
                    Some(parent) => numbers.get(parent).copied().unwrap_or(container),
                    None => container,
                };

                if index == 0 {
                    record.x += offset.0;
                    record.y += offset.1;
                }

                let number = after.add_object(Some(parent), record);
                let name = object.name.as_deref().map(|name| copy_name(&after, name));

                if let Some(name) = &name {
                    after.add_symbol(SymbolKind::Id, number, name);
                }

                if index == 0 {
                    names.push(name.clone().unwrap_or_else(|| number.to_string()));
                }

                numbers.push(number);
                objects.push((number, name));
            }

            added.push(Subtree {
                container,
                index: None,
                objects,
                widgets: Vec::new(),
                hidden: false,
            });
        }

        if added.is_empty() {
            return None;
        }

        Some(Self {
            description: describe(verb, &names),
            before,
            after,
            removed: Vec::new(),
            added,
            code: None,
            form_root: form.root(),
            parking: state.ids.placement,
        })
    }

    /// Describes a change already made to a copy of the resource file that puts new widgets on
    /// the open form, without making it, such as a widget dropped into a layout.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state: the resource file before, the open form, and the
    ///   parking.
    /// * `description` - What the change is, for the Edit menu, such as `Add TextField3`.
    /// * `after` - The resource file after the change.
    /// * `added` - The widgets it puts on the form, in the order they go on.
    ///
    /// # Returns
    ///
    /// The command to push; `None` when no form is open or no project is.
    pub fn insert(
        state: &ChassisState,
        description: String,
        after: FormFile,
        added: Vec<Subtree>,
    ) -> Option<Self> {
        let before = state.resources.clone()?;
        let form = state.designer.form()?;

        Some(Self {
            description,
            before,
            after,
            removed: Vec::new(),
            added,
            code: None,
            form_root: form.root(),
            parking: state.ids.placement,
        })
    }

    /// Installs one side of the change: its resource file, its widgets on the form, and, when it
    /// deletes widgets, the form's code.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    /// * `forward` - `true` to make the change, `false` to take it back.
    fn switch(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>, forward: bool) {
        let Self {
            before,
            after,
            removed,
            added,
            code,
            form_root,
            parking,
            ..
        } = self;
        let (file, off, on) = if forward {
            (after.clone(), removed, added)
        } else {
            (before.clone(), added, removed)
        };
        let cache = ui.widgets();

        state.resources = Some(file);

        let mut done = state
            .designer
            .form()
            .is_some_and(|form| form.root() == *form_root);

        for subtree in off.iter_mut() {
            done = done && subtree.take_off(state, cache, *parking);
        }

        for subtree in on.iter_mut() {
            done = done && subtree.put_on(state, cache, *parking);
        }

        if !done {
            rebuild(state, cache);

            for subtree in off.iter_mut().chain(on.iter_mut()) {
                subtree.widgets.clear();
            }

            if let Some(root) = state.designer.form().map(|form| form.root()) {
                *form_root = root;
            }
        }

        let selected: Vec<WidgetId> = state
            .designer
            .form()
            .map(|form| on.iter().filter_map(|s| form.id(s.object())).collect())
            .unwrap_or_default();

        cache.set_design_selection(&selected);

        if let Some(code) = code {
            code.switch(state, forward);
        }

        // Which functions are handlers follows the form's widgets.
        view::load(state, ui);
        placement::finish(state, ui);
    }
}

/// Builds the open form on the surface again from the resource file.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
fn rebuild(state: &mut ChassisState, cache: &mut WidgetCache) {
    let name = state.designer.form().map(|form| form.name().to_string());

    // The form opened before, so it opens again; an error leaves the surface empty, as opening
    // a form does.
    let _ = surface::open(
        cache,
        &state.ids.surface,
        &mut state.designer,
        state.resources.as_ref(),
        name.as_deref(),
    );
}

impl UndoCommand<ChassisState> for FormEdit {
    /// Returns what the change was.
    ///
    /// # Returns
    ///
    /// The description, such as `Paste TextField2`.
    fn description(&self) -> String {
        self.description.clone()
    }

    /// Makes the change.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn apply(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        self.switch(state, ui, true);
    }

    /// Takes the change back.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn revert(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        self.switch(state, ui, false);
    }
}

/// A run of arrow-key nudges of the same widgets, as one undo step.
#[derive(Debug, Clone, PartialEq)]
pub struct NudgeEdit {
    /// The widgets nudged.
    pub widgets: Vec<WidgetId>,
    /// Each nudge's moves, in the order made.
    pub steps: Vec<DesignEdit>,
}

impl NudgeEdit {
    /// Makes one nudge an undo step that the next nudge of the same widgets merges into.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The widgets nudged.
    /// * `edit` - Their moves.
    ///
    /// # Returns
    ///
    /// The command.
    pub fn new(widgets: Vec<WidgetId>, edit: DesignEdit) -> Self {
        Self {
            widgets,
            steps: vec![edit],
        }
    }
}

impl UndoCommand<ChassisState> for NudgeEdit {
    /// Describes the nudge for the Edit menu.
    ///
    /// # Returns
    ///
    /// `Nudge`.
    fn description(&self) -> String {
        "Nudge".to_string()
    }

    /// Makes every nudge, in order.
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

    /// Takes every nudge back, the last first.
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

    /// Folds the next nudge of the same widgets into this one.
    ///
    /// # Arguments
    ///
    /// * `next` - The command pushed after this one, already applied.
    ///
    /// # Returns
    ///
    /// `true` if it was a nudge of the same widgets, and is now part of this step.
    fn merge(&mut self, next: &dyn UndoCommand<ChassisState>) -> bool {
        let Some(next) = next
            .as_any()
            .and_then(|any| any.downcast_ref::<NudgeEdit>())
        else {
            return false;
        };

        if next.widgets != self.widgets {
            return false;
        }

        self.steps.extend(next.steps.iter().cloned());
        true
    }

    /// Lets the next nudge read this one's type.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// Returns whether a command is one of the clipboard and delete commands this module runs.
///
/// # Arguments
///
/// * `command` - The command.
///
/// # Returns
///
/// `true` for Cut, Copy, Paste, Duplicate, and Delete.
pub fn handles(command: Command) -> bool {
    matches!(
        command,
        Command::Cut | Command::Copy | Command::Paste | Command::Duplicate | Command::Delete
    )
}

/// Pushes a change onto the undo stack, which makes it, and updates Undo and Redo.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `edit` - The change.
fn push(state: &mut ChassisState, ui: &mut Ui<ChassisState>, edit: FormEdit) {
    ui.push_command(edit, state);
    resource_commands::sync_history(state, ui);
}

/// Shows a message in the status bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `message` - The message; empty for none.
fn report(state: &mut ChassisState, ui: &mut Ui<ChassisState>, message: &str) {
    if state.message != message {
        state.message = message.to_string();
        app::refresh_status(ui.widgets(), state);
    }
}

/// Deletes or cuts widgets.  When they have handlers, an alert asks first whether to keep them;
/// nothing is deleted, or put on the clipboard, until it is answered.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `edit` - The change that deletes the widgets.
/// * `cut` - What Cut puts on the clipboard; `None` for Delete.
///
/// # Returns
///
/// `true` if the widgets are gone; `false` while the alert is asking.
fn delete(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    mut edit: FormEdit,
    cut: Option<Clipboard>,
) -> bool {
    let handlers = edit
        .code
        .as_ref()
        .map(|code| code.handlers(state))
        .unwrap_or_default();

    if handlers.is_empty() {
        finish_delete(state, ui, edit, cut);
        return true;
    }

    let names = edit.description.split_once(' ').map_or("", |(_, n)| n);
    let alert = ui.alert(
        AlertKind::Question,
        &format!("Keep the handlers of {names}?"),
        &sync::keep_message(handlers.len()),
        &sync::KEEP_BUTTONS,
        sync::KEEP_CHOICE,
        move |state: &mut ChassisState, ui, choice| {
            match choice {
                sync::KEEP_CHOICE => {}
                sync::DELETE_CHOICE => {
                    if let Some(code) = edit.code.as_mut() {
                        code.delete_handlers(handlers);
                    }
                }
                _ => return,
            }

            finish_delete(state, ui, edit, cut);
        },
    );

    app::float(ui, alert.id());
    false
}

/// Deletes or cuts widgets, once what happens to their handlers is known.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `edit` - The change that deletes the widgets.
/// * `cut` - What Cut puts on the clipboard; `None` for Delete.
fn finish_delete(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    edit: FormEdit,
    cut: Option<Clipboard>,
) {
    state.message.clear();
    push(state, ui, edit);

    if let Some(clipboard) = cut {
        let count = clipboard.items.len();

        state.clipboard = Some(clipboard);

        // What is left in the code matters more.
        if state.message.is_empty() {
            report(state, ui, &counted("Cut", count));
        }
    }
}

/// Says how many widgets were copied or cut.
///
/// # Arguments
///
/// * `verb` - `Copied` or `Cut`.
/// * `count` - How many.
///
/// # Returns
///
/// The message, such as `Cut 2 widgets`.
fn counted(verb: &str, count: usize) -> String {
    let noun = if count == 1 { "widget" } else { "widgets" };

    format!("{verb} {count} {noun}")
}

/// Runs Cut, Copy, Paste, Duplicate, or Delete on the open form.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `command` - The command.
///
/// # Returns
///
/// `true` if the form or the clipboard changed; `false` while an alert asks about handlers.
pub fn run(state: &mut ChassisState, ui: &mut Ui<ChassisState>, command: Command) -> bool {
    state.last_command = Some(command);

    if !designer_has_keyboard(ui.widgets(), state) {
        return false;
    }

    let grid = state.designer.grid() as i32;

    match command {
        Command::Copy => {
            let Some(clipboard) = copy(ui.widgets(), state) else {
                return false;
            };
            let count = clipboard.items.len();

            state.clipboard = Some(clipboard);
            report(state, ui, &counted("Copied", count));
            true
        }
        Command::Cut | Command::Delete if inherited_selected(ui.widgets(), state) => {
            report(state, ui, INHERITED_LOCKED);
            false
        }
        Command::Cut => {
            let cut = copy(ui.widgets(), state);

            match FormEdit::delete(ui.widgets(), state, "Cut") {
                Some(edit) if cut.is_some() => delete(state, ui, edit, cut),
                _ => false,
            }
        }
        Command::Delete => match FormEdit::delete(ui.widgets(), state, "Delete") {
            Some(edit) => delete(state, ui, edit, None),
            None => false,
        },
        Command::Paste => {
            let Some(clipboard) = state.clipboard.clone() else {
                report(state, ui, "Nothing to paste");
                return false;
            };
            let Some(edit) = FormEdit::paste(state, &clipboard, (grid, grid), "Paste") else {
                return false;
            };

            push(state, ui, edit);

            // The next paste lands one more grid step along.
            if let Some(clipboard) = state.clipboard.as_mut() {
                clipboard.shift((grid, grid));
            }

            true
        }
        Command::Duplicate => {
            let edit = copy(ui.widgets(), state)
                .and_then(|copied| FormEdit::paste(state, &copied, (grid, grid), "Duplicate"));

            match edit {
                Some(edit) => {
                    push(state, ui, edit);
                    true
                }
                None => false,
            }
        }
        _ => false,
    }
}
