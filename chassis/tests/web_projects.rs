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

//! Projects kept in the browser (issue #959), tested on the desktop: temporary folders take the place
//! of the page's kept folder and mailbox, and the requests the page would get are looked at.  Run it
//! with `cargo test -p pushrod-chassis --features web --test web_projects`.

#![cfg(feature = "web")]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::commands::Command;
use chassis::editor_tabs::EditorTab;
use chassis::project::archive::{extract_zip, write_zip};
use chassis::project::browser_storage::BrowserStorage;
use chassis::project::{FolderStorage, MemoryStorage, ProjectStorage, new_project, open_project};
use chassis::settings::Settings;
use chassis::web::projects::{self, KEPT, NOT_KEPT, PageRequest, REMIND_AFTER, TICK};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod_widgets::alert::Alert;
use pushrod_widgets::menu::MenuItem;
use pushrod_widgets::status_bar::StatusBar;
use pushrod_widgets::text::Text;
use tempfile::TempDir;

/// What the browser holds: it outlives a page.
struct Browser {
    dir: TempDir,
}

impl Browser {
    fn new() -> Self {
        Self {
            dir: TempDir::new().unwrap(),
        }
    }

    fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }

    fn mailbox(&self, name: &str) -> PathBuf {
        self.dir.path().join("mailbox").join(name)
    }

    /// Opens the page, as `main` does.
    fn open(&self) -> Page {
        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);
        let storage = BrowserStorage::new(self.home(), self.dir.path().join("mailbox")).unwrap();

        state.settings = Settings::load_from(BrowserStorage::settings_path(&self.home()));
        app::restore_session(&mut state, &mut engine);
        projects::start(&mut state, &mut engine, storage);

        let mut page = Page {
            engine,
            state,
            now: Instant::now(),
        };

        page.tick();
        page
    }

    /// Opens the page with a new project, `hello`.
    fn open_with_project(&self) -> Page {
        let mut page = self.open();
        let project = new_project(self.home().join("hello"), &app::registry()).unwrap();

        app::set_project(&mut page.state, &mut page.engine, project);
        page.tick();
        page
    }

    /// Makes the zip of a project named `name`.
    fn zip(name: &str) -> Vec<u8> {
        let dir = TempDir::new().unwrap();

        new_project(dir.path().join(name), &app::registry()).unwrap();
        write_zip(&FolderStorage::new(dir.path().join(name))).unwrap()
    }
}

/// An open page.
struct Page {
    engine: Engine<ChassisState>,
    state: ChassisState,
    now: Instant,
}

impl Page {
    fn settle(&mut self) {
        let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut backend);
            self.engine.advance(self.now, &mut self.state);
        }
    }

    /// Lets the timer run.
    fn tick(&mut self) {
        self.now += TICK + Duration::from_millis(50);
        self.settle();
    }

    fn run(&mut self, command: Command) {
        assert!(
            self.engine
                .trigger_action(self.state.action(command).unwrap())
        );
        self.settle();
    }

    /// Adds a string to the resource file, as an unsaved edit.
    fn add_string(&mut self, name: &str) {
        let file = self.state.resources.as_mut().unwrap();

        file.resources.strings.add(name, "Hello".into()).unwrap();
        app::set_modified(&mut self.state, &mut self.engine, true);
    }

    fn has_string(&self, name: &str) -> bool {
        let file = self.state.resources.as_ref().unwrap();

        file.resources.strings.iter().any(|s| s.name == name)
    }

    /// Types whole lines above the open form's code, whose first lines are guarded.
    fn type_code(&mut self, text: &str) {
        if self.state.editor.active() != EditorTab::Code {
            self.run(Command::SwitchTab);
        }

        self.engine
            .dispatch(InputEvent::Text(text.into()), &mut self.state);
        self.settle();
    }

    fn code(&self) -> String {
        self.state.code.buffer().unwrap().text.clone()
    }

    /// Returns the open alert's title.
    fn alert(&mut self) -> Option<String> {
        let id = self.engine.widgets().top_modal()?;
        let title = self
            .engine
            .widgets()
            .get_as::<Alert>(id)?
            .typed_parts()
            .title;

        Some(self.engine.widgets().get_as::<Text>(title)?.get_text())
    }

    /// Clicks a button of the open alert.
    fn answer(&mut self, button: usize) {
        let id = self.engine.widgets().top_modal().expect("an alert is open");
        let button = self
            .engine
            .widgets()
            .get_as::<Alert>(id)
            .unwrap()
            .typed_parts()
            .buttons[button];
        let origin = self.engine.widgets().absolute_origin(button);
        let position = point(origin.x + 10, origin.y + 10);

        for event in [
            InputEvent::MouseMove { position },
            InputEvent::MouseDown {
                position,
                button: MouseButton::Left,
                clicks: 1,
            },
            InputEvent::MouseUp {
                position,
                button: MouseButton::Left,
                clicks: 1,
            },
        ] {
            self.engine.dispatch(event, &mut self.state);
        }

        self.settle();
    }

    /// Returns the text of the status bar.
    fn status(&mut self) -> Vec<String> {
        let bar = self.state.ids.status_bar;
        let widgets = self.engine.widgets();
        let fields = widgets.get_as::<StatusBar>(bar).unwrap().fields();

        fields
            .into_iter()
            .filter_map(|id| Some(widgets.get_as::<Text>(id)?.get_text().to_string()))
            .collect()
    }

    fn root(&self) -> PathBuf {
        self.state.project.as_ref().unwrap().root().to_path_buf()
    }
}

