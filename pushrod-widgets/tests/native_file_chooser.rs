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

//! Tests for `FileChooserStyle`: the operating system's dialog where the backend has one, and
//! Pushrod's chooser by default, without one, and when the dialog fails.  The dialog here is
//! scripted, so no real one ever opens.

#[path = "support/native_backend.rs"]
mod native_backend;

use native_backend::{NativeBackend, System};
use pushrod::engine::{Engine, Ui};
use pushrod::error::Error;
use pushrod::event::{EngineEvent, EngineEventKind, Event};
use pushrod::file_dialog::{FileChooserStyle, FileDialog};
use pushrod::geometry::Size;
use pushrod::input::{InputEvent, Key, Modifiers};
use pushrod::root_widget::RootWidget;
use pushrod::widget::WidgetId;
use pushrod::window::{LiveEvents, WindowId, WindowOptions, WindowSet, WindowSystem};
use pushrod_widgets::file_chooser::{FileChooser, FileChooserExt, FileChooserMode};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

const WINDOW: Size = Size { w: 640, h: 480 };

/// What the application saw.
#[derive(Default)]
struct State {
    /// Every completion, in order.
    results: Vec<Option<PathBuf>>,
    /// The kinds of the dialog events, in order.
    events: Vec<EngineEventKind>,
    /// How many rows Pushrod's chooser listed, whenever a file chooser opened.
    listed: Vec<usize>,
    /// Whether a chooser drawn by Pushrod was seen open.
    drawn: bool,
}

const KINDS: [EngineEventKind; 4] = [
    EngineEventKind::ModalOpened,
    EngineEventKind::ModalClosed,
    EngineEventKind::FileChooserOpened,
    EngineEventKind::FileChooserClosed,
];

/// Opens a chooser that stores its answer.
fn choose(ui: &mut Ui<State>, mode: FileChooserMode, filter: &str) -> WidgetId {
    ui.file_chooser(mode, ".", filter, |state: &mut State, _ui, path| {
        state.results.push(path);
    })
    .id()
}

/// Builds an engine that opens one chooser as it starts and records what follows.
fn engine(style: Option<FileChooserStyle>, mode: FileChooserMode) -> Engine<State> {
    let mut engine: Engine<State> = Engine::new(WINDOW, 60);

    if let Some(style) = style {
        engine.set_file_chooser_style(style);
    }

    engine.on_start(move |_, ui| {
        let id = choose(ui, mode, "*.rs; *.toml");

        // Belongs to Pushrod's chooser; harmless while a native dialog is shown.
        FileChooser::add_filter_choice(ui.widgets(), id, "*").unwrap();
    });
    engine.on_engine_event_filtered(&KINDS, |state, ui, event| {
        state.events.push(event.kind());

        if let EngineEvent::FileChooserOpened { id } = event {
            let rows = ui.get::<FileChooser>(*id).map_or(0, |c| c.entries().len());

            state.listed.push(rows);
        }
    });
    engine.on_event(|state, ui, _| state.drawn |= ui.widgets().top_modal().is_some());
    engine
}

/// Runs an engine until its script ends, pressing Escape after a while.
fn run(mut engine: Engine<State>, backend: &mut NativeBackend) -> State {
    backend.script.push_back(InputEvent::Exposed);
    backend.script.push_back(InputEvent::KeyDown {
        key: Key::Escape,
        modifiers: Modifiers::empty(),
        repeat: false,
    });

    let state = engine.run(backend, State::default());
    let left = engine.widgets().top_modal();

    assert_eq!(left, None, "every chooser is closed");
    state
}

const DRAWN: [EngineEventKind; 4] = [
    EngineEventKind::ModalOpened,
    EngineEventKind::FileChooserOpened,
    EngineEventKind::ModalClosed,
    EngineEventKind::FileChooserClosed,
];

const NATIVE: [EngineEventKind; 2] = [
    EngineEventKind::FileChooserOpened,
    EngineEventKind::FileChooserClosed,
];

#[test]
fn the_default_is_pushrods_chooser_even_where_a_native_dialog_exists() {
    let mut backend = NativeBackend::new(WINDOW, true, []);
    let state = run(engine(None, FileChooserMode::Open), &mut backend);

    assert_eq!(state.events, DRAWN);
    assert_eq!(state.results, [None]);
    assert!(state.drawn);
    assert!(backend.system.borrow().shown.is_empty());
}

#[test]
fn a_system_without_a_native_dialog_gets_pushrods_chooser() {
    let mut backend = NativeBackend::new(WINDOW, false, []);
    let style = Some(FileChooserStyle::NativeWhereAvailable);
    let state = run(engine(style, FileChooserMode::Open), &mut backend);

    assert_eq!(state.events, DRAWN);
    assert_eq!(state.results, [None]);
    assert!(state.drawn);
    assert!(backend.system.borrow().shown.is_empty());
}

