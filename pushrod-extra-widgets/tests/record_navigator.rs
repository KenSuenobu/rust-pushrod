// Record Navigator Tests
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

//! Tests that drive a record navigator through a headless engine, frame by frame, the way
//! `Engine::run` does: input is dispatched, the frame is drawn, and the queued events reach the
//! callbacks.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::record_navigator::{
    RecordCommand, RecordNavigator, RecordNavigatorCallbacks, RecordSource,
};

/// Where the bar is in the window.
const AT: Point = Point { x: 10, y: 10 };

/// The left edge of each button from the bar's left edge, in button order: the groups share
/// borders and sit twelve pixels apart, as in the mockup.
const LEFTS: [i32; 8] = [0, 29, 58, 87, 129, 158, 187, 216];

/// The commands in button order, left to right.
const ORDER: [RecordCommand; 8] = [
    RecordCommand::First,
    RecordCommand::Previous,
    RecordCommand::Next,
    RecordCommand::Last,
    RecordCommand::Add,
    RecordCommand::Delete,
    RecordCommand::Save,
    RecordCommand::Cancel,
];

/// Three records, and whether an edit is pending.
struct Records {
    at: usize,
    editing: bool,
    ran: Vec<RecordCommand>,
}

impl RecordSource for Records {
    fn allows(&self, command: RecordCommand) -> bool {
        match command {
            RecordCommand::First | RecordCommand::Previous => self.at > 0,
            RecordCommand::Next | RecordCommand::Last => self.at < 2,
            RecordCommand::Add | RecordCommand::Delete => !self.editing,
            RecordCommand::Save | RecordCommand::Cancel => self.editing,
        }
    }

    fn run(&mut self, command: RecordCommand) {
        self.ran.push(command);

        match command {
            RecordCommand::First => self.at = 0,
            RecordCommand::Previous => self.at -= 1,
            RecordCommand::Next => self.at += 1,
            RecordCommand::Last => self.at = 2,
            RecordCommand::Add => self.editing = true,
            RecordCommand::Save | RecordCommand::Cancel => self.editing = false,
            RecordCommand::Delete => {}
        }
    }
}

/// A window holding a bar at (10, 10), with what its callback reported.
struct Fixture {
    engine: Engine<Vec<String>>,
    backend: HeadlessBackend,
    log: Vec<String>,
    bar: WidgetId,
    records: Rc<RefCell<Records>>,
}

impl Fixture {
    /// Builds the window with a bar over three records, at the first, and draws it.
    fn new() -> Self {
        let mut engine: Engine<Vec<String>> = Engine::new(size(300, 80), 30);
        let records = Rc::new(RefCell::new(Records {
            at: 0,
            editing: false,
            ran: Vec::new(),
        }));
        let bar = engine.add_widget(RecordNavigator::new(records.clone()).at(AT.x, AT.y));

        engine.on_record_command(bar, |log: &mut Vec<String>, _ui, _id, command| {
            log.push(format!("{command:?}"));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(300, 80)),
            log: Vec::new(),
            bar,
            records,
        };

        fixture.frame();
        fixture
    }

    /// Draws a few frames and delivers what they queued.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.log);
        }
    }

    /// Returns the bar.
    fn bar(&mut self) -> &mut RecordNavigator {
        self.engine
            .widgets()
            .get_as_mut::<RecordNavigator>(self.bar)
            .unwrap()
    }

    /// Returns the middle of a button, in window coordinates.
    ///
    /// # Arguments
    ///
    /// * `command` - The button's command.
    fn button(command: RecordCommand) -> Point {
        let n = ORDER.iter().position(|&c| c == command).unwrap();

        point(AT.x + LEFTS[n] + 15, AT.y + 13)
    }

    /// Clicks a button.
    ///
    /// # Arguments
    ///
    /// * `command` - The button's command.
    fn click(&mut self, command: RecordCommand) {
        let position = Self::button(command);

        self.engine
            .dispatch(InputEvent::MouseMove { position }, &mut self.log);

        for event in [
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
            self.engine.dispatch(event, &mut self.log);
            self.frame();
        }
    }

    /// Presses a key.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    fn key(&mut self, key: Key) {
        self.engine.dispatch(
            InputEvent::KeyDown {
                key,
                modifiers: Modifiers::empty(),
                repeat: false,
            },
            &mut self.log,
        );
        self.frame();
    }
}

