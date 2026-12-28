// Rich Text View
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

//! # Rich text view
//!
//! Read-only formatted text: headings, bold and italic, lists, code, rules, and links, from
//! Markdown or from styled spans.  For help pages, release notes, license text, and error
//! explanations: text that needs a little structure, but never editing.
//!
//! `RichTextView` is a [`Composite`] with one part, the `"scroll"` bar (a standard `ScrollBar`).
//!
//! ```text
//!   ┌───────────────────────────────────┬─┐
//!   │ Release notes                     │▲│   heading: larger and bold
//!   │ Version 1.2 adds **wrapped        │█│   paragraph: bold, italic, `code` spans
//!   │ labels** and fixes:               │ │
//!   │  • Text no longer overflows       │ │   bulleted and numbered lists
//!   │ ┌───────────────────────────────┐ │ │
//!   │ │ pushrod = "1.2"               │ │ │   code block: shaded, framed
//!   │ └───────────────────────────────┘ │ │
//!   │ See the upgrade guide.            │▼│   link: underlined, LinkActivated
//!   └───────────────────────────────────┴─┘
//! ```
//!
//! - **Content** comes from [`RichTextView::markdown`] (parsed with `pulldown-cmark`), from
//!   [`RichTextView::spans`] (one paragraph of styled [`Span`]s), or from
//!   [`RichTextView::blocks`].  The Markdown subset is deliberately small: headings, paragraphs,
//!   bold, italic, `code` spans, bulleted and numbered lists, code blocks, horizontal rules, and
//!   links.  Tables are not parsed and HTML is dropped; an image shows its alternative text.
//! - **Wrapping**: the text wraps at spaces to the view's width, and a word wider than the view
//!   is broken between characters.  The view scrolls when the text is taller than it: wheel,
//!   scroll bar, Up, Down, PageUp, PageDown, Home, and End.
//! - **Selecting and copying**: drag across the text to select it, Shift-click to extend the
//!   selection, Ctrl+A selects everything, and Ctrl+C copies the selected text.
//! - **Links**: clicking a link (without dragging) posts [`LinkActivated`] and, while
//!   [`RichTextView::open_links`] is on (the default), asks for the URL to be opened in the
//!   system browser, like a link label.  The callback runs first and can stop the browser by
//!   calling [`Ui::cancel_open_url`](pushrod::engine::Ui::cancel_open_url).
//!
//! The text is laid out again only when it, the fonts, or the width change, and only the rows
//! in view are drawn.
//!
//! ```mermaid
//! flowchart LR
//!     Markdown["Markdown text"] -->|pulldown-cmark| Blocks
//!     Spans["Styled spans"] --> Blocks
//!     Blocks -->|wrapped to the width| Rows["Rows of styled pieces"]
//!     Rows --> Paint["Painted rows in view"]
//!     Rows --> Hit["Selection and link hit-testing"]
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::rich_text_view::{RichTextView, RichTextViewCallbacks};
//!
//! let mut engine: Engine<Vec<String>> = Engine::new(size(420, 260), 30);
//! let notes = engine.add_widget(
//!     RichTextView::markdown("# Release notes\n\nSee the [guide](https://example.com/guide).")
//!         .size(400, 240),
//! );
//!
//! engine.on_link_activate(notes, |visited, _ui, _id, url| visited.push(url.to_string()));
//!
//! let view = engine.widgets().get_as::<RichTextView>(notes).unwrap();
//!
//! assert_eq!(view.text(), "Release notes\nSee the guide.");
//! ```

use std::cell::RefCell;

use pulldown_cmark::{Event as MdEvent, HeadingLevel, Parser, Tag, TagEnd};
use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::pointer::PointerShape;
use pushrod::registry::{EventInfo, PayloadField};
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use pushrod_widgets::link_label::LINK_COLOR;
use pushrod_widgets::scroll_bar::{DEFAULT_THICKNESS, ScrollBar};

/// The font size of paragraphs, lists, and code.
pub const BODY_SIZE: u16 = 14;

/// The space between the frame and the text, on every side, in pixels.
pub const PADDING: u32 = 12;

/// How far each list level is indented, in pixels.
pub const LIST_INDENT: u32 = 22;

/// The space between a code block's frame and its text, in pixels.
pub const CODE_PADDING: u32 = 8;

/// The text color on a white background.
pub const INK: Color = Color::BLACK;

/// The fill behind code blocks and `code` spans.
pub const CODE_FILL: Color = Color::RGB(235, 235, 235);

/// The one-pixel frame around code blocks.
pub const CODE_BORDER: Color = Color::RGB(200, 200, 200);

/// The color of horizontal rules.
pub const RULE_COLOR: Color = Color::RGB(160, 160, 160);

/// The width of the frame around the view, in pixels.
pub(crate) const FRAME: u32 = 1;

/// The space between two blocks, in pixels.
pub(crate) const BLOCK_GAP: u32 = 8;

/// The space between two list items, in pixels.
pub(crate) const ITEM_GAP: u32 = 2;

/// The height a horizontal rule takes, in pixels; the line is drawn in its middle.
pub(crate) const RULE_HEIGHT: u32 = 12;

/// How many body lines one wheel step scrolls.
pub(crate) const WHEEL_LINES: f32 = 3.0;

/// The size of a view made by a constructor, before the application sizes it.
const DEFAULT_SIZE: Size = Size { w: 400, h: 240 };

/// The events a rich text view emits, for the registry.
pub const RICH_TEXT_VIEW_EVENTS: &[EventInfo] = &[EventInfo::new(
    "LinkActivated",
    "A link was clicked.",
    EventKind::Custom,
    &[
        PayloadField::new("id", "WidgetId"),
        PayloadField::new("url", "String"),
    ],
)
.default_event()
.with_callback("on_link_activate")];

/// Payload of the custom event posted when a link is clicked.  Receive it with
/// [`RichTextViewCallbacks::on_link_activate`], or with `Engine::on_custom::<LinkActivated, _>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkActivated {
    /// The rich text view.
    pub id: WidgetId,
    /// The link's destination, as written in the Markdown or the [`Span`].
    pub url: String,
}

/// A run of text with one style: the unit of a paragraph.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Span {
    /// The text.  A line break (`\n`) starts a new line within the paragraph.
    pub text: String,
    /// Whether it is bold.
    pub bold: bool,
    /// Whether it is italic.
    pub italic: bool,
    /// Whether it is code: drawn in the code font, on a shaded background.
    pub code: bool,
    /// The link's destination, or `None` for text that is not a link.
    pub link: Option<String>,
}

impl Span {
    /// Creates a plain span.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// The span, neither bold, italic, code, nor a link.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// Makes the span bold.
    ///
    /// # Returns
    ///
    /// The span, for chaining.
    #[must_use]
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    /// Makes the span italic.
    ///
    /// # Returns
    ///
    /// The span, for chaining.
    #[must_use]
    pub fn italic(mut self) -> Self {
        self.italic = true;
        self
    }

    /// Makes the span code.
    ///
    /// # Returns
    ///
    /// The span, for chaining.
    #[must_use]
    pub fn code(mut self) -> Self {
        self.code = true;
        self
    }

    /// Makes the span a link.
    ///
    /// # Arguments
    ///
    /// * `url` - The link's destination.
    ///
    /// # Returns
    ///
    /// The span, for chaining.
    #[must_use]
    pub fn link(mut self, url: impl Into<String>) -> Self {
        self.link = Some(url.into());
        self
    }

    /// Returns whether another span has the same style, so the two can be merged.
    ///
    /// # Arguments
    ///
    /// * `other` - The other span.
    ///
    /// # Returns
    ///
    /// `true` if bold, italic, code, and link all match.
    fn same_style(&self, other: &Span) -> bool {
        self.bold == other.bold
            && self.italic == other.italic
            && self.code == other.code
            && self.link == other.link
    }
}

/// The marker in front of a list item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListMarker {
    /// A bullet, for a bulleted list.
    Bullet,
    /// A number, for a numbered list.
    Number(u64),
}

