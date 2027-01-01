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

//! # Form reload
//!
//! Swaps a changed form into a window that already shows it, without losing what the user
//! typed.  `Engine::reload_form` is the way in; this module does the work on the widget tree
//! and describes the outcome in a [`FormReload`].
//!
//! A reload runs in two steps, so a form file that cannot be loaded changes nothing:
//!
//! 1. **Plan.**  Every object of the new form is built, as loading it would, and its validation
//!    is read.  Any error ends the reload here, with the window untouched.
//! 2. **Apply.**  Each new object is matched to a widget of the form as it was loaded.
//!
//! ```mermaid
//! flowchart TD
//!     object["Object of the new form"] --> name{"An old widget has its ID symbol's name<br/>and its type?"}
//!     name -->|yes| kept["Kept: same widget, same WidgetId"]
//!     name -->|no| number{"An unmatched old widget has its<br/>object number and its type?"}
//!     number -->|yes| kept
//!     number -->|no| added["Added: built from the form"]
//!     kept --> diff["Apply only what the form changed"]
//!     old["Old widget nothing matched"] --> removed["Removed; focus moves to the next widget"]
//! ```
//!
//! A **kept** widget is the same widget, so its text, checked state, selection, scroll offset,
//! expanded state, focus, and callbacks stay.  Only what the form file changed is applied to
//! it: a named property whose value differs from the one the form had before, its position,
//! size, flags, anchors, layout, and place among its siblings.  A property the widget only reads
//! when it is created cannot be changed in place; such a widget is replaced by a new one, and is
//! reported as removed and added.
//!
//! A widget is matched by the name of its ID symbol first, so it survives being moved or
//! renumbered, and by its object number otherwise, so it survives being renamed.

use super::format::{ChildLayout, FormFile, ObjectRecord, Property, SymbolKind};
use super::loader::{self, FormHandle};
use super::validation::{CustomChecks, FormValidation};
use crate::cache::WidgetCache;
use crate::error::{Error, Result};
use crate::registry::{PropertyValue, WidgetRegistry};
use crate::widget::{VisualState, Widget, WidgetId};
use std::collections::{HashMap, HashSet};

/// The named property that binds a widget to an action.  The engine binds it; no widget reads it.
const ACTION_PROPERTY: &str = "action";

/// One widget a reload kept, added, or removed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReloadedWidget {
    /// The widget's ID.  A removed widget's ID is no longer in the window.
    pub id: WidgetId,
    /// The name of the widget's ID symbol in its form file, such as `OK_BUTTON`; `None` if it
    /// has none.  For a removed widget, the name it had in the form before the reload.
    pub name: Option<String>,
}

/// An event of a widget a reload added that no callback is registered for.
///
/// A widget that was not in the window when the application registered its callbacks has none,
/// so the application needs new code, or a restart, before it hears the event.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct UnboundEvent {
    /// The added widget.
    pub widget: WidgetId,
    /// The name of the widget's ID symbol, such as `EMAIL_FIELD`.
    pub name: String,
    /// The event's name in the widget registry, such as `Clicked`.
    pub event: &'static str,
}

/// What `Engine::reload_form` did to a form.
///
/// Use [`handle`](FormReload::handle) in place of the [`FormHandle`] the form was loaded with:
/// its object numbers and names are those of the new form file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormReload {
    handle: FormHandle,
    kept: Vec<ReloadedWidget>,
    added: Vec<ReloadedWidget>,
    removed: Vec<ReloadedWidget>,
    unbound_events: Vec<UnboundEvent>,
}

impl FormReload {
    /// Puts together what a reload did.
    ///
    /// # Arguments
    ///
    /// * `handle` - The handle of the reloaded form.
    /// * `kept` - The widgets that stayed.
    /// * `added` - The widgets the new form added.
    /// * `removed` - The widgets the new form no longer has.
    /// * `unbound_events` - The events of added widgets with no callback.
    ///
    /// # Returns
    ///
    /// The report.
    pub(crate) fn new(
        handle: FormHandle,
        kept: Vec<ReloadedWidget>,
        added: Vec<ReloadedWidget>,
        removed: Vec<ReloadedWidget>,
        unbound_events: Vec<UnboundEvent>,
    ) -> Self {
        Self {
            handle,
            kept,
            added,
            removed,
            unbound_events,
        }
    }

