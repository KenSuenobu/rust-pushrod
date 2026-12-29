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

//! # Grid layout
//!
//! [`Grid`] places a container's children in cells of rows and columns, so they line up in both
//! directions: a calculator keypad, a property sheet, a dashboard.  [`Grid::place`] puts a child
//! in a cell, and a cell may span several rows and columns.
//!
//! Each column is as wide as the widest preferred width of the children in it, and each row as
//! tall as its tallest child.  A child that spans several columns or rows widens them only when
//! they are too small for it together.  [`Grid::column_min`] and [`Grid::row_min`] keep a column
//! or a row at least a size, even when it is empty.
//!
//! When the container is larger than the grid needs, the columns and rows with a stretch factor
//! ([`Grid::column_stretch`], [`Grid::row_stretch`]) share the extra space in proportion to it;
//! without any, the grid keeps its preferred size at the upper left-hand corner.  When the
//! container is smaller, columns and rows shrink toward their minimum.
//!
//! In its cell, a child sits as its own [`LayoutParams`] alignment asks, or
//! as [`Grid::align`] asks for every cell, and keeps its margin.
//!
//! A visible child that was never placed gets a cell of its own in column `0`, in a new row
//! below the others, in child order, so nothing goes missing.
//!
//! # Examples
//!
//! A small keypad: a display across the top, and a `0` key two columns wide.
//!
//! ```rust
//! use pushrod::backend::headless::HeadlessBackend;
//! use pushrod::cache::WidgetCache;
//! use pushrod::geometry::{Rect, size};
//! use pushrod::layout::{Align, Alignment, Grid};
//! use pushrod::root_widget::RootWidget;
//!
//! let mut cache = WidgetCache::new();
//!
//! cache.add(Box::new(RootWidget::new(size(200, 200))));
//!
//! let display = cache.add_child(0, Box::new(RootWidget::new(size(100, 30))));
//! let one = cache.add_child(0, Box::new(RootWidget::new(size(40, 30))));
//! let two = cache.add_child(0, Box::new(RootWidget::new(size(40, 30))));
//! let zero = cache.add_child(0, Box::new(RootWidget::new(size(40, 30))));
//! let mut grid = Grid::new()
//!     .spacing(10)
//!     .align(Alignment::new(Align::Fill, Align::Fill));
//!
//! grid.place(display, 0, 0, 1, 2)
//!     .place(one, 1, 0, 1, 1)
//!     .place(two, 1, 1, 1, 1)
//!     .place(zero, 2, 0, 1, 2);
//! cache.get_mut(0).unwrap().set_layout(Box::new(grid));
//! cache.draw_loop(&mut HeadlessBackend::new(size(200, 200)));
//!
//! // The display's 100 pixels widen the two 40 pixel columns to 45 each.
//! assert_eq!(cache.get(two).unwrap().get_origin().x, 55);
//! assert_eq!(cache.get(zero).unwrap().get_size(), size(100, 30));
//! ```

use super::linear::{Share, distribute, grow};
use super::place_in_slot;
use super::{Alignment, ChildInfo, Layout, LayoutParams, Margin, SizeHint, UNBOUNDED};
use crate::geometry::{Rect, Size};
use crate::widget::WidgetId;
use std::collections::{HashMap, HashSet};

/// The most rows, and the most columns, a [`Grid`] has; cells past them are moved inside, so a
/// mistaken index cannot make the grid allocate without limit.
const MAX_TRACKS: usize = 1024;

/// Where the application placed one child.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
struct Cell {
    /// The child.
    child: WidgetId,
    /// The first row.
    row: usize,
    /// The first column.
    column: usize,
    /// The number of rows the cell covers; at least `1`.
    row_span: usize,
    /// The number of columns the cell covers; at least `1`.
    column_span: usize,
}

impl Cell {
    /// Returns the first row or column of the cell, and how many it covers, along one axis.
    ///
    /// # Arguments
    ///
    /// * `axis` - Rows or columns.
    ///
    /// # Returns
    ///
    /// `(first, span)`.
    fn along(&self, axis: Axis) -> (usize, usize) {
        match axis {
            Axis::Rows => (self.row, self.row_span),
            Axis::Columns => (self.column, self.column_span),
        }
    }
}

