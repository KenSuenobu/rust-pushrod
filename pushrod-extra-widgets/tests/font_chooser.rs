// Font Button and Font Chooser Tests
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

//! Tests the font button and the font chooser through the engine, as a user drives them: by
//! mouse and keyboard.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::color::{Color, FontStyle};
use pushrod::engine::Engine;
use pushrod::font::Font;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::properties::Property;
use pushrod::registry::PropertyValue;
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_extra_widgets::font_chooser::{FontButton, FontChooser, FontChooserCallbacks};
use pushrod_widgets::button::Button;
use pushrod_widgets::list_view::ListView;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text_field::TextField;

/// The window's size.
const WINDOW: (u32, u32) = (700, 340);

/// The families registered, besides the built-in Open Sans.
const FAMILIES: [&str; 4] = ["Mono", "Sans", "Serif", "Slab"];

/// Each font the callbacks got, with the widget it came from.
type Log = Vec<(WidgetId, Font)>;

/// Returns a font in the regular style.
fn regular(family: &str, points: u16) -> Font {
    Font::new(family, points, FontStyle::NORMAL)
}

/// An engine with font buttons and choosers whose changes are logged.
struct Harness {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
}

impl Harness {
    fn new() -> Self {
        let engine = Engine::new(size(WINDOW.0, WINDOW.1), 30);

        for family in FAMILIES {
            engine.fonts().load_bytes(family, vec![0, 1, 0, 0]).unwrap();
        }

        Self {
            engine,
            backend: HeadlessBackend::new(size(WINDOW.0, WINDOW.1)),
            log: Log::new(),
        }
    }

    /// Adds a font button or a chooser, and logs its changes.
    fn add(&mut self, widget: impl Widget) -> WidgetId {
        let id = self.engine.add_widget(widget);

        self.watch(id);
        id
    }

    fn watch(&mut self, id: WidgetId) {
        self.engine
            .on_font_change(id, |log: &mut Log, _ui, id, font| log.push((id, font)));
        self.frame();
    }

    /// The mockup's font button, and the chooser inside it.
    fn with_button() -> (Self, WidgetId, WidgetId) {
        let mut h = Self::new();
        let button = FontButton::new(regular("Sans", 11))
            .fonts(h.engine.fonts())
            .at(56, 12);
        let button = h.add(button);
        let chooser = h.button(button).chooser().unwrap();

        (h, button, chooser)
    }

    /// A chooser placed directly in the window.
    fn with_chooser(font: Font) -> (Self, WidgetId) {
        let mut h = Self::new();
        let chooser = FontChooser::new(font).fonts(h.engine.fonts()).at(20, 20);
        let chooser = h.add(chooser);

        (h, chooser)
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

    fn press(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    fn release(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    fn click(&mut self, position: Point) {
        self.press(position);
        self.release(position);
    }

    fn key(&mut self, key: Key) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.send(InputEvent::Text(c.to_string()));
        }
    }

    /// Replaces a field's text by typing; an empty text deletes it.
    fn retype(&mut self, chooser: WidgetId, field: &str, text: &str) {
        let id = self.part(chooser, field);

        assert!(self.engine.widgets().set_focus(id));
        self.field(chooser, field).select(0..99);

        if text.is_empty() {
            self.key(Key::Backspace);
        }

        self.type_text(text);
    }

    fn part(&mut self, of: WidgetId, name: &str) -> WidgetId {
        self.engine.widgets().part(of, name).unwrap()
    }

    fn center(&mut self, id: WidgetId) -> Point {
        let origin = self.engine.widgets().absolute_origin(id);
        let extent = self.engine.widgets().get(id).unwrap().get_size();

        point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        )
    }

    fn list(&mut self, chooser: WidgetId, name: &str) -> &mut ListView {
        let id = self.part(chooser, name);

        self.engine.widgets().get_as_mut::<ListView>(id).unwrap()
    }

    fn field(&mut self, chooser: WidgetId, name: &str) -> &mut TextField {
        let id = self.part(chooser, name);

        self.engine.widgets().get_as_mut::<TextField>(id).unwrap()
    }

