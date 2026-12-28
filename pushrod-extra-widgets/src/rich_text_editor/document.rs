// Rich Text Editor: the document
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

//! The document a [`RichTextEditor`](super::RichTextEditor) edits: paragraphs of styled runs.
//!
//! It holds what the rich text view's [`Block`]s hold (headings, paragraphs, list items, code
//! blocks, rules, bold, italic, code, and links), and what an editor adds: underline, a font
//! family, a size, a color, images, and alignment.  [`Document::from_blocks`] and
//! [`Document::to_blocks`] go between the two.
//!
//! Places in a document are character offsets into [`Document::text`]: the paragraphs' texts,
//! with one line break between two paragraphs.  An image counts as one character.

use pushrod::color::Color;
use pushrod::geometry::Size;
use pushrod::paint::TextJustify;

use super::{html, markdown};
use crate::rich_text_view::{Block, ListMarker, Span};

/// The deepest a list item nests: 0 is a top-level list.
pub const MAX_DEPTH: u8 = 7;

/// The character that stands for an image in a paragraph's text (U+FFFC, the object replacement
/// character).
pub const IMAGE_CHARACTER: char = '\u{FFFC}';

/// A picture in the text.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Image {
    /// The image file's path, as the painter loads it.
    pub path: String,
    /// The text that describes the picture: what plain text and a screen reader get.
    pub alt: String,
    /// The size it is drawn at, or `None` for the picture's own size.
    pub size: Option<Size>,
}

/// How characters look.  The default is the editor's body text.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CharStyle {
    /// Whether they are bold.
    pub bold: bool,
    /// Whether they are italic.
    pub italic: bool,
    /// Whether they are underlined.
    pub underline: bool,
    /// Whether they are code: drawn in the code font, on a shaded background.
    pub code: bool,
    /// The font family, or `None` for the editor's font.
    pub family: Option<String>,
    /// The font size, or `None` for the paragraph's size.
    pub size: Option<u16>,
    /// The text color, or `None` for the editor's text color.
    pub color: Option<Color>,
    /// The link's destination, or `None` for text that is not a link.
    pub link: Option<String>,
}

/// A run of text in one style, or one image.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Run {
    /// The text.  A line break (`\n`) starts a new line within the paragraph.  For an image it
    /// is [`IMAGE_CHARACTER`].
    pub text: String,
    /// The style.
    pub style: CharStyle,
    /// The image, or `None` for text.
    pub image: Option<Image>,
}

impl Run {
    /// Creates a run of text in the body style.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// The run.
    pub fn new(text: impl Into<String>) -> Self {
        Self::styled(text, CharStyle::default())
    }

    /// Creates a run of text in a style.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    /// * `style` - The style.
    ///
    /// # Returns
    ///
    /// The run.
    pub fn styled(text: impl Into<String>, style: CharStyle) -> Self {
        Self {
            text: text.into(),
            style,
            image: None,
        }
    }

    /// Creates a run that is one image.
    ///
    /// # Arguments
    ///
    /// * `image` - The image.
    ///
    /// # Returns
    ///
    /// The run; its text is [`IMAGE_CHARACTER`].
    pub fn image(image: Image) -> Self {
        Self {
            text: IMAGE_CHARACTER.to_string(),
            style: CharStyle::default(),
            image: Some(image),
        }
    }

    /// Returns the run's length.
    ///
    /// # Returns
    ///
    /// The number of characters.
    fn len(&self) -> usize {
        self.text.chars().count()
    }

    /// Returns a part of the run, in the same style.
    ///
    /// # Arguments
    ///
    /// * `from` - The first character.
    /// * `to` - One past the last character.
    ///
    /// # Returns
    ///
    /// The part.
    fn part(&self, from: usize, to: usize) -> Run {
        Run {
            text: self.text.chars().skip(from).take(to - from).collect(),
            style: self.style.clone(),
            image: self.image.clone(),
        }
    }
}

/// What a paragraph is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ParagraphKind {
    /// Body text.
    #[default]
    Body,
    /// A heading of a level, 1 (largest) to 6: larger and bold.
    Heading(u8),
    /// An item of a bulleted list.
    Bullet,
    /// An item of a numbered list.  Items are numbered from 1.
    Numbered,
    /// A code block: the code font, on a shaded, framed background.
    Code,
    /// A horizontal rule.  It has no text.
    Rule,
}

