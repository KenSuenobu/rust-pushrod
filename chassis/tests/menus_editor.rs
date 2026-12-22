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

//! Tests for the menu editor (#201): creating, nesting, and reordering items, binding them to
//! actions by name, check items, shortcuts, mnemonics, the preview, and loading the menu at run
//! time by ID.  Sample data is fictional.

use std::time::Instant;

use chassis::app::{self, ChassisState, Command, WINDOW_H, WINDOW_W};
use chassis::editors::menus::{
    self, CHECKED_LABEL, ItemKind, NEW_ITEM_ACTION, NEW_ITEM_LABEL, SEPARATOR_LABEL, SUBMENU_LABEL,
};
use chassis::editors::page::{HEADER_H, ROW_H};
use chassis::project::resources::ResourceKind;
use chassis::project::{new_project, open_project, save_project};
use pushrod::action::Action;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, MAX_MENU_DEPTH, MenuItem, MenuKind, MenuResource, ObjectRecord};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::resource::{MenuId, Resources};
use pushrod::widget::WidgetId;
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::menu::{Menu, MenuBar, bind_menu_actions, menu_bar_from_resource};
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use tempfile::TempDir;

/// The sample menu's name.
const MAIN: &str = "MAIN_MENU";

fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    registry
}

/// The sample menu bar: `_File` holding `_Save` (Ctrl+S), a separator, and `_Recent` holding
/// `_Clear`; then `_View` holding `_Word wrap`, a check item.
fn sample_menu() -> MenuResource {
    MenuResource::new(
        MenuKind::Bar,
        vec![
            MenuItem::submenu(
                "_File",
                vec![
                    MenuItem::command("_Save", "save").with_shortcut("Ctrl+S"),
                    MenuItem::Separator,
                    MenuItem::submenu("_Recent", vec![MenuItem::command("_Clear", "clear_recent")]),
                ],
            ),
            MenuItem::submenu(
                "_View",
                vec![MenuItem::command("_Word wrap", "word_wrap").with_check(true)],
            ),
        ],
    )
}

/// A resource file holding a form and the sample menu.
fn sample_file() -> FormFile {
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("pushrod.panel"));

    file.add_form("MainWindow", root);
    file.resources.menus.add(MAIN, sample_menu()).unwrap();
    file
}

/// The sample menu in a resource file.
fn main_menu(file: &FormFile) -> &MenuResource {
    menus::menu(file, MAIN).unwrap()
}

/// Runs the engine a few frames.
fn settle(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), state);
    }
}

/// Opens the window on a project holding the sample menu, with the menu editor open on it.
fn start(dir: &TempDir) -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);
    let root = dir.path().join("notes");
    let mut project = new_project(&root, &registry()).unwrap();
    let mut file = project.resource_file().unwrap().clone();

    file.resources.menus.add(MAIN, sample_menu()).unwrap();
    save_project(&mut project, file, &registry()).unwrap();
    app::set_project(&mut state, &mut engine, open_project(&root).unwrap());
    assert!(app::open_resource(
        &mut state,
        &mut engine,
        ResourceKind::Menus,
        MAIN
    ));
    settle(&mut engine, &mut state);
    (engine, state)
}

