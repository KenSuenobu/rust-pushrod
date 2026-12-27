// Shortcut Field Tests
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

//! Drives shortcut fields in an engine with the pointer and keys, and checks their values, events,
//! the actions they hold back, and what they draw.

use std::time::Instant;

use pushrod::action::{Action, Shortcut};
use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::shortcut_field::{ShortcutField, ShortcutFieldCallbacks};

/// What the application heard: combinations reported, and actions triggered.
#[derive(Default)]
struct Log {
    changes: Vec<Option<Shortcut>>,
    opened: u32,
}

/// Returns Ctrl with a letter.
fn ctrl(letter: char) -> Shortcut {
    Shortcut::new(Key::Char(letter), Modifiers::CTRL)
}

/// A window with a Save field, another field after it, and an Open action on Ctrl+O.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    field: WidgetId,
}

impl Fixture {
    /// Builds the window, with the field holding Ctrl+S and rejecting Ctrl+O.
    fn new() -> Self {
        let mut engine: Engine<Log> = Engine::new(size(320, 160), 30);
        let field = engine.add_widget(
            ShortcutField::new()
                .value(Some(ctrl('s')))
                .conflicts(|combo| (*combo == ctrl('o')).then(|| "Open".to_string()))
                .at(80, 20),
        );

        engine.add_widget(ShortcutField::new().at(80, 100));

        let open = engine.add_action(Action::new("Open").shortcut(ctrl('o')));

        engine.on_action(open, |log: &mut Log, _ui| log.opened += 1);
        engine.on_shortcut_change(field, |log: &mut Log, _ui, _id, combo| {
            log.changes.push(combo);
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(320, 160)),
            log: Log::default(),
            field,
        };

        fixture.frame();
        fixture
    }

    /// Draws a frame and delivers what it queued.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.log);
        }
    }

    /// Sends one input event, then runs a frame.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Presses a key.
    fn press(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
    }

    /// Clicks the field's box.
    fn click(&mut self) {
        let position = point(120, 32);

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
    }

    /// Returns the field.
    fn field(&mut self) -> &ShortcutField {
        self.engine
            .widgets()
            .get_as::<ShortcutField>(self.field)
            .unwrap()
    }

    /// Returns the texts the field draws, and whether it draws the recording ring.
    fn drawn(&mut self) -> (Vec<String>, bool) {
        let mut painter = RecordingPainter::default();

        self.field().paint(&mut painter);

        let texts = painter
            .calls
            .iter()
            .filter_map(|call| match call {
                PaintCall::Text(_, text, _) => Some(text.clone()),
                _ => None,
            })
            .collect();
        let ring = painter
            .calls
            .iter()
            .any(|call| *call == PaintCall::Rect(Rect::new(0, 0, 164, 26), Color::BLACK));

        (texts, ring)
    }
}

#[test]
fn a_click_records_the_next_combination_with_its_modifiers() {
    let mut fixture = Fixture::new();

    assert_eq!(fixture.drawn(), (vec!["Ctrl+S".to_string()], false));

    fixture.click();
    assert_eq!(fixture.drawn(), (vec!["Press keys…".to_string()], true));

    let held = Modifiers::CTRL | Modifiers::SHIFT;

    // The modifier keys arrive as keys with no name.
    fixture.press(Key::Other(0x4000_00e0), Modifiers::CTRL);
    fixture.press(Key::Other(0x4000_00e1), held);
    assert_eq!(fixture.drawn(), (vec!["Ctrl+Shift+…".to_string()], true));
    assert!(fixture.log.changes.is_empty());

    fixture.press(Key::Char('s'), held | Modifiers::CAPS_LOCK);

    let combo = Shortcut::new(Key::Char('s'), held);

    assert_eq!(fixture.field().get_value(), Some(combo));
    assert_eq!(fixture.log.changes, [Some(combo)]);
    assert_eq!(fixture.drawn(), (vec!["Ctrl+Shift+S".to_string()], false));
}

