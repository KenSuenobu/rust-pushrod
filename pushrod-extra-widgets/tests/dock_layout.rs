// Dock Layout tests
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

//! Tests that drive a dock layout through a headless engine, frame by frame, the way
//! `Engine::run` does: input is dispatched, the frame is drawn (which arranges the parts), and
//! the queued events reach the callbacks.  The layout is the mockup's: Project and Outline on the
//! left, main.rs in the center, and Output below it.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::Composite;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Behavior, Widget, WidgetId};
use pushrod_extra_widgets::dock_layout::{
    DockArea, DockLayout, DockLayoutCallbacks, DockPreview, Pane, PaneActivated, PaneHidden,
    PanePlace, PaneRestored,
};
use pushrod_widgets::button::Button;
use pushrod_widgets::menu::{Menu, MenuItem};

/// Where the layout is in the window.
const AT: (i32, i32) = (20, 20);

/// The panes, by the order they are added in.
const PROJECT: usize = 0;
const OUTLINE: usize = 1;
const EDITOR: usize = 2;
const OUTPUT: usize = 3;

/// A window holding a dock layout, with the events it reported.
struct Fixture {
    engine: Engine<Vec<String>>,
    backend: HeadlessBackend,
    log: Vec<String>,
    dock: WidgetId,
}

impl Fixture {
    /// Builds the window, 520 by 320 with the 460 by 260 layout at (20, 20), and draws it.
    fn new() -> Self {
        let mut engine: Engine<Vec<String>> = Engine::new(size(520, 320), 30);
        let mut dock = DockLayout::new()
            .at(AT.0, AT.1)
            .pane(Pane::new("project", "Project").area(DockArea::Left))
            .pane(Pane::new("outline", "Outline").area(DockArea::Left))
            .pane(Pane::new("editor", "main.rs").closable(true))
            .pane(Pane::new("output", "Output").area(DockArea::Bottom));

        dock.set_name(Some("workbench"));

        let dock = engine.add_widget(dock);

        engine.on_pane_move(dock, |log: &mut Vec<String>, _ui, _id, pane, to| {
            log.push(format!("move {pane} {to:?}"));
        });
        engine.on_pane_float(dock, |log: &mut Vec<String>, _ui, _id, pane| {
            log.push(format!("float {pane}"));
        });
        engine.on_pane_close(dock, |log: &mut Vec<String>, _ui, _id, pane| {
            log.push(format!("close {pane}"));
        });
        engine.on_custom::<DockPreview, _>(|log: &mut Vec<String>, _ui, _source, preview| {
            log.push(format!("preview {:?}", preview.target));
        });
        engine.on_custom::<PaneActivated, _>(|log: &mut Vec<String>, _ui, _source, event| {
            log.push(format!("activate {}", event.pane));
        });
        engine.on_custom::<PaneHidden, _>(|log: &mut Vec<String>, _ui, _source, event| {
            log.push(format!("hidden {}", event.pane));
        });
        engine.on_custom::<PaneRestored, _>(|log: &mut Vec<String>, _ui, _source, event| {
            log.push(format!("restored {}", event.pane));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(520, 320)),
            log: Vec::new(),
            dock,
        };

        fixture.frame();
        fixture
    }

