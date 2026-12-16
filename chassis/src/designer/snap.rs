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

//! # Snapping and alignment
//!
//! How widgets on the [design surface](super::surface) line up without pixel-hunting.
//!
//! | Gesture or command | What it does |
//! |---|---|
//! | Drag a widget, or a palette entry, over the form | Snaps to a neighbor's (or the container's) edge or center within [`SNAP_DISTANCE`] pixels, shown with a dotted guide; otherwise snaps to the grid |
//! | Hold Alt while dragging | No snapping: the widget follows the pointer pixel for pixel |
//! | **Form ▸ Align Left**, **Right**, **Top**, **Bottom** | Lines the selected widgets' edges up with the selection's outermost edge |
//! | **Form ▸ Align Centers** | Lines their centers up on one vertical line: the selection's center |
//! | **Form ▸ Align Middles** | Lines their centers up on one horizontal line: the selection's middle |
//! | **Form ▸ Make Same Width**, **Make Same Height** | Gives them the width (or height) of the widget selected first |
//! | **Form ▸ Distribute Horizontally**, **Vertically** | Spaces three or more evenly between the two outermost, which stay where they are |
//!
//! * **Pushrod snaps a move.**  The surface turns on design mode with the grid
//!   ([`DesignMode::with_grid`](pushrod::design::DesignMode::with_grid)), so a dragged widget
//!   snaps to its neighbors first and to the grid where nothing is near; Pushrod draws the
//!   dotted guides and turns snapping off while Alt is held.
//! * **Chassis snaps a placement.**  A palette entry dragged over the form snaps the same way,
//!   with [`snap_rect`]; the guides go on Pushrod's design overlay
//!   ([`WidgetCache::show_design_guides`]).
//! * **Align and distribute are one undo step.**  [`arrange_edit`] works out each selected
//!   widget's new place with [`arranged`] and makes the moves and resizes one
//!   [`DesignEdit::Group`], which is written back to the resource file like any other change.
//!   Only the widgets a nudge would move take part ([`selection::nudged`]): not the form, not
//!   a widget inside another selected one, and not one a layout places.
//!
//! ```mermaid
//! flowchart LR
//!     drag[Drag a widget] --> pushrod[Pushrod design mode]
//!     palette[Drag a palette entry] --> snaprect[snap_rect]
//!     pushrod --> guides[Dotted guides]
//!     snaprect --> guides
//!     alt[Alt held] -.->|no snapping| pushrod
//!     alt -.->|no snapping| snaprect
//!     menu[Form menu] --> arranged
//!     arranged --> edit[arrange_edit: one DesignEdit group]
//!     edit --> undo[Undo stack]
//!     undo --> file[Resource file]
//! ```

use pushrod::cache::WidgetCache;
use pushrod::design::{DEFAULT_SNAP_DISTANCE, DesignEdit, snap_axis, snap_to_grid};
use pushrod::geometry::{Point, Rect};
use pushrod::input::Modifiers;
use pushrod::widget::WidgetId;

use crate::designer::selection;

/// How close, in pixels, an edge or center must come to a neighbor's before it snaps to it.
pub const SNAP_DISTANCE: u32 = DEFAULT_SNAP_DISTANCE;

/// What the status bar says while a palette entry is dragged and snapping is on.
pub const SNAP_HINT: &str = "Snaps to grid and to neighbors";

/// One way of lining up or spacing the selected widgets, as the **Form** menu offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Arrange {
    /// Lines the left edges up with the leftmost.
    AlignLeft,
    /// Lines the right edges up with the rightmost.
    AlignRight,
    /// Lines the top edges up with the topmost.
    AlignTop,
    /// Lines the bottom edges up with the bottommost.
    AlignBottom,
    /// Lines the centers up on one vertical line: the center of the rectangle around them.
    AlignCenters,
    /// Lines the centers up on one horizontal line: the middle of the rectangle around them.
    AlignMiddles,
    /// Gives every widget the width of the first selected.
    SameWidth,
    /// Gives every widget the height of the first selected.
    SameHeight,
    /// Spaces the widgets evenly from left to right between the two outermost.
    DistributeHorizontally,
    /// Spaces the widgets evenly from top to bottom between the two outermost.
    DistributeVertically,
}

impl Arrange {
    /// Returns the fewest widgets it takes to arrange anything.
    ///
    /// # Returns
    ///
    /// `3` to distribute (with two, there is nothing between them), `2` otherwise.
    pub fn minimum(self) -> usize {
        match self {
            Arrange::DistributeHorizontally | Arrange::DistributeVertically => 3,
            _ => 2,
        }
    }
}

/// Where a moved rectangle snaps, and the guides that show why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapped {
    /// The rectangle, shifted to line up, in window coordinates.
    pub rect: Rect,
    /// The alignment guides, one pixel wide or high, in window coordinates; empty where the
    /// rectangle snapped to the grid, or did not snap.
    pub guides: Vec<Rect>,
}