/// A paragraph: a kind, an alignment, and runs of styled text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paragraph {
    /// What the paragraph is.
    pub kind: ParagraphKind,
    /// Where its lines sit between the edges.
    pub alignment: TextJustify,
    /// How deep a list item nests, 0 to [`MAX_DEPTH`]; 0 for a paragraph that is not one.
    pub depth: u8,
    /// The text, run by run.
    pub runs: Vec<Run>,
}

impl Default for Paragraph {
    /// Creates an empty body paragraph.
    ///
    /// # Returns
    ///
    /// The paragraph.
    fn default() -> Self {
        Self::new(ParagraphKind::Body)
    }
}

impl Paragraph {
    /// Creates an empty paragraph, aligned left.
    ///
    /// # Arguments
    ///
    /// * `kind` - What the paragraph is.
    ///
    /// # Returns
    ///
    /// The paragraph.
    pub fn new(kind: ParagraphKind) -> Self {
        Self {
            kind,
            alignment: TextJustify::Leading,
            depth: 0,
            runs: Vec::new(),
        }
    }

    /// Adds a run to the end.
    ///
    /// # Arguments
    ///
    /// * `run` - The run.
    ///
    /// # Returns
    ///
    /// The paragraph, for chaining.
    #[must_use]
    pub fn with(mut self, run: Run) -> Self {
        self.runs.push(run);
        self
    }

    /// Sets the alignment.
    ///
    /// # Arguments
    ///
    /// * `alignment` - Where the lines sit between the edges.
    ///
    /// # Returns
    ///
    /// The paragraph, for chaining.
    #[must_use]
    pub fn aligned(mut self, alignment: TextJustify) -> Self {
        self.alignment = alignment;
        self
    }

    /// Sets how deep a list item nests.
    ///
    /// # Arguments
    ///
    /// * `depth` - The depth, 0 to [`MAX_DEPTH`].
    ///
    /// # Returns
    ///
    /// The paragraph, for chaining.
    #[must_use]
    pub fn nested(mut self, depth: u8) -> Self {
        self.depth = depth;
        self
    }

    /// Returns the paragraph's text without styles.
    ///
    /// # Returns
    ///
    /// The text; an image is [`IMAGE_CHARACTER`].
    pub fn text(&self) -> String {
        self.runs.iter().map(|run| run.text.as_str()).collect()
    }

    /// Returns the paragraph's length.
    ///
    /// # Returns
    ///
    /// The number of characters.
    pub fn len(&self) -> usize {
        self.runs.iter().map(Run::len).sum()
    }

    /// Returns whether the paragraph has no text.
    ///
    /// # Returns
    ///
    /// `true` if it has no characters.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns whether the paragraph is a list item.
    ///
    /// # Returns
    ///
    /// `true` for a bulleted or numbered item.
    pub fn is_item(&self) -> bool {
        matches!(self.kind, ParagraphKind::Bullet | ParagraphKind::Numbered)
    }

    /// Returns a paragraph of the same kind, alignment, and depth, without text.
    ///
    /// # Returns
    ///
    /// The empty paragraph.
    pub(crate) fn shell(&self) -> Paragraph {
        Paragraph {
            runs: Vec::new(),
            ..self.clone()
        }
    }

    /// Returns the runs between two characters.
    ///
    /// # Arguments
    ///
    /// * `from` - The first character.
    /// * `to` - One past the last character.
    ///
    /// # Returns
    ///
    /// The runs, cut at the two ends.
    pub(crate) fn slice(&self, from: usize, to: usize) -> Vec<Run> {
        let mut out = Vec::new();
        let mut at = 0;

        for run in &self.runs {
            let end = at + run.len();
            let (first, last) = (from.max(at), to.min(end));

            if first < last {
                out.push(run.part(first - at, last - at));
            }

            at = end;
        }

        out
    }

    /// Changes the style of the characters between two places.
    ///
    /// # Arguments
    ///
    /// * `from` - The first character.
    /// * `to` - One past the last character.
    /// * `change` - Changes a style.
    fn restyle(&mut self, from: usize, to: usize, change: &dyn Fn(&mut CharStyle)) {
        let len = self.len();
        let mut runs = self.slice(0, from);
        let mut middle = self.slice(from, to);

        for run in &mut middle {
            change(&mut run.style);
        }

        runs.append(&mut middle);
        runs.append(&mut self.slice(to, len));
        self.runs = runs;
        self.normalize();
    }

