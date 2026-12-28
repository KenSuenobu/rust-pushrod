// Help View Document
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

//! A help page's document: Markdown parsed into blocks, with tables, images, and an anchor for
//! every heading, and the table of contents drawn from the headings.

use pulldown_cmark::{Event as MdEvent, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::rich_text_view::{ListMarker, Span};

/// The deepest heading level listed in the table of contents.
pub(crate) const CONTENTS_DEPTH: u8 = 3;

/// A block of a help page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum HelpBlock {
    /// A heading, larger and bold.
    Heading {
        /// The level, 1 (largest) to 6.
        level: u8,
        /// The heading's text.
        spans: Vec<Span>,
        /// The name a link uses to reach it: `page#anchor`.
        anchor: String,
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
    /// A code block, kept as written.
    Code(String),
    /// A horizontal rule.
    Rule,
    /// A table: the header row first, then the body rows; each cell is a run of spans.
    Table(Vec<Vec<Vec<Span>>>),
    /// An image on a line of its own.
    Image {
        /// The image file's path, or an `image_data` key.
        source: String,
        /// The alternative text, shown when the image cannot be drawn.
        alt: String,
    },
}

/// One entry of a page's table of contents: a heading of level 1 to 3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentsEntry {
    /// The heading's level, 1 to 3; deeper entries are indented further.
    pub level: u8,
    /// The heading's text.
    pub title: String,
    /// The heading's anchor: a link to `#anchor` (or `page#anchor`) scrolls to it.
    pub anchor: String,
}

/// A parsed page.
#[derive(Debug, Clone)]
pub(crate) struct HelpDocument {
    /// The blocks, in order.
    pub(crate) blocks: Vec<HelpBlock>,
    /// The table of contents.
    pub(crate) contents: Vec<ContentsEntry>,
    /// For each contents entry, the index of its heading among all the page's headings.
    pub(crate) contents_headings: Vec<usize>,
    /// The anchors of all the page's headings, in order.
    pub(crate) anchors: Vec<String>,
}

impl HelpDocument {
    /// Parses Markdown into a page.
    ///
    /// # Arguments
    ///
    /// * `markdown` - The page's Markdown (CommonMark with tables).
    ///
    /// # Returns
    ///
    /// The page.
    pub(crate) fn parse(markdown: &str) -> Self {
        let blocks = parse_help_markdown(markdown);
        let mut contents = Vec::new();
        let mut contents_headings = Vec::new();
        let mut anchors = Vec::new();

        for block in &blocks {
            if let HelpBlock::Heading {
                level,
                spans,
                anchor,
            } = block
            {
                if *level <= CONTENTS_DEPTH {
                    contents.push(ContentsEntry {
                        level: *level,
                        title: spans_text(spans),
                        anchor: anchor.clone(),
                    });
                    contents_headings.push(anchors.len());
                }

                anchors.push(anchor.clone());
            }
        }

        Self {
            blocks,
            contents,
            contents_headings,
            anchors,
        }
    }

    /// Returns the page's title: the text of its first level-1 heading.
    ///
    /// # Returns
    ///
    /// The title, or `None` when the page has no level-1 heading.
    pub(crate) fn title(&self) -> Option<String> {
        self.blocks.iter().find_map(|block| match block {
            HelpBlock::Heading {
                level: 1, spans, ..
            } => Some(spans_text(spans)),
            _ => None,
        })
    }
}

/// Joins the text of spans.
///
/// # Arguments
///
/// * `spans` - The spans.
///
/// # Returns
///
/// Their text, without styles.
pub(crate) fn spans_text(spans: &[Span]) -> String {
    spans.iter().map(|span| span.text.as_str()).collect()
}

/// Makes a heading's anchor, the way GitHub does: lower case, spaces become hyphens, and
/// punctuation other than `-` and `_` is dropped.
///
/// # Arguments
///
/// * `title` - The heading's text.
///
/// # Returns
///
/// The anchor; empty if the title has no letters or digits.
pub(crate) fn slug(title: &str) -> String {
    title
        .trim()
        .chars()
        .filter_map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                Some(c.to_lowercase().next().unwrap_or(c))
            } else if c.is_whitespace() {
                Some('-')
            } else {
                None
            }
        })
        .collect()
}

