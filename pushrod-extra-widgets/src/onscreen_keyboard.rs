// On-screen Keyboard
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

//! # On-screen keyboard
//!
//! An [`OnscreenKeyboard`] is a touch keyboard for kiosks and embedded panels, which have no
//! physical one: a full keyboard ([`KeyboardLayout::us_english`]), a numeric keypad
//! ([`KeyboardLayout::numeric_keypad`]), or any layout read from text
//! ([`KeyboardLayout::parse`]).
//!
//! ```text
//!  ┌─┐┌─┐┌─┐┌─┐┌─┐┌─┐┌─┐┌─┐┌─┐┌─┐┌────┐
//!  │q││w││e││r││t││y││u││i││o││p││Back│
//!  └─┘└─┘└─┘└─┘└─┘└─┘└─┘└─┘└─┘└─┘└────┘
//!    ┌─┐┌─┐┌─┐┌─┐┌─┐┌─┐┌─┐┌─┐┌─┐┌──────┐
//!    │a││s││d││f││g││h││j││k││l││Return│
//!    └─┘└─┘└─┘└─┘└─┘└─┘└─┘└─┘└─┘└──────┘
//! ```
//!
//! A key types into the focused `Widget` as a physical key would: it sends the key press, the
//! text, and the key release with [`EventCtx::send_input`], so a text field, a shortcut, or Tab
//! behaves exactly as it does for typing.  The keyboard takes no focus, so tapping it leaves the
//! focus in the field.  A key acts when it is released over, as a button does; it is shown
//! inverted while held.
//!
//! | Key | What it does |
//! |---|---|
//! | A letter, digit, or symbol | types it |
//! | Space | types a space |
//! | Back, Return, Tab | sends Backspace, Return, Tab |
//! | Shift | shows capitals for one key; tapped again, locks them; a third time, goes back |
//! | ?123 / ABC | shows the symbols page, or the letters again |
//!
//! With [`follow_focus`](OnscreenKeyboard::follow_focus), the keyboard shows itself while a text
//! editor (a `Widget` that accepts text input, such as a text field) has the focus, and hides
//! itself otherwise.
//!
//! # Events
//!
//! Each key that types or sends a key posts [`KeyTapped`]; receive it with
//! [`OnscreenKeyboardCallbacks::on_key_tap`].  The focused `Widget` emits its own events as it
//! does for typing, such as a text field's `TextChanged`.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::onscreen_keyboard::{KeyboardLayout, OnscreenKeyboard};
//! use pushrod_widgets::text_field::TextField;
//!
//! let mut engine: Engine = Engine::new(size(600, 300), 30);
//!
//! engine.add_widget(TextField::new().at(20, 20).size(300, 24));
//! engine.add_widget(
//!     OnscreenKeyboard::new(KeyboardLayout::us_english())
//!         .at(20, 80)
//!         .follow_focus(true),
//! );
//! ```

mod layout;

pub use layout::KeyboardLayout;

use layout::{KeyKind, LayoutKey, SHIFT_PAGE, SYMBOLS_PAGE, row_units};
use pushrod::accessibility::{AccessInfo, Role};
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::error::Result;
use pushrod::event::{
    EngineEvent, Event, EventCtx, EventKind, EventMask, EventTarget, Propagation,
};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_text, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};

/// The width of a key one key wide, with the space after it, in a keyboard of its default size.
const UNIT: f64 = 48.0;

/// The height of a row, with the space below it, in a keyboard of its default size.
const ROW: u32 = 46;

/// The space between the keyboard's edge and its keys.
const MARGIN: u32 = 4;

/// The space between two keys.
const SPACING: u32 = 4;

/// The size of a key's label of one character.
const CHARACTER_SIZE: u16 = 16;

/// The size of a key's label of a word, such as `Return`.
const WORD_SIZE: u16 = 12;

/// The color behind the keys.
const TRAY: Color = Color::RGB(200, 200, 200);

