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

//! # Flow layout
//!
//! [`Flow`] places its children left to right, and starts a new row when the next child would
//! pass the right edge: tag lists, icon views, and toolbars that wrap.  Narrowing the container
//! makes more rows; widening it makes fewer.
//!
//! Every child keeps its preferred size.  A child wider than the whole container gets a row of
//! its own and shrinks toward its minimum.  A row is as tall as its tallest child.
//! [`LayoutParams::stretch`](super::LayoutParams::stretch) is not used; see [`Flow::row_align`]
//! with [`Align::Fill`] to fill each row.
//!
//! The height a flow needs depends on its width.  [`Flow::height_for_width`] reports it, and
//! [`Layout::measure`] uses it for the container's current width, so a [`Column`](super::Column)
//! around a flow makes room for its rows.
//!
//! In a right-to-left container the rows run from the right.
//!
//! # Examples
//!
//! Three tags on one row while there is room, and on two rows when there is not:
//!
//! ```rust
//! use pushrod::backend::headless::HeadlessBackend;
//! use pushrod::cache::WidgetCache;
//! use pushrod::geometry::{point, size};
//! use pushrod::layout::Flow;
//! use pushrod::root_widget::RootWidget;
//!
//! let mut cache = WidgetCache::new();
//!
//! cache.add(Box::new(RootWidget::new(size(200, 100))));
//!
//! let tags: Vec<_> = (0..3)
//!     .map(|_| cache.add_child(0, Box::new(RootWidget::new(size(60, 24)))))
//!     .collect();
//!
//! cache.get_mut(0).unwrap().set_layout(Box::new(Flow::new().spacing(8)));
//! cache.draw_loop(&mut HeadlessBackend::new(size(200, 100)));
//!
//! assert_eq!(cache.get(tags[2]).unwrap().get_origin(), point(136, 0));
//!
//! cache.get_mut(0).unwrap().set_size(size(150, 100));
//! cache.draw_loop(&mut HeadlessBackend::new(size(200, 100)));
//!
//! assert_eq!(cache.get(tags[2]).unwrap().get_origin(), point(0, 32));
//! ```

use super::linear::{Share, grow};
use super::{Align, ChildInfo, Layout, LayoutParams, Margin, SizeHint, UNBOUNDED, place_in_slot};
use crate::geometry::{Rect, Size};

/// A layout that places its children left to right, wrapping them onto new rows.
///
/// Children are placed vertically in their row by their own alignment, or by [`Flow::align`];
/// each row is placed horizontally by [`Flow::row_align`].
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub struct Flow {
    /// Pixels between neighboring children of a row.
    column_spacing: u32,
    /// Pixels between rows.
    row_spacing: u32,
    /// Space kept inside the container's edges.
    margins: Margin,
    /// Vertical alignment of every child in its row; `None` uses each child's own alignment.
    align: Option<Align>,
    /// Horizontal placement of each row.
    row_align: Align,
}

/// One row of a flow.
#[derive(Debug, Default)]
struct Line {
    /// The width of each child, margin included.
    widths: Vec<u32>,
    /// The width of the children and the gaps between them.
    used: u32,
    /// The height of the tallest child, margin included.
    height: u32,
}

impl Flow {
    /// Creates a flow with no spacing, no margins, rows at the start, and each child's own
    /// vertical alignment.
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the same space between children in a row and between rows.
    ///
    /// # Arguments
    ///
    /// * `spacing` - The gap in pixels.
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn spacing(self, spacing: u32) -> Self {
        self.column_spacing(spacing).row_spacing(spacing)
    }

    /// Sets the space between neighboring children of a row.
    ///
    /// # Arguments
    ///
    /// * `spacing` - The horizontal gap in pixels.
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn column_spacing(mut self, spacing: u32) -> Self {
        self.column_spacing = spacing;
        self
    }

    /// Sets the space between rows.
    ///
    /// # Arguments
    ///
    /// * `spacing` - The vertical gap in pixels.
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn row_spacing(mut self, spacing: u32) -> Self {
        self.row_spacing = spacing;
        self
    }

    /// Sets the space kept inside the container's edges.
    ///
    /// # Arguments
    ///
    /// * `margins` - The space on each side, such as [`Margin::all`].
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn margins(mut self, margins: Margin) -> Self {
        self.margins = margins;
        self
    }

    /// Aligns every child vertically in its row, in place of each child's own
    /// [`LayoutParams::alignment`].
    ///
    /// # Arguments
    ///
    /// * `align` - Where children sit in the row's height; [`Align::Fill`] stretches them up to
    ///   their maximum.
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn align(mut self, align: Align) -> Self {
        self.align = Some(align);
        self
    }

