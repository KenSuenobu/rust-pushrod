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

//! Tests for the designer's clipboard (Cut, Copy, Paste, Duplicate), Delete, merged nudges, and
//! that every change undoes and redoes exactly.

use std::time::Instant;

use chassis::app::{self, ChassisState, Command, OpenForm, WINDOW_H, WINDOW_W};
use chassis::designer::history::{self, copy_name, subtree};
use chassis::editors::references::widget_name;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, NO_OBJECT, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers};
use pushrod::widget::WidgetId;

/// The form the tests design.
const FORM: &str = "ContactDialog";

/// Builds the window, lays it out, and opens [`contact_file`]'s form.
fn start() -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);

    settle(&mut engine, &mut state);
    state.resources = Some(contact_file());
    app::set_open_form(
        &mut state,
        &mut engine,
        Some(OpenForm {
            name: FORM.into(),
            widgets: 4,
        }),
    );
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

/// Returns a button object.
fn button(text: &str, x: i32, y: i32) -> ObjectRecord {
    let mut record = ObjectRecord::new("pushrod.button");

    record.x = x;
    record.y = y;
    record.width = 90;
    record.height = 28;
    record
        .properties
        .push(Property::named("text", FormValue::Text(text.into())));
    record
}

/// A resource file with one form: a 400 by 300 panel (object 0) holding an OK button (object
/// 1, `OK_BUTTON`) at (200, 150), a Cancel button with no name (object 2) at (100, 150), and a
/// group box (object 3, `DETAILS`) at (20, 20) holding a Help button (object 4, `HELP_BUTTON`).
fn contact_file() -> FormFile {
    let mut file = FormFile::new();
    let mut dialog = ObjectRecord::new("pushrod.panel");

    dialog.width = 400;
    dialog.height = 300;

    let dialog = file.add_object(None, dialog);

    file.add_object(Some(dialog), button("OK", 200, 150));
    file.add_object(Some(dialog), button("Cancel", 100, 150));

    let mut group = ObjectRecord::new("pushrod.group_box");

    group.x = 20;
    group.y = 20;
    group.width = 160;
    group.height = 100;
    group
        .properties
        .push(Property::named("title", FormValue::Text("Details".into())));

    let group = file.add_object(Some(dialog), group);

    file.add_object(Some(group), button("Help", 10, 30));
    file.add_symbol(SymbolKind::Id, 1, "OK_BUTTON");
    file.add_symbol(SymbolKind::Id, 3, "DETAILS");
    file.add_symbol(SymbolKind::Id, 4, "HELP_BUTTON");
    file.add_form(FORM, dialog);
    file
}

/// Returns the edited resource file.
fn file(state: &ChassisState) -> &FormFile {
    state.resources.as_ref().unwrap()
}

/// Returns a widget on the surface by object number.
fn widget(state: &ChassisState, object: u32) -> Option<WidgetId> {
    state.designer.form().unwrap().id(object)
}

/// Selects widgets by object number.
fn select(engine: &mut Engine<ChassisState>, state: &mut ChassisState, objects: &[u32]) {
    let ids: Vec<WidgetId> = objects
        .iter()
        .map(|&object| widget(state, object).unwrap())
        .collect();

    engine.widgets().set_design_selection(&ids);
    settle(engine, state);
}

/// Runs a command through its action, as its menu item does.
fn run(engine: &mut Engine<ChassisState>, state: &mut ChassisState, command: Command) {
    assert!(engine.trigger_action(state.action(command).unwrap()));
    settle(engine, state);
}

