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

//! Tests for importing forms: the model matched to Pushrod's widgets, the report, damaged and
//! oversized files, the dialog, its undo step, and Suggest a Layout.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use chassis::app::{self, ChassisState, Command, WINDOW_H, WINDOW_W};
use chassis::designer::layouts::{LayoutKind, kind_of, window_rect};
use chassis::designer::suggest_layout::suggest;
use chassis::import::matching::{Imported, PLACEHOLDER, convert};
use chassis::import::model::{
    ImportedEvent, ImportedForm, ImportedProperty, ImportedValue, ImportedWidget,
};
use chassis::import::outline::{Outline, TABLE};
use chassis::import::report::Outcome;
use chassis::import::{
    MAX_DEPTH, MAX_FILE_BYTES, MAX_FORMS, MAX_WIDGETS, READERS, Reader, file_filter, files_in,
    read_file, reader_for,
};
use chassis::project::{new_project, open_project};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind, loader};
use pushrod::geometry::{Rect, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{ROOT_WIDGET_ID, WidgetId};
use pushrod_widgets::alert::Alert;
use pushrod_widgets::container::Container;
use pushrod_widgets::file_chooser::FileChooser;
use pushrod_widgets::list_view::ListView;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use tempfile::TempDir;

/// A sign-in form with a widget, properties, and an event that have no match.
const LOGIN: &str = include_str!("../../examples/chassis/import/login.form.json");

/// Imports forms into an empty file, each with an empty handler file.
fn import(forms: &[ImportedForm]) -> Imported {
    convert(
        &FormFile::new(),
        &app::registry(),
        &TABLE,
        forms,
        &|_, _| Ok(String::new()),
    )
    .unwrap()
}

/// Reads and imports an outline.
fn import_outline(text: &str) -> Imported {
    import(&Outline.read(text.as_bytes()).unwrap())
}

/// Returns a widget of a file by its ID.
fn object<'a>(file: &'a FormFile, id: &str) -> &'a ObjectRecord {
    &file.objects[number(file, id) as usize]
}

/// Returns a widget's object number by its ID.
fn number(file: &FormFile, id: &str) -> u32 {
    file.symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.name == id)
        .unwrap_or_else(|| panic!("no widget {id}"))
        .id
}

/// Returns a named property of an object.
fn property<'a>(record: &'a ObjectRecord, name: &str) -> Option<&'a FormValue> {
    record.properties.iter().find_map(|p| match p {
        Property::Named { name: n, value, .. } if n == name => Some(value),
        _ => None,
    })
}

/// Returns the lines of the report with an outcome.
fn lines(imported: &Imported, outcome: Outcome) -> Vec<&str> {
    imported
        .report
        .of(outcome)
        .map(|e| e.text.as_str())
        .collect()
}

/// A widget of a type at a place.
fn widget(class: &str, name: &str, bounds: [i64; 4]) -> ImportedWidget {
    ImportedWidget {
        class: class.to_string(),
        name: name.to_string(),
        x: bounds[0],
        y: bounds[1],
        width: bounds[2],
        height: bounds[3],
        ..ImportedWidget::default()
    }
}

/// A form with some widgets.
fn form(widgets: Vec<ImportedWidget>) -> ImportedForm {
    ImportedForm {
        name: "Sample".to_string(),
        width: 400,
        height: 300,
        widgets,
        ..ImportedForm::default()
    }
}

#[test]
fn widgets_keep_their_place_and_properties() {
    let imported = import_outline(LOGIN);
    let file = &imported.file;
    let field = object(file, "UserName");

    assert_eq!(imported.forms[0].name, "Login");
    assert_eq!(field.type_name, "pushrod.text_field");
    assert_eq!(
        (field.x, field.y, field.width, field.height),
        (104, 16, 200, 26)
    );
    assert_eq!(
        property(field, "text"),
        Some(&FormValue::Text("Jane Doe".to_string()))
    );
    assert_eq!(
        property(object(file, "Remember"), "checked"),
        Some(&FormValue::Bool(true))
    );
    assert!(!file.symbols.iter().any(|s| s.name == "Sign In"));
    assert_eq!(object(file, "Sign_In").type_name, "pushrod.button");
}

