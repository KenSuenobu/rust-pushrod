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

//! Tests for the common actions chosen in the inspector's Events tab: the Rust Chassis writes,
//! the generated code it calls, a second form opened and closed with no code typed, and the
//! Action dialog, driven headless.

use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::cli::render;
use chassis::codegen::format_source;
use chassis::commands::Command;
use chassis::editor_tabs::EditorTab;
use chassis::inspector::action_dialog::{A_VALUE, WRITE_IT};
use chassis::inspector::behaviors::{self, CommonAction, EDITED, HandlerCode, Outcome, Value};
use chassis::inspector::events::{self, EventRow};
use chassis::project::io::handler_stub_text;
use chassis::project::{new_project, open_project, save_project};
use chassis::{Project, ProjectError};
use chassis_code_editor::CodeEditor;
use pushrod::action::Action;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::WidgetId;
use pushrod::window::WindowSet;
use pushrod::window::headless::HeadlessWindows;
use pushrod_widgets::choice_button::ChoiceButton;
use pushrod_widgets::list_view::{DEFAULT_ROW_HEIGHT, ListModel, ListView, VecModel};
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use tempfile::TempDir;

/// The generated code of the project, as committed.  `CHASSIS_BLESS=1 cargo test -p
/// pushrod-chassis --test common_actions` rewrites it from the generators.
#[path = "acted/src/generated/mod.rs"]
mod generated;

/// The forms' code as Chassis wrote it, as committed.
// Chassis gives every handler all of its parameters; a handler need not use them all.
#[allow(unused_variables)]
#[path = "acted/src/forms/mod.rs"]
mod forms;

/// The application state the generated code names.
#[derive(Debug, Default)]
pub struct AppState;

/// The main form.
const MAIN: &str = "MainWindow";

/// The second form, which the main form's Open button shows.
const SETTINGS: &str = "Settings";

/// A registry holding the standard widgets.
fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);

    registry
}

/// Adds a named widget to a form.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `parent` - The form's root.
/// * `type_name` - The widget's type.
/// * `y` - Its top edge.
/// * `text` - Its text.
/// * `name` - Its ID symbol.
fn add(file: &mut FormFile, parent: u32, type_name: &str, y: i32, text: &str, name: &str) -> u32 {
    let mut widget = ObjectRecord::new(type_name);

    (widget.x, widget.y) = (20, y);
    (widget.width, widget.height) = (160, 28);
    widget.properties = vec![Property::named("text", FormValue::Text(text.into()))];

    let object = file.add_object(Some(parent), widget);

    file.add_symbol(SymbolKind::Id, object, name);
    object
}

/// Adds a form: a panel of a size.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The form's name.
/// * `width` - Its width.
/// * `height` - Its height.
///
/// # Returns
///
/// The form's root.
fn add_form(file: &mut FormFile, name: &str, width: u32, height: u32) -> u32 {
    let mut panel = ObjectRecord::new("pushrod.panel");

    (panel.width, panel.height) = (width, height);

    let root = file.add_object(None, panel);

    file.add_form(name, root);
    root
}

/// Adds the main form's widgets, one button per common action.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `root` - The main form's root.
fn add_main_widgets(file: &mut FormFile, root: u32) {
    add(file, root, "pushrod.button", 20, "Open", "OpenButton");
    add(file, root, "pushrod.button", 60, "Say", "SayButton");
    add(file, root, "pushrod.button", 100, "Fill", "FillButton");
    add(file, root, "pushrod.button", 140, "Copy", "CopyButton");
    add(file, root, "pushrod.button", 180, "Save", "SaveButton");
    add(file, root, "pushrod.button", 220, "Help", "HelpButton");
    add(file, root, "pushrod.text", 260, "Hello", "NameLabel");
    add(file, root, "pushrod.text_field", 300, "Ada", "NameField");
}

