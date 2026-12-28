// Filter Field Tests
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

//! Tests that drive a filter field and the views it filters through a headless engine, frame by
//! frame, the way `Engine::run` does.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::input::{InputEvent, Key, Modifiers};
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::filter_field::{
    FilterChanged, FilterField, FilterFieldCallbacks, FilteredList, FilteredTable, FilteredTree,
};
use pushrod_extra_widgets::tree_view::{TreeView, VecTree};
use pushrod_widgets::list_view::{ListModel, ListView, VecModel};
use pushrod_widgets::table_view::{TableModel, TableView, VecTable};
use pushrod_widgets::text_field::TextField;

/// What the callbacks saw.
#[derive(Debug, Default)]
struct Log {
    /// Each change: the text and the match count.
    changes: Vec<(String, usize)>,
}

/// A window with a filter field and the view it filters.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    field: WidgetId,
    view: WidgetId,
}

impl Fixture {
    /// Builds a window around a view made from the field's filter.
    fn new(
        field: FilterField,
        make: impl FnOnce(&mut Engine<Log>, pushrod_extra_widgets::filter_field::Filter) -> WidgetId,
    ) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(400, 300), 30);
        let filter = field.filter();
        let field = engine.add_widget(field.at(10, 10).size(240, 26));
        let view = make(&mut engine, filter);

        engine
            .widgets()
            .get_as_mut::<FilterField>(field)
            .unwrap()
            .set_view(view);
        engine.on_filter_change(field, |log: &mut Log, _ui, changed: &FilterChanged| {
            log.changes.push((changed.text.clone(), changed.matches));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(400, 300)),
            log: Log::default(),
            field,
            view,
        };
        let part = fixture.part();

        fixture.engine.widgets().set_focus(part);
        fixture.frame();
        fixture
    }

    /// A list of five names.
    fn list() -> Self {
        Self::new(FilterField::new(), |engine, filter| {
            let model = FilteredList::new(
                VecModel::new(["Ada", "Grace", "Alan", "Margaret", "Barbara"]),
                filter,
            );

            engine.add_widget(ListView::new(model).at(10, 50).size(240, 150))
        })
    }

    /// The text field part.
    fn part(&mut self) -> WidgetId {
        let field = self.field;

        self.engine
            .widgets()
            .get_as::<FilterField>(field)
            .unwrap()
            .field()
            .unwrap()
    }

    /// Draws a frame and delivers what it queued.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(Instant::now(), &mut self.log);
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    /// Types text into the focused field.
    fn type_text(&mut self, text: &str) {
        self.engine
            .dispatch(InputEvent::Text(text.into()), &mut self.log);
        self.frame();
    }

    /// Presses a key.
    fn press(&mut self, key: Key) {
        self.engine.dispatch(
            InputEvent::KeyDown {
                key,
                modifiers: Modifiers::empty(),
                repeat: false,
            },
            &mut self.log,
        );
        self.frame();
    }

    /// The text in the field.
    fn text(&mut self) -> String {
        let part = self.part();

        self.engine
            .widgets()
            .get_as::<TextField>(part)
            .unwrap()
            .text()
    }

    /// The rows the list shows.
    fn rows(&mut self) -> Vec<String> {
        let view = self.view;
        let list = self.engine.widgets().get_as::<ListView>(view).unwrap();

        list.model::<FilteredList<VecModel>>()
            .map(|model| (0..model.len()).map(|row| model.item(row)).collect())
            .unwrap()
    }
}

#[test]
fn typing_hides_the_rows_that_do_not_match_ignoring_case() {
    let mut fixture = Fixture::list();

    assert_eq!(fixture.rows().len(), 5);

    fixture.type_text("AR");

    assert_eq!(fixture.rows(), ["Margaret", "Barbara"]);
    assert_eq!(fixture.log.changes, [("AR".to_string(), 2)]);

    let view = fixture.view;

    assert_eq!(
        fixture
            .engine
            .widgets()
            .get_as::<ListView>(view)
            .unwrap()
            .row_count(),
        2
    );
}

#[test]
fn clearing_the_field_shows_every_row_again() {
    let mut fixture = Fixture::list();

    fixture.type_text("gr");
    assert_eq!(fixture.rows(), ["Grace"]);

    for _ in 0..2 {
        fixture.press(Key::Backspace);
    }

    assert_eq!(fixture.text(), "");
    assert_eq!(fixture.rows().len(), 5);
    assert_eq!(fixture.log.changes.last(), Some(&(String::new(), 5)));
}

#[test]
fn a_list_with_no_match_shows_the_message_on_one_row() {
    let mut fixture = Fixture::list();

    fixture.type_text("zz");

    assert_eq!(fixture.rows(), ["No matches"]);
    assert_eq!(fixture.log.changes, [("zz".to_string(), 0)]);

    let view = fixture.view;
    let list = fixture.engine.widgets().get_as::<ListView>(view).unwrap();
    let model = list.model::<FilteredList<VecModel>>().unwrap();

    assert_eq!(model.source_index(0), None);
}

#[test]
fn a_custom_matcher_replaces_the_rule() {
    let mut fixture = Fixture::new(
        FilterField::new().matcher(|query, text| text.starts_with(query)),
        |engine, filter| {
            let model = FilteredList::new(VecModel::new(["Ada", "Grace", "Alan"]), filter);

            engine.add_widget(ListView::new(model).at(10, 50).size(240, 150))
        },
    );

    fixture.type_text("A");

    assert_eq!(fixture.rows(), ["Ada", "Alan"]);

    fixture.type_text("d");

    assert_eq!(fixture.rows(), ["Ada"]);
}

