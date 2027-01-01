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

//! Tests for the IDE's debug configurations (issue #815): the run settings in `Cargo.toml`,
//! VS Code's `launch.json`, the IntelliJ IDEs' shared run configuration, the workspace's
//! debugging settings, and the Debug Settings dialog.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::commands::{Command, CommandContext, MENUS, MenuEntry};
use chassis::debug::ide_config::{
    self, LAUNCH_JSON, MARKER, Outcome, Target, launch_entry, merge_launch_json, run_configuration,
    run_configuration_path, unignore,
};
use chassis::debug::{DebugSettings, Debugger, Ide, detect_in};
use chassis::debug_settings::{IGNORED_MESSAGE, parse_run};
use chassis::live::hot_reload::{HotReloadSettings, Trigger};
use chassis::project::io::manifest_text;
use chassis::project::run::{RunSettings, join_words, split_words};
use chassis::project::{Package, Project, Template, new_project_from, vcs};
use chassis::settings::Settings;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use serde_json::{Value, json};
use tempfile::TempDir;

/// Creates an empty project in a new folder named `demo`.
fn project() -> (TempDir, Project) {
    let dir = TempDir::new().unwrap();
    let project =
        new_project_from(dir.path().join("demo"), &app::registry(), Template::Empty).unwrap();

    (dir, project)
}

/// Returns a target named `demo` with some run settings.
fn target() -> Target {
    Target {
        package: "demo".into(),
        binary: "demo".into(),
        run: RunSettings {
            arguments: vec!["--verbose".into(), "My File.txt".into()],
            environment: vec![("RUST_LOG".into(), "debug".into())],
            working_directory: Some("assets".into()),
        },
        devtools: false,
    }
}

