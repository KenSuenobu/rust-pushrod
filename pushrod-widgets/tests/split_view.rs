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

//! Tests for the split view: dragging dividers live and in outline mode, collapsing and
//! restoring panes, sharing space on a resize, positions, and its parts.

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::composite::TypedParts;
use pushrod::drawing_mode::DrawingMode;
use pushrod::engine::Engine;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::split_view::sizing::Pane;
use pushrod_widgets::split_view::{
    DIVIDER_COLOR, DIVIDER_THICKNESS, DragOutline, SplitDirection, SplitDivider, SplitView,
};
use pushrod_widgets::text::Text;

/// A window with one split view at (10, 10), 442 by 142 (440 by 140 inside its border).
struct Harness {
    engine: Engine<Vec<WidgetId>>,
    backend: HeadlessBackend,
    changes: Vec<WidgetId>,
    split: WidgetId,
}

impl Harness {
    fn new(split: SplitView) -> Self {
        let mut engine: Engine<Vec<WidgetId>> = Engine::new(size(640, 400), 30);
        let split = engine.add_widget(split.at(10, 10).size(442, 142));

        engine.on_value_change(split, move |changes, _ui| changes.push(split));

        let mut harness = Self {
            engine,
            backend: HeadlessBackend::new(size(640, 400)),
            changes: Vec::new(),
            split,
        };

        harness.frame();
        harness
    }

    /// The list-and-detail split from the mockup: a collapsible list at 140 and a detail pane.
    fn mail() -> Self {
        Self::new(
            SplitView::new(SplitDirection::Horizontal)
                .pane(Pane::new(140).min(80).collapsible())
                .pane(Pane::new(100).min(120)),
        )
    }

    fn frame(&mut self) {
        for _ in 0..2 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.run_idle(&mut self.changes);
        }
    }

    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.changes);
        self.frame();
    }

    fn view(&mut self) -> &SplitView {
        let id = self.split;

        self.engine.widgets().get_as::<SplitView>(id).unwrap()
    }

    fn view_mut(&mut self) -> &mut SplitView {
        let id = self.split;

        self.engine.widgets().get_as_mut::<SplitView>(id).unwrap()
    }

    fn bounds(&mut self, id: WidgetId) -> Rect {
        let origin = self.engine.widgets().absolute_origin(id);
        let area = self.engine.widgets().get(id).unwrap().get_size();

        Rect::new(origin.x, origin.y, area.w, area.h)
    }

    fn divider_center(&mut self, index: usize) -> (i32, i32) {
        let divider = self.view().dividers()[index];
        let b = self.bounds(divider);

        (b.x + b.w as i32 / 2, b.y + b.h as i32 / 2)
    }

    fn press(&mut self, x: i32, y: i32, clicks: u8) {
        self.send(InputEvent::MouseMove {
            position: point(x, y),
        });
        self.send(InputEvent::MouseDown {
            position: point(x, y),
            button: MouseButton::Left,
            clicks,
        });
    }

    fn move_to(&mut self, x: i32, y: i32) {
        self.send(InputEvent::MouseMove {
            position: point(x, y),
        });
    }

    fn release(&mut self, x: i32, y: i32, clicks: u8) {
        self.send(InputEvent::MouseUp {
            position: point(x, y),
            button: MouseButton::Left,
            clicks,
        });
    }

    /// Drags divider `index` by `dx` along x and `dy` along y.
    fn drag(&mut self, index: usize, dx: i32, dy: i32) {
        let (x, y) = self.divider_center(index);

        self.press(x, y, 1);
        self.move_to(x + dx / 2, y + dy / 2);
        self.move_to(x + dx, y + dy);
        self.release(x + dx, y + dy, 1);
    }

    fn double_click(&mut self, index: usize) {
        let (x, y) = self.divider_center(index);

        self.press(x, y, 1);
        self.release(x, y, 1);
        self.press(x, y, 2);
        self.release(x, y, 2);
    }

    fn outline_hidden(&mut self) -> bool {
        let id = self.split;
        let outline = self.engine.widgets().part(id, "outline").unwrap();

        self.engine.widgets().get(outline).unwrap().is_hidden()
    }
}

