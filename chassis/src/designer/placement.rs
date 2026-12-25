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

//! # Placing widgets
//!
//! How a widget type in the [widget palette](super::palette) becomes a widget on the form.
//!
//! | Gesture | What it does |
//! |---|---|
//! | Drag a palette entry over the form | A dotted outline of the new widget, at its default size and snapped to the grid or to its neighbors (with dotted guides), follows the pointer; the status bar shows its type and position |
//! | Release over the form | Places the widget there, in the container under the pointer, and selects it |
//! | Click a palette entry, then click the form | The same, without dragging: the outline follows the pointer until the click |
//! | Escape | Cancels the drag, or the click-then-click placement |
//! | Undo | Takes the placed widget off the form again, in one step |
//!
//! * **Built through the registry.**  The new object starts with the default size of its type
//!   and the properties its constructor requires, each set to the type's display name (a
//!   Button's `text` is `Button`, a Glyph Button's one-character `glyph` is `G`); see
//!   [`starting_properties`].  Pushrod's form loader then
//!   builds it ([`load_object`]), exactly as at run time.
//! * **A unique name.**  The object gets an ID symbol from its display name and the first free
//!   number: `TextField1`, then `TextField2` ([`unique_name`]).
//! * **Into the container under the pointer.**  The form, or the innermost container of it
//!   under the pointer ([`drop_container`]): a widget with children or a layout, as Pushrod's
//!   design mode tells containers apart.
//! * **Snapped.**  The outline is centered on the pointer, then snapped to the edges and
//!   centers of the container's widgets and of the container itself within 4 pixels, shown
//!   with dotted guides, or else its upper left-hand corner to the container's grid
//!   ([`preview`], [`snap::snap_rect`]).  The status bar adds *Snaps to grid and to
//!   neighbors*.  Holding Alt turns snapping off.
//! * **Into a layout at the bar.**  Over a container with a layout, the outline follows the
//!   pointer unsnapped and an insertion bar shows where among the layout's children the widget
//!   goes; dropping inserts it there, with no position to set (see the
//!   [`layouts`] module, which builds that drop).
//! * **One undo step.**  The placement is a [`PlaceWidget`] command on the undo stack.  Undo takes
//!   the object out of the resource file and puts its widget aside, hidden, so a redo puts the
//!   very same widget back, and the moves and resizes recorded after it still find it.
//!
//! ```mermaid
//! flowchart LR
//!     palette[Palette entry] -->|drag| moved[DragMoved]
//!     palette -->|click| armed[Armed type]
//!     armed -->|pointer over the form| outline
//!     moved --> outline[Snapped outline and status]
//!     moved -->|release on the form| place[PlaceWidget]
//!     armed -->|click on the form| place
//!     place --> file[Object and symbol in the resource file]
//!     place --> widget[Widget built through the registry]
//!     widget --> select[Selected]
//!     esc[Escape] --> cancel[Outline cleared]
//! ```

use pushrod::cache::WidgetCache;
use pushrod::design::{DESIGN_FILTER, snap_to_grid};
use pushrod::dnd::{DragPayload, DropTarget};
use pushrod::engine::{Engine, Ui};
use pushrod::error::Error;
use pushrod::event::{EngineEvent, EngineEventKind, Event, EventKind, Propagation};
use pushrod::filter::FilterTarget;
use pushrod::form::loader::load_object;
use pushrod::form::{
    FormFile, FormValue, LayoutSpec, NO_OBJECT, ObjectRecord, Property, SymbolKind,
};
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::Key;
use pushrod::registry::{Properties, PropertyValue, WidgetRegistry};
use pushrod::root_widget::RootWidget;
use pushrod::undo::Command;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::tool_palette::{
    ToolDrag, ToolDragStarted, ToolPalette, ToolSelectionChanged,
};

use crate::app::{self, ChassisState};
use crate::designer::breadcrumb;
use crate::designer::layouts::{self, LayoutKind};
use crate::designer::palette::{PaletteEntry, WidgetPalette};
use crate::designer::selection::{self, object_of};
use crate::designer::snap;
use crate::designer::structure;
use crate::designer::surface;

