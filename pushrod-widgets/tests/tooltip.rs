// Tooltip tests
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

//! Tests for tooltips: when they appear and hide, where they go, and how they look.  Time is
//! driven by hand through `Engine::advance`, so nothing waits.

use pushrod::action::Action;
use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::event::EngineEvent;
use pushrod::form::writer::FormWriter;
use pushrod::geometry::{Rect, Vector, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::layout::Row;
use pushrod::registry::PropertyValue;
use pushrod::root_widget::RootWidget;
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::tooltip::{Tooltip, TooltipExt};
use std::time::{Duration, Instant};

/// The engine events seen: `(shown, widget)`.
type Log = Vec<(bool, WidgetId)>;

/// A window with tooltips on and a Save button, as in the mockup.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    tip: WidgetId,
    save: WidgetId,
    now: Instant,
}

impl Fixture {
    /// A 320 by 200 window.
    fn new() -> Self {
        Self::sized(320, 200)
    }

    /// A window of the given size.
    fn sized(w: u32, h: u32) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(w, h), 30);
        let tip = engine.enable_tooltips().unwrap();
        let mut button = Button::new("Save").at(20, 20).size(70, 26);

        button.set_tooltip("Save the current file");

        let save = engine.add_widget(button);

        engine.on_engine_event(|log, _ui, event| match event {
            EngineEvent::TooltipShown { id } => log.push((true, *id)),
            EngineEvent::TooltipHidden { id } => log.push((false, *id)),
            _ => {}
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(w, h)),
            log: Vec::new(),
            tip,
            save,
            now: Instant::now(),
        };

        fixture.draw();
        fixture
    }

    /// Draws a frame.
    fn draw(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    /// Delivers one input event.
    fn input(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
    }

    /// Moves the pointer.
    fn move_to(&mut self, x: i32, y: i32) {
        self.input(InputEvent::MouseMove {
            position: point(x, y),
        });
    }

    /// Lets time pass, then draws.
    fn wait(&mut self, millis: u64) {
        self.now += Duration::from_millis(millis);
        self.engine.advance(self.now, &mut self.log);
        self.draw();
    }

    /// Moves the pointer and rests there for longer than the delay.
    fn rest_at(&mut self, x: i32, y: i32) {
        self.move_to(x, y);
        self.wait(0);
        self.wait(600);
    }

    /// The widget whose tooltip is on screen.
    fn owner(&mut self) -> Option<WidgetId> {
        self.engine.widgets().tooltip_owner()
    }

    /// Where the box is on screen, if it is.
    fn bounds(&mut self) -> Option<Rect> {
        let cache = self.engine.widgets();

        cache.tooltip_owner()?;
        cache.visible_rect(self.tip)
    }

    /// The text in the box.
    fn text(&mut self) -> String {
        self.engine
            .widgets()
            .get_as::<Tooltip>(self.tip)
            .unwrap()
            .text()
            .to_string()
    }
}

#[test]
fn it_appears_after_the_delay_and_not_before() {
    let mut f = Fixture::new();

    f.move_to(78, 34);
    f.wait(0);
    f.wait(599);
    assert_eq!(f.owner(), None);
    assert!(f.engine.widgets().get(f.tip).unwrap().is_hidden());

    f.wait(1);
    assert_eq!(f.owner(), Some(f.save));
    assert_eq!(f.text(), "Save the current file");
    assert_eq!(f.log, vec![(true, f.save)]);
}

#[test]
fn it_is_placed_below_the_pointer_inside_the_window() {
    let mut f = Fixture::new();

    f.rest_at(78, 34);

    let bounds = f.bounds().unwrap();

    assert_eq!((bounds.x, bounds.y), (60, 58));
    assert!(bounds.h >= 20);
    assert!(bounds.x + bounds.w as i32 <= 320);
}

#[test]
fn moving_hides_it_and_a_new_rest_shows_it_again() {
    let mut f = Fixture::new();

    f.rest_at(78, 34);
    f.move_to(79, 34);
    assert_eq!(f.owner(), None);
    assert!(f.engine.widgets().get(f.tip).unwrap().is_hidden());

    f.wait(0);
    f.wait(600);
    assert_eq!(f.owner(), Some(f.save));
    assert_eq!(f.log, vec![(true, f.save), (false, f.save), (true, f.save)]);
}

#[test]
fn a_move_to_the_same_place_is_not_a_move() {
    let mut f = Fixture::new();

    f.rest_at(78, 34);
    f.move_to(78, 34);

    assert_eq!(f.owner(), Some(f.save));
    assert_eq!(f.log.len(), 1);
}

#[test]
fn moving_restarts_the_delay() {
    let mut f = Fixture::new();

    f.move_to(78, 34);
    f.wait(0);
    f.wait(400);
    f.move_to(70, 30);
    f.wait(0);
    f.wait(400);

    assert_eq!(f.owner(), None);
}

