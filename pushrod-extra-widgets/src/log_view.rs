// Log View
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

//! # Log view
//!
//! A read-only, scrolling view of lines that follows the newest line: for build output, test
//! runs, and application logs.
//!
//! `LogView` keeps at most `max_lines` lines and draws only the ones in view, so appending
//! 100,000 lines stays cheap.  It is a [`Composite`] with one part, the `"scroll"` bar (a
//! standard `ScrollBar`).
//!
//! ```text
//!   ┌─────────────────────────────────┬─┐
//!   │     Compiling contact-dialog    │▲│   plain and info lines: no marker
//!   │ △ warning: unused variable      │█│   warning: outlined triangle, bold text
//!   │ ■ error: mismatched types       │ │   error: filled square, bold text
//!   │                         [▼]     │▼│   "Jump to end" while not following
//!   └─────────────────────────────────┴─┘
//! ```
//!
//! - **Levels** are [`LogLevel::Plain`], [`LogLevel::Info`], [`LogLevel::Warning`], and
//!   [`LogLevel::Error`].  Warnings and errors get a marker in the left margin and bold text, so
//!   they never rely on color alone.
//! - **Following the tail**: while the view is scrolled to the bottom, each new line scrolls into
//!   view.  Scrolling up (wheel, scroll bar, or keys) stops following, and a "Jump to end" button
//!   appears; clicking it, or pressing End, follows again.  Old lines that are trimmed while the
//!   view is scrolled up don't move what is on screen.
//! - **Selecting and copying**: click a line, Shift-click to extend, Up, Down, PageUp, PageDown,
//!   and Home move the selection (with Shift to extend it), Ctrl+A selects every line, and Ctrl+C
//!   copies the selected lines, one per line, to the clipboard.
//! - **Activating**: double-clicking a line, or pressing Return on the selected one, posts
//!   [`LineActivated`], so an application can jump to the `file:line` the line names.
//! - **Timestamps** ([`LogView::timestamps`]): lines appended with [`LogView::append_stamped`]
//!   show their stamp before the text.  The view never reads a clock; the application supplies
//!   the stamp.
//! - **Wrapping** ([`LogView::wrap`]): a line longer than the view continues on the next rows,
//!   broken after as many characters as fit.
//!
//! The view never changes its own lines: the application appends them.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Following
//!     Following --> Following: line appended (view scrolls)
//!     Following --> Scrolled: user scrolls up
//!     Scrolled --> Scrolled: line appended (view stays)
//!     Scrolled --> Following: scrolled to the bottom, "Jump to end", or End
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::log_view::{LogLevel, LogView, LogViewCallbacks};
//!
//! let mut engine: Engine<Vec<String>> = Engine::new(size(400, 200), 30);
//! let log = engine.add_widget(LogView::new(1000).size(380, 160));
//!
//! engine.on_line_activate(log, |jumps, _ui, _id, _number, text| jumps.push(text.to_string()));
//!
//! let view = engine.widgets().get_as_mut::<LogView>(log).unwrap();
//!
//! view.append("   Compiling contact-dialog v0.1.0", LogLevel::Plain);
//! view.append("warning: unused variable `count`", LogLevel::Warning);
//!
//! assert_eq!(view.len(), 2);
//! assert!(view.is_following());
//! ```

use std::cell::Cell;
use std::collections::VecDeque;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::registry::{EventInfo, PayloadField};
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use pushrod_widgets::scroll_bar::{DEFAULT_THICKNESS, ScrollBar};

/// The height of a line, in pixels.
pub const ROW_HEIGHT: u32 = 20;

/// The width of the left margin that holds the level markers, in pixels.
pub const MARGIN_WIDTH: u32 = 22;

/// The lines kept by a view made from a registry or form, which sets no `max_lines`.
pub const DEFAULT_MAX_LINES: usize = 10_000;

/// The width and height of the "Jump to end" button, in pixels.
pub const JUMP_SIZE: u32 = 24;

/// The text color on a white background.
pub const INK: Color = Color::BLACK;

/// How many lines one wheel step scrolls.
const WHEEL_LINES: f32 = 3.0;

/// The width of the frame around the lines, in pixels.
const FRAME: u32 = 1;

/// The font size of the lines.
const FONT_SIZE: u16 = 13;

/// The space between the lines' text and the scroll bar, in pixels.
const TEXT_GAP: u32 = 4;

/// The space between the "Jump to end" button and the view's edges, in pixels.
const JUMP_GAP: u32 = 6;

/// The width of a character, in pixels, assumed until the first painting measures it.
const DEFAULT_CHAR_WIDTH: u32 = 7;

/// The size of a view made by [`LogView::new`] before the application sizes it.
const DEFAULT_SIZE: Size = Size { w: 400, h: 200 };

/// The events a log view emits, for the registry.
pub const LOG_VIEW_EVENTS: &[EventInfo] = &[EventInfo::new(
    "LineActivated",
    "A line was double-clicked, or Return was pressed on the selected line.",
    EventKind::Custom,
    &[
        PayloadField::new("id", "WidgetId"),
        PayloadField::new("line", "u64"),
        PayloadField::new("text", "String"),
    ],
)
.default_event()
.with_callback("on_line_activate")];

