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

//! Tests for drawing modes: a `DragController` drag in live and outline mode through the engine,
//! the drag outline drawn over the frame, run-time switching, Auto, a `Widget`'s own mode, and
//! the `DrawingModeChanged` broadcast.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::color::Color;
use pushrod::controllers::{ControllerEvent, DragController};
use pushrod::drawing_mode::{DrawingMode, DrawingModeReason, FrameTimer, outline_dots};
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::paint::{self, Painter};
use pushrod::widget::{Widget, WidgetCore, WidgetId};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// A panel that moves itself on `DragUpdated`, and records the engine events it hears.
struct Movable {
    core: WidgetCore,
    /// Where it was when the drag started, relative to its parent.
    home: Point,
    heard: Rc<RefCell<Vec<EngineEvent>>>,
}

impl Movable {
    fn new(heard: Rc<RefCell<Vec<EngineEvent>>>) -> Self {
        let mut core = WidgetCore::new(point(20, 20), size(60, 40));

        // Set the mask first: adding a controller adds the classes it needs.
        core.set_event_mask(EventMask::ENGINE);
        core.add_controller(DragController::with_threshold(0));

        Self {
            core,
            home: point(20, 20),
            heard,
        }
    }
}

impl Widget for Movable {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, Color::BLACK);
    }

    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if let Event::Engine(engine_event) = event {
            self.heard.borrow_mut().push(engine_event.clone());
        }

        self.feed_controllers(event, ctx)
    }

    fn on_controller_event(&mut self, event: &ControllerEvent, _ctx: &mut EventCtx) -> Propagation {
        match event {
            ControllerEvent::DragStarted { .. } => self.home = self.get_origin(),
            ControllerEvent::DragUpdated { offset, .. } => {
                self.set_origin(point(self.home.x + offset.x, self.home.y + offset.y));
            }
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }
}

/// A window with one movable panel at (20, 20), 60 by 40.
struct Harness {
    engine: Engine<Vec<EngineEvent>>,
    backend: HeadlessBackend,
    log: Vec<EngineEvent>,
    panel: WidgetId,
    heard: Rc<RefCell<Vec<EngineEvent>>>,
}

