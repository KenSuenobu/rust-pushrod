// TextArea line wrapping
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

//! Line wrapping for [`TextArea`](super::TextArea).
//!
//! Each line of the text (a paragraph, ended by a line break) is split into *rows* that fit the
//! width of the text area.  [`wrap_line`] does the splitting for one line; [`Wrap`] keeps the rows
//! of every line, so a paint rewraps only the lines that changed since the last one, and turns a
//! row number (counted from the top of the whole text) into a line and back.

use pushrod::paint::TextStyle;
use pushrod::text::boundaries;
use std::ops::RangeInclusive;

/// Splits one line into rows no wider than `width`, breaking after a space where it can.
///
/// * A row ends after the last space that fits; spaces that do not fit hang at the end of the
///   row, so the next row never starts with a space.
/// * A word longer than a whole row is broken at the last character (cluster) that fits.
/// * Every row holds at least one character (cluster), even when it is wider than `width`.
///
/// # Arguments
///
/// * `chars` - The line, without its line break.
/// * `width` - The room for one row, in pixels.  `0` means no wrapping.
/// * `measure` - Returns the width of some characters, in pixels.
///
/// # Returns
///
/// Where each row starts, in `char`s from the start of the line: always `0` first, then one
/// entry for each row after the first.
pub fn wrap_line(
    chars: &[char],
    width: u32,
    measure: &mut dyn FnMut(&[char]) -> u32,
) -> Vec<usize> {
    let len = chars.len();
    let mut starts = vec![0];

    if len == 0 || width == 0 {
        return starts;
    }

    let mut start = 0;

    while measure(&chars[start..]) > width {
        // The most characters from `start` that fit: `lo` always fits, `hi` never does.
        let (mut lo, mut hi) = (start, len);

        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;

            if measure(&chars[start..mid]) <= width {
                lo = mid;
            } else {
                hi = mid;
            }
        }

        let fit = lo;
        let end = if chars[fit].is_whitespace() {
            // The first character that does not fit is a space: hang the spaces on this row.
            let mut end = fit;

            while end < len && chars[end].is_whitespace() {
                end += 1;
            }

            end
        } else {
            match (start + 1..=fit)
                .rev()
                .find(|&p| chars[p - 1].is_whitespace())
            {
                Some(after_space) => after_space,
                None => boundaries::floor_boundary(chars, fit),
            }
        };
        let end = if end <= start {
            boundaries::next_boundary(chars, start)
        } else {
            end
        };

        if end >= len {
            break;
        }

        starts.push(end);
        start = end;
    }

    starts
}

/// Returns which row of a line holds a column.
///
/// # Arguments
///
/// * `starts` - Where the line's rows start, as [`wrap_line`] returns them.
/// * `column` - A position in the line, in `char`s.
///
/// # Returns
///
/// The row, counted from the line's first row.  A column where a row starts belongs to that
/// row, not to the end of the one before.
pub fn row_in_line(starts: &[usize], column: usize) -> usize {
    starts.partition_point(|&s| s <= column).saturating_sub(1)
}

/// The rows of every line, kept from paint to paint.
///
/// A line whose rows are not known yet (it changed, or nothing was painted yet) counts as one
/// row until the next paint wraps it.
#[derive(Debug, Default)]
pub struct Wrap {
    /// The font and width the rows were made for; a change rewraps everything.
    key: Option<(TextStyle, u32)>,
    /// Where each line's rows start; `None` for a line not wrapped yet.
    lines: Vec<Option<Vec<usize>>>,
    /// The first row of each line, and the row count at the end.
    first: Vec<usize>,
    /// Whether `first` must be counted again.
    stale: bool,
}

/// The rows of a line that has not been wrapped yet: one row.
const ONE_ROW: &[usize] = &[0];

