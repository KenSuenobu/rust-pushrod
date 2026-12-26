// Recent Files Menu Tests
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

//! Tests the recent files menu through the engine, as a user drives it, and its saved list.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::input::{InputEvent, Key, Modifiers};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::recent_files_menu::{RecentFiles, RecentFilesCallbacks};
use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};

/// What the callbacks saw.
type Log = Vec<PathBuf>;

/// An empty directory of the test's own, removed when dropped.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "pushrod-recent-files-{name}-{}",
            std::process::id()
        ));

        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    /// Makes a file in the directory and returns its path.
    fn file(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);

        fs::write(&path, "").unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// An engine with a File menu whose Open Recent submenu is bound to a list.
struct Harness {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    recent: WidgetId,
    file_menu: WidgetId,
    submenu: WidgetId,
}

impl Harness {
    fn new(recent: RecentFiles) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(500, 300), 30);
        let file = Menu::new("_File").item(MenuItem::new("Open _Recent").submenu(recent.menu()));
        let bar = engine.add_widget(MenuBar::new().size(500, 24).menu(file));
        let recent = engine.add_widget(recent);
        let cache = engine.widgets();
        let file_menu = cache.get_as::<MenuBar>(bar).unwrap().menus()[0];
        let item = cache.get_as::<Menu>(file_menu).unwrap().items()[0];
        let submenu = cache
            .get_as::<MenuItem>(item)
            .unwrap()
            .submenu_id()
            .unwrap();

        engine.bind_recent_files(recent, submenu).unwrap();
        engine.on_recent_choose(recent, |log: &mut Log, _ui, path| {
            log.push(path.to_path_buf());
        });

        let mut harness = Self {
            engine,
            backend: HeadlessBackend::new(size(500, 300)),
            log: Log::new(),
            recent,
            file_menu,
            submenu,
        };

        harness.frame();
        harness
    }

    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.log);
        }
    }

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

    /// Opens File, then Open Recent, with the keyboard.
    fn open(&mut self) {
        self.key(Key::Char('f'), Modifiers::ALT);
        self.key(Key::Right, Modifiers::empty());
        assert!(self.engine.widgets().is_popup_open(self.file_menu));
        assert!(self.engine.widgets().is_popup_open(self.submenu));
    }

    /// Returns each item's label and whether it can be chosen.
    fn items(&mut self) -> Vec<(String, bool)> {
        let cache = self.engine.widgets();

        cache
            .get_as::<Menu>(self.submenu)
            .unwrap()
            .items()
            .into_iter()
            .map(|id| {
                let item = cache.get_as::<MenuItem>(id).unwrap();

                (item.get_text(), item.is_enabled())
            })
            .collect()
    }

    fn list(&mut self) -> &mut RecentFiles {
        self.engine
            .widgets()
            .get_as_mut::<RecentFiles>(self.recent)
            .unwrap()
    }
}

fn entry(label: &str, enabled: bool) -> (String, bool) {
    (label.to_string(), enabled)
}

#[test]
fn add_moves_to_the_top_and_caps_the_list() {
    let mut recent = RecentFiles::new(3);
    let folder = Folder::new("cap");

    for name in ["a", "b", "c", "a", "d"] {
        recent.add(folder.file(name));
    }

    let names: Vec<_> = recent
        .files()
        .iter()
        .map(|path| path.file_name().unwrap().to_str().unwrap())
        .collect();

    assert_eq!(names, ["d", "a", "c"]);
}

#[test]
fn a_relative_path_is_made_absolute_and_an_empty_one_is_ignored() {
    let mut recent = RecentFiles::new(3);

    recent.add("");
    recent.add("notes.txt");

    assert_eq!(recent.files().len(), 1);
    assert!(recent.files()[0].is_absolute());
}

#[test]
fn the_submenu_follows_the_list_with_missing_files_dimmed() {
    let folder = Folder::new("menu");
    let mut harness = Harness::new(RecentFiles::new(5));

    assert_eq!(harness.items(), [entry("_Clear Menu", false)]);

    let missing = folder.0.join("old-demo.prsc");

    harness.list().add(&missing);
    harness.list().add(folder.file("contacts.prsc"));
    harness.frame();

    assert_eq!(
        harness.items(),
        [
            entry("_1  contacts.prsc", true),
            entry("_2  old-demo.prsc", false),
            entry("", true),
            entry("_Clear Menu", true),
        ]
    );
}

#[test]
fn a_file_that_goes_or_comes_back_is_seen_when_the_menu_opens() {
    let folder = Folder::new("gone");
    let path = folder.file("notes.txt");
    let mut recent = RecentFiles::new(5);

    recent.add(&path);

    let mut harness = Harness::new(recent);

    fs::remove_file(&path).unwrap();
    harness.open();
    assert!(!harness.items()[0].1);

    harness.key(Key::Escape, Modifiers::empty());
    harness.key(Key::Escape, Modifiers::empty());
    fs::write(&path, "").unwrap();
    harness.open();
    assert!(harness.items()[0].1);
}

#[test]
fn a_number_chooses_its_file_and_clear_menu_empties_the_list() {
    let folder = Folder::new("choose");
    let (first, second) = (folder.file("first.txt"), folder.file("second.txt"));
    let mut recent = RecentFiles::new(5);

    recent.add(&first);
    recent.add(&second);

    let mut harness = Harness::new(recent);

    harness.open();
    harness.key(Key::Char('2'), Modifiers::empty());
    assert_eq!(harness.log, std::slice::from_ref(&first));
    assert!(!harness.engine.widgets().is_popup_open(harness.file_menu));

    harness.open();
    harness.key(Key::Char('c'), Modifiers::empty());
    assert!(harness.list().files().is_empty());
    assert_eq!(harness.items(), [entry("_Clear Menu", false)]);
    assert_eq!(harness.log, [first]);
}

#[test]
fn the_list_is_saved_to_a_file_and_loaded_the_next_run() {
    let folder = Folder::new("saved");
    let list = folder.0.join("config").join("recent-files.txt");
    let (first, second) = (folder.file("first.txt"), folder.file("second.txt"));
    let mut recent = RecentFiles::new(5).file(&list);

    assert!(recent.files().is_empty());
    recent.add(&first);
    recent.add(&second);

    assert_eq!(
        RecentFiles::new(5).file(&list).files(),
        [second.clone(), first]
    );
    // A smaller list keeps the latest.
    assert_eq!(RecentFiles::new(1).file(&list).files(), [second]);

    recent.clear();
    assert!(RecentFiles::new(5).file(&list).files().is_empty());
}

#[test]
fn a_store_closure_gets_every_change() {
    let saved = Rc::new(RefCell::new(Vec::new()));
    let seen = saved.clone();
    let start = [Path::new("/a"), Path::new("/b"), Path::new("/a")].map(PathBuf::from);
    let mut recent = RecentFiles::new(5).store(start, move |files| {
        *seen.borrow_mut() = files.to_vec();
    });

    assert_eq!(recent.files(), [Path::new("/a"), Path::new("/b")]);

    recent.add("/b");
    assert_eq!(*saved.borrow(), recent.files());

    recent.clear();
    assert!(saved.borrow().is_empty());
}

#[test]
fn binding_the_wrong_widgets_is_refused() {
    let mut engine: Engine<()> = Engine::new(size(300, 200), 30);
    let recent = engine.add_widget(RecentFiles::new(5));
    let menu = engine.add_widget(Menu::new(""));

    assert!(engine.bind_recent_files(recent, recent).is_err());
    assert!(engine.bind_recent_files(menu, menu).is_err());
    assert!(engine.bind_recent_files(recent, menu).is_ok());
}
