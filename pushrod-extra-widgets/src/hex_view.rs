// Hex View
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

//! # Hex view and hex editor
//!
//! Binary data in three columns: the offset of each row, its bytes in hex, and the same bytes
//! as text.  It finds bytes or text, goes to an offset, copies as hex or as text, and, when
//! editable, overwrites or inserts bytes with undo and redo.
//!
//! ```text
//!   ┌────────────────────────────────────────────────────────────────────────────┬─┐
//!   │Offset    00 01 02 03 04 05 06 07  08 09 0A 0B 0C 0D 0E 0F  Text            │▲│
//!   │─────────────────────────────────────────────────────────────────────────── │█│
//!   │00000000  89 50 4E 47 0D 0A 1A 0A  00 00 00 0D 49 48 44 52  .PNG........IHDR│ │
//!   │00000010  00 00 01 00 00 00 00 C0  08 06 00 00 00 5C 72 A8  .............\r.│▼│
//!   └────────────────────────────────────────────────────────────────────────────┴─┘
//! ```
//!
//! - **Data** comes from a [`ByteSource`]: a `Vec<u8>` ([`HexView::set_data`]), a file
//!   ([`FileSource`]), or anything that reads bytes at an offset ([`HexView::set_source`]).  The
//!   view reads only the bytes it draws or searches, 64 KiB at a time, and keeps the last 2 MiB
//!   read, so a file of a gigabyte or more opens at once and scrolls smoothly.
//! - **Columns**: the hex and text columns show the same bytes, and the cursor and the selection
//!   are drawn in both: inverted in the column that has the keyboard, gray in the other.  Bytes
//!   per row are adjustable ([`HexView::set_bytes_per_row`]).  A byte that is not printable
//!   ASCII is a gray `.` in the text column.
//! - **Finding** ([`HexView::find`], [`HexView::find_previous`]) selects the next or previous
//!   match of some bytes, going round the end; [`parse_hex`] reads the hex a user types.
//!   [`HexView::go_to`] moves to an offset.  Both scroll the match or the offset into view.
//! - **Copying**: Ctrl+C copies the selection as the column with the keyboard shows it
//!   (`49 48 44 52`, or `IHDR`), Ctrl+Shift+C as the other column shows it, and posts
//!   [`BytesCopied`].
//! - **Editing** ([`HexView::set_editable`]): typing hex digits in the hex column or characters
//!   in the text column overwrites, or in insert mode ([`EditMode`], the Insert key) inserts.
//!   Backspace and Delete remove bytes.  Bytes changed since the data was set are red.  Ctrl+Z
//!   undoes and Ctrl+Y or Ctrl+Shift+Z redoes; the two digits of a byte are one step.  Edits
//!   are kept by the view, never written to the source: read the result with
//!   [`HexView::read`].
//!
//! The view is a [`Composite`] with one part, the `"scroll"` bar (a standard `ScrollBar`).
//!
//! ```mermaid
//! flowchart LR
//!     Source["ByteSource<br/>(Vec, FileSource, ...)"] -- "64 KiB pages,<br/>only where it looks" --> View["HexView"]
//!     Edits["Edits<br/>(piece table, undo, redo)"] --- View
//!     App["Application"] -- "find, go_to,<br/>set_editable" --> View
//!     View -- "SelectionChanged, ValueChanged,<br/>BytesCopied" --> App
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::hex_view::{HexView, HexViewCallbacks, parse_hex};
//!
//! let mut engine: Engine<Vec<String>> = Engine::new(size(700, 400), 30);
//! let hex = engine.add_widget(HexView::new().data(b"\x89PNG\r\n\x1a\nIHDR".to_vec()).editable(true));
//!
//! engine.on_bytes_copied(hex, |copied, _ui, _id, text| copied.push(text.to_string()));
//!
//! let view = engine.widgets().get_as_mut::<HexView>(hex).unwrap();
//!
//! assert_eq!(view.find(&parse_hex("49 48").unwrap()), Some(8));
//! assert_eq!(view.selected_hex().as_deref(), Some("49 48"));
//! assert_eq!(view.selected_text().as_deref(), Some("IH"));
//! assert!(view.go_to(2));
//! ```

mod buffer;
mod find;
mod source;

use std::ops::Range;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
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

use buffer::Buffer;

pub use find::parse_hex;
pub use source::{ByteSource, FileSource};

/// The bytes in a row unless [`HexView::bytes_per_row`] says otherwise.
pub const DEFAULT_BYTES_PER_ROW: usize = 16;

/// The most bytes a row can hold.
pub const MAX_BYTES_PER_ROW: usize = 64;

/// The rows of data a new view is tall enough to show.
const DEFAULT_ROWS: u32 = 16;

/// The width of the frame around the columns, in pixels.
const FRAME: u32 = 1;

/// The space between the frame and the columns, in pixels.
const PADDING: u32 = 2;

/// The font size of the columns.
const FONT_SIZE: u16 = 13;

/// The fewest hex digits an offset is written with.
const OFFSET_DIGITS: usize = 8;

/// The empty cells between two columns; a rule runs down the middle of them.
const GAP: usize = 2;

/// How many lines one wheel step scrolls.
const WHEEL_LINES: f32 = 3.0;

/// The color of the offsets and the header.
const DARK: Color = Color::RGB(90, 90, 90);

/// The color of the `.` that stands for a byte that is not printable.
const MID: Color = Color::RGB(150, 150, 150);

/// The color of the rules, and of the selection in the column without the keyboard.
const LIGHT: Color = Color::RGB(200, 200, 200);

/// The color of a byte changed since the data was set.
const CHANGED: Color = Color::RGB(176, 0, 0);

/// The events a hex view emits, for the registry.
pub const HEX_VIEW_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "ValueChanged",
        "The user changed the bytes: typed, deleted, undid, or redid.",
        EventKind::ValueChanged,
        &[],
    )
    .default_event()
    .with_callback("on_value_change"),
    EventInfo::new(
        "SelectionChanged",
        "The user moved the cursor or changed the selection.",
        EventKind::SelectionChanged,
        &[],
    )
    .with_callback("on_selection_change"),
    EventInfo::new(
        "BytesCopied",
        "The selected bytes were copied to the clipboard, as hex or as text.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("text", "String"),
        ],
    )
    .with_callback("on_bytes_copied"),
];

/// Payload of the custom event posted when the selected bytes are copied.  Receive it with
/// [`HexViewCallbacks::on_bytes_copied`], or with `Engine::on_custom::<BytesCopied, _>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BytesCopied {
    /// The hex view.
    pub id: WidgetId,
    /// What went to the clipboard: hex such as `49 48 44 52`, or text such as `IHDR`.
    pub text: String,
}

/// What typing does in an editable hex view.  The Insert key switches between the two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EditMode {
    /// Typing replaces the byte under the cursor; the data keeps its length, except at its end,
    /// where typing adds bytes.
    #[default]
    Overwrite,
    /// Typing puts new bytes before the one under the cursor, moving the rest along.
    Insert,
}

