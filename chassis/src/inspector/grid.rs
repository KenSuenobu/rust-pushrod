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

//! # The property grid
//!
//! The inspector's **Properties** page: every property of the selected widget, grouped under
//! headers, label left and editor right, with no code in Chassis for any one widget type.
//!
//! ```text
//!   ▼ Identity          name, text
//!   ▼ Layout            x, y, width, height
//!   ▼ Behavior          hidden, enabled, tooltip, cursor, behavior, state, ...
//!   ▼ Appearance        color, font, ...
//!   ▼ Slider            the type's own properties
//!   ▼ Row Layout        a selected layout's own settings
//!   ▼ In Column         the selection's settings inside its parent's layout
//! ```
//!
//! * **Built on the extra-widgets [`PropertyGrid`].**  It supplies the categories, the
//!   name/value divider, the editors, and the bold marking of values changed from their
//!   defaults.  Chassis supplies the rows ([`DesignedProperties`]), the layout sections, and
//!   undo.
//! * **Any widget, registered or not.**  The rows come from Pushrod's property introspection
//!   (`Widget::properties`), so a third-party widget's properties appear as Pushrod's own do.
//!   Each property goes under a header by [`category_of`]: Identity, Layout, Behavior,
//!   Appearance, then a header named after the widget's type for the rest.
//! * **Layout sections.**  Inside a Row, Column, or Form layout, an **In Row** (or Column, or
//!   Form) section holds the selection's settings there ([`IN_LAYOUT_ROWS`]): stretch, alignment,
//!   and margin, and in a Form layout its grid cell's column and column span.  A selected
//!   container with a layout, or the form with one, shows that layout's own settings under
//!   **Row Layout** (or Column, or Form): spacing and margins, then the children's alignment for
//!   a row or column, or the column spacing, label alignment, and wrap width for a Form layout
//!   ([`layout_rows`]).
//! * **Edits apply at once and undo.**  A committed value changes the widget on the surface
//!   immediately; Chassis then pushes an [`InspectorEdit`], which writes it to the object in the
//!   resource file ([`record_change`]) and is one step for **Undo** and **Redo**.
//! * **Typed editors.**  Each row's editor accepts only valid values ([`editors`]): drag values
//!   for the position and size, the behavior flags as grouped check boxes, choice buttons for
//!   enumerations, fonts, and images, the icon picker, and text that may refer to a string resource
//!   (`@strings.NAME`).  A value that is not valid is marked and not applied.
//! * **Position and size inside a layout are read-only**, as the layout sets them; so is the
//!   form's own position, which the design surface sets.
//! * **Renaming a widget renames its handlers too**, so the name row has its own editor and undo
//!   command; see [`names`].  The form itself is renamed in the project drawer.
//! * **Bind buttons.**  Each property row of one selected, named widget has a bind button, a
//!   link mark at the right of its name; a bound property's mark is drawn in ink, as the form's
//!   code says ([`bind_dialog::marks`]).  Clicking it opens the Bind dialog
//!   ([`bind_dialog`]).
//! * **Several widgets at once.**  With several widgets selected, the grid shows only the
//!   properties they all share ([`shared_rows`]); a value that differs among them is blank.  An
//!   edit sets the value on every selected widget, as one [`InspectorEdit`], so one **Undo**
//!   takes it back from all.  The name, the sample-data generator, and the icon picker edit one
//!   widget, so they are not shown.
//!
//! ```mermaid
//! flowchart LR
//!     selection[Selection or form] --> snapshot[Snapshot: object, layouts, defaults]
//!     several[Several selected] --> others[Snapshot::others] --> shared[shared_rows]
//!     snapshot --> source[DesignedProperties]
//!     shared --> source
//!     widget[Widget::properties] --> source
//!     source --> grid[PropertyGrid rows]
//!     grid -->|edit committed| change[PropertyChanged]
//!     change --> edit[InspectorEdit]
//!     edit --> undo[Undo stack]
//!     edit --> file[Resource file]
//!     edit --> surface[Widget and layouts on the surface]
//! ```

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

use pushrod::cache::WidgetCache;
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::form::loader;
use pushrod::form::{
    ChildLayout, FormFile, FormValue, LayoutSpec, ObjectRecord, Property as Stored,
};
use pushrod::geometry::{Rect, Size, size};
use pushrod::layout::{ChildInfo, Layout, SizeHint};
use pushrod::properties::{Property, PropertyKind, core_properties};
use pushrod::registry::{Properties, PropertyValue};
use pushrod::undo::Command as UndoCommand;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::property_grid::{
    GridProperty, PropertyBindRequested, PropertyEditor, PropertyGrid, PropertyGridCallbacks,
    PropertySource, category_for,
};

use crate::app::{self, ChassisState};
use crate::designer::layouts::{self, LayoutKind};
use crate::designer::palette::PaletteEntry;
use crate::designer::placement;
use crate::designer::sample_data;
use crate::designer::selection::object_of;
use crate::editors::references::widget_name;
use crate::inspector::InspectorTarget;
use crate::inspector::bind_dialog;
use crate::inspector::editors::{
    self, BEHAVIOR_PROPERTY, Reference, ResourceNames, ResourceTextEditor, TEXT_EDITOR,
};
use crate::inspector::icon_picker;
use crate::inspector::names::{self, NAME_EDITOR, NameEditor};
use crate::resource_commands;

/// The header of the name and the widget's text.
pub const IDENTITY: &str = "Identity";

/// The header of the position and size.
pub const LAYOUT: &str = "Layout";

/// The header of what the widget does: visibility, enabling, flags, and true-or-false values.
pub const BEHAVIOR: &str = "Behavior";

/// The header of how the widget looks: colors and fonts.
pub const APPEARANCE: &str = "Appearance";

/// The headers listed first, in this order; the type's own headers and the layout sections
/// follow.
pub const SECTION_ORDER: [&str; 4] = [IDENTITY, LAYOUT, BEHAVIOR, APPEARANCE];

/// The name row: the object's ID symbol, such as `OkButton`.
pub const NAME: &str = "name";

/// The share of a layout's spare space the selection takes.
pub const STRETCH: &str = "Stretch";

/// The selection's alignment across its layout: vertical in a row, horizontal in a column or
/// a Form layout.
pub const ALIGN: &str = "Align";

/// The space around the selection inside its layout, on all four sides.
pub const MARGIN: &str = "Margin";

/// The column of the selection's cell in a Form layout: `0` labels, `1` fields.
pub const CELL_COLUMN: &str = "Column";

/// How many columns the selection's cell in a Form layout spans.
pub const CELL_SPAN: &str = "Column span";

/// A layout's space between its children (or rows), its first parameter.
pub const SPACING: &str = "Spacing";

/// A layout's space inside its edges, its second parameter.
pub const MARGINS: &str = "Margins";

/// How a row or column aligns its children across it, its third parameter.
pub const ALIGN_ITEMS: &str = "Align items";

/// A Form layout's space between the label column and the fields, its third parameter.
pub const COLUMN_SPACING: &str = "Column spacing";

/// How a Form layout aligns its labels, its fourth parameter.
pub const LABEL_ALIGN: &str = "Label align";

/// The width below which a Form layout puts its labels above their fields, its fifth parameter.
pub const WRAP_BELOW: &str = "Wrap below";

/// The header of a list's or table's sample-data settings.
pub const SAMPLE_DATA: &str = "Sample Data";

