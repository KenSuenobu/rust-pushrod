// Text Selection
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

//! The lines a selectable `Text` drew at its last paint, and the positions in them.
//!
//! Events carry no painter, so the widget records where every line and every character boundary
//! was drawn, and answers hit tests and copies from that record.

use pushrod::geometry::Point;
use pushrod::text::boundaries;

/// A position in the drawn lines: a line, and a `char` index within it (always a cluster
/// boundary).  Positions order from the top of the text to the bottom.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Pos {
    pub line: usize,
    pub col: usize,
}

/// One drawn line.
#[derive(Debug, Clone, Default)]
pub(crate) struct Line {
    /// The characters drawn.
    pub chars: Vec<char>,
    /// The `char` index of every cluster boundary, `0` first and `chars.len()` last.
    pub stops: Vec<usize>,
    /// The width in pixels of the text before each entry of `stops`.
    pub widths: Vec<u32>,
    /// The left edge of the text, in widget coordinates.
    pub x: i32,
    /// The top edge of the line, in widget coordinates.
    pub y: i32,
    /// What copying puts before this line: `"\n"` for a line break in the text, a space or
    /// nothing for a line the wrapping broke.
    pub joiner: &'static str,
}

impl Line {
    /// Records a line.
    ///
    /// # Arguments
    ///
    /// * `text` - The text drawn.
    /// * `x` - The left edge of the text.
    /// * `y` - The top edge of the line.
    /// * `joiner` - What copying puts before the line.
    /// * `measure` - Returns the width in pixels of a string in the font drawn.
    pub fn new(
        text: &str,
        x: i32,
        y: i32,
        joiner: &'static str,
        measure: &mut dyn FnMut(&str) -> u32,
    ) -> Self {
        let chars: Vec<char> = text.chars().collect();
        let stops = boundaries::cluster_boundaries(&chars);
        let widths = stops
            .iter()
            .map(|&n| measure(&chars[..n].iter().collect::<String>()))
            .collect();

        Self {
            chars,
            stops,
            widths,
            x,
            y,
            joiner,
        }
    }
}

/// The lines of the last paint.
#[derive(Debug, Clone, Default)]
pub(crate) struct Layout {
    pub lines: Vec<Line>,
    pub line_height: u32,
}

impl Layout {
    /// Finds the position nearest a point; above the text it is the start, below it the end.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, in widget coordinates.
    ///
    /// # Returns
    ///
    /// The position, or `None` before anything was drawn.
    pub fn position_at(&self, at: Point) -> Option<Pos> {
        let first = self.lines.first()?;
        let row = ((at.y - first.y).max(0) as usize / self.line_height.max(1) as usize)
            .min(self.lines.len() - 1);
        let line = &self.lines[row];
        let x = (at.x - line.x).max(0) as u32;
        let nearest = line
            .widths
            .iter()
            .enumerate()
            .min_by_key(|(_, w)| w.abs_diff(x))
            .map_or(0, |(i, _)| i);

        Some(Pos {
            line: row,
            col: line.stops[nearest],
        })
    }

    /// Returns the word around a position.
    ///
    /// # Arguments
    ///
    /// * `at` - A position in the lines.
    ///
    /// # Returns
    ///
    /// The start and end of the word.
    pub fn word_at(&self, at: Pos) -> (Pos, Pos) {
        let chars = &self.lines[at.line].chars;
        let start = if at.col == 0 {
            0
        } else {
            boundaries::word_before(
                chars,
                boundaries::next_boundary(chars, at.col).min(chars.len()),
            )
            .min(at.col)
        };
        let end = boundaries::word_after(chars, start).max(at.col);

        (
            Pos {
                line: at.line,
                col: start,
            },
            Pos {
                line: at.line,
                col: end,
            },
        )
    }

    /// Returns the whole line of a position.
    ///
    /// # Arguments
    ///
    /// * `at` - A position in the lines.
    ///
    /// # Returns
    ///
    /// The start and end of the line.
    pub fn line_at(&self, at: Pos) -> (Pos, Pos) {
        (
            Pos {
                line: at.line,
                col: 0,
            },
            Pos {
                line: at.line,
                col: self.lines[at.line].chars.len(),
            },
        )
    }

    /// Returns all the text.
    ///
    /// # Returns
    ///
    /// The first and last positions, or `None` before anything was drawn.
    pub fn all(&self) -> Option<(Pos, Pos)> {
        let last = self.lines.len().checked_sub(1)?;

        Some((
            Pos::default(),
            Pos {
                line: last,
                col: self.lines[last].chars.len(),
            },
        ))
    }

    /// Returns the text between two positions, as it copies.
    ///
    /// # Arguments
    ///
    /// * `from` - The start; must not come after `to`.
    /// * `to` - The end.
    ///
    /// # Returns
    ///
    /// The text, with `\n` where the text has a line break.
    pub fn text(&self, from: Pos, to: Pos) -> String {
        let mut text = String::new();

        for (index, line) in self
            .lines
            .iter()
            .enumerate()
            .take(to.line + 1)
            .skip(from.line)
        {
            let start = if index == from.line { from.col } else { 0 };
            let end = if index == to.line {
                to.col.min(line.chars.len())
            } else {
                line.chars.len()
            };

            if index > from.line {
                text.push_str(line.joiner);
            }

            if start < end {
                text.extend(&line.chars[start..end]);
            }
        }

        text
    }
}