#[test]
fn a_widget_with_no_match_is_a_labelled_placeholder() {
    let imported = import_outline(LOGIN);
    let clock = object(&imported.file, "Clock1");

    assert_eq!(clock.type_name, PLACEHOLDER);
    assert_eq!(
        (clock.x, clock.y, clock.width, clock.height),
        (16, 90, 288, 56)
    );
    assert_eq!(
        property(clock, "title"),
        Some(&FormValue::Text("clock: Clock1".to_string()))
    );
    assert_eq!(
        lines(&imported, Outcome::NotSupported),
        [
            "Clock1: clock has no match in Pushrod; a labelled placeholder is in its place",
            "Clock1: interval = 500",
            "Clock1: event tick, handled by clockTick; its code is a comment in the handler file",
            "Sign_In: icon = \"key\"",
        ]
    );
}

/// Acceptance: everything in the original is in the form or in the report.
#[test]
fn everything_in_the_original_is_accounted_for() {
    let forms = Outline.read(LOGIN.as_bytes()).unwrap();
    let imported = import(&forms);
    let report: Vec<&str> = imported
        .report
        .entries
        .iter()
        .map(|e| e.text.as_str())
        .collect();
    let mentions = |id: &str, what: &str| {
        report
            .iter()
            .any(|line| line.starts_with(&format!("{id}: ")) && line.contains(what))
    };

    for widget in &forms[0].widgets {
        let id = widget.name.replace(' ', "_");

        object(&imported.file, &id);
        assert!(mentions(&id, &widget.class), "{id}");

        for property in &widget.properties {
            assert!(mentions(&id, &property.name), "{id} {}", property.name);
        }

        for event in &widget.events {
            assert!(mentions(&id, &event.name), "{id} {}", event.name);
        }
    }

    assert_eq!(
        imported.report.summary(),
        "5 brought across, 1 changed, 4 not supported"
    );
}

#[test]
fn unknown_parts_of_an_outline_are_reported() {
    let imported = import_outline(
        r#"{ "version": 3, "forms": [ { "name": "A", "width": 10, "height": 10, "icon": "x",
            "properties": { "title": "Hello" }, "events": { "load": { "code": "go()" } },
            "widgets": [ { "type": "label", "name": "L", "x": 1.5, "width": 5, "height": 5,
                "anchor": "left", "properties": { "font": { "size": 3 } },
                "events": { "click": { "when": "always" } } } ] } ] }"#,
    );
    let lines = lines(&imported, Outcome::NotSupported).join("\n");

    for part in [
        "version = 3",
        "icon = \"x\"",
        "A: title = \"Hello\"",
        "A: event load; its code",
        "x = 1.5",
        "anchor = \"left\"",
        "font = {\"size\":3}",
        "when = \"always\"",
        "L: event click",
    ] {
        assert!(lines.contains(part), "{part} is not in\n{lines}");
    }
}

#[test]
fn names_are_made_usable_and_unique() {
    let imported = import(&[
        form(vec![
            widget("button", "9 lives", [0, 0, 10, 10]),
            widget("button", "", [0, 20, 10, 10]),
            widget("button", "okButton", [0, 40, 10, 10]),
            widget("button", "OK_BUTTON", [0, 60, 10, 10]),
            widget("button", "日本", [0, 80, 10, 10]),
        ]),
        ImportedForm {
            name: "Strings".to_string(),
            ..form(Vec::new())
        },
        form(Vec::new()),
        ImportedForm::default(),
    ]);
    let ids: Vec<&str> = imported
        .file
        .symbols
        .iter()
        .map(|s| s.name.as_str())
        .collect();
    let forms: Vec<&str> = imported.forms.iter().map(|f| f.name.as_str()).collect();

    assert_eq!(
        ids,
        [
            "button_9_lives",
            "button",
            "okButton",
            "OK_BUTTON_2",
            "button_2"
        ]
    );
    assert_eq!(forms, ["Sample", "Strings_2", "Sample_2", "Form"]);
    assert!(
        lines(&imported, Outcome::Changed).contains(&"button_2: named \"日本\" in the original")
    );
    pushrod::form::codegen::generate_ids(&imported.file).unwrap();
}

