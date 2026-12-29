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

//! Tests for selectable `Text`: dragging, double and triple clicks, Select All, Copy, wrapped
//! text, the pointer, the focus rules, and the `SelectionChanged` event.  Sample text is
//! fictional.

use pushrod::backend::headless::{PaintCall, RecordingPainter};
use pushrod::cache::WidgetCache;
use pushrod::event::Event;
use pushrod::geometry::point;
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::paint::Wrap;
use pushrod::pointer::PointerShape;
use pushrod::text::KeyBindings;
use pushrod::widget::Widget;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The width of a character in the headless painter.
const CHAR: i32 = 7;

/// A single-line label at (10, 10), 200 by 20: its text starts at x = 10, y = 13.
const TEXT_X: i32 = 10;
const TEXT_Y: i32 = 16;

fn paint(cache: &WidgetCache, id: u32) -> Vec<PaintCall> {
    let mut p = RecordingPainter::default();

    cache.get(id).unwrap().paint(&mut p);
    p.calls
}

/// A cache with the label under a root panel, painted once so the mouse maps to characters.
fn cache_with(text: Text) -> (WidgetCache, u32) {
    let mut cache = WidgetCache::new();

    cache.set_key_bindings(KeyBindings::pc());
    cache.add(Box::new(Panel::new().at(0, 0).size(600, 400)));

    let id = cache.add_child(0, Box::new(text.at(10, 10)));

    paint(&cache, id);
    (cache, id)
}

fn get(cache: &WidgetCache, id: u32) -> &Text {
    cache.get_as::<Text>(id).unwrap()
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

/// The x of the boundary after `n` characters.
fn after(n: i32) -> i32 {
    TEXT_X + n * CHAR
}

fn key(cache: &mut WidgetCache, key: Key, modifiers: Modifiers) -> Vec<Event> {
    cache.handle_event(InputEvent::KeyDown {
        key,
        modifiers,
        repeat: false,
    })
}

/// Drags from one character boundary to another on the first line, and repaints.
fn drag(cache: &mut WidgetCache, id: u32, from: i32, to: i32) -> Vec<Event> {
    let mut events = cache.handle_event(down(after(from), TEXT_Y, 1));

    events.extend(cache.handle_event(InputEvent::MouseMove {
        position: point(after(to), TEXT_Y),
    }));
    events.extend(cache.handle_event(up(after(to), TEXT_Y)));
    paint(cache, id);
    events
}

fn changes(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, Event::SelectionChanged { .. }))
        .count()
}

#[test]
fn text_is_not_selectable_by_default() {
    let (mut cache, id) = cache_with(Text::new("Version 4.2.1"));

    assert!(!get(&cache, id).is_selectable());

    let events = drag(&mut cache, id, 0, 7);

    assert_eq!(get(&cache, id).selected_text(), "");
    assert_eq!(changes(&events), 0);
    assert_eq!(get(&cache, id).pointer_shape(point(5, 5)), None);
}

#[test]
fn dragging_selects_and_copy_puts_it_on_the_clipboard() {
    let (mut cache, id) = cache_with(Text::new("Version 4.2.1").selectable(true));
    let events = drag(&mut cache, id, 8, 13);

    assert_eq!(get(&cache, id).selected_text(), "4.2.1");
    assert!(changes(&events) >= 1);

    key(&mut cache, Key::Char('c'), Modifiers::CTRL);
    assert_eq!(cache.take_clipboard_write().as_deref(), Some("4.2.1"));
}

#[test]
fn the_selection_is_drawn_inverted() {
    let (mut cache, id) = cache_with(Text::new("Version 4.2.1").selectable(true));

    drag(&mut cache, id, 0, 7);

    let calls = paint(&cache, id);
    let filled = calls
        .iter()
        .filter(|c| matches!(c, PaintCall::FillRect { .. }))
        .count();

    assert!(filled >= 1, "the selected part is filled: {calls:?}");
}

#[test]
fn double_click_selects_a_word_and_triple_click_a_line() {
    let (mut cache, id) = cache_with(Text::new("Disk full on drive C").selectable(true));

    cache.handle_event(down(after(2), TEXT_Y, 2));
    assert_eq!(get(&cache, id).selected_text(), "Disk");
    cache.handle_event(up(after(2), TEXT_Y));

    cache.handle_event(down(after(2), TEXT_Y, 3));
    assert_eq!(get(&cache, id).selected_text(), "Disk full on drive C");
}