/// What the application asked of one row or column.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
struct TrackSettings {
    /// The smallest length, in pixels.
    min: u32,
    /// The share of extra space; `0` keeps the preferred length.
    stretch: u32,
}

/// Rows or columns: the axis a calculation runs along.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Axis {
    /// Top to bottom: heights.
    Rows,
    /// Left to right: widths.
    Columns,
}

impl Axis {
    /// Picks the length of a size along the axis.
    ///
    /// # Arguments
    ///
    /// * `size` - The size.
    ///
    /// # Returns
    ///
    /// The height for rows, the width for columns.
    fn of(self, size: Size) -> u32 {
        match self {
            Axis::Rows => size.h,
            Axis::Columns => size.w,
        }
    }
}

/// A layout of cells in rows and columns, with spans, stretch, spacing, and alignment.
///
/// Build it with [`Grid::new`] and the chained setters, put children in cells with
/// [`Grid::place`], then give it to the container with
/// [`Widget::set_layout`](crate::widget::Widget::set_layout).  The children are children of that
/// container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grid {
    /// The placed children, in the order they were placed.
    cells: Vec<Cell>,
    /// The settings of each row, top to bottom.
    rows: Vec<TrackSettings>,
    /// The settings of each column, left to right.
    columns: Vec<TrackSettings>,
    /// Pixels between rows.
    row_spacing: u32,
    /// Pixels between columns.
    column_spacing: u32,
    /// Space kept inside the container's edges.
    margins: Margin,
    /// The alignment of every child in its cell; `None` uses each child's own.
    align: Option<Alignment>,
}

impl Grid {
    /// Creates an empty grid with no spacing, no margins, no stretch, and each child's own
    /// alignment.
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn new() -> Self {
        Self {
            cells: Vec::new(),
            rows: Vec::new(),
            columns: Vec::new(),
            row_spacing: 0,
            column_spacing: 0,
            margins: Margin::default(),
            align: None,
        }
    }

    /// Sets the space between rows and between columns to the same gap.
    ///
    /// # Arguments
    ///
    /// * `spacing` - The gap in pixels.
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn spacing(self, spacing: u32) -> Self {
        self.row_spacing(spacing).column_spacing(spacing)
    }

    /// Sets the space between rows.
    ///
    /// # Arguments
    ///
    /// * `spacing` - The gap in pixels.
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn row_spacing(mut self, spacing: u32) -> Self {
        self.row_spacing = spacing;
        self
    }

