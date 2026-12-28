// Rich Text Editor: the layout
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

//! Lays a [`Document`] out for a width: rows of styled pieces, with where each character is,
//! so the editor can draw the text, place the caret, and find the character under the pointer.
//!
//! It follows the rich text view's layout (the same sizes, gaps, and wrapping at spaces), and
//! adds what an editor needs: a row for an empty paragraph, alignment, each run's own font,
//! size, and color, and images.

use pushrod::color::{Color, FontStyle};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, size};
use pushrod::paint::{Painter, TextJustify, TextStyle};

use super::document::{CharStyle, Document, Paragraph, ParagraphKind, Run, markers};
use crate::rich_text_view::{
    BLOCK_GAP, BODY_SIZE, CODE_PADDING, INK, ITEM_GAP, LIST_INDENT, ListMarker, RULE_HEIGHT,
    chunks, estimate, heading_size, line_height,
};

/// The size an image is drawn at when it gives none and the picture cannot be measured.
const UNKNOWN_IMAGE: Size = Size { w: 32, h: 32 };

/// Measures text and images: a painter, or an estimate before the first painting.
pub(crate) trait Metrics {
    /// Measures how wide text is on one line.
    ///
    /// # Arguments
    ///
    /// * `font` - The font.
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// The width, in pixels.
    fn text_width(&mut self, font: &Font, text: &str) -> u32;

    /// Measures an image.
    ///
    /// # Arguments
    ///
    /// * `path` - The image file's path.
    ///
    /// # Returns
    ///
    /// The picture's size, or `None` if it cannot be told.
    fn image_size(&mut self, path: &str) -> Option<Size>;
}

/// Estimates widths the way the headless painter measures them, and knows no image.
#[derive(Debug)]
pub(crate) struct Estimate;

impl Metrics for Estimate {
    /// Estimates how wide text is: half the font size for each character.
    ///
    /// # Arguments
    ///
    /// * `font` - The font.
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// The width, in pixels.
    fn text_width(&mut self, font: &Font, text: &str) -> u32 {
        estimate(font, text)
    }

    /// Knows no image's size.
    ///
    /// # Arguments
    ///
    /// * `_path` - Not used.
    ///
    /// # Returns
    ///
    /// `None`.
    fn image_size(&mut self, _path: &str) -> Option<Size> {
        None
    }
}

/// Measures with a painter.
pub(crate) struct Measured<'a>(pub &'a mut dyn Painter);

impl Metrics for Measured<'_> {
    /// Measures how wide the painter draws text.
    ///
    /// # Arguments
    ///
    /// * `font` - The font.
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// The width, in pixels.
    fn text_width(&mut self, font: &Font, text: &str) -> u32 {
        self.0
            .text_width(&TextStyle::new(font.clone(), INK, TextJustify::Left), text)
    }

    /// Asks the painter for an image's size.
    ///
    /// # Arguments
    ///
    /// * `path` - The image file's path.
    ///
    /// # Returns
    ///
    /// The picture's size, or `None` if the painter cannot load it.
    fn image_size(&mut self, path: &str) -> Option<Size> {
        self.0.image_size(path).ok()
    }
}

/// How a piece is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PieceStyle {
    /// The font, at its size and with its bold and italic.
    pub font: Font,
    /// The text color, or `None` for the editor's.
    pub color: Option<Color>,
    /// Whether it is underlined.
    pub underline: bool,
    /// Whether it is drawn on the code fill (a `code` span).
    pub shaded: bool,
    /// Whether it is a link: underlined, in the link color.
    pub link: bool,
}

/// What a piece shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Content {
    /// A word or part of a word.
    Text(String),
    /// An image, by its path.
    Image(String),
}

