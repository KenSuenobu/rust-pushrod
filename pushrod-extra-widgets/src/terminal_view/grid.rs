// Terminal View: the grid of cells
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

//! The cells a terminal view shows: the screen and, above it, the lines that scrolled off.
//!
//! The lines are one queue, oldest first; the screen is its last `rows` lines.  Scrolling the
//! screen up adds blank lines at the end, so the lines pushed off the top become scrollback
//! without being copied.  Each line carries a stamp that changes whenever the line does, which is
//! how the view knows the lines it has to draw again.

use std::collections::VecDeque;

use pushrod::color::Color;
use unicode_width::UnicodeWidthChar;

/// How a cell is drawn, besides its colors: any of [`CellAttributes::BOLD`],
/// [`CellAttributes::ITALIC`], [`CellAttributes::UNDERLINE`], [`CellAttributes::INVERSE`], and
/// [`CellAttributes::DIM`], combined with `|`.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::terminal_view::CellAttributes;
///
/// let attributes = CellAttributes::BOLD | CellAttributes::UNDERLINE;
///
/// assert!(attributes.contains(CellAttributes::BOLD));
/// assert!(!attributes.contains(CellAttributes::DIM));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct CellAttributes(u8);

impl CellAttributes {
    /// No attribute: plain text.
    pub const NONE: CellAttributes = CellAttributes(0);
    /// Bold text.
    pub const BOLD: CellAttributes = CellAttributes(1);
    /// Italic text.
    pub const ITALIC: CellAttributes = CellAttributes(1 << 1);
    /// A line under the cell, in the text's color.
    pub const UNDERLINE: CellAttributes = CellAttributes(1 << 2);
    /// The foreground and background colors change places.
    pub const INVERSE: CellAttributes = CellAttributes(1 << 3);
    /// Fainter text: the foreground color halfway to the background color.
    pub const DIM: CellAttributes = CellAttributes(1 << 4);

    /// Returns whether every attribute of `other` is set.
    ///
    /// # Arguments
    ///
    /// * `other` - The attributes to look for.
    ///
    /// # Returns
    ///
    /// `true` if all of them are set.
    pub const fn contains(self, other: CellAttributes) -> bool {
        self.0 & other.0 == other.0
    }
}

impl std::ops::BitOr for CellAttributes {
    type Output = CellAttributes;

    /// Combines two sets of attributes.
    ///
    /// # Arguments
    ///
    /// * `other` - The attributes to add.
    ///
    /// # Returns
    ///
    /// The attributes of both.
    fn bitor(self, other: CellAttributes) -> CellAttributes {
        CellAttributes(self.0 | other.0)
    }
}

/// The colors and attributes of a cell.  A color of `None` is the view's own: black text on
/// white, unless a style changes it.
///
/// # Examples
///
/// ```rust
/// use pushrod::color::Color;
/// use pushrod_extra_widgets::terminal_view::{CellAttributes, CellStyle};
///
/// let error = CellStyle::new()
///     .foreground(Color::ERROR)
///     .attributes(CellAttributes::BOLD | CellAttributes::INVERSE);
///
/// assert_eq!(error.foreground, Some(Color::ERROR));
/// assert_eq!(error.background, None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CellStyle {
    /// The text color; `None` for the view's.
    pub foreground: Option<Color>,
    /// The color behind the text; `None` for the view's.
    pub background: Option<Color>,
    /// Bold, italic, underline, inverse, and dim.
    pub attributes: CellAttributes,
}

impl CellStyle {
    /// Creates the plain style: the view's colors and no attribute.
    ///
    /// # Returns
    ///
    /// The style.
    pub const fn new() -> Self {
        Self {
            foreground: None,
            background: None,
            attributes: CellAttributes::NONE,
        }
    }

    /// Sets the text color.
    ///
    /// # Arguments
    ///
    /// * `color` - The color.
    ///
    /// # Returns
    ///
    /// The style, for chaining.
    #[must_use]
    pub const fn foreground(mut self, color: Color) -> Self {
        self.foreground = Some(color);
        self
    }

