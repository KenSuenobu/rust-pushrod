// Pushrod Widgets
// Empty-state placeholder tests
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

//! Tests for the placeholder a list or table shows while it has no rows.

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::list_view::{ListView, VecModel};
use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};
use pushrod_widgets::text::Text;

fn painted(widget: &dyn Widget) -> Vec<PaintCall> {
    let mut p = RecordingPainter::default();
    widget.paint(&mut p);
    p.calls
}

fn texts(calls: &[PaintCall]) -> Vec<String> {
    calls
        .iter()
        .filter_map(|c| match c {
            PaintCall::Text(_, t, _) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

/// The placeholder part of a view, and whether it is shown.
fn placeholder(engine: &mut Engine<()>, id: WidgetId) -> (WidgetId, bool) {
    let part = engine
        .widgets()
        .get(id)
        .unwrap()
        .as_composite()
        .unwrap()
        .part_list()
        .get("placeholder")
        .unwrap();
    let hidden = engine.widgets().get(part).unwrap().is_hidden();

    (part, !hidden)
}

fn empty_table() -> TableView {
    TableView::new(VecTable::new(Vec::<[&str; 1]>::new()))
        .column(TableColumn::new("Name", 150))
        .at(10, 10)
        .size(240, 120)
}

#[test]
fn a_list_shows_its_placeholder_only_while_it_has_no_rows() {
    let mut engine: Engine<()> = Engine::new(size(400, 400), 60);
    let id = engine.add_widget(
        ListView::new(VecModel::new(Vec::<String>::new()))
            .at(10, 10)
            .size(200, 102)
            .placeholder("No files yet"),
    );
    let mut backend = HeadlessBackend::new(size(400, 400));

    engine.widgets().draw_loop(&mut backend);

    let (part, shown) = placeholder(&mut engine, id);

    assert!(shown);
    assert!(
        texts(&painted(engine.widgets().get(part).unwrap())).contains(&"No files yet".to_string())
    );

    engine
        .widgets()
        .get_as_mut::<ListView>(id)
        .unwrap()
        .model_mut::<VecModel>()
        .unwrap()
        .push("Report.txt");
    engine.widgets().draw_loop(&mut backend);
    assert!(!placeholder(&mut engine, id).1);

    engine
        .widgets()
        .get_as_mut::<ListView>(id)
        .unwrap()
        .model_mut::<VecModel>()
        .unwrap()
        .remove(0..1);
    engine.widgets().draw_loop(&mut backend);
    assert!(placeholder(&mut engine, id).1);
}

#[test]
fn a_list_without_placeholder_text_stays_blank() {
    let mut engine: Engine<()> = Engine::new(size(400, 400), 60);
    let id = engine.add_widget(
        ListView::new(VecModel::new(Vec::<String>::new()))
            .at(10, 10)
            .size(200, 102),
    );
    let mut backend = HeadlessBackend::new(size(400, 400));

    engine.widgets().draw_loop(&mut backend);
    assert!(!placeholder(&mut engine, id).1);
}

#[test]
fn the_placeholder_is_gray_and_changes_through_the_property() {
    let mut engine: Engine<()> = Engine::new(size(400, 400), 60);
    let id = engine.add_widget(
        ListView::new(VecModel::new(Vec::<String>::new()))
            .at(10, 10)
            .size(200, 102),
    );
    let mut backend = HeadlessBackend::new(size(400, 400));

    engine.widgets().draw_loop(&mut backend);

    let changed = engine
        .widgets()
        .get_as_mut::<ListView>(id)
        .unwrap()
        .set_property("placeholder", &PropertyValue::Text("No matches".into()))
        .unwrap();

    assert!(changed);
    engine.widgets().draw_loop(&mut backend);

    let list = engine.widgets().get_as::<ListView>(id).unwrap();

    assert_eq!(list.get_placeholder(), Some("No matches"));

    let (part, shown) = placeholder(&mut engine, id);

    assert!(shown);

    let calls = painted(engine.widgets().get(part).unwrap());

    assert!(calls.iter().any(|c| matches!(
        c, PaintCall::Text(_, t, ink) if t == "No matches" && *ink == Color::GRAY
    )));
}

#[test]
fn a_custom_placeholder_widget_replaces_the_text() {
    let mut engine: Engine<()> = Engine::new(size(400, 400), 60);
    let id = engine.add_widget(
        ListView::new(VecModel::new(Vec::<String>::new()))
            .at(10, 10)
            .size(200, 102)
            .placeholder_widget(Text::new("Nothing here")),
    );
    let mut backend = HeadlessBackend::new(size(400, 400));

    engine.widgets().draw_loop(&mut backend);

    let (part, shown) = placeholder(&mut engine, id);

    assert!(shown);
    assert!(engine.widgets().get_as::<Text>(part).is_some());
}

#[test]
fn a_table_keeps_its_headers_and_shows_the_placeholder_below_them() {
    let mut engine: Engine<()> = Engine::new(size(400, 400), 60);
    let id = engine.add_widget(empty_table().placeholder("No matches"));
    let mut backend = HeadlessBackend::new(size(400, 400));

    engine.widgets().draw_loop(&mut backend);

    let (part, shown) = placeholder(&mut engine, id);

    assert!(shown);
    assert!(
        texts(&painted(engine.widgets().get(part).unwrap())).contains(&"No matches".to_string())
    );

    let table = engine.widgets().get_as::<TableView>(id).unwrap();
    let header = table.typed_parts().headers[0];

    assert!(!engine.widgets().get(header).unwrap().is_hidden());
    assert!(
        engine.widgets().get(part).unwrap().get_origin().y
            >= engine.widgets().get(header).unwrap().get_size().h as i32
    );
}

#[test]
fn a_table_with_rows_hides_the_placeholder() {
    let mut engine: Engine<()> = Engine::new(size(400, 400), 60);
    let id = engine.add_widget(
        TableView::new(VecTable::new([["Report.txt"]]))
            .column(TableColumn::new("Name", 150))
            .at(10, 10)
            .size(240, 120)
            .placeholder("No matches"),
    );
    let mut backend = HeadlessBackend::new(size(400, 400));

    engine.widgets().draw_loop(&mut backend);
    assert!(!placeholder(&mut engine, id).1);
}
