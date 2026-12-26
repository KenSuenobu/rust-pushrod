// Pagination Tests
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

//! Tests the pagination through the engine, as a user drives it: by clicking, with the keyboard,
//! and by typing the rows per page, with a table showing the rows of each page.

use std::time::Instant;

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::composite::Composite;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::pagination::{Pagination, PaginationCallbacks};
use pushrod_widgets::table_view::{TableColumn, TableModel, TableView, VecTable};
use pushrod_widgets::text_field::TextField;

/// What the callbacks saw, in order.
#[derive(Debug, Default, PartialEq)]
struct Log {
    /// The pages chosen.
    pages: Vec<u32>,
    /// The rows per page asked for.
    sizes: Vec<u32>,
    /// How often the engine's `ValueChanged` came.
    changes: u32,
}

/// An engine with one pagination at 10, 10.
struct Harness {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    pager: WidgetId,
}

impl Harness {
    fn new(pager: Pagination) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(600, 300), 30);
        let pager = engine.add_widget(pager.at(10, 10));

        engine.on_page_change(pager, |log: &mut Log, _ui, _id, page| log.pages.push(page));
        engine.on_page_size_change(pager, |log: &mut Log, _ui, _id, rows| log.sizes.push(rows));
        engine.on_value_change(pager, |log: &mut Log, _ui| log.changes += 1);

        let mut harness = Self {
            engine,
            backend: HeadlessBackend::new(size(600, 300)),
            log: Log::default(),
            pager,
        };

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

    fn click(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Clicks the button at a place in the row, from 0: each is 28 pixels wide, 4 apart.
    fn choose(&mut self, place: i32) {
        self.click(point(10 + place * 32 + 14, 23));
    }

    fn key(&mut self, key: Key) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
    }

    fn pager(&mut self) -> &Pagination {
        self.engine
            .widgets()
            .get_as::<Pagination>(self.pager)
            .unwrap()
    }

    fn field(&mut self) -> WidgetId {
        self.pager().part("rows").unwrap()
    }

    fn field_text(&mut self) -> String {
        let field = self.field();

        self.engine
            .widgets()
            .get_as::<TextField>(field)
            .unwrap()
            .text()
    }

    /// Replaces the field's text by typing, then presses Return.
    fn type_rows(&mut self, text: &str) {
        // The field's box is 44 pixels wide, 114 after nine buttons.
        self.click(point(10 + 284 + 114 + 22, 23));

        for _ in 0..8 {
            self.key(Key::End);
            self.key(Key::Backspace);
        }

        for c in text.chars() {
            self.send(InputEvent::Text(c.to_string()));
        }

        self.key(Key::Return);
    }
}

#[test]
fn clicking_chooses_pages_and_reports_each_once() {
    let mut harness = Harness::new(Pagination::new(20));

    // Previous is dead on page 1, and the current page and a gap do nothing.
    for place in [0, 1, 6] {
        harness.choose(place);
    }

    assert_eq!(harness.log, Log::default());

    // ‹ 1 2 3 4 5 … 20 ›
    harness.choose(5);
    assert_eq!(harness.pager().get_page(), 5);
    // ‹ 1 … 4 5 6 … 20 ›
    harness.choose(8);
    harness.choose(0);
    harness.choose(7);
    harness.choose(8);

    assert_eq!(harness.log.pages, [5, 6, 5, 20]);
    assert_eq!(harness.log.changes, 4);
}

#[test]
fn the_keyboard_moves_between_buttons_and_chooses() {
    let mut harness = Harness::new(Pagination::new(20));

    harness.key(Key::Tab);
    harness.key(Key::Right);
    harness.key(Key::Char(' '));
    assert_eq!(harness.pager().get_page(), 2);

    harness.key(Key::End);
    assert_eq!(harness.pager().get_page(), 2, "End only moves");
    harness.key(Key::Return);
    assert_eq!(harness.pager().get_page(), 20);

    harness.key(Key::Home);
    harness.key(Key::Return);
    assert_eq!(harness.pager().get_page(), 1);

    // Left of page 1 is the dead Previous, so the outline wraps to Next.
    harness.key(Key::Left);
    harness.key(Key::Return);
    harness.key(Key::Return);
    assert_eq!(harness.log.pages, [2, 20, 1, 2, 3]);
}

