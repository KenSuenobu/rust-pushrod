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

//! Tests for the inspector's icon picker (#623), driven headless with the mouse.

use std::time::Instant;

use chassis::app::{self, ChassisState, OpenForm, WINDOW_H, WINDOW_W};
use chassis::commands::Command;
use chassis::editors::images;
use chassis::inspector::icon_picker::{self, LIST_NAME, PAGE, Source};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{
    FormFile, FormValue, ImageListIcon, ImageListResource, ObjectRecord, Property, SymbolKind,
};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::properties::Property as Introspected;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::property_grid::{PropertyEditor, PropertyGrid};
use pushrod_widgets::image_button::ImageButton;
use pushrod_widgets::text_field::TextField;

/// The form the tests design.
const FORM: &str = "ContactDialog";

/// The image button's object.
const SAVE: u32 = 1;

/// Returns the start of a PNG file: enough for Chassis to accept it.
fn png() -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&16u32.to_be_bytes());
    bytes.extend_from_slice(&16u32.to_be_bytes());
    bytes
}

/// A dialog with one image button and no image list.
fn file() -> FormFile {
    let mut file = FormFile::new();
    let mut dialog = ObjectRecord::new("pushrod.panel");

    dialog.width = 400;
    dialog.height = 300;

    let dialog = file.add_object(None, dialog);
    let mut save = ObjectRecord::new("pushrod.image_button");

    save.x = 20;
    save.y = 20;
    save.width = 64;
    save.height = 64;
    save.properties
        .push(Property::named("image", FormValue::Text(String::new())));
    file.add_object(Some(dialog), save);
    file.add_symbol(SymbolKind::Id, SAVE, "SaveButton");
    file.add_form(FORM, dialog);
    file
}

/// Draws and runs a few frames.
fn settle(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), state);
    }
}

/// Opens the form of a resource file with its image button selected.
fn start(resources: FormFile) -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);

    settle(&mut engine, &mut state);
    state.resources = Some(resources);
    app::set_open_form(
        &mut state,
        &mut engine,
        Some(OpenForm {
            name: FORM.into(),
            widgets: 1,
        }),
    );
    settle(&mut engine, &mut state);

    let button = surface_button(&state);

    assert!(engine.widgets().set_design_selection(&[button]));
    settle(&mut engine, &mut state);
    (engine, state)
}

/// Returns the image button on the design surface.
fn surface_button(state: &ChassisState) -> WidgetId {
    state.designer.form().unwrap().id(SAVE).unwrap()
}

/// Returns the picture the design surface's button shows.
fn surface_image(engine: &mut Engine<ChassisState>, state: &ChassisState) -> String {
    engine
        .widgets()
        .get_as::<ImageButton>(surface_button(state))
        .unwrap()
        .image()
        .to_string()
}

/// Returns the property as the resource file stores it.
fn stored(state: &ChassisState) -> Option<FormValue> {
    state.resources.as_ref().unwrap().objects[SAVE as usize]
        .properties
        .iter()
        .find_map(|p| match p {
            Property::Named { name, value } if name == "image" => Some(value.clone()),
            _ => None,
        })
}

/// Clicks a widget's center with the left button.
fn click(engine: &mut Engine<ChassisState>, state: &mut ChassisState, id: WidgetId) {
    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();
    let at = point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    );

    for event in [
        InputEvent::MouseMove { position: at },
        InputEvent::MouseDown {
            button: MouseButton::Left,
            position: at,
            clicks: 1,
        },
        InputEvent::MouseUp {
            button: MouseButton::Left,
            position: at,
            clicks: 1,
        },
    ] {
        engine.dispatch(event, state);
    }

    settle(engine, state);
}

/// Opens the picker by clicking the `image` value in the property grid.
fn open_picker(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let grid = state.ids.inspector.grid;
    let cell = engine
        .widgets()
        .get_as::<PropertyGrid>(grid)
        .unwrap()
        .value_rect("image")
        .expect("the image row is in view");
    let origin = engine.widgets().absolute_origin(grid);
    let at = point(origin.x + cell.x + 4, origin.y + cell.y + 4);

    for event in [
        InputEvent::MouseDown {
            button: MouseButton::Left,
            position: at,
            clicks: 1,
        },
        InputEvent::MouseUp {
            button: MouseButton::Left,
            position: at,
            clicks: 1,
        },
    ] {
        engine.dispatch(event, state);
    }

    settle(engine, state);
    assert_eq!(
        engine.widgets().top_modal(),
        Some(state.ids.icon_picker.root)
    );
}

/// Types into the picker's search field.
fn search(engine: &mut Engine<ChassisState>, state: &mut ChassisState, text: &str) {
    let field = state.ids.icon_picker.search;

    assert!(engine.widgets().set_focus(field));
    engine.dispatch(InputEvent::Text(text.into()), state);
    settle(engine, state);
    assert_eq!(
        engine.widgets().get_as::<TextField>(field).unwrap().text(),
        text
    );
}

