// Shortcut Field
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

//! # Shortcut Field
//!
//! A [`ShortcutField`] records a key combination instead of typed text, for letting users change
//! keyboard shortcuts.  Its value is a [`Shortcut`], the same type actions use.
//!
//! # Recording
//!
//! Clicking the field, or giving it the keyboard focus, starts recording: it shows
//! "Press keys…", then the modifiers held ("Ctrl+Shift+…").  The next key that is not a modifier
//! completes the combination.  While it records, key presses reach the field even when they are
//! an action's shortcut, so no action runs.
//!
//! | Key | While recording | Focused, not recording |
//! |---|---|---|
//! | Escape | cancels, keeping the value | closes a dialog, as usual |
//! | Backspace | clears the value | clears the value |
//! | Tab, Shift+Tab | moves the focus | moves the focus |
//! | Return, Space | recorded | starts recording |
//! | anything else | recorded | does what it usually does |
//!
//! With Ctrl, Alt, or Cmd held, Tab is recorded too, and with any modifier so are Escape and
//! Backspace.  A key Pushrod has no name for ([`Key::Other`]) is not recorded.
//!
//! # Conflicts
//!
//! Give the field a [`conflicts`](ShortcutField::conflicts) closure that names what already uses a
//! combination.  Such a combination is rejected: the field shows it with "Used by …" underneath,
//! keeps its value, and goes on recording.
//!
//! # Events
//!
//! | Event | When | Callback |
//! |---|---|---|
//! | [`ShortcutChanged`] `{ id, combo }` | the user records or clears a combination | [`ShortcutFieldCallbacks::on_shortcut_change`] |
//! | [`Event::ValueChanged`] | at the same time | `Engine::on_value_change` |
//!
//! # Example
//!
//! ```rust
//! use pushrod::action::{Shortcut, StandardShortcut};
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::shortcut_field::{ShortcutField, ShortcutFieldCallbacks};
//!
//! let mut engine: Engine<Option<Shortcut>> = Engine::new(size(320, 100), 30);
//! let open = StandardShortcut::Open.shortcut();
//! let save = engine.add_widget(
//!     ShortcutField::new()
//!         .value(Some(StandardShortcut::Save.shortcut()))
//!         .conflicts(move |combo| (*combo == open).then(|| "Open".to_string()))
//!         .at(80, 20),
//! );
//!
//! engine.on_shortcut_change(save, |state, _ui, _id, combo| *state = combo);
//! ```

use std::fmt;

use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::action::Shortcut;
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::error::Error;
use pushrod::error::Result;
use pushrod::event::{
    EngineEvent, Event, EventCtx, EventKind, EventMask, EventPhase, EventTarget, Propagation,
};
use pushrod::font::Font;
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{Property, core_properties, expect_text, set_core_property, track};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::menu::shortcut_label;

/// The size of a field made by [`ShortcutField::new`]: the mockup's box, the room for its ring,
/// and the line under it.
const FIELD_SIZE: Size = Size { w: 164, h: 48 };

/// The height of the box and its ring.
const ROW_HEIGHT: u32 = 26;

/// The room around the box for the ring shown while recording.
const RING: u32 = 2;

/// The space between the box's edge and its text.
const PADDING: u32 = 4;

/// Where the line under the box starts.
const MESSAGE_TOP: u32 = 30;

/// The height of the line under the box.
const MESSAGE_HEIGHT: u32 = 18;

/// The size of the message's font.
const MESSAGE_SIZE: u16 = 13;

/// The color of the message.
const DARK: Color = Color::RGBA(90, 90, 90, 255);

/// The color of "Press keys…".
const FAINT: Color = Color::RGBA(150, 150, 150, 255);

/// What an empty field shows while recording.
const PROMPT: &str = "Press keys…";

/// The modifiers a combination can hold, with the names [`shortcut_label`] writes for them.
const MODIFIER_NAMES: [(Modifiers, &str); 4] = [
    (Modifiers::CTRL, "Ctrl+"),
    (Modifiers::ALT, "Alt+"),
    (Modifiers::SHIFT, "Shift+"),
    (Modifiers::GUI, "Cmd+"),
];

/// The keys whose names [`shortcut_label`] writes as more than one character, other than the
/// function keys.
const NAMED_KEYS: [Key; 17] = [
    Key::Char(' '),
    Key::Tab,
    Key::Return,
    Key::Escape,
    Key::Menu,
    Key::Backspace,
    Key::Delete,
    Key::Insert,
    Key::Home,
    Key::End,
    Key::PageUp,
    Key::PageDown,
    Key::Up,
    Key::Down,
    Key::Left,
    Key::Right,
    Key::KpEnter,
];

