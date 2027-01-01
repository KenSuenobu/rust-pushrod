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

//! # Form files
//!

//! # Form loader
//!
//! Builds the widgets of a form stored in a [`FormFile`] through the
//! [`WidgetRegistry`], applies each object's
//! properties, and returns a [`FormHandle`] that maps the form's stable object numbers (and the
//! names in its symbol table) to the [`WidgetId`]s of the new widgets.  The application loads the
//! form and attaches callbacks; it does not rebuild the UI in code.
//!
//! Loading is all or nothing: every widget is built before any is added, so a failure leaves the
//! window unchanged.  Each error names the object number, its type, and the property.
//!
//! ## Layout kind and alignment codes
//!
//! | Layout kind | Meaning | Parameters |
//! | --- | --- | --- |
//! | `0` | none: children keep their positions | |
//! | `1` | [`Column`]: top to bottom | spacing, margin on every side, alignment across the column (all optional) |
//! | `2` | [`Row`]: left to right | spacing, margin on every side, alignment across the row (all optional) |
//! | `3` | [`FormLayout`]: aligned "Label: field" rows | row spacing, margin on every side, column spacing, label alignment, wrap width (all optional) |
//!
//! A column's or row's third parameter, when present and not negative, aligns every child
//! across it ([`Column::align`]); without it each child keeps its own alignment.  A Form
//! layout's label alignment defaults to `2` (end: labels right-aligned next to their fields),
//! and its wrap width to `0` ([`FormLayout::wrap_below`]).
//!
//! Alignment codes: `0` start, `1` center, `2` end, `3` fill.
//!
//! A **Form layout's rows** come from the container's children, in order, by the column and
//! column span of each child's grid cell ([`form_role`]): a label (column `0`, span `1`)
//! followed by a field (column `1`, span `1`) is a "Label: field" row; a field with no label
//! before it is a row with its field in the field column; anything else (a label with no field
//! after it, or a child with no cell) spans the row.  Other layouts ignore the grid cell.
//!
//! ## Flags and sizes
//!
//! A nonzero behavior or state value replaces the widget's flags; zero keeps what the widget's
//! constructor set.  A zero width or height keeps the widget's own size.  Anchors are applied as
//! [`Anchors`] (`0` means none); a value with bits the library does not know is rejected.
//!
//! After the constructor runs, each named property is also offered to the widget's
//! [`set_property`](Widget::set_property), so values the constructor does not read (such as
//! `checked`) are restored; a property the widget does not accept was consumed by the constructor.
//!
//! An image property becomes a text property holding the image's name in the image pool.
//!
//! A property that refers to an **image resource** becomes a text property holding an
//! [`image_data`](crate::image_data) key, which any painter draws as that image's bytes; a
//! property that refers to an **icon resource** becomes its image's key in the same way, and also
//! gives the widget the icon's caption (as `text`) and `selected_image` (the selected-state
//! image's key) unless the object sets those itself.

use super::format::{
    ChildLayout, FormFile, FormValue, LayoutSpec, NO_OBJECT, ObjectRecord, Property, SymbolKind,
};
use super::validation::{CustomChecks, FormValidation, Validator, missing_checks_error};
use crate::error::{Error, Result};
use crate::event::{EngineEvent, Event};
use crate::geometry::{point, size};
use crate::layout::{
    Align, Alignment, Anchors, Column, FormLayout, Layout, LayoutParams, Margin, Row,
};
use crate::registry::{Properties, PropertyValue, WidgetRegistry};
use crate::resource::image_list::ImageList;
use crate::widget::{Behavior, VisualState, Widget, WidgetId};
use std::collections::HashMap;

/// The prefix of the custom checks Chassis binds itself, after loading, in the binding it
/// generates for a form made from a struct.  Loading never counts these as missing.
const CHASSIS_CHECK_PREFIX: &str = "chassis.";

/// The widgets a loaded form created, by object number and by symbol name.
///
/// Returned by `Engine::load_form`.  Use [`id`](FormHandle::id) with a generated ID constant, or
/// [`named`](FormHandle::named) with a name from the form's symbol table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormHandle {
    name: String,
    root: WidgetId,
    ids: HashMap<u32, WidgetId>,
    names: HashMap<String, u32>,
    actions: HashMap<String, u32>,
    action_names: Vec<(WidgetId, String)>,
    unbound_actions: Vec<String>,
}

impl FormHandle {
    /// Returns the form's name.
    ///
    /// # Returns
    ///
    /// The name the form has in its file.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the form's root widget.
    ///
    /// # Returns
    ///
    /// The ID of the widget made from the form's root object.
    pub fn root(&self) -> WidgetId {
        self.root
    }

    /// Returns the widget made from an object number.
    ///
    /// # Arguments
    ///
    /// * `number` - The form-local object number, such as a generated ID constant.
    ///
    /// # Returns
    ///
    /// The widget's ID, or `None` if the object is not part of this form.
    pub fn id(&self, number: u32) -> Option<WidgetId> {
        self.ids.get(&number).copied()
    }

    /// Returns the widget made from a generated ID constant.
    ///
    /// # Arguments
    ///
    /// * `index` - A [`FormIndex`](super::FormIndex) constant from the generated ID module.
    ///
    /// # Returns
    ///
    /// The widget's ID, or `None` if the object is not part of this form.
    pub fn widget(&self, index: super::FormIndex) -> Option<WidgetId> {
        self.id(index.0)
    }

