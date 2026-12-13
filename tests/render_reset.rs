//! Recovering from GPU resets (issue #452), on the headless backend: a render-targets reset
//! repaints every `Widget` into the textures it already has, a device reset forgets every texture
//! without destroying it and repaints into new ones, and applications receive
//! `EngineEvent::RenderReset` either way, whatever the event mask.

use pushrod::backend::Backend;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, EngineEventKind, EventMask};
use pushrod::geometry::size;
use pushrod::input::InputEvent;
use pushrod::root_widget::RootWidget;
use pushrod::widget::{ROOT_WIDGET_ID, WidgetId};
use std::collections::BTreeSet;

/// Builds a 200x100 window with two child `Widget`s, records its engine events, and paints the
/// first frame.
///
/// # Returns
///
/// The engine, the backend it painted with, and every `Widget`'s ID (the root's included).
fn window() -> (Engine<Vec<EngineEvent>>, HeadlessBackend, Vec<WidgetId>) {
    let mut engine: Engine<Vec<EngineEvent>> = Engine::new(size(200, 100), 30);
    let first = engine.add_widget(RootWidget::new(size(100, 20)));
    let second = engine.add_widget(RootWidget::new(size(50, 40)));
    let mut backend = HeadlessBackend::new(size(200, 100));

    engine.on_engine_event(|log, _ui, event| log.push(event.clone()));
    engine.widgets().draw_loop(&mut backend);

    (engine, backend, vec![ROOT_WIDGET_ID, first, second])
}

/// Delivers everything the backend has queued to the engine.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `backend` - The backend whose queued events are delivered.
/// * `log` - The engine events the application received.
fn deliver(
    engine: &mut Engine<Vec<EngineEvent>>,
    backend: &mut HeadlessBackend,
    log: &mut Vec<EngineEvent>,
) {
    for event in backend.poll_events(None) {
        engine.dispatch(event, log);
    }
}

/// Draws one frame and returns the `Widget`s painted into their textures for it.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `backend` - The backend to draw with.
///
/// # Returns
///
/// The IDs of the `Widget`s painted.
fn painted_next_frame(
    engine: &mut Engine<Vec<EngineEvent>>,
    backend: &mut HeadlessBackend,
) -> BTreeSet<WidgetId> {
    let before = backend.painted.len();

    assert!(engine.widgets().draw_loop(backend));

    backend.painted[before..]
        .iter()
        .map(|(id, _)| *id)
        .collect()
}

/// Picks the GPU resets out of the engine events the application received.
///
/// # Arguments
///
/// * `log` - The engine events, in order.
///
/// # Returns
///
/// The `device` flag of each `EngineEvent::RenderReset`, in order.
fn resets(log: &[EngineEvent]) -> Vec<bool> {
    log.iter()
        .filter_map(|event| match event {
            EngineEvent::RenderReset { device } => Some(*device),
            _ => None,
        })
        .collect()
}

/// Checks that every pretend texture is accounted for: created ones are live, destroyed, or
/// forgotten.
///
/// # Arguments
///
/// * `backend` - The backend to check.
fn assert_no_leak(backend: &HeadlessBackend) {
    assert_eq!(
        backend.textures_created,
        backend.live_textures() + backend.textures_destroyed + backend.textures_forgotten
    );
}

#[test]
fn a_targets_reset_repaints_every_widget_into_the_same_textures() {
    let (mut engine, mut backend, ids) = window();
    let mut log = Vec::new();
    let created = backend.textures_created;

    // Nothing is invalidated, so nothing is painted.
    assert!(!engine.widgets().draw_loop(&mut backend));

    backend.simulate_render_targets_reset();
    deliver(&mut engine, &mut backend, &mut log);

    assert_eq!(
        painted_next_frame(&mut engine, &mut backend),
        ids.iter().copied().collect()
    );
    assert_eq!(backend.textures_created, created);
    assert_eq!(backend.textures_forgotten, 0);
    assert_eq!(backend.textures_destroyed, 0);
    assert_eq!(resets(&log), vec![false]);
    assert_no_leak(&backend);
}

#[test]
fn a_device_reset_forgets_every_texture_and_repaints_into_new_ones() {
    let (mut engine, mut backend, ids) = window();
    let mut log = Vec::new();

    assert_eq!(backend.live_textures(), ids.len());

    backend.simulate_render_device_reset();

    // The textures are forgotten before the event arrives, and none is destroyed.
    assert_eq!(backend.live_textures(), 0);
    assert_eq!(backend.textures_forgotten, ids.len());
    assert_eq!(backend.textures_destroyed, 0);

    deliver(&mut engine, &mut backend, &mut log);

    assert_eq!(
        painted_next_frame(&mut engine, &mut backend),
        ids.iter().copied().collect()
    );
    assert_eq!(backend.live_textures(), ids.len());
    assert_eq!(backend.textures_created, ids.len() * 2);
    assert_eq!(backend.textures_destroyed, 0);
    assert_eq!(resets(&log), vec![true]);
    assert_no_leak(&backend);

    // Repeated resets keep every texture accounted for.
    for _ in 0..3 {
        backend.simulate_render_device_reset();
        deliver(&mut engine, &mut backend, &mut log);
        painted_next_frame(&mut engine, &mut backend);
    }

    assert_eq!(backend.live_textures(), ids.len());
    assert_eq!(backend.textures_destroyed, 0);
    assert_no_leak(&backend);
}

#[test]
fn resets_are_handled_whatever_the_event_mask() {
    let (mut engine, mut backend, ids) = window();
    let mut log = Vec::new();

    engine.set_event_mask(EventMask::NONE);
    backend.simulate_render_targets_reset();
    backend.simulate_render_device_reset();
    deliver(&mut engine, &mut backend, &mut log);

    assert_eq!(
        painted_next_frame(&mut engine, &mut backend),
        ids.iter().copied().collect()
    );
    assert!(log.contains(&EngineEvent::RenderReset { device: false }));
    assert!(log.contains(&EngineEvent::RenderReset { device: true }));
}

#[test]
fn the_run_loop_recovers_and_reports_the_reset() {
    let (mut engine, mut backend, ids) = window();

    backend.end_batch();
    backend.simulate_render_device_reset();
    backend.end_batch();

    let log = engine.run(&mut backend, Vec::new());

    assert!(log.contains(&EngineEvent::RenderReset { device: true }));
    assert_eq!(backend.live_textures(), ids.len());
    assert_eq!(backend.textures_destroyed, 0);
    assert_no_leak(&backend);
}

#[test]
fn the_reset_event_has_its_own_kind() {
    assert_eq!(
        EngineEvent::RenderReset { device: true }.kind(),
        EngineEventKind::RenderReset
    );
    assert_eq!(InputEvent::RenderDeviceReset.class(), None);
}