/// The events a shortcut field emits, for the registry.
pub(crate) const SHORTCUT_FIELD_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "ValueChanged",
        "The user recorded or cleared a combination.",
        EventKind::ValueChanged,
        &[PayloadField::new("id", "WidgetId")],
    )
    .with_callback("on_value_change"),
    EventInfo::new(
        "ShortcutChanged",
        "The user recorded or cleared a combination.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("combo", "Option<Shortcut>"),
        ],
    )
    .default_event()
    .with_callback("on_shortcut_change"),
];

/// A function that names what already uses a combination, if anything does.
type Conflicts = Box<dyn Fn(&Shortcut) -> Option<String>>;

/// Payload of the custom event posted when the user records or clears a [`ShortcutField`]'s
/// combination.  Receive it with [`ShortcutFieldCallbacks::on_shortcut_change`], or with
/// `Engine::on_custom::<ShortcutChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortcutChanged {
    /// The shortcut field.
    pub id: WidgetId,
    /// The combination recorded, or `None` if it was cleared.
    pub combo: Option<Shortcut>,
}

/// Registers shortcut field callbacks, which get the combination, on an [`Engine`].
pub trait ShortcutFieldCallbacks<S> {
    /// Registers a callback that runs each time the user records or clears a combination.
    ///
    /// # Arguments
    ///
    /// * `id` - The shortcut field.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the field's ID, and
    ///   the combination, `None` if it was cleared.
    fn on_shortcut_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, Option<Shortcut>) + 'static;
}

impl<S: 'static> ShortcutFieldCallbacks<S> for Engine<S> {
    /// See [`ShortcutFieldCallbacks::on_shortcut_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The shortcut field.
    /// * `callback` - The callback.
    fn on_shortcut_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, Option<Shortcut>) + 'static,
    {
        self.on_custom::<ShortcutChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.combo);
            }
        });
    }
}

/// A field that records the key combination pressed while it has the focus.  See the
/// [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod::action::StandardShortcut;
/// use pushrod_extra_widgets::shortcut_field::ShortcutField;
///
/// let save = StandardShortcut::Save.shortcut();
/// let field = ShortcutField::new().value(Some(save));
///
/// assert_eq!(field.get_value(), Some(save));
/// ```
pub struct ShortcutField {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The combination.
    value: Option<Shortcut>,
    /// Whether the next combination is being waited for.
    recording: bool,
    /// The modifiers held while recording.
    held: Modifiers,
    /// The combination just rejected, and what uses it.
    rejected: Option<(Shortcut, String)>,
    /// Names what uses a combination.
    conflicts: Option<Conflicts>,
}

impl fmt::Debug for ShortcutField {
    /// Writes the field's state, leaving out the conflicts closure.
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
        f.debug_struct("ShortcutField")
            .field("core", &self.core)
            .field("value", &self.value)
            .field("recording", &self.recording)
            .field("held", &self.held)
            .field("rejected", &self.rejected)
            .finish_non_exhaustive()
    }
}

impl Default for ShortcutField {
    /// The same as [`ShortcutField::new`].
    ///
    /// # Returns
    ///
    /// The new shortcut field.
    fn default() -> Self {
        Self::new()
    }
}

impl ShortcutField {
    /// Creates an empty field, 164 by 48 pixels at the upper left-hand corner of its parent, that
    /// accepts every combination.
    ///
    /// # Returns
    ///
    /// The new shortcut field.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), FIELD_SIZE);

        core.set_event_mask(
            EventMask::POINTER_BUTTONS | EventMask::KEYBOARD | EventMask::FOCUS | EventMask::ENGINE,
        );

        let mut field = Self {
            core,
            value: None,
            recording: false,
            held: Modifiers::empty(),
            rejected: None,
            conflicts: None,
        };
        let mut behavior = field.behavior();