    /// Sets the color behind the text.
    ///
    /// # Arguments
    ///
    /// * `color` - The color.
    ///
    /// # Returns
    ///
    /// The style, for chaining.
    #[must_use]
    pub const fn background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Sets the attributes, replacing the ones the style had.
    ///
    /// # Arguments
    ///
    /// * `attributes` - The attributes, combined with `|`.
    ///
    /// # Returns
    ///
    /// The style, for chaining.
    #[must_use]
    pub const fn attributes(mut self, attributes: CellAttributes) -> Self {
        self.attributes = attributes;
        self
    }
}

/// How many columns a cell takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Span {
    /// The second column of a wide character: it draws nothing of its own.
    Spacer,
    /// One column.
    Narrow,
    /// Two columns: a wide character, such as a CJK ideograph.
    Wide,
}

/// One cell of the grid: a character, the combining marks on it, and its style.
///
/// A wide character (a CJK ideograph, a full-width form, most emoji) takes two columns; the
/// view finds that out from the character, and an emulator that knows better says so with
/// [`Cell::wide`].
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::terminal_view::Cell;
///
/// let accented = Cell::new('e').with_mark('\u{301}');
///
/// assert_eq!(accented.text(), "e\u{301}");
/// assert!(!accented.is_wide());
/// assert!(Cell::new('語').is_wide());
/// assert!(Cell::blank().is_blank());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    /// The character; a space for an empty cell.
    character: char,
    /// The combining marks drawn on the character; `None` for none, which is nearly always.
    marks: Option<Box<str>>,
    /// The colors and attributes.
    style: CellStyle,
    /// The columns the cell takes.
    span: Span,
}

/// The cell of a column nothing was written to.
pub(crate) static BLANK: Cell = Cell::blank();

impl Cell {
    /// Creates a cell showing a character in the plain style.
    ///
    /// # Arguments
    ///
    /// * `character` - The character.  A control character becomes a space.
    ///
    /// # Returns
    ///
    /// The cell: two columns wide if the character is a wide one.
    pub fn new(character: char) -> Self {
        let (character, span) = match character.width() {
            None => (' ', Span::Narrow),
            Some(2) => (character, Span::Wide),
            Some(_) => (character, Span::Narrow),
        };

        Self {
            character,
            marks: None,
            style: CellStyle::new(),
            span,
        }
    }

    /// Creates an empty cell: a space in the plain style.
    ///
    /// # Returns
    ///
    /// The cell.
    pub const fn blank() -> Self {
        Self {
            character: ' ',
            marks: None,
            style: CellStyle::new(),
            span: Span::Narrow,
        }
    }

    /// Sets the cell's colors and attributes.
    ///
    /// # Arguments
    ///
    /// * `style` - The style.
    ///
    /// # Returns
    ///
    /// The cell, for chaining.
    #[must_use]
    pub fn style(mut self, style: CellStyle) -> Self {
        self.style = style;
        self
    }

    /// Adds a combining mark, drawn on the cell's character: an accent, a dakuten, a variation
    /// selector.
    ///
    /// # Arguments
    ///
    /// * `mark` - The mark.
    ///
    /// # Returns
    ///
    /// The cell, for chaining.
    #[must_use]
    pub fn with_mark(mut self, mark: char) -> Self {
        self.add_mark(mark);
        self
    }

    /// Sets whether the cell takes two columns, for an emulator whose width tables differ from
    /// the view's.
    ///
    /// # Arguments
    ///
    /// * `wide` - `true` for two columns.
    ///
    /// # Returns
    ///
    /// The cell, for chaining.
    #[must_use]
    pub fn wide(mut self, wide: bool) -> Self {
        self.span = if wide { Span::Wide } else { Span::Narrow };
        self
    }

    /// Returns the cell's character, without its marks.
    ///
    /// # Returns
    ///
    /// The character; a space for an empty cell and for the second column of a wide character.
    pub fn character(&self) -> char {
        self.character
    }

    /// Returns the combining marks on the character.
    ///
    /// # Returns
    ///
    /// The marks, in the order they were added; empty for none.
    pub fn marks(&self) -> &str {
        self.marks.as_deref().unwrap_or("")
    }

