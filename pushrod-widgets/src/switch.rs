// Switch Widget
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

//! # Switch
//!
//! A label followed by an on/off track with a sliding knob, for settings that take effect
//! immediately.  The track is white with the knob on the left when off, and black with the knob
//! on the right when on.
//!
//! * **Click:** clicking anywhere on the widget, label included, toggles it.
//! * **Drag:** pressing and dragging moves the knob with the pointer; on release the switch
//!   takes the side the pointer is on (the knob is drawn there while the button is down).
//! * **Keyboard:** Space toggles it while it has the keyboard focus.
//!
//! A change emits `Toggled { id, checked }`.  Setting the state with [`Switch::set_checked`]
//! emits nothing.  Dragging to the side the switch is already on changes nothing and emits
//! nothing.

use crate::theme::theme;
use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::color::Color;
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::input::{Key, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_text, set_core_property, track,
};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore};

/// The width of the track, in pixels.
const TRACK_WIDTH: u32 = 50;

/// The height of the track, in pixels.
const TRACK_HEIGHT: u32 = 22;

/// The width of the knob, in pixels.
const KNOB_WIDTH: u32 = 20;

/// The height of the knob, in pixels.
const KNOB_HEIGHT: u32 = 18;

/// The space between the track's edge and the knob, in pixels.
const KNOB_INSET: i32 = 2;

/// The gap between the label and the track, in pixels.
const GAP: i32 = 6;

/// How far the pointer must travel from where it was pressed before the press is a drag, in
/// pixels.
const DRAG_THRESHOLD: i32 = 3;

/// A sliding on/off switch with a label.
///
/// See the [module documentation](self) for its behavior.
#[derive(Debug)]
pub struct Switch {
    core: WidgetCore,
    style: TextStyle,
    label: String,
    checked: bool,
    /// `true` while the mouse button is down on the switch.
    pressed: bool,
    /// Where the pointer went down, in the switch's own coordinates.
    press_x: i32,
    /// `true` once the pointer has travelled far enough from the press to count as a drag.
    dragging: bool,
    /// The state the knob shows while dragging: the side the pointer is on.
    drag_to: bool,
}

impl Widget for Switch {
    /// Returns the switch's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the switch's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// The widget's background does not change, so the outline stays black.
    ///
    /// # Returns
    ///
    /// Always `false`.
    fn focus_on_dark(&self) -> bool {
        false
    }

    /// Outlines the track with a two-pixel margin.
    ///
    /// # Returns
    ///
    /// The rectangle, or `None` if it falls outside the widget.
    fn focus_rect(&self) -> Option<Rect> {
        let size = self.get_size();
        let track = Self::track_bounds(size);
        let outline = Rect::new(track.x - 2, track.y - 2, track.w + 4, track.h + 4);
        let widget = Rect::new(0, 0, size.w, size.h);

        outline.intersection(&widget)
    }

    /// Returns the keyboard mnemonic marked with `_` in the label (see
    /// [`paint::parse_mnemonic`]).
    ///
    /// # Returns
    ///
    /// The lowercased mnemonic character, or `None` if the label has none.
    fn mnemonic(&self) -> Option<char> {
        paint::mnemonic_of(&self.label)
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("text", self.get_text()));
        list.push(Property::bool("checked", self.checked));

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
    /// property, it is read only, or the value is the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "text" => {
                let t = expect_text(name, value)?.to_string();

