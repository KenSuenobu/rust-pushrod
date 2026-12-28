// Terminal View: the selection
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

//! What is selected in a terminal view, and the text that copying it gives.
//!
//! A selection runs from the place the button went down (the anchor) to where the pointer is
//! now, and grows by characters, words, or lines, as the press was a single, double, or triple
//! click.  Places are kept by line number, so a selection stays on its text while the screen
//! scrolls.

use super::grid::Grid;

/// The characters that end a word, besides spaces: what a double-click stops at.
const WORD_BREAKS: &str = ",|`\"'()[]{}<>;";

/// A cell of the grid, by the number of its line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Place {
    /// The line's number, as [`Grid::first_number`] counts.
    pub(crate) line: u64,
    /// The column.
    pub(crate) column: usize,
}

/// What a selection grows by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unit {
    /// Single cells: a drag.
    Character,
    /// Whole words: a double-click, and a drag after it.
    Word,
    /// Whole lines: a triple-click, and a drag after it.
    Line,
}

/// The selected cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Selection {
    /// What the selection grows by.
    pub(crate) unit: Unit,
    /// Where the selection started; it stays put as the selection is extended.
    pub(crate) anchor: Place,
    /// The end the pointer moves.
    pub(crate) active: Place,
}

impl Selection {
    /// Returns the first and last selected cells, whichever end was chosen first, grown to
    /// whole words or lines, and never splitting a wide character.
    ///
    /// # Arguments
    ///
    /// * `grid` - The grid the selection is in.
    ///
    /// # Returns
    ///
    /// The first and last cells, both included, or `None` once every selected line was dropped
    /// from the scrollback.
    pub(crate) fn range(&self, grid: &Grid) -> Option<(Place, Place)> {
        let (mut first, mut last) = if self.anchor <= self.active {
            (self.anchor, self.active)
        } else {
            (self.active, self.anchor)
        };
        let newest = grid.first_number() + grid.len() as u64 - 1;

        if last.line < grid.first_number() || first.line > newest {
            return None;
        }

        if first.line < grid.first_number() {
            first = Place {
                line: grid.first_number(),
                column: 0,
            };
        }

        if last.line > newest {
            last = Place {
                line: newest,
                column: usize::MAX,
            };
        }

        match self.unit {
            Unit::Character => {
                first.column = lead_column(grid, first);

                if grid
                    .numbered(last.line)
                    .is_some_and(|line| line.cell(last.column).is_wide())
                {
                    last.column += 1;
                }
            }
            Unit::Word => {
                first.column = word_at(grid, first).0;
                last.column = word_at(grid, last).1;
            }
            Unit::Line => {
                while first.line > grid.first_number()
                    && grid
                        .numbered(first.line - 1)
                        .is_some_and(|line| line.is_wrapped())
                {
                    first.line -= 1;
                }

                while last.line < newest
                    && grid
                        .numbered(last.line)
                        .is_some_and(|line| line.is_wrapped())
                {
                    last.line += 1;
                }

                first.column = 0;
                last.column = usize::MAX;
            }
        }

        Some((first, last))
    }

    /// Returns the selected text: what copying gives.  Lines are joined with a line break,
    /// except where the emulator wrapped one line into the next; the space after a line's text
    /// and the empty lines at the end are left out.
    ///
    /// # Arguments
    ///
    /// * `grid` - The grid the selection is in.
    ///
    /// # Returns
    ///
    /// The text, or `None` if the selected lines are gone.
    pub(crate) fn text(&self, grid: &Grid) -> Option<String> {
        let (first, last) = self.range(grid)?;
        let mut text = String::new();

        for number in first.line..=last.line {
            let Some(line) = grid.numbered(number) else {
                continue;
            };

            if let Some((from, to)) = columns_in(grid, first, last, number) {
                for column in from..=to {
                    line.cell(column).push_text(&mut text);
                }
            }

            if number < last.line && !line.is_wrapped() {
                text.push('\n');
            }
        }

        // Empty lines at the end of the selection add nothing worth pasting.
        text.truncate(text.trim_end_matches('\n').len());

        Some(text)
    }
}

