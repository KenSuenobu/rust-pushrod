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

//! Tests for the `MessageBar`: showing, hiding, dismissing, action buttons, and the parts.

use pushrod::animation::DEFAULT_DURATION;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::error::Error;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::message_bar::{BAR_HEIGHT, MessageBar, MessageBarParts};
use pushrod_widgets::text::Text;
use std::time::{Duration, Instant};

/// What the callbacks saw, in order.
type Log = Vec<String>;

/// A window with an open 400-pixel message bar at (10, 10) with one action.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    id: WidgetId,
}

impl Fixture {
    /// Builds the window, connects the callbacks, and draws the first frame.
    fn new() -> Self {
        let mut engine: Engine<Log> = Engine::new(size(500, 200), 60);
        let id = engine.add_widget(
            MessageBar::new("Connection lost. Retrying in 5 s.")
                .button("Retry now")
                .at(10, 10)
                .size(400, BAR_HEIGHT),
        );
        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(500, 200)),
            log: Log::new(),
            id,
        };
        let parts = fixture.parts();

        fixture.engine.on_click(parts.buttons[0], |log, _| {
            log.push("retry".to_string());
        });
        fixture.engine.on_click(parts.close, |log, _| {
            log.push("close".to_string());
        });
        fixture.frame();
        fixture
    }

    /// Draws a frame and delivers the events it queued.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.run_idle(&mut self.log);
    }

    /// Runs the animation clock: one frame to start the running animations, one `after` later,
    /// then draws a frame.
    fn run_clock(&mut self, after: Duration) {
        let start = Instant::now();

        self.engine.advance(start, &mut self.log);
        self.engine.advance(start + after, &mut self.log);
        self.frame();
    }

    /// Lets every running animation arrive.
    fn settle(&mut self) {
        self.run_clock(DEFAULT_DURATION);
    }

    /// Clicks the center of a part.
    fn click(&mut self, part: WidgetId) {
        let origin = self.engine.widgets().absolute_origin(part);
        let bounds = self.engine.widgets().get(part).unwrap().get_size();
        let at = point(
            origin.x + bounds.w as i32 / 2,
            origin.y + bounds.h as i32 / 2,
        );

        for event in [
            InputEvent::MouseDown {
                position: at,
                button: MouseButton::Left,
                clicks: 1,
            },
            InputEvent::MouseUp {
                position: at,
                button: MouseButton::Left,
                clicks: 1,
            },
        ] {
            self.engine.dispatch(event, &mut self.log);
            self.frame();
        }
    }

    /// The message bar.
    fn bar(&mut self) -> &mut MessageBar {
        self.engine
            .widgets()
            .get_as_mut::<MessageBar>(self.id)
            .unwrap()
    }

    /// The bar's parts.
    fn parts(&mut self) -> MessageBarParts {
        self.bar().typed_parts()
    }

    /// The bar's height.
    fn height(&mut self) -> u32 {
        self.bar().get_size().h
    }

    /// Whether a part is hidden.
    fn hidden(&mut self, part: WidgetId) -> bool {
        self.engine.widgets().get(part).unwrap().is_hidden()
    }
}

#[test]
fn it_starts_open_with_its_parts_shown() {
    let mut f = Fixture::new();
    let parts = f.parts();

    assert!(f.bar().is_open());
    assert_eq!(f.height(), BAR_HEIGHT);
    assert!(!f.hidden(parts.icon));
    assert!(!f.hidden(parts.message));
    assert!(!f.hidden(parts.buttons[0]));
    assert!(!f.hidden(parts.close));
}

#[test]
fn it_can_start_closed() {
    let mut engine: Engine<Log> = Engine::new(size(500, 200), 60);
    let id = engine.add_widget(MessageBar::new("Hidden").open(false));
    let bar = engine.widgets().get_as::<MessageBar>(id).unwrap();

    assert!(!bar.is_open());
    assert_eq!(bar.get_size().h, 0);
}

#[test]
fn hide_slides_the_height_to_nothing_and_hides_the_parts() {
    let mut f = Fixture::new();
    let parts = f.parts();

    MessageBar::hide(f.engine.widgets(), f.id).unwrap();

    assert!(!f.bar().is_open());
    assert!(f.engine.widgets().is_animating());

    // Ease-out is past halfway at the halfway mark: 36 * (1 - 0.875) = 4.5.
    f.run_clock(DEFAULT_DURATION / 2);

    assert!(f.height() < BAR_HEIGHT / 2);
    assert!(f.hidden(parts.message));

    f.settle();

    assert_eq!(f.height(), 0);
    assert!(f.hidden(parts.close));
}

#[test]
fn show_slides_a_closed_bar_open_and_shows_the_parts() {
    let mut f = Fixture::new();
    let parts = f.parts();

    f.bar().set_open(false);
    f.frame();

    assert_eq!(f.height(), 0);

    MessageBar::show(f.engine.widgets(), f.id).unwrap();
    f.run_clock(DEFAULT_DURATION / 2);

    assert!(f.height() > 0 && f.height() < BAR_HEIGHT);
    assert!(f.hidden(parts.message));

    f.settle();

    assert!(f.bar().is_open());
    assert_eq!(f.height(), BAR_HEIGHT);
    assert!(!f.hidden(parts.message));
    assert!(!f.hidden(parts.buttons[0]));
}