                track(self, |w| w.set_text(t))
            }
            "checked" => {
                let b = expect_bool(name, value)?;

                track(self, |w| w.set_checked(b))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader: a toggle with the label as its name.
    ///
    /// # Returns
    ///
    /// The widget's role, name, state, and actions.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::CheckBox)
            .with_name(&self.label)
            .with_toggled(self.checked.into())
            .with_actions(AccessActions::CLICK | AccessActions::FOCUS)
    }

    /// Draws the label and the track with its knob.
    ///
    /// The track is black when on and white when off, with a one-pixel frame; the knob is a
    /// white block, framed in black when the track is white.  While the pointer is dragging, the
    /// knob and track show the side the pointer is on.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the switch.
    fn paint(&self, p: &mut dyn Painter) {
        let size = self.get_size();
        let style = self.style();
        let frame = style.border_color.unwrap_or(theme().border);
        let foreground = style.foreground.unwrap_or(self.style.font_color);
        let font = style.font.as_ref().unwrap_or(&self.style);
        let track = Self::track_bounds(size);
        let on = self.shown_checked();

        paint::fill(p, style.background.unwrap_or(self.get_color()));

        let label_width = (track.x - GAP).max(0) as u32;

        if label_width > 0 {
            paint::text_with_mnemonic(
                p,
                Rect::new(0, 0, label_width, size.h),
                font,
                foreground,
                &self.label,
                Truncate::End,
            );
        }

        p.fill_rect(
            track,
            if on {
                theme().border
            } else {
                theme().background
            },
        );
        paint::border_rect(
            p,
            track,
            frame,
            style.border_width.unwrap_or(theme().border_width),
        );

        let knob_x = if on {
            track.x + track.w as i32 - KNOB_INSET - KNOB_WIDTH as i32
        } else {
            track.x + KNOB_INSET
        };
        let knob = Rect::new(knob_x, track.y + KNOB_INSET, KNOB_WIDTH, KNOB_HEIGHT);

        p.fill_rect(knob, theme().background);

        if !on {
            paint::border_rect(p, knob, frame, 1);
        }
    }

    /// Toggles on a click, Space, or a mnemonic, and follows a drag of the knob.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the switch.
    /// * `ctx` - The context used to emit `Toggled` and to turn window coordinates into the
    ///   switch's own.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the pointer events and the Space key press it handles;
    /// otherwise [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::Activated { id } => {
                if *id == self.get_id() {
                    self.toggle(ctx);
                }

                Propagation::Continue
            }
            Event::KeyPressed {
                key: Key::Char(' '),
                repeat: false,
                ..
            } => {
                self.toggle(ctx);
                Propagation::Stop
            }
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } => {
                self.pressed = true;
                self.dragging = false;
                self.drag_to = self.checked;
                self.press_x = position.x - ctx.origin().x;
                Propagation::Stop
            }
            Event::PointerMoved { position, .. } if self.pressed => {
                self.drag(position.x - ctx.origin().x);
                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                position,
                ..
            } if self.pressed => {
                let local = point(position.x - ctx.origin().x, position.y - ctx.origin().y);
                let size = self.get_size();
                let inside = local.x >= 0
                    && local.y >= 0
                    && local.x < size.w as i32
                    && local.y < size.h as i32;

                self.pressed = false;

                if self.dragging {
                    self.dragging = false;
                    self.set_invalidated(true);
                    self.change_to(self.drag_to, ctx);
                } else if inside {
                    self.toggle(ctx);
                }

                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }
}