    /// Sets the space between columns.
    ///
    /// # Arguments
    ///
    /// * `spacing` - The gap in pixels.
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn column_spacing(mut self, spacing: u32) -> Self {
        self.column_spacing = spacing;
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

    /// Sets how every child sits in its cell, in place of each child's own alignment.  Use
    /// `Alignment::new(Align::Fill, Align::Fill)` to make keys fill their cells, as on a keypad.
    ///
    /// # Arguments
    ///
    /// * `alignment` - The horizontal and vertical placement in the cell.
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn align(mut self, alignment: Alignment) -> Self {
        self.align = Some(alignment);
        self
    }

    /// Keeps a row at least a height, even when its children are shorter or it has none.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, from `0` at the top.  Rows past the 1024th are ignored.
    /// * `height` - The smallest height in pixels.
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn row_min(mut self, row: usize, height: u32) -> Self {
        if let Some(track) = track_mut(&mut self.rows, row) {
            track.min = height;
        }

        self
    }

    /// Keeps a column at least a width, even when its children are narrower or it has none.
    ///
    /// # Arguments
    ///
    /// * `column` - The column, from `0` at the left.  Columns past the 1024th are ignored.
    /// * `width` - The smallest width in pixels.
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn column_min(mut self, column: usize, width: u32) -> Self {
        if let Some(track) = track_mut(&mut self.columns, column) {
            track.min = width;
        }

        self
    }

    /// Gives a row a share of the extra height when the container is taller than the grid
    /// needs.  Rows divide the extra height in proportion to their factors.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, from `0` at the top.  Rows past the 1024th are ignored.
    /// * `stretch` - The row's share; `0` (the default) keeps its preferred height.
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn row_stretch(mut self, row: usize, stretch: u32) -> Self {
        if let Some(track) = track_mut(&mut self.rows, row) {
            track.stretch = stretch;
        }

        self
    }

    /// Gives a column a share of the extra width when the container is wider than the grid
    /// needs.  Columns divide the extra width in proportion to their factors.
    ///
    /// # Arguments
    ///
    /// * `column` - The column, from `0` at the left.  Columns past the 1024th are ignored.
    /// * `stretch` - The column's share; `0` (the default) keeps its preferred width.
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn column_stretch(mut self, column: usize, stretch: u32) -> Self {
        if let Some(track) = track_mut(&mut self.columns, column) {
            track.stretch = stretch;
        }

        self
    }

    /// Puts a child in a cell.  Placing a child again moves it to the new cell.  Cells may
    /// overlap; the children are then drawn over each other.
    ///
    /// # Arguments
    ///
    /// * `child` - The child, a child of the container.
    /// * `row` - The cell's first row, from `0` at the top.
    /// * `column` - The cell's first column, from `0` at the left.
    /// * `row_span` - How many rows the cell covers; `0` counts as `1`.
    /// * `column_span` - How many columns the cell covers; `0` counts as `1`.
    ///
    /// A cell that would reach past the 1024th row or column is moved and shortened to fit.
    ///
    /// # Returns
    ///
    /// The layout, so cells can be chained.
    pub fn place(
        &mut self,
        child: WidgetId,
        row: usize,
        column: usize,
        row_span: usize,
        column_span: usize,
    ) -> &mut Self {
        let (row, row_span) = fit(row, row_span);
        let (column, column_span) = fit(column, column_span);
        let cell = Cell {
            child,
            row,
            column,
            row_span,
            column_span,
        };

        match self.cells.iter_mut().find(|c| c.child == child) {
            Some(existing) => *existing = cell,
            None => self.cells.push(cell),
        }

        self
    }

    /// Matches the cells to the visible children.  A visible child with no cell gets one in
    /// column `0` of a new row below the others.
    ///
    /// # Arguments
    ///
    /// * `children` - The visible children.
    ///
    /// # Returns
    ///
    /// Each visible child with its cell.
    fn resolve<'a>(&self, children: &'a [ChildInfo]) -> Vec<(&'a ChildInfo, Cell)> {
        let by_id: HashMap<WidgetId, &ChildInfo> = children.iter().map(|c| (c.id, c)).collect();
        let mut placed: Vec<(&ChildInfo, Cell)> = self
            .cells
            .iter()
            .filter_map(|cell| by_id.get(&cell.child).map(|child| (*child, *cell)))
            .collect();
        let used: HashSet<WidgetId> = placed.iter().map(|(child, _)| child.id).collect();
        let mut next_row = placed
            .iter()
            .map(|(_, cell)| cell.row + cell.row_span)
            .max()
            .unwrap_or(0);

        for child in children.iter().filter(|c| !used.contains(&c.id)) {
            let (row, _) = fit(next_row, 1);

            placed.push((
                child,
                Cell {
                    child: child.id,
                    row,
                    column: 0,
                    row_span: 1,
                    column_span: 1,
                },
            ));
            next_row = row + 1;
        }

        placed
    }

    /// Returns the settings and spacing of one axis.
    ///
    /// # Arguments
    ///
    /// * `axis` - Rows or columns.
    ///
    /// # Returns
    ///
    /// The tracks' settings and the pixels between tracks.
    fn axis(&self, axis: Axis) -> (&[TrackSettings], u32) {
        match axis {
            Axis::Rows => (&self.rows, self.row_spacing),
            Axis::Columns => (&self.columns, self.column_spacing),
        }
    }

