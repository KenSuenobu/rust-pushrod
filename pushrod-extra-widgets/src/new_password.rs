// New Password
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

//! # New password
//!
//! Two password fields, a strength meter, and a match check, for creating a password.
//!
//! ```text
//!   Password:  [••••••••••••        ]  [ ] Show
//!   Confirm:   [••••                ]
//!              [################   ]
//!              Passwords don't match
//! ```
//!
//! [`NewPassword`] is a [`Composite`] of two [`Text`] labels (the parts `password_label` and
//! `confirm_label`), two password [`TextField`]s (`password` and `confirm`), a "Show"
//! [`CheckBox`] (`show`) that reveals both, a [`LevelIndicator`] (`strength`), and a [`Text`]
//! line (`message`).
//!
//! The line shows the first unmet rule, the minimum length before the application's
//! [rules](NewPassword::rule), and then a mismatch.  It is empty while both fields are.
//!
//! # Strength
//!
//! The meter is advice: it never makes a password acceptable or not.  Unless a
//! [`score`](NewPassword::score) closure replaces it, the score from 0 to 1 is the sum of:
//!
//! - **length**: up to 0.6, in equal steps for each of the first 16 characters;
//! - **variety**: 0.1 for each of lowercase letters, uppercase letters, digits, and any other
//!   character that is present.
//!
//! It does not know common words or leaked passwords.  An application that needs that should give
//! its own score, or a rule.
//!
//! # Events
//!
//! | Event | When | Callback |
//! |---|---|---|
//! | [`PasswordChanged`] `{ id, acceptable }` | the user edits either field | [`NewPasswordCallbacks::on_password_change`] |
//!
//! # Enabling an OK button
//!
//! The read-only property `acceptable` follows [`NewPassword::is_acceptable`], so a button's
//! `enabled` property can be bound to it.
//!
//! # Example
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::new_password::NewPassword;
//! use pushrod_widgets::button::Button;
//!
//! let mut engine: Engine = Engine::new(size(360, 160), 30);
//! let password = engine.add_widget(
//!     NewPassword::new()
//!         .rule("Add a digit", |text| text.chars().any(|c| c.is_ascii_digit()))
//!         .at(12, 10),
//! );
//! let ok = engine.add_widget(Button::new("OK").at(230, 120).size(80, 24));
//!
//! engine.bind(password, "acceptable", ok, "enabled").build();
//!
//! assert!(!engine.widgets().get(ok).unwrap().is_enabled());
//! ```

use std::fmt;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget};
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::paint::{self, Painter};
use pushrod::properties::{
    Property, core_properties, expect_int, read_only, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

use crate::level_indicator::LevelIndicator;

/// The name of the first label part.
const PASSWORD_LABEL: &str = "password_label";

/// The name of the second label part.
const CONFIRM_LABEL: &str = "confirm_label";

/// The name of the password field part.
const PASSWORD_PART: &str = "password";

/// The name of the confirmation field part.
const CONFIRM_PART: &str = "confirm";

/// The name of the check box part.
const SHOW_PART: &str = "show";

/// The name of the strength meter part.
const STRENGTH_PART: &str = "strength";

/// The name of the message part.
const MESSAGE_PART: &str = "message";

/// The size of a widget made by [`NewPassword::new`], as in the mockup.
const SIZE: Size = Size { w: 336, h: 108 };

/// The minimum length of a widget made by [`NewPassword::new`].
const MIN_LENGTH: usize = 10;

/// Where the fields' edit areas start, after the labels.
const FIELD_LEFT: i32 = 88;

/// The room a text field keeps around its edit area for the focus ring.
const RING: u32 = 2;

/// The room a level indicator keeps around its bar.
const BAR_MARGIN: u32 = 3;

/// The width of the check box, with the space before it.
const SHOW_WIDTH: u32 = 68;

/// The color of the message.
const DARK: Color = Color::RGBA(90, 90, 90, 255);

/// The events a new password widget emits, for the registry.
pub(crate) const NEW_PASSWORD_EVENTS: &[EventInfo] = &[EventInfo::new(
    "PasswordChanged",
    "The user edited the password or its confirmation.",
    EventKind::Custom,
    &[
        PayloadField::new("id", "WidgetId"),
        PayloadField::new("acceptable", "bool"),
    ],
)
.default_event()
.with_callback("on_password_change")];

/// A test a password must pass.
type Rule = Box<dyn Fn(&str) -> bool>;

/// A function that scores a password's strength from 0 to 1.
type Score = Box<dyn Fn(&str) -> f64>;

/// Payload of the custom event posted when the user edits either field of a [`NewPassword`].  It
/// does not carry the password; read it with [`NewPassword::get_password`].  Receive it with
/// [`NewPasswordCallbacks::on_password_change`], or with
/// `Engine::on_custom::<PasswordChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasswordChanged {
    /// The new password widget.
    pub id: WidgetId,
    /// Whether the password passes the rules and the two fields match.
    pub acceptable: bool,
}

