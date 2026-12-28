// Shortcuts Editor Tests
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

//! Tests that drive a shortcuts editor through a headless engine, frame by frame, the way
//! `Engine::run` does.

use std::time::Instant;

use pushrod::action::{Action, ActionId, Actions, Shortcut};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::{Properties, WidgetRegistry};
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::filter_field::FilteredTable;
use pushrod_extra_widgets::shortcut_field::ShortcutField;
use pushrod_extra_widgets::shortcuts_editor::{
    ShortcutsChanged, ShortcutsEditor, ShortcutsEditorCallbacks,
};
use pushrod_widgets::table_view::{TableModel, TableView, VecTable};
use pushrod_widgets::text::Text;

/// Ctrl+S.
fn ctrl_s() -> Shortcut {
    Shortcut::new(Key::Char('s'), Modifiers::CTRL)
}

/// Ctrl+Shift+S.
fn ctrl_shift_s() -> Shortcut {
    Shortcut::new(Key::Char('s'), Modifiers::CTRL | Modifiers::SHIFT)
}

/// Ctrl+O.
fn ctrl_o() -> Shortcut {
    Shortcut::new(Key::Char('o'), Modifiers::CTRL)
}

/// What the editor reported.
#[derive(Debug, Default)]
struct Log {
    changes: Vec<ShortcutsChanged>,
}

/// A 460 by 330 window with the mockup's actions, and an editor at (10, 10), 434 by 300.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    editor: WidgetId,
    save: ActionId,
    save_as: ActionId,
    save_all: ActionId,
    open: ActionId,
}

impl Fixture {
    /// Adds the actions and the editor, and draws them.
    fn new() -> Self {
        let mut engine: Engine<Log> = Engine::new(size(460, 330), 30);
        let save = engine.add_action(Action::new("_Save").shortcut(ctrl_s()));
        let save_as = engine.add_action(Action::new("Save As…").shortcut(ctrl_shift_s()));
        let save_all = engine.add_action(Action::new("Save All"));
        let open = engine.add_action(Action::new("Open…").shortcut(ctrl_o()));
        let editor = ShortcutsEditor::new(engine.actions())
            .category(save, "File")
            .category(save_as, "File")
            .category(save_all, "File")
            .category(open, "File")
            .at(10, 10)
            .size(434, 300);
        let editor = engine.add_widget(editor);

        engine.on_shortcuts_change(editor, |log: &mut Log, _, changed| {
            log.changes.push(*changed)
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(460, 330)),
            log: Log::default(),
            editor,
            save,
            save_as,
            save_all,
            open,
        };

        fixture.frame();
        fixture.frame();
        fixture
    }

