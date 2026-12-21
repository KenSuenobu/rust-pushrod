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

//! Tests for the inspector's typed property editors (#188): each kind of property gets an editor
//! that accepts only valid values, the behavior flags are grouped check boxes, and text and
//! images refer to resources by ID.  Driven headless.

use std::time::Instant;

use chassis::app::{self, ChassisState, OpenForm, WINDOW_H, WINDOW_W};
use chassis::commands::Command;
use chassis::editors::icons::{self, IconPart};
use chassis::editors::images;
use chassis::inspector::editors::{self, FLAGS, FONT_SIZES, Reference, ResourceNames, TEXT_EDITOR};
use chassis::inspector::grid::{self, BEHAVIOR};
use chassis::project::resources::{self, ResourceKind};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::properties::Property as Introspected;
use pushrod::registry::PropertyValue;
use pushrod::widget::{Behavior, WidgetId};
use pushrod_extra_widgets::property_grid::{GridProperty, PropertyEditor, PropertyGrid};
use pushrod_widgets::button::Button;

/// The form the tests design.
const FORM: &str = "ContactDialog";

/// The OK button's object.
const OK: u32 = 1;

/// The logo image button's object.
const LOGO: u32 = 2;

/// Returns the start of a PNG file of a size: enough for Chassis to accept it.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes
}

/// A dialog with an OK button and an image button, and a string, an image, and an icon to refer
/// to.
fn contact_file() -> FormFile {
    let mut file = FormFile::new();
    let mut dialog = ObjectRecord::new("pushrod.panel");

    dialog.width = 400;
    dialog.height = 300;

    let dialog = file.add_object(None, dialog);
    let mut ok = ObjectRecord::new("pushrod.button");

    ok.x = 200;
    ok.y = 150;
    ok.width = 90;
    ok.height = 28;
    ok.properties
        .push(Property::named("text", FormValue::Text("OK".into())));
    file.add_object(Some(dialog), ok);

    let mut logo = ObjectRecord::new("pushrod.image_button");

    logo.x = 20;
    logo.y = 20;
    logo.width = 64;
    logo.height = 64;
    logo.properties
        .push(Property::named("image", FormValue::Text(String::new())));
    file.add_object(Some(dialog), logo);

    file.add_symbol(SymbolKind::Id, OK, "OkButton");
    file.add_symbol(SymbolKind::Id, LOGO, "LogoButton");
    file.add_form(FORM, dialog);

    file.resources
        .strings
        .add("OK_TEXT", "Okay".into())
        .unwrap();
    images::import_bytes(&mut file, "LOGO", png(16, 16)).unwrap();
    resources::add(&mut file, ResourceKind::Icons, "SAVE").unwrap();

    let logo_id = resources::id_of(&file, ResourceKind::Images, "LOGO");

    icons::set_part(&mut file, "SAVE", IconPart::Image, logo_id).unwrap();
    file
}

/// Returns the ID of one of [`contact_file`]'s resources.
fn id(kind: ResourceKind, name: &str) -> u32 {
    resources::id_of(&contact_file(), kind, name).unwrap()
}

/// Builds the window and opens [`contact_file`]'s form.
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

/// Draws and runs a few frames, so layout, parts, and posted events are up to date.
fn settle(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), state);
    }
}

/// Returns a widget on the surface by object number.
fn widget(state: &ChassisState, object: u32) -> WidgetId {
    state.designer.form().unwrap().id(object).unwrap()
}

/// Returns an object's record in the edited resource file.
fn record(state: &ChassisState, object: u32) -> &ObjectRecord {
    &state.resources.as_ref().unwrap().objects[object as usize]
}

/// Returns an object's named property in the edited resource file.
fn named(state: &ChassisState, object: u32, name: &str) -> Option<FormValue> {
    record(state, object)
        .properties
        .iter()
        .find_map(|property| match property {
            Property::Named { name: n, value } if n == name => Some(value.clone()),
            _ => None,
        })
}

