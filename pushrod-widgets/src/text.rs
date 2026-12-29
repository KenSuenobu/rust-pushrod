// Text Widget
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

//! # Text
//!
//! This is a simple system `Widget` that fills its background like the `Panel`, and draws a
//! text message with a given font name, style, color, and message on top of it.
//!
//! The text is drawn exactly as given: `SAVE_FAILED` shows its underscore.  A label that names
//! the field next to it can opt in to a keyboard mnemonic with [`Text::with_mnemonic`]: then a
//! `_` marks the mnemonic letter (`"_Name"`), which is underlined, and **Alt** plus the letter
//! moves the focus to the next focusable widget.
//!
//! # Selectable text
//!
//! [`Text::selectable`] lets the user copy what a label says: an error message, a version, a
//! path.  Dragging selects (the selection is drawn inverted, as a text field draws its own),
//! a double click selects a word, a triple click a line, and **Ctrl+A** (**Cmd+A**) all of it;
//! **Ctrl+C** (**Cmd+C**) copies the selection through the clipboard.  The pointer is an I-beam
//! over the text.  A selectable label has no caret and cannot be edited, and it is not a Tab stop
//! unless [`Text::focusable`] says so: clicking it takes the keyboard focus so Ctrl+A and Ctrl+C
//! reach it, and losing the focus clears the selection.  It works with wrapped text, and copying
//! gives the text as written (a wrapped line is not copied with a line break of its own).  It
//! emits `SelectionChanged { id }` when the selected text changes.  It is off by default, and a
//! label with a mnemonic is not selectable.

mod selection;

use crate::theme::theme;
use pushrod::accessibility::{AccessInfo, Role};
use pushrod::color::Color;
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::layout::SizeHint;
use pushrod::paint::{self, Painter, TextStyle, Truncate, Wrap};
use pushrod::pointer::PointerShape;
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_color, expect_text, set_core_property, track,
};
use pushrod::registry::PropertyValue;
use pushrod::text::EditCommand;
use pushrod::widget::{Behavior, Widget, WidgetCore};
use selection::{Layout, Line, Pos};
use std::cell::{Cell, RefCell};

pub use pushrod::paint::TextJustify;

/// A string of text on a filled background.
///
/// The text is aligned horizontally by its justification and centered vertically when it fits.
/// Text wider than the widget is shortened with an ellipsis as set by [`Text::set_truncate`]
/// (the end, by default), or, with [`Text::set_wrap`], broken into lines (each aligned by
/// the justification) that reflow when the width changes; [`Text::set_max_lines`] limits
/// them.  It doesn't respond to input.  Every character is drawn as itself unless the label opts
/// in to a mnemonic ([`Text::with_mnemonic`]).
#[derive(Debug)]
pub struct Text {
    core: WidgetCore,
    style: TextStyle,
    msg: String,
    truncate: Truncate,
    wrap: Wrap,
    max_lines: Option<usize>,
    truncated: Cell<bool>,
    mnemonic: bool,
    selectable: bool,
    /// Whether a click gave the label the keyboard focus, which makes it focusable until the
    /// focus leaves.
    pointer_focus: bool,
    /// The selection: where it started and where it ends (the end may come first).
    selection: Option<(Pos, Pos)>,
    dragging: bool,
    layout: RefCell<Layout>,
}

impl Widget for Text {
    /// Returns the text widget's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the text widget's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Returns the keyboard mnemonic marked with `_` in the label (see
    /// [`paint::parse_mnemonic`]), when the label opts in with [`Text::with_mnemonic`].
    ///
    /// # Returns
    ///
    /// The lowercased mnemonic character, or `None` if the label has none or does not use
    /// mnemonics.
    fn mnemonic(&self) -> Option<char> {
        self.mnemonic
            .then(|| paint::mnemonic_of(&self.msg))
            .flatten()
    }

