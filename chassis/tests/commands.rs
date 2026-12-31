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

//! Tests for Chassis's commands: their shortcuts, the shortcut text in the menus, which commands
//! apply when, and the command palette.

use std::time::Instant;

use chassis::app::{self, ChassisState, OpenForm, Selection, WINDOW_H, WINDOW_W};
use chassis::build::Phase;
use chassis::commands::{Command, CommandContext, DELETE_KEY, MENUS, MenuEntry, RUN_KEY};
use chassis::workspace;
use pushrod::action::{Shortcut, StandardShortcut};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::input::{InputEvent, Key, Modifiers};
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::command_palette::{CommandPalette, PaletteCommand};
use pushrod_widgets::menu::{Menu, MenuBar, MenuItem, shortcut_label};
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

/// Presses and releases a key, then settles.
fn press(
    engine: &mut Engine<ChassisState>,
    state: &mut ChassisState,
    key: Key,
    modifiers: Modifiers,
) {
    engine.dispatch(
        InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        },
        state,
    );
    engine.dispatch(InputEvent::KeyUp { key, modifiers }, state);
    settle(engine, state);
}

/// Presses a shortcut, then settles.
fn press_shortcut(engine: &mut Engine<ChassisState>, state: &mut ChassisState, shortcut: Shortcut) {
    press(engine, state, shortcut.key, shortcut.modifiers);
}

