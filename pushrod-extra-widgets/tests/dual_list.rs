// Dual List Tests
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

//! Tests that drive a dual list through a headless engine, frame by frame, the way
//! `Engine::run` does.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::Composite;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::dual_list::{DualList, DualListCallbacks};
use pushrod_extra_widgets::filter_field::FilterField;
use pushrod_widgets::list_view::ListView;
use pushrod_widgets::text::Text;

/// What the callbacks saw: the chosen items at each change.
#[derive(Debug, Default)]
struct Log {
    changes: Vec<Vec<String>>,
}

/// A window with the mockup's dual list at (10, 10), 420 by 150 pixels.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    list: WidgetId,
}

/// The buttons' centers in the window.
const ADD: (i32, i32) = (206, 51);
const ADD_ALL: (i32, i32) = (206, 79);
const REMOVE: (i32, i32) = (206, 107);
const REMOVE_ALL: (i32, i32) = (206, 135);
/// With filter fields the lists, and the buttons beside them, are 28 pixels lower.
const FILTERED_ADD_ALL: (i32, i32) = (206, 107);
const UP: (i32, i32) = (406, 50);
const DOWN: (i32, i32) = (406, 72);

/// The mockup's items.
const AVAILABLE: [&str; 3] = ["Size", "Type", "Owner"];
const CHOSEN: [&str; 2] = ["Name", "Modified"];

