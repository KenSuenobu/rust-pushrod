// Breadcrumb Bar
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

//! # Breadcrumb bar
//!
//! A path control: a row of clickable path segments, with a menu of siblings on each separator.
//!
//! `BreadcrumbBar` draws the segments as flat text buttons separated by right-arrow glyphs.  The
//! last segment is the current location, so it is not a link.  It is a [`Composite`] with one
//! part, the `"menu"` (a standard `Menu`), used for both kinds of menu:
//!
//! ```text
//!   ContactDialog ▶ Column ▶ Row ▶ Spacer1        the whole path
//!   […] ▶ Row ▶ Spacer1                           too narrow: leading segments in the "…" menu
//! ```
//!
//! - **Clicking a segment** posts [`SegmentActivated`] with its index.
//! - **Clicking a separator** opens a menu of the items at the level after it, which the
//!   application supplies with [`BreadcrumbBar::siblings`] or [`BreadcrumbBar::set_siblings`].
//!   Choosing one posts [`SiblingChosen`].  A level with no items opens no menu.
//! - **When the path doesn't fit**, leading segments collapse into a "…" button, whose menu lists
//!   them; choosing one posts [`SegmentActivated`].
//! - **Keyboard**: Left and Right move between the segments (and the "…" button), Return or Space
//!   activates, and Down opens the menu of the segment's level.
//!
//! The bar never changes its own path: the application answers an event by calling
//! [`BreadcrumbBar::set_segments`].
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Closed
//!     Closed --> Closed: segment clicked (SegmentActivated)
//!     Closed --> Menu: separator or "…" pressed, or Down
//!     Menu --> Closed: sibling chosen (SiblingChosen)
//!     Menu --> Closed: hidden segment chosen (SegmentActivated)
//!     Menu --> Closed: Escape, or a press outside
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::breadcrumb_bar::{BreadcrumbBar, BreadcrumbBarCallbacks};
//!
//! let mut engine: Engine<Vec<usize>> = Engine::new(size(400, 200), 30);
//! let bar = engine.add_widget(
//!     BreadcrumbBar::new(["ContactDialog", "Column", "Row"]).siblings(2, ["Row", "Footer"]),
//! );
//!
//! engine.on_segment_activate(bar, |chosen, _ui, _id, index| chosen.push(index));
//!
//! let path = engine.widgets().get_as::<BreadcrumbBar>(bar).unwrap();
//! assert_eq!(path.get_segments().len(), 3);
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
use pushrod::layout::direction::mirror;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::registry::{EventInfo, PayloadField};
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};
use pushrod_widgets::menu::{Menu, MenuItem};

/// The name of the menu part.
pub const MENU_PART: &str = "menu";

/// The height of a segment, in pixels, and the bar's default height.
pub const HEIGHT: u32 = 24;

/// The space on each side of a segment's label, in pixels.
pub const SEGMENT_PADDING: u32 = 6;

/// The space a separator takes between two segments, in pixels.
pub const SEPARATOR_WIDTH: u32 = 14;

/// The width of the "…" button that holds the collapsed segments, in pixels.
pub const OVERFLOW_WIDTH: u32 = 24;

/// The space the separator after the "…" button takes, in pixels.
pub const OVERFLOW_SEPARATOR_WIDTH: u32 = 20;

/// The text color of a segment that is a link.
pub const LINK_COLOR: Color = Color::RGBA(50, 80, 160, 255);

/// The text color of the current location, the "…" button's outline, and the pressed fill.
pub const INK: Color = Color::BLACK;

/// The separator arrows' color.
pub const ARROW_COLOR: Color = Color::RGBA(90, 90, 90, 255);

/// The font size of the labels.
const FONT_SIZE: u16 = 13;

/// The width and height of a separator's arrow, in pixels.
const ARROW_SIZE: i32 = 8;

/// How far a separator's arrow starts from the end of the separator's space, in pixels.
const ARROW_FROM_END: i32 = 12;

/// How far left of a separator's arrow its menu starts, in pixels.
const MENU_OFFSET: i32 = 13;

/// The space between the segments and an open menu, in pixels.
const MENU_GAP: i32 = 2;

/// The fewest characters a menu row is made wide enough for, so a menu of short names is still
/// about 140 pixels wide.
const MENU_LABEL_CHARS: usize = 13;

/// The label of the button that holds the collapsed segments.
const OVERFLOW_LABEL: &str = "\u{2026}";

