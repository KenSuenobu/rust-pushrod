// Help View Layout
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

//! Lays a help page out for a width: rows of styled pieces, as the rich text view does, plus
//! table cells and images, the top of every heading, and the page's text for find.

use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size};
use pushrod::image_data;
use pushrod::paint::{Painter, TextJustify, TextStyle};

use super::document::HelpBlock;
use crate::rich_text_view::{
    BODY_SIZE, CODE_PADDING, INK, LIST_INDENT, RunStyle, Span, chunks, estimate, font_of,
    heading_size, line_height,
};

/// The space between two blocks, in pixels.
const BLOCK_GAP: u32 = 8;

/// The space between two list items, in pixels.
const ITEM_GAP: u32 = 2;

/// The height a horizontal rule takes, in pixels; the line is drawn in its middle.
const RULE_HEIGHT: u32 = 12;

/// The space between a table cell's border and its text, left and right, in pixels.
const CELL_PADDING: u32 = 6;

/// The space between a table cell's border and its text, above and below, in pixels.
const CELL_PADDING_V: u32 = 1;

/// The narrowest a table column is squeezed to, in pixels.
const MIN_COLUMN: u32 = 24;

/// Measures text and images: with a painter, or estimated before the first painting.
pub(crate) trait Measure {
    /// Returns the width of text in a font.
    ///
    /// # Arguments
    ///
    /// * `font` - The font.
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// The width, in pixels.
    fn text(&mut self, font: &Font, text: &str) -> u32;

    /// Returns the size of an image.
    ///
    /// # Arguments
    ///
    /// * `source` - The image file's path, or an `image_data` key.
    ///
    /// # Returns
    ///
    /// The size in pixels, or `None` when the image cannot be loaded.
    fn image(&mut self, source: &str) -> Option<Size>;
}

/// Estimates text the way the headless painter measures it, and knows only the sizes of
/// images held in `image_data`.
pub(crate) struct Estimate;

impl Measure for Estimate {
    /// See [`Measure::text`].
    ///
    /// # Arguments
    ///
    /// * `font` - The font.
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// Half the font size per character.
    fn text(&mut self, font: &Font, text: &str) -> u32 {
        estimate(font, text)
    }

    /// See [`Measure::image`].
    ///
    /// # Arguments
    ///
    /// * `source` - The image's `image_data` key.
    ///
    /// # Returns
    ///
    /// Its size, or `None` for a file or an unknown key.
    fn image(&mut self, source: &str) -> Option<Size> {
        image_data::size(source)
    }
}

/// Measures with a painter.
pub(crate) struct PainterMeasure<'a>(pub(crate) &'a mut dyn Painter);

impl Measure for PainterMeasure<'_> {
    /// See [`Measure::text`].
    ///
    /// # Arguments
    ///
    /// * `font` - The font.
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// The width the painter draws it at.
    fn text(&mut self, font: &Font, text: &str) -> u32 {
        self.0
            .text_width(&TextStyle::new(font.clone(), INK, TextJustify::Left), text)
    }

    /// See [`Measure::image`].
    ///
    /// # Arguments
    ///
    /// * `source` - The image file's path, or an `image_data` key.
    ///
    /// # Returns
    ///
    /// Its size, or `None` when it cannot be loaded.
    fn image(&mut self, source: &str) -> Option<Size> {
        self.0
            .image_size(source)
            .ok()
            .or_else(|| image_data::size(source))
    }
}

/// A word or part of a word, placed on a row.
#[derive(Debug, Clone)]
pub(crate) struct Piece {
    /// Its left edge, in content coordinates.
    pub(crate) x: i32,
    /// The top of its row.
    pub(crate) y: i32,
    /// The height of its row.
    pub(crate) h: u32,
    /// Its width, in pixels.
    pub(crate) w: u32,
    /// The text.
    pub(crate) text: String,
    /// The style.
    pub(crate) style: RunStyle,
    /// The link it belongs to, as an index into [`Layout::links`].
    pub(crate) link: Option<usize>,
    /// The offset of its first character in [`Layout::text`], in characters.
    pub(crate) start: usize,
    /// The width of the text before each character boundary: one more entry than characters.
    pub(crate) advances: Vec<u32>,
}

