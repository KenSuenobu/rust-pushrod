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

//! The Project menu's resource commands in the window: Add, Rename, Duplicate, Delete, and
//! Copy ID Constant, the name prompt, the delete confirmation, and undo and redo.

use std::time::Instant;

use chassis::app::{self, ChassisState, Command, WINDOW_H, WINDOW_W};
use chassis::commands::CommandContext;
use chassis::name_prompt;
use chassis::project::resources::{self, ResourceKind};
use chassis::project::{new_project, open_project, save_project};
use chassis::project_drawer;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::WidgetId;
use pushrod_widgets::alert::Alert;
use pushrod_widgets::text::Text;
use tempfile::TempDir;

/// The widget registry Chassis saves with.
fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    registry
}

/// Draws a few frames and runs what they queued.
fn settle(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), state);
    }
}

/// The window with a new project, `contacts`, open: the form `MainWindow` and an image,
/// `LOGO`, saved.
fn start(dir: &TempDir) -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);
    let root = dir.path().join("contacts");
    let mut project = new_project(&root, &registry()).unwrap();
    let mut file = project.resource_file().unwrap().clone();

    resources::add(&mut file, ResourceKind::Images, "LOGO").unwrap();
    save_project(&mut project, file, &registry()).unwrap();
    app::set_project(&mut state, &mut engine, open_project(&root).unwrap());
    settle(&mut engine, &mut state);
    (engine, state)
}

/// Runs a command, as its menu item or shortcut would.
fn run(engine: &mut Engine<ChassisState>, state: &mut ChassisState, command: Command) {
    assert!(
        engine.trigger_action(state.action(command).unwrap()),
        "{command:?}"
    );
    settle(engine, state);
}

/// Types text into the focused field.
fn type_text(engine: &mut Engine<ChassisState>, state: &mut ChassisState, text: &str) {
    engine.dispatch(InputEvent::Text(text.into()), state);
    settle(engine, state);
}

/// Presses a key.
fn press(engine: &mut Engine<ChassisState>, state: &mut ChassisState, key: Key) {
    engine.dispatch(
        InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        state,
    );
    settle(engine, state);
}

/// Clicks the middle of a widget.
fn click(engine: &mut Engine<ChassisState>, state: &mut ChassisState, id: WidgetId) {
    settle(engine, state);

    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();
    let position = point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    );

    engine.dispatch(InputEvent::MouseMove { position }, state);

    for down in [true, false] {
        let event = if down {
            InputEvent::MouseDown {
                position,
                button: MouseButton::Left,
                clicks: 1,
            }
        } else {
            InputEvent::MouseUp {
                position,
                button: MouseButton::Left,
                clicks: 1,
            }
        };

        engine.dispatch(event, state);
    }

    settle(engine, state);
}

/// Adds a resource through its Add command and the name prompt.
fn add(engine: &mut Engine<ChassisState>, state: &mut ChassisState, command: Command, name: &str) {
    run(engine, state, command);
    assert_eq!(
        engine.widgets().top_modal(),
        Some(state.ids.name_prompt.root)
    );
    type_text(engine, state, name);
    press(engine, state, Key::Return);
}

/// The names in the edited resource file of one kind.
fn names(state: &ChassisState, kind: ResourceKind) -> Vec<String> {
    resources::names(state.resources.as_ref().unwrap(), kind)
}

/// The prompt's message.
fn prompt_message(engine: &mut Engine<ChassisState>, state: &ChassisState) -> String {
    engine
        .widgets()
        .get_as::<Text>(state.ids.name_prompt.message)
        .unwrap()
        .get_text()
}

/// Whether the prompt's OK button is enabled.
fn ok_enabled(engine: &mut Engine<ChassisState>, state: &ChassisState) -> bool {
    engine
        .widgets()
        .get(state.ids.name_prompt.ok)
        .unwrap()
        .is_enabled()
}

/// Returns the open alert's button, by index.
fn alert_button(engine: &mut Engine<ChassisState>, index: usize) -> WidgetId {
    let alert = engine.widgets().top_modal().expect("an alert is open");

    engine
        .widgets()
        .get_as::<Alert>(alert)
        .expect("the dialog is an alert")
        .typed_parts()
        .buttons[index]
}

/// The open alert's message.
fn alert_message(engine: &mut Engine<ChassisState>) -> String {
    let alert = engine.widgets().top_modal().expect("an alert is open");
    let message = engine
        .widgets()
        .get_as::<Alert>(alert)
        .unwrap()
        .typed_parts()
        .message;

    engine.widgets().get_as::<Text>(message).unwrap().get_text()
}