/// The size of a bar made by [`BreadcrumbBar::new`] before the application sizes it.
const DEFAULT_SIZE: Size = Size { w: 400, h: HEIGHT };

/// The events a breadcrumb bar emits, for the registry.
pub const BREADCRUMB_BAR_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "SegmentActivated",
        "A segment was clicked, chosen from the \u{2026} menu, or activated with the keyboard.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("index", "usize"),
        ],
    )
    .default_event()
    .with_callback("on_segment_activate"),
    EventInfo::new(
        "SiblingChosen",
        "An item was chosen from a separator's menu.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("level", "usize"),
            PayloadField::new("item", "usize"),
        ],
    )
    .with_callback("on_sibling_choose"),
];

/// Payload of the custom event posted when a segment is activated.  Receive it with
/// [`BreadcrumbBarCallbacks::on_segment_activate`], or with
/// `Engine::on_custom::<SegmentActivated, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SegmentActivated {
    /// The breadcrumb bar.
    pub id: WidgetId,
    /// The segment's position in the path, the first being 0.
    pub index: usize,
}

/// Payload of the custom event posted when an item is chosen from a separator's menu.  Receive
/// it with [`BreadcrumbBarCallbacks::on_sibling_choose`], or with
/// `Engine::on_custom::<SiblingChosen, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SiblingChosen {
    /// The breadcrumb bar.
    pub id: WidgetId,
    /// The level the menu listed: the position of the segment after the separator.
    pub level: usize,
    /// The chosen item's position in that level's list.
    pub item: usize,
}

/// Something in the bar that can be pointed at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Crumb {
    /// The "…" button holding the collapsed segments.
    Overflow,
    /// A segment, by its position in the path.
    Segment(usize),
    /// The separator before the segment at a position: the level its menu lists.
    Separator(usize),
}

/// Where everything in a bar goes: computed by [`arrange`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CrumbLayout {
    /// Each thing shown and its rectangle, in path order.
    pub crumbs: Vec<(Crumb, Rect)>,
    /// How many leading segments are collapsed into the "…" button.
    pub hidden: usize,
}

impl CrumbLayout {
    /// Finds the rectangle of something shown.
    ///
    /// # Arguments
    ///
    /// * `crumb` - What to look for.
    ///
    /// # Returns
    ///
    /// Its rectangle, or `None` if it is not shown.
    pub fn rect_of(&self, crumb: Crumb) -> Option<Rect> {
        self.crumbs
            .iter()
            .find(|(shown, _)| *shown == crumb)
            .map(|(_, rect)| *rect)
    }

    /// Finds what is at a point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, relative to the bar.
    ///
    /// # Returns
    ///
    /// What is there, or `None` for empty space.
    pub fn hit(&self, at: Point) -> Option<Crumb> {
        self.crumbs
            .iter()
            .find(|(_, r)| {
                (r.x..r.x + r.w as i32).contains(&at.x) && (r.y..r.y + r.h as i32).contains(&at.y)
            })
            .map(|(crumb, _)| *crumb)
    }
}

/// Lays a path out in a bar, left to right.  When it doesn't fit, as few leading segments as
/// possible collapse into the "…" button.  The last segment is always shown, shortened if even
/// it is too wide.
///
/// # Arguments
///
/// * `labels` - The width of each segment's label, in pixels.
/// * `bounds` - The bar's size.
///
/// # Returns
///
/// The rectangles, relative to the bar.
pub fn arrange(labels: &[u32], bounds: Size) -> CrumbLayout {
    let Some(last) = labels.len().checked_sub(1) else {
        return CrumbLayout::default();
    };
    let widths: Vec<u32> = labels
        .iter()
        .map(|w| w.saturating_add(2 * SEGMENT_PADDING))
        .collect();
    // The width needed to show the segments from `first` on, after the "…" button if any.
    let needed = |first: usize| {
        let segments = widths[first..]
            .iter()
            .fold(0u32, |sum, w| sum.saturating_add(*w));
        let separators = SEPARATOR_WIDTH.saturating_mul((last - first) as u32);
        let overflow = if first > 0 {
            OVERFLOW_WIDTH + OVERFLOW_SEPARATOR_WIDTH
        } else {
            0
        };

        segments.saturating_add(separators).saturating_add(overflow)
    };
    let hidden = (0..=last)
        .find(|&first| needed(first) <= bounds.w)
        .unwrap_or(last);
    let height = HEIGHT.min(bounds.h);
    let y = ((bounds.h - height) / 2) as i32;
    let mut crumbs = Vec::new();
    let mut x = 0;
    let mut push = |crumb: Crumb, width: u32| {
        crumbs.push((crumb, Rect::new(x, y, width, height)));
        x += width as i32;
    };

    if hidden > 0 {
        push(Crumb::Overflow, OVERFLOW_WIDTH);
        push(Crumb::Separator(hidden), OVERFLOW_SEPARATOR_WIDTH);
    }

    for (index, &width) in widths.iter().enumerate().skip(hidden) {
        if index > hidden {
            push(Crumb::Separator(index), SEPARATOR_WIDTH);
        }

        // Only a last segment alone after the "…" button can be wider than what is left.
        let room = bounds.w.saturating_sub(if hidden > 0 {
            OVERFLOW_WIDTH + OVERFLOW_SEPARATOR_WIDTH
        } else {
            0
        });
        push(Crumb::Segment(index), width.min(room));
    }

    CrumbLayout { crumbs, hidden }
}