impl Piece {
    /// Returns the offset just past its last character.
    ///
    /// # Returns
    ///
    /// The offset, in characters.
    pub(crate) fn end(&self) -> usize {
        self.start + self.advances.len().saturating_sub(1)
    }

    /// Returns whether a point is on the piece.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, in content coordinates.
    ///
    /// # Returns
    ///
    /// `true` inside its row's height and its width.
    fn contains(&self, at: Point) -> bool {
        at.x >= self.x
            && at.x < self.x + self.w as i32
            && at.y >= self.y
            && at.y < self.y + self.h as i32
    }
}

/// Something drawn besides the text.
#[derive(Debug, Clone)]
pub(crate) enum Decoration {
    /// A list marker, right-aligned before the item's text.
    Marker {
        /// The marker's text.
        text: String,
        /// The space it is drawn in.
        bounds: Rect,
    },
    /// A code block's shaded, framed box.
    CodeBox(Rect),
    /// A horizontal rule at a height, across the width.
    Rule(i32),
    /// A table cell's box; a header cell is shaded.
    Cell {
        /// The cell's box.
        bounds: Rect,
        /// Whether it is in the header row.
        header: bool,
    },
    /// An image, or a framed box with its alternative text when it cannot be drawn.
    Image {
        /// The image file's path, or an `image_data` key.
        source: String,
        /// The alternative text.
        alt: String,
        /// Where it is drawn.
        bounds: Rect,
        /// Whether its size was known, so it can be drawn.
        found: bool,
    },
}

/// A page laid out for a width.  All positions are in content coordinates.
#[derive(Debug, Clone, Default)]
pub(crate) struct Layout {
    /// The width it was laid out for.
    pub(crate) width: u32,
    /// Its height, in pixels.
    pub(crate) height: u32,
    /// Whether it was measured by a painter, not estimated.
    pub(crate) measured: bool,
    /// The pieces, in the page's order.
    pub(crate) pieces: Vec<Piece>,
    /// The markers, boxes, rules, cells, and images.
    pub(crate) decorations: Vec<Decoration>,
    /// The link destinations the pieces refer to.
    pub(crate) links: Vec<String>,
    /// The top of every heading, in order.
    pub(crate) headings: Vec<i32>,
    /// The page's text without styles: what find searches.  Blocks and table rows are
    /// separated by line breaks, and table cells by tabs.
    pub(crate) text: String,
}

impl Layout {
    /// Returns the link under a point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point.
    ///
    /// # Returns
    ///
    /// The link's index into [`Layout::links`], or `None`.
    pub(crate) fn link_at(&self, at: Point) -> Option<usize> {
        self.pieces
            .iter()
            .find(|piece| piece.contains(at))
            .and_then(|piece| piece.link)
    }

    /// Returns the top of the row holding a character.
    ///
    /// # Arguments
    ///
    /// * `offset` - The character's offset into [`Layout::text`].
    ///
    /// # Returns
    ///
    /// The row's top, or `None` when no piece holds the character.
    pub(crate) fn top_of(&self, offset: usize) -> Option<i32> {
        self.pieces
            .iter()
            .find(|piece| offset >= piece.start && offset < piece.end())
            .map(|piece| piece.y)
    }
}

/// Finds every match of a query in text, ignoring case.
///
/// # Arguments
///
/// * `text` - The text searched.
/// * `query` - What to look for; nothing matches an empty query.
///
/// # Returns
///
/// The first and one-past-last character offset of each match, in order, not overlapping.
pub(crate) fn find_matches(text: &str, query: &str) -> Vec<(usize, usize)> {
    let fold = |c: char| c.to_lowercase().next().unwrap_or(c);
    let needle: Vec<char> = query.chars().map(fold).collect();
    let haystack: Vec<char> = text.chars().map(fold).collect();
    let mut found = Vec::new();
    let mut at = 0;

    if needle.is_empty() {
        return found;
    }

    while at + needle.len() <= haystack.len() {
        if haystack[at..at + needle.len()] == needle[..] {
            found.push((at, at + needle.len()));
            at += needle.len();
        } else {
            at += 1;
        }
    }

    found
}

