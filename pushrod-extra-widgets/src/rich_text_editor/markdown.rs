// Rich Text Editor: Markdown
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

//! Reads and writes a [`Document`](super::Document) as Markdown.
//!
//! The subset is what Markdown can say of a document: headings, paragraphs, bold, italic, `code`
//! spans, links, images, bulleted and numbered lists (nested, numbered from 1), code blocks,
//! rules, and line breaks.  Underline, fonts, sizes, colors, alignment, and an image's size have
//! no Markdown, and are left out when writing.  What is written reads back as the same
//! paragraphs.

use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};

use super::document::{CharStyle, Image, Paragraph, ParagraphKind, Run, markers};
use crate::rich_text_view::ListMarker;

/// What the runs being gathered will become.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    /// A paragraph of a kind, at a list depth.
    Paragraph(ParagraphKind, u8),
    /// A further paragraph of the list item above: it joins the item after a line break.
    More,
}

/// Gathers Markdown events into paragraphs.
#[derive(Debug)]
struct Reader {
    /// The finished paragraphs.
    paragraphs: Vec<Paragraph>,
    /// The runs of the paragraph being gathered.
    runs: Vec<Run>,
    /// What the runs will become.
    target: Target,
    /// How many bold runs are open.
    bold: u32,
    /// How many italic runs are open.
    italic: u32,
    /// The open link's destination.
    link: Option<String>,
    /// The open lists, innermost last: `true` for a numbered list.
    lists: Vec<bool>,
    /// The text of the open code block.
    code: Option<String>,
    /// How many HTML blocks are open; their text is dropped.
    html: u32,
    /// The open image, gathering its describing text.
    image: Option<Image>,
}

impl Reader {
    /// Returns the depth of the innermost open list.
    ///
    /// # Returns
    ///
    /// 0 for a top-level list (or none).
    fn depth(&self) -> u8 {
        u8::try_from(self.lists.len().saturating_sub(1)).unwrap_or(u8::MAX)
    }

    /// Returns what a paragraph starting now becomes.
    ///
    /// # Returns
    ///
    /// A further paragraph of the open list item, or a body paragraph.
    fn continuation(&self) -> Target {
        if self.lists.is_empty() {
            Target::Paragraph(ParagraphKind::Body, 0)
        } else {
            Target::More
        }
    }

    /// Finishes the paragraph being gathered, if it has any text.
    fn flush(&mut self) {
        if self.runs.is_empty() {
            return;
        }

        let mut runs = std::mem::take(&mut self.runs);

        match (self.target, self.paragraphs.last_mut()) {
            (Target::More, Some(item)) if item.is_item() => {
                item.runs.push(Run::new("\n"));
                item.runs.append(&mut runs);
            }
            (Target::More, _) => self.paragraphs.push(Paragraph {
                runs,
                ..Paragraph::default()
            }),
            (Target::Paragraph(kind, depth), _) => {
                self.paragraphs.push(Paragraph {
                    runs,
                    ..Paragraph::new(kind).nested(depth)
                });

                if matches!(kind, ParagraphKind::Bullet | ParagraphKind::Numbered) {
                    self.target = Target::More;
                }
            }
        }
    }

    /// Adds text in the current style.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    /// * `code` - Whether it is a `code` span.
    fn push(&mut self, text: &str, code: bool) {
        if self.html > 0 || text.is_empty() {
            return;
        }

        if let Some(image) = self.image.as_mut() {
            image.alt.push_str(text);
            return;
        }

        self.runs.push(Run::styled(
            text,
            CharStyle {
                bold: self.bold > 0,
                italic: self.italic > 0,
                code,
                link: self.link.clone(),
                ..CharStyle::default()
            },
        ));
    }

