// Token Field Tests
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

//! Tests the token field through the engine, as a user drives it: by typing, clicking, and
//! dragging.

use std::time::Instant;

use pushrod::accessibility::Role;
use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::layout::Column;
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::token_field::{TokenField, TokenFieldCallbacks};
use pushrod_widgets::list_view::ListView;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text_field::TextField;

/// The tokens each callback saw, joined with spaces.
type Log = Vec<String>;

/// Where the token field is.
const CORNER: Point = Point { x: 50, y: 12 };

/// An engine with one token field, and another field to move the focus to.
struct Harness {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    tokens: WidgetId,
    other: WidgetId,
}

impl Harness {
    fn new(field: TokenField) -> Self {
        Self::in_locale(field, "en-US")
    }

    fn in_locale(field: TokenField, locale: &str) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(600, 420), 30);

        engine.set_locale(locale).unwrap();

        let tokens = engine.add_widget(field.at(CORNER.x, CORNER.y));
        let other = engine.add_widget(TextField::new().at(400, 12).size(60, 24));

        engine.on_tokens_change(tokens, |log: &mut Log, ui, id| {
            let field = ui.widgets().get_as::<TokenField>(id).unwrap();

            log.push(field.get_tokens().join(" "));
        });

        let mut harness = Self {
            engine,
            backend: HeadlessBackend::new(size(600, 420)),
            log: Log::new(),
            tokens,
            other,
        };

        harness.frame();
        harness
    }

    /// A focused field that starts with some tokens.
    fn focused(field: TokenField) -> Self {
        let mut harness = Self::new(field);
        let field = harness.part("field");

        harness.engine.widgets().set_focus(field);
        harness.frame();
        harness
    }

    fn frame(&mut self) {
        for _ in 0..4 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.log);
        }
    }

    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    fn move_to(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
    }

    fn press(&mut self, position: Point) {
        self.move_to(position);
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    fn release(&mut self, position: Point) {
        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    fn click(&mut self, position: Point) {
        self.press(position);
        self.release(position);
    }

    fn drag(&mut self, from: Point, to: Point) {
        self.press(from);
        self.move_to(to);
        self.release(to);
    }

    fn key(&mut self, key: Key) {
        self.send(key_down(key));
    }

    fn typed(&mut self, text: &str) {
        for c in text.chars() {
            self.send(InputEvent::Text(c.to_string()));
        }
    }

    fn part(&mut self, name: &str) -> WidgetId {
        self.engine.widgets().part(self.tokens, name).unwrap()
    }

    fn text(&mut self) -> String {
        let id = self.part("field");

        self.engine
            .widgets()
            .get_as::<TextField>(id)
            .unwrap()
            .text()
    }

    fn field(&mut self) -> &mut TokenField {
        let id = self.tokens;

        self.engine.widgets().get_as_mut::<TokenField>(id).unwrap()
    }

    fn tokens(&mut self) -> String {
        self.field().get_tokens().join(" ")
    }

    fn height(&mut self) -> u32 {
        self.field().get_size().h
    }

    /// The boxes on screen: their text, where they are in the window, and whether they are
    /// drawn selected.
    fn boxes(&mut self) -> Vec<(String, Rect, bool)> {
        let id = self.tokens;
        let cache = self.engine.widgets();

        cache
            .children_of(id)
            .iter()
            .filter_map(|child| {
                let widget = cache.get(*child)?;
                let info = widget.accessibility();

                if widget.is_hidden() || info.role != Role::Label {
                    return None;
                }

                let corner = cache.absolute_origin(*child);
                let extent = widget.get_size();
                let mut painter = RecordingPainter::default();

                widget.paint(&mut painter);

                Some((
                    info.name,
                    Rect::new(corner.x, corner.y, extent.w, extent.h),
                    painter.calls.first() == Some(&PaintCall::Fill(Color::BLACK)),
                ))
            })
            .collect()
    }

    fn labels(&mut self) -> Vec<String> {
        self.boxes().into_iter().map(|(text, ..)| text).collect()
    }

    fn selected(&mut self) -> Option<String> {
        self.boxes()
            .into_iter()
            .find(|(.., selected)| *selected)
            .map(|(text, ..)| text)
    }

    fn rect(&mut self, token: &str) -> Rect {
        self.boxes()
            .into_iter()
            .find(|(text, ..)| text == token)
            .unwrap()
            .1
    }

    /// The middle of a token's text.
    fn body(&mut self, token: &str) -> Point {
        let rect = self.rect(token);

        point(rect.x + 12, rect.y + 11)
    }

    /// The middle of a token's x.
    fn cross(&mut self, token: &str) -> Point {
        let rect = self.rect(token);

        point(rect.x + rect.w as i32 - 11, rect.y + 11)
    }

    fn list_open(&mut self) -> bool {
        let list = self.part("list");

        self.engine.widgets().is_popup_open(list)
    }

    fn list(&mut self) -> &ListView {
        let list = self.part("list");

        self.engine.widgets().get_as::<ListView>(list).unwrap()
    }

    fn list_rect(&mut self) -> Rect {
        let list = self.part("list");
        let corner = self.engine.widgets().absolute_origin(list);
        let extent = self.list().get_size();

        Rect::new(corner.x, corner.y, extent.w, extent.h)
    }

    fn focus(&mut self) -> Option<WidgetId> {
        self.engine.widgets().focused()
    }
}

fn key_down(key: Key) -> InputEvent {
    InputEvent::KeyDown {
        key,
        modifiers: Modifiers::empty(),
        repeat: false,
    }
}

fn tags() -> TokenField {
    TokenField::new().tokens(["rust", "gui", "sdl"])
}

fn wide() -> TokenField {
    tags().size(340, 32)
}

#[test]
fn return_tab_and_a_separator_make_tokens() {
    let mut h = Harness::focused(TokenField::new());

    h.typed("rust");
    h.key(Key::Return);
    assert_eq!((h.tokens(), h.text()), ("rust".into(), String::new()));

    h.typed(" gui ");
    h.key(Key::Tab);
    assert_eq!((h.tokens(), h.text()), ("rust gui".into(), String::new()));

    h.typed("sdl,");
    assert_eq!(
        (h.tokens(), h.text()),
        ("rust gui sdl".into(), String::new())
    );

    let field = h.part("field");

    assert_eq!(h.focus(), Some(field));
    assert_eq!(h.log, ["rust", "rust gui", "rust gui sdl"]);
    assert_eq!(h.labels(), ["rust", "gui", "sdl"]);
}

#[test]
fn other_separators_replace_the_comma() {
    let mut h = Harness::focused(TokenField::new().separators("; "));

    h.typed("a,b;c d");

    assert_eq!(h.tokens(), "a,b c");
    assert_eq!(h.text(), "d");
}

#[test]
fn separators_without_text_make_nothing() {
    let mut h = Harness::focused(TokenField::new());

    h.typed(",, ,");

    assert_eq!(h.tokens(), "");
    assert!(h.log.is_empty());
}

#[test]
fn pasted_text_is_split_at_the_separators() {
    let mut h = Harness::focused(TokenField::new());

    h.send(InputEvent::Text("rust, gui,,wid".into()));

    assert_eq!(h.tokens(), "rust gui");
    assert_eq!(h.text(), "wid");
    assert_eq!(h.log, ["rust gui"]);
}

#[test]
fn keys_that_come_in_one_frame_keep_their_order() {
    let mut h = Harness::focused(TokenField::new());

    for event in [
        InputEvent::Text("a".into()),
        key_down(Key::Return),
        InputEvent::Text("b".into()),
        InputEvent::Text(",".into()),
        InputEvent::Text("c".into()),
    ] {
        h.engine.dispatch(event, &mut h.log);
    }

    h.frame();

    assert_eq!(h.tokens(), "a b");
    assert_eq!(h.text(), "c");
}

#[test]
fn tab_without_text_moves_the_focus() {
    let mut h = Harness::focused(tags());

    h.key(Key::Tab);

    let other = h.other;

    assert_eq!(h.focus(), Some(other));
    assert!(h.log.is_empty());
}

#[test]
fn backspace_selects_the_last_token_and_then_removes_it() {
    let mut h = Harness::focused(tags());

    h.key(Key::Backspace);
    assert_eq!(h.selected().as_deref(), Some("sdl"));
    assert_eq!(h.tokens(), "rust gui sdl");

    h.key(Key::Backspace);
    assert_eq!(h.selected(), None);
    assert_eq!(h.tokens(), "rust gui");
    assert_eq!(h.labels(), ["rust", "gui"]);
    assert_eq!(h.log, ["rust gui"]);
}

#[test]
fn backspace_in_the_text_deletes_text() {
    let mut h = Harness::focused(tags());

    h.typed("ab");
    h.key(Key::Backspace);

    assert_eq!(h.text(), "a");
    assert_eq!(h.selected(), None);

    h.key(Key::Backspace);
    assert_eq!(h.selected(), None);

    h.key(Key::Backspace);
    assert_eq!(h.selected().as_deref(), Some("sdl"));
}

#[test]
fn arrow_keys_move_across_the_tokens() {
    let mut h = Harness::focused(tags());

    h.typed("x");
    h.key(Key::Left);
    assert_eq!(h.selected(), None);

    let expected = ["sdl", "gui", "rust", "rust"];

    for token in expected {
        h.key(Key::Left);
        assert_eq!(h.selected().as_deref(), Some(token));
    }

    h.key(Key::Right);
    assert_eq!(h.selected().as_deref(), Some("gui"));
    h.key(Key::Delete);
    assert_eq!(h.tokens(), "rust sdl");

    h.key(Key::Left);
    h.key(Key::Right);
    assert_eq!(h.selected(), None);
    assert_eq!(h.text(), "x");
}

#[test]
fn typing_goes_back_to_the_text() {
    let mut h = Harness::focused(tags());

    h.key(Key::Left);
    h.typed("a");

    assert_eq!(h.selected(), None);
    assert_eq!(h.text(), "a");
    assert_eq!(h.tokens(), "rust gui sdl");
}

#[test]
fn the_x_removes_its_token() {
    let mut h = Harness::new(tags());
    let cross = h.cross("gui");

    h.click(cross);

    assert_eq!(h.tokens(), "rust sdl");
    assert_eq!(h.log, ["rust sdl"]);

    let field = h.part("field");

    assert_eq!(h.focus(), Some(field));
}

#[test]
fn a_press_on_the_x_that_leaves_it_removes_nothing() {
    let mut h = Harness::new(tags());
    let (cross, body) = (h.cross("rust"), h.body("rust"));

    h.drag(cross, body);

    assert_eq!(h.tokens(), "rust gui sdl");
}

#[test]
fn a_click_selects_a_token() {
    let mut h = Harness::new(tags());
    let body = h.body("gui");

    h.click(body);

    let field = h.part("field");

    assert_eq!(h.selected().as_deref(), Some("gui"));
    assert_eq!(h.focus(), Some(field));

    h.key(Key::Backspace);
    assert_eq!(h.tokens(), "rust sdl");
}

#[test]
fn leaving_the_field_deselects_and_keeps_the_text() {
    let mut h = Harness::new(tags());
    let body = h.body("gui");

    h.click(body);
    h.click(point(420, 24));
    assert_eq!(h.selected(), None);

    let field = h.part("field");

    h.engine.widgets().set_focus(field);
    h.frame();
    h.typed("ab");
    h.click(point(420, 24));

    assert_eq!(h.text(), "ab");
    assert_eq!(h.tokens(), "rust gui sdl");
}

#[test]
fn a_click_between_the_tokens_focuses_the_text() {
    let mut h = Harness::new(tags());

    h.click(point(CORNER.x + 4, CORNER.y + 20));

    let field = h.part("field");

    assert_eq!(h.focus(), Some(field));
}

#[test]
fn dragging_a_token_reorders_it() {
    let mut h = Harness::new(wide());
    let (first, last) = (h.body("rust"), h.rect("sdl"));

    h.drag(first, point(last.x + last.w as i32 - 2, first.y));

    assert_eq!(h.tokens(), "gui sdl rust");
    assert_eq!(h.labels(), ["gui", "sdl", "rust"]);
    assert_eq!(h.selected().as_deref(), Some("rust"));
    assert_eq!(h.log, ["gui sdl rust"]);

    let (from, to) = (h.body("rust"), h.rect("gui"));

    h.drag(from, point(to.x + 1, from.y));
    assert_eq!(h.tokens(), "rust gui sdl");
}

#[test]
fn escape_cancels_a_drag() {
    let mut h = Harness::new(wide());
    let (first, last) = (h.body("rust"), h.rect("sdl"));
    let end = point(last.x + last.w as i32 - 2, first.y);

    h.press(first);
    h.move_to(end);
    h.key(Key::Escape);
    h.release(end);

    assert_eq!(h.tokens(), "rust gui sdl");
    assert!(h.log.is_empty());
}

#[test]
fn a_drag_shows_where_the_token_goes() {
    let mut h = Harness::new(wide());
    let (first, last) = (h.body("rust"), h.rect("sdl"));
    let mark = PaintCall::FillRect(
        Rect::new(
            last.x - CORNER.x + last.w as i32 + 1,
            last.y - CORNER.y,
            2,
            last.h,
        ),
        Color::BLACK,
    );
    let shown = |h: &mut Harness| {
        let mut painter = RecordingPainter::default();

        h.field().paint(&mut painter);
        painter.calls.contains(&mark)
    };

    h.press(first);
    h.move_to(point(last.x + last.w as i32 + 5, first.y));
    assert!(shown(&mut h));

    h.release(point(last.x + last.w as i32 + 5, first.y));
    assert!(!shown(&mut h));
}

#[test]
fn tokens_match_the_mockup() {
    let mut h = Harness::new(tags());
    let rects: Vec<Rect> = h.boxes().into_iter().map(|(_, rect, _)| rect).collect();
    let (x, y) = (CORNER.x + 6, CORNER.y + 5);

    assert!(rects.iter().all(|rect| rect.h == 22 && rect.y == y));
    assert_eq!(rects[0].x, x);
    assert_eq!(rects[1].x, rects[0].x + rects[0].w as i32 + 4);
    assert_eq!(h.height(), 32);
}

#[test]
fn the_field_grows_and_shrinks_with_its_lines() {
    let mut h = Harness::focused(TokenField::new());

    for token in ["widgets", "layouts", "paintings"] {
        h.typed(token);
        h.key(Key::Return);
    }

    let (first, last) = (h.rect("widgets"), h.rect("paintings"));

    assert_eq!((last.x, last.y), (first.x, first.y + 26));
    assert_eq!(h.height(), 58);

    h.key(Key::Backspace);
    h.key(Key::Backspace);
    assert_eq!(h.tokens(), "widgets layouts");

    h.key(Key::Backspace);
    h.key(Key::Backspace);
    assert_eq!(h.height(), 32);
}

#[test]
fn the_asked_height_is_the_smallest() {
    let mut h = Harness::new(TokenField::new().size(254, 84));

    assert_eq!(h.height(), 84);

    h.field().set_tokens((0..12).map(|n| format!("token {n}")));
    h.frame();
    assert!(h.height() > 84);

    h.field().set_tokens(["a"]);
    h.frame();
    assert_eq!(h.height(), 84);
}

#[test]
fn a_narrower_field_wraps_into_more_lines() {
    let mut h = Harness::new(wide());

    assert_eq!(h.height(), 32);

    h.field().set_size(size(120, 32));
    h.frame();
    assert_eq!(h.height(), 58);

    h.field().set_size(size(340, 32));
    h.frame();
    assert_eq!(h.height(), 32);
}

#[test]
fn in_a_layout_the_parent_makes_room() {
    let mut engine: Engine<Log> = Engine::new(size(600, 420), 30);
    let mut backend = HeadlessBackend::new(size(600, 420));
    let mut log = Log::new();
    let mut panel = Panel::new().size(200, 300);

    panel.set_layout(Box::new(Column::new()));

    let panel = engine.add_widget(panel);
    let tokens = engine.add_child_widget(panel, TokenField::new());
    let below = engine.add_child_widget(panel, TextField::new());
    let mut top_after = |tokens_now: &[&str]| {
        engine
            .widgets()
            .get_as_mut::<TokenField>(tokens)
            .unwrap()
            .set_tokens(tokens_now.iter().copied());

        for _ in 0..4 {
            engine.widgets().draw_loop(&mut backend);
            engine.advance(Instant::now(), &mut log);
        }

        engine.widgets().get(below).unwrap().get_origin().y
    };
    let one_line = top_after(&["a"]);
    let two_lines = top_after(&["widgets", "layouts", "paintings"]);

    assert_eq!(two_lines, one_line + 26);
    assert_eq!(top_after(&["a"]), one_line);
}

#[test]
fn a_refused_token_stays_as_text() {
    let mut h = Harness::focused(TokenField::new().validate(|text| text.contains('@')));

    h.typed("someone");
    h.key(Key::Return);
    assert_eq!(h.tokens(), "");
    assert_eq!(h.text(), "someone");
    assert!(h.log.is_empty());

    h.typed("@example.com,");
    assert_eq!(h.tokens(), "someone@example.com");
    assert_eq!(h.text(), "");
}

#[test]
fn correcting_refused_text_keeps_the_caret_and_waits_for_return() {
    let mut h = Harness::focused(TokenField::new().validate(|text| text.contains('@')));

    h.send(InputEvent::Text("ana,bob".into()));
    assert_eq!((h.tokens(), h.text()), (String::new(), "ana,bob".into()));

    h.key(Key::Home);

    for _ in 0..3 {
        h.key(Key::Right);
    }

    h.typed("@example.com");
    assert_eq!(
        (h.tokens(), h.text()),
        (String::new(), "ana@example.com,bob".into())
    );

    h.key(Key::Return);
    assert_eq!(
        (h.tokens(), h.text()),
        ("ana@example.com".into(), "bob".into())
    );
    assert_eq!(h.log, ["ana@example.com"]);
}

#[test]
fn a_list_pasted_over_refused_text_is_split() {
    let mut h = Harness::focused(TokenField::new().validate(|text| text.contains('@')));

    h.send(InputEvent::Text("ana,bob".into()));
    h.send(InputEvent::KeyDown {
        key: Key::Home,
        modifiers: Modifiers::SHIFT,
        repeat: false,
    });
    h.send(InputEvent::Text("eve@example.com,dan".into()));

    assert_eq!(
        (h.tokens(), h.text()),
        ("eve@example.com".into(), "dan".into())
    );
}

#[test]
fn unique_refuses_a_duplicate() {
    let mut h = Harness::focused(tags().unique(true));

    h.typed("gui,");
    assert_eq!(h.tokens(), "rust gui sdl");
    assert_eq!(h.text(), "gui");

    let mut h = Harness::focused(tags());

    h.typed("gui,");
    assert_eq!(h.tokens(), "rust gui sdl gui");
}

fn suggesting() -> TokenField {
    TokenField::new()
        .tokens(["rust", "gui"])
        .suggestions(["sdl2", "SDL3", "rust"])
        .unique(true)
}

#[test]
fn suggestions_open_below_the_text_while_typing() {
    let mut h = Harness::focused(suggesting());

    assert!(!h.list_open());
    h.typed("sd");
    assert!(h.list_open());

    let (list, gui) = (h.list_rect(), h.rect("gui"));

    assert_eq!(list.y, CORNER.y + 32);
    assert_eq!(list.x, gui.x + gui.w as i32 + 4);
    assert_eq!((list.w, list.h), (110, 42));
    assert_eq!(h.list().selected_rows(), [0]);

    let field = h.part("field");

    assert_eq!(h.focus(), Some(field));

    h.typed("x");
    assert!(!h.list_open());
}

#[test]
fn a_suggestion_is_taken_with_the_keys() {
    let mut h = Harness::focused(suggesting());

    h.typed("sd");
    h.key(Key::Down);
    h.key(Key::Return);

    assert_eq!(h.tokens(), "rust gui SDL3");
    assert_eq!(h.text(), "");
    assert!(!h.list_open());

    h.typed("s");
    h.key(Key::Tab);
    assert_eq!(h.tokens(), "rust gui SDL3 sdl2");
}

#[test]
fn a_separator_takes_the_text_and_not_the_suggestion() {
    let mut h = Harness::focused(suggesting());

    h.typed("sd,");

    assert_eq!(h.tokens(), "rust gui sd");
    assert!(!h.list_open());
}

#[test]
fn a_suggestion_is_taken_with_a_click() {
    let mut h = Harness::focused(suggesting());

    h.typed("sd");

    let list = h.list_rect();

    h.click(point(list.x + 20, list.y + 31));

    let field = h.part("field");

    assert_eq!(h.tokens(), "rust gui SDL3");
    assert_eq!(h.log, ["rust gui SDL3"]);
    assert!(!h.list_open());
    assert_eq!(h.focus(), Some(field));
}

#[test]
fn escape_closes_the_suggestions_and_keeps_the_text() {
    let mut h = Harness::focused(suggesting());

    h.typed("sd");
    h.key(Key::Escape);

    assert!(!h.list_open());
    assert_eq!(h.text(), "sd");

    h.key(Key::Return);
    assert_eq!(h.tokens(), "rust gui sd");
}

#[test]
fn a_token_that_is_there_is_not_suggested_again() {
    let mut h = Harness::focused(suggesting());

    h.typed("ru");
    assert!(!h.list_open());
}

#[test]
fn suggestions_can_arrive_while_typing() {
    let mut h = Harness::focused(TokenField::new());

    h.typed("sd");
    assert!(!h.list_open());

    h.field().set_suggestions(["sdl2"]);
    h.frame();
    assert!(h.list_open());
}

#[test]
fn near_the_window_bottom_suggestions_open_above() {
    let mut h = Harness::focused(suggesting());

    h.field().set_origin(point(50, 380));
    h.frame();
    h.typed("sd");

    let list = h.list_rect();

    assert_eq!(list.y + list.h as i32, 380);
}

#[test]
fn right_to_left_the_tokens_start_at_the_right() {
    let mut h = Harness::in_locale(tags(), "ar");
    let (rust, gui) = (h.rect("rust"), h.rect("gui"));

    assert_eq!(rust.x + rust.w as i32, CORNER.x + 254 - 6);
    assert_eq!(gui.x + gui.w as i32 + 4, rust.x);

    h.click(point(gui.x + 11, gui.y + 11));
    assert_eq!(h.tokens(), "rust sdl");
}

#[test]
fn a_disabled_field_ignores_the_mouse() {
    let mut h = Harness::new(tags());

    h.field().set_enabled(false);
    h.frame();

    let cross = h.cross("gui");

    h.click(cross);
    assert_eq!(h.tokens(), "rust gui sdl");

    h.field().set_enabled(true);
    h.frame();
    h.click(cross);
    assert_eq!(h.tokens(), "rust sdl");
}

#[test]
fn tokens_set_from_code_are_shown_without_an_event() {
    let mut h = Harness::new(tags().unique(true));

    h.field().set_tokens(["a", "a"]);
    h.frame();

    assert_eq!(h.labels(), ["a", "a"]);
    assert!(h.log.is_empty());
}

#[test]
fn properties_read_and_set_the_tokens() {
    let mut field = tags().separators(";");
    let text = |field: &TokenField| {
        field
            .properties()
            .into_iter()
            .find(|property| property.name == "tokens")
            .map(|property| property.value)
    };

    assert_eq!(
        text(&field),
        Some(PropertyValue::Text("rust;gui;sdl".into()))
    );
    assert!(
        field
            .set_property("tokens", &PropertyValue::Text("a; b".into()))
            .unwrap()
    );
    assert_eq!(field.get_tokens(), ["a", "b"]);
    assert!(
        !field
            .set_property("tokens", &PropertyValue::Text("a;b".into()))
            .unwrap()
    );
    assert!(
        field
            .set_property("unique", &PropertyValue::Int(3))
            .is_err()
    );
}

#[test]
fn a_screen_reader_gets_the_tokens() {
    let info = tags().accessibility();

    assert_eq!(info.role, Role::Group);
    assert_eq!(info.value.as_deref(), Some("rust, gui, sdl"));
}