impl ListMarker {
    /// Returns the text drawn for the marker.
    ///
    /// # Returns
    ///
    /// `"•"`, or the number followed by a period.
    pub fn label(self) -> String {
        match self {
            ListMarker::Bullet => "•".to_string(),
            ListMarker::Number(number) => format!("{number}."),
        }
    }
}

/// A block of the document: a heading, a paragraph, a list item, a code block, or a rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// A heading, larger and bold.
    Heading {
        /// The level, 1 (largest) to 6.
        level: u8,
        /// The heading's text.
        spans: Vec<Span>,
    },
    /// A paragraph.
    Paragraph(Vec<Span>),
    /// A list item, or a further paragraph of one.
    Item {
        /// The marker, or `None` for a further paragraph of the item above.
        marker: Option<ListMarker>,
        /// The nesting depth: 0 for a top-level list.
        depth: u8,
        /// The item's text.
        spans: Vec<Span>,
    },
    /// A code block, in the code font, kept as written; each line break starts a new line.
    Code(String),
    /// A horizontal rule.
    Rule,
}

impl Block {
    /// Returns the block's text without styles: what is selected and copied.
    ///
    /// # Returns
    ///
    /// The text; empty for a rule.  List markers are not part of it.
    pub fn text(&self) -> String {
        match self {
            Block::Heading { spans, .. } | Block::Paragraph(spans) | Block::Item { spans, .. } => {
                spans.iter().map(|span| span.text.as_str()).collect()
            }
            Block::Code(code) => code.clone(),
            Block::Rule => String::new(),
        }
    }
}

/// Returns the font size of a heading.
///
/// # Arguments
///
/// * `level` - The heading's level, 1 to 6.
///
/// # Returns
///
/// The size: 22, 18, and 16 points for levels 1 to 3, and the body size below.
pub fn heading_size(level: u8) -> u16 {
    match level {
        0 | 1 => 22,
        2 => 18,
        3 => 16,
        _ => BODY_SIZE,
    }
}

/// Returns the height of a line of text of a font size.
///
/// # Arguments
///
/// * `font_size` - The font size.
///
/// # Returns
///
/// One and a half times the size, in pixels.
pub fn line_height(font_size: u16) -> u32 {
    u32::from(font_size) * 3 / 2
}

/// Turns Markdown into blocks.  Only the subset the view draws is kept: headings, paragraphs,
/// bold, italic, `code` spans, lists, code blocks, rules, and links.  Block quotes become plain
/// paragraphs, HTML is dropped, and an image becomes its alternative text.
///
/// # Arguments
///
/// * `text` - The Markdown.
///
/// # Returns
///
/// The blocks, in order.
pub fn parse_markdown(text: &str) -> Vec<Block> {
    let mut builder = BlockBuilder::default();

    for event in Parser::new(text) {
        builder.event(event);
    }

    builder.flush();
    builder.blocks
}

/// What the spans being gathered will become.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pending {
    /// A paragraph.
    Paragraph,
    /// A heading of a level.
    Heading(u8),
    /// A list item at a depth, with its marker if it is the item's first paragraph.
    Item(Option<ListMarker>, u8),
}

/// Gathers Markdown events into blocks.
#[derive(Debug)]
struct BlockBuilder {
    /// The finished blocks.
    blocks: Vec<Block>,
    /// The spans of the block being gathered.
    spans: Vec<Span>,
    /// What the spans will become.
    pending: Pending,
    /// How many bold runs are open.
    bold: u32,
    /// How many italic runs are open.
    italic: u32,
    /// The open link's destination.
    link: Option<String>,
    /// The open lists, innermost last: the next number for a numbered list, `None` for bullets.
    lists: Vec<Option<u64>>,
    /// The text of the open code block.
    code: Option<String>,
    /// How many HTML blocks are open; their text is dropped.
    html: u32,
}

impl Default for BlockBuilder {
    /// Starts with no blocks, gathering a paragraph.
    ///
    /// # Returns
    ///
    /// The builder.
    fn default() -> Self {
        Self {
            blocks: Vec::new(),
            spans: Vec::new(),
            pending: Pending::Paragraph,
            bold: 0,
            italic: 0,
            link: None,
            lists: Vec::new(),
            code: None,
            html: 0,
        }
    }
}

impl BlockBuilder {
    /// Returns the depth of the innermost open list.
    ///
    /// # Returns
    ///
    /// 0 for a top-level list (or none), up to 255.
    fn depth(&self) -> u8 {
        u8::try_from(self.lists.len().saturating_sub(1)).unwrap_or(u8::MAX)
    }

    /// Returns what a paragraph starting now becomes: a further paragraph of the open list item,
    /// or a plain paragraph.
    ///
    /// # Returns
    ///
    /// The pending kind.
    fn continuation(&self) -> Pending {
        if self.lists.is_empty() {
            Pending::Paragraph
        } else {
            Pending::Item(None, self.depth())
        }
    }

    /// Finishes the block being gathered, if it has any text.
    fn flush(&mut self) {
        if self.spans.is_empty() {
            return;
        }

        let spans = std::mem::take(&mut self.spans);

        self.blocks.push(match self.pending {
            Pending::Paragraph => Block::Paragraph(spans),
            Pending::Heading(level) => Block::Heading { level, spans },
            Pending::Item(marker, depth) => Block::Item {
                marker,
                depth,
                spans,
            },
        });

        if let Pending::Item(_, depth) = self.pending {
            self.pending = Pending::Item(None, depth);
        }
    }

    /// Adds text in the current style, merging it with the last span when the style matches.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    /// * `code` - Whether it is a `code` span.
    fn push(&mut self, text: &str, code: bool) {
        if self.html > 0 || text.is_empty() {
            return;
        }

        let span = Span {
            text: text.to_string(),
            bold: self.bold > 0,
            italic: self.italic > 0,
            code,
            link: self.link.clone(),
        };

        match self.spans.last_mut() {
            Some(last) if last.same_style(&span) && !code => last.text.push_str(text),
            _ => self.spans.push(span),
        }
    }

    /// Handles the start of a Markdown element.
    ///
    /// # Arguments
    ///
    /// * `tag` - The element.
    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph => {
                let keep = self.spans.is_empty() && matches!(self.pending, Pending::Item(..));

                if !keep {
                    self.flush();
                    self.pending = self.continuation();
                }
            }
            Tag::Heading { level, .. } => {
                self.flush();
                self.pending = Pending::Heading(match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                });
            }
            Tag::List(first) => {
                self.flush();
                self.lists.push(first);
            }
            Tag::Item => {
                self.flush();

                let marker = match self.lists.last_mut() {
                    Some(Some(next)) => {
                        let number = *next;

                        *next = next.saturating_add(1);
                        ListMarker::Number(number)
                    }
                    _ => ListMarker::Bullet,
                };

                self.pending = Pending::Item(Some(marker), self.depth());
            }
            Tag::CodeBlock(_) => {
                self.flush();
                self.code = Some(String::new());
            }
            Tag::HtmlBlock => self.html += 1,
            Tag::BlockQuote(_) => {
                self.flush();
                self.pending = self.continuation();
            }
            Tag::Emphasis => self.italic += 1,
            Tag::Strong => self.bold += 1,
            Tag::Link { dest_url, .. } => self.link = Some(dest_url.to_string()),
            _ => {}
        }
    }

    /// Handles the end of a Markdown element.
    ///
    /// # Arguments
    ///
    /// * `tag` - The element.
    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph | TagEnd::BlockQuote(_) => {
                self.flush();
                self.pending = self.continuation();
            }
            TagEnd::Heading(_) | TagEnd::Item => {
                self.flush();
                self.pending = self.continuation();
            }
            TagEnd::List(_) => {
                self.flush();
                self.lists.pop();
                self.pending = self.continuation();
            }
            TagEnd::CodeBlock => {
                if let Some(code) = self.code.take() {
                    self.blocks
                        .push(Block::Code(code.trim_end_matches('\n').to_string()));
                }
            }
            TagEnd::HtmlBlock => self.html = self.html.saturating_sub(1),
            TagEnd::Emphasis => self.italic = self.italic.saturating_sub(1),
            TagEnd::Strong => self.bold = self.bold.saturating_sub(1),
            TagEnd::Link => self.link = None,
            _ => {}
        }
    }

    /// Handles one Markdown event.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    fn event(&mut self, event: MdEvent<'_>) {
        match event {
            MdEvent::Start(tag) => self.start(tag),
            MdEvent::End(tag) => self.end(tag),
            MdEvent::Text(text) => match self.code.as_mut() {
                Some(code) => code.push_str(&text),
                None => self.push(&text, false),
            },
            MdEvent::Code(text) => self.push(&text, true),
            MdEvent::SoftBreak => self.push(" ", false),
            MdEvent::HardBreak => self.push("\n", false),
            MdEvent::Rule => {
                self.flush();
                self.blocks.push(Block::Rule);
            }
            _ => {}
        }
    }
}

