// Pushrod Widgets
// Menu item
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

//! One row of a [`Menu`], or one title of a [`MenuBar`](super::MenuBar).

use super::{Menu, shortcut_label, text_width};
use crate::theme::theme;
use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::action::Action;
use pushrod::color::Color;
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Rect, point, size};
use pushrod::layout::direction::mirror;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_text, set_core_property, track,
};
use pushrod::registry::PropertyValue;
use pushrod::resource::image_list;
use pushrod::widget::{VisualState, Widget, WidgetCore, WidgetId};

/// The height of a menu item, in pixels.
pub const ITEM_HEIGHT: u32 = 22;

/// The height of a separator, in pixels.
pub const SEPARATOR_HEIGHT: u32 = 7;

/// The width of the column at the left of an item that holds its check mark or radio dot.
const GUTTER: u32 = 22;

/// The space at the right of an item, after its label, shortcut, or submenu arrow.
const RIGHT_PADDING: u32 = 10;

/// The least space between an item's label and its shortcut.
const SHORTCUT_GAP: u32 = 24;

/// The width reserved for a submenu arrow.
const ARROW_WIDTH: u32 = 16;

/// The space at each side of a menu bar title.
const TITLE_PADDING: u32 = 10;

/// The width and height of an item's icon, drawn in the gutter, in pixels.
pub const MENU_ICON_SIZE: u32 = 16;

/// What a [`MenuItem`] is and does when chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MenuItemKind {
    /// An ordinary item: choosing it emits `Clicked` and `Triggered`.
    Normal,
    /// An item with a check mark that flips each time it is chosen; emits `Toggled` and
    /// `Triggered`.
    Check,
    /// One of a group of items of which one is selected: choosing it selects it and clears the
    /// radio items next to it; emits `Toggled` and `Triggered`.
    Radio,
    /// A line between groups of items.  It cannot be highlighted or chosen.
    Separator,
    /// An item that opens another menu beside it.
    Submenu,
    /// A menu's title in a [`MenuBar`](super::MenuBar).
    Title,
}

/// One item of a [`Menu`]: a label with an optional check mark, shortcut, or submenu arrow.
///
/// An item is an ordinary `Widget` and a part of its menu, so an application can retrieve it by
/// ID and change its text, font, color, or state at any time.
///
/// ```text
///   ┌──────────────────────────────┐
///   │ ✓  Word wrap          Ctrl+W │   check mark, label, shortcut text
///   │ ▣  Save               Ctrl+S │   icon in the gutter
///   │    Recent                  ▶ │   submenu arrow
///   └──────────────────────────────┘
/// ```
///
/// An item may show an icon in the gutter where a check mark goes ([`MenuItem::icon`]): an image
/// file, or an image list icon by name (`icon("save")`, see
/// [`pushrod::resource::image_list`]), drawn in the item's text color when monochrome.
///
/// A `_` before a letter of the label marks the item's mnemonic: the letter is underlined, and
/// pressing it while the menu is open chooses the item.
///
/// # Examples
///
/// ```rust
/// use pushrod_widgets::menu::{MenuItem, MenuItemKind};
///
/// let save = MenuItem::new("_Save").shortcut_text("Ctrl+S");
/// let wrap = MenuItem::new("_Word wrap").checkable(true);
///
/// assert_eq!(save.get_shortcut_text(), "Ctrl+S");
/// assert_eq!(wrap.kind(), MenuItemKind::Check);
/// assert!(wrap.is_checked());
/// ```
#[derive(Debug)]
pub struct MenuItem {
    core: WidgetCore,
    style: TextStyle,
    text: String,
    shortcut: String,
    kind: MenuItemKind,
    checked: bool,
    highlighted: bool,
    action: Option<String>,
    /// The icon drawn in the gutter: an image path or icon reference; empty for none.
    icon: String,
    /// The submenu given with [`MenuItem::submenu`], until the item is added to a menu.
    pending_submenu: Option<Box<Menu>>,
    /// The submenu's ID, once the item is in a menu.
    submenu: Option<WidgetId>,
}

