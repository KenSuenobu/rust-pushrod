// Path Field Tests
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

//! Tests the path field through the engine, as a user drives it: by typing, browsing, and
//! dropping.

use std::path::{Path, PathBuf};
use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::dnd::{DragPayload, DragSource};
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{VisualState, Widget, WidgetId};
use pushrod_extra_widgets::path_field::{PathField, PathFieldCallbacks, PathKind};
use pushrod_widgets::button::Button;
use pushrod_widgets::file_chooser::{FileChooser, FileChooserMode};
use pushrod_widgets::text_field::TextField;

/// What the callbacks saw, in order.
type Log = Vec<PathBuf>;

/// A folder of its own, holding `notes/`, `projects/`, and `report.txt`, removed afterwards.
struct Sandbox(PathBuf);

impl Sandbox {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("pushrod-path-field-{}-{name}", std::process::id()));

        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("notes")).unwrap();
        std::fs::create_dir_all(root.join("projects")).unwrap();
        std::fs::write(root.join("report.txt"), "").unwrap();

        // As the chooser answers: with links resolved.
        Self(std::fs::canonicalize(root).unwrap())
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// An engine with one path field at 50, 12, and another field to move the focus to.
struct Harness {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    path: WidgetId,
}

impl Harness {
    fn new(field: PathField) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(600, 420), 30);
        let path = engine.add_widget(field.at(50, 12));

        engine.add_widget(TextField::new().at(400, 12).size(60, 24));
        engine.on_path_change(path, |log: &mut Log, _ui, _id, path| log.push(path));

        let mut harness = Self {
            engine,
            backend: HeadlessBackend::new(size(600, 420)),
            log: Log::new(),
            path,
        };

        harness.frame();
        harness
    }

    fn frame(&mut self) {
        for _ in 0..4 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.log);
        }
    }

    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    fn click(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    fn key(&mut self, key: Key) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
    }

    fn typed(&mut self, text: &str) {
        for c in text.chars() {
            self.send(InputEvent::Text(c.to_string()));
        }
    }

    /// Clicks in the field and puts the caret at its end.
    fn focus_field(&mut self) {
        self.click(point(100, 24));
        self.key(Key::End);
    }

    fn browse(&mut self) {
        self.click(point(50 + 229, 24));
    }

    fn drop_files(&mut self, position: Point, paths: Vec<PathBuf>) {
        self.send(InputEvent::FilesDropped { position, paths });
    }

    fn part(&mut self, name: &str) -> WidgetId {
        self.engine.widgets().part(self.path, name).unwrap()
    }

    fn text(&mut self) -> String {
        let id = self.part("field");

        self.engine
            .widgets()
            .get_as::<TextField>(id)
            .unwrap()
            .text()
    }

    fn field(&mut self) -> &PathField {
        self.engine
            .widgets()
            .get_as::<PathField>(self.path)
            .unwrap()
    }

    fn chooser(&mut self) -> Option<&FileChooser> {
        let id = self.engine.widgets().top_modal()?;

        self.engine.widgets().get_as::<FileChooser>(id)
    }

    fn button_pressed(&mut self) -> bool {
        let id = self.part("button");

        self.engine
            .widgets()
            .get(id)
            .unwrap()
            .state()
            .contains(VisualState::PRESSED)
    }
}

