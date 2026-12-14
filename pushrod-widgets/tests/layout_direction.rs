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

//! Right-to-left layout of the standard widgets (issue #471): the scroll bar moves to the left,
//! menus run and open leftward, dialog buttons come in reverse order, sliders increase
//! leftward, text fields start at the right, and the expander's triangle is mirrored.

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers};
use pushrod::layout::LayoutDirection;
use pushrod::paint::with_painting_direction;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::alert::{Alert, AlertKind};
use pushrod_widgets::container::Container;
use pushrod_widgets::expander::Expander;
use pushrod_widgets::list_view::{ListView, VecModel};
use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};
use pushrod_widgets::slider::Slider;
use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};
use pushrod_widgets::text_field::TextField;

/// A 400 by 300 window.
struct Window {
    engine: Engine,
    backend: HeadlessBackend,
}

impl Window {
    /// Builds the window.
    ///
    /// # Arguments
    ///
    /// * `direction` - The engine's direction.
    ///
    /// # Returns
    ///
    /// The window.
    fn new(direction: LayoutDirection) -> Self {
        let mut engine: Engine = Engine::new(size(400, 300), 60);

        engine.set_layout_direction(direction);

        Self {
            engine,
            backend: HeadlessBackend::new(size(400, 300)),
        }
    }

