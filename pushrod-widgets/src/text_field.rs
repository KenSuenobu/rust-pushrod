// TextField Widget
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

//! # TextField
//!
//! A single line of editable text, with a caret, a selection, the clipboard, an optional input
//! mask or validator, and accessory buttons inside the edit area.
//!
//! * **Typing and editing:** typed text goes in at the caret, replacing the selection.
//!   Backspace and Delete remove a character or the selection.
//! * **Characters are clusters:** the caret stops only between user-perceived characters
//!   (extended grapheme clusters, see `pushrod::text::boundaries`), so an accented letter written
//!   with a combining mark, a ZWJ emoji, a flag or a Hangul syllable written as jamo is one
//!   character: Left, Right, Shift selections and clicks step over it whole, and Backspace and
//!   Delete remove it whole.  [`TextField::backspace_by`] makes Backspace remove one code point
//!   instead.  Word movement follows the Unicode word boundaries, and
//!   [`TextField::max_length`] and the bullets of a password count clusters.
//! * **Key bindings:** the editing keys are looked up in [`KeyBindings`], not matched here: the
//!   application's (`Engine::set_key_bindings`, [`KeyBindings::platform`] by default) unless the
//!   field has its own ([`TextField::key_bindings`]), with single keys changed for this field
//!   only by [`TextField::bind_key`] and [`TextField::unbind_key`].  On Windows and Linux Ctrl
//!   moves and deletes by word and Ctrl+A, C, X and V select all, copy, cut and paste (also
//!   Ctrl+Insert, Shift+Delete and Shift+Insert); on macOS Option moves and deletes by word, Cmd
//!   goes to the line ends and runs the clipboard keys, and Ctrl+A, Ctrl+E and Ctrl+K are the
//!   Emacs keys.  See `pushrod::text::key_bindings` for the whole table.  A key held with both
//!   Ctrl and Alt (AltGr) on Windows and Linux is never a command, so its character is typed.
//!   Undo and Redo go to the engine's one undo stack (`EventCtx::request_undo`).
//! * **Caret and selection:** the arrow keys, Home and End move the caret; with Shift they
//!   extend the selection.  Clicking places the caret, dragging selects, a double click selects
//!   a word, a triple click selects all.  The caret blinks while the field has the focus.
//! * **Input methods (IME):** the composition text is drawn underlined at the caret and stays
//!   out of [`TextField::text`] (and sends no `TextChanged`) until it is committed; a password
//!   field never shows it.  The caret is reported through
//!   [`Widget::text_input_rect`], so the platform's
//!   candidate window follows it.  A password field reports a password
//!   [`Widget::text_input_purpose`], so the engine sends no caret and the backend turns the input
//!   method off where it can; [`TextField::masked_input_method`] keeps it on.  See the guide
//!   *Text Input and IME*.
//! * **Clipboard:** the Select All, Copy, Cut and Paste commands of the key bindings.  A
//!   password field neither copies nor cuts, unless
//!   [`TextField::masked_copy`] allows it.  The clipboard is read only when the
//!   user pastes: the field asks with `EventCtx::request_paste` and inserts the
//!   [`Event::PasteText`] the engine answers with, through [`TextField::insert_text`].
//! * **Primary selection:** on X11 and Wayland a finished selection (mouse release after a drag,
//!   a double or triple click, a Shift+key selection, Select All) is offered as the primary
//!   selection, never on every drag move, and a middle click moves the caret and pastes it
//!   as one edit.  A password field offers nothing unless [`TextField::masked_copy`] allows it.
//!   [`Engine::set_primary_selection`](pushrod::engine::Engine::set_primary_selection) turns it off.
//! * **Masked passwords:** while the characters are hidden, the text is one unit: the word keys
//!   go to the start or end, word deletion removes everything on that side of the caret, and a
//!   double click selects all, so none of them shows where the secret has spaces or symbols.
//!   [`TextField::masked_word_stops`] restores the word stops, and revealing the password does too
//!   for as long as it is shown.  A [`Mask`] template's literals are still stepped over while
//!   typing: the application defines the template, not the secret.
//! * **Paste is one edit:** a paste, and an input method commit of more than one character, go
//!   through [`TextField::insert_text`].  Line breaks follow [`PasteLineBreaks`] (a space by
//!   default), tabs become spaces and other control characters are dropped; the result is judged
//!   as a whole by the mask, validator and maximum length ([`PasteOverflow`]), and lands as one
//!   `TextChanged` and one undo step, or not at all.
//! * **Restricting input:** a [`Mask`] (`"99/99/9999"`) or a [`Validator`] refuses any edit that
//!   would make the text [`Validity::Invalid`]; the edit simply does not happen.
//!   [`IntegerField`] and [`NumberField`] build fields that accept numbers within a range.
//!   `set_text` is for the application and skips these rules.
//! * **Numbers follow the locale:** a numeric field accepts and shows numbers with the current
//!   [`Locale`](pushrod::locale::Locale)'s separators (`1,234.56` in `en-US`, `1.234,56` in
//!   `de-DE`, `1 234,56` in `fr-FR`).  [`TextField::set_number`] shows a number,
//!   [`TextField::value_f64`] reads it back, and a locale change writes the number again for the
//!   new locale; the value never changes.
//! * **Accessories:** a glyph button at the leading and/or trailing edge, *inside* the edit
//!   area; the text never runs underneath one.  See [`Accessory`].
//! * **Caps Lock warning:** while a password field has the focus and Caps Lock is on, an
//!   indicator (an up-pointing triangle over a short bar) is drawn inside the trailing edge,
//!   before any accessory; the text never runs underneath it, and the accessibility description
//!   gains "Caps Lock is on" (translated; see [`strings`]).  See [`TextField::caps_lock_warning`].
//! * **Label:** `with_label("Name:")` draws a label to the left of the edit area.
//! * **Focus:** a solid one-pixel ring two pixels outside the edit area.  The edit area is inset
//!   by two pixels on every side to make room for it, so a field needs to be at least 26 pixels
//!   high for the default font.
//!
//! It emits `TextChanged { id }` after every edit (not after `set_text`; once for a whole paste),
//! and
//! `EditingFinished { id }` on Return and when the field loses the focus.  Return is not
//! consumed, so a default button still sees it.  A clickable accessory emits
//! `AccessoryClicked { id, which }`.

use crate::choice_button::fit;
use crate::menu::{Menu, MenuItem, command_label};
use crate::skin::{self, Skin, SkinPart};
use crate::strings;
use crate::theme::theme;
use pushrod::accessibility::{AccessActions, AccessInfo, Role, TextSelection};
use pushrod::action::Shortcut;
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::error::{Error, Result};
use pushrod::event::{AccessorySide, Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton, TextInputPurpose};
use pushrod::layout::SizeHint;
use pushrod::layout::direction::mirror;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::pointer::PointerShape;
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_color, expect_text, set_core_property, track,
};
use pushrod::registry::PropertyValue;
use pushrod::text::boundaries;
use pushrod::text::{BackspaceUnit, EditCommand, KeyBindings};
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, VisualState, Widget, WidgetCore, WidgetId};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::Duration;

pub mod glyphs;
pub mod paste;
pub mod validate;

pub use paste::{PasteLineBreaks, PasteOverflow};
use validate::{IntegerValidator, Mask, NumberValidator, Validator, Validity};

/// The space between the border and the text or an accessory, in pixels.
const PADDING: u32 = 3;

/// How far the focus ring is outside the edit area, in pixels.  The edit area is inset by this
/// much so the ring fits inside the field.
const RING: u32 = 2;

/// The space between the label and the focus ring, in pixels.
const LABEL_GAP: u32 = 6;

/// How long the caret stays on, then off, in milliseconds.
const BLINK_MS: u64 = 500;

/// The width of the Caps Lock indicator, in pixels.
const CAPS_WIDTH: u32 = 14;

/// The height of the Caps Lock indicator, in pixels.
const CAPS_HEIGHT: u32 = 16;

/// The space between the Caps Lock indicator and the right side of the edit area when there is no
/// trailing accessory, in pixels.
const CAPS_INSET: u32 = 6;

/// The room under the edit box for a validation message, in pixels.
const MESSAGE_ROOM: u32 = 16;

/// How much smaller than the field's font the validation message is, in points.
const MESSAGE_SHRINK: u16 = 3;

/// The longest text, in `char`s, whose every prefix is measured.  Longer text adds up the widths
/// of its characters (clusters) and draws only the part in view, so a long text (such as a whole
/// log pasted in) paints in time proportional to its length instead of its length squared.
const EXACT_WIDTHS: usize = 256;

/// The `key_bindings` property value for a field that uses the application's bindings.
/// The name of the context menu part.
pub const MENU_PART: &str = "menu";

/// The context menu's rows, top to bottom: the label and the command the row runs; `None` is the
/// separator.
const MENU_COMMANDS: [(&str, Option<EditCommand>); 6] = [
    ("Cut", Some(EditCommand::Cut)),
    ("Copy", Some(EditCommand::Copy)),
    ("Paste", Some(EditCommand::Paste)),
    ("Delete", Some(EditCommand::DeleteForward)),
    ("", None),
    ("Select All", Some(EditCommand::SelectAll)),
];

const KEY_BINDINGS_APPLICATION: &str = "application";

/// The `key_bindings` property value for a field with [`KeyBindings::pc`].
const KEY_BINDINGS_PC: &str = "pc";

/// The `key_bindings` property value for a field with [`KeyBindings::mac`].
const KEY_BINDINGS_MAC: &str = "mac";

/// The `key_bindings` property value for a field with other bindings of its own.
const KEY_BINDINGS_CUSTOM: &str = "custom";

/// The bullet drawn for each character (cluster) of a password.
const BULLET: char = '\u{2022}';

/// The stand-in for [`BULLET`] when the font has no bullet, and the character a screen reader
/// is given for each character (cluster) of a password.
const MASK_CHAR: char = '*';

/// A button drawn inside the edit area of a [`TextField`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Accessory {
    /// A cross, shown only while the field has text.  Clicking it clears the text and emits
    /// `TextChanged`.
    Clear,
    /// A magnifier.  Clicking it emits `AccessoryClicked`; ignore that event to leave it
    /// decorative.
    Search,
    /// An eye.  Clicking it shows or hides a password field's characters.
    RevealPassword,
    /// A button showing this character.  Clicking it emits `AccessoryClicked`.
    Custom(char),
}

/// Whether a password field keeps the platform's input method.  Set it with
/// [`TextField::masked_input_method`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum MaskedInputMethod {
    /// The input method is off while the password field has the focus: keys type Latin letters
    /// directly, no candidate window opens, and on macOS secure event input is on while the
    /// password is hidden (the default).
    #[default]
    Off,
    /// The input method stays on, for passwords that need one.  The field still hides the
    /// composition, but the platform's candidate window opens beside the caret as in a normal
    /// field, and secure event input stays off.
    On,
}

impl MaskedInputMethod {
    /// Returns the setting's name, as the `masked_input_method` property holds it.
    ///
    /// # Returns
    ///
    /// `"off"` or `"on"`.
    pub fn name(self) -> &'static str {
        match self {
            MaskedInputMethod::Off => "off",
            MaskedInputMethod::On => "on",
        }
    }

    /// Finds the setting with a name.
    ///
    /// # Arguments
    ///
    /// * `name` - `"off"` or `"on"`.
    ///
    /// # Returns
    ///
    /// The setting, or `None` for any other name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "off" => Some(MaskedInputMethod::Off),
            "on" => Some(MaskedInputMethod::On),
            _ => None,
        }
    }
}

