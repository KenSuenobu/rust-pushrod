// Touch and trackpad gestures through the engine (#472): how fingers are routed, when a touch
// is a click, the engine events, the reduced-motion setting, and gestures recorded and replayed
// headless.

use pushrod::controllers::ControllerEvent;
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, Event, EventCtx, EventMask, Propagation, TouchGesture};
use pushrod::geometry::{Point, point, size, vector};
use pushrod::input::gestures::{GestureController, GestureRecording, KineticScroller};
use pushrod::input::{InputEvent, TouchDevice, TouchPhase};
use pushrod::paint::Painter;
use pushrod::widget::{Widget, WidgetCore, WidgetId};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_millis(16);

/// What the probe saw.
#[derive(Default)]
struct Seen {
    /// Every touch, as `(phase, finger)`.
    touches: Vec<(TouchPhase, u64)>,
    /// Every press and release.
    buttons: Vec<&'static str>,
    /// Every gesture its controller reported.
    gestures: Vec<ControllerEvent>,
    /// The reduced-motion setting, as of each event.
    reduced: Vec<bool>,
    /// How far its kinetic scroller moved it.
    scrolled: f32,
}

/// A widget with a gesture controller and a kinetic scroller that records what it receives.
struct Probe {
    core: WidgetCore,
    seen: Rc<RefCell<Seen>>,
    kinetic: KineticScroller,
}

impl Widget for Probe {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, _p: &mut dyn Painter) {}

    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        {
            let mut seen = self.seen.borrow_mut();

            seen.reduced.push(ctx.reduced_motion());

            match event {
                Event::Touch { phase, finger, .. } => seen.touches.push((*phase, *finger)),
                Event::PointerPressed { .. } => seen.buttons.push("pressed"),
                Event::PointerReleased { .. } => seen.buttons.push("released"),
                _ => {}
            }
        }

        let moved = match event {
            Event::Scrolled { precise, .. } => {
                let pixels = vector(0.0, -precise.y * 10.0);

                self.kinetic.scrolled(pixels);
                Some(pixels)
            }
            Event::Touch { .. } => self.kinetic.touch(event),
            Event::Tick { elapsed } => self.kinetic.tick(*elapsed, ctx.reduced_motion()),
            _ => None,
        };

        if let Some(pixels) = moved {
            self.seen.borrow_mut().scrolled += pixels.y;
        }

        if self.kinetic.is_active() {
            ctx.request_animation();
        }

        self.feed_controllers(event, ctx)
    }

    fn on_controller_event(&mut self, event: &ControllerEvent, _ctx: &mut EventCtx) -> Propagation {
        self.seen.borrow_mut().gestures.push(event.clone());
        Propagation::Continue
    }
}

/// An engine, its probe, what the probe saw, and the engine events it emitted.
type Setup = (
    Engine<Vec<EngineEvent>>,
    WidgetId,
    Rc<RefCell<Seen>>,
    Vec<EngineEvent>,
);

/// An engine with a 200 x 200 probe at 50,50, and the engine events it emitted.
fn setup() -> Setup {
    let mut engine: Engine<Vec<EngineEvent>> = Engine::new(size(400, 400), 60);
    let seen = Rc::new(RefCell::new(Seen::default()));
    let mut core = WidgetCore::new(point(50, 50), size(200, 200));

    core.set_event_mask(EventMask::POINTER_BUTTONS | EventMask::SCROLL);
    core.add_controller(GestureController::with_long_press_delay(
        Duration::from_millis(100),
    ));

    let id = engine.widgets().add(Box::new(Probe {
        core,
        seen: seen.clone(),
        kinetic: KineticScroller::default(),
    }));

    engine.on_engine_event(|log: &mut Vec<EngineEvent>, _, event| log.push(event.clone()));

    (engine, id, seen, Vec::new())
}

fn touch(finger: u64, phase: TouchPhase, x: i32, y: i32) -> InputEvent {
    InputEvent::Touch {
        finger,
        phase,
        position: point(x, y),
        device: TouchDevice::Direct,
    }
}

fn recognized(log: &[EngineEvent]) -> Vec<TouchGesture> {
    log.iter()
        .filter_map(|e| match e {
            EngineEvent::TouchRecognized { gesture, .. } => Some(*gesture),
            _ => None,
        })
        .collect()
}

#[test]
fn a_tap_reaches_the_widget_as_touches_then_a_click() {
    let (mut engine, id, seen, mut log) = setup();

    engine.dispatch(touch(1, TouchPhase::Down, 100, 100), &mut log);
    engine.dispatch(touch(1, TouchPhase::Moved, 103, 102), &mut log);
    engine.dispatch(touch(1, TouchPhase::Up, 103, 102), &mut log);

    let seen = seen.borrow();

    assert_eq!(
        seen.touches,
        vec![
            (TouchPhase::Down, 1),
            (TouchPhase::Moved, 1),
            (TouchPhase::Up, 1)
        ]
    );
    assert_eq!(seen.buttons, vec!["pressed", "released"]);
    assert_eq!(recognized(&log), vec![TouchGesture::Tap]);
    assert!(log.iter().any(|e| matches!(e,
        EngineEvent::TouchRecognized { target, .. } if *target == id)));
}

#[test]
fn a_drag_is_no_click_so_a_list_scrolls_instead_of_selecting() {
    let (mut engine, _, seen, mut log) = setup();

    engine.dispatch(touch(1, TouchPhase::Down, 100, 200), &mut log);
    engine.dispatch(touch(1, TouchPhase::Moved, 100, 150), &mut log);
    engine.dispatch(touch(1, TouchPhase::Up, 100, 150), &mut log);

    assert!(seen.borrow().buttons.is_empty());
    assert_eq!(recognized(&log), vec![TouchGesture::Drag]);
    assert!(seen.borrow().scrolled > 0.0);
}

