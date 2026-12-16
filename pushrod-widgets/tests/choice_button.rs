// Pushrod Widgets
// Choice button tests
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

//! Tests for the `ChoiceButton`: the pop-up list (opening over the selected option, choosing
//! with the mouse and the keyboard, closing without a change), cycle mode (forward and back),
//! the parts, properties, painting, and `SelectionChanged`.

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::error::Error;
use pushrod::event::{EngineEvent, Event};
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::choice_button::{ChoiceButton, ChoiceMode, LIST_PART};
use pushrod_widgets::menu::{Menu, MenuItem};

/// What the callbacks saw, in order.
type Log = Vec<String>;

/// A 400 by 300 window with a pop-up choice ("Small", "Medium" selected, "Large") at (60, 100),
/// a cycle choice ("Left", "Center", "Right") at (60, 150), and a button at (300, 250).
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    popup: WidgetId,
    cycle: WidgetId,
    button: WidgetId,
}

impl Fixture {
    /// Builds the window and draws the first frame.
    fn new() -> Self {
        let mut engine: Engine<Log> = Engine::new(size(400, 300), 60);
        let popup = engine.add_widget(
            ChoiceButton::new(["Small", "Medium", "Large"])
                .select(1)
                .at(60, 100)
                .size(140, 24),
        );
        let cycle = engine.add_widget(
            ChoiceButton::new(["Left", "Center", "Right"])
                .mode(ChoiceMode::Cycle)
                .at(60, 150)
                .size(110, 24),
        );
        let button = engine.add_widget(Button::new("Other").at(300, 250).size(80, 24));

        engine.on_event(|log: &mut Log, _, event| match event {
            Event::SelectionChanged { id } => log.push(format!("selection {id}")),
            Event::Engine(EngineEvent::MenuOpened { id, .. }) => log.push(format!("opened {id}")),
            Event::Engine(EngineEvent::MenuClosed { id }) => log.push(format!("closed {id}")),
            Event::Clicked { id, .. } => log.push(format!("clicked {id}")),
            _ => {}
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(400, 300)),
            log: Log::new(),
            popup,
            cycle,
            button,
        };

        fixture.frame();
        fixture.log.clear();
        fixture
    }