/// Lays blocks out row by row.
struct Builder<'a> {
    /// The layout being built.
    out: Layout,
    /// The measure.
    measure: &'a mut dyn Measure,
    /// The body font.
    font: &'a Font,
    /// The code font.
    code_font: &'a Font,
    /// The top of the next row.
    y: i32,
    /// The number of characters in the text so far.
    offset: usize,
    /// Where the next piece goes on the current row.
    x: i32,
    /// The tallest line on the current row so far.
    row_h: u32,
    /// The current row's first piece.
    row_first: usize,
}

impl Builder<'_> {
    /// Adds a separator to the text, between blocks, rows, or cells.
    ///
    /// # Arguments
    ///
    /// * `c` - The separator: a line break or a tab.
    fn separate(&mut self, c: char) {
        self.out.text.push(c);
        self.offset += 1;
    }

    /// Ends the current row: gives its pieces the row's top and height, and starts the next.
    ///
    /// # Arguments
    ///
    /// * `left` - The left edge of the next row.
    /// * `minimum` - The height of an empty row.
    fn end_row(&mut self, left: i32, minimum: u32) {
        let h = self.row_h.max(minimum);

        for piece in &mut self.out.pieces[self.row_first..] {
            piece.y = self.y;
            piece.h = h;
        }

        self.y += h as i32;
        self.x = left;
        self.row_h = 0;
        self.row_first = self.out.pieces.len();
    }

    /// Places a piece on the current row.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    /// * `font` - Its font.
    /// * `style` - Its style.
    /// * `link` - Its link.
    fn place(&mut self, text: &str, font: &Font, style: RunStyle, link: Option<usize>) {
        let mut advances = vec![0];

        for (at, c) in text.char_indices() {
            advances.push(self.measure.text(font, &text[..at + c.len_utf8()]));
        }

        let w = advances.last().copied().unwrap_or(0);
        let count = advances.len() - 1;

        self.out.pieces.push(Piece {
            x: self.x,
            y: self.y,
            h: 0,
            w,
            text: text.to_string(),
            style,
            link,
            start: self.offset,
            advances,
        });
        self.out.text.push_str(text);
        self.x += w as i32;
        self.offset += count;
        self.row_h = self.row_h.max(line_height(style.size));
    }

    /// Returns how many bytes of a word fit in a width: at least one character.
    ///
    /// # Arguments
    ///
    /// * `word` - The word.
    /// * `font` - Its font.
    /// * `room` - The width.
    ///
    /// # Returns
    ///
    /// The byte length of the part that fits.
    fn fit(&mut self, word: &str, font: &Font, room: u32) -> usize {
        let mut cut = 0;

        for (at, c) in word.char_indices() {
            let end = at + c.len_utf8();

            if cut > 0 && self.measure.text(font, &word[..end]) > room {
                break;
            }

            cut = end;
        }

        cut
    }

    /// Lays out runs of styled text between two edges, wrapping at spaces, and ends the last row.
    ///
    /// # Arguments
    ///
    /// * `runs` - The text, style, and link of each run.
    /// * `left` - The left edge.
    /// * `right` - The right edge.
    /// * `minimum` - The height of an empty row.
    fn flow(
        &mut self,
        runs: &[(&str, RunStyle, Option<usize>)],
        left: i32,
        right: i32,
        minimum: u32,
    ) {
        self.x = left;
        self.row_h = 0;
        self.row_first = self.out.pieces.len();

        let right = right.max(left + 1);
        let room = (right - left) as u32;

        for &(text, style, link) in runs {
            let font = font_of(self.font, self.code_font, style);

            for chunk in chunks(text) {
                if chunk == "\n" {
                    self.end_row(left, minimum);
                    self.separate('\n');
                    continue;
                }

                let word = self.measure.text(&font, chunk.trim_end());

                if self.x > left && self.x + word as i32 > right {
                    self.end_row(left, minimum);
                }

                if word <= room {
                    self.place(chunk, &font, style, link);
                    continue;
                }

                // A word wider than the space is broken between characters.
                let mut rest = chunk;

                while !rest.is_empty() {
                    let space = (right - self.x).max(1) as u32;
                    let cut = self.fit(rest, &font, space);

                    self.place(&rest[..cut], &font, style, link);
                    rest = &rest[cut..];

                    if !rest.is_empty() {
                        self.end_row(left, minimum);
                    }
                }
            }
        }

        self.end_row(left, minimum);
    }

    /// Lays out spans between two edges.
    ///
    /// # Arguments
    ///
    /// * `spans` - The spans.
    /// * `size` - The font size.
    /// * `bold` - Whether all of it is bold.
    /// * `left` - The left edge.
    /// * `right` - The right edge.
    fn spans(&mut self, spans: &[Span], size: u16, bold: bool, left: i32, right: i32) {
        let runs = spans
            .iter()
            .map(|span| {
                let link = span.link.as_ref().map(|url| {
                    self.out.links.push(url.clone());
                    self.out.links.len() - 1
                });

                (span.text.as_str(), RunStyle::of(span, size, bold), link)
            })
            .collect::<Vec<_>>();

        self.flow(&runs, left, right, line_height(size));
    }

    /// Returns the width of a table cell's text on one line.
    ///
    /// # Arguments
    ///
    /// * `cell` - The cell's spans.
    /// * `bold` - Whether it is a header cell.
    ///
    /// # Returns
    ///
    /// The width, in pixels.
    fn cell_width(&mut self, cell: &[Span], bold: bool) -> u32 {
        cell.iter()
            .map(|span| {
                let font = font_of(
                    self.font,
                    self.code_font,
                    RunStyle::of(span, BODY_SIZE, bold),
                );

                self.measure.text(&font, &span.text)
            })
            .sum()
    }

    /// Lays out a table: each column as wide as its widest cell, squeezed in proportion when
    /// the table is wider than the page.
    ///
    /// # Arguments
    ///
    /// * `rows` - The header row, then the body rows.
    /// * `width` - The content width.
    fn table(&mut self, rows: &[Vec<Vec<Span>>], width: u32) {
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);

        if columns == 0 {
            return;
        }

        let mut widths = vec![MIN_COLUMN; columns];

        for (r, row) in rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                let natural = self.cell_width(cell, r == 0) + 2 * CELL_PADDING + 1;

                widths[c] = widths[c].max(natural);
            }
        }

        let total: u32 = widths.iter().sum();

        if total > width {
            for w in &mut widths {
                *w = (u64::from(*w) * u64::from(width) / u64::from(total))
                    .max(u64::from(MIN_COLUMN)) as u32;
            }
        }

        for (r, row) in rows.iter().enumerate() {
            if r > 0 {
                self.separate('\n');
            }

            let top = self.y;
            let mut bottom = top + line_height(BODY_SIZE) as i32;
            let mut x = 0;

            for (c, w) in widths.iter().enumerate() {
                if c > 0 {
                    self.separate('\t');
                }

                self.y = top + CELL_PADDING_V as i32;

                if let Some(cell) = row.get(c) {
                    let left = x + CELL_PADDING as i32;
                    let right = x + *w as i32 - CELL_PADDING as i32;

                    self.spans(cell, BODY_SIZE, r == 0, left, right);
                }

                bottom = bottom.max(self.y + CELL_PADDING_V as i32);
                x += *w as i32;
            }

            let mut x = 0;

            for w in &widths {
                self.out.decorations.push(Decoration::Cell {
                    bounds: Rect::new(x, top, w + 1, (bottom - top) as u32 + 1),
                    header: r == 0,
                });
                x += *w as i32;
            }

            self.y = bottom;
        }

        self.y += 1;
    }

    /// Lays out an image on a line of its own, scaled down to the width if wider.
    ///
    /// # Arguments
    ///
    /// * `source` - The image file's path, or an `image_data` key.
    /// * `alt` - The alternative text.
    /// * `width` - The content width.
    fn image(&mut self, source: &str, alt: &str, width: u32) {
        let (size, found) = match self.measure.image(source) {
            Some(size) if size.w > 0 && size.h > 0 => {
                let w = size.w.min(width);
                let h = (u64::from(size.h) * u64::from(w) / u64::from(size.w)).max(1) as u32;

                (Size { w, h }, true)
            }
            _ => {
                let text = self.measure.text(self.font, alt) + 2 * CODE_PADDING;

                (
                    Size {
                        w: text.min(width),
                        h: line_height(BODY_SIZE) + 2 * CODE_PADDING,
                    },
                    false,
                )
            }
        };

        self.out.decorations.push(Decoration::Image {
            source: source.to_string(),
            alt: alt.to_string(),
            bounds: Rect::new(0, self.y, size.w, size.h),
            found,
        });
        self.y += size.h as i32;
    }

    /// Lays out one block.
    ///
    /// # Arguments
    ///
    /// * `block` - The block.
    /// * `width` - The content width.
    fn block(&mut self, block: &HelpBlock, width: u32) {
        let right = width as i32;

        match block {
            HelpBlock::Code(code) => {
                let top = self.y;
                let style = RunStyle {
                    size: BODY_SIZE,
                    bold: false,
                    italic: false,
                    mono: true,
                    shaded: false,
                };

                self.y += CODE_PADDING as i32;
                self.flow(
                    &[(code, style, None)],
                    CODE_PADDING as i32,
                    right - CODE_PADDING as i32,
                    line_height(BODY_SIZE),
                );
                self.y += CODE_PADDING as i32;
                self.out.decorations.push(Decoration::CodeBox(Rect::new(
                    0,
                    top,
                    width,
                    (self.y - top) as u32,
                )));
            }
            HelpBlock::Rule => {
                self.out
                    .decorations
                    .push(Decoration::Rule(self.y + RULE_HEIGHT as i32 / 2));
                self.y += RULE_HEIGHT as i32;
            }
            HelpBlock::Heading { level, spans, .. } => {
                self.out.headings.push(self.y);
                self.spans(spans, heading_size(*level), true, 0, right);
            }
            HelpBlock::Paragraph(spans) => self.spans(spans, BODY_SIZE, false, 0, right),
            HelpBlock::Item {
                marker,
                depth,
                spans,
            } => {
                let left = (LIST_INDENT * (u32::from(*depth) + 1)) as i32;

                if let Some(marker) = marker {
                    self.out.decorations.push(Decoration::Marker {
                        text: marker.label(),
                        bounds: Rect::new(
                            left - LIST_INDENT as i32,
                            self.y,
                            LIST_INDENT - 6,
                            line_height(BODY_SIZE),
                        ),
                    });
                }

                self.spans(spans, BODY_SIZE, false, left, right);
            }
            HelpBlock::Table(rows) => self.table(rows, width),
            HelpBlock::Image { source, alt } => self.image(source, alt, width),
        }
    }
}

