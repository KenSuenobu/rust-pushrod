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

//! Tests for the text field's context menu (#443): how it opens, which items are enabled, that it
//! checks the clipboard without reading it, and that each item runs its editing command.  Sample
//! text is fictional.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::text::KeyBindings;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::menu::{ContextMenus, Menu, MenuItem};
use pushrod_widgets::text_field::{MENU_PART, TextField};

/// Where the field's text is (the field is at (10, 10), 200 by 26).
const TEXT: (i32, i32) = (30, 22);

/// A window with one field and a scripted backend.
struct Fixture {
    engine: Engine<()>,
    backend: HeadlessBackend,
    field: WidgetId,
}

impl Fixture {
    /// Creates the fixture around a field.
    fn new(mut field: TextField) -> Self {
        // The same keys on every platform, unless the test picks its own.
        if field.get_key_bindings().is_none() {
            field = field.key_bindings(KeyBindings::pc());
        }

        let mut engine: Engine<()> = Engine::new(size(400, 300), 30);
        let field = engine.add_widget(field.at(10, 10));

        Self {
            engine,
            backend: HeadlessBackend::new(size(400, 300)),
            field,
        }
    }

    /// Queues one batch of input events, which the run handles as one frame.
    fn queue(&mut self, events: Vec<InputEvent>) {
        for event in events {
            self.backend.push_event(event);
        }

        self.backend.end_batch();
    }

    /// Plays the queued batches; the window then closes, leaving the menu as it was.
    fn play(&mut self) {
        self.engine.run(&mut self.backend, ());
    }

    fn down(button: MouseButton, at: (i32, i32)) -> InputEvent {
        InputEvent::MouseDown {
            position: point(at.0, at.1),
            button,
            clicks: 1,
        }
    }

    fn up(button: MouseButton, at: (i32, i32)) -> InputEvent {
        InputEvent::MouseUp {
            position: point(at.0, at.1),
            button,
            clicks: 1,
        }
    }

    fn key(key: Key, modifiers: Modifiers) -> InputEvent {
        InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        }
    }

    /// Queues focusing the field, selecting all its text, and right-clicking it.
    fn right_click_selection(&mut self) {
        self.queue(vec![
            Self::down(MouseButton::Left, TEXT),
            Self::up(MouseButton::Left, TEXT),
            Self::key(Key::Char('a'), Modifiers::CTRL),
        ]);
        self.queue(vec![Self::down(MouseButton::Right, TEXT)]);
    }

    /// The menu part's ID.
    fn menu(&mut self) -> WidgetId {
        let composite = self
            .engine
            .widgets()
            .get(self.field)
            .and_then(|w| w.as_composite())
            .unwrap();

        composite.part(MENU_PART).unwrap()
    }

    fn is_open(&mut self) -> bool {
        let menu = self.menu();

        self.engine.widgets().is_popup_open(menu)
    }

    /// Which of the five rows are enabled, top to bottom.
    fn enabled(&mut self) -> Vec<bool> {
        let menu = self.menu();
        let rows = self
            .engine
            .widgets()
            .get_as::<Menu>(menu)
            .unwrap()
            .items()
            .to_vec();

        rows.into_iter()
            .filter_map(|id| {
                let item = self.engine.widgets().get_as::<MenuItem>(id).unwrap();

                (!item.get_text().is_empty()).then(|| item.is_enabled())
            })
            .collect()
    }

    /// The shortcut column, top to bottom.
    fn shortcuts(&mut self) -> Vec<String> {
        let menu = self.menu();
        let rows = self.engine.widgets().get_as::<Menu>(menu).unwrap().items();

        rows.into_iter()
            .filter_map(|id| {
                let item = self.engine.widgets().get_as::<MenuItem>(id).unwrap();

                (!item.get_text().is_empty()).then(|| item.get_shortcut_text())
            })
            .collect()
    }

    /// The middle of a row, in window coordinates.
    fn row(&mut self, label: &str) -> (i32, i32) {
        let menu = self.menu();
        let rows = self.engine.widgets().get_as::<Menu>(menu).unwrap().items();
        let id = rows
            .into_iter()
            .find(|id| {
                self.engine
                    .widgets()
                    .get_as::<MenuItem>(*id)
                    .unwrap()
                    .get_text()
                    == label
            })
            .unwrap();
        let at = self.engine.widgets().absolute_origin(id);
        let bounds = self.engine.widgets().get(id).unwrap().get_size();

        (at.x + bounds.w as i32 / 2, at.y + bounds.h as i32 / 2)
    }

    /// Queues choosing a row with the mouse, after the frames that follow it, so the field sees
    /// the choice.
    fn choose_at(&mut self, at: (i32, i32)) {
        self.queue(vec![Self::down(MouseButton::Left, at)]);
        self.queue(vec![Self::up(MouseButton::Left, at)]);
        self.queue(vec![]);
        self.queue(vec![]);
    }

    fn text(&mut self) -> String {
        self.engine
            .widgets()
            .get_as::<TextField>(self.field)
            .unwrap()
            .text()
    }
}

