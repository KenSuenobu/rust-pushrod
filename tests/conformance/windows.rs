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

//! Conformance for `docs/specs/windows.md`: the application and window model.
//!
//! The first tests drive two engines side by side with one shared state; the last ones run them
//! in one application, a `WindowSet` on the headless window system.

use pushrod::engine::{CloseDecision, Engine};
use pushrod::event::{EngineEvent, Event, EventTarget};
use pushrod::geometry::size;
use pushrod::input::InputEvent;
use pushrod::root_widget::RootWidget;
use pushrod::window::headless::HeadlessWindows;
use pushrod::window::{WindowOptions, WindowSet};

/// The fictional application state shared by both windows.
#[derive(Default)]
struct Inventory {
    /// Items counted by either window.
    items: u32,
    /// Notes logged by the callbacks, in order.
    log: Vec<String>,
}

/// A custom event posted through a `Sender`.
struct Restock;

/// Creates one window's engine.
///
/// # Returns
///
/// An engine with a 100 by 100 window.
fn window() -> Engine<Inventory> {
    Engine::new(size(100, 100), 30)
}

/// Spec "Callbacks and shared state": two engines driven with the same state each see the
/// other's changes.
#[test]
fn windows_share_one_application_state() {
    let mut first = window();
    let mut second = window();
    let mut state = Inventory::default();

    first.on_start(|state, _ui| state.items += 1);
    second.on_start(|state, _ui| state.items += 10);
    first.dispatch(InputEvent::Exposed, &mut state);
    second.dispatch(InputEvent::Exposed, &mut state);

    assert_eq!(state.items, 11);
}

/// Spec "Lifecycle": closing one window asks only that window's close-request callbacks, and
/// the other window keeps running.
#[test]
fn close_requests_are_per_window() {
    let mut first = window();
    let mut second = window();
    let mut state = Inventory::default();

    first.on_close_request(|state, _ui| {
        state.log.push("first".into());
        CloseDecision::Close
    });
    second.on_close_request(|state, _ui| {
        state.log.push("second".into());
        CloseDecision::Close
    });
    first.dispatch(InputEvent::Quit, &mut state);

    assert_eq!(state.log, ["first"]);
    assert!(!first.is_running());
    assert!(second.is_running());
}

/// Spec "Lifecycle": one `Stay` keeps the window open and emits `CloseVetoed`.
#[test]
fn one_stay_keeps_the_window_open() {
    let mut engine = window();
    let mut state = Inventory::default();

    engine.on_close_request(|_, _| CloseDecision::Close);
    engine.on_close_request(|_, _| CloseDecision::Stay);
    engine.on_engine_event(|state, _ui, event| {
        if matches!(event, EngineEvent::CloseVetoed) {
            state.log.push("vetoed".into());
        }
    });
    engine.dispatch(InputEvent::Quit, &mut state);

    assert!(engine.is_running());
    assert_eq!(state.log, ["vetoed"]);
}

/// Spec "Lifecycle": `Ui::quit` ends the application without asking the close-request
/// callbacks.
#[test]
fn quit_bypasses_the_close_callbacks() {
    let mut engine = window();
    let mut state = Inventory::default();

    engine.on_close_request(|state, _ui| {
        state.log.push("asked".into());
        CloseDecision::Stay
    });
    engine.on_start(|_, ui| ui.quit());
    engine.dispatch(InputEvent::Exposed, &mut state);

    assert!(!engine.is_running());
    assert!(state.log.is_empty());
}

/// Spec "Lifecycle": `Ui::shutdown` closes the callback's own window only.
#[test]
fn shutdown_closes_only_its_own_window() {
    let mut first = window();
    let mut second = window();
    let mut state = Inventory::default();

    first.on_start(|_, ui| ui.shutdown());
    first.dispatch(InputEvent::Exposed, &mut state);
    second.dispatch(InputEvent::Exposed, &mut state);

    assert!(!first.is_running());
    assert!(second.is_running());
}

/// Spec "How events reach a window": window events carry no window ID.  The patterns name every
/// field, so a new field fails to compile here.
#[test]
fn window_events_carry_no_window_id() {
    /// Describes a window event, naming every field it has.
    fn describe(event: &Event) -> String {
        match event {
            Event::WindowResized { size } => format!("resized {}", size.w),
            Event::WindowFocusChanged { focused } => format!("focus {focused}"),
            Event::CloseRequested => "close".into(),
            _ => "other".into(),
        }
    }

    let mut engine = window();
    let mut state = Inventory::default();

    engine.on_close_request(|_, _| CloseDecision::Stay);
    engine.on_event(|state, _ui, event| {
        if matches!(event, Event::CloseRequested) {
            state.log.push(describe(event));
        }
    });
    engine.dispatch(InputEvent::Quit, &mut state);

    assert_eq!(state.log, ["close"]);
    assert_eq!(
        describe(&Event::WindowResized {
            size: size(120, 90)
        }),
        "resized 120"
    );
    assert_eq!(
        describe(&Event::WindowFocusChanged { focused: true }),
        "focus true"
    );
}

/// Spec "Callbacks and shared state": a `Sender` posts to the engine it came from.
#[test]
fn a_sender_posts_to_its_own_window() {
    let mut first = window();
    let mut second = window();
    let mut state = Inventory::default();

    first.on_custom::<Restock, _>(|state, _ui, _source, _payload| state.log.push("first".into()));
    second.on_custom::<Restock, _>(|state, _ui, _source, _payload| state.log.push("second".into()));
    first.sender().post(EventTarget::ApplicationOnly, Restock);
    first.dispatch(InputEvent::Wake, &mut state);
    second.dispatch(InputEvent::Wake, &mut state);

    assert_eq!(state.log, ["first"]);
}