        behavior.set(Behavior::FOCUSABLE, true);
        field.set_behavior(behavior);
        field.set_color(Color::RGBA(0, 0, 0, 0));
        field
    }

    /// Sets the combination to start with.
    ///
    /// # Arguments
    ///
    /// * `value` - The combination, or `None` for an empty field.
    ///
    /// # Returns
    ///
    /// The shortcut field, for chaining.
    #[must_use]
    pub fn value(mut self, value: Option<Shortcut>) -> Self {
        self.set_value(value);
        self
    }

    /// Rejects combinations already in use.  See [`ShortcutField::set_conflicts`].
    ///
    /// # Arguments
    ///
    /// * `conflicts` - Returns what uses a combination, or `None` if it is free.
    ///
    /// # Returns
    ///
    /// The shortcut field, for chaining.
    #[must_use]
    pub fn conflicts(mut self, conflicts: impl Fn(&Shortcut) -> Option<String> + 'static) -> Self {
        self.set_conflicts(conflicts);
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
    /// The shortcut field, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height, with the ring around the box and the line under it.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels; under 48 there is no room for the conflict line.
    ///
    /// # Returns
    ///
    /// The shortcut field, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Returns the combination.
    ///
    /// # Returns
    ///
    /// The combination, or `None` if the field is empty.
    pub fn get_value(&self) -> Option<Shortcut> {
        self.value
    }

    /// Sets the combination, without asking the conflicts closure.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `value` - The combination, or `None` to empty the field.
    pub fn set_value(&mut self, value: Option<Shortcut>) {
        self.value = value;
        self.rejected = None;
        self.set_invalidated(true);
    }

    /// Rejects combinations already in use.  The closure is asked about each combination the user
    /// records, other than the field's own value.  When it names a user, the field keeps its value
    /// and shows "Used by" and that name.
    ///
    /// # Arguments
    ///
    /// * `conflicts` - Returns what uses a combination, such as the other action's name, or `None`
    ///   if it is free.
    pub fn set_conflicts(&mut self, conflicts: impl Fn(&Shortcut) -> Option<String> + 'static) {
        self.conflicts = Some(Box::new(conflicts));
    }

    /// Returns the combination the conflicts closure just rejected, while the field shows it with
    /// "Used by" under it.  The shortcuts editor reads it to offer Reassign.
    ///
    /// # Returns
    ///
    /// The rejected combination, or `None` if there is none.
    pub(crate) fn rejected(&self) -> Option<Shortcut> {
        self.rejected.as_ref().map(|(combo, _)| *combo)
    }

    /// Starts or stops recording, forgetting the modifiers held and any rejected combination.
    fn set_recording(&mut self, recording: bool) {
        self.recording = recording;
        self.held = Modifiers::empty();
        self.rejected = None;
        self.set_invalidated(true);
    }

    /// Notes the modifiers now held, for the text shown while recording.
    fn hold(&mut self, modifiers: Modifiers) {
        let held = MODIFIER_NAMES
            .iter()
            .fold(Modifiers::empty(), |all, (flag, _)| {
                all | (modifiers & *flag)
            });

        if held != self.held {
            self.held = held;
            // The next keys are a new attempt.
            self.rejected = None;
            self.set_invalidated(true);
        }
    }

    /// Takes a value the user asked for, stops recording, and reports a change.
    fn choose(&mut self, value: Option<Shortcut>, ctx: &mut EventCtx) {
        self.set_recording(false);

        if value == self.value {
            return;
        }

        self.value = value;

        let id = self.get_id();

        ctx.emit(Event::ValueChanged { id });
        ctx.post(
            EventTarget::ApplicationOnly,
            ShortcutChanged { id, combo: value },
        );
    }

    /// Takes a combination the user pressed, unless something else uses it.
    fn record(&mut self, combo: Shortcut, ctx: &mut EventCtx) {
        let owner = self
            .conflicts
            .as_ref()
            .filter(|_| self.value != Some(combo))
            .and_then(|conflicts| conflicts(&combo));

        match owner {
            Some(owner) => {
                self.held = Modifiers::empty();
                self.rejected = Some((combo, owner));
                self.set_invalidated(true);
            }
            None => self.choose(Some(combo), ctx),
        }
    }

    /// Handles a key press.
    fn key(
        &mut self,
        key: Key,
        modifiers: Modifiers,
        repeat: bool,
        ctx: &mut EventCtx,
    ) -> Propagation {
        let modifiers = modifiers.difference(Modifiers::CAPS_LOCK);
        let plain = modifiers.is_empty();

        if !self.recording {
            match key {
                Key::Return | Key::KpEnter | Key::Char(' ') if plain && !repeat => {
                    self.set_recording(true);
                }
                Key::Backspace if plain && !repeat => self.choose(None, ctx),
                _ => return Propagation::Continue,
            }

            return Propagation::Stop;
        }

        match key {
            // The modifier keys themselves, and keys with no name to show.
            Key::Other(_) => self.hold(modifiers),
            Key::Tab if (modifiers - Modifiers::SHIFT).is_empty() => return Propagation::Continue,
            _ if repeat => {}
            Key::Escape if plain => self.set_recording(false),
            Key::Backspace if plain => self.choose(None, ctx),
            _ => self.record(Shortcut::new(key, modifiers), ctx),
        }

        Propagation::Stop
    }

    /// Returns the text in the box, and whether it is the prompt.
    fn shown(&self) -> (String, bool) {
        if let Some((combo, _)) = &self.rejected {
            (shortcut_label(combo), false)
        } else if !self.recording {
            (
                self.value.as_ref().map(shortcut_label).unwrap_or_default(),
                false,
            )
        } else if self.held.is_empty() {
            (PROMPT.to_string(), true)
        } else {
            (
                shortcut_label(&Shortcut::new(Key::Char('…'), self.held)),
                false,
            )
        }
    }

    /// Returns the line under the box, if there is one.
    fn message(&self) -> Option<String> {
        self.rejected
            .as_ref()
            .map(|(_, owner)| format!("Used by {owner}"))
    }

    /// Returns the box, inside the room for its ring.
    fn box_bounds(&self) -> Rect {
        let bounds = self.get_size();

        Rect::new(
            RING as i32,
            RING as i32,
            bounds.w.saturating_sub(2 * RING),
            bounds.h.min(ROW_HEIGHT).saturating_sub(2 * RING),
        )
    }
}

