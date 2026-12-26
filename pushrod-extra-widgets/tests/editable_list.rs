// Editable List Tests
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

//! Tests that drive an editable list through a headless engine, frame by frame, the way
//! `Engine::run` does.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::Composite;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::layout::LayoutDirection;
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::editable_list::{EditableList, EditableListCallbacks};
use pushrod_widgets::list_view::ListView;
use pushrod_widgets::text_field::TextField;

/// What the callbacks saw: the items at each change.
#[derive(Debug, Default)]
struct Log {
    changes: Vec<Vec<String>>,
}

/// A window with an editable list at (10, 10), 220 by 124 pixels.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    list: WidgetId,
}

/// The mockup's items.
const PATHS: [&str; 2] = ["/usr/share/fonts", "/home/user/fonts"];

/// The buttons' centers in the window.
const ADD: (i32, i32) = (22, 123);
const REMOVE: (i32, i32) = (48, 123);
const UP: (i32, i32) = (189, 123);
const DOWN: (i32, i32) = (212, 123);

impl Fixture {
    /// Builds the window around an editable list.
    fn new(widget: EditableList) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(320, 240), 30);
        let list = engine.add_widget(widget.at(10, 10));

        engine.on_items_change(list, |log: &mut Log, ui, id| {
            let items = ui.widgets().get_as::<EditableList>(id).unwrap().items();

            log.changes.push(items);
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(320, 240)),
            log: Log::default(),
            list,
        };

        fixture.frame();
        fixture.frame();
        fixture
    }

    /// Draws a frame and delivers what it queued.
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

    /// Moves the pointer.
    fn move_to(&mut self, (x, y): (i32, i32)) {
        self.send(InputEvent::MouseMove {
            position: point(x, y),
        });
    }

    /// Presses the left button.
    fn down(&mut self, (x, y): (i32, i32), clicks: u8) {
        self.move_to((x, y));
        self.send(InputEvent::MouseDown {
            position: point(x, y),
            button: MouseButton::Left,
            clicks,
        });
    }

    /// Releases the left button.
    fn up(&mut self, (x, y): (i32, i32)) {
        self.send(InputEvent::MouseUp {
            position: point(x, y),
            button: MouseButton::Left,
            clicks: 1,
        });
        self.frame();
    }

    /// Clicks at a window position.
    fn click(&mut self, at: (i32, i32)) {
        self.down(at, 1);
        self.up(at);
    }

    /// Clicks with a modifier key held.
    fn click_with(&mut self, at: (i32, i32), modifiers: Modifiers) {
        self.send(InputEvent::ModifiersChanged(modifiers));
        self.click(at);
        self.send(InputEvent::ModifiersChanged(Modifiers::empty()));
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
        self.frame();
    }

    /// Types text.
    fn text(&mut self, text: &str) {
        self.send(InputEvent::Text(text.to_string()));
        self.frame();
    }

    /// Returns the window position of the text of the row in a slot.
    fn row(slot: i32) -> (i32, i32) {
        (110, 10 + 1 + slot * 20 + 10)
    }

    /// Returns the editable list.
    fn widget(&mut self) -> &mut EditableList {
        let id = self.list;

        self.engine
            .widgets()
            .get_as_mut::<EditableList>(id)
            .unwrap()
    }

    /// Returns a part's ID by name.
    fn part(&mut self, name: &str) -> WidgetId {
        self.widget()
            .parts()
            .into_iter()
            .find(|(part, _)| &**part == name)
            .unwrap()
            .1
    }

    /// Returns the items.
    fn items(&mut self) -> Vec<String> {
        self.widget().items()
    }

    /// Returns the list view's selection.
    fn selected(&mut self) -> Vec<usize> {
        let id = self.part("list");

        self.engine
            .widgets()
            .get_as::<ListView>(id)
            .unwrap()
            .selected_rows()
    }

    /// Returns the editor's text, or `None` while it is hidden.
    fn editor(&mut self) -> Option<String> {
        let id = self.part("editor");
        let field = self.engine.widgets().get_as::<TextField>(id).unwrap();

        (!field.is_hidden()).then(|| field.text())
    }

    /// Returns which of `+`, `-`, up, and down are enabled.
    fn enabled(&mut self) -> [bool; 4] {
        ["add", "remove", "up", "down"].map(|name| {
            let id = self.part(name);

            self.engine.widgets().get(id).unwrap().is_enabled()
        })
    }
}