/// Reads every file of a project.
fn files(storage: &dyn ProjectStorage) -> Vec<(PathBuf, Vec<u8>)> {
    let paths = storage.files().unwrap();

    paths
        .into_iter()
        .map(|path| (path.clone(), storage.read(&path).unwrap()))
        .collect()
}

#[test]
fn reopening_the_page_brings_back_the_project_with_its_unsaved_edits() {
    let browser = Browser::new();
    let mut page = browser.open_with_project();
    let saved = files(&FolderStorage::new(browser.home().join("hello")));

    page.add_string("GREETING");
    // Save would refuse code that doesn't parse; it is kept all the same.
    page.type_code("fn half typed\n");
    page.tick();
    assert!(page.code().contains("fn half typed"));

    let code = page.code();

    // The tab closes: nothing is asked, and nothing more is written.
    drop(page);

    let mut page = browser.open();

    assert_eq!(page.root(), browser.home().join("hello"));
    assert!(page.state.status.modified);
    assert!(page.has_string("GREETING"));
    assert_eq!(page.state.editor.active(), EditorTab::Code);
    assert_eq!(page.code(), code);

    // The edits are still unsaved: the project's files are as they were.
    page.tick();
    assert_eq!(
        files(&FolderStorage::new(browser.home().join("hello"))),
        saved
    );
}

#[test]
fn a_form_added_but_not_saved_comes_back_open() {
    let browser = Browser::new();
    let mut page = browser.open_with_project();
    let mut file = page.state.resources.clone().unwrap();
    let first = file.forms[0].root;
    let copy = file.objects[first as usize].clone();
    let root = file.add_object(None, copy);

    file.add_form("SecondWindow", root);
    chassis::resource_commands::install(&mut page.state, &mut page.engine, file, None);
    app::open_resource(
        &mut page.state,
        &mut page.engine,
        chassis::project_drawer::ResourceKind::Forms,
        "SecondWindow",
    );
    page.tick();
    drop(page);

    let page = browser.open();

    assert_eq!(page.state.editor.form(), Some("SecondWindow"));
}

#[test]
fn restored_edits_can_be_saved_and_do_not_come_back() {
    let browser = Browser::new();
    let mut page = browser.open_with_project();

    page.add_string("GREETING");
    page.type_code("// Typed\n");
    page.tick();
    drop(page);

    let mut page = browser.open();

    page.run(Command::Save);
    assert!(!page.state.status.modified, "{}", page.state.message);
    page.tick();

    let ids = fs::read_to_string(browser.home().join("hello/src/generated/ids.rs")).unwrap();

    assert!(ids.contains("GREETING"));
    drop(page);

    let page = browser.open();

    assert!(!page.state.status.modified);
    assert!(page.has_string("GREETING"));
    assert!(page.code().contains("// Typed"));
}