#[test]
fn a_widget_inside_one_that_holds_none_keeps_its_place_on_the_form() {
    let mut inner = widget("group", "Inner", [5, 6, 50, 50]);

    inner.children = vec![widget("label", "Deep", [1, 2, 20, 10])];

    let mut button = widget("button", "Outer", [100, 100, 80, 60]);

    button.children = vec![inner];

    let imported = import(&[form(vec![button])]);
    let (inner, deep) = (
        object(&imported.file, "Inner"),
        object(&imported.file, "Deep"),
    );

    assert_eq!((inner.x, inner.y), (105, 106));
    assert_eq!((deep.x, deep.y), (1, 2));
    assert_eq!(deep.parent, number(&imported.file, "Inner"));
    assert_eq!(
        lines(&imported, Outcome::Changed),
        ["Inner: no longer inside its widget, which holds none in Pushrod"]
    );
}

#[test]
fn values_that_do_not_fit_are_reported() {
    let property = |name: &str, value: ImportedValue| ImportedProperty {
        name: name.to_string(),
        value,
    };
    let mut slider = widget("SLIDER", "Volume", [i64::MIN, 0, 0, i64::MAX]);

    slider.properties = vec![
        property("Min", ImportedValue::Text(" 5 ".to_string())),
        property("max", ImportedValue::Text("loud".to_string())),
        property("step", ImportedValue::Number(f64::NAN)),
        property("visible", ImportedValue::Text("False".to_string())),
        property("min", ImportedValue::Number(7.0)),
    ];

    let imported = import(&[form(vec![slider])]);
    let volume = object(&imported.file, "Volume");

    assert_eq!(super_value(volume, "min"), Some(5.0));
    assert_eq!(property_bool(volume, "hidden"), Some(true));
    assert_eq!((volume.x, volume.height), (-32_767, 8192));
    assert!(volume.width > 0);
    assert_eq!(lines(&imported, Outcome::Changed).len(), 2);
    assert_eq!(
        lines(&imported, Outcome::NotSupported),
        [
            "Volume: max = \"loud\" is not a value max takes",
            "Volume: step = NaN is not a value step takes",
            "Volume: min = 7, since Min already sets min",
        ]
    );
}

/// Returns a number property.
fn super_value(record: &ObjectRecord, name: &str) -> Option<f64> {
    match property(record, name)? {
        FormValue::Float(n) => Some(*n),
        _ => None,
    }
}

/// Returns a true or false property.
fn property_bool(record: &ObjectRecord, name: &str) -> Option<bool> {
    match property(record, name)? {
        FormValue::Bool(b) => Some(*b),
        _ => None,
    }
}

#[test]
fn events_become_handlers_with_the_original_code_as_comments() {
    let imported = import_outline(LOGIN);
    let code = imported.forms[0].code.as_ref().unwrap();

    syn::parse_file(code).unwrap();
    assert!(code.contains(
        "// Imported from signInClick\n//     if user == \"\" then\n//       warn(\"Name?\")\n\
         //     end\npub fn on_sign_in_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {\n"
    ));
    assert!(code.contains("pub fn on_user_name_editing_finished("));
    assert!(
        code.contains("// Imported from clockTick, which has no handler\n//     refresh()\n"),
        "{code}"
    );
    assert_eq!(code.matches("use crate::AppState;").count(), 1);
}

#[test]
fn events_with_one_registration_method_share_a_handler() {
    let mut field = widget("textfield", "City", [0, 0, 90, 26]);

    field.events = ["focus", "blur"]
        .map(|name| ImportedEvent {
            name: name.to_string(),
            code: format!("{name}ed()"),
            ..ImportedEvent::default()
        })
        .to_vec();

    let imported = import(&[form(vec![field])]);
    let code = imported.forms[0].code.as_ref().unwrap();

    assert!(
        code.contains(
            "// Imported from City focus\n//     focused()\n// Imported from City blur\n\
             //     blured()\npub fn on_city_focus_gained("
        ),
        "{code}"
    );
    assert_eq!(code.matches("pub fn").count(), 1);
}

