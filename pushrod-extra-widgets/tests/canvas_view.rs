// Canvas View Tests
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

//! Tests that drive a canvas view through a headless engine, frame by frame, the way
//! `Engine::run` does: input is dispatched, the frame is drawn (which arranges the parts), and
//! the queued events reach the callbacks.

use std::time::{Duration, Instant};

use pushrod::backend::headless::{HeadlessBackend, PaintCall};
use pushrod::drawing_mode::DrawingMode;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, Rect, point, rect, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::canvas_view::{
    CanvasGrid, CanvasItem, CanvasView, CanvasViewCallbacks, ConnectorStyle, GRID_DOT, HANDLE_SIZE,
    INK,
};
use pushrod_widgets::button::Button;
use pushrod_widgets::container::{Container, ScrollBars};

/// The window position of the viewport's upper left-hand corner: the canvas is at (10, 10) and
/// has a one-pixel border.
const VIEW: i32 = 11;

/// The mockup's items, in ID order.
const LOAD: usize = 0;
const FILTER: usize = 1;
const SORT: usize = 2;
const SAVE: usize = 3;

/// What the callbacks saw.
#[derive(Debug, Default)]
struct Log {
    /// One entry per event: `"selection"`, `"moved <dx>,<dy>"`, `"view <zoom> <x>,<y>"`, or
    /// `"clicked"` (a button item was operated, which must never happen).
    events: Vec<String>,
}

/// A 480 by 360 window with a canvas at (10, 10): a 400 by 300 viewport onto 800 by 600 of
/// content, holding the mockup's graph.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    canvas: WidgetId,
}

