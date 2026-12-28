// Column Browser Widget Tests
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

//! Tests that drive a column browser through a headless engine, frame by frame, the way
//! `Engine::run` does.

use std::time::Instant;

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, TypedParts};
use pushrod::engine::Engine;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::pointer::PointerShape;
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::column_browser::{
    ColumnBrowser, ColumnBrowserCallbacks, DEFAULT_COLUMN_WIDTH, MIN_COLUMN_WIDTH,
};
use pushrod_extra_widgets::tree_view::{TreeSource, VecTree};
use pushrod_widgets::container::Container;
use pushrod_widgets::frame::Frame;
use pushrod_widgets::list_view::{ListRow, ListView};
use pushrod_widgets::scroll_bar::ScrollBar;
use pushrod_widgets::text::Text;

/// The mockup's folders.  The items are numbered in the order of the lines: Applications 0,
/// Library 1, System 2, Users 3, user 4, Desktop 5, Documents 6, report.txt 7, Music 8,
/// Projects 9, notes-app 10, pushrod 11, Cargo.toml 12, README.md 13, src 14, examples 15,
/// sample-game 16, guest 17, shared 18.
const FOLDERS: &str = "Applications\nLibrary\nSystem\nUsers\n\tuser\n\t\tDesktop\n\t\tDocuments\n\
\t\t\treport.txt\t4 KB\n\t\tMusic\n\t\tProjects\n\t\t\tnotes-app\n\t\t\tpushrod\n\
\t\t\t\tCargo.toml\t1 KB\n\t\t\t\tREADME.md\n\t\t\t\tsrc\n\t\t\t\texamples\n\t\t\tsample-game\n\
\tguest\n\tshared";

/// A source with no items, which the fixture's browser does not read.
struct Empty;

impl TreeSource for Empty {
    fn children(&self, _parent: Option<u64>) -> Vec<u64> {
        Vec::new()
    }

    fn text(&self, _item: u64, _column: usize) -> String {
        String::new()
    }
}

/// What the callbacks saw.
#[derive(Debug, Default)]
struct Log {
    events: Vec<String>,
}

/// A window with a column browser at (10, 10): three columns wide, six rows high.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    browser: WidgetId,
}

impl Fixture {
    /// Builds the window around a browser of the mockup's folders.
    fn new() -> Self {
        Self::with(ColumnBrowser::new(VecTree::outline(FOLDERS)))
    }

    /// Builds the window around a browser, placed at (10, 10).
    fn with(browser: ColumnBrowser) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(640, 240), 30);
        let browser = engine.add_widget(browser.at(10, 10));

        engine.on_path_change(browser, |log: &mut Log, _ui, _id, path| {
            log.events.push(format!("path {path:?}"));
        });
        engine.on_path_activate(browser, |log: &mut Log, _ui, _id, path| {
            log.events.push(format!("activate {path:?}"));
        });
        engine.on_selection_change(browser, |log: &mut Log, _ui| {
            log.events.push("selection".into());
        });
        engine.on_activate(browser, |log: &mut Log, _ui| {
            log.events.push("activated".into());
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(640, 240)),
            log: Log::default(),
            browser,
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

    /// Sends one input event, then runs a frame.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Presses and releases the left button at a window position.
    fn click_at(&mut self, (x, y): (i32, i32), clicks: u8) {
        self.send(InputEvent::MouseMove {
            position: point(x, y),
        });
        self.send(InputEvent::MouseDown {
            position: point(x, y),
            button: MouseButton::Left,
            clicks,
        });
        self.send(InputEvent::MouseUp {
            position: point(x, y),
            button: MouseButton::Left,
            clicks,
        });
        self.frame();
    }

    /// Returns the window position of a row of a column, as the columns are scrolled now.
    fn row_at(&mut self, column: usize, row: i32) -> (i32, i32) {
        let list = self.browser().column_lists()[column];
        let origin = self.engine.widgets().absolute_origin(list);

        (origin.x + 60, origin.y + 1 + row * 20 + 10)
    }

    /// Clicks a row of a column.
    fn click(&mut self, column: usize, row: i32) {
        let at = self.row_at(column, row);

        self.click_at(at, 1);
    }

    /// Double-clicks a row of a column.
    fn double_click(&mut self, column: usize, row: i32) {
        let at = self.row_at(column, row);

        self.click_at(at, 1);
        self.click_at(at, 2);
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
        self.frame();
    }

    /// Returns the browser.
    fn browser(&mut self) -> &mut ColumnBrowser {
        let id = self.browser;

        self.engine
            .widgets()
            .get_as_mut::<ColumnBrowser>(id)
            .unwrap()
    }

    /// Returns the container the columns scroll in.
    fn container(&mut self) -> &Container {
        let id = self.browser().part("container").unwrap();

        self.engine.widgets().get_as::<Container>(id).unwrap()
    }

    /// Returns the texts of the rows a column shows.
    fn texts(&mut self, column: usize) -> Vec<String> {
        let list = self.browser().column_lists()[column];
        let rows = self.list(list).typed_parts().rows;
        let cache: &WidgetCache = self.engine.widgets();

        rows.into_iter()
            .filter_map(|id| cache.get_as::<ListRow>(id))
            .filter(|row| !row.is_hidden())
            .map(|row| row.text().to_string())
            .collect()
    }

    /// Returns a list view.
    fn list(&mut self, id: WidgetId) -> &ListView {
        self.engine.widgets().get_as::<ListView>(id).unwrap()
    }

    /// Returns the column whose list view has the keyboard.
    fn focused_column(&mut self) -> Option<usize> {
        let focused = self.engine.widgets().focused()?;

        self.browser()
            .column_lists()
            .iter()
            .position(|&list| list == focused)
    }

    /// Takes what the callbacks saw.
    fn take(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log.events)
    }
}

