// Pagination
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

//! # Pagination
//!
//! A [`Pagination`] moves through results shown a page at a time, such as the rows of a query or
//! the hits of a search: previous and next buttons, the first and last pages, the neighbors of the
//! current page, and `…` for the pages left out.  The current page is inverted.
//!
//! ```text
//!   [‹] [1]  …  [4] [▓5▓] [6]  …  [20] [›]   Rows per page: [25]
//! ```
//!
//! Seven pages or fewer are all shown.  With more, there are always seven places between the
//! arrows, so the buttons don't move about under the pointer.
//!
//! The pagination holds only numbers: show the rows of a page when it says the page changed.
//! With [`Pagination::rows_per_page`] it also has a [`TextField`] (the `rows` part) for the size
//! of a page.  Work out the number of pages again when that changes, with
//! [`Pagination::set_pages`].
//!
//! # Mouse and keyboard
//!
//! | Input | What it does |
//! |---|---|
//! | Click a button | shows that page, or the previous or next one |
//! | Left, Up / Right, Down | moves to the previous / next button (Left and Right swap right to left) |
//! | Home / End | moves to the first / last page's button |
//! | Space, Return | chooses the button the outline is on |
//! | Return, or leaving the field | takes the rows per page typed |
//!
//! # Events
//!
//! Choosing a page posts [`PageChanged`]; changing the rows per page posts [`PageSizeChanged`].
//! Both also emit the engine's `ValueChanged`.  Register callbacks with
//! [`PaginationCallbacks`].  Changing the pagination from code emits nothing.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::pagination::{Pagination, PaginationCallbacks};
//!
//! let mut engine: Engine<u32> = Engine::new(size(640, 200), 30);
//! let pager = engine.add_widget(Pagination::new(20).rows_per_page(25).at(20, 20));
//!
//! engine.on_page_change(pager, |shown, _ui, _id, page| *shown = page);
//! engine.on_page_size_change(pager, |_shown, ui, id, rows| {
//!     if let Some(pager) = ui.widgets().get_as_mut::<Pagination>(id) {
//!         pager.set_pages(500u32.div_ceil(rows));
//!     }
//! });
//! ```

use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{
    EngineEvent, Event, EventCtx, EventKind, EventMask, EventPhase, EventTarget, Propagation,
};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::layout::direction::mirror;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{Property, core_properties, set_core_property, track};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::text_field::TextField;
use pushrod_widgets::text_field::validate::IntegerValidator;

/// The name of the rows-per-page field among the parts.
const ROWS_PART: &str = "rows";

/// The label before the rows-per-page field.
const LABEL: &str = "Rows per page:";

/// The height of the buttons and of a new pagination, as in the mockup.
const HEIGHT: u32 = 26;

/// The narrowest a button is, as in the mockup.
const CELL: u32 = 28;

/// The space between buttons.
const GAP: u32 = 4;

/// The space the label and field add to the right of the last button.
const ROWS_WIDTH: u32 = 160;

/// Where the label starts, after the last button.
const LABEL_LEFT: u32 = 16;

/// The width of the label's area.
const LABEL_WIDTH: u32 = 96;

/// Where the field starts, after the last button.  Its box is drawn 2 pixels inside it, leaving
/// room for the focus ring.
const FIELD_LEFT: u32 = 112;

/// The width of the field.
const FIELD_WIDTH: u32 = 48;

/// The most rows per page that can be typed.
const MAX_ROWS: u32 = 100_000;

/// The most pages shown without leaving any out, and the places between the arrows.
const PLACES: u32 = 7;

/// The font size of the buttons.
const TEXT_SIZE: u16 = 13;

/// The font size of the label.
const LABEL_SIZE: u16 = 12;

/// The color of the label.
const DARK: Color = Color::RGBA(90, 90, 90, 255);

/// The properties a form file can give a pagination; `pages` comes before `page`, which it limits.
pub(crate) const PROPERTY_NAMES: [&str; 3] = ["pages", "page", "rows_per_page"];

/// The events a pagination emits, for the registry.
pub(crate) const PAGINATION_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "ValueChanged",
        "The user chose a page or changed the rows per page.",
        EventKind::ValueChanged,
        &[PayloadField::new("id", "WidgetId")],
    )
    .with_callback("on_value_change"),
    EventInfo::new(
        "PageChanged",
        "The user chose a page.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("page", "u32"),
        ],
    )
    .default_event()
    .with_callback("on_page_change"),
    EventInfo::new(
        "PageSizeChanged",
        "The user changed the rows per page.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("rows", "u32"),
        ],
    )
    .with_callback("on_page_size_change"),
];

