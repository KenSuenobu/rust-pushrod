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

//! Tests for code intelligence in the Code tab: Chassis without rust-analyzer, and the
//! server's answers shown in the editor, driven headless.

// The stand-in server is a shell script, so the tests that use it, and what only they need, are for Unix.
#![cfg_attr(not(unix), allow(dead_code, unused_imports))]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::code::intelligence;
use chassis::code::lsp::{LspEvent, ServerDiagnostic, Severity, file_uri};
use chassis::editor_tabs::EditorTab;
use chassis::project::{new_project, open_project, save_project};
use chassis_code_editor::{CodeEditor, CompletionItem, DecorationKind, InfoKind};
use lsp_types::Position;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::size;
use pushrod::input::{InputEvent, Key, Modifiers};
use tempfile::TempDir;

/// The handler file of the form.
const SOURCE: &str = "//! The handlers of the form.
//! Write code inside the function bodies.

pub fn on_ok_button_clicked(state: &mut crate::AppState) {
    state.save();
}
";

/// The form's handler file.
const FILE: &str = "src/forms/main_window.rs";

/// Creates a project with an OK button on `MainWindow` and [`SOURCE`] as its handler file.
fn sample(dir: &Path) -> PathBuf {
    let root = dir.join("sample-app");
    let mut project = new_project(&root, &app::registry()).unwrap();
    let mut file = project.resource_file().unwrap().clone();
    let mut button = ObjectRecord::new("pushrod.button");

    (button.width, button.height) = (90, 28);
    button
        .properties
        .push(Property::named("text", FormValue::Text("OK".to_string())));
    assert_eq!(file.add_object(Some(0), button), 1);
    file.add_symbol(SymbolKind::Id, 1, "OkButton");
    save_project(&mut project, file, &app::registry()).unwrap();
    fs::write(root.join(FILE), SOURCE).unwrap();
    root
}

/// The window with the sample project open in the Code tab.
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
    /// Opens the sample project in the Code tab, with `program` as the language server.
    fn new(program: Option<&str>) -> Self {
        let dir = TempDir::new().unwrap();
        let root = sample(dir.path());
        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        state.intelligence.program = program.map(PathBuf::from);
        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());

        let mut fixture = Self {
            _dir: dir,
            root,
            engine,
            state,
        };

        fixture.settle();
        fixture.press(Key::F(12), Modifiers::empty());
        assert_eq!(fixture.state.editor.active(), EditorTab::Code);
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

    /// Types text.
    fn type_text(&mut self, text: &str) {
        self.engine
            .dispatch(InputEvent::Text(text.to_string()), &mut self.state);
        self.settle();
    }

    /// The code editor.
    fn editor(&mut self) -> &mut CodeEditor {
        let id = self.state.ids.code;

        self.engine.widgets().get_as_mut::<CodeEditor>(id).unwrap()
    }

    /// Puts the caret after some text.
    fn caret_after(&mut self, text: &str) {
        let at = self.editor().text().find(text).unwrap() + text.len();

        self.editor().set_caret(at);
        self.settle();
    }

    /// The handler file's URI, as the server knows it.
    fn uri(&self) -> String {
        file_uri(&self.root.join(FILE))
    }

    /// Applies an event as if the server had sent it.
    fn server_says(&mut self, event: LspEvent) {
        intelligence::handle(&mut self.state, &mut self.engine, &event);
        self.settle();
    }
}

impl Drop for Fixture {
    /// Stops the stand-in server, if one runs.
    fn drop(&mut self) {
        self.state.intelligence.shutdown();
    }
}

#[test]
fn code_intelligence_is_off_unless_a_program_is_set() {
    let f = Fixture::new(None);

    assert!(!f.state.intelligence.is_running());
    assert_eq!(f.state.intelligence.unavailable(), None);
}

