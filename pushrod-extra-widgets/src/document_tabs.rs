// Document Tabs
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

//! # Document tabs
//!
//! A tab bar for open documents: close buttons, a modified mark, drag to reorder, and overflow.
//!
//! `DocumentTabs` looks like the standard tab view (a strip of tabs above a bordered page), but
//! its tabs stand for documents the user opens and closes, not for fixed pages:
//!
//! ```text
//!   ┌─────────┬────────┬──────────┐
//!   │ main.rs │ lib.rs │ notes.md │                        three documents, lib.rs modified
//!   │       × │      ● │          │
//!   │         └────────┴──────────┴───────────────────┐
//!   │  page: the application's editor                 │
//!   └─────────────────────────────────────────────────┘
//! ```
//!
//! - **Close glyph:** each tab has a × at its end, shown on the active tab and on the tab under
//!   the pointer.  Clicking it posts [`CloseRequested`].
//! - **Modified mark:** a modified tab ([`DocumentTabs::set_modified`]) shows a dot instead,
//!   which turns into the × while the pointer is on it.
//! - **Middle-click** on a tab posts [`CloseRequested`] too.
//! - **Drag a tab** sideways to reorder it; [`TabMoved`] is posted when the button is released.
//! - **Context menu** (right-click, a long press, or the Menu key): Close, Close Others, and Close
//!   to the Right.  Each posts a [`CloseRequested`] for every tab it closes, highest index first,
//!   so the application can remove them one after the other without the indexes shifting.
//! - **Overflow:** when the tabs don't fit, scroll arrows (◀ ▶) and a ▼ button listing every tab
//!   appear at the right end of the strip.  The wheel over the strip scrolls it too.
//! - **Keyboard:** Ctrl+Tab and Ctrl+Shift+Tab go to the next and previous tab, wrapping around,
//!   from the bar or from anything in its page; Left, Right, Home, and End move while the bar has
//!   the focus.
//!
//! **Closing asks the application first.**  The bar never closes a tab on its own: it posts
//! [`CloseRequested`] and the application decides (its `can_close`): it calls
//! [`DocumentTabs::remove_tab`] if the document can go, or keeps it, for example to ask about
//! unsaved changes first.  Choosing a tab (clicking it, picking it from the tab list, the
//! keyboard, [`DocumentTabs::set_active`], or removing the active tab) posts [`TabActivated`].
//!
//! The bar is a [`Composite`] with two parts: the `"page"`, an empty `Panel` under the tabs where
//! the application puts its editor (`Engine::add_child_widget(page, ..)`), and the `"menu"`, a
//! standard `Menu` used for both the context menu and the tab list.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Idle
//!     Idle --> Pressed: press a tab (TabActivated)
//!     Pressed --> Dragging: move 4 pixels
//!     Dragging --> Dragging: pass a neighbor (tabs swap)
//!     Dragging --> Idle: release (TabMoved)
//!     Pressed --> Idle: release
//!     Idle --> Idle: click ×, or middle-click (CloseRequested)
//!     Idle --> Menu: right-click, or ▼
//!     Menu --> Idle: Close, Close Others, Close to the Right (CloseRequested)
//!     Menu --> Idle: a tab from the list (TabActivated)
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::document_tabs::{DocumentTabs, DocumentTabsCallbacks};
//!
//! let mut engine: Engine<()> = Engine::new(size(480, 320), 30);
//! let mut tabs = DocumentTabs::new(["main.rs", "lib.rs", "notes.md"]).size(460, 300);
//!
//! tabs.set_modified(1, true);
//!
//! let id = engine.add_widget(tabs);
//!
//! // The application's `can_close`: a modified document stays open.
//! engine.on_tab_close_request(id, |_state, ui, id, index| {
//!     if let Some(tabs) = ui.get_mut::<DocumentTabs>(id)
//!         && !tabs.is_modified(index)
//!     {
//!         tabs.remove_tab(index);
//!     }
//! });
//!
//! let tabs = engine.widgets().get_as::<DocumentTabs>(id).unwrap();
//! assert_eq!(tabs.tab_count(), 3);
//! assert_eq!(tabs.active(), Some(0));
//! ```

use std::cell::RefCell;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::registry::{EventInfo, PayloadField};
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};
use pushrod_widgets::menu::{Menu, MenuItem};
use pushrod_widgets::panel::Panel;

/// The name of the menu part, used for the context menu and the tab list.
const MENU_PART: &str = "menu";

/// The name of the page part, the panel under the tabs.
const PAGE_PART: &str = "page";

/// The height of the strip of tabs, in pixels.
const STRIP_HEIGHT: u32 = 26;

/// The space before a tab's title, in pixels.
const LEAD: u32 = 10;

/// The space between a tab's title and its glyph, in pixels.
const GAP: u32 = 8;

/// The width and height of the space for a tab's close glyph or modified mark, in pixels.
const GLYPH: u32 = 16;

/// The space after a tab's glyph, in pixels.
const TRAIL: u32 = 6;

/// The narrowest a tab is made, in pixels.
const MIN_TAB: u32 = 64;

/// The widest a tab is made, in pixels; a longer title is shortened with an ellipsis.
const MAX_TAB: u32 = 200;

/// The width and height of each overflow button (◀, ▶, ▼), in pixels.
const ARROW_SIZE: u32 = 18;

/// The space kept between the last visible tab and the overflow buttons, in pixels.
const ARROW_GAP: u32 = 2;

/// How far the pointer moves with a tab held down before the tab is dragged, in pixels.
const DRAG_DISTANCE: i32 = 4;

/// The font size of the titles.
const FONT_SIZE: u16 = 13;

/// The space between the overflow buttons and the tab list, in pixels.
const MENU_GAP: i32 = 2;

/// The fewest characters a menu row is made wide enough for.
const MENU_LABEL_CHARS: usize = 13;

/// The outlines, titles, and glyphs.
const INK: Color = Color::BLACK;

/// The tabs that are not active.
const TAB_IDLE: Color = Color::RGB(200, 200, 200);

/// The bar, the active tab, and the page.
const PAGE_COLOR: Color = Color::RGB(235, 235, 235);

/// An overflow arrow that cannot scroll any further.
const DIM: Color = Color::RGB(150, 150, 150);

/// The size of a bar made by [`DocumentTabs::new`] before the application sizes it.
const DEFAULT_SIZE: Size = Size { w: 400, h: 200 };

/// The context menu's items, in order: Close, Close Others, Close to the Right.
const CONTEXT_ITEMS: [&str; 3] = ["_Close", "Close _Others", "Close to the _Right"];

/// The events document tabs emit, for the registry.
pub(crate) const DOCUMENT_TABS_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "TabActivated",
        "A tab was chosen: clicked, picked from the tab list, reached with the keyboard, set by \
         the application, or made active by the removal of the active tab.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("index", "usize"),
        ],
    )
    .default_event()
    .with_callback("on_tab_activate"),
    EventInfo::new(
        "CloseRequested",
        "The user asked to close a tab: its close glyph, a middle-click, or the context menu.  \
         The application removes the tab if it can close.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("index", "usize"),
        ],
    )
    .with_callback("on_tab_close_request"),
    EventInfo::new(
        "TabMoved",
        "A tab was dragged to another position.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("from", "usize"),
            PayloadField::new("to", "usize"),
        ],
    )
    .with_callback("on_tab_move"),
];

