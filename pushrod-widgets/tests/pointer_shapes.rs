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

//! Tests for the standard widgets' pointer shapes: the split view's dividers, the text field's
//! text and accessories, the table view's header edges, disabled widgets, and drag feedback.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::dnd::{DragPayload, DragSource, DropTarget};
use pushrod::engine::Engine;
use pushrod::event::EngineEvent;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::paint::TextJustify;
use pushrod::pointer::PointerShape;
use pushrod::widget::WidgetId;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::split_view::sizing::Pane;
use pushrod_widgets::split_view::{SplitDirection, SplitView};
use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};
use pushrod_widgets::text_field::TextField;

/// A window with a headless backend, logging every `PointerShapeChanged`.
struct Window {
    engine: Engine<Vec<PointerShape>>,
    backend: HeadlessBackend,
    log: Vec<PointerShape>,
}

impl Window {
    fn new() -> Self {
        let mut engine: Engine<Vec<PointerShape>> = Engine::new(size(500, 300), 60);

        engine.on_engine_event(|log, _ui, event| {
            if let EngineEvent::PointerShapeChanged { shape } = event {
                log.push(*shape);
            }
        });

        Self {
            engine,
            backend: HeadlessBackend::new(size(500, 300)),
            log: Vec::new(),
        }
    }

