// Help View Widget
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

//! # Help view
//!
//! Formatted help pages from Markdown: F1 help, guides, release notes, and About text, with a
//! table of contents, links between pages, Back and Forward, and find.
//!
//! ```text
//!   ┌───────────────────────────────────────────────────────────────┐
//!   │ [◀][▶]  Getting started                   2 of 3 [save      ] │  toolbar
//!   ├──────────────────┬──────────────────────────────────────────┬─┤
//!   │ Contents         │ Getting started                          │▲│  headings
//!   │▓Getting started▓▓│ See Keyboard shortcuts for every key.    │█│  links: underlined
//!   │   Drawing        │  1. Choose a tool.                       │ │  lists
//!   │   Saving         │ ┌─────────┬────────┐                     │ │  tables
//!   │                  │ │ Command │ Keys   │                     │ │
//!   │                  │ └─────────┴────────┘                     │ │
//!   │                  │ [picture]                                │▼│  images
//!   └──────────────────┴──────────────────────────────────────────┴─┘
//! ```
//!
//! A [`HelpView`] holds named pages of Markdown ([`HelpView::page`]), parsed with
//! `pulldown-cmark`: headings, paragraphs, bold, italic, `code` spans, bulleted and numbered
//! lists, code blocks, rules, tables, images, and links.  It is built on the
//! [rich text view](crate::rich_text_view): the same fonts, sizes, colors, and wrapping, with
//! tables, images, and pages added.
//!
//! - **Contents**: the left column lists the page's headings of levels 1 to 3.  Clicking one
//!   scrolls to it; the section in view is inverted.
//! - **Links**: a link with a scheme (`https:`, `mailto:`) is external: clicking it posts
//!   [`LinkActivated`] and, while [`HelpView::open_links`] is on, opens it in the browser.  Any
//!   other link is internal: `shortcuts` opens the page named `shortcuts` (a trailing `.md` is
//!   ignored), `#saving-your-work` scrolls to a heading of this page, and
//!   `shortcuts#files` does both.  A heading's anchor is its text in lower case, with spaces
//!   made hyphens and other punctuation dropped, as on GitHub.  Opening a page posts
//!   [`HelpPageOpened`].
//! - **Back and Forward**: the toolbar's ◀ and ▶ buttons, or Alt+Left and Alt+Right, step
//!   through the pages opened, each back where it was scrolled to.
//! - **Find**: typing in the find field marks every match on the page, ignoring case, the
//!   current one inverted, and shows `2 of 3`.  Return (or F3) goes to the next match,
//!   Shift+Return (Shift+F3) to the previous one, and Escape clears the field.  Ctrl+F (Cmd+F)
//!   puts the keyboard in the field.
//! - **Images**: `![alt](source)` draws an image file, or an image held in
//!   [`image_data`](pushrod::image_data) under the key `source`, on a line of its own, scaled
//!   down to the page's width.  An image that cannot be loaded is a framed box with its
//!   alternative text.
//! - **Scrolling**: wheel, scroll bar, Up, Down, PageUp, PageDown, Home, and End.
//!
//! `HelpView` is a [`Composite`].  Its parts:
//!
//! | Part | Widget | What it is |
//! |---|---|---|
//! | `"back"`, `"forward"` | `GlyphButton` | ◀ and ▶, dimmed when there is nowhere to go |
//! | `"find"` | `TextField` | the text to find |
//! | `"scroll"` | `ScrollBar` | the page's scroll bar |
//!
//! # Events
//!
//! | Event | When | Callback |
//! |---|---|---|
//! | [`HelpPageOpened`] | a click on an internal link, Back, or Forward opened a page | [`HelpViewCallbacks::on_help_page_open`] |
//! | [`LinkActivated`] | an external link was clicked | [`RichTextViewCallbacks::on_link_activate`](crate::rich_text_view::RichTextViewCallbacks::on_link_activate) |
//!
//! Changes made from code ([`HelpView::open`], [`HelpView::back`], ...) post nothing.
//!
//! ```mermaid
//! flowchart LR
//!     Pages["Named Markdown pages"] -->|pulldown-cmark| Blocks
//!     Blocks --> Contents["Contents: headings 1 to 3"]
//!     Blocks -->|wrapped to the width| Layout["Pieces, cells, images"]
//!     Layout --> Paint["Painted page"]
//!     Layout --> Find["Find: matches marked"]
//!     Paint -->|internal link| Open["Open page, history"]
//!     Open --> Blocks
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::help_view::{HelpView, HelpViewCallbacks};
//!
//! let mut engine: Engine<Vec<String>> = Engine::new(size(600, 360), 30);
//! let help = engine.add_widget(
//!     HelpView::new()
//!         .page("index", "# Getting started\n\nSee [the keys](shortcuts).")
//!         .page("shortcuts", "# Keyboard shortcuts\n\n| Keys | Does |\n|---|---|\n| F1 | Help |")
//!         .size(580, 342),
//! );
//!
//! engine.on_help_page_open(help, |opened, _ui, _id, page, _anchor| {
//!     opened.push(page.to_string());
//! });
//!
//! let view = engine.widgets().get_as_mut::<HelpView>(help).unwrap();
//!
//! assert_eq!(view.title(), "Getting started");
//! assert!(view.open("shortcuts"));
//! assert_eq!(view.title(), "Keyboard shortcuts");
//! assert!(view.back());
//! assert_eq!(view.current_page(), Some("index"));
//! ```

mod document;
mod layout;

use std::cell::RefCell;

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
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::link_label::LINK_COLOR;
use pushrod_widgets::scroll_bar::{DEFAULT_THICKNESS, ScrollBar};
use pushrod_widgets::text_field::TextField;

use crate::color_picker::{enable_parts, write_text};
use crate::rich_text_view::{
    BODY_SIZE, CODE_BORDER, CODE_FILL, INK, LinkActivated, PADDING, RULE_COLOR, font_of,
    line_height,
};
use document::{HelpDocument, is_external};
use layout::{Decoration, Estimate, Layout, PainterMeasure, Piece, find_matches, lay_out};

pub use document::ContentsEntry;