#[test]
fn every_finger_goes_to_the_widget_under_the_first() {
    let (mut engine, _, seen, mut log) = setup();

    engine.dispatch(touch(1, TouchPhase::Down, 100, 100), &mut log);
    // Outside the probe, but part of the same touch.
    engine.dispatch(touch(2, TouchPhase::Down, 380, 380), &mut log);
    engine.dispatch(touch(2, TouchPhase::Up, 380, 380), &mut log);
    engine.dispatch(touch(1, TouchPhase::Up, 100, 100), &mut log);
    // A finger the engine never saw touch down.
    engine.dispatch(touch(9, TouchPhase::Moved, 100, 100), &mut log);

    assert_eq!(seen.borrow().touches.len(), 4);
    assert!(seen.borrow().buttons.is_empty());
    assert_eq!(recognized(&log), vec![TouchGesture::MultiFinger]);
}

#[test]
fn trackpad_touches_go_under_the_pointer_and_never_click() {
    let (mut engine, _, seen, mut log) = setup();
    let pad = |phase| InputEvent::Touch {
        finger: 1,
        phase,
        position: point(390, 390),
        device: TouchDevice::Indirect,
    };

    engine.dispatch(
        InputEvent::MouseMove {
            position: point(60, 60),
        },
        &mut log,
    );
    engine.dispatch(pad(TouchPhase::Down), &mut log);
    engine.dispatch(pad(TouchPhase::Up), &mut log);

    assert_eq!(seen.borrow().touches.len(), 2);
    assert!(seen.borrow().buttons.is_empty());
    assert!(recognized(&log).is_empty());
}

#[test]
fn a_replayed_pinch_zooms_around_its_center() {
    let (mut engine, _, seen, mut log) = setup();
    let pinch = GestureRecording::pinch(point(150, 120), 40, 160, 8, FRAME);

    pinch.replay(&mut engine, &mut log, Instant::now());

    let seen = seen.borrow();
    let mut zoom = 1.0;
    let mut centers = Vec::new();

    for gesture in &seen.gestures {
        if let ControllerEvent::Pinch { scale, center } = gesture {
            zoom *= scale;
            centers.push(*center);
        }
    }

    // The fingers move one at a time, so the midpoint wobbles a little between them, and comes
    // back to the center once both have moved.
    assert!((zoom - 4.0).abs() < 1e-3, "{zoom}");
    assert!(
        centers
            .iter()
            .all(|c| c.y == 120 && (c.x - 150).abs() <= 15)
    );
    assert_eq!(centers.last(), Some(&point(150, 120)));
    assert_eq!(recognized(&log), vec![TouchGesture::MultiFinger]);
}

#[test]
fn a_saved_recording_replays_the_same_way() {
    let flick = GestureRecording::flick(point(150, 240), point(0, -150), 5, FRAME);
    let loaded = GestureRecording::parse(&flick.to_text()).expect("recording");
    let run = |recording: &GestureRecording| {
        let (mut engine, _, seen, mut log) = setup();
        let end = recording.replay(&mut engine, &mut log, Instant::now());

        // Let it coast to a stop.
        for frame in 1..=200 {
            engine.advance(end + FRAME * frame, &mut log);
        }

        seen.borrow().scrolled
    };
    let original = run(&flick);

    assert!(
        original > 150.0,
        "a flick coasts past where the finger lifted: {original}"
    );
    // A tolerance, because Miri varies the last bits of some float results from run to run.
    let replayed = run(&loaded);

    assert!(
        (replayed - original).abs() < 0.01,
        "{replayed} is not {original}"
    );
}

#[test]
fn a_long_press_through_the_engine() {
    let (mut engine, _, seen, mut log) = setup();
    let start = Instant::now();

    engine.advance(start, &mut log);
    engine.dispatch(touch(1, TouchPhase::Down, 100, 100), &mut log);

    for frame in 1..=8 {
        engine.advance(start + FRAME * frame, &mut log);
    }

    assert!(seen.borrow().gestures.iter().any(|g| matches!(g,
        ControllerEvent::LongPress { position } if *position == point(100, 100))));
}

#[test]
fn reduced_motion_is_an_engine_setting_widgets_can_read() {
    let (mut engine, _, seen, mut log) = setup();

    assert!(!engine.reduced_motion());
    assert!(engine.set_reduced_motion(true));
    assert!(!engine.set_reduced_motion(true));

    engine.dispatch(
        InputEvent::MouseMove {
            position: point(60, 60),
        },
        &mut log,
    );
    engine.dispatch(InputEvent::wheel(Point { x: 0, y: -1 }), &mut log);

    assert_eq!(seen.borrow().reduced.last(), Some(&true));
    assert_eq!(
        log.iter()
            .filter(|e| matches!(e, EngineEvent::ReducedMotionChanged { reduced: true }))
            .count(),
        1
    );
}

#[test]
fn reduced_motion_stops_a_trackpad_flick_from_coasting() {
    let flick = GestureRecording::trackpad_flick(point(100, 100), vector(0.0, -2.0), 5, FRAME);
    let run = |reduced: bool| {
        let (mut engine, _, seen, mut log) = setup();

        engine.set_reduced_motion(reduced);

        let end = flick.replay(&mut engine, &mut log, Instant::now());

        for frame in 1..=200 {
            engine.advance(end + FRAME * frame, &mut log);
        }

        seen.borrow().scrolled
    };

    // Five scrolls of 20 pixels each, and then coasting only while motion is not reduced.
    assert_eq!(run(true), 100.0);
    assert!(run(false) > 150.0);
}
