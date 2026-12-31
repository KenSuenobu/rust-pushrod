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

//! Tests for the main window: the menu bar, the toolbar, and the status bar, driven headless.

use std::time::Instant;

use chassis::app::{
    self, ChassisState, Command, MENUS, MenuEntry, OpenForm, STATUS_FIELDS, Selection, StatusInfo,
    WINDOW_H, WINDOW_W,
};
use chassis::build::Phase;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::image_button::{ImageButton, ImagePosition};
use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};
use pushrod_widgets::status_bar::StatusBar;
use pushrod_widgets::text::Text;
use pushrod_widgets::toolbar::Toolbar;

/// Builds the window and lays it out.
fn start() -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);

    settle(&mut engine, &mut state);
    (engine, state)
}

/// Draws and runs a few frames, so layout and parts are up to date.
fn settle(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), state);
    }
}

/// The center of a widget, in window coordinates.
fn center(engine: &mut Engine<ChassisState>, id: WidgetId) -> Point {
    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();

    point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    )
}

/// Clicks the middle of a widget.
fn dismiss_dialog(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    if engine.widgets().top_modal().is_some() {
        engine.dispatch(
            InputEvent::KeyDown {
                key: Key::Escape,
                modifiers: Modifiers::empty(),
                repeat: false,
            },
            state,
        );
        engine.dispatch(
            InputEvent::KeyUp {
                key: Key::Escape,
                modifiers: Modifiers::empty(),
            },
            state,
        );
        settle(engine, state);
    }

    assert!(engine.widgets().top_modal().is_none(), "the dialog closed");
}

