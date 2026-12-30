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

//! Tests for Run and Stop: reading Cargo's messages, and building and launching a small project
//! (with no dependencies, so it builds quickly) from the window, driven headless.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use chassis::app::{self, ChassisState, Command, STATUS_FIELDS, WINDOW_H, WINDOW_W};
use chassis::build::backend::Backend;
use chassis::build::{self, CargoMessage, Outcome, OutputLine, Phase};
use chassis::output_panel::{self, LOG_LINES};
use chassis::project::new_project;
use chassis::project::run::RunSettings;
use chassis::workspace::{EDITOR_MIN_H, OUTPUT, OUTPUT_H};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormValue, ObjectRecord, Property};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod_extra_widgets::log_view::{LogLevel, LogView};
use pushrod_widgets::split_view::SplitView;
use pushrod_widgets::status_bar::StatusBar;
use pushrod_widgets::text::Text;
use tempfile::TempDir;

/// The longest a small build or a stop may take before a test fails.
const PATIENCE: Duration = Duration::from_secs(120);

/// The window with a project open, whose `src/main.rs` the test chooses.
struct Window {
    engine: Engine<ChassisState>,
    state: ChassisState,
    root: PathBuf,
    _dir: TempDir,
}

impl Window {
    /// Opens a project named `hello` that needs no dependencies.
    fn open(main: &str) -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("hello");

