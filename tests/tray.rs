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

//! The tray icon (issue #481), run without a display: a window system with a pretend tray checks
//! what the application asks the system to show, and what a choice from the menu does.

use pushrod::action::{Action, ActionId};
use pushrod::desktop::tray::{Tray, TrayContent, TrayItem};
use pushrod::engine::Engine;
use pushrod::error::Error;
use pushrod::event::{EngineEvent, Event};
use pushrod::form::{MenuItem, MenuKind, MenuResource};
use pushrod::geometry::size;
use pushrod::input::InputEvent;
use pushrod::window::headless::HeadlessWindows;
use pushrod::window::{LiveEvents, WindowId, WindowOptions, WindowSet, WindowSystem};
use std::time::{Duration, Instant};

/// A window system with a pretend tray.
#[derive(Default)]
struct TraySystem {
    windows: HeadlessWindows,
    /// Everything the tray was told to show, in order.
    shown: Vec<TrayContent>,
    /// Whether the icon shows.
    visible: bool,
    /// What the user chooses during the next wait.
    choices: Vec<ActionId>,
}

impl WindowSystem for TraySystem {
    type Backend = <HeadlessWindows as WindowSystem>::Backend;

    fn open(&mut self, id: WindowId, options: &WindowOptions) -> Result<Self::Backend, Error> {
        self.windows.open(id, options)
    }

    fn collect(&mut self, wait: Option<Duration>, live: &mut LiveEvents<'_>) -> bool {
        self.windows.collect(wait, live)
    }

    fn supports_tray() -> bool {
        true
    }

    fn show_tray(&mut self, content: &TrayContent) -> Result<(), Error> {
        if content.icon == "missing" {
            return Err(Error::image("missing", "no such file"));
        }

        self.visible = true;
        self.shown.push(content.clone());
        Ok(())
    }

    fn hide_tray(&mut self) {
        self.visible = false;
    }

    fn take_tray_choices(&mut self) -> Vec<ActionId> {
        std::mem::take(&mut self.choices)
    }
}

/// The application state: what the callbacks saw, in order.
type Log = Vec<String>;

/// The application under test.
type Windows = WindowSet<Log, TraySystem>;

/// Creates a tray's engine that logs its events, with a checkable "pause" and a "quit" action.
fn engine() -> (Engine<Log>, ActionId, ActionId) {
    let mut engine: Engine<Log> = Engine::new(size(1, 1), 1000);
    let pause = engine.add_action(Action::new("Pause").named("pause").checkable(false));
    let quit = engine.add_action(Action::new("Quit").named("quit"));

    engine.on_action(pause, |log, _ui| log.push("pause".into()));
    engine.on_action(quit, |_, ui| ui.quit());
    engine.on_event(|log, _ui, event| match event {
        Event::Engine(EngineEvent::WindowOpened) => log.push("shown".into()),
        Event::Engine(EngineEvent::WindowClosed) => log.push("hidden".into()),
        Event::Engine(EngineEvent::Error { error }) => log.push(error.to_string()),
        _ => {}
    });
    (engine, pause, quit)
}

/// Creates a tray icon whose menu has both actions.
fn tray() -> Tray {
    Tray::new("idle", "Sync Tool").menu(MenuResource::new(
        MenuKind::Context,
        vec![
            MenuItem::command("Pause", "pause"),
            MenuItem::Separator,
            MenuItem::command("Quit", "quit"),
        ],
    ))
}

/// Creates an application that keeps running without a window.
fn application() -> Windows {
    let mut windows = WindowSet::new(TraySystem::default(), Log::new());

    windows.set_quit_on_last_window_closed(false);
    windows
}

/// Creates a window's engine.
fn window() -> Engine<Log> {
    Engine::new(size(100, 100), 1000)
}

/// Returns whether the menu's first item is checked.
fn first_checked(content: &TrayContent) -> Option<bool> {
    match content.items.first() {
        Some(TrayItem::Command { checked, .. }) => *checked,
        _ => None,
    }
}

#[test]
fn only_a_window_system_with_a_tray_supports_one() {
    let mut without = WindowSet::new(HeadlessWindows::new(), Log::new());

    assert!(!Tray::is_supported());
    assert!(without.open_tray(engine().0, &tray()).is_err());

    let _with = application();

    assert!(Tray::is_supported());
}

#[test]
fn a_choice_runs_its_action_with_no_window_open() {
    let mut windows = application();
    let (engine, pause, quit) = engine();

    windows.open_tray(engine, &tray()).unwrap();
    assert!(windows.step());
    assert_eq!(windows.state(), &["shown"]);
    assert!(windows.windows().is_empty(), "the tray is not a window");

    windows.system().choices = vec![pause];
    assert!(windows.step());
    assert!(windows.step());
    assert_eq!(windows.state(), &["shown", "pause"]);
    assert_eq!(first_checked(&windows.system().shown[1]), Some(true));

    windows.system().choices = vec![quit];
    while windows.step() {}
    assert!(!windows.system().visible);
    assert_eq!(windows.state(), &["shown", "pause", "hidden"]);
}