    /// Returns the handle of the form as it is now.
    ///
    /// # Returns
    ///
    /// The [`FormHandle`] mapping the new file's object numbers and symbol names to widget IDs.
    pub fn handle(&self) -> &FormHandle {
        &self.handle
    }

    /// Returns the widgets that stayed: each is the widget it was, with its ID, its state, and
    /// its callbacks.
    ///
    /// # Returns
    ///
    /// The kept widgets, in the order the form draws them.
    pub fn kept(&self) -> &[ReloadedWidget] {
        &self.kept
    }

    /// Returns the widgets built from the new form: those it added, and those that had to be
    /// replaced because the form changed a property they only read when they are created.
    ///
    /// # Returns
    ///
    /// The added widgets, in the order the form draws them.
    pub fn added(&self) -> &[ReloadedWidget] {
        &self.added
    }

    /// Returns the widgets that were taken out of the window: those the new form no longer has,
    /// and those that were replaced (see [`added`](FormReload::added)).
    ///
    /// # Returns
    ///
    /// The removed widgets.
    pub fn removed(&self) -> &[ReloadedWidget] {
        &self.removed
    }

    /// Returns the events of added widgets that no callback is registered for.
    ///
    /// Only widgets with an ID symbol are listed, and only the events the widget registry says
    /// a callback can be registered for.  A widget that comes back under the name of one an
    /// earlier reload removed gets that widget's callbacks, and has none of its events here.
    ///
    /// # Returns
    ///
    /// The events, by widget in the order the form draws them.
    pub fn unbound_events(&self) -> &[UnboundEvent] {
        &self.unbound_events
    }
}

/// What a form file said about one object when its widget was built.
#[derive(Debug, Clone)]
struct Stored {
    /// The name of the object's ID symbol, if it has one.
    name: Option<String>,
    /// The object.
    record: ObjectRecord,
    /// Its named properties, as the values the widget was given.
    values: Vec<(String, PropertyValue)>,
}

impl Stored {
    /// Reads an object from a form file.
    ///
    /// # Arguments
    ///
    /// * `file` - The form file.
    /// * `symbols` - The file's ID symbols ([`id_symbols`]).
    /// * `number` - The object number, which must be in the file.
    ///
    /// # Returns
    ///
    /// What the file says about the object.
    ///
    /// # Errors
    ///
    /// The errors of [`loader::named_values`].
    fn read(file: &FormFile, symbols: &HashMap<u32, String>, number: u32) -> Result<Self> {
        Ok(Self {
            name: symbols.get(&number).cloned(),
            record: file.objects[number as usize].clone(),
            values: loader::named_values(file, number)?,
        })
    }

    /// Returns the value the form gave a named property.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name.
    ///
    /// # Returns
    ///
    /// The value, or `None` if the form does not set the property.
    fn value(&self, name: &str) -> Option<&PropertyValue> {
        self.values
            .iter()
            .find(|(set, _)| set == name)
            .map(|(_, value)| value)
    }

    /// Returns the object's child layout.
    ///
    /// # Returns
    ///
    /// The stored child layout, or `None` if the object has none.
    fn child_layout(&self) -> Option<&ChildLayout> {
        self.record
            .properties
            .iter()
            .find_map(|property| match property {
                Property::ChildLayout(child) => Some(child),
                _ => None,
            })
    }
}

/// Lists a file's ID symbols by object number.
///
/// # Arguments
///
/// * `file` - The form file.
///
/// # Returns
///
/// The name of each object that has an ID symbol; the first symbol of an object wins.
fn id_symbols(file: &FormFile) -> HashMap<u32, String> {
    let mut symbols = HashMap::new();

    for symbol in file.symbols.iter().filter(|s| s.kind == SymbolKind::Id) {
        symbols
            .entry(symbol.id)
            .or_insert_with(|| symbol.name.clone());
    }

    symbols
}

