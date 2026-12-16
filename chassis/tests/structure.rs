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

//! Tests for containers, z-order, and tab order in the designer: dropping into a group box,
//! moving a group box with its children, Bring to Front and Send to Back, and Tab Order mode,
//! each written back to the resource file and undone exactly.

use std::time::Instant;

use chassis::app::{self, ChassisState, Command, OpenForm, WINDOW_H, WINDOW_W};
use chassis::commands::CommandContext;
use chassis::designer::structure::{
    self, CONTAINER_TYPES, Stacking, TAB_ORDER_MESSAGE, TabOrderLayer,
};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::form::loader;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::root_widget::RootWidget;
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
            widgets: 5,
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

/// Returns a 90 by 28 text field object, which takes the keyboard.
fn field(x: i32, y: i32) -> ObjectRecord {
    let mut record = ObjectRecord::new("pushrod.text_field");

    record.x = x;
    record.y = y;
    record.width = 90;
    record.height = 28;
    record
}

/// Returns a 90 by 28 button object, which does not take the keyboard.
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

/// Returns a 160 by 100 group box object.
fn group_box(title: &str, x: i32, y: i32) -> ObjectRecord {
    let mut record = ObjectRecord::new("pushrod.group_box");

    record.x = x;
    record.y = y;
    record.width = 160;
    record.height = 100;
    record
        .properties
        .push(Property::named("title", FormValue::Text(title.into())));
    record
}

/// A resource file with one form: a 400 by 300 panel (object 0) holding a text field (object
/// 1, `NAME_FIELD`) at (200, 150), a text field (object 2, `EMAIL_FIELD`) at (100, 200), a
/// group box (object 3, `DETAILS`) at (20, 20) holding a text field (object 4, `PHONE_FIELD`)
/// at (10, 30), and an empty group box (object 5, `OPTIONS`) at (220, 20).
fn contact_file() -> FormFile {
    let mut file = FormFile::new();
    let mut dialog = ObjectRecord::new("pushrod.panel");

    dialog.width = 400;
    dialog.height = 300;

    let dialog = file.add_object(None, dialog);

    file.add_object(Some(dialog), field(200, 150));
    file.add_object(Some(dialog), field(100, 200));

    let details = file.add_object(Some(dialog), group_box("Details", 20, 20));

    file.add_object(Some(details), field(10, 30));
    file.add_object(Some(dialog), group_box("Options", 220, 20));

    for (id, name) in [
        (1, "NAME_FIELD"),
        (2, "EMAIL_FIELD"),
        (3, "DETAILS"),
        (4, "PHONE_FIELD"),
        (5, "OPTIONS"),
    ] {
        file.add_symbol(SymbolKind::Id, id, name);
    }

    file.add_form(FORM, dialog);
    file
}

/// Returns the edited resource file.
fn file(state: &ChassisState) -> &FormFile {
    state.resources.as_ref().unwrap()
}

/// Returns a widget on the surface by object number.
fn widget(state: &ChassisState, object: u32) -> WidgetId {
    state.designer.form().unwrap().id(object).unwrap()
}

/// Returns the widgets of the form that take the keyboard, in Tab order, as object numbers.
fn tab_objects(engine: &mut Engine<ChassisState>, state: &ChassisState) -> Vec<u32> {
    let form = state.designer.form().unwrap();

    structure::tab_stops(engine.widgets(), form)
        .into_iter()
        .map(|id| {
            (0..file(state).objects.len() as u32)
                .find(|&number| form.id(number) == Some(id))
                .unwrap()
        })
        .collect()
}

/// Selects widgets by object number.
fn select(engine: &mut Engine<ChassisState>, state: &mut ChassisState, objects: &[u32]) {
    let ids: Vec<WidgetId> = objects
        .iter()
        .map(|&object| widget(state, object))
        .collect();

    engine.widgets().set_design_selection(&ids);
    settle(engine, state);
}

/// Runs a command through its action, as its menu item does.
fn run(engine: &mut Engine<ChassisState>, state: &mut ChassisState, command: Command) {
    assert!(engine.trigger_action(state.action(command).unwrap()));
    settle(engine, state);
}

/// Sends one input event.
fn send(engine: &mut Engine<ChassisState>, state: &mut ChassisState, event: InputEvent) {
    engine.dispatch(event, state);
}

