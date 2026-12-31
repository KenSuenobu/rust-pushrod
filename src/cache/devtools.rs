// Devtools Support in the Widget Cache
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

//! What the [devtools agent](crate::devtools) keeps in the widget tree: the highlighted `Widget`,
//! whose outline is drawn over the frame, the count of repainted textures, which `Widget`s each
//! frame painted, and the repaint overlay: a dithered outline that flashes on every `Widget`
//! that asked to be repainted.  Compiled only with the `devtools` feature, in builds with debug
//! assertions.

use super::WidgetCache;
use super::layers::Plan;
use crate::backend::Backend;
use crate::color::Color;
use crate::geometry::{Point, Rect, make_rect};
use crate::widget::WidgetId;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

/// The thickness of the highlight outline, in pixels.
const OUTLINE: u32 = 2;

/// The color of the highlight outline: a magenta no standard skin uses.
const OUTLINE_COLOR: Color = Color::RGB(255, 0, 170);

/// How long the repaint overlay outlines a `Widget` after it asked to be repainted.
pub(crate) const FLASH: Duration = Duration::from_millis(250);

/// The color of the repaint overlay: an orange, apart from the highlight's magenta.
const FLASH_COLOR: Color = Color::RGB(255, 112, 0);

/// The side of one square of the repaint overlay's checkerboard, in pixels.
const DITHER: u32 = 2;

/// What was painted between two frames.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct FramePaint {
    /// The `Widget`s painted because they asked to be, by ID.
    pub(crate) invalidated: Vec<WidgetId>,
    /// How many `Widget`s were painted, those that share a texture with one of them included.
    pub(crate) repainted: usize,
}

/// The devtools state of one widget tree.
#[derive(Debug, Default)]
pub(super) struct DevtoolsState {
    /// The `Widget` whose outline is drawn, if any.
    highlight: Option<WidgetId>,
    /// How many textures have been repainted since the tree was made.
    repaints: u64,
    /// The `Widget`s that asked to be painted since the last drawn frame was taken.
    invalidated: BTreeSet<WidgetId>,
    /// The `Widget`s painted since the last drawn frame was taken.
    painted: BTreeSet<WidgetId>,
    /// The `Widget`s that asked to be painted on this pass, still to be flashed.
    fresh: Vec<WidgetId>,
    /// Whether the repaint overlay is on.
    overlay: bool,
    /// The `Widget`s the overlay outlines, each with the time its outline goes.
    flashes: BTreeMap<WidgetId, Instant>,
}

impl WidgetCache {
    /// Returns the `Widget` the devtools agent highlights.
    ///
    /// # Returns
    ///
    /// Its ID, or `None` when no outline is drawn.
    pub(crate) fn devtools_highlight(&self) -> Option<WidgetId> {
        self.devtools.highlight
    }