/// The width of the frame around the view, in pixels.
const FRAME: u32 = 1;

/// The height of the toolbar, its bottom line included, in pixels.
const TOOLBAR_HEIGHT: u32 = 32;

/// The width of the contents column, in pixels.
const CONTENTS_WIDTH: u32 = 150;

/// The side of the Back and Forward buttons, in pixels.
const BUTTON: u32 = 22;

/// The width of the find field, in pixels.
const FIND_WIDTH: u32 = 150;

/// Where the toolbar's controls start from its top and the view's sides, in pixels.
const TOOLBAR_INSET: i32 = 5;

/// Where the page's title starts, from the view's left edge.
const TITLE_X: i32 = 64;

/// The height of a contents entry, in pixels.
const CONTENTS_ROW: u32 = 20;

/// Where the first contents entry starts, below the toolbar, in pixels.
const CONTENTS_TOP: u32 = 26;

/// How far each heading level is indented in the contents, in pixels.
const CONTENTS_INDENT: u32 = 12;

/// The font size of the contents, the match count, and the column's label.
const SMALL_SIZE: u16 = 12;

/// The fill of the contents column.
const PANEL: Color = Color::RGB(236, 236, 236);

/// The color of the contents' label and the match count.
const DIM: Color = Color::RGB(150, 150, 150);

/// The fill behind every find match but the current one.
const MATCH_FILL: Color = Color::RGB(200, 200, 200);

/// How many body lines one wheel step scrolls.
const WHEEL_LINES: f32 = 3.0;

/// The size of a view made by [`HelpView::new`].
const DEFAULT_SIZE: Size = Size { w: 580, h: 342 };

/// The name of the Back button part.
const BACK: &str = "back";

/// The name of the Forward button part.
const FORWARD: &str = "forward";

/// The name of the find field part.
const FIND: &str = "find";

/// The name of the scroll bar part.
const SCROLL: &str = "scroll";

/// The events a help view emits, for the registry.
pub const HELP_VIEW_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "HelpPageOpened",
        "A click on an internal link, Back, or Forward opened a page.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("page", "String"),
            PayloadField::new("anchor", "Option<String>"),
        ],
    )
    .default_event()
    .with_callback("on_help_page_open"),
    EventInfo::new(
        "LinkActivated",
        "An external link was clicked.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("url", "String"),
        ],
    )
    .with_callback("on_link_activate"),
];

/// Payload of the custom event posted when the user opens a page: by clicking an internal link,
/// or with Back or Forward.  Receive it with [`HelpViewCallbacks::on_help_page_open`], or with
/// `Engine::on_custom::<HelpPageOpened, _>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpPageOpened {
    /// The help view.
    pub id: WidgetId,
    /// The name of the page now shown.
    pub page: String,
    /// The heading scrolled to, for a link such as `page#anchor`; `None` for Back, Forward, and
    /// links to the top of a page.
    pub anchor: Option<String>,
}

/// A named page.
#[derive(Debug, Clone)]
struct HelpPage {
    /// The name links use to open it.
    name: String,
    /// Its parsed Markdown.
    document: HelpDocument,
}

/// A place in the history: a page and how far it was scrolled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Location {
    /// The page's index.
    page: usize,
    /// The scroll offset, in pixels.
    scroll: u32,
}

/// What the view keeps in view until the user scrolls: worked out from the layout each time,
/// so it holds once the page is measured with the painter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pin {
    /// A heading, by its index among the page's headings: at the top.
    Heading(usize),
    /// A character of the page's text, such as a find match: a few lines from the top.
    Offset(usize),
}

/// Help pages from Markdown, with contents, links, history, and find.  See the
/// [module documentation](self).
#[derive(Debug)]
pub struct HelpView {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The parts: Back, Forward, the find field, and the scroll bar.
    parts: PartList,
    /// The pages, in the order added.
    pages: Vec<HelpPage>,
    /// The page shown.
    current: Option<usize>,
    /// The places Back returns to, the latest last.
    back: Vec<Location>,
    /// The places Forward returns to, the latest last.
    forward: Vec<Location>,
    /// The body font.
    font: Font,
    /// The code font.
    code_font: Font,
    /// Whether clicked external links are opened in the system browser.
    open_links: bool,
    /// How far the page is scrolled, in pixels, when nothing is pinned.
    scroll: u32,
    /// What is kept in view, if anything.
    pin: Option<Pin>,
    /// The contents entry last clicked, shown as current until the user scrolls.
    chosen_entry: Option<usize>,
    /// The text to find.
    query: String,
    /// The current match, as an index into the matches.
    current_match: usize,
    /// The link the press landed on.
    pressed_link: Option<usize>,
    /// The layout of the page shown, for the current width.
    layout: RefCell<Layout>,
    /// Whether the user typed in the find field since it was last read.
    typed: bool,
    /// Whether the user moved the scroll bar since it was last read.
    scroll_moved: bool,
    /// The part of a wheel step not yet scrolled.
    wheel: f32,
}

impl Default for HelpView {
    /// Creates an empty view; see [`HelpView::new`].
    ///
    /// # Returns
    ///
    /// The new view.
    fn default() -> Self {
        Self::new()
    }
}

impl HelpView {
    /// Creates a view with no pages, 580 by 342 pixels.  Add pages with [`HelpView::page`].
    ///
    /// # Returns
    ///
    /// The new view.
    pub fn new() -> Self {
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
            pages: Vec::new(),
            current: None,
            back: Vec::new(),
            forward: Vec::new(),
            code_font: font.clone(),
            font,
            open_links: true,
            scroll: 0,
            pin: None,
            chosen_entry: None,
            query: String::new(),
            current_match: 0,
            pressed_link: None,
            layout: RefCell::new(Layout::default()),
            typed: false,
            scroll_moved: false,
            wheel: 0.0,
        };