/// The properties a form file can give a keyboard.
pub(crate) const PROPERTY_NAMES: [&str; 2] = ["layout", "follow_focus"];

/// The events a keyboard emits, for the registry.
pub(crate) const ONSCREEN_KEYBOARD_EVENTS: &[EventInfo] = &[EventInfo::new(
    "KeyTapped",
    "The user tapped a key that types or sends a key.",
    EventKind::Custom,
    &[
        PayloadField::new("id", "WidgetId"),
        PayloadField::new("key", "Option<Key>"),
        PayloadField::new("text", "Option<String>"),
    ],
)
.default_event()
.with_callback("on_key_tap")];

/// Payload of the custom event posted when the user taps a key of an [`OnscreenKeyboard`] that
/// types or sends a key: every key but Shift, the symbols key, and gaps.  Receive it with
/// [`OnscreenKeyboardCallbacks::on_key_tap`], or with `Engine::on_custom::<KeyTapped, _>`.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyTapped {
    /// The keyboard.
    pub id: WidgetId,
    /// The key it pressed and released, such as `Key::Char('a')` or `Key::Backspace`; `None` for
    /// a key that types more than one character, which sends text only.
    pub key: Option<Key>,
    /// The text it typed, such as `"A"`; `None` for Backspace, Return, and Tab.
    pub text: Option<String>,
}

/// Registers on-screen keyboard callbacks on an [`Engine`].
pub trait OnscreenKeyboardCallbacks<S> {
    /// Registers a callback that runs each time the user taps a key of a keyboard that types or
    /// sends a key, after the focused `Widget` has received it.
    ///
    /// # Arguments
    ///
    /// * `id` - The keyboard.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the tap.
    fn on_key_tap<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &KeyTapped) + 'static;
}

impl<S: 'static> OnscreenKeyboardCallbacks<S> for Engine<S> {
    /// See [`OnscreenKeyboardCallbacks::on_key_tap`].
    ///
    /// # Arguments
    ///
    /// * `id` - The keyboard.
    /// * `callback` - The callback.
    fn on_key_tap<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &KeyTapped) + 'static,
    {
        self.on_custom::<KeyTapped, _>(move |state, ui, _source, tapped| {
            if tapped.id == id {
                callback(state, ui, tapped);
            }
        });
    }
}

/// Whether Shift is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ShiftState {
    /// The first page's keys are shown.
    #[default]
    Off,
    /// The `shift` page is shown for the next key that types.
    Once,
    /// The `shift` page stays until Shift is tapped again.
    Locked,
}

/// A touch keyboard that types into the focused `Widget`.  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::onscreen_keyboard::{KeyboardLayout, OnscreenKeyboard};
///
/// let keypad = OnscreenKeyboard::new(KeyboardLayout::numeric_keypad()).at(10, 10);
///
/// assert_eq!(keypad.page(), "digits");
/// ```
#[derive(Debug)]
pub struct OnscreenKeyboard {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The keys.
    layout: KeyboardLayout,
    /// The page shown.
    page: usize,
    /// Whether Shift is on.
    shift: ShiftState,
    /// The key held down, as its row and position in the row.
    pressed: Option<(usize, usize)>,
    /// Whether the pointer is over the key held down.
    pressed_inside: bool,
    /// Whether the keyboard shows itself only while a text editor has the focus.
    follow_focus: bool,
}