#[test]
fn the_menu_is_shown_again_after_a_choice_that_changes_nothing() {
    let mut windows = application();
    let (mut engine, pause, _) = engine();

    engine.on_action(pause, move |_, ui| {
        ui.set_action_checked(pause, false);
    });
    windows.open_tray(engine, &tray()).unwrap();
    windows.step();
    windows.system().choices = vec![pause];
    windows.step();
    windows.step();

    // The system flipped its own check mark, so it must be told again.
    let shown = &windows.system().shown;

    assert!(shown.len() > 1);
    assert_eq!(first_checked(shown.last().unwrap()), Some(false));
}

#[test]
fn the_icon_and_tooltip_follow_the_handle_once_per_change() {
    let mut windows = application();
    let tray = tray();

    windows.open_tray(engine().0, &tray).unwrap();
    windows.step();
    windows.step();
    assert_eq!(windows.system().shown.len(), 1);

    tray.set_icon("paused");
    tray.set_tooltip("Paused");
    windows.step();

    let shown = &windows.system().shown;

    assert_eq!(shown.len(), 2);
    assert_eq!((&*shown[1].icon, &*shown[1].tooltip), ("paused", "Paused"));
}

#[test]
fn a_picture_that_cannot_be_loaded_is_reported() {
    let mut windows = application();
    let broken = Tray::new("missing", "");

    assert!(windows.open_tray(engine().0, &broken).is_err());

    let tray = tray();

    windows.open_tray(engine().0, &tray).unwrap();
    windows.step();
    tray.set_icon("missing");
    windows.step();
    windows.step();
    windows.step();

    let errors = windows.state().iter().filter(|l| l.contains("missing"));

    assert_eq!(errors.count(), 1);
}

#[test]
fn a_callback_opens_the_tray_and_closing_it_ends_its_engine() {
    let mut windows = application();
    let tray = tray();
    let shown = tray.clone();
    let mut main = window();

    main.on_start(move |_, ui| ui.app().open_tray(engine().0, &shown));
    main.on_event(|log, _ui, event| {
        if let Event::Engine(EngineEvent::Error { error }) = event {
            log.push(error.to_string());
        }
    });

    windows
        .open_window(main, WindowOptions::new("Main", size(100, 100)))
        .unwrap();
    windows.step();
    assert!(windows.system().visible);

    // One icon at a time.
    assert!(windows.open_tray(engine().0, &tray).is_err());

    tray.close();
    windows.step();
    windows.step();
    assert!(!windows.system().visible);
    assert_eq!(windows.state(), &["shown", "hidden"]);

    windows.open_tray(engine().0, &tray).unwrap();
    windows.step();
    assert!(windows.system().visible);
}

#[test]
fn the_tray_alone_does_not_keep_the_application_running() {
    let mut windows = application();

    windows.set_quit_on_last_window_closed(true);
    windows.open_tray(engine().0, &tray()).unwrap();

    let id = windows
        .open_window(window(), WindowOptions::new("Main", size(100, 100)))
        .unwrap();

    assert!(windows.step());
    windows.backend(id).unwrap().push_event(InputEvent::Quit);
    assert!(!windows.step());
    assert!(!windows.system().visible);
}

#[test]
fn the_systems_quit_ends_an_application_that_is_only_a_tray() {
    let mut windows = application();

    windows.open_tray(engine().0, &tray()).unwrap();
    assert!(windows.step());
    windows.system().windows.quit = true;
    assert!(!windows.step());
}

#[test]
fn timers_run_and_the_loop_sleeps_between_them() {
    let mut windows = application();
    let (mut engine, ..) = engine();
    let start = Instant::now();

    engine.on_timer(Duration::from_millis(20), false, |log: &mut Log, ui| {
        log.push("timer".into());
        ui.quit();
    });
    windows.open_tray(engine, &tray()).unwrap();

    while windows.step() {}

    assert!(start.elapsed() >= Duration::from_millis(20));
    assert_eq!(windows.state(), &["shown", "timer", "hidden"]);
}

#[test]
fn the_event_loop_style_returns_the_trays_events() {
    let mut windows = application();
    let (engine, pause, _) = engine();
    let id = engine.window_id();
    let mut invoked = false;

    windows.open_tray(engine, &tray()).unwrap();
    windows.system().choices = vec![pause];

    while let Some((from, event)) = windows.next_event() {
        assert_eq!(from, id);

        if let Event::Engine(EngineEvent::ActionInvoked { action }) = event {
            assert_eq!(action, pause);
            invoked = true;
            windows.engine(id).unwrap().shutdown();
            windows.set_quit_on_last_window_closed(true);
        }
    }

    assert!(invoked);
    assert!(!windows.system().visible);
}