    /// Sets how each row is placed across the container's width.
    ///
    /// # Arguments
    ///
    /// * `align` - [`Align::Start`] (the default), [`Align::Center`], or [`Align::End`] places
    ///   the row; [`Align::Fill`] widens its children equally, up to their maximum, until the
    ///   row is full.
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn row_align(mut self, align: Align) -> Self {
        self.row_align = align;
        self
    }

    /// Reports the height the children need when the container is `width` pixels wide.
    ///
    /// # Arguments
    ///
    /// * `children` - The visible children.
    /// * `width` - The container's width, margins included.
    ///
    /// # Returns
    ///
    /// The height of all the rows with their spacing and the top and bottom margins.
    pub fn height_for_width(&self, children: &[ChildInfo], width: u32) -> u32 {
        let lines = self.lines(children, width.saturating_sub(self.margins.total().w));
        let gaps = self
            .row_spacing
            .saturating_mul(lines.len().saturating_sub(1) as u32);

        lines.iter().fold(
            self.margins.total().h.saturating_add(gaps),
            |height, line| height.saturating_add(line.height),
        )
    }

    /// Breaks the children into rows.
    ///
    /// # Arguments
    ///
    /// * `children` - The visible children.
    /// * `room` - The width available to a row, inside the margins.
    ///
    /// # Returns
    ///
    /// The rows, top to bottom; each holds at least one child.
    fn lines(&self, children: &[ChildInfo], room: u32) -> Vec<Line> {
        let mut lines = Vec::new();
        let mut line = Line::default();

        for child in children {
            let margin = child.params.margin.total();
            let preferred = child.hint.preferred.w.saturating_add(margin.w);
            // Only a child wider than the whole row shrinks, and never below its minimum.
            let width = preferred.min(room.max(child.hint.min.w.saturating_add(margin.w)));
            let needed = line
                .used
                .saturating_add(self.column_spacing)
                .saturating_add(width);

            if !line.widths.is_empty() && needed > room {
                lines.push(std::mem::take(&mut line));
            }

            line.used = if line.widths.is_empty() {
                width
            } else {
                needed
            };
            line.height = line
                .height
                .max(child.hint.preferred.h.saturating_add(margin.h));
            line.widths.push(width);
        }

        if !line.widths.is_empty() {
            lines.push(line);
        }

        lines
    }

    /// Returns the child as its slot should treat it: filling the slot's width (which was
    /// already chosen) and using the layout's vertical alignment, if one was set.
    ///
    /// # Arguments
    ///
    /// * `child` - The child.
    ///
    /// # Returns
    ///
    /// A copy of the child with adjusted alignment.
    fn slot_child(&self, child: &ChildInfo) -> ChildInfo {
        let mut alignment = child.params.alignment;

        alignment.horizontal = Align::Fill;
        alignment.vertical = self.align.unwrap_or(alignment.vertical);

        ChildInfo {
            params: LayoutParams {
                alignment,
                ..child.params
            },
            ..*child
        }
    }

    /// Widens a row's children equally until the row is full, for [`Align::Fill`].
    ///
    /// # Arguments
    ///
    /// * `children` - The row's children.
    /// * `line` - The row, changed in place.
    /// * `room` - The width available to the row.
    fn fill(children: &[ChildInfo], line: &mut Line, room: u32) {
        let shares: Vec<Share> = children
            .iter()
            .zip(&line.widths)
            .map(|(child, &width)| Share {
                min: width,
                preferred: width,
                max: child
                    .hint
                    .max
                    .w
                    .saturating_add(child.params.margin.total().w),
                stretch: 1,
            })
            .collect();

        grow(
            &mut line.widths,
            &shares,
            u64::from(room.saturating_sub(line.used)),
        );
    }
}

impl Layout for Flow {
    /// Reports the widest child as the minimum width, everything on one row as the preferred
    /// width, and the height the rows need at the container's current width.
    ///
    /// # Arguments
    ///
    /// * `children` - The visible children.
    /// * `available` - The container's current size.  Only the width is used; a width of zero
    ///   (not yet sized) measures everything on one row.
    ///
    /// # Returns
    ///
    /// The container's hint.
    fn measure(&self, children: &[ChildInfo], available: Size) -> SizeHint {
        let margins = self.margins.total().w;
        let widest = children
            .iter()
            .map(|c| c.hint.min.w.saturating_add(c.params.margin.total().w))
            .max()
            .unwrap_or(0);
        let gaps = self
            .column_spacing
            .saturating_mul(children.len().saturating_sub(1) as u32);
        let one_row = children.iter().fold(gaps, |width, c| {
            width
                .saturating_add(c.hint.preferred.w)
                .saturating_add(c.params.margin.total().w)
        });
        let preferred_w = one_row.saturating_add(margins);
        let width = if available.w == 0 {
            preferred_w
        } else {
            available.w
        };
        let height = self.height_for_width(children, width);

        SizeHint::new(
            Size::new(widest.saturating_add(margins), height),
            Size::new(preferred_w, height),
            Size::new(UNBOUNDED, UNBOUNDED),
        )
    }

