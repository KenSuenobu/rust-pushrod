// TextArea Widget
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

//! # TextArea
//!
//! Multi-line plain text, for notes, descriptions, and logs: line wrapping, a caret and a
//! selection across lines, the clipboard, undo, a read-only mode, and [`TextArea::append`] for
//! log output.
//!
//! ```text
//! +-------------------------------------+--+
//! | Dear Customer,                      |^ |
//! | Thanks for the [quick update]       |##|
//! | on the release.|                    |  |
//! |                                     |v |
//! +-------------------------------------+--+
//! ```
//!
//! * **Lines and rows:** the text is a list of lines, each ended by a line break (`\n`).  A line
//!   wider than the text area wraps into several rows, breaking after a space where it can (a
//!   word longer than a row breaks where it must).  Wrapping follows the area's width and font.
//! * **Typing and editing:** typed text goes in at the caret, replacing the selection.  Return
//!   starts a new line.  Backspace and Delete remove a character or the selection, and join two
//!   lines at a line break.  Tab is left to the focus order, so it moves to the next widget.
//! * **Key bindings:** the editing keys come from [`KeyBindings`], as in a
//!   [`TextField`](crate::text_field::TextField): the application's unless the area has its own
//!   ([`TextArea::key_bindings`]).  Home and End go to the start and end of the line.  Up and
//!   Down move by row, keeping the caret's horizontal place; Page Up and Page Down by a page;
//!   Ctrl+Home and Ctrl+End (Cmd+Up and Cmd+Down on macOS) to the start and end of the text.
//!   Shift with any of them extends the selection.
//! * **Mouse:** a click places the caret, a drag selects (scrolling when it leaves the area), a
//!   Shift+click extends the selection, a double click selects a word, and a triple click a
//!   line.  The wheel scrolls three rows a step.
//! * **Clipboard:** the Select All, Copy, Cut and Paste commands of the key bindings.  A paste
//!   keeps its line breaks, turns each tab into four spaces, and drops other control characters.
//!   On X11 and Wayland a finished selection is offered as the primary selection, and a middle
//!   click pastes it.
//! * **Input methods (IME):** the composition text is drawn underlined at the caret and stays out
//!   of [`TextArea::text`] (and sends no `TextChanged`) until it is committed.  The caret is
//!   reported through [`Widget::text_input_rect`], so the platform's candidate window follows it.
//! * **Undo:** Undo and Redo go to the engine's one undo stack (`EventCtx::request_undo`), which
//!   records each edit through the `text` property.  Typing merges into one step; a paste is a
//!   step of its own.
//! * **Read-only:** [`TextArea::read_only`] refuses every edit but keeps selecting, copying and
//!   scrolling, and draws no caret: the mode for logs.  [`TextArea::append`] still adds text,
//!   and keeps the end of the text in view if it was in view.
//! * **Scrolling:** the scroll bar at the right edge always shows; its arrows scroll a row, the
//!   track a page, and the thumb drags.  The caret is kept in view while editing.
//! * **Drawing:** only the rows in view are drawn, and a line is measured for wrapping only when
//!   it changes (or the width or font does), so ten thousand lines scroll as smoothly as ten.
//!   Drawn flat, as in the design mockup: a white box with a one-pixel border, the selection
//!   inverted, the caret a one-pixel line.  The focus shows as the engine's focus outline.
//!
//! It emits `TextChanged { id }` after every edit (not after [`TextArea::set_text`] or
//! [`TextArea::append`]; once for a whole paste), `EditingFinished { id }` when it loses the focus,
//! and `ViewportChanged { id, offset }` when the user scrolls it (`offset.y` is the first row shown).

use crate::theme::theme;
use pushrod::accessibility::{AccessActions, AccessInfo, Role, TextSelection};
use pushrod::color::Color;
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::pointer::PointerShape;
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_text, set_core_property, track,
};
use pushrod::registry::PropertyValue;
use pushrod::text::boundaries;
use pushrod::text::{EditCommand, KeyBindings};
use pushrod::widget::{Behavior, Widget, WidgetCore};
use std::cell::{Cell, RefCell};
use std::time::Duration;

pub mod wrap;

use crate::scroll_bar::{DEFAULT_THICKNESS, MIN_THUMB_LENGTH};
use wrap::{Wrap, row_in_line};

/// The space between the border and the text, in pixels.
pub const PADDING: u32 = 5;

/// How many rows one step of the mouse wheel scrolls.
pub const WHEEL_ROWS: f32 = 3.0;

/// How many spaces a tab becomes when it is typed or pasted.
pub const TAB_SPACES: usize = 4;

/// How long the caret stays on, then off, in milliseconds.
const BLINK_MS: u64 = 500;

/// How far the thumb is inset from the sides of the scroll bar, in pixels.
const THUMB_INSET: u32 = 2;

/// A place in the text: a line, and a column in it.
///
/// Positions sort in reading order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TextPosition {
    /// The line, from `0`.
    pub line: usize,
    /// The column, in `char`s (code points) from the start of the line.  It is always between
    /// two user-perceived characters (a cluster boundary).
    pub column: usize,
}

impl TextPosition {
    /// Creates a position.
    ///
    /// # Arguments
    ///
    /// * `line` - The line, from `0`.
    /// * `column` - The column, in `char`s from the start of the line.
    ///
    /// # Returns
    ///
    /// The position.
    pub fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

/// The input method's composition (pre-edit) text: drawn underlined at the caret, but not part of
/// the text until it is committed.
#[derive(Debug, Clone, PartialEq)]
struct Preedit {
    /// The composition text.
    chars: Vec<char>,
    /// The input method's cursor inside the composition, in characters.
    cursor: usize,
}

/// A row as the text area shows it: part of one line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Row {
    /// The line the row is part of.
    line: usize,
    /// The first column of the row.
    start: usize,
    /// The column after the row's last character.
    end: usize,
    /// Whether it is the line's last row.
    last: bool,
}

/// A row measured at the last paint, so a click or Up and Down can find a column from an x
/// position.
#[derive(Debug, Clone)]
struct MeasuredRow {
    /// The row, counted from the top of the text.
    row: usize,
    /// The width of the row's first `n` characters, for every `n`.
    widths: Vec<u32>,
}

/// What the last paint measured.
#[derive(Debug, Default)]
struct Metrics {
    /// The height of a row; `0` before the first paint.
    line_height: u32,
    /// The average width of a character, for rows not measured.
    char_width: u32,
    /// The rows in view, and one above and below.
    rows: Vec<MeasuredRow>,
    /// The caret as drawn, in the area's own coordinates.
    caret: Option<Rect>,
}

