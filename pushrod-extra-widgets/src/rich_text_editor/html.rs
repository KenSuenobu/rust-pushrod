// Rich Text Editor: HTML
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

//! Reads and writes a [`Document`](super::Document) as a small subset of HTML.
//!
//! | The document | HTML |
//! |---|---|
//! | Paragraphs and headings | `<p>`, `<h1>` to `<h6>` |
//! | Lists | `<ul>`, `<ol>`, `<li>`, nested |
//! | Code blocks and rules | `<pre>`, `<hr>` |
//! | Alignment | `style="text-align: center"` (or `right`) on the paragraph |
//! | Bold, italic, underline, code | `<b>`, `<i>`, `<u>`, `<code>` (`<strong>` and `<em>` are read too) |
//! | Font, size, color | `<span style="font-family: ..; font-size: 12pt; color: #rrggbb">` |
//! | Links and images | `<a href>`, `<img src alt width height>` |
//! | Line breaks | `<br>` |
//!
//! Everything a document holds is written, so what is written reads back the same.  Reading is
//! forgiving: tags it does not know are skipped and their text kept, `<script>`, `<style>`, and
//! `<head>` are dropped whole, and white space is collapsed as a browser collapses it.

use pushrod::color::Color;
use pushrod::geometry::size;
use pushrod::paint::TextJustify;

use super::document::{CharStyle, Image, Paragraph, ParagraphKind, Run};

/// Escapes text for HTML.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// The text with `&`, `<`, `>`, and `"` as character references.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());

    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }

    out
}

/// Writes the attribute that aligns a paragraph.
///
/// # Arguments
///
/// * `alignment` - The alignment.
///
/// # Returns
///
/// The attribute, with a space before it; nothing for the left.
fn align(alignment: TextJustify) -> &'static str {
    match alignment {
        TextJustify::Center => " style=\"text-align: center\"",
        TextJustify::Trailing => " style=\"text-align: right\"",
        _ => "",
    }
}

/// Writes a paragraph's runs.
///
/// # Arguments
///
/// * `paragraph` - The paragraph.
///
/// # Returns
///
/// The HTML.  A space a browser would collapse (at either end, or beside another space or a line
/// break) is written as a character reference, so that it reads back.
fn inline(paragraph: &Paragraph) -> String {
    let chars = paragraph.text().chars().collect::<Vec<_>>();
    let fragile = |index: usize| {
        let before = index.checked_sub(1).map(|at| chars[at]);
        let after = chars.get(index + 1).copied();

        matches!(before, None | Some(' ' | '\n')) || matches!(after, None | Some('\n'))
    };
    let mut out = String::new();
    let mut index = 0;

    for run in &paragraph.runs {
        let style = &run.style;
        let mut span = Vec::new();

        if let Some(family) = &style.family {
            span.push(format!("font-family: {}", escape(family)));
        }

        if let Some(size) = style.size {
            span.push(format!("font-size: {size}pt"));
        }

        if let Some(color) = style.color {
            span.push(format!(
                "color: #{:02x}{:02x}{:02x}",
                color.r, color.g, color.b
            ));
        }

        let tags = [
            (style.bold, "b"),
            (style.italic, "i"),
            (style.underline, "u"),
            (style.code, "code"),
        ];

        if let Some(url) = &style.link {
            out.push_str(&format!("<a href=\"{}\">", escape(url)));
        }

        if !span.is_empty() {
            out.push_str(&format!("<span style=\"{}\">", span.join("; ")));
        }

        for (_, tag) in tags.iter().filter(|(on, _)| *on) {
            out.push_str(&format!("<{tag}>"));
        }

        if let Some(image) = &run.image {
            out.push_str(&format!(
                "<img src=\"{}\" alt=\"{}\"",
                escape(&image.path),
                escape(&image.alt)
            ));

            if let Some(size) = image.size {
                out.push_str(&format!(" width=\"{}\" height=\"{}\"", size.w, size.h));
            }

            out.push('>');
            index += 1;
        } else {
            for c in run.text.chars() {
                match c {
                    '\n' => out.push_str("<br>"),
                    ' ' if fragile(index) => out.push_str("&#32;"),
                    '\t' => out.push_str("&#9;"),
                    '\u{a0}' => out.push_str("&nbsp;"),
                    _ => out.push_str(&escape(c.encode_utf8(&mut [0; 4]))),
                }

                index += 1;
            }
        }

        for (_, tag) in tags.iter().rev().filter(|(on, _)| *on) {
            out.push_str(&format!("</{tag}>"));
        }

        if !span.is_empty() {
            out.push_str("</span>");
        }

        if style.link.is_some() {
            out.push_str("</a>");
        }
    }

    out
}

