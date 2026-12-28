// Rich Text Editor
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

//! # Rich text editor
//!
//! An editable area of formatted text, for notes, mail, and documents: bold, italic, underline,
//! fonts and sizes, colors, headings, lists, alignment, links, and images, with undo.  It is the
//! [rich text view](crate::rich_text_view) made editable: it draws the same way, and reads the
//! same Markdown.
//!
//! `RichTextEditor` is a [`Composite`] with one part, the `"scroll"` bar (a standard
//! `ScrollBar`).  It is the editing area only: an application puts its own buttons or menus
//! beside it, and has them call the editor's methods.
//!
//! ```text
//!   [ B ][ I ][ U ]  [ • List ][ 1. List ]  [ Link ]      the application's own buttons
//!   ┌───────────────────────────────────────────────┬─┐
//!   │ Meeting notes                                 │▲│   heading
//!   │ Bring the signed forms and the slides.        │█│   bold, underline, a link
//!   │  • Agenda|                                    │ │   list item, with the caret
//!   │  • Budget                                     │▼│
//!   └───────────────────────────────────────────────┴─┘
//! ```
//!
//! - **The document** is a [`Document`]: paragraphs ([`Paragraph`]: body text, a heading, a list
//!   item, a code block, or a rule, aligned left, center, or right) of styled runs ([`Run`],
//!   [`CharStyle`]) and images ([`Image`]).  It comes from, and goes to, Markdown
//!   ([`RichTextEditor::markdown`], [`RichTextEditor::to_markdown`]), HTML
//!   ([`RichTextEditor::html`], [`RichTextEditor::to_html`]), or the rich text view's blocks
//!   ([`Document::from_blocks`], [`Document::to_blocks`]).
//! - **Typing and editing**: typed text goes in at the caret in the style there, replacing the
//!   selection.  Return starts a paragraph (a list item in a list; an empty item ends the
//!   list), Shift+Return a line within the paragraph.  Backspace and Delete erase, by word with
//!   Ctrl; Backspace at the start of a heading or a list item makes it body text.
//! - **Formatting** applies to the selection, or with no selection to the text typed next:
//!   [`RichTextEditor::toggle_bold`], [`RichTextEditor::set_font_size`],
//!   [`RichTextEditor::set_link`], and so on; Ctrl+B, Ctrl+I, and Ctrl+U from the keyboard.
//!   Paragraph formatting ([`RichTextEditor::set_kind`], [`RichTextEditor::set_alignment`],
//!   [`RichTextEditor::indent`]) applies to every paragraph the selection touches; Tab and
//!   Shift+Tab nest a list item.
//! - **Undo**: every edit, typed or made by a method, is a step; a run of typing is one step.
//!   Ctrl+Z undoes and Ctrl+Y or Ctrl+Shift+Z redoes ([`RichTextEditor::undo`],
//!   [`RichTextEditor::redo`]).
//! - **The clipboard**: Ctrl+C and Ctrl+X put the selected text on the clipboard as plain text,
//!   and the editors of the application remember its formatting; Ctrl+V in any of them pastes
//!   it formatted.  Text copied anywhere else, and Ctrl+Shift+V, paste plain.
//! - **Moving and selecting**: the arrows, Home and End (the document's ends with Ctrl), PageUp
//!   and PageDown, by word with Ctrl, selecting with Shift; a click places the caret, a drag
//!   selects, a double-click selects a word, a triple-click a paragraph, Ctrl+A everything.
//!
//! It emits the engine's `TextChanged` when the user edits the document, and `SelectionChanged`
//! when the caret, the selection, or the format at the caret changes: the moment for a toolbar
//! to read [`RichTextEditor::format`] and [`RichTextEditor::paragraph`] again.
//!
//! ```mermaid
//! flowchart LR
//!     Markdown -->|from_markdown| Document
//!     HTML -->|from_html| Document
//!     Blocks["Rich text view blocks"] -->|from_blocks| Document
//!     Keys["Typing, keys, methods"] -->|one edit, one undo step| Document
//!     Document -->|wrapped to the width| Rows["Rows of styled pieces"]
//!     Rows --> Paint["Painted rows, selection, caret"]
//!     Document -->|to_markdown, to_html, to_blocks| Out["Markdown, HTML, blocks"]
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::rich_text_editor::RichTextEditor;
//!
//! let mut engine: Engine<u32> = Engine::new(size(420, 260), 30);
//! let notes = engine.add_widget(RichTextEditor::markdown("# Notes\n\nBring the forms.").size(400, 240));
//!
//! // Count the edits the user makes.
//! engine.on_text_change(notes, |edits, _ui| *edits += 1);
//!
//! let editor = engine.widgets().get_as_mut::<RichTextEditor>(notes).unwrap();
//!
//! // Make "forms" bold, as a toolbar's Bold button would.
//! editor.select(16, 21);
//! editor.toggle_bold();
//! assert_eq!(editor.to_markdown(), "# Notes\n\nBring the **forms**.");
//!
//! editor.undo();
//! assert_eq!(editor.to_markdown(), "# Notes\n\nBring the forms.");
//! ```

pub mod document;
mod html;
mod layout;
mod markdown;

use std::cell::{Cell, RefCell};
use std::sync::Mutex;
use std::time::Duration;

use pushrod::accessibility::{AccessInfo, Role, TextSelection};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::pointer::PointerShape;
use pushrod::registry::{EventInfo, PayloadField};
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use pushrod_widgets::link_label::LINK_COLOR;
use pushrod_widgets::scroll_bar::{DEFAULT_THICKNESS, ScrollBar};

pub use document::{CharStyle, Document, Image, Paragraph, ParagraphKind, Run};

use crate::rich_text_view::{
    BODY_SIZE, CODE_BORDER, CODE_FILL, FRAME, INK, PADDING, RULE_COLOR, WHEEL_LINES, line_height,
};
use document::{MAX_DEPTH, lines_of, plain_text};
use layout::{Content, Decoration, Estimate, Fonts, Layout, Measured, Piece, Row, lay_out};

/// How many edits can be undone; older ones are forgotten.
pub const UNDO_LIMIT: usize = 200;

/// How long the caret stays on, then off, in milliseconds.
const BLINK_MS: u64 = 500;

/// The width of the mark that shows a selected line end, in pixels.
const BREAK_MARK: u32 = 4;

/// The size of an editor made by a constructor, before the application sizes it.
const DEFAULT_SIZE: Size = Size { w: 400, h: 240 };

/// The events a rich text editor emits, for the registry.
pub const RICH_TEXT_EDITOR_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "TextChanged",
        "The user edited the document: typed, erased, pasted, formatted, undid, or redid.",
        EventKind::TextChanged,
        &[PayloadField::new("id", "WidgetId")],
    )
    .default_event()
    .with_callback("on_text_change"),
    EventInfo::new(
        "SelectionChanged",
        "The caret, the selection, or the format at the caret changed.",
        EventKind::SelectionChanged,
        &[PayloadField::new("id", "WidgetId")],
    )
    .with_callback("on_selection_change"),
];

/// The last text copied or cut from an editor of this application: the plain text that went to
/// the clipboard, and the same text with its formatting.  Pasting that plain text into an
/// editor pastes the formatted text.
static COPIED: Mutex<Option<(String, Vec<Paragraph>)>> = Mutex::new(None);

/// The document and selection before an edit, to go back to.
#[derive(Debug, Clone)]
struct Step {
    /// The document.
    document: Document,
    /// Where the selection started.
    anchor: usize,
    /// The caret.
    caret: usize,
}

