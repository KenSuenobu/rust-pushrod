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

//! Tests for the image editor (#176): importing PNG files (Add and dropped from the operating
//! system), the 1x and 2x preview, rename, replace keeping the ID, delete warnings, and widgets
//! that refer to an image by ID.

use std::path::{Path, PathBuf};
use std::time::Instant;

use chassis::app::{self, ChassisState, Command, WINDOW_H, WINDOW_W};
use chassis::editors::images::{self, ImageRow};
use chassis::editors::page::{self, BOX_1X};
use chassis::editors::table;
use chassis::project::resources::{self, ResourceKind};
use chassis::project::{new_project, open_project, save_project};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::event::EventTarget;
use pushrod::form::{FormFile, FormValue, IconResource, ObjectRecord, SymbolKind};
use pushrod::geometry::{Size, point, size};
use pushrod::image_data;
use pushrod::input::{InputEvent, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::alert::Alert;
use pushrod_widgets::image_widget::ImageWidget;
use pushrod_widgets::text::Text;
use tempfile::TempDir;

fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    registry
}

/// Returns the start of a PNG file of a size: enough for Chassis to accept it and read its
/// size.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes
}

/// Writes a PNG file of a size into a folder.
fn write_png(dir: &Path, name: &str, width: u32, height: u32) -> PathBuf {
    let path = dir.join(name);

    std::fs::write(&path, png(width, height)).unwrap();
    path
}

/// A resource file with one form, an image, an icon that shows it, and a widget that refers
/// to it.
fn sample_file() -> FormFile {
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("pushrod.panel"));

    file.add_form("MainWindow", root);
    add_samples(&mut file, root);
    file
}

/// Adds the sample images, icon, and widget.
fn add_samples(file: &mut FormFile, root: u32) {
    let logo = images::import_bytes(file, "APP_LOGO", png(32, 16)).unwrap();

    images::import_bytes(file, "SPARE", png(8, 8)).unwrap();

    let id = resources::id_of(file, ResourceKind::Images, &logo).unwrap();

    file.resources
        .icons
        .add(
            "LOGO_ICON",
            IconResource {
                image: id,
                mask: None,
                selected: None,
                caption: "Acme".to_string(),
            },
        )
        .unwrap();

    let picture = file.add_object(Some(root), ObjectRecord::new("pushrod.image"));

    file.add_symbol(SymbolKind::Id, picture, "BANNER");
    images::set_image_ref(file, picture, "path", "APP_LOGO").unwrap();
}

/// Runs the engine a few frames.
fn settle(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), state);
    }
}

/// Opens the window on a new project holding the samples, with the image editor open on
/// `APP_LOGO`.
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
        ResourceKind::Images,
        "APP_LOGO"
    ));
    settle(&mut engine, &mut state);
    (engine, state)
}