/// The row naming the sample-data file.
pub const SAMPLE_FILE: &str = "Sample file";

/// The row that says the application ships the sample rows.
pub const SAMPLE_SHIP: &str = "Ship with app";

/// The row whose button writes a sample-data file.
pub const SAMPLE_GENERATE: &str = "Data";

/// The rows of an **In** section, in order.
pub const IN_LAYOUT_ROWS: [&str; 5] = [STRETCH, ALIGN, MARGIN, CELL_COLUMN, CELL_SPAN];

/// The names of the alignment codes, by code: `0` start, `1` center, `2` end, `3` fill.
pub const ALIGN_CHOICES: [&str; 4] = ["start", "center", "end", "fill"];

/// The widget properties a type's text goes by, listed under Identity as in the mockup.
const IDENTITY_PROPERTIES: [&str; 4] = ["name", "text", "title", "label"];

/// The geometry properties, under Layout.
const GEOMETRY: [&str; 4] = ["x", "y", "width", "height"];

/// The introspected properties the **In** section shows in its own way.
const LAYOUT_PARAMS: [&str; 7] = [
    "stretch",
    "margin_left",
    "margin_top",
    "margin_right",
    "margin_bottom",
    "align_horizontal",
    "align_vertical",
];

/// What the property grid shows: the inspected object and what the resource file says about
/// its layouts.  The grid's source and the application share it, so the application can bring
/// it up to date without interrupting an edit.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Snapshot {
    /// The widget on the surface; `None` shows nothing.
    pub widget: Option<WidgetId>,
    /// Its object in the resource file.
    pub object: u32,
    /// Its ID symbol's name, such as `OkButton`.
    pub name: String,
    /// The names of the form's other widgets, which it cannot be given.
    pub taken: Vec<String>,
    /// Its registered type name, such as `pushrod.button`.
    pub type_name: String,
    /// `true` for the form itself, whose position the design surface sets.
    pub root: bool,
    /// The kind of layout its parent has; `None` outside a layout.
    pub parent: Option<LayoutKind>,
    /// Its settings inside its parent's layout.
    pub child: ChildLayout,
    /// Its own layout, when it has one.
    pub own: Option<(LayoutKind, LayoutSpec)>,
    /// The default of each property, from a widget of the same type made fresh.
    pub defaults: BTreeMap<String, PropertyValue>,
    /// The position and size to show, when they differ from the widget's: while it is dragged
    /// with an outline, where the outline is.
    pub bounds: Option<Rect>,
    /// Its properties that refer to resources, by name, as the grid shows them, such as
    /// `@strings.OK_TEXT`.
    pub references: BTreeMap<String, String>,
    /// The names of the resource file's strings, images, and icons.
    pub names: ResourceNames,
    /// Its sample-data settings; `None` for a widget that cannot show sample data.
    pub sample: Option<SampleSettings>,
    /// The other selected widgets, when several are selected: the grid then shows only the
    /// properties they all share ([`shared_rows`]), and an edit sets every one of them.
    pub others: Vec<Snapshot>,
}

impl Snapshot {
    /// Returns the objects the grid edits: this one, then the other selected widgets'.
    ///
    /// # Returns
    ///
    /// The object numbers; empty when nothing is inspected.
    pub fn objects(&self) -> Vec<u32> {
        if self.widget.is_none() {
            return Vec::new();
        }

        std::iter::once(self.object)
            .chain(self.others.iter().map(|other| other.object))
            .collect()
    }
}

/// The sample-data settings of a list or table, as the grid shows them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SampleSettings {
    /// The file, relative to the project folder; empty for none.
    pub file: String,
    /// Whether the application ships the rows.
    pub ship: bool,
    /// The project folder, which a typed file is checked against.
    pub root: Option<PathBuf>,
}

/// The application's handle on what the property grid shows.
#[derive(Debug, Clone, Default)]
pub struct PropertyTarget {
    /// The snapshot the grid's source reads.
    shared: Rc<RefCell<Snapshot>>,
    /// The registered font families, for the font choices.
    fonts: Rc<RefCell<Vec<String>>>,
    /// Each selected object's value before the last edit of several, by object number.
    before: Rc<RefCell<BTreeMap<u32, PropertyValue>>>,
}

impl PropertyTarget {
    /// Returns a copy of what the grid shows.
    ///
    /// # Returns
    ///
    /// The snapshot.
    pub fn snapshot(&self) -> Snapshot {
        self.shared.borrow().clone()
    }

    /// Returns a source for the grid that reads this target.
    ///
    /// # Returns
    ///
    /// The source.
    pub fn source(&self) -> DesignedProperties {
        DesignedProperties {
            shared: Rc::clone(&self.shared),
            fonts: Rc::clone(&self.fonts),
            before: Rc::clone(&self.before),
        }
    }

    /// Returns a selected object's value before the last edit made to several widgets at once.
    ///
    /// # Arguments
    ///
    /// * `object` - The object's number.
    ///
    /// # Returns
    ///
    /// The value its row showed; `None` when the last edit did not include the object.
    pub fn value_before(&self, object: u32) -> Option<PropertyValue> {
        self.before.borrow().get(&object).cloned()
    }

    /// Sets the font families a font property can choose from.
    ///
    /// # Arguments
    ///
    /// * `families` - The registered families, such as the engine's `fonts().families()`.
    pub fn set_fonts(&self, families: Vec<String>) {
        *self.fonts.borrow_mut() = families;
    }

    /// Returns the grid's text editor, which checks string references against this target's
    /// resource names.
    ///
    /// # Returns
    ///
    /// The editor, to register as [`TEXT_EDITOR`].
    pub fn text_editor(&self) -> ResourceTextEditor {
        ResourceTextEditor::new(Rc::clone(&self.shared))
    }

    /// Returns the grid's name editor, which checks a name against this target's form.
    ///
    /// # Returns
    ///
    /// The editor, to register as [`NAME_EDITOR`].
    pub fn name_editor(&self) -> NameEditor {
        NameEditor::new(Rc::clone(&self.shared))
    }
}

/// The [`PropertySource`] of the inspector's grid: the inspected widget's introspected
/// properties, sorted under their headers, and the layout sections from the resource file.
#[derive(Debug, Clone)]
pub struct DesignedProperties {
    /// The snapshot, shared with [`PropertyTarget`].
    shared: Rc<RefCell<Snapshot>>,
    /// The registered font families, shared with [`PropertyTarget`].
    fonts: Rc<RefCell<Vec<String>>>,
    /// Each selected object's value before the last edit of several, shared with
    /// [`PropertyTarget`].
    before: Rc<RefCell<BTreeMap<u32, PropertyValue>>>,
}

impl DesignedProperties {
    /// Creates a source reading a snapshot of its own, for tests and tools.
    ///
    /// # Arguments
    ///
    /// * `snapshot` - What to show.
    ///
    /// # Returns
    ///
    /// The source.
    pub fn new(snapshot: Snapshot) -> Self {
        Self {
            shared: Rc::new(RefCell::new(snapshot)),
            fonts: Rc::default(),
            before: Rc::default(),
        }
    }
}