/// Payload of the custom event posted when a tab becomes the active one.  Receive it with
/// [`DocumentTabsCallbacks::on_tab_activate`], or with `Engine::on_custom::<TabActivated, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabActivated {
    /// The document tabs.
    pub id: WidgetId,
    /// The active tab's position, the first being 0.
    pub index: usize,
}

/// Payload of the custom event posted when the user asks to close a tab.  The tab is still there:
/// the application removes it with [`DocumentTabs::remove_tab`] if it can close.  Receive it
/// with [`DocumentTabsCallbacks::on_tab_close_request`], or with
/// `Engine::on_custom::<CloseRequested, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloseRequested {
    /// The document tabs.
    pub id: WidgetId,
    /// The position of the tab to close, the first being 0.
    pub index: usize,
}

/// Payload of the custom event posted when the user has dragged a tab to another position.  The
/// bar has already moved it.  Receive it with [`DocumentTabsCallbacks::on_tab_move`], or with
/// `Engine::on_custom::<TabMoved, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabMoved {
    /// The document tabs.
    pub id: WidgetId,
    /// Where the tab was before the drag.
    pub from: usize,
    /// Where the tab is now.
    pub to: usize,
}

/// One open document.
#[derive(Debug, Clone)]
struct Tab {
    /// The title shown on the tab.
    title: String,
    /// Whether the document has unsaved changes.
    modified: bool,
    /// A number no other tab of this bar has, to follow a tab while the tabs move.
    key: u64,
}

/// Something in the strip that can be pointed at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spot {
    /// A tab, away from its glyph, by position.
    Tab(usize),
    /// A tab's close glyph or modified mark, by the tab's position.
    Close(usize),
    /// The ◀ button.
    Back,
    /// The ▶ button.
    Forward,
    /// The ▼ button that lists every tab.
    List,
}

/// Where everything in the strip goes: computed by [`arrange`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Strip {
    /// Each visible tab: its position, the part of it that shows, and its whole width.
    tabs: Vec<(usize, Rect, u32)>,
    /// The three overflow buttons together, when the tabs don't fit.
    arrows: Option<Rect>,
    /// The height of the strip.
    height: u32,
    /// The first visible tab.
    first: usize,
    /// The furthest the strip can scroll: the first visible tab when the last one just fits.
    last_first: usize,
}

impl Strip {
    /// Finds the visible part of a tab.
    ///
    /// # Arguments
    ///
    /// * `index` - The tab's position.
    ///
    /// # Returns
    ///
    /// The rectangle, or `None` if the tab is scrolled out of sight.
    fn rect_of(&self, index: usize) -> Option<Rect> {
        self.tabs
            .iter()
            .find(|(shown, ..)| *shown == index)
            .map(|(_, rect, _)| *rect)
    }

    /// Finds what is at a point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, relative to the bar.
    ///
    /// # Returns
    ///
    /// What is there, or `None` for empty space and the page.
    fn hit(&self, at: Point) -> Option<Spot> {
        if let Some(arrows) = self.arrows
            && arrows.contains(at.x, at.y)
        {
            let step = (ARROW_SIZE - 1) as i32;

            return Some(match (at.x - arrows.x) / step {
                0 => Spot::Back,
                1 => Spot::Forward,
                _ => Spot::List,
            });
        }

        let (index, rect, full) = self
            .tabs
            .iter()
            .find(|(_, rect, _)| rect.contains(at.x, at.y))?;
        let glyph = glyph_rect(rect.x, *full, self.height);

        if glyph.contains(at.x, at.y) && rect.contains(glyph.x + glyph.w as i32 - 1, glyph.y) {
            Some(Spot::Close(*index))
        } else {
            Some(Spot::Tab(*index))
        }
    }
}

/// Returns where a tab's glyph goes.
///
/// # Arguments
///
/// * `x` - The tab's left edge.
/// * `full` - The tab's whole width.
/// * `height` - The strip's height.
///
/// # Returns
///
/// The glyph's square, near the tab's right edge and centered vertically.
fn glyph_rect(x: i32, full: u32, height: u32) -> Rect {
    Rect::new(
        x + full as i32 - (TRAIL + GLYPH) as i32,
        (height as i32 - GLYPH as i32) / 2,
        GLYPH,
        GLYPH,
    )
}

/// Returns how wide a run of tabs is: neighbors share their one-pixel border.
///
/// # Arguments
///
/// * `widths` - The tabs' widths.
///
/// # Returns
///
/// The width in pixels, 0 for none.
fn span(widths: &[u32]) -> u32 {
    let sum = widths.iter().fold(0u32, |sum, w| sum.saturating_add(*w));

    sum.saturating_sub(widths.len().saturating_sub(1) as u32)
}

/// Returns the width the tabs have: the whole bar, or less the overflow buttons when the tabs
/// don't fit in it.
///
/// # Arguments
///
/// * `widths` - Every tab's width.
/// * `width` - The bar's width.
///
/// # Returns
///
/// The room, and whether the tabs overflow.
fn room(widths: &[u32], width: u32) -> (u32, bool) {
    if span(widths) > width {
        (width.saturating_sub(3 * ARROW_SIZE - 2 + ARROW_GAP), true)
    } else {
        (width, false)
    }
}

/// Lays the tabs out in the strip, left to right, from the first visible one.  When they don't
/// fit, the overflow buttons take the right end and the last tab that shows may be cut off.
///
/// # Arguments
///
/// * `widths` - Every tab's width.
/// * `first` - The first tab to show; kept between 0 and where the last tab just fits.
/// * `bounds` - The bar's size.
///
/// # Returns
///
/// The rectangles, relative to the bar.
fn arrange(widths: &[u32], first: usize, bounds: Size) -> Strip {
    let height = STRIP_HEIGHT.min(bounds.h);
    let (room, overflow) = room(widths, bounds.w);
    let last_first = (0..widths.len())
        .find(|&f| span(&widths[f..]) <= room)
        .unwrap_or(widths.len().saturating_sub(1));
    let first = if overflow { first.min(last_first) } else { 0 };
    let mut tabs = Vec::new();
    let mut x = 0i32;

    for (index, &full) in widths.iter().enumerate().skip(first) {
        if x >= room as i32 {
            break;
        }

        let shown = full.min(room - x as u32);

        tabs.push((index, Rect::new(x, 0, shown, height), full));
        x += full as i32 - 1;
    }

    let arrows = overflow.then(|| {
        let w = 3 * ARROW_SIZE - 2;
        let h = ARROW_SIZE.min(height);

        Rect::new(
            bounds.w.saturating_sub(w) as i32,
            ((height - h) / 2) as i32,
            w,
            h,
        )
    });

    Strip {
        tabs,
        arrows,
        height,
        first,
        last_first,
    }
}

