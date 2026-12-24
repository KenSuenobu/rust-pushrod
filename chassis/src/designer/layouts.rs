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

//! # Layout managers
//!
//! How the designer builds forms out of Pushrod's layout managers instead of fixed positions,
//! so a form adapts when its text grows or its window is resized.
//!
//! | Gesture | What it does |
//! |---|---|
//! | **Form ▸ Column Layout**, **Row Layout**, **Form Layout**, **No Layout** | Gives the selected container, or the form when nothing is selected, that layout, as one undo step |
//! | Drag **Column**, **Row**, or **Form** from the palette's Layouts section | Adds a layout: a panel that arranges what is dropped into it |
//! | Drag **Spacer** into a row or column | Adds a spring that takes the extra space, so the widgets after it move to the end |
//! | Drag a palette entry over a layout | An insertion bar shows where it goes; dropping inserts it there, with no position to set |
//! | Drop a field into a Form layout | Adds a row: a label (`Label:`) and the field, lined up with the rows above |
//! | Drag a widget inside a layout | Reorders it, or moves it to another layout; the bar shows where |
//! | Drag the form's edge | Re-runs the layouts live, as the running application does |
//!
//! * **Stored as properties.**  A container's layout is its object's layout property, and each
//!   child's settings inside it (stretch, alignment, margin) are its child layout property (see
//!   `docs/FORM_FORMAT.md`), so the inspector shows them and Pushrod's form loader builds the
//!   same layouts at run time.  New layouts start with [`LayoutKind::default_spec`]: a column
//!   keeps 8 pixels between its children and 12 inside its edges and stretches them across; a
//!   row keeps 8 between and centers them; a Form layout keeps 8 between rows and between the
//!   label column and the fields, right-aligns its labels, and puts them above their fields
//!   below 280 pixels.
//! * **Layouts are panels.**  A layout from the palette is a `pushrod.panel` object with a
//!   layout property, named after its kind (`Column1`); it draws nothing at run time.  The form
//!   and every group box, frame, and panel can have a layout ([`can_have_layout`]).
//! * **Form layout rows.**  A Form layout's rows come from its children in order, by the grid
//!   cell each child's layout property stores ([`pushrod::form::loader::form_role`]): a label
//!   followed by its field is a "Label: field" row.  Dropping a field adds both ([`form_slot`]);
//!   a check box or radio button carries its own text, so it gets a row of its own in the field
//!   column; a label, a layout, or a container spans the row.  [`sync_rows`] gives the Form
//!   layouts their rows again after every change, so a reorder or an undo shows at once.
//! * **Seen in the designer.**  A [`LayoutLayer`] beneath the form draws each layout's area as a
//!   dotted outline with a name tag (black while its container is selected), each spacer as a
//!   spring, and the insertion bar while something is dragged over a layout.  The form and
//!   its layouts are transparent, so it shows through.
//! * **One undo step each.**  Choosing a layout is a [`LayoutEdit`]; a drop into a layout is a
//!   [`FormEdit`] that inserts its widgets; a reorder is Pushrod's own restack.
//!
//! ```mermaid
//! flowchart LR
//!     menu[Form menu: Column, Row, Form, No Layout] --> edit[LayoutEdit]
//!     palette[Palette drag over a layout] --> bar[Insertion bar]
//!     bar -->|drop| insert[FormEdit: insert at the bar]
//!     drag[Drag inside a layout] --> restack[Pushrod restack]
//!     edit --> undo[Undo stack]
//!     insert --> undo
//!     restack --> undo
//!     undo --> file[Resource file: layout and child layout properties]
//!     file --> rows[sync_rows: Form layout rows]
//!     rows --> layer[LayoutLayer: outlines, tags, springs]
//! ```

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::design::DESIGN_FILTER;
use pushrod::engine::{Engine, Ui};
use pushrod::event::{EngineEvent, EngineEventKind, EventKind};
use pushrod::font::Font;
use pushrod::form::loader::{self, FIELD_CELL, FormRole, LABEL_CELL};
use pushrod::form::{
    ChildLayout, FormFile, FormHandle, FormValue, LayoutSpec, NO_OBJECT, ObjectRecord, Property,
    SymbolKind,
};
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::undo::Command as UndoCommand;
use pushrod::widget::{Widget, WidgetCore, WidgetId};

use crate::app::{self, ChassisState};
use crate::commands::Command;
use crate::designer::history::{FormEdit, Subtree};
use crate::designer::placement::{self, starting_properties, unique_name};
use crate::designer::selection::object_of;
use crate::designer::structure;
use crate::designer::surface::clear_layer;
use crate::editors::references::widget_name;
use crate::resource_commands;

/// The palette's type name for a Column layout.
pub const COLUMN_TYPE: &str = "chassis.layout.column";

/// The palette's type name for a Row layout.
pub const ROW_TYPE: &str = "chassis.layout.row";

/// The palette's type name for a Form layout.
pub const FORM_TYPE: &str = "chassis.layout.form";

/// The registered type of a spacer.
pub const SPACER_TYPE: &str = "pushrod.spacer";

/// The registered type a layout from the palette is stored as: a panel, which draws nothing.
pub const LAYOUT_PANEL: &str = "pushrod.panel";

/// The registered type of the label a Form layout row adds.
pub const LABEL_TYPE: &str = "pushrod.text";

/// The text of the label a Form layout row adds, as in the mockup.
pub const LABEL_TEXT: &str = "Label:";

/// The name a Form layout row's label is numbered from, such as `Label3`.
pub const LABEL_NAME: &str = "Label";

/// The size a layout from the palette starts with, in pixels: what it keeps while empty, or
/// placed outside a layout.
pub const LAYOUT_SIZE: Size = Size { w: 240, h: 96 };

/// The height of a spacer placed in a layout, in pixels; its width, its minimum, is `0`.
pub const SPACER_HEIGHT: u32 = 24;

/// The height of a layout's name tag, in pixels.
pub const TAG_H: u32 = 12;

/// The space on each side of a name tag's text, in pixels.
pub const TAG_PAD: u32 = 3;

/// The point size of a name tag's text.
pub const TAG_TEXT_SIZE: u16 = 9;

