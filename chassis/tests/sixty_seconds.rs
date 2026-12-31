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

//! The 60-second test: the Visual Basic loop, from a new project to a running click.
//!
//! The loop is written down in `pushrod-docs/docs/chassis/sixty-seconds.md`:
//!
//! 1. **Create** a new project.
//! 2. **Place** a label and a button by dragging them from the palette.
//! 3. **Handler**: double-click the button and type one line that sets the label's text.
//! 4. **Build**: press F5; Chassis saves, generates the wiring, and builds.
//! 5. **Run**: the application starts, the button is clicked, and the label says `Hello`.
//!
//! Everything before the build is driven through the window, headless, with real input events
//! and the command catalog.  The test records the time of each stage and reports them (and, in
//! CI, adds them to the job summary).
//!
//! The *user's steps* (create, place, handler, and the F5 press) must take under
//! [`USER_BUDGET`].  A person's time is the sum of what the window needed to answer, which is
//! measured, and what a person needs to do each action, which is modelled by [`Effort`]
//! (a headless test types instantly).  The *build* is reported separately, because the first
//! build compiles Pushrod and may take minutes; CI caches it.
//!
//! The application that runs is the one Chassis generated, with one change: a headless `main`
//! replaces the call that opens the SDL window (CI has no display), clicks the button with the
//! same input events a mouse produces, and prints the label.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::build::Phase;
use chassis::commands::Command;
use chassis::editor_tabs::EditorTab;
use chassis::output_panel::LOG_LINES;
use chassis::project::{new_project, open_project};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod_extra_widgets::log_view::LogView;
use pushrod_extra_widgets::tool_palette::ToolPalette;
use tempfile::TempDir;

/// The longest the user's steps may take, in seconds, with no terminal.
const USER_BUDGET: f64 = 60.0;

/// The longest a build may take before the test gives up.  A first build compiles Pushrod.
const PATIENCE: Duration = Duration::from_secs(1800);

/// The Label's index in the palette's Basic section.
const LABEL: usize = 0;

/// The Button's index in the palette's Basic section.
const BUTTON: usize = 2;

/// The one line the user types in the button's handler.  A new project's `AppState` is empty, so
/// the harness `main` below gives it the label's widget (friction F1 in the docs page), and
/// `set_text` takes a `String`, so `"Hello".into()` (friction F2).
const HANDLER_LINE: &str = "if let Some(l) = state.label.and_then(|i| \
     ui.widgets().get_as_mut::<pushrod_widgets::text::Text>(i)) { l.set_text(\"Hello\".into()); }";

/// What the label must say once the button has been clicked.
const GREETING: &str = "Hello";

/// What a person needs to do each action, in seconds.  A headless test performs them instantly,
/// so the test adds these so the total is a person's time, not the machine's.  They are
/// deliberately generous.
struct Effort;

impl Effort {
    /// Choosing File → New, typing a project name, and confirming.
    const NEW_PROJECT: f64 = 8.0;
    /// Dragging a widget from the palette to the form.
    const DRAG: f64 = 3.0;
    /// Double-clicking a widget.
    const DOUBLE_CLICK: f64 = 1.0;
    /// Typing one character.
    const KEY: f64 = 0.2;
    /// Pressing F5.
    const F5: f64 = 1.0;
}

/// The time of each stage, and the seconds a person needs for it.
#[derive(Debug, Default)]
struct Timings {
    /// Each stage: its name, whether it counts as a user step, the measured seconds, and the
    /// modelled effort in seconds.
    stages: Vec<(&'static str, bool, f64, f64)>,
}

impl Timings {
    /// Records a stage.
    ///
    /// # Arguments
    ///
    /// * `name` - The stage's name.
    /// * `user` - Whether the stage is one of the user's steps (false for build and run).
    /// * `started` - When the stage began.
    /// * `effort` - The modelled seconds a person needs.
    fn record(&mut self, name: &'static str, user: bool, started: Instant, effort: f64) {
        self.stages
            .push((name, user, started.elapsed().as_secs_f64(), effort));
    }

