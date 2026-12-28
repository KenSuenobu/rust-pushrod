// Charts: drawing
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

//! What the charts draw with: the markers and fills that tell series apart without color, lines
//! two pixels wide, and the table of values.

use pushrod::appearance::StateStyle;
use pushrod::color::Color;
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, point};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};

/// The color of the axis labels.
pub(super) const LABEL: Color = Color::RGB(90, 90, 90);

/// The color of the gridlines.
pub(super) const GRID: Color = Color::RGB(200, 200, 200);

/// The font size of the axis labels.
pub(super) const AXIS_FONT: u16 = 11;

/// The font size of the legend and the table.
pub(super) const LEGEND_FONT: u16 = 12;

/// The side of a legend's swatch.
pub(super) const SWATCH: u32 = 14;

/// The height of a row of the table.
const TABLE_ROW: u32 = 18;

/// The space around the table.
const TABLE_MARGIN: u32 = 8;

/// How much of a [`Fill::Dark`] is ink, of 255: black on white gives the mockup's dark gray.
const DARK_INK: i32 = 165;

/// How much of a [`Fill::Light`] is ink, of 255: black on white gives the mockup's light gray.
const LIGHT_INK: i32 = 55;

/// The shape drawn on each point of a line, so that two lines can be told apart without color.
///
/// A chart gives each line the next marker in the order they are listed here, starting again
/// after the last; [`LineSeries::marker`](super::LineSeries::marker) chooses one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Marker {
    /// A filled dot.
    #[default]
    Dot,
    /// The outline of a square.
    HollowSquare,
    /// A filled diamond.
    Diamond,
    /// The outline of a dot.
    HollowDot,
    /// A filled square.
    Square,
    /// The outline of a diamond.
    HollowDiamond,
}

impl Marker {
    /// Every marker, in the order a chart hands them out.
    const ALL: [Marker; 6] = [
        Marker::Dot,
        Marker::HollowSquare,
        Marker::Diamond,
        Marker::HollowDot,
        Marker::Square,
        Marker::HollowDiamond,
    ];

    /// Returns the marker a chart gives one of its lines.
    ///
    /// # Arguments
    ///
    /// * `index` - How many lines the chart has before it.
    ///
    /// # Returns
    ///
    /// The marker: each of the six in turn, then the first again.
    pub(super) fn for_series(index: usize) -> Self {
        Self::ALL[index % Self::ALL.len()]
    }

    /// Returns half the width of each of the marker's seven rows, less the middle pixel, and
    /// whether its inside is paper.
    fn rows(self) -> ([i32; 7], bool) {
        match self {
            Marker::Dot => ([1, 2, 3, 3, 3, 2, 1], false),
            Marker::HollowDot => ([1, 2, 3, 3, 3, 2, 1], true),
            Marker::Square => ([3; 7], false),
            Marker::HollowSquare => ([3; 7], true),
            Marker::Diamond => ([0, 1, 2, 3, 2, 1, 0], false),
            Marker::HollowDiamond => ([0, 1, 2, 3, 2, 1, 0], true),
        }
    }

    /// Draws the marker, seven pixels across.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `at` - The marker's center.
    /// * `ink` - The color of the marker.
    /// * `paper` - The color inside a hollow marker.
    pub(super) fn paint(self, p: &mut dyn Painter, at: Point, ink: Color, paper: Color) {
        let (rows, hollow) = self.rows();

        for (row, half) in rows.into_iter().enumerate() {
            let y = at.y - 3 + row as i32;

            p.fill_rect(Rect::new(at.x - half, y, (half * 2 + 1) as u32, 1), ink);

            // The inside leaves an outline one pixel wide: the top and bottom rows, and a pixel
            // at each end of the others.
            let inside = half - 1;

            if hollow && inside >= 0 && (1..=5).contains(&row) {
                let width = (inside * 2 + 1) as u32;

                p.fill_rect(Rect::new(at.x - inside, y, width, 1), paper);
            }
        }
    }
}

/// How a bar, an area, or a slice is filled, so that two can be told apart without color.
///
/// A chart gives each bar series, each area, and each slice a different fill;
/// [`BarSeries::fill`](super::BarSeries::fill) and [`AreaSeries::fill`](super::AreaSeries::fill)
/// choose one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Fill {
    /// The series' color: black, unless it was given one.
    #[default]
    Solid,
    /// The color at about two thirds of its strength: dark gray for black.
    Dark,
    /// The color at about a fifth of its strength: light gray for black.
    Light,
    /// A checkerboard of the color and white.
    Dithered,
    /// White, with an outline in the color.
    Hollow,
}

impl Fill {
    /// Returns the fill a chart gives one of its bar series.
    ///
    /// # Arguments
    ///
    /// * `index` - How many bar series the chart has before it.
    ///
    /// # Returns
    ///
    /// The fill: dark, then hollow, as in the mockup, then the other three.
    pub(super) fn for_bars(index: usize) -> Self {
        const ORDER: [Fill; 5] = [
            Fill::Dark,
            Fill::Hollow,
            Fill::Solid,
            Fill::Light,
            Fill::Dithered,
        ];

        ORDER[index % ORDER.len()]
    }

