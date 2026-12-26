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

//! Tests for the file chooser: listing and filtering, navigation, Open and Save, Cancel, the
//! keyboard, and its parts.  Each test works in its own temporary folder of fictional files.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::error::Error;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::root_widget::RootWidget;
use pushrod::widget::{Behavior, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::file_chooser::listing::{Entry, PARENT, list_folder};
use pushrod_widgets::file_chooser::{
    BUTTON_HEIGHT, BUTTON_WIDTH, FileChooser, FileChooserExt, FileChooserHandle, FileChooserMode,
    HEIGHT, WIDTH,
};
use pushrod_widgets::list_view::ListView;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

const WINDOW_W: u32 = 640;
const WINDOW_H: u32 = 480;

/// A temporary folder holding `docs/`, `src/app.rs`, `Build.rs`, `lib.rs`, `main.rs` and
/// `notes.md`; removed when dropped.
struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);

        let root = std::env::temp_dir().join(format!(
            "pushrod-file-chooser-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));

        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();

        for file in ["main.rs", "lib.rs", "Build.rs", "notes.md", "src/app.rs"] {
            fs::write(root.join(file), "fictional").unwrap();
        }

        Self {
            root: fs::canonicalize(root).unwrap(),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[derive(Default)]
struct State {
    /// Every completion, in order.
    results: Vec<Option<PathBuf>>,
}

/// A window with an open file chooser.
struct Harness {
    engine: Engine<State>,
    backend: HeadlessBackend,
    state: State,
    handle: FileChooserHandle,
}

impl Harness {
    fn open(mode: FileChooserMode, start: &Path, filter: &'static str) -> Self {
        let mut engine: Engine<State> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let slot: Rc<RefCell<Option<FileChooserHandle>>> = Rc::new(RefCell::new(None));
        let (filled, start) = (slot.clone(), start.to_path_buf());

        engine.on_idle(move |_, ui| {
            if filled.borrow().is_none() {
                let handle =
                    ui.file_chooser(mode, &start, filter, |state: &mut State, _ui, path| {
                        state.results.push(path);
                    });

                *filled.borrow_mut() = Some(handle);
            }
        });

        let mut state = State::default();

        engine.run_idle(&mut state);

        let handle = slot.borrow().clone().unwrap();
        let mut harness = Self {
            engine,
            backend: HeadlessBackend::new(size(WINDOW_W, WINDOW_H)),
            state,
            handle,
        };

        harness.frame();
        harness
    }

    /// Draws frames and delivers what they queue, until the chooser has settled.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.run_idle(&mut self.state);
        }
    }

    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.state);
        self.frame();
    }

    fn chooser(&mut self) -> &FileChooser {
        let id = self.handle.id();

        self.engine.widgets().get_as::<FileChooser>(id).unwrap()
    }

    fn is_open(&mut self) -> bool {
        self.engine.widgets().top_modal().is_some()
    }

    /// The list's rows, as shown.
    fn rows(&mut self) -> Vec<String> {
        self.chooser().entries().iter().map(Entry::label).collect()
    }

    fn field(&mut self, id: WidgetId) -> String {
        self.engine
            .widgets()
            .get_as::<TextField>(id)
            .unwrap()
            .text()
    }

    fn set_field(&mut self, id: WidgetId, text: &str) {
        self.engine
            .widgets()
            .get_as_mut::<TextField>(id)
            .unwrap()
            .set_text(text);
    }

    fn bounds(&mut self, id: WidgetId) -> Rect {
        let origin = self.engine.widgets().absolute_origin(id);
        let area = self.engine.widgets().get(id).unwrap().get_size();

        Rect::new(origin.x, origin.y, area.w, area.h)
    }

    fn click_at(&mut self, x: i32, y: i32, clicks: u8) {
        let position = point(x, y);

        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks,
        });
        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks,
        });
    }

    fn click(&mut self, id: WidgetId) {
        let b = self.bounds(id);

        self.click_at(b.x + b.w as i32 / 2, b.y + b.h as i32 / 2, 1);
    }

    /// Clicks the list row showing `label`, `clicks` times.
    fn click_row(&mut self, label: &str, clicks: u8) {
        let row = self.rows().iter().position(|r| r == label).unwrap() as i32;
        let b = self.bounds(self.handle.parts().list);

        self.click_at(b.x + 30, b.y + 1 + row * 20 + 10, clicks);
    }

    fn key(&mut self, key: Key) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
    }

    fn open_button(&self) -> WidgetId {
        self.handle.parts().buttons[0]
    }

    fn cancel_button(&self) -> WidgetId {
        self.handle.parts().buttons[1]
    }
}

