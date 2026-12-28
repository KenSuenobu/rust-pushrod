// Terminal View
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

//! # Terminal view
//!
//! The screen of a terminal: a grid of cells, each a character with its colors and attributes,
//! a cursor, a selection that can be copied, and the lines that scrolled off the top.
//!
//! `TerminalView` draws cells; it does not read escape sequences.  A terminal emulator (or any
//! code that has colored text to show, such as a build runner) keeps the terminal's state and
//! tells the view which cells changed.  The view is a [`Composite`] with one part, the
//! `"scroll"` bar (a standard `ScrollBar`).
//!
//! ```text
//!   ┌──────────────────────────────────┬─┐
//!   │$ cargo build                     │▲│   cells: character, colors, bold, italic,
//!   │   Compiling contact-dialog v0.1.0│█│   underline, inverse, dim
//!   │warning: unused variable `count`  │█│
//!   │$ █                               │▼│   cursor: block, bar, or underline
//!   └──────────────────────────────────┴─┘
//! ```
//!
//! - **Cells** are written with [`TerminalView::put_text`], [`TerminalView::set_cell`], and
//!   [`TerminalView::set_row`].  A [`Cell`] has a character, the combining marks on it, and a
//!   [`CellStyle`]: foreground and background colors and [`CellAttributes`].  A wide character
//!   (a CJK ideograph, a full-width form) takes two columns.
//! - **The cursor** ([`TerminalView::set_cursor`]) is a block, a bar, or an underline
//!   ([`CursorStyle`]), and can blink.  Without the keyboard focus it is a hollow box.
//! - **Scrollback**: [`TerminalView::scroll_up`] moves the top rows of the screen into the
//!   scrollback, which the wheel, the scroll bar, and Shift+PageUp and Shift+PageDown show.
//!   A view that is scrolled back stays on the same lines while output arrives.
//! - **Selecting and copying**: dragging selects by character, a double-click a word, and a
//!   triple-click a line; dragging on after either adds whole words or lines, and Shift-click
//!   extends.  Ctrl+Shift+C, Ctrl+Insert, or Ctrl+C while something is selected copies the
//!   text and posts [`TextCopied`].
//! - **Drawing**: the view works out the drawing calls of a line once and keeps them until the
//!   line, or the selection or cursor on it, changes; a frame in which nothing changed draws
//!   nothing.  Neighboring cells of one color become one rectangle and one piece of text, so a
//!   200 by 60 screen under heavy output stays well inside a frame.
//!
//! Every key the view does not use is left for the application, which sends it to its emulator
//! (see `Engine::on_key_press`).
//!
//! ```mermaid
//! flowchart LR
//!     Emulator["Emulator, or any<br/>source of colored text"] -- "put_text, set_cell,<br/>scroll_up, set_cursor" --> View["TerminalView"]
//!     View -- "changed lines only" --> Plans["Drawing calls<br/>kept for each line"]
//!     Plans --> Painter["Painter<br/>(glyph atlas)"]
//!     View -- "TextCopied,<br/>SelectionChanged" --> App["Application"]
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::color::Color;
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::terminal_view::{
//!     CellAttributes, CellStyle, TerminalView, TerminalViewCallbacks,
//! };
//!
//! let mut engine: Engine<Vec<String>> = Engine::new(size(700, 440), 30);
//! let terminal = engine.add_widget(TerminalView::new(80, 24));
//!
//! engine.on_copy(terminal, |copied, _ui, _id, text| copied.push(text.to_string()));
//!
//! let view = engine.widgets().get_as_mut::<TerminalView>(terminal).unwrap();
//! let bold = CellStyle::new()
//!     .foreground(Color::RGB(40, 110, 50))
//!     .attributes(CellAttributes::BOLD);
//! let next = view.put_text(0, 0, "Finished", bold);
//!
//! view.put_text(0, next, " dev in 2.41s", CellStyle::new());
//! view.set_cursor(1, 0);
//!
//! assert_eq!(view.row_text(0), "Finished dev in 2.41s");
//! ```

mod draw;
mod grid;
mod selection;

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle};
use pushrod::registry::{EventInfo, PayloadField};
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use pushrod_widgets::scroll_bar::{DEFAULT_THICKNESS, ScrollBar};

use draw::{FACE_BOLD, FACE_ITALIC, LineLook, LinePlan};
use grid::Grid;
use selection::{Place, Selection, Unit};

pub use grid::{Cell, CellAttributes, CellStyle};

/// The lines kept above the screen unless [`TerminalView::scrollback`] says otherwise.
pub const DEFAULT_SCROLLBACK: usize = 1000;

/// The columns of a view made from a registry or form that names none.
pub(crate) const DEFAULT_COLUMNS: usize = 80;

/// The rows of a view made from a registry or form that names none.
pub(crate) const DEFAULT_ROWS: usize = 24;

/// The width of the frame around the cells, in pixels.
const FRAME: u32 = 1;

/// The space between the frame and the cells, in pixels.
const PADDING: u32 = 2;

/// The font size of the cells.
const FONT_SIZE: u16 = 13;

/// The thickness of a bar or underline cursor, in pixels.
const CURSOR_THICKNESS: u32 = 2;

/// How long a blinking cursor stays shown, and then hidden.
const BLINK: Duration = Duration::from_millis(500);

/// How many lines one wheel step scrolls.
const WHEEL_LINES: f32 = 3.0;

/// Ten of a wide letter: measured to learn whether the font's letters are one cell wide.
const WIDE_PROBE: &str = "MMMMMMMMMM";

/// Ten of a narrow letter: measured to learn whether the font is monospaced.
const NARROW_PROBE: &str = "iiiiiiiiii";

/// The events a terminal view emits, for the registry.
pub const TERMINAL_VIEW_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "TextCopied",
        "The selected text was copied to the clipboard.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("text", "String"),
        ],
    )
    .default_event()
    .with_callback("on_copy"),
    EventInfo::new(
        "SelectionChanged",
        "The mouse selected other text, or none.",
        EventKind::SelectionChanged,
        &[],
    ),
];

/// Payload of the custom event posted when the selected text is copied.  Receive it with
/// [`TerminalViewCallbacks::on_copy`], or with `Engine::on_custom::<TextCopied, _>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextCopied {
    /// The terminal view.
    pub id: WidgetId,
    /// The text that went to the clipboard.
    pub text: String,
}

/// The shape of the cursor while the view has the keyboard focus.  Without the focus, the
/// cursor is a hollow box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CursorStyle {
    /// The whole cell, inverted.
    #[default]
    Block,
    /// A vertical bar at the left of the cell.
    Bar,
    /// A line under the cell.
    Underline,
}

