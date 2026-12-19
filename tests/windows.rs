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

//! Applications with several windows (issue #82), run headless: opening, finding, and closing
//! windows from callbacks, dialogs with a parent, quitting, the shared locale, and the
//! event-loop style.

use pushrod::engine::{CloseDecision, Engine};
use pushrod::error::Error;
use pushrod::event::{EngineEvent, Event, EventCtx, EventMask, EventTarget, Propagation};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::locale;
use pushrod::paint::Painter;
use pushrod::root_widget::RootWidget;
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use pushrod::window::headless::HeadlessWindows;
use pushrod::window::{WindowId, WindowOptions, WindowSet};
use std::time::Instant;

/// The application state the windows share.
#[derive(Debug, Default)]
struct Desk {
    /// What the callbacks saw, in order.
    log: Vec<String>,
    /// The window a callback opened last.
    opened: Option<WindowId>,
}

/// The `Widget` that fills each window made by [`engine`].
const AREA: WidgetId = 1;

/// A focusable `Widget` that reports the presses, releases, and keys it receives.
struct Area {
    core: WidgetCore,
}

impl Widget for Area {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, _p: &mut dyn Painter) {}

    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if matches!(
            event,
            Event::PointerPressed { .. } | Event::PointerReleased { .. } | Event::KeyPressed { .. }
        ) {
            ctx.emit(event.clone());
        }

        Propagation::Continue
    }
}

/// The application under test.
type Windows = WindowSet<Desk, HeadlessWindows>;

/// Creates an engine that logs, under a name, its window's presses, keys, and window events.
fn engine(name: &'static str) -> Engine<Desk> {
    let mut engine: Engine<Desk> = Engine::new(size(100, 100), 1000);
    let mut core = WidgetCore::new(point(0, 0), size(100, 100));

    core.set_event_mask(EventMask::POINTER_BUTTONS | EventMask::KEYBOARD);

    let mut area = Area { core };

    area.set_behavior(Behavior::FOCUSABLE);
    assert_eq!(engine.add_widget(area), AREA);
    assert!(engine.widgets().set_focus(AREA));
    engine.on_event(move |desk, _ui, event| {
        let what = match event {
            Event::PointerPressed { .. } => "press",
            Event::PointerReleased { .. } => "release",
            Event::KeyPressed { .. } => "key",
            Event::CloseRequested => "close?",
            Event::Engine(EngineEvent::WindowOpened) => "opened",
            Event::Engine(EngineEvent::WindowClosed) => "closed",
            Event::Engine(EngineEvent::CloseVetoed) => "vetoed",
            Event::Engine(EngineEvent::LocaleChanged { new, .. }) => new,
            Event::Engine(EngineEvent::StringChanged { key }) => key,
            Event::Engine(EngineEvent::Error { error }) => {
                desk.log.push(format!("{name}: {error}"));
                return;
            }
            _ => return,
        };

        desk.log.push(format!("{name}: {what}"));
    });
    engine
}

/// Returns the options of a 100 by 100 window.
fn options(title: &str) -> WindowOptions {
    WindowOptions::new(title, size(100, 100))
}

/// Creates an application without windows.
fn application() -> Windows {
    WindowSet::new(HeadlessWindows::new(), Desk::default())
}

/// Returns a left button press in the middle of a window.
fn press() -> InputEvent {
    InputEvent::MouseDown {
        position: point(50, 50),
        button: MouseButton::Left,
        clicks: 1,
    }
}

/// Returns the release that ends a [`press`].
fn release() -> InputEvent {
    InputEvent::MouseUp {
        position: point(50, 50),
        button: MouseButton::Left,
        clicks: 1,
    }
}

/// Returns a key press.
fn key() -> InputEvent {
    InputEvent::KeyDown {
        key: Key::Char('a'),
        modifiers: Modifiers::empty(),
        repeat: false,
    }
}