    /// A label's mnemonic moves focus to the next focusable widget instead of activating it.
    ///
    /// # Returns
    ///
    /// Always `false`.
    fn mnemonic_activates(&self) -> bool {
        false
    }

    /// Measures the text for a layout manager, through the painter's text layout.
    ///
    /// The preferred size is the text on its natural lines (one per `\n`, at most
    /// [`max_lines`](Text::set_max_lines) when set) at the font's line height.  The minimum
    /// height is the same.  The minimum width is the whole width without truncation or wrapping;
    /// with truncation it is the width of an ellipsis, and with wrapping the widest word (or one
    /// character for [`Wrap::Anywhere`]).  A hint set with `set_size_hint` wins.
    ///
    /// # Arguments
    ///
    /// * `p` - The measuring painter.
    ///
    /// # Returns
    ///
    /// The widget's [`SizeHint`].
    fn size_hint(&self, p: &mut dyn Painter) -> SizeHint {
        if let Some(hint) = self.explicit_size_hint() {
            return hint;
        }

        let style = self.style();
        let font = style.font.as_ref().unwrap_or(&self.style);
        let line_height = p.line_height(font);
        let mut lines = self.msg.split('\n').count();
        let mut width = 0;

        for line in self.msg.split('\n') {
            width = width.max(p.text_width(font, line));
        }

        if let Some(max_lines) = self.max_lines {
            lines = lines.min(max_lines.max(1));
        }

        let height = line_height * lines as u32;
        let min_width = match self.wrap {
            Wrap::Word => self
                .msg
                .split_whitespace()
                .map(|word| p.text_width(font, word))
                .max()
                .unwrap_or(0),
            Wrap::Anywhere => p.text_width(font, "W"),
            Wrap::None if self.truncate != Truncate::None => p.text_width(font, "\u{2026}"),
            _ => width,
        };

        SizeHint::new(
            size(min_width.min(width), height),
            size(width, height),
            size(pushrod::layout::UNBOUNDED, pushrod::layout::UNBOUNDED),
        )
    }

    /// Returns whether the label can take the keyboard focus: when [`Text::focusable`] made it a
    /// Tab stop, or while a click on selectable text holds the focus.
    ///
    /// # Returns
    ///
    /// `true` if the label can take focus now.
    fn is_focusable(&self) -> bool {
        let wants = self.behavior().contains(Behavior::FOCUSABLE)
            || (self.pointer_focus && self.is_selectable());

        wants && self.is_enabled() && !self.is_hidden()
    }

    /// Shows the I-beam over selectable text.
    ///
    /// # Arguments
    ///
    /// * `point` - The pointer position, relative to the widget.
    ///
    /// # Returns
    ///
    /// [`PointerShape::Text`] when the text is selectable, otherwise `None`.
    fn pointer_shape(&self, point: pushrod::geometry::Point) -> Option<PointerShape> {
        let _ = point;

        self.is_selectable().then_some(PointerShape::Text)
    }