#[test]
fn the_panes_fill_the_split_view_with_dividers_between_them() {
    let mut h = Harness::mail();
    let split = h.split;
    let parts = h.view().typed_parts();

    assert_eq!(parts.panes.len(), 2);
    assert_eq!(parts.dividers.len(), 1);
    assert_eq!(h.view().sizes(), [140, 440 - 140 - DIVIDER_THICKNESS]);
    assert_eq!(h.view().positions(), [140]);
    assert_eq!(h.bounds(parts.panes[0]), Rect::new(11, 11, 140, 140));
    assert_eq!(h.bounds(parts.dividers[0]), Rect::new(151, 11, 6, 140));
    assert_eq!(h.bounds(parts.panes[1]), Rect::new(157, 11, 294, 140));

    let cache = h.engine.widgets();

    assert!(cache.get_as::<Panel>(parts.panes[0]).is_some());
    assert!(cache.get_as::<SplitDivider>(parts.dividers[0]).is_some());
    assert_eq!(cache.part(split, "pane:1"), Some(parts.panes[1]));
    assert_eq!(cache.part(split, "divider:0"), Some(parts.dividers[0]));
    assert!(
        cache
            .get_as::<DragOutline>(cache.part(split, "outline").unwrap())
            .is_some()
    );
}

#[test]
fn dragging_a_divider_resizes_its_neighbors_live() {
    let mut h = Harness::mail();

    h.drag(0, 80, 0);

    assert_eq!(h.view().positions(), [220]);
    assert_eq!(h.view().sizes(), [220, 214]);
    assert!(!h.changes.is_empty(), "ValueChanged while dragging");
    assert!(h.changes.iter().all(|id| *id == h.split));
    assert!(h.outline_hidden(), "live mode shows no outline");
}

#[test]
fn dragging_stops_at_the_panes_limits() {
    let mut h = Harness::mail();

    h.drag(0, -500, 0);
    assert_eq!(h.view().sizes()[0], 80, "the list's minimum");

    h.drag(0, 500, 0);
    assert_eq!(h.view().sizes()[1], 120, "the detail pane's minimum");
}

#[test]
fn a_press_that_does_not_move_changes_nothing() {
    let mut h = Harness::mail();
    let (x, y) = h.divider_center(0);

    h.press(x, y, 1);
    h.release(x, y, 1);

    assert_eq!(h.view().positions(), [140]);
    assert!(h.changes.is_empty());
}

#[test]
fn outline_mode_moves_a_line_and_resizes_once_on_release() {
    let mut h = Harness::new(
        SplitView::new(SplitDirection::Horizontal)
            .pane(Pane::new(140))
            .pane(Pane::new(100))
            .outline_mode(),
    );
    let (x, y) = h.divider_center(0);

    assert!(h.view().is_outline_mode());
    h.press(x, y, 1);
    h.move_to(x + 80, y);

    let split = h.split;
    let outline = h.engine.widgets().part(split, "outline").unwrap();

    assert!(!h.outline_hidden());
    assert_eq!(
        h.view().positions(),
        [140],
        "the panes wait for the release"
    );
    assert!(h.changes.is_empty());
    assert_eq!(h.bounds(outline), Rect::new(11 + 220 + 1, 11, 4, 140));

    h.release(x + 80, y, 1);

    assert!(h.outline_hidden());
    assert_eq!(h.view().positions(), [220]);
    assert_eq!(h.changes, [split]);
}

#[test]
fn outline_mode_can_be_switched_at_run_time() {
    let mut h = Harness::mail();

    h.view_mut().set_outline_mode(true);
    assert!(h.view().is_outline_mode());

    let (x, y) = h.divider_center(0);

    h.press(x, y, 1);
    h.move_to(x + 30, y);
    assert_eq!(h.view().positions(), [140]);
    h.release(x + 30, y, 1);
    assert_eq!(h.view().positions(), [170]);

    h.view_mut().set_outline_mode(false);
    h.drag(0, 10, 0);
    assert_eq!(h.view().positions(), [180]);
}

#[test]
fn double_clicking_collapses_the_smaller_pane_and_restores_it() {
    let mut h = Harness::mail();
    let list = h.view().panes()[0];

    h.double_click(0);

    assert!(h.view().is_collapsed(0));
    assert_eq!(h.view().sizes(), [0, 434]);
    assert!(h.engine.widgets().get(list).unwrap().is_hidden());
    assert_eq!(h.changes, [h.split]);

    h.double_click(0);

    assert!(!h.view().is_collapsed(0));
    assert_eq!(h.view().sizes(), [140, 294]);
    assert!(!h.engine.widgets().get(list).unwrap().is_hidden());
    assert_eq!(h.changes.len(), 2);
}

