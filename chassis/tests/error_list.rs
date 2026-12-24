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

//! Tests for the error list: reading Cargo's errors, listing them above the output panel's
//! lines, opening them in the Code tab, and marking handlers' events, driven headless.

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::build::errors::{self, CompileError, ErrorEntry};
use chassis::code::view;
use chassis::editor_tabs::EditorTab;
use chassis::inspector::events::{self, EventRow};
use chassis::output_panel::{self, ERRORS_H, HEADER_H, OutputLayout};
use chassis::project::{new_project, open_project, save_project};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::layout::{ChildInfo, Layout, LayoutParams, SizeHint};
use pushrod::widget::WidgetId;
use pushrod_widgets::list_view::{DEFAULT_ROW_HEIGHT, ListModel, ListView, VecModel};
use pushrod_widgets::text::Text;
use tempfile::TempDir;

/// The form's handler file.
const FILE: &str = "src/forms/main_window.rs";

/// The handler file: the OK button's handler, with an error on line 5, and a helper of the
/// developer's own, with an error on line 9.
const SOURCE: &str = "//! The handlers of the form.
//! Write code inside the function bodies.

pub fn on_ok_button_clicked(state: &mut crate::AppState) {
    let total: u32 = \"three\";
}

fn helper() {
    missing();
}
";

/// The OK button's object.
const OK: u32 = 1;

/// A line of `cargo build --message-format=json` with one error.
fn cargo_error(file: &str, line: usize, column: usize, level: &str) -> String {
    format!(
        concat!(
            r#"{{"reason":"compiler-message","package_id":"hello 0.1.0","#,
            r#""manifest_path":"/tmp/hello/Cargo.toml","message":{{"rendered":"error[E0308]: "#,
            r#"mismatched types\n --> {file}:{line}:{column}\n","code":{{"code":"E0308","#,
            r#""explanation":null}},"level":"{level}","message":"mismatched types","#,
            r#""spans":[{{"file_name":"{file}","line_start":{line},"line_end":{line},"#,
            r#""column_start":{column},"column_end":30,"is_primary":true,"label":null}}],"#,
            r#""children":[]}}}}"#
        ),
        file = file,
        line = line,
        column = column,
        level = level
    )
}

/// An error at a place.
fn error_at(file: &str, line: usize, column: usize) -> CompileError {
    CompileError {
        file: PathBuf::from(file),
        line,
        column,
        code: Some("E0308".to_string()),
        message: "mismatched types".to_string(),
    }
}

#[test]
fn an_error_is_read_from_cargos_json() {
    let error = errors::parse_error(&cargo_error("src/main.rs", 2, 22, "error")).unwrap();

    assert_eq!(error, error_at("src/main.rs", 2, 22));
    assert_eq!(
        error.text(),
        "src/main.rs:2:22  error[E0308]: mismatched types"
    );
}