    /// Handles the selection: a press, a drag, a release, Select All and Copy, and losing the
    /// focus.  Does nothing unless the text is [selectable](Text::selectable).
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Emits `SelectionChanged` and sets the clipboard.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what it handles; [`Propagation::Continue`] for everything else,
    /// such as Tab.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if !self.is_selectable() {
            return Propagation::Continue;
        }

        match event {
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                count,
                ..
            } => {
                let local = point(position.x - ctx.origin().x, position.y - ctx.origin().y);
                let Some(at) = self.layout.borrow().position_at(local) else {
                    return Propagation::Continue;
                };
                let before = self.selected_range();

                self.pointer_focus = true;
                ctx.request_focus(self.get_id());

                match count {
                    0 | 1 => {
                        let extend = ctx.modifiers().contains(Modifiers::SHIFT);
                        let anchor = self.selection.filter(|_| extend).map_or(at, |(a, _)| a);

                        self.dragging = true;
                        self.selection = Some((anchor, at));
                    }
                    2 => {
                        let (from, to) = self.layout.borrow().word_at(at);

                        self.selection = Some((from, to));
                    }
                    _ => {
                        let (from, to) = self.layout.borrow().line_at(at);

                        self.selection = Some((from, to));
                    }
                }

                self.selection_changed(before, ctx);
                Propagation::Stop
            }
            Event::PointerMoved { position, .. } if self.dragging => {
                let local = point(position.x - ctx.origin().x, position.y - ctx.origin().y);
                let at = self.layout.borrow().position_at(local);

                if let (Some(at), Some((anchor, _))) = (at, self.selection) {
                    let before = self.selected_range();

                    self.selection = Some((anchor, at));
                    self.selection_changed(before, ctx);
                }

                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } if self.dragging => {
                self.dragging = false;
                self.offer_primary_selection(ctx);
                Propagation::Stop
            }
            Event::KeyPressed { key, modifiers, .. } => self.on_key(*key, *modifiers, ctx),
            Event::FocusLost { .. } => {
                let before = self.selected_range();

                self.pointer_focus = false;
                self.dragging = false;
                self.selection = None;
                self.selection_changed(before, ctx);
                Propagation::Continue
            }
            _ => Propagation::Continue,
        }
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("text", self.get_text()));
        list.push(Property::color("font_color", self.get_font_color()));
        list.push(Property::bool("mnemonic", self.mnemonic));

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
    /// Returns [`Error::Property`](pushrod::error::Error::Property) if there is no such
    /// property, it is read only, or the value is the wrong kind or out of range.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "text" => {
                let t = expect_text(name, value)?.to_string();

                track(self, |w| w.set_text(t))
            }
            "font_color" => {
                let c = expect_color(name, value)?;

                track(self, |w| w.set_font_color(c))
            }
            "mnemonic" => {
                let on = expect_bool(name, value)?;

                track(self, |w| w.set_mnemonic(on))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// The widget's role, name, value, state, and actions.
    fn accessibility(&self) -> AccessInfo {
        let info = AccessInfo::of(self, Role::Label);

        if self.mnemonic {
            info.with_name(&self.msg)
        } else {
            info.with_literal_name(&self.msg)
        }
    }

    /// Fills the background with the widget's color, then draws the text.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the widget.
    fn paint(&self, p: &mut dyn Painter) {
        let size = self.get_size();
        let style = self.style();

        paint::fill(p, style.background.unwrap_or(self.get_color()));
        let bounds = Rect::new(0, 0, size.w, size.h);
        let font = style.font.as_ref().unwrap_or(&self.style);
        let color = style.foreground.unwrap_or(self.style.font_color);

        if self.is_selectable() {
            let ink = style.border_color.unwrap_or(theme().border);

            self.truncated
                .set(self.paint_selectable(p, bounds, font, color, ink));
            return;
        }

        let drawn = if self.wrap == Wrap::None && self.mnemonic {
            paint::text_with_mnemonic(p, bounds, font, color, &self.msg, self.truncate)
        } else if self.wrap == Wrap::None {
            paint::text(p, bounds, font, color, &self.msg, self.truncate)
        } else {
            paint::paragraph(p, bounds, font, color, &self.msg, self.wrap, self.max_lines)
        };

        self.truncated.set(drawn.truncated);
    }
}