/// The thickness of the insertion bar, in pixels.
pub const BAR_THICKNESS: u32 = 2;

/// The length of the ticks across each end of the insertion bar, in pixels.
pub const BAR_CAP: u32 = 8;

/// The distance between two peaks of a spacer's spring, in pixels.
pub const SPRING_STEP: i32 = 12;

/// The ink of the insertion bar, a selected layout's tag, and the springs.
pub const INK: Color = Color::BLACK;

/// The paper of a tag whose container is not selected, and the text of a selected one's.
pub const PAPER: Color = Color::WHITE;

/// The dots of a layout's outline, and the border and text of a tag whose container is not
/// selected.
pub const OUTLINE_INK: Color = Color::RGB(110, 110, 110);

/// A layout manager the designer offers.  Grid, Stack, and Flow join them when Pushrod's form
/// files can store them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutKind {
    /// No layout: the children keep the positions they are given.
    None,
    /// Children top to bottom.
    Column,
    /// Children left to right.
    Row,
    /// Aligned "Label: field" rows.
    Form,
}

impl LayoutKind {
    /// The layouts the palette's Layouts section offers, in its order.
    pub const PLACEABLE: [LayoutKind; 3] = [LayoutKind::Column, LayoutKind::Row, LayoutKind::Form];

    /// Returns the layout kind's code in a form file (see `docs/FORM_FORMAT.md`).
    ///
    /// # Returns
    ///
    /// `0` none, `1` column, `2` row, or `3` form.
    pub fn code(self) -> u8 {
        match self {
            LayoutKind::None => 0,
            LayoutKind::Column => 1,
            LayoutKind::Row => 2,
            LayoutKind::Form => 3,
        }
    }

    /// Returns the layout kind a form file's code names.
    ///
    /// # Arguments
    ///
    /// * `code` - The code.
    ///
    /// # Returns
    ///
    /// The kind; `None` for a code the designer does not offer.
    pub fn from_code(code: u8) -> Option<LayoutKind> {
        match code {
            0 => Some(LayoutKind::None),
            1 => Some(LayoutKind::Column),
            2 => Some(LayoutKind::Row),
            3 => Some(LayoutKind::Form),
            _ => None,
        }
    }

    /// Returns the name the designer shows for the kind: on a layout's tag, in the palette, and
    /// in the breadcrumb.
    ///
    /// # Returns
    ///
    /// `Column`, `Row`, `Form`, or `None`.
    pub fn name(self) -> &'static str {
        match self {
            LayoutKind::None => "None",
            LayoutKind::Column => "Column",
            LayoutKind::Row => "Row",
            LayoutKind::Form => "Form",
        }
    }

    /// Returns the palette's type name for a layout of this kind.
    ///
    /// # Returns
    ///
    /// Such as [`COLUMN_TYPE`]; `None` for [`LayoutKind::None`].
    pub fn type_name(self) -> Option<&'static str> {
        match self {
            LayoutKind::None => None,
            LayoutKind::Column => Some(COLUMN_TYPE),
            LayoutKind::Row => Some(ROW_TYPE),
            LayoutKind::Form => Some(FORM_TYPE),
        }
    }

    /// Returns the layout a palette type name stands for.
    ///
    /// # Arguments
    ///
    /// * `type_name` - The palette's type name, such as [`COLUMN_TYPE`].
    ///
    /// # Returns
    ///
    /// The kind; `None` for any other type.
    pub fn of_type(type_name: &str) -> Option<LayoutKind> {
        Self::PLACEABLE
            .into_iter()
            .find(|kind| kind.type_name() == Some(type_name))
    }

    /// Returns the settings a new layout of this kind starts with, as in the mockups.
    ///
    /// # Returns
    ///
    /// A column: spacing 8, margins 12, children stretched across.  A row: spacing 8, no
    /// margins, children centered.  A Form layout: row spacing 8, no margins, column spacing 8,
    /// right-aligned labels, labels above fields below 280 pixels.  None: kind `0`.
    pub fn default_spec(self) -> LayoutSpec {
        let params = match self {
            LayoutKind::None => Vec::new(),
            LayoutKind::Column => vec![8, 12, 3],
            LayoutKind::Row => vec![8, 0, 1],
            LayoutKind::Form => vec![8, 0, 8, 2, 280],
        };

        LayoutSpec::new(self.code(), params)
    }

    /// Returns the command that gives a container this layout.
    ///
    /// # Returns
    ///
    /// The **Form** menu's command.
    pub fn command(self) -> Command {
        match self {
            LayoutKind::None => Command::LayoutNone,
            LayoutKind::Column => Command::LayoutColumn,
            LayoutKind::Row => Command::LayoutRow,
            LayoutKind::Form => Command::LayoutForm,
        }
    }

    /// Returns the layout a **Form** menu command gives.
    ///
    /// # Arguments
    ///
    /// * `command` - The command.
    ///
    /// # Returns
    ///
    /// The kind; `None` for any other command.
    pub fn of_command(command: Command) -> Option<LayoutKind> {
        [
            LayoutKind::None,
            LayoutKind::Column,
            LayoutKind::Row,
            LayoutKind::Form,
        ]
        .into_iter()
        .find(|kind| kind.command() == command)
    }
}

/// What the designer remembers about layouts between events.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LayoutState {
    /// The insertion bar shown while something is dragged over a layout, in window
    /// coordinates; `None` while there is none.
    pub bar: Option<Rect>,
    /// `true` while the form's own layout is selected (through the breadcrumb or Escape), rather
    /// than the form; only while the form is the selection.
    pub root_layout: bool,
}

/// Returns the layout an object stores.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `number` - The object.
///
/// # Returns
///
/// The stored layout; `None` when it has none.
pub fn spec_of(file: &FormFile, number: u32) -> Option<&LayoutSpec> {
    file.objects
        .get(number as usize)
        .and_then(loader::stored_spec)
}

