// Tool Palette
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

//! # Tool palette
//!
//! A compact grid of small picture buttons, one selected at a time, with names shown as
//! tooltips: the tool box of a paint program, a row of color swatches, or Chassis's widget
//! palette.
//!
//! A [`ToolPalette`] lists [`ToolItem`]s, each a name and an icon ([`ToolIcon`]: an image file,
//! drawn like an `ImageButton`'s picture, a short text such as `A`, or a color), optionally under
//! group header rows ([`ToolPalette::add_group`]).  It draws everything itself, flat: white cells with
//! one-pixel black lines, gray header rows, and the selected item inverted.
//!
//! - **Layout** ([`ToolLayout`]): `Grid { columns }` shows icons only, with each item's name as
//!   its tooltip; `List` shows one item per row, icon and name.  The grid **reflows** with the
//!   palette's width: it shows as many columns as fit, and `columns` is only the width it starts
//!   at.
//! - **Mode** ([`ToolMode`]): `Select` keeps one item selected (inverted), like a tool box;
//!   `Click` runs an action on each click; `Drag` selects an item on a press and lets it be
//!   dragged out with drag and drop, carrying a [`ToolDrag`] payload, while a dotted outline
//!   with the item's name ([`ToolDragImage`]) follows the pointer.
//! - **Keyboard:** the palette takes the focus; the arrow keys move a dotted outline from item
//!   to item, and Space or Return activates the item under it.
//! - **Look:** [`ToolPalette::lines`]`(false)` leaves out the lines around cells and rows, so
//!   a list lies flat like a list view's rows, and [`ToolPalette::row_height`] sets how tall a
//!   list row is ([`ROW_HEIGHT`] by default).  Chassis's widget palette uses both.
//! - **Filter:** [`ToolPalette::set_filter`] narrows the items to those whose name contains a
//!   text (pair it with a text field); a group whose items are all hidden loses its header too.
//!
//! | Event (custom payload) | When | Callback |
//! |---|---|---|
//! | [`ToolSelectionChanged`] `{ id, index }` | an item is selected (Select and Drag modes) | [`ToolPaletteCallbacks::on_tool_selected`], or the core `Engine::on_selection_change` |
//! | [`ToolActivated`] `{ id, index }` | an item is clicked (Click mode), or Space or Return is pressed on it (Click and Drag modes) | [`ToolPaletteCallbacks::on_tool_activated`], or the core `Engine::on_activate` |
//! | [`ToolDragStarted`] `{ id, index }` | an item is dragged out (Drag mode) | [`ToolPaletteCallbacks::on_drag_start`] |
//!
//! With each selection the palette also emits the standard `SelectionChanged { id }`, and with
//! each activation the standard `Activated { id }`, so the core callbacks run as for a list.
//! `index` counts items in the order they were added, headers not included.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Idle
//!     Idle --> Pressed: press on an item
//!     Pressed --> Idle: release (Select: ToolSelectionChanged on the press; Click: ToolActivated if still over the item)
//!     Pressed --> Dragging: Drag mode, pointer moves 4 pixels (ToolDragStarted)
//!     Dragging --> Idle: drop or Escape
//!     Idle --> Idle: arrow keys move the focus outline; Space or Return activates
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::tool_palette::{
//!     ToolItem, ToolLayout, ToolMode, ToolPalette, ToolPaletteCallbacks,
//! };
//!
//! let mut engine: Engine<Option<usize>> = Engine::new(size(320, 200), 30);
//! let palette = engine.add_widget(
//!     ToolPalette::new()
//!         .layout(ToolLayout::Grid { columns: 2 })
//!         .mode(ToolMode::Select)
//!         .item(ToolItem::text("Text", "A"))
//!         .item(ToolItem::text("Label", "Ab")),
//! );
//!
//! engine.on_tool_selected(palette, |tool, _ui, _id, index| *tool = Some(index));
//!
//! let tools = engine.widgets().get_as::<ToolPalette>(palette).unwrap();
//!
//! assert_eq!(tools.len(), 2);
//! assert_eq!(tools.columns(), 2);
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::dnd::{DragPayload, DragSource};
use pushrod::engine::{Engine, Ui};
use pushrod::event::{
    EngineEvent, Event, EventCtx, EventKind, EventMask, EventPhase, EventTarget, Propagation,
};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::{Key, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::registry::{EventInfo, PayloadField};
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};

/// The side of a grid cell, in pixels, unless [`ToolPalette::cell_size`] changes it.
pub const DEFAULT_CELL_SIZE: u32 = 30;

/// The number of grid columns a palette starts with, unless [`ToolLayout::Grid`] says otherwise.
pub const DEFAULT_COLUMNS: u32 = 2;

/// The width of a palette in [`ToolLayout::List`], until [`ToolPalette::size`] sets one.
pub const DEFAULT_LIST_WIDTH: u32 = 140;

/// The height of a group header row, in pixels, not counting its lines.
pub const HEADER_HEIGHT: u32 = 20;

/// The height of an item row in [`ToolLayout::List`], in pixels, not counting its lines.
pub const ROW_HEIGHT: u32 = 26;

/// The width of the icon column in [`ToolLayout::List`], in pixels.
pub const ICON_COLUMN: u32 = 28;

/// The fill of the cells and rows.
pub const BACKGROUND: Color = Color::WHITE;

/// The lines, the text, and the fill of the selected item.
pub const INK: Color = Color::BLACK;

/// The fill of the group header rows.
pub const HEADER_FILL: Color = Color::RGB(200, 200, 200);

/// The text of the drag image.
pub const DIM: Color = Color::RGB(150, 150, 150);

/// The size of the drag image, the dotted outline that follows the pointer while an item is
/// dragged.
pub const DRAG_IMAGE_SIZE: Size = Size { w: 110, h: 36 };

/// The space between a row's left line and its text, in pixels.
const TEXT_INSET: i32 = 6;

/// The font size of the names, the header rows, and text icons.
const TEXT_SIZE: u16 = 13;

/// The events a tool palette emits, for the registry.
pub const TOOL_PALETTE_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "ToolSelectionChanged",
        "An item was selected (Select and Drag modes).",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("index", "usize"),
        ],
    )
    .default_event()
    .with_callback("on_tool_selected"),
    EventInfo::new(
        "ToolActivated",
        "An item was clicked (Click mode), or Space or Return was pressed on it.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("index", "usize"),
        ],
    )
    .with_callback("on_tool_activated"),
    EventInfo::new(
        "ToolDragStarted",
        "An item was dragged out of the palette (Drag mode).",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("index", "usize"),
        ],
    )
    .with_callback("on_drag_start"),
];

/// How a palette arranges its items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ToolLayout {
    /// Square cells, icons only, each item's name shown as its tooltip.  The grid shows as many
    /// columns as the palette's width holds.
    Grid {
        /// The number of columns the palette is first sized for.
        columns: u32,
    },
    /// One item per row: its icon, then its name.
    List,
}

impl Default for ToolLayout {
    /// Returns a grid of [`DEFAULT_COLUMNS`] columns.
    ///
    /// # Returns
    ///
    /// `Grid { columns: 2 }`.
    fn default() -> Self {
        Self::Grid {
            columns: DEFAULT_COLUMNS,
        }
    }
}

impl ToolLayout {
    /// Reads a layout name, as form files store it.
    ///
    /// # Arguments
    ///
    /// * `name` - `grid` or `list`, in any case.
    /// * `columns` - The columns of a grid.
    ///
    /// # Returns
    ///
    /// The layout, or `None` for any other name.
    pub fn from_name(name: &str, columns: u32) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "grid" => Some(Self::Grid { columns }),
            "list" => Some(Self::List),
            _ => None,
        }
    }
}