/// The two forms: the main form and the Settings form with OK and Cancel.
fn form_file() -> FormFile {
    let mut file = FormFile::new();
    let main = add_form(&mut file, MAIN, 400, 360);

    add_main_widgets(&mut file, main);

    let settings = add_form(&mut file, SETTINGS, 240, 120);

    add(&mut file, settings, "pushrod.button", 20, "OK", "OkButton");
    add(
        &mut file,
        settings,
        "pushrod.button",
        60,
        "Cancel",
        "CancelButton",
    );
    file
}

/// Writes common actions into a form's starting code.
///
/// # Arguments
///
/// * `form` - The form's name.
/// * `actions` - Each handler and its action.
///
/// # Returns
///
/// The code.
fn code_with(form: &str, actions: &[(&str, CommonAction)]) -> String {
    let module = chassis::project::form_module(form);

    actions
        .iter()
        .fold(handler_stub_text(form), |code, (handler, action)| {
            behaviors::set(&code, &module, handler, &[], action).unwrap()
        })
}

/// The main form's code: one handler per kind of action, as the Events tab writes them.
fn main_code() -> String {
    code_with(
        MAIN,
        &[
            (
                "on_open_button_clicked",
                CommonAction::ShowForm {
                    form: SETTINGS.into(),
                    modal: true,
                },
            ),
            (
                "on_say_button_clicked",
                CommonAction::ShowMessage {
                    text: "Hello, \"world\".".into(),
                },
            ),
            (
                "on_fill_button_clicked",
                CommonAction::SetProperty {
                    widget: "NameLabel".into(),
                    property: "text".into(),
                    value: Value::Text("Filled".into()),
                },
            ),
            (
                "on_copy_button_clicked",
                CommonAction::SetProperty {
                    widget: "NameLabel".into(),
                    property: "text".into(),
                    value: Value::Property {
                        widget: "NameField".into(),
                        property: "text".into(),
                    },
                },
            ),
            (
                "on_save_button_clicked",
                CommonAction::RunAction {
                    action: "save".into(),
                },
            ),
            (
                "on_help_button_clicked",
                CommonAction::OpenUrl {
                    url: "https://example.com/help".into(),
                },
            ),
        ],
    )
}

/// The Settings form's code: OK and Cancel close it.
fn settings_code() -> String {
    code_with(
        SETTINGS,
        &[
            (
                "on_ok_button_clicked",
                CommonAction::CloseForm {
                    outcome: Outcome::Accepted,
                },
            ),
            (
                "on_cancel_button_clicked",
                CommonAction::CloseForm {
                    outcome: Outcome::Canceled,
                },
            ),
        ],
    )
}

/// Creates a project from [`form_file`] whose handler files hold the given code.
///
/// # Arguments
///
/// * `main` - The main form's code.
/// * `settings` - The Settings form's code.
fn project_with(main: &str, settings: &str) -> Result<(TempDir, Project), ProjectError> {
    let dir = TempDir::new().unwrap();
    let manifest = "[package]\nname = \"demo\"\nversion = \"1.0.0\"\nedition = \"2024\"\n";

    fs::write(dir.path().join("Cargo.toml"), manifest).unwrap();
    fs::write(dir.path().join("app.prsc"), form_file().to_bytes().unwrap()).unwrap();
    fs::create_dir_all(dir.path().join("src/forms")).unwrap();
    fs::write(dir.path().join("src/forms/main_window.rs"), main).unwrap();
    fs::write(dir.path().join("src/forms/settings.rs"), settings).unwrap();

    let project = Project::load(dir.path())?;

    Ok((dir, project))
}

