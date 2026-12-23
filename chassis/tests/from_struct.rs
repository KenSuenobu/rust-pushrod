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

//! Tests for New Form from Struct: finding structs, the form made for one, its generated
//! binding, the dialog, and a generated program that edits the struct's value.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as Process;
use std::time::Instant;

use chassis::app::{self, ChassisState, Command, WINDOW_H, WINDOW_W};
use chassis::designer::from_struct::{self, MemberKind, StructInfo};
use chassis::designer::from_struct_dialog::{NO_FIELDS, NO_STRUCTS, preview_lines};
use chassis::project::{FolderStorage, new_project, open_project, save_project};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, Property, SymbolKind};
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_widgets::list_view::DEFAULT_ROW_HEIGHT;
use pushrod_widgets::text::Text;
use tempfile::TempDir;

/// A fictional model with every kind of member.
const MODEL: &str = r#"
#[derive(Debug)]
pub enum Plan { Free }

#[derive(FormChoice)]
pub enum Size { Small }

#[derive(Debug)]
pub struct Member {
    #[form(help = "As it appears on invoices")]
    pub name: String,
    #[form(min = 18, max = 120)]
    pub age: u8,
    #[form(label = "Monthly fee")]
    pub fee: Option<f64>,
    pub newsletter: bool,
    pub trial: Option<bool>,
    #[form(read_only)]
    pub number: u32,
    #[form(skip)]
    pub internal: u64,
    pub tags: Vec<String>,
    pub size: Size,
    #[form(multiline)]
    pub notes: String,
    #[form(password)]
    pub secret: String,
    hidden: String,
}

pub struct Point(pub i32, pub i32);
pub struct Empty {}
pub struct Generic<T> { pub value: T }
"#;

/// Creates a project named `club` with [`MODEL`] as `src/model.rs`.
fn project() -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("club");

    new_project(&root, &app::registry()).unwrap();
    fs::write(root.join("src/model.rs"), MODEL).unwrap();

    (dir, root)
}

/// Returns the `Member` struct of a project.
fn member(root: &Path) -> StructInfo {
    from_struct::scan(&FolderStorage::new(root), "club")
        .into_iter()
        .find(|s| s.name == "Member")
        .unwrap()
}

/// Returns the names of a form's widgets.
fn ids(file: &FormFile) -> Vec<&str> {
    file.symbols
        .iter()
        .filter(|s| s.kind == SymbolKind::Id)
        .map(|s| s.name.as_str())
        .collect()
}

#[test]
fn structs_with_named_fields_are_found_and_members_sorted() {
    let (_dir, root) = project();
    let structs = from_struct::scan(&FolderStorage::new(&root), "club");
    let names: Vec<&str> = structs.iter().map(|s| s.path.as_str()).collect();

    // `AppState {}` in main.rs, the tuple, empty, and generic structs are not listed.
    assert_eq!(names, ["crate::model::Member"]);

    let info = &structs[0];
    let fields: Vec<&str> = info.members.iter().map(|m| m.name.as_str()).collect();
    let skipped: Vec<&str> = info.skipped.iter().map(|s| s.name.as_str()).collect();

    assert_eq!(
        fields,
        ["name", "age", "fee", "newsletter", "trial", "number"]
    );
    assert_eq!(skipped, ["tags", "size", "notes", "secret", "hidden"]);
    assert_eq!(info.skipped[0].type_name, "Vec<String>");
    assert_eq!(
        info.members[1].kind,
        MemberKind::Integer { min: 18, max: 120 }
    );
    assert_eq!(info.members[2].label, "Monthly fee");
    assert!(info.members[2].optional && info.members[5].read_only);
    assert!(preview_lines(info).contains(&"Age: whole number field".to_string()));
    assert!(
        preview_lines(info)
            .iter()
            .any(|l| l.starts_with("Skipped tags (Vec<String>)"))
    );
}