/// An editable area of formatted text.  See the [module documentation](self).
#[derive(Debug)]
pub struct RichTextEditor {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The parts: only `"scroll"`.
    parts: PartList,
    /// The document.
    document: Document,
    /// The body font.
    font: Font,
    /// The code font.
    code_font: Font,
    /// Whether the user can only read, select, and copy.
    read_only: bool,
    /// Where the selection started, as an offset into the document's text; the caret when
    /// nothing is selected.
    anchor: usize,
    /// The caret: the end of the selection that moves.
    caret: usize,
    /// The style of the text typed next, when it was set with no selection.
    pending: Option<CharStyle>,
    /// The horizontal place Up and Down keep, in content coordinates.
    goal_x: Option<i32>,
    /// The edits that can be undone, oldest first.
    undo: Vec<Step>,
    /// The edits that were undone, to make again.
    redo: Vec<Step>,
    /// Where the caret was left by typing: typing on from there joins the same undo step.
    typing_at: Option<usize>,
    /// Counts the changes to the document, to tell when an event changed it.
    revision: u64,
    /// Whether the clipboard text asked for is pasted as plain text.
    paste_plain: bool,
    /// How far the content is scrolled, in pixels.
    scroll: Cell<u32>,
    /// Whether the next paint scrolls the caret into view, once the text is measured.
    reveal: Cell<bool>,
    /// Whether a paint scrolled the text, so that the scroll bar must follow.
    bar_stale: Cell<bool>,
    /// Where the caret was drawn at the last paint, relative to the editor.
    caret_rect: Cell<Option<Rect>>,
    /// The layout for the current width, if made.
    layout: RefCell<Layout>,
    /// Whether the left button is held after a press on the text.
    dragging: bool,
    /// Whether the user moved the scroll bar since it was last read.
    scroll_moved: bool,
    /// The part of a wheel step not yet scrolled.
    wheel: f32,
    /// Whether the editor has the keyboard focus.
    focused: bool,
    /// Whether the blinking caret is on.
    caret_on: bool,
    /// How long the caret has been on or off.
    blink: Duration,
}

impl Default for RichTextEditor {
    /// Creates an empty editor.
    ///
    /// # Returns
    ///
    /// The new editor.
    fn default() -> Self {
        Self::new()
    }
}

impl RichTextEditor {
    /// Creates an empty editor, 400 by 240 pixels.
    ///
    /// # Returns
    ///
    /// The new editor.
    pub fn new() -> Self {
        Self::with_document(Document::new())
    }

    /// Creates an editor of a document, 400 by 240 pixels.
    ///
    /// # Arguments
    ///
    /// * `document` - The document.
    ///
    /// # Returns
    ///
    /// The new editor, with the caret at the start.
    pub fn with_document(document: Document) -> Self {
        let mut core = WidgetCore::new(point(0, 0), DEFAULT_SIZE);

        core.set_event_mask(
            EventMask::KEYBOARD
                | EventMask::TEXT
                | EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::SCROLL
                | EventMask::FOCUS
                | EventMask::TIMER,
        );

        let font = Font::default().with_size(BODY_SIZE);
        let mut editor = Self {
            core,
            parts: PartList::new(),
            document,
            code_font: font.clone(),
            font,
            read_only: false,
            anchor: 0,
            caret: 0,
            pending: None,
            goal_x: None,
            undo: Vec::new(),
            redo: Vec::new(),
            typing_at: None,
            revision: 0,
            paste_plain: false,
            scroll: Cell::new(0),
            reveal: Cell::new(false),
            bar_stale: Cell::new(false),
            caret_rect: Cell::new(None),
            layout: RefCell::new(Layout::default()),
            dragging: false,
            scroll_moved: false,
            wheel: 0.0,
            focused: false,
            caret_on: true,
            blink: Duration::ZERO,
        };

        editor.set_behavior(Behavior::FOCUSABLE);
        editor
    }

    /// Creates an editor of Markdown, 400 by 240 pixels.
    ///
    /// # Arguments
    ///
    /// * `text` - The Markdown; see [`Document::from_markdown`] for what is read.
    ///
    /// # Returns
    ///
    /// The new editor.
    pub fn markdown(text: &str) -> Self {
        Self::with_document(Document::from_markdown(text))
    }

    /// Creates an editor of HTML, 400 by 240 pixels.
    ///
    /// # Arguments
    ///
    /// * `html` - The HTML; see [`Document::from_html`] for what is read.
    ///
    /// # Returns
    ///
    /// The new editor.
    pub fn html(html: &str) -> Self {
        Self::with_document(Document::from_html(html))
    }

    /// Sets the editor's position, relative to its parent.
    ///
    /// # Arguments
    ///
    /// * `x` - Left edge.
    /// * `y` - Top edge.
    ///
    /// # Returns
    ///
    /// The editor, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the editor's size.
    ///
    /// # Arguments
    ///
    /// * `width` - The width, in pixels.
    /// * `height` - The height, in pixels.
    ///
    /// # Returns
    ///
    /// The editor, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets the body font.  Headings use its family at their own sizes, and a run with a
    /// family or a size of its own keeps it.
    ///
    /// # Arguments
    ///
    /// * `font` - The font; its size is replaced by the paragraph's size.
    ///
    /// # Returns
    ///
    /// The editor, for chaining.
    #[must_use]
    pub fn font(mut self, font: Font) -> Self {
        self.font = font;
        self.relayout();
        self
    }

    /// Sets the font of code blocks and `code` runs: a monospaced font, if the application has
    /// registered one.  It is the body font until set.
    ///
    /// # Arguments
    ///
    /// * `font` - The font; its size is replaced by the text's size.
    ///
    /// # Returns
    ///
    /// The editor, for chaining.
    #[must_use]
    pub fn code_font(mut self, font: Font) -> Self {
        self.code_font = font;
        self.relayout();
        self
    }

    /// Sets whether the user can only read, select, and copy.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to keep the keyboard and the mouse from changing the document.
    ///
    /// # Returns
    ///
    /// The editor, for chaining.
    #[must_use]
    pub fn read_only(mut self, on: bool) -> Self {
        self.read_only = on;
        self
    }

    /// Sets whether the user can only read, select, and copy.  The editor's methods change the
    /// document either way.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to keep the keyboard and the mouse from changing the document.
    pub fn set_read_only(&mut self, on: bool) {
        self.read_only = on;
        self.set_invalidated(true);
    }

    /// Returns whether the user can only read, select, and copy.
    ///
    /// # Returns
    ///
    /// `true` if the keyboard and the mouse cannot change the document.
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// Replaces the document.  The caret goes to the start, the text scrolls to the top, and
    /// the undo steps are dropped.
    ///
    /// # Arguments
    ///
    /// * `document` - The document.
    pub fn set_document(&mut self, document: Document) {
        self.document = document;
        self.anchor = 0;
        self.caret = 0;
        self.pending = None;
        self.goal_x = None;
        self.undo.clear();
        self.redo.clear();
        self.typing_at = None;
        self.dragging = false;
        self.scroll.set(0);
        self.revision += 1;
        self.relayout();
    }

    /// Replaces the document with Markdown, as [`RichTextEditor::set_document`] does.
    ///
    /// # Arguments
    ///
    /// * `text` - The Markdown.
    pub fn set_markdown(&mut self, text: &str) {
        self.set_document(Document::from_markdown(text));
    }

    /// Replaces the document with HTML, as [`RichTextEditor::set_document`] does.
    ///
    /// # Arguments
    ///
    /// * `html` - The HTML.
    pub fn set_html(&mut self, html: &str) {
        self.set_document(Document::from_html(html));
    }