    /// Returns what the cell shows: its character, then its marks.
    ///
    /// # Returns
    ///
    /// The text; empty for the second column of a wide character.
    pub fn text(&self) -> String {
        let mut text = String::new();

        self.push_text(&mut text);
        text
    }

    /// Returns the cell's colors and attributes.
    ///
    /// # Returns
    ///
    /// The style.
    pub fn get_style(&self) -> CellStyle {
        self.style
    }

    /// Returns whether the cell takes two columns.
    ///
    /// # Returns
    ///
    /// `true` for a wide character.
    pub fn is_wide(&self) -> bool {
        self.span == Span::Wide
    }

    /// Returns whether the cell shows nothing: a space without marks, whatever its style.
    ///
    /// # Returns
    ///
    /// `true` for an empty cell.
    pub fn is_blank(&self) -> bool {
        self.character == ' ' && self.marks.is_none()
    }

    /// Returns whether the cell is the second column of a wide character.
    ///
    /// # Returns
    ///
    /// `true` for a spacer.
    pub(crate) fn is_spacer(&self) -> bool {
        self.span == Span::Spacer
    }

    /// Returns whether the cell is in the plain style and shows nothing, so that a line may end
    /// before it.
    ///
    /// # Returns
    ///
    /// `true` if dropping the cell changes nothing on screen.
    fn is_default(&self) -> bool {
        self.is_blank() && self.span == Span::Narrow && self.style == CellStyle::new()
    }

    /// Adds a combining mark to the cell.
    ///
    /// # Arguments
    ///
    /// * `mark` - The mark.
    fn add_mark(&mut self, mark: char) {
        let mut marks = String::from(self.marks());

        marks.push(mark);
        self.marks = Some(marks.into_boxed_str());
    }

    /// Appends what the cell shows to a text.
    ///
    /// # Arguments
    ///
    /// * `text` - The text to add to.
    pub(crate) fn push_text(&self, text: &mut String) {
        if self.span != Span::Spacer {
            text.push(self.character);
            text.push_str(self.marks());
        }
    }

    /// Creates the second column of a wide character, in the character's style.
    ///
    /// # Arguments
    ///
    /// * `style` - The wide character's style.
    ///
    /// # Returns
    ///
    /// The spacer.
    fn spacer(style: CellStyle) -> Self {
        Self {
            character: ' ',
            marks: None,
            style,
            span: Span::Spacer,
        }
    }
}

/// One line: its cells, and what the view needs to know about it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Line {
    /// The cells, from the first column on.  Columns past the end are empty.
    cells: Vec<Cell>,
    /// Whether the line goes on in the next one, so copying joins the two.
    wrapped: bool,
    /// Changes each time the line does.
    stamp: u64,
}

impl Line {
    /// Returns the cell of a column.
    ///
    /// # Arguments
    ///
    /// * `column` - The column.
    ///
    /// # Returns
    ///
    /// The cell; an empty one past the end of the line.
    pub(crate) fn cell(&self, column: usize) -> &Cell {
        self.cells.get(column).unwrap_or(&BLANK)
    }

    /// Returns how many cells the line holds; the columns after them are empty and plain.
    ///
    /// # Returns
    ///
    /// The count.
    pub(crate) fn len(&self) -> usize {
        self.cells.len()
    }

    /// Returns how many columns the line's text takes.
    ///
    /// # Returns
    ///
    /// The column after the last cell that shows something.
    pub(crate) fn text_len(&self) -> usize {
        self.cells
            .iter()
            .rposition(|cell| !cell.is_blank() || cell.is_spacer())
            .map_or(0, |last| last + 1)
    }

    /// Returns whether the line goes on in the next one.
    ///
    /// # Returns
    ///
    /// `true` for a line the emulator wrapped.
    pub(crate) fn is_wrapped(&self) -> bool {
        self.wrapped
    }

    /// Returns the line's stamp.
    ///
    /// # Returns
    ///
    /// A number no other line, and no earlier content of this line, has.
    pub(crate) fn stamp(&self) -> u64 {
        self.stamp
    }