/// What pressing an item does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ToolMode {
    /// One item is selected at a time and drawn inverted, like the tools of a tool box.
    #[default]
    Select,
    /// Each click on an item activates it; nothing stays selected.
    Click,
    /// A press selects an item, and moving the pointer drags it out of the palette.
    Drag,
}

impl ToolMode {
    /// Reads a mode name, as form files store it.
    ///
    /// # Arguments
    ///
    /// * `name` - `select`, `click`, or `drag`, in any case.
    ///
    /// # Returns
    ///
    /// The mode, or `None` for any other name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "select" => Some(Self::Select),
            "click" => Some(Self::Click),
            "drag" => Some(Self::Drag),
            _ => None,
        }
    }
}

/// An item's picture.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ToolIcon {
    /// An image file, loaded and cached by the backend like an `ImageButton`'s picture, and
    /// drawn inverted when the item is.  Draw it black on a transparent background.
    Image(String),
    /// A short text, such as `A` or `Ab`, drawn centered.
    Text(String),
    /// A color, drawn as a framed square.  In a grid it is not inverted when the item is
    /// selected or pressed, which would change the color; a thick frame goes around it instead.
    Color(Color),
}

/// One item of a palette: a name and an icon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolItem {
    /// The name: the tooltip in a grid, the text beside the icon in a list, and what the filter
    /// matches.
    pub name: String,
    /// The picture.
    pub icon: ToolIcon,
}

impl ToolItem {
    /// Creates an item shown by an image file.
    ///
    /// # Arguments
    ///
    /// * `name` - The item's name.
    /// * `image` - The path of the image file.
    ///
    /// # Returns
    ///
    /// The item.
    pub fn new(name: impl Into<String>, image: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            icon: ToolIcon::Image(image.into()),
        }
    }

    /// Creates an item shown by a short text instead of a picture.
    ///
    /// # Arguments
    ///
    /// * `name` - The item's name.
    /// * `glyph` - The text drawn as its icon, such as `A`.
    ///
    /// # Returns
    ///
    /// The item.
    pub fn text(name: impl Into<String>, glyph: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            icon: ToolIcon::Text(glyph.into()),
        }
    }

    /// Creates an item shown by a color swatch, for a palette of colors.
    ///
    /// # Arguments
    ///
    /// * `name` - The item's name.
    /// * `color` - The color.
    ///
    /// # Returns
    ///
    /// The item.
    pub fn color(name: impl Into<String>, color: Color) -> Self {
        Self {
            name: name.into(),
            icon: ToolIcon::Color(color),
        }
    }
}

/// What a laid-out row or cell shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotKind {
    /// A group header; the number is the group's position among the groups added.
    Header(usize),
    /// An item; the number is its index.
    Item(usize),
}

/// One laid-out header row or item, in the palette's coordinates.  The rectangle includes the
/// one-pixel lines around it, which it shares with its neighbors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolSlot {
    /// What it shows.
    pub kind: SlotKind,
    /// Where it is.
    pub rect: Rect,
}

/// Payload of the custom event posted when an item is selected.  Receive it with
/// [`ToolPaletteCallbacks::on_tool_selected`], or with
/// `Engine::on_custom::<ToolSelectionChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolSelectionChanged {
    /// The palette.
    pub id: WidgetId,
    /// The item selected.
    pub index: usize,
}

/// Payload of the custom event posted when an item is activated.  Receive it with
/// [`ToolPaletteCallbacks::on_tool_activated`], or with `Engine::on_custom::<ToolActivated, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolActivated {
    /// The palette.
    pub id: WidgetId,
    /// The item activated.
    pub index: usize,
}

/// Payload of the custom event posted when an item is dragged out.  Receive it with
/// [`ToolPaletteCallbacks::on_drag_start`], or with `Engine::on_custom::<ToolDragStarted, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolDragStarted {
    /// The palette.
    pub id: WidgetId,
    /// The item dragged.
    pub index: usize,
}

/// The data a drag from a palette carries.  A drop target accepts it with
/// `DropTarget::new().accepts::<ToolDrag>()`, and reads it with `payload.get::<ToolDrag>()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolDrag {
    /// The palette.
    pub palette: WidgetId,
    /// The item dragged.
    pub index: usize,
    /// The item's name.
    pub name: String,
}

/// What the palette shares with the drag source it registers: the item a drag would carry.
type DragShared = Rc<RefCell<Option<ToolDrag>>>;

/// The dotted outline that follows the pointer while an item is dragged, with the item's name
/// in gray.  One serves every palette in the window; a palette in Drag mode adds it to the root,
/// hidden, and the drag shows it.
#[derive(Debug)]
pub struct ToolDragImage {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The name shown.
    text: String,
}

impl Default for ToolDragImage {
    /// Creates a hidden, empty drag image.
    ///
    /// # Returns
    ///
    /// The drag image.
    fn default() -> Self {
        Self::new()
    }
}

impl ToolDragImage {
    /// Creates a hidden, empty drag image.
    ///
    /// # Returns
    ///
    /// The drag image, [`DRAG_IMAGE_SIZE`] in size.
    pub fn new() -> Self {
        let mut image = Self {
            core: WidgetCore::new(point(0, 0), DRAG_IMAGE_SIZE),
            text: String::new(),
        };

        image.set_hidden(true);
        image
    }

    /// Returns the name shown.
    ///
    /// # Returns
    ///
    /// The text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Sets the name shown.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    pub fn set_text(&mut self, text: &str) {
        if self.text != text {
            self.text = text.to_string();
            self.set_invalidated(true);
        }
    }
}

impl Widget for ToolDragImage {
    /// Returns the drag image's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the drag image's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws a dotted one-pixel outline and the name in gray, on a transparent background.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the drag image.
    fn paint(&self, p: &mut dyn Painter) {
        let Size { w, h } = self.get_size();

        paint::fill(p, self.get_color());

        if w == 0 || h == 0 {
            return;
        }

        p.dither_overlay(Rect::new(0, 0, w, 1), INK);
        p.dither_overlay(Rect::new(0, h as i32 - 1, w, 1), INK);
        p.dither_overlay(Rect::new(0, 0, 1, h), INK);
        p.dither_overlay(Rect::new(w as i32 - 1, 0, 1, h), INK);

        let style = text_style();
        let top = (h.saturating_sub(p.line_height(&style)) / 2) as i32;

        paint::text(
            p,
            Rect::new(
                TEXT_INSET + 2,
                top,
                w.saturating_sub(2 * (TEXT_INSET as u32 + 2)),
                h,
            ),
            &style,
            DIM,
            &self.text,
            Truncate::End,
        );
    }
}

/// A row of the palette's list of entries: a group header or an item.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Entry {
    /// A group header and its name.
    Header(String),
    /// An item.
    Item(ToolItem),
}

/// A grid or list of tool buttons.  See the [module documentation](self).
#[derive(Debug)]
pub struct ToolPalette {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// No parts: the palette is a composite only so it can register its drag source.
    parts: PartList,
    /// The headers and items, in the order added.
    entries: Vec<Entry>,
    /// How the items are arranged.
    layout: ToolLayout,
    /// What pressing an item does.
    mode: ToolMode,
    /// The side of a grid cell.
    cell_size: u32,
    /// The height of a row in the list layout, lines not included.
    row_height: u32,
    /// `true` to draw the one-pixel lines around cells and list rows.
    lines: bool,
    /// The text the names must contain; empty shows every item.
    filter: String,
    /// The selected item (Select and Drag modes).
    selected: Option<usize>,
    /// The item the keyboard outline is on.
    cursor: Option<usize>,
    /// The item pressed and not yet released.
    pressed: Option<usize>,
    /// `true` while the pointer is still over the pressed item.
    pressed_inside: bool,
    /// The size the palette last gave itself to fit its content; `None` once it was sized by
    /// [`ToolPalette::size`], or by anything else (`set_size`, a layout), which stops the fitting.
    fitted: Option<Size>,
    /// The item a drag would carry, shared with the registered drag source.
    drag: DragShared,
    /// `true` once the drag source is registered.
    drag_registered: bool,
    /// The drag image, once found or added.
    drag_image: Option<WidgetId>,
}