/// The smallest width or height a placed widget starts with, in pixels, so a type whose
/// default size is a single pixel (a separator) can still be seen and selected.
pub const MIN_PLACED_SIZE: u32 = 8;

/// How many required properties [`starting_properties`] fills in before it gives up.
const MAX_REQUIRED: usize = 8;

/// What is being placed: nothing, a type armed by a click on the palette, or a type being
/// dragged from it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlacementState {
    /// The registered type a click on the form places, after a click on its palette entry;
    /// `None` when no type is armed.
    pub armed: Option<String>,
    /// The registered type being dragged from the palette; `None` when no drag is in progress.
    pub dragging: Option<String>,
}

/// Where a widget would be placed: its type, the container, and its rectangle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    /// The registered type name, such as `pushrod.text_field`.
    pub type_name: String,
    /// The name the palette shows for it, such as `Text Field`.
    pub display: String,
    /// The container's widget.
    pub container: WidgetId,
    /// The widget's origin (relative to the container) and size.
    pub bounds: Rect,
    /// The same rectangle in window coordinates, where the outline is drawn.
    pub outline: Rect,
    /// The dotted alignment guides to show, in window coordinates; empty when the outline
    /// snapped to the grid only, or snapping is off.
    pub guides: Vec<Rect>,
    /// `true` when the outline snapped (Alt was not held).
    pub snapped: bool,
}

impl Preview {
    /// Returns what the status bar says while the outline is shown.
    ///
    /// # Arguments
    ///
    /// * `verb` - `Dragging` or `Placing`.
    ///
    /// # Returns
    ///
    /// Such as `Dragging Text Field  x 96  y 192`.
    pub fn status(&self, verb: &str) -> String {
        format!(
            "{verb} {}  x {}  y {}",
            self.display, self.bounds.x, self.bounds.y
        )
    }

    /// Returns the status bar's message while the outline is shown: the [`status`](Self::status)
    /// and, while snapping is on, that it [snaps to the grid and to neighbors](snap::SNAP_HINT).
    ///
    /// # Arguments
    ///
    /// * `verb` - `Dragging` or `Placing`.
    ///
    /// # Returns
    ///
    /// Such as `Dragging Text Field  x 96  y 192  ·  Snaps to grid and to neighbors`.
    pub fn message(&self, verb: &str) -> String {
        if self.snapped {
            format!("{}  ·  {}", self.status(verb), snap::SNAP_HINT)
        } else {
            self.status(verb)
        }
    }
}

/// Returns the start of a placed widget's name: its display name without spaces or other
/// characters a Rust identifier cannot hold.
///
/// # Arguments
///
/// * `display` - The display name, such as `Text Field`.
///
/// # Returns
///
/// Such as `TextField`; `Widget` when nothing is left, and `Widget` before a name that would
/// start with a digit.
pub fn base_name(display: &str) -> String {
    let base: String = display
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();

    match base.chars().next() {
        None => "Widget".to_string(),
        Some(first) if first.is_ascii_digit() => format!("Widget{base}"),
        Some(_) => base,
    }
}

/// Returns a name for a placed widget that no symbol in the resource file has yet.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `display` - The type's display name, such as `Text Field`.
///
/// # Returns
///
/// The [`base_name`] and the first number from 1 that makes it unique, such as `TextField1`.
pub fn unique_name(file: &FormFile, display: &str) -> String {
    let base = base_name(display);

    (1u32..)
        .map(|n| format!("{base}{n}"))
        .find(|name| !file.symbols.iter().any(|s| &s.name == name))
        .unwrap_or(base)
}

/// The size of a new widget whose type Chassis does not have.
pub const UNKNOWN_SIZE: Size = Size { w: 100, h: 60 };