/// Returns the selected columns of one line of a range: the part of the line that is drawn
/// inverted.  The space after a line's text is never selected.
///
/// # Arguments
///
/// * `grid` - The grid.
/// * `first` - The first selected cell.
/// * `last` - The last selected cell.
/// * `number` - The line's number.
///
/// # Returns
///
/// The first and last selected columns, both included, or `None` if the line has none.
pub(crate) fn columns_in(
    grid: &Grid,
    first: Place,
    last: Place,
    number: u64,
) -> Option<(usize, usize)> {
    if number < first.line || number > last.line {
        return None;
    }

    let end = grid.numbered(number)?.text_len().checked_sub(1)?;
    let from = if number == first.line {
        first.column
    } else {
        0
    };
    let to = if number == last.line {
        last.column.min(end)
    } else {
        end
    };

    (from <= to).then_some((from, to))
}

/// Returns the column a cell's character starts in: the one before, for the second half of a
/// wide character.
///
/// # Arguments
///
/// * `grid` - The grid.
/// * `place` - The cell.
///
/// # Returns
///
/// The column.
fn lead_column(grid: &Grid, place: Place) -> usize {
    let spacer = grid
        .numbered(place.line)
        .is_some_and(|line| line.cell(place.column).is_spacer());

    if spacer {
        place.column.saturating_sub(1)
    } else {
        place.column
    }
}

/// Returns the word a cell is in.  A word is a run of characters with no space and none of
/// `` , | ` " ' ( ) [ ] { } < > ; `` in it, so a path, a URL, or `name-1.0` is one word.  A cell
/// that is itself a space or one of those is a word of its own.
///
/// # Arguments
///
/// * `grid` - The grid.
/// * `place` - The cell.
///
/// # Returns
///
/// The first and last columns of the word, both included.
pub(crate) fn word_at(grid: &Grid, place: Place) -> (usize, usize) {
    let Some(line) = grid.numbered(place.line) else {
        return (place.column, place.column);
    };
    let breaks = |column: usize| {
        let cell = line.cell(column);

        !cell.is_spacer()
            && (cell.character().is_whitespace() || WORD_BREAKS.contains(cell.character()))
    };
    let column = lead_column(grid, place);
    let wide = usize::from(line.cell(column).is_wide());

    if column >= line.text_len() || breaks(column) {
        return (column, column + wide);
    }

    let mut first = column;
    let mut last = column + wide;

    while first > 0 && !breaks(first - 1) {
        first -= 1;
    }

    while last + 1 < line.text_len() && !breaks(last + 1) {
        last += 1;
    }

    (first, last)
}

#[cfg(test)]
mod tests {
    use super::super::grid::CellStyle;
    use super::*;

    /// Builds a grid of 20 columns whose rows hold the given texts.
    fn grid(rows: &[&str]) -> Grid {
        let mut grid = Grid::new(20, rows.len(), 100);

        for (row, text) in rows.iter().enumerate() {
            grid.put_text(row, 0, text, CellStyle::new());
        }

        grid
    }

    /// Returns the selected columns of a line.
    fn columns_of(selection: &Selection, grid: &Grid, number: u64) -> Option<(usize, usize)> {
        let (first, last) = selection.range(grid)?;

        columns_in(grid, first, last, number)
    }

    /// Selects from one cell to another.
    fn selection(unit: Unit, from: (u64, usize), to: (u64, usize)) -> Selection {
        Selection {
            unit,
            anchor: Place {
                line: from.0,
                column: from.1,
            },
            active: Place {
                line: to.0,
                column: to.1,
            },
        }
    }

    #[test]
    fn characters_are_copied_from_the_first_cell_to_the_last() {
        let grid = grid(&["hello world", "second line"]);
        let forward = selection(Unit::Character, (0, 6), (1, 5));
        let backward = selection(Unit::Character, (1, 5), (0, 6));

        assert_eq!(forward.text(&grid).as_deref(), Some("world\nsecond"));
        assert_eq!(backward.text(&grid), forward.text(&grid));
        assert_eq!(columns_of(&forward, &grid, 0), Some((6, 10)));
        assert_eq!(columns_of(&forward, &grid, 1), Some((0, 5)));
    }