impl CursorStyle {
    /// Finds a style by its name.
    ///
    /// # Arguments
    ///
    /// * `name` - `block`, `bar`, or `underline`.
    ///
    /// # Returns
    ///
    /// The style, or `None` for any other name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "block" => Some(CursorStyle::Block),
            "bar" => Some(CursorStyle::Bar),
            "underline" => Some(CursorStyle::Underline),
            _ => None,
        }
    }
}

/// Returns a color of the 256-color palette terminals share, for an emulator that gives colors
/// by number.
///
/// # Arguments
///
/// * `index` - The color's number: 0 to 7 are black, red, green, yellow, blue, magenta, cyan,
///   and white; 8 to 15 their bright versions; 16 to 231 a 6 by 6 by 6 color cube; and 232 to
///   255 grays from dark to light.
///
/// # Returns
///
/// The color.
///
/// # Examples
///
/// ```rust
/// use pushrod::color::Color;
/// use pushrod_extra_widgets::terminal_view::ansi_color;
///
/// assert_eq!(ansi_color(1), Color::RGB(205, 0, 0));
/// assert_eq!(ansi_color(196), Color::RGB(255, 0, 0));
/// assert_eq!(ansi_color(232), Color::RGB(8, 8, 8));
/// ```
pub fn ansi_color(index: u8) -> Color {
    const BASE: [(u8, u8, u8); 16] = [
        (0, 0, 0),
        (205, 0, 0),
        (0, 205, 0),
        (205, 205, 0),
        (0, 0, 238),
        (205, 0, 205),
        (0, 205, 205),
        (229, 229, 229),
        (127, 127, 127),
        (255, 0, 0),
        (0, 255, 0),
        (255, 255, 0),
        (92, 92, 255),
        (255, 0, 255),
        (0, 255, 255),
        (255, 255, 255),
    ];
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];

    match index {
        0..=15 => {
            let (r, g, b) = BASE[usize::from(index)];

            Color::RGB(r, g, b)
        }
        16..=231 => {
            let cube = usize::from(index - 16);

            Color::RGB(LEVELS[cube / 36], LEVELS[cube / 6 % 6], LEVELS[cube % 6])
        }
        _ => {
            let gray = 8 + 10 * (index - 232);

            Color::RGB(gray, gray, gray)
        }
    }
}

/// A selection the mouse is making.
#[derive(Debug, Clone, Copy)]
struct Drag {
    /// The cell the button went down on.
    anchor: Place,
    /// What the selection grows by.
    unit: Unit,
    /// What was selected before the button went down.
    before: Option<Selection>,
}

/// The drawing calls of the lines drawn last, by the lines' stamps.
#[derive(Debug, Default)]
struct PlanCache {
    /// For each line in view at the last painting: what decided its look, and its calls.
    plans: HashMap<u64, (LineLook, LinePlan)>,
    /// How many lines had their calls worked out since the view was made.
    built: u64,
}

/// A grid of terminal cells with a cursor, a selection, and scrollback.  See the
/// [module documentation](self).
#[derive(Debug)]
pub struct TerminalView {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The parts: only `"scroll"`.
    parts: PartList,
    /// The screen and the scrollback.
    grid: Grid,
    /// The cursor's row and column on the screen.
    cursor: (usize, usize),
    /// The cursor's shape while the view has the focus.
    cursor_style: CursorStyle,
    /// Whether the cursor is drawn at all.
    cursor_visible: bool,
    /// Whether the cursor blinks while the view has the focus.
    blinking: bool,
    /// Whether a blinking cursor is in the shown half of its blink.
    blink_on: bool,
    /// How long the cursor has been in this half of its blink.
    blink: Duration,
    /// Whether a tick was asked for, to blink.
    ticking: bool,
    /// Whether the view has the keyboard focus.
    focused: bool,
    /// The selected cells.
    selection: Option<Selection>,
    /// The selection being made with the mouse.
    drag: Option<Drag>,
    /// How many lines the view is scrolled back from the screen.
    offset: usize,
    /// The font of plain cells.
    font: Font,
    /// The size of a cell, in pixels.
    cell: Size,
    /// Whether the user moved the scroll bar since it was last read.
    scroll_moved: bool,
    /// The part of a wheel step not yet scrolled.
    wheel: f32,
    /// The drawing calls of the lines in view.
    plans: RefCell<PlanCache>,
}

