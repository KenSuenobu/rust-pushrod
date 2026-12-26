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

//! Chassis in the browser (issue #958), tested on the desktop: with the `web` feature, the window is
//! the one a page shows.  Run it with `cargo test -p pushrod-chassis --features web --test web`.
//!
//! It takes the design steps of the 60-second test (`sixty_seconds.rs`): a new project, a label and
//! a button dragged from the palette, and one line typed in the button's handler.  Then **Try It**
//! shows the form in the window, and what can't work in a page is disabled and says why.

#![cfg(feature = "web")]

use std::fs;
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::commands::Command;
use chassis::designer::preview;
use chassis::editor_tabs::EditorTab;
use chassis::inspector::InspectorTab;
use chassis::project::{Project, new_project, open_project};
use chassis::{cli, web};
use pushrod::action::Shortcut;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::command_palette::CommandPalette;
use pushrod_extra_widgets::tool_palette::ToolPalette;
use pushrod_widgets::button::Button;
use pushrod_widgets::menu::shortcut_label;
use pushrod_widgets::tab_view::TabView;
use pushrod_widgets::text::Text;
use tempfile::TempDir;

/// The palette's Basic entries the steps drag: the Label and the Button.
const LABEL: usize = 0;

/// The Button's entry.
const BUTTON: usize = 2;

/// The line typed in the button's handler.
const LINE: &str = "let _greeting = \"Hello\";";

/// The window as a page shows it, with a new project open.
struct Page {
    /// The engine.
    engine: Engine<ChassisState>,
    /// The application state.
    state: ChassisState,
    /// The project's folder.
    dir: TempDir,
}

impl Page {
    /// Makes the project `hello` and opens it.
    fn open() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("hello");

        new_project(&root, &app::registry()).unwrap();

        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());

        let mut page = Self { engine, state, dir };

        page.settle();
        page
    }

    /// Draws and runs a few frames.
    fn settle(&mut self) {
        let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut backend);
            self.engine.advance(Instant::now(), &mut self.state);
        }
    }

    /// Delivers input and settles.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.state);
        self.settle();
    }

    /// Presses and releases a key.
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
        self.send(InputEvent::KeyUp { key, modifiers });
    }

    /// Presses or releases the left button.
    fn button(&mut self, down: bool, position: Point, clicks: u8) {
        let button = MouseButton::Left;

        self.send(if down {
            InputEvent::MouseDown {
                position,
                button,
                clicks,
            }
        } else {
            InputEvent::MouseUp {
                position,
                button,
                clicks,
            }
        });
    }

    /// Clicks a point, or clicks it more than once.
    fn click(&mut self, position: Point, clicks: u8) {
        self.send(InputEvent::MouseMove { position });

        for clicks in 1..=clicks {
            self.button(true, position, clicks);
            self.button(false, position, clicks);
        }
    }

    /// Drags an entry of the palette's Basic section to a point of the form.
    fn drag(&mut self, entry: usize, x: i32, y: i32) {
        let form = self.state.designer.form().unwrap().root();
        let origin = self.engine.widgets().absolute_origin(form);
        let to = point(origin.x + x, origin.y + y);
        let tools = self.state.widget_palette.sections[0].tools;
        let palette = self.engine.widgets().get_as::<ToolPalette>(tools).unwrap();
        let rect = palette.item_rect(entry).unwrap();
        let at = self.engine.widgets().absolute_origin(tools);
        let from = point(at.x + rect.x + 10, at.y + rect.y + rect.h as i32 / 2);

        self.send(InputEvent::MouseMove { position: from });
        self.button(true, from, 1);

        for step in 1..=4 {
            self.send(InputEvent::MouseMove {
                position: point(
                    from.x + (to.x - from.x) * step / 4,
                    from.y + (to.y - from.y) * step / 4,
                ),
            });
        }

        self.button(false, to, 1);
    }

    /// Returns the middle of a widget.
    fn middle(&mut self, id: WidgetId) -> Point {
        let origin = self.engine.widgets().absolute_origin(id);
        let extent = self.engine.widgets().get(id).unwrap().get_size();

        point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        )
    }

    /// Finds a widget that has a text: a button's or a label's.
    fn find(&mut self, text: &str) -> Option<WidgetId> {
        let widgets = self.engine.widgets();

        (0..widgets.len() as WidgetId)
            .rev()
            .filter(|&id| widgets.get(id).is_some())
            .find(|&id| {
                widgets
                    .get_as::<Button>(id)
                    .map(|b| b.get_text())
                    .or_else(|| widgets.get_as::<Text>(id).map(|t| t.get_text()))
                    .is_some_and(|found| found == text)
            })
    }

    /// Returns whether **Try It**'s dialog is open.
    fn trying(&mut self) -> bool {
        self.find(preview::PAGE_NOTE).is_some()
    }

    /// Takes the design steps of the 60-second test.
    fn design(&mut self) {
        self.drag(LABEL, 40, 40);
        self.drag(BUTTON, 40, 120);

        let file = self.state.resources.as_ref().unwrap();

        assert!(file.id_of("Label1").is_some());

        let object = file.id_of("Button1").unwrap();
        let button = self.state.designer.form().unwrap().id(object).unwrap();
        let middle = self.middle(button);

        self.click(middle, 2);
        assert_eq!(self.state.editor.active(), EditorTab::Code);
        self.send(InputEvent::Text(LINE.to_string()));
    }
}