/// Selects one widget on the surface.
fn select(engine: &mut Engine<ChassisState>, state: &mut ChassisState, object: u32) {
    let id = widget(state, object);

    assert!(engine.widgets().set_design_selection(&[id]));
    settle(engine, state);
}

/// Returns the property grid.
fn grid<'a>(engine: &'a mut Engine<ChassisState>, state: &ChassisState) -> &'a PropertyGrid {
    engine
        .widgets()
        .get_as::<PropertyGrid>(state.ids.inspector.grid)
        .unwrap()
}

/// Returns the grid's row of a property.
fn row(engine: &mut Engine<ChassisState>, state: &ChassisState, name: &str) -> GridProperty {
    grid(engine, state)
        .property(name)
        .cloned()
        .unwrap_or_else(|| panic!("no row {name}"))
}

/// Commits a value in the grid, as a check box, a choice, or valid typed text does.
fn edit(
    engine: &mut Engine<ChassisState>,
    state: &mut ChassisState,
    name: &str,
    value: PropertyValue,
) {
    engine
        .widgets()
        .get_as_mut::<PropertyGrid>(state.ids.inspector.grid)
        .unwrap()
        .set_value(name, value);
    settle(engine, state);
}

/// Reads typed text as the grid does for a row.
fn typed(
    engine: &mut Engine<ChassisState>,
    state: &ChassisState,
    name: &str,
    text: &str,
) -> Option<PropertyValue> {
    let property = row(engine, state, name);

    grid(engine, state).parse_text(&property, text)
}

/// Runs a command through its action, as its menu item does.
fn run(engine: &mut Engine<ChassisState>, state: &mut ChassisState, command: Command) {
    assert!(engine.trigger_action(state.action(command).unwrap()));
    settle(engine, state);
}

#[test]
fn each_kind_of_property_has_its_editor() {
    let (mut engine, mut state) = start();

    select(&mut engine, &mut state, OK);

    assert_eq!(
        row(&mut engine, &state, "text").editor,
        PropertyEditor::Custom(TEXT_EDITOR.into())
    );
    assert_eq!(
        row(&mut engine, &state, "tooltip").editor,
        PropertyEditor::Custom(TEXT_EDITOR.into())
    );
    assert!(matches!(
        row(&mut engine, &state, "x").editor,
        PropertyEditor::Drag { .. }
    ));
    assert_eq!(
        row(&mut engine, &state, "width").editor,
        PropertyEditor::Drag {
            min: 0,
            max: i64::from(i32::MAX)
        }
    );
    assert_eq!(
        row(&mut engine, &state, "color").editor,
        PropertyEditor::Color
    );
    assert_eq!(
        row(&mut engine, &state, "hidden").editor,
        PropertyEditor::Bool
    );
    assert_eq!(
        row(&mut engine, &state, "cursor").editor,
        PropertyEditor::Choice(editors::cursor_choices())
    );
    assert!(matches!(
        row(&mut engine, &state, "state").editor,
        PropertyEditor::Integer { min: 0, .. }
    ));
}

#[test]
fn behavior_flags_are_grouped_check_boxes() {
    let (mut engine, mut state) = start();

    select(&mut engine, &mut state, OK);

    let rows: Vec<GridProperty> = grid(&mut engine, &state)
        .properties()
        .iter()
        .filter(|p| editors::flag_of(&p.name).is_some())
        .cloned()
        .collect();
    let names: Vec<&str> = rows.iter().map(|p| p.name.as_str()).collect();

    assert_eq!(names, FLAGS.map(|(name, _)| name));
    assert!(rows.iter().all(|p| p.category == BEHAVIOR));
    assert!(rows.iter().all(|p| p.editor == PropertyEditor::Bool));
    assert!(grid(&mut engine, &state).property("behavior").is_none());

    // The flags sit together, one after another.
    let all = grid(&mut engine, &state).properties().to_vec();
    let first = all.iter().position(|p| p.name == FLAGS[0].0).unwrap();

    for (offset, (name, _)) in FLAGS.iter().enumerate() {
        assert_eq!(all[first + offset].name, *name);
    }
}