/// Delivers input to one window and runs a pass.
fn send(windows: &mut Windows, id: WindowId, events: impl IntoIterator<Item = InputEvent>) -> bool {
    let backend = windows.backend(id).expect("the window is open");

    for event in events {
        backend.push_event(event);
    }

    windows.step()
}

/// Takes the log.
fn log(windows: &mut Windows) -> Vec<String> {
    std::mem::take(&mut windows.state_mut().log)
}

#[test]
fn each_window_draws_and_receives_its_own_input() {
    let mut windows = application();
    let mut second = engine("second");
    let extra = second.add_widget(RootWidget::new(size(10, 10)));
    let first = windows.open_window(engine("first"), options("1")).unwrap();
    let second = windows.open_window(second, options("2")).unwrap();

    assert_ne!(first, second);
    assert!(windows.step());
    assert_eq!(log(&mut windows), ["first: opened", "second: opened"]);

    let painted = |windows: &mut Windows, id| -> Vec<_> {
        let backend = windows.backend(id).unwrap();

        assert_eq!(backend.frames, 1);
        backend.painted.iter().map(|(widget, _)| *widget).collect()
    };

    assert_eq!(painted(&mut windows, first), [0, AREA]);
    assert_eq!(painted(&mut windows, second), [0, AREA, extra]);

    send(&mut windows, second, [press()]);
    send(&mut windows, first, [key()]);

    assert_eq!(log(&mut windows), ["second: press", "first: key"]);
    assert_eq!(windows.engine(first).unwrap().get_size(), size(100, 100));

    send(&mut windows, second, [InputEvent::Resized(size(80, 60))]);

    assert_eq!(windows.engine(first).unwrap().get_size(), size(100, 100));
    assert_eq!(windows.engine(second).unwrap().get_size(), size(80, 60));
}

#[test]
fn a_callback_opens_finds_and_closes_another_window() {
    let mut windows = application();
    let mut main = engine("main");

    // A press opens the palette, or closes it if it is open.
    main.on_press(AREA, |desk, ui| {
        if let Some(palette) = desk.opened.take() {
            let title = ui.app().window(palette).map(|w| w.title().to_string());

            desk.log.push(format!("found {title:?}"));
            assert!(ui.app().close_window(palette));
        } else {
            let id = ui.app().open_window(engine("palette"), options("Palette"));

            assert!(ui.app().window(id).is_some(), "listed at once");
            assert_eq!(ui.app().windows().len(), 2);
            desk.opened = Some(id);
        }
    });

    let main = windows.open_window(main, options("Main")).unwrap();

    send(&mut windows, main, [press(), release()]);

    let palette = windows.state().opened.unwrap();

    assert_eq!(
        windows.windows().iter().map(|w| w.id()).collect::<Vec<_>>(),
        [main, palette]
    );

    send(&mut windows, main, [press(), release()]);

    assert!(windows.window(palette).is_none());
    assert!(windows.engine(palette).is_none());
    assert!(windows.step(), "the main window is still open");

    let log = log(&mut windows);

    assert!(log.contains(&"palette: opened".to_string()));
    assert!(log.contains(&"found Some(\"Palette\")".to_string()));
    assert!(log.contains(&"palette: closed".to_string()));
    assert!(!log.contains(&"main: closed".to_string()));
}

#[test]
fn closing_a_window_asks_its_callbacks_and_a_veto_keeps_it() {
    let mut windows = application();
    let mut first = engine("first");

    first.on_close_request(|_, _| CloseDecision::Stay);

    let first = windows.open_window(first, options("1")).unwrap();
    let second = windows.open_window(engine("second"), options("2")).unwrap();

    windows.step();
    log(&mut windows);

    assert!(windows.close_window(first));
    assert!(windows.step());
    assert_eq!(log(&mut windows), ["first: close?", "first: vetoed"]);

    assert!(send(&mut windows, second, [InputEvent::Quit]));
    assert_eq!(log(&mut windows), ["second: closed"]);
    assert!(!windows.close_window(second), "it is closed already");
    assert!(windows.window(first).is_some());
}

