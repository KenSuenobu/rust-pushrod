// Diff View Tests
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

//! Tests that drive a diff view through a headless engine, frame by frame, the way `Engine::run`
//! does: input is dispatched, the frame is drawn, and the queued events reach the callbacks.

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::diff_view::{
    Change, DiffMode, DiffView, DiffViewCallbacks, FolderEntry, FolderItem, HEADER_HEIGHT,
    ROW_HEIGHT,
};

/// The window's width and height.
const WINDOW: (u32, u32) = (600, 260);

/// Where the view is in the window.
const AT: Point = Point { x: 10, y: 10 };

/// The view's width.
const WIDTH: u32 = 560;

/// How many rows the view shows.
const ROWS: u32 = 8;

/// The old version of a file.
const OLD: &str = "fn main() {\n    let total = price * 2;\n    log(total);\n    done();\n}\n";

/// The new version: line 2 changed, line 3 removed, a line added after `done();`.
const NEW: &str = "fn main() {\n    let total = price * count;\n    done();\n    exit(0);\n}\n";

/// A window holding a diff view at (10, 10), with what its events reported.
struct Fixture {
    engine: Engine<Vec<String>>,
    backend: HeadlessBackend,
    log: Vec<String>,
    view: WidgetId,
}

impl Fixture {
    /// Builds the window with a view comparing two texts, and draws it.
    ///
    /// # Arguments
    ///
    /// * `old` - The old text.
    /// * `new` - The new text.
    fn new(old: &str, new: &str) -> Self {
        let mut engine: Engine<Vec<String>> = Engine::new(size(WINDOW.0, WINDOW.1), 30);
        let view = engine.add_widget(
            DiffView::new()
                .at(AT.x, AT.y)
                .size(WIDTH, HEADER_HEIGHT + ROWS * ROW_HEIGHT + 2)
                .titles("old.rs", "new.rs")
                .texts(old, new),
        );

        engine.on_change_reached(view, |log: &mut Vec<String>, _ui, _id, change, count| {
            log.push(format!("change {change} of {count}"));
        });
        engine.on_entry_activate(view, |log: &mut Vec<String>, _ui, _id, path, change| {
            log.push(format!("open {path} {change:?}"));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(WINDOW.0, WINDOW.1)),
            log: Vec::new(),
            view,
        };

        fixture.frame();
        fixture
    }

    /// Draws a few frames and delivers what they queued.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.log);
        }
    }

    /// Returns the view.
    fn view(&mut self) -> &mut DiffView {
        self.engine
            .widgets()
            .get_as_mut::<DiffView>(self.view)
            .unwrap()
    }

    /// Returns what the view paints.
    fn paint(&mut self) -> Vec<PaintCall> {
        let mut painter = RecordingPainter::default();

        self.view().paint(&mut painter);
        painter.calls
    }

    /// Returns the texts the view paints in a color.
    ///
    /// # Arguments
    ///
    /// * `color` - The color.
    fn texts_in(&mut self, color: Color) -> Vec<String> {
        self.paint()
            .into_iter()
            .filter_map(|call| match call {
                PaintCall::Text(_, text, c) if c == color => Some(text),
                _ => None,
            })
            .collect()
    }

    /// Returns the middle of a row in view, in window coordinates, on the left side.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, counting from the first in view.
    fn row(&self, row: u32) -> Point {
        point(
            AT.x + 60,
            AT.y + 1 + (HEADER_HEIGHT + row * ROW_HEIGHT + ROW_HEIGHT / 2) as i32,
        )
    }

    /// Clicks at a window position.
    ///
    /// # Arguments
    ///
    /// * `position` - Where.
    /// * `clicks` - 1 for a click, 2 for a double-click.
    fn click(&mut self, position: Point, clicks: u8) {
        self.engine
            .dispatch(InputEvent::MouseMove { position }, &mut self.log);

        for event in [
            InputEvent::MouseDown {
                position,
                button: MouseButton::Left,
                clicks,
            },
            InputEvent::MouseUp {
                position,
                button: MouseButton::Left,
                clicks,
            },
        ] {
            self.engine.dispatch(event, &mut self.log);
            self.frame();
        }
    }

    /// Presses a key.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifier keys held.
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.engine.dispatch(
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat: false,
            },
            &mut self.log,
        );
        self.frame();
    }
}

