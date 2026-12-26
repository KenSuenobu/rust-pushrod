// Accordion Tests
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

//! Tests that drive an accordion through a headless engine, frame by frame, the way
//! `Engine::run` does.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::Composite;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::accordion::{Accordion, AccordionCallbacks};
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::container::Container;

/// What the callbacks saw.
type Log = Vec<usize>;

/// A window with the mockup's accordion at (10, 10), 220 by 176 pixels.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    accordion: WidgetId,
}

impl Fixture {
    /// Builds the window around the accordion.
    fn new(multiple: bool) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(320, 240), 30);
        let accordion = engine.add_widget(
            Accordion::new(["Shapes", "Text", "_Colors", "Layers"])
                .multiple(multiple)
                .at(10, 10)
                .size(220, 176),
        );

        engine.on_section_change(accordion, |log: &mut Log, _ui, _id, index| log.push(index));

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(320, 240)),
            log: Log::new(),
            accordion,
        };

        fixture.frame();
        fixture.frame();
        fixture
    }

    /// Draws a frame and delivers what it queued.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(Instant::now(), &mut self.log);
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    /// Sends one input event, then runs a frame.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Clicks at a window position.
    fn click(&mut self, x: i32, y: i32) {
        let position = point(x, y);

        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
        self.frame();
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
        self.frame();
    }

    /// Returns a part's ID.
    fn part(&mut self, name: &str) -> WidgetId {
        let accordion = self
            .engine
            .widgets()
            .get_as::<Accordion>(self.accordion)
            .unwrap();

        accordion.part(name).unwrap()
    }

    /// Returns a part's top edge and height, relative to the accordion.
    fn place(&mut self, name: &str) -> (i32, u32) {
        let id = self.part(name);
        let widget = self.engine.widgets().get(id).unwrap();

        (widget.get_origin().y, widget.get_size().h)
    }

    /// Returns which sections are open.
    fn open(&mut self) -> Vec<usize> {
        let accordion = self
            .engine
            .widgets()
            .get_as::<Accordion>(self.accordion)
            .unwrap();

        (0..4).filter(|&i| accordion.is_open(i)).collect()
    }

    /// Returns whether a section's content is hidden.
    fn hidden(&mut self, index: usize) -> bool {
        let id = self.part(&format!("section:{index}"));

        self.engine.widgets().get(id).unwrap().is_hidden()
    }

    /// Adds a check box to a section, and returns its ID.
    fn add_box(&mut self, index: usize, y: i32) -> WidgetId {
        let content = self
            .engine
            .widgets()
            .get_as::<Accordion>(self.accordion)
            .unwrap()
            .content(index)
            .unwrap();
        let id = self
            .engine
            .add_child_widget(content, CheckBox::new("Option").at(8, y));

        self.frame();
        self.frame();
        id
    }
}

#[test]
fn the_open_section_fills_the_height_the_headers_leave() {
    let mut fixture = Fixture::new(false);

    assert_eq!(fixture.place("header:0"), (0, 24));
    // The body is 80 pixels, and its container sits inside the one-pixel border.
    assert_eq!(fixture.place("section:0"), (25, 78));
    assert_eq!(fixture.place("header:1"), (104, 24));
    assert_eq!(fixture.place("header:3"), (152, 24));
    assert!(!fixture.hidden(0));
    assert!(fixture.hidden(1));
}

#[test]
fn clicking_a_header_opens_its_section_and_closes_the_other() {
    let mut fixture = Fixture::new(false);

    // The third header, below the open body.
    fixture.click(100, 10 + 128 + 12);

    assert_eq!(fixture.open(), [2]);
    assert_eq!(fixture.log, [2]);
    assert!(fixture.hidden(0));
    assert_eq!(fixture.place("header:2"), (48, 24));
    assert_eq!(fixture.place("section:2"), (73, 78));

    // Clicking the open header leaves it open and reports nothing.
    fixture.click(100, 10 + 60);

    assert_eq!(fixture.open(), [2]);
    assert_eq!(fixture.log, [2]);
}

#[test]
fn multiple_mode_opens_and_closes_sections_independently() {
    let mut fixture = Fixture::new(true);

    fixture.click(100, 10 + 104 + 12);

    assert_eq!(fixture.open(), [0, 1]);
    assert_eq!(fixture.log, [1]);
    // The two open sections share the 80 pixels.
    assert_eq!(fixture.place("section:0"), (25, 38));
    assert_eq!(fixture.place("section:1"), (89, 38));

    fixture.click(100, 10 + 12);

    assert_eq!(fixture.open(), [1]);
    assert_eq!(fixture.log, [1]);
    assert!(fixture.hidden(0));
}

#[test]
fn up_and_down_move_between_headers_and_space_and_return_open() {
    let mut fixture = Fixture::new(false);
    let headers: Vec<WidgetId> = (0..4)
        .map(|i| fixture.part(&format!("header:{i}")))
        .collect();

    assert!(fixture.engine.widgets().set_focus(headers[0]));

    fixture.key(Key::Up);
    assert_eq!(fixture.engine.widgets().focused(), Some(headers[0]));

    fixture.key(Key::Down);
    assert_eq!(fixture.engine.widgets().focused(), Some(headers[1]));
    assert_eq!(fixture.open(), [0]);

    fixture.key(Key::Return);
    assert_eq!(fixture.open(), [1]);

    fixture.key(Key::Down);
    fixture.key(Key::Char(' '));
    assert_eq!(fixture.open(), [2]);

    fixture.key(Key::Down);
    fixture.key(Key::Down);
    assert_eq!(fixture.engine.widgets().focused(), Some(headers[3]));

    fixture.key(Key::Up);
    assert_eq!(fixture.engine.widgets().focused(), Some(headers[2]));
    assert_eq!(fixture.log, [1, 2]);
}