#[test]
fn the_root_column_shows_the_top_level_with_arrows_on_what_opens() {
    let mut f = Fixture::new();

    assert_eq!(f.browser().column_count(), 1);
    assert_eq!(f.texts(0), ["Applications", "Library", "System", "Users"]);
    assert!(f.browser().selected_path().is_empty());

    let list = f.browser().column_lists()[0];
    let rows = f.list(list).typed_parts().rows;
    let cache: &WidgetCache = f.engine.widgets();
    let arrows: Vec<bool> = rows
        .iter()
        .filter_map(|&id| cache.get_as::<ListRow>(id))
        .filter(|row| !row.is_hidden())
        .map(ListRow::has_arrow)
        .collect();

    // Only Users has something inside it.
    assert_eq!(arrows, [false, false, false, true]);
    assert!(f.take().is_empty());
}

#[test]
fn selecting_fills_the_next_column() {
    let mut f = Fixture::new();

    f.click(0, 3);

    assert_eq!(f.browser().selected_path(), [3]);
    assert_eq!(f.browser().column_count(), 2);
    assert_eq!(f.texts(1), ["user", "guest", "shared"]);
    assert_eq!(f.take(), ["selection", "path [3]"]);

    f.click(1, 0);

    assert_eq!(f.browser().selected_path(), [3, 4]);
    assert_eq!(f.browser().selected_texts(), ["Users", "user"]);
    assert_eq!(f.texts(2), ["Desktop", "Documents", "Music", "Projects"]);
    assert_eq!(f.take(), ["selection", "path [3, 4]"]);

    // Each column is one list view, side by side: the frames of two neighbours share a line.
    let lists = f.browser().column_lists();
    let xs: Vec<i32> = lists
        .iter()
        .map(|&list| f.list(list).get_origin().x)
        .collect();

    assert_eq!(xs, [0, 140, 280]);
    assert_eq!(f.list(lists[1]).get_size(), size(141, 124));
}

#[test]
fn selecting_an_item_with_nothing_inside_opens_no_column() {
    let mut f = Fixture::new();

    f.click(0, 3);
    f.click(1, 1);

    assert_eq!(f.browser().selected_path(), [3, 17]);
    assert_eq!(f.browser().column_count(), 2);
    assert_eq!(f.browser().column_lists().len(), 2);
}

#[test]
fn selecting_in_an_earlier_column_closes_the_columns_after_it() {
    let mut f = Fixture::new();

    assert!(f.browser().select_path(&[3, 4]));
    f.frame();
    assert_eq!(f.browser().column_lists().len(), 3);
    f.take();

    f.click(0, 1);

    assert_eq!(f.browser().selected_path(), [1]);
    assert_eq!(f.browser().column_lists().len(), 1);
    assert_eq!(f.take(), ["selection", "path [1]"]);

    // The list views of the closed columns are kept, hidden, and used again.
    f.click(0, 3);
    f.click(1, 2);

    assert_eq!(f.browser().selected_path(), [3, 18]);
    assert_eq!(f.texts(1), ["user", "guest", "shared"]);
}