/// Payload of the custom event posted when the user chooses a page.  Receive it with
/// [`PaginationCallbacks::on_page_change`], or with `Engine::on_custom::<PageChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageChanged {
    /// The pagination.
    pub id: WidgetId,
    /// The page chosen, from 1.
    pub page: u32,
}

/// Payload of the custom event posted when the user changes the rows per page.  Receive it with
/// [`PaginationCallbacks::on_page_size_change`], or with
/// `Engine::on_custom::<PageSizeChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageSizeChanged {
    /// The pagination.
    pub id: WidgetId,
    /// The rows now wanted on a page, at least 1.
    pub rows: u32,
}

/// Registers pagination callbacks, which get the page or the rows, on an [`Engine`].
pub trait PaginationCallbacks<S> {
    /// Registers a callback that runs each time the user chooses another page.
    ///
    /// # Arguments
    ///
    /// * `id` - The pagination.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the pagination's ID,
    ///   and the page, from 1.
    fn on_page_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, u32) + 'static;

    /// Registers a callback that runs each time the user changes the rows per page.
    ///
    /// # Arguments
    ///
    /// * `id` - The pagination.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the pagination's ID,
    ///   and the rows per page.
    fn on_page_size_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, u32) + 'static;
}

impl<S: 'static> PaginationCallbacks<S> for Engine<S> {
    /// See [`PaginationCallbacks::on_page_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The pagination.
    /// * `callback` - The callback.
    fn on_page_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, u32) + 'static,
    {
        self.on_custom::<PageChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.page);
            }
        });
    }

    /// See [`PaginationCallbacks::on_page_size_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The pagination.
    /// * `callback` - The callback.
    fn on_page_size_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, u32) + 'static,
    {
        self.on_custom::<PageSizeChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.rows);
            }
        });
    }
}

/// One place in the row of buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    /// The previous-page button.
    Previous,
    /// A page's button.
    Page(u32),
    /// The `…` standing for pages left out.
    Gap,
    /// The next-page button.
    Next,
}

/// Previous and next buttons, page numbers, and an optional rows-per-page field.  See the
/// [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::pagination::Pagination;
///
/// let pager = Pagination::new(20).page(5);
///
/// assert_eq!((pager.get_page(), pager.get_pages()), (5, 20));
/// ```
#[derive(Debug)]
pub struct Pagination {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The rows-per-page field, hidden without one.
    parts: PartList,
    /// The current page, from 1.
    page: u32,
    /// How many pages there are, at least 1.
    pages: u32,
    /// The rows per page; `None` for no field.
    rows: Option<u32>,
    /// The button the keyboard outline was last put on.
    cursor: Option<Item>,
    /// The button the left button went down on, until it is released.
    pressed: Option<Item>,
    /// Whether the pointer is still over that button.
    pressed_inside: bool,
    /// Whether the user finished with the field since the parts were last synced.
    typed: bool,
    /// Whether the field must be written again from the rows.
    stale: bool,
}

impl Pagination {
    /// Creates a pagination on page 1 at the upper left-hand corner of its parent, 26 pixels high
    /// and wide enough for its buttons, with no rows-per-page field.
    ///
    /// # Arguments
    ///
    /// * `pages` - How many pages there are; 0 is taken as 1.
    ///
    /// # Returns
    ///
    /// The new pagination.
    pub fn new(pages: u32) -> Self {
        let pages = pages.max(1);
        let mut core = WidgetCore::new(point(0, 0), size(width_for(pages, false), HEIGHT));

        core.set_event_mask(
            EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::KEYBOARD
                | EventMask::ENGINE,
        );

        let mut pagination = Self {
            core,
            parts: PartList::new(),
            page: 1,
            pages,
            rows: None,
            cursor: None,
            pressed: None,
            pressed_inside: false,
            typed: false,
            stale: true,
        };

        pagination.set_color(Color::RGBA(0, 0, 0, 0));
        pagination.set_behavior(Behavior::FOCUSABLE);
        pagination
    }

    /// Sets the page to start on.
    ///
    /// # Arguments
    ///
    /// * `page` - The page, from 1; held to the pages there are.
    ///
    /// # Returns
    ///
    /// The pagination, for chaining.
    #[must_use]
    pub fn page(mut self, page: u32) -> Self {
        self.set_page(page);
        self
    }