/// Returns the first tab to show so that a tab is wholly in sight, scrolling as little as
/// possible.
///
/// # Arguments
///
/// * `widths` - Every tab's width.
/// * `first` - The first tab shown now.
/// * `index` - The tab to show.
/// * `width` - The bar's width.
///
/// # Returns
///
/// The new first tab.
fn first_showing(widths: &[u32], first: usize, index: usize, width: u32) -> usize {
    let (room, overflow) = room(widths, width);

    if !overflow || index >= widths.len() {
        return 0;
    }

    if index < first {
        return index;
    }

    let mut first = first;

    while first < index && span(&widths[first..=index]) > room {
        first += 1;
    }

    first
}

/// Which menu is open, or is to be opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuKind {
    /// The context menu of a tab, by the tab's key.
    Context(u64),
    /// The list of every tab.
    List,
}

/// A change to the menu, made the next time the parts are synced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    /// Open a menu, at a point relative to the bar (used by the context menu).
    Open(MenuKind, Point),
    /// Close the menu without choosing.
    Close,
}

/// What a mouse button held down is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Press {
    /// The left button on a tab's close glyph, by the tab's key: it closes on release.
    Close(u64),
    /// The left button on a tab, by the tab's key, which may be dragged.
    Tab {
        /// The tab's key.
        key: u64,
        /// The tab's position when it was pressed.
        from: usize,
        /// Where it was pressed, relative to the bar.
        start: Point,
        /// Whether the pointer has moved far enough to drag it.
        dragging: bool,
    },
    /// The middle button on a tab, by the tab's key: it closes on release.
    Middle(u64),
}

/// A tab bar for open documents.  See the [module documentation](self).
#[derive(Debug)]
pub struct DocumentTabs {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The parts: `"page"` and `"menu"`.
    parts: PartList,
    /// The open documents, left to right.
    tabs: Vec<Tab>,
    /// The key the next tab added gets.
    next_key: u64,
    /// The active tab's position, `None` only while there are no tabs.
    active: Option<usize>,
    /// The key of the active tab last reported; `None` until the first arrangement.
    reported: Option<Option<u64>>,
    /// The first visible tab, when the tabs overflow.
    first: usize,
    /// The title font.
    font: Font,
    /// The title widths measured by the last painting; empty until then.
    widths: RefCell<Vec<u32>>,
    /// What the pointer is over.
    hover: Option<Spot>,
    /// What a mouse button held down is doing.
    press: Option<Press>,
    /// The menu that is open.
    open: Option<MenuKind>,
    /// The change to the menu waiting to be made.
    request: Option<Request>,
}

impl DocumentTabs {
    /// Creates a bar with a tab for each title, 400 by 200 pixels, with the first tab active and
    /// no document modified.
    ///
    /// # Arguments
    ///
    /// * `titles` - The documents' titles, left to right.
    ///
    /// # Returns
    ///
    /// The new bar.
    pub fn new<I>(titles: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        let mut core = WidgetCore::new(point(0, 0), DEFAULT_SIZE);

        core.set_event_mask(
            EventMask::KEYBOARD
                | EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::HOVER
                | EventMask::SCROLL,
        );

        let mut bar = Self {
            core,
            parts: PartList::new(),
            tabs: Vec::new(),
            next_key: 0,
            active: None,
            reported: None,
            first: 0,
            font: Font::default().with_size(FONT_SIZE),
            widths: RefCell::new(Vec::new()),
            hover: None,
            press: None,
            open: None,
            request: None,
        };

        for title in titles {
            bar.add_tab(title);
        }

        bar.set_behavior(Behavior::FOCUSABLE);
        bar.set_color(PAGE_COLOR);
        bar
    }

    /// Sets the bar's position, relative to its parent.
    ///
    /// # Arguments
    ///
    /// * `x` - Left edge.
    /// * `y` - Top edge.
    ///
    /// # Returns
    ///
    /// The bar, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the bar's size, including the strip of tabs and the page under it.
    ///
    /// # Arguments
    ///
    /// * `width` - The width, in pixels.
    /// * `height` - The height, in pixels.
    ///
    /// # Returns
    ///
    /// The bar, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Returns how many tabs there are.
    ///
    /// # Returns
    ///
    /// The number of open documents.
    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    /// Returns a tab's title.
    ///
    /// # Arguments
    ///
    /// * `index` - The tab's position.
    ///
    /// # Returns
    ///
    /// The title, or `None` if there is no such tab.
    pub fn title(&self, index: usize) -> Option<&str> {
        self.tabs.get(index).map(|tab| tab.title.as_str())
    }

    /// Changes a tab's title, for example after the document is saved under another name.  The
    /// tab widens or narrows to fit.
    ///
    /// # Arguments
    ///
    /// * `index` - The tab's position.
    /// * `title` - The new title.
    ///
    /// # Returns
    ///
    /// `true` if there is such a tab.
    pub fn set_title(&mut self, index: usize, title: impl Into<String>) -> bool {
        let Some(tab) = self.tabs.get_mut(index) else {
            return false;
        };

        tab.title = title.into();
        self.widths.borrow_mut().clear();
        self.set_invalidated(true);
        true
    }

    /// Opens a tab at the right end.  The active tab doesn't change, unless the bar had no tabs:
    /// then the new tab is active.  Call [`DocumentTabs::set_active`] to show the new document.
    ///
    /// # Arguments
    ///
    /// * `title` - The document's title.
    ///
    /// # Returns
    ///
    /// The new tab's position.
    pub fn add_tab(&mut self, title: impl Into<String>) -> usize {
        self.tabs.push(Tab {
            title: title.into(),
            modified: false,
            key: self.next_key,
        });
        self.next_key += 1;
        self.widths.borrow_mut().clear();

        if self.active.is_none() {
            self.active = Some(0);
            self.request_arrange_parts();
        }

        self.set_invalidated(true);
        self.tabs.len() - 1
    }

    /// Removes a tab: what the application calls once it has decided that a document can close,
    /// usually in answer to [`CloseRequested`].  If the active tab is removed, the next one (or,
    /// for the last, the previous one) becomes active and [`TabActivated`] is posted for it.
    ///
    /// # Arguments
    ///
    /// * `index` - The tab's position.
    ///
    /// # Returns
    ///
    /// `true` if there was such a tab.
    pub fn remove_tab(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() {
            return false;
        }

        self.tabs.remove(index);

        {
            let mut widths = self.widths.borrow_mut();

            if widths.len() > index {
                widths.remove(index);
            }
        }

        self.active = match self.active {
            _ if self.tabs.is_empty() => None,
            Some(active) if active > index => Some(active - 1),
            Some(active) if active == index => Some(index.min(self.tabs.len() - 1)),
            other => other,
        };

        if let Some(active) = self.active {
            self.reveal(active);
        }

        self.hover = None;
        self.press = None;

        if self.open.is_some() || self.request.is_some() {
            self.ask(Request::Close);
        }

        self.request_arrange_parts();
        self.set_invalidated(true);
        true
    }

    /// Returns the active tab.
    ///
    /// # Returns
    ///
    /// Its position, or `None` if there are no tabs.
    pub fn active(&self) -> Option<usize> {
        self.active
    }