#[test]
fn buttons_are_disabled_when_they_have_nothing_to_do() {
    let mut f = Fixture::new(EditableList::new(PATHS));

    assert_eq!(f.enabled(), [true, false, false, false]);

    f.click(Fixture::row(0));
    assert_eq!(f.enabled(), [true, true, false, true]);

    f.click(Fixture::row(1));
    assert_eq!(f.enabled(), [true, true, true, false]);

    f.click_with(Fixture::row(0), Modifiers::SHIFT);
    assert_eq!(f.enabled(), [true, true, false, false]);
}

#[test]
fn plus_adds_a_row_that_becomes_an_item_on_return() {
    let mut f = Fixture::new(EditableList::new(PATHS));

    f.click(ADD);

    assert_eq!(f.editor().as_deref(), Some(""));
    assert_eq!(f.items(), PATHS);
    assert_eq!(f.selected(), [2]);
    assert!(f.log.changes.is_empty());

    f.text("  /opt/fonts  ");
    f.key(Key::Return);

    let want = ["/usr/share/fonts", "/home/user/fonts", "/opt/fonts"];

    assert_eq!(f.editor(), None);
    assert_eq!(f.items(), want);
    assert_eq!(f.log.changes, [want.map(String::from).to_vec()]);
}

#[test]
fn escape_and_an_empty_text_drop_a_new_row() {
    let mut f = Fixture::new(EditableList::new(PATHS));

    f.click(ADD);
    f.text("/tmp");
    f.key(Key::Escape);

    assert_eq!(f.editor(), None);
    assert_eq!(f.items(), PATHS);

    f.click(ADD);
    f.click(Fixture::row(0));

    assert_eq!(f.editor(), None);
    assert_eq!(f.items(), PATHS);
    assert_eq!(f.selected(), [0]);
    assert!(f.log.changes.is_empty());
}

#[test]
fn a_click_elsewhere_or_another_button_keeps_the_text() {
    let mut f = Fixture::new(EditableList::new(PATHS));

    f.click(ADD);
    f.text("/opt/fonts");
    f.click(UP);

    assert_eq!(
        f.items(),
        ["/usr/share/fonts", "/opt/fonts", "/home/user/fonts"]
    );
    assert_eq!(f.selected(), [1]);
    assert_eq!(f.log.changes.len(), 2);
}

#[test]
fn double_click_and_f2_edit_in_place() {
    let mut f = Fixture::new(EditableList::new(PATHS));

    f.down(Fixture::row(1), 2);
    f.up(Fixture::row(1));

    assert_eq!(f.editor().as_deref(), Some("/home/user/fonts"));

    f.text("/srv/fonts");
    f.key(Key::Return);

    assert_eq!(f.items(), ["/usr/share/fonts", "/srv/fonts"]);

    f.key(Key::F(2));
    assert_eq!(f.editor().as_deref(), Some("/srv/fonts"));

    f.text("/x");
    f.key(Key::Escape);

    assert_eq!(f.items(), ["/usr/share/fonts", "/srv/fonts"]);
    assert_eq!(f.log.changes.len(), 1);
}

#[test]
fn keeping_a_text_unchanged_emits_nothing() {
    let mut f = Fixture::new(EditableList::new(PATHS).validate(|_| false));

    f.click(Fixture::row(0));
    f.key(Key::F(2));
    f.key(Key::Return);

    assert_eq!(f.editor(), None);
    assert!(f.log.changes.is_empty());
}

#[test]
fn a_refused_text_keeps_the_editor_on_return_and_is_dropped_elsewhere() {
    let list = EditableList::new(PATHS)
        .unique(true)
        .validate(|path| path.starts_with('/'));
    let mut f = Fixture::new(list);

    f.click(ADD);
    f.text("relative");
    f.key(Key::Return);

    assert_eq!(f.editor().as_deref(), Some("relative"));

    f.key(Key::Escape);
    f.click(ADD);
    f.text("/usr/share/fonts");
    f.key(Key::Return);

    assert_eq!(f.editor().as_deref(), Some("/usr/share/fonts"));

    f.click(Fixture::row(0));

    assert_eq!(f.editor(), None);
    assert_eq!(f.items(), PATHS);
    assert!(f.log.changes.is_empty());
}

#[test]
fn duplicates_are_kept_unless_unique() {
    let mut f = Fixture::new(EditableList::new(PATHS));

    f.click(ADD);
    f.text("/usr/share/fonts");
    f.key(Key::Return);

    assert_eq!(f.items().len(), 3);
}

#[test]
fn minus_removes_the_selected_rows() {
    let mut f = Fixture::new(EditableList::new(["a", "b", "c", "d"]));

    f.click(Fixture::row(0));
    f.click_with(Fixture::row(2), Modifiers::CTRL);
    f.click(REMOVE);

    assert_eq!(f.items(), ["b", "d"]);
    assert_eq!(f.selected(), [0]);
    assert_eq!(f.log.changes.len(), 1);

    f.click(REMOVE);
    f.click(REMOVE);

    assert!(f.items().is_empty());
    assert_eq!(f.enabled(), [true, false, false, false]);
}

