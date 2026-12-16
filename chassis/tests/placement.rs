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

//! Tests for placing widgets from the palette: the names, sizes, and snapping worked out for
//! them, and drag and drop, click-then-click, Escape, undo, and redo in the window, driven
//! headless.

use std::time::Instant;

use chassis::app::{self, ChassisState, OpenForm, WINDOW_H, WINDOW_W};
use chassis::designer::placement::{
    MIN_PLACED_SIZE, base_name, placed_bounds, snap, starting_properties, unique_name,
};
use chassis::resource_commands;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::tool_palette::ToolPalette;

/// The form the tests design.
const FORM: &str = "ContactDialog";

/// The Button entry's index in the palette's Basic section.
const BUTTON: usize = 2;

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
            widgets: 2,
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

/// A resource file with one form: a 320 by 200 panel holding an empty 120 by 80 panel (object
/// 1, named `Box1`) at (180, 10), and an OK button (object 2, named `Button1`) at (200, 150).
fn contact_file() -> FormFile {
    let mut file = FormFile::new();
    let mut dialog = ObjectRecord::new("pushrod.panel");

    dialog.width = 320;
    dialog.height = 200;

    let dialog = file.add_object(None, dialog);
    let mut inner = ObjectRecord::new("pushrod.panel");

    inner.x = 180;
    inner.y = 10;
    inner.width = 120;
    inner.height = 80;
    file.add_object(Some(dialog), inner);

    let mut button = ObjectRecord::new("pushrod.button");

    button.x = 200;
    button.y = 150;
    button.width = 90;
    button.height = 28;
    button
        .properties
        .push(Property::named("text", FormValue::Text("OK".into())));
    file.add_object(Some(dialog), button);
    file.add_symbol(SymbolKind::Id, 1, "Box1");
    file.add_symbol(SymbolKind::Id, 2, "Button1");
    file.add_form(FORM, dialog);
    file
}

/// Returns the form's root widget.
fn form_root(state: &ChassisState) -> WidgetId {
    state.designer.form().unwrap().root()
}

/// Returns a point on the form, from its upper left-hand corner, in window coordinates.
fn on_form(engine: &mut Engine<ChassisState>, state: &ChassisState, x: i32, y: i32) -> Point {
    let origin = engine.widgets().absolute_origin(form_root(state));

    point(origin.x + x, origin.y + y)
}