#[test]
fn typing_rows_per_page_reports_it_and_refuses_nonsense() {
    let mut harness = Harness::new(Pagination::new(20).rows_per_page(25));

    assert_eq!(harness.field_text(), "25");

    harness.type_rows("50");
    assert_eq!(harness.log.sizes, [50]);
    assert_eq!(harness.pager().get_rows_per_page(), Some(50));

    for refused in ["0", "", "ab"] {
        harness.type_rows(refused);
        assert_eq!(harness.field_text(), "50", "{refused:?}");
    }

    assert_eq!(harness.log.sizes, [50]);
    assert_eq!(harness.log.changes, 1);
    assert!(harness.log.pages.is_empty());
}

#[test]
fn leaving_the_field_takes_the_rows_typed() {
    let mut harness = Harness::new(Pagination::new(20).rows_per_page(25));

    // The field's box is 44 pixels wide, 114 after nine buttons.
    harness.click(point(10 + 284 + 114 + 22, 23));

    for _ in 0..8 {
        harness.key(Key::End);
        harness.key(Key::Backspace);
    }

    harness.send(InputEvent::Text("50".to_string()));
    assert!(harness.log.sizes.is_empty());
    harness.key(Key::Tab);

    assert_eq!(harness.log.sizes, [50]);
    assert_eq!(harness.log.changes, 1);
    assert_eq!(harness.pager().get_rows_per_page(), Some(50));
}

#[test]
fn the_field_follows_the_pagination() {
    let mut harness = Harness::new(Pagination::new(20));
    let field = harness.field();

    assert!(harness.engine.widgets().get(field).unwrap().is_hidden());

    let pager = harness.pager;
    let widget = harness
        .engine
        .widgets()
        .get_as_mut::<Pagination>(pager)
        .unwrap();

    widget.set_rows_per_page(10);
    widget.set_enabled(false);
    harness.frame();

    let shown = harness.engine.widgets().get(field).unwrap();

    assert!(!shown.is_hidden());
    assert!(!shown.is_enabled());
    assert_eq!(harness.field_text(), "10");

    harness.choose(8);
    assert!(harness.log.pages.is_empty());
}

#[test]
fn a_table_shows_the_rows_of_the_page_chosen() {
    let rows = |page: u32| (0..10).map(move |n| [format!("Row {}", (page - 1) * 10 + n + 1)]);
    let mut harness = Harness::new(Pagination::new(20));
    let table = harness.engine.add_widget(
        TableView::new(VecTable::new(rows(1)))
            .column(TableColumn::new("Name", 200))
            .at(10, 50)
            .size(284, 200),
    );

    harness
        .engine
        .on_page_change(harness.pager, move |_log: &mut Log, ui, _id, page| {
            if let Some(model) = ui
                .widgets()
                .get_as_mut::<TableView>(table)
                .and_then(TableView::model_mut::<VecTable>)
            {
                model.reset(rows(page));
            }
        });
    harness.choose(5);

    let model = harness
        .engine
        .widgets()
        .get_as::<TableView>(table)
        .unwrap()
        .model::<VecTable>()
        .unwrap();

    assert_eq!(model.cell(0, 0), "Row 41");
}

#[test]
fn the_current_page_is_inverted_and_gaps_are_unboxed_as_in_the_mockup() {
    let mut painter = RecordingPainter::default();

    Pagination::new(20).paint(&mut painter);

    let place = |n: i32| Rect::new(n * 32, 0, 28, 26);
    let calls = &painter.calls;

    assert!(calls.contains(&PaintCall::FillRect(place(1), Color::BLACK)));
    assert!(calls.contains(&PaintCall::FillRect(place(2), Color::WHITE)));
    // Previous has nowhere to go on page 1, and is drawn like the others, as in the mockup.
    assert!(calls.contains(&PaintCall::FillRect(place(0), Color::WHITE)));
    // The gap has no face.
    assert!(!calls.contains(&PaintCall::FillRect(place(6), Color::WHITE)));
}