impl Text {
    /// Creates a text widget with sensible defaults.
    ///
    /// It is 200 by 20 pixels at the upper left-hand corner of its parent, with the engine's
    /// default font, black left-justified text, and no wrapping.  Its background is transparent
    /// until set with `set_color`.  Change the defaults with the chained setters:
    ///
    /// ```rust
    /// use pushrod_widgets::text::Text;
    ///
    /// let label = Text::new("Not clicked").at(20, 20).size(200, 20);
    /// ```
    ///
    /// # Arguments
    ///
    /// * `msg` - The text to display.
    ///
    /// # Returns
    ///
    /// The new `Text`.
    pub fn new(msg: impl Into<String>) -> Self {
        Self {
            core: WidgetCore::new(point(0, 0), size(200, 20)),
            style: TextStyle::new(theme().font.clone(), theme().text, TextJustify::Left),
            msg: msg.into(),
            truncate: Truncate::End,
            wrap: Wrap::None,
            max_lines: None,
            truncated: Cell::new(false),
            mnemonic: false,
            selectable: false,
            pointer_focus: false,
            selection: None,
            dragging: false,
            layout: RefCell::new(Layout::default()),
        }
    }

    /// Lets the user select the text and copy it (see the [module documentation](self)).  Off by
    /// default; a label with a mnemonic is never selectable.
    ///
    /// ```rust
    /// use pushrod_widgets::text::Text;
    ///
    /// let error = Text::new("Error SAVE_FAILED: disk full").at(20, 20).selectable(true);
    ///
    /// assert!(error.is_selectable());
    /// ```
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to make the text selectable.
    ///
    /// # Returns
    ///
    /// The text widget, for chaining.
    #[must_use]
    pub fn selectable(mut self, on: bool) -> Self {
        self.set_selectable(on);
        self
    }

    /// Makes the text selectable or not, and invalidates the widget.  Turning it off clears the
    /// selection.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to make the text selectable.
    pub fn set_selectable(&mut self, on: bool) {
        if self.selectable == on {
            return;
        }

        self.selectable = on;
        self.selection = None;
        self.dragging = false;
        self.pointer_focus = false;
        self.sync_event_mask();
        self.set_invalidated(true);
    }

    /// Returns whether the user can select the text.
    ///
    /// # Returns
    ///
    /// `true` if the text is selectable and has no mnemonic.
    pub fn is_selectable(&self) -> bool {
        self.selectable && !self.mnemonic
    }

    /// Makes the label a Tab stop, so the keyboard reaches it without a click.  A selectable
    /// label is otherwise skipped by Tab; a click still takes the focus so Ctrl+A and Ctrl+C
    /// work.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to put the label in the Tab order.
    ///
    /// # Returns
    ///
    /// The text widget, for chaining.
    #[must_use]
    pub fn focusable(mut self, on: bool) -> Self {
        self.set_behavior(if on {
            Behavior::FOCUSABLE
        } else {
            Behavior::empty()
        });
        self.sync_event_mask();
        self
    }

    /// Returns the selected text.
    ///
    /// # Returns
    ///
    /// The selection as it copies, or an empty string if nothing is selected.
    pub fn selected_text(&self) -> String {
        self.selected_range()
            .map(|(from, to)| self.layout.borrow().text(from, to))
            .unwrap_or_default()
    }

    /// Selects every character of the text drawn.  Does nothing before the first paint.
    pub fn select_all(&mut self) {
        let all = self.layout.borrow().all();

        if let Some(all) = all {
            self.selection = Some(all);
            self.set_invalidated(true);
        }
    }

    /// Asks for the events selecting needs, only while the text is selectable.
    fn sync_event_mask(&mut self) {
        let mask = if self.is_selectable() {
            EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::KEYBOARD
                | EventMask::FOCUS
        } else {
            EventMask::NONE
        };

        self.core_mut().set_event_mask(mask);
    }

    /// Returns the selection in order, or `None` when nothing is selected.
    fn selected_range(&self) -> Option<(Pos, Pos)> {
        self.selection
            .filter(|(a, b)| a != b)
            .map(|(a, b)| if a <= b { (a, b) } else { (b, a) })
    }

    /// Repaints and emits `SelectionChanged` when the selection differs from `before`.
    fn selection_changed(&mut self, before: Option<(Pos, Pos)>, ctx: &mut EventCtx) {
        if before != self.selected_range() {
            self.set_invalidated(true);
            ctx.emit(Event::SelectionChanged { id: self.get_id() });
        }
    }