    #[test]
    fn the_space_after_a_line_is_neither_selected_nor_copied() {
        let grid = grid(&["ab", "", "cd"]);
        let all = selection(Unit::Character, (0, 0), (2, 19));

        assert_eq!(all.text(&grid).as_deref(), Some("ab\n\ncd"));
        assert_eq!(columns_of(&all, &grid, 1), None);
        assert_eq!(columns_of(&all, &grid, 2), Some((0, 1)));
        assert_eq!(
            columns_of(&selection(Unit::Character, (0, 5), (0, 9)), &grid, 0),
            None
        );
    }

    #[test]
    fn a_double_click_takes_the_word_with_its_dashes_dots_and_slashes() {
        let grid = grid(&["see (src/main.rs:14) x"]);

        assert_eq!(word_at(&grid, Place { line: 0, column: 8 }), (5, 18));
        assert_eq!(word_at(&grid, Place { line: 0, column: 0 }), (0, 2));
        // A break is a word of its own.
        assert_eq!(word_at(&grid, Place { line: 0, column: 4 }), (4, 4));
        assert_eq!(word_at(&grid, Place { line: 0, column: 3 }), (3, 3));

        let word = selection(Unit::Word, (0, 8), (0, 8));

        assert_eq!(word.text(&grid).as_deref(), Some("src/main.rs:14"));

        // Dragging after a double-click adds whole words.
        let two = selection(Unit::Word, (0, 8), (0, 1));

        assert_eq!(two.text(&grid).as_deref(), Some("see (src/main.rs:14"));
    }

    #[test]
    fn a_triple_click_takes_the_line_and_the_lines_it_wraps_into() {
        let mut grid = grid(&["first", "a long comm", "and line", "last"]);

        assert_eq!(
            selection(Unit::Line, (1, 3), (1, 3)).text(&grid).as_deref(),
            Some("a long comm")
        );

        grid.set_wrapped(1, true);

        assert_eq!(
            selection(Unit::Line, (1, 3), (1, 3)).text(&grid).as_deref(),
            Some("a long command line")
        );
        assert_eq!(
            selection(Unit::Line, (2, 0), (2, 0)).text(&grid).as_deref(),
            Some("a long command line")
        );
        assert_eq!(
            selection(Unit::Line, (0, 2), (2, 1)).text(&grid).as_deref(),
            Some("first\na long command line")
        );
    }

    #[test]
    fn a_wide_character_is_selected_whole_and_copied_once() {
        let grid = grid(&["a語b"]);

        // Both of its columns select it.
        for column in [1, 2] {
            let one = selection(Unit::Character, (0, column), (0, column));

            assert_eq!(columns_of(&one, &grid, 0), Some((1, 2)), "{column}");
            assert_eq!(one.text(&grid).as_deref(), Some("語"), "{column}");
        }

        assert_eq!(
            selection(Unit::Word, (0, 2), (0, 2)).text(&grid).as_deref(),
            Some("a語b")
        );
    }

    #[test]
    fn combining_marks_are_copied_with_their_letter() {
        let grid = grid(&["cafe\u{301} ok"]);

        assert_eq!(
            selection(Unit::Character, (0, 3), (0, 3))
                .text(&grid)
                .as_deref(),
            Some("e\u{301}")
        );
        assert_eq!(
            selection(Unit::Word, (0, 0), (0, 0)).text(&grid).as_deref(),
            Some("cafe\u{301}")
        );
    }

    #[test]
    fn a_selection_follows_its_lines_into_the_scrollback_and_ends_when_they_are_dropped() {
        let mut grid = Grid::new(10, 2, 1);

        grid.put_text(0, 0, "one", CellStyle::new());
        grid.put_text(1, 0, "two", CellStyle::new());

        let both = selection(Unit::Line, (0, 0), (1, 0));

        grid.scroll_up(1);
        assert_eq!(both.text(&grid).as_deref(), Some("one\ntwo"));

        // The scrollback keeps one line: "one" goes.
        grid.scroll_up(1);
        assert_eq!(both.text(&grid).as_deref(), Some("two"));

        grid.scroll_up(1);
        assert_eq!(both.range(&grid), None);
    }
}