    /// Clicks a list's row, which must be in view.
    fn click_row(&mut self, chooser: WidgetId, list: &str, row: usize) {
        let id = self.part(chooser, list);
        let origin = self.engine.widgets().absolute_origin(id);
        let row = self.list(chooser, list).row_origin(row).unwrap();

        self.click(point(origin.x + row.x + 20, origin.y + row.y + 10));
    }

    /// The names in view in the list of families, and the font each is drawn in.
    fn families(&mut self, chooser: WidgetId) -> Vec<(String, String)> {
        use pushrod::composite::TypedParts;
        use pushrod_widgets::list_view::ListRow;

        let rows = self.list(chooser, "families").typed_parts().rows;
        let cache = self.engine.widgets();

        rows.into_iter()
            .filter(|&id| !cache.get(id).unwrap().is_hidden())
            .map(|id| {
                let row = cache.get_as::<ListRow>(id).unwrap();
                // A row does not tell its font, but its debug form does.
                let shown = format!("{row:?}");
                let face = FAMILIES
                    .into_iter()
                    .chain(["Open Sans"])
                    .find(|family| shown.contains(&format!("family: {family:?}")));

                (row.text().to_string(), face.unwrap_or_default().to_string())
            })
            .collect()
    }

    fn names(&mut self, chooser: WidgetId) -> Vec<String> {
        self.families(chooser)
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    }

    /// The rows selected in the lists of families, styles, and sizes.
    fn selected(&mut self, chooser: WidgetId) -> [Option<usize>; 3] {
        ["families", "styles", "sizes"]
            .map(|list| self.list(chooser, list).selected_rows().first().copied())
    }

    /// The font the preview is drawn in.
    fn preview_font(&mut self, chooser: WidgetId) -> Font {
        self.field(chooser, "preview").style().font.unwrap().font
    }

    fn chooser(&mut self, id: WidgetId) -> &mut FontChooser {
        self.engine.widgets().get_as_mut::<FontChooser>(id).unwrap()
    }

    fn button(&mut self, id: WidgetId) -> &mut FontButton {
        self.engine.widgets().get_as_mut::<FontButton>(id).unwrap()
    }

    /// A font button's text, and the font it is drawn in.
    fn name_on(&mut self, button: WidgetId) -> (String, Font) {
        let id = self.part(button, "button");
        let button = self.engine.widgets().get_as::<Button>(id).unwrap();

        (button.get_text(), button.style().font.unwrap().font)
    }

    fn is_open(&mut self, button: WidgetId) -> bool {
        let popover = self.part(button, "popover");

        self.engine.widgets().is_popup_open(popover)
    }

    fn fonts(&mut self) -> Vec<Font> {
        std::mem::take(&mut self.log)
            .into_iter()
            .map(|(_, font)| font)
            .collect()
    }

    /// The pixel drawn at a window position, without the open popover.
    fn pixel(&mut self, x: u32, y: u32) -> Color {
        let image = self
            .engine
            .render_to_image(&mut self.backend, ROOT_WIDGET_ID, 1.0)
            .unwrap();
        let [r, g, b, a] = image.pixel(x, y).unwrap();

        Color::RGBA(r, g, b, a)
    }
}

#[test]
fn choosing_in_the_popover_changes_the_button_as_in_the_mockup() {
    let (mut h, button, chooser) = Harness::with_button();
    let at = h.center(button);

    assert_eq!(
        h.name_on(button),
        ("Sans 11".to_string(), regular("Sans", 13))
    );
    assert_eq!(h.pixel(58, 14), Color::WHITE);

    h.click(at);
    assert!(h.is_open(button));
    assert_eq!(h.pixel(58, 14), Color::BLACK);

    let popover = h.part(button, "popover");

    // 36 pixels left of the button, under it, as drawn.
    assert_eq!(h.engine.widgets().absolute_origin(popover), point(20, 40));
    assert_eq!(h.selected(chooser), [Some(2), Some(0), Some(1)]);

    h.click_row(chooser, "families", 3);
    h.click_row(chooser, "sizes", 3);
    assert_eq!(
        h.log,
        [
            (button, regular("Serif", 11)),
            (button, regular("Serif", 14))
        ]
    );
    assert_eq!(h.button(button).get_value(), &regular("Serif", 14));
    assert_eq!(h.selected(chooser), [Some(3), Some(0), Some(3)]);
    assert_eq!(h.field(chooser, "size").text(), "14");
    assert_eq!(h.preview_font(chooser), regular("Serif", 14));
    // The button shows the font from before until the chooser closes.
    assert_eq!(h.name_on(button).0, "Sans 11");

    h.key(Key::Escape);
    assert!(!h.is_open(button));
    assert_eq!(
        h.name_on(button),
        ("Serif 14".to_string(), regular("Serif", 13))
    );
    assert_eq!(h.pixel(58, 14), Color::WHITE);
}