    /// Makes a tab the active one and scrolls it into sight.  If it was not already active,
    /// [`TabActivated`] is posted at the next frame.
    ///
    /// # Arguments
    ///
    /// * `index` - The tab's position.
    ///
    /// # Returns
    ///
    /// `true` if there is such a tab; `false` (and nothing changes) otherwise.
    pub fn set_active(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() {
            return false;
        }

        if self.active != Some(index) {
            self.active = Some(index);
            self.request_arrange_parts();
            self.set_invalidated(true);
        }

        self.reveal(index);
        true
    }

    /// Returns whether a tab's document has unsaved changes.
    ///
    /// # Arguments
    ///
    /// * `index` - The tab's position.
    ///
    /// # Returns
    ///
    /// `true` if it is marked modified; `false` for no such tab.
    pub fn is_modified(&self, index: usize) -> bool {
        self.tabs.get(index).is_some_and(|tab| tab.modified)
    }

    /// Marks a tab's document as modified, which shows a dot in place of its close glyph, or as
    /// saved.
    ///
    /// # Arguments
    ///
    /// * `index` - The tab's position.
    /// * `modified` - `true` while the document has unsaved changes.
    ///
    /// # Returns
    ///
    /// `true` if there is such a tab.
    pub fn set_modified(&mut self, index: usize, modified: bool) -> bool {
        let Some(tab) = self.tabs.get_mut(index) else {
            return false;
        };

        if tab.modified != modified {
            tab.modified = modified;
            self.set_invalidated(true);
        }

        true
    }

    /// Returns whether the tabs are too many for the bar, so the scroll arrows and the tab list
    /// button show.
    ///
    /// # Returns
    ///
    /// `true` while they overflow.
    pub fn overflows(&self) -> bool {
        self.layout().arrows.is_some()
    }

    /// Returns where a tab is drawn, for example to show a popover or a tooltip next to it.
    ///
    /// # Arguments
    ///
    /// * `index` - The tab's position.
    ///
    /// # Returns
    ///
    /// The part of the tab that shows, relative to the bar, or `None` if there is no such tab
    /// or it is scrolled out of sight.
    pub fn tab_rect(&self, index: usize) -> Option<Rect> {
        self.layout().rect_of(index)
    }

    /// Returns the page part: the panel under the tabs where the application puts the active
    /// document's editor, with `Engine::add_child_widget(page, ..)`.
    ///
    /// # Returns
    ///
    /// The `Panel`'s ID, or `None` before the bar is added to a window.
    pub fn page(&self) -> Option<WidgetId> {
        self.part(PAGE_PART)
    }

    /// Returns the menu part, used for the context menu and the tab list.
    ///
    /// # Returns
    ///
    /// The `Menu`'s ID, or `None` before the bar is added to a window.
    pub fn menu(&self) -> Option<WidgetId> {
        self.part(MENU_PART)
    }