fn labels(entries: &[Entry]) -> Vec<String> {
    entries.iter().map(Entry::label).collect()
}

#[test]
fn a_folder_lists_the_parent_then_folders_then_files_ignoring_case() {
    let sandbox = Sandbox::new();

    assert_eq!(
        labels(&list_folder(&sandbox.root, "")),
        [
            "..", "docs/", "src/", "Build.rs", "lib.rs", "main.rs", "notes.md"
        ]
    );
}

#[test]
fn the_filter_hides_files_but_never_folders() {
    let sandbox = Sandbox::new();

    assert_eq!(
        labels(&list_folder(&sandbox.root, "*.md")),
        ["..", "docs/", "src/", "notes.md"]
    );
}

#[test]
fn a_folder_that_cannot_be_read_lists_only_its_parent() {
    let sandbox = Sandbox::new();
    let entries = list_folder(&sandbox.path("missing"), "");

    assert_eq!(labels(&entries), [PARENT]);
}

#[test]
fn the_root_folder_has_no_parent_entry() {
    let root = Path::new("/");

    assert!(list_folder(root, "").iter().all(|e| e.name != PARENT));
}

#[test]
fn the_chooser_opens_centered_modal_and_listed() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Open, &sandbox.root, "*.rs");
    let id = h.handle.id();
    let folder = h.handle.parts().folder;
    let filter = h.handle.parts().filter;

    assert_eq!(h.engine.widgets().top_modal(), Some(id));
    assert_eq!(h.bounds(id).w, WIDTH);
    assert_eq!(h.bounds(id).h, HEIGHT);
    assert_eq!(h.bounds(id).x, ((WINDOW_W - WIDTH) / 2) as i32);
    assert_eq!(h.bounds(id).y, ((WINDOW_H - HEIGHT) / 2) as i32);
    assert_eq!(h.field(folder), sandbox.root.display().to_string());
    assert_eq!(h.field(filter), "*.rs");
    assert_eq!(
        h.rows(),
        ["..", "docs/", "src/", "Build.rs", "lib.rs", "main.rs"]
    );
    assert_eq!(h.chooser().folder(), sandbox.root);
    assert_eq!(h.chooser().mode(), FileChooserMode::Open);
}

#[test]
fn the_parts_are_laid_out_as_in_the_mockup() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Open, &sandbox.root, "");
    let origin = h.bounds(h.handle.id());
    let parts = h.handle.parts().clone();
    let mut at = |id| {
        let b = h.bounds(id);

        Rect::new(b.x - origin.x, b.y - origin.y, b.w, b.h)
    };

    // Each field is 2 px larger all round than its edit area, which holds its focus ring.
    assert_eq!(at(parts.folder), Rect::new(76, 32, 364, 26));
    assert_eq!(at(parts.filter), Rect::new(76, 62, 124, 26));
    assert_eq!(at(parts.list), Rect::new(16, 98, 418, 122));
    assert_eq!(at(parts.name), Rect::new(76, 226, 364, 26));
    // The default button's face is the size of Cancel; its ring reaches 3 px outside.
    assert_eq!(
        at(parts.buttons[0]),
        Rect::new(237, 267, BUTTON_WIDTH + 6, BUTTON_HEIGHT + 6)
    );
    assert_eq!(
        at(parts.buttons[1]),
        Rect::new(344, 270, BUTTON_WIDTH, BUTTON_HEIGHT)
    );
}