/// Writes paragraphs as HTML, a block on each line.
///
/// # Arguments
///
/// * `paragraphs` - The paragraphs.
///
/// # Returns
///
/// The HTML: the blocks only, without `<html>` or `<body>` around them.
pub(crate) fn write(paragraphs: &[Paragraph]) -> String {
    let mut lines: Vec<String> = Vec::new();
    // The open lists, outermost first: `true` for a numbered list.
    let mut lists: Vec<bool> = Vec::new();
    let list = |numbered: bool| if numbered { "ol" } else { "ul" };

    for paragraph in paragraphs {
        let depth = if paragraph.is_item() {
            usize::from(paragraph.depth) + 1
        } else {
            0
        };
        let numbered = paragraph.kind == ParagraphKind::Numbered;
        let mut line = String::new();

        // Close the lists deeper than this item, and a list of the other kind at its depth.
        while lists.len() > depth || (lists.len() == depth && lists.last() != Some(&numbered)) {
            let Some(closed) = lists.pop() else {
                break;
            };

            line.push_str(&format!("</li></{}>", list(closed)));
        }

        if depth > 0 && lists.len() == depth {
            line.push_str("</li>");
        }

        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }

        while lists.len() < depth {
            lists.push(numbered);
            line.push_str(&format!("<{}>", list(numbered)));

            // A level that is skipped still needs an item to hold the list below it.
            if lists.len() < depth {
                line.push_str("<li>");
            }
        }

        let attribute = align(paragraph.alignment);
        let body = inline(paragraph);

        line.push_str(&match paragraph.kind {
            ParagraphKind::Body => format!("<p{attribute}>{body}</p>"),
            ParagraphKind::Heading(level) => {
                let level = level.clamp(1, 6);

                format!("<h{level}{attribute}>{body}</h{level}>")
            }
            ParagraphKind::Bullet | ParagraphKind::Numbered => format!("<li{attribute}>{body}"),
            ParagraphKind::Code => {
                let code = paragraph.text();
                // A browser drops a line break right after `<pre>`: write the one that is text twice.
                let first = if code.starts_with('\n') { "\n" } else { "" };

                format!(
                    "<pre>{first}{}</pre>",
                    escape(&code).replace("&quot;", "\"")
                )
            }
            ParagraphKind::Rule => "<hr>".to_string(),
        });
        lines.push(line);
    }

    let closing = lists
        .iter()
        .rev()
        .map(|numbered| format!("</li></{}>", list(*numbered)))
        .collect::<String>();

    if !closing.is_empty() {
        lines.push(closing);
    }

    lines.join("\n")
}

/// A tag: its name and attributes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Element {
    /// The name, in lowercase.
    name: String,
    /// Whether it is a closing tag.
    closing: bool,
    /// The attributes: lowercase names and decoded values.
    attributes: Vec<(String, String)>,
}

impl Element {
    /// Returns an attribute's value.
    ///
    /// # Arguments
    ///
    /// * `name` - The attribute's name, in lowercase.
    ///
    /// # Returns
    ///
    /// The value, or `None` if the tag does not have it.
    fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// Returns a property of the tag's `style` attribute.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name, in lowercase.
    ///
    /// # Returns
    ///
    /// The value, trimmed, or `None` if the style does not set it.
    fn property(&self, name: &str) -> Option<&str> {
        self.attribute("style")?.split(';').find_map(|part| {
            let (key, value) = part.split_once(':')?;

            key.trim()
                .eq_ignore_ascii_case(name)
                .then_some(value.trim())
        })
    }
}

/// Decodes a character reference.
///
/// # Arguments
///
/// * `name` - What is between the `&` and the `;`.
///
/// # Returns
///
/// The character, or `None` for a name that is not known.
fn entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some('\u{a0}'),
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };

            char::from_u32(code)
        }
    }
}