/// Multi-line plain text editing.  See the [module documentation](self) for its behavior.
///
/// # Examples
///
/// ```rust
/// use pushrod_widgets::text_area::TextArea;
///
/// let notes = TextArea::new()
///     .at(20, 20)
///     .size(320, 120)
///     .with_text("Dear Customer,\nThanks for the quick update");
///
/// assert_eq!(notes.line_count(), 2);
/// assert_eq!(notes.line(1), Some("Thanks for the quick update".to_string()));
/// ```
#[derive(Debug)]
pub struct TextArea {
    core: WidgetCore,
    style: TextStyle,
    /// The text, one entry per line; never empty.
    lines: Vec<Vec<char>>,
    caret: TextPosition,
    anchor: TextPosition,
    /// Where Up and Down aim, in pixels from the left of the text, while they repeat.
    goal_x: Option<i32>,
    read_only: bool,
    placeholder: String,
    focused: bool,
    caret_on: bool,
    blink: Duration,
    /// Whether the mouse is selecting text.
    dragging: bool,
    /// Where the thumb was grabbed, from its top, while it is dragged.
    thumb_grab: Option<i32>,
    /// Wheel scrolling not yet scrolled: the fraction of a row.
    wheel: f32,
    /// The input method's composition, shown at the caret until it is committed.
    preedit: Option<Preedit>,
    /// The first row in view.
    top: Cell<usize>,
    /// Whether the next paint scrolls the caret into view.
    reveal: Cell<bool>,
    /// Whether the next paint scrolls to the end (text was appended while the end showed).
    follow: Cell<bool>,
    wrap: RefCell<Wrap>,
    metrics: RefCell<Metrics>,
    /// The area's own key bindings; `None` uses the application's.
    key_bindings: Option<KeyBindings>,
}

impl Widget for TextArea {
    /// Returns the text area's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the text area's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Returns whether the engine asks the system for text input while the area has the focus.
    ///
    /// # Returns
    ///
    /// `true` unless the area is read-only.
    fn accepts_text_input(&self) -> bool {
        !self.read_only
    }

    /// Shows the I-beam over the text and the arrow over the scroll bar.
    ///
    /// # Arguments
    ///
    /// * `point` - The pointer position, in the area's own coordinates.
    ///
    /// # Returns
    ///
    /// [`PointerShape::Arrow`] or [`PointerShape::Text`].
    fn pointer_shape(&self, point: Point) -> Option<PointerShape> {
        Some(if self.bar_rect().contains(point.x, point.y) {
            PointerShape::Arrow
        } else {
            PointerShape::Text
        })
    }