    /// Returns the document.
    ///
    /// # Returns
    ///
    /// The document, as it is now.
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// Returns the document as Markdown; see [`Document::to_markdown`] for what is written.
    ///
    /// # Returns
    ///
    /// The Markdown.
    pub fn to_markdown(&self) -> String {
        self.document.to_markdown()
    }

    /// Returns the document as HTML; see [`Document::to_html`].
    ///
    /// # Returns
    ///
    /// The HTML.
    pub fn to_html(&self) -> String {
        self.document.to_html()
    }

    /// Returns the document's text without styles: each paragraph's text, separated by line
    /// breaks.  Offsets count its characters.
    ///
    /// # Returns
    ///
    /// The text; see [`Document::text`].
    pub fn text(&self) -> String {
        self.document.text()
    }

    /// Returns where the caret is.
    ///
    /// # Returns
    ///
    /// The offset into [`RichTextEditor::text`], in characters.
    pub fn caret(&self) -> usize {
        self.caret
    }

    /// Returns the selected text's range.
    ///
    /// # Returns
    ///
    /// The first and one-past-last character offsets into [`RichTextEditor::text`], or `None`
    /// if nothing is selected.
    pub fn selection(&self) -> Option<(usize, usize)> {
        let (first, last) = self.range();

        (first < last).then_some((first, last))
    }

    /// Selects text, or places the caret.
    ///
    /// # Arguments
    ///
    /// * `anchor` - The offset the selection starts from.
    /// * `caret` - The offset it extends to, where the caret is; `anchor` to select nothing.
    ///   Both are clamped to the text.
    pub fn select(&mut self, anchor: usize, caret: usize) {
        let len = self.document.len();

        self.anchor = anchor.min(len);
        self.caret = caret.min(len);
        self.moved();
    }

    /// Selects all of the text.
    pub fn select_all(&mut self) {
        self.select(0, self.document.len());
    }

    /// Returns the selected text, without styles: what goes to the clipboard.
    ///
    /// # Returns
    ///
    /// The text, with a line break between paragraphs and each image's describing text in its
    /// place, or `None` if nothing is selected.
    pub fn selected_text(&self) -> Option<String> {
        let (first, last) = self.selection()?;

        Some(plain_text(&self.document.fragment(first, last)))
    }

    /// Inserts text at the caret, replacing the selection, in the style there.  Each line
    /// break starts a paragraph like the one the caret is in; in a code block it starts a line.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    pub fn insert_text(&mut self, text: &str) {
        let style = self.format();
        let shell = self.paragraph().shell();
        let fragment = if shell.kind == ParagraphKind::Code {
            let lines = text.replace("\r\n", "\n").replace('\r', "\n");

            vec![shell.with(Run::styled(lines, style))]
        } else {
            lines_of(text, &style, &shell)
        };