    /// Handles the start of a Markdown element.
    ///
    /// # Arguments
    ///
    /// * `tag` - The element.
    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph => {
                let item = matches!(
                    self.target,
                    Target::Paragraph(ParagraphKind::Bullet | ParagraphKind::Numbered, _)
                );

                if !(item && self.runs.is_empty()) {
                    self.flush();
                    self.target = self.continuation();
                }
            }
            Tag::Heading { level, .. } => {
                self.flush();
                self.target = Target::Paragraph(
                    ParagraphKind::Heading(match level {
                        HeadingLevel::H1 => 1,
                        HeadingLevel::H2 => 2,
                        HeadingLevel::H3 => 3,
                        HeadingLevel::H4 => 4,
                        HeadingLevel::H5 => 5,
                        HeadingLevel::H6 => 6,
                    }),
                    0,
                );
            }
            Tag::List(first) => {
                self.flush();
                self.lists.push(first.is_some());
            }
            Tag::Item => {
                self.flush();

                let kind = if self.lists.last() == Some(&true) {
                    ParagraphKind::Numbered
                } else {
                    ParagraphKind::Bullet
                };

                self.target = Target::Paragraph(kind, self.depth());
            }
            Tag::CodeBlock(_) => {
                self.flush();
                self.code = Some(String::new());
            }
            Tag::HtmlBlock => self.html += 1,
            Tag::BlockQuote(_) => {
                self.flush();
                self.target = self.continuation();
            }
            Tag::Emphasis => self.italic += 1,
            Tag::Strong => self.bold += 1,
            Tag::Link { dest_url, .. } => self.link = Some(dest_url.to_string()),
            Tag::Image { dest_url, .. } => {
                self.image = Some(Image {
                    path: dest_url.to_string(),
                    alt: String::new(),
                    size: None,
                });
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
                self.target = self.continuation();
            }
            TagEnd::List(_) => {
                self.flush();
                self.lists.pop();
                self.target = self.continuation();
            }
            TagEnd::CodeBlock => {
                if let Some(code) = self.code.take() {
                    self.paragraphs.push(
                        Paragraph::new(ParagraphKind::Code)
                            .with(Run::new(code.trim_end_matches('\n'))),
                    );
                }
            }
            TagEnd::HtmlBlock => self.html = self.html.saturating_sub(1),
            TagEnd::Emphasis => self.italic = self.italic.saturating_sub(1),
            TagEnd::Strong => self.bold = self.bold.saturating_sub(1),
            TagEnd::Link => self.link = None,
            TagEnd::Image => {
                if let Some(image) = self.image.take() {
                    let mut run = Run::image(image);

                    run.style.link = self.link.clone();
                    self.runs.push(run);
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
    fn event(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => match self.code.as_mut() {
                Some(code) => code.push_str(&text),
                None => self.push(&text, false),
            },
            Event::Code(text) => self.push(&text, true),
            Event::SoftBreak => self.push(" ", false),
            Event::HardBreak => self.push("\n", false),
            Event::Rule => {
                self.flush();
                self.paragraphs.push(Paragraph::new(ParagraphKind::Rule));
            }
            _ => {}
        }
    }
}

/// Turns Markdown into paragraphs.  Block quotes become body paragraphs, HTML is dropped, and
/// tables are not parsed.
///
/// # Arguments
///
/// * `text` - The Markdown.
///
/// # Returns
///
/// The paragraphs, in order; none for no text.
pub(crate) fn read(text: &str) -> Vec<Paragraph> {
    let mut reader = Reader {
        paragraphs: Vec::new(),
        runs: Vec::new(),
        target: Target::Paragraph(ParagraphKind::Body, 0),
        bold: 0,
        italic: 0,
        link: None,
        lists: Vec::new(),
        code: None,
        html: 0,
        image: None,
    };

    for event in Parser::new(text) {
        reader.event(event);
    }

    reader.flush();
    reader.paragraphs
}

/// An emphasis mark that is open while runs are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    /// Bold: `**`.
    Bold,
    /// Italic: `*`.
    Italic,
}

impl Mark {
    /// Returns the mark's delimiter.
    ///
    /// # Returns
    ///
    /// `"**"` or `"*"`.
    fn delimiter(self) -> &'static str {
        match self {
            Mark::Bold => "**",
            Mark::Italic => "*",
        }
    }

    /// Returns whether a style has the mark.
    ///
    /// # Arguments
    ///
    /// * `style` - The style.
    ///
    /// # Returns
    ///
    /// `true` if it does.
    fn on(self, style: &CharStyle) -> bool {
        match self {
            Mark::Bold => style.bold,
            Mark::Italic => style.italic,
        }
    }
}

