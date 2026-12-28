// Icon Grid Widget Tests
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

//! Tests that drive an icon grid through a headless engine, frame by frame, the way
//! `Engine::run` does.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::WidgetCache;
use pushrod::composite::Composite;
use pushrod::dnd::DropTarget;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::icon_grid::{
    DEFAULT_CELL_SIZE, IconDrag, IconGrid, IconGridCallbacks, IconItem, IconSource,
};
use pushrod_widgets::container::Container;
use pushrod_widgets::icon_widget::IconWidget;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text_field::TextField;

/// The mockup's eight documents, numbered 0 to 7.
const CAPTIONS: [&str; 8] = [
    "Report", "Notes", "Budget", "Photo", "Draft", "Plan", "Ideas", "Todo",
];

/// What the callbacks saw.
#[derive(Debug, Default)]
struct Log {
    events: Vec<String>,
}

/// Makes a source of icons with these captions.
fn items(captions: &[&str]) -> Vec<IconItem> {
    captions
        .iter()
        .map(|caption| IconItem::new("missing.png", *caption))
        .collect()
}

/// A window with an icon grid at (10, 10), 330 by 140: four cells of 80 by 64 across (each 82
/// wide with the space shared), two rows, and a drop target below it.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    grid: WidgetId,
}

impl Fixture {
    /// Builds the window around a grid of the mockup's documents.
    fn new() -> Self {
        Self::with(IconGrid::new(items(&CAPTIONS)).size(330, 140))
    }

