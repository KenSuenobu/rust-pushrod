// Terminal View Tests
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

//! Tests that drive a terminal view through a headless engine, frame by frame, the way
//! `Engine::run` does: the mouse selects by character, word, and line, the keys copy and
//! scroll, the cursor blinks, wide characters and combining marks are drawn in their cells, and
//! a 200 by 60 screen under heavy output is drawn well inside a frame.

use std::time::{Duration, Instant};

use pushrod::accessibility::Role;
use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::terminal_view::{
    Cell, CellAttributes, CellStyle, CursorStyle, TerminalView, TerminalViewCallbacks, TextCopied,
};
use pushrod_widgets::scroll_bar::ScrollBar;

/// The window's width and height.
const WINDOW: (u32, u32) = (420, 200);

/// Where the view is in the window.
const AT: Point = Point { x: 10, y: 10 };

/// The view's screen: columns and rows.
const SCREEN: (usize, usize) = (40, 6);

/// The mockup's build output.
const BUILD: [&str; 6] = [
    "$ cargo build",
    "   Compiling contact-dialog v0.1.0",
    "warning: unused variable `count`",
    "  --> src/forms/main.rs:14:9",
    " error  mismatched types",
    "    Finished dev in 2.41s",
];

/// What the callbacks reported.
#[derive(Default)]
struct Log {
    /// From `on_copy`: the text copied.
    copied: Vec<String>,
    /// How many times the selection changed.
    selections: usize,
}

/// A window holding a terminal view at (10, 10).
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    view: WidgetId,
    now: Instant,
}

impl Fixture {
    /// Builds the window around a view showing the mockup's build output, and draws it.
    fn new() -> Self {
        let mut engine: Engine<Log> = Engine::new(size(WINDOW.0, WINDOW.1), 30);
        let mut terminal = TerminalView::new(SCREEN.0, SCREEN.1).at(AT.x, AT.y);

        for (row, text) in BUILD.into_iter().enumerate() {
            terminal.put_text(row, 0, text, CellStyle::new());
        }

        let view = engine.add_widget(terminal);

        engine.on_copy(view, |log: &mut Log, _ui, _id, text| {
            log.copied.push(text.to_string());
        });
        engine.on_selection_change(view, |log: &mut Log, _ui| log.selections += 1);

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(WINDOW.0, WINDOW.1)),
            log: Log::default(),
            view,
            now: Instant::now(),
        };

        fixture.frame();
        fixture
    }

    /// Draws a few frames and delivers what they queued.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(self.now, &mut self.log);
        }
    }

    /// Lets time pass, then draws.
    fn wait(&mut self, millis: u64) {
        self.now += Duration::from_millis(millis);
        self.engine.advance(self.now, &mut self.log);
        self.frame();
    }

    /// Returns the view.
    fn view(&mut self) -> &mut TerminalView {
        self.engine
            .widgets()
            .get_as_mut::<TerminalView>(self.view)
            .unwrap()
    }

    /// Returns the middle of a cell of the screen, in window coordinates.
    fn cell(&mut self, row: usize, column: usize) -> Point {
        let cell = self.view().cell_rect(row, column).unwrap();

        point(
            AT.x + cell.x + cell.w as i32 / 2,
            AT.y + cell.y + cell.h as i32 / 2,
        )
    }

    /// Sends one input event and draws.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Presses the left button on a cell, as the last press of a single, double, or triple
    /// click.
    fn press(&mut self, row: usize, column: usize, clicks: u8) {
        let position = self.cell(row, column);

        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks,
        });
    }

    /// Moves the pointer to a cell.
    fn move_to(&mut self, row: usize, column: usize) {
        let position = self.cell(row, column);

        self.send(InputEvent::MouseMove { position });
    }

    /// Releases the left button on a cell.
    fn release(&mut self, row: usize, column: usize) {
        let position = self.cell(row, column);

        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Clicks a cell once, twice, or three times.
    fn click(&mut self, row: usize, column: usize, clicks: u8) {
        for count in 1..=clicks {
            self.press(row, column, count);
            self.release(row, column);
        }
    }

    /// Drags from one cell to another.
    fn drag(&mut self, from: (usize, usize), to: (usize, usize)) {
        self.press(from.0, from.1, 1);
        self.move_to(to.0, to.1);
        self.release(to.0, to.1);
    }

    /// Presses a key with modifier keys held, and lets them go.
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
        self.send(InputEvent::ModifiersChanged(Modifiers::empty()));
    }

    /// Scrolls the wheel over the view; positive steps go back into the scrollback.
    fn wheel(&mut self, steps: i32) {
        let position = self.cell(2, 5);

        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::wheel(point(0, steps)));
    }

    /// Gives the view the keyboard focus.
    fn focus(&mut self) {
        assert!(self.engine.widgets().set_focus(self.view));
        self.frame();
    }

    /// Returns what was put on the clipboard since the last call.
    fn clipboard(&mut self) -> Option<String> {
        self.engine.widgets().take_clipboard_write()
    }

    /// Returns what the view paints now.
    fn calls(&mut self) -> Vec<PaintCall> {
        calls(self.view())
    }

    /// Writes 20 numbered lines, each scrolling the screen up, as a program's output does.
    fn output(&mut self) {
        let last = SCREEN.1 - 1;

        for n in 0..20 {
            self.view().scroll_up(1);
            self.view()
                .put_text(last, 0, &format!("output {n}"), CellStyle::new());
        }

        self.frame();
    }
}