    /// Draws a few frames and delivers what they queued.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.log);
        }
    }

    /// Returns the layout.
    fn dock(&mut self) -> &mut DockLayout {
        self.engine
            .widgets()
            .get_as_mut::<DockLayout>(self.dock)
            .unwrap()
    }

    /// Returns a point on a docked pane's tab, near its left end, in window coordinates.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane.
    fn tab(&mut self, pane: usize) -> Point {
        let rect = self.dock().tab_rect(pane).unwrap();

        point(AT.0 + rect.x + 8, AT.1 + rect.y + 10)
    }

    /// Returns one of the layout's parts.
    ///
    /// # Arguments
    ///
    /// * `name` - The part's name.
    fn part(&mut self, name: &str) -> WidgetId {
        self.dock().part(name).unwrap()
    }

    /// Returns whether a part is shown.
    ///
    /// # Arguments
    ///
    /// * `name` - The part's name.
    fn shown(&mut self, name: &str) -> bool {
        let part = self.part(name);

        !self.engine.widgets().get(part).unwrap().is_hidden()
    }

    /// Returns where a part is, in window coordinates.
    ///
    /// # Arguments
    ///
    /// * `name` - The part's name.
    fn rect(&mut self, name: &str) -> Rect {
        let part = self.part(name);
        let origin = self.engine.widgets().absolute_origin(part);
        let extent = self.engine.widgets().get(part).unwrap().get_size();

        Rect::new(origin.x, origin.y, extent.w, extent.h)
    }

    /// Returns the middle of a part, in window coordinates.
    ///
    /// # Arguments
    ///
    /// * `name` - The part's name.
    fn middle(&mut self, name: &str) -> Point {
        let rect = self.rect(name);

        point(rect.x + rect.w as i32 / 2, rect.y + rect.h as i32 / 2)
    }

    /// Sends a mouse button down or up.
    ///
    /// # Arguments
    ///
    /// * `position` - Where, in window coordinates.
    /// * `button` - Which button.
    /// * `down` - `true` for a press.
    /// * `clicks` - 1, or 2 for the second press of a double-click.
    fn button(&mut self, position: Point, button: MouseButton, down: bool, clicks: u8) {
        let event = if down {
            InputEvent::MouseDown {
                position,
                button,
                clicks,
            }
        } else {
            InputEvent::MouseUp {
                position,
                button,
                clicks,
            }
        };

        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Moves the pointer.
    ///
    /// # Arguments
    ///
    /// * `position` - Where to, in window coordinates.
    fn move_to(&mut self, position: Point) {
        self.engine
            .dispatch(InputEvent::MouseMove { position }, &mut self.log);
        self.frame();
    }

    /// Presses and releases a mouse button at a window position.
    ///
    /// # Arguments
    ///
    /// * `position` - Where.
    /// * `button` - Which button.
    fn click_with(&mut self, position: Point, button: MouseButton) {
        self.move_to(position);
        self.button(position, button, true, 1);
        self.button(position, button, false, 1);
    }

    /// Clicks the left button at a window position.
    ///
    /// # Arguments
    ///
    /// * `position` - Where.
    fn click(&mut self, position: Point) {
        self.click_with(position, MouseButton::Left);
    }

    /// Presses the left button and moves far enough to start a drag, so the guides show.
    ///
    /// # Arguments
    ///
    /// * `from` - Where the button goes down.
    fn start_drag(&mut self, from: Point) {
        self.move_to(from);
        self.button(from, MouseButton::Left, true, 1);
        self.move_to(point(from.x + 6, from.y + 6));
    }

    /// Moves a drag to a window position and releases the left button there.
    ///
    /// # Arguments
    ///
    /// * `to` - Where the button comes up.
    fn drop_at(&mut self, to: Point) {
        self.move_to(to);
        self.button(to, MouseButton::Left, false, 1);
    }

    /// Drags a docked pane's tab onto a drop guide.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane.
    /// * `area` - The guide's area.
    fn drag_to_guide(&mut self, pane: usize, area: DockArea) {
        let from = self.tab(pane);

        self.start_drag(from);

        let guide = self.middle(guide_name(area));

        self.drop_at(guide);
    }

    /// Presses a key.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifier keys held.
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.engine.dispatch(
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat: false,
            },
            &mut self.log,
        );
        self.frame();
    }

    /// Returns the open menu's items: each label, without its padding, and whether it can be
    /// chosen.
    fn menu_rows(&mut self) -> Vec<(String, bool)> {
        let menu = self.dock().menu().unwrap();
        let cache = self.engine.widgets();
        let items = cache.get_as::<Menu>(menu).unwrap().items();

        items
            .into_iter()
            .map(|id| {
                let item = cache.get_as::<MenuItem>(id).unwrap();

                (item.get_text().trim_end().to_string(), item.is_enabled())
            })
            .collect()
    }

    /// Clicks an item of the open menu.
    ///
    /// # Arguments
    ///
    /// * `index` - The item's position.
    fn choose(&mut self, index: usize) {
        let menu = self.dock().menu().unwrap();
        let item = self.engine.widgets().get_as::<Menu>(menu).unwrap().items()[index];
        let origin = self.engine.widgets().absolute_origin(item);
        let extent = self.engine.widgets().get(item).unwrap().get_size();

        self.click(point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        ));
    }
}

