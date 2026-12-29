// Pushrod Widgets
// Menu bar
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

//! The [`MenuBar`]: a row of menu titles, each opening a drop-down [`Menu`].

use super::{MENU_LIST, Menu, MenuItem, TITLE_LIST, logical_key};
use crate::strings;
use crate::theme::theme;
use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::composite::{Composite, PartList, PartsBuilder, TypedParts};
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, MouseButton};
use pushrod::paint::{self, Painter};
use pushrod::widget::{Widget, WidgetCore, WidgetId};

/// The default height of a menu bar, in pixels.
pub const BAR_HEIGHT: u32 = 24;

/// The width of the bar's border.
const BORDER: u32 = 1;

/// A [`MenuBar`]'s parts by role.
///
/// The titles and menus are in the same order: `titles[i]` opens `menus[i]`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MenuBarParts {
    /// The titles, left to right: [`MenuItem`]s in the bar.
    pub titles: Vec<WidgetId>,
    /// The [`Menu`]s, in the same order as the titles.
    pub menus: Vec<WidgetId>,
}

/// Something that happened to the bar, applied the next time its parts are synced (when the
/// bar can reach its menus through the cache).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Request {
    /// A title was pressed.
    Press(usize),
    /// The pointer moved onto a title.
    Hover(usize),
    /// The left button, pressed on a title, was released at a point relative to the bar.
    Release(Point),
    /// Open the menu this many places to the right (negative: to the left) of the open one.
    Step(i32),
    /// Open a menu with its first item highlighted (its mnemonic was pressed).
    OpenWithKeyboard(usize),
    /// Open a menu, unless it is open already (the application asked).
    Show(usize),
    /// Close every menu.
    Close,
}

/// A menu bar: a row of titles, each of which opens a drop-down [`Menu`].
///
/// A `MenuBar` is a [`Composite`]: each title is a [`MenuItem`] part (`"title:0"`, ...) and each
/// menu is a [`Menu`] part (`"menu:0"`, ...), so all of them can be retrieved by ID and
/// restyled.  The menus are drawn by Pushrod in the overlay layer; the operating system's menu
/// bar is never used.
///
/// ```text
///   ┌────────────────────────────────────────┐
///   │ File   Edit   View                     │   titles; the open menu's title is inverted
///   └┬─────────────────────┬─────────────────┘
///    │    New       Ctrl+N │                      the open menu, above every other widget
///    │    Open...   Ctrl+O │
///    └─────────────────────┘
/// ```
///
/// See the [module documentation](super) for the mouse and keyboard behavior and the events.
///
/// # Examples
///
/// ```rust
/// use pushrod::engine::Engine;
/// use pushrod::geometry::size;
/// use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};
///
/// let mut engine: Engine<()> = Engine::new(size(400, 300), 60);
/// let bar = engine.add_widget(
///     MenuBar::new()
///         .size(400, 24)
///         .menu(Menu::new("_File").item(MenuItem::new("_Quit")))
///         .menu(Menu::new("_Edit").item(MenuItem::new("_Copy"))),
/// );
///
/// let bar = engine.widgets().get_as::<MenuBar>(bar).unwrap();
///
/// assert_eq!(bar.menus().len(), 2);
/// assert_eq!(bar.open_menu(), None);
/// ```
#[derive(Debug)]
pub struct MenuBar {
    core: WidgetCore,
    parts: PartList,
    /// The menus given to the builder, until the bar is added to a cache.
    pending: Vec<Menu>,
    requests: Vec<Request>,
    /// The width of each title, refreshed when the parts are synced.
    widths: Vec<u32>,
    /// The index of the open menu, as of the last sync.
    open: Option<usize>,
}