impl Default for ToolPalette {
    /// Creates an empty palette; see [`ToolPalette::new`].
    ///
    /// # Returns
    ///
    /// The palette.
    fn default() -> Self {
        Self::new()
    }
}

impl ToolPalette {
    /// Creates an empty palette: a grid of [`DEFAULT_COLUMNS`] columns of
    /// [`DEFAULT_CELL_SIZE`]-pixel cells, in Select mode.  Until [`ToolPalette::size`] sets a
    /// size, the palette keeps the size of its content as items are added.
    ///
    /// # Returns
    ///
    /// The palette.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(0, 0));

        core.set_event_mask(
            EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::KEYBOARD
                | EventMask::FOCUS
                | EventMask::ENGINE,
        );

        let mut palette = Self {
            core,
            parts: PartList::new(),
            entries: Vec::new(),
            layout: ToolLayout::default(),
            mode: ToolMode::default(),
            cell_size: DEFAULT_CELL_SIZE,
            row_height: ROW_HEIGHT,
            lines: true,
            filter: String::new(),
            selected: None,
            cursor: None,
            pressed: None,
            pressed_inside: false,
            fitted: Some(size(0, 0)),
            drag: Rc::new(RefCell::new(None)),
            drag_registered: false,
            drag_image: None,
        };

