// Waveform Tests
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

//! Drives a waveform in an engine with the pointer, wheel, keyboard, and clock, and checks how
//! it draws a long recording at every zoom, the times its selection, markers, and playhead
//! report, and its transport.

use std::time::{Duration, Instant};

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::waveform::{Waveform, WaveformCallbacks};
use pushrod_widgets::scroll_bar::ScrollBar;

/// What the callbacks reported, as text.
type Log = Vec<String>;

/// Where the waveform is in the window.
const AT: (i32, i32) = (10, 10);

/// The middle of the first lane, in the waveform: under the 20-pixel ruler.
const LANE_Y: i32 = 60;

/// The middle of the ruler, in the waveform.
const RULER_Y: i32 = 10;

/// The middle of the transport's Play button, in the waveform.
const PLAY: Point = Point { x: 21, y: 225 };

/// The middle of the transport's Stop button, in the waveform.
const STOP: Point = Point { x: 50, y: 225 };

/// The middle of the transport's Loop button, in the waveform.
const LOOP: Point = Point { x: 79, y: 225 };

/// Ten seconds of a stereo tone at 1,000 frames a second.
fn ten_seconds() -> Waveform {
    let tone = |phase: f32| -> Vec<f32> {
        (0..10_000)
            .map(|i| (i as f32 * 0.05 + phase).sin() * 0.8)
            .collect()
    };

    Waveform::new().audio(1_000, vec![tone(0.0), tone(1.0)])
}

/// A window with one waveform, and a clock the test moves.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    now: Instant,
    waveform: WidgetId,
}

