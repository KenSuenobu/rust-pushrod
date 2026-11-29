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

//! Tests for the icon editor (#176): choosing an icon's image, mask, and selected image,
//! editing its caption, the previews, and widgets that refer to an icon by ID.

use std::time::Instant;

use chassis::app::{self, ChassisState, Command, WINDOW_H, WINDOW_W};
use chassis::editors::icons::{self, IconPart, IconRow, NONE_LABEL};
use chassis::editors::images;
use chassis::editors::table;
use chassis::project::resources::{self, ResourceKind};
use chassis::project::{new_project, open_project, save_project};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, IconResource, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::image_widget::ImageWidget;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use tempfile::TempDir;

fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    registry
}

/// Returns the start of a PNG file of a size.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes
}

/// Adds the sample images (`SAVE`, `SAVE_DOWN`, `SAVE_MASK`), the icon `SAVE_ICON` showing
/// `SAVE`, and a widget that refers to the icon.
fn add_samples(file: &mut FormFile, root: u32) {
    images::import_bytes(file, "SAVE", png(16, 16)).unwrap();
    images::import_bytes(file, "SAVE_DOWN", png(16, 17)).unwrap();
    images::import_bytes(file, "SAVE_MASK", png(16, 18)).unwrap();
    file.resources
        .icons
        .add(
            "SAVE_ICON",
            IconResource {
                image: 1,
                mask: None,
                selected: None,
                caption: "Save".to_string(),
            },
        )
        .unwrap();

    let widget = file.add_object(Some(root), ObjectRecord::new("pushrod.icon"));

    file.add_symbol(SymbolKind::Id, widget, "SAVE_BUTTON");
    icons::set_icon_ref(file, widget, "path", "SAVE_ICON").unwrap();
}

/// A resource file holding the samples.
fn sample_file() -> FormFile {
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("pushrod.panel"));

    file.add_form("MainWindow", root);
    add_samples(&mut file, root);
    file
}

/// Runs the engine a few frames.
fn settle(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), state);
    }
}

/// Opens the window on a project holding the samples, with the icon editor open on
/// `SAVE_ICON`.
fn start(dir: &TempDir) -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);
    let root = dir.path().join("notes");
    let mut project = new_project(&root, &registry()).unwrap();
    let mut file = project.resource_file().unwrap().clone();
    let form_root = file.forms[0].root;

    add_samples(&mut file, form_root);
    save_project(&mut project, file, &registry()).unwrap();
    app::set_project(&mut state, &mut engine, open_project(&root).unwrap());
    assert!(app::open_resource(
        &mut state,
        &mut engine,
        ResourceKind::Icons,
        "SAVE_ICON"
    ));
    settle(&mut engine, &mut state);
    (engine, state)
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

/// The icon `SAVE_ICON` in the edited resource file.
fn icon(state: &ChassisState) -> IconResource {
    state
        .resources
        .as_ref()
        .unwrap()
        .resources
        .icons
        .by_name("SAVE_ICON")
        .unwrap()
        .value
        .clone()
}

/// A button's label.
fn label(engine: &mut Engine<ChassisState>, id: WidgetId) -> String {
    engine.widgets().get_as::<Button>(id).unwrap().get_text()
}

/// A text widget's text.
fn text(engine: &mut Engine<ChassisState>, id: WidgetId) -> String {
    engine.widgets().get_as::<Text>(id).unwrap().get_text()
}

#[test]
fn rows_show_the_name_id_and_caption() {
    let file = sample_file();

    assert_eq!(
        icons::rows(&file),
        [IconRow {
            id: 1,
            name: "SAVE_ICON".into(),
            caption: "Save".into()
        }]
    );
    assert_eq!(icons::rows(&file)[0].cells(), ["SAVE_ICON", "1", "Save"]);
}

#[test]
fn parts_cycle_through_the_images_and_optional_parts_through_none() {
    let mut file = sample_file();

    assert_eq!(icons::next_image(&file, Some(1), false), Some(2));
    assert_eq!(icons::next_image(&file, Some(3), false), Some(1));
    assert_eq!(icons::next_image(&file, None, true), Some(1));
    assert_eq!(icons::next_image(&file, Some(3), true), None);

    for expected in [Some(1), Some(2), Some(3), None] {
        icons::cycle_part(&mut file, "SAVE_ICON", IconPart::Mask).unwrap();
        assert_eq!(icons::part(&file, "SAVE_ICON", IconPart::Mask), expected);
    }

    icons::cycle_part(&mut file, "SAVE_ICON", IconPart::Image).unwrap();
    assert_eq!(icons::part(&file, "SAVE_ICON", IconPart::Image), Some(2));
}

#[test]
fn set_part_refuses_a_missing_image_and_an_icon_without_a_picture() {
    let mut file = sample_file();

    assert!(icons::set_part(&mut file, "SAVE_ICON", IconPart::Image, None).is_err());
    assert!(icons::set_part(&mut file, "SAVE_ICON", IconPart::Selected, Some(99)).is_err());
    assert!(icons::set_part(&mut file, "MISSING", IconPart::Mask, None).is_err());

    icons::set_part(&mut file, "SAVE_ICON", IconPart::Selected, Some(2)).unwrap();
    assert_eq!(icons::choice_label(&file, Some(2)), "SAVE_DOWN");
    assert_eq!(icons::choice_label(&file, None), NONE_LABEL);
}

