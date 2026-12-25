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

//! Tests for the project's file chooser setting (issue #489): reading and writing it in
//! `Cargo.toml`, the code generated for it, and the Project Settings dialog, with a Flatpak's
//! filesystem access (issue #490).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::cli;
use chassis::commands::{Command, CommandContext, MENUS, MenuEntry};
use chassis::package::flatpak::NO_FILES_WARNING;
use chassis::project::io::manifest_text;
use chassis::project::settings::FilesystemAccess;
use chassis::project::{Package, Project, Template, new_project_from, open_project};
use chassis::project_settings::ACCESS_HELP;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::file_dialog::FileChooserStyle;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_widgets::radio_button::RadioButton;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use tempfile::TempDir;

/// The call the generated code makes when the project chooses the system's dialogs.
const CALL: &str = "engine.set_file_chooser_style(FileChooserStyle::NativeWhereAvailable);";

/// Creates a project from a template in a new folder named `demo`.
fn project(template: Template) -> (TempDir, Project) {
    let dir = TempDir::new().unwrap();
    let project = new_project_from(dir.path().join("demo"), &app::registry(), template).unwrap();

    (dir, project)
}

/// Returns every file under a folder of the project, by its path.
fn files(root: &Path, folder: &str) -> BTreeMap<PathBuf, String> {
    let mut found = BTreeMap::new();
    let mut folders = vec![root.join(folder)];

    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();

            if path.is_dir() {
                folders.push(path);
            } else {
                found.insert(path.clone(), fs::read_to_string(path).unwrap());
            }
        }
    }

    found
}

/// Returns the code the developer owns: `src/main.rs` and the handler files.
fn user_code(root: &Path) -> (String, BTreeMap<PathBuf, String>) {
    (
        fs::read_to_string(root.join("src/main.rs")).unwrap(),
        files(root, "src/forms"),
    )
}

/// Checks that every wiring file makes the call, or that none does.
fn assert_wiring(root: &Path, native: bool) {
    let wiring: Vec<_> = files(root, "src/generated")
        .into_iter()
        .filter(|(path, _)| path.to_string_lossy().ends_with("_wiring.rs"))
        .collect();

    assert!(!wiring.is_empty());

    for (path, text) in wiring {
        assert_eq!(text.contains(CALL), native, "{}:\n{text}", path.display());
        assert_eq!(
            text.contains("use pushrod::file_dialog::FileChooserStyle;"),
            native,
            "{}:\n{text}",
            path.display()
        );
    }
}

#[test]
fn the_manifest_says_which_file_chooser_is_chosen() {
    let without = manifest_text("demo");
    let style = |text: &str| Package::parse(text).map(|package| package.file_chooser);

    assert_eq!(style(&without).unwrap(), FileChooserStyle::Pushrod);
    assert_eq!(
        style(&format!("{without}file_chooser = \"pushrod\"\n")).unwrap(),
        FileChooserStyle::Pushrod
    );
    assert_eq!(
        style(&format!("{without}file_chooser = \"native\"\n")).unwrap(),
        FileChooserStyle::NativeWhereAvailable
    );

    for wrong in ["\"gtk\"", "true"] {
        let error = style(&format!("{without}file_chooser = {wrong}\n")).unwrap_err();

        assert!(
            error.to_string().contains("file_chooser must be"),
            "{error}"
        );
    }
}

#[test]
fn every_template_starts_with_pushrods_chooser() {
    for template in Template::ALL {
        let (_dir, project) = project(template);

        assert_eq!(project.package().file_chooser, FileChooserStyle::Pushrod);
        assert_wiring(project.root(), false);
    }
}

