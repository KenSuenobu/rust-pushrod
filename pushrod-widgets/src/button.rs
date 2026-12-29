// Button Widget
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

//! # Button
//!
//! This is a simple system `Widget` that fills its background, displays a text message within its
//! bounds, and draws a border around its frame.  It generates a `Clicked { id, button, count }` event when
//! the left mouse button is pressed and released within its bounds.
//!
//! The button follows the same behavior as a GEM button on the Atari ST: pressing the mouse
//! button selects (inverts) it; dragging out of the bounds deselects it, and dragging back in
//! selects it again.  `Clicked` is only generated if the mouse button is released while the
//! button is still selected.
//!
//! # Behavior flags
//!
//! A button's other behaviors come from the core's [`Behavior`] flags, set with the builders below
//! or `Widget::set_behavior`:
//!
//! | Flag (builder) | Look | When activated | Emits |
//! |---|---|---|---|
//! | none | normal | release inside the button; Space or Return while focused | `Clicked` |
//! | `DEFAULT_ACTION` ([`Button::default_action`]) | 2 px ring around the face | also by Return | `Clicked` |
//! | `CANCEL_ACTION` ([`Button::cancel_action`]) | normal | also by Escape | `Clicked` |
//! | `TOGGLE` ([`Button::toggle`]) | inverted while checked | each activation flips it | `Toggled` |
//! | `ACTIVATE_ON_PRESS` ([`Button::activate_on_press`]) | normal | on press, not on release | as above |
//! | `DISMISSES_DIALOG` ([`Button::dismisses_dialog`]) | normal | as above, then asks to close | also `EngineEvent::DialogDismissRequested` |

use crate::skin::{self, Skin, SkinPart};
use crate::theme::theme;
use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::color::Color;
use pushrod::controllers::{ClickController, ControllerEvent};
use pushrod::error::Result;
use pushrod::event::{EngineEvent, Event, EventCtx, EventMask, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::layout::{SizeHint, UNBOUNDED};
use pushrod::paint::{self, Badge, BadgePlace, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_int, expect_text, set_core_property, track,
};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use std::cell::Cell;

/// How far, in pixels, a default button reaches beyond its face on each side: the 2 px ring
/// and the 1 px gap inside it.
pub const DEFAULT_RING_OUTSET: u32 = 3;

/// The width of a default button's ring, in pixels.
const DEFAULT_RING_WIDTH: u8 = 2;

/// Returns the bounds to give a default button so that its face covers `face`: larger by
/// [`DEFAULT_RING_OUTSET`] on every side, so the face lines up with the buttons beside it.
///
/// # Arguments
///
/// * `face` - Where the face should be, such as the bounds of a neighboring button's slot.
///
/// # Returns
///
/// The button's bounds.
pub fn default_button_bounds(face: Rect) -> Rect {
    let outset = DEFAULT_RING_OUTSET as i32;

    Rect::new(
        face.x - outset,
        face.y - outset,
        face.w + 2 * DEFAULT_RING_OUTSET,
        face.h + 2 * DEFAULT_RING_OUTSET,
    )
}

/// A push button with a text label.
///
/// Pressing the left mouse button selects (inverts) the button; dragging out of its bounds
/// deselects it and dragging back in selects it again.  Releasing the mouse button while the
/// button is selected emits `Clicked { id, button, count }`.
#[derive(Debug)]
pub struct Button {
    /// The skin of the theme the widget was built under; see [`crate::skin`].
    skin: Skin,
    core: WidgetCore,
    style: TextStyle,
    msg: String,
    border_width: u8,
    selected: bool,
    checked: bool,
    truncate: Truncate,
    badge: Option<Badge>,
    truncated: Cell<bool>,
    literal: bool,
}

/// Returns whether an event is a key press that activates the focused button: Space, or Return
/// (keypad Enter too) unless the button is the default one, which the core activates itself on
/// Return.  Auto-repeats and presses with Ctrl, Alt or Cmd held do not count.
///
/// # Arguments
///
/// * `event` - The event the button received.
/// * `button` - The button's ID.
/// * `behavior` - The button's behavior flags.
///
/// # Returns
///
/// `true` if the button should activate.
pub(crate) fn is_activation_key(event: &Event, button: WidgetId, behavior: Behavior) -> bool {
    let Event::KeyPressed {
        id,
        key,
        modifiers,
        repeat: false,
    } = event
    else {
        return false;
    };

    if *id != button || modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) {
        return false;
    }

    match key {
        Key::Char(' ') => true,
        Key::Return | Key::KpEnter => !behavior.contains(Behavior::DEFAULT_ACTION),
        _ => false,
    }
}