/// Registers new password callbacks on an [`Engine`].
pub trait NewPasswordCallbacks<S> {
    /// Registers a callback that runs each time the user edits either field.
    ///
    /// # Arguments
    ///
    /// * `id` - The new password widget.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the widget's ID, and
    ///   whether the password is acceptable.
    fn on_password_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, bool) + 'static;
}

impl<S: 'static> NewPasswordCallbacks<S> for Engine<S> {
    /// See [`NewPasswordCallbacks::on_password_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The new password widget.
    /// * `callback` - The callback.
    fn on_password_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, bool) + 'static,
    {
        self.on_custom::<PasswordChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.acceptable);
            }
        });
    }
}

/// Fields for choosing a new password, with a strength meter.  See the
/// [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::new_password::NewPassword;
///
/// let fields = NewPassword::new().min_length(12);
///
/// assert!(!fields.is_acceptable());
/// ```
pub struct NewPassword {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The labels, fields, check box, meter, and message.
    parts: PartList,
    /// The fewest characters accepted, at least 1.
    min_length: usize,
    /// The application's rules, each with the message shown while it fails.
    rules: Vec<(String, Rule)>,
    /// Replaces the built-in strength score.
    score: Option<Score>,
    /// The password field's text, as of the last sync.
    password: String,
    /// The confirmation field's text, as of the last sync.
    confirm: String,
    /// Whether the check box asks for the characters to show.
    revealed: bool,
    /// Whether the user edited a field since the last sync.
    edited: bool,
}

impl fmt::Debug for NewPassword {
    /// Writes the widget's state, leaving out the passwords and closures.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The result of writing.
    ///
    /// # Errors
    ///
    /// Returns the formatter's error.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewPassword")
            .field("core", &self.core)
            .field("min_length", &self.min_length)
            .field("revealed", &self.revealed)
            .finish_non_exhaustive()
    }
}

impl Default for NewPassword {
    /// The same as [`NewPassword::new`].
    ///
    /// # Returns
    ///
    /// The new widget.
    fn default() -> Self {
        Self::new()
    }
}

impl NewPassword {
    /// Creates empty, hidden fields that accept 10 characters or more, 336 by 108 pixels at the
    /// upper left-hand corner of its parent.
    ///
    /// # Returns
    ///
    /// The new widget.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), SIZE);

        // The parts report to the composite; the widget itself needs no input.
        core.set_event_mask(EventMask::NONE);