/// Collects the validation a form file stores, by the widget each object became, so two files
/// can be compared.
///
/// # Arguments
///
/// * `objects` - Each object's widget and record.
///
/// # Returns
///
/// The validators and validation settings of each widget that has any.
fn stored_validators<'a>(
    objects: impl Iterator<Item = (WidgetId, &'a ObjectRecord)>,
) -> HashMap<WidgetId, Vec<Property>> {
    objects
        .filter_map(|(id, record)| {
            let stored: Vec<Property> = record
                .properties
                .iter()
                .filter(|property| {
                    matches!(
                        property,
                        Property::Validator(_) | Property::ValidationSettings(_)
                    )
                })
                .cloned()
                .collect();

            (!stored.is_empty()).then_some((id, stored))
        })
        .collect()
}

/// Lists a widget and its descendants.
///
/// # Arguments
///
/// * `cache` - The widget tree.
/// * `id` - The widget.
///
/// # Returns
///
/// `id` first, then its descendants in the order they are drawn; empty if `id` is not in the
/// tree.
fn tree_order(cache: &WidgetCache, id: WidgetId) -> Vec<WidgetId> {
    let mut order = Vec::new();
    let mut stack = if cache.get(id).is_some() {
        vec![id]
    } else {
        Vec::new()
    };

    while let Some(current) = stack.pop() {
        order.push(current);
        stack.extend(cache.children_of(current).iter().rev());
    }

    order
}

/// A form the engine loaded, with what its file said about each widget, so a reload can tell
/// what a new file changed.
#[derive(Debug)]
pub(crate) struct LoadedForm {
    /// The form's handle, as the application was given it.
    handle: FormHandle,
    /// The widget the form's root is a child of.
    parent: WidgetId,
    /// What the file said about each object, by object number.
    objects: HashMap<u32, Stored>,
}

impl LoadedForm {
    /// Remembers a form that was just loaded.
    ///
    /// # Arguments
    ///
    /// * `file` - The file the form was loaded from.
    /// * `handle` - The handle loading returned.
    /// * `parent` - The widget the form's root was added to.
    ///
    /// # Returns
    ///
    /// The loaded form.
    pub(crate) fn new(file: &FormFile, handle: &FormHandle, parent: WidgetId) -> Self {
        let symbols = id_symbols(file);
        let objects = handle
            .objects()
            .filter(|(number, _)| (*number as usize) < file.objects.len())
            .filter_map(|(number, _)| Some((number, Stored::read(file, &symbols, number).ok()?)))
            .collect();

        Self {
            handle: handle.clone(),
            parent,
            objects,
        }
    }

    /// Returns the form's name.
    ///
    /// # Returns
    ///
    /// The name the form has in its file.
    pub(crate) fn name(&self) -> &str {
        self.handle.name()
    }

    /// Returns the form's root widget.
    ///
    /// # Returns
    ///
    /// The ID of the widget made from the form's root object.
    pub(crate) fn root(&self) -> WidgetId {
        self.handle.root()
    }

    /// Returns the form's handle.
    ///
    /// # Returns
    ///
    /// The handle, to look widgets up by the names of the form's symbol table.
    #[cfg(all(feature = "devtools", debug_assertions))]
    pub(crate) fn handle(&self) -> &FormHandle {
        &self.handle
    }

    /// Reads what the person changed in the form's named widgets: the value properties
    /// ([`VALUE_PROPERTIES`]) that differ from what the form file gave, or that it does not give.
    ///
    /// # Arguments
    ///
    /// * `cache` - The widget tree the form is in.
    ///
    /// # Returns
    ///
    /// Each widget's name, the property's name, and its value, sorted by name.
    #[cfg(all(feature = "devtools", debug_assertions))]
    pub(crate) fn changed_values(
        &self,
        cache: &WidgetCache,
    ) -> Vec<(String, String, PropertyValue)> {
        let mut values = Vec::new();

        for (name, number) in self.handle.names() {
            let Some(widget) = self.handle.id(number).and_then(|id| cache.get(id)) else {
                continue;
            };
            let stored = self.objects.get(&number);

            for property in widget.properties() {
                let given = stored.and_then(|stored| stored.value(&property.name));

                if VALUE_PROPERTIES.contains(&property.name.as_str())
                    && given != Some(&property.value)
                {
                    values.push((name.to_string(), property.name, property.value));
                }
            }
        }

        values.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
        values
    }

