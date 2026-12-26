// Pushrod Widgets
// TableView tests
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

//! Tests for the `TableView`: columns, header sorting and resizing, and a virtualized row pool.

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::composite::TypedParts;
use pushrod::drawing_mode::DrawingMode;
use pushrod::engine::Engine;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::paint::TextJustify;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::list_view::SelectionMode;
use pushrod_widgets::table_view::{
    ColumnResized, HeaderCell, SortChanged, TableColumn, TableModel, TableRow, TableView, VecTable,
};
use std::sync::{Arc, Mutex};

/// What the callbacks saw, in order.
type Log = Vec<String>;

/// The window position of the table.
const X: i32 = 10;
const Y: i32 = 10;

/// A window with one 300 by 126 table (a 24-pixel header and five 20-pixel rows) at (10, 10).
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    id: WidgetId,
}

impl Fixture {
    /// Builds the window around a table and draws the first frame.
    fn new(table: TableView) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(400, 400), 60);
        let id = engine.add_widget(table);

        engine.on_selection_change(id, |log, _| log.push("selection".into()));
        engine.on_activate(id, |log, _| log.push("activate".into()));
        engine.on_viewport_change(id, |log, _, o| log.push(format!("top {}", o.y)));
        engine.on_custom::<SortChanged, _>(|log, _, _, e| {
            log.push(format!("sort {} {}", e.column, e.ascending))
        });
        engine.on_custom::<ColumnResized, _>(|log, _, _, e| {
            log.push(format!("resize {} {}", e.column, e.width))
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(400, 400)),
            log: Log::new(),
            id,
        };

        fixture.frame();
        fixture.log.clear();
        fixture
    }

    /// A table of `rows` fictional files: a name, a size, and a date.
    fn files(rows: usize) -> Self {
        let model = VecTable::new((0..rows).map(|n| {
            [
                format!("File {n:03}"),
                format!("{}", (n * 37) % 101),
                format!("2026-01-{:02}", n % 28 + 1),
            ]
        }));

        Self::new(
            TableView::new(model)
                .at(X, Y)
                .size(300, 126)
                .column(TableColumn::new("Name", 150))
                .column(TableColumn::new("Size", 80).align(TextJustify::Right))
                .column(TableColumn::new("Modified", 70).sortable(false)),
        )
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

    /// Presses and releases the left button at a window position.
    fn click_at(&mut self, x: i32, y: i32, modifiers: Modifiers, count: u8) {
        let at = point(x, y);

        self.send(InputEvent::ModifiersChanged(modifiers));
        self.send(InputEvent::MouseDown {
            position: at,
            button: MouseButton::Left,
            clicks: count,
        });
        self.send(InputEvent::MouseUp {
            position: at,
            button: MouseButton::Left,
            clicks: count,
        });
        self.send(InputEvent::ModifiersChanged(Modifiers::empty()));
    }

    /// Clicks visible row slot `slot` (0 is the top row).
    fn click_row(&mut self, slot: i32, modifiers: Modifiers, count: u8) {
        self.click_at(X + 30, Y + 24 + slot * 20 + 5, modifiers, count);
    }

    /// Clicks the middle of a header whose left edge is `left` pixels into the table.
    fn click_header(&mut self, left: i32) {
        self.click_at(X + left + 20, Y + 10, Modifiers::empty(), 1);
    }

    /// Drags a header edge: presses at `edge`, moves by `dx` pixels, and releases.
    fn drag_edge(&mut self, edge: i32, dx: i32) {
        let start = point(X + edge - 2, Y + 10);
        let end = point(start.x + dx, start.y);

        self.send(InputEvent::MouseMove { position: start });
        self.send(InputEvent::MouseDown {
            position: start,
            button: MouseButton::Left,
            clicks: 1,
        });
        self.send(InputEvent::MouseMove { position: end });
        self.send(InputEvent::MouseUp {
            position: end,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Presses a key with modifiers.
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
    }

    /// The table.
    fn table(&mut self) -> &mut TableView {
        self.engine
            .widgets()
            .get_as_mut::<TableView>(self.id)
            .unwrap()
    }

    /// The first column of each pooled row that is showing a model row.
    fn names(&mut self) -> Vec<String> {
        let rows = self.table().typed_parts().rows;

        rows.into_iter()
            .filter_map(|id| {
                let row = self.engine.widgets().get_as::<TableRow>(id)?;

                row.index()?;
                row.cell(0).map(str::to_string)
            })
            .collect()
    }

    /// The model's first column, top to bottom, for every row.
    fn model_names(&mut self) -> Vec<String> {
        let table = self.table();
        let model = table.model::<VecTable>().unwrap();

        (0..model.row_count()).map(|r| model.cell(r, 0)).collect()
    }
}

#[test]
fn only_the_visible_rows_exist_for_ten_thousand_rows() {
    let mut f = Fixture::files(10_000);
    let parts = f.table().typed_parts();

    assert_eq!(parts.rows.len(), 5);
    assert_eq!(f.table().row_count(), 10_000);
    assert_eq!(
        f.names(),
        ["File 000", "File 001", "File 002", "File 003", "File 004"]
    );
}

#[test]
fn a_row_holds_the_cells_of_every_column() {
    let mut f = Fixture::files(10);
    let id = f.table().typed_parts().rows[2];
    let row = f.engine.widgets().get_as::<TableRow>(id).unwrap();

    assert_eq!(row.cell(0), Some("File 002"));
    assert_eq!(row.cell(1), Some("74"));
    assert_eq!(row.cell(2), Some("2026-01-03"));
    assert_eq!(row.cell_count(), 3);
}

#[test]
fn columns_past_the_right_edge_fetch_no_cells() {
    // 150 + 80 = 230, so the third column starts past a 200-pixel-wide table.
    let model = VecTable::new([["a", "b", "c"]]);
    let mut f = Fixture::new(
        TableView::new(model)
            .at(X, Y)
            .size(200, 124)
            .column(TableColumn::new("A", 150))
            .column(TableColumn::new("B", 80))
            .column(TableColumn::new("C", 70)),
    );
    let id = f.table().typed_parts().rows[0];
    let row = f.engine.widgets().get_as::<TableRow>(id).unwrap();

    assert_eq!(row.cell_count(), 2);
    assert_eq!(row.cell(2), None);

    let headers = f.table().typed_parts().headers;

    assert!(!f.engine.widgets().get(headers[1]).unwrap().is_hidden());
    assert!(f.engine.widgets().get(headers[2]).unwrap().is_hidden());
}

#[test]
fn columns_keep_their_alignment() {
    let mut f = Fixture::files(3);
    let aligns: Vec<_> = f.table().columns().iter().map(|c| c.align).collect();

    assert_eq!(
        aligns,
        [TextJustify::Left, TextJustify::Right, TextJustify::Left]
    );
}

#[test]
fn a_header_click_sorts_ascending_then_descending() {
    let mut f = Fixture::files(5);

    // Sizes are 0, 37, 74, 10, 47: sort numerically by the Size column.
    f.click_header(150);

    assert_eq!(f.table().sorted_by(), Some((1, true)));
    assert_eq!(f.log, vec!["sort 1 true"]);
    assert_eq!(
        f.names(),
        ["File 000", "File 003", "File 001", "File 004", "File 002"]
    );

    f.log.clear();
    f.click_header(150);

    assert_eq!(f.table().sorted_by(), Some((1, false)));
    assert_eq!(f.log, vec!["sort 1 false"]);
    assert_eq!(
        f.names(),
        ["File 002", "File 004", "File 001", "File 003", "File 000"]
    );
}

#[test]
fn sorting_a_new_column_starts_ascending() {
    let mut f = Fixture::files(5);

    f.click_header(150);
    f.click_header(150);
    f.log.clear();
    f.click_header(0);

    assert_eq!(f.table().sorted_by(), Some((0, true)));
    assert_eq!(f.log, vec!["sort 0 true"]);
}

#[test]
fn the_sorted_header_shows_its_direction() {
    let mut f = Fixture::files(5);
    let headers = f.table().typed_parts().headers;

    assert_eq!(
        f.engine
            .widgets()
            .get_as::<HeaderCell>(headers[1])
            .unwrap()
            .sorted(),
        None
    );

    f.click_header(150);

    let sorted = |f: &mut Fixture, i: usize| {
        f.engine
            .widgets()
            .get_as::<HeaderCell>(headers[i])
            .unwrap()
            .sorted()
    };

    assert_eq!(sorted(&mut f, 1), Some(true));
    assert_eq!(sorted(&mut f, 0), None);

    f.click_header(150);

    assert_eq!(sorted(&mut f, 1), Some(false));
}

#[test]
fn text_sorts_without_regard_to_case() {
    let model = VecTable::new([["banana"], ["Apple"], ["cherry"]]);
    let mut f = Fixture::new(
        TableView::new(model)
            .at(X, Y)
            .size(300, 126)
            .column(TableColumn::new("Fruit", 150)),
    );

    f.click_header(0);

    assert_eq!(f.model_names(), ["Apple", "banana", "cherry"]);
}

#[test]
fn a_column_that_is_not_sortable_ignores_clicks() {
    let mut f = Fixture::files(5);

    f.click_header(230);

    assert_eq!(f.table().sorted_by(), None);
    assert!(f.log.is_empty());
}

#[test]
fn sorting_clears_the_selection_and_says_so() {
    let mut f = Fixture::files(5);

    f.click_row(1, Modifiers::empty(), 1);
    f.log.clear();
    f.click_header(0);

    assert!(f.table().selected_rows().is_empty());
    assert_eq!(f.log, vec!["selection", "sort 0 true"]);
}

#[test]
fn sorting_from_code_emits_nothing() {
    let mut f = Fixture::files(5);

    f.table().select(1);
    f.table().sort_by(1, false);
    f.frame();

    assert!(f.log.is_empty());
    assert_eq!(f.table().sorted_by(), Some((1, false)));
    assert!(f.table().selected_rows().is_empty());
}

#[test]
fn dragging_a_header_edge_resizes_the_column() {
    let mut f = Fixture::files(5);

    f.drag_edge(150, 30);

    assert_eq!(f.table().columns()[0].width, 180);
    assert_eq!(f.log, vec!["resize 0 180"]);
    // A resize is not a sort.
    assert_eq!(f.table().sorted_by(), None);

    // The columns after it moved with it, and the rows follow.
    let slots_right = f.table().typed_parts().headers[1];
    let x = f.engine.widgets().get(slots_right).unwrap().get_origin().x;

    // The columns start inside the one-pixel frame.
    assert_eq!(x, 181);
}

#[test]
fn a_column_never_gets_narrower_than_its_minimum() {
    let mut f = Fixture::files(5);

    f.drag_edge(150, -500);

    assert_eq!(f.table().columns()[0].width, 24);
    assert_eq!(f.log, vec!["resize 0 24"]);
}

#[test]
fn a_drag_that_changes_nothing_posts_nothing() {
    let mut f = Fixture::files(5);

    f.drag_edge(150, 0);

    assert!(f.log.is_empty());
}

#[test]
fn a_header_press_looks_the_same_as_the_sort_it_makes() {
    // The header is part of the table: clicking it never selects a row.
    let mut f = Fixture::files(5);

    f.click_header(0);

    assert!(f.table().selected_rows().is_empty());
}

#[test]
fn a_click_selects_a_row_and_a_double_click_activates() {
    let mut f = Fixture::files(20);

    f.click_row(2, Modifiers::empty(), 1);

    assert_eq!(f.table().selected_rows(), vec![2]);
    assert_eq!(f.log, vec!["selection"]);

    f.log.clear();
    f.click_row(3, Modifiers::empty(), 2);

    assert_eq!(f.log, vec!["selection", "activate"]);
}

#[test]
fn shift_and_ctrl_extend_and_toggle_in_multiple_mode() {
    let mut f = Fixture::files(20);

    f.table().set_selection_mode(SelectionMode::Multiple);
    f.click_row(1, Modifiers::empty(), 1);
    f.click_row(3, Modifiers::SHIFT, 1);

    assert_eq!(f.table().selected_rows(), vec![1, 2, 3]);

    f.click_row(2, Modifiers::CTRL, 1);

    assert_eq!(f.table().selected_rows(), vec![1, 3]);
}

#[test]
fn keys_move_the_cursor_and_return_activates() {
    let mut f = Fixture::files(20);

    f.click_row(0, Modifiers::empty(), 1);
    f.log.clear();
    f.key(Key::Down, Modifiers::empty());
    f.key(Key::Down, Modifiers::empty());

    assert_eq!(f.table().selected_rows(), vec![2]);

    f.key(Key::End, Modifiers::empty());

    assert_eq!(f.table().selected_rows(), vec![19]);
    assert_eq!(f.table().top_row(), 15);

    f.log.clear();
    f.key(Key::Return, Modifiers::empty());

    assert_eq!(f.log, vec!["activate"]);
}

#[test]
fn the_wheel_scrolls_and_recycles_the_same_widgets() {
    let mut f = Fixture::files(10_000);
    let before = f.table().typed_parts().rows;

    f.send(InputEvent::MouseMove {
        position: point(X + 30, Y + 50),
    });
    f.send(InputEvent::wheel(point(0, -10)));

    assert_eq!(f.table().top_row(), 30);
    assert_eq!(f.table().typed_parts().rows, before);
    assert_eq!(f.names()[0], "File 030");
    assert_eq!(f.log, vec!["top 30"]);
}

#[test]
fn the_model_reports_changes_and_the_table_follows() {
    let mut f = Fixture::files(10);

    f.table().select(4);
    f.frame();
    f.log.clear();
    f.table()
        .model_mut::<VecTable>()
        .unwrap()
        .insert(0, ["Inserted", "1", "2026-02-01"]);
    f.frame();

    assert_eq!(f.table().row_count(), 11);
    assert_eq!(f.table().selected_rows(), vec![5]);
    assert_eq!(f.names()[0], "Inserted");
    assert_eq!(f.log, vec!["selection"]);
}

#[test]
fn a_changed_cell_repaints() {
    let mut f = Fixture::files(3);

    f.table()
        .model_mut::<VecTable>()
        .unwrap()
        .set(1, 0, "Renamed");
    f.frame();

    assert_eq!(f.names()[1], "Renamed");
    assert!(f.log.is_empty());
}

#[test]
fn columns_can_be_added_and_removed() {
    let mut f = Fixture::files(3);
    let headers = f.table().typed_parts().headers;

    assert_eq!(headers.len(), 16);
    assert_eq!(f.table().columns().len(), 3);

    let removed = f.table().remove_column(0).unwrap();
    f.frame();

    assert_eq!(removed.title, "Name");
    assert_eq!(f.table().columns().len(), 2);
    assert!(f.engine.widgets().get(headers[2]).unwrap().is_hidden());
    assert_eq!(
        f.engine
            .widgets()
            .get_as::<HeaderCell>(headers[0])
            .unwrap()
            .text(),
        "Size"
    );

    // The two columns left take 150 pixels, so a new one starts inside the 300-pixel table.
    assert!(f.table().add_column(TableColumn::new("Owner", 60)));
    f.frame();
    assert_eq!(f.table().columns().len(), 3);
    assert_eq!(f.table().columns()[2].title, "Owner");
    assert!(!f.engine.widgets().get(headers[2]).unwrap().is_hidden());
    assert!(f.table().remove_column(9).is_none());
}

#[test]
fn removing_a_column_keeps_the_sort_pointing_at_the_right_one() {
    let mut f = Fixture::files(3);

    f.click_header(150);
    f.table().remove_column(0);

    assert_eq!(f.table().sorted_by(), Some((0, true)));

    f.table().remove_column(0);

    assert_eq!(f.table().sorted_by(), None);
}

#[test]
fn a_cell_painter_goes_with_its_column_when_one_is_removed() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    let mut f = Fixture::new(
        TableView::new(VecTable::new([["a", "b", "c", "d"]]))
            .at(X, Y)
            .size(300, 126)
            .column(TableColumn::new("A", 50))
            .column(TableColumn::new("B", 50))
            .column(TableColumn::new("C", 50))
            .column(TableColumn::new("D", 50))
            .cell_painter(2, move |_, _, text, _| {
                log.lock().unwrap().push(text.to_string());
            }),
    );

    // A column before the painted one: the painter moves down to column 1.  This model keeps
    // its columns, so column 1 still reads "b".
    seen.lock().unwrap().clear();
    f.table().remove_column(1);
    f.frame();

    assert_eq!(*seen.lock().unwrap(), ["b"]);

    // The painted column: its painter goes too, and does not take over the next one.
    seen.lock().unwrap().clear();
    f.table().remove_column(1);
    f.frame();

    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn add_column_fails_when_every_header_cell_is_used() {
    let model = VecTable::new([["a"]]);
    let mut f = Fixture::new(
        TableView::new(model)
            .at(X, Y)
            .size(300, 126)
            .max_columns(2)
            .column(TableColumn::new("A", 50))
            .column(TableColumn::new("B", 50)),
    );

    assert!(!f.table().add_column(TableColumn::new("C", 50)));
    assert_eq!(f.table().columns().len(), 2);
}

#[test]
fn header_cells_can_be_retrieved_and_restyled() {
    let mut f = Fixture::files(3);
    let headers = f.table().typed_parts().headers;
    let cell = f
        .engine
        .widgets()
        .get_as_mut::<HeaderCell>(headers[0])
        .unwrap();

    cell.set_color(Color::RGB(200, 220, 255));
    cell.set_text("Renamed");
    f.frame();

    let cell = f.engine.widgets().get_as::<HeaderCell>(headers[0]).unwrap();

    assert_eq!(cell.text(), "Renamed");
    assert_eq!(cell.get_color(), Color::RGB(200, 220, 255));

    // The table's own title wins when it changes.
    f.table().set_column_title(0, "Title");
    f.frame();

    let cell = f.engine.widgets().get_as::<HeaderCell>(headers[0]).unwrap();

    assert_eq!(cell.text(), "Title");
}

#[test]
fn setting_a_width_from_code_emits_nothing_and_respects_the_minimum() {
    let mut f = Fixture::files(3);

    f.table().set_column_width(1, 120);
    f.frame();

    assert_eq!(f.table().columns()[1].width, 120);

    f.table().set_column_width(1, 1);

    assert_eq!(f.table().columns()[1].width, 24);
    assert!(f.log.is_empty());
}

#[test]
fn the_scroll_bar_is_hidden_when_every_row_fits() {
    let mut f = Fixture::files(3);
    let scroll = f.table().typed_parts().scroll;

    assert!(f.engine.widgets().get(scroll).unwrap().is_hidden());

    let mut f = Fixture::files(30);
    let scroll = f.table().typed_parts().scroll;

    assert!(!f.engine.widgets().get(scroll).unwrap().is_hidden());
}

#[test]
fn row_and_header_heights_are_properties() {
    use pushrod::registry::PropertyValue;

    let mut f = Fixture::files(3);

    assert!(
        f.table()
            .set_property("header_height", &PropertyValue::Int(30))
            .unwrap()
    );
    assert_eq!(f.table().get_header_height(), 30);
    assert!(
        f.table()
            .set_property("row_height", &PropertyValue::Int(24))
            .unwrap()
    );
    assert_eq!(f.table().get_row_height(), 24);
    assert!(
        f.table()
            .set_property("row_height", &PropertyValue::Int(0))
            .is_err()
    );
}

#[test]
fn a_vec_table_changes_are_reported_once() {
    let mut model = VecTable::new([["a"], ["b"]]);

    model.push(["c"]);
    model.remove(0..1);
    model.set(0, 0, "x");

    assert_eq!(model.take_changes().len(), 3);
    assert!(model.take_changes().is_empty());
    assert_eq!(model.row_count(), 2);
    assert_eq!(model.cell(0, 0), "x");
    assert_eq!(model.cell(5, 5), "");
}

#[test]
fn a_vec_table_sorts_numbers_as_numbers() {
    let mut model = VecTable::new([["10"], ["9"], ["100"]]);

    model.sort(0, true);

    assert_eq!(
        (0..3).map(|r| model.cell(r, 0)).collect::<Vec<_>>(),
        ["9", "10", "100"]
    );

    model.sort(0, false);

    assert_eq!(model.cell(0, 0), "100");
}

/// Returns a part's rectangle as `(x, y, width, height)`.
fn part_rect(f: &mut Fixture, id: WidgetId) -> (i32, i32, u32, u32) {
    let part = f.engine.widgets().get(id).unwrap();
    let (origin, area) = (part.get_origin(), part.get_size());

    (origin.x, origin.y, area.w, area.h)
}

#[test]
fn the_header_and_rows_sit_inside_the_frame() {
    let mut f = Fixture::files(3);
    let parts = f.table().typed_parts();

    assert_eq!(part_rect(&mut f, parts.headers[0]), (1, 1, 150, 24));
    assert_eq!(part_rect(&mut f, parts.rows[0]), (1, 25, 298, 20));
    assert_eq!(part_rect(&mut f, parts.rows[1]), (1, 45, 298, 20));
}

#[test]
fn rows_end_at_the_scroll_bar_which_shares_the_frame() {
    let mut f = Fixture::files(30);
    let parts = f.table().typed_parts();

    assert_eq!(part_rect(&mut f, parts.rows[0]), (1, 25, 283, 20));
    assert_eq!(part_rect(&mut f, parts.scroll), (284, 0, 16, 126));
}

#[test]
fn only_whole_rows_inside_the_frame_are_visible() {
    let table = TableView::new(VecTable::new([["a"]]));

    assert_eq!(table.size(300, 125).visible_rows(), 4);

    let table = TableView::new(VecTable::new([["a"]]));

    assert_eq!(table.size(300, 126).visible_rows(), 5);
}

/// Returns the paint calls of one header cell.
fn header_calls(f: &mut Fixture, index: usize) -> Vec<PaintCall> {
    let id = f.table().typed_parts().headers[index];
    let mut p = RecordingPainter::default();

    f.engine.widgets().get(id).unwrap().paint(&mut p);
    p.calls
}

/// Returns the rows of the sort triangle in a header's paint calls, as `(x, y, width)`.
fn triangle_rows(calls: &[PaintCall]) -> Vec<(i32, i32, u32)> {
    calls
        .iter()
        .filter_map(|call| match call {
            PaintCall::FillRect(r, c) if r.h == 1 && *c == Color::BLACK => Some((r.x, r.y, r.w)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_header_is_white_with_black_divider_and_underline() {
    let mut f = Fixture::files(3);
    let calls = header_calls(&mut f, 0);

    assert_eq!(calls.first(), Some(&PaintCall::Fill(Color::WHITE)));
    assert!(calls.contains(&PaintCall::Line(
        point(149, 0),
        point(149, 23),
        Color::BLACK
    )));
    assert!(calls.contains(&PaintCall::Line(point(0, 23), point(149, 23), Color::BLACK)));
    // The title starts 5 pixels into the cell, 6 from the frame.
    assert!(calls.iter().any(|call| matches!(
        call,
        PaintCall::Text(Rect { x, .. }, title, _) if title == "Name" && *x >= 5
    )));
    assert!(triangle_rows(&calls).is_empty());
}

#[test]
fn the_sort_triangle_is_8_by_8_at_the_right_of_the_header() {
    let mut f = Fixture::files(3);

    // The 80-pixel Size column: its divider is column 79, and 8 pixels separate the two.
    f.click_header(150);
    let up = triangle_rows(&header_calls(&mut f, 1));

    assert_eq!(
        up,
        vec![
            (63, 15, 8),
            (63, 14, 8),
            (64, 13, 6),
            (64, 12, 6),
            (65, 11, 4),
            (65, 10, 4),
            (66, 9, 2),
            (66, 8, 2),
        ]
    );

    f.click_header(150);
    let down = triangle_rows(&header_calls(&mut f, 1));

    assert_eq!(down.first(), Some(&(63, 8, 8)));
    assert_eq!(down.last(), Some(&(66, 15, 2)));
}

#[test]
fn the_scroll_bar_runs_beside_the_header() {
    let mut f = Fixture::files(30);
    let parts = f.table().typed_parts();
    let header = part_rect(&mut f, parts.headers[2]);

    assert_eq!(part_rect(&mut f, parts.scroll).1, 0);
    // The last header is cut short where the bar begins.
    assert_eq!(header.0 + header.2 as i32, 284);
}

#[test]
fn trackpad_fractions_and_a_dragged_finger_scroll_the_rows() {
    use pushrod::input::gestures::KineticSettings;
    use pushrod::input::{TouchDevice, TouchPhase};

    let mut f = Fixture::files(100);

    f.table().set_kinetic(KineticSettings::disabled());
    f.send(InputEvent::MouseMove {
        position: point(X + 30, Y + 50),
    });

    // Half a notch is a row and a half: one row now, the half waits.
    f.send(InputEvent::precise_wheel(pushrod::geometry::vector(
        0.0, -0.5,
    )));
    assert_eq!(f.table().top_row(), 1);
    f.send(InputEvent::precise_wheel(pushrod::geometry::vector(
        0.0, -0.5,
    )));
    assert_eq!(f.table().top_row(), 3);

    // A finger dragged up two rows scrolls two rows, and selects nothing.
    let row = f.table().get_row_height() as i32;
    let touch = |phase, y| InputEvent::Touch {
        finger: 1,
        phase,
        position: point(X + 30, y),
        device: TouchDevice::Direct,
    };

    f.send(touch(TouchPhase::Down, Y + 100));
    f.send(touch(TouchPhase::Moved, Y + 100 - row));
    f.send(touch(TouchPhase::Moved, Y + 100 - 2 * row));
    f.send(touch(TouchPhase::Up, Y + 100 - 2 * row));

    assert_eq!(f.table().top_row(), 5);
    assert!(f.table().selected_rows().is_empty());
}

#[test]
fn in_outline_mode_a_column_edge_moves_an_outline_and_resizes_once() {
    let mut f = Fixture::files(5);
    let start = point(X + 150 - 2, Y + 10);

    f.engine.set_drawing_mode(DrawingMode::Outline);
    f.send(InputEvent::MouseMove { position: start });
    f.send(InputEvent::MouseDown {
        position: start,
        button: MouseButton::Left,
        clicks: 1,
    });
    f.send(InputEvent::MouseMove {
        position: point(start.x + 30, start.y),
    });

    // The column waits for the release; a dotted outline shows its new width.
    assert_eq!(f.table().columns()[0].width, 150);
    assert_eq!(
        f.engine.widgets().drag_outline(),
        Some(Rect::new(X + 1, Y + 1, 180, 124))
    );

    f.send(InputEvent::MouseUp {
        position: point(start.x + 30, start.y),
        button: MouseButton::Left,
        clicks: 1,
    });

    assert_eq!(f.table().columns()[0].width, 180);
    assert_eq!(f.engine.widgets().drag_outline(), None);
    assert_eq!(f.log, vec!["resize 0 180"]);
}

#[test]
fn in_outline_mode_the_outline_respects_the_minimum() {
    let mut f = Fixture::files(5);

    f.engine.set_drawing_mode(DrawingMode::Outline);
    f.drag_edge(150, -500);

    assert_eq!(f.table().columns()[0].width, 24);
    assert_eq!(f.log, vec!["resize 0 24"]);
}