/// Presses a key.
fn key(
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

/// Undoes the last change.
fn undo(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    assert!(engine.undo(state));
    settle(engine, state);
}

/// Redoes the last undone change.
fn redo(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    assert!(engine.redo(state));
    settle(engine, state);
}

/// Returns a widget's origin relative to its parent.
fn origin(engine: &mut Engine<ChassisState>, id: WidgetId) -> Point {
    engine.widgets().get(id).unwrap().get_origin()
}

/// Returns the ID symbol names in the file.
fn names(state: &ChassisState) -> Vec<String> {
    let mut names: Vec<String> = file(state)
        .symbols
        .iter()
        .filter(|s| s.kind == SymbolKind::Id)
        .map(|s| s.name.clone())
        .collect();

    names.sort();
    names
}

/// Returns the children of the form's root widget, in stacking order.
fn form_children(engine: &mut Engine<ChassisState>, state: &ChassisState) -> Vec<WidgetId> {
    let root = state.designer.form().unwrap().root();

    engine.widgets().children_of(root).to_vec()
}

#[test]
fn a_copy_is_named_with_the_first_free_number() {
    let file = contact_file();

    assert_eq!(copy_name(&file, "OK_BUTTON"), "OK_BUTTON1");
    assert_eq!(copy_name(&file, "TextField1"), "TextField1");

    let mut taken = file.clone();

    taken.add_symbol(SymbolKind::Id, 2, "TextField1");
    assert_eq!(copy_name(&taken, "TextField1"), "TextField2");
    assert_eq!(copy_name(&taken, "TextField12"), "TextField2");
    assert_eq!(copy_name(&taken, "42"), "Widget1");
}

#[test]
fn a_subtree_lists_each_object_before_its_children() {
    let file = contact_file();

    assert_eq!(subtree(&file, 0), vec![0, 1, 2, 3, 4]);
    assert_eq!(subtree(&file, 3), vec![3, 4]);
    assert_eq!(subtree(&file, 1), vec![1]);
}

#[test]
fn delete_removes_the_selection_and_undo_puts_the_same_widgets_back_in_place() {
    let (mut engine, mut state) = start();
    let before = file(&state).clone();
    let order = form_children(&mut engine, &state);
    let (ok, group, help) = (
        widget(&state, 1).unwrap(),
        widget(&state, 3).unwrap(),
        widget(&state, 4).unwrap(),
    );

    // The group box takes the button inside it along.
    select(&mut engine, &mut state, &[1, 3]);
    run(&mut engine, &mut state, Command::Delete);

    assert_eq!(widget(&state, 1), None);
    assert_eq!(widget(&state, 3), None);
    assert_eq!(widget(&state, 4), None);
    assert_eq!(file(&state).children(0), vec![2]);
    assert_eq!(names(&state), Vec::<String>::new());
    assert_eq!(file(&state).objects[1].parent, NO_OBJECT);
    assert!(engine.widgets().design_selection().is_empty());
    assert_eq!(state.status.form.as_ref().unwrap().widgets, 1);
    assert!(file(&state).validate().is_ok());
    assert!(state.can_undo);

    // Undo: the very same widgets, in the same places, and the file exactly as it was.
    undo(&mut engine, &mut state);

    assert_eq!(file(&state), &before);
    assert_eq!(widget(&state, 1), Some(ok));
    assert_eq!(widget(&state, 3), Some(group));
    assert_eq!(widget(&state, 4), Some(help));
    assert_eq!(form_children(&mut engine, &state), order);
    assert!(!engine.widgets().get(ok).unwrap().is_hidden());
    assert_eq!(engine.widgets().design_selection(), &[ok, group]);
    assert_eq!(state.status.form.as_ref().unwrap().widgets, 4);

    // Redo deletes them again.
    redo(&mut engine, &mut state);
    assert_eq!(widget(&state, 1), None);
    assert_eq!(file(&state).children(0), vec![2]);
}

#[test]
fn the_delete_key_deletes_and_a_text_field_keeps_the_keyboard() {
    let (mut engine, mut state) = start();

    // The palette's search field has the keyboard: the form is left alone.
    select(&mut engine, &mut state, &[2]);
    engine
        .widgets()
        .set_focus(state.widget_palette.search_field);
    key(&mut engine, &mut state, Key::Delete, Modifiers::empty());
    assert!(widget(&state, 2).is_some());

    engine.widgets().clear_focus();
    key(&mut engine, &mut state, Key::Delete, Modifiers::empty());
    assert_eq!(widget(&state, 2), None);
    assert_eq!(file(&state).children(0), vec![1, 3]);
}

#[test]
fn the_form_itself_is_never_deleted_or_copied() {
    let (mut engine, mut state) = start();
    let root = state.designer.form().unwrap().root();

    engine.widgets().set_design_selection(&[root]);
    settle(&mut engine, &mut state);
    run(&mut engine, &mut state, Command::Delete);
    run(&mut engine, &mut state, Command::Copy);

    assert_eq!(file(&state).children(0), vec![1, 2, 3]);
    assert!(state.clipboard.is_none());
    assert!(!engine.undo_stack().can_undo());
}

#[test]
fn copy_and_paste_add_a_uniquely_named_copy_with_its_properties() {
    let (mut engine, mut state) = start();
    let before = file(&state).clone();
    let grid = state.designer.grid() as i32;

    select(&mut engine, &mut state, &[1]);
    run(&mut engine, &mut state, Command::Copy);
    assert!(!engine.undo_stack().can_undo(), "Copy changes nothing");

    run(&mut engine, &mut state, Command::Paste);

    let pasted = 5;
    let record = &file(&state).objects[pasted as usize];

    assert_eq!(record.type_name, "pushrod.button");
    assert_eq!((record.x, record.y), (200 + grid, 150 + grid));
    assert_eq!(record.properties, before.objects[1].properties);
    assert_eq!(file(&state).children(0), vec![1, 2, 3, pasted]);
    assert_eq!(widget_name(file(&state), pasted), "OK_BUTTON1");

    let id = widget(&state, pasted).unwrap();

    assert_eq!(engine.widgets().design_selection(), &[id]);
    assert_eq!(origin(&mut engine, id), point(200 + grid, 150 + grid));

    // A second paste lands one more grid step along, under the next free name.
    run(&mut engine, &mut state, Command::Paste);
    assert_eq!(widget_name(file(&state), 6), "OK_BUTTON2");
    assert_eq!(file(&state).objects[6].x, 200 + 2 * grid);

    // Each paste undoes on its own, back to the very file it started from.
    undo(&mut engine, &mut state);
    undo(&mut engine, &mut state);
    assert_eq!(file(&state), &before);
    assert_eq!(widget(&state, pasted), None);
    assert_eq!(form_children(&mut engine, &state).len(), 3);

    // Redo brings back the same widget.
    redo(&mut engine, &mut state);
    assert_eq!(widget(&state, pasted), Some(id));
    assert_eq!(origin(&mut engine, id), point(200 + grid, 150 + grid));
    assert!(file(&state).validate().is_ok());
}

#[test]
fn a_pasted_container_brings_its_widgets_with_new_names() {
    let (mut engine, mut state) = start();

    select(&mut engine, &mut state, &[3]);
    run(&mut engine, &mut state, Command::Copy);
    run(&mut engine, &mut state, Command::Paste);

    assert_eq!(file(&state).children(5), vec![6]);
    assert_eq!(widget_name(file(&state), 5), "DETAILS1");
    assert_eq!(widget_name(file(&state), 6), "HELP_BUTTON1");

    let (group, help) = (widget(&state, 5).unwrap(), widget(&state, 6).unwrap());

    assert_eq!(engine.widgets().get(help).unwrap().get_parent(), group);
    assert!(file(&state).validate().is_ok());
}

#[test]
fn cut_copies_then_deletes_as_one_step_and_paste_puts_it_back() {
    let (mut engine, mut state) = start();
    let before = file(&state).clone();

    select(&mut engine, &mut state, &[2]);
    run(&mut engine, &mut state, Command::Cut);

    assert_eq!(widget(&state, 2), None);
    assert_eq!(state.clipboard.as_ref().unwrap().items.len(), 1);
    assert_eq!(state.message, "Cut 1 widget");
    assert_eq!(engine.undo_stack().undo_len(), 1);
    assert_eq!(
        engine.undo_stack().undo_description().as_deref(),
        Some("Cut 2")
    );

    // A widget with no name is pasted without one.
    run(&mut engine, &mut state, Command::Paste);
    assert_eq!(widget_name(file(&state), 5), "5");
    assert!(widget(&state, 5).is_some());

    undo(&mut engine, &mut state);
    undo(&mut engine, &mut state);
    assert_eq!(file(&state), &before);
    assert!(widget(&state, 2).is_some());
}

#[test]
fn duplicate_pastes_a_copy_and_leaves_the_clipboard_alone() {
    let (mut engine, mut state) = start();
    let grid = state.designer.grid() as i32;
    let command = if cfg!(target_os = "macos") {
        Modifiers::GUI
    } else {
        Modifiers::CTRL
    };

    select(&mut engine, &mut state, &[1]);
    key(&mut engine, &mut state, Key::Char('d'), command);

    assert_eq!(widget_name(file(&state), 5), "OK_BUTTON1");
    assert_eq!(file(&state).objects[5].x, 200 + grid);
    assert!(state.clipboard.is_none());
    assert_eq!(
        engine.undo_stack().undo_description().as_deref(),
        Some("Duplicate OK_BUTTON1")
    );
}

#[test]
fn paste_with_nothing_copied_changes_nothing() {
    let (mut engine, mut state) = start();
    let before = file(&state).clone();

    run(&mut engine, &mut state, Command::Paste);

    assert_eq!(file(&state), &before);
    assert_eq!(state.message, "Nothing to paste");
    assert!(!engine.undo_stack().can_undo());
}

#[test]
fn consecutive_nudges_merge_and_another_change_ends_the_run() {
    let (mut engine, mut state) = start();
    let ok = widget(&state, 1).unwrap();

    select(&mut engine, &mut state, &[1]);
    engine.widgets().clear_focus();

    for _ in 0..3 {
        key(&mut engine, &mut state, Key::Right, Modifiers::SHIFT);
    }

    assert_eq!(origin(&mut engine, ok), point(203, 150));
    assert_eq!(engine.undo_stack().undo_len(), 1);

    // A nudge of other widgets is a step of its own.
    select(&mut engine, &mut state, &[2]);
    key(&mut engine, &mut state, Key::Down, Modifiers::SHIFT);
    assert_eq!(engine.undo_stack().undo_len(), 2);

    undo(&mut engine, &mut state);
    undo(&mut engine, &mut state);
    assert_eq!(origin(&mut engine, ok), point(200, 150));
    assert_eq!(file(&state).objects[1].x, 200);

    // Redo makes the whole run again.
    redo(&mut engine, &mut state);
    assert_eq!(origin(&mut engine, ok), point(203, 150));
    assert_eq!(file(&state).objects[1].x, 203);
}

#[test]
fn an_earlier_move_still_undoes_after_a_delete_is_undone() {
    let (mut engine, mut state) = start();
    let ok = widget(&state, 1).unwrap();

    select(&mut engine, &mut state, &[1]);
    key(&mut engine, &mut state, Key::Right, Modifiers::SHIFT);
    run(&mut engine, &mut state, Command::Delete);
    undo(&mut engine, &mut state);

    // The nudge, recorded before the delete, still finds the same widget.
    undo(&mut engine, &mut state);
    assert_eq!(origin(&mut engine, ok), point(200, 150));
    assert_eq!(file(&state).objects[1].x, 200);
    assert_eq!(file(&state), &contact_file());
}

#[test]
fn the_clipboard_commands_are_in_the_edit_menu() {
    assert!(history::handles(Command::Duplicate));
    assert!(!history::handles(Command::Undo));
    assert_eq!(Command::Duplicate.category(), "Edit");
    assert_eq!(Command::Duplicate.label(), "Duplicate");
    assert!(Command::Duplicate.shortcut().is_some());
}