#[test]
fn the_native_dialog_gets_the_options_and_its_path_reaches_the_completion() {
    let chosen = PathBuf::from("/home/user/projects/main.rs");
    let mut backend = NativeBackend::new(WINDOW, true, [Ok(Some(chosen.clone()))]);
    let style = Some(FileChooserStyle::NativeWhereAvailable);
    let state = run(engine(style, FileChooserMode::Open), &mut backend);
    let system = backend.system.borrow();
    let mut expected = FileDialog::new(false, std::env::current_dir().unwrap());

    expected.patterns = vec!["*.rs".to_string(), "*.toml".to_string()];

    assert_eq!(system.shown, [expected]);
    assert!(system.frames[0] > 0, "the window is drawn before it waits");
    assert_eq!(state.results, [Some(chosen)]);
    assert_eq!(state.events, NATIVE);
    assert_eq!(
        state.listed,
        [0],
        "the folder is not read behind the dialog"
    );
    assert!(!state.drawn);
}

#[test]
fn a_native_save_dialog_that_is_cancelled_completes_with_none() {
    let mut backend = NativeBackend::new(WINDOW, true, [Ok(None)]);
    let style = Some(FileChooserStyle::NativeWhereAvailable);
    let state = run(engine(style, FileChooserMode::Save), &mut backend);

    assert!(backend.system.borrow().shown[0].save);
    assert_eq!(state.results, [None]);
    assert_eq!(state.events, NATIVE);
}

#[test]
fn a_native_dialog_that_fails_is_replaced_by_pushrods_chooser() {
    let mut backend = NativeBackend::new(WINDOW, true, [Err("no dialogs today".to_string())]);
    let mut engine = engine(
        Some(FileChooserStyle::NativeWhereAvailable),
        FileChooserMode::Open,
    );
    let seen = Rc::new(RefCell::new((0, 0)));
    let noted = Rc::clone(&seen);

    engine.on_event(move |_, ui, _| {
        if let Some(chooser) = ui
            .widgets()
            .top_modal()
            .and_then(|id| ui.get::<FileChooser>(id))
        {
            *noted.borrow_mut() = (chooser.entries().len(), chooser.filter_choices().len());
        }
    });

    // Once the chooser is drawn, Tab causes an event with which to look at it.
    backend.script.push_back(InputEvent::Exposed);
    backend.script.push_back(InputEvent::KeyDown {
        key: Key::Tab,
        modifiers: Modifiers::empty(),
        repeat: false,
    });

    let state = run(engine, &mut backend);

    assert!(state.drawn);
    assert!(seen.borrow().0 > 1, "the folder is listed once it is shown");
    assert_eq!(seen.borrow().1, 1, "the added filter choice is there");
    assert_eq!(state.results, [None]);
    assert_eq!(
        state.events,
        [
            EngineEventKind::FileChooserOpened,
            EngineEventKind::ModalOpened,
            EngineEventKind::ModalClosed,
            EngineEventKind::FileChooserClosed,
        ],
        "one chooser opened and closed, as far as the application sees"
    );
}

#[test]
fn a_chooser_removed_before_the_dialog_opens_never_completes() {
    let mut backend = NativeBackend::new(WINDOW, true, []);
    let mut engine: Engine<State> = Engine::new(WINDOW, 60);

    engine.set_file_chooser_style(FileChooserStyle::NativeWhereAvailable);
    engine.on_start(|_, ui| {
        let id = choose(ui, FileChooserMode::Open, "");

        ui.widgets().remove(id).unwrap();
    });

    let state = run(engine, &mut backend);

    assert!(backend.system.borrow().shown.is_empty());
    assert!(state.results.is_empty());
}

#[test]
fn a_dialog_that_is_already_open_is_refused_and_stays_open() {
    let mut backend = NativeBackend::new(WINDOW, true, []);
    let mut engine: Engine<State> = Engine::new(WINDOW, 60);
    let dialog = engine.add_widget(RootWidget::new(Size { w: 200, h: 100 }));

    engine.set_file_chooser_style(FileChooserStyle::NativeWhereAvailable);
    engine.on_start(move |_, ui| {
        ui.open_modal(dialog, |_, _, _| {}).unwrap();

        let again = ui.open_file_dialog(
            dialog,
            FileDialog::new(false, "."),
            |state: &mut State, _ui, _answer| state.results.push(None),
        );

        assert!(matches!(again, Err(Error::Tree { .. })));
        assert_eq!(ui.widgets().top_modal(), Some(dialog));
        assert!(!ui.widgets().get(dialog).unwrap().is_hidden());

        ui.widgets().remove(dialog).unwrap();
    });

    let state = run(engine, &mut backend);

    assert!(backend.system.borrow().shown.is_empty());
    assert!(state.results.is_empty(), "the callback never runs");
}

