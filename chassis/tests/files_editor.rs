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

//! Tests for the file editor (#177): importing files (Add and dropped from the operating
//! system) with a name, ID, and MIME type, the size and text preview, replace keeping the ID,
//! export, delete, and loading a file by ID at run time.

use std::path::{Path, PathBuf};
use std::time::Instant;

use chassis::app::{self, ChassisState, Command, WINDOW_H, WINDOW_W};
use chassis::editors::files::{self, DEFAULT_MIME, FileRow};
use chassis::editors::table;
use chassis::project::resources::{self, ResourceKind};
use chassis::project::{new_project, open_project, save_project};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::event::EventTarget;
use pushrod::form::{FileResource, FormFile, ObjectRecord};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::resource::{FileId, Resources};
use pushrod::widget::WidgetId;
use pushrod_widgets::alert::Alert;
use pushrod_widgets::custom_paint::CustomPaint;
use pushrod_widgets::file_chooser::FileChooser;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use tempfile::TempDir;

/// The sample license text: fictional.
const LICENSE: &str = "Acme Notes\nCopyright (c) Example Co.\n\nPermission is granted.";

fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    registry
}

/// Adds the sample files: `LICENSE` (text) and `SOUND` (binary).
fn add_samples(file: &mut FormFile) {
    files::import_bytes(file, "LICENSE", "text/plain", LICENSE.as_bytes().to_vec()).unwrap();
    files::import_bytes(file, "SOUND", "audio/wav", vec![0, 1, 2, 255]).unwrap();
}

/// A resource file holding the samples.
fn sample_file() -> FormFile {
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("pushrod.panel"));

    file.add_form("MainWindow", root);
    add_samples(&mut file);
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