/// The style of a laid-out piece of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RunStyle {
    /// The font size.
    pub(crate) size: u16,
    /// Whether it is bold.
    pub(crate) bold: bool,
    /// Whether it is italic.
    pub(crate) italic: bool,
    /// Whether it uses the code font.
    pub(crate) mono: bool,
    /// Whether it is drawn on the code fill (a `code` span).
    pub(crate) shaded: bool,
}

impl RunStyle {
    /// Returns the style of a span in a block of a font size.
    ///
    /// # Arguments
    ///
    /// * `span` - The span.
    /// * `size` - The block's font size.
    /// * `bold` - Whether the block is bold (a heading).
    ///
    /// # Returns
    ///
    /// The style.
    pub(crate) fn of(span: &Span, size: u16, bold: bool) -> Self {
        Self {
            size,
            bold: bold || span.bold,
            italic: span.italic,
            mono: span.code,
            shaded: span.code,
        }
    }
}

/// A word or part of a word, placed on a row.
#[derive(Debug, Clone)]
struct Piece {
    /// Its left edge, in content coordinates.
    x: i32,
    /// Its width, in pixels.
    w: u32,
    /// The text.
    text: String,
    /// The style.
    style: RunStyle,
    /// The link it belongs to, as an index into [`Layout::links`].
    link: Option<usize>,
    /// The offset of its first character in the view's text, in characters.
    start: usize,
    /// The width of the text before each character boundary: one more entry than characters.
    advances: Vec<u32>,
}

