// Drag Value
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

//! # Drag value
//!
//! A numeric scrubber: a number that changes as you drag it sideways, and becomes a text field
//! when you click it.
//!
//! Inspectors are full of numbers (X, Y, width, height, spacing).  A spin box per number is wide
//! and slow; `DragValue` shows the number in a flat box, with an optional label (the *prefix*) at
//! the left and an optional *suffix* after the number (`"50 %"`, `"90°"`).
//!
//! - **Drag** left or right: the value changes by [`speed`](DragValue::speed) per pixel.  Hold
//!   **Shift** for fine steps (a tenth of the speed) and **Ctrl** for coarse steps (ten times).
//!   The box is inverted while dragging and the pointer is a horizontal-resize cursor.
//! - **Click without dragging**, or press **Return** while focused: the box becomes a text field
//!   showing the bare number.  Type a number, or arithmetic such as `12*4+2` or `(3+5)/2`.
//!   **Return** (or leaving the box) commits, **Escape** restores the old value.
//! - **Arrow keys** step the value by the speed (Shift and Ctrl scale it the same way).
//! - The value is always kept within [`range`](DragValue::range) and rounded to
//!   [`decimals`](DragValue::decimals) places.
//! - In the outline drawing mode the value is still shown live while dragging, but
//!   `ValueChanged` is posted once, on release, so what depends on it is not redone per pixel.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Idle
//!     Idle --> Pressed: press
//!     Pressed --> Dragging: pointer moves past a few pixels
//!     Dragging --> Dragging: pointer moves (ValueChanged)
//!     Dragging --> Idle: release (EditingFinished)
//!     Pressed --> Typing: release without dragging, or Return
//!     Typing --> Idle: Return or focus lost (ValueChanged if changed, EditingFinished)
//!     Typing --> Idle: Escape (old value restored)
//!     Idle --> Idle: arrow keys (ValueChanged)
//! ```
//!
//! It emits the core's `ValueChanged { id }` and `EditingFinished { id }` events, so the
//! application reads the new number with [`DragValue::get_value`]:
//! `engine.on_value_change(id, ..)` and `engine.on_editing_finished(id, ..)`.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::drag_value::DragValue;
//!
//! let mut engine: Engine<f64> = Engine::new(size(300, 100), 30);
//! let opacity = engine.add_widget(
//!     DragValue::new(50.0)
//!         .range(0.0, 100.0)
//!         .prefix("Opacity")
//!         .suffix(" %")
//!         .at(10, 10),
//! );
//!
//! engine.on_value_change(opacity, move |shown, ui| {
//!     if let Some(widget) = ui.get::<DragValue>(opacity) {
//!         *shown = widget.get_value();
//!     }
//! });
//!
//! let widget = engine.widgets().get_as::<DragValue>(opacity).unwrap();
//! assert_eq!(widget.text(), "50 %");
//! ```

use pushrod::accessibility::{AccessActions, AccessInfo, NumericValue, Role};
use pushrod::color::Color;
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::pointer::PointerShape;
use pushrod::properties::{
    Property, core_properties, expect_float, expect_int, expect_text, set_core_property, track,
};
use pushrod::registry::{EventInfo, PropertyValue};
use pushrod::widget::{Behavior, Widget, WidgetCore};

/// The default width of a drag value, in pixels.
pub const DEFAULT_WIDTH: u32 = 90;

/// The default height of a drag value, in pixels.
pub const HEIGHT: u32 = 24;

/// The lowest value a drag value allows until [`DragValue::range`] says otherwise.
pub const DEFAULT_MIN: f64 = -1_000_000_000.0;

/// The highest value a drag value allows until [`DragValue::range`] says otherwise.
pub const DEFAULT_MAX: f64 = 1_000_000_000.0;

/// The value change per pixel dragged until [`DragValue::speed`] says otherwise.
pub const DEFAULT_SPEED: f64 = 1.0;

/// What Shift multiplies the speed by: fine steps.
pub const FINE_FACTOR: f64 = 0.1;

/// What Ctrl multiplies the speed by: coarse steps.
pub const COARSE_FACTOR: f64 = 10.0;

/// How far, in pixels, the pointer must move from the press before it counts as a drag rather
/// than a click.
pub const DRAG_THRESHOLD: i32 = 3;

/// The most decimal places a drag value rounds to.
pub const MAX_DECIMALS: u8 = 10;

