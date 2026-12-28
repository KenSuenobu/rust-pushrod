// Terminal View: drawing a line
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

//! Turns a line of cells into the few drawing calls that show it.
//!
//! A line of 200 cells is not 200 calls: neighboring cells with the same background become one
//! filled rectangle, neighboring letters with the same color and font become one piece of text,
//! and empty cells draw nothing.  The result, a [`LinePlan`], depends only on the line, the
//! selection and the cursor on it, and the view's colors, so the view keeps it until one of
//! those changes.

use pushrod::color::Color;

use super::grid::{CellAttributes, Line};

/// The bit of [`TextRun::face`] that asks for the bold font.
pub(crate) const FACE_BOLD: u8 = 1;

/// The bit of [`TextRun::face`] that asks for the italic font.
pub(crate) const FACE_ITALIC: u8 = 2;

/// Columns filled with one color, or underlined in one color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Band {
    /// The first column.
    pub(crate) column: usize,
    /// How many columns.
    pub(crate) columns: usize,
    /// The color.
    pub(crate) color: Color,
}

/// Text drawn in one call: neighboring letters of one color and font, or one cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TextRun {
    /// The first column.
    pub(crate) column: usize,
    /// How many columns the text takes.
    pub(crate) columns: usize,
    /// The text.
    pub(crate) text: String,
    /// The text's color.
    pub(crate) color: Color,
    /// The font: [`FACE_BOLD`] and [`FACE_ITALIC`], added together.
    pub(crate) face: u8,
}

/// The drawing calls that show one line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct LinePlan {
    /// The backgrounds that differ from the view's, drawn first.
    pub(crate) fills: Vec<Band>,
    /// The text, drawn over the backgrounds.
    pub(crate) texts: Vec<TextRun>,
    /// The underlines, drawn last.
    pub(crate) rules: Vec<Band>,
}

/// What, besides the line itself, decides how a line is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LineLook {
    /// The view's text color, for cells without one.
    pub(crate) foreground: Color,
    /// The view's background color, for cells without one.
    pub(crate) background: Color,
    /// The selected columns, first and last, both included; drawn inverted.
    pub(crate) selected: Option<(usize, usize)>,
    /// The column under a block cursor; drawn inverted.
    pub(crate) block: Option<usize>,
    /// Whether neighboring letters may be drawn as one piece of text: only when every
    /// character of the font is exactly one cell wide.
    pub(crate) joined: bool,
}

/// Returns the color halfway between two colors.
///
/// # Arguments
///
/// * `a` - One color.
/// * `b` - The other.
///
/// # Returns
///
/// The color in between, opaque.
fn halfway(a: Color, b: Color) -> Color {
    let mid = |x: u8, y: u8| ((u16::from(x) + u16::from(y)) / 2) as u8;

    Color::RGB(mid(a.r, b.r), mid(a.g, b.g), mid(a.b, b.b))
}

/// Adds columns to the last band if they continue it, or starts a new band.
///
/// # Arguments
///
/// * `bands` - The bands so far.
/// * `column` - The first column to add.
/// * `columns` - How many columns.
/// * `color` - Their color.
fn extend(bands: &mut Vec<Band>, column: usize, columns: usize, color: Color) {
    match bands.last_mut() {
        Some(last) if last.color == color && last.column + last.columns == column => {
            last.columns += columns;
        }
        _ => bands.push(Band {
            column,
            columns,
            color,
        }),
    }
}