/// Reads a JSON file.
fn json_file(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// Returns the configurations of a `launch.json`.
fn configurations(path: &Path) -> Vec<Value> {
    json_file(path)["configurations"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn the_run_settings_are_read_from_the_manifest() {
    let without = manifest_text("demo");
    let run = |text: &str| Package::parse(text).map(|package| package.run);

    assert_eq!(run(&without).unwrap(), RunSettings::default());
    assert_eq!(
        run(&format!(
            "{without}\n[package.metadata.chassis.run]\nargs = [\"-v\", \"a b\"]\n\
             env = {{ RUST_LOG = \"debug\", COLOR = \"1\" }}\nworking_directory = \"assets\"\n"
        ))
        .unwrap(),
        RunSettings {
            arguments: vec!["-v".into(), "a b".into()],
            environment: vec![
                ("RUST_LOG".into(), "debug".into()),
                ("COLOR".into(), "1".into())
            ],
            working_directory: Some("assets".into()),
        }
    );

    for wrong in [
        "args = \"-v\"",
        "args = [1]",
        "env = [\"A=1\"]",
        "env = { A = 1 }",
        "working_directory = 3",
    ] {
        let error = run(&format!(
            "{without}\n[package.metadata.chassis.run]\n{wrong}\n"
        ))
        .unwrap_err();

        assert!(
            error.to_string().contains("[package.metadata.chassis.run]"),
            "{wrong}: {error}"
        );
    }
}

#[test]
fn the_run_settings_are_saved_and_change_nothing_else_in_the_manifest() {
    let (_dir, mut project) = project();
    let path = project.root().join("Cargo.toml");
    let before = fs::read_to_string(&path).unwrap();

    project.set_run_settings(target().run).unwrap();

    let after = fs::read_to_string(&path).unwrap();

    assert!(after.starts_with(before.trim_end()), "{after}");
    assert!(after.contains("[package.metadata.chassis.run]"), "{after}");
    assert_eq!(Package::parse(&after).unwrap().run, target().run);
    assert_eq!(project.package().run, target().run);

    // Empty settings leave no table behind.
    project.set_run_settings(RunSettings::default()).unwrap();

    let cleared = fs::read_to_string(&path).unwrap();

    // The manifest's comment on the `devtools` feature speaks of running, so name the table.
    assert!(!cleared.contains("chassis.run"), "{cleared}");
    assert_eq!(cleared, before, "the manifest is as it was");
    assert_eq!(
        Package::parse(&cleared).unwrap().run,
        RunSettings::default()
    );
}

#[test]
fn run_settings_outside_the_project_are_refused() {
    let (_dir, mut project) = project();

    for directory in ["../elsewhere", "/tmp", "a/../../b"] {
        let error = project
            .set_run_settings(RunSettings {
                working_directory: Some(directory.into()),
                ..RunSettings::default()
            })
            .unwrap_err();

        assert!(error.to_string().contains("inside the project"), "{error}");
    }

    assert!(
        project
            .set_run_settings(RunSettings {
                environment: vec![("A=B".into(), "1".into())],
                ..RunSettings::default()
            })
            .is_err()
    );
    assert_eq!(project.package().run, RunSettings::default());
}

#[test]
fn words_split_and_join_as_a_shell_would() {
    assert_eq!(
        split_words(r#"--name "My File.txt" -v 'it''s' a\ b "q\"uote""#).unwrap(),
        vec!["--name", "My File.txt", "-v", "its", "a b", "q\"uote"]
    );
    assert_eq!(split_words("   ").unwrap(), Vec::<String>::new());
    assert_eq!(split_words("\"\"").unwrap(), vec![""]);
    assert!(split_words("\"open").is_err());
    assert!(split_words("'open").is_err());

    let words = ["plain", "two words", "", "back\\slash", "\"quoted\""];

    assert_eq!(split_words(&join_words(&words)).unwrap(), words);
    assert_eq!(join_words(&["-v", "a b"]), "-v \"a b\"");
}

#[test]
fn the_dialog_reads_the_environment_as_name_value_words() {
    let run = parse_run("-v", "RUST_LOG=debug MSG=\"a b\" EMPTY=", " assets/ ").unwrap();

    assert_eq!(
        run.environment,
        vec![
            ("RUST_LOG".to_string(), "debug".to_string()),
            ("MSG".to_string(), "a b".to_string()),
            ("EMPTY".to_string(), String::new()),
        ]
    );
    assert_eq!(run.working_directory.as_deref(), Some("assets"));
    assert!(
        parse_run("", "RUST_LOG", "")
            .unwrap_err()
            .contains("needs a value")
    );
    assert!(
        parse_run("\"", "", "")
            .unwrap_err()
            .starts_with("Arguments")
    );
    assert!(parse_run("", "", "..").is_err());
}

#[test]
fn the_target_is_the_first_binary_or_the_package() {
    let text = manifest_text("demo");

    assert_eq!(Target::from_manifest(&text).unwrap().binary, "demo");
    assert_eq!(
        Target::from_manifest(&format!(
            "{text}\n[[bin]]\nname = \"tool\"\npath = \"src/main.rs\"\n"
        ))
        .unwrap()
        .binary,
        "tool"
    );
    assert_eq!(target().name(), "Chassis: demo");
}

#[test]
fn the_codelldb_entry_builds_with_cargo_and_starts_the_binary() {
    let entry = launch_entry(&target(), Debugger::CodeLldb);

    assert_eq!(
        entry,
        json!({
            "type": "lldb",
            "request": "launch",
            "name": "Chassis: demo",
            "cargo": {
                "args": ["build", "--bin=demo", "--package=demo"],
                "filter": { "name": "demo", "kind": "bin" },
            },
            "args": ["--verbose", "My File.txt"],
            "cwd": "${workspaceFolder}/assets",
            "env": { "RUST_LOG": "debug" },
            "chassisGenerated": true,
        })
    );
}

#[test]
fn the_lldb_dap_entry_runs_the_built_program() {
    let entry = launch_entry(&target(), Debugger::LldbDap);

    assert_eq!(entry["type"], "lldb-dap");
    assert_eq!(entry["program"], "${workspaceFolder}/target/debug/demo");
    assert_eq!(entry["preLaunchTask"], "rust: cargo build");
    assert_eq!(entry["env"], json!(["RUST_LOG=debug"]));
    assert_eq!(entry["args"], json!(["--verbose", "My File.txt"]));
    assert_eq!(entry[MARKER], true);
}

#[test]
fn a_new_launch_json_holds_chassiss_entry() {
    let entry = launch_entry(&target(), Debugger::CodeLldb);
    let text = merge_launch_json(None, entry.clone()).unwrap().unwrap();
    let root: Value = serde_json::from_str(&text).unwrap();

    assert_eq!(root["version"], "0.2.0");
    assert_eq!(root["configurations"], json!([entry]));

    // Writing it again changes nothing.
    assert_eq!(merge_launch_json(Some(&text), entry).unwrap(), None);
}

#[test]
fn entries_written_by_hand_are_never_changed() {
    let existing = r#"{
        // Use IntelliSense to learn about possible attributes.
        "version": "0.2.0",
        "configurations": [
            { "type": "lldb", "request": "launch", "name": "Mine", "program": "a // b", },
            /* An old one of Chassis's. */
            { "type": "lldb", "name": "Chassis: old", "chassisGenerated": true },
            { "type": "lldb", "request": "attach", "name": "Attach", "pid": "${command:pickProcess}" },
        ],
        "compounds": [],
    }"#;
    let entry = launch_entry(&target(), Debugger::CodeLldb);
    let text = merge_launch_json(Some(existing), entry.clone())
        .unwrap()
        .unwrap();
    let root: Value = serde_json::from_str(&text).unwrap();

    assert_eq!(
        root["configurations"],
        json!([
            { "type": "lldb", "request": "launch", "name": "Mine", "program": "a // b" },
            entry,
            { "type": "lldb", "request": "attach", "name": "Attach", "pid": "${command:pickProcess}" },
        ])
    );
    assert_eq!(root["compounds"], json!([]));
}

#[test]
fn an_unreadable_launch_json_is_left_alone() {
    let entry = launch_entry(&target(), Debugger::CodeLldb);

    for text in ["{ not json", "[]", "{ \"configurations\": 3 }"] {
        assert!(
            merge_launch_json(Some(text), entry.clone()).is_err(),
            "{text}"
        );
    }
}

#[test]
fn the_run_configuration_is_a_cargo_command() {
    let xml = run_configuration(&target());

    assert_eq!(
        run_configuration_path(&target()),
        PathBuf::from(".idea/runConfigurations/Chassis__demo.xml")
    );
    assert!(xml.starts_with("<component name=\"ProjectRunConfigurationManager\">"));
    assert!(xml.contains(
        "<configuration default=\"false\" name=\"Chassis: demo\" \
         type=\"CargoCommandRunConfiguration\" factoryName=\"Cargo Command\">"
    ));
    assert!(
        xml.contains(
            "<option name=\"command\" value=\"run --package demo --bin demo -- --verbose \
             &quot;My File.txt&quot;\" />"
        ),
        "{xml}"
    );
    assert!(
        xml.contains("<option name=\"workingDirectory\" value=\"file://$PROJECT_DIR$/assets\" />")
    );
    assert!(xml.contains("<env name=\"RUST_LOG\" value=\"debug\" />"));

    let plain = run_configuration(&Target {
        run: RunSettings::default(),
        ..target()
    });

    assert!(
        plain.contains("value=\"run --package demo --bin demo\""),
        "{plain}"
    );
    assert!(plain.contains("value=\"file://$PROJECT_DIR$\""));
    assert!(plain.contains("<envs />"));
}

#[test]
fn a_new_project_gets_both_configurations_written_once() {
    let (_dir, mut project) = project();
    let root = project.root().to_path_buf();
    let settings = DebugSettings::default();
    let report = ide_config::write(&project, &settings, &[]).unwrap();
    let xml = root.join(".idea/runConfigurations/Chassis__demo.xml");

    assert_eq!(report.vscode, Outcome::Written);
    assert_eq!(report.intellij, Outcome::Written);
    assert_eq!(
        report.describe().unwrap(),
        "Debug configurations updated for VS Code and RustRover"
    );

    let entries = configurations(&root.join(LAUNCH_JSON));

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["name"], "Chassis: demo");
    assert_eq!(entries[0]["type"], "lldb");
    assert!(fs::read_to_string(&xml).unwrap().contains("--bin demo"));

    // Nothing changed, so nothing is written.
    let report = ide_config::write(&project, &settings, &[]).unwrap();

    assert_eq!(report.vscode, Outcome::Unchanged);
    assert_eq!(report.intellij, Outcome::Unchanged);
    assert_eq!(report.describe(), None);

    // New arguments update both files.
    project.set_run_settings(target().run).unwrap();

    let report = ide_config::write(&project, &settings, &[]).unwrap();

    assert_eq!(report.vscode, Outcome::Written);
    assert_eq!(report.intellij, Outcome::Written);
    assert_eq!(
        configurations(&root.join(LAUNCH_JSON))[0]["args"],
        json!(["--verbose", "My File.txt"])
    );
    assert!(
        fs::read_to_string(&xml)
            .unwrap()
            .contains("-- --verbose &quot;My File.txt&quot;")
    );
}

#[test]
fn generation_can_be_turned_off_per_ide() {
    let (_dir, project) = project();
    let root = project.root().to_path_buf();
    let report = ide_config::write(
        &project,
        &DebugSettings {
            intellij: false,
            ..DebugSettings::default()
        },
        &[],
    )
    .unwrap();

    assert_eq!(report.intellij, Outcome::Off);
    assert!(root.join(LAUNCH_JSON).is_file());
    assert!(!root.join(".idea").exists());

    let report = ide_config::write(
        &project,
        &DebugSettings {
            vscode: false,
            ..DebugSettings::default()
        },
        &[],
    )
    .unwrap();

    assert_eq!(report.vscode, Outcome::Off);
    assert_eq!(report.intellij, Outcome::Written);
}

#[test]
fn a_run_configuration_written_by_hand_is_left_alone() {
    let (_dir, project) = project();
    let path = project
        .root()
        .join(".idea/runConfigurations/Chassis__demo.xml");
    let mine = "<component name=\"ProjectRunConfigurationManager\">\n  \
                <configuration name=\"Demo with profiling\" type=\"CargoCommandRunConfiguration\" />\n\
                </component>\n";

    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, mine).unwrap();

    let report = ide_config::write(&project, &DebugSettings::default(), &[]).unwrap();

    assert!(matches!(report.intellij, Outcome::Kept(_)), "{report:?}");
    assert!(report.describe().unwrap().contains("left alone"));
    assert_eq!(fs::read_to_string(&path).unwrap(), mine);
}

#[test]
fn chassiss_own_run_configuration_is_kept_current() {
    let (_dir, project) = project();
    let path = project
        .root()
        .join(".idea/runConfigurations/Chassis__demo.xml");
    let edited = run_configuration(&target());

    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, &edited).unwrap();

    let report = ide_config::write(&project, &DebugSettings::default(), &[]).unwrap();

    assert_eq!(report.intellij, Outcome::Written);
    assert!(!fs::read_to_string(&path).unwrap().contains("--verbose"));
}