impl Fixture {
    /// Builds the window around a dual list.
    fn new(widget: DualList) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(440, 240), 30);
        let list = engine.add_widget(widget.at(10, 10));

        engine.on_chosen_change(list, |log: &mut Log, ui, id| {
            let items = ui.widgets().get_as::<DualList>(id).unwrap().chosen();

            log.changes.push(items);
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(440, 240)),
            log: Log::default(),
            list,
        };

        fixture.frame();
        fixture.frame();
        fixture
    }

    /// The mockup's dual list.
    fn mockup() -> Self {
        Self::new(DualList::new(AVAILABLE, CHOSEN).chosen_label("Shown columns"))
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

    /// Moves the pointer to a window position.
    fn move_to(&mut self, (x, y): (i32, i32)) {
        self.send(InputEvent::MouseMove {
            position: point(x, y),
        });
    }

    /// Presses the left button.
    fn down(&mut self, at: (i32, i32), clicks: u8) {
        self.move_to(at);
        self.send(InputEvent::MouseDown {
            position: point(at.0, at.1),
            button: MouseButton::Left,
            clicks,
        });
    }

    /// Releases the left button.
    fn up(&mut self, at: (i32, i32)) {
        self.send(InputEvent::MouseUp {
            position: point(at.0, at.1),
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

    /// Double-clicks at a window position.
    fn double_click(&mut self, at: (i32, i32)) {
        self.click(at);
        self.down(at, 2);
        self.up(at);
    }

    /// Drags with the left button from one window position to another, in steps.
    fn drag(&mut self, from: (i32, i32), to: (i32, i32)) {
        self.down(from, 1);

        for step in 1..=4 {
            self.move_to((
                from.0 + (to.0 - from.0) * step / 4,
                from.1 + (to.1 - from.1) * step / 4,
            ));
        }

        self.up(to);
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

    /// Returns the window position of the text of a row of the available list.
    fn available_row(slot: i32) -> (i32, i32) {
        (90, 10 + 26 + 1 + slot * 20 + 10)
    }

    /// Returns the window position of the text of a row of the chosen list.
    fn chosen_row(slot: i32) -> (i32, i32) {
        (310, 10 + 26 + 1 + slot * 20 + 10)
    }

    /// Returns the dual list.
    fn widget(&mut self) -> &mut DualList {
        let id = self.list;

        self.engine.widgets().get_as_mut::<DualList>(id).unwrap()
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

    /// Returns the items not chosen.
    fn available(&mut self) -> Vec<String> {
        self.widget().available()
    }

    /// Returns the items chosen.
    fn chosen(&mut self) -> Vec<String> {
        self.widget().chosen()
    }

    /// Returns a list view's selection.
    fn selected(&mut self, name: &str) -> Vec<usize> {
        let id = self.part(name);

        self.engine
            .widgets()
            .get_as::<ListView>(id)
            .unwrap()
            .selected_rows()
    }

    /// Returns which of `>`, `>>`, `<`, `<<`, up, and down are enabled.
    fn enabled(&mut self) -> [bool; 6] {
        ["add", "add_all", "remove", "remove_all", "up", "down"].map(|name| {
            let id = self.part(name);

            self.engine.widgets().get(id).unwrap().is_enabled()
        })
    }
}

#[test]
fn buttons_are_disabled_when_they_have_nothing_to_do() {
    let mut f = Fixture::mockup();

    assert_eq!(f.enabled(), [false, true, false, true, false, false]);

    f.click(Fixture::available_row(1));
    assert_eq!(f.enabled(), [true, true, false, true, false, false]);

    // Each list keeps its own selection.
    f.click(Fixture::chosen_row(0));
    assert_eq!(f.enabled(), [true, true, true, true, false, true]);

    f.click(Fixture::chosen_row(1));
    assert_eq!(f.enabled(), [true, true, true, true, true, false]);
}

#[test]
fn greater_than_moves_the_selected_row_to_the_end_of_the_chosen_list() {
    let mut f = Fixture::mockup();

    f.click(Fixture::available_row(1));
    f.click(ADD);

    assert_eq!(f.available(), ["Size", "Owner"]);
    assert_eq!(f.chosen(), ["Name", "Modified", "Type"]);
    assert_eq!(f.selected("chosen"), [2]);
    assert!(f.selected("available").is_empty());
    assert_eq!(f.log.changes, [["Name", "Modified", "Type"]]);
    assert_eq!(f.enabled(), [false, true, true, true, true, false]);
}

#[test]
fn up_reorders_the_chosen_list() {
    let mut f = Fixture::mockup();

    f.click(Fixture::available_row(1));
    f.click(ADD);
    f.click(UP);

    assert_eq!(f.chosen(), ["Name", "Type", "Modified"]);
    assert_eq!(f.selected("chosen"), [1]);
    assert_eq!(f.log.changes.len(), 2);

    f.click(DOWN);

    assert_eq!(f.chosen(), ["Name", "Modified", "Type"]);
    assert_eq!(f.selected("chosen"), [2]);
}

#[test]
fn several_rows_move_and_order_together() {
    let mut f = Fixture::mockup();

    f.click(Fixture::available_row(0));
    f.send(InputEvent::ModifiersChanged(Modifiers::SHIFT));
    f.click(Fixture::available_row(2));
    f.send(InputEvent::ModifiersChanged(Modifiers::empty()));

    assert_eq!(f.selected("available").len(), 3);

    f.click(ADD);

    assert_eq!(f.chosen(), ["Name", "Modified", "Size", "Type", "Owner"]);
    assert_eq!(f.selected("chosen"), [2, 3, 4]);

    f.click(UP);

    assert_eq!(f.chosen(), ["Name", "Size", "Type", "Owner", "Modified"]);
    assert_eq!(f.selected("chosen"), [1, 2, 3]);
}

#[test]
fn less_than_moves_a_chosen_row_back() {
    let mut f = Fixture::mockup();

    f.click(Fixture::chosen_row(0));
    f.click(REMOVE);

    assert_eq!(f.available(), ["Size", "Type", "Owner", "Name"]);
    assert_eq!(f.chosen(), ["Modified"]);
    assert_eq!(f.selected("available"), [3]);
    assert_eq!(f.log.changes, [["Modified"]]);
}

#[test]
fn the_double_arrows_move_everything() {
    let mut f = Fixture::mockup();

    f.click(ADD_ALL);

    assert!(f.available().is_empty());
    assert_eq!(f.chosen(), ["Name", "Modified", "Size", "Type", "Owner"]);
    assert_eq!(f.enabled(), [false, false, true, true, true, false]);

    f.click(REMOVE_ALL);

    assert!(f.chosen().is_empty());
    assert_eq!(f.available(), ["Name", "Modified", "Size", "Type", "Owner"]);
    assert_eq!(f.log.changes.len(), 2);
    assert_eq!(f.enabled(), [true, true, false, false, false, false]);
}

#[test]
fn a_double_click_moves_the_row_across() {
    let mut f = Fixture::mockup();

    f.double_click(Fixture::available_row(0));

    assert_eq!(f.available(), ["Type", "Owner"]);
    assert_eq!(f.chosen(), ["Name", "Modified", "Size"]);

    f.double_click(Fixture::chosen_row(1));

    assert_eq!(f.available(), ["Type", "Owner", "Modified"]);
    assert_eq!(f.chosen(), ["Name", "Size"]);
    assert_eq!(f.log.changes.len(), 2);
}

#[test]
fn return_moves_the_row_with_the_cursor() {
    let mut f = Fixture::mockup();

    f.click(Fixture::available_row(2));
    f.key(Key::Return);

    assert_eq!(f.available(), ["Size", "Type"]);
    assert_eq!(f.chosen(), ["Name", "Modified", "Owner"]);
}

#[test]
fn dragging_a_row_to_the_other_list_moves_it_where_it_lands() {
    let mut f = Fixture::mockup();

    f.drag(Fixture::available_row(1), (310, 10 + 26 + 1 + 3));

    assert_eq!(f.available(), ["Size", "Owner"]);
    assert_eq!(f.chosen(), ["Type", "Name", "Modified"]);
    assert_eq!(f.log.changes, [["Type", "Name", "Modified"]]);

    f.drag(Fixture::chosen_row(0), (90, 10 + 26 + 1 + 3));

    assert_eq!(f.available(), ["Size", "Owner", "Type"]);
    assert_eq!(f.chosen(), ["Name", "Modified"]);
}

#[test]
fn dragging_inside_the_chosen_list_orders_it() {
    let mut f = Fixture::new(DualList::new(AVAILABLE, ["Name", "Modified", "Type"]));

    f.drag(Fixture::chosen_row(2), (310, 10 + 26 + 1 + 5));

    assert_eq!(f.chosen(), ["Type", "Name", "Modified"]);
    assert_eq!(f.selected("chosen"), [0]);
    assert_eq!(f.log.changes.len(), 1);

    // A drop where the row already is changes nothing.
    f.drag(Fixture::chosen_row(0), (310, 10 + 26 + 1 + 5));

    assert_eq!(f.log.changes.len(), 1);
}

#[test]
fn dragging_inside_the_available_list_does_nothing() {
    let mut f = Fixture::mockup();

    f.drag(Fixture::available_row(0), Fixture::available_row(2));

    assert_eq!(f.available(), AVAILABLE);
    assert!(f.log.changes.is_empty());
}

#[test]
fn a_disabled_dual_list_ignores_the_buttons() {
    let mut f = Fixture::mockup();

    f.click(Fixture::available_row(1));
    f.widget().set_enabled(false);
    f.frame();

    assert_eq!(f.enabled(), [false; 6]);

    f.click(ADD);
    f.click(ADD_ALL);

    assert_eq!(f.available(), AVAILABLE);
    assert!(f.log.changes.is_empty());
}

#[test]
fn set_items_replaces_both_lists_without_an_event() {
    let mut f = Fixture::mockup();

    f.click(Fixture::available_row(0));
    f.widget().set_items(["a"], ["b", "c"]);
    f.frame();
    f.frame();

    assert_eq!(f.available(), ["a"]);
    assert_eq!(f.chosen(), ["b", "c"]);
    assert!(f.selected("available").is_empty());
    assert!(f.log.changes.is_empty());
    assert_eq!(f.enabled(), [false, true, false, true, false, false]);
}

#[test]
fn the_labels_show_their_text() {
    let mut f = Fixture::mockup();
    let available = f.part("available_label");
    let chosen = f.part("chosen_label");

    assert_eq!(
        f.engine
            .widgets()
            .get_as::<Text>(available)
            .unwrap()
            .get_text(),
        "Available"
    );
    assert_eq!(
        f.engine
            .widgets()
            .get_as::<Text>(chosen)
            .unwrap()
            .get_text(),
        "Shown columns"
    );

    f.widget()
        .set_property("chosen_label", &PropertyValue::Text("Kept".into()))
        .unwrap();
    f.frame();
    f.frame();

    assert_eq!(
        f.engine
            .widgets()
            .get_as::<Text>(chosen)
            .unwrap()
            .get_text(),
        "Kept"
    );
}

#[test]
fn the_items_are_properties() {
    let mut list = DualList::new(["a"], ["b"]);

    assert!(
        list.set_property("available", &PropertyValue::Text("x\ny".into()))
            .unwrap()
    );
    assert!(
        !list
            .set_property("available", &PropertyValue::Text("x\ny".into()))
            .unwrap()
    );
    assert!(
        list.set_property("chosen", &PropertyValue::Text("z".into()))
            .unwrap()
    );
    assert_eq!(list.available(), ["x", "y"]);
    assert_eq!(list.chosen(), ["z"]);
    assert!(
        list.set_property("no_such", &PropertyValue::Bool(true))
            .is_err()
    );
}

/// Types into a filter field of the dual list.
fn type_in(f: &mut Fixture, filter: &str, text: &str) {
    let field = f.part(filter);
    let part = f
        .engine
        .widgets()
        .get_as::<FilterField>(field)
        .unwrap()
        .field()
        .unwrap();

    f.engine.widgets().set_focus(part);
    f.send(InputEvent::Text(text.to_string()));
    f.frame();
    f.frame();
}

#[test]
fn filters_hide_rows_and_the_double_arrows_move_only_what_shows() {
    let mut f = Fixture::new(
        DualList::new(["Size", "Type", "Owner", "Status"], ["Name"])
            .filters(true)
            .size(420, 180),
    );

    type_in(&mut f, "available_filter", "s");

    let available = f.part("available");
    let shown = f
        .engine
        .widgets()
        .get_as::<ListView>(available)
        .unwrap()
        .row_count();

    // Size and Status.
    assert_eq!(shown, 2);
    assert!(f.enabled()[1]);

    f.click(FILTERED_ADD_ALL);

    assert_eq!(f.available(), ["Type", "Owner"]);
    assert_eq!(f.chosen(), ["Name", "Size", "Status"]);
}

#[test]
fn a_filter_that_matches_nothing_disables_the_buttons_that_need_rows() {
    let mut f = Fixture::new(
        DualList::new(AVAILABLE, CHOSEN)
            .filters(true)
            .size(420, 180),
    );

    type_in(&mut f, "available_filter", "zz");

    assert_eq!(f.enabled(), [false, false, false, true, false, false]);

    f.click(FILTERED_ADD_ALL);

    assert_eq!(f.available(), AVAILABLE);
    assert!(f.log.changes.is_empty());
}

#[test]
fn a_registered_dual_list_takes_its_items_and_labels() {
    use pushrod::registry::{Properties, WidgetRegistry};

    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.dual_list",
            &Properties::new()
                .with_text("available", "Size\nOwner")
                .with_text("chosen", "Name")
                .with_text("chosen_label", "Shown columns")
                .with_bool("filters", true),
        )
        .unwrap();
    let list = (made.as_ref() as &dyn std::any::Any)
        .downcast_ref::<DualList>()
        .unwrap();

    assert_eq!(list.available(), ["Size", "Owner"]);
    assert_eq!(list.chosen(), ["Name"]);
    assert!(list.properties().iter().any(|p| {
        p.name == "chosen_label"
            && matches!(&p.value, PropertyValue::Text(t) if t == "Shown columns")
    }));
    assert!(
        list.properties()
            .iter()
            .any(|p| { p.name == "filters" && matches!(p.value, PropertyValue::Bool(true)) })
    );
    assert_eq!(
        registry.default_event("extra.dual_list").map(|e| e.name),
        Some("ChosenChanged")
    );
}