    /// Draws an outline around a `Widget` on every frame, or stops drawing one.  Changing it asks
    /// for a new frame, composed from the cached textures: no `Widget` is repainted.
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget` to outline, or `None` for no outline.
    pub(crate) fn set_devtools_highlight(&mut self, id: Option<WidgetId>) {
        if self.devtools.highlight != id {
            self.devtools.highlight = id;
            self.needs_full_redraw = true;
        }
    }

    /// Returns how many textures have been repainted since the tree was made: the cost of the
    /// invalidations so far.
    ///
    /// # Returns
    ///
    /// The count.
    pub(crate) fn devtools_repaints(&self) -> u64 {
        self.devtools.repaints
    }

    /// Adds the textures a frame repainted to the count.
    ///
    /// # Arguments
    ///
    /// * `count` - How many textures the frame repainted.
    pub(super) fn count_devtools_repaints(&mut self, count: usize) {
        self.devtools.repaints = self.devtools.repaints.saturating_add(count as u64);
    }

    /// Notes which `Widget`s a pass painted.  Called before their invalidation is cleared.
    ///
    /// # Arguments
    ///
    /// * `plan` - The pass's layers.
    /// * `hosts` - The hosts whose textures were repainted.
    pub(super) fn note_devtools_paint(&mut self, plan: &Plan, hosts: &[bool]) {
        for (id, host) in plan.host_of.iter().enumerate() {
            if !host.is_some_and(|host| hosts.get(host as usize) == Some(&true)) {
                continue;
            }

            let id = id as WidgetId;

            self.devtools.painted.insert(id);

            if self.cache[id as usize].is_invalidated() {
                self.devtools.invalidated.insert(id);
                self.devtools.fresh.push(id);
            }
        }
    }

    /// Returns what was painted since this was last called, and starts counting again.
    ///
    /// # Returns
    ///
    /// The painted `Widget`s.
    pub(crate) fn take_devtools_paint(&mut self) -> FramePaint {
        FramePaint {
            invalidated: std::mem::take(&mut self.devtools.invalidated)
                .into_iter()
                .collect(),
            repainted: std::mem::take(&mut self.devtools.painted).len(),
        }
    }

    /// Turns the repaint overlay on or off.  Turning it off removes its outlines.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to outline the `Widget`s that ask to be repainted.
    pub(crate) fn set_devtools_overlay(&mut self, on: bool) {
        self.devtools.overlay = on;

        if !on && !self.devtools.flashes.is_empty() {
            self.devtools.flashes.clear();
            self.needs_full_redraw = true;
        }
    }

    /// Brings the repaint overlay up to date: drops the outlines whose time is over, and starts
    /// those of the `Widget`s this pass painted.
    ///
    /// # Arguments
    ///
    /// * `now` - The current time.
    ///
    /// # Returns
    ///
    /// `true` if an outline went, so a frame without it must be drawn.
    pub(super) fn update_devtools_flashes(&mut self, now: Instant) -> bool {
        let before = self.devtools.flashes.len();

        self.devtools.flashes.retain(|_, until| *until > now);

        let expired = self.devtools.flashes.len() < before;
        let fresh = std::mem::take(&mut self.devtools.fresh);

        if self.devtools.overlay {
            let until = now + FLASH;

            self.devtools
                .flashes
                .extend(fresh.into_iter().map(|id| (id, until)));
        }

        expired
    }

    /// Returns whether the repaint overlay outlines anything.
    ///
    /// # Returns
    ///
    /// `true` while at least one outline shows.
    pub(super) fn devtools_flashing(&self) -> bool {
        !self.devtools.flashes.is_empty()
    }

    /// Returns how long until the next outline of the repaint overlay goes, so an idle run loop
    /// wakes to draw the frame without it.
    ///
    /// # Arguments
    ///
    /// * `now` - The current time.
    ///
    /// # Returns
    ///
    /// The time left, or `None` when there is no outline.
    pub(crate) fn devtools_flash_wait(&self, now: Instant) -> Option<Duration> {
        self.devtools
            .flashes
            .values()
            .min()
            .map(|until| until.saturating_duration_since(now))
    }

    /// Draws the repaint overlay's outlines.
    ///
    /// # Arguments
    ///
    /// * `backend` - The backend composing the frame.
    pub(super) fn draw_devtools_flashes(&self, backend: &mut dyn Backend) {
        for &id in self.devtools.flashes.keys() {
            let Some(bounds) = self.visible_rect(id) else {
                continue;
            };

            for square in dithered_outline(bounds) {
                backend.fill_frame_rect(square, FLASH_COLOR);
            }
        }
    }

    /// Returns the IDs of the `Widget`s in the tree, without the removed ones.
    ///
    /// # Returns
    ///
    /// The IDs, in the order the `Widget`s were added.
    pub(crate) fn devtools_widget_ids(&self) -> Vec<WidgetId> {
        (0..self.cache.len() as WidgetId)
            .filter(|id| !self.removed.contains(id))
            .collect()
    }

    /// Finds the `Widget` a person points at: the top-most visible one, enabled or not, and the
    /// composite itself for one of its parts.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, in window coordinates.
    ///
    /// # Returns
    ///
    /// The `Widget`'s ID; the root's when no other `Widget` is there.
    pub(crate) fn devtools_widget_at(&self, at: Point) -> WidgetId {
        let mut hit = self.widget_at(at.x, at.y);

        while let Some(owner) = self.owner_of(hit) {
            hit = owner;
        }

        hit
    }

    /// Draws the highlight outline, if a `Widget` is highlighted and still exists, over
    /// everything already in the frame.
    ///
    /// # Arguments
    ///
    /// * `backend` - The backend composing the frame.
    pub(super) fn draw_devtools_highlight(&self, backend: &mut dyn Backend) {
        let Some(widget) = self.devtools.highlight.and_then(|id| self.get(id)) else {
            return;
        };
        let bounds = make_rect(self.absolute_origin(widget.get_id()), widget.get_size());

        for edge in outline_edges(bounds) {
            backend.fill_frame_rect(edge, OUTLINE_COLOR);
        }
    }
}

/// Returns the four edges of an outline, drawn just inside the bounds.
///
/// # Arguments
///
/// * `bounds` - The area to outline, in window coordinates.
///
/// # Returns
///
/// The top, bottom, left, and right edges; an area thinner than the outline gets edges that
/// cover it.
fn outline_edges(bounds: Rect) -> [Rect; 4] {
    let across = OUTLINE.min(bounds.w);
    let down = OUTLINE.min(bounds.h);
    let right = bounds.x + (bounds.w - across) as i32;
    let bottom = bounds.y + (bounds.h - down) as i32;

    [
        Rect::new(bounds.x, bounds.y, bounds.w, down),
        Rect::new(bounds.x, bottom, bounds.w, down),
        Rect::new(bounds.x, bounds.y, across, bounds.h),
        Rect::new(right, bounds.y, across, bounds.h),
    ]
}

/// Returns the squares of a dithered outline: a checkerboard two squares thick along each edge,
/// just inside the bounds.
///
/// # Arguments
///
/// * `bounds` - The area to outline, in window coordinates.
///
/// # Returns
///
/// The squares, cut off where they would leave the bounds.
fn dithered_outline(bounds: Rect) -> Vec<Rect> {
    let columns = bounds.w.div_ceil(DITHER);
    let rows = bounds.h.div_ceil(DITHER);
    let edge = |at: u32, count: u32| at < 2 || at + 2 >= count;
    let mut squares = Vec::new();

    for row in 0..rows {
        // Only the two outer columns at each side are on the outline, except in the outer rows.
        let across: Vec<u32> = if edge(row, rows) || columns <= 4 {
            (0..columns).collect()
        } else {
            vec![0, 1, columns - 2, columns - 1]
        };

        for column in across.into_iter().filter(|column| (column + row) % 2 == 0) {
            let (x, y) = (column * DITHER, row * DITHER);

            squares.push(Rect::new(
                bounds.x + x as i32,
                bounds.y + y as i32,
                DITHER.min(bounds.w - x),
                DITHER.min(bounds.h - y),
            ));
        }
    }

    squares
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::headless::HeadlessBackend;
    use crate::geometry::size;
    use crate::root_widget::RootWidget;

    #[test]
    fn the_outline_stays_inside_the_bounds() {
        let edges = outline_edges(Rect::new(10, 20, 30, 40));

        assert_eq!(edges[0], Rect::new(10, 20, 30, 2));
        assert_eq!(edges[1], Rect::new(10, 58, 30, 2));
        assert_eq!(edges[2], Rect::new(10, 20, 2, 40));
        assert_eq!(edges[3], Rect::new(38, 20, 2, 40));
    }

    #[test]
    fn the_dithered_outline_is_a_checkerboard_inside_the_bounds() {
        let bounds = Rect::new(10, 20, 21, 30);
        let squares = dithered_outline(bounds);

        assert!(squares.contains(&Rect::new(10, 20, 2, 2)));
        assert!(
            !squares.contains(&Rect::new(12, 20, 2, 2)),
            "every other one"
        );
        assert!(squares.contains(&Rect::new(12, 22, 2, 2)));
        assert!(
            squares
                .iter()
                .all(|square| { bounds.intersection(square) == Some(*square) })
        );
        assert!(
            !squares.iter().any(|square| square.contains(19, 35)),
            "the middle stays clear"
        );
        assert!(dithered_outline(Rect::new(0, 0, 0, 0)).is_empty());
    }

    #[test]
    fn a_flash_lasts_its_time_and_only_while_the_overlay_is_on() {
        let mut cache = WidgetCache::new();
        let root = cache.add(Box::new(RootWidget::new(size(20, 20))));
        let start = Instant::now();

        cache.devtools.fresh.push(root);
        cache.update_devtools_flashes(start);
        assert!(!cache.devtools_flashing(), "the overlay is off");

        cache.set_devtools_overlay(true);
        cache.devtools.fresh.push(root);
        assert!(!cache.update_devtools_flashes(start));
        assert_eq!(cache.devtools_flash_wait(start), Some(FLASH));
        assert!(!cache.update_devtools_flashes(start + FLASH / 2));
        assert!(cache.update_devtools_flashes(start + FLASH), "it goes");
        assert_eq!(cache.devtools_flash_wait(start), None);

        cache.devtools.fresh.push(root);
        cache.update_devtools_flashes(start);
        cache.needs_full_redraw = false;
        cache.set_devtools_overlay(false);
        assert!(!cache.devtools_flashing());
        assert!(cache.needs_full_redraw);
    }

    #[test]
    fn a_repainted_widget_flashes_in_the_frame_and_then_goes() {
        let mut backend = HeadlessBackend::new(size(20, 20));
        let mut cache = WidgetCache::new();
        let root = cache.add(Box::new(RootWidget::new(size(20, 20))));

        cache.draw_loop(&mut backend);
        cache.take_devtools_paint();
        cache.set_devtools_overlay(true);
        cache.get_mut(root).unwrap().set_invalidated(true);

        assert!(cache.draw_loop(&mut backend));
        assert_eq!(cache.take_devtools_paint().invalidated, [root]);
        assert!(backend.frame_fills.iter().any(|fill| fill.1 == FLASH_COLOR));

        backend.frame_fills.clear();
        std::thread::sleep(FLASH);

        assert!(cache.draw_loop(&mut backend), "a frame without the outline");
        assert!(backend.frame_fills.is_empty());
        assert_eq!(cache.take_devtools_paint(), FramePaint::default());
        assert!(!cache.draw_loop(&mut backend), "nothing left to do");
    }

    #[test]
    fn a_thin_area_is_covered_not_overdrawn() {
        let edges = outline_edges(Rect::new(0, 0, 1, 1));

        assert!(edges.iter().all(|edge| *edge == Rect::new(0, 0, 1, 1)));
    }

    #[test]
    fn changing_the_highlight_asks_for_a_frame() {
        let mut cache = WidgetCache::new();
        let root = cache.add(Box::new(RootWidget::new(size(20, 20))));

        cache.needs_full_redraw = false;
        cache.set_devtools_highlight(Some(root));

        assert_eq!(cache.devtools_highlight(), Some(root));
        assert!(cache.needs_full_redraw);

        cache.needs_full_redraw = false;
        cache.set_devtools_highlight(Some(root));

        assert!(
            !cache.needs_full_redraw,
            "the same highlight changes nothing"
        );
    }

    #[test]
    fn removed_widgets_are_not_listed() {
        let mut cache = WidgetCache::new();
        let root = cache.add(Box::new(RootWidget::new(size(20, 20))));
        let child = cache.add(Box::new(RootWidget::new(size(5, 5))));

        assert_eq!(cache.devtools_widget_ids(), vec![root, child]);

        cache.removed.insert(child);

        assert_eq!(cache.devtools_widget_ids(), vec![root]);
    }
}
