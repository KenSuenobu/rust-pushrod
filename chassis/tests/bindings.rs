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

//! Tests for property bindings chosen in the inspector: the line of Rust Chassis writes, the
//! generated code that runs it, the bind buttons and link marks, the Bind dialog, undo, Save,
//! and renaming, driven headless.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::cli::render;
use chassis::codegen::format_source;
use chassis::commands::Command;
use chassis::inspector::bindings::{self, Binding, Converter};
use chassis::inspector::grid::NAME;
use chassis::project::io::handler_stub_text;
use chassis::project::{new_project, open_project, save_project};
use chassis::{Project, ProjectError};
use chassis_code_editor::CodeEditor;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::registry::{PropertyValue, WidgetRegistry};
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::property_grid::PropertyGrid;
use pushrod_widgets::choice_button::ChoiceButton;
use pushrod_widgets::text::Text;
use tempfile::TempDir;

/// The generated code of the bound project, as committed.  `CHASSIS_BLESS=1 cargo test -p
/// pushrod-chassis --test bindings` rewrites it from the generators.
#[path = "bound/generated/mod.rs"]
mod generated;

/// The form's code as Chassis wrote it, as committed.
#[path = "bound/forms/mod.rs"]
mod forms;

/// The application state the generated code names.
#[derive(Default)]
pub struct AppState;

/// The form the tests bind.
const FORM: &str = "Volume";

/// The slider's object.
const SLIDER: u32 = 1;

/// The label's object.
const LABEL: u32 = 2;

/// The check box's object.
const CHECK: u32 = 3;

/// The OK button's object.
const OK: u32 = 4;

/// The form's handler file.
const FILE: &str = "src/forms/volume.rs";

/// The form's wiring.
const WIRING: &str = "src/generated/volume_wiring.rs";

/// A registry holding the standard widgets.
fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);

    registry
}

/// Adds a widget to a form.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `parent` - The form's root.
/// * `type_name` - The widget's type.
/// * `y` - Its top edge.
/// * `properties` - Its own properties.
/// * `name` - Its ID symbol.
fn add(
    file: &mut FormFile,
    parent: u32,
    type_name: &str,
    y: i32,
    properties: Vec<Property>,
    name: &str,
) -> u32 {
    let mut widget = ObjectRecord::new(type_name);

    (widget.x, widget.y) = (20, y);
    (widget.width, widget.height) = (160, 28);
    widget.properties = properties;

    let object = file.add_object(Some(parent), widget);

    file.add_symbol(SymbolKind::Id, object, name);
    object
}

/// Adds the slider, label, check box, and OK button to a form, in that order.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `root` - The form's root.
fn add_widgets(file: &mut FormFile, root: u32) {
    let text = |t: &str| vec![Property::named("text", FormValue::Text(t.into()))];

    add(
        file,
        root,
        "pushrod.slider",
        20,
        vec![
            Property::named("min", FormValue::Float(0.0)),
            Property::named("max", FormValue::Float(10.0)),
            Property::named("value", FormValue::Float(3.0)),
        ],
        "VolumeSlider",
    );
    add(
        file,
        root,
        "pushrod.text",
        60,
        text("Volume"),
        "VolumeLabel",
    );
    add(
        file,
        root,
        "pushrod.check_box",
        100,
        text("I agree"),
        "AgreeCheck",
    );
    add(file, root, "pushrod.button", 140, text("OK"), "OkButton");
}

/// The `Volume` form on its own: a panel holding the four widgets.
fn form_file() -> FormFile {
    let mut file = FormFile::new();
    let mut panel = ObjectRecord::new("pushrod.panel");

    (panel.width, panel.height) = (240, 200);

    let root = file.add_object(None, panel);

    add_widgets(&mut file, root);
    file.add_form(FORM, root);
    file
}