    /// Returns the widget a symbol name refers to.
    ///
    /// # Arguments
    ///
    /// * `name` - A name from the file's symbol table, such as `OK_BUTTON`.
    ///
    /// # Returns
    ///
    /// The widget's ID, or `None` if the name is unknown or its object is not in this form.
    pub fn named(&self, name: &str) -> Option<WidgetId> {
        self.names.get(name).and_then(|n| self.id(*n))
    }

    /// Returns the number of an action symbol.
    ///
    /// # Arguments
    ///
    /// * `name` - An action name from the file's symbol table, such as `save`.
    ///
    /// # Returns
    ///
    /// The action number, or `None` if there is no such action.
    pub fn action(&self, name: &str) -> Option<u32> {
        self.actions.get(name).copied()
    }

    /// Lists the widgets the form's symbol table names.
    ///
    /// # Returns
    ///
    /// Each name with the widget's object number, in no particular order.
    #[cfg(all(feature = "devtools", debug_assertions))]
    pub(crate) fn names(&self) -> impl Iterator<Item = (&str, u32)> {
        self.names
            .iter()
            .map(|(name, number)| (name.as_str(), *number))
    }

    /// Returns the action names the form's widgets carry in their `action` property.
    ///
    /// `Engine::load_form` binds each to the registered action of the same name.
    ///
    /// # Returns
    ///
    /// The widget and action name pairs, in the order the widgets were loaded.
    pub fn action_names(&self) -> &[(WidgetId, String)] {
        &self.action_names
    }

    /// Returns the action names no registered action had when the form loaded.
    ///
    /// Unlike a custom check with no function, an action with nothing behind it is not an
    /// error: its widget does nothing when used, which is safe, while a check with no function
    /// would let a wrong value through.  `Engine::load_form` queues one
    /// [`EngineEvent::FormActionUnbound`] for each name, and an action registered later can still
    /// be bound to the widget.
    ///
    /// # Returns
    ///
    /// Each unknown name once, in the order first met.  Empty until `Engine::load_form` has
    /// bound the form's actions.
    pub fn unbound_actions(&self) -> &[String] {
        &self.unbound_actions
    }

    /// Makes the handle of a form whose widgets are already in the tree, as a reload does.
    ///
    /// # Arguments
    ///
    /// * `name` - The form's name.
    /// * `root` - The widget made from the form's root object.
    /// * `ids` - The widget of each object number.
    /// * `file` - The form file, for its symbol table.
    /// * `action_names` - The action names the form's widgets carry.
    ///
    /// # Returns
    ///
    /// The handle, with no unbound actions recorded yet.
    pub(super) fn from_parts(
        name: &str,
        root: WidgetId,
        ids: HashMap<u32, WidgetId>,
        file: &FormFile,
        action_names: Vec<(WidgetId, String)>,
    ) -> Self {
        let (names, actions) = symbol_maps(file);

        Self {
            name: name.to_string(),
            root,
            ids,
            names,
            actions,
            action_names,
            unbound_actions: Vec::new(),
        }
    }

    /// Returns the widget of each object number of the form.
    ///
    /// # Returns
    ///
    /// The object number and widget ID pairs, in no particular order.
    pub(super) fn objects(&self) -> impl Iterator<Item = (u32, WidgetId)> + '_ {
        self.ids.iter().map(|(&number, &id)| (number, id))
    }

    /// Records the action names no registered action had.
    ///
    /// # Arguments
    ///
    /// * `names` - The unknown names, each once.
    pub(crate) fn set_unbound_actions(&mut self, names: Vec<String>) {
        self.unbound_actions = names;
    }

    /// Records a widget added to the form after it was loaded, such as one a form designer
    /// placed with [`load_object`].  A widget already recorded for the number is replaced.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::cache::WidgetCache;
    /// use pushrod::form::{FormFile, ObjectRecord};
    /// use pushrod::form::loader::{load, load_object};
    /// use pushrod::geometry::size;
    /// use pushrod::registry::WidgetRegistry;
    /// use pushrod::root_widget::RootWidget;
    ///
    /// let mut registry = WidgetRegistry::new();
    ///
    /// registry.register("demo.box", |_| Ok(Box::new(RootWidget::new(size(40, 20)))));
    ///
    /// let mut file = FormFile::new();
    /// let root = file.add_object(None, ObjectRecord::new("demo.box"));
    ///
    /// file.add_form("Main", root);
    ///
    /// let mut cache = WidgetCache::new();
    /// let window = cache.add(Box::new(RootWidget::new(size(320, 200))));
    /// let mut handle = load(&mut cache, &registry, window, &file, "Main").unwrap();
    ///
    /// // A designer adds an object, builds its widget, and records it.
    /// let label = file.add_object(Some(root), ObjectRecord::new("demo.box"));
    /// let id = load_object(&mut cache, &registry, handle.root(), &file, "Main", label).unwrap();
    ///
    /// handle.insert(label, id, Some("LABEL"));
    /// assert_eq!(handle.id(label), Some(id));
    /// assert_eq!(handle.named("LABEL"), Some(id));
    ///
    /// assert_eq!(handle.remove(label), Some(id));
    /// assert_eq!(handle.id(label), None);
    /// assert_eq!(handle.named("LABEL"), None);
    /// ```
    ///
    /// # Arguments
    ///
    /// * `number` - The object's number in the form file.
    /// * `id` - The widget made from it.
    /// * `name` - Its ID symbol's name, such as `OK_BUTTON`, for [`named`](FormHandle::named);
    ///   `None` if it has none.
    pub fn insert(&mut self, number: u32, id: WidgetId, name: Option<&str>) {
        self.ids.insert(number, id);

        if let Some(name) = name {
            self.names.insert(name.to_string(), number);
        }
    }

    /// Forgets a widget of the form, such as one a form designer took back off it.  The widget
    /// itself is not touched.
    ///
    /// # Arguments
    ///
    /// * `number` - The object's number in the form file.
    ///
    /// # Returns
    ///
    /// The widget that was recorded for it, or `None` if there was none.  Its names go too.
    pub fn remove(&mut self, number: u32) -> Option<WidgetId> {
        self.names.retain(|_, named| *named != number);
        self.ids.remove(&number)
    }

    /// Returns how many widgets the form created.
    ///
    /// # Returns
    ///
    /// The widget count, including the root.
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// Returns every widget the form created.
    ///
    /// # Returns
    ///
    /// The widget IDs, lowest first.
    pub fn widget_ids(&self) -> Vec<WidgetId> {
        let mut ids: Vec<WidgetId> = self.ids.values().copied().collect();

        ids.sort_unstable();
        ids
    }

    /// Returns whether the form created no widgets.
    ///
    /// # Returns
    ///
    /// `false` for any loaded form, which always has a root.
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }
}