#[test]
fn edits_thrown_away_do_not_come_back() {
    let browser = Browser::new();
    let mut page = browser.open_with_project();

    page.add_string("GREETING");
    page.tick();
    fs::write(browser.mailbox("open.zip"), Browser::zip("other")).unwrap();
    page.tick();
    assert!(page.alert().unwrap().starts_with("Save changes to"));
    // Don't Save.
    page.answer(1);
    page.tick();
    assert_eq!(page.root(), browser.home().join("other"));

    let hello = open_project(browser.home().join("hello")).unwrap();

    app::set_project(&mut page.state, &mut page.engine, hello);
    page.tick();
    drop(page);

    let page = browser.open();

    assert_eq!(page.root(), browser.home().join("hello"));
    assert!(!page.has_string("GREETING"));
}

#[test]
fn a_draft_of_a_project_that_is_not_open_is_dropped() {
    let browser = Browser::new();
    let mut page = browser.open_with_project();

    page.add_string("GREETING");
    page.tick();
    drop(page);

    let settings = BrowserStorage::settings_path(&browser.home());

    fs::remove_file(settings).unwrap();
    assert!(browser.open().state.project.is_none());

    let storage = BrowserStorage::new(browser.home(), browser.dir.path().join("mailbox")).unwrap();

    assert_eq!(storage.read_draft(), None);
}

#[test]
fn the_page_is_asked_to_keep_changes_and_only_changes() {
    let browser = Browser::new();
    let mut page = browser.open_with_project();

    page.state.keep.requests.clear();
    page.tick();
    page.tick();
    assert_eq!(page.state.keep.requests, []);

    page.add_string("GREETING");
    page.tick();
    page.tick();
    assert_eq!(page.state.keep.requests, [PageRequest::Keep]);
}

#[test]
fn the_status_bar_says_whether_the_project_is_kept() {
    let browser = Browser::new();
    let mut page = browser.open();

    assert_eq!(page.state.keep.label, "", "no project is open");
    drop(page);
    page = browser.open_with_project();
    fs::write(browser.mailbox("kept"), "ok").unwrap();
    page.tick();
    assert!(page.status().contains(&KEPT.to_string()));

    fs::write(browser.mailbox("kept"), "QuotaExceededError").unwrap();
    page.tick();
    assert!(page.status().contains(&NOT_KEPT.to_string()));
}

#[test]
fn a_project_outside_the_home_folder_is_not_called_kept() {
    let browser = Browser::new();
    let mut page = browser.open();
    let home = browser.home();

    // The file chooser takes a whole path, and one that leaves the home folder by `..`.
    for (root, label) in [
        (browser.dir.path().join("demo"), NOT_KEPT),
        (home.join("../beside"), NOT_KEPT),
        (home.join("hello"), KEPT),
        (home.join("hello/../again"), KEPT),
    ] {
        let project = new_project(&root, &app::registry()).unwrap();

        app::set_project(&mut page.state, &mut page.engine, project);
        page.tick();
        // The settings in the home folder are kept all the same, so the page answers `ok`.
        fs::write(browser.mailbox("kept"), "ok").unwrap();
        page.tick();
        assert_eq!(page.state.keep.label, label, "{}", root.display());
        assert!(page.status().contains(&label.to_string()));
    }
}

#[test]
fn download_saves_and_packs_the_whole_project() {
    let browser = Browser::new();
    let mut page = browser.open_with_project();

    page.add_string("GREETING");
    page.tick();
    assert!(
        page.state
            .settings
            .changed_since_download(&page.root())
            .is_some()
    );
    page.run(Command::DownloadProject);
    assert!(!page.state.status.modified);
    assert!(
        page.state
            .keep
            .requests
            .contains(&PageRequest::Download("hello.zip".into()))
    );

    let unpacked = MemoryStorage::new("hello");

    extract_zip(
        &fs::read(browser.mailbox("download.zip")).unwrap(),
        &unpacked,
    )
    .unwrap();
    assert_eq!(
        files(&unpacked),
        files(&FolderStorage::new(browser.home().join("hello")))
    );
    assert!(unpacked.is_file(Path::new("src/main.rs")));

    // Saving for the download isn't a change that waits for the next one.
    page.tick();
    page.tick();
    assert_eq!(
        page.state.settings.changed_since_download(&page.root()),
        None
    );
}