    /// Draws a frame and delivers what it queued.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(Instant::now(), &mut self.log);
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    /// Sends one input event, then runs two frames.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
        self.frame();
    }

    /// Clicks at a window position.
    fn click_at(&mut self, x: i32, y: i32) {
        let position = point(x, y);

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

    /// Clicks the middle of a part's top 24 pixels.
    fn click(&mut self, name: &str) {
        let part = self.part(name);
        let origin = self.engine.widgets().absolute_origin(part);
        let width = self.engine.widgets().get(part).unwrap().get_size().w;

        self.click_at(origin.x + width as i32 / 2, origin.y + 12);
    }

    /// Clicks a row of the table, counted among the rows shown.
    fn click_row(&mut self, row: usize) {
        let table = self.part("table");
        let origin = self.engine.widgets().absolute_origin(table);

        self.click_at(origin.x + 40, origin.y + 1 + 22 + 11 + 22 * row as i32);
    }

    /// Types text where the focus is.
    fn type_text(&mut self, text: &str) {
        self.send(InputEvent::Text(text.into()));
    }

    /// Presses and lets go of a key with modifiers.
    fn key_with(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
        self.send(InputEvent::KeyUp { key, modifiers });
    }

    /// Presses Ctrl+Shift+S as a person does: the modifiers first, and S last.
    fn press_ctrl_shift_s(&mut self) {
        self.key_with(Key::Char('s'), Modifiers::CTRL | Modifiers::SHIFT);
    }

    /// Returns a part of the editor.
    fn part(&mut self, name: &str) -> WidgetId {
        self.engine.widgets().part(self.editor, name).unwrap()
    }

    /// Returns the table's rows as shown, through the filter.
    fn rows(&mut self) -> Vec<Vec<String>> {
        let table = self.part("table");
        let view = self.engine.widgets().get_as::<TableView>(table).unwrap();
        let model = view.model::<FilteredTable<VecTable>>().unwrap();

        (0..model.row_count())
            .map(|row| (0..3).map(|column| model.cell(row, column)).collect())
            .collect()
    }

    /// The text of the label before the shortcut field.
    fn label(&mut self) -> String {
        let label = self.part("shortcut_label");

        self.engine
            .widgets()
            .get_as::<Text>(label)
            .unwrap()
            .get_text()
    }

    /// The shortcut field's value.
    fn field(&mut self) -> Option<Shortcut> {
        let field = self.part("shortcut");

        self.engine
            .widgets()
            .get_as::<ShortcutField>(field)
            .unwrap()
            .get_value()
    }

    /// Whether a button is enabled.
    fn enabled(&mut self, name: &str) -> bool {
        let part = self.part(name);

        self.engine.widgets().get(part).unwrap().is_enabled()
    }

    /// An action's shortcut.
    fn action(&self, id: ActionId) -> Option<Shortcut> {
        self.engine.action(id).unwrap().shortcut
    }

    /// The editor's own copy of an action's shortcut.
    fn edited(&mut self, id: ActionId) -> Option<Shortcut> {
        let editor = self.editor;

        self.engine
            .widgets()
            .get_as::<ShortcutsEditor>(editor)
            .unwrap()
            .shortcuts()
            .into_iter()
            .find(|&(action, _)| action == id)
            .unwrap()
            .1
    }
}

#[test]
fn the_table_lists_every_action_with_its_category_and_shortcut() {
    let mut f = Fixture::new();

    assert_eq!(
        f.rows(),
        vec![
            vec!["File", "Save", "Ctrl+S"],
            vec!["File", "Save As…", "Ctrl+Shift+S"],
            vec!["File", "Save All", ""],
            vec!["File", "Open…", "Ctrl+O"],
        ]
    );
    assert_eq!(f.label(), "Shortcut:");
    assert!(!f.enabled("shortcut"));
    assert!(!f.enabled("reassign"));
    assert!(!f.enabled("reset"));
    assert!(!f.enabled("reset_all"));
}

#[test]
fn the_filter_matches_action_names() {
    let mut f = Fixture::new();

    f.click("filter");
    f.type_text("save");

    assert_eq!(f.rows().len(), 3);
    assert!(f.rows().iter().all(|row| row[1].starts_with("Save")));
}

#[test]
fn the_filter_matches_key_combinations() {
    let mut f = Fixture::new();

    f.click("filter");
    f.type_text("ctrl+shift");

    assert_eq!(f.rows(), vec![vec!["File", "Save As…", "Ctrl+Shift+S"]]);
}

#[test]
fn selecting_a_row_shows_its_shortcut_in_the_field() {
    let mut f = Fixture::new();

    f.click_row(1);

    assert_eq!(f.label(), "Shortcut for Save As…:");
    assert_eq!(f.field(), Some(ctrl_shift_s()));
    assert!(f.enabled("shortcut"));
}

#[test]
fn recording_a_free_combination_changes_the_action() {
    let mut f = Fixture::new();

    f.click_row(2);
    f.click("shortcut");
    f.key_with(Key::F(2), Modifiers::empty());

    let f2 = Shortcut::new(Key::F(2), Modifiers::empty());

    assert_eq!(f.field(), Some(f2));
    assert_eq!(f.rows()[2][2], "F2");
    assert_eq!(f.edited(f.save_all), Some(f2));
    assert_eq!(f.action(f.save_all), Some(f2));
    assert_eq!(f.log.changes, vec![ShortcutsChanged { id: f.editor }]);
    assert!(f.enabled("reset"));
    assert!(f.enabled("reset_all"));
}

