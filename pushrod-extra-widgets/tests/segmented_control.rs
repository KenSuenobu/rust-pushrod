// Segmented Control Tests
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

//! Drives a segmented control in an engine with the pointer and keyboard, and checks what it
//! selects and reports.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::layout::direction::LayoutDirection;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::segmented_control::{
    Segment, SegmentMode, SegmentedControl, SegmentedControlCallbacks,
};

/// What the callbacks reported.
type Log = Vec<String>;

/// A window with a Day / Week / Month control at (10, 10), the last segment disabled on
/// request.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    control: WidgetId,
}

impl Fixture {
    /// Builds the window.
    ///
    /// # Arguments
    ///
    /// * `mode` - The control's mode.
    /// * `disabled` - Whether "Month" is disabled.
    fn new(mode: SegmentMode, disabled: bool) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(320, 100), 30);
        let control = engine.add_widget(
            SegmentedControl::new(
                mode,
                [
                    Segment::new("Day"),
                    Segment::new("Week"),
                    Segment::new("Month").disabled(disabled),
                ],
            )
            .at(10, 10),
        );

        engine.on_segment_selected(control, |log: &mut Log, _ui, _id, index| {
            log.push(format!("selected {index}"));
        });
        engine.on_segment_toggled(control, |log: &mut Log, _ui, _id, index, on| {
            log.push(format!("toggled {index} {on}"));
        });
        engine.on_selection_change(control, |log: &mut Log, _ui| {
            log.push("core selection".into());
        });
        engine.on_toggle(control, |log: &mut Log, _ui, on| {
            log.push(format!("core toggle {on}"));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(320, 100)),
            log: Log::new(),
            control,
        };

        fixture.frame();
        fixture
    }

    /// Draws a frame and delivers what it queued, as one turn of `Engine::run`.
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

    /// Returns the window position of a segment's center: they are 70 wide and overlap by 1.
    fn center(index: i32) -> (i32, i32) {
        (10 + index * 69 + 35, 23)
    }

    /// Presses the left button on one place and releases it on another.
    fn drag(&mut self, from: (i32, i32), to: (i32, i32)) {
        let at = |(x, y)| point(x, y);

        self.send(InputEvent::MouseMove { position: at(from) });
        self.send(InputEvent::MouseDown {
            position: at(from),
            button: MouseButton::Left,
            clicks: 1,
        });
        self.send(InputEvent::MouseMove { position: at(to) });
        self.send(InputEvent::MouseUp {
            position: at(to),
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Clicks a segment.
    fn click(&mut self, index: i32) {
        self.drag(Self::center(index), Self::center(index));
    }

    /// Presses keys at the control.
    fn keys(&mut self, keys: &[Key]) {
        let control = self.control;

        self.engine.widgets().set_focus(control);

        for &key in keys {
            self.send(InputEvent::KeyDown {
                key,
                modifiers: Modifiers::empty(),
                repeat: false,
            });
        }
    }

    /// Returns which segments are on.
    fn on(&mut self) -> Vec<bool> {
        let control = self
            .engine
            .widgets()
            .get_as::<SegmentedControl>(self.control)
            .unwrap();

        (0..3).map(|i| control.is_selected(i)).collect()
    }
}

#[test]
fn clicking_selects_one_segment_and_reports_it_once() {
    let mut f = Fixture::new(SegmentMode::One, false);

    f.click(2);
    f.click(2);

    assert_eq!(f.on(), [false, false, true]);
    assert_eq!(f.log, ["selected 2", "core selection"]);
}

#[test]
fn releasing_away_from_the_pressed_segment_chooses_nothing() {
    let mut f = Fixture::new(SegmentMode::One, false);

    f.drag(Fixture::center(0), Fixture::center(1));
    f.drag(Fixture::center(0), (300, 90));

    assert_eq!(f.on(), [false, false, false]);
    assert!(f.log.is_empty());
}

#[test]
fn many_mode_toggles_each_segment() {
    let mut f = Fixture::new(SegmentMode::Many, false);

    f.click(0);
    f.click(1);
    f.click(0);

    assert_eq!(f.on(), [false, true, false]);
    assert_eq!(
        f.log,
        [
            "toggled 0 true",
            "core toggle true",
            "toggled 1 true",
            "core toggle true",
            "toggled 0 false",
            "core toggle false",
        ]
    );
}

#[test]
fn a_disabled_segment_is_not_clicked_or_reached_by_arrows() {
    let mut f = Fixture::new(SegmentMode::One, true);

    f.click(2);
    assert!(f.log.is_empty());

    // From "Day", two steps right pass over "Month" and wrap to "Day".
    f.keys(&[Key::Right, Key::Right, Key::Char(' ')]);
    assert_eq!(f.on(), [true, false, false]);
}

#[test]
fn arrows_move_and_space_selects() {
    let mut f = Fixture::new(SegmentMode::One, false);

    f.keys(&[Key::Right, Key::Right]);
    assert!(f.log.is_empty(), "moving selects nothing");

    f.keys(&[Key::Char(' ')]);
    assert_eq!(f.on(), [false, false, true]);

    f.keys(&[Key::Left, Key::Char(' ')]);
    assert_eq!(f.on(), [false, true, false]);
}

#[test]
fn a_screen_reader_hears_the_segment_the_arrows_are_on() {
    let mut f = Fixture::new(SegmentMode::Many, false);
    let control = f.control;
    let value = |f: &mut Fixture| {
        f.engine
            .widgets()
            .get_as::<SegmentedControl>(control)
            .unwrap()
            .accessibility()
            .value
    };

    f.click(1);
    f.engine.widgets().set_focus(control);
    f.frame();
    assert_eq!(value(&mut f).as_deref(), Some("Week, on"));

    f.keys(&[Key::Right]);
    assert_eq!(value(&mut f).as_deref(), Some("Month, off"));

    f.keys(&[Key::Char(' ')]);
    assert_eq!(value(&mut f).as_deref(), Some("Month, on"));
}

#[test]
fn a_disabled_control_ignores_the_pointer() {
    let mut f = Fixture::new(SegmentMode::One, false);
    let control = f.control;

    f.engine
        .widgets()
        .get_mut(control)
        .unwrap()
        .set_enabled(false);
    f.frame();
    f.click(1);

    assert_eq!(f.on(), [false, false, false]);
    assert!(f.log.is_empty());
}

#[test]
fn right_to_left_mirrors_the_segments_and_the_arrows() {
    let mut f = Fixture::new(SegmentMode::One, false);
    let control = f.control;

    f.engine
        .widgets()
        .set_widget_direction(control, Some(LayoutDirection::Rtl))
        .unwrap();
    f.frame();

    // The first segment is now on the right.
    f.click(2);
    assert_eq!(f.on(), [true, false, false]);

    f.keys(&[Key::Left, Key::Char(' ')]);
    assert_eq!(f.on(), [false, true, false]);
}
