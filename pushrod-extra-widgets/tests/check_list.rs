// Check List Tests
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

//! Tests that drive a check list through a headless engine, frame by frame, the way
//! `Engine::run` does.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::Composite;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::check_list::{CheckList, CheckListCallbacks};
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::list_view::{ListView, VecModel};

/// What the callbacks saw.
#[derive(Debug, Default)]
struct Log {
    events: Vec<String>,
}

/// A window with a check list at (10, 10), 220 pixels wide.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    check_list: WidgetId,
}

/// The mockup's rows.
const FOLDERS: [&str; 5] = ["Documents", "Pictures", "Music", "Videos", "Downloads"];

impl Fixture {
    /// Builds the window around a check list of the given rows and height.
    fn new(rows: &[&str], height: u32) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(320, 240), 30);
        let mut list = CheckList::new(VecModel::new(rows.iter().copied()))
            .header("Include all")
            .at(10, 10)
            .size(220, height);

        list.set_checked(0, true);

        let check_list = engine.add_widget(list);

        engine.on_check_change(check_list, |log: &mut Log, _ui, _id, index, checked| {
            log.events.push(format!("check {index} {checked}"));
        });
        engine.on_selection_change(check_list, |log: &mut Log, _ui| {
            log.events.push("selection".into());
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(320, 240)),
            log: Log::default(),
            check_list,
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

    /// Clicks at a window position, with modifier keys held.
    fn click(&mut self, (x, y): (i32, i32), modifiers: Modifiers) {
        self.send(InputEvent::ModifiersChanged(modifiers));
        self.send(InputEvent::MouseMove {
            position: point(x, y),
        });
        self.send(InputEvent::MouseDown {
            position: point(x, y),
            button: MouseButton::Left,
            clicks: 1,
        });
        self.send(InputEvent::MouseUp {
            position: point(x, y),
            button: MouseButton::Left,
            clicks: 1,
        });
        self.frame();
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

    /// Returns the window position of the box of the row in a slot.
    fn box_of(slot: i32) -> (i32, i32) {
        (10 + 13, 10 + 22 + 1 + slot * 20 + 10)
    }

    /// Returns the window position of the text of the row in a slot.
    fn text_of(slot: i32) -> (i32, i32) {
        (10 + 100, Self::box_of(slot).1)
    }

    /// Returns the check list.
    fn list(&mut self) -> &mut CheckList {
        let id = self.check_list;

        self.engine.widgets().get_as_mut::<CheckList>(id).unwrap()
    }

    /// Returns a part's ID by name.
    fn part(&mut self, name: &str) -> WidgetId {
        self.list()
            .parts()
            .into_iter()
            .find(|(part, _)| &**part == name)
            .unwrap()
            .1
    }

    /// Returns whether a box part is checked, mixed, and hidden.
    fn state(&mut self, name: &str) -> (bool, bool, bool) {
        let id = self.part(name);
        let check_box = self.engine.widgets().get_as::<CheckBox>(id).unwrap();

        (
            check_box.is_checked(),
            check_box.is_indeterminate(),
            check_box.is_hidden(),
        )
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
}

#[test]
fn some_checked_rows_show_a_mixed_header() {
    let mut f = Fixture::new(&FOLDERS, 124);

    assert_eq!(f.state("header"), (false, true, false));
    assert_eq!(f.state("box:0"), (true, false, false));
    assert_eq!(f.state("box:1"), (false, false, false));
}

#[test]
fn clicking_a_box_checks_one_row_and_keeps_the_selection() {
    let mut f = Fixture::new(&FOLDERS, 124);

    f.click(Fixture::text_of(3), Modifiers::empty());
    f.log.events.clear();
    f.click(Fixture::box_of(1), Modifiers::empty());

    assert_eq!(f.list().checked_rows(), [0, 1]);
    assert_eq!(f.selected(), [3]);
    assert_eq!(f.log.events, ["check 1 true"]);
}

#[test]
fn selecting_a_row_does_not_check_it() {
    let mut f = Fixture::new(&FOLDERS, 124);

    f.click(Fixture::text_of(2), Modifiers::empty());

    assert_eq!(f.selected(), [2]);
    assert_eq!(f.list().checked_rows(), [0]);
    assert_eq!(f.log.events, ["selection"]);
}

#[test]
fn space_checks_the_selected_rows_then_clears_them() {
    let mut f = Fixture::new(&FOLDERS, 124);

    f.click(Fixture::text_of(3), Modifiers::empty());
    f.click(Fixture::text_of(4), Modifiers::SHIFT);
    f.send(InputEvent::ModifiersChanged(Modifiers::empty()));
    f.log.events.clear();
    f.key(Key::Char(' '));

    assert_eq!(f.list().checked_rows(), [0, 3, 4]);
    assert_eq!(f.state("box:4"), (true, false, false));
    assert_eq!(f.log.events, ["check 3 true", "check 4 true"]);

    f.log.events.clear();
    f.key(Key::Char(' '));

    assert_eq!(f.list().checked_rows(), [0]);
    assert_eq!(f.log.events, ["check 3 false", "check 4 false"]);
    assert_eq!(f.selected(), [3, 4]);
}

#[test]
fn an_underscore_in_a_row_is_not_a_mnemonic() {
    let mut f = Fixture::new(&["Documents", "a_b"], 124);

    f.send(InputEvent::KeyDown {
        key: Key::Char('b'),
        modifiers: Modifiers::ALT,
        repeat: false,
    });
    f.frame();

    assert_eq!(f.list().checked_rows(), [0]);
    assert!(f.log.events.is_empty());
}

#[test]
fn the_header_checks_all_then_clears_all() {
    let mut f = Fixture::new(&FOLDERS, 124);

    f.click((10 + 12, 10 + 10), Modifiers::empty());

    assert_eq!(f.list().checked_rows(), [0, 1, 2, 3, 4]);
    assert_eq!(f.state("header"), (true, false, false));
    // Row 0 was checked already, so it did not change.
    assert_eq!(f.log.events.len(), 4);

    f.click((10 + 12, 10 + 10), Modifiers::empty());

    assert!(f.list().checked_rows().is_empty());
    assert_eq!(f.state("header"), (false, false, false));
}

#[test]
fn a_mixed_row_shows_the_dash_and_a_click_checks_it() {
    let mut f = Fixture::new(&FOLDERS, 124);

    f.list().set_mixed(1);
    f.frame();

    assert_eq!(f.state("box:1"), (false, true, false));
    assert!(f.log.events.is_empty());

    f.click(Fixture::box_of(1), Modifiers::empty());

    assert!(f.list().is_checked(1));
}

#[test]
fn check_marks_move_with_their_rows() {
    let mut f = Fixture::new(&FOLDERS, 124);

    assert!(
        f.list()
            .update_model::<VecModel>(|model| model.insert(0, "Archive"))
    );
    f.frame();

    assert_eq!(f.list().checked_rows(), [1]);
    assert_eq!(f.state("box:0"), (false, false, false));
    assert_eq!(f.state("box:1"), (true, false, false));

    f.list()
        .update_model::<VecModel>(|model| model.remove(1..6));
    f.frame();

    assert!(f.list().checked_rows().is_empty());
    // The box of the row that is gone is hidden.
    assert!(f.state("box:1").2);

    f.list().set_checked(0, true);
    f.list()
        .update_model::<VecModel>(|model| model.reset(["One"]));
    f.frame();

    assert!(f.list().checked_rows().is_empty());
}

#[test]
fn boxes_follow_the_scrolled_rows() {
    // Three rows fit under the header.
    let mut f = Fixture::new(&FOLDERS, 84);
    let (x, y) = Fixture::box_of(0);

    f.send(InputEvent::MouseMove {
        position: point(x, y),
    });
    f.send(InputEvent::Wheel {
        delta: point(0, -1),
        precise: pushrod::geometry::Vector::new(0.0, -1.0),
    });
    f.frame();

    let id = f.part("list");
    let top = f.engine.widgets().get_as::<ListView>(id).unwrap().top_row();

    assert!(top > 0);
    assert!(!f.state("box:0").0);

    f.click((x, y), Modifiers::empty());

    assert_eq!(f.list().checked_rows(), [0, top]);
}

#[test]
fn update_model_refuses_another_model_type() {
    struct Other;

    impl pushrod_widgets::list_view::ListModel for Other {
        fn len(&self) -> usize {
            0
        }

        fn item(&self, _index: usize) -> String {
            String::new()
        }
    }

    let mut list = CheckList::new(VecModel::new(["One"]));

    assert!(!list.update_model::<Other>(|_| {}));

    // Past the end is ignored.
    list.set_checked(7, true);
    assert!(!list.is_checked(7));
}

#[test]
fn resizing_and_removing_the_header_moves_the_boxes() {
    let mut f = Fixture::new(&FOLDERS, 124);

    f.list().set_size(size(220, 84));
    f.frame();

    assert!(!f.state("box:2").2);
    assert!(f.state("box:3").2);

    f.list()
        .set_property("header", &PropertyValue::Text(String::new()))
        .unwrap();
    f.frame();

    assert!(f.state("header").2);

    // With no header the first row is at the top.
    f.click((10 + 13, 10 + 11), Modifiers::empty());

    assert!(f.list().checked_rows().is_empty());
}