/// Spec "Modal dialogs": a modal dialog makes only its own window inert.
#[test]
fn a_modal_dialog_belongs_to_its_window() {
    let mut first = window();
    let mut second = window();
    let mut state = Inventory::default();
    let dialog = first.add_widget(RootWidget::new(size(50, 50)));

    first.on_start(move |_, ui| ui.open_modal(dialog, |_, _, _| {}).unwrap());
    first.dispatch(InputEvent::Exposed, &mut state);
    second.dispatch(InputEvent::Exposed, &mut state);

    assert_eq!(first.widgets().top_modal(), Some(dialog));
    assert!(first.widgets().is_inert(0));
    assert_eq!(second.widgets().top_modal(), None);
    assert!(!second.widgets().is_inert(0));
}

/// Returns the options of a window made by [`window`].
fn options(title: &str) -> WindowOptions {
    WindowOptions::new(title, size(100, 100))
}

/// Spec "Callbacks and shared state": a window opened from a callback appears after the callback
/// returns, with the ID the callback was given, and shares the state.
#[test]
fn a_callback_opens_a_window_that_shares_the_state() {
    let mut app = WindowSet::new(HeadlessWindows::new(), Inventory::default());
    let mut first = window();

    first.on_start(|state, ui| {
        let mut second = window();

        second.on_start(|state, ui| state.log.push(format!("second is {}", ui.window())));

        let id = ui.app().open_window(second, options("Second"));

        state.log.push(format!("asked for {id}"));
    });

    let first = app.open_window(first, options("First")).unwrap();

    app.step();

    let ids: Vec<_> = app.windows().iter().map(|window| window.id()).collect();

    assert_eq!(ids.len(), 2);
    assert_eq!(ids[0], first);
    assert_eq!(
        app.state().log,
        [
            format!("asked for {}", ids[1]),
            format!("second is {}", ids[1])
        ]
    );
}

/// Spec "Lifecycle": the application ends when its last window closes, not before, and each
/// window's last event is `WindowClosed`.
#[test]
fn the_application_ends_with_its_last_window() {
    let mut app = WindowSet::new(HeadlessWindows::new(), Inventory::default());
    let ids = ["first", "second"].map(|name| {
        let mut engine = window();

        engine.on_engine_event(move |state: &mut Inventory, _ui, event| {
            state.log.push(format!("{name} {:?}", event.kind()));
        });
        app.open_window(engine, options(name)).unwrap()
    });

    app.backend(ids[0]).unwrap().push_event(InputEvent::Quit);
    assert!(app.step());
    assert_eq!(
        app.state().log.last().map(String::as_str),
        Some("first WindowClosed")
    );

    app.backend(ids[1]).unwrap().push_event(InputEvent::Quit);
    assert!(!app.step());
    assert_eq!(
        app.state().log.last().map(String::as_str),
        Some("second WindowClosed")
    );
}

/// Spec "How events reach a window": the event-loop style returns the window with the event.
#[test]
fn the_event_loop_style_names_the_window() {
    let mut app = WindowSet::new(HeadlessWindows::new(), Inventory::default());
    let mut opened = Vec::new();
    let ids = ["First", "Second"].map(|name| app.open_window(window(), options(name)).unwrap());

    for id in ids {
        app.backend(id).unwrap().push_event(InputEvent::Quit);
    }

    while let Some((id, event)) = app.next_event() {
        if matches!(event, Event::Engine(EngineEvent::WindowOpened)) {
            opened.push(id);
        }
    }

    assert_eq!(opened, ids);
}

/// Spec "The model": opening a window doesn't reset the shared locale, and a change reaches every
/// window.
#[test]
fn the_locale_reaches_every_window() {
    let mut app = WindowSet::new(HeadlessWindows::new(), Inventory::default());
    let mut first = window();

    first.on_start(|_, ui| assert!(ui.set_locale("de-DE").unwrap()));

    for engine in [first, window()] {
        let mut engine = engine;

        engine.on_engine_event(|state: &mut Inventory, _ui, event| {
            if matches!(event, EngineEvent::LocaleChanged { .. }) {
                state.items += 1;
            }
        });
        app.open_window(engine, options("Window")).unwrap();
    }

    app.step();
    app.open_window(window(), options("Third")).unwrap();
    app.step();

    assert_eq!(app.state().items, 2, "each window heard of it once");
    assert_eq!(pushrod::locale::current().tag(), "de-DE");
}

/// Spec "Modal dialogs": a dialog in its own window makes its parent inert and closes with it.
#[test]
fn a_dialog_window_belongs_to_its_parent() {
    let mut app = WindowSet::new(HeadlessWindows::new(), Inventory::default());
    let parent = app.open_window(window(), options("Parent")).unwrap();
    let dialog = app
        .open_window(window(), options("Dialog").with_parent(parent))
        .unwrap();

    app.backend(parent).unwrap().push_event(InputEvent::Quit);
    assert!(app.step());
    assert!(app.window(parent).is_some(), "the parent is inert");
    assert!(app.backend(dialog).unwrap().raised > 0);

    app.engine(parent).unwrap().shutdown();
    assert!(!app.step());
}