/// Presses the left button.
fn press(engine: &mut Engine<ChassisState>, state: &mut ChassisState, at: Point) {
    send(engine, state, InputEvent::MouseMove { position: at });
    send(
        engine,
        state,
        InputEvent::MouseDown {
            position: at,
            button: MouseButton::Left,
            clicks: 1,
        },
    );
}

/// Releases the left button.
fn release(engine: &mut Engine<ChassisState>, state: &mut ChassisState, at: Point) {
    send(
        engine,
        state,
        InputEvent::MouseUp {
            position: at,
            button: MouseButton::Left,
            clicks: 1,
        },
    );
    settle(engine, state);
}

/// Presses at one point, moves to another in small steps, and releases there.
fn drag(engine: &mut Engine<ChassisState>, state: &mut ChassisState, from: Point, to: Point) {
    press(engine, state, from);

    for step in 1..=4 {
        let at = point(
            from.x + (to.x - from.x) * step / 4,
            from.y + (to.y - from.y) * step / 4,
        );

        send(engine, state, InputEvent::MouseMove { position: at });
        settle(engine, state);
    }

    release(engine, state, to);
}

/// Returns the middle of a widget, in window coordinates.
fn middle(engine: &mut Engine<ChassisState>, id: WidgetId) -> Point {
    let at = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();

    point(at.x + extent.w as i32 / 2, at.y + extent.h as i32 / 2)
}

/// Clicks the middle of a widget.
fn click(engine: &mut Engine<ChassisState>, state: &mut ChassisState, object: u32) {
    let at = middle(engine, widget(state, object));

    press(engine, state, at);
    release(engine, state, at);
}

/// Presses a key.
fn key(engine: &mut Engine<ChassisState>, state: &mut ChassisState, key: Key) {
    let modifiers = Modifiers::empty();

    send(
        engine,
        state,
        InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        },
    );
    send(engine, state, InputEvent::KeyUp { key, modifiers });
    settle(engine, state);
}

/// Returns the Tab Order layer's badges: each one's number and whether it was clicked.
fn badges(engine: &mut Engine<ChassisState>, state: &ChassisState) -> Vec<(usize, bool)> {
    engine
        .widgets()
        .get_as::<TabOrderLayer>(state.ids.surface.tab_order)
        .unwrap()
        .badges()
        .iter()
        .map(|badge| (badge.number, badge.assigned))
        .collect()
}

#[test]
fn group_boxes_frames_and_panels_are_containers() {
    assert_eq!(
        CONTAINER_TYPES,
        ["pushrod.group_box", "pushrod.frame", "pushrod.panel"]
    );
    assert!(structure::is_container_type("pushrod.group_box"));
    assert!(!structure::is_container_type("pushrod.button"));
    assert!(!structure::is_container_type("pushrod.tab_view"));
}

#[test]
fn an_empty_group_box_on_the_form_is_marked_as_a_container() {
    let (mut engine, state) = start();
    let options = widget(&state, 5);

    assert!(engine.widgets().is_design_container(options));
    assert!(!engine.widgets().is_design_container(widget(&state, 1)));
}

#[test]
fn mark_containers_counts_the_forms_containers() {
    let file = contact_file();
    let mut cache = WidgetCache::new();
    let window = cache.add(Box::new(RootWidget::new(size(640, 480))));
    let handle = loader::load(&mut cache, &app::registry(), window, &file, FORM).unwrap();

    // The panel and the two group boxes.
    assert_eq!(structure::mark_containers(&mut cache, &file, &handle), 3);
    assert!(cache.is_design_container(handle.id(5).unwrap()));
}

#[test]
fn dropping_a_widget_on_a_group_box_makes_it_the_childs_container() {
    let (mut engine, mut state) = start();
    let email = widget(&state, 2);
    let options = widget(&state, 5);
    let from = middle(&mut engine, email);
    let to = middle(&mut engine, options);

    drag(&mut engine, &mut state, from, to);

    let cache = engine.widgets();
    let moved = cache.get(email).unwrap();
    let record = &file(&state).objects[2];

    assert_eq!(moved.get_parent(), options);
    assert_eq!(record.parent, 5);
    assert_eq!(file(&state).children(5), vec![2]);
    assert_eq!(file(&state).children(0), vec![1, 3, 5]);
    // The origin is relative to the group box now.
    assert_eq!(
        (record.x, record.y),
        (moved.get_origin().x, moved.get_origin().y)
    );
    assert!(record.x >= 0 && record.x < 160);
    assert!(record.y >= 0 && record.y < 100);

    // Undo puts it back on the form, where it was.
    run(&mut engine, &mut state, Command::Undo);

    let record = &file(&state).objects[2];

    assert_eq!(
        engine.widgets().get(email).unwrap().get_parent(),
        widget(&state, 0)
    );
    assert_eq!(record.parent, 0);
    assert_eq!((record.x, record.y), (100, 200));
    assert_eq!(file(&state).children(5), Vec::<u32>::new());
}