impl Harness {
    fn new() -> Self {
        let mut engine: Engine<Vec<EngineEvent>> = Engine::new(size(400, 300), 30);
        let heard = Rc::new(RefCell::new(Vec::new()));
        let panel = engine.add_widget(Movable::new(Rc::clone(&heard)));

        engine.on_engine_event(|log, _ui, event| {
            if matches!(event, EngineEvent::DrawingModeChanged { .. }) {
                log.push(event.clone());
            }
        });

        let mut harness = Self {
            engine,
            backend: HeadlessBackend::new(size(400, 300)),
            log: Vec::new(),
            panel,
            heard,
        };

        harness.frame();
        harness
    }

    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.run_idle(&mut self.log);
    }

    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    fn press(&mut self, x: i32, y: i32) {
        self.send(InputEvent::MouseMove {
            position: point(x, y),
        });
        self.send(InputEvent::MouseDown {
            position: point(x, y),
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    fn move_to(&mut self, x: i32, y: i32) {
        self.send(InputEvent::MouseMove {
            position: point(x, y),
        });
    }

    fn release(&mut self, x: i32, y: i32) {
        self.send(InputEvent::MouseUp {
            position: point(x, y),
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    fn origin(&mut self) -> Point {
        let panel = self.panel;

        self.engine.widgets().get(panel).unwrap().get_origin()
    }

    /// How many times the panel was painted since the last call.
    fn repaints(&mut self) -> usize {
        let panel = self.panel;
        let count = self
            .backend
            .painted
            .iter()
            .filter(|(id, _)| *id == panel)
            .count();

        self.backend.painted.clear();
        count
    }
}

#[test]
fn live_mode_moves_the_content_at_every_position() {
    let mut h = Harness::new();

    h.press(30, 30);
    h.move_to(50, 30);
    assert_eq!(h.origin(), point(40, 20));
    h.move_to(80, 40);
    assert_eq!(h.origin(), point(70, 30));
    assert_eq!(h.engine.widgets().drag_outline(), None);
    h.release(80, 40);
    assert_eq!(h.origin(), point(70, 30));
}

#[test]
fn outline_mode_moves_only_an_outline_and_the_content_once_on_release() {
    let mut h = Harness::new();

    assert!(h.engine.set_drawing_mode(DrawingMode::Outline));
    h.press(30, 30);
    h.repaints();
    h.backend.frame_fills.clear();

    // The pointer stays over the panel, so its pressed look does not change either.
    h.move_to(50, 30);
    h.move_to(70, 40);

    // The content stays put and is not repainted; only the outline follows the pointer.
    assert_eq!(h.origin(), point(20, 20));
    assert_eq!(h.repaints(), 0, "no content repaint while dragging");

    let outline = Rect::new(60, 30, 60, 40);

    assert_eq!(h.engine.widgets().drag_outline(), Some(outline));
    for dot in outline_dots(outline) {
        assert!(h.backend.frame_fills.contains(&(dot, Color::BLACK)));
    }

    h.release(70, 40);

    assert_eq!(h.origin(), point(60, 30), "moved once, on release");
    assert_eq!(h.engine.widgets().drag_outline(), None);
}

#[test]
fn a_drag_in_progress_finishes_in_the_mode_it_started_in() {
    let mut h = Harness::new();

    h.press(30, 30);
    h.move_to(40, 30);
    assert_eq!(h.origin(), point(30, 20));

    // Switched from a callback-like path mid-drag: the drag stays live.
    h.engine.set_drawing_mode(DrawingMode::Outline);
    h.move_to(60, 30);
    assert_eq!(h.origin(), point(50, 20));
    assert_eq!(h.engine.widgets().drag_outline(), None);
    h.release(60, 30);

    // The next drag is in outline mode.
    h.press(60, 30);
    h.move_to(70, 30);
    assert_eq!(h.origin(), point(50, 20));
    assert!(h.engine.widgets().drag_outline().is_some());
    h.release(70, 30);
    assert_eq!(h.origin(), point(60, 20));
}

#[test]
fn a_widget_mode_of_its_own_overrides_the_engine() {
    let mut h = Harness::new();
    let panel = h.panel;

    h.engine.set_drawing_mode(DrawingMode::Outline);
    h.engine
        .widgets()
        .get_mut(panel)
        .unwrap()
        .set_drawing_mode(Some(DrawingMode::Live));

    h.press(30, 30);
    h.move_to(50, 30);
    assert_eq!(h.origin(), point(40, 20), "live despite the engine");
    h.release(50, 30);
}

#[test]
fn every_change_is_broadcast_to_engine_widgets_and_callbacks() {
    let mut h = Harness::new();

    h.engine.set_drawing_mode(DrawingMode::Auto);
    h.frame();

    let expected = EngineEvent::DrawingModeChanged {
        old: DrawingMode::Live,
        new: DrawingMode::Auto,
        reason: DrawingModeReason::Application,
    };

    assert_eq!(h.log, std::slice::from_ref(&expected));
    assert!(h.heard.borrow().contains(&expected));

    // Slow frames: Auto switches to outline.
    h.engine
        .set_drawing_mode_threshold(Duration::from_millis(10));
    for _ in 0..FrameTimer::WINDOW {
        h.engine
            .widgets()
            .record_frame_time(Duration::from_millis(100));
    }

    h.frame();

    assert_eq!(
        h.log.last(),
        Some(&EngineEvent::DrawingModeChanged {
            old: DrawingMode::Live,
            new: DrawingMode::Outline,
            reason: DrawingModeReason::Auto,
        })
    );

    // A drag now uses outline mode.
    h.press(30, 30);
    h.move_to(50, 30);
    assert_eq!(h.origin(), point(20, 20));
    h.release(50, 30);
    assert_eq!(h.origin(), point(40, 20));

    // Fast frames again: back to live.
    for _ in 0..FrameTimer::WINDOW {
        h.engine
            .widgets()
            .record_frame_time(Duration::from_millis(1));
    }

    h.frame();
    assert_eq!(
        h.log.last(),
        Some(&EngineEvent::DrawingModeChanged {
            old: DrawingMode::Outline,
            new: DrawingMode::Live,
            reason: DrawingModeReason::Auto,
        })
    );
}

#[test]
fn the_ui_switches_the_mode_from_a_callback() {
    let mut engine: Engine<u32> = Engine::new(size(100, 100), 30);
    let mut state = 0;

    engine.on_timer(Duration::from_millis(1), false, |_state, ui| {
        assert!(ui.set_drawing_mode(DrawingMode::Outline));
        assert_eq!(ui.drawing_mode(), DrawingMode::Outline);
    });
    engine.on_engine_event(|count, _ui, event| {
        if matches!(event, EngineEvent::DrawingModeChanged { .. }) {
            *count += 1;
        }
    });

    engine.advance(
        std::time::Instant::now() + Duration::from_secs(1),
        &mut state,
    );

    assert_eq!(engine.drawing_mode(), DrawingMode::Outline);
    assert_eq!(state, 1);
}

#[test]
fn the_threshold_is_configurable() {
    let mut engine: Engine = Engine::new(size(100, 100), 30);

    assert_eq!(
        engine.drawing_mode_threshold(),
        FrameTimer::DEFAULT_THRESHOLD
    );
    engine.set_drawing_mode_threshold(Duration::from_millis(16));
    assert_eq!(engine.drawing_mode_threshold(), Duration::from_millis(16));
    assert_eq!(engine.drawing_mode(), DrawingMode::Live);
}