#[test]
fn a_mnemonic_opens_its_section() {
    let mut fixture = Fixture::new(false);

    fixture.send(InputEvent::KeyDown {
        key: Key::Char('c'),
        modifiers: Modifiers::ALT,
        repeat: false,
    });
    fixture.frame();

    assert_eq!(fixture.open(), [2]);
}

#[test]
fn a_section_scrolls_content_that_does_not_fit() {
    let mut fixture = Fixture::new(false);

    fixture.add_box(0, 8);
    fixture.add_box(0, 200);

    let section = fixture.part("section:0");
    let container = fixture
        .engine
        .widgets()
        .get_as::<Container>(section)
        .unwrap();

    assert!(container.content_size().h > 200);
    // The scroll bar takes its width from the viewport.
    assert!(container.viewport().w < 218);
}

#[test]
fn focus_leaves_a_section_that_closes() {
    let mut fixture = Fixture::new(false);
    let check_box = fixture.add_box(0, 8);
    let header = fixture.part("header:0");

    assert!(fixture.engine.widgets().set_focus(check_box));

    fixture
        .engine
        .widgets()
        .get_as_mut::<Accordion>(fixture.accordion)
        .unwrap()
        .set_open(1, true);
    fixture.frame();

    assert_eq!(fixture.engine.widgets().focused(), Some(header));
    assert!(fixture.log.is_empty());
}

#[test]
fn a_disabled_accordion_opens_nothing_until_enabled_again() {
    let mut fixture = Fixture::new(false);
    let set_enabled = |fixture: &mut Fixture, enabled| {
        fixture
            .engine
            .widgets()
            .get_mut(fixture.accordion)
            .unwrap()
            .set_enabled(enabled);
        fixture.frame();
    };

    set_enabled(&mut fixture, false);
    fixture.click(100, 10 + 128 + 12);
    fixture.send(InputEvent::KeyDown {
        key: Key::Char('c'),
        modifiers: Modifiers::ALT,
        repeat: false,
    });
    fixture.frame();

    assert_eq!(fixture.open(), [0]);
    assert!(fixture.log.is_empty());

    set_enabled(&mut fixture, true);
    fixture.click(100, 10 + 128 + 12);

    assert_eq!(fixture.open(), [2]);
    assert_eq!(fixture.log, [2]);
}

#[test]
fn sections_and_open_are_properties() {
    let mut fixture = Fixture::new(false);
    let widgets = fixture.engine.widgets();
    let accordion = widgets.get_as_mut::<Accordion>(fixture.accordion).unwrap();
    let text = |value: &str| PropertyValue::Text(value.to_string());

    assert!(
        !accordion
            .set_property("sections", &text("Shapes\nText\n_Colors\nLayers"))
            .unwrap()
    );
    assert!(
        accordion
            .set_property("sections", &text("A\nB\nC\nD"))
            .unwrap()
    );
    // The parts are made: sections can be renamed, not added or removed.
    assert!(accordion.set_property("sections", &text("A")).is_err());
    assert!(
        accordion
            .set_property("open", &PropertyValue::Int(4))
            .is_err()
    );
    assert!(
        accordion
            .set_property("open", &PropertyValue::Int(-1))
            .unwrap()
    );
    assert!((0..4).all(|i| !accordion.is_open(i)));

    let mut unadded = Accordion::new(["A"]);

    assert!(unadded.set_property("sections", &text("A\nB")).unwrap());
    assert!(
        unadded
            .set_property("open", &PropertyValue::Int(1))
            .unwrap()
    );
    assert!(unadded.is_open(1) && !unadded.is_open(0));
}

#[test]
fn closing_and_leaving_multiple_mode_keeps_one_section_open() {
    let mut accordion = Accordion::new(["A", "B", "C"]).multiple(true).open(2);

    assert!(accordion.is_open(0) && accordion.is_open(2));
    assert!(
        accordion
            .set_property("multiple", &PropertyValue::Bool(false))
            .unwrap()
    );
    assert!(accordion.is_open(0) && !accordion.is_open(2));

    accordion.set_open(0, false);
    accordion.set_open(9, true);

    assert!((0..10).all(|i| !accordion.is_open(i)));
    assert_eq!(accordion.content(0), None);
}

#[test]
fn an_accordion_with_no_room_or_no_sections_does_not_fail() {
    let mut fixture = Fixture::new(false);

    fixture
        .engine
        .widgets()
        .get_mut(fixture.accordion)
        .unwrap()
        .set_size(size(220, 40));
    fixture.frame();

    assert!(fixture.hidden(0));

    fixture
        .engine
        .add_widget(Accordion::new(Vec::<String>::new()));
    fixture.frame();
}