#[test]
fn a_flag_check_box_sets_the_flag_and_undoes() {
    let (mut engine, mut state) = start();
    let ok = widget(&state, OK);

    select(&mut engine, &mut state, OK);
    assert_eq!(
        row(&mut engine, &state, "Default").value,
        PropertyValue::Bool(false)
    );

    edit(
        &mut engine,
        &mut state,
        "Default",
        PropertyValue::Bool(true),
    );

    let on = |engine: &mut Engine<ChassisState>| {
        engine
            .widgets()
            .get(ok)
            .unwrap()
            .behavior()
            .contains(Behavior::DEFAULT_ACTION)
    };

    assert!(on(&mut engine));
    assert_ne!(
        record(&state, OK).behavior & u32::from(Behavior::DEFAULT_ACTION.bits()),
        0
    );
    assert_eq!(
        row(&mut engine, &state, "Default").value,
        PropertyValue::Bool(true)
    );
    assert!(row(&mut engine, &state, "Default").is_changed());

    run(&mut engine, &mut state, Command::Undo);

    assert!(!on(&mut engine));
    assert_eq!(
        record(&state, OK).behavior & u32::from(Behavior::DEFAULT_ACTION.bits()),
        0
    );
    assert_eq!(
        row(&mut engine, &state, "Default").value,
        PropertyValue::Bool(false)
    );

    run(&mut engine, &mut state, Command::Redo);

    assert!(on(&mut engine));
}

#[test]
fn text_refers_to_a_string_by_id_and_undoes() {
    let (mut engine, mut state) = start();
    let ok = widget(&state, OK);

    select(&mut engine, &mut state, OK);
    edit(
        &mut engine,
        &mut state,
        "text",
        PropertyValue::Text("@strings.OK_TEXT".into()),
    );

    // The file stores the string's ID, the surface shows its text, the grid the reference.
    assert_eq!(
        named(&state, OK, "text"),
        Some(FormValue::String(id(ResourceKind::Strings, "OK_TEXT")))
    );
    assert_eq!(
        engine.widgets().get_as::<Button>(ok).unwrap().get_text(),
        "Okay"
    );
    assert_eq!(
        row(&mut engine, &state, "text").value,
        PropertyValue::Text("@strings.OK_TEXT".into())
    );

    // Plain text replaces the reference.
    edit(
        &mut engine,
        &mut state,
        "text",
        PropertyValue::Text("Save".into()),
    );
    assert_eq!(
        named(&state, OK, "text"),
        Some(FormValue::Text("Save".into()))
    );
    assert_eq!(
        row(&mut engine, &state, "text").value,
        PropertyValue::Text("Save".into())
    );

    run(&mut engine, &mut state, Command::Undo);

    assert_eq!(
        named(&state, OK, "text"),
        Some(FormValue::String(id(ResourceKind::Strings, "OK_TEXT")))
    );
    assert_eq!(
        engine.widgets().get_as::<Button>(ok).unwrap().get_text(),
        "Okay"
    );
    assert_eq!(
        row(&mut engine, &state, "text").value,
        PropertyValue::Text("@strings.OK_TEXT".into())
    );
}