        palette.set_behavior(Behavior::FOCUSABLE);
        palette.fit();
        palette
    }

    /// Sets the layout.
    ///
    /// # Arguments
    ///
    /// * `layout` - Grid or list.
    ///
    /// # Returns
    ///
    /// The palette, for chaining.
    #[must_use]
    pub fn layout(mut self, layout: ToolLayout) -> Self {
        self.set_layout(layout);
        self
    }

    /// Sets the mode.
    ///
    /// # Arguments
    ///
    /// * `mode` - Select, Click, or Drag.
    ///
    /// # Returns
    ///
    /// The palette, for chaining.
    #[must_use]
    pub fn mode(mut self, mode: ToolMode) -> Self {
        self.set_mode(mode);
        self
    }

    /// Sets the side of a grid cell.
    ///
    /// # Arguments
    ///
    /// * `cell_size` - The side, in pixels; at least 8.
    ///
    /// # Returns
    ///
    /// The palette, for chaining.
    #[must_use]
    pub fn cell_size(mut self, cell_size: u32) -> Self {
        self.set_cell_size(cell_size);
        self
    }

    /// Sets the height of a row in the list layout.
    ///
    /// # Arguments
    ///
    /// * `row_height` - The height, in pixels; at least 8.  [`ROW_HEIGHT`] by default.
    ///
    /// # Returns
    ///
    /// The palette, for chaining.
    #[must_use]
    pub fn row_height(mut self, row_height: u32) -> Self {
        self.set_row_height(row_height);
        self
    }

    /// Sets whether the cells and list rows have one-pixel lines around them.  Without them, a
    /// list lies flat on its background, like a list view's rows; header rows keep their lines.
    ///
    /// # Arguments
    ///
    /// * `lines` - `false` to leave the lines out.  `true` by default.
    ///
    /// # Returns
    ///
    /// The palette, for chaining.
    #[must_use]
    pub fn lines(mut self, lines: bool) -> Self {
        self.set_lines(lines);
        self
    }

    /// Adds an item at the end.
    ///
    /// # Arguments
    ///
    /// * `item` - The item.
    ///
    /// # Returns
    ///
    /// The palette, for chaining.
    #[must_use]
    pub fn item(mut self, item: ToolItem) -> Self {
        self.add_item(item);
        self
    }

    /// Starts a group: a header row, followed by the items added after it.
    ///
    /// # Arguments
    ///
    /// * `name` - The text of the header row.
    ///
    /// # Returns
    ///
    /// The palette, for chaining.
    #[must_use]
    pub fn group(mut self, name: &str) -> Self {
        self.add_group(name);
        self
    }

    /// Places the palette.
    ///
    /// # Arguments
    ///
    /// * `x` - Its left edge, relative to its parent.
    /// * `y` - Its top edge, relative to its parent.
    ///
    /// # Returns
    ///
    /// The palette, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sizes the palette.  From then on it keeps this size, and the grid reflows to its width.
    ///
    /// # Arguments
    ///
    /// * `width` - The width, in pixels.
    /// * `height` - The height, in pixels.
    ///
    /// # Returns
    ///
    /// The palette, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.fitted = None;
        self.set_size(size(width, height));
        self
    }

    /// Adds an item at the end, in the last group started.
    ///
    /// # Arguments
    ///
    /// * `item` - The item.
    ///
    /// # Returns
    ///
    /// The item's index.
    pub fn add_item(&mut self, item: ToolItem) -> usize {
        let index = self.len();

        self.entries.push(Entry::Item(item));
        self.changed();
        index
    }

    /// Starts a group: a header row, followed by the items added after it.
    ///
    /// # Arguments
    ///
    /// * `name` - The text of the header row.
    pub fn add_group(&mut self, name: &str) {
        self.entries.push(Entry::Header(name.to_string()));
        self.changed();
    }

    /// Removes every item and header, and clears the selection.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.selected = None;
        self.cursor = None;
        self.pressed = None;
        self.changed();
    }

    /// Returns the number of items, headers not included.
    ///
    /// # Returns
    ///
    /// The count.
    pub fn len(&self) -> usize {
        self.items().count()
    }

    /// Returns whether the palette has no items.
    ///
    /// # Returns
    ///
    /// `true` if it has none.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns the items, in index order.
    ///
    /// # Returns
    ///
    /// An iterator over the items.
    pub fn items(&self) -> impl Iterator<Item = &ToolItem> {
        self.entries.iter().filter_map(|entry| match entry {
            Entry::Item(item) => Some(item),
            Entry::Header(_) => None,
        })
    }

    /// Returns an item.
    ///
    /// # Arguments
    ///
    /// * `index` - The item's index.
    ///
    /// # Returns
    ///
    /// The item, or `None` if there is no such item.
    pub fn get_item(&self, index: usize) -> Option<&ToolItem> {
        self.items().nth(index)
    }

    /// Returns the group names, in the order added.
    ///
    /// # Returns
    ///
    /// The names.
    pub fn groups(&self) -> Vec<&str> {
        self.entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Header(name) => Some(name.as_str()),
                Entry::Item(_) => None,
            })
            .collect()
    }

    /// Returns the layout.
    ///
    /// # Returns
    ///
    /// Grid or list.
    pub fn get_layout(&self) -> ToolLayout {
        self.layout
    }

    /// Sets the layout.
    ///
    /// # Arguments
    ///
    /// * `layout` - Grid or list.  A grid of 0 columns has 1.
    pub fn set_layout(&mut self, layout: ToolLayout) {
        self.layout = match layout {
            ToolLayout::Grid { columns } => ToolLayout::Grid {
                columns: columns.max(1),
            },
            ToolLayout::List => ToolLayout::List,
        };

        if self.layout == ToolLayout::List {
            self.set_tooltip("");
        }

        self.changed();
    }

    /// Returns the mode.
    ///
    /// # Returns
    ///
    /// Select, Click, or Drag.
    pub fn get_mode(&self) -> ToolMode {
        self.mode
    }

    /// Sets the mode.  Click mode clears the selection.
    ///
    /// A palette in Drag mode registers itself as a drag source the next time its parts are
    /// arranged (when it is added to a window).  It stays one if the mode changes later, but a
    /// drag from it then carries nothing and drops nowhere.
    ///
    /// # Arguments
    ///
    /// * `mode` - Select, Click, or Drag.
    pub fn set_mode(&mut self, mode: ToolMode) {
        self.mode = mode;

        if mode == ToolMode::Click {
            self.selected = None;
        }

        self.pressed = None;
        *self.drag.borrow_mut() = None;
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Returns the side of a grid cell.
    ///
    /// # Returns
    ///
    /// The side, in pixels.
    pub fn get_cell_size(&self) -> u32 {
        self.cell_size
    }

    /// Sets the side of a grid cell.
    ///
    /// # Arguments
    ///
    /// * `cell_size` - The side, in pixels; at least 8.
    pub fn set_cell_size(&mut self, cell_size: u32) {
        self.cell_size = cell_size.max(8);
        self.changed();
    }

    /// Returns the height of a row in the list layout.
    ///
    /// # Returns
    ///
    /// The height, in pixels, lines not included.
    pub fn get_row_height(&self) -> u32 {
        self.row_height
    }

    /// Sets the height of a row in the list layout.
    ///
    /// # Arguments
    ///
    /// * `row_height` - The height, in pixels; at least 8.
    pub fn set_row_height(&mut self, row_height: u32) {
        self.row_height = row_height.max(8);
        self.changed();
    }

    /// Returns whether the cells and list rows have one-pixel lines around them.
    ///
    /// # Returns
    ///
    /// `true` if the lines are drawn.
    pub fn has_lines(&self) -> bool {
        self.lines
    }

    /// Sets whether the cells and list rows have one-pixel lines around them.
    ///
    /// # Arguments
    ///
    /// * `lines` - `false` to leave the lines out.
    pub fn set_lines(&mut self, lines: bool) {
        self.lines = lines;
        self.changed();
    }

    /// Returns the filter text.
    ///
    /// # Returns
    ///
    /// The text; empty when every item is shown.
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// Shows only the items whose name contains a text, ignoring case.  A header whose items are
    /// all hidden is hidden too.  The selection is kept, even when its item is hidden.
    ///
    /// # Arguments
    ///
    /// * `text` - The text; empty shows every item.
    pub fn set_filter(&mut self, text: &str) {
        if self.filter != text {
            self.filter = text.to_string();
            self.changed();
        }
    }

    /// Returns the selected item.
    ///
    /// # Returns
    ///
    /// Its index, or `None` when nothing is selected.  Always `None` in Click mode.
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Selects an item, or clears the selection, without posting an event.  Ignored in Click
    /// mode.
    ///
    /// # Arguments
    ///
    /// * `index` - The item's index, or `None`.
    ///
    /// # Returns
    ///
    /// `true` if the selection is now `index`; `false` for an index out of range, or in Click
    /// mode.
    pub fn set_selected(&mut self, index: Option<usize>) -> bool {
        if self.mode == ToolMode::Click || index.is_some_and(|i| i >= self.len()) {
            return false;
        }

        self.selected = index;
        self.cursor = index.or(self.cursor);
        self.set_invalidated(true);
        true
    }

    /// Returns the item the keyboard outline is on.
    ///
    /// # Returns
    ///
    /// Its index, or `None` before the palette has been pressed or focused.
    pub fn cursor(&self) -> Option<usize> {
        self.cursor
    }

    /// Returns the number of grid columns shown at the palette's width: as many as fit, at
    /// least 1.  A list has 1.
    ///
    /// # Returns
    ///
    /// The column count.
    pub fn columns(&self) -> u32 {
        self.columns_for(self.get_size().w)
    }

    /// Returns the size the palette's content takes at a width: its header rows and items, with
    /// their lines.
    ///
    /// # Arguments
    ///
    /// * `width` - The palette's width, in pixels.
    ///
    /// # Returns
    ///
    /// The size; the width is the grid's own width (or `width`, for a list).
    pub fn content_size(&self, width: u32) -> Size {
        let slots = self.slots_for(width);
        let height = slots.iter().map(|s| s.rect.y + s.rect.h as i32).max();

        size(
            self.content_width(width),
            height.map_or(0, |h| h.max(0) as u32),
        )
    }

    /// Returns the laid-out header rows and items at the palette's width, top to bottom.
    ///
    /// # Returns
    ///
    /// The slots, hidden items and headers left out.
    pub fn slots(&self) -> Vec<ToolSlot> {
        self.slots_for(self.get_size().w)
    }

    /// Returns the item at a point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, in the palette's coordinates.
    ///
    /// # Returns
    ///
    /// The item's index, or `None` over a header, a line between items, or empty space.
    pub fn item_at(&self, at: Point) -> Option<usize> {
        self.slots().into_iter().find_map(|slot| match slot.kind {
            SlotKind::Item(index) if inner(slot.rect).contains(at.x, at.y) => Some(index),
            _ => None,
        })
    }

    /// Returns where an item is drawn.
    ///
    /// # Arguments
    ///
    /// * `index` - The item's index.
    ///
    /// # Returns
    ///
    /// Its rectangle, lines included, in the palette's coordinates; `None` if the item is hidden
    /// or does not exist.
    pub fn item_rect(&self, index: usize) -> Option<Rect> {
        self.slots()
            .into_iter()
            .find(|slot| slot.kind == SlotKind::Item(index))
            .map(|slot| slot.rect)
    }

    /// Returns the drag image this palette shows while an item is dragged.
    ///
    /// # Returns
    ///
    /// Its ID, or `None` until a palette in Drag mode has been added to a window.
    pub fn drag_image(&self) -> Option<WidgetId> {
        self.drag_image
    }

    /// Notes that the items or their arrangement changed: refits the palette if it has no set
    /// size, keeps the keyboard outline on a shown item, and repaints.
    fn changed(&mut self) {
        let len = self.len();

        self.selected = self.selected.filter(|&i| i < len);
        self.cursor = self.cursor.filter(|&i| i < len);
        self.fit();
        self.set_invalidated(true);
    }

    /// Sizes the palette to its content, unless it was given a size since it last did.
    fn fit(&mut self) {
        if self.fitted != Some(self.get_size()) {
            self.fitted = None;
            return;
        }

        let width = match self.layout {
            ToolLayout::Grid { columns } => columns * self.cell_size + 1,
            ToolLayout::List => DEFAULT_LIST_WIDTH,
        };
        let content = self.content_size(width);

        let fitted = size(width, content.h);

        self.fitted = Some(fitted);
        self.set_size(fitted);
    }

    /// Returns the grid columns that fit a width.
    ///
    /// # Arguments
    ///
    /// * `width` - The palette's width.
    ///
    /// # Returns
    ///
    /// The count, at least 1; 1 for a list.
    fn columns_for(&self, width: u32) -> u32 {
        match self.layout {
            ToolLayout::Grid { .. } => (width.saturating_sub(1) / self.cell_size).max(1),
            ToolLayout::List => 1,
        }
    }

    /// Returns the width of the content at a palette width: the grid's columns and lines, or
    /// the full width for a list.
    ///
    /// # Arguments
    ///
    /// * `width` - The palette's width.
    ///
    /// # Returns
    ///
    /// The width, in pixels.
    fn content_width(&self, width: u32) -> u32 {
        match self.layout {
            ToolLayout::Grid { .. } => self.columns_for(width) * self.cell_size + 1,
            ToolLayout::List => width,
        }
    }

    /// Returns whether an item passes the filter.
    ///
    /// # Arguments
    ///
    /// * `item` - The item.
    ///
    /// # Returns
    ///
    /// `true` if it is shown.
    fn shown(&self, item: &ToolItem) -> bool {
        self.filter.is_empty()
            || item
                .name
                .to_lowercase()
                .contains(&self.filter.to_lowercase())
    }

    /// Lays out the shown headers and items at a width.  Neighbors share their one-pixel
    /// lines: a cell is `cell_size + 1` pixels square and the next starts `cell_size` pixels on.
    ///
    /// # Arguments
    ///
    /// * `width` - The palette's width.
    ///
    /// # Returns
    ///
    /// The slots, top to bottom.
    fn slots_for(&self, width: u32) -> Vec<ToolSlot> {
        let columns = self.columns_for(width);
        let full = self.content_width(width);
        let cell = self.cell_size;
        let mut slots = Vec::new();
        let (mut y, mut column, mut index, mut group) = (0i32, 0u32, 0usize, 0usize);

        for (position, entry) in self.entries.iter().enumerate() {
            match entry {
                Entry::Header(_) => {
                    let has_items = self.entries[position + 1..]
                        .iter()
                        .take_while(|e| matches!(e, Entry::Item(_)))
                        .any(|e| matches!(e, Entry::Item(item) if self.shown(item)));

                    if has_items {
                        if column > 0 {
                            y += cell as i32;
                            column = 0;
                        }

                        slots.push(ToolSlot {
                            kind: SlotKind::Header(group),
                            rect: Rect::new(0, y, full, HEADER_HEIGHT + 1),
                        });
                        y += HEADER_HEIGHT as i32;
                    }

                    group += 1;
                }
                Entry::Item(item) => {
                    if self.shown(item) {
                        let rect = match self.layout {
                            ToolLayout::Grid { .. } => {
                                let rect = Rect::new((column * cell) as i32, y, cell + 1, cell + 1);

                                column += 1;

                                if column == columns {
                                    column = 0;
                                    y += cell as i32;
                                }

                                rect
                            }
                            ToolLayout::List => {
                                // Rows without lines do not share one, so they do not overlap.
                                let line = u32::from(self.lines);
                                let rect = Rect::new(0, y, full, self.row_height + line);

                                y += self.row_height as i32;
                                rect
                            }
                        };

                        slots.push(ToolSlot {
                            kind: SlotKind::Item(index),
                            rect,
                        });
                    }

                    index += 1;
                }
            }
        }

        slots
    }

    /// Returns the shown item next to another, for an arrow key.
    ///
    /// Left and Right go to the previous and next item in order; Up and Down go to the nearest
    /// item in the row above or below.  With no item to start from, any key goes to the
    /// selected item if shown, or else the first.
    ///
    /// # Arguments
    ///
    /// * `from` - The item the outline is on.
    /// * `key` - The arrow key.
    ///
    /// # Returns
    ///
    /// The item to move to, or `None` if there is none that way.
    pub fn neighbor(&self, from: Option<usize>, key: Key) -> Option<usize> {
        let items: Vec<(usize, Rect)> = self
            .slots()
            .into_iter()
            .filter_map(|slot| match slot.kind {
                SlotKind::Item(index) => Some((index, slot.rect)),
                SlotKind::Header(_) => None,
            })
            .collect();
        let start = from.and_then(|f| items.iter().position(|(i, _)| *i == f));

        let Some(at) = start else {
            return self
                .selected
                .filter(|s| items.iter().any(|(i, _)| i == s))
                .or_else(|| items.first().map(|(i, _)| *i));
        };
        let here = items[at].1;

        match key {
            Key::Left => at.checked_sub(1).map(|p| items[p].0),
            Key::Right => items.get(at + 1).map(|(i, _)| *i),
            Key::Up | Key::Down => {
                let row = items
                    .iter()
                    .filter(|(_, r)| {
                        if key == Key::Up {
                            r.y < here.y
                        } else {
                            r.y > here.y
                        }
                    })
                    .map(|(_, r)| r.y);
                let row = if key == Key::Up { row.max() } else { row.min() }?;

                items
                    .iter()
                    .filter(|(_, r)| r.y == row)
                    .min_by_key(|(_, r)| (r.x - here.x).abs())
                    .map(|(i, _)| *i)
            }
            _ => None,
        }
    }

    /// Selects an item and reports it, if it was not already selected.
    ///
    /// # Arguments
    ///
    /// * `index` - The item.
    /// * `ctx` - Posts [`ToolSelectionChanged`] and emits `SelectionChanged`.
    fn select(&mut self, index: usize, ctx: &mut EventCtx) {
        if self.selected == Some(index) {
            return;
        }

        let id = self.get_id();

        self.selected = Some(index);
        self.set_invalidated(true);
        ctx.post(
            EventTarget::ApplicationOnly,
            ToolSelectionChanged { id, index },
        );
        ctx.emit(Event::SelectionChanged { id });
    }

    /// Activates an item: posts [`ToolActivated`] and emits `Activated`.
    ///
    /// # Arguments
    ///
    /// * `index` - The item.
    /// * `ctx` - Posts the events.
    fn activate(&mut self, index: usize, ctx: &mut EventCtx) {
        let id = self.get_id();

        ctx.post(EventTarget::ApplicationOnly, ToolActivated { id, index });
        ctx.emit(Event::Activated { id });
    }

    /// Handles a press on the palette.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, in the palette's coordinates.
    /// * `ctx` - Posts the events.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] if the press was on an item.
    fn press(&mut self, at: Point, ctx: &mut EventCtx) -> Propagation {
        let Some(index) = self.item_at(at) else {
            *self.drag.borrow_mut() = None;
            // Blanks the drag image's stale name.
            self.request_arrange_parts();
            return Propagation::Continue;
        };

        self.cursor = Some(index);
        self.pressed = Some(index);
        self.pressed_inside = true;
        self.set_invalidated(true);

        match self.mode {
            ToolMode::Select => self.select(index, ctx),
            ToolMode::Drag => {
                self.select(index, ctx);
                *self.drag.borrow_mut() = self.get_item(index).map(|item| ToolDrag {
                    palette: self.get_id(),
                    index,
                    name: item.name.clone(),
                });
                // The drag image's text is set in `sync_parts`.
                self.request_arrange_parts();
            }
            ToolMode::Click => {}
        }

        Propagation::Stop
    }

    /// Handles a key at the palette.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `ctx` - Posts the events.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the arrow keys, Space, and Return.
    fn key(&mut self, key: Key, ctx: &mut EventCtx) -> Propagation {
        match key {
            Key::Left | Key::Right | Key::Up | Key::Down => {
                if let Some(next) = self.neighbor(self.cursor, key) {
                    self.cursor = Some(next);
                    self.set_invalidated(true);
                }

                Propagation::Stop
            }
            Key::Char(' ') | Key::Return | Key::KpEnter => {
                let current = self.cursor.filter(|&c| self.item_rect(c).is_some());
                let Some(index) = current.or_else(|| self.neighbor(None, key)) else {
                    return Propagation::Stop;
                };

                self.cursor = Some(index);
                self.set_invalidated(true);

                match self.mode {
                    ToolMode::Select => self.select(index, ctx),
                    ToolMode::Click => self.activate(index, ctx),
                    ToolMode::Drag => {
                        self.select(index, ctx);
                        self.activate(index, ctx);
                    }
                }

                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }

    /// Returns whether an item is drawn inverted: selected, or pressed with the pointer still
    /// over it in Click mode.
    ///
    /// # Arguments
    ///
    /// * `index` - The item.
    ///
    /// # Returns
    ///
    /// `true` if inverted.
    fn is_inverted(&self, index: usize) -> bool {
        match self.mode {
            ToolMode::Click => self.pressed == Some(index) && self.pressed_inside,
            ToolMode::Select | ToolMode::Drag => self.selected == Some(index),
        }
    }

    /// Returns where a grid shows an item's color.
    ///
    /// # Arguments
    ///
    /// * `index` - The item.
    ///
    /// # Returns
    ///
    /// The swatch, its frame line included, or `None` if the item is not a color in a grid.
    fn grid_swatch(&self, index: usize) -> Option<Rect> {
        let ToolLayout::Grid { .. } = self.layout else {
            return None;
        };

        if !matches!(self.get_item(index)?.icon, ToolIcon::Color(_)) {
            return None;
        }

        let rect = self.item_rect(index)?;

        // Without the line shared with the next cell, so the gaps are even.
        Some(swatch_rect(Rect::new(
            rect.x,
            rect.y,
            self.cell_size,
            self.cell_size,
        )))
    }

    /// Paints an icon centered in a box.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `icon` - The icon.
    /// * `area` - The box.
    /// * `color` - The text color, for a text icon.
    /// * `inverted` - `true` to draw an image inverted.
    fn paint_icon(p: &mut dyn Painter, icon: &ToolIcon, area: Rect, color: Color, inverted: bool) {
        match icon {
            ToolIcon::Image(path) => {
                let Ok(found) = p.image_size(path) else {
                    return;
                };
                let fitted = size(found.w.min(area.w), found.h.min(area.h));
                let bounds = Rect::new(
                    area.x + ((area.w - fitted.w) / 2) as i32,
                    area.y + ((area.h - fitted.h) / 2) as i32,
                    fitted.w,
                    fitted.h,
                );
                // A missing image leaves the box empty; the name still shows as the tooltip.
                let _ = if inverted {
                    p.image_inverted(path, bounds)
                } else {
                    p.image(path, bounds)
                };
            }
            ToolIcon::Text(glyph) => {
                let style = text_style();
                let wide = p.text_width(&style, glyph).min(area.w);
                let tall = p.line_height(&style).min(area.h);

                p.text(
                    Rect::new(
                        area.x + ((area.w - wide) / 2) as i32,
                        area.y + ((area.h - tall) / 2) as i32,
                        wide,
                        tall,
                    ),
                    &style,
                    color,
                    glyph,
                );
            }
            ToolIcon::Color(swatch) => {
                let bounds = swatch_rect(area);

                p.fill_rect(bounds, *swatch);
                p.rect(bounds, INK);
            }
        }
    }
}

impl Widget for ToolPalette {
    /// Returns the palette's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the palette's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Gives the cache the palette as a composite, so it can register its drag source.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Gives the cache the palette as a composite, for changing.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }

    /// Describes the palette to a screen reader: a group whose value is the selected item's
    /// name (or the name under the keyboard outline in Click mode).
    ///
    /// # Returns
    ///
    /// The role and value.
    fn accessibility(&self) -> AccessInfo {
        let current = match self.mode {
            ToolMode::Click => self.cursor,
            ToolMode::Select | ToolMode::Drag => self.selected,
        };
        let value = current
            .and_then(|i| self.get_item(i))
            .map(|item| item.name.clone())
            .unwrap_or_default();

        AccessInfo::of(self, Role::Group).with_value(value)
    }

    /// Returns where the focus outline goes: inside the item under the keyboard outline.
    ///
    /// # Returns
    ///
    /// The rectangle, or `None` when no item is shown.
    fn focus_rect(&self) -> Option<Rect> {
        let index = self
            .cursor
            .filter(|&c| self.item_rect(c).is_some())
            .or_else(|| self.neighbor(None, Key::Right))?;
        if let Some(swatch) = self.grid_swatch(index) {
            // In the gap between the swatch and its selection frame.
            return Some(grown(swatch, 1));
        }

        let rect = self.item_rect(index)?;

        (rect.w > 4 && rect.h > 4)
            .then(|| Rect::new(rect.x + 2, rect.y + 2, rect.w - 4, rect.h - 4))
    }

    /// Returns whether the focus outline is on an inverted item, so it must be white.
    ///
    /// # Returns
    ///
    /// `true` if the item under the outline is drawn inverted.
    fn focus_on_dark(&self) -> bool {
        self.cursor
            .filter(|&c| self.item_rect(c).is_some())
            .or_else(|| self.neighbor(None, Key::Right))
            .is_some_and(|c| self.is_inverted(c) && self.grid_swatch(c).is_none())
    }

    /// Draws the palette flat: gray header rows, white cells or rows with one-pixel black lines,
    /// and the selected (or pressed) item inverted.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the palette.
    fn paint(&self, p: &mut dyn Painter) {
        let style = text_style();
        let line_height = p.line_height(&style);
        let items: Vec<&ToolItem> = self.items().collect();
        let groups = self.groups();

        paint::fill(p, self.get_color());

        for slot in self.slots() {
            let rect = slot.rect;
            let text_top = rect.y + (rect.h.saturating_sub(line_height) / 2) as i32;

            match slot.kind {
                SlotKind::Header(group) => {
                    p.fill_rect(rect, HEADER_FILL);
                    p.rect(rect, INK);
                    paint::text(
                        p,
                        Rect::new(
                            rect.x + TEXT_INSET,
                            text_top,
                            rect.w.saturating_sub(2 * TEXT_INSET as u32),
                            line_height,
                        ),
                        &style,
                        INK,
                        groups.get(group).copied().unwrap_or_default(),
                        Truncate::End,
                    );
                }
                SlotKind::Item(index) => {
                    let Some(item) = items.get(index) else {
                        continue;
                    };

                    if let Some(swatch) = self.grid_swatch(index) {
                        if self.lines {
                            p.fill_rect(inner(rect), BACKGROUND);
                            p.rect(rect, INK);
                        }

                        let cell = Rect::new(rect.x, rect.y, self.cell_size, self.cell_size);

                        Self::paint_icon(p, &item.icon, cell, INK, false);

                        if self.is_inverted(index) {
                            paint::border_rect(p, grown(swatch, 3), INK, 2);
                        }

                        continue;
                    }

                    let inverted = self.is_inverted(index);
                    let (fill, ink) = if inverted {
                        (INK, BACKGROUND)
                    } else {
                        (BACKGROUND, INK)
                    };
                    let face = if self.lines { inner(rect) } else { rect };

                    p.fill_rect(face, fill);

                    if self.lines {
                        p.rect(rect, INK);
                    }

                    match self.layout {
                        ToolLayout::Grid { .. } => {
                            Self::paint_icon(p, &item.icon, face, ink, inverted);
                        }
                        ToolLayout::List => {
                            let icon = Rect::new(face.x, face.y, ICON_COLUMN.min(face.w), face.h);
                            let name_x = face.x + ICON_COLUMN as i32 + TEXT_INSET;

                            Self::paint_icon(p, &item.icon, icon, ink, inverted);
                            paint::text(
                                p,
                                Rect::new(
                                    name_x,
                                    text_top,
                                    (rect.x + rect.w as i32 - name_x - TEXT_INSET).max(0) as u32,
                                    line_height,
                                ),
                                &style,
                                ink,
                                &item.name,
                                Truncate::End,
                            );
                        }
                    }
                }
            }
        }
    }

    /// Selects, activates, or starts dragging items under the pointer; keeps the tooltip on the
    /// item under the pointer (grid layout); moves the keyboard outline; and reports a drag that
    /// started from the palette.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Posts the palette's events and gives its window position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what the palette handled.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let origin = ctx.origin();
        let local = |at: Point| point(at.x - origin.x, at.y - origin.y);

        match event {
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } if self.is_enabled() => self.press(local(*position), ctx),
            Event::PointerMoved { position, .. } => {
                let under = self.item_at(local(*position));

                if let Some(pressed) = self.pressed {
                    let inside = under == Some(pressed);

                    if inside != self.pressed_inside {
                        self.pressed_inside = inside;
                        self.set_invalidated(true);
                    }
                }

                if matches!(self.layout, ToolLayout::Grid { .. }) {
                    let tip = under
                        .and_then(|i| self.get_item(i))
                        .map(|item| item.name.clone())
                        .unwrap_or_default();

                    if self.tooltip() != tip {
                        self.set_tooltip(&tip);
                    }
                }

                Propagation::Continue
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } => {
                // No item outlives its press: a drag starts before the release, and a palette
                // disabled after a press must not drag that item out later.
                *self.drag.borrow_mut() = None;

                let Some(pressed) = self.pressed.take() else {
                    return Propagation::Continue;
                };

                if self.mode == ToolMode::Click && self.pressed_inside {
                    self.activate(pressed, ctx);
                }

                self.pressed_inside = false;
                self.set_invalidated(true);
                Propagation::Stop
            }
            Event::KeyPressed { key, .. } if ctx.phase() == EventPhase::Target => {
                self.key(*key, ctx)
            }
            Event::FocusGained { .. } | Event::FocusLost { .. } => {
                self.set_invalidated(true);
                Propagation::Continue
            }
            Event::Engine(EngineEvent::DragStarted { source }) if *source == self.get_id() => {
                // The press became a drag, so it will never be released here.
                self.pressed = None;
                self.pressed_inside = false;

                let dragged = self.drag.borrow().as_ref().map(|d| d.index);

                if self.mode == ToolMode::Drag
                    && let Some(index) = dragged
                {
                    ctx.post(
                        EventTarget::ApplicationOnly,
                        ToolDragStarted {
                            id: self.get_id(),
                            index,
                        },
                    );
                }

                self.request_arrange_parts();
                Propagation::Continue
            }
            _ => Propagation::Continue,
        }
    }
}