impl Fixture {
    /// Builds the window around the mockup's graph: Load, Filter, Sort, and Save on a dotted
    /// grid, joined by right-angled connectors.
    ///
    /// # Arguments
    ///
    /// * `setup` - Changes the canvas before it is added to the window.
    fn with(setup: impl FnOnce(&mut CanvasView)) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(480, 360), 30);
        let mut canvas = CanvasView::new(size(800, 600))
            .grid(CanvasGrid::Dots { spacing: 20 })
            .at(10, 10)
            .size(402, 302);

        for (name, x, y) in [
            ("Load", 20, 20),
            ("Filter", 150, 20),
            ("Sort", 150, 90),
            ("Save", 290, 56),
        ] {
            canvas.add_item(rect(x, y, 84, 34), CanvasItem::labeled(name));
        }

        for (from, to) in [(LOAD, FILTER), (LOAD, SORT), (FILTER, SAVE), (SORT, SAVE)] {
            canvas.add_connector(from, to, ConnectorStyle::RightAngle);
        }

        setup(&mut canvas);

        let canvas = engine.add_widget(canvas);

        engine.on_selection_change(canvas, |log: &mut Log, _ui| {
            log.events.push("selection".into());
        });
        engine.on_items_move(canvas, |log: &mut Log, _ui, _id, delta| {
            log.events.push(format!("moved {},{}", delta.x, delta.y));
        });
        engine.on_view_change(canvas, |log: &mut Log, _ui, _id, zoom, offset| {
            log.events
                .push(format!("view {zoom} {},{}", offset.x, offset.y));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(480, 360)),
            log: Log::default(),
            canvas,
        };

        fixture.frame();
        fixture
    }

    /// Builds the window around the mockup's graph, unchanged.
    fn new() -> Self {
        Self::with(|_| {})
    }

    /// Draws a frame and delivers what it queued, as one turn of `Engine::run`.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(Instant::now(), &mut self.log);
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    /// Draws a frame some time from now, as one turn of `Engine::run` with no input: the
    /// widgets that asked for animation are ticked with the time that passed.
    ///
    /// # Arguments
    ///
    /// * `after` - How far past the present the frame's clock is.
    fn frame_after(&mut self, after: Duration) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(Instant::now() + after, &mut self.log);
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    /// Sends one input event, then runs a frame.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Moves the pointer to a point of the viewport.
    fn move_to(&mut self, (x, y): (i32, i32)) {
        self.send(InputEvent::MouseMove {
            position: point(VIEW + x, VIEW + y),
        });
    }

    /// Presses a button at a point of the viewport.
    fn press_with(&mut self, button: MouseButton, at: (i32, i32)) {
        self.move_to(at);
        self.send(InputEvent::MouseDown {
            position: point(VIEW + at.0, VIEW + at.1),
            button,
            clicks: 1,
        });
    }

    /// Releases a button at a point of the viewport.
    fn release_with(&mut self, button: MouseButton, (x, y): (i32, i32)) {
        self.send(InputEvent::MouseUp {
            position: point(VIEW + x, VIEW + y),
            button,
            clicks: 1,
        });
    }

    /// Presses the left button at a point of the viewport.
    fn press(&mut self, at: (i32, i32)) {
        self.press_with(MouseButton::Left, at);
    }

    /// Releases the left button at a point of the viewport.
    fn release(&mut self, at: (i32, i32)) {
        self.release_with(MouseButton::Left, at);
    }

    /// Clicks a point of the viewport.
    fn click(&mut self, at: (i32, i32)) {
        self.press(at);
        self.release(at);
    }

    /// Presses the left button, moves the pointer, and releases it.
    fn drag(&mut self, from: (i32, i32), to: (i32, i32)) {
        self.press(from);
        self.move_to(to);
        self.release(to);
    }

    /// Holds or lets go of the modifier keys.
    fn hold(&mut self, modifiers: Modifiers) {
        self.send(InputEvent::ModifiersChanged(modifiers));
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
    }

    /// Turns the wheel by whole notches.
    fn wheel(&mut self, x: i32, y: i32) {
        self.send(InputEvent::wheel(point(x, y)));
    }

    /// Returns the canvas.
    fn canvas(&mut self) -> &CanvasView {
        let id = self.canvas;

        self.engine.widgets().get_as::<CanvasView>(id).unwrap()
    }

    /// Changes the canvas, then runs a frame.
    fn change(&mut self, change: impl FnOnce(&mut CanvasView)) {
        let id = self.canvas;

        change(self.engine.widgets().get_as_mut::<CanvasView>(id).unwrap());
        self.frame();
    }

    /// Returns an item's rectangle, in content coordinates.
    fn bounds(&mut self, item: usize) -> Rect {
        self.canvas().item_bounds(item).unwrap()
    }

    /// Returns an item's widget.
    fn widget(&mut self, item: usize) -> WidgetId {
        self.canvas().item_widget(item).unwrap()
    }

    /// Returns the calls a widget's latest paint made.
    fn last_paint(&self, id: WidgetId) -> Vec<PaintCall> {
        self.backend
            .painted
            .iter()
            .rev()
            .find(|(widget, _)| *widget == id)
            .map(|(_, calls)| calls.clone())
            .unwrap_or_default()
    }

    /// Returns the calls the overlay's latest paint made.
    fn overlay_paint(&mut self) -> Vec<PaintCall> {
        let canvas = self.canvas;
        let overlay = self.engine.widgets().part(canvas, "overlay").unwrap();

        self.last_paint(overlay)
    }

    /// Returns where an item's widget is in its parent, and whether it is hidden.
    fn placed(&mut self, item: usize) -> (Point, pushrod::geometry::Size, bool) {
        let id = self.widget(item);
        let widget = self.engine.widgets().get(id).unwrap();

        (widget.get_origin(), widget.get_size(), widget.is_hidden())
    }
}

#[test]
fn items_become_widgets_in_the_container_at_their_content_positions() {
    let mut f = Fixture::new();
    let canvas = f.canvas;
    let container = f.engine.widgets().part(canvas, "container").unwrap();
    let content = f
        .engine
        .widgets()
        .get_as::<Container>(container)
        .unwrap()
        .content();
    let widgets: Vec<WidgetId> = (LOAD..=SAVE).map(|item| f.widget(item)).collect();

    assert_eq!(f.engine.widgets().children_of(content), widgets.as_slice());
    assert_eq!(f.placed(FILTER), (point(150, 20), size(84, 34), false));
    assert_eq!(f.canvas().viewport_size(), size(400, 300));
    assert!(f.log.events.is_empty());
}

