// Tool Palette Tests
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

//! Tests that drive a tool palette through a headless engine, frame by frame, the way
//! `Engine::run` does: input is dispatched, the frame is drawn (which arranges the parts), and
//! the queued events reach the callbacks.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::dnd::DropTarget;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::layout::Row;
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_extra_widgets::tool_palette::{
    DEFAULT_CELL_SIZE, ToolDrag, ToolDragImage, ToolItem, ToolLayout, ToolMode, ToolPalette,
    ToolPaletteCallbacks,
};
use pushrod_widgets::panel::Panel;

/// What the callbacks saw.
#[derive(Debug, Default)]
struct Log {
    /// One entry per event: `"selected <index>"`, `"activated <index>"`, `"drag <index>"`,
    /// `"dropped <name>"`, `"core selection"`, or `"core activated"`.
    events: Vec<String>,
}

/// A 320 by 240 window with a palette at (10, 10) and a drop target at (200, 10).
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    palette: WidgetId,
}

impl Fixture {
    /// Builds the window around a palette of the mockup's eight tools in two columns.
    ///
    /// # Arguments
    ///
    /// * `mode` - The palette's mode.
    /// * `layout` - The palette's layout.
    fn new(mode: ToolMode, layout: ToolLayout) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(320, 240), 30);
        let mut palette = ToolPalette::new().layout(layout).mode(mode).at(10, 10);

        for (name, glyph) in [
            ("Arrow", "↖"),
            ("Pencil", "/"),
            ("Line", "—"),
            ("Rectangle", "□"),
            ("Ellipse", "○"),
            ("Filled Rectangle", "■"),
            ("Text", "A"),
            ("Label", "Ab"),
        ] {
            palette.add_item(ToolItem::text(name, glyph));
        }

        let palette = engine.add_widget(palette);
        let target = engine.add_widget(Panel::new().at(200, 10).size(100, 100));

        engine.set_drop_target(target, DropTarget::new().accepts::<ToolDrag>());
        engine.on_drop(target, |log: &mut Log, _ui, payload| {
            if let Some(drag) = payload.get::<ToolDrag>() {
                log.events.push(format!("dropped {}", drag.name));
            }
        });
        engine.on_tool_selected(palette, |log: &mut Log, _ui, _id, index| {
            log.events.push(format!("selected {index}"));
        });
        engine.on_tool_activated(palette, |log: &mut Log, _ui, _id, index| {
            log.events.push(format!("activated {index}"));
        });
        engine.on_drag_start(palette, |log: &mut Log, _ui, _id, index| {
            log.events.push(format!("drag {index}"));
        });
        engine.on_selection_change(palette, |log: &mut Log, _ui| {
            log.events.push("core selection".into());
        });
        engine.on_activate(palette, |log: &mut Log, _ui| {
            log.events.push("core activated".into());
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(320, 240)),
            log: Log::default(),
            palette,
        };

        fixture.frame();
        fixture
    }

    /// Draws a frame and delivers what it queued, as one turn of `Engine::run`.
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

    /// Returns the window position of an item's center.
    fn center(&mut self, index: usize) -> (i32, i32) {
        let rect = self.palette().item_rect(index).unwrap();
        let origin = self.palette().get_origin();

        (
            origin.x + rect.x + rect.w as i32 / 2,
            origin.y + rect.y + rect.h as i32 / 2,
        )
    }

    /// Moves the pointer to a window position.
    fn move_to(&mut self, (x, y): (i32, i32)) {
        self.send(InputEvent::MouseMove {
            position: point(x, y),
        });
    }

    /// Presses the left button at a window position.
    fn press(&mut self, at: (i32, i32)) {
        self.move_to(at);
        self.send(InputEvent::MouseDown {
            position: point(at.0, at.1),
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Releases the left button at a window position.
    fn release(&mut self, (x, y): (i32, i32)) {
        self.send(InputEvent::MouseUp {
            position: point(x, y),
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Clicks an item.
    fn click(&mut self, index: usize) {
        let at = self.center(index);

        self.press(at);
        self.release(at);
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
    }

    /// Returns the palette.
    fn palette(&mut self) -> &ToolPalette {
        let id = self.palette;

        self.engine.widgets().get_as::<ToolPalette>(id).unwrap()
    }
}

#[test]
fn select_mode_selects_the_clicked_item_once() {
    let mut f = Fixture::new(ToolMode::Select, ToolLayout::default());

    f.click(3);
    f.click(3);

    assert_eq!(f.palette().selected(), Some(3));
    assert_eq!(f.log.events, vec!["selected 3", "core selection"]);
}

#[test]
fn click_mode_activates_only_when_released_over_the_item() {
    let mut f = Fixture::new(ToolMode::Click, ToolLayout::default());

    f.click(1);

    let start = f.center(2);

    f.press(start);
    f.move_to((300, 230));
    f.release((300, 230));

    assert_eq!(f.palette().selected(), None);
    assert_eq!(f.log.events, vec!["activated 1", "core activated"]);
}

#[test]
fn arrow_keys_move_and_return_activates() {
    let mut f = Fixture::new(ToolMode::Select, ToolLayout::default());
    let palette = f.palette;

    f.engine.widgets().set_focus(palette);
    f.key(Key::Right);
    f.key(Key::Right);
    f.key(Key::Down);
    f.key(Key::Return);

    assert_eq!(f.palette().cursor(), Some(3));
    assert_eq!(f.palette().selected(), Some(3));
    assert_eq!(f.log.events, vec!["selected 3", "core selection"]);

    f.key(Key::Left);
    f.key(Key::Char(' '));
    assert_eq!(f.palette().selected(), Some(2));
}

#[test]
fn the_grid_shows_names_as_tooltips() {
    let mut f = Fixture::new(ToolMode::Select, ToolLayout::default());
    let pencil = f.center(1);

    f.move_to(pencil);
    assert_eq!(f.palette().tooltip(), "Pencil");

    // A line between cells has no item, so no tooltip.
    f.move_to((10 + DEFAULT_CELL_SIZE as i32, 20));
    assert_eq!(f.palette().tooltip(), "");
}

#[test]
fn a_list_shows_no_tooltips() {
    let mut f = Fixture::new(ToolMode::Select, ToolLayout::List);
    let pencil = f.center(1);

    f.move_to(pencil);
    assert_eq!(f.palette().tooltip(), "");
}

#[test]
fn drag_mode_drags_an_item_out_to_a_drop_target() {
    let mut f = Fixture::new(ToolMode::Drag, ToolLayout::List);
    let button = f.center(3);

    f.press(button);
    f.move_to((button.0 + 20, button.1));

    let image = f.palette().drag_image().unwrap();
    let preview = f.engine.widgets().get_as::<ToolDragImage>(image).unwrap();

    assert_eq!(preview.text(), "Rectangle");
    assert!(!preview.is_hidden());
    assert!(f.engine.widgets().is_dragging());

    f.move_to((250, 50));
    f.release((250, 50));

    assert!(!f.engine.widgets().is_dragging());
    assert_eq!(f.palette().selected(), Some(3));
    assert_eq!(
        f.log.events,
        vec![
            "selected 3",
            "core selection",
            "drag 3",
            "dropped Rectangle"
        ]
    );
}

#[test]
fn a_drag_does_not_reflow_a_root_layout() {
    let mut f = Fixture::new(ToolMode::Drag, ToolLayout::List);
    let palette = f.palette;
    let children = f.engine.widgets().children_of(ROOT_WIDGET_ID).to_vec();
    let target = children
        .into_iter()
        .find(|&id| f.engine.widgets().get_as::<Panel>(id).is_some())
        .unwrap();

    f.engine
        .widgets()
        .get_mut(ROOT_WIDGET_ID)
        .unwrap()
        .set_layout(Box::new(Row::new()));
    f.frame();

    let origins = |f: &mut Fixture| {
        [palette, target].map(|id| f.engine.widgets().get(id).unwrap().get_origin())
    };
    let before = origins(&mut f);
    let button = f.center(3);

    f.press(button);
    f.move_to((button.0 + 20, button.1));
    assert!(f.engine.widgets().is_dragging());
    assert_eq!(origins(&mut f), before);

    // The image follows the pointer; no layout moves it into a slot.
    let image = f.palette().drag_image().unwrap();
    let at = f.engine.widgets().get(image).unwrap().get_origin();

    f.move_to((button.0 + 30, button.1));
    let moved = f.engine.widgets().get(image).unwrap().get_origin();
    assert_eq!((moved.x - at.x, moved.y - at.y), (10, 0));
    assert_eq!(origins(&mut f), before);

    f.release((button.0 + 30, button.1));
    assert!(!f.engine.widgets().is_dragging());
    assert_eq!(origins(&mut f), before);
}

#[test]
fn a_drag_from_off_an_item_carries_nothing() {
    let mut f = Fixture::new(ToolMode::Drag, ToolLayout::List);
    let palette = f.palette;
    let button = f.center(3);

    f.click(3);

    // Taller than its rows, so the bottom is empty space inside the palette.
    if let Some(p) = f.engine.widgets().get_as_mut::<ToolPalette>(palette) {
        let width = p.get_size().w;

        p.set_size(size(width, 225));
    }

    f.frame();

    let rect = f.palette().item_rect(7).unwrap();
    let empty = (button.0, 10 + rect.y + rect.h as i32 + 5);

    assert!(empty.1 < 10 + 225);

    f.press(empty);
    f.move_to((empty.0 + 20, empty.1));

    let image = f.palette().drag_image().unwrap();
    let preview = f.engine.widgets().get_as::<ToolDragImage>(image).unwrap();

    assert_eq!(preview.text(), "");

    f.move_to((250, 50));
    f.release((250, 50));
    assert!(!f.log.events.iter().any(|e| e.starts_with("dropped")));
}

#[test]
fn leaving_drag_mode_forgets_the_dragged_item() {
    let mut f = Fixture::new(ToolMode::Drag, ToolLayout::List);
    let palette = f.palette;
    let button = f.center(3);

    f.press(button);

    if let Some(p) = f.engine.widgets().get_as_mut::<ToolPalette>(palette) {
        p.set_mode(ToolMode::Select);
    }

    f.move_to((button.0 + 20, button.1));
    f.move_to((250, 50));
    f.release((250, 50));
    assert!(!f.log.events.iter().any(|e| e.starts_with("dropped")));
}

#[test]
fn drag_mode_shares_one_drag_image_between_palettes() {
    let mut f = Fixture::new(ToolMode::Drag, ToolLayout::List);
    let second = f
        .engine
        .add_widget(ToolPalette::new().mode(ToolMode::Drag).at(10, 200));

    f.frame();

    let first = f.palette().drag_image();
    let other = f
        .engine
        .widgets()
        .get_as::<ToolPalette>(second)
        .unwrap()
        .drag_image();

    assert!(first.is_some());
    assert_eq!(first, other);
}

#[test]
fn return_in_drag_mode_selects_and_activates() {
    let mut f = Fixture::new(ToolMode::Drag, ToolLayout::List);
    let palette = f.palette;

    f.engine.widgets().set_focus(palette);
    f.key(Key::Down);
    f.key(Key::Return);

    assert_eq!(
        f.log.events,
        vec![
            "selected 0",
            "core selection",
            "activated 0",
            "core activated"
        ]
    );
}

#[test]
fn the_filter_narrows_what_can_be_clicked() {
    let mut f = Fixture::new(ToolMode::Select, ToolLayout::default());
    let palette = f.palette;

    if let Some(p) = f.engine.widgets().get_as_mut::<ToolPalette>(palette) {
        p.set_filter("rect");
    }

    f.frame();

    // "Rectangle" and "Filled Rectangle" are left, side by side.
    assert_eq!(f.palette().item_rect(3).map(|r| (r.x, r.y)), Some((0, 0)));
    assert!(f.palette().item_rect(0).is_none());

    f.click(5);
    assert_eq!(f.palette().selected(), Some(5));
}