#[test]
fn original_code_cannot_leave_its_comment() {
    let mut button = widget("button", "Go", [0, 0, 10, 10]);

    button.events = vec![ImportedEvent {
        name: "click".to_string(),
        handler: "go\nfn evil() {}".to_string(),
        code: "a\r\nb\rfn evil() {}\nc\u{202E}d\u{0}e */ \\".to_string(),
        ..ImportedEvent::default()
    }];

    let imported = import(&[form(vec![button])]);
    let code = imported.forms[0].code.as_ref().unwrap();
    let parsed = syn::parse_file(code).unwrap();
    let functions = parsed
        .items
        .iter()
        .filter(|item| matches!(item, syn::Item::Fn(_)))
        .count();

    assert_eq!(functions, 1, "{code}");
    assert!(code.contains("c\\u{202e}d\\u{0}e"));
}

#[test]
fn a_handler_that_exists_is_kept() {
    let forms = Outline.read(LOGIN.as_bytes()).unwrap();
    let own = "pub fn on_sign_in_clicked() { mine(); }\n";
    let convert = |source: &'static str| {
        convert(
            &FormFile::new(),
            &app::registry(),
            &TABLE,
            &forms,
            &move |_, _| Ok(source.to_string()),
        )
    };
    let imported = convert(own).unwrap();
    let code = imported.forms[0].code.as_ref().unwrap();

    assert!(code.contains(own));
    assert_eq!(code.matches("fn on_sign_in_clicked").count(), 1);
    assert!(code.contains("warn(\"Name?\")"));
    assert!(
        lines(&imported, Outcome::Changed)
            .iter()
            .any(|l| l.starts_with("on_sign_in_clicked is already in the handler file"))
    );

    // A handler file that does not parse is left alone.
    assert_eq!(
        convert("fn broken( {").unwrap_err().0,
        "fix the syntax errors in login.rs, then import again"
    );
}

#[test]
fn damaged_files_give_a_message() {
    let text = LOGIN.as_bytes();

    // Every place the file could be cut off, and every byte damaged.
    for at in 0..text.len() {
        if let Ok(forms) = Outline.read(&text[..at]) {
            assert!(!forms.is_empty());
        }

        let mut damaged = text.to_vec();

        damaged[at] ^= 0x15;

        if let Ok(forms) = Outline.read(&damaged) {
            let _ = convert(
                &FormFile::new(),
                &app::registry(),
                &TABLE,
                &forms,
                &|_, _| Ok(String::new()),
            );
        }
    }

    for (text, message) in [
        ("", "it is damaged: EOF while parsing"),
        ("[]", "it is damaged: the outline is not an object"),
        ("{}", "it is damaged: `forms` is not a list"),
        (r#"{"forms":[1]}"#, "it is damaged: a form is not an object"),
        (
            r#"{"forms":[{"width":"wide"}]}"#,
            "it is damaged: `width` is not a number",
        ),
        (
            r#"{"forms":[{"widgets":[{}]}]}"#,
            "it is damaged: a widget has no `type`",
        ),
    ] {
        let error = Outline.read(text.as_bytes()).unwrap_err().to_string();

        assert!(error.starts_with(message), "{error}");
    }

    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));

    assert!(Outline.read(deep.as_bytes()).is_err());
}

#[test]
fn forms_that_are_too_large_are_refused() {
    let convert = |forms: &[ImportedForm]| {
        convert(
            &FormFile::new(),
            &app::registry(),
            &TABLE,
            forms,
            &|_, _| Ok(String::new()),
        )
    };
    let many = form(vec![widget("label", "a", [0, 0, 1, 1]); MAX_WIDGETS + 1]);
    let mut deep = widget("group", "g", [0, 0, 9, 9]);

    for _ in 0..MAX_DEPTH {
        deep = ImportedWidget {
            children: vec![deep],
            ..widget("group", "g", [0, 0, 9, 9])
        };
    }

    assert!(convert(&[many]).unwrap_err().0.contains("5000 widgets"));
    assert!(
        convert(&[form(vec![deep])])
            .unwrap_err()
            .0
            .contains("32 deep")
    );
    assert_eq!(convert(&[]).unwrap_err().0, "it holds no form");

    // Forms count too, even empty ones that all have the same name.
    let mut forms = vec![form(Vec::new()); MAX_FORMS + 1];

    assert_eq!(
        convert(&forms).unwrap_err().0,
        "it holds more than 256 forms"
    );
    forms.pop();
    assert_eq!(convert(&forms).unwrap().forms.len(), MAX_FORMS);

    let full = form(vec![widget("label", "a", [0, 0, 1, 1]); MAX_WIDGETS]);

    assert_eq!(
        convert(&[full]).unwrap().file.objects.len(),
        MAX_WIDGETS + 1
    );
}