    /// Drops the cells at the end of the line that show nothing and have the plain style.
    fn shrink(&mut self) {
        let keep = self
            .cells
            .iter()
            .rposition(|cell| !cell.is_default())
            .map_or(0, |last| last + 1);

        self.cells.truncate(keep);
        self.cells.shrink_to_fit();
    }
}

/// The screen and its scrollback.
#[derive(Debug)]
pub(crate) struct Grid {
    /// The width of the screen, in columns.
    columns: usize,
    /// The height of the screen, in rows.
    rows: usize,
    /// The scrollback, oldest first, then the screen's rows.  Never fewer than `rows`.
    lines: VecDeque<Line>,
    /// How many lines were dropped from the front since the grid was made.
    dropped: u64,
    /// The most lines kept above the screen.
    scrollback: usize,
    /// The last stamp given to a line.
    stamps: u64,
}

impl Grid {
    /// Creates a grid of empty cells.
    ///
    /// # Arguments
    ///
    /// * `columns` - The width, in columns (at least 1).
    /// * `rows` - The height, in rows (at least 1).
    /// * `scrollback` - The most lines kept above the screen.
    ///
    /// # Returns
    ///
    /// The grid.
    pub(crate) fn new(columns: usize, rows: usize, scrollback: usize) -> Self {
        let mut grid = Self {
            columns: columns.max(1),
            rows: 0,
            lines: VecDeque::new(),
            dropped: 0,
            scrollback,
            stamps: 0,
        };

        grid.resize(columns, rows);
        grid
    }

    /// Returns the width of the screen.
    ///
    /// # Returns
    ///
    /// The number of columns.
    pub(crate) fn columns(&self) -> usize {
        self.columns
    }

    /// Returns the height of the screen.
    ///
    /// # Returns
    ///
    /// The number of rows.
    pub(crate) fn rows(&self) -> usize {
        self.rows
    }

    /// Returns how many lines are kept: the scrollback and the screen.
    ///
    /// # Returns
    ///
    /// The count, at least the screen's rows.
    pub(crate) fn len(&self) -> usize {
        self.lines.len()
    }

    /// Returns how many lines are kept above the screen.
    ///
    /// # Returns
    ///
    /// The count.
    pub(crate) fn scrollback_len(&self) -> usize {
        self.lines.len() - self.rows
    }

    /// Returns the most lines kept above the screen.
    ///
    /// # Returns
    ///
    /// The limit.
    pub(crate) fn scrollback_limit(&self) -> usize {
        self.scrollback
    }

    /// Returns the number of the oldest kept line.  Numbers count every line the grid ever
    /// held, so a line keeps its number while it scrolls up and until it is dropped.
    ///
    /// # Returns
    ///
    /// The number.
    pub(crate) fn first_number(&self) -> u64 {
        self.dropped
    }

    /// Returns the number of the screen's first row.
    ///
    /// # Returns
    ///
    /// The number.
    pub(crate) fn screen_number(&self) -> u64 {
        self.dropped + self.scrollback_len() as u64
    }

    /// Returns a line by its position among the kept lines.
    ///
    /// # Arguments
    ///
    /// * `index` - The position, the oldest line being 0.
    ///
    /// # Returns
    ///
    /// The line, or `None` past the end.
    pub(crate) fn line(&self, index: usize) -> Option<&Line> {
        self.lines.get(index)
    }

    /// Returns a line by its number.
    ///
    /// # Arguments
    ///
    /// * `number` - The line's number.
    ///
    /// # Returns
    ///
    /// The line, or `None` if it was dropped or does not exist yet.
    pub(crate) fn numbered(&self, number: u64) -> Option<&Line> {
        let index = usize::try_from(number.checked_sub(self.dropped)?).ok()?;

        self.lines.get(index)
    }

    /// Returns a row of the screen.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, the top one being 0.
    ///
    /// # Returns
    ///
    /// The line, or `None` below the screen.
    pub(crate) fn row(&self, row: usize) -> Option<&Line> {
        (row < self.rows)
            .then(|| self.lines.get(self.scrollback_len() + row))
            .flatten()
    }