#[test]
fn a_font_button_closes_on_a_second_click_and_opens_with_the_keyboard() {
    let (mut h, button, chooser) = Harness::with_button();
    let at = h.center(button);

    h.click(at);
    h.click(at);
    assert!(!h.is_open(button));

    let (face, filter) = (h.part(button, "button"), h.part(chooser, "filter"));

    for key in [Key::Char(' '), Key::Return] {
        assert!(h.engine.widgets().set_focus(face));
        h.key(key);
        assert!(h.is_open(button));
        assert_eq!(h.engine.widgets().focused(), Some(filter));
        h.key(Key::Escape);
        assert!(!h.is_open(button));
        assert_eq!(h.engine.widgets().focused(), Some(face));
    }

    h.click(at);
    h.click(point(690, 330));
    assert!(!h.is_open(button));
    assert!(h.fonts().is_empty());
}

#[test]
fn a_press_let_go_outside_leaves_the_button_as_the_popover_is() {
    let (mut h, button, _) = Harness::with_button();
    let at = h.center(button);

    h.press(at);
    h.release(point(690, 330));
    assert!(!h.is_open(button));
    assert_eq!(h.pixel(58, 14), Color::WHITE);

    h.click(at);
    h.press(at);
    h.release(point(690, 330));

    let expected = if h.is_open(button) {
        Color::BLACK
    } else {
        Color::WHITE
    };

    assert_eq!(h.pixel(58, 14), expected);
}

#[test]
fn each_family_is_listed_in_its_own_face() {
    let (mut h, chooser) = Harness::with_chooser(regular("Mono", 12));

    for (name, face) in h.families(chooser) {
        assert_eq!(name, face);
    }

    assert_eq!(h.names(chooser), ["Mono", "Open Sans", "Sans", "Serif"]);
}

#[test]
fn the_filter_lists_matching_families_and_keeps_the_font() {
    let (mut h, chooser) = Harness::with_chooser(regular("Slab", 12));

    // The font's row is scrolled into view.
    assert_eq!(h.names(chooser), ["Open Sans", "Sans", "Serif", "Slab"]);

    h.retype(chooser, "filter", "SAN");
    assert_eq!(h.names(chooser), ["Open Sans", "Sans"]);
    assert_eq!(h.selected(chooser)[0], None);
    assert_eq!(h.chooser(chooser).get_value(), &regular("Slab", 12));

    h.retype(chooser, "filter", "xyz");
    assert!(h.names(chooser).is_empty());
    assert!(h.fonts().is_empty());

    // The rows of the shorter list are the ones chosen.
    h.retype(chooser, "filter", "san");
    h.click_row(chooser, "families", 1);
    assert_eq!(h.fonts(), [regular("Sans", 12)]);

    // Every family again, with the font's in view.
    h.chooser(chooser).set_value(regular("Slab", 12));
    h.retype(chooser, "filter", "");
    assert_eq!(h.names(chooser), ["Open Sans", "Sans", "Serif", "Slab"]);
    assert_eq!(h.selected(chooser)[0], Some(4));
    assert!(h.fonts().is_empty());
}

#[test]
fn a_chooser_that_opens_again_lists_every_family_and_new_ones() {
    let (mut h, button, chooser) = Harness::with_button();
    let at = h.center(button);

    h.click(at);
    h.type_text("mono");
    assert_eq!(h.names(chooser), ["Mono"]);
    h.key(Key::Escape);

    h.engine
        .fonts()
        .load_bytes("Gothic", vec![0, 1, 0, 0])
        .unwrap();
    h.click(at);
    assert_eq!(h.field(chooser, "filter").text(), "");
    assert_eq!(h.list(chooser, "families").row_count(), 6);
    h.list(chooser, "families").scroll_to_row(0);
    h.frame();
    assert_eq!(h.names(chooser)[0], "Gothic");
}