#[test]
fn a_project_that_cannot_be_saved_is_not_downloaded() {
    let browser = Browser::new();
    let mut page = browser.open_with_project();

    page.type_code("fn half typed\n");
    page.run(Command::DownloadProject);
    assert_eq!(page.alert().unwrap(), "The project could not be saved");
    assert!(!browser.mailbox("download.zip").exists());
}

#[test]
fn open_asks_the_page_and_a_zip_opens_beside_the_projects_kept() {
    let browser = Browser::new();
    let mut page = browser.open_with_project();

    page.state.keep.requests.clear();
    page.run(Command::Open);
    assert_eq!(page.state.keep.requests, [PageRequest::Choose]);

    fs::write(browser.mailbox("open.zip"), Browser::zip("hello")).unwrap();
    page.tick();
    assert_eq!(page.root(), browser.home().join("hello-2"));
    assert!(!browser.mailbox("open.zip").exists());
    assert!(browser.home().join("hello/Cargo.toml").is_file());
}

#[test]
fn a_zip_that_is_not_a_project_is_refused_and_writes_nothing() {
    let browser = Browser::new();
    let mut page = browser.open_with_project();
    let empty = MemoryStorage::new("notes");

    empty.write(Path::new("notes.txt"), b"Hello").unwrap();

    for zip in [b"not a zip".to_vec(), write_zip(&empty).unwrap()] {
        fs::write(browser.mailbox("open.zip"), zip).unwrap();
        page.tick();
        assert_eq!(page.alert().unwrap(), "The project could not be opened");
        page.answer(0);
        assert_eq!(page.root(), browser.home().join("hello"));
    }

    let storage = BrowserStorage::new(browser.home(), browser.dir.path().join("mailbox")).unwrap();

    assert_eq!(storage.projects(), [browser.home().join("hello")]);
}

#[test]
fn open_recent_lists_the_projects_kept() {
    let browser = Browser::new();

    drop(browser.open());

    // A project the settings don't know, as after they were lost.
    new_project(browser.home().join("found"), &app::registry()).unwrap();

    let mut page = browser.open();
    let first = page.state.recent_items[0];
    let item = page.engine.widgets().get_as::<MenuItem>(first).unwrap();

    assert!(item.get_text().ends_with("found"));
    assert_eq!(
        projects::project_name(Path::new("/home/user/hello")),
        "hello"
    );
}

#[test]
fn the_reminder_comes_after_a_while_without_a_download_and_later_puts_it_off() {
    let browser = Browser::new();
    let mut page = browser.open_with_project();
    let long_ago = SystemTime::now() - REMIND_AFTER;
    let root = page.root();

    // Nothing changed, so there is nothing to download.
    page.tick();
    assert_eq!(page.alert(), None);

    page.state.settings.note_change(
        &root,
        long_ago.duration_since(UNIX_EPOCH).unwrap().as_secs() - 1,
    );
    page.tick();
    assert_eq!(
        page.alert().unwrap(),
        format!("Download {}?", projects::project_name(&root))
    );
    // Later.
    page.answer(1);
    page.tick();
    assert_eq!(page.alert(), None);
    drop(page);

    // Still there the next time; Download Project ends it.
    let mut page = browser.open();

    assert!(page.alert().is_some());
    page.answer(0);
    assert!(browser.mailbox("download.zip").is_file());
    assert_eq!(page.state.settings.changed_since_download(&root), None);
}

#[test]
fn the_reminder_does_not_interrupt_changes() {
    let browser = Browser::new();
    let mut page = browser.open_with_project();
    let root = page.root();

    page.state.settings.note_change(&root, 0);
    page.add_string("GREETING");
    page.tick();
    assert_eq!(page.alert(), None);
}

/// A one-pixel PNG.
const PNG: [u8; 68] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0b, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x60, 0x00, 0x02, 0x00,
    0x00, 0x05, 0x00, 0x01, 0x7a, 0x5e, 0xab, 0x3f, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44,
    0xae, 0x42, 0x60, 0x82,
];

