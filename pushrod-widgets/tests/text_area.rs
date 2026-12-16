// TextArea tests: painting goes to a RecordingPainter and input through the WidgetCache (or a
// headless Engine for undo), so no window is opened.  The headless painter draws each character
// 7 pixels wide and each row 14 pixels high (the default 14-point font).

use pushrod::backend::headless::{PaintCall, RecordingPainter};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::event::Event;
use pushrod::geometry::{Vector, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::text::KeyBindings;
use pushrod::widget::Widget;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::prelude::TextArea as PreludeArea;
use pushrod_widgets::text_area::{TextArea, TextPosition};

/// Where the first character is drawn, in window coordinates: the area at (10, 10), one pixel of
/// border and five of padding.
const TEXT_X: i32 = 16;
const TEXT_Y: i32 = 16;

/// The width of a character and the height of a row in the headless painter.
const CHAR: i32 = 7;
const ROW: i32 = 14;

/// How many rows fit in the default 120-pixel-high area: (120 - 12) / 14.
const VISIBLE: usize = 7;

fn painted(widget: &dyn Widget) -> Vec<PaintCall> {
    let mut p = RecordingPainter::default();

    widget.paint(&mut p);
    p.calls
}

/// A cache with the area at window position (10, 10) under a root panel, painted once (so the
/// mouse can be mapped to characters), with the Windows and Linux key bindings.
fn unfocused(area: TextArea) -> (WidgetCache, u32) {
    let mut cache = WidgetCache::new();

    cache.set_key_bindings(KeyBindings::pc());
    cache.add(Box::new(Panel::new().at(0, 0).size(600, 400)));

    let id = cache.add_child(0, Box::new(area.at(10, 10)));

    repaint(&mut cache, id);
    (cache, id)
}

/// The same, focused by a click at the start of the text.
fn focused(area: TextArea) -> (WidgetCache, u32) {
    let (mut cache, id) = unfocused(area);

    cache.handle_event(down(TEXT_X, TEXT_Y + 2, 1));
    cache.handle_event(up(TEXT_X, TEXT_Y + 2));
    repaint(&mut cache, id);
    (cache, id)
}

fn repaint(cache: &mut WidgetCache, id: u32) -> Vec<PaintCall> {
    painted(cache.get_as::<TextArea>(id).unwrap())
}

fn get(cache: &WidgetCache, id: u32) -> &TextArea {
    cache.get_as::<TextArea>(id).unwrap()
}

fn down(x: i32, y: i32, clicks: u8) -> InputEvent {
    InputEvent::MouseDown {
        position: point(x, y),
        button: MouseButton::Left,
        clicks,
    }
}

fn up(x: i32, y: i32) -> InputEvent {
    InputEvent::MouseUp {
        position: point(x, y),
        button: MouseButton::Left,
        clicks: 1,
    }
}

fn press(key: Key, modifiers: Modifiers) -> InputEvent {
    InputEvent::KeyDown {
        key,
        modifiers,
        repeat: false,
    }
}

fn key(k: Key) -> InputEvent {
    press(k, Modifiers::empty())
}

fn shifted(k: Key) -> InputEvent {
    press(k, Modifiers::SHIFT)
}

fn command(c: char) -> InputEvent {
    press(Key::Char(c), Modifiers::CTRL)
}

/// Types text one character at a time and returns every event produced.
fn keyed(cache: &mut WidgetCache, id: u32, text: &str) -> Vec<Event> {
    let mut events = Vec::new();

    for c in text.chars() {
        events.extend(cache.handle_event(InputEvent::Text(c.to_string())));
        repaint(cache, id);
    }

    events
}

fn changes(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, Event::TextChanged { .. }))
        .count()
}