/// Which menu is open, or is to be opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuKind {
    /// The collapsed segments.
    Overflow,
    /// The items at a level.
    Level(usize),
}

/// A change to the menu, made the next time the parts are synced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    /// Open a menu.
    Open(MenuKind),
    /// Close the menu without choosing.
    Close,
}

/// A path control.  See the [module documentation](self).
#[derive(Debug)]
pub struct BreadcrumbBar {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The parts: only `"menu"`.
    parts: PartList,
    /// The path, outermost first.
    segments: Vec<String>,
    /// The items at each level, by the level's position; missing levels have none.
    siblings: Vec<Vec<String>>,
    /// The label font.
    font: Font,
    /// The label widths measured by the last painting; empty until then.
    widths: RefCell<Vec<u32>>,
    /// The segment or "…" button the keyboard is on.
    cursor: Crumb,
    /// The segment being held down with the mouse.
    pressed: Option<Crumb>,
    /// The menu that is open.
    open: Option<MenuKind>,
    /// The change to the menu waiting to be made.
    request: Option<Request>,
}

impl BreadcrumbBar {
    /// Creates a bar showing a path, 400 by [`HEIGHT`] pixels, with no sibling items.
    ///
    /// # Arguments
    ///
    /// * `segments` - The path, outermost first; the last is the current location.
    ///
    /// # Returns
    ///
    /// The new bar.
    pub fn new<I>(segments: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        let mut core = WidgetCore::new(point(0, 0), DEFAULT_SIZE);

        core.set_event_mask(EventMask::KEYBOARD | EventMask::POINTER_BUTTONS);

        let segments: Vec<String> = segments.into_iter().map(Into::into).collect();
        let mut bar = Self {
            core,
            parts: PartList::new(),
            cursor: Crumb::Segment(segments.len().saturating_sub(1)),
            segments,
            siblings: Vec::new(),
            font: Font::default().with_size(FONT_SIZE),
            widths: RefCell::new(Vec::new()),
            pressed: None,
            open: None,
            request: None,
        };

        bar.set_behavior(Behavior::FOCUSABLE);
        bar
    }

    /// Sets the items listed by the separator before a level.
    ///
    /// # Arguments
    ///
    /// * `level` - The position of the segment the items are siblings of.
    /// * `items` - The names to list.
    ///
    /// # Returns
    ///
    /// The bar, for chaining.
    #[must_use]
    pub fn siblings<I>(mut self, level: usize, items: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        self.set_siblings(level, items);
        self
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

    /// Sets the bar's size.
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

    /// Changes the items listed by the separator before a level.  A level past the end of the
    /// path is ignored.  If that level's menu is open, it closes.
    ///
    /// # Arguments
    ///
    /// * `level` - The position of the segment the items are siblings of.
    /// * `items` - The names to list; none means the separator opens no menu.
    pub fn set_siblings<I>(&mut self, level: usize, items: I)
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        if level >= self.segments.len() {
            return;
        }

        if self.siblings.len() <= level {
            self.siblings.resize_with(level + 1, Vec::new);
        }

        self.siblings[level] = items.into_iter().map(Into::into).collect();

        // An open menu of this level lists the old items: its positions no longer match.
        if self.open == Some(MenuKind::Level(level)) {
            self.ask(Request::Close);
        }
    }