/// Returns whether a link leaves the help: it starts with a scheme such as `https:` or
/// `mailto:`.  Any other destination names a page, a heading, or both.
///
/// # Arguments
///
/// * `url` - The link's destination.
///
/// # Returns
///
/// `true` for an external link.
pub(crate) fn is_external(url: &str) -> bool {
    let Some((scheme, _)) = url.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();

    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// Parses Markdown into help blocks.
///
/// # Arguments
///
/// * `text` - The Markdown.
///
/// # Returns
///
/// The blocks, in order.
fn parse_help_markdown(text: &str) -> Vec<HelpBlock> {
    let mut builder = Builder::default();

    for event in Parser::new_ext(text, Options::ENABLE_TABLES) {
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

/// Gathers Markdown events into help blocks.
#[derive(Debug)]
struct Builder {
    /// The finished blocks.
    blocks: Vec<HelpBlock>,
    /// The spans of the block (or table cell) being gathered.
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
    /// The open table's finished rows.
    table: Option<Vec<Vec<Vec<Span>>>>,
    /// The open table row's finished cells.
    row: Vec<Vec<Span>>,
    /// The open image's source and the alternative text gathered so far.
    image: Option<(String, String)>,
    /// The anchors given so far, to make repeated ones unique.
    anchors: Vec<String>,
}

impl Default for Builder {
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
            table: None,
            row: Vec::new(),
            image: None,
            anchors: Vec::new(),
        }
    }
}

impl Builder {
    /// Returns the depth of the innermost open list.
    ///
    /// # Returns
    ///
    /// 0 for a top-level list (or none), up to 255.
    fn depth(&self) -> u8 {
        u8::try_from(self.lists.len().saturating_sub(1)).unwrap_or(u8::MAX)
    }

    /// Returns what a paragraph starting now becomes.
    ///
    /// # Returns
    ///
    /// A further paragraph of the open list item, or a plain paragraph.
    fn continuation(&self) -> Pending {
        if self.lists.is_empty() {
            Pending::Paragraph
        } else {
            Pending::Item(None, self.depth())
        }
    }

    /// Returns a unique anchor for a heading: its slug, followed by `-1`, `-2`, ... when an
    /// earlier heading has the same one.
    ///
    /// # Arguments
    ///
    /// * `spans` - The heading's text.
    ///
    /// # Returns
    ///
    /// The anchor.
    fn anchor(&mut self, spans: &[Span]) -> String {
        let base = slug(&spans_text(spans));
        let mut anchor = base.clone();
        let mut n = 0;

        while self.anchors.contains(&anchor) {
            n += 1;
            anchor = format!("{base}-{n}");
        }

        self.anchors.push(anchor.clone());
        anchor
    }

    /// Finishes the block being gathered, if it has any text.  Inside a table, the spans
    /// belong to the cell, which its end finishes.
    fn flush(&mut self) {
        if self.spans.is_empty() || self.table.is_some() {
            return;
        }

        let spans = std::mem::take(&mut self.spans);
        let block = match self.pending {
            Pending::Paragraph => HelpBlock::Paragraph(spans),
            Pending::Heading(level) => HelpBlock::Heading {
                level,
                anchor: self.anchor(&spans),
                spans,
            },
            Pending::Item(marker, depth) => HelpBlock::Item {
                marker,
                depth,
                spans,
            },
        };

        self.blocks.push(block);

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

        if let Some((_, alt)) = self.image.as_mut() {
            alt.push_str(text);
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
            Some(last)
                if !code
                    && !last.code
                    && last.bold == span.bold
                    && last.italic == span.italic
                    && last.link == span.link =>
            {
                last.text.push_str(text);
            }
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
            Tag::Table(_) => {
                self.flush();
                self.table = Some(Vec::new());
            }
            Tag::TableHead | Tag::TableRow => self.row.clear(),
            Tag::TableCell => self.spans.clear(),
            Tag::Emphasis => self.italic += 1,
            Tag::Strong => self.bold += 1,
            Tag::Link { dest_url, .. } => self.link = Some(dest_url.to_string()),
            // In a table cell, an image is its alternative text.
            Tag::Image { dest_url, .. } if self.table.is_none() => {
                self.flush();
                self.image = Some((dest_url.to_string(), String::new()));
            }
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
            TagEnd::Paragraph | TagEnd::BlockQuote(_) | TagEnd::Heading(_) | TagEnd::Item => {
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
                        .push(HelpBlock::Code(code.trim_end_matches('\n').to_string()));
                }
            }
            TagEnd::HtmlBlock => self.html = self.html.saturating_sub(1),
            TagEnd::TableCell => {
                let cell = std::mem::take(&mut self.spans);

                self.row.push(cell);
            }
            TagEnd::TableHead | TagEnd::TableRow => {
                let row = std::mem::take(&mut self.row);

                if let Some(table) = self.table.as_mut() {
                    table.push(row);
                }
            }
            TagEnd::Table => {
                if let Some(table) = self.table.take() {
                    self.blocks.push(HelpBlock::Table(table));
                }

                self.pending = self.continuation();
            }
            TagEnd::Emphasis => self.italic = self.italic.saturating_sub(1),
            TagEnd::Strong => self.bold = self.bold.saturating_sub(1),
            TagEnd::Link => self.link = None,
            TagEnd::Image => {
                if let Some((source, alt)) = self.image.take() {
                    self.blocks.push(HelpBlock::Image { source, alt });
                }
            }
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
                self.blocks.push(HelpBlock::Rule);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A guide with every kind of block.
    const GUIDE: &str = "# Getting started\n\nSee [keys](shortcuts#files).\n\n\
                         ## Drawing a shape\n\n1. Choose a tool.\n2. Drag.\n\n\
                         ![The tool palette](palette.png)\n\n\
                         | Command | Keys |\n|---|---|\n| Save | **Ctrl+S** |\n\n\
                         ```\nsketchpad --open\n```\n\n#### Small print\n\n## Drawing a shape\n";

    #[test]
    fn a_guide_has_headings_lists_images_tables_and_code() {
        let document = HelpDocument::parse(GUIDE);
        let blocks = &document.blocks;

        assert!(
            matches!(&blocks[0], HelpBlock::Heading { level: 1, anchor, .. } if anchor == "getting-started")
        );
        assert!(matches!(&blocks[1], HelpBlock::Paragraph(spans)
            if spans[1].link.as_deref() == Some("shortcuts#files")));
        assert!(matches!(
            &blocks[3],
            HelpBlock::Item {
                marker: Some(ListMarker::Number(1)),
                ..
            }
        ));
        assert_eq!(
            blocks[5],
            HelpBlock::Image {
                source: "palette.png".to_string(),
                alt: "The tool palette".to_string()
            }
        );

        let HelpBlock::Table(rows) = &blocks[6] else {
            panic!("not a table: {:?}", blocks[6]);
        };

        assert_eq!(rows.len(), 2);
        assert_eq!(spans_text(&rows[0][1]), "Keys");
        assert!(rows[1][1][0].bold);
        assert_eq!(blocks[7], HelpBlock::Code("sketchpad --open".to_string()));
    }

    #[test]
    fn the_contents_list_headings_to_level_three_with_unique_anchors() {
        let document = HelpDocument::parse(GUIDE);
        let anchors: Vec<_> = document
            .contents
            .iter()
            .map(|e| e.anchor.as_str())
            .collect();

        assert_eq!(
            anchors,
            ["getting-started", "drawing-a-shape", "drawing-a-shape-1"]
        );
        assert_eq!(document.contents_headings, [0, 1, 3]);
        assert_eq!(document.anchors[2], "small-print");
        assert_eq!(document.title().as_deref(), Some("Getting started"));
    }

    #[test]
    fn slugs_and_external_links() {
        assert_eq!(slug("Saving your work!"), "saving-your-work");
        assert_eq!(slug(" Ctrl+S & more_1 "), "ctrls--more_1");
        assert!(is_external("https://example.com"));
        assert!(is_external("mailto:jane.doe@example.com"));
        assert!(!is_external("shortcuts#files"));
        assert!(!is_external("#saving-your-work"));
        assert!(!is_external("guide.md"));
    }
}