        self.put(&fragment, false);
    }

    /// Inserts an image at the caret, replacing the selection.
    ///
    /// # Arguments
    ///
    /// * `image` - The image.
    pub fn insert_image(&mut self, image: Image) {
        let shell = self.paragraph().shell();

        self.put(&[shell.with(Run::image(image))], false);
    }

    /// Erases the selected text.
    ///
    /// # Returns
    ///
    /// `true` if there was a selection to erase.
    pub fn delete_selection(&mut self) -> bool {
        let selected = self.selection().is_some();

        if selected {
            self.put(&[], false);
        }

        selected
    }

    /// Copies the selected text: remembers it with its formatting for the application's
    /// editors, and returns the plain text to put on the clipboard.  Ctrl+C does this and puts
    /// the text there; an application's own Copy command passes it to
    /// `WidgetCache::set_clipboard_text`.
    ///
    /// # Returns
    ///
    /// The plain text, or `None` if nothing is selected.
    pub fn copy(&self) -> Option<String> {
        let (first, last) = self.selection()?;
        let fragment = self.document.fragment(first, last);
        let text = plain_text(&fragment);

        if let Ok(mut copied) = COPIED.lock() {
            *copied = Some((text.clone(), fragment));
        }

        Some(text)
    }

    /// Cuts the selected text: copies it as [`RichTextEditor::copy`] does, then erases it.
    ///
    /// # Returns
    ///
    /// The plain text to put on the clipboard, or `None` if nothing is selected.
    pub fn cut(&mut self) -> Option<String> {
        let text = self.copy()?;

        self.delete_selection();
        Some(text)
    }

    /// Pastes the clipboard's text at the caret, replacing the selection.  If it is the text
    /// last copied or cut from an editor of this application, it goes in with its formatting;
    /// any other text goes in as [`RichTextEditor::insert_text`] puts it.
    ///
    /// # Arguments
    ///
    /// * `text` - The clipboard's text.
    pub fn paste(&mut self, text: &str) {
        let same = |a: &str, b: &str| a.replace("\r\n", "\n") == b.replace("\r\n", "\n");
        let formatted = COPIED.lock().ok().and_then(|copied| {
            copied
                .as_ref()
                .filter(|(plain, _)| same(plain, text))
                .map(|(_, fragment)| fragment.clone())
        });

        match formatted {
            Some(fragment) => self.put(&fragment, false),
            None => self.insert_text(text),
        }
    }

    /// Undoes the last edit and puts the selection back where it was.
    ///
    /// # Returns
    ///
    /// `false`, and nothing changes, if there is nothing to undo.
    pub fn undo(&mut self) -> bool {
        let Some(step) = self.undo.pop() else {
            return false;
        };
        let now = self.step();

        self.redo.push(now);
        self.restore(step);
        true
    }

    /// Makes again the last edit undone.
    ///
    /// # Returns
    ///
    /// `false`, and nothing changes, if there is nothing to redo.
    pub fn redo(&mut self) -> bool {
        let Some(step) = self.redo.pop() else {
            return false;
        };
        let now = self.step();

        self.undo.push(now);
        self.restore(step);
        true
    }

    /// Returns whether there is an edit to undo.
    ///
    /// # Returns
    ///
    /// `true` if [`RichTextEditor::undo`] would change the document.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Returns whether there is an undone edit to make again.
    ///
    /// # Returns
    ///
    /// `true` if [`RichTextEditor::redo`] would change the document.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Returns the character format at the caret: the style text typed now takes.  With a
    /// selection, it is the style of the first selected character.  A toolbar shows it.
    ///
    /// # Returns
    ///
    /// The style.
    pub fn format(&self) -> CharStyle {
        let (first, last) = self.range();

        match &self.pending {
            Some(style) => style.clone(),
            None if first < last => self.document.style_at(first + 1),
            None => self.document.style_at(self.caret),
        }
    }

    /// Returns the paragraph the caret is in: its kind, alignment, and depth are the
    /// paragraph format a toolbar shows.
    ///
    /// # Returns
    ///
    /// The paragraph.
    pub fn paragraph(&self) -> &Paragraph {
        let (index, _) = self.document.position(self.caret);

        &self.document.paragraphs()[index]
    }

    /// Makes the selection bold, or plain again if all of it is bold already.  With no
    /// selection, it changes the text typed next.
    pub fn toggle_bold(&mut self) {
        self.toggle(|style| style.bold, |style, on| style.bold = on);
    }

    /// Makes the selection italic, or upright again if all of it is italic already.  With no
    /// selection, it changes the text typed next.
    pub fn toggle_italic(&mut self) {
        self.toggle(|style| style.italic, |style, on| style.italic = on);
    }

    /// Underlines the selection, or removes the underline if all of it is underlined already.
    /// With no selection, it changes the text typed next.
    pub fn toggle_underline(&mut self) {
        self.toggle(|style| style.underline, |style, on| style.underline = on);
    }

    /// Makes the selection code, or ordinary text again if all of it is code already.  With no
    /// selection, it changes the text typed next.
    pub fn toggle_code(&mut self) {
        self.toggle(|style| style.code, |style, on| style.code = on);
    }

    /// Sets the font family of the selection, or with no selection of the text typed next.
    ///
    /// # Arguments
    ///
    /// * `family` - A family the application has registered, or `None` for the editor's font.
    pub fn set_font_family(&mut self, family: Option<&str>) {
        let family = family.map(str::to_string);

        self.restyle(&|style| style.family = family.clone());
    }

    /// Sets the font size of the selection, or with no selection of the text typed next.
    ///
    /// # Arguments
    ///
    /// * `size` - The size, or `None` for the paragraph's size.
    pub fn set_font_size(&mut self, size: Option<u16>) {
        self.restyle(&|style| style.size = size);
    }

    /// Sets the color of the selection, or with no selection of the text typed next.
    ///
    /// # Arguments
    ///
    /// * `color` - The color, or `None` for the editor's text color.
    pub fn set_color(&mut self, color: Option<Color>) {
        self.restyle(&|style| style.color = color);
    }

    /// Makes the selection a link, or removes its link.  With no selection, it changes the
    /// whole link the caret is in, or else the text typed next.
    ///
    /// # Arguments
    ///
    /// * `url` - The link's destination, or `None` for text that is not a link.
    pub fn set_link(&mut self, url: Option<&str>) {
        let url = url.map(str::to_string);
        let change = |style: &mut CharStyle| style.link = url.clone();

        match (self.selection(), self.link_around_caret()) {
            (None, Some((first, last))) => {
                self.record(false);
                self.document.restyle(first, last, &change);
                self.edited(false);
            }
            _ => self.restyle(&change),
        }
    }

    /// Sets what the paragraphs the selection touches are: body text, a heading, a list item,
    /// a code block, or a rule.  A paragraph with text does not become a rule.
    ///
    /// # Arguments
    ///
    /// * `kind` - The kind.
    pub fn set_kind(&mut self, kind: ParagraphKind) {
        self.reshape(&|paragraph| paragraph.kind = kind);
    }

    /// Sets the alignment of the paragraphs the selection touches.
    ///
    /// # Arguments
    ///
    /// * `alignment` - The left (`Leading`), the center, or the right (`Trailing`).
    pub fn set_alignment(&mut self, alignment: TextJustify) {
        self.reshape(&|paragraph| paragraph.alignment = alignment);
    }

    /// Nests the list items the selection touches a level deeper.  Other paragraphs stay.
    pub fn indent(&mut self) {
        self.reshape(&|paragraph| {
            if paragraph.is_item() {
                paragraph.depth = (paragraph.depth + 1).min(MAX_DEPTH);
            }
        });
    }

    /// Brings the list items the selection touches a level out; a top-level item becomes body
    /// text.  Other paragraphs stay.
    pub fn outdent(&mut self) {
        self.reshape(&|paragraph| {
            if !paragraph.is_item() {
                return;
            }

            match paragraph.depth.checked_sub(1) {
                Some(depth) => paragraph.depth = depth,
                None => paragraph.kind = ParagraphKind::Body,
            }
        });
    }

    /// Returns how far the content is scrolled.
    ///
    /// # Returns
    ///
    /// The offset from the top, in pixels.
    pub fn scroll_offset(&self) -> u32 {
        self.scroll.get().min(self.max_scroll())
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
    /// * `offset` - The offset from the top, in pixels; clamped to
    ///   [`RichTextEditor::max_scroll`].
    pub fn scroll_to(&mut self, offset: u32) {
        let offset = offset.min(self.max_scroll());

        if offset != self.scroll.get() {
            self.scroll.set(offset);
            self.changed();
        }
    }

    /// Returns the character offset closest to a point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, relative to the editor.
    ///
    /// # Returns
    ///
    /// The offset into [`RichTextEditor::text`].
    pub fn offset_at(&self, at: Point) -> usize {
        let content = self.to_content(at);

        self.with_layout(|layout| layout.offset_at(content))
    }

    /// Returns the part of the editor that holds the scroll bar.
    ///
    /// # Returns
    ///
    /// The scroll bar's ID, or `None` before the editor is added to a window.
    pub fn scroll_bar(&self) -> Option<WidgetId> {
        self.parts.get("scroll")
    }

    /// Returns the selection's two ends in order.
    ///
    /// # Returns
    ///
    /// The first offset and the one past the last; equal when nothing is selected.
    fn range(&self) -> (usize, usize) {
        (self.anchor.min(self.caret), self.anchor.max(self.caret))
    }

    /// Returns the document and selection as they are, to come back to.
    ///
    /// # Returns
    ///
    /// The step.
    fn step(&self) -> Step {
        Step {
            document: self.document.clone(),
            anchor: self.anchor,
            caret: self.caret,
        }
    }

    /// Remembers the document before an edit, so the edit can be undone.
    ///
    /// # Arguments
    ///
    /// * `typing` - Whether the edit is typed text: typing on from where typing stopped joins
    ///   the step before.
    fn record(&mut self, typing: bool) {
        let joins = typing && self.anchor == self.caret && self.typing_at == Some(self.caret);

        if !joins {
            let step = self.step();

            self.undo.push(step);

            if self.undo.len() > UNDO_LIMIT {
                self.undo.remove(0);
            }
        }

        self.redo.clear();
    }

    /// Notes that the document changed: it is laid out again and the caret is kept in view.
    ///
    /// # Arguments
    ///
    /// * `typing` - Whether the edit was typed text.
    fn edited(&mut self, typing: bool) {
        self.typing_at = typing.then_some(self.caret);
        self.revision += 1;
        self.goal_x = None;
        self.relayout();
        self.show_caret();
    }

    /// Goes to a step: an edit undone or made again.
    ///
    /// # Arguments
    ///
    /// * `step` - The document and selection to go to.
    fn restore(&mut self, step: Step) {
        self.document = step.document;
        self.anchor = step.anchor;
        self.caret = step.caret;
        self.pending = None;
        self.edited(false);
    }

    /// Replaces the selection, as one undo step, and leaves the caret after what went in.
    ///
    /// # Arguments
    ///
    /// * `fragment` - What goes in; none to erase the selection.
    /// * `typing` - Whether it is typed text.
    fn put(&mut self, fragment: &[Paragraph], typing: bool) {
        let (first, last) = self.range();
        let typing = typing && first == last;

        self.record(typing);

        let caret = self.document.replace(first, last, fragment);

        self.anchor = caret;
        self.caret = caret;
        self.pending = None;
        self.edited(typing);
    }

    /// Erases the text between two offsets, as one undo step, and leaves the caret there.
    ///
    /// # Arguments
    ///
    /// * `from` - The first character erased.
    /// * `to` - One past the last.
    fn erase(&mut self, from: usize, to: usize) {
        if from >= to {
            return;
        }

        // The step keeps the caret where it was, so that undo puts it back there.
        self.record(false);
        self.document.replace(from, to, &[]);
        self.anchor = from;
        self.caret = from;
        self.pending = None;
        self.edited(false);
    }

    /// Types text at the caret, replacing the selection, in the style there.
    ///
    /// # Arguments
    ///
    /// * `text` - The text typed; control characters are left out.
    fn type_text(&mut self, text: &str) {
        let text = text.chars().filter(|c| !c.is_control()).collect::<String>();

        if text.is_empty() {
            return;
        }

        let run = Run::styled(text, self.format());
        let shell = self.paragraph().shell();

        self.put(&[shell.with(run)], true);
    }

    /// Starts a paragraph at the caret (Return).  In a list it is the next item, and an empty
    /// item ends the list instead; after a heading it is body text; in a code block it is a
    /// line.
    fn break_paragraph(&mut self) {
        let (first, last) = self.range();
        let (index, _) = self.document.position(first);
        let paragraph = self.document.paragraphs()[index].clone();

        if paragraph.kind == ParagraphKind::Code {
            self.break_line();
            return;
        }

        if first == last && paragraph.is_item() && paragraph.is_empty() {
            self.set_kind(ParagraphKind::Body);
            return;
        }

        let (end_index, end_column) = self.document.position(last);
        let at_end = end_column == self.document.paragraphs()[end_index].len();
        let heading = matches!(paragraph.kind, ParagraphKind::Heading(_));
        let next = if heading && at_end {
            Paragraph::default().aligned(paragraph.alignment)
        } else {
            paragraph.shell()
        };
        let style = self.format();

        self.put(&[paragraph.shell(), next], false);

        // The empty paragraph has no character to take a style from: keep the one typed in.
        if at_end {
            self.pending = Some(style);
        }
    }

    /// Starts a line within the paragraph at the caret (Shift+Return).
    fn break_line(&mut self) {
        let run = Run::styled("\n", self.format());
        let shell = self.paragraph().shell();

        self.put(&[shell.with(run)], false);
    }

    /// Erases before the caret (Backspace): the selection, or a character or a word.  At the
    /// start of a heading, a list item, a code block, or a rule, it makes the paragraph body
    /// text instead.
    ///
    /// # Arguments
    ///
    /// * `word` - Whether to erase back to the start of the word.
    fn erase_back(&mut self, word: bool) {
        if self.delete_selection() {
            return;
        }

        let (_, column) = self.document.position(self.caret);

        if column == 0 && self.paragraph().kind != ParagraphKind::Body {
            self.set_kind(ParagraphKind::Body);
            return;
        }

        let from = if word {
            self.word_before(self.caret)
        } else {
            self.caret.saturating_sub(1)
        };

        self.erase(from, self.caret);
    }

    /// Erases after the caret (Delete): the selection, or a character or a word.
    ///
    /// # Arguments
    ///
    /// * `word` - Whether to erase on to the end of the word.
    fn erase_forward(&mut self, word: bool) {
        if self.delete_selection() {
            return;
        }

        let to = if word {
            self.word_after(self.caret)
        } else {
            (self.caret + 1).min(self.document.len())
        };

        self.erase(self.caret, to);
    }

    /// Changes the style of the selection as one undo step, or with no selection the style of
    /// the text typed next.
    ///
    /// # Arguments
    ///
    /// * `change` - Changes a style.
    fn restyle(&mut self, change: &dyn Fn(&mut CharStyle)) {
        let (first, last) = self.range();

        if first == last {
            let mut style = self.format();

            change(&mut style);
            self.pending = Some(style);
            self.set_invalidated(true);
            return;
        }

        self.record(false);
        self.document.restyle(first, last, change);
        self.edited(false);
    }

    /// Turns a mark on for the selection, or off if all of it has the mark.
    ///
    /// # Arguments
    ///
    /// * `get` - Reads the mark from a style.
    /// * `set` - Sets the mark in a style.
    fn toggle(&mut self, get: fn(&CharStyle) -> bool, set: fn(&mut CharStyle, bool)) {
        let (first, last) = self.range();
        let on = if first == last {
            !get(&self.format())
        } else {
            !self.document.every(first, last, &get)
        };

        self.restyle(&|style| set(style, on));
    }

    /// Changes the paragraphs the selection touches, as one undo step.
    ///
    /// # Arguments
    ///
    /// * `change` - Changes a paragraph.
    fn reshape(&mut self, change: &dyn Fn(&mut Paragraph)) {
        let (first, last) = self.range();

        self.record(false);
        self.document.reshape(first, last, change);
        self.edited(false);
    }

    /// Finds the link the caret is in.
    ///
    /// # Returns
    ///
    /// The offsets of the link's first character and one past its last, or `None` if the caret
    /// is not in a link.
    fn link_around_caret(&self) -> Option<(usize, usize)> {
        let link = self.document.style_at(self.caret).link?;
        let (index, column) = self.document.position(self.caret);
        let start = self.document.start_of(index);
        let mut at = 0;
        let mut found: Option<(usize, usize)> = None;

        for run in &self.paragraph().runs {
            let end = at + run.text.chars().count();

            if run.style.link.as_ref() == Some(&link) {
                found = match found {
                    Some((first, last)) if last == at => Some((first, end)),
                    Some(range) if range.1 >= column => Some(range),
                    _ => Some((at, end)),
                };
            }

            at = end;
        }

        found
            .filter(|(first, last)| *first <= column && column <= *last)
            .map(|(first, last)| (start + first, start + last))
    }

    /// Returns the start of the word before an offset.
    ///
    /// # Arguments
    ///
    /// * `offset` - The offset.
    ///
    /// # Returns
    ///
    /// The offset of the word's first character.
    fn word_before(&self, offset: usize) -> usize {
        let chars = self.document.text().chars().collect::<Vec<_>>();
        let mut at = offset.min(chars.len());

        while at > 0 && !is_word(chars[at - 1]) {
            at -= 1;
        }

        while at > 0 && is_word(chars[at - 1]) {
            at -= 1;
        }

        at
    }

    /// Returns the end of the word after an offset.
    ///
    /// # Arguments
    ///
    /// * `offset` - The offset.
    ///
    /// # Returns
    ///
    /// The offset just past the word's last character.
    fn word_after(&self, offset: usize) -> usize {
        let chars = self.document.text().chars().collect::<Vec<_>>();
        let mut at = offset.min(chars.len());

        while at < chars.len() && !is_word(chars[at]) {
            at += 1;
        }

        while at < chars.len() && is_word(chars[at]) {
            at += 1;
        }

        at
    }

    /// Selects the word at an offset (a double-click), or the one character there.
    ///
    /// # Arguments
    ///
    /// * `offset` - The offset.
    fn select_word(&mut self, offset: usize) {
        let chars = self.document.text().chars().collect::<Vec<_>>();
        let mut first = offset.min(chars.len());
        let mut last = first;

        while first > 0 && is_word(chars[first - 1]) {
            first -= 1;
        }

        while last < chars.len() && is_word(chars[last]) {
            last += 1;
        }

        if first == last && last < chars.len() && chars[last] != '\n' {
            last += 1;
        }

        self.select(first, last);
    }

    /// Selects the paragraph at an offset (a triple-click).
    ///
    /// # Arguments
    ///
    /// * `offset` - The offset.
    fn select_paragraph(&mut self, offset: usize) {
        let (index, _) = self.document.position(offset);
        let start = self.document.start_of(index);

        self.select(start, start + self.document.paragraphs()[index].len());
    }

    /// Notes that the caret or the selection moved without an edit.
    fn moved(&mut self) {
        self.pending = None;
        self.goal_x = None;
        self.typing_at = None;
        self.show_caret();
    }

    /// Moves the caret.
    ///
    /// # Arguments
    ///
    /// * `offset` - Where to; clamped to the text.
    /// * `extend` - Whether the selection extends to it (Shift), or is dropped.
    fn move_caret(&mut self, offset: usize, extend: bool) {
        self.caret = offset.min(self.document.len());

        if !extend {
            self.anchor = self.caret;
        }

        self.moved();
    }

    /// Moves the caret up or down by rows, keeping its horizontal place across repeated moves.
    ///
    /// # Arguments
    ///
    /// * `rows` - How many rows; negative is up.
    /// * `extend` - Whether the selection extends.
    fn move_rows(&mut self, rows: i64, extend: bool) {
        let len = self.document.len();
        let (offset, goal) = self.with_layout(|layout| {
            let goal = self.goal_x.unwrap_or_else(|| layout.caret(self.caret).x);
            let row = layout.row_of(self.caret) as i64 + rows;
            let offset = if row < 0 {
                0
            } else if row >= layout.rows.len() as i64 {
                len
            } else {
                layout.offset_on(row as usize, goal)
            };

            (offset, goal)
        });

        self.move_caret(offset, extend);
        self.goal_x = Some(goal);
    }

    /// Returns the ends of the row the caret is on.
    ///
    /// # Returns
    ///
    /// The offsets of the row's first place and its last.
    fn row_ends(&self) -> (usize, usize) {
        self.with_layout(|layout| {
            let row = layout.row_of(self.caret);

            (
                layout.rows.get(row).map_or(0, |row| row.start),
                layout.last_stop(row),
            )
        })
    }

    /// Makes the caret visible, starts its blink over, scrolls it into view, and repaints.
    fn show_caret(&mut self) {
        self.caret_on = true;
        self.blink = Duration::ZERO;
        self.reveal.set(true);

        let scroll = self.with_layout(|layout| self.scroll_showing_caret(layout));

        self.scroll.set(scroll);
        self.changed();
    }

    /// Returns how far the content must be scrolled for the caret to be in view.
    ///
    /// # Arguments
    ///
    /// * `layout` - The layout.
    ///
    /// # Returns
    ///
    /// The scroll offset: the current one if the caret is in view already.
    fn scroll_showing_caret(&self, layout: &Layout) -> u32 {
        let place = layout.caret(self.caret);
        let top = PADDING + place.y.max(0) as u32;
        let bottom = top + place.h;
        let view = self.viewport_height();
        let max = (layout.height + 2 * PADDING).saturating_sub(view);
        let scroll = self.scroll.get().min(max);

        // The caret keeps the padding's distance from the edges, so the first and last rows
        // scroll all the way to the top and the bottom.
        if top < scroll + PADDING {
            top.saturating_sub(PADDING)
        } else if bottom + PADDING > scroll + view {
            (bottom + PADDING).saturating_sub(view).min(max)
        } else {
            scroll
        }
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
    /// The rectangle inside the frame and left of the scroll bar, relative to the editor.
    fn text_area(&self) -> Rect {
        Rect::new(
            FRAME as i32,
            FRAME as i32,
            self.get_size().w.saturating_sub(FRAME + DEFAULT_THICKNESS),
            self.viewport_height(),
        )
    }

    /// Converts a point relative to the editor into content coordinates.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, relative to the editor.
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
            let fonts = Fonts {
                body: &self.font,
                code: &self.code_font,
            };
            let layout = lay_out(&self.document, width, fonts, &mut Estimate);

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
    /// `true` if the text moved.
    fn scroll_by(&mut self, pixels: i64) -> bool {
        let before = self.scroll_offset();
        let after = (i64::from(before) + pixels).clamp(0, i64::from(self.max_scroll())) as u32;

        self.scroll_to(after);
        after != before
    }

    /// Handles a left button press: places the caret, extends the selection with Shift, or
    /// selects a word or a paragraph on a second or third click.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the editor.
    /// * `shift` - Whether Shift is held.
    /// * `count` - The click count.
    fn press(&mut self, at: Point, shift: bool, count: u8) {
        if !self.text_area().contains(at.x, at.y) {
            return;
        }

        let offset = self.offset_at(at);

        match count {
            0 | 1 => {
                self.move_caret(offset, shift);
                self.dragging = true;
            }
            2 => self.select_word(offset),
            _ => self.select_paragraph(offset),
        }
    }

    /// Handles the pointer moving while the button is held: extends the selection, scrolling
    /// when the pointer is above or below the editor.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the editor.
    fn drag(&mut self, at: Point) {
        let area = self.text_area();
        let step = i64::from(line_height(BODY_SIZE));

        if at.y < area.y {
            self.scroll_by(-step);
        } else if at.y >= area.y + area.h as i32 {
            self.scroll_by(step);
        }

        let offset = self.offset_at(at);

        if offset != self.caret {
            self.move_caret(offset, true);
        }
    }

    /// Handles a key that edits: Return, Backspace, Delete, Tab in a list, and the editing
    /// shortcuts.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifier keys held.
    /// * `ctx` - Reads and writes the clipboard.
    ///
    /// # Returns
    ///
    /// `true` if the key was one of them.
    fn edit_key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> bool {
        let command = modifiers.intersects(Modifiers::CTRL | Modifiers::GUI);
        let shift = modifiers.contains(Modifiers::SHIFT);

        match key {
            Key::Char('b') if command => self.toggle_bold(),
            Key::Char('i') if command => self.toggle_italic(),
            Key::Char('u') if command => self.toggle_underline(),
            Key::Char('x') if command => {
                if let Some(text) = self.cut() {
                    ctx.set_clipboard_text(text);
                }
            }
            Key::Char('v') if command => {
                // The engine reads the clipboard only now, and answers with `PasteText`.
                self.paste_plain = shift;
                ctx.request_paste();
            }
            Key::Char('z') if command && shift => {
                self.redo();
            }
            Key::Char('z') if command => {
                self.undo();
            }
            Key::Char('y') if command => {
                self.redo();
            }
            Key::Return | Key::KpEnter if shift => self.break_line(),
            Key::Return | Key::KpEnter => self.break_paragraph(),
            Key::Backspace => self.erase_back(command),
            Key::Delete => self.erase_forward(command),
            Key::Tab if !command && self.paragraph().is_item() => {
                if shift {
                    self.outdent();
                } else {
                    self.indent();
                }
            }
            _ => return false,
        }

        true
    }

    /// Handles a key.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifier keys held.
    /// * `ctx` - Reads and writes the clipboard.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys the editor used; [`Propagation::Continue`] for Tab
    /// outside a list, Escape, and anything else.
    fn key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        if modifiers.contains(Modifiers::ALT) {
            return Propagation::Continue;
        }

        if !self.read_only && self.edit_key(key, modifiers, ctx) {
            return Propagation::Stop;
        }

        let command = modifiers.intersects(Modifiers::CTRL | Modifiers::GUI);
        let extend = modifiers.contains(Modifiers::SHIFT);
        let (first, last) = self.range();
        let selected = first < last && !extend;
        let page = i64::from((self.viewport_height() / line_height(BODY_SIZE)).max(2)) - 1;

        match key {
            Key::Char('a') if command => self.select_all(),
            Key::Char('c') if command => {
                if let Some(text) = self.copy() {
                    ctx.set_clipboard_text(text);
                }
            }
            Key::Left if command => self.move_caret(self.word_before(self.caret), extend),
            Key::Right if command => self.move_caret(self.word_after(self.caret), extend),
            Key::Left if selected => self.move_caret(first, false),
            Key::Right if selected => self.move_caret(last, false),
            Key::Left => self.move_caret(self.caret.saturating_sub(1), extend),
            Key::Right => self.move_caret(self.caret + 1, extend),
            Key::Up => self.move_rows(-1, extend),
            Key::Down => self.move_rows(1, extend),
            Key::PageUp => self.move_rows(-page, extend),
            Key::PageDown => self.move_rows(page, extend),
            Key::Home if command => self.move_caret(0, extend),
            Key::End if command => self.move_caret(self.document.len(), extend),
            Key::Home => self.move_caret(self.row_ends().0, extend),
            Key::End => self.move_caret(self.row_ends().1, extend),
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }

    /// Draws the code boxes, rules, and list markers.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `layout` - The layout.
    /// * `origin` - Where the content's top left-hand corner is, relative to the editor.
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

    /// Draws one piece, with its selected part inverted.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `piece` - The piece.
    /// * `row` - Its row.
    /// * `origin` - Where the content's top left-hand corner is, relative to the editor.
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
        let x = origin.x + piece.x;
        let y = origin.y + row.y + row.h as i32 - piece.h as i32;
        let (from, to) = selected.map_or((0, 0), |(first, last)| {
            (first.max(piece.start), last.min(piece.end()))
        });
        let text = match &piece.content {
            Content::Text(text) => text,
            Content::Image(path) => {
                let bounds = Rect::new(x, y, piece.w, piece.h);
                let drawn = if from < to {
                    p.image_inverted(path, bounds)
                } else {
                    p.image(path, bounds)
                };

                // A picture that cannot be drawn shows as an empty frame of its size.
                if drawn.is_err() {
                    p.rect(bounds, ink);
                }

                return;
            }
        };
        let color = if piece.style.link {
            LINK_COLOR
        } else {
            piece.style.color.unwrap_or(ink)
        };
        let style = TextStyle::new(piece.style.font.clone(), color, TextJustify::Left);

        if piece.style.shaded {
            p.fill_rect(Rect::new(x, y, piece.w, piece.h), CODE_FILL);
        }

        paint::text(
            p,
            Rect::new(x, y, piece.w + 1, piece.h),
            &style,
            color,
            text,
            Truncate::None,
        );

        if piece.style.link || piece.style.underline {
            let under = y + piece.h as i32 - 3;

            p.line(point(x, under), point(x + piece.w as i32 - 1, under), color);
        }

        if from >= to {
            return;
        }

        let (fill, inverted) = paint::pressed_colors(true, Color::WHITE, ink);
        let left = piece.advances[from - piece.start];
        let right = piece.advances[to - piece.start];
        let part = text
            .chars()
            .skip(from - piece.start)
            .take(to - from)
            .collect::<String>();
        let band = Rect::new(x + left as i32, origin.y + row.y, right - left, row.h);

        p.fill_rect(band, fill);
        paint::text(
            p,
            Rect::new(band.x, y, band.w + 1, piece.h),
            &style,
            inverted,
            &part,
            Truncate::None,
        );
    }
}