#[test]
fn the_parts_are_the_stated_widgets_and_can_be_restyled() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Save, &sandbox.root, "");
    let id = h.handle.id();
    let parts = h.handle.parts().clone();
    let cache = h.engine.widgets();

    assert!(cache.get_as::<TextField>(parts.folder).is_some());
    assert!(cache.get_as::<TextField>(parts.filter).is_some());
    assert!(cache.get_as::<TextField>(parts.name).is_some());
    assert!(cache.get_as::<ListView>(parts.list).is_some());
    assert_eq!(parts.buttons.len(), 2);
    assert_eq!(
        cache.get_as::<Button>(parts.buttons[0]).unwrap().get_text(),
        "Save"
    );
    assert_eq!(cache.part(id, "folder"), Some(parts.folder));
    assert_eq!(cache.part(id, "button:1"), Some(parts.buttons[1]));
    assert_eq!(
        cache.get_as::<FileChooser>(id).unwrap().typed_parts(),
        parts
    );

    let title = cache.part(id, "title").unwrap();
    let label = cache.part(id, "name_label").unwrap();

    assert_eq!(cache.get_as::<Text>(title).unwrap().get_text(), "Save");

    let text = cache.get_as_mut::<Text>(label).unwrap();

    text.set_font_color(Color::RED);
    text.set_text("Save as:".to_string());
    assert_eq!(text.get_font_color(), Color::RED);
}

#[test]
fn selecting_a_file_fills_the_name_and_open_returns_its_path() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Open, &sandbox.root, "");
    let name = h.handle.parts().name;

    h.click_row("main.rs", 1);
    assert_eq!(h.field(name), "main.rs");
    assert!(h.is_open());

    h.click(h.open_button());

    assert!(!h.is_open());
    assert_eq!(h.state.results, [Some(sandbox.path("main.rs"))]);
    assert!(h.engine.widgets().get(h.handle.id()).is_none());
}

#[test]
fn double_clicking_a_file_chooses_it() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Open, &sandbox.root, "");

    h.click_row("lib.rs", 2);

    assert_eq!(h.state.results, [Some(sandbox.path("lib.rs"))]);
}

#[test]
fn double_clicking_a_folder_enters_it_and_the_parent_entry_goes_back() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Open, &sandbox.root, "");
    let folder = h.handle.parts().folder;

    h.click_row("src/", 2);

    assert!(h.is_open());
    assert_eq!(h.chooser().folder(), sandbox.path("src"));
    assert_eq!(h.field(folder), sandbox.path("src").display().to_string());
    assert_eq!(h.rows(), ["..", "app.rs"]);

    h.click_row("..", 2);

    assert_eq!(h.chooser().folder(), sandbox.root);
    assert!(h.state.results.is_empty());
}

#[test]
fn open_on_a_selected_folder_enters_it_and_clears_the_name() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Open, &sandbox.root, "");
    let name = h.handle.parts().name;

    h.click_row("src/", 1);
    assert_eq!(h.field(name), "src/");

    h.click(h.open_button());

    assert!(h.is_open());
    assert_eq!(h.chooser().folder(), sandbox.path("src"));
    assert_eq!(h.field(name), "");
}

#[test]
fn the_keyboard_alone_navigates_and_chooses() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Open, &sandbox.root, "");
    let list = h.handle.parts().list;

    assert!(h.engine.widgets().set_focus(list));

    // Down to "..", "docs/", "src/"; Return enters src; Down twice reaches app.rs.
    for _ in 0..3 {
        h.key(Key::Down);
    }

    h.key(Key::Return);
    assert_eq!(h.chooser().folder(), sandbox.path("src"));

    h.key(Key::Down);
    h.key(Key::Down);
    h.key(Key::Return);

    assert_eq!(h.state.results, [Some(sandbox.path("src/app.rs"))]);
}