/// Decodes the character references in text.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// Each character, and whether it came from a reference: white space that did is kept as
/// written.
fn decode(text: &str) -> Vec<(char, bool)> {
    let mut out = Vec::new();
    let mut rest = text;

    while let Some(c) = rest.chars().next() {
        let reference = rest
            .strip_prefix('&')
            .and_then(|after| after.split_once(';'))
            .filter(|(name, _)| name.len() <= 10)
            .and_then(|(name, after)| entity(name).map(|decoded| (decoded, after)));

        match reference {
            Some((decoded, after)) => {
                out.push((decoded, true));
                rest = after;
            }
            None => {
                out.push((c, false));
                rest = &rest[c.len_utf8()..];
            }
        }
    }

    out
}

/// Reads a tag.
///
/// # Arguments
///
/// * `source` - What is between the `<` and the `>`.
///
/// # Returns
///
/// The tag, or `None` for a comment, a declaration, or something that is not a tag.
fn element(source: &str) -> Option<Element> {
    let (closing, source) = match source.strip_prefix('/') {
        Some(rest) => (true, rest),
        None => (false, source),
    };
    let end = source
        .find(|c: char| !c.is_ascii_alphanumeric())
        .unwrap_or(source.len());
    let name = source[..end].to_ascii_lowercase();

    if name.is_empty() || !source.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return None;
    }

    let mut attributes = Vec::new();
    let mut rest = source[end..].trim_start();

    while !rest.is_empty() && rest != "/" {
        let end = rest
            .find(|c: char| c.is_whitespace() || c == '=')
            .unwrap_or(rest.len());
        let key = rest[..end].to_ascii_lowercase();

        rest = rest[end..].trim_start();

        let value = match rest.strip_prefix('=') {
            Some(after) => {
                let after = after.trim_start();
                let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''));
                let (value, tail) = match quote {
                    Some(quote) => after[1..].split_once(quote).unwrap_or((&after[1..], "")),
                    None => after.split_once(char::is_whitespace).unwrap_or((after, "")),
                };

                rest = tail.trim_start();
                decode(value).into_iter().map(|(c, _)| c).collect()
            }
            None => String::new(),
        };

        if key.is_empty() {
            // Something that is not an attribute: skip a character, so that reading goes on.
            rest = rest.get(1..).unwrap_or("").trim_start();
        } else {
            attributes.push((key, value));
        }
    }

    Some(Element {
        name,
        closing,
        attributes,
    })
}

/// Reads a color written as `#rgb` or `#rrggbb`.
///
/// # Arguments
///
/// * `text` - The color.
///
/// # Returns
///
/// The color, or `None` for any other way of writing one.
fn color(text: &str) -> Option<Color> {
    let hex = text.strip_prefix('#')?;
    let digit = |at: usize| u8::from_str_radix(hex.get(at..=at)?, 16).ok();

    match hex.len() {
        3 => Some(Color::RGB(digit(0)? * 17, digit(1)? * 17, digit(2)? * 17)),
        6 => Some(Color::RGB(
            digit(0)? * 16 + digit(1)?,
            digit(2)? * 16 + digit(3)?,
            digit(4)? * 16 + digit(5)?,
        )),
        _ => None,
    }
}

/// Reads the alignment a tag asks for, with `text-align` in its style or an `align` attribute.
///
/// # Arguments
///
/// * `element` - The tag.
///
/// # Returns
///
/// The alignment: the left unless it says the center or the right.
fn alignment(element: &Element) -> TextJustify {
    match element
        .property("text-align")
        .or_else(|| element.attribute("align"))
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("center") => TextJustify::Center,
        Some("right" | "end") => TextJustify::Trailing,
        _ => TextJustify::Leading,
    }
}

/// Gathers tags and text into paragraphs.
#[derive(Debug, Default)]
struct Reader {
    /// The finished paragraphs.
    paragraphs: Vec<Paragraph>,
    /// The open paragraph.
    current: Option<Paragraph>,
    /// The open inline tags, innermost last, each with the style of the text inside it.
    styles: Vec<(String, CharStyle)>,
    /// The open lists, innermost last: `true` for a numbered list.
    lists: Vec<bool>,
    /// Whether a `<pre>` is open: its white space is kept.
    pre: bool,
    /// How many tags whose text is dropped are open.
    skipped: u32,
    /// Whether the paragraph's last character is a space that stands for white space: more
    /// white space adds nothing, and the space is dropped if the paragraph or the line ends.
    space: bool,
}

impl Reader {
    /// Returns the style of the text read now.
    ///
    /// # Returns
    ///
    /// The style of the innermost open inline tag, or the body style.
    fn style(&self) -> CharStyle {
        self.styles
            .last()
            .map(|(_, style)| style.clone())
            .unwrap_or_default()
    }

