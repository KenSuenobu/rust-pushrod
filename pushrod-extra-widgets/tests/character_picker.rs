// Character Picker Tests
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

//! Drives a character picker in an engine with the pointer, the wheel, and keys, and checks the
//! grid, the search, the recent characters, the preview, and the events.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::font::Font;
use pushrod::geometry::{Point, Vector, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::layout::LayoutDirection;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::character_picker::{CharacterPicker, CharacterPickerCallbacks};
use pushrod_widgets::choice_button::ChoiceButton;
use pushrod_widgets::scroll_bar::ScrollBar;
use pushrod_widgets::text_field::TextField;

/// Where the picker is in the window.
const AT: Point = Point { x: 10, y: 20 };

/// A window with a character picker.
struct Fixture {
    engine: Engine<String>,
    backend: HeadlessBackend,
    /// The characters inserted.
    text: String,
    picker: WidgetId,
}

impl Fixture {
    /// Builds the window around the picker.
    fn new(widget: CharacterPicker) -> Self {
        let mut engine: Engine<String> = Engine::new(size(640, 480), 30);
        let picker = engine.add_widget(widget.at(AT.x, AT.y));

        engine.on_character_choose(picker, |text: &mut String, _ui, _id, ch| text.push(ch));

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(640, 480)),
            text: String::new(),
            picker,
        };

        fixture.frame();
        fixture
    }

    /// Builds the mockup's picker.
    fn arrows() -> Self {
        Self::new(
            CharacterPicker::new(Font::default())
                .value('→')
                .recent(['—', '…', '•']),
        )
    }

    /// Draws a few frames and delivers what they queued.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.text);
        }
    }

    /// Sends one input event, then runs a few frames.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.text);
        self.frame();
    }

    /// Clicks at a point in the picker's coordinates, for the `clicks`th time in a row.
    fn click(&mut self, x: i32, y: i32, clicks: u8) {
        let position = point(AT.x + x, AT.y + y);
        let button = MouseButton::Left;

        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button,
            clicks,
        });
        self.send(InputEvent::MouseUp {
            position,
            button,
            clicks,
        });
    }

    /// Clicks a cell of the grid, by its column and row in view.
    fn click_cell(&mut self, column: i32, row: i32, clicks: u8) {
        self.click(12 + 34 * column + 17, 48 + 34 * row + 17, clicks);
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
    }

    /// Clicks the search field and types.
    fn search(&mut self, text: &str) {
        self.click(200, 23, 1);
        self.send(InputEvent::Text(text.to_string()));
    }

    /// Returns a part's ID.
    fn part(&mut self, name: &str) -> WidgetId {
        self.engine.widgets().part(self.picker, name).unwrap()
    }

    /// Returns whether a part can be used.
    fn enabled(&mut self, name: &str) -> bool {
        let id = self.part(name);

        self.engine.widgets().get(id).unwrap().is_enabled()
    }

    /// Returns whether a part is hidden.
    fn hidden(&mut self, name: &str) -> bool {
        let id = self.part(name);

        self.engine.widgets().get(id).unwrap().is_hidden()
    }

    /// Returns the block the chooser shows.
    fn block(&mut self) -> Option<String> {
        let id = self.part("blocks");

        self.engine
            .widgets()
            .get_as::<ChoiceButton>(id)
            .unwrap()
            .selected_text()
    }

    /// Returns where the scroll bar is, in rows of the arrows: 14, of which 2 are in view.
    fn rows_scrolled(&mut self) -> f64 {
        let id = self.part("scroll");
        let bar = self.engine.widgets().get_as::<ScrollBar>(id).unwrap();

        bar.get_value() * 12.0
    }

    /// Returns the picker.
    fn picker(&mut self) -> &mut CharacterPicker {
        self.engine
            .widgets()
            .get_as_mut::<CharacterPicker>(self.picker)
            .unwrap()
    }

    /// Returns the character in the preview.
    fn value(&mut self) -> Option<char> {
        self.picker().get_value()
    }

    /// Returns the name and code point in the preview, as told to a screen reader.
    fn described(&mut self) -> String {
        self.picker().accessibility().value.unwrap_or_default()
    }
}

