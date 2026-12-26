// Tree View Tests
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

//! Tests that drive a tree view through a headless engine, the way `Engine::run` does: input is
//! dispatched, frames are drawn, and the queued events reach the callbacks.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::layout::LayoutDirection;
use pushrod::paint::TextJustify;
use pushrod::pointer::PointerShape;
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::tree_view::{
    TreeColumnResized, TreeSorted, TreeSource, TreeView, TreeViewCallbacks, VecTree,
};
use pushrod_widgets::list_view::SelectionMode;
use pushrod_widgets::scroll_bar::ScrollBar;
use pushrod_widgets::table_view::TableColumn;

/// The window's size.
const WINDOW: (u32, u32) = (420, 260);

/// Where the view is in the window.
const AT: Point = Point { x: 12, y: 12 };

/// The mockup's tree: Documents 0, Letters 1, Reports 2, q3.txt 3, q4.txt 4, Pictures 5.
const OUTLINE: &str = "Documents\n\tLetters\n\tReports\n\t\tq3.txt\n\t\tq4.txt\nPictures";

/// No modifier keys.
const NONE: Modifiers = Modifiers::empty();

/// A window holding a tree view, with a line for each event it sent the application.
struct Fixture {
    engine: Engine<Vec<String>>,
    backend: HeadlessBackend,
    log: Vec<String>,
    id: WidgetId,
    now: Instant,
}

impl Fixture {
    /// Puts a view in a window, and draws it.
    fn new(view: TreeView) -> Self {
        let mut engine: Engine<Vec<String>> = Engine::new(size(WINDOW.0, WINDOW.1), 30);
        let id = engine.add_widget(view.at(AT.x, AT.y));

        engine.on_selection_change(id, move |log, ui| {
            let items = ui
                .widgets()
                .get_as::<TreeView>(id)
                .map(TreeView::selected_items);

            log.push(format!("selected {:?}", items.unwrap_or_default()));
        });
        engine.on_expand(id, |log, _, _, item| log.push(format!("expanded {item}")));
        engine.on_collapse(id, |log, _, _, item| log.push(format!("collapsed {item}")));
        engine.on_item_activate(id, |log, _, _, item| log.push(format!("activated {item}")));
        engine.on_activate(id, |log, _| log.push("activate".to_string()));
        engine.on_item_move(id, |log, _, moved| {
            log.push(format!(
                "moved {} to {:?} at {}",
                moved.item, moved.parent, moved.index
            ));
        });
        engine.on_custom::<TreeSorted, _>(|log, _, _, sorted| {
            log.push(format!("sorted {} {}", sorted.column, sorted.ascending));
        });
        engine.on_custom::<TreeColumnResized, _>(|log, _, _, resized| {
            log.push(format!("resized {} to {}", resized.column, resized.width));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(WINDOW.0, WINDOW.1)),
            log: Vec::new(),
            id,
            now: Instant::now(),
        };

        fixture.frame();
        fixture
    }

    /// Puts the mockup's tree in a window, expanded or not.
    fn mockup(expanded: bool) -> Self {
        let mut view = TreeView::new(VecTree::outline(OUTLINE)).size(196, 122);

        if expanded {
            view.expand_all();
        }

        Self::new(view)
    }

