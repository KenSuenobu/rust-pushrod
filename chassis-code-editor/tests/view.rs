//! Tests for the `CodeEditor` view: the gutter, visible-line rendering, the current line, the
//! caret, and scrolling, in a headless window.

#![cfg(feature = "view")]

use chassis_code_editor::gutter::gutter_width;
use chassis_code_editor::style::{
    CURRENT_LINE_COLOR, GUTTER_COLOR, NUMBER_COLOR, digits, display_columns, expand_tabs,
};
use chassis_code_editor::{
    CodeEditor, Command, EditorLine, Gutter, Movement, Selection, Transaction,
};
use pushrod::backend::headless::{HeadlessBackend, PaintCall};
use pushrod::color::Color;
use pushrod::drawing_mode::DrawingMode;
use pushrod::engine::Engine;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::InputEvent;
use pushrod::widget::WidgetId;
use std::time::Duration;

/// What the callbacks saw, in order.
type Log = Vec<String>;

/// A window with one 400 by 200 editor at (10, 10): ten 18-pixel lines fit.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    id: WidgetId,
}

impl Fixture {
    /// Builds the window around an editor and draws the first frame.
    fn new(editor: CodeEditor) -> Self {
        Self::with_backend(editor, HeadlessBackend::new(size(500, 300)))
    }

    /// Builds the window around an editor on a backend and draws the first frame.
    fn with_backend(editor: CodeEditor, backend: HeadlessBackend) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(500, 300), 60);
        let id = engine.add_widget(editor.at(10, 10).size(400, 200));

        engine.on_viewport_change(id, |log, _, offset| {
            log.push(format!("viewport {} {}", offset.x, offset.y))
        });

        let mut fixture = Self {
            engine,
            backend,
            log: Log::new(),
            id,
        };

        fixture.frame();
        fixture.frame();
        fixture.log.clear();
        fixture
    }

    /// An editor on a file of `lines` numbered lines.
    fn numbered(lines: usize) -> Self {
        Self::new(CodeEditor::from_text(&numbered_text(lines)))
    }

    /// Draws a frame and delivers the events it queued.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.run_idle(&mut self.log);
    }

    /// Sends an input event, then draws a frame.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Gives the editor the focus and draws a frame.
    fn focus(&mut self) {
        let id = self.id;

        self.engine.widgets().set_focus(id);
        self.frame();
    }

    /// Lets time pass for the animation ticks, then draws a frame.
    fn tick(&mut self, ms: u64) {
        self.engine.widgets().tick(Duration::from_millis(ms));
        self.frame();
    }

    /// The editor.
    fn editor(&mut self) -> &mut CodeEditor {
        self.engine
            .widgets()
            .get_as_mut::<CodeEditor>(self.id)
            .unwrap()
    }

    /// The lines shown, top to bottom: each line widget's line and text.
    fn shown(&mut self) -> Vec<(usize, String)> {
        let ids = self.editor().text_area();
        let mut shown: Vec<(i32, usize, String)> = ids
            .into_iter()
            .filter_map(|id| {
                let widget = self.engine.widgets().get(id)?;

                if widget.is_hidden() {
                    return None;
                }

                let y = widget.get_origin().y;
                let line = self.engine.widgets().get_as::<EditorLine>(id)?;

                Some((y, line.line_index()?, line.text().to_string()))
            })
            .collect();

        shown.sort();
        shown
            .into_iter()
            .map(|(_, line, text)| (line, text))
            .collect()
    }

    /// The line widget showing a line.
    fn line_widget(&mut self, line: usize) -> WidgetId {
        let ids = self.editor().text_area();

        ids.into_iter()
            .find(|&id| {
                self.engine
                    .widgets()
                    .get_as::<EditorLine>(id)
                    .and_then(EditorLine::line_index)
                    == Some(line)
            })
            .unwrap()
    }

    /// The line widgets repainted since `painted` was last cleared.
    fn repainted_lines(&mut self) -> Vec<WidgetId> {
        let lines = self.editor().text_area();

        self.backend
            .painted
            .iter()
            .map(|(id, _)| *id)
            .filter(|id| lines.contains(id))
            .collect()
    }

    /// The calls made by the latest paint of a widget.
    fn paint_of(&self, id: WidgetId) -> Vec<PaintCall> {
        self.backend
            .painted
            .iter()
            .rev()
            .find(|(painted, _)| *painted == id)
            .map(|(_, calls)| calls.clone())
            .unwrap_or_default()
    }
}