impl Widget for Button {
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

    /// Returns the keyboard mnemonic marked with `_` in the label (see
    /// [`paint::parse_mnemonic`]).
    ///
    /// # Returns
    ///
    /// The lowercased mnemonic character, or `None` if the label has none.
    fn mnemonic(&self) -> Option<char> {
        if self.literal {
            return None;
        }

        paint::mnemonic_of(&self.msg)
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
        list.push(Property::int("border_width", i64::from(self.border_width)));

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
            "checked" => {
                let b = expect_bool(name, value)?;

                track(self, |w| w.set_checked(b))
            }
            "border_width" => {
                let n = u8::try_from(expect_int(name, value)?)
                    .map_err(|_| pushrod::error::Error::property(name, "expected 0 to 255"))?;

                track(self, |w| w.set_border_width(n))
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
        let mut info = AccessInfo::of(self, Role::Button).with_name(&self.msg);

        if self.behavior().contains(Behavior::TOGGLE) {
            info = info.with_toggled(self.checked.into());
        }

        info.actions |= AccessActions::CLICK;
        info
    }

    /// Reports the size the application asked for, which a default button enlarges by
    /// [`DEFAULT_RING_OUTSET`] on every side so that its face keeps that size.  A hint set with
    /// [`Widget::set_size_hint`] is returned unchanged.
    ///
    /// # Arguments
    ///
    /// * `_p` - Unused; the button does not measure its label.
    ///
    /// # Returns
    ///
    /// The button's [`SizeHint`].
    fn size_hint(&self, _p: &mut dyn Painter) -> SizeHint {
        if let Some(hint) = self.explicit_size_hint() {
            return hint;
        }

        let asked = self.requested_size();

        if !self.behavior().contains(Behavior::DEFAULT_ACTION) {
            return SizeHint::fixed(asked);
        }

        let wanted = size(
            asked.w.saturating_add(2 * DEFAULT_RING_OUTSET),
            asked.h.saturating_add(2 * DEFAULT_RING_OUTSET),
        );

        SizeHint::new(wanted, wanted, size(UNBOUNDED, UNBOUNDED))
    }

    /// Returns where the focus outline goes: inside the face, a pixel clear of its border.
    ///
    /// # Returns
    ///
    /// The rectangle, or `None` if the button is too small.
    fn focus_rect(&self) -> Option<Rect> {
        let face = self.face();
        let inner = paint::framed_focus_rect(size(face.w, face.h), self.face_border())?;

        Some(Rect::new(
            face.x + inner.x,
            face.y + inner.y,
            inner.w,
            inner.h,
        ))
    }

    /// Returns whether the face is drawn inverted, which needs a white focus outline.
    ///
    /// # Returns
    ///
    /// `true` while pressed or checked, unless a style sets the background.
    fn focus_on_dark(&self) -> bool {
        (self.state().contains(VisualState::PRESSED) || self.checked)
            && self.style().background.is_none()
    }

    /// Draws the button: a fill, the label inset by the border width, and a one-pixel frame.
    ///
    /// A default button draws that face [`DEFAULT_RING_OUTSET`] pixels inside its bounds, with a
    /// 2 px ring at the edge and a transparent 1 px gap between them.
    ///
    /// When selected, the face's colors are inverted (black background, white text); the ring
    /// does not change.  Colors, border and font set with [`Widget::set_style`] for the current
    /// state override these defaults; `border_color` also colors the ring.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the button.
    fn paint(&self, p: &mut dyn Painter) {
        let whole = self.get_size();
        let face = self.face();
        let style = self.style();
        let ringed = face.x > 0;

        if ringed {
            p.erase_rect(Rect::new(0, 0, whole.w, whole.h));
        }

        // A skin's picture replaces the fill and the border of the face, and shows the press
        // itself, so the text is not inverted over it.
        let mut skin_state = self.state();

        skin_state.set(VisualState::CHECKED, self.checked);

        let skinned = skin::paint_part(p, self, &self.skin, SkinPart::Button, skin_state, face);
        let (background, foreground) = paint::pressed_colors(
            !skinned && (self.state().contains(VisualState::PRESSED) || self.checked),
            self.get_color(),
            self.style.font_color,
        );
        let (background, foreground) = (
            style.background.unwrap_or(background),
            style.foreground.unwrap_or(foreground),
        );
        let border_color = style.border_color.unwrap_or(theme().border);
        let font = style.font.as_ref().unwrap_or(&self.style);
        let inset = self.border_width as u32 + 1;

        if skinned {
            // Drawn already.
        } else if ringed {
            // A face is opaque, like a plain button's, even with a transparent color.
            p.fill_rect(face, Color::RGB(background.r, background.g, background.b));
        } else {
            paint::fill(p, background);
        }

        if face.w > inset * 2 {
            let bounds = Rect::new(face.x + inset as i32, face.y, face.w - inset * 2, face.h);
            let drawn = if self.literal {
                paint::text(p, bounds, font, foreground, &self.msg, self.truncate)
            } else {
                paint::text_with_mnemonic(p, bounds, font, foreground, &self.msg, self.truncate)
            };

            self.truncated.set(drawn.truncated);
        } else {
            self.truncated.set(false);
        }

        if !skinned {
            paint::border_rect(p, face, border_color, self.face_border());
        }

        if ringed {
            paint::border(p, whole, border_color, DEFAULT_RING_WIDTH);
        }

        if let Some(badge) = &self.badge {
            paint::badge(
                p,
                Rect::new(0, 0, whole.w, whole.h),
                BadgePlace::Corner,
                badge,
                Badge::MAX,
                &font.font,
                false,
            );
        }
    }

    /// Feeds the button's [`ClickController`] and re-emits the pointer events.
    ///
    /// The controller does the press, track, and release tracking and reports through
    /// [`Widget::on_controller_event`] (see below); the button only reacts to the results.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the button.
    /// * `ctx` - The context used to emit `Clicked`.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the pointer events the button handles, so they do not bubble to its
    /// parents; otherwise [`Propagation::Continue`].
    ///
    /// After the button has updated itself, it also re-emits `PointerPressed`, `PointerReleased`,
    /// `PointerEntered` and `PointerExited` so the application's `on_press`, `on_release` and
    /// `on_hover` callbacks run (each is emitted after `Clicked`, when there is one).
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        // Return or Escape activated this button (it is the form's default or cancel button).
        if let Event::Activated { id } = event {
            if *id == self.get_id() {
                self.activate(ctx, MouseButton::Left, 1);
            }

            return Propagation::Continue;
        }

        if is_activation_key(event, self.get_id(), self.behavior()) {
            self.activate(ctx, MouseButton::Left, 1);
            return Propagation::Stop;
        }

        self.feed_controllers(event, ctx);

        if matches!(
            event,
            Event::PointerPressed { .. }
                | Event::PointerReleased { .. }
                | Event::PointerEntered { .. }
                | Event::PointerExited { .. }
        ) {
            ctx.emit(event.clone());
            return Propagation::Stop;
        }

        Propagation::Continue
    }

