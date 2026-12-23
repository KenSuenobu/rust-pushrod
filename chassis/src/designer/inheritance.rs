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

//! # Visual form inheritance
//!
//! A form can derive from a **base form**: it shows the base's widgets and adds its own, so the
//! frame that dialogs share (a title area, a button row, a logo) is drawn once.  Changing the
//! base changes every form derived from it.
//!
//! | Gesture | What it does |
//! |---|---|
//! | **Project ▸ Add Derived Form…** | asks for a name and adds a form derived from the open form ([`derive_form`]) |
//! | Change the base form | every derived form follows on the next edit, undo, redo, and Save ([`sync`]) |
//! | Change an inherited widget on a derived form | that property becomes an **override**: the base no longer changes it |
//! | Set an overridden property back to the base's value | the override is dropped, and the base changes it again |
//! | Delete or cut an inherited widget | refused: it belongs to the base form ([`any_inherited`]) |
//! | Delete a base form | refused while a form derives from it ([`derived_users`]) |
//!
//! * **Stored in the resource file.**  A derived form is a whole form: it holds a copy of each
//!   of the base's widgets, so Pushrod loads it, and the generated code builds it, as any other
//!   form.  Three named properties tie it to its base, and Pushrod's loader ignores them:
//!   [`BASE_PROPERTY`] on the form's root (the base form's stable ID), [`INHERITS_PROPERTY`] on
//!   each inherited widget (the object number of the base's widget it copies), and
//!   [`OVERRIDES_PROPERTY`] on an inherited widget whose properties differ from the base (their
//!   names, separated by commas, such as `text,x`).
//! * **The base is built first.**  In every container, the inherited widgets come before the
//!   derived form's own widgets, in the base's order, so the loader and the generated code
//!   build the base's widgets first and the derived form's own on top of them.
//! * **Overrides survive.**  [`sync`] copies the base into each derived form, property by
//!   property ([`field_keys`]), but leaves each overridden property as the derived form has it.
//!   An inherited widget the base no longer has is removed; the derived form's own widgets
//!   inside it move to the form itself.
//! * **Marked.**  Each inherited widget has a small square in its upper left-hand corner on the
//!   design surface: filled while it follows the base, hollow once it has an override
//!   ([`InheritedMarker`]).  Flat, as Pushrod draws everything: no bevel, gradient, shadow, glass,
//!   or rounded corner.
//!
//! ```mermaid
//! flowchart LR
//!     base[Base form] -->|sync| copies[Inherited widgets]
//!     overrides[Overrides] -->|kept| copies
//!     copies --> derived[Derived form]
//!     own[Own widgets] --> derived
//!     edit[Edit of an inherited widget] -->|records| overrides
//!     derived --> load[Loader and generated code: base widgets first]
//! ```

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::form::{FormFile, FormValue, NO_OBJECT, ObjectRecord, Property, Symbol, SymbolKind};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::paint::Painter;
use pushrod::widget::{Widget, WidgetCore};

use crate::app::ChassisState;
use crate::designer::history::subtree;
use crate::designer::placement::unlink;
use crate::designer::surface::clear_layer;
use crate::project::resources::{ResourceError, ResourceKind, validate_name};

/// The named property on a derived form's root that holds its base form's stable ID.
pub const BASE_PROPERTY: &str = "chassis.base";

/// The named property on an inherited widget that holds the object number of the base form's
/// widget it copies.
pub const INHERITS_PROPERTY: &str = "chassis.inherits";

/// The named property on an inherited widget (or a derived form's root) that lists its
/// overridden properties, separated by commas.
pub const OVERRIDES_PROPERTY: &str = "chassis.overrides";

/// The key of an object's ID symbol (its name) among its properties.
pub const NAME_KEY: &str = "name";

/// The side of the square that marks an inherited widget, in pixels.
pub const MARKER_SIZE: u32 = 6;

/// How far the square is set in from the widget's top and left edges, in pixels: as far as the
/// code indicator is from the right edge, so a selection handle never runs into it.
pub const MARKER_INSET: i32 = 4;

/// The color of the square.
pub const MARKER_INK: Color = Color::GRAY;