/// Builds an error that names an object.
///
/// # Arguments
///
/// * `form` - The form's name.
/// * `number` - The object number.
/// * `record` - The object.
/// * `message` - What is wrong.
///
/// # Returns
///
/// A [`Error::FormFile`] naming the form, object number, and type.
fn object_error(form: &str, number: u32, record: &ObjectRecord, message: &str) -> Error {
    Error::form_file(
        form,
        format!("object {number} ({}): {message}", record.type_name),
    )
}

/// Returns the [`image_data`](crate::image_data) key that draws an image resource.
///
/// # Arguments
///
/// * `file` - The form file.
/// * `id` - The image's ID in the resource section.
///
/// # Returns
///
/// The key, or `None` if no image has that ID.
fn image_key(file: &FormFile, id: u32) -> Option<String> {
    let image = file.resources.images.get(id)?;

    Some(crate::image_data::register(image.value.as_slice()))
}

/// Installs every image list of a form file, so `icon:NAME` references (see
/// [`crate::resource::image_list`]) draw its icons.  [`load`] calls this; a form designer calls
/// it again after it changes the file's image lists.
///
/// Installed icons live for the life of the process, and a name installed again is replaced.
///
/// # Arguments
///
/// * `file` - The form file.
pub fn install_image_lists(file: &FormFile) {
    for entry in &file.resources.image_lists {
        let list = &entry.value;
        let mut built = ImageList::new(entry.name.clone(), list.size, list.monochrome);

        for icon in &list.icons {
            // An icon with no image or a repeated name is left out; validation refuses both.
            if let Some(image) = image_key(file, icon.image) {
                let sharp = icon.image_2x.and_then(|id| image_key(file, id));
                let _ = built.push_keys(&icon.name, image, sharp);
            }
        }

        built.install();
    }
}

/// Returns the extra properties an icon resource gives the widget that shows it: its caption as
/// `text` and, if it has one, its `selected_image` key.
///
/// # Arguments
///
/// * `file` - The form file.
/// * `id` - The icon's ID in the resource section.
///
/// # Returns
///
/// The name and value pairs; empty if no icon has that ID.
fn icon_extras(file: &FormFile, id: u32) -> Vec<(&'static str, PropertyValue)> {
    let Some(icon) = file.resources.icons.get(id) else {
        return Vec::new();
    };
    let mut extras = vec![("text", PropertyValue::Text(icon.value.caption.clone()))];

    if let Some(key) = icon.value.selected.and_then(|s| image_key(file, s)) {
        extras.push(("selected_image", PropertyValue::Text(key)));
    }

    extras
}

/// Converts a stored value to a registry property value.
///
/// # Arguments
///
/// * `file` - The form file, for the image pool and the resource tables.
/// * `value` - The stored value.
///
/// # Returns
///
/// The value (a string resource becomes its text; an image or icon resource the key of its
/// image), or `None` if an image number is outside the pool or a resource ID names nothing.
fn convert(file: &FormFile, value: &FormValue) -> Option<PropertyValue> {
    Some(match value {
        FormValue::Bool(v) => PropertyValue::Bool(*v),
        FormValue::Int(v) => PropertyValue::Int(*v),
        FormValue::Float(v) => PropertyValue::Float(*v),
        FormValue::Text(v) => PropertyValue::Text(v.clone()),
        FormValue::Color(v) => PropertyValue::Color(*v),
        FormValue::Image(index) => {
            PropertyValue::Text(file.images.get(*index as usize)?.name.clone())
        }
        FormValue::String(id) => {
            PropertyValue::Text(file.resources.strings.get(*id)?.value.clone())
        }
        FormValue::ImageResource(id) => PropertyValue::Text(image_key(file, *id)?),
        FormValue::IconResource(id) => {
            let image = file.resources.icons.get(*id)?.value.image;

            PropertyValue::Text(image_key(file, image)?)
        }
    })
}