/// A word, part of a word, or an image, placed on a row.
#[derive(Debug, Clone)]
pub(crate) struct Piece {
    /// Its left edge, in content coordinates.
    pub x: i32,
    /// Its width, in pixels.
    pub w: u32,
    /// Its height: the line height of its font, or the image's height.
    pub h: u32,
    /// What it shows.
    pub content: Content,
    /// How it is drawn.
    pub style: PieceStyle,
    /// The offset of its first character in the document's text.
    pub start: usize,
    /// The width of the piece before each character boundary: one more entry than characters.
    pub advances: Vec<u32>,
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

    /// Returns the character boundary closest to a horizontal position.
    ///
    /// # Arguments
    ///
    /// * `x` - The position, in content coordinates.
    ///
    /// # Returns
    ///
    /// The offset in the document's text.
    fn offset_at(&self, x: i32) -> usize {
        let local = i64::from(x) - i64::from(self.x);
        let nearest = self
            .advances
            .iter()
            .enumerate()
            .min_by_key(|(_, advance)| (i64::from(**advance) - local).abs())
            .map_or(0, |(index, _)| index);

        self.start + nearest
    }
}

/// A row of laid-out text.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Row {
    /// Its top edge, in content coordinates.
    pub y: i32,
    /// Its height, in pixels.
    pub h: u32,
    /// The offset of its first character in the document's text.
    pub start: usize,
    /// The offset just past its last character: where the caret sits at its end.
    pub end: usize,
    /// The first of its pieces, as an index into [`Layout::pieces`].
    pub first: usize,
    /// One past the last of its pieces.
    pub last: usize,
    /// Where its text starts: the caret's place on an empty row.
    pub left: i32,
}

/// Something drawn besides the text.
#[derive(Debug, Clone)]
pub(crate) enum Decoration {
    /// A list marker, right-aligned before the item's text.
    Marker {
        /// The marker's text.
        text: String,
        /// The space it is drawn in, in content coordinates.
        bounds: Rect,
    },
    /// A code block's shaded, framed box, in content coordinates.
    CodeBox(Rect),
    /// A horizontal rule at a height, in content coordinates, across the width.
    Rule(i32),
}

/// Where the caret is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CaretPlace {
    /// Its horizontal position, in content coordinates.
    pub x: i32,
    /// The top of its row.
    pub y: i32,
    /// The height of its row.
    pub h: u32,
}

/// The document laid out for a width.
#[derive(Debug, Clone, Default)]
pub(crate) struct Layout {
    /// The width it was laid out for.
    pub width: u32,
    /// Its height, in pixels.
    pub height: u32,
    /// Whether it was measured by a painter, not estimated.
    pub measured: bool,
    /// The rows, top to bottom; at least one once laid out.
    pub rows: Vec<Row>,
    /// The pieces, row by row.
    pub pieces: Vec<Piece>,
    /// The markers, code boxes, and rules.
    pub decorations: Vec<Decoration>,
}

impl Layout {
    /// Returns the row an offset is on: the last one that starts at or before it, so an offset
    /// where a line wraps is at the start of the next row.
    ///
    /// # Arguments
    ///
    /// * `offset` - The offset in the document's text.
    ///
    /// # Returns
    ///
    /// The row's index; 0 before the text is laid out.
    pub(crate) fn row_of(&self, offset: usize) -> usize {
        self.rows
            .partition_point(|row| row.start <= offset)
            .saturating_sub(1)
    }

    /// Returns where the caret is drawn for an offset.
    ///
    /// # Arguments
    ///
    /// * `offset` - The offset in the document's text.
    ///
    /// # Returns
    ///
    /// The caret's place; the top left-hand corner before the text is laid out.
    pub(crate) fn caret(&self, offset: usize) -> CaretPlace {
        let Some(row) = self.rows.get(self.row_of(offset)) else {
            return CaretPlace {
                x: 0,
                y: 0,
                h: line_height(BODY_SIZE),
            };
        };
        let pieces = &self.pieces[row.first..row.last];
        let x = pieces
            .iter()
            .find(|piece| offset <= piece.end())
            .map(|piece| {
                let index = offset.saturating_sub(piece.start);

                piece.x + piece.advances[index.min(piece.advances.len() - 1)] as i32
            })
            .or_else(|| pieces.last().map(|piece| piece.x + piece.w as i32))
            .unwrap_or(row.left);

        CaretPlace {
            x,
            y: row.y,
            h: row.h,
        }
    }