#[test]
fn a_click_selects_an_item_and_a_click_on_empty_space_clears_the_selection() {
    let mut f = Fixture::new();

    f.click((160, 30));
    f.click((160, 30));

    assert_eq!(f.canvas().selection(), &[FILTER]);
    assert_eq!(f.log.events, vec!["selection"]);

    f.click((30, 200));

    assert!(f.canvas().selection().is_empty());
    assert_eq!(f.log.events, vec!["selection", "selection"]);
}

#[test]
fn shift_and_ctrl_extend_the_selection() {
    let mut f = Fixture::new();

    f.click((160, 30));
    f.hold(Modifiers::SHIFT);
    f.click((160, 100));

    assert_eq!(f.canvas().selection(), &[FILTER, SORT]);

    f.hold(Modifiers::CTRL);
    f.click((160, 30));

    assert_eq!(f.canvas().selection(), &[SORT]);
    assert_eq!(f.log.events, vec!["selection"; 3]);
}

#[test]
fn a_rubber_band_selects_the_items_it_touches() {
    let mut f = Fixture::new();

    f.press((140, 10));
    f.move_to((240, 130));

    // The handles follow the band as it is drawn; the event waits for the release.
    assert_eq!(f.canvas().selection(), &[FILTER, SORT]);
    assert!(f.log.events.is_empty());

    f.release((240, 130));

    assert_eq!(f.canvas().selection(), &[FILTER, SORT]);
    assert_eq!(f.log.events, vec!["selection"]);
}

#[test]
fn a_rubber_band_with_shift_adds_to_the_selection() {
    let mut f = Fixture::new();

    f.click((30, 30));
    f.hold(Modifiers::SHIFT);
    f.drag((280, 50), (380, 95));

    assert_eq!(f.canvas().selection(), &[LOAD, SAVE]);
}

#[test]
fn dragging_a_selected_item_moves_the_whole_selection_live() {
    let mut f = Fixture::new();

    f.drag((140, 10), (240, 130));
    f.press((160, 100));
    f.move_to((185, 140));

    // Live: the items and their widgets follow the pointer.
    assert_eq!(f.bounds(FILTER), rect(175, 60, 84, 34));
    assert_eq!(f.placed(SORT).0, point(175, 130));

    f.release((185, 140));

    assert_eq!(f.bounds(SORT), rect(175, 130, 84, 34));
    assert_eq!(f.bounds(LOAD), rect(20, 20, 84, 34));
    assert_eq!(f.canvas().selection(), &[FILTER, SORT]);
    assert_eq!(f.log.events, vec!["selection", "moved 25,40"]);
}

#[test]
fn a_drag_snaps_to_the_grid() {
    let mut f = Fixture::with(|canvas| canvas.set_snap(true));

    f.drag((160, 30), (193, 33));

    assert_eq!(f.bounds(FILTER), rect(180, 20, 84, 34));
    assert_eq!(f.log.events, vec!["selection", "moved 30,0"]);
}

#[test]
fn a_press_that_barely_moves_is_a_click_not_a_drag() {
    let mut f = Fixture::new();

    f.drag((160, 30), (162, 31));

    assert_eq!(f.bounds(FILTER), rect(150, 20, 84, 34));
    assert_eq!(f.log.events, vec!["selection"]);
}

#[test]
fn clicking_one_of_several_selected_items_selects_only_it() {
    let mut f = Fixture::new();

    f.drag((140, 10), (240, 130));
    f.click((160, 100));

    assert_eq!(f.canvas().selection(), &[SORT]);
    assert_eq!(f.log.events, vec!["selection", "selection"]);
}