/// Where the parts of a field are, in the field's own coordinates.
#[derive(Debug, Clone, Copy, Default)]
struct Layout {
    edit: Rect,
    leading: Rect,
    trailing: Rect,
    /// Where the Caps Lock indicator goes; `None` while it is not showing.
    caps: Option<Rect>,
    text: Rect,
}

/// What the last paint measured, for placing the caret from a pointer position.
#[derive(Debug, Default)]
struct Metrics {
    label_width: u32,
    /// How far the text was moved right so a right-to-left field's short text ends at the
    /// right edge; `0` left to right.
    shift: i32,
    widths: Vec<u32>,
    line_height: u32,
    /// The caret as drawn at the last paint, in the field's own coordinates.
    caret: Option<Rect>,
}

/// The input method's composition (pre-edit) text: shown at the caret, underlined, but not part of
/// the field's text until it is committed.
#[derive(Debug, Clone, PartialEq)]
struct Preedit {
    /// The composition text.
    chars: Vec<char>,
    /// The input method's cursor inside the composition, in characters.
    cursor: usize,
    /// How many characters the input method has selected from the cursor (zero for none).
    selected: usize,
}

/// A single-line text entry.  See the [module documentation](self) for its behavior.
///
/// # Examples
///
/// ```rust
/// use pushrod_widgets::text_field::TextField;
///
/// let name = TextField::new().at(20, 20).size(240, 26).with_label("Name:").placeholder("Your name");
///
/// assert_eq!(name.text(), "");
/// ```
#[derive(Debug)]
pub struct TextField {
    /// The skin of the theme the widget was built under; see [`crate::skin`].
    skin: Skin,
    core: WidgetCore,
    style: TextStyle,
    chars: Vec<char>,
    caret: usize,
    anchor: usize,
    max_length: Option<usize>,
    /// What Backspace removes without a selection.
    backspace_by: BackspaceUnit,
    placeholder: String,
    label: Option<String>,
    password: bool,
    revealed: bool,
    masked_input_method: MaskedInputMethod,
    masked_word_stops: bool,
    masked_copy: bool,
    mask: Option<Mask>,
    validator: Option<Box<dyn Validator>>,
    /// Whether a calculation typed into a numeric field is worked out when editing finishes.
    accepts_expressions: bool,
    /// Whether the field shows the message for a calculation it could not use.
    expression_error: bool,
    leading: Option<Accessory>,
    trailing: Option<Accessory>,
    focused: bool,
    caret_on: bool,
    blink: Duration,
    dragging: bool,
    scroll: Cell<i32>,
    metrics: RefCell<Metrics>,
    preedit: Option<Preedit>,
    paste_line_breaks: PasteLineBreaks,
    paste_overflow: PasteOverflow,
    /// Whether Caps Lock was on at the last event.
    caps_lock: bool,
    /// The application's choice for the Caps Lock warning; `None` follows `password`.
    caps_lock_warning: Option<bool>,
    /// The field's own key bindings; `None` uses the application's.
    key_bindings: Option<KeyBindings>,
    /// Key presses changed for this field only: a command, or `None` for no command.
    key_overrides: Vec<(Shortcut, Option<EditCommand>)>,
    /// The validation error shown under the edit box, if any.
    validation_message: Option<String>,
    /// The field's height without the message, while the message is shown.
    field_height: Option<u32>,
    /// The color of the error outline and message.
    error_color: Color,
    /// Whether a context menu opens (see [`TextField::context_menu`]).
    context_menu: bool,
    /// The field's parts: the context menu.
    parts: PartList,
    /// Where a context menu was asked for, in window coordinates, until it is opened.
    menu_request: Option<Point>,
    /// Whether the context menu was open at the last sync, so its choice is not missed.
    menu_watched: bool,
}

impl Widget for TextField {
    /// Returns the field's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the field's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// No generic outline: [`paint`](Widget::paint) draws the field's own focus ring.
    ///
    /// # Returns
    ///
    /// Always `None`.
    fn focus_rect(&self) -> Option<Rect> {
        None
    }

    /// Returns `true`: the engine asks the system for text input while the field has the focus.
    ///
    /// # Returns
    ///
    /// `true`.
    fn accepts_text_input(&self) -> bool {
        true
    }

    /// Shows the arrow over a shown accessory (such as the clear button) and the I-beam
    /// everywhere else.  A `cursor` property set on the field is ignored here, since every point
    /// has a shape of its own.
    ///
    /// # Arguments
    ///
    /// * `point` - The pointer position, in the field's own coordinates.
    ///
    /// # Returns
    ///
    /// [`PointerShape::Arrow`] or [`PointerShape::Text`].
    fn pointer_shape(&self, point: Point) -> Option<PointerShape> {
        let layout = self.current_layout();
        let over_accessory = [
            (self.leading, layout.leading),
            (self.trailing, layout.trailing),
        ]
        .into_iter()
        .any(|(accessory, area)| {
            accessory.is_some_and(|a| self.is_shown(a)) && area.contains(point.x, point.y)
        });

        Some(if over_accessory {
            PointerShape::Arrow
        } else {
            PointerShape::Text
        })
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("text", self.text()));
        list.push(Property::text(
            "paste_line_breaks",
            self.paste_line_breaks.name(),
        ));
        list.push(Property::text("paste_overflow", self.paste_overflow.name()));
        list.push(Property::text("backspace_by", self.backspace_by.name()));
        list.push(Property::text(
            "masked_input_method",
            self.masked_input_method.name(),
        ));
        list.push(Property::bool("masked_word_stops", self.masked_word_stops));
        list.push(Property::bool("masked_copy", self.masked_copy));
        list.push(Property::bool(
            "caps_lock_warning",
            self.warns_of_caps_lock(),
        ));
        list.push(Property::text("key_bindings", self.key_bindings_name()));
        list.push(Property::color("error_color", self.error_color));
        list.push(Property::bool("context_menu", self.context_menu));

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
    /// Returns [`Error::Property`] if there is no such
    /// property, it is read only, or the value is the wrong kind or out of range.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "text" => {
                let t = expect_text(name, value)?.to_string();