    /// Returns every tab's width: from the titles as last painted, or estimated before the first
    /// painting.
    ///
    /// # Returns
    ///
    /// The widths, left to right.
    fn tab_widths(&self) -> Vec<u32> {
        let measured = self.widths.borrow();
        let per_character = (u32::from(self.font.size()) * 4).div_ceil(7);
        let text = |index: usize, tab: &Tab| {
            if measured.len() == self.tabs.len() {
                measured[index]
            } else {
                (tab.title.chars().count() as u32).saturating_mul(per_character)
            }
        };

        self.tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| {
                text(index, tab)
                    .saturating_add(LEAD + GAP + GLYPH + TRAIL)
                    .clamp(MIN_TAB, MAX_TAB)
            })
            .collect()
    }

    /// Returns where everything in the strip is now.
    ///
    /// # Returns
    ///
    /// The layout, relative to the bar.
    fn layout(&self) -> Strip {
        arrange(&self.tab_widths(), self.first, self.get_size())
    }

    /// Returns a tab's position from its key.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    ///
    /// # Returns
    ///
    /// The position, or `None` if the tab was removed.
    fn index_of(&self, key: u64) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.key == key)
    }

    /// Scrolls the strip, when the tabs overflow, so a tab is wholly in sight.
    ///
    /// # Arguments
    ///
    /// * `index` - The tab's position.
    fn reveal(&mut self, index: usize) {
        let first = self.layout().first;
        let showing = first_showing(&self.tab_widths(), first, index, self.get_size().w);

        if showing != self.first {
            self.first = showing;
            self.set_invalidated(true);
        }
    }

    /// Scrolls the strip by whole tabs, as far as it goes.
    ///
    /// # Arguments
    ///
    /// * `forward` - `true` to show later tabs.
    fn scroll(&mut self, forward: bool) {
        let strip = self.layout();
        let first = if forward {
            (strip.first + 1).min(strip.last_first)
        } else {
            strip.first.saturating_sub(1)
        };

        if first != self.first {
            self.first = first;
            self.hover = None;
            self.set_invalidated(true);
        }
    }

    /// Moves a tab to another position; the active tab stays the same document.
    ///
    /// # Arguments
    ///
    /// * `from` - Where the tab is.
    /// * `to` - Where it goes.
    fn move_tab(&mut self, from: usize, to: usize) {
        let tab = self.tabs.remove(from);

        self.tabs.insert(to, tab);

        {
            let mut widths = self.widths.borrow_mut();

            if widths.len() == self.tabs.len() {
                let width = widths.remove(from);

                widths.insert(to, width);
            }
        }

        self.active = self.active.map(|active| match active {
            _ if active == from => to,
            _ if from < active && active <= to => active - 1,
            _ if to <= active && active < from => active + 1,
            _ => active,
        });
        self.set_invalidated(true);
    }

    /// Moves the dragged tab past a neighbor once the pointer is where the tab would be after the
    /// move, so the tab stays under the pointer and doesn't swap back and forth.
    ///
    /// # Arguments
    ///
    /// * `key` - The dragged tab's key.
    /// * `x` - The pointer, relative to the bar.
    fn drag_to(&mut self, key: u64, x: i32) {
        let Some(from) = self.index_of(key) else {
            return;
        };
        let dragged = self.tab_widths()[from] as i32;
        let target = self.layout().tabs.into_iter().find(|(index, rect, _)| {
            *index != from && (rect.x..rect.x + rect.w as i32).contains(&x)
        });

        if let Some((to, rect, full)) = target {
            let passed = if to > from {
                x >= rect.x + full as i32 - dragged
            } else {
                x < rect.x + dragged
            };

            if passed {
                self.move_tab(from, to);
            }
        }
    }

    /// Records a change to the menu, made when the parts are next synced.
    ///
    /// # Arguments
    ///
    /// * `request` - The change.
    fn ask(&mut self, request: Request) {
        self.request = Some(request);
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Posts [`CloseRequested`] for tabs, highest position first.
    ///
    /// # Arguments
    ///
    /// * `indexes` - The tabs to close, in increasing order.
    /// * `ctx` - Posts the events.
    fn request_close(&self, indexes: impl DoubleEndedIterator<Item = usize>, ctx: &mut EventCtx) {
        let id = self.get_id();

        for index in indexes.rev() {
            ctx.post(EventTarget::ApplicationOnly, CloseRequested { id, index });
        }
    }

    /// Handles a press of the left button: activates a tab and gets ready to drag it, holds a
    /// close glyph down, scrolls, or opens the tab list.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the bar.
    fn press(&mut self, at: Point) {
        let spot = self.layout().hit(at);

        if self.open.is_some() && spot != Some(Spot::List) {
            self.ask(Request::Close);
        }

        match spot {
            Some(Spot::Back) => self.scroll(false),
            Some(Spot::Forward) => self.scroll(true),
            Some(Spot::List) => {
                if self.open == Some(MenuKind::List) {
                    self.ask(Request::Close);
                } else if !self.tabs.is_empty() {
                    self.ask(Request::Open(MenuKind::List, at));
                }
            }
            Some(Spot::Close(index)) => {
                self.press = Some(Press::Close(self.tabs[index].key));
                self.set_invalidated(true);
            }
            Some(Spot::Tab(index)) => {
                self.set_active(index);
                self.press = Some(Press::Tab {
                    key: self.tabs[index].key,
                    from: index,
                    start: at,
                    dragging: false,
                });
            }
            None => {}
        }
    }

    /// Handles a release of the left button: closes the tab whose glyph is still under the
    /// pointer, or ends a drag.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the bar.
    /// * `ctx` - Posts [`CloseRequested`] and [`TabMoved`].
    fn release(&mut self, at: Point, ctx: &mut EventCtx) {
        let id = self.get_id();

        match self.press.take() {
            Some(Press::Close(key)) => {
                self.set_invalidated(true);

                if let Some(index) = self.index_of(key)
                    && self.layout().hit(at) == Some(Spot::Close(index))
                {
                    self.request_close(std::iter::once(index), ctx);
                }
            }
            Some(Press::Tab {
                key,
                from,
                dragging: true,
                ..
            }) => {
                self.set_invalidated(true);

                if let Some(to) = self.index_of(key)
                    && to != from
                {
                    ctx.post(EventTarget::ApplicationOnly, TabMoved { id, from, to });
                }
            }
            _ => {}
        }
    }

    /// Follows the pointer: which tab or glyph it is over, and the tab being dragged.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the bar.
    fn pointer_moved(&mut self, at: Point) {
        if let Some(Press::Tab {
            key,
            start,
            dragging,
            ..
        }) = &mut self.press
        {
            let key = *key;

            if (at.x - start.x).abs() >= DRAG_DISTANCE {
                *dragging = true;
            }

            if *dragging {
                self.set_invalidated(true);
                self.drag_to(key, at.x);
            }
        }

        let hover = self.layout().hit(at);

        if hover != self.hover {
            self.hover = hover;
            self.set_invalidated(true);
        }
    }

    /// Handles a key pressed while the bar, or something in its page, has the focus.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifier keys held.
    /// * `own` - Whether the bar itself has the focus.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] if the bar used the key.
    fn key(&mut self, key: Key, modifiers: Modifiers, own: bool) -> Propagation {
        let count = self.tabs.len();
        let Some(active) = self.active else {
            return Propagation::Continue;
        };
        let ctrl = modifiers.contains(Modifiers::CTRL);
        let plain = !modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI);
        let next = match key {
            Key::Tab if ctrl && modifiers.contains(Modifiers::SHIFT) => {
                (active + count - 1) % count
            }
            Key::Tab if ctrl => (active + 1) % count,
            Key::Left if own && plain => active.saturating_sub(1),
            Key::Right if own && plain => (active + 1).min(count - 1),
            Key::Home if own && plain => 0,
            Key::End if own && plain => count - 1,
            _ => return Propagation::Continue,
        };

        self.set_active(next);
        Propagation::Stop
    }

    /// Fills the menu, places it at the pointer or under the ▼ button, and opens it.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `menu` - The menu part.
    /// * `kind` - Which menu.
    /// * `at` - Where the context menu was asked for, relative to the bar.
    ///
    /// # Errors
    ///
    /// The cache's error if the menu cannot be filled or opened.
    fn open_menu(
        &self,
        cache: &mut WidgetCache,
        menu: WidgetId,
        kind: MenuKind,
        at: Point,
    ) -> Result<()> {
        let rows: Vec<(String, bool)> = match kind {
            MenuKind::Context(key) => {
                let Some(index) = self.index_of(key) else {
                    return Ok(());
                };
                let count = self.tabs.len();

                vec![
                    (CONTEXT_ITEMS[0].to_string(), true),
                    (CONTEXT_ITEMS[1].to_string(), count > 1),
                    (CONTEXT_ITEMS[2].to_string(), index + 1 < count),
                ]
            }
            MenuKind::List => self
                .tabs
                .iter()
                // A title is data, so its underscores are not mnemonic markers.
                .map(|tab| (tab.title.replace('_', "__"), true))
                .collect(),
        };

        fill_menu(cache, menu, &rows)?;

        let extent = cache.get(menu).map_or_else(Size::default, |m| m.get_size());
        let window = cache
            .get(ROOT_WIDGET_ID)
            .map_or(extent, |root| root.get_size());
        // While the bar is being synced only its parent's position can be asked for.
        let parent = self.get_parent();
        let base = if parent == ROOT_WIDGET_ID {
            point(0, 0)
        } else {
            cache.absolute_origin(parent)
        };
        let origin = point(base.x + self.get_origin().x, base.y + self.get_origin().y);
        let (width, height) = (extent.w as i32, extent.h as i32);
        let (x, y) = match (kind, self.layout().arrows) {
            (MenuKind::List, Some(arrows)) => (
                arrows.x + arrows.w as i32 - width,
                arrows.y + arrows.h as i32 + MENU_GAP,
            ),
            _ => (at.x, at.y),
        };
        // Kept inside the window.
        let x = x.min(window.w as i32 - width - origin.x).max(-origin.x);
        let y = y.min(window.h as i32 - height - origin.y).max(-origin.y);

        if let Some(menu) = cache.get_as_mut::<Menu>(menu) {
            menu.set_origin(point(x, y));
        }

        cache.open_popup(menu, self.get_id())
    }

    /// Paints one tab: its fill, outline, title, and glyph.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `text` - The title style.
    /// * `index` - The tab's position.
    /// * `shown` - The part of the tab that shows.
    /// * `full` - The tab's whole width.
    /// * `height` - The strip's height.
    fn paint_tab(
        &self,
        p: &mut dyn Painter,
        text: &TextStyle,
        index: usize,
        shown: Rect,
        full: u32,
        height: u32,
    ) {
        let tab = &self.tabs[index];
        let active = self.active == Some(index);
        let x = shown.x;
        let ink = self.style().foreground.unwrap_or(INK);
        let fill = if active { PAGE_COLOR } else { TAB_IDLE };
        let fill_height = if active { height - 1 } else { height - 2 };
        let line = |p: &mut dyn Painter, x: i32, y: i32, w: u32, h: u32| {
            p.fill_rect(Rect::new(x, y, w, h), INK);
        };

        p.clip(Some(shown));
        p.fill_rect(
            Rect::new(x + 1, 1, full.saturating_sub(2), fill_height),
            fill,
        );
        line(p, x, 0, full, 1);
        line(p, x, 0, 1, height);
        line(p, x + full as i32 - 1, 0, 1, height);

        // The tab being dragged has a heavier leading edge.
        if matches!(self.press, Some(Press::Tab { key, dragging: true, .. }) if key == tab.key) {
            line(p, x + 1, 1, 1, height - 1);
        }

        let title = Rect::new(
            x + LEAD as i32,
            0,
            full.saturating_sub(LEAD + GAP + GLYPH + TRAIL),
            height,
        );

        paint::text(p, title, text, ink, &tab.title, Truncate::End);

        let glyph = glyph_rect(x, full, height);
        let on_glyph = self.hover == Some(Spot::Close(index));
        let hovered = matches!(self.hover, Some(Spot::Tab(t) | Spot::Close(t)) if t == index);
        let held = self.press == Some(Press::Close(tab.key));

        if tab.modified && !on_glyph && !held {
            paint_dot(p, glyph, ink);
        } else if active || hovered || held {
            let (back, fore) = paint::pressed_colors(held, fill, ink);

            if held {
                p.fill_rect(glyph, back);
            }

            paint_cross(p, glyph, fore);
        }

        p.clip(None);
    }

    /// Paints the overflow buttons: ◀ and ▶ (dimmed when they cannot scroll further) and ▼,
    /// inverted while the tab list is open.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `strip` - The strip's layout.
    fn paint_arrows(&self, p: &mut dyn Painter, strip: &Strip) {
        let Some(arrows) = strip.arrows else {
            return;
        };
        let buttons = [
            (Spot::Back, strip.first > 0),
            (Spot::Forward, strip.first < strip.last_first),
            (Spot::List, true),
        ];

        for (i, (spot, enabled)) in buttons.into_iter().enumerate() {
            let button = Rect::new(
                arrows.x + (i as u32 * (ARROW_SIZE - 1)) as i32,
                arrows.y,
                ARROW_SIZE,
                arrows.h,
            );
            let held = spot == Spot::List && self.open == Some(MenuKind::List);
            let (fill, mut ink) = paint::pressed_colors(held, Color::WHITE, INK);

            if !enabled {
                ink = DIM;
            }

            p.fill_rect(button, fill);
            p.rect(button, INK);
            paint_triangle(p, button, spot, ink);
        }
    }
}