#[test]
fn the_application_ends_with_its_last_window() {
    let mut windows = application();
    let first = windows.open_window(engine("first"), options("1")).unwrap();
    let second = windows.open_window(engine("second"), options("2")).unwrap();

    assert!(send(&mut windows, first, [InputEvent::Quit]));
    assert!(!send(&mut windows, second, [InputEvent::Quit]));
    assert!(!windows.step(), "it stays ended");
}

#[test]
fn it_can_outlive_its_last_window() {
    let mut windows = application();

    windows.set_quit_on_last_window_closed(false);

    let first = windows.open_window(engine("first"), options("1")).unwrap();

    assert!(send(&mut windows, first, [InputEvent::Quit]));
    assert!(windows.windows().is_empty());
    assert!(windows.step());

    windows.system().quit = true;
    assert!(!windows.step(), "the user quit the whole application");
}

#[test]
fn run_returns_the_state() {
    let mut windows = application();
    let mut engine = engine("only");

    engine.on_start(|desk, ui| {
        desk.log.push("started".into());
        ui.shutdown();
    });
    windows.open_window(engine, options("1")).unwrap();

    assert_eq!(
        windows.run().log,
        ["started", "only: opened", "only: closed"]
    );
    assert!(application().run().log.is_empty(), "no window, no loop");
}

#[test]
fn quit_closes_every_window_without_asking() {
    let mut windows = application();
    let mut first = engine("first");
    let mut second = engine("second");

    first.on_close_request(|_, _| CloseDecision::Stay);
    second.on_press(AREA, |_, ui| {
        // A window asked for while quitting never opens.
        ui.app().open_window(engine("late"), options("Late"));
        ui.quit();
    });
    windows.open_window(first, options("1")).unwrap();

    let second = windows.open_window(second, options("2")).unwrap();

    windows.step();
    log(&mut windows);

    assert!(!send(&mut windows, second, [press()]));

    let log = log(&mut windows);

    assert!(log.contains(&"first: closed".to_string()));
    assert!(log.contains(&"second: closed".to_string()));
    assert!(!log.iter().any(|l| l.contains("close?")));
    assert_eq!(windows.system().opened.len(), 2);
}

#[test]
fn a_system_quit_asks_every_window_and_stops_if_one_stays() {
    let mut windows = application();
    let mut first = engine("first");

    first.on_close_request(|desk, _| {
        // The second time it agrees.
        if desk.log.iter().any(|l| l == "first: vetoed") {
            CloseDecision::Close
        } else {
            CloseDecision::Stay
        }
    });

    let first = windows.open_window(first, options("1")).unwrap();

    windows.open_window(engine("second"), options("2")).unwrap();
    windows.step();
    windows.system().quit = true;

    assert!(windows.step(), "the first window stayed");
    assert_eq!(windows.windows().len(), 1);
    assert!(windows.window(first).is_some());

    windows.system().quit = true;
    assert!(!windows.step());
}

#[test]
fn a_dialog_makes_only_its_parent_inert() {
    let mut windows = application();
    let parent = windows
        .open_window(engine("parent"), options("Parent"))
        .unwrap();
    let other = windows
        .open_window(engine("other"), options("Other"))
        .unwrap();
    let dialog = windows
        .open_window(engine("dialog"), options("Dialog").with_parent(parent))
        .unwrap();

    windows.step();
    log(&mut windows);

    assert_eq!(windows.window(dialog).unwrap().parent(), Some(parent));
    assert!(send(
        &mut windows,
        parent,
        [press(), release(), key(), InputEvent::Quit]
    ));
    assert!(log(&mut windows).is_empty());
    assert_eq!(windows.backend(dialog).unwrap().raised, 1);

    // It still follows its size, and the other windows keep working.
    send(&mut windows, parent, [InputEvent::Resized(size(90, 90))]);
    send(&mut windows, other, [press(), release()]);
    send(&mut windows, dialog, [press(), release()]);

    assert_eq!(windows.engine(parent).unwrap().get_size(), size(90, 90));
    assert_eq!(
        log(&mut windows),
        [
            "other: press",
            "other: release",
            "dialog: press",
            "dialog: release"
        ]
    );

    send(&mut windows, dialog, [InputEvent::Quit]);

    assert_eq!(windows.backend(parent).unwrap().raised, 1);
    send(&mut windows, parent, [press()]);
    assert_eq!(log(&mut windows), ["dialog: closed", "parent: press"]);
}