/// Returns the middle of a palette entry in the Basic section, in window coordinates.
fn palette_entry(engine: &mut Engine<ChassisState>, state: &ChassisState, index: usize) -> Point {
    let tools = state.widget_palette.sections[0].tools;
    let rect = engine
        .widgets()
        .get_as::<ToolPalette>(tools)
        .unwrap()
        .item_rect(index)
        .unwrap();
    let origin = engine.widgets().absolute_origin(tools);

    point(
        origin.x + rect.x + rect.w as i32 / 2,
        origin.y + rect.y + rect.h as i32 / 2,
    )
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

/// Drags a palette entry to a point, in steps, without releasing.
fn drag_entry_to(
    engine: &mut Engine<ChassisState>,
    state: &mut ChassisState,
    index: usize,
    to: Point,
) {
    let from = palette_entry(engine, state, index);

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
}

/// Returns the object the file names with a symbol.
fn object_named(state: &ChassisState, name: &str) -> Option<u32> {
    state.resources.as_ref().unwrap().id_of(name)
}

#[test]
fn base_names_drop_spaces_and_leading_digits() {
    assert_eq!(base_name("Text Field"), "TextField");
    assert_eq!(base_name("Label"), "Label");
    assert_eq!(base_name("3D View"), "Widget3DView");
    assert_eq!(base_name("  "), "Widget");
}

#[test]
fn unique_names_take_the_first_free_number() {
    let file = contact_file();

    assert_eq!(unique_name(&file, "Text Field"), "TextField1");
    // `Button1` is taken.
    assert_eq!(unique_name(&file, "Button"), "Button2");
}

#[test]
fn snapping_rounds_to_the_nearest_grid_line() {
    assert_eq!(snap(3, 8), 0);
    assert_eq!(snap(4, 8), 8);
    assert_eq!(snap(13, 8), 16);
    assert_eq!(snap(-5, 8), -8);
    assert_eq!(snap(13, 1), 13);
    assert_eq!(snap(13, 0), 13);
}

#[test]
fn a_placed_widget_is_centered_on_the_pointer_and_snapped() {
    let bounds = placed_bounds(point(170, 152), point(100, 100), size(100, 24), 8);

    // 70 - 50 = 20 snaps to 24; 52 - 12 = 40 stays.
    assert_eq!(bounds, Rect::new(24, 40, 100, 24));

    // Never left of or above the container.
    let corner = placed_bounds(point(101, 101), point(100, 100), size(100, 24), 8);

    assert_eq!((corner.x, corner.y), (0, 0));
}

#[test]
fn starting_properties_fill_in_what_the_constructor_requires() {
    let registry = app::registry();
    let (props, extent) = starting_properties(&registry, "pushrod.button", "Button").unwrap();

    assert_eq!(props, vec![("text".to_string(), "Button".to_string())]);
    assert_eq!(extent, size(100, 24));

    let (props, extent) =
        starting_properties(&registry, "pushrod.text_field", "Text Field").unwrap();

    assert!(props.is_empty());
    assert_eq!(extent, size(200, 26));

    // A one-pixel separator starts large enough to see.
    let (_, extent) = starting_properties(&registry, "pushrod.separator", "Separator").unwrap();

    assert!(extent.w >= MIN_PLACED_SIZE && extent.h >= MIN_PLACED_SIZE);
    assert!(starting_properties(&registry, "acme.nothing", "Nothing").is_err());
}

#[test]
fn every_palette_type_can_be_placed() {
    let registry = app::registry();

    for name in registry.names() {
        assert!(
            starting_properties(&registry, name, "Sample").is_ok(),
            "{name} cannot be placed"
        );
    }
}

#[test]
fn dragging_over_the_form_shows_a_snapped_outline_and_dropping_places_and_selects() {
    let (mut engine, mut state) = start();
    let target = on_form(&mut engine, &state, 70, 30);

    drag_entry_to(&mut engine, &mut state, BUTTON, target);
    assert!(engine.widgets().is_dragging());

    // The outline is the button's default size, centered on the pointer and snapped.
    let origin = engine.widgets().absolute_origin(form_root(&state));

    assert_eq!(
        engine.widgets().drag_outline(),
        Some(Rect::new(origin.x + 24, origin.y + 16, 100, 24))
    );
    assert_eq!(
        state.message,
        "Dragging Button  x 24  y 16  ·  Snaps to grid and to neighbors"
    );

    release(&mut engine, &mut state, target);
    assert!(!engine.widgets().is_dragging());
    assert_eq!(engine.widgets().drag_outline(), None);
    assert_eq!(state.message, "");

    // The object is in the file, under a unique name, in the form.
    let number = object_named(&state, "Button2").expect("placed");
    let file = state.resources.as_ref().unwrap();
    let record = &file.objects[number as usize];

    assert_eq!(record.type_name, "pushrod.button");
    assert_eq!(record.parent, 0);
    assert_eq!(
        (record.x, record.y, record.width, record.height),
        (24, 16, 100, 24)
    );
    assert_eq!(
        record.properties,
        vec![Property::named("text", FormValue::Text("Button".into()))]
    );
    assert!(file.validate().is_ok());

    // Its widget is on the form, and selected.
    let id = state.designer.form().unwrap().id(number).unwrap();

    assert_eq!(
        engine.widgets().get(id).unwrap().get_parent(),
        form_root(&state)
    );
    assert_eq!(engine.widgets().design_selection(), &[id]);
    assert_eq!(state.status.selection.as_ref().unwrap().name, "Button2");
    assert_eq!(state.status.form.as_ref().unwrap().widgets, 3);
    assert!(state.can_undo);

    // The palette entry is no longer selected.
    let tools = state.widget_palette.sections[0].tools;

    assert_eq!(
        engine
            .widgets()
            .get_as::<ToolPalette>(tools)
            .unwrap()
            .selected(),
        None
    );
}

#[test]
fn a_drop_over_a_container_puts_the_widget_in_it() {
    let (mut engine, mut state) = start();
    let target = on_form(&mut engine, &state, 240, 50);

    // An empty panel is a container once marked, as the designer does for panels.
    let inner = state.designer.form().unwrap().id(1).unwrap();

    engine.widgets().set_design_container(inner, true);
    drag_entry_to(&mut engine, &mut state, BUTTON, target);
    release(&mut engine, &mut state, target);

    let number = object_named(&state, "Button2").expect("placed");
    let record = &state.resources.as_ref().unwrap().objects[number as usize];

    assert_eq!(record.parent, 1);
    // Centered on the pointer at 10, 28, the button's center is the panel's center (60, 40),
    // so it snaps there rather than to the grid.
    assert_eq!((record.x, record.y), (10, 28));
}

#[test]
fn escape_cancels_a_drag() {
    let (mut engine, mut state) = start();
    let objects = state.resources.as_ref().unwrap().objects.len();
    let target = on_form(&mut engine, &state, 70, 52);

    drag_entry_to(&mut engine, &mut state, BUTTON, target);
    assert!(engine.widgets().drag_outline().is_some());

    key(&mut engine, &mut state, Key::Escape);
    assert!(!engine.widgets().is_dragging());
    assert_eq!(engine.widgets().drag_outline(), None);
    assert_eq!(state.message, "");

    release(&mut engine, &mut state, target);
    assert_eq!(state.resources.as_ref().unwrap().objects.len(), objects);
    assert!(!state.can_undo);
}

#[test]
fn a_drop_off_the_form_places_nothing() {
    let (mut engine, mut state) = start();
    let objects = state.resources.as_ref().unwrap().objects.len();
    let target = on_form(&mut engine, &state, 500, 300);

    drag_entry_to(&mut engine, &mut state, BUTTON, target);
    assert_eq!(engine.widgets().drag_outline(), None);
    release(&mut engine, &mut state, target);
    assert_eq!(state.resources.as_ref().unwrap().objects.len(), objects);
}

#[test]
fn one_undo_removes_the_widget_and_redo_brings_the_same_one_back() {
    let (mut engine, mut state) = start();
    let before = state.resources.clone().unwrap();
    let target = on_form(&mut engine, &state, 70, 52);

    drag_entry_to(&mut engine, &mut state, BUTTON, target);
    release(&mut engine, &mut state, target);

    let number = object_named(&state, "Button2").unwrap();
    let id = state.designer.form().unwrap().id(number).unwrap();

    engine.undo(&mut state);
    resource_commands::sync_history(&mut state, &mut engine);
    settle(&mut engine, &mut state);

    // The file is as it was, and the widget is off the form and hidden.
    assert_eq!(state.resources.as_ref().unwrap(), &before);
    assert_eq!(state.designer.form().unwrap().id(number), None);
    assert!(
        !engine
            .widgets()
            .children_of(form_root(&state))
            .contains(&id)
    );
    assert!(engine.widgets().get(id).unwrap().is_hidden());
    assert!(engine.widgets().design_selection().is_empty());
    assert_eq!(state.status.form.as_ref().unwrap().widgets, 2);
    assert!(!state.can_undo);

    engine.redo(&mut state);
    resource_commands::sync_history(&mut state, &mut engine);
    settle(&mut engine, &mut state);

    assert_eq!(object_named(&state, "Button2"), Some(number));
    assert_eq!(state.designer.form().unwrap().id(number), Some(id));
    assert_eq!(
        engine.widgets().get(id).unwrap().get_parent(),
        form_root(&state)
    );
    assert!(!engine.widgets().get(id).unwrap().is_hidden());
    assert_eq!(engine.widgets().design_selection(), &[id]);
    assert!(state.resources.as_ref().unwrap().validate().is_ok());
}

#[test]
fn click_then_click_places_the_armed_type() {
    let (mut engine, mut state) = start();
    let entry = palette_entry(&mut engine, &state, BUTTON);

    press(&mut engine, &mut state, entry);
    release(&mut engine, &mut state, entry);
    assert_eq!(state.placement.armed.as_deref(), Some("pushrod.button"));

    // Over the form, the outline follows the pointer.
    let target = on_form(&mut engine, &state, 70, 30);

    motion(&mut engine, &mut state, target);
    assert!(engine.widgets().drag_outline().is_some());
    assert_eq!(
        state.message,
        "Placing Button  x 24  y 16  ·  Snaps to grid and to neighbors"
    );

    press(&mut engine, &mut state, target);
    release(&mut engine, &mut state, target);

    let number = object_named(&state, "Button2").expect("placed");
    let id = state.designer.form().unwrap().id(number).unwrap();

    assert_eq!(engine.widgets().design_selection(), &[id]);
    assert_eq!(state.placement.armed, None);
    assert_eq!(engine.widgets().drag_outline(), None);

    // The next click on the form selects, as usual.
    let objects = state.resources.as_ref().unwrap().objects.len();

    press(&mut engine, &mut state, target);
    release(&mut engine, &mut state, target);
    assert_eq!(state.resources.as_ref().unwrap().objects.len(), objects);
}

#[test]
fn escape_cancels_click_then_click() {
    let (mut engine, mut state) = start();
    let entry = palette_entry(&mut engine, &state, BUTTON);
    let objects = state.resources.as_ref().unwrap().objects.len();

    press(&mut engine, &mut state, entry);
    release(&mut engine, &mut state, entry);

    let target = on_form(&mut engine, &state, 70, 52);

    motion(&mut engine, &mut state, target);
    key(&mut engine, &mut state, Key::Escape);
    assert_eq!(state.placement.armed, None);
    assert_eq!(engine.widgets().drag_outline(), None);

    let tools = state.widget_palette.sections[0].tools;

    assert_eq!(
        engine
            .widgets()
            .get_as::<ToolPalette>(tools)
            .unwrap()
            .selected(),
        None
    );

    press(&mut engine, &mut state, target);
    release(&mut engine, &mut state, target);
    assert_eq!(state.resources.as_ref().unwrap().objects.len(), objects);
}

#[test]
fn moving_off_the_form_hides_the_armed_outline() {
    let (mut engine, mut state) = start();
    let entry = palette_entry(&mut engine, &state, BUTTON);

    press(&mut engine, &mut state, entry);
    release(&mut engine, &mut state, entry);

    let target = on_form(&mut engine, &state, 70, 52);

    motion(&mut engine, &mut state, target);
    assert!(engine.widgets().drag_outline().is_some());

    let off = on_form(&mut engine, &state, 500, 300);

    motion(&mut engine, &mut state, off);
    assert_eq!(engine.widgets().drag_outline(), None);
    assert_eq!(state.message, "");
    // Still armed: the next click on the form places it.
    assert!(state.placement.armed.is_some());
}