#[test]
fn the_choice_is_saved_and_changes_nothing_else_in_the_manifest() {
    let (_dir, mut project) = project(Template::Empty);
    let manifest = project.root().join("Cargo.toml");
    let before = fs::read_to_string(&manifest).unwrap();

    project
        .set_file_chooser(FileChooserStyle::NativeWhereAvailable)
        .unwrap();

    assert_eq!(
        fs::read_to_string(&manifest).unwrap(),
        format!("{before}file_chooser = \"native\"\n")
    );
    assert_eq!(
        open_project(project.root()).unwrap().package().file_chooser,
        FileChooserStyle::NativeWhereAvailable
    );

    project.set_file_chooser(FileChooserStyle::Pushrod).unwrap();

    assert_eq!(fs::read_to_string(&manifest).unwrap(), before);
    assert_eq!(project.package().file_chooser, FileChooserStyle::Pushrod);
}

#[test]
fn the_choice_adds_missing_chassis_settings() {
    for manifest in [
        "[package]\nname = \"demo\"\n",
        "package = { name = \"demo\" }\n",
    ] {
        let (_dir, mut project) = project(Template::Empty);

        fs::write(project.root().join("Cargo.toml"), manifest).unwrap();
        project
            .set_file_chooser(FileChooserStyle::NativeWhereAvailable)
            .unwrap();

        let text = fs::read_to_string(project.root().join("Cargo.toml")).unwrap();

        assert_eq!(
            Package::parse(&text).unwrap().file_chooser,
            FileChooserStyle::NativeWhereAvailable,
            "{text}"
        );
    }
}

#[test]
fn generating_writes_the_call_and_never_touches_user_code() {
    for template in Template::ALL {
        let (_dir, mut project) = project(template);
        let code = user_code(project.root());

        project
            .set_file_chooser(FileChooserStyle::NativeWhereAvailable)
            .unwrap();
        cli::generate(&project, &app::registry()).unwrap();

        assert_wiring(project.root(), true);
        assert_eq!(user_code(project.root()), code, "{template:?}");

        project.set_file_chooser(FileChooserStyle::Pushrod).unwrap();
        cli::generate(&project, &app::registry()).unwrap();

        assert_wiring(project.root(), false);
        assert_eq!(user_code(project.root()), code, "{template:?}");
    }
}

/// The Chassis window with a project open.
struct Window {
    engine: Engine<ChassisState>,
    state: ChassisState,
    root: PathBuf,
    _dir: TempDir,
}

impl Window {
    /// Opens a new, empty project.
    fn open() -> Self {
        Self::open_from(Template::Empty)
    }

    /// Opens a new project made from a template.
    fn open_from(template: Template) -> Self {
        let (dir, project) = project(template);
        let root = project.root().to_path_buf();
        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        app::set_project(&mut state, &mut engine, project);

        let mut window = Self {
            engine,
            state,
            root,
            _dir: dir,
        };

        window.settle();
        window
    }

    /// Draws and runs a few frames.
    fn settle(&mut self) {
        let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut backend);
            self.engine.advance(Instant::now(), &mut self.state);
        }
    }

    /// Chooses **Project ▸ Project Settings…**.
    fn open_settings(&mut self) {
        let action = self.state.action(Command::ProjectSettings).unwrap();

        assert!(self.engine.trigger_action(action));
        self.settle();
    }

    /// Clicks in the middle of a widget.
    fn click(&mut self, id: WidgetId) {
        let origin = self.engine.widgets().absolute_origin(id);
        let extent = self.engine.widgets().get(id).unwrap().get_size();
        let position = point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        );
        let (button, clicks) = (MouseButton::Left, 1);

        for event in [
            InputEvent::MouseDown {
                position,
                button,
                clicks,
            },
            InputEvent::MouseUp {
                position,
                button,
                clicks,
            },
        ] {
            self.engine.dispatch(event, &mut self.state);
        }

        self.settle();
    }

    /// Presses and releases a key.
    fn press(&mut self, key: Key) {
        let modifiers = Modifiers::empty();

        self.engine.dispatch(
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat: false,
            },
            &mut self.state,
        );
        self.engine
            .dispatch(InputEvent::KeyUp { key, modifiers }, &mut self.state);
        self.settle();
    }

    /// Returns whether a radio button is checked.
    fn checked(&mut self, id: WidgetId) -> bool {
        self.engine
            .widgets()
            .get_as::<RadioButton>(id)
            .unwrap()
            .is_checked()
    }

    /// Returns the project's `Cargo.toml`.
    fn manifest(&self) -> String {
        fs::read_to_string(self.root.join("Cargo.toml")).unwrap()
    }
}