#[test]
fn warnings_text_and_errors_without_a_place_are_not_listed() {
    assert_eq!(
        errors::parse_error(&cargo_error("src/main.rs", 2, 22, "warning")),
        None
    );
    assert_eq!(errors::parse_error("   Compiling hello v0.1.0"), None);
    assert_eq!(
        errors::parse_error(
            r#"{"reason":"compiler-message","message":{"level":"error","message":"aborting due to 1 previous error","spans":[],"code":null}}"#
        ),
        None
    );
    assert_eq!(
        errors::parse_error(r#"{"reason":"build-finished","success":false}"#),
        None
    );
}

#[test]
fn an_error_with_no_code_and_no_primary_span_uses_the_first() {
    let line = r#"{"reason":"compiler-message","message":{"level":"error","message":"linking failed\nmore","code":null,"spans":[{"file_name":"src/lib.rs","line_start":7,"column_start":3,"is_primary":false}]}}"#;
    let error = errors::parse_error(line).unwrap();

    assert_eq!(error.code, None);
    assert_eq!(error.message, "linking failed");
    assert_eq!(error.text(), "src/lib.rs:7:3  error: linking failed");
}

#[test]
fn the_caption_counts_the_errors() {
    assert_eq!(errors::caption(0), "OUTPUT");
    assert_eq!(errors::caption(1), "OUTPUT · 1 error");
    assert_eq!(errors::caption(3), "OUTPUT · 3 errors");
}

#[test]
fn errors_are_counted_by_handler_of_one_form() {
    let entry = |form, handler: Option<&str>| ErrorEntry {
        error: error_at(FILE, 5, 1),
        form,
        handler: handler.map(str::to_string),
    };
    let entries = [
        entry(Some(1), Some("on_ok_button_clicked")),
        entry(Some(1), Some("on_ok_button_clicked")),
        entry(Some(1), None),
        entry(Some(2), Some("on_cancel_button_clicked")),
        entry(None, None),
    ];
    let counts = errors::handler_errors(&entries, 1);

    assert_eq!(counts.len(), 1);
    assert_eq!(counts["on_ok_button_clicked"], 2);
}

#[test]
fn an_offset_is_found_from_a_line_and_a_column() {
    let text = "fn a() {}\r\nlet é = 1;\nlast";

    assert_eq!(view::offset_at(text, 1, 1), 0);
    assert_eq!(view::offset_at(text, 1, 4), 3);
    // Columns count characters: `=` comes after the two-byte `é`.
    assert_eq!(&text[view::offset_at(text, 2, 7)..][..1], "=");
    // Past the end of a line: the line's end, before its `\r\n`.
    assert_eq!(view::offset_at(text, 1, 99), 9);
    assert_eq!(view::offset_at(text, 3, 2), text.len() - 3);
    assert_eq!(view::offset_at(text, 9, 1), text.len());
}

#[test]
fn an_event_with_errors_is_marked() {
    let row = |errors| EventRow {
        event: "Clicked".to_string(),
        handler: "on_ok_button_clicked".to_string(),
        has_code: true,
        errors,
        note: String::new(),
        takes_action: false,
    };

    assert_eq!(row(0).text(), "•  Clicked   on_ok_button_clicked");
    assert_eq!(
        row(1).text(),
        format!(
            "{}  Clicked   on_ok_button_clicked   1 error",
            events::ERROR_MARK
        )
    );
    assert_eq!(
        row(2).text(),
        "!  Clicked   on_ok_button_clicked   2 errors"
    );
}

#[test]
fn the_layout_makes_room_for_the_error_list_only_while_it_shows() {
    let child = |n| ChildInfo {
        id: n,
        hint: SizeHint::new(size(0, 0), size(0, 0), size(0, 0)),
        params: LayoutParams::default(),
    };
    let bounds = Rect::new(0, 0, 600, 400);
    let without = OutputLayout.arrange(&[child(1), child(2), child(3)], bounds);
    let with = OutputLayout.arrange(&[child(1), child(2), child(3), child(4)], bounds);

    assert_eq!(
        without[2],
        Rect::new(0, HEADER_H as i32, 600, 400 - HEADER_H)
    );
    assert_eq!(with[2], Rect::new(0, HEADER_H as i32, 600, ERRORS_H));
    assert_eq!(
        with[3],
        Rect::new(
            0,
            (HEADER_H + ERRORS_H) as i32,
            600,
            400 - HEADER_H - ERRORS_H
        )
    );

    // A short panel gives the list half of the space under the header.
    let short = OutputLayout.arrange(
        &[child(1), child(2), child(3), child(4)],
        Rect::new(0, 0, 600, HEADER_H + 60),
    );

    assert_eq!(short[2].h, 30);
    assert_eq!(short[3].h, 30);
}

/// The window with a project whose handler file is [`SOURCE`].
struct Fixture {
    /// Keeps the project's folder.
    _dir: TempDir,
    /// The engine.
    engine: Engine<ChassisState>,
    /// The application state.
    state: ChassisState,
}

impl Fixture {
    /// Opens a project with an OK and a Cancel button on its form.
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("sample-app");
        let mut project = new_project(&root, &app::registry()).unwrap();
        let mut file = project.resource_file().unwrap().clone();

        for (number, name) in (1u32..).zip(["OkButton", "CancelButton"]) {
            let mut widget = ObjectRecord::new("pushrod.button");

            (widget.x, widget.y) = (20, 44 * number as i32);
            (widget.width, widget.height) = (120, 36);
            widget
                .properties
                .push(Property::named("text", FormValue::Text(name.to_string())));
            assert_eq!(file.add_object(Some(0), widget), number);
            file.add_symbol(SymbolKind::Id, number, name);
        }

        save_project(&mut project, file, &app::registry()).unwrap();
        fs::write(root.join(FILE), SOURCE).unwrap();

        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());

        let mut fixture = Self {
            _dir: dir,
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

    /// Hands errors to the window, as a failed build does.
    fn receive(&mut self, list: &[CompileError]) {
        errors::receive(&mut self.state, &mut self.engine, list);
        output_panel::show(
            self.engine.widgets(),
            &self.state.ids.workspace.clone(),
            true,
        );
        self.settle();
    }

    /// The rows of a list of text.
    fn rows(&mut self, list: WidgetId) -> Vec<String> {
        let list = self.engine.widgets().get_as::<ListView>(list).unwrap();
        let model = list.model::<VecModel>().unwrap();

        (0..model.len()).map(|i| model.item(i)).collect()
    }

    /// Whether a widget is hidden.
    fn hidden(&mut self, id: WidgetId) -> bool {
        self.engine.widgets().get(id).unwrap().is_hidden()
    }

    /// The output panel's caption.
    fn caption(&mut self) -> String {
        let id = self.state.ids.output.caption;

        self.engine.widgets().get_as::<Text>(id).unwrap().get_text()
    }

    /// Clicks a row of the error list with the mouse.
    fn click_error(&mut self, row: usize) {
        let id = self.state.ids.output.errors;
        let origin = self.engine.widgets().absolute_origin(id);
        let y = row as u32 * DEFAULT_ROW_HEIGHT + DEFAULT_ROW_HEIGHT / 2;
        let position = point(origin.x + 20, origin.y + y as i32);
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

    /// The caret's line and column in the Code tab, from 1.
    fn caret(&self) -> (usize, usize) {
        let caret = self.state.editor.views().unwrap().code.caret;

        (caret.line, caret.column)
    }

    /// Selects one widget on the surface.
    fn select(&mut self, object: u32) {
        let id = self.state.designer.form().unwrap().id(object).unwrap();

        assert!(self.engine.widgets().set_design_selection(&[id]));
        self.settle();
    }
}

#[test]
fn the_list_is_hidden_until_a_build_reports_errors() {
    let mut f = Fixture::new();
    let list = f.state.ids.output.errors;

    assert!(f.hidden(list));
    assert_eq!(f.caption(), "OUTPUT");

    f.receive(&[error_at(FILE, 5, 22), error_at("src/main.rs", 3, 1)]);

    assert!(!f.hidden(list));
    assert_eq!(f.caption(), "OUTPUT · 2 errors");
    assert_eq!(
        f.rows(list),
        [
            format!("{FILE}:5:22  error[E0308]: mismatched types"),
            "src/main.rs:3:1  error[E0308]: mismatched types".to_string(),
        ]
    );

    errors::clear(&mut f.state, &mut f.engine);
    f.settle();

    assert!(f.hidden(list));
    assert!(f.rows(list).is_empty());
    assert_eq!(f.caption(), "OUTPUT");
}

#[test]
fn errors_are_matched_to_their_form_and_handler() {
    let mut f = Fixture::new();

    f.receive(&[
        error_at(FILE, 5, 22),
        error_at(FILE, 9, 5),
        error_at("src/main.rs", 3, 1),
    ]);

    let form = f.state.resources.as_ref().unwrap().forms[0].id;
    let entries = &f.state.build.errors;

    assert_eq!(entries[0].form, Some(form));
    assert_eq!(entries[0].handler.as_deref(), Some("on_ok_button_clicked"));
    // The helper is the developer's own, not a widget's handler.
    assert_eq!(entries[1].form, Some(form));
    assert_eq!(entries[1].handler, None);
    assert_eq!(entries[2].form, None);
    assert_eq!(entries[2].handler, None);
}

#[test]
fn an_absolute_path_is_matched_too() {
    let mut f = Fixture::new();
    let root = f.state.project.as_ref().unwrap().root().to_path_buf();
    let absolute = root.join(FILE);

    f.receive(&[error_at(absolute.to_str().unwrap(), 5, 22)]);

    assert_eq!(
        f.state.build.errors[0].handler.as_deref(),
        Some("on_ok_button_clicked")
    );
}

#[test]
fn clicking_an_error_opens_the_code_tab_at_its_line() {
    let mut f = Fixture::new();

    assert_eq!(f.state.editor.active(), EditorTab::Designer);

    f.receive(&[error_at("src/main.rs", 3, 1), error_at(FILE, 5, 22)]);
    f.click_error(1);

    assert_eq!(f.state.editor.active(), EditorTab::Code);
    assert_eq!(f.caret(), (5, 22));
    assert_eq!(
        f.state.message,
        format!("{FILE}:5:22  error[E0308]: mismatched types")
    );
    // The caret is in the OK button's handler, so the button is selected.
    let ok = f.state.designer.form().unwrap().id(OK).unwrap();

    assert_eq!(f.engine.widgets().design_selection(), [ok]);
}

#[test]
fn an_error_outside_the_handler_files_is_named_in_the_status_bar() {
    let mut f = Fixture::new();

    f.receive(&[error_at("src/main.rs", 3, 1)]);
    f.click_error(0);

    assert_eq!(f.state.editor.active(), EditorTab::Designer);
    assert_eq!(
        f.state.message,
        "src/main.rs:3 is not a form's code: open it in your editor"
    );
    assert!(!errors::open(&mut f.state, &mut f.engine, 7));
}

#[test]
fn handler_errors_are_marked_in_the_events_list() {
    let mut f = Fixture::new();

    f.receive(&[error_at(FILE, 5, 22), error_at(FILE, 4, 1)]);
    f.select(OK);

    let rows = f.rows(f.state.ids.inspector.event_list);
    let marked: Vec<_> = rows
        .iter()
        .filter(|row| row.starts_with(events::ERROR_MARK))
        .collect();

    assert_eq!(
        marked,
        ["!  Clicked   on_ok_button_clicked   2 errors"],
        "{rows:?}"
    );

    // A new Run takes the marks away.
    errors::clear(&mut f.state, &mut f.engine);
    f.settle();

    let rows = f.rows(f.state.ids.inspector.event_list);

    assert!(rows.iter().any(|row| row.starts_with(events::DOT)));
    assert!(!rows.iter().any(|row| row.starts_with(events::ERROR_MARK)));
}