#[test]
fn up_and_down_move_the_selection_and_refill_the_next_column() {
    let mut f = Fixture::new();

    f.click(0, 2);
    f.take();
    f.key(Key::Down);

    assert_eq!(f.browser().selected_path(), [3]);
    assert_eq!(f.texts(1), ["user", "guest", "shared"]);
    assert_eq!(f.take(), ["selection", "path [3]"]);

    f.key(Key::Up);

    assert_eq!(f.browser().selected_path(), [2]);
    assert_eq!(f.browser().column_count(), 1);
}

#[test]
fn right_and_left_move_between_columns() {
    let mut f = Fixture::new();

    f.click(0, 3);
    f.take();
    assert_eq!(f.focused_column(), Some(0));

    // Right goes into the next column, and selects its first item.
    f.key(Key::Right);

    assert_eq!(f.focused_column(), Some(1));
    assert_eq!(f.browser().selected_path(), [3, 4]);
    assert_eq!(f.take(), ["selection", "path [3, 4]"]);

    f.key(Key::Right);

    assert_eq!(f.focused_column(), Some(2));
    assert_eq!(f.browser().selected_path(), [3, 4, 5]);

    // Desktop has nothing inside: Right stays.
    f.key(Key::Right);

    assert_eq!(f.focused_column(), Some(2));
    assert_eq!(f.browser().selected_path(), [3, 4, 5]);
    f.take();

    // Left goes back, and clears the selection of the column it leaves.
    f.key(Key::Left);

    assert_eq!(f.focused_column(), Some(1));
    assert_eq!(f.browser().selected_path(), [3, 4]);
    assert_eq!(f.browser().column_count(), 3);
    assert_eq!(f.take(), ["selection", "path [3, 4]"]);

    let third = f.browser().column_lists()[2];

    assert!(f.list(third).selected_rows().is_empty());

    f.key(Key::Left);
    f.key(Key::Left);

    assert_eq!(f.focused_column(), Some(0));
    assert_eq!(f.browser().selected_path(), [3]);

    // Down in the column Left came back to moves its selection.
    f.key(Key::Up);

    assert_eq!(f.browser().selected_path(), [2]);
}

#[test]
fn right_keeps_the_selection_the_next_column_already_has() {
    let mut f = Fixture::new();

    f.click(0, 3);
    f.click(1, 2);
    f.click(0, 3);
    f.take();

    // Clicking Users again changes nothing, so shared stays selected.
    assert_eq!(f.browser().selected_path(), [3, 18]);

    let first = f.browser().column_lists()[0];

    f.engine.widgets().set_focus(first);
    f.key(Key::Right);

    assert_eq!(f.focused_column(), Some(1));
    assert_eq!(f.browser().selected_path(), [3, 18]);
    assert!(f.take().is_empty());
}

#[test]
fn return_activates_an_item_with_nothing_inside() {
    let mut f = Fixture::new();

    f.click(0, 3);
    f.take();

    // Users opens a column: Return does not activate it.
    f.key(Key::Return);
    assert!(f.take().is_empty());

    f.key(Key::Right);
    f.key(Key::Down);
    f.take();

    f.key(Key::Return);

    assert_eq!(f.browser().selected_path(), [3, 17]);
    assert_eq!(f.take(), ["activated", "activate [3, 17]"]);
}

#[test]
fn a_double_click_activates_an_item_with_nothing_inside() {
    let mut f = Fixture::new();

    f.double_click(0, 1);

    assert_eq!(
        f.take(),
        ["selection", "path [1]", "activated", "activate [1]"]
    );

    // Users opens a column instead.
    f.double_click(0, 3);

    assert_eq!(f.take(), ["selection", "path [3]"]);
}