#[test]
fn the_command_needs_an_idle_project() {
    let (title, entries) = MENUS
        .iter()
        .find(|(_, entries)| entries.contains(&MenuEntry::Item(Command::ProjectSettings)))
        .unwrap();
    let open = CommandContext {
        project_open: true,
        ..CommandContext::default()
    };

    assert_eq!(*title, "Project", "{entries:?}");
    assert!(Command::ProjectSettings.applies(&open));
    assert!(!Command::ProjectSettings.applies(&CommandContext {
        running: true,
        ..open
    }));
    assert!(!Command::ProjectSettings.applies(&CommandContext::default()));
}

#[test]
fn the_dialog_saves_the_choice_and_regenerates_the_code() {
    let mut window = Window::open();
    let ids = window.state.ids.project_settings;
    let code = user_code(&window.root);

    window.open_settings();
    assert_eq!(window.engine.widgets().top_modal(), Some(ids.root));
    assert!(window.checked(ids.pushrod));
    assert!(!window.checked(ids.native));

    window.click(ids.native);
    assert!(!window.checked(ids.pushrod));
    window.click(ids.ok);

    assert_eq!(window.engine.widgets().top_modal(), None);
    assert!(window.manifest().contains("file_chooser = \"native\""));
    assert_wiring(&window.root, true);
    assert_eq!(user_code(&window.root), code);
    assert_eq!(
        window.state.message,
        "File chooser saved, and the code regenerated"
    );
    // The designer's own choosers stay Pushrod's.
    assert_eq!(
        window.engine.file_chooser_style(),
        FileChooserStyle::Pushrod
    );

    // The dialog shows the saved choice, and it can be changed back.
    window.open_settings();
    assert!(window.checked(ids.native));
    window.click(ids.pushrod);
    window.press(Key::Return);

    assert!(!window.manifest().contains("file_chooser"));
    assert_wiring(&window.root, false);
    assert_eq!(user_code(&window.root), code);
}

#[test]
fn the_dialog_reads_handler_files_edited_outside_chassis() {
    let mut window = Window::open_from(Template::Dialog);
    let ids = window.state.ids.project_settings;
    let handlers = window.root.join("src/forms/main_window.rs");
    let wiring = window.root.join("src/generated/main_window_wiring.rs");
    let name = "on_open_dialog_button_clicked";

    assert!(fs::read_to_string(&wiring).unwrap().contains(name));

    // Another editor renames the handler while the project is open.
    let edited = fs::read_to_string(&handlers)
        .unwrap()
        .replace(name, "no_longer_a_handler");

    fs::write(&handlers, &edited).unwrap();

    window.open_settings();
    window.click(ids.native);
    window.click(ids.ok);

    let text = fs::read_to_string(&wiring).unwrap();

    assert!(text.contains(CALL), "{text}");
    assert!(!text.contains(name), "{text}");
    assert_eq!(fs::read_to_string(&handlers).unwrap(), edited);
}

#[test]
fn cancel_and_an_unchanged_choice_write_nothing() {
    let mut window = Window::open();
    let ids = window.state.ids.project_settings;
    let manifest = window.manifest();
    let generated = files(&window.root, "src/generated");

    window.open_settings();
    window.click(ids.native);
    window.press(Key::Escape);

    assert_eq!(window.engine.widgets().top_modal(), None);
    assert_eq!(window.manifest(), manifest);

    window.open_settings();
    assert!(window.checked(ids.pushrod), "Cancel kept the old choice");
    window.click(ids.ok);

    assert_eq!(window.manifest(), manifest);
    assert_eq!(files(&window.root, "src/generated"), generated);
    assert!(window.state.project.is_some());
}

