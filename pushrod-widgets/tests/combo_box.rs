// Pushrod Widgets
// Choice button tests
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
//! Tests for the `ComboBox`: typing filters the list, the arrow button and the keys open it,
//! choosing fills the field, the events, the parts, and where the list goes.

use pushrod::appearance::StateStyle;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::color::Color;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, Event};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::layout::LayoutDirection;
use pushrod::registry::PropertyValue;
use pushrod::widget::{Behavior, VisualState, Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::combo_box::{BUTTON_PART, ComboBox, ComboBoxParts, FIELD_PART, LIST_PART};
use pushrod_widgets::container::Container;
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::list_view::{ListRow, ListView};
use pushrod_widgets::text_field::TextField;

/// What the callbacks saw, in order.
type Log = Vec<String>;

/// The fonts of the mockup, and some more.
const FONTS: [&str; 5] = ["Courier", "Courier New", "Geneva", "Helvetica", "Times"];

/// A 400 by 300 window with a combo box of fonts showing "Helvetica" at (60, 20), and a default
/// button and a cancel button at the bottom.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    combo: WidgetId,
    ok: WidgetId,
}

impl Fixture {
    /// Builds the window with the combo box in the usual place.
    fn new() -> Self {
        Self::with(
            ComboBox::new(FONTS)
                .with_text("Helvetica")
                .at(60, 20)
                .size(180, 26),
        )
    }