/// Clicks a point with the left button.
fn click_at(engine: &mut Engine<ChassisState>, state: &mut ChassisState, x: i32, y: i32) {
    let position = point(x, y);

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

/// Clicks the middle of a widget.
fn click(engine: &mut Engine<ChassisState>, state: &mut ChassisState, id: WidgetId) {
    settle(engine, state);

    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();

    click_at(
        engine,
        state,
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    );
}

/// Clicks a row of the editor's table.
fn click_row(engine: &mut Engine<ChassisState>, state: &mut ChassisState, row: usize) {
    settle(engine, state);

    let table = state.ids.menus.table;
    let origin = engine.widgets().absolute_origin(table);

    click_at(
        engine,
        state,
        origin.x + 40,
        origin.y + 1 + HEADER_H as i32 + row as i32 * ROW_H as i32 + ROW_H as i32 / 2,
    );
}

/// Runs a command.
fn run(engine: &mut Engine<ChassisState>, state: &mut ChassisState, command: Command) {
    assert!(engine.trigger_action(state.action(command).unwrap()));
    settle(engine, state);
}

/// The menu bar in the preview, if it shows one.
fn preview_bar(engine: &mut Engine<ChassisState>, preview: WidgetId) -> Option<WidgetId> {
    let cache: &pushrod::cache::WidgetCache = engine.widgets();

    cache
        .children_of(preview)
        .iter()
        .copied()
        .find(|&id| cache.get_as::<MenuBar>(id).is_some())
}

/// The edited resource file.
fn file(state: &ChassisState) -> &FormFile {
    state.resources.as_ref().unwrap()
}

/// The labels of the table's rows, in order.
fn labels(state: &ChassisState) -> Vec<String> {
    menus::rows(file(state), MAIN)
        .into_iter()
        .map(|row| row.cells()[0].clone())
        .collect()
}

#[test]
fn rows_list_every_item_with_nested_items_indented() {
    let file = sample_file();
    let rows = menus::rows(&file, MAIN);
    let cells: Vec<Vec<String>> = rows.iter().map(menus::MenuRow::cells).collect();

    assert_eq!(rows.len(), 7);
    assert_eq!(cells[0], ["_File", "F", SUBMENU_LABEL, "", ""]);
    assert_eq!(cells[1], ["    _Save", "S", "save", "Ctrl+S", ""]);
    assert_eq!(cells[2], ["    (separator)", "", "", "", ""]);
    assert_eq!(cells[3], ["    _Recent", "R", SUBMENU_LABEL, "", ""]);
    assert_eq!(cells[4], ["        _Clear", "C", "clear_recent", "", ""]);
    assert_eq!(
        cells[6],
        ["    _Word wrap", "W", "word_wrap", "", CHECKED_LABEL]
    );
    assert_eq!(rows[4].path, [0, 2, 0]);
    assert_eq!(rows[4].depth(), 2);
    assert_eq!(rows[2].kind, ItemKind::Separator);
    assert!(cells[2][0].ends_with(SEPARATOR_LABEL));
    assert!(menus::rows(&file, "MISSING").is_empty());
}

#[test]
fn items_are_added_after_the_selection_or_at_the_end() {
    let mut file = sample_file();

    assert_eq!(
        menus::insert(&mut file, MAIN, Some(&[0, 0]), menus::new_command()).unwrap(),
        [0, 1]
    );
    assert_eq!(
        menus::insert(&mut file, MAIN, None, menus::new_submenu()).unwrap(),
        [2]
    );

    let added = menus::item(&file, MAIN, &[0, 1]).unwrap();

    assert_eq!(*added, MenuItem::command(NEW_ITEM_LABEL, NEW_ITEM_ACTION));
    assert!(menus::insert(&mut file, MAIN, Some(&[9, 9]), MenuItem::Separator).is_err());
    assert!(menus::insert(&mut file, "MISSING", None, MenuItem::Separator).is_err());
}

#[test]
fn items_move_up_and_down_within_their_list() {
    let mut file = sample_file();

    assert_eq!(
        menus::move_item(&mut file, MAIN, &[0, 0], false).unwrap(),
        [0, 1]
    );
    assert_eq!(
        *menus::item(&file, MAIN, &[0, 0]).unwrap(),
        MenuItem::Separator
    );
    assert_eq!(
        menus::move_item(&mut file, MAIN, &[0, 1], true).unwrap(),
        [0, 0]
    );
    assert!(menus::move_item(&mut file, MAIN, &[0, 0], true).is_err());
    assert!(menus::move_item(&mut file, MAIN, &[1], false).is_err());
    assert_eq!(*main_menu(&file), sample_menu());
}

#[test]
fn indent_moves_into_the_submenu_above_and_outdent_moves_out() {
    let mut file = sample_file();

    // `_View` goes into `_File`, at its end.
    assert_eq!(menus::indent(&mut file, MAIN, &[1]).unwrap(), [0, 3]);
    assert_eq!(main_menu(&file).items.len(), 1);
    // Back out, just after `_File`.
    assert_eq!(menus::outdent(&mut file, MAIN, &[0, 3]).unwrap(), [1]);
    assert_eq!(*main_menu(&file), sample_menu());

    // `_Save` has no submenu above it; a top-level item cannot move out.
    assert!(menus::indent(&mut file, MAIN, &[0, 0]).is_err());
    assert!(menus::outdent(&mut file, MAIN, &[0]).is_err());
    assert_eq!(*main_menu(&file), sample_menu());
}

#[test]
fn indent_refuses_to_nest_deeper_than_the_file_allows() {
    let mut items = vec![MenuItem::Separator];

    for _ in 1..MAX_MENU_DEPTH {
        items = vec![MenuItem::submenu("More", items)];
    }

    items.insert(0, MenuItem::submenu("Deep", Vec::new()));
    items.swap(0, 1);

    let mut file = FormFile::new();

    file.resources
        .menus
        .add(MAIN, MenuResource::new(MenuKind::Bar, items))
        .unwrap();

    // The 16-level chain is first; moving the empty submenu into it is fine, but moving the
    // chain into the empty submenu would make 17 levels.
    let before = main_menu(&file).clone();

    assert!(menus::indent(&mut file, MAIN, &[1]).is_ok());

    file.resources.menus.get_mut(1).unwrap().items = before.items.clone();
    file.resources.menus.get_mut(1).unwrap().items.swap(0, 1);

    assert!(menus::indent(&mut file, MAIN, &[1]).is_err());
}

#[test]
fn delete_takes_a_submenu_with_its_items() {
    let mut file = sample_file();

    menus::delete(&mut file, MAIN, &[0, 2]).unwrap();
    assert_eq!(menus::rows(&file, MAIN).len(), 5);
    assert!(menus::delete(&mut file, MAIN, &[0, 9]).is_err());
}

#[test]
fn items_bind_to_actions_by_name_with_shortcuts_and_check_marks() {
    let mut file = sample_file();
    let save = [0, 0];

    menus::set_label(&mut file, MAIN, &save, "Save _As").unwrap();
    menus::set_action(&mut file, MAIN, &save, "  save_as ").unwrap();
    menus::set_shortcut(&mut file, MAIN, &save, "Ctrl+Shift+S").unwrap();
    menus::set_checkable(&mut file, MAIN, &save, true).unwrap();
    menus::set_checked(&mut file, MAIN, &save, true).unwrap();
    menus::set_enabled(&mut file, MAIN, &save, false).unwrap();

    let row = &menus::rows(&file, MAIN)[1];

    assert_eq!(row.label, "Save _As");
    assert_eq!(row.action, "save_as");
    assert_eq!(row.shortcut, "Ctrl+Shift+S");
    assert_eq!(row.check, Some(true));
    assert!(!row.enabled);
    assert_eq!(row.cells()[1], "A");

    // An ordinary command again: no check mark either.
    menus::set_checkable(&mut file, MAIN, &save, false).unwrap();
    menus::set_shortcut(&mut file, MAIN, &save, " ").unwrap();
    assert_eq!(menus::rows(&file, MAIN)[1].check, None);
    assert_eq!(menus::rows(&file, MAIN)[1].shortcut, "");
    assert!(menus::set_checked(&mut file, MAIN, &save, true).is_err());

    // Refusals: spaces in an action, an empty label, properties a separator does not have.
    assert!(menus::set_action(&mut file, MAIN, &save, "save as").is_err());
    assert!(menus::set_label(&mut file, MAIN, &save, "  ").is_err());
    assert!(menus::set_label(&mut file, MAIN, &[0, 1], "Line").is_err());
    assert!(menus::set_action(&mut file, MAIN, &[0], "file").is_err());
    assert_eq!(menus::mnemonic("_Recent"), Some('r'));
    assert_eq!(menus::mnemonic("Recent"), None);
}

#[test]
fn a_menu_switches_between_a_menu_bar_and_a_context_menu() {
    let mut file = sample_file();

    assert_eq!(
        menus::toggle_kind(&mut file, MAIN).unwrap(),
        MenuKind::Context
    );
    assert_eq!(menus::kind_label(MenuKind::Context), "Context menu");
    assert_eq!(menus::toggle_kind(&mut file, MAIN).unwrap(), MenuKind::Bar);
    assert_eq!(menus::kind_label(MenuKind::Bar), "Menu bar");
}

#[test]
fn menus_load_at_run_time_by_id_and_bind_their_actions() {
    let file = sample_file();
    let id = file.resources.menus.by_name(MAIN).unwrap().id;
    let resources = Resources::from_bytes(&file.to_bytes().unwrap()).unwrap();
    let resource = resources.menu(MenuId(id)).unwrap();
    let mut engine: Engine = Engine::new(size(400, 300), 30);
    let save = engine.add_action(Action::new("Save").named("save"));
    let bar = engine.add_widget(menu_bar_from_resource(resource).size(400, 24));
    let unbound = bind_menu_actions(&mut engine, bar);
    let menus = engine.widgets().get_as::<MenuBar>(bar).unwrap().menus();
    let save_item = engine.widgets().get_as::<Menu>(menus[0]).unwrap().items()[0];

    assert_eq!(menus.len(), 2);
    assert_eq!(engine.actions().bound_action(save_item), Some(save));
    // Menu by menu: _File, _View, then the _Recent submenu.
    assert_eq!(unbound, ["word_wrap", "clear_recent"]);
}

#[test]
fn opening_a_menu_shows_its_items_and_a_live_preview() {
    let dir = TempDir::new().unwrap();
    let (mut engine, state) = start(&dir);
    let ids = state.ids.menus;

    assert!(state.menus.open);
    assert!(!engine.widgets().get(ids.root).unwrap().is_hidden());
    assert!(
        engine
            .widgets()
            .get(state.ids.editor_tabs.tabs)
            .unwrap()
            .is_hidden()
    );
    assert_eq!(
        engine
            .widgets()
            .get_as::<Button>(ids.kind)
            .unwrap()
            .get_text(),
        "Menu bar"
    );

    let bar = preview_bar(&mut engine, ids.preview).expect("the preview shows a menu bar");

    assert_eq!(
        engine
            .widgets()
            .get_as::<MenuBar>(bar)
            .unwrap()
            .menus()
            .len(),
        2
    );
    assert_eq!(
        engine
            .widgets()
            .get_as::<Text>(ids.preview_hint)
            .unwrap()
            .get_text(),
        "Click a title to open its menu"
    );

    // Nothing is selected, so the item buttons wait for a selection.
    assert!(!engine.widgets().get(ids.delete).unwrap().is_enabled());
    assert!(engine.widgets().get(ids.add_item).unwrap().is_enabled());
}

#[test]
fn clicking_a_row_selects_the_item_and_fills_the_side_pane() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let ids = state.ids.menus;

    click_row(&mut engine, &mut state, 1);

    assert_eq!(state.menus.selected, Some(vec![0, 0]));
    assert_eq!(
        engine
            .widgets()
            .get_as::<TextField>(ids.label)
            .unwrap()
            .text(),
        "_Save"
    );
    assert_eq!(
        engine
            .widgets()
            .get_as::<TextField>(ids.action)
            .unwrap()
            .text(),
        "save"
    );
    assert_eq!(
        engine
            .widgets()
            .get_as::<TextField>(ids.shortcut)
            .unwrap()
            .text(),
        "Ctrl+S"
    );
    assert!(
        engine
            .widgets()
            .get_as::<CheckBox>(ids.enabled)
            .unwrap()
            .is_checked()
    );
    assert!(!engine.widgets().get(ids.checked).unwrap().is_enabled());
    assert!(engine.widgets().get(ids.delete).unwrap().is_enabled());
}