    /// Draws a few frames, a tenth of a second apart, and delivers what they queued.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.now += Duration::from_millis(100);
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(self.now, &mut self.log);
        }
    }

    /// Returns the view.
    fn view(&mut self) -> &mut TreeView {
        self.engine
            .widgets()
            .get_as_mut::<TreeView>(self.id)
            .unwrap()
    }

    /// Returns a position in the row of an item, in the window.
    fn on(&mut self, item: u64, x: i32) -> Point {
        let row = self.view().row_rect(item).unwrap();

        point(AT.x + x, AT.y + row.y + row.h as i32 / 2)
    }

    /// Sends input and draws.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Moves the pointer.
    fn hover(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
    }

    /// Presses the left button where the pointer goes.
    fn press(&mut self, position: Point, clicks: u8) {
        self.hover(position);
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks,
        });
    }

    /// Lets the left button go.
    fn release(&mut self, position: Point) {
        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Clicks the left button.
    fn click(&mut self, position: Point) {
        self.press(position, 1);
        self.release(position);
    }

    /// Clicks with modifier keys held.
    fn click_with(&mut self, position: Point, modifiers: Modifiers) {
        self.send(InputEvent::ModifiersChanged(modifiers));
        self.click(position);
        self.send(InputEvent::ModifiersChanged(NONE));
    }

    /// Presses a key.
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
    }

    /// Gives the view the keyboard focus.
    fn focus(&mut self) {
        assert!(self.engine.widgets().set_focus(self.id));
        self.frame();
    }

    /// Takes the lines logged so far.
    fn logged(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log)
    }

    /// Returns what the view draws now.
    fn painted(&mut self) -> Vec<PaintCall> {
        let view = self.view();
        let mut painter = RecordingPainter::default();

        view.paint(&mut painter);
        painter.calls
    }

    /// Returns the rectangles the view fills with a color.
    fn filled(&mut self, wanted: Color) -> Vec<Rect> {
        self.painted()
            .into_iter()
            .filter_map(|call| match call {
                PaintCall::FillRect(bounds, color) if color == wanted => Some(bounds),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn a_click_on_the_triangle_expands_and_collapses_without_selecting() {
    let mut f = Fixture::mockup(false);
    let triangle = f.on(0, 10);

    f.click(triangle);
    assert_eq!(f.view().shown_items(), [0, 1, 2, 5]);
    f.click(triangle);
    assert_eq!(f.view().shown_items(), [0, 5]);
    assert_eq!(f.logged(), ["expanded 0", "collapsed 0"]);
}

#[test]
fn an_item_with_nothing_in_it_has_no_triangle_to_click() {
    let mut f = Fixture::mockup(false);
    let at = f.on(5, 10);

    f.click(at);
    assert_eq!(f.logged(), ["selected [5]"]);
}

#[test]
fn a_double_click_activates_the_item() {
    let mut f = Fixture::mockup(false);
    let at = f.on(5, 60);

    f.click(at);
    f.press(at, 2);
    f.release(at);

    assert_eq!(f.logged(), ["selected [5]", "activated 5", "activate"]);
}

#[test]
fn the_arrow_keys_open_close_and_walk_the_tree() {
    let mut f = Fixture::mockup(false);

    f.focus();
    f.key(Key::Down, NONE);
    f.key(Key::Right, NONE);
    assert_eq!(f.logged(), ["selected [0]", "expanded 0"]);
    f.key(Key::Right, NONE);
    f.key(Key::Right, NONE);
    assert_eq!(f.logged(), ["selected [1]"], "Letters has nothing in it");
    f.key(Key::Down, NONE);
    f.key(Key::Right, NONE);
    f.key(Key::Right, NONE);
    assert_eq!(f.logged(), ["selected [2]", "expanded 2", "selected [3]"]);
    f.key(Key::Left, NONE);
    f.key(Key::Left, NONE);
    f.key(Key::Left, NONE);
    f.key(Key::Left, NONE);
    f.key(Key::Left, NONE);
    assert_eq!(
        f.logged(),
        ["selected [2]", "collapsed 2", "selected [0]", "collapsed 0"]
    );
}

#[test]
fn star_expands_every_item() {
    for (key, modifiers) in [
        (Key::Char('*'), NONE),
        (Key::Char('8'), Modifiers::SHIFT),
        (Key::Other(0x4000_0055), NONE),
    ] {
        let mut f = Fixture::mockup(false);

        f.focus();
        f.key(key, modifiers);
        assert_eq!(f.view().shown_items(), [0, 1, 2, 3, 4, 5]);
        assert_eq!(f.logged(), ["expanded 0", "expanded 2"]);
    }
}

#[test]
fn return_home_end_and_letters_work_as_in_a_list() {
    let mut f = Fixture::mockup(true);

    f.focus();
    f.key(Key::Return, NONE);
    assert!(f.logged().is_empty(), "there is no item to activate");
    f.key(Key::End, NONE);
    f.key(Key::Home, NONE);
    f.key(Key::Char('q'), NONE);
    f.key(Key::Char('4'), NONE);
    f.key(Key::Return, NONE);
    assert_eq!(
        f.logged(),
        [
            "selected [5]",
            "selected [0]",
            "selected [3]",
            "selected [4]",
            "activated 4",
            "activate"
        ]
    );
}

#[test]
fn several_items_are_selected_as_in_a_list() {
    let mut view = TreeView::new(VecTree::outline(OUTLINE))
        .selection_mode(SelectionMode::Multiple)
        .size(196, 122);

    view.expand_all();

    let mut f = Fixture::new(view);
    let (letters, q3, pictures) = (f.on(1, 80), f.on(3, 80), f.on(5, 80));

    f.click(letters);
    f.click_with(q3, Modifiers::SHIFT);
    f.click_with(pictures, Modifiers::CTRL);
    f.click_with(q3, Modifiers::CTRL);
    assert_eq!(
        f.logged(),
        [
            "selected [1]",
            "selected [1, 2, 3]",
            "selected [1, 2, 3, 5]",
            "selected [1, 2, 5]"
        ]
    );

    f.key(Key::Char('a'), Modifiers::CTRL);
    f.key(Key::Home, NONE);
    f.key(Key::Down, Modifiers::SHIFT);
    assert_eq!(
        f.logged(),
        [
            "selected [0, 1, 2, 3, 4, 5]",
            "selected [0]",
            "selected [0, 1]"
        ]
    );

    let triangle = f.on(0, 10);

    f.click(triangle);
    assert_eq!(
        f.logged(),
        ["collapsed 0", "selected [0]"],
        "1 was selected too, and no longer has a row"
    );
    assert_eq!(f.view().selected_items(), [0]);
}

#[test]
fn collapsing_an_item_that_holds_the_selection_reports_it() {
    let mut f = Fixture::mockup(true);

    f.view().select(4);
    f.frame();
    assert!(f.logged().is_empty(), "code tells the application nothing");

    let triangle = f.on(2, 26);

    f.click(triangle);
    assert_eq!(f.logged(), ["collapsed 2", "selected [2]"]);
}

/// A tree of numbers, each with ten more, that remembers what it was asked.
struct Counting {
    children: Rc<RefCell<Vec<Option<u64>>>>,
    texts: Rc<RefCell<Vec<u64>>>,
}

impl TreeSource for Counting {
    fn children(&self, parent: Option<u64>) -> Vec<u64> {
        self.children.borrow_mut().push(parent);

        match parent {
            Some(item) => (item * 100..item * 100 + 100).collect(),
            None => (1..100).collect(),
        }
    }

    fn has_children(&self, _item: u64) -> bool {
        true
    }

    fn text(&self, item: u64, _column: usize) -> String {
        self.texts.borrow_mut().push(item);
        item.to_string()
    }
}

#[test]
fn only_what_is_expanded_and_in_view_is_loaded() {
    let children = Rc::new(RefCell::new(Vec::new()));
    let texts = Rc::new(RefCell::new(Vec::new()));
    let source = Counting {
        children: children.clone(),
        texts: texts.clone(),
    };
    let mut f = Fixture::new(TreeView::new(source).size(196, 122));

    assert_eq!(*children.borrow(), [None]);
    assert!(texts.borrow().iter().all(|item| (1..=6).contains(item)));

    let triangle = f.on(2, 10);

    texts.borrow_mut().clear();
    f.click(triangle);
    assert_eq!(*children.borrow(), [None, Some(2)]);
    assert!(
        texts
            .borrow()
            .iter()
            .all(|item| [1, 2, 200, 201, 202, 203].contains(item))
    );
}

#[test]
fn the_wheel_and_the_keys_scroll_and_the_bar_follows() {
    let source = VecTree::outline(&(0..40).map(|n| format!("item {n}\n")).collect::<String>());
    let mut f = Fixture::new(TreeView::new(source).size(196, 122));
    let bar = f.engine.widgets().part(f.id, "scroll").unwrap();
    let at = f.on(1, 60);

    f.hover(at);
    f.send(InputEvent::wheel(point(0, -1)));
    assert_eq!(f.view().row_rect(3).unwrap().y, 1);
    assert_eq!(f.view().row_rect(2), None);

    f.focus();
    f.key(Key::End, NONE);
    assert_eq!(f.view().row_rect(39).unwrap().y, 101);

    let bar = f.engine.widgets().get_as::<ScrollBar>(bar).unwrap();

    assert!(!bar.is_hidden());
    assert!((bar.get_value() - 1.0).abs() < 1e-9);
}

#[test]
fn the_bar_is_hidden_while_every_row_fits() {
    let mut f = Fixture::mockup(true);
    let bar = f.engine.widgets().part(f.id, "scroll").unwrap();

    assert!(f.engine.widgets().get(bar).unwrap().is_hidden());
    f.view().set_row_height(40);
    f.frame();
    assert!(!f.engine.widgets().get(bar).unwrap().is_hidden());
}

/// Puts the mockup's tree, expanded and draggable, in a window.
fn draggable() -> Fixture {
    let mut view = TreeView::new(VecTree::outline(OUTLINE))
        .draggable(true)
        .size(196, 122);

    view.expand_all();
    Fixture::new(view)
}

#[test]
fn dragging_an_item_shows_the_mockups_line_and_moves_it() {
    let mut f = draggable();
    let from = f.on(4, 80);
    let to = point(from.x, AT.y + 24);

    f.press(from, 1);
    assert_eq!(f.logged(), ["selected [4]"]);
    f.hover(to);

    // The mockup's line: from the text of Documents to 8 pixels before the right edge.
    assert!(f.filled(Color::BLACK).contains(&Rect::new(20, 21, 168, 2)));
    assert_eq!(
        f.view().pointer_shape(point(80, 24)),
        Some(PointerShape::Move)
    );

    f.release(to);
    assert_eq!(f.logged(), ["moved 4 to Some(0) at 0"]);
    assert_eq!(f.view().shown_items(), [0, 4, 1, 2, 3, 5]);
    assert_eq!(f.view().selected_items(), [4]);
    assert!(!f.filled(Color::BLACK).contains(&Rect::new(20, 21, 168, 2)));
}

#[test]
fn the_line_shows_where_an_item_goes_when_dragged_over_its_own_children() {
    let mut f = draggable();
    let from = f.on(2, 80);
    // Between q3.txt and q4.txt, and one level deeper: in Letters, the row above Reports.
    let to = point(from.x + 16, AT.y + 82);

    f.press(from, 1);
    f.hover(to);
    // Reports is the third row, and selected: the line is right above it.
    assert!(f.filled(Color::BLACK).contains(&Rect::new(36, 39, 152, 2)));

    f.release(to);
    assert_eq!(
        f.logged(),
        ["selected [2]", "expanded 1", "moved 2 to Some(1) at 0"]
    );
}

#[test]
fn left_on_an_item_that_lost_its_children_goes_to_its_parent() {
    let mut f = Fixture::mockup(true);

    f.view().select(2);

    for item in [3, 4] {
        f.view().source_mut::<VecTree>().unwrap().remove(item);
    }

    f.frame();
    f.focus();
    f.key(Key::Right, NONE);
    assert!(f.logged().is_empty(), "there is nothing to open");
    f.key(Key::Left, NONE);
    assert_eq!(f.logged(), ["selected [0]"]);
}

#[test]
fn an_item_dropped_in_a_collapsed_one_opens_it() {
    let mut f = draggable();

    f.view().collapse(2);
    f.frame();

    let from = f.on(5, 60);
    let to = point(from.x + 32, from.y - 8);

    f.press(from, 1);
    f.hover(to);
    f.release(to);

    assert_eq!(
        f.logged(),
        ["selected [5]", "expanded 2", "moved 5 to Some(2) at 2"]
    );
    assert_eq!(f.view().shown_items(), [0, 1, 2, 3, 4, 5]);
}

#[test]
fn escape_cancels_a_drag_and_a_drop_in_place_does_nothing() {
    let mut f = draggable();
    let from = f.on(4, 80);
    let to = point(from.x, AT.y + 24);

    f.press(from, 1);
    f.hover(to);
    f.key(Key::Escape, NONE);
    f.release(to);

    f.press(from, 1);
    f.hover(point(from.x, from.y + 6));
    f.release(point(from.x, from.y + 6));

    assert_eq!(f.logged(), ["selected [4]"]);
    assert_eq!(f.view().shown_items(), [0, 1, 2, 3, 4, 5]);
}

#[test]
fn a_view_that_is_not_draggable_moves_nothing() {
    let mut f = Fixture::mockup(true);
    let from = f.on(4, 80);
    let to = point(from.x, AT.y + 24);

    f.press(from, 1);
    f.hover(to);
    f.release(to);
    assert_eq!(f.logged(), ["selected [4]"]);
    assert_eq!(f.view().shown_items(), [0, 1, 2, 3, 4, 5]);
}

/// The mockup's tree, where only folders (items 0, 2, and 5) take other items.
struct Folders(VecTree);

impl TreeSource for Folders {
    fn children(&self, parent: Option<u64>) -> Vec<u64> {
        self.0.children(parent)
    }

    fn text(&self, item: u64, column: usize) -> String {
        self.0.text(item, column)
    }

    fn can_move(&self, _item: u64, parent: Option<u64>) -> bool {
        parent.is_some_and(|parent| [0, 2, 5].contains(&parent))
    }

    fn move_item(&mut self, item: u64, parent: Option<u64>, index: usize) -> bool {
        self.0.move_item(item, parent, index)
    }
}

#[test]
fn the_source_decides_where_an_item_can_go() {
    let mut view = TreeView::new(Folders(VecTree::outline(OUTLINE)))
        .draggable(true)
        .size(196, 122);

    view.expand_all();

    let mut f = Fixture::new(view);
    let from = f.on(4, 80);

    // Above the first row there is only the top level, which is refused.
    f.press(from, 1);
    f.hover(point(from.x, AT.y + 3));
    assert_eq!(
        f.view().pointer_shape(point(80, 3)),
        Some(PointerShape::NoDrop)
    );
    f.release(point(from.x, AT.y + 3));
    assert_eq!(f.logged(), ["selected [4]"]);

    // Far to the right would be in q3.txt, which is a file.
    let far = point(from.x + 60, from.y - 8);

    f.press(from, 1);
    f.hover(far);
    f.release(far);
    assert!(f.logged().is_empty(), "it stays in Reports, where it was");
}

#[test]
fn dragging_below_the_rows_scrolls_them() {
    let source = VecTree::outline(&(0..40).map(|n| format!("item {n}\n")).collect::<String>());
    let mut f = Fixture::new(TreeView::new(source).draggable(true).size(196, 122));
    let from = f.on(0, 60);
    let below = point(from.x, AT.y + 140);

    f.press(from, 1);
    f.hover(below);

    for _ in 0..30 {
        f.frame();
    }

    f.release(below);
    assert_eq!(
        f.logged(),
        ["selected [0]", "moved 0 to None at 39"],
        "it scrolled to the end"
    );
}

/// Files with a second column of sizes: a 0, b 1, c 2.
fn columns() -> Fixture {
    Fixture::new(
        TreeView::new(VecTree::outline("a\t12\nb\t9\nc\t100"))
            .column(TableColumn::new("Name", 100))
            .column(TableColumn::new("Size", 60).align(TextJustify::Right))
            .size(196, 122),
    )
}

#[test]
fn columns_show_a_header_and_the_other_cells() {
    let mut f = columns();
    let texts: Vec<String> = f
        .painted()
        .into_iter()
        .filter_map(|call| match call {
            PaintCall::Text(_, msg, _) => Some(msg),
            _ => None,
        })
        .collect();

    assert_eq!(
        texts,
        ["Name", "Size", "a", "12", "b", "9", "c", "100"].map(String::from)
    );
    assert_eq!(f.view().row_rect(0), Some(Rect::new(1, 25, 194, 20)));
}

#[test]
fn a_click_on_a_header_sorts_by_the_column() {
    let mut f = columns();
    let header = point(AT.x + 130, AT.y + 12);

    f.click(header);
    assert_eq!(f.view().shown_items(), [1, 0, 2]);
    f.click(header);
    assert_eq!(f.view().shown_items(), [2, 0, 1]);
    assert_eq!(f.logged(), ["sorted 1 true", "sorted 1 false"]);
}

#[test]
fn dragging_a_header_edge_resizes_the_column() {
    let mut f = columns();
    let edge = point(AT.x + 99, AT.y + 12);

    assert_eq!(
        f.view().pointer_shape(point(99, 12)),
        Some(PointerShape::ColumnResize)
    );
    f.press(edge, 1);
    f.hover(point(edge.x + 25, edge.y));
    f.release(point(edge.x + 25, edge.y));
    assert_eq!(f.view().columns()[0].width, 125);

    f.press(point(edge.x + 25, edge.y), 1);
    f.hover(point(0, edge.y));
    f.release(point(0, edge.y));
    assert_eq!(f.view().columns()[0].width, 24, "its smallest width");
    assert_eq!(f.logged(), ["resized 0 to 125", "resized 0 to 24"]);
}

#[test]
fn a_column_wider_than_the_view_can_be_made_smaller_again() {
    let mut f = columns();
    let edge = point(AT.x + 160, AT.y + 12);
    let wide = point(edge.x + 60, edge.y);

    f.press(edge, 1);
    f.hover(wide);
    f.release(wide);
    assert_eq!(f.view().columns()[1].width, 120);

    // Its right edge is past the rows, so the end of the header in view takes its place.
    let edge = point(AT.x + 193, edge.y);
    let back = point(edge.x - 50, edge.y);

    assert_eq!(
        f.view().pointer_shape(point(193, 12)),
        Some(PointerShape::ColumnResize)
    );
    f.press(edge, 1);
    f.hover(back);
    f.release(back);
    assert_eq!(f.logged(), ["resized 1 to 120", "resized 1 to 70"]);
}

#[test]
fn rows_are_drawn_as_in_the_mockup() {
    let mut f = Fixture::mockup(true);

    f.view().select(3);
    f.frame();

    let black = f.filled(Color::BLACK);

    // q3.txt is the fourth row, inverted from frame to frame.
    assert!(black.contains(&Rect::new(1, 61, 194, 20)));
    // Documents is open, one pixel lower than a closed triangle; Letters has nothing in it.
    assert!(black.contains(&Rect::new(6, 8, 8, 1)));
    assert!(!black.iter().any(|r| r.x == 22 && (21..41).contains(&r.y)));

    let texts: Vec<(i32, Color)> = f
        .painted()
        .into_iter()
        .filter_map(|call| match call {
            PaintCall::Text(bounds, _, color) => Some((bounds.x, color)),
            _ => None,
        })
        .collect();

    assert_eq!(
        texts,
        [
            (20, Color::BLACK),
            (36, Color::BLACK),
            (36, Color::BLACK),
            (52, Color::WHITE),
            (52, Color::BLACK),
            (20, Color::BLACK)
        ]
    );

    f.view().set_selected_items([]);
    f.view().collapse(0);
    f.frame();
    assert!(f.filled(Color::BLACK).contains(&Rect::new(6, 7, 1, 8)));
}

#[test]
fn a_right_to_left_view_is_mirrored() {
    let mut f = Fixture::mockup(false);

    f.engine
        .widgets()
        .set_widget_direction(f.id, Some(LayoutDirection::Rtl))
        .unwrap();
    f.frame();

    let triangle = f.on(0, 196 - 10);

    f.click(triangle);
    assert_eq!(f.logged(), ["expanded 0"]);
    f.focus();
    f.key(Key::Home, NONE);
    f.key(Key::Right, NONE);
    f.key(Key::Left, NONE);
    assert_eq!(f.logged(), ["selected [0]", "collapsed 0", "expanded 0"]);
}

#[test]
fn a_change_of_the_source_that_removes_the_selection_is_reported() {
    let mut f = Fixture::mockup(true);

    f.view().select(3);
    f.view().source_mut::<VecTree>().unwrap().remove(2);
    f.frame();
    assert_eq!(f.logged(), ["selected []"]);
    assert_eq!(f.view().shown_items(), [0, 1, 5]);
}

#[test]
fn an_empty_tree_takes_keys_and_clicks() {
    let mut f = Fixture::new(TreeView::new(VecTree::new()).draggable(true).size(196, 122));

    f.click(point(AT.x + 60, AT.y + 60));
    f.focus();

    for key in [Key::Down, Key::End, Key::PageUp, Key::Right, Key::Return] {
        f.key(key, NONE);
    }

    f.key(Key::Char('*'), NONE);
    f.key(Key::Char('a'), NONE);
    assert!(f.logged().is_empty());
}

#[test]
fn properties_are_read_and_set_by_name() {
    let mut view = TreeView::new(VecTree::new());
    let text = |text: &str| PropertyValue::Text(text.to_string());

    assert!(
        view.set_property("draggable", &PropertyValue::Bool(true))
            .unwrap()
    );
    assert!(
        view.set_property("row_height", &PropertyValue::Int(24))
            .unwrap()
    );
    assert!(
        !view
            .set_property("row_height", &PropertyValue::Int(24))
            .unwrap()
    );
    assert!(view.set_property("selection_mode", &text("range")).unwrap());
    assert!(view.set_property("selection_mode", &text("some")).is_err());
    assert!(
        view.set_property("row_height", &PropertyValue::Int(0))
            .is_err()
    );
    assert!(
        view.set_property("nothing", &PropertyValue::Int(0))
            .is_err()
    );
}