/// Says whether a named property is one of inheritance's own marks, which are never copied
/// from a base and never count as an override.
///
/// # Arguments
///
/// * `name` - The property name.
///
/// # Returns
///
/// `true` for [`BASE_PROPERTY`], [`INHERITS_PROPERTY`], and [`OVERRIDES_PROPERTY`].
pub fn is_mark(name: &str) -> bool {
    [BASE_PROPERTY, INHERITS_PROPERTY, OVERRIDES_PROPERTY].contains(&name)
}

/// Returns the value of a named property of an object.
///
/// # Arguments
///
/// * `record` - The object.
/// * `name` - The property name.
///
/// # Returns
///
/// The value, or `None` when the object does not have the property.
fn named<'a>(record: &'a ObjectRecord, name: &str) -> Option<&'a FormValue> {
    record.properties.iter().find_map(|p| match p {
        Property::Named { name: n, value } if n == name => Some(value),
        _ => None,
    })
}

/// Sets, or with `None` removes, a named property of an object.
///
/// # Arguments
///
/// * `record` - The object.
/// * `name` - The property name.
/// * `value` - The new value; `None` removes the property.
fn set_named(record: &mut ObjectRecord, name: &str, value: Option<FormValue>) {
    let at = record
        .properties
        .iter()
        .position(|p| matches!(p, Property::Named { name: n, .. } if n == name));

    match (at, value) {
        (Some(at), Some(value)) => record.properties[at] = Property::named(name, value),
        (Some(at), None) => {
            record.properties.remove(at);
        }
        (None, Some(value)) => record.properties.push(Property::named(name, value)),
        (None, None) => {}
    }
}

/// Reads a whole-number mark.
///
/// # Arguments
///
/// * `record` - The object.
/// * `name` - The mark: [`BASE_PROPERTY`] or [`INHERITS_PROPERTY`].
///
/// # Returns
///
/// The number, or `None` when the object has no such mark or it is not a whole number in range.
fn number_mark(record: &ObjectRecord, name: &str) -> Option<u32> {
    match named(record, name)? {
        FormValue::Int(n) => u32::try_from(*n).ok(),
        _ => None,
    }
}

/// Returns the stable ID of a form's base form.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `form` - The form's ID.
///
/// # Returns
///
/// The base form's ID, or `None` when the form derives from no form.
pub fn base_of(file: &FormFile, form: u32) -> Option<u32> {
    let root = file.form_by_id(form)?.root;

    number_mark(file.objects.get(root as usize)?, BASE_PROPERTY)
}

/// Returns the name of a form's base form.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `form` - The form's name.
///
/// # Returns
///
/// The base form's name, or `None` when the form derives from no form, or its base is gone.
pub fn base_name(file: &FormFile, form: &str) -> Option<String> {
    let id = file.form(form)?.id;

    file.form_by_id(base_of(file, id)?)
        .map(|entry| entry.name.clone())
}

/// Returns the forms that derive directly from a form.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `base` - The base form's ID.
///
/// # Returns
///
/// The derived forms' IDs, in file order.
pub fn derived_from(file: &FormFile, base: u32) -> Vec<u32> {
    file.forms
        .iter()
        .filter(|form| form.id != base && base_of(file, form.id) == Some(base))
        .map(|form| form.id)
        .collect()
}

/// Lists the forms that keep a form from being deleted: those derived from it.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `base` - The form's ID.
///
/// # Returns
///
/// Such as `form OrderDialog`, one per derived form.
pub fn derived_users(file: &FormFile, base: u32) -> Vec<String> {
    derived_from(file, base)
        .into_iter()
        .filter_map(|id| file.form_by_id(id))
        .map(|form| format!("form {}", form.name))
        .collect()
}

/// Returns the object number of the base form's widget an inherited widget copies.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The widget's object number.
///
/// # Returns
///
/// The base widget's object number, or `None` when the widget is the derived form's own.
pub fn inherited_from(file: &FormFile, object: u32) -> Option<u32> {
    number_mark(file.objects.get(object as usize)?, INHERITS_PROPERTY)
}