impl TerminalView {
    /// Creates a view of empty cells, sized to show them all, with a steady block cursor in the
    /// top left-hand corner and [`DEFAULT_SCROLLBACK`] lines of scrollback.
    ///
    /// # Arguments
    ///
    /// * `columns` - The width of the screen, in columns (at least 1).
    /// * `rows` - The height of the screen, in rows (at least 1).
    ///
    /// # Returns
    ///
    /// The new view.
    pub fn new(columns: usize, rows: usize) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(1, 1));

        core.set_event_mask(
            EventMask::KEYBOARD
                | EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::SCROLL
                | EventMask::FOCUS
                | EventMask::TIMER,
        );

        let font = Font::default().with_size(FONT_SIZE);
        let mut view = Self {
            core,
            parts: PartList::new(),
            grid: Grid::new(columns, rows, DEFAULT_SCROLLBACK),
            cursor: (0, 0),
            cursor_style: CursorStyle::Block,
            cursor_visible: true,
            blinking: false,
            blink_on: true,
            blink: Duration::ZERO,
            ticking: false,
            focused: false,
            selection: None,
            drag: None,
            offset: 0,
            cell: Self::cell_for(&font),
            font,
            scroll_moved: false,
            wheel: 0.0,
            plans: RefCell::new(PlanCache::default()),
        };

        view.set_behavior(Behavior::FOCUSABLE);
        view.set_size(view.grid_size());
        view
    }

    /// Sets the view's position, relative to its parent.
    ///
    /// # Arguments
    ///
    /// * `x` - Left edge.
    /// * `y` - Top edge.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the view's size, which need not be the size of its screen: a smaller view shows the
    /// bottom rows and the first columns, and a larger one leaves space.
    ///
    /// # Arguments
    ///
    /// * `width` - The width, in pixels.
    /// * `height` - The height, in pixels.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets the most lines kept above the screen.
    ///
    /// # Arguments
    ///
    /// * `lines` - The limit; 0 keeps none.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn scrollback(mut self, lines: usize) -> Self {
        self.set_scrollback(lines);
        self
    }

    /// Sets the font of the cells, and the cell size that goes with its size.  The view is not
    /// resized.
    ///
    /// # Arguments
    ///
    /// * `font` - The font; see [`TerminalView::set_font`].
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn font(mut self, font: Font) -> Self {
        self.set_font(font);
        self
    }

    /// Sets the size of a cell.  The view is not resized.
    ///
    /// # Arguments
    ///
    /// * `width` - The width of a cell, in pixels (at least 1).
    /// * `height` - The height of a cell, in pixels (at least 1).
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn cell_size(mut self, width: u32, height: u32) -> Self {
        self.set_cell_size(width, height);
        self
    }

    /// Sets the cursor's shape.
    ///
    /// # Arguments
    ///
    /// * `style` - The shape.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn cursor_style(mut self, style: CursorStyle) -> Self {
        self.set_cursor_style(style);
        self
    }

    /// Sets whether the cursor blinks while the view has the focus.
    ///
    /// # Arguments
    ///
    /// * `blinking` - `true` to blink.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn blinking(mut self, blinking: bool) -> Self {
        self.set_cursor_blinking(blinking);
        self
    }

    /// Returns the width of the screen.
    ///
    /// # Returns
    ///
    /// The number of columns.
    pub fn columns(&self) -> usize {
        self.grid.columns()
    }

    /// Returns the height of the screen.
    ///
    /// # Returns
    ///
    /// The number of rows.
    pub fn rows(&self) -> usize {
        self.grid.rows()
    }

    /// Changes the size of the screen, in cells; the view keeps its size in pixels.  Nothing is
    /// reflowed: the emulator writes the rows again.  A shorter screen keeps its bottom rows and
    /// the others become scrollback; a taller one gets empty rows at the bottom.  The selection
    /// is dropped, and the cursor stays on the screen.
    ///
    /// # Arguments
    ///
    /// * `columns` - The width, in columns (at least 1).
    /// * `rows` - The height, in rows (at least 1).
    pub fn resize_grid(&mut self, columns: usize, rows: usize) {
        self.grid.resize(columns, rows);
        self.cursor = (
            self.cursor.0.min(self.grid.rows() - 1),
            self.cursor.1.min(self.grid.columns() - 1),
        );
        self.selection = None;
        self.drag = None;
        self.changed();
    }

    /// Returns the size, in pixels, at which the view shows exactly its screen.
    ///
    /// # Returns
    ///
    /// The size: the cells, the frame, and the scroll bar.
    pub fn grid_size(&self) -> Size {
        size(
            self.grid.columns() as u32 * self.cell.w + FRAME + 2 * PADDING + DEFAULT_THICKNESS,
            self.grid.rows() as u32 * self.cell.h + 2 * (FRAME + PADDING),
        )
    }

    /// Sets the font of the cells, and the cell size that goes with its size: six tenths of the
    /// font size wide, as monospaced fonts are, and a third taller than the font size.  The
    /// view is not resized.
    ///
    /// Use a monospaced font, registered with the engine's fonts.  Pushrod's built-in font is
    /// not monospaced; with it, or any font whose letters are not exactly one cell wide, each
    /// character is centered in its cell.  Bold and italic cells use the same family in that
    /// style.
    ///
    /// # Arguments
    ///
    /// * `font` - The font.
    pub fn set_font(&mut self, font: Font) {
        self.cell = Self::cell_for(&font);
        self.font = font;
        self.changed();
    }

    /// Returns the font of the cells.
    ///
    /// # Returns
    ///
    /// The font.
    pub fn get_font(&self) -> &Font {
        &self.font
    }

    /// Sets the size of a cell, for a font whose letters are not six tenths of its size wide.
    /// The view is not resized.
    ///
    /// # Arguments
    ///
    /// * `width` - The width of a cell, in pixels (at least 1).
    /// * `height` - The height of a cell, in pixels (at least 1).
    pub fn set_cell_size(&mut self, width: u32, height: u32) {
        self.cell = size(width.max(1), height.max(1));
        self.changed();
    }

    /// Returns the size of a cell.
    ///
    /// # Returns
    ///
    /// The width and height, in pixels.
    pub fn get_cell_size(&self) -> Size {
        self.cell
    }

    /// Puts a cell on the screen.  A wide cell also takes the next column, and one that would
    /// start in the last column is left out.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, the top one being 0.
    /// * `column` - The column, the left one being 0.
    /// * `cell` - The cell.
    ///
    /// # Returns
    ///
    /// `false`, and nothing changes, if the place is not on the screen.
    pub fn set_cell(&mut self, row: usize, column: usize, cell: Cell) -> bool {
        let set = self.grid.set_cell(row, column, cell);

        if set {
            self.row_changed(row);
        }

        set
    }

    /// Writes text on a row of the screen, one cell for each character: two for a wide one,
    /// and none for a combining mark, which joins the character before it.  Text past the last
    /// column is left out; wrapping is the emulator's work.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, the top one being 0.
    /// * `column` - The first column to write.
    /// * `text` - The text.  A control character is written as a space.
    /// * `style` - The colors and attributes of every cell written.
    ///
    /// # Returns
    ///
    /// The column after the last one written, to go on from.
    pub fn put_text(&mut self, row: usize, column: usize, text: &str, style: CellStyle) -> usize {
        let next = self.grid.put_text(row, column, text, style);

        self.row_changed(row);
        next
    }

    /// Replaces a row of the screen.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, the top one being 0.
    /// * `cells` - The row's cells, from the first column on; the rest of the row is empty.
    ///   A wide cell takes two columns.  Cells past the last column are left out.
    pub fn set_row(&mut self, row: usize, cells: impl IntoIterator<Item = Cell>) {
        self.grid.set_row(row, cells);
        self.row_changed(row);
    }

    /// Empties a row of the screen.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, the top one being 0.
    pub fn clear_row(&mut self, row: usize) {
        self.grid.clear_row(row);
        self.row_changed(row);
    }

    /// Empties the screen.  The scrollback and the cursor stay; the selection is dropped.
    pub fn clear(&mut self) {
        self.grid.clear_screen();
        self.selection = None;
        self.changed();
    }

    /// Drops every line above the screen, and shows the screen.
    pub fn clear_scrollback(&mut self) {
        self.grid.clear_scrollback();
        self.offset = 0;
        self.forget_lost_selection();
        self.changed();
    }

    /// Says whether a row goes on in the next one, because the emulator wrapped a long line.
    /// Copying joins such rows without a line break, and a triple-click selects them together.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, the top one being 0.
    /// * `wrapped` - `true` if the row goes on in the next one.
    pub fn set_row_wrapped(&mut self, row: usize, wrapped: bool) {
        self.grid.set_wrapped(row, wrapped);
    }

    /// Scrolls the screen up, as a line feed on the last row does: the top rows become
    /// scrollback, and empty rows come in at the bottom.  Scrollback past the limit is dropped.
    /// A view that is scrolled back stays on the lines it shows.
    ///
    /// # Arguments
    ///
    /// * `count` - How many rows.
    pub fn scroll_up(&mut self, count: usize) {
        self.grid.scroll_up(count);

        if self.offset > 0 {
            self.offset = (self.offset + count).min(self.max_offset());
        }

        self.forget_lost_selection();
        self.changed();
    }

    /// Returns a cell of the screen.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, the top one being 0.
    /// * `column` - The column, the left one being 0.
    ///
    /// # Returns
    ///
    /// The cell, or `None` if the place is not on the screen.
    pub fn get_cell(&self, row: usize, column: usize) -> Option<&Cell> {
        let line = self.grid.row(row)?;

        (column < self.grid.columns()).then(|| line.cell(column))
    }

    /// Returns the text of a row of the screen.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, the top one being 0.
    ///
    /// # Returns
    ///
    /// The text, without the spaces at its end; empty for a row that is not on the screen.
    pub fn row_text(&self, row: usize) -> String {
        self.grid.row_text(row)
    }

    /// Changes the most lines kept above the screen, dropping the oldest at once if there are
    /// more.
    ///
    /// # Arguments
    ///
    /// * `lines` - The limit; 0 keeps none.
    pub fn set_scrollback(&mut self, lines: usize) {
        self.grid.set_scrollback_limit(lines);
        self.offset = self.offset.min(self.max_offset());
        self.forget_lost_selection();
        self.changed();
    }

    /// Returns the most lines kept above the screen.
    ///
    /// # Returns
    ///
    /// The limit.
    pub fn get_scrollback(&self) -> usize {
        self.grid.scrollback_limit()
    }

    /// Returns how many lines are kept above the screen now.
    ///
    /// # Returns
    ///
    /// The count, never more than [`TerminalView::get_scrollback`].
    pub fn scrollback_len(&self) -> usize {
        self.grid.scrollback_len()
    }

    /// Returns how far the view is scrolled back.
    ///
    /// # Returns
    ///
    /// The number of lines above the screen's bottom that the view's last row shows; 0 while
    /// the view shows the screen.
    pub fn scroll_offset(&self) -> usize {
        self.offset.min(self.max_offset())
    }

    /// Scrolls the view back into the scrollback, or forward to the screen.
    ///
    /// # Arguments
    ///
    /// * `lines` - How many lines back from the screen; 0 shows the screen.  More than there
    ///   are shows the oldest lines.
    pub fn set_scroll_offset(&mut self, lines: usize) {
        self.offset = lines.min(self.max_offset());
        self.changed();
    }

    /// Moves the cursor.  A blinking cursor is shown at once.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, the top one being 0; past the last row is the last row.
    /// * `column` - The column, the left one being 0; past the last column is the last column.
    pub fn set_cursor(&mut self, row: usize, column: usize) {
        self.cursor = (
            row.min(self.grid.rows() - 1),
            column.min(self.grid.columns() - 1),
        );
        self.blink_on = true;
        self.blink = Duration::ZERO;
        self.set_invalidated(true);
    }

    /// Returns where the cursor is.
    ///
    /// # Returns
    ///
    /// The row and the column.
    pub fn get_cursor(&self) -> (usize, usize) {
        self.cursor
    }

    /// Sets the cursor's shape.
    ///
    /// # Arguments
    ///
    /// * `style` - The shape.
    pub fn set_cursor_style(&mut self, style: CursorStyle) {
        self.cursor_style = style;
        self.set_invalidated(true);
    }

    /// Returns the cursor's shape.
    ///
    /// # Returns
    ///
    /// The shape drawn while the view has the focus.
    pub fn get_cursor_style(&self) -> CursorStyle {
        self.cursor_style
    }

    /// Shows or hides the cursor, as programs that draw their own do.
    ///
    /// # Arguments
    ///
    /// * `visible` - `false` to hide it.
    pub fn set_cursor_visible(&mut self, visible: bool) {
        self.cursor_visible = visible;
        self.set_invalidated(true);
    }

    /// Returns whether the cursor is shown.
    ///
    /// # Returns
    ///
    /// `false` if it was hidden with [`TerminalView::set_cursor_visible`].
    pub fn is_cursor_visible(&self) -> bool {
        self.cursor_visible
    }

    /// Sets whether the cursor blinks while the view has the focus.  It never blinks while the
    /// system asks for reduced motion.
    ///
    /// # Arguments
    ///
    /// * `blinking` - `true` to blink.
    pub fn set_cursor_blinking(&mut self, blinking: bool) {
        self.blinking = blinking;
        self.blink_on = true;
        self.blink = Duration::ZERO;
        self.set_invalidated(true);
    }

    /// Returns whether the cursor blinks while the view has the focus.
    ///
    /// # Returns
    ///
    /// `true` if it does.
    pub fn is_cursor_blinking(&self) -> bool {
        self.blinking
    }

    /// Returns the selected text: what copying puts on the clipboard.  Rows are joined with a
    /// line break, except where [`TerminalView::set_row_wrapped`] says a row goes on in the
    /// next; the spaces after a row's text and the empty rows at the end are left out.
    ///
    /// # Returns
    ///
    /// The text, or `None` if nothing is selected.
    pub fn selected_text(&self) -> Option<String> {
        self.selection?
            .text(&self.grid)
            .filter(|text| !text.is_empty())
    }

    /// Selects every line: the scrollback and the screen.
    pub fn select_all(&mut self) {
        let first = self.grid.first_number();

        self.selection = Some(Selection {
            unit: Unit::Line,
            anchor: Place {
                line: first,
                column: 0,
            },
            active: Place {
                line: first + self.grid.len() as u64 - 1,
                column: 0,
            },
        });
        self.set_invalidated(true);
    }

    /// Selects nothing.
    pub fn clear_selection(&mut self) {
        self.selection = None;
        self.drag = None;
        self.set_invalidated(true);
    }

    /// Returns the part of the view that holds the scroll bar.
    ///
    /// # Returns
    ///
    /// The scroll bar's ID, or `None` before the view is added to a window.
    pub fn scroll_bar(&self) -> Option<WidgetId> {
        self.parts.get("scroll")
    }

    /// Returns where a cell of the screen is drawn, for placing something at it: an input
    /// method's window at the cursor, or a menu at a word.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, the top one being 0.
    /// * `column` - The column, the left one being 0.
    ///
    /// # Returns
    ///
    /// The cell's rectangle, relative to the view, or `None` if the cell is not on the screen,
    /// or not in view because the view is scrolled back or too small.
    pub fn cell_rect(&self, row: usize, column: usize) -> Option<Rect> {
        if row >= self.grid.rows() || column >= self.grid.columns() {
            return None;
        }

        let shown = (self.grid.scrollback_len() + row).checked_sub(self.top())?;

        (shown < self.view_rows()).then(|| {
            Rect::new(
                (FRAME + PADDING) as i32 + (column as u32 * self.cell.w) as i32,
                (FRAME + PADDING) as i32 + (shown as u32 * self.cell.h) as i32,
                self.cell.w,
                self.cell.h,
            )
        })
    }

    /// Returns the cell size that goes with a font.
    ///
    /// # Arguments
    ///
    /// * `font` - The font.
    ///
    /// # Returns
    ///
    /// Six tenths of the font size wide, rounded, and a third taller than the font size.
    fn cell_for(font: &Font) -> Size {
        let points = u32::from(font.size()).max(1);

        size((points * 3 + 2) / 5, points + points / 3)
    }

    /// Notes that what is shown has changed.
    fn changed(&mut self) {
        self.set_invalidated(true);
        self.request_arrange_parts();
    }

    /// Notes that a row of the screen changed.  A selection that holds the row is dropped,
    /// since its text is no longer what was selected.
    ///
    /// # Arguments
    ///
    /// * `row` - The row.
    fn row_changed(&mut self, row: usize) {
        if let Some(selection) = self.selection {
            let number = self.grid.screen_number() + row as u64;
            let held = selection
                .range(&self.grid)
                .is_none_or(|(first, last)| (first.line..=last.line).contains(&number));

            if held {
                self.selection = None;
                self.drag = None;
            }
        }

        self.set_invalidated(true);
    }

    /// Drops a selection whose lines are all gone from the scrollback.
    fn forget_lost_selection(&mut self) {
        if self
            .selection
            .is_some_and(|selection| selection.range(&self.grid).is_none())
        {
            self.selection = None;
            self.drag = None;
        }
    }

    /// Returns how many rows of cells fit in the view.
    ///
    /// # Returns
    ///
    /// The count: at least 1, and never more than the screen has.
    fn view_rows(&self) -> usize {
        let room = self.get_size().h.saturating_sub(2 * (FRAME + PADDING));

        ((room / self.cell.h) as usize).clamp(1, self.grid.rows())
    }

    /// Returns how far back the view can scroll.
    ///
    /// # Returns
    ///
    /// The offset at which the oldest line is the view's first row.
    fn max_offset(&self) -> usize {
        self.grid.len() - self.view_rows()
    }

    /// Returns the first line in view.
    ///
    /// # Returns
    ///
    /// The line's position among the kept lines, the oldest being 0.
    fn top(&self) -> usize {
        self.max_offset() - self.scroll_offset()
    }

    /// Scrolls by lines.
    ///
    /// # Arguments
    ///
    /// * `back` - How far; positive shows older lines.
    ///
    /// # Returns
    ///
    /// `true` if the view moved.
    fn scroll_by(&mut self, back: i64) -> bool {
        let before = self.scroll_offset();
        let offset = (before as i64 + back).clamp(0, self.max_offset() as i64) as usize;

        self.offset = offset;

        if offset != before {
            self.changed();
        }

        offset != before
    }

    /// Returns the cell under a point, or the nearest one.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the view.
    ///
    /// # Returns
    ///
    /// The cell, by the number of its line.
    fn place_at(&self, at: Point) -> Place {
        let inset = (FRAME + PADDING) as i32;
        let column = ((at.x - inset).max(0) as u32 / self.cell.w) as usize;
        let row = ((at.y - inset).max(0) as u32 / self.cell.h) as usize;

        Place {
            line: self.grid.first_number() + (self.top() + row.min(self.view_rows() - 1)) as u64,
            column: column.min(self.grid.columns() - 1),
        }
    }

    /// Handles a left button press: starts a selection by character, word, or line, or extends
    /// the selection with Shift.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the view.
    /// * `count` - The click count.
    /// * `shift` - Whether Shift is held.
    fn press(&mut self, at: Point, count: u8, shift: bool) {
        let place = self.place_at(at);
        let before = self.selection;

        match (self.selection, count) {
            (Some(selection), 1) if shift => {
                self.selection = Some(Selection {
                    active: place,
                    ..selection
                });
                self.drag = Some(Drag {
                    anchor: selection.anchor,
                    unit: selection.unit,
                    before,
                });
            }
            _ => {
                let unit = match count {
                    0 | 1 => Unit::Character,
                    2 => Unit::Word,
                    _ => Unit::Line,
                };

                self.selection = (unit != Unit::Character).then_some(Selection {
                    unit,
                    anchor: place,
                    active: place,
                });
                self.drag = Some(Drag {
                    anchor: place,
                    unit,
                    before,
                });
            }
        }

        self.set_invalidated(true);
    }

    /// Extends the selection being made to the pointer, scrolling when the pointer is above or
    /// below the cells.
    ///
    /// # Arguments
    ///
    /// * `at` - Where the pointer is, relative to the view.
    fn drag_to(&mut self, at: Point) {
        let Some(drag) = self.drag else {
            return;
        };
        let top = (FRAME + PADDING) as i32;
        let bottom = top + (self.view_rows() as u32 * self.cell.h) as i32;

        if at.y < top {
            self.scroll_by(1);
        } else if at.y >= bottom {
            self.scroll_by(-1);
        }

        let place = self.place_at(at);

        // A press that never leaves its cell selects nothing.
        if drag.unit != Unit::Character || place != drag.anchor || self.selection.is_some() {
            self.selection = Some(Selection {
                unit: drag.unit,
                anchor: drag.anchor,
                active: place,
            });
            self.set_invalidated(true);
        }
    }

    /// Ends the selection being made: reports a changed selection, and offers its text as the
    /// primary selection.
    ///
    /// # Arguments
    ///
    /// * `ctx` - Emits `SelectionChanged` and takes the primary selection.
    fn release(&mut self, ctx: &mut EventCtx) {
        let Some(drag) = self.drag.take() else {
            return;
        };

        if self.selection != drag.before {
            ctx.emit(Event::SelectionChanged { id: self.get_id() });
        }

        if let Some(text) = self.selected_text() {
            ctx.set_primary_selection_text(text);
        }
    }

    /// Copies the selected text to the clipboard and posts [`TextCopied`].
    ///
    /// # Arguments
    ///
    /// * `ctx` - Takes the clipboard text and the event.
    ///
    /// # Returns
    ///
    /// `false` if nothing is selected.
    fn copy(&self, ctx: &mut EventCtx) -> bool {
        let Some(text) = self.selected_text() else {
            return false;
        };

        ctx.set_clipboard_text(text.clone());
        ctx.post(
            EventTarget::ApplicationOnly,
            TextCopied {
                id: self.get_id(),
                text,
            },
        );

        true
    }

    /// Handles a key: copying, and scrolling with Shift.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifier keys held.
    /// * `ctx` - Copies to the clipboard and posts [`TextCopied`].
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys the view used; every other key is the application's.
    fn key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        let control = modifiers.contains(Modifiers::CTRL);
        let shift = modifiers.contains(Modifiers::SHIFT);
        let page = self.view_rows().saturating_sub(1).max(1) as i64;
        let used = match key {
            // Ctrl+C alone is the terminal's interrupt, unless there is something to copy.
            Key::Char('c') if control || modifiers.contains(Modifiers::GUI) => {
                (shift || !control || self.selected_text().is_some()) && self.copy(ctx)
            }
            Key::Insert if control => self.copy(ctx),
            Key::PageUp if shift => {
                self.scroll_by(page);
                true
            }
            Key::PageDown if shift => {
                self.scroll_by(-page);
                true
            }
            Key::Home if shift => {
                self.scroll_by(self.max_offset() as i64);
                true
            }
            Key::End if shift => {
                self.scroll_by(-(self.max_offset() as i64));
                true
            }
            _ => false,
        };

        if used {
            Propagation::Stop
        } else {
            Propagation::Continue
        }
    }

    /// Returns the cursor to draw: the line it is on, its column, and how many columns wide the
    /// character under it is.
    ///
    /// # Returns
    ///
    /// The line's position among the kept lines, the column the character starts in, and 1 or
    /// 2; or `None` while the cursor is hidden or in the hidden half of its blink.
    fn shown_cursor(&self) -> Option<(usize, usize, u32)> {
        let blinked_off = self.focused && self.blinking && !self.blink_on;

        if !self.cursor_visible || blinked_off {
            return None;
        }

        let (row, mut column) = self.cursor;
        let line = self.grid.row(row)?;

        if line.cell(column).is_spacer() && column > 0 {
            column -= 1;
        }

        let span = if line.cell(column).is_wide() { 2 } else { 1 };

        Some((self.grid.scrollback_len() + row, column, span))
    }

    /// Returns the font for a combination of bold and italic.
    ///
    /// # Arguments
    ///
    /// * `face` - [`FACE_BOLD`] and [`FACE_ITALIC`], added together.
    ///
    /// # Returns
    ///
    /// The view's font in that style.
    fn face(&self, face: u8) -> Font {
        let mut style = self.font.style();

        if face & FACE_BOLD != 0 {
            style = style | FontStyle::BOLD;
        }

        if face & FACE_ITALIC != 0 {
            style = style | FontStyle::ITALIC;
        }

        self.font.with_style(style)
    }

    /// Draws one line from its plan.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `plan` - The line's drawing calls.
    /// * `y` - The top of the line, relative to the view.
    /// * `faces` - The text styles, by [`draw::TextRun::face`].
    fn paint_line(&self, p: &mut dyn Painter, plan: &LinePlan, y: i32, faces: &[TextStyle; 4]) {
        let (width, height) = (self.cell.w, self.cell.h);
        let left = |column: usize| (FRAME + PADDING) as i32 + (column as u32 * width) as i32;

        for band in &plan.fills {
            p.fill_rect(
                Rect::new(left(band.column), y, band.columns as u32 * width, height),
                band.color,
            );
        }

        // Text is centered in a rectangle one cell wider on each side than the cells it
        // belongs to, so a glyph that is a little wider than its cell is neither wrapped nor
        // moved.
        for run in &plan.texts {
            p.text(
                Rect::new(
                    left(run.column) - width as i32,
                    y,
                    (run.columns as u32 + 2) * width,
                    height,
                ),
                &faces[usize::from(run.face)],
                run.color,
                &run.text,
            );
        }

        for band in &plan.rules {
            p.fill_rect(
                Rect::new(
                    left(band.column),
                    y + height.saturating_sub(CURSOR_THICKNESS) as i32,
                    band.columns as u32 * width,
                    1,
                ),
                band.color,
            );
        }
    }
}