/// The label follows the slider's value as text.
fn volume() -> Binding {
    Binding {
        source: "VOLUME_SLIDER".into(),
        source_property: "value".into(),
        target: "VOLUME_LABEL".into(),
        target_property: "text".into(),
        converter: Converter::NumberToText,
    }
}

/// The OK button is enabled while the check box is checked.
fn agree() -> Binding {
    Binding {
        source: "AGREE_CHECK".into(),
        source_property: "checked".into(),
        target: "OK_BUTTON".into(),
        target_property: "enabled".into(),
        converter: Converter::AsIs,
    }
}

/// The label is hidden while the check box is not checked.
fn shown() -> Binding {
    Binding {
        source: "AGREE_CHECK".into(),
        source_property: "checked".into(),
        target: "VOLUME_LABEL".into(),
        target_property: "hidden".into(),
        converter: Converter::Not,
    }
}

/// The form's code with the three bindings, as the inspector writes them.
fn bound_code() -> String {
    [volume(), agree(), shown()]
        .iter()
        .fold(handler_stub_text(FORM), |code, binding| {
            bindings::set(&code, "volume", binding).unwrap()
        })
}

/// Creates a project from [`form_file`] whose handler file holds `code`.
fn project_with(code: &str) -> Result<(TempDir, Project), ProjectError> {
    let dir = TempDir::new().unwrap();
    let manifest = "[package]\nname = \"demo\"\nversion = \"1.0.0\"\nedition = \"2024\"\n";

    fs::write(dir.path().join("Cargo.toml"), manifest).unwrap();
    fs::write(dir.path().join("app.prsc"), form_file().to_bytes().unwrap()).unwrap();
    fs::create_dir_all(dir.path().join("src/forms")).unwrap();
    fs::write(dir.path().join(FILE), code).unwrap();

    let project = Project::load(dir.path())?;

    Ok((dir, project))
}