#[test]
fn scrolling_sideways_keeps_the_selection_in_view() {
    let mut f = Fixture::new();

    f.click(0, 3);
    f.click(1, 0);

    // Three columns fit, without a scroll bar.
    assert_eq!(f.container().scroll_offset().x, 0);

    let bar = f.container().typed_parts().horizontal;

    assert!(
        f.engine
            .widgets()
            .get_as::<ScrollBar>(bar)
            .unwrap()
            .is_hidden()
    );

    // Projects opens a fourth column: the columns scroll to it, and a scroll bar shows.
    f.click(2, 3);

    assert_eq!(f.browser().selected_path(), [3, 4, 9]);
    assert_eq!(f.container().scroll_offset().x, 140);
    assert!(
        !f.engine
            .widgets()
            .get_as::<ScrollBar>(bar)
            .unwrap()
            .is_hidden()
    );

    let lists = f.browser().column_lists();

    // The columns give the scroll bar its height.
    assert_eq!(f.list(lists[0]).get_size().h, 124 - 16);

    f.click(3, 1);
    f.take();
    f.key(Key::Right);

    assert_eq!(f.browser().selected_path(), [3, 4, 9, 11, 12]);
    assert_eq!(f.container().scroll_offset().x, 280);

    // The selected column and the newest are both inside the viewport.
    let viewport = f.container().viewport();
    let lists = f.browser().column_lists();

    for &list in &lists[3..] {
        let (x, w) = (f.list(list).get_origin().x, f.list(list).get_size().w);

        assert!(x >= viewport.x && x + w as i32 <= viewport.x + viewport.w as i32);
    }

    // Going back with Left scrolls the column it goes to into view.
    for _ in 0..4 {
        f.key(Key::Left);
    }

    assert_eq!(f.focused_column(), Some(0));
    assert_eq!(f.browser().selected_path(), [3]);
    assert_eq!(f.container().scroll_offset().x, 0);
}

#[test]
fn selecting_a_path_from_code_emits_nothing() {
    let mut f = Fixture::new();

    assert!(f.browser().select_path(&[3, 4, 9, 11, 13]));
    f.frame();
    f.frame();

    assert_eq!(f.browser().column_count(), 5);
    assert_eq!(
        f.browser().selected_texts(),
        ["Users", "user", "Projects", "pushrod", "README.md"]
    );
    assert_eq!(f.browser().selected_item(), Some(13));
    assert_eq!(f.texts(4), ["Cargo.toml", "README.md", "src", "examples"]);

    let last = f.browser().column_lists()[4];

    assert_eq!(f.list(last).selected_rows(), [1]);
    assert_eq!(f.container().scroll_offset().x, 280);
    assert!(f.take().is_empty());

    // guest is not inside Applications.
    assert!(!f.browser().select_path(&[0, 17]));
    assert_eq!(f.browser().selected_item(), Some(13));

    assert!(f.browser().select_path(&[]));
    f.frame();

    assert_eq!(f.browser().column_lists().len(), 1);
    assert!(f.take().is_empty());
}

#[test]
fn a_path_selected_before_the_browser_is_added_is_shown() {
    let mut browser = ColumnBrowser::new(VecTree::outline(FOLDERS));

    assert!(browser.select_path(&[3, 4]));

    let mut f = Fixture::with(browser);

    assert_eq!(f.browser().column_lists().len(), 3);
    assert_eq!(f.texts(2), ["Desktop", "Documents", "Music", "Projects"]);
    assert!(f.take().is_empty());
}

#[test]
fn dragging_the_edge_of_a_column_resizes_it() {
    let mut f = Fixture::new();

    f.click(0, 3);
    f.take();

    // The line between the first two columns is 140 pixels into the browser.
    f.send(InputEvent::MouseMove {
        position: point(150, 60),
    });
    assert_eq!(
        f.engine.widgets().pointer_shape(),
        PointerShape::ColumnResize
    );

    f.send(InputEvent::MouseDown {
        position: point(150, 60),
        button: MouseButton::Left,
        clicks: 1,
    });
    f.send(InputEvent::MouseMove {
        position: point(190, 60),
    });
    f.send(InputEvent::MouseUp {
        position: point(190, 60),
        button: MouseButton::Left,
        clicks: 1,
    });
    f.frame();

    assert_eq!(f.browser().width_of_column(0), 180);
    assert_eq!(f.browser().width_of_column(1), DEFAULT_COLUMN_WIDTH);

    let lists = f.browser().column_lists();

    assert_eq!(f.list(lists[0]).get_size().w, 181);
    assert_eq!(f.list(lists[1]).get_origin().x, 180);

    // The press on the edge selected nothing.
    assert_eq!(f.browser().selected_path(), [3]);
    assert!(f.take().is_empty());

    // A column never gets narrower than the minimum.
    f.browser().resize_column(1, 5);
    assert_eq!(f.browser().width_of_column(1), MIN_COLUMN_WIDTH);

    // Setting the width of all columns forgets the resized ones.
    f.browser().set_column_width(120);
    f.frame();

    assert_eq!(f.browser().width_of_column(0), 120);
    assert_eq!(f.list(lists[1]).get_origin().x, 120);
}