/// Makes a widget the form's own: removes its inheritance marks, as when it is copied to the
/// clipboard, so a pasted copy is never taken for an inherited widget.
///
/// # Arguments
///
/// * `record` - The widget.
pub fn detach(record: &mut ObjectRecord) {
    set_named(record, INHERITS_PROPERTY, None);
    set_named(record, OVERRIDES_PROPERTY, None);
}

/// Says whether any of some widgets is inherited from a base form.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `objects` - The widgets' object numbers.
///
/// # Returns
///
/// `true` if at least one of them is inherited.
pub fn any_inherited(file: &FormFile, objects: &[u32]) -> bool {
    objects
        .iter()
        .any(|&object| inherited_from(file, object).is_some())
}

/// Returns the overridden properties of an inherited widget, or of a derived form's root.
///
/// # Arguments
///
/// * `record` - The object.
///
/// # Returns
///
/// The overridden keys ([`field_keys`]), sorted; empty when none.
pub fn overrides(record: &ObjectRecord) -> BTreeSet<String> {
    match named(record, OVERRIDES_PROPERTY) {
        Some(FormValue::Text(text)) => text
            .split(',')
            .map(str::trim)
            .filter(|key| !key.is_empty())
            .map(str::to_string)
            .collect(),
        _ => BTreeSet::new(),
    }
}

/// Stores the overridden properties of an object; an empty set removes the mark.
///
/// # Arguments
///
/// * `record` - The object.
/// * `keys` - The overridden keys.
fn set_overrides(record: &mut ObjectRecord, keys: &BTreeSet<String>) {
    let value = (!keys.is_empty())
        .then(|| FormValue::Text(keys.iter().cloned().collect::<Vec<String>>().join(",")));

    set_named(record, OVERRIDES_PROPERTY, value);
}

/// Returns the key a property is compared and overridden by: a named property by its name, and
/// the other property kinds by `layout`, `child_layout`, or `validation`.
///
/// # Arguments
///
/// * `property` - The property.
///
/// # Returns
///
/// The key, or `None` for one of inheritance's own marks ([`is_mark`]).
fn property_key(property: &Property) -> Option<String> {
    match property {
        Property::Named { name, .. } if is_mark(name) => None,
        Property::Named { name, .. } => Some(name.clone()),
        Property::Layout(_) => Some("layout".to_string()),
        Property::ChildLayout(_) => Some("child_layout".to_string()),
        Property::Validator(_) | Property::ValidationSettings(_) => Some("validation".to_string()),
        _ => None,
    }
}

/// Lists the keys of everything an object inherits: its place and size, its behavior, state,
/// and anchors, and each of its properties: a named property by its name, the other kinds by
/// `layout`, `child_layout`, or `validation`.
///
/// # Arguments
///
/// * `record` - The object.
///
/// # Returns
///
/// `x`, `y`, `width`, `height`, `behavior`, `state`, `anchors`, then the property keys.
pub fn field_keys(record: &ObjectRecord) -> BTreeSet<String> {
    ["x", "y", "width", "height", "behavior", "state", "anchors"]
        .into_iter()
        .map(str::to_string)
        .chain(record.properties.iter().filter_map(property_key))
        .collect()
}

/// The value of one key of an object, for comparing a copy with its base.
#[derive(Debug, Clone, PartialEq)]
enum FieldValue {
    /// A number: `x`, `y`, `width`, `height`, `behavior`, `state`, or `anchors`.
    Number(i64),
    /// The properties with the key, in order; empty when the object has none.
    Properties(Vec<Property>),
}

/// Reads one key of an object.
///
/// # Arguments
///
/// * `record` - The object.
/// * `key` - The key ([`field_keys`]).
///
/// # Returns
///
/// Its value.
fn field(record: &ObjectRecord, key: &str) -> FieldValue {
    match key {
        "x" => FieldValue::Number(i64::from(record.x)),
        "y" => FieldValue::Number(i64::from(record.y)),
        "width" => FieldValue::Number(i64::from(record.width)),
        "height" => FieldValue::Number(i64::from(record.height)),
        "behavior" => FieldValue::Number(i64::from(record.behavior)),
        "state" => FieldValue::Number(i64::from(record.state)),
        "anchors" => FieldValue::Number(i64::from(record.anchors)),
        _ => FieldValue::Properties(
            record
                .properties
                .iter()
                .filter(|p| property_key(p).as_deref() == Some(key))
                .cloned()
                .collect(),
        ),
    }
}