#[test]
fn files_are_checked_before_they_are_read() {
    let dir = TempDir::new().unwrap();
    let big = dir.path().join("big.form.json");
    let other = dir.path().join("notes.txt");
    let folder = dir.path().join("folder.form.json");

    fs::File::create(&big)
        .unwrap()
        .set_len(MAX_FILE_BYTES + 1)
        .unwrap();
    fs::write(&other, "x").unwrap();
    fs::create_dir(&folder).unwrap();

    let error = |path: &Path| read_file(path).err().unwrap().0;

    assert_eq!(error(&big), "big.form.json: it is larger than 4 MB");
    assert!(error(&other).contains("it takes *.form.json"));
    assert_eq!(error(&folder), "folder.form.json: it is not a file");
    assert!(error(&dir.path().join("gone.form.json")).starts_with("gone.form.json: "));
}

#[test]
fn folders_list_the_files_a_reader_takes() {
    let dir = TempDir::new().unwrap();

    fs::create_dir_all(dir.path().join("sub/.hidden")).unwrap();

    for name in [
        "b.form.json",
        "sub/A.FORM.JSON",
        "sub/.hidden/c.form.json",
        "x.json",
    ] {
        fs::write(dir.path().join(name), LOGIN).unwrap();
    }

    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.path(), dir.path().join("sub/loop")).unwrap();

    assert_eq!(
        files_in(dir.path()).unwrap(),
        [
            dir.path().join("b.form.json"),
            dir.path().join("sub/A.FORM.JSON")
        ]
    );
}

#[test]
fn every_reader_matches_real_widgets_properties_and_events() {
    let registry = app::registry();

    assert!(file_filter().contains("*.form.json"));

    for reader in READERS {
        let table = reader.table();

        assert!(!reader.name().is_empty());

        for extension in reader.extensions() {
            assert!(reader_for(Path::new(&format!("a{extension}"))).is_some());
        }

        for row in table.widgets {
            let events = registry.all_events(row.to).unwrap();

            for event in row.events.iter().chain(table.events) {
                assert!(
                    events
                        .iter()
                        .any(|e| e.name == event.to && e.callback.is_some()),
                    "{} has no {}",
                    row.to,
                    event.to
                );
            }
        }
    }
}

/// Every type of an outline, with every property, is built as the file stores it.
#[test]
fn every_match_can_be_built() {
    let widgets = TABLE
        .widgets
        .iter()
        .map(|row| ImportedWidget {
            properties: row
                .properties
                .iter()
                .chain(TABLE.properties)
                .map(|p| ImportedProperty {
                    name: p.from.to_string(),
                    value: ImportedValue::Number(1.0),
                })
                .collect(),
            ..widget(row.from, row.from, [0, 0, 50, 20])
        })
        .collect();
    let imported = import(&[form(widgets)]);
    let mut engine: Engine<()> = Engine::new(size(640, 480), 30);

    loader::load(
        engine.widgets(),
        &app::registry(),
        ROOT_WIDGET_ID,
        &imported.file,
        "Sample",
    )
    .unwrap();
    assert_eq!(lines(&imported, Outcome::NotSupported), [""; 0]);
}

/// The window on a new project, with files to import beside it.
struct Window {
    engine: Engine<ChassisState>,
    state: ChassisState,
    dir: TempDir,
}

impl Window {
    /// Opens the window on a new project.
    fn open() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("club");

