// Sparkline Tests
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

//! Checks what a sparkline draws, on its own and in a table's cells, what it tells a screen
//! reader, and its properties.

use std::time::Instant;

use pushrod::accessibility::Role;
use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::registry::PropertyValue;
use pushrod::widget::Widget;
use pushrod_extra_widgets::sparkline::Sparkline;
use pushrod_widgets::table_view::{TableColumn, TableRow, TableView, VecTable};

/// The color of the reference line.
const MID: Color = Color::RGBA(150, 150, 150, 255);

/// The mockup's orders.
const ORDERS: [f64; 8] = [3.0, 5.0, 4.0, 6.0, 8.0, 7.0, 9.0, 12.0];

/// Returns what a widget draws.
fn painted(widget: &dyn Widget) -> Vec<PaintCall> {
    let mut painter = RecordingPainter::default();

    widget.paint(&mut painter);
    painter.calls
}

/// Returns the black lines drawn, as their ends.
fn lines(calls: &[PaintCall]) -> Vec<(Point, Point)> {
    calls
        .iter()
        .filter_map(|call| match call {
            PaintCall::Line(from, to, c) if *c == Color::BLACK => Some((*from, *to)),
            _ => None,
        })
        .collect()
}

/// Returns the rectangles filled in one color.
fn fills(calls: &[PaintCall], color: Color) -> Vec<Rect> {
    calls
        .iter()
        .filter_map(|call| match call {
            PaintCall::FillRect(area, c) if *c == color => Some(*area),
            _ => None,
        })
        .collect()
}

/// Returns the outlined rectangles.
fn outlines(calls: &[PaintCall]) -> Vec<Rect> {
    calls
        .iter()
        .filter_map(|call| match call {
            PaintCall::Rect(area, _) => Some(*area),
            _ => None,
        })
        .collect()
}

#[test]
fn the_line_follows_the_mockup_and_marks_the_last_point() {
    let calls = painted(&Sparkline::new(ORDERS).range(0.0, 12.0));
    let lines = lines(&calls);

    // Eight points 24 apart; 12 is at the top, and 3 a quarter of the way up.
    assert_eq!(lines.len(), 7);
    assert_eq!(lines[0].0, point(3, 19));
    assert_eq!(lines[6].1, point(171, 3));
    assert_eq!(
        fills(&calls, Color::BLACK),
        vec![Rect::new(170, 1, 2, 4), Rect::new(169, 2, 4, 2)]
    );
    assert!(outlines(&calls).is_empty());
}

#[test]
fn a_scale_fits_the_values_unless_a_range_is_set() {
    let lines = lines(&painted(&Sparkline::new([5.0, 7.0])));

    assert_eq!(lines, vec![(point(3, 25), point(171, 3))]);
}

#[test]
fn min_and_max_are_boxed_and_the_reference_is_dashed() {
    let calls = painted(
        &Sparkline::new([4.0, 1.0, 9.0, 5.0])
            .min_max(true)
            .reference(5.0),
    );

    assert_eq!(
        outlines(&calls),
        vec![Rect::new(56, 22, 7, 7), Rect::new(112, 0, 7, 7)]
    );

    let dashes = fills(&calls, MID);

    assert_eq!(dashes.len(), 43);
    assert_eq!(dashes[0], Rect::new(3, 14, 2, 1));
}

#[test]
fn bars_stand_on_zero() {
    let calls = painted(&Sparkline::new([4.0, -4.0]).bars(true));

    assert!(lines(&calls).is_empty());

    let bars = fills(&calls, Color::BLACK);

    // Up from the middle, then down from it; then the dot's two rectangles.
    assert_eq!(bars[0], Rect::new(3, 3, 82, 12));
    assert_eq!(bars[1], Rect::new(87, 14, 82, 12));
    assert_eq!(bars.len(), 4);
}

#[test]
fn odd_values_and_sizes_are_safe() {
    let sparkline = Sparkline::new([f64::NAN, 1.0, f64::INFINITY]).range(f64::NAN, 1.0);

    assert_eq!(sparkline.get_values(), [1.0]);
    assert_eq!(sparkline.get_range(), None);

    for bars in [false, true] {
        for values in [
            vec![],
            vec![2.0],
            vec![2.0, 2.0],
            vec![f64::MIN, f64::MAX],
            vec![1.0; 1000],
        ] {
            for (width, height) in [(0, 0), (7, 7), (8, 8), (175, 29)] {
                let calls = painted(
                    &Sparkline::new(values.clone())
                        .bars(bars)
                        .min_max(true)
                        .size(width, height),
                );

                assert!(!calls.is_empty());
            }
        }
    }
}

#[test]
fn a_screen_reader_hears_the_first_last_smallest_and_largest() {
    let info = Sparkline::new([4.0, 1.0, 9.5, 5.0]).accessibility();

    assert_eq!(info.role, Role::Image);
    assert_eq!(info.description, "first 4, last 5, minimum 1, maximum 9.5");
    assert_eq!(Sparkline::new([]).accessibility().description, "no values");
}

#[test]
fn properties_read_and_set_the_sparkline() {
    let mut sparkline = Sparkline::new([]);
    let names = |s: &Sparkline| -> Vec<String> {
        s.properties().iter().map(|p| p.name.to_string()).collect()
    };

    assert!(!names(&sparkline).contains(&"reference".to_string()));

    for (name, value) in [
        ("values", PropertyValue::Text("1, 2, 3".into())),
        ("bars", PropertyValue::Bool(true)),
        ("min_max", PropertyValue::Bool(true)),
        ("reference", PropertyValue::Float(2.0)),
        ("range", PropertyValue::Text("0, 4".into())),
    ] {
        assert!(sparkline.set_property(name, &value).unwrap(), "{name}");
        assert!(!sparkline.set_property(name, &value).unwrap(), "{name}");
    }

    assert!(names(&sparkline).contains(&"reference".to_string()));
    assert!(
        sparkline
            .set_property("range", &PropertyValue::Text(String::new()))
            .unwrap()
    );
    assert_eq!(sparkline.get_range(), None);
}

#[test]
fn a_table_column_draws_its_cells_as_sparklines() {
    let mut engine: Engine<()> = Engine::new(size(420, 200), 30);
    let id = engine.add_widget(
        TableView::new(VecTable::new([["Orders", "3, 5, x, 12"]]))
            .size(400, 150)
            .row_height(38)
            .column(TableColumn::new("Name", 100))
            .column(TableColumn::new("Trend", 183).sortable(false))
            .cell_painter(1, Sparkline::new([]).range(0.0, 12.0).cell_painter()),
    );

    engine
        .widgets()
        .draw_loop(&mut HeadlessBackend::new(size(420, 200)));
    engine.advance(Instant::now(), &mut ());

    let rows = engine
        .widgets()
        .get_as::<TableView>(id)
        .unwrap()
        .typed_parts()
        .rows;
    let row = rows[0];
    let calls = painted(engine.widgets().get_as::<TableRow>(row).unwrap());
    let drawn = lines(&calls);

    // The entry that is not a number is left out, and the line is centered in the row.
    assert_eq!(drawn.len(), 2);
    assert_eq!(drawn[0].0.y, 4 + 19);
    assert_eq!(drawn[1].1.y, 4 + 3);
    assert!(!calls.iter().any(|call| matches!(
        call,
        PaintCall::Text(_, text, _) if text.contains("12")
    )));
    assert!(
        calls
            .iter()
            .any(|call| matches!(call, PaintCall::Clip(Some(_))))
    );
}