/// The text drawn in the text color, top to bottom.
fn drawn_rows(calls: &[PaintCall]) -> Vec<String> {
    calls
        .iter()
        .filter_map(|c| match c {
            PaintCall::Text(_, text, color) if *color == Color::BLACK => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// Text of `count` numbered lines.
fn numbered(count: usize) -> String {
    (1..=count)
        .map(|n| format!("Entry {n}"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_new_area_is_empty_and_editable() {
    let area = TextArea::new();

    assert_eq!(area.text(), "");
    assert_eq!(area.line_count(), 1);
    assert!(!area.is_read_only());
    assert!(area.accepts_text_input());
    assert_eq!(area.get_size(), size(320, 120));

    let _ = PreludeArea::default();
}

#[test]
fn set_text_splits_lines_and_normalizes() {
    let area = TextArea::new().with_text("Dear Customer,\r\nThanks\tagain\rBye\u{7}");

    assert_eq!(area.line_count(), 3);
    assert_eq!(area.line(0).as_deref(), Some("Dear Customer,"));
    assert_eq!(area.line(1).as_deref(), Some("Thanks    again"));
    assert_eq!(area.line(2).as_deref(), Some("Bye"));
    assert_eq!(area.line(3), None);
    assert_eq!(area.caret(), TextPosition::new(2, 3));
    assert_eq!(area.text(), "Dear Customer,\nThanks    again\nBye");
}

#[test]
fn typing_and_return_make_lines() {
    let (mut cache, id) = focused(TextArea::new());
    let mut events = keyed(&mut cache, id, "Dear");

    events.extend(cache.handle_event(key(Key::Return)));
    events.extend(keyed(&mut cache, id, "Hi"));

    assert_eq!(get(&cache, id).text(), "Dear\nHi");
    assert_eq!(get(&cache, id).caret(), TextPosition::new(1, 2));
    assert_eq!(changes(&events), 7, "one TextChanged per edit");
}

#[test]
fn backspace_and_delete_join_lines() {
    let (mut cache, id) = focused(TextArea::new().with_text("ab\ncd"));

    // The caret is at the start (the click); go to the start of the second line.
    cache.handle_event(key(Key::Down));
    assert_eq!(get(&cache, id).caret(), TextPosition::new(1, 0));

    let events = cache.handle_event(key(Key::Backspace));

    assert_eq!(get(&cache, id).text(), "abcd");
    assert_eq!(get(&cache, id).caret(), TextPosition::new(0, 2));
    assert_eq!(changes(&events), 1);

    cache.handle_event(key(Key::Return));
    cache.handle_event(key(Key::Left));
    cache.handle_event(key(Key::Delete));
    assert_eq!(get(&cache, id).text(), "abcd");
}

#[test]
fn arrows_cross_line_breaks() {
    let (mut cache, id) = focused(TextArea::new().with_text("ab\ncd"));

    cache.handle_event(key(Key::End));
    assert_eq!(get(&cache, id).caret(), TextPosition::new(0, 2));

    cache.handle_event(key(Key::Right));
    assert_eq!(get(&cache, id).caret(), TextPosition::new(1, 0));

    cache.handle_event(key(Key::Left));
    assert_eq!(get(&cache, id).caret(), TextPosition::new(0, 2));

    cache.handle_event(press(Key::End, Modifiers::CTRL));
    assert_eq!(get(&cache, id).caret(), TextPosition::new(1, 2));

    cache.handle_event(press(Key::Home, Modifiers::CTRL));
    assert_eq!(get(&cache, id).caret(), TextPosition::new(0, 0));
}

#[test]
fn up_and_down_keep_the_column() {
    let (mut cache, id) = focused(TextArea::new().with_text("abcdef\nab\nabcdef"));

    cache.handle_event(key(Key::End));
    cache.handle_event(key(Key::Down));
    assert_eq!(get(&cache, id).caret(), TextPosition::new(1, 2));

    cache.handle_event(key(Key::Down));
    assert_eq!(
        get(&cache, id).caret(),
        TextPosition::new(2, 6),
        "the caret goes back to its column after a short line"
    );

    cache.handle_event(key(Key::Down));
    assert_eq!(get(&cache, id).caret(), TextPosition::new(2, 6));

    cache.handle_event(key(Key::Up));
    cache.handle_event(key(Key::Up));
    cache.handle_event(key(Key::Up));
    assert_eq!(
        get(&cache, id).caret(),
        TextPosition::new(0, 0),
        "Up on the first row goes to the start"
    );
}

#[test]
fn a_selection_spans_lines_and_copies_with_line_breaks() {
    let (mut cache, id) =
        focused(TextArea::new().with_text("Dear Customer,\nThanks for the quick update"));

    // From "Customer" on the first line to "Thanks" on the second.
    cache.handle_event(press(Key::Right, Modifiers::CTRL));
    cache.handle_event(key(Key::Right));
    cache.handle_event(shifted(Key::Down));
    cache.handle_event(press(Key::Left, Modifiers::CTRL | Modifiers::SHIFT));

    assert_eq!(get(&cache, id).selected_text(), "Customer,\n");

    cache.handle_event(press(Key::Right, Modifiers::CTRL | Modifiers::SHIFT));
    assert_eq!(get(&cache, id).selected_text(), "Customer,\nThanks");

    cache.handle_event(command('c'));
    assert_eq!(
        cache.take_clipboard_write().as_deref(),
        Some("Customer,\nThanks")
    );

    let events = cache.handle_event(command('x'));

    assert_eq!(get(&cache, id).text(), "Dear  for the quick update");
    assert_eq!(changes(&events), 1);
    assert_eq!(
        cache.take_clipboard_write().as_deref(),
        Some("Customer,\nThanks")
    );
}

#[test]
fn select_all_and_paste_are_one_edit() {
    let (mut cache, id) = focused(TextArea::new().with_text("old"));

    cache.handle_event(command('a'));
    assert_eq!(get(&cache, id).selected_text(), "old");

    cache.handle_event(command('v'));
    assert_eq!(cache.take_paste_requests(), vec![id]);

    let events = cache.deliver_paste(id, "line one\r\nline\ttwo".to_string());

    assert_eq!(get(&cache, id).text(), "line one\nline    two");
    assert_eq!(get(&cache, id).caret(), TextPosition::new(1, 11));
    assert_eq!(changes(&events), 1);
}

#[test]
fn the_selection_is_drawn_inverted() {
    let (mut cache, id) = focused(
        TextArea::new().with_text("Dear Customer,\nThanks for the quick update\non the release."),
    );

    // Select "quick update" on the second line.
    get_mut(&mut cache, id).select(TextPosition::new(1, 15), TextPosition::new(1, 27));

    let calls = repaint(&mut cache, id);
    let left = TEXT_X - 10 + 15 * CHAR;
    let top = TEXT_Y - 10 + ROW;

    assert!(calls.contains(&PaintCall::FillRect(
        pushrod::geometry::Rect::new(left, top, 12 * CHAR as u32, ROW as u32),
        Color::BLACK
    )));
    assert!(calls.iter().any(|c| matches!(
        c,
        PaintCall::Text(_, text, color) if text == "quick update" && *color == Color::WHITE
    )));
}

fn get_mut(cache: &mut WidgetCache, id: u32) -> &mut TextArea {
    cache.get_as_mut::<TextArea>(id).unwrap()
}

#[test]
fn long_lines_wrap_after_spaces() {
    // 293 pixels of text fit 41 characters a row.
    let words = "word ".repeat(20);
    let (mut cache, id) = unfocused(TextArea::new().with_text(words.trim_end()));
    let rows = drawn_rows(&repaint(&mut cache, id));

    assert_eq!(get(&cache, id).line_count(), 1);
    assert_eq!(get(&cache, id).row_count(), 3);
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|r| r.len() <= 41));
    assert!(rows[1].starts_with("word"), "no row starts with a space");
}

#[test]
fn clicks_place_the_caret_and_drags_select() {
    let (mut cache, id) = focused(TextArea::new().with_text("first line\nsecond line"));

    cache.handle_event(down(TEXT_X + 3 * CHAR, TEXT_Y + ROW + 4, 1));
    assert_eq!(get(&cache, id).caret(), TextPosition::new(1, 3));

    cache.handle_event(InputEvent::MouseMove {
        position: point(TEXT_X + 5 * CHAR, TEXT_Y + 4),
    });
    let events = cache.handle_event(up(TEXT_X + 5 * CHAR, TEXT_Y + 4));

    assert_eq!(get(&cache, id).selected_text(), " line\nsec");
    assert_eq!(changes(&events), 0);
}

#[test]
fn double_and_triple_clicks_select_a_word_and_a_line() {
    let (mut cache, id) = focused(TextArea::new().with_text("one two three\nnext"));

    cache.handle_event(down(TEXT_X + 5 * CHAR, TEXT_Y + 4, 2));
    assert_eq!(get(&cache, id).selected_text(), "two");

    cache.handle_event(down(TEXT_X + 5 * CHAR, TEXT_Y + 4, 3));
    assert_eq!(get(&cache, id).selected_text(), "one two three");
}

#[test]
fn read_only_refuses_edits_but_copies() {
    let (mut cache, id) = focused(TextArea::new().with_text("log line").read_only(true));

    assert!(!get(&cache, id).accepts_text_input());

    let mut events = keyed(&mut cache, id, "x");

    events.extend(cache.handle_event(key(Key::Return)));
    events.extend(cache.handle_event(key(Key::Backspace)));
    cache.handle_event(command('a'));
    events.extend(cache.handle_event(command('x')));

    assert_eq!(get(&cache, id).text(), "log line");
    assert_eq!(changes(&events), 0);

    cache.handle_event(command('c'));
    assert_eq!(cache.take_clipboard_write().as_deref(), Some("log line"));

    cache.handle_event(command('v'));
    assert!(cache.take_paste_requests().is_empty());

    // No caret is drawn in a read-only area.
    let calls = repaint(&mut cache, id);

    assert!(
        !calls
            .iter()
            .any(|c| matches!(c, PaintCall::FillRect(r, _) if r.w == 1))
    );
}

#[test]
fn the_caret_is_drawn_while_focused() {
    let (mut cache, id) = focused(TextArea::new().with_text("ab"));
    let calls = repaint(&mut cache, id);

    assert!(calls.contains(&PaintCall::FillRect(
        pushrod::geometry::Rect::new(TEXT_X - 10, TEXT_Y - 10, 1, ROW as u32),
        Color::BLACK
    )));
}

#[test]
fn append_follows_the_end_of_a_log() {
    let (mut cache, id) = unfocused(TextArea::new().read_only(true).with_text(&numbered(20)));

    assert_eq!(get(&cache, id).first_visible_row(), 20 - VISIBLE);

    get_mut(&mut cache, id).append("\nEntry 21");
    repaint(&mut cache, id);

    assert_eq!(get(&cache, id).line_count(), 21);
    assert_eq!(get(&cache, id).first_visible_row(), 21 - VISIBLE);
    assert_eq!(get(&cache, id).line(20).as_deref(), Some("Entry 21"));

    // Scrolled up, the view stays where the reader left it.
    get_mut(&mut cache, id).select(TextPosition::default(), TextPosition::default());
    repaint(&mut cache, id);
    assert_eq!(get(&cache, id).first_visible_row(), 0);

    get_mut(&mut cache, id).append("\nEntry 22");
    repaint(&mut cache, id);
    assert_eq!(get(&cache, id).first_visible_row(), 0);
}

#[test]
fn append_emits_nothing() {
    let (mut cache, id) = unfocused(TextArea::new());

    cache.take_pending_events();
    get_mut(&mut cache, id).append("first");
    get_mut(&mut cache, id).append("\nsecond");

    assert_eq!(get(&cache, id).text(), "first\nsecond");
    assert!(cache.take_pending_events().is_empty());
}

#[test]
fn the_wheel_and_the_scroll_bar_scroll() {
    let (mut cache, id) = focused(TextArea::new().with_text(&numbered(50)));

    // `set_text` left the caret at the end; go back to the top.
    cache.handle_event(press(Key::Home, Modifiers::CTRL));
    repaint(&mut cache, id);
    assert_eq!(get(&cache, id).first_visible_row(), 0);

    cache.handle_event(InputEvent::MouseMove {
        position: point(TEXT_X + 10, TEXT_Y + 10),
    });

    let events = cache.handle_event(InputEvent::Wheel {
        delta: point(0, -1),
        precise: Vector::new(0.0, -1.0),
    });

    assert_eq!(get(&cache, id).first_visible_row(), 3);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ViewportChanged { .. }))
    );

    // The down arrow at the bottom of the scroll bar scrolls one row.
    let bar_x = 10 + 320 - 8;

    cache.handle_event(down(bar_x, 10 + 120 - 8, 1));
    cache.handle_event(up(bar_x, 10 + 120 - 8));
    assert_eq!(get(&cache, id).first_visible_row(), 4);

    // The up arrow scrolls back.
    cache.handle_event(down(bar_x, 10 + 8, 1));
    cache.handle_event(up(bar_x, 10 + 8));
    assert_eq!(get(&cache, id).first_visible_row(), 3);

    // The track below the thumb pages down.
    repaint(&mut cache, id);
    cache.handle_event(down(bar_x, 10 + 100, 1));
    cache.handle_event(up(bar_x, 10 + 100));
    assert_eq!(get(&cache, id).first_visible_row(), 3 + VISIBLE);
}

#[test]
fn page_down_moves_the_caret_and_the_view() {
    let (mut cache, id) = focused(TextArea::new().with_text(&numbered(50)));

    cache.handle_event(press(Key::Home, Modifiers::CTRL));
    repaint(&mut cache, id);
    cache.handle_event(key(Key::PageDown));
    repaint(&mut cache, id);

    assert_eq!(get(&cache, id).caret().line, VISIBLE);
    assert_eq!(get(&cache, id).first_visible_row(), VISIBLE);
}

#[test]
fn ten_thousand_lines_paint_only_the_rows_in_view() {
    let (mut cache, id) = unfocused(TextArea::new().with_text(&numbered(10_000)));
    let rows = drawn_rows(&repaint(&mut cache, id));

    assert_eq!(get(&cache, id).line_count(), 10_000);
    assert!(rows.len() <= VISIBLE + 1, "drew {} rows", rows.len());
    assert_eq!(rows.last().map(String::as_str), Some("Entry 10000"));

    // Scrolling to the middle draws only the rows there.
    get_mut(&mut cache, id).select(TextPosition::new(5_000, 0), TextPosition::new(5_000, 0));

    let rows = drawn_rows(&repaint(&mut cache, id));

    assert!(rows.len() <= VISIBLE + 1);
    assert!(rows.contains(&"Entry 5001".to_string()));
}

#[test]
fn focus_loss_finishes_editing() {
    let (mut cache, id) = focused(TextArea::new());

    cache.take_pending_events();
    cache.clear_focus();

    let events = cache.take_pending_events();

    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::EditingFinished { id: done } if *done == id))
    );
}