/// Leaves a file in the mailbox, as the page does with a dropped one.
fn drop_file(browser: &Browser, name: &str, bytes: &[u8]) -> PathBuf {
    let path = browser.mailbox("drop").join(name);

    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn dropped_pictures_and_files_are_added_to_the_project() {
    let browser = Browser::new();
    let mut page = browser.open_with_project();
    let picture = drop_file(&browser, "logo.png", &PNG);
    let notes = drop_file(&browser, "notes.txt", b"hello");

    page.tick();

    let file = page.state.resources.as_ref().unwrap();

    assert!(
        file.resources.images.by_name("LOGO").is_some(),
        "{}",
        page.state.message
    );
    assert!(
        file.resources.files.by_name("NOTES").is_some(),
        "{}",
        page.state.message
    );
    assert!(!picture.exists() && !notes.exists());
}

#[cfg(unix)]
#[test]
fn a_refused_file_is_still_reported_when_pictures_are_added_with_it() {
    use std::os::unix::fs::PermissionsExt;

    let browser = Browser::new();
    let mut page = browser.open_with_project();
    drop_file(&browser, "logo.png", &PNG);
    let notes = drop_file(&browser, "notes.txt", b"hello");
    fs::set_permissions(&notes, fs::Permissions::from_mode(0o000)).unwrap();

    page.tick();

    let file = page.state.resources.as_ref().unwrap();

    assert!(file.resources.images.by_name("LOGO").is_some());
    assert!(
        page.state.message.contains("notes.txt"),
        "{}",
        page.state.message
    );
}

#[test]
fn a_file_dropped_without_a_project_says_to_open_one() {
    let browser = Browser::new();
    let mut page = browser.open();
    let notes = drop_file(&browser, "notes.txt", b"hello");

    page.tick();

    assert!(page.state.message.starts_with("Open a project first"));
    assert!(!notes.exists());
}

#[test]
fn a_first_visit_opens_the_sample_project_and_keeps_it() {
    let browser = Browser::new();
    let mut page = browser.open();

    projects::open_sample(&mut page.state, &mut page.engine);
    page.tick();

    assert_eq!(page.root(), browser.home().join(projects::SAMPLE));
    assert!(!page.state.status.modified, "{}", page.state.message);
    assert_eq!(page.state.editor.form(), Some("MainWindow"));
    // The label that says what to do first is on the form, and no button yet.
    let file = page.state.resources.as_ref().unwrap();
    let types: Vec<&str> = file.objects.iter().map(|o| o.type_name.as_str()).collect();

    assert_eq!(types, ["pushrod.panel", "pushrod.text"]);
    assert!(page.state.keep.requests.contains(&PageRequest::Keep));

    // The next visit brings the same project back, and makes no other.
    drop(page);

    let mut page = browser.open();

    projects::open_sample(&mut page.state, &mut page.engine);
    assert_eq!(page.root(), browser.home().join(projects::SAMPLE));
}

#[test]
fn the_sample_never_replaces_or_joins_kept_work() {
    let browser = Browser::new();
    let mut page = browser.open_with_project();
    let kept = files(&FolderStorage::new(browser.home().join("hello")));

    projects::open_sample(&mut page.state, &mut page.engine);
    assert_eq!(
        files(&FolderStorage::new(browser.home().join("hello"))),
        kept
    );

    // Kept, though none is open: no sample either.
    new_project(browser.home().join("other"), &app::registry()).unwrap();
    fs::remove_dir_all(browser.home().join("hello")).unwrap();
    fs::remove_dir_all(browser.home().join(".config")).unwrap();
    drop(page);

    let mut page = browser.open();

    projects::open_sample(&mut page.state, &mut page.engine);
    assert!(page.state.project.is_none());
    assert!(!browser.home().join("hello").exists());
}

#[test]
fn a_sample_that_cannot_be_made_is_explained() {
    let browser = Browser::new();
    let mut page = browser.open();

    // A file sits where the sample's folder would go.
    fs::write(browser.home().join(projects::SAMPLE), "").unwrap();
    projects::open_sample(&mut page.state, &mut page.engine);

    assert!(page.state.project.is_none());
    assert!(
        page.state
            .message
            .starts_with("The sample project could not be made"),
        "{}",
        page.state.message
    );
}