/// Lays a page out for a width.
///
/// # Arguments
///
/// * `blocks` - The page's blocks.
/// * `width` - The content width, in pixels.
/// * `font` - The body font.
/// * `code_font` - The code font.
/// * `measure` - Measures text and images.
///
/// # Returns
///
/// The layout.
pub(crate) fn lay_out(
    blocks: &[HelpBlock],
    width: u32,
    font: &Font,
    code_font: &Font,
    measure: &mut dyn Measure,
) -> Layout {
    let width = width.max(1);
    let mut builder = Builder {
        out: Layout {
            width,
            ..Layout::default()
        },
        measure,
        font,
        code_font,
        y: 0,
        offset: 0,
        x: 0,
        row_h: 0,
        row_first: 0,
    };
    let mut previous: Option<&HelpBlock> = None;

    for block in blocks {
        if let Some(previous) = previous {
            let items = matches!(previous, HelpBlock::Item { .. })
                && matches!(block, HelpBlock::Item { .. });

            builder.y += if items { ITEM_GAP } else { BLOCK_GAP } as i32;
            builder.separate('\n');
        }

        builder.block(block, width);
        previous = Some(block);
    }

    let mut layout = builder.out;

    layout.height = builder.y.max(0) as u32;
    layout
}

#[cfg(test)]
mod tests {
    use super::super::document::HelpDocument;
    use super::*;