impl Default for MenuBar {
    /// Creates an empty menu bar; the same as [`MenuBar::new`].
    ///
    /// # Returns
    ///
    /// The new bar.
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for MenuBar {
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
    /// A group named "Menu bar".
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group).with_name(&strings::text(strings::MENU_BAR))
    }

    /// Draws the bar's background and one-pixel border; the titles draw themselves.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the bar.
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

    /// Switches menus on Left and Right (keys the open menu has no use for bubble up to the
    /// bar), and closes the open menu when the empty part of the bar is pressed.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the bar.
    /// * `_ctx` - Not used; the bar acts when its parts are synced.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events the bar handles.
    fn handle_event(&mut self, event: &Event, _ctx: &mut EventCtx) -> Propagation {
        let request = match event {
            Event::KeyPressed { key, .. } if self.open.is_some() => {
                match logical_key(*key, self.is_rtl()) {
                    Key::Left => Request::Step(-1),
                    Key::Right => Request::Step(1),
                    _ => return Propagation::Continue,
                }
            }
            Event::PointerPressed { id, .. } if *id == self.get_id() => Request::Close,
            _ => return Propagation::Continue,
        };

        self.requests.push(request);
        self.request_arrange_parts();

        Propagation::Stop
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

impl Composite for MenuBar {
    /// Creates a title and a menu part for each menu given with [`MenuBar::menu`].
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        for (i, menu) in std::mem::take(&mut self.pending).into_iter().enumerate() {
            parts.add(format!("{TITLE_LIST}:{i}"), MenuItem::title(menu.title()));
            parts.add(format!("{MENU_LIST}:{i}"), menu);
        }
    }

    /// Returns the bar's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the bar's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Brings the bar up to date: measures the titles, applies what happened since the last
    /// time (presses, hovering, keys), and inverts the title of the open menu.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `_ctx` - Not used; the menus emit the events.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        let parts = self.typed_parts();

        self.widths = parts
            .titles
            .iter()
            .map(|&title| {
                cache
                    .get_as::<MenuItem>(title)
                    .map_or(0, |item| item.wanted_width())
            })
            .collect();

        for request in std::mem::take(&mut self.requests) {
            self.apply(cache, &parts, request);
        }

        self.open = open_index(cache, &parts);

        for (i, &title) in parts.titles.iter().enumerate() {
            if let Some(item) = cache.get_as_mut::<MenuItem>(title) {
                item.set_highlighted(self.open == Some(i));
            }
        }
    }

    /// Places the titles in a row from the left, inside the border, each as wide as its label;
    /// a right-to-left bar mirrors them, so they run from the right ([`Composite::mirrors_parts`]).
    /// Menus are placed when they open.
    ///
    /// # Returns
    ///
    /// Each title and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let height = self.get_size().h.saturating_sub(2 * BORDER);

        self.parts
            .list(TITLE_LIST)
            .into_iter()
            .enumerate()
            .map(|(i, id)| {
                let width = self.widths.get(i).copied().unwrap_or(0);

                (
                    id,
                    Rect::new(self.title_left(i), BORDER as i32, width, height),
                )
            })
            .collect()
    }

    /// Mirrors the titles in a right-to-left bar.
    ///
    /// # Returns
    ///
    /// `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Follows the pointer over the titles: a press opens or closes a title's menu, entering
    /// another title while a menu is open switches to it, and a release is passed to the open
    /// menu (so pressing a title, dragging to an item, and releasing chooses the item).  A
    /// title's mnemonic opens its menu.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `ctx` - Gives the bar's position, to place a release.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        let Some(index) = self.parts.list(TITLE_LIST).iter().position(|&t| t == part) else {
            return;
        };

        let request = match event {
            Event::PointerPressed {
                button: MouseButton::Left,
                ..
            } => Request::Press(index),
            Event::PointerEntered { .. } => Request::Hover(index),
            Event::PointerReleased {
                button: MouseButton::Left,
                position,
                ..
            } => {
                let origin = ctx.origin();

                Request::Release(point(position.x - origin.x, position.y - origin.y))
            }
            Event::Activated { .. } => Request::OpenWithKeyboard(index),
            _ => return,
        };

        self.requests.push(request);
        self.request_arrange_parts();
    }
}

impl TypedParts for MenuBar {
    type Parts = MenuBarParts;

    /// Returns the bar's parts by role.
    ///
    /// # Returns
    ///
    /// The title and menu IDs; both are empty before the bar is added to a `WidgetCache`.
    fn typed_parts(&self) -> MenuBarParts {
        MenuBarParts {
            titles: self.parts.list(TITLE_LIST),
            menus: self.parts.list(MENU_LIST),
        }
    }
}

impl MenuBar {
    /// Creates an empty menu bar.
    ///
    /// The bar is 400 by [`BAR_HEIGHT`] pixels at the upper left-hand corner of its parent,
    /// white with a one-pixel black border.
    ///
    /// # Returns
    ///
    /// The new bar.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(400, BAR_HEIGHT));

        core.set_event_mask(EventMask::KEYBOARD | EventMask::POINTER_BUTTONS);

        let mut bar = Self {
            core,
            parts: PartList::new(),
            pending: Vec::new(),
            requests: Vec::new(),
            widths: Vec::new(),
            open: None,
        };

