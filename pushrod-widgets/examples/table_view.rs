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

//! A table of 10,000 fictional files, driven headlessly: it clicks a row, sorts by a header,
//! drags a column edge, scrolls, and prints what the table does.  Run it with
//! `cargo run -p pushrod-widgets --example table_view`.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::paint::TextJustify;
use pushrod_widgets::table_view::{
    ColumnResized, SortChanged, TableColumn, TableModel, TableView, VecTable,
};

/// What the table told the application.
#[derive(Default)]
struct Log(Vec<String>);

/// Presses and releases the left button at a position.
fn click(engine: &mut Engine<Log>, log: &mut Log, x: i32, y: i32) {
    for event in [
        InputEvent::MouseDown {
            position: point(x, y),
            button: MouseButton::Left,
            clicks: 1,
        },
        InputEvent::MouseUp {
            position: point(x, y),
            button: MouseButton::Left,
            clicks: 1,
        },
    ] {
        engine.dispatch(event, log);
    }
}

fn main() {
    let mut engine: Engine<Log> = Engine::new(size(400, 200), 30);
    let mut backend = HeadlessBackend::new(size(400, 200));
    let mut log = Log::default();
    let model = VecTable::new((0..10_000).map(|n| {
        [
            format!("File {n:05}"),
            format!("{}", (n * 37) % 1000),
            format!("2026-01-{:02}", n % 28 + 1),
        ]
    }));
    let table = engine.add_widget(
        TableView::new(model)
            .at(10, 10)
            .size(300, 124)
            .column(TableColumn::new("Name", 130))
            .column(TableColumn::new("Size", 80).align(TextJustify::Right))
            .column(TableColumn::new("Modified", 90).sortable(false)),
    );

    engine.on_selection_change(table, |log, _| log.0.push("selection changed".into()));
    engine.on_custom::<SortChanged, _>(|log, _, _, e| {
        log.0.push(format!(
            "sorted by column {} ({})",
            e.column,
            if e.ascending {
                "ascending"
            } else {
                "descending"
            }
        ))
    });
    engine.on_custom::<ColumnResized, _>(|log, _, _, e| {
        log.0.push(format!(
            "column {} is now {} pixels wide",
            e.column, e.width
        ))
    });

    let mut frame = |engine: &mut Engine<Log>, log: &mut Log| {
        engine.widgets().draw_loop(&mut backend);
        engine.run_idle(log);
    };

    frame(&mut engine, &mut log);

    let parts = engine
        .widgets()
        .get_as::<TableView>(table)
        .map(TableView::typed_parts);

    println!(
        "10,000 rows, {} row widgets, {} header cells",
        parts.as_ref().map_or(0, |p| p.rows.len()),
        parts.as_ref().map_or(0, |p| p.headers.len()),
    );

    // Click the second row, then the "Size" header twice: ascending, then descending.
    click(&mut engine, &mut log, 40, 10 + 22 + 25);
    frame(&mut engine, &mut log);
    click(&mut engine, &mut log, 10 + 150, 20);
    frame(&mut engine, &mut log);
    click(&mut engine, &mut log, 10 + 150, 20);
    frame(&mut engine, &mut log);

    // Drag the right edge of the "Name" header 20 pixels to the right.
    for event in [
        InputEvent::MouseDown {
            position: point(10 + 128, 20),
            button: MouseButton::Left,
            clicks: 1,
        },
        InputEvent::MouseMove {
            position: point(10 + 148, 20),
        },
        InputEvent::MouseUp {
            position: point(10 + 148, 20),
            button: MouseButton::Left,
            clicks: 1,
        },
    ] {
        engine.dispatch(event, &mut log);
    }

    frame(&mut engine, &mut log);

    if let Some(t) = engine.widgets().get_as::<TableView>(table) {
        println!("sorted by {:?}", t.sorted_by());
        println!(
            "column widths {:?}",
            t.columns().iter().map(|c| c.width).collect::<Vec<_>>()
        );
        println!(
            "first row now: {:?}",
            t.model::<VecTable>().map(|m| m.cell(0, 0))
        );
    }

    println!("events:");

    for line in &log.0 {
        println!("  {line}");
    }
}