impl Composite for ToolPalette {
    /// Adds no parts: the palette draws its items itself.
    ///
    /// # Arguments
    ///
    /// * `_parts` - Unused.
    fn build(&mut self, _parts: &mut PartsBuilder) {}

    /// Returns the parts: none.
    ///
    /// # Returns
    ///
    /// The empty part list.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the parts, for changing.
    ///
    /// # Returns
    ///
    /// The empty part list.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// In Drag mode, registers the palette as a drag source the first time, finds or adds the
    /// window's [`ToolDragImage`], and puts the pressed item's name on it.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `_ctx` - Unused.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        if self.mode != ToolMode::Drag {
            return;
        }

        let image = self
            .drag_image
            .filter(|&id| cache.get_as::<ToolDragImage>(id).is_some())
            .or_else(|| {
                cache
                    .children_of(ROOT_WIDGET_ID)
                    .iter()
                    .copied()
                    .find(|&id| cache.get_as::<ToolDragImage>(id).is_some())
            })
            .unwrap_or_else(|| cache.add_child(ROOT_WIDGET_ID, Box::new(ToolDragImage::new())));

        if self.drag_image != Some(image) {
            self.drag_image = Some(image);
            self.drag_registered = false;
        }

        if !self.drag_registered {
            let shared = Rc::clone(&self.drag);
            let source = DragSource::new(move || match shared.borrow().clone() {
                Some(drag) => DragPayload::new(drag),
                None => DragPayload::new(()),
            })
            .image(image);

            self.drag_registered = cache.set_drag_source(self.get_id(), source);
        }

        let name = self
            .drag
            .borrow()
            .as_ref()
            .map(|d| d.name.clone())
            .unwrap_or_default();

        if let Some(preview) = cache.get_as_mut::<ToolDragImage>(image) {
            preview.set_text(&name);
        }
    }
}