/// Works out what a new widget of a type starts with: the properties its constructor requires,
/// each set to the type's display name (or its first letter, when the constructor refuses the
/// whole name, as a glyph button's one-character `glyph` does), and the size the constructor
/// gives it.
///
/// # Arguments
///
/// * `registry` - The widget registry.
/// * `type_name` - The registered type name.
/// * `text` - The value of each required property, such as `Button`.
///
/// # Returns
///
/// The required properties, by name, and the default size, at least [`MIN_PLACED_SIZE`] each
/// way.
///
/// # Errors
///
/// The registry's error if the type is unknown, or if its constructor still refuses after the
/// required text properties are filled in.
pub fn starting_properties(
    registry: &WidgetRegistry,
    type_name: &str,
    text: &str,
) -> Result<(Vec<(String, String)>, Size), Error> {
    let mut props = Properties::new();
    let mut required: Vec<(String, String)> = Vec::new();

    loop {
        match registry.create(type_name, &props) {
            Ok(widget) => {
                let extent = widget.get_size();

                return Ok((
                    required,
                    size(extent.w.max(MIN_PLACED_SIZE), extent.h.max(MIN_PLACED_SIZE)),
                ));
            }
            Err(Error::Property { name, .. })
                if required.len() < MAX_REQUIRED
                    && props.get(&name).is_none()
                    && !name.is_empty() =>
            {
                props.set(name.clone(), PropertyValue::Text(text.to_string()));
                required.push((name, text.to_string()));
            }
            // Refused the display name (a glyph takes one character): try its first letter.
            Err(Error::Property { name, .. })
                if text.chars().count() > 1 && props.get_text(&name) == Some(text) =>
            {
                let initial: String = text.chars().take(1).collect();

                props.set(name.clone(), PropertyValue::Text(initial.clone()));

                if let Some(entry) = required.iter_mut().find(|(n, _)| *n == name) {
                    entry.1 = initial;
                }
            }
            Err(error) => return Err(error),
        }
    }
}

/// Rounds a coordinate to the nearest grid line.
///
/// # Arguments
///
/// * `value` - The coordinate, in pixels.
/// * `grid` - The grid's spacing; `0` or `1` leaves the value as it is.
///
/// # Returns
///
/// The nearest multiple of `grid`, as [`snap_to_grid`] rounds it.
pub fn snap(value: i32, grid: u32) -> i32 {
    snap_to_grid(value, grid)
}

/// Returns where a widget lands for a pointer position: centered on the pointer, its upper
/// left-hand corner snapped to the grid, and never left of or above the container.
///
/// # Arguments
///
/// * `pointer` - The pointer, in window coordinates.
/// * `container` - The container's upper left-hand corner, in window coordinates.
/// * `extent` - The widget's size.
/// * `grid` - The grid's spacing, in pixels.
///
/// # Returns
///
/// The widget's origin (relative to the container) and size.
pub fn placed_bounds(pointer: Point, container: Point, extent: Size, grid: u32) -> Rect {
    let x = snap(pointer.x - container.x - (extent.w / 2) as i32, grid).max(0);
    let y = snap(pointer.y - container.y - (extent.h / 2) as i32, grid).max(0);

    Rect::new(x, y, extent.w, extent.h)
}

/// Returns the container a widget dropped at a point goes into: the designed widget under the
/// point, or the nearest of its ancestors that is a container (see
/// [`WidgetCache::is_design_container`]).
///
/// # Arguments
///
/// * `cache` - The widget cache, in design mode.
/// * `position` - The point, in window coordinates.
///
/// # Returns
///
/// The container, or `None` when the point is not over the designed form.
pub fn drop_container(cache: &WidgetCache, position: Point) -> Option<WidgetId> {
    let root = cache.design_mode()?.root();
    let mut at = cache.design_hit(position.x, position.y)?;

    while at != root && !cache.is_design_container(at) {
        let parent = cache.get(at)?.get_parent();

        if parent == at {
            return None;
        }

        at = parent;
    }

    Some(at)
}