/// Copies one key of the base's widget onto its copy.
///
/// # Arguments
///
/// * `copy` - The inherited widget.
/// * `base` - The base form's widget.
/// * `key` - The key ([`field_keys`]).
/// * `numbers` - The copy of each base widget, to point a validator that names another widget
///   at that widget's copy.
fn copy_field(
    copy: &mut ObjectRecord,
    base: &ObjectRecord,
    key: &str,
    numbers: &HashMap<u32, u32>,
) {
    match key {
        "x" => copy.x = base.x,
        "y" => copy.y = base.y,
        "width" => copy.width = base.width,
        "height" => copy.height = base.height,
        "behavior" => copy.behavior = base.behavior,
        "state" => copy.state = base.state,
        "anchors" => copy.anchors = base.anchors,
        _ => {
            // Replaced where the first one was, or added at the end.
            let at = copy
                .properties
                .iter()
                .position(|p| property_key(p).as_deref() == Some(key));
            let wanted: Vec<Property> = base
                .properties
                .iter()
                .filter(|p| property_key(p).as_deref() == Some(key))
                .cloned()
                .map(|p| retarget(p, numbers))
                .collect();

            copy.properties
                .retain(|p| property_key(p).as_deref() != Some(key));

            let at = at
                .unwrap_or(copy.properties.len())
                .min(copy.properties.len());

            copy.properties.splice(at..at, wanted);
        }
    }
}

/// Points a validator that compares with another widget at that widget's copy.
///
/// # Arguments
///
/// * `property` - A property of a base form's widget.
/// * `numbers` - The copy of each base widget.
///
/// # Returns
///
/// The property for the copy.
fn retarget(property: Property, numbers: &HashMap<u32, u32>) -> Property {
    match property {
        Property::Validator(mut record) if record.object != NO_OBJECT => {
            if let Some(&copy) = numbers.get(&record.object) {
                record.object = copy;
            }

            Property::Validator(record)
        }
        other => other,
    }
}

/// Returns an object's ID symbol.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The object.
///
/// # Returns
///
/// Its name; `None` when it has none.
fn symbol(file: &FormFile, object: u32) -> Option<String> {
    symbol_in(&file.symbols, object)
}

/// Returns an object's ID symbol from a symbol table.
///
/// # Arguments
///
/// * `symbols` - The symbol table.
/// * `object` - The object.
///
/// # Returns
///
/// Its name; `None` when it has none.
fn symbol_in(symbols: &[Symbol], object: u32) -> Option<String> {
    symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.id == object)
        .map(|s| s.name.clone())
}

/// Sets, or with `None` removes, an object's ID symbol.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The object.
/// * `name` - The new name.
fn set_symbol(file: &mut FormFile, object: u32, name: Option<&str>) {
    let at = file
        .symbols
        .iter()
        .position(|s| s.kind == SymbolKind::Id && s.id == object);

    match (at, name) {
        (Some(at), Some(name)) => file.symbols[at].name = name.to_string(),
        (Some(at), None) => {
            file.symbols.remove(at);
        }
        (None, Some(name)) => file.add_symbol(SymbolKind::Id, object, name),
        (None, None) => {}
    }
}

/// Returns the name an inherited widget takes from its base: the base widget's name, or, when
/// another widget of the derived form already has it, that name and the first free number
/// from 2.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `root` - The derived form's root.
/// * `copy` - The inherited widget.
/// * `base` - The base widget's name.
///
/// # Returns
///
/// The name.
fn inherited_name(file: &FormFile, root: u32, copy: u32, base: &str) -> String {
    let taken: BTreeSet<String> = subtree(file, root)
        .into_iter()
        .filter(|&other| other != copy)
        .filter_map(|other| symbol(file, other))
        .collect();

    if !taken.contains(base) {
        return base.to_string();
    }

    (2u32..)
        .map(|n| format!("{base}{n}"))
        .find(|name| !taken.contains(name))
        .unwrap_or_else(|| base.to_string())
}