impl Widget for TerminalView {
    /// Returns the view's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the view's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the view to a screen reader.
    ///
    /// # Returns
    ///
    /// A group named "Terminal", whose value is the selected text, or the text of the screen
    /// when nothing is selected.
    fn accessibility(&self) -> AccessInfo {
        let value = self.selected_text().unwrap_or_else(|| {
            let rows: Vec<String> = (0..self.grid.rows())
                .map(|row| self.grid.row_text(row))
                .collect();

            rows.join("\n").trim_end().to_string()
        });

        AccessInfo::of(self, Role::Group)
            .with_literal_name("Terminal")
            .with_value(value)
    }

    /// Draws the lines in view flat: white, with a one-pixel frame, each cell in its colors,
    /// the selection inverted, and the cursor.  A line's drawing calls are worked out only
    /// when the line, or the selection or cursor on it, changed since the last painting.  A
    /// foreground, background, or border color set with [`Widget::set_style`] overrides the
    /// view's.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the view.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let ink = appearance.foreground.unwrap_or(Color::BLACK);
        let paper = appearance.background.unwrap_or(Color::WHITE);
        let faces: [TextStyle; 4] = std::array::from_fn(|face| {
            TextStyle::new(self.face(face as u8), ink, TextJustify::Center)
        });
        let ten = 10 * self.cell.w;
        let joined = p.text_width(&faces[0], WIDE_PROBE) == ten
            && p.text_width(&faces[0], NARROW_PROBE) == ten;
        let view = self.get_size();
        let area = Rect::new(
            FRAME as i32,
            FRAME as i32,
            view.w.saturating_sub(FRAME + DEFAULT_THICKNESS),
            view.h.saturating_sub(2 * FRAME),
        );
        let inset = (FRAME + PADDING) as i32;
        let top = self.top();
        let cursor = self.shown_cursor();
        let block = self.focused && self.cursor_style == CursorStyle::Block;
        let range = self
            .selection
            .and_then(|selection| selection.range(&self.grid));
        let mut cache = self.plans.borrow_mut();
        let mut kept = HashMap::with_capacity(self.view_rows());