/// Runs a command.
fn run(engine: &mut Engine<ChassisState>, state: &mut ChassisState, command: Command) {
    assert!(engine.trigger_action(state.action(command).unwrap()));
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

/// Drops files from the operating system on the middle of a widget.
fn drop_files(
    engine: &mut Engine<ChassisState>,
    state: &mut ChassisState,
    id: WidgetId,
    paths: Vec<PathBuf>,
) {
    settle(engine, state);

    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();
    let position = point(origin.x + extent.w as i32 / 2, origin.y + 4);

    engine.dispatch(InputEvent::FilesDropped { position, paths }, state);
    settle(engine, state);
}

/// The names of the images in the edited resource file.
fn image_names(state: &ChassisState) -> Vec<String> {
    resources::names(state.resources.as_ref().unwrap(), ResourceKind::Images)
}

/// An image's ID and bytes in the edited resource file.
fn image(state: &ChassisState, name: &str) -> Option<(u32, Vec<u8>)> {
    let file = state.resources.as_ref().unwrap();
    let entry = file.resources.images.by_name(name)?;

    Some((entry.id, entry.value.clone()))
}

/// Whether a widget is hidden.
fn hidden(engine: &mut Engine<ChassisState>, id: WidgetId) -> bool {
    engine.widgets().get(id).unwrap().is_hidden()
}

/// A text widget's text.
fn text(engine: &mut Engine<ChassisState>, id: WidgetId) -> String {
    engine.widgets().get_as::<Text>(id).unwrap().get_text()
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
fn file_names_become_image_names() {
    assert_eq!(
        images::base_name(Path::new("/tmp/app-logo.png")),
        "APP_LOGO"
    );
    assert_eq!(images::base_name(Path::new("2x icon.png")), "IMAGE_2X_ICON");
    assert_eq!(images::base_name(Path::new("--.png")), images::DEFAULT_NAME);
    assert_eq!(images::base_name(Path::new("Save__Me!.PNG")), "SAVE_ME");
}

#[test]
fn an_import_gets_an_unused_name() {
    let mut file = sample_file();

    assert_eq!(images::unused_name(&file, "APP_LOGO"), "APP_LOGO_2");
    assert_eq!(
        images::import_bytes(&mut file, "APP_LOGO", png(4, 4)).unwrap(),
        "APP_LOGO_2"
    );
    assert_eq!(images::unused_name(&file, "NEW"), "NEW");
}

#[test]
fn only_png_files_are_imported() {
    let dir = TempDir::new().unwrap();
    let mut file = sample_file();
    let gif = dir.path().join("photo.gif");

    std::fs::write(&gif, b"GIF89a").unwrap();

    let error = images::import(&mut file, &gif).unwrap_err();

    assert_eq!(error.to_string(), "photo.gif is not a PNG file");
    assert!(images::import(&mut file, &dir.path().join("missing.png")).is_err());

    let png = write_png(dir.path(), "toolbar-save.png", 16, 16);

    assert_eq!(images::import(&mut file, &png).unwrap(), "TOOLBAR_SAVE");
}

#[test]
fn rows_show_the_name_id_and_size_in_id_order() {
    let mut file = sample_file();

    resources::add(&mut file, ResourceKind::Images, "EMPTY").unwrap();

    let rows = images::rows(&file);

    assert_eq!(
        rows,
        [
            ImageRow {
                id: 1,
                name: "APP_LOGO".into(),
                size: Some(Size::new(32, 16))
            },
            ImageRow {
                id: 2,
                name: "SPARE".into(),
                size: Some(Size::new(8, 8))
            },
            ImageRow {
                id: 3,
                name: "EMPTY".into(),
                size: None
            },
        ]
    );
    assert_eq!(rows[0].cells(), ["APP_LOGO", "1", "32 × 16"]);
    assert_eq!(rows[2].cells(), ["EMPTY", "3", "none"]);
}

#[test]
fn replace_keeps_the_name_and_id() {
    let mut file = sample_file();
    let id = resources::id_of(&file, ResourceKind::Images, "APP_LOGO").unwrap();
    let before = images::picture(&file, id).unwrap();

    images::replace(&mut file, "APP_LOGO", png(64, 64)).unwrap();

    let after = images::picture(&file, id).unwrap();

    assert_eq!(
        resources::id_of(&file, ResourceKind::Images, "APP_LOGO"),
        Some(id)
    );
    assert_eq!(after.1, Size::new(64, 64));
    assert_ne!(after.0, before.0, "new bytes draw under a new key");
    assert_eq!(image_data::size(&after.0), Some(Size::new(64, 64)));
    assert!(images::replace(&mut file, "APP_LOGO", b"nope".to_vec()).is_err());
    assert!(images::replace(&mut file, "MISSING", png(1, 1)).is_err());
}

#[test]
fn widgets_refer_to_an_image_by_id() {
    let file = sample_file();
    let id = resources::id_of(&file, ResourceKind::Images, "APP_LOGO").unwrap();
    let banner = file.objects.len() as u32 - 1;

    assert!(
        file.objects[banner as usize]
            .properties
            .iter()
            .any(|p| matches!(
                p,
                pushrod::form::Property::Named { name, value: FormValue::ImageResource(used) }
                    if name == "path" && *used == id
            ))
    );
    assert_eq!(
        images::reference_label(&file, id).as_deref(),
        Some("@images.APP_LOGO")
    );
    assert_eq!(
        images::widget_users(&file, "APP_LOGO"),
        ["widget BANNER (path)"]
    );
    assert_eq!(
        resources::users(&file, ResourceKind::Images, "APP_LOGO"),
        ["icon LOGO_ICON", "widget BANNER (path)"]
    );
    assert!(resources::users(&file, ResourceKind::Images, "SPARE").is_empty());
    assert!(resources::delete(&mut file.clone(), ResourceKind::Images, "APP_LOGO").is_err());
}

#[test]
fn the_preview_is_1x_and_2x_and_scales_down_a_large_picture() {
    assert_eq!(
        page::preview_sizes(Size::new(32, 16)),
        (Size::new(32, 16), Size::new(64, 32))
    );
    assert_eq!(
        page::preview_sizes(Size::new(400, 200)),
        (Size::new(BOX_1X, BOX_1X / 2), Size::new(2 * BOX_1X, BOX_1X))
    );
    assert_eq!(
        page::preview_sizes(Size::new(10, 1000)),
        (Size::new(1, BOX_1X), Size::new(2, 2 * BOX_1X))
    );
}

#[test]
fn opening_an_image_shows_the_editor_and_its_preview() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let ids = state.ids.images;

    assert!(state.images.open);
    assert!(!hidden(&mut engine, ids.root));
    assert!(hidden(&mut engine, state.ids.editor_tabs.tabs));
    assert_eq!(
        table::selected_name(engine.widgets(), ids.table).as_deref(),
        Some("APP_LOGO")
    );

    let one = engine
        .widgets()
        .get_as::<ImageWidget>(ids.preview.image_1x)
        .unwrap();
    let key = one.path().to_string();

    assert_eq!(one.get_size(), size(32, 16));
    assert_eq!(image_data::size(&key), Some(Size::new(32, 16)));
    assert_eq!(
        engine
            .widgets()
            .get_as::<ImageWidget>(ids.preview.image_2x)
            .unwrap()
            .get_size(),
        size(64, 32)
    );
    assert_eq!(text(&mut engine, ids.preview.caption), "APP_LOGO  32 × 16");

    // Opening a form brings the tabs back.
    assert!(app::open_resource(
        &mut state,
        &mut engine,
        ResourceKind::Forms,
        "MainWindow"
    ));
    settle(&mut engine, &mut state);
    assert!(!state.images.open);
    assert!(hidden(&mut engine, ids.root));
    assert!(!hidden(&mut engine, state.ids.editor_tabs.tabs));
}

#[test]
fn only_one_resource_editor_is_open_at_a_time() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);

    assert!(app::open_resource(
        &mut state,
        &mut engine,
        ResourceKind::Icons,
        "LOGO_ICON"
    ));
    settle(&mut engine, &mut state);
    assert!(state.icons.open);
    assert!(!state.images.open);
    assert!(hidden(&mut engine, state.ids.images.root));
    assert!(!hidden(&mut engine, state.ids.icons.root));
    assert!(hidden(&mut engine, state.ids.editor_tabs.tabs));
}