/// Draws a filled dot, the modified mark, in the middle of a square.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `square` - The glyph's square.
/// * `color` - The dot's color.
fn paint_dot(p: &mut dyn Painter, square: Rect, color: Color) {
    let (cx, cy) = (
        square.x + square.w as i32 / 2,
        square.y + square.h as i32 / 2,
    );
    let radius = 4i32;

    for dy in -radius..=radius {
        let half = f64::from(radius * radius - dy * dy).sqrt().round() as i32;

        p.line(point(cx - half, cy + dy), point(cx + half, cy + dy), color);
    }
}

/// Draws the close glyph, a two-pixel × in the middle of a square.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `square` - The glyph's square.
/// * `color` - The glyph's color.
fn paint_cross(p: &mut dyn Painter, square: Rect, color: Color) {
    let (cx, cy) = (
        square.x + square.w as i32 / 2,
        square.y + square.h as i32 / 2,
    );
    let arm = 3;

    for shift in [0, 1] {
        p.line(
            point(cx - arm + shift, cy - arm),
            point(cx + arm + shift, cy + arm),
            color,
        );
        p.line(
            point(cx - arm + shift, cy + arm),
            point(cx + arm + shift, cy - arm),
            color,
        );
    }
}

/// Draws an overflow button's flat triangle: left for ◀, right for ▶, down for ▼.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `button` - The button.
/// * `spot` - Which button.
/// * `color` - The triangle's color.
fn paint_triangle(p: &mut dyn Painter, button: Rect, spot: Spot, color: Color) {
    let (cx, cy) = (
        button.x + button.w as i32 / 2,
        button.y + button.h as i32 / 2,
    );

    for step in 0..5 {
        match spot {
            Spot::Back => p.line(
                point(cx - 2 + step, cy - step),
                point(cx - 2 + step, cy + step),
                color,
            ),
            Spot::Forward => p.line(
                point(cx + 2 - step, cy - step),
                point(cx + 2 - step, cy + step),
                color,
            ),
            _ => p.line(
                point(cx - step, cy + 2 - step),
                point(cx + step, cy + 2 - step),
                color,
            ),
        }
    }
}

/// Makes a menu list rows, reusing the items it has.
///
/// The items are check items: choosing one checks it, which is how the bar learns the choice.
///
/// # Arguments
///
/// * `cache` - The window's widgets.
/// * `menu` - The menu.
/// * `rows` - Each row's label and whether it can be chosen.
///
/// # Returns
///
/// `Ok(())` once the menu lists the rows.
///
/// # Errors
///
/// The cache's error if `menu` is not a menu.
pub(crate) fn fill_menu(
    cache: &mut WidgetCache,
    menu: WidgetId,
    rows: &[(String, bool)],
) -> Result<()> {
    let mut items = cache
        .get_as::<Menu>(menu)
        .map_or_else(Vec::new, Menu::items);

    while items.len() > rows.len() {
        items.pop();
        Menu::remove_item(cache, menu, items.len())?;
    }

    for (index, (label, enabled)) in rows.iter().enumerate() {
        let label = format!("{label:<MENU_LABEL_CHARS$}");
        let id = match items.get(index) {
            Some(&id) => id,
            None => Menu::add_item(cache, menu, MenuItem::new("").checkable(false))?,
        };

        if let Some(item) = cache.get_as_mut::<MenuItem>(id) {
            item.set_text(label);
            item.set_checked(false);
            item.set_enabled(*enabled);
        }
    }

    cache.arrange_parts(menu)?;

    Ok(())
}

/// Returns the position of the chosen item of a menu filled by [`fill_menu`].
///
/// # Arguments
///
/// * `cache` - The window's widgets.
/// * `menu` - The menu.
///
/// # Returns
///
/// The checked item's position, or `None` if nothing was chosen.
pub(crate) fn chosen_item(cache: &WidgetCache, menu: WidgetId) -> Option<usize> {
    cache
        .get_as::<Menu>(menu)?
        .items()
        .into_iter()
        .position(|id| {
            cache
                .get_as::<MenuItem>(id)
                .is_some_and(MenuItem::is_checked)
        })
}

impl Widget for DocumentTabs {
    /// Returns the bar's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the bar's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the bar to a screen reader.
    ///
    /// # Returns
    ///
    /// A group named "Documents" and the open titles; its value is the active title, followed by
    /// "modified" when it has unsaved changes.
    fn accessibility(&self) -> AccessInfo {
        let titles: Vec<&str> = self.tabs.iter().map(|tab| tab.title.as_str()).collect();
        let value = self
            .active
            .and_then(|i| self.tabs.get(i))
            .map_or_else(String::new, |tab| {
                if tab.modified {
                    format!("{}, modified", tab.title)
                } else {
                    tab.title.clone()
                }
            });

        AccessInfo::of(self, Role::Group)
            .with_literal_name(&format!("Documents {}", titles.join(", ")))
            .with_value(value)
    }

