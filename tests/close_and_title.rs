//! Closing the window with close-request callbacks, and changing the window title at run time.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::{CloseDecision, Engine};
use pushrod::event::Event;
use pushrod::event::{EngineEvent, EngineEventKind};
use pushrod::geometry::size;
use pushrod::input::InputEvent;

#[test]
fn without_a_close_callback_closing_stops_the_engine() {
    let mut engine: Engine<Vec<String>> = Engine::new(size(100, 100), 30);
    let mut log = Vec::new();

    engine.on_event(|log, _ui, event| log.push(format!("{event:?}")));
    engine.dispatch(InputEvent::Quit, &mut log);

    assert!(!engine.is_running());
    assert!(!log.iter().any(|e| e.contains("CloseRequested")));
}

#[test]
fn a_close_callback_can_keep_the_window_open() {
    let mut engine: Engine<u32> = Engine::new(size(100, 100), 30);
    let mut asked = 0;

    engine.on_close_request(|asked, _ui| {
        *asked += 1;
        CloseDecision::Stay
    });
    engine.dispatch(InputEvent::Quit, &mut asked);
    engine.dispatch(InputEvent::Quit, &mut asked);

    assert_eq!(asked, 2, "each close asks the callback");
    assert!(engine.is_running(), "the callback did not shut down");
}

#[test]
fn a_close_callback_that_allows_it_closes_the_window() {
    let mut engine: Engine<bool> = Engine::new(size(100, 100), 30);

    engine.on_close_request(|unsaved, _ui| {
        if *unsaved {
            CloseDecision::Stay
        } else {
            CloseDecision::Close
        }
    });

    engine.dispatch(InputEvent::Quit, &mut true);
    assert!(engine.is_running());

    engine.dispatch(InputEvent::Quit, &mut false);
    assert!(!engine.is_running());
}

#[test]
fn close_requested_reaches_the_event_callbacks_after_the_close_callbacks() {
    let mut engine: Engine<Vec<&'static str>> = Engine::new(size(100, 100), 30);
    let mut log = Vec::new();

    engine.on_close_request(|log, _ui| {
        log.push("close");
        CloseDecision::Close
    });
    engine.on_event(|log, _ui, event| {
        if matches!(event, Event::CloseRequested) {
            log.push("event");
        }
    });
    engine.dispatch(InputEvent::Quit, &mut log);

    assert_eq!(log, ["close", "event"]);
}

#[test]
fn the_title_reaches_the_backend_once_per_change() {
    let mut engine: Engine<()> = Engine::new(size(100, 100), 30);
    let mut backend = HeadlessBackend::new(size(100, 100));

    assert_eq!(engine.window_title(), None);

    engine.set_window_title("Notes — draft.txt *");
    assert_eq!(engine.window_title(), Some("Notes — draft.txt *"));

    // The empty script closes the window after one pass, which hands the title on.
    engine.run(&mut backend, ());
    assert_eq!(backend.title.as_deref(), Some("Notes — draft.txt *"));

    // The same title again is not sent again.
    backend.title = None;
    engine.set_window_title("Notes — draft.txt *");
    engine.run(&mut backend, ());
    assert_eq!(backend.title, None);
}

#[test]
fn a_callback_can_change_the_title() {
    let mut engine: Engine<u32> = Engine::new(size(100, 100), 30);
    let mut backend = HeadlessBackend::new(size(100, 100));

    // The first close request changes the title and keeps the window open; the second closes it.
    engine.on_close_request(|asked, ui| {
        *asked += 1;

        if *asked == 1 {
            ui.set_window_title("Changed");
            CloseDecision::Stay
        } else {
            CloseDecision::Close
        }
    });

    let asked = engine.run(&mut backend, 0);

    assert_eq!(asked, 2);
    assert_eq!(engine.window_title(), Some("Changed"));
    assert_eq!(backend.title.as_deref(), Some("Changed"));
}

#[test]
fn one_stay_among_the_callbacks_vetoes_and_emits_an_engine_event() {
    let mut engine: Engine<Vec<EngineEventKind>> = Engine::new(size(100, 100), 30);
    let mut seen = Vec::new();

    engine.on_close_request(|_, _| CloseDecision::Close);
    engine.on_close_request(|_, _| CloseDecision::Stay);
    engine.on_engine_event(|seen, _ui, event| {
        if matches!(event, EngineEvent::CloseVetoed) {
            seen.push(event.kind());
        }
    });
    engine.dispatch(InputEvent::Quit, &mut seen);

    assert!(engine.is_running());
    assert_eq!(seen, [EngineEventKind::CloseVetoed]);
}

#[test]
fn quit_bypasses_a_veto() {
    let mut engine: Engine<()> = Engine::new(size(100, 100), 30);

    engine.on_close_request(|_, ui| {
        ui.quit();
        CloseDecision::Stay
    });
    engine.dispatch(InputEvent::Quit, &mut ());

    assert!(!engine.is_running());
}

#[test]
fn on_start_runs_once_before_the_first_event() {
    let mut engine: Engine<Vec<&'static str>> = Engine::new(size(100, 100), 30);
    let mut log = Vec::new();

    engine.on_start(|log, _ui| log.push("start"));
    engine.on_event(|log, _ui, event| {
        if matches!(event, Event::Engine(EngineEvent::Started { .. })) {
            log.push("started");
        }
    });
    engine.dispatch(InputEvent::Exposed, &mut log);
    engine.dispatch(InputEvent::Exposed, &mut log);

    assert_eq!(log, ["start", "started"]);
}

#[test]
fn on_start_runs_before_the_first_frame_of_run() {
    let mut engine: Engine<u32> = Engine::new(size(100, 100), 30);
    let mut backend = HeadlessBackend::new(size(100, 100));

    engine.on_start(|count, _ui| *count += 1);

    assert_eq!(engine.run(&mut backend, 0), 1);
}