/// Payload of the custom event posted when a line is activated.  Receive it with
/// [`LogViewCallbacks::on_line_activate`], or with `Engine::on_custom::<LineActivated, _>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineActivated {
    /// The log view.
    pub id: WidgetId,
    /// The line's number: how many lines were appended before it, since the view was made or
    /// last cleared.  It stays the same as older lines are trimmed.
    pub line: u64,
    /// The line's text, without its timestamp.
    pub text: String,
}

/// How serious a line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LogLevel {
    /// Ordinary output.
    #[default]
    Plain,
    /// Information; drawn like plain output.
    Info,
    /// A warning: a triangle in the margin, and bold text.
    Warning,
    /// An error: a filled square in the margin, and bold text.
    Error,
}

impl LogLevel {
    /// Returns whether the level is drawn with a margin marker and bold text.
    ///
    /// # Returns
    ///
    /// `true` for warnings and errors.
    pub fn is_marked(self) -> bool {
        matches!(self, LogLevel::Warning | LogLevel::Error)
    }

    /// Finds a level by its name.
    ///
    /// # Arguments
    ///
    /// * `name` - `plain`, `info`, `warning`, or `error`.
    ///
    /// # Returns
    ///
    /// The level, or `None` for any other name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "plain" => Some(LogLevel::Plain),
            "info" => Some(LogLevel::Info),
            "warning" => Some(LogLevel::Warning),
            "error" => Some(LogLevel::Error),
            _ => None,
        }
    }
}

/// A line kept by the view.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Line {
    /// The text, without a line break.
    text: String,
    /// How serious it is.
    level: LogLevel,
    /// The timestamp text; empty for none.
    stamp: String,
}

/// The selected lines, by line number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Selection {
    /// Where the selection started; it stays put as the selection is extended.
    anchor: u64,
    /// The end the keyboard moves.
    active: u64,
}

impl Selection {
    /// Returns the selection's first and last line, whichever end was chosen first.
    ///
    /// # Returns
    ///
    /// The first and last line numbers, both included.
    fn range(self) -> (u64, u64) {
        (self.anchor.min(self.active), self.anchor.max(self.active))
    }
}

/// Splits text into pieces of at most a number of characters.
///
/// # Arguments
///
/// * `text` - The text.
/// * `columns` - The most characters in a piece (at least 1).
///
/// # Returns
///
/// The pieces, in order; one empty piece for empty text.
pub fn wrap_columns(text: &str, columns: usize) -> Vec<&str> {
    let columns = columns.max(1);
    let mut pieces = Vec::new();
    let mut start = 0;
    let mut count = 0;

    for (at, _) in text.char_indices() {
        if count == columns {
            pieces.push(&text[start..at]);
            start = at;
            count = 0;
        }

        count += 1;
    }

    pieces.push(&text[start..]);
    pieces
}

/// A scrolling, append-only view of lines.  See the [module documentation](self).
#[derive(Debug)]
pub struct LogView {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The parts: only `"scroll"`.
    parts: PartList,
    /// The kept lines, oldest first.
    lines: VecDeque<Line>,
    /// The most lines kept.
    max_lines: usize,
    /// The number of the oldest kept line.
    first: u64,
    /// The first line in view while not following.
    top: usize,
    /// Whether the view stays at the newest line.
    follow: bool,
    /// The selected lines.
    selection: Option<Selection>,
    /// Whether stamps are shown.
    timestamps: bool,
    /// Whether long lines continue on the next rows.
    wrap: bool,
    /// The normal font.
    font: Font,
    /// The font of warnings and errors.
    bold: Font,
    /// The width of a character, measured by the last painting.
    char_width: Cell<u32>,
    /// Whether the user moved the scroll bar since it was last read.
    scroll_moved: bool,
    /// The part of a wheel step not yet scrolled.
    wheel: f32,
}

impl LogView {
    /// Creates an empty view, 400 by 200 pixels, that follows the tail.
    ///
    /// # Arguments
    ///
    /// * `max_lines` - The most lines kept; older lines are dropped (at least 1).
    ///
    /// # Returns
    ///
    /// The new view.
    pub fn new(max_lines: usize) -> Self {
        let mut core = WidgetCore::new(point(0, 0), DEFAULT_SIZE);

        core.set_event_mask(
            EventMask::KEYBOARD | EventMask::POINTER_BUTTONS | EventMask::SCROLL | EventMask::FOCUS,
        );

        let font = Font::default().with_size(FONT_SIZE);
        let mut view = Self {
            core,
            parts: PartList::new(),
            lines: VecDeque::new(),
            max_lines: max_lines.max(1),
            first: 0,
            top: 0,
            follow: true,
            selection: None,
            timestamps: false,
            wrap: false,
            bold: font.with_style(FontStyle::BOLD),
            font,
            char_width: Cell::new(DEFAULT_CHAR_WIDTH),
            scroll_moved: false,
            wheel: 0.0,
        };

        view.set_behavior(Behavior::FOCUSABLE);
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

    /// Sets the view's size.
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

    /// Sets whether lines appended with a stamp show it.
    ///
    /// # Arguments
    ///
    /// * `show` - `true` to show stamps.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn timestamps(mut self, show: bool) -> Self {
        self.set_timestamps(show);
        self
    }

