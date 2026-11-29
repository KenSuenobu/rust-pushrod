// Shadow Button Widget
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

//! # Shadow button
//!
//! A restyled replacement for the standard button, built on the `pushrod` core alone: a drop
//! shadow, a vertical gradient, and rounded corners, the decorations `pushrod-widgets` leaves out
//! on purpose.  [`register_replacements`](crate::register_replacements) registers it as
//! `pushrod.button`, so forms that use the standard button load with this look.
//!
//! It behaves like the standard button: the core's [`ClickController`] tracks the press, a click
//! (or Return / Escape when the form makes it the default or cancel button) emits `Clicked`, so
//! `engine.on_click` callbacks run.
//!
//! Like every widget, it is drawn into its own texture only when it is invalidated; the gradient
//! is a handful of lines drawn then, not per-frame pixel work.

use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::color::Color;
use pushrod::controllers::{ClickController, ControllerEvent};
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::MouseButton;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{Property, core_properties, expect_text, set_core_property, track};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetCore};

/// How far the shadow is offset from the face, in pixels.
pub const SHADOW_OFFSET: i32 = 2;

/// The shadow color.
pub const SHADOW: Color = Color::RGB(120, 120, 140);

/// The gradient's top color.
pub const GRADIENT_TOP: Color = Color::RGB(250, 250, 255);

/// The gradient's bottom color.
pub const GRADIENT_BOTTOM: Color = Color::RGB(190, 200, 225);

/// The outline color.
const OUTLINE: Color = Color::RGB(70, 80, 110);

/// A button with a drop shadow, a gradient face, and rounded corners.
#[derive(Debug)]
pub struct ShadowButton {
    core: WidgetCore,
    style: TextStyle,
    msg: String,
    pressed: bool,
}

impl Widget for ShadowButton {
    /// Returns the button's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the button's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Returns the keyboard mnemonic marked with `_` in the label.
    ///
    /// # Returns
    ///
    /// The lowercased mnemonic character, or `None` if the label has none.
    fn mnemonic(&self) -> Option<char> {
        paint::mnemonic_of(&self.msg)
    }

    /// Lists the widget's properties: the core properties, then `text`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("text", self.msg.clone()));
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
    /// property or the value is the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "text" => {
                let t = expect_text(name, value)?.to_string();

                track(self, |w| w.set_text(t))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader as a button named by its label.
    ///
    /// # Returns
    ///
    /// The widget's role, name, and click action.
    fn accessibility(&self) -> AccessInfo {
        let mut info = AccessInfo::of(self, Role::Button).with_name(&self.msg);

        info.actions |= AccessActions::CLICK;
        info
    }

    /// Draws the shadow, the gradient face with rounded corners, the outline, and the label.
    /// While pressed, the face moves onto the shadow, so the button looks pushed in.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the button.
    fn paint(&self, p: &mut dyn Painter) {
        let full = self.get_size();
        let offset = SHADOW_OFFSET as u32;

        if full.w <= offset + 2 || full.h <= offset + 2 {
            return;
        }

        let (w, h) = (full.w - offset, full.h - offset);
        let shift = if self.pressed { SHADOW_OFFSET } else { 0 };

        if !self.pressed {
            p.fill_rect(
                Rect::new(SHADOW_OFFSET + 1, SHADOW_OFFSET, w - 2, h),
                SHADOW,
            );
        }

        // The face: one gradient line per row, each corner row inset by a pixel to round it.
        for row in 0..h {
            let inset = i32::from(row == 0 || row == h - 1);
            let y = shift + row as i32;

            p.line(
                point(shift + inset, y),
                point(shift + w as i32 - 1 - inset, y),
                blend(GRADIENT_TOP, GRADIENT_BOTTOM, row, h - 1),
            );
        }

        rounded_outline(p, Rect::new(shift, shift, w, h), OUTLINE);

        paint::text_with_mnemonic(
            p,
            Rect::new(shift + 2, shift, w.saturating_sub(4), h),
            &self.style,
            self.style.font_color,
            &self.msg,
            Truncate::End,
        );
    }

    /// Feeds the button's [`ClickController`], and turns Return / Escape activation into a click.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the button.
    /// * `ctx` - The context used to emit `Clicked`.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the presses and releases the button handles, so they do not
    /// bubble to its parents; otherwise [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if let Event::Activated { id } = event {
            if *id == self.get_id() {
                ctx.emit(Event::Clicked {
                    id: *id,
                    button: MouseButton::Left,
                    count: 1,
                });
            }

            return Propagation::Continue;
        }

        self.feed_controllers(event, ctx);

        if matches!(
            event,
            Event::PointerPressed { .. } | Event::PointerReleased { .. }
        ) {
            Propagation::Stop
        } else {
            Propagation::Continue
        }
    }

    /// Follows the click controller: pressed while the pointer is down inside, `Clicked` on a
    /// release inside.
    ///
    /// # Arguments
    ///
    /// * `event` - What the controller reported.
    /// * `ctx` - The context used to emit `Clicked`.
    ///
    /// # Returns
    ///
    /// Always [`Propagation::Continue`].
    fn on_controller_event(&mut self, event: &ControllerEvent, ctx: &mut EventCtx) -> Propagation {
        match event {
            ControllerEvent::ClickPressed => self.set_pressed(true),
            ControllerEvent::ClickArmed(armed) => self.set_pressed(*armed),
            ControllerEvent::Clicked { button, count } => {
                ctx.emit(Event::Clicked {
                    id: self.get_id(),
                    button: *button,
                    count: *count,
                });
                self.set_pressed(false);
            }
            ControllerEvent::ClickCancelled => self.set_pressed(false),
            _ => {}
        }

        Propagation::Continue
    }
}