    /// Offers the selected text as the primary selection, where the system has one.
    fn offer_primary_selection(&self, ctx: &mut EventCtx) {
        if ctx.primary_selection() && self.selected_range().is_some() {
            ctx.set_primary_selection_text(self.selected_text());
        }
    }

    /// Runs a key: Select All and Copy; anything else goes on.
    fn on_key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        if ctx.key_bindings().is_altgr(modifiers) {
            return Propagation::Continue;
        }

        match ctx.key_bindings().command(key, modifiers) {
            Some(EditCommand::SelectAll) => {
                let before = self.selected_range();
                let all = self.layout.borrow().all();

                if all.is_some() {
                    self.selection = all;
                    self.selection_changed(before, ctx);
                }

                Propagation::Stop
            }
            Some(EditCommand::Copy) if self.selected_range().is_some() => {
                ctx.set_clipboard_text(self.selected_text());
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }

    /// Breaks the text into the lines drawn.
    ///
    /// # Returns
    ///
    /// Each line with what copying puts before it.
    fn display_lines(
        &self,
        width: u32,
        measure: &mut dyn FnMut(&str) -> u32,
    ) -> Vec<(String, &'static str)> {
        let mut lines = Vec::new();
        let soft = if self.wrap == Wrap::Word { " " } else { "" };

        for (index, paragraph) in self.msg.split('\n').enumerate() {
            let hard = if index == 0 { "" } else { "\n" };

            if self.wrap == Wrap::None {
                let fit = paint::fit_text(paragraph, width, self.truncate, measure);

                lines.push((fit.unwrap_or_else(|| paragraph.to_string()), hard));
                continue;
            }

            let (broken, _) = paint::wrap_text(paragraph, width, self.wrap, None, measure);

            for (n, line) in broken.into_iter().enumerate() {
                lines.push((line, if n == 0 { hard } else { soft }));
            }
        }

        if self.wrap != Wrap::None
            && let Some(limit) = self.max_lines.map(|n| n.max(1))
            && lines.len() > limit
        {
            lines.truncate(limit);

            let last = format!("{}{}", lines[limit - 1].0, paint::ELLIPSIS);
            let cut = paint::fit_text(&last, width, Truncate::End, measure).unwrap_or(last);

            lines[limit - 1].0 = cut;
        }

        lines
    }

    /// Draws the lines of a selectable text and the selection, inverted, and records where every
    /// character went.
    ///
    /// # Returns
    ///
    /// Whether the text was shortened.
    fn paint_selectable(
        &self,
        p: &mut dyn Painter,
        bounds: Rect,
        font: &TextStyle,
        color: Color,
        ink: Color,
    ) -> bool {
        let line_h = p.line_height(font);
        let lines = self.display_lines(bounds.w, &mut |s| p.text_width(font, s));
        let natural = self.msg.split('\n').count();
        let truncated =
            lines.len() < natural || lines.iter().any(|(l, _)| l.ends_with(paint::ELLIPSIS));
        let block_h = lines.len() as u32 * line_h;
        let top = if block_h < bounds.h {
            (bounds.h - block_h) as i32 / 2
        } else {
            0
        };
        let selected = self.selected_range();
        let mut layout = Layout {
            lines: Vec::with_capacity(lines.len()),
            line_height: line_h,
        };

        for (index, (text, joiner)) in lines.iter().enumerate() {
            let y = top + (index as u32 * line_h) as i32;

            if y >= bounds.h as i32 {
                break;
            }

            let width = p.text_width(font, text);
            let x = paint::align_text(
                Rect::new(0, y, bounds.w, line_h),
                size(width, line_h),
                font.justification,
            )
            .x;
            let line = Line::new(text, x, y, joiner, &mut |s| p.text_width(font, s));

            if !text.is_empty() {
                p.text(Rect::new(0, y, bounds.w, line_h), font, color, text);
            }

            if let Some((from, to)) = selected
                && index >= from.line
                && index <= to.line
            {
                let a = if index == from.line { from.col } else { 0 };
                let b = if index == to.line {
                    to.col
                } else {
                    line.chars.len()
                };
                let (ia, ib) = (
                    line.stops.iter().position(|&s| s >= a).unwrap_or(0),
                    line.stops.iter().position(|&s| s >= b).unwrap_or(0),
                );

                if ia < ib {
                    let left = x + line.widths[ia] as i32;
                    let w = line.widths[ib] - line.widths[ia];

                    p.fill_rect(Rect::new(left, y, w, line_h), ink);
                    paint::text(
                        p,
                        Rect::new(left, y, w + 2, line_h),
                        font,
                        Color::WHITE,
                        &line.chars[a..b].iter().collect::<String>(),
                        Truncate::None,
                    );
                }
            }

            layout.lines.push(line);
        }

        *self.layout.borrow_mut() = layout;

        truncated
    }

    /// Makes a `_` in the text mark a keyboard mnemonic, for a label that names the field next to
    /// it: `"_Name"` draws `Name` with the `N` underlined, and **Alt+N** moves the focus to the
    /// next focusable widget.  Without it (the default), every character is drawn as itself.
    ///
    /// # Returns
    ///
    /// The text widget, for chaining.
    #[must_use]
    pub fn with_mnemonic(mut self) -> Self {
        self.mnemonic = true;
        self
    }

    /// Turns the keyboard mnemonic on or off (see [`Text::with_mnemonic`]), and invalidates the
    /// widget.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to read a `_` as a mnemonic marker; `false` to draw it as itself.
    pub fn set_mnemonic(&mut self, on: bool) {
        if self.mnemonic != on {
            self.mnemonic = on;
            self.request_layout();
            self.set_invalidated(true);
        }
    }

    /// Returns whether a `_` in the text marks a keyboard mnemonic.
    ///
    /// # Returns
    ///
    /// `true` after [`Text::with_mnemonic`] or `set_mnemonic(true)`.
    pub fn has_mnemonic(&self) -> bool {
        self.mnemonic
    }

    /// Sets the upper left-hand corner, relative to the parent `Widget`.
    ///
    /// # Arguments
    ///
    /// * `x` - Horizontal position in pixels.
    /// * `y` - Vertical position in pixels.
    ///
    /// # Returns
    ///
    /// The text widget, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The text widget, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets the font.
    ///
    /// # Arguments
    ///
    /// * `font` - Sets the font.
    ///
    /// # Returns
    ///
    /// The text widget, for chaining.
    #[must_use]
    pub fn font(mut self, font: Font) -> Self {
        self.style.font = font;
        self
    }

    /// Sets the text color.
    ///
    /// # Arguments
    ///
    /// * `color` - Sets the text color.
    ///
    /// # Returns
    ///
    /// The text widget, for chaining.
    #[must_use]
    pub fn font_color(mut self, color: Color) -> Self {
        self.style.font_color = color;
        self
    }

    /// Sets the horizontal alignment.
    ///
    /// # Arguments
    ///
    /// * `justification` - Sets the horizontal alignment.
    ///
    /// # Returns
    ///
    /// The text widget, for chaining.
    #[must_use]
    pub fn justify(mut self, justification: TextJustify) -> Self {
        self.style.justification = justification;
        self
    }

    /// Sets the font, and invalidates the widget.
    ///
    /// # Arguments
    ///
    /// * `font` - The font, such as `Font::new("Body", 14, FontStyle::BOLD)`.
    pub fn set_font(&mut self, font: Font) {
        self.style.font = font;
        self.request_layout();
        self.set_invalidated(true);
    }

    /// Returns the font.
    ///
    /// # Returns
    ///
    /// A copy of the font.
    pub fn get_font(&self) -> Font {
        self.style.font.clone()
    }

    /// Sets the text color, and invalidates the widget.
    ///
    /// # Arguments
    ///
    /// * `color` - The text color.
    pub fn set_font_color(&mut self, color: Color) {
        self.style.font_color = color;
        self.set_invalidated(true);
    }

    /// Sets the text to display, and invalidates the widget.
    ///
    /// # Arguments
    ///
    /// * `msg` - The new text.
    pub fn set_text(&mut self, msg: String) {
        self.msg = msg;
        self.selection = None;
        self.dragging = false;
        self.request_layout();
        self.set_invalidated(true);
    }

    /// Returns the text color.
    ///
    /// # Returns
    ///
    /// The text color.
    pub fn get_font_color(&self) -> Color {
        self.style.font_color
    }

    /// Returns the text being displayed.
    ///
    /// # Returns
    ///
    /// A copy of the text.
    pub fn get_text(&self) -> String {
        self.msg.clone()
    }

    /// Sets how text that doesn't fit is shortened, and invalidates the widget.
    ///
    /// # Arguments
    ///
    /// * `truncate` - The mode; the default is [`Truncate::End`].
    pub fn set_truncate(&mut self, truncate: Truncate) {
        if self.truncate != truncate {
            self.truncate = truncate;
            self.request_layout();
            self.set_invalidated(true);
        }
    }

    /// Returns how text that doesn't fit is shortened.
    ///
    /// # Returns
    ///
    /// The truncation mode.
    pub fn get_truncate(&self) -> Truncate {
        self.truncate
    }

    /// Returns whether the text was shortened the last time the widget painted, so a tooltip can
    /// show the full text.
    ///
    /// # Returns
    ///
    /// `true` if the last paint drew a shortened text; `false` before the first paint.
    pub fn is_truncated(&self) -> bool {
        self.truncated.get()
    }

    /// Sets how text is broken into lines, and invalidates the widget.  With wrapping on,
    /// `truncate` is not used: only `max_lines` shortens the text.
    ///
    /// # Arguments
    ///
    /// * `wrap` - The mode; the default is [`Wrap::None`] (one line).
    pub fn set_wrap(&mut self, wrap: Wrap) {
        if self.wrap != wrap {
            self.wrap = wrap;
            self.selection = None;
            self.dragging = false;
            self.request_layout();
            self.set_invalidated(true);
        }
    }

    /// Returns how text is broken into lines.
    ///
    /// # Returns
    ///
    /// The wrap mode.
    pub fn get_wrap(&self) -> Wrap {
        self.wrap
    }

    /// Sets the most lines a wrapped text may use, and invalidates the widget.  If the text needs
    /// more, the last line ends in an ellipsis.  Has no effect while the wrap mode is
    /// [`Wrap::None`].
    ///
    /// # Arguments
    ///
    /// * `max_lines` - The limit (at least one), or `None` for no limit.
    pub fn set_max_lines(&mut self, max_lines: Option<usize>) {
        if self.max_lines != max_lines {
            self.max_lines = max_lines;
            self.request_layout();
            self.set_invalidated(true);
        }
    }

    /// Returns the line limit.
    ///
    /// # Returns
    ///
    /// The most lines, or `None` for no limit.
    pub fn get_max_lines(&self) -> Option<usize> {
        self.max_lines
    }

    /// Returns the height the text needs at a width, for layout managers so a wrapped label can
    /// push the widgets below it down.
    ///
    /// # Arguments
    ///
    /// * `p` - A painter, used to measure the text.
    /// * `width` - The width in pixels.
    ///
    /// # Returns
    ///
    /// The height in pixels: the number of lines times the line height.
    pub fn height_for_width(&self, p: &mut dyn Painter, width: u32) -> u32 {
        paint::height_for_width(p, &self.style, &self.msg, width, self.wrap, self.max_lines)
    }
}