        new_project(&root, &app::registry()).unwrap();
        fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"hello\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
             [package.metadata.chassis]\nresources = \"hello.prsc\"\n\n[workspace]\n",
        )
        .unwrap();
        fs::write(root.join("src/main.rs"), main).unwrap();

        Self::with_project(dir, root)
    }

    /// Opens a project named `hello` that can choose its backend, SDL2 to start with.  Its
    /// `sdl2` and `sdl3` features are empty, so it builds quickly with either.
    fn open_choosing(main: &str) -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("hello");

        new_project(&root, &app::registry()).unwrap();
        fs::write(root.join("Cargo.toml"), CHOOSES).unwrap();
        fs::write(root.join("src/main.rs"), main).unwrap();

        Self::with_project(dir, root)
    }

    /// Chooses a backend with its command, as the toolbar's button does.
    fn choose(&mut self, command: Command) {
        let action = self.state.action(command).unwrap();

        assert!(self.engine.trigger_action(action), "{command:?}");
        self.settle();
    }

    /// Returns whether a command's action is checked.
    fn checked(&self, command: Command) -> bool {
        self.engine
            .action(self.state.action(command).unwrap())
            .unwrap()
            .checked
    }

    /// Returns the project's `Cargo.toml`.
    fn manifest(&self) -> String {
        fs::read_to_string(self.root.join("Cargo.toml")).unwrap()
    }

    /// Opens a project named `hello` created inside a Cargo workspace that does not list it.  Its
    /// `Cargo.toml` is the one Chassis wrote, without the dependencies.
    fn open_inside_a_workspace(main: &str) -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("hello");

        fs::write(dir.path().join("Cargo.toml"), "[workspace]\nmembers = []\n").unwrap();
        new_project(&root, &app::registry()).unwrap();

        let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
        let manifest: String = manifest
            .lines()
            // The backends and the features that choose one go with the dependencies.
            .filter(|line| {
                !["pushrod", "sdl2", "sdl3", "default"]
                    .iter()
                    .any(|start| line.starts_with(start))
            })
            .map(|line| format!("{line}\n"))
            .collect();

        fs::write(root.join("Cargo.toml"), manifest).unwrap();
        fs::write(root.join("src/main.rs"), main).unwrap();

        Self::with_project(dir, root)
    }

    /// Opens the window on the project in `root`, a folder in `dir`.
    fn with_project(dir: TempDir, root: PathBuf) -> Self {
        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        state.build.cargo = env!("CARGO").into();

        let project = chassis::project::open_project(&root).unwrap();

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

    /// Runs frames until a condition holds.
    fn wait(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let start = Instant::now();

        while !done(self) {
            assert!(
                start.elapsed() < PATIENCE,
                "timed out waiting for {what}: {:?}",
                self.log()
            );
            std::thread::sleep(Duration::from_millis(10));
            self.settle();
        }
    }

    /// Waits until the run has ended.
    fn wait_idle(&mut self) {
        self.wait("the run to end", |w| w.state.build.phase == Phase::Idle);
    }

    /// Presses and releases a key.
    fn press(&mut self, key: Key, modifiers: Modifiers) {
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

    /// Returns the output panel's lines.
    fn log(&mut self) -> Vec<(String, LogLevel)> {
        let log = self
            .engine
            .widgets()
            .get_as::<LogView>(self.state.ids.output.log)
            .unwrap();
        let first = log.first_number();

        (first..first + log.len() as u64)
            .filter_map(|n| log.get_line(n))
            .map(|(text, level)| (text.to_string(), level))
            .collect()
    }

    /// Returns whether a line of the output panel contains a text.
    fn logged(&mut self, text: &str) -> bool {
        self.log().iter().any(|(line, _)| line.contains(text))
    }

    /// Returns whether the output panel is open.
    fn panel_open(&mut self) -> bool {
        output_panel::visible(self.engine.widgets(), &self.state.ids.workspace)
    }

    /// Returns whether a command is enabled.
    fn enabled(&self, command: Command) -> bool {
        self.engine
            .action(self.state.action(command).unwrap())
            .unwrap()
            .enabled
    }

    /// Returns the status bar's message.
    fn message(&mut self) -> String {
        let field = self
            .engine
            .widgets()
            .get_as::<StatusBar>(self.state.ids.status_bar)
            .unwrap()
            .fields()[STATUS_FIELDS];

        self.engine
            .widgets()
            .get_as::<Text>(field)
            .unwrap()
            .get_text()
    }
}

/// The `Cargo.toml` of a project that can choose its backend, with empty backend features.
const CHOOSES: &str = "[package]\nname = \"hello\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
                       # The backend.\n[features]\ndefault = [\"sdl2\"]\nsdl2 = []\nsdl3 = []\n\n\
                       [package.metadata.chassis]\nresources = \"hello.prsc\"\n\n[workspace]\n";

/// A program that says which backend feature it was built with.
const SAYS_BACKEND: &str = "fn main() {\n    \
                            println!(\"backend {}\", if cfg!(feature = \"sdl3\") { \"sdl3\" } else { \"sdl2\" });\n}\n";

/// A program that runs until it is stopped.
const WAITS: &str = "fn main() {\n    println!(\"ready\");\n    \
                     loop { std::thread::sleep(std::time::Duration::from_millis(50)); }\n}\n";

#[test]
fn f5_builds_and_launches_the_application() {
    let mut window = Window::open(
        "fn main() {\n    println!(\"Hello, Jane Doe\");\n    eprintln!(\"bye\");\n}\n",
    );

    assert!(!window.panel_open(), "the panel starts collapsed");

    window.press(Key::F(5), Modifiers::empty());
    assert_eq!(window.state.last_command, Some(Command::Run));
    assert_eq!(window.state.build.phase, Phase::Building);
    assert!(window.panel_open(), "Run opens the panel");
    assert!(!window.enabled(Command::Run));
    assert!(window.enabled(Command::Stop));
    assert_eq!(window.message(), "Building hello with SDL2…");

    window.wait_idle();

    // Cargo's progress, then the application's output and errors.
    for text in ["Compiling hello", "Running ", "Hello, Jane Doe", "bye"] {
        assert!(window.logged(text), "{text}: {:?}", window.log());
    }

    assert_eq!(window.message(), "hello exited");
    assert!(window.enabled(Command::Run));
    assert!(!window.enabled(Command::Stop));
}

#[test]
fn run_saves_unsaved_changes_first() {
    let mut window = Window::open("fn main() {}\n");
    let file = window.root.join("hello.prsc");
    let before = fs::read(&file).unwrap();

    window
        .state
        .resources
        .as_mut()
        .unwrap()
        .resources
        .strings
        .add("GREETING", "Hello".to_string())
        .unwrap();
    app::set_modified(&mut window.state, &mut window.engine, true);

    window.press(Key::F(5), Modifiers::empty());
    assert!(!window.state.status.modified);
    assert_ne!(fs::read(&file).unwrap(), before);
    window.wait_idle();
}

#[test]
fn run_saves_shipped_sample_rows_that_are_out_of_date() {
    let mut window = Window::open("fn main() {}\n");
    let file = window.root.join("hello.prsc");
    let mut table = ObjectRecord::new("pushrod.table_view");

    table.properties.extend([
        Property::named("sample_data", FormValue::Text("people.csv".into())),
        Property::named("ship_sample_data", FormValue::Bool(true)),
    ]);
    window
        .state
        .resources
        .as_mut()
        .unwrap()
        .add_object(None, table);
    fs::write(window.root.join("people.csv"), "Name\nJane Doe\n").unwrap();

    // Nothing is marked unsaved: the rows alone make Run save.
    assert!(!window.state.status.modified);
    window.press(Key::F(5), Modifiers::empty());
    window.wait_idle();

    let saved = String::from_utf8_lossy(&fs::read(&file).unwrap()).into_owned();

    assert!(saved.contains("Jane Doe"));
}

#[test]
fn a_failed_build_is_reported_in_the_panel_and_the_status_bar() {
    let mut window = Window::open("fn main() {\n    let total: u32 = \"three\";\n}\n");

    window.press(Key::F(5), Modifiers::empty());

    // Collapsing the panel during the build does not hide the failure.
    output_panel::show(
        window.engine.widgets(),
        &window.state.ids.workspace.clone(),
        false,
    );
    assert!(!window.panel_open());

    window.wait_idle();
    assert!(window.panel_open(), "a failure opens the panel");

    let log = window.log();

    assert!(
        log.iter()
            .any(|(line, level)| line.contains("mismatched types") && *level == LogLevel::Error),
        "{log:?}"
    );
    // The rest of the diagnostic carries no mark. The compiler writes the path with the
    // platform's separator.
    let location = format!("{}:2", Path::new("src").join("main.rs").display());

    assert!(
        log.iter()
            .any(|(line, level)| line.contains(&location) && *level == LogLevel::Plain),
        "{log:?}"
    );
    assert!(!window.logged("Running "), "nothing was launched");
    assert!(window.message().starts_with("Build failed"));

    // The error is listed above the lines, with its place.
    let listed = &window.state.build.errors;

    assert_eq!(listed.len(), 1, "{listed:?}");
    assert!(
        listed[0]
            .error
            .file
            .ends_with(Path::new("src").join("main.rs"))
    );
    assert_eq!(listed[0].error.line, 2);
    assert_eq!(listed[0].error.message, "mismatched types");
    assert_eq!(listed[0].form, None);
    assert!(window.enabled(Command::Run));
}

#[test]
fn warnings_are_shown_and_do_not_stop_the_launch() {
    let mut window =
        Window::open("fn main() {\n    let count = 3;\n    println!(\"started\");\n}\n");

    window.press(Key::F(5), Modifiers::empty());
    window.wait_idle();

    assert!(
        window
            .log()
            .iter()
            .any(|(line, level)| line.contains("unused variable") && *level == LogLevel::Warning)
    );
    assert!(window.logged("started"));
}

#[test]
fn an_application_that_fails_is_reported() {
    let mut window = Window::open("fn main() {\n    std::process::exit(3);\n}\n");

    window.press(Key::F(5), Modifiers::empty());
    window.wait_idle();

    assert_eq!(window.message(), "hello exited with code 3");
    assert_eq!(window.log().last().unwrap().1, LogLevel::Error);
}

#[test]
fn shift_f5_stops_the_application() {
    let mut window = Window::open(WAITS);

    window.press(Key::F(5), Modifiers::empty());
    window.wait("the application", |w| w.logged("ready"));
    assert_eq!(window.state.build.phase, Phase::Running);
    assert_eq!(window.message(), "Running hello");

    window.press(Key::F(5), Modifiers::SHIFT);
    assert_eq!(window.state.last_command, Some(Command::Stop));
    window.wait_idle();
    assert_eq!(window.message(), "hello stopped");
}

#[test]
fn a_project_inside_another_workspace_runs_stops_and_reports_errors() {
    let mut window = Window::open_inside_a_workspace(WAITS);

    window.press(Key::F(5), Modifiers::empty());
    window.wait("the application or a failure", |w| {
        w.logged("ready") || w.state.build.phase == Phase::Idle
    });
    assert_eq!(window.message(), "Running hello", "{:?}", window.log());

    window.press(Key::F(5), Modifiers::SHIFT);
    window.wait_idle();
    assert_eq!(window.message(), "hello stopped");

    fs::write(
        window.root.join("src/main.rs"),
        "fn main() {\n    let total: u32 = \"three\";\n}\n",
    )
    .unwrap();
    window.press(Key::F(5), Modifiers::empty());
    window.wait_idle();
    assert!(window.logged("mismatched types"), "{:?}", window.log());
    assert!(!window.logged("Running "), "nothing was launched");
}

#[test]
fn the_panels_stop_button_stops_the_application() {
    let mut window = Window::open(WAITS);
    let stop = window.state.ids.output.stop;

    assert!(!window.engine.widgets().get(stop).unwrap().is_enabled());

    window.press(Key::F(5), Modifiers::empty());
    window.wait("the application", |w| w.logged("ready"));
    assert!(window.engine.widgets().get(stop).unwrap().is_enabled());

    let origin = window.engine.widgets().absolute_origin(stop);
    let extent = window.engine.widgets().get(stop).unwrap().get_size();
    let position = point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    );

    window
        .engine
        .dispatch(InputEvent::MouseMove { position }, &mut window.state);
    window.engine.dispatch(
        InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut window.state,
    );
    window.engine.dispatch(
        InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut window.state,
    );
    window.wait_idle();
    assert_eq!(window.message(), "hello stopped");
}