/// Replaces a field's text by typing over it.
fn type_over(window: &mut Window, field: WidgetId, text: &str) {
    window.click(field);
    window
        .engine
        .widgets()
        .get_as_mut::<TextField>(field)
        .unwrap()
        .set_text("");

    for c in text.chars() {
        window
            .engine
            .dispatch(InputEvent::Text(c.to_string()), &mut window.state);
    }

    window.settle();
}

/// Returns the text of a field.
fn field(window: &mut Window, id: WidgetId) -> String {
    window
        .engine
        .widgets()
        .get_as::<TextField>(id)
        .unwrap()
        .text()
}

/// Returns the dialog's message about the filesystem access.
fn access_message(window: &mut Window) -> String {
    let id = window.state.ids.project_settings.message;

    window
        .engine
        .widgets()
        .get_as::<Text>(id)
        .unwrap()
        .get_text()
}

/// Returns whether a widget is enabled.
fn enabled(window: &mut Window, id: WidgetId) -> bool {
    window.engine.widgets().get(id).unwrap().is_enabled()
}

#[test]
fn a_broad_filesystem_access_needs_a_reason() {
    let mut window = Window::open();
    let ids = window.state.ids.project_settings;
    let [home, host, folders, _] = ids.access;

    window.open_settings();
    assert!(window.checked(home));
    assert_eq!(
        field(&mut window, ids.reason),
        FilesystemAccess::Home.default_reason()
    );
    assert_eq!(access_message(&mut window), ACCESS_HELP);
    assert!(!enabled(&mut window, ids.folders));

    // The standard reason is not one for the whole system.
    window.click(host);
    assert_eq!(field(&mut window, ids.reason), "");
    assert!(!enabled(&mut window, ids.ok));
    assert!(access_message(&mut window).starts_with("Say why"));

    window.click(folders);
    assert!(enabled(&mut window, ids.folders));
    assert!(access_message(&mut window).starts_with("Name the folders"));
    type_over(&mut window, ids.folders, "xdg-documents, xdg-pictures");
    type_over(&mut window, ids.reason, "Puts photos in reports");
    assert!(enabled(&mut window, ids.ok));
    window.click(ids.ok);

    assert_eq!(window.state.message, "Filesystem access saved");
    assert!(window.manifest().contains(
        "filesystem = [\"xdg-documents\", \"xdg-pictures\"]\nreason = \"Puts photos in reports\"\n"
    ));
    assert!(!window.manifest().contains("file_chooser"));

    // The dialog shows the saved choice.
    window.open_settings();
    assert!(window.checked(folders));
    assert_eq!(
        field(&mut window, ids.folders),
        "xdg-documents, xdg-pictures"
    );
    assert_eq!(field(&mut window, ids.reason), "Puts photos in reports");
}

#[test]
fn the_dialog_shows_settings_edited_outside_chassis() {
    let mut window = Window::open();
    let ids = window.state.ids.project_settings;
    let [home, host, ..] = ids.access;
    let path = window.root.join("Cargo.toml");
    let before = window.manifest();

    fs::write(
        &path,
        format!(
            "{before}file_chooser = \"native\"\n\n[package.metadata.chassis.flatpak]\n\
             filesystem = \"host\"\nreason = \"Edits system files\"\n"
        ),
    )
    .unwrap();

    window.open_settings();
    assert!(window.checked(ids.native));
    assert!(window.checked(host));
    assert_eq!(field(&mut window, ids.reason), "Edits system files");

    // Going back to what the project had when it was opened is a change, and is saved.
    window.click(home);
    type_over(
        &mut window,
        ids.reason,
        FilesystemAccess::Home.default_reason(),
    );
    window.click(ids.ok);
    assert_eq!(window.state.message, "Filesystem access saved");
    assert!(!window.manifest().contains("filesystem"));

    // A file that is not TOML is reported, and the dialog stays closed.
    fs::write(&path, "[package\n").unwrap();
    window.open_settings();
    assert_eq!(window.engine.widgets().top_modal(), None);
    assert!(
        window.state.message.contains("settings can't be shown"),
        "{}",
        window.state.message
    );
}