impl EditMode {
    /// Finds a mode by its name.
    ///
    /// # Arguments
    ///
    /// * `name` - `overwrite` or `insert`.
    ///
    /// # Returns
    ///
    /// The mode, or `None` for any other name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "overwrite" => Some(EditMode::Overwrite),
            "insert" => Some(EditMode::Insert),
            _ => None,
        }
    }
}

/// One of the two columns that show the bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum HexColumn {
    /// The bytes in hex, two digits each.
    #[default]
    Hex,
    /// The bytes as text, one character each.
    Text,
}

/// Binary data as offsets, hex, and text, with a cursor, a selection, find, go to offset, and
/// optional editing with undo.  See the [module documentation](self).
#[derive(Debug)]
pub struct HexView {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The parts: only `"scroll"`.
    parts: PartList,
    /// The bytes and the edits on them.
    buffer: Buffer,
    /// How many bytes a row shows.
    bytes_per_row: usize,
    /// The cursor's offset; the data's length is the place after the last byte.
    cursor: u64,
    /// The other end of the selection, which holds both ends; `None` selects nothing.
    anchor: Option<u64>,
    /// The column with the keyboard.
    column: HexColumn,
    /// Whether the high digit of the byte under the cursor was typed, and the low one is next.
    low: bool,
    /// Whether the user may change the bytes.
    editable: bool,
    /// What typing does.
    mode: EditMode,
    /// The first row in view.
    top: u64,
    /// Whether the view has the keyboard focus.
    focused: bool,
    /// The offset the left button went down on, while it is held.
    drag: Option<u64>,
    /// The cursor and the selection when the button went down.
    before: (u64, Option<u64>),
    /// The font of the columns.
    font: Font,
    /// The size of a character cell, in pixels.
    cell: Size,
    /// Whether the user moved the scroll bar since it was last read.
    scroll_moved: bool,
    /// The part of a wheel step not yet scrolled.
    wheel: f32,
}

impl Default for HexView {
    /// Creates an empty view; see [`HexView::new`].
    ///
    /// # Returns
    ///
    /// The view.
    fn default() -> Self {
        Self::new()
    }
}

impl HexView {
    /// Creates an empty, read-only view with 16 bytes per row, wide enough for its columns and
    /// tall enough for 16 rows.
    ///
    /// # Returns
    ///
    /// The new view.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(1, 1));

        core.set_event_mask(
            EventMask::KEYBOARD
                | EventMask::TEXT
                | EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::SCROLL
                | EventMask::FOCUS,
        );

        let font = Font::default().with_size(FONT_SIZE);
        let points = u32::from(FONT_SIZE);
        let mut view = Self {
            core,
            parts: PartList::new(),
            buffer: Buffer::new(Box::new(Vec::new())),
            bytes_per_row: DEFAULT_BYTES_PER_ROW,
            cursor: 0,
            anchor: None,
            column: HexColumn::Hex,
            low: false,
            editable: false,
            mode: EditMode::Overwrite,
            top: 0,
            focused: false,
            drag: None,
            before: (0, None),
            font,
            cell: size((points * 3 + 2) / 5, points + points / 3),
            scroll_moved: false,
            wheel: 0.0,
        };

        view.set_behavior(Behavior::FOCUSABLE);
        view.set_size(size(
            view.fitting_width(),
            2 * (FRAME + PADDING) + (DEFAULT_ROWS + 1) * view.cell.h + 1,
        ));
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

    /// Sets the view's size.  [`HexView::fitting_width`] is the width that shows every column.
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