    /// Updates the selected state from the click controller, emitting `Clicked` on a click.
    ///
    /// - `ClickPressed`: selects (inverts) the button; with `ACTIVATE_ON_PRESS`, also activates it.
    /// - `ClickArmed`: selects or deselects it as the pointer re-enters or leaves while pressed.
    /// - `Clicked`: activates the button (a toggle flips and emits `Toggled`; any other button emits `Clicked`) unless it activates on press,
    ///   then deselects.
    /// - `ClickCancelled`: deselects.
    ///
    /// # Arguments
    ///
    /// * `event` - What the controller reported.
    /// * `ctx` - The context used to emit `Clicked`.
    ///
    /// # Returns
    ///
    /// Always [`Propagation::Continue`]; `handle_event` decides what stops.
    fn on_controller_event(&mut self, event: &ControllerEvent, ctx: &mut EventCtx) -> Propagation {
        match event {
            ControllerEvent::ClickPressed => {
                self.set_selected(true);

                if self.behavior().contains(Behavior::ACTIVATE_ON_PRESS) {
                    self.activate(ctx, MouseButton::Left, 1);
                }
            }
            ControllerEvent::ClickArmed(armed) => self.set_selected(*armed),
            ControllerEvent::Clicked { button, count } => {
                if !self.behavior().contains(Behavior::ACTIVATE_ON_PRESS) {
                    self.activate(ctx, *button, *count);
                }

                self.set_selected(false);
            }
            ControllerEvent::ClickCancelled => self.set_selected(false),
            _ => {}
        }

        Propagation::Continue
    }
}