#[test]
fn unignoring_shares_only_the_run_configurations() {
    assert_eq!(unignore(""), "!/.idea/runConfigurations/\n");
    assert_eq!(
        unignore("target/\n.idea/\n"),
        "target/\n**/.idea/*\n!/.idea/runConfigurations/\n"
    );
    assert_eq!(
        unignore("/.idea\n*.log\n"),
        "/.idea/*\n*.log\n!/.idea/runConfigurations/\n"
    );

    let once = unignore(".idea/\n");

    assert_eq!(unignore(&once), once);
}

#[test]
fn git_is_asked_whether_it_ignores_the_run_configurations() {
    let (_dir, project) = project();
    let root = project.root().to_path_buf();
    let rel = run_configuration_path(&Target::of(&project).unwrap());

    // Outside a repository nothing is ignored.
    assert!(!vcs::is_ignored(&root, &rel));

    git2::Repository::init(&root).unwrap();
    fs::write(root.join(".gitignore"), "/target\n.idea/\n").unwrap();

    assert!(vcs::is_ignored(&root, &rel));

    let report = ide_config::write(&project, &DebugSettings::default(), &[]).unwrap();

    assert!(report.ignored);
    assert!(ide_config::share_with_git(&project).unwrap());
    assert!(!vcs::is_ignored(&root, &rel));
    assert!(vcs::is_ignored(&root, Path::new(".idea/workspace.xml")));
    assert!(
        !ide_config::write(&project, &DebugSettings::default(), &[])
            .unwrap()
            .ignored
    );
}

