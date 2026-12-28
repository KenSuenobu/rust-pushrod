// Sent input tests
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

//! Keys and text a `Widget` sends with `EventCtx::send_input`, as an on-screen keyboard does,
//! reach the focused `Widget` as typed ones do, and `EventCtx::text_input_wanted` says when a
//! text editor has the focus.

use pushrod::action::{Action, Shortcut};
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::paint::Painter;
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use std::cell::RefCell;
use std::rc::Rc;

/// What the `Widget`s saw, in order.
type Log = Rc<RefCell<Vec<String>>>;

/// A focusable text editor that records the keys and text it receives, and emits `ValueChanged`
/// for each text.
struct Editor {
    core: WidgetCore,
    log: Log,
    /// Sends a key back for every key it receives, to check that sending cannot loop.
    echo: bool,
}

impl Widget for Editor {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, _p: &mut dyn Painter) {}

    fn accepts_text_input(&self) -> bool {
        true
    }

    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let mut log = self.log.borrow_mut();

        match event {
            Event::KeyPressed { key, modifiers, .. } => {
                log.push(format!("down {key:?} {modifiers:?}"));

                if self.echo {
                    ctx.send_input(InputEvent::KeyDown {
                        key: *key,
                        modifiers: *modifiers,
                        repeat: false,
                    });
                }
            }
            Event::KeyReleased { key, .. } => log.push(format!("up {key:?}")),
            Event::TextEntered { text, .. } => {
                log.push(format!("text {text}"));
                ctx.emit(Event::ValueChanged { id: self.get_id() });
            }
            _ => {}
        }

        Propagation::Continue
    }
}

/// A button that takes no focus and, when pressed, sends what it holds.
struct Typer {
    core: WidgetCore,
    sends: Vec<InputEvent>,
}

impl Widget for Typer {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, _p: &mut dyn Painter) {}

    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if let Event::PointerPressed { .. } = event {
            for input in &self.sends {
                ctx.send_input(input.clone());
            }

            return Propagation::Stop;
        }

        Propagation::Continue
    }
}

/// A `Widget` that records `EventCtx::text_input_wanted` each time the focus changes.
struct Watcher {
    core: WidgetCore,
    seen: Rc<RefCell<Vec<bool>>>,
}

impl Widget for Watcher {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, _p: &mut dyn Painter) {}

    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if let Event::Engine(EngineEvent::FocusChanged { .. }) = event {
            self.seen.borrow_mut().push(ctx.text_input_wanted());
        }

        Propagation::Continue
    }
}

/// A window with a focused editor at (0, 0) and a typer at (0, 40), both 20 by 20.
struct Fixture {
    engine: Engine<usize>,
    changes: usize,
    log: Log,
    editor: WidgetId,
}

impl Fixture {
    /// Builds the window; the typer sends `sends` when pressed.
    fn new(sends: Vec<InputEvent>, echo: bool) -> Self {
        let mut engine: Engine<usize> = Engine::new(size(100, 100), 30);
        let log = Log::default();
        let mut core = WidgetCore::new(point(0, 0), size(20, 20));

        core.set_event_mask(EventMask::ALL);

        let editor = engine.add_widget(Editor {
            core,
            log: log.clone(),
            echo,
        });

        focusable(&mut engine, editor);
        let mut core = WidgetCore::new(point(0, 40), size(20, 20));

        core.set_event_mask(EventMask::ALL);
        engine.add_widget(Typer { core, sends });
        engine.on_value_change(editor, |changes: &mut usize, _ui| *changes += 1);
        engine.widgets().set_focus(editor);

        Self {
            engine,
            changes: 0,
            log,
            editor,
        }
    }

    /// Presses and releases the left button over the typer.
    fn press_typer(&mut self) {
        for down in [true, false] {
            let position = point(5, 45);
            let event = if down {
                InputEvent::MouseDown {
                    position,
                    button: MouseButton::Left,
                    clicks: 1,
                }
            } else {
                InputEvent::MouseUp {
                    position,
                    button: MouseButton::Left,
                    clicks: 1,
                }
            };

            self.engine.dispatch(event, &mut self.changes);
        }
    }
}