/// Opens the menu over a selection in a field, then chooses a row with the mouse.  The row is
/// found in a first window with the same layout, since a window can be run only once.
///
/// # Arguments
///
/// * `make` - Makes the field.
/// * `clipboard` - The text on the clipboard, if any.
/// * `label` - The row to choose.
///
/// # Returns
///
/// The fixture after the choice.
fn chosen(make: impl Fn() -> TextField, clipboard: Option<&str>, label: &str) -> Fixture {
    let mut probe = Fixture::new(make());

    probe.backend.clipboard = clipboard.map(String::from);
    probe.right_click_selection();
    probe.play();

    let at = probe.row(label);
    let mut f = Fixture::new(make());

    f.backend.clipboard = clipboard.map(String::from);
    f.right_click_selection();
    f.choose_at(at);
    f.play();
    f
}

#[test]
fn a_right_click_on_a_selection_opens_the_menu_at_the_pointer() {
    let mut f = Fixture::new(TextField::new().with_text("Jane Doe"));

    f.right_click_selection();
    f.play();

    assert!(f.is_open());

    let menu = f.menu();
    let at = f.engine.widgets().absolute_origin(menu);

    assert_eq!((at.x, at.y), TEXT);
    assert_eq!(f.enabled(), [true, true, false, true, true]);
}

#[test]
fn copy_puts_the_selection_on_the_clipboard() {
    let mut f = chosen(|| TextField::new().with_text("Jane Doe"), None, "Copy");

    assert_eq!(f.backend.clipboard.as_deref(), Some("Jane Doe"));
    assert!(!f.is_open());
    assert_eq!(f.text(), "Jane Doe");
}

#[test]
fn cut_and_delete_remove_the_selection() {
    let mut f = chosen(|| TextField::new().with_text("Jane Doe"), None, "Cut");

    assert_eq!(f.backend.clipboard.as_deref(), Some("Jane Doe"));
    assert_eq!(f.text(), "");

    let mut f = chosen(|| TextField::new().with_text("Jane Doe"), None, "Delete");

    assert_eq!(f.backend.clipboard, None);
    assert_eq!(f.text(), "");
}

#[test]
fn paste_inserts_the_clipboard_in_one_read() {
    let mut f = chosen(
        || TextField::new().with_text("Jane Doe"),
        Some("Sam"),
        "Paste",
    );

    assert_eq!(f.text(), "Sam");
    // Opening the menu read nothing; the paste read the clipboard once.
    assert_eq!(f.backend.clipboard_reads, 1);
}

#[test]
fn select_all_selects_the_text() {
    let mut f = Fixture::new(TextField::new().with_text("Jane Doe"));

    // Focus the field and leave the caret at the end, then ask for the menu.
    f.queue(vec![
        Fixture::down(MouseButton::Left, (190, 22)),
        Fixture::up(MouseButton::Left, (190, 22)),
        Fixture::down(MouseButton::Right, (190, 22)),
    ]);
    f.play();

    let at = f.row("Select All");
    let mut g = Fixture::new(TextField::new().with_text("Jane Doe"));

    g.queue(vec![
        Fixture::down(MouseButton::Left, (190, 22)),
        Fixture::up(MouseButton::Left, (190, 22)),
        Fixture::down(MouseButton::Right, (190, 22)),
    ]);
    g.choose_at(at);
    g.play();

    let field = g.engine.widgets().get_as::<TextField>(g.field).unwrap();

    assert_eq!(field.selected_text(), "Jane Doe");
}

#[test]
fn a_masked_field_disables_cut_and_copy_but_not_paste_or_select_all() {
    let mut f = Fixture::new(TextField::new().password().with_text("sample-pass"));

    f.backend.clipboard = Some("x".to_string());
    f.right_click_selection();
    f.play();

    assert!(f.is_open());
    assert_eq!(f.enabled(), [false, false, true, true, true]);
}

#[test]
fn masked_copy_enables_cut_and_copy() {
    let mut f = Fixture::new(
        TextField::new()
            .password()
            .masked_copy(true)
            .with_text("sample-pass"),
    );

    f.right_click_selection();
    f.play();

    assert_eq!(f.enabled(), [true, true, false, true, true]);
}