                track(self, |w| w.set_text(&t))
            }
            "paste_line_breaks" => {
                let setting =
                    PasteLineBreaks::from_name(expect_text(name, value)?).ok_or_else(|| {
                        Error::property(name, "expected space, first_line, or remove")
                    })?;

                track(self, |w| w.paste_line_breaks = setting)
            }
            "paste_overflow" => {
                let setting = PasteOverflow::from_name(expect_text(name, value)?)
                    .ok_or_else(|| Error::property(name, "expected truncate or reject"))?;

                track(self, |w| w.paste_overflow = setting)
            }
            "backspace_by" => {
                let setting = BackspaceUnit::from_name(expect_text(name, value)?)
                    .ok_or_else(|| Error::property(name, "expected cluster or code_point"))?;

                track(self, |w| w.backspace_by = setting)
            }
            "masked_input_method" => {
                let setting = MaskedInputMethod::from_name(expect_text(name, value)?)
                    .ok_or_else(|| Error::property(name, "expected \"off\" or \"on\""))?;

                track(self, |w| w.set_masked_input_method(setting))
            }
            "masked_word_stops" => {
                let b = expect_bool(name, value)?;

                track(self, |w| w.masked_word_stops = b)
            }
            "masked_copy" => {
                let b = expect_bool(name, value)?;

                track(self, |w| w.masked_copy = b)
            }
            "caps_lock_warning" => {
                let on = expect_bool(name, value)?;

                track(self, |w| w.set_caps_lock_warning(on))
            }
            "key_bindings" => {
                let bindings = match expect_text(name, value)? {
                    KEY_BINDINGS_APPLICATION => None,
                    KEY_BINDINGS_PC => Some(KeyBindings::pc()),
                    KEY_BINDINGS_MAC => Some(KeyBindings::mac()),
                    _ => {
                        return Err(Error::property(
                            name,
                            "expected \"application\", \"pc\" or \"mac\"",
                        ));
                    }
                };

                track(self, |w| w.set_key_bindings(bindings))
            }
            "error_color" => {
                let color = expect_color(name, value)?;

                track(self, |w| w.error_color = color)
            }
            "context_menu" => {
                let on = expect_bool(name, value)?;

                track(self, |w| w.context_menu = on)
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Writes a numeric field's number again with the new locale's separators, keeping its
    /// value: `1,234.56` becomes `1.234,56` when the locale changes from `en-US` to `de-DE`.
    /// Other fields keep their text.  Emits nothing.
    ///
    /// # Arguments
    ///
    /// * `old` - The locale the text was written for.
    fn locale_changed(&mut self, old: &pushrod::locale::Locale) {
        let text = self.text();
        let rewritten = self
            .validator
            .as_ref()
            .and_then(|validator| validator.rewrite(&text, old, &pushrod::locale::current()));

        if let Some(rewritten) = rewritten
            && rewritten != text
        {
            self.set_text(&rewritten);
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// The widget's role, name, value, state, and actions.  While the Caps Lock indicator shows,
    /// the description ends with "Caps Lock is on" in the current locale's language.
    fn accessibility(&self) -> AccessInfo {
        let name = self
            .label
            .as_deref()
            .filter(|l| !l.is_empty())
            .unwrap_or(&self.placeholder);
        let (role, value) = if self.is_masked() {
            // Never expose a password: only how many characters (clusters) there are, as drawn.
            (
                Role::PasswordInput,
                MASK_CHAR
                    .to_string()
                    .repeat(boundaries::cluster_count(&self.chars)),
            )
        } else if self.password {
            (Role::PasswordInput, self.text())
        } else {
            (Role::TextInput, self.text())
        };

        let mut info = AccessInfo::of(self, role);

        if self.shows_caps_indicator() {
            if !info.description.is_empty() {
                info.description.push_str(". ");
            }

            info.description
                .push_str(&strings::text(strings::CAPS_LOCK_ON));
        }

        if let Some(message) = &self.validation_message {
            if !info.description.is_empty() {
                info.description.push_str(". ");
            }

            info.description.push_str(message);
        }

        info.with_name(name)
            .with_value(value)
            .with_selection(TextSelection {
                anchor: self.shown_index(self.anchor),
                caret: self.shown_index(self.caret),
            })
            .with_actions(AccessActions::FOCUS | AccessActions::CLICK | AccessActions::SET_TEXT)
    }

    /// Draws the label, the edit area with its border (one pixel, or the style's
    /// `border_width`; two in high contrast) (and, while focused, the ring
    /// around it), the accessories, the Caps Lock indicator when it shows, and the text (or the
    /// placeholder) clipped to the room between them.  The selection is drawn inverted and the caret as a one-pixel line.
    ///
    /// Colors set with [`Widget::set_style`] override the background (`background`), the border
    /// and accessories (`border_color`), and the text (`foreground`).
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the field.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let style = self.style();
        let ink = style.border_color.unwrap_or(theme().border);
        let text_color = style.foreground.unwrap_or(self.style.font_color);
        let font = style.font.as_ref().unwrap_or(&self.style);

        let background = self.get_color();

        // With no background of its own the field shows its parent around the edit area, in
        // the gap between the border and the focus ring too.
        if background.a == 0 {
            p.erase_rect(Rect::new(0, 0, bounds.w, bounds.h));
        } else {
            paint::fill(p, background);
        }

        // The label.
        let label_width = match &self.label {
            Some(label) => p.text_width(font, label) + LABEL_GAP,
            None => 0,
        }
        .min(bounds.w);

        if let Some(label) = &self.label {
            let area = Rect::new(0, 0, label_width.saturating_sub(LABEL_GAP), bounds.h);

            paint::text(
                p,
                // Right to left, the label is at the right, before the edit area.
                if self.is_rtl() {
                    mirror(area, bounds.w)
                } else {
                    area
                },
                font,
                text_color,
                label,
                Truncate::End,
            );
        }

        let layout = self.layout(label_width);

        // A skin's picture replaces the fill and the border of the edit box.
        let skinned = skin::paint_part(
            p,
            self,
            &self.skin,
            SkinPart::TextField,
            self.state(),
            layout.edit,
        );

        if !skinned {
            p.fill_rect(layout.edit, style.background.unwrap_or(theme().background));
        }

        if let Some(message) = &self.validation_message {
            // A two-pixel outline in the error color, and the message under the edit box.
            let inner = Rect::new(
                layout.edit.x + 1,
                layout.edit.y + 1,
                layout.edit.w.saturating_sub(2),
                layout.edit.h.saturating_sub(2),
            );
            let small = font
                .font
                .with_size(font.font.size().saturating_sub(MESSAGE_SHRINK).max(1));
            let small = TextStyle::new(small, self.error_color, TextJustify::Left);
            let below = layout.edit.y + layout.edit.h as i32 + RING as i32;

            p.rect(layout.edit, self.error_color);
            p.rect(inner, self.error_color);
            paint::text(
                p,
                Rect::new(
                    layout.edit.x,
                    below,
                    layout.edit.w,
                    (bounds.h as i32 - below).max(0) as u32,
                ),
                &small,
                self.error_color,
                message,
                Truncate::End,
            );
        } else if !skinned {
            paint::border_rect(
                p,
                layout.edit,
                ink,
                style.border_width.unwrap_or(theme().border_width),
            );
        }

        if self.state().contains(VisualState::FOCUSED) {
            let ring = Rect::new(
                layout.edit.x - RING as i32,
                layout.edit.y - RING as i32,
                layout.edit.w + 2 * RING,
                layout.edit.h + 2 * RING,
            );

            p.rect(ring, ink);
        }

        // Measure the shown text once; the caret, the selection and the mouse all use it.
        let mask = if p.has_glyph(font, BULLET) {
            BULLET
        } else {
            MASK_CHAR
        };
        let mut shown = self.shown(mask);
        let preedit = self.active_preedit().cloned();
        let (from, to) = self.selection();
        let (from, to) = (self.shown_index(from), self.shown_index(to));
        let insert_at = from;

        // The composition is drawn inline at the selection start, ahead of the text after it.
        if let Some(preedit) = &preedit {
            shown.splice(insert_at..insert_at, preedit.chars.iter().copied());
        }

        let widths = prefix_widths(p, font, &shown);
        let line_height = p.line_height(font);
        let total = widths.last().copied().unwrap_or(0) as i32;
        let room = layout.text.w as i32;

        // Keep the caret in view.
        let caret_index = match &preedit {
            Some(preedit) => insert_at + preedit.cursor.min(preedit.chars.len()),
            None => self.shown_index(self.caret).min(shown.len()),
        };
        let caret_x = widths[caret_index] as i32;
        let mut scroll = self.scroll.get();

        if caret_x - scroll > room {
            scroll = caret_x - room;
        }

        if caret_x < scroll {
            scroll = caret_x;
        }

        scroll = scroll.clamp(0, (total - room).max(0));
        self.scroll.set(scroll);

        // Right to left, text shorter than the field ends at its right edge.
        let shift = if self.is_rtl() {
            (room - total).max(0)
        } else {
            0
        };

        // The text, clipped so it never runs under an accessory.
        let origin = layout.text.x - scroll + shift;
        let line_y = layout.edit.y + (layout.edit.h as i32 - line_height as i32) / 2;

        p.clip(Some(layout.text));

        if shown.is_empty() {
            if !self.placeholder.is_empty() {
                paint::text(
                    p,
                    layout.text,
                    font,
                    theme().placeholder,
                    &self.placeholder,
                    Truncate::End,
                );
            }
        } else {
            // Short text is drawn whole; long text only from the cluster before the left edge to
            // the one after the right edge.
            let (first, last) = if shown.len() > EXACT_WIDTHS {
                visible_span(&shown, &widths, scroll - shift, room)
            } else {
                (0, shown.len())
            };
            let line = Rect::new(
                origin + widths[first] as i32,
                layout.text.y,
                widths[last] - widths[first] + 2,
                layout.text.h,
            );

            paint::text(
                p,
                line,
                font,
                text_color,
                &shown[first..last].iter().collect::<String>(),
                Truncate::None,
            );

            if let Some(preedit) = &preedit {
                // Underline the composition; the input method's selection gets a thicker line.
                let end = insert_at + preedit.chars.len();
                let y = line_y + line_height as i32 - 1;

                p.line(
                    point(origin + widths[insert_at] as i32, y),
                    point(origin + widths[end] as i32, y),
                    ink,
                );

                if preedit.selected > 0 {
                    let first = insert_at + preedit.cursor.min(preedit.chars.len());
                    let last = (first + preedit.selected).min(end);

                    p.fill_rect(
                        Rect::new(
                            origin + widths[first] as i32,
                            y - 1,
                            widths[last] - widths[first],
                            2,
                        ),
                        ink,
                    );
                }
            } else if from.max(first) < to.min(last) {
                let (from, to) = (from.max(first), to.min(last));
                let left = origin + widths[from] as i32;
                let width = widths[to] - widths[from];
                let chosen: String = shown[from..to].iter().collect();

                p.fill_rect(Rect::new(left, line_y, width, line_height), ink);
                paint::text(
                    p,
                    Rect::new(left, layout.text.y, width + 2, layout.text.h),
                    font,
                    Color::WHITE,
                    &chosen,
                    Truncate::None,
                );
            }
        }

        let caret_rect = Rect::new(origin + caret_x, line_y, 1, line_height);

        if self.focused && self.caret_on && (self.anchor == self.caret || preedit.is_some()) {
            p.fill_rect(caret_rect, ink);
        }

        p.clip(None);

        if let Some(area) = layout.caps {
            glyphs::caps_lock(
                p,
                area,
                style.border_color.unwrap_or(theme().secondary_text),
            );
        }

        // The accessories.
        for (accessory, area) in [
            (self.leading, layout.leading),
            (self.trailing, layout.trailing),
        ] {
            if let Some(accessory) = accessory
                && self.is_shown(accessory)
            {
                self.paint_accessory(p, accessory, area, ink, font);
            }
        }

        let mut metrics = self.metrics.borrow_mut();

        metrics.label_width = label_width;
        metrics.shift = shift;
        metrics.widths = widths;
        metrics.line_height = line_height;
        metrics.caret = Some(caret_rect);
    }

    /// Returns where the caret was drawn at the last paint, so the platform's input-method
    /// candidate window can sit next to it.  With a composition showing, the caret is at the
    /// input method's cursor inside it.
    ///
    /// # Returns
    ///
    /// The caret rectangle in the field's own coordinates, or `None` before the first paint.
    fn text_input_rect(&self) -> Option<Rect> {
        self.metrics.borrow().caret
    }

    /// Returns the kind of text the field takes: a hidden or revealed password for a password
    /// field, so the input method is turned off and no caret is sent, unless
    /// [`TextField::masked_input_method`] is [`MaskedInputMethod::On`].
    ///
    /// # Returns
    ///
    /// [`TextInputPurpose::PasswordHidden`] while masked, [`TextInputPurpose::PasswordVisible`]
    /// while revealed, and [`TextInputPurpose::Text`] for any other field.
    fn text_input_purpose(&self) -> TextInputPurpose {
        match (self.password, self.masked_input_method, self.revealed) {
            (false, _, _) | (true, MaskedInputMethod::On, _) => TextInputPurpose::Text,
            (true, MaskedInputMethod::Off, false) => TextInputPurpose::PasswordHidden,
            (true, MaskedInputMethod::Off, true) => TextInputPurpose::PasswordVisible,
        }
    }

    /// Reports the size the application asked for.  While a validation message shows, the
    /// minimum height is the field without the message, so a form layout keeps the field's label
    /// beside the edit box.
    ///
    /// # Arguments
    ///
    /// * `_p` - A painter used only to measure; unused.
    ///
    /// # Returns
    ///
    /// The field's [`SizeHint`].
    fn size_hint(&self, _p: &mut dyn Painter) -> SizeHint {
        if let Some(hint) = self.explicit_size_hint() {
            return hint;
        }

        let asked = self.requested_size();

        match self.field_height {
            Some(height) => SizeHint {
                min: size(asked.w, height.min(asked.h)),
                ..SizeHint::fixed(asked)
            },
            None => SizeHint::fixed(asked),
        }
    }

    /// Shows or clears a validation error: a two-pixel outline in the error color around the edit
    /// box, and the message in small text below it.  While the message shows, the field is
    /// 16 pixels taller (its layout is asked to make room), and its accessible
    /// description includes the message.
    ///
    /// # Arguments
    ///
    /// * `message` - The message, or `None` to clear it.
    fn set_validation_message(&mut self, message: Option<&str>) {
        if self.validation_message.as_deref() == message {
            return;
        }

        let bounds = self.get_size();

        match (self.field_height, message) {
            (None, Some(_)) => {
                self.field_height = Some(bounds.h);
                self.set_size(size(bounds.w, bounds.h + MESSAGE_ROOM));
            }
            (Some(height), None) => {
                self.field_height = None;
                self.set_size(size(bounds.w, height));
            }
            _ => {}
        }

        self.validation_message = message.map(str::to_string);
        self.request_layout();
        self.set_invalidated(true);
    }

    /// Edits the text for typed text and keys, places the caret and selects with the mouse, blinks
    /// the caret on animation ticks, and finishes editing on Return and when the focus leaves.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the field.
    /// * `ctx` - The context used to emit events, read and write the clipboard, ask for the next
    ///   animation tick, and turn window coordinates into the field's own.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for text, the editing keys and the mouse presses it handles;
    /// [`Propagation::Continue`] for Return, Tab, Escape and anything else, so a default button or
    /// the focus order still sees them.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        self.track_caps_lock(ctx.caps_lock());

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

                self.on_press(local.x, local.y, *count, ctx);
                Propagation::Stop
            }
            Event::PointerPressed {
                button: MouseButton::Middle,
                position,
                ..
            } if ctx.primary_selection() => {
                let index = self.index_at(position.x - ctx.origin().x);

                // The caret goes to the click; the engine reads the primary selection only now
                // and answers with `Event::PasteText`.
                self.move_caret(index, false);
                ctx.request_primary_paste();
                Propagation::Stop
            }
            Event::PointerPressed {
                button: MouseButton::Right,
                position,
                ..
            } if self.context_menu => {
                self.place_caret_for_menu(position.x - ctx.origin().x);
                Propagation::Continue
            }
            Event::ContextMenuRequested { position, .. } if self.context_menu => {
                self.menu_request = Some(*position);
                // Only asks whether there is text: the clipboard is not read.
                ctx.request_clipboard_check();
                self.request_arrange_parts();
                Propagation::Continue
            }
            Event::PointerMoved { position, .. } if self.dragging => {
                let index = self.index_at(position.x - ctx.origin().x);

                self.move_caret(index, true);
                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } if self.dragging => {
                self.dragging = false;
                self.offer_selection(ctx);
                Propagation::Stop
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
                self.preedit = None;
                self.anchor = self.caret;
                self.set_invalidated(true);
                self.calculate(ctx);
                ctx.emit(Event::EditingFinished { id: self.get_id() });
                Propagation::Continue
            }
            Event::Tick { elapsed } => {
                if self.focused {
                    self.blink += *elapsed;

                    if self.blink >= Duration::from_millis(BLINK_MS) {
                        self.blink = Duration::ZERO;
                        self.caret_on = !self.caret_on;
                        self.set_invalidated(true);
                    }

                    ctx.request_animation();
                }

                Propagation::Continue
            }
            _ => Propagation::Continue,
        }
    }

    /// Returns the field as a composite: its context menu is a part.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the field as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for TextField {
    /// Creates the context menu: Cut, Copy, Paste, Delete, a separator, then Select All.  The
    /// menu stays closed until it is asked for.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let menu =
            MENU_COMMANDS
                .iter()
                .fold(Menu::new(""), |menu, (label, command)| match command {
                    Some(_) => menu.item(MenuItem::new(*label)),
                    None => menu.separator(),
                });

        parts.add(MENU_PART, menu);
    }

    /// Returns the field's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the field's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Opens the context menu when one was asked for, and runs the command of the item the user
    /// chose.  While the menu is open the field keeps watching it, so a choice is seen at the
    /// next sync.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the menu.
    /// * `ctx` - Collects the clipboard requests and events of the command.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let Some(menu) = self.parts.get(MENU_PART) else {
            return;
        };

        let chosen = cache.get_as_mut::<Menu>(menu).and_then(Menu::take_chosen);

        if let Some(item) = chosen
            && let Some((_, command)) = self
                .menu_commands(cache, menu)
                .into_iter()
                .find(|(id, _)| *id == item)
        {
            self.run_command(command, ctx);
        }

        if let Some(at) = self.menu_request.take()
            && self.context_menu
        {
            self.open_menu(cache, menu, at);
        }

        // The menu's own sync records the choice, which is after this one: look once more.
        let open = cache.is_popup_open(menu);

        if open || self.menu_watched {
            self.request_arrange_parts();
        }

        self.menu_watched = open;
    }

    /// The menu is placed when it opens, so nothing is laid out here.
    ///
    /// # Returns
    ///
    /// An empty list.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        Vec::new()
    }
}