/// Returns what a view paints.
fn calls(view: &TerminalView) -> Vec<PaintCall> {
    let mut painter = RecordingPainter::default();

    view.paint(&mut painter);
    painter.calls
}

/// Returns the texts a view draws, each with the rectangle it is centered in.
fn texts(view: &TerminalView) -> Vec<(Rect, String)> {
    calls(view)
        .into_iter()
        .filter_map(|call| match call {
            PaintCall::Text(area, text, _) => Some((area, text)),
            _ => None,
        })
        .collect()
}

#[test]
fn dragging_selects_by_character_and_ctrl_shift_c_copies_it() {
    let mut fixture = Fixture::new();

    // As in the mockup: from the "d" of "dialog" to the end of "warning".
    fixture.drag((1, 22), (2, 6));
    assert_eq!(
        fixture.view().selected_text().as_deref(),
        Some("ialog v0.1.0\nwarning")
    );
    assert_eq!(fixture.log.selections, 1);
    assert_eq!(
        fixture.engine.widgets().take_primary_write().as_deref(),
        Some("ialog v0.1.0\nwarning")
    );

    fixture.focus();
    fixture.key(Key::Char('c'), Modifiers::CTRL | Modifiers::SHIFT);

    assert_eq!(
        fixture.clipboard().as_deref(),
        Some("ialog v0.1.0\nwarning")
    );
    assert_eq!(fixture.log.copied, ["ialog v0.1.0\nwarning"]);

    // Dragging backwards selects the same cells.
    fixture.drag((2, 6), (1, 22));
    assert_eq!(
        fixture.view().selected_text().as_deref(),
        Some("ialog v0.1.0\nwarning")
    );
}

#[test]
fn a_double_click_selects_a_word_and_copies_it() {
    let mut fixture = Fixture::new();

    fixture.focus();
    fixture.click(1, 20, 2);
    assert_eq!(
        fixture.view().selected_text().as_deref(),
        Some("contact-dialog")
    );

    fixture.key(Key::Insert, Modifiers::CTRL);
    assert_eq!(fixture.clipboard().as_deref(), Some("contact-dialog"));
    assert_eq!(fixture.log.copied, ["contact-dialog"]);

    // A path with its line and column is one word; the arrow before it is another.
    fixture.click(3, 12, 2);
    assert_eq!(
        fixture.view().selected_text().as_deref(),
        Some("src/forms/main.rs:14:9")
    );

    // Dragging on after a double-click adds whole words.
    fixture.press(2, 10, 2);
    fixture.move_to(2, 20);
    fixture.release(2, 20);
    assert_eq!(
        fixture.view().selected_text().as_deref(),
        Some("unused variable")
    );
}