/// Writes a paragraph's runs as Markdown.
#[derive(Debug, Default)]
struct Inline {
    /// What is written so far.
    out: String,
    /// The open marks, innermost last.
    open: Vec<Mark>,
    /// The open link's destination.
    link: Option<String>,
    /// How long `out` was just after marks closed: a mark that opens right there needs
    /// something between the two, or Markdown reads them as one run of asterisks.
    closed_at: Option<usize>,
}

/// What goes between a closing mark and an opening mark with nothing between them: a comment,
/// which shows as nothing.
const SEPARATOR: &str = "<!-- -->";

impl Inline {
    /// Returns whether the next character starts a line.
    ///
    /// # Returns
    ///
    /// `true` at the start of the paragraph, or after a line break.
    fn at_line_start(&self) -> bool {
        self.out.is_empty() || self.out.ends_with('\n')
    }

    /// Returns whether the line so far is only digits, so that a period or a parenthesis next
    /// would make it a numbered list item.
    ///
    /// # Returns
    ///
    /// `true` if it is.
    fn after_number(&self) -> bool {
        let line = self.out.rsplit('\n').next().unwrap_or("");

        !line.is_empty() && line.chars().all(|digit| digit.is_ascii_digit())
    }

    /// Closes marks, keeping the white space written last outside them: a closing mark after
    /// white space is not one.
    ///
    /// # Arguments
    ///
    /// * `keep` - Says whether a mark stays open; marks above one that closes close too.
    fn close(&mut self, keep: &dyn Fn(Mark) -> bool) {
        if self.open.iter().all(|mark| keep(*mark)) {
            return;
        }

        let mut moved = String::new();

        loop {
            if self.out.ends_with("\\\n") {
                self.out.truncate(self.out.len() - 2);
                moved.insert_str(0, "\\\n");
            } else if self.out.ends_with([' ', '\t']) {
                let space = self.out.pop().unwrap_or(' ');

                moved.insert(0, space);
            } else {
                break;
            }
        }

        while self.open.iter().any(|mark| !keep(*mark)) {
            if let Some(mark) = self.open.pop() {
                self.out.push_str(mark.delimiter());
            }
        }

        self.closed_at = Some(self.out.len());
        self.out.push_str(&moved);
    }

    /// Writes text, escaping what Markdown would read as markup.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    fn text(&mut self, text: &str) {
        for c in text.chars() {
            let start = self.at_line_start();

            match c {
                '\n' => self.out.push_str("\\\n"),
                ' ' if start => self.out.push_str("&#32;"),
                '\t' if start => self.out.push_str("&#9;"),
                '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '&' => {
                    self.out.push('\\');
                    self.out.push(c);
                }
                '#' | '>' | '-' | '+' | '=' | '~' if start => {
                    self.out.push('\\');
                    self.out.push(c);
                }
                '.' | ')' if self.after_number() => {
                    self.out.push('\\');
                    self.out.push(c);
                }
                _ => self.out.push(c),
            }
        }
    }

    /// Writes one run: closes the marks and the link it does not have, opens the ones it adds,
    /// and writes its text, `code` span, or image.
    ///
    /// # Arguments
    ///
    /// * `run` - The run.
    fn run(&mut self, run: &Run) {
        let style = &run.style;

        if self.link != style.link {
            self.close(&|_| false);

            if let Some(url) = self.link.take() {
                self.out.push_str(&format!("]({})", destination(&url)));
            }
        } else {
            self.close(&|mark| mark.on(style));
        }

        // White space goes before an opening mark: an opening mark before white space is not one.
        let plain = run.image.is_none() && !style.code;
        let body = if plain {
            run.text.trim_start_matches([' ', '\t', '\n'])
        } else {
            run.text.as_str()
        };

        self.text(&run.text[..run.text.len() - body.len()]);

        if body.is_empty() {
            return;
        }

        if self.link != style.link {
            self.link = style.link.clone();
            self.out.push('[');
        }

        for mark in [Mark::Bold, Mark::Italic] {
            if mark.on(style) && !self.open.contains(&mark) {
                if self.closed_at == Some(self.out.len()) {
                    self.out.push_str(SEPARATOR);
                }

                self.open.push(mark);
                self.out.push_str(mark.delimiter());
            }
        }

        if let Some(image) = &run.image {
            self.out.push_str("![");
            self.text(&image.alt);
            self.out
                .push_str(&format!("]({})", destination(&image.path)));
        } else if style.code {
            self.out.push_str(&code_span(body));
        } else {
            self.text(body);
        }
    }

    /// Closes what is open and returns the Markdown, with white space at its end kept as
    /// character references, which Markdown does not strip.
    ///
    /// # Returns
    ///
    /// The paragraph's Markdown.
    fn finish(mut self) -> String {
        self.close(&|_| false);

        if let Some(url) = self.link.take() {
            self.out.push_str(&format!("]({})", destination(&url)));
        }

        let kept = self.out.trim_end_matches([' ', '\t']).len();
        let spaces = self.out.split_off(kept);

        for space in spaces.chars() {
            self.out
                .push_str(if space == ' ' { "&#32;" } else { "&#9;" });
        }

        self.out
    }
}