/// Links an object into a parent's children at a place.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `parent` - The parent.
/// * `object` - The object, not linked anywhere.
/// * `index` - Its place among the children; past the end puts it last.
fn link_at(file: &mut FormFile, parent: u32, object: u32, index: usize) {
    let children = file.children(parent);
    let index = index.min(children.len());
    let next = children.get(index).copied().unwrap_or(NO_OBJECT);

    if index == 0 {
        file.objects[parent as usize].first_child = object;
    } else {
        file.objects[children[index - 1] as usize].next_sibling = object;
    }

    let record = &mut file.objects[object as usize];

    record.parent = parent;
    record.next_sibling = next;
}

/// Adds a form derived from another: its root copies the base's root, it holds a copy of each
/// of the base's widgets, and it has none of its own yet.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `base` - The base form's name.
/// * `name` - The new form's name.
///
/// # Returns
///
/// The new form's ID.
///
/// # Errors
///
/// A [`ResourceError`] if the name is refused
/// ([`validate_name`]) or there is no form named
/// `base`.
pub fn derive_form(file: &mut FormFile, base: &str, name: &str) -> Result<u32, ResourceError> {
    validate_name(file, ResourceKind::Forms, name, None)?;

    let Some(entry) = file.form(base).cloned() else {
        return Err(ResourceError(format!("There is no form named {base}")));
    };
    let mut root = ObjectRecord::new(&file.objects[entry.root as usize].type_name);

    set_named(
        &mut root,
        BASE_PROPERTY,
        Some(FormValue::Int(entry.id as i64)),
    );

    let root = file.add_object(None, root);
    let id = file.add_form(name, root);

    sync_form(file, id, None);
    Ok(id)
}

/// The widgets of a resource file as a sync left them: its objects and ID symbols, without
/// the images and other resources, so keeping one after every edit stays cheap.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snapshot {
    /// The object table.
    pub objects: Vec<ObjectRecord>,
    /// The symbol table.
    pub symbols: Vec<Symbol>,
}

impl Snapshot {
    /// Takes the snapshot of a file.
    ///
    /// # Arguments
    ///
    /// * `file` - The resource file.
    ///
    /// # Returns
    ///
    /// Its objects and symbols.
    pub fn of(file: &FormFile) -> Self {
        Self {
            objects: file.objects.clone(),
            symbols: file.symbols.clone(),
        }
    }
}

/// Says whether any form of a file derives from another, so there is something to sync.
///
/// # Arguments
///
/// * `file` - The resource file.
///
/// # Returns
///
/// `true` when at least one form has a base form.
pub fn has_derived(file: &FormFile) -> bool {
    file.forms
        .iter()
        .any(|form| base_of(file, form.id).is_some())
}

/// Lists the derived forms in the order to bring them up to date: each after its base, so a
/// form derived from a derived form sees its base's latest widgets.  Forms whose bases loop
/// back to themselves are left out.
///
/// # Arguments
///
/// * `file` - The resource file.
///
/// # Returns
///
/// The derived forms' IDs.
fn sync_order(file: &FormFile) -> Vec<u32> {
    let bases: BTreeMap<u32, u32> = file
        .forms
        .iter()
        .filter_map(|form| Some((form.id, base_of(file, form.id)?)))
        .filter(|(_, base)| file.form_by_id(*base).is_some())
        .collect();
    let depth = |mut form: u32| -> Option<usize> {
        let mut steps = 0;

        while let Some(&base) = bases.get(&form) {
            steps += 1;
            form = base;

            if steps > bases.len() {
                return None;
            }
        }

        Some(steps)
    };
    let mut order: Vec<(usize, u32)> = bases
        .keys()
        .filter_map(|&form| Some((depth(form)?, form)))
        .collect();

    order.sort();
    order.into_iter().map(|(_, form)| form).collect()
}