/// Converts an alignment code.
///
/// # Arguments
///
/// * `code` - `0` start, `1` center, `2` end, `3` fill.
///
/// # Returns
///
/// The alignment, or `None` for an unknown code.
fn align(code: u8) -> Option<Align> {
    Align::from_code(code)
}

/// Converts a child layout record to layout parameters.
///
/// # Arguments
///
/// * `child` - The stored child layout.
///
/// # Returns
///
/// The parameters, or `None` if an alignment code is unknown.
pub fn child_params(child: &ChildLayout) -> Option<LayoutParams> {
    Some(LayoutParams {
        stretch: u32::from(child.stretch),
        alignment: Alignment::new(align(child.horizontal)?, align(child.vertical)?),
        margin: Margin {
            left: child.margins[0],
            top: child.margins[1],
            right: child.margins[2],
            bottom: child.margins[3],
        },
    })
}

pub use crate::layout::form::{FIELD_CELL, LABEL_CELL};

/// The part a child plays in a Form layout's rows, read from its child layout's grid cell.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum FormRole {
    /// A label: column `0`, one column wide ([`LABEL_CELL`]).
    Label,
    /// A field: column `1`, one column wide ([`FIELD_CELL`]).
    Field,
    /// A child that spans the row: any other cell, or none.
    Full,
}

/// Returns the part a stored object plays in a Form layout's rows.
///
/// # Arguments
///
/// * `file` - The form file.
/// * `number` - The object number.
///
/// # Returns
///
/// [`FormRole::Label`] or [`FormRole::Field`] by the column and column span of the object's
/// grid cell; [`FormRole::Full`] when it has no child layout, or another cell.
pub fn form_role(file: &FormFile, number: u32) -> FormRole {
    let cell = file
        .objects
        .get(number as usize)
        .and_then(|record| {
            record
                .properties
                .iter()
                .find_map(|property| match property {
                    Property::ChildLayout(child) => Some(child.cell),
                    _ => None,
                })
        })
        .unwrap_or_default();

    match (cell[0], cell[2]) {
        (0, 1) => FormRole::Label,
        (1, 1) => FormRole::Field,
        _ => FormRole::Full,
    }
}

/// Returns the layout an object stores, if any.
///
/// # Arguments
///
/// * `record` - The object.
///
/// # Returns
///
/// The stored layout; `None` when the object has none.
pub fn stored_spec(record: &ObjectRecord) -> Option<&LayoutSpec> {
    record
        .properties
        .iter()
        .find_map(|property| match property {
            Property::Layout(spec) => Some(spec),
            _ => None,
        })
}

/// Reads a layout's spacing and margin, the two parameters every kind starts with.
///
/// # Arguments
///
/// * `spec` - The stored layout.
///
/// # Returns
///
/// The spacing and margin, `0` when absent; or a message when either is negative.
fn spacing_and_margin(spec: &LayoutSpec) -> std::result::Result<(u32, u32), String> {
    let spacing = spec.params.first().copied().unwrap_or(0);
    let margin = spec.params.get(1).copied().unwrap_or(0);

    if spacing < 0 || margin < 0 {
        return Err("layout spacing and margin must not be negative".to_string());
    }

    Ok((spacing as u32, margin as u32))
}

/// Reads an optional alignment code parameter.
///
/// # Arguments
///
/// * `spec` - The stored layout.
/// * `at` - The parameter's position.
///
/// # Returns
///
/// `Ok(None)` when the parameter is absent or negative, the alignment otherwise, or a message
/// when the code is unknown.
fn align_param(spec: &LayoutSpec, at: usize) -> std::result::Result<Option<Align>, String> {
    match spec.params.get(at).copied() {
        None => Ok(None),
        Some(code) if code < 0 => Ok(None),
        Some(code) => u8::try_from(code)
            .ok()
            .and_then(align)
            .map(Some)
            .ok_or_else(|| format!("unknown alignment code {code} in layout")),
    }
}

/// Builds the Form layout a stored layout of kind `3` names, with no rows.
///
/// # Arguments
///
/// * `spec` - The stored layout.
///
/// # Returns
///
/// The layout, or a message when a parameter is negative or an alignment code is unknown.
fn form_layout(spec: &LayoutSpec) -> std::result::Result<FormLayout, String> {
    let (spacing, margin) = spacing_and_margin(spec)?;
    let column_spacing = spec.params.get(2).copied().unwrap_or(0);
    let wrap = spec.params.get(4).copied().unwrap_or(0);

    if column_spacing < 0 || wrap < 0 {
        return Err("form layout spacing and wrap width must not be negative".to_string());
    }

    Ok(FormLayout::new()
        .spacing(spacing)
        .margins(Margin::all(margin))
        .column_spacing(column_spacing as u32)
        .label_align(align_param(spec, 3)?.unwrap_or(Align::End))
        .wrap_below(wrap as u32))
}