/// Returns the header a widget property goes under.
///
/// # Arguments
///
/// * `property` - The introspected property.
/// * `core` - `true` if every widget has it (see `pushrod::properties::core_properties`).
/// * `type_title` - The widget type's display name, such as `Slider`: the header of its own
///   properties that fit no other.
///
/// # Returns
///
/// Identity for the name and text, Layout for the position and size, Behavior and Appearance
/// as the property grid sorts the core properties; for the type's own, Behavior for
/// true-or-false values, Appearance for colors and fonts, and the type's name for the rest.
pub fn category_of(property: &Property, core: bool, type_title: &str) -> String {
    let name = property.name.as_str();

    if IDENTITY_PROPERTIES.contains(&name) {
        IDENTITY.to_string()
    } else if GEOMETRY.contains(&name) {
        LAYOUT.to_string()
    } else if core {
        category_for(property).to_string()
    } else if property.kind == PropertyKind::Bool {
        BEHAVIOR.to_string()
    } else if type_title.is_empty()
        || property.kind == PropertyKind::Color
        || name == "font"
        || name.ends_with("_color")
    {
        APPEARANCE.to_string()
    } else {
        type_title.to_string()
    }
}

/// Returns a header's place in the grid: [`SECTION_ORDER`] first, then the type's own headers,
/// then the selection's own layout, then the **In** section.
///
/// # Arguments
///
/// * `category` - The header.
///
/// # Returns
///
/// The rank; lower comes first.
pub(crate) fn rank(category: &str) -> usize {
    if let Some(at) = SECTION_ORDER.iter().position(|c| *c == category) {
        at
    } else if category.starts_with("In ") {
        SECTION_ORDER.len() + 2
    } else if category.ends_with(" Layout") {
        SECTION_ORDER.len() + 1
    } else {
        SECTION_ORDER.len()
    }
}

/// Returns the header of the selection's settings inside its parent's layout.
///
/// # Arguments
///
/// * `kind` - The parent's layout.
///
/// # Returns
///
/// `In Row`, `In Column`, or `In Form`.
pub fn in_layout_title(kind: LayoutKind) -> String {
    format!("In {}", kind.name())
}

/// Returns the header of a layout's own settings.
///
/// # Arguments
///
/// * `kind` - The layout.
///
/// # Returns
///
/// `Row Layout`, `Column Layout`, or `Form Layout`.
pub fn layout_title(kind: LayoutKind) -> String {
    format!("{} Layout", kind.name())
}

/// Returns the editor of a whole number from `min` to `max`.
///
/// # Arguments
///
/// * `min` - The smallest value.
/// * `max` - The largest value.
///
/// # Returns
///
/// The editor.
fn integer(min: i64, max: i64) -> PropertyEditor {
    PropertyEditor::Integer { min, max }
}

/// Returns the editor of an alignment code, chosen by name from [`ALIGN_CHOICES`].
///
/// # Returns
///
/// The editor.
fn alignment() -> PropertyEditor {
    PropertyEditor::choice(ALIGN_CHOICES)
}

/// Returns which of a layout's parameters a row of its own section edits.
///
/// # Arguments
///
/// * `kind` - The layout.
/// * `name` - The row, such as [`SPACING`].
///
/// # Returns
///
/// The parameter's index; `None` if the layout has no such row.
pub fn param_index(kind: LayoutKind, name: &str) -> Option<usize> {
    match (kind, name) {
        (LayoutKind::None, _) => None,
        (_, SPACING) => Some(0),
        (_, MARGINS) => Some(1),
        (LayoutKind::Column | LayoutKind::Row, ALIGN_ITEMS) => Some(2),
        (LayoutKind::Form, COLUMN_SPACING) => Some(2),
        (LayoutKind::Form, LABEL_ALIGN) => Some(3),
        (LayoutKind::Form, WRAP_BELOW) => Some(4),
        _ => None,
    }
}

/// Lists a layout's own settings, as rows under its header.
///
/// # Arguments
///
/// * `kind` - The layout.
/// * `spec` - Its stored settings.
///
/// # Returns
///
/// Spacing and margins; then the children's alignment for a row or column, or the column
/// spacing, label alignment, and wrap width for a Form layout.  Each is marked changed against
/// the layout's starting settings ([`LayoutKind::default_spec`]).
pub fn layout_rows(kind: LayoutKind, spec: &LayoutSpec) -> Vec<GridProperty> {
    let names: &[&str] = match kind {
        LayoutKind::None => &[],
        LayoutKind::Column | LayoutKind::Row => &[SPACING, MARGINS, ALIGN_ITEMS],
        LayoutKind::Form => &[SPACING, MARGINS, COLUMN_SPACING, LABEL_ALIGN, WRAP_BELOW],
    };
    let starting = kind.default_spec();
    let category = layout_title(kind);

    names
        .iter()
        .filter_map(|&name| {
            let index = param_index(kind, name)?;
            let at = |spec: &LayoutSpec| i64::from(spec.params.get(index).copied().unwrap_or(0));
            let editor = match name {
                ALIGN_ITEMS | LABEL_ALIGN => alignment(),
                _ => integer(0, i64::from(i32::MAX)),
            };

            Some(
                GridProperty::new(category.clone(), name, PropertyValue::Int(at(spec)))
                    .editor(editor)
                    .default_value(PropertyValue::Int(at(&starting))),
            )
        })
        .collect()
}

/// Lists the selection's settings inside its parent's layout, as rows under **In Row** (or
/// Column, or Form).
///
/// # Arguments
///
/// * `kind` - The parent's layout.
/// * `child` - The selection's stored settings there.
///
/// # Returns
///
/// Stretch, alignment, and margin; in a Form layout also its cell's column and column span.
pub fn in_layout_rows(kind: LayoutKind, child: &ChildLayout) -> Vec<GridProperty> {
    if kind == LayoutKind::None {
        return Vec::new();
    }

    let category = in_layout_title(kind);
    let align = if kind == LayoutKind::Row {
        child.vertical
    } else {
        child.horizontal
    };
    let mut rows = vec![
        GridProperty::new(
            category.clone(),
            STRETCH,
            PropertyValue::Int(i64::from(child.stretch)),
        )
        .editor(integer(0, i64::from(u16::MAX))),
        GridProperty::new(
            category.clone(),
            ALIGN,
            PropertyValue::Int(i64::from(align)),
        )
        .editor(alignment()),
        GridProperty::new(
            category.clone(),
            MARGIN,
            PropertyValue::Int(i64::from(child.margins[0])),
        )
        .editor(integer(0, i64::from(i32::MAX))),
    ];

    if kind == LayoutKind::Form {
        rows.push(
            GridProperty::new(
                category.clone(),
                CELL_COLUMN,
                PropertyValue::Int(i64::from(child.cell[0])),
            )
            .editor(integer(0, 1)),
        );
        rows.push(
            GridProperty::new(
                category,
                CELL_SPAN,
                PropertyValue::Int(i64::from(child.cell[2])),
            )
            .editor(integer(0, 2)),
        );
    }

    rows
}

/// Returns whether a row belongs to a layout section rather than to the widget.
///
/// # Arguments
///
/// * `name` - The row's name.
///
/// # Returns
///
/// `true` for the **In** section's rows and a layout's own.
pub fn is_layout_row(name: &str) -> bool {
    IN_LAYOUT_ROWS.contains(&name)
        || [
            SPACING,
            MARGINS,
            ALIGN_ITEMS,
            COLUMN_SPACING,
            LABEL_ALIGN,
            WRAP_BELOW,
        ]
        .contains(&name)
}