    /// Lays Markdown out at a width, estimated.
    fn layout(markdown: &str, width: u32) -> Layout {
        let font = Font::default().with_size(BODY_SIZE);

        lay_out(
            &HelpDocument::parse(markdown).blocks,
            width,
            &font,
            &font,
            &mut Estimate,
        )
    }

    #[test]
    fn the_text_joins_blocks_rows_and_cells() {
        let layout = layout(
            "# Title\n\nSome *text*.\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n```\nx  y\n```",
            400,
        );

        assert_eq!(layout.text, "Title\nSome text.\nA\tB\n1\t2\nx  y");
        assert_eq!(layout.headings, [0]);
    }

    #[test]
    fn the_text_does_not_change_with_the_width() {
        let markdown = "A paragraph long enough to wrap onto several rows at a narrow width.";

        assert_eq!(layout(markdown, 600).text, layout(markdown, 60).text);
        assert!(layout(markdown, 60).height > layout(markdown, 600).height);
    }

    #[test]
    fn table_cells_share_a_row_and_columns_fit_their_text() {
        let layout = layout("| Command | Keys |\n|---|---|\n| Save | Ctrl+S |", 400);
        let cells: Vec<Rect> = layout
            .decorations
            .iter()
            .filter_map(|d| match d {
                Decoration::Cell { bounds, .. } => Some(*bounds),
                _ => None,
            })
            .collect();

        assert_eq!(cells.len(), 4);
        assert_eq!(cells[0].y, cells[1].y);
        assert_eq!(cells[1].x, cells[0].x + cells[0].w as i32 - 1);
        assert!(cells[2].y > cells[0].y);
        // "Command" is 7 characters at 7 pixels each, with the padding on both sides.
        assert_eq!(cells[0].w, 7 * 7 + 2 * CELL_PADDING + 2);

        let save = layout.pieces.iter().find(|p| p.text == "Save").unwrap();
        let keys = layout.pieces.iter().find(|p| p.text == "Ctrl+S").unwrap();

        assert_eq!(save.y, keys.y);
        assert!(keys.x > save.x);
    }