    /// Puts the paragraph in order: empty runs are dropped, neighbors in one style are joined, a
    /// rule with text becomes body text, and the level and depth are brought within their limits.
    pub(crate) fn normalize(&mut self) {
        let mut runs: Vec<Run> = Vec::with_capacity(self.runs.len());

        for run in self.runs.drain(..) {
            if run.text.is_empty() {
                continue;
            }

            match runs.last_mut() {
                Some(last)
                    if last.image.is_none() && run.image.is_none() && last.style == run.style =>
                {
                    last.text.push_str(&run.text);
                }
                _ => runs.push(run),
            }
        }

        self.runs = runs;

        if self.kind == ParagraphKind::Rule && !self.runs.is_empty() {
            self.kind = ParagraphKind::Body;
        }

        if let ParagraphKind::Heading(level) = self.kind {
            self.kind = ParagraphKind::Heading(level.clamp(1, 6));
        }

        self.depth = if self.is_item() {
            self.depth.min(MAX_DEPTH)
        } else {
            0
        };
    }
}

/// A document: one paragraph or more.  See the [module documentation](self).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// The paragraphs, in order; never empty.
    paragraphs: Vec<Paragraph>,
}

impl Default for Document {
    /// Creates an empty document.
    ///
    /// # Returns
    ///
    /// The document.
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    /// Creates an empty document: one empty body paragraph.
    ///
    /// # Returns
    ///
    /// The document.
    pub fn new() -> Self {
        Self {
            paragraphs: vec![Paragraph::default()],
        }
    }

    /// Creates a document of paragraphs.
    ///
    /// # Arguments
    ///
    /// * `paragraphs` - The paragraphs, in order.  None makes an empty document.
    ///
    /// # Returns
    ///
    /// The document, with each paragraph's runs joined where their styles match.
    pub fn from_paragraphs(paragraphs: impl IntoIterator<Item = Paragraph>) -> Self {
        let mut paragraphs = paragraphs.into_iter().collect::<Vec<_>>();

        paragraphs.iter_mut().for_each(Paragraph::normalize);

        if paragraphs.is_empty() {
            paragraphs.push(Paragraph::default());
        }

        Self { paragraphs }
    }

    /// Creates a document from the rich text view's blocks.  A further paragraph of a list item
    /// joins the item after a line break.
    ///
    /// # Arguments
    ///
    /// * `blocks` - The blocks, in order.
    ///
    /// # Returns
    ///
    /// The document.
    pub fn from_blocks(blocks: &[Block]) -> Self {
        let runs = |spans: &[Span]| spans.iter().map(run_of).collect::<Vec<_>>();
        let mut paragraphs: Vec<Paragraph> = Vec::new();

        for block in blocks {
            let (kind, depth, runs) = match block {
                Block::Heading { level, spans } => (ParagraphKind::Heading(*level), 0, runs(spans)),
                Block::Paragraph(spans) => (ParagraphKind::Body, 0, runs(spans)),
                Block::Item {
                    marker: Some(ListMarker::Bullet),
                    depth,
                    spans,
                } => (ParagraphKind::Bullet, *depth, runs(spans)),
                Block::Item {
                    marker: Some(ListMarker::Number(_)),
                    depth,
                    spans,
                } => (ParagraphKind::Numbered, *depth, runs(spans)),
                Block::Item {
                    marker: None,
                    spans,
                    ..
                } => {
                    match paragraphs.last_mut() {
                        Some(item) if item.is_item() => {
                            item.runs.push(Run::new("\n"));
                            item.runs.append(&mut runs(spans));
                        }
                        _ => paragraphs.push(Paragraph {
                            runs: runs(spans),
                            ..Paragraph::default()
                        }),
                    }

                    continue;
                }
                Block::Code(code) => (ParagraphKind::Code, 0, vec![Run::new(code.as_str())]),
                Block::Rule => (ParagraphKind::Rule, 0, Vec::new()),
            };

            paragraphs.push(Paragraph {
                kind,
                alignment: TextJustify::Leading,
                depth,
                runs,
            });
        }

        Self::from_paragraphs(paragraphs)
    }

    /// Returns the document as the rich text view's blocks, to show it in a
    /// [`RichTextView`](crate::RichTextView).  What the view does not show is left out:
    /// underline, fonts, sizes, colors, and alignment; an image becomes its describing text, and
    /// an empty paragraph is dropped.
    ///
    /// # Returns
    ///
    /// The blocks, in order.
    pub fn to_blocks(&self) -> Vec<Block> {
        let markers = markers(&self.paragraphs);
        let mut blocks = Vec::new();

        for (paragraph, marker) in self.paragraphs.iter().zip(markers) {
            let spans = paragraph.runs.iter().map(span_of).collect::<Vec<_>>();

            match paragraph.kind {
                ParagraphKind::Rule => blocks.push(Block::Rule),
                ParagraphKind::Code => blocks.push(Block::Code(paragraph.text())),
                _ if spans.is_empty() => {}
                ParagraphKind::Heading(level) => blocks.push(Block::Heading { level, spans }),
                ParagraphKind::Body => blocks.push(Block::Paragraph(spans)),
                ParagraphKind::Bullet | ParagraphKind::Numbered => blocks.push(Block::Item {
                    marker,
                    depth: paragraph.depth,
                    spans,
                }),
            }
        }

        blocks
    }