impl Widget for MenuItem {
    /// Returns the item's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the item's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Returns the keyboard mnemonic marked with `_` in the label.  A menu bar title's mnemonic
    /// opens its menu; an item's mnemonic chooses it while its menu is open.
    ///
    /// # Returns
    ///
    /// The lowercased mnemonic character, or `None` for a separator or a label without one.
    fn mnemonic(&self) -> Option<char> {
        if self.kind == MenuItemKind::Separator {
            return None;
        }

        paint::mnemonic_of(&self.text)
    }

    /// Lists the item's properties: the core properties, then `text`, `shortcut`, and `checked`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("text", self.get_text()));
        list.push(Property::text("shortcut", self.get_shortcut_text()));
        list.push(Property::bool("checked", self.checked));
        list
    }

    /// Sets a property by name; the item's own, or else a core property.  An action bound to
    /// the item with `Engine::bind_widget` keeps `text`, `enabled`, and `checked` in step this
    /// way.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed, `false` if the item already had it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`](pushrod::error::Error::Property) if there is no such
    /// property, it is read only, or the value is the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "text" => {
                let text = expect_text(name, value)?.to_string();

                track(self, |w| w.set_text(text))
            }
            "shortcut" => {
                let text = expect_text(name, value)?.to_string();

                track(self, |w| w.set_shortcut_text(text))
            }
            "checked" => {
                let checked = expect_bool(name, value)?;

                track(self, |w| w.set_checked(checked))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the item to a screen reader.
    ///
    /// # Returns
    ///
    /// A button, check box, radio button, or separator named by the label.
    fn accessibility(&self) -> AccessInfo {
        let role = match self.kind {
            MenuItemKind::Check => Role::CheckBox,
            MenuItemKind::Radio => Role::RadioButton,
            MenuItemKind::Separator => Role::Separator,
            _ => Role::Button,
        };
        let mut info = AccessInfo::of(self, role).with_name(&self.text);

        if matches!(self.kind, MenuItemKind::Check | MenuItemKind::Radio) {
            info = info.with_toggled(self.checked.into());
        }

        if self.kind != MenuItemKind::Separator {
            info.actions |= AccessActions::CLICK;
        }

        info
    }

    /// Draws the item: its background, check mark or radio dot, label, shortcut, and submenu
    /// arrow.  A highlighted item is inverted; a separator is a line.  Colors and font set with
    /// [`Widget::set_style`] for the current state override the item's own.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the item.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let style = self.style();
        let (background, foreground) =
            paint::pressed_colors(self.highlighted, self.get_color(), self.style.font_color);
        let (background, foreground) = (
            style.background.unwrap_or(background),
            style.foreground.unwrap_or(foreground),
        );
        let font = style.font.as_ref().unwrap_or(&self.style);

        paint::fill(p, background);

        match self.kind {
            MenuItemKind::Separator => {
                let y = (bounds.h / 2) as i32;

                p.line(
                    point(4, y),
                    point(bounds.w as i32 - 5, y),
                    theme().separator,
                );
            }
            MenuItemKind::Title => {
                let label = TextStyle::new(font.font.clone(), foreground, TextJustify::Center);

                paint::text_with_mnemonic(
                    p,
                    Rect::new(0, 0, bounds.w, bounds.h),
                    &label,
                    foreground,
                    &self.text,
                    Truncate::End,
                );
            }
            _ => self.paint_row(p, font, foreground),
        }
    }

    /// Passes the pointer events on to the menu that owns the item, which does the tracking:
    /// each press, release, enter, and exit is emitted again for the item's ID.  `Activated`
    /// (a title's mnemonic) is passed on the same way.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the item.
    /// * `ctx` - The context used to emit the event again.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for pointer events, so they do not bubble to the menu's parents;
    /// otherwise [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::Activated { id } if *id == self.get_id() => {
                ctx.emit(event.clone());
                Propagation::Continue
            }
            Event::PointerPressed { .. }
            | Event::PointerReleased { .. }
            | Event::PointerEntered { .. }
            | Event::PointerExited { .. } => {
                ctx.emit(event.clone());
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }
}

