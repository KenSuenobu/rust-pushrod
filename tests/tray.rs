//! The tray icon: shown by the run loop, its artwork at 1x and 2x, status changes, its menu bound
//! to actions, clicks, and an application that keeps running with its window hidden.

use pushrod::action::Action;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::desktop::{Tray, TrayIcon};
use pushrod::engine::{CloseDecision, Engine};
use pushrod::event::{EngineEvent, Event};
use pushrod::form::MenuItem;
use pushrod::geometry::size;
use pushrod::input::{InputEvent, MouseButton};

/// The sync tool's artwork, at 1x and 2x.
fn idle_icon() -> TrayIcon {
    TrayIcon::new("idle.png").with_high_density("idle@2x.png")
}

/// The sync tool's tray, with the mockup's menu.
fn sync_tray() -> Tray {
    let tray = Tray::new(idle_icon(), "Sync Tool");

    tray.set_menu(vec![
        MenuItem::command("Open Sync Tool", "open"),
        MenuItem::command("Pause syncing", "pause"),
        MenuItem::Separator,
        MenuItem::command("Settings…", "settings").with_enabled(false),
        MenuItem::command("Quit", "quit"),
    ]);
    tray
}

/// A headless backend whose pretend desktop has a tray.
fn backend_with_tray() -> HeadlessBackend {
    let mut backend = HeadlessBackend::new(size(200, 100));

    backend.tray_supported = true;
    backend
}

/// Records every event's debug text.
fn record_events(engine: &mut Engine<Vec<String>>) {
    engine.on_event(|log, _ui, event| match event {
        Event::Engine(
            event @ (EngineEvent::TrayUpdated { .. }
            | EngineEvent::TrayRemoved
            | EngineEvent::TrayClicked { .. }
            | EngineEvent::TrayDoubleClicked
            | EngineEvent::WindowVisibilityChanged { .. }
            | EngineEvent::ActionInvoked { .. }),
        ) => log.push(format!("{event:?}")),
        Event::Triggered { action, .. } => log.push(format!("Triggered({action})")),
        _ => {}
    });
}

#[test]
fn the_tray_is_shown_before_the_start_callbacks_run() {
    let tray = sync_tray();
    let mut engine: Engine<Option<bool>> = Engine::new(size(200, 100), 30);
    let mut backend = backend_with_tray();
    let seen = tray.clone();

    engine.set_tray(tray.clone());
    engine.on_start(move |supported, _ui| *supported = Some(seen.is_supported()));

    let supported = engine.run(&mut backend, None);

    assert_eq!(supported, Some(true));
    assert!(backend.tray_showing);
    assert_eq!(backend.tray_tooltip.as_deref(), Some("Sync Tool"));
    assert_eq!(backend.tray_menu, tray.menu());
    assert_eq!(backend.tray_images, ["idle.png"], "given once, at 1x");
}

#[test]
fn a_backend_without_a_tray_reports_it_unsupported() {
    let tray = sync_tray();
    let mut engine: Engine<Vec<String>> = Engine::new(size(200, 100), 30);
    // The default, as on the SDL2 backend.
    let mut backend = HeadlessBackend::new(size(200, 100));

    record_events(&mut engine);
    engine.set_tray(tray.clone());

    let log = engine.run(&mut backend, Vec::new());

    assert!(!tray.is_supported());
    assert!(!backend.tray_showing);
    assert!(backend.tray_images.is_empty());
    assert!(log.contains(&"TrayUpdated { shown: false }".to_string()));
}

#[test]
fn the_high_density_artwork_is_shown_at_2x() {
    let mut engine: Engine<()> = Engine::new(size(200, 100), 30);
    let mut backend = backend_with_tray();

    backend.set_scale_factor(2.0);
    engine.set_tray(sync_tray());
    engine.run(&mut backend, ());

    assert_eq!(backend.tray_images, ["idle@2x.png"]);
}

#[test]
fn set_icon_shows_the_new_status_on_the_next_pass() {
    let tray = sync_tray();
    let mut engine: Engine<()> = Engine::new(size(200, 100), 30);
    let mut backend = backend_with_tray();
    let pause = engine.add_action(Action::new("Pause syncing").named("pause"));
    let status = tray.clone();

    engine.on_action(pause, move |_, _ui| {
        status.set_icon(TrayIcon::new("paused.png").with_high_density("paused@2x.png"));
        status.set_tooltip("Sync Tool: paused");
    });
    engine.set_tray(tray);
    backend.push_event(InputEvent::TrayItemChosen {
        action: "pause".into(),
    });
    backend.end_batch();
    engine.run(&mut backend, ());

    assert_eq!(backend.tray_images, ["idle.png", "paused.png"]);
    assert_eq!(backend.tray_tooltip.as_deref(), Some("Sync Tool: paused"));
}

#[test]
fn choosing_a_menu_item_triggers_its_action() {
    let mut engine: Engine<Vec<String>> = Engine::new(size(200, 100), 30);
    let mut backend = backend_with_tray();
    let pause = engine.add_action(Action::new("Pause syncing").named("pause"));

    record_events(&mut engine);
    engine.on_action(pause, |log, _ui| log.push("pause ran".to_string()));
    engine.set_tray(sync_tray());
    backend.push_event(InputEvent::TrayClicked {
        button: MouseButton::Left,
    });
    backend.push_event(InputEvent::TrayItemChosen {
        action: "pause".into(),
    });

    let log = engine.run(&mut backend, Vec::new());
    let clicked = log.iter().position(|e| e.starts_with("TrayClicked"));
    let triggered = log.iter().position(|e| e == "Triggered(pause)");

    assert!(log.contains(&"TrayClicked { button: Left }".to_string()));
    assert!(clicked < triggered, "TrayClicked, then Triggered: {log:?}");
    assert!(log.iter().any(|e| e.starts_with("ActionInvoked")));
    assert!(log.contains(&"pause ran".to_string()));
}

