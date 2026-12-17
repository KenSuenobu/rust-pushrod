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

//! Tests for selecting, moving, resizing, and nudging widgets on the design surface, and for
//! the status bar, the inspector, and the resource file following along.

use std::time::Instant;

use chassis::app::{self, ChassisState, OpenForm, WINDOW_H, WINDOW_W};
use chassis::designer::selection::{
    self, SelectionSummary, display_type, inspector_lines, nudge_delta,
};
use chassis::designer::surface::{FormFrame, frame_bounds};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::drawing_mode::DrawingMode;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::property_grid::PropertyGrid;
use pushrod_widgets::status_bar::StatusBar;
use pushrod_widgets::text::Text;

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

/// A resource file with one form: a 320 by 200 panel holding an OK button (object 1, named
/// `OK_BUTTON`) at (200, 150) and a Cancel button (object 2) at (100, 150), both 90 by 28.
fn contact_file() -> FormFile {
    let mut file = FormFile::new();
    let mut dialog = ObjectRecord::new("pushrod.panel");

    dialog.width = 320;
    dialog.height = 200;

    let dialog = file.add_object(None, dialog);

    for (text, x) in [("OK", 200), ("Cancel", 100)] {
        let mut button = ObjectRecord::new("pushrod.button");

        button.x = x;
        button.y = 150;
        button.width = 90;
        button.height = 28;
        button
            .properties
            .push(Property::named("text", FormValue::Text(text.into())));
        file.add_object(Some(dialog), button);
    }

    file.add_symbol(SymbolKind::Id, 1, "OK_BUTTON");
    file.add_form(FORM, dialog);
    file
}

/// Returns a widget on the surface by object number.
fn widget(state: &ChassisState, object: u32) -> WidgetId {
    state.designer.form().unwrap().id(object).unwrap()
}

/// Returns an object's record in the edited resource file.
fn record(state: &ChassisState, object: u32) -> &ObjectRecord {
    &state.resources.as_ref().unwrap().objects[object as usize]
}

/// Returns a widget's origin relative to its parent.
fn origin(engine: &mut Engine<ChassisState>, id: WidgetId) -> Point {
    engine.widgets().get(id).unwrap().get_origin()
}