#[test]
fn generated_files_match_the_committed_ones() {
    let (_dir, project) = project_with(&main_code(), &settings_code()).unwrap();
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/acted");
    let mut files = render(&project, &registry()).unwrap();

    // As `cargo fmt` leaves them, which Chassis still reads as its own.
    files.push((
        PathBuf::from("src/forms/main_window.rs"),
        format_source(&main_code()).unwrap(),
    ));
    files.push((
        PathBuf::from("src/forms/settings.rs"),
        format_source(&settings_code()).unwrap(),
    ));
    files.push((
        PathBuf::from("src/forms/mod.rs"),
        "//! The handler modules, one per form.\n\npub mod main_window;\npub mod settings;\n"
            .to_string(),
    ));

    let bless = std::env::var_os("CHASSIS_BLESS").is_some();

    if bless {
        fs::create_dir_all(base.join("src/generated")).unwrap();
        fs::create_dir_all(base.join("src/forms")).unwrap();
        fs::write(base.join("app.prsc"), form_file().to_bytes().unwrap()).unwrap();
    }

    assert_eq!(
        fs::read(base.join("app.prsc")).unwrap(),
        form_file().to_bytes().unwrap()
    );

    for (rel, text) in files {
        let path = base.join(&rel);

        if bless {
            fs::write(&path, &text).unwrap();
        }

        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            text,
            "{}",
            rel.display()
        );
    }
}

/// The middle of a widget of [`form_file`], by its object number: where a click lands on it.
fn middle_of(object: u32) -> pushrod::geometry::Point {
    let file = form_file();
    let widget = &file.objects[object as usize];

    point(
        widget.x + widget.width as i32 / 2,
        widget.y + widget.height as i32 / 2,
    )
}

/// The object number of a widget of [`form_file`], by its name.
fn object_of(name: &str) -> u32 {
    form_file()
        .symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.name == name)
        .unwrap()
        .id
}

/// The press and release of a click at a point.
fn click_events(position: pushrod::geometry::Point) -> [InputEvent; 2] {
    let (button, clicks) = (MouseButton::Left, 1);

    [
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
    ]
}

/// Clicks a widget of a window of a window set, and runs a pass.
fn click_in(
    windows: &mut WindowSet<AppState, HeadlessWindows>,
    window: pushrod::window::WindowId,
    name: &str,
) {
    for event in click_events(middle_of(object_of(name))) {
        windows.backend(window).unwrap().push_event(event);
    }

    windows.step();
    windows.step();
}

#[test]
fn a_button_opens_a_second_form_and_another_closes_it_with_no_code_typed() {
    let mut windows = WindowSet::new(HeadlessWindows::new(), AppState);
    let (engine, options) =
        generated::common_actions::window(generated::ids::forms::MAIN_WINDOW).unwrap();
    let main = windows.open_window(engine, options).unwrap();

    windows.step();
    assert_eq!(windows.windows().len(), 1);

    // Open shows Settings as a dialog of the main window.
    click_in(&mut windows, main, "OpenButton");

    let open = windows.windows();

    assert_eq!(open.len(), 2);
    assert_eq!(open[1].title(), SETTINGS);
    assert_eq!(open[1].parent(), Some(main));

    // OK closes it, and reports that it was accepted.
    click_in(&mut windows, open[1].id(), "OkButton");

    assert_eq!(windows.windows().len(), 1);
    assert_eq!(
        generated::common_actions::outcome(generated::ids::forms::SETTINGS),
        Some(generated::common_actions::Outcome::Accepted)
    );

    // Cancel reports that it was canceled.
    click_in(&mut windows, main, "OpenButton");

    let dialog = windows.windows()[1].id();

    click_in(&mut windows, dialog, "CancelButton");
    assert_eq!(windows.windows().len(), 1);
    assert_eq!(
        generated::common_actions::outcome(generated::ids::forms::SETTINGS),
        Some(generated::common_actions::Outcome::Canceled)
    );
}

/// The main form loaded into an engine of its own, with its wiring.
fn main_engine() -> (Engine<AppState>, pushrod::form::FormHandle) {
    let mut engine: Engine<AppState> = Engine::new(size(400, 360), 30);

    pushrod_widgets::register(engine.widget_registry());

    let form = engine.load_form(&form_file(), MAIN).unwrap();

    generated::main_window_wiring::wire(&mut engine, &form);
    (engine, form)
}

/// Clicks a widget of the main form in an engine.
fn click(engine: &mut Engine<AppState>, name: &str) {
    for event in click_events(middle_of(object_of(name))) {
        engine.dispatch(event, &mut AppState);
    }

    engine.advance(Instant::now(), &mut AppState);
}