/// Snaps a moved rectangle to its neighbors' edges and centers, as Pushrod's design mode snaps
/// a move: along each axis, to the nearest neighbor's start, center, or end within `distance`,
/// with a guide from the rectangle to that neighbor; otherwise its corner to the grid.
///
/// # Arguments
///
/// * `moved` - Where the pointer puts the rectangle, in window coordinates.
/// * `origin` - The grid's origin (the container's upper left-hand corner), in window
///   coordinates.
/// * `others` - The neighbors' rectangles (the container's own included), in window coordinates.
/// * `grid` - The grid's spacing; `0` or `1` for no grid.
/// * `distance` - How near a neighbor's edge or center must be; `0` to snap to the grid only.
///
/// # Returns
///
/// The snapped rectangle and its guides.
pub fn snap_rect(moved: Rect, origin: Point, others: &[Rect], grid: u32, distance: u32) -> Snapped {
    let columns: Vec<(i32, u32)> = others.iter().map(|r| (r.x, r.w)).collect();
    let rows: Vec<(i32, u32)> = others.iter().map(|r| (r.y, r.h)).collect();
    let across = snap_axis((moved.x, moved.w), &columns, distance);
    let down = snap_axis((moved.y, moved.h), &rows, distance);
    let to_grid = |value: i32, start: i32| snap_to_grid(value - start, grid) + start - value;
    let rect = Rect::new(
        moved.x + across.map_or_else(|| to_grid(moved.x, origin.x), |snap| snap.delta),
        moved.y + down.map_or_else(|| to_grid(moved.y, origin.y), |snap| snap.delta),
        moved.w,
        moved.h,
    );
    let mut guides = Vec::new();

    // Each guide runs from the rectangle to the neighbor it lines up with.
    if let Some(snap) = across {
        let other = others[snap.other];
        let top = rect.y.min(other.y);
        let bottom = bottom(rect).max(bottom(other));

        guides.push(Rect::new(snap.line, top, 1, (bottom - top) as u32));
    }

    if let Some(snap) = down {
        let other = others[snap.other];
        let left = rect.x.min(other.x);
        let right = right(rect).max(right(other));

        guides.push(Rect::new(left, snap.line, (right - left) as u32, 1));
    }

    Snapped { rect, guides }
}

/// Returns whether snapping is on: Alt is not held.
///
/// # Arguments
///
/// * `modifiers` - The modifier keys held.
///
/// # Returns
///
/// `false` while Alt is held.
pub fn snapping(modifiers: Modifiers) -> bool {
    !modifiers.intersects(Modifiers::ALT)
}

/// Returns the rectangles a new widget in a container may line up with: the container's
/// visible children and the container itself.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `container` - The container.
///
/// # Returns
///
/// The rectangles, in window coordinates; none inside a container with a layout, where the
/// layout places the children.
pub fn neighbors(cache: &WidgetCache, container: WidgetId) -> Vec<Rect> {
    let bounds = |id: WidgetId| {
        cache.visible_rect(id)?;

        let extent = cache.get(id)?.get_size();
        let at = cache.absolute_origin(id);

        Some(Rect::new(at.x, at.y, extent.w, extent.h))
    };

    if cache
        .get(container)
        .is_none_or(|widget| widget.has_layout())
    {
        return Vec::new();
    }

    cache
        .children_of(container)
        .iter()
        .filter_map(|&child| bounds(child))
        .chain(bounds(container))
        .collect()
}

/// Returns a rectangle's right edge: one past its last column.
///
/// # Arguments
///
/// * `rect` - The rectangle.
///
/// # Returns
///
/// `x + w`.
fn right(rect: Rect) -> i32 {
    rect.x + rect.w as i32
}

/// Returns a rectangle's bottom edge: one past its last row.
///
/// # Arguments
///
/// * `rect` - The rectangle.
///
/// # Returns
///
/// `y + h`.
fn bottom(rect: Rect) -> i32 {
    rect.y + rect.h as i32
}

/// Spaces spans evenly along one axis, keeping the first and the last where they are.
///
/// # Arguments
///
/// * `spans` - Each span's start and length, in the order given.
///
/// # Returns
///
/// Each span's new start, in the order given.  The gaps between neighbors, in order of their
/// starts, are equal; a pixel left over goes to the first gaps.
fn distribute(spans: &[(i32, u32)]) -> Vec<i32> {
    let mut order: Vec<usize> = (0..spans.len()).collect();

    order.sort_by_key(|&index| (spans[index].0, index));

    let (Some(&first), Some(&last)) = (order.first(), order.last()) else {
        return Vec::new();
    };
    let start = spans[first].0 as i64;
    let end = spans[last].0 as i64 + spans[last].1 as i64;
    let lengths: i64 = spans.iter().map(|&(_, length)| length as i64).sum();
    let gaps = (spans.len() - 1).max(1) as i64;
    let room = end - start - lengths;
    let (gap, extra) = (room.div_euclid(gaps), room.rem_euclid(gaps));
    let mut starts = vec![0; spans.len()];
    let mut at = start;

    for (step, &index) in order.iter().enumerate() {
        starts[index] = if index == last {
            spans[last].0
        } else {
            at as i32
        };
        at += spans[index].1 as i64 + gap + i64::from((step as i64) < extra);
    }

    starts
}