/// Works out the drawing calls for a line.
///
/// # Arguments
///
/// * `line` - The line.
/// * `columns` - The width of the screen; cells past it are not drawn.
/// * `look` - The view's colors, and the selection and cursor on this line.
///
/// # Returns
///
/// The plan.
pub(crate) fn plan(line: &Line, columns: usize, look: LineLook) -> LinePlan {
    let mut plan = LinePlan::default();
    // The cells after the line's last are empty and plain: only a cursor there draws anything.
    let end = line
        .len()
        .max(look.block.map_or(0, |column| column + 1))
        .min(columns);
    // Whether the last text run may still grow, and the empty cells seen since it ended.
    let mut open = false;
    let mut gap = 0;
    let mut column = 0;

    while column < end {
        let cell = line.cell(column);

        // The second half of a wide character is drawn with the first.
        if cell.is_spacer() {
            column += 1;
            continue;
        }

        let span = if cell.is_wide() { 2 } else { 1 };
        let style = cell.get_style();
        let attributes = style.attributes;
        let mut foreground = style.foreground.unwrap_or(look.foreground);
        let mut background = style.background.unwrap_or(look.background);

        if attributes.contains(CellAttributes::INVERSE) {
            std::mem::swap(&mut foreground, &mut background);
        }

        if attributes.contains(CellAttributes::DIM) {
            foreground = halfway(foreground, background);
        }

        let selected = look
            .selected
            .is_some_and(|(first, last)| (first..=last).contains(&column));

        // A block cursor inside the selection shows as a cell that is not inverted.
        if selected != (look.block == Some(column)) {
            std::mem::swap(&mut foreground, &mut background);
        }

        if background != look.background {
            extend(&mut plan.fills, column, span, background);
        }

        if attributes.contains(CellAttributes::UNDERLINE) {
            extend(&mut plan.rules, column, span, foreground);
        }

        let face = u8::from(attributes.contains(CellAttributes::BOLD)) * FACE_BOLD
            + u8::from(attributes.contains(CellAttributes::ITALIC)) * FACE_ITALIC;

        if cell.is_blank() {
            gap += 1;
        } else if look.joined && span == 1 && cell.marks().is_empty() {
            match plan.texts.last_mut() {
                Some(run) if open && run.color == foreground && run.face == face => {
                    run.text.extend(std::iter::repeat_n(' ', gap));
                    run.text.push(cell.character());
                    run.columns += gap + 1;
                }
                _ => plan.texts.push(TextRun {
                    column,
                    columns: 1,
                    text: cell.character().to_string(),
                    color: foreground,
                    face,
                }),
            }

            open = true;
            gap = 0;
        } else {
            plan.texts.push(TextRun {
                column,
                columns: span,
                text: cell.text(),
                color: foreground,
                face,
            });
            open = false;
            gap = 0;
        }

        column += span;
    }

    plan
}

#[cfg(test)]
mod tests {
    use super::super::grid::{Cell, CellStyle, Grid};
    use super::*;

    /// The look of a plain white view with nothing selected.
    const PLAIN: LineLook = LineLook {
        foreground: Color::BLACK,
        background: Color::WHITE,
        selected: None,
        block: None,
        joined: true,
    };

    /// Builds a one-row grid of 40 columns.
    fn grid() -> Grid {
        Grid::new(40, 1, 0)
    }

    /// Returns the texts of a plan, with the column each starts in.
    fn texts(plan: &LinePlan) -> Vec<(usize, &str)> {
        plan.texts
            .iter()
            .map(|run| (run.column, run.text.as_str()))
            .collect()
    }

    #[test]
    fn plain_text_is_one_run_and_an_empty_line_draws_nothing() {
        let mut grid = grid();

        assert_eq!(plan(grid.row(0).unwrap(), 40, PLAIN), LinePlan::default());

        grid.put_text(0, 2, "cargo build  --release", CellStyle::new());

        let drawn = plan(grid.row(0).unwrap(), 40, PLAIN);

        assert_eq!(texts(&drawn), [(2, "cargo build  --release")]);
        assert_eq!(drawn.texts[0].columns, 22);
        assert!(drawn.fills.is_empty());
        assert!(drawn.rules.is_empty());
    }

    #[test]
    fn a_change_of_color_or_font_starts_a_new_run() {
        let mut grid = grid();
        let green = CellStyle::new().foreground(Color::GREEN);
        let bold = CellStyle::new().attributes(CellAttributes::BOLD | CellAttributes::ITALIC);

        grid.put_text(0, 0, "ok ", green);
        grid.put_text(0, 3, "then", CellStyle::new());
        grid.put_text(0, 7, "LOUD", bold);

        let drawn = plan(grid.row(0).unwrap(), 40, PLAIN);

        assert_eq!(texts(&drawn), [(0, "ok"), (3, "then"), (7, "LOUD")]);
        assert_eq!(drawn.texts[0].color, Color::GREEN);
        assert_eq!(drawn.texts[2].face, FACE_BOLD + FACE_ITALIC);
    }