    /// Returns the fill a chart gives one of its areas.
    ///
    /// # Arguments
    ///
    /// * `index` - How many areas the chart has before it.
    ///
    /// # Returns
    ///
    /// The fill: the lightest first, since a later area is drawn over an earlier one.
    pub(super) fn for_areas(index: usize) -> Self {
        const ORDER: [Fill; 5] = [
            Fill::Light,
            Fill::Dithered,
            Fill::Dark,
            Fill::Hollow,
            Fill::Solid,
        ];

        ORDER[index % ORDER.len()]
    }

    /// Returns the fill of one slice of a donut.
    ///
    /// # Arguments
    ///
    /// * `index` - How many slices come before it.
    /// * `count` - How many slices there are.
    ///
    /// # Returns
    ///
    /// The fill: solid, dark, then light, as in the mockup, and never the fill of the slice
    /// beside it.
    pub(super) fn for_slices(index: usize, count: usize) -> Self {
        const ORDER: [Fill; 4] = [Fill::Solid, Fill::Dark, Fill::Light, Fill::Dithered];

        // The last slice touches the first, which is solid.
        if index > 0 && index + 1 == count && index.is_multiple_of(ORDER.len()) {
            return Fill::Dark;
        }

        ORDER[index % ORDER.len()]
    }

    /// Fills a rectangle, without an outline.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `bounds` - The rectangle.
    /// * `ink` - The series' color.
    /// * `paper` - The color behind the chart.
    pub(super) fn paint(self, p: &mut dyn Painter, bounds: Rect, ink: Color, paper: Color) {
        if bounds.w == 0 || bounds.h == 0 {
            return;
        }

        match self {
            Fill::Solid => p.fill_rect(bounds, ink),
            Fill::Dark => p.fill_rect(bounds, mix(ink, paper, DARK_INK)),
            Fill::Light => p.fill_rect(bounds, mix(ink, paper, LIGHT_INK)),
            Fill::Hollow => p.fill_rect(bounds, paper),
            // Every rectangle follows one checkerboard, so those side by side fit together.
            Fill::Dithered if (bounds.x + bounds.y).rem_euclid(2) == 0 => {
                p.dither(bounds, ink, paper);
            }
            Fill::Dithered => p.dither(bounds, paper, ink),
        }
    }
}

/// Mixes ink into paper.
///
/// # Arguments
///
/// * `ink` - The color mixed in.
/// * `paper` - The color it is mixed into.
/// * `strength` - How much of the result is ink, from 0 to 255.
fn mix(ink: Color, paper: Color, strength: i32) -> Color {
    let channel = |ink: u8, paper: u8| {
        let (ink, paper) = (i32::from(ink), i32::from(paper));

        (paper + (ink - paper) * strength / 255).clamp(0, 255) as u8
    };

    Color::RGB(
        channel(ink.r, paper.r),
        channel(ink.g, paper.g),
        channel(ink.b, paper.b),
    )
}

/// Draws a line two pixels wide, as the mockup's are.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `from` - The start point.
/// * `to` - The end point.
/// * `color` - The line color.
pub(super) fn thick_line(p: &mut dyn Painter, from: Point, to: Point, color: Color) {
    let flat = (to.x - from.x).abs() >= (to.y - from.y).abs();
    let (dx, dy) = if flat { (0, 1) } else { (1, 0) };

    p.line(from, to, color);
    p.line(
        point(from.x + dx, from.y + dy),
        point(to.x + dx, to.y + dy),
        color,
    );
}

/// Draws a legend's swatch: a filled square with an outline.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `at` - The swatch's upper left-hand corner.
/// * `fill` - The fill of the series or slice.
/// * `ink` - Its color.
/// * `paper` - The color behind the chart.
pub(super) fn swatch(p: &mut dyn Painter, at: Point, fill: Fill, ink: Color, paper: Color) {
    let bounds = Rect::new(at.x, at.y, SWATCH, SWATCH);

    fill.paint(p, bounds, ink, paper);
    p.rect(bounds, ink);
}

/// Returns the style of a chart's text.
///
/// # Arguments
///
/// * `appearance` - The widget's style, whose font is used when it has one.
/// * `size` - The font size otherwise.
/// * `color` - The text color.
/// * `justify` - Where the text goes in its rectangle.
///
/// # Returns
///
/// The style.
pub(super) fn text_style(
    appearance: &StateStyle,
    size: u16,
    color: Color,
    justify: TextJustify,
) -> TextStyle {
    let font = appearance.font.as_ref().map_or_else(
        || Font::default().with_size(size),
        |style| style.font.clone(),
    );

    TextStyle::new(font, color, justify)
}