#[test]
fn the_close_box_dismisses_the_bar_and_emits_clicked() {
    let mut f = Fixture::new();
    let parts = f.parts();

    f.click(parts.close);

    assert_eq!(f.log, vec!["close"]);
    assert!(!f.bar().is_open());

    f.settle();

    assert_eq!(f.height(), 0);
    assert!(f.hidden(parts.close));
}

#[test]
fn an_action_button_fires_its_callback_and_leaves_the_bar_open() {
    let mut f = Fixture::new();
    let parts = f.parts();

    f.click(parts.buttons[0]);
    f.settle();

    assert_eq!(f.log, vec!["retry"]);
    assert!(f.bar().is_open());
    assert_eq!(f.height(), BAR_HEIGHT);
}

#[test]
fn with_reduced_motion_it_opens_and_closes_at_once() {
    let mut f = Fixture::new();

    f.engine.set_reduced_motion(true);
    MessageBar::hide(f.engine.widgets(), f.id).unwrap();
    f.run_clock(Duration::from_millis(1));

    assert_eq!(f.height(), 0);
}

#[test]
fn parts_are_retrievable_and_restylable() {
    let mut f = Fixture::new();
    let parts = f.parts();

    assert_eq!(parts.buttons.len(), 1);
    assert_eq!(
        f.engine.widgets().part(f.id, "message"),
        Some(parts.message)
    );
    assert_eq!(f.engine.widgets().part(f.id, "close"), Some(parts.close));
    assert_eq!(
        f.engine
            .widgets()
            .get_as::<Button>(parts.buttons[0])
            .unwrap()
            .get_text(),
        "Retry now"
    );
    assert_eq!(
        f.engine
            .widgets()
            .get_as::<Button>(parts.close)
            .unwrap()
            .get_text(),
        "x"
    );

    f.engine
        .widgets()
        .get_as_mut::<Text>(parts.message)
        .unwrap()
        .set_text("Back online".to_string());
    f.engine
        .widgets()
        .get_as_mut::<Button>(parts.buttons[0])
        .unwrap()
        .set_text("Dismiss".to_string());
    f.frame();

    assert_eq!(
        f.engine
            .widgets()
            .get_as::<Text>(parts.message)
            .unwrap()
            .get_text(),
        "Back online"
    );
    assert_eq!(
        f.engine
            .widgets()
            .get_as::<Button>(parts.buttons[0])
            .unwrap()
            .get_text(),
        "Dismiss"
    );
}

#[test]
fn add_button_appends_an_action_to_the_left_of_the_close_box() {
    let mut f = Fixture::new();
    let first = f.parts().buttons[0];
    let added = MessageBar::add_button(f.engine.widgets(), f.id, "Details").unwrap();
    let parts = f.parts();

    assert_eq!(parts.buttons, vec![first, added]);

    let x = |f: &mut Fixture, id| f.engine.widgets().get(id).unwrap().get_origin().x;
    let (a, b, close) = (x(&mut f, first), x(&mut f, added), x(&mut f, parts.close));

    assert!(a < b && b < close);

    f.engine
        .on_click(added, |log, _| log.push("details".to_string()));
    f.click(added);

    assert_eq!(f.log, vec!["details"]);
}

#[test]
fn set_message_in_updates_the_message_part() {
    let mut f = Fixture::new();
    let parts = f.parts();

    MessageBar::set_message_in(f.engine.widgets(), f.id, "Reconnected").unwrap();

    assert_eq!(f.bar().message(), "Reconnected");
    assert_eq!(
        f.engine
            .widgets()
            .get_as::<Text>(parts.message)
            .unwrap()
            .get_text(),
        "Reconnected"
    );
}

#[test]
fn show_and_hide_reject_other_widgets_and_unknown_ids() {
    let mut f = Fixture::new();
    let other = f.engine.add_widget(Text::new("Not a bar"));

    assert!(matches!(
        MessageBar::show(f.engine.widgets(), other),
        Err(Error::Composite { .. })
    ));
    assert!(matches!(
        MessageBar::hide(f.engine.widgets(), 9999),
        Err(Error::UnknownWidget { .. })
    ));
}

#[test]
fn properties_read_and_write_message_and_open() {
    let mut f = Fixture::new();
    let bar = f.bar();

    assert!(bar.properties().iter().any(|p| p.name == "open"));
    assert!(
        bar.set_property("message", &PropertyValue::Text("Saved".to_string()))
            .unwrap()
    );
    assert!(
        bar.set_property("open", &PropertyValue::Bool(false))
            .unwrap()
    );
    assert!(
        !bar.set_property("open", &PropertyValue::Bool(false))
            .unwrap()
    );
    assert_eq!(bar.message(), "Saved");
    assert_eq!(bar.get_size().h, 0);
    assert!(
        bar.set_property("nope", &PropertyValue::Bool(true))
            .is_err()
    );
}