    /// Sets the bytes shown; see [`HexView::set_data`].
    ///
    /// # Arguments
    ///
    /// * `bytes` - The bytes.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn data(mut self, bytes: Vec<u8>) -> Self {
        self.set_data(bytes);
        self
    }

    /// Sets how many bytes a row shows; see [`HexView::set_bytes_per_row`].  The view is not
    /// resized.
    ///
    /// # Arguments
    ///
    /// * `count` - The bytes in a row.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn bytes_per_row(mut self, count: usize) -> Self {
        self.set_bytes_per_row(count);
        self
    }

    /// Sets whether the user may change the bytes.
    ///
    /// # Arguments
    ///
    /// * `editable` - `true` to allow typing, deleting, undo, and redo.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn editable(mut self, editable: bool) -> Self {
        self.set_editable(editable);
        self
    }

    /// Sets what typing does.
    ///
    /// # Arguments
    ///
    /// * `mode` - Overwrite or insert.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn edit_mode(mut self, mode: EditMode) -> Self {
        self.set_edit_mode(mode);
        self
    }

    /// Shows bytes held in memory.  The cursor goes to the first byte, the selection, the edits,
    /// and the undo steps are dropped.
    ///
    /// # Arguments
    ///
    /// * `bytes` - The bytes.
    pub fn set_data(&mut self, bytes: Vec<u8>) {
        self.set_source(bytes);
    }

    /// Shows the bytes of a source, such as a [`FileSource`], read only where the view looks.
    /// The cursor goes to the first byte, the selection, the edits, and the undo steps are
    /// dropped.
    ///
    /// # Arguments
    ///
    /// * `source` - The source.
    pub fn set_source(&mut self, source: impl ByteSource + 'static) {
        self.buffer = Buffer::new(Box::new(source));
        self.cursor = 0;
        self.anchor = None;
        self.low = false;
        self.top = 0;
        self.drag = None;
        self.changed();
    }

    /// Returns how many bytes the data has, with the edits made on it.
    ///
    /// # Returns
    ///
    /// The length.
    pub fn len(&self) -> u64 {
        self.buffer.len()
    }

    /// Returns whether the data has no bytes.
    ///
    /// # Returns
    ///
    /// `true` if [`HexView::len`] is 0.
    pub fn is_empty(&self) -> bool {
        self.buffer.len() == 0
    }

    /// Copies bytes of the data, with the edits made on it: to save an edited file, read it a
    /// piece at a time from the start.
    ///
    /// # Arguments
    ///
    /// * `offset` - The first byte.
    /// * `buf` - Filled from its start.
    ///
    /// # Returns
    ///
    /// How many bytes were copied: fewer than `buf` holds at the end of the data, or where the
    /// source could not be read.
    pub fn read(&self, offset: u64, buf: &mut [u8]) -> usize {
        self.buffer.read(offset, buf, None)
    }

    /// Changes how many bytes a row shows.  The cursor stays on its byte and in view.  The
    /// view keeps its size: [`HexView::fitting_width`] gives the width the new rows need.
    ///
    /// # Arguments
    ///
    /// * `count` - The bytes in a row, from 1 to [`MAX_BYTES_PER_ROW`].
    pub fn set_bytes_per_row(&mut self, count: usize) {
        self.bytes_per_row = count.clamp(1, MAX_BYTES_PER_ROW);
        self.reveal(self.cursor);
        self.changed();
    }

    /// Returns how many bytes a row shows.
    ///
    /// # Returns
    ///
    /// The count.
    pub fn get_bytes_per_row(&self) -> usize {
        self.bytes_per_row
    }

    /// Sets whether the user may change the bytes.  A read-only view still selects, finds,
    /// and copies.
    ///
    /// # Arguments
    ///
    /// * `editable` - `true` to allow typing, deleting, undo, and redo.
    pub fn set_editable(&mut self, editable: bool) {
        self.editable = editable;
        self.low = false;
        self.cursor = self.cursor.min(self.last_place());
        self.changed();
    }

    /// Returns whether the user may change the bytes.
    ///
    /// # Returns
    ///
    /// `true` if the view is editable.
    pub fn is_editable(&self) -> bool {
        self.editable
    }

    /// Sets what typing does.
    ///
    /// # Arguments
    ///
    /// * `mode` - Overwrite or insert.
    pub fn set_edit_mode(&mut self, mode: EditMode) {
        self.mode = mode;
        self.low = false;
        self.set_invalidated(true);
    }

    /// Returns what typing does.
    ///
    /// # Returns
    ///
    /// The mode.
    pub fn get_edit_mode(&self) -> EditMode {
        self.mode
    }

    /// Returns the column that has the keyboard: where typing goes, and how Ctrl+C copies.
    ///
    /// # Returns
    ///
    /// The column.
    pub fn active_column(&self) -> HexColumn {
        self.column
    }

    /// Gives a column the keyboard, as clicking in it or Tab does.
    ///
    /// # Arguments
    ///
    /// * `column` - The column.
    pub fn set_active_column(&mut self, column: HexColumn) {
        self.column = column;
        self.low = false;
        self.set_invalidated(true);
    }

    /// Returns where the cursor is.
    ///
    /// # Returns
    ///
    /// The offset of the byte under it; the data's length when it is after the last byte, as
    /// it can be in an editable view.
    pub fn cursor(&self) -> u64 {
        self.cursor
    }

    /// Returns the selected bytes.
    ///
    /// # Returns
    ///
    /// The range of their offsets, or `None` if nothing is selected.
    pub fn selection(&self) -> Option<Range<u64>> {
        let anchor = self.anchor?;
        let last = self.buffer.len().checked_sub(1)?;
        let first = anchor.min(self.cursor).min(last);

        Some(first..anchor.max(self.cursor).min(last) + 1)
    }

    /// Selects bytes, puts the cursor on the last of them, and scrolls it into view.
    ///
    /// # Arguments
    ///
    /// * `range` - The offsets; past the end is the end.  An empty range selects nothing and
    ///   moves the cursor to its start.
    pub fn select(&mut self, range: Range<u64>) {
        let last = self.last_place();

        if range.is_empty() || self.is_empty() {
            self.anchor = None;
            self.cursor = range.start.min(last);
        } else {
            let end = (range.end - 1).min(self.buffer.len() - 1);

            self.anchor = Some(range.start.min(end));
            self.cursor = end;
        }

        self.low = false;
        self.reveal(self.cursor);
        self.changed();
    }

    /// Selects every byte.
    pub fn select_all(&mut self) {
        self.select(0..self.buffer.len());
    }

    /// Selects nothing; the cursor stays.
    pub fn clear_selection(&mut self) {
        self.anchor = None;
        self.drag = None;
        self.set_invalidated(true);
    }

    /// Moves the cursor to an offset, selecting nothing, and scrolls it into view.
    ///
    /// # Arguments
    ///
    /// * `offset` - The offset.
    ///
    /// # Returns
    ///
    /// `false`, and nothing changes, if the offset is past the last byte (past the data's end in
    /// an editable view).
    pub fn go_to(&mut self, offset: u64) -> bool {
        if offset > self.last_place() || (self.is_empty() && !self.editable) {
            return false;
        }

        self.select(offset..offset);
        true
    }

    /// Finds the next match of some bytes after the cursor, going round to the start after the
    /// end, selects it, and scrolls it into view.  To find text, pass its bytes
    /// (`"IHDR".as_bytes()`); to find hex a user typed, pass what [`parse_hex`] read.
    ///
    /// The search reads the data a megabyte at a time, and only until a match: in a file of a
    /// gigabyte, a search that finds nothing takes as long as reading the file.
    ///
    /// # Arguments
    ///
    /// * `needle` - The bytes to find.
    ///
    /// # Returns
    ///
    /// Where the match starts, or `None`, and nothing changes, if there is none or `needle` is
    /// empty.
    pub fn find(&mut self, needle: &[u8]) -> Option<u64> {
        let from = self
            .selection()
            .map_or(self.cursor, |range| range.start + 1);
        let found = find::forward(&self.buffer, needle, from)
            .or_else(|| find::forward(&self.buffer, needle, 0))?;

        self.select(found..found + needle.len() as u64);
        Some(found)
    }

    /// Finds the previous match of some bytes before the cursor, going round to the end before
    /// the start, selects it, and scrolls it into view.
    ///
    /// # Arguments
    ///
    /// * `needle` - The bytes to find.
    ///
    /// # Returns
    ///
    /// Where the match starts, or `None`, and nothing changes, if there is none or `needle` is
    /// empty.
    pub fn find_previous(&mut self, needle: &[u8]) -> Option<u64> {
        let before = self.selection().map_or(self.cursor, |range| range.start);
        let found = find::backward(&self.buffer, needle, before)
            .or_else(|| find::backward(&self.buffer, needle, u64::MAX))?;

        self.select(found..found + needle.len() as u64);
        Some(found)
    }

    /// Returns the selected bytes in hex, as the hex column shows them.
    ///
    /// # Returns
    ///
    /// Two upper-case digits a byte, separated by spaces (`49 48 44 52`), or `None` if nothing
    /// is selected.
    pub fn selected_hex(&self) -> Option<String> {
        let range = self.selection()?;
        let bytes = self.buffer.bytes(range.start, range.end - range.start);
        let hex: Vec<String> = bytes.iter().map(|byte| format!("{byte:02X}")).collect();

        Some(hex.join(" "))
    }

    /// Returns the selected bytes as text, as the text column shows them.
    ///
    /// # Returns
    ///
    /// One character a byte: printable ASCII as it is, and `.` for every other byte; or `None`
    /// if nothing is selected.
    pub fn selected_text(&self) -> Option<String> {
        let range = self.selection()?;
        let bytes = self.buffer.bytes(range.start, range.end - range.start);

        Some(bytes.iter().map(|&byte| shown_char(byte)).collect())
    }

    /// Undoes the last edit and puts the cursor where it was made.
    ///
    /// # Returns
    ///
    /// `false`, and nothing changes, if there is nothing to undo.
    pub fn undo(&mut self) -> bool {
        let Some(offset) = self.buffer.undo().map(|edit| edit.offset) else {
            return false;
        };

        self.after_history(offset);
        true
    }

    /// Makes again the last edit undone and puts the cursor after it.
    ///
    /// # Returns
    ///
    /// `false`, and nothing changes, if there is nothing to redo.
    pub fn redo(&mut self) -> bool {
        let Some(after) = self
            .buffer
            .redo()
            .map(|edit| edit.offset + edit.inserted.len() as u64)
        else {
            return false;
        };

        self.after_history(after);
        true
    }

    /// Returns whether there is an edit to undo.
    ///
    /// # Returns
    ///
    /// `true` if [`HexView::undo`] would change the bytes.
    pub fn can_undo(&self) -> bool {
        self.buffer.can_undo()
    }

    /// Returns whether there is an undone edit to make again.
    ///
    /// # Returns
    ///
    /// `true` if [`HexView::redo`] would change the bytes.
    pub fn can_redo(&self) -> bool {
        self.buffer.can_redo()
    }

    /// Returns whether the bytes differ from the source: whether there is an edit to undo.
    ///
    /// # Returns
    ///
    /// `true` if an edit was made and not undone.
    pub fn is_modified(&self) -> bool {
        self.buffer.can_undo()
    }

    /// Returns the width at which the view shows every column of its rows and its scroll bar.
    ///
    /// # Returns
    ///
    /// The width, in pixels.
    pub fn fitting_width(&self) -> u32 {
        self.cells() as u32 * self.cell.w + FRAME + 2 * PADDING + DEFAULT_THICKNESS
    }

    /// Returns the first offset in view.
    ///
    /// # Returns
    ///
    /// The offset of the first byte of the top row.
    pub fn first_visible_offset(&self) -> u64 {
        self.top * self.bytes_per_row as u64
    }

    /// Returns where a byte is drawn in a column, for placing something at it or clicking it.
    ///
    /// # Arguments
    ///
    /// * `offset` - The byte's offset; the data's length is the place after the last byte.
    /// * `column` - The column.
    ///
    /// # Returns
    ///
    /// The rectangle of its two digits or its character, relative to the view, or `None` if it
    /// is not in view.
    pub fn byte_rect(&self, offset: u64, column: HexColumn) -> Option<Rect> {
        let row = (offset / self.bytes_per_row as u64).checked_sub(self.top)?;

        if row >= self.view_rows() as u64 || offset > self.buffer.len() {
            return None;
        }

        let index = (offset % self.bytes_per_row as u64) as usize;
        let y = self.rows_top() + (row as u32 * self.cell.h) as i32;
        let (x, cells) = match column {
            HexColumn::Hex => (self.hex_x(index), 2),
            HexColumn::Text => (self.text_x(index), 1),
        };

        Some(Rect::new(x, y, cells * self.cell.w, self.cell.h))
    }

    /// Returns the part of the view that holds the scroll bar.
    ///
    /// # Returns
    ///
    /// The scroll bar's ID, or `None` before the view is added to a window.
    pub fn scroll_bar(&self) -> Option<WidgetId> {
        self.parts.get("scroll")
    }

    /// Returns how many pages the view has read from its source, to show that it reads only
    /// where it looks.
    ///
    /// # Returns
    ///
    /// The count since the source was set.
    #[cfg(test)]
    fn pages_read(&self) -> u64 {
        self.buffer.pages_read()
    }

    /// Notes that what is shown has changed.
    fn changed(&mut self) {
        self.top = self.top.min(self.max_top());
        self.set_invalidated(true);
        self.request_arrange_parts();
    }

    /// Puts the cursor after an undo or redo, and notes the change.
    ///
    /// # Arguments
    ///
    /// * `offset` - Where the cursor goes.
    fn after_history(&mut self, offset: u64) {
        self.cursor = offset.min(self.last_place());
        self.anchor = None;
        self.low = false;
        self.reveal(self.cursor);
        self.changed();
    }

    /// Returns the last place the cursor can be.
    ///
    /// # Returns
    ///
    /// The last byte's offset, or the data's length in an editable view, where typing adds.
    fn last_place(&self) -> u64 {
        if self.editable {
            self.buffer.len()
        } else {
            self.buffer.len().saturating_sub(1)
        }
    }

    /// Returns how many hex digits the offsets are written with.
    ///
    /// # Returns
    ///
    /// At least 8; more for data of 4 GiB and over.
    fn offset_digits(&self) -> usize {
        let digits = (64 - self.buffer.len().leading_zeros() as usize).div_ceil(4);

        digits.max(OFFSET_DIGITS)
    }

    /// Returns where a byte's two digits start in the hex column.
    ///
    /// # Arguments
    ///
    /// * `index` - The byte's place in its row.
    ///
    /// # Returns
    ///
    /// The cells from the column's left: three a byte, and one more after each eight.
    fn hex_cell(index: usize) -> usize {
        3 * index + index / 8
    }

    /// Returns how many cells the hex column takes.
    ///
    /// # Returns
    ///
    /// The width of the column, in cells.
    fn hex_cells(&self) -> usize {
        Self::hex_cell(self.bytes_per_row - 1) + 2
    }

    /// Returns how many cells a row takes: the offset, the hex, the text, and the gaps.
    ///
    /// # Returns
    ///
    /// The width of a row, in cells.
    fn cells(&self) -> usize {
        self.offset_digits() + GAP + self.hex_cells() + GAP + self.bytes_per_row
    }

    /// Returns the left of a byte's digits.
    ///
    /// # Arguments
    ///
    /// * `index` - The byte's place in its row.
    ///
    /// # Returns
    ///
    /// The x coordinate, relative to the view.
    fn hex_x(&self, index: usize) -> i32 {
        let cells = self.offset_digits() + GAP + Self::hex_cell(index);

        (FRAME + PADDING) as i32 + (cells as u32 * self.cell.w) as i32
    }

    /// Returns the left of a byte's character.
    ///
    /// # Arguments
    ///
    /// * `index` - The byte's place in its row.
    ///
    /// # Returns
    ///
    /// The x coordinate, relative to the view.
    fn text_x(&self, index: usize) -> i32 {
        let cells = self.offset_digits() + GAP + self.hex_cells() + GAP + index;

        (FRAME + PADDING) as i32 + (cells as u32 * self.cell.w) as i32
    }

    /// Returns the top of the first row of bytes, under the header and its rule.
    ///
    /// # Returns
    ///
    /// The y coordinate, relative to the view.
    fn rows_top(&self) -> i32 {
        (FRAME + PADDING + self.cell.h + 1) as i32
    }

    /// Returns how many rows of bytes fit in the view.
    ///
    /// # Returns
    ///
    /// The count; at least 1.
    fn view_rows(&self) -> usize {
        let room = self
            .get_size()
            .h
            .saturating_sub(self.rows_top() as u32 + FRAME + PADDING);

        ((room / self.cell.h) as usize).max(1)
    }

    /// Returns how many rows the data takes, with the place after the last byte in an
    /// editable view.
    ///
    /// # Returns
    ///
    /// The count; at least 1.
    fn total_rows(&self) -> u64 {
        (self.last_place() + 1)
            .div_ceil(self.bytes_per_row as u64)
            .max(1)
    }

    /// Returns the last row that can be the first in view.
    ///
    /// # Returns
    ///
    /// The row.
    fn max_top(&self) -> u64 {
        self.total_rows().saturating_sub(self.view_rows() as u64)
    }

    /// Scrolls the least that brings an offset's row into view.
    ///
    /// # Arguments
    ///
    /// * `offset` - The offset.
    fn reveal(&mut self, offset: u64) {
        let row = offset / self.bytes_per_row as u64;
        let rows = self.view_rows() as u64;

        if row < self.top {
            self.top = row;
        } else if row >= self.top + rows {
            self.top = row + 1 - rows;
        }

        self.top = self.top.min(self.max_top());
        self.request_arrange_parts();
    }

    /// Scrolls by rows.
    ///
    /// # Arguments
    ///
    /// * `rows` - How far; positive shows later rows.
    ///
    /// # Returns
    ///
    /// `true` if the view moved.
    fn scroll_by(&mut self, rows: i64) -> bool {
        let before = self.top;

        self.top = self.top.saturating_add_signed(rows).min(self.max_top());

        if self.top != before {
            self.changed();
        }

        self.top != before
    }

    /// Returns the byte and the column under a point, or the nearest ones.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the view.
    ///
    /// # Returns
    ///
    /// The offset, at most the last place the cursor can be, and the column.
    fn place_at(&self, at: Point) -> (u64, HexColumn) {
        let width = self.cell.w as i32;
        let row = ((at.y - self.rows_top()).max(0) / self.cell.h as i32) as u64;
        let row = self.top + row.min(self.view_rows() as u64 - 1);
        let (column, index) = if at.x >= self.text_x(0) - width {
            let index = (at.x - self.text_x(0)).max(0) / width;

            (HexColumn::Text, index as usize)
        } else {
            let index = (0..self.bytes_per_row)
                .rev()
                .find(|&index| at.x >= self.hex_x(index) - width / 2)
                .unwrap_or(0);

            (HexColumn::Hex, index)
        };
        let index = index.min(self.bytes_per_row - 1) as u64;

        (
            (row * self.bytes_per_row as u64 + index).min(self.last_place()),
            column,
        )
    }

    /// Moves the cursor, extending the selection or dropping it, and scrolls it into view.
    ///
    /// # Arguments
    ///
    /// * `offset` - Where; past the last place is the last place.
    /// * `extend` - `true` to select from where the selection, or the cursor, was.
    fn move_to(&mut self, offset: u64, extend: bool) {
        if extend {
            self.anchor.get_or_insert(self.cursor);
        } else {
            self.anchor = None;
        }

        self.cursor = offset.min(self.last_place());
        self.low = false;
        self.reveal(self.cursor);
        self.set_invalidated(true);
    }

    /// Handles a left button press: moves the cursor, or extends the selection with Shift, and
    /// gives the keyboard to the column pressed.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the view.
    /// * `shift` - Whether Shift is held.
    fn press(&mut self, at: Point, shift: bool) {
        let (offset, column) = self.place_at(at);

        self.before = (self.cursor, self.anchor);
        self.column = column;
        self.move_to(offset, shift);
        self.drag = Some(self.anchor.unwrap_or(offset));
    }

    /// Extends the selection being made to the pointer, scrolling when the pointer is above or
    /// below the rows.
    ///
    /// # Arguments
    ///
    /// * `at` - Where the pointer is, relative to the view.
    fn drag_to(&mut self, at: Point) {
        let Some(start) = self.drag else {
            return;
        };
        let bottom = self.rows_top() + (self.view_rows() as u32 * self.cell.h) as i32;

        if at.y < self.rows_top() {
            self.scroll_by(-1);
        } else if at.y >= bottom {
            self.scroll_by(1);
        }

        let (offset, _) = self.place_at(at);

        if offset != start || self.anchor.is_some() {
            self.anchor = Some(start);
            self.cursor = offset;
            self.low = false;
            self.set_invalidated(true);
        }
    }

    /// Ends the selection being made, and reports it if it changed.
    ///
    /// # Arguments
    ///
    /// * `ctx` - Emits `SelectionChanged`.
    fn release(&mut self, ctx: &mut EventCtx) {
        if self.drag.take().is_some() && (self.cursor, self.anchor) != self.before {
            ctx.emit(Event::SelectionChanged { id: self.get_id() });
        }
    }

    /// Copies the selection to the clipboard and posts [`BytesCopied`].
    ///
    /// # Arguments
    ///
    /// * `column` - Which column's form to copy: hex or text.
    /// * `ctx` - Takes the clipboard text and the event.
    ///
    /// # Returns
    ///
    /// `false` if nothing is selected.
    fn copy(&self, column: HexColumn, ctx: &mut EventCtx) -> bool {
        let text = match column {
            HexColumn::Hex => self.selected_hex(),
            HexColumn::Text => self.selected_text(),
        };
        let Some(text) = text else {
            return false;
        };

        ctx.set_clipboard_text(text.clone());
        ctx.post(
            EventTarget::ApplicationOnly,
            BytesCopied {
                id: self.get_id(),
                text,
            },
        );
        true
    }

    /// Replaces the selection, or bytes at the cursor, as one undo step, and leaves the cursor
    /// after what was put in.
    ///
    /// # Arguments
    ///
    /// * `remove` - How many bytes to remove at the cursor when nothing is selected.
    /// * `insert` - The bytes put in.
    /// * `advance` - How far after the edit's start the cursor goes.
    /// * `merge` - Whether to fold the edit into the last undo step.
    fn write(&mut self, remove: u64, insert: &[u8], advance: u64, merge: bool) {
        let (at, remove) = match self.selection() {
            Some(range) if self.mode == EditMode::Insert || insert.is_empty() => {
                (range.start, range.end - range.start)
            }
            Some(range) => (range.start, remove),
            None => (self.cursor, remove),
        };

        self.buffer.edit(at, remove, insert, merge);
        self.anchor = None;
        self.cursor = (at + advance).min(self.last_place());
        self.reveal(self.cursor);
        self.changed();
    }

    /// Types a hex digit in the hex column: the high digit of a new or replaced byte, or the
    /// low digit of the byte whose high digit was just typed.
    ///
    /// # Arguments
    ///
    /// * `digit` - The digit's value, 0 to 15.
    fn type_digit(&mut self, digit: u8) {
        if self.low && self.anchor.is_none() {
            let old = self
                .buffer
                .bytes(self.cursor, 1)
                .first()
                .copied()
                .unwrap_or(0);

            self.write(1, &[(old & 0xF0) | digit], 1, true);
            self.low = false;
            return;
        }

        let at = self.selection().map_or(self.cursor, |range| range.start);
        let adds = self.mode == EditMode::Insert || at >= self.buffer.len();
        let old = self.buffer.bytes(at, 1).first().copied().unwrap_or(0);
        let byte = if adds {
            digit << 4
        } else {
            (digit << 4) | (old & 0x0F)
        };

        self.write(u64::from(!adds), &[byte], 0, false);
        self.low = true;
    }

    /// Types a character in the text column: one byte, replaced or inserted.
    ///
    /// # Arguments
    ///
    /// * `byte` - The character's byte.
    fn type_byte(&mut self, byte: u8) {
        let at = self.selection().map_or(self.cursor, |range| range.start);
        let adds = self.mode == EditMode::Insert || at >= self.buffer.len();

        self.write(u64::from(!adds), &[byte], 1, false);
        self.low = false;
    }

    /// Handles typed text: hex digits in the hex column, printable ASCII in the text column.
    /// Other characters are ignored.
    ///
    /// # Arguments
    ///
    /// * `text` - The text typed.
    ///
    /// # Returns
    ///
    /// `true` if a byte changed.
    fn type_text(&mut self, text: &str) -> bool {
        if !self.editable {
            return false;
        }

        let mut typed = false;

        for c in text.chars() {
            match self.column {
                HexColumn::Hex => {
                    if let Some(digit) = c.to_digit(16) {
                        self.type_digit(digit as u8);
                        typed = true;
                    }
                }
                HexColumn::Text => {
                    if c.is_ascii() && !c.is_ascii_control() {
                        self.type_byte(c as u8);
                        typed = true;
                    }
                }
            }
        }

        typed
    }

    /// Removes the selection, or the byte before (Backspace) or at (Delete) the cursor.
    ///
    /// # Arguments
    ///
    /// * `before` - `true` for Backspace.
    ///
    /// # Returns
    ///
    /// `true` if a byte was removed.
    fn delete(&mut self, before: bool) -> bool {
        if !self.editable {
            return false;
        }

        if self.selection().is_some() {
            self.write(0, &[], 0, false);
        } else if before && self.cursor > 0 {
            self.cursor -= 1;
            self.write(1, &[], 0, false);
        } else if !before && self.cursor < self.buffer.len() {
            self.write(1, &[], 0, false);
        } else {
            return false;
        }

        self.low = false;
        true
    }

    /// Handles a key: moving and selecting, switching columns, copying, editing, undo, and
    /// redo.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifier keys held.
    /// * `ctx` - Emits `SelectionChanged` and `ValueChanged`, and copies.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys the view used.
    fn key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        let command = modifiers.intersects(Modifiers::CTRL | Modifiers::GUI);
        let shift = modifiers.contains(Modifiers::SHIFT);
        let row = self.bytes_per_row as u64;
        let page = row * self.view_rows().saturating_sub(1).max(1) as u64;
        let line = self.cursor - self.cursor % row;
        let selected = (self.cursor, self.anchor);
        let target = match key {
            Key::Left => Some(self.cursor.saturating_sub(1)),
            Key::Right => Some(self.cursor + 1),
            Key::Up => Some(self.cursor.checked_sub(row).unwrap_or(self.cursor)),
            Key::Down if self.cursor + row <= self.last_place() => Some(self.cursor + row),
            Key::Down => Some(self.cursor),
            Key::PageUp => Some(self.cursor.saturating_sub(page)),
            Key::PageDown => Some(self.cursor.saturating_add(page)),
            Key::Home if command => Some(0),
            Key::End if command => Some(self.last_place()),
            Key::Home => Some(line),
            Key::End => Some(line + row - 1),
            _ => None,
        };

        if let Some(offset) = target {
            self.move_to(offset, shift);

            if (self.cursor, self.anchor) != selected {
                ctx.emit(Event::SelectionChanged { id: self.get_id() });
            }

            return Propagation::Stop;
        }

        let other = match self.column {
            HexColumn::Hex => HexColumn::Text,
            HexColumn::Text => HexColumn::Hex,
        };
        let edited = match key {
            // Tab goes from the hex column to the text column, then on to the next widget.
            Key::Tab if !command && (shift == (self.column == HexColumn::Text)) => {
                self.set_active_column(other);
                return Propagation::Stop;
            }
            Key::Char('a') if command => {
                self.select_all();
                ctx.emit(Event::SelectionChanged { id: self.get_id() });
                return Propagation::Stop;
            }
            Key::Char('c') if command => {
                let copied = self.copy(if shift { other } else { self.column }, ctx);

                return if copied {
                    Propagation::Stop
                } else {
                    Propagation::Continue
                };
            }
            Key::Insert if command => {
                return if self.copy(self.column, ctx) {
                    Propagation::Stop
                } else {
                    Propagation::Continue
                };
            }
            Key::Insert if self.editable => {
                self.set_edit_mode(match self.mode {
                    EditMode::Overwrite => EditMode::Insert,
                    EditMode::Insert => EditMode::Overwrite,
                });
                return Propagation::Stop;
            }
            Key::Char('z') if command && self.editable => {
                if shift {
                    self.redo()
                } else {
                    self.undo()
                }
            }
            Key::Char('y') if command && self.editable => self.redo(),
            Key::Backspace => self.delete(true),
            Key::Delete => self.delete(false),
            _ => return Propagation::Continue,
        };

        if edited {
            ctx.emit(Event::ValueChanged { id: self.get_id() });
        }

        Propagation::Stop
    }

    /// Draws the header: the column offsets of a row, and the rule under them.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `style` - The text style, centered.
    /// * `width` - The width of the area inside the frame.
    fn paint_header(&self, p: &mut dyn Painter, style: &TextStyle, width: u32) {
        let inset = (FRAME + PADDING) as i32;
        let cell = self.cell;
        let left = TextStyle::new(self.font.clone(), DARK, TextJustify::Left);

        p.text(
            Rect::new(inset, inset, self.offset_digits() as u32 * cell.w, cell.h),
            &left,
            DARK,
            "Offset",
        );

        for index in 0..self.bytes_per_row {
            let label = format!("{:02X}", index % 256);

            p.text(
                Rect::new(self.hex_x(index) - cell.w as i32, inset, 4 * cell.w, cell.h),
                style,
                DARK,
                &label,
            );
        }

        p.text(
            Rect::new(
                self.text_x(0),
                inset,
                self.bytes_per_row as u32 * cell.w,
                cell.h,
            ),
            &left,
            DARK,
            "Text",
        );
        p.fill_rect(
            Rect::new(FRAME as i32, self.rows_top() - 1, width, 1),
            LIGHT,
        );
    }
}

