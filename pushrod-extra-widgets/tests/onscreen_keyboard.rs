// On-screen Keyboard Tests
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

//! Taps the keys of an on-screen keyboard and a numeric keypad in an engine, and checks the text
//! they type into a focused text field, their events, their pages, how they show and hide with
//! the focus, and what they draw.

use std::time::Instant;

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Behavior, Widget, WidgetId};
use pushrod_extra_widgets::onscreen_keyboard::{
    KeyTapped, KeyboardLayout, OnscreenKeyboard, OnscreenKeyboardCallbacks, ShiftState,
};
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::text_field::TextField;

/// What the callbacks reported.
#[derive(Default)]
struct Log {
    /// From `on_key_tap`.
    taps: Vec<KeyTapped>,
    /// How often the field's `on_text_change` ran.
    changes: usize,
    /// How often the field's `on_editing_finished` ran.
    finished: usize,
}

/// The keyboard's left edge in the window.
const LEFT: i32 = 10;

/// The keyboard's top edge in the window.
const TOP: i32 = 80;

/// A window with a text field at (10, 10), a check box at (10, 40), and a keyboard at (10, 80).
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    field: WidgetId,
    check: WidgetId,
    keyboard: WidgetId,
}

impl Fixture {
    /// Builds the window around a keyboard, with the field focused.
    fn new(keyboard: OnscreenKeyboard) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(600, 300), 30);
        let field = engine.add_widget(TextField::new().at(10, 10).size(300, 24));
        let check = engine.add_widget(CheckBox::new("Remember me").at(10, 40));
        let keyboard = engine.add_widget(keyboard.at(LEFT, TOP));

        engine.on_key_tap(keyboard, |log: &mut Log, _ui, tapped| {
            log.taps.push(tapped.clone())
        });
        engine.on_text_change(field, |log: &mut Log, _ui| log.changes += 1);
        engine.on_editing_finished(field, |log: &mut Log, _ui| log.finished += 1);

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(600, 300)),
            log: Log::default(),
            field,
            check,
            keyboard,
        };

        fixture.frame();
        fixture.focus(field);
        fixture
    }

    /// Draws a frame and delivers what it queued.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(Instant::now(), &mut self.log);
    }

    /// Moves the focus, as a click or Tab would, and delivers the focus events.
    fn focus(&mut self, id: WidgetId) {
        self.engine.widgets().set_focus(id);
        self.engine.run_idle(&mut self.log);
        self.frame();
    }

    /// Sends one input event, then runs a frame.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Presses the left button at one point of the window and releases it at another.
    fn press_and_release(&mut self, down: Point, up: Point) {
        self.send(InputEvent::MouseMove { position: down });
        self.send(InputEvent::MouseDown {
            position: down,
            button: MouseButton::Left,
            clicks: 1,
        });
        self.send(InputEvent::MouseMove { position: up });
        self.send(InputEvent::MouseUp {
            position: up,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Taps a key.  See [`key`].
    fn tap(&mut self, row: i32, from: f64, width: f64) {
        let at = key(row, from, width);

        self.press_and_release(at, at);
    }

    /// Returns the field's text.
    fn text(&mut self) -> String {
        let field = self.field;

        self.engine
            .widgets()
            .get_as::<TextField>(field)
            .unwrap()
            .text()
    }

    /// Returns the keyboard.
    fn keyboard(&mut self) -> &mut OnscreenKeyboard {
        let id = self.keyboard;

        self.engine
            .widgets()
            .get_as_mut::<OnscreenKeyboard>(id)
            .unwrap()
    }
}

/// Returns the center of a key of a keyboard of its default size: keys are 48 pixels a key wide
/// with 4 between them, and rows 46 apart, inside a 4-pixel margin.
///
/// # Arguments
///
/// * `row` - The row, from 0.
/// * `from` - How far from the row's left the key starts, in key widths.
/// * `width` - How wide the key is, in key widths.
fn key(row: i32, from: f64, width: f64) -> Point {
    let left = 4.0 + from * 48.0;
    let right = 4.0 + (from + width) * 48.0 - 4.0;

    point(
        LEFT + ((left + right) / 2.0) as i32,
        TOP + 4 + row * 46 + 21,
    )
}

/// The US English letters page: the key widths before each letter.
fn letter(c: char) -> (i32, f64) {
    let rows = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];
    let starts = [0.0, 0.5, 1.25];

    rows.iter()
        .zip(starts)
        .enumerate()
        .find_map(|(row, (keys, start))| {
            keys.find(c).map(|index| (row as i32, start + index as f64))
        })
        .unwrap()
}

/// Taps a letter of the US English keyboard.
fn type_letter(fixture: &mut Fixture, c: char) {
    let (row, from) = letter(c);

    fixture.tap(row, from, 1.0);
}

/// Taps the Shift key at the left of the third row.
fn shift(fixture: &mut Fixture) {
    fixture.tap(2, 0.0, 1.25);
}

#[test]
fn typing_on_the_keyboard_enters_text_in_the_focused_field() {
    let mut fixture = Fixture::new(OnscreenKeyboard::new(KeyboardLayout::us_english()));

    for c in "hello".chars() {
        type_letter(&mut fixture, c);
    }

    // The space bar, then Back.
    fixture.tap(3, 3.0, 7.0);
    type_letter(&mut fixture, 'x');
    fixture.tap(0, 10.0, 1.5);

    assert_eq!(fixture.text(), "hello ");
    // The keyboard takes no focus: the field keeps it.
    assert_eq!(fixture.engine.widgets().focused(), Some(fixture.field));
    assert_eq!(fixture.log.changes, 8);
    assert_eq!(
        fixture.log.taps[0],
        KeyTapped {
            id: fixture.keyboard,
            key: Some(Key::Char('h')),
            text: Some("h".into()),
        }
    );
    assert_eq!(fixture.log.taps[7].key, Some(Key::Backspace));
    assert_eq!(fixture.log.taps[7].text, None);
}

#[test]
fn shift_types_one_capital_and_a_second_tap_locks_it() {
    let mut fixture = Fixture::new(OnscreenKeyboard::new(KeyboardLayout::us_english()));

    shift(&mut fixture);
    assert_eq!(fixture.keyboard().shift_state(), ShiftState::Once);
    assert_eq!(fixture.keyboard().page(), "shift");
    type_letter(&mut fixture, 'h');
    assert_eq!(fixture.keyboard().shift_state(), ShiftState::Off);
    assert_eq!(fixture.keyboard().page(), "letters");
    type_letter(&mut fixture, 'i');

    shift(&mut fixture);
    shift(&mut fixture);
    assert_eq!(fixture.keyboard().shift_state(), ShiftState::Locked);
    type_letter(&mut fixture, 'o');
    type_letter(&mut fixture, 'k');
    shift(&mut fixture);

    assert_eq!(fixture.keyboard().shift_state(), ShiftState::Off);
    assert_eq!(fixture.text(), "HiOK");
    assert_eq!(fixture.log.taps[0].key, Some(Key::Char('h')));
    assert_eq!(fixture.log.taps[0].text.as_deref(), Some("H"));
}

#[test]
fn the_symbols_key_shows_digits_and_punctuation_and_comes_back() {
    let mut fixture = Fixture::new(OnscreenKeyboard::new(KeyboardLayout::us_english()));

    fixture.tap(3, 0.0, 1.5);
    assert_eq!(fixture.keyboard().page(), "symbols");
    // 4, then @ at the start of the second row.
    fixture.tap(0, 3.0, 1.0);
    fixture.tap(1, 0.5, 1.0);
    // The symbols key on the right, now ABC.
    fixture.tap(3, 10.0, 1.5);
    assert_eq!(fixture.keyboard().page(), "letters");
    type_letter(&mut fixture, 'a');

    assert_eq!(fixture.text(), "4@a");
}

#[test]
fn return_and_tab_are_sent_as_keys() {
    let mut fixture = Fixture::new(OnscreenKeyboard::new(KeyboardLayout::us_english()));

    type_letter(&mut fixture, 'a');
    fixture.tap(1, 9.5, 2.0);
    assert_eq!(fixture.log.finished, 1);

    // Tab moves the focus to the check box, as a typed Tab does.
    fixture.tap(3, 1.5, 1.5);
    assert_eq!(fixture.engine.widgets().focused(), Some(fixture.check));
}

#[test]
fn the_keypad_enters_numbers() {
    let mut fixture = Fixture::new(OnscreenKeyboard::new(KeyboardLayout::numeric_keypad()));

    // 7, 0 (two keys wide), the decimal point, 5, then -, 9, and Back.
    fixture.tap(0, 0.0, 1.0);
    fixture.tap(3, 0.0, 2.0);
    fixture.tap(3, 2.0, 1.0);
    fixture.tap(1, 1.0, 1.0);
    fixture.tap(1, 3.0, 1.0);
    fixture.tap(2, 2.0, 1.0);
    fixture.tap(0, 3.0, 1.0);

    assert_eq!(fixture.text(), "70.5-");
    assert_eq!(fixture.keyboard().page(), "digits");
}

#[test]
fn a_key_released_away_from_it_types_nothing() {
    let mut fixture = Fixture::new(OnscreenKeyboard::new(KeyboardLayout::us_english()));

    fixture.press_and_release(key(0, 0.0, 1.0), key(0, 1.0, 1.0));

    assert_eq!(fixture.text(), "");
    assert!(fixture.log.taps.is_empty());
}

#[test]
fn a_disabled_keyboard_types_nothing() {
    let mut keyboard = OnscreenKeyboard::new(KeyboardLayout::us_english());

    keyboard.set_enabled(false);

    let mut fixture = Fixture::new(keyboard);

    type_letter(&mut fixture, 'a');

    assert_eq!(fixture.text(), "");
}

#[test]
fn it_shows_and_hides_with_focus_when_enabled() {
    let mut fixture =
        Fixture::new(OnscreenKeyboard::new(KeyboardLayout::us_english()).follow_focus(true));

    // The field had the focus before the frame that delivered it: the keyboard is shown.
    assert!(!fixture.keyboard().is_hidden());

    fixture.focus(fixture.check);
    assert!(fixture.keyboard().is_hidden());
    // Hidden, it takes no taps.
    type_letter(&mut fixture, 'a');
    assert!(fixture.log.taps.is_empty());

    fixture.focus(fixture.field);
    assert!(!fixture.keyboard().is_hidden());
    type_letter(&mut fixture, 'a');
    assert_eq!(fixture.text(), "a");

    // Not following the focus, it is shown, and stays.
    fixture.keyboard().set_follow_focus(false);
    fixture.focus(fixture.check);
    assert!(!fixture.keyboard().is_hidden());

    // Following it again, it hides until a text editor takes the focus.
    fixture.keyboard().set_follow_focus(true);
    assert!(fixture.keyboard().is_hidden());
}

#[test]
fn a_new_keyboard_is_sized_for_its_layout_and_takes_no_focus() {
    let keyboard = OnscreenKeyboard::new(KeyboardLayout::us_english());
    let keypad = OnscreenKeyboard::new(KeyboardLayout::numeric_keypad());

    assert_eq!(keyboard.get_size(), size(556, 188));
    assert_eq!(keypad.get_size(), size(196, 188));
    assert!(!keyboard.is_focusable());
    assert!(keyboard.behavior().contains(Behavior::NO_FOCUS_ON_PRESS));
    assert_eq!(keyboard.page(), "letters");
    assert!(!keyboard.is_following_focus());

    let mut changed = OnscreenKeyboard::new(KeyboardLayout::us_english());

    changed.set_layout(KeyboardLayout::numeric_keypad());
    assert_eq!(changed.get_size(), size(196, 188));

    let mut sized = OnscreenKeyboard::new(KeyboardLayout::us_english()).size(700, 240);

    sized.set_layout(KeyboardLayout::numeric_keypad());
    assert_eq!(sized.get_size(), size(700, 240));
}

#[test]
fn set_page_shows_a_page_by_name() {
    let mut keyboard = OnscreenKeyboard::new(KeyboardLayout::us_english());

    assert!(keyboard.set_page("shift"));
    assert_eq!(keyboard.shift_state(), ShiftState::Locked);
    assert!(keyboard.set_page("symbols"));
    assert_eq!(keyboard.shift_state(), ShiftState::Off);
    assert!(!keyboard.set_page("emoji"));
    assert_eq!(keyboard.page(), "symbols");
}

#[test]
fn the_keys_are_drawn_white_with_labels_and_shift_inverted_while_on() {
    let mut keyboard = OnscreenKeyboard::new(KeyboardLayout::us_english());
    let labels = |keyboard: &OnscreenKeyboard| {
        let mut painter = RecordingPainter::default();

        keyboard.paint(&mut painter);
        painter
            .calls
            .iter()
            .filter_map(|call| match call {
                PaintCall::Text(_, text, color) => Some((text.clone(), *color)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let drawn = labels(&keyboard);

    assert_eq!(drawn[0], ("q".to_string(), Color::BLACK));
    assert!(drawn.contains(&("Back".to_string(), Color::BLACK)));
    assert!(drawn.contains(&("?123".to_string(), Color::BLACK)));
    assert!(drawn.contains(&("Shift".to_string(), Color::BLACK)));

    keyboard.set_page("shift");

    let drawn = labels(&keyboard);

    assert_eq!(drawn[0], ("Q".to_string(), Color::BLACK));
    assert!(drawn.contains(&("Shift".to_string(), Color::WHITE)));

    keyboard.set_page("symbols");
    assert!(labels(&keyboard).contains(&("ABC".to_string(), Color::BLACK)));
}

#[test]
fn the_layout_and_follow_focus_are_properties() {
    let mut keyboard = OnscreenKeyboard::new(KeyboardLayout::us_english());

    assert!(
        keyboard
            .set_property("layout", &PropertyValue::Text("numeric_keypad".into()))
            .unwrap()
    );
    assert_eq!(keyboard.get_layout(), &KeyboardLayout::numeric_keypad());
    assert!(
        keyboard
            .set_property("follow_focus", &PropertyValue::Bool(true))
            .unwrap()
    );
    assert!(keyboard.is_following_focus());
    assert!(
        keyboard
            .set_property("layout", &PropertyValue::Text("[a]\n{caps}\n".into()))
            .is_err()
    );

    let layout = keyboard
        .properties()
        .into_iter()
        .find(|p| p.name == "layout")
        .unwrap();

    assert_eq!(layout.value, PropertyValue::Text("numeric_keypad".into()));
}