#[test]
fn moving_a_group_box_moves_its_children() {
    let (mut engine, mut state) = start();
    let details = widget(&state, 3);
    let phone = widget(&state, 4);
    let group_at = engine.widgets().absolute_origin(details);
    let phone_at = engine.widgets().absolute_origin(phone);
    // Inside the group box, below and right of the phone field.
    let from = point(group_at.x + 130, group_at.y + 80);

    drag(
        &mut engine,
        &mut state,
        from,
        point(from.x + 40, from.y + 64),
    );

    let group_now = engine.widgets().absolute_origin(details);
    let phone_now = engine.widgets().absolute_origin(phone);
    let (dx, dy) = (group_now.x - group_at.x, group_now.y - group_at.y);

    assert!(dx > 0 && dy > 0, "the group box moved by ({dx}, {dy})");
    assert_eq!(
        (phone_now.x - phone_at.x, phone_now.y - phone_at.y),
        (dx, dy)
    );
    assert_eq!(
        (file(&state).objects[3].x, file(&state).objects[3].y),
        (20 + dx, 20 + dy)
    );
    // The phone field's place inside the group box does not change.
    assert_eq!(
        (file(&state).objects[4].x, file(&state).objects[4].y),
        (10, 30)
    );
    assert_eq!(file(&state).objects[4].parent, 3);
}

#[test]
fn bring_to_front_and_send_to_back_change_the_sibling_order() {
    let (mut engine, mut state) = start();

    select(&mut engine, &mut state, &[2]);
    run(&mut engine, &mut state, Command::BringToFront);
    assert_eq!(file(&state).children(0), vec![1, 3, 5, 2]);
    assert_eq!(
        engine.widgets().children_of(widget(&state, 0)).last(),
        Some(&widget(&state, 2))
    );

    select(&mut engine, &mut state, &[5]);
    run(&mut engine, &mut state, Command::SendToBack);
    assert_eq!(file(&state).children(0), vec![5, 1, 3, 2]);

    run(&mut engine, &mut state, Command::Undo);
    assert_eq!(file(&state).children(0), vec![1, 3, 5, 2]);
    run(&mut engine, &mut state, Command::Undo);
    assert_eq!(file(&state).children(0), vec![1, 2, 3, 5]);
    run(&mut engine, &mut state, Command::Redo);
    assert_eq!(file(&state).children(0), vec![1, 3, 5, 2]);
}

#[test]
fn several_widgets_keep_their_order_at_the_front_and_the_back() {
    let (mut engine, mut state) = start();

    select(&mut engine, &mut state, &[2, 1]);
    run(&mut engine, &mut state, Command::BringToFront);
    assert_eq!(file(&state).children(0), vec![3, 5, 1, 2]);

    select(&mut engine, &mut state, &[5, 2]);
    run(&mut engine, &mut state, Command::SendToBack);
    assert_eq!(file(&state).children(0), vec![5, 2, 3, 1]);

    // One undo step takes back the whole command.
    run(&mut engine, &mut state, Command::Undo);
    assert_eq!(file(&state).children(0), vec![3, 5, 1, 2]);
}

#[test]
fn a_widget_already_in_front_does_not_move() {
    let (mut engine, mut state) = start();

    select(&mut engine, &mut state, &[5]);
    assert_eq!(
        structure::stacking_edit(engine.widgets(), Stacking::Front),
        None
    );
    select(&mut engine, &mut state, &[1]);
    assert_eq!(
        structure::stacking_edit(engine.widgets(), Stacking::Back),
        None
    );
    select(&mut engine, &mut state, &[]);
    assert_eq!(
        structure::stacking_edit(engine.widgets(), Stacking::Front),
        None
    );
}