    /// Builds the window around a combo box and draws the first frames.
    fn with(combo: ComboBox) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(400, 300), 60);
        let combo = engine.add_widget(combo);

        Self::around(engine, combo)
    }

    /// Adds the buttons and the event log to a window that has a combo box.
    fn around(mut engine: Engine<Log>, combo: WidgetId) -> Self {
        let mut ok = Button::new("OK").at(300, 260).size(80, 24);
        let mut cancel = Button::new("Cancel").at(200, 260).size(80, 24);

        ok.set_behavior(ok.behavior() | Behavior::DEFAULT_ACTION | Behavior::FOCUSABLE);
        cancel.set_behavior(cancel.behavior() | Behavior::CANCEL_ACTION);

        let ok = engine.add_widget(ok);

        engine.add_widget(cancel);
        engine.on_event(move |log: &mut Log, ui, event| match event {
            Event::TextChanged { id } if *id == combo => {
                let combo = ui.widgets().get_as::<ComboBox>(combo).unwrap();

                log.push(format!("text {}", combo.text()));
            }
            Event::SelectionChanged { id } if *id == combo => {
                let combo = ui.widgets().get_as::<ComboBox>(combo).unwrap();

                log.push(format!("chose {:?} {}", combo.selected(), combo.text()));
            }
            Event::Engine(EngineEvent::MenuOpened { .. }) => log.push("opened".into()),
            Event::Engine(EngineEvent::MenuClosed { .. }) => log.push("closed".into()),
            Event::Engine(EngineEvent::ActionTriggered { cancel, .. }) => {
                log.push(format!("action cancel={cancel}"));
            }
            _ => {}
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(400, 300)),
            log: Log::new(),
            combo,
            ok,
        };

        fixture.frame();
        fixture.log.clear();
        fixture
    }

    /// Draws frames and delivers the events they queue, until the widgets have settled.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.run_idle(&mut self.log);
        }
    }

    /// Sends an input event, then draws.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Presses a key with modifiers.
    fn key_with(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.key_with(key, Modifiers::empty());
    }

    /// Types text as a keyboard does: a key press and its text for each character.
    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.key(Key::Char(c.to_ascii_lowercase()));
            self.send(InputEvent::Text(c.to_string()));
        }
    }

    /// Focuses the field and empties it, with the list closed and the log clear.
    fn clear_field(&mut self) {
        let field = self.parts().field;

        self.engine
            .widgets()
            .get_as_mut::<ComboBox>(self.combo)
            .unwrap()
            .set_text("");
        self.engine.widgets().set_focus(field);
        self.frame();
        self.log.clear();
    }

    /// Presses the left button at a point.
    fn press_at(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Releases the left button at a point.
    fn release_at(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// The rectangle of a widget, in window coordinates.
    fn rect(&mut self, id: WidgetId) -> Rect {
        let origin = self.engine.widgets().absolute_origin(id);
        let size = self.engine.widgets().get(id).unwrap().get_size();

        Rect::new(origin.x, origin.y, size.w, size.h)
    }

    /// The middle of a widget, in window coordinates.
    fn middle(&mut self, id: WidgetId) -> Point {
        let rect = self.rect(id);

        point(rect.x + rect.w as i32 / 2, rect.y + rect.h as i32 / 2)
    }

    /// Clicks the middle of a widget.
    fn click(&mut self, id: WidgetId) {
        let position = self.middle(id);

        self.press_at(position);
        self.release_at(position);
    }

    /// The combo box.
    fn combo(&mut self) -> &mut ComboBox {
        self.engine
            .widgets()
            .get_as_mut::<ComboBox>(self.combo)
            .unwrap()
    }

    /// The combo box's parts.
    fn parts(&mut self) -> ComboBoxParts {
        self.combo().typed_parts()
    }

    /// The IDs of the list's rows that show an item.
    fn rows(&mut self) -> Vec<WidgetId> {
        let list = self.parts().list;
        let rows = self
            .engine
            .widgets()
            .get_as::<ListView>(list)
            .unwrap()
            .typed_parts()
            .rows;

        rows.into_iter()
            .filter(|&id| !self.engine.widgets().get(id).unwrap().is_hidden())
            .collect()
    }

    /// The text of each row the list shows, with `*` before a highlighted one; empty while the
    /// list is closed.
    fn listed(&mut self) -> Vec<String> {
        if !self.combo().is_open() {
            return Vec::new();
        }

        self.rows()
            .into_iter()
            .map(|id| {
                let row = self.engine.widgets().get_as::<ListRow>(id).unwrap();

                format!("{}{}", if row.is_selected() { "*" } else { "" }, row.text())
            })
            .collect()
    }

    /// The text in the field.
    fn field_text(&mut self) -> String {
        let field = self.parts().field;

        self.engine
            .widgets()
            .get_as::<TextField>(field)
            .unwrap()
            .text()
    }

    /// Returns and clears the log.
    fn take_log(&mut self) -> Log {
        std::mem::take(&mut self.log)
    }
}

#[test]
fn it_starts_closed_with_its_text() {
    let mut f = Fixture::new();
    let list = f.parts().list;

    assert_eq!(f.field_text(), "Helvetica");
    assert_eq!(f.combo().text(), "Helvetica");
    assert_eq!(f.combo().selected(), Some(3));
    assert!(!f.combo().is_open());
    assert!(f.engine.widgets().get(list).unwrap().is_hidden());
}

#[test]
fn the_parts_are_named_and_retrievable() {
    let mut f = Fixture::new();
    let (combo, parts) = (f.combo, f.parts());
    let cache = f.engine.widgets();

    assert_eq!(cache.part(combo, FIELD_PART), Some(parts.field));
    assert_eq!(cache.part(combo, BUTTON_PART), Some(parts.button));
    assert_eq!(cache.part(combo, LIST_PART), Some(parts.list));
    assert!(cache.get_as::<TextField>(parts.field).is_some());
    assert!(cache.get_as::<GlyphButton>(parts.button).is_some());
    assert!(cache.get_as::<ListView>(parts.list).is_some());
}

#[test]
fn the_parts_are_laid_out_as_in_the_mockup() {
    let mut f = Fixture::new();
    let parts = f.parts();

    f.click(parts.button);

    // The field's edit area is inset by its 2-pixel focus ring: 62 to 216, then the button.
    assert_eq!(f.rect(parts.field), Rect::new(60, 20, 158, 26));
    assert_eq!(f.rect(parts.button), Rect::new(216, 22, 22, 22));
    // Two pixels below the 22-pixel edit area, as wide as it and the button together.
    assert_eq!(f.rect(parts.list), Rect::new(62, 46, 176, 102));
}

#[test]
fn typing_filters_the_list_and_highlights_the_first_match() {
    let mut f = Fixture::new();

    f.clear_field();
    f.type_text("Co");

    assert_eq!(f.listed(), ["*Courier", "Courier New"]);
    assert_eq!(f.take_log(), ["opened", "text C", "text Co"]);

    f.type_text("urier ");
    assert_eq!(f.listed(), ["*Courier New"]);
    assert_eq!(f.field_text(), "Courier ");
}

#[test]
fn filtering_ignores_case() {
    let mut f = Fixture::new();

    f.clear_field();
    f.type_text("hEL");

    assert_eq!(f.listed(), ["*Helvetica"]);
}

#[test]
fn backspace_edits_the_field_and_widens_the_filter_while_the_list_is_open() {
    let mut f = Fixture::new();

    f.clear_field();
    f.type_text("Courier N");
    assert_eq!(f.listed(), ["*Courier New"]);

    f.key(Key::Backspace);
    f.key(Key::Backspace);

    assert_eq!(f.field_text(), "Courier");
    assert_eq!(f.listed(), ["*Courier", "Courier New"]);
}

#[test]
fn text_with_no_match_closes_the_list_and_is_kept() {
    let mut f = Fixture::new();

    f.clear_field();
    f.type_text("Gx");

    assert!(!f.combo().is_open());
    assert_eq!(f.combo().text(), "Gx");
    assert_eq!(f.combo().selected(), None);
    assert_eq!(f.take_log(), ["opened", "text G", "closed", "text Gx"]);
}

#[test]
fn typing_an_item_in_full_highlights_it_rather_than_the_first_match() {
    let mut f = Fixture::with(ComboBox::new(["Times New", "Times"]).at(60, 20));

    f.clear_field();
    f.type_text("Times");

    assert_eq!(f.listed(), ["Times New", "*Times"]);
}

#[test]
fn the_arrow_opens_every_item_and_closes_again() {
    let mut f = Fixture::new();
    let parts = f.parts();

    f.click(parts.button);

    assert_eq!(
        f.listed(),
        ["Courier", "Courier New", "Geneva", "*Helvetica", "Times"]
    );
    assert_eq!(f.engine.widgets().focused(), Some(parts.field));
    assert!(
        f.engine
            .widgets()
            .get(parts.button)
            .unwrap()
            .state()
            .contains(VisualState::PRESSED)
    );

    f.click(parts.button);

    assert!(!f.combo().is_open());
    assert!(
        !f.engine
            .widgets()
            .get(parts.button)
            .unwrap()
            .state()
            .contains(VisualState::PRESSED)
    );
    assert_eq!(f.take_log(), ["opened", "closed"]);
}

#[test]
fn clicking_an_item_fills_the_field() {
    let mut f = Fixture::new();
    let parts = f.parts();

    f.click(parts.button);

    let geneva = f.rows()[2];

    f.click(geneva);

    assert_eq!(f.field_text(), "Geneva");
    assert!(!f.combo().is_open());
    assert_eq!(f.engine.widgets().focused(), Some(parts.field));
    assert_eq!(f.take_log(), ["opened", "closed", "chose Some(2) Geneva"]);
}

#[test]
fn clicking_the_highlighted_item_chooses_it_too() {
    let mut f = Fixture::new();

    f.clear_field();
    f.type_text("Co");
    f.take_log();

    let first = f.rows()[0];

    f.click(first);

    assert_eq!(f.take_log(), ["closed", "chose Some(0) Courier"]);
}

#[test]
fn releasing_off_the_pressed_item_chooses_nothing() {
    let mut f = Fixture::new();
    let parts = f.parts();

    f.click(parts.button);

    let row = f.rows()[0];
    let position = f.middle(row);

    f.press_at(position);
    f.release_at(point(390, 200));

    assert!(f.combo().is_open());
    assert_eq!(f.field_text(), "Helvetica");
}

#[test]
fn the_keyboard_opens_the_list_and_chooses() {
    let mut f = Fixture::new();
    let field = f.parts().field;

    f.engine.widgets().set_focus(field);
    f.frame();
    f.key(Key::Down);
    assert_eq!(f.listed()[3], "*Helvetica");

    f.key(Key::Up);
    assert_eq!(f.listed()[2], "*Geneva");
    // The text changes only once an item is chosen.
    assert_eq!(f.field_text(), "Helvetica");

    f.key(Key::PageUp);
    f.key(Key::Return);

    assert_eq!(f.field_text(), "Courier");
    // Return chose an item, so it did not press the default button.
    assert_eq!(f.take_log(), ["opened", "closed", "chose Some(0) Courier"]);

    f.key(Key::Return);
    assert_eq!(f.take_log(), ["action cancel=false"]);
}

#[test]
fn escape_closes_the_list_before_it_cancels_the_form() {
    let mut f = Fixture::new();

    f.clear_field();
    f.type_text("Co");
    f.take_log();

    f.key(Key::Escape);
    assert_eq!(f.take_log(), ["closed"]);
    assert_eq!(f.combo().text(), "Co");

    f.key(Key::Escape);
    assert_eq!(f.take_log(), ["action cancel=true"]);
}

#[test]
fn tab_leaves_the_field_closes_the_list_and_keeps_the_text() {
    let mut f = Fixture::new();

    f.clear_field();
    f.type_text("Co");
    f.key(Key::Tab);

    assert!(!f.combo().is_open());
    assert_eq!(f.combo().text(), "Co");
    assert_ne!(f.engine.widgets().focused(), Some(f.parts().field));
}

#[test]
fn moving_the_focus_from_code_closes_the_list() {
    let mut f = Fixture::new();
    let ok = f.ok;

    f.clear_field();
    f.type_text("Co");
    f.engine.widgets().set_focus(ok);
    f.frame();

    assert!(!f.combo().is_open());
    assert_eq!(f.engine.widgets().focused(), Some(ok));
}

#[test]
fn a_press_outside_closes_the_list_and_keeps_the_text() {
    let mut f = Fixture::new();
    let ok = f.ok;

    f.clear_field();
    f.type_text("Co");
    f.take_log();
    f.click(ok);

    assert!(!f.combo().is_open());
    assert_eq!(f.combo().text(), "Co");
    assert_eq!(f.take_log(), ["closed"]);
}

#[test]
fn selection_keys_and_the_context_menu_still_belong_to_the_field() {
    let mut f = Fixture::new();

    f.clear_field();
    f.type_text("Co");
    f.key_with(Key::Left, Modifiers::SHIFT);

    let field = f.parts().field;
    let selected = f
        .engine
        .widgets()
        .get_as::<TextField>(field)
        .unwrap()
        .selected_text();

    assert_eq!(selected, "o");
    assert!(f.combo().is_open());

    // The field's context menu replaces the list and takes the keys.
    f.key(Key::Menu);
    assert!(!f.combo().is_open());

    f.key(Key::Down);
    assert!(!f.combo().is_open(), "Down went to the menu");
    assert_eq!(f.engine.widgets().open_popups().len(), 1);
}

#[test]
fn the_list_stays_open_when_a_press_focuses_a_container() {
    let mut engine: Engine<Log> = Engine::new(size(400, 300), 60);
    let outer = engine.add_widget(Container::new(
        point(10, 10),
        size(300, 220),
        size(300, 220),
    ));
    let content = engine
        .widgets()
        .get_as::<Container>(outer)
        .unwrap()
        .content();
    let combo = engine
        .widgets()
        .add_child(content, Box::new(ComboBox::new(FONTS).at(20, 20)));

    if let Some(outer) = engine.widgets().get_mut(outer) {
        outer.set_behavior(outer.behavior() | Behavior::FOCUSABLE);
    }

    let mut f = Fixture::around(engine, combo);
    let button = f.parts().button;

    f.click(button);
    assert!(f.combo().is_open());

    let row = f.rows()[1];

    f.click(row);
    assert_eq!(f.field_text(), "Courier New");
}

#[test]
fn items_can_be_added_and_removed_while_the_list_is_open() {
    let mut f = Fixture::new();

    f.clear_field();
    f.type_text("Co");

    f.combo().add_item("Copperplate");
    f.frame();
    assert_eq!(f.listed(), ["*Courier", "Courier New", "Copperplate"]);

    assert_eq!(f.combo().remove_item(0).as_deref(), Some("Courier"));
    assert_eq!(f.combo().remove_item(99), None);
    f.frame();
    assert_eq!(f.listed(), ["*Courier New", "Copperplate"]);

    // Return chooses by the list as it is now.
    f.key(Key::Return);
    assert_eq!(f.combo().text(), "Courier New");
    assert_eq!(f.combo().selected(), Some(0));
}

#[test]
fn an_empty_combo_box_is_a_text_field() {
    let mut f = Fixture::with(ComboBox::new(Vec::<String>::new()).at(60, 20));
    let button = f.parts().button;

    f.click(button);
    assert!(!f.combo().is_open());

    f.type_text("Any");
    assert_eq!(f.combo().text(), "Any");
    assert_eq!(f.take_log(), ["text A", "text An", "text Any"]);
}

#[test]
fn text_set_from_code_reaches_the_field_and_emits_nothing() {
    let mut f = Fixture::new();

    f.combo().set_text("Geneva");
    assert_eq!(f.combo().text(), "Geneva");
    f.frame();

    assert_eq!(f.field_text(), "Geneva");
    assert!(!f.combo().is_open());
    assert!(f.take_log().is_empty());
}

#[test]
fn text_is_a_property() {
    let mut f = Fixture::new();
    let text = PropertyValue::Text("Palatino".into());

    assert_eq!(f.combo().set_property("text", &text), Ok(true));
    assert_eq!(f.combo().set_property("text", &text), Ok(false));
    assert!(
        f.combo()
            .set_property("text", &PropertyValue::Int(1))
            .is_err()
    );

    let listed = f
        .combo()
        .properties()
        .into_iter()
        .find(|p| p.name == "text")
        .map(|p| p.value);

    assert_eq!(listed, Some(text));
}

#[test]
fn show_list_opens_it_from_code() {
    let mut f = Fixture::new();

    f.combo().show_list();
    f.frame();

    assert_eq!(f.listed().len(), 5);
    assert!(f.engine.widgets().close_popups());
    f.frame();
    assert!(!f.combo().is_open());
}

#[test]
fn a_long_list_scrolls_and_keeps_the_highlight_in_view() {
    let mut f = Fixture::with(
        ComboBox::new((1..=50).map(|n| format!("Size {n}")))
            .max_visible_rows(4)
            .at(60, 20),
    );
    let list = f.parts().list;

    f.clear_field();
    f.key(Key::Up);
    assert_eq!(f.rows().len(), 4);

    f.key(Key::Up);
    assert_eq!(f.listed(), ["Size 47", "Size 48", "Size 49", "*Size 50"]);
    assert_eq!(f.rect(list).h, 4 * 20 + 2);

    f.key(Key::Return);
    assert_eq!(f.combo().text(), "Size 50");
}

#[test]
fn the_list_opens_above_when_only_that_side_has_the_room() {
    let mut f = Fixture::with(ComboBox::new(FONTS).at(60, 230).size(180, 26));
    let parts = f.parts();

    f.click(parts.button);
    assert_eq!(f.rect(parts.list), Rect::new(62, 128, 176, 102));

    let last = f.rows()[4];

    f.click(last);
    assert_eq!(f.field_text(), "Times");
}

#[test]
fn right_to_left_the_button_is_at_the_left() {
    let mut f = Fixture::new();
    let parts = f.parts();

    f.engine
        .widgets()
        .set_layout_direction(LayoutDirection::Rtl);
    f.frame();

    let (field, button) = (f.rect(parts.field), f.rect(parts.button));

    assert!(button.x < field.x + field.w as i32 / 2);

    f.click(parts.button);

    let row = f.rows()[0];

    f.click(row);
    assert_eq!(f.field_text(), "Courier");
}

#[test]
fn a_disabled_combo_box_ignores_its_parts_input() {
    let mut f = Fixture::new();
    let parts = f.parts();

    f.click(parts.button);
    f.combo().set_enabled(false);
    f.frame();

    assert!(!f.combo().is_open());
    f.click(parts.button);
    f.click(parts.field);
    f.type_text("x");
    assert!(!f.combo().is_open());
    assert_eq!(f.field_text(), "Helvetica");

    f.combo().set_enabled(true);
    f.frame();
    f.click(parts.button);
    assert!(f.combo().is_open());
}

#[test]
fn every_part_can_be_restyled() {
    let mut f = Fixture::new();
    let parts = f.parts();
    let red = Color::RGB(200, 0, 0);
    let cache = f.engine.widgets();

    cache
        .get_as_mut::<GlyphButton>(parts.button)
        .unwrap()
        .set_font_color(red);
    cache
        .get_as_mut::<ListView>(parts.list)
        .unwrap()
        .set_row_height(30);

    for id in [parts.field, parts.list] {
        cache.get_mut(id).unwrap().set_style(
            VisualState::empty(),
            StateStyle::default().with_foreground(red),
        );
    }

    f.click(parts.button);

    // The list is sized for the new row height.
    assert_eq!(f.rect(parts.list).h, 5 * 30 + 2);
    assert_eq!(
        f.engine
            .widgets()
            .get(parts.field)
            .unwrap()
            .style()
            .foreground,
        Some(red)
    );
}
