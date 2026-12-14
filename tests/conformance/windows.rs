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
//! Pushrod 1.0 runs one window per engine, so these tests drive two engines side by side with one
//! shared state, the way an application with two windows will.

use pushrod::engine::{CloseDecision, Engine};
use pushrod::event::{EngineEvent, Event, EventTarget};
use pushrod::geometry::size;
use pushrod::input::InputEvent;
use pushrod::root_widget::RootWidget;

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