    /// Adds the rows-per-page field, and widens a pagination of the default size to hold it.
    ///
    /// # Arguments
    ///
    /// * `rows` - The rows per page it starts with, 1 to 100,000; 0 for no field.
    ///
    /// # Returns
    ///
    /// The pagination, for chaining.
    #[must_use]
    pub fn rows_per_page(mut self, rows: u32) -> Self {
        self.set_rows_per_page(rows);
        self
    }

    /// Sets the upper left-hand corner, relative to the parent.
    ///
    /// # Arguments
    ///
    /// * `x` - Horizontal position in pixels.
    /// * `y` - Vertical position in pixels.
    ///
    /// # Returns
    ///
    /// The pagination, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The pagination, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Returns the current page.
    ///
    /// # Returns
    ///
    /// The page, from 1.
    pub fn get_page(&self) -> u32 {
        self.page
    }

    /// Returns how many pages there are.
    ///
    /// # Returns
    ///
    /// The number of pages, at least 1.
    pub fn get_pages(&self) -> u32 {
        self.pages
    }

    /// Returns the rows per page.
    ///
    /// # Returns
    ///
    /// The rows, or `None` without a rows-per-page field.
    pub fn get_rows_per_page(&self) -> Option<u32> {
        self.rows
    }

    /// Shows another page.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `page` - The page, from 1; held to the pages there are.
    pub fn set_page(&mut self, page: u32) {
        let page = page.clamp(1, self.pages);

        if page != self.page {
            self.page = page;
            self.cursor = None;
            self.set_invalidated(true);
        }
    }

    /// Sets how many pages there are, keeping the current page among them.  A pagination of the
    /// default size is resized to its buttons.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `pages` - The number of pages; 0 is taken as 1.
    pub fn set_pages(&mut self, pages: u32) {
        let width = self.default_width();

        self.pages = pages.max(1);
        self.page = self.page.min(self.pages);
        self.pressed = None;
        self.resize_from(width);
    }

    /// Sets the rows per page, showing or removing the field.  A pagination of the default size
    /// is resized to match.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `rows` - The rows per page, 1 to 100,000; 0 for no field.
    pub fn set_rows_per_page(&mut self, rows: u32) {
        let width = self.default_width();

        self.rows = (rows > 0).then(|| rows.min(MAX_ROWS));
        // What was typed before this no longer counts.
        self.typed = false;
        self.stale = true;
        self.resize_from(width);
    }

    /// Returns the width a new pagination like this one would have.
    fn default_width(&self) -> u32 {
        width_for(self.pages, self.rows.is_some())
    }