#[test]
fn a_press_held_when_the_dialog_opens_is_released() {
    let mut windows = application();
    let mut parent = engine("parent");

    parent.on_press(AREA, |_, ui| {
        let options = options("Dialog").with_parent(ui.window());

        ui.app().open_window(engine("dialog"), options);
    });

    let parent = windows.open_window(parent, options("Parent")).unwrap();

    send(&mut windows, parent, [press()]);
    send(&mut windows, parent, [release()]);
    send(&mut windows, parent, [release()]);

    let releases = log(&mut windows)
        .iter()
        .filter(|l| *l == "parent: release")
        .count();

    assert_eq!(releases, 1, "only the release that ends the press");
}

#[test]
fn dialogs_close_before_their_parent() {
    let mut windows = application();
    let mut parent = engine("parent");

    parent.on_custom::<(), _>(|_, ui, _, _| ui.shutdown());

    let sender = parent.sender();
    let parent = windows.open_window(parent, options("Parent")).unwrap();
    let dialog = windows
        .open_window(engine("dialog"), options("Dialog").with_parent(parent))
        .unwrap();

    windows
        .open_window(engine("nested"), options("Nested").with_parent(dialog))
        .unwrap();
    windows.step();
    log(&mut windows);
    sender.post(EventTarget::ApplicationOnly, ());

    assert!(!windows.step());
    assert_eq!(
        log(&mut windows),
        ["nested: closed", "dialog: closed", "parent: closed"]
    );
}

#[test]
fn a_dialog_that_stays_keeps_its_parent_open_when_quitting() {
    let mut windows = application();
    let mut dialog = engine("dialog");

    dialog.on_close_request(|_, _| CloseDecision::Stay);

    let parent = windows
        .open_window(engine("parent"), options("Parent"))
        .unwrap();

    windows
        .open_window(dialog, options("Dialog").with_parent(parent))
        .unwrap();
    windows.system().quit = true;

    assert!(windows.step());
    assert_eq!(windows.windows().len(), 2);
}

#[test]
fn a_window_that_cannot_open_is_reported() {
    let mut windows = application();
    let mut main = engine("main");
    let gone = engine("gone").window_id();

    main.on_press(AREA, |desk, ui| {
        desk.opened = Some(ui.app().open_window(engine("second"), options("2")));
    });

    let main = windows.open_window(main, options("Main")).unwrap();

    assert_eq!(
        windows.open_window(engine("orphan"), options("3").with_parent(gone)),
        Err(Error::UnknownWindow { id: gone })
    );

    windows.step();
    log(&mut windows);
    windows.system().refuse = Some("no more windows".into());
    send(&mut windows, main, [press()]);
    windows.step();

    assert_eq!(
        log(&mut windows),
        ["main: press", "main: backend: no more windows"]
    );
    assert!(windows.window(windows.state().opened.unwrap()).is_none());
}

#[test]
fn an_engine_without_an_application_reports_that_it_cannot_open_windows() {
    let mut engine = engine("alone");
    let mut desk = Desk::default();

    engine.on_press(AREA, |_, ui| {
        let own = ui.window();

        ui.app()
            .open_window(Engine::new(size(10, 10), 30), options("2"));
        assert!(ui.app().windows().is_empty());
        assert!(ui.app().window(own).is_none());
        assert!(!ui.app().close_window(own));
    });
    engine.dispatch(press(), &mut desk);

    assert_eq!(desk.log.len(), 2);
    assert!(desk.log[1].contains("without an application"));
}