#[test]
fn paths_follow_modules_and_private_structs_are_refused() {
    let (_dir, root) = project();

    fs::create_dir_all(root.join("src/shop")).unwrap();
    fs::write(
        root.join("src/shop/mod.rs"),
        "pub mod inner { pub struct Order { pub total: u32 } } struct Secret { pub a: u8 }",
    )
    .unwrap();
    fs::write(root.join("src/lib.rs"), "pub mod shop;").unwrap();
    fs::write(root.join("src/broken.rs"), "struct {").unwrap();

    let structs = from_struct::scan(&FolderStorage::new(&root), "club");
    let path = |name: &str| structs.iter().find(|s| s.name == name).unwrap();

    // Only the library declares `shop`, so the program reaches it by the crate's name.
    assert_eq!(path("Order").path, "club::shop::inner::Order");
    assert!(path("Secret").members.is_empty());
}

#[test]
fn a_struct_in_the_librarys_root_is_named_through_the_library() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("club");

    new_project(&root, &app::registry()).unwrap();
    fs::write(
        root.join("src/lib.rs"),
        "pub struct Member { pub name: String, hidden: u8 }\nstruct Secret { pub a: u8 }\n",
    )
    .unwrap();

    let structs = from_struct::scan(&FolderStorage::new(&root), "club");
    let member = structs.iter().find(|s| s.name == "Member").unwrap();
    let secret = structs.iter().find(|s| s.name == "Secret").unwrap();

    // The program cannot reach what the library keeps private.
    assert_eq!(member.path, "club::Member");
    assert_eq!(member.members.len(), 1);
    assert!(secret.members.is_empty());
}

#[test]
fn the_form_has_fields_labels_validation_and_buttons() {
    let (_dir, root) = project();
    let info = member(&root);
    let mut file = open_project(&root)
        .unwrap()
        .resource_file()
        .unwrap()
        .clone();
    let (name, id) = from_struct::add_form(&mut file, &info).unwrap();

    assert_eq!(name, "Member");
    file.validate().unwrap();

    let ids = ids(&file);

    for wanted in [
        "name",
        "name_label",
        "age",
        "newsletter",
        "ok_button",
        "cancel_button",
    ] {
        assert!(ids.contains(&wanted), "{wanted} in {ids:?}");
    }

    assert!(!ids.contains(&"tags") && !ids.contains(&"newsletter_label"));

    let checks = |name: &str| {
        let symbol = file.symbols.iter().find(|s| s.name == name).unwrap();

        file.objects[symbol.id as usize]
            .properties
            .iter()
            .filter(|p| matches!(p, Property::Validator(_)))
            .count()
    };

    assert_eq!(checks("age"), 2);
    assert_eq!(checks("fee"), 1);
    assert_eq!(checks("name"), 0);
    assert_eq!(checks("number"), 0);
    assert!(file.form_by_id(id).is_some());

    // A second form of the struct takes another name.
    assert_eq!(
        from_struct::add_form(&mut file, &info).unwrap().0,
        "Member2"
    );
}

#[test]
fn a_struct_with_no_field_makes_no_form() {
    let (_dir, root) = project();
    let mut info = member(&root);
    let mut file = FormFile::new();

    info.members.clear();
    assert!(from_struct::add_form(&mut file, &info).is_err());
    assert!(file.forms.is_empty());
}

#[test]
fn the_binding_follows_the_form_and_the_struct() {
    let (_dir, root) = project();
    let info = member(&root);
    let mut project = open_project(&root).unwrap();
    let mut file = project.resource_file().unwrap().clone();
    let (_, id) = from_struct::add_form(&mut file, &info).unwrap();
    let binding = root.join("src/generated/member_binding.rs");

    project.bind(id, &info.path);
    save_project(&mut project, file.clone(), &app::registry()).unwrap();

    let text = fs::read_to_string(&binding).unwrap();

    assert!(text.contains("// Bound: form "), "{text}");
    assert!(text.contains("value: &crate::model::Member"));
    assert!(text.contains("value.name") && !text.contains("value.tags"));
    assert!(
        !text.contains("&mut value.number"),
        "read-only is not stored"
    );
    assert!(
        fs::read_to_string(root.join("src/generated/mod.rs"))
            .unwrap()
            .contains("pub mod member_binding;")
    );

    // Loaded again, the file's first lines keep the binding.  A widget with another ID is no
    // longer bound.
    let mut project = open_project(&root).unwrap();

    for symbol in &mut file.symbols {
        if symbol.name == "newsletter" {
            symbol.name = "mail".to_string();
        }
    }

    // A renamed form takes its binding along.
    file.forms.iter_mut().find(|f| f.id == id).unwrap().name = "Person".to_string();
    save_project(&mut project, file.clone(), &app::registry()).unwrap();

    let text = fs::read_to_string(root.join("src/generated/person_binding.rs")).unwrap();

    assert!(!binding.exists());
    assert!(text.contains("value.name") && !text.contains("value.newsletter"));

    // Without the struct only the record stays, so the code comes back with it.
    fs::write(root.join("src/model.rs"), "").unwrap();
    save_project(&mut project, file, &app::registry()).unwrap();

    let text = fs::read_to_string(root.join("src/generated/person_binding.rs")).unwrap();

    assert!(text.contains("crate::model::Member") && !text.contains("pub fn"));
}