impl Piece {
    /// Returns the offset just past its last character.
    ///
    /// # Returns
    ///
    /// The offset, in characters.
    fn end(&self) -> usize {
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
    /// The offset in the view's text, in characters.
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
struct Row {
    /// Its top edge, in content coordinates.
    y: i32,
    /// Its height, in pixels.
    h: u32,
    /// The offset of its first character in the view's text.
    start: usize,
    /// The first of its pieces, as an index into [`Layout::pieces`].
    first: usize,
    /// One past the last of its pieces.
    last: usize,
}

/// Something drawn besides the text.
#[derive(Debug, Clone)]
enum Decoration {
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

/// The document laid out for a width.
#[derive(Debug, Clone, Default)]
struct Layout {
    /// The width it was laid out for.
    width: u32,
    /// Its height, in pixels.
    height: u32,
    /// Whether it was measured by a painter, not estimated.
    measured: bool,
    /// The rows, top to bottom.
    rows: Vec<Row>,
    /// The pieces, row by row.
    pieces: Vec<Piece>,
    /// The markers, code boxes, and rules.
    decorations: Vec<Decoration>,
    /// The link destinations the pieces refer to.
    links: Vec<String>,
}

impl Layout {
    /// Returns the character boundary closest to a point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, in content coordinates.
    /// * `total` - The number of characters in the view's text.
    ///
    /// # Returns
    ///
    /// The offset in the view's text: 0 above the text, `total` below it.
    fn offset_at(&self, at: Point, total: usize) -> usize {
        let Some(row) = self.rows.iter().find(|row| at.y < row.y + row.h as i32) else {
            return total;
        };
        let pieces = &self.pieces[row.first..row.last];

        match pieces.iter().find(|piece| at.x < piece.x + piece.w as i32) {
            Some(piece) if at.x < piece.x => piece.start,
            Some(piece) => piece.offset_at(at.x),
            None => pieces.last().map_or(row.start, Piece::end),
        }
    }

    /// Returns the link under a point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, in content coordinates.
    ///
    /// # Returns
    ///
    /// The link's index into [`Layout::links`], or `None`.
    fn link_at(&self, at: Point) -> Option<usize> {
        let row = self
            .rows
            .iter()
            .find(|row| at.y >= row.y && at.y < row.y + row.h as i32)?;

        self.pieces[row.first..row.last]
            .iter()
            .find(|piece| at.x >= piece.x && at.x < piece.x + piece.w as i32)
            .and_then(|piece| piece.link)
    }
}

/// Measures text in a font: a painter's measure, or an estimate before the first painting.
type Measure<'a> = dyn FnMut(&Font, &str) -> u32 + 'a;

/// Estimates the width of text the way the headless painter measures it: half the font size
/// per character.
///
/// # Arguments
///
/// * `font` - The font.
/// * `text` - The text.
///
/// # Returns
///
/// The width, in pixels.
pub(crate) fn estimate(font: &Font, text: &str) -> u32 {
    text.chars().count() as u32 * (u32::from(font.size()) / 2).max(1)
}

/// Splits text into the units it wraps at: a word with the spaces after it, or a line break.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// The units, in order; joined, they are the text.
pub(crate) fn chunks(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut in_space = false;

    for (at, c) in text.char_indices() {
        if c == '\n' {
            if start < at {
                out.push(&text[start..at]);
            }

            out.push(&text[at..at + 1]);
            start = at + 1;
            in_space = false;
        } else if c.is_whitespace() {
            in_space = true;
        } else if in_space {
            out.push(&text[start..at]);
            start = at;
            in_space = false;
        }
    }

    if start < text.len() {
        out.push(&text[start..]);
    }

    out
}

/// Lays blocks out row by row.
struct LayoutBuilder<'a, 'm> {
    /// The layout being built.
    out: Layout,
    /// The measure.
    measure: &'a mut Measure<'m>,
    /// The body font.
    font: &'a Font,
    /// The code font.
    code_font: &'a Font,
    /// The top of the next row.
    y: i32,
    /// The offset of the next character in the view's text.
    offset: usize,
    /// Where the next piece goes on the current row.
    x: i32,
    /// The tallest line on the current row so far.
    row_h: u32,
    /// The offset of the current row's first character.
    row_start: usize,
    /// The current row's first piece.
    row_first: usize,
}

impl LayoutBuilder<'_, '_> {
    /// Returns the font of a style.
    ///
    /// # Arguments
    ///
    /// * `style` - The style.
    ///
    /// # Returns
    ///
    /// The font, at the style's size, bold and italic as the style says.
    fn font_of(&self, style: RunStyle) -> Font {
        font_of(self.font, self.code_font, style)
    }

    /// Ends the current row and starts the next one.
    ///
    /// # Arguments
    ///
    /// * `left` - The left edge of the next row.
    /// * `minimum` - The height of an empty row.
    fn end_row(&mut self, left: i32, minimum: u32) {
        let h = self.row_h.max(minimum);

        self.out.rows.push(Row {
            y: self.y,
            h,
            start: self.row_start,
            first: self.row_first,
            last: self.out.pieces.len(),
        });
        self.y += h as i32;
        self.x = left;
        self.row_h = 0;
        self.row_start = self.offset;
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
            advances.push((self.measure)(font, &text[..at + c.len_utf8()]));
        }

        let w = advances.last().copied().unwrap_or(0);
        let count = advances.len() - 1;

        self.out.pieces.push(Piece {
            x: self.x,
            w,
            text: text.to_string(),
            style,
            link,
            start: self.offset,
            advances,
        });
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

            if cut > 0 && (self.measure)(font, &word[..end]) > room {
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
    /// * `left` - The left edge, in content coordinates.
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
        self.row_start = self.offset;
        self.row_first = self.out.pieces.len();

        let room = (right - left).max(1) as u32;

        for &(text, style, link) in runs {
            let font = self.font_of(style);

            for chunk in chunks(text) {
                if chunk == "\n" {
                    self.end_row(left, minimum);
                    self.offset += 1;
                    self.row_start = self.offset;
                    continue;
                }

                let word = (self.measure)(&font, chunk.trim_end());

                if self.x > left && self.x + word as i32 > right {
                    self.end_row(left, minimum);
                }

                if word <= room {
                    self.place(chunk, &font, style, link);
                    continue;
                }

                // A word wider than the view is broken between characters.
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

    /// Lays out one block.
    ///
    /// # Arguments
    ///
    /// * `block` - The block.
    /// * `width` - The content width.
    fn block(&mut self, block: &Block, width: u32) {
        let right = width as i32;

        match block {
            Block::Code(code) => {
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
            Block::Rule => {
                self.out
                    .decorations
                    .push(Decoration::Rule(self.y + RULE_HEIGHT as i32 / 2));
                self.y += RULE_HEIGHT as i32;
            }
            Block::Heading { level, spans } => {
                let size = heading_size(*level);

                self.spans(spans, size, true, 0, right);
            }
            Block::Paragraph(spans) => self.spans(spans, BODY_SIZE, false, 0, right),
            Block::Item {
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
        }
    }

    /// Lays out a block's spans.
    ///
    /// # Arguments
    ///
    /// * `spans` - The spans.
    /// * `size` - The block's font size.
    /// * `bold` - Whether the block is bold.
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

        self.flow(&runs, left, right.max(left + 1), line_height(size));
    }
}

/// Returns the font of a style.
///
/// # Arguments
///
/// * `font` - The body font.
/// * `code_font` - The code font.
/// * `style` - The style.
///
/// # Returns
///
/// The font, at the style's size, bold and italic as the style says.
pub(crate) fn font_of(font: &Font, code_font: &Font, style: RunStyle) -> Font {
    let base = if style.mono { code_font } else { font };
    let mut bits = FontStyle::NORMAL;

    if style.bold {
        bits = bits | FontStyle::BOLD;
    }

    if style.italic {
        bits = bits | FontStyle::ITALIC;
    }

    base.with_size(style.size).with_style(bits)
}

/// Lays blocks out for a width.
///
/// # Arguments
///
/// * `blocks` - The blocks.
/// * `width` - The content width, in pixels.
/// * `font` - The body font.
/// * `code_font` - The code font.
/// * `measure` - Measures text.
///
/// # Returns
///
/// The layout.
fn lay_out(
    blocks: &[Block],
    width: u32,
    font: &Font,
    code_font: &Font,
    measure: &mut Measure<'_>,
) -> Layout {
    let mut builder = LayoutBuilder {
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
        row_start: 0,
        row_first: 0,
    };
    let mut previous: Option<&Block> = None;

    for block in blocks {
        if let Some(previous) = previous {
            let items =
                matches!(previous, Block::Item { .. }) && matches!(block, Block::Item { .. });

            builder.y += if items { ITEM_GAP } else { BLOCK_GAP } as i32;
            builder.offset += 1;
        }

        builder.block(block, width.max(1));
        previous = Some(block);
    }

    let mut layout = builder.out;

    layout.height = builder.y.max(0) as u32;
    layout
}

/// The selected text, as character offsets into the view's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Selection {
    /// Where the selection started; it stays put as the selection is extended.
    anchor: usize,
    /// The end the pointer moves.
    active: usize,
}

/// A read-only view of formatted text.  See the [module documentation](self).
#[derive(Debug)]
pub struct RichTextView {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The parts: only `"scroll"`.
    parts: PartList,
    /// The document.
    blocks: Vec<Block>,
    /// The document's text without styles, blocks separated by line breaks.
    text: String,
    /// The number of characters in `text`.
    chars: usize,
    /// The body font.
    font: Font,
    /// The code font.
    code_font: Font,
    /// Whether clicked links are opened in the system browser.
    open_links: bool,
    /// How far the content is scrolled, in pixels.
    scroll: u32,
    /// The selection.
    selection: Option<Selection>,
    /// Whether the left button is held after a press on the text.
    dragging: bool,
    /// The link the press landed on.
    pressed_link: Option<usize>,
    /// The layout for the current width, if made.
    layout: RefCell<Layout>,
    /// Whether the user moved the scroll bar since it was last read.
    scroll_moved: bool,
    /// The part of a wheel step not yet scrolled.
    wheel: f32,
}

impl RichTextView {
    /// Creates a view of blocks, 400 by 240 pixels.
    ///
    /// # Arguments
    ///
    /// * `blocks` - The document.
    ///
    /// # Returns
    ///
    /// The new view.
    pub fn blocks(blocks: Vec<Block>) -> Self {
        let mut core = WidgetCore::new(point(0, 0), DEFAULT_SIZE);

        core.set_event_mask(
            EventMask::KEYBOARD
                | EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::SCROLL
                | EventMask::FOCUS,
        );

        let font = Font::default().with_size(BODY_SIZE);
        let mut view = Self {
            core,
            parts: PartList::new(),
            blocks: Vec::new(),
            text: String::new(),
            chars: 0,
            code_font: font.clone(),
            font,
            open_links: true,
            scroll: 0,
            selection: None,
            dragging: false,
            pressed_link: None,
            layout: RefCell::new(Layout::default()),
            scroll_moved: false,
            wheel: 0.0,
        };

        view.set_behavior(Behavior::FOCUSABLE);
        view.set_blocks(blocks);
        view
    }

    /// Creates a view of Markdown, 400 by 240 pixels.
    ///
    /// # Arguments
    ///
    /// * `text` - The Markdown; see [`parse_markdown`] for the subset drawn.
    ///
    /// # Returns
    ///
    /// The new view.
    pub fn markdown(text: &str) -> Self {
        Self::blocks(parse_markdown(text))
    }

    /// Creates a view of one paragraph of styled spans, 400 by 240 pixels.
    ///
    /// # Arguments
    ///
    /// * `spans` - The spans, in order.
    ///
    /// # Returns
    ///
    /// The new view.
    pub fn spans(spans: impl IntoIterator<Item = Span>) -> Self {
        Self::blocks(paragraph_of(spans))
    }

    /// Sets the view's position, relative to its parent.
    ///
    /// # Arguments
    ///
    /// * `x` - Left edge.
    /// * `y` - Top edge.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the view's size.
    ///
    /// # Arguments
    ///
    /// * `width` - The width, in pixels.
    /// * `height` - The height, in pixels.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets the body font.  Headings use its family at their own sizes.
    ///
    /// # Arguments
    ///
    /// * `font` - The font; its size is replaced by the block's size.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn font(mut self, font: Font) -> Self {
        self.font = font;
        self.relayout();
        self
    }

    /// Sets the font of code blocks and `code` spans: a monospaced font, if the application has
    /// registered one.  It is the body font until set.
    ///
    /// # Arguments
    ///
    /// * `font` - The font; its size is replaced by the body size.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn code_font(mut self, font: Font) -> Self {
        self.code_font = font;
        self.relayout();
        self
    }

    /// Sets whether clicked links are opened in the system browser.
    ///
    /// # Arguments
    ///
    /// * `open` - `true` (the default) to open them after [`LinkActivated`]; `false` to only
    ///   post the event.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn open_links(mut self, open: bool) -> Self {
        self.open_links = open;
        self
    }

    /// Replaces the document with blocks.  The view scrolls to the top and selects nothing.
    ///
    /// # Arguments
    ///
    /// * `blocks` - The document.
    pub fn set_blocks(&mut self, blocks: Vec<Block>) {
        self.text = blocks
            .iter()
            .map(Block::text)
            .collect::<Vec<_>>()
            .join("\n");
        self.chars = self.text.chars().count();
        self.blocks = blocks;
        self.scroll = 0;
        self.selection = None;
        self.dragging = false;
        self.pressed_link = None;
        self.relayout();
    }

    /// Replaces the document with Markdown.
    ///
    /// # Arguments
    ///
    /// * `text` - The Markdown.
    pub fn set_markdown(&mut self, text: &str) {
        self.set_blocks(parse_markdown(text));
    }

    /// Replaces the document with one paragraph of styled spans.
    ///
    /// # Arguments
    ///
    /// * `spans` - The spans, in order.
    pub fn set_spans(&mut self, spans: impl IntoIterator<Item = Span>) {
        self.set_blocks(paragraph_of(spans));
    }

    /// Returns the document.
    ///
    /// # Returns
    ///
    /// The blocks, in order.
    pub fn get_blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Returns the document's text without styles: each block's text, separated by line breaks.
    ///
    /// # Returns
    ///
    /// The text.  Selection offsets count its characters.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Sets whether clicked links are opened in the system browser.
    ///
    /// # Arguments
    ///
    /// * `open` - `true` to open them after [`LinkActivated`]; `false` to only post the event.
    pub fn set_open_links(&mut self, open: bool) {
        self.open_links = open;
    }

    /// Returns whether clicked links are opened in the system browser.
    ///
    /// # Returns
    ///
    /// `true` if they are.
    pub fn get_open_links(&self) -> bool {
        self.open_links
    }

    /// Returns the selected text's range.
    ///
    /// # Returns
    ///
    /// The first and one-past-last character offsets into [`RichTextView::text`], or `None` if
    /// nothing is selected.
    pub fn selection(&self) -> Option<(usize, usize)> {
        let selection = self.selection?;
        let (first, last) = (
            selection.anchor.min(selection.active),
            selection.anchor.max(selection.active),
        );

        (first < last).then_some((first, last))
    }

    /// Selects text.
    ///
    /// # Arguments
    ///
    /// * `anchor` - The offset the selection starts from.
    /// * `active` - The offset it extends to; either may be the larger.  Both are clamped to the
    ///   text.
    pub fn select(&mut self, anchor: usize, active: usize) {
        self.selection = Some(Selection {
            anchor: anchor.min(self.chars),
            active: active.min(self.chars),
        });
        self.set_invalidated(true);
    }

    /// Selects all of the text.
    pub fn select_all(&mut self) {
        self.select(0, self.chars);
    }

    /// Selects nothing.
    pub fn clear_selection(&mut self) {
        self.selection = None;
        self.set_invalidated(true);
    }

    /// Returns the selected text: what Ctrl+C copies.
    ///
    /// # Returns
    ///
    /// The text, with a line break between blocks, or `None` if nothing is selected.
    pub fn selected_text(&self) -> Option<String> {
        let (first, last) = self.selection()?;

        Some(self.text.chars().skip(first).take(last - first).collect())
    }

    /// Returns how far the content is scrolled.
    ///
    /// # Returns
    ///
    /// The offset from the top, in pixels.
    pub fn scroll_offset(&self) -> u32 {
        self.scroll.min(self.max_scroll())
    }

    /// Returns the farthest the content can scroll.
    ///
    /// # Returns
    ///
    /// The offset, in pixels; 0 when the text fits.
    pub fn max_scroll(&self) -> u32 {
        self.content_height().saturating_sub(self.viewport_height())
    }

    /// Returns the height of the laid-out text, with its padding.
    ///
    /// # Returns
    ///
    /// The height, in pixels.
    pub fn content_height(&self) -> u32 {
        self.with_layout(|layout| layout.height) + 2 * PADDING
    }

    /// Scrolls the content.
    ///
    /// # Arguments
    ///
    /// * `offset` - The offset from the top, in pixels; clamped to [`RichTextView::max_scroll`].
    pub fn scroll_to(&mut self, offset: u32) {
        let offset = offset.min(self.max_scroll());

        if offset != self.scroll {
            self.scroll = offset;
            self.changed();
        }
    }

    /// Returns the character offset closest to a point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, relative to the view.
    ///
    /// # Returns
    ///
    /// The offset into [`RichTextView::text`]: 0 above the text, its length below it.
    pub fn offset_at(&self, at: Point) -> usize {
        let content = self.to_content(at);

        self.with_layout(|layout| layout.offset_at(content, self.chars))
    }

    /// Returns the link under a point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, relative to the view.
    ///
    /// # Returns
    ///
    /// The link's destination, or `None` where there is no link.
    pub fn link_at(&self, at: Point) -> Option<String> {
        if !self.text_area().contains(at.x, at.y) {
            return None;
        }

        let content = self.to_content(at);

        self.with_layout(|layout| {
            layout
                .link_at(content)
                .and_then(|index| layout.links.get(index).cloned())
        })
    }

    /// Returns the part of the view that holds the scroll bar.
    ///
    /// # Returns
    ///
    /// The scroll bar's ID, or `None` before the view is added to a window.
    pub fn scroll_bar(&self) -> Option<WidgetId> {
        self.parts.get("scroll")
    }

    /// Forgets the layout, so the next use lays the text out again.
    fn relayout(&mut self) {
        *self.layout.get_mut() = Layout::default();
        self.changed();
    }

    /// Notes that what is shown has changed.
    fn changed(&mut self) {
        self.set_invalidated(true);
        self.request_arrange_parts();
    }

    /// Returns the width the text wraps to.
    ///
    /// # Returns
    ///
    /// The width, in pixels, inside the frame and padding and left of the scroll bar; at least 1.
    fn wrap_width(&self) -> u32 {
        self.get_size()
            .w
            .saturating_sub(2 * FRAME + DEFAULT_THICKNESS + 2 * PADDING)
            .max(1)
    }

    /// Returns the height of the space the text scrolls in.
    ///
    /// # Returns
    ///
    /// The height inside the frame, in pixels.
    fn viewport_height(&self) -> u32 {
        self.get_size().h.saturating_sub(2 * FRAME)
    }

    /// Returns the space the text is drawn in.
    ///
    /// # Returns
    ///
    /// The rectangle inside the frame and left of the scroll bar, relative to the view.
    fn text_area(&self) -> Rect {
        Rect::new(
            FRAME as i32,
            FRAME as i32,
            self.get_size().w.saturating_sub(FRAME + DEFAULT_THICKNESS),
            self.viewport_height(),
        )
    }

    /// Converts a point relative to the view into content coordinates.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, relative to the view.
    ///
    /// # Returns
    ///
    /// The point relative to the laid-out text's top left-hand corner.
    fn to_content(&self, at: Point) -> Point {
        let edge = (FRAME + PADDING) as i32;

        point(at.x - edge, at.y - edge + self.scroll_offset() as i32)
    }

    /// Runs a function on the layout for the current width, laying the text out first (with
    /// estimated widths) if it has not been laid out for this width.
    ///
    /// # Arguments
    ///
    /// * `f` - The function.
    ///
    /// # Returns
    ///
    /// What `f` returns.
    fn with_layout<R>(&self, f: impl FnOnce(&Layout) -> R) -> R {
        let width = self.wrap_width();
        let stale = self.layout.borrow().width != width;

        if stale {
            let layout = lay_out(
                &self.blocks,
                width,
                &self.font,
                &self.code_font,
                &mut estimate,
            );

            *self.layout.borrow_mut() = layout;
        }

        f(&self.layout.borrow())
    }

    /// Scrolls by pixels.
    ///
    /// # Arguments
    ///
    /// * `pixels` - How far; positive shows later text.
    ///
    /// # Returns
    ///
    /// `true` if the view moved.
    fn scroll_by(&mut self, pixels: i64) -> bool {
        let before = self.scroll_offset();
        let after = (i64::from(before) + pixels).clamp(0, i64::from(self.max_scroll())) as u32;

        self.scroll_to(after);
        after != before
    }

    /// Posts a link's activation and, if links are opened, asks for its URL to be opened.
    ///
    /// # Arguments
    ///
    /// * `url` - The link's destination.
    /// * `ctx` - Posts [`LinkActivated`] and requests the URL.
    fn activate_link(&self, url: String, ctx: &mut EventCtx) {
        if self.open_links {
            ctx.request_open_url(url.clone());
        }

        ctx.post(
            EventTarget::ApplicationOnly,
            LinkActivated {
                id: self.get_id(),
                url,
            },
        );
    }

    /// Handles a left button press: starts or extends a selection and notes the link pressed.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the view.
    /// * `shift` - Whether Shift is held.
    fn press(&mut self, at: Point, shift: bool) {
        if !self.text_area().contains(at.x, at.y) {
            return;
        }

        let offset = self.offset_at(at);
        let anchor = match self.selection {
            Some(selection) if shift => selection.anchor,
            _ => offset,
        };

        self.selection = Some(Selection {
            anchor,
            active: offset,
        });
        self.dragging = true;
        self.pressed_link = if shift {
            None
        } else {
            let content = self.to_content(at);

            self.with_layout(|layout| layout.link_at(content))
        };
        self.set_invalidated(true);
    }

    /// Handles the pointer moving while the button is held: extends the selection, scrolling
    /// when the pointer is above or below the view.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the view.
    fn drag(&mut self, at: Point) {
        let area = self.text_area();
        let step = i64::from(line_height(BODY_SIZE));

        if at.y < area.y {
            self.scroll_by(-step);
        } else if at.y >= area.y + area.h as i32 {
            self.scroll_by(step);
        }

        let offset = self.offset_at(at);

        if let Some(selection) = self.selection.as_mut()
            && selection.active != offset
        {
            selection.active = offset;
            self.set_invalidated(true);
        }
    }

    /// Handles a left button release: a click on a link, without a drag, activates it.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the view.
    /// * `ctx` - Posts [`LinkActivated`].
    fn release(&mut self, at: Point, ctx: &mut EventCtx) {
        self.dragging = false;

        let Some(pressed) = self.pressed_link.take() else {
            return;
        };

        if self.selection().is_some() {
            return;
        }

        let content = self.to_content(at);
        let url = self.with_layout(|layout| {
            (layout.link_at(content) == Some(pressed))
                .then(|| layout.links.get(pressed).cloned())
                .flatten()
        });

        if let Some(url) = url {
            self.selection = None;
            self.activate_link(url, ctx);
        }
    }

    /// Handles a key.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifier keys held.
    /// * `ctx` - Copies to the clipboard.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys the view used.
    fn key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        let command = modifiers.intersects(Modifiers::CTRL | Modifiers::GUI);

        if modifiers.contains(Modifiers::ALT) {
            return Propagation::Continue;
        }

        let line = i64::from(line_height(BODY_SIZE));
        let page = i64::from(
            self.viewport_height()
                .saturating_sub(line_height(BODY_SIZE))
                .max(1),
        );

        match key {
            Key::Char('a') if command => self.select_all(),
            Key::Char('c') | Key::Insert if command => {
                if let Some(text) = self.selected_text() {
                    ctx.set_clipboard_text(text);
                }
            }
            Key::Up => {
                self.scroll_by(-line);
            }
            Key::Down => {
                self.scroll_by(line);
            }
            Key::PageUp => {
                self.scroll_by(-page);
            }
            Key::PageDown => {
                self.scroll_by(page);
            }
            Key::Home => self.scroll_to(0),
            Key::End => self.scroll_to(self.max_scroll()),
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }

    /// Draws the code boxes, rules, and list markers in view.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `layout` - The layout.
    /// * `origin` - Where the content's top left-hand corner is, relative to the view.
    /// * `ink` - The text color.
    fn paint_decorations(&self, p: &mut dyn Painter, layout: &Layout, origin: Point, ink: Color) {
        let marker = TextStyle::new(self.font.clone(), ink, TextJustify::Right);

        for decoration in &layout.decorations {
            match decoration {
                Decoration::CodeBox(bounds) => {
                    let bounds =
                        Rect::new(origin.x + bounds.x, origin.y + bounds.y, bounds.w, bounds.h);

                    p.fill_rect(bounds, CODE_FILL);
                    paint::border_rect(p, bounds, CODE_BORDER, 1);
                }
                Decoration::Rule(y) => {
                    let y = origin.y + y;

                    p.line(
                        point(origin.x, y),
                        point(origin.x + layout.width as i32 - 1, y),
                        RULE_COLOR,
                    );
                }
                Decoration::Marker { text, bounds } => {
                    let bounds =
                        Rect::new(origin.x + bounds.x, origin.y + bounds.y, bounds.w, bounds.h);

                    paint::text(p, bounds, &marker, ink, text, Truncate::None);
                }
            }
        }
    }

    /// Draws one piece of text, with its selected part inverted.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `piece` - The piece.
    /// * `row` - Its row.
    /// * `origin` - Where the content's top left-hand corner is, relative to the view.
    /// * `ink` - The text color.
    /// * `selected` - The selected range, if any.
    fn paint_piece(
        &self,
        p: &mut dyn Painter,
        piece: &Piece,
        row: &Row,
        origin: Point,
        ink: Color,
        selected: Option<(usize, usize)>,
    ) {
        let lh = line_height(piece.style.size);
        let x = origin.x + piece.x;
        let y = origin.y + row.y + row.h as i32 - lh as i32;
        let font = font_of(&self.font, &self.code_font, piece.style);
        let color = if piece.link.is_some() {
            LINK_COLOR
        } else {
            ink
        };
        let style = TextStyle::new(font, color, TextJustify::Left);
        let bounds = Rect::new(x, y, piece.w + 1, lh);

        if piece.style.shaded {
            p.fill_rect(Rect::new(x, y, piece.w, lh), CODE_FILL);
        }

        paint::text(p, bounds, &style, color, &piece.text, Truncate::None);

        if piece.link.is_some() {
            let under = y + lh as i32 - 3;

            p.line(
                point(x, under),
                point(x + piece.w as i32 - 1, under),
                LINK_COLOR,
            );
        }

        let Some((first, last)) = selected else {
            return;
        };
        let from = first.max(piece.start);
        let to = last.min(piece.end());

        if from >= to {
            return;
        }

        let (fill, inverted) = paint::pressed_colors(true, Color::WHITE, ink);
        let left = piece.advances[from - piece.start];
        let right = piece.advances[to - piece.start];
        let part = piece
            .text
            .chars()
            .skip(from - piece.start)
            .take(to - from)
            .collect::<String>();
        let band = Rect::new(x + left as i32, origin.y + row.y, right - left, row.h);

        p.fill_rect(band, fill);
        paint::text(
            p,
            Rect::new(band.x, y, band.w + 1, lh),
            &style,
            inverted,
            &part,
            Truncate::None,
        );
    }
}

/// Makes one paragraph of spans; no blocks for no spans.
///
/// # Arguments
///
/// * `spans` - The spans.
///
/// # Returns
///
/// The blocks.
fn paragraph_of(spans: impl IntoIterator<Item = Span>) -> Vec<Block> {
    let spans = spans
        .into_iter()
        .filter(|span| !span.text.is_empty())
        .collect::<Vec<_>>();

    if spans.is_empty() {
        Vec::new()
    } else {
        vec![Block::Paragraph(spans)]
    }
}

impl Widget for RichTextView {
    /// Returns the view's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the view's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the view to a screen reader.
    ///
    /// # Returns
    ///
    /// A group named "Rich text", whose value is the selected text, or all of it when nothing is
    /// selected.
    fn accessibility(&self) -> AccessInfo {
        let value = self.selected_text().unwrap_or_else(|| self.text.clone());

        AccessInfo::of(self, Role::Group)
            .with_literal_name("Rich text")
            .with_value(value)
    }

    /// Shows a pointing hand over links and an I-beam over the rest of the text.
    ///
    /// # Arguments
    ///
    /// * `at` - The pointer position, relative to the view.
    ///
    /// # Returns
    ///
    /// The shape, or `None` outside the text area.
    fn pointer_shape(&self, at: Point) -> Option<PointerShape> {
        if !self.text_area().contains(at.x, at.y) {
            None
        } else if self.link_at(at).is_some() {
            Some(PointerShape::Link)
        } else {
            Some(PointerShape::Text)
        }
    }

    /// Draws the rows in view flat: white, with a one-pixel frame, code on a shaded, framed fill,
    /// links underlined in the link color, and the selection inverted.  The text is measured
    /// with the painter and laid out again only when it, the fonts, or the width changed.  A
    /// foreground or background set with [`Widget::set_style`] overrides the view's.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the view.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let ink = appearance.foreground.unwrap_or(INK);
        let width = self.wrap_width();
        let fresh = {
            let layout = self.layout.borrow();

            layout.measured && layout.width == width
        };

        if !fresh {
            let mut measure = |font: &Font, text: &str| {
                p.text_width(&TextStyle::new(font.clone(), INK, TextJustify::Left), text)
            };
            let mut layout = lay_out(
                &self.blocks,
                width,
                &self.font,
                &self.code_font,
                &mut measure,
            );

            layout.measured = true;
            *self.layout.borrow_mut() = layout;
        }

        paint::fill(p, appearance.background.unwrap_or(Color::WHITE));

        let area = self.text_area();
        let scroll = self.scroll_offset() as i32;
        let origin = point((FRAME + PADDING) as i32, (FRAME + PADDING) as i32 - scroll);
        let selected = self.selection();
        let layout = self.layout.borrow();
        let top = scroll - PADDING as i32;
        let bottom = top + area.h as i32;

        p.clip(Some(area));
        self.paint_decorations(p, &layout, origin, ink);

        for row in layout
            .rows
            .iter()
            .skip_while(|row| row.y + (row.h as i32) < top)
            .take_while(|row| row.y < bottom)
        {
            for piece in &layout.pieces[row.first..row.last] {
                self.paint_piece(p, piece, row, origin, ink, selected);
            }
        }

        p.clip(None);
        paint::border(p, self.get_size(), INK, FRAME as u8);
    }

    /// Handles presses, drags, and releases on the text, the wheel, and, while focused, the
    /// keyboard.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Posts [`LinkActivated`], copies to the clipboard, and gives the view's position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events the view used.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let origin = ctx.origin();
        let local = |position: &Point| point(position.x - origin.x, position.y - origin.y);

        match event {
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                ..
            } if *id == self.get_id() => {
                let shift = ctx.modifiers().contains(Modifiers::SHIFT);

                self.press(local(position), shift);
                Propagation::Stop
            }
            Event::PointerMoved { id, position } if *id == self.get_id() && self.dragging => {
                self.drag(local(position));
                Propagation::Stop
            }
            Event::PointerReleased {
                id,
                button: MouseButton::Left,
                position,
                ..
            } if *id == self.get_id() && self.dragging => {
                self.release(local(position), ctx);
                Propagation::Stop
            }
            Event::Scrolled { precise, .. } => {
                self.wheel += -precise.y * WHEEL_LINES * line_height(BODY_SIZE) as f32;

                let whole = self.wheel.trunc();

                self.wheel -= whole;

                if whole != 0.0 && self.scroll_by(whole as i64) {
                    self.scroll_moved = false;
                    Propagation::Stop
                } else {
                    Propagation::Continue
                }
            }
            Event::KeyPressed { key, modifiers, .. } => self.key(*key, *modifiers, ctx),
            _ => Propagation::Continue,
        }
    }