/// Returns whether a character is part of a word: a letter, a digit, or an underscore.
///
/// # Arguments
///
/// * `c` - The character.
///
/// # Returns
///
/// `true` if it is.
fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Widget for RichTextEditor {
    /// Returns the editor's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the editor's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Returns whether the engine asks the system for text input while the editor has the
    /// focus.
    ///
    /// # Returns
    ///
    /// `true` unless the editor is read-only.
    fn accepts_text_input(&self) -> bool {
        !self.read_only
    }

    /// Returns where the caret was drawn at the last paint, so the platform's input-method
    /// window opens beside it.
    ///
    /// # Returns
    ///
    /// The caret's rectangle, relative to the editor, or `None` when it was not drawn.
    fn text_input_rect(&self) -> Option<Rect> {
        self.caret_rect.get()
    }

    /// Describes the editor to a screen reader.
    ///
    /// # Returns
    ///
    /// A text input named "Rich text editor", whose value is the document's text, with the
    /// selection.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::TextInput)
            .with_literal_name("Rich text editor")
            .with_value(plain_text(self.document.paragraphs()))
            .with_selection(TextSelection {
                anchor: self.anchor,
                caret: self.caret,
            })
    }

    /// Shows an I-beam over the text.
    ///
    /// # Arguments
    ///
    /// * `at` - The pointer position, relative to the editor.
    ///
    /// # Returns
    ///
    /// [`PointerShape::Text`], or `None` outside the text area.
    fn pointer_shape(&self, at: Point) -> Option<PointerShape> {
        self.text_area()
            .contains(at.x, at.y)
            .then_some(PointerShape::Text)
    }

    /// Draws the rows in view flat, as the rich text view draws them: white, with a one-pixel
    /// frame, code on a shaded fill, links underlined in the link color, the selection
    /// inverted, and the caret a one-pixel line while the editor has the focus.  The text is
    /// measured with the painter and laid out again only when it, the fonts, or the width
    /// changed.  A foreground or background set with [`Widget::set_style`] overrides the
    /// editor's.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the editor.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let ink = appearance.foreground.unwrap_or(INK);
        let width = self.wrap_width();
        let fresh = {
            let layout = self.layout.borrow();

            layout.measured && layout.width == width
        };

        if !fresh {
            let fonts = Fonts {
                body: &self.font,
                code: &self.code_font,
            };
            let mut layout = lay_out(&self.document, width, fonts, &mut Measured(p));

            layout.measured = true;
            *self.layout.borrow_mut() = layout;
        }

        let layout = self.layout.borrow();

        // Now that the text is measured, the caret's row is known for certain.
        if self.reveal.take() {
            let scroll = self.scroll_showing_caret(&layout);

            if scroll != self.scroll.get() {
                self.scroll.set(scroll);
                self.bar_stale.set(true);
            }
        }

        paint::fill(p, appearance.background.unwrap_or(Color::WHITE));

        let area = self.text_area();
        let max = (layout.height + 2 * PADDING).saturating_sub(self.viewport_height());
        let scroll = self.scroll.get().min(max) as i32;
        let origin = point((FRAME + PADDING) as i32, (FRAME + PADDING) as i32 - scroll);
        let selected = self.selection();
        let top = scroll - PADDING as i32;
        let bottom = top + area.h as i32;

        p.clip(Some(area));
        self.paint_decorations(p, &layout, origin, ink);

        for (index, row) in layout
            .rows
            .iter()
            .enumerate()
            .skip_while(|(_, row)| row.y + (row.h as i32) < top)
            .take_while(|(_, row)| row.y < bottom)
        {
            for piece in &layout.pieces[row.first..row.last] {
                self.paint_piece(p, piece, row, origin, ink, selected);
            }

            // A selected line end shows as a short mark after the row's text.
            let ends_line = layout.last_stop(index) == row.end;

            if let Some((first, last)) = selected
                && ends_line
                && first <= row.end
                && row.end < last
            {
                let x = origin.x + layout.caret(row.end).x;

                p.fill_rect(Rect::new(x, origin.y + row.y, BREAK_MARK, row.h), ink);
            }
        }

        let caret = (self.focused && self.caret_on && !self.read_only).then(|| {
            let place = layout.caret(self.caret);

            Rect::new(origin.x + place.x, origin.y + place.y, 1, place.h)
        });

        if let Some(caret) = caret {
            p.fill_rect(caret, ink);
        }

        self.caret_rect.set(caret);
        p.clip(None);
        paint::border(p, self.get_size(), INK, FRAME as u8);
    }

    /// Edits the document for typed text, keys, and pasted text, places the caret and selects
    /// with the mouse, scrolls with the wheel, and blinks the caret.  Emits `TextChanged` when
    /// the event changed the document, and `SelectionChanged` when it changed the caret, the
    /// selection, or the format at the caret.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Emits the events, reads and writes the clipboard, and gives the editor's
    ///   position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events the editor used.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let before = (self.revision, self.anchor, self.caret, self.pending.clone());

        // A paint scrolled the caret into view: the scroll bar follows.
        if self.bar_stale.take() {
            self.request_arrange_parts();
        }

        let propagation = self.respond(event, ctx);
        let id = self.get_id();

        if before.0 != self.revision {
            ctx.emit(Event::TextChanged { id });
        }

        if before != (self.revision, self.anchor, self.caret, self.pending.clone()) {
            ctx.emit(Event::SelectionChanged { id });
        }

        propagation
    }

    /// Returns the editor as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the editor as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl RichTextEditor {
    /// Handles one event; [`Widget::handle_event`] then emits what it changed.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Reads and writes the clipboard, asks for ticks, and gives the editor's
    ///   position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events the editor used.
    fn respond(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let me = self.get_id();
        let origin = ctx.origin();
        let local = |position: &Point| point(position.x - origin.x, position.y - origin.y);

        match event {
            Event::TextEntered { id, text } if *id == me => {
                if !self.read_only {
                    self.type_text(text);
                }

                Propagation::Stop
            }
            Event::PasteText { id, text } if *id == me => {
                if self.read_only {
                    return Propagation::Stop;
                }

                if std::mem::take(&mut self.paste_plain) {
                    self.insert_text(text);
                } else {
                    self.paste(text);
                }

                Propagation::Stop
            }
            Event::KeyPressed {
                id, key, modifiers, ..
            } if *id == me => self.key(*key, *modifiers, ctx),
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                count,
            } if *id == me => {
                let shift = ctx.modifiers().contains(Modifiers::SHIFT);

                self.press(local(position), shift, *count);
                Propagation::Stop
            }
            Event::PointerMoved { id, position } if *id == me && self.dragging => {
                self.drag(local(position));
                Propagation::Stop
            }
            Event::PointerReleased {
                id,
                button: MouseButton::Left,
                ..
            } if *id == me && self.dragging => {
                self.dragging = false;
                Propagation::Stop
            }
            Event::Scrolled { precise, .. } => {
                self.wheel += -precise.y * WHEEL_LINES * line_height(BODY_SIZE) as f32;

                let whole = self.wheel.trunc();

                self.wheel -= whole;

                if whole != 0.0 && self.scroll_by(whole as i64) {
                    self.scroll_moved = false;
                    self.reveal.set(false);
                    Propagation::Stop
                } else {
                    Propagation::Continue
                }
            }
            Event::FocusGained { id } if *id == me => {
                self.focused = true;
                self.caret_on = true;
                self.blink = Duration::ZERO;
                self.set_invalidated(true);
                ctx.request_animation();
                Propagation::Continue
            }
            Event::FocusLost { id } if *id == me => {
                self.focused = false;
                self.dragging = false;
                self.set_invalidated(true);
                Propagation::Continue
            }
            Event::Tick { elapsed } => {
                if self.focused {
                    self.blink += *elapsed;

                    if self.blink >= Duration::from_millis(BLINK_MS) {
                        self.blink = Duration::ZERO;
                        self.caret_on = !self.caret_on;

                        if !self.read_only {
                            self.set_invalidated(true);
                        }
                    }

                    ctx.request_animation();
                }

                Propagation::Continue
            }
            _ => Propagation::Continue,
        }
    }
}