/// Returns the kind of layout an object stores.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `number` - The object.
///
/// # Returns
///
/// The kind; [`LayoutKind::None`] when it has no layout, or one the designer does not know.
pub fn kind_of(file: &FormFile, number: u32) -> LayoutKind {
    spec_of(file, number)
        .and_then(|spec| LayoutKind::from_code(spec.kind))
        .unwrap_or(LayoutKind::None)
}

/// Returns a layout's spacing and margin, its first two parameters.
///
/// # Arguments
///
/// * `spec` - The layout.
///
/// # Returns
///
/// The spacing and margin in pixels; `0` when absent or negative.
pub fn spacing_and_margin(spec: &LayoutSpec) -> (u32, u32) {
    let at = |index: usize| {
        spec.params
            .get(index)
            .and_then(|&value| u32::try_from(value).ok())
            .unwrap_or(0)
    };

    (at(0), at(1))
}

/// Replaces an object's layout property.
///
/// # Arguments
///
/// * `record` - The object.
/// * `spec` - The layout; `None`, or kind `0`, removes it.
pub fn set_spec(record: &mut ObjectRecord, spec: Option<LayoutSpec>) {
    record
        .properties
        .retain(|property| !matches!(property, Property::Layout(_)));

    if let Some(spec) = spec.filter(|spec| spec.kind != 0) {
        record.properties.push(Property::Layout(spec));
    }
}

/// Returns an object's settings inside its container's layout.
///
/// # Arguments
///
/// * `record` - The object.
///
/// # Returns
///
/// Its child layout property; `None` when it has none.
pub fn child_layout_of(record: &ObjectRecord) -> Option<&ChildLayout> {
    record
        .properties
        .iter()
        .find_map(|property| match property {
            Property::ChildLayout(child) => Some(child),
            _ => None,
        })
}

/// Replaces an object's settings inside its container's layout.
///
/// # Arguments
///
/// * `record` - The object.
/// * `child` - Its child layout property.
pub fn set_child_layout(record: &mut ObjectRecord, child: ChildLayout) {
    record
        .properties
        .retain(|property| !matches!(property, Property::ChildLayout(_)));
    record.properties.push(Property::ChildLayout(child));
}

/// Returns a child layout property.
///
/// # Arguments
///
/// * `stretch` - Its share of the spare space.
/// * `vertical` - Its vertical alignment code (`0` start, `1` center, `2` end, `3` fill).
/// * `cell` - Its grid cell: [`LABEL_CELL`] or [`FIELD_CELL`] in a Form layout, or zeros.
///
/// # Returns
///
/// The property, aligned to the start horizontally, with no margins.
pub fn child_settings(stretch: u16, vertical: u8, cell: [u16; 4]) -> ChildLayout {
    let mut child = ChildLayout::default();

    child.stretch = stretch;
    child.vertical = vertical;
    child.cell = cell;
    child
}

/// Returns whether an object can have a layout: the form's root, and every group box, frame,
/// and panel.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `form` - The open form.
/// * `number` - The object.
///
/// # Returns
///
/// `true` if a layout may be chosen for it.
pub fn can_have_layout(file: &FormFile, form: &FormHandle, number: u32) -> bool {
    let is_root = object_of(file, form, form.root()) == Some(number);

    is_root
        || file
            .objects
            .get(number as usize)
            .is_some_and(|record| structure::is_container_type(&record.type_name))
}

/// Which row a widget dropped into a Form layout gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormSlot {
    /// A new label and the widget, as a "Label: field" row.
    Pair,
    /// The widget alone, in the field column: it carries its own text.
    Field,
    /// The widget alone, across the row.
    Full,
}

/// Returns which row a widget of a type dropped into a Form layout gets.
///
/// # Arguments
///
/// * `type_name` - The registered type name, or a palette layout type.
///
/// # Returns
///
/// [`FormSlot::Field`] for a check box or radio button; [`FormSlot::Full`] for a label,
/// separator, button, spacer, validation summary, image, container, or layout; and
/// [`FormSlot::Pair`] for the rest, which are fields that need a label.
pub fn form_slot(type_name: &str) -> FormSlot {
    const FIELD: [&str; 2] = ["pushrod.check_box", "pushrod.radio_button"];
    const FULL: [&str; 12] = [
        "pushrod.text",
        "pushrod.boxed_label",
        "pushrod.separator",
        "pushrod.button",
        "pushrod.image_button",
        "pushrod.link_label",
        "pushrod.glyph_button",
        "pushrod.image",
        "pushrod.icon",
        "pushrod.validation_summary",
        "pushrod.tab_view",
        SPACER_TYPE,
    ];

    if FIELD.contains(&type_name) {
        FormSlot::Field
    } else if FULL.contains(&type_name)
        || structure::is_container_type(type_name)
        || LayoutKind::of_type(type_name).is_some()
    {
        FormSlot::Full
    } else {
        FormSlot::Pair
    }
}

/// Returns a widget's rectangle in window coordinates.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The widget.
///
/// # Returns
///
/// The rectangle; empty when the widget is gone.
pub fn window_rect(cache: &WidgetCache, id: WidgetId) -> Rect {
    let origin = cache.absolute_origin(id);
    let extent = cache.get(id).map_or(size(0, 0), |w| w.get_size());

    Rect::new(origin.x, origin.y, extent.w, extent.h)
}

/// Returns the first column right of a rectangle.
///
/// # Arguments
///
/// * `rect` - The rectangle.
///
/// # Returns
///
/// Its left edge plus its width.
fn right(rect: Rect) -> i32 {
    rect.x + rect.w as i32
}

/// Returns the first row below a rectangle.
///
/// # Arguments
///
/// * `rect` - The rectangle.
///
/// # Returns
///
/// Its top edge plus its height.
fn bottom(rect: Rect) -> i32 {
    rect.y + rect.h as i32
}

/// Returns a rectangle made smaller on every side.
///
/// # Arguments
///
/// * `rect` - The rectangle.
/// * `by` - How far in, in pixels.
///
/// # Returns
///
/// The smaller rectangle; never less than empty.
fn inset(rect: Rect, by: u32) -> Rect {
    Rect::new(
        rect.x + by as i32,
        rect.y + by as i32,
        rect.w.saturating_sub(2 * by),
        rect.h.saturating_sub(2 * by),
    )
}