    /// Draws frames and delivers the events they queue, until the widgets have settled.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.run_idle(&mut self.log);
        }
    }

    /// Sends an input event, then draws.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// The middle of a widget, in window coordinates.
    fn middle(&mut self, id: WidgetId) -> Point {
        let origin = self.engine.widgets().absolute_origin(id);
        let size = self.engine.widgets().get(id).unwrap().get_size();

        point(origin.x + size.w as i32 / 2, origin.y + size.h as i32 / 2)
    }

    /// Moves the pointer to a point and presses the left button there.
    fn press_at(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Moves the pointer to a point and releases the left button there.
    fn release_at(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Presses the left button at the middle of a widget.
    fn press(&mut self, id: WidgetId) {
        let position = self.middle(id);

        self.press_at(position);
    }

    /// Clicks the middle of a widget.
    fn click(&mut self, id: WidgetId) {
        let position = self.middle(id);

        self.press_at(position);
        self.release_at(position);
    }

    /// Clicks the middle of a widget with Shift held.
    fn shift_click(&mut self, id: WidgetId) {
        self.send(InputEvent::ModifiersChanged(Modifiers::SHIFT));
        self.click(id);
        self.send(InputEvent::ModifiersChanged(Modifiers::empty()));
    }

    /// Presses a key with modifiers.
    fn key_with(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.key_with(key, Modifiers::empty());
    }

    /// Gives a widget the keyboard focus.
    fn focus(&mut self, id: WidgetId) {
        assert!(self.engine.widgets().set_focus(id));
        self.frame();
    }

    /// The choice button with an ID.
    fn choice(&mut self, id: WidgetId) -> &ChoiceButton {
        self.engine.widgets().get_as::<ChoiceButton>(id).unwrap()
    }

    /// The list of a choice button.
    fn list(&mut self, id: WidgetId) -> WidgetId {
        self.choice(id).list()
    }

    /// Row `index` of a choice button's list.
    fn row(&mut self, id: WidgetId, index: usize) -> WidgetId {
        self.choice(id).items()[index]
    }

    /// Whether a choice button's list is open (and so shown).
    fn is_open(&mut self, id: WidgetId) -> bool {
        let list = self.list(id);
        let open = self.engine.widgets().is_popup_open(list);

        assert_eq!(
            self.engine.widgets().get(list).unwrap().is_hidden(),
            !open,
            "a list is shown exactly while it is open"
        );
        assert_eq!(self.choice(id).is_open(), open);
        open
    }

    /// The highlighted row of a choice button's list.
    fn active(&mut self, id: WidgetId) -> Option<WidgetId> {
        let list = self.list(id);

        self.engine
            .widgets()
            .get_as::<Menu>(list)
            .unwrap()
            .active_item()
    }

    /// The selected index of a choice button.
    fn selected(&mut self, id: WidgetId) -> Option<usize> {
        self.choice(id).selected()
    }

    /// Returns and clears the log.
    fn take_log(&mut self) -> Log {
        std::mem::take(&mut self.log)
    }
}

/// The value of one of a widget's properties.
fn property(widget: &dyn Widget, name: &str) -> Option<PropertyValue> {
    widget
        .properties()
        .into_iter()
        .find(|p| p.name == name)
        .map(|p| p.value)
}

/// Paints a choice button into a recording painter.
fn painted(choice: &ChoiceButton) -> Vec<PaintCall> {
    let mut p = RecordingPainter::default();

    choice.paint(&mut p);
    p.calls
}

/// The text calls of a painting: each string and its color.
fn texts(calls: &[PaintCall]) -> Vec<(String, Color)> {
    calls
        .iter()
        .filter_map(|call| match call {
            PaintCall::Text(_, text, color) => Some((text.clone(), *color)),
            _ => None,
        })
        .collect()
}

#[test]
fn it_starts_closed_with_the_selected_option_shown() {
    let mut f = Fixture::new();

    assert!(!f.is_open(f.popup));
    assert!(!f.is_open(f.cycle));
    assert_eq!(f.selected(f.popup), Some(1));
    assert_eq!(f.choice(f.popup).selected_text().as_deref(), Some("Medium"));
    assert_eq!(f.selected(f.cycle), Some(0));
    assert_eq!(f.choice(f.cycle).get_mode(), ChoiceMode::Cycle);
    assert!(f.log.is_empty(), "building reports no selection change");
}

#[test]
fn the_parts_are_named_and_retrievable() {
    let mut f = Fixture::new();
    let list = f.list(f.popup);
    let rows = f.choice(f.popup).items();
    let cache = f.engine.widgets();

    assert_eq!(cache.part(f.popup, LIST_PART), Some(list));
    assert_eq!(cache.part(list, "item:0"), Some(rows[0]));
    assert_eq!(rows.len(), 3);
    assert_eq!(
        cache.get_as::<MenuItem>(rows[2]).unwrap().get_text(),
        "Large"
    );

    let parts =
        pushrod::composite::TypedParts::typed_parts(cache.get_as::<ChoiceButton>(f.popup).unwrap());

    assert_eq!(parts.list, list);
    assert_eq!(parts.items, rows);
}

#[test]
fn pressing_opens_the_list_with_the_selected_option_under_the_pointer() {
    let mut f = Fixture::new();
    let medium = f.row(f.popup, 1);
    let list = f.list(f.popup);
    let pointer = f.middle(f.popup);

    f.press_at(pointer);

    assert!(f.is_open(f.popup));
    assert_eq!(f.active(f.popup), Some(medium));
    assert!(
        f.engine
            .widgets()
            .get_as::<MenuItem>(medium)
            .unwrap()
            .is_highlighted()
    );

    // The selected row's middle is on the button's middle, so under the pointer.
    assert_eq!(f.middle(medium).y, pointer.y);

    // The list is as wide as the button, and lines up with it.
    let list_at = f.engine.widgets().absolute_origin(list);

    assert_eq!(list_at.x, 60);
    assert!(f.engine.widgets().get(list).unwrap().get_size().w >= 140);
    assert_eq!(f.take_log(), vec![format!("opened {list}")]);
}

#[test]
fn a_click_leaves_the_list_open_and_clicking_an_option_chooses_it() {
    let mut f = Fixture::new();
    let large = f.row(f.popup, 2);
    let list = f.list(f.popup);

    f.click(f.popup);

    assert!(
        f.is_open(f.popup),
        "a click without a drag keeps the list open"
    );
    assert_eq!(f.selected(f.popup), Some(1));

    f.take_log();
    f.click(large);

    assert!(!f.is_open(f.popup));
    assert_eq!(f.selected(f.popup), Some(2));
    assert_eq!(f.choice(f.popup).selected_text().as_deref(), Some("Large"));

    let log = f.take_log();

    assert!(log.contains(&format!("closed {list}")));
    assert_eq!(
        log.iter()
            .filter(|line| line.starts_with("selection"))
            .count(),
        1
    );
    assert!(log.contains(&format!("selection {}", f.popup)));
}

#[test]
fn press_drag_release_chooses_the_option_under_the_release() {
    let mut f = Fixture::new();
    let small = f.row(f.popup, 0);

    f.press(f.popup);

    let target = f.middle(small);

    f.release_at(target);

    assert!(!f.is_open(f.popup));
    assert_eq!(f.selected(f.popup), Some(0));
    assert_eq!(f.take_log().last(), Some(&format!("selection {}", f.popup)));
}

#[test]
fn choosing_the_selected_option_again_reports_no_change() {
    let mut f = Fixture::new();
    let medium = f.row(f.popup, 1);

    f.click(f.popup);
    f.click(medium);

    assert!(!f.is_open(f.popup));
    assert_eq!(f.selected(f.popup), Some(1));
    assert!(
        !f.take_log()
            .iter()
            .any(|line| line.starts_with("selection"))
    );
}

#[test]
fn a_press_outside_closes_the_list_without_a_change() {
    let mut f = Fixture::new();

    f.click(f.popup);
    f.click(f.button);

    assert!(!f.is_open(f.popup));
    assert_eq!(f.selected(f.popup), Some(1));

    let log = f.take_log();

    assert!(!log.iter().any(|line| line.starts_with("selection")));
    assert!(
        log.contains(&format!("clicked {}", f.button)),
        "the press still lands"
    );
}

#[test]
fn pressing_the_button_again_closes_the_list() {
    let mut f = Fixture::new();

    // Wider than the list's least width, so part of the button is not covered... the list is
    // as wide as the button, so press the button where the list does not reach: below it.
    f.engine
        .widgets()
        .get_as_mut::<ChoiceButton>(f.popup)
        .unwrap()
        .set_size(size(140, 80));
    f.frame();
    f.click(f.popup);
    assert!(f.is_open(f.popup));

    let below = point(70, 100 + 78);

    f.press_at(below);
    f.release_at(below);

    assert!(!f.is_open(f.popup));
}

#[test]
fn escape_closes_the_list_without_a_change() {
    let mut f = Fixture::new();

    f.click(f.popup);
    f.key(Key::Escape);

    assert!(!f.is_open(f.popup));
    assert_eq!(f.selected(f.popup), Some(1));
    assert!(
        !f.take_log()
            .iter()
            .any(|line| line.starts_with("selection"))
    );
}

#[test]
fn the_keyboard_opens_the_list_and_chooses_an_option() {
    let mut f = Fixture::new();
    let medium = f.row(f.popup, 1);
    let large = f.row(f.popup, 2);

    f.focus(f.popup);
    f.key(Key::Char(' '));

    assert!(f.is_open(f.popup));
    assert_eq!(f.active(f.popup), Some(medium));

    f.key(Key::Down);
    assert_eq!(f.active(f.popup), Some(large));

    f.take_log();
    f.key(Key::Return);

    assert!(!f.is_open(f.popup));
    assert_eq!(f.selected(f.popup), Some(2));
    assert!(f.take_log().contains(&format!("selection {}", f.popup)));

    // Up and Down open it too.
    f.key(Key::Up);
    assert!(f.is_open(f.popup));
    f.key(Key::Escape);
    f.key(Key::Down);
    assert!(f.is_open(f.popup));
}

#[test]
fn an_option_mnemonic_chooses_it_while_the_list_is_open() {
    let mut engine: Engine<Log> = Engine::new(size(400, 300), 60);
    let choice = engine.add_widget(ChoiceButton::new(["_Red", "_Green", "_Blue"]).at(20, 20));
    let mut backend = HeadlessBackend::new(size(400, 300));
    let mut log = Log::new();

    assert_eq!(
        engine
            .widgets()
            .get_as::<ChoiceButton>(choice)
            .unwrap()
            .texts(),
        ["Red", "Green", "Blue"]
    );

    ChoiceButton::show_list(engine.widgets(), choice).unwrap();

    for event in [
        InputEvent::KeyDown {
            key: Key::Char('b'),
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        InputEvent::Exposed,
    ] {
        engine.dispatch(event, &mut log);

        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
            engine.run_idle(&mut log);
        }
    }

    let button = engine.widgets().get_as::<ChoiceButton>(choice).unwrap();

    assert_eq!(button.selected(), Some(2));
    assert!(!button.is_open());
}

#[test]
fn cycle_mode_advances_on_each_click_and_wraps_around() {
    let mut f = Fixture::new();

    for (expected, text) in [(1, "Center"), (2, "Right"), (0, "Left")] {
        f.click(f.cycle);

        assert_eq!(f.selected(f.cycle), Some(expected));
        assert_eq!(f.choice(f.cycle).selected_text().as_deref(), Some(text));
        assert!(!f.is_open(f.cycle), "cycle mode never opens the list");
        assert_eq!(f.take_log(), vec![format!("selection {}", f.cycle)]);
    }
}

#[test]
fn cycle_mode_goes_back_on_shift_click() {
    let mut f = Fixture::new();

    f.shift_click(f.cycle);
    assert_eq!(f.selected(f.cycle), Some(2));

    f.shift_click(f.cycle);
    assert_eq!(f.selected(f.cycle), Some(1));
    assert_eq!(
        f.take_log(),
        vec![
            format!("selection {}", f.cycle),
            format!("selection {}", f.cycle)
        ]
    );
}

#[test]
fn cycle_mode_is_drawn_pressed_while_held_and_a_release_outside_does_nothing() {
    let mut f = Fixture::new();

    f.press(f.cycle);
    assert!(f.choice(f.cycle).is_pressed());
    assert_eq!(painted(f.choice(f.cycle))[0], PaintCall::Fill(Color::BLACK));

    f.release_at(point(390, 10));

    assert!(!f.choice(f.cycle).is_pressed());
    assert_eq!(f.selected(f.cycle), Some(0));
    assert!(f.take_log().is_empty());
}

#[test]
fn cycle_mode_follows_the_keyboard() {
    let mut f = Fixture::new();

    f.focus(f.cycle);
    f.key(Key::Char(' '));
    assert_eq!(f.selected(f.cycle), Some(1));

    f.key_with(Key::Char(' '), Modifiers::SHIFT);
    assert_eq!(f.selected(f.cycle), Some(0));

    f.key(Key::Up);
    assert_eq!(f.selected(f.cycle), Some(2));

    f.key(Key::Down);
    assert_eq!(f.selected(f.cycle), Some(0));

    f.key(Key::Right);
    assert_eq!(f.selected(f.cycle), Some(1));

    f.key(Key::Left);
    assert_eq!(f.selected(f.cycle), Some(0));
    assert_eq!(f.take_log().len(), 6);
    assert!(!f.is_open(f.cycle));
}

#[test]
fn options_can_be_added_inserted_and_removed_and_the_selection_follows_its_row() {
    let mut f = Fixture::new();
    let popup = f.popup;

    let tiny = ChoiceButton::insert_item(f.engine.widgets(), popup, 0, "Tiny").unwrap();
    let huge = ChoiceButton::add_item(f.engine.widgets(), popup, "Huge").unwrap();
    f.frame();

    assert_eq!(f.choice(popup).items()[0], tiny);
    assert_eq!(f.choice(popup).items()[4], huge);
    assert_eq!(
        f.choice(popup).texts(),
        ["Tiny", "Small", "Medium", "Large", "Huge"]
    );
    assert_eq!(f.selected(popup), Some(2), "still Medium");
    assert!(f.take_log().is_empty());

    // Removing an option before the selection keeps the selection.
    ChoiceButton::remove_item(f.engine.widgets(), popup, 0).unwrap();
    f.frame();
    assert_eq!(f.choice(popup).selected_text().as_deref(), Some("Medium"));
    assert!(f.take_log().is_empty());

    // Removing the selected option selects the one in its place, and reports it.
    ChoiceButton::remove_item(f.engine.widgets(), popup, 1).unwrap();
    f.frame();
    assert_eq!(f.choice(popup).selected_text().as_deref(), Some("Large"));
    assert_eq!(f.take_log(), vec![format!("selection {popup}")]);

    assert!(matches!(
        ChoiceButton::remove_item(f.engine.widgets(), popup, 9),
        Err(Error::Composite { .. })
    ));
}

#[test]
fn removing_every_option_selects_nothing_and_adding_one_selects_it() {
    let mut engine: Engine<()> = Engine::new(size(400, 300), 60);
    let choice = engine.add_widget(ChoiceButton::new(["Only"]));

    ChoiceButton::remove_item(engine.widgets(), choice, 0).unwrap();

    let button = engine.widgets().get_as::<ChoiceButton>(choice).unwrap();

    assert_eq!(button.selected(), None);
    assert_eq!(button.selected_text(), None);
    assert!(button.items().is_empty());

    ChoiceButton::add_item(engine.widgets(), choice, "New").unwrap();

    let button = engine.widgets().get_as::<ChoiceButton>(choice).unwrap();

    assert_eq!(button.selected(), Some(0));
    assert_eq!(button.selected_text().as_deref(), Some("New"));
}

#[test]
fn an_empty_choice_button_selects_nothing() {
    let empty: [&str; 0] = [];
    let choice = ChoiceButton::new(empty).select(0);

    assert_eq!(choice.selected(), None);
    assert!(texts(&painted(&choice)).is_empty());
}

#[test]
fn part_changes_on_something_that_is_not_a_choice_button_are_errors() {
    let mut f = Fixture::new();
    let button = f.button;
    let cache = f.engine.widgets();

    assert!(matches!(
        ChoiceButton::add_item(cache, button, "x"),
        Err(Error::Composite { .. })
    ));
    assert!(matches!(
        ChoiceButton::add_item(cache, 999, "x"),
        Err(Error::UnknownWidget { id: 999 })
    ));
    assert!(matches!(
        ChoiceButton::set_item_text(cache, f.popup, 7, "x"),
        Err(Error::Composite { .. })
    ));
    assert!(ChoiceButton::show_list(cache, button).is_err());
}

#[test]
fn every_part_can_be_restyled() {
    let mut f = Fixture::new();
    let popup = f.popup;
    let medium = f.row(popup, 1);
    let large = f.row(popup, 2);

    ChoiceButton::set_item_text(f.engine.widgets(), popup, 1, "Regular").unwrap();
    f.frame();

    assert_eq!(f.choice(popup).selected_text().as_deref(), Some("Regular"));
    assert_eq!(
        texts(&painted(f.choice(popup))),
        vec![("Regular".to_string(), Color::BLACK)]
    );

    {
        let row = f.engine.widgets().get_as_mut::<MenuItem>(large).unwrap();

        row.set_font_color(Color::RGB(200, 0, 0));
        row.set_color(Color::RGB(250, 250, 200));
    }

    let mut p = RecordingPainter::default();

    f.engine
        .widgets()
        .get_as::<MenuItem>(large)
        .unwrap()
        .paint(&mut p);

    assert_eq!(p.calls[0], PaintCall::Fill(Color::RGB(250, 250, 200)));
    assert_eq!(
        texts(&p.calls),
        vec![("Large".to_string(), Color::RGB(200, 0, 0))]
    );
    assert_eq!(
        f.engine
            .widgets()
            .get_as::<MenuItem>(medium)
            .unwrap()
            .get_text(),
        "Regular"
    );

    let button = f
        .engine
        .widgets()
        .get_as_mut::<ChoiceButton>(popup)
        .unwrap();

    button.set_font_color(Color::RGB(0, 0, 200));
    assert_eq!(
        texts(&painted(button)),
        vec![("Regular".to_string(), Color::RGB(0, 0, 200))]
    );
}

#[test]
fn the_popup_face_has_a_frame_text_and_down_arrow_and_the_cycle_face_a_circle() {
    let mut popup = ChoiceButton::new(["Medium"]);

    popup.set_size(size(140, 24));

    let calls = painted(&popup);

    assert_eq!(calls[0], PaintCall::Fill(Color::WHITE));
    assert_eq!(texts(&calls), vec![("Medium".to_string(), Color::BLACK)]);
    // The arrow's widest row: 9 pixels at 18 from the right edge.
    assert!(calls.iter().any(|call| matches!(
        call,
        PaintCall::FillRect(rect, Color::BLACK) if rect.x == 122 && rect.w == 9 && rect.h == 1
    )));
    // The light inner frame.
    assert!(calls.iter().any(|call| matches!(
        call,
        PaintCall::Rect(rect, color) if rect.x == 2 && *color == Color::RGB(200, 200, 200)
    ) || matches!(
        call,
        PaintCall::FillRect(rect, color) if rect.x == 2 && *color == Color::RGB(200, 200, 200)
    )));

    let mut cycle = ChoiceButton::new(["Left"]).mode(ChoiceMode::Cycle);

    cycle.set_size(size(110, 24));

    let calls = painted(&cycle);

    assert_eq!(texts(&calls), vec![("Left".to_string(), Color::BLACK)]);
    assert!(!calls.iter().any(|call| matches!(
        call,
        PaintCall::FillRect(rect, Color::BLACK) if rect.x == 92 && rect.w == 9 && rect.h == 1
    )));
}

#[test]
fn the_list_stays_inside_the_window() {
    let mut engine: Engine<Log> = Engine::new(size(400, 300), 60);
    let low = engine.add_widget(
        ChoiceButton::new(["One", "Two", "Three", "Four"])
            .select(0)
            .at(20, 280)
            .size(120, 20),
    );
    let high = engine.add_widget(
        ChoiceButton::new(["One", "Two", "Three", "Four"])
            .select(3)
            .at(200, 0)
            .size(120, 20),
    );

    for choice in [low, high] {
        ChoiceButton::show_list(engine.widgets(), choice).unwrap();

        let list = engine
            .widgets()
            .get_as::<ChoiceButton>(choice)
            .unwrap()
            .list();
        let at = engine.widgets().absolute_origin(list);
        let height = engine.widgets().get(list).unwrap().get_size().h as i32;

        assert!(at.y >= 0, "the top is inside the window");
        assert!(at.y + height <= 300, "the bottom is inside the window");

        engine.widgets().close_popups();
    }
}

#[test]
fn set_selected_reports_a_change_once() {
    let mut f = Fixture::new();
    let popup = f.popup;

    f.engine
        .widgets()
        .get_as_mut::<ChoiceButton>(popup)
        .unwrap()
        .set_selected(Some(0));
    f.frame();

    assert_eq!(f.selected(popup), Some(0));
    assert_eq!(f.take_log(), vec![format!("selection {popup}")]);

    f.engine
        .widgets()
        .get_as_mut::<ChoiceButton>(popup)
        .unwrap()
        .set_selected(Some(0));
    f.frame();
    assert!(f.take_log().is_empty());

    f.engine
        .widgets()
        .get_as_mut::<ChoiceButton>(popup)
        .unwrap()
        .set_selected(Some(42));
    f.frame();
    assert_eq!(
        f.selected(popup),
        None,
        "an index past the end selects nothing"
    );
}

#[test]
fn on_selection_change_runs_with_the_new_selection() {
    let mut engine: Engine<Vec<Option<usize>>> = Engine::new(size(400, 300), 60);
    let choice = engine.add_widget(
        ChoiceButton::new(["A", "B"])
            .mode(ChoiceMode::Cycle)
            .at(10, 10)
            .size(100, 24),
    );
    let mut backend = HeadlessBackend::new(size(400, 300));
    let mut seen = Vec::new();

    engine.on_selection_change(choice, move |seen, ui| {
        seen.push(
            ui.widgets()
                .get_as::<ChoiceButton>(choice)
                .and_then(ChoiceButton::selected),
        );
    });
    engine.widgets().draw_loop(&mut backend);

    let position = point(50, 20);

    for event in [
        InputEvent::MouseMove { position },
        InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
    ] {
        engine.dispatch(event, &mut seen);
        engine.widgets().draw_loop(&mut backend);
        engine.run_idle(&mut seen);
    }

    assert_eq!(seen, vec![Some(1)]);
}

#[test]
fn selected_and_mode_are_properties() {
    let mut f = Fixture::new();
    let popup = f.popup;
    let button = f
        .engine
        .widgets()
        .get_as_mut::<ChoiceButton>(popup)
        .unwrap();

    assert_eq!(property(button, "selected"), Some(PropertyValue::Int(1)));
    assert_eq!(
        property(button, "mode"),
        Some(PropertyValue::Text("popup".to_string()))
    );
    assert_eq!(
        button.set_property("selected", &PropertyValue::Int(2)),
        Ok(true)
    );
    assert_eq!(button.selected(), Some(2));
    assert_eq!(
        button.set_property("mode", &PropertyValue::Text("cycle".to_string())),
        Ok(true)
    );
    assert_eq!(button.get_mode(), ChoiceMode::Cycle);
    assert!(
        button
            .set_property("selected", &PropertyValue::Int(3))
            .is_err()
    );
    assert!(
        button
            .set_property("mode", &PropertyValue::Text("wheel".to_string()))
            .is_err()
    );
    assert_eq!(
        button.set_property("selected", &PropertyValue::Int(-1)),
        Ok(true)
    );
    assert_eq!(button.selected(), None);
}

#[test]
fn switching_to_cycle_mode_closes_the_list() {
    let mut f = Fixture::new();
    let popup = f.popup;

    f.click(popup);
    assert!(f.is_open(popup));

    f.engine
        .widgets()
        .get_as_mut::<ChoiceButton>(popup)
        .unwrap()
        .set_mode(ChoiceMode::Cycle);
    f.frame();

    assert!(!f.is_open(popup));
}