    /// Follows a change to what is shown: a width still the default one for `before` changes with
    /// it, and the parts and pixels are brought up to date.
    fn resize_from(&mut self, before: u32) {
        let current = self.get_size();

        if current.w == before {
            self.set_size(size(self.default_width(), current.h));
        }

        self.request_layout();
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Returns the buttons and gaps shown, in page order.
    fn items(&self) -> Vec<Item> {
        let (page, pages) = (self.page, self.pages);
        let mut items = vec![Item::Previous];

        if pages <= PLACES {
            items.extend((1..=pages).map(Item::Page));
        } else if page <= 4 {
            items.extend((1..=5).map(Item::Page));
            items.extend([Item::Gap, Item::Page(pages)]);
        } else if page >= pages - 3 {
            items.extend([Item::Page(1), Item::Gap]);
            items.extend((pages - 4..=pages).map(Item::Page));
        } else {
            items.extend([Item::Page(1), Item::Gap]);
            items.extend((page - 1..=page + 1).map(Item::Page));
            items.extend([Item::Gap, Item::Page(pages)]);
        }

        items.push(Item::Next);
        items
    }

    /// Returns the width of one button, wide enough for the largest page number.
    fn cell_width(&self) -> u32 {
        cell_for(self.pages)
    }

    /// Returns each item with its rectangle, mirrored right to left.
    fn places(&self) -> Vec<(Item, Rect)> {
        let cell = self.cell_width();
        let height = self.get_size().h;

        self.items()
            .into_iter()
            .zip(0u32..)
            .map(|(item, n)| {
                let rect = Rect::new((n * (cell + GAP)) as i32, 0, cell, height);

                (item, self.mirrored(rect))
            })
            .collect()
    }

    /// Returns a rectangle flipped within the widget when it reads right to left.
    fn mirrored(&self, rect: Rect) -> Rect {
        if self.is_rtl() {
            mirror(rect, self.get_size().w)
        } else {
            rect
        }
    }

    /// Returns where the buttons end, from the leading edge.
    fn buttons_width(&self) -> u32 {
        width_for(self.pages, false)
    }

    /// Returns the page a button leads to, or `None` for a gap or an arrow with nowhere to go.
    fn target(&self, item: Item) -> Option<u32> {
        match item {
            Item::Previous => (self.page > 1).then(|| self.page - 1),
            Item::Page(page) => Some(page),
            Item::Gap => None,
            Item::Next => (self.page < self.pages).then(|| self.page + 1),
        }
    }

    /// Returns the button under a point that can be chosen.
    fn item_at(&self, at: Point) -> Option<Item> {
        self.places()
            .into_iter()
            .find(|(_, r)| {
                at.x >= r.x && at.x < r.x + r.w as i32 && at.y >= r.y && at.y < r.y + r.h as i32
            })
            .map(|(item, _)| item)
            .filter(|&item| self.target(item).is_some())
    }

    /// Returns the button the keyboard is on: where it was last put while that can still be
    /// chosen, else the current page's.
    fn cursor(&self) -> Item {
        let items = self.items();

        self.cursor
            .filter(|&item| items.contains(&item) && self.target(item).is_some())
            .unwrap_or(Item::Page(self.page))
    }

    /// Moves the keyboard outline to the next button in a direction, wrapping around.
    fn step(&mut self, forward: bool) {
        let buttons: Vec<Item> = self
            .items()
            .into_iter()
            .filter(|&item| self.target(item).is_some())
            .collect();
        let from = buttons.iter().position(|&item| item == self.cursor());
        let count = buttons.len();
        let by = if forward { 1 } else { count - 1 };

        self.put_cursor(buttons[(from.unwrap_or(0) + by) % count]);
    }

    /// Puts the keyboard outline on a button.
    fn put_cursor(&mut self, item: Item) {
        self.cursor = Some(item);
        self.set_invalidated(true);
    }

    /// Goes to the page a button leads to, for the user, and reports it.
    fn choose(&mut self, item: Item, ctx: &mut EventCtx) {
        let Some(page) = self.target(item).filter(|&page| page != self.page) else {
            return;
        };
        let id = self.get_id();

        self.page = page;
        self.cursor = Some(item);
        self.set_invalidated(true);
        ctx.emit(Event::ValueChanged { id });
        ctx.post(EventTarget::ApplicationOnly, PageChanged { id, page });
    }

    /// Handles a key at the pagination itself.
    fn key(&mut self, key: Key, ctx: &mut EventCtx) -> Propagation {
        match key {
            Key::Left => self.step(self.is_rtl()),
            Key::Right => self.step(!self.is_rtl()),
            Key::Up => self.step(false),
            Key::Down => self.step(true),
            Key::Home => self.put_cursor(Item::Page(1)),
            Key::End => self.put_cursor(Item::Page(self.pages)),
            Key::Char(' ') | Key::Return | Key::KpEnter => self.choose(self.cursor(), ctx),
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }

    /// Takes the rows the user typed, and reports them if they are others.  Anything that isn't
    /// at least 1 is replaced by the rows there were.
    fn read_field(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, field: WidgetId) {
        let Some(text) = cache.get_as::<TextField>(field).map(TextField::text) else {
            return;
        };
        // The validator lets through only digits and the locale's grouping separators.
        let digits: String = text.chars().filter(char::is_ascii_digit).collect();
        let typed = digits.parse::<u32>().ok().filter(|&rows| rows > 0);
        let changed = typed
            .map(|rows| rows.min(MAX_ROWS))
            .filter(|&rows| self.rows != Some(rows));

        if let Some(rows) = changed {
            let id = self.get_id();

            self.rows = Some(rows);
            ctx.emit(Event::ValueChanged { id });
            ctx.post(EventTarget::ApplicationOnly, PageSizeChanged { id, rows });
        }

        // Write it back as it is taken: a refused or over-long number is replaced.
        self.stale = true;
    }

    /// Draws one button or gap.
    fn paint_item(&self, p: &mut dyn Painter, item: Item, rect: Rect) {
        let appearance = self.style();
        let font = appearance.font.as_ref().map_or_else(
            || Font::default().with_size(TEXT_SIZE),
            |style| style.font.clone(),
        );
        let ink = appearance.foreground.unwrap_or(Color::BLACK);
        let label = match item {
            Item::Previous if self.is_rtl() => "›".to_string(),
            Item::Next if self.is_rtl() => "‹".to_string(),
            Item::Previous => "‹".to_string(),
            Item::Next => "›".to_string(),
            Item::Page(page) => page.to_string(),
            Item::Gap => "…".to_string(),
        };
        let gap = item == Item::Gap;
        let inverted = self.is_inverted(item);
        let (fill, text) =
            paint::pressed_colors(inverted, appearance.background.unwrap_or(Color::WHITE), ink);

        if !gap {
            p.fill_rect(rect, fill);
        }

        paint::text(
            p,
            rect,
            &TextStyle::new(font, ink, TextJustify::Center),
            if gap { ink } else { text },
            &label,
            Truncate::End,
        );

        if !gap {
            paint::border_rect(
                p,
                rect,
                appearance.border_color.unwrap_or(Color::BLACK),
                appearance.border_width.unwrap_or(1),
            );
        }
    }

    /// Returns whether a button is drawn inverted: the current page's, or one held down.
    fn is_inverted(&self, item: Item) -> bool {
        item == Item::Page(self.page) || (self.pressed == Some(item) && self.pressed_inside)
    }
}

/// Returns the width of a button that holds the numbers of so many pages.
fn cell_for(pages: u32) -> u32 {
    let digits = pages.checked_ilog10().unwrap_or(0) + 1;

    CELL.max(digits * 7 + 12)
}

/// Returns the width of the buttons for so many pages, and of the rows-per-page field with them.
fn width_for(pages: u32, rows: bool) -> u32 {
    let places = pages.clamp(1, PLACES) + 2;
    let buttons = places * (cell_for(pages) + GAP) - GAP;

    buttons + if rows { ROWS_WIDTH } else { 0 }
}

impl Widget for Pagination {
    /// Returns the widget's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the widget's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the widget and, before the next frame, its field.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `true` to enable it, `false` to disable it.
    fn set_enabled(&mut self, enabled: bool) {
        let mut state = self.state();

        state.set(VisualState::DISABLED, !enabled);
        self.set_state(state);
        self.request_arrange_parts();
    }

    /// Lists the core properties, `pages`, `page`, and `rows_per_page`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.extend([
            Property::int("pages", i64::from(self.pages)),
            Property::int("page", i64::from(self.page)),
            Property::int("rows_per_page", i64::from(self.rows.unwrap_or(0))),
        ]);
        list
    }

    /// Sets a property by name.  A `rows_per_page` of 0 removes the field.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`] if there is no such property or the value is the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        if !PROPERTY_NAMES.contains(&name) {
            return set_core_property(self, name, value);
        }

        let PropertyValue::Int(number) = *value else {
            return Err(Error::property(name, "must be a whole number"));
        };
        let number = number.clamp(0, i64::from(u32::MAX)) as u32;

        match name {
            "pages" => track(self, |w| w.set_pages(number)),
            "page" => track(self, |w| w.set_page(number)),
            _ => track(self, |w| w.set_rows_per_page(number)),
        }
    }

    /// Describes the pagination to a screen reader: the page, and while focused the button the
    /// keyboard is on.
    ///
    /// # Returns
    ///
    /// The role and value.
    fn accessibility(&self) -> AccessInfo {
        let mut value = format!("Page {} of {}", self.page, self.pages);

        if self.state().contains(VisualState::FOCUSED) {
            match self.cursor() {
                Item::Previous => value.push_str(", on Previous page"),
                Item::Next => value.push_str(", on Next page"),
                Item::Page(page) if page != self.page => {
                    value.push_str(&format!(", on page {page}"));
                }
                Item::Page(_) | Item::Gap => {}
            }
        }

        AccessInfo::of(self, Role::Group)
            .with_value(value)
            .with_actions(AccessActions::FOCUS)
    }

    /// Returns where the focus outline goes: inside the button the keyboard is on.
    ///
    /// # Returns
    ///
    /// The outline, or `None` when the button is too small for one.
    fn focus_rect(&self) -> Option<Rect> {
        let cursor = self.cursor();
        let (_, rect) = self
            .places()
            .into_iter()
            .find(|&(item, _)| item == cursor)?;

        (rect.w > 4 && rect.h > 4)
            .then(|| Rect::new(rect.x + 2, rect.y + 2, rect.w - 4, rect.h - 4))
    }

    /// Returns whether the focus outline is on an inverted button, so it must be white.
    ///
    /// # Returns
    ///
    /// `true` if the button under the outline is drawn inverted.
    fn focus_on_dark(&self) -> bool {
        self.is_inverted(self.cursor())
    }

    /// Draws the buttons, the gaps, and the field's label.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the widget.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();

        if self.get_color().a == 0 {
            p.erase_rect(Rect::new(0, 0, bounds.w, bounds.h));
        } else {
            paint::fill(p, self.get_color());
        }

        for (item, rect) in self.places() {
            self.paint_item(p, item, rect);
        }

        if self.rows.is_some() {
            let area = self.mirrored(Rect::new(
                (self.buttons_width() + LABEL_LEFT) as i32,
                0,
                LABEL_WIDTH,
                bounds.h,
            ));
            let justify = if self.is_rtl() {
                TextJustify::Right
            } else {
                TextJustify::Left
            };
            let style = self.style();
            let font = style.font.as_ref().map_or_else(
                || Font::default().with_size(LABEL_SIZE),
                |style| style.font.clone(),
            );
            let ink = style.foreground.unwrap_or(DARK);

            paint::text(
                p,
                area,
                &TextStyle::new(font, ink, justify),
                ink,
                LABEL,
                Truncate::End,
            );
        }
    }

    /// Chooses a button clicked, and moves and chooses with the keyboard.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Posts the events and gives the widget's window position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what the pagination handled.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let origin = ctx.origin();
        let local = |at: Point| point(at.x - origin.x, at.y - origin.y);

        match event {
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } if self.is_enabled() => {
                let Some(item) = self.item_at(local(*position)) else {
                    return Propagation::Continue;
                };

                self.cursor = Some(item);
                self.pressed = Some(item);
                self.pressed_inside = true;
                self.set_invalidated(true);
                Propagation::Stop
            }
            Event::PointerMoved { position, .. } => {
                if let Some(pressed) = self.pressed {
                    let inside = self.item_at(local(*position)) == Some(pressed);

                    if inside != self.pressed_inside {
                        self.pressed_inside = inside;
                        self.set_invalidated(true);
                    }
                }

                Propagation::Continue
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                position,
                ..
            } => {
                let Some(pressed) = self.pressed.take() else {
                    return Propagation::Continue;
                };

                self.pressed_inside = false;
                self.set_invalidated(true);

                if self.is_enabled() && self.item_at(local(*position)) == Some(pressed) {
                    self.choose(pressed, ctx);
                }

                Propagation::Stop
            }
            Event::KeyPressed { key, modifiers, .. }
                if ctx.phase() == EventPhase::Target
                    && self.is_enabled()
                    && !self.state().contains(VisualState::DISABLED)
                    && !modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) =>
            {
                self.key(*key, ctx)
            }
            // The field's own `EditingFinished` for a lost focus does not reach its composite.
            Event::Engine(EngineEvent::FocusChanged { old: Some(old), .. })
                if self.parts.get(ROWS_PART) == Some(*old)
                    && self.is_enabled()
                    && self.rows.is_some() =>
            {
                self.typed = true;
                self.request_arrange_parts();
                Propagation::Continue
            }
            _ => Propagation::Continue,
        }
    }

    /// Returns the widget as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the widget as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for Pagination {
    /// Creates the rows-per-page field.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the part.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut field =
            TextField::new().with_validator(IntegerValidator::new(1, i64::from(MAX_ROWS)));

        field.set_hidden(self.rows.is_none());
        parts.add(ROWS_PART, field);
    }

    /// Returns the widget's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the widget's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Places the field after its label.
    ///
    /// # Returns
    ///
    /// The field and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let rect = Rect::new(
            (self.buttons_width() + FIELD_LEFT) as i32,
            0,
            FIELD_WIDTH,
            self.get_size().h,
        );

        self.parts
            .get(ROWS_PART)
            .map(|id| (id, self.mirrored(rect)))
            .into_iter()
            .collect()
    }

    /// Notes that the user finished typing in the field.
    ///
    /// # Arguments
    ///
    /// * `_part` - The field.
    /// * `event` - The event.
    /// * `_ctx` - Unused: the rows are announced when the parts are synced.
    fn handle_part_event(&mut self, _part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if matches!(event, Event::EditingFinished { .. })
            && self.is_enabled()
            && self.rows.is_some()
        {
            self.typed = true;
            self.request_arrange_parts();
        }
    }

    /// Takes what was typed, then shows, enables, and writes the field as the pagination is.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the field.
    /// * `ctx` - Emits `ValueChanged` and posts [`PageSizeChanged`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let Some(id) = self.parts.get(ROWS_PART) else {
            return;
        };

        if std::mem::take(&mut self.typed) {
            self.read_field(cache, ctx, id);
        }

        let enabled = self.is_enabled();
        let Some(field) = cache.get_as_mut::<TextField>(id) else {
            return;
        };
        let mut state = field.state();

        state.set(VisualState::DISABLED, !enabled);

        if state != field.state() {
            field.set_state(state);
        }

        if field.is_hidden() != self.rows.is_none() {
            field.set_hidden(self.rows.is_none());
        }

        if std::mem::take(&mut self.stale)
            && let Some(rows) = self.rows
        {
            field.set_text(&rows.to_string());
            field.set_invalidated(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the buttons of a page as text, `<` and `>` for the arrows.
    fn shown(page: u32, pages: u32) -> String {
        Pagination::new(pages)
            .page(page)
            .items()
            .into_iter()
            .map(|item| match item {
                Item::Previous => "<".to_string(),
                Item::Next => ">".to_string(),
                Item::Page(page) => page.to_string(),
                Item::Gap => "..".to_string(),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn the_start_middle_and_end_show_the_right_numbers() {
        assert_eq!(shown(1, 20), "< 1 2 3 4 5 .. 20 >");
        assert_eq!(shown(4, 20), "< 1 2 3 4 5 .. 20 >");
        assert_eq!(shown(5, 20), "< 1 .. 4 5 6 .. 20 >");
        assert_eq!(shown(16, 20), "< 1 .. 15 16 17 .. 20 >");
        assert_eq!(shown(17, 20), "< 1 .. 16 17 18 19 20 >");
        assert_eq!(shown(20, 20), "< 1 .. 16 17 18 19 20 >");
    }

    #[test]
    fn few_pages_are_all_shown_and_extremes_are_safe() {
        assert_eq!(shown(1, 0), "< 1 >");
        assert_eq!(shown(3, 7), "< 1 2 3 4 5 6 7 >");
        assert_eq!(shown(8, 8), "< 1 .. 4 5 6 7 8 >");
        assert!(shown(u32::MAX, u32::MAX).ends_with("4294967295 >"));
    }

    #[test]
    fn the_default_size_follows_the_pages_and_the_field() {
        assert_eq!(Pagination::new(20).get_size(), size(284, 26));
        assert_eq!(
            Pagination::new(20).rows_per_page(25).get_size(),
            size(444, 26)
        );

        let mut pager = Pagination::new(20);

        pager.set_pages(2);
        assert_eq!(pager.get_size(), size(124, 26));

        let mut sized = Pagination::new(20).size(500, 30);

        sized.set_pages(2);
        assert_eq!(sized.get_size(), size(500, 30));
    }

    #[test]
    fn the_outline_skips_gaps_and_dead_arrows_and_wraps() {
        let mut pager = Pagination::new(20);

        assert_eq!(pager.cursor(), Item::Page(1));
        pager.step(false);
        // Previous is dead on page 1, so this wraps to Next.
        assert_eq!(pager.cursor(), Item::Next);
        pager.step(false);
        assert_eq!(pager.cursor(), Item::Page(20));
        pager.step(false);
        assert_eq!(pager.cursor(), Item::Page(5));
    }

    #[test]
    fn forms_read_and_write_its_properties() {
        let mut pager = Pagination::new(1);

        for (name, value) in [("pages", 20), ("page", 5), ("rows_per_page", 50)] {
            assert!(
                pager
                    .set_property(name, &PropertyValue::Int(value))
                    .unwrap(),
                "{name}"
            );
        }

        assert_eq!((pager.get_page(), pager.get_pages()), (5, 20));
        assert_eq!(pager.get_rows_per_page(), Some(50));
        assert!(
            pager
                .set_property("rows_per_page", &PropertyValue::Int(0))
                .unwrap()
        );
        assert_eq!(pager.get_rows_per_page(), None);
        assert!(
            pager
                .set_property("page", &PropertyValue::Bool(true))
                .is_err()
        );
    }
}