impl Button {
    /// Creates a button with a label and sensible defaults.
    ///
    /// The button is 100 by 24 pixels at the upper left-hand corner of its parent, with the
    /// engine's default font, a black centered label, and a two pixel label inset.  Its face
    /// is white until set with `set_color`.  Change the defaults with the chained setters:
    ///
    /// ```rust
    /// use pushrod_widgets::button::Button;
    ///
    /// let ok = Button::new("OK").at(20, 60).size(120, 24);
    /// ```
    ///
    /// # Arguments
    ///
    /// * `label` - The button's label.
    ///
    /// # Returns
    ///
    /// The new `Button`.
    pub fn new(label: impl Into<String>) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(100, 24));

        // Space and Return arrive as key presses.  Set the mask first: adding a controller ORs
        // in its own.
        core.set_event_mask(EventMask::KEYBOARD);
        // The click controller needs presses and releases to click, and hover to follow the
        // pointer in and out of the button's bounds while pressed.
        core.add_controller(ClickController::new());

        let mut button = Self {
            skin: theme().skin.clone(),
            core,
            style: TextStyle::new(theme().font.clone(), theme().text, TextJustify::Center),
            msg: label.into(),
            border_width: 2,
            selected: false,
            checked: false,
            truncate: Truncate::End,
            truncated: Cell::new(false),
            literal: false,
            badge: None,
        };

        // The mockups draw this face white on any parent, so it is not transparent.
        button.set_color(theme().background);
        button
    }

    /// Draws the label exactly as written, for a button whose label is data (such as a resource
    /// name like `APP_LOGO`) rather than a command: a `_` is drawn as itself and marks no
    /// keyboard mnemonic.
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn without_mnemonic(mut self) -> Self {
        self.literal = true;
        self
    }

    /// Makes this the form's default button: drawn with a 2 px border ring, and activated by
    /// Return (sets [`Behavior::DEFAULT_ACTION`]).
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn default_action(self) -> Self {
        self.with_behavior(Behavior::DEFAULT_ACTION)
    }

    /// Makes this the form's cancel button: activated by Escape (sets
    /// [`Behavior::CANCEL_ACTION`]).
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn cancel_action(self) -> Self {
        self.with_behavior(Behavior::CANCEL_ACTION)
    }

    /// Makes this a toggle button: each activation flips it between checked (drawn inverted) and
    /// unchecked, and emits `Toggled { id, checked }` instead of `Clicked` (sets
    /// [`Behavior::TOGGLE`]).
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn toggle(self) -> Self {
        self.with_behavior(Behavior::TOGGLE)
    }

    /// Makes the button activate when the mouse button goes down, not when it is released (sets
    /// [`Behavior::ACTIVATE_ON_PRESS`]).
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn activate_on_press(self) -> Self {
        self.with_behavior(Behavior::ACTIVATE_ON_PRESS)
    }

    /// Makes activating the button ask the enclosing modal dialog to close: it also emits
    /// `EngineEvent::DialogDismissRequested { id }` (sets [`Behavior::DISMISSES_DIALOG`]).
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn dismisses_dialog(self) -> Self {
        self.with_behavior(Behavior::DISMISSES_DIALOG)
    }

    /// Returns whether a toggle button is checked.
    ///
    /// # Returns
    ///
    /// `true` while the button is checked; always `false` for a button that is not a toggle.
    pub fn is_checked(&self) -> bool {
        self.checked
    }

    /// Checks or unchecks a toggle button without emitting `Toggled`, and invalidates it.
    ///
    /// # Arguments
    ///
    /// * `checked` - The new state.
    pub fn set_checked(&mut self, checked: bool) {
        if self.checked != checked {
            let mut visual = self.state();

            visual.set(VisualState::CHECKED, checked);
            self.checked = checked;
            self.set_state(visual);
            self.set_invalidated(true);
        }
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
    /// The button, for chaining.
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
    /// The button, for chaining.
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
    /// The button, for chaining.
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
    /// The button, for chaining.
    #[must_use]
    pub fn font_color(mut self, color: Color) -> Self {
        self.style.font_color = color;
        self
    }

    /// Sets the label's horizontal alignment.
    ///
    /// # Arguments
    ///
    /// * `justification` - The alignment.
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn justify(mut self, justification: TextJustify) -> Self {
        self.style.justification = justification;
        self
    }

    /// Sets the label's horizontal inset.
    ///
    /// # Arguments
    ///
    /// * `width` - The inset in pixels.
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn border_width(mut self, width: u8) -> Self {
        self.border_width = width;
        self
    }

    /// Sets the label's horizontal inset, and invalidates the button.
    ///
    /// # Arguments
    ///
    /// * `width` - The inset in pixels.
    pub fn set_border_width(&mut self, width: u8) {
        self.border_width = width;
        self.set_invalidated(true);
    }

    /// Returns the label's horizontal inset.
    ///
    /// # Returns
    ///
    /// The inset in pixels.
    pub fn get_border_width(&self) -> u8 {
        self.border_width
    }

    /// Sets the label, and invalidates the button.
    ///
    /// # Arguments
    ///
    /// * `msg` - The new label.
    pub fn set_text(&mut self, msg: String) {
        self.msg = msg;
        self.set_invalidated(true);
    }

    /// Puts a [`Badge`] on the button's top-right corner: an unread count, a dot, or a short
    /// word.  A `Count(0)` hides it.
    ///
    /// # Arguments
    ///
    /// * `badge` - What to show.
    ///
    /// # Returns
    ///
    /// The button, with the badge.
    pub fn badge(mut self, badge: Badge) -> Self {
        self.badge = Some(badge);
        self
    }

    /// Sets or removes the button's [`Badge`], and invalidates the button if it changed.
    ///
    /// # Arguments
    ///
    /// * `badge` - What to show, or `None` for no badge.
    pub fn set_badge(&mut self, badge: Option<Badge>) {
        if self.badge != badge {
            self.badge = badge;
            self.set_invalidated(true);
        }
    }

    /// Returns the button's [`Badge`].
    ///
    /// # Returns
    ///
    /// The badge, or `None` if it has none.
    pub fn get_badge(&self) -> Option<&Badge> {
        self.badge.as_ref()
    }

    /// Sets how a label that doesn't fit is shortened, and invalidates the button.
    ///
    /// # Arguments
    ///
    /// * `truncate` - The mode; the default is [`Truncate::End`].
    pub fn set_truncate(&mut self, truncate: Truncate) {
        if self.truncate != truncate {
            self.truncate = truncate;
            self.set_invalidated(true);
        }
    }

    /// Returns how a label that doesn't fit is shortened.
    ///
    /// # Returns
    ///
    /// The truncation mode.
    pub fn get_truncate(&self) -> Truncate {
        self.truncate
    }

    /// Returns whether the label was shortened the last time the button painted, so a tooltip can
    /// show the full label.
    ///
    /// # Returns
    ///
    /// `true` if the last paint drew a shortened label; `false` before the first paint.
    pub fn is_truncated(&self) -> bool {
        self.truncated.get()
    }

    /// Returns the label.
    ///
    /// # Returns
    ///
    /// A copy of the label.
    pub fn get_text(&self) -> String {
        self.msg.clone()
    }

    /// Returns whether the button is drawn selected (pressed, with the pointer inside).
    ///
    /// # Returns
    ///
    /// `true` while the button is selected.
    pub fn is_selected(&self) -> bool {
        self.selected
    }

    fn set_selected(&mut self, state: bool) {
        if self.selected != state {
            let mut visual = self.state();

            visual.set(VisualState::PRESSED, state);
            self.selected = state;
            self.set_state(visual);
            self.set_invalidated(true);
        }
    }

    /// Adds a behavior flag to the ones already set.
    fn with_behavior(mut self, flag: Behavior) -> Self {
        let behavior = self.behavior() | flag;

        self.set_behavior(behavior);
        self
    }

    /// Returns where the face is drawn: the whole button, or for a default button the bounds
    /// less [`DEFAULT_RING_OUTSET`] on every side.
    ///
    /// # Returns
    ///
    /// The face, in the button's coordinates.
    fn face(&self) -> Rect {
        let Size { w, h } = self.get_size();
        let inner = if self.behavior().contains(Behavior::DEFAULT_ACTION) {
            paint::inset_rect(size(w, h), DEFAULT_RING_OUTSET)
        } else {
            None
        };

        inner.unwrap_or(Rect::new(0, 0, w, h))
    }

    /// Returns the width of the face's border.
    ///
    /// # Returns
    ///
    /// The style's border width, or 1.
    fn face_border(&self) -> u8 {
        self.style().border_width.unwrap_or(theme().border_width)
    }

    /// Performs the button's action: flips a toggle button and emits `Toggled`, or emits
    /// `Clicked`; then, for a dialog-dismissing button, emits `DialogDismissRequested`.
    ///
    /// # Arguments
    ///
    /// * `ctx` - The context used to emit events.
    /// * `button` - The mouse button reported in `Clicked`.
    /// * `count` - The click count reported in `Clicked`.
    fn activate(&mut self, ctx: &mut EventCtx, button: MouseButton, count: u8) {
        let id = self.get_id();

        if self.behavior().contains(Behavior::TOGGLE) {
            self.set_checked(!self.checked);
            ctx.emit(Event::Toggled {
                id,
                checked: self.checked,
            });
        } else {
            ctx.emit(Event::Clicked { id, button, count });
        }

        if self.behavior().contains(Behavior::DISMISSES_DIALOG) {
            ctx.emit(Event::Engine(EngineEvent::DialogDismissRequested { id }));
        }
    }
}