/// Returns how a byte is shown in the text column.
///
/// # Arguments
///
/// * `byte` - The byte.
///
/// # Returns
///
/// The byte's character if it is printable ASCII, and `.` otherwise.
fn shown_char(byte: u8) -> char {
    if (0x20..0x7F).contains(&byte) {
        char::from(byte)
    } else {
        '.'
    }
}

impl Widget for HexView {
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
    /// A group named "Hex view", whose value names the cursor's offset and byte, or the
    /// selection.
    fn accessibility(&self) -> AccessInfo {
        let value = match self.selection() {
            Some(range) => format!(
                "Selected {} bytes from offset {:X}: {}",
                range.end - range.start,
                range.start,
                self.selected_hex().unwrap_or_default()
            ),
            None => match self.buffer.bytes(self.cursor, 1).first() {
                Some(byte) => format!("Offset {:X}: {byte:02X}", self.cursor),
                None => format!("Offset {:X}: end of data", self.cursor),
            },
        };

        AccessInfo::of(self, Role::Group)
            .with_literal_name("Hex view")
            .with_value(value)
    }

    /// Draws the rows in view flat: white, a one-pixel frame, a header over the columns, gray
    /// offsets, black bytes, red bytes where they were changed, the selection inverted in the
    /// column with the keyboard and gray in the other, and the cursor.  Only the bytes in view
    /// are read.  A foreground, background, or border color set with [`Widget::set_style`]
    /// overrides the view's.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the view.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let ink = appearance.foreground.unwrap_or(Color::BLACK);
        let paper = appearance.background.unwrap_or(Color::WHITE);
        let style = TextStyle::new(self.font.clone(), ink, TextJustify::Center);
        let offset_style = TextStyle::new(self.font.clone(), DARK, TextJustify::Left);
        let view = self.get_size();
        let inner = view.w.saturating_sub(2 * FRAME + DEFAULT_THICKNESS);
        let area = Rect::new(
            FRAME as i32,
            FRAME as i32,
            inner,
            view.h.saturating_sub(2 * FRAME),
        );
        let (width, height) = (self.cell.w, self.cell.h);
        let row_len = self.bytes_per_row;
        let rows = self.view_rows();
        let first = self.first_visible_offset();
        let mut bytes = vec![0; rows * row_len];
        let mut marks = vec![false; rows * row_len];
        let count = self.buffer.read(first, &mut bytes, Some(&mut marks));
        let selection = self.selection();
        let inset = (FRAME + PADDING) as i32;

