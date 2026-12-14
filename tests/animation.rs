// Animation Tests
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

//! Tests for property animation (`Ui::animate`, `Engine::set_reduced_motion`).  The clock is
//! driven with `Engine::advance`, so nothing here waits.

use pushrod::animation::{AnimationId, DEFAULT_DURATION, Easing};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::error::Error;
use pushrod::event::{EngineEvent, Event};
use pushrod::geometry::size;
use pushrod::root_widget::RootWidget;
use pushrod::widget::WidgetId;
use std::time::{Duration, Instant};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// What the engine-event callback saw: `"started <widget> <property>"` and
/// `"finished <widget> <property> <cancelled>"`.
type Log = Vec<String>;

/// An engine with one 100 by 50 widget at the origin, logging the animation events.
fn engine() -> (Engine<Log>, WidgetId) {
    let mut engine: Engine<Log> = Engine::new(size(400, 300), 30);
    let id = engine.add_widget(RootWidget::new(size(100, 50)));

    engine.on_engine_event(|log, _ui, event| match event {
        EngineEvent::AnimationStarted { id, property, .. } => {
            log.push(format!("started {id} {property}"));
        }
        EngineEvent::AnimationFinished {
            id,
            property,
            cancelled,
            ..
        } => log.push(format!("finished {id} {property} {cancelled}")),
        _ => {}
    });

    (engine, id)
}

/// Returns a widget's width.
fn width(engine: &mut Engine<Log>, id: WidgetId) -> u32 {
    engine.widgets().get(id).unwrap().get_size().w
}

#[test]
fn a_width_animates_along_its_easing_and_arrives_on_time() {
    let (mut engine, id) = engine();
    let mut log = Log::new();
    let t0 = Instant::now();

    engine
        .animate(id, "width", 200.0, ms(100), Easing::Linear)
        .unwrap();
    engine.advance(t0, &mut log);

    assert_eq!(width(&mut engine, id), 100);

    engine.advance(t0 + ms(25), &mut log);
    assert_eq!(width(&mut engine, id), 125);

    engine.advance(t0 + ms(50), &mut log);
    assert_eq!(width(&mut engine, id), 150);
    assert!(engine.widgets().is_animating());

    engine.advance(t0 + ms(100), &mut log);
    assert_eq!(width(&mut engine, id), 200);
    assert!(!engine.widgets().is_animating());
    assert_eq!(
        log,
        vec![
            format!("started {id} width"),
            format!("finished {id} width false")
        ]
    );
}

#[test]
fn each_frame_invalidates_only_the_animated_widget() {
    let (mut engine, id) = engine();
    let other = engine.add_widget(RootWidget::new(size(20, 20)));
    let mut backend = HeadlessBackend::new(size(400, 300));
    let mut log = Log::new();
    let t0 = Instant::now();

    engine.widgets().draw_loop(&mut backend);
    engine
        .animate(id, "x", 80.0, ms(100), Easing::EaseOut)
        .unwrap();
    engine.advance(t0, &mut log);
    engine.advance(t0 + ms(40), &mut log);

    assert!(
        engine
            .widgets()
            .get(other)
            .unwrap()
            .invalidation()
            .is_none()
    );
    assert!(engine.widgets().get(id).unwrap().get_origin().x > 0);
}

#[test]
fn cancelling_stops_at_the_current_value() {
    let (mut engine, id) = engine();
    let mut log = Log::new();
    let t0 = Instant::now();
    let animation = engine
        .animate(id, "width", 300.0, ms(100), Easing::Linear)
        .unwrap();

    engine.advance(t0, &mut log);
    engine.advance(t0 + ms(50), &mut log);

    assert!(engine.cancel_animation(animation));
    assert!(!engine.cancel_animation(animation));

    engine.advance(t0 + ms(100), &mut log);

    assert_eq!(width(&mut engine, id), 200);
    assert_eq!(log.last().unwrap(), &format!("finished {id} width true"));
}

#[test]
fn a_callback_animates_and_cancels_through_ui() {
    let (mut engine, id) = engine();
    let mut log = Log::new();
    let started: std::rc::Rc<std::cell::Cell<Option<AnimationId>>> = Default::default();
    let handle = started.clone();

    engine.on_idle(move |_log, ui| {
        if handle.get().is_none() {
            handle.set(Some(
                ui.animate(id, "y", 30.0, DEFAULT_DURATION, Easing::EaseInOut)
                    .unwrap(),
            ));
        }
    });
    engine.run_idle(&mut log);

    let animation = started.get().unwrap();

    assert!(engine.widgets().is_animation_running(animation));
    assert!(engine.widgets().cancel_animation(animation));
    assert!(!engine.widgets().is_animation_running(animation));
}

#[test]
fn a_new_animation_of_the_same_property_replaces_the_running_one() {
    let (mut engine, id) = engine();
    let mut log = Log::new();
    let t0 = Instant::now();
    let first = engine
        .animate(id, "width", 300.0, ms(100), Easing::Linear)
        .unwrap();

    engine.advance(t0, &mut log);
    engine.advance(t0 + ms(50), &mut log);

    let second = engine
        .animate(id, "width", 100.0, ms(100), Easing::Linear)
        .unwrap();

    assert_ne!(first, second);
    assert!(!engine.widgets().is_animation_running(first));

    // The second starts from 200, where the first had reached.
    engine.advance(t0 + ms(60), &mut log);
    engine.advance(t0 + ms(110), &mut log);
    assert_eq!(width(&mut engine, id), 150);

    engine.advance(t0 + ms(160), &mut log);
    assert_eq!(width(&mut engine, id), 100);
    engine.run_idle(&mut log);
    assert_eq!(
        log,
        vec![
            format!("started {id} width"),
            format!("finished {id} width true"),
            format!("started {id} width"),
            format!("finished {id} width false"),
        ]
    );
}