    /// Returns the view as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the view as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for RichTextView {
    /// Creates the scroll bar part.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        parts.add("scroll", ScrollBar::vertical());
    }

    /// Returns the parts.
    ///
    /// # Returns
    ///
    /// The part list: only `"scroll"`.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the parts, for changing.
    ///
    /// # Returns
    ///
    /// The part list.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Places the scroll bar along the right edge, as tall as the view so its border shares the
    /// frame's top, right, and bottom edges.
    ///
    /// # Returns
    ///
    /// The scroll bar and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let frame = self.get_size();

        self.parts
            .get("scroll")
            .map(|id| {
                let x = frame.w.saturating_sub(DEFAULT_THICKNESS) as i32;

                (id, Rect::new(x, 0, DEFAULT_THICKNESS, frame.h))
            })
            .into_iter()
            .collect()
    }

    /// Notes that the user moved the scroll bar.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Not used.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if matches!(event, Event::ValueChanged { .. }) && self.parts.name_of(part) == Some("scroll")
        {
            self.scroll_moved = true;
            self.request_arrange_parts();
        }
    }

    /// Follows the scroll bar if the user moved it, then sets the scroll bar's thumb to what is
    /// in view.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the scroll bar.
    /// * `_ctx` - Not used.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        let Some(id) = self.parts.get("scroll") else {
            return;
        };
        let max = self.max_scroll();

        if std::mem::take(&mut self.scroll_moved)
            && let Some(bar) = cache.get_as::<ScrollBar>(id)
        {
            self.scroll = ((bar.get_value() * f64::from(max)).round() as u32).min(max);
            self.set_invalidated(true);
        }

        let scroll = self.scroll_offset();
        let total = f64::from(self.content_height().max(1));
        let visible = f64::from(self.viewport_height());

        if let Some(bar) = cache.get_as_mut::<ScrollBar>(id) {
            bar.set_proportion(visible, total);

            if max == 0 {
                bar.set_step(0.0);
                bar.set_value(0.0);
            } else {
                bar.set_step(f64::from(line_height(BODY_SIZE)) / f64::from(max));

                if (bar.get_value() * f64::from(max)).round() as u32 != scroll {
                    bar.set_value(f64::from(scroll) / f64::from(max));
                }
            }
        }
    }
}