impl ShadowButton {
    /// Creates a shadow button with a label.
    ///
    /// It is 100 by 26 pixels (the face plus the shadow) at the upper left-hand corner of its
    /// parent, with the engine's default font and a dark centered label.
    ///
    /// ```rust
    /// use acme_widgets::ShadowButton;
    ///
    /// let ok = ShadowButton::new("OK");
    ///
    /// assert_eq!(ok.text(), "OK");
    /// ```
    ///
    /// # Arguments
    ///
    /// * `label` - The button's label.
    ///
    /// # Returns
    ///
    /// The new `ShadowButton`.
    pub fn new(label: impl Into<String>) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(100, 26));

        core.add_controller(ClickController::new());

        Self {
            core,
            style: TextStyle::new(Font::default(), OUTLINE, TextJustify::Center),
            msg: label.into(),
            pressed: false,
        }
    }

    /// Returns the label.
    ///
    /// # Returns
    ///
    /// The label text.
    pub fn text(&self) -> &str {
        &self.msg
    }

    /// Sets the label, and invalidates the button if it changed.
    ///
    /// # Arguments
    ///
    /// * `label` - The new label.
    pub fn set_text(&mut self, label: impl Into<String>) {
        let label = label.into();

        if label != self.msg {
            self.msg = label;
            self.set_invalidated(true);
        }
    }

    /// Returns whether the button is drawn pressed.
    ///
    /// # Returns
    ///
    /// `true` while the pointer holds the button down inside it.
    pub fn is_pressed(&self) -> bool {
        self.pressed
    }

    /// Sets the pressed look, and invalidates the button if it changed.
    ///
    /// # Arguments
    ///
    /// * `pressed` - `true` to draw the button pushed in.
    fn set_pressed(&mut self, pressed: bool) {
        if pressed != self.pressed {
            self.pressed = pressed;
            self.set_invalidated(true);
        }
    }
}

/// Blends two colors for one row of a gradient.
///
/// # Arguments
///
/// * `from` - The color at row `0`.
/// * `to` - The color at row `last`.
/// * `row` - The row being drawn.
/// * `last` - The last row; `0` means a one-row gradient, which uses `from`.
///
/// # Returns
///
/// The color for `row`.
pub fn blend(from: Color, to: Color, row: u32, last: u32) -> Color {
    if last == 0 {
        return from;
    }

    let (row, last) = (i64::from(row.min(last)), i64::from(last));
    let mix = |a: u8, b: u8| {
        let (start, end) = (i64::from(a), i64::from(b));

        // Always between `a` and `b`, so the conversion cannot fail.
        u8::try_from(start + (end - start) * row / last).unwrap_or(b)
    };

    Color::RGB(mix(from.r, to.r), mix(from.g, to.g), mix(from.b, to.b))
}

/// Draws a one-pixel outline with its corner pixels left out, so the corners look rounded.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `bounds` - The rectangle to outline; at least 3 by 3 pixels.
/// * `color` - The outline color.
fn rounded_outline(p: &mut dyn Painter, bounds: Rect, color: Color) {
    let (left, top) = (bounds.x, bounds.y);
    let (right, bottom) = (left + bounds.w as i32 - 1, top + bounds.h as i32 - 1);

    p.line(point(left + 1, top), point(right - 1, top), color);
    p.line(point(left + 1, bottom), point(right - 1, bottom), color);
    p.line(point(left, top + 1), point(left, bottom - 1), color);
    p.line(point(right, top + 1), point(right, bottom - 1), color);
}

#[cfg(test)]
mod tests {
    use super::*;
    use pushrod::backend::headless::{PaintCall, RecordingPainter};

    #[test]
    fn blend_runs_from_the_first_color_to_the_last() {
        let (black, white) = (Color::BLACK, Color::WHITE);

        assert_eq!(blend(black, white, 0, 10), black);
        assert_eq!(blend(black, white, 10, 10), white);
        assert_eq!(blend(black, white, 5, 10), Color::RGB(127, 127, 127));
        assert_eq!(blend(white, black, 5, 10), Color::RGB(128, 128, 128));
        assert_eq!(blend(black, white, 20, 10), white);
        assert_eq!(blend(black, white, 3, 0), black);
    }

    #[test]
    fn a_pressed_button_hides_its_shadow() {
        let mut button = ShadowButton::new("OK");
        let has_shadow = |b: &ShadowButton| {
            let mut p = RecordingPainter::default();

            b.paint(&mut p);
            p.calls
                .iter()
                .any(|c| matches!(c, PaintCall::FillRect(_, color) if *color == SHADOW))
        };

        assert!(has_shadow(&button));
        button.set_pressed(true);
        assert!(!has_shadow(&button));
    }

    #[test]
    fn a_button_too_small_for_its_shadow_paints_nothing() {
        let mut button = ShadowButton::new("OK");
        let mut p = RecordingPainter::default();

        button.set_size(size(3, 3));
        button.paint(&mut p);
        assert!(p.calls.is_empty());
    }
}
