// Ruler Tests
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

//! Drives rulers in an engine with the pointer, and checks their markers, events, the views they
//! follow, and what they draw.

use std::time::Instant;

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::composite::Composite;
use pushrod::drawing_mode::DrawingMode;
use pushrod::engine::Engine;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::canvas_view::CanvasView;
use pushrod_extra_widgets::ruler::{Ruler, RulerCallbacks, RulerOrientation, RulerUnit};
use pushrod_widgets::container::Container;

/// The moves reported: each marker's index and position.
type Log = Vec<(usize, f64)>;

/// A window laid out as in the mockup: a view at (40, 34), a horizontal ruler above it, and a
/// vertical one beside it.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    view: WidgetId,
    top: WidgetId,
    side: WidgetId,
}

impl Fixture {
    /// Builds the window around a view of 400 by 104 pixels, with rulers in pixels.
    fn new(view: impl Widget, markers: &[f64]) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(480, 200), 30);
        let view = engine.add_widget(view);
        let top = engine.add_widget(
            Ruler::new(RulerOrientation::Horizontal)
                .markers(markers.iter().copied())
                .view(view)
                .at(40, 12),
        );
        let side = engine.add_widget(
            Ruler::new(RulerOrientation::Vertical)
                .size(28, 104)
                .view(view)
                .at(12, 34),
        );

        engine.install_rulers();
        engine.on_marker_move(top, |log: &mut Log, _ui, _id, index, position| {
            log.push((index, position));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(480, 200)),
            log: Log::new(),
            view,
            top,
            side,
        };

        fixture.frame();
        fixture
    }

    /// A fixture around a scrolling container.
    fn scrolling(markers: &[f64]) -> Self {
        Self::new(
            Container::new(point(40, 34), size(400, 104), size(900, 700)),
            markers,
        )
    }

    /// Draws frames and delivers what they queued.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.log);
        }
    }

    /// Sends one input event, then runs frames.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Moves the pointer to a window point.
    fn move_to(&mut self, x: i32, y: i32) {
        self.send(InputEvent::MouseMove {
            position: point(x, y),
        });
    }

    /// Presses the left button at a window point.
    fn press(&mut self, x: i32, y: i32) {
        self.move_to(x, y);
        self.send(InputEvent::MouseDown {
            position: point(x, y),
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Releases the left button at a window point.
    fn release(&mut self, x: i32, y: i32) {
        self.send(InputEvent::MouseUp {
            position: point(x, y),
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Returns a ruler.
    fn ruler(&mut self, id: WidgetId) -> &Ruler {
        self.engine.widgets().get_as::<Ruler>(id).unwrap()
    }

    /// Returns where the top ruler's guide line is in the window, if it is shown.
    fn guide(&mut self) -> Option<Rect> {
        let top = self.top;
        let (_, guide) = self.ruler(top).parts()[0];

        self.engine.widgets().visible_rect(guide).filter(|_| {
            self.engine
                .widgets()
                .get(guide)
                .is_some_and(|widget| !widget.is_hidden())
        })
    }
}

/// Returns what a ruler paints.
fn painted(ruler: &Ruler) -> Vec<PaintCall> {
    let mut painter = RecordingPainter::default();

    ruler.paint(&mut painter);
    painter.calls
}

/// Returns the numbers a ruler writes.
fn numbers(ruler: &Ruler) -> Vec<String> {
    painted(ruler)
        .into_iter()
        .filter_map(|call| match call {
            PaintCall::Text(_, text, _) => Some(text),
            _ => None,
        })
        .collect()
}

/// Returns whether a black rectangle is painted.
fn filled(ruler: &Ruler, rect: Rect) -> bool {
    painted(ruler).contains(&PaintCall::FillRect(rect, Color::BLACK))
}

#[test]
fn inches_are_drawn_as_in_the_mockup() {
    let ruler = Ruler::new(RulerOrientation::Horizontal)
        .unit(RulerUnit::Inches)
        .markers([0.625]);

    assert_eq!(numbers(&ruler), ["0", "1", "2", "3", "4"]);
    // Major, half, and minor ticks rise from the bottom.
    assert!(filled(&ruler, Rect::new(96, 12, 1, 10)));
    assert!(filled(&ruler, Rect::new(48, 16, 1, 6)));
    assert!(filled(&ruler, Rect::new(10, 19, 1, 3)));
    // The marker is a triangle pointing down, its base 9 wide, at the bottom.
    assert!(filled(&ruler, Rect::new(56, 14, 9, 1)));
    assert!(filled(&ruler, Rect::new(60, 21, 1, 1)));
}

#[test]
fn each_unit_scales_and_numbers_itself() {
    let ruler = |unit| Ruler::new(RulerOrientation::Horizontal).unit(unit);

    assert_eq!(numbers(&ruler(RulerUnit::Pixels))[..3], ["0", "100", "200"]);
    assert_eq!(numbers(&ruler(RulerUnit::Points))[..3], ["0", "50", "100"]);
    assert_eq!(
        numbers(&ruler(RulerUnit::Millimeters))[..3],
        ["0", "20", "40"]
    );
    assert_eq!(numbers(&ruler(RulerUnit::Inches))[..3], ["0", "1", "2"]);
}

#[test]
fn zero_scale_and_offset_move_the_numbers() {
    let zeroed = Ruler::new(RulerOrientation::Horizontal).zero(100.0);

    assert_eq!(numbers(&zeroed)[..3], ["-100", "0", "100"]);

    let zoomed = Ruler::new(RulerOrientation::Horizontal)
        .unit(RulerUnit::Inches)
        .scale(2.0);

    assert_eq!(numbers(&zoomed)[..3], ["0.0", "0.5", "1.0"]);

    let mut scrolled = Ruler::new(RulerOrientation::Horizontal);

    scrolled.set_offset(250.0);

    // Scrolled 250 pixels, the number 300 is 50 pixels along.
    assert!(filled(&scrolled, Rect::new(50, 12, 1, 10)));
    assert_eq!(numbers(&scrolled)[..2], ["300", "400"]);
}

#[test]
fn a_vertical_ruler_runs_down_with_ticks_at_its_right() {
    let ruler = Ruler::new(RulerOrientation::Vertical).markers([50.0]);

    assert_eq!(ruler.get_size(), size(28, 400));
    assert!(filled(&ruler, Rect::new(18, 100, 10, 1)));
    assert!(filled(&ruler, Rect::new(20, 46, 1, 9)));
}

#[test]
fn units_keep_the_markers_in_place() {
    let mut ruler = Ruler::new(RulerOrientation::Horizontal)
        .unit(RulerUnit::Inches)
        .markers([1.0, f64::NAN]);

    ruler.set_unit(RulerUnit::Pixels);

    assert_eq!(ruler.get_markers(), [96.0]);
}

#[test]
fn bad_numbers_are_repaired() {
    let ruler = Ruler::new(RulerOrientation::Horizontal)
        .scale(f64::NAN)
        .zero(f64::INFINITY);

    assert_eq!((ruler.get_scale(), ruler.get_zero()), (1.0, 0.0));
    assert_eq!(
        Ruler::new(RulerOrientation::Horizontal)
            .scale(0.0)
            .get_scale(),
        0.001
    );
    // Extreme values still paint a bounded number of ticks.
    let far = Ruler::new(RulerOrientation::Horizontal)
        .scale(1000.0)
        .zero(-1e30);

    assert!(painted(&far).len() < 500);
}

#[test]
fn a_marker_is_dragged_and_announced() {
    let mut f = Fixture::scrolling(&[60.0, 340.0]);

    f.press(100, 30);
    f.move_to(150, 30);

    assert_eq!(f.log, [(0, 110.0)]);

    f.release(150, 30);

    assert_eq!(f.log, [(0, 110.0)]);
    let top = f.top;

    assert_eq!(f.ruler(top).get_markers(), [110.0, 340.0]);
}

#[test]
fn a_marker_stops_at_the_ends() {
    let mut f = Fixture::scrolling(&[60.0]);

    f.press(100, 30);
    f.move_to(0, 100);
    f.move_to(479, 100);
    f.release(479, 100);

    assert_eq!(f.log, [(0, 0.0), (0, 399.0)]);
}

#[test]
fn a_marker_past_either_end_cannot_be_grabbed() {
    let mut f = Fixture::scrolling(&[-3.0, 402.0]);

    for x in [41, 438] {
        f.press(x, 30);
        f.move_to(200, 30);
        f.release(200, 30);
    }

    assert!(f.log.is_empty());
}

#[test]
fn a_press_away_from_the_markers_moves_nothing() {
    let mut f = Fixture::scrolling(&[60.0]);

    f.press(200, 30);
    f.move_to(250, 30);
    f.release(250, 30);

    assert!(f.log.is_empty());
}

#[test]
fn a_guide_line_crosses_the_view_while_dragging() {
    let mut f = Fixture::scrolling(&[60.0]);

    assert_eq!(f.guide(), None);

    f.press(100, 30);
    f.move_to(150, 30);

    assert_eq!(f.guide(), Some(Rect::new(150, 34, 1, 104)));

    f.release(150, 30);

    assert_eq!(f.guide(), None);
}

#[test]
fn an_outline_drag_announces_once_and_shows_no_guide() {
    let mut f = Fixture::scrolling(&[60.0]);

    f.engine.widgets().set_drawing_mode(DrawingMode::Outline);
    f.press(100, 30);
    f.move_to(130, 30);
    f.move_to(150, 30);

    assert!(f.log.is_empty());
    assert_eq!(f.guide(), None);

    f.release(150, 30);

    assert_eq!(f.log, [(0, 110.0)]);
}

#[test]
fn a_disabled_ruler_ignores_the_pointer() {
    let mut f = Fixture::scrolling(&[60.0]);
    let top = f.top;

    f.engine.widgets().get_mut(top).unwrap().set_enabled(false);
    f.press(100, 30);
    f.move_to(150, 30);

    assert!(f.log.is_empty());
}

#[test]
fn the_pointer_line_tracks_the_view() {
    let mut f = Fixture::scrolling(&[]);
    let (top, side) = (f.top, f.side);
    let across = Rect::new(190, 0, 1, 22);
    let down = Rect::new(0, 46, 28, 1);

    f.move_to(230, 80);

    assert!(filled(f.ruler(top), across));
    assert!(filled(f.ruler(side), down));

    // Off the view, the line goes.
    f.move_to(230, 180);

    assert!(!filled(f.ruler(top), across));
    assert!(!filled(f.ruler(side), down));
}

#[test]
fn a_containers_scroll_is_followed() {
    let mut f = Fixture::scrolling(&[]);
    let (top, side, view) = (f.top, f.side, f.view);

    f.engine
        .widgets()
        .get_as_mut::<Container>(view)
        .unwrap()
        .scroll_to(point(120, 40));
    f.engine
        .widgets()
        .get_mut(view)
        .unwrap()
        .request_arrange_parts();
    f.frame();

    assert_eq!(f.ruler(top).get_offset(), 120.0);
    assert_eq!(f.ruler(side).get_offset(), 40.0);
}

#[test]
fn a_view_scrolled_before_the_ruler_appears_is_followed() {
    let mut view = Container::new(point(40, 34), size(400, 104), size(900, 700));

    view.scroll_to(point(30, 0));

    let mut f = Fixture::new(view, &[]);
    let top = f.top;

    assert_eq!(f.ruler(top).get_offset(), 30.0);
}

#[test]
fn a_canvas_views_zoom_and_scroll_are_followed() {
    let mut f = Fixture::new(
        CanvasView::new(size(900, 700)).at(40, 34).size(400, 104),
        &[],
    );
    let (top, view) = (f.top, f.view);
    let canvas = f.engine.widgets().get_as_mut::<CanvasView>(view).unwrap();

    canvas.set_zoom(2.0);
    canvas.scroll_to(point(100, 0));
    f.frame();

    assert_eq!(f.ruler(top).get_scale(), 2.0);
    assert_eq!(f.ruler(top).get_offset(), 100.0);
}

#[test]
fn a_canvas_views_frame_is_allowed_for() {
    let mut f = Fixture::new(
        CanvasView::new(size(900, 700)).at(40, 34).size(400, 104),
        &[60.0],
    );
    let (top, side) = (f.top, f.side);

    // The content starts 1 pixel inside the canvas, so its point 100 is 101 pixels along.
    assert!(filled(f.ruler(top), Rect::new(101, 12, 1, 10)));
    assert!(filled(f.ruler(side), Rect::new(18, 101, 10, 1)));

    // A marker dragged to window x 151 is at point 110 of the content.
    f.press(101, 30);
    f.move_to(151, 30);
    f.release(151, 30);

    assert_eq!(f.log, [(0, 110.0)]);
}

#[test]
fn a_removed_ruler_is_forgotten() {
    let mut f = Fixture::scrolling(&[]);
    let top = f.top;

    f.engine.widgets().remove(top).unwrap();
    f.frame();
    f.move_to(230, 80);
}

#[test]
fn forms_set_and_read_the_properties() {
    let mut ruler: Box<dyn Widget> = Box::new(Ruler::new(RulerOrientation::Horizontal));
    let text = |s: &str| PropertyValue::Text(s.to_string());

    assert!(
        ruler
            .set_property("orientation", &text("vertical"))
            .unwrap()
    );
    assert_eq!(ruler.get_size(), size(28, 400));
    assert!(ruler.set_property("unit", &text("inches")).unwrap());
    assert!(ruler.set_property("markers", &text("1, 2.5")).unwrap());
    assert!(!ruler.set_property("markers", &text("1,2.5")).unwrap());
    assert!(
        ruler
            .set_property("zero", &PropertyValue::Float(10.0))
            .unwrap()
    );
    assert!(
        ruler
            .set_property("scale", &PropertyValue::Float(2.0))
            .unwrap()
    );
    assert!(ruler.set_property("unit", &text("furlongs")).is_err());
    assert!(ruler.set_property("orientation", &text("up")).is_err());
    assert!(ruler.set_property("markers", &text("one")).is_err());

    let listed = ruler.properties();

    for name in ["orientation", "unit", "zero", "scale", "markers"] {
        assert!(listed.iter().any(|p| p.name == name), "{name}");
    }
}