#[test]
fn up_and_down_move_every_selected_row() {
    let mut f = Fixture::new(EditableList::new(["a", "b", "c", "d"]));

    f.click(Fixture::row(1));
    f.click_with(Fixture::row(3), Modifiers::CTRL);
    f.click(UP);

    assert_eq!(f.items(), ["b", "a", "d", "c"]);
    assert_eq!(f.selected(), [0, 2]);

    f.click(DOWN);

    assert_eq!(f.items(), ["a", "b", "c", "d"]);
    assert_eq!(f.selected(), [1, 3]);
    assert_eq!(f.log.changes.len(), 2);
}

#[test]
fn a_moved_row_stays_in_view() {
    let mut f = Fixture::new(EditableList::new(["1", "2", "3", "4", "5", "6", "7"]));

    f.click(Fixture::row(4));

    for _ in 0..2 {
        f.click(DOWN);
    }

    let id = f.part("list");
    let view = f.engine.widgets().get_as::<ListView>(id).unwrap();

    assert_eq!(view.selected_rows(), [6]);
    assert!(view.row_origin(6).is_some());
}

#[test]
fn dragging_a_row_moves_it() {
    let mut f = Fixture::new(EditableList::new(["a", "b", "c"]));

    f.down(Fixture::row(0), 1);
    f.move_to(Fixture::row(2));
    f.move_to((110, Fixture::row(2).1 + 8));

    let mark = f.part("mark");

    assert!(!f.engine.widgets().get(mark).unwrap().is_hidden());

    f.up((110, Fixture::row(2).1 + 8));

    assert_eq!(f.items(), ["b", "c", "a"]);
    assert_eq!(f.selected(), [2]);
    assert_eq!(f.log.changes.len(), 1);
    assert!(f.engine.widgets().get(mark).unwrap().is_hidden());
}

#[test]
fn escape_cancels_a_drag() {
    let mut f = Fixture::new(EditableList::new(["a", "b", "c"]));

    f.down(Fixture::row(2), 1);
    f.move_to(Fixture::row(0));
    f.key(Key::Escape);
    f.up(Fixture::row(0));

    assert_eq!(f.items(), ["a", "b", "c"]);
    assert!(f.log.changes.is_empty());
}

#[test]
fn set_items_ends_editing_and_emits_nothing() {
    let mut f = Fixture::new(EditableList::new(PATHS));

    f.click(ADD);
    assert!(
        f.widget()
            .set_property("items", &PropertyValue::Text("one\ntwo".into()))
            .unwrap()
    );
    f.frame();

    assert_eq!(f.editor(), None);
    assert_eq!(f.items(), ["one", "two"]);
    assert!(f.log.changes.is_empty());
}

#[test]
fn a_disabled_list_does_nothing() {
    let mut f = Fixture::new(EditableList::new(PATHS));

    f.click(Fixture::row(0));
    f.widget().set_enabled(false);
    f.frame();

    assert_eq!(f.enabled(), [false; 4]);

    f.click(ADD);
    f.down(Fixture::row(1), 2);
    f.up(Fixture::row(1));

    assert_eq!(f.editor(), None);
    assert_eq!(f.items(), PATHS);
}

#[test]
fn the_keyboard_reaches_the_buttons() {
    let mut f = Fixture::new(EditableList::new(PATHS));

    f.click(Fixture::row(0));
    // Past `+` to `-`.
    f.key(Key::Tab);
    f.key(Key::Tab);
    f.key(Key::Char(' '));
    f.send(InputEvent::KeyUp {
        key: Key::Char(' '),
        modifiers: Modifiers::empty(),
    });
    f.frame();

    assert_eq!(f.items(), ["/home/user/fonts"]);
}

#[test]
fn a_right_to_left_editor_covers_its_row_beside_the_scroll_bar() {
    // Returns the editor's left edge and width over the first of enough rows to scroll.
    let editor = |direction| {
        let mut f = Fixture::new(EditableList::new(["a", "b", "c", "d", "e", "f"]));

        f.engine.set_layout_direction(direction);
        f.frame();
        f.down(Fixture::row(0), 2);
        f.up(Fixture::row(0));
        assert_eq!(f.editor().as_deref(), Some("a"));

        let id = f.part("editor");
        let field = f.engine.widgets().get(id).unwrap();

        (field.get_origin().x, field.get_size().w as i32)
    };
    let (left, width) = editor(LayoutDirection::Ltr);

    assert_eq!(editor(LayoutDirection::Rtl), (220 - left - width, width));
}