/// The space between the box's edge and its text, in pixels.
const PADDING: i32 = 6;

/// The size of the text, in points.
const FONT_SIZE: u16 = 13;

/// The color of the prefix.
const PREFIX_COLOR: Color = Color::RGBA(140, 140, 140, 255);

/// How far inside the box the second line of the typing frame is drawn, in pixels.
const FRAME_INSET: i32 = 2;

/// The events a drag value emits, for the registry.
pub const DRAG_VALUE_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "ValueChanged",
        "The value changed: while dragging, stepping, or on commit.",
        EventKind::ValueChanged,
        &[],
    )
    .default_event()
    .with_callback("on_value_change"),
    EventInfo::new(
        "EditingFinished",
        "A drag was released or typing was committed.",
        EventKind::EditingFinished,
        &[],
    )
    .with_callback("on_editing_finished"),
];

/// A drag in progress.
#[derive(Debug, Clone, Copy)]
struct Drag {
    /// Where the press was, in the widget's own x coordinates.
    start_x: i32,
    /// Where the pointer was at the last step.
    last_x: i32,
    /// Whether the pointer has moved past [`DRAG_THRESHOLD`], so this is a drag, not a click.
    moved: bool,
}

/// Text being typed.
#[derive(Debug, Clone)]
struct Typing {
    /// The text so far.
    text: String,
}

/// A numeric scrubber.  See the [module documentation](self).
#[derive(Debug)]
pub struct DragValue {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The text font.
    font: Font,
    /// The value, within the range and rounded to the decimals.
    value: f64,
    /// The value before rounding while dragging, so slow drags still add up.
    exact: f64,
    /// The lowest value.
    min: f64,
    /// The highest value.
    max: f64,
    /// The value change per pixel dragged.
    speed: f64,
    /// The decimal places the value is rounded to and shown with.
    decimals: u8,
    /// The label at the left.
    prefix: String,
    /// The text after the number.
    suffix: String,
    /// The drag in progress.
    drag: Option<Drag>,
    /// The text being typed.
    typing: Option<Typing>,
    /// Whether the drag in progress is in outline mode, so `ValueChanged` waits for the release.
    outline: bool,
    /// Whether the value changed during an outline drag, so `ValueChanged` is due on release.
    unannounced: bool,
}