        Self {
            core,
            parts: PartList::new(),
            min_length: MIN_LENGTH,
            rules: Vec::new(),
            score: None,
            password: String::new(),
            confirm: String::new(),
            revealed: false,
            edited: false,
        }
    }

    /// Sets the fewest characters accepted.
    ///
    /// # Arguments
    ///
    /// * `length` - The number of characters (Unicode scalar values).  0 counts as 1: an empty
    ///   password is never acceptable.
    ///
    /// # Returns
    ///
    /// The widget, for chaining.
    #[must_use]
    pub fn min_length(mut self, length: usize) -> Self {
        self.set_min_length(length);
        self
    }

    /// Adds a rule the password must pass, after the minimum length and the rules added before.
    ///
    /// # Arguments
    ///
    /// * `message` - What to show while the rule fails, such as "Add a digit".
    /// * `passes` - Returns `true` when the password satisfies the rule.
    ///
    /// # Returns
    ///
    /// The widget, for chaining.
    #[must_use]
    pub fn rule(
        mut self,
        message: impl Into<String>,
        passes: impl Fn(&str) -> bool + 'static,
    ) -> Self {
        self.rules.push((message.into(), Box::new(passes)));
        self
    }

    /// Replaces the built-in strength score shown by the meter.
    ///
    /// # Arguments
    ///
    /// * `score` - Returns the strength of a password, from 0 (none) to 1 (strongest).  Values
    ///   outside that range are clamped.
    ///
    /// # Returns
    ///
    /// The widget, for chaining.
    #[must_use]
    pub fn score(mut self, score: impl Fn(&str) -> f64 + 'static) -> Self {
        self.score = Some(Box::new(score));
        self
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
    /// The widget, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.  The fields and the meter stretch with the width.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels; under 108 the message is cut off.
    ///
    /// # Returns
    ///
    /// The widget, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Returns what the password field holds, to store it once the user presses OK.
    ///
    /// # Returns
    ///
    /// The password, whether or not it is [acceptable](Self::is_acceptable).
    pub fn get_password(&self) -> &str {
        &self.password
    }

    /// Returns whether the password can be used.
    ///
    /// # Returns
    ///
    /// `true` when it has the minimum length, passes every rule, and both fields match.
    pub fn is_acceptable(&self) -> bool {
        self.unmet_rule().is_none() && self.password == self.confirm
    }

    /// Sets the minimum length, at least 1.
    fn set_min_length(&mut self, length: usize) {
        self.min_length = length.max(1);
        self.request_arrange_parts();
    }

    /// Returns the message of the first rule the password fails.
    fn unmet_rule(&self) -> Option<String> {
        if self.password.chars().count() < self.min_length {
            let plural = if self.min_length == 1 { "" } else { "s" };

            return Some(format!("At least {} character{plural}", self.min_length));
        }

        self.rules
            .iter()
            .find(|(_, passes)| !passes(&self.password))
            .map(|(message, _)| message.clone())
    }

    /// Returns the line under the meter.
    fn message(&self) -> String {
        if self.password.is_empty() && self.confirm.is_empty() {
            return String::new();
        }

        self.unmet_rule().unwrap_or_else(|| {
            if self.password == self.confirm {
                String::new()
            } else {
                "Passwords don't match".to_string()
            }
        })
    }

    /// Returns the meter's level for the password.
    fn strength(&self) -> f64 {
        self.score.as_ref().map_or_else(
            || default_score(&self.password),
            |score| score(&self.password),
        )
    }

    /// Returns the text of a field part.
    fn text_of(&self, cache: &WidgetCache, name: &str) -> Option<String> {
        let id = self.parts.get(name)?;

        cache.get_as::<TextField>(id).map(TextField::text)
    }

    /// Passes the enabled state and the background color on to the parts.
    fn sync_appearance(&self, cache: &mut WidgetCache) {
        let enabled = self.is_enabled();
        let color = self.get_color();

        for &(_, id) in self.parts.as_slice() {
            let Some(part) = cache.get_mut(id) else {
                continue;
            };

            if part.is_enabled() != enabled {
                part.set_enabled(enabled);
                part.set_invalidated(true);
            }
        }

        for name in [PASSWORD_LABEL, CONFIRM_LABEL, SHOW_PART, MESSAGE_PART] {
            if let Some(part) = self.parts.get(name).and_then(|id| cache.get_mut(id))
                && part.get_color() != color
            {
                part.set_color(color);
                part.set_invalidated(true);
            }
        }
    }
}

/// Scores a password by its length and the kinds of characters in it; see the
/// [module documentation](self).
fn default_score(password: &str) -> f64 {
    let kinds: [fn(char) -> bool; 4] = [
        char::is_lowercase,
        char::is_uppercase,
        |c| c.is_numeric(),
        |c| !c.is_lowercase() && !c.is_uppercase() && !c.is_numeric(),
    ];
    let length = password.chars().take(16).count() as f64;
    let variety = kinds
        .iter()
        .filter(|&&kind| password.chars().any(kind))
        .count() as f64;

    length / 16.0 * 0.6 + variety * 0.1
}

impl Widget for NewPassword {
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

    /// Enables or disables the widget and, before the next frame, its parts.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `true` to enable it, `false` to disable it.
    fn set_enabled(&mut self, enabled: bool) {
        let mut state = self.state();

        state.set(VisualState::DISABLED, !enabled);
        self.set_state(state);
        self.request_arrange_parts();
    }

    /// Lists the core properties, `min_length`, and the read-only `acceptable`.  The password is
    /// not a property, so that it is not saved or shown by tools.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);
        let length = i64::try_from(self.min_length).unwrap_or(i64::MAX);