        view.set_behavior(Behavior::FOCUSABLE);
        view
    }

    /// Adds a page.  The first page added is shown.
    ///
    /// # Arguments
    ///
    /// * `name` - The name links use to open it, such as `index` or `shortcuts`.
    /// * `markdown` - The page's Markdown.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn page(mut self, name: &str, markdown: &str) -> Self {
        self.add_page(name, markdown);
        self
    }

    /// Adds a page, or replaces the page of the same name.  The first page added is shown;
    /// a replaced page that is shown is shown again from the top.
    ///
    /// # Arguments
    ///
    /// * `name` - The name links use to open it.
    /// * `markdown` - The page's Markdown.
    pub fn add_page(&mut self, name: &str, markdown: &str) {
        let page = HelpPage {
            name: name.to_string(),
            document: HelpDocument::parse(markdown),
        };

        match self.pages.iter().position(|p| p.name == name) {
            Some(index) => {
                self.pages[index] = page;

                if self.current == Some(index) {
                    self.show(index, None);
                }
            }
            None => {
                self.pages.push(page);

                if self.current.is_none() {
                    self.show(self.pages.len() - 1, None);
                }
            }
        }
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

    /// Sets whether clicked external links are opened in the system browser.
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

    /// Sets whether clicked external links are opened in the system browser.
    ///
    /// # Arguments
    ///
    /// * `open` - `true` to open them after [`LinkActivated`]; `false` to only post the event.
    pub fn set_open_links(&mut self, open: bool) {
        self.open_links = open;
    }

    /// Returns whether clicked external links are opened in the system browser.
    ///
    /// # Returns
    ///
    /// `true` if they are.
    pub fn get_open_links(&self) -> bool {
        self.open_links
    }

    /// Opens a page, a heading, or both, as an internal link does, so Back returns to where the
    /// view was.  Posts nothing.
    ///
    /// # Arguments
    ///
    /// * `target` - `page`, `page#anchor`, or `#anchor` (a heading of the page shown).  A
    ///   trailing `.md` on the page's name is ignored.
    ///
    /// # Returns
    ///
    /// `true` if the page exists and was opened; `false` leaves the view as it was.
    pub fn open(&mut self, target: &str) -> bool {
        let Some((page, anchor)) = self.resolve(target) else {
            return false;
        };

        if let Some(here) = self.here() {
            self.back.push(here);
        }

        self.forward.clear();
        self.show(page, anchor.as_deref());
        true
    }

    /// Goes back to the place before the last page opened.  Posts nothing.
    ///
    /// # Returns
    ///
    /// `true` if there was a place to go back to.
    pub fn back(&mut self) -> bool {
        let Some(to) = self.back.pop() else {
            return false;
        };

        if let Some(here) = self.here() {
            self.forward.push(here);
        }

        self.restore(to);
        true
    }

    /// Goes forward again, after [`HelpView::back`].  Posts nothing.
    ///
    /// # Returns
    ///
    /// `true` if there was a place to go forward to.
    pub fn forward(&mut self) -> bool {
        let Some(to) = self.forward.pop() else {
            return false;
        };

        if let Some(here) = self.here() {
            self.back.push(here);
        }

        self.restore(to);
        true
    }

    /// Returns whether [`HelpView::back`] has somewhere to go.
    ///
    /// # Returns
    ///
    /// `true` if it has.
    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    /// Returns whether [`HelpView::forward`] has somewhere to go.
    ///
    /// # Returns
    ///
    /// `true` if it has.
    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    /// Returns the name of the page shown.
    ///
    /// # Returns
    ///
    /// The name, or `None` while the view has no pages.
    pub fn current_page(&self) -> Option<&str> {
        self.page_shown().map(|page| page.name.as_str())
    }

    /// Returns the title of the page shown, as the toolbar shows it.
    ///
    /// # Returns
    ///
    /// The text of its first level-1 heading, or else its name; empty with no pages.
    pub fn title(&self) -> String {
        self.page_shown()
            .map(|page| page.document.title().unwrap_or_else(|| page.name.clone()))
            .unwrap_or_default()
    }

    /// Returns the table of contents of the page shown: its headings of levels 1 to 3.
    ///
    /// # Returns
    ///
    /// The entries, in order; empty with no pages.
    pub fn contents(&self) -> &[ContentsEntry] {
        self.page_shown()
            .map_or(&[], |page| page.document.contents.as_slice())
    }

    /// Returns the contents entry of the section in view, the one the contents show inverted.
    ///
    /// # Returns
    ///
    /// The entry's index into [`HelpView::contents`]: the one last clicked, or else the last
    /// whose heading is at or above the top of the view; `None` above the first heading.
    pub fn current_entry(&self) -> Option<usize> {
        if self.chosen_entry.is_some() {
            return self.chosen_entry;
        }

        let page = self.page_shown()?;
        let scroll = self.scroll_offset() as i32;

        self.with_layout(|layout| {
            page.document
                .contents_headings
                .iter()
                .rposition(|&heading| layout.headings.get(heading).is_some_and(|&y| y <= scroll))
        })
    }

    /// Returns the text of the page shown, without styles: what find searches.
    ///
    /// # Returns
    ///
    /// The text; blocks and table rows are separated by line breaks, table cells by tabs.
    pub fn text(&self) -> String {
        self.with_layout(|layout| layout.text.clone())
    }

    /// Sets the text to find, as typing in the find field does, and makes the first match at or
    /// below the top of the view the current one, scrolling to it if needed.
    ///
    /// # Arguments
    ///
    /// * `query` - The text; matched ignoring case.  Empty marks nothing.
    pub fn set_find(&mut self, query: &str) {
        if query == self.query {
            return;
        }

        self.query = query.to_string();

        let scroll = self.scroll_offset() as i32;
        let first = self.with_layout(|layout| {
            find_matches(&layout.text, &self.query)
                .iter()
                .position(|m| layout.top_of(m.0).is_some_and(|y| y >= scroll))
        });

        self.current_match = first.unwrap_or(0);
        self.reveal_match();
        self.changed();
    }

    /// Returns the text to find.
    ///
    /// # Returns
    ///
    /// The text; empty when nothing is being found.
    pub fn find_text(&self) -> &str {
        &self.query
    }

    /// Returns how many matches of the find text the page shown has.
    ///
    /// # Returns
    ///
    /// The count; 0 with no find text.
    pub fn match_count(&self) -> usize {
        self.matches().len()
    }

    /// Returns the current match: the one shown inverted.
    ///
    /// # Returns
    ///
    /// Its index, from 0, or `None` when there are no matches.
    pub fn current_match(&self) -> Option<usize> {
        let count = self.match_count();

        (count > 0).then(|| self.current_match.min(count - 1))
    }

    /// Makes the next match the current one, going round to the first, and scrolls to it.
    ///
    /// # Returns
    ///
    /// `true` if there is a match.
    pub fn next_match(&mut self) -> bool {
        self.step_match(true)
    }

    /// Makes the previous match the current one, going round to the last, and scrolls to it.
    ///
    /// # Returns
    ///
    /// `true` if there is a match.
    pub fn previous_match(&mut self) -> bool {
        self.step_match(false)
    }

    /// Returns how far the page is scrolled.
    ///
    /// # Returns
    ///
    /// The offset from the top, in pixels.
    pub fn scroll_offset(&self) -> u32 {
        let wanted = match self.pin {
            None => self.scroll,
            Some(pin) => self.with_layout(|layout| {
                let y = match pin {
                    Pin::Heading(index) => layout.headings.get(index).copied().unwrap_or(0),
                    Pin::Offset(offset) => layout
                        .top_of(offset)
                        .map_or(0, |y| y - 2 * line_height(BODY_SIZE) as i32),
                };

                y.max(0) as u32
            }),
        };

        wanted.min(self.max_scroll())
    }

    /// Returns the farthest the page can scroll.
    ///
    /// # Returns
    ///
    /// The offset, in pixels; 0 when the page fits.
    pub fn max_scroll(&self) -> u32 {
        self.content_height().saturating_sub(self.content_area().h)
    }

    /// Returns the height of the laid-out page, with its padding.
    ///
    /// # Returns
    ///
    /// The height, in pixels.
    pub fn content_height(&self) -> u32 {
        self.with_layout(|layout| layout.height) + 2 * PADDING
    }

    /// Scrolls the page.
    ///
    /// # Arguments
    ///
    /// * `offset` - The offset from the top, in pixels; clamped to [`HelpView::max_scroll`].
    pub fn scroll_to(&mut self, offset: u32) {
        let offset = offset.min(self.max_scroll());

        self.pin = None;
        self.chosen_entry = None;

        if offset != self.scroll {
            self.scroll = offset;
        }

        self.changed();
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
        if !self.content_area().contains(at.x, at.y) {
            return None;
        }

        let content = self.to_content(at);

        self.with_layout(|layout| {
            layout
                .link_at(content)
                .and_then(|index| layout.links.get(index).cloned())
        })
    }

    /// Returns the page shown.
    ///
    /// # Returns
    ///
    /// The page, or `None` with no pages.
    fn page_shown(&self) -> Option<&HelpPage> {
        self.current.and_then(|index| self.pages.get(index))
    }

    /// Returns where the view is now, for the history.
    ///
    /// # Returns
    ///
    /// The page and scroll offset, or `None` with no page shown.
    fn here(&self) -> Option<Location> {
        self.current.map(|page| Location {
            page,
            scroll: self.scroll_offset(),
        })
    }

    /// Works out which page and heading a link names.
    ///
    /// # Arguments
    ///
    /// * `target` - `page`, `page#anchor`, or `#anchor`.
    ///
    /// # Returns
    ///
    /// The page's index and the anchor, or `None` for an unknown page.
    fn resolve(&self, target: &str) -> Option<(usize, Option<String>)> {
        let (name, anchor) = match target.split_once('#') {
            Some((name, anchor)) => (name, Some(anchor)),
            None => (target, None),
        };
        let page = if name.is_empty() {
            self.current?
        } else {
            let bare = name.strip_suffix(".md").unwrap_or(name);

            self.pages
                .iter()
                .position(|page| page.name == name)
                .or_else(|| self.pages.iter().position(|page| page.name == bare))?
        };

        Some((page, anchor.filter(|a| !a.is_empty()).map(str::to_string)))
    }

    /// Shows a page, at a heading or at the top.
    ///
    /// # Arguments
    ///
    /// * `page` - The page's index.
    /// * `anchor` - The heading's anchor; an unknown one shows the top.
    fn show(&mut self, page: usize, anchor: Option<&str>) {
        let document = &self.pages[page].document;
        let heading = anchor.and_then(|a| document.anchors.iter().position(|h| h == a));

        self.chosen_entry =
            heading.and_then(|h| document.contents_headings.iter().position(|&c| c == h));
        self.current = Some(page);
        self.scroll = 0;
        self.pin = heading.map(Pin::Heading);
        self.current_match = 0;
        self.pressed_link = None;
        self.relayout();
    }

    /// Shows a place from the history.
    ///
    /// # Arguments
    ///
    /// * `to` - The place.
    fn restore(&mut self, to: Location) {
        self.show(to.page, None);
        self.scroll = to.scroll;
    }

    /// Returns the find matches on the page shown.
    ///
    /// # Returns
    ///
    /// Each match's first and one-past-last character offset into [`HelpView::text`].
    fn matches(&self) -> Vec<(usize, usize)> {
        if self.query.is_empty() {
            return Vec::new();
        }

        self.with_layout(|layout| find_matches(&layout.text, &self.query))
    }

    /// Steps to the next or previous match.
    ///
    /// # Arguments
    ///
    /// * `next` - `true` for the next match, `false` for the previous one.
    ///
    /// # Returns
    ///
    /// `true` if there is a match.
    fn step_match(&mut self, next: bool) -> bool {
        let count = self.match_count();

        if count == 0 {
            return false;
        }

        let current = self.current_match.min(count - 1);

        self.current_match = if next {
            (current + 1) % count
        } else {
            (current + count - 1) % count
        };
        self.reveal_match();
        self.changed();
        true
    }

    /// Scrolls to the current match if it is not in view.
    fn reveal_match(&mut self) {
        let Some(index) = self.current_match() else {
            return;
        };
        let offset = self.matches()[index].0;
        let scroll = self.scroll_offset() as i32;
        let bottom = scroll + self.content_area().h as i32 - 2 * PADDING as i32;
        let top = self.with_layout(|layout| layout.top_of(offset));

        if let Some(top) = top
            && (top < scroll || top + line_height(BODY_SIZE) as i32 > bottom)
        {
            self.pin = Some(Pin::Offset(offset));
            self.chosen_entry = None;
        }
    }

    /// Forgets the layout, so the next use lays the page out again.
    fn relayout(&mut self) {
        *self.layout.get_mut() = Layout::default();
        self.changed();
    }

    /// Notes that what is shown has changed.
    fn changed(&mut self) {
        self.set_invalidated(true);
        self.request_arrange_parts();
    }

    /// Returns the space the page is drawn in.
    ///
    /// # Returns
    ///
    /// The rectangle right of the contents, below the toolbar, and left of the scroll bar,
    /// relative to the view.
    fn content_area(&self) -> Rect {
        let frame = self.get_size();
        let left = CONTENTS_WIDTH + 1;

        Rect::new(
            left as i32,
            TOOLBAR_HEIGHT as i32,
            frame.w.saturating_sub(left + DEFAULT_THICKNESS),
            frame.h.saturating_sub(TOOLBAR_HEIGHT + FRAME),
        )
    }

    /// Returns the space the contents are drawn in.
    ///
    /// # Returns
    ///
    /// The rectangle left of the page and below the toolbar, relative to the view.
    fn contents_area(&self) -> Rect {
        Rect::new(
            FRAME as i32,
            TOOLBAR_HEIGHT as i32,
            CONTENTS_WIDTH - FRAME,
            self.get_size().h.saturating_sub(TOOLBAR_HEIGHT + FRAME),
        )
    }

    /// Returns the width the page wraps to.
    ///
    /// # Returns
    ///
    /// The width, in pixels, inside the page's padding; at least 1.
    fn wrap_width(&self) -> u32 {
        self.content_area().w.saturating_sub(2 * PADDING).max(1)
    }

    /// Converts a point relative to the view into content coordinates.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, relative to the view.
    ///
    /// # Returns
    ///
    /// The point relative to the laid-out page's top left-hand corner.
    fn to_content(&self, at: Point) -> Point {
        let area = self.content_area();

        point(
            at.x - area.x - PADDING as i32,
            at.y - area.y - PADDING as i32 + self.scroll_offset() as i32,
        )
    }

    /// Runs a function on the layout for the current width, laying the page out first (with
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
            let blocks = self
                .page_shown()
                .map_or(&[][..], |page| page.document.blocks.as_slice());
            let layout = lay_out(blocks, width, &self.font, &self.code_font, &mut Estimate);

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

    /// Returns the contents entry under a point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, relative to the view.
    ///
    /// # Returns
    ///
    /// The entry's index into [`HelpView::contents`], or `None`.
    fn entry_at(&self, at: Point) -> Option<usize> {
        let area = self.contents_area();

        if !area.contains(at.x, at.y) {
            return None;
        }

        let below = at.y - area.y - CONTENTS_TOP as i32;

        (below >= 0)
            .then(|| (below / CONTENTS_ROW as i32) as usize)
            .filter(|&index| index < self.contents().len())
    }

    /// Scrolls to a contents entry's heading and shows the entry as current.
    ///
    /// # Arguments
    ///
    /// * `entry` - The entry's index into [`HelpView::contents`].
    fn choose_entry(&mut self, entry: usize) {
        let Some(&heading) = self
            .page_shown()
            .and_then(|page| page.document.contents_headings.get(entry))
        else {
            return;
        };

        self.pin = Some(Pin::Heading(heading));
        self.chosen_entry = Some(entry);
        self.changed();
    }

    /// Follows a clicked link: opens an internal one and posts [`HelpPageOpened`]; posts
    /// [`LinkActivated`] for an external one and, if links are opened, asks for it to be opened.
    ///
    /// # Arguments
    ///
    /// * `url` - The link's destination.
    /// * `ctx` - Posts the event and requests the URL.
    fn follow(&mut self, url: String, ctx: &mut EventCtx) {
        if is_external(&url) {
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
            return;
        }

        let anchor = self.resolve(&url).and_then(|(_, anchor)| anchor);

        if self.open(&url) {
            self.post_opened(anchor, ctx);
        } else {
            log::warn!("help view: no page for the link {url:?}");
        }
    }

    /// Steps through the history as the user asked, posting [`HelpPageOpened`].
    ///
    /// # Arguments
    ///
    /// * `back` - `true` for Back, `false` for Forward.
    /// * `ctx` - Posts the event.
    fn go(&mut self, back: bool, ctx: &mut EventCtx) {
        let moved = if back { self.back() } else { self.forward() };

        if moved {
            self.post_opened(None, ctx);
        }
    }

    /// Posts [`HelpPageOpened`] for the page shown.
    ///
    /// # Arguments
    ///
    /// * `anchor` - The heading scrolled to, if any.
    /// * `ctx` - Posts the event.
    fn post_opened(&self, anchor: Option<String>, ctx: &mut EventCtx) {
        if let Some(page) = self.current_page() {
            ctx.post(
                EventTarget::ApplicationOnly,
                HelpPageOpened {
                    id: self.get_id(),
                    page: page.to_string(),
                    anchor,
                },
            );
        }
    }

    /// Handles a key, from the view or bubbled up from a part.
    ///
    /// # Arguments
    ///
    /// * `from` - The widget with the keyboard.
    /// * `key` - The key.
    /// * `modifiers` - The modifier keys held.
    /// * `ctx` - Moves the focus and posts events.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys the view used.
    fn key(
        &mut self,
        from: WidgetId,
        key: Key,
        modifiers: Modifiers,
        ctx: &mut EventCtx,
    ) -> Propagation {
        let command = modifiers.intersects(Modifiers::CTRL | Modifiers::GUI);
        let shift = modifiers.contains(Modifiers::SHIFT);
        let in_find = self.parts.get(FIND) == Some(from);

        match key {
            Key::Left if modifiers.contains(Modifiers::ALT) => self.go(true, ctx),
            Key::Right if modifiers.contains(Modifiers::ALT) => self.go(false, ctx),
            Key::Char('f') if command => {
                if let Some(find) = self.parts.get(FIND) {
                    ctx.request_focus(find);
                }
            }
            Key::F(3) => {
                self.step_match(!shift);
            }
            Key::Return | Key::KpEnter if in_find => {
                self.step_match(!shift);
            }
            Key::Escape if in_find && !self.query.is_empty() => self.set_find(""),
            _ if from != self.get_id() || modifiers.contains(Modifiers::ALT) => {
                return Propagation::Continue;
            }
            Key::Up => {
                self.scroll_by(-i64::from(line_height(BODY_SIZE)));
            }
            Key::Down => {
                self.scroll_by(i64::from(line_height(BODY_SIZE)));
            }
            Key::PageUp | Key::PageDown => {
                let page = i64::from(
                    self.content_area()
                        .h
                        .saturating_sub(line_height(BODY_SIZE))
                        .max(1),
                );

                self.scroll_by(if key == Key::PageUp { -page } else { page });
            }
            Key::Home => self.scroll_to(0),
            Key::End => self.scroll_to(self.max_scroll()),
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }

    /// Draws the toolbar: the page's title, the match count, and the line below.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `ink` - The text color.
    fn paint_toolbar(&self, p: &mut dyn Painter, ink: Color) {
        let frame = self.get_size();
        let find_x = frame.w as i32 - 7 - FIND_WIDTH as i32;
        let count = match (self.query.is_empty(), self.current_match()) {
            (true, _) => String::new(),
            (false, None) => "No matches".to_string(),
            (false, Some(index)) => format!("{} of {}", index + 1, self.match_count()),
        };
        let small = self.font.with_size(SMALL_SIZE);
        let count_style = TextStyle::new(small, DIM, TextJustify::Right);
        let count_bounds = Rect::new(find_x - 88, 0, 80, TOOLBAR_HEIGHT - 1);
        let title_style = TextStyle::new(
            self.font.with_size(BODY_SIZE).with_style(FontStyle::BOLD),
            ink,
            TextJustify::Left,
        );
        let title_w = (count_bounds.x - TITLE_X - 8).max(0) as u32;

        paint::text(
            p,
            Rect::new(TITLE_X, 0, title_w, TOOLBAR_HEIGHT - 1),
            &title_style,
            ink,
            &self.title(),
            Truncate::End,
        );
        paint::text(p, count_bounds, &count_style, DIM, &count, Truncate::None);

        let line = TOOLBAR_HEIGHT as i32 - 1;

        p.line(point(0, line), point(frame.w as i32 - 1, line), INK);
    }

    /// Draws the contents column: its label and the entries, the current one inverted.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `ink` - The text color.
    fn paint_contents(&self, p: &mut dyn Painter, ink: Color) {
        let area = self.contents_area();
        let small = self.font.with_size(SMALL_SIZE);
        let current = self.current_entry();

        p.fill_rect(area, PANEL);
        p.clip(Some(area));
        paint::text(
            p,
            Rect::new(10, area.y + 4, area.w.saturating_sub(10), 18),
            &TextStyle::new(small.clone(), DIM, TextJustify::Left),
            DIM,
            "Contents",
            Truncate::End,
        );

        for (index, entry) in self.contents().iter().enumerate() {
            let y = area.y + (CONTENTS_TOP + index as u32 * CONTENTS_ROW) as i32;
            let row = Rect::new(area.x, y, area.w, CONTENTS_ROW);
            let color = if current == Some(index) {
                p.fill_rect(row, ink);
                Color::WHITE
            } else {
                ink
            };
            let indent = 10 + CONTENTS_INDENT * u32::from(entry.level.saturating_sub(1));

            paint::text(
                p,
                Rect::new(
                    area.x + indent as i32 - 1,
                    y,
                    area.w.saturating_sub(indent + 4),
                    CONTENTS_ROW,
                ),
                &TextStyle::new(small.clone(), color, TextJustify::Left),
                color,
                &entry.title,
                Truncate::End,
            );
        }

        p.clip(None);

        let x = CONTENTS_WIDTH as i32;

        p.line(point(x, area.y), point(x, area.y + area.h as i32 - 1), INK);
    }

    /// Draws the boxes, rules, cells, images, and list markers of the page.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `layout` - The layout.
    /// * `origin` - Where the content's top left-hand corner is, relative to the view.
    /// * `ink` - The text color.
    fn paint_decorations(&self, p: &mut dyn Painter, layout: &Layout, origin: Point, ink: Color) {
        let marker = TextStyle::new(self.font.clone(), ink, TextJustify::Right);
        let moved = |r: &Rect| Rect::new(origin.x + r.x, origin.y + r.y, r.w, r.h);

        for decoration in &layout.decorations {
            match decoration {
                Decoration::CodeBox(bounds) => {
                    let bounds = moved(bounds);

                    p.fill_rect(bounds, CODE_FILL);
                    paint::border_rect(p, bounds, CODE_BORDER, 1);
                }
                Decoration::Cell { bounds, header } => {
                    let bounds = moved(bounds);

                    if *header {
                        p.fill_rect(bounds, CODE_FILL);
                    }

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
                    paint::text(p, moved(bounds), &marker, ink, text, Truncate::None);
                }
                Decoration::Image {
                    source,
                    alt,
                    bounds,
                    found,
                } => {
                    let bounds = moved(bounds);

                    if !*found || p.image(source, bounds).is_err() {
                        paint::border_rect(p, bounds, CODE_BORDER, 1);
                        paint::text(
                            p,
                            bounds,
                            &TextStyle::new(self.font.clone(), DIM, TextJustify::Center),
                            DIM,
                            alt,
                            Truncate::End,
                        );
                    }
                }
            }
        }
    }

    /// Draws one piece of text, with the find matches on it marked.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `piece` - The piece.
    /// * `origin` - Where the content's top left-hand corner is, relative to the view.
    /// * `ink` - The text color.
    /// * `matches` - Every match, in order, and the index of the current one.
    fn paint_piece(
        &self,
        p: &mut dyn Painter,
        piece: &Piece,
        origin: Point,
        ink: Color,
        matches: (&[(usize, usize)], Option<usize>),
    ) {
        let lh = line_height(piece.style.size);
        let x = origin.x + piece.x;
        let y = origin.y + piece.y + piece.h as i32 - lh as i32;
        let font = font_of(&self.font, &self.code_font, piece.style);
        let color = if piece.link.is_some() {
            LINK_COLOR
        } else {
            ink
        };
        let style = TextStyle::new(font, color, TextJustify::Left);

        if piece.style.shaded {
            p.fill_rect(Rect::new(x, y, piece.w, lh), CODE_FILL);
        }

        paint::text(
            p,
            Rect::new(x, y, piece.w + 1, lh),
            &style,
            color,
            &piece.text,
            Truncate::None,
        );

        if piece.link.is_some() {
            let under = y + lh as i32 - 3;

            p.line(
                point(x, under),
                point(x + piece.w as i32 - 1, under),
                LINK_COLOR,
            );
        }

        let (all, current) = matches;
        let first = all.partition_point(|m| m.1 <= piece.start);

        for (index, &(start, end)) in all.iter().enumerate().skip(first) {
            if start >= piece.end() {
                break;
            }

            let from = start.max(piece.start);
            let to = end.min(piece.end());
            let (fill, text) = if current == Some(index) {
                (ink, Color::WHITE)
            } else {
                (MATCH_FILL, color)
            };
            let left = piece.advances[from - piece.start];
            let right = piece.advances[to - piece.start];
            let part: String = piece
                .text
                .chars()
                .skip(from - piece.start)
                .take(to - from)
                .collect();
            let band = Rect::new(x + left as i32, origin.y + piece.y, right - left, piece.h);

            p.fill_rect(band, fill);
            paint::text(
                p,
                Rect::new(band.x, y, band.w + 1, lh),
                &style,
                text,
                &part,
                Truncate::None,
            );
        }
    }
}

impl Widget for HelpView {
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
    /// A group named after the page's title, whose value is the page's text.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group)
            .with_literal_name(&format!("Help: {}", self.title()))
            .with_value(self.text())
    }

    /// Shows a pointing hand over links and contents entries.
    ///
    /// # Arguments
    ///
    /// * `at` - The pointer position, relative to the view.
    ///
    /// # Returns
    ///
    /// The shape, or `None` elsewhere.
    fn pointer_shape(&self, at: Point) -> Option<PointerShape> {
        (self.link_at(at).is_some() || self.entry_at(at).is_some()).then_some(PointerShape::Link)
    }

    /// Draws the view flat: white, with a one-pixel frame; the toolbar with the title and match
    /// count; the contents on a gray column with the current entry inverted; and the page, with
    /// code and table headers on a shaded fill, links underlined in the link color, find matches
    /// on gray, and the current match inverted.  The page is measured with the painter and laid
    /// out again only when it, the fonts, or the width changed.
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
            let blocks = self
                .page_shown()
                .map_or(&[][..], |page| page.document.blocks.as_slice());
            let mut layout = lay_out(
                blocks,
                width,
                &self.font,
                &self.code_font,
                &mut PainterMeasure(p),
            );

            layout.measured = true;
            *self.layout.borrow_mut() = layout;
        }

        paint::fill(p, appearance.background.unwrap_or(Color::WHITE));
        self.paint_toolbar(p, ink);
        self.paint_contents(p, ink);

        let area = self.content_area();
        let scroll = self.scroll_offset() as i32;
        let origin = point(area.x + PADDING as i32, area.y + PADDING as i32 - scroll);
        let matches = self.matches();
        let current = self.current_match();
        let layout = self.layout.borrow();
        let top = scroll - PADDING as i32;
        let bottom = top + area.h as i32;

        p.clip(Some(area));
        self.paint_decorations(p, &layout, origin, ink);

        for piece in layout
            .pieces
            .iter()
            .filter(|piece| piece.y + piece.h as i32 >= top && piece.y < bottom)
        {
            self.paint_piece(p, piece, origin, ink, (&matches, current));
        }

        p.clip(None);
        paint::border(p, self.get_size(), INK, FRAME as u8);
    }

    /// Handles clicks on links and contents entries, the wheel, and the keys.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Posts events, opens URLs, moves the focus, and gives the view's position.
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
                let at = local(position);

                if let Some(entry) = self.entry_at(at) {
                    self.choose_entry(entry);
                } else if self.content_area().contains(at.x, at.y) {
                    let content = self.to_content(at);

                    self.pressed_link = self.with_layout(|layout| layout.link_at(content));
                }

                Propagation::Stop
            }
            Event::PointerReleased {
                id,
                button: MouseButton::Left,
                position,
                ..
            } if *id == self.get_id() => {
                let Some(pressed) = self.pressed_link.take() else {
                    return Propagation::Continue;
                };

                if !self
                    .content_area()
                    .contains(local(position).x, local(position).y)
                {
                    return Propagation::Stop;
                }

                let content = self.to_content(local(position));
                let url = self.with_layout(|layout| {
                    (layout.link_at(content) == Some(pressed))
                        .then(|| layout.links.get(pressed).cloned())
                        .flatten()
                });

                if let Some(url) = url {
                    self.follow(url, ctx);
                }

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
            Event::KeyPressed {
                id, key, modifiers, ..
            } => self.key(*id, *key, *modifiers, ctx),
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

impl Composite for HelpView {
    /// Creates Back, Forward, the find field, and the scroll bar, in the order Tab visits them.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        parts.add(BACK, GlyphButton::new('◀'));
        parts.add(FORWARD, GlyphButton::new('▶'));
        parts.add(FIND, TextField::new().placeholder("Find"));
        parts.add(SCROLL, ScrollBar::vertical());
    }

    /// Returns the parts.
    ///
    /// # Returns
    ///
    /// The part list.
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

    /// Places Back and Forward at the toolbar's left, the find field at its right, and the
    /// scroll bar along the right edge below the toolbar, as in the mockup.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let frame = self.get_size();
        let places = [
            (BACK, Rect::new(6, TOOLBAR_INSET, BUTTON, BUTTON)),
            (FORWARD, Rect::new(32, TOOLBAR_INSET, BUTTON, BUTTON)),
            (
                FIND,
                Rect::new(
                    frame.w as i32 - 7 - FIND_WIDTH as i32,
                    TOOLBAR_INSET,
                    FIND_WIDTH,
                    BUTTON,
                ),
            ),
            (
                SCROLL,
                Rect::new(
                    frame.w.saturating_sub(DEFAULT_THICKNESS) as i32,
                    TOOLBAR_HEIGHT as i32 - 1,
                    DEFAULT_THICKNESS,
                    frame.h.saturating_sub(TOOLBAR_HEIGHT - 1),
                ),
            ),
        ];

        places
            .into_iter()
            .filter_map(|(name, rect)| self.parts.get(name).map(|id| (id, rect)))
            .collect()
    }

    /// Follows Back, Forward, typing in the find field, and the scroll bar.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `ctx` - Posts [`HelpPageOpened`].
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        match (self.parts.name_of(part), event) {
            (Some(BACK), Event::Clicked { .. }) => self.go(true, ctx),
            (Some(FORWARD), Event::Clicked { .. }) => self.go(false, ctx),
            (Some(FIND), Event::TextChanged { .. }) => self.typed = true,
            (Some(SCROLL), Event::ValueChanged { .. }) => self.scroll_moved = true,
            _ => return,
        }

        self.request_arrange_parts();
    }

    /// Reads the find field and the scroll bar if the user changed them, then shows the
    /// history in Back and Forward, the find text in the field, and the scroll position in the
    /// scroll bar.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `_ctx` - Not used.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        if std::mem::take(&mut self.typed)
            && let Some(field) = self
                .parts
                .get(FIND)
                .and_then(|id| cache.get_as::<TextField>(id))
        {
            let query = field.text();

            self.set_find(&query);
        }

        if let Some(field) = self
            .parts
            .get(FIND)
            .and_then(|id| cache.get_as_mut::<TextField>(id))
        {
            write_text(field, &self.query);
        }

        enable_parts(cache, &self.parts, [BACK], self.can_go_back());
        enable_parts(cache, &self.parts, [FORWARD], self.can_go_forward());

        let Some(id) = self.parts.get(SCROLL) else {
            return;
        };
        let max = self.max_scroll();

        if std::mem::take(&mut self.scroll_moved)
            && let Some(bar) = cache.get_as::<ScrollBar>(id)
        {
            let offset = ((bar.get_value() * f64::from(max)).round() as u32).min(max);

            if offset != self.scroll_offset() {
                self.scroll_to(offset);
            }
        }

        let scroll = self.scroll_offset();
        let total = f64::from(self.content_height().max(1));
        let visible = f64::from(self.content_area().h);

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