    #[test]
    fn a_wide_table_is_squeezed_to_the_width() {
        let layout = layout(
            "| A very long header cell | Another very long header |\n|---|---|\n| x | y |",
            200,
        );
        let right = layout
            .decorations
            .iter()
            .filter_map(|d| match d {
                Decoration::Cell { bounds, .. } => Some(bounds.x + bounds.w as i32),
                _ => None,
            })
            .max()
            .unwrap();

        assert!(right <= 202, "{right}");
    }

    #[test]
    fn an_unknown_image_is_a_box_of_its_alternative_text() {
        let layout = layout("![The palette](no-such-image.png)", 400);

        assert!(matches!(
            &layout.decorations[0],
            Decoration::Image { found: false, alt, bounds, .. }
                if alt == "The palette" && bounds.w == 11 * 7 + 2 * CODE_PADDING
        ));
    }

    #[test]
    fn find_ignores_case_and_counts_characters() {
        assert_eq!(
            find_matches("Save often. Save All, saved", "save"),
            [(0, 4), (12, 16), (22, 26)]
        );
        assert_eq!(find_matches("ÉÉé", "é"), [(0, 1), (1, 2), (2, 3)]);
        assert!(find_matches("anything", "").is_empty());
        assert_eq!(find_matches("aaaa", "aa"), [(0, 2), (2, 4)]);
    }

    #[test]
    fn links_and_rows_are_found_by_position_and_offset() {
        let layout = layout("Read [the guide](index) first.\n\nSecond paragraph.", 400);
        let link = layout.pieces.iter().find(|p| p.link.is_some()).unwrap();

        assert_eq!(
            layout.link_at(Point {
                x: link.x + 1,
                y: link.y + 1
            }),
            Some(0)
        );
        assert_eq!(layout.links[0], "index");
        assert_eq!(layout.top_of(0), Some(0));

        let second = layout.text.find("Second").unwrap();

        assert!(layout.top_of(second).unwrap() > 0);
    }
}