    /// Lists the widget's properties: the core properties, then `text`, `read_only` and
    /// `placeholder`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("text", self.text()));
        list.push(Property::bool("read_only", self.read_only));
        list.push(Property::text("placeholder", self.placeholder.clone()));
        list
    }

    /// Sets a property by name; the widget's own, or else a core property.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed, `false` if the widget already had it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`](pushrod::error::Error::Property) if there is no such property, it is read only, or the value
    /// is the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "text" => {
                let text = expect_text(name, value)?.to_string();

                track(self, |w| w.set_text(&text))
            }
            "read_only" => {
                let on = expect_bool(name, value)?;

                track(self, |w| w.set_read_only(on))
            }
            "placeholder" => {
                let text = expect_text(name, value)?.to_string();

                track(self, |w| {
                    w.placeholder = text;
                    w.set_invalidated(true);
                })
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader: an editable text whose value is the whole text,
    /// with the selection.
    ///
    /// # Returns
    ///
    /// The role, name (the placeholder), value, selection, and actions.
    fn accessibility(&self) -> AccessInfo {
        let actions = if self.read_only {
            AccessActions::FOCUS
        } else {
            AccessActions::FOCUS | AccessActions::SET_TEXT
        };

        AccessInfo::of(self, Role::TextInput)
            .with_name(&self.placeholder)
            .with_value(self.text())
            .with_selection(TextSelection {
                anchor: self.flat_index(self.anchor),
                caret: self.flat_index(self.caret),
            })
            .with_actions(actions)
    }

    /// Draws the box, the rows in view (wrapping any line that changed since the last paint),
    /// the selection inverted, the caret, and the scroll bar.
    ///
    /// Colors set with [`Widget::set_style`] override the background (`background`), the border,
    /// caret and selection (`border_color`), and the text (`foreground`).
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the area.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let style = self.style();
        let ink = style.border_color.unwrap_or(theme().border);
        let text_color = style.foreground.unwrap_or(self.style.font_color);
        let font = style.font.as_ref().unwrap_or(&self.style);
        let area = self.text_rect();
        let line_height = p.line_height(font).max(1);

        paint::fill(p, style.background.unwrap_or(theme().background));

        // Wrap whatever changed, then settle the scroll position.
        self.wrap
            .borrow_mut()
            .update(font, area.w, &self.lines, &mut |chars: &[char]| {
                p.text_width(font, &chars.iter().collect::<String>())
            });

        let visible = (area.h / line_height).max(1) as usize;
        let total = self.wrap.borrow_mut().total();
        let max_top = total.saturating_sub(visible);
        let mut top = self.top.get();

        if self.follow.replace(false) {
            top = max_top;
        }

        if self.reveal.replace(false) {
            let row = self.row_of(self.caret);

            if row < top {
                top = row;
            } else if row >= top + visible {
                top = row + 1 - visible;
            }
        }

        top = top.min(max_top);
        self.top.set(top);

        // The rows in view, one more for a partly shown row, and one above and below so Up and
        // Down can find their column.
        let first = top.saturating_sub(1);
        let last = (top + visible + 2).min(total);
        let (from, to) = self.selection();
        let mut measured = Vec::with_capacity(last.saturating_sub(first));
        let mut caret_rect = None;
        let mut chars_seen = 0;
        let mut width_seen = 0;

        p.clip(Some(area));

        for row in first..last {
            let span = self.row(row);
            let chars = &self.lines[span.line][span.start..span.end];
            let widths: Vec<u32> = (0..=chars.len())
                .map(|n| p.text_width(font, &chars[..n].iter().collect::<String>()))
                .collect();

            chars_seen += chars.len();
            width_seen += widths.last().copied().unwrap_or(0);

            let composing = self
                .preedit
                .as_ref()
                .filter(|_| !self.read_only && self.row_of(from) == row);

            if let Some(preedit) = composing
                && row >= top
                && row <= top + visible
            {
                let y = area.y + ((row - top) as u32 * line_height) as i32;
                let at = (from.column - span.start).min(chars.len());

                caret_rect = Some(paint_composition(
                    p,
                    font,
                    (text_color, ink),
                    Rect::new(area.x, y, area.w, line_height),
                    (chars, at, widths[at]),
                    preedit,
                ));
            } else if row >= top && row <= top + visible {
                let y = area.y + ((row - top) as u32 * line_height) as i32;
                let text: String = chars.iter().collect();
                let full = widths.last().copied().unwrap_or(0);

                paint::text(
                    p,
                    Rect::new(area.x, y, full + 2, line_height),
                    font,
                    text_color,
                    &text,
                    Truncate::None,
                );

                // The selected part of the row, inverted.
                let row_from = TextPosition::new(span.line, span.start);
                let row_to = TextPosition::new(span.line, span.end);
                let start = from.max(row_from);
                let end = to.min(row_to);

                if start < end {
                    let a = start.column - span.start;
                    let b = end.column - span.start;
                    let left = area.x + widths[a] as i32;
                    let width = widths[b] - widths[a];

                    p.fill_rect(Rect::new(left, y, width, line_height), ink);
                    paint::text(
                        p,
                        Rect::new(left, y, width + 2, line_height),
                        font,
                        Color::WHITE,
                        &chars[a..b].iter().collect::<String>(),
                        Truncate::None,
                    );
                }

                // A selected line break shows as a small block after the line.
                if span.last && from <= row_to && to > row_to {
                    p.fill_rect(
                        Rect::new(
                            area.x + full as i32,
                            y,
                            (line_height / 3).max(2),
                            line_height,
                        ),
                        ink,
                    );
                }

                if self.row_of(self.caret) == row {
                    let x =
                        area.x + widths[(self.caret.column - span.start).min(chars.len())] as i32;

                    caret_rect = Some(Rect::new(x, y, 1, line_height));
                }
            }

            measured.push(MeasuredRow { row, widths });
        }

        if self.is_empty() && !self.placeholder.is_empty() {
            paint::text(
                p,
                Rect::new(area.x, area.y, area.w, line_height),
                font,
                theme().placeholder,
                &self.placeholder,
                Truncate::End,
            );
        }

        if let Some(rect) = caret_rect
            && self.focused
            && self.caret_on
            && !self.read_only
        {
            p.fill_rect(rect, ink);
        }

        p.clip(None);
        paint::border(
            p,
            bounds,
            ink,
            style.border_width.unwrap_or(theme().border_width),
        );
        self.paint_scroll_bar(p, ink, total, visible, top);

        let mut metrics = self.metrics.borrow_mut();

        metrics.line_height = line_height;
        metrics.char_width = if chars_seen > 0 {
            (width_seen / chars_seen as u32).max(1)
        } else {
            (u32::from(font.font.size()) / 2).max(1)
        };
        metrics.rows = measured;
        metrics.caret = caret_rect;
    }

    /// Returns where the caret was drawn at the last paint, so the platform's input-method
    /// candidate window can sit next to it.
    ///
    /// # Returns
    ///
    /// The caret rectangle in the area's own coordinates, or `None` when it was not in view.
    fn text_input_rect(&self) -> Option<Rect> {
        self.metrics.borrow().caret
    }

    /// Edits the text for typed text and keys, places the caret and selects with the mouse,
    /// scrolls with the wheel and the scroll bar, blinks the caret, and finishes editing when the
    /// focus leaves.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the area.
    /// * `ctx` - The context used to emit events, use the clipboard and undo, ask for animation
    ///   ticks, and turn window coordinates into the area's own.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what the area handled; [`Propagation::Continue`] for Tab,
    /// Escape, and anything else.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::TextComposing { text, cursor, .. } => {
                self.compose(text, *cursor);
                Propagation::Stop
            }
            Event::TextEntered { text, .. } => {
                self.preedit = None;
                self.enter_text(text, ctx);
                Propagation::Stop
            }
            Event::PasteText { text, .. } => {
                self.insert_text(text, ctx);
                Propagation::Stop
            }
            Event::KeyPressed { key, modifiers, .. } => self.on_key(*key, *modifiers, ctx),
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                count,
                ..
            } => {
                let local = point(position.x - ctx.origin().x, position.y - ctx.origin().y);

                self.on_press(local, *count, ctx);
                Propagation::Stop
            }
            Event::PointerPressed {
                button: MouseButton::Middle,
                position,
                ..
            } if ctx.primary_selection() && !self.read_only => {
                let local = point(position.x - ctx.origin().x, position.y - ctx.origin().y);
                let at = self.position_at(local);

                // The engine reads the primary selection only now and answers with `PasteText`.
                self.move_caret(at, false);
                ctx.request_primary_paste();
                Propagation::Stop
            }
            Event::PointerMoved { position, .. } if self.dragging || self.thumb_grab.is_some() => {
                let local = point(position.x - ctx.origin().x, position.y - ctx.origin().y);

                match self.thumb_grab {
                    Some(grab) => self.drag_thumb(local.y - grab, ctx),
                    None => {
                        let at = self.position_at(local);

                        self.move_caret(at, true);
                    }
                }

                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } if self.dragging || self.thumb_grab.is_some() => {
                if std::mem::take(&mut self.dragging) {
                    self.offer_selection(ctx);
                }

                self.thumb_grab = None;
                Propagation::Stop
            }
            Event::Scrolled { precise, .. } => {
                let rows = self.wheel - precise.y * WHEEL_ROWS;
                let whole = rows.trunc();

                self.wheel = rows - whole;

                if whole == 0.0 {
                    return Propagation::Stop;
                }

                if self.scroll_by(whole as i64, ctx) {
                    Propagation::Stop
                } else {
                    // At the end already: let a scrolling parent have it.
                    self.wheel = 0.0;
                    Propagation::Continue
                }
            }
            Event::FocusGained { .. } => {
                self.focused = true;
                self.restart_blink();
                ctx.request_animation();
                Propagation::Continue
            }
            Event::FocusLost { .. } => {
                self.focused = false;
                self.dragging = false;
                self.thumb_grab = None;
                self.preedit = None;
                self.set_invalidated(true);
                ctx.emit(Event::EditingFinished { id: self.get_id() });
                Propagation::Continue
            }
            Event::Tick { elapsed } => {
                if self.focused {
                    self.blink += *elapsed;

                    if self.blink >= Duration::from_millis(BLINK_MS) {
                        self.blink = Duration::ZERO;
                        self.caret_on = !self.caret_on;

                        if !self.read_only {
                            self.set_invalidated(true);
                        }
                    }

                    ctx.request_animation();
                }

                Propagation::Continue
            }
            _ => Propagation::Continue,
        }
    }
}

impl TextArea {
    /// Creates an empty text area.
    ///
    /// It is 320 by 120 pixels at the upper left-hand corner of its parent, can take keyboard
    /// focus, is editable, and has no placeholder.
    ///
    /// # Returns
    ///
    /// The new `TextArea`.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(320, 120));

        core.set_event_mask(
            EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::SCROLL
                | EventMask::KEYBOARD
                | EventMask::TEXT
                | EventMask::FOCUS
                | EventMask::TIMER,
        );

        let mut area = Self {
            core,
            style: TextStyle::new(theme().font.clone(), theme().text, TextJustify::Left),
            lines: vec![Vec::new()],
            caret: TextPosition::default(),
            anchor: TextPosition::default(),
            goal_x: None,
            read_only: false,
            placeholder: String::new(),
            focused: false,
            caret_on: true,
            blink: Duration::ZERO,
            dragging: false,
            thumb_grab: None,
            wheel: 0.0,
            preedit: None,
            top: Cell::new(0),
            reveal: Cell::new(false),
            follow: Cell::new(false),
            wrap: RefCell::new(Wrap::new(1)),
            metrics: RefCell::new(Metrics::default()),
            key_bindings: None,
        };