/// Works out where a widget of a type would land at a point on the open form: centered on the
/// pointer, then snapped to the container's other widgets and to its edges and center, or to
/// the grid where nothing is near ([`snap::snap_rect`]).  While Alt is held, nothing snaps.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state: the registry's types and the grid.
/// * `type_name` - The registered type name.
/// * `position` - The pointer, in window coordinates.
///
/// # Returns
///
/// The preview; `None` when no form is open, the point is not over it, or the type cannot be
/// built.
pub fn preview(
    cache: &WidgetCache,
    state: &ChassisState,
    type_name: &str,
    position: Point,
) -> Option<Preview> {
    state.designer.form()?;

    let container = drop_container(cache, position)?;
    let display = PaletteEntry::of(type_name).name;
    let extent = layouts::new_record(type_name, &display, false)
        .map(|(record, _)| size(record.width, record.height))?;
    let origin = cache.absolute_origin(container);
    let centered = Rect::new(
        position.x - (extent.w / 2) as i32,
        position.y - (extent.h / 2) as i32,
        extent.w,
        extent.h,
    );
    let snapped = snap::snapping(cache.held_modifiers());
    let snap::Snapped { rect, guides } = if snapped {
        snap::snap_rect(
            centered,
            origin,
            &snap::neighbors(cache, container),
            state.designer.grid(),
            snap::SNAP_DISTANCE,
        )
    } else {
        snap::Snapped {
            rect: centered,
            guides: Vec::new(),
        }
    };
    // Never left of or above the container.
    let bounds = Rect::new(
        (rect.x - origin.x).max(0),
        (rect.y - origin.y).max(0),
        extent.w,
        extent.h,
    );
    let outline = Rect::new(origin.x + bounds.x, origin.y + bounds.y, bounds.w, bounds.h);

    Some(Preview {
        type_name: type_name.to_string(),
        display,
        container,
        // A guide that no longer meets the outline (it was pushed back inside) is dropped.
        guides: if outline == rect { guides } else { Vec::new() },
        snapped,
        outline,
        bounds,
    })
}

/// Takes an object out of its parent's list of children, leaving it a root with no parent.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `number` - The object.
pub(crate) fn unlink(file: &mut FormFile, number: u32) {
    let Some(parent) = file.objects.get(number as usize).map(|o| o.parent) else {
        return;
    };
    let next = file.objects[number as usize].next_sibling;

    if parent != NO_OBJECT {
        let siblings = file.children(parent);

        match siblings.iter().position(|&child| child == number) {
            Some(0) => file.objects[parent as usize].first_child = next,
            Some(index) => file.objects[siblings[index - 1] as usize].next_sibling = next,
            None => {}
        }
    }

    let record = &mut file.objects[number as usize];

    record.parent = NO_OBJECT;
    record.next_sibling = NO_OBJECT;
}

/// The undoable placement of one widget on the open form.
///
/// Applying it adds the object, with its ID symbol, to the resource file as the container's
/// last child, puts its widget on the surface, and selects it.  Taking it back removes the
/// object and its symbol (the object table shrinks when it was the last object, as it is right
/// after the placement) and puts the widget aside, hidden; applying it again brings the same
/// widget back.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceWidget {
    /// The registered type name, such as `pushrod.text_field`.
    pub type_name: String,
    /// The ID symbol's name, such as `TextField1`.
    pub name: String,
    /// The container's object number.
    pub container: u32,
    /// The widget's origin (relative to the container) and size.
    pub bounds: Rect,
    /// The properties the type's constructor requires, by name.
    pub properties: Vec<(String, String)>,
    /// The layout a layout from the palette's Layouts section starts with; `None` for any other
    /// widget.
    pub layout: Option<LayoutSpec>,
    /// The form's root widget when the placement was made; when the surface has since been
    /// rebuilt, the surface is rebuilt again from the file instead.
    form_root: WidgetId,
    /// Where widgets taken off the form wait for a redo.
    parking: WidgetId,
    /// The object's number while it is in the file.
    object: Option<u32>,
    /// The widget, once built.
    widget: Option<WidgetId>,
}