/// What the main form's label says.
fn label_text(engine: &mut Engine<AppState>, form: &pushrod::form::FormHandle) -> String {
    let label = form.id(object_of("NameLabel")).unwrap();

    engine
        .widgets()
        .get_as::<Text>(label)
        .unwrap()
        .get_text()
        .to_string()
}

#[test]
fn set_a_property_gives_it_a_value_or_another_property_s() {
    let (mut engine, form) = main_engine();

    click(&mut engine, "FillButton");
    assert_eq!(label_text(&mut engine, &form), "Filled");

    click(&mut engine, "CopyButton");
    assert_eq!(label_text(&mut engine, &form), "Ada");
}

#[test]
fn a_message_an_action_and_a_url_need_no_code_either() {
    let (mut engine, _) = main_engine();
    let saves = Rc::new(Cell::new(0));
    let save = engine.add_action(Action::new("Save").named("save"));
    let counted = saves.clone();

    engine.on_action(save, move |_, _| counted.set(counted.get() + 1));

    click(&mut engine, "SayButton");
    assert!(engine.widgets().top_modal().is_some());

    let (mut engine, _) = main_engine();
    let save = engine.add_action(Action::new("Save").named("save"));
    let counted = saves.clone();

    engine.on_action(save, move |_, _| counted.set(counted.get() + 1));
    click(&mut engine, "SaveButton");
    assert_eq!(saves.get(), 1);

    click(&mut engine, "HelpButton");
    assert_eq!(
        engine.widgets().take_open_url().as_deref(),
        Some("https://example.com/help")
    );
}

#[test]
fn the_form_s_code_reads_back_as_chassis_s() {
    let main = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/acted/src/forms/main_window.rs"),
    )
    .unwrap();

    for handler in [
        "on_open_button_clicked",
        "on_copy_button_clicked",
        "on_help_button_clicked",
    ] {
        assert!(matches!(
            behaviors::read(&main, "main_window", handler),
            Some(HandlerCode::Written(_))
        ));
    }
}

#[test]
fn a_project_without_actions_has_no_common_actions_module() {
    let (_dir, project) =
        project_with(&handler_stub_text(MAIN), &handler_stub_text(SETTINGS)).unwrap();
    let files = render(&project, &registry()).unwrap();

    assert!(
        files
            .iter()
            .all(|(path, _)| path != &behaviors::module_path())
    );
    assert!(
        !files
            .iter()
            .any(|(_, text)| text.contains("common_actions"))
    );
}

/// The Chassis window with a project open whose main form has an Open button and a label, and a
/// Settings form.
struct Fixture {
    /// Keeps the project's folder.
    _dir: TempDir,
    /// The project's folder.
    root: PathBuf,
    /// The engine.
    engine: Engine<ChassisState>,
    /// The application state.
    state: ChassisState,
}

impl Fixture {
    /// Opens the project, with the given code for the main form.
    ///
    /// # Arguments
    ///
    /// * `code` - The main form's code; `None` keeps the one the project starts with.
    fn new(code: Option<&str>) -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("sample-app");
        let mut project = new_project(&root, &app::registry()).unwrap();
        let mut file = project.resource_file().unwrap().clone();
        let main = file.forms[0].root;

        add(&mut file, main, "pushrod.button", 20, "Open", "OpenButton");
        add(&mut file, main, "pushrod.text", 60, "Hello", "NameLabel");

        let settings = add_form(&mut file, SETTINGS, 240, 120);

        add(&mut file, settings, "pushrod.button", 20, "OK", "OkButton");
        save_project(&mut project, file, &app::registry()).unwrap();

