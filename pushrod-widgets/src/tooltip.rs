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

//! # Tooltip
//!
//! Short help text shown after the pointer rests on a `Widget`: a pale box with a one pixel
//! black border.
//!
//! An application turns tooltips on once, with [`TooltipExt::enable_tooltips`], then gives each
//! `Widget` its text with
//! [`set_tooltip`](pushrod::widget::Widget::set_tooltip); controls bound to an
//! [action](pushrod::action::Action) take the action's.  The engine decides when the box is shown
//! and where (see [`Engine::set_tooltip_box`](pushrod::engine::Engine::set_tooltip_box)); this
//! `Widget` only draws it.

use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::error::Result;
use pushrod::font::Font;
use pushrod::geometry::{Rect, point, size};
use pushrod::layout::SizeHint;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{Property, core_properties, expect_text, set_core_property, track};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetCore, WidgetId};

/// The box's fill color.
const BACKGROUND: Color = Color::RGB(255, 255, 225);

/// The text size in points, a little smaller than a label's.
const TEXT_SIZE: u16 = 12;

/// The space between the box's left and right edges and its text.
const PADDING: u32 = 6;

/// The least height of the box.
const MIN_HEIGHT: u32 = 20;

/// The box tooltips are drawn in.  One serves the whole window.
///
/// The text is drawn on one line; a line break in it is drawn as a space.  Text too wide for the
/// window ends in an ellipsis.
///
/// # Examples
///
/// ```rust
/// use pushrod_widgets::tooltip::Tooltip;
///
/// let mut tooltip = Tooltip::new();
///
/// tooltip.set_text("Save the current file");
/// assert_eq!(tooltip.text(), "Save the current file");
/// ```
#[derive(Debug)]
pub struct Tooltip {
    core: WidgetCore,
    style: TextStyle,
    text: String,
}

impl Widget for Tooltip {
    /// Returns the tooltip's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the tooltip's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Lists the widget's properties: the core properties, then `text`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("text", &self.text));

        list
    }

    /// Sets a property by name; `text`, or else a core property.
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
                let text = expect_text(name, value)?;

                track(self, |w| w.set_text(text))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Reports the text's width plus padding, and at least 20 pixels of height.  A hint set with
    /// [`Widget::set_size_hint`] is returned instead.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter that measures the text.
    ///
    /// # Returns
    ///
    /// The widget's [`SizeHint`].
    fn size_hint(&self, p: &mut dyn Painter) -> SizeHint {
        if let Some(hint) = self.explicit_size_hint() {
            return hint;
        }

        let font = self.text_style();
        let width = p.text_width(&font, &self.line()) + PADDING * 2;
        let height = (p.line_height(&font) + 2).max(MIN_HEIGHT);

        SizeHint::fixed(size(width, height))
    }

    /// Fills the box, draws the text, then the border.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the box.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();
        let font = self.text_style();
        let bounds = self.get_size();

        paint::fill(p, style.background.unwrap_or(self.get_color()));
        paint::text(
            p,
            Rect::new(
                PADDING as i32,
                0,
                bounds.w.saturating_sub(PADDING * 2),
                bounds.h,
            ),
            &font,
            style.foreground.unwrap_or(font.font_color),
            &self.line(),
            Truncate::End,
        );
        paint::border(
            p,
            bounds,
            style.border_color.unwrap_or(Color::BLACK),
            style.border_width.unwrap_or(1),
        );
    }
}

impl Tooltip {
    /// Creates an empty tooltip box with a pale yellow fill.
    ///
    /// # Returns
    ///
    /// The new `Tooltip`.
    pub fn new() -> Self {
        let mut tooltip = Self {
            core: WidgetCore::new(point(0, 0), size(0, MIN_HEIGHT)),
            style: TextStyle::new(
                Font::new("", TEXT_SIZE, Default::default()),
                Color::BLACK,
                TextJustify::Left,
            ),
            text: String::new(),
        };

        tooltip.set_color(BACKGROUND);
        tooltip
    }

    /// Sets the text to show, and invalidates the box.  The engine sets it from the tooltip of
    /// the `Widget` under the pointer.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_string();
        self.set_invalidated(true);
    }

    /// Returns the text shown.
    ///
    /// # Returns
    ///
    /// The text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the font and color in effect: the state style's, or the box's own.
    ///
    /// # Returns
    ///
    /// The text style.
    fn text_style(&self) -> TextStyle {
        self.style().font.unwrap_or_else(|| self.style.clone())
    }

    /// Returns the text as the one line that is drawn.
    ///
    /// # Returns
    ///
    /// The text with line breaks replaced by spaces.
    fn line(&self) -> String {
        self.text.replace('\n', " ")
    }
}

impl Default for Tooltip {
    /// Creates a tooltip box with [`Tooltip::new`].
    ///
    /// # Returns
    ///
    /// The new `Tooltip`.
    fn default() -> Self {
        Self::new()
    }
}

/// Turns tooltips on for an [`Engine`].
pub trait TooltipExt {
    /// Gives the engine a [`Tooltip`] box, so that resting the pointer on a `Widget` with
    /// [tooltip text](pushrod::widget::Widget::set_tooltip) shows it.  Call it once, at startup.
    ///
    /// Showing and hiding it emit `TooltipShown` and `TooltipHidden` engine events.
    ///
    /// # Returns
    ///
    /// The box's ID, for changing its look.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnknownWidget`](pushrod::error::Error::UnknownWidget) if the root
    /// `Widget` does not exist.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::engine::Engine;
    /// use pushrod::geometry::size;
    /// use pushrod::widget::Widget;
    /// use pushrod_widgets::prelude::*;
    ///
    /// let mut engine: Engine = Engine::new(size(320, 200), 30);
    ///
    /// engine.enable_tooltips().unwrap();
    ///
    /// let mut save = Button::new("Save").at(20, 20).size(70, 26);
    ///
    /// save.set_tooltip("Save the current file");
    /// engine.add_widget(save);
    /// ```
    fn enable_tooltips(&mut self) -> Result<WidgetId>;
}

impl<S> TooltipExt for Engine<S> {
    /// Gives the engine a new [`Tooltip`] box.
    ///
    /// # Returns
    ///
    /// The box's ID.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnknownWidget`](pushrod::error::Error::UnknownWidget) if the root
    /// `Widget` does not exist.
    fn enable_tooltips(&mut self) -> Result<WidgetId> {
        self.set_tooltip_box(Box::new(Tooltip::new()))
    }
}