#[test]
fn invalid_text_is_not_accepted() {
    let (mut engine, mut state) = start();

    select(&mut engine, &mut state, OK);

    assert_eq!(
        typed(&mut engine, &state, "text", "Hello"),
        Some(PropertyValue::Text("Hello".into()))
    );
    assert_eq!(
        typed(&mut engine, &state, "text", "@strings.OK_TEXT"),
        Some(PropertyValue::Text("@strings.OK_TEXT".into()))
    );
    // A string that does not exist, or an image where text goes, is not valid.
    assert_eq!(typed(&mut engine, &state, "text", "@strings.MISSING"), None);
    assert_eq!(typed(&mut engine, &state, "text", "@images.LOGO"), None);
    assert_eq!(typed(&mut engine, &state, "text", "@strings."), None);
    // Position: numbers and arithmetic, clamped; anything else is not valid.
    assert_eq!(
        typed(&mut engine, &state, "x", "12*4+2"),
        Some(PropertyValue::Int(50))
    );
    assert_eq!(
        typed(&mut engine, &state, "width", "-5"),
        Some(PropertyValue::Int(0))
    );
    assert_eq!(typed(&mut engine, &state, "x", "left"), None);
    assert_eq!(typed(&mut engine, &state, "color", "blue"), None);
}

#[test]
fn a_reference_to_nothing_is_marked_and_not_applied() {
    let (mut engine, mut state) = start();
    let ok = widget(&state, OK);

    select(&mut engine, &mut state, OK);

    let steps = engine.undo_stack().undo_len();

    edit(
        &mut engine,
        &mut state,
        "text",
        PropertyValue::Text("@strings.MISSING".into()),
    );

    assert_eq!(grid(&mut engine, &state).invalid(), Some("text"));
    assert_eq!(engine.undo_stack().undo_len(), steps);
    assert_eq!(
        named(&state, OK, "text"),
        Some(FormValue::Text("OK".into()))
    );
    assert_eq!(
        engine.widgets().get_as::<Button>(ok).unwrap().get_text(),
        "OK"
    );

    // A valid value clears the mark.
    edit(
        &mut engine,
        &mut state,
        "text",
        PropertyValue::Text("Save".into()),
    );
    assert_eq!(grid(&mut engine, &state).invalid(), None);
}

#[test]
fn an_image_is_chosen_from_the_files_images_and_icons() {
    let (mut engine, mut state) = start();

    select(&mut engine, &mut state, LOGO);

    let image = row(&mut engine, &state, "image");

    // An image button's picture is chosen in the icon picker (#623), which also offers these.
    assert_eq!(image.editor, PropertyEditor::Picker);

    edit(
        &mut engine,
        &mut state,
        "image",
        PropertyValue::Text("@images.LOGO".into()),
    );

    assert_eq!(
        named(&state, LOGO, "image"),
        Some(FormValue::ImageResource(id(ResourceKind::Images, "LOGO")))
    );
    assert_eq!(
        row(&mut engine, &state, "image").value,
        PropertyValue::Text("@images.LOGO".into())
    );

    edit(
        &mut engine,
        &mut state,
        "image",
        PropertyValue::Text("@icons.SAVE".into()),
    );

    assert_eq!(
        named(&state, LOGO, "image"),
        Some(FormValue::IconResource(id(ResourceKind::Icons, "SAVE")))
    );

    run(&mut engine, &mut state, Command::Undo);

    assert_eq!(
        named(&state, LOGO, "image"),
        Some(FormValue::ImageResource(id(ResourceKind::Images, "LOGO")))
    );
}