#[test]
fn a_reopened_project_keeps_the_binding_of_a_deleted_form() {
    let (_dir, root) = project();
    let info = member(&root);
    let mut project = open_project(&root).unwrap();
    let before = project.resource_file().unwrap().clone();
    let mut file = before.clone();
    let (_, id) = from_struct::add_form(&mut file, &info).unwrap();
    let binding = root.join("src/generated/member_binding.rs");

    project.bind(id, &info.path);
    save_project(&mut project, file.clone(), &app::registry()).unwrap();

    // Opened again, the form is deleted, saved, and brought back, as an undo does.
    let mut project = open_project(&root).unwrap();

    save_project(&mut project, before, &app::registry()).unwrap();
    assert!(!binding.exists());
    save_project(&mut project, file, &app::registry()).unwrap();
    assert!(
        fs::read_to_string(&binding)
            .unwrap()
            .contains("value: &crate::model::Member")
    );
}

/// The window on a project.
struct Window {
    engine: Engine<ChassisState>,
    state: ChassisState,
}

impl Window {
    /// Opens the window on the project in `root`.
    fn open(root: &Path) -> Self {
        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        app::set_project(&mut state, &mut engine, open_project(root).unwrap());

        let mut window = Self { engine, state };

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

    /// Chooses File ▸ New Form from Struct….
    fn choose(&mut self) {
        let action = self.state.action(Command::NewFormFromStruct).unwrap();

        self.engine.trigger_action(action);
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

    /// Clicks a point of the window.
    fn click(&mut self, position: Point) {
        let button = MouseButton::Left;

        for event in [
            InputEvent::MouseMove { position },
            InputEvent::MouseDown {
                position,
                button,
                clicks: 1,
            },
            InputEvent::MouseUp {
                position,
                button,
                clicks: 1,
            },
        ] {
            self.engine.dispatch(event, &mut self.state);
        }

        self.settle();
    }

    /// Returns what the dialog says.
    fn message(&mut self) -> String {
        let id = self.state.ids.from_struct.message;

        self.engine
            .widgets()
            .get_as::<Text>(id)
            .unwrap()
            .get_text()
            .to_string()
    }

    /// Returns the designer's widget with an ID.
    fn widget(&self, name: &str) -> WidgetId {
        let file = self.state.resources.as_ref().unwrap();
        let symbol = file.symbols.iter().find(|s| s.name == name).unwrap();

        self.state.designer.form().unwrap().id(symbol.id).unwrap()
    }

    /// Returns the names of the forms.
    fn forms(&self) -> Vec<String> {
        let file = self.state.resources.as_ref().unwrap();

        file.forms.iter().map(|f| f.name.clone()).collect()
    }
}

#[test]
fn two_clicks_make_an_editable_form_that_saves_bound_and_undoes() {
    let (_dir, root) = project();
    let mut window = Window::open(&root);

    window.choose();
    assert_eq!(
        window.message(),
        "Create adds a form bound to crate::model::Member."
    );

    // Return on the chosen struct makes the form: with File ▸ New Form from Struct…, two
    // actions.
    window.press(Key::Return);
    assert!(window.forms().contains(&"Member".to_string()));
    assert_eq!(window.state.editor.form(), Some("Member"));

    // The label is beside its field, and OK is inside the form.
    let (label, field) = (window.widget("name_label"), window.widget("name"));
    let ok = window.widget("ok_button");
    let cache = window.engine.widgets();
    let (label_at, field_at) = (cache.absolute_origin(label), cache.absolute_origin(field));

    assert!(label_at.x < field_at.x && (label_at.y - field_at.y).abs() < 26);

    let panel = window.state.designer.form().unwrap().root();
    let cache = window.engine.widgets();
    let bottom = |id| cache.absolute_origin(id).y + cache.get(id).unwrap().get_size().h as i32;

    assert!(bottom(ok) <= bottom(panel));
    assert!(window.state.status.modified);

    assert!(app_save(&mut window));
    assert!(root.join("src/generated/member_binding.rs").is_file());

    let action = window.state.action(Command::Undo).unwrap();

    window.engine.trigger_action(action);
    window.settle();
    assert!(!window.forms().contains(&"Member".to_string()));

    // The binding went with the form: the next save removes its file, and a form that gets the
    // same ID is not bound.
    assert!(window.state.project.as_ref().unwrap().bindings().is_empty());
    assert!(app_save(&mut window));
    assert!(!root.join("src/generated/member_binding.rs").exists());

    let action = window.state.action(Command::Redo).unwrap();

    window.engine.trigger_action(action);
    window.settle();
    assert_eq!(window.state.project.as_ref().unwrap().bindings().len(), 1);
}

/// Saves the window's project through its Save command.
fn app_save(window: &mut Window) -> bool {
    let action = window.state.action(Command::Save).unwrap();

    window.engine.trigger_action(action);
    window.settle();
    !window.state.status.modified
}

#[test]
fn a_click_selects_a_struct_and_create_makes_its_form() {
    let (_dir, root) = project();

    fs::write(
        root.join("src/other.rs"),
        "pub struct Order { pub total: u32 }",
    )
    .unwrap();

    let mut window = Window::open(&root);

    window.choose();

    // The second row: clicking it only shows it.
    let list = window.state.ids.from_struct.list;
    let origin = window.engine.widgets().absolute_origin(list);
    let row = DEFAULT_ROW_HEIGHT as i32;

    window.click(point(origin.x + 20, origin.y + row + row / 2));
    assert_eq!(
        window.message(),
        "Create adds a form bound to crate::other::Order."
    );
    assert_eq!(window.forms().len(), 1);

    let create = window.state.ids.from_struct.create;
    let origin = window.engine.widgets().absolute_origin(create);

    window.click(point(origin.x + 10, origin.y + 10));
    assert!(window.forms().contains(&"Order".to_string()));
}

#[test]
fn cancel_and_projects_without_a_struct_add_nothing() {
    let (_dir, root) = project();
    let mut window = Window::open(&root);

    window.choose();
    window.press(Key::Escape);
    assert_eq!(window.forms().len(), 1);

    fs::write(root.join("src/model.rs"), "struct Hidden { a: u8 }").unwrap();
    window.choose();
    assert_eq!(window.message(), NO_FIELDS);
    window.press(Key::Return);
    window.press(Key::Escape);
    assert_eq!(window.forms().len(), 1);

    fs::remove_file(root.join("src/model.rs")).unwrap();
    window.choose();
    assert_eq!(window.message(), NO_STRUCTS);
}

/// The program that edits a `Member` through the generated binding.
const PROGRAM: &str = r#"
mod model;
#[allow(dead_code)]
mod generated;

use generated::ids::member as ids;
use pushrod::engine::{Engine, Ui};
use pushrod::form::FormFile;
use pushrod::geometry::size;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::text_field::TextField;

pub struct AppState {
    pub member: model::Member,
    pub form: Option<pushrod::form::FormHandle>,
}

/// The documentation's OK handler.
pub fn on_ok_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    if let Some(form) = &state.form {
        crate::generated::member_binding::store(ui.widgets(), form, &mut state.member);
    }
}

fn main() {
    let file = FormFile::from_bytes(include_bytes!("../club.prsc")).unwrap();
    let mut engine: Engine<AppState> = Engine::new(size(640, 480), 30);

    pushrod_widgets::register(engine.widget_registry());

    let form = engine.load_form(&file, "Member").unwrap();
    let mut member = model::Member {
        name: "Sample Person".into(),
        age: 30,
        fee: None,
        newsletter: false,
        trial: None,
        number: 7,
    };
    engine.on_click(form.widget(ids::OK_BUTTON).unwrap(), on_ok_button_clicked);

    let cache = engine.widgets();

    generated::member_binding::show(cache, &form, &member);
    assert_eq!(generated::member_binding::store(cache, &form, &mut member), 0);

    let mut type_in = |id, text: &str| {
        cache
            .get_as_mut::<TextField>(form.widget(id).unwrap())
            .unwrap()
            .set_text(text);
    };

    type_in(ids::NAME, "Another Person");
    // Below the member's smallest age, so it is not written.
    type_in(ids::AGE, "12");
    type_in(ids::FEE, "9.5");
    cache
        .get_as_mut::<CheckBox>(form.widget(ids::NEWSLETTER).unwrap())
        .unwrap()
        .set_checked(true);

    assert_eq!(generated::member_binding::store(cache, &form, &mut member), 3);
    assert_eq!(member.name, "Another Person");
    assert_eq!(member.age, 30);
    assert_eq!(member.fee, Some(9.5));
    assert!(member.newsletter);
    assert_eq!(member.trial, None);
    assert_eq!(member.number, 7);

    let age = form.widget(ids::AGE).unwrap();
    let fee = form.widget(ids::FEE).unwrap();

    // The checks read numbers as the binding does, in the current locale.
    engine.set_locale("de-DE").unwrap();
    member.age = 40;
    member.fee = Some(9.5);
    generated::member_binding::show(engine.widgets(), &form, &member);
    assert_eq!(engine.widgets().validate_form(form.root()).unwrap(), 0);

    for (id, text) in [(age, "+40"), (fee, "nine")] {
        engine
            .widgets()
            .get_as_mut::<TextField>(id)
            .unwrap()
            .set_text(text);
    }

    let cache = engine.widgets();

    assert_eq!(cache.validate_form(form.root()).unwrap(), 2);
    let failing: Vec<_> = cache
        .validation_errors(form.root())
        .iter()
        .map(|error| error.id)
        .collect();

    assert_eq!(failing, [age, fee]);
}
"#;

#[test]
fn a_generated_program_edits_the_structs_value() {
    let (_dir, root) = project();
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();

    fs::write(
        root.join("src/model.rs"),
        "pub struct Member {\n    pub name: String,\n    #[allow(dead_code)]\n    \
         pub age: u8,\n    pub fee: Option<f64>,\n    pub newsletter: bool,\n    \
         pub trial: Option<bool>,\n    pub number: u32,\n}\n",
    )
    .unwrap();

    // The model has no `#[form(...)]` attributes (they need the derive), so give the age its
    // limit here.
    let mut info = member(&root);

    info.members[1].kind = MemberKind::Integer { min: 18, max: 255 };
    info.members[1].min = Some(18.0);
    info.members[0].help = Some("As it appears on \"invoices\"".to_string());
    info.members[5].read_only = true;

    let mut project = open_project(&root).unwrap();
    let mut file = project.resource_file().unwrap().clone();
    let (_, id) = from_struct::add_form(&mut file, &info).unwrap();

    project.bind(id, &info.path);
    save_project(&mut project, file.clone(), &app::registry()).unwrap();

    // The limit came from the test, not the source, so write the binding with it.
    let binding = from_struct::binding_source(&file, "Member", id, &info.path, Some(&info));

    fs::write(root.join("src/generated/member_binding.rs"), binding).unwrap();
    fs::write(root.join("src/main.rs"), PROGRAM).unwrap();

    let dependency = |name: &str, path: &Path| {
        format!("{name} = {{ path = {:?} }}\n", path.display().to_string())
    };
    let manifest = format!(
        "[package]\nname = \"club\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\n{}{}\n[workspace]\n",
        dependency("pushrod", workspace),
        dependency("pushrod-widgets", &workspace.join("pushrod-widgets")),
    );

    fs::write(root.join("Cargo.toml"), manifest).unwrap();
    // The workspace's lock file keeps the versions that are already downloaded.
    fs::copy(workspace.join("Cargo.lock"), root.join("Cargo.lock")).unwrap();

    let output = Process::new(env!("CARGO"))
        .args(["run", "--quiet", "--offline"])
        .current_dir(&root)
        .env("CARGO_TARGET_DIR", workspace.join("target/from-struct"))
        .env("RUSTFLAGS", "-D warnings")
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