    /// Replaces the form's handle, once the engine has bound its actions.
    ///
    /// # Arguments
    ///
    /// * `handle` - The handle the application is given.
    pub(crate) fn set_handle(&mut self, handle: &FormHandle) {
        self.handle = handle.clone();
    }
}

/// The names of the properties that hold what a person enters: the text of a field, the value
/// of a slider, whether a box is checked, and which item is chosen.
#[cfg(all(feature = "devtools", debug_assertions))]
const VALUE_PROPERTIES: [&str; 5] = ["text", "value", "checked", "selected", "selected_index"];

/// One object of the new form, built and matched.
struct Step {
    /// The object number in the new file.
    number: u32,
    /// The widget a fresh load of the object gives.
    fresh: Box<dyn Widget>,
    /// What the new file says about the object.
    new: Stored,
    /// The widget the object is matched to, and what the old file said about it.
    old: Option<(WidgetId, Stored)>,
}

/// How a matched widget took what the form changed.
enum Update {
    /// Nothing the form says about the widget changed.
    Same,
    /// The changes were applied to the widget.
    Changed,
    /// The form changed a property the widget only reads when it is created.
    Replace,
}

/// A reload that is ready to be applied: every new widget is built, and nothing can fail.
pub(crate) struct Plan {
    /// The form's name.
    name: String,
    /// The widget the form's root is a child of.
    parent: WidgetId,
    /// The root's object number in the new file.
    root: u32,
    /// The form's root widget before the reload.
    old_root: WidgetId,
    /// The new form's objects, parents first.
    steps: Vec<Step>,
    /// The old widgets no object of the new form is matched to.
    removed: Vec<ReloadedWidget>,
    /// The validation stored with the new form, still referring to object numbers.
    validation: Option<FormValidation>,
    /// The validation the old file stored, by widget ([`stored_validators`]).
    old_validators: HashMap<WidgetId, Vec<Property>>,
}

/// What [`Plan::apply`] did.
pub(crate) struct Applied {
    /// The form as it is now.  Its handle has no unbound actions recorded yet.
    pub(crate) form: LoadedForm,
    /// The widgets that stayed.
    pub(crate) kept: Vec<ReloadedWidget>,
    /// The widgets built from the new form, each with its registered type name.
    pub(crate) added: Vec<(ReloadedWidget, String)>,
    /// The widgets taken out of the window.
    pub(crate) removed: Vec<ReloadedWidget>,
}