    /// Sets whether long lines continue on the next rows.
    ///
    /// # Arguments
    ///
    /// * `wrap` - `true` to wrap.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn wrap(mut self, wrap: bool) -> Self {
        self.set_wrap(wrap);
        self
    }

    /// Adds a line at the end.  Text with line breaks becomes one line per break; an empty text
    /// is one empty line.  Lines past `max_lines` are dropped from the start.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    /// * `level` - How serious it is.
    pub fn append(&mut self, text: &str, level: LogLevel) {
        self.append_stamped("", text, level);
    }

    /// Adds a line with a timestamp, shown when [`LogView::timestamps`] is on.
    ///
    /// # Arguments
    ///
    /// * `stamp` - The timestamp, as text such as `12:04:31`; empty for none.
    /// * `text` - The text, as in [`LogView::append`].
    /// * `level` - How serious it is.
    pub fn append_stamped(&mut self, stamp: &str, text: &str, level: LogLevel) {
        if text.is_empty() {
            self.push(stamp, "", level);
        }

        for line in text.lines() {
            self.push(stamp, line, level);
        }

        self.trim();
        self.changed();
    }

    /// Removes every line, selects nothing, and follows the tail again.
    pub fn clear(&mut self) {
        self.first += self.lines.len() as u64;
        self.lines.clear();
        self.selection = None;
        self.top = 0;
        self.follow = true;
        self.changed();
    }

    /// Returns the number of lines kept.
    ///
    /// # Returns
    ///
    /// The count, never more than [`LogView::max_lines`].
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    /// Returns whether no lines are kept.
    ///
    /// # Returns
    ///
    /// `true` for an empty view.
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Returns the most lines kept.
    ///
    /// # Returns
    ///
    /// The limit.
    pub fn max_lines(&self) -> usize {
        self.max_lines
    }

    /// Changes the most lines kept, dropping the oldest at once if there are more.
    ///
    /// # Arguments
    ///
    /// * `max_lines` - The limit (at least 1).
    pub fn set_max_lines(&mut self, max_lines: usize) {
        self.max_lines = max_lines.max(1);
        self.trim();
        self.changed();
    }

    /// Returns the number of the oldest kept line.  Line numbers count every line ever appended,
    /// so they stay the same as old lines are dropped.
    ///
    /// # Returns
    ///
    /// The number; 0 until a line is dropped.
    pub fn first_number(&self) -> u64 {
        self.first
    }

    /// Returns a line's text and level.
    ///
    /// # Arguments
    ///
    /// * `number` - The line's number, as in [`LineActivated::line`].
    ///
    /// # Returns
    ///
    /// The text and level, or `None` if the line was dropped or not appended yet.
    pub fn get_line(&self, number: u64) -> Option<(&str, LogLevel)> {
        let index = usize::try_from(number.checked_sub(self.first)?).ok()?;

        self.lines
            .get(index)
            .map(|line| (line.text.as_str(), line.level))
    }

    /// Sets whether stamps are shown.
    ///
    /// # Arguments
    ///
    /// * `show` - `true` to show stamps.
    pub fn set_timestamps(&mut self, show: bool) {
        self.timestamps = show;
        self.changed();
    }

    /// Returns whether stamps are shown.
    ///
    /// # Returns
    ///
    /// `true` if they are.
    pub fn get_timestamps(&self) -> bool {
        self.timestamps
    }

    /// Sets whether long lines continue on the next rows.
    ///
    /// # Arguments
    ///
    /// * `wrap` - `true` to wrap.
    pub fn set_wrap(&mut self, wrap: bool) {
        self.wrap = wrap;
        self.changed();
    }

    /// Returns whether long lines continue on the next rows.
    ///
    /// # Returns
    ///
    /// `true` if they do.
    pub fn get_wrap(&self) -> bool {
        self.wrap
    }

    /// Returns whether the view stays at the newest line.
    ///
    /// # Returns
    ///
    /// `true` until the user scrolls up, or [`LogView::scroll_to`] leaves the end.
    pub fn is_following(&self) -> bool {
        self.follow
    }

    /// Returns whether the "Jump to end" button is shown: the view is not following the tail.
    ///
    /// # Returns
    ///
    /// `true` while it is.
    pub fn jump_visible(&self) -> bool {
        !self.follow
    }

    /// Scrolls to the newest line and follows the tail again.
    pub fn jump_to_end(&mut self) {
        self.follow = true;
        self.changed();
    }

    /// Returns the first line in view.
    ///
    /// # Returns
    ///
    /// The line's position among the kept lines, the oldest being 0.
    pub fn first_visible(&self) -> usize {
        if self.follow {
            self.max_top()
        } else {
            self.top.min(self.max_top())
        }
    }

    /// Scrolls so a line is the first in view (as far as the end allows).  Scrolling short of
    /// the end stops following the tail.
    ///
    /// # Arguments
    ///
    /// * `index` - The line's position among the kept lines, the oldest being 0.
    pub fn scroll_to(&mut self, index: usize) {
        let top = index.min(self.max_top());

        self.top = top;
        self.follow = top >= self.max_top();
        self.changed();
    }

    /// Returns the selected lines' numbers.
    ///
    /// # Returns
    ///
    /// The first and last number, both included, or `None` if nothing is selected.
    pub fn selection(&self) -> Option<(u64, u64)> {
        self.selection.map(Selection::range)
    }

    /// Selects lines.
    ///
    /// # Arguments
    ///
    /// * `first` - The first line's number.
    /// * `last` - The last line's number.  Numbers that are not kept are clamped to the lines
    ///   that are; nothing is selected when no lines are kept.
    pub fn select(&mut self, first: u64, last: u64) {
        let Some(end) = self.last_number() else {
            self.selection = None;
            self.changed();
            return;
        };
        let clamp = |number: u64| number.clamp(self.first, end);

        self.selection = Some(Selection {
            anchor: clamp(first),
            active: clamp(last),
        });
        self.changed();
    }

    /// Selects every kept line.
    pub fn select_all(&mut self) {
        if let Some(end) = self.last_number() {
            self.select(self.first, end);
        }
    }

    /// Selects nothing.
    pub fn clear_selection(&mut self) {
        self.selection = None;
        self.changed();
    }

    /// Returns the text of the selected lines: what Ctrl+C copies.
    ///
    /// # Returns
    ///
    /// The lines, one per line, with their stamps when stamps are shown; or `None` if nothing is
    /// selected.
    pub fn selected_text(&self) -> Option<String> {
        let (first, last) = self.selection()?;
        let from = usize::try_from(first.checked_sub(self.first)?).ok()?;
        let to = usize::try_from(last.checked_sub(self.first)?).ok()?;
        let text = self
            .lines
            .iter()
            .skip(from)
            .take(to + 1 - from)
            .map(|line| self.shown(line))
            .collect::<Vec<_>>()
            .join("\n");

        Some(text)
    }

    /// Returns the rows a line takes, which is 1 unless wrapping.
    ///
    /// # Arguments
    ///
    /// * `line` - The line's position among the kept lines.
    ///
    /// # Returns
    ///
    /// The row count, at least 1.
    pub fn rows_of(&self, line: usize) -> usize {
        match self.lines.get(line) {
            Some(line) if self.wrap => {
                let characters = self.shown(line).chars().count();

                characters.div_ceil(self.columns()).max(1)
            }
            _ => 1,
        }
    }

    /// Returns the part of the view that holds the scroll bar.
    ///
    /// # Returns
    ///
    /// The scroll bar's ID, or `None` before the view is added to a window.
    pub fn scroll_bar(&self) -> Option<WidgetId> {
        self.parts.get("scroll")
    }

    /// Returns where the "Jump to end" button is, relative to the view.
    ///
    /// # Returns
    ///
    /// The button's rectangle, whether or not it is shown.
    pub fn jump_rect(&self) -> Rect {
        let size = self.get_size();

        Rect::new(
            size.w
                .saturating_sub(DEFAULT_THICKNESS + JUMP_GAP + JUMP_SIZE) as i32,
            size.h.saturating_sub(FRAME + JUMP_GAP + JUMP_SIZE) as i32,
            JUMP_SIZE,
            JUMP_SIZE,
        )
    }

    /// Returns the line under a point.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the view.
    ///
    /// # Returns
    ///
    /// The line's position among the kept lines, or `None` for the frame, the scroll bar, or
    /// the space below the last line.
    pub fn line_at(&self, at: Point) -> Option<usize> {
        let size = self.get_size();

        if at.x < FRAME as i32
            || at.x >= size.w.saturating_sub(DEFAULT_THICKNESS) as i32
            || at.y < FRAME as i32
        {
            return None;
        }

        let row = (at.y - FRAME as i32) as usize / ROW_HEIGHT as usize;
        let mut line = self.first_visible();
        let mut start = 0;

        while line < self.lines.len() {
            start += self.rows_of(line);

            if row < start {
                return Some(line);
            }

            line += 1;
        }

        None
    }

    /// Adds one line, without trimming.
    ///
    /// # Arguments
    ///
    /// * `stamp` - The timestamp text.
    /// * `text` - The text.
    /// * `level` - The level.
    fn push(&mut self, stamp: &str, text: &str, level: LogLevel) {
        self.lines.push_back(Line {
            text: text.to_string(),
            level,
            stamp: stamp.to_string(),
        });
    }

    /// Drops the oldest lines past the limit.  A view scrolled up keeps showing the same lines,
    /// and a selection loses the lines that went.
    fn trim(&mut self) {
        let extra = self.lines.len().saturating_sub(self.max_lines);

        if extra == 0 {
            return;
        }

        self.lines.drain(..extra);
        self.first += extra as u64;
        self.top = self.top.saturating_sub(extra);

        if let Some(selection) = self.selection {
            let (_, last) = selection.range();

            self.selection = (last >= self.first).then_some(Selection {
                anchor: selection.anchor.max(self.first),
                active: selection.active.max(self.first),
            });
        }
    }

    /// Notes that what is shown has changed.
    fn changed(&mut self) {
        self.set_invalidated(true);
        self.request_arrange_parts();
    }

    /// Returns the number of the newest line.
    ///
    /// # Returns
    ///
    /// The number, or `None` for an empty view.
    fn last_number(&self) -> Option<u64> {
        (!self.lines.is_empty()).then(|| self.first + self.lines.len() as u64 - 1)
    }

    /// Returns the text drawn for a line: the stamp, if shown, then the text.
    ///
    /// # Arguments
    ///
    /// * `line` - The line.
    ///
    /// # Returns
    ///
    /// The text.
    fn shown(&self, line: &Line) -> String {
        if self.timestamps && !line.stamp.is_empty() {
            format!("{} {}", line.stamp, line.text)
        } else {
            line.text.clone()
        }
    }

    /// Returns the rows that fit in the view.
    ///
    /// # Returns
    ///
    /// The count, at least 1.
    fn visible_rows(&self) -> usize {
        ((self.get_size().h.saturating_sub(2 * FRAME)) / ROW_HEIGHT).max(1) as usize
    }

    /// Returns the width the lines are drawn in.
    ///
    /// # Returns
    ///
    /// The width, in pixels, from the frame to the scroll bar.
    fn content_width(&self) -> u32 {
        self.get_size().w.saturating_sub(FRAME + DEFAULT_THICKNESS)
    }

    /// Returns how many characters fit in a row of text, for wrapping.
    ///
    /// # Returns
    ///
    /// The count, at least 1.
    fn columns(&self) -> usize {
        let room = self.content_width().saturating_sub(MARGIN_WIDTH + TEXT_GAP);

        (room / self.char_width.get().max(1)).max(1) as usize
    }

    /// Returns the last position the first visible line can have: the one that fills the view
    /// with the newest lines.
    ///
    /// # Returns
    ///
    /// The position among the kept lines.
    fn max_top(&self) -> usize {
        let len = self.lines.len();
        let visible = self.visible_rows();

        if !self.wrap {
            return len.saturating_sub(visible);
        }

        let mut used = 0;
        let mut top = len;

        while top > 0 {
            let rows = self.rows_of(top - 1);

            if used + rows > visible {
                break;
            }

            used += rows;
            top -= 1;
        }

        // A line taller than the view still has to be reachable.
        if top == len {
            len.saturating_sub(1)
        } else {
            top
        }
    }

    /// Scrolls by lines.  Reaching the end follows the tail; leaving it stops following.
    ///
    /// # Arguments
    ///
    /// * `lines` - How far; positive shows later lines.
    ///
    /// # Returns
    ///
    /// `true` if the view moved.
    fn scroll_by(&mut self, lines: i64) -> bool {
        let max = self.max_top();
        let before = self.first_visible();
        let top = (before as i64 + lines).clamp(0, max as i64) as usize;

        self.top = top;
        self.follow = top >= max;

        if top != before {
            self.changed();
        }

        top != before
    }

    /// Scrolls so a line is in view, the least needed.
    ///
    /// # Arguments
    ///
    /// * `index` - The line's position among the kept lines.
    fn reveal(&mut self, index: usize) {
        let mut top = self.first_visible();

        if index < top {
            top = index;
        } else if self.wrap {
            // Walk back from the line, so the cost is bounded by the rows in view.
            let mut first = index;
            let mut used = self.rows_of(index);

            while first > top && used + self.rows_of(first - 1) <= self.visible_rows() {
                first -= 1;
                used += self.rows_of(first);
            }

            top = first;
        } else if index >= top + self.visible_rows() {
            top = index + 1 - self.visible_rows();
        }

        self.top = top.min(self.max_top());
        self.follow = self.top >= self.max_top();
    }

    /// Makes one line the selection, or extends the selection to it.
    ///
    /// # Arguments
    ///
    /// * `index` - The line's position among the kept lines.
    /// * `extend` - `true` to keep the selection's anchor.
    fn select_line(&mut self, index: usize, extend: bool) {
        let number = self.first + index as u64;
        let anchor = match self.selection {
            Some(selection) if extend => selection.anchor,
            _ => number,
        };

        self.selection = Some(Selection {
            anchor,
            active: number,
        });
        self.changed();
    }

    /// Posts the activation of a line.
    ///
    /// # Arguments
    ///
    /// * `index` - The line's position among the kept lines.
    /// * `ctx` - Posts [`LineActivated`].
    fn activate(&self, index: usize, ctx: &mut EventCtx) {
        if let Some(line) = self.lines.get(index) {
            ctx.post(
                EventTarget::ApplicationOnly,
                LineActivated {
                    id: self.get_id(),
                    line: self.first + index as u64,
                    text: line.text.clone(),
                },
            );
        }
    }

    /// Handles a left button press.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the view.
    /// * `count` - The click count.
    /// * `shift` - Whether Shift is held.
    /// * `ctx` - Posts [`LineActivated`].
    fn press(&mut self, at: Point, count: u8, shift: bool, ctx: &mut EventCtx) {
        let jump = self.jump_rect();

        if self.jump_visible() && jump.contains(at.x, at.y) {
            self.jump_to_end();
        } else if let Some(index) = self.line_at(at) {
            self.select_line(index, shift);

            if count >= 2 {
                self.activate(index, ctx);
            }
        }
    }

    /// Handles a key.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifier keys held.
    /// * `ctx` - Copies to the clipboard and posts [`LineActivated`].
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys the view used.
    fn key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        let command = modifiers.intersects(Modifiers::CTRL | Modifiers::GUI);
        let extend = modifiers.contains(Modifiers::SHIFT);

        if modifiers.contains(Modifiers::ALT) {
            return Propagation::Continue;
        }

        let Some(last) = self.lines.len().checked_sub(1) else {
            return Propagation::Continue;
        };
        let active = self
            .selection
            .map(|s| (s.active.saturating_sub(self.first)) as usize)
            .unwrap_or(last)
            .min(last);
        let page = self.visible_rows().saturating_sub(1).max(1);

        match key {
            Key::Char('a') if command => self.select_all(),
            Key::Char('c') | Key::Insert if command => {
                if let Some(text) = self.selected_text() {
                    ctx.set_clipboard_text(text);
                }
            }
            Key::Return | Key::KpEnter => {
                if self.selection.is_some() {
                    self.activate(active, ctx);
                }
            }
            Key::End => {
                self.jump_to_end();

                if extend || self.selection.is_some() {
                    self.select_line(last, extend);
                }
            }
            Key::Home | Key::Up | Key::Down | Key::PageUp | Key::PageDown => {
                let target = match key {
                    Key::Home => 0,
                    Key::Up if self.selection.is_some() => active.saturating_sub(1),
                    Key::Down if self.selection.is_some() => (active + 1).min(last),
                    Key::PageUp => active.saturating_sub(page),
                    Key::PageDown => (active + page).min(last),
                    Key::Up | Key::Down => last,
                    _ => return Propagation::Continue,
                };

                self.select_line(target, extend);
                self.reveal(target);
            }
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }

    /// Draws a warning's outlined triangle.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `x` - The left edge of the marker's space.
    /// * `y` - The top edge of the row.
    /// * `color` - The marker's color.
    fn paint_triangle(p: &mut dyn Painter, x: i32, y: i32, color: Color) {
        let (apex, left, right) = (point(x + 6, y + 4), point(x, y + 15), point(x + 12, y + 15));

        p.line(apex, left, color);
        p.line(apex, right, color);
        p.line(left, right, color);
    }

    /// Draws the "Jump to end" button: a framed down-pointing triangle.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    fn paint_jump(&self, p: &mut dyn Painter) {
        let button = self.jump_rect();
        let center = button.x + button.w as i32 / 2;
        let top = button.y + 8;

        p.fill_rect(button, Color::WHITE);
        paint::border_rect(p, button, INK, 2);

        for step in 0..6 {
            p.line(
                point(center - 5 + step, top + step),
                point(center + 5 - step, top + step),
                INK,
            );
        }
    }
}