#[test]
fn a_command_without_a_registered_action_still_reports_its_name() {
    let mut engine: Engine<Vec<String>> = Engine::new(size(200, 100), 30);
    let mut backend = backend_with_tray();

    record_events(&mut engine);
    engine.set_tray(sync_tray());
    backend.push_event(InputEvent::TrayItemChosen {
        action: "open".into(),
    });

    let log = engine.run(&mut backend, Vec::new());

    assert!(log.contains(&"Triggered(open)".to_string()));
    assert!(!log.iter().any(|e| e.starts_with("ActionInvoked")));
}

#[test]
fn disabled_and_unknown_items_are_ignored() {
    let mut engine: Engine<Vec<String>> = Engine::new(size(200, 100), 30);
    let mut backend = backend_with_tray();
    let settings = engine.add_action(Action::new("Settings…").named("settings"));

    record_events(&mut engine);
    engine.on_action(settings, |log, _ui| log.push("settings ran".to_string()));
    engine.set_tray(sync_tray());
    backend.push_event(InputEvent::TrayItemChosen {
        action: "settings".into(),
    });
    backend.push_event(InputEvent::TrayItemChosen {
        action: "format_disk".into(),
    });

    let log = engine.run(&mut backend, Vec::new());

    assert!(!log.iter().any(|e| e.starts_with("Triggered")), "{log:?}");
    assert!(!log.contains(&"settings ran".to_string()));
}

#[test]
fn a_choice_without_a_tray_is_ignored() {
    let mut engine: Engine<Vec<String>> = Engine::new(size(200, 100), 30);
    let mut backend = backend_with_tray();

    record_events(&mut engine);
    backend.push_event(InputEvent::TrayItemChosen {
        action: "pause".into(),
    });

    let log = engine.run(&mut backend, Vec::new());

    assert!(log.is_empty(), "{log:?}");
}

#[test]
fn double_clicks_are_reported() {
    let mut engine: Engine<Vec<String>> = Engine::new(size(200, 100), 30);
    let mut backend = backend_with_tray();

    record_events(&mut engine);
    engine.set_tray(sync_tray());
    backend.push_event(InputEvent::TrayDoubleClicked);

    let log = engine.run(&mut backend, Vec::new());

    assert!(log.contains(&"TrayDoubleClicked".to_string()));
}

#[test]
fn remove_tray_takes_the_icon_away() {
    let mut engine: Engine<Vec<String>> = Engine::new(size(200, 100), 30);
    let mut backend = backend_with_tray();
    let quit = engine.add_action(Action::new("Quit").named("quit"));

    record_events(&mut engine);
    engine.on_action(quit, |_, ui| ui.remove_tray());
    engine.set_tray(sync_tray());
    backend.push_event(InputEvent::TrayItemChosen {
        action: "quit".into(),
    });
    backend.end_batch();

    let log = engine.run(&mut backend, Vec::new());

    assert!(!backend.tray_showing);
    assert!(log.contains(&"TrayRemoved".to_string()));
}

/// The sync tool's state: whether it should quit, and a log.
#[derive(Default)]
struct SyncTool {
    quit: bool,
    log: Vec<String>,
}

#[test]
fn a_sync_tool_keeps_running_with_its_window_hidden() {
    let mut engine: Engine<SyncTool> = Engine::new(size(200, 100), 30);
    let mut backend = backend_with_tray();
    let open = engine.add_action(Action::new("Open Sync Tool").named("open"));
    let quit = engine.add_action(Action::new("Quit").named("quit"));

    engine.set_tray(sync_tray());

    // Closing the window hides it; only the tray's Quit ends the application.
    engine.on_close_request(|tool, ui| {
        if tool.quit {
            CloseDecision::Close
        } else {
            ui.set_window_visible(false);
            CloseDecision::Stay
        }
    });
    engine.on_action(open, |_, ui| ui.set_window_visible(true));
    engine.on_action(quit, |tool, ui| {
        tool.quit = true;
        ui.quit();
    });
    engine.on_event(|tool, _ui, event| {
        if let Event::Engine(EngineEvent::WindowVisibilityChanged { visible }) = event {
            tool.log.push(format!("visible: {visible}"));
        }
    });

    backend.push_event(InputEvent::Quit);
    backend.end_batch();
    backend.push_event(InputEvent::TrayItemChosen {
        action: "open".into(),
    });
    backend.end_batch();
    backend.push_event(InputEvent::Quit);
    backend.end_batch();
    backend.push_event(InputEvent::TrayItemChosen {
        action: "quit".into(),
    });
    backend.end_batch();

    let tool = engine.run(&mut backend, SyncTool::default());

    assert!(tool.quit, "ended by the tray's Quit");
    assert_eq!(
        tool.log,
        ["visible: false", "visible: true", "visible: false"]
    );
    assert!(backend.window_hidden);
}