/// Returns the name of the guide part that drops into an area.
///
/// # Arguments
///
/// * `area` - The area.
fn guide_name(area: DockArea) -> &'static str {
    match area {
        DockArea::Left => "guide:0",
        DockArea::Right => "guide:1",
        DockArea::Top => "guide:2",
        DockArea::Bottom => "guide:3",
        DockArea::Center => "guide:4",
    }
}

#[test]
fn a_new_layout_shows_the_first_pane_of_each_group_and_reports_nothing() {
    let mut fixture = Fixture::new();

    assert!(fixture.log.is_empty());
    assert!(fixture.shown("pane:0"));
    assert!(!fixture.shown("pane:1"));
    assert!(fixture.shown("pane:2"));
    assert!(fixture.shown("pane:3"));
    // As in the mockup: 130 wide on the left, the center beside it, and Output below.
    assert_eq!(fixture.rect("pane:0"), Rect::new(27, 47, 128, 226));
    assert_eq!(fixture.rect("pane:2"), Rect::new(163, 47, 310, 148));
    assert_eq!(fixture.rect("pane:3"), Rect::new(163, 223, 310, 50));

    for part in ["frame:3", "guide:0", "guide:4", "preview", "ghost"] {
        assert!(!fixture.shown(part), "{part}");
    }
}

#[test]
fn clicking_a_tab_shows_its_pane() {
    let mut fixture = Fixture::new();
    let at = fixture.tab(OUTLINE);

    fixture.click(at);

    assert_eq!(fixture.dock().active(DockArea::Left), Some(OUTLINE));
    assert!(fixture.shown("pane:1"));
    assert!(!fixture.shown("pane:0"));
    assert_eq!(fixture.log, ["activate 1"]);

    // Clicking the same tab again is not a change.
    fixture.click(at);
    assert_eq!(fixture.log, ["activate 1"]);
}

#[test]
fn dragging_a_tab_shows_the_guides_and_a_dithered_preview_of_the_drop() {
    let mut fixture = Fixture::new();
    let from = fixture.tab(OUTPUT);

    fixture.start_drag(from);

    // The five guides are a cross of 22-pixel squares in the middle of the center area.
    let center = fixture.rect(guide_name(DockArea::Center));

    assert_eq!(center, Rect::new(307, 100, 22, 22));
    assert_eq!(
        fixture.rect(guide_name(DockArea::Right)),
        Rect::new(335, 100, 22, 22)
    );
    assert_eq!(
        fixture.rect(guide_name(DockArea::Top)),
        Rect::new(307, 72, 22, 22)
    );
    assert!(fixture.shown("ghost"));
    assert!(!fixture.shown("preview"));
    assert!(fixture.log.iter().all(|line| !line.starts_with("preview")));

    let guide = fixture.middle(guide_name(DockArea::Right));

    fixture.move_to(guide);

    // The preview is the right two fifths of the center area, under its tabs.
    assert!(fixture.shown("preview"));
    assert_eq!(fixture.rect("preview"), Rect::new(350, 47, 124, 149));
    assert_eq!(
        fixture.log.last().map(String::as_str),
        Some("preview Right")
    );

    // Staying on the guide does not report it again; leaving it hides the preview.
    fixture.move_to(point(guide.x + 2, guide.y));
    assert_eq!(
        fixture
            .log
            .iter()
            .filter(|line| *line == "preview Right")
            .count(),
        1
    );
    fixture.move_to(point(guide.x + 60, guide.y));
    assert!(!fixture.shown("preview"));

    fixture.drop_at(guide);

    assert_eq!(
        fixture.dock().place(OUTPUT),
        Some(PanePlace::Docked(DockArea::Right))
    );
    assert_eq!(fixture.log.last().map(String::as_str), Some("move 3 Right"));

    for part in ["guide:0", "guide:1", "preview", "ghost"] {
        assert!(!fixture.shown(part), "{part}");
    }

    // The bottom area is gone, so the center takes its room; Output is down the right.
    assert_eq!(fixture.rect("pane:2").h, 226);
    assert_eq!(fixture.rect("pane:3"), Rect::new(345, 47, 128, 226));
}