#[test]
fn the_debugging_settings_are_kept_with_the_workspace() {
    let settings = Settings {
        debugging: DebugSettings {
            preferred: Ide::RustRover,
            vscode: false,
            intellij: true,
            debugger: Debugger::LldbDap,
        },
        ..Settings::default()
    };
    let text = settings.to_json();

    assert!(text.contains("\"preferred_ide\": \"rustrover\""), "{text}");
    assert_eq!(Settings::from_json(&text).unwrap(), settings);

    // The defaults are left out, and a file without them reads as the defaults.
    assert!(!Settings::default().to_json().contains("debugging"));
    assert_eq!(
        Settings::from_json("{\"debugging\": {\"preferred_ide\": \"emacs\"}}")
            .unwrap()
            .debugging,
        DebugSettings::default()
    );
}

#[test]
fn installed_ides_and_debuggers_are_detected() {
    let dir = TempDir::new().unwrap();
    let bin = dir.path().join("bin");
    let extensions = dir.path().join("home/.vscode/extensions");

    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(&extensions).unwrap();

    let path = bin.clone().into_os_string();
    let home = dir.path().join("home");
    let nothing = detect_in(Some(&path), Some(&home));

    assert!(!nothing.vscode && !nothing.rustrover && !nothing.intellij);
    assert_eq!(nothing.describe(), "No IDE detected");
    assert_eq!(nothing.suggestion(), None);

    fs::write(bin.join("code"), "").unwrap();
    fs::write(bin.join("rustrover"), "").unwrap();

    let found = detect_in(Some(&path), Some(&home));

    assert!(found.vscode && found.rustrover && !found.intellij);
    assert_eq!(found.describe(), "Detected: VS Code, RustRover");
    assert!(found.suggestion().unwrap().contains("CodeLLDB"));

    fs::create_dir(extensions.join("vadimcn.vscode-lldb-1.11.0")).unwrap();

    let found = detect_in(Some(&path), Some(&home));

    assert!(found.codelldb);
    assert_eq!(found.suggestion(), None);
}