impl PlaceWidget {
    /// Describes a placement on the open form, without making it.
    ///
    /// # Arguments
    ///
    /// * `cache` - The widget cache.
    /// * `state` - The application state: the resource file, the open form, and the parking.
    /// * `preview` - Where the widget lands.
    ///
    /// # Returns
    ///
    /// The command to push; `None` when no form is open or the type cannot be built.
    pub fn new(cache: &WidgetCache, state: &ChassisState, preview: &Preview) -> Option<Self> {
        let file = state.resources.as_ref()?;
        let form = state.designer.form()?;
        let container = object_of(file, form, preview.container).or_else(|| {
            cache
                .design_mode()
                .and_then(|mode| object_of(file, form, mode.root()))
        })?;

        Self::at(
            state,
            container,
            &preview.type_name,
            &unique_name(file, &preview.display),
            preview.bounds,
        )
    }

    /// Describes a placement on the open form in a container given by its object number, as
    /// the [command catalog](crate::commands::catalog) places a widget, without making it.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state: the open form and the parking.
    /// * `container` - The container's object number.
    /// * `type_name` - The palette type, such as `pushrod.button` or a layout's type.
    /// * `name` - The new widget's ID symbol name.
    /// * `bounds` - The widget's origin (relative to the container) and size.
    ///
    /// # Returns
    ///
    /// The command to push; `None` when no form is open or the type cannot be built.
    pub(crate) fn at(
        state: &ChassisState,
        container: u32,
        type_name: &str,
        name: &str,
        bounds: Rect,
    ) -> Option<Self> {
        let form = state.designer.form()?;
        let display = PaletteEntry::of(type_name).name;
        let kind = LayoutKind::of_type(type_name);
        let (type_name, properties) = match kind {
            // A layout is a panel that arranges its children.
            Some(_) => (layouts::LAYOUT_PANEL.to_string(), Vec::new()),
            // A type only the application has starts with nothing set.
            None if !app::registry().contains(type_name) => (type_name.to_string(), Vec::new()),
            None => (
                type_name.to_string(),
                starting_properties(&app::registry(), type_name, &display)
                    .ok()?
                    .0,
            ),
        };

        Some(Self {
            type_name,
            name: name.to_string(),
            container,
            bounds,
            properties,
            layout: kind.map(LayoutKind::default_spec),
            form_root: form.root(),
            parking: state.ids.placement,
            object: None,
            widget: None,
        })
    }

    /// Returns the object the placement adds.
    ///
    /// # Returns
    ///
    /// The object.
    pub fn record(&self) -> ObjectRecord {
        let mut record = ObjectRecord::new(&self.type_name);

        record.x = self.bounds.x;
        record.y = self.bounds.y;
        record.width = self.bounds.w;
        record.height = self.bounds.h;
        record.properties = self
            .properties
            .iter()
            .map(|(name, value)| Property::named(name, FormValue::Text(value.clone())))
            .collect();
        layouts::set_spec(&mut record, self.layout.clone());
        record
    }

    /// Returns whether the surface still shows the form the placement was made on.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    ///
    /// # Returns
    ///
    /// `true` if the open form's root is the one recorded.
    fn same_form(&self, state: &ChassisState) -> bool {
        state
            .designer
            .form()
            .is_some_and(|form| form.root() == self.form_root)
    }

    /// Puts the widget of a newly added object on the surface: the widget taken off before, or
    /// a new one built through the registry.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `cache` - The widget cache.
    /// * `number` - The object.
    ///
    /// # Returns
    ///
    /// The widget; `None` if it could not be built.
    fn show(
        &mut self,
        state: &mut ChassisState,
        cache: &mut WidgetCache,
        number: u32,
    ) -> Option<WidgetId> {
        let parent = state.designer.form()?.id(self.container)?;
        let parked = self.widget.filter(|&id| {
            cache
                .get(id)
                .is_some_and(|w| w.get_parent() == self.parking)
        });
        let id = match parked {
            Some(id) => {
                cache.reparent(id, parent).ok()?;

                if let Some(widget) = cache.get_mut(id) {
                    widget.set_origin(point(self.bounds.x, self.bounds.y));
                    widget.set_size(size(self.bounds.w, self.bounds.h));
                    widget.set_hidden(false);
                }

                id
            }
            None => {
                let file = state.resources.as_ref()?;
                let form = state.designer.form()?.name().to_string();

                load_object(cache, &app::registry_for(file), parent, file, &form, number).ok()?
            }
        };

        state
            .designer
            .form_mut()?
            .insert(number, id, Some(&self.name));
        self.widget = Some(id);
        Some(id)
    }