/// Reads a whole number that fits a type, for a layout row.
///
/// # Arguments
///
/// * `name` - The row, for the error.
/// * `value` - The value.
///
/// # Returns
///
/// The number.
///
/// # Errors
///
/// [`Error::Property`] if the value is not a whole number, or does not fit.
fn whole<T: TryFrom<i64>>(name: &str, value: &PropertyValue) -> Result<T> {
    match value {
        PropertyValue::Int(n) => T::try_from(*n).map_err(|_| Error::property(name, "out of range")),
        _ => Err(Error::property(name, "must be a whole number")),
    }
}

/// Changes one of the selection's settings inside its parent's layout.
///
/// # Arguments
///
/// * `child` - The settings.
/// * `kind` - The parent's layout.
/// * `name` - The row, one of [`IN_LAYOUT_ROWS`].
/// * `value` - The new value.
///
/// # Returns
///
/// `Ok(())` once changed.
///
/// # Errors
///
/// [`Error::Property`] for another row, or a value that does not fit.
pub fn set_child_setting(
    child: &mut ChildLayout,
    kind: LayoutKind,
    name: &str,
    value: &PropertyValue,
) -> Result<()> {
    match name {
        STRETCH => child.stretch = whole(name, value)?,
        ALIGN => {
            let code: u8 = whole(name, value)?;

            if usize::from(code) >= ALIGN_CHOICES.len() {
                return Err(Error::property(name, "unknown alignment"));
            }

            if kind == LayoutKind::Row {
                child.vertical = code;
            } else {
                child.horizontal = code;
            }
        }
        MARGIN => child.margins = [whole(name, value)?; 4],
        CELL_COLUMN if kind == LayoutKind::Form => child.cell[0] = whole(name, value)?,
        CELL_SPAN if kind == LayoutKind::Form => child.cell[2] = whole(name, value)?,
        _ => return Err(Error::property(name, "not a setting of this layout")),
    }

    Ok(())
}

/// Changes one of a layout's own settings.
///
/// # Arguments
///
/// * `spec` - The layout's stored settings; missing parameters are filled from its starting
///   settings first.
/// * `kind` - The layout.
/// * `name` - The row, such as [`SPACING`].
/// * `value` - The new value.
///
/// # Returns
///
/// `Ok(())` once changed.
///
/// # Errors
///
/// [`Error::Property`] for a row the layout does not have, or a value that does not fit.
pub fn set_layout_setting(
    spec: &mut LayoutSpec,
    kind: LayoutKind,
    name: &str,
    value: &PropertyValue,
) -> Result<()> {
    let index = param_index(kind, name)
        .ok_or_else(|| Error::property(name, "not a setting of this layout"))?;
    let n: i32 = whole(name, value)?;

    if n < 0 {
        return Err(Error::property(name, "must not be negative"));
    }

    if matches!(name, ALIGN_ITEMS | LABEL_ALIGN) && n as usize >= ALIGN_CHOICES.len() {
        return Err(Error::property(name, "unknown alignment"));
    }

    let starting = kind.default_spec().params;

    while spec.params.len() <= index {
        spec.params
            .push(starting.get(spec.params.len()).copied().unwrap_or(0));
    }

    spec.params[index] = n;
    Ok(())
}

/// Converts a property value to the value a form file stores.
///
/// # Arguments
///
/// * `value` - The value.
///
/// # Returns
///
/// The stored value; `None` for a kind of value form files cannot store.
pub fn stored_value(value: &PropertyValue) -> Option<FormValue> {
    Some(match value {
        PropertyValue::Bool(v) => FormValue::Bool(*v),
        PropertyValue::Int(v) => FormValue::Int(*v),
        PropertyValue::Float(v) => FormValue::Float(*v),
        PropertyValue::Text(v) => FormValue::Text(v.clone()),
        PropertyValue::Color(v) => FormValue::Color(*v),
        _ => return None,
    })
}

/// Writes one edited row to an object in the resource file: the position, size, and flags to
/// its own fields, a layout row to its child layout or layout property, and anything else to
/// a named property, which the form loader gives the widget at run time.
///
/// # Arguments
///
/// * `record` - The object.
/// * `parent` - The kind of layout its parent has; `None` outside a layout.
/// * `name` - The row.
/// * `value` - The new value.
///
/// # Returns
///
/// `Ok(())` once written.
///
/// # Errors
///
/// [`Error::Property`] for the name, which [`names::rename`] changes, a layout row that does not apply, or a value of
/// the wrong kind.
pub fn record_change(
    record: &mut ObjectRecord,
    parent: Option<LayoutKind>,
    name: &str,
    value: &PropertyValue,
) -> Result<()> {
    match name {
        NAME => return Err(Error::property(name, "changed by a rename")),
        "x" => record.x = whole(name, value)?,
        "y" => record.y = whole(name, value)?,
        "width" => record.width = whole(name, value)?,
        "height" => record.height = whole(name, value)?,
        "behavior" => record.behavior = whole(name, value)?,
        "state" => record.state = whole(name, value)?,
        _ if IN_LAYOUT_ROWS.contains(&name) => {
            let kind = parent.ok_or_else(|| Error::property(name, "not inside a layout"))?;
            let mut child = layouts::child_layout_of(record)
                .cloned()
                .unwrap_or_default();

            set_child_setting(&mut child, kind, name, value)?;
            layouts::set_child_layout(record, child);
        }
        _ if is_layout_row(name) => {
            let mut spec = loader::stored_spec(record)
                .cloned()
                .ok_or_else(|| Error::property(name, "no layout"))?;
            let kind = LayoutKind::from_code(spec.kind)
                .ok_or_else(|| Error::property(name, "unknown layout"))?;

            set_layout_setting(&mut spec, kind, name, value)?;
            layouts::set_spec(record, Some(spec));
        }
        _ => {
            let stored = stored_value(value)
                .ok_or_else(|| Error::property(name, "a value form files cannot store"))?;

            match record
                .properties
                .iter_mut()
                .find_map(|property| match property {
                    Stored::Named { name: n, value } if n == name => Some(value),
                    _ => None,
                }) {
                Some(existing) => *existing = stored,
                None => record.properties.push(Stored::named(name, stored)),
            }
        }
    }

    Ok(())
}

/// Writes one edited row to an object in the resource file, as [`record_change`] does, and
/// also a behavior flag row to the object's flags and a resource reference
/// (`@strings.NAME`, `@images.NAME`, `@icons.NAME`) as the resource's ID.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The object's number.
/// * `parent` - The kind of layout its parent has; `None` outside a layout.
/// * `name` - The row.
/// * `value` - The new value.
///
/// # Returns
///
/// `Ok(())` once written.
///
/// # Errors
///
/// [`Error::Property`] for no such object, a reference to a resource that does not exist, or
/// what [`record_change`] refuses.
pub fn edit_record(
    file: &mut FormFile,
    object: u32,
    parent: Option<LayoutKind>,
    name: &str,
    value: &PropertyValue,
) -> Result<()> {
    let stored = match value {
        PropertyValue::Text(text) if editors::looks_like_reference(text) => Some(
            Reference::parse(text)
                .and_then(|reference| reference.stored(file))
                .ok_or_else(|| Error::property(name, "no such resource"))?,
        ),
        _ => None,
    };
    let record = file
        .objects
        .get_mut(object as usize)
        .ok_or_else(|| Error::property(name, "no such object"))?;

    if let Some(flag) = editors::flag_of(name) {
        let PropertyValue::Bool(on) = value else {
            return Err(Error::property(name, "must be true or false"));
        };

        record.behavior = editors::with_flag(record.behavior, flag, *on);
        return Ok(());
    }

    match stored {
        Some(stored) => {
            record
                .properties
                .retain(|p| !matches!(p, Stored::Named { name: n, .. } if n == name));
            record.properties.push(Stored::named(name, stored));
            Ok(())
        }
        None => record_change(record, parent, name, value),
    }
}