impl Widget for LogView {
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
    /// A group named "Log", whose value is the selected lines, or the newest line when none are
    /// selected.
    fn accessibility(&self) -> AccessInfo {
        let value = self.selected_text().unwrap_or_else(|| {
            self.lines
                .back()
                .map(|line| self.shown(line))
                .unwrap_or_default()
        });

        AccessInfo::of(self, Role::Group)
            .with_literal_name("Log")
            .with_value(value)
    }

    /// Draws the lines in view flat: white, with a one-pixel frame, a margin marker and bold text
    /// on warnings and errors, and the selected lines inverted.  Only the lines in view are
    /// drawn.  A foreground, background, or font set with [`Widget::set_style`] overrides the
    /// view's.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the view.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let font = appearance.font.as_ref().map_or(&self.font, |s| &s.font);
        let normal = TextStyle::new(font.clone(), INK, TextJustify::Left);
        let bold = TextStyle::new(self.bold.clone(), INK, TextJustify::Left);
        let ink = appearance.foreground.unwrap_or(INK);

        self.char_width.set(p.text_width(&normal, "0").max(1));
        paint::fill(p, appearance.background.unwrap_or(Color::WHITE));

        let area = Rect::new(
            FRAME as i32,
            FRAME as i32,
            self.content_width(),
            self.get_size().h.saturating_sub(2 * FRAME),
        );
        let columns = self.columns();
        let visible = self.visible_rows();
        let selected = self.selection();
        let mut row = 0;
        let mut index = self.first_visible();