/// Opens the window on a project holding the samples, with the file editor open on `LICENSE`.
fn start(dir: &TempDir) -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);
    let root = dir.path().join("notes");
    let mut project = new_project(&root, &registry()).unwrap();
    let mut file = project.resource_file().unwrap().clone();

    add_samples(&mut file);
    save_project(&mut project, file, &registry()).unwrap();
    app::set_project(&mut state, &mut engine, open_project(&root).unwrap());
    assert!(app::open_resource(
        &mut state,
        &mut engine,
        ResourceKind::Files,
        "LICENSE"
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

    for down in [true, false] {
        let event = if down {
            InputEvent::MouseDown {
                position,
                button: MouseButton::Left,
                clicks: 1,
            }
        } else {
            InputEvent::MouseUp {
                position,
                button: MouseButton::Left,
                clicks: 1,
            }
        };

        engine.dispatch(event, state);
    }

    settle(engine, state);
}

/// Drops files from the operating system near the top of a widget.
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

/// Asks the window to replace a file from disk, or export one.
enum Request {
    /// Replace the named file with the file on disk.
    Replace(String, PathBuf),
    /// Export the named file to the path.
    Export(String, PathBuf),
}

/// Runs a request as the file chooser's completion does once a file is chosen.
fn through_ui(engine: &mut Engine<ChassisState>, state: &mut ChassisState, request: Request) {
    engine.on_custom::<Request, _>(|state: &mut ChassisState, ui, _, request| match request {
        Request::Replace(name, path) => files::replace_from(state, ui, name, path),
        Request::Export(name, path) => files::export_to(state, ui, name, path),
    });
    engine.sender().post(EventTarget::ApplicationOnly, request);
    settle(engine, state);
}

/// A file in the edited resource file: its ID, type, and contents.
fn entry(state: &ChassisState, name: &str) -> Option<(u32, String, Vec<u8>)> {
    let file = state.resources.as_ref().unwrap();
    let entry = file.resources.files.by_name(name)?;

    Some((entry.id, entry.value.mime.clone(), entry.value.data.clone()))
}

/// A text widget's text.
fn text(engine: &mut Engine<ChassisState>, id: WidgetId) -> String {
    engine.widgets().get_as::<Text>(id).unwrap().get_text()
}

/// The text the preview shows.
fn preview(engine: &mut Engine<ChassisState>, state: &ChassisState) -> String {
    engine
        .widgets()
        .get_as::<CustomPaint<String>>(state.ids.files.preview)
        .unwrap()
        .data()
        .clone()
}

/// Whether a widget is hidden.
fn hidden(engine: &mut Engine<ChassisState>, id: WidgetId) -> bool {
    engine.widgets().get(id).unwrap().is_hidden()
}

/// Writes a file into a folder.
fn write(dir: &Path, name: &str, contents: &[u8]) -> PathBuf {
    let path = dir.join(name);

    std::fs::write(&path, contents).unwrap();
    path
}

#[test]
fn types_come_from_the_extension() {
    assert_eq!(files::mime_for(Path::new("LICENSE.txt")), "text/plain");
    assert_eq!(files::mime_for(Path::new("rates.CSV")), "text/csv");
    assert_eq!(files::mime_for(Path::new("data.json")), "application/json");
    assert_eq!(files::mime_for(Path::new("LICENSE")), DEFAULT_MIME);
    assert_eq!(files::mime_for(Path::new("archive.xyz")), DEFAULT_MIME);
    assert_eq!(files::export_name("LICENSE", "text/plain"), "LICENSE.txt");
    assert_eq!(files::export_name("BLOB", DEFAULT_MIME), "BLOB");
}

#[test]
fn sizes_are_shown_in_bytes_kilobytes_or_megabytes() {
    assert_eq!(files::size_label(0), "0 bytes");
    assert_eq!(files::size_label(1), "1 byte");
    assert_eq!(files::size_label(1023), "1023 bytes");
    assert_eq!(files::size_label(2048), "2.0 KB");
    assert_eq!(files::size_label(3 * 1024 * 1024 + 512 * 1024), "3.5 MB");
}

#[test]
fn only_text_previews() {
    let text = |mime: &str, data: &[u8]| {
        files::preview_text(&FileResource {
            mime: mime.into(),
            data: data.to_vec(),
        })
    };

    assert_eq!(text("text/plain", b"Hello").as_deref(), Some("Hello"));
    assert_eq!(text("application/json", b"{}").as_deref(), Some("{}"));
    assert_eq!(text(DEFAULT_MIME, b"README").as_deref(), Some("README"));
    assert_eq!(text("audio/wav", b"RIFF"), None);
    assert_eq!(text("text/plain", &[0xFF, 0xFE]), None);
    assert_eq!(text(DEFAULT_MIME, b"a\0b"), None);

    let long = "x".repeat(files::PREVIEW_CHARS + 10);

    assert_eq!(
        text("text/plain", long.as_bytes()).map(|t| t.len()),
        Some(files::PREVIEW_CHARS)
    );
}

#[test]
fn import_names_the_file_and_gives_it_a_type() {
    let dir = TempDir::new().unwrap();
    let mut file = sample_file();
    let path = write(dir.path(), "license.txt", b"Other");

    assert_eq!(files::import(&mut file, &path).unwrap(), "LICENSE_2");
    assert_eq!(
        file.resources
            .files
            .by_name("LICENSE_2")
            .unwrap()
            .value
            .mime,
        "text/plain"
    );
    assert!(files::import(&mut file, &dir.path().join("missing.txt")).is_err());
    assert!(files::import(&mut file, dir.path()).is_err(), "a folder");
}

#[test]
fn rows_show_the_name_id_type_and_size() {
    let file = sample_file();
    let rows = files::rows(&file);

    assert_eq!(
        rows[1],
        FileRow {
            id: 2,
            name: "SOUND".into(),
            mime: "audio/wav".into(),
            size: 4
        }
    );
    assert_eq!(rows[1].cells(), ["SOUND", "2", "audio/wav", "4 bytes"]);
}

#[test]
fn replace_keeps_the_name_and_id_and_export_writes_the_bytes() {
    let dir = TempDir::new().unwrap();
    let mut file = sample_file();
    let id = resources::id_of(&file, ResourceKind::Files, "LICENSE").unwrap();

    files::replace(&mut file, "LICENSE", "text/markdown", b"# Terms".to_vec()).unwrap();

    let entry = file.resources.files.get(id).unwrap();

    assert_eq!(entry.name, "LICENSE");
    assert_eq!(entry.value.mime, "text/markdown");
    assert_eq!(entry.value.data, b"# Terms");
    assert!(files::replace(&mut file, "MISSING", "text/plain", Vec::new()).is_err());

    let out = dir.path().join("LICENSE.md");

    files::export(&file, "LICENSE", &out).unwrap();
    assert_eq!(std::fs::read(&out).unwrap(), b"# Terms");
    assert!(files::export(&file, "MISSING", &out).is_err());
    assert!(files::export(&file, "LICENSE", &dir.path().join("no/such/dir/x")).is_err());
}

#[test]
fn files_load_at_run_time_by_id() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("notes");
    let mut project = new_project(&root, &registry()).unwrap();
    let mut file = project.resource_file().unwrap().clone();

    add_samples(&mut file);

    let id = resources::id_of(&file, ResourceKind::Files, "LICENSE").unwrap();

    save_project(&mut project, file, &registry()).unwrap();

    let resources = Resources::load(project.resource_path().unwrap()).unwrap();

    assert_eq!(resources.file(FileId(id)), Some(LICENSE.as_bytes()));
    assert_eq!(resources.find::<FileId>("LICENSE"), Some(FileId(id)));
}