#[test]
fn dropping_on_the_center_guide_or_on_a_strip_tabs_panes_together() {
    let mut fixture = Fixture::new();

    fixture.drag_to_guide(OUTPUT, DockArea::Center);

    assert_eq!(fixture.dock().docked(DockArea::Center), [EDITOR, OUTPUT]);
    assert_eq!(fixture.dock().active(DockArea::Center), Some(OUTPUT));
    assert!(fixture.shown("pane:3") && !fixture.shown("pane:2"));

    // Outline goes onto the empty end of the left... of the center group's strip.
    let from = fixture.tab(OUTLINE);
    let strip = point(AT.0 + 440, AT.1 + 12);

    fixture.start_drag(from);
    fixture.drop_at(strip);

    assert_eq!(
        fixture.dock().docked(DockArea::Center),
        [EDITOR, OUTPUT, OUTLINE]
    );
    assert_eq!(fixture.dock().docked(DockArea::Left), [PROJECT]);
    assert!(fixture.log.contains(&"move 3 Center".to_string()));
    assert!(fixture.log.contains(&"move 1 Center".to_string()));
}

#[test]
fn a_drop_inside_the_layout_away_from_guides_and_strips_changes_nothing() {
    let mut fixture = Fixture::new();
    let from = fixture.tab(OUTPUT);

    fixture.start_drag(from);
    fixture.drop_at(point(AT.0 + 60, AT.1 + 150));

    assert_eq!(
        fixture.dock().place(OUTPUT),
        Some(PanePlace::Docked(DockArea::Bottom))
    );
    assert!(fixture.log.iter().all(|line| !line.starts_with("move")));

    // A press and release without moving is a click, not a drag.
    fixture.click(from);
    assert!(!fixture.shown("ghost"));
}

#[test]
fn dropping_outside_the_layout_floats_the_pane_in_its_own_frame() {
    let mut fixture = Fixture::new();
    let from = fixture.tab(OUTPUT);
    let center = fixture.rect("pane:2");

    fixture.start_drag(from);
    fixture.drop_at(point(500, 150));

    assert_eq!(fixture.dock().place(OUTPUT), Some(PanePlace::Floating));
    // Pressing the tab chose the pane; dropping it outside floated it.
    assert_eq!(fixture.log, ["activate 3", "float 3"]);
    // The frame is where the pane was dropped: outside the layout, which does not clip it.
    assert_eq!(
        fixture.dock().float_rect(OUTPUT),
        Some(Rect::new(460, 120, 190, 110))
    );
    assert!(fixture.shown("frame:3") && fixture.shown("pane:3"));
    assert_eq!(fixture.rect("frame:3"), Rect::new(480, 140, 190, 110));
    assert_eq!(fixture.rect("pane:3"), Rect::new(487, 168, 176, 75));

    let content = fixture.part("pane:3");
    let frame = fixture.part("frame:3");

    for part in [content, frame] {
        assert!(
            fixture
                .engine
                .widgets()
                .get(part)
                .unwrap()
                .behavior()
                .contains(Behavior::OVERLAY)
        );
    }

    // As in the mockup, the area the pane was pulled out of stays, empty.
    assert_eq!(fixture.rect("pane:2"), center);
}