impl DragValue {
    /// Creates a drag value, [`DEFAULT_WIDTH`] by [`HEIGHT`] pixels, with no label or suffix, no
    /// decimals, a speed of one per pixel, and the range [`DEFAULT_MIN`] to [`DEFAULT_MAX`].
    /// It takes keyboard focus.
    ///
    /// # Arguments
    ///
    /// * `value` - The starting value, kept within the range and rounded to the decimals.
    ///
    /// # Returns
    ///
    /// The new `DragValue`.
    pub fn new(value: f64) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(DEFAULT_WIDTH, HEIGHT));

        // Drags need the buttons and motion; stepping needs the keyboard and typing the text;
        // leaving the box commits what was typed.
        core.set_event_mask(
            EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::KEYBOARD
                | EventMask::TEXT
                | EventMask::FOCUS,
        );

        let mut widget = Self {
            core,
            font: Font::default().with_size(FONT_SIZE),
            value: 0.0,
            exact: 0.0,
            min: DEFAULT_MIN,
            max: DEFAULT_MAX,
            speed: DEFAULT_SPEED,
            decimals: 0,
            prefix: String::new(),
            suffix: String::new(),
            drag: None,
            typing: None,
            outline: false,
            unannounced: false,
        };

        widget.set_behavior(Behavior::FOCUSABLE);
        widget.set_value(value);
        widget
    }

    /// Sets the range.  The value is kept inside it.  A bound that is not a finite number
    /// becomes [`DEFAULT_MIN`] or [`DEFAULT_MAX`], and swapped bounds are put in order.
    ///
    /// # Arguments
    ///
    /// * `min` - The lowest value.
    /// * `max` - The highest value.
    ///
    /// # Returns
    ///
    /// The drag value, for chaining.
    #[must_use]
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.set_range(min, max);
        self
    }

    /// Sets how far the value moves per pixel dragged, and per arrow key press.  A speed that
    /// is not a positive finite number becomes [`DEFAULT_SPEED`].
    ///
    /// # Arguments
    ///
    /// * `speed` - The change per pixel.
    ///
    /// # Returns
    ///
    /// The drag value, for chaining.
    #[must_use]
    pub fn speed(mut self, speed: f64) -> Self {
        self.set_speed(speed);
        self
    }

    /// Sets how many decimal places the value is rounded to and shown with (at most
    /// [`MAX_DECIMALS`]).
    ///
    /// # Arguments
    ///
    /// * `decimals` - The decimal places.
    ///
    /// # Returns
    ///
    /// The drag value, for chaining.
    #[must_use]
    pub fn decimals(mut self, decimals: u8) -> Self {
        self.set_decimals(decimals);
        self
    }

    /// Sets the label drawn at the left of the box ("X", "Opacity").
    ///
    /// # Arguments
    ///
    /// * `prefix` - The label.
    ///
    /// # Returns
    ///
    /// The drag value, for chaining.
    #[must_use]
    pub fn prefix(mut self, prefix: &str) -> Self {
        self.set_prefix(prefix);
        self
    }

    /// Sets the text drawn after the number (`" %"`, `"°"`).
    ///
    /// # Arguments
    ///
    /// * `suffix` - The text.
    ///
    /// # Returns
    ///
    /// The drag value, for chaining.
    #[must_use]
    pub fn suffix(mut self, suffix: &str) -> Self {
        self.set_suffix(suffix);
        self
    }

    /// Sets the position.
    ///
    /// # Arguments
    ///
    /// * `x` - Left edge, relative to the parent.
    /// * `y` - Top edge, relative to the parent.
    ///
    /// # Returns
    ///
    /// The drag value, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the size.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The drag value, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Returns the value.
    ///
    /// # Returns
    ///
    /// The current value, within the range and rounded to the decimals.
    pub fn get_value(&self) -> f64 {
        self.value
    }

    /// Sets the value, keeping it within the range and rounding it to the decimals.  It emits
    /// no event (the application is the one changing it).  A value that is not a number is
    /// ignored.  Typing in progress is cancelled.
    ///
    /// # Arguments
    ///
    /// * `value` - The new value.
    pub fn set_value(&mut self, value: f64) {
        if value.is_nan() {
            return;
        }

        // The unrounded number is kept, so lowering and raising the decimals loses nothing.
        self.exact = value.clamp(self.min, self.max);
        self.value = self.fit(self.exact);
        self.typing = None;
        self.set_invalidated(true);
    }

    /// Returns the range.
    ///
    /// # Returns
    ///
    /// `(min, max)`.
    pub fn get_range(&self) -> (f64, f64) {
        (self.min, self.max)
    }

    /// Sets the range, keeping the value inside it.  Emits no event.  See
    /// [`DragValue::range`] for how bad bounds are repaired.
    ///
    /// # Arguments
    ///
    /// * `min` - The lowest value.
    /// * `max` - The highest value.
    pub fn set_range(&mut self, min: f64, max: f64) {
        let min = if min.is_finite() { min } else { DEFAULT_MIN };
        let max = if max.is_finite() { max } else { DEFAULT_MAX };

        (self.min, self.max) = (min.min(max), min.max(max));
        self.set_value(self.exact);
    }

    /// Returns the change per pixel dragged.
    ///
    /// # Returns
    ///
    /// The speed.
    pub fn get_speed(&self) -> f64 {
        self.speed
    }

    /// Sets the change per pixel dragged.  See [`DragValue::speed`].
    ///
    /// # Arguments
    ///
    /// * `speed` - The change per pixel.
    pub fn set_speed(&mut self, speed: f64) {
        self.speed = if speed.is_finite() && speed > 0.0 {
            speed
        } else {
            DEFAULT_SPEED
        };
    }

    /// Returns the decimal places.
    ///
    /// # Returns
    ///
    /// The number of decimal places shown.
    pub fn get_decimals(&self) -> u8 {
        self.decimals
    }

    /// Sets the decimal places and rounds the value to them.  See [`DragValue::decimals`].
    ///
    /// # Arguments
    ///
    /// * `decimals` - The decimal places.
    pub fn set_decimals(&mut self, decimals: u8) {
        self.decimals = decimals.min(MAX_DECIMALS);
        self.set_value(self.exact);
    }

    /// Returns the label at the left.
    ///
    /// # Returns
    ///
    /// The prefix.
    pub fn get_prefix(&self) -> &str {
        &self.prefix
    }

    /// Sets the label at the left.
    ///
    /// # Arguments
    ///
    /// * `prefix` - The label.
    pub fn set_prefix(&mut self, prefix: &str) {
        self.prefix = prefix.to_string();
        self.set_invalidated(true);
    }

    /// Returns the text after the number.
    ///
    /// # Returns
    ///
    /// The suffix.
    pub fn get_suffix(&self) -> &str {
        &self.suffix
    }

    /// Sets the text after the number.
    ///
    /// # Arguments
    ///
    /// * `suffix` - The text.
    pub fn set_suffix(&mut self, suffix: &str) {
        self.suffix = suffix.to_string();
        self.set_invalidated(true);
    }

    /// Returns the text shown in the box when not typing: the value with its decimals and
    /// suffix, such as `"50 %"`.
    ///
    /// # Returns
    ///
    /// The shown text, without the prefix.
    pub fn text(&self) -> String {
        format!("{}{}", format_value(self.value, self.decimals), self.suffix)
    }

    /// Returns whether the box is a text field right now.
    ///
    /// # Returns
    ///
    /// `true` while the value is being typed.
    pub fn is_typing(&self) -> bool {
        self.typing.is_some()
    }

    /// Returns the text typed so far.
    ///
    /// # Returns
    ///
    /// The text, or `None` when not typing.
    pub fn typed_text(&self) -> Option<&str> {
        self.typing.as_ref().map(|t| t.text.as_str())
    }

    /// Returns whether a drag is in progress, the pointer having moved past the click threshold.
    ///
    /// # Returns
    ///
    /// `true` while the value follows the pointer.
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some_and(|d| d.moved)
    }

    /// Clamps a value to the range and rounds it to the decimals.
    fn fit(&self, value: f64) -> f64 {
        round_to(value.clamp(self.min, self.max), self.decimals)
    }

    /// Returns the value change for one pixel or one key press, scaled by the modifiers: Shift
    /// is fine, Ctrl is coarse.
    fn scaled_speed(&self, modifiers: Modifiers) -> f64 {
        let factor = if modifiers.contains(Modifiers::SHIFT) {
            FINE_FACTOR
        } else if modifiers.contains(Modifiers::CTRL) {
            COARSE_FACTOR
        } else {
            1.0
        };

        self.speed * factor
    }

    /// Moves the value to `exact` (kept unrounded for the next pixel), and announces it if the
    /// rounded value changed: at once, or on release for an outline drag.
    fn change_to(&mut self, exact: f64, ctx: &mut EventCtx) {
        self.exact = exact.clamp(self.min, self.max);

        let value = self.fit(self.exact);

        if value != self.value {
            self.value = value;
            self.set_invalidated(true);

            if self.drag.is_some() && self.outline {
                self.unannounced = true;
            } else {
                ctx.emit(Event::ValueChanged { id: self.get_id() });
            }
        } else {
            // The pixels still count, but nothing changed on screen.
            self.set_invalidated(true);
        }
    }

    /// Turns the box into a text field showing the bare number.
    fn start_typing(&mut self, ctx: &mut EventCtx) {
        self.typing = Some(Typing {
            text: format_value(self.value, self.decimals),
        });
        ctx.request_focus(self.get_id());
        self.set_invalidated(true);
    }

    /// Ends typing.  With `commit`, the text is evaluated and, if it is a number, becomes the
    /// value; otherwise the old value stays.  Committing emits `ValueChanged` if the value
    /// changed, then `EditingFinished`.
    fn stop_typing(&mut self, commit: bool, ctx: &mut EventCtx) {
        let Some(typing) = self.typing.take() else {
            return;
        };

        self.set_invalidated(true);

        if !commit {
            return;
        }

        if let Some(number) = evaluate(&typing.text) {
            self.change_to(number, ctx);
        }

        self.exact = self.value;
        ctx.emit(Event::EditingFinished { id: self.get_id() });
    }

    /// Follows the pointer to `x` (the widget's own coordinates) while the button is down.
    fn follow(&mut self, x: i32, ctx: &mut EventCtx) {
        let Some(mut drag) = self.drag else {
            return;
        };
        let mut steps = x - drag.last_x;

        if !drag.moved {
            if (x - drag.start_x).abs() < DRAG_THRESHOLD {
                return;
            }

            drag.moved = true;
            steps = x - drag.start_x;
        }

        drag.last_x = x;
        self.drag = Some(drag);

        let delta = f64::from(steps) * self.scaled_speed(ctx.modifiers());

        self.change_to(self.exact + delta, ctx);
    }

    /// Handles a key while typing.
    fn typing_key(&mut self, key: Key, ctx: &mut EventCtx) {
        match key {
            Key::Return | Key::KpEnter => self.stop_typing(true, ctx),
            Key::Escape => self.stop_typing(false, ctx),
            Key::Backspace => {
                if let Some(typing) = self.typing.as_mut() {
                    typing.text.pop();
                    self.set_invalidated(true);
                }
            }
            _ => {}
        }
    }

    /// Handles a key while not typing: Return starts typing, the arrow keys step.
    fn step_key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        // Never smaller than the last decimal place, so a step always changes the value.
        let one_place = 10f64.powi(-i32::from(self.decimals));
        let step = self.scaled_speed(modifiers).max(one_place);

        match key {
            Key::Return | Key::KpEnter => self.start_typing(ctx),
            Key::Left | Key::Down => self.change_to(self.value - step, ctx),
            Key::Right | Key::Up => self.change_to(self.value + step, ctx),
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }

    /// Returns the font the text is drawn with.
    fn text_style(&self) -> TextStyle {
        let font = self
            .style()
            .font
            .map_or_else(|| self.font.clone(), |s| s.font);

        TextStyle::new(font, Color::BLACK, TextJustify::Left)
    }
}