/// Prepares a reload: builds every widget of the new form and matches each object to a widget
/// of the loaded form (see the [module documentation](self)).  The window is not changed.
///
/// # Arguments
///
/// * `cache` - The widget tree the form is in.
/// * `registry` - The widget registry that creates each object.
/// * `checks` - The functions of the form's custom checks, by name.
/// * `loaded` - The form as it was loaded.
/// * `file` - The new form file.
///
/// # Returns
///
/// The plan, for [`Plan::apply`].
///
/// # Errors
///
/// The errors of [`loader::load_with_checks`]: the file is inconsistent, it has no form of this
/// name, a widget type is unknown, a property is missing or invalid, a custom check has no
/// function, or the form's parent is gone.
pub(crate) fn plan(
    cache: &WidgetCache,
    registry: &WidgetRegistry,
    checks: &CustomChecks,
    loaded: &LoadedForm,
    file: &FormFile,
) -> Result<Plan> {
    let name = loaded.name();

    file.validate()
        .map_err(|e| Error::form_file(name, e.to_string()))?;

    let entry = file
        .form(name)
        .ok_or_else(|| Error::form_file(name, "no form with this name in the file"))?;

    if cache.get(loaded.parent).is_none() {
        return Err(Error::UnknownWidget { id: loaded.parent });
    }

    let order = loader::object_order(file, entry.root);
    let symbols = id_symbols(file);
    // The widgets of the loaded form that are still in the window, by old object number.
    let old: HashMap<u32, (WidgetId, &Stored)> = loaded
        .handle
        .objects()
        .filter(|(_, id)| cache.get(*id).is_some())
        .filter_map(|(number, id)| Some((number, (id, loaded.objects.get(&number)?))))
        .collect();
    let by_name: HashMap<&str, u32> = old
        .iter()
        .filter_map(|(&number, (_, stored))| Some((stored.name.as_deref()?, number)))
        .collect();
    let same_type = |new: u32, old_number: u32| {
        old[&old_number].1.record.type_name == file.objects[new as usize].type_name
    };
    let mut matched: HashMap<u32, u32> = HashMap::new();
    let mut taken: HashSet<u32> = HashSet::new();

    // By name first: a widget that was moved or renumbered is still the same widget.
    for &number in &order {
        if let Some(&old_number) = symbols
            .get(&number)
            .and_then(|symbol| by_name.get(symbol.as_str()))
            && same_type(number, old_number)
            && taken.insert(old_number)
        {
            matched.insert(number, old_number);
        }
    }

    // Then by object number: a widget that was renamed, or has no name, is still the same one.
    for &number in &order {
        if !matched.contains_key(&number)
            && old.contains_key(&number)
            && same_type(number, number)
            && taken.insert(number)
        {
            matched.insert(number, number);
        }
    }

    let mut steps = Vec::with_capacity(order.len());

    for &number in &order {
        steps.push(Step {
            number,
            fresh: loader::build(registry, file, name, number)?,
            new: Stored::read(file, &symbols, number)?,
            old: matched
                .get(&number)
                .map(|old_number| (old[old_number].0, old[old_number].1.clone())),
        });
    }

    let validation = loader::checked_validation(file, name, entry.root, &order, checks)?;
    let mut removed: Vec<ReloadedWidget> = old
        .iter()
        .filter(|(number, _)| !taken.contains(number))
        .map(|(_, (id, stored))| ReloadedWidget {
            id: *id,
            name: stored.name.clone(),
        })
        .collect();

    removed.sort_by_key(|widget| widget.id);

    Ok(Plan {
        name: name.to_string(),
        parent: loaded.parent,
        root: entry.root,
        old_root: loaded.root(),
        steps,
        removed,
        validation,
        old_validators: stored_validators(old.values().map(|(id, stored)| (*id, &stored.record))),
    })
}