impl Composite for RichTextEditor {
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

    /// Places the scroll bar along the right edge, as tall as the editor so its border shares
    /// the frame's top, right, and bottom edges.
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
            self.reveal.set(false);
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
            self.scroll
                .set(((bar.get_value() * f64::from(max)).round() as u32).min(max));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_goes_in_at_the_caret_and_a_run_of_typing_is_one_undo_step() {
        let mut editor = RichTextEditor::new();

        editor.type_text("Hel");
        editor.type_text("lo");
        assert_eq!(editor.text(), "Hello");
        assert_eq!(editor.caret(), 5);

        // Moving the caret ends the run of typing.
        editor.select(0, 0);
        editor.type_text("> ");
        assert_eq!(editor.text(), "> Hello");

        assert!(editor.undo());
        assert_eq!(editor.text(), "Hello");
        assert!(editor.undo());
        assert_eq!(editor.text(), "");
        assert!(!editor.undo());
        assert!(editor.redo());
        assert!(editor.redo());
        assert_eq!(editor.text(), "> Hello");
        assert!(!editor.can_redo());
    }

    #[test]
    fn a_style_set_with_no_selection_applies_to_the_text_typed_next() {
        let mut editor = RichTextEditor::new();

        editor.type_text("plain ");
        editor.toggle_bold();
        assert!(editor.format().bold);
        editor.type_text("bold");
        editor.toggle_bold();
        editor.type_text(" plain");

        assert_eq!(editor.to_markdown(), "plain **bold** plain");

        // Moving the caret drops a style that was set but not typed in.
        editor.toggle_italic();
        editor.select(3, 3);
        assert!(!editor.format().italic);
    }

