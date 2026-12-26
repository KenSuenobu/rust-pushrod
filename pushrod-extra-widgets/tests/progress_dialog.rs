// Progress Dialog Tests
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

//! Tests that drive progress dialogs through a headless engine, frame by frame, with a clock the
//! test sets.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Behavior, Widget, WidgetId};
use pushrod_extra_widgets::progress_dialog::{
    ProgressDialog, ProgressDialogCallbacks, ProgressHandle,
};
use pushrod_widgets::button::Button;
use pushrod_widgets::progress_bar::ProgressBar;
use pushrod_widgets::text::Text;

/// Cancel's center in a 480 by 320 window, where the dialog's corner is at (60, 90).
const CANCEL: (i32, i32) = (362, 207);

/// How many times `on_cancel` ran.
type Cancels = u32;

/// A window with a progress dialog added at setup, so its callback can be registered.
struct Fixture {
    engine: Engine<Cancels>,
    backend: HeadlessBackend,
    cancels: Cancels,
    now: Instant,
    dialog: WidgetId,
}

impl Fixture {
    fn new() -> Self {
        let mut engine: Engine<Cancels> = Engine::new(size(480, 320), 30);
        let dialog = engine.add_widget(ProgressDialog::new());

        engine.on_cancel(dialog, |cancels, _, _| *cancels += 1);

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(480, 320)),
            cancels: 0,
            now: Instant::now(),
            dialog,
        };

        fixture.wait(0);
        fixture
    }

    /// Starts a task from an idle callback.
    fn start(&mut self) -> ProgressHandle {
        let handle = Rc::new(RefCell::new(None));
        let out = handle.clone();

        let mut started = false;

        // Idle callbacks stay registered, so each one starts its task only once.
        self.engine.on_idle(move |_, ui| {
            if !std::mem::replace(&mut started, true) {
                *out.borrow_mut() = Some(ProgressDialog::start(
                    ui,
                    "Exporting",
                    "Writing page 1 of 40",
                ));
            }
        });
        self.engine.run_idle(&mut self.cancels);
        // The first frame starts the task's clock.
        self.wait(0);
        handle.take().expect("a task started")
    }

    /// Draws a frame `millis` after the last one.
    fn wait(&mut self, millis: u64) {
        self.now += Duration::from_millis(millis);
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(self.now, &mut self.cancels);
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.cancels);
        self.wait(10);
    }

    fn click(&mut self, (x, y): (i32, i32)) {
        let position = point(x, y);
        let button = MouseButton::Left;

        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button,
            clicks: 1,
        });
        self.send(InputEvent::MouseUp {
            position,
            button,
            clicks: 1,
        });
    }

    fn modal(&mut self) -> Option<WidgetId> {
        self.engine.widgets().top_modal()
    }

    fn part(&mut self, name: &str) -> WidgetId {
        self.engine.widgets().part(self.dialog, name).unwrap()
    }

    fn text(&mut self, name: &str) -> String {
        let id = self.part(name);

        self.engine
            .widgets()
            .get_as::<Text>(id)
            .unwrap()
            .get_text()
            .to_string()
    }

    fn progress(&mut self) -> Option<f64> {
        let id = self.part("bar");

        self.engine
            .widgets()
            .get_as::<ProgressBar>(id)
            .unwrap()
            .get_value()
    }

    fn cancel_enabled(&mut self) -> bool {
        let id = self.part("cancel");

        self.engine
            .widgets()
            .get_as::<Button>(id)
            .unwrap()
            .is_enabled()
    }
}

#[test]
fn a_quick_task_never_shows_the_dialog() {
    let mut fixture = Fixture::new();
    let task = fixture.start();

    fixture.wait(400);
    assert_eq!(fixture.modal(), None);

    task.finish();
    fixture.wait(400);
    fixture.wait(400);
    assert_eq!(fixture.modal(), None);
}

#[test]
fn a_long_task_shows_the_dialog_after_the_delay_and_finish_closes_it() {
    let mut fixture = Fixture::new();
    let task = fixture.start();

    assert_eq!(task.id(), fixture.dialog);
    fixture.wait(499);
    assert_eq!(fixture.modal(), None);
    fixture.wait(1);
    assert_eq!(fixture.modal(), Some(fixture.dialog));

    let origin = fixture.engine.widgets().absolute_origin(fixture.dialog);

    assert_eq!(origin, point(60, 90));

    task.finish();
    fixture.wait(10);
    fixture.wait(10);
    assert_eq!(fixture.modal(), None);
}

#[test]
fn the_delay_can_be_changed() {
    let mut fixture = Fixture::new();
    let task = fixture.start();

    task.set_delay(Duration::from_secs(2));
    fixture.wait(1999);
    assert_eq!(fixture.modal(), None);
    fixture.wait(1);
    assert_eq!(fixture.modal(), Some(fixture.dialog));
}