/// Returns a layout's children that are on the surface, in order, leaving one out.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `form` - The open form.
/// * `object` - The layout's object.
/// * `skip` - A widget to leave out, such as the one being dragged.
///
/// # Returns
///
/// Each child's object and widget.
fn children(
    file: &FormFile,
    form: &FormHandle,
    object: u32,
    skip: Option<WidgetId>,
) -> Vec<(u32, WidgetId)> {
    file.children(object)
        .into_iter()
        .filter_map(|number| Some((number, form.id(number)?)))
        .filter(|&(_, id)| Some(id) != skip)
        .collect()
}

/// Works out where among a layout's children something dropped at a point goes: before the
/// first child whose center lies past the pointer, along a row's width or down a column or
/// Form layout.  Kept with its label, a Form layout's field is never separated from it.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `file` - The resource file.
/// * `form` - The open form.
/// * `object` - The layout's object.
/// * `pointer` - The point, in window coordinates.
/// * `skip` - A widget to leave out, such as the one being dragged; Pushrod places a dragged
///   widget by its own rule, which does not keep rows together, so rows are kept together only
///   when nothing is skipped.
///
/// # Returns
///
/// The position among the children (those left after `skip`).
pub fn insertion_index(
    cache: &WidgetCache,
    file: &FormFile,
    form: &FormHandle,
    object: u32,
    pointer: Point,
    skip: Option<WidgetId>,
) -> usize {
    let kind = kind_of(file, object);
    let across = kind == LayoutKind::Row;
    let list = children(file, form, object, skip);

    for (at, &(number, id)) in list.iter().enumerate() {
        let joined = skip.is_none()
            && kind == LayoutKind::Form
            && at > 0
            && loader::form_role(file, number) == FormRole::Field
            && loader::form_role(file, list[at - 1].0) == FormRole::Label;

        if joined {
            continue;
        }

        let bounds = window_rect(cache, id);
        let before = if across {
            pointer.x < bounds.x + (bounds.w / 2) as i32
        } else {
            pointer.y < bounds.y + (bounds.h / 2) as i32
        };

        if before {
            return at;
        }
    }

    list.len()
}

/// Returns the insertion bar for a place among a layout's children: a line across the layout,
/// halfway between the children on either side (or at the edge inside its margin), vertical
/// in a row.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `file` - The resource file.
/// * `form` - The open form.
/// * `object` - The layout's object.
/// * `index` - The place, as [`insertion_index`] returns it.
/// * `skip` - The widget left out when the place was worked out.
///
/// # Returns
///
/// The bar, in window coordinates; `None` when the layout is not on the surface.
pub fn insertion_bar(
    cache: &WidgetCache,
    file: &FormFile,
    form: &FormHandle,
    object: u32,
    index: usize,
    skip: Option<WidgetId>,
) -> Option<Rect> {
    let container = form.id(object)?;
    let spec = spec_of(file, object)?;
    let (spacing, margin) = spacing_and_margin(spec);
    let area = inset(window_rect(cache, container), margin);
    let list = children(file, form, object, skip);
    let half = (spacing / 2) as i32;
    let thick = BAR_THICKNESS as i32;
    let bounds = |at: usize| window_rect(cache, list[at].1);

    if kind_of(file, object) == LayoutKind::Row {
        let x = match index {
            at if at < list.len() => bounds(at).x - half,
            _ if !list.is_empty() => right(bounds(list.len() - 1)) + half,
            _ => area.x,
        };
        let x = x.clamp(area.x, (right(area) - thick).max(area.x));

        Some(Rect::new(x, area.y, BAR_THICKNESS, area.h))
    } else {
        let y = match index {
            at if at < list.len() => bounds(at).y - half,
            _ if !list.is_empty() => bottom(bounds(list.len() - 1)) + half,
            _ => area.y,
        };
        let y = y.clamp(area.y, (bottom(area) - thick).max(area.y));

        Some(Rect::new(area.x, y, area.w, BAR_THICKNESS))
    }
}

/// Where something dropped at a point would go: a layout, a place among its children, and the
/// bar that shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutDrop {
    /// The layout's widget.
    pub container: WidgetId,
    /// The layout's object.
    pub object: u32,
    /// Its kind.
    pub kind: LayoutKind,
    /// The place among its children.
    pub index: usize,
    /// The insertion bar, in window coordinates.
    pub bar: Rect,
}

/// Works out whether something dropped at a point goes into a layout, and where.
///
/// # Arguments
///
/// * `cache` - The widget cache, in design mode.
/// * `state` - The application state: the resource file and the open form.
/// * `position` - The pointer, in window coordinates.
/// * `skip` - The widget being dragged, which is looked through; `None` for a palette drag.
///
/// # Returns
///
/// The drop; `None` when the container under the pointer has no layout, or nothing is there.
pub fn layout_drop(
    cache: &WidgetCache,
    state: &ChassisState,
    position: Point,
    skip: Option<WidgetId>,
) -> Option<LayoutDrop> {
    let file = state.resources.as_ref()?;
    let form = state.designer.form()?;
    let mut container = placement::drop_container(cache, position)?;

    // Dragging a widget over itself, or over a widget inside it, keeps it in its container.
    if let Some(dragged) = skip {
        let mut at = container;

        loop {
            if at == dragged {
                container = cache.get(dragged)?.get_parent();
                break;
            }

            let parent = cache.get(at)?.get_parent();

            if parent == at || at == form.root() {
                break;
            }

            at = parent;
        }
    }

    let object = object_of(file, form, container)?;
    let kind = kind_of(file, object);

    if kind == LayoutKind::None {
        return None;
    }

    let index = insertion_index(cache, file, form, object, position, skip);
    let bar = insertion_bar(cache, file, form, object, index, skip)?;

    Some(LayoutDrop {
        container,
        object,
        kind,
        index,
        bar,
    })
}