/// Rounds a value to a number of decimal places.
///
/// # Arguments
///
/// * `value` - The value.
/// * `decimals` - The decimal places (at most [`MAX_DECIMALS`]).
///
/// # Returns
///
/// The rounded value.
pub fn round_to(value: f64, decimals: u8) -> f64 {
    let scale = 10f64.powi(i32::from(decimals.min(MAX_DECIMALS)));

    (value * scale).round() / scale
}

/// Writes a value with a fixed number of decimal places, never as "-0".
///
/// # Arguments
///
/// * `value` - The value.
/// * `decimals` - The decimal places.
///
/// # Returns
///
/// The text, such as `"137"` or `"0.25"`.
pub fn format_value(value: f64, decimals: u8) -> String {
    let text = format!("{:.*}", usize::from(decimals.min(MAX_DECIMALS)), value);

    match text.strip_prefix('-') {
        Some(rest) if rest.chars().all(|c| c == '0' || c == '.') => rest.to_string(),
        _ => text,
    }
}

/// Evaluates typed arithmetic: numbers with `+`, `-`, `*`, `/`, unary signs, and parentheses.
/// Spaces are ignored, and `,` counts as the decimal point.
///
/// # Arguments
///
/// * `text` - What was typed, such as `"12*4+2"`.
///
/// # Returns
///
/// The result, or `None` if the text is not a well-formed expression or the result is not a
/// finite number (a division by zero).
pub fn evaluate(text: &str) -> Option<f64> {
    let chars: Vec<char> = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| if c == ',' { '.' } else { c })
        .collect();
    let mut at = 0;
    let result = parse_sum(&chars, &mut at)?;

    (at == chars.len() && result.is_finite()).then_some(result)
}