        paint::fill(p, paper);
        p.clip(Some(area));

        for shown in 0..self.view_rows() {
            let Some(line) = self.grid.line(top + shown) else {
                break;
            };
            let number = self.grid.first_number() + (top + shown) as u64;
            let look = LineLook {
                foreground: ink,
                background: paper,
                selected: range.and_then(|(first, last)| {
                    selection::columns_in(&self.grid, first, last, number)
                }),
                block: cursor
                    .filter(|&(index, ..)| block && index == top + shown)
                    .map(|(_, column, _)| column),
                joined,
            };
            let plan = match cache.plans.remove(&line.stamp()) {
                Some((old, plan)) if old == look => plan,
                _ => {
                    cache.built += 1;
                    draw::plan(line, self.grid.columns(), look)
                }
            };

            self.paint_line(
                p,
                &plan,
                inset + (shown as u32 * self.cell.h) as i32,
                &faces,
            );
            kept.insert(line.stamp(), (look, plan));
        }

        cache.plans = kept;

        // A block cursor is the inverted cell drawn above; the other shapes go over the cells.
        if let Some((index, column, span)) = cursor
            && let Some(shown) = index.checked_sub(top).filter(|&row| row < self.view_rows())
        {
            let cell = Rect::new(
                inset + (column as u32 * self.cell.w) as i32,
                inset + (shown as u32 * self.cell.h) as i32,
                span * self.cell.w,
                self.cell.h,
            );

            if !self.focused {
                p.rect(cell, ink);
            } else if self.cursor_style == CursorStyle::Bar {
                p.fill_rect(Rect::new(cell.x, cell.y, CURSOR_THICKNESS, cell.h), ink);
            } else if self.cursor_style == CursorStyle::Underline {
                let y = cell.y + cell.h.saturating_sub(CURSOR_THICKNESS) as i32;

                p.fill_rect(Rect::new(cell.x, y, cell.w, CURSOR_THICKNESS), ink);
            }
        }