        p.clip(Some(area));

        while row < visible && index < self.lines.len() {
            let line = &self.lines[index];
            let number = self.first + index as u64;
            let shown = self.shown(line);
            let pieces = if self.wrap {
                wrap_columns(&shown, columns)
            } else {
                vec![shown.as_str()]
            };
            let inverted = selected.is_some_and(|(a, b)| (a..=b).contains(&number));
            let (fill, color) = paint::pressed_colors(inverted, Color::WHITE, ink);
            let style = if line.level.is_marked() {
                &bold
            } else {
                &normal
            };

            for (n, piece) in pieces.iter().enumerate() {
                if row >= visible {
                    break;
                }

                let y = area.y + (row as u32 * ROW_HEIGHT) as i32;
                let band = Rect::new(area.x, y, area.w, ROW_HEIGHT);

                if inverted {
                    p.fill_rect(band, fill);
                }

                if n == 0 {
                    let x = area.x + 5;

                    match line.level {
                        LogLevel::Warning => Self::paint_triangle(p, x, y, color),
                        LogLevel::Error => p.fill_rect(Rect::new(x + 1, y + 5, 10, 10), color),
                        _ => {}
                    }
                }

                let text = Rect::new(
                    area.x + MARGIN_WIDTH as i32,
                    y,
                    area.w.saturating_sub(MARGIN_WIDTH + TEXT_GAP),
                    ROW_HEIGHT,
                );

                paint::text(p, text, style, color, piece, Truncate::None);
                row += 1;
            }

            index += 1;
        }