#[test]
fn generated_files_match_the_committed_ones() {
    let (_dir, project) = project_with(&bound_code()).unwrap();
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/bound");
    let mut files = render(&project, &registry()).unwrap();

    // As `cargo fmt` leaves it, which Chassis still reads as its own.
    files.push((PathBuf::from(FILE), format_source(&bound_code()).unwrap()));

    for (rel, text) in files {
        let path = base.join(rel.strip_prefix("src").unwrap());

        if std::env::var_os("CHASSIS_BLESS").is_some() {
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

#[test]
fn bindings_reformatted_by_rustfmt_are_still_chassis_s() {
    let formatted = format_source(&bound_code()).unwrap();
    let found = bindings::read(&formatted);

    assert_eq!(
        found.iter().map(|f| f.binding.clone()).collect::<Vec<_>>(),
        [volume(), agree(), shown()]
    );
    assert!(found.iter().all(|f| !f.edited));
}

#[test]
fn the_wiring_calls_the_bindings_and_convert_is_generated() {
    let (_dir, project) = project_with(&bound_code()).unwrap();
    let files = render(&project, &registry()).unwrap();
    let text = |rel: &str| {
        files
            .iter()
            .find(|(path, _)| path == Path::new(rel))
            .map(|(_, text)| text.clone())
            .unwrap_or_default()
    };

    assert!(text(WIRING).contains("bind_properties(engine, form);"));
    assert!(text(WIRING).contains("use crate::forms::volume::bind_properties;"));
    assert!(text(bindings::CONVERT_FILE).contains("pub fn number_to_text"));
    assert!(text("src/generated/mod.rs").contains("pub mod convert;"));
}

#[test]
fn a_form_without_bindings_has_no_convert_module() {
    let (_dir, project) = project_with(&handler_stub_text(FORM)).unwrap();
    let files = render(&project, &registry()).unwrap();

    assert!(
        files
            .iter()
            .all(|(path, _)| path != Path::new(bindings::CONVERT_FILE))
    );
    assert!(
        !files
            .iter()
            .any(|(_, text)| text.contains("bind_properties"))
    );
}

#[test]
fn a_slider_to_label_binding_works_with_no_code_typed() {
    let mut engine: Engine<AppState> = Engine::new(size(320, 240), 30);

    pushrod_widgets::register(engine.widget_registry());

    let form = engine.load_form(&form_file(), FORM).unwrap();
    let (slider, label) = (form.id(SLIDER).unwrap(), form.id(LABEL).unwrap());
    let (check, ok) = (form.id(CHECK).unwrap(), form.id(OK).unwrap());
    let text = |engine: &mut Engine<AppState>| {
        engine
            .widgets()
            .get_as::<Text>(label)
            .unwrap()
            .get_text()
            .to_string()
    };

    generated::volume_wiring::wire(&mut engine, &form);

    // Each target takes its source's value at once.
    assert_eq!(text(&mut engine), "3");
    assert!(!engine.widgets().get(ok).unwrap().is_enabled());
    assert!(engine.widgets().get(label).unwrap().is_hidden());

    engine
        .set_widget_property(slider, "value", &PropertyValue::Float(7.5))
        .unwrap();
    engine
        .set_widget_property(check, "checked", &PropertyValue::Bool(true))
        .unwrap();
    engine.advance(Instant::now(), &mut AppState);

    assert_eq!(text(&mut engine), "7.5");
    assert!(engine.widgets().get(ok).unwrap().is_enabled());
    assert!(!engine.widgets().get(label).unwrap().is_hidden());
    assert_eq!(forms::volume::bind_properties(&mut engine, &form), Some(()));
}

/// The Chassis window with a project open whose form is [`add_widgets`]'s.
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
    /// Opens a new project with the four widgets on its main form, and the given handler file.
    ///
    /// # Arguments
    ///
    /// * `code` - The form's code; `None` keeps the one the project starts with.
    fn new(code: Option<&str>) -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("sample-app");
        let mut project = new_project(&root, &app::registry()).unwrap();
        let mut file = project.resource_file().unwrap().clone();
        let form = file.forms[0].root;

        add_widgets(&mut file, form);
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

    /// The inspector's property grid.
    fn grid(&mut self) -> &mut PropertyGrid {
        let grid = self.state.ids.inspector.grid;

        self.engine
            .widgets()
            .get_as_mut::<PropertyGrid>(grid)
            .unwrap()
    }

    /// Clicks a window position.
    fn click_at(&mut self, x: i32, y: i32) {
        let (position, button, clicks) = (point(x, y), MouseButton::Left, 1);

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

    /// Clicks the middle of a widget.
    fn click(&mut self, id: WidgetId) {
        let origin = self.engine.widgets().absolute_origin(id);
        let extent = self.engine.widgets().get(id).unwrap().get_size();

        self.click_at(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        );
    }

    /// Clicks a property's bind button in the inspector.
    fn click_bind(&mut self, property: &str) {
        let grid = self.state.ids.inspector.grid;

        self.grid().select(Some(property));
        self.settle();

        let button = self.grid().bind_rect(property).unwrap();
        let origin = self.engine.widgets().absolute_origin(grid);

        self.click_at(
            origin.x + button.x + button.w as i32 / 2,
            origin.y + button.y + button.h as i32 / 2,
        );
    }

    /// Chooses an option of one of the dialog's choices, as the user would.
    fn choose(&mut self, choice: WidgetId, option: &str) {
        let button = self
            .engine
            .widgets()
            .get_as_mut::<ChoiceButton>(choice)
            .unwrap();
        let index = button.texts().iter().position(|o| o == option).unwrap();

        button.set_selected(Some(index));
        self.settle();
    }

    /// The options of one of the dialog's choices, and the one selected.
    fn options(&mut self, choice: WidgetId) -> (Vec<String>, Option<String>) {
        let button = self
            .engine
            .widgets()
            .get_as::<ChoiceButton>(choice)
            .unwrap();

        (button.texts().to_vec(), button.selected_text())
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

    /// Whether the dialog is open.
    fn dialog_open(&mut self) -> bool {
        let root = self.state.ids.bind_dialog.root;

        self.engine.widgets().top_modal() == Some(root)
    }

    /// Runs a command, as its menu item does.
    fn run(&mut self, command: Command) {
        let action = self.state.action(command).unwrap();

        self.engine.trigger_action(action);
        self.settle();
    }

    /// The form's code in the editor, with its unsaved edits.
    fn code(&mut self) -> String {
        let id = self.state.ids.code;

        self.engine
            .widgets()
            .get_as::<CodeEditor>(id)
            .unwrap()
            .text()
    }

    /// A file of the project.
    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.root.join(file)).unwrap()
    }

    /// Binds the label's text to the slider's value as text, through the dialog.
    fn bind_volume(&mut self) {
        let ids = self.state.ids.bind_dialog;

        self.select("VolumeLabel");
        self.click_bind("text");
        self.choose(ids.source, "VolumeSlider");
        self.choose(ids.property, "value");
        self.click(ids.bind);
    }
}

#[test]
fn a_named_widget_s_properties_have_bind_buttons() {
    let mut f = Fixture::new(None);

    f.select("VolumeLabel");

    assert!(f.grid().is_bindable("text"));
    assert!(f.grid().is_bindable("hidden"));
    assert!(!f.grid().is_bindable(NAME));
    assert!(!f.grid().is_linked("text"));
}

#[test]
fn the_form_itself_has_no_bind_buttons() {
    let mut f = Fixture::new(None);

    f.engine.widgets().set_design_selection(&[]);
    f.settle();

    assert!(!f.grid().is_bindable("width"));
}

#[test]
fn the_dialog_offers_what_fits_the_property() {
    let mut f = Fixture::new(None);
    let ids = f.state.ids.bind_dialog;

    f.select("VolumeLabel");
    f.click_bind("text");

    assert!(f.dialog_open());
    assert_eq!(f.text(ids.title), "Bind text of VolumeLabel");

    let (sources, _) = f.options(ids.source);

    assert_eq!(sources, ["AgreeCheck", "OkButton", "VolumeSlider"]);

    f.choose(ids.source, "VolumeSlider");

    let (properties, _) = f.options(ids.property);

    assert!(properties.contains(&"value".to_string()));
    assert!(!properties.contains(&"vertical".to_string()));

    f.choose(ids.property, "value");

    assert_eq!(
        f.options(ids.converter),
        (
            vec!["number to text".to_string()],
            Some("number to text".to_string())
        )
    );
    assert_eq!(f.text(ids.preview), volume().line());
}

#[test]
fn binding_writes_one_line_and_marks_the_property_but_not_the_form_file() {
    let mut f = Fixture::new(None);
    let resources = f.state.resources.clone();
    let steps = f.engine.undo_stack().undo_len();

    f.bind_volume();

    assert!(!f.dialog_open());
    assert_eq!(f.engine.undo_stack().undo_len(), steps + 1);
    assert!(f.grid().is_linked("text"));
    assert_eq!(f.state.resources, resources);
    assert!(f.code().contains(&volume().line()));

    f.run(Command::Save);

    let saved = f.read("src/forms/main_window.rs");

    assert_eq!(bindings::read(&saved)[0].binding, volume());
    assert!(
        f.read("src/generated/main_window_wiring.rs")
            .contains("bind_properties(engine, form);")
    );
    assert!(
        f.read(bindings::CONVERT_FILE)
            .contains("pub fn number_to_text")
    );
}

#[test]
fn the_form_file_is_the_same_before_and_after_a_binding() {
    let mut f = Fixture::new(None);

    f.run(Command::Save);

    let path = f
        .state
        .project
        .as_ref()
        .unwrap()
        .resource_path()
        .unwrap()
        .to_path_buf();
    let before = fs::read(f.root.join(&path)).unwrap();

    f.bind_volume();
    f.run(Command::Save);

    assert_eq!(fs::read(f.root.join(&path)).unwrap(), before);
}

#[test]
fn bound_properties_are_marked_after_the_project_is_opened_again() {
    let mut f = Fixture::new(None);

    f.bind_volume();
    f.run(Command::Save);

    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);

    app::set_project(&mut state, &mut engine, open_project(&f.root).unwrap());

    // The same folder, opened in a new window.
    let mut again = Fixture {
        _dir: TempDir::new().unwrap(),
        root: f.root.clone(),
        engine,
        state,
    };

    again.settle();
    again.select("VolumeLabel");

    assert!(again.grid().is_linked("text"));
    assert!(!again.grid().is_linked("hidden"));
}

#[test]
fn undo_takes_the_line_out_and_redo_puts_it_back() {
    let mut f = Fixture::new(None);

    f.bind_volume();
    f.run(Command::Undo);

    assert!(!f.code().contains("engine.bind("));
    f.select("VolumeLabel");
    assert!(!f.grid().is_linked("text"));

    f.run(Command::Redo);

    assert!(f.code().contains(&volume().line()));
}

#[test]
fn unbind_removes_the_line() {
    let mut f = Fixture::new(None);
    let ids = f.state.ids.bind_dialog;

    f.bind_volume();
    f.click_bind("text");

    assert_eq!(f.options(ids.source).1.as_deref(), Some("VolumeSlider"));
    assert_eq!(f.options(ids.property).1.as_deref(), Some("value"));
    assert!(f.engine.widgets().get(ids.unbind).unwrap().is_enabled());

    f.click(ids.unbind);

    assert!(!f.code().contains("engine.bind("));
    assert!(!f.grid().is_linked("text"));
}

#[test]
fn a_line_changed_by_hand_is_marked_and_never_overwritten() {
    let code = handler_stub_text("MainWindow");
    let bound = bindings::set(&code, "main_window", &volume())
        .unwrap()
        .replace(
            ".transform(convert::number_to_text)",
            ".transform(|v| Some(v.clone()))",
        );
    let mut f = Fixture::new(Some(&bound));
    let ids = f.state.ids.bind_dialog;

    f.select("VolumeLabel");

    assert!(f.grid().is_linked("text"));

    f.click_bind("text");

    assert!(f.text(ids.message).contains("was changed in code"));
    assert!(!f.engine.widgets().get(ids.bind).unwrap().is_enabled());
    assert!(!f.engine.widgets().get(ids.unbind).unwrap().is_enabled());
}

#[test]
fn renaming_either_widget_keeps_the_binding() {
    let mut f = Fixture::new(None);

    f.bind_volume();

    for (widget, renamed) in [
        ("VolumeSlider", "LevelSlider"),
        ("VolumeLabel", "LevelLabel"),
    ] {
        f.select(widget);
        f.grid()
            .set_value(NAME, PropertyValue::Text(renamed.to_string()));
        f.settle();
    }

    let code = f.code();
    let found = bindings::read(&code);

    assert_eq!(found[0].binding.source, "LEVEL_SLIDER");
    assert_eq!(found[0].binding.target, "LEVEL_LABEL");
    assert!(!code.contains("VOLUME_"));
    assert!(f.grid().is_linked("text"));
}

#[test]
fn renaming_a_widget_with_an_edited_line_points_at_it() {
    let code = handler_stub_text("MainWindow");
    let bound = bindings::set(&code, "main_window", &volume())
        .unwrap()
        .replace(".build();", ".two_way().build();");
    let mut f = Fixture::new(Some(&bound));

    f.select("VolumeSlider");
    f.grid()
        .set_value(NAME, PropertyValue::Text("LevelSlider".to_string()));
    f.settle();

    // The old constant stays, so the build stops on it, and the status bar says where.
    assert!(f.code().contains("VOLUME_SLIDER"));
    assert!(f.state.message.contains("still uses VOLUME_SLIDER"));
}