/// Returns a slot's face: its rectangle inside its one-pixel lines.
///
/// # Arguments
///
/// * `rect` - The slot's rectangle, lines included.
///
/// # Returns
///
/// The face.
fn inner(rect: Rect) -> Rect {
    Rect::new(
        rect.x + 1,
        rect.y + 1,
        rect.w.saturating_sub(2),
        rect.h.saturating_sub(2),
    )
}

/// Returns where a color swatch goes in a box: a centered square with room around it for the
/// selection frame, 22 pixels in a 30-pixel cell and 18 in a 24-pixel one.
///
/// # Arguments
///
/// * `area` - The box.
///
/// # Returns
///
/// The swatch, its one-pixel frame included.
fn swatch_rect(area: Rect) -> Rect {
    let side = area.w.min(area.h);
    let side = side - 2 * ((side + 4) / 8);

    Rect::new(
        area.x + ((area.w - side) / 2) as i32,
        area.y + ((area.h - side) / 2) as i32,
        side,
        side,
    )
}

/// Returns a rectangle grown on every side.
///
/// # Arguments
///
/// * `rect` - The rectangle.
/// * `by` - How far each side moves out, in pixels.
///
/// # Returns
///
/// The larger rectangle.
fn grown(rect: Rect, by: u32) -> Rect {
    Rect::new(
        rect.x - by as i32,
        rect.y - by as i32,
        rect.w + 2 * by,
        rect.h + 2 * by,
    )
}