/// Parses `term (('+' | '-') term)*`.
fn parse_sum(chars: &[char], at: &mut usize) -> Option<f64> {
    let mut total = parse_product(chars, at)?;

    while let Some(&sign) = chars.get(*at).filter(|c| matches!(c, '+' | '-')) {
        *at += 1;

        let next = parse_product(chars, at)?;

        total = if sign == '+' {
            total + next
        } else {
            total - next
        };
    }

    Some(total)
}

/// Parses `factor (('*' | '/') factor)*`.
fn parse_product(chars: &[char], at: &mut usize) -> Option<f64> {
    let mut total = parse_factor(chars, at)?;

    while let Some(&sign) = chars.get(*at).filter(|c| matches!(c, '*' | '/')) {
        *at += 1;

        let next = parse_factor(chars, at)?;

        total = if sign == '*' {
            total * next
        } else {
            total / next
        };
    }

    Some(total)
}

/// Parses a signed number or a parenthesized sum.
fn parse_factor(chars: &[char], at: &mut usize) -> Option<f64> {
    match chars.get(*at)? {
        '-' => {
            *at += 1;
            parse_factor(chars, at).map(|v| -v)
        }
        '+' => {
            *at += 1;
            parse_factor(chars, at)
        }
        '(' => {
            *at += 1;

            let inner = parse_sum(chars, at)?;

            (chars.get(*at) == Some(&')')).then(|| {
                *at += 1;
                inner
            })
        }
        _ => {
            let start = *at;

            while chars
                .get(*at)
                .is_some_and(|c| c.is_ascii_digit() || *c == '.')
            {
                *at += 1;
            }

            chars[start..*at].iter().collect::<String>().parse().ok()
        }
    }
}