/// Returns the middle of a widget, in window coordinates.
fn middle(engine: &mut Engine<ChassisState>, id: WidgetId) -> Point {
    let at = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();

    point(at.x + extent.w as i32 / 2, at.y + extent.h as i32 / 2)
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

/// Moves the pointer.
fn motion(engine: &mut Engine<ChassisState>, state: &mut ChassisState, at: Point) {
    send(engine, state, InputEvent::MouseMove { position: at });
    settle(engine, state);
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

/// Clicks a widget.
fn click(engine: &mut Engine<ChassisState>, state: &mut ChassisState, id: WidgetId) {
    let at = middle(engine, id);

    press(engine, state, at);
    release(engine, state, at);
}

/// Presses a key.
fn key(
    engine: &mut Engine<ChassisState>,
    state: &mut ChassisState,
    key: Key,
    modifiers: Modifiers,
) {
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

/// Returns the status bar's selection field.
fn status_selection(engine: &mut Engine<ChassisState>, state: &ChassisState) -> String {
    let field = engine
        .widgets()
        .get_as::<StatusBar>(state.ids.status_bar)
        .unwrap()
        .fields()[2];

    engine.widgets().get_as::<Text>(field).unwrap().get_text()
}

/// Returns the inspector's name and details lines, and the position and size its property
/// grid shows (empty when it shows none).
fn inspector(engine: &mut Engine<ChassisState>, state: &ChassisState) -> [String; 4] {
    let ids = state.ids.inspector;
    let text = |id| engine.widgets().get_as::<Text>(id).unwrap().get_text();
    let [name, details] = [ids.name, ids.details].map(text);
    let grid = engine.widgets().get_as::<PropertyGrid>(ids.grid).unwrap();
    let int = |name: &str| match grid.value(name) {
        Some(PropertyValue::Int(n)) => Some(*n),
        _ => None,
    };
    let pair = |a: &str, b: &str, sep: &str| match (int(a), int(b)) {
        (Some(a), Some(b)) => format!("{a}{sep}{b}"),
        _ => String::new(),
    };

    [
        name,
        details,
        pair("x", "y", ", "),
        pair("width", "height", " × "),
    ]
}

#[test]
fn the_type_shown_comes_from_the_registry_name() {
    assert_eq!(display_type("pushrod.button"), "Button");
    assert_eq!(display_type("pushrod.check_box"), "Check Box");
    assert_eq!(display_type("text_field"), "Text Field");
    assert_eq!(display_type(""), "");
}

#[test]
fn arrows_nudge_a_grid_step_and_shift_one_pixel() {
    assert_eq!(nudge_delta(Key::Left, Modifiers::empty(), 8), Some((-8, 0)));
    assert_eq!(nudge_delta(Key::Right, Modifiers::empty(), 8), Some((8, 0)));
    assert_eq!(nudge_delta(Key::Up, Modifiers::empty(), 12), Some((0, -12)));
    assert_eq!(nudge_delta(Key::Down, Modifiers::SHIFT, 8), Some((0, 1)));
    assert_eq!(nudge_delta(Key::Down, Modifiers::CTRL, 8), None);
    assert_eq!(nudge_delta(Key::Down, Modifiers::ALT, 8), None);
    assert_eq!(nudge_delta(Key::Tab, Modifiers::empty(), 8), None);
    assert_eq!(nudge_delta(Key::Left, Modifiers::empty(), 0), Some((-1, 0)));
}

#[test]
fn the_inspector_says_when_nothing_is_selected() {
    let [name, details, position, extent] = inspector_lines(None);

    assert_eq!(name, "");
    assert_eq!(details, "Nothing selected");
    assert_eq!((position.as_str(), extent.as_str()), ("", ""));

    let several = SelectionSummary {
        count: 2,
        name: "2 widgets".into(),
        type_name: String::new(),
        registry_name: String::new(),
        object: None,
        bounds: Rect::new(10, 20, 30, 40),
    };

    assert_eq!(
        inspector_lines(Some(&several)),
        [
            "2 widgets".to_string(),
            "Multiple selection".to_string(),
            "10, 20".to_string(),
            "30 × 40".to_string(),
        ]
    );
}

#[test]
fn a_click_shows_the_widget_in_the_status_bar_and_the_inspector() {
    let (mut engine, mut state) = start();
    let ok = widget(&state, 1);

    assert_eq!(inspector(&mut engine, &state)[1], "Form properties");

    click(&mut engine, &mut state, ok);

    assert_eq!(engine.widgets().design_selection(), &[ok]);
    assert_eq!(
        status_selection(&mut engine, &state),
        "OK_BUTTON (Button)  x 200  y 150  90 × 28"
    );
    assert_eq!(
        inspector(&mut engine, &state),
        [
            "OK_BUTTON".to_string(),
            "Button · ID 1 · pushrod.button".to_string(),
            "200, 150".to_string(),
            "90 × 28".to_string(),
        ]
    );

    // A widget with no symbol goes by its object number.
    let cancel = widget(&state, 2);

    click(&mut engine, &mut state, cancel);
    assert_eq!(inspector(&mut engine, &state)[0], "2");
}

#[test]
fn shift_click_adds_and_the_status_bar_shows_the_rectangle_around_them() {
    let (mut engine, mut state) = start();
    let (ok, cancel) = (widget(&state, 1), widget(&state, 2));

    click(&mut engine, &mut state, ok);
    send(
        &mut engine,
        &mut state,
        InputEvent::ModifiersChanged(Modifiers::SHIFT),
    );
    click(&mut engine, &mut state, cancel);
    send(
        &mut engine,
        &mut state,
        InputEvent::ModifiersChanged(Modifiers::empty()),
    );

    assert_eq!(engine.widgets().design_selection(), &[ok, cancel]);
    assert_eq!(
        status_selection(&mut engine, &state),
        "2 widgets  x 100  y 150  190 × 28"
    );
    assert_eq!(inspector(&mut engine, &state)[1], "Multiple selection");
}

#[test]
fn a_rectangle_on_the_forms_empty_space_selects_both_buttons() {
    let (mut engine, mut state) = start();
    let (ok, cancel) = (widget(&state, 1), widget(&state, 2));
    let form = engine
        .widgets()
        .absolute_origin(state.designer.form().unwrap().root());

    drag(
        &mut engine,
        &mut state,
        point(form.x + 90, form.y + 140),
        point(form.x + 300, form.y + 190),
    );

    assert_eq!(engine.widgets().design_selection(), &[ok, cancel]);
    assert_eq!(state.status.selection.as_ref().unwrap().name, "2 widgets");
}

#[test]
fn a_drag_moves_the_widget_and_writes_it_back_to_the_file() {
    let (mut engine, mut state) = start();
    let ok = widget(&state, 1);
    let steps = engine.undo_stack().undo_len();

    assert!(
        engine
            .widgets()
            .design_mode()
            .is_some_and(|mode| mode.is_editable() && mode.follows_drawing_mode())
    );

    let from = middle(&mut engine, ok);

    press(&mut engine, &mut state, from);
    motion(&mut engine, &mut state, point(from.x - 15, from.y - 10));
    motion(&mut engine, &mut state, point(from.x - 32, from.y - 22));

    // Live drawing mode, the default: the button follows the pointer, and the inspector with it.
    assert_eq!(origin(&mut engine, ok), point(168, 128));
    assert_eq!(inspector(&mut engine, &state)[2], "168, 128");
    assert_eq!((record(&state, 1).x, record(&state, 1).y), (200, 150));

    release(&mut engine, &mut state, point(from.x - 32, from.y - 22));

    assert_eq!(origin(&mut engine, ok), point(168, 128));
    assert_eq!((record(&state, 1).x, record(&state, 1).y), (168, 128));
    assert!(state.can_undo);
    assert_eq!(engine.undo_stack().undo_len(), steps + 1);
    assert_eq!(
        status_selection(&mut engine, &state),
        "OK_BUTTON (Button)  x 168  y 128  90 × 28"
    );

    // Undo puts the button, and the file, back.
    engine.undo(&mut state);
    settle(&mut engine, &mut state);

    assert_eq!(origin(&mut engine, ok), point(200, 150));
    assert_eq!((record(&state, 1).x, record(&state, 1).y), (200, 150));
    assert_eq!(inspector(&mut engine, &state)[2], "200, 150");
}

#[test]
fn in_outline_mode_only_the_numbers_follow_until_the_release() {
    let (mut engine, mut state) = start();
    let ok = widget(&state, 1);

    engine.set_drawing_mode(DrawingMode::Outline);

    let from = middle(&mut engine, ok);

    press(&mut engine, &mut state, from);
    motion(&mut engine, &mut state, point(from.x - 15, from.y - 10));
    motion(&mut engine, &mut state, point(from.x - 32, from.y - 22));

    assert_eq!(origin(&mut engine, ok), point(200, 150));
    assert_eq!(inspector(&mut engine, &state)[2], "168, 128");

    release(&mut engine, &mut state, point(from.x - 32, from.y - 22));

    assert_eq!(origin(&mut engine, ok), point(168, 128));
    assert_eq!((record(&state, 1).x, record(&state, 1).y), (168, 128));
}

#[test]
fn a_multiple_selection_moves_together() {
    let (mut engine, mut state) = start();
    let (ok, cancel) = (widget(&state, 1), widget(&state, 2));

    assert!(engine.widgets().set_design_selection(&[ok, cancel]));
    settle(&mut engine, &mut state);

    let from = middle(&mut engine, ok);

    drag(
        &mut engine,
        &mut state,
        from,
        point(from.x - 32, from.y - 22),
    );

    assert_eq!(origin(&mut engine, ok), point(168, 128));
    assert_eq!(origin(&mut engine, cancel), point(68, 128));
    assert_eq!((record(&state, 1).x, record(&state, 1).y), (168, 128));
    assert_eq!((record(&state, 2).x, record(&state, 2).y), (68, 128));

    // One undo step takes both back.
    engine.undo(&mut state);
    settle(&mut engine, &mut state);
    assert_eq!((record(&state, 1).x, record(&state, 2).x), (200, 100));
}

#[test]
fn a_handle_resizes_and_writes_the_size_back() {
    let (mut engine, mut state) = start();
    let ok = widget(&state, 1);

    click(&mut engine, &mut state, ok);

    let at = engine.widgets().absolute_origin(ok);
    let corner = point(at.x + 90 + 2, at.y + 28 + 2);

    drag(
        &mut engine,
        &mut state,
        corner,
        point(corner.x + 20, corner.y + 12),
    );

    assert_eq!(engine.widgets().get(ok).unwrap().get_size(), size(110, 40));
    assert_eq!(
        (record(&state, 1).width, record(&state, 1).height),
        (110, 40)
    );
    assert_eq!(inspector(&mut engine, &state)[3], "110 × 40");
}

#[test]
fn resizing_the_form_resizes_its_frame() {
    let (mut engine, mut state) = start();
    let root = state.designer.form().unwrap().root();

    click(&mut engine, &mut state, root);
    assert_eq!(engine.widgets().design_selection(), &[root]);

    let at = engine.widgets().absolute_origin(root);
    let corner = point(at.x + 320 + 2, at.y + 200 + 2);

    drag(
        &mut engine,
        &mut state,
        corner,
        point(corner.x + 40, corner.y + 20),
    );

    assert_eq!(
        engine.widgets().get(root).unwrap().get_size(),
        size(360, 220)
    );
    assert_eq!(
        (record(&state, 0).width, record(&state, 0).height),
        (360, 220)
    );
    // The form keeps its place in the file; the surface places it.
    assert_eq!((record(&state, 0).x, record(&state, 0).y), (0, 0));

    let frame = engine
        .widgets()
        .get_as::<FormFrame>(state.ids.surface.frame)
        .unwrap();
    let bounds = frame_bounds(size(360, 220));

    assert_eq!(frame.get_size(), size(bounds.w, bounds.h));
}

#[test]
fn arrow_keys_nudge_the_selection_one_grid_step_or_one_pixel() {
    let (mut engine, mut state) = start();
    let ok = widget(&state, 1);

    click(&mut engine, &mut state, ok);
    key(&mut engine, &mut state, Key::Right, Modifiers::empty());

    assert_eq!(origin(&mut engine, ok), point(208, 150));
    assert_eq!(record(&state, 1).x, 208);
    assert_eq!(inspector(&mut engine, &state)[2], "208, 150");

    key(&mut engine, &mut state, Key::Up, Modifiers::SHIFT);
    assert_eq!(origin(&mut engine, ok), point(208, 149));

    // The grid's size sets the step.
    app::change_grid(&mut state, engine.widgets(), app::Command::LargerGrid);
    key(&mut engine, &mut state, Key::Left, Modifiers::empty());
    assert_eq!(origin(&mut engine, ok), point(196, 149));

    // Consecutive nudges of the same widget merge into one undo step.
    engine.undo(&mut state);
    settle(&mut engine, &mut state);
    assert_eq!(origin(&mut engine, ok), point(200, 150));
    assert_eq!(record(&state, 1).x, 200);
    assert!(!engine.undo_stack().can_undo());
}

#[test]
fn a_selection_of_several_nudges_together() {
    let (mut engine, mut state) = start();
    let (ok, cancel) = (widget(&state, 1), widget(&state, 2));

    assert!(engine.widgets().set_design_selection(&[ok, cancel]));
    key(&mut engine, &mut state, Key::Down, Modifiers::empty());

    assert_eq!(origin(&mut engine, ok), point(200, 158));
    assert_eq!(origin(&mut engine, cancel), point(100, 158));
    assert_eq!((record(&state, 1).y, record(&state, 2).y), (158, 158));
}

#[test]
fn arrow_keys_do_not_nudge_without_a_selection_or_with_the_keyboard_elsewhere() {
    let (mut engine, mut state) = start();
    let ok = widget(&state, 1);

    // Nothing selected.
    key(&mut engine, &mut state, Key::Right, Modifiers::empty());
    assert_eq!(origin(&mut engine, ok), point(200, 150));

    // The form itself does not move.
    let root = state.designer.form().unwrap().root();

    click(&mut engine, &mut state, root);
    key(&mut engine, &mut state, Key::Right, Modifiers::empty());
    assert_eq!(origin(&mut engine, root), selection_free_origin(&state));

    // The project drawer has the keyboard.
    click(&mut engine, &mut state, ok);

    let list = state.ids.project_drawer.sections[0].list;

    assert!(engine.widgets().set_focus(list));
    key(&mut engine, &mut state, Key::Right, Modifiers::empty());
    assert_eq!(origin(&mut engine, ok), point(200, 150));

    // A click on the form takes the keyboard back for the surface.
    click(&mut engine, &mut state, ok);
    assert_eq!(engine.widgets().focused(), None);
    key(&mut engine, &mut state, Key::Right, Modifiers::empty());
    assert_eq!(origin(&mut engine, ok), point(208, 150));
}

/// Returns where the surface places the form.
fn selection_free_origin(_state: &ChassisState) -> Point {
    chassis::designer::surface::form_origin()
}

#[test]
fn summarize_ignores_widgets_that_are_not_the_forms() {
    let (mut engine, state) = start();
    let file = state.resources.as_ref().unwrap();
    let form = state.designer.form().unwrap();

    assert_eq!(
        selection::summarize(engine.widgets(), file, form, &[state.ids.status_bar]),
        None
    );
    assert_eq!(selection::object_of(file, form, state.ids.status_bar), None);
    assert_eq!(selection::object_of(file, form, widget(&state, 2)), Some(2));
}