    /// Lays out and paints, so composites have placed their parts.
    fn frame(&mut self) {
        for _ in 0..2 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.run_idle(&mut self.log);
        }
    }

    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    fn move_to(&mut self, at: Point) -> PointerShape {
        self.send(InputEvent::MouseMove { position: at });
        self.engine.widgets().pointer_shape()
    }

    fn press(&mut self, at: Point) {
        self.send(InputEvent::MouseDown {
            position: at,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    fn release(&mut self, at: Point) {
        self.send(InputEvent::MouseUp {
            position: at,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// The window position of the middle of a widget.
    fn center(&mut self, id: WidgetId) -> Point {
        let origin = self.engine.widgets().absolute_origin(id);
        let area = self.engine.widgets().get(id).unwrap().get_size();

        point(origin.x + area.w as i32 / 2, origin.y + area.h as i32 / 2)
    }
}

#[test]
fn a_split_view_shows_column_resize_only_over_its_divider_and_keeps_it_while_dragging() {
    let mut w = Window::new();
    let split = w.engine.add_widget(
        SplitView::new(SplitDirection::Horizontal)
            .pane(Pane::new(140).min(40))
            .pane(Pane::new(140).min(40))
            .at(10, 10)
            .size(302, 142),
    );

    w.frame();

    let divider = w
        .engine
        .widgets()
        .get_as::<SplitView>(split)
        .unwrap()
        .dividers()[0];
    let on_divider = w.center(divider);

    assert_eq!(w.move_to(point(40, 60)), PointerShape::Arrow);
    assert_eq!(w.move_to(on_divider), PointerShape::ColumnResize);
    assert_eq!(w.move_to(point(250, 60)), PointerShape::Arrow);

    // Pressed on the divider, the shape stays even outside it, until the release.
    w.move_to(on_divider);
    w.press(on_divider);
    assert_eq!(
        w.move_to(point(on_divider.x + 30, 200)),
        PointerShape::ColumnResize
    );
    w.release(point(on_divider.x + 30, 200));
    assert_eq!(w.engine.widgets().pointer_shape(), PointerShape::Arrow);

    assert_eq!(
        w.log,
        [
            PointerShape::ColumnResize,
            PointerShape::Arrow,
            PointerShape::ColumnResize,
            PointerShape::Arrow
        ]
    );
}

#[test]
fn a_stacked_split_view_shows_row_resize() {
    let mut w = Window::new();
    let split = w.engine.add_widget(
        SplitView::new(SplitDirection::Vertical)
            .pane(Pane::new(60).min(20))
            .pane(Pane::new(60).min(20))
            .at(10, 10)
            .size(200, 130),
    );

    w.frame();

    let divider = w
        .engine
        .widgets()
        .get_as::<SplitView>(split)
        .unwrap()
        .dividers()[0];
    let on_divider = w.center(divider);

    assert_eq!(w.move_to(on_divider), PointerShape::RowResize);
}

#[test]
fn a_text_field_shows_an_i_beam_over_its_text_and_an_arrow_over_its_clear_button() {
    let mut w = Window::new();
    let field = w.engine.add_widget(
        TextField::search()
            .with_text("Jane Doe")
            .at(20, 20)
            .size(220, 30),
    );

    w.frame();

    assert_eq!(w.move_to(point(60, 35)), PointerShape::Text);
    // The clear button sits at the right edge, inside the edit area.
    assert_eq!(w.move_to(point(20 + 220 - 12, 35)), PointerShape::Arrow);

    // With no text there is no clear button: the whole edit area is text.
    w.engine
        .widgets()
        .get_as_mut::<TextField>(field)
        .unwrap()
        .set_text("");
    w.frame();
    assert_eq!(w.move_to(point(20 + 220 - 11, 35)), PointerShape::Text);
}

#[test]
fn a_disabled_text_field_shows_the_arrow() {
    let mut w = Window::new();
    let field = w
        .engine
        .add_widget(TextField::new().at(20, 20).size(220, 30));

    w.engine
        .widgets()
        .get_mut(field)
        .unwrap()
        .set_enabled(false);
    w.frame();

    assert_eq!(w.move_to(point(60, 35)), PointerShape::Arrow);
}

#[test]
fn a_table_shows_column_resize_at_header_edges_only() {
    let mut w = Window::new();
    let model = VecTable::new((0..5).map(|n| [format!("file-{n}.txt"), format!("{n}")]));

    w.engine.add_widget(
        TableView::new(model)
            .at(10, 10)
            .size(300, 126)
            .column(TableColumn::new("Name", 150))
            .column(TableColumn::new("Size", 80).align(TextJustify::Right)),
    );
    w.frame();

    // The first header's right edge is 150 pixels into the table, past the one-pixel frame.
    assert_eq!(
        w.move_to(point(10 + 1 + 148, 20)),
        PointerShape::ColumnResize
    );
    assert_eq!(w.move_to(point(10 + 1 + 60, 20)), PointerShape::Arrow);
    // Below the header the rows show the arrow, even under the column edge.
    assert_eq!(w.move_to(point(10 + 1 + 148, 60)), PointerShape::Arrow);
}

#[derive(Debug)]
struct Row;

#[test]
fn dragging_shows_copy_or_move_over_accepting_targets_and_no_drop_elsewhere() {
    for (moves, accepted) in [(false, PointerShape::Copy), (true, PointerShape::Move)] {
        let mut w = Window::new();
        let from = w.engine.add_widget(Panel::new().at(0, 0).size(100, 100));
        let trash = w.engine.add_widget(Panel::new().at(150, 0).size(100, 100));
        let read_only = w.engine.add_widget(Panel::new().at(300, 0).size(100, 100));

        w.engine
            .set_drag_source(from, DragSource::new(|| DragPayload::new(Row)).moves(moves));
        w.engine
            .set_drop_target(trash, DropTarget::new().accepts::<Row>());
        w.engine
            .set_drop_target(read_only, DropTarget::new().accepts::<String>());
        w.frame();

        w.move_to(point(50, 50));
        w.press(point(50, 50));
        assert_eq!(w.move_to(point(70, 50)), PointerShape::NoDrop);
        assert_eq!(w.move_to(point(200, 50)), accepted);
        assert_eq!(w.move_to(point(350, 50)), PointerShape::NoDrop);
        w.release(point(350, 50));
        assert_eq!(w.engine.widgets().pointer_shape(), PointerShape::Arrow);
    }
}