#[test]
fn opening_a_file_shows_its_type_size_and_text() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let ids = state.ids.files;

    assert!(state.files.open);
    assert!(!hidden(&mut engine, ids.root));
    assert!(hidden(&mut engine, state.ids.editor_tabs.tabs));
    assert_eq!(text(&mut engine, ids.mime), "text/plain");
    assert_eq!(
        text(&mut engine, ids.size),
        format!("{} bytes", LICENSE.len())
    );
    assert_eq!(preview(&mut engine, &state), LICENSE);

    table::select(engine.widgets(), ids.table, "SOUND");
    app::refresh(&mut engine, &state);
    settle(&mut engine, &mut state);
    assert_eq!(
        preview(&mut engine, &state),
        "No preview: audio/wav is not text"
    );

    assert!(app::open_resource(
        &mut state,
        &mut engine,
        ResourceKind::Forms,
        "MainWindow"
    ));
    settle(&mut engine, &mut state);
    assert!(hidden(&mut engine, ids.root));
    assert!(!hidden(&mut engine, state.ids.editor_tabs.tabs));
}

#[test]
fn dropping_files_on_the_files_section_imports_them_as_one_undo_step() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let disk = TempDir::new().unwrap();
    let paths = vec![
        write(disk.path(), "rates.csv", b"plan,price\nbasic,5\n"),
        disk.path().join("missing.txt"),
        write(disk.path(), "template.html", b"<p>Hello</p>"),
    ];

    app::open_resource(&mut state, &mut engine, ResourceKind::Forms, "MainWindow");

    let section = state
        .ids
        .project_drawer
        .section(ResourceKind::Files)
        .expander;

    drop_files(&mut engine, &mut state, section, paths);

    assert_eq!(
        resources::names(state.resources.as_ref().unwrap(), ResourceKind::Files),
        ["LICENSE", "SOUND", "RATES", "TEMPLATE"]
    );
    assert_eq!(entry(&state, "RATES").unwrap().1, "text/csv");
    assert!(
        state.message.starts_with("missing.txt:"),
        "{}",
        state.message
    );
    assert!(state.files.open);
    assert_eq!(
        table::selected_name(engine.widgets(), state.ids.files.table).as_deref(),
        Some("TEMPLATE")
    );

    assert!(engine.trigger_action(state.action(Command::Undo).unwrap()));
    settle(&mut engine, &mut state);
    assert_eq!(
        resources::names(state.resources.as_ref().unwrap(), ResourceKind::Files),
        ["LICENSE", "SOUND"]
    );
}

#[test]
fn replacing_from_disk_keeps_the_id_and_export_writes_it_back() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let disk = TempDir::new().unwrap();
    let (id, _, before) = entry(&state, "LICENSE").unwrap();
    let path = write(disk.path(), "terms.md", b"# Terms");

    through_ui(
        &mut engine,
        &mut state,
        Request::Replace("LICENSE".into(), path),
    );
    assert_eq!(
        entry(&state, "LICENSE"),
        Some((id, "text/markdown".into(), b"# Terms".to_vec()))
    );
    assert_eq!(preview(&mut engine, &state), "# Terms");

    let out = disk.path().join("LICENSE.md");

    through_ui(
        &mut engine,
        &mut state,
        Request::Export("LICENSE".into(), out.clone()),
    );
    assert_eq!(std::fs::read(&out).unwrap(), b"# Terms");
    assert_eq!(
        state.message,
        format!("Exported LICENSE to {}", out.display())
    );

    assert!(engine.trigger_action(state.action(Command::Undo).unwrap()));
    settle(&mut engine, &mut state);
    assert_eq!(entry(&state, "LICENSE").unwrap().2, before);
}

#[test]
fn export_opens_a_save_chooser_named_after_the_file() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let ids = state.ids.files;

    click(&mut engine, &mut state, ids.export);

    let chooser = engine.widgets().top_modal().expect("the save chooser");
    let name = engine
        .widgets()
        .get_as::<FileChooser>(chooser)
        .unwrap()
        .typed_parts()
        .name;

    assert_eq!(
        engine.widgets().get_as::<TextField>(name).unwrap().text(),
        "LICENSE.txt"
    );
}

#[test]
fn delete_asks_first() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let delete = state.ids.files.delete;

    click(&mut engine, &mut state, delete);

    let alert = engine.widgets().top_modal().expect("an alert is open");

    assert!(engine.widgets().get_as::<Alert>(alert).is_some());
    assert!(entry(&state, "LICENSE").is_some());
}

#[test]
fn the_buttons_need_a_selection_and_rename_uses_the_prompt() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start(&dir);
    let ids = state.ids.files;

    click(&mut engine, &mut state, ids.rename);
    assert_eq!(
        state.name_request,
        Some(chassis::resource_commands::NameRequest::Rename(
            ResourceKind::Files,
            "LICENSE".into()
        ))
    );

    let (mut engine, mut state) = start(&TempDir::new().unwrap());

    engine
        .widgets()
        .get_as_mut::<pushrod_widgets::table_view::TableView>(ids.table)
        .unwrap()
        .clear_selection();
    state.drawer_selection = None;
    app::refresh(&mut engine, &state);
    settle(&mut engine, &mut state);

    for id in [ids.replace, ids.rename, ids.export, ids.delete] {
        assert!(!engine.widgets().get(id).unwrap().is_enabled());
    }

    assert_eq!(preview(&mut engine, &state), "Select a file to preview it");
}