impl TextField {
    /// Moves the caret to a right click that is outside the selection, as the other platforms do,
    /// so the menu's Copy and Delete act on what was clicked; a click inside the selection keeps
    /// it.
    ///
    /// # Arguments
    ///
    /// * `x` - The click, in the field's own coordinates.
    fn place_caret_for_menu(&mut self, x: i32) {
        let (from, to) = self.selection();

        if from != to && self.selection_spans(from, to, x) {
            return;
        }

        let index = self.index_at(x);

        self.move_caret(index, false);
    }

    /// Tells whether an x coordinate is over the selected characters, as drawn.
    ///
    /// # Arguments
    ///
    /// * `from` - The selection's start, as a character index.
    /// * `to` - The selection's end.
    /// * `x` - The point, in the field's own coordinates.
    ///
    /// # Returns
    ///
    /// `true` if `x` is between the selection's edges; `false` if it is not, or the field has not
    /// been painted yet.
    fn selection_spans(&self, from: usize, to: usize, x: i32) -> bool {
        let layout = self.current_layout();
        let metrics = self.metrics.borrow();
        let stops = boundaries::cluster_boundaries(&self.chars);
        let masked = self.is_masked();
        let drawn = if masked {
            stops.len() - 1
        } else {
            self.chars.len()
        };

        if metrics.widths.len() != drawn + 1 {
            return false;
        }

        let edge = |index: usize| {
            let column = if masked {
                stops.iter().position(|stop| *stop == index)
            } else {
                Some(index)
            };

            column.map(|column| {
                layout.text.x + metrics.shift + metrics.widths[column] as i32 - self.scroll.get()
            })
        };

        match (edge(from), edge(to)) {
            (Some(left), Some(right)) => x >= left && x < right,
            _ => false,
        }
    }

    /// Lists the menu's items that run a command, top to bottom.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the menu.
    /// * `menu` - The menu's ID.
    ///
    /// # Returns
    ///
    /// Each item's ID and the command it runs.
    fn menu_commands(&self, cache: &WidgetCache, menu: WidgetId) -> Vec<(WidgetId, EditCommand)> {
        let rows = cache
            .get_as::<Menu>(menu)
            .map(Menu::items)
            .unwrap_or_default();

        rows.into_iter()
            .zip(MENU_COMMANDS.iter())
            .filter_map(|(id, (_, command))| command.map(|command| (id, command)))
            .collect()
    }

    /// Tells whether a menu command can run now.  Each command is judged as the key that runs the
    /// same [`EditCommand`] is: Cut and Copy need a selection and, in a password field,
    /// [`TextField::masked_copy`]; Delete needs a selection; Cut, Paste and Delete need the field
    /// to be enabled; Paste needs text on the clipboard; Select All needs text.
    ///
    /// # Arguments
    ///
    /// * `command` - The command.
    /// * `clipboard_has_text` - Whether the clipboard holds text.
    ///
    /// # Returns
    ///
    /// `true` if the item is enabled.
    fn menu_enabled(&self, command: EditCommand, clipboard_has_text: bool) -> bool {
        let (from, to) = self.selection();
        let selected = from != to;
        let editable = self.is_enabled();
        let copyable = selected && (!self.password || self.masked_copy);

        match command {
            EditCommand::Cut => editable && copyable,
            EditCommand::Copy => copyable,
            EditCommand::Paste => editable && clipboard_has_text,
            EditCommand::DeleteForward => editable && selected,
            EditCommand::SelectAll => !self.chars.is_empty(),
            _ => false,
        }
    }

    /// Opens the context menu at a point: enables and labels the items, then shows the menu
    /// there, moved to stay inside the window.  Any other open pop-up closes first.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the menu.
    /// * `menu` - The menu's ID.
    /// * `at` - Where the menu was asked for, in window coordinates.
    fn open_menu(&self, cache: &mut WidgetCache, menu: WidgetId, at: Point) {
        let bindings = self
            .key_bindings
            .clone()
            .unwrap_or_else(|| cache.key_bindings().clone());
        let has_text = cache.clipboard_has_text();

        for (id, command) in self.menu_commands(cache, menu) {
            let shortcut = match command {
                EditCommand::DeleteForward => String::new(),
                other => command_label(&bindings, other),
            };

            if let Some(item) = cache.get_as_mut::<MenuItem>(id) {
                item.set_enabled(self.menu_enabled(command, has_text));
                item.set_shortcut_text(shortcut);
            }
        }

        cache.close_popups();

        if let Some(widget) = cache.get_as_mut::<Menu>(menu) {
            widget.reset();
        }

        // The menu exists and is closed, so opening cannot fail.
        let _ = cache.open_popup(menu, self.get_id());
        // Sized to its rows now, so it can be placed.
        let _ = cache.arrange_parts(menu);

        let Some(size) = cache.get(menu).map(|widget| widget.get_size()) else {
            return;
        };
        let parent_at = cache.absolute_origin(self.get_parent());
        let here = point(
            parent_at.x + self.get_origin().x,
            parent_at.y + self.get_origin().y,
        );
        let mut x = at.x - here.x;
        let mut y = at.y - here.y;

        if let Some(window) = cache.get(ROOT_WIDGET_ID).map(|root| root.get_size()) {
            x = fit(here.x, x, size.w, window.w);
            y = fit(here.y, y, size.h, window.h);
        }

        if let Some(widget) = cache.get_as_mut::<Menu>(menu) {
            widget.set_origin(point(x, y));
        }
    }

    /// Returns whether a right click, long press, the Menu key, or Shift+F10 opens the context
    /// menu.
    ///
    /// # Returns
    ///
    /// `true` (the default) if the menu opens.
    pub fn has_context_menu(&self) -> bool {
        self.context_menu
    }

    /// Sets whether the field has its standard context menu: Cut, Copy, Paste, Delete, a
    /// separator, and Select All.  With `false`, a request for a context menu opens nothing from
    /// the field, and a right click leaves the caret where it was.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` (the default) to have the menu.
    ///
    /// # Returns
    ///
    /// The field.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod_widgets::text_field::TextField;
    ///
    /// let field = TextField::new().context_menu(false);
    ///
    /// assert!(!field.has_context_menu());
    /// ```
    pub fn context_menu(mut self, on: bool) -> Self {
        self.context_menu = on;
        self
    }

    /// Creates an empty field.
    ///
    /// It is 200 by 26 pixels at the upper left-hand corner of its parent, can take keyboard
    /// focus, has no label, placeholder, mask, validator, accessories or length limit, and has a
    /// transparent background until set with `set_color` (the edit area itself is white).
    ///
    /// # Returns
    ///
    /// The new `TextField`.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(200, 26));

        core.set_event_mask(
            EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::KEYBOARD
                | EventMask::TEXT
                | EventMask::FOCUS
                | EventMask::TIMER,
        );

        let mut field = Self {
            skin: theme().skin.clone(),
            core,
            style: TextStyle::new(theme().font.clone(), theme().text, TextJustify::Left),
            chars: Vec::new(),
            caret: 0,
            anchor: 0,
            max_length: None,
            backspace_by: BackspaceUnit::Cluster,
            placeholder: String::new(),
            label: None,
            password: false,
            revealed: false,
            masked_input_method: MaskedInputMethod::Off,
            masked_word_stops: false,
            masked_copy: false,
            mask: None,
            validator: None,
            accepts_expressions: false,
            expression_error: false,
            leading: None,
            trailing: None,
            focused: false,
            caret_on: true,
            blink: Duration::ZERO,
            dragging: false,
            scroll: Cell::new(0),
            metrics: RefCell::new(Metrics::default()),
            preedit: None,
            paste_line_breaks: PasteLineBreaks::default(),
            paste_overflow: PasteOverflow::default(),
            caps_lock: false,
            caps_lock_warning: None,
            key_bindings: None,
            key_overrides: Vec::new(),
            validation_message: None,
            field_height: None,
            error_color: theme().error,
            context_menu: true,
            parts: PartList::new(),
            menu_request: None,
            menu_watched: false,
        };