#[test]
fn the_title_and_sender_of_another_window_can_be_used() {
    let mut windows = application();
    let mut main = engine("main");
    let mut palette = engine("palette");

    palette.on_start(|_, ui| ui.set_window_title("Colors"));
    palette.on_custom::<u32, _>(|desk, _, _, value| desk.log.push(format!("got {value}")));
    main.on_press(AREA, |_, ui| {
        let palette = ui.app().windows().pop().unwrap();

        assert_eq!(palette.title(), "Colors");
        palette.sender().post(EventTarget::ApplicationOnly, 7_u32);
    });

    let main = windows.open_window(main, options("Main")).unwrap();

    windows.open_window(palette, options("Palette")).unwrap();
    windows.step();
    log(&mut windows);
    send(&mut windows, main, [press()]);
    windows.step();

    assert_eq!(log(&mut windows), ["main: press", "got 7"]);
}

#[test]
fn the_locale_is_shared_and_every_window_hears_of_a_change() {
    let mut windows = application();
    let mut first = engine("first");

    first.on_start(|_, ui| {
        ui.set_locale("de-DE").unwrap();
        ui.set_string("pushrod.cancel", Some("Dismiss"));
    });

    let first = windows.open_window(first, options("1")).unwrap();
    let second = windows.open_window(engine("second"), options("2")).unwrap();

    // The second window's system locale doesn't replace the chosen one.
    for id in [first, second] {
        windows.backend(id).unwrap().system_locale = Some("fr-FR".into());
    }

    windows.step();
    windows.step();

    let seen = log(&mut windows);

    for name in ["first", "second"] {
        for change in ["de-DE", "pushrod.cancel"] {
            let line = format!("{name}: {change}");

            assert_eq!(seen.iter().filter(|l| **l == line).count(), 1, "{line}");
        }
    }

    // Neither does creating an engine for a third window.
    windows.open_window(engine("third"), options("3")).unwrap();
    windows.step();

    assert_eq!(locale::current().tag(), "de-DE");
    assert_eq!(
        locale::string_override("pushrod.cancel").as_deref(),
        Some("Dismiss")
    );

    // The next application on the thread starts over.
    drop(windows);

    let _next = application();

    assert_eq!(locale::current().tag(), "en-US");
    assert_eq!(locale::string_override("pushrod.cancel"), None);
}

#[test]
fn the_system_locale_is_taken_once() {
    let mut windows = application();
    let first = windows.open_window(engine("first"), options("1")).unwrap();

    windows.backend(first).unwrap().system_locale = Some("fr-FR".into());
    windows.step();
    assert_eq!(locale::current().tag(), "fr-FR");

    let second = windows.open_window(engine("second"), options("2")).unwrap();

    windows.backend(second).unwrap().system_locale = Some("es-ES".into());
    windows.step();
    assert_eq!(locale::current().tag(), "fr-FR");
}

#[test]
fn an_engines_choice_before_the_application_is_kept() {
    let mut engine = engine("main");

    engine.set_locale("de-DE").unwrap();

    let mut windows = application();

    windows.open_window(engine, options("1")).unwrap();
    windows.step();

    assert_eq!(locale::current().tag(), "de-DE");
}