#[test]
fn closing_chassis_ends_the_application() {
    let mut window = Window::open(WAITS);

    window.press(Key::F(5), Modifiers::empty());
    window.wait("the application", |w| w.logged("ready"));

    // Returns only once the application has ended, so its last event is already waiting.
    window.state.build.shutdown();
    window.settle();
    assert_eq!(window.state.build.phase, Phase::Idle);
}

#[test]
fn a_missing_cargo_is_explained() {
    let mut window = Window::open("fn main() {}\n");

    window.state.build.cargo = "no-such-cargo".into();
    window.press(Key::F(5), Modifiers::empty());
    window.wait_idle();
    assert!(window.message().contains("no-such-cargo was not found"));
    assert!(window.logged("rustup.rs"));
}

#[test]
fn an_application_that_prints_a_lot_keeps_the_newest_lines() {
    let mut window = Window::open(
        "fn main() {\n    for n in 0..50_000 {\n        println!(\"line {n}\");\n    }\n}\n",
    );

    window.press(Key::F(5), Modifiers::empty());
    window.wait_idle();
    assert_eq!(window.log().len(), LOG_LINES);
    assert!(window.logged("line 49999"));
}

#[test]
fn toggle_output_opens_and_collapses_the_panel() {
    let mut window = Window::open("fn main() {}\n");
    let split = window.state.ids.workspace.editor_split;
    let toggle = window.state.action(Command::ToggleOutput).unwrap();
    let sizes = |w: &mut Window| {
        w.engine
            .widgets()
            .get_as::<SplitView>(split)
            .unwrap()
            .sizes()
    };
    let editor_alone = sizes(&mut window)[0];

    assert!(window.engine.trigger_action(toggle));
    window.settle();
    assert!(window.panel_open());
    assert_eq!(sizes(&mut window), [editor_alone - OUTPUT_H, OUTPUT_H]);

    // It collapses even when it is taller than the editor.
    window
        .engine
        .widgets()
        .get_as_mut::<SplitView>(split)
        .unwrap()
        .set_position(0, 0);
    window.settle();
    assert_eq!(sizes(&mut window)[0], EDITOR_MIN_H);
    assert!(sizes(&mut window)[OUTPUT] > EDITOR_MIN_H);

    assert!(window.engine.trigger_action(toggle));
    window.settle();
    assert!(!window.panel_open());
    assert_eq!(sizes(&mut window), [editor_alone, 0]);
}