        field.set_behavior(Behavior::FOCUSABLE);
        field
    }

    /// Creates the search preset: a magnifier at the leading edge, a clear button at the
    /// trailing edge, and the placeholder `Search`.  Return emits `EditingFinished`, as in every
    /// field.
    ///
    /// # Returns
    ///
    /// The new `TextField`.
    pub fn search() -> Self {
        Self::new()
            .with_leading(Accessory::Search)
            .with_trailing(Accessory::Clear)
            .placeholder("Search")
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
    /// The field, for chaining.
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
    /// The field, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Draws a label to the left of the edit area.
    ///
    /// # Arguments
    ///
    /// * `label` - The label, such as `"Name:"`.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the gray text shown while the field is empty.
    ///
    /// # Arguments
    ///
    /// * `text` - The placeholder.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// Sets the starting text, skipping the mask, validator and length limit.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn with_text(mut self, text: &str) -> Self {
        self.set_text(text);
        self
    }

    /// Limits the text to `limit` characters.  Applies with a validator too (an edit must satisfy
    /// both); ignored with a mask, whose length is its own.
    ///
    /// Characters are counted as the user sees them (grapheme clusters), so `max_length(3)`
    /// takes three emoji even when each is several code points.
    ///
    /// # Arguments
    ///
    /// * `limit` - The most characters (clusters) allowed.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn max_length(mut self, limit: usize) -> Self {
        self.max_length = Some(limit);
        self
    }

    /// Sets what a paste (or an input method commit) does with line breaks.
    ///
    /// # Arguments
    ///
    /// * `setting` - [`PasteLineBreaks::Space`] (the default) turns each into a space,
    ///   [`PasteLineBreaks::FirstLine`] keeps only the first line, and
    ///   [`PasteLineBreaks::Remove`] joins the lines.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn paste_line_breaks(mut self, setting: PasteLineBreaks) -> Self {
        self.paste_line_breaks = setting;
        self
    }

    /// Sets what a paste (or an input method commit) does when it would go past
    /// [`max_length`](TextField::max_length).
    ///
    /// # Arguments
    ///
    /// * `setting` - [`PasteOverflow::Truncate`] (the default) keeps what fits;
    ///   [`PasteOverflow::Reject`] changes nothing.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn paste_overflow(mut self, setting: PasteOverflow) -> Self {
        self.paste_overflow = setting;
        self
    }

    /// Sets what Backspace removes when nothing is selected.  Delete and the arrow keys always
    /// work by whole character (cluster).
    ///
    /// # Arguments
    ///
    /// * `unit` - [`BackspaceUnit::Cluster`] (the default) removes the whole character before the
    ///   caret; [`BackspaceUnit::CodePoint`] removes only its last code point, such as an accent
    ///   typed after its letter.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn backspace_by(mut self, unit: BackspaceUnit) -> Self {
        self.backspace_by = unit;
        self
    }

    /// Returns what Backspace removes when nothing is selected.
    ///
    /// # Returns
    ///
    /// The setting given to [`TextField::backspace_by`]; [`BackspaceUnit::Cluster`] by default.
    pub fn get_backspace_by(&self) -> BackspaceUnit {
        self.backspace_by
    }

    /// Shows each character (cluster) as a bullet (`*` if the font has none), and refuses to copy
    /// or cut (see [`masked_copy`](Self::masked_copy)).  While the characters are hidden, word movement,
    /// word deletion and double click treat the whole text as one word (see
    /// [`masked_word_stops`](Self::masked_word_stops)).
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn password(mut self) -> Self {
        self.password = true;
        self
    }

    /// Chooses whether a password field keeps the platform's input method.  With
    /// [`MaskedInputMethod::Off`] (the default) the input method is off while the field has the
    /// focus; with [`MaskedInputMethod::On`] it stays on, for passwords that need one, and the
    /// field still hides the composition.  Has no effect on a field that is not a password.
    ///
    /// # Arguments
    ///
    /// * `setting` - Whether the input method stays on.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn masked_input_method(mut self, setting: MaskedInputMethod) -> Self {
        self.masked_input_method = setting;
        self
    }

    /// Changes whether a password field keeps the platform's input method (see
    /// [`TextField::masked_input_method`]).  The engine applies the change on its next pass.
    ///
    /// # Arguments
    ///
    /// * `setting` - Whether the input method stays on.
    pub fn set_masked_input_method(&mut self, setting: MaskedInputMethod) {
        self.masked_input_method = setting;
    }

    /// Returns whether a password field keeps the platform's input method.
    ///
    /// # Returns
    ///
    /// The setting; [`MaskedInputMethod::Off`] unless it was changed.
    pub fn get_masked_input_method(&self) -> MaskedInputMethod {
        self.masked_input_method
    }

    /// Sets whether the word keys and double click stop between words while a password is hidden.
    ///
    /// Off by default: the stops would show how long each part of the secret is, and where its
    /// spaces and symbols are.  Has no effect on a field that is not a password, or while the
    /// password is revealed; both always stop between words.
    ///
    /// # Arguments
    ///
    /// * `stops` - `true` to stop between words while hidden.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn masked_word_stops(mut self, stops: bool) -> Self {
        self.masked_word_stops = stops;
        self
    }

    /// Sets whether Copy and Cut work in a password field.
    ///
    /// Off by default.  When on, they put the real characters on the clipboard, whether the
    /// password is hidden or revealed.  Has no effect on a field that is not a password, which can
    /// always copy and cut.
    ///
    /// # Arguments
    ///
    /// * `allowed` - `true` to allow Copy and Cut.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn masked_copy(mut self, allowed: bool) -> Self {
        self.masked_copy = allowed;
        self
    }

    /// Chooses whether the field warns that Caps Lock is on while it has the focus.  It is on for
    /// a [`password`](TextField::password) field and off for any other until this is called.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to show the indicator.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn caps_lock_warning(mut self, on: bool) -> Self {
        self.set_caps_lock_warning(on);
        self
    }

    /// Gives the field key bindings of its own, in place of the application's
    /// (`Engine::set_key_bindings`).  Keys changed with [`TextField::bind_key`] and
    /// [`TextField::unbind_key`] still apply on top.
    ///
    /// # Arguments
    ///
    /// * `bindings` - The bindings, such as [`KeyBindings::mac`].
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    pub fn key_bindings(mut self, bindings: KeyBindings) -> Self {
        self.key_bindings = Some(bindings);
        self
    }

    /// Sets or clears the field's own key bindings; see [`TextField::key_bindings`].
    ///
    /// # Arguments
    ///
    /// * `bindings` - The bindings, or `None` to use the application's.
    pub fn set_key_bindings(&mut self, bindings: Option<KeyBindings>) {
        self.key_bindings = bindings;
    }

    /// Returns the field's own key bindings.
    ///
    /// # Returns
    ///
    /// The bindings, or `None` if the field uses the application's.
    pub fn get_key_bindings(&self) -> Option<&KeyBindings> {
        self.key_bindings.as_ref()
    }

    /// Binds a key press to a command in this field only, replacing whatever it runs here.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifiers that must be held, exactly.
    /// * `command` - The command.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::input::{Key, Modifiers};
    /// use pushrod::text::EditCommand;
    /// use pushrod_widgets::text_field::TextField;
    ///
    /// // F2 selects all in this field; other fields are unchanged.
    /// let field = TextField::new().bind_key(Key::F(2), Modifiers::empty(), EditCommand::SelectAll);
    /// # let _ = field;
    /// ```
    pub fn bind_key(mut self, key: Key, modifiers: Modifiers, command: EditCommand) -> Self {
        self.set_key_override(Shortcut::new(key, modifiers), Some(command));
        self
    }

    /// Takes a key press's command away in this field only; the key then does nothing here.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifiers.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    pub fn unbind_key(mut self, key: Key, modifiers: Modifiers) -> Self {
        self.set_key_override(Shortcut::new(key, modifiers), None);
        self
    }

    /// Restricts the text to a mask such as `"99/99/9999"` (`9` digit, `A` letter, `X` any, other
    /// characters are literals that fill in as you type).  Within a mask, only the end of the
    /// text can be deleted.  Replaces any validator.
    ///
    /// # Arguments
    ///
    /// * `template` - The mask template.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn with_mask(mut self, template: &str) -> Self {
        self.mask = Some(Mask::new(template));
        self.validator = None;
        self
    }

    /// Restricts the text with a validator.  Replaces any mask.
    ///
    /// # Arguments
    ///
    /// * `validator` - The validator; edits it judges `Invalid` do not happen.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn with_validator(mut self, validator: impl Validator + 'static) -> Self {
        self.validator = Some(Box::new(validator));
        self.mask = None;
        self
    }

    /// Puts an accessory at the leading (left) edge, inside the edit area.
    ///
    /// # Arguments
    ///
    /// * `accessory` - The accessory.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn with_leading(mut self, accessory: Accessory) -> Self {
        self.leading = Some(accessory);
        self
    }

    /// Puts an accessory at the trailing (right) edge, inside the edit area.
    ///
    /// # Arguments
    ///
    /// * `accessory` - The accessory.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn with_trailing(mut self, accessory: Accessory) -> Self {
        self.trailing = Some(accessory);
        self
    }

    /// Sets the color of the validation error outline and message.
    ///
    /// # Arguments
    ///
    /// * `color` - The color; [`Color::ERROR`] (dark red) by default.
    ///
    /// # Returns
    ///
    /// The field.
    pub fn error_color(mut self, color: Color) -> Self {
        self.error_color = color;
        self
    }

    /// Returns the validation error the field shows.
    ///
    /// # Returns
    ///
    /// The message, or `None` while the field shows no error.
    pub fn validation_message(&self) -> Option<&str> {
        self.validation_message.as_deref()
    }

    /// Returns the text.
    ///
    /// # Returns
    ///
    /// What the user has typed (never the bullets of a password).
    pub fn text(&self) -> String {
        self.chars.iter().collect()
    }

    /// Replaces the text, skipping the mask, validator and (beyond truncating to it) the length
    /// limit, and emitting nothing.  The caret goes to the end and the selection is cleared.
    ///
    /// # Arguments
    ///
    /// * `text` - The new text; line breaks and other control characters are dropped.
    pub fn set_text(&mut self, text: &str) {
        self.chars = text.chars().filter(|c| !c.is_control()).collect();

        if let Some(limit) = self.max_length {
            let end = boundaries::cluster_prefix(&self.chars, limit);

            self.chars.truncate(end);
        }

        self.caret = self.chars.len();
        self.anchor = self.caret;
        self.restart_blink();
    }

    /// Returns the selected text.
    ///
    /// # Returns
    ///
    /// The selection, empty if there is none.
    pub fn selected_text(&self) -> String {
        let (from, to) = self.selection();

        self.chars[from..to].iter().collect()
    }

    /// Selects part of the text and puts the caret at the end of the selection, emitting
    /// nothing.  Use it to show the user which part of the text a command just changed, such as
    /// the day of a date.  With a mask, typing over the selection overwrites from its start.
    ///
    /// # Arguments
    ///
    /// * `range` - The first `char` selected and the one after the last, counted from the start
    ///   of the text.  Positions past the end stop there, and one inside a cluster moves to the
    ///   cluster's start.
    pub fn select(&mut self, range: std::ops::Range<usize>) {
        let end = range.end.min(self.chars.len());

        self.anchor = boundaries::floor_boundary(&self.chars, range.start.min(end));
        self.move_caret(end, true);
    }

    /// Returns where the caret is.
    ///
    /// # Returns
    ///
    /// The caret position, in `char`s (code points) from the start of the text.  It is always a
    /// cluster boundary.
    pub fn caret(&self) -> usize {
        self.caret
    }

    /// Judges the current text with the mask or validator.
    ///
    /// # Returns
    ///
    /// The validity; `Valid` when there is neither a mask nor a validator.
    pub fn validity(&self) -> Validity {
        let text = self.text();

        match (&self.mask, &self.validator) {
            (Some(mask), _) => mask.validate(&text),
            (None, Some(validator)) => validator.validate(&text),
            _ => Validity::Valid,
        }
    }

    /// Lets a numeric field take a calculation.  When editing finishes (Return, or the focus
    /// leaves), text such as `730/2`, `48+12` or `(16+4)*3` is worked out (`+`, `-`, `*`, `/`,
    /// parentheses and decimals; see [`pushrod::expr::evaluate`]) and replaced by the result,
    /// and `ValueChanged` is emitted if the text changed.  The result must be a valid number of
    /// the field's validator, range included, like a typed number; a calculation that cannot
    /// be worked out, or whose result is out of range, is marked with an error outline and the
    /// message `Not a valid calculation`, which goes away with the next edit.
    ///
    /// It only has an effect on a field with a numeric validator ([`IntegerField`],
    /// [`NumberField`]).  It is off by default.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to accept calculations.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn accepts_expressions(mut self, on: bool) -> Self {
        self.accepts_expressions = on;
        self
    }

    /// Works out a typed calculation, if the field takes them.  Text the validator already
    /// accepts is left alone; empty text is not a calculation.
    fn calculate(&mut self, ctx: &mut EventCtx) {
        if !self.accepts_expressions || self.chars.iter().all(|c| c.is_whitespace()) {
            return;
        }

        let Some(validator) = &self.validator else {
            return;
        };
        let text = self.text();

        if validator.validate(&text) == Validity::Valid {
            return;
        }

        let locale = pushrod::locale::current();
        let result = locale
            .parse_number(&text)
            .or_else(|| pushrod::expr::evaluate(&text))
            .and_then(|value| validator.format_number(value, &locale))
            .filter(|shown| validator.validate(shown) == Validity::Valid);

        match result {
            Some(shown) => {
                self.set_text(&shown);
                self.set_invalidated(true);

                if self.expression_error {
                    self.expression_error = false;
                    self.set_validation_message(None);
                }

                ctx.emit(Event::ValueChanged { id: self.get_id() });
            }
            None => {
                self.expression_error = true;
                self.set_validation_message(Some(&strings::text(strings::EXPRESSION_INVALID)));
            }
        }
    }

    /// Returns the text as a whole number, read with the current locale's grouping separator
    /// (`1,234` in `en-US`, `1.234` in `de-DE`).
    ///
    /// # Returns
    ///
    /// The number, or `None` if the text is not one.
    pub fn value_i64(&self) -> Option<i64> {
        let text = self.text();

        pushrod::locale::current()
            .normalize_number(&text)
            .and_then(|plain| plain.parse().ok())
            .or_else(|| text.parse().ok())
    }

    /// Returns the text as a decimal number, read with the current locale's separators
    /// (`1,234.56` in `en-US`, `1.234,56` in `de-DE`).
    ///
    /// # Returns
    ///
    /// The number, or `None` if the text is not one.
    pub fn value_f64(&self) -> Option<f64> {
        let text = self.text();

        pushrod::locale::current()
            .parse_number(&text)
            .or_else(|| text.parse().ok())
    }

    /// Shows a number in a numeric field ([`IntegerField`], [`NumberField`], or a field with
    /// another validator that writes numbers), with the current locale's separators: `1,234.56`
    /// in `en-US`, `1.234,56` in `de-DE`.  Like [`TextField::set_text`], it emits nothing.  When
    /// the locale changes, the field writes the number again for the new locale.
    ///
    /// # Arguments
    ///
    /// * `value` - The number.  A number field rounds it to its decimals, an integer field to a
    ///   whole number.
    ///
    /// # Returns
    ///
    /// `true` if the number was shown, `false` if the field has no numeric validator (its
    /// text is unchanged) or the number is not finite.
    pub fn set_number(&mut self, value: f64) -> bool {
        let text = self
            .validator
            .as_ref()
            .and_then(|validator| validator.format_number(value, &pushrod::locale::current()));

        match text {
            Some(text) => {
                self.set_text(&text);
                self.set_invalidated(true);
                true
            }
            None => false,
        }
    }

    /// Returns whether a password field is showing its characters.
    ///
    /// # Returns
    ///
    /// `true` after the reveal accessory was clicked, or [`TextField::set_revealed`] showed them.
    pub fn is_revealed(&self) -> bool {
        self.revealed
    }

    /// Shows or hides the characters of a [`password`](TextField::password) field, as clicking
    /// its reveal accessory does.  Use it for a "Show" control of your own, such as one check box
    /// for several fields.  A field that is not a password always shows its text.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `revealed` - `true` to show the characters, `false` to hide them.
    pub fn set_revealed(&mut self, revealed: bool) {
        if self.revealed != revealed {
            self.revealed = revealed;
            self.set_invalidated(true);
        }
    }

    /// Returns whether the field is set to warn of Caps Lock.
    fn warns_of_caps_lock(&self) -> bool {
        self.caps_lock_warning.unwrap_or(self.password)
    }

    /// Records the application's choice for the Caps Lock warning, and repaints.
    fn set_caps_lock_warning(&mut self, on: bool) {
        self.caps_lock_warning = Some(on);
        self.set_invalidated(true);
    }

    /// Records the Caps Lock state, repainting if that shows or hides the indicator.
    fn track_caps_lock(&mut self, on: bool) {
        if self.caps_lock != on {
            self.caps_lock = on;

            if self.focused && self.warns_of_caps_lock() {
                self.set_invalidated(true);
            }
        }
    }

    /// Returns whether the Caps Lock indicator shows right now.
    fn shows_caps_indicator(&self) -> bool {
        self.focused && self.caps_lock && self.warns_of_caps_lock()
    }

    /// Returns the selection, ordered.
    fn selection(&self) -> (usize, usize) {
        (self.anchor.min(self.caret), self.anchor.max(self.caret))
    }

    /// Returns whether the characters are hidden: a password that is not revealed.
    fn is_masked(&self) -> bool {
        self.password && !self.revealed
    }

    /// Returns the characters as they are drawn: the text, or one `mask` for each cluster when
    /// masked.
    fn shown(&self, mask: char) -> Vec<char> {
        if self.is_masked() {
            vec![mask; boundaries::cluster_count(&self.chars)]
        } else {
            self.chars.clone()
        }
    }

    /// Turns a position in the text into a position in what is drawn ([`TextField::shown`]):
    /// the same position, or the number of clusters before it when masked.
    ///
    /// # Arguments
    ///
    /// * `at` - A cluster boundary in the text, in `char`s.
    ///
    /// # Returns
    ///
    /// The position in the drawn characters.
    fn shown_index(&self, at: usize) -> usize {
        if self.is_masked() {
            boundaries::cluster_count(&self.chars[..at.min(self.chars.len())])
        } else {
            at
        }
    }

    /// Returns the composition to show: none for a password field, which never displays what the
    /// input method is composing.
    fn active_preedit(&self) -> Option<&Preedit> {
        self.preedit.as_ref().filter(|_| !self.password)
    }

    /// Records the input method's composition text, or clears it when `text` is empty.  The
    /// composition stays out of `chars`, so no change is reported until it is committed.
    ///
    /// # Arguments
    ///
    /// * `text` - The composition text so far; empty when the composition ended.
    /// * `cursor` - The input method's cursor or selection as `(start, length)` in characters.
    fn compose(&mut self, text: &str, cursor: Option<(usize, usize)>) {
        let chars: Vec<char> = text.chars().collect();
        let (cursor, selected) = cursor.unwrap_or((chars.len(), 0));
        let preedit = (!chars.is_empty()).then(|| Preedit {
            cursor: cursor.min(chars.len()),
            selected,
            chars,
        });

        if preedit != self.preedit {
            self.preedit = preedit;
            self.restart_blink();
            self.set_invalidated(true);
        }
    }

    /// Returns whether an accessory is drawn (and clickable) right now.
    fn is_shown(&self, accessory: Accessory) -> bool {
        accessory != Accessory::Clear || !self.chars.is_empty()
    }

    /// Works out where the parts are for a label of the given width.
    fn layout(&self, label_width: u32) -> Layout {
        let bounds = self.get_size();
        // A validation message sits below the edit area, in room of its own.
        let height = self.field_height.unwrap_or(bounds.h).min(bounds.h);
        // Inset by the focus ring, so focusing never moves the edit area.
        let edit = Rect::new(
            (label_width + RING) as i32,
            RING as i32,
            bounds.w.saturating_sub(label_width + 2 * RING),
            height.saturating_sub(2 * RING),
        );
        let side = edit.h.saturating_sub(2);
        let leading = match self.leading {
            Some(_) => Rect::new(edit.x + 1, edit.y + 1, side, side),
            None => Rect::new(edit.x + 1, edit.y + 1, 0, 0),
        };
        let trailing = match self.trailing {
            Some(_) => Rect::new(
                edit.x + edit.w as i32 - 1 - side as i32,
                edit.y + 1,
                side,
                side,
            ),
            None => Rect::new(edit.x + edit.w as i32 - 1, edit.y + 1, 0, 0),
        };
        let left = leading.x + leading.w as i32 + PADDING as i32;

        // The indicator sits before the trailing accessory, if there is one.  A field too narrow
        // to fit it clear of the leading accessory, or too short to hold it, goes without.
        let caps_right = match self.trailing {
            Some(_) => trailing.x - PADDING as i32,
            None => edit.x + edit.w as i32 - CAPS_INSET as i32,
        };
        let caps = self
            .shows_caps_indicator()
            .then(|| {
                Rect::new(
                    caps_right - CAPS_WIDTH as i32,
                    edit.y + (edit.h as i32 - CAPS_HEIGHT as i32) / 2 + 1,
                    CAPS_WIDTH,
                    CAPS_HEIGHT,
                )
            })
            .filter(|area| {
                area.x >= leading.x + leading.w as i32
                    && area.y + area.h as i32 <= edit.y + edit.h as i32
            });
        let right = caps.map_or(trailing.x, |area| area.x) - PADDING as i32;
        let text = Rect::new(left, edit.y + 1, (right - left).max(0) as u32, side);

        // Right to left, everything is mirrored: the edit area is left of the label, the
        // leading accessory at the right, the trailing one and the Caps Lock indicator at the
        // left.
        if self.is_rtl() {
            let flip = |rect: Rect| mirror(rect, bounds.w);

            return Layout {
                edit: flip(edit),
                leading: flip(leading),
                trailing: flip(trailing),
                caps: caps.map(flip),
                text: flip(text),
            };
        }

        Layout {
            edit,
            leading,
            trailing,
            caps,
            text,
        }
    }

    /// Returns the layout from what the last paint measured.
    fn current_layout(&self) -> Layout {
        self.layout(self.metrics.borrow().label_width)
    }

    /// Returns the cluster boundary nearest an x coordinate in the field's own coordinates, so a
    /// click never lands inside a character.
    fn index_at(&self, x: i32) -> usize {
        let layout = self.current_layout();
        let metrics = self.metrics.borrow();
        let relative = x - layout.text.x + self.scroll.get() - metrics.shift;
        let count = self.chars.len();
        let stops = boundaries::cluster_boundaries(&self.chars);
        // Each stop's index into the widths: the stop itself, or its cluster number when masked.
        let masked = self.is_masked();
        let drawn = if masked { stops.len() - 1 } else { count };

        if metrics.widths.len() != drawn + 1 {
            return count;
        }

        stops
            .iter()
            .enumerate()
            .min_by_key(|(n, stop)| {
                let column = if masked { *n } else { **stop };

                (metrics.widths[column] as i32 - relative).abs()
            })
            .map_or(count, |(_, stop)| *stop)
    }

    /// Draws an accessory inside its square.
    fn paint_accessory(
        &self,
        p: &mut dyn Painter,
        accessory: Accessory,
        area: Rect,
        ink: Color,
        font: &TextStyle,
    ) {
        let soft = self.style().border_color.unwrap_or(theme().secondary_text);

        match accessory {
            Accessory::Clear => glyphs::clear(p, area),
            Accessory::Search => glyphs::search(p, area, soft),
            Accessory::RevealPassword => glyphs::eye(p, area, soft, self.revealed),
            Accessory::Custom(glyph) => {
                paint::text(
                    p,
                    area,
                    &TextStyle::new(font.font.clone(), ink, TextJustify::Center),
                    ink,
                    &glyph.to_string(),
                    Truncate::None,
                );
            }
        }
    }

    /// Makes the caret visible and starts its blink over, and repaints.
    fn restart_blink(&mut self) {
        self.caret_on = true;
        self.blink = Duration::ZERO;
        self.set_invalidated(true);
    }

    /// Moves the caret, extending the selection when `extend` is set.  A position inside a
    /// cluster is snapped back to the cluster's start.
    fn move_caret(&mut self, index: usize, extend: bool) {
        self.caret = boundaries::floor_boundary(&self.chars, index);

        if !extend {
            self.anchor = self.caret;
        }

        self.restart_blink();
    }

    /// Returns the caret stop before `at`: the start of the cluster before it.
    fn prev_stop(&self, at: usize) -> usize {
        boundaries::prev_boundary(&self.chars, at)
    }

    /// Returns the caret stop after `at`: the end of the cluster after it.
    fn next_stop(&self, at: usize) -> usize {
        boundaries::next_boundary(&self.chars, at)
    }

    /// Returns whether word commands must treat the text as one word, so they show nothing about
    /// a hidden password.
    fn is_one_word(&self) -> bool {
        self.is_masked() && !self.masked_word_stops
    }

    /// Returns the start of the word before `from` (Unicode word boundaries); the start of the
    /// text when it is one word.
    fn word_before(&self, from: usize) -> usize {
        if self.is_one_word() {
            return 0;
        }

        boundaries::word_before(&self.chars, from)
    }

    /// Returns the end of the word after `from` (Unicode word boundaries); the end of the text
    /// when it is one word.
    fn word_after(&self, from: usize) -> usize {
        if self.is_one_word() {
            return self.chars.len();
        }

        boundaries::word_after(&self.chars, from)
    }

    /// Records a key press changed for this field only, replacing an earlier change of the same
    /// key press.
    ///
    /// # Arguments
    ///
    /// * `shortcut` - The key press.
    /// * `command` - Its command here, or `None` for none.
    fn set_key_override(&mut self, shortcut: Shortcut, command: Option<EditCommand>) {
        self.key_overrides.retain(|(s, _)| *s != shortcut);
        self.key_overrides.push((shortcut, command));
    }

    /// Names the field's key bindings, as the `key_bindings` property holds them.
    ///
    /// # Returns
    ///
    /// `"application"`, `"pc"`, `"mac"`, or `"custom"` for other bindings of its own.
    fn key_bindings_name(&self) -> &'static str {
        match &self.key_bindings {
            None => KEY_BINDINGS_APPLICATION,
            Some(b) if *b == KeyBindings::pc() => KEY_BINDINGS_PC,
            Some(b) if *b == KeyBindings::mac() => KEY_BINDINGS_MAC,
            Some(_) => KEY_BINDINGS_CUSTOM,
        }
    }

    /// Looks up the command for a key press: this field's changed keys first, then its own
    /// bindings or else the application's.
    ///
    /// # Arguments
    ///
    /// * `key` - The key pressed.
    /// * `modifiers` - The modifiers held.
    /// * `application` - The application's bindings.
    ///
    /// # Returns
    ///
    /// The command, or `None` if the key press runs none here (an AltGr press never does).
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

        let pressed = Shortcut::new(key, modifiers);

        match self.key_overrides.iter().find(|(s, _)| *s == pressed) {
            Some((_, command)) => *command,
            None => bindings.command(key, modifiers),
        }
    }

    /// Judges a candidate text; `false` means the edit must be refused.  A mask decides alone
    /// (its length is its own); otherwise the validator, if any, and the maximum length must both
    /// accept it.
    fn acceptable(&self, candidate: &[char]) -> bool {
        let text: String = candidate.iter().collect();

        if let Some(mask) = &self.mask {
            return mask.validate(&text) != Validity::Invalid;
        }

        let allowed = self.accepts_expressions && text.chars().all(is_expression_char);

        (allowed
            || self
                .validator
                .as_ref()
                .is_none_or(|validator| validator.validate(&text) != Validity::Invalid))
            && self
                .max_length
                .is_none_or(|limit| boundaries::cluster_count(candidate) <= limit)
    }

    /// Replaces the text and caret if the edit is acceptable, and says so with `TextChanged`.
    /// A caret that ends up inside a cluster (a typed mark joined the character after it) moves
    /// to the cluster's end.
    ///
    /// # Returns
    ///
    /// `true` if the edit happened.
    fn commit(&mut self, text: Vec<char>, caret: usize, ctx: &mut EventCtx) -> bool {
        if !self.acceptable(&text) {
            return false;
        }

        let changed = text != self.chars;

        self.chars = text;
        self.caret = boundaries::ceil_boundary(&self.chars, caret);
        self.anchor = self.caret;
        self.restart_blink();

        if changed {
            if self.expression_error {
                self.expression_error = false;
                self.set_validation_message(None);
            }

            ctx.emit(Event::TextChanged { id: self.get_id() });
        }

        true
    }

    /// Returns the text with `from..to` removed, as a mask allows it: only a cut that reaches
    /// the end of the text.
    fn without(&self, from: usize, to: usize) -> Option<Vec<char>> {
        if from == to {
            return Some(self.chars.clone());
        }

        if let Some(mask) = &self.mask {
            return (to == self.chars.len()).then(|| mask.trim(&self.chars[..from]));
        }

        let mut text = self.chars.clone();

        text.drain(from..to);
        Some(text)
    }

    /// Removes `from..to` and puts the caret at `from`.
    fn delete_range(&mut self, from: usize, to: usize, ctx: &mut EventCtx) {
        if from == to {
            return;
        }

        if let Some(text) = self.without(from, to) {
            let caret = from.min(text.len());

            self.commit(text, caret, ctx);
        }
    }

    /// Types one character at the caret, replacing the selection, if the rules allow it.
    fn type_char(&mut self, c: char, ctx: &mut EventCtx) {
        let (from, to) = self.selection();
        // A mask cuts only from its end: typing over a selection inside the text keeps the rest
        // and overwrites from the selection's start.
        let base = self.without(from, to).unwrap_or_else(|| self.chars.clone());
        let at = from.min(base.len());

        let (text, caret) = if let Some(mask) = &self.mask {
            match place_masked(mask, &base, at, c) {
                Some(placed) => placed,
                None => return,
            }
        } else {
            let mut text = base;

            text.insert(at, c);
            (text, at + 1)
        };

        self.commit(text, caret, ctx);
    }

    /// Handles text from `TextEntered`: one character is typing, which merges into the undo step
    /// of the typing before it; more than one (an input method commit) is inserted as one edit.
    fn enter_text(&mut self, text: &str, ctx: &mut EventCtx) {
        let mut chars = text.chars();

        match (chars.next(), chars.next()) {
            (Some(c), None) if !c.is_control() => self.type_char(c, ctx),
            (Some(_), None) | (None, _) => {}
            _ => {
                self.insert_text(text, ctx);
            }
        }
    }

    /// Inserts text at the caret, replacing the selection, as one edit: what a paste and an input
    /// method commit do.
    ///
    /// The text is normalized first ([`paste::normalize`]: line breaks follow
    /// [`paste_line_breaks`](TextField::paste_line_breaks), tabs become spaces, other control
    /// characters go).  Then the result is judged as a whole:
    ///
    /// * **Mask:** the characters are placed the way typing would place them; if any does not
    ///   fit, nothing is inserted.
    /// * **Validator:** an `Invalid` result inserts nothing; `Intermediate` is allowed.
    /// * **Maximum length:** [`PasteOverflow::Truncate`] keeps what fits,
    ///   [`PasteOverflow::Reject`] inserts nothing.
    ///
    /// An insertion emits exactly one `TextChanged`, leaves the caret after the inserted text, and
    /// ends the undo step before and after itself ([`EventCtx::end_undo_step`]), so it is one undo
    /// step of its own.  A refused insertion changes nothing and emits nothing.
    ///
    /// # Arguments
    ///
    /// * `text` - The text to insert, such as the clipboard's.
    /// * `ctx` - The context used to emit `TextChanged` and end the undo step.
    ///
    /// # Returns
    ///
    /// `true` if the text changed; `false` if the insertion was refused or changed nothing.
    pub fn insert_text(&mut self, text: &str, ctx: &mut EventCtx) -> bool {
        let inserted: Vec<char> = paste::normalize(text, self.paste_line_breaks)
            .chars()
            .collect();

        if inserted.is_empty() {
            return false;
        }

        let Some((candidate, caret)) = self.with_inserted(&inserted) else {
            return false;
        };

        if candidate == self.chars || !self.acceptable(&candidate) {
            return false;
        }

        ctx.end_undo_step();
        self.commit(candidate, caret, ctx);
        ctx.end_undo_step();
        true
    }

    /// Builds the text an insertion would leave, on a copy, without changing the field.
    ///
    /// # Arguments
    ///
    /// * `inserted` - The normalized characters to insert.
    ///
    /// # Returns
    ///
    /// The new text and the caret after the inserted characters, or `None` if the mask refuses a
    /// character or the insertion is too long and [`PasteOverflow::Reject`] is set.
    fn with_inserted(&self, inserted: &[char]) -> Option<(Vec<char>, usize)> {
        let (from, to) = self.selection();
        let base = self.without(from, to)?;
        let at = from.min(base.len());

        if let Some(mask) = &self.mask {
            return inserted.iter().try_fold((base, at), |(text, at), c| {
                place_masked(mask, &text, at, *c)
            });
        }

        let joined = |kept: &[char]| {
            let mut text = base.clone();

            text.splice(at..at, kept.iter().copied());
            text
        };
        let Some(limit) = self.max_length else {
            return Some((joined(inserted), at + inserted.len()));
        };

        if boundaries::cluster_count(&joined(inserted)) <= limit {
            return Some((joined(inserted), at + inserted.len()));
        }

        if self.paste_overflow != PasteOverflow::Truncate {
            return None;
        }

        // Keep the most whole clusters of the insertion that fit.  An inserted mark can join the
        // character beside it, so count the clusters of the joined text, not of each part.
        let mut keep = limit.saturating_sub(boundaries::cluster_count(&base));

        loop {
            let end = boundaries::cluster_prefix(inserted, keep);
            let text = joined(&inserted[..end]);

            if keep == 0 || boundaries::cluster_count(&text) <= limit {
                return Some((text, at + end));
            }

            keep -= 1;
        }
    }

    /// Handles a left-button press at (`x`, `y`) in the field's own coordinates.
    fn on_press(&mut self, x: i32, y: i32, count: u8, ctx: &mut EventCtx) {
        let layout = self.current_layout();
        let inside = |r: Rect| x >= r.x && x < r.x + r.w as i32 && y >= r.y && y < r.y + r.h as i32;

        for (accessory, area, side) in [
            (self.leading, layout.leading, AccessorySide::Leading),
            (self.trailing, layout.trailing, AccessorySide::Trailing),
        ] {
            if let Some(accessory) = accessory
                && inside(area)
            {
                if self.is_shown(accessory) {
                    self.click_accessory(accessory, side, ctx);
                }

                return;
            }
        }

        let index = self.index_at(x);

        match count {
            0 | 1 => {
                self.dragging = true;
                self.move_caret(index, false);
            }
            2 => {
                let at = index.min(self.chars.len());

                self.anchor = self.word_before(at.max(1).min(self.chars.len())).min(at);
                self.caret = self.word_after(self.anchor).max(at);
                self.restart_blink();
                self.offer_selection(ctx);
            }
            _ => {
                self.anchor = 0;
                self.caret = self.chars.len();
                self.restart_blink();
                self.offer_selection(ctx);
            }
        }
    }

    /// Offers the selected text as the primary selection, when a selection is finished.  Does
    /// nothing without a selection, and never for a password field unless
    /// [`TextField::masked_copy`] allows it.
    ///
    /// # Arguments
    ///
    /// * `ctx` - The event context the offer goes through.
    fn offer_selection(&self, ctx: &mut EventCtx) {
        let (from, to) = self.selection();

        if from != to && (!self.password || self.masked_copy) {
            ctx.set_primary_selection_text(self.selected_text());
        }
    }

    /// Does what an accessory does when clicked.
    fn click_accessory(&mut self, accessory: Accessory, side: AccessorySide, ctx: &mut EventCtx) {
        match accessory {
            Accessory::Clear => {
                self.chars.clear();
                self.caret = 0;
                self.anchor = 0;
                self.restart_blink();
                ctx.emit(Event::TextChanged { id: self.get_id() });
            }
            Accessory::RevealPassword => {
                self.revealed = !self.revealed;
                self.set_invalidated(true);
            }
            Accessory::Search | Accessory::Custom(_) => {
                ctx.emit(Event::AccessoryClicked {
                    id: self.get_id(),
                    which: side,
                });
            }
        }
    }

    /// Handles a key press: runs the command the key bindings give it.
    ///
    /// # Arguments
    ///
    /// * `key` - The key pressed.
    /// * `modifiers` - The modifiers held.
    /// * `ctx` - The event context, with the application's key bindings.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for a command and for character keys (their text arrives as a
    /// text event); [`Propagation::Continue`] for Return and any other key.
    fn on_key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        if let Some(command) = self.command_for(key, modifiers, ctx.key_bindings()) {
            self.run_command(command, ctx);
            return Propagation::Stop;
        }

        match key {
            Key::Return | Key::KpEnter => {
                self.calculate(ctx);
                ctx.emit(Event::EditingFinished { id: self.get_id() });
                Propagation::Continue
            }
            Key::Char(_) => Propagation::Stop,
            _ => Propagation::Continue,
        }
    }

    /// Runs one editing command.  Word commands follow the masked password rules
    /// ([`TextField::masked_word_stops`]); a password copies and cuts only with
    /// [`TextField::masked_copy`].
    ///
    /// # Arguments
    ///
    /// * `command` - The command.
    /// * `ctx` - The event context, for the clipboard, undo and the events emitted.
    fn run_command(&mut self, command: EditCommand, ctx: &mut EventCtx) {
        let (from, to) = self.selection();
        let has_selection = from != to;
        let caret = self.caret;
        let len = self.chars.len();
        let copyable = (!self.password || self.masked_copy) && has_selection;

        match command {
            EditCommand::MoveLeft if has_selection => self.move_caret(from, false),
            EditCommand::MoveLeft => self.move_caret(self.prev_stop(caret), false),
            EditCommand::MoveRight if has_selection => self.move_caret(to, false),
            EditCommand::MoveRight => self.move_caret(self.next_stop(caret), false),
            EditCommand::MoveWordLeft if has_selection => self.move_caret(from, false),
            EditCommand::MoveWordLeft => self.move_caret(self.word_before(caret), false),
            EditCommand::MoveWordRight if has_selection => self.move_caret(to, false),
            EditCommand::MoveWordRight => self.move_caret(self.word_after(caret), false),
            EditCommand::MoveLineStart => self.move_caret(0, false),
            EditCommand::MoveLineEnd => self.move_caret(len, false),
            EditCommand::SelectLeft => {
                self.move_caret(self.prev_stop(caret), true);
                self.offer_selection(ctx);
            }
            EditCommand::SelectRight => {
                self.move_caret(self.next_stop(caret), true);
                self.offer_selection(ctx);
            }
            EditCommand::SelectWordLeft => {
                self.move_caret(self.word_before(caret), true);
                self.offer_selection(ctx);
            }
            EditCommand::SelectWordRight => {
                self.move_caret(self.word_after(caret), true);
                self.offer_selection(ctx);
            }
            EditCommand::SelectLineStart => {
                self.move_caret(0, true);
                self.offer_selection(ctx);
            }
            EditCommand::SelectLineEnd => {
                self.move_caret(len, true);
                self.offer_selection(ctx);
            }
            EditCommand::DeleteBack
            | EditCommand::DeleteForward
            | EditCommand::DeleteWordBack
            | EditCommand::DeleteWordForward
            | EditCommand::DeleteToLineStart
            | EditCommand::DeleteToLineEnd
                if has_selection =>
            {
                self.delete_range(from, to, ctx);
            }
            EditCommand::DeleteBack => {
                let start = match self.backspace_by {
                    BackspaceUnit::CodePoint => caret.saturating_sub(1),
                    _ => self.prev_stop(caret),
                };

                self.delete_range(start, caret, ctx);
            }
            EditCommand::DeleteForward => self.delete_range(caret, self.next_stop(caret), ctx),
            EditCommand::DeleteWordBack => self.delete_range(self.word_before(caret), caret, ctx),
            EditCommand::DeleteWordForward => {
                self.delete_range(caret, self.word_after(caret), ctx);
            }
            EditCommand::DeleteToLineStart => self.delete_range(0, caret, ctx),
            EditCommand::DeleteToLineEnd => self.delete_range(caret, len, ctx),
            EditCommand::SelectAll => {
                self.anchor = 0;
                self.caret = len;
                self.restart_blink();
                self.offer_selection(ctx);
            }
            EditCommand::Copy if copyable => ctx.set_clipboard_text(self.selected_text()),
            EditCommand::Cut if copyable => {
                ctx.set_clipboard_text(self.selected_text());
                self.delete_range(from, to, ctx);
            }
            // The engine reads the clipboard only now, and answers with `Event::PasteText`.
            EditCommand::Paste => ctx.request_paste(),
            EditCommand::Undo => ctx.request_undo(),
            EditCommand::Redo => ctx.request_redo(),
            _ => {}
        }
    }
}

