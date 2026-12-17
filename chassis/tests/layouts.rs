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

//! Tests for layout managers in the designer: choosing a layout from the Form menu, building
//! the contact dialog of the mockups entirely with layouts, the insertion bar, Form layout
//! rows, spacers, reordering inside a layout, undo, resizing the form as the running
//! application does, and the breadcrumb and Escape.

use std::time::Instant;

use chassis::app::{self, ChassisState, Command, OpenForm, WINDOW_H, WINDOW_W};
use chassis::designer::breadcrumb::{self, HINT, STRIP_H};
use chassis::designer::layouts::{
    self, COLUMN_TYPE, FORM_TYPE, FormSlot, LABEL_TEXT, LAYOUT_PANEL, LayoutKind, LayoutLayer,
    Mark, ROW_TYPE, SPACER_TYPE,
};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::WidgetCache;
use pushrod::design::Handle;
use pushrod::engine::Engine;
use pushrod::form::loader::{self, FIELD_CELL, FormRole, LABEL_CELL};
use pushrod::form::{FormFile, LayoutSpec, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::root_widget::RootWidget;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::breadcrumb_bar::BreadcrumbBar;

/// The form the tests design.
const FORM: &str = "ContactDialog";

/// Builds the window, lays it out, and opens a resource file's form.
fn start_with(file: FormFile) -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);

    settle(&mut engine, &mut state);

    let widgets = file.objects.len().saturating_sub(1);

    state.resources = Some(file);
    app::set_open_form(
        &mut state,
        &mut engine,
        Some(OpenForm {
            name: FORM.into(),
            widgets,
        }),
    );
    settle(&mut engine, &mut state);
    (engine, state)
}

/// Builds the window and opens an empty 400 by 300 form.
fn start() -> (Engine<ChassisState>, ChassisState) {
    let mut file = FormFile::new();
    let mut dialog = ObjectRecord::new("pushrod.panel");

    dialog.width = 400;
    dialog.height = 300;

    let dialog = file.add_object(None, dialog);

    file.add_form(FORM, dialog);
    start_with(file)
}

/// Draws and runs a few frames, so layout and parts are up to date.
fn settle(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), state);
    }
}

/// Returns the edited resource file.
fn file(state: &ChassisState) -> &FormFile {
    state.resources.as_ref().unwrap()
}

/// Returns the object a symbol names.
fn named(state: &ChassisState, name: &str) -> u32 {
    file(state)
        .id_of(name)
        .unwrap_or_else(|| panic!("no {name}"))
}

/// Returns a widget on the surface by object number.
fn widget(state: &ChassisState, object: u32) -> WidgetId {
    state.designer.form().unwrap().id(object).unwrap()
}

/// Returns a widget's rectangle in window coordinates.
fn rect(engine: &mut Engine<ChassisState>, id: WidgetId) -> Rect {
    layouts::window_rect(engine.widgets(), id)
}

/// Returns a widget's place in its parent.
fn local(cache: &WidgetCache, id: WidgetId) -> Rect {
    let widget = cache.get(id).unwrap();
    let (origin, extent) = (widget.get_origin(), widget.get_size());

    Rect::new(origin.x, origin.y, extent.w, extent.h)
}

/// Runs a command through its action, as its menu item does.
fn run(engine: &mut Engine<ChassisState>, state: &mut ChassisState, command: Command) {
    assert!(engine.trigger_action(state.action(command).unwrap()));
    settle(engine, state);
}

/// Moves the pointer.
fn motion(engine: &mut Engine<ChassisState>, state: &mut ChassisState, at: Point) {
    engine.dispatch(InputEvent::MouseMove { position: at }, state);
    settle(engine, state);
}