#[test]
fn a_child_restacks_inside_its_container() {
    let (mut engine, mut state) = start();
    let mut file_now = contact_file();

    // A button after the phone field in the Details group box, then reopen the form.
    file_now.add_object(Some(3), button("More", 10, 60));
    state.resources = Some(file_now);
    app::set_open_form(
        &mut state,
        &mut engine,
        Some(OpenForm {
            name: FORM.into(),
            widgets: 6,
        }),
    );
    settle(&mut engine, &mut state);

    select(&mut engine, &mut state, &[4]);
    run(&mut engine, &mut state, Command::BringToFront);
    assert_eq!(file(&state).children(3), vec![6, 4]);
    assert_eq!(file(&state).children(0), vec![1, 2, 3, 5]);
}

#[test]
fn the_structure_commands_apply_with_a_selection_or_a_form() {
    let context = CommandContext {
        form_open: true,
        ..CommandContext::default()
    };

    assert!(Command::TabOrder.applies(&context));
    assert!(!Command::BringToFront.applies(&context));
    assert!(!Command::TabOrder.applies(&CommandContext::default()));
    assert!(Command::SendToBack.applies(&CommandContext {
        selected: true,
        ..context
    }));
    assert_eq!(Command::TabOrder.label(), "Tab Order");
    assert_eq!(Command::TabOrder.category(), "Form");
    assert_eq!(Command::TabOrder.shortcut(), None);
}

#[test]
fn tab_order_mode_numbers_the_widgets_that_take_the_keyboard() {
    let (mut engine, mut state) = start();

    select(&mut engine, &mut state, &[1]);
    run(&mut engine, &mut state, Command::TabOrder);

    assert!(structure::tab_order_active(
        engine.widgets(),
        &state.ids.surface
    ));
    assert!(engine.widgets().design_selection().is_empty());
    assert_eq!(state.message, TAB_ORDER_MESSAGE);
    // The text fields; the group boxes and the form do not take the keyboard.
    assert_eq!(tab_objects(&mut engine, &state), vec![1, 2, 4]);
    assert_eq!(
        badges(&mut engine, &state),
        vec![(1, false), (2, false), (3, false)]
    );

    // The layer is over the form.
    let content = state.ids.surface.content;

    assert_eq!(
        engine.widgets().children_of(content).last(),
        Some(&state.ids.surface.tab_order)
    );

    run(&mut engine, &mut state, Command::TabOrder);
    assert!(!structure::tab_order_active(
        engine.widgets(),
        &state.ids.surface
    ));
    assert_eq!(state.message, "");
}

#[test]
fn clicking_in_sequence_sets_the_tab_order_and_it_persists() {
    let (mut engine, mut state) = start();

    run(&mut engine, &mut state, Command::TabOrder);
    click(&mut engine, &mut state, 4);
    assert_eq!(
        badges(&mut engine, &state),
        vec![(1, false), (2, false), (3, true)]
    );
    assert_eq!(state.message, "Tab order: PHONE_FIELD is 3");

    click(&mut engine, &mut state, 2);
    click(&mut engine, &mut state, 1);
    assert_eq!(tab_objects(&mut engine, &state), vec![2, 1, 4]);
    assert_eq!(
        badges(&mut engine, &state),
        vec![(1, true), (2, true), (3, true)]
    );
    assert_eq!(file(&state).children(0), vec![2, 1, 3, 5]);
    // Clicks set the order; they do not select.
    assert!(engine.widgets().design_selection().is_empty());

    // Saved and loaded again, Tab visits the e-mail, name, then phone fields.
    let bytes = file(&state).to_bytes().unwrap();
    let saved = FormFile::from_bytes(&bytes).unwrap();
    let mut cache = WidgetCache::new();
    let window = cache.add(Box::new(RootWidget::new(size(640, 480))));
    let handle = loader::load(&mut cache, &app::registry(), window, &saved, FORM).unwrap();
    let mut visited = Vec::new();

    for _ in 0..3 {
        assert!(cache.focus_next(false));
        visited.push(cache.focused().unwrap());
    }

    assert_eq!(
        visited,
        vec![
            handle.id(2).unwrap(),
            handle.id(1).unwrap(),
            handle.id(4).unwrap()
        ]
    );
}