/// Builds the layout manager a stored layout names.  A Form layout has no rows: see
/// [`object_layout`] for one with its rows.
///
/// # Arguments
///
/// * `spec` - The stored layout.
///
/// # Returns
///
/// The layout; `None` for kind `0` (none).
///
/// # Errors
///
/// A message when the kind is unknown, a parameter is negative, or an alignment code is
/// unknown.
pub fn stored_layout(spec: &LayoutSpec) -> std::result::Result<Option<Box<dyn Layout>>, String> {
    let (spacing, margin) = spacing_and_margin(spec)?;
    let margin = Margin::all(margin);

    Ok(match spec.kind {
        0 => None,
        1 => {
            let column = Column::new().spacing(spacing).margins(margin);

            Some(match align_param(spec, 2)? {
                Some(cross) => Box::new(column.align(cross)),
                None => Box::new(column),
            })
        }
        2 => {
            let row = Row::new().spacing(spacing).margins(margin);

            Some(match align_param(spec, 2)? {
                Some(cross) => Box::new(row.align(cross)),
                None => Box::new(row),
            })
        }
        3 => Some(Box::new(form_layout(spec)?)),
        other => return Err(format!("unknown layout kind {other}")),
    })
}

/// Builds the layout manager a stored object names, with a Form layout's rows taken from the
/// object's children (see the module documentation).  A form designer calls it to lay out a
/// container again after its layout or its children change.
///
/// # Arguments
///
/// * `file` - The form file.
/// * `number` - The container's object number.
/// * `id_of` - Finds the widget built for an object number, such as [`FormHandle::id`]; a
///   child with no widget is left out of the rows.
///
/// # Returns
///
/// The layout; `None` when the object stores none, or kind `0`.
///
/// # Errors
///
/// A message when the stored layout is not valid (see [`stored_layout`]).
pub fn object_layout(
    file: &FormFile,
    number: u32,
    id_of: &dyn Fn(u32) -> Option<WidgetId>,
) -> std::result::Result<Option<Box<dyn Layout>>, String> {
    let Some(spec) = file.objects.get(number as usize).and_then(stored_spec) else {
        return Ok(None);
    };

    if spec.kind != 3 {
        return stored_layout(spec);
    }

    let mut layout = form_layout(spec)?;
    let children: Vec<(WidgetId, FormRole)> = file
        .children(number)
        .into_iter()
        .filter_map(|child| Some((id_of(child)?, form_role(file, child))))
        .collect();
    let mut at = 0;

    while let Some(&(id, role)) = children.get(at) {
        let next = children.get(at + 1).copied();

        match (role, next) {
            (FormRole::Label, Some((field, FormRole::Field))) => {
                layout.add_row(id, field);
                at += 1;
            }
            (FormRole::Field, _) => {
                layout.add_field_row(id);
            }
            _ => {
                layout.add_full_row(id);
            }
        }

        at += 1;
    }

    Ok(Some(Box::new(layout)))
}

/// Gives a widget the layout manager a stored layout names.  A Form layout gets its rows once
/// its children are built ([`object_layout`]).
///
/// # Arguments
///
/// * `widget` - The container.
/// * `spec` - The stored layout.
///
/// # Returns
///
/// `Ok(())`, or a message when the kind is unknown, a parameter is negative, or an alignment
/// code is unknown.
pub(crate) fn apply_layout(
    widget: &mut dyn Widget,
    spec: &LayoutSpec,
) -> std::result::Result<(), String> {
    if let Some(layout) = stored_layout(spec)? {
        widget.set_layout(layout);
    }

    Ok(())
}

/// Reads an object's named properties as the values its widget is given: each stored value
/// converted (see [`convert`]), then what an icon resource adds (see [`icon_extras`]).
///
/// # Arguments
///
/// * `file` - The form file.
/// * `number` - The object number.
///
/// # Returns
///
/// The name and value pairs, in the order the widget is given them.
///
/// # Errors
///
/// Returns an error naming the object and the property when a value names an image that is not
/// in the image pool, or a resource that does not exist.
pub(super) fn named_values(file: &FormFile, number: u32) -> Result<Vec<(String, PropertyValue)>> {
    let record = &file.objects[number as usize];
    let mut named: Vec<(String, PropertyValue)> = Vec::new();

    for property in &record.properties {
        if let Property::Named { name, value } = property {
            let value = convert(file, value).ok_or_else(|| {
                Error::property(
                    name.clone(),
                    format!(
                        "object {number} ({}): image number is not in the image pool, or \
                         resource ID names no resource",
                        record.type_name
                    ),
                )
            })?;

            named.push((name.clone(), value));
        }
    }

    // An icon also gives its caption and selected-state image, unless the object sets them.
    for property in &record.properties {
        if let Property::Named {
            value: FormValue::IconResource(id),
            ..
        } = property
        {
            for (name, value) in icon_extras(file, *id) {
                if !named.iter().any(|(set, _)| set == name) {
                    named.push((name.to_string(), value));
                }
            }
        }
    }

    Ok(named)
}