/// Callbacks for rich text view events, registered by view ID.
pub trait RichTextViewCallbacks<S> {
    /// Registers a callback that runs each time a link is clicked, before the link's URL is
    /// opened.  Call [`Ui::cancel_open_url`] in it to keep the browser from opening.
    ///
    /// # Arguments
    ///
    /// * `id` - The view.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the view's ID, and the
    ///   link's destination.
    fn on_link_activate<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &str) + 'static;
}

impl<S: 'static> RichTextViewCallbacks<S> for Engine<S> {
    /// See [`RichTextViewCallbacks::on_link_activate`].
    ///
    /// # Arguments
    ///
    /// * `id` - The view.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the view's ID, and the
    ///   link's destination.
    fn on_link_activate<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &str) + 'static,
    {
        self.on_custom::<LinkActivated, _>(move |state, ui, _source, activated| {
            if activated.id == id {
                callback(state, ui, id, &activated.url);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The blocks of a small release note.
    const NOTES: &str = "# Release notes\n\nVersion 1.2 adds **wrapped labels** and fixes:\n\n\
                         - Text no longer overflows buttons\n- Faster list scrolling\n\n\
                         ```toml\n[dependencies]\npushrod = \"1.2\"\n```\n\n\
                         See the [upgrade guide](https://example.com/upgrade) for details.";

    #[test]
    fn markdown_becomes_headings_paragraphs_items_code_and_links() {
        let blocks = parse_markdown(NOTES);

        assert_eq!(blocks.len(), 6);
        assert_eq!(
            blocks[0],
            Block::Heading {
                level: 1,
                spans: vec![Span::new("Release notes")]
            }
        );
        assert_eq!(
            blocks[1],
            Block::Paragraph(vec![
                Span::new("Version 1.2 adds "),
                Span::new("wrapped labels").bold(),
                Span::new(" and fixes:"),
            ])
        );
        assert_eq!(
            blocks[2],
            Block::Item {
                marker: Some(ListMarker::Bullet),
                depth: 0,
                spans: vec![Span::new("Text no longer overflows buttons")]
            }
        );
        assert_eq!(
            blocks[4],
            Block::Code("[dependencies]\npushrod = \"1.2\"".to_string())
        );
        assert_eq!(
            blocks[5],
            Block::Paragraph(vec![
                Span::new("See the "),
                Span::new("upgrade guide").link("https://example.com/upgrade"),
                Span::new(" for details."),
            ])
        );
    }

    #[test]
    fn numbered_and_nested_lists_keep_their_numbers_and_depth() {
        let blocks = parse_markdown("3. three\n4. four\n   - inner\n");

        assert_eq!(
            blocks,
            vec![
                Block::Item {
                    marker: Some(ListMarker::Number(3)),
                    depth: 0,
                    spans: vec![Span::new("three")]
                },
                Block::Item {
                    marker: Some(ListMarker::Number(4)),
                    depth: 0,
                    spans: vec![Span::new("four")]
                },
                Block::Item {
                    marker: Some(ListMarker::Bullet),
                    depth: 1,
                    spans: vec![Span::new("inner")]
                },
            ]
        );
    }

    #[test]
    fn a_loose_list_item_keeps_its_marker_and_continues_unmarked() {
        let blocks = parse_markdown("- first\n\n  more\n\n- second\n");

        assert_eq!(blocks.len(), 3);
        assert!(matches!(
            blocks[0],
            Block::Item {
                marker: Some(ListMarker::Bullet),
                ..
            }
        ));
        assert!(matches!(blocks[1], Block::Item { marker: None, .. }));
        assert!(matches!(
            blocks[2],
            Block::Item {
                marker: Some(ListMarker::Bullet),
                ..
            }
        ));
    }

    #[test]
    fn emphasis_code_rules_and_breaks_are_kept_and_html_is_dropped() {
        let blocks = parse_markdown("*a* `b` c  \nd\ne\n\n---\n\n<div>gone</div>\n\n<b>x</b>y");

        assert_eq!(
            blocks[0],
            Block::Paragraph(vec![
                Span::new("a").italic(),
                Span::new(" "),
                Span::new("b").code(),
                Span::new(" c\nd e"),
            ])
        );
        assert_eq!(blocks[1], Block::Rule);
        assert_eq!(blocks[2], Block::Paragraph(vec![Span::new("xy")]));
        assert_eq!(blocks.len(), 3);
    }

    #[test]
    fn tables_are_not_parsed() {
        let blocks = parse_markdown("| a | b |\n|---|---|\n| 1 | 2 |");

        assert!(matches!(blocks[0], Block::Paragraph(_)));
    }

    #[test]
    fn chunks_keep_spaces_with_the_word_before_and_split_line_breaks() {
        assert_eq!(chunks("ab cd  e"), ["ab ", "cd  ", "e"]);
        assert_eq!(chunks("  ab\ncd\n"), ["  ", "ab", "\n", "cd", "\n"]);
        assert_eq!(chunks(""), Vec::<&str>::new());
    }

    #[test]
    fn the_text_joins_the_blocks_with_line_breaks() {
        let view = RichTextView::markdown(NOTES);

        assert_eq!(
            view.text(),
            "Release notes\nVersion 1.2 adds wrapped labels and fixes:\n\
             Text no longer overflows buttons\nFaster list scrolling\n\
             [dependencies]\npushrod = \"1.2\"\nSee the upgrade guide for details."
        );
    }

    #[test]
    fn text_wraps_at_spaces_to_the_width() {
        let font = Font::default().with_size(BODY_SIZE);
        let blocks = vec![Block::Paragraph(vec![Span::new("aaaa bbbb cccc")])];
        // Seven pixels a character: "aaaa " and "bbbb" take 63 pixels, more than 60.
        let layout = lay_out(&blocks, 60, &font, &font, &mut estimate);

        assert_eq!(layout.rows.len(), 3);
        assert_eq!(layout.height, 3 * line_height(BODY_SIZE));
        assert_eq!(layout.rows[1].first, 1);
        assert_eq!(layout.pieces[1].x, 0);
        assert_eq!(layout.pieces[2].start, 10);
    }

    #[test]
    fn a_word_wider_than_the_width_breaks_between_characters() {
        let font = Font::default().with_size(BODY_SIZE);
        let blocks = vec![Block::Paragraph(vec![Span::new("abcdefghij")])];
        let layout = lay_out(&blocks, 28, &font, &font, &mut estimate);

        let texts = layout
            .pieces
            .iter()
            .map(|piece| piece.text.as_str())
            .collect::<Vec<_>>();

        assert_eq!(texts, ["abcd", "efgh", "ij"]);
        assert_eq!(layout.rows.len(), 3);
    }

    #[test]
    fn offsets_follow_the_text_across_blocks_and_line_breaks() {
        let font = Font::default().with_size(BODY_SIZE);
        let blocks = parse_markdown("ab\n\n```\ncd\nef\n```\n\n---\n\ngh");
        let layout = lay_out(&blocks, 300, &font, &font, &mut estimate);
        let starts = layout
            .pieces
            .iter()
            .map(|piece| (piece.text.as_str(), piece.start))
            .collect::<Vec<_>>();

        assert_eq!(starts, [("ab", 0), ("cd", 3), ("ef", 6), ("gh", 10)]);
    }

    #[test]
    fn points_map_to_the_nearest_character_and_links() {
        let font = Font::default().with_size(BODY_SIZE);
        let blocks = vec![Block::Paragraph(vec![
            Span::new("go "),
            Span::new("here").link("https://example.com"),
        ])];
        let layout = lay_out(&blocks, 300, &font, &font, &mut estimate);

        assert_eq!(layout.offset_at(point(-5, 5), 7), 0);
        assert_eq!(layout.offset_at(point(8, 5), 7), 1);
        assert_eq!(layout.offset_at(point(200, 5), 7), 7);
        assert_eq!(layout.offset_at(point(5, 500), 7), 7);
        assert_eq!(layout.link_at(point(5, 5)), None);
        assert_eq!(layout.link_at(point(25, 5)), Some(0));
        assert_eq!(layout.links, ["https://example.com"]);
    }

    #[test]
    fn selection_is_clamped_and_copies_its_characters() {
        let mut view = RichTextView::markdown("# Title\n\nBody text");

        assert_eq!(view.selection(), None);
        view.select(6, 2);
        assert_eq!(view.selection(), Some((2, 6)));
        assert_eq!(view.selected_text().as_deref(), Some("tle\n"));

        view.select(3, 3);
        assert_eq!(view.selection(), None);

        view.select_all();
        assert_eq!(view.selected_text().as_deref(), Some("Title\nBody text"));

        view.select(100, 0);
        assert_eq!(view.selection(), Some((0, 15)));

        view.clear_selection();
        assert_eq!(view.selected_text(), None);
    }

    #[test]
    fn spans_make_one_paragraph_and_empty_spans_nothing() {
        let view = RichTextView::spans([Span::new("Hello, "), Span::new("world").bold()]);

        assert_eq!(view.get_blocks().len(), 1);
        assert_eq!(view.text(), "Hello, world");
        assert!(RichTextView::spans([Span::new("")]).get_blocks().is_empty());
    }

    #[test]
    fn long_text_scrolls_and_short_text_does_not() {
        let mut view = RichTextView::markdown("Short.").size(300, 200);

        assert_eq!(view.max_scroll(), 0);

        let long = (0..40)
            .map(|n| format!("Paragraph {n}."))
            .collect::<Vec<_>>()
            .join("\n\n");

        view.set_markdown(&long);
        assert!(view.max_scroll() > 0);

        view.scroll_to(u32::MAX);
        assert_eq!(view.scroll_offset(), view.max_scroll());

        assert!(view.scroll_by(-10));
        assert_eq!(view.scroll_offset(), view.max_scroll() - 10);

        view.set_markdown("Short again.");
        assert_eq!(view.scroll_offset(), 0);
    }

    #[test]
    fn heading_sizes_shrink_with_level() {
        assert_eq!(heading_size(1), 22);
        assert_eq!(heading_size(2), 18);
        assert_eq!(heading_size(3), 16);
        assert_eq!(heading_size(6), BODY_SIZE);
        assert_eq!(ListMarker::Number(7).label(), "7.");
        assert_eq!(ListMarker::Bullet.label(), "•");
    }
}
