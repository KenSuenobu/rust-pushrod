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

//! Tests for the Recipes dialog (issue #627): the **Recipes…** button on the Code tab, search,
//! the form's widgets offered for each placeholder, and Insert as one undo step, driven headless
//! through the window as a person would.

use std::path::PathBuf;
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::code::handlers;
use chassis::code::recipe_dialog::{NOT_ON_FORM, READY};
use chassis::code::recipes::{NOT_IN_A_HANDLER, library};
use chassis::commands::Command;
use chassis::editor_tabs::EditorTab;
use chassis::project::{new_project, open_project, save_project};
use chassis_code_editor::CodeEditor;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_widgets::choice_button::ChoiceButton;
use pushrod_widgets::list_view::ListView;
use pushrod_widgets::text::Text;
use tempfile::TempDir;

/// The widgets on the form, as objects 1, 2, and so on: type and name.
const WIDGETS: [(&str, &str); 4] = [
    ("pushrod.button", "OkButton"),
    ("pushrod.text", "StatusLabel"),
    ("pushrod.text_field", "NameField"),
    ("pushrod.text_field", "EmailField"),
];

/// The OK button's object.
const OK: u32 = 1;

/// The OK button's handler.
const HANDLER: &str = "on_ok_button_clicked";

/// The window with a project open, the OK button's handler open in the Code tab.
struct Fixture {
    /// Keeps the project's folder.
    _dir: TempDir,
    /// The project's folder.
    _root: PathBuf,
    /// The engine.
    engine: Engine<ChassisState>,
    /// The application state.
    state: ChassisState,
}

impl Fixture {
    /// Opens a project with [`WIDGETS`] on its form, in the Designer.
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("sample-app");
        let mut project = new_project(&root, &app::registry()).unwrap();
        let mut file = project.resource_file().unwrap().clone();

        for (number, (type_name, name)) in (1u32..).zip(WIDGETS) {
            let mut widget = ObjectRecord::new(type_name);

            (widget.x, widget.y) = (20, 44 * number as i32);
            (widget.width, widget.height) = (120, 36);

            if type_name != "pushrod.text_field" {
                let text = FormValue::Text(name.to_string());

                widget.properties.push(Property::named("text", text));
            }

            assert_eq!(file.add_object(Some(0), widget), number);
            file.add_symbol(SymbolKind::Id, number, name);
        }