/// Applies what a new form file changed to a widget it is matched to.
///
/// # Arguments
///
/// * `cache` - The widget tree.
/// * `id` - The matched widget.
/// * `old` - What the old file said about it.
/// * `new` - What the new file says about it.
/// * `fresh` - The widget a fresh load of the new object gives, for the values the form leaves
///   to the widget.
///
/// # Returns
///
/// Whether anything changed, or [`Update::Replace`] when the widget cannot take a change.
fn update(
    cache: &mut WidgetCache,
    id: WidgetId,
    old: &Stored,
    new: &Stored,
    fresh: &dyn Widget,
) -> Update {
    let mut changed = false;

    for (name, value) in &new.values {
        if old.value(name) == Some(value) {
            continue;
        }

        if name != ACTION_PROPERTY && cache.set_property(id, name, value).is_err() {
            return Update::Replace;
        }

        changed = true;
    }

    // A property the form no longer sets goes back to what a newly built widget has.
    for (name, _) in &old.values {
        if new.value(name).is_some() || name == ACTION_PROPERTY {
            continue;
        }

        let default = fresh
            .properties()
            .into_iter()
            .find(|property| property.name == *name);

        match default {
            Some(property) if cache.set_property(id, name, &property.value).is_ok() => {}
            _ => return Update::Replace,
        }

        changed = true;
    }

    let Some(widget) = cache.get_mut(id) else {
        return Update::Replace;
    };
    let (was, now) = (&old.record, &new.record);
    let mut touched = false;

    if (was.x, was.y) != (now.x, now.y) {
        widget.set_origin(fresh.get_origin());
        touched = true;
    }

    if (was.width, was.height) != (now.width, now.height) {
        widget.set_size(fresh.get_size());
        touched = true;
    }

    if was.behavior != now.behavior {
        widget.set_behavior(fresh.behavior());
        touched = true;
    }

    if was.state != now.state {
        // What the user is doing to the widget right now is not the form's to change.
        let live = VisualState::PRESSED
            | VisualState::FOCUSED
            | VisualState::HOVERED
            | VisualState::DRAG_OVER
            | VisualState::FOCUS_HIDDEN;

        widget.set_state((widget.state() & live) | (fresh.state() & !live));
        touched = true;
    }

    if was.anchors != now.anchors {
        widget.set_anchors(fresh.anchors());
        touched = true;
    }

    if old.child_layout() != new.child_layout() {
        widget.set_layout_params(fresh.layout_params());
        touched = true;
    }

    // A widget named after its ID symbol follows the symbol's new name.
    if old.name != new.name && widget.name() == old.name.as_deref() {
        widget.set_name(new.name.as_deref());
        touched = true;
    }

    if touched {
        widget.set_invalidated(true);
    }

    if changed || touched {
        Update::Changed
    } else {
        Update::Same
    }
}

/// Moves the keyboard focus off a widget that is about to be removed, to the nearest widget of
/// the form that stays: the first that can take focus after the closest widget that was before
/// the focused one and stays, or else the closest before it.
///
/// # Arguments
///
/// * `cache` - The widget tree, with the new widgets in and the old ones not yet removed.
/// * `before` - The form's widgets before the reload, in the order they were drawn.
/// * `root` - The form's root widget now.
/// * `removed` - The widgets about to be removed.
fn move_focus(
    cache: &mut WidgetCache,
    before: &[WidgetId],
    root: WidgetId,
    removed: &[ReloadedWidget],
) {
    let doomed: HashSet<WidgetId> = removed
        .iter()
        .flat_map(|widget| tree_order(cache, widget.id))
        .collect();
    let Some(focused) = cache.focused().filter(|id| doomed.contains(id)) else {
        return;
    };
    let after: Vec<WidgetId> = tree_order(cache, root)
        .into_iter()
        .filter(|id| !doomed.contains(id))
        .collect();
    let anchor = before.iter().position(|id| *id == focused).and_then(|at| {
        before[..at]
            .iter()
            .rev()
            .find_map(|id| after.iter().position(|stays| stays == id))
    });
    let candidates: Vec<WidgetId> = match anchor {
        Some(at) => after[at + 1..]
            .iter()
            .chain(after[..=at].iter().rev())
            .copied()
            .collect(),
        None => after,
    };

    for candidate in candidates {
        if cache.set_focus(candidate) {
            break;
        }
    }
}