/// Builds one object's widget, without adding it to the tree.
///
/// # Arguments
///
/// * `registry` - The widget registry.
/// * `file` - The form file.
/// * `form` - The form's name, for errors.
/// * `number` - The object number.
///
/// # Returns
///
/// The widget, with its properties, geometry, flags, and layout applied.
///
/// # Errors
///
/// Returns an error naming the object (and the property when there is one).
pub(super) fn build(
    registry: &WidgetRegistry,
    file: &FormFile,
    form: &str,
    number: u32,
) -> Result<Box<dyn Widget>> {
    let record = &file.objects[number as usize];
    let named = named_values(file, number)?;
    let mut props = Properties::new();

    for (name, value) in &named {
        props.set(name.clone(), value.clone());
    }

    let mut widget = registry
        .create(&record.type_name, &props)
        .map_err(|e| match e {
            Error::Property { name, message } => Error::property(
                name,
                format!("object {number} ({}): {message}", record.type_name),
            ),
            Error::UnknownWidgetType { name } => object_error(
                form,
                number,
                record,
                &format!("widget type \"{name}\" is not registered"),
            ),
            other => object_error(form, number, record, &other.to_string()),
        })?;

    // A constructor may read only some properties; give the widget the rest, such as `checked`.
    // A property the widget does not accept by name was already consumed by its constructor.
    for (name, value) in &named {
        let _ = widget.set_property(name, value);
    }

    widget.set_origin(point(record.x, record.y));

    if record.width != 0 || record.height != 0 {
        let current = widget.get_size();

        widget.set_size(size(
            if record.width != 0 {
                record.width
            } else {
                current.w
            },
            if record.height != 0 {
                record.height
            } else {
                current.h
            },
        ));
    }

    if record.behavior != 0 {
        let bits = u16::try_from(record.behavior)
            .map_err(|_| object_error(form, number, record, "behavior flags do not fit"))?;

        widget.set_behavior(Behavior::from_bits_truncate(bits));
    }

    if record.state != 0 {
        let bits = u16::try_from(record.state)
            .map_err(|_| object_error(form, number, record, "state flags do not fit"))?;

        widget.set_state(VisualState::from_bits_truncate(bits));
    }

    if record.anchors != 0 {
        let anchors = u8::try_from(record.anchors)
            .ok()
            .and_then(Anchors::from_bits)
            .ok_or_else(|| object_error(form, number, record, "unknown anchor bits"))?;

        widget.set_anchors(anchors);
    }

    for property in &record.properties {
        match property {
            Property::Layout(spec) => apply_layout(widget.as_mut(), spec)
                .map_err(|m| object_error(form, number, record, &m))?,
            Property::ChildLayout(child) => {
                let params = child_params(child).ok_or_else(|| {
                    object_error(
                        form,
                        number,
                        record,
                        "unknown alignment code in child layout",
                    )
                })?;

                widget.set_layout_params(params);
            }
            // Validators are installed with the whole form; see `stored_validation`.
            Property::Named { .. } | Property::Validator(_) | Property::ValidationSettings(_) => {}
        }
    }

    Ok(widget)
}

/// Names an object for an error: its ID symbol, or its object number when it has none.
///
/// # Arguments
///
/// * `file` - The form file.
/// * `number` - The object number.
///
/// # Returns
///
/// Such as `PASSWORD`, or `object 3`.
fn object_label(file: &FormFile, number: u32) -> String {
    file.symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.id == number)
        .map_or_else(|| format!("object {number}"), |s| s.name.clone())
}

/// Reads the validation stored with a form: the settings on its root and the validators of its
/// objects.  The validation refers to object numbers, not widget IDs, until it is remapped.
///
/// # Arguments
///
/// * `file` - The form file.
/// * `form` - The form's name, for errors.
/// * `root` - The form's root object number.
/// * `order` - The form's object numbers.
///
/// # Returns
///
/// The validation, or `None` if the form stores none.
///
/// # Errors
///
/// Returns an error naming the object when a validator cannot be read (such as a pattern that
/// does not compile).
fn stored_validation(
    file: &FormFile,
    form: &str,
    root: u32,
    order: &[u32],
) -> Result<Option<FormValidation>> {
    let mut validation = FormValidation::new(root);
    let mut found = false;

    for &number in order {
        let record = &file.objects[number as usize];

        for property in &record.properties {
            match property {
                Property::Validator(stored) => {
                    let validator = Validator::from_record(stored).map_err(|e| {
                        object_error(form, number, record, &format!("validator: {e}"))
                    })?;

                    validation.add_stored(number, validator, stored.when);
                    found = true;
                }
                Property::ValidationSettings(settings) if number == root => {
                    validation.apply_settings(settings);
                    found = true;
                }
                _ => {}
            }
        }
    }

    Ok(found.then_some(validation))
}