#[test]
fn it_starts_as_in_the_mockup() {
    let mut fixture = Fixture::arrows();

    assert_eq!(fixture.block().as_deref(), Some("Arrows"));
    assert_eq!(fixture.described(), "RIGHTWARDS ARROW U+2192");
    assert!(fixture.enabled("insert"));
    assert!(fixture.text.is_empty());
}

#[test]
fn a_click_previews_and_a_double_click_inserts() {
    let mut fixture = Fixture::arrows();

    fixture.click_cell(2, 1, 1);
    assert_eq!(fixture.value(), Some('⇐'));
    assert_eq!(fixture.text, "");

    fixture.click_cell(2, 1, 2);
    assert_eq!(fixture.text, "⇐");
    assert_eq!(fixture.picker().get_recent(), ['⇐', '—', '…', '•']);

    // A second click on another cell only selects that one.
    fixture.click_cell(0, 0, 2);
    assert_eq!(fixture.value(), Some('←'));
    assert_eq!(fixture.text, "⇐");
}

#[test]
fn the_insert_button_and_return_insert_the_preview() {
    let mut fixture = Fixture::arrows();

    fixture.click(426, 223, 1);
    assert_eq!(fixture.text, "→");

    fixture.click_cell(0, 0, 1);
    fixture.key(Key::Return);
    assert_eq!(fixture.text, "→←");
    assert_eq!(fixture.picker().get_recent(), ['←', '→', '—', '…', '•']);
}

#[test]
fn a_recent_character_can_be_used_again() {
    let mut fixture = Fixture::arrows();

    fixture.click(70 + 30 + 14, 124 + 14, 1);
    assert_eq!(fixture.value(), Some('…'));
    assert_eq!(fixture.described(), "HORIZONTAL ELLIPSIS U+2026");

    fixture.click(70 + 30 + 14, 124 + 14, 2);
    assert_eq!(fixture.text, "…");
    assert_eq!(fixture.picker().get_recent(), ['…', '—', '•']);

    // Between two cells there is nothing to click.
    fixture.click(70 + 29, 124 + 14, 1);
    assert_eq!(fixture.value(), Some('…'));
}

#[test]
fn recent_characters_appear_with_the_first_one_inserted() {
    let mut fixture = Fixture::new(CharacterPicker::new(Font::default()));

    assert!(fixture.hidden("recent"));
    fixture.click_cell(3, 0, 1);
    fixture.key(Key::Char(' '));
    assert_eq!(fixture.text, "£");
    assert!(!fixture.hidden("recent"));
}

#[test]
fn keys_move_in_the_grid_and_scroll_it() {
    let mut fixture = Fixture::arrows();

    fixture.click_cell(0, 0, 1);
    fixture.key(Key::Right);
    assert_eq!(fixture.value(), Some('↑'));
    fixture.key(Key::Down);
    assert_eq!(fixture.value(), Some('↙'));
    fixture.key(Key::End);
    assert_eq!(fixture.value(), Some('⇿'));
    assert_eq!(fixture.rows_scrolled(), 12.0);

    // The last row is in view.
    fixture.click_cell(0, 1, 1);
    assert_eq!(fixture.value(), Some('⇸'));

    fixture.key(Key::Home);
    assert_eq!(fixture.value(), Some('←'));
    assert_eq!(fixture.rows_scrolled(), 0.0);
}

#[test]
fn the_wheel_and_the_scroll_bar_scroll_the_grid() {
    let mut fixture = Fixture::arrows();
    let position = point(AT.x + 30, AT.y + 60);

    fixture.click_cell(2, 0, 1);
    fixture.send(InputEvent::MouseMove { position });
    fixture.send(InputEvent::Wheel {
        delta: point(0, -1),
        precise: Vector { x: 0.0, y: -1.0 },
    });

    // The selection stays, out of view.
    assert_eq!(fixture.value(), Some('→'));
    assert!((fixture.rows_scrolled() - 1.0).abs() < 1e-9);

    // The bar's lower button goes one row on.
    fixture.click(12 + 273 - 1 + 6, 48 + 69 - 4, 1);
    assert!((fixture.rows_scrolled() - 2.0).abs() < 1e-9);

    fixture.click_cell(0, 0, 1);
    assert_eq!(fixture.value(), Some('↚'));
}