#[test]
fn releasing_a_modifier_takes_it_from_the_text() {
    let mut fixture = Fixture::new();

    fixture.click();
    fixture.press(Key::Other(0x4000_00e0), Modifiers::CTRL);
    fixture.send(InputEvent::KeyUp {
        key: Key::Other(0x4000_00e0),
        modifiers: Modifiers::empty(),
    });

    assert_eq!(fixture.drawn().0, ["Press keys…"]);
}

#[test]
fn escape_cancels_and_backspace_clears() {
    let mut fixture = Fixture::new();

    fixture.click();
    fixture.press(Key::Escape, Modifiers::empty());
    assert_eq!(fixture.drawn(), (vec!["Ctrl+S".to_string()], false));
    assert!(fixture.log.changes.is_empty());

    fixture.click();
    fixture.press(Key::Backspace, Modifiers::empty());
    assert_eq!(fixture.field().get_value(), None);
    assert_eq!(fixture.log.changes, [None]);

    // Clearing an empty field changes nothing.
    fixture.press(Key::Backspace, Modifiers::empty());
    assert_eq!(fixture.log.changes, [None]);
}

#[test]
fn a_combination_in_use_is_rejected_inline_and_runs_no_action() {
    let mut fixture = Fixture::new();

    fixture.click();
    fixture.press(Key::Char('o'), Modifiers::CTRL);

    assert_eq!(
        fixture.drawn(),
        (vec!["Ctrl+O".to_string(), "Used by Open".to_string()], true)
    );
    assert_eq!(fixture.field().get_value(), Some(ctrl('s')));
    assert_eq!(fixture.field().accessibility().description, "Used by Open");
    assert_eq!((fixture.log.changes.len(), fixture.log.opened), (0, 0));

    // Letting go of the keys, the letter first, leaves the message up.
    fixture.send(InputEvent::KeyUp {
        key: Key::Char('o'),
        modifiers: Modifiers::CTRL,
    });
    fixture.send(InputEvent::KeyUp {
        key: Key::Other(0x4000_00e0),
        modifiers: Modifiers::empty(),
    });
    assert_eq!(fixture.drawn().0, ["Ctrl+O", "Used by Open"]);

    // It goes on recording, so the next one is taken.
    fixture.press(Key::Char('k'), Modifiers::CTRL);
    assert_eq!(fixture.log.changes, [Some(ctrl('k'))]);
    assert_eq!(fixture.drawn().0, ["Ctrl+K"]);
}

#[test]
fn shortcuts_run_again_once_recording_ends() {
    let mut fixture = Fixture::new();

    fixture.click();
    fixture.press(Key::Escape, Modifiers::empty());
    fixture.press(Key::Char('o'), Modifiers::CTRL);

    assert_eq!(fixture.log.opened, 1);
    assert_eq!(fixture.field().get_value(), Some(ctrl('s')));
}

#[test]
fn tab_moves_the_focus_and_focus_starts_recording() {
    let mut fixture = Fixture::new();

    fixture.press(Key::Tab, Modifiers::empty());
    assert!(fixture.field().captures_shortcuts());

    fixture.press(Key::Tab, Modifiers::empty());
    assert!(!fixture.field().captures_shortcuts());
    assert!(fixture.log.changes.is_empty());
}

#[test]
fn return_and_space_start_recording_again_and_can_be_recorded() {
    let mut fixture = Fixture::new();

    fixture.click();
    fixture.press(Key::F(5), Modifiers::empty());
    fixture.press(Key::Return, Modifiers::empty());
    assert!(fixture.field().captures_shortcuts());

    fixture.press(Key::Char(' '), Modifiers::empty());
    assert_eq!(fixture.drawn().0, ["Space"]);
}

#[test]
fn a_disabled_field_does_not_record() {
    let mut fixture = Fixture::new();

    fixture.click();
    fixture
        .engine
        .widgets()
        .get_mut(fixture.field)
        .unwrap()
        .set_enabled(false);
    fixture.frame();
    fixture.press(Key::Char('k'), Modifiers::CTRL);

    assert_eq!(fixture.field().get_value(), Some(ctrl('s')));
    assert!(!fixture.field().captures_shortcuts());
}
