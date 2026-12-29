//! Callback handles: disconnecting, blocking, unblocking, and scoped blocking.  Everything runs
//! headless through `Engine::dispatch`.

use pushrod::engine::{CallbackId, Engine, Ui};
use pushrod::event::EngineEvent;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_widgets::button::Button;

/// What the callbacks record.
#[derive(Default)]
struct Log {
    /// How many times the first click callback ran.
    first: u32,
    /// How many times the second click callback ran.
    second: u32,
    /// The handle events the engine emitted.
    events: Vec<EngineEvent>,
}

/// An engine with one button at (0, 0), and a listener for the handle events.
fn engine() -> (Engine<Log>, WidgetId) {
    let mut engine: Engine<Log> = Engine::new(size(200, 100), 30);
    let button = engine.add_widget(Button::new("Go").at(0, 0).size(100, 20));

    engine.on_engine_event(|log, _ui, event| {
        if matches!(
            event,
            EngineEvent::CallbackDisconnected { .. }
                | EngineEvent::CallbackBlocked { .. }
                | EngineEvent::CallbackUnblocked { .. }
        ) {
            log.events.push(event.clone());
        }
    });

    (engine, button)
}

/// Clicks the button once.
fn click(engine: &mut Engine<Log>, log: &mut Log) {
    for event in [
        InputEvent::MouseDown {
            position: point(5, 5),
            button: MouseButton::Left,
            clicks: 1,
        },
        InputEvent::MouseUp {
            position: point(5, 5),
            button: MouseButton::Left,
            clicks: 1,
        },
    ] {
        engine.dispatch(event, log);
    }
}

/// Runs `work` once in an idle pass, where `Ui` methods can be called from a test.
fn idle(
    engine: &mut Engine<Log>,
    log: &mut Log,
    work: impl FnOnce(&mut Log, &mut Ui<Log>) + 'static,
) {
    let mut work = Some(work);

    engine.on_idle(move |log, ui| {
        if let Some(work) = work.take() {
            work(log, ui);
        }
    });
    engine.run_idle(log);
}

#[test]
fn disconnect_removes_only_that_callback() {
    let (mut engine, button) = engine();
    let mut log = Log::default();
    let first = engine.on_click(button, |log, _| log.first += 1);

    engine.on_click(button, |log, _| log.second += 1);
    click(&mut engine, &mut log);
    assert_eq!((log.first, log.second), (1, 1));

    assert!(engine.disconnect(first));
    assert!(!engine.disconnect(first));

    click(&mut engine, &mut log);
    assert_eq!((log.first, log.second), (1, 2));

    engine.advance(std::time::Instant::now(), &mut log);
    assert_eq!(
        log.events,
        vec![EngineEvent::CallbackDisconnected { callback: first }]
    );
}

#[test]
fn a_callback_can_disconnect_itself() {
    let (mut engine, button) = engine();
    let mut log = Log::default();
    let own: std::rc::Rc<std::cell::Cell<Option<CallbackId>>> = Default::default();
    let seen = own.clone();

    own.set(Some(engine.on_click(button, move |log, ui| {
        log.first += 1;
        ui.disconnect(seen.get().unwrap());
    })));

    click(&mut engine, &mut log);
    click(&mut engine, &mut log);

    assert_eq!(log.first, 1);
}

#[test]
fn block_suppresses_until_unblock() {
    let (mut engine, button) = engine();
    let mut log = Log::default();
    let handle = engine.on_click(button, |log, _| log.first += 1);

    idle(&mut engine, &mut log, move |_, ui| ui.block(handle));
    click(&mut engine, &mut log);
    click(&mut engine, &mut log);
    assert_eq!(log.first, 0);

    idle(&mut engine, &mut log, move |_, ui| ui.unblock(handle));
    click(&mut engine, &mut log);
    assert_eq!(log.first, 1);

    engine.advance(std::time::Instant::now(), &mut log);
    assert!(
        log.events
            .contains(&EngineEvent::CallbackBlocked { callback: handle })
    );
    assert!(
        log.events
            .contains(&EngineEvent::CallbackUnblocked { callback: handle })
    );
}

#[test]
fn scoped_blocking_restores_state_on_early_return() {
    let (mut engine, button) = engine();
    let mut log = Log::default();
    let handle = engine.on_click(button, |log, _| log.first += 1);

    fn early(ui: &mut Ui<Log>, handle: CallbackId) -> Result<(), ()> {
        ui.blocked(handle, |ui| {
            assert!(ui.is_blocked(handle));
            Err(())?;
            Ok(())
        })
    }

    idle(&mut engine, &mut log, move |_, ui| {
        assert!(early(ui, handle).is_err());
        assert!(!ui.is_blocked(handle));
    });

    click(&mut engine, &mut log);
    assert_eq!(log.first, 1);
}

#[test]
fn scoped_blocking_restores_state_after_a_panic_and_keeps_an_outer_block() {
    let (mut engine, button) = engine();
    let mut log = Log::default();
    let handle = engine.on_click(button, |log, _| log.first += 1);

    idle(&mut engine, &mut log, move |_, ui| {
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            ui.blocked(handle, |_| panic!("work failed"))
        }));

        assert!(outcome.is_err());
        assert!(!ui.is_blocked(handle));

        ui.block(handle);
        ui.blocked(handle, |_| ());
        assert!(ui.is_blocked(handle));
    });

    click(&mut engine, &mut log);
    assert_eq!(log.first, 0);
}