#[test]
fn in_outline_mode_the_items_move_on_release() {
    let mut f = Fixture::with(|canvas| canvas.set_drawing_mode(Some(DrawingMode::Outline)));

    f.press((160, 30));
    f.move_to((200, 60));

    assert_eq!(f.bounds(FILTER), rect(150, 20, 84, 34));

    f.release((200, 60));

    assert_eq!(f.bounds(FILTER), rect(190, 50, 84, 34));
    assert_eq!(f.placed(FILTER).0, point(190, 50));
    assert_eq!(f.log.events, vec!["selection", "moved 40,30"]);
}

#[test]
fn escape_cancels_a_drag() {
    let mut f = Fixture::new();

    f.press((160, 30));
    f.move_to((200, 60));
    f.key(Key::Escape);
    f.release((200, 60));

    assert_eq!(f.bounds(FILTER), rect(150, 20, 84, 34));
    assert_eq!(f.placed(FILTER).0, point(150, 20));
    assert_eq!(f.log.events, vec!["selection"]);
}

#[test]
fn arrow_keys_nudge_the_selection_by_a_pixel_or_a_grid_step() {
    let mut f = Fixture::new();

    f.click((160, 30));
    f.key(Key::Right);
    f.key(Key::Down);

    assert_eq!(f.bounds(FILTER), rect(151, 21, 84, 34));

    f.change(|canvas| canvas.set_snap(true));
    f.key(Key::Left);

    assert_eq!(f.bounds(FILTER), rect(131, 21, 84, 34));
    assert_eq!(
        f.log.events,
        vec!["selection", "moved 1,0", "moved 0,1", "moved -20,0"]
    );
}

#[test]
fn the_wheel_scrolls_and_stops_at_the_edges() {
    let mut f = Fixture::new();

    f.move_to((100, 50));
    f.wheel(0, 1);

    assert_eq!(f.canvas().offset(), point(0, 0));
    assert!(f.log.events.is_empty());

    f.wheel(0, -1);

    assert_eq!(f.canvas().offset(), point(0, 60));
    // The items stay where they are in the content; the container pans them.
    assert_eq!(f.placed(FILTER).0, point(150, 20));

    f.hold(Modifiers::SHIFT);
    f.wheel(0, -1);

    assert_eq!(f.canvas().offset(), point(60, 60));

    f.hold(Modifiers::empty());
    f.wheel(0, -100);

    assert_eq!(f.canvas().offset(), point(60, 300));
    assert_eq!(
        f.log.events,
        vec!["view 1 0,60", "view 1 60,60", "view 1 60,300"]
    );
}

#[test]
fn ctrl_wheel_zooms_around_the_pointer() {
    let mut f = Fixture::new();

    f.move_to((100, 50));
    f.hold(Modifiers::CTRL);
    f.wheel(0, 1);

    assert_eq!(f.canvas().get_zoom(), 1.25);
    assert_eq!(f.canvas().offset(), point(25, 13));
    // The content point under the pointer is the one that was there before.
    assert_eq!(f.canvas().to_content(point(100, 50)), point(100, 50));
    // Items are scaled by their edges, and custom-painted ones are told the zoom.
    assert_eq!(f.placed(FILTER), (point(188, 25), size(105, 43), false));

    let filter = f.widget(FILTER);

    assert_eq!(
        f.engine
            .widgets()
            .get_as::<CanvasItem>(filter)
            .unwrap()
            .zoom(),
        1.25
    );
    assert_eq!(f.log.events, vec!["view 1.25 25,13"]);

    f.wheel(0, -1);

    assert_eq!(f.canvas().get_zoom(), 1.0);
    assert_eq!(f.canvas().offset(), point(0, 0));
}

#[test]
fn clicks_and_drags_follow_the_zoom_and_the_offset() {
    let mut f = Fixture::new();

    f.change(|canvas| {
        canvas.zoom_at(2.0, point(0, 0));
        canvas.scroll_to(point(100, 20));
    });

    // Filter is at (150, 20) in the content: (300, 40) zoomed, (200, 20) in the viewport.
    f.press((210, 30));
    f.move_to((250, 50));
    f.release((250, 50));

    assert_eq!(f.canvas().selection(), &[FILTER]);
    assert_eq!(f.bounds(FILTER), rect(170, 30, 84, 34));
    assert_eq!(
        f.log.events,
        vec!["view 2 100,20", "selection", "moved 20,10"]
    );
}

