// Log View Tests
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

//! Tests that drive a log view through a headless engine, frame by frame, the way `Engine::run`
//! does: input is dispatched, the frame is drawn (which arranges the scroll bar), and the queued
//! events reach the callbacks.

use std::time::Instant;

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::log_view::{LogLevel, LogView, LogViewCallbacks, ROW_HEIGHT};
use pushrod_widgets::scroll_bar::ScrollBar;

/// The window's width and height.
const WINDOW: (u32, u32) = (420, 200);

/// Where the view is in the window.
const AT: Point = Point { x: 10, y: 10 };

/// How many rows the view shows.
const ROWS: u32 = 5;

/// A window holding a log view at (10, 10), with the lines the application was asked to jump to.
struct Fixture {
    engine: Engine<Vec<String>>,
    backend: HeadlessBackend,
    log: Vec<String>,
    view: WidgetId,
}

impl Fixture {
    /// Builds the window with a view that keeps `max_lines`, and draws it.
    ///
    /// # Arguments
    ///
    /// * `max_lines` - The most lines the view keeps.
    fn new(max_lines: usize) -> Self {
        let mut engine: Engine<Vec<String>> = Engine::new(size(WINDOW.0, WINDOW.1), 30);
        let view = engine.add_widget(
            LogView::new(max_lines)
                .at(AT.x, AT.y)
                .size(400, ROWS * ROW_HEIGHT + 2),
        );

        engine.on_line_activate(view, |log: &mut Vec<String>, _ui, _id, number, text| {
            log.push(format!("{number}: {text}"));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(WINDOW.0, WINDOW.1)),
            log: Vec::new(),
            view,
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

    /// Returns the view.
    fn view(&mut self) -> &mut LogView {
        self.engine
            .widgets()
            .get_as_mut::<LogView>(self.view)
            .unwrap()
    }

    /// Appends `count` numbered plain lines and draws.
    ///
    /// # Arguments
    ///
    /// * `count` - How many.
    fn append(&mut self, count: usize) {
        for n in 0..count {
            self.view().append(&format!("line {n}"), LogLevel::Plain);
        }

        self.frame();
    }

    /// Returns the middle of a row, in window coordinates.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, the first shown being 0.
    fn row(&self, row: u32) -> Point {
        point(
            AT.x + 100,
            AT.y + 1 + (row * ROW_HEIGHT + ROW_HEIGHT / 2) as i32,
        )
    }

    /// Clicks at a window position, with the click count and modifiers.
    ///
    /// # Arguments
    ///
    /// * `position` - Where.
    /// * `clicks` - 1 for a click, 2 for a double-click.
    fn click(&mut self, position: Point, clicks: u8) {
        self.engine
            .dispatch(InputEvent::MouseMove { position }, &mut self.log);

        for event in [
            InputEvent::MouseDown {
                position,
                button: MouseButton::Left,
                clicks,
            },
            InputEvent::MouseUp {
                position,
                button: MouseButton::Left,
                clicks,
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
    /// * `modifiers` - The modifier keys held.
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.engine.dispatch(
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat: false,
            },
            &mut self.log,
        );
        self.frame();
    }

    /// Scrolls the wheel over the view.
    ///
    /// # Arguments
    ///
    /// * `steps` - Wheel steps; positive scrolls up (towards older lines).
    fn wheel(&mut self, steps: i32) {
        self.engine.dispatch(
            InputEvent::MouseMove {
                position: self.row(1),
            },
            &mut self.log,
        );
        self.engine
            .dispatch(InputEvent::wheel(point(0, steps)), &mut self.log);
        self.frame();
    }

    /// Gives the view the keyboard focus.
    fn focus(&mut self) {
        assert!(self.engine.widgets().set_focus(self.view));
        self.frame();
    }
}

#[test]
fn the_view_follows_new_lines_until_the_wheel_scrolls_it_up() {
    let mut fixture = Fixture::new(1000);

    fixture.append(20);
    assert!(fixture.view().is_following());
    assert_eq!(fixture.view().first_visible(), 15);

    fixture.wheel(1);
    assert!(!fixture.view().is_following());
    assert_eq!(fixture.view().first_visible(), 12);

    fixture.append(5);
    assert_eq!(fixture.view().first_visible(), 12);
    assert!(fixture.view().jump_visible());

    fixture.wheel(-100);
    assert!(fixture.view().is_following());
    assert_eq!(fixture.view().first_visible(), 20);
}

#[test]
fn clicking_the_jump_button_follows_the_tail_again() {
    let mut fixture = Fixture::new(1000);

    fixture.append(30);
    fixture.wheel(5);
    assert!(fixture.view().jump_visible());

    let jump = fixture.view().jump_rect();

    fixture.click(point(AT.x + jump.x + 10, AT.y + jump.y + 10), 1);

    assert!(fixture.view().is_following());
    assert_eq!(fixture.view().first_visible(), 25);
}

#[test]
fn the_scroll_bar_follows_the_view_and_moves_it() {
    let mut fixture = Fixture::new(1000);

    fixture.append(50);

    let bar = fixture.view().scroll_bar().unwrap();
    let value = |f: &mut Fixture| {
        f.engine
            .widgets()
            .get_as::<ScrollBar>(bar)
            .unwrap()
            .get_value()
    };

    assert!((value(&mut fixture) - 1.0).abs() < 1e-9);

    fixture
        .engine
        .widgets()
        .get_as_mut::<ScrollBar>(bar)
        .unwrap()
        .set_value(0.0);
    fixture.frame();
    fixture.wheel(1);
    fixture.wheel(-1);
    fixture.wheel(1);

    assert!(!fixture.view().is_following());
    assert!(value(&mut fixture) < 1.0);
}

#[test]
fn clicking_selects_a_line_and_shift_click_extends() {
    let mut fixture = Fixture::new(1000);

    fixture.append(20);
    fixture.click(fixture.row(1), 1);
    assert_eq!(fixture.view().selection(), Some((16, 16)));

    let third = fixture.row(3);

    fixture.engine.dispatch(
        InputEvent::ModifiersChanged(Modifiers::SHIFT),
        &mut fixture.log,
    );
    fixture.click(third, 1);

    assert_eq!(fixture.view().selection(), Some((16, 18)));
    assert_eq!(
        fixture.view().selected_text().as_deref(),
        Some("line 16\nline 17\nline 18")
    );
}

#[test]
fn double_clicking_a_line_reports_it() {
    let mut fixture = Fixture::new(1000);

    fixture.append(20);
    fixture.click(fixture.row(2), 2);

    assert_eq!(fixture.log, ["17: line 17"]);
}

#[test]
fn the_keyboard_moves_the_selection_and_copies_it() {
    let mut fixture = Fixture::new(1000);

    fixture.append(20);
    fixture.focus();
    fixture.key(Key::Char('a'), Modifiers::CTRL);
    assert_eq!(fixture.view().selection(), Some((0, 19)));
    assert!(!fixture.view().is_following() || fixture.view().first_visible() == 15);

    fixture.key(Key::Char('c'), Modifiers::CTRL);
    // The run loop hands the text to the backend; a test reads it from the cache.
    let copied = fixture
        .engine
        .widgets()
        .take_clipboard_write()
        .unwrap_or_default();

    assert!(copied.starts_with("line 0\nline 1\n"));
    assert!(copied.ends_with("line 19"));

    fixture.key(Key::Home, Modifiers::empty());
    assert_eq!(fixture.view().selection(), Some((0, 0)));
    assert_eq!(fixture.view().first_visible(), 0);

    fixture.key(Key::Down, Modifiers::SHIFT);
    fixture.key(Key::Down, Modifiers::SHIFT);
    assert_eq!(fixture.view().selection(), Some((0, 2)));

    fixture.key(Key::Return, Modifiers::empty());
    assert_eq!(fixture.log, ["2: line 2"]);

    fixture.key(Key::End, Modifiers::empty());
    assert!(fixture.view().is_following());
    assert_eq!(fixture.view().selection(), Some((19, 19)));
}

#[test]
fn appending_a_hundred_thousand_lines_keeps_only_the_newest() {
    let mut fixture = Fixture::new(2000);

    for n in 0..100_000 {
        fixture.view().append(&format!("line {n}"), LogLevel::Plain);
    }

    fixture.frame();

    assert_eq!(fixture.view().len(), 2000);
    assert_eq!(fixture.view().first_number(), 98_000);
    assert!(fixture.view().is_following());
    assert_eq!(
        fixture.view().get_line(99_999),
        Some(("line 99999", LogLevel::Plain))
    );
}

/// Paints a view into a recording painter.
///
/// # Arguments
///
/// * `view` - The view.
///
/// # Returns
///
/// The calls made.
fn painted(view: &LogView) -> Vec<PaintCall> {
    let mut painter = RecordingPainter::default();

    view.paint(&mut painter);
    painter.calls
}

/// Returns the text calls made, as their strings.
///
/// # Arguments
///
/// * `calls` - The calls.
fn texts(calls: &[PaintCall]) -> Vec<&str> {
    calls
        .iter()
        .filter_map(|call| match call {
            PaintCall::Text(_, text, _) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn only_the_lines_in_view_are_drawn() {
    let mut view = LogView::new(200_000).size(400, ROWS * ROW_HEIGHT + 2);

    for n in 0..100_000 {
        view.append(&format!("line {n}"), LogLevel::Plain);
    }

    assert_eq!(
        texts(&painted(&view)),
        [
            "line 99995",
            "line 99996",
            "line 99997",
            "line 99998",
            "line 99999"
        ]
    );
}

#[test]
fn warnings_and_errors_have_a_marker_and_plain_lines_do_not() {
    let marks = |level| {
        let mut view = LogView::new(10).size(400, ROWS * ROW_HEIGHT + 2);

        view.append("text", level);

        painted(&view)
            .into_iter()
            .filter(|call| match call {
                PaintCall::Line(from, to, _) => from.y != to.y || from.x != to.x,
                PaintCall::FillRect(rect, _) => rect.w == 10 && rect.h == 10,
                _ => false,
            })
            .count()
    };

    assert_eq!(marks(LogLevel::Plain), 0);
    assert_eq!(marks(LogLevel::Info), 0);
    // A triangle is three lines; a square is one fill.
    assert_eq!(marks(LogLevel::Warning), 3);
    assert_eq!(marks(LogLevel::Error), 1);
}

#[test]
fn selected_lines_are_drawn_inverted() {
    let mut view = LogView::new(10).size(400, ROWS * ROW_HEIGHT + 2);

    view.append("one", LogLevel::Plain);
    view.append("two", LogLevel::Plain);
    view.select(1, 1);

    let calls = painted(&view);

    assert!(calls.iter().any(
        |call| matches!(call, PaintCall::FillRect(rect, color) if rect.y == 1 + ROW_HEIGHT as i32 && *color == Color::BLACK)
    ));
    assert!(calls.iter().any(
        |call| matches!(call, PaintCall::Text(_, text, color) if text == "two" && *color == Color::WHITE)
    ));
}

#[test]
fn the_jump_button_is_drawn_only_while_not_following() {
    let mut view = LogView::new(100).size(400, ROWS * ROW_HEIGHT + 2);

    for n in 0..30 {
        view.append(&format!("line {n}"), LogLevel::Plain);
    }

    let jump = view.jump_rect();
    let drawn = |view: &LogView| {
        painted(view)
            .iter()
            .any(|call| matches!(call, PaintCall::FillRect(rect, _) if *rect == jump))
    };

    assert!(!drawn(&view));
    view.scroll_to(3);
    assert!(drawn(&view));
}