/// Returns the style of names, header rows, and text icons.
///
/// # Returns
///
/// The default font at the palette's text size, left-aligned.
fn text_style() -> TextStyle {
    TextStyle::new(Font::default().with_size(TEXT_SIZE), INK, TextJustify::Left)
}

/// Callbacks for tool palette events, registered by palette ID.
///
/// For the standard events, the core `Engine::on_selection_change(palette, ..)` and
/// `Engine::on_activate(palette, ..)` also work; read [`ToolPalette::selected`] in them.
pub trait ToolPaletteCallbacks<S> {
    /// Registers a callback that runs each time an item is selected (Select and Drag modes).
    ///
    /// # Arguments
    ///
    /// * `id` - The palette.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the palette's ID, and
    ///   the item's index.
    fn on_tool_selected<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static;

    /// Registers a callback that runs each time an item is activated: clicked in Click mode, or
    /// Space or Return pressed on it in Click and Drag modes.
    ///
    /// # Arguments
    ///
    /// * `id` - The palette.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the palette's ID, and
    ///   the item's index.
    fn on_tool_activated<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static;

    /// Registers a callback that runs each time an item is dragged out (Drag mode).  The drop
    /// itself arrives at the drop target, with a [`ToolDrag`] payload.
    ///
    /// # Arguments
    ///
    /// * `id` - The palette.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the palette's ID, and
    ///   the item's index.
    fn on_drag_start<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static;
}