        if let Some(code) = code {
            fs::write(root.join("src/forms/main_window.rs"), code).unwrap();
        }

        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());

        let mut fixture = Self {
            _dir: dir,
            root,
            engine,
            state,
        };

        fixture.settle();
        fixture
    }

    /// Draws and runs a few frames.
    fn settle(&mut self) {
        let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut backend);
            self.engine.advance(Instant::now(), &mut self.state);
        }
    }

    /// Returns a widget's object number on the open form, by its name.
    fn object(&self, name: &str) -> u32 {
        let file = self.state.resources.as_ref().unwrap();

        file.symbols
            .iter()
            .find(|s| s.kind == SymbolKind::Id && s.name == name)
            .unwrap()
            .id
    }

    /// Selects a widget on the surface, by its name.
    fn select(&mut self, name: &str) {
        let object = self.object(name);
        let id = self.state.designer.form().unwrap().id(object).unwrap();

        self.engine.widgets().set_design_selection(&[id]);
        self.settle();
    }

    /// Clicks a window position.
    fn click_at(&mut self, position: pushrod::geometry::Point) {
        self.engine
            .dispatch(InputEvent::MouseMove { position }, &mut self.state);

        for event in click_events(position) {
            self.engine.dispatch(event, &mut self.state);
        }

        self.settle();
    }

    /// Clicks the middle of a widget.
    fn click(&mut self, id: WidgetId) {
        let origin = self.engine.widgets().absolute_origin(id);
        let extent = self.engine.widgets().get(id).unwrap().get_size();

        self.click_at(point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        ));
    }

    /// The event rows the inspector shows for the selected widget.
    fn rows(&mut self) -> Vec<String> {
        let list = self
            .engine
            .widgets()
            .get_as::<ListView>(self.state.ids.inspector.event_list);
        let model = list.unwrap().model::<VecModel>().unwrap();

        (0..model.len()).map(|i| model.item(i)).collect()
    }

    /// Shows the Events page and clicks the row of an event.
    fn click_event(&mut self, event: &str) {
        let tabs = self.state.ids.inspector.tabs;
        let tab = self
            .engine
            .widgets()
            .get_as::<pushrod_widgets::tab_view::TabView>(tabs)
            .unwrap()
            .tabs()[chassis::inspector::InspectorTab::Events.index()];

        self.click(tab);

        let row = self
            .rows()
            .iter()
            .position(|row| row.contains(&format!("  {event}   ")))
            .unwrap();
        let list = self.state.ids.inspector.event_list;
        let origin = self.engine.widgets().absolute_origin(list);
        let y = row as u32 * DEFAULT_ROW_HEIGHT + DEFAULT_ROW_HEIGHT / 2;

        self.click_at(point(origin.x + 20, origin.y + y as i32));
    }

    /// Chooses an option of one of the dialog's choices, as the user would.
    fn choose(&mut self, choice: WidgetId, option: &str) {
        let button = self
            .engine
            .widgets()
            .get_as_mut::<ChoiceButton>(choice)
            .unwrap();
        let index = button
            .texts()
            .iter()
            .position(|o| o == option)
            .unwrap_or_else(|| panic!("{option} in {:?}", button.texts()));

        button.set_selected(Some(index));
        self.settle();
    }

    /// Types into one of the dialog's fields.
    fn type_in(&mut self, field: WidgetId, text: &str) {
        self.engine
            .widgets()
            .get_as_mut::<TextField>(field)
            .unwrap()
            .set_text("");
        self.click(field);
        self.engine
            .dispatch(InputEvent::Text(text.to_string()), &mut self.state);
        self.settle();

        assert_eq!(
            self.engine
                .widgets()
                .get_as::<TextField>(field)
                .unwrap()
                .text(),
            text
        );
    }

    /// What a line of the dialog says.
    fn text(&mut self, id: WidgetId) -> String {
        self.engine
            .widgets()
            .get_as::<Text>(id)
            .unwrap()
            .get_text()
            .to_string()
    }

    /// Whether the Action dialog is open.
    fn dialog_open(&mut self) -> bool {
        let root = self.state.ids.action_dialog.root;

        self.engine.widgets().top_modal() == Some(root)
    }

    /// Runs a command, as its menu item does.
    fn run(&mut self, command: Command) {
        let action = self.state.action(command).unwrap();

        self.engine.trigger_action(action);
        self.settle();
    }

    /// The main form's code in the editor, with its unsaved edits.
    fn code(&mut self) -> String {
        let id = self.state.ids.code;

        self.engine
            .widgets()
            .get_as::<CodeEditor>(id)
            .unwrap()
            .text()
    }

    /// A file of the project.
    fn read(&self, file: &str) -> Vec<u8> {
        fs::read(self.root.join(file)).unwrap()
    }

    /// Makes the Open button show the Settings form, through the Action dialog.
    fn choose_show_settings(&mut self) {
        let ids = self.state.ids.action_dialog;

        self.select("OpenButton");
        self.click_event("Clicked");
        self.choose(ids.kind, "Show a form");
        self.choose(ids.choices[0], SETTINGS);
        self.click(ids.ok);
    }
}