    /// Returns the character boundary on a row closest to a horizontal position.
    ///
    /// # Arguments
    ///
    /// * `row` - The row's index.
    /// * `x` - The position, in content coordinates.
    ///
    /// # Returns
    ///
    /// The offset in the document's text.
    pub(crate) fn offset_on(&self, row: usize, x: i32) -> usize {
        let index = row;
        let Some(row) = self.rows.get(index) else {
            return 0;
        };
        let pieces = &self.pieces[row.first..row.last];

        let last = self.last_stop(index);

        match pieces.iter().find(|piece| x < piece.x + piece.w as i32) {
            Some(piece) if x < piece.x => piece.start,
            Some(piece) => piece.offset_at(x),
            None => last,
        }
        .clamp(row.start, last)
    }

    /// Returns the last place the caret can be on a row.  Where a line wraps, the offset at the
    /// row's end is the start of the next row, so the last place is one character before it.
    ///
    /// # Arguments
    ///
    /// * `row` - The row's index.
    ///
    /// # Returns
    ///
    /// The offset in the document's text.
    pub(crate) fn last_stop(&self, row: usize) -> usize {
        let Some(this) = self.rows.get(row) else {
            return 0;
        };
        let wrapped = self
            .rows
            .get(row + 1)
            .is_some_and(|next| next.start == this.end);

        if wrapped {
            this.end.saturating_sub(1).max(this.start)
        } else {
            this.end
        }
    }

    /// Returns the character boundary closest to a point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, in content coordinates.
    ///
    /// # Returns
    ///
    /// The offset in the document's text: on the first row above the text, on the last below
    /// it.
    pub(crate) fn offset_at(&self, at: Point) -> usize {
        let row = self
            .rows
            .iter()
            .position(|row| at.y < row.y + row.h as i32)
            .unwrap_or(self.rows.len().saturating_sub(1));

        self.offset_on(row, at.x)
    }
}

/// The fonts a document is laid out in.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Fonts<'a> {
    /// The body font.
    pub body: &'a Font,
    /// The code font.
    pub code: &'a Font,
}

/// Lays paragraphs out row by row.
struct Builder<'a> {
    /// The layout being built.
    out: Layout,
    /// Measures text and images.
    metrics: &'a mut dyn Metrics,
    /// The fonts.
    fonts: Fonts<'a>,
    /// The top of the next row.
    y: i32,
    /// The offset of the next character in the document's text.
    offset: usize,
    /// Where the next piece goes on the current row.
    x: i32,
    /// The tallest piece on the current row so far.
    row_h: u32,
    /// The offset of the current row's first character.
    row_start: usize,
    /// The current row's first piece.
    row_first: usize,
    /// The left edge of the current paragraph's rows.
    left: i32,
    /// Their right edge.
    right: i32,
    /// The height of an empty row of the current paragraph.
    minimum: u32,
    /// The current paragraph's alignment.
    alignment: TextJustify,
}