        save_project(&mut project, file, &app::registry()).unwrap();

        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());

        let mut fixture = Self {
            _dir: dir,
            _root: root,
            engine,
            state,
        };

        fixture.settle();
        fixture
    }

    /// Opens the OK button's handler in the Code tab, with the caret in its body.
    fn open_handler(&mut self) {
        handlers::open(&mut self.state, &mut self.engine, OK, "Clicked");
        self.settle();
    }

    /// Draws and runs a few frames.
    fn settle(&mut self) {
        let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut backend);
            self.engine.advance(Instant::now(), &mut self.state);
        }
    }

    /// Runs a command, as its menu item does.
    fn run(&mut self, command: Command) {
        let action = self.state.action(command).unwrap();

        self.engine.trigger_action(action);
        self.settle();
    }

    /// Clicks the middle of a widget.
    fn click(&mut self, id: WidgetId) {
        let origin = self.engine.widgets().absolute_origin(id);
        let extent = self.engine.widgets().get(id).unwrap().get_size();
        let position = point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        );
        let (button, clicks) = (MouseButton::Left, 1);

        for event in [
            InputEvent::MouseDown {
                position,
                button,
                clicks,
            },
            InputEvent::MouseUp {
                position,
                button,
                clicks,
            },
        ] {
            self.engine.dispatch(event, &mut self.state);
        }

        self.settle();
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.engine.dispatch(
            InputEvent::KeyDown {
                key,
                modifiers: Modifiers::empty(),
                repeat: false,
            },
            &mut self.state,
        );
        self.settle();
    }

    /// Types text where the keyboard is.
    fn type_text(&mut self, text: &str) {
        self.engine
            .dispatch(InputEvent::Text(text.to_string()), &mut self.state);
        self.settle();
    }

    /// Whether a widget is hidden.
    fn hidden(&mut self, id: WidgetId) -> bool {
        self.engine.widgets().get(id).unwrap().is_hidden()
    }

    /// What a line of text says.
    fn text(&mut self, id: WidgetId) -> String {
        self.engine.widgets().get_as::<Text>(id).unwrap().get_text()
    }

    /// The titles listed in the dialog.
    fn titles(&mut self) -> Vec<String> {
        self.state
            .recipe_dialog
            .found
            .iter()
            .map(|&at| library().recipes[at].title.clone())
            .collect()
    }

    /// Finds a recipe by typing its title in the search field, which selects the first found.
    fn pick(&mut self, title: &str) {
        self.type_text(title);
        assert_eq!(self.titles()[0], title);

        let list = self.state.ids.recipes.list;
        let selected = self
            .engine
            .widgets()
            .get_as::<ListView>(list)
            .unwrap()
            .selected_rows();

        assert_eq!(selected, [0]);
    }

    /// The options of a placeholder's widget choice.
    fn options(&mut self, slot: usize) -> Vec<String> {
        let choice = self.state.ids.recipes.choices[slot];

        self.engine
            .widgets()
            .get_as::<ChoiceButton>(choice)
            .unwrap()
            .texts()
            .to_vec()
    }

    /// The code editor.
    fn editor(&mut self) -> &mut CodeEditor {
        let id = self.state.ids.code;

        self.engine.widgets().get_as_mut::<CodeEditor>(id).unwrap()
    }

    /// The text of a code editor.
    fn code_of(&mut self, id: WidgetId) -> String {
        self.engine
            .widgets()
            .get_as::<CodeEditor>(id)
            .unwrap()
            .text()
    }
}

#[test]
fn the_recipes_button_belongs_to_the_code_tab() {
    let mut f = Fixture::new();
    let button = f.state.ids.editor_tabs.recipes;

    assert_eq!(f.state.editor.active(), EditorTab::Designer);
    assert!(f.hidden(button));

    f.open_handler();
    assert_eq!(f.state.editor.active(), EditorTab::Code);
    assert!(!f.hidden(button));

    // It sits on the strip, after the tabs, and opens the dialog.
    let tabs = f.state.ids.editor_tabs.tabs;
    let (strip, at) = (
        f.engine.widgets().absolute_origin(tabs),
        f.engine.widgets().absolute_origin(button),
    );

    assert!(at.y >= strip.y && at.y < strip.y + 24);
    assert!(at.x > strip.x + 100);
    assert_eq!(Command::Recipes.category(), "Form");

    f.click(button);
    assert_eq!(
        f.engine.widgets().top_modal(),
        Some(f.state.ids.recipes.root)
    );

    // Escape empties the search field, then closes the dialog.
    f.type_text("timer");
    f.key(Key::Escape);
    f.key(Key::Escape);
    assert!(f.engine.widgets().top_modal().is_none());

    f.run(Command::SwitchTab);
    assert!(f.hidden(button));
}

#[test]
fn the_dialog_lists_and_searches_every_recipe() {
    let mut f = Fixture::new();

    f.open_handler();
    f.run(Command::Recipes);

    let ids = f.state.ids.recipes;

    assert_eq!(f.text(ids.title), "Recipes for MainWindow");
    assert_eq!(f.titles().len(), library().recipes.len());
    // The first is selected and shown.
    assert_eq!(f.text(ids.name), f.titles()[0]);
    assert_eq!(f.text(ids.message), READY);

    // The search field has the keyboard; words of the summary find it too.
    f.type_text("browser");
    assert_eq!(f.titles(), ["Open a URL"]);
    assert_eq!(f.text(ids.name), "Open a URL");

    f.type_text(" zebra");
    assert!(f.titles().is_empty());
    assert_eq!(f.text(ids.name), "");
    assert!(!f.engine.widgets().get(ids.insert).unwrap().is_enabled());
}

