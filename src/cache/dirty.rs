// Dirty rectangles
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

//! Dirty-rectangle redraw: working out which part of the window a frame changes.
//!
//! [`WidgetCache::draw_loop`] remembers where it copied each cached texture on the last frame.
//! On the next frame it compares: a texture that was repainted, moved, resized, shown or hidden
//! changes the window where it was and where it is now.  The union of those rectangles is the
//! *dirty area*.  When the backend keeps the last frame (see
//! [`Backend::begin_partial_frame`](crate::backend::Backend::begin_partial_frame)), only the
//! dirty area is cleared, clipped to on the GPU, and filled again by copying the textures that
//! intersect it, in drawing order.  The rest of the window keeps the last frame's pixels.
//!
//! Anything that cannot be bounded that way draws the whole frame: a full redraw request (the
//! window exposed or resized, a layout change), a change in stacking order, a modal backdrop
//! (its blur reads the whole frame), the design overlay, or the drag outline.

use super::WidgetCache;
use super::modal::DrawLayer;
use crate::geometry::Rect;
use crate::widget::WidgetId;
use std::collections::{HashMap, HashSet};

/// One cached texture copied into the frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Blit {
    /// The host `Widget` whose texture is copied.
    pub(super) id: WidgetId,
    /// Where the `Widget` sits in its layer's drawing order, so the design overlay can be drawn
    /// between the right two copies.
    pub(super) slot: usize,
    /// The part of the texture copied, relative to the `Widget`'s upper left-hand corner.
    pub(super) source: Rect,
    /// Where it is drawn, in window coordinates.
    pub(super) dest: Rect,
}

/// How much of the window a frame changes, compared with the last frame drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Damage {
    /// The whole window must be drawn again.
    Full,
    /// Only this area changed.
    Area(Rect),
    /// No copied texture changed, so the window looks the same.
    None,
}

/// Returns the smallest rectangle that holds both rectangles.
///
/// # Arguments
///
/// * `a` - The first rectangle.
/// * `b` - The second rectangle.
///
/// # Returns
///
/// The bounding rectangle.
fn bounding(a: Rect, b: Rect) -> Rect {
    let left = i64::from(a.x).min(i64::from(b.x));
    let top = i64::from(a.y).min(i64::from(b.y));
    let right = (i64::from(a.x) + i64::from(a.w)).max(i64::from(b.x) + i64::from(b.w));
    let bottom = (i64::from(a.y) + i64::from(a.h)).max(i64::from(b.y) + i64::from(b.h));

    Rect::new(
        left as i32,
        top as i32,
        (right - left).min(i64::from(u32::MAX)) as u32,
        (bottom - top).min(i64::from(u32::MAX)) as u32,
    )
}

/// Adds a rectangle to a running union.
///
/// # Arguments
///
/// * `area` - The union so far, or `None` while it is empty.
/// * `rect` - The rectangle to add; an empty one adds nothing.
fn add(area: &mut Option<Rect>, rect: Rect) {
    if rect.w == 0 || rect.h == 0 {
        return;
    }

    *area = Some(match *area {
        Some(current) => bounding(current, rect),
        None => rect,
    });
}

/// Compares two frames' copies and returns the part of the window that differs.
///
/// A texture that was repainted changes the window where it was and where it is now, and so does
/// one that moved, was resized, or showed another part of itself.  A texture copied on only one
/// of the frames changes the window where it was copied.  Textures copied on both frames must
/// keep their order: a change in stacking order can uncover anything, so it damages the whole
/// window.
///
/// # Arguments
///
/// * `previous` - The last frame's copies, in drawing order.
/// * `next` - This frame's copies, in drawing order.
/// * `painted` - The `Widget`s whose textures were repainted since the last frame.
///
/// # Returns
///
/// [`Damage::Full`] for a change in stacking order, [`Damage::Area`] with the union of the
/// changed rectangles, or [`Damage::None`] when nothing differs.
pub(super) fn damage(previous: &[Blit], next: &[Blit], painted: &HashSet<WidgetId>) -> Damage {
    let before: HashMap<WidgetId, &Blit> = previous.iter().map(|b| (b.id, b)).collect();
    let after: HashMap<WidgetId, &Blit> = next.iter().map(|b| (b.id, b)).collect();
    let kept_before = previous.iter().filter(|b| after.contains_key(&b.id));
    let kept_after = next.iter().filter(|b| before.contains_key(&b.id));

    if !kept_before.map(|b| b.id).eq(kept_after.map(|b| b.id)) {
        return Damage::Full;
    }

    let mut area = None;

    for blit in next {
        match before.get(&blit.id) {
            Some(old)
                if painted.contains(&blit.id)
                    || old.dest != blit.dest
                    || old.source != blit.source =>
            {
                add(&mut area, old.dest);
                add(&mut area, blit.dest);
            }
            Some(_) => {}
            None => add(&mut area, blit.dest),
        }
    }

    for blit in previous {
        if !after.contains_key(&blit.id) {
            add(&mut area, blit.dest);
        }
    }

    area.map_or(Damage::None, Damage::Area)
}