    /// Draws a few frames and delivers their events, so parts and menus settle.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.run_idle(&mut ());
        }
    }

    /// Presses a key.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifiers held.
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.engine.dispatch(
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat: false,
            },
            &mut (),
        );
        self.frame();
    }

    /// Returns a `Widget`'s rectangle in window coordinates.
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget`.
    ///
    /// # Returns
    ///
    /// Its rectangle.
    fn rect(&mut self, id: WidgetId) -> Rect {
        let origin = self.engine.widgets().absolute_origin(id);
        let size = self.engine.widgets().get(id).unwrap().get_size();

        Rect::new(origin.x, origin.y, size.w, size.h)
    }

    /// Returns whether a menu is open.
    ///
    /// # Arguments
    ///
    /// * `menu` - The menu.
    ///
    /// # Returns
    ///
    /// `true` while it is open.
    fn is_open(&mut self, menu: WidgetId) -> bool {
        self.engine.widgets().is_popup_open(menu)
    }
}

/// Paints a `Widget` the way the cache does: in its own direction.
///
/// # Arguments
///
/// * `widget` - The `Widget`.
///
/// # Returns
///
/// What it painted.
fn painted(widget: &dyn Widget) -> Vec<PaintCall> {
    let mut p = RecordingPainter::default();

    with_painting_direction(widget.is_rtl(), || widget.paint(&mut p));
    p.calls
}

#[test]
fn a_list_puts_its_scroll_bar_on_the_left() {
    for (direction, expected_x) in [(LayoutDirection::Ltr, 210 - 16), (LayoutDirection::Rtl, 10)] {
        let mut w = Window::new(direction);
        let model = VecModel::new((0..50).map(|n| format!("Row {n}")));
        let list = w
            .engine
            .add_widget(ListView::new(model).at(10, 10).size(200, 102));

        w.frame();

        let parts = w
            .engine
            .widgets()
            .get_as::<ListView>(list)
            .unwrap()
            .typed_parts();
        let bar = w.rect(parts.scroll);
        let row = w.rect(parts.rows[0]);

        assert_eq!(bar.x, expected_x, "{direction:?}");

        if direction == LayoutDirection::Rtl {
            assert!(
                row.x >= bar.x + bar.w as i32 - 1,
                "rows are right of the bar"
            );
        } else {
            assert!(
                row.x + (row.w as i32) <= bar.x + 1,
                "rows are left of the bar"
            );
        }
    }
}

#[test]
fn a_container_puts_its_vertical_scroll_bar_on_the_left() {
    let mut w = Window::new(LayoutDirection::Rtl);
    let container = w.engine.add_widget(Container::new(
        point(10, 10),
        size(200, 100),
        size(300, 600),
    ));

    w.frame();

    let parts = w
        .engine
        .widgets()
        .get_as::<Container>(container)
        .unwrap()
        .typed_parts();
    let vertical = w.rect(parts.vertical);
    let content = w.rect(parts.content);

    assert_eq!(vertical.x, 10);
    assert!(content.x >= vertical.x + vertical.w as i32);
}

#[test]
fn a_table_puts_its_scroll_bar_on_the_left_and_keeps_its_columns() {
    let mut w = Window::new(LayoutDirection::Rtl);
    let model = VecTable::new((0..40).map(|n| [format!("File {n:03}"), format!("{n}")]));
    let table = w.engine.add_widget(
        TableView::new(model)
            .at(10, 10)
            .size(300, 126)
            .column(TableColumn::new("Name", 150))
            .column(TableColumn::new("Size", 80)),
    );

    w.frame();

    let parts = w
        .engine
        .widgets()
        .get_as::<TableView>(table)
        .unwrap()
        .typed_parts();
    let bar = w.rect(parts.scroll);
    let (name, size_header) = (w.rect(parts.headers[0]), w.rect(parts.headers[1]));

    assert_eq!(bar.x, 10);
    assert_eq!(name.x, bar.x + bar.w as i32);
    assert!(name.x < size_header.x, "the columns keep their order");
}

#[test]
fn dialog_buttons_come_in_reverse_order() {
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        let mut w = Window::new(direction);
        let alert = w.engine.add_widget(Alert::new(
            AlertKind::Warning,
            "Delete the file?",
            "",
            &["OK", "Cancel"],
            0,
        ));

        w.frame();

        let parts = w
            .engine
            .widgets()
            .get_as::<Alert>(alert)
            .unwrap()
            .typed_parts();
        let (ok, cancel) = (w.rect(parts.buttons[0]), w.rect(parts.buttons[1]));
        let (icon, frame) = (w.rect(parts.icon), w.rect(alert));
        let middle = frame.x + frame.w as i32 / 2;

        if direction == LayoutDirection::Rtl {
            assert!(cancel.x < ok.x, "Cancel is left of OK");
            assert!(cancel.x < middle, "the buttons are at the lower left");
            assert!(icon.x > middle, "the icon is at the right");
        } else {
            assert!(ok.x < cancel.x, "OK is left of Cancel");
            assert!(cancel.x > middle, "the buttons are at the lower right");
            assert!(icon.x < middle);
        }
    }
}

/// Builds a right-to-left window with a File and an Edit menu across the top; File holds a
/// submenu.
///
/// # Returns
///
/// The window, the bar, and the File menu, its submenu, and the Edit menu.
fn menus() -> (Window, WidgetId, WidgetId, WidgetId, WidgetId) {
    let mut w = Window::new(LayoutDirection::Rtl);
    let bar = w.engine.add_widget(
        MenuBar::new()
            .size(400, 24)
            .menu(Menu::new("_File").item(MenuItem::new("_New")).item(
                MenuItem::new("_Recent").submenu(Menu::new("Recent").item(MenuItem::new("_One"))),
            ))
            .menu(Menu::new("_Edit").item(MenuItem::new("_Undo"))),
    );
    let menus = w.engine.widgets().get_as::<MenuBar>(bar).unwrap().menus();
    let recent_item = w.engine.widgets().get_as::<Menu>(menus[0]).unwrap().items()[1];
    let recent = w
        .engine
        .widgets()
        .get_as::<MenuItem>(recent_item)
        .unwrap()
        .submenu_id()
        .unwrap();

    w.frame();

    (w, bar, menus[0], recent, menus[1])
}

#[test]
fn menu_titles_run_from_the_right_and_menus_open_leftward() {
    let (mut w, bar, file, recent, _edit) = menus();
    let titles = w.engine.widgets().get_as::<MenuBar>(bar).unwrap().titles();
    let (file_title, edit_title) = (w.rect(titles[0]), w.rect(titles[1]));

    assert!(file_title.x > edit_title.x, "File is at the right");
    assert!(file_title.x + file_title.w as i32 > 390);

    // Alt+F opens File under its title, right edges lined up; the keyboard opens the submenu
    // with Left, toward where it opens.
    w.key(Key::Char('f'), Modifiers::ALT);

    assert!(w.is_open(file));

    let menu = w.rect(file);

    assert_eq!(menu.x + menu.w as i32, file_title.x + file_title.w as i32);

    w.key(Key::Down, Modifiers::empty());
    w.key(Key::Left, Modifiers::empty());

    assert!(w.is_open(recent));

    let submenu = w.rect(recent);

    assert!(
        submenu.x + (submenu.w as i32) <= menu.x + 1,
        "it opens leftward"
    );

    // Right goes back.
    w.key(Key::Right, Modifiers::empty());

    assert!(!w.is_open(recent));
    assert!(w.is_open(file));
}

#[test]
fn left_moves_to_the_next_menu_right_to_left() {
    let (mut w, _bar, file, _recent, edit) = menus();

    w.key(Key::Char('f'), Modifiers::ALT);
    w.key(Key::Left, Modifiers::empty());

    assert!(w.is_open(edit));
    assert!(!w.is_open(file));

    w.key(Key::Right, Modifiers::empty());

    assert!(w.is_open(file));
}

#[test]
fn a_menu_item_label_and_submenu_arrow_are_mirrored() {
    let (mut w, _bar, file, _recent, _edit) = menus();
    let items = w.engine.widgets().get_as::<Menu>(file).unwrap().items();
    let item = w.engine.widgets().get(items[1]).unwrap();
    let width = item.get_size().w as i32;
    let calls = painted(item);
    let label = calls
        .iter()
        .find_map(|call| match call {
            PaintCall::Text(rect, text, _) if text.contains("Recent") => Some(*rect),
            _ => None,
        })
        .unwrap();

    assert!(
        label.x + label.w as i32 > width - 30,
        "the label ends at the right"
    );

    // The arrow is drawn as vertical lines at the left end.
    let arrow = calls
        .iter()
        .filter_map(|call| match call {
            PaintCall::Line(from, to, _) if from.x == to.x => Some(from.x),
            _ => None,
        })
        .collect::<Vec<_>>();

    assert!(!arrow.is_empty());
    assert!(arrow.iter().all(|&x| x < width / 2));
}

#[test]
fn a_slider_increases_leftward() {
    let mut w = Window::new(LayoutDirection::Rtl);
    let slider = w
        .engine
        .add_widget(Slider::new(0.0, 100.0).at(10, 10).size(200, 30).value(25.0));

    w.frame();

    {
        let s = w.engine.widgets().get_as::<Slider>(slider).unwrap();

        assert_eq!(s.value_at(0), 100.0);
        assert_eq!(s.value_at(200), 0.0);
        assert!(s.position_of(100.0) < s.position_of(0.0));
        assert!(s.knob_bounds().x > 100, "25 is right of the middle");
    }

    w.engine.widgets().set_focus(slider);
    w.key(Key::Left, Modifiers::empty());

    let raised = w
        .engine
        .widgets()
        .get_as::<Slider>(slider)
        .unwrap()
        .get_value();

    assert!(raised > 25.0, "Left raises the value");

    w.key(Key::Right, Modifiers::empty());

    assert_eq!(
        w.engine
            .widgets()
            .get_as::<Slider>(slider)
            .unwrap()
            .get_value(),
        25.0
    );
}

#[test]
fn a_vertical_slider_keeps_its_keys_right_to_left() {
    let mut w = Window::new(LayoutDirection::Rtl);
    let slider = w.engine.add_widget(
        Slider::new(0.0, 100.0)
            .vertical()
            .at(10, 10)
            .size(30, 200)
            .value(25.0),
    );

    w.frame();
    w.engine.widgets().set_focus(slider);
    w.key(Key::Left, Modifiers::empty());

    let lowered = w
        .engine
        .widgets()
        .get_as::<Slider>(slider)
        .unwrap()
        .get_value();

    assert!(lowered < 25.0, "Left still lowers a vertical slider");

    w.key(Key::Right, Modifiers::empty());

    assert_eq!(
        w.engine
            .widgets()
            .get_as::<Slider>(slider)
            .unwrap()
            .get_value(),
        25.0
    );
}

#[test]
fn a_text_field_aligns_its_text_to_the_right() {
    let mut carets = Vec::new();

    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        let mut w = Window::new(direction);
        let field = w
            .engine
            .add_widget(TextField::new().at(10, 10).size(200, 24).with_text("abc"));

        w.frame();

        let caret = w
            .engine
            .widgets()
            .get(field)
            .unwrap()
            .text_input_rect()
            .unwrap();

        carets.push(caret.x);
    }

    assert!(
        carets[0] < 100,
        "left to right, the text starts at the left"
    );
    assert!(carets[1] > 100, "right to left, the text ends at the right");
}

#[test]
fn the_expander_triangle_is_at_the_right() {
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        let mut w = Window::new(direction);
        let expander = w
            .engine
            .add_widget(Expander::new("Details").at(10, 10).size(200, 120));

        w.frame();

        let widget = w.engine.widgets().get(expander).unwrap();
        // The triangle's bars are the one-pixel-wide filled rectangles.
        let bars: Vec<i32> = painted(widget)
            .iter()
            .filter_map(|call| match call {
                PaintCall::FillRect(rect, _) if rect.w == 1 && rect.h > 1 => Some(rect.x),
                _ => None,
            })
            .collect();

        assert!(!bars.is_empty());

        if direction == LayoutDirection::Rtl {
            assert!(bars.iter().all(|&x| x > 100), "{bars:?}");
            // Pointing left: the tallest bar is the rightmost.
            assert!(bars.windows(2).all(|pair| pair[0] > pair[1]));
        } else {
            assert!(bars.iter().all(|&x| x < 100), "{bars:?}");
        }
    }
}