#[test]
fn the_middle_button_pans() {
    let mut f = Fixture::new();

    f.press_with(MouseButton::Middle, (200, 200));
    f.move_to((150, 170));
    f.release_with(MouseButton::Middle, (150, 170));
    f.move_to((100, 100));

    assert_eq!(f.canvas().offset(), point(50, 30));
    assert!(f.canvas().selection().is_empty());
    assert_eq!(f.log.events, vec!["view 1 50,30"]);
}

#[test]
fn space_and_the_left_button_pan_instead_of_selecting() {
    let mut f = Fixture::new();
    let canvas = f.canvas;

    f.engine.widgets().set_focus(canvas);
    f.key(Key::Char(' '));
    f.drag((160, 30), (120, 10));

    assert_eq!(f.canvas().offset(), point(40, 20));
    assert!(f.canvas().selection().is_empty());

    f.send(InputEvent::KeyUp {
        key: Key::Char(' '),
        modifiers: Modifiers::empty(),
    });
    f.click((160 - 40, 30 - 20));

    assert_eq!(f.canvas().selection(), &[FILTER]);
}

#[test]
fn only_visible_items_are_painted() {
    let mut f = Fixture::new();
    let mut far = 0;

    f.change(|canvas| {
        far = canvas.add_item(rect(700, 500, 84, 34), CanvasItem::labeled("Archive"));
    });

    let (far_widget, load_widget) = (f.widget(far), f.widget(LOAD));
    let painted = |f: &Fixture, id: WidgetId| f.backend.painted.iter().any(|(w, _)| *w == id);

    assert!(f.placed(far).2, "an item outside the viewport is hidden");
    assert!(!painted(&f, far_widget));
    assert!(painted(&f, load_widget));

    f.change(|canvas| canvas.scroll_to(point(400, 300)));

    assert!(!f.placed(far).2);
    assert!(f.placed(LOAD).2, "an item scrolled out of view is hidden");
    assert!(painted(&f, far_widget));
}

#[test]
fn a_widget_item_is_selected_and_moved_but_never_operated() {
    let mut f = Fixture::new();
    let mut ok = 0;

    f.change(|canvas| {
        ok = canvas.add_item(rect(40, 200, 80, 26), Button::new("OK"));
    });

    let button = f.widget(ok);

    f.engine.on_click(button, |log: &mut Log, _ui| {
        log.events.push("clicked".into());
    });
    f.click((60, 210));
    f.drag((60, 210), (100, 230));

    assert_eq!(f.canvas().selection(), &[ok]);
    assert_eq!(f.bounds(ok), rect(80, 220, 80, 26));
    assert_eq!(f.placed(ok), (point(80, 220), size(80, 26), false));
    assert_eq!(f.log.events, vec!["selection", "moved 40,20"]);
}

#[test]
fn the_stacking_order_is_the_canvas_s() {
    let mut f = Fixture::new();
    let mut note = 0;

    f.change(|canvas| {
        note = canvas.add_item(rect(30, 30, 40, 40), CanvasItem::labeled("Note"));
    });
    f.click((45, 45));

    assert_eq!(f.canvas().selection(), &[note]);

    f.change(|canvas| {
        canvas.send_to_back(note);
    });
    f.click((45, 45));

    assert_eq!(f.canvas().selection(), &[LOAD]);

    let (note_widget, load_widget) = (f.widget(note), f.widget(LOAD));
    let widgets = f.engine.widgets();

    assert_eq!(widgets.stacking_index(note_widget), Some(0));
    assert_eq!(widgets.stacking_index(load_widget), Some(1));
}