        new_project(&root, &app::registry()).unwrap();

        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());

        let mut window = Self { engine, state, dir };

        window.settle();
        window
    }

    /// Returns the project's folder.
    fn root(&self) -> PathBuf {
        self.dir.path().join("club")
    }

    /// Draws and runs a few frames.
    fn settle(&mut self) {
        let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut backend);
            self.engine.advance(Instant::now(), &mut self.state);
        }
    }

    /// Runs a command.
    fn run(&mut self, command: Command) {
        let action = self.state.action(command).unwrap();

        self.engine.trigger_action(action);
        self.settle();
    }

    /// Clicks the middle of a widget.
    fn click(&mut self, id: WidgetId) {
        let bounds = window_rect(self.engine.widgets(), id);

        self.click_at(
            bounds.x + bounds.w as i32 / 2,
            bounds.y + bounds.h as i32 / 2,
        );
    }

    /// Clicks a point.
    fn click_at(&mut self, x: i32, y: i32) {
        let position = pushrod::geometry::point(x, y);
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

    /// Presses a key.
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

    /// Chooses **File ▸ Import Form…** and an outline with some text.
    fn import(&mut self, text: &str) {
        self.import_file("login.form.json", text);
    }

    /// Chooses **File ▸ Import Form…** and a file with a name and some text.
    fn import_file(&mut self, name: &str, text: &str) {
        fs::write(self.dir.path().join(name), text).unwrap();
        self.state.folder = self.dir.path().to_path_buf();
        self.run(Command::ImportForm);

        let chooser = self.engine.widgets().top_modal().expect("the file chooser");
        let parts = self
            .engine
            .widgets()
            .get_as::<FileChooser>(chooser)
            .unwrap()
            .typed_parts();

        self.engine
            .widgets()
            .get_as_mut::<TextField>(parts.name)
            .unwrap()
            .set_text(name);
        self.click(parts.buttons[0]);
    }

    /// Returns the names of the project's forms.
    fn forms(&self) -> Vec<String> {
        let file = self.state.resources.as_ref().unwrap();

        file.forms.iter().map(|f| f.name.clone()).collect()
    }

    /// Returns what the dialog's message says.
    fn message(&mut self) -> String {
        let id = self.state.ids.import.message;

        self.engine.widgets().get_as::<Text>(id).unwrap().get_text()
    }

    /// Returns the Code tab's text.
    fn code(&self) -> String {
        self.state.code.buffer().unwrap().text.clone()
    }
}

#[test]
fn the_dialog_previews_the_form_with_the_report() {
    let mut window = Window::open();
    let ids = window.state.ids.import;

    window.import(LOGIN);
    assert_eq!(window.engine.widgets().top_modal(), Some(ids.root));
    assert_eq!(
        window.message(),
        "login.form.json: 5 brought across, 1 changed, 4 not supported"
    );
    assert_eq!(window.forms(), ["MainWindow"], "nothing is imported yet");

    let widgets = window.engine.widgets();
    let content = widgets.get_as::<Container>(ids.preview).unwrap().content();
    let form = widgets.children_of(content)[0];

    assert_eq!(widgets.get(form).unwrap().get_size(), size(320, 224));
    assert_eq!(widgets.children_of(form).len(), 5);

    // A line of the report: heading, 5 brought, heading, 1 changed, heading, then the clock.
    let bounds = window_rect(widgets, ids.report);

    window.click_at(bounds.x + 40, bounds.y + 9 * 20 + 11);
    assert_eq!(
        window.message(),
        "Clock1: clock has no match in Pushrod; a labelled placeholder is in its place"
    );

    // The preview's widgets take no clicks: the check box stays checked, the dialog open.
    let widgets = window.engine.widgets();
    let button = *widgets.children_of(form).last().unwrap();

    window.click(button);
    assert_eq!(window.engine.widgets().top_modal(), Some(ids.root));

    window.press(Key::Escape);
    assert_eq!(window.engine.widgets().top_modal(), None);
    assert!(window.engine.widgets().children_of(content).is_empty());
    assert_eq!(window.forms(), ["MainWindow"]);
    assert!(!window.state.can_undo);
}