    /// Builds the open form on the surface again from the resource file, when the surface no
    /// longer shows the widgets the placement was made with.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `cache` - The widget cache.
    fn rebuild(&mut self, state: &mut ChassisState, cache: &mut WidgetCache) {
        let name = state.designer.form().map(|form| form.name().to_string());

        // The form opened before, so it opens again; an error leaves the surface empty, as
        // opening a form does.
        let _ = surface::open(
            cache,
            &state.ids.surface,
            &mut state.designer,
            state.resources.as_ref(),
            name.as_deref(),
        );
        self.widget = None;

        if let Some(root) = state.designer.form().map(|form| form.root()) {
            self.form_root = root;
        }
    }
}

impl Command<ChassisState> for PlaceWidget {
    /// Describes the placement for the Edit menu.
    ///
    /// # Returns
    ///
    /// Such as `Add TextField1`.
    fn description(&self) -> String {
        format!("Add {}", self.name)
    }

    /// Adds the object and its symbol to the resource file, puts its widget on the form, and
    /// selects it.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn apply(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        let record = self.record();
        let Some(file) = state.resources.as_mut() else {
            return;
        };
        let number = file.add_object(Some(self.container), record);

        file.add_symbol(SymbolKind::Id, number, &self.name);
        self.object = Some(number);

        let shown = if self.same_form(state) {
            self.show(state, ui.widgets(), number)
        } else {
            None
        };
        let id = shown.or_else(|| {
            self.rebuild(state, ui.widgets());
            state.designer.form().and_then(|form| form.id(number))
        });

        if let Some(id) = id {
            ui.widgets().set_design_selection(&[id]);
        }

        finish(state, ui);
    }

    /// Removes the object and its symbol from the resource file, and takes its widget off the
    /// form, putting it aside for a redo.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn revert(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        let Some(number) = self.object.take() else {
            return;
        };
        let Some(file) = state.resources.as_mut() else {
            return;
        };

        unlink(file, number);
        file.symbols
            .retain(|s| !(s.kind == SymbolKind::Id && s.id == number));

        if number as usize + 1 == file.objects.len() {
            file.objects.pop();
        }

        let removed = if self.same_form(state) {
            state
                .designer
                .form_mut()
                .and_then(|form| form.remove(number))
        } else {
            None
        };

        match removed {
            Some(id) => {
                let cache = ui.widgets();
                let selection: Vec<WidgetId> = cache
                    .design_selection()
                    .iter()
                    .copied()
                    .filter(|&selected| selected != id)
                    .collect();

                cache.set_design_selection(&selection);

                if let Some(widget) = cache.get_mut(id) {
                    widget.set_hidden(true);
                }

                if cache.reparent(id, self.parking).is_err() {
                    self.widget = None;
                }
            }
            None => self.rebuild(state, ui.widgets()),
        }

        finish(state, ui);
    }
}

/// Brings the window up to date after a placement or its undo: the form's widget count, the
/// containers marked in design mode, the frame around the form, the Tab Order badges, the
/// Form layouts' rows and the layouts' outlines, the breadcrumb, the modified mark, and the
/// selection's inspector and status.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub(crate) fn finish(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    if let (Some(open), Some(file)) = (state.status.form.as_mut(), state.resources.as_ref())
        && let Some(entry) = file.form(&open.name)
    {
        open.widgets = app::count_widgets(file, entry.root);
    }

    if let (Some(file), Some(form)) = (state.resources.as_ref(), state.designer.form()) {
        structure::mark_containers(ui.widgets(), file, form);
    }

    surface::fit(ui.widgets(), &state.ids.surface, &state.designer);
    structure::show_tab_order(ui.widgets(), state);
    layouts::refresh(state, ui.widgets());
    breadcrumb::show_path(ui.widgets(), state);
    app::set_modified(state, ui, true);
    selection::follow(state, ui);
}