    /// Returns the seconds the user's steps take: what the window needed plus what a person needs.
    fn user_seconds(&self) -> f64 {
        self.stages
            .iter()
            .filter(|stage| stage.1)
            .map(|stage| stage.2 + stage.3)
            .sum()
    }

    /// Returns the report as a Markdown table.
    fn report(&self) -> String {
        let mut text = String::from(
            "### The 60-second test\n\n\
             | Stage | Counts toward the 60 seconds | Window (s) | Person (s) |\n\
             |---|---|---|---|\n",
        );

        for (name, user, measured, effort) in &self.stages {
            let counts = if *user { "yes" } else { "no, reported apart" };

            let _ = writeln!(text, "| {name} | {counts} | {measured:.2} | {effort:.2} |");
        }

        let _ = writeln!(
            text,
            "\nThe user's steps: **{:.1} s** of {USER_BUDGET:.0} s.",
            self.user_seconds()
        );
        text
    }
}

/// The window, with the project open.
struct Window {
    /// The engine.
    engine: Engine<ChassisState>,
    /// The application state.
    state: ChassisState,
    /// The project's folder.
    root: PathBuf,
    /// Keeps the project's folder.
    _dir: TempDir,
}

impl Window {
    /// Creates the project `hello`, as File → New does, and opens it in the window.  Its
    /// `Cargo.toml` is the one Chassis wrote, with the Pushrod dependencies pointed at this
    /// workspace, so the build needs no network, and with its build output kept in the
    /// workspace's `target` folder, which CI caches.
    fn create() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("hello");

        new_project(&root, &app::registry()).unwrap();
        point_at_workspace(&root);

        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        state.build.cargo = env!("CARGO").into();
        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());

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