impl<S: 'static> ToolPaletteCallbacks<S> for Engine<S> {
    /// See [`ToolPaletteCallbacks::on_tool_selected`].
    ///
    /// # Arguments
    ///
    /// * `id` - The palette.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the palette's ID, and
    ///   the item's index.
    fn on_tool_selected<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static,
    {
        self.on_custom::<ToolSelectionChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.index);
            }
        });
    }

    /// See [`ToolPaletteCallbacks::on_tool_activated`].
    ///
    /// # Arguments
    ///
    /// * `id` - The palette.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the palette's ID, and
    ///   the item's index.
    fn on_tool_activated<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static,
    {
        self.on_custom::<ToolActivated, _>(move |state, ui, _source, activated| {
            if activated.id == id {
                callback(state, ui, id, activated.index);
            }
        });
    }

    /// See [`ToolPaletteCallbacks::on_drag_start`].
    ///
    /// # Arguments
    ///
    /// * `id` - The palette.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the palette's ID, and
    ///   the item's index.
    fn on_drag_start<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static,
    {
        self.on_custom::<ToolDragStarted, _>(move |state, ui, _source, started| {
            if started.id == id {
                callback(state, ui, id, started.index);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The eight drawing tools of the mockup, in a two-column grid.
    fn tools() -> ToolPalette {
        let mut palette = ToolPalette::new();

        for name in [
            "Arrow",
            "Pencil",
            "Line",
            "Rectangle",
            "Ellipse",
            "Filled Rectangle",
            "Text",
            "Label",
        ] {
            palette.add_item(ToolItem::text(name, &name[..1]));
        }

        palette
    }

    #[test]
    fn a_color_in_a_grid_is_a_square_with_its_outline_around_it() {
        let mut palette = ToolPalette::new()
            .item(ToolItem::color("Red", Color::RED))
            .item(ToolItem::text("Text", "A"));

        assert_eq!(palette.grid_swatch(0), Some(Rect::new(4, 4, 22, 22)));
        assert_eq!(palette.grid_swatch(1), None);

        palette.set_selected(Some(0));
        assert_eq!(palette.focus_rect(), Some(Rect::new(3, 3, 24, 24)));
        assert!(!palette.focus_on_dark());

        palette.set_layout(ToolLayout::List);
        assert_eq!(palette.grid_swatch(0), None);
        assert!(palette.focus_on_dark());
    }

    #[test]
    fn a_new_palette_fits_its_columns_and_rows() {
        let palette = tools();

        assert_eq!(palette.columns(), 2);
        assert_eq!(
            palette.get_size(),
            size(2 * DEFAULT_CELL_SIZE + 1, 4 * DEFAULT_CELL_SIZE + 1)
        );
        assert_eq!(palette.item_rect(3), Some(Rect::new(30, 30, 31, 31)));
    }

    #[test]
    fn the_grid_reflows_with_the_width() {
        let mut palette = tools();

        palette.set_size(size(4 * DEFAULT_CELL_SIZE + 1, 200));

        assert_eq!(palette.columns(), 4);
        assert_eq!(palette.item_rect(4), Some(Rect::new(0, 30, 31, 31)));

        palette.set_size(size(10, 200));
        assert_eq!(palette.columns(), 1);
    }

    #[test]
    fn headers_start_a_new_row_and_span_the_grid() {
        let palette = ToolPalette::new()
            .item(ToolItem::text("Arrow", "a"))
            .group("Shapes")
            .item(ToolItem::text("Line", "l"))
            .item(ToolItem::text("Box", "b"))
            .item(ToolItem::text("Oval", "o"));
        let slots = palette.slots();

        assert_eq!(slots[1].kind, SlotKind::Header(0));
        assert_eq!(slots[1].rect, Rect::new(0, 30, 61, HEADER_HEIGHT + 1));
        assert_eq!(palette.item_rect(1), Some(Rect::new(0, 50, 31, 31)));
        assert_eq!(palette.get_size().h, 50 + 2 * 30 + 1);
        assert_eq!(palette.groups(), vec!["Shapes"]);
    }

    #[test]
    fn the_filter_hides_items_and_empty_groups() {
        let mut palette = ToolPalette::new()
            .group("Basic")
            .item(ToolItem::text("Label", "Ab"))
            .item(ToolItem::text("Button", "B"))
            .group("Shapes")
            .item(ToolItem::text("Rectangle", "R"));

        palette.set_filter("BUT");

        let slots = palette.slots();

        assert_eq!(slots.len(), 2);
        assert_eq!(slots[0].kind, SlotKind::Header(0));
        assert_eq!(slots[1].kind, SlotKind::Item(1));
        assert!(palette.item_rect(2).is_none());
        assert_eq!(palette.filter(), "BUT");
    }

    #[test]
    fn a_list_has_one_item_per_row() {
        let palette = ToolPalette::new()
            .layout(ToolLayout::List)
            .group("Basic")
            .item(ToolItem::text("Label", "Ab"))
            .item(ToolItem::text("Button", "B"));

        assert_eq!(palette.columns(), 1);
        assert_eq!(
            palette.item_rect(1),
            Some(Rect::new(0, 20 + 26, DEFAULT_LIST_WIDTH, ROW_HEIGHT + 1))
        );
        assert_eq!(palette.get_size().w, DEFAULT_LIST_WIDTH);
    }

    #[test]
    fn a_list_without_lines_has_rows_of_its_own_height() {
        let palette = ToolPalette::new()
            .layout(ToolLayout::List)
            .lines(false)
            .row_height(20)
            .item(ToolItem::text("Label", "A"))
            .item(ToolItem::text("Button", "B"));

        assert!(!palette.has_lines());
        assert_eq!(palette.get_row_height(), 20);
        assert_eq!(
            palette.item_rect(1),
            Some(Rect::new(0, 20, DEFAULT_LIST_WIDTH, 20))
        );
        assert_eq!(palette.content_size(DEFAULT_LIST_WIDTH).h, 40);
        assert_eq!(palette.get_size().h, 40);
    }

    #[test]
    fn rows_are_at_least_eight_pixels_tall() {
        let mut palette = ToolPalette::new().layout(ToolLayout::List);

        assert!(palette.has_lines());
        assert_eq!(palette.get_row_height(), ROW_HEIGHT);

        palette.set_row_height(2);
        assert_eq!(palette.get_row_height(), 8);
    }

    #[test]
    fn items_are_found_inside_their_lines_only() {
        let palette = tools();

        assert_eq!(palette.item_at(point(45, 45)), Some(3));
        assert_eq!(palette.item_at(point(30, 45)), None);
        assert_eq!(palette.item_at(point(200, 45)), None);
    }

    #[test]
    fn arrow_keys_move_through_the_grid() {
        let palette = tools();

        assert_eq!(palette.neighbor(None, Key::Down), Some(0));
        assert_eq!(palette.neighbor(Some(0), Key::Right), Some(1));
        assert_eq!(palette.neighbor(Some(1), Key::Down), Some(3));
        assert_eq!(palette.neighbor(Some(3), Key::Up), Some(1));
        assert_eq!(palette.neighbor(Some(0), Key::Up), None);
        assert_eq!(palette.neighbor(Some(0), Key::Left), None);
        assert_eq!(palette.neighbor(Some(7), Key::Right), None);
        assert_eq!(palette.neighbor(Some(6), Key::Down), None);
    }

    #[test]
    fn selection_is_range_checked_and_click_mode_has_none() {
        let mut palette = tools();

        assert!(palette.set_selected(Some(2)));
        assert_eq!(palette.selected(), Some(2));
        assert!(!palette.set_selected(Some(99)));

        palette.set_mode(ToolMode::Click);
        assert_eq!(palette.selected(), None);
        assert!(!palette.set_selected(Some(1)));
    }

    #[test]
    fn names_are_read_in_any_case() {
        assert_eq!(
            ToolLayout::from_name("GRID", 3),
            Some(ToolLayout::Grid { columns: 3 })
        );
        assert_eq!(ToolLayout::from_name("list", 3), Some(ToolLayout::List));
        assert_eq!(ToolLayout::from_name("table", 3), None);
        assert_eq!(ToolMode::from_name("Drag"), Some(ToolMode::Drag));
        assert_eq!(ToolMode::from_name("click"), Some(ToolMode::Click));
        assert_eq!(ToolMode::from_name("hover"), None);
    }

    #[test]
    fn the_focus_outline_color_follows_the_item_it_is_drawn_on() {
        let mut palette = tools();

        palette.set_selected(Some(0));
        palette.cursor = Some(0);
        assert!(palette.focus_on_dark());

        // Arrow is filtered out, so the outline moves to Rectangle, which is not inverted.
        palette.set_filter("rect");
        assert_eq!(palette.focus_rect(), Some(Rect::new(2, 2, 27, 27)));
        assert!(!palette.focus_on_dark());
    }

    #[test]
    fn leaving_drag_mode_forgets_the_dragged_item() {
        let mut palette = tools().mode(ToolMode::Drag);

        *palette.drag.borrow_mut() = Some(ToolDrag {
            palette: 0,
            index: 1,
            name: "Pencil".into(),
        });
        palette.set_mode(ToolMode::Select);

        assert!(palette.drag.borrow().is_none());
    }

    #[test]
    fn clearing_removes_items_and_selection() {
        let mut palette = tools();

        palette.set_selected(Some(1));
        palette.clear();

        assert!(palette.is_empty());
        assert_eq!(palette.selected(), None);
        assert_eq!(palette.get_size().h, 0);
    }
}