/// The rows no edit of several widgets at once can set: the name, which each widget has its
/// own of, and the sample-data generator, which writes one file.
const ONE_WIDGET_ROWS: [&str; 2] = [NAME, SAMPLE_GENERATE];

/// Lists one inspected widget's rows, not yet sorted under their headers.
///
/// # Arguments
///
/// * `snap` - What the grid shows of the widget.
/// * `cache` - The window's widgets.
/// * `fonts` - The registered font families, for the font choices.
///
/// # Returns
///
/// The rows: its name, its introspected properties, its sample-data settings, its own layout's
/// settings, and its settings inside its parent's layout; none when the widget is gone.
fn rows_of(snap: &Snapshot, cache: &WidgetCache, fonts: &[String]) -> Vec<GridProperty> {
    let Some(widget) = snap.widget.and_then(|id| cache.get(id)) else {
        return Vec::new();
    };
    let core: Vec<String> = core_properties(widget)
        .into_iter()
        .map(|p| p.name)
        .collect();
    let title = PaletteEntry::of(&snap.type_name).name;
    let placed = snap.root || snap.parent.is_some();
    let mut rows = vec![
        GridProperty::new(IDENTITY, NAME, PropertyValue::Text(snap.name.clone()))
            .editor(PropertyEditor::Custom(NAME_EDITOR.to_string()))
            .read_only(snap.root),
    ];

    for property in widget.properties() {
        let name = property.name.as_str();

        if name == NAME || LAYOUT_PARAMS.contains(&name) {
            continue;
        }

        if name == BEHAVIOR_PROPERTY {
            let default = snap.defaults.get(name).and_then(editors::bits_of);

            if let Some(bits) = editors::bits_of(&property.value) {
                rows.extend(editors::flag_rows(bits, default));
            }

            continue;
        }

        let category = category_of(&property, core.iter().any(|c| c == name), &title);
        let locked = match name {
            "x" | "y" => placed,
            "width" | "height" => snap.parent.is_some(),
            _ => false,
        };
        let value = match (name, snap.bounds) {
            ("x", Some(r)) => PropertyValue::Int(i64::from(r.x)),
            ("y", Some(r)) => PropertyValue::Int(i64::from(r.y)),
            ("width", Some(r)) => PropertyValue::Int(i64::from(r.w)),
            ("height", Some(r)) => PropertyValue::Int(i64::from(r.h)),
            _ => snap.references.get(name).map_or_else(
                || property.value.clone(),
                |label| PropertyValue::Text(label.clone()),
            ),
        };
        let mut row = GridProperty::new(category, name, value)
            .editor(
                if icon_picker::is_icon_property(&snap.type_name, &property) {
                    PropertyEditor::Picker
                } else {
                    editors::editor_of(&property, &snap.names, fonts)
                },
            )
            .read_only(locked);

        if let Some(default) = snap.defaults.get(name) {
            row = row.default_value(default.clone());
        }

        rows.push(row);
    }

    if let Some(sample) = &snap.sample {
        rows.extend([
            GridProperty::new(
                SAMPLE_DATA,
                SAMPLE_FILE,
                PropertyValue::Text(sample.file.clone()),
            )
            .editor(PropertyEditor::Text),
            GridProperty::new(SAMPLE_DATA, SAMPLE_SHIP, PropertyValue::Bool(sample.ship))
                .editor(PropertyEditor::Bool),
            GridProperty::new(
                SAMPLE_DATA,
                SAMPLE_GENERATE,
                PropertyValue::Text("Generate sample...".to_string()),
            )
            .editor(PropertyEditor::Picker),
        ]);
    }

    if let Some((kind, spec)) = &snap.own {
        rows.extend(layout_rows(*kind, spec));
    }

    if let Some(kind) = snap.parent {
        rows.extend(in_layout_rows(kind, &snap.child));
    }

    rows
}

/// Keeps the rows every selected widget has, for a selection of several: same name, header,
/// and editor.  A row whose values differ is marked mixed, so the grid shows it blank.
///
/// # Arguments
///
/// * `first` - The first selected widget's rows, whose values the grid holds.
/// * `others` - The rows of each of the other selected widgets.
///
/// # Returns
///
/// The shared rows, in `first`'s order: read-only if any widget's is, with a default only when
/// all have the same one.  The name, the sample-data generator ([`SAMPLE_GENERATE`]), and
/// picker rows (which edit one widget) are left out.
pub fn shared_rows(first: Vec<GridProperty>, others: &[Vec<GridProperty>]) -> Vec<GridProperty> {
    first
        .into_iter()
        .filter(|row| {
            !ONE_WIDGET_ROWS.contains(&row.name.as_str()) && row.editor != PropertyEditor::Picker
        })
        .filter_map(|row| {
            let matching: Vec<&GridProperty> = others
                .iter()
                .map(|rows| {
                    rows.iter().find(|other| {
                        other.name == row.name
                            && other.category == row.category
                            && other.editor == row.editor
                    })
                })
                .collect::<Option<_>>()?;
            let mixed = matching.iter().any(|other| other.value != row.value);
            let read_only = row.read_only || matching.iter().any(|other| other.read_only);
            let same_default = matching.iter().all(|other| other.default == row.default);
            let mut row = row.mixed(mixed).read_only(read_only);

            if !same_default {
                row.default = None;
            }

            Some(row)
        })
        .collect()
}