/// Draws a chart's values as a table: a row of headings over a rule, then one row for each
/// category or slice.  Rows that do not fit are left out, and the last line says how many.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `bounds` - The chart's area.
/// * `appearance` - The widget's style, for the font.
/// * `ink` - The color of the text and the rule.
/// * `headings` - The heading of each column; the first column holds the row's name.
/// * `rows` - How many rows there are.
/// * `row` - Returns a row's cells, one for each column; asked only for the rows drawn.
pub(super) fn table(
    p: &mut dyn Painter,
    bounds: Rect,
    appearance: &StateStyle,
    ink: Color,
    headings: &[String],
    rows: usize,
    row: &dyn Fn(usize) -> Vec<String>,
) {
    let inner_w = bounds.w.saturating_sub(TABLE_MARGIN * 2);
    let inner_h = bounds.h.saturating_sub(TABLE_MARGIN * 2);
    let lines = (inner_h / TABLE_ROW) as usize;

    if headings.is_empty() || inner_w < headings.len() as u32 || lines < 2 {
        return;
    }

    let width = inner_w / headings.len() as u32;
    let left = bounds.x + TABLE_MARGIN as i32;
    let top = bounds.y + TABLE_MARGIN as i32;
    let cell = |p: &mut dyn Painter, line: usize, column: usize, text: &str, color: Color| {
        let justify = if column == 0 {
            TextJustify::Left
        } else {
            TextJustify::Right
        };
        let style = text_style(appearance, LEGEND_FONT, color, justify);
        let area = Rect::new(
            left + (width * column as u32) as i32,
            top + (TABLE_ROW * line as u32) as i32,
            width.saturating_sub(6),
            TABLE_ROW,
        );

        paint::text(p, area, &style, color, text, Truncate::End);
    };

    for (column, heading) in headings.iter().enumerate() {
        cell(p, 0, column, heading, ink);
    }

    p.fill_rect(Rect::new(left, top + TABLE_ROW as i32 - 1, inner_w, 1), ink);

    // The last line is kept for the count of the rows left out.
    let shown = if rows < lines { rows } else { lines - 2 };

    for line in 0..shown {
        for (column, text) in row(line).iter().take(headings.len()).enumerate() {
            cell(p, line + 1, column, text, ink);
        }
    }

    if shown < rows {
        let more = format!("and {} more", rows - shown);

        cell(p, shown + 1, 0, &more, LABEL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pushrod::backend::headless::{PaintCall, RecordingPainter};

    /// Returns the pixels a marker draws in ink and in paper.
    fn pixels(marker: Marker) -> (u32, u32) {
        let mut painter = RecordingPainter::default();

        marker.paint(&mut painter, point(10, 10), Color::BLACK, Color::WHITE);
        painter
            .calls
            .iter()
            .fold((0, 0), |(ink, paper), call| match call {
                PaintCall::FillRect(area, color) if *color == Color::BLACK => (ink + area.w, paper),
                PaintCall::FillRect(area, _) => (ink, paper + area.w),
                _ => (ink, paper),
            })
    }

    #[test]
    fn a_hollow_marker_is_the_filled_one_with_paper_inside() {
        assert_eq!(pixels(Marker::Square), (49, 0));
        assert_eq!(pixels(Marker::HollowSquare), (49, 25));
        assert_eq!(pixels(Marker::Dot), (37, 0));
        assert_eq!(pixels(Marker::HollowDot).1, 21);
        assert_eq!(pixels(Marker::Diamond), (25, 0));
        assert_eq!(pixels(Marker::HollowDiamond).1, 13);
    }

    #[test]
    fn the_first_markers_and_fills_are_the_mockups() {
        assert_eq!(Marker::for_series(0), Marker::Dot);
        assert_eq!(Marker::for_series(1), Marker::HollowSquare);
        assert_eq!(Marker::for_series(6), Marker::Dot);
        assert_eq!(Fill::for_bars(0), Fill::Dark);
        assert_eq!(Fill::for_bars(1), Fill::Hollow);
        assert_eq!(
            [0, 1, 2].map(|i| Fill::for_slices(i, 3)),
            [Fill::Solid, Fill::Dark, Fill::Light]
        );
    }

    #[test]
    fn the_last_slice_never_has_the_fill_of_the_first() {
        for count in 2..12 {
            let fills: Vec<Fill> = (0..count).map(|i| Fill::for_slices(i, count)).collect();

            for (i, fill) in fills.iter().enumerate() {
                assert_ne!(*fill, fills[(i + 1) % count], "{count} slices, slice {i}");
            }
        }
    }

    #[test]
    fn dark_and_light_are_the_mockups_grays() {
        assert_eq!(mix(Color::BLACK, Color::WHITE, DARK_INK), LABEL);
        assert_eq!(mix(Color::BLACK, Color::WHITE, LIGHT_INK), GRID);
    }

    #[test]
    fn dithered_rectangles_side_by_side_share_one_checkerboard() {
        let mut painter = RecordingPainter::default();

        Fill::Dithered.paint(
            &mut painter,
            Rect::new(4, 0, 1, 3),
            Color::BLACK,
            Color::WHITE,
        );
        Fill::Dithered.paint(
            &mut painter,
            Rect::new(5, 0, 1, 3),
            Color::BLACK,
            Color::WHITE,
        );

        assert_eq!(
            painter.calls,
            [
                PaintCall::Dither(Rect::new(4, 0, 1, 3), Color::BLACK, Color::WHITE),
                PaintCall::Dither(Rect::new(5, 0, 1, 3), Color::WHITE, Color::BLACK),
            ]
        );
    }
}