/// Returns the message the status bar shows while something is dragged over a layout.
///
/// # Arguments
///
/// * `verb` - `Dragging` or `Placing`.
/// * `display` - The palette name of what is dragged, such as `Text Field`.
/// * `drop` - Where it would go.
///
/// # Returns
///
/// Such as `Dragging Text Field into Form: drops insert at the bar; no x/y to set`.
pub fn drop_message(verb: &str, display: &str, drop: &LayoutDrop) -> String {
    format!(
        "{verb} {display} into {}: drops insert at the bar; no x/y to set",
        drop.kind.name()
    )
}

/// Moves an object to a place among its parent's children in the resource file.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `parent` - The parent's object.
/// * `number` - The child's object, which must be a child of `parent`.
/// * `index` - Its new place; past the end puts it last.
pub fn move_child(file: &mut FormFile, parent: u32, number: u32, index: usize) {
    let mut list = file.children(parent);

    list.retain(|&child| child != number);
    list.insert(index.min(list.len()), number);

    let mut next = NO_OBJECT;

    for &child in list.iter().rev() {
        let record = &mut file.objects[child as usize];

        record.parent = parent;
        record.next_sibling = next;
        next = child;
    }

    file.objects[parent as usize].first_child = next;
}

/// Returns the object a palette type adds, and the name it is numbered from.
///
/// # Arguments
///
/// * `type_name` - The registered type name, or a palette layout type.
/// * `display` - The palette's name for it, such as `Text Field`.
/// * `in_layout` - `true` when it goes into a layout, which sizes it.
///
/// # Returns
///
/// The object, with no links, and its base name; `None` when the type cannot be built.
pub fn new_record(
    type_name: &str,
    display: &str,
    in_layout: bool,
) -> Option<(ObjectRecord, String)> {
    if let Some(kind) = LayoutKind::of_type(type_name) {
        let mut record = ObjectRecord::new(LAYOUT_PANEL);

        record.width = LAYOUT_SIZE.w;
        record.height = LAYOUT_SIZE.h;
        set_spec(&mut record, Some(kind.default_spec()));
        return Some((record, kind.name().to_string()));
    }

    let (properties, extent) = starting_properties(&app::registry(), type_name, display).ok()?;
    let mut record = ObjectRecord::new(type_name);

    record.width = extent.w;
    record.height = extent.h;
    record.properties = properties
        .into_iter()
        .map(|(name, value)| Property::named(&name, FormValue::Text(value)))
        .collect();

    if type_name == SPACER_TYPE && in_layout {
        record.width = 0;
        record.height = SPACER_HEIGHT;
    }

    Some((record, display.to_string()))
}

/// Builds the undoable drop of a palette type into a layout: its object (and, for a field in a
/// Form layout, a label before it), inserted at the bar, each with its settings in the layout,
/// and each with a unique name.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state: the resource file, the open form, and the parking.
/// * `type_name` - The registered type name, or a palette layout type.
/// * `display` - The palette's name for it.
/// * `drop` - Where it goes.
///
/// # Returns
///
/// The command to push; `None` when no form is open or the type cannot be built.
pub fn drop_edit(
    cache: &WidgetCache,
    state: &ChassisState,
    type_name: &str,
    display: &str,
    drop: &LayoutDrop,
) -> Option<FormEdit> {
    let mut after = state.resources.clone()?;
    let (record, base) = new_record(type_name, display, true)?;
    let slot = match drop.kind {
        LayoutKind::Form => form_slot(type_name),
        _ => FormSlot::Full,
    };
    let spacer = type_name == SPACER_TYPE;
    let mut parts: Vec<(ObjectRecord, String, [u16; 4])> = Vec::new();

    if slot == FormSlot::Pair {
        let mut label = ObjectRecord::new(LABEL_TYPE);
        let (_, extent) = starting_properties(&app::registry(), LABEL_TYPE, LABEL_TEXT).ok()?;

        label.width = extent.w;
        label.height = extent.h;
        label
            .properties
            .push(Property::named("text", FormValue::Text(LABEL_TEXT.into())));
        parts.push((label, LABEL_NAME.to_string(), LABEL_CELL));
    }

    let cell = match slot {
        FormSlot::Pair | FormSlot::Field => FIELD_CELL,
        FormSlot::Full => [0; 4],
    };

    parts.push((record, base, cell));

    // The cache's place for the first new widget: before the widget now at the file's place.
    let siblings = children(&after, state.designer.form()?, drop.object, None);
    let stacking = siblings
        .get(drop.index)
        .and_then(|&(_, id)| cache.stacking_index(id))
        .unwrap_or_else(|| cache.children_of(drop.container).len());
    let mut added = Vec::new();
    let mut names = Vec::new();

    for (offset, (mut record, base, cell)) in parts.into_iter().enumerate() {
        // A spacer takes the spare space; the others keep their size.
        let stretch = u16::from(spacer);
        // A spacer sits in the middle of its row, as in the mockup.
        let vertical = if spacer { 1 } else { 0 };

        set_child_layout(&mut record, child_settings(stretch, vertical, cell));

        let number = after.add_object(Some(drop.object), record);
        let name = unique_name(&after, &base);

        after.add_symbol(SymbolKind::Id, number, &name);
        move_child(&mut after, drop.object, number, drop.index + offset);
        added.push(Subtree::new(
            drop.object,
            Some(stacking + offset),
            vec![(number, Some(name.clone()))],
        ));
        names.push(name);
    }

    FormEdit::insert(state, format!("Add {}", names.join(" and ")), after, added)
}

/// Gives every Form layout of the open form its rows again, from the resource file: each
/// label with the field after it, and the others on rows of their own (see the module
/// documentation).  The other layouts need nothing: Pushrod keeps them up to date.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `file` - The resource file.
/// * `form` - The open form.
///
/// # Returns
///
/// How many Form layouts were given their rows.
pub fn sync_rows(cache: &mut WidgetCache, file: &FormFile, form: &FormHandle) -> usize {
    let mut count = 0;

    for number in form_objects(file, form) {
        if kind_of(file, number) != LayoutKind::Form {
            continue;
        }

        let layout = loader::object_layout(file, number, &|n| form.id(n));

        if let (Ok(Some(layout)), Some(widget)) =
            (layout, form.id(number).and_then(|id| cache.get_mut(id)))
        {
            widget.set_layout(layout);
            count += 1;
        }
    }

    count
}