/// Reads the validation stored with a form ([`stored_validation`]) and gives its custom checks
/// their functions, as [`load_with_checks`] describes.
///
/// # Arguments
///
/// * `file` - The form file.
/// * `form` - The form's name, for errors.
/// * `root` - The form's root object number.
/// * `order` - The form's object numbers.
/// * `checks` - The functions of the form's custom checks, by name.
///
/// # Returns
///
/// The validation, still referring to object numbers, or `None` if the form stores none.
///
/// # Errors
///
/// The errors of [`stored_validation`], and [`Error::FormFile`] naming every check with no
/// function when `checks` is not empty.
pub(super) fn checked_validation(
    file: &FormFile,
    form: &str,
    root: u32,
    order: &[u32],
    checks: &CustomChecks,
) -> Result<Option<FormValidation>> {
    let mut validation = stored_validation(file, form, root, order)?;

    if let Some(stored) = validation.as_mut() {
        stored.bind_checks(checks);

        // Chassis binds its own `chassis.` checks after loading, in the binding generated for a
        // form made from a struct, so they are not missing yet.
        let missing: Vec<_> = stored
            .unbound_checks()
            .into_iter()
            .filter(|(_, check)| !check.starts_with(CHASSIS_CHECK_PREFIX))
            .collect();

        if !checks.is_empty() && !missing.is_empty() {
            let named: Vec<(String, String)> = missing
                .into_iter()
                .map(|(number, check)| (object_label(file, number), check))
                .collect();

            return Err(missing_checks_error(form, &named));
        }
    }

    Ok(validation)
}

/// Lists a form's object numbers, parents first, so a parent is built before its children.
///
/// # Arguments
///
/// * `file` - The form file.
/// * `root` - The form's root object number.
///
/// # Returns
///
/// The root, then its descendants in the order they are drawn.
pub(super) fn object_order(file: &FormFile, root: u32) -> Vec<u32> {
    let mut order = Vec::new();
    let mut stack = vec![root];

    while let Some(number) = stack.pop() {
        order.push(number);
        stack.extend(file.children(number).into_iter().rev());
    }

    order
}

/// Lists the action names a form's widgets carry in their `action` property.
///
/// # Arguments
///
/// * `file` - The form file.
/// * `order` - The form's object numbers.
/// * `ids` - The widget built for each object number.
///
/// # Returns
///
/// The widget and action name pairs, in the order of `order`.
pub(super) fn action_names(
    file: &FormFile,
    order: &[u32],
    ids: &HashMap<u32, WidgetId>,
) -> Vec<(WidgetId, String)> {
    order
        .iter()
        .filter_map(|&number| {
            file.objects[number as usize]
                .properties
                .iter()
                .find_map(|property| match property {
                    Property::Named {
                        name,
                        value: FormValue::Text(text),
                    } if name == "action" && !text.is_empty() => Some((ids[&number], text.clone())),
                    _ => None,
                })
        })
        .collect()
}

/// Reads a file's symbol table as the two maps a [`FormHandle`] keeps.
///
/// # Arguments
///
/// * `file` - The form file.
///
/// # Returns
///
/// The object number of each ID symbol and the number of each action symbol, by name; the
/// first symbol of a name wins.
pub(super) fn symbol_maps(file: &FormFile) -> (HashMap<String, u32>, HashMap<String, u32>) {
    let mut names = HashMap::new();
    let mut actions = HashMap::new();

    for symbol in &file.symbols {
        match symbol.kind {
            SymbolKind::Id => {
                names.entry(symbol.name.clone()).or_insert(symbol.id);
            }
            SymbolKind::Action => {
                actions.entry(symbol.name.clone()).or_insert(symbol.id);
            }
        }
    }

    (names, actions)
}

/// Builds one object of a form file through the widget registry, as [`load`] builds each, and
/// adds its widget to the tree.  Its children are not built.  A form designer uses it to put a
/// newly placed object on a form that is already loaded, then records it with
/// [`FormHandle::insert`].
///
/// # Arguments
///
/// * `cache` - The widget tree to add to.
/// * `registry` - The widget registry that creates the object.
/// * `parent` - The widget the new widget becomes the last child of.
/// * `file` - The form file.
/// * `form` - The form's name, for errors.
/// * `number` - The object's number.
///
/// # Returns
///
/// The new widget's ID, with its properties, geometry, flags, and layout applied.
///
/// # Errors
///
/// Returns an error if the object does not exist, its type is unknown, a property is missing or
/// invalid, or `parent` does not exist.  The tree is unchanged on error.
pub fn load_object(
    cache: &mut crate::cache::WidgetCache,
    registry: &WidgetRegistry,
    parent: WidgetId,
    file: &FormFile,
    form: &str,
    number: u32,
) -> Result<WidgetId> {
    if number as usize >= file.objects.len() {
        return Err(Error::form_file(
            form,
            format!("object {number} is not in the file"),
        ));
    }

    let widget = build(registry, file, form, number)?;

    cache.try_add_child(parent, widget)
}