#[test]
fn a_used_combination_names_its_action_and_reassign_takes_it() {
    let mut f = Fixture::new();

    f.click("filter");
    f.type_text("save");
    f.click_row(2);
    assert_eq!(f.label(), "Shortcut for Save All:");

    f.click("shortcut");
    f.press_ctrl_shift_s();

    // Rejected: Save All keeps no shortcut, and Reassign is offered.
    assert_eq!(f.field(), None);
    assert_eq!(f.action(f.save_all), None);
    assert!(f.log.changes.is_empty());
    assert!(f.enabled("reassign"));

    f.click("reassign");

    assert_eq!(f.field(), Some(ctrl_shift_s()));
    assert_eq!(f.action(f.save_all), Some(ctrl_shift_s()));
    assert_eq!(f.action(f.save_as), None);
    assert_eq!(f.rows()[1][2], "");
    assert_eq!(f.rows()[2][2], "Ctrl+Shift+S");
    assert_eq!(f.log.changes.len(), 1);
    assert!(!f.enabled("reassign"));
    // The row stays selected through the filter.
    assert_eq!(f.label(), "Shortcut for Save All:");
}

#[test]
fn reset_puts_back_the_selected_action_s_default() {
    let mut f = Fixture::new();

    f.click_row(0);
    f.click("shortcut");
    f.key_with(Key::Backspace, Modifiers::empty());
    assert_eq!(f.action(f.save), None);

    f.click("reset");

    assert_eq!(f.action(f.save), Some(ctrl_s()));
    assert_eq!(f.field(), Some(ctrl_s()));
    assert_eq!(f.rows()[0][2], "Ctrl+S");
    assert_eq!(f.log.changes.len(), 2);
    assert!(!f.enabled("reset"));
    assert!(!f.enabled("reset_all"));
}

#[test]
fn reset_all_puts_back_every_default() {
    let mut f = Fixture::new();

    f.click_row(1);
    f.click("shortcut");
    f.key_with(Key::Backspace, Modifiers::empty());
    f.click_row(3);
    f.click("shortcut");
    f.key_with(Key::F(3), Modifiers::empty());
    assert_eq!(f.action(f.save_as), None);

    f.click("reset_all");

    assert_eq!(f.action(f.save_as), Some(ctrl_shift_s()));
    assert_eq!(f.action(f.open), Some(ctrl_o()));
    assert_eq!(f.field(), Some(ctrl_o()));
    assert_eq!(f.log.changes.len(), 3);
    assert!(!f.enabled("reset_all"));
}

#[test]
fn return_on_a_row_moves_the_focus_to_the_shortcut_field() {
    let mut f = Fixture::new();

    f.click_row(2);
    f.key_with(Key::Return, Modifiers::empty());

    let field = f.part("shortcut");

    assert_eq!(f.engine.widgets().focused(), Some(field));
}

#[test]
fn registered_as_extra_shortcuts_editor_and_given_actions_later() {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create("extra.shortcuts_editor", &Properties::new())
        .unwrap();

    assert_eq!(
        registry
            .default_event("extra.shortcuts_editor")
            .map(|e| e.name),
        Some("ShortcutsChanged")
    );
    assert_eq!(made.get_size(), size(434, 230));

    let mut editor = ShortcutsEditor::new(&Actions::default());
    let mut actions = Actions::default();
    let save = actions.add(Action::new("Save").shortcut(ctrl_s()));

    assert!(editor.shortcuts().is_empty());
    editor.set_actions(&actions);
    assert_eq!(editor.shortcuts(), vec![(save, Some(ctrl_s()))]);
}