        paint::fill(p, paper);
        p.clip(Some(area));
        self.paint_header(p, &style, inner);

        for x in [self.hex_x(0), self.text_x(0)] {
            p.fill_rect(Rect::new(x - width as i32, FRAME as i32, 1, area.h), LIGHT);
        }

        for row in 0..rows {
            let start = first + (row * row_len) as u64;

            if start > self.last_place() || (start >= self.buffer.len() && !self.editable) {
                break;
            }

            let y = self.rows_top() + (row as u32 * height) as i32;
            let digits = self.offset_digits();

            p.text(
                Rect::new(inset, y, digits as u32 * width, height),
                &offset_style,
                DARK,
                &format!("{start:0digits$X}"),
            );

            for index in 0..row_len {
                let offset = start + index as u64;
                let at = row * row_len + index;
                let present = at < count;
                let picked = selection
                    .as_ref()
                    .is_some_and(|range| range.contains(&offset));
                let next_picked = index + 1 < row_len
                    && selection
                        .as_ref()
                        .is_some_and(|range| range.contains(&(offset + 1)));

                if !present && offset != self.cursor {
                    continue;
                }

                for column in [HexColumn::Hex, HexColumn::Text] {
                    let (x, cells) = match column {
                        HexColumn::Hex => (self.hex_x(index), 2),
                        HexColumn::Text => (self.text_x(index), 1),
                    };
                    let active = column == self.column;
                    let byte = bytes[at];
                    let plain = match column {
                        _ if marks[at] => CHANGED,
                        HexColumn::Text if shown_char(byte) == '.' => MID,
                        _ => ink,
                    };
                    let mut color = plain;

                    if picked {
                        // Across the gap to the next byte when it is selected too.
                        let span = if next_picked && column == HexColumn::Hex {
                            (self.hex_x(index + 1) - x) as u32
                        } else {
                            cells * width
                        };

                        if active {
                            p.fill_rect(Rect::new(x, y, span, height), ink);
                            color = paper;
                        } else {
                            p.fill_rect(Rect::new(x, y, span, height), LIGHT);
                        }
                    }

                    let mut low_color = color;

                    if offset == self.cursor {
                        let box_rect = Rect::new(x, y, cells * width, height);

                        if self.focused && active {
                            if column == HexColumn::Hex && self.low {
                                p.fill_rect(Rect::new(x + width as i32, y, width, height), ink);
                                low_color = paper;
                            } else {
                                p.fill_rect(box_rect, ink);
                                color = paper;
                                low_color = paper;
                            }
                        } else {
                            p.rect(box_rect, ink);
                        }
                    }

                    if !present {
                        continue;
                    }

                    match column {
                        HexColumn::Hex => {
                            let text = format!("{byte:02X}");

                            for (n, digit) in text.chars().enumerate() {
                                let tint = if n == 0 { color } else { low_color };

                                p.text(
                                    Rect::new(
                                        x + (n as u32 * width) as i32 - width as i32,
                                        y,
                                        3 * width,
                                        height,
                                    ),
                                    &style,
                                    tint,
                                    &digit.to_string(),
                                );
                            }
                        }
                        HexColumn::Text => {
                            p.text(
                                Rect::new(x - width as i32, y, 3 * width, height),
                                &style,
                                color,
                                &shown_char(byte).to_string(),
                            );
                        }
                    }
                }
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

    /// Handles the mouse on the columns (moving and selecting), the wheel (scrolling), and,
    /// while focused, the keys and typed text.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Posts [`BytesCopied`], emits `SelectionChanged` and `ValueChanged`, copies to
    ///   the clipboard, and gives the view's position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events the view used.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let me = self.get_id();

        match event {
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                ..
            } if *id == me => {
                let origin = ctx.origin();
                let shift = ctx.modifiers().contains(Modifiers::SHIFT);

                self.press(point(position.x - origin.x, position.y - origin.y), shift);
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
                self.wheel -= precise.y * WHEEL_LINES;

                let whole = self.wheel.trunc();

                self.wheel -= whole;

                if whole != 0.0 && self.scroll_by(whole as i64) {
                    self.scroll_moved = false;
                    Propagation::Stop
                } else {
                    Propagation::Continue
                }
            }
            Event::TextEntered { id, text } if *id == me => {
                if self.type_text(text) {
                    ctx.emit(Event::ValueChanged { id: me });
                }

                Propagation::Stop
            }
            Event::KeyPressed {
                id, key, modifiers, ..
            } if *id == me => self.key(*key, *modifiers, ctx),
            Event::FocusGained { id } if *id == me => {
                self.focused = true;
                self.set_invalidated(true);
                Propagation::Continue
            }
            Event::FocusLost { id } if *id == me => {
                self.focused = false;
                self.low = false;
                self.set_invalidated(true);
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

impl Composite for HexView {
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

    /// Follows the scroll bar if the user moved it, then sets the scroll bar's thumb to the rows
    /// in view.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the scroll bar.
    /// * `_ctx` - Not used.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        let Some(id) = self.parts.get("scroll") else {
            return;
        };
        let max = self.max_top();

        if std::mem::take(&mut self.scroll_moved)
            && let Some(bar) = cache.get_as::<ScrollBar>(id)
        {
            self.top = ((bar.get_value() * max as f64).round() as u64).min(max);
            self.set_invalidated(true);
        }

        if let Some(bar) = cache.get_as_mut::<ScrollBar>(id) {
            bar.set_proportion(self.view_rows() as f64, self.total_rows() as f64);

            if max == 0 {
                bar.set_step(0.0);
                bar.set_value(0.0);
            } else {
                bar.set_step(1.0 / max as f64);

                if (bar.get_value() * max as f64).round() as u64 != self.top {
                    bar.set_value(self.top as f64 / max as f64);
                }
            }
        }
    }
}

/// Callbacks for hex view events, registered by view ID.  Edits and selection changes use the
/// engine's own `on_value_change` and `on_selection_change`.
pub trait HexViewCallbacks<S> {
    /// Registers a callback that runs each time the view copies its selected bytes.
    ///
    /// # Arguments
    ///
    /// * `id` - The view.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the view's ID, and
    ///   the text that went to the clipboard.
    fn on_bytes_copied<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &str) + 'static;
}

impl<S: 'static> HexViewCallbacks<S> for Engine<S> {
    /// See [`HexViewCallbacks::on_bytes_copied`].
    ///
    /// # Arguments
    ///
    /// * `id` - The view.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the view's ID, and
    ///   the text that went to the clipboard.
    fn on_bytes_copied<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &str) + 'static,
    {
        self.on_custom::<BytesCopied, _>(move |state, ui, _source, copied| {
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
    fn calls(view: &HexView) -> Vec<PaintCall> {
        let mut painter = RecordingPainter::default();

        view.paint(&mut painter);
        painter.calls
    }

    /// Returns the text drawn in a color.
    fn texts(calls: &[PaintCall], color: Color) -> String {
        calls
            .iter()
            .filter_map(|call| match call {
                PaintCall::Text(_, text, c) if *c == color => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    /// A source of a gigabyte whose bytes are their offset's low byte, made up as they are read.
    #[derive(Debug)]
    struct Gigabyte;

    impl ByteSource for Gigabyte {
        /// Returns the source's length.
        ///
        /// # Returns
        ///
        /// The length, in bytes.
        fn len(&self) -> u64 {
            1 << 30
        }

        /// Makes up the bytes asked for.
        ///
        /// # Arguments
        ///
        /// * `offset` - The first byte.
        /// * `buf` - Filled from its start.
        ///
        /// # Returns
        ///
        /// How many bytes were made up.
        fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> usize {
            let count = ((1u64 << 30) - offset).min(buf.len() as u64) as usize;

            for (n, byte) in buf[..count].iter_mut().enumerate() {
                *byte = (offset + n as u64) as u8;
            }

            count
        }
    }

    /// A source of 64 GiB of zeros.
    #[derive(Debug)]
    struct Huge;

    impl ByteSource for Huge {
        /// Returns the source's length.
        ///
        /// # Returns
        ///
        /// The length, in bytes.
        fn len(&self) -> u64 {
            1 << 36
        }

        /// Makes up the bytes asked for.
        ///
        /// # Arguments
        ///
        /// * `offset` - The first byte.
        /// * `buf` - Filled from its start.
        ///
        /// # Returns
        ///
        /// How many bytes were made up.
        fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> usize {
            let count = ((1u64 << 36) - offset).min(buf.len() as u64) as usize;

            buf[..count].fill(0);
            count
        }
    }

    #[test]
    fn a_new_view_fits_its_columns() {
        let view = HexView::new();

        // 8 offset digits, 2, 48 hex cells, 2, and 16 characters, of 8 pixels; the frame, the
        // padding, and the scroll bar.
        assert_eq!(view.fitting_width(), 76 * 8 + 21);
        assert_eq!(view.get_size(), size(76 * 8 + 21, 6 + 17 * 17 + 1));
        assert_eq!(view.view_rows(), 16);
        assert_eq!(view.hex_x(0), 3 + 10 * 8);
        assert_eq!(view.hex_x(8), 3 + (10 + 25) * 8);
        assert_eq!(view.text_x(0), 3 + 60 * 8);
    }

    #[test]
    fn a_gigabyte_is_read_only_where_the_view_looks() {
        let mut view = HexView::new();

        view.set_source(Gigabyte);
        calls(&view);
        assert_eq!(view.pages_read(), 1);

        assert!(view.go_to((1 << 30) - 64));
        assert_eq!(view.first_visible_offset(), (1 << 30) - 64 - 15 * 16);

        let drawn = calls(&view);

        assert!(texts(&drawn, DARK).contains("3FFFFFC0"));
        assert_eq!(view.pages_read(), 2);
        assert!(!view.go_to(1 << 30));

        // Scrolling back through the page kept reads nothing more.
        for _ in 0..10 {
            view.scroll_by(-16);
            calls(&view);
        }

        assert_eq!(view.pages_read(), 2);
    }

    #[test]
    fn the_selection_is_drawn_in_both_columns() {
        let mut view = HexView::new().data(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec());

        view.focused = true;
        view.select(12..16);

        let drawn = calls(&view);
        let ihdr = view.byte_rect(12, HexColumn::Hex).unwrap();
        let text = view.byte_rect(12, HexColumn::Text).unwrap();

        // Inverted across the gaps in the hex column, which has the keyboard; gray in the text
        // column.
        assert!(drawn.contains(&PaintCall::FillRect(
            Rect::new(ihdr.x, ihdr.y, 24, 17),
            Color::BLACK
        )));
        assert!(drawn.contains(&PaintCall::FillRect(
            Rect::new(text.x, text.y, 8, 17),
            LIGHT
        )));
        assert_eq!(texts(&drawn, Color::WHITE), "49484452");
        assert_eq!(view.selected_text().as_deref(), Some("IHDR"));
        assert_eq!(view.selected_hex().as_deref(), Some("49 48 44 52"));
    }

    #[test]
    fn changed_bytes_are_red_and_the_low_digit_waits() {
        let mut view = HexView::new().data(vec![0; 32]).editable(true);

        view.focused = true;
        view.go_to(0x10);
        assert!(view.type_text("41"));
        assert!(view.type_text("2"));
        assert_eq!((view.cursor(), view.low), (0x11, true));

        let drawn = calls(&view);

        // 41 and A, then the high digit 2 and its space; the low digit is under the cursor.
        assert_eq!(texts(&drawn, CHANGED), "41A2 ");
        assert_eq!(texts(&drawn, Color::WHITE), "0");

        let mut buf = [0; 2];

        view.read(0x10, &mut buf);
        assert_eq!(buf, [0x41, 0x20]);
    }

    #[test]
    fn offsets_grow_past_four_gigabytes() {
        let mut view = HexView::new();

        assert_eq!(view.offset_digits(), 8);
        view.set_source(Gigabyte);
        assert_eq!(view.offset_digits(), 8);
        view.set_source(Huge);
        assert_eq!(view.offset_digits(), 10);
        assert!(view.go_to((1 << 36) - 1));
        assert!(texts(&calls(&view), DARK).contains("0FFFFFFFF0"));
    }

    #[test]
    fn points_find_their_byte_and_column() {
        let view = HexView::new().data(vec![0; 64]);
        let hex = view.byte_rect(17, HexColumn::Hex).unwrap();
        let text = view.byte_rect(30, HexColumn::Text).unwrap();

        assert_eq!(
            view.place_at(point(hex.x + 3, hex.y + 3)),
            (17, HexColumn::Hex)
        );
        // The space after a byte belongs to it.
        assert_eq!(
            view.place_at(point(hex.x + 18, hex.y + 3)),
            (17, HexColumn::Hex)
        );
        assert_eq!(
            view.place_at(point(text.x + 2, text.y + 3)),
            (30, HexColumn::Text)
        );
        // Past the data: the last byte.
        assert_eq!(view.place_at(point(text.x, 1000)), (63, HexColumn::Text));
        assert_eq!(EditMode::from_name("insert"), Some(EditMode::Insert));
        assert_eq!(EditMode::from_name("replace"), None);
    }
}