/// Returns every object of the open form, parents before children.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `form` - The open form.
///
/// # Returns
///
/// The object numbers, the root first; empty when the form is not in the file.
pub fn form_objects(file: &FormFile, form: &FormHandle) -> Vec<u32> {
    let Some(root) = file.form(form.name()).map(|entry| entry.root) else {
        return Vec::new();
    };
    let mut order = Vec::new();
    let mut stack = vec![root];

    while let Some(number) = stack.pop() {
        order.push(number);
        stack.extend(file.children(number).into_iter().rev());
    }

    order
}

/// Gives one object's widget the layout the resource file stores for it, or takes its layout
/// away when the file stores none.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `file` - The resource file.
/// * `form` - The open form.
/// * `number` - The object.
///
/// # Returns
///
/// `true` if the widget's layout was set or taken away.
pub fn apply_layout(
    cache: &mut WidgetCache,
    file: &FormFile,
    form: &FormHandle,
    number: u32,
) -> bool {
    let layout = loader::object_layout(file, number, &|n| form.id(n));
    let Some(widget) = form.id(number).and_then(|id| cache.get_mut(id)) else {
        return false;
    };

    match layout {
        Ok(Some(layout)) => {
            widget.set_layout(layout);
            true
        }
        Ok(None) if widget.has_layout() => {
            widget.remove_layout();
            true
        }
        _ => false,
    }
}

/// The undoable choice of a container's layout, from the **Form** menu.
///
/// It keeps the resource file before and after the change; applying it installs one and gives
/// the container the layout it stores.  Taking a layout away writes where the layout had put
/// each child into the file, so the children stay there, at run time too.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutEdit {
    /// What the change was, such as `Column Layout on ContactDialog`.
    pub description: String,
    /// The resource file before the change.
    pub before: FormFile,
    /// The resource file after the change.
    pub after: FormFile,
    /// The container's object.
    pub object: u32,
}

impl LayoutEdit {
    /// Describes giving a container a layout, without doing it.  The container is the one
    /// selected widget, or the form when nothing is selected; it must be able to have a layout
    /// ([`can_have_layout`]).
    ///
    /// # Arguments
    ///
    /// * `cache` - The widget cache.
    /// * `state` - The application state: the resource file and the open form.
    /// * `kind` - The layout.
    ///
    /// # Returns
    ///
    /// The command to push; `None` when no form is open, the selection is not one container,
    /// or the container already has that kind of layout.
    pub fn new(cache: &WidgetCache, state: &ChassisState, kind: LayoutKind) -> Option<Self> {
        let form = state.designer.form()?;
        let target = match cache.design_selection() {
            [] => form.root(),
            [one] => *one,
            _ => return None,
        };
        let object = object_of(state.resources.as_ref()?, form, target)?;

        Self::for_object(cache, state, object, kind)
    }

    /// Describes giving one container a layout, without doing it, whatever is selected.
    ///
    /// # Arguments
    ///
    /// * `cache` - The widget cache, for where the children are now.
    /// * `state` - The application state: the resource file and the open form.
    /// * `object` - The container's object, or the form's root.
    /// * `kind` - The layout.
    ///
    /// # Returns
    ///
    /// The command to push; `None` when no form is open, the object cannot have a layout
    /// ([`can_have_layout`]), or it already has that kind of layout.
    pub(crate) fn for_object(
        cache: &WidgetCache,
        state: &ChassisState,
        object: u32,
        kind: LayoutKind,
    ) -> Option<Self> {
        let before = state.resources.clone()?;
        let form = state.designer.form()?;

        if !can_have_layout(&before, form, object) || kind_of(&before, object) == kind {
            return None;
        }

        let mut after = before.clone();

        set_spec(
            &mut after.objects[object as usize],
            Some(kind.default_spec()),
        );

        // Without a layout, the children stay where the layout put them.
        if kind == LayoutKind::None {
            for (number, id) in children(&before, form, object, None) {
                if let Some(widget) = cache.get(id) {
                    let (origin, extent) = (widget.get_origin(), widget.get_size());
                    let record = &mut after.objects[number as usize];

                    record.x = origin.x;
                    record.y = origin.y;
                    record.width = extent.w;
                    record.height = extent.h;
                }
            }
        }

        let label = match kind {
            LayoutKind::None => "No Layout".to_string(),
            kind => format!("{} Layout", kind.name()),
        };

        Some(Self {
            description: format!("{label} on {}", widget_name(&before, object)),
            before,
            after,
            object,
        })
    }

    /// Installs one side of the change: its resource file, and the container's layout.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    /// * `forward` - `true` to make the change, `false` to take it back.
    fn switch(&self, state: &mut ChassisState, ui: &mut Ui<ChassisState>, forward: bool) {
        let file = if forward { &self.after } else { &self.before };

        state.resources = Some(file.clone());

        if let Some(form) = state.designer.form() {
            apply_layout(ui.widgets(), file, form, self.object);
        }

        placement::finish(state, ui);
    }
}

impl UndoCommand<ChassisState> for LayoutEdit {
    /// Returns what the change was.
    ///
    /// # Returns
    ///
    /// The description, such as `Column Layout on ContactDialog`.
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

/// One thing the [`LayoutLayer`] draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mark {
    /// A layout's area: a dotted outline, with a tag naming its kind above its upper left-hand
    /// corner.
    Outline {
        /// The area inside the layout's margin.
        bounds: Rect,
        /// The tag's text, such as `Column`.
        tag: String,
        /// `true` while the layout's container is selected: the tag is drawn black.
        selected: bool,
    },
    /// A spacer, drawn as a spring across it.
    Spring(Rect),
    /// The insertion bar.
    Bar(Rect),
}

impl Mark {
    /// Returns the mark moved by an offset.
    ///
    /// # Arguments
    ///
    /// * `(dx, dy)` - How far to move it, in pixels.
    ///
    /// # Returns
    ///
    /// The moved mark.
    fn moved(self, (dx, dy): (i32, i32)) -> Self {
        let shift = |r: Rect| Rect::new(r.x + dx, r.y + dy, r.w, r.h);

        match self {
            Mark::Outline {
                bounds,
                tag,
                selected,
            } => Mark::Outline {
                bounds: shift(bounds),
                tag,
                selected,
            },
            Mark::Spring(r) => Mark::Spring(shift(r)),
            Mark::Bar(r) => Mark::Bar(shift(r)),
        }
    }
}