/// Writes a link's or an image's destination.
///
/// # Arguments
///
/// * `url` - The destination.
///
/// # Returns
///
/// The destination, in angle brackets if it has spaces or parentheses.
fn destination(url: &str) -> String {
    if url.is_empty() || url.contains([' ', '(', ')', '<', '>']) {
        format!("<{}>", url.replace(['<', '>'], ""))
    } else {
        url.to_string()
    }
}

/// Writes a `code` span, inside more backticks than the code has in a row.
///
/// # Arguments
///
/// * `code` - The code.
///
/// # Returns
///
/// The span.
fn code_span(code: &str) -> String {
    let fence = "`".repeat(longest_run(code, '`') + 1);
    let pad = if code.starts_with('`') || code.ends_with('`') || code.starts_with(' ') {
        " "
    } else {
        ""
    };

    format!("{fence}{pad}{code}{pad}{fence}")
}

/// Returns the length of the longest run of a character in text.
///
/// # Arguments
///
/// * `text` - The text.
/// * `of` - The character.
///
/// # Returns
///
/// The number of times it repeats in a row, at most.
fn longest_run(text: &str, of: char) -> usize {
    let mut longest = 0;
    let mut run = 0;

    for c in text.chars() {
        run = if c == of { run + 1 } else { 0 };
        longest = longest.max(run);
    }

    longest
}

/// Writes runs as Markdown.
///
/// # Arguments
///
/// * `runs` - The runs of one paragraph.
///
/// # Returns
///
/// The Markdown; a line break in the text is a backslash and a line break.
fn inline(runs: &[Run]) -> String {
    let mut writer = Inline::default();

    for run in runs {
        writer.run(run);
    }

    writer.finish()
}