#[test]
fn a_triple_click_selects_a_line_and_copies_it() {
    let mut fixture = Fixture::new();

    fixture.focus();
    fixture.click(4, 12, 3);
    assert_eq!(
        fixture.view().selected_text().as_deref(),
        Some(" error  mismatched types")
    );

    fixture.key(Key::Char('c'), Modifiers::CTRL);
    assert_eq!(
        fixture.clipboard().as_deref(),
        Some(" error  mismatched types")
    );

    // Dragging on after a triple-click adds whole lines.
    fixture.press(4, 12, 3);
    fixture.move_to(5, 2);
    fixture.release(5, 2);
    assert_eq!(
        fixture.view().selected_text().as_deref(),
        Some(" error  mismatched types\n    Finished dev in 2.41s")
    );

    // Rows the emulator wrapped are one line: copied without a break, selected together.
    fixture.view().set_row_wrapped(2, true);
    fixture.click(3, 1, 3);
    assert_eq!(
        fixture.view().selected_text().as_deref(),
        Some("warning: unused variable `count`  --> src/forms/main.rs:14:9")
    );
}

#[test]
fn ctrl_c_is_left_to_the_application_unless_something_is_selected() {
    let mut fixture = Fixture::new();

    fixture.focus();
    fixture.key(Key::Char('c'), Modifiers::CTRL);
    fixture.key(Key::Char('c'), Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(fixture.clipboard(), None);
    assert!(fixture.log.copied.is_empty());

    fixture.click(0, 3, 2);
    fixture.key(Key::Char('c'), Modifiers::CTRL);
    assert_eq!(fixture.clipboard().as_deref(), Some("cargo"));
}

#[test]
fn a_click_selects_nothing_and_shift_click_extends_the_selection() {
    let mut fixture = Fixture::new();

    fixture.click(0, 3, 2);
    assert_eq!(fixture.log.selections, 1);

    // A click drops the selection, and is reported once.
    fixture.click(2, 3, 1);
    assert_eq!(fixture.view().selected_text(), None);
    assert_eq!(fixture.log.selections, 2);

    fixture.click(2, 3, 1);
    assert_eq!(fixture.log.selections, 2);

    fixture.drag((0, 2), (0, 6));
    assert_eq!(fixture.view().selected_text().as_deref(), Some("cargo"));

    let position = fixture.cell(0, 12);

    fixture.send(InputEvent::ModifiersChanged(Modifiers::SHIFT));
    fixture.send(InputEvent::MouseMove { position });
    fixture.send(InputEvent::MouseDown {
        position,
        button: MouseButton::Left,
        clicks: 1,
    });
    fixture.release(0, 12);
    assert_eq!(
        fixture.view().selected_text().as_deref(),
        Some("cargo build")
    );
}

#[test]
fn the_selection_is_drawn_inverted_up_to_the_end_of_each_line() {
    let mut fixture = Fixture::new();

    fixture.drag((1, 22), (2, 6));

    let drawn = fixture.calls();
    let cell = fixture.view().get_cell_size();
    let band = |row: u32, column: u32, columns: u32| {
        PaintCall::FillRect(
            Rect::new(
                3 + (column * cell.w) as i32,
                3 + (row * cell.h) as i32,
                columns * cell.w,
                cell.h,
            ),
            Color::BLACK,
        )
    };

    // Row 1 from column 22 to the end of its text, at column 33; row 2 up to column 6.
    assert!(drawn.contains(&band(1, 22, 12)));
    assert!(drawn.contains(&band(2, 0, 7)));
    assert!(drawn.iter().any(
        |call| matches!(call, PaintCall::Text(_, text, color) if text == "w" && *color == Color::WHITE)
    ));
}

#[test]
fn wide_characters_take_two_cells_and_marks_stay_on_their_letter() {
    let mut view = TerminalView::new(20, 2);

    view.put_text(0, 0, "a語b", CellStyle::new());
    view.put_text(1, 0, "cafe\u{301} ok", CellStyle::new());

    let cell = view.get_cell_size();
    // Text is centered in a rectangle one cell wider on each side than its cells.
    let around = |row: u32, column: u32, columns: u32| {
        Rect::new(
            3 + (column * cell.w) as i32 - cell.w as i32,
            3 + (row * cell.h) as i32,
            (columns + 2) * cell.w,
            cell.h,
        )
    };

    assert_eq!(
        texts(&view),
        [
            (around(0, 0, 1), "a".to_string()),
            (around(0, 1, 2), "語".to_string()),
            (around(0, 3, 1), "b".to_string()),
            (around(1, 0, 1), "c".to_string()),
            (around(1, 1, 1), "a".to_string()),
            (around(1, 2, 1), "f".to_string()),
            (around(1, 3, 1), "e\u{301}".to_string()),
            (around(1, 5, 1), "o".to_string()),
            (around(1, 6, 1), "k".to_string()),
        ]
    );
    assert!(view.get_cell(0, 1).unwrap().is_wide());
    assert_eq!(view.get_cell(0, 2).unwrap().text(), "");
    assert_eq!(view.get_cell(1, 3).unwrap().marks(), "\u{301}");
    assert_eq!(view.row_text(0), "a語b");
}

#[test]
fn a_font_whose_letters_fill_a_cell_draws_neighbors_as_one_text() {
    // The recording painter's letters are half the font size wide: 6 pixels at 13.
    let mut view = TerminalView::new(20, 1).cell_size(6, 16);
    let green = CellStyle::new().foreground(Color::RGB(40, 110, 50));

    view.put_text(0, 0, "cafe\u{301} 語 ", CellStyle::new());
    view.put_text(0, 8, "done now", green);

    let drawn: Vec<String> = texts(&view).into_iter().map(|(_, text)| text).collect();

    assert_eq!(drawn, ["caf", "e\u{301}", "語", "done now"]);
}

#[test]
fn clicking_either_half_of_a_wide_character_selects_it_once() {
    let mut fixture = Fixture::new();

    fixture.view().put_text(0, 0, "日本語 ok", CellStyle::new());
    fixture.frame();

    // From the second half of the first character to the first half of the third.
    fixture.drag((0, 1), (0, 4));
    assert_eq!(fixture.view().selected_text().as_deref(), Some("日本語"));

    fixture.click(0, 3, 2);
    assert_eq!(fixture.view().selected_text().as_deref(), Some("日本語"));
}

#[test]
fn cells_are_drawn_in_their_colors_and_attributes() {
    let mut view = TerminalView::new(20, 3);
    let red = Color::RGB(176, 0, 0);
    let cell = view.get_cell_size();

    view.put_text(
        0,
        0,
        "err",
        CellStyle::new()
            .foreground(red)
            .attributes(CellAttributes::INVERSE | CellAttributes::BOLD),
    );
    view.put_text(
        1,
        0,
        "ul",
        CellStyle::new().attributes(CellAttributes::UNDERLINE),
    );
    view.set_cell(
        2,
        0,
        Cell::new('d').style(CellStyle::new().attributes(CellAttributes::DIM)),
    );
    view.set_cursor_visible(false);

    let drawn = calls(&view);

    // Inverse: the red is behind white letters.
    assert!(drawn.contains(&PaintCall::FillRect(
        Rect::new(3, 3, 3 * cell.w, cell.h),
        red
    )));
    assert!(
        drawn
            .iter()
            .any(|call| matches!(call, PaintCall::Text(_, text, color)
                if text == "e" && *color == Color::WHITE))
    );
    // Underline: a line one pixel thick under both cells.
    assert!(drawn.contains(&PaintCall::FillRect(
        Rect::new(3, 3 + 2 * cell.h as i32 - 2, 2 * cell.w, 1),
        Color::BLACK
    )));
    // Dim: halfway to the background.
    assert!(
        drawn
            .iter()
            .any(|call| matches!(call, PaintCall::Text(_, text, color)
                if text == "d" && *color == Color::RGB(127, 127, 127)))
    );
}

#[test]
fn the_wheel_and_the_keys_scroll_through_the_scrollback() {
    let mut fixture = Fixture::new();

    fixture.output();
    assert_eq!(fixture.view().scrollback_len(), 20);
    assert_eq!(fixture.view().scroll_offset(), 0);

    fixture.wheel(1);
    assert_eq!(fixture.view().scroll_offset(), 3);

    // Output goes on: the view stays on its lines.
    fixture.view().scroll_up(1);
    fixture.frame();
    assert_eq!(fixture.view().scroll_offset(), 4);

    fixture.focus();
    fixture.key(Key::PageUp, Modifiers::SHIFT);
    assert_eq!(fixture.view().scroll_offset(), 9);

    fixture.key(Key::Home, Modifiers::SHIFT);
    assert_eq!(fixture.view().scroll_offset(), 21);
    assert_eq!(
        texts(fixture.view()).first().map(|(_, text)| text.clone()),
        Some("$".to_string())
    );

    fixture.key(Key::PageDown, Modifiers::SHIFT);
    assert_eq!(fixture.view().scroll_offset(), 16);

    fixture.key(Key::End, Modifiers::SHIFT);
    assert_eq!(fixture.view().scroll_offset(), 0);

    // Without Shift, the keys are the application's.
    fixture.key(Key::PageUp, Modifiers::empty());
    assert_eq!(fixture.view().scroll_offset(), 0);
}

#[test]
fn the_scroll_bar_shows_and_sets_what_is_in_view() {
    let mut fixture = Fixture::new();

    fixture.output();

    let bar = fixture.view().scroll_bar().unwrap();
    let value = |fixture: &mut Fixture| {
        fixture
            .engine
            .widgets()
            .get_as::<ScrollBar>(bar)
            .unwrap()
            .get_value()
    };

    assert_eq!(value(&mut fixture), 1.0);

    fixture.view().set_scroll_offset(5);
    fixture.frame();
    assert_eq!(value(&mut fixture), 0.75);

    // The bar's up arrow is its top square: one line back.
    let width = fixture.view().get_size().w as i32;
    let position = point(AT.x + width - 8, AT.y + 8);

    fixture.send(InputEvent::MouseMove { position });
    fixture.send(InputEvent::MouseDown {
        position,
        button: MouseButton::Left,
        clicks: 1,
    });
    fixture.send(InputEvent::MouseUp {
        position,
        button: MouseButton::Left,
        clicks: 1,
    });
    assert_eq!(fixture.view().scroll_offset(), 6);
}

#[test]
fn selected_text_stays_selected_while_it_scrolls_into_the_scrollback() {
    let mut fixture = Fixture::new();

    fixture.click(1, 20, 2);
    fixture.output();

    assert_eq!(
        fixture.view().selected_text().as_deref(),
        Some("contact-dialog")
    );

    // Once the scrollback drops the line, nothing is selected.
    fixture.view().set_scrollback(3);
    assert_eq!(fixture.view().selected_text(), None);
}

#[test]
fn a_blinking_cursor_hides_and_shows_while_the_view_has_the_focus() {
    let mut fixture = Fixture::new();
    let block = |fixture: &mut Fixture| {
        let cell = fixture.view().cell_rect(5, 30).unwrap();

        fixture
            .calls()
            .contains(&PaintCall::FillRect(cell, Color::BLACK))
    };

    fixture.view().set_cursor(5, 30);
    fixture.view().set_cursor_blinking(true);
    fixture.frame();

    // Without the focus: a hollow box, which does not blink.
    assert!(!block(&mut fixture));
    fixture.wait(600);
    assert!(!block(&mut fixture));

    fixture.focus();
    assert!(block(&mut fixture));

    fixture.wait(300);
    fixture.wait(300);
    assert!(!block(&mut fixture));

    fixture.wait(300);
    fixture.wait(300);
    assert!(block(&mut fixture));

    // A steady cursor stays.
    fixture.view().set_cursor_blinking(false);
    fixture.wait(300);
    fixture.wait(300);
    fixture.wait(300);
    assert!(block(&mut fixture));
}

#[test]
fn the_cursor_has_three_shapes() {
    let mut fixture = Fixture::new();

    fixture.view().set_cursor(5, 30);
    fixture.focus();

    let cell = fixture.view().cell_rect(5, 30).unwrap();

    fixture.view().set_cursor_style(CursorStyle::Bar);
    assert!(fixture.calls().contains(&PaintCall::FillRect(
        Rect::new(cell.x, cell.y, 2, cell.h),
        Color::BLACK
    )));

    fixture.view().set_cursor_style(CursorStyle::Underline);
    assert!(fixture.calls().contains(&PaintCall::FillRect(
        Rect::new(cell.x, cell.y + cell.h as i32 - 2, cell.w, 2),
        Color::BLACK
    )));

    fixture.view().set_cursor_style(CursorStyle::Block);
    assert!(
        fixture
            .calls()
            .contains(&PaintCall::FillRect(cell, Color::BLACK))
    );
    assert_eq!(fixture.view().get_cursor(), (5, 30));
}

#[test]
fn a_200_by_60_screen_under_heavy_output_draws_well_inside_a_frame() {
    let mut view = TerminalView::new(200, 60);
    let styles = [
        CellStyle::new(),
        CellStyle::new().foreground(Color::RGB(40, 110, 50)),
        CellStyle::new().attributes(CellAttributes::BOLD),
        CellStyle::new()
            .background(Color::RGB(176, 0, 0))
            .attributes(CellAttributes::UNDERLINE),
    ];
    // A line of output: 200 columns in runs of four styles.
    let write = |view: &mut TerminalView, row: usize, seed: usize| {
        let mut column = 0;

        for run in 0..8 {
            let text = format!("{:<25}", format!("out-{seed}-{run} main.rs:{run}"));

            column = view.put_text(row, column, &text, styles[(seed + run) % styles.len()]);
        }
    };
    let paint = |view: &TerminalView| {
        let mut painter = RecordingPainter::default();

        view.paint(&mut painter);
        painter.calls.len()
    };

    for row in 0..60 {
        write(&mut view, row, row);
    }

    paint(&view);

    // The usual case: each frame a few lines arrive at the bottom, and the rest scrolls.
    let scrolling = (0..30)
        .map(|frame| {
            let start = Instant::now();

            for line in 0..3 {
                view.scroll_up(1);
                write(&mut view, 59, frame * 3 + line);
            }

            view.set_cursor(59, 199);
            paint(&view);
            start.elapsed()
        })
        .min()
        .unwrap();

    // The worst case: a program redraws every cell of the screen, each frame.
    let redrawing = (0..10)
        .map(|frame| {
            let start = Instant::now();

            for row in 0..60 {
                write(&mut view, row, frame + row);
            }

            paint(&view);
            start.elapsed()
        })
        .min()
        .unwrap();

    // 60 frames a second leave 16 milliseconds for each.
    assert!(scrolling < Duration::from_millis(16), "{scrolling:?}");
    assert!(redrawing < Duration::from_millis(16), "{redrawing:?}");
    assert_eq!(view.scrollback_len(), 90);
    assert!(view.row_text(59).starts_with("out-"));
}

#[test]
fn a_screen_reader_hears_the_screen_or_the_selection() {
    let mut fixture = Fixture::new();
    let info = fixture.view().accessibility();

    assert_eq!(info.role, Role::Group);
    assert_eq!(info.name, "Terminal");
    assert_eq!(info.value, Some(BUILD.join("\n")));

    fixture.click(1, 20, 2);
    assert_eq!(
        fixture.view().accessibility().value.as_deref(),
        Some("contact-dialog")
    );
}

#[test]
fn copying_posts_the_text_to_every_listener() {
    let mut fixture = Fixture::new();

    fixture
        .engine
        .on_custom::<TextCopied, _>(|log: &mut Log, _ui, _source, copied| {
            log.copied.push(format!("custom: {}", copied.text));
        });
    fixture.focus();
    fixture.view().select_all();
    fixture.key(Key::Char('c'), Modifiers::CTRL | Modifiers::SHIFT);

    assert_eq!(fixture.log.copied.len(), 2);
    assert!(fixture.log.copied.contains(&BUILD.join("\n")));
    assert!(
        fixture
            .log
            .copied
            .contains(&format!("custom: {}", BUILD.join("\n")))
    );
}