impl WidgetCache {
    /// Lists the textures one layer copies into the frame, in drawing order: each host's visible
    /// part, cropped to its ancestors' bounds.  A `Widget` painted into an ancestor's texture is
    /// copied with it, so it has no entry of its own.
    ///
    /// # Arguments
    ///
    /// * `ids` - The layer's `Widget`s in drawing order.
    ///
    /// # Returns
    ///
    /// The layer's copies.
    pub(super) fn layer_blits(&self, ids: &[WidgetId]) -> Vec<Blit> {
        ids.iter()
            .enumerate()
            .filter(|&(_, &id)| self.layers.plan.is_host(id))
            .filter_map(|(slot, &id)| {
                let dest = self.visible_rect(id)?;
                let origin = self.absolute_origin(id);
                let source = Rect::new(dest.x - origin.x, dest.y - origin.y, dest.w, dest.h);

                Some(Blit {
                    id,
                    slot,
                    source,
                    dest,
                })
            })
            .collect()
    }

    /// Returns whether a frame draws something besides the cached textures that cannot be
    /// bounded by a rectangle: a modal backdrop, whose blur reads the whole frame; the design
    /// overlay; or the drag outline.  Such a frame, and the one after it, is drawn whole.
    ///
    /// # Arguments
    ///
    /// * `layers` - The frame's drawing layers.
    ///
    /// # Returns
    ///
    /// `true` if the frame must be drawn whole.
    pub(super) fn draws_overlays(&self, layers: &[DrawLayer]) -> bool {
        // The devtools highlight and repaint flashes are overlays too, in the builds that have the agent.
        #[cfg(all(feature = "devtools", debug_assertions))]
        if self.devtools_highlight().is_some() || self.devtools_flashing() {
            return true;
        }

        layers.iter().any(|layer| layer.modal.is_some())
            || self.design_mode().is_some()
            || self.drag_outline().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a copy of a whole `Widget` at `dest`.
    fn blit(id: WidgetId, dest: Rect) -> Blit {
        Blit {
            id,
            slot: id as usize,
            source: Rect::new(0, 0, dest.w, dest.h),
            dest,
        }
    }

    #[test]
    fn nothing_changed_is_no_damage() {
        let frame = vec![
            blit(0, Rect::new(0, 0, 100, 100)),
            blit(1, Rect::new(10, 10, 20, 20)),
        ];

        assert_eq!(damage(&frame, &frame, &HashSet::new()), Damage::None);
    }

    #[test]
    fn a_repainted_texture_damages_only_its_rectangle() {
        let frame = vec![
            blit(0, Rect::new(0, 0, 100, 100)),
            blit(1, Rect::new(10, 10, 20, 20)),
        ];
        let painted = HashSet::from([1]);

        assert_eq!(
            damage(&frame, &frame, &painted),
            Damage::Area(Rect::new(10, 10, 20, 20))
        );
    }

    #[test]
    fn a_moved_texture_damages_where_it_was_and_where_it_is() {
        let before = vec![
            blit(0, Rect::new(0, 0, 100, 100)),
            blit(1, Rect::new(10, 10, 20, 20)),
        ];
        let after = vec![
            blit(0, Rect::new(0, 0, 100, 100)),
            blit(1, Rect::new(50, 10, 20, 20)),
        ];

        assert_eq!(
            damage(&before, &after, &HashSet::new()),
            Damage::Area(Rect::new(10, 10, 60, 20))
        );
    }

    #[test]
    fn shown_and_hidden_textures_damage_their_rectangles() {
        let before = vec![
            blit(0, Rect::new(0, 0, 100, 100)),
            blit(1, Rect::new(10, 10, 20, 20)),
        ];
        let after = vec![
            blit(0, Rect::new(0, 0, 100, 100)),
            blit(2, Rect::new(10, 60, 20, 20)),
        ];

        assert_eq!(
            damage(&before, &after, &HashSet::new()),
            Damage::Area(Rect::new(10, 10, 20, 70))
        );
    }

    #[test]
    fn a_change_in_stacking_order_damages_everything() {
        let before = vec![
            blit(1, Rect::new(0, 0, 10, 10)),
            blit(2, Rect::new(5, 5, 10, 10)),
        ];
        let after = vec![
            blit(2, Rect::new(5, 5, 10, 10)),
            blit(1, Rect::new(0, 0, 10, 10)),
        ];

        assert_eq!(damage(&before, &after, &HashSet::new()), Damage::Full);
    }

    #[test]
    fn a_scrolled_texture_damages_its_rectangle() {
        let before = vec![blit(1, Rect::new(0, 0, 10, 10))];
        let mut after = before.clone();

        after[0].source.y = 4;

        assert_eq!(
            damage(&before, &after, &HashSet::new()),
            Damage::Area(Rect::new(0, 0, 10, 10))
        );
    }

    #[test]
    fn the_bounding_rectangle_holds_both() {
        assert_eq!(
            bounding(Rect::new(-5, 0, 10, 10), Rect::new(20, 30, 5, 5)),
            Rect::new(-5, 0, 30, 35)
        );
    }
}