/// Adds the hidden widget that placed widgets wait in after an undo, to the design surface's
/// content, outside the form.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `content` - The design surface's content.
///
/// # Returns
///
/// The parking widget's ID.
pub fn build<S: 'static>(engine: &mut Engine<S>, content: WidgetId) -> WidgetId {
    let mut parking = RootWidget::new(size(0, 0));

    parking.set_hidden(true);
    engine.add_child_widget(content, parking)
}

/// Shows where a widget would land: the dotted outline over the form and the status bar's
/// message, and the insertion bar over a layout; or none of them when the pointer is not over
/// the form.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `type_name` - The registered type name.
/// * `position` - The pointer, in window coordinates.
/// * `verb` - `Dragging` or `Placing`, for the status bar.
fn follow_pointer(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    type_name: &str,
    position: Point,
    verb: &str,
) {
    let preview = preview(ui.widgets(), state, type_name, position);
    let drop = preview
        .as_ref()
        .and_then(|_| layouts::layout_drop(ui.widgets(), state, position, None));

    if let (Some(preview), Some(drop)) = (preview.as_ref(), drop) {
        // Into a layout: the outline follows the pointer, and the bar shows where it goes.
        let extent = (preview.outline.w, preview.outline.h);
        let outline = Rect::new(
            position.x - (extent.0 / 2) as i32,
            position.y - (extent.1 / 2) as i32,
            extent.0,
            extent.1,
        );

        ui.widgets().set_drag_outline(Some(outline));
        ui.widgets().show_design_guides(Vec::new());
        layouts::set_bar(state, ui.widgets(), Some(drop.bar));
        set_message(
            state,
            ui,
            layouts::drop_message(verb, &preview.display, &drop),
        );
        return;
    }

    layouts::set_bar(state, ui.widgets(), None);
    ui.widgets()
        .set_drag_outline(preview.as_ref().map(|p| p.outline));
    ui.widgets().show_design_guides(
        preview
            .as_ref()
            .map(|p| p.guides.clone())
            .unwrap_or_default(),
    );
    set_message(
        state,
        ui,
        preview.map(|p| p.message(verb)).unwrap_or_default(),
    );
}

/// Changes the status bar's message, if it changed.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `message` - The message; empty for none.
fn set_message(state: &mut ChassisState, ui: &mut Ui<ChassisState>, message: String) {
    if state.message != message {
        state.message = message;
        app::refresh_status(ui.widgets(), state);
    }
}

/// Places a widget of a type at a point on the open form, as one undo step, and selects it.  Over
/// a layout, it is inserted at the insertion bar ([`layouts::drop_edit`]).
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `type_name` - The registered type name.
/// * `position` - The pointer, in window coordinates.
///
/// # Returns
///
/// `true` if the widget was placed; `false` when the point is not over the form or the type
/// cannot be built.
pub fn place(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    type_name: &str,
    position: Point,
) -> bool {
    let Some(preview) = preview(ui.widgets(), state, type_name, position) else {
        return false;
    };

    if let Some(drop) = layouts::layout_drop(ui.widgets(), state, position, None) {
        let Some(edit) =
            layouts::drop_edit(ui.widgets(), state, type_name, &preview.display, &drop)
        else {
            return false;
        };

        ui.push_command(edit, state);
        crate::resource_commands::sync_history(state, ui);
        return true;
    }

    let Some(command) = PlaceWidget::new(ui.widgets(), state, &preview) else {
        return false;
    };

    ui.push_command(command, state);
    crate::resource_commands::sync_history(state, ui);
    true
}

/// Clears what a placement shows: the outline, the insertion bar, and the status bar's message.
/// Leaves the palette entry selected, and the type armed.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
fn clear_preview(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    ui.widgets().set_drag_outline(None);
    ui.widgets().show_design_guides(Vec::new());
    layouts::set_bar(state, ui.widgets(), None);
    set_message(state, ui, String::new());
}

/// Ends a placement, placed or cancelled: no type is armed or dragged, no palette entry is
/// selected, and the outline and the status bar's message go.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn cancel(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    state.placement = PlacementState::default();
    unselect_palette(ui.widgets(), &state.widget_palette, None);
    clear_preview(state, ui);
}