/// Changes a row of one inspected widget: a widget property on the widget at once, a layout
/// row, the name, a sample-data setting, or a resource reference in the snapshot, until the
/// edit that follows writes it to the resource file.
///
/// # Arguments
///
/// * `snap` - What the grid shows of the widget.
/// * `cache` - The window's widgets.
/// * `name` - The row.
/// * `value` - The new value.
///
/// # Returns
///
/// `Ok(())` once changed.
///
/// # Errors
///
/// [`Error::Property`] for a value not accepted, and [`Error::UnknownWidget`] when nothing is
/// inspected.
fn set_one(
    snap: &mut Snapshot,
    cache: &mut WidgetCache,
    name: &str,
    value: &PropertyValue,
) -> Result<()> {
    let id = snap.widget.ok_or(Error::UnknownWidget { id: 0 })?;

    if name == NAME {
        let PropertyValue::Text(text) = value else {
            return Err(Error::property(name, "must be text"));
        };

        if snap.root {
            return Err(Error::property(name, "the form is renamed in the drawer"));
        }

        names::check_name(text, &snap.taken)
            .map_err(|reason| Error::property(name, reason.to_string()))?;
        snap.name = text.clone();
        return Ok(());
    }

    if name == SAMPLE_FILE || name == SAMPLE_SHIP {
        let sample = snap
            .sample
            .as_mut()
            .ok_or_else(|| Error::property(name, "takes no sample data"))?;

        match value {
            PropertyValue::Bool(on) if name == SAMPLE_SHIP => sample.ship = *on,
            PropertyValue::Text(file) if name == SAMPLE_FILE => {
                let file = file.trim();

                if let (false, Some(root)) = (file.is_empty(), sample.root.as_deref()) {
                    sample_data::load(root, file)
                        .map_err(|reason| Error::property(name, reason))?;
                }

                sample.file = file.to_string();
            }
            _ => return Err(Error::property(name, "a value of the wrong kind")),
        }

        return Ok(());
    }

    if IN_LAYOUT_ROWS.contains(&name) {
        let kind = snap
            .parent
            .ok_or_else(|| Error::property(name, "not inside a layout"))?;

        return set_child_setting(&mut snap.child, kind, name, value);
    }

    if GEOMETRY.contains(&name) {
        // The widget's own position and size from now on, not a drag's outline.
        snap.bounds = None;
    }

    if is_layout_row(name) {
        let (kind, spec) = snap
            .own
            .as_mut()
            .ok_or_else(|| Error::property(name, "no layout"))?;

        return set_layout_setting(spec, *kind, name, value);
    }

    if let Some(flag) = editors::flag_of(name) {
        let PropertyValue::Bool(on) = value else {
            return Err(Error::property(name, "must be true or false"));
        };
        let bits = cache
            .get(id)
            .map(|w| u32::from(w.behavior().bits()))
            .ok_or(Error::UnknownWidget { id })?;
        let bits = editors::with_flag(bits, flag, *on);

        return cache
            .set_property(id, BEHAVIOR_PROPERTY, &PropertyValue::Int(i64::from(bits)))
            .map(|_| ());
    }

    if let PropertyValue::Text(text) = value
        && editors::looks_like_reference(text)
    {
        // The widget is given what the reference names when the edit is applied.
        if !Reference::parse(text).is_some_and(|r| r.exists(&snap.names)) {
            return Err(Error::property(name, "no such resource"));
        }

        snap.references
            .insert(name.to_string(), text.trim().to_string());
        return Ok(());
    }

    cache.set_property(id, name, value)?;
    snap.references.remove(name);
    Ok(())
}

impl PropertySource for DesignedProperties {
    /// Lists the inspected widget's rows: its name, its introspected properties under their
    /// headers (the layout parameters only in the **In** section), its own layout's settings,
    /// and its settings inside its parent's layout.  With several widgets selected, only the
    /// rows they share, blank where their values differ ([`shared_rows`]).
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    ///
    /// # Returns
    ///
    /// The rows, by header; none when nothing is inspected or the widget is gone.
    fn properties(&self, cache: &WidgetCache) -> Vec<GridProperty> {
        let snap = self.shared.borrow();
        let fonts = self.fonts.borrow();
        let mut rows = rows_of(&snap, cache, &fonts);

        if !snap.others.is_empty() && !rows.is_empty() {
            let others: Vec<Vec<GridProperty>> = snap
                .others
                .iter()
                .map(|other| rows_of(other, cache, &fonts))
                .collect();

            rows = shared_rows(rows, &others);
        }

        rows.sort_by_key(|row| rank(&row.category));
        rows
    }

    /// Changes a row: a widget property on the widget at once, so the designer shows it; a
    /// layout row in the snapshot, until the [`InspectorEdit`] that follows writes it to the
    /// resource file and lays the form out again; the name in the snapshot, until the
    /// [`RenameWidget`](names::RenameWidget) that follows.  With several widgets selected, the
    /// row is changed on every one, each one's value before is kept for the edit's undo, and
    /// if one refuses the value, those already changed are set back.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `name` - The row.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `Ok(())` once changed.
    ///
    /// # Errors
    ///
    /// [`Error::Property`] for a value not accepted, and [`Error::UnknownWidget`]
    /// when nothing is inspected.
    fn set_property(
        &mut self,
        cache: &mut WidgetCache,
        name: &str,
        value: &PropertyValue,
    ) -> Result<()> {
        let mut snap = self.shared.borrow_mut();

        if snap.others.is_empty() {
            return set_one(&mut snap, cache, name, value);
        }

        if ONE_WIDGET_ROWS.contains(&name) {
            return Err(Error::property(name, "set on one widget at a time"));
        }

        let fonts = self.fonts.borrow();
        let mut others = std::mem::take(&mut snap.others);
        let mut before = BTreeMap::new();
        let mut result = Ok(());

        for member in std::iter::once(&mut *snap).chain(others.iter_mut()) {
            let old = rows_of(member, cache, &fonts)
                .into_iter()
                .find(|row| row.name == name)
                .map(|row| row.value);
            let Some(old) = old else {
                result = Err(Error::property(name, "not shared by every selected widget"));
                break;
            };

            if let Err(error) = set_one(member, cache, name, value) {
                result = Err(error);
                break;
            }

            before.insert(member.object, old);
        }

        if result.is_err() {
            for member in std::iter::once(&mut *snap).chain(others.iter_mut()) {
                if let Some(old) = before.get(&member.object) {
                    let _ = set_one(member, cache, name, old);
                }
            }

            before.clear();
        }

        snap.others = others;
        *self.before.borrow_mut() = before;
        result
    }
}

/// Returns the defaults of a type's properties, from a widget of the type made fresh through
/// the registry as the palette places it.
///
/// # Arguments
///
/// * `type_name` - The registered type name.
///
/// # Returns
///
/// The defaults, without the position and size; empty when the registry cannot build the type
/// (a library's widget Chassis has no constructor for).
pub fn defaults_for(type_name: &str) -> BTreeMap<String, PropertyValue> {
    let registry = app::registry();
    let display = PaletteEntry::of(type_name).name;
    let Ok((required, _)) = placement::starting_properties(&registry, type_name, &display) else {
        return BTreeMap::new();
    };
    let mut props = Properties::new();

    for (name, value) in required {
        props.set(name, PropertyValue::Text(value));
    }

    registry
        .create(type_name, &props)
        .map(|fresh| {
            fresh
                .properties()
                .into_iter()
                .filter(|p| !GEOMETRY.contains(&p.name.as_str()))
                .map(|p| (p.name, p.value))
                .collect()
        })
        .unwrap_or_default()
}

/// Works out what the grid shows for a target.
///
/// # Arguments
///
/// * `state` - The application state: the resource file and the open form.
/// * `target` - What the inspector shows.
/// * `previous` - What the grid showed, whose defaults are kept for the same type.
/// * `selection` - The widgets selected on the design surface, in the order they were selected;
///   read only when several are.
///
/// # Returns
///
/// The snapshot: the one selected widget, or the form with nothing selected; for several
/// widgets, the first with the others in [`Snapshot::others`]; an empty one for a handler, or
/// no form.
pub fn snapshot_for(
    state: &ChassisState,
    target: &InspectorTarget,
    previous: &Snapshot,
    selection: &[WidgetId],
) -> Snapshot {
    let (Some(file), Some(form)) = (state.resources.as_ref(), state.designer.form()) else {
        return Snapshot::default();
    };
    let (object, bounds) = match target {
        InspectorTarget::Widget(summary)
        | InspectorTarget::HandlerWidget {
            widget: summary, ..
        } if summary.count > 1 => {
            return several_snapshot(state, selection, previous);
        }
        InspectorTarget::Widget(summary)
        | InspectorTarget::HandlerWidget {
            widget: summary, ..
        } if summary.count == 1 => (summary.object, Some(summary.bounds)),
        InspectorTarget::Form(_) => (object_of(file, form, form.root()), None),
        _ => (None, None),
    };

    object
        .and_then(|object| object_snapshot(state, object, bounds, previous))
        .unwrap_or_default()
}