    /// Drops the space that stands for white space, if it is the paragraph's last character.
    fn trim_space(&mut self) {
        let last = self.current.as_mut().and_then(|p| p.runs.last_mut());

        if let (true, Some(run)) = (std::mem::take(&mut self.space), last)
            && run.text.ends_with(' ')
        {
            run.text.pop();
        }
    }

    /// Finishes the open paragraph.
    fn flush(&mut self) {
        self.trim_space();

        if let Some(paragraph) = self.current.take() {
            self.paragraphs.push(paragraph);
        }
    }

    /// Starts a paragraph, finishing the one that is open.
    ///
    /// # Arguments
    ///
    /// * `kind` - What the paragraph is.
    /// * `element` - The tag that starts it, for its alignment.
    fn open(&mut self, kind: ParagraphKind, element: &Element) {
        let depth = u8::try_from(self.lists.len().saturating_sub(1)).unwrap_or(u8::MAX);

        self.flush();
        self.current = Some(
            Paragraph::new(kind)
                .nested(depth)
                .aligned(alignment(element)),
        );
    }

    /// Adds a run to the open paragraph, starting a body paragraph if none is open.
    ///
    /// # Arguments
    ///
    /// * `run` - The run.
    fn push(&mut self, run: Run) {
        self.current
            .get_or_insert_with(Paragraph::default)
            .runs
            .push(run);
    }

    /// Adds text: white space is collapsed to one space and dropped at the ends of a paragraph,
    /// except in a `<pre>` and where it was written as a character reference.
    ///
    /// # Arguments
    ///
    /// * `text` - The text between two tags.
    fn text(&mut self, text: &str) {
        if self.skipped > 0 {
            return;
        }

        let style = self.style();
        let mut out = String::new();

        for (c, literal) in decode(text) {
            if c.is_whitespace() && c != '\u{a0}' && !literal && !self.pre {
                let started =
                    !out.is_empty() || self.current.as_ref().is_some_and(|p| !p.is_empty());

                if started && !self.space {
                    out.push(' ');
                    self.space = true;
                }

                continue;
            }

            self.space = false;
            out.push(c);
        }

        if !out.is_empty() {
            self.push(Run::styled(out, style));
        }
    }

    /// Opens an inline tag: the text inside it takes its style.
    ///
    /// # Arguments
    ///
    /// * `element` - The tag.
    fn inline(&mut self, element: &Element) {
        let mut style = self.style();

        match element.name.as_str() {
            "b" | "strong" => style.bold = true,
            "i" | "em" => style.italic = true,
            "u" => style.underline = true,
            "code" | "tt" => style.code = true,
            "a" => style.link = element.attribute("href").map(str::to_string),
            _ => {
                if let Some(family) = element.property("font-family") {
                    let first = family.split(',').next().unwrap_or(family);

                    style.family = Some(first.trim().trim_matches(['"', '\'']).to_string());
                }

                if let Some(size) = element.property("font-size") {
                    let number = size.trim_end_matches(|c: char| c.is_ascii_alphabetic());
                    let known = size.ends_with("pt") || size.ends_with("px");

                    if let (true, Ok(points)) = (known, number.trim().parse::<f32>()) {
                        style.size = Some(points.round().clamp(1.0, 500.0) as u16);
                    }
                }

                if let Some(ink) = element.property("color").and_then(color) {
                    style.color = Some(ink);
                }
            }
        }

        self.styles.push((element.name.clone(), style));
    }