fn text_of(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[test]
fn a_typed_path_is_shown_and_announced() {
    let mut h = Harness::new(PathField::new());

    h.focus_field();
    h.typed("ab");

    assert_eq!(h.text(), "ab");
    assert_eq!(h.field().get_path(), Path::new("ab"));
    assert_eq!(h.log, [PathBuf::from("a"), PathBuf::from("ab")]);
}

#[test]
fn a_path_set_from_code_is_shown_without_an_event() {
    let mut h = Harness::new(PathField::new().path("start"));

    assert_eq!(h.text(), "start");

    let id = h.path;

    h.engine
        .widgets()
        .get_as_mut::<PathField>(id)
        .unwrap()
        .set_path("other");
    h.frame();

    assert_eq!(h.text(), "other");
    assert!(h.log.is_empty());
}

#[test]
fn browse_opens_the_chooser_at_the_current_path() {
    let sandbox = Sandbox::new("start");

    for (kind, mode) in [
        (PathKind::Open, FileChooserMode::Open),
        (PathKind::Save, FileChooserMode::Save),
        (PathKind::Folder, FileChooserMode::Folder),
    ] {
        let start = match kind {
            PathKind::Folder => sandbox.0.clone(),
            _ => sandbox.join("report.txt"),
        };
        let mut h = Harness::new(PathField::new().kind(kind).path(start));

        h.browse();

        let chooser = h.chooser().expect("the chooser is open");

        assert_eq!(chooser.mode(), mode);
        assert_eq!(chooser.folder(), sandbox.0);
        assert!(h.button_pressed());
    }
}

#[test]
fn a_chosen_file_fills_the_field_and_cancel_keeps_it() {
    let sandbox = Sandbox::new("choose");
    let file = sandbox.join("report.txt");
    let mut h = Harness::new(PathField::new().path(file.clone()));

    h.browse();
    h.key(Key::Escape);

    assert!(h.chooser().is_none());
    assert!(!h.button_pressed());
    assert!(h.log.is_empty());

    let id = h.path;

    h.engine
        .widgets()
        .get_as_mut::<PathField>(id)
        .unwrap()
        .set_path(sandbox.join("gone.txt"));
    h.frame();
    h.browse();

    // Name the file that is there, and press Return.
    let chooser = h.engine.widgets().top_modal().unwrap();
    let name = h.engine.widgets().part(chooser, "name").unwrap();

    h.engine
        .widgets()
        .get_as_mut::<TextField>(name)
        .unwrap()
        .set_text("report.txt");
    h.key(Key::Return);

    assert!(h.chooser().is_none());
    assert_eq!(h.text(), text_of(&file));
    assert_eq!(h.log, [file]);
}

#[test]
fn a_folder_field_takes_the_folder_the_chooser_lists() {
    let sandbox = Sandbox::new("folder");
    let mut h = Harness::new(
        PathField::new()
            .kind(PathKind::Folder)
            .path(sandbox.join("nope")),
    );

    h.browse();

    let listed: Vec<String> = h
        .chooser()
        .unwrap()
        .entries()
        .iter()
        .map(|entry| entry.name.clone())
        .collect();

    assert_eq!(listed, ["..", "notes", "projects"]);

    // The missing name is not suggested, so Choose takes the folder listed.
    h.key(Key::Return);

    assert_eq!(h.log, std::slice::from_ref(&sandbox.0));
}

#[test]
fn a_folder_field_holding_a_file_does_not_choose_it() {
    let sandbox = Sandbox::new("folder-file");
    let mut h = Harness::new(
        PathField::new()
            .kind(PathKind::Folder)
            .path(sandbox.join("report.txt")),
    );

    h.browse();
    h.key(Key::Return);

    assert_eq!(h.log, std::slice::from_ref(&sandbox.0));
}

#[test]
fn a_dropped_path_of_the_right_kind_is_taken() {
    let sandbox = Sandbox::new("drop");
    let (file, folder) = (sandbox.join("report.txt"), sandbox.join("notes"));
    let mut h = Harness::new(PathField::new().kind(PathKind::Folder));

    h.drop_files(point(100, 24), vec![file.clone()]);
    assert!(h.log.is_empty());

    // Dropped on the field or the button.
    h.drop_files(point(100, 24), vec![file.clone(), folder.clone()]);
    assert_eq!(h.text(), text_of(&folder));
    assert_eq!(h.log, [folder]);

    let mut h = Harness::new(PathField::new());

    h.drop_files(point(279, 24), vec![sandbox.join("notes"), file.clone()]);
    assert_eq!(h.log, [file]);
}

#[test]
fn a_disabled_field_neither_browses_nor_takes_drops() {
    let mut h = Harness::new(PathField::new());
    let id = h.path;

    h.engine
        .widgets()
        .get_as_mut::<PathField>(id)
        .unwrap()
        .set_enabled(false);
    h.frame();
    h.browse();
    h.drop_files(point(100, 24), vec![PathBuf::from("file")]);

    assert!(h.chooser().is_none());
    assert!(h.log.is_empty());
}

#[test]
fn only_a_required_path_is_marked_missing() {
    let sandbox = Sandbox::new("missing");
    let missing = |field: PathField| field.is_missing();

    assert!(!missing(PathField::new().path(sandbox.join("nope"))));
    assert!(!missing(PathField::new().must_exist(true)));
    assert!(missing(
        PathField::new()
            .must_exist(true)
            .path(sandbox.join("notes"))
    ));
    assert!(!missing(
        PathField::new()
            .kind(PathKind::Folder)
            .must_exist(true)
            .path(sandbox.join("notes"))
    ));

    let mut h = Harness::new(
        PathField::new()
            .kind(PathKind::Folder)
            .must_exist(true)
            .path(sandbox.join("note")),
    );

    assert!(h.field().is_missing());
    assert_eq!(h.field().accessibility().description, "Folder not found");

    h.focus_field();
    h.typed("s");

    assert!(!h.field().is_missing());
}

#[test]
fn completion_fills_in_a_name_and_deleting_keeps_it_away() {
    let sandbox = Sandbox::new("complete");
    let start = format!("{}{}", text_of(&sandbox.0), std::path::MAIN_SEPARATOR);
    let mut h = Harness::new(PathField::new().completion(true).path(sandbox.0.join("")));

    h.focus_field();
    h.typed("p");
    assert_eq!(h.text(), format!("{start}projects"));

    // Typing on replaces what was filled in.
    h.typed("r");
    assert_eq!(h.text(), format!("{start}projects"));

    h.key(Key::Backspace);
    assert_eq!(h.text(), format!("{start}pr"));
    assert_eq!(h.field().get_path(), sandbox.join("pr"));
}

#[test]
fn completion_leaves_a_typed_dot_alone() {
    let sandbox = Sandbox::new("dot");
    let start = format!("{}{}", text_of(&sandbox.0), std::path::MAIN_SEPARATOR);
    let mut h = Harness::new(PathField::new().completion(true).path(sandbox.0.join("")));

    h.focus_field();
    h.typed(".");

    assert_eq!(h.text(), format!("{start}."));
}

#[test]
fn a_path_dragged_inside_the_window_is_taken() {
    let mut h = Harness::new(PathField::new());
    let source = h
        .engine
        .add_widget(Button::new("file").at(10, 100).size(40, 24));

    h.engine.widgets().set_drag_source(
        source,
        DragSource::new(|| DragPayload::new(PathBuf::from("dragged.txt"))),
    );
    h.frame();

    h.send(InputEvent::MouseMove {
        position: point(20, 110),
    });
    h.send(InputEvent::MouseDown {
        position: point(20, 110),
        button: MouseButton::Left,
        clicks: 1,
    });
    h.send(InputEvent::MouseMove {
        position: point(100, 24),
    });
    h.send(InputEvent::MouseUp {
        position: point(100, 24),
        button: MouseButton::Left,
        clicks: 1,
    });

    assert_eq!(h.text(), "dragged.txt");
    assert_eq!(h.log, [PathBuf::from("dragged.txt")]);
}

#[test]
fn a_field_disabled_while_its_chooser_was_open_can_browse_again() {
    let mut h = Harness::new(PathField::new());
    let id = h.path;
    let enable = |h: &mut Harness, on| {
        h.engine
            .widgets()
            .get_as_mut::<PathField>(id)
            .unwrap()
            .set_enabled(on);
        h.frame();
    };

    h.browse();
    enable(&mut h, false);
    h.key(Key::Escape);
    enable(&mut h, true);

    assert!(!h.button_pressed());

    h.browse();

    assert!(h.chooser().is_some());
}