/// Works out what the grid shows for several selected widgets.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `selection` - The selected widgets.
/// * `previous` - What the grid showed, whose defaults are kept for the same types.
///
/// # Returns
///
/// The first widget's snapshot with the others' in [`Snapshot::others`]; an empty one when none
/// is one of the form's.
fn several_snapshot(state: &ChassisState, selection: &[WidgetId], previous: &Snapshot) -> Snapshot {
    let (Some(file), Some(form)) = (state.resources.as_ref(), state.designer.form()) else {
        return Snapshot::default();
    };
    let mut members = selection
        .iter()
        .filter_map(|&id| object_of(file, form, id))
        .filter_map(|object| {
            let type_name = file
                .objects
                .get(object as usize)
                .map(|record| record.type_name.as_str());
            let known = std::iter::once(previous)
                .chain(previous.others.iter())
                .find(|known| Some(known.type_name.as_str()) == type_name)
                .unwrap_or(previous);

            object_snapshot(state, object, None, known)
        });
    let Some(mut first) = members.next() else {
        return Snapshot::default();
    };

    first.others = members.collect();
    first
}

/// Works out what the grid shows for one object.
///
/// # Arguments
///
/// * `state` - The application state: the resource file and the open form.
/// * `object` - The object's number.
/// * `bounds` - The position and size to show instead of the widget's, such as a drag's outline.
/// * `previous` - What the grid showed, whose defaults are kept for the same type.
///
/// # Returns
///
/// The snapshot; `None` when the object or its widget does not exist.
fn object_snapshot(
    state: &ChassisState,
    object: u32,
    bounds: Option<Rect>,
    previous: &Snapshot,
) -> Option<Snapshot> {
    let (file, form) = (state.resources.as_ref()?, state.designer.form()?);
    let record = file.objects.get(object as usize)?;
    let widget = form.id(object)?;
    let root = widget == form.root();
    let parent = (!root)
        .then(|| layouts::kind_of(file, record.parent))
        .filter(|kind| *kind != LayoutKind::None);
    let own = layouts::spec_of(file, object).and_then(|spec| {
        LayoutKind::from_code(spec.kind)
            .filter(|kind| *kind != LayoutKind::None)
            .map(|kind| (kind, spec.clone()))
    });
    let defaults = if previous.type_name == record.type_name {
        previous.defaults.clone()
    } else {
        defaults_for(&record.type_name)
    };

    Some(Snapshot {
        widget: Some(widget),
        object,
        name: widget_name(file, object),
        taken: object_of(file, form, form.root())
            .map(|root| names::taken(file, root, object))
            .unwrap_or_default(),
        type_name: record.type_name.clone(),
        root,
        parent,
        child: layouts::child_layout_of(record)
            .cloned()
            .unwrap_or_default(),
        own,
        defaults,
        bounds,
        references: editors::references_of(file, record),
        names: ResourceNames::of(file),
        sample: sample_data::supports(&record.type_name).then(|| SampleSettings {
            file: sample_data::file_of(record).to_string(),
            ship: sample_data::ships(record),
            root: state
                .project
                .as_ref()
                .map(|project| project.root().to_path_buf()),
        }),
        others: Vec::new(),
    })
}

/// Makes the grid show a target: a new source when the inspected widgets changed (dropping an
/// edit in progress), or the same source listed again when only their values may have.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
/// * `target` - What the inspector shows.
pub fn show(cache: &mut WidgetCache, state: &ChassisState, target: &InspectorTarget) {
    let shared = &state.properties;
    let previous = shared.snapshot();
    let selection = cache.design_selection().to_vec();
    let next = snapshot_for(state, target, &previous, &selection);
    let moved = (previous.widget, previous.objects()) != (next.widget, next.objects());

    if previous != next {
        *shared.shared.borrow_mut() = next;
    }

    let (bindable, linked) = bind_dialog::marks(state, cache, &shared.snapshot());
    let Some(grid) = cache.get_as_mut::<PropertyGrid>(state.ids.inspector.grid) else {
        return;
    };

    if moved {
        grid.set_source(shared.source());
    } else {
        grid.refresh();
    }

    grid.set_bindable(bindable);
    grid.set_linked(linked);
}

/// One object an [`InspectorEdit`] changes.
#[derive(Debug, Clone, PartialEq)]
pub struct EditedObject {
    /// The object in the resource file.
    pub object: u32,
    /// Its widget on the surface.
    pub widget: WidgetId,
    /// Its value before.
    pub old: PropertyValue,
}

/// The undoable change of one row of the property grid, on the inspected widget or on every
/// selected widget at once.
///
/// It keeps the resource file before and after the change, as the layout edits do, and each
/// widget's value before and the value after; applying one side installs its file, sets each
/// widget's property, and lays out the layouts it touches again.
#[derive(Debug, Clone, PartialEq)]
pub struct InspectorEdit {
    /// What the change was, such as `text on OkButton`, or `text on 3 widgets`.
    pub description: String,
    /// The resource file before the change.
    pub before: FormFile,
    /// The resource file after the change.
    pub after: FormFile,
    /// The changed objects: the inspected one, or every selected one.
    pub objects: Vec<EditedObject>,
    /// The row's name.
    pub name: String,
    /// The value after.
    pub new: PropertyValue,
}

impl InspectorEdit {
    /// Describes a change committed in the grid, without making it.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state: the resource file (still as before the change), the
    ///   open form, and what the grid shows.
    /// * `name` - The row.
    /// * `old` - The value before, of the first selected widget.
    /// * `new` - The value after.
    ///
    /// # Returns
    ///
    /// The command to push; `None` when no form is open, nothing is inspected, or the row
    /// cannot be written to the resource file.
    pub fn new(
        state: &ChassisState,
        name: &str,
        old: &PropertyValue,
        new: &PropertyValue,
    ) -> Option<Self> {
        Self::with_file(state, state.resources.clone()?, name, old, new)
    }

    /// Describes a change that also changes other resources, such as an icon added to an image
    /// list, as one step: the row is written on top of `after`, to every object the grid edits.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state, its resource file still as before the change.
    /// * `after` - The resource file with the other changes already made.
    /// * `name` - The row.
    /// * `old` - The value before, of the first selected widget; the others' are the values
    ///   the grid kept ([`PropertyTarget::value_before`]).
    /// * `new` - The value after.
    ///
    /// # Returns
    ///
    /// The command to push, as [`InspectorEdit::new`] returns it.
    pub fn with_file(
        state: &ChassisState,
        mut after: FormFile,
        name: &str,
        old: &PropertyValue,
        new: &PropertyValue,
    ) -> Option<Self> {
        let before = state.resources.clone()?;
        let snap = state.properties.snapshot();
        let widget = snap.widget?;
        let name = stored_name(name);
        let mut objects = vec![EditedObject {
            object: snap.object,
            widget,
            old: old.clone(),
        }];

        for other in &snap.others {
            objects.push(EditedObject {
                object: other.object,
                widget: other.widget?,
                old: state
                    .properties
                    .value_before(other.object)
                    .unwrap_or_else(|| old.clone()),
            });
        }

        for member in std::iter::once(&snap).chain(snap.others.iter()) {
            edit_record(&mut after, member.object, member.parent, name, new).ok()?;

            // Shipped rows follow the file, the choice to ship, and a table's columns.  A file
            // that cannot be read now is reported when the widget is filled.
            if changes_rows(name)
                && let (Some(project), Some(record)) = (
                    state.project.as_ref(),
                    after.objects.get_mut(member.object as usize),
                )
                && sample_data::supports(&record.type_name)
            {
                let _ = sample_data::sync_object(record, project.root());
            }
        }

        let target = if snap.others.is_empty() {
            snap.name.clone()
        } else {
            format!("{} widgets", objects.len())
        };

        Some(Self {
            description: format!("{name} on {target}"),
            before,
            after,
            objects,
            name: name.to_string(),
            new: new.clone(),
        })
    }