#[test]
fn the_buttons_create_nest_and_reorder_items_as_undoable_steps() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let ids = state.ids.menus;

    click_row(&mut engine, &mut state, 1);
    click(&mut engine, &mut state, ids.add_item);

    assert_eq!(state.menus.selected, Some(vec![0, 1]));
    assert_eq!(labels(&state)[2], format!("    {NEW_ITEM_LABEL}"));

    click(&mut engine, &mut state, ids.up);
    assert_eq!(state.menus.selected, Some(vec![0, 0]));
    assert_eq!(labels(&state)[1], format!("    {NEW_ITEM_LABEL}"));

    click(&mut engine, &mut state, ids.add_submenu);
    assert_eq!(state.menus.selected, Some(vec![0, 1]));

    click(&mut engine, &mut state, ids.down);
    assert_eq!(state.menus.selected, Some(vec![0, 2]));

    // _File is now: New item, _Save, New menu, the separator, _Recent.  The separator is just
    // under the new submenu: Indent moves it in, Outdent back out.
    assert_eq!(
        *menus::item(file(&state), MAIN, &[0, 3]).unwrap(),
        MenuItem::Separator
    );
    state.menus.selected = Some(vec![0, 3]);
    app::refresh(&mut engine, &state);
    click(&mut engine, &mut state, ids.indent);
    assert_eq!(state.menus.selected, Some(vec![0, 2, 0]));
    click(&mut engine, &mut state, ids.outdent);
    assert_eq!(state.menus.selected, Some(vec![0, 3]));

    click(&mut engine, &mut state, ids.delete);
    assert!(
        menus::rows(file(&state), MAIN)
            .iter()
            .all(|row| row.kind != ItemKind::Separator)
    );

    // Each step is undone on its own: undo the delete, the two moves, then everything else.
    run(&mut engine, &mut state, Command::Undo);
    assert!(labels(&state).contains(&format!("    {SEPARATOR_LABEL}")));

    for _ in 0..6 {
        run(&mut engine, &mut state, Command::Undo);
    }

    assert_eq!(*main_menu(file(&state)), sample_menu());
}