/// Callbacks for help view events, registered by view ID.  External links post
/// [`LinkActivated`]: receive it with
/// [`RichTextViewCallbacks::on_link_activate`](crate::rich_text_view::RichTextViewCallbacks::on_link_activate).
pub trait HelpViewCallbacks<S> {
    /// Registers a callback that runs each time the user opens a page: by clicking an internal
    /// link, or with Back or Forward.
    ///
    /// # Arguments
    ///
    /// * `id` - The view.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the view's ID, the
    ///   page's name, and the heading scrolled to, if any.
    fn on_help_page_open<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &str, Option<&str>) + 'static;
}

impl<S: 'static> HelpViewCallbacks<S> for Engine<S> {
    /// See [`HelpViewCallbacks::on_help_page_open`].
    ///
    /// # Arguments
    ///
    /// * `id` - The view.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the view's ID, the
    ///   page's name, and the heading scrolled to, if any.
    fn on_help_page_open<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &str, Option<&str>) + 'static,
    {
        self.on_custom::<HelpPageOpened, _>(move |state, ui, _source, opened| {
            if opened.id == id {
                callback(state, ui, id, &opened.page, opened.anchor.as_deref());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two pages that link to each other.
    fn view() -> HelpView {
        HelpView::new()
            .page(
                "index",
                "# Getting started\n\nSee [keys](shortcuts#files).\n\n## Saving\n\nSave often.",
            )
            .page(
                "shortcuts",
                "# Keyboard shortcuts\n\n## Files\n\nCtrl+S saves.",
            )
    }

    #[test]
    fn the_first_page_is_shown_and_links_resolve() {
        let view = view();

        assert_eq!(view.current_page(), Some("index"));
        assert_eq!(
            view.resolve("shortcuts#files"),
            Some((1, Some("files".to_string())))
        );
        assert_eq!(view.resolve("shortcuts.md"), Some((1, None)));
        assert_eq!(
            view.resolve("#saving"),
            Some((0, Some("saving".to_string())))
        );
        assert_eq!(view.resolve("missing"), None);
    }

    #[test]
    fn history_goes_back_and_forward_and_forgets_forward_on_a_new_page() {
        let mut view = view();

        assert!(!view.can_go_back());
        assert!(view.open("shortcuts"));
        assert!(view.back());
        assert_eq!(view.current_page(), Some("index"));
        assert!(view.forward());
        assert_eq!(view.current_page(), Some("shortcuts"));
        assert!(view.back());
        assert!(view.open("#saving"));
        assert!(!view.can_go_forward());
        assert!(!view.open("missing"));
        assert_eq!(view.current_page(), Some("index"));
    }

    #[test]
    fn find_counts_and_steps_round() {
        let mut view = view();

        view.set_find("sav");
        assert_eq!(view.match_count(), 2);
        assert_eq!(view.current_match(), Some(0));
        assert!(view.previous_match());
        assert_eq!(view.current_match(), Some(1));
        assert!(view.next_match());
        assert_eq!(view.current_match(), Some(0));
        view.set_find("nothing like it");
        assert_eq!(view.current_match(), None);
        assert!(!view.next_match());
    }

    #[test]
    fn a_contents_entry_shows_as_current_once_chosen() {
        let mut view = view();

        assert_eq!(view.current_entry(), Some(0));
        view.choose_entry(1);
        assert_eq!(view.current_entry(), Some(1));
        view.scroll_to(0);
        assert_eq!(view.current_entry(), Some(0));
    }
}