        p.clip(None);
        paint::border(
            p,
            view,
            appearance.border_color.unwrap_or(Color::BLACK),
            FRAME as u8,
        );
    }

    /// Handles the mouse on the cells (selecting), the wheel (scrolling), and, while focused,
    /// the keys that copy and scroll; blinks the cursor.  Keys the view does not use are left
    /// to the application.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Posts [`TextCopied`], emits `SelectionChanged`, copies to the clipboard, and
    ///   gives the view's position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events the view used.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let blinks = self.focused && self.blinking && !ctx.reduced_motion();

        // Blinking may have been switched on since the last tick was asked for.
        if blinks && !self.ticking && !matches!(event, Event::Tick { .. }) {
            self.ticking = true;
            ctx.request_animation();
        }

        match event {
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                count,
            } if *id == self.get_id() => {
                let origin = ctx.origin();
                let at = point(position.x - origin.x, position.y - origin.y);
                let shift = ctx.modifiers().contains(Modifiers::SHIFT);

                self.press(at, *count, shift);
                Propagation::Stop
            }
            Event::PointerMoved { position, .. } if self.drag.is_some() => {
                let origin = ctx.origin();

                self.drag_to(point(position.x - origin.x, position.y - origin.y));
                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } if self.drag.is_some() => {
                self.release(ctx);
                Propagation::Stop
            }
            Event::Scrolled { precise, .. } => {
                self.wheel += precise.y * WHEEL_LINES;

                let whole = self.wheel.trunc();

                self.wheel -= whole;

                if whole != 0.0 && self.scroll_by(whole as i64) {
                    self.scroll_moved = false;
                    Propagation::Stop
                } else {
                    Propagation::Continue
                }
            }
            Event::KeyPressed { key, modifiers, .. } => self.key(*key, *modifiers, ctx),
            Event::FocusGained { .. } => {
                self.focused = true;
                self.blink_on = true;
                self.blink = Duration::ZERO;
                self.set_invalidated(true);

                if self.blinking && !ctx.reduced_motion() && !self.ticking {
                    self.ticking = true;
                    ctx.request_animation();
                }

                Propagation::Continue
            }
            Event::FocusLost { .. } => {
                self.focused = false;
                self.set_invalidated(true);
                Propagation::Continue
            }
            Event::Tick { elapsed } => {
                self.ticking = blinks;

                if blinks {
                    self.blink += *elapsed;

                    if self.blink >= BLINK {
                        self.blink = Duration::ZERO;
                        self.blink_on = !self.blink_on;
                        self.set_invalidated(true);
                    }

                    ctx.request_animation();
                } else if !self.blink_on {
                    self.blink_on = true;
                    self.set_invalidated(true);
                }

                Propagation::Continue
            }
            _ => Propagation::Continue,
        }
    }

    /// Returns the view as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the view as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for TerminalView {
    /// Creates the scroll bar part.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        parts.add("scroll", ScrollBar::vertical());
    }

    /// Returns the parts.
    ///
    /// # Returns
    ///
    /// The part list: only `"scroll"`.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the parts, for changing.
    ///
    /// # Returns
    ///
    /// The part list.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Places the scroll bar along the right edge, as tall as the view so its border shares the
    /// frame's top, right, and bottom edges.
    ///
    /// # Returns
    ///
    /// The scroll bar and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let frame = self.get_size();

        self.parts
            .get("scroll")
            .map(|id| {
                let x = frame.w.saturating_sub(DEFAULT_THICKNESS) as i32;

                (id, Rect::new(x, 0, DEFAULT_THICKNESS, frame.h))
            })
            .into_iter()
            .collect()
    }

    /// Notes that the user moved the scroll bar.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Not used.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if matches!(event, Event::ValueChanged { .. }) && self.parts.name_of(part) == Some("scroll")
        {
            self.scroll_moved = true;
            self.request_arrange_parts();
        }
    }

    /// Follows the scroll bar if the user moved it, then sets the scroll bar's thumb to what is
    /// in view: at the bottom while the view shows the screen.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the scroll bar.
    /// * `_ctx` - Not used.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        let Some(id) = self.parts.get("scroll") else {
            return;
        };
        let max = self.max_offset();

        if std::mem::take(&mut self.scroll_moved)
            && let Some(bar) = cache.get_as::<ScrollBar>(id)
        {
            let top = ((bar.get_value() * max as f64).round() as usize).min(max);

            self.offset = max - top;
            self.set_invalidated(true);
        }

        let top = self.top();

        if let Some(bar) = cache.get_as_mut::<ScrollBar>(id) {
            bar.set_proportion(self.view_rows() as f64, self.grid.len() as f64);

            if max == 0 {
                bar.set_step(0.0);
                bar.set_value(0.0);
            } else {
                bar.set_step(1.0 / max as f64);

                if (bar.get_value() * max as f64).round() as usize != top {
                    bar.set_value(top as f64 / max as f64);
                }
            }
        }
    }
}