#[test]
fn styles_and_keys_choose_too() {
    let (mut h, chooser) = Harness::with_chooser(regular("Mono", 12));

    h.click_row(chooser, "styles", 2);
    assert_eq!(h.fonts(), [Font::new("Mono", 12, FontStyle::BOLD)]);
    assert_eq!(h.preview_font(chooser).style(), FontStyle::BOLD);
    h.key(Key::Up);
    assert_eq!(h.fonts(), [Font::new("Mono", 12, FontStyle::ITALIC)]);

    let families = h.part(chooser, "families");

    assert!(h.engine.widgets().set_focus(families));
    h.key(Key::End);
    assert_eq!(h.fonts(), [Font::new("Slab", 12, FontStyle::ITALIC)]);
    // Choosing the row already chosen changes nothing.
    h.click_row(chooser, "families", 4);
    assert!(h.fonts().is_empty());
}

#[test]
fn a_size_can_be_typed_and_an_unfinished_one_is_put_back() {
    let (mut h, chooser) = Harness::with_chooser(regular("Mono", 12));

    h.retype(chooser, "size", "36");
    assert_eq!(h.fonts(), [regular("Mono", 3), regular("Mono", 36)]);
    assert_eq!(h.selected(chooser)[2], None);
    assert_eq!(h.preview_font(chooser).size(), 36);

    // Too large: the last digit is refused.
    h.retype(chooser, "size", "289");
    assert_eq!(h.field(chooser, "size").text(), "28");
    h.fonts();

    h.retype(chooser, "size", "");
    assert_eq!(h.field(chooser, "size").text(), "");
    h.key(Key::Tab);
    assert_eq!(h.field(chooser, "size").text(), "28");

    h.retype(chooser, "size", "");
    h.key(Key::Return);
    assert_eq!(h.field(chooser, "size").text(), "28");
    assert!(h.fonts().is_empty());

    h.retype(chooser, "size", "10");
    assert_eq!(h.selected(chooser)[2], Some(0));
}

#[test]
fn the_preview_can_be_edited_and_changes_no_font() {
    let (mut h, chooser) = Harness::with_chooser(regular("Mono", 12));

    assert_eq!(h.field(chooser, "preview").text(), "The quick brown fox");
    h.retype(chooser, "preview", "Jane 123");
    h.key(Key::Return);
    assert_eq!(h.field(chooser, "preview").text(), "Jane 123");
    assert!(h.fonts().is_empty());

    // The text stays when the font changes.
    h.click_row(chooser, "families", 2);
    assert_eq!(h.field(chooser, "preview").text(), "Jane 123");
    assert_eq!(h.preview_font(chooser), regular("Sans", 12));
}

#[test]
fn a_chooser_works_in_a_modal_dialog() {
    let mut h = Harness::new();
    let dialog = h.engine.add_widget(Panel::new().at(20, 20).size(480, 290));
    let chooser = FontChooser::new(regular("Sans", 11))
        .fonts(h.engine.fonts())
        .at(10, 10);
    let chooser = h.engine.widgets().add_child(dialog, Box::new(chooser));
    let close = h.engine.widgets().add_child(
        dialog,
        Box::new(Button::new("OK").at(300, 250).dismisses_dialog()),
    );

    h.watch(chooser);
    h.engine.widgets().get_mut(dialog).unwrap().set_hidden(true);
    h.engine.widgets().open_modal(dialog).unwrap();
    h.frame();

    h.type_text("ser");
    h.click_row(chooser, "families", 0);
    assert_eq!(h.log, [(chooser, regular("Serif", 11))]);

    let at = h.center(close);

    h.click(at);
    assert_eq!(h.engine.widgets().top_modal(), None);
    assert_eq!(h.chooser(chooser).get_value(), &regular("Serif", 11));
}