    #[test]
    fn return_continues_a_list_and_an_empty_item_ends_it() {
        let mut editor = RichTextEditor::markdown("# Title\n\n- one");

        editor.select(13, 13);
        editor.break_paragraph();
        editor.type_text("two");
        editor.break_paragraph();
        // The third item is empty, and Markdown leaves an empty paragraph out.
        assert_eq!(editor.paragraph().kind, ParagraphKind::Bullet);
        assert_eq!(editor.document().paragraphs().len(), 4);
        assert_eq!(editor.to_markdown(), "# Title\n\n- one\n- two");

        editor.break_paragraph();
        assert_eq!(editor.paragraph().kind, ParagraphKind::Body);

        // Return at the end of a heading starts body text.
        editor.select(5, 5);
        editor.break_paragraph();
        editor.type_text("body");
        assert_eq!(editor.to_markdown(), "# Title\n\nbody\n\n- one\n- two");
    }

    #[test]
    fn backspace_at_the_start_of_an_item_makes_it_body_text_then_joins() {
        let mut editor = RichTextEditor::markdown("one\n\n- two");

        editor.select(4, 4);
        editor.erase_back(false);
        assert_eq!(editor.paragraph().kind, ParagraphKind::Body);
        assert_eq!(editor.text(), "one\ntwo");

        editor.erase_back(false);
        assert_eq!(editor.text(), "onetwo");
        assert_eq!(editor.caret(), 3);

        editor.erase_forward(true);
        assert_eq!(editor.text(), "one");
        editor.erase_back(true);
        assert_eq!(editor.text(), "");
    }