#[test]
fn removing_an_item_removes_its_widget() {
    let mut f = Fixture::new();
    let sort = f.widget(SORT);

    f.change(|canvas| {
        canvas.remove_item(SORT);
    });

    assert!(f.engine.widgets().get(sort).is_none());
    assert_eq!(f.canvas().items(), vec![LOAD, FILTER, SAVE]);
    assert_eq!(f.canvas().connectors().len(), 2);
}

#[test]
fn scroll_bars_are_off_until_asked_for_and_then_still_work() {
    let mut f = Fixture::new();

    assert_eq!(f.canvas().get_scroll_bars(), ScrollBars::Never);

    f.change(|canvas| canvas.set_scroll_bars(ScrollBars::Auto));

    // Both bars are shown (the content is larger both ways), and each takes 16 pixels.
    assert_eq!(f.canvas().viewport_size(), size(384, 284));

    // A press on the vertical bar's track is the bar's, not a rubber band.
    f.click((392, 250));

    assert!(f.canvas().offset().y > 0);
    assert!(f.canvas().selection().is_empty());
    assert!(f.log.events.iter().all(|event| event.starts_with("view")));
    assert!(!f.log.events.is_empty());
}

#[test]
fn a_canvas_without_a_window_keeps_its_items_until_it_has_one() {
    let mut canvas = CanvasView::new(size(200, 200));
    let item = canvas.add_item(rect(10, 10, 50, 20), CanvasItem::labeled("Idle"));

    assert_eq!(canvas.item_widget(item), None);
    assert_eq!(canvas.item_bounds(item), Some(rect(10, 10, 50, 20)));

    let mut engine: Engine<()> = Engine::new(size(320, 240), 30);
    let canvas = engine.add_widget(canvas);
    let view = engine.widgets().get_as::<CanvasView>(canvas).unwrap();

    assert!(view.item_widget(item).is_some());
}

#[test]
fn the_canvas_paints_the_visible_grid_the_connectors_and_a_border() {
    let mut f = Fixture::new();
    let canvas = f.canvas;
    let calls = f.last_paint(canvas);
    let dots = |calls: &[PaintCall]| {
        calls
            .iter()
            .filter(|call| matches!(call, PaintCall::FillRect(_, color) if *color == GRID_DOT))
            .count()
    };

    // A dot every 20 pixels of the 400 by 300 viewport, not of the 800 by 600 content.
    assert_eq!(dots(&calls), 20 * 15);
    assert!(calls.contains(&PaintCall::FillRect(rect(21, 21, 1, 1), GRID_DOT)));
    assert!(calls.contains(&PaintCall::Clip(Some(rect(1, 1, 400, 300)))));
    // Load to Sort: out of Load's right side, down halfway, into Sort's left side.
    for (from, to) in [
        ((104, 37), (127, 37)),
        ((127, 37), (127, 107)),
        ((127, 107), (150, 107)),
    ] {
        assert!(calls.contains(&PaintCall::Line(
            point(from.0 + 1, from.1 + 1),
            point(to.0 + 1, to.1 + 1),
            INK
        )));
    }
    assert!(calls.contains(&PaintCall::Rect(rect(0, 0, 402, 302), INK)));

    // Zoomed out so far that the dots would be 2 pixels apart, the grid is left out.
    f.change(|canvas| canvas.set_zoom(0.1));

    assert_eq!(dots(&f.last_paint(canvas)), 0);
}

#[test]
fn connectors_outside_the_viewport_are_not_painted() {
    let mut f = Fixture::new();
    let canvas = f.canvas;
    let lines = |calls: &[PaintCall]| {
        calls
            .iter()
            .filter(|call| matches!(call, PaintCall::Line(..)))
            .count()
    };

    assert_eq!(lines(&f.last_paint(canvas)), 4 * 3);

    f.change(|canvas| canvas.scroll_to(point(400, 300)));

    assert_eq!(lines(&f.last_paint(canvas)), 0);
}