/// Returns the grid cell whose tooltip is `tooltip`.
fn cell(engine: &mut Engine<ChassisState>, state: &ChassisState, tooltip: &str) -> WidgetId {
    state
        .ids
        .icon_picker
        .cells
        .into_iter()
        .find(|&id| {
            engine
                .widgets()
                .get(id)
                .is_some_and(|w| !w.is_hidden() && w.tooltip() == tooltip)
        })
        .unwrap_or_else(|| panic!("no cell {tooltip}"))
}

/// Picks an icon through the dialog.
fn pick(engine: &mut Engine<ChassisState>, state: &mut ChassisState, tooltip: &str) {
    open_picker(engine, state);

    let cell = cell(engine, state, tooltip);

    click(engine, state, cell);
    assert_eq!(engine.widgets().top_modal(), None);
}

/// Returns the names in each image list of the edited file.
fn lists(state: &ChassisState) -> Vec<(String, Vec<String>)> {
    state
        .resources
        .as_ref()
        .unwrap()
        .resources
        .image_lists
        .iter()
        .map(|e| {
            (
                e.name.clone(),
                e.value.icons.iter().map(|i| i.name.clone()).collect(),
            )
        })
        .collect()
}

#[test]
fn picking_a_bundled_icon_adds_only_it_and_shows_it() {
    let (mut engine, mut state) = start(file());

    pick(&mut engine, &mut state, "save (bundled)");

    assert_eq!(stored(&state), Some(FormValue::Text("icon:save".into())));
    assert_eq!(surface_image(&mut engine, &state), "icon:save");
    assert_eq!(lists(&state), [(LIST_NAME.into(), vec!["save".into()])]);
    assert_eq!(state.resources.as_ref().unwrap().resources.images.len(), 2);
    assert!(state.resources.as_ref().unwrap().to_bytes().is_ok());

    // A second icon joins the list; picking the first again adds nothing.
    pick(&mut engine, &mut state, "open (bundled)");
    pick(&mut engine, &mut state, "save (bundled)");

    assert_eq!(
        lists(&state),
        [(LIST_NAME.into(), vec!["save".into(), "open".into()])]
    );
    assert_eq!(state.resources.as_ref().unwrap().resources.images.len(), 4);
}

#[test]
fn a_pick_is_one_undo_step() {
    let (mut engine, mut state) = start(file());

    pick(&mut engine, &mut state, "save (bundled)");
    assert!(engine.trigger_action(state.action(Command::Undo).unwrap()));
    settle(&mut engine, &mut state);

    assert_eq!(stored(&state), Some(FormValue::Text(String::new())));
    assert_eq!(surface_image(&mut engine, &state), "");
    assert!(lists(&state).is_empty());

    assert!(engine.trigger_action(state.action(Command::Redo).unwrap()));
    settle(&mut engine, &mut state);

    assert_eq!(surface_image(&mut engine, &state), "icon:save");
    assert_eq!(lists(&state).len(), 1);
}

#[test]
fn search_finds_icons_by_name() {
    let (mut engine, mut state) = start(file());

    open_picker(&mut engine, &mut state);
    search(&mut engine, &mut state, "ARROW");

    let names: Vec<&str> = state
        .icon_picker
        .matching()
        .iter()
        .map(|c| c.name.as_str())
        .collect();

    assert_eq!(
        names,
        ["arrow-up", "arrow-down", "arrow-left", "arrow-right"]
    );

    let found = cell(&mut engine, &state, "arrow-left (bundled)");

    click(&mut engine, &mut state, found);
    assert_eq!(surface_image(&mut engine, &state), "icon:arrow-left");
}

#[test]
fn cancel_changes_nothing_and_none_clears() {
    let (mut engine, mut state) = start(file());

    pick(&mut engine, &mut state, "save (bundled)");

    let before = state.resources.clone();

    open_picker(&mut engine, &mut state);

    let cancel = state.ids.icon_picker.cancel;

    click(&mut engine, &mut state, cancel);
    assert_eq!(state.resources, before);

    open_picker(&mut engine, &mut state);

    let none = state.ids.icon_picker.none;

    click(&mut engine, &mut state, none);
    assert_eq!(surface_image(&mut engine, &state), "");
    assert_eq!(stored(&state), Some(FormValue::Text(String::new())));
}