    /// Places the children left to right, wrapping rows at the container's width.
    ///
    /// # Arguments
    ///
    /// * `children` - The visible children.
    /// * `bounds` - The container's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        let room = bounds.w.saturating_sub(self.margins.total().w);
        let left = bounds.x.saturating_add(self.margins.left as i32);
        let mut y = bounds.y.saturating_add(self.margins.top as i32);
        let mut rects = Vec::with_capacity(children.len());
        let mut rest = children;

        for mut line in self.lines(children, room) {
            let (row, after) = rest.split_at(line.widths.len());
            let spare = room.saturating_sub(line.used) as i32;
            let offset = match self.row_align {
                Align::Start => 0,
                Align::Center => spare / 2,
                Align::End => spare,
                Align::Fill => {
                    Self::fill(row, &mut line, room);
                    0
                }
            };
            let mut x = left.saturating_add(offset);

            for (child, &width) in row.iter().zip(&line.widths) {
                rects.push(place_in_slot(
                    Rect::new(x, y, width, line.height),
                    &self.slot_child(child),
                ));
                x = x
                    .saturating_add(width as i32)
                    .saturating_add(self.column_spacing as i32);
            }

            y = y
                .saturating_add(line.height as i32)
                .saturating_add(self.row_spacing as i32);
            rest = after;
        }

        rects
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::size;

    /// Builds a child with a minimum, preferred, and maximum size.
    ///
    /// # Arguments
    ///
    /// * `min` - The minimum size.
    /// * `preferred` - The preferred size.
    /// * `max` - The maximum size.
    ///
    /// # Returns
    ///
    /// The child info.
    fn child(min: Size, preferred: Size, max: Size) -> ChildInfo {
        ChildInfo {
            id: 1,
            hint: SizeHint::new(min, preferred, max),
            params: LayoutParams::default(),
        }
    }

    /// Builds a child of one preferred size with no maximum.
    ///
    /// # Arguments
    ///
    /// * `w` - The width.
    /// * `h` - The height.
    ///
    /// # Returns
    ///
    /// The child info.
    fn fixed(w: u32, h: u32) -> ChildInfo {
        child(size(w, h), size(w, h), size(UNBOUNDED, UNBOUNDED))
    }

    /// The tags of the design mockup, at the widths it draws them.
    ///
    /// # Returns
    ///
    /// One child per tag.
    fn tags() -> Vec<ChildInfo> {
        [45, 39, 46, 49, 52, 70, 60, 44]
            .into_iter()
            .map(|w| fixed(w, 24))
            .collect()
    }

    /// The flow of the design mockup.
    ///
    /// # Returns
    ///
    /// The layout.
    fn mockup() -> Flow {
        Flow::new().spacing(8).margins(Margin {
            left: 12,
            top: 14,
            right: 12,
            bottom: 14,
        })
    }

    /// Returns the upper left-hand corner of each rectangle.
    ///
    /// # Arguments
    ///
    /// * `rects` - The rectangles.
    ///
    /// # Returns
    ///
    /// Their origins.
    fn origins(rects: &[Rect]) -> Vec<(i32, i32)> {
        rects.iter().map(|r| (r.x, r.y)).collect()
    }

    #[test]
    fn wraps_as_the_mockup_does_at_both_widths() {
        let wide = mockup().arrange(&tags(), Rect::new(0, 0, 420, 120));
        let narrow = mockup().arrange(&tags(), Rect::new(0, 0, 220, 120));

        assert_eq!(
            origins(&wide),
            [
                (12, 14),
                (65, 14),
                (112, 14),
                (166, 14),
                (223, 14),
                (283, 14),
                (12, 46),
                (80, 46)
            ]
        );
        assert_eq!(
            origins(&narrow),
            [
                (12, 14),
                (65, 14),
                (112, 14),
                (12, 46),
                (69, 46),
                (129, 46),
                (12, 78),
                (80, 78)
            ]
        );
    }

    #[test]
    fn height_grows_as_the_width_shrinks() {
        let flow = mockup();

        assert_eq!(flow.height_for_width(&tags(), 600), 14 + 24 + 14);
        assert_eq!(flow.height_for_width(&tags(), 420), 14 + 56 + 14);
        assert_eq!(flow.height_for_width(&tags(), 220), 14 + 88 + 14);
    }