    /// Changes the size of the screen.  Nothing is reflowed: the emulator writes the rows
    /// again.  A shorter screen keeps its bottom rows, and the others become scrollback; a
    /// taller one gets empty rows at the bottom.
    ///
    /// # Arguments
    ///
    /// * `columns` - The width, in columns (at least 1).
    /// * `rows` - The height, in rows (at least 1).
    pub(crate) fn resize(&mut self, columns: usize, rows: usize) {
        let columns = columns.max(1);
        let rows = rows.max(1);

        if columns < self.columns {
            for index in self.lines.len() - self.rows..self.lines.len() {
                self.lines[index].cells.truncate(columns);
                self.touch(index);
            }
        }

        // A taller screen keeps its rows where they are: the new ones are empty and go below,
        // and the scrollback stays above the screen.
        let added = rows.saturating_sub(self.rows);

        self.columns = columns;
        self.rows = rows;

        for _ in 0..added {
            let line = self.blank_line();

            self.lines.push_back(line);
        }

        self.trim();
    }

    /// Changes the most lines kept above the screen, dropping the oldest at once if there are
    /// more.
    ///
    /// # Arguments
    ///
    /// * `scrollback` - The limit.
    pub(crate) fn set_scrollback_limit(&mut self, scrollback: usize) {
        self.scrollback = scrollback;
        self.trim();
    }

    /// Puts a cell on the screen.  A wide cell also takes the next column; one that would start
    /// in the last column is left out.  Whatever wide character the cell lands on is removed
    /// whole.
    ///
    /// # Arguments
    ///
    /// * `row` - The row.
    /// * `column` - The column.
    /// * `cell` - The cell.
    ///
    /// # Returns
    ///
    /// `false`, and nothing changes, if the place is not on the screen.
    pub(crate) fn set_cell(&mut self, row: usize, column: usize, cell: Cell) -> bool {
        if row >= self.rows || column >= self.columns {
            return false;
        }

        let index = self.scrollback_len() + row;
        let wide = cell.is_wide();

        self.touch(index);

        if wide && column + 1 >= self.columns {
            self.place(index, column, Cell::blank());
            return true;
        }

        let style = cell.style;

        self.place(index, column, cell);

        if wide {
            self.place(index, column + 1, Cell::spacer(style));
        }

        true
    }

    /// Writes text on a row, from a column on, one cell for each character: two for a wide one,
    /// and none for a combining mark, which joins the character before it.  Text past the last
    /// column is left out; nothing wraps.
    ///
    /// # Arguments
    ///
    /// * `row` - The row.
    /// * `column` - The first column.
    /// * `text` - The text.
    /// * `style` - The style of every cell written.
    ///
    /// # Returns
    ///
    /// The column after the last one written.
    pub(crate) fn put_text(
        &mut self,
        row: usize,
        column: usize,
        text: &str,
        style: CellStyle,
    ) -> usize {
        let mut next = column;

        if row >= self.rows {
            return next;
        }

        let index = self.scrollback_len() + row;

        for character in text.chars() {
            if character.width() == Some(0) {
                self.add_mark(index, next, character);
                continue;
            }

            if next >= self.columns {
                break;
            }

            let cell = Cell::new(character).style(style);
            let span = if cell.is_wide() { 2 } else { 1 };

            self.set_cell(row, next, cell);
            next += span;
        }

        next.min(self.columns)
    }

    /// Replaces a row of the screen.
    ///
    /// # Arguments
    ///
    /// * `row` - The row.
    /// * `cells` - The row's cells, from the first column on; the rest of the row is empty.
    ///   Cells past the last column are left out.
    pub(crate) fn set_row(&mut self, row: usize, cells: impl IntoIterator<Item = Cell>) {
        if row >= self.rows {
            return;
        }

        self.clear_row(row);

        let mut column = 0;

        for cell in cells {
            if column >= self.columns {
                break;
            }

            let span = if cell.is_wide() { 2 } else { 1 };

            self.set_cell(row, column, cell);
            column += span;
        }
    }