/// Presses the left button.
fn press(engine: &mut Engine<ChassisState>, state: &mut ChassisState, at: Point) {
    motion(engine, state, at);
    engine.dispatch(
        InputEvent::MouseDown {
            position: at,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    settle(engine, state);
}

/// Releases the left button.
fn release(engine: &mut Engine<ChassisState>, state: &mut ChassisState, at: Point) {
    engine.dispatch(
        InputEvent::MouseUp {
            position: at,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    settle(engine, state);
}

/// Presses at one point, moves to another in steps, and releases there.
fn drag(engine: &mut Engine<ChassisState>, state: &mut ChassisState, from: Point, to: Point) {
    press(engine, state, from);

    for step in 1..=4 {
        motion(
            engine,
            state,
            point(
                from.x + (to.x - from.x) * step / 4,
                from.y + (to.y - from.y) * step / 4,
            ),
        );
    }

    release(engine, state, to);
}

/// Presses a key.
fn key(engine: &mut Engine<ChassisState>, state: &mut ChassisState, key: Key) {
    let modifiers = Modifiers::empty();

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

/// Places a palette type at a point, as a click on its palette entry and then on the form does.
fn place(engine: &mut Engine<ChassisState>, state: &mut ChassisState, type_name: &str, at: Point) {
    state.placement.armed = Some(type_name.to_string());
    motion(engine, state, at);
    press(engine, state, at);
    release(engine, state, at);
}

/// Returns a point inside a widget: its middle across, and a fraction of the way down.
fn inside(engine: &mut Engine<ChassisState>, id: WidgetId, across: f32, down: f32) -> Point {
    let r = rect(engine, id);

    point(
        r.x + (r.w as f32 * across) as i32,
        r.y + (r.h as f32 * down) as i32,
    )
}

/// Returns the marks the layout layer draws.
fn marks(engine: &mut Engine<ChassisState>, state: &ChassisState) -> Vec<Mark> {
    engine
        .widgets()
        .get_as::<LayoutLayer>(state.ids.surface.layouts)
        .unwrap()
        .marks()
        .to_vec()
}

/// Returns the breadcrumb bar's segments.
fn segments(engine: &mut Engine<ChassisState>, state: &ChassisState) -> Vec<String> {
    engine
        .widgets()
        .get_as::<BreadcrumbBar>(state.ids.surface.breadcrumb)
        .unwrap()
        .get_segments()
        .to_vec()
}

/// Builds the contact dialog of the layout mockups on an empty form, entirely with layouts:
/// the form a column holding a `Label1` heading, a Form layout (`Form1`) with two text fields
/// and a check box, and a row (`Row1`) with a spacer and two buttons.
fn build_contact_dialog(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    run(engine, state, Command::LayoutColumn);

    let root = state.designer.form().unwrap().root();
    let top = inside(engine, root, 0.5, 0.1);

    place(engine, state, "pushrod.text", top);

    let below = inside(engine, root, 0.5, 0.6);

    place(engine, state, FORM_TYPE, below);

    let form1 = widget(state, named(state, "Form1"));

    for type_name in [
        "pushrod.text_field",
        "pushrod.text_field",
        "pushrod.check_box",
    ] {
        let at = inside(engine, form1, 0.5, 0.95);

        place(engine, state, type_name, at);
    }

    let bottom = inside(engine, root, 0.5, 0.95);

    place(engine, state, ROW_TYPE, bottom);

    let row1 = widget(state, named(state, "Row1"));

    for type_name in [SPACER_TYPE, "pushrod.button", "pushrod.button"] {
        let at = inside(engine, row1, 0.98, 0.5);

        place(engine, state, type_name, at);
    }
}

#[test]
fn layout_kinds_have_codes_names_and_starting_settings() {
    for kind in [
        LayoutKind::None,
        LayoutKind::Column,
        LayoutKind::Row,
        LayoutKind::Form,
    ] {
        assert_eq!(LayoutKind::from_code(kind.code()), Some(kind));
        assert_eq!(LayoutKind::of_command(kind.command()), Some(kind));
        assert_eq!(kind.default_spec().kind, kind.code());
    }

    assert_eq!(LayoutKind::from_code(4), None);
    assert_eq!(LayoutKind::of_type(COLUMN_TYPE), Some(LayoutKind::Column));
    assert_eq!(LayoutKind::of_type("pushrod.panel"), None);
    assert_eq!(LayoutKind::None.type_name(), None);
    // As in the mockups: a column with spacing 8 and margins 12, stretched across; a Form
    // layout with right-aligned labels that wrap below 280 pixels.
    assert_eq!(LayoutKind::Column.default_spec().params, vec![8, 12, 3]);
    assert_eq!(LayoutKind::Row.default_spec().params, vec![8, 0, 1]);
    assert_eq!(
        LayoutKind::Form.default_spec().params,
        vec![8, 0, 8, 2, 280]
    );
    assert_eq!(LayoutKind::Form.name(), "Form");
}

#[test]
fn fields_get_a_label_check_boxes_a_field_row_and_the_rest_span_the_row() {
    assert_eq!(layouts::form_slot("pushrod.text_field"), FormSlot::Pair);
    assert_eq!(layouts::form_slot("pushrod.slider"), FormSlot::Pair);
    assert_eq!(layouts::form_slot("acme.rating"), FormSlot::Pair);
    assert_eq!(layouts::form_slot("pushrod.check_box"), FormSlot::Field);
    assert_eq!(layouts::form_slot("pushrod.radio_button"), FormSlot::Field);
    assert_eq!(layouts::form_slot("pushrod.text"), FormSlot::Full);
    assert_eq!(layouts::form_slot("pushrod.group_box"), FormSlot::Full);
    assert_eq!(layouts::form_slot(ROW_TYPE), FormSlot::Full);
    assert_eq!(layouts::form_slot(SPACER_TYPE), FormSlot::Full);
}

#[test]
fn the_form_menu_gives_the_form_a_layout_as_one_undo_step() {
    let (mut engine, mut state) = start();
    let root = state.designer.form().unwrap().root();

    for command in [
        Command::LayoutColumn,
        Command::LayoutRow,
        Command::LayoutForm,
        Command::LayoutNone,
    ] {
        assert_eq!(command.category(), "Form");
        assert!(engine.widgets().get(root).is_some());
    }

    run(&mut engine, &mut state, Command::LayoutColumn);

    assert_eq!(layouts::kind_of(file(&state), 0), LayoutKind::Column);
    assert_eq!(
        layouts::spec_of(file(&state), 0),
        Some(&LayoutSpec::new(1, vec![8, 12, 3]))
    );
    assert!(engine.widgets().get(root).unwrap().has_layout());

    // The form's layout is drawn: a dotted outline inside its margins, tagged Column.
    assert!(marks(&mut engine, &state).iter().any(|mark| matches!(
        mark,
        Mark::Outline { tag, .. } if tag == "Column"
    )));

    // The same layout again changes nothing.
    let objects = file(&state).clone();

    run(&mut engine, &mut state, Command::LayoutColumn);
    assert_eq!(file(&state), &objects);

    run(&mut engine, &mut state, Command::Undo);
    assert_eq!(layouts::kind_of(file(&state), 0), LayoutKind::None);
    assert!(!engine.widgets().get(root).unwrap().has_layout());
    assert!(marks(&mut engine, &state).is_empty());

    run(&mut engine, &mut state, Command::Redo);
    assert_eq!(layouts::kind_of(file(&state), 0), LayoutKind::Column);
    assert!(engine.widgets().get(root).unwrap().has_layout());
}

#[test]
fn a_widget_that_is_not_a_container_gets_no_layout() {
    let (mut engine, mut state) = start();
    let root = state.designer.form().unwrap().root();

    let at = inside(&mut engine, root, 0.3, 0.3);

    place(&mut engine, &mut state, "pushrod.button", at);

    let button = named(&state, "Button1");
    let id = widget(&state, button);

    engine.widgets().set_design_selection(&[id]);
    settle(&mut engine, &mut state);

    let before = file(&state).clone();

    run(&mut engine, &mut state, Command::LayoutRow);
    assert_eq!(file(&state), &before);
}

#[test]
fn no_layout_leaves_the_children_where_the_layout_put_them() {
    let (mut engine, mut state) = start();
    let root = state.designer.form().unwrap().root();

    run(&mut engine, &mut state, Command::LayoutColumn);
    let at = inside(&mut engine, root, 0.5, 0.5);

    place(&mut engine, &mut state, "pushrod.button", at);
    let at = inside(&mut engine, root, 0.5, 0.9);

    place(&mut engine, &mut state, "pushrod.button", at);

    let second = named(&state, "Button2");
    let placed = local(engine.widgets(), widget(&state, second));

    // Stretched across the column, below the first button.
    assert_eq!((placed.x, placed.w), (12, 400 - 24));

    engine.widgets().set_design_selection(&[]);
    run(&mut engine, &mut state, Command::LayoutNone);

    let record = &file(&state).objects[second as usize];

    assert_eq!(layouts::kind_of(file(&state), 0), LayoutKind::None);
    assert_eq!(
        Rect::new(record.x, record.y, record.width, record.height),
        placed
    );
    assert_eq!(local(engine.widgets(), widget(&state, second)), placed);
}

#[test]
fn the_contact_dialog_can_be_built_entirely_with_layouts() {
    let (mut engine, mut state) = start();

    build_contact_dialog(&mut engine, &mut state);

    let file = file(&state).clone();
    let names = |numbers: Vec<u32>| -> Vec<String> {
        numbers
            .into_iter()
            .map(|n| chassis::editors::references::widget_name(&file, n))
            .collect()
    };
    let form1 = named(&state, "Form1");
    let row1 = named(&state, "Row1");

    assert_eq!(names(file.children(0)), ["Label1", "Form1", "Row1"]);
    assert_eq!(
        names(file.children(form1)),
        ["Label2", "TextField1", "Label3", "TextField2", "CheckBox1"]
    );
    assert_eq!(
        names(file.children(row1)),
        ["Spacer1", "Button1", "Button2"]
    );

    // Layouts are panels with a layout property, and the new label says "Label:".
    assert_eq!(file.objects[form1 as usize].type_name, LAYOUT_PANEL);
    assert_eq!(layouts::kind_of(&file, form1), LayoutKind::Form);
    assert_eq!(layouts::kind_of(&file, row1), LayoutKind::Row);
    assert!(
        file.objects[named(&state, "Label2") as usize]
            .properties
            .contains(&Property::named(
                "text",
                pushrod::form::FormValue::Text(LABEL_TEXT.into())
            ))
    );

    // Each row of the Form layout: a label and its field, and the check box in the field
    // column.
    let roles: Vec<FormRole> = file
        .children(form1)
        .into_iter()
        .map(|n| loader::form_role(&file, n))
        .collect();

    assert_eq!(
        roles,
        [
            FormRole::Label,
            FormRole::Field,
            FormRole::Label,
            FormRole::Field,
            FormRole::Field
        ]
    );

    let at = |name: &str, engine: &mut Engine<ChassisState>| {
        rect(engine, widget(&state, named(&state, name)))
    };
    let field1 = at("TextField1", &mut engine);
    let field2 = at("TextField2", &mut engine);
    let check = at("CheckBox1", &mut engine);
    let form_rect = at("Form1", &mut engine);

    assert_eq!(field1.x, field2.x);
    assert_eq!(check.x, field1.x);
    assert!(field2.y > field1.y && check.y > field2.y);
    // The fields fill the rest of the row.
    assert_eq!(field1.x + field1.w as i32, form_rect.x + form_rect.w as i32);

    // The spacer takes the spare width, so the buttons sit at the right of the row.
    let row_rect = at("Row1", &mut engine);
    let spacer = at("Spacer1", &mut engine);
    let ok = at("Button2", &mut engine);

    assert_eq!(ok.x + ok.w as i32, row_rect.x + row_rect.w as i32);
    assert_eq!(spacer.x, row_rect.x);
    assert!(spacer.w > 100);

    // The layer shows each layout and the spring.
    let marks = marks(&mut engine, &state);
    let tags: Vec<&str> = marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Outline { tag, .. } => Some(tag.as_str()),
            _ => None,
        })
        .collect();

    assert_eq!(tags, ["Column", "Form", "Row"]);
    assert_eq!(
        marks
            .iter()
            .filter(|mark| matches!(mark, Mark::Spring(_)))
            .count(),
        1
    );
}

#[test]
fn dropping_a_field_into_a_form_layout_adds_a_row_in_one_undo_step() {
    let (mut engine, mut state) = start();

    build_contact_dialog(&mut engine, &mut state);

    let form1 = named(&state, "Form1");
    let id = widget(&state, form1);
    let at = inside(&mut engine, id, 0.5, 0.95);

    // Over the layout, the bar shows where the row goes, and the status bar says so.
    state.placement.armed = Some("pushrod.text_field".into());
    motion(&mut engine, &mut state, at);

    let bar = state.layouts.bar.expect("an insertion bar");
    let check = rect(&mut engine, widget(&state, named(&state, "CheckBox1")));

    // After the check box, kept inside the layout's edge.
    assert!(
        bar.y > check.y + check.h as i32 / 2 && bar.w > bar.h,
        "{bar:?} {check:?}"
    );
    assert!(state.message.contains("into Form"), "{}", state.message);
    assert!(
        marks(&mut engine, &state)
            .iter()
            .any(|mark| matches!(mark, Mark::Bar(_)))
    );

    press(&mut engine, &mut state, at);
    release(&mut engine, &mut state, at);
    assert_eq!(state.layouts.bar, None);

    let label = named(&state, "Label4");
    let field = named(&state, "TextField3");
    let children = file(&state).children(form1);

    assert_eq!(&children[children.len() - 2..], &[label, field]);
    assert_eq!(
        layouts::child_layout_of(&file(&state).objects[label as usize]).map(|c| c.cell),
        Some(LABEL_CELL)
    );
    assert_eq!(
        layouts::child_layout_of(&file(&state).objects[field as usize]).map(|c| c.cell),
        Some(FIELD_CELL)
    );

    // One undo takes the label and the field away.
    run(&mut engine, &mut state, Command::Undo);
    assert_eq!(file(&state).id_of("Label4"), None);
    assert_eq!(file(&state).id_of("TextField3"), None);
    assert_eq!(file(&state).children(form1).len(), 5);

    run(&mut engine, &mut state, Command::Redo);
    assert_eq!(file(&state).children(form1).len(), 7);
}

#[test]
fn a_drop_between_children_inserts_at_the_bar() {
    let (mut engine, mut state) = start();

    build_contact_dialog(&mut engine, &mut state);

    // Over the lower half of the heading, the new widget goes between it and the Form layout.
    let label1 = widget(&state, named(&state, "Label1"));
    let at = inside(&mut engine, label1, 0.5, 0.9);

    place(&mut engine, &mut state, "pushrod.separator", at);

    let separator = named(&state, "Separator1");

    assert_eq!(
        file(&state).children(0),
        vec![
            named(&state, "Label1"),
            separator,
            named(&state, "Form1"),
            named(&state, "Row1")
        ]
    );

    // A drop on the form's empty space with no layout places by position, as before.
    let (mut plain, mut plain_state) = start();
    let root = plain_state.designer.form().unwrap().root();

    let at = inside(&mut plain, root, 0.5, 0.5);

    place(&mut plain, &mut plain_state, "pushrod.button", at);

    let record = &file(&plain_state).objects[named(&plain_state, "Button1") as usize];

    assert!(record.x > 0 && record.y > 0);
    assert!(layouts::child_layout_of(record).is_none());
}

#[test]
fn the_insertion_bar_sits_between_children_and_across_a_row() {
    let (mut engine, mut state) = start();

    build_contact_dialog(&mut engine, &mut state);

    let cache = engine.widgets();
    let file = state.resources.as_ref().unwrap();
    let form = state.designer.form().unwrap();
    let row1 = file.id_of("Row1").unwrap();
    let row_rect = layouts::window_rect(cache, form.id(row1).unwrap());
    let cancel = layouts::window_rect(cache, form.id(file.id_of("Button1").unwrap()).unwrap());

    // Left of Cancel's middle: before it, so the bar stands between the spring and Cancel.
    let pointer = point(cancel.x + 2, cancel.y + 2);

    assert_eq!(
        layouts::insertion_index(cache, file, form, row1, pointer, None),
        1
    );

    let bar = layouts::insertion_bar(cache, file, form, row1, 1, None).unwrap();

    assert!(bar.h > bar.w);
    assert_eq!((bar.y, bar.h), (row_rect.y, row_rect.h));
    assert!(bar.x < cancel.x && bar.x >= cancel.x - 8);

    // In a Form layout, a field stays with its label: the middle of a field is not a place.
    let form1 = file.id_of("Form1").unwrap();
    let field = layouts::window_rect(cache, form.id(file.id_of("TextField1").unwrap()).unwrap());
    let in_row = point(field.x + 4, field.y + 2);

    assert_eq!(
        layouts::insertion_index(cache, file, form, form1, in_row, None),
        0
    );
}

#[test]
fn reordering_by_drag_works_inside_a_layout_and_undoes() {
    let (mut engine, mut state) = start();

    build_contact_dialog(&mut engine, &mut state);

    let row1 = named(&state, "Row1");
    let cancel = named(&state, "Button1");
    let ok = named(&state, "Button2");
    let spacer = named(&state, "Spacer1");
    let from = inside(&mut engine, widget(&state, ok), 0.5, 0.5);
    let to = inside(&mut engine, widget(&state, spacer), 0.1, 0.5);

    // While OK is dragged over the row, the bar shows where it goes.
    press(&mut engine, &mut state, from);

    for step in 1..=4 {
        motion(
            &mut engine,
            &mut state,
            point(from.x + (to.x - from.x) * step / 4, from.y),
        );
    }

    assert!(state.layouts.bar.is_some_and(|bar| bar.h > bar.w));

    release(&mut engine, &mut state, to);
    assert_eq!(state.layouts.bar, None);
    assert_eq!(file(&state).children(row1), vec![ok, spacer, cancel]);

    // OK is first now, and the spring still pushes Cancel to the end.
    let row_rect = rect(&mut engine, widget(&state, row1));
    let ok_rect = rect(&mut engine, widget(&state, ok));

    assert_eq!(ok_rect.x, row_rect.x);

    run(&mut engine, &mut state, Command::Undo);
    assert_eq!(file(&state).children(row1), vec![spacer, cancel, ok]);

    let ok_rect = rect(&mut engine, widget(&state, ok));

    assert_eq!(ok_rect.x + ok_rect.w as i32, row_rect.x + row_rect.w as i32);
}

#[test]
fn reordering_a_form_layout_row_regroups_its_rows() {
    let (mut engine, mut state) = start();

    build_contact_dialog(&mut engine, &mut state);

    let form1 = named(&state, "Form1");
    let check = named(&state, "CheckBox1");
    let field1 = named(&state, "TextField1");
    let from = inside(&mut engine, widget(&state, check), 0.5, 0.5);
    let to = inside(
        &mut engine,
        widget(&state, named(&state, "Label2")),
        0.5,
        0.1,
    );

    drag(&mut engine, &mut state, from, to);

    // The check box is first; its row moved above the others, which keep their pairs.
    assert_eq!(file(&state).children(form1)[0], check);

    let check_rect = rect(&mut engine, widget(&state, check));
    let field_rect = rect(&mut engine, widget(&state, field1));

    assert!(check_rect.y < field_rect.y);
    assert_eq!(check_rect.x, field_rect.x);

    run(&mut engine, &mut state, Command::Undo);
    assert_eq!(*file(&state).children(form1).last().unwrap(), check);
}

#[test]
fn resizing_the_form_in_the_designer_matches_the_running_application() {
    let (mut engine, mut state) = start();

    build_contact_dialog(&mut engine, &mut state);

    let root = state.designer.form().unwrap().root();

    // Drag the form's right edge 160 pixels wider.
    engine.widgets().set_design_selection(&[root]);
    settle(&mut engine, &mut state);

    let handle = Handle::Right.rect(rect(&mut engine, root));
    let from = point(handle.x + 2, handle.y + 2);
    let to = point(from.x + 160, from.y);

    drag(&mut engine, &mut state, from, to);
    assert_eq!(file(&state).objects[0].width, 560);

    // A fresh load of the saved file, as the running application does, places every widget
    // where the designer shows it.
    let saved = file(&state).clone();
    let mut running = WidgetCache::new();
    let window = running.add(Box::new(RootWidget::new(size(WINDOW_W, WINDOW_H))));
    let handle = loader::load(&mut running, &app::registry(), window, &saved, FORM).unwrap();

    running.draw_loop(&mut HeadlessBackend::new(size(WINDOW_W, WINDOW_H)));

    let designed = state.designer.form().unwrap().clone();

    for number in layouts::form_objects(&saved, &designed).into_iter().skip(1) {
        assert_eq!(
            local(engine.widgets(), designed.id(number).unwrap()),
            local(&running, handle.id(number).unwrap()),
            "{}",
            chassis::editors::references::widget_name(&saved, number)
        );
    }

    // The fields stretched with the form.
    let field = local(&running, handle.id(named(&state, "TextField1")).unwrap());

    assert!(field.w > 300);
}

#[test]
fn the_breadcrumb_shows_the_path_and_escape_selects_each_parent() {
    let (mut engine, mut state) = start();

    build_contact_dialog(&mut engine, &mut state);

    let root = state.designer.form().unwrap().root();
    let spacer = widget(&state, named(&state, "Spacer1"));
    let row = widget(&state, named(&state, "Row1"));

    // The strip sits above the canvas, with the hint.
    assert_eq!(HINT, "Esc selects the parent");
    assert_eq!(
        engine
            .widgets()
            .get(state.ids.surface.strip)
            .unwrap()
            .get_size()
            .h,
        STRIP_H
    );

    engine.widgets().set_design_selection(&[spacer]);
    settle(&mut engine, &mut state);
    assert_eq!(
        segments(&mut engine, &state),
        ["ContactDialog", "Column", "Row", "Spacer1"]
    );

    // Escape: the row, then the form's layout, then the form.
    key(&mut engine, &mut state, Key::Escape);
    assert_eq!(engine.widgets().design_selection(), &[row]);
    assert_eq!(
        segments(&mut engine, &state),
        ["ContactDialog", "Column", "Row"]
    );

    // The row's tag is black while it is selected.
    assert!(marks(&mut engine, &state).iter().any(|mark| matches!(
        mark,
        Mark::Outline { tag, selected: true, .. } if tag == "Row"
    )));

    key(&mut engine, &mut state, Key::Escape);
    assert_eq!(engine.widgets().design_selection(), &[root]);
    assert!(state.layouts.root_layout);
    assert_eq!(segments(&mut engine, &state), ["ContactDialog", "Column"]);

    key(&mut engine, &mut state, Key::Escape);
    assert_eq!(engine.widgets().design_selection(), &[root]);
    assert!(!state.layouts.root_layout);
    assert_eq!(segments(&mut engine, &state), ["ContactDialog"]);

    // At the form, Escape has nothing left to select.
    key(&mut engine, &mut state, Key::Escape);
    assert_eq!(engine.widgets().design_selection(), &[root]);
}

#[test]
fn a_breadcrumb_segment_selects_its_container() {
    let (mut engine, mut state) = start();

    build_contact_dialog(&mut engine, &mut state);

    let field = widget(&state, named(&state, "TextField2"));
    let form1 = widget(&state, named(&state, "Form1"));

    engine.widgets().set_design_selection(&[field]);
    settle(&mut engine, &mut state);

    let file = state.resources.clone().unwrap();
    let form = state.designer.form().unwrap().clone();
    let crumbs = breadcrumb::path(engine.widgets(), &file, &form, &[field], false);
    let labels: Vec<&str> = crumbs.iter().map(|c| c.label.as_str()).collect();

    assert_eq!(labels, ["ContactDialog", "Column", "Form", "TextField2"]);
    assert_eq!(crumbs[2].target, form1);
    assert!(crumbs[1].root_layout);

    // A click on the bar's "Form" segment selects the Form layout.
    let bar = state.ids.surface.breadcrumb;
    let segment = engine
        .widgets()
        .get_as::<BreadcrumbBar>(bar)
        .unwrap()
        .layout()
        .rect_of(pushrod_extra_widgets::breadcrumb_bar::Crumb::Segment(2))
        .unwrap();
    let origin = engine.widgets().absolute_origin(bar);
    let at = point(
        origin.x + segment.x + segment.w as i32 / 2,
        origin.y + segment.y + segment.h as i32 / 2,
    );

    press(&mut engine, &mut state, at);
    release(&mut engine, &mut state, at);
    assert_eq!(engine.widgets().design_selection(), &[form1]);
    assert_eq!(
        segments(&mut engine, &state),
        ["ContactDialog", "Column", "Form"]
    );

    // Escape still works: the bar gave the keyboard back to the surface.
    key(&mut engine, &mut state, Key::Escape);
    assert_eq!(
        engine.widgets().design_selection(),
        &[state.designer.form().unwrap().root()]
    );
}

#[test]
fn escape_is_left_alone_while_a_placement_is_armed() {
    let (mut engine, mut state) = start();

    build_contact_dialog(&mut engine, &mut state);

    let spacer = widget(&state, named(&state, "Spacer1"));

    engine.widgets().set_design_selection(&[spacer]);
    state.placement.armed = Some("pushrod.button".into());
    settle(&mut engine, &mut state);
    assert!(!breadcrumb::escape_applies(engine.widgets(), &state));

    // Escape cancels the placement instead, and the selection stays.
    key(&mut engine, &mut state, Key::Escape);
    assert_eq!(state.placement.armed, None);
    assert_eq!(engine.widgets().design_selection(), &[spacer]);
}

#[test]
fn a_form_saved_with_layouts_opens_with_them() {
    let (mut engine, mut state) = start();

    build_contact_dialog(&mut engine, &mut state);

    let saved = file(&state).clone();
    let (mut reopened, reopened_state) = start_with(saved);
    let form1 = reopened_state
        .resources
        .as_ref()
        .unwrap()
        .id_of("Form1")
        .unwrap();
    let id = reopened_state.designer.form().unwrap().id(form1).unwrap();

    assert!(reopened.widgets().get(id).unwrap().has_layout());
    assert_eq!(marks(&mut reopened, &reopened_state).len(), 4);
    assert_eq!(segments(&mut reopened, &reopened_state), ["ContactDialog"]);
}

#[test]
fn a_spacer_from_the_palette_stretches_and_is_drawn_as_a_spring() {
    let (mut engine, mut state) = start();
    let root = state.designer.form().unwrap().root();

    run(&mut engine, &mut state, Command::LayoutRow);
    let at = inside(&mut engine, root, 0.5, 0.5);

    place(&mut engine, &mut state, SPACER_TYPE, at);
    let at = inside(&mut engine, root, 0.95, 0.5);

    place(&mut engine, &mut state, "pushrod.button", at);

    let spacer = named(&state, "Spacer1");
    let record = &file(&state).objects[spacer as usize];
    let child = layouts::child_layout_of(record).unwrap();

    assert_eq!(record.type_name, SPACER_TYPE);
    assert_eq!((record.width, record.height), (0, layouts::SPACER_HEIGHT));
    assert_eq!((child.stretch, child.vertical), (1, 1));

    let spring = rect(&mut engine, widget(&state, spacer));

    // The spacer takes the row's spare width and is drawn as a spring over it.
    assert!(spring.w > 200);
    assert!(
        marks(&mut engine, &state)
            .iter()
            .any(|mark| matches!(mark, Mark::Spring(bounds) if bounds.w == spring.w))
    );
}

#[test]
fn a_layout_from_the_palette_placed_by_position_is_a_panel_with_a_layout() {
    let (mut engine, mut state) = start();
    let root = state.designer.form().unwrap().root();

    let at = inside(&mut engine, root, 0.4, 0.4);

    place(&mut engine, &mut state, COLUMN_TYPE, at);

    let column = named(&state, "Column1");
    let record = &file(&state).objects[column as usize];

    assert_eq!(record.type_name, LAYOUT_PANEL);
    assert_eq!(
        (record.width, record.height),
        (layouts::LAYOUT_SIZE.w, layouts::LAYOUT_SIZE.h)
    );
    assert_eq!(layouts::kind_of(file(&state), column), LayoutKind::Column);
    assert!(
        engine
            .widgets()
            .get(widget(&state, column))
            .unwrap()
            .has_layout()
    );

    // Something dropped into it goes in at the bar.
    let id = widget(&state, column);

    let at = inside(&mut engine, id, 0.5, 0.5);

    place(&mut engine, &mut state, "pushrod.button", at);
    assert_eq!(
        file(&state).children(column),
        vec![named(&state, "Button1")]
    );

    // The breadcrumb names the layout by its kind.
    let button = widget(&state, named(&state, "Button1"));

    engine.widgets().set_design_selection(&[button]);
    settle(&mut engine, &mut state);
    assert_eq!(
        segments(&mut engine, &state),
        ["ContactDialog", "Column", "Button1"]
    );
    assert!(
        file(&state)
            .symbols
            .iter()
            .any(|s| s.kind == SymbolKind::Id && s.name == "Column1")
    );
}