#[test]
fn selected_items_show_a_handle_at_each_corner() {
    let mut f = Fixture::new();

    f.click((160, 30));

    let half = (HANDLE_SIZE / 2) as i32;
    let handles: Vec<PaintCall> = [(150, 20), (233, 20), (150, 53), (233, 53)]
        .into_iter()
        .map(|(x, y)| PaintCall::FillRect(rect(x - half, y - half, HANDLE_SIZE, HANDLE_SIZE), INK))
        .collect();
    let painted: Vec<PaintCall> = f
        .overlay_paint()
        .into_iter()
        .filter(|call| matches!(call, PaintCall::FillRect(..)))
        .collect();

    assert_eq!(painted, handles);
}

#[test]
fn the_rubber_band_and_the_drag_outlines_are_dotted() {
    let mut f = Fixture::with(|canvas| canvas.set_drawing_mode(Some(DrawingMode::Outline)));
    let dotted = |calls: Vec<PaintCall>| -> Vec<pushrod::geometry::Rect> {
        calls
            .into_iter()
            .filter_map(|call| match call {
                PaintCall::DitherOverlay(bounds, color) if color == INK => Some(bounds),
                _ => None,
            })
            .collect()
    };

    f.press((140, 10));
    f.move_to((240, 130));

    assert_eq!(
        dotted(f.overlay_paint()),
        vec![
            rect(140, 10, 101, 1),
            rect(140, 130, 101, 1),
            rect(140, 10, 1, 121),
            rect(240, 10, 1, 121)
        ]
    );

    f.release((240, 130));

    assert!(dotted(f.overlay_paint()).is_empty());

    // Dragging Filter and Sort in outline mode: one dotted outline each, where they would go.
    f.press((160, 30));
    f.move_to((200, 60));

    let outlines = dotted(f.overlay_paint());

    assert_eq!(outlines.len(), 2 * 4);
    assert_eq!(outlines[0], rect(190, 50, 84, 1));
    assert_eq!(outlines[4], rect(190, 120, 84, 1));

    f.release((200, 60));

    assert!(dotted(f.overlay_paint()).is_empty());
}

#[test]
fn an_item_outside_the_content_is_nudged_and_dragged_the_way_it_is_pushed() {
    let mut f = Fixture::new();

    // Shrinking the content leaves Save (at 290) outside it.
    f.change(|canvas| canvas.set_content_size(size(280, 600)));
    f.click((300, 66));
    f.key(Key::Right);

    assert_eq!(f.bounds(SAVE), rect(291, 56, 84, 34));

    f.key(Key::Left);
    f.drag((300, 66), (310, 86));

    assert_eq!(f.bounds(SAVE), rect(300, 76, 84, 34));
    assert_eq!(
        f.log.events,
        vec!["selection", "moved 1,0", "moved -1,0", "moved 10,20"]
    );
}

#[test]
fn widget_items_are_not_tab_stops_nor_default_or_cancel_buttons() {
    let mut f = Fixture::new();
    let (mut run, mut ok, mut cancel) = (0, 0, 0);

    f.change(|canvas| {
        run = canvas.add_item(rect(40, 200, 80, 26), Button::new("Run"));
        ok = canvas.add_item(rect(140, 200, 80, 26), Button::new("OK").default_action());
        cancel = canvas.add_item(
            rect(240, 200, 80, 26),
            Button::new("Cancel").cancel_action(),
        );
    });

    for item in [run, ok, cancel] {
        let button = f.widget(item);

        f.engine.on_click(button, |log: &mut Log, _ui| {
            log.events.push("clicked".into());
        });
    }

    let canvas = f.canvas;

    f.click((60, 210));

    for key in [Key::Tab, Key::Return, Key::Tab, Key::Escape, Key::Tab] {
        f.key(key);

        assert_eq!(f.engine.widgets().focused(), Some(canvas));
    }

    // The canvas still has the focus, so the arrow keys still nudge the selection.
    f.key(Key::Right);

    assert_eq!(f.bounds(run), rect(41, 200, 80, 26));
    assert_eq!(f.log.events, vec!["selection", "moved 1,0"]);
}