    /// Draws the bar flat: the tabs (the active one in the page's color and joined to it, the
    /// others gray), each with its title and its × or modified dot; the page's border; and, when
    /// the tabs overflow, the ◀ ▶ ▼ buttons.  A foreground or font set with
    /// [`Widget::set_style`] overrides the titles'.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the bar.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();
        let font = style.font.as_ref().map_or(&self.font, |s| &s.font);
        let text = TextStyle::new(font.clone(), INK, TextJustify::Leading);
        let measured = self
            .tabs
            .iter()
            .map(|tab| p.text_width(&text, &tab.title))
            .collect();

        *self.widths.borrow_mut() = measured;
        paint::fill(p, style.background.unwrap_or(self.get_color()));

        let frame = self.get_size();
        let strip = self.layout();
        let height = strip.height;

        if height < 2 || frame.w < 2 {
            return;
        }

        // The page's border: the top edge runs under every tab, and the active tab covers it.
        let top = height as i32 - 1;

        p.fill_rect(Rect::new(0, top, frame.w, 1), INK);

        if frame.h > height {
            let side = frame.h - top as u32;

            p.fill_rect(Rect::new(0, top, 1, side), INK);
            p.fill_rect(Rect::new(frame.w as i32 - 1, top, 1, side), INK);
            p.fill_rect(Rect::new(0, frame.h as i32 - 1, frame.w, 1), INK);
        }

        for (index, shown, full) in &strip.tabs {
            self.paint_tab(p, &text, *index, *shown, *full, height);
        }

        self.paint_arrows(p, &strip);
    }

    /// Returns the focus outline: inside the active tab.
    ///
    /// # Returns
    ///
    /// The outline, or `None` when the active tab is out of sight.
    fn focus_rect(&self) -> Option<Rect> {
        let rect = self.layout().rect_of(self.active?)?;

        (rect.w > 6 && rect.h > 6)
            .then(|| Rect::new(rect.x + 3, rect.y + 3, rect.w - 6, rect.h - 6))
    }

    /// The tabs are never inverted, so the focus outline stays black.
    ///
    /// # Returns
    ///
    /// `false`.
    fn focus_on_dark(&self) -> bool {
        false
    }

    /// Handles the pointer over the strip, the context menu, the wheel, and the keyboard.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Posts the bar's events, and gives the bar's position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events the bar used.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let origin = ctx.origin();
        let local = |at: &Point| point(at.x - origin.x, at.y - origin.y);
        let me = self.get_id();

        match event {
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                ..
            } if *id == me => {
                self.press(local(position));
                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                position,
                ..
            } if self.press.is_some() => {
                self.release(local(position), ctx);
                Propagation::Stop
            }
            Event::PointerPressed {
                id,
                button: MouseButton::Middle,
                position,
                ..
            } if *id == me => {
                if let Some(Spot::Tab(index) | Spot::Close(index)) =
                    self.layout().hit(local(position))
                {
                    self.press = Some(Press::Middle(self.tabs[index].key));
                }

                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Middle,
                position,
                ..
            } => {
                if let Some(Press::Middle(key)) = self.press.take()
                    && let Some(index) = self.index_of(key)
                    && matches!(
                        self.layout().hit(local(position)),
                        Some(Spot::Tab(i) | Spot::Close(i)) if i == index
                    )
                {
                    self.request_close(std::iter::once(index), ctx);
                }

                Propagation::Stop
            }
            Event::PointerMoved { position, .. } => {
                self.pointer_moved(local(position));
                Propagation::Continue
            }
            Event::PointerExited { .. } => {
                if self.hover.take().is_some() {
                    self.set_invalidated(true);
                }

                Propagation::Continue
            }
            Event::Scrolled { id, delta, .. } if *id == me && self.overflows() => {
                let steps = if delta.y != 0 { -delta.y } else { delta.x };

                if steps != 0 {
                    self.scroll(steps > 0);
                }

                Propagation::Stop
            }
            Event::ContextMenuRequested { id, position } if *id == me => {
                let at = local(position);
                let index = match self.layout().hit(at) {
                    Some(Spot::Tab(index) | Spot::Close(index)) => Some(index),
                    _ => self.active,
                };

                if let Some(index) = index {
                    self.ask(Request::Open(MenuKind::Context(self.tabs[index].key), at));
                }

                Propagation::Stop
            }
            // Keys the open menu passes up must not move the tabs behind it.
            Event::KeyPressed { .. } if self.open.is_some() => Propagation::Stop,
            Event::KeyPressed {
                id, key, modifiers, ..
            } => self.key(*key, *modifiers, *id == me),
            _ => Propagation::Continue,
        }
    }

    /// Returns the bar as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the bar as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for DocumentTabs {
    /// Creates the page, then the menu.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut page = Panel::new();

        page.set_color(PAGE_COLOR);
        parts.add(PAGE_PART, page);
        parts.add(MENU_PART, Menu::new(""));
    }

    /// Returns the parts.
    ///
    /// # Returns
    ///
    /// The part list: `"page"` and `"menu"`.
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

    /// Places the page under the strip, inside the border.  The menu is placed when it opens.
    ///
    /// # Returns
    ///
    /// The page and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let frame = self.get_size();
        let height = STRIP_HEIGHT.min(frame.h);
        let body = Rect::new(
            1,
            height as i32,
            frame.w.saturating_sub(2),
            frame.h.saturating_sub(height + 1),
        );

        self.page()
            .map(|page| vec![(page, body)])
            .unwrap_or_default()
    }

    /// Reports a new active tab, acts on the choice made in a menu that has closed, then opens or
    /// closes the menu as asked.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `ctx` - Posts [`TabActivated`] and [`CloseRequested`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let id = self.get_id();
        let Some(menu) = self.menu() else {
            return;
        };

        if let Some(kind) = self.open
            && !cache.is_popup_open(menu)
        {
            self.open = None;
            self.set_invalidated(true);

            // A choice from a menu whose tabs have since changed means nothing.
            if let Some(item) = chosen_item(cache, menu)
                && self.request != Some(Request::Close)
            {
                match kind {
                    MenuKind::List => {
                        self.set_active(item);
                    }
                    MenuKind::Context(key) => {
                        if let Some(index) = self.index_of(key) {
                            let count = self.tabs.len();

                            match item {
                                0 => self.request_close(std::iter::once(index), ctx),
                                1 => self.request_close((0..count).filter(|&i| i != index), ctx),
                                _ => self.request_close(index + 1..count, ctx),
                            }
                        }
                    }
                }
            }
        }

        match self.request.take() {
            Some(Request::Open(kind, at)) => {
                cache.close_popup(menu);

                match self.open_menu(cache, menu, kind, at) {
                    Ok(()) => self.open = cache.is_popup_open(menu).then_some(kind),
                    Err(error) => {
                        self.open = None;
                        log::warn!("document tabs {id}: cannot open the menu: {error}");
                    }
                }

                self.set_invalidated(true);
            }
            Some(Request::Close) => {
                cache.close_popup(menu);
                self.open = None;
                self.set_invalidated(true);
            }
            None => {}
        }

        // The active tab is followed by its key, so moving it is not a change.
        let current = self.active.and_then(|i| self.tabs.get(i)).map(|t| t.key);

        match self.reported {
            None => self.reported = Some(current),
            Some(before) if before != current => {
                self.reported = Some(current);

                if let (Some(index), Some(_)) = (self.active, current) {
                    ctx.post(EventTarget::ApplicationOnly, TabActivated { id, index });
                }
            }
            Some(_) => {}
        }
    }
}