/// Works out what the [`LayoutLayer`] draws for the open form: an outline and tag for the form's
/// layout and every layout inside it, and a spring for every spacer.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `file` - The resource file.
/// * `form` - The open form.
/// * `root_layout` - `true` while the form's own layout is selected.
///
/// # Returns
///
/// The marks, in window coordinates, parents first.
pub fn marks(
    cache: &WidgetCache,
    file: &FormFile,
    form: &FormHandle,
    root_layout: bool,
) -> Vec<Mark> {
    let selection = cache.design_selection();
    let mut marks = Vec::new();

    for number in form_objects(file, form) {
        let Some(id) = form.id(number) else {
            continue;
        };

        if cache.visible_rect(id).is_none() {
            continue;
        }

        let kind = kind_of(file, number);

        if kind != LayoutKind::None
            && let Some(spec) = spec_of(file, number)
        {
            let (_, margin) = spacing_and_margin(spec);
            let selected = if id == form.root() {
                root_layout || selection == [id]
            } else {
                selection.contains(&id)
            };

            marks.push(Mark::Outline {
                bounds: inset(window_rect(cache, id), margin),
                tag: kind.name().to_string(),
                selected,
            });
        }

        if file.objects[number as usize].type_name == SPACER_TYPE {
            marks.push(Mark::Spring(window_rect(cache, id)));
        }
    }

    marks
}

/// The layer beneath the form that shows its layouts: each layout's dotted outline and name
/// tag, each spacer's spring, and the insertion bar.  The form and its layouts draw no
/// background, so it shows through them; the widgets cover it.  It takes no clicks, since the
/// form is over it.
#[derive(Debug)]
pub struct LayoutLayer {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// What to draw, relative to the layer.
    marks: Vec<Mark>,
}

impl LayoutLayer {
    /// Creates an empty layer.
    ///
    /// # Returns
    ///
    /// The layer.
    pub fn new() -> Self {
        Self {
            core: WidgetCore::new(point(0, 0), size(0, 0)),
            marks: Vec::new(),
        }
    }

    /// Returns what the layer draws.
    ///
    /// # Returns
    ///
    /// The marks, relative to the layer.
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    /// Changes what the layer draws, and repaints it if that changed.
    ///
    /// # Arguments
    ///
    /// * `marks` - The marks, relative to the layer.
    pub fn set_marks(&mut self, marks: Vec<Mark>) {
        if self.marks != marks {
            self.marks = marks;
            self.set_invalidated(true);
        }
    }
}

impl Default for LayoutLayer {
    /// Creates an empty layer.
    ///
    /// # Returns
    ///
    /// The layer.
    fn default() -> Self {
        Self::new()
    }
}

/// Draws a dotted rectangle: every other pixel of its edges.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `bounds` - The rectangle.
/// * `color` - The dots' color.
fn dotted(p: &mut dyn Painter, bounds: Rect, color: Color) {
    if bounds.w == 0 || bounds.h == 0 {
        return;
    }

    let (last_x, last_y) = (right(bounds) - 1, bottom(bounds) - 1);

    for x in (bounds.x..=last_x).step_by(2) {
        p.fill_rect(Rect::new(x, bounds.y, 1, 1), color);
        p.fill_rect(Rect::new(x, last_y, 1, 1), color);
    }

    for y in (bounds.y..=last_y).step_by(2) {
        p.fill_rect(Rect::new(bounds.x, y, 1, 1), color);
        p.fill_rect(Rect::new(last_x, y, 1, 1), color);
    }
}

/// Draws a layout's name tag above the upper left-hand corner of its area: black with white
/// text while its container is selected, white with a gray border and text otherwise.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `corner` - The area's upper left-hand corner.
/// * `tag` - The text.
/// * `selected` - Whether the container is selected.
fn tag(p: &mut dyn Painter, corner: Point, tag: &str, selected: bool) {
    let (paper, ink) = if selected {
        (INK, PAPER)
    } else {
        (PAPER, OUTLINE_INK)
    };
    let style = TextStyle::new(
        Font::default().with_size(TAG_TEXT_SIZE),
        ink,
        TextJustify::Center,
    );
    let width = p.text_width(&style, tag) + 2 * TAG_PAD;
    let line = p.line_height(&style).min(TAG_H);
    let bounds = Rect::new(corner.x, corner.y - TAG_H as i32, width, TAG_H);

    p.fill_rect(bounds, if selected { INK } else { OUTLINE_INK });
    p.fill_rect(
        Rect::new(bounds.x + 1, bounds.y + 1, width - 2, TAG_H - 2),
        paper,
    );
    paint::text(
        p,
        Rect::new(
            bounds.x,
            bounds.y + ((TAG_H - line) / 2) as i32,
            width,
            line,
        ),
        &style,
        ink,
        tag,
        Truncate::None,
    );
}

/// Draws a spacer's spring: a zigzag across the middle of it.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `bounds` - The spacer.
fn spring(p: &mut dyn Painter, bounds: Rect) {
    if bounds.w < 4 {
        return;
    }

    let middle = bounds.y + (bounds.h / 2) as i32;
    let reach = ((bounds.h / 2) as i32 - 2).clamp(1, 6);
    let half = SPRING_STEP / 2;
    let end = right(bounds) - 2;
    let mut from = point(bounds.x + 2, middle);
    let mut up = true;

    while from.x < end {
        let x = (from.x + half).min(end);
        let to = point(x, if up { middle - reach } else { middle + reach });

        p.line(from, to, INK);
        from = to;
        up = !up;
    }
}