/// Works out where each widget goes when the selection is arranged.
///
/// # Arguments
///
/// * `rects` - Each selected widget's rectangle, in the order selected, all in the same
///   coordinates (such as relative to the form).
/// * `arrange` - How to arrange them.
///
/// # Returns
///
/// Each widget's new rectangle, in the same order and coordinates; the rectangles as they
/// were when there are fewer than [`Arrange::minimum`].
pub fn arranged(rects: &[Rect], arrange: Arrange) -> Vec<Rect> {
    if rects.len() < arrange.minimum() {
        return rects.to_vec();
    }

    let left = rects.iter().map(|r| r.x).min().unwrap_or(0);
    let top = rects.iter().map(|r| r.y).min().unwrap_or(0);
    let far_right = rects.iter().map(|&r| right(r)).max().unwrap_or(0);
    let far_bottom = rects.iter().map(|&r| bottom(r)).max().unwrap_or(0);
    let center = left + (far_right - left) / 2;
    let middle = top + (far_bottom - top) / 2;
    let first = rects[0];

    match arrange {
        Arrange::DistributeHorizontally => {
            let spans: Vec<(i32, u32)> = rects.iter().map(|r| (r.x, r.w)).collect();

            rects
                .iter()
                .zip(distribute(&spans))
                .map(|(r, x)| Rect::new(x, r.y, r.w, r.h))
                .collect()
        }
        Arrange::DistributeVertically => {
            let spans: Vec<(i32, u32)> = rects.iter().map(|r| (r.y, r.h)).collect();

            rects
                .iter()
                .zip(distribute(&spans))
                .map(|(r, y)| Rect::new(r.x, y, r.w, r.h))
                .collect()
        }
        _ => rects
            .iter()
            .map(|&r| match arrange {
                Arrange::AlignLeft => Rect::new(left, r.y, r.w, r.h),
                Arrange::AlignRight => Rect::new(far_right - r.w as i32, r.y, r.w, r.h),
                Arrange::AlignTop => Rect::new(r.x, top, r.w, r.h),
                Arrange::AlignBottom => Rect::new(r.x, far_bottom - r.h as i32, r.w, r.h),
                Arrange::AlignCenters => Rect::new(center - (r.w / 2) as i32, r.y, r.w, r.h),
                Arrange::AlignMiddles => Rect::new(r.x, middle - (r.h / 2) as i32, r.w, r.h),
                Arrange::SameWidth => Rect::new(r.x, r.y, first.w, r.h),
                Arrange::SameHeight => Rect::new(r.x, r.y, r.w, first.h),
                Arrange::DistributeHorizontally | Arrange::DistributeVertically => r,
            })
            .collect(),
    }
}

/// Returns how many selected widgets the **Form** menu's align and distribute commands would
/// arrange.
///
/// # Arguments
///
/// * `cache` - The widget cache.
///
/// # Returns
///
/// The count of [`selection::nudged`] widgets.
pub fn arrangeable(cache: &WidgetCache) -> usize {
    selection::nudged(cache).len()
}

/// Builds the edit that arranges the selection.
///
/// # Arguments
///
/// * `cache` - The widget cache, in design mode.
/// * `arrange` - How to arrange the selection.
///
/// # Returns
///
/// The moves and resizes, as one undo step; `None` when too few widgets are selected or
/// nothing would change.
pub fn arrange_edit(cache: &WidgetCache, arrange: Arrange) -> Option<DesignEdit> {
    let widgets = selection::nudged(cache);
    let root = cache.design_mode()?.root();
    let base = cache.absolute_origin(root);
    // Each widget relative to the form, and relative to its own container.
    let placed: Vec<(WidgetId, Rect, Rect)> = widgets
        .iter()
        .filter_map(|&id| {
            let widget = cache.get(id)?;
            let (origin, extent) = (widget.get_origin(), widget.get_size());
            let at = cache.absolute_origin(id);

            Some((
                id,
                Rect::new(at.x - base.x, at.y - base.y, extent.w, extent.h),
                Rect::new(origin.x, origin.y, extent.w, extent.h),
            ))
        })
        .collect();
    let rects: Vec<Rect> = placed.iter().map(|&(_, form, _)| form).collect();

    if rects.len() < arrange.minimum() {
        return None;
    }

    let mut edits: Vec<DesignEdit> = placed
        .iter()
        .zip(arranged(&rects, arrange))
        .filter(|((_, before, _), after)| before != after)
        .filter_map(|(&(id, before, local), after)| {
            let moved = Rect::new(
                local.x + (after.x - before.x),
                local.y + (after.y - before.y),
                after.w,
                after.h,
            );

            DesignEdit::geometry(cache, id, moved).ok()
        })
        .collect();

    match edits.len() {
        0 => None,
        1 => edits.pop(),
        _ => Some(DesignEdit::Group(edits)),
    }
}