#[test]
fn dropping_png_files_on_the_images_section_imports_them_as_one_undo_step() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let files = TempDir::new().unwrap();
    let paths = vec![
        write_png(files.path(), "open-folder.png", 24, 24),
        write_png(files.path(), "notes.txt", 1, 1),
        write_png(files.path(), "close.png", 16, 16),
    ];

    std::fs::write(&paths[1], b"plain text").unwrap();

    // Opening a form first shows that a drop opens the image editor.
    app::open_resource(&mut state, &mut engine, ResourceKind::Forms, "MainWindow");

    let section = state
        .ids
        .project_drawer
        .section(ResourceKind::Images)
        .expander;

    drop_files(&mut engine, &mut state, section, paths);

    assert_eq!(
        image_names(&state),
        ["APP_LOGO", "SPARE", "OPEN_FOLDER", "CLOSE"]
    );
    assert_eq!(state.message, "notes.txt is not a PNG file");
    assert!(state.images.open);
    assert_eq!(
        table::selected_name(engine.widgets(), state.ids.images.table).as_deref(),
        Some("CLOSE")
    );
    assert!(state.status.modified);

    run(&mut engine, &mut state, Command::Undo);
    assert_eq!(image_names(&state), ["APP_LOGO", "SPARE"]);
}

#[test]
fn dropping_a_png_on_the_editor_imports_it() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let files = TempDir::new().unwrap();
    let path = write_png(files.path(), "banner.png", 120, 40);
    let page = state.ids.images.root;

    drop_files(&mut engine, &mut state, page, vec![path]);

    assert_eq!(
        image(&state, "BANNER").map(|(_, data)| data),
        Some(png(120, 40))
    );
}