impl Builder<'_> {
    /// Starts the first row of a paragraph between two edges.
    ///
    /// # Arguments
    ///
    /// * `left` - The left edge, in content coordinates.
    /// * `right` - The right edge.
    fn begin(&mut self, left: i32, right: i32) {
        self.left = left;
        self.right = right.max(left + 1);
        self.x = left;
        self.row_h = 0;
        self.row_start = self.offset;
        self.row_first = self.out.pieces.len();
    }

    /// Ends the current row, moving its pieces to where the alignment puts them, and starts
    /// the next one.
    fn end_row(&mut self) {
        let h = self.row_h.max(self.minimum);
        // White space at the end of a row hangs past the text: it is not aligned.
        let hanging = match self.out.pieces[self.row_first..].last() {
            Some(Piece {
                content: Content::Text(text),
                advances,
                w,
                ..
            }) => w - advances[text.trim_end().chars().count().min(advances.len() - 1)],
            _ => 0,
        };
        let used = self.x - self.left - hanging as i32;
        let spare = (self.right - self.left - used).max(0);
        let shift = match self.alignment {
            TextJustify::Center => spare / 2,
            TextJustify::Trailing => spare,
            _ => 0,
        };

        for piece in &mut self.out.pieces[self.row_first..] {
            piece.x += shift;
        }

        self.out.rows.push(Row {
            y: self.y,
            h,
            start: self.row_start,
            end: self.offset,
            first: self.row_first,
            last: self.out.pieces.len(),
            left: self.left + shift,
        });
        self.y += h as i32;
        self.x = self.left;
        self.row_h = 0;
        self.row_start = self.offset;
        self.row_first = self.out.pieces.len();
    }

    /// Places a piece of text on the current row.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    /// * `style` - Its style.
    fn place(&mut self, text: &str, style: &PieceStyle) {
        let mut advances = vec![0];

        for (at, c) in text.char_indices() {
            advances.push(
                self.metrics
                    .text_width(&style.font, &text[..at + c.len_utf8()]),
            );
        }

        let w = advances.last().copied().unwrap_or(0);
        let h = line_height(style.font.size());

        self.offset += advances.len() - 1;
        self.out.pieces.push(Piece {
            x: self.x,
            w,
            h,
            content: Content::Text(text.to_string()),
            style: style.clone(),
            start: self.offset + 1 - advances.len(),
            advances,
        });
        self.x += w as i32;
        self.row_h = self.row_h.max(h);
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

            if cut > 0 && self.metrics.text_width(font, &word[..end]) > room {
                break;
            }

            cut = end;
        }

        cut
    }

    /// Lays out a run of text, wrapping at spaces; a word wider than the row is broken between
    /// characters, and a line break ends the row.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    /// * `style` - Its style.
    fn text(&mut self, text: &str, style: &PieceStyle) {
        let room = (self.right - self.left) as u32;

        for chunk in chunks(text) {
            if chunk == "\n" {
                self.end_row();
                self.offset += 1;
                self.row_start = self.offset;
                continue;
            }

            let word = self.metrics.text_width(&style.font, chunk.trim_end());

            if self.x > self.left && self.x + word as i32 > self.right {
                self.end_row();
            }

            if word <= room {
                self.place(chunk, style);
                continue;
            }

            let mut rest = chunk;

            while !rest.is_empty() {
                let space = (self.right - self.x).max(1) as u32;
                let cut = self.fit(rest, &style.font, space);

                self.place(&rest[..cut], style);
                rest = &rest[cut..];

                if !rest.is_empty() {
                    self.end_row();
                }
            }
        }
    }

    /// Places an image on the current row, on the next one if it does not fit, and no wider
    /// than the row.
    ///
    /// # Arguments
    ///
    /// * `run` - The image's run.
    /// * `style` - Its style.
    fn image(&mut self, run: &Run, style: &PieceStyle) {
        let Some(image) = &run.image else {
            return;
        };
        let natural = image
            .size
            .or_else(|| self.metrics.image_size(&image.path))
            .filter(|size| size.w > 0 && size.h > 0)
            .unwrap_or(UNKNOWN_IMAGE);
        let room = (self.right - self.left) as u32;
        let fitted = if natural.w > room {
            let h = u64::from(natural.h) * u64::from(room) / u64::from(natural.w);

            size(room, (h as u32).max(1))
        } else {
            natural
        };

        if self.x > self.left && self.x + fitted.w as i32 > self.right {
            self.end_row();
        }

        self.out.pieces.push(Piece {
            x: self.x,
            w: fitted.w,
            h: fitted.h,
            content: Content::Image(image.path.clone()),
            style: style.clone(),
            start: self.offset,
            advances: vec![0, fitted.w],
        });
        self.offset += 1;
        self.x += fitted.w as i32;
        self.row_h = self.row_h.max(fitted.h);
    }

    /// Returns how a run is drawn in a paragraph.
    ///
    /// # Arguments
    ///
    /// * `style` - The run's style.
    /// * `size` - The paragraph's font size.
    /// * `heading` - Whether the paragraph is a heading: bold.
    /// * `block` - Whether the paragraph is a code block: the code font, without the fill.
    ///
    /// # Returns
    ///
    /// The piece style.
    fn style(&self, style: &CharStyle, size: u16, heading: bool, block: bool) -> PieceStyle {
        let size = style.size.unwrap_or(size).max(1);
        let mut bits = FontStyle::NORMAL;

        if heading || style.bold {
            bits = bits | FontStyle::BOLD;
        }

        if style.italic {
            bits = bits | FontStyle::ITALIC;
        }

        let font = match (&style.family, block || style.code) {
            (_, true) => self.fonts.code.with_size(size).with_style(bits),
            (Some(family), false) => Font::new(family, size, bits),
            (None, false) => self.fonts.body.with_size(size).with_style(bits),
        };

        PieceStyle {
            font,
            color: style.color,
            underline: style.underline,
            shaded: style.code && !block,
            link: style.link.is_some(),
        }
    }

    /// Lays out one paragraph.
    ///
    /// # Arguments
    ///
    /// * `paragraph` - The paragraph.
    /// * `marker` - Its list marker, if it is an item.
    /// * `width` - The content width.
    fn paragraph(&mut self, paragraph: &Paragraph, marker: Option<ListMarker>, width: u32) {
        let width = width as i32;
        let (font_size, heading) = match paragraph.kind {
            ParagraphKind::Heading(level) => (heading_size(level), true),
            _ => (BODY_SIZE, false),
        };
        let block = paragraph.kind == ParagraphKind::Code;
        let top = self.y;

        self.minimum = line_height(font_size);
        self.alignment = paragraph.alignment;

        match paragraph.kind {
            ParagraphKind::Rule => {
                self.out
                    .decorations
                    .push(Decoration::Rule(self.y + RULE_HEIGHT as i32 / 2));
                self.minimum = RULE_HEIGHT;
                self.alignment = TextJustify::Leading;
                self.begin(0, width);
            }
            ParagraphKind::Code => {
                self.y += CODE_PADDING as i32;
                self.alignment = TextJustify::Leading;
                self.begin(CODE_PADDING as i32, width - CODE_PADDING as i32);
            }
            ParagraphKind::Bullet | ParagraphKind::Numbered => {
                let left = (LIST_INDENT * (u32::from(paragraph.depth) + 1)) as i32;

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

                self.begin(left, width);
            }
            ParagraphKind::Body | ParagraphKind::Heading(_) => self.begin(0, width),
        }

        for run in &paragraph.runs {
            let style = self.style(&run.style, font_size, heading, block);

            if run.image.is_some() {
                self.image(run, &style);
            } else {
                self.text(&run.text, &style);
            }
        }

        self.end_row();

        if block {
            self.y += CODE_PADDING as i32;
            self.out.decorations.push(Decoration::CodeBox(Rect::new(
                0,
                top,
                width as u32,
                (self.y - top) as u32,
            )));
        }
    }
}