        area.set_behavior(Behavior::FOCUSABLE);
        area
    }

    /// Sets the upper left-hand corner, relative to the parent.
    ///
    /// # Arguments
    ///
    /// * `x` - Horizontal position in pixels.
    /// * `y` - Vertical position in pixels.
    ///
    /// # Returns
    ///
    /// The text area, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels, scroll bar included.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The text area, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets the starting text.
    ///
    /// # Arguments
    ///
    /// * `text` - The text; see [`TextArea::set_text`].
    ///
    /// # Returns
    ///
    /// The text area, for chaining.
    #[must_use]
    pub fn with_text(mut self, text: &str) -> Self {
        self.set_text(text);
        self
    }

    /// Sets the gray text shown while the area is empty.
    ///
    /// # Arguments
    ///
    /// * `text` - The placeholder.
    ///
    /// # Returns
    ///
    /// The text area, for chaining.
    #[must_use]
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// Makes the text area read-only (or editable again): no typing, deleting, cutting or
    /// pasting, and no caret, but selecting, copying and scrolling still work.  For logs.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` for read-only.
    ///
    /// # Returns
    ///
    /// The text area, for chaining.
    #[must_use]
    pub fn read_only(mut self, on: bool) -> Self {
        self.set_read_only(on);
        self
    }

    /// Makes the text area read-only or editable; see [`TextArea::read_only`].
    ///
    /// # Arguments
    ///
    /// * `on` - `true` for read-only.
    pub fn set_read_only(&mut self, on: bool) {
        self.read_only = on;
        self.set_invalidated(true);
    }

    /// Returns whether the text area is read-only.
    ///
    /// # Returns
    ///
    /// `true` if edits are refused.
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// Gives the text area key bindings of its own, in place of the application's
    /// (`Engine::set_key_bindings`).
    ///
    /// # Arguments
    ///
    /// * `bindings` - The bindings, such as [`KeyBindings::mac`].
    ///
    /// # Returns
    ///
    /// The text area, for chaining.
    #[must_use]
    pub fn key_bindings(mut self, bindings: KeyBindings) -> Self {
        self.key_bindings = Some(bindings);
        self
    }

    /// Returns the text.
    ///
    /// # Returns
    ///
    /// The lines, joined with `\n`.
    pub fn text(&self) -> String {
        let mut text = String::with_capacity(self.lines.iter().map(|l| l.len() + 1).sum());

        for (n, line) in self.lines.iter().enumerate() {
            if n > 0 {
                text.push('\n');
            }

            text.extend(line.iter());
        }

        text
    }

    /// Replaces the text, emitting nothing.  The caret goes to the end, the selection is
    /// cleared, and the view scrolls to the caret.
    ///
    /// # Arguments
    ///
    /// * `text` - The new text.  `\r\n` and `\r` become `\n`, a tab becomes four spaces, and
    ///   other control characters are dropped.
    pub fn set_text(&mut self, text: &str) {
        self.lines = split_lines(&normalize(text));
        self.wrap.borrow_mut().reset(self.lines.len());
        self.caret = self.end();
        self.anchor = self.caret;
        self.goal_x = None;
        self.reveal.set(true);
        self.restart_blink();
    }

    /// Adds text at the end, emitting nothing: the way to write a log.  If the end of the text
    /// was in view, it stays in view.  The caret and selection stay where they are, unless the
    /// caret was at the end, where it stays.
    ///
    /// # Arguments
    ///
    /// * `text` - The text to add, normalized as [`TextArea::set_text`] does.  Start it with
    ///   `\n` to begin a new line.
    pub fn append(&mut self, text: &str) {
        let added = normalize(text);

        if added.is_empty() {
            return;
        }

        let end = self.end();
        // A pending follow already stands for this append too, so a burst of appends checks the
        // view once.
        let follow = self.follow.get() || self.shows_end();
        let at_end = self.caret == end && self.anchor == end;
        let new_end = self.splice(end, end, &added);

        if at_end {
            self.caret = new_end;
            self.anchor = new_end;
        }

        if follow {
            self.follow.set(true);
        }

        self.set_invalidated(true);
    }

    /// Returns how many lines the text has.
    ///
    /// # Returns
    ///
    /// The line count; at least `1` (empty text is one empty line).
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// Returns one line of the text.
    ///
    /// # Arguments
    ///
    /// * `index` - The line, from `0`.
    ///
    /// # Returns
    ///
    /// The line without its line break, or `None` past the last line.
    pub fn line(&self, index: usize) -> Option<String> {
        self.lines.get(index).map(|l| l.iter().collect())
    }

    /// Returns the selected text.
    ///
    /// # Returns
    ///
    /// The selection, with `\n` between lines; empty if there is none.
    pub fn selected_text(&self) -> String {
        let (from, to) = self.selection();
        let mut text = String::new();

        for (line, chars) in self
            .lines
            .iter()
            .enumerate()
            .take(to.line + 1)
            .skip(from.line)
        {
            let start = if line == from.line { from.column } else { 0 };
            let end = if line == to.line {
                to.column
            } else {
                chars.len()
            };

            if line > from.line {
                text.push('\n');
            }

            text.extend(chars[start.min(end)..end].iter());
        }

        text
    }

    /// Returns where the caret is.
    ///
    /// # Returns
    ///
    /// The caret's line and column.
    pub fn caret(&self) -> TextPosition {
        self.caret
    }

    /// Selects text, from `anchor` (where the selection started) to `caret`.  Positions past the
    /// end of a line or of the text are moved back to it, and a column inside a character to its
    /// start.  The view scrolls to the caret on the next paint.
    ///
    /// # Arguments
    ///
    /// * `anchor` - The end of the selection that stays put.
    /// * `caret` - The end of the selection the caret is at; equal to `anchor` for no selection.
    pub fn select(&mut self, anchor: TextPosition, caret: TextPosition) {
        self.anchor = self.clamp(anchor);
        self.caret = self.clamp(caret);
        self.goal_x = None;
        self.reveal.set(true);
        self.restart_blink();
    }

    /// Returns the first row in view, counted from the top of the whole text (a wrapped line
    /// has a row for each part).
    ///
    /// # Returns
    ///
    /// The row, as the last paint left it.
    pub fn first_visible_row(&self) -> usize {
        self.top.get()
    }

    /// Returns how many rows the text has, as wrapped at the last paint.  A line not painted yet
    /// counts as one row.
    ///
    /// # Returns
    ///
    /// The row count.
    pub fn row_count(&self) -> usize {
        self.wrap.borrow_mut().total()
    }

    /// Inserts text at the caret, replacing the selection, as one edit: what a paste and an input
    /// method commit do.  Line breaks are kept (`\r\n` and `\r` become `\n`), a tab becomes four
    /// spaces, and other control characters are dropped.
    ///
    /// It emits one `TextChanged` and ends the undo step before and after itself
    /// ([`EventCtx::end_undo_step`]), so it is one undo step of its own.  A read-only area changes
    /// nothing.
    ///
    /// # Arguments
    ///
    /// * `text` - The text to insert, such as the clipboard's.
    /// * `ctx` - The context used to emit `TextChanged` and end the undo step.
    ///
    /// # Returns
    ///
    /// `true` if the text changed.
    pub fn insert_text(&mut self, text: &str, ctx: &mut EventCtx) -> bool {
        let inserted = normalize(text);
        let (from, to) = self.selection();

        if self.read_only || inserted.is_empty() {
            return false;
        }

        ctx.end_undo_step();
        self.edit(from, to, &inserted, ctx);
        ctx.end_undo_step();
        true
    }

    /// Returns whether the text is empty.
    fn is_empty(&self) -> bool {
        self.lines.len() == 1 && self.lines[0].is_empty()
    }

    /// Returns the position after the last character.
    fn end(&self) -> TextPosition {
        let line = self.lines.len() - 1;

        TextPosition::new(line, self.lines[line].len())
    }

    /// Moves a position into the text, onto a cluster boundary.
    fn clamp(&self, at: TextPosition) -> TextPosition {
        if at.line >= self.lines.len() {
            return self.end();
        }

        let chars = &self.lines[at.line];

        TextPosition::new(
            at.line,
            boundaries::floor_boundary(chars, at.column.min(chars.len())),
        )
    }

    /// Returns the selection, ordered.
    fn selection(&self) -> (TextPosition, TextPosition) {
        (self.anchor.min(self.caret), self.anchor.max(self.caret))
    }

    /// Turns a position into a `char` index in [`TextArea::text`].
    fn flat_index(&self, at: TextPosition) -> usize {
        self.lines[..at.line.min(self.lines.len())]
            .iter()
            .map(|l| l.len() + 1)
            .sum::<usize>()
            + at.column
    }

    /// Returns the rectangle the text is drawn in, inside the border and left of the scroll bar.
    fn text_rect(&self) -> Rect {
        let bounds = self.get_size();
        let inset = 1 + PADDING;

        Rect::new(
            inset as i32,
            inset as i32,
            bounds.w.saturating_sub(inset + PADDING + DEFAULT_THICKNESS),
            bounds.h.saturating_sub(2 * inset),
        )
    }

    /// Returns the scroll bar's rectangle: the right edge, as tall as the area, sharing the
    /// border's lines.
    fn bar_rect(&self) -> Rect {
        let bounds = self.get_size();
        let width = DEFAULT_THICKNESS.min(bounds.w);

        Rect::new((bounds.w - width) as i32, 0, width, bounds.h)
    }

    /// Returns the scroll bar's track and arrows: the up arrow, the track, and the down arrow.
    fn bar_parts(&self) -> (Rect, Rect, Rect) {
        let bar = self.bar_rect();
        let side = bar.w.min(bar.h / 2);
        let up = Rect::new(bar.x, bar.y, bar.w, side);
        let down = Rect::new(bar.x, bar.y + (bar.h - side) as i32, bar.w, side);
        let track = Rect::new(
            bar.x,
            up.y + side as i32 - 1,
            bar.w,
            bar.h.saturating_sub(2 * side) + 2,
        );

        (up, track, down)
    }

    /// Returns the thumb's top and length inside the track.
    ///
    /// # Arguments
    ///
    /// * `track` - The track.
    /// * `total` - How many rows the text has.
    /// * `visible` - How many rows fit.
    /// * `top` - The first row in view.
    ///
    /// # Returns
    ///
    /// The thumb's y position and height, and the room it moves in.
    fn thumb(track: Rect, total: usize, visible: usize, top: usize) -> (i32, u32, u32) {
        let room = track.h.saturating_sub(2 * THUMB_INSET);
        let length = if total <= visible {
            room
        } else {
            ((u64::from(room) * visible as u64 / total as u64) as u32)
                .max(MIN_THUMB_LENGTH)
                .min(room)
        };
        let travel = room - length;
        let max_top = total.saturating_sub(visible);
        let offset = if max_top == 0 {
            0
        } else {
            (u64::from(travel) * top as u64 / max_top as u64) as u32
        };

        (track.y + (THUMB_INSET + offset) as i32, length, travel)
    }

    /// Draws the scroll bar: a white strip with an arrow box at each end and a gray thumb whose
    /// length shows how much of the text is in view.
    fn paint_scroll_bar(
        &self,
        p: &mut dyn Painter,
        ink: Color,
        total: usize,
        visible: usize,
        top: usize,
    ) {
        let bar = self.bar_rect();
        let (up, track, down) = self.bar_parts();

        p.fill_rect(bar, theme().background);
        p.rect(bar, ink);
        p.rect(up, ink);
        p.rect(down, ink);
        arrow(p, up, true, ink);
        arrow(p, down, false, ink);

        let (y, length, _) = Self::thumb(track, total, visible, top);
        let thumb = Rect::new(
            track.x + THUMB_INSET as i32,
            y,
            track.w.saturating_sub(2 * THUMB_INSET),
            length,
        );

        p.fill_rect(thumb, theme().divider);
        p.rect(thumb, ink);
    }

    /// Returns how many rows fit, from the last paint (or the font size before it).
    fn visible_rows(&self) -> usize {
        (self.text_rect().h / self.line_height()).max(1) as usize
    }

    /// Returns the height of a row, from the last paint (or the font size before it).
    fn line_height(&self) -> u32 {
        match self.metrics.borrow().line_height {
            0 => u32::from(self.style.font.size()).max(1),
            height => height,
        }
    }

    /// Returns the largest first row: the one that shows the last row at the bottom.
    fn max_top(&self) -> usize {
        self.row_count().saturating_sub(self.visible_rows())
    }

    /// Returns whether the last row is in view.
    fn shows_end(&self) -> bool {
        self.top.get() >= self.max_top()
    }

    /// Returns one row of the text.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, counted from the top of the text.
    fn row(&self, row: usize) -> Row {
        let mut wrap = self.wrap.borrow_mut();
        let (line, index) = wrap.locate(row);
        let starts = wrap.starts(line);
        let len = self.lines[line].len();
        let last = index + 1 >= starts.len();
        let start = starts[index].min(len);
        let end = if last {
            len
        } else {
            starts[index + 1].min(len)
        };

        Row {
            line,
            start,
            end,
            last,
        }
    }

    /// Returns the row a position is on.
    fn row_of(&self, at: TextPosition) -> usize {
        let mut wrap = self.wrap.borrow_mut();
        let first = wrap.first_row(at.line);

        first + row_in_line(wrap.starts(at.line), at.column)
    }

    /// Returns the width of a row's first characters, from the last paint, or estimated from the
    /// average character width for a row that was not measured.
    fn width_in_row(&self, row: usize, span: Row, column: usize) -> i32 {
        let metrics = self.metrics.borrow();
        let n = column.saturating_sub(span.start);

        match metrics.rows.iter().find(|m| m.row == row) {
            Some(measured) => measured
                .widths
                .get(n)
                .or(measured.widths.last())
                .copied()
                .unwrap_or(0) as i32,
            None => (n as u32 * metrics.char_width.max(1)) as i32,
        }
    }

    /// Returns how far right of the text's left edge a position is.
    fn x_of(&self, at: TextPosition) -> i32 {
        let row = self.row_of(at);

        self.width_in_row(row, self.row(row), at.column)
    }

    /// Finds the position in a row nearest a horizontal place.  The end of a row that is not
    /// its line's last is not a stop: the caret there would show at the start of the next row.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, counted from the top of the text.
    /// * `x` - Pixels right of the text's left edge.
    fn position_in_row(&self, row: usize, x: i32) -> TextPosition {
        let span = self.row(row);
        let chars = &self.lines[span.line];
        let mut best = span.start;
        let mut best_distance = i32::MAX;
        let mut column = span.start;

        loop {
            if column == span.end && !span.last && column > span.start {
                break;
            }

            let distance = (self.width_in_row(row, span, column) - x).abs();

            if distance < best_distance {
                best = column;
                best_distance = distance;
            }

            if column >= span.end {
                break;
            }

            column = boundaries::next_boundary(chars, column);
        }

        TextPosition::new(span.line, best)
    }

    /// Finds the position under a point in the area's own coordinates.  Above the text it is the
    /// row above the view, below it the row below, so dragging past an edge scrolls.
    fn position_at(&self, at: Point) -> TextPosition {
        let area = self.text_rect();
        let height = self.line_height() as i32;
        let offset = at.y - area.y;
        let rows = if offset < 0 {
            -1
        } else {
            (offset / height).min(self.visible_rows() as i32)
        };
        let total = self.row_count();
        let row =
            (self.top.get() as i64 + i64::from(rows)).clamp(0, total.saturating_sub(1) as i64);

        self.position_in_row(row as usize, at.x - area.x)
    }

    /// Makes the caret visible, starts its blink over, and repaints.
    fn restart_blink(&mut self) {
        self.caret_on = true;
        self.blink = Duration::ZERO;
        self.set_invalidated(true);
    }

    /// Moves the caret, extending the selection when `extend` is set, and keeps it in view.
    fn move_caret(&mut self, at: TextPosition, extend: bool) {
        self.caret = self.clamp(at);

        if !extend {
            self.anchor = self.caret;
        }

        self.goal_x = None;
        self.reveal.set(true);
        self.restart_blink();
    }

    /// Returns the position one character before `at`, at the end of the line before at the
    /// start of a line.
    fn before(&self, at: TextPosition) -> TextPosition {
        if at.column > 0 {
            TextPosition::new(
                at.line,
                boundaries::prev_boundary(&self.lines[at.line], at.column),
            )
        } else if at.line > 0 {
            TextPosition::new(at.line - 1, self.lines[at.line - 1].len())
        } else {
            at
        }
    }

    /// Returns the position one character after `at`, at the start of the next line at the end
    /// of a line.
    fn after(&self, at: TextPosition) -> TextPosition {
        let chars = &self.lines[at.line];

        if at.column < chars.len() {
            TextPosition::new(at.line, boundaries::next_boundary(chars, at.column))
        } else if at.line + 1 < self.lines.len() {
            TextPosition::new(at.line + 1, 0)
        } else {
            at
        }
    }

    /// Returns the start of the word before `at`; at the start of a line, the end of the line
    /// before.
    fn word_before(&self, at: TextPosition) -> TextPosition {
        if at.column == 0 {
            return self.before(at);
        }

        TextPosition::new(
            at.line,
            boundaries::word_before(&self.lines[at.line], at.column),
        )
    }

    /// Returns the end of the word after `at`; at the end of a line, the start of the next.
    fn word_after(&self, at: TextPosition) -> TextPosition {
        if at.column >= self.lines[at.line].len() {
            return self.after(at);
        }

        TextPosition::new(
            at.line,
            boundaries::word_after(&self.lines[at.line], at.column),
        )
    }

    /// Replaces the text between two positions, keeping the wrapping of the other lines.
    ///
    /// # Arguments
    ///
    /// * `from` - The start of the text to replace.
    /// * `to` - Its end, at or after `from`.
    /// * `text` - The replacement, already normalized; `\n` starts a new line.
    ///
    /// # Returns
    ///
    /// The position after the replacement.
    fn splice(&mut self, from: TextPosition, to: TextPosition, text: &[char]) -> TextPosition {
        let head = &self.lines[from.line][..from.column];
        let tail = &self.lines[to.line][to.column..];
        let mut pieces = split_lines(text);
        let count = pieces.len();
        let caret_column = if count == 1 { from.column } else { 0 } + pieces[count - 1].len();

        pieces[0].splice(0..0, head.iter().copied());
        pieces[count - 1].extend_from_slice(tail);
        self.lines.splice(from.line..=to.line, pieces);
        self.wrap.borrow_mut().replaced(from.line..=to.line, count);

        TextPosition::new(from.line + count - 1, caret_column)
    }

    /// Replaces the text between two positions as a user edit: the caret goes after the new
    /// text, the view follows it, and `TextChanged` is emitted if anything changed.  A read-only
    /// area changes nothing.
    fn edit(&mut self, from: TextPosition, to: TextPosition, text: &[char], ctx: &mut EventCtx) {
        if self.read_only || (from == to && text.is_empty()) {
            return;
        }

        let caret = self.splice(from, to, text);

        // A typed mark can join the character before it; keep the caret on a boundary.
        let chars = &self.lines[caret.line];

        self.caret = TextPosition::new(caret.line, boundaries::ceil_boundary(chars, caret.column));
        self.anchor = self.caret;
        self.goal_x = None;
        self.reveal.set(true);
        self.restart_blink();
        ctx.emit(Event::TextChanged { id: self.get_id() });
    }

    /// Removes the text between two positions (in either order).
    fn delete(&mut self, a: TextPosition, b: TextPosition, ctx: &mut EventCtx) {
        self.edit(a.min(b), a.max(b), &[], ctx);
    }

    /// Records the input method's composition text, or clears it when `text` is empty.  The
    /// composition stays out of the text, so nothing changes until it is committed.
    ///
    /// # Arguments
    ///
    /// * `text` - The composition so far; empty when the composition ended.
    /// * `cursor` - The input method's cursor as `(start, length)` in characters, if reported.
    fn compose(&mut self, text: &str, cursor: Option<(usize, usize)>) {
        let chars: Vec<char> = text.chars().collect();
        let cursor = cursor.map_or(chars.len(), |(start, _)| start.min(chars.len()));
        let preedit = (!chars.is_empty()).then_some(Preedit { chars, cursor });

        if preedit != self.preedit {
            self.preedit = preedit;
            self.reveal.set(true);
            self.restart_blink();
        }
    }

    /// Handles text from `TextEntered`: one character is typing, which merges into the undo step
    /// of the typing before it; more (an input method commit) is inserted as one edit.
    fn enter_text(&mut self, text: &str, ctx: &mut EventCtx) {
        let mut chars = text.chars();

        match (chars.next(), chars.next()) {
            (Some(c), None) if !c.is_control() => self.type_text(&[c], ctx),
            (Some(_), None) | (None, _) => {}
            _ => {
                self.insert_text(text, ctx);
            }
        }
    }

    /// Types text at the caret, replacing the selection, without ending the undo step.
    fn type_text(&mut self, text: &[char], ctx: &mut EventCtx) {
        let (from, to) = self.selection();

        self.edit(from, to, text, ctx);
    }

    /// Offers the selected text as the primary selection, when there is a selection.
    fn offer_selection(&self, ctx: &mut EventCtx) {
        if self.anchor != self.caret {
            ctx.set_primary_selection_text(self.selected_text());
        }
    }

    /// Scrolls so `top` is the first row in view, emitting `ViewportChanged` if it moved.
    ///
    /// # Returns
    ///
    /// `true` if the view moved.
    fn scroll_to(&mut self, top: usize, ctx: &mut EventCtx) -> bool {
        let top = top.min(self.max_top());

        if top == self.top.get() {
            return false;
        }

        self.top.set(top);
        self.set_invalidated(true);
        ctx.emit(Event::ViewportChanged {
            id: self.get_id(),
            offset: point(0, top as i32),
        });
        true
    }

    /// Scrolls by some rows; positive shows rows further down.
    ///
    /// # Returns
    ///
    /// `true` if the view moved.
    fn scroll_by(&mut self, rows: i64, ctx: &mut EventCtx) -> bool {
        let top = (self.top.get() as i64 + rows).max(0) as usize;

        self.scroll_to(top, ctx)
    }

    /// Moves the view so the thumb's top is at `y`, in the area's own coordinates.
    fn drag_thumb(&mut self, y: i32, ctx: &mut EventCtx) {
        let (_, track, _) = self.bar_parts();
        let (_, _, travel) = Self::thumb(track, self.row_count(), self.visible_rows(), 0);

        if travel == 0 {
            return;
        }

        let offset = (y - track.y - THUMB_INSET as i32).clamp(0, travel as i32);
        let top = (offset as f64 / f64::from(travel) * self.max_top() as f64).round() as usize;

        self.scroll_to(top, ctx);
    }

    /// Handles a left-button press at a point in the area's own coordinates.
    fn on_press(&mut self, at: Point, count: u8, ctx: &mut EventCtx) {
        if self.bar_rect().contains(at.x, at.y) {
            self.press_scroll_bar(at, ctx);
            return;
        }

        let position = self.position_at(at);

        match count {
            0 | 1 => {
                let extend = ctx.modifiers().contains(Modifiers::SHIFT);

                self.dragging = true;
                self.move_caret(position, extend);
            }
            2 => {
                let chars = &self.lines[position.line];
                let start = if position.column == 0 {
                    0
                } else {
                    boundaries::word_before(
                        chars,
                        boundaries::next_boundary(chars, position.column).min(chars.len()),
                    )
                    .min(position.column)
                };
                let end = boundaries::word_after(chars, start).max(position.column);

                self.select(
                    TextPosition::new(position.line, start),
                    TextPosition::new(position.line, end),
                );
                self.offer_selection(ctx);
            }
            _ => {
                let len = self.lines[position.line].len();

                self.select(
                    TextPosition::new(position.line, 0),
                    TextPosition::new(position.line, len),
                );
                self.offer_selection(ctx);
            }
        }
    }

    /// Handles a press on the scroll bar: an arrow scrolls a row, the track a page toward the
    /// press, and the thumb starts a drag.
    fn press_scroll_bar(&mut self, at: Point, ctx: &mut EventCtx) {
        let (up, track, down) = self.bar_parts();
        let visible = self.visible_rows();

        if up.contains(at.x, at.y) {
            self.scroll_by(-1, ctx);
        } else if down.contains(at.x, at.y) {
            self.scroll_by(1, ctx);
        } else {
            let (y, length, _) = Self::thumb(track, self.row_count(), visible, self.top.get());

            if at.y < y {
                self.scroll_by(-(visible as i64), ctx);
            } else if at.y >= y + length as i32 {
                self.scroll_by(visible as i64, ctx);
            } else {
                self.thumb_grab = Some(at.y - y);
            }
        }
    }

    /// Looks up the editing command for a key press: the area's own bindings, or else the
    /// application's.  A key held with AltGr never runs one.
    fn command_for(
        &self,
        key: Key,
        modifiers: Modifiers,
        application: &KeyBindings,
    ) -> Option<EditCommand> {
        let bindings = self.key_bindings.as_ref().unwrap_or(application);

        if bindings.is_altgr(modifiers) {
            return None;
        }

        bindings.command(key, modifiers)
    }

    /// Handles a key press: an editing command of the key bindings, or one of the keys a text
    /// area adds (Return, Up, Down, Page Up, Page Down, and the keys to the ends of the text).
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys it handles and for character keys (their text arrives
    /// as a text event); [`Propagation::Continue`] for anything else, such as Tab.
    fn on_key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        if let Some(command) = self.command_for(key, modifiers, ctx.key_bindings()) {
            self.run_command(command, ctx);
            return Propagation::Stop;
        }

        let extend = modifiers.contains(Modifiers::SHIFT);
        let to_end = modifiers.intersects(Modifiers::CTRL | Modifiers::GUI);

        match key {
            Key::Return | Key::KpEnter if !self.read_only => {
                self.type_text(&['\n'], ctx);
            }
            Key::Home if to_end => self.move_caret(TextPosition::default(), extend),
            Key::End if to_end => self.move_caret(self.end(), extend),
            Key::Up if modifiers.contains(Modifiers::GUI) => {
                self.move_caret(TextPosition::default(), extend);
            }
            Key::Down if modifiers.contains(Modifiers::GUI) => {
                self.move_caret(self.end(), extend);
            }
            Key::Up => self.move_rows(-1, extend),
            Key::Down => self.move_rows(1, extend),
            Key::PageUp => {
                let page = self.visible_rows() as i64;

                self.scroll_by(-page, ctx);
                self.move_rows(-page, extend);
            }
            Key::PageDown => {
                let page = self.visible_rows() as i64;

                self.scroll_by(page, ctx);
                self.move_rows(page, extend);
            }
            Key::Char(_) => {}
            _ => return Propagation::Continue,
        }

        if extend {
            self.offer_selection(ctx);
        }

        Propagation::Stop
    }

    /// Moves the caret up or down by rows, keeping its horizontal place across repeated moves.
    /// Up on the first row goes to the start of the text, Down on the last to its end.
    fn move_rows(&mut self, rows: i64, extend: bool) {
        let row = self.row_of(self.caret);
        let goal = self.goal_x.unwrap_or_else(|| self.x_of(self.caret));
        let last = self.row_count().saturating_sub(1);
        let target = (row as i64 + rows).clamp(0, last as i64) as usize;

        let at = if target == row && rows < 0 {
            TextPosition::default()
        } else if target == row && rows > 0 {
            self.end()
        } else {
            self.position_in_row(target, goal)
        };

        self.move_caret(at, extend);
        self.goal_x = Some(goal);
    }

    /// Runs one editing command.
    ///
    /// # Arguments
    ///
    /// * `command` - The command.
    /// * `ctx` - The event context, for the clipboard, undo and the events emitted.
    fn run_command(&mut self, command: EditCommand, ctx: &mut EventCtx) {
        let (from, to) = self.selection();
        let has_selection = from != to;
        let caret = self.caret;
        let line_start = TextPosition::new(caret.line, 0);
        let line_end = TextPosition::new(caret.line, self.lines[caret.line].len());

        match command {
            EditCommand::MoveLeft if has_selection => self.move_caret(from, false),
            EditCommand::MoveLeft => self.move_caret(self.before(caret), false),
            EditCommand::MoveRight if has_selection => self.move_caret(to, false),
            EditCommand::MoveRight => self.move_caret(self.after(caret), false),
            EditCommand::MoveWordLeft if has_selection => self.move_caret(from, false),
            EditCommand::MoveWordLeft => self.move_caret(self.word_before(caret), false),
            EditCommand::MoveWordRight if has_selection => self.move_caret(to, false),
            EditCommand::MoveWordRight => self.move_caret(self.word_after(caret), false),
            EditCommand::MoveLineStart => self.move_caret(line_start, false),
            EditCommand::MoveLineEnd => self.move_caret(line_end, false),
            EditCommand::SelectLeft => self.move_caret(self.before(caret), true),
            EditCommand::SelectRight => self.move_caret(self.after(caret), true),
            EditCommand::SelectWordLeft => self.move_caret(self.word_before(caret), true),
            EditCommand::SelectWordRight => self.move_caret(self.word_after(caret), true),
            EditCommand::SelectLineStart => self.move_caret(line_start, true),
            EditCommand::SelectLineEnd => self.move_caret(line_end, true),
            EditCommand::DeleteBack
            | EditCommand::DeleteForward
            | EditCommand::DeleteWordBack
            | EditCommand::DeleteWordForward
            | EditCommand::DeleteToLineStart
            | EditCommand::DeleteToLineEnd
                if has_selection =>
            {
                self.delete(from, to, ctx);
            }
            EditCommand::DeleteBack => self.delete(self.before(caret), caret, ctx),
            EditCommand::DeleteForward => self.delete(caret, self.after(caret), ctx),
            EditCommand::DeleteWordBack => self.delete(self.word_before(caret), caret, ctx),
            EditCommand::DeleteWordForward => self.delete(caret, self.word_after(caret), ctx),
            EditCommand::DeleteToLineStart => self.delete(line_start, caret, ctx),
            // At the end of a line, it joins the next line, as in Emacs.
            EditCommand::DeleteToLineEnd if caret == line_end => {
                self.delete(caret, self.after(caret), ctx);
            }
            EditCommand::DeleteToLineEnd => self.delete(caret, line_end, ctx),
            EditCommand::SelectAll => {
                let end = self.end();

                self.select(TextPosition::default(), end);
            }
            EditCommand::Copy if has_selection => ctx.set_clipboard_text(self.selected_text()),
            EditCommand::Cut if has_selection && !self.read_only => {
                ctx.set_clipboard_text(self.selected_text());
                self.delete(from, to, ctx);
            }
            // The engine reads the clipboard only now, and answers with `Event::PasteText`.
            EditCommand::Paste if !self.read_only => ctx.request_paste(),
            EditCommand::Undo if !self.read_only => ctx.request_undo(),
            EditCommand::Redo if !self.read_only => ctx.request_redo(),
            _ => {}
        }

        if matches!(
            command,
            EditCommand::SelectLeft
                | EditCommand::SelectRight
                | EditCommand::SelectWordLeft
                | EditCommand::SelectWordRight
                | EditCommand::SelectLineStart
                | EditCommand::SelectLineEnd
                | EditCommand::SelectAll
        ) {
            self.offer_selection(ctx);
        }
    }
}