/// Callbacks for document tab events, registered by bar ID.
pub trait DocumentTabsCallbacks<S> {
    /// Registers a callback that runs each time a tab becomes the active one: show its document
    /// in the page.
    ///
    /// # Arguments
    ///
    /// * `id` - The bar.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the bar's ID, and the
    ///   active tab's position.
    fn on_tab_activate<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static;

    /// Registers a callback that runs each time the user asks to close a tab.  The callback is
    /// the application's `can_close`: it removes the tab with [`DocumentTabs::remove_tab`] if
    /// the document can close, or keeps it.
    ///
    /// # Arguments
    ///
    /// * `id` - The bar.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the bar's ID, and the
    ///   position of the tab to close.
    fn on_tab_close_request<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static;

    /// Registers a callback that runs each time the user drags a tab to another position, so
    /// the application can keep its documents in the same order.
    ///
    /// # Arguments
    ///
    /// * `id` - The bar.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the bar's ID, where
    ///   the tab was, and where it is now.
    fn on_tab_move<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize, usize) + 'static;
}

impl<S: 'static> DocumentTabsCallbacks<S> for Engine<S> {
    /// See [`DocumentTabsCallbacks::on_tab_activate`].
    ///
    /// # Arguments
    ///
    /// * `id` - The bar.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the bar's ID, and the
    ///   active tab's position.
    fn on_tab_activate<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static,
    {
        self.on_custom::<TabActivated, _>(move |state, ui, _source, activated| {
            if activated.id == id {
                callback(state, ui, id, activated.index);
            }
        });
    }

    /// See [`DocumentTabsCallbacks::on_tab_close_request`].
    ///
    /// # Arguments
    ///
    /// * `id` - The bar.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the bar's ID, and the
    ///   position of the tab to close.
    fn on_tab_close_request<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static,
    {
        self.on_custom::<CloseRequested, _>(move |state, ui, _source, request| {
            if request.id == id {
                callback(state, ui, id, request.index);
            }
        });
    }

    /// See [`DocumentTabsCallbacks::on_tab_move`].
    ///
    /// # Arguments
    ///
    /// * `id` - The bar.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the bar's ID, where
    ///   the tab was, and where it is now.
    fn on_tab_move<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize, usize) + 'static,
    {
        self.on_custom::<TabMoved, _>(move |state, ui, _source, moved| {
            if moved.id == id {
                callback(state, ui, id, moved.from, moved.to);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_that_fit_share_their_borders_and_show_no_arrows() {
        let strip = arrange(&[80, 70, 100], 0, size(400, 200));

        assert_eq!(strip.arrows, None);
        assert_eq!(
            strip.tabs,
            vec![
                (0, Rect::new(0, 0, 80, STRIP_HEIGHT), 80),
                (1, Rect::new(79, 0, 70, STRIP_HEIGHT), 70),
                (2, Rect::new(148, 0, 100, STRIP_HEIGHT), 100),
            ]
        );
        assert_eq!(strip.first, 0);
    }

    #[test]
    fn tabs_that_overflow_leave_room_for_the_arrows_and_cut_the_last_one() {
        // Four tabs of 100 need 397 pixels; 300 leaves 300 - 52 - 2 = 246 for the tabs.
        let strip = arrange(&[100; 4], 0, size(300, 200));

        assert_eq!(strip.arrows, Some(Rect::new(248, 4, 52, 18)));
        assert_eq!(strip.tabs.len(), 3);
        assert_eq!(strip.tabs[2], (2, Rect::new(198, 0, 48, STRIP_HEIGHT), 100));
        // Two tabs (199 pixels) fit from the third on, three (298) do not.
        assert_eq!(strip.last_first, 2);
        assert_eq!(arrange(&[100; 4], 9, size(300, 200)).first, 2);
    }

    #[test]
    fn a_strip_that_fits_never_scrolls() {
        assert_eq!(arrange(&[80, 80], 5, size(400, 200)).first, 0);
        assert_eq!(first_showing(&[80, 80], 0, 1, 400), 0);
    }

    #[test]
    fn revealing_a_tab_scrolls_as_little_as_possible() {
        let widths = [100; 6];

        assert_eq!(first_showing(&widths, 0, 1, 300), 0);
        assert_eq!(first_showing(&widths, 0, 3, 300), 2);
        assert_eq!(first_showing(&widths, 4, 1, 300), 1);
        assert_eq!(first_showing(&widths, 0, 5, 300), 4);
    }

    #[test]
    fn hits_find_tabs_glyphs_and_arrows() {
        let strip = arrange(&[100; 4], 0, size(300, 200));

        assert_eq!(strip.hit(point(10, 10)), Some(Spot::Tab(0)));
        // The glyph is the 16 pixels before the last 6 of the tab.
        assert_eq!(strip.hit(point(85, 13)), Some(Spot::Close(0)));
        // The third tab is cut off before its glyph.
        assert_eq!(strip.hit(point(240, 13)), Some(Spot::Tab(2)));
        assert_eq!(strip.hit(point(250, 13)), Some(Spot::Back));
        assert_eq!(strip.hit(point(270, 13)), Some(Spot::Forward));
        assert_eq!(strip.hit(point(290, 13)), Some(Spot::List));
        assert_eq!(strip.hit(point(10, 40)), None);
    }

    #[test]
    fn moving_and_removing_tabs_keeps_the_active_document() {
        let mut bar = DocumentTabs::new(["a", "b", "c", "d"]);

        bar.set_active(1);
        bar.move_tab(1, 3);
        assert_eq!(bar.title(3), Some("b"));
        assert_eq!(bar.active(), Some(3));

        bar.move_tab(0, 3);
        assert_eq!(bar.active(), Some(2));

        assert!(bar.remove_tab(0));
        assert_eq!(bar.active(), Some(1));
        assert_eq!(bar.title(1), Some("b"));

        // Removing the active tab activates the next one, or the previous one at the end.
        assert!(bar.remove_tab(1));
        assert_eq!(bar.active(), Some(1));
        assert!(bar.remove_tab(1));
        assert_eq!(bar.active(), Some(0));
        assert!(bar.remove_tab(0));
        assert_eq!(bar.active(), None);
        assert!(!bar.remove_tab(0));

        assert_eq!(bar.add_tab("e"), 0);
        assert_eq!(bar.active(), Some(0));
    }

    #[test]
    fn the_modified_mark_and_the_title_belong_to_one_tab() {
        let mut bar = DocumentTabs::new(["main.rs", "lib.rs"]);

        assert!(bar.set_modified(1, true));
        assert!(bar.is_modified(1));
        assert!(!bar.is_modified(0));
        assert!(!bar.set_modified(5, true));
        assert!(bar.set_title(0, "app.rs"));
        assert_eq!(bar.title(0), Some("app.rs"));
        assert!(!bar.set_active(2));

        bar.set_active(1);
        assert_eq!(
            bar.accessibility().value.as_deref(),
            Some("lib.rs, modified")
        );
    }
}