    /// Empties a row of the screen.
    ///
    /// # Arguments
    ///
    /// * `row` - The row.
    pub(crate) fn clear_row(&mut self, row: usize) {
        if row < self.rows {
            let index = self.scrollback_len() + row;

            self.lines[index].cells.clear();
            self.lines[index].wrapped = false;
            self.touch(index);
        }
    }

    /// Empties every row of the screen.  The scrollback stays.
    pub(crate) fn clear_screen(&mut self) {
        for row in 0..self.rows {
            self.clear_row(row);
        }
    }

    /// Drops every line above the screen.
    pub(crate) fn clear_scrollback(&mut self) {
        let extra = self.scrollback_len();

        self.lines.drain(..extra);
        self.dropped += extra as u64;
    }

    /// Sets whether a row goes on in the next one.
    ///
    /// # Arguments
    ///
    /// * `row` - The row.
    /// * `wrapped` - `true` if the emulator wrapped the row.
    pub(crate) fn set_wrapped(&mut self, row: usize, wrapped: bool) {
        if row < self.rows {
            let index = self.scrollback_len() + row;

            self.lines[index].wrapped = wrapped;
        }
    }

    /// Scrolls the screen up: its top rows become scrollback, and empty rows come in at the
    /// bottom.  Scrollback past the limit is dropped.
    ///
    /// # Arguments
    ///
    /// * `count` - How many rows.
    ///
    /// # Returns
    ///
    /// How many lines were dropped from the scrollback.
    pub(crate) fn scroll_up(&mut self, count: usize) -> usize {
        for _ in 0..count {
            let leaving = self.scrollback_len();
            let line = self.blank_line();

            self.lines[leaving].shrink();
            self.lines.push_back(line);
        }

        self.trim()
    }

    /// Returns the text of a row of the screen, without the spaces at its end.
    ///
    /// # Arguments
    ///
    /// * `row` - The row.
    ///
    /// # Returns
    ///
    /// The text; empty below the screen.
    pub(crate) fn row_text(&self, row: usize) -> String {
        let mut text = String::new();

        if let Some(line) = self.row(row) {
            for cell in &line.cells[..line.text_len()] {
                cell.push_text(&mut text);
            }
        }

        text
    }

    /// Makes an empty line with a stamp of its own.
    ///
    /// # Returns
    ///
    /// The line.
    fn blank_line(&mut self) -> Line {
        self.stamps += 1;

        Line {
            cells: Vec::new(),
            wrapped: false,
            stamp: self.stamps,
        }
    }

    /// Gives a line a new stamp, since it is about to change.
    ///
    /// # Arguments
    ///
    /// * `index` - The line's position among the kept lines.
    fn touch(&mut self, index: usize) {
        self.stamps += 1;
        self.lines[index].stamp = self.stamps;
    }

    /// Stores a cell, first removing whole whatever wide character it lands on.
    ///
    /// # Arguments
    ///
    /// * `index` - The line's position among the kept lines.
    /// * `column` - The column, inside the screen.
    /// * `cell` - The cell.
    fn place(&mut self, index: usize, column: usize, cell: Cell) {
        let cells = &mut self.lines[index].cells;

        if cells.len() <= column {
            cells.resize(column + 1, Cell::blank());
        }

        // The cell lands on the second half of a wide character: its first half goes.
        if cells[column].is_spacer() && column > 0 {
            cells[column - 1] = Cell::blank();
        }

        // The cell lands on the first half of a wide character: its second half goes.
        if cells[column].is_wide() && cells.get(column + 1).is_some_and(Cell::is_spacer) {
            cells[column + 1] = Cell::blank();
        }

        cells[column] = cell;
    }

    /// Adds a combining mark to the character before a column.
    ///
    /// # Arguments
    ///
    /// * `index` - The line's position among the kept lines.
    /// * `column` - The column after the character.
    /// * `mark` - The mark.
    fn add_mark(&mut self, index: usize, column: usize, mark: char) {
        let cells = &mut self.lines[index].cells;
        let Some(mut target) = column.checked_sub(1).filter(|&before| before < cells.len()) else {
            return;
        };

        if cells[target].is_spacer() && target > 0 {
            target -= 1;
        }

        cells[target].add_mark(mark);
        self.touch(index);
    }