#[test]
fn with_reduced_motion_the_value_jumps_and_both_events_fire() {
    let (mut engine, id) = engine();
    let mut log = Log::new();

    assert!(!engine.reduced_motion());
    engine.set_reduced_motion(true);
    assert!(engine.reduced_motion());

    engine
        .animate(id, "width", 180.0, DEFAULT_DURATION, Easing::EaseOut)
        .unwrap();

    assert_eq!(width(&mut engine, id), 180);
    assert!(!engine.widgets().is_animating());

    engine.run_idle(&mut log);
    assert_eq!(
        log,
        vec![
            format!("started {id} width"),
            format!("finished {id} width false")
        ]
    );
}

#[test]
fn turning_reduced_motion_on_finishes_running_animations() {
    let (mut engine, id) = engine();
    let mut log = Log::new();

    engine
        .animate(id, "height", 120.0, DEFAULT_DURATION, Easing::EaseOut)
        .unwrap();
    engine.advance(Instant::now(), &mut log);
    engine.set_reduced_motion(true);

    assert_eq!(engine.widgets().get(id).unwrap().get_size().h, 120);
    assert!(!engine.widgets().is_animating());
}

#[test]
fn removing_the_widget_stops_its_animation_cleanly() {
    let (mut engine, id) = engine();
    let mut log = Log::new();
    let t0 = Instant::now();

    engine
        .animate(id, "width", 300.0, ms(100), Easing::Linear)
        .unwrap();
    engine.advance(t0, &mut log);
    engine.widgets().remove(id).unwrap();
    engine.advance(t0 + ms(50), &mut log);

    assert!(!engine.widgets().is_animating());
    assert_eq!(log.last().unwrap(), &format!("finished {id} width true"));
}

#[test]
fn only_numeric_properties_of_existing_widgets_animate() {
    let (mut engine, id) = engine();

    assert_eq!(
        engine.animate(99, "x", 1.0, ms(10), Easing::Linear),
        Err(Error::UnknownWidget { id: 99 })
    );
    assert!(matches!(
        engine.animate(id, "nothing", 1.0, ms(10), Easing::Linear),
        Err(Error::Property { .. })
    ));
    assert!(matches!(
        engine.animate(id, "hidden", 1.0, ms(10), Easing::Linear),
        Err(Error::Property { .. })
    ));
    assert!(matches!(
        engine.animate(id, "x", f64::NAN, ms(10), Easing::Linear),
        Err(Error::Property { .. })
    ));
    assert!(!engine.widgets().is_animating());
}

#[test]
fn a_zero_duration_finishes_at_once() {
    let (mut engine, id) = engine();

    engine
        .animate(id, "width", 10.0, Duration::ZERO, Easing::Linear)
        .unwrap();

    assert_eq!(width(&mut engine, id), 10);
    assert!(!engine.widgets().is_animating());
}

#[test]
fn widgets_ask_for_animations_through_the_event_context() {
    use pushrod::event::{EventCtx, EventMask, Propagation};
    use pushrod::input::InputEvent;
    use pushrod::paint::Painter;
    use pushrod::widget::{Widget, WidgetCore};

    /// Grows to 200 pixels wide when a key is pressed while it has the focus.
    #[derive(Debug)]
    struct Grower {
        core: WidgetCore,
    }

    impl Widget for Grower {
        fn core(&self) -> &WidgetCore {
            &self.core
        }

        fn core_mut(&mut self) -> &mut WidgetCore {
            &mut self.core
        }

        fn paint(&self, _p: &mut dyn Painter) {}

        fn is_focusable(&self) -> bool {
            true
        }

        fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
            if matches!(event, Event::KeyPressed { .. }) {
                ctx.animate(self.get_id(), "width", 200.0, ms(100), Easing::Linear);
                // A bad request is dropped, not fatal.
                ctx.animate(self.get_id(), "nothing", 1.0, ms(100), Easing::Linear);
            }

            Propagation::Continue
        }
    }

    let (mut engine, _) = engine();
    let mut core = WidgetCore::new(pushrod::geometry::point(0, 0), size(50, 20));

    core.set_event_mask(EventMask::ALL);

    let grower = engine.add_widget(Grower { core });
    let mut log = Log::new();
    let t0 = Instant::now();

    assert!(engine.widgets().set_focus(grower));
    engine.dispatch(
        InputEvent::KeyDown {
            key: pushrod::input::Key::Char('g'),
            modifiers: pushrod::input::Modifiers::empty(),
            repeat: false,
        },
        &mut log,
    );

    assert!(engine.widgets().is_animating());

    engine.advance(t0, &mut log);
    engine.advance(t0 + ms(100), &mut log);

    assert_eq!(width(&mut engine, grower), 200);
}

#[test]
fn reduced_motion_is_one_setting_for_animations_and_gestures() {
    let (mut engine, id) = engine();

    engine
        .animate(id, "x", 100.0, DEFAULT_DURATION, Easing::Linear)
        .unwrap();

    assert!(engine.set_reduced_motion(true));
    assert!(!engine.set_reduced_motion(true));
    assert!(engine.widgets().reduced_motion());
    assert!(!engine.widgets().is_animating());
}
