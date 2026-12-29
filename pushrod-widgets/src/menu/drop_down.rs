// Pushrod Widgets
// Drop-down menu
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

//! The drop-down [`Menu`]: a column of [`MenuItem`]s shown in the overlay layer.

use super::{ITEM_LIST, MenuItem, MenuItemKind, SUBMENU_LIST, choose_item, logical_key};
use crate::theme::theme;
use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::composite::{Composite, PartList, PartsBuilder, TypedParts};
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter};
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};

/// The width of the menu's border.
const BORDER: u32 = 1;

/// The space between the border and the first and last items.
const V_PADDING: u32 = 2;

/// The least width of a menu's items.
const MIN_WIDTH: u32 = 80;

/// A [`Menu`]'s parts by role.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MenuParts {
    /// The items, top to bottom, separators included.
    pub items: Vec<WidgetId>,
    /// The submenus, in the order they were added.  [`MenuItem::submenu_id`] tells which item
    /// opens which.
    pub submenus: Vec<WidgetId>,
}

/// What the menu knows about one of its items, refreshed each time its parts are synced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Row {
    /// The item's ID.
    id: WidgetId,
    /// The item's height.
    height: u32,
    /// Whether the item can be highlighted and chosen.
    selectable: bool,
    /// The submenu the item opens, if any.
    submenu: Option<WidgetId>,
    /// The item's mnemonic, lowercased.
    mnemonic: Option<char>,
}

/// Something that happened to the menu, applied the next time its parts are synced (when the
/// menu can reach its items through the cache).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Request {
    /// The pointer is on an item.
    Hover(WidgetId),
    /// The pointer left an item.
    Unhover(WidgetId),
    /// The mouse button was released at a point, relative to the menu.
    Release(Point),
    /// A key was pressed while the menu was the top one.
    Key(Key),
    /// Highlight the first item that can be chosen (the menu was opened with the keyboard).
    First,
}

/// A drop-down menu: a column of [`MenuItem`]s, hidden until it is opened.
///
/// A `Menu` is a [`Composite`]: each item is a part (`"item:0"`, `"item:1"`, ...) with its own
/// ID, text, font, and color, and each submenu is a part too (`"submenu:0"`, ...).  The menu
/// sizes itself to its items.  It is opened by the [`MenuBar`](super::MenuBar) it belongs to,
/// or by the item of the menu it is a submenu of, and is drawn in the overlay layer above every
/// other widget.
///
/// ```text
///   ┌──────────────────────────┐
///   │    New            Ctrl+N │
///   │    Open...        Ctrl+O │
///   │ ──────────────────────── │
///   │ ✓  Autosave              │
///   │    Recent              ▶ │
///   └──────────────────────────┘
/// ```
///
/// Build the items with [`Menu::item`] and [`Menu::separator`]; change them afterwards with
/// [`Menu::add_item`], [`Menu::insert_item`], [`Menu::remove_item`], and
/// [`Menu::add_separator`].
///
/// # Examples
///
/// ```rust
/// use pushrod::cache::WidgetCache;
/// use pushrod::geometry::size;
/// use pushrod::root_widget::RootWidget;
/// use pushrod_widgets::menu::{Menu, MenuItem};
///
/// let mut cache = WidgetCache::new();
/// cache.add(Box::new(RootWidget::new(size(400, 300))));
///
/// let menu = cache.add(Box::new(
///     Menu::new("_Edit")
///         .item(MenuItem::new("Cu_t").shortcut_text("Ctrl+X"))
///         .item(MenuItem::new("_Copy").shortcut_text("Ctrl+C")),
/// ));
///
/// let paste = Menu::add_item(&mut cache, menu, MenuItem::new("_Paste")).unwrap();
/// let items = cache.get_as::<Menu>(menu).unwrap().items();
///
/// assert_eq!(items.len(), 3);
/// assert_eq!(items[2], paste);
/// ```
#[derive(Debug)]
pub struct Menu {
    core: WidgetCore,
    parts: PartList,
    title: String,
    /// The items given to the builder, until the menu is added to a cache.
    pending: Vec<MenuItem>,
    requests: Vec<Request>,
    /// The highlighted item.
    active: Option<WidgetId>,
    rows: Vec<Row>,
    /// The width of the items, inside the border.
    width: u32,
    is_submenu: bool,
    /// The least width of the items, inside the border, set by the widget that opens the menu
    /// (a choice button makes its list as wide as itself).
    min_width: u32,
    /// The item chosen last, until the owner of the menu takes it with [`Menu::take_chosen`].
    chosen: Option<WidgetId>,
    /// Whether the menu moves itself to lie inside the window while open (a context menu).
    fit_window: bool,
}