#[test]
fn the_bar_is_busy_until_the_task_says_how_far_it_is() {
    let mut fixture = Fixture::new();
    let task = fixture.start();

    fixture.wait(500);
    assert_eq!(fixture.progress(), None);
    assert_eq!(fixture.text("message"), "Writing page 1 of 40");

    task.set_progress(Some(0.3));
    task.set_message("Writing page 12 of 40");
    fixture.wait(10);
    assert_eq!(fixture.progress(), Some(0.3));
    assert_eq!(fixture.text("message"), "Writing page 12 of 40");

    task.set_progress(None);
    fixture.wait(10);
    assert_eq!(fixture.progress(), None);
}

#[test]
fn the_time_left_shows_only_when_asked_for() {
    let mut fixture = Fixture::new();
    let task = fixture.start();

    task.set_progress(Some(0.5));
    fixture.wait(2000);
    fixture.wait(10);
    assert_eq!(fixture.text("time"), "");

    task.set_time_left(true);
    fixture.wait(10);
    fixture.wait(10);
    assert_eq!(fixture.text("time"), "About 3 seconds left");
}

#[test]
fn cancel_is_reported_to_the_task_and_leaves_the_dialog_open() {
    let mut fixture = Fixture::new();
    let task = fixture.start();

    fixture.wait(500);
    assert!(!task.cancelled());

    fixture.click(CANCEL);
    fixture.wait(10);
    assert!(task.cancelled());
    assert_eq!(fixture.cancels, 1);
    assert_eq!(fixture.modal(), Some(fixture.dialog));
    assert!(!fixture.cancel_enabled());

    task.set_message("Still writing");
    fixture.wait(10);
    assert_eq!(fixture.text("message"), "Cancelling\u{2026}");

    fixture.click(CANCEL);
    assert_eq!(fixture.cancels, 1);

    task.finish();
    fixture.wait(10);
    fixture.wait(10);
    assert_eq!(fixture.modal(), None);
}

#[test]
fn escape_cancels() {
    let mut fixture = Fixture::new();
    let task = fixture.start();

    fixture.wait(500);
    fixture.send(InputEvent::KeyDown {
        key: Key::Escape,
        modifiers: Modifiers::default(),
        repeat: false,
    });
    fixture.wait(10);

    assert!(task.cancelled());
    assert_eq!(fixture.cancels, 1);
}

#[test]
fn the_next_task_uses_the_dialog_again_and_starts_fresh() {
    let mut fixture = Fixture::new();
    let first = fixture.start();

    fixture.wait(500);
    fixture.click(CANCEL);
    first.finish();
    fixture.wait(10);
    fixture.wait(10);

    let second = fixture.start();

    assert_eq!(second.id(), first.id());
    assert!(!second.cancelled());
    fixture.wait(500);
    assert_eq!(fixture.modal(), Some(fixture.dialog));
    assert!(fixture.cancel_enabled());
    assert_eq!(fixture.text("message"), "Writing page 1 of 40");

    // A handle left from the first task changes nothing.
    first.set_message("Old news");
    first.finish();
    fixture.wait(10);
    assert_eq!(fixture.text("message"), "Writing page 1 of 40");
    assert_eq!(fixture.modal(), Some(fixture.dialog));
}

#[test]
fn a_task_started_as_another_finishes_stays_in_the_dialog_on_screen() {
    let mut fixture = Fixture::new();
    let first = fixture.start();

    fixture.wait(500);
    first.finish();

    // No frame runs between `finish` and this `start`, as in one callback.
    let second = fixture.start();

    assert_eq!(second.id(), first.id());
    assert_eq!(fixture.engine.widgets().open_modals(), [first.id()]);
    assert_eq!(fixture.text("message"), "Writing page 1 of 40");

    fixture.click(CANCEL);
    fixture.wait(10);
    assert!(second.cancelled());
    assert_eq!(fixture.cancels, 1);

    second.finish();
    fixture.wait(10);
    fixture.wait(10);
    assert_eq!(fixture.modal(), None);
}

#[test]
fn a_second_task_at_the_same_time_gets_its_own_dialog() {
    let mut fixture = Fixture::new();
    let first = fixture.start();
    let second = fixture.start();

    assert_ne!(first.id(), second.id());
}

#[test]
fn a_dialog_under_another_closes_once_it_is_on_top_again() {
    let mut fixture = Fixture::new();
    let first = fixture.start();

    fixture.wait(500);

    let second = fixture.start();

    fixture.wait(500);
    assert_eq!(fixture.modal(), Some(second.id()));

    first.finish();
    fixture.wait(10);
    fixture.wait(10);
    assert_eq!(
        fixture.engine.widgets().open_modals(),
        [first.id(), second.id()]
    );

    second.finish();
    for _ in 0..4 {
        fixture.wait(10);
    }
    assert!(fixture.engine.widgets().open_modals().is_empty());
}

#[test]
fn a_dialog_whose_behavior_flags_were_replaced_still_closes() {
    let mut fixture = Fixture::new();

    // What a form file with behavior flags of its own does.
    fixture
        .engine
        .widgets()
        .get_mut(fixture.dialog)
        .unwrap()
        .set_behavior(Behavior::empty());

    let task = fixture.start();

    fixture.wait(500);
    task.finish();
    fixture.wait(10);
    fixture.wait(10);
    assert_eq!(fixture.modal(), None);
}