/// Places one character in masked text the way typing does: at the end it fills in the literals
/// that come first; inside the text it overwrites, hopping over literals.
///
/// # Arguments
///
/// * `mask` - The mask.
/// * `text` - The text so far.
/// * `at` - Where the character goes.
/// * `c` - The character.
///
/// # Returns
///
/// The new text and the caret after the character, or `None` if the character does not fit.
fn place_masked(mask: &Mask, text: &[char], at: usize, c: char) -> Option<(Vec<char>, usize)> {
    if at >= text.len() {
        let text = mask.append(text, c)?;
        let caret = text.len();

        return Some((text, caret));
    }

    let mut text = text.to_vec();
    let mut index = at;

    while mask.literal_at(index).is_some_and(|l| l != c) {
        index += 1;
    }

    if index >= text.len() || !mask.accepts(index, c) {
        return None;
    }

    text[index] = c;
    Some((text, index + 1))
}

impl Default for TextField {
    /// Creates an empty field; see [`TextField::new`].
    ///
    /// # Returns
    ///
    /// The new `TextField`.
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a character can be part of a typed calculation: a digit, an operator, a parenthesis,
/// a space, or a separator.
///
/// # Arguments
///
/// * `c` - The character typed.
///
/// # Returns
///
/// `true` if the character can appear in a calculation.
pub(crate) fn is_expression_char(c: char) -> bool {
    c.is_ascii_digit()
        || c.is_whitespace()
        || matches!(
            c,
            '+' | '-' | '\u{2212}' | '*' | '/' | '(' | ')' | '.' | ',' | '\'' | '\u{2019}'
        )
}

/// A preset: a field that takes whole numbers from `min` to `max`.
#[derive(Debug, Clone, Copy)]
pub struct IntegerField;

impl IntegerField {
    /// Creates a field that accepts only whole numbers in a range (a `-` only when the range has
    /// negatives).  Read the number with [`TextField::value_i64`].
    ///
    /// # Arguments
    ///
    /// * `min` - The smallest value.
    /// * `max` - The largest value.
    ///
    /// # Returns
    ///
    /// The new `TextField`.
    pub fn range(min: i64, max: i64) -> TextField {
        TextField::new().with_validator(IntegerValidator::new(min, max))
    }
}

/// A preset: a field that takes decimal numbers from `min` to `max`.
#[derive(Debug, Clone, Copy)]
pub struct NumberField;

impl NumberField {
    /// Creates a field that accepts only decimal numbers in a range, with at most `decimals`
    /// digits after the point.  Read the number with [`TextField::value_f64`].
    ///
    /// # Arguments
    ///
    /// * `min` - The smallest value.
    /// * `max` - The largest value.
    /// * `decimals` - The most digits after the decimal point.
    ///
    /// # Returns
    ///
    /// The new `TextField`.
    pub fn range(min: f64, max: f64, decimals: usize) -> TextField {
        TextField::new().with_validator(NumberValidator::new(min, max, decimals))
    }
}

/// Returns the width of each prefix of the text: one entry per `char`, and one more for the
/// whole text.
///
/// Up to [`EXACT_WIDTHS`] characters, every prefix is measured, so kerning is exact.  Past that,
/// each cluster is measured once and the widths are added up: a `char` inside a cluster gets the
/// width before the cluster.
///
/// # Arguments
///
/// * `p` - The painter that measures.
/// * `font` - The font.
/// * `chars` - The text.
///
/// # Returns
///
/// `chars.len() + 1` widths, `0` first.
fn prefix_widths(p: &mut dyn Painter, font: &TextStyle, chars: &[char]) -> Vec<u32> {
    if chars.len() <= EXACT_WIDTHS {
        return (0..=chars.len())
            .map(|n| p.text_width(font, &chars[..n].iter().collect::<String>()))
            .collect();
    }

    let mut measured: HashMap<String, u32> = HashMap::new();
    let mut widths = Vec::with_capacity(chars.len() + 1);
    let mut x = 0u32;

    widths.push(0);

    for pair in boundaries::cluster_boundaries(chars).windows(2) {
        let (start, end) = (pair[0], pair[1]);
        let cluster: String = chars[start..end].iter().collect();
        let width = match measured.get(&cluster) {
            Some(width) => *width,
            None => {
                let width = p.text_width(font, &cluster);

                measured.insert(cluster, width);
                width
            }
        };

        widths.extend(std::iter::repeat_n(x, end - start - 1));
        x = x.saturating_add(width);
        widths.push(x);
    }

    widths
}

/// Returns the characters of a long text that show in a field: from the start of the cluster
/// that crosses the left edge to the end of the one that crosses the right edge.
///
/// # Arguments
///
/// * `chars` - The text.
/// * `widths` - The width of each prefix, as [`prefix_widths`] returns them.
/// * `left` - The left edge of the view, in pixels from the start of the text.
/// * `room` - The width of the view, in pixels.
///
/// # Returns
///
/// The first `char` to draw and the one after the last, both on cluster boundaries.
fn visible_span(chars: &[char], widths: &[u32], left: i32, room: i32) -> (usize, usize) {
    let stops = boundaries::cluster_boundaries(chars);
    let starts_before = |edge: i32| stops.partition_point(|&at| (widths[at] as i32) <= edge);
    let first = stops[starts_before(left).saturating_sub(1)];
    let last = stops
        .get(starts_before(left + room))
        .copied()
        .unwrap_or(chars.len());

    (first, last)
}