#[test]
fn select_all_selects_every_line() {
    let (mut cache, id) = cache_with(
        Text::new("line one\nline two")
            .selectable(true)
            .size(200, 40),
    );

    cache.handle_event(down(after(1), TEXT_Y, 1));
    cache.handle_event(up(after(1), TEXT_Y));
    key(&mut cache, Key::Char('a'), Modifiers::CTRL);
    assert_eq!(get(&cache, id).selected_text(), "line one\nline two");

    key(&mut cache, Key::Char('c'), Modifiers::CTRL);
    assert_eq!(
        cache.take_clipboard_write().as_deref(),
        Some("line one\nline two")
    );
}

#[test]
fn wrapped_text_selects_across_lines_without_adding_breaks() {
    let mut text = Text::new("alpha beta gamma delta")
        .selectable(true)
        .size(80, 80);

    text.set_wrap(Wrap::Word);

    let (mut cache, id) = cache_with(text);

    cache.handle_event(down(TEXT_X + 2, 12, 1));
    cache.handle_event(up(TEXT_X + 2, 12));
    key(&mut cache, Key::Char('a'), Modifiers::CTRL);
    assert_eq!(get(&cache, id).selected_text(), "alpha beta gamma delta");
}

#[test]
fn copy_without_a_selection_does_nothing() {
    let (mut cache, id) = cache_with(Text::new("Version 4.2.1").selectable(true));

    cache.handle_event(down(after(1), TEXT_Y, 1));
    cache.handle_event(up(after(1), TEXT_Y));
    key(&mut cache, Key::Char('c'), Modifiers::CTRL);

    assert_eq!(get(&cache, id).selected_text(), "");
    assert_eq!(cache.take_clipboard_write(), None);
}

#[test]
fn the_pointer_is_an_i_beam_over_selectable_text() {
    let (cache, id) = cache_with(Text::new("Version 4.2.1").selectable(true));

    assert_eq!(
        get(&cache, id).pointer_shape(point(5, 5)),
        Some(PointerShape::Text)
    );
}

#[test]
fn a_click_focuses_the_text_but_tab_skips_it() {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(Panel::new().at(0, 0).size(600, 400)));

    let text = cache.add_child(
        0,
        Box::new(
            Text::new("Version 4.2.1")
                .at(10, 10)
                .size(200, 20)
                .selectable(true),
        ),
    );
    let button = cache.add_child(0, Box::new(TextField::new().at(10, 100)));

    paint(&cache, text);
    assert!(cache.focus_next(false));
    assert_eq!(cache.focused(), Some(button));

    cache.handle_event(down(after(1), TEXT_Y, 1));
    cache.handle_event(up(after(1), TEXT_Y));
    assert_eq!(cache.focused(), Some(text));

    // Losing the focus clears the selection.
    drag(&mut cache, text, 0, 5);
    assert_eq!(get(&cache, text).selected_text(), "Versi");
    cache.set_focus(button);
    assert_eq!(get(&cache, text).selected_text(), "");
}

#[test]
fn focusable_text_is_a_tab_stop() {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(Panel::new().at(0, 0).size(600, 400)));

    let text = cache.add_child(
        0,
        Box::new(
            Text::new("Version")
                .at(10, 10)
                .selectable(true)
                .focusable(true),
        ),
    );

    assert!(cache.focus_next(false));
    assert_eq!(cache.focused(), Some(text));
}

#[test]
fn turning_selectable_off_clears_the_selection() {
    let (mut cache, id) = cache_with(Text::new("Version 4.2.1").selectable(true));

    drag(&mut cache, id, 0, 7);
    cache.get_as_mut::<Text>(id).unwrap().set_selectable(false);
    assert_eq!(get(&cache, id).selected_text(), "");
}

#[test]
fn changing_the_text_clears_the_selection() {
    let (mut cache, id) = cache_with(Text::new("Disk full").selectable(true).size(200, 20));

    cache.handle_event(down(after(1), TEXT_Y, 1));
    cache.handle_event(up(after(1), TEXT_Y));
    key(&mut cache, Key::Char('a'), Modifiers::CTRL);
    assert_eq!(get(&cache, id).selected_text(), "Disk full");

    cache
        .get_as_mut::<Text>(id)
        .unwrap()
        .set_text("Other".to_string());
    assert_eq!(get(&cache, id).selected_text(), "");
}