#[test]
fn position_is_dragged_or_typed() {
    let (mut engine, mut state) = start();

    select(&mut engine, &mut state, OK);

    let steps = engine.undo_stack().undo_len();
    let grid_id = state.ids.inspector.grid;
    let cell = grid(&mut engine, &state).value_rect("x").unwrap();
    let origin = engine.widgets().absolute_origin(grid_id);
    let start = point(origin.x + cell.x + 10, origin.y + cell.y + 5);
    let end = point(start.x + 30, start.y);

    engine.dispatch(InputEvent::MouseMove { position: start }, &mut state);
    engine.dispatch(
        InputEvent::MouseDown {
            position: start,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut state,
    );

    for dx in [5, 15, 30] {
        engine.dispatch(
            InputEvent::MouseMove {
                position: point(start.x + dx, start.y),
            },
            &mut state,
        );
    }

    assert_eq!(grid(&mut engine, &state).scrubbing(), Some(("x", 230)));

    engine.dispatch(
        InputEvent::MouseUp {
            position: end,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut state,
    );
    settle(&mut engine, &mut state);

    // One change, written to the object's own field.
    assert_eq!(grid(&mut engine, &state).scrubbing(), None);
    assert_eq!(record(&state, OK).x, 230);
    assert_eq!(engine.undo_stack().undo_len(), steps + 1);

    run(&mut engine, &mut state, Command::Undo);

    assert_eq!(record(&state, OK).x, 200);
}

#[test]
fn fonts_are_chosen_from_the_registered_families() {
    let families = vec!["Body".to_string(), "Open Sans".to_string()];
    let choices = editors::font_choices(&families, "Body 14");

    assert_eq!(choices.len(), families.len() * FONT_SIZES.len());
    assert!(choices.contains(&"Body 14".to_string()));
    assert!(choices.contains(&"Open Sans 9".to_string()));

    // A value not among them stays choosable, listed first.
    assert_eq!(editors::font_choices(&families, "Mono 7")[0], "Mono 7");

    // With nothing registered, the built-in font.
    assert!(editors::font_choices(&[], "").contains(&editors::default_font_choice()));

    let font = Introspected::text("font", "Body 14");

    assert_eq!(
        editors::editor_of(&font, &ResourceNames::default(), &families),
        PropertyEditor::Choice(choices)
    );
}

#[test]
fn references_parse_and_resolve() {
    let file = contact_file();
    let names = ResourceNames::of(&file);

    assert_eq!(
        Reference::parse(" @strings.OK_TEXT "),
        Some(Reference::String("OK_TEXT".into()))
    );
    assert_eq!(
        Reference::parse("@icons.SAVE"),
        Some(Reference::Icon("SAVE".into()))
    );
    assert_eq!(Reference::parse("OK_TEXT"), None);
    assert!(Reference::String("OK_TEXT".into()).exists(&names));
    assert!(!Reference::Image("NOPE".into()).exists(&names));
    assert_eq!(
        editors::resolve(&file, &Reference::String("OK_TEXT".into())),
        Some(PropertyValue::Text("Okay".into()))
    );
    assert!(matches!(
        editors::resolve(&file, &Reference::Icon("SAVE".into())),
        Some(PropertyValue::Text(_))
    ));
    assert_eq!(
        editors::reference_label(
            &file,
            &FormValue::ImageResource(id(ResourceKind::Images, "LOGO"))
        ),
        Some("@images.LOGO".into())
    );
    assert!(editors::parse_text("@strings.NOPE", &names).is_none());
}

#[test]
fn edit_record_writes_flags_and_references() {
    let mut file = contact_file();

    grid::edit_record(&mut file, OK, None, "Cancel", &PropertyValue::Bool(true)).unwrap();
    assert_ne!(
        file.objects[OK as usize].behavior & u32::from(Behavior::CANCEL_ACTION.bits()),
        0
    );

    grid::edit_record(
        &mut file,
        OK,
        None,
        "tooltip",
        &PropertyValue::Text("@strings.OK_TEXT".into()),
    )
    .unwrap();
    assert!(
        file.objects[OK as usize]
            .properties
            .contains(&Property::named(
                "tooltip",
                FormValue::String(id(ResourceKind::Strings, "OK_TEXT"))
            ))
    );

    assert!(
        grid::edit_record(
            &mut file,
            OK,
            None,
            "tooltip",
            &PropertyValue::Text("@strings.NOPE".into()),
        )
        .is_err()
    );
    assert!(grid::edit_record(&mut file, OK, None, "Toggle", &PropertyValue::Int(1)).is_err());
}