    /// Creates a document from Markdown: headings, paragraphs, bold, italic, `code` spans,
    /// links, images, bulleted and numbered lists, code blocks, rules, and line breaks.  Block
    /// quotes become body paragraphs, HTML is dropped, and tables are not parsed.
    ///
    /// # Arguments
    ///
    /// * `text` - The Markdown.
    ///
    /// # Returns
    ///
    /// The document.
    pub fn from_markdown(text: &str) -> Self {
        Self::from_paragraphs(markdown::read(text))
    }

    /// Returns the document as Markdown.  What Markdown cannot say is left out: underline,
    /// fonts, sizes, colors, alignment, an image's size, and empty paragraphs.  The rest reads
    /// back, with [`Document::from_markdown`], as the same paragraphs.
    ///
    /// # Returns
    ///
    /// The Markdown.
    pub fn to_markdown(&self) -> String {
        markdown::write(&self.paragraphs)
    }

    /// Creates a document from HTML: `<p>`, `<h1>` to `<h6>`, `<ul>`, `<ol>`, `<li>`, `<pre>`,
    /// `<hr>`, `<br>`, `<b>`, `<i>`, `<u>`, `<code>`, `<a>`, `<img>`, and `<span>` with a
    /// `font-family`, `font-size`, or `color` style.  Other tags are skipped and their text
    /// kept.
    ///
    /// # Arguments
    ///
    /// * `html` - The HTML: a whole page, or only blocks.
    ///
    /// # Returns
    ///
    /// The document.
    pub fn from_html(html: &str) -> Self {
        Self::from_paragraphs(html::read(html))
    }

    /// Returns the document as HTML: everything in it, as the tags [`Document::from_html`]
    /// reads.
    ///
    /// # Returns
    ///
    /// The HTML: the blocks only, without `<html>` or `<body>` around them.
    pub fn to_html(&self) -> String {
        html::write(&self.paragraphs)
    }

    /// Returns the paragraphs.
    ///
    /// # Returns
    ///
    /// The paragraphs, in order; at least one.
    pub fn paragraphs(&self) -> &[Paragraph] {
        &self.paragraphs
    }