/// Makes a text of numbered lines, with lines changed at some positions.
///
/// # Arguments
///
/// * `count` - How many lines.
/// * `changed` - The lines whose text is changed.
fn numbered(count: usize, changed: &[usize]) -> String {
    (0..count)
        .map(|n| {
            if changed.contains(&n) {
                format!("line {n} changed\n")
            } else {
                format!("line {n}\n")
            }
        })
        .collect()
}

/// A fresh folder in the system's temporary folder, removed when dropped.
struct TempTree(PathBuf);

impl TempTree {
    /// Makes the folder, with files at relative paths.
    ///
    /// # Arguments
    ///
    /// * `name` - A name unique to the test.
    /// * `files` - Each file's relative path and contents; a path ending in `/` is an empty
    ///   folder.
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let root =
            std::env::temp_dir().join(format!("pushrod-diff-view-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);

        fs::create_dir_all(&root).unwrap();

        for (path, contents) in files {
            let target = root.join(path);

            if path.ends_with('/') {
                fs::create_dir_all(&target).unwrap();
            } else {
                fs::create_dir_all(target.parent().unwrap()).unwrap();
                fs::write(&target, contents).unwrap();
            }
        }

        Self(root)
    }
}

impl Drop for TempTree {
    /// Removes the folder.
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn side_by_side_marks_changed_lines_and_words() {
    let mut f = Fixture::new(OLD, NEW);
    let lines = f.view().lines().to_vec();
    let changes: Vec<Change> = lines.iter().map(|l| l.change).collect();

    assert_eq!(
        changes,
        [
            Change::Same,
            Change::Changed,
            Change::Removed,
            Change::Same,
            Change::Added,
            Change::Same,
        ]
    );

    // The changed line pairs line 2 with line 2; only "2" and "count" differ.
    let changed = &lines[1];
    let (old, new) = (
        f.view().old_line(1).unwrap().to_string(),
        f.view().new_line(1).unwrap().to_string(),
    );

    assert_eq!((changed.old, changed.new), (Some(1), Some(1)));
    assert_eq!(&old[changed.old_words[0].clone()], "2");
    assert_eq!(&new[changed.new_words[0].clone()], "count");
    assert_eq!((lines[2].old, lines[2].new), (Some(2), None));
    assert_eq!((lines[4].old, lines[4].new), (None, Some(3)));

    // Drawn: the changed words inverted, a mark beside each differing line, and the missing
    // side of the removed and added lines dithered.
    let white = f.texts_in(Color::WHITE);
    let black = f.texts_in(Color::BLACK);
    let dithers = f
        .paint()
        .into_iter()
        .filter(|call| matches!(call, PaintCall::Dither(..)))
        .count();

    assert_eq!(white, ["2", "count"]);
    assert_eq!(black.iter().filter(|t| *t == "~").count(), 2);
    assert!(black.contains(&"-".to_string()));
    assert!(black.contains(&"+".to_string()));
    assert!(black.contains(&"old.rs".to_string()));
    assert_eq!(dithers, 2);
}

#[test]
fn inline_shows_a_changed_line_as_old_then_new() {
    let mut f = Fixture::new(OLD, NEW);

    f.view().set_mode(DiffMode::Inline);
    f.frame();

    assert_eq!(f.view().get_mode(), DiffMode::Inline);
    assert_eq!(f.view().row_count(), 7);

    let black = f.texts_in(Color::BLACK);
    let position = |text: &str| black.iter().position(|t| t.contains(text)).unwrap();

    // The old version, the removed line, and then, after `done();`, the added one.
    assert!(position("price * 2") < position("price * count"));
    assert!(position("price * count") < position("log(total)"));
    assert!(position("done()") < position("exit(0)"));
    assert_eq!(black.iter().filter(|t| *t == "-").count(), 2);
    assert_eq!(black.iter().filter(|t| *t == "+").count(), 2);
    assert_eq!(f.texts_in(Color::WHITE), ["2", "count"]);
    assert!(
        !f.paint()
            .iter()
            .any(|call| matches!(call, PaintCall::Dither(..)))
    );
}

#[test]
fn next_and_previous_step_through_the_changes_and_scroll_to_them() {
    let old = numbered(60, &[]);
    let new = numbered(60, &[10, 30, 31, 50]);
    let mut f = Fixture::new(&old, &new);
    let view = f.view();

    assert_eq!(view.change_count(), 3);
    assert_eq!(view.current_change(), None);
    assert_eq!(view.first_visible(), 0);

    assert!(view.next_change());
    assert_eq!(view.current_change(), Some(0));
    assert_eq!(view.first_visible(), 8);

    assert!(view.next_change());
    assert_eq!(view.current_change(), Some(1));
    assert_eq!(view.change_rows(1), Some(30..32));
    assert_eq!(view.first_visible(), 28);

    assert!(view.next_change());
    assert!(!view.next_change());
    assert_eq!(view.current_change(), Some(2));

    assert!(view.previous_change());
    assert!(view.previous_change());
    assert!(!view.previous_change());
    assert_eq!(view.current_change(), Some(0));
    assert_eq!(view.first_visible(), 8);

    assert!(!view.go_to_change(3));
}

#[test]
fn previous_with_no_current_change_goes_to_the_last() {
    let mut f = Fixture::new(&numbered(40, &[]), &numbered(40, &[5, 35]));

    assert!(f.view().previous_change());
    assert_eq!(f.view().current_change(), Some(1));
}

#[test]
fn identical_texts_have_no_changes() {
    let mut f = Fixture::new(OLD, OLD);

    assert_eq!(f.view().change_count(), 0);
    assert!(!f.view().next_change());
    assert!(!f.view().previous_change());
    assert!(f.texts_in(Color::WHITE).is_empty());
}

#[test]
fn f7_and_alt_arrows_reach_the_changes_and_report_them() {
    let mut f = Fixture::new(&numbered(60, &[]), &numbered(60, &[10, 30, 50]));

    // Clicking an unchanged row gives the view the focus without reaching a change.
    f.click(f.row(0), 1);
    assert!(f.log.is_empty());

    f.key(Key::F(7), Modifiers::empty());
    f.key(Key::F(7), Modifiers::empty());
    f.key(Key::Down, Modifiers::ALT);
    f.key(Key::Down, Modifiers::ALT);
    f.key(Key::F(7), Modifiers::SHIFT);
    f.key(Key::Up, Modifiers::ALT);

    assert_eq!(
        f.log,
        [
            "change 0 of 3",
            "change 1 of 3",
            "change 2 of 3",
            "change 1 of 3",
            "change 0 of 3",
        ]
    );
    assert_eq!(f.view().current_change(), Some(0));

    // Plain arrows scroll without changing the current change.
    f.key(Key::Down, Modifiers::empty());
    assert_eq!(f.view().first_visible(), 9);
    f.key(Key::End, Modifiers::empty());
    assert_eq!(f.view().first_visible(), 60 - ROWS as usize);
    assert_eq!(f.view().current_change(), Some(0));
}

#[test]
fn clicking_a_changed_row_makes_its_change_current() {
    let mut f = Fixture::new(OLD, NEW);

    f.click(f.row(4), 1);

    assert_eq!(f.view().current_change(), Some(1));
    assert_eq!(f.log, ["change 1 of 2"]);

    // The current change has a bar at the left edge of both sides.
    let bars = f
        .paint()
        .into_iter()
        .filter(|call| matches!(call, PaintCall::FillRect(r, Color::BLACK) if r.w == 3 && r.h == ROW_HEIGHT))
        .count();

    assert_eq!(bars, 2);
}

#[test]
fn clicking_the_minimap_scrolls_there() {
    let mut f = Fixture::new(&numbered(80, &[]), &numbered(80, &[70]));
    let map = f.view().minimap_rect();
    let bottom = point(
        AT.x + map.x + map.w as i32 / 2,
        AT.y + map.y + map.h as i32 - 2,
    );

    f.click(bottom, 1);

    assert_eq!(f.view().first_visible(), 80 - ROWS as usize);
    assert!(f.log.is_empty());
}

#[test]
fn a_folder_comparison_marks_every_difference_in_a_test_tree() {
    let old = TempTree::new(
        "old",
        &[
            ("Cargo.toml", "[package]"),
            ("README.md", "Version 1"),
            ("docs/guide.md", "How to"),
            ("src/main.rs", "fn main() {}"),
            ("src/form.rs", "struct Form;"),
            ("assets/", ""),
        ],
    );
    let new = TempTree::new(
        "new",
        &[
            ("Cargo.toml", "[package]"),
            ("README.md", "Version 2"),
            ("src/main.rs", "fn main() {}"),
            ("src/form.rs", "struct Form;"),
            ("src/dialog.rs", "struct Dialog;"),
            ("tests/form.rs", "#[test]"),
            ("assets/", ""),
        ],
    );
    let mut f = Fixture::new("", "");

    f.view().set_folders(&old.0, &new.0).unwrap();
    f.frame();

    let marks: Vec<(String, bool, Change)> = f
        .view()
        .entries()
        .iter()
        .map(|e: &FolderEntry| (e.path.clone(), e.folder, e.change))
        .collect();
    let mark = |path: &str, folder: bool, change: Change| (path.to_string(), folder, change);

    assert!(f.view().is_folders());
    assert!(f.view().lines().is_empty());
    assert_eq!(
        marks,
        [
            mark("Cargo.toml", false, Change::Same),
            mark("README.md", false, Change::Changed),
            mark("assets", true, Change::Same),
            mark("docs", true, Change::Removed),
            mark("docs/guide.md", false, Change::Removed),
            mark("src", true, Change::Changed),
            mark("src/dialog.rs", false, Change::Added),
            mark("src/form.rs", false, Change::Same),
            mark("src/main.rs", false, Change::Same),
            mark("tests", true, Change::Added),
            mark("tests/form.rs", false, Change::Added),
        ]
    );

    // README, docs with its file, src/dialog.rs, and tests with its file.
    assert_eq!(f.view().change_count(), 4);
    assert_eq!(f.view().change_rows(1), Some(3..5));

    // The tags say what each differing entry is.
    let soft = f.texts_in(Color::RGB(90, 90, 90));

    for tag in ["new", "missing", "changed"] {
        assert!(soft.contains(&tag.to_string()), "{tag} is drawn");
    }
}

#[test]
fn a_folder_that_cannot_be_read_leaves_the_view_as_it_was() {
    let mut f = Fixture::new(OLD, NEW);
    let missing = std::env::temp_dir().join("pushrod-diff-view-no-such-folder");

    assert!(f.view().set_folders(&missing, &missing).is_err());
    assert!(!f.view().is_folders());
    assert_eq!(f.view().lines().len(), 6);
}

#[test]
fn double_clicking_a_folder_entry_or_return_on_a_change_opens_it() {
    let mut f = Fixture::new("", "");

    f.view().set_folder_items(
        &[FolderItem::file("a.txt", 1), FolderItem::file("b.txt", 1)],
        &[FolderItem::file("a.txt", 2), FolderItem::file("b.txt", 1)],
    );
    f.frame();

    f.click(f.row(1), 2);
    assert_eq!(f.log, ["open b.txt Same"]);

    f.log.clear();
    f.key(Key::F(7), Modifiers::empty());
    f.key(Key::Return, Modifiers::empty());
    assert_eq!(f.log, ["change 0 of 1", "open a.txt Changed"]);
}

#[test]
fn a_folder_comparison_side_by_side_dithers_the_side_an_entry_is_missing_from() {
    let mut f = Fixture::new("", "");

    f.view().set_folder_items(
        &[FolderItem::file("gone.txt", 1)],
        &[FolderItem::file("new.txt", 1)],
    );
    f.frame();

    let dithers = |f: &mut Fixture| {
        f.paint()
            .into_iter()
            .filter(|call| matches!(call, PaintCall::Dither(..)))
            .count()
    };

    assert_eq!(dithers(&mut f), 2);

    // Inline, the two entries are one tree with nothing dithered.
    f.view().set_mode(DiffMode::Inline);
    assert_eq!(dithers(&mut f), 0);
}