/// A text of `lines` lines, `let row_<n> = table.row(<n>);` counted from one.
fn numbered_text(lines: usize) -> String {
    (1..=lines)
        .map(|n| format!("let row_{n} = table.row({n});"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn tabs_expand_to_the_next_stop() {
    assert_eq!(expand_tabs("\tx", 4), "    x");
    assert_eq!(expand_tabs("ab\tc", 4), "ab  c");
    assert_eq!(expand_tabs("abcd\te", 4), "abcd    e");
    assert_eq!(expand_tabs("\t", 0), " ");
    assert_eq!(display_columns("a\tb", 8), 9);
    assert_eq!(display_columns("größe", 4), 5);
}

#[test]
fn the_gutter_grows_with_the_digits_of_the_last_line() {
    assert_eq!(digits(0), 1);
    assert_eq!(digits(9), 1);
    assert_eq!(digits(10), 2);
    assert_eq!(digits(5_000), 4);
    assert_eq!(gutter_width(1), 34);
    assert_eq!(gutter_width(999), 35);
    assert_eq!(gutter_width(5_000), 42);
    assert_eq!(gutter_width(100_000), 56);
}

#[test]
fn only_the_visible_lines_of_a_large_file_are_laid_out_and_drawn() {
    let mut f = Fixture::numbered(5_000);

    assert_eq!(f.editor().line_count(), 5_000);
    assert_eq!(f.editor().visible_lines(), 10);

    let shown = f.shown();

    assert_eq!(shown.len(), 10);
    assert_eq!(shown[0], (0, "let row_1 = table.row(1);".to_string()));

    // Only as many line widgets as fit exist, whatever the length of the file.
    assert!(f.editor().text_area().len() <= 11);

    let texts = f
        .backend
        .painted
        .iter()
        .flat_map(|(_, calls)| calls.iter())
        .filter(|call| matches!(call, PaintCall::Text(_, text, _) if text.starts_with("let ")))
        .count();

    assert_eq!(texts, 10);
}

#[test]
fn scrolling_to_line_4096_shows_it_at_the_top() {
    let mut f = Fixture::numbered(5_000);

    f.editor().scroll_to_line(4_095);
    f.frame();

    assert_eq!(f.editor().first_visible_line(), 4_095);
    assert_eq!(
        f.shown().first(),
        Some(&(4_095, "let row_4096 = table.row(4096);".to_string()))
    );
    assert_eq!(f.shown().len(), 10);
    assert_eq!(f.log, vec!["viewport 0 4095"]);

    let gutter = f.editor().gutter();
    let gutter = f.engine.widgets().get_as::<Gutter>(gutter).unwrap();

    assert_eq!((gutter.first_line(), gutter.line_count()), (4_095, 10));
}

#[test]
fn scrolling_stops_with_the_last_line_at_the_bottom() {
    let mut f = Fixture::numbered(5_000);

    f.editor().scroll_to_line(1_000_000);
    f.frame();

    assert_eq!(f.editor().first_visible_line(), 4_990);
    assert_eq!(f.shown().last().unwrap().0, 4_999);
}

#[test]
fn the_wheel_scrolls_three_lines_a_notch_and_reports_the_viewport() {
    let mut f = Fixture::numbered(5_000);

    f.send(InputEvent::MouseMove {
        position: point(200, 60),
    });
    f.send(InputEvent::wheel(point(0, -2)));

    assert_eq!(f.editor().first_visible_line(), 6);
    assert_eq!(f.log, vec!["viewport 0 6"]);

    // A trackpad's fractions add up before the editor scrolls.
    f.send(InputEvent::precise_wheel(pushrod::geometry::Vector::new(
        0.0, -0.2,
    )));
    assert_eq!(f.editor().first_visible_line(), 6);
    f.send(InputEvent::precise_wheel(pushrod::geometry::Vector::new(
        0.0, -0.2,
    )));
    assert_eq!(f.editor().first_visible_line(), 7);
}

#[test]
fn scrolling_one_line_paints_only_the_line_that_scrolls_in() {
    let mut f = Fixture::numbered(5_000);

    f.editor().scroll_to_line(100);
    f.frame();
    f.backend.painted.clear();

    f.editor().scroll_to_line(101);
    f.frame();

    let repainted = f.repainted_lines();

    assert_eq!(repainted.len(), 1);
    assert_eq!(
        f.engine
            .widgets()
            .get_as::<EditorLine>(repainted[0])
            .unwrap()
            .line_index(),
        Some(110)
    );
}

#[test]
fn typing_repaints_only_the_edited_line() {
    let mut f = Fixture::numbered(5_000);

    f.editor().scroll_to_line(4_095);
    f.editor().execute(Command::Move(Movement::DocumentStart));
    f.frame();

    let caret = f.editor().editor().document().line_start(4_099) + 4;

    f.editor().set_selection(Selection::caret_at(caret));
    f.focus();
    f.frame();
    f.backend.painted.clear();

    f.send(InputEvent::Text("x".into()));

    let edited = f.line_widget(4_099);

    assert_eq!(f.repainted_lines(), vec![edited]);
    assert_eq!(
        f.editor().editor().document().line(4_099),
        "let xrow_4100 = table.row(4100);"
    );

    let gutter = f.editor().gutter();

    assert!(f.backend.painted.iter().all(|(id, _)| *id != gutter));
}

#[test]
fn moving_the_caret_repaints_the_line_it_leaves_and_the_line_it_enters() {
    let mut f = Fixture::numbered(50);

    f.focus();
    f.backend.painted.clear();

    f.editor().execute(Command::Move(Movement::LineDown));
    f.frame();

    let mut repainted = f.repainted_lines();
    let mut expected = vec![f.line_widget(0), f.line_widget(1)];

    repainted.sort();
    expected.sort();
    assert_eq!(repainted, expected);
}

#[test]
fn the_current_line_has_the_band_and_a_black_number() {
    let mut f = Fixture::numbered(50);

    f.editor().execute(Command::Move(Movement::LineDown));
    f.editor().execute(Command::Move(Movement::LineDown));
    f.frame();

    let current = f.line_widget(2);
    let other = f.line_widget(3);

    assert_eq!(f.editor().current_line(), 2);
    assert_eq!(
        f.paint_of(current).first(),
        Some(&PaintCall::Fill(CURRENT_LINE_COLOR))
    );
    assert_eq!(
        f.paint_of(other).first(),
        Some(&PaintCall::Fill(Color::WHITE))
    );

    let gutter = f.editor().gutter();
    let calls = f.paint_of(gutter);

    assert_eq!(calls.first(), Some(&PaintCall::Fill(GUTTER_COLOR)));

    let numbers: Vec<(String, Color)> = calls
        .iter()
        .filter_map(|call| match call {
            PaintCall::Text(_, text, color) => Some((text.clone(), *color)),
            _ => None,
        })
        .collect();

    assert_eq!(numbers.len(), 10);
    assert_eq!(numbers[0], ("1".to_string(), NUMBER_COLOR));
    assert_eq!(numbers[2], ("3".to_string(), Color::BLACK));
    assert_eq!(numbers[3], ("4".to_string(), NUMBER_COLOR));
}

#[test]
fn line_numbers_are_right_aligned_against_the_separator() {
    let mut f = Fixture::numbered(50);
    let gutter = f.editor().gutter();
    let width = f.engine.widgets().get(gutter).unwrap().get_size().w;
    let calls = f.paint_of(gutter);
    let rights: Vec<i32> = calls
        .iter()
        .filter_map(|call| match call {
            PaintCall::Text(bounds, _, _) => Some(bounds.x + bounds.w as i32),
            _ => None,
        })
        .collect();

    assert!(rights.iter().all(|&right| right == width as i32 - 6));
    assert!(calls.iter().any(|call| matches!(
        call,
        PaintCall::Line(from, _, _) if from.x == width as i32 - 1
    )));
}

#[test]
fn the_caret_is_drawn_only_while_focused_and_blinks() {
    let mut f = Fixture::numbered(50);
    let first = f.line_widget(0);
    let caret = |f: &mut Fixture| {
        f.engine
            .widgets()
            .get_as::<EditorLine>(first)
            .unwrap()
            .caret_column()
    };

    assert_eq!(caret(&mut f), None);

    f.focus();
    assert_eq!(caret(&mut f), Some(0));
    assert!(f.paint_of(first).iter().any(|call| matches!(
        call,
        PaintCall::FillRect(Rect { w: 2, h: 16, .. }, Color::BLACK)
    )));

    f.tick(600);
    assert_eq!(caret(&mut f), None);

    f.tick(600);
    assert_eq!(caret(&mut f), Some(0));
}

#[test]
fn the_caret_does_not_blink_in_outline_mode() {
    let mut f = Fixture::numbered(50);
    let first = f.line_widget(0);

    f.engine.set_drawing_mode(DrawingMode::Outline);
    f.focus();

    for _ in 0..3 {
        f.tick(600);

        let caret = f
            .engine
            .widgets()
            .get_as::<EditorLine>(first)
            .unwrap()
            .caret_column();

        assert_eq!(caret, Some(0));
    }
}

#[test]
fn the_caret_follows_tabs_and_the_tab_width() {
    let mut f = Fixture::new(CodeEditor::from_text("\tx\nend").tab_width(4));

    f.editor().set_selection(Selection::caret_at(1));
    f.focus();

    let first = f.line_widget(0);
    let calls = f.paint_of(first);

    // The headless painter's characters are six pixels wide (half the 13-point font): the caret
    // is after four columns, one pixel left of the text's left edge plus 24.
    assert!(calls.contains(&PaintCall::FillRect(
        Rect::new(6 + 24 - 1, 1, 2, 16),
        Color::BLACK
    )));
    assert!(calls.iter().any(|call| matches!(
        call,
        PaintCall::Text(_, text, _) if text == "    x"
    )));

    f.editor().set_tab_width(2);
    f.frame();
    assert!(f.paint_of(first).iter().any(|call| matches!(
        call,
        PaintCall::Text(_, text, _) if text == "  x"
    )));
}

#[test]
fn scroll_bars_appear_only_when_the_text_does_not_fit() {
    let mut f = Fixture::numbered(5);
    let (vertical, horizontal) = f.editor().scroll_bars();

    assert!(f.engine.widgets().get(vertical).unwrap().is_hidden());
    assert!(f.engine.widgets().get(horizontal).unwrap().is_hidden());

    let mut f = Fixture::numbered(5_000);
    let (vertical, horizontal) = f.editor().scroll_bars();

    assert!(!f.engine.widgets().get(vertical).unwrap().is_hidden());
    assert!(f.engine.widgets().get(horizontal).unwrap().is_hidden());

    let long = format!("fn main() {{}}\n// {}", "x".repeat(300));
    let mut f = Fixture::new(CodeEditor::from_text(&long));
    let (_, horizontal) = f.editor().scroll_bars();

    assert!(!f.engine.widgets().get(horizontal).unwrap().is_hidden());
}

#[test]
fn scrolling_sideways_moves_the_text_and_reports_the_viewport() {
    let long = format!("fn main() {{}}\n// {}", "x".repeat(300));
    let mut f = Fixture::new(CodeEditor::from_text(&long));

    f.editor().set_horizontal_offset(40);
    f.frame();

    assert_eq!(f.editor().horizontal_offset(), 40);
    assert_eq!(f.log, vec!["viewport 40 0"]);

    let first = f.line_widget(0);

    assert!(f.paint_of(first).iter().any(|call| matches!(
        call,
        PaintCall::Text(bounds, _, _) if bounds.x == 6 - 40
    )));
}

#[test]
fn typing_past_the_bottom_scrolls_the_caret_into_view() {
    let mut f = Fixture::numbered(50);

    f.focus();

    for _ in 0..12 {
        f.editor().execute(Command::Move(Movement::LineDown));
    }

    f.frame();

    assert_eq!(f.editor().current_line(), 12);
    assert_eq!(f.editor().first_visible_line(), 3);
    assert_eq!(f.log, vec!["viewport 0 3"]);
}

#[test]
fn programmatic_edits_show_at_once() {
    let mut f = Fixture::numbered(20);

    f.editor()
        .apply(Transaction::new().insert(0, "// Generated by Chassis.\n"))
        .unwrap();
    f.frame();

    assert_eq!(f.shown()[0], (0, "// Generated by Chassis.".to_string()));
    assert_eq!(f.shown()[1], (1, "let row_1 = table.row(1);".to_string()));
    assert_eq!(f.editor().line_count(), 21);

    f.editor().set_text("one\ntwo");
    f.frame();
    assert_eq!(
        f.shown(),
        vec![(0, "one".to_string()), (1, "two".to_string())]
    );
}

#[test]
fn line_textures_are_sharp_at_twice_the_scale() {
    let mut f = Fixture::with_backend(
        CodeEditor::from_text(&numbered_text(50)),
        HeadlessBackend::with_scale_factor(size(500, 300), 2.0),
    );
    let first = f.line_widget(0);
    let logical = f.engine.widgets().get(first).unwrap().get_size();

    assert_eq!(
        f.backend.texture_sizes.get(&first),
        Some(&size(logical.w * 2, logical.h * 2))
    );
}

#[test]
fn the_parts_are_found_by_name() {
    let mut f = Fixture::numbered(50);
    let id = f.id;
    let gutter = f.editor().gutter();
    let (vertical, horizontal) = f.editor().scroll_bars();
    let lines = f.editor().text_area();

    assert_eq!(f.engine.widgets().part(id, "gutter"), Some(gutter));
    assert_eq!(f.engine.widgets().part(id, "vertical"), Some(vertical));
    assert_eq!(f.engine.widgets().part(id, "horizontal"), Some(horizontal));
    assert_eq!(f.engine.widgets().part(id, "line:0"), Some(lines[0]));
}

#[test]
fn the_view_undoes_a_typed_word_in_one_step_and_groups_generated_edits() {
    let mut editor = CodeEditor::new();
    editor.set_text("fn main() {}");

    for letter in ["a", "b", "c"] {
        editor.execute(Command::Insert(letter.into()));
    }
    assert_eq!(editor.undo().len(), 3);
    assert_eq!(editor.text(), "fn main() {}");
    assert_eq!(editor.redo().len(), 3);
    assert_eq!(editor.text(), "abcfn main() {}");

    editor.grouped(|editor| {
        editor
            .apply(Transaction::new().insert(0, "// a\n"))
            .unwrap();
        editor
            .apply(Transaction::new().insert(0, "// b\n"))
            .unwrap();
    });
    editor.undo();
    assert_eq!(editor.text(), "abcfn main() {}");
}