/// Clears the selection of every section of the palette but one.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `palette` - The palette.
/// * `keep` - The tool palette to leave alone; `None` to clear them all.
fn unselect_palette(cache: &mut WidgetCache, palette: &WidgetPalette, keep: Option<WidgetId>) {
    for section in palette.sections.iter().filter(|s| Some(s.tools) != keep) {
        if let Some(tools) = cache.get_as_mut::<ToolPalette>(section.tools)
            && tools.selected().is_some()
        {
            tools.set_selected(None);
        }
    }
}

/// Connects placement to the window: the palette arms a type and starts drags, the canvas
/// accepts drops, the outline follows the pointer, a click on the form places an armed type,
/// and Escape cancels.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `canvas` - The design surface's canvas, which takes the drops.
pub fn connect(engine: &mut Engine<ChassisState>, canvas: WidgetId) {
    engine.set_drop_target(canvas, DropTarget::new().accepts::<ToolDrag>());

    // A click on a palette entry arms its type for a click on the form.
    engine.on_custom::<ToolSelectionChanged, _>(|state: &mut ChassisState, ui, _, changed| {
        let Some(type_name) = state
            .widget_palette
            .type_at(changed.id, changed.index)
            .map(str::to_string)
        else {
            return;
        };

        unselect_palette(ui.widgets(), &state.widget_palette, Some(changed.id));
        state.placement.armed = Some(type_name);
    });

    // A drag from the palette replaces the click-then-click placement.
    engine.on_custom::<ToolDragStarted, _>(|state: &mut ChassisState, _ui, _, started| {
        state.placement.dragging = state
            .widget_palette
            .type_at(started.id, started.index)
            .map(str::to_string);
        state.placement.armed = None;
    });

    engine.on_drop(
        canvas,
        |state: &mut ChassisState, ui, payload: &DragPayload| {
            let dropped = payload
                .get::<ToolDrag>()
                .and_then(|drag| state.widget_palette.type_at(drag.palette, drag.index))
                .map(str::to_string);
            let position = ui.widgets().pointer_position();

            if let (Some(type_name), Some(position)) = (dropped, position) {
                place(state, ui, &type_name, position);
            }
        },
    );

    engine.on_engine_event_filtered(
        &[
            EngineEventKind::DragMoved,
            EngineEventKind::DragEnded,
            EngineEventKind::EventFiltered,
        ],
        |state: &mut ChassisState, ui, event| match event {
            EngineEvent::DragMoved { position, .. } => {
                if let Some(type_name) = state.placement.dragging.clone() {
                    follow_pointer(state, ui, &type_name, *position, "Dragging");
                }
            }
            EngineEvent::DragEnded { .. } if state.placement.dragging.is_some() => {
                cancel(state, ui);
            }
            EngineEvent::EventFiltered { filter, kind, .. } if *filter == DESIGN_FILTER => {
                let (Some(type_name), Some(position)) = (
                    state.placement.armed.clone(),
                    ui.widgets().pointer_position(),
                ) else {
                    return;
                };

                match kind {
                    EventKind::PointerMoved => {
                        follow_pointer(state, ui, &type_name, position, "Placing");
                    }
                    EventKind::PointerReleased => {
                        cancel(state, ui);
                        place(state, ui, &type_name, position);
                    }
                    _ => {}
                }
            }
            _ => {}
        },
    );

    // Escape cancels an armed type; off the form, the outline goes.  (Pushrod cancels a drag on
    // Escape itself.)
    engine.add_event_filter(
        FilterTarget::Application,
        |state: &mut ChassisState, ui, event| {
            if state.placement.armed.is_none() {
                return Propagation::Continue;
            }

            match event {
                Event::KeyPressed {
                    key: Key::Escape, ..
                } => {
                    cancel(state, ui);
                    Propagation::Stop
                }
                Event::PointerMoved { .. } => {
                    clear_preview(state, ui);
                    Propagation::Continue
                }
                _ => Propagation::Continue,
            }
        },
    );
}