    /// Installs one side of the change.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    /// * `forward` - `true` to make the change, `false` to take it back.
    fn switch(&self, state: &mut ChassisState, ui: &mut Ui<ChassisState>, forward: bool) {
        let file = if forward { &self.after } else { &self.before };

        state.resources = Some(file.clone());
        // An icon added by the change must be installed before the widget is given its name.
        loader::install_image_lists(file);

        if let Some(form) = state.designer.form() {
            for edited in &self.objects {
                let value = if forward { &self.new } else { &edited.old };
                let record = &file.objects[edited.object as usize];
                let cache = ui.widgets();

                if IN_LAYOUT_ROWS.contains(&self.name.as_str()) {
                    if let (Some(params), Some(widget)) = (
                        layouts::child_layout_of(record).and_then(loader::child_params),
                        cache.get_mut(edited.widget),
                    ) {
                        widget.set_layout_params(params);
                    }

                    layouts::apply_layout(cache, file, form, record.parent);
                } else if is_layout_row(&self.name) {
                    layouts::apply_layout(cache, file, form, edited.object);
                } else if let Some((property, value)) =
                    editors::widget_value(file, record, &self.name, value)
                {
                    // The grid only offers values the widget accepted when they were committed.
                    let _ = cache.set_property(edited.widget, &property, &value);
                }

                if changes_rows(&self.name)
                    && let Some(root) = state.designer.project_root()
                    && let Err(problem) =
                        sample_data::fill_widget(ui.widgets(), edited.widget, record, root)
                {
                    state.message = problem;
                    app::refresh_status(ui.widgets(), state);
                }
            }
        }

        placement::finish(state, ui);
    }
}

impl UndoCommand<ChassisState> for InspectorEdit {
    /// Returns what the change was.
    ///
    /// # Returns
    ///
    /// The description, such as `text on OkButton`.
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

/// The Properties page's layout: the property grid fills the page.
#[derive(Debug)]
pub struct FillLayout;

impl Layout for FillLayout {
    /// Measures the page: whatever size it is given.
    ///
    /// # Arguments
    ///
    /// * `_children` - The visible children.
    /// * `available` - The page's size.
    ///
    /// # Returns
    ///
    /// A size hint that takes the available size.
    fn measure(&self, _children: &[ChildInfo], available: Size) -> SizeHint {
        SizeHint::new(size(0, 0), available, size(u32::MAX, u32::MAX))
    }

    /// Gives every child the whole page.
    ///
    /// # Arguments
    ///
    /// * `children` - The grid.
    /// * `bounds` - The page's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child, each the page's area.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        vec![bounds; children.len()]
    }
}

/// Adds the property grid to the inspector's Properties page, filling it.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `page` - The Properties page.
/// * `target` - What the grid shows; its source reads it.
///
/// # Returns
///
/// The grid's ID.
pub fn build<S: 'static>(
    engine: &mut Engine<S>,
    page: WidgetId,
    target: &PropertyTarget,
) -> WidgetId {
    if let Some(page) = engine.widgets().get_mut(page) {
        page.set_layout(Box::new(FillLayout));
    }

    target.set_fonts(engine.fonts().families());
    engine.add_child_widget(
        page,
        PropertyGrid::new(target.source())
            .with_editor(TEXT_EDITOR, target.text_editor())
            .with_editor(NAME_EDITOR, target.name_editor()),
    )
}

/// Makes every edit committed in the grid one undo step that writes it to the resource file, and
/// a name that is refused say why in the status bar.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `grid` - The property grid.
pub fn connect(engine: &mut Engine<ChassisState>, grid: WidgetId) {
    engine.on_custom::<PropertyBindRequested, _>(
        move |state: &mut ChassisState, ui, _source, request| {
            if request.id == grid {
                bind_dialog::open(state, ui, &request.name);
            }
        },
    );
    engine.on_property_pick(grid, |state: &mut ChassisState, ui, _id, request| {
        if request.name == SAMPLE_GENERATE {
            generate_sample(state, ui);
        } else {
            icon_picker::open(state, ui, &request.name);
        }
    });
    engine.on_property_refused(grid, |state: &mut ChassisState, ui, _id, refused| {
        if refused.name == NAME
            && let Err(reason) =
                names::check_name(refused.text.trim(), &state.properties.snapshot().taken)
        {
            state.message = reason.to_string();
            app::refresh_status(ui.widgets(), state);
        }
    });
    engine.on_property_change(grid, |state: &mut ChassisState, ui, _id, change| {
        if change.name == NAME {
            if let PropertyValue::Text(name) = &change.new {
                names::rename(state, ui, state.properties.snapshot().object, name);
            }

            return;
        }

        if let Some(edit) = InspectorEdit::new(state, &change.name, &change.old, &change.new) {
            ui.push_command(edit, state);
            resource_commands::sync_history(state, ui);
        }
    });
}

/// Returns the property a grid row is stored as.
///
/// # Arguments
///
/// * `row` - The row's name.
///
/// # Returns
///
/// The sample-data property of [`SAMPLE_FILE`] and [`SAMPLE_SHIP`]; otherwise the row's own
/// name.
fn stored_name(row: &str) -> &str {
    match row {
        SAMPLE_FILE => sample_data::FILE_PROPERTY,
        SAMPLE_SHIP => sample_data::SHIP_PROPERTY,
        other => other,
    }
}

/// Returns whether changing a property changes the sample rows a widget shows.
///
/// # Arguments
///
/// * `property` - The stored property's name.
///
/// # Returns
///
/// `true` for the sample-data settings and a table's columns.
fn changes_rows(property: &str) -> bool {
    [
        sample_data::FILE_PROPERTY,
        sample_data::SHIP_PROPERTY,
        "columns",
    ]
    .contains(&property)
}

/// Writes a new file of fictional sample data for the inspected list or table and names it in
/// the object, as one undo step.  The file stays on disk when the step is undone.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn generate_sample(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let snap = state.properties.snapshot();
    let written = match (
        state.project.as_ref(),
        state
            .resources
            .as_ref()
            .and_then(|file| file.objects.get(snap.object as usize)),
    ) {
        (Some(project), Some(record)) if snap.sample.is_some() => {
            sample_data::write_generated(project.root(), &snap.name, record)
        }
        _ => return,
    };
    let file = match written {
        Ok(file) => file,
        Err(problem) => {
            state.message = problem;
            app::refresh_status(ui.widgets(), state);
            return;
        }
    };
    let old = snap.sample.map(|sample| sample.file).unwrap_or_default();

    if let Some(edit) = InspectorEdit::new(
        state,
        SAMPLE_FILE,
        &PropertyValue::Text(old),
        &PropertyValue::Text(file.clone()),
    ) {
        ui.push_command(edit, state);
        resource_commands::sync_history(state, ui);
        state.message = format!("Wrote {file}");
        app::refresh_status(ui.widgets(), state);
    }
}