    #[test]
    fn without_joining_every_letter_is_its_own_text() {
        let mut grid = grid();

        grid.put_text(0, 0, "a b", CellStyle::new());

        let look = LineLook {
            joined: false,
            ..PLAIN
        };

        assert_eq!(
            texts(&plan(grid.row(0).unwrap(), 40, look)),
            [(0, "a"), (2, "b")]
        );
    }

    #[test]
    fn wide_characters_and_marked_letters_are_drawn_alone_in_their_cells() {
        let mut grid = grid();

        grid.put_text(0, 0, "a語be\u{301}c", CellStyle::new());

        let drawn = plan(grid.row(0).unwrap(), 40, PLAIN);

        assert_eq!(
            texts(&drawn),
            [(0, "a"), (1, "語"), (3, "b"), (4, "e\u{301}"), (5, "c")]
        );
        assert_eq!(drawn.texts[1].columns, 2);
        assert_eq!(drawn.texts[3].columns, 1);
    }

    #[test]
    fn backgrounds_and_underlines_join_across_cells() {
        let mut grid = grid();
        let marked = CellStyle::new()
            .background(Color::YELLOW)
            .attributes(CellAttributes::UNDERLINE);

        grid.put_text(0, 1, "a 語", marked);

        let drawn = plan(grid.row(0).unwrap(), 40, PLAIN);
        let band = |color| Band {
            column: 1,
            columns: 4,
            color,
        };

        assert_eq!(drawn.fills, [band(Color::YELLOW)]);
        assert_eq!(drawn.rules, [band(Color::BLACK)]);
    }

    #[test]
    fn inverse_swaps_the_colors_and_dim_fades_the_text() {
        let mut grid = grid();

        grid.set_cell(
            0,
            0,
            Cell::new('x').style(CellStyle::new().attributes(CellAttributes::INVERSE)),
        );
        grid.set_cell(
            0,
            2,
            Cell::new('y').style(CellStyle::new().attributes(CellAttributes::DIM)),
        );

        let drawn = plan(grid.row(0).unwrap(), 40, PLAIN);

        assert_eq!(drawn.texts[0].color, Color::WHITE);
        assert_eq!(drawn.fills[0].color, Color::BLACK);
        assert_eq!(drawn.texts[1].color, Color::RGB(127, 127, 127));
    }

    #[test]
    fn the_selection_and_a_block_cursor_invert_their_cells() {
        let mut grid = grid();

        grid.put_text(0, 0, "abcdef", CellStyle::new());

        let look = LineLook {
            selected: Some((1, 3)),
            block: Some(8),
            ..PLAIN
        };
        let drawn = plan(grid.row(0).unwrap(), 40, look);

        assert_eq!(texts(&drawn), [(0, "a"), (1, "bcd"), (4, "ef")]);
        assert_eq!(drawn.texts[1].color, Color::WHITE);
        // The selection, and the cursor on an empty cell past the text.
        assert_eq!(
            drawn.fills,
            [
                Band {
                    column: 1,
                    columns: 3,
                    color: Color::BLACK
                },
                Band {
                    column: 8,
                    columns: 1,
                    color: Color::BLACK
                }
            ]
        );

        // A cursor inside the selection is the one cell that is not inverted.
        let inside = LineLook {
            selected: Some((1, 3)),
            block: Some(2),
            ..PLAIN
        };
        let drawn = plan(grid.row(0).unwrap(), 40, inside);

        assert_eq!(drawn.fills.len(), 2);
        assert_eq!(
            texts(&drawn),
            [(0, "a"), (1, "b"), (2, "c"), (3, "d"), (4, "ef")]
        );
        assert_eq!(drawn.texts[2].color, Color::BLACK);
    }

    #[test]
    fn cells_past_the_screen_are_not_drawn() {
        let mut grid = grid();

        grid.put_text(0, 0, "abcdef", CellStyle::new());

        assert_eq!(texts(&plan(grid.row(0).unwrap(), 3, PLAIN)), [(0, "abc")]);
    }
}