        bar.set_color(theme().background);
        bar
    }

    /// Sets the upper left-hand corner, relative to the parent `Widget`.
    ///
    /// # Arguments
    ///
    /// * `x` - Horizontal position in pixels.
    /// * `y` - Vertical position in pixels.
    ///
    /// # Returns
    ///
    /// The bar, for chaining.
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
    /// The bar, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Adds a menu at the right end of the bar, under the menu's title.
    ///
    /// # Arguments
    ///
    /// * `menu` - The menu.
    ///
    /// # Returns
    ///
    /// The bar, for chaining.
    #[must_use]
    pub fn menu(mut self, menu: Menu) -> Self {
        self.pending.push(menu);
        self
    }

    /// Returns the bar's menus.
    ///
    /// # Returns
    ///
    /// The IDs of the [`Menu`]s, left to right; empty before the bar is added to a
    /// `WidgetCache`.
    pub fn menus(&self) -> Vec<WidgetId> {
        self.parts.list(MENU_LIST)
    }

    /// Returns the bar's titles.
    ///
    /// # Returns
    ///
    /// The IDs of the title [`MenuItem`]s, in the same order as [`MenuBar::menus`].
    pub fn titles(&self) -> Vec<WidgetId> {
        self.parts.list(TITLE_LIST)
    }

    /// Returns which menu is open.
    ///
    /// # Returns
    ///
    /// The index of the open menu in [`MenuBar::menus`], or `None` while every menu is closed.
    pub fn open_menu(&self) -> Option<usize> {
        self.open
    }

    /// Adds a menu at the right end of a bar.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the bar.
    /// * `bar` - The bar's ID.
    /// * `menu` - The new menu.
    ///
    /// # Returns
    ///
    /// The new title's ID and the new menu's ID.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist, [`Error::Composite`] if it is not a
    /// `MenuBar`.
    pub fn add_menu(
        cache: &mut WidgetCache,
        bar: WidgetId,
        menu: Menu,
    ) -> Result<(WidgetId, WidgetId)> {
        Self::checked(cache, bar)?;

        let title = MenuItem::title(menu.title());
        let title = cache.insert_list_part(bar, TITLE_LIST, usize::MAX, Box::new(title))?;
        let menu = cache.insert_list_part(bar, MENU_LIST, usize::MAX, Box::new(menu))?;

        cache.arrange_parts(bar)?;
        Ok((title, menu))
    }

    /// Removes a menu, its title, and its items from a bar.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the bar.
    /// * `bar` - The bar's ID.
    /// * `index` - The menu's position in [`MenuBar::menus`].
    ///
    /// # Returns
    ///
    /// The removed title's ID and the removed menu's ID.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist; [`Error::Composite`] if it is not a
    /// `MenuBar` or has no menu `index`.
    pub fn remove_menu(
        cache: &mut WidgetCache,
        bar: WidgetId,
        index: usize,
    ) -> Result<(WidgetId, WidgetId)> {
        let menus = Self::checked(cache, bar)?.menus();
        let menu = *menus
            .get(index)
            .ok_or_else(|| Error::composite(bar, format!("has no menu {index}")))?;

        cache.close_popup(menu);

        let title = cache.remove_list_part(bar, TITLE_LIST, index)?;
        let menu = cache.remove_list_part(bar, MENU_LIST, index)?;

        cache.arrange_parts(bar)?;
        Ok((title, menu))
    }

    /// Opens one of a bar's menus, as a press on its title does, closing any other open menu.
    /// Close it again with `WidgetCache::close_popups`.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the bar.
    /// * `bar` - The bar's ID.
    /// * `index` - The menu's position in [`MenuBar::menus`].
    ///
    /// # Returns
    ///
    /// `Ok(())` once the menu is open.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist; [`Error::Composite`] if it is not a
    /// `MenuBar` or has no menu `index`.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::engine::Engine;
    /// use pushrod::geometry::size;
    /// use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};
    ///
    /// let mut engine: Engine<()> = Engine::new(size(400, 300), 60);
    /// let bar = engine.add_widget(
    ///     MenuBar::new().menu(Menu::new("_File").item(MenuItem::new("_Quit"))),
    /// );
    ///
    /// MenuBar::show_menu(engine.widgets(), bar, 0).unwrap();
    ///
    /// let file = engine.widgets().get_as::<MenuBar>(bar).unwrap().menus()[0];
    ///
    /// assert!(engine.widgets().is_popup_open(file));
    /// ```
    pub fn show_menu(cache: &mut WidgetCache, bar: WidgetId, index: usize) -> Result<()> {
        if index >= Self::checked(cache, bar)?.menus().len() {
            return Err(Error::composite(bar, format!("has no menu {index}")));
        }

        if let Some(owner) = cache.get_as_mut::<MenuBar>(bar) {
            owner.requests.push(Request::Show(index));
        }

        cache.arrange_parts(bar)?;
        Ok(())
    }

    /// Returns the `MenuBar` with an ID.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding it.
    /// * `bar` - The ID.
    ///
    /// # Returns
    ///
    /// The bar.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist, [`Error::Composite`] if it is not a
    /// `MenuBar`.
    fn checked(cache: &WidgetCache, bar: WidgetId) -> Result<&MenuBar> {
        if cache.get(bar).is_none() {
            return Err(Error::UnknownWidget { id: bar });
        }

        cache
            .get_as::<MenuBar>(bar)
            .ok_or_else(|| Error::composite(bar, "is not a MenuBar"))
    }

    /// Returns where a title starts.
    ///
    /// # Arguments
    ///
    /// * `index` - The title's index.
    ///
    /// # Returns
    ///
    /// The title's left edge, relative to the bar.
    fn title_left(&self, index: usize) -> i32 {
        (BORDER + self.widths.iter().take(index).sum::<u32>()) as i32
    }

    /// Closes every menu, then opens one under its title.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the menus.
    /// * `parts` - The bar's parts.
    /// * `index` - The menu to open.
    /// * `keyboard` - Whether a key opened it, so its first item is highlighted.
    fn open(&self, cache: &mut WidgetCache, parts: &MenuBarParts, index: usize, keyboard: bool) {
        let Some(&id) = parts.menus.get(index) else {
            return;
        };

        cache.close_popups();

        // Under the title, its top border over the bar's bottom border.  Right to left, the
        // menu's right edge lines up with the title's, so it opens leftward.
        let y = (self.get_size().h.saturating_sub(BORDER)) as i32;

        if let Some(menu) = cache.get_as_mut::<Menu>(id) {
            let x = if self.is_rtl() {
                let title_right = self.get_size().w as i32 - self.title_left(index);

                title_right - menu.get_size().w as i32
            } else {
                self.title_left(index)
            };

            menu.set_origin(point(x, y));
            menu.reset();

            if keyboard {
                menu.activate_first();
            }
        }

        // The menu exists and was just closed, so opening cannot fail.
        let _ = cache.open_popup(id, self.get_id());
    }

    /// Applies one request.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `parts` - The bar's parts.
    /// * `request` - What happened.
    fn apply(&mut self, cache: &mut WidgetCache, parts: &MenuBarParts, request: Request) {
        let open = open_index(cache, parts);

        match request {
            Request::Press(index) if open == Some(index) => {
                cache.close_popups();
            }
            Request::Press(index) => self.open(cache, parts, index, false),
            Request::Hover(index) => {
                if open.is_some_and(|current| current != index) {
                    self.open(cache, parts, index, false);
                }
            }
            Request::Release(local) => {
                let Some(&id) = open.and_then(|index| parts.menus.get(index)) else {
                    return;
                };
                let origin = cache.get(id).map(|w| w.get_origin()).unwrap_or_default();

                if let Some(menu) = cache.get_as_mut::<Menu>(id) {
                    menu.release_at(point(local.x - origin.x, local.y - origin.y));
                }
            }
            Request::Step(by) => {
                let count = parts.menus.len() as i32;

                if let Some(current) = open
                    && count > 0
                {
                    let next = (current as i32 + by).rem_euclid(count) as usize;

                    self.open(cache, parts, next, true);
                }
            }
            Request::OpenWithKeyboard(index) => self.open(cache, parts, index, true),
            Request::Show(index) => {
                if open != Some(index) {
                    self.open(cache, parts, index, false);
                }
            }
            Request::Close => {
                cache.close_popups();
            }
        }
    }
}

/// Returns which of a bar's menus is open.
///
/// # Arguments
///
/// * `cache` - The cache, which knows the open menus.
/// * `parts` - The bar's parts.
///
/// # Returns
///
/// The index of the open menu, or `None` if every menu is closed.
fn open_index(cache: &WidgetCache, parts: &MenuBarParts) -> Option<usize> {
    parts.menus.iter().position(|&m| cache.is_popup_open(m))
}