#[test]
fn a_floating_frame_moves_by_its_title_bar_and_docks_on_a_guide() {
    let mut fixture = Fixture::new();

    fixture.dock().float_pane(OUTPUT);
    fixture.frame();

    let frame = fixture.rect("frame:3");
    let title = point(frame.x + 40, frame.y + 10);

    assert_eq!(frame, Rect::new(155, 95, 190, 110));

    // Dragged by its title bar, the frame follows the pointer; no tab follows it too.
    fixture.start_drag(title);
    fixture.move_to(point(title.x + 50, title.y + 80));

    assert_eq!(fixture.rect("frame:3"), Rect::new(205, 175, 190, 110));
    assert!(fixture.shown(guide_name(DockArea::Left)));
    assert!(!fixture.shown("ghost"));

    fixture.button(
        point(title.x + 50, title.y + 80),
        MouseButton::Left,
        false,
        1,
    );

    assert_eq!(fixture.dock().place(OUTPUT), Some(PanePlace::Floating));
    assert!(fixture.log.iter().all(|line| !line.starts_with("move")));

    // Dropped on a guide, the pane is docked again.
    let frame = fixture.rect("frame:3");

    fixture.start_drag(point(frame.x + 40, frame.y + 10));

    let guide = fixture.middle(guide_name(DockArea::Left));

    fixture.drop_at(guide);

    assert_eq!(
        fixture.dock().place(OUTPUT),
        Some(PanePlace::Docked(DockArea::Left))
    );
    assert_eq!(fixture.log.last().map(String::as_str), Some("move 3 Left"));
    assert!(!fixture.shown("frame:3"));

    let content = fixture.part("pane:3");

    assert!(
        !fixture
            .engine
            .widgets()
            .get(content)
            .unwrap()
            .behavior()
            .contains(Behavior::OVERLAY)
    );
}

#[test]
fn double_clicking_a_floating_frame_docks_the_pane_where_it_was() {
    let mut fixture = Fixture::new();

    fixture.dock().float_pane(OUTPUT);
    fixture.frame();

    let frame = fixture.rect("frame:3");
    let title = point(frame.x + 40, frame.y + 10);

    fixture.click(title);
    fixture.button(title, MouseButton::Left, true, 2);
    fixture.button(title, MouseButton::Left, false, 2);

    assert_eq!(
        fixture.dock().place(OUTPUT),
        Some(PanePlace::Docked(DockArea::Bottom))
    );
    assert_eq!(
        fixture.log.last().map(String::as_str),
        Some("move 3 Bottom")
    );
}

#[test]
fn the_close_glyph_closes_a_closable_pane() {
    let mut fixture = Fixture::new();
    let tab = fixture.dock().tab_rect(EDITOR).unwrap();
    let glyph = point(AT.0 + tab.x + tab.w as i32 - 32, AT.1 + tab.y + 10);

    // Released away from the glyph, nothing closes.
    fixture.move_to(glyph);
    fixture.button(glyph, MouseButton::Left, true, 1);
    fixture.drop_at(point(glyph.x, glyph.y + 60));
    assert_eq!(
        fixture.dock().place(EDITOR),
        Some(PanePlace::Docked(DockArea::Center))
    );

    fixture.click(glyph);

    assert_eq!(fixture.dock().place(EDITOR), Some(PanePlace::Closed));
    assert_eq!(fixture.log, ["close 2"]);
    assert!(!fixture.shown("pane:2"));
    assert!(fixture.dock().hidden_panes().is_empty());

    // The application opens it again.
    assert!(fixture.dock().show_pane(EDITOR));
    fixture.frame();
    assert!(fixture.shown("pane:2"));
}