impl Wrap {
    /// Creates the rows for text of `count` lines, none wrapped yet.
    ///
    /// # Arguments
    ///
    /// * `count` - How many lines the text has.
    ///
    /// # Returns
    ///
    /// The new `Wrap`.
    pub fn new(count: usize) -> Self {
        Self {
            key: None,
            lines: vec![None; count],
            first: Vec::new(),
            stale: true,
        }
    }

    /// Forgets every line's rows, for text that now has `count` lines.
    ///
    /// # Arguments
    ///
    /// * `count` - How many lines the text has.
    pub fn reset(&mut self, count: usize) {
        self.lines = vec![None; count];
        self.stale = true;
    }

    /// Notes that some lines were replaced by others.
    ///
    /// # Arguments
    ///
    /// * `replaced` - The lines that were replaced.
    /// * `count` - How many lines took their place.
    pub fn replaced(&mut self, replaced: RangeInclusive<usize>, count: usize) {
        let end = (*replaced.end() + 1).min(self.lines.len());
        let start = (*replaced.start()).min(end);

        self.lines
            .splice(start..end, std::iter::repeat_n(None, count));
        self.stale = true;
    }

    /// Wraps every line not wrapped yet; all of them when the font or the width changed.
    ///
    /// # Arguments
    ///
    /// * `style` - The font the text is drawn in.
    /// * `width` - The room for one row, in pixels.
    /// * `text` - The lines.
    /// * `measure` - Returns the width of some characters, in pixels.
    pub fn update(
        &mut self,
        style: &TextStyle,
        width: u32,
        text: &[Vec<char>],
        measure: &mut dyn FnMut(&[char]) -> u32,
    ) {
        let same = self
            .key
            .as_ref()
            .is_some_and(|(s, w)| *w == width && s == style);

        if !same || self.lines.len() != text.len() {
            self.key = Some((style.clone(), width));
            self.reset(text.len());
        }

        for (rows, line) in self.lines.iter_mut().zip(text) {
            if rows.is_none() {
                *rows = Some(wrap_line(line, width, measure));
                self.stale = true;
            }
        }
    }

    /// Returns where a line's rows start.
    ///
    /// # Arguments
    ///
    /// * `line` - The line.
    ///
    /// # Returns
    ///
    /// The starts, `0` first; just `[0]` for a line not wrapped yet.
    pub fn starts(&self, line: usize) -> &[usize] {
        self.lines
            .get(line)
            .and_then(Option::as_deref)
            .unwrap_or(ONE_ROW)
    }

    /// Counts the first row of each line again, if anything changed.
    fn count(&mut self) {
        if !self.stale && self.first.len() == self.lines.len() + 1 {
            return;
        }

        self.first.clear();
        self.first.reserve(self.lines.len() + 1);

        let mut row = 0;

        for rows in &self.lines {
            self.first.push(row);
            row += rows.as_ref().map_or(1, Vec::len);
        }

        self.first.push(row);
        self.stale = false;
    }

    /// Returns how many rows the whole text has.
    ///
    /// # Returns
    ///
    /// The row count; at least `1` for text of at least one line.
    pub fn total(&mut self) -> usize {
        self.count();
        self.first.last().copied().unwrap_or(0)
    }

    /// Returns the row a line starts on.
    ///
    /// # Arguments
    ///
    /// * `line` - The line.
    ///
    /// # Returns
    ///
    /// The row, counted from the top of the text.
    pub fn first_row(&mut self, line: usize) -> usize {
        self.count();
        self.first
            .get(line)
            .or(self.first.last())
            .copied()
            .unwrap_or(0)
    }