#[test]
fn chassis_works_when_rust_analyzer_is_absent() {
    let mut f = Fixture::new(Some("chassis-test-no-such-rust-analyzer"));

    assert!(!f.state.intelligence.is_running());
    assert!(
        f.state
            .intelligence
            .unavailable()
            .is_some_and(|reason| reason.contains("not found")),
        "{:?}",
        f.state.intelligence.unavailable()
    );

    // The code is edited as before, and asking for completions does nothing.
    f.caret_after("state.save();");
    f.type_text(" state.");
    f.press(Key::Char(' '), Modifiers::CTRL);
    assert!(f.editor().text().contains("state.save(); state."));
    assert!(f.editor().completions().is_empty());
    assert!(f.state.status.modified);
}

/// A stand-in server: `cat` sends every message back, so `initialize` comes back as a request
/// whose empty answer comes back as its result, and the server is ready.
#[cfg(unix)]
fn echo_server() -> Fixture {
    let mut f = Fixture::new(Some("cat"));

    assert!(f.state.intelligence.is_running());

    // Let the reader thread read the echoes.
    for _ in 0..50 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        f.settle();
    }

    f
}

#[cfg(unix)]
#[test]
fn errors_and_warnings_are_drawn_in_the_editor() {
    let mut f = echo_server();
    let uri = f.uri();

    f.server_says(LspEvent::Diagnostics {
        uri: uri.clone(),
        diagnostics: vec![
            ServerDiagnostic {
                start: Position::new(4, 10),
                end: Position::new(4, 14),
                severity: Severity::Error,
                message: "no method named `save`".into(),
            },
            ServerDiagnostic {
                start: Position::new(3, 28),
                end: Position::new(3, 33),
                severity: Severity::Warning,
                message: "unused variable: `state`".into(),
            },
        ],
    });

    let text = f.editor().text();
    let kinds: Vec<(DecorationKind, String)> = f
        .editor()
        .decorations()
        .iter()
        .map(|decoration| (decoration.kind, text[decoration.range.clone()].to_string()))
        .collect();

    assert_eq!(
        kinds,
        vec![
            (DecorationKind::ErrorUnderline, "save".to_string()),
            (DecorationKind::ErrorMarker, "save".to_string()),
            (DecorationKind::WarningUnderline, "state".to_string()),
            (DecorationKind::WarningMarker, "state".to_string()),
        ]
    );

    // Hover text over the error starts with its message.
    let save = text.find("save").unwrap() + 1;

    f.server_says(LspEvent::Hover {
        uri: uri.clone(),
        offset: save,
        text: "fn save(&mut self)".into(),
    });
    assert_eq!(
        f.editor().info(),
        Some((
            "no method named `save`\nfn save(&mut self)",
            InfoKind::Hover
        ))
    );

    // Reported again with none: the underlines go.
    f.server_says(LspEvent::Diagnostics {
        uri,
        diagnostics: Vec::new(),
    });
    assert!(f.editor().decorations().is_empty());
}

#[cfg(unix)]
#[test]
fn completions_and_signatures_open_in_the_editor() {
    let mut f = echo_server();
    let uri = f.uri();

    f.caret_after("state.save();");
    f.type_text(" state.");

    let offset = f.editor().editor().selection().caret();

    f.server_says(LspEvent::Completion {
        uri: uri.clone(),
        offset,
        items: vec![CompletionItem::new("save"), CompletionItem::new("close")],
    });
    assert_eq!(f.editor().completions().len(), 2);

    f.press(Key::Down, Modifiers::empty());
    f.press(Key::Return, Modifiers::empty());
    assert!(f.editor().text().contains("state.save(); state.close"));

    // An answer about another file is not shown.
    f.server_says(LspEvent::Signature {
        uri: "file:///elsewhere.rs".into(),
        offset,
        text: "fn other()".into(),
    });
    assert_eq!(f.editor().info(), None);

    f.type_text("(");

    let offset = f.editor().editor().selection().caret();

    f.server_says(LspEvent::Signature {
        uri,
        offset,
        text: "fn close(&mut self)".into(),
    });
    assert_eq!(
        f.editor().info(),
        Some(("fn close(&mut self)", InfoKind::Signature))
    );
}