#[test]
fn the_files_images_and_lists_are_offered() {
    let mut resources = file();

    images::import_bytes(&mut resources, "LOGO", png()).unwrap();

    let logo = resources.resources.images.iter().next().unwrap().id;

    resources
        .resources
        .image_lists
        .add(
            "TOOLBAR",
            ImageListResource::new(16, false, vec![ImageListIcon::new("brand", logo, None)]),
        )
        .unwrap();

    let (mut engine, mut state) = start(resources);

    pick(&mut engine, &mut state, "brand (TOOLBAR)");
    assert_eq!(stored(&state), Some(FormValue::Text("icon:brand".into())));
    assert_eq!(lists(&state).len(), 1);

    pick(&mut engine, &mut state, "@images.LOGO");
    assert_eq!(stored(&state), Some(FormValue::ImageResource(logo)));
}

#[test]
fn the_grid_has_pages() {
    let (mut engine, mut state) = start(file());
    let mut resources = state.resources.clone().unwrap();

    images::import_bytes(&mut resources, "LOGO", png()).unwrap();

    for n in 0..PAGE {
        images::import_bytes(&mut resources, &format!("EXTRA_{n}"), png()).unwrap();
    }

    state.resources = Some(resources);
    open_picker(&mut engine, &mut state);
    assert_eq!(state.icon_picker.pages(), 2);

    let next = state.ids.icon_picker.next;

    click(&mut engine, &mut state, next);
    assert_eq!(state.icon_picker.page, 1);
    assert_eq!(
        state.icon_picker.at(0).map(|c| c.source.clone()),
        Some(Source::Resource)
    );

    let previous = state.ids.icon_picker.previous;

    click(&mut engine, &mut state, previous);
    assert_eq!(state.icon_picker.page, 0);
}

#[test]
fn a_name_in_use_and_a_list_of_another_kind_are_left_alone() {
    let mut resources = file();

    images::import_bytes(&mut resources, "LOGO", png()).unwrap();

    let logo = resources.resources.images.iter().next().unwrap().id;

    resources
        .resources
        .image_lists
        .add(
            LIST_NAME,
            ImageListResource::new(24, false, vec![ImageListIcon::new("save", logo, None)]),
        )
        .unwrap();

    assert_eq!(
        icon_picker::add_bundled(&mut resources, "save").unwrap(),
        "save-2"
    );
    assert_eq!(
        icon_picker::add_bundled(&mut resources, "save").unwrap(),
        "save-2"
    );
    assert!(icon_picker::add_bundled(&mut resources, "nothing").is_err());

    let names: Vec<&str> = resources
        .resources
        .image_lists
        .iter()
        .map(|e| e.name.as_str())
        .collect();

    assert_eq!(names, [LIST_NAME, "ICONS_2"]);
    assert!(resources.validate().is_ok());
}

#[test]
fn picking_the_name_a_property_already_holds_still_adds_the_icon() {
    let mut resources = file();

    // As pasted from another project: the reference, without the list that holds the icon.
    resources.objects[SAVE as usize].properties = vec![Property::named(
        "image",
        FormValue::Text("icon:save".into()),
    )];

    let (mut engine, mut state) = start(resources);

    pick(&mut engine, &mut state, "save (bundled)");

    assert_eq!(stored(&state), Some(FormValue::Text("icon:save".into())));
    assert_eq!(lists(&state), [(LIST_NAME.into(), vec!["save".into()])]);
}

#[test]
fn an_icon_hidden_by_a_later_list_is_not_reused() {
    let mut resources = file();

    assert_eq!(
        icon_picker::add_bundled(&mut resources, "save").unwrap(),
        "save"
    );
    images::import_bytes(&mut resources, "LOGO", png()).unwrap();

    let logo = resources
        .resources
        .images
        .iter()
        .find(|e| e.name == "LOGO")
        .unwrap()
        .id;

    // `icon:save` now draws this list's picture, not the bundled one.
    resources
        .resources
        .image_lists
        .add(
            "TOOLBAR",
            ImageListResource::new(16, false, vec![ImageListIcon::new("save", logo, None)]),
        )
        .unwrap();

    assert_eq!(
        icon_picker::add_bundled(&mut resources, "save").unwrap(),
        "save-2"
    );
    assert_eq!(
        icon_picker::add_bundled(&mut resources, "save").unwrap(),
        "save-2"
    );
}

#[test]
fn only_icon_properties_open_the_picker() {
    let text = |name: &str| Introspected::text(name, String::new());

    assert!(icon_picker::is_icon_property("acme.tile", &text("icon")));
    assert!(icon_picker::is_icon_property(
        "acme.tile",
        &text("close_icon")
    ));
    assert!(icon_picker::is_icon_property(
        "pushrod.image_button",
        &text("image")
    ));
    assert!(!icon_picker::is_icon_property(
        "pushrod.image",
        &text("path")
    ));

    let (mut engine, state) = start(file());
    let grid = engine
        .widgets()
        .get_as::<PropertyGrid>(state.ids.inspector.grid)
        .unwrap();

    assert_eq!(
        grid.property("image").map(|p| p.editor.clone()),
        Some(PropertyEditor::Picker)
    );
}