impl Widget for Menu {
    /// Returns the menu's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the menu's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the menu to a screen reader.
    ///
    /// # Returns
    ///
    /// A group named by the menu's title.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group).with_name(&self.title)
    }

    /// Draws the menu's background and one-pixel border; the items draw themselves.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the menu.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();

        paint::fill(p, style.background.unwrap_or(self.get_color()));
        paint::border(
            p,
            self.get_size(),
            style.border_color.unwrap_or(theme().border),
            style.border_width.unwrap_or(BORDER as u8),
        );
    }

    /// Handles the keys pressed while the menu is the top open menu, and keeps presses on the
    /// menu's border from reaching the widgets behind it.
    ///
    /// Every key is kept from the rest of the window, except Left and Right when the menu has
    /// no use for them: those bubble to the menu bar, which switches menus.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the menu.
    /// * `_ctx` - Not used; the menu acts when its parts are synced.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events the menu handles.
    fn handle_event(&mut self, event: &Event, _ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::KeyPressed {
                id, key, modifiers, ..
            } if *id == self.get_id() => self.handle_key(*key, *modifiers),
            Event::PointerPressed { id, .. } | Event::PointerReleased { id, .. }
                if *id == self.get_id() =>
            {
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }

    /// Returns the menu as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the menu as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for Menu {
    /// Creates a part for each item given with [`Menu::item`] and [`Menu::separator`], and for
    /// each item's submenu.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut submenus = 0;

        for (i, mut item) in std::mem::take(&mut self.pending).into_iter().enumerate() {
            if let Some(submenu) = item.take_pending_submenu() {
                item.set_submenu_id(parts.add(format!("{SUBMENU_LIST}:{submenus}"), submenu));
                submenus += 1;
            }

            parts.add(format!("{ITEM_LIST}:{i}"), item);
        }
    }

    /// Returns the menu's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the menu's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Brings the menu up to date: sizes it to its items, applies what happened since the last
    /// time (hovering, a release, keys), highlights the active item, and hides the menu when it
    /// is not open.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Queues the events of a chosen item.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let id = self.get_id();

        self.refresh_rows(cache);

        for request in std::mem::take(&mut self.requests) {
            if cache.is_popup_open(id) {
                self.apply(cache, ctx, request);
            }
        }

        let open = cache.is_popup_open(id);

        if !open {
            self.active = None;
        } else if self.fit_window {
            self.fit_inside_window(cache);
        }

        // The cache hides a closed menu, but not while the menu is out of its slot being
        // synced; a menu is shown only while it is open.
        if self.is_hidden() == open {
            self.set_hidden(!open);
        }

        for row in &self.rows {
            if let Some(item) = cache.get_as_mut::<MenuItem>(row.id) {
                item.set_highlighted(open && self.active == Some(row.id));
            }
        }
    }

    /// Stacks the items from top to bottom inside the border, each as wide as the menu.
    /// Submenus are placed when they open.
    ///
    /// # Returns
    ///
    /// Each item and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let mut y = (BORDER + V_PADDING) as i32;

        self.rows
            .iter()
            .map(|row| {
                let rect = Rect::new(BORDER as i32, y, self.width, row.height);

                y += row.height as i32;
                (row.id, rect)
            })
            .collect()
    }

    /// Follows the pointer over the items: entering or pressing an item highlights it, leaving
    /// it removes the highlight, and releasing the left button chooses the item under it.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `ctx` - Gives the menu's position, to find the item under a release.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        if !self.parts.list(ITEM_LIST).contains(&part) {
            return;
        }

        let request = match event {
            Event::PointerEntered { .. } | Event::PointerPressed { .. } => Request::Hover(part),
            Event::PointerExited { .. } => Request::Unhover(part),
            Event::PointerReleased {
                button: MouseButton::Left,
                position,
                ..
            } => {
                let origin = ctx.origin();

                Request::Release(point(position.x - origin.x, position.y - origin.y))
            }
            _ => return,
        };

        self.requests.push(request);
        self.request_arrange_parts();
    }
}