/// Brings every derived form up to date with its base: copies the base's widgets, keeping
/// each override, adds the widgets the base gained, and removes those it lost.
///
/// With `previous`, the widgets as the last sync left them, an inherited widget whose property
/// changed since then was changed on the derived form: the property becomes an override, or,
/// when it is back to the base's value, stops being one.  A property that did not change
/// follows the base.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `previous` - The widgets as the last sync left them; `None` to record no new override
///   (when a project is loaded or saved).
///
/// # Returns
///
/// The IDs of the forms whose widgets changed, so a surface showing one can be built again.
pub fn sync(file: &mut FormFile, previous: Option<&Snapshot>) -> Vec<u32> {
    sync_order(file)
        .into_iter()
        .filter(|&form| sync_form(file, form, previous))
        .collect()
}

/// Brings one derived form up to date with its base.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `form` - The derived form's ID.
/// * `previous` - The widgets as the last sync left them, to record the changes of inherited
///   widgets since then as overrides; `None` to record none.
///
/// # Returns
///
/// `true` if a widget of the form was added, removed, moved to another container, or changed.
fn sync_form(file: &mut FormFile, form: u32, previous: Option<&Snapshot>) -> bool {
    let Some(root) = file.form_by_id(form).map(|f| f.root) else {
        return false;
    };
    let Some(base_root) = base_of(file, form)
        .and_then(|base| file.form_by_id(base))
        .map(|f| f.root)
    else {
        return false;
    };
    let before = Snapshot::of(file);
    let base_tree = subtree(file, base_root);
    let base_set: BTreeSet<u32> = base_tree.iter().copied().collect();
    let mut numbers: HashMap<u32, u32> = HashMap::from([(base_root, root)]);
    let mut stale: BTreeSet<u32> = BTreeSet::new();

    // The inherited widgets the form has, by the base widget each copies.
    for object in subtree(file, root).into_iter().skip(1) {
        let Some(base) = inherited_from(file, object) else {
            continue;
        };
        let alive = base != base_root
            && base_set.contains(&base)
            && file.objects[base as usize].type_name == file.objects[object as usize].type_name;

        if !alive {
            stale.insert(object);
        } else if let Entry::Vacant(slot) = numbers.entry(base) {
            slot.insert(object);
        } else {
            // A second copy of the same base widget is the form's own.
            detach(&mut file.objects[object as usize]);
        }
    }

    // Each base widget has a copy in the copy of its container, right after the copies of the
    // base widgets before it, so the inherited widgets come first, in the base's order, even
    // after the base's siblings are reordered (Bring to Front, Send to Back).
    for &base in base_tree.iter().skip(1) {
        let base_parent = file.objects[base as usize].parent;
        let Some(&parent) = numbers.get(&base_parent) else {
            continue;
        };
        let place = file
            .children(base_parent)
            .iter()
            .position(|&sibling| sibling == base)
            .unwrap_or(0);
        let previous = file.children(base_parent)[..place]
            .iter()
            .rev()
            .find_map(|sibling| numbers.get(sibling).copied());
        let index_in = |file: &FormFile| {
            previous
                .and_then(|p| file.children(parent).iter().position(|&c| c == p))
                .map_or(0, |at| at + 1)
        };
        let copy = match numbers.get(&base).copied() {
            Some(copy)
                if file.objects[copy as usize].parent == parent
                    && file.children(parent).get(index_in(file)) == Some(&copy) =>
            {
                copy
            }
            Some(copy) => {
                unlink(file, copy);
                copy
            }
            None => {
                let mut record = ObjectRecord::new(&file.objects[base as usize].type_name);

                set_named(
                    &mut record,
                    INHERITS_PROPERTY,
                    Some(FormValue::Int(base as i64)),
                );

                let copy = file.add_object(None, record);

                numbers.insert(base, copy);
                copy
            }
        };

        if file.objects[copy as usize].parent != parent {
            let index = index_in(file);

            link_at(file, parent, copy, index);
        }
    }

    // Copy the base, key by key, except what the form overrides.
    for &base in &base_tree {
        let Some(&copy) = numbers.get(&base) else {
            continue;
        };
        let base_record = file.objects[base as usize].clone();
        let mut kept = overrides(&file.objects[copy as usize]);
        let keys: BTreeSet<String> = field_keys(&base_record)
            .union(&field_keys(&file.objects[copy as usize]))
            .cloned()
            .collect();
        let base_name = symbol(file, base);
        let expected_name = base_name
            .as_deref()
            .map(|name| inherited_name(file, root, copy, name));

        // The same object, copying the same base widget, as the last sync left it.
        let last = previous
            .and_then(|previous| Some((previous, previous.objects.get(copy as usize)?)))
            .filter(|(_, record)| {
                copy == root || number_mark(record, INHERITS_PROPERTY) == Some(base)
            });

        if let Some((previous, last)) = last {
            let current = file.objects[copy as usize].clone();

            for key in keys
                .iter()
                .filter(|key| field(&current, key) != field(last, key))
            {
                let mut wanted = current.clone();

                copy_field(&mut wanted, &base_record, key, &numbers);

                if field(&wanted, key) == field(&current, key) {
                    kept.remove(key);
                } else {
                    kept.insert(key.clone());
                }
            }

            // The root's name is the form's; only a widget has one to override.
            let name = symbol(file, copy);

            if copy != root && name != symbol_in(&previous.symbols, copy) {
                if name == expected_name {
                    kept.remove(NAME_KEY);
                } else {
                    kept.insert(NAME_KEY.to_string());
                }
            }

            set_overrides(&mut file.objects[copy as usize], &kept);
        }

        for key in keys.iter().filter(|key| !kept.contains(*key)) {
            copy_field(
                &mut file.objects[copy as usize],
                &base_record,
                key,
                &numbers,
            );
        }

        if copy != root && !kept.contains(NAME_KEY) {
            set_symbol(file, copy, expected_name.as_deref());
        }
    }

    // A copy of a widget the base no longer has goes; the form's own widgets inside it move to
    // the form itself, where they were on the screen.
    for &copy in &stale {
        for child in file.children(copy) {
            if stale.contains(&child) {
                continue;
            }

            let (dx, dy) = offset_in(file, copy, root);

            unlink(file, child);
            file.objects[child as usize].x += dx;
            file.objects[child as usize].y += dy;
            link_at(file, root, child, usize::MAX);
        }
    }

    for &copy in &stale {
        unlink(file, copy);

        let gone: Vec<u32> = subtree(file, copy);

        file.symbols
            .retain(|s| !(s.kind == SymbolKind::Id && gone.contains(&s.id)));
    }

    Snapshot::of(file) != before
}