#[test]
fn the_widgets_inside_an_item_are_not_tab_stops_either() {
    let mut f = Fixture::new();
    let mut group = 0;

    f.change(|canvas| {
        group = canvas.add_item(
            rect(40, 200, 120, 60),
            Container::new(point(0, 0), size(120, 60), size(120, 60)),
        );
    });

    let holder = f.widget(group);
    let content = f
        .engine
        .widgets()
        .get_as::<Container>(holder)
        .unwrap()
        .content();
    let button = f
        .engine
        .widgets()
        .add_child(content, Box::new(Button::new("Run")));

    f.engine.on_click(button, |log: &mut Log, _ui| {
        log.events.push("clicked".into());
    });

    let canvas = f.canvas;

    f.click((60, 210));

    for key in [Key::Tab, Key::Return, Key::Tab, Key::Char(' ')] {
        f.key(key);

        assert_eq!(f.engine.widgets().focused(), Some(canvas));
    }

    assert_eq!(f.log.events, vec!["selection"]);
}

#[test]
fn holding_a_scroll_bar_arrow_keeps_the_canvas_with_its_container() {
    let mut f = Fixture::with(|canvas| canvas.set_scroll_bars(ScrollBars::Auto));
    let canvas = f.canvas;
    let container = f.engine.widgets().part(canvas, "container").unwrap();

    // Far is below the viewport until the content scrolls.
    let mut far = 0;

    f.change(|canvas| {
        far = canvas.add_item(rect(20, 290, 84, 34), CanvasItem::labeled("Far"));
    });

    assert!(f.placed(far).2);

    // The down arrow of the vertical bar: the press scrolls one step.
    f.press((392, 276));

    let pressed = f.canvas().offset().y;

    assert!(pressed > 0);

    // The button stays down and the pointer does not move: the arrow repeats on ticks.
    f.frame_after(Duration::from_millis(450));
    f.frame_after(Duration::from_millis(600));
    f.frame_after(Duration::from_millis(750));

    let held = f.canvas().offset().y;
    let shown = f
        .engine
        .widgets()
        .get_as::<Container>(container)
        .unwrap()
        .viewport();

    assert!(held > pressed);
    assert_eq!(point(shown.x, shown.y), point(0, held));
    assert!(!f.placed(far).2);
    assert!(f.log.events.len() >= 2);
    assert!(f.log.events.iter().all(|event| event.starts_with("view")));

    // After the release the canvas stops following.
    f.release((392, 276));
    f.frame_after(Duration::from_millis(2000));

    assert_eq!(f.canvas().offset().y, held);
}

#[test]
fn selecting_more_from_the_selection_callback_keeps_the_press_for_the_drag() {
    let mut f = Fixture::new();
    let canvas = f.canvas;

    // Filter and Sort are a group: pressing Filter selects both.
    f.engine
        .on_selection_change(canvas, move |_log: &mut Log, ui| {
            if let Some(view) = ui.get_mut::<CanvasView>(canvas)
                && view.selection() == [FILTER]
            {
                view.set_selection(&[FILTER, SORT]);
            }
        });
    f.drag((160, 30), (200, 60));

    assert_eq!(f.canvas().selection(), &[FILTER, SORT]);
    assert_eq!(f.bounds(FILTER), rect(190, 50, 84, 34));
    assert_eq!(f.bounds(SORT), rect(190, 120, 84, 34));
    assert_eq!(f.log.events, vec!["selection", "moved 40,30"]);
}

#[test]
fn deselecting_the_pressed_item_cancels_the_press() {
    let mut f = Fixture::new();

    f.press((160, 30));
    f.change(|canvas| canvas.set_selection(&[SORT]));
    f.move_to((200, 60));
    f.release((200, 60));

    assert_eq!(f.canvas().selection(), &[SORT]);
    assert_eq!(f.bounds(FILTER), rect(150, 20, 84, 34));
    assert_eq!(f.bounds(SORT), rect(150, 90, 84, 34));
    assert_eq!(f.log.events, vec!["selection"]);
}