/// Draws the insertion bar: a thick line, with a tick across each end.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `bar` - The bar.
fn bar(p: &mut dyn Painter, bar: Rect) {
    p.fill_rect(bar, INK);

    let cap = BAR_CAP as i32;

    if bar.w >= bar.h {
        let y = bar.y + (bar.h / 2) as i32 - cap / 2;

        p.fill_rect(Rect::new(bar.x, y, 2, BAR_CAP), INK);
        p.fill_rect(Rect::new(right(bar) - 2, y, 2, BAR_CAP), INK);
    } else {
        let x = bar.x + (bar.w / 2) as i32 - cap / 2;

        p.fill_rect(Rect::new(x, bar.y, BAR_CAP, 2), INK);
        p.fill_rect(Rect::new(x, bottom(bar) - 2, BAR_CAP, 2), INK);
    }
}

impl Widget for LayoutLayer {
    /// Returns the layer's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the layer's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the marks: outlines and tags, springs, then the bar over them.  Flat, as Pushrod
    /// draws everything: no shadow, gradient, or rounding.  Nothing else is drawn, so what is
    /// beneath shows through.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the layer.
    fn paint(&self, p: &mut dyn Painter) {
        clear_layer(p);

        for mark in &self.marks {
            match mark {
                Mark::Outline {
                    bounds,
                    tag: text,
                    selected,
                } => {
                    dotted(p, *bounds, OUTLINE_INK);
                    tag(p, point(bounds.x, bounds.y), text, *selected);
                }
                Mark::Spring(bounds) => spring(p, *bounds),
                Mark::Bar(rect) => bar(p, *rect),
            }
        }
    }
}

/// Makes the [`LayoutLayer`] cover the surface's content, beneath the form, and show the open
/// form's layouts, spacers, and insertion bar; it shows nothing while no form is open.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
pub fn show_marks(cache: &mut WidgetCache, state: &ChassisState) {
    let ids = state.ids.surface;
    let mut found = match (state.resources.as_ref(), state.designer.form()) {
        (Some(file), Some(form)) => marks(cache, file, form, state.layouts.root_layout),
        _ => Vec::new(),
    };

    if let Some(rect) = state
        .layouts
        .bar
        .filter(|_| state.designer.form().is_some())
    {
        found.push(Mark::Bar(rect));
    }

    let extent = cache.get(ids.content).map_or(size(0, 0), |c| c.get_size());
    let base = cache.absolute_origin(ids.content);
    let found: Vec<Mark> = found
        .into_iter()
        .map(|mark| mark.moved((-base.x, -base.y)))
        .collect();

    if let Some(layer) = cache.get_as_mut::<LayoutLayer>(ids.layouts) {
        if layer.get_origin() != point(0, 0) {
            layer.set_origin(point(0, 0));
        }

        if layer.get_size() != extent {
            layer.set_size(extent);
        }

        layer.set_marks(found);
    }
}

/// Shows or hides the insertion bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `bar` - The bar, in window coordinates; `None` to hide it.
pub fn set_bar(state: &mut ChassisState, cache: &mut WidgetCache, bar: Option<Rect>) {
    if state.layouts.bar != bar {
        state.layouts.bar = bar;
        show_marks(cache, state);
    }
}

/// Brings the layouts up to date after a change to the form: the Form layouts' rows, and what
/// the layer shows.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
pub fn refresh(state: &ChassisState, cache: &mut WidgetCache) {
    if let (Some(file), Some(form)) = (state.resources.as_ref(), state.designer.form()) {
        sync_rows(cache, file, form);
    }

    show_marks(cache, state);
    super::overlay::show(cache, state);
}

/// Returns whether this module runs a command: one of the **Form** menu's layouts.
///
/// # Arguments
///
/// * `command` - The command.
///
/// # Returns
///
/// `true` for No Layout, Column Layout, Row Layout, and Form Layout.
pub fn handles(command: Command) -> bool {
    LayoutKind::of_command(command).is_some()
}

/// Gives the selected container, or the form when nothing is selected, the layout a **Form**
/// menu command names, as one undo step.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `command` - The command.
///
/// # Returns
///
/// `true` if the layout changed.
pub fn run(state: &mut ChassisState, ui: &mut Ui<ChassisState>, command: Command) -> bool {
    state.last_command = Some(command);

    let Some(kind) = LayoutKind::of_command(command) else {
        return false;
    };
    let Some(edit) = LayoutEdit::new(ui.widgets(), state, kind) else {
        return false;
    };

    ui.push_command(edit, state);
    resource_commands::sync_history(state, ui);
    true
}

/// Shows the insertion bar while a widget on the form is dragged over a layout, where Pushrod
/// will put it among the layout's children.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
fn follow_drag(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let cache = ui.widgets();
    let dragged = match (cache.design_drag_outline(), cache.design_selection()) {
        (Some(_), [one]) => Some(*one),
        _ => None,
    };
    let bar = dragged
        .zip(cache.pointer_position())
        .and_then(|(id, pointer)| layout_drop(cache, state, pointer, Some(id)))
        .map(|drop| drop.bar);

    set_bar(state, ui.widgets(), bar);
}

/// Connects the layouts to the window: the Form layouts get their rows and the layer follows
/// every change to the form (a move, an undo, a layout re-run), the selection, and a drag on
/// the form over a layout.
///
/// # Arguments
///
/// * `engine` - The engine.
pub fn connect(engine: &mut Engine<ChassisState>) {
    engine.on_engine_event_filtered(
        &[
            EngineEventKind::DesignChanged,
            EngineEventKind::DesignSelectionChanged,
            EngineEventKind::LayoutChanged,
            EngineEventKind::EventFiltered,
        ],
        |state: &mut ChassisState, ui, event| match event {
            EngineEvent::DesignChanged { .. } => {
                state.layouts.bar = None;
                refresh(state, ui.widgets());
            }
            EngineEvent::DesignSelectionChanged { .. } | EngineEvent::LayoutChanged { .. } => {
                show_marks(ui.widgets(), state);
            }
            EngineEvent::EventFiltered { filter, kind, .. } if *filter == DESIGN_FILTER => {
                match kind {
                    EventKind::PointerMoved => follow_drag(state, ui),
                    EventKind::PointerReleased => set_bar(state, ui.widgets(), None),
                    _ => {}
                }
            }
            _ => {}
        },
    );
}