#[test]
fn presses_keys_and_scrolling_hide_it_until_the_pointer_moves() {
    let inputs = [
        InputEvent::MouseDown {
            position: point(78, 34),
            button: MouseButton::Left,
            clicks: 1,
        },
        InputEvent::KeyDown {
            key: Key::Escape,
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        InputEvent::Text("a".to_string()),
        InputEvent::Wheel {
            delta: point(0, 1),
            precise: Vector { x: 0.0, y: 1.0 },
        },
        InputEvent::FocusChanged(false),
        InputEvent::Resized(size(320, 200)),
    ];

    for input in inputs {
        let mut f = Fixture::new();

        f.rest_at(78, 34);
        f.input(input.clone());
        assert_eq!(f.owner(), None, "{input:?}");
        assert_eq!(f.log.last(), Some(&(false, f.save)), "{input:?}");

        f.wait(2000);
        assert_eq!(f.owner(), None, "{input:?} then rest");
    }
}

#[test]
fn a_press_while_waiting_stops_the_wait() {
    let mut f = Fixture::new();

    f.move_to(78, 34);
    f.wait(0);
    f.input(InputEvent::MouseDown {
        position: point(78, 34),
        button: MouseButton::Left,
        clicks: 1,
    });
    f.wait(2000);

    assert_eq!(f.owner(), None);
    assert!(f.log.is_empty());
}

#[test]
fn a_shortcut_hides_it() {
    let mut f = Fixture::new();
    let action = f
        .engine
        .add_action(Action::new("Find").shortcut(pushrod::action::Shortcut::new(
            Key::Escape,
            Modifiers::empty(),
        )));

    f.rest_at(78, 34);
    f.input(InputEvent::KeyDown {
        key: Key::Escape,
        modifiers: Modifiers::empty(),
        repeat: false,
    });

    assert!(f.engine.widgets().tooltip_owner().is_none(), "{action:?}");
}

#[test]
fn nothing_shows_without_text_or_without_tooltips_turned_on() {
    let mut f = Fixture::new();

    f.rest_at(200, 150);
    assert_eq!(f.owner(), None);
    assert!(f.log.is_empty());

    let mut engine: Engine<Log> = Engine::new(size(320, 200), 30);
    let mut button = Button::new("Save").at(20, 20).size(70, 26);
    let mut log = Log::new();

    button.set_tooltip("Save the current file");
    engine.add_widget(button);
    engine.dispatch(
        InputEvent::MouseMove {
            position: point(30, 30),
        },
        &mut log,
    );

    let start = Instant::now();

    engine.advance(start, &mut log);
    engine.advance(start + Duration::from_secs(2), &mut log);
    assert_eq!(engine.widgets().tooltip_owner(), None);
}

#[test]
fn an_action_supplies_the_text() {
    let mut f = Fixture::new();
    let open = f
        .engine
        .add_widget(Button::new("Open").at(100, 20).size(70, 26));
    let action = f
        .engine
        .add_action(Action::new("Open").tooltip("Open a file"));

    assert!(f.engine.bind_widget(action, open));
    f.draw();
    f.rest_at(130, 30);

    assert_eq!(f.owner(), Some(open));
    assert_eq!(f.text(), "Open a file");
}

#[test]
fn a_parent_tooltip_covers_its_children() {
    let mut f = Fixture::new();
    let mut panel = Panel::new().at(100, 80).size(100, 60);

    panel.set_tooltip("The tools");

    let panel = f.engine.add_widget(panel);

    f.engine
        .widgets()
        .add_child(panel, Box::new(Button::new("Cut").at(10, 10).size(50, 20)));
    f.draw();
    f.rest_at(120, 100);

    assert_eq!(f.owner(), Some(panel));
}

#[test]
fn a_disabled_widget_still_explains_itself() {
    let mut f = Fixture::new();

    f.engine
        .widgets()
        .get_mut(f.save)
        .unwrap()
        .set_enabled(false);
    f.rest_at(78, 34);

    assert_eq!(f.owner(), Some(f.save));
}

#[test]
fn a_widget_behind_a_dialog_shows_none_and_one_inside_it_does() {
    let mut f = Fixture::new();
    let mut ok = Button::new("OK").at(10, 10).size(50, 20);

    ok.set_tooltip("Close the dialog");

    let dialog = f.engine.add_widget(Panel::new().at(100, 80).size(150, 80));
    let ok = f.engine.widgets().add_child(dialog, Box::new(ok));

    f.engine.widgets().open_modal(dialog).unwrap();
    f.draw();
    f.rest_at(78, 34);
    assert_eq!(f.owner(), None);

    f.rest_at(120, 100);
    assert_eq!(f.owner(), Some(ok));
}

#[test]
fn it_hides_when_its_widget_goes_or_changes_its_text() {
    for change in [0, 1, 2] {
        let mut f = Fixture::new();

        f.rest_at(78, 34);

        let cache = f.engine.widgets();

        match change {
            0 => cache.get_mut(f.save).unwrap().set_hidden(true),
            1 => cache.get_mut(f.save).unwrap().set_tooltip("Other"),
            _ => {
                cache.remove(f.save).unwrap();
            }
        }

        f.wait(16);
        assert_eq!(f.owner(), None, "change {change}");
        assert_eq!(f.log.last(), Some(&(false, f.save)), "change {change}");
    }
}

#[test]
fn removing_the_box_turns_tooltips_off() {
    let mut f = Fixture::new();

    f.rest_at(78, 34);
    f.engine.widgets().remove(f.tip).unwrap();
    f.wait(16);

    assert_eq!(f.owner(), None);
    assert_eq!(f.engine.widgets().tooltip_box(), None);
}

#[test]
fn turning_them_on_again_replaces_the_box() {
    let mut f = Fixture::new();
    let second = f.engine.enable_tooltips().unwrap();

    assert_eq!(f.engine.widgets().tooltip_box(), Some(second));
    assert!(f.engine.widgets().get(f.tip).is_none());
}

#[test]
fn the_delay_can_be_changed() {
    let mut f = Fixture::new();

    f.engine.set_tooltip_delay(Duration::from_millis(100));
    f.move_to(78, 34);
    f.wait(0);
    f.wait(100);

    assert_eq!(f.owner(), Some(f.save));
}

#[test]
fn it_stays_inside_the_window_and_clear_of_the_pointer() {
    // Right and bottom edges, and a narrow window the text does not fit across.
    for (w, h, x, y) in [(120, 200, 85, 34), (320, 60, 85, 40), (90, 100, 85, 34)] {
        let mut f = Fixture::sized(w, h);

        f.rest_at(x, y);

        let bounds = f.bounds().unwrap_or_else(|| panic!("no box in {w}x{h}"));

        assert!(bounds.x >= 0 && bounds.y >= 0, "{bounds:?}");
        assert!(bounds.x + bounds.w as i32 <= w as i32, "{bounds:?}");
        assert!(bounds.y + bounds.h as i32 <= h as i32, "{bounds:?}");
        assert!(!bounds.contains(x, y), "{bounds:?} covers ({x}, {y})");
    }
}

#[test]
fn it_never_takes_the_pointer() {
    let mut f = Fixture::new();

    f.rest_at(78, 34);

    let bounds = f.bounds().unwrap();

    assert_eq!(
        f.engine.widgets().widget_at(bounds.x + 2, bounds.y + 2),
        ROOT_WIDGET_ID
    );
}

#[test]
fn a_window_layout_leaves_the_box_alone() {
    let mut f = Fixture::new();

    f.engine
        .widgets()
        .get_mut(ROOT_WIDGET_ID)
        .unwrap()
        .set_layout(Box::new(Row::new()));
    f.draw();
    // The layout moved the button to the top left corner.
    f.rest_at(30, 10);

    let first = f.bounds().unwrap();

    f.draw();
    assert_eq!(f.bounds(), Some(first));
    assert_eq!((first.x, first.y), (12, 34));
}

#[test]
fn a_form_written_from_the_root_leaves_the_box_out() {
    let mut engine: Engine = Engine::new(size(320, 200), 30);

    engine.enable_tooltips().unwrap();

    let mut writer = FormWriter::new();

    writer.register_type::<RootWidget>("acme.panel");

    let written = writer
        .add_form("main", engine.widgets(), ROOT_WIDGET_ID)
        .unwrap();

    assert_eq!(written.len(), 1);
}

#[test]
fn the_box_is_drawn_like_the_mockup() {
    let mut tip = Tooltip::new();

    tip.set_text("Save the current file");
    tip.set_size(size(140, 20));

    let mut p = RecordingPainter::default();

    tip.paint(&mut p);

    assert!(p.calls.iter().any(|call| matches!(call,
        PaintCall::Fill(c) if *c == Color::RGB(255, 255, 225))));
    assert!(p.calls.iter().any(|call| matches!(call,
        PaintCall::Rect(r, c) if *r == Rect::new(0, 0, 140, 20) && *c == Color::BLACK)));
}

#[test]
fn the_box_text_is_a_property() {
    let mut tip = Tooltip::new();
    let text = PropertyValue::Text("Hello".to_string());

    assert!(tip.set_property("text", &text).unwrap());
    assert!(!tip.set_property("text", &text).unwrap());
    assert_eq!(tip.text(), "Hello");
    assert!(tip.properties().iter().any(|p| p.name == "text"));
    assert!(tip.set_property("text", &PropertyValue::Int(1)).is_err());
}