#[test]
fn return_in_the_name_field_presses_the_default_button() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Open, &sandbox.root, "");
    let name = h.handle.parts().name;

    assert!(h.engine.widgets().set_focus(name));
    h.send(InputEvent::Text("notes.md".to_string()));
    h.key(Key::Return);

    assert_eq!(h.state.results, [Some(sandbox.path("notes.md"))]);
}

#[test]
fn cancel_and_escape_complete_with_none() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Open, &sandbox.root, "");

    h.click_row("main.rs", 1);
    h.click(h.cancel_button());

    assert!(!h.is_open());
    assert_eq!(h.state.results, [None]);

    let mut h = Harness::open(FileChooserMode::Save, &sandbox.root, "");

    h.key(Key::Escape);

    assert!(!h.is_open());
    assert_eq!(h.state.results, [None]);
    assert!(h.engine.widgets().get(h.handle.id()).is_none());
}

#[test]
fn open_refuses_a_file_that_does_not_exist_and_an_empty_name() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Open, &sandbox.root, "");
    let name = h.handle.parts().name;

    h.click(h.open_button());
    assert!(h.is_open());

    h.set_field(name, "nowhere.rs");
    h.click(h.open_button());

    assert!(h.is_open());
    assert!(h.state.results.is_empty());
    assert_eq!(h.chooser().result(), None);
}

#[test]
fn save_returns_a_new_name_and_an_existing_one_without_asking() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Save, &sandbox.root, "");
    let name = h.handle.parts().name;

    h.click(h.open_button());
    assert!(h.is_open(), "an empty name saves nothing");

    h.set_field(name, "report.txt");
    h.click(h.open_button());
    assert_eq!(h.state.results, [Some(sandbox.path("report.txt"))]);

    let mut h = Harness::open(FileChooserMode::Save, &sandbox.root, "");

    h.click_row("main.rs", 1);
    h.click(h.open_button());
    assert_eq!(h.state.results, [Some(sandbox.path("main.rs"))]);
}

#[test]
fn saving_keeps_the_typed_name_while_browsing_folders() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Save, &sandbox.root, "");
    let name = h.handle.parts().name;

    h.set_field(name, "report.txt");
    h.click_row("src/", 1);
    assert_eq!(h.field(name), "report.txt");

    h.click_row("src/", 2);
    assert_eq!(h.field(name), "report.txt");

    h.click(h.open_button());
    assert_eq!(h.state.results, [Some(sandbox.path("src/report.txt"))]);
}

#[test]
fn a_typed_folder_is_entered_and_a_bad_one_is_put_back() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Open, &sandbox.root, "");
    let folder = h.handle.parts().folder;
    let name = h.handle.parts().name;

    h.click_row("main.rs", 1);
    // Typing in the Folder field: the focus is there when Return is pressed.
    assert!(h.engine.widgets().set_focus(folder));
    h.set_field(folder, &sandbox.path("src").display().to_string());
    h.key(Key::Return);

    assert!(
        h.is_open(),
        "going to a folder does not open the selected file"
    );
    assert_eq!(h.chooser().folder(), sandbox.path("src"));
    assert_eq!(h.field(name), "");

    h.set_field(folder, "/no/such/folder");
    h.click(h.open_button());

    assert!(h.is_open());
    assert_eq!(h.field(folder), sandbox.path("src").display().to_string());
}

#[test]
fn a_typed_name_can_be_a_folder_or_a_whole_path() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Open, &sandbox.root, "");
    let name = h.handle.parts().name;

    h.set_field(name, "src");
    h.click(h.open_button());
    assert_eq!(h.chooser().folder(), sandbox.path("src"));

    h.set_field(name, "..");
    h.click(h.open_button());
    assert_eq!(h.chooser().folder(), sandbox.root);

    h.set_field(name, &sandbox.path("src/app.rs").display().to_string());
    h.click(h.open_button());
    assert_eq!(h.state.results, [Some(sandbox.path("src/app.rs"))]);
}