#[test]
fn widgets_refer_to_an_icon_by_id() {
    let mut file = sample_file();
    let widget = file.objects.len() - 1;

    assert!(
        file.objects[widget]
            .properties
            .contains(&Property::named("path", FormValue::IconResource(1)))
    );
    assert_eq!(
        icons::reference_label(&file, 1).as_deref(),
        Some("@icons.SAVE_ICON")
    );
    assert_eq!(
        resources::users(&file, ResourceKind::Icons, "SAVE_ICON"),
        ["widget SAVE_BUTTON (path)"]
    );
    assert!(resources::delete(&mut file, ResourceKind::Icons, "SAVE_ICON").is_err());
}

#[test]
fn replacing_an_image_keeps_every_icon_that_shows_it() {
    let mut file = sample_file();

    images::replace(&mut file, "SAVE", png(32, 32)).unwrap();

    let image = file
        .resources
        .icons
        .by_name("SAVE_ICON")
        .unwrap()
        .value
        .image;

    assert_eq!(
        images::picture(&file, image).map(|(_, size)| size),
        Some(pushrod::geometry::Size::new(32, 32))
    );
}

#[test]
fn opening_an_icon_shows_its_parts_caption_and_preview() {
    let dir = TempDir::new().unwrap();
    let (mut engine, state) = start(&dir);
    let ids = state.ids.icons;

    assert!(state.icons.open);
    assert_eq!(
        table::selected_name(engine.widgets(), ids.table).as_deref(),
        Some("SAVE_ICON")
    );
    assert_eq!(label(&mut engine, ids.part(IconPart::Image)), "SAVE");
    assert_eq!(label(&mut engine, ids.part(IconPart::Mask)), NONE_LABEL);
    assert_eq!(label(&mut engine, ids.part(IconPart::Selected)), NONE_LABEL);
    assert_eq!(
        engine
            .widgets()
            .get_as::<TextField>(ids.caption)
            .unwrap()
            .text(),
        "Save"
    );
    assert_eq!(text(&mut engine, ids.preview.caption), "Save");
    assert_eq!(
        engine
            .widgets()
            .get_as::<ImageWidget>(ids.preview.image_2x)
            .unwrap()
            .get_size(),
        size(32, 32)
    );
    assert!(
        engine
            .widgets()
            .get(ids.selected_preview.image_1x)
            .unwrap()
            .is_hidden()
    );
    assert_eq!(
        text(&mut engine, ids.selected_preview.caption),
        "No selected image"
    );
}

#[test]
fn clicking_a_part_picks_the_next_image_as_one_undo_step() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let selected = state.ids.icons.part(IconPart::Selected);

    click(&mut engine, &mut state, selected);
    click(&mut engine, &mut state, selected);

    assert_eq!(icon(&state).selected, Some(2));
    assert_eq!(label(&mut engine, selected), "SAVE_DOWN");
    assert_eq!(
        text(&mut engine, state.ids.icons.selected_preview.caption),
        "Selected: SAVE_DOWN"
    );
    assert!(
        !engine
            .widgets()
            .get(state.ids.icons.selected_preview.image_1x)
            .unwrap()
            .is_hidden()
    );

    assert!(engine.trigger_action(state.action(Command::Undo).unwrap()));
    settle(&mut engine, &mut state);
    assert_eq!(icon(&state).selected, Some(1));
}

#[test]
fn return_in_the_caption_field_keeps_the_caption() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let field = state.ids.icons.caption;

    engine.widgets().set_focus(field);
    engine
        .widgets()
        .get_as_mut::<TextField>(field)
        .unwrap()
        .set_text("Save All");
    engine.dispatch(
        InputEvent::KeyDown {
            key: Key::Return,
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        &mut state,
    );
    settle(&mut engine, &mut state);

    assert_eq!(icon(&state).caption, "Save All");
    assert_eq!(
        icons::rows(state.resources.as_ref().unwrap())[0].caption,
        "Save All"
    );
}

#[test]
fn add_asks_for_a_name_and_the_parts_need_a_selection() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let ids = state.ids.icons;

    click(&mut engine, &mut state, ids.add);
    assert_eq!(
        state.name_request,
        Some(chassis::resource_commands::NameRequest::Add(
            ResourceKind::Icons
        ))
    );

    if let Some(modal) = engine.widgets().top_modal() {
        engine.widgets().get_mut(modal).unwrap().set_hidden(true);
    }

    engine
        .widgets()
        .get_as_mut::<pushrod_widgets::table_view::TableView>(ids.table)
        .unwrap()
        .clear_selection();
    state.drawer_selection = None;
    app::refresh(&mut engine, &state);

    for id in [ids.rename, ids.delete, ids.caption]
        .into_iter()
        .chain(ids.parts)
    {
        assert!(!engine.widgets().get(id).unwrap().is_enabled());
    }

    assert_eq!(
        text(&mut engine, ids.preview.caption),
        "Select an icon to preview it"
    );
}