#[test]
fn a_click_on_an_event_with_no_code_opens_the_action_dialog() {
    let mut f = Fixture::new(None);
    let ids = f.state.ids.action_dialog;

    f.select("OpenButton");
    f.click_event("Clicked");

    assert!(f.dialog_open());
    assert_eq!(
        f.text(ids.title),
        "Clicked of OpenButton: on_open_button_clicked"
    );
    assert_eq!(
        f.engine
            .widgets()
            .get_as::<ChoiceButton>(ids.kind)
            .unwrap()
            .selected_text()
            .as_deref(),
        Some(WRITE_IT)
    );

    f.choose(ids.kind, "Show a form");

    let forms = f
        .engine
        .widgets()
        .get_as::<ChoiceButton>(ids.choices[0])
        .unwrap()
        .texts()
        .to_vec();

    assert_eq!(forms, [SETTINGS]);
    assert_eq!(
        f.text(ids.preview),
        "common_actions::show_form(ui, ids::forms::SETTINGS, true);"
    );
}

#[test]
fn ok_writes_the_handler_and_the_events_tab_shows_the_action_but_not_the_form_file() {
    let mut f = Fixture::new(None);

    f.run(Command::Save);

    let resources = f.state.resources.clone();
    let path = f
        .state
        .project
        .as_ref()
        .unwrap()
        .resource_path()
        .unwrap()
        .to_path_buf();
    let before = f.read(path.to_str().unwrap());
    let steps = f.engine.undo_stack().undo_len();

    f.choose_show_settings();

    assert!(!f.dialog_open());
    assert_eq!(f.engine.undo_stack().undo_len(), steps + 1);
    assert_eq!(f.state.resources, resources);
    assert!(
        f.code()
            .contains("common_actions::show_form(ui, ids::forms::SETTINGS, true);")
    );
    assert!(
        f.rows()
            .iter()
            .any(|row| row.ends_with("on_open_button_clicked   show form Settings, modal"))
    );
    assert_eq!(f.state.editor.active(), EditorTab::Designer);

    f.run(Command::Save);

    // The form file is the same before and after: the action is only in the Rust.
    assert_eq!(f.read(path.to_str().unwrap()), before);
    assert!(
        String::from_utf8(f.read(behaviors::MODULE_FILE))
            .unwrap()
            .contains("pub fn show_form(")
    );
    assert!(
        String::from_utf8(f.read("src/generated/main_window_wiring.rs"))
            .unwrap()
            .contains("super::common_actions::remember(engine, form);")
    );
}

#[test]
fn choosing_another_action_replaces_the_handler_and_undo_brings_it_back() {
    let mut f = Fixture::new(None);
    let ids = f.state.ids.action_dialog;

    f.choose_show_settings();
    f.click_event("Clicked");

    // The dialog shows the action in the code.
    assert!(f.dialog_open());
    assert_eq!(
        f.engine
            .widgets()
            .get_as::<ChoiceButton>(ids.kind)
            .unwrap()
            .selected_text()
            .as_deref(),
        Some("Show a form")
    );

    f.choose(ids.kind, "Set a property");
    f.choose(ids.choices[0], "NameLabel");
    f.choose(ids.choices[1], "text");
    f.choose(ids.choices[2], A_VALUE);
    f.type_in(ids.fields[3], "Opened");
    f.click(ids.ok);

    let code = f.code();

    assert!(!code.contains("show_form"));
    assert!(code.contains("PropertyValue::Text(\"Opened\".to_string())"));
    assert_eq!(code.matches("pub fn on_open_button_clicked").count(), 1);

    f.run(Command::Undo);

    assert!(f.code().contains("show_form"));
}