#[test]
fn the_menu_moves_floats_hides_and_shows_panes() {
    let mut fixture = Fixture::new();
    let output = fixture.tab(OUTPUT);

    fixture.click_with(output, MouseButton::Right);

    assert_eq!(
        fixture.menu_rows(),
        [
            ("Dock _Left".to_string(), true),
            ("Dock _Right".to_string(), true),
            ("Dock _Top".to_string(), true),
            ("Dock _Bottom".to_string(), false),
            ("Dock in _Center".to_string(), true),
            ("_Float".to_string(), true),
            ("_Hide".to_string(), true),
            ("Cl_ose".to_string(), false),
        ]
    );

    fixture.choose(6);

    assert_eq!(fixture.dock().place(OUTPUT), Some(PanePlace::Hidden));
    assert_eq!(fixture.dock().hidden_panes(), [OUTPUT]);
    assert_eq!(fixture.log.last().map(String::as_str), Some("hidden 3"));
    assert!(!fixture.shown("pane:3"));

    // Any pane's menu lists the hidden panes after its own rows.
    let project = fixture.tab(PROJECT);

    fixture.click_with(project, MouseButton::Right);

    let rows = fixture.menu_rows();

    assert_eq!(rows.len(), 9);
    assert_eq!(rows[8], ("Show Output".to_string(), true));

    fixture.choose(8);

    assert_eq!(
        fixture.dock().place(OUTPUT),
        Some(PanePlace::Docked(DockArea::Bottom))
    );
    assert_eq!(fixture.log.last().map(String::as_str), Some("restored 3"));

    // Float, then Dock Top, from the menu.
    fixture.click_with(project, MouseButton::Right);
    fixture.choose(5);
    assert_eq!(fixture.dock().place(PROJECT), Some(PanePlace::Floating));
    assert_eq!(fixture.log.last().map(String::as_str), Some("float 0"));

    let editor = fixture.tab(EDITOR);

    fixture.click_with(editor, MouseButton::Right);
    assert!(fixture.menu_rows()[7].1, "main.rs is closable");
    fixture.choose(2);
    assert_eq!(
        fixture.dock().place(EDITOR),
        Some(PanePlace::Docked(DockArea::Top))
    );
    assert_eq!(fixture.log.last().map(String::as_str), Some("move 2 Top"));
}