/// Returns where an object's origin is within an ancestor: the sum of the origins between
/// them.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The object.
/// * `ancestor` - An ancestor of it.
///
/// # Returns
///
/// The offset, in pixels.
fn offset_in(file: &FormFile, object: u32, ancestor: u32) -> (i32, i32) {
    let (mut dx, mut dy) = (0, 0);
    let mut at = object;

    while at != ancestor && at != NO_OBJECT {
        let Some(record) = file.objects.get(at as usize) else {
            break;
        };

        dx += record.x;
        dy += record.y;
        at = record.parent;
    }

    (dx, dy)
}

/// Brings the derived forms up to date after an edit, undo, or redo (see [`sync`]): what
/// changed on an inherited widget since the last sync becomes an override, and what changed
/// on a base form reaches the forms derived from it.  When that changes the open form's
/// widgets, the surface builds it again.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
///
/// # Returns
///
/// `true` when the surface was built again.
pub fn sync_state(state: &mut ChassisState, cache: &mut WidgetCache) -> bool {
    let open = state.designer.form().map(|form| form.name().to_string());
    let previous = state.inherited.take();
    let Some(file) = state.resources.as_mut() else {
        return false;
    };

    // Nothing derives from anything: nothing to keep up to date, and no snapshot to keep.
    if !has_derived(file) {
        return false;
    }

    let before = Snapshot::of(file);
    let changed = sync(file, previous.as_ref());
    let open_id = open
        .as_deref()
        .and_then(|name| file.form(name))
        .map(|f| f.id);
    let rebuild =
        open_id.is_some_and(|open| changed.contains(&open) && widgets_differ(&before, file, open));

    state.inherited = Some(Snapshot::of(file));

    if rebuild {
        let _ = crate::designer::surface::open(
            cache,
            &state.ids.surface,
            &mut state.designer,
            state.resources.as_ref(),
            open.as_deref(),
        );
    }

    rebuild
}