#[test]
fn each_click_is_one_undo_step() {
    let (mut engine, mut state) = start();

    run(&mut engine, &mut state, Command::TabOrder);
    click(&mut engine, &mut state, 2);
    assert_eq!(file(&state).children(0), vec![2, 1, 3, 5]);
    assert_eq!(badges(&mut engine, &state)[0], (1, true));

    run(&mut engine, &mut state, Command::Undo);
    assert_eq!(file(&state).children(0), vec![1, 2, 3, 5]);
    assert_eq!(tab_objects(&mut engine, &state), vec![1, 2, 4]);
}

#[test]
fn clicks_on_widgets_without_the_keyboard_or_clicked_before_do_nothing() {
    let (mut engine, mut state) = start();

    run(&mut engine, &mut state, Command::TabOrder);

    // A group box's empty space.
    let options = widget(&state, 5);
    let at = engine.widgets().absolute_origin(options);

    press(&mut engine, &mut state, point(at.x + 80, at.y + 60));
    release(&mut engine, &mut state, point(at.x + 80, at.y + 60));
    assert_eq!(
        badges(&mut engine, &state),
        vec![(1, false), (2, false), (3, false)]
    );

    click(&mut engine, &mut state, 2);
    click(&mut engine, &mut state, 2);
    assert_eq!(file(&state).children(0), vec![2, 1, 3, 5]);
    // Nothing was selected or moved.
    assert!(engine.widgets().design_selection().is_empty());
    assert_eq!(file(&state).objects[5].x, 220);
}

#[test]
fn when_every_widget_is_clicked_the_next_click_starts_again() {
    let (mut engine, mut state) = start();

    run(&mut engine, &mut state, Command::TabOrder);
    click(&mut engine, &mut state, 1);
    click(&mut engine, &mut state, 2);
    click(&mut engine, &mut state, 4);
    assert_eq!(tab_objects(&mut engine, &state), vec![1, 2, 4]);

    click(&mut engine, &mut state, 2);
    assert_eq!(tab_objects(&mut engine, &state), vec![2, 1, 4]);
    assert_eq!(
        badges(&mut engine, &state),
        vec![(1, true), (2, false), (3, false)]
    );
}

#[test]
fn escape_finishes_tab_order_mode_and_clicks_select_again() {
    let (mut engine, mut state) = start();

    run(&mut engine, &mut state, Command::TabOrder);
    key(&mut engine, &mut state, Key::Escape);
    assert!(!structure::tab_order_active(
        engine.widgets(),
        &state.ids.surface
    ));

    click(&mut engine, &mut state, 1);
    assert_eq!(engine.widgets().design_selection(), &[widget(&state, 1)]);
}

#[test]
fn opening_another_form_ends_tab_order_mode() {
    let (mut engine, mut state) = start();

    run(&mut engine, &mut state, Command::TabOrder);
    app::set_open_form(&mut state, &mut engine, None);
    settle(&mut engine, &mut state);
    assert!(!structure::tab_order_active(
        engine.widgets(),
        &state.ids.surface
    ));
}

#[test]
fn tab_order_edit_leaves_a_widget_already_in_place() {
    let (mut engine, state) = start();
    let form = state.designer.form().unwrap();
    let first = widget(&state, 1);
    let email = widget(&state, 2);

    // The name field is already first; the e-mail field already follows it.
    assert_eq!(
        structure::tab_order_edit(engine.widgets(), form, &[], first),
        None
    );
    assert_eq!(
        structure::tab_order_edit(engine.widgets(), form, &[first], email),
        None
    );
    // The form itself has no place.
    assert_eq!(
        structure::tab_order_edit(engine.widgets(), form, &[], form.root()),
        None
    );
    assert!(structure::tab_order_edit(engine.widgets(), form, &[], email).is_some());
}

#[test]
fn object_at_finds_the_innermost_widget() {
    let (mut engine, state) = start();
    let form = state.designer.form().unwrap();
    let phone = middle(&mut engine, widget(&state, 4));
    let details = engine.widgets().absolute_origin(widget(&state, 3));

    assert_eq!(
        structure::object_at(engine.widgets(), form, phone),
        Some(widget(&state, 4))
    );
    assert_eq!(
        structure::object_at(
            engine.widgets(),
            form,
            point(details.x + 130, details.y + 80)
        ),
        Some(widget(&state, 3))
    );
    assert_eq!(
        structure::object_at(engine.widgets(), form, point(0, 0)),
        None
    );
}