    /// Dispatches an input event and settles.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.state);
        self.settle();
    }

    /// Moves the pointer.
    fn motion(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
    }

    /// Drags the palette's Basic entry to a point on the form and drops it there.
    fn drag_from_palette(&mut self, entry: usize, x: i32, y: i32) {
        let root = self.state.designer.form().unwrap().root();
        let origin = self.engine.widgets().absolute_origin(root);
        let to = point(origin.x + x, origin.y + y);
        let tools = self.state.widget_palette.sections[0].tools;
        let rect = self
            .engine
            .widgets()
            .get_as::<ToolPalette>(tools)
            .unwrap()
            .item_rect(entry)
            .unwrap();
        let at = self.engine.widgets().absolute_origin(tools);
        let from = point(
            at.x + rect.x + rect.w as i32 / 2,
            at.y + rect.y + rect.h as i32 / 2,
        );

        self.motion(from);
        self.send(InputEvent::MouseDown {
            position: from,
            button: MouseButton::Left,
            clicks: 1,
        });

        for step in 1..=4 {
            self.motion(point(
                from.x + (to.x - from.x) * step / 4,
                from.y + (to.y - from.y) * step / 4,
            ));
        }

        self.send(InputEvent::MouseUp {
            position: to,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Returns the middle of a named widget of the form, in window coordinates.
    fn middle(&mut self, name: &str) -> Point {
        let object = self.state.resources.as_ref().unwrap().id_of(name).unwrap();
        let id = self.state.designer.form().unwrap().id(object).unwrap();
        let origin = self.engine.widgets().absolute_origin(id);
        let extent = self.engine.widgets().get(id).unwrap().get_size();

        point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        )
    }

    /// Double-clicks a point.
    fn double_click(&mut self, position: Point) {
        let button = MouseButton::Left;

        for clicks in [1, 2] {
            self.engine.dispatch(
                InputEvent::MouseDown {
                    position,
                    button,
                    clicks,
                },
                &mut self.state,
            );
            self.engine.dispatch(
                InputEvent::MouseUp {
                    position,
                    button,
                    clicks,
                },
                &mut self.state,
            );
        }

        self.settle();
    }

    /// Presses and releases F5.
    fn press_f5(&mut self) {
        let key = Key::F(5);
        let modifiers = Modifiers::empty();

        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
        self.send(InputEvent::KeyUp { key, modifiers });
    }

    /// Runs frames until a condition holds, failing with the output panel's lines if it takes
    /// longer than [`PATIENCE`].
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

    /// Returns the output panel's lines.
    fn log(&mut self) -> Vec<String> {
        let log = self
            .engine
            .widgets()
            .get_as::<LogView>(self.state.ids.output.log)
            .unwrap();
        let first = log.first_number();

        (first..first + log.len().min(LOG_LINES) as u64)
            .filter_map(|n| log.get_line(n))
            .map(|(text, _)| text.to_string())
            .collect()
    }
}

/// Points a new project's Pushrod dependencies at this workspace, keeps its build output in
/// the workspace's `target` folder (so CI's cache holds Pushrod's compiled code), and has Cargo
/// use the workspace's lock file and no network.  Only `pushrod` and `pushrod-widgets` are
/// needed: the headless `main` does not open an SDL window, so the backend dependencies go and
/// the `sdl2` and `sdl3` features that choose one stay, empty.
fn point_at_workspace(root: &Path) {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let slash = |path: &Path| path.display().to_string().replace('\\', "/");
    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let mut text = String::new();

    for line in manifest.lines() {
        // Without `devtools`, F5 doesn't ask for the agent's crates: the build is offline, and a
        // plain `cargo test --workspace` has not downloaded them.
        if line.starts_with("pushrod-sdl2")
            || line.starts_with("pushrod-sdl3")
            || line.starts_with("devtools =")
        {
            continue;
        }

        if line.starts_with("sdl2 =") || line.starts_with("sdl3 =") {
            let feature = &line[..4];

            let _ = writeln!(text, "{feature} = []");
        } else if line.starts_with("pushrod-widgets") {
            let path = slash(&workspace.join("pushrod-widgets"));

            let _ = writeln!(text, "pushrod-widgets = {{ path = \"{path}\" }}");
        } else if line.starts_with("pushrod =") {
            let _ = writeln!(text, "pushrod = {{ path = \"{}\" }}", slash(workspace));
        } else {
            let _ = writeln!(text, "{line}");
        }
    }

    text.push_str("\n[workspace]\n");
    fs::write(root.join("Cargo.toml"), text).unwrap();

    let lock = workspace.join("Cargo.lock");

    if lock.exists() {
        fs::copy(lock, root.join("Cargo.lock")).unwrap();
    }

    fs::create_dir_all(root.join(".cargo")).unwrap();
    fs::write(
        root.join(".cargo/config.toml"),
        format!(
            "[build]\ntarget-dir = \"{}\"\n\n[net]\noffline = true\n",
            slash(&workspace.join("target/sixty-seconds"))
        ),
    )
    .unwrap();
}

/// Returns the `src/main.rs` the build uses: what Chassis generated, except that the
/// application's state holds the label, and, instead of opening an SDL window, it clicks the
/// button with the input events a mouse produces and prints what the label says.
fn headless_main() -> String {
    r#"//! `hello`, run without a display: it clicks the button and prints the label.

#[allow(unused_variables)]
mod forms;
#[allow(dead_code)]
mod generated;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::FormFile;
use pushrod::geometry::size;
use pushrod::input::{InputEvent, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_widgets::text::Text;

/// The application's state, passed to every handler.
#[derive(Debug, Default)]
pub struct AppState {
    /// The label the button's handler changes.
    pub label: Option<WidgetId>,
}

/// The resource file, built into the program.
const RESOURCES: &[u8] = include_bytes!("../hello.prsc");

/// Draws frames so the layout settles.
fn settle(engine: &mut Engine<AppState>, window: pushrod::geometry::Size) {
    let mut backend = HeadlessBackend::new(window);

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
    }
}

/// Loads the form, clicks `Button1`, and prints the text of `Label1`.
fn main() {
    let file = FormFile::from_bytes(RESOURCES).expect("hello.prsc");
    let window = size(640, 480);
    let mut engine: Engine<AppState> = Engine::new(window, 30);

    pushrod_widgets::register(engine.widget_registry());

    let form = engine.load_form(&file, "MainWindow").expect("MainWindow");

    generated::main_window_wiring::wire(&mut engine, &form);

    let mut state = AppState::default();
    let label = form.widget(generated::ids::main_window::LABEL1).expect("Label1");
    let button = form.widget(generated::ids::main_window::BUTTON1).expect("Button1");

    state.label = Some(label);
    engine.run_idle(&mut state);
    settle(&mut engine, window);

    let origin = engine.widgets().absolute_origin(button);
    let extent = engine.widgets().get(button).unwrap().get_size();
    let position = pushrod::geometry::point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    );

    for event in [
        InputEvent::MouseMove { position },
        InputEvent::MouseDown { position, button: MouseButton::Left, clicks: 1 },
        InputEvent::MouseUp { position, button: MouseButton::Left, clicks: 1 },
    ] {
        engine.dispatch(event, &mut state);
    }

    settle(&mut engine, window);
    println!("label: {}", engine.widgets().get_as::<Text>(label).unwrap().get_text());
}
"#
    .to_string()
}