#[test]
fn return_in_the_fields_keeps_the_label_action_and_shortcut() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let ids = state.ids.menus;

    click_row(&mut engine, &mut state, 1);

    for (field, text) in [
        (ids.label, "_Store"),
        (ids.action, "store"),
        (ids.shortcut, "Ctrl+T"),
    ] {
        engine.widgets().set_focus(field);
        engine
            .widgets()
            .get_as_mut::<TextField>(field)
            .unwrap()
            .set_text(text);
        engine.dispatch(
            InputEvent::KeyDown {
                key: Key::Return,
                modifiers: Modifiers::empty(),
                repeat: false,
            },
            &mut state,
        );
        settle(&mut engine, &mut state);
    }

    let row = &menus::rows(file(&state), MAIN)[1];

    assert_eq!(
        (
            row.label.as_str(),
            row.action.as_str(),
            row.shortcut.as_str()
        ),
        ("_Store", "store", "Ctrl+T")
    );

    // A refused action name says why and changes nothing.
    engine.widgets().set_focus(ids.action);
    engine
        .widgets()
        .get_as_mut::<TextField>(ids.action)
        .unwrap()
        .set_text("store it");
    engine.dispatch(
        InputEvent::KeyDown {
            key: Key::Return,
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        &mut state,
    );
    settle(&mut engine, &mut state);

    assert!(state.message.contains("not an action name"));
    assert_eq!(menus::rows(file(&state), MAIN)[1].action, "store");
}