#[test]
fn tab_is_left_to_the_focus_order() {
    let (mut cache, id) = focused(TextArea::new().with_text("x"));

    cache.handle_event(key(Key::Tab));
    assert_eq!(get(&cache, id).text(), "x");
}

#[test]
fn properties_read_and_set_the_text_and_mode() {
    let mut area = TextArea::new();

    assert!(
        area.set_property("text", &PropertyValue::Text("a\nb".into()))
            .unwrap()
    );
    assert!(
        area.set_property("read_only", &PropertyValue::Bool(true))
            .unwrap()
    );
    assert!(
        area.set_property("placeholder", &PropertyValue::Text("Notes".into()))
            .unwrap()
    );
    assert_eq!(area.text(), "a\nb");
    assert!(area.is_read_only());

    let props = area.properties();

    assert!(
        props
            .iter()
            .any(|p| p.name == "text" && p.value == PropertyValue::Text("a\nb".into()))
    );
    assert!(
        area.set_property("read_only", &PropertyValue::Int(1))
            .is_err()
    );
}

#[test]
fn the_placeholder_shows_while_empty() {
    let area = TextArea::new().placeholder("Type your notes");
    let calls = painted(&area);

    assert!(calls.iter().any(|c| matches!(
        c,
        PaintCall::Text(_, text, color) if text == "Type your notes" && *color == Color::GRAY
    )));
}