impl Default for TextArea {
    /// Creates an empty text area; see [`TextArea::new`].
    ///
    /// # Returns
    ///
    /// The new `TextArea`.
    fn default() -> Self {
        Self::new()
    }
}

/// Draws a row with the input method's composition inserted at the caret and underlined.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `font` - The font.
/// * `colors` - The text color and the ink of the underline and caret.
/// * `line` - Where the row is drawn: its left edge, top, and height.
/// * `row` - The row's characters, where the composition goes in them, and the width before it.
/// * `preedit` - The composition.
///
/// # Returns
///
/// Where the caret goes: at the input method's cursor inside the composition.
fn paint_composition(
    p: &mut dyn Painter,
    font: &TextStyle,
    (text_color, ink): (Color, Color),
    line: Rect,
    (chars, at, before): (&[char], usize, u32),
    preedit: &Preedit,
) -> Rect {
    let shown: String = chars[..at]
        .iter()
        .chain(&preedit.chars)
        .chain(&chars[at..])
        .collect();
    let composed: String = preedit.chars.iter().collect();
    let to_cursor: String = preedit.chars[..preedit.cursor].iter().collect();
    let left = line.x + before as i32;
    let width = p.text_width(font, &composed);
    let underline = line.y + line.h as i32 - 1;
    let shown_width = p.text_width(font, &shown);

    paint::text(
        p,
        Rect::new(line.x, line.y, shown_width + 2, line.h),
        font,
        text_color,
        &shown,
        Truncate::None,
    );
    p.line(
        point(left, underline),
        point(left + width as i32, underline),
        ink,
    );

    Rect::new(
        left + p.text_width(font, &to_cursor) as i32,
        line.y,
        1,
        line.h,
    )
}