impl Plan {
    /// Carries the reload out.
    ///
    /// # Arguments
    ///
    /// * `cache` - The widget tree the plan was made for, unchanged since.
    /// * `file` - The new form file the plan was made from.
    ///
    /// # Returns
    ///
    /// The form as it is now, and the widgets kept, added, and removed.
    pub(crate) fn apply(self, cache: &mut WidgetCache, file: &FormFile) -> Applied {
        let before = tree_order(cache, self.old_root);
        let mut ids: HashMap<u32, WidgetId> = HashMap::new();
        let mut objects: HashMap<u32, Stored> = HashMap::new();
        let mut order = Vec::with_capacity(self.steps.len());
        let mut kept = Vec::new();
        let mut added = Vec::new();
        let mut removed = self.removed;
        // The kept containers whose stored layout the form changed.
        let mut new_layout: HashSet<u32> = HashSet::new();

        loader::install_image_lists(file);

        for step in self.steps {
            let Step {
                number,
                fresh,
                new,
                old,
            } = step;
            let record = &file.objects[number as usize];
            let owner = if number == self.root {
                Some(self.parent)
            } else {
                ids.get(&record.parent).copied()
            };
            let Some(owner) = owner else {
                continue;
            };
            let stays = old.and_then(|(id, old)| {
                let outcome = update(cache, id, &old, &new, fresh.as_ref());

                if matches!(outcome, Update::Replace) {
                    removed.push(ReloadedWidget { id, name: old.name });
                    return None;
                }

                if loader::stored_spec(&old.record) != loader::stored_spec(record) {
                    new_layout.insert(number);
                }

                Some((id, matches!(outcome, Update::Changed)))
            });
            let id = match stays {
                Some((id, changed)) => {
                    let moved = cache.get(id).map(|widget| widget.get_parent()) != Some(owner)
                        && cache.reparent(id, owner).is_ok();

                    if (changed && !moved)
                        && let Some(parent) = cache.get_mut(owner)
                    {
                        parent.request_layout();
                    }

                    kept.push(ReloadedWidget {
                        id,
                        name: new.name.clone(),
                    });
                    id
                }
                None => {
                    let Ok(id) = cache.try_add_child(owner, fresh) else {
                        continue;
                    };

                    // Named after its ID symbol, as a loaded widget is.
                    if let Some(widget) = cache.get_mut(id)
                        && widget.name().is_none()
                    {
                        widget.set_name(new.name.as_deref());
                    }

                    added.push((
                        ReloadedWidget {
                            id,
                            name: new.name.clone(),
                        },
                        record.type_name.clone(),
                    ));
                    id
                }
            };

            ids.insert(number, id);
            objects.insert(number, new);
            order.push(number);
        }

        for &number in &order {
            let is_form = loader::stored_spec(&file.objects[number as usize])
                .is_some_and(|spec| spec.kind == 3);

            // A Form layout's rows name its children, so it is always made again.
            if (is_form || new_layout.contains(&number))
                && let Ok(layout) = loader::object_layout(file, number, &|n| ids.get(&n).copied())
                && let Some(widget) = cache.get_mut(ids[&number])
            {
                match layout {
                    Some(layout) => widget.set_layout(layout),
                    None => widget.remove_layout(),
                }

                widget.request_layout();
            }
        }

        // Children follow the order the form lists them in.
        for &number in &order {
            let wanted: Vec<WidgetId> = file
                .children(number)
                .into_iter()
                .filter_map(|child| ids.get(&child).copied())
                .collect();
            let current: Vec<WidgetId> = cache
                .children_of(ids[&number])
                .iter()
                .copied()
                .filter(|child| wanted.contains(child))
                .collect();

            if current != wanted {
                for child in wanted {
                    let _ = cache.set_stacking_index(child, usize::MAX);
                }
            }
        }

        let root = ids.get(&self.root).copied().unwrap_or(self.old_root);

        move_focus(cache, &before, root, &removed);

        for widget in &removed {
            // A widget inside one that was removed first is already gone.
            let _ = cache.remove(widget.id);
        }

        // The validation is replaced only when the form changed it, so the errors it shows
        // and the custom checks the application bound stay otherwise.
        let validators = stored_validators(
            objects
                .iter()
                .map(|(number, new)| (ids[number], &new.record)),
        );

        if validators != self.old_validators || root != self.old_root {
            cache.remove_validation(self.old_root);

            if let Some(validation) = self.validation {
                let mut validation = validation.named(&self.name);

                validation.remap(|number| ids.get(&number).copied());
                cache.set_validation(validation);
            }
        }

        let action_names = loader::action_names(file, &order, &ids);
        let handle = FormHandle::from_parts(&self.name, root, ids, file, action_names);

        Applied {
            form: LoadedForm {
                handle,
                parent: self.parent,
                objects,
            },
            kept,
            added,
            removed,
        }
    }
}

impl Applied {
    /// Returns the handle of the form as it is now.
    ///
    /// # Returns
    ///
    /// The handle, with no unbound actions recorded yet.
    pub(crate) fn handle(&self) -> FormHandle {
        self.form.handle.clone()
    }
}