#[test]
fn typing_is_one_undo_step_and_undo_restores_the_text() {
    let mut engine: Engine<()> = Engine::new(size(400, 300), 30);
    let id = engine.add_widget(TextArea::new().with_text("Notes").at(10, 10));

    engine.widgets().set_focus(id);
    engine.run_idle(&mut ());

    engine.dispatch(key(Key::Return), &mut ());

    for text in ["a", "b"] {
        engine.dispatch(InputEvent::Text(text.to_string()), &mut ());
    }

    let text = |engine: &mut Engine<()>| engine.widgets().get_as::<TextArea>(id).unwrap().text();

    assert_eq!(text(&mut engine), "Notes\nab");
    assert_eq!(engine.undo_stack().undo_len(), 1);

    assert!(engine.undo(&mut ()));
    assert_eq!(text(&mut engine), "Notes");

    assert!(engine.redo(&mut ()));
    assert_eq!(text(&mut engine), "Notes\nab");
}

#[test]
fn an_input_method_composition_shows_at_the_caret_until_committed() {
    let (mut cache, id) = focused(TextArea::new().with_text("ab\ncd"));

    cache.handle_event(key(Key::Right));

    let events = cache.handle_event(InputEvent::Composition {
        text: "かな".to_string(),
        start: 2,
        length: 0,
    });
    let rows = drawn_rows(&repaint(&mut cache, id));

    assert_eq!(changes(&events), 0, "the composition is not an edit");
    assert_eq!(get(&cache, id).text(), "ab\ncd");
    assert!(rows.contains(&"aかなb".to_string()), "{rows:?}");
    assert!(get(&cache, id).text_input_rect().is_some());

    let events = cache.handle_event(InputEvent::Text("かな".to_string()));

    assert_eq!(changes(&events), 1);
    assert_eq!(get(&cache, id).text(), "aかなb\ncd");
    assert_eq!(get(&cache, id).caret(), TextPosition::new(0, 3));
}