    /// Returns the items listed by the separator before a level.
    ///
    /// # Arguments
    ///
    /// * `level` - The level.
    ///
    /// # Returns
    ///
    /// The names; empty if none were set.
    pub fn get_siblings(&self, level: usize) -> &[String] {
        self.siblings.get(level).map_or(&[], Vec::as_slice)
    }

    /// Changes the path.  The sibling items are forgotten, since they belonged to the old path:
    /// set them again.  The keyboard moves to the new current location, and an open menu closes.
    ///
    /// # Arguments
    ///
    /// * `segments` - The path, outermost first.
    pub fn set_segments<I>(&mut self, segments: I)
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        self.segments = segments.into_iter().map(Into::into).collect();
        self.siblings.clear();
        self.widths.borrow_mut().clear();
        self.cursor = Crumb::Segment(self.segments.len().saturating_sub(1));
        self.pressed = None;

        if self.open.is_some() || self.request.is_some() {
            self.ask(Request::Close);
        }

        self.set_invalidated(true);
    }

    /// Returns the path.
    ///
    /// # Returns
    ///
    /// The segments, outermost first.
    pub fn get_segments(&self) -> &[String] {
        &self.segments
    }

    /// Returns what the keyboard is on.
    ///
    /// # Returns
    ///
    /// A segment, or the "…" button when the segment has collapsed into it.
    pub fn cursor(&self) -> Crumb {
        match self.cursor {
            Crumb::Segment(index) if index < self.layout().hidden => Crumb::Overflow,
            Crumb::Overflow if self.layout().hidden == 0 => Crumb::Segment(0),
            other => other,
        }
    }

    /// Returns where everything is now: [`arrange`] with the labels as last painted (estimated
    /// before the first painting), mirrored in a right-to-left bar.
    ///
    /// # Returns
    ///
    /// The rectangles, relative to the bar.
    pub fn layout(&self) -> CrumbLayout {
        let bounds = self.get_size();
        let measured = self.widths.borrow();
        let mut layout = if measured.len() == self.segments.len() {
            arrange(&measured, bounds)
        } else {
            arrange(&self.estimated_widths(), bounds)
        };

        if self.is_rtl() {
            for (_, rect) in &mut layout.crumbs {
                *rect = mirror(*rect, bounds.w);
            }
        }

        layout
    }

    /// Returns the menu part.
    ///
    /// # Returns
    ///
    /// The `Menu`'s ID, or `None` before the bar is added to a window.
    pub fn menu(&self) -> Option<WidgetId> {
        self.part(MENU_PART)
    }

    /// Estimates the label widths, for hit testing before the first painting.
    ///
    /// # Returns
    ///
    /// An average character width times each label's length.
    fn estimated_widths(&self) -> Vec<u32> {
        let per_character = (u32::from(self.font.size()) * 4).div_ceil(7);

        self.segments
            .iter()
            .map(|s| (s.chars().count() as u32).saturating_mul(per_character))
            .collect()
    }

    /// Returns whether a position in the path is the current location.
    ///
    /// # Arguments
    ///
    /// * `index` - The position.
    ///
    /// # Returns
    ///
    /// `true` for the last segment.
    fn is_current(&self, index: usize) -> bool {
        index + 1 == self.segments.len()
    }

    /// Returns the names a menu lists.
    ///
    /// # Arguments
    ///
    /// * `kind` - The menu.
    ///
    /// # Returns
    ///
    /// The collapsed segments, or the level's items.
    fn menu_names(&self, kind: MenuKind) -> &[String] {
        match kind {
            MenuKind::Overflow => &self.segments[..self.layout().hidden],
            MenuKind::Level(level) => self.get_siblings(level),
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

    /// Opens a menu if it has anything to list, or closes it if it is already open.
    ///
    /// # Arguments
    ///
    /// * `kind` - The menu.
    fn toggle_menu(&mut self, kind: MenuKind) {
        if self.open == Some(kind) {
            self.ask(Request::Close);
        } else if !self.menu_names(kind).is_empty() {
            self.ask(Request::Open(kind));
        } else if self.open.is_some() {
            self.ask(Request::Close);
        }
    }

    /// Handles a left button press: holds a link down, or opens or closes a menu.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the bar.
    fn press(&mut self, at: Point) {
        match self.layout().hit(at) {
            Some(Crumb::Overflow) => {
                self.cursor = Crumb::Overflow;
                self.toggle_menu(MenuKind::Overflow);
            }
            Some(Crumb::Separator(level)) => self.toggle_menu(MenuKind::Level(level)),
            Some(crumb @ Crumb::Segment(index)) => {
                if self.open.is_some() {
                    self.ask(Request::Close);
                }

                // The current location is not a link.
                if !self.is_current(index) {
                    self.cursor = crumb;
                    self.pressed = Some(crumb);
                    self.set_invalidated(true);
                }
            }
            None => {
                if self.open.is_some() {
                    self.ask(Request::Close);
                }
            }
        }
    }

    /// Handles a left button release: activates the link if the pointer is still on it.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the bar.
    /// * `ctx` - Posts [`SegmentActivated`].
    fn release(&mut self, at: Point, ctx: &mut EventCtx) {
        let Some(pressed) = self.pressed.take() else {
            return;
        };

        self.set_invalidated(true);

        if let Crumb::Segment(index) = pressed
            && self.layout().hit(at) == Some(pressed)
        {
            let id = self.get_id();

            ctx.post(EventTarget::ApplicationOnly, SegmentActivated { id, index });
        }
    }

    /// Moves the keyboard to the next or previous segment, stopping at the ends.
    ///
    /// # Arguments
    ///
    /// * `forward` - `true` to move towards the current location.
    fn step(&mut self, forward: bool) {
        let layout = self.layout();
        let stops: Vec<Crumb> = layout
            .crumbs
            .iter()
            .map(|(crumb, _)| *crumb)
            .filter(|crumb| !matches!(crumb, Crumb::Separator(_)))
            .collect();
        let cursor = self.cursor();
        let Some(at) = stops.iter().position(|&stop| stop == cursor) else {
            return;
        };
        let next = if forward {
            (at + 1).min(stops.len() - 1)
        } else {
            at.saturating_sub(1)
        };

        self.cursor = stops[next];
        self.set_invalidated(true);
    }

    /// Handles a key pressed while the bar has the focus.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `ctx` - Posts [`SegmentActivated`].
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] if the bar used the key.
    fn key(&mut self, key: Key, ctx: &mut EventCtx) -> Propagation {
        // Right to left, the path runs the other way, and so do the arrows.
        let forward = if self.is_rtl() { Key::Left } else { Key::Right };

        match key {
            Key::Left | Key::Right => self.step(key == forward),
            Key::Return | Key::KpEnter | Key::Char(' ') => match self.cursor() {
                Crumb::Overflow => self.toggle_menu(MenuKind::Overflow),
                Crumb::Segment(index) if !self.is_current(index) => {
                    let id = self.get_id();

                    ctx.post(EventTarget::ApplicationOnly, SegmentActivated { id, index });
                }
                // Nothing to do on the current location: Return stays free for the window.
                _ => return Propagation::Continue,
            },
            Key::Down => match self.cursor() {
                Crumb::Overflow => self.toggle_menu(MenuKind::Overflow),
                Crumb::Segment(level) if level > 0 => self.toggle_menu(MenuKind::Level(level)),
                _ => return Propagation::Continue,
            },
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }

    /// Fills the menu, places it under its separator or the "…" button, and opens it.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `menu` - The menu part.
    /// * `kind` - What to list.
    ///
    /// # Errors
    ///
    /// The cache's error if the menu cannot be filled or opened.
    fn open_menu(&self, cache: &mut WidgetCache, menu: WidgetId, kind: MenuKind) -> Result<()> {
        let anchor = match kind {
            MenuKind::Overflow => Crumb::Overflow,
            MenuKind::Level(level) => Crumb::Separator(level),
        };
        let Some(anchor) = self.layout().rect_of(anchor) else {
            return Ok(());
        };

        fill_menu(cache, menu, self.menu_names(kind))?;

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
        let x = match (kind, self.is_rtl()) {
            (MenuKind::Overflow, false) => anchor.x,
            (MenuKind::Overflow, true) => anchor.x + anchor.w as i32 - width,
            (MenuKind::Level(_), false) => {
                anchor.x + anchor.w as i32 - ARROW_FROM_END - MENU_OFFSET
            }
            (MenuKind::Level(_), true) => anchor.x + ARROW_FROM_END + MENU_OFFSET - width,
        };
        // Kept inside the window, and above the bar when there is no room below.
        let x = x.min(window.w as i32 - width - origin.x).max(-origin.x);
        let below = anchor.y + anchor.h as i32 + MENU_GAP;
        let above = anchor.y - MENU_GAP - height;
        let y = if origin.y + below + height > window.h as i32 && origin.y + above >= 0 {
            above
        } else {
            below
        };

        if let Some(menu) = cache.get_as_mut::<Menu>(menu) {
            menu.set_origin(point(x, y));
        }

        cache.open_popup(menu, self.get_id())
    }

    /// Paints a separator's arrow, a flat triangle pointing along the path.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `space` - The separator's rectangle.
    fn paint_arrow(&self, p: &mut dyn Painter, space: Rect) {
        let rtl = self.is_rtl();
        let left = if rtl {
            space.x + ARROW_FROM_END - ARROW_SIZE
        } else {
            space.x + space.w as i32 - ARROW_FROM_END
        };
        let top = space.y + (space.h as i32 - ARROW_SIZE) / 2;

        // One vertical line per column, shorter towards the tip.
        for column in 0..ARROW_SIZE {
            let x = if rtl {
                left + ARROW_SIZE - 1 - column
            } else {
                left + column
            };

            p.line(
                point(x, top + column / 2),
                point(x, top + ARROW_SIZE - 1 - column / 2),
                ARROW_COLOR,
            );
        }
    }
}

/// Makes a menu list names, reusing the items it has.
///
/// The items are check items: choosing one checks it, which is how the bar learns the choice.
///
/// # Arguments
///
/// * `cache` - The window's widgets.
/// * `menu` - The menu.
/// * `names` - The names to list.
///
/// # Errors
///
/// The cache's error if `menu` is not a menu.
fn fill_menu(cache: &mut WidgetCache, menu: WidgetId, names: &[String]) -> Result<()> {
    let mut items = cache
        .get_as::<Menu>(menu)
        .map_or_else(Vec::new, Menu::items);

    while items.len() > names.len() {
        items.pop();
        Menu::remove_item(cache, menu, items.len())?;
    }

    for (index, name) in names.iter().enumerate() {
        // A name is data, so its underscores are not mnemonic markers.
        let label = format!("{:<MENU_LABEL_CHARS$}", name.replace('_', "__"));

        match items.get(index) {
            Some(&id) => {
                if let Some(item) = cache.get_as_mut::<MenuItem>(id) {
                    item.set_text(label);
                    item.set_checked(false);
                }
            }
            None => {
                Menu::add_item(cache, menu, MenuItem::new(label).checkable(false))?;
            }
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
fn chosen_item(cache: &WidgetCache, menu: WidgetId) -> Option<usize> {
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

impl Widget for BreadcrumbBar {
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
    /// A group named "Path" followed by the whole path, collapsed segments included.  Its value
    /// is what the keyboard is on: a segment, or "…" for the collapsed segments.
    fn accessibility(&self) -> AccessInfo {
        let on = match self.cursor() {
            Crumb::Segment(index) => self.segments.get(index).map_or("", String::as_str),
            _ => OVERFLOW_LABEL,
        };

        AccessInfo::of(self, Role::Group)
            .with_literal_name(&format!("Path {}", self.segments.join(" / ")))
            .with_value(on)
    }

    /// Draws the path flat: link and current-location labels, separator arrows, and the outlined
    /// "…" button.  A held-down link, and the "…" button while its menu is open, are inverted.
    /// A foreground or font set with [`Widget::set_style`] overrides the labels'.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the bar.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let font = appearance.font.as_ref().map_or(&self.font, |s| &s.font);
        let text = TextStyle::new(font.clone(), INK, TextJustify::Center);
        let measured = self
            .segments
            .iter()
            .map(|s| p.text_width(&text, s))
            .collect();

        *self.widths.borrow_mut() = measured;
        paint::fill(p, appearance.background.unwrap_or(self.get_color()));

        for (crumb, rect) in self.layout().crumbs {
            match crumb {
                Crumb::Separator(_) => self.paint_arrow(p, rect),
                Crumb::Overflow => {
                    let held = self.open == Some(MenuKind::Overflow);
                    let (fill, ink) = paint::pressed_colors(held, Color::WHITE, INK);

                    p.fill_rect(rect, fill);
                    p.rect(rect, INK);
                    paint::text(p, rect, &text, ink, OVERFLOW_LABEL, Truncate::None);
                }
                Crumb::Segment(index) => {
                    let color = if self.is_current(index) {
                        INK
                    } else {
                        LINK_COLOR
                    };
                    let mut ink = appearance.foreground.unwrap_or(color);

                    if self.pressed == Some(crumb) {
                        p.fill_rect(rect, INK);
                        ink = Color::WHITE;
                    }

                    let inside = Rect::new(
                        rect.x + SEGMENT_PADDING as i32,
                        rect.y,
                        rect.w.saturating_sub(2 * SEGMENT_PADDING),
                        rect.h,
                    );

                    paint::text(p, inside, &text, ink, &self.segments[index], Truncate::End);
                }
            }
        }
    }

    /// Returns the focus outline: around what the keyboard is on.
    ///
    /// # Returns
    ///
    /// The outline, or `None` for an empty path.
    fn focus_rect(&self) -> Option<Rect> {
        let rect = self.layout().rect_of(self.cursor())?;

        (rect.w > 4 && rect.h > 4)
            .then(|| Rect::new(rect.x + 2, rect.y + 2, rect.w - 4, rect.h - 4))
    }

    /// Returns whether the focus outline is on an inverted segment.
    ///
    /// # Returns
    ///
    /// `true` while what the keyboard is on is drawn inverted.
    fn focus_on_dark(&self) -> bool {
        let cursor = self.cursor();

        self.pressed == Some(cursor)
            || (cursor == Crumb::Overflow && self.open == Some(MenuKind::Overflow))
    }

    /// Handles clicks on the path and, while focused, the keyboard.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Posts [`SegmentActivated`], and gives the bar's position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events the bar used.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let origin = ctx.origin();
        let local = |at: &Point| point(at.x - origin.x, at.y - origin.y);

        match event {
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                ..
            } if *id == self.get_id() => {
                self.press(local(position));
                Propagation::Stop
            }
            Event::PointerReleased {
                id,
                button: MouseButton::Left,
                position,
                ..
            } if *id == self.get_id() => {
                self.release(local(position), ctx);
                Propagation::Stop
            }
            // Keys the open menu passes up (Left and Right) must not move the bar behind it.
            Event::KeyPressed { .. } if self.open.is_some() => Propagation::Stop,
            Event::KeyPressed { key, modifiers, .. }
                if !modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) =>
            {
                self.key(*key, ctx)
            }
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

impl Composite for BreadcrumbBar {
    /// Creates the menu part.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        parts.add(MENU_PART, Menu::new(""));
    }

    /// Returns the parts.
    ///
    /// # Returns
    ///
    /// The part list: only `"menu"`.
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

    /// Reports the choice made in a menu that has closed, then opens or closes the menu as
    /// asked.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `ctx` - Posts [`SegmentActivated`] and [`SiblingChosen`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let Some(menu) = self.menu() else {
            return;
        };
        let id = self.get_id();

        if let Some(kind) = self.open
            && !cache.is_popup_open(menu)
        {
            self.open = None;
            self.set_invalidated(true);

            // A choice from a path that has since been replaced means nothing.
            if let Some(item) = chosen_item(cache, menu)
                && self.request != Some(Request::Close)
            {
                match kind {
                    MenuKind::Overflow => ctx.post(
                        EventTarget::ApplicationOnly,
                        SegmentActivated { id, index: item },
                    ),
                    MenuKind::Level(level) => ctx.post(
                        EventTarget::ApplicationOnly,
                        SiblingChosen { id, level, item },
                    ),
                }
            }
        }

        match self.request.take() {
            Some(Request::Open(kind)) => {
                cache.close_popup(menu);

                match self.open_menu(cache, menu, kind) {
                    Ok(()) => self.open = cache.is_popup_open(menu).then_some(kind),
                    Err(error) => {
                        self.open = None;
                        log::warn!("breadcrumb bar {id}: cannot open its menu: {error}");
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
    }
}

/// Callbacks for breadcrumb bar events, registered by bar ID.
pub trait BreadcrumbBarCallbacks<S> {
    /// Registers a callback that runs each time a segment is activated.
    ///
    /// # Arguments
    ///
    /// * `id` - The bar.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the bar's ID, and the
    ///   segment's position.
    fn on_segment_activate<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static;

    /// Registers a callback that runs each time an item is chosen from a separator's menu.
    ///
    /// # Arguments
    ///
    /// * `id` - The bar.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the bar's ID, the
    ///   level, and the item's position in that level's list.
    fn on_sibling_choose<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize, usize) + 'static;
}

impl<S: 'static> BreadcrumbBarCallbacks<S> for Engine<S> {
    /// See [`BreadcrumbBarCallbacks::on_segment_activate`].
    ///
    /// # Arguments
    ///
    /// * `id` - The bar.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the bar's ID, and the
    ///   segment's position.
    fn on_segment_activate<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static,
    {
        self.on_custom::<SegmentActivated, _>(move |state, ui, _source, activated| {
            if activated.id == id {
                callback(state, ui, id, activated.index);
            }
        });
    }

    /// See [`BreadcrumbBarCallbacks::on_sibling_choose`].
    ///
    /// # Arguments
    ///
    /// * `id` - The bar.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the bar's ID, the
    ///   level, and the item's position.
    fn on_sibling_choose<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize, usize) + 'static,
    {
        self.on_custom::<SiblingChosen, _>(move |state, ui, _source, chosen| {
            if chosen.id == id {
                callback(state, ui, id, chosen.level, chosen.item);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns what a layout shows, without the rectangles.
    fn shown(layout: &CrumbLayout) -> Vec<Crumb> {
        layout.crumbs.iter().map(|(crumb, _)| *crumb).collect()
    }

    #[test]
    fn a_path_that_fits_is_laid_out_as_in_the_mockup() {
        let layout = arrange(&[84, 47], size(400, 24));

        assert_eq!(layout.hidden, 0);
        assert_eq!(
            layout.crumbs,
            vec![
                (Crumb::Segment(0), Rect::new(0, 0, 96, 24)),
                (Crumb::Separator(1), Rect::new(96, 0, 14, 24)),
                (Crumb::Segment(1), Rect::new(110, 0, 59, 24)),
            ]
        );
    }

    #[test]
    fn only_as_many_leading_segments_collapse_as_needed() {
        // Each segment is 52 wide: all four need 250, the last three after "…" need 224.
        let layout = arrange(&[40; 4], size(230, 24));

        assert_eq!(layout.hidden, 1);
        assert_eq!(layout.crumbs[0].0, Crumb::Overflow);
        assert_eq!(layout.rect_of(Crumb::Segment(1)).map(|r| r.x), Some(44));

        let narrower = arrange(&[40; 4], size(170, 24));

        assert_eq!(
            shown(&narrower),
            vec![
                Crumb::Overflow,
                Crumb::Separator(2),
                Crumb::Segment(2),
                Crumb::Separator(3),
                Crumb::Segment(3),
            ]
        );
    }

    #[test]
    fn the_last_segment_is_shortened_rather_than_hidden() {
        let layout = arrange(&[40, 300], size(200, 24));

        assert_eq!(layout.hidden, 1);
        assert_eq!(
            layout.rect_of(Crumb::Segment(1)),
            Some(Rect::new(44, 0, 156, 24))
        );
        assert_eq!(
            arrange(&[300], size(200, 24)).rect_of(Crumb::Segment(0)),
            Some(Rect::new(0, 0, 200, 24))
        );
    }

    #[test]
    fn a_taller_bar_centers_the_path_and_an_empty_path_shows_nothing() {
        assert_eq!(
            arrange(&[10], size(100, 40)).crumbs[0].1,
            Rect::new(0, 8, 22, 24)
        );
        assert_eq!(arrange(&[], size(100, 24)), CrumbLayout::default());
    }

    #[test]
    fn hits_find_the_crumb_under_a_point() {
        let layout = arrange(&[40, 40], size(200, 24));

        assert_eq!(layout.hit(point(0, 0)), Some(Crumb::Segment(0)));
        assert_eq!(layout.hit(point(52, 12)), Some(Crumb::Separator(1)));
        assert_eq!(layout.hit(point(66, 23)), Some(Crumb::Segment(1)));
        assert_eq!(layout.hit(point(150, 12)), None);
        assert_eq!(layout.hit(point(10, 24)), None);
    }

    #[test]
    fn replacing_the_path_forgets_the_siblings_and_moves_the_cursor() {
        let mut bar = BreadcrumbBar::new(["a", "b"]).siblings(1, ["b", "c"]);

        bar.set_siblings(5, ["ignored"]);
        assert_eq!(bar.get_siblings(1), ["b", "c"]);
        assert!(bar.get_siblings(5).is_empty());

        bar.set_segments(["a", "b", "c"]);
        assert!(bar.get_siblings(1).is_empty());
        assert_eq!(bar.cursor(), Crumb::Segment(2));
        assert_eq!(bar.accessibility().name, "Path a / b / c");
        assert_eq!(bar.accessibility().value.as_deref(), Some("c"));
    }
}