#[test]
fn a_search_looks_through_every_block() {
    let mut fixture = Fixture::arrows();

    fixture.search("euro");
    assert_eq!(fixture.block(), None);
    assert_eq!(fixture.value(), Some('₠'));
    assert!(fixture.hidden("scroll"));

    fixture.send(InputEvent::Text(" sign".to_string()));
    assert_eq!(fixture.described(), "EURO SIGN U+20AC");
    fixture.key(Key::Return);
    assert_eq!(fixture.text, "€");
}

#[test]
fn a_search_without_a_match_leaves_nothing_to_insert() {
    let mut fixture = Fixture::arrows();

    fixture.search("zzz");
    assert_eq!(fixture.value(), None);
    assert_eq!(fixture.described(), "");
    assert!(!fixture.enabled("insert"));
    fixture.key(Key::Return);
    fixture.click(426, 223, 1);
    assert_eq!(fixture.text, "");

    // Emptying the field lists the block again.
    fixture.click(200, 23, 1);

    for _ in 0..3 {
        fixture.key(Key::Backspace);
    }

    assert_eq!(fixture.block().as_deref(), Some("Arrows"));
    assert_eq!(fixture.value(), Some('←'));
    assert!(fixture.enabled("insert"));
}

#[test]
fn choosing_a_block_lists_it_and_ends_a_search() {
    let mut fixture = Fixture::arrows();

    fixture.search("euro");
    fixture.click(60, 24, 1);
    // The open list has the keyboard, and Home is its first row.
    fixture.key(Key::Home);
    fixture.key(Key::Return);

    assert_eq!(fixture.block().as_deref(), Some("Latin-1"));
    assert_eq!(fixture.value(), Some('\u{a0}'));

    let search = fixture.part("search");
    let field = fixture
        .engine
        .widgets()
        .get_as::<TextField>(search)
        .unwrap();

    assert_eq!(field.text(), "");
    assert_eq!(fixture.text, "");
}

#[test]
fn setting_a_character_from_code_shows_its_block_and_ends_a_search() {
    let mut fixture = Fixture::arrows();

    fixture.search("euro");
    fixture.picker().set_value('∞');
    fixture.frame();
    assert_eq!(fixture.block().as_deref(), Some("Math"));
    assert_eq!(fixture.described(), "INFINITY U+221E");

    // One it doesn't have changes nothing.
    fixture.picker().set_value('a');
    fixture.frame();
    assert_eq!(fixture.value(), Some('∞'));
    assert_eq!(fixture.text, "");
}

#[test]
fn right_to_left_the_grid_starts_at_the_right() {
    let mut fixture = Fixture::arrows();
    let id = fixture.picker;

    fixture
        .engine
        .widgets()
        .set_widget_direction(id, Some(LayoutDirection::Rtl))
        .unwrap();
    fixture.frame();

    // The first two cells, from the right edge, and the first recent one.
    fixture.click(480 - 12 - 17, 48 + 17, 1);
    assert_eq!(fixture.value(), Some('←'));
    fixture.key(Key::Left);
    assert_eq!(fixture.value(), Some('↑'));
    fixture.click(480 - 70 - 14, 124 + 14, 1);
    assert_eq!(fixture.value(), Some('—'));
}

#[test]
fn a_disabled_picker_ignores_input() {
    let mut fixture = Fixture::arrows();
    let id = fixture.picker;

    fixture
        .engine
        .widgets()
        .get_mut(id)
        .unwrap()
        .set_enabled(false);
    fixture.frame();

    for name in ["blocks", "search", "grid", "scroll", "recent", "insert"] {
        assert!(!fixture.enabled(name), "{name}");
    }

    fixture.click_cell(0, 0, 2);
    fixture.click(426, 223, 1);
    assert_eq!(fixture.value(), Some('→'));
    assert_eq!(fixture.text, "");
}