#[test]
fn ctrl_tab_reaches_every_pane_and_the_keyboard_moves_them() {
    let mut fixture = Fixture::new();
    let project = fixture.tab(PROJECT);

    fixture.dock().float_pane(OUTPUT);
    fixture.click(project);
    assert_eq!(fixture.engine.widgets().focused(), Some(fixture.dock));

    // Left group, center, then the floating pane, and around again.
    for (pane, line) in [
        (OUTLINE, "activate 1"),
        (EDITOR, "activate 2"),
        (OUTPUT, "activate 3"),
        (PROJECT, "activate 0"),
    ] {
        fixture.key(Key::Tab, Modifiers::CTRL);
        assert_eq!(fixture.log.last().map(String::as_str), Some(line));

        if pane != OUTPUT {
            let area = match fixture.dock().place(pane) {
                Some(PanePlace::Docked(area)) => area,
                other => panic!("{other:?}"),
            };

            assert_eq!(fixture.dock().active(area), Some(pane));
        }
    }

    fixture.key(Key::Tab, Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(fixture.log.last().map(String::as_str), Some("activate 3"));

    // The floating pane is docked from the keyboard, then moved again.
    fixture.key(Key::Right, Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(
        fixture.dock().place(OUTPUT),
        Some(PanePlace::Docked(DockArea::Right))
    );
    assert_eq!(fixture.log.last().map(String::as_str), Some("move 3 Right"));

    fixture.key(Key::Home, Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(fixture.dock().docked(DockArea::Center), [EDITOR, OUTPUT]);

    // Left and Right step through the tabs of the group.
    fixture.key(Key::Left, Modifiers::empty());
    assert_eq!(fixture.dock().active(DockArea::Center), Some(EDITOR));
    fixture.key(Key::Left, Modifiers::empty());
    assert_eq!(fixture.dock().active(DockArea::Center), Some(EDITOR));
    fixture.key(Key::Right, Modifiers::empty());
    assert_eq!(fixture.dock().active(DockArea::Center), Some(OUTPUT));

    fixture.key(Key::Up, Modifiers::CTRL | Modifiers::SHIFT);
    fixture.key(Key::Down, Modifiers::CTRL | Modifiers::SHIFT);
    fixture.key(Key::Left, Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(
        fixture.dock().docked(DockArea::Left),
        [PROJECT, OUTLINE, OUTPUT]
    );
    assert!(fixture.log.contains(&"move 3 Top".to_string()));
    assert!(fixture.log.contains(&"move 3 Bottom".to_string()));
}

#[test]
fn return_moves_the_focus_into_the_pane_and_hiding_the_pane_takes_it_back() {
    let mut fixture = Fixture::new();
    let content = fixture.dock().content(OUTLINE).unwrap();
    let mut button = Button::new("Sort").at(8, 8).size(60, 24);

    button.set_behavior(Behavior::FOCUSABLE);

    let button = fixture.engine.add_child_widget(content, button);
    let outline = fixture.tab(OUTLINE);

    fixture.click(outline);
    fixture.key(Key::Return, Modifiers::empty());
    assert_eq!(fixture.engine.widgets().focused(), Some(button));

    // Ctrl+Tab works from inside a pane; the pane it leaves is hidden, so the layout takes the
    // focus.
    fixture.key(Key::Tab, Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(fixture.dock().active(DockArea::Left), Some(PROJECT));
    assert_eq!(fixture.engine.widgets().focused(), Some(fixture.dock));
}

#[test]
fn dragging_a_divider_resizes_the_side_area() {
    let mut fixture = Fixture::new();
    // The gap between the left area and the center is 6 pixels from x = 136.
    let divider = point(AT.0 + 138, AT.1 + 100);

    fixture.move_to(divider);
    fixture.button(divider, MouseButton::Left, true, 1);
    fixture.drop_at(point(divider.x + 30, divider.y));

    assert_eq!(fixture.dock().get_area_size(DockArea::Left), Some(160));
    assert_eq!(fixture.rect("pane:0").w, 158);
    assert_eq!(fixture.rect("pane:2").x, 193);

    // The bottom area grows upward.
    let divider = point(AT.0 + 300, AT.1 + 178);

    fixture.move_to(divider);
    fixture.button(divider, MouseButton::Left, true, 1);
    fixture.drop_at(point(divider.x, divider.y - 20));

    assert_eq!(fixture.dock().get_area_size(DockArea::Bottom), Some(92));
    assert!(fixture.log.is_empty());
}

#[test]
fn the_engine_restores_the_layout_at_the_next_launch() {
    let mut fixture = Fixture::new();

    fixture.drag_to_guide(OUTPUT, DockArea::Right);
    fixture.drag_to_guide(OUTLINE, DockArea::Center);
    fixture.dock().hide_pane(PROJECT);
    fixture.dock().set_area_size(DockArea::Right, 150);

    let saved = fixture.engine.capture_state();

    // The next launch: the same layout built again, then the saved state applied.
    let mut next = Fixture::new();

    assert_eq!(next.engine.apply_state(&saved), 1);
    next.frame();

    let dock = next.dock();

    assert_eq!(dock.place(OUTPUT), Some(PanePlace::Docked(DockArea::Right)));
    assert_eq!(dock.docked(DockArea::Center), [EDITOR, OUTLINE]);
    assert_eq!(dock.active(DockArea::Center), Some(OUTLINE));
    assert_eq!(dock.place(PROJECT), Some(PanePlace::Hidden));
    assert_eq!(dock.get_area_size(DockArea::Right), Some(150));
    assert!(next.log.is_empty());
    assert!(next.shown("pane:1") && !next.shown("pane:2") && !next.shown("pane:0"));
}

#[test]
fn the_menu_key_opens_the_menu_of_the_pane_the_keyboard_is_on() {
    let mut fixture = Fixture::new();
    let project = fixture.tab(PROJECT);

    fixture.click(project);
    // Left group, center, bottom: Output.
    fixture.key(Key::Tab, Modifiers::CTRL);
    fixture.key(Key::Tab, Modifiers::CTRL);
    fixture.key(Key::Tab, Modifiers::CTRL);
    fixture.key(Key::Menu, Modifiers::empty());

    let rows = fixture.menu_rows();

    assert_eq!(rows.len(), 8);
    assert_eq!(rows[3], ("Dock _Bottom".to_string(), false));

    // The menu takes the keys: its mnemonic floats the pane without a mouse.
    fixture.key(Key::Char('f'), Modifiers::empty());

    assert_eq!(fixture.dock().place(OUTPUT), Some(PanePlace::Floating));
    assert_eq!(fixture.log.last().map(String::as_str), Some("float 3"));
}