impl Switch {
    /// Creates an off switch with a label.
    ///
    /// It is 150 by 24 pixels at the upper left-hand corner of its parent, can take keyboard
    /// focus, and has a transparent background until set with `set_color`.  The track is at the
    /// right-hand end, the label fills the space before it.
    ///
    /// ```rust
    /// use pushrod_widgets::switch::Switch;
    ///
    /// let wifi = Switch::new("Wi-Fi").at(20, 20).checked(true);
    /// ```
    ///
    /// # Arguments
    ///
    /// * `label` - The text before the track.
    ///
    /// # Returns
    ///
    /// The new `Switch`.
    pub fn new(label: impl Into<String>) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(150, 24));

        // The pointer drives the knob; Space toggles.  Set the mask first.
        core.set_event_mask(
            EventMask::POINTER_BUTTONS | EventMask::POINTER_MOTION | EventMask::KEYBOARD,
        );

        let mut switch = Self {
            core,
            style: TextStyle::new(theme().font.clone(), theme().text, TextJustify::Left),
            label: label.into(),
            checked: false,
            pressed: false,
            press_x: 0,
            dragging: false,
            drag_to: false,
        };

        switch.set_behavior(Behavior::FOCUSABLE);
        switch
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
    /// The switch, for chaining.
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
    /// The switch, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets the label font.
    ///
    /// # Arguments
    ///
    /// * `font` - The font handle.
    ///
    /// # Returns
    ///
    /// The switch, for chaining.
    #[must_use]
    pub fn font(mut self, font: Font) -> Self {
        self.style.font = font;
        self
    }

    /// Sets the label color.
    ///
    /// # Arguments
    ///
    /// * `color` - The label color.
    ///
    /// # Returns
    ///
    /// The switch, for chaining.
    #[must_use]
    pub fn font_color(mut self, color: Color) -> Self {
        self.style.font_color = color;
        self
    }

    /// Starts the switch on or off.
    ///
    /// # Arguments
    ///
    /// * `checked` - The starting state.
    ///
    /// # Returns
    ///
    /// The switch, for chaining.
    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        self.set_checked(checked);
        self
    }

    /// Turns the switch on or off.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `checked` - The new state.
    pub fn set_checked(&mut self, checked: bool) {
        if self.checked != checked {
            self.checked = checked;

            let mut visual = self.state();

            visual.set(VisualState::CHECKED, checked);
            self.set_state(visual);
            self.set_invalidated(true);
        }
    }

    /// Returns whether the switch is on.
    ///
    /// # Returns
    ///
    /// `true` when on.
    pub fn is_checked(&self) -> bool {
        self.checked
    }

    /// Sets the label, and invalidates the switch.
    ///
    /// # Arguments
    ///
    /// * `label` - The new label.
    pub fn set_text(&mut self, label: impl Into<String>) {
        self.label = label.into();
        self.set_invalidated(true);
    }

    /// Returns the label.
    ///
    /// # Returns
    ///
    /// A copy of the label.
    pub fn get_text(&self) -> String {
        self.label.clone()
    }

    /// Flips the switch as a click or Space would, and emits `Toggled { id, checked }`.
    ///
    /// # Arguments
    ///
    /// * `ctx` - The context used to emit `Toggled`.
    pub fn toggle(&mut self, ctx: &mut EventCtx) {
        self.change_to(!self.checked, ctx);
    }

    /// Sets the state, and emits `Toggled` only if it changed.
    fn change_to(&mut self, checked: bool, ctx: &mut EventCtx) {
        if self.checked != checked {
            self.set_checked(checked);
            ctx.emit(Event::Toggled {
                id: self.get_id(),
                checked,
            });
        }
    }

    /// The state to draw: the dragged-to side during a drag, otherwise the real state.
    fn shown_checked(&self) -> bool {
        if self.dragging {
            self.drag_to
        } else {
            self.checked
        }
    }

    /// Follows the pointer to `x` (in the switch's own coordinates): a drag starts once it is
    /// [`DRAG_THRESHOLD`] pixels from the press, and the knob takes the side `x` is on.
    fn drag(&mut self, x: i32) {
        if !self.dragging && (x - self.press_x).abs() < DRAG_THRESHOLD {
            return;
        }

        let track = Self::track_bounds(self.get_size());
        let to = x >= track.x + track.w as i32 / 2;

        if !self.dragging || self.drag_to != to {
            self.dragging = true;
            self.drag_to = to;
            self.set_invalidated(true);
        }
    }

    /// The track's rectangle: at the right-hand edge, centered vertically.
    fn track_bounds(size: Size) -> Rect {
        let x = size.w as i32 - TRACK_WIDTH as i32 - 1;
        let y = (size.h as i32 - TRACK_HEIGHT as i32) / 2;

        Rect::new(x.max(0), y.max(0), TRACK_WIDTH, TRACK_HEIGHT)
    }
}