#[test]
fn the_design_steps_work_and_generate_the_same_code_as_the_desktop() {
    let mut page = Page::open();

    page.design();
    page.key(Command::Save.shortcut().unwrap().key, command_key());

    let root = page.dir.path().join("hello");
    let handlers = fs::read_to_string(root.join("src/forms/main.rs"))
        .or_else(|_| fs::read_to_string(root.join("src/forms/main_window.rs")))
        .unwrap();

    assert!(handlers.contains(LINE), "{handlers}");

    // What the page wrote is what `chassis generate` makes of the project.
    let project = Project::load(&root).unwrap();
    let files = cli::render(&project, &app::registry()).unwrap();

    assert!(
        files
            .iter()
            .any(|(_, text)| text.contains("engine.on_click(id, "))
    );

    for (path, text) in files {
        assert_eq!(fs::read_to_string(root.join(&path)).unwrap(), text);
    }
}

/// Returns the modifier of the shortcuts.
fn command_key() -> Modifiers {
    Command::Save.shortcut().unwrap().modifiers
}

#[test]
fn try_it_shows_the_live_form_in_the_window_and_closes() {
    let mut page = Page::open();

    page.drag(BUTTON, 40, 120);
    assert_eq!(Command::Run.label(), web::TRY_IT);

    let designed = page.state.resources.clone();

    // Alt+Shift+R, Run's shortcut in a browser, tries the form; no build starts.
    let run = Command::Run.shortcut().unwrap();

    page.key(run.key, run.modifiers);
    assert!(page.trying());
    assert_eq!(page.state.last_command, Some(Command::Run));
    assert!(!page.state.build.is_active());

    let form = page.state.status.form.as_ref().unwrap().name.clone();

    assert!(page.find(&preview::page_title(&form)).is_some());

    // Close takes the dialog away; the designer goes on.
    let close = page.find("Close").unwrap();
    let middle = page.middle(close);

    page.click(middle, 1);
    assert!(!page.trying());

    // Preview does the same, and Escape closes it.
    let shortcut = Command::Preview.shortcut().unwrap();

    page.key(shortcut.key, shortcut.modifiers);
    assert!(page.trying());
    page.key(Key::Escape, Modifiers::empty());
    assert!(!page.trying());

    assert_eq!(page.state.resources, designed);
}

#[test]
fn what_a_page_cannot_do_is_disabled_and_says_why() {
    let page = Page::open();

    for command in Command::ALL {
        let id = page.state.action(command).unwrap();
        let action = page.engine.actions().get(id).unwrap().clone();

        match web::blocked(command) {
            Some(reason) => {
                assert!(!action.enabled, "{command:?}");
                assert_eq!(action.tooltip, reason, "{command:?}");
            }
            None if command == Command::Run => {
                assert!(action.enabled);
                assert_eq!(action.tooltip, web::TRY_IT_TOOLTIP);
            }
            None => {}
        }
    }

    assert!(web::blocked(Command::Stop).is_some());
    assert!(web::blocked(Command::Quit).is_some());
    assert!(web::blocked(Command::PackageFlatpak).is_some());
}

#[test]
fn the_assistant_stays_closed_and_says_why() {
    let mut page = Page::open();
    let tabs = page.state.ids.inspector.tabs;

    page.engine
        .widgets()
        .get_as_mut::<TabView>(tabs)
        .unwrap()
        .select_page(InspectorTab::Assistant.index());
    page.settle();

    assert!(!page.state.assistant.chat.open);
    assert_eq!(page.state.message, web::ASSISTANT);
}

#[test]
fn no_command_has_a_shortcut_the_browser_keeps() {
    let ctrl = Modifiers::CTRL;
    let kept = [
        Shortcut::new(Key::Char('n'), ctrl),
        Shortcut::new(Key::Char('n'), ctrl | Modifiers::SHIFT),
        Shortcut::new(Key::Char('t'), ctrl),
        Shortcut::new(Key::Char('w'), ctrl),
        Shortcut::new(Key::Char('p'), ctrl | Modifiers::SHIFT),
        Shortcut::new(Key::F(5), Modifiers::empty()),
        Shortcut::new(Key::F(12), Modifiers::empty()),
    ];
    let page = Page::open();
    let mut seen = Vec::new();

    for command in Command::ALL {
        if web::blocked(command).is_some() {
            continue;
        }

        let id = page.state.action(command).unwrap();

        if let Some(shortcut) = page.engine.actions().get(id).unwrap().shortcut {
            assert!(!kept.contains(&shortcut), "{command:?}");
            assert!(!seen.contains(&shortcut), "{command:?}");
            seen.push(shortcut);
        }
    }
}

#[test]
fn the_other_keys_run_their_commands_and_the_menus_show_them() {
    let mut page = Page::open();
    let other = Modifiers::ALT | Modifiers::SHIFT;

    for (command, letter) in [(Command::New, 'n'), (Command::SwitchTab, 's')] {
        let shortcut = command.shortcut().unwrap();

        assert_eq!(shortcut, Shortcut::new(Key::Char(letter), other));
        assert!(shortcut_label(&shortcut).starts_with("Alt+Shift+"));
    }

    assert_eq!(page.state.editor.active(), EditorTab::Designer);
    page.key(Key::Char('s'), other);
    assert_eq!(page.state.editor.active(), EditorTab::Code);
    page.key(Key::Char('s'), other);
    assert_eq!(page.state.editor.active(), EditorTab::Designer);

    page.key(Key::Char('p'), other);

    let palette = page.state.ids.palette;

    assert!(
        page.engine
            .widgets()
            .get_as::<CommandPalette>(palette)
            .unwrap()
            .is_open()
    );
}