/// Reads a combination written as [`shortcut_label`] writes it, such as `Ctrl+Shift+S`.
fn parse(text: &str) -> Option<Shortcut> {
    let mut modifiers = Modifiers::empty();
    let mut rest = text;

    while let Some((flag, after)) = MODIFIER_NAMES
        .iter()
        .find_map(|(flag, name)| Some((*flag, rest.strip_prefix(name)?)))
    {
        modifiers |= flag;
        rest = after;
    }

    let mut chars = rest.chars();
    let key = match (chars.next()?, chars.next()) {
        (only, None) => Key::Char(only),
        _ => NAMED_KEYS
            .into_iter()
            .chain((1..=12).map(Key::F))
            .find(|&key| shortcut_label(&Shortcut::new(key, Modifiers::empty())) == rest)?,
    };

    Some(Shortcut::new(key, modifiers))
}

impl Widget for ShortcutField {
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

    /// Enables or disables the field; disabling it stops recording.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `true` to enable it, `false` to disable it.
    fn set_enabled(&mut self, enabled: bool) {
        let mut state = self.state();

        state.set(VisualState::DISABLED, !enabled);

        if !enabled {
            self.set_recording(false);
        }

        self.set_state(state);
    }

    /// Takes shortcut presses while recording.
    ///
    /// # Returns
    ///
    /// `true` while recording.
    fn captures_shortcuts(&self) -> bool {
        self.recording
    }