/// Says whether a form's widgets differ from a snapshot, other than in their override marks
/// (which the surface does not show).
///
/// # Arguments
///
/// * `before` - The widgets before.
/// * `after` - The file after.
/// * `form` - The form's ID.
///
/// # Returns
///
/// `true` when a widget was added, removed, or changed.
fn widgets_differ(before: &Snapshot, after: &FormFile, form: u32) -> bool {
    let unmarked = |record: &ObjectRecord| {
        let mut record = record.clone();

        set_named(&mut record, OVERRIDES_PROPERTY, None);
        record
    };

    // A widget removed from the form changes the links of its parent or of a sibling, which
    // are still in the form.
    after
        .form_by_id(form)
        .map(|f| subtree(after, f.root))
        .unwrap_or_default()
        .into_iter()
        .any(|n| {
            before.objects.get(n as usize).map(unmarked)
                != Some(unmarked(&after.objects[n as usize]))
        })
}

/// The mark of an inherited widget on the design surface: a small square, filled while the
/// widget follows its base, hollow once it has an override.
#[derive(Debug)]
pub struct InheritedMarker {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// Whether the widget has an override.
    overridden: bool,
}

impl InheritedMarker {
    /// Creates a marker at a place.
    ///
    /// # Arguments
    ///
    /// * `at` - The marker's upper left-hand corner, relative to the surface's content.
    /// * `overridden` - Whether the widget it marks has an override (a hollow square).
    ///
    /// # Returns
    ///
    /// The marker, [`MARKER_SIZE`] pixels square.
    pub fn new(at: Point, overridden: bool) -> Self {
        Self {
            core: WidgetCore::new(at, size(MARKER_SIZE, MARKER_SIZE)),
            overridden,
        }
    }

    /// Says whether the marker is hollow: the widget it marks has an override.
    ///
    /// # Returns
    ///
    /// `true` for a hollow square.
    pub fn overridden(&self) -> bool {
        self.overridden
    }
}

impl Widget for InheritedMarker {
    /// Returns the marker's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the marker's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the square, flat, in [`MARKER_INK`]: filled, or a one-pixel outline when the
    /// widget has an override.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the marker.
    fn paint(&self, p: &mut dyn Painter) {
        clear_layer(p);

        let side = MARKER_SIZE;

        if self.overridden {
            let last = side as i32 - 1;

            p.fill_rect(Rect::new(0, 0, side, 1), MARKER_INK);
            p.fill_rect(Rect::new(0, last, side, 1), MARKER_INK);
            p.fill_rect(Rect::new(0, 0, 1, side), MARKER_INK);
            p.fill_rect(Rect::new(last, 0, 1, side), MARKER_INK);
        } else {
            p.fill_rect(Rect::new(0, 0, side, side), MARKER_INK);
        }
    }
}

/// Works out where the inheritance marks go: the upper left-hand corner of each visible
/// inherited widget of the open form.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
///
/// # Returns
///
/// Each mark's upper left-hand corner, relative to the surface's content, and whether the
/// widget has an override; empty when no form is open or it derives from no form.
pub fn places(cache: &WidgetCache, state: &ChassisState) -> Vec<(Point, bool)> {
    let (Some(file), Some(form)) = (state.resources.as_ref(), state.designer.form()) else {
        return Vec::new();
    };
    let Some(entry) = file.form(form.name()) else {
        return Vec::new();
    };
    let base = cache.absolute_origin(state.ids.surface.content);

    subtree(file, entry.root)
        .into_iter()
        .skip(1)
        .filter(|&object| inherited_from(file, object).is_some())
        .filter_map(|object| {
            let visible = cache.visible_rect(form.id(object)?)?;
            let overridden = !overrides(&file.objects[object as usize]).is_empty();

            Some((
                point(
                    visible.x + MARKER_INSET - base.x,
                    visible.y + MARKER_INSET - base.y,
                ),
                overridden,
            ))
        })
        .collect()
}