impl Fixture {
    /// Builds the window around a waveform.
    fn with(waveform: Waveform) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(640, 280), 30);
        let waveform = engine.add_widget(waveform.at(AT.0, AT.1));

        engine.on_waveform_change(waveform, |log: &mut Log, _ui, _id, change| {
            log.push(format!("{change:?}"));
        });
        engine.on_transport(waveform, |log: &mut Log, _ui, _id, action, at| {
            log.push(format!("{action:?} at {at}"));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(640, 280)),
            log: Log::new(),
            now: Instant::now(),
            waveform,
        };

        fixture.wait(0);
        fixture
    }

    /// Builds the window around ten seconds of audio shown at ten frames a pixel from the
    /// start, so that a time of `t` seconds is at `1 + 100 * t` in the waveform.
    fn zoomed() -> Self {
        let mut fixture = Self::with(ten_seconds());

        fixture.change(|w| {
            w.set_frames_per_pixel(10.0);
            w.scroll_to(0.0);
        });
        fixture
    }

    /// Draws a frame `millis` after the last one, and delivers what it queued.
    fn wait(&mut self, millis: u64) {
        self.now += Duration::from_millis(millis);
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(self.now, &mut self.log);
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.run_idle(&mut self.log);
    }

    /// Sends one input event, then runs a frame.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.wait(0);
    }

    /// Moves the pointer to a point of the waveform.
    fn hover(&mut self, at: Point) {
        self.send(InputEvent::MouseMove {
            position: window(at),
        });
    }

    /// Presses the left button at a point of the waveform.
    fn press(&mut self, at: Point) {
        self.hover(at);
        self.send(InputEvent::MouseDown {
            position: window(at),
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Releases the left button at a point of the waveform.
    fn lift(&mut self, at: Point) {
        self.send(InputEvent::MouseUp {
            position: window(at),
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Clicks a point of the waveform.
    fn click(&mut self, at: Point) {
        self.press(at);
        self.lift(at);
    }

    /// Presses at one point of the waveform, moves to another by way of a third, and releases.
    fn drag(&mut self, from: Point, to: Point) {
        self.press(from);
        self.hover(point((from.x + to.x) / 2, (from.y + to.y) / 2));
        self.hover(to);
        self.lift(to);
    }

    /// Presses a key, with some modifiers held.
    fn key_with(&mut self, key: Key, modifiers: Modifiers) {
        assert!(self.engine.widgets().set_focus(self.waveform));
        self.send(InputEvent::ModifiersChanged(modifiers));
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
        self.send(InputEvent::KeyUp { key, modifiers });
        self.send(InputEvent::ModifiersChanged(Modifiers::empty()));
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.key_with(key, Modifiers::empty());
    }

    /// Turns the wheel over a point of the waveform, with some modifiers held.
    fn wheel(&mut self, at: Point, steps: Point, modifiers: Modifiers) {
        self.hover(at);
        self.send(InputEvent::ModifiersChanged(modifiers));
        self.send(InputEvent::wheel(steps));
        self.send(InputEvent::ModifiersChanged(Modifiers::empty()));
    }

    /// Returns the waveform.
    fn waveform(&mut self) -> &Waveform {
        self.engine
            .widgets()
            .get_as::<Waveform>(self.waveform)
            .unwrap()
    }

    /// Changes the waveform from code, then runs a frame.
    fn change(&mut self, apply: impl FnOnce(&mut Waveform)) {
        apply(
            self.engine
                .widgets()
                .get_as_mut::<Waveform>(self.waveform)
                .unwrap(),
        );
        self.wait(0);
    }

    /// Returns what was reported, and forgets it.
    fn reported(&mut self) -> Log {
        std::mem::take(&mut self.log)
    }
}

/// Returns the window point of a point of the waveform.
fn window(at: Point) -> Point {
    point(AT.0 + at.x, AT.1 + at.y)
}

/// Returns the x of a time, in seconds, in the [zoomed](Fixture::zoomed) waveform.
fn x(seconds: f64) -> i32 {
    1 + (seconds * 100.0).round() as i32
}

/// Returns what a waveform draws.
fn calls(waveform: &Waveform) -> Vec<PaintCall> {
    let mut painter = RecordingPainter::default();

    waveform.paint(&mut painter);
    painter.calls
}

/// Returns the text a waveform draws.
fn drawn(waveform: &Waveform) -> Vec<String> {
    calls(waveform)
        .into_iter()
        .filter_map(|call| match call {
            PaintCall::Text(_, text, _) => Some(text),
            _ => None,
        })
        .collect()
}

#[test]
fn a_one_hour_recording_zooms_from_the_whole_hour_to_its_samples() {
    // An hour at 2,000 frames a second: 7.2 million frames.
    let rate = 2_000;
    let samples: Vec<f32> = (0..3_600 * rate)
        .map(|i| ((i % 97) as f32 / 48.0 - 1.0) * ((i / rate) % 7) as f32 / 7.0)
        .collect();
    let mut fixture = Fixture::with(Waveform::new().audio(rate as u32, vec![samples]));
    let middle = point(300, LANE_Y);

    assert_eq!(fixture.waveform().visible_time(), (0.0, 3_600.0));
    assert!(drawn(fixture.waveform()).contains(&"0:00:00.000 / 1:00:00.000".to_string()));

    let mut steps = 0;
    let mut slowest = Duration::ZERO;
    let mut previous = fixture.waveform().get_frames_per_pixel();

    // One wheel step at a time, as a user zooms in, until the zoom stops.
    loop {
        fixture.wheel(middle, point(0, 1), Modifiers::CTRL);

        let zoom = fixture.waveform().get_frames_per_pixel();

        if zoom == previous {
            break;
        }

        assert!(zoom < previous);
        previous = zoom;
        steps += 1;

        let start = Instant::now();
        let painted = calls(fixture.waveform());

        slowest = slowest.max(start.elapsed());
        // A column at a time, or a line between samples: never more than the lanes are wide,
        // and a few more for the ruler, the transport, and the playhead.
        assert!(painted.len() < 1_600, "{} calls at {zoom}", painted.len());
    }

    // Each step zooms by half again, from 12,040 frames a pixel to 32 pixels a sample.
    assert_eq!(steps, 32);
    assert_eq!(previous, 1.0 / 32.0);
    assert!(
        slowest < Duration::from_millis(250),
        "the slowest frame took {slowest:?}"
    );

    // Zoomed in on the middle of the hour, the samples are joined by lines with dots on them.
    let (from, to) = fixture.waveform().visible_time();

    assert!(from > 1_700.0 && to < 1_900.0, "{from} to {to}");
    assert!((to - from) * f64::from(rate as u32) < 20.0);

    let painted = calls(fixture.waveform());

    assert!(
        painted
            .iter()
            .any(|call| matches!(call, PaintCall::Line(..)))
    );
    assert!(
        painted.iter().any(
            |call| matches!(call, PaintCall::FillRect(r, Color::BLACK) if r.w == 3 && r.h == 3)
        )
    );

    // And `0` goes back to the whole hour.
    fixture.key(Key::Char('0'));

    assert_eq!(fixture.waveform().visible_time(), (0.0, 3_600.0));
}

#[test]
fn zoomed_out_each_column_is_a_line_from_its_smallest_to_its_largest_sample() {
    let mut fixture = Fixture::with(ten_seconds());
    let painted = calls(fixture.waveform());
    // Two lanes of 86 pixels, under the ruler, from y = 21 and 107; their middles at 64 and
    // 150, 41 pixels to the edge: a sample of 0.8 reaches 33 pixels.  At 16.7 frames a pixel,
    // a column holds less than a period of the tone.
    let columns: Vec<Rect> = painted
        .iter()
        .filter_map(|call| match call {
            // Not the playhead's line, down both lanes.
            PaintCall::FillRect(r, Color::BLACK)
                if r.w == 1 && r.y > 20 && r.y < 107 && r.h < 86 =>
            {
                Some(*r)
            }
            _ => None,
        })
        .collect();

    assert!(columns.len() >= 598);
    // The first column holds frames 0 to 15, rising from 0 to 0.8 * sin(0.75): 22 pixels.
    assert_eq!(columns[0], Rect::new(1, 42, 1, 23));
    assert_eq!(columns.iter().map(|r| r.y).min(), Some(64 - 33));
    assert_eq!(
        columns.iter().map(|r| r.y + r.h as i32 - 1).max(),
        Some(64 + 33)
    );
    assert!(drawn(fixture.waveform()).contains(&"L".to_string()));
    assert!(drawn(fixture.waveform()).contains(&"R".to_string()));
}

#[test]
fn dragging_across_the_lanes_selects_and_reports_the_times() {
    let mut fixture = Fixture::zoomed();

    fixture.drag(point(x(1.0), LANE_Y), point(x(3.0), LANE_Y));

    assert_eq!(fixture.reported(), ["Selected { start: 1.0, end: 3.0 }"]);
    assert_eq!(fixture.waveform().get_selection(), Some((1.0, 3.0)));
    assert_eq!(fixture.waveform().selected_frames(), Some(1_000..3_000));
    assert_eq!(fixture.waveform().get_playhead(), 1.0);
    assert!(drawn(fixture.waveform()).contains(&"Selection 0:01.000 to 0:03.000".to_string()));

    // The selection is inverted: black behind a white waveform.
    let painted = calls(fixture.waveform());

    assert!(painted.contains(&PaintCall::FillRect(
        Rect::new(x(1.0), 21, 200, 173),
        Color::BLACK
    )));
    assert!(painted.iter().any(
        |call| matches!(call, PaintCall::FillRect(r, Color::WHITE) if r.x == x(2.0) && r.w == 1)
    ));

    // Dragged right to left, the selection is the same.
    fixture.drag(point(x(5.0), LANE_Y), point(x(4.5), LANE_Y));

    assert_eq!(fixture.reported(), ["Selected { start: 4.5, end: 5.0 }"]);
}

#[test]
fn shift_click_extends_the_selection_from_its_other_end() {
    let mut fixture = Fixture::zoomed();

    fixture.drag(point(x(1.0), LANE_Y), point(x(2.0), LANE_Y));
    fixture.reported();

    fixture.send(InputEvent::ModifiersChanged(Modifiers::SHIFT));
    fixture.click(point(x(4.0), LANE_Y));
    fixture.send(InputEvent::ModifiersChanged(Modifiers::empty()));

    assert_eq!(fixture.reported(), ["Selected { start: 1.0, end: 4.0 }"]);
}

#[test]
fn a_click_in_the_lanes_moves_the_playhead_and_clears_the_selection() {
    let mut fixture = Fixture::zoomed();

    fixture.drag(point(x(1.0), LANE_Y), point(x(2.0), LANE_Y));
    fixture.reported();
    fixture.click(point(x(3.5), LANE_Y));

    assert_eq!(
        fixture.reported(),
        ["SelectionCleared", "PlayheadMoved { at: 3.5 }"]
    );
    assert_eq!(fixture.waveform().get_selection(), None);
    assert_eq!(fixture.waveform().get_playhead(), 3.5);

    // The playhead's line runs down the lanes, black where nothing is selected.
    assert!(calls(fixture.waveform()).contains(&PaintCall::FillRect(
        Rect::new(x(3.5), 21, 1, 173),
        Color::BLACK
    )));
}

#[test]
fn a_click_or_a_drag_in_the_ruler_moves_the_playhead() {
    let mut fixture = Fixture::zoomed();

    fixture.drag(point(x(0.5), RULER_Y), point(x(2.25), RULER_Y));

    assert_eq!(fixture.reported(), ["PlayheadMoved { at: 2.25 }"]);
    assert_eq!(fixture.waveform().get_playhead(), 2.25);
}

#[test]
fn markers_are_added_at_the_playhead_and_dragged_by_their_flags() {
    let mut fixture = Fixture::zoomed();

    fixture.click(point(x(1.5), LANE_Y));
    fixture.reported();
    fixture.key(Key::Char('m'));
    fixture.change(|w| w.set_playhead(4.0));
    fixture.key(Key::Char('M'));

    assert_eq!(
        fixture.reported(),
        [
            "MarkerAdded { index: 0, at: 1.5 }",
            "MarkerAdded { index: 1, at: 4.0 }"
        ]
    );
    assert_eq!(fixture.waveform().get_markers(), [1.5, 4.0]);

    // Each flag is numbered.
    let text = drawn(fixture.waveform());

    assert!(text.contains(&"1".to_string()) && text.contains(&"2".to_string()));

    // The first flag starts at its marker's line; drag it a second to the right.
    fixture.drag(
        point(x(1.5) + 4, RULER_Y - 2),
        point(x(2.5) + 4, RULER_Y - 2),
    );

    assert_eq!(fixture.reported(), ["MarkerMoved { index: 0, at: 2.5 }"]);
    assert_eq!(fixture.waveform().get_markers(), [2.5, 4.0]);
}

#[test]
fn play_moves_the_playhead_through_the_selection_and_ends_at_its_end() {
    let mut fixture = Fixture::zoomed();

    fixture.drag(point(x(1.0), LANE_Y), point(x(3.0), LANE_Y));
    fixture.reported();
    fixture.click(PLAY);

    assert_eq!(fixture.reported(), ["Play at 1"]);
    assert!(fixture.waveform().is_playing());

    // The click's own frame starts the clock; then the playhead keeps time.
    fixture.wait(500);
    fixture.wait(500);

    assert_eq!(fixture.waveform().get_playhead(), 2.0);
    assert!(drawn(fixture.waveform()).contains(&"0:02.000 / 0:10.000".to_string()));

    fixture.wait(1_500);

    assert_eq!(fixture.reported(), ["Ended at 3"]);
    assert!(!fixture.waveform().is_playing());
    assert_eq!(fixture.waveform().get_playhead(), 3.0);
}

#[test]
fn looping_goes_around_the_selection_until_paused() {
    let mut fixture = Fixture::zoomed();

    fixture.drag(point(x(1.0), LANE_Y), point(x(3.0), LANE_Y));
    fixture.click(LOOP);
    fixture.click(PLAY);
    fixture.reported();

    assert!(fixture.waveform().is_looping());

    fixture.wait(1_500);
    fixture.wait(1_000);

    // 2.5 seconds into a 2-second loop from 1.
    assert_eq!(fixture.waveform().get_playhead(), 1.5);
    assert!(fixture.waveform().is_playing());

    // Space pauses where it is; Stop goes back to the selection's start.
    fixture.key(Key::Char(' '));
    fixture.wait(1_000);

    assert_eq!(fixture.waveform().get_playhead(), 1.5);

    fixture.click(STOP);
    fixture.key(Key::Char('l'));

    assert_eq!(
        fixture.reported(),
        ["Pause at 1.5", "Stop at 1", "LoopOff at 1"]
    );
    assert!(!fixture.waveform().is_looping());
}

#[test]
fn the_play_button_shows_pause_while_playing_and_loop_shows_pressed() {
    let mut fixture = Fixture::zoomed();
    // The Play button's triangle is ten pixels high at its left column; Pause is two bars.
    let triangle = |w: &Waveform| {
        calls(w).iter().any(
            |call| matches!(call, PaintCall::FillRect(r, Color::BLACK) if r.h == 10 && r.w == 1),
        )
    };
    let bars = |w: &Waveform| {
        calls(w).iter().any(
            |call| matches!(call, PaintCall::FillRect(r, Color::BLACK) if r.h == 10 && r.w == 3),
        )
    };

    assert!(triangle(fixture.waveform()) && !bars(fixture.waveform()));

    fixture.click(PLAY);

    assert!(bars(fixture.waveform()));

    fixture.click(LOOP);

    // The Loop button is inverted.
    assert!(calls(fixture.waveform()).contains(&PaintCall::FillRect(
        Rect::new(64, 214, 30, 22),
        Color::BLACK
    )));
}

#[test]
fn home_end_escape_and_the_arrows() {
    let mut fixture = Fixture::zoomed();

    fixture.drag(point(x(1.0), LANE_Y), point(x(2.0), LANE_Y));
    fixture.reported();
    fixture.key(Key::Escape);
    fixture.key(Key::End);
    fixture.key(Key::Home);

    assert_eq!(
        fixture.reported(),
        [
            "SelectionCleared",
            "PlayheadMoved { at: 10.0 }",
            "PlayheadMoved { at: 0.0 }"
        ]
    );

    let before = fixture.waveform().visible_time().0;

    fixture.key(Key::Right);

    assert!(fixture.waveform().visible_time().0 > before);

    fixture.key(Key::Left);

    assert_eq!(fixture.waveform().visible_time().0, before);
}

#[test]
fn the_wheel_scrolls_and_ctrl_zooms_around_the_pointer() {
    let mut fixture = Fixture::zoomed();

    fixture.wheel(point(300, LANE_Y), point(0, -1), Modifiers::empty());

    assert_eq!(fixture.waveform().visible_time().0, 0.4);

    // The time under the pointer stays under it.
    let under = |w: &Waveform| w.visible_time().0 + 199.0 * w.get_frames_per_pixel() / 1_000.0;
    let before = under(fixture.waveform());

    fixture.wheel(point(200, LANE_Y), point(0, 1), Modifiers::CTRL);

    assert!(fixture.waveform().get_frames_per_pixel() < 10.0);
    assert!((under(fixture.waveform()) - before).abs() < 0.001);
}

#[test]
fn the_scroll_bar_follows_the_lanes_and_moves_them() {
    let mut fixture = Fixture::zoomed();
    let bar = fixture
        .engine
        .widgets()
        .part(fixture.waveform, "time")
        .unwrap();

    assert!(
        fixture
            .engine
            .widgets()
            .get_as::<ScrollBar>(bar)
            .unwrap()
            .is_enabled()
    );

    fixture.change(|w| w.scroll_to(4.02));

    let value = fixture
        .engine
        .widgets()
        .get_as::<ScrollBar>(bar)
        .unwrap()
        .get_value();

    assert!(value > 0.999, "{value}");

    // Shown whole, there is nothing to scroll.
    fixture.change(Waveform::zoom_to_fit);

    assert!(
        !fixture
            .engine
            .widgets()
            .get_as::<ScrollBar>(bar)
            .unwrap()
            .is_enabled()
    );
}

#[test]
fn changing_the_waveform_from_code_reports_nothing() {
    let mut fixture = Fixture::zoomed();

    fixture.change(|w| {
        w.set_selection(Some((1.0, 2.0)));
        w.set_markers([0.5]);
        w.add_marker(0.75);
        w.set_playhead(3.0);
        w.set_looping(true);
    });

    assert!(fixture.reported().is_empty());
    assert_eq!(fixture.waveform().get_markers(), [0.5, 0.75]);
}

#[test]
fn new_audio_clears_the_selection_markers_and_playhead() {
    let mut fixture = Fixture::zoomed();

    fixture.change(|w| {
        w.set_selection(Some((1.0, 2.0)));
        w.add_marker(0.5);
        w.set_playhead(3.0);
        w.play();
        w.set_audio(500, vec![vec![0.0; 1_000]]);
    });

    let waveform = fixture.waveform();

    assert_eq!(waveform.get_selection(), None);
    assert!(waveform.get_markers().is_empty());
    assert_eq!(waveform.get_playhead(), 0.0);
    assert!(!waveform.is_playing());
    assert_eq!(waveform.duration(), 2.0);
    assert_eq!(waveform.channel_count(), 1);
}

#[test]
fn with_no_audio_the_buttons_are_dimmed_and_do_nothing() {
    let mut fixture = Fixture::with(Waveform::new());

    fixture.click(PLAY);
    fixture.click(point(300, LANE_Y));
    fixture.key(Key::Char('m'));

    assert!(fixture.reported().is_empty());
    assert!(!fixture.waveform().is_playing());
    assert!(
        calls(fixture.waveform())
            .iter()
            .any(|call| matches!(call, PaintCall::DitherOverlay(..)))
    );
}

#[test]
fn the_looping_property_and_the_screen_reader() {
    let mut waveform = ten_seconds();

    assert!(
        waveform
            .set_property("looping", &PropertyValue::Bool(true))
            .unwrap()
    );
    assert!(waveform.is_looping());
    assert!(
        waveform
            .set_property("looping", &PropertyValue::Int(1))
            .is_err()
    );

    waveform.set_selection(Some((1.0, 2.0)));

    assert_eq!(
        waveform.accessibility().value.as_deref(),
        Some("stopped at 0:00.000 of 0:10.000, selection 0:01.000 to 0:02.000")
    );
}