#[test]
fn setting_the_font_from_code_updates_the_parts_and_reports_nothing() {
    let (mut h, button, chooser) = Harness::with_button();
    let at = h.center(button);
    let bold = Font::new("Mono", 10, FontStyle::BOLD);

    h.click(at);
    h.button(button).set_value(bold.clone());
    h.frame();
    assert_eq!(h.selected(chooser), [Some(0), Some(2), Some(0)]);
    assert_eq!(h.name_on(button).0, "Mono Bold 10");
    assert_eq!(h.preview_font(chooser), bold);

    // Neither a style nor a family that is listed: kept, with nothing selected.
    let other = Font::new("Nowhere", 13, FontStyle::BOLD | FontStyle::ITALIC);

    h.button(button).set_value(other.clone());
    h.frame();
    assert_eq!(h.selected(chooser), [None, None, None]);
    assert_eq!(h.name_on(button).0, "Nowhere Bold Italic 13");
    assert_eq!(h.name_on(button).1.family(), "");
    assert_eq!(h.button(button).get_value(), &other);
    assert!(h.fonts().is_empty());
}

#[test]
fn the_default_family_is_selected_by_its_name() {
    let (mut h, chooser) = Harness::with_chooser(Font::default());

    assert_eq!(h.selected(chooser), [Some(1), Some(0), Some(3)]);
    h.click_row(chooser, "sizes", 0);
    // The family is still the default one, whatever it is later.
    assert_eq!(h.fonts(), [regular("", 10)]);
}

#[test]
fn both_events_are_emitted_under_the_font_buttons_id() {
    let (mut h, button, chooser) = Harness::with_button();
    let at = h.center(button);

    h.engine
        .on_value_change(button, |log: &mut Log, _ui| log.push((0, Font::default())));
    h.click(at);
    h.click_row(chooser, "styles", 1);

    let italic = Font::new("Sans", 11, FontStyle::ITALIC);

    assert_eq!(h.log.len(), 2);
    assert!(h.log.contains(&(button, italic)) && h.log.contains(&(0, Font::default())));
}

#[test]
fn disabled_widgets_do_nothing() {
    let (mut h, button, _) = Harness::with_button();
    let at = h.center(button);

    h.click(at);
    h.button(button).set_enabled(false);
    h.frame();
    assert!(!h.is_open(button));
    h.click(at);
    assert!(!h.is_open(button));
    h.button(button).set_enabled(true);
    h.frame();
    h.click(at);
    assert!(h.is_open(button));

    let (mut h, chooser) = Harness::with_chooser(regular("Mono", 12));

    h.chooser(chooser).set_enabled(false);
    h.frame();
    h.click_row(chooser, "families", 2);
    assert_eq!(h.chooser(chooser).get_value(), &regular("Mono", 12));
    assert!(h.fonts().is_empty());
}

#[test]
fn right_to_left_the_chooser_is_mirrored() {
    let (mut h, chooser) = Harness::with_chooser(regular("Mono", 12));

    h.engine
        .set_layout_direction(pushrod::layout::LayoutDirection::Rtl);
    h.frame();
    assert_eq!(
        h.list(chooser, "families").get_origin(),
        point(434 - 13 - 200, 41)
    );
    assert_eq!(
        h.list(chooser, "sizes").get_origin(),
        point(434 - 351 - 70, 53)
    );
    h.click_row(chooser, "families", 2);
    assert_eq!(h.fonts(), [regular("Sans", 12)]);
}

#[test]
fn properties_read_and_write_both_widgets() {
    let mut h = Harness::new();
    let ids = [
        h.add(FontButton::new(Font::default())),
        h.add(FontChooser::new(Font::default()).at(0, 40)),
    ];
    let text = |text: &str| PropertyValue::Text(text.into());

    for id in ids {
        let widget = h.engine.widgets().get_mut(id).unwrap();

        for (name, value) in [
            ("font_family", text("Serif")),
            ("font_size", PropertyValue::Int(18)),
            ("font_style", text("Bold Italic")),
        ] {
            assert_eq!(widget.set_property(name, &value), Ok(true));
            assert_eq!(widget.set_property(name, &value), Ok(false));
        }

        for (name, value) in [
            ("font_family", PropertyValue::Int(1)),
            ("font_size", PropertyValue::Int(0)),
            ("font_size", PropertyValue::Int(289)),
            ("font_style", text("oblique")),
        ] {
            assert!(widget.set_property(name, &value).is_err(), "{name}");
        }

        let properties = widget.properties();

        assert!(properties.contains(&Property::text("font_family", "Serif")));
        assert!(properties.contains(&Property::int("font_size", 18)));
        assert!(properties.contains(&Property::text("font_style", "bold italic")));
    }

    h.frame();
    assert!(h.fonts().is_empty());
}