#[test]
fn an_edited_handler_is_marked_and_opens_in_the_code_tab() {
    let action = CommonAction::ShowForm {
        form: SETTINGS.into(),
        modal: true,
    };
    let code = behaviors::set(
        &handler_stub_text(MAIN),
        "main_window",
        "on_open_button_clicked",
        &[],
        &action,
    )
    .unwrap()
    .replace(
        "SETTINGS, true);",
        "SETTINGS, true);\n    println!(\"opened\");",
    );
    let mut f = Fixture::new(Some(&code));

    f.select("OpenButton");

    assert!(
        f.rows()
            .iter()
            .any(|row| row.ends_with(&format!("on_open_button_clicked   {EDITED}")))
    );

    f.click_event("Clicked");

    assert!(!f.dialog_open());
    assert_eq!(f.state.editor.active(), EditorTab::Code);
    assert!(f.code().contains("println!(\"opened\");"));
}

#[test]
fn show_code_writes_the_action_and_goes_to_it() {
    let mut f = Fixture::new(None);
    let ids = f.state.ids.action_dialog;

    f.select("OpenButton");
    f.click_event("Clicked");
    f.choose(ids.kind, "Open a URL");

    assert!(!f.engine.widgets().get(ids.ok).unwrap().is_enabled());
    assert_eq!(f.text(ids.message), "Type the URL.");

    f.type_in(ids.fields[0], "https://example.com");
    f.click(ids.show_code);

    assert_eq!(f.state.editor.active(), EditorTab::Code);
    assert!(f.code().contains("ui.open_url(\"https://example.com\");"));
}

#[test]
fn renaming_the_widget_a_handler_sets_keeps_the_action() {
    let mut f = Fixture::new(None);
    let ids = f.state.ids.action_dialog;

    f.select("OpenButton");
    f.click_event("Clicked");
    f.choose(ids.kind, "Set a property");
    f.choose(ids.choices[0], "NameLabel");
    f.choose(ids.choices[1], "text");
    f.type_in(ids.fields[3], "Opened");
    f.click(ids.ok);

    f.select("NameLabel");

    let grid = f.state.ids.inspector.grid;

    f.engine
        .widgets()
        .get_as_mut::<pushrod_extra_widgets::property_grid::PropertyGrid>(grid)
        .unwrap()
        .set_value(
            chassis::inspector::grid::NAME,
            pushrod::registry::PropertyValue::Text("GreetingLabel".to_string()),
        );
    f.settle();

    let code = f.code();

    assert!(code.contains("ids::main_window::GREETING_LABEL"));
    assert!(code.contains("set GreetingLabel.text to \"Opened\""));
}

#[test]
fn rows_tell_written_and_edited_handlers_apart() {
    let written = CommonAction::CloseForm {
        outcome: Outcome::Accepted,
    };
    let code = behaviors::set("", "main_window", "on_ok_clicked", &[], &written).unwrap();
    let edited = code.replace("Outcome::Accepted", "Outcome::Canceled");
    let row = |source: &str| {
        let mut rows = vec![EventRow {
            event: "Clicked".into(),
            handler: "on_ok_clicked".into(),
            has_code: true,
            errors: 0,
            note: String::new(),
            takes_action: false,
        }];

        events::with_code(&mut rows, source, "main_window");
        rows.remove(0)
    };

    assert_eq!(row(&code).note, "close this form, accepted");
    assert!(row(&code).takes_action);
    assert_eq!(row(&edited).note, EDITED);
    assert!(!row(&edited).takes_action);
    assert!(
        row(&edited)
            .text()
            .ends_with("on_ok_clicked   edited in code")
    );
}