/// Lets a `Widget` take the focus.
fn focusable<S>(engine: &mut Engine<S>, id: WidgetId) {
    engine
        .widgets()
        .get_mut(id)
        .unwrap()
        .set_behavior(Behavior::FOCUSABLE);
}

/// The key press, text, and release a physical `a` key sends.
fn typed_a() -> Vec<InputEvent> {
    vec![
        InputEvent::KeyDown {
            key: Key::Char('a'),
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        InputEvent::Text("a".into()),
        InputEvent::KeyUp {
            key: Key::Char('a'),
            modifiers: Modifiers::empty(),
        },
    ]
}

#[test]
fn sent_keys_and_text_reach_the_focused_widget_in_order_and_its_events_reach_the_callbacks() {
    let mut fixture = Fixture::new(typed_a(), false);

    fixture.press_typer();

    assert_eq!(
        *fixture.log.borrow(),
        ["down Char('a') Modifiers(0x0)", "text a", "up Char('a')"]
    );
    // The typer takes no focus, so the editor keeps it.
    assert_eq!(fixture.engine.widgets().focused(), Some(fixture.editor));
    assert_eq!(fixture.changes, 1);
}

#[test]
fn only_key_presses_releases_and_text_can_be_sent() {
    let mut fixture = Fixture::new(
        vec![
            InputEvent::Quit,
            InputEvent::MouseDown {
                position: point(5, 5),
                button: MouseButton::Left,
                clicks: 1,
            },
            InputEvent::Text("b".into()),
        ],
        false,
    );

    fixture.press_typer();

    assert!(fixture.engine.is_running());
    assert_eq!(*fixture.log.borrow(), ["text b"]);
}

#[test]
fn a_sent_key_triggers_a_shortcut_as_a_typed_one_does() {
    let mut fixture = Fixture::new(
        vec![InputEvent::KeyDown {
            key: Key::Char('s'),
            modifiers: Modifiers::CTRL,
            repeat: false,
        }],
        false,
    );
    let runs = Rc::new(RefCell::new(0));
    let counted = runs.clone();
    let save = fixture
        .engine
        .add_action(Action::new("Save").shortcut(Shortcut::new(Key::Char('s'), Modifiers::CTRL)));

    fixture
        .engine
        .on_action(save, move |_state, _ui| *counted.borrow_mut() += 1);
    fixture.press_typer();

    assert_eq!(*runs.borrow(), 1);
    // The shortcut takes the key, as it takes a typed one.
    assert!(fixture.log.borrow().is_empty());
}

#[test]
fn a_widget_that_sends_a_key_for_every_key_stops_after_sixty_four() {
    let mut fixture = Fixture::new(typed_a()[..1].to_vec(), true);

    fixture.press_typer();

    // The typer's key, then the editor's echoes, until the budget runs out.
    assert_eq!(fixture.log.borrow().len(), 64);
}

#[test]
fn text_input_wanted_tells_whether_the_new_focus_takes_text() {
    let mut engine: Engine = Engine::new(size(100, 100), 30);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut core = WidgetCore::new(point(0, 0), size(20, 20));

    core.set_event_mask(EventMask::ALL);

    let editor = engine.add_widget(Editor {
        core,
        log: Log::default(),
        echo: false,
    });
    let mut core = WidgetCore::new(point(0, 40), size(20, 20));

    core.set_event_mask(EventMask::ALL);

    let watcher = engine.add_widget(Watcher {
        core,
        seen: seen.clone(),
    });

    focusable(&mut engine, editor);
    focusable(&mut engine, watcher);

    engine.widgets().set_focus(editor);
    engine.run_idle(&mut ());
    engine.widgets().set_focus(watcher);
    engine.run_idle(&mut ());

    assert_eq!(*seen.borrow(), [true, false]);
}