    #[test]
    fn a_link_is_set_on_the_selection_and_changed_from_inside_it() {
        let mut editor = RichTextEditor::markdown("See the guide now");

        editor.select(8, 13);
        editor.set_link(Some("https://example.com/a"));
        assert_eq!(
            editor.to_markdown(),
            "See the [guide](https://example.com/a) now"
        );

        // With the caret inside the link, the whole link changes.
        editor.select(10, 10);
        editor.set_link(Some("https://example.com/b"));
        assert_eq!(
            editor.to_markdown(),
            "See the [guide](https://example.com/b) now"
        );

        editor.set_link(None);
        assert_eq!(editor.to_markdown(), "See the guide now");
    }

    #[test]
    fn words_and_paragraphs_are_selected_whole() {
        let mut editor = RichTextEditor::markdown("first word\n\nsecond");

        editor.select_word(7);
        assert_eq!(editor.selected_text().as_deref(), Some("word"));
        // At the end of a word, it is that word.
        editor.select_word(5);
        assert_eq!(editor.selected_text().as_deref(), Some("first"));
        editor.select_paragraph(13);
        assert_eq!(editor.selected_text().as_deref(), Some("second"));
        assert_eq!(editor.word_before(10), 6);
        assert_eq!(editor.word_after(0), 5);
    }

    #[test]
    fn the_undo_steps_have_a_limit() {
        let mut editor = RichTextEditor::new();

        for _ in 0..UNDO_LIMIT + 20 {
            editor.insert_text("x");
        }

        let mut undone = 0;

        while editor.undo() {
            undone += 1;
        }

        assert_eq!(undone, UNDO_LIMIT);
        assert_eq!(editor.text().len(), 20);
    }
}