#[test]
fn the_preview_pane_describes_an_item_with_nothing_inside() {
    let browser = ColumnBrowser::new(VecTree::outline(FOLDERS))
        .preview(|source, item| format!("{}\n{}", source.text(item, 0), source.text(item, 1)));
    let mut f = Fixture::with(browser);
    let content = f.container().content();
    let pane = |f: &mut Fixture| -> Option<(Rect, String)> {
        let cache: &WidgetCache = f.engine.widgets();
        let children = cache.children_of(content).to_vec();
        let frame = children
            .iter()
            .filter_map(|&id| cache.get_as::<Frame>(id))
            .find(|frame| !frame.is_hidden())?;
        let rect = Rect::new(
            frame.get_origin().x,
            frame.get_origin().y,
            frame.get_size().w,
            frame.get_size().h,
        );
        let text = children
            .iter()
            .filter_map(|&id| cache.get_as::<Text>(id))
            .find(|text| !text.is_hidden())?;

        Some((rect, text.get_text()))
    };

    assert!(f.browser().has_preview());
    assert_eq!(pane(&mut f), None);

    // A folder opens a column, not the pane.
    f.click(0, 3);
    assert_eq!(pane(&mut f), None);

    assert!(f.browser().select_path(&[3, 4, 6, 7]));
    f.frame();
    f.frame();

    // Four columns, then the pane, which is scrolled into view.
    let (rect, text) = pane(&mut f).unwrap();

    assert_eq!(rect, Rect::new(560, 0, 141, 124 - 16));
    assert_eq!(text, "report.txt\n4 KB");
    assert_eq!(f.container().scroll_offset().x, 701 - 421);

    f.click(3, 0);
    assert!(pane(&mut f).is_some());

    assert!(f.browser().select_path(&[3]));
    f.frame();
    assert_eq!(pane(&mut f), None);
}

#[test]
fn a_changed_source_is_read_again() {
    let mut f = Fixture::new();

    assert!(f.browser().select_path(&[3, 4, 9]));
    f.frame();

    // Removing user ends the selection at Users.
    assert!(f.browser().update_source::<VecTree>(|tree| {
        tree.remove(4);
        tree.add(Some(3), ["visitor"]);
    }));
    f.frame();
    f.frame();

    assert_eq!(f.browser().selected_path(), [3]);
    assert_eq!(f.browser().column_lists().len(), 2);
    assert_eq!(f.texts(1), ["guest", "shared", "visitor"]);
    assert!(f.take().is_empty());

    // The source is a `VecTree`, not another kind.
    assert!(!f.browser().update_source::<Empty>(|_| {}));
}

#[test]
fn the_browser_draws_a_flat_frame_and_reports_its_path() {
    let mut f = Fixture::new();

    f.click(0, 3);

    let mut p = RecordingPainter::default();

    f.browser().paint(&mut p);

    let area = Rect::new(0, 0, 421, 124);

    assert!(p.calls.contains(&PaintCall::FillRect(area, Color::WHITE)));
    assert_eq!(f.browser().accessibility().value.as_deref(), Some("Users"));
}

#[test]
fn column_width_is_a_property() {
    let mut f = Fixture::new();

    assert!(f.browser().properties().iter().any(
        |property| property.name == "column_width" && property.value == PropertyValue::Int(140)
    ));
    assert!(
        f.browser()
            .set_property("column_width", &PropertyValue::Int(200))
            .unwrap()
    );
    assert!(
        !f.browser()
            .set_property("column_width", &PropertyValue::Int(200))
            .unwrap()
    );
    assert_eq!(f.browser().get_column_width(), 200);
    assert!(
        f.browser()
            .set_property("column_width", &PropertyValue::Int(3))
            .is_err()
    );

    f.frame();

    let first = f.browser().column_lists()[0];

    assert_eq!(f.list(first).get_size().w, 201);
}

#[test]
fn a_taller_browser_gets_list_views_with_enough_rows() {
    let mut f = Fixture::with(ColumnBrowser::new(VecTree::outline(FOLDERS)).size(421, 44));

    assert_eq!(f.texts(0), ["Applications", "Library"]);

    f.browser().set_size(size(421, 124));
    f.frame();
    f.frame();

    assert_eq!(f.texts(0), ["Applications", "Library", "System", "Users"]);
}