#[test]
fn a_pane_that_is_not_collapsible_stays() {
    let mut h = Harness::new(
        SplitView::new(SplitDirection::Horizontal)
            .pane(Pane::new(140))
            .pane(Pane::new(100)),
    );

    h.double_click(0);

    assert!(!h.view().is_collapsed(0));
    assert_eq!(h.view().positions(), [140]);
    assert!(h.changes.is_empty());
}

#[test]
fn resizing_shares_the_space_by_stretch_factor() {
    let mut h = Harness::new(
        SplitView::new(SplitDirection::Horizontal)
            .pane(Pane::new(100).stretch(1))
            .pane(Pane::new(100))
            .pane(Pane::new(100).stretch(3)),
    );

    // 440 inside, two dividers: 428 for the panes, so 128 more than asked, shared 1:3.
    assert_eq!(h.view().sizes(), [132, 100, 196]);

    h.view_mut().set_size(size(442 + 40, 142));
    h.frame();

    assert_eq!(h.view().sizes(), [142, 100, 226]);
    assert!(h.changes.is_empty(), "resizing is not a user change");
}

#[test]
fn by_default_the_last_pane_takes_the_extra_space() {
    let mut h = Harness::mail();

    h.view_mut().set_size(size(542, 142));
    h.frame();

    assert_eq!(h.view().sizes(), [140, 394]);

    let detail = h.view().panes()[1];

    assert_eq!(h.bounds(detail).w, 394);
}

#[test]
fn positions_can_be_set_saved_and_restored() {
    let mut h = Harness::new(
        SplitView::new(SplitDirection::Horizontal)
            .pane(Pane::new(100))
            .pane(Pane::new(100))
            .pane(Pane::new(100)),
    );

    assert!(h.view_mut().set_position(0, 60));
    assert!(h.view_mut().set_position(1, 200));
    h.frame();

    let saved = h.view().positions();

    assert_eq!(saved, [60, 200]);
    assert!(h.changes.is_empty(), "setting a position emits nothing");
    assert!(!h.view_mut().set_position(0, 60), "already there");
    assert!(!h.view_mut().set_position(5, 10), "no such divider");

    h.view_mut().set_position(0, 150);
    h.view_mut().set_position(1, 300);
    h.frame();
    assert_eq!(h.view().positions(), [150, 300]);

    for (divider, position) in saved.iter().enumerate() {
        h.view_mut().set_position(divider, *position);
    }

    h.frame();
    assert_eq!(h.view().positions(), saved);

    let second = h.view().panes()[1];

    assert_eq!(h.bounds(second), Rect::new(11 + 66, 11, 134, 140));
}

#[test]
fn toggle_collapse_works_without_a_double_click() {
    let mut h = Harness::mail();

    assert!(h.view_mut().toggle_collapse(0));
    h.frame();
    assert!(h.view().is_collapsed(0));
    assert!(h.changes.is_empty());
    assert!(!h.view().is_collapsed(9));
}

#[test]
fn a_vertical_split_stacks_the_panes_and_drags_up_and_down() {
    let mut h = Harness::new(
        SplitView::new(SplitDirection::Vertical)
            .pane(Pane::new(60))
            .pane(Pane::new(60)),
    );
    let parts = h.view().typed_parts();

    assert_eq!(h.view().direction(), SplitDirection::Vertical);
    assert_eq!(h.bounds(parts.panes[0]), Rect::new(11, 11, 440, 60));
    assert_eq!(h.bounds(parts.dividers[0]), Rect::new(11, 71, 440, 6));
    assert_eq!(h.view().sizes(), [60, 140 - 60 - 6]);

    h.drag(0, 0, -20);

    assert_eq!(h.view().positions(), [40]);
}

#[test]
fn three_panes_have_two_dividers_and_each_moves_its_own_neighbors() {
    let mut h = Harness::new(
        SplitView::new(SplitDirection::Horizontal)
            .pane(Pane::new(100))
            .pane(Pane::new(100))
            .pane(Pane::new(100)),
    );

    assert_eq!(h.view().dividers().len(), 2);

    h.drag(1, -40, 0);

    assert_eq!(h.view().sizes(), [100, 60, 268]);
}