#[test]
fn the_message_can_be_changed() {
    let mut fixture = Fixture::new(
        FilterField::new().no_match_text("Nothing here"),
        |engine, filter| {
            let model = FilteredList::new(VecModel::new(["Ada"]), filter);

            engine.add_widget(ListView::new(model).at(10, 50).size(240, 150))
        },
    );

    fixture.type_text("q");

    assert_eq!(fixture.rows(), ["Nothing here"]);
}

#[test]
fn source_index_maps_a_row_to_the_row_that_was_wrapped() {
    let mut fixture = Fixture::list();

    fixture.type_text("ar");

    let view = fixture.view;
    let list = fixture.engine.widgets().get_as::<ListView>(view).unwrap();
    let model = list.model::<FilteredList<VecModel>>().unwrap();

    assert_eq!(model.source_index(0), Some(3));
    assert_eq!(model.source_index(1), Some(4));
    assert_eq!(model.source_index(2), None);
}

#[test]
fn down_moves_the_focus_into_the_view() {
    let mut fixture = Fixture::list();
    let view = fixture.view;

    fixture.press(Key::Down);

    assert_eq!(fixture.engine.widgets().focused(), Some(view));
}

#[test]
fn a_table_matches_any_column_or_only_the_chosen_ones() {
    let rows = [
        ["Ada", "Analyst"],
        ["Grace", "Admiral"],
        ["Alan", "Gardener"],
    ];
    let build = |engine: &mut Engine<Log>, filter| {
        let model = FilteredTable::new(VecTable::new(rows), 2, filter);

        engine.add_widget(TableView::new(model).at(10, 50).size(240, 150))
    };
    let count = |fixture: &mut Fixture| {
        let view = fixture.view;

        fixture
            .engine
            .widgets()
            .get_as::<TableView>(view)
            .unwrap()
            .row_count()
    };

    let mut all = Fixture::new(FilterField::new(), build);

    all.type_text("gar");

    assert_eq!(count(&mut all), 1);
    assert_eq!(all.log.changes, [("gar".to_string(), 1)]);

    let mut first = Fixture::new(FilterField::new().columns([0]), build);

    first.type_text("gar");

    // Nothing in the names matches, so the message row shows.
    assert_eq!(count(&mut first), 1);
    assert_eq!(first.log.changes, [("gar".to_string(), 0)]);

    let view = first.view;
    let table = first.engine.widgets().get_as::<TableView>(view).unwrap();
    let model = table.model::<FilteredTable<VecTable>>().unwrap();

    assert_eq!(model.cell(0, 0), "No matches");
    assert_eq!(model.source_index(0), None);
}

/// A tree of documents, as in the mockup.
fn documents() -> VecTree {
    VecTree::outline(
        "Documents\n\tLetters\n\t\tada.txt\n\tReports\n\t\tq3.txt\n\t\tq4.txt\nPictures",
    )
}

fn tree_fixture() -> Fixture {
    Fixture::new(FilterField::new(), |engine, filter| {
        let source = FilteredTree::new(documents(), 1, filter);

        engine.add_widget(TreeView::new(source).at(10, 50).size(240, 150))
    })
}

#[test]
fn a_tree_keeps_the_parents_of_a_match_and_opens_them() {
    let mut fixture = tree_fixture();
    let view = fixture.view;

    fixture.type_text("q4");

    let tree = fixture.engine.widgets().get_as::<TreeView>(view).unwrap();

    // Documents (0), Reports (3), q4.txt (5).
    assert_eq!(tree.shown_items(), [0, 3, 5]);
    assert_eq!(fixture.log.changes, [("q4".to_string(), 1)]);
}

#[test]
fn a_tree_with_no_match_shows_the_message() {
    let mut fixture = tree_fixture();
    let view = fixture.view;

    fixture.type_text("zz");

    let tree = fixture.engine.widgets().get_as::<TreeView>(view).unwrap();

    assert_eq!(tree.shown_items(), [u64::MAX]);
    assert_eq!(fixture.log.changes, [("zz".to_string(), 0)]);
}

#[test]
fn a_tree_shows_everything_again_when_the_field_is_cleared() {
    let mut fixture = tree_fixture();
    let view = fixture.view;

    fixture.type_text("q4");
    fixture.press(Key::Backspace);
    fixture.press(Key::Backspace);

    let tree = fixture.engine.widgets().get_as::<TreeView>(view).unwrap();

    assert!(tree.shown_items().contains(&6));
    assert!(tree.shown_items().contains(&0));
}

#[test]
fn the_registry_makes_a_filter_field() {
    use pushrod::registry::{Properties, WidgetRegistry};

    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.filter_field",
            &Properties::new()
                .with_int("view", 7)
                .with_text("no_match_text", "None"),
        )
        .unwrap();
    let made: &dyn std::any::Any = made.as_ref();
    let field = made.downcast_ref::<FilterField>().unwrap();

    assert_eq!(field.view(), Some(7));
    assert_eq!(
        registry.default_event("extra.filter_field").map(|e| e.name),
        Some("FilterChanged")
    );
}
