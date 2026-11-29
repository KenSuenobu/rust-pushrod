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

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::color::Color;
use pushrod::error::Result;
use pushrod::font::Font;
use pushrod::geometry::{Rect, point, size};
use pushrod::layout::SizeHint;
use pushrod::paint::{self, Painter, TextStyle, Truncate, Wrap};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_color, expect_text, set_core_property, track,
};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetCore};
use std::cell::Cell;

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
            style: TextStyle::new(Font::default(), Color::BLACK, TextJustify::Left),
            msg: msg.into(),
            truncate: Truncate::End,
            wrap: Wrap::None,
            max_lines: None,
            truncated: Cell::new(false),
            mnemonic: false,
        }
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