/// Draws a filled triangle pointing up or down, centered in a box.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `area` - The box.
/// * `up` - `true` to point up, `false` to point down.
/// * `color` - The fill color.
fn arrow(p: &mut dyn Painter, area: Rect, up: bool, color: Color) {
    let half = (area.w.min(area.h) / 3).max(1) as i32;
    let center_x = area.x + area.w as i32 / 2;
    let top = area.y + (area.h as i32 - half) / 2;

    for i in 0..half {
        let reach = if up { i } else { half - 1 - i };
        let y = top + i;

        p.line(
            point(center_x - reach, y),
            point(center_x + reach, y),
            color,
        );
    }
}

/// Prepares text for the area: `\r\n` and `\r` become `\n`, a tab becomes [`TAB_SPACES`]
/// spaces, and other control characters are dropped.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// The characters, with `\n` between lines.
fn normalize(text: &str) -> Vec<char> {
    let mut out = Vec::with_capacity(text.len());
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                chars.next_if_eq(&'\n');
                out.push('\n');
            }
            '\n' => out.push('\n'),
            '\t' => out.extend(std::iter::repeat_n(' ', TAB_SPACES)),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }

    out
}

/// Splits normalized characters into lines at each `\n`.
///
/// # Arguments
///
/// * `chars` - The characters.
///
/// # Returns
///
/// The lines, without their line breaks; at least one (empty for empty text).
fn split_lines(chars: &[char]) -> Vec<Vec<char>> {
    chars.split(|&c| c == '\n').map(<[char]>::to_vec).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_normalized() {
        let text: String = normalize("a\r\nb\rc\td\u{7}").into_iter().collect();

        assert_eq!(text, "a\nb\nc    d");
    }

    #[test]
    fn text_splits_into_lines() {
        assert_eq!(split_lines(&[]), vec![Vec::<char>::new()]);
        assert_eq!(
            split_lines(&['a', '\n', '\n', 'b']),
            vec![vec!['a'], vec![], vec!['b']]
        );
    }

    #[test]
    fn the_thumb_fills_the_track_when_everything_fits() {
        let track = Rect::new(0, 15, 16, 100);

        assert_eq!(TextArea::thumb(track, 3, 10, 0), (17, 96, 0));

        let (y, length, travel) = TextArea::thumb(track, 100, 10, 90);

        assert_eq!(length, 9);
        assert_eq!(travel, 87);
        assert_eq!(y, 17 + 87);
    }
}