/// Loads a form into the widget tree.
///
/// [`Engine::load_form_into`](crate::engine::Engine::load_form_into) calls this with the engine's
/// own registry.  A form designer that builds forms from inside a callback, where it holds only
/// the widget tree, calls it directly with a registry of its own.
///
/// # Examples
///
/// ```rust
/// use pushrod::cache::WidgetCache;
/// use pushrod::form::{FormFile, ObjectRecord};
/// use pushrod::form::loader::load;
/// use pushrod::geometry::size;
/// use pushrod::registry::WidgetRegistry;
/// use pushrod::root_widget::RootWidget;
///
/// let mut registry = WidgetRegistry::new();
///
/// registry.register("demo.box", |_| Ok(Box::new(RootWidget::new(size(40, 20)))));
///
/// let mut file = FormFile::new();
/// let root = file.add_object(None, ObjectRecord::new("demo.box"));
///
/// file.add_form("Main", root);
///
/// let mut cache = WidgetCache::new();
/// let window = cache.add(Box::new(RootWidget::new(size(320, 200))));
/// let handle = load(&mut cache, &registry, window, &file, "Main").unwrap();
///
/// assert!(cache.get(handle.root()).is_some());
/// ```
///
/// # Arguments
///
/// * `cache` - The widget tree to add to.
/// * `registry` - The widget registry that creates each object.
/// * `parent` - The widget the form's root becomes a child of.
/// * `file` - The form file.
/// * `name` - The form's name.
///
/// # Returns
///
/// The [`FormHandle`] for the new widgets.  Installs the file's image lists
/// ([`install_image_lists`]) and the validation stored with the form
/// (`WidgetCache::set_validation`) and queues [`EngineEvent::FormLoaded`].
///
/// # Errors
///
/// Returns an error if the file is inconsistent, the form or a widget type is unknown, a property
/// is missing or invalid, or `parent` does not exist.  The tree is unchanged on error.
pub fn load(
    cache: &mut crate::cache::WidgetCache,
    registry: &WidgetRegistry,
    parent: WidgetId,
    file: &FormFile,
    name: &str,
) -> Result<FormHandle> {
    load_with_checks(cache, registry, parent, file, name, &CustomChecks::new())
}

/// Loads a form as [`load`] does, giving its custom checks their functions first.
///
/// Each [`Rule::Custom`](super::validation::Rule::Custom) check stored with the form is bound to
/// the function of the same name in `checks`.  When `checks` is not empty, loading fails if any
/// check is still missing a function, and the error names the form, and each field (by its ID
/// symbol, else its object number) and check.  A check named `chassis.…` is never counted as
/// missing: the binding Chassis generates for a form made from a struct binds it after loading.
/// With no checks given, the form loads as in 1.0:
/// bind its checks afterwards with `FormValidation::bind_custom`; until then they accept no value.
///
/// # Arguments
///
/// * `cache` - The widget tree to add to.
/// * `registry` - The widget registry that creates each object.
/// * `parent` - The widget the form's root becomes a child of.
/// * `file` - The form file.
/// * `name` - The form's name.
/// * `checks` - The functions of the form's custom checks, by name.
///
/// # Returns
///
/// The [`FormHandle`] for the new widgets.
///
/// # Errors
///
/// The errors of [`load`], and [`Error::FormFile`] naming every check with no function when
/// `checks` is not empty.  The tree is unchanged on error.
pub fn load_with_checks(
    cache: &mut crate::cache::WidgetCache,
    registry: &WidgetRegistry,
    parent: WidgetId,
    file: &FormFile,
    name: &str,
    checks: &CustomChecks,
) -> Result<FormHandle> {
    file.validate()
        .map_err(|e| Error::form_file(name, e.to_string()))?;

    let entry = file
        .form(name)
        .ok_or_else(|| Error::form_file(name, "no form with this name in the file"))?;

    // Walk the tree parents first, so a parent is added before its children.
    let order = object_order(file, entry.root);

    let mut built = Vec::with_capacity(order.len());

    for &number in &order {
        built.push(build(registry, file, name, number)?);
    }

    let validation = checked_validation(file, name, entry.root, &order, checks)?;

    if cache.get(parent).is_none() {
        return Err(Error::UnknownWidget { id: parent });
    }

    install_image_lists(file);

    let mut ids = HashMap::new();

    for (&number, widget) in order.iter().zip(built) {
        let record = &file.objects[number as usize];
        let owner = if record.parent == NO_OBJECT || number == entry.root {
            parent
        } else {
            ids[&record.parent]
        };

        ids.insert(number, cache.try_add_child(owner, widget)?);
    }

    // A Form layout's rows name its children, so they are set once every widget is built.
    for &number in &order {
        let is_form =
            stored_spec(&file.objects[number as usize]).is_some_and(|spec| spec.kind == 3);

        if is_form
            && let Ok(Some(layout)) = object_layout(file, number, &|n| ids.get(&n).copied())
            && let Some(widget) = cache.get_mut(ids[&number])
        {
            widget.set_layout(layout);
        }
    }

    // A widget's `action` property names the action it is bound to.
    let action_names = action_names(file, &order, &ids);
    let (names, actions) = symbol_maps(file);

    // Each widget with an ID symbol is named after it (the first symbol wins), so its
    // remembered layout state survives form edits that keep the name.  A name the widget
    // already has (set by its constructor) is kept.
    for symbol in file.symbols.iter().filter(|s| s.kind == SymbolKind::Id) {
        if let Some(widget) = ids.get(&symbol.id).and_then(|&id| cache.get_mut(id))
            && widget.name().is_none()
        {
            widget.set_name(Some(&symbol.name));
        }
    }

    let handle = FormHandle {
        name: name.to_string(),
        root: ids[&entry.root],
        ids,
        names,
        actions,
        action_names,
        unbound_actions: Vec::new(),
    };

    if let Some(validation) = validation {
        let mut validation = validation.named(name);

        validation.remap(|number| handle.ids.get(&number).copied());
        cache.set_validation(validation);
    }

    cache.queue_event(Event::Engine(EngineEvent::FormLoaded {
        form: name.to_string(),
        root: handle.root,
        widgets: handle.len(),
    }));

    Ok(handle)
}