    /// Drops the oldest lines past the scrollback limit.
    ///
    /// # Returns
    ///
    /// How many lines were dropped.
    fn trim(&mut self) -> usize {
        let extra = self.lines.len().saturating_sub(self.rows + self.scrollback);

        self.lines.drain(..extra);
        self.dropped += extra as u64;
        extra
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attributes_combine_and_are_found() {
        let both = CellAttributes::BOLD | CellAttributes::DIM;

        assert!(both.contains(CellAttributes::BOLD));
        assert!(both.contains(CellAttributes::DIM));
        assert!(!both.contains(CellAttributes::ITALIC));
        assert!(both.contains(CellAttributes::NONE));
        assert_eq!(CellAttributes::default(), CellAttributes::NONE);
    }

    #[test]
    fn a_cell_knows_its_width_and_turns_controls_into_spaces() {
        assert!(Cell::new('語').is_wide());
        assert!(Cell::new('Ａ').is_wide());
        assert!(!Cell::new('a').is_wide());
        assert_eq!(Cell::new('\u{7}').character(), ' ');
        assert!(Cell::new('a').wide(true).is_wide());
        assert!(!Cell::new('語').wide(false).is_wide());
    }

    #[test]
    fn text_fills_one_cell_per_character_and_two_per_wide_one() {
        let mut grid = Grid::new(10, 2, 0);

        assert_eq!(grid.put_text(0, 1, "a語b", CellStyle::new()), 5);
        assert_eq!(grid.row_text(0), " a語b");
        assert!(grid.row(0).unwrap().cell(2).is_wide());
        assert!(grid.row(0).unwrap().cell(3).is_spacer());
        assert_eq!(grid.row(0).unwrap().cell(4).character(), 'b');
        assert_eq!(grid.row(0).unwrap().text_len(), 5);
    }

    #[test]
    fn a_combining_mark_joins_the_character_before_it() {
        let mut grid = Grid::new(10, 1, 0);

        assert_eq!(grid.put_text(0, 0, "cafe\u{301}!", CellStyle::new()), 5);
        assert_eq!(grid.row(0).unwrap().cell(3).text(), "e\u{301}");
        assert_eq!(grid.row(0).unwrap().cell(4).character(), '!');

        // A mark after a wide character sits on the character, not on its second column.
        grid.put_text(0, 6, "語\u{3099}", CellStyle::new());
        assert_eq!(grid.row(0).unwrap().cell(6).text(), "語\u{3099}");
        assert_eq!(grid.row_text(0), "cafe\u{301}! 語\u{3099}");

        // A mark with nothing before it is left out.
        let mut empty = Grid::new(4, 1, 0);

        assert_eq!(empty.put_text(0, 0, "\u{301}", CellStyle::new()), 0);
        assert_eq!(empty.row_text(0), "");
    }

    #[test]
    fn text_past_the_last_column_is_left_out() {
        let mut grid = Grid::new(4, 1, 0);

        assert_eq!(grid.put_text(0, 2, "abcdef", CellStyle::new()), 4);
        assert_eq!(grid.row_text(0), "  ab");

        // A wide character does not fit in the last column alone.
        assert_eq!(grid.put_text(0, 3, "語", CellStyle::new()), 4);
        assert_eq!(grid.row_text(0), "  a");
        assert!(!grid.set_cell(0, 4, Cell::new('x')));
        assert!(!grid.set_cell(1, 0, Cell::new('x')));
    }

    #[test]
    fn writing_over_half_a_wide_character_removes_it_whole() {
        let mut grid = Grid::new(6, 1, 0);

        grid.put_text(0, 0, "語語", CellStyle::new());
        grid.set_cell(0, 1, Cell::new('x'));
        assert_eq!(grid.row_text(0), " x語");

        grid.set_cell(0, 2, Cell::new('y'));
        assert_eq!(grid.row_text(0), " xy");
        assert!(!grid.row(0).unwrap().cell(3).is_spacer());
    }

    #[test]
    fn scrolling_up_moves_rows_into_the_scrollback_and_keeps_their_numbers() {
        let mut grid = Grid::new(8, 2, 2);

        grid.put_text(0, 0, "one", CellStyle::new());
        grid.put_text(1, 0, "two", CellStyle::new());
        assert_eq!(grid.scroll_up(1), 0);

        assert_eq!(grid.scrollback_len(), 1);
        assert_eq!(grid.row_text(0), "two");
        assert_eq!(grid.row_text(1), "");
        assert_eq!(grid.screen_number(), 1);
        assert_eq!(grid.numbered(0).unwrap().cell(0).character(), 'o');

        // Past the limit, the oldest lines go.
        assert_eq!(grid.scroll_up(3), 2);
        assert_eq!(grid.scrollback_len(), 2);
        assert_eq!(grid.first_number(), 2);
        assert!(grid.numbered(1).is_none());
        assert_eq!(grid.screen_number(), 4);
    }

    #[test]
    fn every_change_gives_the_line_a_stamp_of_its_own() {
        let mut grid = Grid::new(8, 2, 4);
        let before = (grid.row(0).unwrap().stamp(), grid.row(1).unwrap().stamp());

        assert_ne!(before.0, before.1);

        grid.put_text(1, 0, "x", CellStyle::new());
        assert_eq!(grid.row(0).unwrap().stamp(), before.0);
        assert_ne!(grid.row(1).unwrap().stamp(), before.1);

        // A line that only scrolls keeps its stamp.
        let moved = grid.row(1).unwrap().stamp();

        grid.scroll_up(1);
        assert_eq!(grid.row(0).unwrap().stamp(), moved);
    }

    #[test]
    fn resizing_keeps_the_bottom_rows_and_cuts_long_ones() {
        let mut grid = Grid::new(6, 3, 10);

        grid.put_text(0, 0, "first", CellStyle::new());
        grid.put_text(2, 0, "third!", CellStyle::new());
        grid.resize(4, 2);

        assert_eq!((grid.columns(), grid.rows()), (4, 2));
        assert_eq!(grid.scrollback_len(), 1);
        assert_eq!(grid.row_text(1), "thir");
        assert_eq!(grid.numbered(0).unwrap().cell(3).character(), 's');
    }

    #[test]
    fn a_taller_screen_gets_empty_rows_at_the_bottom_and_leaves_the_scrollback() {
        let mut grid = Grid::new(6, 3, 10);

        grid.put_text(0, 0, "first", CellStyle::new());
        grid.put_text(1, 0, "second", CellStyle::new());
        grid.put_text(2, 0, "third", CellStyle::new());
        grid.resize(6, 2);
        assert_eq!(grid.scrollback_len(), 1);

        let top = grid.screen_number();

        grid.resize(6, 5);

        // The screen's rows stay where they were, so a cursor on one is still on its text.
        assert_eq!(grid.rows(), 5);
        assert_eq!(grid.scrollback_len(), 1);
        assert_eq!(grid.screen_number(), top);
        assert_eq!(grid.numbered(0).unwrap().cell(0).character(), 'f');
        assert_eq!(grid.row_text(0), "second");
        assert_eq!(grid.row_text(1), "third");
        assert_eq!(grid.row_text(2), "");
        assert_eq!(grid.row_text(3), "");
        assert_eq!(grid.row_text(4), "");
    }

    #[test]
    fn a_row_is_replaced_and_cleared() {
        let mut grid = Grid::new(6, 2, 0);

        grid.put_text(0, 0, "abcdef", CellStyle::new());
        grid.set_wrapped(0, true);
        grid.set_row(0, [Cell::new('x'), Cell::new('語'), Cell::new('y')]);

        assert_eq!(grid.row_text(0), "x語y");
        assert!(!grid.row(0).unwrap().is_wrapped());

        grid.put_text(1, 0, "keep", CellStyle::new());
        grid.clear_row(0);
        assert_eq!(grid.row_text(0), "");

        grid.clear_screen();
        assert_eq!(grid.row_text(1), "");
    }
}