/// Acceptance: import is one undo step.
#[test]
fn importing_is_one_undo_step() {
    let mut window = Window::open();

    window.import(LOGIN);
    window.press(Key::Return);
    assert_eq!(window.engine.widgets().top_modal(), None);
    assert_eq!(window.forms(), ["MainWindow", "Login"]);
    assert_eq!(window.state.status.form.as_ref().unwrap().name, "Login");
    assert!(window.code().contains("on_sign_in_clicked"));
    assert!(window.state.message.contains("Suggest a Layout"));

    window.run(Command::Undo);
    assert_eq!(window.forms(), ["MainWindow"]);
    assert!(!window.state.can_undo, "one undo takes it all back");

    // Another form gets the same ID, and none of the code.
    let file = window.state.resources.clone().unwrap();

    assert!(chassis::code::view::edits(&window.state.code).is_empty());
    assert_eq!(file.forms.len(), 1);

    window.run(Command::Redo);
    assert_eq!(window.forms(), ["MainWindow", "Login"]);

    let state = &mut window.state;

    app::open_resource(
        state,
        &mut window.engine,
        chassis::project::resources::ResourceKind::Forms,
        "Login",
    );
    assert!(window.code().contains("on_sign_in_clicked"));

    // It saves, handlers and wiring included.
    window.run(Command::Save);

    let root = window.root();
    let handlers = fs::read_to_string(root.join("src/forms/login.rs")).unwrap();
    let wiring = fs::read_to_string(root.join("src/generated/login_wiring.rs")).unwrap();

    assert!(handlers.contains("warn(\"Name?\")"));
    assert!(wiring.contains("on_sign_in_clicked"));
    assert!(chassis::cli::check(&open_project(&root).unwrap(), &app::registry()).is_empty());
}

/// Acceptance: damaged files give a message, never a crash.
#[test]
fn a_damaged_file_is_an_alert() {
    let mut window = Window::open();

    window.import(&LOGIN[..200]);

    let alert = window.engine.widgets().top_modal().expect("an alert");

    assert!(window.engine.widgets().get_as::<Alert>(alert).is_some());
    assert!(
        window
            .state
            .message
            .starts_with("The form could not be imported: login.form.json: it is damaged: "),
        "{}",
        window.state.message
    );
    assert_eq!(window.forms(), ["MainWindow"]);
    assert!(!window.state.can_undo);
}

#[test]
fn the_preview_follows_the_report_to_another_form() {
    let mut window = Window::open();
    let ids = window.state.ids.import;

    window.import(
        r#"{"forms": [{"name": "One", "width": 100, "height": 50},
                      {"name": "Two", "width": 200, "height": 60}]}"#,
    );

    let content = window
        .engine
        .widgets()
        .get_as::<Container>(ids.preview)
        .unwrap()
        .content();
    let list = window_rect(window.engine.widgets(), ids.report);

    // The heading, One, then Two.
    window.click_at(list.x + 40, list.y + 2 * 20 + 11);
    assert_eq!(window.message(), "Two: the form");

    let shown = window.engine.widgets().children_of(content).to_vec();

    assert_eq!(shown.len(), 1);
    assert_eq!(
        window.engine.widgets().get(shown[0]).unwrap().get_size(),
        size(200, 60)
    );
    assert!(
        window
            .engine
            .widgets()
            .get_as::<ListView>(ids.report)
            .is_some()
    );
}

/// Loads a form, lays it out, and returns where each named widget is on the form.
fn places(file: &FormFile, names: &[&str]) -> Vec<Rect> {
    let mut engine: Engine<()> = Engine::new(size(800, 600), 30);
    let handle = loader::load(
        engine.widgets(),
        &app::registry(),
        ROOT_WIDGET_ID,
        file,
        &file.forms[0].name,
    )
    .unwrap();
    let mut backend = HeadlessBackend::new(size(800, 600));

    for _ in 0..4 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), &mut ());
    }

    names
        .iter()
        .map(|name| {
            let id = handle.id(number(file, name)).unwrap();

            window_rect(engine.widgets(), id)
        })
        .collect()
}