    /// Works out the minimum and preferred length of every row or column from the cells' hints.
    ///
    /// A track starts at its own minimum.  Children that cover one track raise it to their
    /// length.  Then children that span several tracks, the shortest spans first, add what the
    /// tracks lack together: to the tracks with stretch, in proportion to it, or else equally.
    ///
    /// # Arguments
    ///
    /// * `placed` - The visible children and their cells.
    /// * `axis` - Rows or columns.
    ///
    /// # Returns
    ///
    /// One share per track, with an unbounded maximum and the track's stretch.
    fn tracks(&self, placed: &[(&ChildInfo, Cell)], axis: Axis) -> Vec<Share> {
        let (settings, spacing) = self.axis(axis);
        let count = placed
            .iter()
            .map(|(_, cell)| {
                let (first, span) = cell.along(axis);

                first + span
            })
            .max()
            .unwrap_or(0)
            .max(settings.len());
        let setting = |i: usize| settings.get(i).copied().unwrap_or_default();
        let mut spanning: Vec<&(&ChildInfo, Cell)> =
            placed.iter().filter(|(_, c)| c.along(axis).1 > 1).collect();

        spanning.sort_by_key(|(_, c)| c.along(axis).1);

        let lengths = |pick: fn(&SizeHint) -> Size| {
            let mut lengths: Vec<u32> = (0..count).map(|i| setting(i).min).collect();

            for (child, cell) in placed {
                let (first, span) = cell.along(axis);

                if span == 1 {
                    lengths[first] = lengths[first].max(axis.of(outer(child, pick)));
                }
            }

            for (child, cell) in &spanning {
                let (first, span) = cell.along(axis);
                let range = first..first + span;
                let gaps = spacing.saturating_mul(span as u32 - 1);
                let have = lengths[range.clone()]
                    .iter()
                    .fold(gaps, |sum, &l| sum.saturating_add(l));
                let need = axis.of(outer(child, pick));

                if need > have {
                    let any_stretch = range.clone().any(|i| setting(i).stretch > 0);
                    let shares: Vec<Share> = range
                        .clone()
                        .map(|i| Share {
                            min: 0,
                            preferred: 0,
                            max: UNBOUNDED,
                            stretch: if any_stretch { setting(i).stretch } else { 1 },
                        })
                        .collect();

                    grow(&mut lengths[range], &shares, (need - have) as u64);
                }
            }

            lengths
        };
        let mins = lengths(|h| h.min);
        let preferred = lengths(|h| h.preferred);

        (0..count)
            .map(|i| Share {
                min: mins[i],
                preferred: preferred[i].max(mins[i]),
                max: UNBOUNDED,
                stretch: setting(i).stretch,
            })
            .collect()
    }

    /// Returns the total length of the tracks of one axis, with spacing and margins.
    ///
    /// # Arguments
    ///
    /// * `tracks` - The tracks.
    /// * `axis` - Rows or columns.
    /// * `pick` - Which length of each track to add: the minimum or the preferred.
    ///
    /// # Returns
    ///
    /// The length in pixels.
    fn total(&self, tracks: &[Share], axis: Axis, pick: fn(&Share) -> u32) -> u32 {
        let (_, spacing) = self.axis(axis);
        let gaps = spacing.saturating_mul(tracks.len().saturating_sub(1) as u32);

        tracks.iter().map(pick).fold(
            axis.of(self.margins.total()).saturating_add(gaps),
            u32::saturating_add,
        )
    }

    /// Divides the room inside the container between the tracks of one axis.
    ///
    /// # Arguments
    ///
    /// * `tracks` - The tracks.
    /// * `axis` - Rows or columns.
    /// * `start` - Where the first track starts: the container's edge plus its margin.
    /// * `room` - The container's length inside its margins.
    ///
    /// # Returns
    ///
    /// The start and length of each track.
    fn positions(&self, tracks: &[Share], axis: Axis, start: i32, room: u32) -> Vec<(i32, u32)> {
        let (_, spacing) = self.axis(axis);
        let gaps = spacing.saturating_mul(tracks.len().saturating_sub(1) as u32);
        let mut position = start;

        distribute(room.saturating_sub(gaps), tracks)
            .into_iter()
            .map(|length| {
                let track = (position, length);

                position = position
                    .saturating_add(length as i32)
                    .saturating_add(spacing as i32);
                track
            })
            .collect()
    }

    /// Returns the child as its cell should treat it: with the grid's alignment, if one was set.
    ///
    /// # Arguments
    ///
    /// * `child` - The child.
    ///
    /// # Returns
    ///
    /// A copy of the child with the alignment to use.
    fn cell_child(&self, child: &ChildInfo) -> ChildInfo {
        ChildInfo {
            params: LayoutParams {
                alignment: self.align.unwrap_or(child.params.alignment),
                ..child.params
            },
            ..*child
        }
    }
}