#[test]
fn buttons_are_enabled_from_the_models_state() {
    let mut fixture = Fixture::new();

    // At the first record, with no edit pending.
    for (command, enabled) in [
        (RecordCommand::First, false),
        (RecordCommand::Previous, false),
        (RecordCommand::Next, true),
        (RecordCommand::Last, true),
        (RecordCommand::Add, true),
        (RecordCommand::Delete, true),
        (RecordCommand::Save, false),
        (RecordCommand::Cancel, false),
    ] {
        assert_eq!(
            fixture.bar().is_command_enabled(command),
            enabled,
            "{command:?}"
        );
    }
}

#[test]
fn each_button_calls_the_model_and_the_callback() {
    let mut fixture = Fixture::new();

    fixture.click(RecordCommand::Next);
    fixture.click(RecordCommand::Last);
    fixture.click(RecordCommand::Previous);
    fixture.click(RecordCommand::First);
    fixture.click(RecordCommand::Add);
    fixture.click(RecordCommand::Save);
    fixture.click(RecordCommand::Delete);
    fixture.click(RecordCommand::Add);
    fixture.click(RecordCommand::Cancel);

    let expected = [
        RecordCommand::Next,
        RecordCommand::Last,
        RecordCommand::Previous,
        RecordCommand::First,
        RecordCommand::Add,
        RecordCommand::Save,
        RecordCommand::Delete,
        RecordCommand::Add,
        RecordCommand::Cancel,
    ];

    assert_eq!(fixture.records.borrow().ran, expected);
    assert_eq!(
        fixture.log,
        expected.map(|c| format!("{c:?}")).to_vec(),
        "one event per command, in order"
    );
}

#[test]
fn the_buttons_follow_the_model_after_a_command() {
    let mut fixture = Fixture::new();

    fixture.click(RecordCommand::Add);

    assert!(fixture.bar().is_command_enabled(RecordCommand::Save));
    assert!(fixture.bar().is_command_enabled(RecordCommand::Cancel));
    assert!(!fixture.bar().is_command_enabled(RecordCommand::Add));
    assert!(!fixture.bar().is_command_enabled(RecordCommand::Delete));
}

#[test]
fn a_disabled_button_does_nothing() {
    let mut fixture = Fixture::new();

    fixture.click(RecordCommand::First);
    fixture.click(RecordCommand::Save);

    assert!(fixture.records.borrow().ran.is_empty());
    assert!(fixture.log.is_empty());
}

#[test]
fn a_change_made_elsewhere_shows_after_refresh() {
    let mut fixture = Fixture::new();

    fixture.records.borrow_mut().at = 2;
    fixture.bar().refresh();

    assert!(fixture.bar().is_command_enabled(RecordCommand::First));
    assert!(!fixture.bar().is_command_enabled(RecordCommand::Next));
}

#[test]
fn releasing_outside_the_button_runs_nothing() {
    let mut fixture = Fixture::new();
    let inside = Fixture::button(RecordCommand::Next);

    fixture
        .engine
        .dispatch(InputEvent::MouseMove { position: inside }, &mut fixture.log);
    fixture.engine.dispatch(
        InputEvent::MouseDown {
            position: inside,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut fixture.log,
    );
    fixture.engine.dispatch(
        InputEvent::MouseUp {
            position: point(200, 60),
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut fixture.log,
    );
    fixture.frame();

    assert!(fixture.records.borrow().ran.is_empty());
}

#[test]
fn the_keyboard_moves_the_outline_over_enabled_buttons_and_presses_one() {
    let mut fixture = Fixture::new();

    assert!(fixture.engine.widgets().set_focus(fixture.bar));

    // The outline starts on the first enabled button, Next; Right goes to Last, Space presses it.
    fixture.key(Key::Right);
    fixture.key(Key::Char(' '));
    assert_eq!(fixture.records.borrow().ran, [RecordCommand::Last]);

    // Now at the last record: Home goes to the first enabled button, First; Return presses it.
    fixture.key(Key::Home);
    fixture.key(Key::Return);
    assert_eq!(
        fixture.records.borrow().ran,
        [RecordCommand::Last, RecordCommand::First]
    );
    assert_eq!(fixture.log, ["Last", "First"]);
}

#[test]
fn resting_on_a_button_shows_its_name_as_the_tooltip() {
    let mut fixture = Fixture::new();

    fixture.engine.dispatch(
        InputEvent::MouseMove {
            position: Fixture::button(RecordCommand::Add),
        },
        &mut fixture.log,
    );
    assert_eq!(fixture.bar().tooltip(), "Add a record");

    fixture.engine.dispatch(
        InputEvent::MouseMove {
            // The gap between the two groups.
            position: point(AT.x + 122, AT.y + 13),
        },
        &mut fixture.log,
    );
    assert_eq!(fixture.bar().tooltip(), "");
}