    /// Lists the core properties and `value`, written such as `Ctrl+Shift+S`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text(
            "value",
            self.value.as_ref().map(shortcut_label).unwrap_or_default(),
        ));
        list
    }

    /// Sets a property by name; `value`, or else a core property.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value; for `value`, text such as `Ctrl+Shift+S`, empty for none.
    ///
    /// # Returns
    ///
    /// `true` if the value changed.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`] if there is no such property, the value is the wrong kind, or
    /// the text is not a combination.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        if name != "value" {
            return set_core_property(self, name, value);
        }

        let text = expect_text(name, value)?;
        let combo = if text.is_empty() {
            None
        } else {
            Some(parse(text).ok_or_else(|| {
                Error::property(name, "must be a key combination such as Ctrl+Shift+S")
            })?)
        };

        track(self, |w| w.set_value(combo))
    }

    /// Describes the field to a screen reader.
    ///
    /// # Returns
    ///
    /// A button whose value is the text in the box, described by the conflict line if it shows.
    fn accessibility(&self) -> AccessInfo {
        let mut info = AccessInfo::of(self, Role::Button)
            .with_value(self.shown().0)
            .with_actions(AccessActions::FOCUS | AccessActions::CLICK);

        if let Some(message) = self.message() {
            info.description = message;
        }

        info
    }

    /// Returns where the focus outline goes: inside the box, once a combination is recorded or
    /// cancelled.  While recording the field draws its own solid ring instead.
    ///
    /// # Returns
    ///
    /// The rectangle, or `None` while recording.
    fn focus_rect(&self) -> Option<Rect> {
        let area = self.box_bounds();

        (!self.recording).then(|| {
            Rect::new(
                area.x + RING as i32,
                area.y + RING as i32,
                area.w.saturating_sub(2 * RING),
                area.h.saturating_sub(2 * RING),
            )
        })
    }

    /// The box is never drawn inverted, so the focus outline stays black.
    ///
    /// # Returns
    ///
    /// Always `false`.
    fn focus_on_dark(&self) -> bool {
        false
    }

    /// Draws the box, the ring while recording, the text, and the conflict line.  Colors set with
    /// [`Widget::set_style`] override the fill of the box (`background`), the text
    /// (`foreground`), and the outlines (`border_color`).
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the field.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let style = self.style();
        let ink = style.border_color.unwrap_or(Color::BLACK);
        let font = style
            .font
            .as_ref()
            .map_or_else(Font::default, |style| style.font.clone());
        let justify = if self.is_rtl() {
            TextJustify::Right
        } else {
            TextJustify::Left
        };

        if self.get_color().a == 0 {
            p.erase_rect(Rect::new(0, 0, bounds.w, bounds.h));
        } else {
            paint::fill(p, self.get_color());
        }

        let area = self.box_bounds();

        p.fill_rect(area, style.background.unwrap_or(Color::WHITE));
        paint::border_rect(p, area, ink, style.border_width.unwrap_or(1));

        if self.recording {
            p.rect(Rect::new(0, 0, bounds.w, area.h + 2 * RING), ink);
        }

        let (text, prompt) = self.shown();
        let color = if prompt {
            FAINT
        } else {
            style.foreground.unwrap_or(Color::BLACK)
        };
        let inside = Rect::new(
            area.x + PADDING as i32,
            area.y,
            area.w.saturating_sub(2 * PADDING),
            area.h,
        );

        paint::text(
            p,
            inside,
            &TextStyle::new(font.clone(), color, justify),
            color,
            &text,
            Truncate::End,
        );

        if let Some(message) = self.message()
            && bounds.h >= MESSAGE_TOP + MESSAGE_HEIGHT
        {
            let color = style.foreground.unwrap_or(DARK);

            paint::text(
                p,
                Rect::new(area.x, MESSAGE_TOP as i32, area.w, MESSAGE_HEIGHT),
                &TextStyle::new(font.with_size(MESSAGE_SIZE), color, justify),
                color,
                &message,
                Truncate::End,
            );
        }
    }

    /// Starts recording on a click or the focus, stops it when the focus leaves, and records keys.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Emits and posts the events.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for a left click and the keys the field takes.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if !self.is_enabled() {
            return Propagation::Continue;
        }

        match event {
            Event::FocusGained { id } if *id == self.get_id() => self.set_recording(true),
            Event::FocusLost { id } if *id == self.get_id() => self.set_recording(false),
            Event::PointerPressed {
                button: MouseButton::Left,
                ..
            } => {
                if !self.recording {
                    self.set_recording(true);
                }

                return Propagation::Stop;
            }
            // A screen reader's click.
            Event::Engine(EngineEvent::AccessActionPerformed { id, .. })
                if *id == self.get_id() && !self.recording =>
            {
                self.set_recording(true);
            }
            Event::KeyPressed {
                key,
                modifiers,
                repeat,
                ..
            } if ctx.phase() == EventPhase::Target => {
                return self.key(*key, *modifiers, *repeat, ctx);
            }
            // Letting go of a rejected combination leaves its message up.
            Event::KeyReleased { modifiers, .. } if self.recording && self.rejected.is_none() => {
                self.hold(*modifiers);
            }
            _ => {}
        }

        Propagation::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_label_reads_back_as_its_combination() {
        let every = Modifiers::CTRL | Modifiers::ALT | Modifiers::SHIFT | Modifiers::GUI;
        let keys = NAMED_KEYS
            .into_iter()
            .filter(|&key| key != Key::KpEnter)
            .chain((1..=12).map(Key::F))
            .chain([Key::Char('s'), Key::Char('+'), Key::Char('.')]);

        for key in keys {
            for modifiers in [Modifiers::empty(), every] {
                let combo = Shortcut::new(key, modifiers);

                assert_eq!(parse(&shortcut_label(&combo)), Some(combo));
            }
        }
    }

    #[test]
    fn text_that_is_no_combination_is_not_read() {
        for text in ["", "Ctrl+", "Hyper+S", "F13", "Sss"] {
            assert_eq!(parse(text), None, "{text:?}");
        }
    }
}