impl Default for Grid {
    /// Creates an empty grid; the same as [`Grid::new`].
    ///
    /// # Returns
    ///
    /// The layout.
    fn default() -> Self {
        Self::new()
    }
}

impl Layout for Grid {
    /// Reports the size the grid needs: the rows' and columns' minimum and preferred lengths,
    /// worked out from the cells' hints, with spacing and margins.  The grid has no maximum.
    ///
    /// # Arguments
    ///
    /// * `children` - The visible children.
    /// * `_available` - Unused: a grid's size does not depend on the container's.
    ///
    /// # Returns
    ///
    /// The container's hint.
    fn measure(&self, children: &[ChildInfo], _available: Size) -> SizeHint {
        let placed = self.resolve(children);
        let columns = self.tracks(&placed, Axis::Columns);
        let rows = self.tracks(&placed, Axis::Rows);

        SizeHint::new(
            Size::new(
                self.total(&columns, Axis::Columns, |t| t.min),
                self.total(&rows, Axis::Rows, |t| t.min),
            ),
            Size::new(
                self.total(&columns, Axis::Columns, |t| t.preferred),
                self.total(&rows, Axis::Rows, |t| t.preferred),
            ),
            Size::new(UNBOUNDED, UNBOUNDED),
        )
    }

    /// Sizes the rows and columns to the container, then places each child in its cell.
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
        let placed = self.resolve(children);
        let margins = self.margins.total();
        let columns = self.positions(
            &self.tracks(&placed, Axis::Columns),
            Axis::Columns,
            bounds.x.saturating_add(self.margins.left as i32),
            bounds.w.saturating_sub(margins.w),
        );
        let rows = self.positions(
            &self.tracks(&placed, Axis::Rows),
            Axis::Rows,
            bounds.y.saturating_add(self.margins.top as i32),
            bounds.h.saturating_sub(margins.h),
        );
        let span = |tracks: &[(i32, u32)], first: usize, count: usize| {
            let (start, _) = tracks[first];
            let (last_start, last_length) = tracks[first + count - 1];
            let end = last_start.saturating_add(last_length as i32);

            (start, end.saturating_sub(start).max(0) as u32)
        };
        let rects: HashMap<WidgetId, Rect> = placed
            .iter()
            .map(|(child, cell)| {
                let (x, w) = span(&columns, cell.column, cell.column_span);
                let (y, h) = span(&rows, cell.row, cell.row_span);

                (
                    child.id,
                    place_in_slot(Rect::new(x, y, w, h), &self.cell_child(child)),
                )
            })
            .collect();

        children
            .iter()
            .map(|c| rects.get(&c.id).copied().unwrap_or_default())
            .collect()
    }
}

/// Returns the settings of a row or column, adding rows or columns up to it as needed.
///
/// # Arguments
///
/// * `tracks` - The rows' or columns' settings.
/// * `index` - The row or column.
///
/// # Returns
///
/// The settings, or `None` past the most rows or columns a grid has.
fn track_mut(tracks: &mut Vec<TrackSettings>, index: usize) -> Option<&mut TrackSettings> {
    if index >= MAX_TRACKS {
        return None;
    }

    if tracks.len() <= index {
        tracks.resize(index + 1, TrackSettings::default());
    }

    tracks.get_mut(index)
}

/// Fits a cell's first row or column and its span inside the most rows or columns a grid has.
///
/// # Arguments
///
/// * `first` - The first row or column.
/// * `span` - How many it covers; `0` counts as `1`.
///
/// # Returns
///
/// `(first, span)`, with `span` at least `1` and `first + span` at most [`MAX_TRACKS`].
fn fit(first: usize, span: usize) -> (usize, usize) {
    let first = first.min(MAX_TRACKS - 1);
    let span = span.clamp(1, MAX_TRACKS - first);

    (first, span)
}