    /// Returns the document's text without styles: each paragraph's text, separated by line
    /// breaks.
    ///
    /// # Returns
    ///
    /// The text.  An image is [`IMAGE_CHARACTER`], so that offsets count it as one character.
    pub fn text(&self) -> String {
        self.paragraphs
            .iter()
            .map(Paragraph::text)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Returns the document's length.
    ///
    /// # Returns
    ///
    /// The number of characters in [`Document::text`].
    pub fn len(&self) -> usize {
        length(&self.paragraphs)
    }

    /// Returns whether the document has no text.
    ///
    /// # Returns
    ///
    /// `true` if it is one paragraph without characters.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Finds the paragraph an offset is in.
    ///
    /// # Arguments
    ///
    /// * `offset` - The offset into [`Document::text`]; one past the end is the end.
    ///
    /// # Returns
    ///
    /// The paragraph's index, and the offset within it.
    pub(crate) fn position(&self, offset: usize) -> (usize, usize) {
        let mut rest = offset;

        for (index, paragraph) in self.paragraphs.iter().enumerate() {
            let len = paragraph.len();

            if rest <= len {
                return (index, rest);
            }

            rest -= len + 1;
        }

        let last = self.paragraphs.len() - 1;

        (last, self.paragraphs[last].len())
    }

    /// Returns the offset of a paragraph's first character.
    ///
    /// # Arguments
    ///
    /// * `paragraph` - The paragraph's index.
    ///
    /// # Returns
    ///
    /// The offset into [`Document::text`].
    pub(crate) fn start_of(&self, paragraph: usize) -> usize {
        self.paragraphs[..paragraph.min(self.paragraphs.len())]
            .iter()
            .map(|paragraph| paragraph.len() + 1)
            .sum()
    }

    /// Returns the style text typed at an offset takes: that of the character before it in its
    /// paragraph, or else of the character after it.
    ///
    /// # Arguments
    ///
    /// * `offset` - The offset.
    ///
    /// # Returns
    ///
    /// The style; the body style in an empty paragraph.
    pub(crate) fn style_at(&self, offset: usize) -> CharStyle {
        let (index, column) = self.position(offset);
        let paragraph = &self.paragraphs[index];
        let near = if column > 0 {
            paragraph.slice(column - 1, column)
        } else {
            paragraph.slice(0, 1)
        };

        near.into_iter()
            .next()
            .map(|run| run.style)
            .unwrap_or_default()
    }

    /// Returns a copy of the text between two offsets, with its styles.
    ///
    /// # Arguments
    ///
    /// * `start` - The first character.
    /// * `end` - One past the last character.
    ///
    /// # Returns
    ///
    /// The paragraphs, the first and last cut at the two ends; none for an empty range.
    pub(crate) fn fragment(&self, start: usize, end: usize) -> Vec<Paragraph> {
        if start >= end {
            return Vec::new();
        }

        let (first, from) = self.position(start);
        let (last, to) = self.position(end);

        (first..=last)
            .map(|index| {
                let paragraph = &self.paragraphs[index];
                let a = if index == first { from } else { 0 };
                let b = if index == last { to } else { paragraph.len() };
                let mut part = paragraph.shell();

                part.runs = paragraph.slice(a, b);
                part
            })
            .collect()
    }

    /// Replaces the text between two offsets: the one change every edit of the text is made of.
    ///
    /// A fragment of one paragraph goes into the paragraph at `start`.  A longer one splits it:
    /// the fragment's first paragraph joins the text before `start`, its last the text after
    /// `end`, and the ones between keep their kinds.  A paragraph that keeps no text of its own
    /// takes the kind of the text that fills it.
    ///
    /// # Arguments
    ///
    /// * `start` - The first character replaced.
    /// * `end` - One past the last character replaced; `start` to insert.
    /// * `fragment` - What goes in; none to delete.
    ///
    /// # Returns
    ///
    /// The offset just past what went in.
    pub(crate) fn replace(&mut self, start: usize, end: usize, fragment: &[Paragraph]) -> usize {
        let start = start.min(self.len());
        let end = end.clamp(start, self.len());
        let (first, from) = self.position(start);
        let (last, to) = self.position(end);
        let head = self.paragraphs[first].slice(0, from);
        let tail = self.paragraphs[last].slice(to, self.paragraphs[last].len());
        let mut filled = Vec::with_capacity(fragment.len().max(1));

        match fragment {
            [] | [_] => {
                let source = if head.is_empty() && first != last {
                    &self.paragraphs[last]
                } else {
                    &self.paragraphs[first]
                };
                let mut joined = source.shell();

                joined.runs = head;

                if let Some(only) = fragment.first() {
                    joined.runs.extend(only.runs.iter().cloned());
                }

                joined.runs.extend(tail);
                filled.push(joined);
            }
            [front, middle @ .., back] => {
                let mut opening = if head.is_empty() {
                    front.shell()
                } else {
                    self.paragraphs[first].shell()
                };
                let mut closing = back.shell();

                opening.runs = head;
                opening.runs.extend(front.runs.iter().cloned());
                closing.runs = back.runs.clone();
                closing.runs.extend(tail);
                filled.push(opening);
                filled.extend(middle.iter().cloned());
                filled.push(closing);
            }
        }

        filled.iter_mut().for_each(Paragraph::normalize);
        self.paragraphs.splice(first..=last, filled);

        start + length(fragment)
    }

    /// Changes the style of the characters between two offsets.
    ///
    /// # Arguments
    ///
    /// * `start` - The first character.
    /// * `end` - One past the last character.
    /// * `change` - Changes a style.
    pub(crate) fn restyle(&mut self, start: usize, end: usize, change: &dyn Fn(&mut CharStyle)) {
        if start >= end {
            return;
        }

        let (first, from) = self.position(start);
        let (last, to) = self.position(end);

        for (index, paragraph) in self.paragraphs[first..=last].iter_mut().enumerate() {
            let index = first + index;
            let a = if index == first { from } else { 0 };
            let b = if index == last { to } else { paragraph.len() };

            paragraph.restyle(a, b, change);
        }
    }

    /// Changes the paragraphs that hold the text between two offsets.
    ///
    /// # Arguments
    ///
    /// * `start` - The first character.
    /// * `end` - One past the last character; `start` for the one paragraph `start` is in.
    /// * `change` - Changes a paragraph.
    pub(crate) fn reshape(&mut self, start: usize, end: usize, change: &dyn Fn(&mut Paragraph)) {
        let (first, _) = self.position(start);
        let (last, _) = self.position(end.max(start));

        for paragraph in &mut self.paragraphs[first..=last] {
            change(paragraph);
            paragraph.normalize();
        }
    }

    /// Returns whether every character between two offsets passes a test.
    ///
    /// # Arguments
    ///
    /// * `start` - The first character.
    /// * `end` - One past the last character.
    /// * `test` - Tests a style.
    ///
    /// # Returns
    ///
    /// `true` if there is a character and all pass; `false` for an empty range.
    pub(crate) fn every(
        &self,
        start: usize,
        end: usize,
        test: &dyn Fn(&CharStyle) -> bool,
    ) -> bool {
        let runs = self
            .fragment(start, end)
            .into_iter()
            .flat_map(|paragraph| paragraph.runs)
            .collect::<Vec<_>>();

        !runs.is_empty() && runs.iter().all(|run| test(&run.style))
    }
}

/// Returns the length of paragraphs as text: their characters and the line breaks between them.
///
/// # Arguments
///
/// * `paragraphs` - The paragraphs.
///
/// # Returns
///
/// The number of characters.
pub(crate) fn length(paragraphs: &[Paragraph]) -> usize {
    paragraphs.iter().map(Paragraph::len).sum::<usize>() + paragraphs.len().saturating_sub(1)
}

/// Returns paragraphs as plain text, for the clipboard.
///
/// # Arguments
///
/// * `paragraphs` - The paragraphs.
///
/// # Returns
///
/// Their texts, separated by line breaks, with each image's describing text in its place.
pub(crate) fn plain_text(paragraphs: &[Paragraph]) -> String {
    paragraphs
        .iter()
        .map(|paragraph| {
            paragraph
                .runs
                .iter()
                .map(|run| match &run.image {
                    Some(image) => image.alt.as_str(),
                    None => run.text.as_str(),
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Turns plain text into paragraphs in one style, one for each line.
///
/// # Arguments
///
/// * `text` - The text; `\r\n` and `\r` count as line breaks.
/// * `style` - The style of every character.
/// * `shell` - The paragraph each line copies its kind, alignment, and depth from.
///
/// # Returns
///
/// The paragraphs: at least one.
pub(crate) fn lines_of(text: &str, style: &CharStyle, shell: &Paragraph) -> Vec<Paragraph> {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(|line| shell.shell().with(Run::styled(line, style.clone())))
        .collect()
}

/// Returns the marker in front of each paragraph.  Numbered items count from 1 at each depth,
/// and start again after anything that is not an item of their list.
///
/// # Arguments
///
/// * `paragraphs` - The paragraphs.
///
/// # Returns
///
/// A marker for each list item, `None` for the other paragraphs.
pub(crate) fn markers(paragraphs: &[Paragraph]) -> Vec<Option<ListMarker>> {
    let mut counters: Vec<u64> = Vec::new();

    paragraphs
        .iter()
        .map(|paragraph| {
            let depth = usize::from(paragraph.depth);

            if !paragraph.is_item() {
                counters.clear();
                return None;
            }

            counters.truncate(depth + 1);
            counters.resize(depth + 1, 0);

            if paragraph.kind == ParagraphKind::Bullet {
                counters[depth] = 0;
                Some(ListMarker::Bullet)
            } else {
                counters[depth] += 1;
                Some(ListMarker::Number(counters[depth]))
            }
        })
        .collect()
}

/// Turns a span of the rich text view into a run.
///
/// # Arguments
///
/// * `span` - The span.
///
/// # Returns
///
/// The run: the same text, bold, italic, code, and link.
fn run_of(span: &Span) -> Run {
    Run::styled(
        span.text.as_str(),
        CharStyle {
            bold: span.bold,
            italic: span.italic,
            code: span.code,
            link: span.link.clone(),
            ..CharStyle::default()
        },
    )
}

/// Turns a run into a span of the rich text view.
///
/// # Arguments
///
/// * `run` - The run.
///
/// # Returns
///
/// The span: the text (an image's describing text), bold, italic, code, and link.
fn span_of(run: &Run) -> Span {
    Span {
        text: match &run.image {
            Some(image) => image.alt.clone(),
            None => run.text.clone(),
        },
        bold: run.style.bold,
        italic: run.style.italic,
        code: run.style.code,
        link: run.style.link.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bold style.
    fn bold() -> CharStyle {
        CharStyle {
            bold: true,
            ..CharStyle::default()
        }
    }

    /// A heading "Title", a body paragraph "Hello world" with "world" bold, and a bullet "item".
    fn sample() -> Document {
        Document::from_paragraphs([
            Paragraph::new(ParagraphKind::Heading(1)).with(Run::new("Title")),
            Paragraph::default()
                .with(Run::new("Hello "))
                .with(Run::styled("world", bold())),
            Paragraph::new(ParagraphKind::Bullet).with(Run::new("item")),
        ])
    }

    #[test]
    fn offsets_count_a_line_break_between_paragraphs() {
        let doc = sample();

        assert_eq!(doc.text(), "Title\nHello world\nitem");
        assert_eq!(doc.len(), 22);
        assert_eq!(doc.position(0), (0, 0));
        assert_eq!(doc.position(5), (0, 5));
        assert_eq!(doc.position(6), (1, 0));
        assert_eq!(doc.position(18), (2, 0));
        assert_eq!(doc.position(999), (2, 4));
        assert_eq!(doc.start_of(2), 18);
    }

    #[test]
    fn runs_in_one_style_are_joined_and_empty_ones_dropped() {
        let doc = Document::from_paragraphs([Paragraph::default()
            .with(Run::new("a"))
            .with(Run::new(""))
            .with(Run::new("b"))
            .with(Run::styled("c", bold()))]);

        assert_eq!(
            doc.paragraphs()[0].runs,
            [Run::new("ab"), Run::styled("c", bold())]
        );
        assert_eq!(Document::from_paragraphs([]), Document::new());
    }

    #[test]
    fn typing_goes_into_the_paragraph_in_the_given_style() {
        let mut doc = sample();
        let typed = [Paragraph::default().with(Run::styled("!", bold()))];

        assert_eq!(doc.replace(17, 17, &typed), 18);
        assert_eq!(doc.text(), "Title\nHello world!\nitem");
        assert_eq!(doc.paragraphs()[1].runs[1], Run::styled("world!", bold()));
    }

    #[test]
    fn deleting_across_paragraphs_joins_them() {
        let mut doc = sample();

        // From inside the heading to inside the body: the heading keeps its kind.
        doc.replace(3, 8, &[]);
        assert_eq!(doc.text(), "Titllo world\nitem");
        assert_eq!(doc.paragraphs()[0].kind, ParagraphKind::Heading(1));

        // From the start of the heading into the bullet: what is left is the bullet's text.
        doc.replace(0, 15, &[]);
        assert_eq!(doc.text(), "em");
        assert_eq!(doc.paragraphs()[0].kind, ParagraphKind::Bullet);
        assert_eq!(doc.paragraphs().len(), 1);
    }

    #[test]
    fn a_fragment_of_several_paragraphs_splits_the_paragraph() {
        let mut doc = Document::from_paragraphs([Paragraph::default().with(Run::new("abcd"))]);
        let pasted = [
            Paragraph::new(ParagraphKind::Heading(2)).with(Run::new("X")),
            Paragraph::new(ParagraphKind::Bullet).with(Run::new("Y")),
            Paragraph::new(ParagraphKind::Numbered).with(Run::new("Z")),
        ];
        let end = doc.replace(2, 2, &pasted);

        assert_eq!(doc.text(), "abX\nY\nZcd");
        assert_eq!(end, 7);
        assert_eq!(
            doc.paragraphs().iter().map(|p| p.kind).collect::<Vec<_>>(),
            [
                ParagraphKind::Body,
                ParagraphKind::Bullet,
                ParagraphKind::Numbered
            ]
        );

        // At the start of an empty paragraph, the first pasted paragraph keeps its kind.
        let mut empty = Document::new();

        empty.replace(0, 0, &pasted);
        assert_eq!(empty.paragraphs()[0].kind, ParagraphKind::Heading(2));
    }

    #[test]
    fn a_fragment_copies_the_range_with_styles_and_kinds() {
        let doc = sample();
        let copy = doc.fragment(3, 14);

        assert_eq!(plain_text(&copy), "le\nHello wo");
        assert_eq!(copy[0].kind, ParagraphKind::Heading(1));
        assert_eq!(copy[1].runs[1], Run::styled("wo", bold()));
        assert!(doc.fragment(4, 4).is_empty());

        let mut other = Document::new();

        other.replace(0, 0, &doc.fragment(0, doc.len()));
        assert_eq!(other, doc);
    }

    #[test]
    fn restyling_changes_only_the_range() {
        let mut doc = sample();

        assert!(!doc.every(6, 17, &|style| style.bold));
        assert!(doc.every(12, 17, &|style| style.bold));
        assert!(!doc.every(12, 12, &|style| style.bold));

        doc.restyle(3, 9, &|style| style.underline = true);

        let underlined = CharStyle {
            underline: true,
            ..CharStyle::default()
        };

        assert_eq!(
            doc.paragraphs()[0].runs,
            [Run::new("Tit"), Run::styled("le", underlined.clone())]
        );
        assert_eq!(doc.paragraphs()[1].runs[0], Run::styled("Hel", underlined));
        assert_eq!(doc.style_at(4), doc.paragraphs()[0].runs[1].style);
        assert_eq!(doc.style_at(6), doc.paragraphs()[1].runs[0].style);
        assert_eq!(doc.style_at(17), bold());
    }

    #[test]
    fn reshaping_changes_every_paragraph_the_range_touches() {
        let mut doc = sample();

        doc.reshape(8, 19, &|paragraph| {
            paragraph.kind = ParagraphKind::Numbered;
            paragraph.depth = 200;
        });

        assert_eq!(doc.paragraphs()[0].kind, ParagraphKind::Heading(1));
        assert_eq!(doc.paragraphs()[1].kind, ParagraphKind::Numbered);
        assert_eq!(doc.paragraphs()[2].depth, MAX_DEPTH);
    }

    #[test]
    fn numbers_count_from_one_at_each_depth_and_start_again_after_a_break() {
        let item = |kind, depth: u8| Paragraph::new(kind).nested(depth).with(Run::new("x"));
        let doc = Document::from_paragraphs([
            item(ParagraphKind::Numbered, 0),
            item(ParagraphKind::Numbered, 1),
            item(ParagraphKind::Numbered, 1),
            item(ParagraphKind::Bullet, 1),
            item(ParagraphKind::Numbered, 0),
            Paragraph::default().with(Run::new("break")),
            item(ParagraphKind::Numbered, 0),
        ]);

        assert_eq!(
            markers(doc.paragraphs()),
            [
                Some(ListMarker::Number(1)),
                Some(ListMarker::Number(1)),
                Some(ListMarker::Number(2)),
                Some(ListMarker::Bullet),
                Some(ListMarker::Number(2)),
                None,
                Some(ListMarker::Number(1)),
            ]
        );
    }

    #[test]
    fn the_views_blocks_go_in_and_come_back() {
        let blocks = crate::rich_text_view::parse_markdown(
            "# Notes\n\nSome **bold** and a [link](https://example.com).\n\n\
             1. one\n2. two\n   - inner\n\n```\ncode\nmore\n```\n\n---\n\nend",
        );
        let doc = Document::from_blocks(&blocks);

        assert_eq!(doc.paragraphs()[0].kind, ParagraphKind::Heading(1));
        assert_eq!(doc.paragraphs()[4].depth, 1);
        assert_eq!(doc.paragraphs()[5].kind, ParagraphKind::Code);
        assert_eq!(doc.paragraphs()[5].text(), "code\nmore");
        assert_eq!(doc.paragraphs()[6].kind, ParagraphKind::Rule);
        assert_eq!(doc.to_blocks(), blocks);
    }

    #[test]
    fn a_further_paragraph_of_an_item_joins_it_and_images_become_their_text() {
        let blocks = crate::rich_text_view::parse_markdown("- first\n\n  more\n");
        let doc = Document::from_blocks(&blocks);

        assert_eq!(doc.paragraphs().len(), 1);
        assert_eq!(doc.paragraphs()[0].text(), "first\nmore");

        let picture = Document::from_paragraphs([Paragraph::default()
            .with(Run::new("See "))
            .with(Run::image(Image {
                path: "logo.png".to_string(),
                alt: "the logo".to_string(),
                size: None,
            }))]);

        assert_eq!(picture.len(), 5);
        assert_eq!(plain_text(picture.paragraphs()), "See the logo");
        assert_eq!(
            picture.to_blocks(),
            [Block::Paragraph(vec![
                Span::new("See "),
                Span::new("the logo")
            ])]
        );
    }

    #[test]
    fn plain_text_becomes_a_paragraph_for_each_line() {
        let lines = lines_of("a\r\nb\rc", &bold(), &Paragraph::new(ParagraphKind::Bullet));

        assert_eq!(plain_text(&lines), "a\nb\nc");
        assert!(lines.iter().all(|line| line.kind == ParagraphKind::Bullet));
        assert_eq!(lines[1].runs, [Run::styled("b", bold())]);
    }
}