#[test]
fn a_new_project_to_a_running_click_in_under_sixty_seconds() {
    let mut timings = Timings::default();

    // 1. Create: File → New.
    let started = Instant::now();
    let mut window = Window::create();

    timings.record("create", true, started, Effort::NEW_PROJECT);
    assert!(window.state.designer.form().is_some(), "the form opens");

    // 2. Place: drag a label and a button from the palette.
    let started = Instant::now();

    window.drag_from_palette(LABEL, 40, 40);
    window.drag_from_palette(BUTTON, 40, 100);
    timings.record("place", true, started, 2.0 * Effort::DRAG);

    let file = window.state.resources.as_ref().unwrap();

    assert!(file.id_of("Label1").is_some(), "the label is placed");
    assert!(file.id_of("Button1").is_some(), "the button is placed");

    // 3. Handler: double-click the button and type the line.
    let started = Instant::now();
    let at = window.middle("Button1");

    window.double_click(at);
    assert_eq!(window.state.editor.active(), EditorTab::Code);
    window.send(InputEvent::Text(HANDLER_LINE.to_string()));
    timings.record(
        "handler",
        true,
        started,
        Effort::DOUBLE_CLICK + Effort::KEY * HANDLER_LINE.len() as f64,
    );

    // The generated application: its state holds the label, and it clicks instead of opening a
    // window.  Chassis saves and writes the wiring when F5 is pressed.
    fs::write(window.root.join("src/main.rs"), headless_main()).unwrap();

    // 4. Build: F5.  The user's part is the key press; the build is reported apart.
    let started = Instant::now();

    window.press_f5();
    timings.record("F5", true, started, Effort::F5);

    let started = Instant::now();

    assert_eq!(window.state.last_command, Some(Command::Run));
    window.wait("the build to end", |w| {
        w.state.build.phase != Phase::Building
    });
    timings.record("build", false, started, 0.0);

    // 5. Run: the application starts, clicks the button, and prints the label.
    let started = Instant::now();

    window.wait("the application to exit", |w| {
        w.state.build.phase == Phase::Idle
    });
    timings.record("run", false, started, 0.0);

    let log = window.log();

    assert!(
        log.iter()
            .any(|line| line.contains(&format!("label: {GREETING}"))),
        "the click changed the label: {log:?}"
    );

    let report = timings.report();

    println!("{report}");

    if let Some(summary) = std::env::var_os("GITHUB_STEP_SUMMARY") {
        use std::io::Write;

        if let Ok(mut file) = fs::OpenOptions::new().append(true).open(summary) {
            let _ = writeln!(file, "{report}");
        }
    }

    assert!(
        timings.user_seconds() < USER_BUDGET,
        "the user's steps take {:.1} s, over {USER_BUDGET} s:\n{report}",
        timings.user_seconds()
    );
}

#[test]
fn the_typed_line_is_short_enough_for_the_budget() {
    // The model: a person types at five keys a second.  The line must leave room for the rest.
    let typing = Effort::KEY * HANDLER_LINE.len() as f64;
    let others = Effort::NEW_PROJECT + 2.0 * Effort::DRAG + Effort::DOUBLE_CLICK + Effort::F5;

    assert!(
        typing + others < USER_BUDGET,
        "typing the line ({typing:.1} s) and the rest ({others:.1} s) do not fit"
    );
}