#[test]
fn replacing_from_a_file_keeps_the_id_and_undo_takes_it_back() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let files = TempDir::new().unwrap();
    let path = write_png(files.path(), "logo-2.png", 48, 48);
    let (id, before) = image(&state, "APP_LOGO").unwrap();
    let key_before = engine
        .widgets()
        .get_as::<ImageWidget>(state.ids.images.preview.image_1x)
        .unwrap()
        .path()
        .to_string();

    let action = state.action(Command::Undo).unwrap();

    replace_through_ui(&mut engine, &mut state, "APP_LOGO", &path);

    assert_eq!(image(&state, "APP_LOGO"), Some((id, png(48, 48))));

    let key_after = engine
        .widgets()
        .get_as::<ImageWidget>(state.ids.images.preview.image_1x)
        .unwrap()
        .path()
        .to_string();

    assert_ne!(key_after, key_before, "the preview follows the new picture");
    assert_eq!(
        text(&mut engine, state.ids.images.preview.caption),
        "APP_LOGO  48 × 48"
    );

    assert!(engine.trigger_action(action));
    settle(&mut engine, &mut state);
    assert_eq!(image(&state, "APP_LOGO"), Some((id, before)));
}

/// Asks the window to replace an image from a file.
struct Replace(String, PathBuf);

/// Replaces an image from a file, as the file chooser's completion does once a file is chosen.
fn replace_through_ui(
    engine: &mut Engine<ChassisState>,
    state: &mut ChassisState,
    name: &str,
    path: &Path,
) {
    engine.on_custom::<Replace, _>(|state: &mut ChassisState, ui, _, request| {
        images::replace_from(state, ui, &request.0, &request.1);
    });
    engine.sender().post(
        EventTarget::ApplicationOnly,
        Replace(name.into(), path.into()),
    );
    settle(engine, state);
}

#[test]
fn replace_rename_and_delete_need_a_selection() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let ids = state.ids.images;
    let enabled =
        |engine: &mut Engine<ChassisState>, id| engine.widgets().get(id).unwrap().is_enabled();

    assert!(enabled(&mut engine, ids.replace));

    engine
        .widgets()
        .get_as_mut::<pushrod_widgets::table_view::TableView>(ids.table)
        .unwrap()
        .clear_selection();
    app::refresh(&mut engine, &state);
    settle(&mut engine, &mut state);

    for id in [ids.replace, ids.rename, ids.delete] {
        assert!(!enabled(&mut engine, id));
    }

    assert!(hidden(&mut engine, ids.preview.image_1x));
    assert_eq!(
        text(&mut engine, ids.preview.caption),
        "Select an image to preview it"
    );
}

#[test]
fn deleting_a_used_image_warns_and_lists_the_users() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let delete = state.ids.images.delete;

    click(&mut engine, &mut state, delete);

    assert_eq!(
        state.message,
        "APP_LOGO is used by icon LOGO_ICON, widget BANNER (path); change or delete that first"
    );
    assert!(image(&state, "APP_LOGO").is_some());

    // An image nothing uses asks first.
    table::select(engine.widgets(), state.ids.images.table, "SPARE");
    app::refresh(&mut engine, &state);
    click(&mut engine, &mut state, delete);
    assert_eq!(
        alert_message(&mut engine),
        "Its ID is never reused. Undo brings it back."
    );
}

#[test]
fn rename_asks_for_a_name_and_keeps_the_id() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let (id, _) = image(&state, "APP_LOGO").unwrap();
    let rename = state.ids.images.rename;

    click(&mut engine, &mut state, rename);
    assert_eq!(
        state.name_request,
        Some(chassis::resource_commands::NameRequest::Rename(
            ResourceKind::Images,
            "APP_LOGO".into()
        ))
    );

    let mut file = state.resources.clone().unwrap();

    resources::rename(&mut file, ResourceKind::Images, "APP_LOGO", "COMPANY_LOGO").unwrap();
    assert_eq!(
        resources::id_of(&file, ResourceKind::Images, "COMPANY_LOGO"),
        Some(id)
    );
}
