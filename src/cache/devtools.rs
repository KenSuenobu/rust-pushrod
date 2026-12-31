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
//! whose outline is drawn over the frame, and the count of repainted textures.  Compiled only
//! with the `devtools` feature, in builds with debug assertions.

use super::WidgetCache;
use crate::backend::Backend;
use crate::color::Color;
use crate::geometry::{Point, Rect, make_rect};
use crate::widget::WidgetId;

/// The thickness of the highlight outline, in pixels.
const OUTLINE: u32 = 2;

/// The color of the highlight outline: a magenta no standard skin uses.
const OUTLINE_COLOR: Color = Color::RGB(255, 0, 170);

/// The devtools state of one widget tree.
#[derive(Debug, Default)]
pub(super) struct DevtoolsState {
    /// The `Widget` whose outline is drawn, if any.
    highlight: Option<WidgetId>,
    /// How many textures have been repainted since the tree was made.
    repaints: u64,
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

#[cfg(test)]
mod tests {
    use super::*;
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