#[test]
fn placeholders_offer_the_forms_widgets_and_insert_fills_them_in() {
    let mut f = Fixture::new();

    f.open_handler();

    let before = f.code_of(f.state.ids.code);

    f.run(Command::Recipes);

    let ids = f.state.ids.recipes;

    f.pick("Use what was typed in a field");
    assert_eq!(f.options(0), ["NameField", "EmailField"]);
    assert_eq!(f.options(1), ["StatusLabel"]);
    assert_eq!(f.text(ids.labels[0]), "Field");
    assert_eq!(f.text(ids.labels[1]), "Label");
    assert!(f.hidden(ids.labels[2]) && f.hidden(ids.choices[2]));

    // Choosing another field changes the code.
    f.engine
        .widgets()
        .get_as_mut::<ChoiceButton>(ids.choices[0])
        .unwrap()
        .set_selected(Some(1));
    f.settle();

    let preview = f.code_of(ids.preview);

    assert!(preview.contains("\"EmailField\""), "{preview}");
    assert!(preview.contains("\"StatusLabel\""));
    assert!(!preview.contains("{{"));

    // Return inserts it.
    f.key(Key::Return);
    assert!(f.engine.widgets().top_modal().is_none());

    let code = f.code_of(f.state.ids.code);

    assert!(code.contains(&format!("pub fn {HANDLER}(")));
    assert!(code.contains("    let name = widget_named(ui.widgets(), \"EmailField\")"));
    assert!(code.contains("fn widget_named(widgets: &WidgetCache"));
    assert!(code.contains("use pushrod_widgets::text_field::TextField;"));
    // The caret is on the first line inserted.
    assert_eq!(f.state.editor.views().unwrap().code.caret.column, 5);
    assert!(f.state.status.modified);
    assert_eq!(f.engine.widgets().focused(), Some(f.state.ids.code));

    // One undo step takes it all away.
    f.run(Command::Undo);
    assert_eq!(f.code_of(f.state.ids.code), before);
}

#[test]
fn placeholders_of_the_same_type_start_on_different_widgets() {
    let mut f = Fixture::new();

    f.open_handler();
    f.run(Command::Recipes);
    f.pick("Clear the fields");

    let ids = f.state.ids.recipes;

    for (slot, &choice) in ids.choices.iter().enumerate().take(2) {
        assert_eq!(f.options(slot), ["NameField", "EmailField"]);

        let selected = f
            .engine
            .widgets()
            .get_as::<ChoiceButton>(choice)
            .unwrap()
            .selected();

        assert_eq!(selected, Some(slot));
    }

    let preview = f.code_of(ids.preview);

    assert!(
        preview.contains("[\"NameField\", \"EmailField\"]"),
        "{preview}"
    );
}

#[test]
fn a_placeholder_with_no_widget_on_the_form_uses_its_fallback() {
    let mut f = Fixture::new();

    f.open_handler();
    f.run(Command::Recipes);
    f.pick("Open a file into a text area");
    assert_eq!(f.options(0), [format!("NotesArea ({NOT_ON_FORM})")]);
    assert!(
        f.code_of(f.state.ids.recipes.preview)
            .contains("\"NotesArea\"")
    );
}

#[test]
fn outside_a_handler_insert_is_off_and_says_why() {
    let mut f = Fixture::new();

    f.open_handler();
    f.editor().set_caret(0);
    f.settle();
    // From the Designer too: the dialog opens over the Code tab.
    f.run(Command::SwitchTab);
    f.run(Command::Recipes);

    let ids = f.state.ids.recipes;

    assert_eq!(f.state.editor.active(), EditorTab::Code);
    assert_eq!(f.engine.widgets().top_modal(), Some(ids.root));
    assert_eq!(f.text(ids.message), NOT_IN_A_HANDLER);
    assert!(!f.engine.widgets().get(ids.insert).unwrap().is_enabled());
}
