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

//! Several windows with the `SDL3` backend (issue #82): each window draws and gets the `SDL3`
//! events that name it, callbacks open and close windows, and both loop styles end with the last
//! window.
//!
//! Runs on SDL's dummy video driver with the software renderer, so no display is needed.  The
//! checks share one test function because SDL's video subsystem is initialized once.

use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, Event, EventMask};
use pushrod::geometry::size;
use pushrod::window::WindowId;
use pushrod_sdl3::sdl3::event::{Event as SdlEvent, WindowEvent};
use pushrod_sdl3::sdl3::mouse::MouseButton;
use pushrod_sdl3::{Application, WindowSettings, run};
use pushrod_widgets::prelude::*;

/// The state the windows share.
#[derive(Debug, Default)]
struct Shared {
    /// The titles of the windows whose button was clicked.
    clicked: Vec<String>,
    /// The window a click opened.
    opened: Option<WindowId>,
}

/// Pushes a left click at (20, 20) in the window with an `SDL3` ID.
fn click(window_id: u32) {
    let events = pushrod_sdl3::sdl3::init().unwrap().event().unwrap();
    let (timestamp, which, mouse_btn) = (0, 0, MouseButton::Left);
    let (clicks, x, y) = (1, 20.0, 20.0);

    events
        .push_event(SdlEvent::MouseButtonDown {
            timestamp,
            window_id,
            which,
            mouse_btn,
            clicks,
            x,
            y,
        })
        .unwrap();
    events
        .push_event(SdlEvent::MouseButtonUp {
            timestamp,
            window_id,
            which,
            mouse_btn,
            clicks,
            x,
            y,
        })
        .unwrap();
}

/// Pushes the user closing the window with an `SDL3` ID.
fn close(window_id: u32) {
    pushrod_sdl3::sdl3::init()
        .unwrap()
        .event()
        .unwrap()
        .push_event(SdlEvent::Window {
            timestamp: 0,
            window_id,
            win_event: WindowEvent::CloseRequested,
        })
        .unwrap();
}

/// Creates an engine with one button that logs the window's title.
fn engine(title: &'static str) -> Engine<Shared> {
    let mut engine: Engine<Shared> = Engine::new(size(120, 60), 500);
    let button = engine.add_widget(Button::new("Press").at(5, 5).size(100, 40));

    engine.on_click(button, move |shared: &mut Shared, _ui| {
        shared.clicked.push(title.to_string());
    });
    engine
}

/// Returns the settings of a small window.
fn settings(title: &str) -> WindowSettings {
    WindowSettings::new(title, size(120, 60))
}

/// Two windows draw, and each gets its own clicks; a callback opens a third.
fn callbacks() {
    let mut app = Application::new(Shared::default()).unwrap();
    let mut first = engine("first");

    // With one window, this would turn presses off in `SDL3` for the second one too.
    first.set_event_mask(EventMask::ALL & !EventMask::POINTER_BUTTONS);

    let first = app.open_window(first, settings("First")).unwrap();
    let mut second = engine("second");

    second.on_event(|shared: &mut Shared, ui, event| {
        if matches!(event, Event::Clicked { .. }) && shared.opened.is_none() {
            let settings = settings("Third").with_parent(ui.window());

            shared.opened = Some(ui.app().open_window(engine("third"), settings));
        }
    });

    let second = app.open_window(second, settings("Second")).unwrap();

    assert!(app.step());

    let ids = [first, second].map(|id| app.backend(id).unwrap().sdl_window_id());

    assert_ne!(ids[0], ids[1]);
    ids.into_iter().for_each(click);

    assert!(app.step());
    assert_eq!(app.state().clicked, ["second"], "the first masks presses");

    for id in [first, second] {
        assert!(app.backend(id).unwrap().texture_count() > 0, "it drew");
    }

    let third = app.state().opened.unwrap();

    assert_eq!(app.window(third).unwrap().parent(), Some(second));

    // The third window is a dialog: its parent takes no clicks, and closing neither asks nor
    // closes the parent.
    let dialog = app.backend(third).unwrap().sdl_window_id();

    click(ids[1]);
    click(dialog);
    close(ids[1]);
    assert!(app.step());
    assert_eq!(app.state().clicked, ["second", "third"]);
    assert_eq!(app.windows().len(), 3);

    close(dialog);
    assert!(app.step());
    close(ids[0]);
    assert!(app.step());
    assert_eq!(app.windows().len(), 1);

    close(ids[1]);
    assert!(!app.step());
}

/// The event-loop style returns both windows' events.
fn event_loop() {
    let mut app = Application::new(Shared::default()).unwrap();
    let first = app.open_window(engine("first"), settings("First")).unwrap();
    let second = app
        .open_window(engine("second"), settings("Second"))
        .unwrap();
    let mut clicked = Vec::new();
    let mut closed = Vec::new();

    while let Some((id, event)) = app.next_event() {
        match event {
            // Each window is closed by a click in the other.
            Event::Clicked { .. } => {
                clicked.push(id);
                assert!(app.close_window(if id == first { second } else { first }));
            }
            Event::Engine(EngineEvent::WindowOpened) if id == second => {
                click(app.backend(first).unwrap().sdl_window_id());
            }
            Event::Engine(EngineEvent::WindowClosed) => {
                closed.push(id);

                if id == second {
                    app.close_window(first);
                }
            }
            _ => {}
        }
    }

    assert_eq!(clicked, [first]);
    assert_eq!(closed, [second, first]);
    assert_eq!(app.into_state().clicked, ["first"]);
}

/// The one-window short form still returns the state when its window closes.
fn one_window() {
    let mut only = engine("only");

    only.on_start(|shared: &mut Shared, ui| {
        shared.clicked.push("started".into());
        ui.shutdown();
    });

    let shared = run(only, settings("Only"), Shared::default()).unwrap();

    assert_eq!(shared.clicked, ["started"]);
}

#[test]
fn several_windows_share_one_sdl_context() {
    if std::env::var_os("SDL_VIDEODRIVER").is_none() {
        // SAFETY: set before any other thread in this test binary reads the environment.
        unsafe { std::env::set_var("SDL_VIDEODRIVER", "dummy") };
    }

    if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
        // SAFETY: as above.
        unsafe { std::env::set_var("SDL_RENDER_DRIVER", "software") };
    }

    callbacks();
    event_loop();
    one_window();
}