/// Lays a document out for a width.
///
/// # Arguments
///
/// * `document` - The document.
/// * `width` - The content width, in pixels.
/// * `fonts` - The body and code fonts.
/// * `metrics` - Measures text and images.
///
/// # Returns
///
/// The layout: a row or more for each paragraph.
pub(crate) fn lay_out(
    document: &Document,
    width: u32,
    fonts: Fonts<'_>,
    metrics: &mut dyn Metrics,
) -> Layout {
    let width = width.max(1);
    let paragraphs = document.paragraphs();
    let mut builder = Builder {
        out: Layout {
            width,
            ..Layout::default()
        },
        metrics,
        fonts,
        y: 0,
        offset: 0,
        x: 0,
        row_h: 0,
        row_start: 0,
        row_first: 0,
        left: 0,
        right: width as i32,
        minimum: line_height(BODY_SIZE),
        alignment: TextJustify::Leading,
    };
    let mut previous: Option<&Paragraph> = None;

    for (paragraph, marker) in paragraphs.iter().zip(markers(paragraphs)) {
        if let Some(previous) = previous {
            let items = previous.is_item() && paragraph.is_item();

            builder.y += if items { ITEM_GAP } else { BLOCK_GAP } as i32;
            builder.offset += 1;
        }

        builder.paragraph(paragraph, marker, width);
        previous = Some(paragraph);
    }

    let mut layout = builder.out;

    layout.height = builder.y.max(0) as u32;
    layout
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rich_text_editor::document::Image;
    use pushrod::geometry::point;

    /// Lays a document out for a width with estimated widths: seven pixels a body character.
    fn estimated(document: &Document, width: u32) -> Layout {
        let font = Font::default().with_size(BODY_SIZE);

        lay_out(
            document,
            width,
            Fonts {
                body: &font,
                code: &font,
            },
            &mut Estimate,
        )
    }

    #[test]
    fn every_paragraph_has_a_row_even_when_empty() {
        let document = Document::from_paragraphs([
            Paragraph::default().with(Run::new("ab")),
            Paragraph::default(),
            Paragraph::new(ParagraphKind::Rule),
            Paragraph::default().with(Run::new("cd")),
        ]);
        let layout = estimated(&document, 300);
        let starts = layout
            .rows
            .iter()
            .map(|row| (row.start, row.end))
            .collect::<Vec<_>>();

        assert_eq!(starts, [(0, 2), (3, 3), (4, 4), (5, 7)]);
        assert_eq!(layout.rows[1].h, line_height(BODY_SIZE));
        assert_eq!(layout.rows[2].h, RULE_HEIGHT);
        assert!(matches!(layout.decorations[0], Decoration::Rule(_)));
    }

    #[test]
    fn the_caret_follows_the_text_across_wraps_and_line_breaks() {
        let document =
            Document::from_paragraphs([Paragraph::default().with(Run::new("aaaa bbbb\ncc"))]);
        // "aaaa " and "bbbb" take 63 pixels, more than 60: the text wraps after the space.
        let layout = estimated(&document, 60);
        let line = line_height(BODY_SIZE) as i32;

        assert_eq!(layout.rows.len(), 3);
        assert_eq!(layout.caret(0), CaretPlace { x: 0, y: 0, h: 21 });
        assert_eq!(layout.caret(2).x, 14);
        // Where the line wraps, the caret is at the start of the next row.
        assert_eq!(
            layout.caret(5),
            CaretPlace {
                x: 0,
                y: line,
                h: 21
            }
        );
        assert_eq!(layout.caret(9).x, 28);
        assert_eq!(
            layout.caret(10),
            CaretPlace {
                x: 0,
                y: 2 * line,
                h: 21
            }
        );
        assert_eq!(layout.caret(12).x, 14);
        assert_eq!(layout.row_of(4), 0);
        assert_eq!(layout.row_of(9), 1);
        assert_eq!(layout.row_of(99), 2);
    }

    #[test]
    fn points_map_to_the_nearest_character_on_their_row() {
        let document = Document::from_paragraphs([
            Paragraph::default().with(Run::new("abcd")),
            Paragraph::default(),
            Paragraph::default().with(Run::new("ef")),
        ]);
        let layout = estimated(&document, 300);
        let second = layout.rows[1].y + 3;

        assert_eq!(layout.offset_at(point(-5, 3)), 0);
        assert_eq!(layout.offset_at(point(8, 3)), 1);
        assert_eq!(layout.offset_at(point(200, 3)), 4);
        assert_eq!(layout.offset_at(point(50, second)), 5);
        assert_eq!(layout.offset_at(point(200, 9_000)), 8);
        assert_eq!(layout.offset_on(2, 6), 7);
    }

    #[test]
    fn alignment_moves_the_rows_between_the_edges() {
        let line = |alignment| {
            let document = Document::from_paragraphs([Paragraph::default()
                .aligned(alignment)
                .with(Run::new("abcd"))]);

            estimated(&document, 100).pieces[0].x
        };

        assert_eq!(line(TextJustify::Leading), 0);
        assert_eq!(line(TextJustify::Center), 36);
        assert_eq!(line(TextJustify::Trailing), 72);

        let empty = Document::from_paragraphs([Paragraph::default().aligned(TextJustify::Center)]);

        assert_eq!(estimated(&empty, 100).caret(0).x, 50);
    }

    #[test]
    fn items_are_indented_and_marked_and_code_is_boxed() {
        let document = Document::from_paragraphs([
            Paragraph::new(ParagraphKind::Numbered).with(Run::new("one")),
            Paragraph::new(ParagraphKind::Bullet)
                .nested(1)
                .with(Run::new("inner")),
            Paragraph::new(ParagraphKind::Code).with(Run::new("a\nb")),
        ]);
        let layout = estimated(&document, 300);

        assert_eq!(layout.pieces[0].x, LIST_INDENT as i32);
        assert_eq!(layout.pieces[1].x, 2 * LIST_INDENT as i32);
        assert_eq!(layout.rows[1].y, layout.rows[0].h as i32 + ITEM_GAP as i32);
        assert!(matches!(
            &layout.decorations[0],
            Decoration::Marker { text, .. } if text == "1."
        ));
        assert!(matches!(
            &layout.decorations[1],
            Decoration::Marker { text, .. } if text == "•"
        ));
        assert_eq!(layout.pieces[2].x, CODE_PADDING as i32);
        assert!(matches!(
            layout.decorations[2],
            Decoration::CodeBox(bounds) if bounds.h == 2 * 21 + 2 * CODE_PADDING
        ));
    }

    #[test]
    fn runs_keep_their_own_size_color_and_family_and_headings_are_bold() {
        let big = CharStyle {
            size: Some(28),
            color: Some(Color::RED),
            family: Some("Serif".to_string()),
            underline: true,
            ..CharStyle::default()
        };
        let document = Document::from_paragraphs([
            Paragraph::new(ParagraphKind::Heading(1)).with(Run::new("Title")),
            Paragraph::default()
                .with(Run::new("small "))
                .with(Run::styled("big", big)),
        ]);
        let layout = estimated(&document, 300);

        assert_eq!(layout.pieces[0].style.font.size(), 22);
        assert!(
            layout.pieces[0]
                .style
                .font
                .style()
                .contains(FontStyle::BOLD)
        );
        assert_eq!(layout.pieces[2].style.font.family(), "Serif");
        assert_eq!(layout.pieces[2].style.color, Some(Color::RED));
        assert!(layout.pieces[2].style.underline);
        // The row is as tall as its tallest piece.
        assert_eq!(layout.rows[1].h, line_height(28));
    }

    #[test]
    fn an_image_takes_one_character_and_shrinks_to_the_width() {
        let image = |w, h| {
            Run::image(Image {
                path: "wide.png".to_string(),
                alt: "wide".to_string(),
                size: Some(size(w, h)),
            })
        };
        let document = Document::from_paragraphs([Paragraph::default()
            .with(Run::new("a"))
            .with(image(40, 30))
            .with(Run::new("b"))
            .with(image(400, 100))]);
        let layout = estimated(&document, 200);

        assert_eq!(
            layout.pieces[1].content,
            Content::Image("wide.png".to_string())
        );
        assert_eq!((layout.pieces[1].start, layout.pieces[1].end()), (1, 2));
        assert_eq!(layout.rows[0].h, 30);
        // The second image is wider than the row: it goes on the next one, shrunk to fit.
        assert_eq!((layout.pieces[3].w, layout.pieces[3].h), (200, 50));
        assert_eq!(layout.rows.len(), 2);
        assert_eq!(layout.caret(4).x, 200);
    }
}