/// Callbacks for terminal view events, registered by view ID.
pub trait TerminalViewCallbacks<S> {
    /// Registers a callback that runs each time the view copies its selected text.
    ///
    /// # Arguments
    ///
    /// * `id` - The view.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the view's ID, and
    ///   the text that went to the clipboard.
    fn on_copy<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &str) + 'static;
}

impl<S: 'static> TerminalViewCallbacks<S> for Engine<S> {
    /// See [`TerminalViewCallbacks::on_copy`].
    ///
    /// # Arguments
    ///
    /// * `id` - The view.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the view's ID, and
    ///   the text that went to the clipboard.
    fn on_copy<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &str) + 'static,
    {
        self.on_custom::<TextCopied, _>(move |state, ui, _source, copied| {
            if copied.id == id {
                callback(state, ui, id, &copied.text);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use pushrod::backend::headless::{PaintCall, RecordingPainter};

    use super::*;

    /// Paints a view and returns what it drew.
    fn calls(view: &TerminalView) -> Vec<PaintCall> {
        let mut painter = RecordingPainter::default();

        view.paint(&mut painter);
        painter.calls
    }

    /// Returns how many lines had their drawing calls worked out so far.
    fn built(view: &TerminalView) -> u64 {
        view.plans.borrow().built
    }

    #[test]
    fn a_new_view_is_sized_to_its_screen() {
        let view = TerminalView::new(46, 7);

        assert_eq!(view.get_cell_size(), size(8, 17));
        assert_eq!(view.get_size(), size(46 * 8 + 21, 7 * 17 + 6));
        assert_eq!(view.grid_size(), view.get_size());
        assert_eq!(view.cell_rect(0, 0), Some(Rect::new(3, 3, 8, 17)));
        assert_eq!(view.cell_rect(6, 45), Some(Rect::new(363, 105, 8, 17)));
        assert_eq!(view.cell_rect(7, 0), None);
        assert_eq!(view.cell_rect(0, 46), None);
    }

    #[test]
    fn only_changed_lines_have_their_drawing_worked_out_again() {
        let mut view = TerminalView::new(200, 60);

        for row in 0..60 {
            view.put_text(row, 0, &format!("line {row}"), CellStyle::new());
        }

        calls(&view);
        assert_eq!(built(&view), 60);

        // Nothing changed: every line is drawn from what was kept.
        calls(&view);
        assert_eq!(built(&view), 60);

        // One row changed: one line is worked out.
        view.put_text(30, 10, "changed", CellStyle::new());
        calls(&view);
        assert_eq!(built(&view), 61);

        // A scroll moves 59 lines, which keep their calls, and brings in one new line.  The
        // cursor's line is not among them: the cursor is hollow without the focus.
        view.scroll_up(1);
        view.put_text(59, 0, "new", CellStyle::new());
        calls(&view);
        assert_eq!(built(&view), 62);
    }

    #[test]
    fn a_block_cursor_inverts_its_cell_only_with_the_focus() {
        let mut view = TerminalView::new(10, 2);

        view.put_text(0, 0, "ab", CellStyle::new());
        view.set_cursor(0, 1);

        let hollow = Rect::new(3 + 8, 3, 8, 17);

        assert!(calls(&view).contains(&PaintCall::Rect(hollow, Color::BLACK)));

        view.focused = true;

        let drawn = calls(&view);

        assert!(drawn.contains(&PaintCall::FillRect(hollow, Color::BLACK)));
        assert!(
            drawn
                .iter()
                .any(|call| matches!(call, PaintCall::Text(_, text, color)
                    if text == "b" && *color == Color::WHITE))
        );

        view.set_cursor_style(CursorStyle::Bar);
        assert!(calls(&view).contains(&PaintCall::FillRect(
            Rect::new(hollow.x, hollow.y, 2, 17),
            Color::BLACK
        )));

        view.set_cursor_style(CursorStyle::Underline);
        assert!(calls(&view).contains(&PaintCall::FillRect(
            Rect::new(hollow.x, hollow.y + 15, 8, 2),
            Color::BLACK
        )));

        view.set_cursor_visible(false);
        assert!(!calls(&view).iter().any(
            |call| matches!(call, PaintCall::FillRect(area, _) if area.x == hollow.x && area.h == 2)
        ));
    }

    #[test]
    fn the_cursor_on_a_wide_character_covers_both_of_its_columns() {
        let mut view = TerminalView::new(10, 1);

        view.put_text(0, 0, "a語", CellStyle::new());
        // The second column of the wide character.
        view.set_cursor(0, 2);

        assert!(calls(&view).contains(&PaintCall::Rect(Rect::new(3 + 8, 3, 16, 17), Color::BLACK)));
    }

    #[test]
    fn a_view_scrolled_back_stays_on_its_lines_while_output_arrives() {
        let mut view = TerminalView::new(10, 3);

        for n in 0..10 {
            view.put_text(2, 0, &format!("line {n}"), CellStyle::new());
            view.scroll_up(1);
        }

        assert_eq!(view.scrollback_len(), 10);
        assert_eq!(view.scroll_offset(), 0);

        view.set_scroll_offset(4);

        let first = view.top() as u64 + view.grid.first_number();

        view.scroll_up(2);
        assert_eq!(view.scroll_offset(), 6);
        assert_eq!(view.top() as u64 + view.grid.first_number(), first);
        // The screen is out of view, so its cells have no place.
        assert_eq!(view.cell_rect(0, 0), None);

        view.set_scroll_offset(1000);
        assert_eq!(view.scroll_offset(), 12);
        assert_eq!(view.top(), 0);
    }

    #[test]
    fn writing_on_a_selected_row_drops_the_selection() {
        let mut view = TerminalView::new(10, 3);

        view.put_text(0, 0, "one", CellStyle::new());
        view.put_text(1, 0, "two", CellStyle::new());
        view.select_all();
        assert_eq!(view.selected_text().as_deref(), Some("one\ntwo"));

        view.press(point(3, 3 + 17), 3, false);
        assert_eq!(view.selected_text().as_deref(), Some("two"));

        // Another row changes: the selection stays.
        view.put_text(0, 4, "more", CellStyle::new());
        assert_eq!(view.selected_text().as_deref(), Some("two"));

        view.put_text(1, 3, "!", CellStyle::new());
        assert_eq!(view.selected_text(), None);
    }

    #[test]
    fn the_palette_has_its_sixteen_colors_its_cube_and_its_grays() {
        assert_eq!(ansi_color(0), Color::RGB(0, 0, 0));
        assert_eq!(ansi_color(15), Color::RGB(255, 255, 255));
        assert_eq!(ansi_color(16), Color::RGB(0, 0, 0));
        assert_eq!(ansi_color(21), Color::RGB(0, 0, 255));
        assert_eq!(ansi_color(231), Color::RGB(255, 255, 255));
        assert_eq!(ansi_color(255), Color::RGB(238, 238, 238));
        assert_eq!(CursorStyle::from_name("bar"), Some(CursorStyle::Bar));
        assert_eq!(CursorStyle::from_name("beam"), None);
    }
}