    /// Builds the window around a grid, placed at (10, 10).
    fn with(grid: IconGrid) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(400, 300), 30);
        let grid = engine.add_widget(grid.at(10, 10));
        let target = engine.add_widget(Panel::new().at(10, 190).size(100, 100));

        engine.set_drop_target(target, DropTarget::new().accepts::<IconDrag>());
        engine.on_drop(target, |log: &mut Log, _ui, payload| {
            if let Some(drag) = payload.get::<IconDrag>() {
                log.events.push(format!("dropped {:?}", drag.indices));
            }
        });
        engine.on_selection_change(grid, |log: &mut Log, _ui| {
            log.events.push("selection".into());
        });
        engine.on_activate(grid, |log: &mut Log, _ui| {
            log.events.push("activated".into());
        });
        engine.on_icon_activate(grid, |log: &mut Log, _ui, _id, index| {
            log.events.push(format!("activate {index}"));
        });
        engine.on_rename(grid, |log: &mut Log, _ui, renamed| {
            log.events
                .push(format!("renamed {} {}", renamed.index, renamed.text));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(400, 300)),
            log: Log::default(),
            grid,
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

    /// Moves the pointer to a window position.
    fn move_to(&mut self, at: Point) {
        self.send(InputEvent::MouseMove { position: at });
    }

    /// Presses the left button at a window position.
    fn press(&mut self, at: Point, clicks: u8) {
        self.move_to(at);
        self.send(InputEvent::MouseDown {
            position: at,
            button: MouseButton::Left,
            clicks,
        });
    }

    /// Releases the left button at a window position.
    fn release(&mut self, at: Point) {
        self.send(InputEvent::MouseUp {
            position: at,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Clicks at a window position.
    fn click_at(&mut self, at: Point, clicks: u8) {
        self.press(at, clicks);
        self.release(at);
    }

    /// Clicks at a window position with keys held.
    fn click_with(&mut self, at: Point, modifiers: Modifiers) {
        self.send(InputEvent::ModifiersChanged(modifiers));
        self.click_at(at, 1);
        self.send(InputEvent::ModifiersChanged(Modifiers::empty()));
    }

    /// Drags with the left button from one window position to another, in steps.
    fn drag(&mut self, from: Point, to: Point) {
        self.press(from, 1);

        for step in 1..=4 {
            self.move_to(point(
                from.x + (to.x - from.x) * step / 4,
                from.y + (to.y - from.y) * step / 4,
            ));
        }

        self.release(to);
    }

    /// Returns the window position of the middle of an icon of the mockup's grid.
    fn icon_at(index: usize) -> Point {
        let (column, row) = ((index % 4) as i32, (index / 4) as i32);

        point(52 + column * 82, 43 + row * 64)
    }

    /// Presses a key, with keys held.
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

    /// Types text into the widget with the keyboard.
    fn type_text(&mut self, text: &str) {
        self.send(InputEvent::Text(text.to_string()));
    }

    /// Returns the grid.
    fn grid(&mut self) -> &mut IconGrid {
        let id = self.grid;

        self.engine.widgets().get_as_mut::<IconGrid>(id).unwrap()
    }

    /// Returns the container the cells scroll in.
    fn container(&mut self) -> &mut Container {
        let id = self.grid().part("container").unwrap();

        self.engine.widgets().get_as_mut::<Container>(id).unwrap()
    }

    /// Returns the cell widgets made so far.
    fn cells(&mut self) -> Vec<WidgetId> {
        let content = self.container().content();

        self.engine.widgets().children_of(content).to_vec()
    }

    /// Returns the caption, place, and selected look of each cell shown, top to bottom.
    fn shown(&mut self) -> Vec<(String, Point, bool)> {
        let cells = self.cells();
        let cache: &WidgetCache = self.engine.widgets();
        let mut shown: Vec<(String, Point, bool)> = cells
            .into_iter()
            .filter_map(|id| cache.get_as::<IconWidget>(id))
            .filter(|icon| !icon.is_hidden())
            .map(|icon| {
                (
                    icon.caption().to_string(),
                    icon.get_origin(),
                    icon.is_selected(),
                )
            })
            .collect();

        shown.sort_by_key(|(_, at, _)| (at.y, at.x));
        shown
    }

    /// Returns the captions of the cells shown, top to bottom.
    fn captions(&mut self) -> Vec<String> {
        self.shown()
            .into_iter()
            .map(|(caption, _, _)| caption)
            .collect()
    }

    /// Returns the captions of the cells drawn selected.
    fn selected_captions(&mut self) -> Vec<String> {
        self.shown()
            .into_iter()
            .filter(|(_, _, selected)| *selected)
            .map(|(caption, _, _)| caption)
            .collect()
    }

    /// Returns the editor part.
    fn editor(&mut self) -> &mut TextField {
        let id = self.grid().part("editor").unwrap();

        self.engine.widgets().get_as_mut::<TextField>(id).unwrap()
    }

    /// Takes what the callbacks saw.
    fn take(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log.events)
    }
}

#[test]
fn the_icons_stand_in_a_grid_as_in_the_mockup() {
    let mut f = Fixture::new();

    assert_eq!(f.grid().column_count(), 4);
    assert_eq!(f.grid().get_cell_size(), DEFAULT_CELL_SIZE);
    assert_eq!(f.captions(), CAPTIONS);

    let shown = f.shown();

    // Four across, 82 pixels apart, in two rows 64 apart; each icon 2 pixels inside its cell.
    assert_eq!(shown[0].1, point(3, 2));
    assert_eq!(shown[1].1, point(85, 2));
    assert_eq!(shown[4].1, point(3, 66));
    assert!(f.selected_captions().is_empty());
    assert!(f.take().is_empty());
}

#[test]
fn the_grid_reflows_when_it_is_resized() {
    let mut f = Fixture::new();

    f.grid().set_size(size(250, 230));
    f.frame();

    // 248 pixels inside the frame: three across, 82 apart, in three rows.
    assert_eq!(f.grid().column_count(), 3);

    let shown = f.shown();

    assert_eq!(shown.len(), 8);
    assert_eq!(shown[3].0, "Photo");
    assert_eq!(shown[3].1, point(3, 66));
}

#[test]
fn only_the_cells_in_view_are_made_and_they_follow_the_scrolling() {
    let captions: Vec<String> = (0..500).map(|i| format!("File {i}")).collect();
    let names: Vec<&str> = captions.iter().map(String::as_str).collect();
    let mut f = Fixture::with(IconGrid::new(items(&names)).size(330, 140));

    // The scroll bar takes 16 pixels: three across, and three rows at least partly in view.
    assert_eq!(f.grid().column_count(), 3);
    assert!(f.cells().len() <= 12, "{} cells made", f.cells().len());
    assert_eq!(f.captions()[..3], ["File 0", "File 1", "File 2"]);

    f.container().scroll_to(point(0, 64 * 100));
    f.frame();
    f.frame();

    assert!(f.cells().len() <= 12, "{} cells made", f.cells().len());
    assert_eq!(f.captions()[0], "File 300");
    assert!(f.captions().contains(&"File 302".to_string()));
}

#[test]
fn a_click_selects_one_icon_and_ctrl_and_shift_add_to_it() {
    let mut f = Fixture::new();

    f.click_at(Fixture::icon_at(1), 1);

    assert_eq!(f.grid().selection(), [1]);
    assert_eq!(f.selected_captions(), ["Notes"]);
    assert_eq!(f.take(), ["selection"]);

    f.click_with(Fixture::icon_at(6), Modifiers::CTRL);
    assert_eq!(f.grid().selection(), [1, 6]);

    f.click_with(Fixture::icon_at(1), Modifiers::CTRL);
    assert_eq!(f.grid().selection(), [6]);

    // From Notes, the icon clicked last, to Photo.
    f.click_with(Fixture::icon_at(3), Modifiers::SHIFT);
    assert_eq!(f.grid().selection(), [1, 2, 3]);
    assert_eq!(f.take(), ["selection", "selection", "selection"]);

    // A click on one of several selected icons selects it alone.
    f.click_at(Fixture::icon_at(5), 1);
    assert_eq!(f.grid().selection(), [5]);

    // A click on empty space clears the selection.
    f.click_at(point(30, 144), 1);
    assert!(f.grid().selection().is_empty());
    assert_eq!(f.take(), ["selection", "selection"]);
}

#[test]
fn the_rubber_band_selects_the_four_icons_it_touches() {
    let mut f = Fixture::new();
    let (from, to) = (point(257, 144), point(100, 15));

    f.press(from, 1);
    f.move_to(point(200, 100));
    f.move_to(to);

    // The dotted band shows while the button is down, cut to the cells' area.
    let band = f.engine.widgets().drag_outline().unwrap();

    assert_eq!((band.x, band.y), (100, 15));
    assert_eq!(f.selected_captions(), ["Notes", "Budget", "Plan", "Ideas"]);

    f.release(to);

    assert_eq!(f.grid().selection(), [1, 2, 5, 6]);
    assert!(f.engine.widgets().drag_outline().is_none());
    assert!(f.take().contains(&"selection".to_string()));

    // With Ctrl, a band adds to the selection.
    f.send(InputEvent::ModifiersChanged(Modifiers::CTRL));
    f.drag(point(20, 144), point(20, 100));
    f.send(InputEvent::ModifiersChanged(Modifiers::empty()));

    assert_eq!(f.grid().selection(), [1, 2, 4, 5, 6]);
}

#[test]
fn the_arrow_keys_move_the_selection_and_shift_extends_it() {
    let mut f = Fixture::new();

    f.click_at(Fixture::icon_at(0), 1);
    f.take();

    f.key(Key::Right);
    assert_eq!(f.grid().selection(), [1]);

    f.key(Key::Down);
    assert_eq!(f.grid().selection(), [5]);
    assert_eq!(f.grid().cursor(), Some(5));

    f.key_with(Key::Right, Modifiers::SHIFT);
    assert_eq!(f.grid().selection(), [5, 6]);

    f.key(Key::Up);
    assert_eq!(f.grid().selection(), [2]);

    f.key(Key::End);
    assert_eq!(f.grid().selection(), [7]);

    f.key(Key::Home);
    assert_eq!(f.grid().selection(), [0]);

    f.key_with(Key::Char('a'), Modifiers::CTRL);
    assert_eq!(f.grid().selection(), (0..8).collect::<Vec<_>>());
    assert_eq!(f.take().len(), 7);
}

#[test]
fn typing_jumps_to_the_first_matching_caption() {
    let mut f = Fixture::new();

    f.click_at(Fixture::icon_at(7), 1);
    f.key(Key::Char('p'));

    // Photo comes before Plan.
    assert_eq!(f.grid().selection(), [3]);

    f.key(Key::Char('l'));
    assert_eq!(f.grid().selection(), [5]);

    // Nothing starts with "plz": the selection stays.
    f.key(Key::Char('z'));
    assert_eq!(f.grid().selection(), [5]);
}

#[test]
fn double_click_and_return_activate_the_icon() {
    let mut f = Fixture::new();

    f.click_at(Fixture::icon_at(2), 1);
    f.click_at(Fixture::icon_at(2), 2);

    assert_eq!(f.take(), ["selection", "activated", "activate 2"]);

    f.key(Key::Right);
    f.key(Key::Return);

    assert_eq!(f.take(), ["selection", "activated", "activate 3"]);
}

#[test]
fn f2_renames_the_caption_in_place() {
    let mut f = Fixture::new();
    let editor = f.grid().part("editor").unwrap();

    f.click_at(Fixture::icon_at(6), 1);
    f.take();
    f.key(Key::F(2));

    assert_eq!(f.grid().renaming(), Some(6));
    assert!(!f.editor().is_hidden());
    assert_eq!(f.editor().text(), "Ideas");
    assert_eq!(f.engine.widgets().focused(), Some(editor));

    // Over the caption of Ideas, the third cell of the second row, and wider than the cell.
    let at = f.editor().get_origin();

    assert_eq!(at, point(1 + 164 + 1 - 10, 1 + 64 + 64 - 24));
    assert_eq!(f.editor().get_size(), size(100, 24));

    f.type_text("Ideas 2");
    f.key(Key::Return);

    assert_eq!(f.take(), ["renamed 6 Ideas 2"]);
    assert_eq!(f.grid().caption(6).as_deref(), Some("Ideas 2"));
    assert_eq!(f.captions()[6], "Ideas 2");
    assert!(f.editor().is_hidden());
    assert_eq!(f.grid().renaming(), None);
    assert_eq!(f.engine.widgets().focused(), Some(f.grid));
}

#[test]
fn escape_drops_the_new_caption_and_a_click_elsewhere_keeps_it() {
    let mut f = Fixture::new();

    assert!(f.grid().start_rename(0));
    f.frame();
    f.type_text("Annual report");
    f.key(Key::Escape);

    assert_eq!(f.grid().caption(0).as_deref(), Some("Report"));
    assert!(f.take().is_empty());

    assert!(f.grid().start_rename(1));
    f.frame();
    f.type_text("Minutes");
    f.click_at(Fixture::icon_at(7), 1);

    assert_eq!(f.grid().caption(1).as_deref(), Some("Minutes"));
    assert!(f.take().contains(&"renamed 1 Minutes".to_string()));

    // Past the end there is nothing to rename.
    assert!(!f.grid().start_rename(8));
}

#[test]
fn dragging_icons_between_two_others_moves_them() {
    let mut f = Fixture::new();
    let mark = f.grid().part("mark").unwrap();

    f.press(Fixture::icon_at(0), 1);

    // The right half of Budget's cell: the gap before Photo.
    for x in [60, 120, 180, 241] {
        f.move_to(point(x, 40));
    }

    assert!(!f.engine.widgets().get(mark).unwrap().is_hidden());

    f.release(point(241, 40));

    assert_eq!(f.captions()[..4], ["Notes", "Budget", "Report", "Photo"]);
    assert_eq!(f.grid().selection(), [2]);
    assert!(f.engine.widgets().get(mark).unwrap().is_hidden());
}

#[test]
fn icons_can_be_dragged_out_to_another_widget() {
    let mut f = Fixture::new();

    f.click_with(Fixture::icon_at(1), Modifiers::CTRL);
    f.click_with(Fixture::icon_at(3), Modifiers::CTRL);
    f.take();
    f.drag(Fixture::icon_at(3), point(50, 230));

    assert_eq!(f.take(), ["dropped [1, 3]"]);
    // Dropped elsewhere, the icons stay where they were.
    assert_eq!(f.captions(), CAPTIONS);
}

/// Three icons that cannot be renamed or moved.
struct Fixed;

impl IconSource for Fixed {
    fn len(&self) -> usize {
        3
    }

    fn image(&self, _index: usize) -> String {
        String::new()
    }

    fn caption(&self, index: usize) -> String {
        format!("Fixed {index}")
    }
}

#[test]
fn a_source_that_refuses_keeps_its_captions_and_order() {
    let mut f = Fixture::with(IconGrid::new(Fixed).size(330, 140));

    assert!(f.grid().start_rename(0));
    f.frame();
    f.type_text("Other");
    f.key(Key::Return);
    assert_eq!(f.grid().caption(0).as_deref(), Some("Fixed 0"));

    f.drag(Fixture::icon_at(0), point(200, 40));
    assert_eq!(f.captions(), ["Fixed 0", "Fixed 1", "Fixed 2"]);
    assert!(!f.take().iter().any(|e| e.starts_with("renamed")));
}

#[test]
fn update_source_reads_the_icons_again() {
    let mut f = Fixture::new();

    f.grid().set_selection(&[6, 7]);
    f.frame();
    assert!(f.take().is_empty());

    assert!(
        f.grid()
            .update_source::<Vec<IconItem>>(|icons| icons.truncate(7))
    );
    f.frame();

    assert_eq!(f.grid().len(), 7);
    assert_eq!(f.grid().selection(), [6]);
    assert_eq!(f.captions().len(), 7);
    assert!(!f.grid().update_source::<Fixed>(|_| {}));
}

#[test]
fn vec_sources_move_and_rename_their_items() {
    let mut icons = items(&["A", "B", "C", "D", "E"]);

    assert!(icons.move_items(&[0, 2], 4));
    assert_eq!(
        icons.iter().map(|i| i.caption.as_str()).collect::<Vec<_>>(),
        ["B", "D", "A", "C", "E"]
    );
    assert!(icons.move_items(&[4], 0));
    assert_eq!(icons[0].caption, "E");
    assert!(!icons.move_items(&[1, 0], 0));
    assert!(!icons.move_items(&[9], 0));
    assert!(!icons.move_items(&[], 0));
    assert!(icons.rename(1, "Bee"));
    assert!(!icons.rename(9, "None"));
    assert_eq!(IconSource::caption(&icons, 1), "Bee");
    assert_eq!(IconSource::image(&icons, 9), "");
}

#[test]
fn the_cell_size_is_a_property() {
    let mut grid = IconGrid::new(items(&CAPTIONS)).cell_size(size(4, 100));

    // Too small a side is raised.
    assert_eq!(grid.get_cell_size(), size(16, 100));
    assert!(
        grid.set_property("cell_width", &PropertyValue::Int(96))
            .unwrap()
    );
    assert_eq!(grid.get_cell_size(), size(96, 100));
    assert!(
        grid.set_property("cell_height", &PropertyValue::Int(2))
            .is_err()
    );
    assert!(
        grid.properties()
            .iter()
            .any(|p| p.name == "cell_height" && p.value == PropertyValue::Int(100))
    );
}

#[test]
fn the_keyboard_scrolls_its_icon_into_view() {
    let captions: Vec<String> = (0..60).map(|i| format!("File {i}")).collect();
    let names: Vec<&str> = captions.iter().map(String::as_str).collect();
    let mut f = Fixture::with(IconGrid::new(items(&names)).size(330, 140));

    f.click_at(Fixture::icon_at(0), 1);
    f.key(Key::End);

    assert_eq!(f.grid().selection(), [59]);
    assert!(f.container().scroll_offset().y > 0);
    assert!(f.captions().contains(&"File 59".to_string()));
    assert_eq!(f.selected_captions(), ["File 59"]);

    f.key(Key::Home);

    assert_eq!(f.container().scroll_offset().y, 0);
    assert_eq!(f.captions()[0], "File 0");
}
