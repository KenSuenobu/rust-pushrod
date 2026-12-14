//! Panic boundaries (issue #456): a panic in an application callback reaches the caller of
//! `Engine::run` as an ordinary panic, whichever kind of dispatch ran the callback.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::controllers::{ClickController, ControllerEvent};
use pushrod::engine::Engine;
use pushrod::event::{Event, EventCtx, Propagation};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::paint::{self, Painter};
use pushrod::widget::{Widget, WidgetCore};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

/// A clickable square that emits `Event::Clicked`.
struct Pad {
    core: WidgetCore,
}

impl Pad {
    /// Creates a pad at the window's origin.
    fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(20, 20));

        core.add_controller(ClickController::new());
        Self { core }
    }
}

impl Widget for Pad {
    /// Returns the shared state.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the shared state for modification.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Fills the pad.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, self.get_color());
    }

    /// Turns a click into the widget's own `Clicked` event.
    fn on_controller_event(&mut self, event: &ControllerEvent, ctx: &mut EventCtx) -> Propagation {
        if let ControllerEvent::Clicked { button, count } = event {
            ctx.emit(Event::Clicked {
                id: self.get_id(),
                button: *button,
                count: *count,
            });
        }

        Propagation::Continue
    }
}

/// Clicks the pad, then closes the window.
fn click(backend: &mut HeadlessBackend) {
    for kind in 0..2 {
        let (position, button, clicks) = (point(5, 5), MouseButton::Left, 1);

        backend.push_event(if kind == 0 {
            InputEvent::MouseDown {
                position,
                button,
                clicks,
            }
        } else {
            InputEvent::MouseUp {
                position,
                button,
                clicks,
            }
        });
    }

    backend.end_batch();
    backend.push_event(InputEvent::Quit);
}

/// Runs `engine` on a headless backend, and returns what the panic carried, as text.
///
/// # Arguments
///
/// * `engine` - The engine whose callbacks panic with the message `"app panic"`.
/// * `script` - Queues the input the backend delivers.
///
/// # Returns
///
/// The panic message, or `None` if `run` returned normally.
fn panic_from_run(
    engine: &mut Engine<()>,
    script: impl FnOnce(&mut HeadlessBackend),
) -> Option<String> {
    let mut backend = HeadlessBackend::new(size(100, 100));

    script(&mut backend);

    let result = catch_unwind(AssertUnwindSafe(|| engine.run(&mut backend, ())));

    result.err().map(|payload| {
        payload
            .downcast_ref::<&str>()
            .map(|text| (*text).to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_default()
    })
}

/// Delivers one scale-change event, then closes the window.
fn one_event(backend: &mut HeadlessBackend) {
    backend.push_event(InputEvent::ScaleChanged(1.0));
    backend.end_batch();
    backend.push_event(InputEvent::Quit);
}

/// Delivers an empty batch, so the loop runs its idle callbacks, then closes the window.
fn idle_batch(backend: &mut HeadlessBackend) {
    backend.end_batch();
    backend.push_event(InputEvent::Quit);
}

#[test]
fn a_panic_in_an_event_callback_reaches_run() {
    let mut engine: Engine<()> = Engine::new(size(100, 100), 30);

    engine.add_widget(Pad::new());
    engine.on_event(|_, _, _| panic!("app panic"));

    assert_eq!(
        panic_from_run(&mut engine, click).as_deref(),
        Some("app panic")
    );
}

#[test]
fn a_panic_in_a_close_callback_reaches_run() {
    let mut engine: Engine<()> = Engine::new(size(100, 100), 30);

    engine.on_close_request(|_, _| panic!("app panic"));

    assert_eq!(
        panic_from_run(&mut engine, one_event).as_deref(),
        Some("app panic")
    );
}

#[test]
fn a_panic_in_a_timer_callback_reaches_run() {
    let mut engine: Engine<()> = Engine::new(size(100, 100), 30);

    engine.on_timer(Duration::ZERO, false, |_, _| panic!("app panic"));

    assert_eq!(
        panic_from_run(&mut engine, one_event).as_deref(),
        Some("app panic")
    );
}

#[test]
fn a_panic_in_an_idle_callback_reaches_run() {
    let mut engine: Engine<()> = Engine::new(size(100, 100), 30);

    engine.on_idle(|_, _| panic!("app panic"));

    assert_eq!(
        panic_from_run(&mut engine, idle_batch).as_deref(),
        Some("app panic")
    );
}

#[test]
fn a_panic_in_an_engine_event_callback_reaches_run() {
    let mut engine: Engine<()> = Engine::new(size(100, 100), 30);

    engine.on_engine_event(|_, _, _| panic!("app panic"));
    engine.add_widget(Pad::new());

    assert_eq!(
        panic_from_run(&mut engine, one_event).as_deref(),
        Some("app panic")
    );
}

#[test]
fn a_panic_in_a_click_callback_reaches_run() {
    let mut engine: Engine<()> = Engine::new(size(100, 100), 30);
    let pad = engine.add_widget(Pad::new());

    engine.on_click(pad, |_, _| panic!("app panic"));

    assert_eq!(
        panic_from_run(&mut engine, click).as_deref(),
        Some("app panic")
    );
}