impl Widget for DragValue {
    /// Returns the widget's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the widget's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A slider-like numeric control named by its prefix, whose value is the text shown.
    fn accessibility(&self) -> AccessInfo {
        let numeric = NumericValue {
            value: self.value,
            min: self.min,
            max: self.max,
            step: Some(self.speed),
        };
        let info = AccessInfo::of(self, Role::Slider)
            .with_numeric(numeric)
            .with_value(self.text())
            .with_actions(AccessActions::FOCUS | AccessActions::SET_VALUE);

        if self.prefix.is_empty() {
            info
        } else {
            info.with_literal_name(&self.prefix)
        }
    }

    /// Returns the pointer shape: horizontal resize over the box, an I-beam while typing.
    ///
    /// # Arguments
    ///
    /// * `_point` - The pointer position.
    ///
    /// # Returns
    ///
    /// The shape.
    fn pointer_shape(&self, _point: Point) -> Option<PointerShape> {
        Some(if self.typing.is_some() {
            PointerShape::Text
        } else {
            PointerShape::ResizeEW
        })
    }

    /// Draws the box flat: white with a one-pixel black border, the prefix in gray at the left
    /// and the value right-aligned; inverted (black, white text) while dragging; and, while
    /// typing, with a second inset border, the bare number left-aligned, and a caret.
    /// Colors and a font set with [`Widget::set_style`] override the defaults.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the widget.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let appearance = self.style();
        let ink = appearance.border_color.unwrap_or(Color::BLACK);
        let dragging = self.is_dragging();
        let (fill, text_color) = paint::pressed_colors(
            dragging,
            appearance.background.unwrap_or(Color::WHITE),
            appearance.foreground.unwrap_or(Color::BLACK),
        );
        let all = Rect::new(0, 0, bounds.w, bounds.h);
        let inside = Rect::new(
            PADDING,
            0,
            bounds.w.saturating_sub(2 * PADDING as u32),
            bounds.h,
        );
        let style = self.text_style();

        p.fill_rect(all, fill);
        p.rect(all, ink);

        if let Some(typing) = &self.typing {
            let frame = Rect::new(
                FRAME_INSET,
                FRAME_INSET,
                bounds.w.saturating_sub(2 * FRAME_INSET as u32),
                bounds.h.saturating_sub(2 * FRAME_INSET as u32),
            );
            let width = p.text_width(&style, &typing.text) as i32;
            let height = p.line_height(&style) as i32;
            let top = (bounds.h as i32 - height) / 2;

            p.rect(frame, ink);
            paint::text(p, inside, &style, text_color, &typing.text, Truncate::Start);
            p.line(
                point(PADDING + width, top),
                point(PADDING + width, top + height),
                text_color,
            );
            return;
        }

        let shown = TextStyle::new(style.font.clone(), text_color, TextJustify::Right);
        let value = self.text();
        let value_width = p.text_width(&style, &value) as i32;

        if !self.prefix.is_empty() {
            let prefix_color = if dragging { Color::WHITE } else { PREFIX_COLOR };
            let room = (inside.w as i32 - value_width - PADDING).max(0) as u32;
            let label = Rect::new(inside.x, 0, room, bounds.h);

            paint::text(p, label, &style, prefix_color, &self.prefix, Truncate::End);
        }