fn click(engine: &mut Engine<ChassisState>, state: &mut ChassisState, id: WidgetId) {
    let position = center(engine, id);

    engine.dispatch(InputEvent::MouseMove { position }, state);
    engine.dispatch(
        InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    engine.dispatch(
        InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    settle(engine, state);
}

/// The status bar's field texts, left to right.
fn status_texts(engine: &mut Engine<ChassisState>, state: &ChassisState) -> Vec<String> {
    let fields = engine
        .widgets()
        .get_as::<StatusBar>(state.ids.status_bar)
        .unwrap()
        .fields();

    fields
        .into_iter()
        .map(|id| engine.widgets().get_as::<Text>(id).unwrap().get_text())
        .collect()
}

/// The labels of the toolbar's buttons, left to right.
fn tool_labels(engine: &mut Engine<ChassisState>, state: &ChassisState) -> Vec<String> {
    let items = engine
        .widgets()
        .get_as::<Toolbar>(state.ids.toolbar)
        .unwrap()
        .items();

    items
        .into_iter()
        .map(|id| {
            engine
                .widgets()
                .get_as::<ImageButton>(id)
                .unwrap()
                .get_text()
        })
        .collect()
}

/// The fictional selection from the mockup.
fn ok_button() -> Selection {
    Selection {
        name: "OkButton".to_string(),
        type_name: "Button".to_string(),
        x: 320,
        y: 230,
        width: 90,
        height: 28,
    }
}

/// Opens the fictional project, form, and selection, with history to undo and redo, so every
/// command applies and is enabled.
fn everything_applies(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    app::set_resource_file(state, engine, Some("contacts.prsc"));
    app::set_open_form(
        state,
        engine,
        Some(OpenForm {
            name: "ContactDialog".to_string(),
            widgets: 9,
        }),
    );
    // Enough widgets that aligning and distributing apply too.
    state.arrangeable = 3;
    app::set_selection(state, engine, Some(ok_button()));
    app::set_history(state, engine, true, true);
    settle(engine, state);
}

#[test]
fn the_menu_bar_has_the_eight_menus_in_order() {
    let (mut engine, state) = start();
    let titles = engine
        .widgets()
        .get_as::<MenuBar>(state.ids.menu_bar)
        .unwrap()
        .titles();
    let titles: Vec<String> = titles
        .into_iter()
        .map(|id| engine.widgets().get_as::<MenuItem>(id).unwrap().get_text())
        .collect();

    assert_eq!(
        titles,
        [
            "File", "Edit", "View", "Form", "Project", "Run", "Tools", "Help"
        ]
    );
}

#[test]
fn every_command_is_in_a_menu_exactly_once() {
    for command in Command::ALL {
        let count = MENUS
            .iter()
            .flat_map(|(_, entries)| entries.iter())
            .filter(|entry| **entry == MenuEntry::Item(command))
            .count();

        assert_eq!(count, 1, "{command:?}");
    }
}

#[test]
fn the_toolbar_matches_the_mockup() {
    let (mut engine, state) = start();

    assert_eq!(
        tool_labels(&mut engine, &state),
        ["New", "Open", "Save", "Undo", "Redo", "Run", "SDL2", "SDL3"]
    );

    let items = engine
        .widgets()
        .get_as::<Toolbar>(state.ids.toolbar)
        .unwrap()
        .items();
    // The backend choice follows Run.
    let run = items[items.len() - 3];
    let run = engine.widgets().get_as::<ImageButton>(run).unwrap();

    // Run ▶: the icon after the text.
    assert_eq!(run.image(), app::RUN_ICON);
    assert_eq!(run.get_position(), ImagePosition::Right);
}

#[test]
fn the_bars_stack_from_top_to_bottom_and_fill_the_width() {
    let (mut engine, state) = start();
    let ids = [
        state.ids.menu_bar,
        state.ids.toolbar,
        state.ids.workspace.split,
        state.ids.status_bar,
    ];
    let mut bottom = 0;

    for id in ids {
        let origin = engine.widgets().absolute_origin(id);
        let extent = engine.widgets().get(id).unwrap().get_size();

        assert_eq!(origin.y, bottom, "widget {id} starts where the last ended");
        assert_eq!(extent.w, WINDOW_W);
        bottom = origin.y + extent.h as i32;
    }

    assert_eq!(bottom, WINDOW_H as i32);
}

#[test]
fn toolbar_buttons_run_their_commands() {
    let (mut engine, mut state) = start();

    everything_applies(&mut engine, &mut state);
    let items = engine
        .widgets()
        .get_as::<Toolbar>(state.ids.toolbar)
        .unwrap()
        .items();
    let expected = [
        Command::New,
        Command::Open,
        Command::Save,
        Command::Undo,
        Command::Redo,
        Command::Run,
    ];

    for (button, command) in items.into_iter().zip(expected) {
        // Undo and Redo really run, and change what applies; start each click from everything.
        everything_applies(&mut engine, &mut state);
        click(&mut engine, &mut state, button);
        assert_eq!(state.last_command, Some(command));
        // New and Open open a file chooser; close it so the next button can be clicked.
        dismiss_dialog(&mut engine, &mut state);
    }

    assert_eq!(
        status_texts(&mut engine, &state)[STATUS_FIELDS],
        "Run: no project is open"
    );
}

#[test]
fn menus_open_and_their_items_run_their_commands() {
    let (mut engine, mut state) = start();

    everything_applies(&mut engine, &mut state);
    let bar = state.ids.menu_bar;
    let menus = engine.widgets().get_as::<MenuBar>(bar).unwrap().menus();
    let titles = engine.widgets().get_as::<MenuBar>(bar).unwrap().titles();

    // Edit > Paste.
    click(&mut engine, &mut state, titles[1]);
    assert_eq!(
        engine.widgets().get_as::<MenuBar>(bar).unwrap().open_menu(),
        Some(1)
    );

    let items = engine.widgets().get_as::<Menu>(menus[1]).unwrap().items();
    let paste = items
        .into_iter()
        .find(|&id| engine.widgets().get_as::<MenuItem>(id).unwrap().get_text() == "Paste")
        .unwrap();

    click(&mut engine, &mut state, paste);
    assert_eq!(state.last_command, Some(Command::Paste));
    assert_eq!(
        engine.widgets().get_as::<MenuBar>(bar).unwrap().open_menu(),
        None
    );
}

#[test]
fn every_command_has_an_action_that_runs_its_stub() {
    let (mut engine, mut state) = start();

    everything_applies(&mut engine, &mut state);

    for command in Command::ALL {
        let action = state.action(command).unwrap();

        // Undo and Redo really run, and change what applies; start each one from everything.
        everything_applies(&mut engine, &mut state);

        // Stop applies only while something runs, when Run does not.
        if command == Command::Stop {
            state.build.phase = Phase::Running;
            app::refresh(&mut engine, &state);
        }

        // These need a running application to look into: `live_inspector.rs` runs them.
        if matches!(command, Command::PickWidget | Command::Performance) {
            assert!(!engine.trigger_action(action), "{command:?}");
            continue;
        }

        assert!(engine.trigger_action(action), "{command:?}");
        settle(&mut engine, &mut state);
        assert_eq!(state.last_command, Some(command));
        state.build.phase = Phase::Idle;
    }
}

#[test]
fn the_status_bar_starts_empty() {
    let (mut engine, state) = start();

    assert_eq!(
        status_texts(&mut engine, &state),
        [
            "No project",
            "No form open",
            "No selection",
            "Grid 8 px",
            ""
        ]
    );
}

#[test]
fn the_status_bar_follows_the_selection() {
    let (mut engine, mut state) = start();

    app::set_resource_file(&mut state, &mut engine, Some("contacts.prsc"));
    app::set_open_form(
        &mut state,
        &mut engine,
        Some(OpenForm {
            name: "ContactDialog".to_string(),
            widgets: 9,
        }),
    );
    app::set_selection(&mut state, &mut engine, Some(ok_button()));

    assert_eq!(
        status_texts(&mut engine, &state)[..STATUS_FIELDS],
        [
            "contacts.prsc",
            "ContactDialog · 9 widgets",
            "OkButton (Button)  x 320  y 230  90 × 28",
            "Grid 8 px",
        ]
    );

    // Moving the selection updates the position; clearing it says so.
    let mut moved = ok_button();

    moved.x = 328;
    app::set_selection(&mut state, &mut engine, Some(moved));
    assert_eq!(
        status_texts(&mut engine, &state)[2],
        "OkButton (Button)  x 328  y 230  90 × 28"
    );

    app::set_selection(&mut state, &mut engine, None);
    app::set_grid(&mut state, engine.widgets(), 16);
    assert_eq!(status_texts(&mut engine, &state)[2], "No selection");
    assert_eq!(status_texts(&mut engine, &state)[3], "Grid 16 px");
}

#[test]
fn the_status_fields_sit_on_the_left_and_the_last_fills_the_bar() {
    let (mut engine, mut state) = start();

    app::set_selection(&mut state, &mut engine, Some(ok_button()));

    let bar = engine
        .widgets()
        .get_as::<StatusBar>(state.ids.status_bar)
        .unwrap();
    let widths = bar.field_widths().to_vec();
    let first = bar.fields()[0];

    assert_eq!(widths.len(), STATUS_FIELDS + 1);
    assert_eq!(widths.iter().sum::<u32>(), WINDOW_W - 2);
    assert!(engine.widgets().get(first).unwrap().get_origin().x < 20);
}

#[test]
fn the_last_status_field_follows_the_window_width() {
    let (mut engine, mut state) = start();

    engine.dispatch(InputEvent::Resized(size(900, 600)), &mut state);
    settle(&mut engine, &mut state);

    let widths = engine
        .widgets()
        .get_as::<StatusBar>(state.ids.status_bar)
        .unwrap()
        .field_widths()
        .to_vec();

    assert_eq!(widths.iter().sum::<u32>(), 900 - 2);

    // And back out, wider than it opened.
    engine.dispatch(InputEvent::Resized(size(1400, 900)), &mut state);
    settle(&mut engine, &mut state);

    let bar = engine
        .widgets()
        .get_as::<StatusBar>(state.ids.status_bar)
        .unwrap();

    assert_eq!(bar.get_size().w, 1400);
    assert_eq!(bar.field_widths().iter().sum::<u32>(), 1400 - 2);
    assert_eq!(
        engine.widgets().absolute_origin(state.ids.status_bar).y,
        900 - 24
    );
}

#[test]
fn status_info_formats_one_widget_without_a_plural() {
    let info = StatusInfo {
        form: Some(OpenForm {
            name: "MainForm".to_string(),
            widgets: 1,
        }),
        ..StatusInfo::default()
    };

    assert_eq!(info.fields()[1], "MainForm · 1 widget");
}