/// Writes paragraphs as Markdown.  Paragraphs are separated by a blank line, the items of a
/// list by a line break; an empty paragraph is left out.
///
/// # Arguments
///
/// * `paragraphs` - The paragraphs.
///
/// # Returns
///
/// The Markdown.
pub(crate) fn write(paragraphs: &[Paragraph]) -> String {
    let mut out = String::new();
    // The width of the marker of each open list level: what the levels below are indented by.
    let mut widths: Vec<usize> = Vec::new();
    let mut previous_item: Option<bool> = None;

    for (paragraph, marker) in paragraphs.iter().zip(markers(paragraphs)) {
        let wordless = matches!(paragraph.kind, ParagraphKind::Rule | ParagraphKind::Code);

        if paragraph.is_empty() && !wordless {
            continue;
        }

        match previous_item {
            Some(true) if paragraph.is_item() => out.push('\n'),
            Some(_) => out.push_str("\n\n"),
            None => {}
        }

        if !paragraph.is_item() {
            widths.clear();
        }

        match paragraph.kind {
            ParagraphKind::Heading(level) => {
                out.push_str(&"#".repeat(usize::from(level.clamp(1, 6))));
                out.push(' ');
                out.push_str(&inline(&paragraph.runs).replace("\\\n", " "));
            }
            ParagraphKind::Body => out.push_str(&inline(&paragraph.runs)),
            ParagraphKind::Bullet | ParagraphKind::Numbered => {
                widths.truncate(usize::from(paragraph.depth));

                let indent = widths.iter().sum::<usize>();
                let label = match marker {
                    Some(ListMarker::Number(number)) => format!("{number}. "),
                    _ => "- ".to_string(),
                };
                let hang = " ".repeat(indent + label.len());

                widths.push(label.len());
                out.push_str(&" ".repeat(indent));
                out.push_str(&label);
                out.push_str(&inline(&paragraph.runs).replace('\n', &format!("\n{hang}")));
            }
            ParagraphKind::Code => {
                let code = paragraph.text();
                let fence = "`".repeat(longest_run(&code, '`').max(2) + 1);

                out.push_str(&format!("{fence}\n{code}\n{fence}"));
            }
            ParagraphKind::Rule => out.push_str("---"),
        }

        previous_item = Some(paragraph.is_item());
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rich_text_editor::document::Document;

    /// Returns a style with marks.
    fn style(bold: bool, italic: bool) -> CharStyle {
        CharStyle {
            bold,
            italic,
            ..CharStyle::default()
        }
    }

    /// Asserts that paragraphs written as Markdown read back the same, and returns the Markdown.
    fn round_trip(paragraphs: Vec<Paragraph>) -> String {
        let document = Document::from_paragraphs(paragraphs);
        let markdown = write(document.paragraphs());
        let back = Document::from_paragraphs(read(&markdown));

        assert_eq!(back, document, "{markdown}");
        markdown
    }

    #[test]
    fn every_kind_of_paragraph_round_trips() {
        let link = CharStyle {
            link: Some("https://example.com/guide".to_string()),
            ..CharStyle::default()
        };
        let code = CharStyle {
            code: true,
            ..CharStyle::default()
        };
        let markdown = round_trip(vec![
            Paragraph::new(ParagraphKind::Heading(1)).with(Run::new("Release notes")),
            Paragraph::default()
                .with(Run::new("Version 1.2 adds "))
                .with(Run::styled("wrapped labels", style(true, false)))
                .with(Run::new(" and "))
                .with(Run::styled("more", style(false, true)))
                .with(Run::new(": run "))
                .with(Run::styled("cargo update", code))
                .with(Run::new(".")),
            Paragraph::new(ParagraphKind::Bullet).with(Run::new("Text no longer overflows")),
            Paragraph::new(ParagraphKind::Bullet).with(Run::new("Faster scrolling")),
            Paragraph::new(ParagraphKind::Numbered)
                .nested(1)
                .with(Run::new("inner one")),
            Paragraph::new(ParagraphKind::Numbered)
                .nested(1)
                .with(Run::new("inner two")),
            Paragraph::new(ParagraphKind::Code).with(Run::new("[dependencies]\npushrod = \"1.2\"")),
            Paragraph::new(ParagraphKind::Rule),
            Paragraph::new(ParagraphKind::Heading(3)).with(Run::new("More")),
            Paragraph::default()
                .with(Run::new("See the "))
                .with(Run::styled("upgrade guide", link))
                .with(Run::new(" and "))
                .with(Run::image(Image {
                    path: "images/logo.png".to_string(),
                    alt: "the logo".to_string(),
                    size: None,
                }))
                .with(Run::new(".")),
        ]);

        assert_eq!(
            markdown,
            "# Release notes\n\n\
             Version 1.2 adds **wrapped labels** and *more*: run `cargo update`.\n\n\
             - Text no longer overflows\n\
             - Faster scrolling\n  1. inner one\n  2. inner two\n\n\
             ```\n[dependencies]\npushrod = \"1.2\"\n```\n\n\
             ---\n\n\
             ### More\n\n\
             See the [upgrade guide](https://example.com/guide) and ![the logo](images/logo.png)."
        );
    }

    #[test]
    fn neighboring_marks_round_trip() {
        let markdown = round_trip(vec![
            Paragraph::default()
                .with(Run::styled("bold", style(true, false)))
                .with(Run::styled("both", style(true, true)))
                .with(Run::styled("italic", style(false, true)))
                .with(Run::new(" plain "))
                .with(Run::styled("italic", style(false, true)))
                .with(Run::styled("bold", style(true, false))),
        ]);

        assert_eq!(
            markdown,
            "**bold*both***<!-- -->*italic* plain *italic*<!-- -->**bold**"
        );
        round_trip(vec![
            Paragraph::default()
                .with(Run::new("a"))
                .with(Run::styled("b", style(true, false)))
                .with(Run::new("c")),
        ]);
    }

    #[test]
    fn white_space_at_the_edge_of_a_mark_moves_outside_it() {
        let document = Document::from_paragraphs([Paragraph::default()
            .with(Run::styled("bold ", style(true, false)))
            .with(Run::new("then"))
            .with(Run::styled(" italic", style(false, true)))]);
        let markdown = write(document.paragraphs());

        assert_eq!(markdown, "**bold** then *italic*");
        assert_eq!(
            Document::from_paragraphs(read(&markdown)).text(),
            "bold then italic"
        );
    }

    #[test]
    fn text_that_looks_like_markup_is_escaped() {
        let markdown = round_trip(vec![
            Paragraph::default().with(Run::new("# not a heading, *not* italic, [not] a link")),
            Paragraph::default().with(Run::new("1. not a list")),
            Paragraph::default().with(Run::new("- not a bullet")),
            Paragraph::default().with(Run::new("> not a quote & <b>not</b> HTML `x` a_b")),
            Paragraph::default().with(Run::new("  indented, and spaced at the end  ")),
        ]);

        assert!(markdown.starts_with("\\# not a heading, \\*not\\* italic"));
        assert!(markdown.contains("1\\. not a list"));
        assert!(markdown.contains("&#32; indented, and spaced at the end&#32;&#32;"));
    }

    #[test]
    fn line_breaks_and_links_with_spaces_round_trip() {
        let link = CharStyle {
            link: Some("notes/my file (1).md".to_string()),
            ..CharStyle::default()
        };
        let markdown = round_trip(vec![
            Paragraph::default().with(Run::new("one\ntwo")),
            Paragraph::new(ParagraphKind::Bullet).with(Run::new("first\nsecond")),
            Paragraph::default().with(Run::styled("a file", link)),
            Paragraph::new(ParagraphKind::Code).with(Run::new("```\nfenced\n```")),
        ]);

        assert!(markdown.starts_with("one\\\ntwo\n\n- first\\\n  second\n\n"));
        assert!(markdown.contains("[a file](<notes/my file (1).md>)"));
    }

    #[test]
    fn what_markdown_cannot_say_is_left_out() {
        let fancy = CharStyle {
            underline: true,
            size: Some(20),
            family: Some("Serif".to_string()),
            ..CharStyle::default()
        };
        let document = Document::from_paragraphs([
            Paragraph::default(),
            Paragraph::new(ParagraphKind::Heading(2))
                .aligned(pushrod::paint::TextJustify::Center)
                .with(Run::styled("Title", fancy)),
        ]);

        assert_eq!(write(document.paragraphs()), "## Title");
    }

    #[test]
    fn block_quotes_html_and_loose_items_read_as_the_view_reads_them() {
        let paragraphs = read("> quoted\n\n<div>gone</div>\n\n- first\n\n  more\n\n- second\n");

        assert_eq!(paragraphs.len(), 3);
        assert_eq!(paragraphs[0].kind, ParagraphKind::Body);
        assert_eq!(paragraphs[1].text(), "first\nmore");
        assert_eq!(paragraphs[2].kind, ParagraphKind::Bullet);
        assert!(read("").is_empty());
    }
}