#[test]
fn choosing_no_files_warns_when_the_project_opens_or_saves_some() {
    let mut window = Window::open();
    let ids = window.state.ids.project_settings;
    let none = ids.access[3];

    window.open_settings();
    window.click(none);
    assert_eq!(access_message(&mut window), ACCESS_HELP);
    window.press(Key::Escape);

    fs::write(
        window.root.join("src/files.rs"),
        "fn save(ui: &mut Ui<AppState>) { ui.file_chooser(Save, \".\", \"*\", |_, _, _| {}); }\n",
    )
    .unwrap();

    window.open_settings();
    assert_eq!(access_message(&mut window), ACCESS_HELP);
    window.click(none);
    assert_eq!(access_message(&mut window), NO_FILES_WARNING);

    // It is a warning: the choice can be saved.
    window.click(ids.ok);
    assert!(window.manifest().contains("filesystem = \"none\""));
}

/// Builds a project of each template that chooses the system's dialogs, with this workspace's
/// Pushrod in place of the published release, and runs its wiring to see the style chosen.
/// Slow: run it with `cargo test -p pushrod-chassis --test project_settings -- --ignored`.
#[test]
#[ignore = "builds whole crates; run by hand with --ignored"]
fn a_project_with_the_native_chooser_builds_and_chooses_it() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let workspace = workspace.canonicalize().unwrap();

    for template in Template::ALL {
        let (_dir, mut project) = project(template);

        project
            .set_file_chooser(FileChooserStyle::NativeWhereAvailable)
            .unwrap();
        cli::generate(&project, &app::registry()).unwrap();

        let root = project.root();
        let mut manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();

        manifest.push_str("\n[patch.crates-io]\n");

        for (name, path) in [
            ("pushrod", "."),
            ("pushrod-widgets", "pushrod-widgets"),
            ("pushrod-sdl2", "pushrod-sdl2"),
            ("pushrod-sdl3", "pushrod-sdl3"),
        ] {
            manifest.push_str(&format!(
                "{name} = {{ path = {:?} }}\n",
                workspace.join(path)
            ));
        }

        manifest.push_str("\n[workspace]\n");
        fs::write(root.join("Cargo.toml"), manifest).unwrap();

        let mut main = fs::read_to_string(root.join("src/main.rs")).unwrap();

        main.push_str(
            "\n#[test]\nfn the_wiring_chooses_the_chooser() {\n    \
             let mut engine: pushrod::engine::Engine<AppState> =\n        \
             pushrod::engine::Engine::new(pushrod::geometry::size(640, 480), 30);\n    \
             pushrod_widgets::register(engine.widget_registry());\n    \
             let file = pushrod::form::FormFile::from_bytes(include_bytes!(\"../demo.prsc\"))\n        \
             .unwrap();\n    \
             let form = engine.load_form(&file, \"MainWindow\").unwrap();\n    \
             generated::main_window_wiring::wire(&mut engine, &form);\n    \
             assert_eq!(\n        engine.file_chooser_style(),\n        \
             pushrod::file_dialog::FileChooserStyle::NativeWhereAvailable\n    );\n}\n",
        );
        fs::write(root.join("src/main.rs"), main).unwrap();

        let output = std::process::Command::new(env!("CARGO"))
            .args(["test", "--message-format", "short"])
            .current_dir(root)
            .env(
                "CARGO_TARGET_DIR",
                workspace.join("target/chassis-new-project"),
            )
            .output()
            .unwrap();

        assert!(
            output.status.success(),
            "{template:?} fails:\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