impl OnscreenKeyboard {
    /// Creates a keyboard at the upper left-hand corner of its parent, sized for its layout: 48
    /// pixels for each key of its widest row and 46 for each row, plus a 4-pixel margin.  It
    /// takes no keyboard focus, and tapping it leaves the focus where it is
    /// ([`Behavior::NO_FOCUS_ON_PRESS`]).
    ///
    /// # Arguments
    ///
    /// * `layout` - The keys.
    ///
    /// # Returns
    ///
    /// The new keyboard.
    pub fn new(layout: KeyboardLayout) -> Self {
        let mut core = WidgetCore::new(point(0, 0), default_size(&layout));

        core.set_event_mask(
            EventMask::POINTER_BUTTONS | EventMask::POINTER_MOTION | EventMask::ENGINE,
        );

        let mut keyboard = Self {
            core,
            layout,
            page: 0,
            shift: ShiftState::Off,
            pressed: None,
            pressed_inside: false,
            follow_focus: false,
        };

        // A tap leaves the focus in the field it types into, even inside a focusable container.
        keyboard.set_behavior(Behavior::NO_FOCUS_ON_PRESS);
        keyboard.set_color(TRAY);
        keyboard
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
    /// The keyboard, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the size; the keys grow or shrink to fill it.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The keyboard, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets whether the keyboard shows itself only while a text editor has the focus.
    ///
    /// # Arguments
    ///
    /// * `follow` - `true` to follow the focus; see [`OnscreenKeyboard::set_follow_focus`].
    ///
    /// # Returns
    ///
    /// The keyboard, for chaining.
    #[must_use]
    pub fn follow_focus(mut self, follow: bool) -> Self {
        self.set_follow_focus(follow);
        self
    }

    /// Returns whether the keyboard shows itself only while a text editor has the focus.
    ///
    /// # Returns
    ///
    /// `true` when it follows the focus.
    pub fn is_following_focus(&self) -> bool {
        self.follow_focus
    }

    /// Sets whether the keyboard shows itself only while a text editor has the focus.
    ///
    /// Turned on, the keyboard hides now, and shows itself each time the focus moves to a
    /// `Widget` that accepts text input (a text field or area), hiding again when it moves
    /// anywhere else.  Turned off, it is shown, and stays.
    ///
    /// # Arguments
    ///
    /// * `follow` - `true` to follow the focus.
    pub fn set_follow_focus(&mut self, follow: bool) {
        self.follow_focus = follow;
        self.release();
        self.set_hidden(follow);
    }

    /// Returns the keys.
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn get_layout(&self) -> &KeyboardLayout {
        &self.layout
    }

    /// Changes the keys, and shows the layout's first page with Shift off.  A keyboard left at
    /// its layout's default size is resized for the new one; another keeps its size.
    ///
    /// # Arguments
    ///
    /// * `layout` - The keys.
    pub fn set_layout(&mut self, layout: KeyboardLayout) {
        if self.get_size() == default_size(&self.layout) {
            self.set_size(default_size(&layout));
        }

        self.layout = layout;
        self.show_page(0, ShiftState::Off);
    }

    /// Returns the name of the page shown.
    ///
    /// # Returns
    ///
    /// The name, such as `"letters"`.
    pub fn page(&self) -> &str {
        &self.layout.page(self.page).name
    }

    /// Shows a page, with Shift off unless it is the `shift` page, where Shift is locked.
    ///
    /// # Arguments
    ///
    /// * `name` - The page's name.
    ///
    /// # Returns
    ///
    /// `true` if the layout has the page.
    pub fn set_page(&mut self, name: &str) -> bool {
        let Some(index) = self.layout.page_index(name) else {
            return false;
        };
        let shift = if name == SHIFT_PAGE {
            ShiftState::Locked
        } else {
            ShiftState::Off
        };

        self.show_page(index, shift);
        true
    }

    /// Returns whether Shift is on.
    ///
    /// # Returns
    ///
    /// The state.
    pub fn shift_state(&self) -> ShiftState {
        self.shift
    }

    /// Shows a page and sets Shift.
    fn show_page(&mut self, page: usize, shift: ShiftState) {
        self.page = page;
        self.shift = shift;
        self.release();
        self.set_invalidated(true);
    }

    /// Forgets the key held down.
    fn release(&mut self) {
        if self.pressed.take().is_some() {
            self.set_invalidated(true);
        }

        self.pressed_inside = false;
    }

    /// Returns where each key of the page shown is, gaps left out.
    ///
    /// # Returns
    ///
    /// Each key's row, position in the row, and rectangle in the keyboard's own coordinates.
    fn key_rects(&self) -> Vec<(usize, usize, Rect)> {
        let bounds = self.get_size();
        let page = self.layout.page(self.page);
        let units = page.units().max(0.25);
        let rows = page.rows.len().max(1) as u32;
        let inner_w = f64::from((bounds.w + SPACING).saturating_sub(2 * MARGIN));
        let inner_h = (bounds.h + SPACING).saturating_sub(2 * MARGIN);
        let unit = inner_w / units;
        let pitch = inner_h / rows;
        let mut rects = Vec::new();

        for (r, row) in page.rows.iter().enumerate() {
            let y = MARGIN + r as u32 * pitch;
            // A narrower row is centered.
            let mut x = (units - row_units(row)) / 2.0;

            for (k, key) in row.iter().enumerate() {
                let left = MARGIN as i32 + (x * unit).round() as i32;
                let right =
                    MARGIN as i32 + ((x + key.width) * unit).round() as i32 - SPACING as i32;

                x += key.width;

                if key.kind == KeyKind::Gap || right <= left {
                    continue;
                }

                rects.push((
                    r,
                    k,
                    Rect::new(
                        left,
                        y as i32,
                        (right - left) as u32,
                        pitch.saturating_sub(SPACING).max(1),
                    ),
                ));
            }
        }

        rects
    }

    /// Returns the key under a point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, relative to the keyboard.
    ///
    /// # Returns
    ///
    /// The key's row and position in the row, or `None` between keys.
    fn key_at(&self, at: Point) -> Option<(usize, usize)> {
        self.key_rects()
            .into_iter()
            .find(|(_, _, r)| {
                at.x >= r.x && at.x < r.x + r.w as i32 && at.y >= r.y && at.y < r.y + r.h as i32
            })
            .map(|(row, key, _)| (row, key))
    }

    /// Returns a key of the page shown.
    fn key(&self, (row, key): (usize, usize)) -> Option<&LayoutKey> {
        self.layout.page(self.page).rows.get(row)?.get(key)
    }

    /// Does what a tapped key does.
    ///
    /// # Arguments
    ///
    /// * `at` - The key's row and position in the row.
    /// * `ctx` - Sends the key and posts [`KeyTapped`].
    fn tap(&mut self, at: (usize, usize), ctx: &mut EventCtx) {
        let Some(kind) = self.key(at).map(|key| key.kind.clone()) else {
            return;
        };

        match kind {
            KeyKind::Text(text) => {
                self.type_text(&text, ctx);

                if self.shift == ShiftState::Once {
                    self.show_page(0, ShiftState::Off);
                }
            }
            KeyKind::Space => self.type_text(" ", ctx),
            KeyKind::Backspace => self.press(Key::Backspace, ctx),
            KeyKind::Return => self.press(Key::Return, ctx),
            KeyKind::Tab => self.press(Key::Tab, ctx),
            KeyKind::Shift => {
                let shift_page = self.layout.page_index(SHIFT_PAGE).unwrap_or(0);

                match self.shift {
                    ShiftState::Off => self.show_page(shift_page, ShiftState::Once),
                    ShiftState::Once => self.show_page(shift_page, ShiftState::Locked),
                    ShiftState::Locked => self.show_page(0, ShiftState::Off),
                }
            }
            KeyKind::Symbols => {
                let page = if self.page() == SYMBOLS_PAGE {
                    0
                } else {
                    self.layout.page_index(SYMBOLS_PAGE).unwrap_or(0)
                };

                self.show_page(page, ShiftState::Off);
            }
            KeyKind::Gap => {}
        }
    }

    /// Types text into the focused `Widget`: one character as a physical key types it (the key
    /// press, the text, and the release), longer text as text only.
    fn type_text(&self, text: &str, ctx: &mut EventCtx) {
        let mut chars = text.chars();
        let key = match (chars.next(), chars.next()) {
            (Some(c), None) => {
                let lower = c.to_lowercase().next().unwrap_or(c);
                let modifiers = if lower == c {
                    Modifiers::empty()
                } else {
                    Modifiers::SHIFT
                };

                Some((Key::Char(lower), modifiers))
            }
            _ => None,
        };

        if let Some((key, modifiers)) = key {
            ctx.send_input(InputEvent::KeyDown {
                key,
                modifiers,
                repeat: false,
            });
        }

        ctx.send_input(InputEvent::Text(text.to_string()));

        if let Some((key, modifiers)) = key {
            ctx.send_input(InputEvent::KeyUp { key, modifiers });
        }

        self.report(key.map(|(key, _)| key), Some(text.to_string()), ctx);
    }

    /// Presses and releases a key that types nothing, such as Backspace.
    fn press(&self, key: Key, ctx: &mut EventCtx) {
        let modifiers = Modifiers::empty();

        ctx.send_input(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
        ctx.send_input(InputEvent::KeyUp { key, modifiers });
        self.report(Some(key), None, ctx);
    }

    /// Posts [`KeyTapped`].
    fn report(&self, key: Option<Key>, text: Option<String>, ctx: &mut EventCtx) {
        let tapped = KeyTapped {
            id: self.get_id(),
            key,
            text,
        };

        ctx.post(EventTarget::ApplicationOnly, tapped);
    }

    /// Returns a key's label.
    ///
    /// # Arguments
    ///
    /// * `kind` - What the key does.
    ///
    /// # Returns
    ///
    /// The label.
    fn label(&self, kind: &KeyKind) -> String {
        match kind {
            KeyKind::Text(text) => text.clone(),
            KeyKind::Shift => "Shift".into(),
            KeyKind::Symbols if self.page() == SYMBOLS_PAGE => "ABC".into(),
            KeyKind::Symbols => "?123".into(),
            KeyKind::Backspace => "Back".into(),
            KeyKind::Return => "Return".into(),
            KeyKind::Tab => "Tab".into(),
            KeyKind::Space | KeyKind::Gap => String::new(),
        }
    }

    /// Returns the style of a label.
    ///
    /// # Arguments
    ///
    /// * `label` - The label.
    ///
    /// # Returns
    ///
    /// A larger size for one character than for a word, centered.
    fn text_style(&self, label: &str) -> TextStyle {
        let font = self.style().font.as_ref().map_or_else(
            || {
                let size = if label.chars().count() == 1 {
                    CHARACTER_SIZE
                } else {
                    WORD_SIZE
                };

                Font::default().with_size(size)
            },
            |s| s.font.clone(),
        );

        TextStyle::new(font, Color::BLACK, TextJustify::Center)
    }
}

/// Returns the size of a keyboard for a layout.
///
/// # Arguments
///
/// * `layout` - The layout.
///
/// # Returns
///
/// 48 pixels for each key of its widest row and 46 for each row of its tallest page, less the
/// space after the last, plus the margin.
fn default_size(layout: &KeyboardLayout) -> pushrod::geometry::Size {
    let (units, rows) = layout.extent();
    let width = (units * UNIT).round() as u32;

    size(
        width + 2 * MARGIN - SPACING,
        rows as u32 * ROW + 2 * MARGIN - SPACING,
    )
}

impl Widget for OnscreenKeyboard {
    /// Returns the keyboard's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the keyboard's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Lists the core properties, `layout`, and `follow_focus`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.extend([
            Property::text("layout", self.layout.property_text()),
            Property::bool("follow_focus", self.follow_focus),
        ]);
        list
    }

    /// Sets a property by name; the keyboard's own, or else a core property.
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
    /// Returns [`Error::Property`](pushrod::error::Error::Property) if there is no such property,
    /// the value is the wrong kind, or the layout cannot be read.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "layout" => {
                let layout = KeyboardLayout::from_property(expect_text(name, value)?)?;

                track(self, |w| w.set_layout(layout))
            }
            "follow_focus" => {
                let follow = expect_bool(name, value)?;

                track(self, |w| w.set_follow_focus(follow))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the keyboard to a screen reader: a group named for the page shown.
    ///
    /// # Returns
    ///
    /// A group whose value is the page's name.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group)
            .with_name("On-screen keyboard")
            .with_value(self.page())
    }

    /// Draws the keys of the page shown on the tray: white keys with black borders and labels,
    /// inverted while held, and Shift inverted while on, with a bar under its label while
    /// locked.  Colors set with [`Widget::set_style`] override the keys' fill (`background`), the
    /// labels (`foreground`), and the borders (`border_color`).
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the keyboard.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let paper = appearance.background.unwrap_or(Color::WHITE);
        let ink = appearance.foreground.unwrap_or(Color::BLACK);
        let border = appearance.border_color.unwrap_or(Color::BLACK);
        let bounds = self.get_size();
        let whole = Rect::new(0, 0, bounds.w, bounds.h);

        p.fill(self.get_color());

        for (row, index, rect) in self.key_rects() {
            let Some(key) = self.key((row, index)) else {
                continue;
            };
            let held = self.pressed == Some((row, index)) && self.pressed_inside;
            let shifted = key.kind == KeyKind::Shift && self.shift != ShiftState::Off;
            let (fill, color) = paint::pressed_colors(held || shifted, paper, ink);
            let label = self.label(&key.kind);

            p.fill_rect(rect, fill);
            paint::text(
                p,
                Rect::new(rect.x + 2, rect.y, rect.w.saturating_sub(4), rect.h),
                &self.text_style(&label),
                color,
                &label,
                Truncate::End,
            );

            if key.kind == KeyKind::Shift && self.shift == ShiftState::Locked {
                let bar = rect.w.min(20);

                p.fill_rect(
                    Rect::new(
                        rect.x + ((rect.w - bar) / 2) as i32,
                        rect.y + rect.h as i32 - 7,
                        bar,
                        2,
                    ),
                    color,
                );
            }

            paint::border_rect(p, rect, border, appearance.border_width.unwrap_or(1));
        }

        paint::border_rect(p, whole, border, 1);

        if !self.is_enabled() {
            p.wash(whole, Color::WHITE);
        }
    }

    /// Holds a key down with the left button and taps it when released over it, and shows or
    /// hides the keyboard as the focus moves when it follows the focus.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Sends the keys, posts the keyboard's events, and gives its window position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for a press on a key and its release.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let origin = ctx.origin();
        let local = |at: Point| point(at.x - origin.x, at.y - origin.y);

        match event {
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } if self.is_enabled() => {
                let Some(key) = self.key_at(local(*position)) else {
                    return Propagation::Continue;
                };

                self.pressed = Some(key);
                self.pressed_inside = true;
                self.set_invalidated(true);
                Propagation::Stop
            }
            Event::PointerMoved { position, .. } => {
                if let Some(pressed) = self.pressed {
                    let inside = self.key_at(local(*position)) == Some(pressed);

                    if inside != self.pressed_inside {
                        self.pressed_inside = inside;
                        self.set_invalidated(true);
                    }
                }

                Propagation::Continue
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                position,
                ..
            } => {
                let Some(pressed) = self.pressed else {
                    return Propagation::Continue;
                };

                self.release();

                if self.is_enabled() && self.key_at(local(*position)) == Some(pressed) {
                    self.tap(pressed, ctx);
                }

                Propagation::Stop
            }
            Event::Engine(EngineEvent::FocusChanged { .. }) if self.follow_focus => {
                let hide = !ctx.text_input_wanted();

                if hide != self.is_hidden() {
                    self.release();
                    self.set_hidden(hide);
                }

                Propagation::Continue
            }
            _ => Propagation::Continue,
        }
    }
}