impl MenuItem {
    /// Creates an ordinary item with a label.
    ///
    /// The item is white with black text in the engine's default font, left aligned.  Its menu
    /// gives it its position and size.
    ///
    /// # Arguments
    ///
    /// * `label` - The label; a `_` before a letter marks the mnemonic.
    ///
    /// # Returns
    ///
    /// The new item.
    pub fn new(label: impl Into<String>) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(120, ITEM_HEIGHT));

        core.set_event_mask(EventMask::POINTER_BUTTONS | EventMask::HOVER);

        let mut item = Self {
            core,
            style: TextStyle::new(theme().font.clone(), theme().text, TextJustify::Left),
            text: label.into(),
            shortcut: String::new(),
            kind: MenuItemKind::Normal,
            checked: false,
            highlighted: false,
            action: None,
            icon: String::new(),
            pending_submenu: None,
            submenu: None,
        };

        item.set_color(theme().background);
        item
    }

    /// Creates a separator: a line between groups of items.
    ///
    /// # Returns
    ///
    /// The new separator.
    pub fn separator() -> Self {
        let mut item = Self::new("");

        item.kind = MenuItemKind::Separator;
        item.set_size(size(120, SEPARATOR_HEIGHT));
        item
    }

    /// Creates a menu bar title.
    ///
    /// # Arguments
    ///
    /// * `label` - The menu's title.
    ///
    /// # Returns
    ///
    /// The new title.
    pub(crate) fn title(label: impl Into<String>) -> Self {
        let mut item = Self::new(label);

        item.kind = MenuItemKind::Title;
        item
    }

    /// Creates an item from an action: its label, shortcut text, check state, tooltip, and
    /// whether it is enabled.  A checkable action makes a check item, or a radio item if the
    /// action is in a group.
    ///
    /// The item is a copy of the action as it is now.  Bind the item to the action with
    /// `Engine::bind_widget(action, item)` to keep the two in step and to run the action when
    /// the item is chosen.
    ///
    /// # Arguments
    ///
    /// * `action` - The action to copy.
    ///
    /// # Returns
    ///
    /// The new item.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::action::{Action, StandardShortcut};
    /// use pushrod_widgets::menu::MenuItem;
    ///
    /// let save = Action::new("_Save").standard_shortcut(StandardShortcut::Save);
    /// let item = MenuItem::from_action(&save);
    ///
    /// assert_eq!(item.get_text(), "_Save");
    /// assert!(item.get_shortcut_text().ends_with("+S"));
    /// ```
    pub fn from_action(action: &Action) -> Self {
        let mut item = Self::new(action.label.clone());

        if let Some(shortcut) = &action.shortcut {
            item.shortcut = shortcut_label(shortcut);
        }

        if action.checkable {
            item.kind = if action.group.is_some() {
                MenuItemKind::Radio
            } else {
                MenuItemKind::Check
            };
            item.checked = action.checked;
        }

        item.icon = action.icon.clone().unwrap_or_default();
        item.set_tooltip(&action.tooltip);
        item.set_enabled(action.enabled);
        item
    }

    /// Sets the icon drawn in the gutter, where a check mark goes.  A checked item shows its
    /// mark instead.
    ///
    /// # Arguments
    ///
    /// * `path` - An image file, an `image_data` key, or an icon reference such as
    ///   `icon("save")`; drawn [`MENU_ICON_SIZE`] pixels square.
    ///
    /// # Returns
    ///
    /// The item, for chaining.
    #[must_use]
    pub fn icon(mut self, path: impl Into<String>) -> Self {
        self.icon = path.into();
        self
    }

    /// Returns the icon drawn in the gutter.
    ///
    /// # Returns
    ///
    /// The image path or icon reference; empty if the item has none.
    pub fn get_icon(&self) -> &str {
        &self.icon
    }

    /// Sets the icon drawn in the gutter, and invalidates the item.
    ///
    /// # Arguments
    ///
    /// * `path` - An image file, an `image_data` key, or an icon reference; empty for none.
    pub fn set_icon(&mut self, path: impl Into<String>) {
        self.icon = path.into();
        self.set_invalidated(true);
    }

    /// Sets the shortcut text shown at the right of the item, such as `"Ctrl+S"`.  The text is
    /// only a label: the key itself is the shortcut of an [`Action`].
    ///
    /// # Arguments
    ///
    /// * `text` - The shortcut text.
    ///
    /// # Returns
    ///
    /// The item, for chaining.
    #[must_use]
    pub fn shortcut_text(mut self, text: impl Into<String>) -> Self {
        self.shortcut = text.into();
        self
    }

    /// Makes this a check item: it shows a check mark while checked, and choosing it flips it.
    ///
    /// # Arguments
    ///
    /// * `checked` - Whether it starts checked.
    ///
    /// # Returns
    ///
    /// The item, for chaining.
    #[must_use]
    pub fn checkable(mut self, checked: bool) -> Self {
        self.kind = MenuItemKind::Check;
        self.checked = checked;
        self
    }

    /// Makes this a radio item: it shows a dot while selected, and choosing it selects it and
    /// clears the radio items directly above and below it (a separator ends the group).
    ///
    /// # Arguments
    ///
    /// * `checked` - Whether it starts selected.
    ///
    /// # Returns
    ///
    /// The item, for chaining.
    #[must_use]
    pub fn radio(mut self, checked: bool) -> Self {
        self.kind = MenuItemKind::Radio;
        self.checked = checked;
        self
    }

    /// Makes this item open a submenu beside it.  The submenu becomes a part of the menu the
    /// item is added to; find it afterwards with [`MenuItem::submenu_id`].
    ///
    /// # Arguments
    ///
    /// * `menu` - The submenu.  Its title is not shown; the item's label is.
    ///
    /// # Returns
    ///
    /// The item, for chaining.
    #[must_use]
    pub fn submenu(mut self, menu: Menu) -> Self {
        self.kind = MenuItemKind::Submenu;
        self.pending_submenu = Some(Box::new(menu.into_submenu()));
        self
    }

    /// Enables or disables the item.  A disabled item is drawn dimmed, and cannot be
    /// highlighted or chosen.
    ///
    /// # Arguments
    ///
    /// * `enabled` - Whether the item can be chosen.
    ///
    /// # Returns
    ///
    /// The item, for chaining.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.set_enabled(enabled);
        self
    }

    /// Sets the name reported in `Triggered { action }` when the item is chosen.  Without one,
    /// the name is the label without its mnemonic marker.
    ///
    /// # Arguments
    ///
    /// * `name` - The action name, such as `"save"`.
    ///
    /// # Returns
    ///
    /// The item, for chaining.
    #[must_use]
    pub fn action_name(mut self, name: impl Into<String>) -> Self {
        self.action = Some(name.into());
        self
    }

    /// Sets the font of the label and the shortcut text.
    ///
    /// # Arguments
    ///
    /// * `font` - The font handle.
    ///
    /// # Returns
    ///
    /// The item, for chaining.
    #[must_use]
    pub fn font(mut self, font: Font) -> Self {
        self.style.font = font;
        self
    }

    /// Sets the color of the label, the shortcut text, and the marks.
    ///
    /// # Arguments
    ///
    /// * `color` - The text color.
    ///
    /// # Returns
    ///
    /// The item, for chaining.
    #[must_use]
    pub fn font_color(mut self, color: Color) -> Self {
        self.style.font_color = color;
        self
    }

    /// Returns what the item is.
    ///
    /// # Returns
    ///
    /// The item's kind.
    pub fn kind(&self) -> MenuItemKind {
        self.kind
    }

    /// Returns the label, with its mnemonic marker.
    ///
    /// # Returns
    ///
    /// A copy of the label.
    pub fn get_text(&self) -> String {
        self.text.clone()
    }

    /// Sets the label, and invalidates the item.  The menu grows or shrinks to fit the next
    /// time it is arranged (when it next opens, at the latest).
    ///
    /// # Arguments
    ///
    /// * `text` - The new label; a `_` before a letter marks the mnemonic.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.set_invalidated(true);
    }

    /// Returns the shortcut text shown at the right of the item.
    ///
    /// # Returns
    ///
    /// A copy of the text; empty if the item shows none.
    pub fn get_shortcut_text(&self) -> String {
        self.shortcut.clone()
    }

    /// Sets the shortcut text shown at the right of the item, and invalidates the item.
    ///
    /// # Arguments
    ///
    /// * `text` - The new text; empty to show none.
    pub fn set_shortcut_text(&mut self, text: impl Into<String>) {
        self.shortcut = text.into();
        self.set_invalidated(true);
    }

    /// Returns the font of the label and the shortcut text.
    ///
    /// # Returns
    ///
    /// The font handle.
    pub fn get_font(&self) -> &Font {
        &self.style.font
    }

    /// Sets the font of the label and the shortcut text, and invalidates the item.
    ///
    /// # Arguments
    ///
    /// * `font` - The font handle.
    pub fn set_font(&mut self, font: Font) {
        self.style.font = font;
        self.set_invalidated(true);
    }

    /// Returns the color of the label, the shortcut text, and the marks.
    ///
    /// # Returns
    ///
    /// The text color.
    pub fn get_font_color(&self) -> Color {
        self.style.font_color
    }

    /// Sets the color of the label, the shortcut text, and the marks, and invalidates the item.
    /// The background is the item's color (`Widget::set_color`).
    ///
    /// # Arguments
    ///
    /// * `color` - The text color.
    pub fn set_font_color(&mut self, color: Color) {
        self.style.font_color = color;
        self.set_invalidated(true);
    }

    /// Returns whether a check item is checked or a radio item is selected.
    ///
    /// # Returns
    ///
    /// `true` while the mark is shown.
    pub fn is_checked(&self) -> bool {
        self.checked
    }

    /// Checks or unchecks the item without emitting `Toggled`, and invalidates it.  The other
    /// radio items of a group are not changed.
    ///
    /// # Arguments
    ///
    /// * `checked` - The new state.
    pub fn set_checked(&mut self, checked: bool) {
        if self.checked != checked {
            let mut visual = self.state();

            visual.set(VisualState::CHECKED, checked);
            self.checked = checked;
            self.set_state(visual);
            self.set_invalidated(true);
        }
    }

    /// Returns whether the item is highlighted: the pointer or the keyboard is on it, or (for a
    /// title) its menu is open.
    ///
    /// # Returns
    ///
    /// `true` while the item is drawn inverted.
    pub fn is_highlighted(&self) -> bool {
        self.highlighted
    }

    /// Highlights the item or removes the highlight, and invalidates it.
    ///
    /// # Arguments
    ///
    /// * `highlighted` - Whether to draw the item inverted.
    pub(crate) fn set_highlighted(&mut self, highlighted: bool) {
        if self.highlighted != highlighted {
            self.highlighted = highlighted;
            self.set_invalidated(true);
        }
    }

    /// Returns the name reported in `Triggered { action }` when the item is chosen.
    ///
    /// # Returns
    ///
    /// The name set with [`MenuItem::action_name`], or else the label without its mnemonic
    /// marker.
    pub fn get_action_name(&self) -> String {
        self.action
            .clone()
            .unwrap_or_else(|| paint::parse_mnemonic(&self.text).0)
    }

    /// Returns the submenu this item opens.
    ///
    /// # Returns
    ///
    /// The submenu's ID, or `None` if the item has no submenu or is not in a menu yet.
    pub fn submenu_id(&self) -> Option<WidgetId> {
        self.submenu
    }

    /// Returns whether the item can be highlighted and chosen.
    ///
    /// # Returns
    ///
    /// `true` unless the item is a separator or is disabled.
    pub fn is_selectable(&self) -> bool {
        self.kind != MenuItemKind::Separator && self.is_enabled()
    }

    /// Takes the submenu given with [`MenuItem::submenu`], for the menu that adds it as a part.
    ///
    /// # Returns
    ///
    /// The submenu, the first time; `None` afterwards or if the item has none.
    pub(crate) fn take_pending_submenu(&mut self) -> Option<Menu> {
        self.pending_submenu.take().map(|menu| *menu)
    }

    /// Records the ID of the submenu this item opens.
    ///
    /// # Arguments
    ///
    /// * `id` - The submenu's ID.
    pub(crate) fn set_submenu_id(&mut self, id: WidgetId) {
        self.submenu = Some(id);
    }

    /// Returns the height the item is given in its menu.
    ///
    /// # Returns
    ///
    /// [`SEPARATOR_HEIGHT`] for a separator, otherwise [`ITEM_HEIGHT`].
    pub(crate) fn wanted_height(&self) -> u32 {
        if self.kind == MenuItemKind::Separator {
            SEPARATOR_HEIGHT
        } else {
            ITEM_HEIGHT
        }
    }

    /// Returns the width the item needs to show everything.
    ///
    /// # Returns
    ///
    /// An estimate in pixels (see the menu module's `text_width`): the title with its
    /// padding, or the gutter, label, shortcut, and arrow of a menu row; `0` for a separator.
    pub(crate) fn wanted_width(&self) -> u32 {
        let font = &self.style.font;
        let label = text_width(font, &self.text);

        match self.kind {
            MenuItemKind::Separator => 0,
            MenuItemKind::Title => label + 2 * TITLE_PADDING,
            _ => {
                let shortcut = if self.shortcut.is_empty() {
                    0
                } else {
                    SHORTCUT_GAP + text_width(font, &self.shortcut)
                };
                let arrow = if self.kind == MenuItemKind::Submenu {
                    ARROW_WIDTH
                } else {
                    0
                };

                GUTTER + label + shortcut + arrow + RIGHT_PADDING
            }
        }
    }

    /// Draws a menu row: the mark in the gutter, the label, and the shortcut or submenu arrow.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the item.
    /// * `font` - The text style to take the font from.
    /// * `color` - The color of the text and the marks.
    fn paint_row(&self, p: &mut dyn Painter, font: &TextStyle, color: Color) {
        let bounds = self.get_size();
        let middle = (bounds.h / 2) as i32;
        // Right to left, the gutter is at the right and the submenu arrow at the left: places
        // are mirrored, but the check mark keeps its shape.
        let rtl = self.is_rtl();
        let place = |rect: Rect| {
            if rtl { mirror(rect, bounds.w) } else { rect }
        };
        let mark = if rtl { bounds.w as i32 - 21 } else { 0 };

        if self.checked {
            match self.kind {
                MenuItemKind::Check => {
                    // A two-pixel check mark: a short stroke down, a long stroke up.
                    for offset in 0..2 {
                        p.line(
                            point(mark + 6, middle + offset),
                            point(mark + 9, middle + 3 + offset),
                            color,
                        );
                        p.line(
                            point(mark + 9, middle + 3 + offset),
                            point(mark + 15, middle - 4 + offset),
                            color,
                        );
                    }
                }
                MenuItemKind::Radio => p.fill_rect(place(Rect::new(8, middle - 3, 6, 6)), color),
                _ => {}
            }
        } else if !self.icon.is_empty() {
            let side = MENU_ICON_SIZE.min(bounds.h);
            let gap = (GUTTER.saturating_sub(side) / 2) as i32;
            let area = place(Rect::new(gap, middle - (side / 2) as i32, side, side));

            // A missing icon leaves the gutter empty; a monochrome one takes the text color, so
            // it inverts with the highlighted row.
            let _ = image_list::draw(p, &self.icon, area, color, self.highlighted);
        }

        let right = if self.kind == MenuItemKind::Submenu {
            ARROW_WIDTH + RIGHT_PADDING
        } else {
            RIGHT_PADDING
        };
        let width = bounds.w.saturating_sub(GUTTER + right);

        if width == 0 {
            return;
        }

        let area = place(Rect::new(GUTTER as i32, 0, width, bounds.h));
        let label = TextStyle::new(font.font.clone(), color, TextJustify::Left);

        paint::text_with_mnemonic(p, area, &label, color, &self.text, Truncate::End);

        if !self.shortcut.is_empty() {
            let shortcut = TextStyle::new(font.font.clone(), color, TextJustify::Right);

            paint::text(p, area, &shortcut, color, &self.shortcut, Truncate::None);
        }

        if self.kind == MenuItemKind::Submenu {
            // A filled triangle pointing to where the submenu opens (right, or left right to
            // left), drawn as shrinking vertical lines.
            let x = (bounds.w - RIGHT_PADDING - 6) as i32;

            for step in 0..5 {
                let line_x = if rtl {
                    bounds.w as i32 - 1 - (x + step)
                } else {
                    x + step
                };

                p.line(
                    point(line_x, middle - 4 + step),
                    point(line_x, middle + 4 - step),
                    color,
                );
            }
        }
    }
}