impl TypedParts for Menu {
    type Parts = MenuParts;

    /// Returns the menu's parts by role.
    ///
    /// # Returns
    ///
    /// The item and submenu IDs; both are empty before the menu is added to a `WidgetCache`.
    fn typed_parts(&self) -> MenuParts {
        MenuParts {
            items: self.parts.list(ITEM_LIST),
            submenus: self.parts.list(SUBMENU_LIST),
        }
    }
}

impl Menu {
    /// Creates an empty menu.
    ///
    /// The menu is white with a one-pixel black border, and hidden until it is opened.
    ///
    /// # Arguments
    ///
    /// * `title` - The title shown in the menu bar; a `_` before a letter marks the mnemonic
    ///   that opens the menu.  A submenu's title is not shown.
    ///
    /// # Returns
    ///
    /// The new menu.
    pub fn new(title: impl Into<String>) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(MIN_WIDTH, ITEM_HEIGHT_EMPTY));

        core.set_event_mask(EventMask::KEYBOARD | EventMask::POINTER_BUTTONS);

        let mut menu = Self {
            core,
            parts: PartList::new(),
            title: title.into(),
            pending: Vec::new(),
            requests: Vec::new(),
            active: None,
            rows: Vec::new(),
            width: MIN_WIDTH,
            is_submenu: false,
            min_width: MIN_WIDTH,
            chosen: None,
            fit_window: false,
        };

        menu.set_color(theme().background);
        menu.set_behavior(Behavior::OVERLAY);
        menu.set_hidden(true);
        menu
    }

    /// Adds an item at the end of the menu.
    ///
    /// # Arguments
    ///
    /// * `item` - The item.
    ///
    /// # Returns
    ///
    /// The menu, for chaining.
    #[must_use]
    pub fn item(mut self, item: MenuItem) -> Self {
        self.pending.push(item);
        self
    }

    /// Adds a separator at the end of the menu.
    ///
    /// # Returns
    ///
    /// The menu, for chaining.
    #[must_use]
    pub fn separator(self) -> Self {
        self.item(MenuItem::separator())
    }

    /// Marks the menu as a submenu: Left closes it.
    ///
    /// # Returns
    ///
    /// The menu.
    pub(crate) fn into_submenu(mut self) -> Self {
        self.is_submenu = true;
        self
    }

    /// Returns the menu's title.
    ///
    /// # Returns
    ///
    /// The title given to [`Menu::new`], with its mnemonic marker.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns the menu's items.
    ///
    /// # Returns
    ///
    /// The IDs of the [`MenuItem`]s, top to bottom, separators included; empty before the menu
    /// is added to a `WidgetCache`.
    pub fn items(&self) -> Vec<WidgetId> {
        self.parts.list(ITEM_LIST)
    }

    /// Returns the highlighted item.
    ///
    /// # Returns
    ///
    /// The ID of the item under the pointer or chosen with the arrow keys; `None` while the
    /// menu is closed or no item is highlighted.
    pub fn active_item(&self) -> Option<WidgetId> {
        self.active
    }

    /// Adds an item at the end of a menu.  See [`Menu::insert_item`].
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the menu.
    /// * `menu` - The menu's ID.
    /// * `item` - The new item.
    ///
    /// # Returns
    ///
    /// The new item's ID.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `menu` does not exist, [`Error::Composite`] if it is not a
    /// `Menu`.
    pub fn add_item(cache: &mut WidgetCache, menu: WidgetId, item: MenuItem) -> Result<WidgetId> {
        Self::insert_item(cache, menu, usize::MAX, item)
    }

    /// Adds a separator at the end of a menu.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the menu.
    /// * `menu` - The menu's ID.
    ///
    /// # Returns
    ///
    /// The new separator's ID.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `menu` does not exist, [`Error::Composite`] if it is not a
    /// `Menu`.
    pub fn add_separator(cache: &mut WidgetCache, menu: WidgetId) -> Result<WidgetId> {
        Self::add_item(cache, menu, MenuItem::separator())
    }

    /// Inserts an item into a menu, which grows to fit.  An item with a submenu adds the
    /// submenu to the menu as well.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the menu.
    /// * `menu` - The menu's ID.
    /// * `index` - The position among the items; past the end means last.
    /// * `item` - The new item.
    ///
    /// # Returns
    ///
    /// The new item's ID.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `menu` does not exist, [`Error::Composite`] if it is not a
    /// `Menu`.
    pub fn insert_item(
        cache: &mut WidgetCache,
        menu: WidgetId,
        index: usize,
        mut item: MenuItem,
    ) -> Result<WidgetId> {
        Self::checked(cache, menu)?;

        if let Some(submenu) = item.take_pending_submenu() {
            let id = cache.insert_list_part(menu, SUBMENU_LIST, usize::MAX, Box::new(submenu))?;

            item.set_submenu_id(id);
        }

        let id = cache.insert_list_part(menu, ITEM_LIST, index, Box::new(item))?;

        cache.arrange_parts(menu)?;
        Ok(id)
    }

    /// Removes an item from a menu, along with its submenu if it has one.  The menu shrinks to
    /// fit.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the menu.
    /// * `menu` - The menu's ID.
    /// * `index` - The item's position among the items.
    ///
    /// # Returns
    ///
    /// The removed item's ID.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `menu` does not exist; [`Error::Composite`] if it is not a
    /// `Menu` or has no item `index`.
    pub fn remove_item(cache: &mut WidgetCache, menu: WidgetId, index: usize) -> Result<WidgetId> {
        let parts = Self::checked(cache, menu)?.typed_parts();
        let item = *parts
            .items
            .get(index)
            .ok_or_else(|| Error::composite(menu, format!("has no item {index}")))?;
        let submenu = cache
            .get_as::<MenuItem>(item)
            .and_then(|i| i.submenu_id())
            .and_then(|id| parts.submenus.iter().position(|&s| s == id));

        if let Some(position) = submenu {
            cache.close_popup(parts.submenus[position]);
            cache.remove_list_part(menu, SUBMENU_LIST, position)?;
        }

        let removed = cache.remove_list_part(menu, ITEM_LIST, index)?;

        cache.arrange_parts(menu)?;
        Ok(removed)
    }

    /// Returns the `Menu` with an ID.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding it.
    /// * `menu` - The ID.
    ///
    /// # Returns
    ///
    /// The menu.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `menu` does not exist, [`Error::Composite`] if it is not a
    /// `Menu`.
    fn checked(cache: &WidgetCache, menu: WidgetId) -> Result<&Menu> {
        if cache.get(menu).is_none() {
            return Err(Error::UnknownWidget { id: menu });
        }

        cache
            .get_as::<Menu>(menu)
            .ok_or_else(|| Error::composite(menu, "is not a Menu"))
    }

    /// Makes the menu move itself to lie inside the window whenever it is open, so a context
    /// menu opened near an edge is not cut off.
    pub(crate) fn fit_inside_window_when_open(&mut self) {
        self.fit_window = true;
    }

    /// Moves the menu so that all of it lies inside the window, if it is large enough to.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the window's root.
    fn fit_inside_window(&mut self, cache: &WidgetCache) {
        let Some(window) = cache.get(ROOT_WIDGET_ID).map(|root| root.get_size()) else {
            return;
        };
        let (menu, origin) = (self.get_size(), self.get_origin());
        let x = origin.x.min(window.w as i32 - menu.w as i32).max(0);
        let y = origin.y.min(window.h as i32 - menu.h as i32).max(0);

        if (x, y) != (origin.x, origin.y) {
            self.set_origin(point(x, y));
        }
    }

    /// Forgets the highlight and anything not yet applied, before the menu opens.
    pub(crate) fn reset(&mut self) {
        self.active = None;
        self.requests.clear();
    }

    /// Asks the menu to highlight its first item that can be chosen, as when it is opened with
    /// the keyboard.
    pub(crate) fn activate_first(&mut self) {
        self.requests.push(Request::First);
        self.request_arrange_parts();
    }

    /// Asks the menu to highlight an item once it is open, as if the pointer were on it.
    ///
    /// # Arguments
    ///
    /// * `item` - The item's ID; one that cannot be chosen is not highlighted.
    pub(crate) fn highlight(&mut self, item: WidgetId) {
        self.requests.push(Request::Hover(item));
        self.request_arrange_parts();
    }

    /// Sets the least width of the items, inside the border; the menu still grows to fit its
    /// widest item, and is never narrower than the default least width.
    ///
    /// # Arguments
    ///
    /// * `width` - The width in pixels.
    pub(crate) fn set_min_width(&mut self, width: u32) {
        self.min_width = width.max(MIN_WIDTH);
    }

    /// Takes the item chosen last (with the mouse or the keyboard), so the owner of the menu
    /// can follow the choice.  Each choice is returned once.
    ///
    /// # Returns
    ///
    /// The chosen item's ID, or `None` if no item was chosen since the last call.
    pub(crate) fn take_chosen(&mut self) -> Option<WidgetId> {
        self.chosen.take()
    }

    /// Tells the menu the left mouse button was released at a point: the item there is chosen,
    /// or the point is passed on to the open submenu.
    ///
    /// # Arguments
    ///
    /// * `local` - The point, relative to the menu's upper left-hand corner.
    pub(crate) fn release_at(&mut self, local: Point) {
        self.requests.push(Request::Release(local));
        self.request_arrange_parts();
    }

    /// Decides what a key does, and records it for the next sync.
    ///
    /// # Arguments
    ///
    /// * `key` - The key pressed.
    /// * `modifiers` - The modifiers held.
    ///
    /// # Returns
    ///
    /// [`Propagation::Continue`] for Left and Right when the menu has no use for them (so the
    /// menu bar switches menus); otherwise [`Propagation::Stop`].
    fn handle_key(&mut self, key: Key, modifiers: Modifiers) -> Propagation {
        // Right to left, submenus open leftward, so Left opens one and Right closes it.
        let key = logical_key(key, self.is_rtl());
        let opens_submenu = self
            .active
            .and_then(|id| self.row(id))
            .is_some_and(|row| row.submenu.is_some());

        match key {
            Key::Left if !self.is_submenu => return Propagation::Continue,
            Key::Right if !opens_submenu => return Propagation::Continue,
            Key::Char(_) if modifiers.intersects(Modifiers::CTRL | Modifiers::GUI) => {
                return Propagation::Stop;
            }
            _ => {}
        }

        self.requests.push(Request::Key(key));
        self.request_arrange_parts();

        Propagation::Stop
    }

    /// Reads the items' heights, widths, and states from the cache, and resizes the menu to
    /// fit them.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the items.
    fn refresh_rows(&mut self, cache: &WidgetCache) {
        let mut width = self.min_width;
        let mut height = 2 * (BORDER + V_PADDING);
        let mut rows = Vec::new();

        for id in self.parts.list(ITEM_LIST) {
            let Some(item) = cache.get_as::<MenuItem>(id) else {
                continue;
            };

            width = width.max(item.wanted_width());
            height += item.wanted_height();
            rows.push(Row {
                id,
                height: item.wanted_height(),
                selectable: item.is_selectable() && item.kind() != MenuItemKind::Title,
                submenu: item.submenu_id(),
                mnemonic: item.mnemonic(),
            });
        }

        self.rows = rows;
        self.width = width;

        let wanted = size(width + 2 * BORDER, height);

        if self.get_size() != wanted {
            self.set_size(wanted);
            self.set_invalidated(true);
        }
    }

    /// Returns what the menu knows about an item.
    ///
    /// # Arguments
    ///
    /// * `id` - The item's ID.
    ///
    /// # Returns
    ///
    /// The item's row, or `None` if it is not one of the menu's items.
    fn row(&self, id: WidgetId) -> Option<Row> {
        self.rows.iter().find(|row| row.id == id).copied()
    }

    /// Returns where an item starts.
    ///
    /// # Arguments
    ///
    /// * `id` - The item's ID.
    ///
    /// # Returns
    ///
    /// The item's top edge, relative to the menu.
    pub(crate) fn row_top(&self, id: WidgetId) -> i32 {
        let above: u32 = self
            .rows
            .iter()
            .take_while(|row| row.id != id)
            .map(|row| row.height)
            .sum();

        (BORDER + V_PADDING + above) as i32
    }

    /// Finds the item at a point.
    ///
    /// # Arguments
    ///
    /// * `local` - The point, relative to the menu.
    ///
    /// # Returns
    ///
    /// The row under the point, or `None` if the point is outside the menu or on its border.
    fn row_at(&self, local: Point) -> Option<Row> {
        if local.x < BORDER as i32 || local.x >= (BORDER + self.width) as i32 {
            return None;
        }

        let mut top = (BORDER + V_PADDING) as i32;

        for row in &self.rows {
            let bottom = top + row.height as i32;

            if (top..bottom).contains(&local.y) {
                return Some(*row);
            }

            top = bottom;
        }

        None
    }

    /// Returns the submenu that is open.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache, which knows the open menus.
    ///
    /// # Returns
    ///
    /// The ID of the open submenu, if one of the menu's submenus is open.
    fn open_submenu(&self, cache: &WidgetCache) -> Option<WidgetId> {
        self.rows
            .iter()
            .filter_map(|row| row.submenu)
            .find(|&submenu| cache.is_popup_open(submenu))
    }

    /// Opens the submenu of an item beside it and closes any other, or closes the open submenu
    /// if the item has none.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the submenus.
    /// * `item` - The item whose submenu to show, if any.
    /// * `first` - Whether to highlight the submenu's first item (it was opened with a key).
    fn show_submenu(&mut self, cache: &mut WidgetCache, item: Option<WidgetId>, first: bool) {
        let wanted = item
            .and_then(|id| self.row(id))
            .and_then(|row| row.submenu.map(|submenu| (row.id, submenu)));
        let open = self.open_submenu(cache);

        if open != wanted.map(|(_, submenu)| submenu) {
            if let Some(open) = open {
                cache.close_popup(open);
            }

            if let Some((item, submenu)) = wanted {
                // Beside the item, one pixel over the menu's border, tops level: to the right,
                // or to the left in a right-to-left menu.
                let y = self.row_top(item) - (BORDER + V_PADDING) as i32;

                if let Some(menu) = cache.get_as_mut::<Menu>(submenu) {
                    let x = if self.is_rtl() {
                        BORDER as i32 - menu.get_size().w as i32
                    } else {
                        (self.get_size().w - BORDER) as i32
                    };

                    menu.set_origin(point(x, y));
                    menu.reset();
                }

                // The submenu exists and is closed, so opening cannot fail.
                let _ = cache.open_popup(submenu, self.get_id());
            }
        }

        if first
            && let Some((_, submenu)) = wanted
            && let Some(menu) = cache.get_as_mut::<Menu>(submenu)
        {
            menu.activate_first();
        }
    }

    /// Moves the highlight to the next or previous item that can be chosen, wrapping around.
    ///
    /// # Arguments
    ///
    /// * `forward` - `true` for the next item (Down), `false` for the previous one (Up).
    fn step(&mut self, forward: bool) {
        let choices: Vec<WidgetId> = self
            .rows
            .iter()
            .filter(|row| row.selectable)
            .map(|row| row.id)
            .collect();

        if choices.is_empty() {
            self.active = None;
            return;
        }

        let current = self
            .active
            .and_then(|id| choices.iter().position(|&c| c == id));
        let next = match (current, forward) {
            (Some(i), true) => (i + 1) % choices.len(),
            (Some(i), false) => (i + choices.len() - 1) % choices.len(),
            (None, true) => 0,
            (None, false) => choices.len() - 1,
        };

        self.active = Some(choices[next]);
    }

    /// Chooses an item, or opens its submenu.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the items.
    /// * `ctx` - Queues the events of a chosen item.
    /// * `row` - The item's row.
    /// * `keyboard` - Whether a key did it, so a submenu's first item is highlighted.
    fn activate(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, row: Row, keyboard: bool) {
        if !row.selectable {
            return;
        }

        self.active = Some(row.id);

        if row.submenu.is_some() {
            self.show_submenu(cache, Some(row.id), keyboard);
        } else if choose_item(cache, ctx, row.id) {
            self.chosen = Some(row.id);
        }
    }

    /// Applies one request to the open menu.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Queues the events of a chosen item.
    /// * `request` - What happened.
    fn apply(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, request: Request) {
        match request {
            Request::Hover(item) => {
                self.active = self
                    .row(item)
                    .filter(|row| row.selectable)
                    .map(|row| row.id);
                self.show_submenu(cache, self.active, false);
            }
            Request::Unhover(item) => {
                let keeps = self
                    .row(item)
                    .and_then(|row| row.submenu)
                    .is_some_and(|submenu| cache.is_popup_open(submenu));

                if self.active == Some(item) && !keeps {
                    self.active = None;
                }
            }
            Request::Release(local) => {
                if let Some(row) = self.row_at(local) {
                    self.activate(cache, ctx, row, false);
                } else if let Some(submenu) = self.open_submenu(cache) {
                    let origin = cache
                        .get(submenu)
                        .map(|w| w.get_origin())
                        .unwrap_or_default();

                    if let Some(menu) = cache.get_as_mut::<Menu>(submenu) {
                        menu.release_at(point(local.x - origin.x, local.y - origin.y));
                    }
                }
            }
            Request::First => {
                self.active = None;
                self.step(true);
            }
            Request::Key(key) => self.apply_key(cache, ctx, key),
        }
    }

    /// Applies a key to the open menu.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Queues the events of a chosen item.
    /// * `key` - The key pressed.
    fn apply_key(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, key: Key) {
        match key {
            Key::Down => self.step(true),
            Key::Up => self.step(false),
            Key::Home => {
                self.active = None;
                self.step(true);
            }
            Key::End => {
                self.active = None;
                self.step(false);
            }
            Key::Left | Key::Escape => {
                cache.close_popup(self.get_id());
            }
            Key::Right | Key::Return | Key::KpEnter | Key::Char(' ') => {
                if let Some(row) = self.active.and_then(|id| self.row(id)) {
                    self.activate(cache, ctx, row, true);
                }
            }
            Key::Char(c) => {
                let wanted = c.to_lowercase().next().unwrap_or(c);
                let row = self
                    .rows
                    .iter()
                    .find(|row| row.selectable && row.mnemonic == Some(wanted))
                    .copied();

                if let Some(row) = row {
                    self.activate(cache, ctx, row, true);
                }
            }
            _ => {}
        }
    }
}

/// The height of a menu with no items: its border and padding.
const ITEM_HEIGHT_EMPTY: u32 = 2 * (BORDER + V_PADDING);