    /// Handles one tag.
    ///
    /// # Arguments
    ///
    /// * `element` - The tag.
    fn element(&mut self, element: &Element) {
        let name = element.name.as_str();

        if matches!(name, "script" | "style" | "head" | "title") {
            self.skipped = if element.closing {
                self.skipped.saturating_sub(1)
            } else {
                self.skipped + 1
            };

            return;
        }

        if self.skipped > 0 {
            return;
        }

        match (name, element.closing) {
            ("p" | "div" | "blockquote", false) => self.open(ParagraphKind::Body, element),
            ("h1" | "h2" | "h3" | "h4" | "h5" | "h6", false) => {
                let level = name[1..].parse().unwrap_or(1);

                self.open(ParagraphKind::Heading(level), element);
            }
            ("li", false) => {
                let kind = if self.lists.last() == Some(&true) {
                    ParagraphKind::Numbered
                } else {
                    ParagraphKind::Bullet
                };

                self.open(kind, element);
            }
            ("pre", false) => {
                self.open(ParagraphKind::Code, element);
                self.pre = true;
            }
            ("pre", true) => {
                self.pre = false;
                self.flush();
            }
            ("ul" | "ol", false) => {
                self.flush();
                self.lists.push(name == "ol");
            }
            ("ul" | "ol", true) => {
                self.flush();
                self.lists.pop();
            }
            ("p" | "div" | "blockquote" | "li" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6", true) => {
                self.flush();
            }
            ("hr", false) => {
                self.flush();
                self.paragraphs.push(Paragraph::new(ParagraphKind::Rule));
            }
            ("br", false) => {
                self.trim_space();
                self.push(Run::styled("\n", self.style()));
                // White space after a line break adds nothing.
                self.space = true;
            }
            ("img", false) => {
                let number = |name: &str| element.attribute(name)?.trim().parse::<u32>().ok();
                let mut run = Run::image(Image {
                    path: element.attribute("src").unwrap_or_default().to_string(),
                    alt: element.attribute("alt").unwrap_or_default().to_string(),
                    size: number("width")
                        .zip(number("height"))
                        .map(|(w, h)| size(w, h)),
                });

                run.style = self.style();
                self.space = false;
                self.push(run);
            }
            ("b" | "strong" | "i" | "em" | "u" | "code" | "tt" | "a" | "span" | "font", false) => {
                self.inline(element);
            }
            (_, true) => {
                if let Some(open) = self.styles.iter().rposition(|(tag, _)| tag == name) {
                    self.styles.truncate(open);
                }
            }
            _ => {}
        }
    }
}