        list.push(Property::int("min_length", length));
        list.push(Property::bool("acceptable", self.is_acceptable()));
        list
    }

    /// Sets a property by name; `min_length`, or else a core property.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`](pushrod::error::Error::Property) if there is no such
    /// property, it is read only, or the value is the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "min_length" => {
                let length = usize::try_from(expect_int(name, value)?).unwrap_or(0);

                track(self, |w| w.set_min_length(length))
            }
            "acceptable" => Err(read_only(name)),
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A group whose value is the message line; the parts describe themselves.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group).with_value(self.message())
    }

    /// Fills the background, which shows only around the parts.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the widget.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, self.get_color());
    }

    /// Returns the widget as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the widget as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for NewPassword {
    /// Creates the labels, the fields, the check box, the meter, and the message.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut message = Text::new("");

        message.set_font_color(DARK);
        parts.add(PASSWORD_LABEL, Text::new("Password:"));
        parts.add(PASSWORD_PART, TextField::new().password());
        parts.add(CONFIRM_LABEL, Text::new("Confirm:"));
        parts.add(CONFIRM_PART, TextField::new().password());
        // Added after the fields, so Tab goes from one field to the other.
        parts.add(SHOW_PART, CheckBox::new("Show"));
        // The notches sit at the strong end, as in the mockup.
        parts.add(
            STRENGTH_PART,
            LevelIndicator::new(0.0, 1.0).warning(0.99).critical(1.0),
        );
        parts.add(MESSAGE_PART, message);
    }

    /// Returns the widget's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the widget's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Places the labels in a column at the left, the fields, meter, and message beside them, and
    /// the check box after the password field.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let ring = RING as i32;
        let margin = BAR_MARGIN as i32;
        let width = self
            .get_size()
            .w
            .saturating_sub(FIELD_LEFT as u32 + SHOW_WIDTH);
        let field = |y| Rect::new(FIELD_LEFT - ring, y, width + 2 * RING, 26);
        let after = FIELD_LEFT + i32::try_from(width).unwrap_or(0);
        let placements = [
            (
                PASSWORD_LABEL,
                Rect::new(0, 4, FIELD_LEFT as u32 - RING, 18),
            ),
            (PASSWORD_PART, field(0)),
            (SHOW_PART, Rect::new(after + 6, 2, SHOW_WIDTH - 6, 22)),
            (
                CONFIRM_LABEL,
                Rect::new(0, 36, FIELD_LEFT as u32 - RING, 18),
            ),
            (CONFIRM_PART, field(32)),
            (
                STRENGTH_PART,
                Rect::new(FIELD_LEFT - margin, 63, width + 2 * BAR_MARGIN, 26),
            ),
            (MESSAGE_PART, Rect::new(FIELD_LEFT, 90, width, 18)),
        ];

        placements
            .into_iter()
            .filter_map(|(name, rect)| self.parts.get(name).map(|id| (id, rect)))
            .collect()
    }

    /// Right to left, the labels are at the right and the check box at the left.
    ///
    /// # Returns
    ///
    /// Always `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Notes that the user edited a field, or checked or cleared "Show".
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused: the change is announced when the parts are synced.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        match (self.parts.name_of(part), event) {
            (Some(PASSWORD_PART | CONFIRM_PART), Event::TextChanged { .. }) => self.edited = true,
            (Some(SHOW_PART), Event::Toggled { checked, .. }) => self.revealed = *checked,
            _ => return,
        }

        self.request_arrange_parts();
    }

    /// Reads the fields, reveals or hides them, updates the meter and the message, and announces
    /// an edit.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Posts [`PasswordChanged`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        self.sync_appearance(cache);

        if let Some(text) = self.text_of(cache, PASSWORD_PART) {
            self.password = text;
        }

        if let Some(text) = self.text_of(cache, CONFIRM_PART) {
            self.confirm = text;
        }

        for name in [PASSWORD_PART, CONFIRM_PART] {
            if let Some(field) = self
                .parts
                .get(name)
                .and_then(|id| cache.get_as_mut::<TextField>(id))
            {
                field.set_revealed(self.revealed);
            }
        }

        if let Some(meter) = self
            .parts
            .get(STRENGTH_PART)
            .and_then(|id| cache.get_as_mut::<LevelIndicator>(id))
        {
            meter.set_value(self.strength());
        }

        let message = self.message();

        if let Some(line) = self
            .parts
            .get(MESSAGE_PART)
            .and_then(|id| cache.get_as_mut::<Text>(id))
            && line.get_text() != message
        {
            line.set_text(message);
        }

        if std::mem::take(&mut self.edited) {
            let id = self.get_id();
            let acceptable = self.is_acceptable();

            ctx.post(
                EventTarget::ApplicationOnly,
                PasswordChanged { id, acceptable },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_score_grows_with_length_and_variety_and_stops_at_one() {
        assert_eq!(default_score(""), 0.0);
        assert!(default_score("aaaa") < default_score("aaaaaaaa"));
        assert!(default_score("aaaaaaaa") < default_score("aaaaaaA1"));
        assert!((default_score("Abcdefgh1234!xyz-and-more") - 1.0).abs() < 1e-9);
    }
}