/// A Chassis window with a new project open.
struct Window {
    engine: Engine<ChassisState>,
    state: ChassisState,
    root: PathBuf,
    _dir: TempDir,
}

impl Window {
    /// Opens a new, empty project.
    fn open() -> Self {
        let (dir, project) = project();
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

    /// Chooses **Run ▸ Debug Settings…**.
    fn open_settings(&mut self) {
        let action = self.state.action(Command::DebugSettings).unwrap();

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

    /// Replaces a field's text by typing over it.
    fn type_over(&mut self, field: WidgetId, text: &str) {
        self.click(field);
        self.engine
            .widgets()
            .get_as_mut::<TextField>(field)
            .unwrap()
            .set_text("");

        for c in text.chars() {
            self.engine
                .dispatch(InputEvent::Text(c.to_string()), &mut self.state);
        }

        self.settle();
    }

    /// Returns the dialog's message.
    fn message(&mut self) -> String {
        let id = self.state.ids.debug_settings.message;

        self.engine.widgets().get_as::<Text>(id).unwrap().get_text()
    }

    /// Returns whether the dialog is open.
    fn is_open(&mut self) -> bool {
        let root = self.state.ids.debug_settings.root;

        self.engine.widgets().top_modal() == Some(root)
    }
}

#[test]
fn the_command_needs_an_idle_project_and_is_in_the_run_menu() {
    let (title, _) = MENUS
        .iter()
        .find(|(_, entries)| entries.contains(&MenuEntry::Item(Command::DebugSettings)))
        .unwrap();
    let open = CommandContext {
        project_open: true,
        ..CommandContext::default()
    };

    assert_eq!(*title, "Run");
    assert_eq!(Command::DebugSettings.label(), "Debug Settings…");
    assert!(Command::DebugSettings.applies(&open));
    assert!(!Command::DebugSettings.applies(&CommandContext {
        running: true,
        ..open
    }));
    assert!(!Command::DebugSettings.applies(&CommandContext::default()));
}

#[test]
fn opening_a_project_writes_its_debug_configurations() {
    let window = Window::open();
    let entries = configurations(&window.root.join(LAUNCH_JSON));

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["name"], "Chassis: demo");
    assert!(
        window
            .root
            .join(".idea/runConfigurations/Chassis__demo.xml")
            .is_file()
    );
}

#[test]
fn changing_the_arguments_in_the_dialog_updates_both_files() {
    let mut window = Window::open();
    let ids = window.state.ids.debug_settings;

    window.open_settings();
    assert!(window.is_open());

    window.type_over(ids.arguments, "--verbose \"My File.txt\"");
    window.type_over(ids.environment, "RUST_LOG=debug");
    window.click(ids.ok);

    assert!(!window.is_open());
    assert_eq!(
        window.state.project.as_ref().unwrap().package().run,
        RunSettings {
            arguments: vec!["--verbose".into(), "My File.txt".into()],
            environment: vec![("RUST_LOG".into(), "debug".into())],
            working_directory: None,
        }
    );

    let manifest = fs::read_to_string(window.root.join("Cargo.toml")).unwrap();

    assert!(
        manifest.contains("[package.metadata.chassis.run]"),
        "{manifest}"
    );

    let entry = &configurations(&window.root.join(LAUNCH_JSON))[0];

    assert_eq!(entry["args"], json!(["--verbose", "My File.txt"]));
    assert_eq!(entry["env"], json!({ "RUST_LOG": "debug" }));

    let xml = fs::read_to_string(
        window
            .root
            .join(".idea/runConfigurations/Chassis__demo.xml"),
    )
    .unwrap();

    assert!(
        xml.contains("-- --verbose &quot;My File.txt&quot;"),
        "{xml}"
    );
    assert!(xml.contains("<env name=\"RUST_LOG\" value=\"debug\" />"));
    assert!(
        window
            .state
            .message
            .contains("Debug configurations updated for VS Code and RustRover"),
        "{}",
        window.state.message
    );
}

#[test]
fn turning_an_ide_off_in_the_dialog_stops_its_file_changing() {
    let mut window = Window::open();
    let ids = window.state.ids.debug_settings;
    let xml = window
        .root
        .join(".idea/runConfigurations/Chassis__demo.xml");
    let before = fs::read_to_string(&xml).unwrap();

    window.open_settings();
    window.click(ids.intellij);
    assert!(
        !window
            .engine
            .widgets()
            .get_as::<CheckBox>(ids.intellij)
            .unwrap()
            .is_checked()
    );
    window.type_over(ids.arguments, "-v");
    window.click(ids.ok);

    assert!(!window.state.settings.debugging.intellij);
    assert_eq!(fs::read_to_string(&xml).unwrap(), before);
    assert_eq!(
        configurations(&window.root.join(LAUNCH_JSON))[0]["args"],
        json!(["-v"])
    );
}

#[test]
fn the_hot_reload_choices_are_saved_with_the_workspace_and_survive_a_restart() {
    let mut window = Window::open();
    let ids = window.state.ids.debug_settings;
    let file = window.root.join("settings.json");

    window.state.settings.path = Some(file.clone());
    window.open_settings();

    let labels: Vec<String> = ids
        .trigger
        .iter()
        .map(|&id| {
            window
                .engine
                .widgets()
                .get_as::<pushrod_widgets::radio_button::RadioButton>(id)
                .unwrap()
                .get_text()
        })
        .collect();

    assert_eq!(labels, ["Off", "On save", "Live"]);

    window.click(ids.trigger[2]);
    window.click(ids.rebuild);
    // Fast restart starts on: the click turns it off.
    window.click(ids.restart);
    window.click(ids.ok);

    let chosen = HotReloadSettings {
        trigger: Trigger::Live,
        rebuild_automatically: true,
        fast_restart: false,
    };

    assert_eq!(window.state.settings.hot_reload, chosen);
    assert_eq!(Settings::load_from(file.clone()).hot_reload, chosen);

    // Live can be turned off again.
    window.open_settings();
    window.click(ids.trigger[0]);
    window.click(ids.ok);
    assert_eq!(Settings::load_from(file).hot_reload.trigger, Trigger::Off);
}

#[test]
fn a_quote_left_open_disables_ok() {
    let mut window = Window::open();
    let ids = window.state.ids.debug_settings;
    let manifest = fs::read_to_string(window.root.join("Cargo.toml")).unwrap();

    window.open_settings();
    window.type_over(ids.arguments, "\"open");

    assert!(
        window.message().contains("not closed"),
        "{}",
        window.message()
    );
    assert!(!window.engine.widgets().get(ids.ok).unwrap().is_enabled());

    window.type_over(ids.arguments, "\"closed\"");

    assert!(window.engine.widgets().get(ids.ok).unwrap().is_enabled());

    let cancel = ids.cancel;

    window.click(cancel);

    assert!(!window.is_open());
    assert_eq!(
        fs::read_to_string(window.root.join("Cargo.toml")).unwrap(),
        manifest
    );
}

#[test]
fn the_dialog_offers_to_share_ignored_run_configurations() {
    let mut window = Window::open();
    let ids = window.state.ids.debug_settings;

    git2::Repository::init(&window.root).unwrap();
    fs::write(window.root.join(".gitignore"), ".idea/\n").unwrap();

    window.open_settings();

    assert_eq!(window.message(), IGNORED_MESSAGE);
    assert!(!window.engine.widgets().get(ids.share).unwrap().is_hidden());

    window.click(ids.share);

    assert!(window.is_open());
    assert!(window.engine.widgets().get(ids.share).unwrap().is_hidden());
    assert_ne!(window.message(), IGNORED_MESSAGE);
    assert_eq!(
        fs::read_to_string(window.root.join(".gitignore")).unwrap(),
        "**/.idea/*\n!/.idea/runConfigurations/\n"
    );
}