#[test]
fn paste_is_disabled_without_clipboard_text_and_nothing_is_read() {
    let mut f = Fixture::new(TextField::new().with_text("Jane Doe"));

    f.right_click_selection();
    f.play();

    assert_eq!(f.enabled(), [true, true, false, true, true]);
    assert_eq!(f.backend.clipboard_reads, 0);

    let mut f = Fixture::new(TextField::new().with_text("Jane Doe"));

    f.backend.clipboard = Some("text".to_string());
    f.right_click_selection();
    f.play();

    assert_eq!(f.enabled(), [true; 5]);
    assert_eq!(f.backend.clipboard_reads, 0);
}

#[test]
fn without_a_selection_cut_copy_and_delete_are_disabled() {
    let mut f = Fixture::new(TextField::new().with_text("Jane Doe"));

    f.queue(vec![Fixture::down(MouseButton::Right, TEXT)]);
    f.play();

    assert!(f.is_open());
    assert_eq!(f.enabled(), [false, false, false, false, true]);
}

#[test]
fn a_right_click_outside_the_selection_moves_the_caret() {
    let mut f = Fixture::new(TextField::new().with_text("Jane Doe"));

    f.right_click_selection();
    // Left of the text, off the menu: outside the selection, so the selection is dropped.
    f.queue(vec![Fixture::down(MouseButton::Right, (12, 22))]);
    f.play();

    let field = f.engine.widgets().get_as::<TextField>(f.field).unwrap();

    assert_eq!(field.selected_text(), "");
    assert_eq!(field.caret(), 0);
    assert_eq!(f.enabled(), [false, false, false, false, true]);
}

#[test]
fn the_shortcut_column_follows_the_key_bindings() {
    for (bindings, expected) in [
        (KeyBindings::mac(), ["Cmd+X", "Cmd+C", "Cmd+V", "", "Cmd+A"]),
        (
            KeyBindings::pc(),
            ["Ctrl+X", "Ctrl+C", "Ctrl+V", "", "Ctrl+A"],
        ),
    ] {
        let mut f = Fixture::new(
            TextField::new()
                .with_text("Jane Doe")
                .key_bindings(bindings),
        );

        f.right_click_selection();
        f.play();

        assert_eq!(f.shortcuts(), expected.map(String::from));
    }
}

#[test]
fn the_menu_key_and_shift_f10_open_the_menu() {
    for (key, modifiers) in [
        (Key::Menu, Modifiers::empty()),
        (Key::F(10), Modifiers::SHIFT),
    ] {
        let mut f = Fixture::new(TextField::new().with_text("Jane Doe"));

        f.queue(vec![
            Fixture::down(MouseButton::Left, TEXT),
            Fixture::up(MouseButton::Left, TEXT),
        ]);
        f.queue(vec![Fixture::key(key, modifiers)]);
        f.play();

        assert!(f.is_open(), "{key:?}");
    }
}

#[test]
fn context_menu_false_opens_nothing() {
    let mut f = Fixture::new(TextField::new().with_text("Jane Doe").context_menu(false));

    f.right_click_selection();
    f.play();

    assert!(!f.is_open());
    assert!(f.engine.widgets().open_popups().is_empty());
}

#[test]
fn the_setting_is_a_property_that_defaults_to_true() {
    let mut field = TextField::new();
    let listed = |field: &TextField| {
        field
            .properties()
            .into_iter()
            .find(|p| p.name == "context_menu")
            .map(|p| p.value)
    };

    assert!(field.has_context_menu());
    assert_eq!(listed(&field), Some(PropertyValue::Bool(true)));
    assert!(
        field
            .set_property("context_menu", &PropertyValue::Bool(false))
            .unwrap()
    );
    assert!(!field.has_context_menu());
    assert_eq!(listed(&field), Some(PropertyValue::Bool(false)));
    assert!(
        field
            .set_property("context_menu", &PropertyValue::Int(1))
            .is_err()
    );
}

#[test]
fn an_application_menu_on_the_field_replaces_the_standard_one() {
    let mut f = Fixture::new(TextField::new().with_text("Jane Doe"));
    let own = f
        .engine
        .set_context_menu(f.field, Menu::new("").item(MenuItem::new("Lookup")));

    f.queue(vec![Fixture::down(MouseButton::Right, TEXT)]);
    f.play();

    let menu = f.menu();

    assert!(f.engine.widgets().is_popup_open(own));
    assert!(!f.engine.widgets().is_popup_open(menu));
}