    /// Finds the line a row belongs to.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, counted from the top of the text; past the end counts as the last.
    ///
    /// # Returns
    ///
    /// The line, and the row within it.
    pub fn locate(&mut self, row: usize) -> (usize, usize) {
        self.count();

        let lines = self.lines.len();

        if lines == 0 {
            return (0, 0);
        }

        let line = self
            .first
            .partition_point(|&f| f <= row)
            .saturating_sub(1)
            .min(lines - 1);
        let rows = self.starts(line).len();

        (line, (row - self.first[line]).min(rows - 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pushrod::color::Color;
    use pushrod::font::Font;
    use pushrod::paint::TextJustify;

    /// Ten pixels per character.
    fn tens(chars: &[char]) -> u32 {
        chars.len() as u32 * 10
    }

    fn chars(text: &str) -> Vec<char> {
        text.chars().collect()
    }

    #[test]
    fn a_line_that_fits_is_one_row() {
        assert_eq!(wrap_line(&chars("short"), 100, &mut tens), vec![0]);
        assert_eq!(wrap_line(&[], 100, &mut tens), vec![0]);
    }

    #[test]
    fn rows_break_after_spaces() {
        // "one two three" at 8 characters a row: "one two " / "three".
        assert_eq!(
            wrap_line(&chars("one two three"), 80, &mut tens),
            vec![0, 8]
        );
    }

    #[test]
    fn spaces_that_do_not_fit_hang_at_the_end_of_the_row() {
        // "abcd    efgh" at 4 characters: the spaces stay on the first row.
        assert_eq!(wrap_line(&chars("abcd    efgh"), 40, &mut tens), vec![0, 8]);
    }

    #[test]
    fn a_long_word_breaks_where_it_must() {
        assert_eq!(
            wrap_line(&chars("abcdefghij"), 40, &mut tens),
            vec![0, 4, 8]
        );
    }

    #[test]
    fn every_row_holds_at_least_one_character() {
        assert_eq!(wrap_line(&chars("abc"), 5, &mut tens), vec![0, 1, 2]);
    }

    #[test]
    fn a_column_belongs_to_the_row_it_starts() {
        let starts = [0, 8, 14];

        assert_eq!(row_in_line(&starts, 0), 0);
        assert_eq!(row_in_line(&starts, 7), 0);
        assert_eq!(row_in_line(&starts, 8), 1);
        assert_eq!(row_in_line(&starts, 20), 2);
    }

    #[test]
    fn rows_are_counted_and_located() {
        let style = TextStyle::new(Font::default(), Color::BLACK, TextJustify::Left);
        let text = vec![chars("one two three"), chars(""), chars("abcdefghij")];
        let mut wrap = Wrap::new(text.len());

        assert_eq!(wrap.total(), 3, "unwrapped lines count as one row each");

        wrap.update(&style, 80, &text, &mut tens);

        assert_eq!(wrap.total(), 5);
        assert_eq!(wrap.first_row(1), 2);
        assert_eq!(wrap.locate(0), (0, 0));
        assert_eq!(wrap.locate(1), (0, 1));
        assert_eq!(wrap.locate(2), (1, 0));
        assert_eq!(wrap.locate(4), (2, 1));
        assert_eq!(wrap.locate(99), (2, 1));
    }

    #[test]
    fn only_changed_lines_are_wrapped_again() {
        let style = TextStyle::new(Font::default(), Color::BLACK, TextJustify::Left);
        let mut text = vec![chars("a"), chars("b"), chars("c")];
        let mut wrap = Wrap::new(text.len());
        let mut calls = 0;

        wrap.update(&style, 80, &text, &mut |c| {
            calls += 1;
            tens(c)
        });
        assert_eq!(calls, 3);

        text.splice(1..=1, [chars("x"), chars("y")]);
        wrap.replaced(1..=1, 2);
        calls = 0;
        wrap.update(&style, 80, &text, &mut |c| {
            calls += 1;
            tens(c)
        });

        assert_eq!(calls, 2);
        assert_eq!(wrap.total(), 4);

        // A new width wraps every line again.
        calls = 0;
        wrap.update(&style, 60, &text, &mut |c| {
            calls += 1;
            tens(c)
        });
        assert_eq!(calls, 4);
    }
}