#[test]
fn typing_in_the_filter_lists_the_folder_again() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Open, &sandbox.root, "");
    let filter = h.handle.parts().filter;

    assert!(h.engine.widgets().set_focus(filter));
    h.send(InputEvent::Text("*.md".to_string()));

    assert_eq!(h.rows(), ["..", "docs/", "src/", "notes.md"]);
}

#[test]
fn a_filter_choice_sets_the_filter_when_clicked() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Open, &sandbox.root, "*.rs");
    let id = h.handle.id();
    let filter = h.handle.parts().filter;
    let markdown = FileChooser::add_filter_choice(h.engine.widgets(), id, "*.md").unwrap();
    let all = FileChooser::add_filter_choice(h.engine.widgets(), id, "*").unwrap();

    h.frame();

    let origin = h.bounds(id);
    let first = h.bounds(markdown);
    let second = h.bounds(all);

    // Beside the Filter field, on its row, inside the dialog.
    assert_eq!((first.x - origin.x, first.y - origin.y), (204, 64));
    assert_eq!(first.h, 22);
    assert!(second.x > first.x + first.w as i32);
    assert!(second.x + second.w as i32 <= origin.x + WIDTH as i32 - 16);
    assert_eq!(h.chooser().filter_choices(), ["*.md", "*"]);
    assert_eq!(h.engine.widgets().part(id, "filter_choice:1"), Some(all));

    h.click(markdown);
    assert_eq!(h.field(filter), "*.md");
    assert_eq!(h.rows(), ["..", "docs/", "src/", "notes.md"]);
    assert!(h.is_open());

    h.click(all);
    assert_eq!(h.rows().len(), 7);
}

#[test]
fn an_added_button_sits_at_the_lower_left_and_does_not_close_the_dialog() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Save, &sandbox.root, "");
    let id = h.handle.id();
    let added = FileChooser::add_button(h.engine.widgets(), id, "New Folder").unwrap();

    h.frame();

    let origin = h.bounds(id);
    let b = h.bounds(added);

    assert_eq!(
        Rect::new(b.x - origin.x, b.y - origin.y, b.w, b.h),
        Rect::new(16, 270, BUTTON_WIDTH, BUTTON_HEIGHT)
    );
    assert_eq!(
        h.chooser().typed_parts().buttons,
        [h.open_button(), h.cancel_button(), added]
    );

    h.click(added);
    assert!(h.is_open());
    assert!(h.state.results.is_empty());
}

#[test]
fn the_handle_adds_parts_and_stops_once_the_chooser_is_closed() {
    let sandbox = Sandbox::new();
    let mut engine: Engine<Vec<Option<WidgetId>>> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let start = sandbox.root.clone();
    let slot: Rc<RefCell<Option<FileChooserHandle>>> = Rc::new(RefCell::new(None));
    let filled = slot.clone();

    engine.on_idle(move |added, ui| {
        if filled.borrow().is_none() {
            let mut handle = ui.file_chooser(FileChooserMode::Open, &start, "", |_, _, _| {});

            added.push(handle.add_button(ui, "New Folder"));
            added.push(handle.add_filter_choice(ui, "*.rs"));
            assert_eq!(handle.parts().buttons.len(), 3);

            // Once the chooser is gone the handle does nothing.
            let _ = ui.widgets().remove(handle.id());
            added.push(handle.add_button(ui, "Late"));
            added.push(handle.add_filter_choice(ui, "*"));
            *filled.borrow_mut() = Some(handle);
        }
    });

    let mut added = Vec::new();

    engine.run_idle(&mut added);

    assert!(added[0].is_some() && added[1].is_some());
    assert_eq!(&added[2..], [None, None]);
}