/// Every widget is within a few pixels of where it was.
#[test]
fn a_suggested_layout_keeps_widgets_near_their_place() {
    let imported = import_outline(LOGIN);
    let root = imported.file.forms[0].root;
    let after = suggest(&imported.file, root).unwrap();
    let names = ["UserLabel", "UserName", "Remember", "Clock1", "Sign_In"];

    after.validate().unwrap();
    assert_eq!(kind_of(&imported.file, root), LayoutKind::None);
    assert_eq!(kind_of(&after, root), LayoutKind::Column);

    for ((name, old), new) in names
        .iter()
        .zip(places(&imported.file, &names))
        .zip(places(&after, &names))
    {
        assert!(
            old.x.abs_diff(new.x) <= 4 && old.y.abs_diff(new.y) <= 4,
            "{name}: {old:?} is now {new:?}"
        );
        assert_eq!((old.w, old.h), (new.w, new.h), "{name}");
    }
}

#[test]
fn no_layout_is_suggested_where_widgets_overlap() {
    let suggest_for = |widgets: Vec<ImportedWidget>| {
        let imported = import(&[form(widgets)]);

        suggest(&imported.file, imported.file.forms[0].root)
    };

    assert_eq!(
        suggest_for(vec![
            widget("label", "A", [0, 0, 50, 50]),
            widget("label", "B", [25, 25, 50, 50]),
        ])
        .unwrap_err(),
        "A and B overlap: move them apart first"
    );
    assert_eq!(
        suggest_for(vec![widget("label", "A", [0, 0, 50, 50])]).unwrap_err(),
        "A layout needs two widgets or more"
    );

    // A staircase of rows inside columns inside rows is refused before it is too deep.
    let mut stairs = Vec::new();
    let mut area = [0, 0, 4000, 4000];

    for n in 0..30 {
        if n % 2 == 0 {
            stairs.push(widget("label", "s", [area[0], area[1], area[2], 40]));
            area = [area[0], area[1] + 50, area[2], area[3] - 50];
        } else {
            stairs.push(widget("label", "s", [area[0], area[1], 40, area[3]]));
            area = [area[0] + 50, area[1], area[2] - 50, area[3]];
        }
    }

    assert!(suggest_for(stairs).is_err());
}

#[test]
fn suggest_a_layout_is_one_undo_step() {
    let mut window = Window::open();

    window.import(LOGIN);
    window.press(Key::Return);

    let before = window.state.resources.clone();

    window.run(Command::SuggestLayout);

    let file = window.state.resources.clone().unwrap();
    let root = file.form("Login").unwrap().root;

    assert_eq!(kind_of(&file, root), LayoutKind::Column);
    assert!(window.state.message.starts_with("Login is in rows"));

    // Asked again, it says why it does nothing.
    window.run(Command::SuggestLayout);
    assert!(window.state.message.contains("has a layout already"));

    window.run(Command::Undo);
    assert_eq!(window.state.resources, before);
}

/// Hidden widgets, such as the pages of a page control behind the first, stay so in the preview.
#[test]
fn the_preview_hides_what_the_form_hides() {
    let mut window = Window::open();
    let ids = window.state.ids.import;

    window.import_file(
        "pages.dfm",
        "object Form1: TForm1\n  ClientHeight = 100\n  ClientWidth = 200\n  \
         object Label1: TLabel\n    Width = 80\n    Height = 20\n    Caption = 'Shown'\n  end\n  \
         object Label2: TLabel\n    Width = 80\n    Height = 20\n    Caption = 'Not'\n    \
         Visible = False\n  end\nend\n",
    );

    let widgets = window.engine.widgets();
    let content = widgets.get_as::<Container>(ids.preview).unwrap().content();
    let form = widgets.children_of(content)[0];
    let mut labels: Vec<_> = widgets
        .children_of(form)
        .iter()
        .map(|id| {
            let label = widgets.get_as::<Text>(*id).unwrap();

            (label.get_text(), pushrod::widget::Widget::is_hidden(label))
        })
        .collect();

    labels.sort();
    assert_eq!(
        labels,
        [("Not".to_string(), true), ("Shown".to_string(), false)]
    );
}