/// Turns HTML into paragraphs.  See the [module documentation](self) for what is read.
///
/// # Arguments
///
/// * `html` - The HTML: a whole page, or only blocks.
///
/// # Returns
///
/// The paragraphs, in order; none for no text.
pub(crate) fn read(html: &str) -> Vec<Paragraph> {
    let mut reader = Reader::default();
    let mut rest = html;

    while !rest.is_empty() {
        let Some(open) = rest.find('<') else {
            reader.text(rest);
            break;
        };

        reader.text(&rest[..open]);
        rest = &rest[open..];

        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.split_once("-->").map_or("", |(_, after)| after);
            continue;
        }

        let tag = rest[1..]
            .split_once('>')
            .and_then(|(inside, after)| element(inside).map(|tag| (tag, after)));

        match tag {
            Some((tag, after)) => {
                let opened_pre = tag.name == "pre" && !tag.closing;

                reader.element(&tag);
                rest = after;

                // A browser drops a line break right after `<pre>`.
                if opened_pre {
                    rest = rest
                        .strip_prefix("\r\n")
                        .or_else(|| rest.strip_prefix('\n'))
                        .unwrap_or(rest);
                }
            }
            None if rest.starts_with("<!") || rest.starts_with("<?") => {
                rest = rest.split_once('>').map_or("", |(_, after)| after);
            }
            None => {
                // A `<` that starts no tag is text.
                reader.text("&lt;");
                rest = &rest[1..];
            }
        }
    }

    reader.flush();
    reader.paragraphs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rich_text_editor::document::Document;

    /// Asserts that paragraphs written as HTML read back the same, and returns the HTML.
    fn round_trip(paragraphs: Vec<Paragraph>) -> String {
        let document = Document::from_paragraphs(paragraphs);
        let html = write(document.paragraphs());
        let back = Document::from_paragraphs(read(&html));

        assert_eq!(back, document, "{html}");
        html
    }

    #[test]
    fn every_style_and_kind_round_trips() {
        let fancy = CharStyle {
            bold: true,
            italic: true,
            underline: true,
            family: Some("Serif".to_string()),
            size: Some(18),
            color: Some(Color::RGB(176, 0, 0)),
            ..CharStyle::default()
        };
        let link = CharStyle {
            link: Some("https://example.com/?a=1&b=2".to_string()),
            ..CharStyle::default()
        };
        let code = CharStyle {
            code: true,
            ..CharStyle::default()
        };
        let html = round_trip(vec![
            Paragraph::new(ParagraphKind::Heading(2))
                .aligned(TextJustify::Center)
                .with(Run::new("Notes")),
            Paragraph::default()
                .with(Run::new("Plain, "))
                .with(Run::styled("fancy", fancy))
                .with(Run::new(", "))
                .with(Run::styled("a link", link))
                .with(Run::new(", and "))
                .with(Run::styled("x < y", code))
                .with(Run::new(".")),
            Paragraph::default(),
            Paragraph::new(ParagraphKind::Bullet).with(Run::new("one")),
            Paragraph::new(ParagraphKind::Numbered)
                .nested(1)
                .with(Run::new("inner")),
            Paragraph::new(ParagraphKind::Bullet).with(Run::new("two")),
            Paragraph::new(ParagraphKind::Numbered).with(Run::new("other list")),
            Paragraph::new(ParagraphKind::Code).with(Run::new("a < b\n  indented")),
            Paragraph::new(ParagraphKind::Rule),
            Paragraph::default()
                .aligned(TextJustify::Trailing)
                .with(Run::image(Image {
                    path: "logo.png".to_string(),
                    alt: "The \"logo\"".to_string(),
                    size: Some(size(32, 16)),
                }))
                .with(Run::new(" line one\nline two")),
        ]);

        assert_eq!(
            html,
            "<h2 style=\"text-align: center\">Notes</h2>\n\
             <p>Plain, <span style=\"font-family: Serif; font-size: 18pt; color: #b00000\">\
             <b><i><u>fancy</u></i></b></span>, \
             <a href=\"https://example.com/?a=1&amp;b=2\">a link</a>, and \
             <code>x &lt; y</code>.</p>\n\
             <p></p>\n\
             <ul><li>one\n\
             <ol><li>inner\n\
             </li></ol></li>\n\
             <li>two\n\
             </li></ul>\n\
             <ol><li>other list\n\
             </li></ol>\n\
             <pre>a &lt; b\n  indented</pre>\n\
             <hr>\n\
             <p style=\"text-align: right\">\
             <img src=\"logo.png\" alt=\"The &quot;logo&quot;\" width=\"32\" height=\"16\"> \
             line one<br>line two</p>"
        );
    }

    #[test]
    fn spaces_a_browser_would_collapse_are_kept() {
        let html = round_trip(vec![
            Paragraph::default().with(Run::new("  two  spaces \n and a tab\t")),
            Paragraph::new(ParagraphKind::Code).with(Run::new("\nstarts with a line break")),
        ]);

        assert!(html.starts_with("<p>&#32;&#32;two &#32;spaces&#32;<br>&#32;and a tab&#9;</p>"));
    }

    #[test]
    fn a_page_from_elsewhere_reads_forgivingly() {
        let paragraphs = read(
            "<!DOCTYPE html><html><head><title>Gone</title><style>p { color: red }</style></head>\n\
             <body>\n  <!-- a comment -->\n\
             <h1 align=\"center\">Title</h1>\n\
             <p>Some <strong>bold</strong>,\n   <em>italic</em> &amp; <unknown>kept</unknown>\n\
             <span style='color:#f00; font-size: 12px; font-family: \"Open Sans\", sans-serif'>red</span> 1 < 2</p>\n\
             loose text<br/>next line\n\
             <ol><li>first<li>second</ol>\n\
             <script>alert('gone')</script>\n\
             </body></html>",
        );

        assert_eq!(paragraphs.len(), 5);
        assert_eq!(paragraphs[0].kind, ParagraphKind::Heading(1));
        assert_eq!(paragraphs[0].alignment, TextJustify::Center);
        assert_eq!(paragraphs[1].text(), "Some bold, italic & kept red 1 < 2");
        assert!(paragraphs[1].runs[1].style.bold);

        let red = &paragraphs[1]
            .runs
            .iter()
            .find(|run| run.text == "red")
            .unwrap()
            .style;

        assert_eq!(red.color, Some(Color::RGB(255, 0, 0)));
        assert_eq!(red.size, Some(12));
        assert_eq!(red.family.as_deref(), Some("Open Sans"));
        assert_eq!(paragraphs[2].text(), "loose text\nnext line");
        assert_eq!(paragraphs[3].kind, ParagraphKind::Numbered);
        assert_eq!(paragraphs[4].text(), "second");
        assert!(read("").is_empty());
    }

    #[test]
    fn character_references_decode_and_unknown_ones_stay() {
        let text = decode("&lt;&#65;&#x42;&nbsp;&bogus; &")
            .into_iter()
            .map(|(c, _)| c)
            .collect::<String>();

        assert_eq!(text, "<AB\u{a0}&bogus; &");
        assert_eq!(color("#abc"), Some(Color::RGB(170, 187, 204)));
        assert_eq!(color("red"), None);
    }
}