#[test]
fn the_project_menu_lists_the_resource_commands() {
    let project = chassis::commands::MENUS
        .iter()
        .find(|(title, _)| *title == "Project")
        .unwrap();
    let items: Vec<&str> = project
        .1
        .iter()
        .filter_map(|entry| match entry {
            chassis::commands::MenuEntry::Item(command) => Some(command.label()),
            chassis::commands::MenuEntry::Separator
            | chassis::commands::MenuEntry::Recent
            | chassis::commands::MenuEntry::Languages
            | chassis::commands::MenuEntry::EditorThemes
            | chassis::commands::MenuEntry::Assistant => None,
        })
        .collect();

    assert_eq!(
        items,
        [
            "Add Form…",
            "Add Derived Form…",
            "Add Menu…",
            "Add String…",
            "Add Image…",
            "Add Icon…",
            "Add File…",
            "Rename…",
            "Duplicate",
            "Delete Resource…",
            "Copy ID Constant",
            "Generate Code",
            "Check Project",
            "Project Settings…",
            "Package as Flatpak",
            "Check Flatpak Permissions"
        ]
    );
}

#[test]
fn the_commands_need_a_project_and_a_selection() {
    let none = CommandContext::default();
    let project = CommandContext {
        project_open: true,
        ..CommandContext::default()
    };
    let selected = CommandContext {
        resource_selected: true,
        ..project
    };

    assert!(!Command::AddString.applies(&none));
    assert!(Command::AddString.applies(&project));
    assert!(!Command::RenameResource.applies(&project));
    assert!(Command::RenameResource.applies(&selected));
    assert!(Command::CopyIdConstant.applies(&selected));
    assert_eq!(
        Command::RenameResource.shortcut().unwrap().key,
        chassis::commands::RENAME_KEY
    );
}

#[test]
fn adding_a_string_asks_for_its_name_and_selects_it() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    add(&mut engine, &mut state, Command::AddString, "SAVE_FAILED");

    assert_eq!(engine.widgets().top_modal(), None);
    assert_eq!(names(&state, ResourceKind::Strings), ["SAVE_FAILED"]);
    assert_eq!(
        state.drawer_selection,
        Some((ResourceKind::Strings, "SAVE_FAILED".to_string()))
    );
    assert!(state.status.modified);
    assert!(state.can_undo);
}

#[test]
fn the_prompt_refuses_a_bad_name_as_it_is_typed() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    run(&mut engine, &mut state, Command::AddImage);

    // Empty: OK is disabled, with no message.
    assert!(!ok_enabled(&mut engine, &state));
    assert_eq!(prompt_message(&mut engine, &state), "");

    type_text(&mut engine, &mut state, "LOGO");
    assert!(!ok_enabled(&mut engine, &state));
    assert_eq!(
        prompt_message(&mut engine, &state),
        "An image named LOGO already exists"
    );

    // Return does nothing while OK is disabled.
    press(&mut engine, &mut state, Key::Return);
    assert_eq!(
        engine.widgets().top_modal(),
        Some(state.ids.name_prompt.root)
    );

    type_text(&mut engine, &mut state, "2");
    assert!(ok_enabled(&mut engine, &state));
    assert_eq!(prompt_message(&mut engine, &state), "");

    // Escape cancels: nothing is added.
    press(&mut engine, &mut state, Key::Escape);
    assert_eq!(engine.widgets().top_modal(), None);
    assert_eq!(names(&state, ResourceKind::Images), ["LOGO"]);
    assert!(!state.status.modified);
}

#[test]
fn rename_starts_from_the_old_name_and_keeps_the_id() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let file = state.resources.clone().unwrap();
    let id = resources::id_of(&file, ResourceKind::Images, "LOGO");

    project_drawer::select_entry(
        engine.widgets(),
        &state.ids.project_drawer,
        ResourceKind::Images,
        "LOGO",
    );
    chassis::resource_commands::sync_selection(&mut state, &mut engine);
    run(&mut engine, &mut state, Command::RenameResource);

    assert_eq!(
        name_prompt::text(engine.widgets(), &state.ids.name_prompt),
        "LOGO"
    );

    type_text(&mut engine, &mut state, "_SMALL");
    press(&mut engine, &mut state, Key::Return);

    let file = state.resources.as_ref().unwrap();

    assert_eq!(names(&state, ResourceKind::Images), ["LOGO_SMALL"]);
    assert_eq!(
        resources::id_of(file, ResourceKind::Images, "LOGO_SMALL"),
        id
    );
}

#[test]
fn renaming_the_open_form_keeps_it_open_under_its_new_name() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    assert_eq!(
        state.drawer_selection,
        Some((ResourceKind::Forms, "MainWindow".to_string()))
    );

    run(&mut engine, &mut state, Command::RenameResource);
    type_text(&mut engine, &mut state, "List");
    press(&mut engine, &mut state, Key::Return);

    assert_eq!(names(&state, ResourceKind::Forms), ["MainWindowList"]);
    assert_eq!(state.editor.form(), Some("MainWindowList"));
    assert_eq!(state.status.form.as_ref().unwrap().name, "MainWindowList");

    // Undo brings the old name back, still open.
    run(&mut engine, &mut state, Command::Undo);
    assert_eq!(names(&state, ResourceKind::Forms), ["MainWindow"]);
    assert_eq!(state.editor.form(), Some("MainWindow"));

    // Save after a rename moves the handler file (see the form_files tests).
    run(&mut engine, &mut state, Command::Redo);
    run(&mut engine, &mut state, Command::Save);
    assert!(
        dir.path()
            .join("contacts/src/forms/main_window_list.rs")
            .exists()
    );
}