#[test]
fn run_without_a_project_on_disk_says_so() {
    let mut window = Window::open("fn main() {}\n");

    window.state.project = None;
    window.press(Key::F(5), Modifiers::empty());
    assert_eq!(window.message(), "Run: no project is open");
    assert_eq!(window.state.build.phase, Phase::Idle);
}

#[test]
fn cargo_messages_are_read() {
    let diagnostic = |level: &str| {
        format!(
            r#"{{"reason":"compiler-message","message":{{"level":"{level}","message":"short","rendered":"{level}: long\n --> src/main.rs:2:5\n\n"}}}}"#
        )
    };

    for (level, expected) in [
        ("error", LogLevel::Error),
        ("error: internal compiler error", LogLevel::Error),
        ("warning", LogLevel::Warning),
        ("note", LogLevel::Info),
    ] {
        assert_eq!(
            build::parse_message(&diagnostic(level)),
            CargoMessage::Diagnostic(OutputLine::new(
                format!("{level}: long\n --> src/main.rs:2:5"),
                expected
            ))
        );
    }

    let artifact = |kind: &str, source: &str, executable: &str| {
        format!(
            r#"{{"reason":"compiler-artifact","target":{{"kind":["{kind}"],"src_path":"{source}"}},"executable":{executable}}}"#
        )
    };

    assert_eq!(
        build::parse_message(&artifact("bin", "/p/src/main.rs", r#""/p/target/debug/p""#)),
        CargoMessage::Program {
            path: Path::new("/p/target/debug/p").to_path_buf(),
            is_main: true
        }
    );
    assert_eq!(
        build::parse_message(&artifact("bin", "/p/src/bin/tool.rs", r#""/p/tool""#)),
        CargoMessage::Program {
            path: Path::new("/p/tool").to_path_buf(),
            is_main: false
        }
    );
    assert_eq!(
        build::parse_message(&artifact("lib", "/p/src/lib.rs", "null")),
        CargoMessage::Other
    );
    assert_eq!(
        build::parse_message(r#"{"reason":"build-finished","success":true}"#),
        CargoMessage::Other
    );
    assert_eq!(
        build::parse_message("not JSON"),
        CargoMessage::Text("not JSON".to_string())
    );
}

#[test]
fn cargo_progress_has_levels() {
    assert_eq!(
        build::progress_level("error: could not compile `hello`"),
        LogLevel::Error
    );
    assert_eq!(
        build::progress_level("warning: `hello` generated 1 warning"),
        LogLevel::Warning
    );
    assert_eq!(
        build::progress_level("   Compiling error-codes v0.1.0"),
        LogLevel::Plain
    );
}

#[test]
fn every_outcome_is_described() {
    let cases = [
        (
            Outcome::BuildFailed("why".into()),
            "Build failed: why",
            true,
        ),
        (
            Outcome::LaunchFailed("why".into()),
            "hello could not be started: why",
            true,
        ),
        (Outcome::Exited(Some(0)), "hello exited", false),
        (Outcome::Exited(Some(2)), "hello exited with code 2", true),
        (Outcome::Exited(None), "hello was ended by a signal", true),
        (Outcome::Stopped, "hello stopped", false),
    ];

    for (outcome, text, failed) in cases {
        assert_eq!(
            build::describe(&outcome, "hello"),
            (text.to_string(), failed)
        );
    }
}

#[test]
fn switching_the_backend_changes_the_feature_and_the_next_build_uses_it() {
    let mut window = Window::open_choosing(SAYS_BACKEND);

    assert!(window.checked(Command::BackendSdl2));
    assert!(!window.checked(Command::BackendSdl3));

    window.press(Key::F(5), Modifiers::empty());
    window.wait_idle();
    assert!(window.logged("backend sdl2"), "{:?}", window.log());
    assert!(window.logged(" with SDL2"), "{:?}", window.log());

    window.choose(Command::BackendSdl3);
    assert_eq!(window.state.last_command, Some(Command::BackendSdl3));
    assert!(window.manifest().contains("default = [\"sdl3\"]"));
    // Nothing else in the file changes.
    assert_eq!(
        window.manifest(),
        CHOOSES.replace("default = [\"sdl2\"]", "default = [\"sdl3\"]")
    );
    assert!(window.checked(Command::BackendSdl3));
    assert!(!window.checked(Command::BackendSdl2));
    assert!(window.message().starts_with("Backend: SDL3"));

    window.press(Key::F(5), Modifiers::empty());
    assert_eq!(window.message(), "Building hello with SDL3…");
    window.wait_idle();
    assert!(window.logged("backend sdl3"), "{:?}", window.log());

    let built = window
        .log()
        .into_iter()
        .find(|(line, _)| line.starts_with("Built "))
        .expect("where the program is");

    assert!(built.0.ends_with(" with SDL3"), "{built:?}");

    // The choice is saved with the project: it opens with SDL3 chosen.
    let project = chassis::project::open_project(&window.root).unwrap();

    assert_eq!(project.package().backend, Some(Backend::Sdl3));

    window.choose(Command::BackendSdl2);
    assert_eq!(window.manifest(), CHOOSES);
    assert!(window.checked(Command::BackendSdl2));
}

#[test]
fn sdl3_is_unavailable_with_the_reason_in_a_project_without_the_features() {
    let mut window = Window::open("fn main() {}\n");
    let before = window.manifest();

    assert!(window.checked(Command::BackendSdl2));
    assert!(window.enabled(Command::BackendSdl3));

    window.choose(Command::BackendSdl3);

    assert_eq!(window.manifest(), before, "Cargo.toml is left alone");
    assert!(window.checked(Command::BackendSdl2));
    assert!(!window.checked(Command::BackendSdl3));

    let message = window.message();

    assert!(message.starts_with("SDL3 is unavailable: "), "{message}");
    assert!(message.contains("no sdl2 and sdl3 features"), "{message}");
}

#[test]
fn the_backend_cannot_change_while_running() {
    let mut window = Window::open_choosing(WAITS);

    window.press(Key::F(5), Modifiers::empty());
    assert!(!window.enabled(Command::BackendSdl2));
    assert!(!window.enabled(Command::BackendSdl3));

    window.press(Key::F(5), Modifiers::SHIFT);
    window.wait_idle();
    assert!(window.enabled(Command::BackendSdl3));
}

#[test]
fn run_starts_the_application_with_the_run_settings() {
    let mut window = Window::open(
        "fn main() {\n    \
         let args: Vec<String> = std::env::args().skip(1).collect();\n    \
         println!(\"args {args:?}\");\n    \
         println!(\"env {}\", std::env::var(\"CHASSIS_TEST\").unwrap_or_default());\n    \
         let here = std::env::current_dir().unwrap();\n    \
         println!(\"in {}\", here.file_name().unwrap().to_string_lossy());\n\
         }\n",
    );

    fs::create_dir(window.root.join("assets")).unwrap();
    window
        .state
        .project
        .as_mut()
        .unwrap()
        .set_run_settings(RunSettings {
            arguments: vec!["-v".into(), "My File.txt".into()],
            environment: vec![("CHASSIS_TEST".into(), "on".into())],
            working_directory: Some("assets".into()),
        })
        .unwrap();
    window.press(Key::F(5), Modifiers::empty());
    window.wait_idle();

    for text in ["args [\"-v\", \"My File.txt\"]", "env on", "in assets"] {
        assert!(window.logged(text), "{text}: {:?}", window.log());
    }
}