/// The fictional form from the mockup.
fn contact_dialog() -> OpenForm {
    OpenForm {
        name: "ContactDialog".to_string(),
        widgets: 9,
    }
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

/// Returns whether a command's action is enabled.
fn enabled(engine: &Engine<ChassisState>, state: &ChassisState, command: Command) -> bool {
    engine
        .action(state.action(command).unwrap())
        .unwrap()
        .enabled
}

/// Returns each menu item with its command, in menu order.
fn menu_items(engine: &mut Engine<ChassisState>, state: &ChassisState) -> Vec<(Command, WidgetId)> {
    let menus = engine
        .widgets()
        .get_as::<MenuBar>(state.ids.menu_bar)
        .unwrap()
        .menus();
    let mut found = Vec::new();

    for ((_, entries), menu) in MENUS.iter().zip(menus) {
        let items = engine.widgets().get_as::<Menu>(menu).unwrap().items();

        for (entry, item) in entries.iter().zip(items) {
            if let MenuEntry::Item(command) = entry {
                found.push((*command, item));
            }
        }
    }

    found
}

#[test]
fn the_shortcuts_are_the_familiar_keys() {
    let standard = [
        (Command::New, StandardShortcut::New),
        (Command::Open, StandardShortcut::Open),
        (Command::Save, StandardShortcut::Save),
        (Command::Quit, StandardShortcut::Quit),
        (Command::Undo, StandardShortcut::Undo),
        (Command::Redo, StandardShortcut::Redo),
        (Command::Cut, StandardShortcut::Cut),
        (Command::Copy, StandardShortcut::Copy),
        (Command::Paste, StandardShortcut::Paste),
        (Command::SelectAll, StandardShortcut::SelectAll),
    ];

    for (command, shortcut) in standard {
        assert_eq!(command.shortcut(), Some(shortcut.shortcut()), "{command:?}");
    }

    // Off macOS the command modifier is Ctrl, and Redo is Ctrl+Y.
    assert_eq!(
        StandardShortcut::New.shortcut_for(false),
        Shortcut::new(Key::Char('n'), Modifiers::CTRL)
    );
    assert_eq!(
        StandardShortcut::Redo.shortcut_for(false),
        Shortcut::new(Key::Char('y'), Modifiers::CTRL)
    );

    let none = Modifiers::empty();

    assert_eq!(
        Command::Delete.shortcut(),
        Some(Shortcut::new(Key::Delete, none))
    );
    assert_eq!(
        Command::ToggleInspector.shortcut(),
        Some(Shortcut::new(Key::F(4), none))
    );
    assert_eq!(
        Command::SwitchTab.shortcut(),
        Some(Shortcut::new(Key::F(12), none))
    );
    assert_eq!(
        Command::Run.shortcut(),
        Some(Shortcut::new(Key::F(5), none))
    );
    assert_eq!(
        Command::Stop.shortcut(),
        Some(Shortcut::new(Key::F(5), Modifiers::SHIFT))
    );

    for command in [
        Command::BringToFront,
        Command::SendToBack,
        Command::AlignLeft,
        Command::AlignCenters,
        Command::DistributeVertically,
        Command::GenerateCode,
        Command::CheckProject,
        Command::About,
    ] {
        assert_eq!(command.shortcut(), None, "{command:?}");
    }
}

#[test]
fn no_two_commands_share_a_shortcut() {
    let shortcuts: Vec<Shortcut> = Command::ALL.iter().filter_map(|c| c.shortcut()).collect();

    for (i, a) in shortcuts.iter().enumerate() {
        assert!(!shortcuts[i + 1..].contains(a), "{a:?} is used twice");
    }

    assert!(!shortcuts.contains(&pushrod_extra_widgets::command_palette::default_shortcut()));
}

#[test]
fn every_action_has_its_commands_shortcut() {
    let (engine, state) = start();

    for command in Command::ALL {
        let action = engine.action(state.action(command).unwrap()).unwrap();

        assert_eq!(action.shortcut, command.shortcut(), "{command:?}");
    }
}

#[test]
fn menu_items_show_their_shortcuts() {
    let (mut engine, state) = start();

    for (command, item) in menu_items(&mut engine, &state) {
        let text = engine
            .widgets()
            .get_as::<MenuItem>(item)
            .unwrap()
            .get_shortcut_text();
        let expected = command
            .shortcut()
            .map(|s| shortcut_label(&s))
            .unwrap_or_default();

        assert_eq!(text, expected, "{command:?}");
    }
}

#[test]
fn categories_are_the_menu_titles() {
    assert_eq!(Command::New.category(), "File");
    assert_eq!(Command::Quit.category(), "File");
    assert_eq!(Command::Paste.category(), "Edit");
    assert_eq!(Command::SwitchTab.category(), "View");
    assert_eq!(Command::AlignLeft.category(), "Form");
    assert_eq!(Command::DistributeHorizontally.category(), "Form");
    assert_eq!(Command::CheckProject.category(), "Project");
    assert_eq!(Command::Run.category(), "Run");
    assert_eq!(Command::About.category(), "Help");
}

#[test]
fn applies_follows_the_context() {
    let nothing = CommandContext::default();

    for command in Command::ALL {
        let always = matches!(
            command,
            Command::New
                | Command::NewFromTemplate
                | Command::Open
                | Command::ToggleInspector
                | Command::ToggleOutput
                | Command::Quit
                | Command::About
        );

        assert_eq!(command.applies(&nothing), always, "{command:?}");
    }

    let project = CommandContext {
        project_open: true,
        ..nothing
    };

    for command in [
        Command::Save,
        Command::GenerateCode,
        Command::CheckProject,
        Command::Run,
    ] {
        assert!(command.applies(&project), "{command:?}");
    }

    // While a build or the application runs, Stop takes Run's place.
    let running = CommandContext {
        running: true,
        ..project
    };

    assert!(!Command::Stop.applies(&project));
    assert!(Command::Stop.applies(&running));
    assert!(!Command::Run.applies(&running));

    // Running is not enough to pick a widget: the application must have an agent.
    assert!(!Command::PickWidget.applies(&running));
    assert!(Command::PickWidget.applies(&CommandContext {
        live: true,
        ..running
    }));
    assert!(!Command::Performance.applies(&running));
    assert!(Command::Performance.applies(&CommandContext {
        live: true,
        ..running
    }));

    let empty_form = CommandContext {
        form_open: true,
        ..project
    };

    assert!(Command::Paste.applies(&empty_form));
    assert!(Command::SwitchTab.applies(&empty_form));
    assert!(!Command::SelectAll.applies(&empty_form));
    assert!(Command::SelectAll.applies(&CommandContext {
        widgets: 3,
        ..empty_form
    }));

    let selected = CommandContext {
        selected: true,
        ..nothing
    };

    for command in [
        Command::Cut,
        Command::Copy,
        Command::Delete,
        Command::BringToFront,
        Command::SendToBack,
    ] {
        assert!(!command.applies(&project), "{command:?}");
        assert!(command.applies(&selected), "{command:?}");
    }

    // Aligning and sizing take two widgets; distributing takes three.
    let two = CommandContext {
        arrangeable: 2,
        ..selected
    };
    let three = CommandContext {
        arrangeable: 3,
        ..selected
    };

    for command in Command::ALL.into_iter().filter(|c| c.arrange().is_some()) {
        let distributes = matches!(
            command,
            Command::DistributeHorizontally | Command::DistributeVertically
        );

        assert!(!command.applies(&selected), "{command:?}");
        assert_eq!(command.applies(&two), !distributes, "{command:?}");
        assert!(command.applies(&three), "{command:?}");
    }

    assert!(Command::Undo.applies(&CommandContext {
        can_undo: true,
        ..nothing
    }));
    assert!(Command::Redo.applies(&CommandContext {
        can_redo: true,
        ..nothing
    }));
}

#[test]
fn commands_start_disabled_until_they_apply() {
    let (mut engine, state) = start();

    for command in Command::ALL {
        assert_eq!(
            enabled(&engine, &state, command),
            command.applies(&CommandContext::default()),
            "{command:?}"
        );
    }

    // Their menu items and tool buttons follow.
    for (command, item) in menu_items(&mut engine, &state) {
        let item_enabled = engine.widgets().get(item).unwrap().is_enabled();

        assert_eq!(
            item_enabled,
            enabled(&engine, &state, command),
            "{command:?}"
        );
    }

    let bindings = engine
        .widgets()
        .get_as::<Toolbar>(state.ids.toolbar)
        .unwrap()
        .bindings();

    for (action, button) in bindings {
        let action_enabled = engine.action(action).unwrap().enabled;

        assert_eq!(
            engine.widgets().get(button).unwrap().is_enabled(),
            action_enabled
        );
    }
}

#[test]
fn commands_enable_and_disable_with_the_selection() {
    let (mut engine, mut state) = start();
    let needs_selection = [
        Command::Cut,
        Command::Copy,
        Command::Delete,
        Command::BringToFront,
        Command::SendToBack,
    ];

    app::set_resource_file(&mut state, &mut engine, Some("contacts.prsc"));
    app::set_open_form(&mut state, &mut engine, Some(contact_dialog()));

    for command in [
        Command::Save,
        Command::Paste,
        Command::SelectAll,
        Command::SwitchTab,
        Command::Run,
    ] {
        assert!(enabled(&engine, &state, command), "{command:?}");
    }

    for command in needs_selection {
        assert!(!enabled(&engine, &state, command), "{command:?}");
    }

    app::set_selection(&mut state, &mut engine, Some(ok_button()));

    for command in needs_selection {
        assert!(enabled(&engine, &state, command), "{command:?}");
    }

    app::set_selection(&mut state, &mut engine, None);

    for command in needs_selection {
        assert!(!enabled(&engine, &state, command), "{command:?}");
    }

    app::set_resource_file(&mut state, &mut engine, None);
    assert!(!enabled(&engine, &state, Command::Save));
}

#[test]
fn undo_and_redo_follow_the_history() {
    let (mut engine, mut state) = start();

    app::set_history(&mut state, &mut engine, true, false);
    assert!(enabled(&engine, &state, Command::Undo));
    assert!(!enabled(&engine, &state, Command::Redo));

    app::set_history(&mut state, &mut engine, false, true);
    assert!(!enabled(&engine, &state, Command::Undo));
    assert!(enabled(&engine, &state, Command::Redo));
}

#[test]
fn every_shortcut_runs_its_command_when_it_applies() {
    let (mut engine, mut state) = start();

    app::set_resource_file(&mut state, &mut engine, Some("contacts.prsc"));
    app::set_open_form(&mut state, &mut engine, Some(contact_dialog()));
    app::set_selection(&mut state, &mut engine, Some(ok_button()));
    app::set_history(&mut state, &mut engine, true, true);
    settle(&mut engine, &mut state);

    for command in Command::ALL {
        let Some(shortcut) = command.shortcut() else {
            continue;
        };

        // Undo and Redo really run and change the history; give each shortcut both again.
        // Stop applies only while something runs, when Run does not.
        state.build.phase = if command == Command::Stop {
            Phase::Running
        } else {
            Phase::Idle
        };
        app::set_history(&mut state, &mut engine, true, true);
        state.last_command = None;
        press_shortcut(&mut engine, &mut state, shortcut);

        // Pick Widget needs a running application to look into: `live_inspector.rs` runs it.
        if command == Command::PickWidget {
            assert_eq!(state.last_command, None);
            continue;
        }

        assert_eq!(state.last_command, Some(command), "{command:?}");

        // New and Open open a file chooser; Escape closes it so the next shortcut reaches the
        // window.
        if engine.widgets().top_modal().is_some() {
            press(&mut engine, &mut state, Key::Escape, Modifiers::empty());
        }
    }
}

#[test]
fn a_disabled_commands_shortcut_does_nothing() {
    let (mut engine, mut state) = start();

    press(&mut engine, &mut state, DELETE_KEY, Modifiers::empty());
    press(&mut engine, &mut state, RUN_KEY, Modifiers::empty());
    press_shortcut(&mut engine, &mut state, Command::Save.shortcut().unwrap());
    assert_eq!(state.last_command, None);

    // New always applies.
    press_shortcut(&mut engine, &mut state, Command::New.shortcut().unwrap());
    assert_eq!(state.last_command, Some(Command::New));
}

#[test]
fn f4_still_toggles_the_inspector() {
    let (mut engine, mut state) = start();

    press(
        &mut engine,
        &mut state,
        workspace::INSPECTOR_KEY,
        workspace::INSPECTOR_MODIFIERS,
    );
    assert!(!workspace::inspector_visible(
        engine.widgets(),
        &state.ids.workspace
    ));
}

#[test]
fn ctrl_shift_p_opens_the_palette_with_every_command() {
    let (mut engine, mut state) = start();
    let palette = state.ids.palette;
    let status_y = engine.widgets().absolute_origin(state.ids.status_bar).y;

    assert!(!engine.widgets().is_popup_open(palette));

    press(
        &mut engine,
        &mut state,
        Key::Char('p'),
        Modifiers::CTRL | Modifiers::SHIFT,
    );
    assert!(engine.widgets().is_popup_open(palette));

    let entries = engine
        .widgets()
        .get_as::<CommandPalette>(palette)
        .unwrap()
        .entries()
        .to_vec();

    assert_eq!(entries.len(), Command::ALL.len());

    for command in Command::ALL {
        let action = state.action(command).unwrap();
        let entry = entries
            .iter()
            .find(|e| e.command == PaletteCommand::Action(action))
            .unwrap_or_else(|| panic!("{command:?} is not listed"));

        assert_eq!(entry.label, command.label());
        assert_eq!(entry.category, command.category());
        assert_eq!(
            entry.detail,
            command
                .shortcut()
                .map(|s| shortcut_label(&s))
                .unwrap_or_default()
        );
        assert_eq!(entry.enabled, enabled(&engine, &state, command));
    }

    // The palette floats: the window's column does not make room for it.
    assert_eq!(
        engine.widgets().absolute_origin(state.ids.status_bar).y,
        status_y
    );
}

#[test]
fn choosing_a_command_in_the_palette_runs_it() {
    let (mut engine, mut state) = start();
    let palette = state.ids.palette;

    press(
        &mut engine,
        &mut state,
        Key::Char('p'),
        Modifiers::CTRL | Modifiers::SHIFT,
    );

    engine.dispatch(InputEvent::Text("toggle insp".into()), &mut state);
    settle(&mut engine, &mut state);
    press(&mut engine, &mut state, Key::Return, Modifiers::empty());

    assert_eq!(state.last_command, Some(Command::ToggleInspector));
    assert!(!engine.widgets().is_popup_open(palette));
}

#[test]
fn quit_is_last_in_the_file_menu_after_a_separator() {
    let (_, entries) = MENUS[0];

    assert_eq!(
        entries[entries.len() - 2..],
        [MenuEntry::Separator, MenuEntry::Item(Command::Quit)]
    );
}