#[test]
fn a_completion_can_open_the_next_dialog() {
    let mut backend = NativeBackend::new(WINDOW, true, [Ok(Some("a.txt".into())), Ok(None)]);
    let mut engine: Engine<State> = Engine::new(WINDOW, 60);

    engine.set_file_chooser_style(FileChooserStyle::NativeWhereAvailable);
    engine.on_start(|_, ui| {
        ui.file_chooser(FileChooserMode::Open, ".", "", |state, ui, path| {
            state.results.push(path);
            choose(ui, FileChooserMode::Save, "");
        });
    });

    // How many dialogs had been shown when each chooser was announced.
    let opened = Rc::new(RefCell::new(Vec::new()));
    let (noted, system) = (Rc::clone(&opened), Rc::clone(&backend.system));

    engine.on_engine_event_filtered(&[EngineEventKind::FileChooserOpened], move |_, _, _| {
        noted.borrow_mut().push(system.borrow().shown.len());
    });

    let state = run(engine, &mut backend);

    assert_eq!(state.results, [Some("a.txt".into()), None]);
    assert_eq!(backend.system.borrow().shown.len(), 2);
    assert_eq!(
        *opened.borrow(),
        [0, 1],
        "each chooser is announced before its dialog waits for the user"
    );
}

#[test]
fn an_application_driven_loop_shows_native_dialogs_too() {
    let mut engine = engine(
        Some(FileChooserStyle::NativeWhereAvailable),
        FileChooserMode::Open,
    );
    let backend = NativeBackend::new(WINDOW, true, [Ok(Some("a.rs".into()))]);
    let mut events = engine.event_loop(Box::new(backend));
    let mut state = State::default();
    let mut closed = 0;

    while let Some(event) = engine.next_event_with(&mut events, &mut state) {
        if matches!(event, Event::Engine(EngineEvent::FileChooserClosed { .. })) {
            closed += 1;
        }
    }

    assert_eq!(state.results, [Some("a.rs".into())]);
    assert_eq!(state.events, NATIVE);
    assert_eq!(closed, 1, "the loop returns the event as well");
}

/// Opens scripted windows that share one system.
#[derive(Default)]
struct NativeWindows {
    system: Rc<RefCell<System>>,
}

impl WindowSystem for NativeWindows {
    type Backend = NativeBackend;

    fn open(&mut self, _id: WindowId, _options: &WindowOptions) -> Result<NativeBackend, Error> {
        let mut backend = NativeBackend::new(WINDOW, true, []);

        backend.system = Rc::clone(&self.system);
        backend.inner.stay_open = true;
        Ok(backend)
    }

    fn collect(&mut self, _wait: Option<Duration>, _live: &mut LiveEvents<'_>) -> bool {
        false
    }
}

/// Opens two windows: the first engine has the native style set, the second opens the chooser.
fn two_windows() -> (WindowSet<State, NativeWindows>, Rc<RefCell<System>>) {
    let system = Rc::new(RefCell::new(System {
        answers: [Ok(Some("a.rs".into()))].into(),
        ..System::default()
    }));
    let windows = NativeWindows {
        system: Rc::clone(&system),
    };
    let mut windows = WindowSet::new(windows, State::default());
    let mut first: Engine<State> = Engine::new(WINDOW, 60);

    first.set_file_chooser_style(FileChooserStyle::NativeWhereAvailable);

    for (engine, title) in [
        (first, "First"),
        (engine(None, FileChooserMode::Open), "Second"),
    ] {
        windows
            .open_window(engine, WindowOptions::new(title, WINDOW))
            .unwrap();
    }

    (windows, system)
}

#[test]
fn the_style_counts_for_every_window_of_the_application() {
    let (mut windows, system) = two_windows();

    for _ in 0..3 {
        assert!(windows.step());
    }

    assert_eq!(system.borrow().shown.len(), 1);
    assert_eq!(windows.state().results, [Some("a.rs".into())]);

    let second = windows.windows()[1].id();
    let engine = windows.engine(second).unwrap();

    assert_eq!(
        engine.file_chooser_style(),
        FileChooserStyle::NativeWhereAvailable
    );

    engine.set_file_chooser_style(FileChooserStyle::Pushrod);

    let first = windows.windows()[0].id();

    assert_eq!(
        windows.engine(first).unwrap().file_chooser_style(),
        FileChooserStyle::Pushrod
    );
}

#[test]
fn several_windows_in_an_application_driven_loop_show_native_dialogs() {
    let (mut windows, system) = two_windows();

    while let Some((_, event)) = windows.next_event() {
        if matches!(event, Event::Engine(EngineEvent::FileChooserClosed { .. })) {
            break;
        }
    }

    assert_eq!(system.borrow().shown.len(), 1);
    assert_eq!(windows.state().results, [Some("a.rs".into())]);
}

#[test]
fn a_folder_chooser_is_pushrods_even_with_native_dialogs() {
    let mut backend = NativeBackend::new(WINDOW, true, []);
    let style = Some(FileChooserStyle::NativeWhereAvailable);
    let state = run(engine(style, FileChooserMode::Folder), &mut backend);

    assert_eq!(state.events, DRAWN);
    assert!(state.drawn);
    assert!(backend.system.borrow().shown.is_empty());
}