#[test]
fn adding_to_something_that_is_not_a_chooser_is_an_error() {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(WINDOW_W, WINDOW_H))));

    let button = cache.add(Box::new(Button::new("Plain")));

    assert!(matches!(
        FileChooser::add_button(&mut cache, button, "X"),
        Err(Error::Composite { .. })
    ));
    assert!(matches!(
        FileChooser::add_filter_choice(&mut cache, 999, "*"),
        Err(Error::UnknownWidget { id: 999 })
    ));
}

#[test]
fn only_cancel_dismisses_until_a_file_is_chosen() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Open, &sandbox.root, "");
    let (open, cancel) = (h.open_button(), h.cancel_button());
    let behavior = |h: &mut Harness, id| h.engine.widgets().get(id).unwrap().behavior();

    assert!(!behavior(&mut h, open).contains(Behavior::DISMISSES_DIALOG));
    assert!(behavior(&mut h, open).contains(Behavior::DEFAULT_ACTION));
    assert!(
        behavior(&mut h, cancel).contains(Behavior::DISMISSES_DIALOG | Behavior::CANCEL_ACTION)
    );
}

#[test]
fn a_standalone_chooser_starts_with_its_filter_and_name() {
    let sandbox = Sandbox::new();
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(WINDOW_W, WINDOW_H))));

    let id = cache.add(Box::new(
        FileChooser::new(FileChooserMode::Save, &sandbox.root)
            .filter("*.md")
            .name("draft.md"),
    ));
    let parts = cache.get_as::<FileChooser>(id).unwrap().typed_parts();

    assert_eq!(
        cache.get_as::<TextField>(parts.filter).unwrap().text(),
        "*.md"
    );
    assert_eq!(
        cache.get_as::<TextField>(parts.name).unwrap().text(),
        "draft.md"
    );
    assert_eq!(FileChooserMode::Save.title(), "Save");
    assert_eq!(FileChooserMode::default(), FileChooserMode::Open);
}

#[test]
fn reload_lists_what_the_application_added() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Save, &sandbox.root, "");
    let id = h.handle.id();

    fs::create_dir(sandbox.path("New Folder")).unwrap();
    assert!(!h.rows().contains(&"New Folder/".to_string()));

    FileChooser::reload(h.engine.widgets(), id).unwrap();
    h.frame();

    assert!(h.rows().contains(&"New Folder/".to_string()));
    assert!(matches!(
        FileChooser::reload(h.engine.widgets(), 999),
        Err(Error::UnknownWidget { id: 999 })
    ));
}

#[test]
fn a_folder_chooser_lists_only_folders_and_chooses_the_one_selected() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Folder, &sandbox.root, "");

    assert_eq!(h.rows(), ["..", "docs/", "src/"]);
    assert_eq!(FileChooserMode::Folder.title(), "Choose");

    h.click_row("src/", 1);

    let choose = h.open_button();
    let id = h.handle.id();

    h.click(choose);

    // Chosen, so closed and removed.
    assert_eq!(h.engine.widgets().top_modal(), None);
    assert!(h.engine.widgets().get(id).is_none());
    assert_eq!(h.state.results, [Some(sandbox.path("src"))]);
}

#[test]
fn a_folder_chooser_enters_a_double_clicked_folder() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Folder, &sandbox.root, "");

    h.click_row("src/", 2);

    assert_eq!(h.chooser().folder(), sandbox.path("src"));
}

#[test]
fn a_folder_chooser_does_not_choose_a_named_file() {
    let sandbox = Sandbox::new();
    let mut h = Harness::open(FileChooserMode::Folder, &sandbox.root, "");

    std::fs::write(sandbox.path("notes.txt"), "").unwrap();

    let name = h.handle.parts().name;

    h.set_field(name, "notes.txt");

    let choose = h.open_button();

    h.click(choose);

    assert!(h.is_open());
    assert_eq!(h.chooser().result(), None);
}