#[test]
fn duplicate_copies_and_selects_the_copy() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    run(&mut engine, &mut state, Command::DuplicateResource);

    assert_eq!(
        names(&state, ResourceKind::Forms),
        ["MainWindow", "MainWindowCopy"]
    );
    assert_eq!(
        state.drawer_selection,
        Some((ResourceKind::Forms, "MainWindowCopy".to_string()))
    );
}

#[test]
fn deleting_a_form_asks_and_says_its_handler_file_is_kept() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    add(&mut engine, &mut state, Command::AddForm, "About");
    run(&mut engine, &mut state, Command::DeleteResource);

    assert_eq!(
        alert_message(&mut engine),
        "It has no handler file. Its ID is never reused."
    );

    // Cancel keeps it.
    let cancel = alert_button(&mut engine, 1);

    click(&mut engine, &mut state, cancel);
    assert_eq!(names(&state, ResourceKind::Forms), ["MainWindow", "About"]);

    // MainWindow has a handler file, which is kept.
    project_drawer::select_entry(
        engine.widgets(),
        &state.ids.project_drawer,
        ResourceKind::Forms,
        "MainWindow",
    );
    chassis::resource_commands::sync_selection(&mut state, &mut engine);
    run(&mut engine, &mut state, Command::DeleteResource);

    assert_eq!(
        alert_message(&mut engine),
        "Its handler file src/forms/main_window.rs is kept: Chassis never deletes your code."
    );

    let delete = alert_button(&mut engine, 0);

    click(&mut engine, &mut state, delete);

    assert_eq!(names(&state, ResourceKind::Forms), ["About"]);
    assert_eq!(
        state.editor.form(),
        Some("About"),
        "the first form left opens"
    );
    assert!(
        dir.path()
            .join("contacts/src/forms/main_window.rs")
            .exists()
    );

    run(&mut engine, &mut state, Command::Undo);
    assert_eq!(names(&state, ResourceKind::Forms), ["MainWindow", "About"]);
}

#[test]
fn an_image_an_icon_shows_cannot_be_deleted() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    add(&mut engine, &mut state, Command::AddIcon, "APP_ICON");
    project_drawer::select_entry(
        engine.widgets(),
        &state.ids.project_drawer,
        ResourceKind::Images,
        "LOGO",
    );
    chassis::resource_commands::sync_selection(&mut state, &mut engine);
    run(&mut engine, &mut state, Command::DeleteResource);

    assert_eq!(
        engine.widgets().top_modal(),
        None,
        "no confirmation is asked"
    );
    assert_eq!(
        state.message,
        "LOGO is used by icon APP_ICON; change or delete that first"
    );
    assert_eq!(names(&state, ResourceKind::Images), ["LOGO"]);
}

#[test]
fn copy_id_constant_copies_the_generated_name() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    project_drawer::select_entry(
        engine.widgets(),
        &state.ids.project_drawer,
        ResourceKind::Images,
        "LOGO",
    );
    chassis::resource_commands::sync_selection(&mut state, &mut engine);
    run(&mut engine, &mut state, Command::CopyIdConstant);

    assert_eq!(
        engine.widgets().take_clipboard_write().as_deref(),
        Some("ids::images::LOGO")
    );
    assert_eq!(state.message, "Copied ids::images::LOGO");

    // A form's constant is in `forms`, in capitals.
    project_drawer::select_entry(
        engine.widgets(),
        &state.ids.project_drawer,
        ResourceKind::Forms,
        "MainWindow",
    );
    chassis::resource_commands::sync_selection(&mut state, &mut engine);
    run(&mut engine, &mut state, Command::CopyIdConstant);

    assert_eq!(
        engine.widgets().take_clipboard_write().as_deref(),
        Some("ids::forms::MAIN_WINDOW")
    );
}

#[test]
fn every_change_undoes_and_redoes() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    add(&mut engine, &mut state, Command::AddString, "FIRST");
    add(&mut engine, &mut state, Command::AddString, "SECOND");
    run(&mut engine, &mut state, Command::DuplicateResource);
    assert_eq!(
        names(&state, ResourceKind::Strings),
        ["FIRST", "SECOND", "SECOND_COPY"]
    );

    let second = resources::id_of(
        state.resources.as_ref().unwrap(),
        ResourceKind::Strings,
        "SECOND",
    );

    run(&mut engine, &mut state, Command::Undo);
    run(&mut engine, &mut state, Command::Undo);
    assert_eq!(names(&state, ResourceKind::Strings), ["FIRST"]);
    assert!(state.can_redo);

    run(&mut engine, &mut state, Command::Redo);
    assert_eq!(names(&state, ResourceKind::Strings), ["FIRST", "SECOND"]);
    assert_eq!(
        resources::id_of(
            state.resources.as_ref().unwrap(),
            ResourceKind::Strings,
            "SECOND"
        ),
        second,
        "a redone add gets the same ID"
    );

    // Opening a project forgets the history.
    let root = dir.path().join("contacts");

    app::set_project(&mut state, &mut engine, open_project(&root).unwrap());
    settle(&mut engine, &mut state);
    assert!(!state.can_undo && !state.can_redo);
}