#[test]
fn widgets_added_to_a_pane_are_its_children() {
    let mut h = Harness::mail();
    let detail = h.view().panes()[1];
    let subject = h.engine.add_child_widget(
        detail,
        Text::new("Subject: Weekly report").at(10, 6).size(260, 20),
    );

    h.frame();

    assert_eq!(
        h.engine.widgets().get(subject).unwrap().get_parent(),
        detail
    );
    assert_eq!(h.bounds(subject).x, 157 + 10);

    h.drag(0, 80, 0);

    assert_eq!(
        h.bounds(subject).x,
        157 + 80 + 10,
        "the text moves with its pane"
    );
}

#[test]
fn a_divider_draws_a_gray_bar_with_three_grip_dots() {
    let divider = {
        let mut d = SplitDivider::new(SplitDirection::Horizontal);

        d.set_size(size(6, 140));
        d
    };
    let mut p = RecordingPainter::default();

    divider.paint(&mut p);

    assert_eq!(p.calls[0], PaintCall::Fill(DIVIDER_COLOR));

    let dots: Vec<Rect> = p
        .calls
        .iter()
        .filter_map(|c| match c {
            PaintCall::FillRect(r, _) => Some(*r),
            _ => None,
        })
        .collect();

    assert_eq!(
        dots,
        [
            Rect::new(2, 64, 2, 2),
            Rect::new(2, 70, 2, 2),
            Rect::new(2, 76, 2, 2)
        ]
    );
}

#[test]
fn the_split_view_draws_a_one_pixel_black_border() {
    let split = SplitView::new(SplitDirection::Horizontal).size(100, 50);
    let mut p = RecordingPainter::default();

    split.paint(&mut p);

    assert_eq!(p.calls[0], PaintCall::Fill(Color::WHITE));
    assert!(
        p.calls
            .contains(&PaintCall::Rect(Rect::new(0, 0, 100, 50), Color::BLACK))
    );
}

#[test]
fn clicks_inside_a_pane_are_not_drags() {
    let mut h = Harness::mail();

    h.press(60, 60, 1);
    h.move_to(120, 60);
    h.release(120, 60, 1);

    assert_eq!(h.view().positions(), [140]);
    assert!(h.changes.is_empty());
}

#[test]
fn the_split_view_follows_the_engine_drawing_mode() {
    let mut h = Harness::mail();
    let (x, y) = h.divider_center(0);

    h.engine.set_drawing_mode(DrawingMode::Outline);
    assert!(!h.view().is_outline_mode(), "no outline mode of its own");

    h.press(x, y, 1);
    h.move_to(x + 40, y);
    assert!(!h.outline_hidden());
    assert_eq!(h.view().positions(), [140]);
    assert!(h.changes.is_empty());
    h.release(x + 40, y, 1);
    assert_eq!(h.view().positions(), [180]);
    assert_eq!(h.changes, [h.split]);
}

#[test]
fn a_divider_drag_finishes_in_the_mode_it_started_in() {
    let mut h = Harness::mail();
    let (x, y) = h.divider_center(0);

    h.press(x, y, 1);
    h.move_to(x + 20, y);
    assert_eq!(h.view().positions(), [160]);

    // Switching mid-drag changes nothing until the next drag.
    h.engine.set_drawing_mode(DrawingMode::Outline);
    h.move_to(x + 40, y);
    assert_eq!(h.view().positions(), [180]);
    assert!(h.outline_hidden());
    h.release(x + 40, y, 1);

    h.drag(0, 10, 0);
    assert_eq!(h.view().positions(), [190]);
}

#[test]
fn a_split_view_in_live_mode_of_its_own_ignores_the_engine() {
    let mut h = Harness::mail();

    h.engine.set_drawing_mode(DrawingMode::Outline);
    h.view_mut().set_drawing_mode(Some(DrawingMode::Live));

    let (x, y) = h.divider_center(0);

    h.press(x, y, 1);
    h.move_to(x + 20, y);
    assert_eq!(h.view().positions(), [160], "the panes follow at once");
    h.release(x + 20, y, 1);
}