#[test]
fn check_boxes_make_a_check_item_and_the_kind_button_switches_the_menu() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let ids = state.ids.menus;

    click_row(&mut engine, &mut state, 1);
    click(&mut engine, &mut state, ids.checkable);
    assert_eq!(menus::rows(file(&state), MAIN)[1].check, Some(false));

    click(&mut engine, &mut state, ids.checked);
    assert_eq!(menus::rows(file(&state), MAIN)[1].check, Some(true));

    click(&mut engine, &mut state, ids.kind);
    assert_eq!(main_menu(file(&state)).kind, MenuKind::Context);
    assert_eq!(
        engine
            .widgets()
            .get_as::<Button>(ids.kind)
            .unwrap()
            .get_text(),
        "Context menu"
    );
    assert!(preview_bar(&mut engine, ids.preview).is_none());
    assert_eq!(
        engine
            .widgets()
            .get_as::<Text>(ids.preview_hint)
            .unwrap()
            .get_text(),
        "Right-click here to open it"
    );
}

#[test]
fn a_renamed_menu_stays_open_under_its_new_name() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let mut file = file(&state).clone();

    chassis::project::resources::rename(&mut file, ResourceKind::Menus, MAIN, "APP_MENU").unwrap();
    state.resources = Some(file);
    state.drawer_selection = Some((ResourceKind::Menus, "APP_MENU".to_string()));
    app::refresh(&mut engine, &state);

    let shown = menus::current_menu(
        &state.menus,
        state.resources.as_ref().unwrap(),
        state.drawer_selection.as_ref(),
    );

    assert_eq!(shown.as_deref(), Some("APP_MENU"));
}