        p.clip(None);

        if self.jump_visible() {
            self.paint_jump(p);
        }

        paint::border(p, self.get_size(), INK, FRAME as u8);
    }

    /// Handles clicks on the lines and the "Jump to end" button, the wheel, and, while focused,
    /// the keyboard.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Posts [`LineActivated`], copies to the clipboard, and gives the view's
    ///   position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events the view used.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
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

                self.press(at, *count, shift, ctx);
                Propagation::Stop
            }
            Event::Scrolled { precise, .. } => {
                self.wheel += -precise.y * WHEEL_LINES;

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

impl Composite for LogView {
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
            let top = (bar.get_value() * max as f64).round() as usize;

            self.top = top.min(max);
            self.follow = self.top >= max;
            self.set_invalidated(true);
        }

        let top = self.first_visible();
        let len = self.lines.len().max(1) as f64;
        let visible = self.visible_rows() as f64;

        if let Some(bar) = cache.get_as_mut::<ScrollBar>(id) {
            bar.set_proportion(visible, len);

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

/// Callbacks for log view events, registered by view ID.
pub trait LogViewCallbacks<S> {
    /// Registers a callback that runs each time a line is activated.
    ///
    /// # Arguments
    ///
    /// * `id` - The view.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the view's ID, the
    ///   line's number, and its text.
    fn on_line_activate<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, u64, &str) + 'static;
}

impl<S: 'static> LogViewCallbacks<S> for Engine<S> {
    /// See [`LogViewCallbacks::on_line_activate`].
    ///
    /// # Arguments
    ///
    /// * `id` - The view.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the view's ID, the
    ///   line's number, and its text.
    fn on_line_activate<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, u64, &str) + 'static,
    {
        self.on_custom::<LineActivated, _>(move |state, ui, _source, activated| {
            if activated.id == id {
                callback(state, ui, id, activated.line, &activated.text);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a view showing `rows` lines, with `count` plain lines appended.
    fn filled(rows: u32, count: usize) -> LogView {
        let mut view = LogView::new(1000).size(300, rows * ROW_HEIGHT + 2);

        for n in 0..count {
            view.append(&format!("line {n}"), LogLevel::Plain);
        }

        view
    }

    #[test]
    fn wrapping_breaks_after_as_many_characters_as_fit() {
        assert_eq!(wrap_columns("abcdefg", 3), ["abc", "def", "g"]);
        assert_eq!(wrap_columns("abc", 3), ["abc"]);
        assert_eq!(wrap_columns("", 3), [""]);
        assert_eq!(wrap_columns("äöüß", 2), ["äö", "üß"]);
        assert_eq!(wrap_columns("ab", 0), ["a", "b"]);
    }

    #[test]
    fn appending_past_the_limit_drops_the_oldest_lines() {
        let mut view = LogView::new(3);

        for n in 0..5 {
            view.append(&format!("line {n}"), LogLevel::Plain);
        }

        assert_eq!(view.len(), 3);
        assert_eq!(view.first_number(), 2);
        assert_eq!(view.get_line(1), None);
        assert_eq!(view.get_line(2), Some(("line 2", LogLevel::Plain)));
    }

    #[test]
    fn text_with_line_breaks_becomes_several_lines() {
        let mut view = LogView::new(10);

        view.append("a\r\nb\n", LogLevel::Info);
        view.append("", LogLevel::Plain);

        assert_eq!(view.len(), 3);
        assert_eq!(view.get_line(1), Some(("b", LogLevel::Info)));
        assert_eq!(view.get_line(2), Some(("", LogLevel::Plain)));
    }

    #[test]
    fn the_view_follows_the_tail_until_scrolled_up() {
        let mut view = filled(4, 10);

        assert!(view.is_following());
        assert_eq!(view.first_visible(), 6);

        assert!(view.scroll_by(-2));
        assert!(!view.is_following());
        assert!(view.jump_visible());

        view.append("more", LogLevel::Plain);
        assert_eq!(view.first_visible(), 4);

        assert!(view.scroll_by(100));
        assert!(view.is_following());
        assert!(!view.jump_visible());
        assert_eq!(view.first_visible(), 7);
    }

    #[test]
    fn trimming_keeps_a_scrolled_up_view_on_the_same_lines() {
        let mut view = LogView::new(10).size(300, 4 * ROW_HEIGHT + 2);

        for n in 0..10 {
            view.append(&format!("line {n}"), LogLevel::Plain);
        }

        view.scroll_to(3);
        assert!(!view.is_following());

        let before = view.first_number() + view.first_visible() as u64;

        view.append("one", LogLevel::Plain);
        view.append("two", LogLevel::Plain);

        assert_eq!(view.first_number() + view.first_visible() as u64, before);
    }

    #[test]
    fn selection_survives_trimming_only_for_lines_that_remain() {
        let mut view = LogView::new(5);

        for n in 0..5 {
            view.append(&format!("line {n}"), LogLevel::Plain);
        }

        view.select(1, 3);
        view.append("five", LogLevel::Plain);
        view.append("six", LogLevel::Plain);
        assert_eq!(view.selection(), Some((2, 3)));

        view.append("seven", LogLevel::Plain);
        view.append("eight", LogLevel::Plain);
        assert_eq!(view.selection(), None);
    }

    #[test]
    fn selected_text_joins_the_lines_with_their_stamps_when_shown() {
        let mut view = LogView::new(10);

        view.append_stamped("10:00", "start", LogLevel::Info);
        view.append_stamped("10:01", "stop", LogLevel::Plain);
        view.select_all();

        assert_eq!(view.selected_text().as_deref(), Some("start\nstop"));

        view.set_timestamps(true);
        assert_eq!(
            view.selected_text().as_deref(),
            Some("10:00 start\n10:01 stop")
        );
    }

    #[test]
    fn selecting_clamps_to_the_kept_lines_and_needs_some() {
        let mut view = LogView::new(10);

        view.select(0, 5);
        assert_eq!(view.selection(), None);

        view.append("a", LogLevel::Plain);
        view.append("b", LogLevel::Plain);
        view.select(5, 0);
        assert_eq!(view.selection(), Some((0, 1)));
    }

    #[test]
    fn lines_are_found_by_their_row() {
        let view = filled(4, 10);
        let row = |n: i32| point(20, 1 + n * ROW_HEIGHT as i32 + 3);

        assert_eq!(view.line_at(row(0)), Some(6));
        assert_eq!(view.line_at(row(3)), Some(9));
        assert_eq!(view.line_at(row(4)), None);
        assert_eq!(view.line_at(point(0, 5)), None);
        assert_eq!(view.line_at(point(290, 5)), None);
    }

    #[test]
    fn a_wrapped_line_takes_several_rows() {
        let mut view = LogView::new(10).size(300, 4 * ROW_HEIGHT + 2).wrap(true);
        let columns = view.columns();

        view.append(&"x".repeat(columns * 2 + 1), LogLevel::Plain);
        view.append("short", LogLevel::Plain);

        assert_eq!(view.rows_of(0), 3);
        assert_eq!(view.rows_of(1), 1);
        assert_eq!(view.first_visible(), 0);

        view.append("third", LogLevel::Plain);
        assert_eq!(view.first_visible(), 1);
        assert_eq!(view.line_at(point(20, 1 + ROW_HEIGHT as i32 + 3)), Some(2));
    }

    #[test]
    fn clearing_forgets_the_lines_but_not_their_numbers() {
        let mut view = filled(4, 3);

        view.scroll_by(-1);
        view.clear();
        view.append("fresh", LogLevel::Plain);

        assert_eq!(view.len(), 1);
        assert_eq!(view.first_number(), 3);
        assert!(view.is_following());
    }

    #[test]
    fn only_warnings_and_errors_are_marked() {
        assert!(LogLevel::Warning.is_marked());
        assert!(LogLevel::Error.is_marked());
        assert!(!LogLevel::Plain.is_marked());
        assert!(!LogLevel::Info.is_marked());
        assert_eq!(LogLevel::from_name("error"), Some(LogLevel::Error));
        assert_eq!(LogLevel::from_name("loud"), None);
    }

    #[test]
    fn a_hundred_thousand_lines_are_trimmed_to_the_limit() {
        let mut view = LogView::new(500);

        for n in 0..100_000 {
            view.append("compiling", LogLevel::Plain);
            let _ = n;
        }

        assert_eq!(view.len(), 500);
        assert_eq!(view.first_number(), 99_500);
    }
}