    #[test]
    fn measure_uses_the_available_width() {
        let flow = mockup();
        let narrow = flow.measure(&tags(), size(220, 0));
        let unsized_yet = flow.measure(&tags(), size(0, 0));

        assert_eq!(narrow.min, size(70 + 24, 116));
        assert_eq!(narrow.preferred, size(405 + 7 * 8 + 24, 116));
        assert_eq!(narrow.max, size(UNBOUNDED, UNBOUNDED));
        assert_eq!(unsized_yet.preferred.h, 52);
    }

    #[test]
    fn a_row_that_fits_exactly_does_not_wrap() {
        let rects = Flow::new()
            .spacing(5)
            .arrange(&[fixed(20, 10), fixed(20, 10)], Rect::new(0, 0, 45, 40));

        assert_eq!(origins(&rects), [(0, 0), (25, 0)]);
    }

    #[test]
    fn spacings_are_separate() {
        let flow = Flow::new().column_spacing(3).row_spacing(7);
        let rects = flow.arrange(
            &[fixed(20, 10), fixed(20, 10), fixed(20, 10)],
            Rect::new(0, 0, 43, 40),
        );

        assert_eq!(origins(&rects), [(0, 0), (23, 0), (0, 17)]);
    }

    #[test]
    fn rows_are_as_tall_as_their_tallest_child_and_align_within() {
        let children = [fixed(20, 10), fixed(20, 30), fixed(20, 12)];
        let top = Flow::new().arrange(&children, Rect::new(0, 0, 40, 60));
        let middle = Flow::new()
            .align(Align::Center)
            .arrange(&children, Rect::new(0, 0, 40, 60));
        let filled = Flow::new()
            .align(Align::Fill)
            .arrange(&children, Rect::new(0, 0, 40, 60));

        assert_eq!(origins(&top), [(0, 0), (20, 0), (0, 30)]);
        assert_eq!(middle[0], Rect::new(0, 10, 20, 10));
        assert_eq!(filled[0], Rect::new(0, 0, 20, 30));
    }

    #[test]
    fn rows_can_be_centered_or_put_at_the_end() {
        let children = [fixed(20, 10), fixed(20, 10), fixed(10, 10)];
        let bounds = Rect::new(0, 0, 46, 40);
        let center = Flow::new()
            .row_align(Align::Center)
            .arrange(&children, bounds);
        let end = Flow::new().row_align(Align::End).arrange(&children, bounds);

        assert_eq!(origins(&center), [(3, 0), (23, 0), (18, 10)]);
        assert_eq!(origins(&end), [(6, 0), (26, 0), (36, 10)]);
    }

    #[test]
    fn filled_rows_widen_children_up_to_their_maximum() {
        let capped = child(size(10, 10), size(10, 10), size(15, 10));
        let rects = Flow::new()
            .spacing(2)
            .row_align(Align::Fill)
            .arrange(&[capped, fixed(10, 10)], Rect::new(0, 0, 50, 10));

        assert_eq!(rects[0], Rect::new(0, 0, 15, 10));
        assert_eq!(rects[1], Rect::new(17, 0, 33, 10));
    }

    #[test]
    fn a_child_wider_than_the_flow_takes_its_own_row_and_shrinks_to_its_minimum() {
        let wide = child(size(30, 10), size(80, 10), size(UNBOUNDED, 10));
        let children = [fixed(20, 10), wide, fixed(20, 10)];
        let rects = Flow::new()
            .row_align(Align::End)
            .arrange(&children, Rect::new(0, 0, 50, 60));
        let tiny = Flow::new().arrange(&children, Rect::new(0, 0, 0, 60));

        assert_eq!(rects[1], Rect::new(0, 10, 50, 10));
        assert_eq!(rects[2].y, 20);
        assert_eq!(tiny[1].w, 30);
        assert_eq!(origins(&tiny), [(0, 0), (0, 10), (0, 20)]);
    }

    #[test]
    fn child_margins_are_kept() {
        let mut first = fixed(10, 10);

        first.params.margin = Margin::all(2);

        let rects = Flow::new().arrange(&[first, fixed(10, 10)], Rect::new(0, 0, 100, 30));

        assert_eq!(rects[0], Rect::new(2, 2, 10, 10));
        assert_eq!(rects[1], Rect::new(14, 0, 10, 10));
        assert_eq!(Flow::new().height_for_width(&[first], 100), 14);
    }

    #[test]
    fn an_empty_flow_measures_its_margins() {
        let hint = mockup().measure(&[], size(100, 100));

        assert_eq!(hint.preferred, size(24, 28));
        assert!(mockup().arrange(&[], Rect::new(0, 0, 10, 10)).is_empty());
    }
}