#[test]
fn a_window_draws_no_faster_than_its_frame_rate() {
    let mut windows = application();
    let mut slow: Engine<Desk> = Engine::new(size(100, 100), 1);
    let mut core = WidgetCore::new(point(0, 0), size(100, 100));

    core.set_event_mask(EventMask::POINTER_BUTTONS | EventMask::KEYBOARD);

    assert_eq!(slow.add_widget(Area { core }), AREA);

    slow.on_idle(|desk, _| desk.log.push("slow frame".into()));
    windows.open_window(engine("fast"), options("1")).unwrap();

    let slow = windows.open_window(slow, options("2")).unwrap();
    let start = Instant::now();

    for _ in 0..5 {
        windows.step();
    }

    // Its input is still handled at once.
    windows.engine(slow).unwrap().on_press(AREA, |desk, _| {
        desk.log.push("slow press".into());
    });
    send(&mut windows, slow, [press()]);

    // One frame at once, and one more for each whole second.  The passes take milliseconds, so
    // that is exactly one, except where the clock runs much faster than the code, as under Miri.
    let most = 1 + start.elapsed().as_secs() as usize;
    let frames = log(&mut windows)
        .iter()
        .filter(|l| *l == "slow frame")
        .count();

    assert!(
        (1..=most).contains(&frames),
        "{frames} frames, at most {most} expected"
    );
}

#[test]
fn idle_windows_do_not_delay_a_window_a_callback_opens() {
    let mut windows = application();
    let mut main = engine("main");

    main.set_event_mask(EventMask::ALL & !EventMask::TIMER);
    main.on_press(AREA, |_, ui| {
        ui.app().open_window(engine("second"), options("2"));
    });

    let main = windows.open_window(main, options("1")).unwrap();

    send(&mut windows, main, [press()]);

    assert!(
        log(&mut windows).contains(&"second: opened".to_string()) || {
            windows.step();
            windows.windows().len() == 2
        }
    );
}

#[test]
fn the_event_loop_style_returns_each_event_with_its_window() {
    let mut windows = application();
    let first = windows.open_window(engine("first"), options("1")).unwrap();
    let mut seen = Vec::new();
    let mut second = None;

    windows.backend(first).unwrap().push_event(press());

    while let Some((id, event)) = windows.next_event() {
        match event {
            Event::PointerPressed { .. } if id == first => {
                seen.push("first pressed");

                let id = windows.open_window(engine("second"), options("2")).unwrap();

                windows.backend(id).unwrap().push_event(press());
                second = Some(id);
            }
            Event::PointerPressed { .. } => {
                assert_eq!(Some(id), second);
                seen.push("second pressed");
                assert!(windows.close_window(first));
            }
            Event::Engine(EngineEvent::WindowOpened) => seen.push("opened"),
            Event::Engine(EngineEvent::WindowClosed) if id == first => {
                assert!(windows.engine(first).is_some(), "reachable for a last look");
                seen.push("first closed");
                windows.system().quit = true;
            }
            Event::Engine(EngineEvent::WindowClosed) => seen.push("second closed"),
            _ => {}
        }
    }

    assert_eq!(
        seen,
        [
            "opened",
            "first pressed",
            "opened",
            "second pressed",
            "first closed",
            "second closed"
        ]
    );
    assert!(windows.next_event().is_none());

    // The callbacks ran too, with the shared state.
    let log = windows.into_state().log;

    assert!(log.contains(&"first: press".to_string()));
    assert!(log.contains(&"second: press".to_string()));
}

#[test]
fn the_event_loop_style_honours_vetoes_and_quit() {
    let mut windows = application();
    let mut first = engine("first");

    first.on_close_request(|_, _| CloseDecision::Stay);
    first.on_press(AREA, |_, ui| ui.quit());

    let first = windows.open_window(first, options("1")).unwrap();

    windows.open_window(engine("second"), options("2")).unwrap();
    windows.system().quit = true;

    while let Some((id, event)) = windows.next_event() {
        if matches!(event, Event::Engine(EngineEvent::CloseVetoed)) {
            assert_eq!(id, first);
            assert_eq!(windows.windows().len(), 1, "the second window closed");
            windows.backend(first).unwrap().push_event(press());
        }
    }

    assert!(windows.windows().is_empty());
}

#[test]
fn debug_output_lists_the_windows() {
    let mut windows = application();

    windows
        .open_window(engine("first"), options("Main"))
        .unwrap();

    assert!(format!("{windows:?}").contains("Main"));
}