        paint::text(p, inside, &shown, text_color, &value, Truncate::Start);
    }

    /// Handles dragging, clicking to type, typed text, and the keys.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Emits `ValueChanged` and `EditingFinished`, and gives the widget's position and
    ///   the modifier keys held.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what the widget used.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let me = self.get_id();

        match event {
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } => {
                // A press while typing belongs to the text field.
                if self.typing.is_none() {
                    let x = position.x - ctx.origin().x;

                    self.drag = Some(Drag {
                        start_x: x,
                        last_x: x,
                        moved: false,
                    });
                    self.outline = self.effective_drawing_mode(ctx).is_outline();
                    self.unannounced = false;
                    self.exact = self.value;
                }

                Propagation::Stop
            }
            Event::PointerMoved { position, .. } if self.drag.is_some() => {
                self.follow(position.x - ctx.origin().x, ctx);
                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } => {
                let Some(drag) = self.drag.take() else {
                    return Propagation::Stop;
                };

                self.set_invalidated(true);

                if drag.moved {
                    // Outline mode: the change is announced once, now.
                    if std::mem::take(&mut self.unannounced) {
                        ctx.emit(Event::ValueChanged { id: me });
                    }

                    ctx.emit(Event::EditingFinished { id: me });
                } else {
                    self.start_typing(ctx);
                }

                Propagation::Stop
            }
            Event::TextEntered { id, text } if *id == me => {
                if let Some(typing) = self.typing.as_mut() {
                    typing.text.extend(text.chars().filter(|c| !c.is_control()));
                    self.set_invalidated(true);
                }

                Propagation::Stop
            }
            Event::FocusLost { id } if *id == me => {
                self.stop_typing(true, ctx);
                Propagation::Continue
            }
            Event::KeyPressed { key, modifiers, .. } => {
                if self.typing.is_some() {
                    self.typing_key(*key, ctx);
                    Propagation::Stop
                } else if modifiers.intersects(Modifiers::ALT | Modifiers::GUI) {
                    Propagation::Continue
                } else {
                    self.step_key(*key, *modifiers, ctx)
                }
            }
            _ => Propagation::Continue,
        }
    }

    /// Returns whether the widget wants typed text: while its box is a text field.
    ///
    /// # Returns
    ///
    /// `true` while typing.
    fn accepts_text_input(&self) -> bool {
        self.typing.is_some()
    }

    /// Lists the properties: the core ones, then `value`, `min`, `max`, `speed`, `decimals`,
    /// `prefix`, and `suffix`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::float("value", self.value));
        list.push(Property::float("min", self.min));
        list.push(Property::float("max", self.max));
        list.push(Property::float("speed", self.speed));
        list.push(Property::int("decimals", i64::from(self.decimals)));
        list.push(Property::text("prefix", self.prefix.clone()));
        list.push(Property::text("suffix", self.suffix.clone()));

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
    /// Returns [`Error::Property`] if there is no such property or the value is the wrong kind
    /// or out of range.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "value" => {
                let n = expect_float(name, value)?;

                track(self, |w| w.set_value(n))
            }
            "min" => {
                let n = expect_float(name, value)?;
                let max = self.max;

                track(self, |w| w.set_range(n, max))
            }
            "max" => {
                let n = expect_float(name, value)?;
                let min = self.min;

                track(self, |w| w.set_range(min, n))
            }
            "speed" => {
                let n = expect_float(name, value)?;

                track(self, |w| w.set_speed(n))
            }
            "decimals" => {
                let n = expect_int(name, value)?;

                if !(0..=i64::from(MAX_DECIMALS)).contains(&n) {
                    return Err(Error::property(name, "must be from 0 to 10"));
                }

                track(self, |w| w.set_decimals(n as u8))
            }
            "prefix" => {
                let text = expect_text(name, value)?.to_string();

                track(self, |w| w.set_prefix(&text))
            }
            "suffix" => {
                let text = expect_text(name, value)?.to_string();

                track(self, |w| w.set_suffix(&text))
            }
            _ => set_core_property(self, name, value),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_follows_the_usual_precedence() {
        assert_eq!(evaluate("12*4+2"), Some(50.0));
        assert_eq!(evaluate("(3+5)/2"), Some(4.0));
        assert_eq!(evaluate(" -2 * -3 "), Some(6.0));
        assert_eq!(evaluate("1,5+1"), Some(2.5));
        assert_eq!(evaluate("2+3*4"), Some(14.0));
    }

    #[test]
    fn malformed_arithmetic_is_refused() {
        for bad in ["", "abc", "1+", "(1", "1)", "1/0", "1..2.", "*3"] {
            assert_eq!(evaluate(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn values_are_written_with_their_decimals_and_never_as_negative_zero() {
        assert_eq!(format_value(137.0, 0), "137");
        assert_eq!(format_value(0.25, 2), "0.25");
        assert_eq!(format_value(-0.001, 1), "0.0");
        assert_eq!(format_value(-2.5, 1), "-2.5");
    }

    #[test]
    fn rounding_stops_at_the_decimal_cap() {
        assert_eq!(round_to(1.2345, 2), 1.23);
        assert_eq!(round_to(1.5, 0), 2.0);
    }
}