/// Returns a child's hint size with its margin added.
///
/// # Arguments
///
/// * `child` - The child.
/// * `pick` - Which size of the hint to use.
///
/// # Returns
///
/// The size, margin included.
fn outer(child: &ChildInfo, pick: fn(&SizeHint) -> Size) -> Size {
    let size = pick(&child.hint);
    let margin = child.params.margin.total();

    Size::new(
        size.w.saturating_add(margin.w),
        size.h.saturating_add(margin.h),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::size;
    use crate::layout::Align;

    /// Builds a child with a minimum and preferred size and no maximum.
    ///
    /// # Arguments
    ///
    /// * `id` - The child's ID.
    /// * `min` - The minimum size.
    /// * `preferred` - The preferred size.
    ///
    /// # Returns
    ///
    /// The child info.
    fn child(id: WidgetId, min: Size, preferred: Size) -> ChildInfo {
        ChildInfo {
            id,
            hint: SizeHint::new(min, preferred, size(UNBOUNDED, UNBOUNDED)),
            params: LayoutParams::default(),
        }
    }

    /// Builds a child whose minimum and preferred sizes are the same.
    ///
    /// # Arguments
    ///
    /// * `id` - The child's ID.
    /// * `w` - The width.
    /// * `h` - The height.
    ///
    /// # Returns
    ///
    /// The child info.
    fn fixed(id: WidgetId, w: u32, h: u32) -> ChildInfo {
        child(id, size(w, h), size(w, h))
    }

    /// A grid whose children fill their cells.
    ///
    /// # Returns
    ///
    /// The layout.
    fn filling() -> Grid {
        Grid::new().align(Alignment::new(Align::Fill, Align::Fill))
    }

    #[test]
    fn cells_line_up_in_rows_and_columns_with_spacing() {
        let mut grid = Grid::new().row_spacing(4).column_spacing(10);

        grid.place(1, 0, 0, 1, 1)
            .place(2, 0, 1, 1, 1)
            .place(3, 1, 0, 1, 1)
            .place(4, 1, 1, 1, 1);

        let children = [
            fixed(1, 30, 20),
            fixed(2, 50, 10),
            fixed(3, 40, 15),
            fixed(4, 20, 25),
        ];
        let rects = grid.arrange(&children, Rect::new(0, 0, 300, 300));

        // Column 0 is 40 wide, column 1 starts after 10 pixels of spacing.
        assert_eq!(rects[0], Rect::new(0, 0, 30, 20));
        assert_eq!(rects[1], Rect::new(50, 0, 50, 10));
        // Row 0 is 20 tall, row 1 starts after 4 pixels of spacing.
        assert_eq!(rects[2], Rect::new(0, 24, 40, 15));
        assert_eq!(rects[3], Rect::new(50, 24, 20, 25));
    }

    #[test]
    fn measure_adds_tracks_spacing_and_margins() {
        let mut grid = Grid::new().spacing(5).margins(Margin::all(3));

        grid.place(1, 0, 0, 1, 1).place(2, 1, 1, 1, 1);

        let children = [
            child(1, size(10, 8), size(30, 20)),
            child(2, size(12, 6), size(40, 10)),
        ];
        let hint = grid.measure(&children, size(0, 0));

        assert_eq!(hint.min, size(3 + 10 + 5 + 12 + 3, 3 + 8 + 5 + 6 + 3));
        assert_eq!(
            hint.preferred,
            size(3 + 30 + 5 + 40 + 3, 3 + 20 + 5 + 10 + 3)
        );
        assert_eq!(hint.max, size(UNBOUNDED, UNBOUNDED));
    }

    #[test]
    fn a_spanning_cell_widens_its_columns_only_when_they_are_too_small() {
        let mut grid = filling().spacing(10);

        grid.place(1, 0, 0, 1, 2)
            .place(2, 1, 0, 1, 1)
            .place(3, 1, 1, 1, 1);

        // 40 + 10 + 40 = 90 is less than 100: each column takes half of the 10 missing.
        let wide = [fixed(1, 100, 30), fixed(2, 40, 30), fixed(3, 40, 30)];
        let hint = grid.measure(&wide, size(0, 0));

        assert_eq!(hint.preferred.w, 100);

        let rects = grid.arrange(&wide, Rect::new(0, 0, 100, 70));

        assert_eq!(rects[1], Rect::new(0, 40, 45, 30));
        assert_eq!(rects[2], Rect::new(55, 40, 45, 30));

        // A narrow spanning cell does not change the columns, and fills both.
        let narrow = [fixed(1, 20, 30), fixed(2, 40, 30), fixed(3, 40, 30)];
        let rects = grid.arrange(&narrow, Rect::new(0, 0, 90, 70));

        assert_eq!(grid.measure(&narrow, size(0, 0)).preferred.w, 90);
        assert_eq!(rects[0], Rect::new(0, 0, 90, 30));
    }

    #[test]
    fn a_spanning_cell_gives_its_extra_to_the_stretching_columns() {
        let mut grid = Grid::new().column_stretch(1, 1);

        grid.place(1, 0, 0, 1, 2)
            .place(2, 1, 0, 1, 1)
            .place(3, 1, 1, 1, 1);

        let children = [fixed(1, 100, 10), fixed(2, 40, 10), fixed(3, 40, 10)];
        let rects = grid.arrange(&children, Rect::new(0, 0, 100, 20));

        assert_eq!(
            rects[2].x, 40,
            "column 0 keeps its 40 pixels; column 1 takes 60"
        );
    }

    #[test]
    fn row_spans_work_like_column_spans() {
        let mut grid = filling();

        grid.place(1, 0, 0, 2, 1)
            .place(2, 0, 1, 1, 1)
            .place(3, 1, 1, 1, 1);

        let children = [fixed(1, 10, 60), fixed(2, 10, 20), fixed(3, 10, 20)];
        let rects = grid.arrange(&children, Rect::new(0, 0, 20, 60));

        assert_eq!(rects[0], Rect::new(0, 0, 10, 60));
        assert_eq!(rects[2], Rect::new(10, 30, 10, 30));
    }

    #[test]
    fn stretching_columns_share_extra_width_in_proportion() {
        let mut grid = filling().column_stretch(0, 1).column_stretch(1, 3);

        grid.place(1, 0, 0, 1, 1).place(2, 0, 1, 1, 1);

        let children = [fixed(1, 20, 10), fixed(2, 20, 10)];
        let rects = grid.arrange(&children, Rect::new(0, 0, 120, 10));

        // 80 extra pixels: 20 to column 0 and 60 to column 1.
        assert_eq!(rects[0], Rect::new(0, 0, 40, 10));
        assert_eq!(rects[1], Rect::new(40, 0, 80, 10));
    }

    #[test]
    fn stretching_rows_share_extra_height() {
        let mut grid = filling().row_stretch(1, 1);

        grid.place(1, 0, 0, 1, 1).place(2, 1, 0, 1, 1);

        let children = [fixed(1, 10, 20), fixed(2, 10, 20)];
        let rects = grid.arrange(&children, Rect::new(0, 0, 10, 100));

        assert_eq!(rects[0], Rect::new(0, 0, 10, 20));
        assert_eq!(rects[1], Rect::new(0, 20, 10, 80));
    }

    #[test]
    fn without_stretch_the_grid_keeps_its_preferred_size() {
        let mut grid = filling();

        grid.place(1, 0, 0, 1, 1).place(2, 0, 1, 1, 1);

        let children = [fixed(1, 20, 10), fixed(2, 30, 10)];
        let rects = grid.arrange(&children, Rect::new(0, 0, 400, 400));

        assert_eq!(rects[0], Rect::new(0, 0, 20, 10));
        assert_eq!(rects[1], Rect::new(20, 0, 30, 10));
    }

    #[test]
    fn too_little_room_shrinks_tracks_toward_their_minimum() {
        let mut grid = filling();

        grid.place(1, 0, 0, 1, 1).place(2, 0, 1, 1, 1);

        let children = [
            child(1, size(10, 10), size(50, 10)),
            child(2, size(10, 10), size(50, 10)),
        ];
        let rects = grid.arrange(&children, Rect::new(0, 0, 60, 10));
        let tiny = grid.arrange(&children, Rect::new(0, 0, 5, 10));

        assert_eq!((rects[0].w, rects[1].w), (30, 30));
        assert_eq!((tiny[0].w, tiny[1].w), (10, 10), "never below the minimum");
    }

    #[test]
    fn track_minimums_hold_even_for_empty_tracks() {
        let mut grid = Grid::new().column_min(0, 50).row_min(2, 30);

        grid.place(1, 0, 1, 1, 1);

        let children = [fixed(1, 20, 10)];
        let hint = grid.measure(&children, size(0, 0));
        let rects = grid.arrange(&children, Rect::new(0, 0, 200, 200));

        assert_eq!(hint.min, size(70, 40), "three rows: 10, 0, and 30");
        assert_eq!(rects[0].x, 50);
    }

    #[test]
    fn the_grid_alignment_overrides_the_childs_own() {
        let mut grid = Grid::new().align(Alignment::new(Align::Center, Align::End));

        grid.place(1, 0, 0, 1, 1).place(2, 1, 0, 1, 1);

        let children = [fixed(1, 100, 40), fixed(2, 20, 10)];
        let rects = grid.arrange(&children, Rect::new(0, 0, 100, 50));

        assert_eq!(rects[1], Rect::new(40, 40, 20, 10));
    }

    #[test]
    fn each_child_keeps_its_own_alignment_and_margin_by_default() {
        let mut grid = Grid::new();

        grid.place(1, 0, 0, 1, 1).place(2, 1, 0, 1, 1);

        let mut small = fixed(2, 20, 10);

        small.params = LayoutParams {
            alignment: Alignment::new(Align::End, Align::Start),
            margin: Margin::all(2),
            ..LayoutParams::default()
        };

        let children = [fixed(1, 100, 40), small];
        let hint = grid.measure(&children, size(0, 0));
        let rects = grid.arrange(&children, Rect::new(0, 0, 100, 54));

        assert_eq!(
            hint.preferred,
            size(100, 54),
            "the margin is part of the row"
        );
        assert_eq!(rects[1], Rect::new(78, 42, 20, 10));
    }

    #[test]
    fn placing_a_child_again_moves_it() {
        let mut grid = Grid::new().column_min(1, 5);

        grid.place(1, 0, 0, 1, 1).place(1, 0, 2, 1, 1);

        let rects = grid.arrange(&[fixed(1, 10, 10)], Rect::new(0, 0, 100, 100));

        assert_eq!(grid.cells.len(), 1);
        assert_eq!(
            rects[0].x, 5,
            "column 0 is empty; column 1 keeps its 5 pixels"
        );
    }

    #[test]
    fn unplaced_children_get_new_rows_below() {
        let mut grid = Grid::new();

        grid.place(1, 0, 0, 1, 2);

        let children = [fixed(1, 40, 10), fixed(2, 10, 15), fixed(3, 10, 5)];
        let rects = grid.arrange(&children, Rect::new(0, 0, 100, 100));

        assert_eq!(rects[1], Rect::new(0, 10, 10, 15));
        assert_eq!(rects[2], Rect::new(0, 25, 10, 5));
    }

    #[test]
    fn hidden_children_leave_their_tracks_empty() {
        let mut grid = Grid::new();

        grid.place(1, 0, 0, 1, 1).place(2, 0, 1, 1, 1);

        // Child 1 is hidden, so it is not passed in; its column has no width.
        let rects = grid.arrange(&[fixed(2, 10, 10)], Rect::new(0, 0, 100, 100));

        assert_eq!(rects, vec![Rect::new(0, 0, 10, 10)]);
    }

    #[test]
    fn zero_spans_count_as_one_and_huge_indices_are_fitted() {
        let mut grid = Grid::new().row_min(usize::MAX, 10);

        grid.place(1, 0, 0, 0, 0)
            .place(2, usize::MAX, usize::MAX, 9, 9);

        assert_eq!(grid.cells[0].row_span, 1);
        assert_eq!(grid.cells[0].column_span, 1);
        assert_eq!(grid.cells[1].row, MAX_TRACKS - 1);
        assert_eq!(grid.cells[1].column_span, 1);
        assert!(grid.rows.is_empty());

        let hint = grid.measure(&[fixed(1, 1, 1), fixed(2, 1, 1)], size(0, 0));

        assert_eq!(hint.preferred, size(2, 2));
    }

    #[test]
    fn an_empty_grid_measures_its_margins() {
        let grid = Grid::default().margins(Margin::all(4));

        assert_eq!(grid.measure(&[], size(0, 0)).preferred, size(8, 8));
        assert!(grid.arrange(&[], Rect::new(0, 0, 10, 10)).is_empty());
    }
}
