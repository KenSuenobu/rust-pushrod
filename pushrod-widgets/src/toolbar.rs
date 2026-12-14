// Toolbar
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

//! # Toolbar
//!
//! A row of tool buttons, one for each [`Action`], so the commands used most often are one click
//! away.  A button shows the action's icon, its text, or both; a checkable action's button stays
//! pressed while the action is checked; a disabled action's button is grayed out; and the
//! button's tooltip is the action's tooltip.
//!
//! A `Toolbar` is a [`Composite`], and every tool button is an [`ImageButton`] part, so each can
//! be retrieved by ID and restyled (font, color, text):
//!
//! ```text
//!   Toolbar
//!    ├── "item:0"         ImageButton   New
//!    ├── "item:1"         ImageButton   Bold  (a toggle)
//!    ├── "item:2"         ImageButton   Paste (disabled)
//!    ├── "overflow"       ImageButton   ">>"  hidden until the toolbar is too narrow
//!    └── "overflow_menu"  pop-up        the items that do not fit, hidden until opened
//! ```
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> AllShown
//!     AllShown --> Overflowing: the toolbar becomes too narrow
//!     Overflowing --> AllShown: the toolbar becomes wide enough
//!     Overflowing --> MenuOpen: press ">>"
//!     MenuOpen --> Overflowing: press ">>" again, or press outside
//!     MenuOpen --> Overflowing: choose an item (Triggered)
//! ```
//!
//! # Actions
//!
//! A tool button is made from an [`Action`]: [`Toolbar::action`] while building,
//! [`Toolbar::add_action`] and [`Toolbar::insert_action`] afterwards.  The button starts with the
//! action's icon, label, tooltip, enabled and checked state.  To keep it in step with the action
//! from then on, bind each button with [`Engine::bind_widget`](pushrod::engine::Engine::bind_widget);
//! [`Toolbar::bindings`] lists the pairs.  Clicking a bound button triggers the action, so
//! `Engine::on_action` runs and every other control bound to it (a menu item, say) follows.
//!
//! # Separators
//!
//! [`Toolbar::separator`] draws a gray line before the next button, to group the buttons
//! (New, Open, Save | Bold, Italic | Paste).  [`Toolbar::set_separator`] adds or removes one
//! later.  Separators are drawn by the toolbar itself, so they are not parts.
//!
//! # Overflow
//!
//! When the toolbar is too narrow for every button, the buttons that do not fit are hidden and a
//! `>>` button appears at the right.  Pressing it opens a pop-up listing the hidden items; choosing
//! one does exactly what clicking its button would.  The toolbar decides again each time its size
//! or its items change.
//!
//! # Events
//!
//! Clicking a tool button emits what the button does (`Clicked`, or `Toggled` for a checkable
//! action) and then `Triggered { id, action }`, where `id` is the button and `action` is the
//! action's name (its label, without the mnemonic marker).  Choosing an item from the overflow
//! pop-up emits the same events for the button it stands for.  `Engine::on_action` runs for the
//! bound action.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::action::Action;
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_widgets::toolbar::Toolbar;
//!
//! let mut engine: Engine<u32> = Engine::new(size(400, 300), 60);
//! let new = engine.add_action(Action::new("New").icon("new.png").tooltip("New document"));
//! let bold = engine.add_action(Action::new("Bold").icon("bold.png").checkable(false));
//! let paste = engine.add_action(Action::new("Paste").enabled(false));
//!
//! let bar = engine.add_widget(
//!     Toolbar::new()
//!         .size(400, 36)
//!         .action(&engine.action(new).unwrap().clone())
//!         .action(&engine.action(bold).unwrap().clone())
//!         .action(&engine.action(paste).unwrap().clone()),
//! );
//!
//! let toolbar = engine.widgets().get_as::<Toolbar>(bar).unwrap();
//!
//! assert_eq!(toolbar.items().len(), 3);
//!
//! for (action, button) in toolbar.bindings() {
//!     engine.bind_widget(action, button);
//! }
//!
//! engine.on_action(new, |count, _ui| *count += 1);
//! ```

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::action::{Action, ActionId};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder, TypedParts};
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx};
use pushrod::geometry::{Rect, point, size};
use pushrod::input::MouseButton;
use pushrod::paint::{self, Painter};
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};

use crate::image_button::{GAP, ImageButton, ImagePosition, PADDING};
use crate::strings;

/// The default height of a toolbar, in pixels.
pub const TOOLBAR_HEIGHT: u32 = 36;

/// The name of the list of tool-button parts: `"item:0"`, `"item:1"`, and so on.
pub const ITEM_LIST: &str = "item";

/// The name of the `>>` button part.
pub const OVERFLOW_PART: &str = "overflow";

/// The name of the overflow pop-up part.
pub const OVERFLOW_MENU_PART: &str = "overflow_menu";

/// The width of the border drawn around the toolbar, in pixels.
const BORDER: u32 = 1;

/// The space left of the first button and right of the last, in pixels.
const MARGIN_X: u32 = 6;

/// The space above and below the buttons, border included, in pixels.
const MARGIN_Y: u32 = 5;

/// The space between two buttons, in pixels.
const BUTTON_GAP: u32 = 6;

/// The extra space a separator takes between two buttons, in pixels.
const SEPARATOR_WIDTH: u32 = 8;

/// The color of a separator line.
const SEPARATOR_COLOR: Color = Color::RGB(150, 150, 150);

/// The space around a button's text, left and right together, in pixels.
const TEXT_PADDING: u32 = 18;

/// The assumed width and height of an icon, in pixels.
const ICON_SIZE: u32 = 16;

/// The width of the `>>` button, in pixels.
const OVERFLOW_WIDTH: u32 = 28;

/// The height of a row in the overflow pop-up, in pixels.
const ROW_HEIGHT: u32 = 26;

/// The narrowest the overflow pop-up is, in pixels.
const MIN_MENU_WIDTH: u32 = 96;

/// The name of the list of rows in the overflow pop-up.
const ROW_LIST: &str = "row";

/// What a tool button shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ToolButtonStyle {
    /// The icon when the action has one, otherwise its text.
    #[default]
    Auto,
    /// The icon; the text if the action has no icon.
    IconOnly,
    /// The text only.
    TextOnly,
    /// The icon beside the text; the text if the action has no icon.
    IconAndText,
    /// The text, then the icon to its right (`Run ▶`); the text if the action has no icon.
    TextAndIcon,
}

/// What a button shows once its style and its action's icon are taken into account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    /// The icon alone.
    Icon,
    /// The text alone.
    Text,
    /// The icon beside the text.
    Both,
    /// The text, then the icon to its right.
    TextThenIcon,
}

impl ToolButtonStyle {
    /// Works out what to show for an action.
    ///
    /// # Arguments
    ///
    /// * `has_icon` - Whether the action has an icon.
    ///
    /// # Returns
    ///
    /// What the button shows.
    fn resolve(self, has_icon: bool) -> Shown {
        match (self, has_icon) {
            (Self::TextOnly, _) | (_, false) => Shown::Text,
            (Self::IconAndText, true) => Shown::Both,
            (Self::TextAndIcon, true) => Shown::TextThenIcon,
            (Self::Auto | Self::IconOnly, true) => Shown::Icon,
        }
    }
}

/// What the toolbar remembers about the action behind a tool button.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ToolItem {
    /// The action.
    action: ActionId,
    /// The name reported in `Triggered { action }`.
    name: String,
    /// The icon file; empty for none.
    icon: String,
    /// Whether a separator line comes before the button.
    separator: bool,
}

impl ToolItem {
    /// Describes an action.
    ///
    /// # Arguments
    ///
    /// * `action` - The action.
    ///
    /// # Returns
    ///
    /// The item.
    fn of(action: &Action) -> Self {
        Self {
            action: action.id,
            name: paint::parse_mnemonic(&action.label).0,
            icon: action.icon.clone().unwrap_or_default(),
            separator: false,
        }
    }
}

/// A [`Toolbar`]'s parts by role.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ToolbarParts {
    /// The tool buttons, left to right: [`ImageButton`]s.
    pub items: Vec<WidgetId>,
    /// The `>>` button; hidden unless some items do not fit.
    pub overflow: WidgetId,
    /// The overflow pop-up.
    pub overflow_menu: WidgetId,
}

/// Something that happened to the toolbar, applied the next time its parts are synced (when the
/// toolbar can reach its parts through the cache).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    /// The `>>` button was clicked.
    ToggleOverflow,
    /// A row of the pop-up was chosen; the pop-up remembers which.
    Choose,
}

/// An estimate of the width of a text, in pixels.
///
/// # Arguments
///
/// * `size` - The font size.
/// * `text` - The text; a mnemonic marker (`_`) is not counted.
///
/// # Returns
///
/// The width in pixels.
fn text_width(size: u16, text: &str) -> u32 {
    let per_character = (u32::from(size) * 5).div_ceil(8).max(6);

    paint::parse_mnemonic(text).0.chars().count() as u32 * per_character
}

/// Works out the width a button needs.
///
/// # Arguments
///
/// * `button` - The button.
/// * `height` - The height of the row the button is in.
///
/// # Returns
///
/// The width in pixels.
fn wanted_width(button: &ImageButton, height: u32) -> u32 {
    let has_image = !button.image().is_empty();
    let text = match button.get_position() {
        ImagePosition::Only => 0,
        _ => text_width(button.get_font().size(), &button.get_text()),
    };
    let gap = if has_image && text > 0 { GAP } else { 0 };
    let image = if has_image { ICON_SIZE } else { 0 };

    let wanted = if text > 0 {
        TEXT_PADDING + image + gap + text
    } else {
        2 * PADDING + image
    };

    wanted.max(height)
}

/// Makes a tool button from an action.
///
/// # Arguments
///
/// * `action` - The action: its label, icon, tooltip, enabled and checked state are copied.
/// * `style` - What the button shows.
/// * `height` - The height of the button.
///
/// # Returns
///
/// The button.
fn tool_button(action: &Action, style: ToolButtonStyle, height: u32) -> ImageButton {
    let icon = action.icon.clone().unwrap_or_default();
    let mut button = ImageButton::new(icon.clone(), action.label.clone());

    if action.checkable {
        button = button.toggle();
        button.set_checked(action.checked);
    }

    button.set_tooltip(&action.tooltip);
    button.set_enabled(action.enabled);
    apply_style(&mut button, &icon, style);

    let width = wanted_width(&button, height);

    button.size(width, height)
}

/// Applies a style to a button, changing only what differs.
///
/// # Arguments
///
/// * `button` - The button.
/// * `icon` - The action's icon; empty for none.
/// * `style` - What the button shows.
fn apply_style(button: &mut ImageButton, icon: &str, style: ToolButtonStyle) {
    let (image, position) = match style.resolve(!icon.is_empty()) {
        Shown::Icon => (icon, ImagePosition::Only),
        Shown::Text => ("", ImagePosition::Left),
        Shown::Both => (icon, ImagePosition::Left),
        Shown::TextThenIcon => (icon, ImagePosition::Right),
    };

    if button.image() != image {
        button.set_image(image);
    }

    if button.get_position() != position {
        button.set_position(position);
    }
}

/// A row of tool buttons made from actions.
///
/// See the [module documentation](self) for the buttons, the overflow menu, and the events.
///
/// ```text
///   ┌──────────────────────────────────────────┐
///   │ [New] [Open] [Save] [ Bold ] [Paste]  >> │   Bold is checked; Paste is disabled
///   └──────────────────────────────────────────┘
/// ```
///
/// # Examples
///
/// ```rust
/// use pushrod::action::Action;
/// use pushrod::engine::Engine;
/// use pushrod::geometry::size;
/// use pushrod_widgets::toolbar::{ToolButtonStyle, Toolbar};
///
/// let mut engine: Engine<()> = Engine::new(size(400, 300), 60);
/// let save = engine.add_action(Action::new("Save"));
/// let save = engine.action(save).unwrap().clone();
///
/// let bar = engine.add_widget(
///     Toolbar::new()
///         .size(400, 36)
///         .button_style(ToolButtonStyle::TextOnly)
///         .action(&save),
/// );
///
/// assert_eq!(engine.widgets().get_as::<Toolbar>(bar).unwrap().items().len(), 1);
/// ```
#[derive(Debug)]
pub struct Toolbar {
    core: WidgetCore,
    parts: PartList,
    /// The actions given to the builder, until the toolbar is added to a cache.
    pending: Vec<(Action, bool)>,
    /// Whether the next action given to the builder starts after a separator.
    pending_separator: bool,
    /// What the toolbar knows about each tool button, in the same order as the buttons.
    items: Vec<ToolItem>,
    style: ToolButtonStyle,
    requests: Vec<Request>,
    /// The width of each tool button, refreshed when the parts are synced.
    widths: Vec<u32>,
    /// How many tool buttons are shown; the rest are in the overflow pop-up.
    shown: usize,
    /// The width of the overflow pop-up, refreshed when it opens.
    menu_width: u32,
}

impl Default for Toolbar {
    /// Creates an empty toolbar; the same as [`Toolbar::new`].
    ///
    /// # Returns
    ///
    /// The new toolbar.
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Toolbar {
    /// Returns the toolbar's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the toolbar's shared state, mutably.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the toolbar to assistive technology.
    ///
    /// # Returns
    ///
    /// A group named "Toolbar".
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group).with_name(&strings::text(strings::TOOLBAR))
    }

    /// Draws the toolbar's background and border; the buttons draw themselves.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter for the toolbar's texture.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();

        paint::fill(p, style.background.unwrap_or(self.get_color()));
        paint::border(
            p,
            self.get_size(),
            style.border_color.unwrap_or(Color::BLACK),
            style.border_width.unwrap_or(BORDER as u8),
        );

        // A separator is a gray line between two buttons, inside the margins.
        let lefts = self.lefts();
        let bottom = self.get_size().h.saturating_sub(MARGIN_Y + 1) as i32;

        for (i, item) in self.items.iter().enumerate().take(self.shown) {
            if item.separator && i > 0 {
                let x = lefts[i] - (BUTTON_GAP as i32);

                p.line(
                    point(x, MARGIN_Y as i32 + 1),
                    point(x, bottom),
                    SEPARATOR_COLOR,
                );
            }
        }
    }

    /// Returns the toolbar as a [`Composite`].
    ///
    /// # Returns
    ///
    /// The toolbar.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the toolbar as a mutable [`Composite`].
    ///
    /// # Returns
    ///
    /// The toolbar.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for Toolbar {
    /// Creates the tool buttons, the `>>` button, and the overflow pop-up.
    ///
    /// # Arguments
    ///
    /// * `parts` - Receives the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let height = self.button_height();

        for (action, separator) in std::mem::take(&mut self.pending) {
            let mut item = ToolItem::of(&action);

            item.separator = separator;
            self.items.push(item);
            parts.add(
                format!("{ITEM_LIST}:{}", self.items.len() - 1),
                tool_button(&action, self.style, height),
            );
        }

        let mut overflow = ImageButton::new("", ">>").size(OVERFLOW_WIDTH, height);

        overflow.set_tooltip("More");
        overflow.set_hidden(true);
        parts.add(OVERFLOW_PART, overflow);
        parts.add(OVERFLOW_MENU_PART, OverflowMenu::new());
    }

    /// Returns the parts.
    ///
    /// # Returns
    ///
    /// The part list.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the parts, mutably.
    ///
    /// # Returns
    ///
    /// The part list.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Applies the style, decides which buttons fit, and carries out what was asked of the
    /// overflow pop-up.
    ///
    /// # Arguments
    ///
    /// * `cache` - Reaches the parts.
    /// * `ctx` - Queues the events a chosen overflow item generates.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let parts = self.typed_parts();
        let height = self.button_height();

        for (button, item) in parts.items.iter().zip(&self.items) {
            if let Some(button) = cache.get_as_mut::<ImageButton>(*button) {
                apply_style(button, &item.icon, self.style);
            }
        }

        self.widths = parts
            .items
            .iter()
            .map(|&id| {
                cache
                    .get_as::<ImageButton>(id)
                    .map_or(0, |button| wanted_width(button, height))
            })
            .collect();
        self.shown = self.count_shown();

        for (i, &id) in parts.items.iter().enumerate() {
            if let Some(button) = cache.get_mut(id)
                && button.is_hidden() != (i >= self.shown)
            {
                button.set_hidden(i >= self.shown);
            }
        }

        let overflowing = self.shown < parts.items.len();

        if let Some(button) = cache.get_mut(parts.overflow)
            && button.is_hidden() == overflowing
        {
            button.set_hidden(!overflowing);
        }

        if !overflowing {
            cache.close_popup(parts.overflow_menu);
        }

        for request in std::mem::take(&mut self.requests) {
            self.apply(cache, ctx, &parts, request);
        }
    }

    /// Places the tool buttons that fit, and the `>>` button after them.
    ///
    /// # Returns
    ///
    /// Each visible part and its rectangle, relative to the toolbar.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let height = self.button_height();
        let lefts = self.lefts();
        let mut placed = Vec::new();

        for (i, id) in self.parts.list(ITEM_LIST).into_iter().enumerate() {
            let width = self.widths.get(i).copied().unwrap_or(0);

            if i < self.shown {
                placed.push((id, Rect::new(lefts[i], MARGIN_Y as i32, width, height)));
            }
        }

        if let Some(id) = self.parts.get(OVERFLOW_PART) {
            let at = (self.get_size().w.saturating_sub(MARGIN_X + OVERFLOW_WIDTH)) as i32;

            placed.push((id, Rect::new(at, MARGIN_Y as i32, OVERFLOW_WIDTH, height)));
        }

        if let Some(id) = self.parts.get(OVERFLOW_MENU_PART) {
            let at = (self.get_size().w.saturating_sub(MARGIN_X + self.menu_width)) as i32;
            let rows = self.items.len().saturating_sub(self.shown) as u32;

            placed.push((
                id,
                Rect::new(
                    at,
                    self.get_size().h.saturating_sub(BORDER) as i32,
                    self.menu_width,
                    rows * ROW_HEIGHT + 2 * BORDER,
                ),
            ));
        }

        placed
    }

    /// Follows the tool buttons and the overflow pop-up: a click on a tool button emits
    /// `Triggered`; the `>>` button opens the pop-up; a chosen row triggers its item.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `ctx` - Queues the events the toolbar generates.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        let items = self.parts.list(ITEM_LIST);

        if let Some(index) = items.iter().position(|&item| item == part) {
            if matches!(
                event,
                Event::Toggled { .. }
                    | Event::Clicked {
                        button: MouseButton::Left,
                        ..
                    }
            ) && let Some(item) = self.items.get(index)
            {
                ctx.emit(Event::Triggered {
                    id: part,
                    action: item.name.clone(),
                });
            }

            return;
        }

        let request = match event {
            Event::Clicked {
                button: MouseButton::Left,
                ..
            } if self.parts.get(OVERFLOW_PART) == Some(part) => Request::ToggleOverflow,
            Event::SelectionChanged { .. } if self.parts.get(OVERFLOW_MENU_PART) == Some(part) => {
                Request::Choose
            }
            _ => return,
        };

        self.requests.push(request);
        self.request_arrange_parts();
    }
}

impl TypedParts for Toolbar {
    type Parts = ToolbarParts;

    /// Returns the toolbar's parts by role.
    ///
    /// # Returns
    ///
    /// The tool buttons, the `>>` button, and the pop-up; the last two are the toolbar's own ID
    /// before the toolbar is added to a `WidgetCache`.
    fn typed_parts(&self) -> ToolbarParts {
        let find = |name: &str| self.parts.get(name).unwrap_or(self.get_id());

        ToolbarParts {
            items: self.parts.list(ITEM_LIST),
            overflow: find(OVERFLOW_PART),
            overflow_menu: find(OVERFLOW_MENU_PART),
        }
    }
}

impl Toolbar {
    /// Creates an empty toolbar, 400 pixels wide, at the window's upper left-hand corner.
    ///
    /// # Returns
    ///
    /// The new toolbar.
    pub fn new() -> Self {
        let mut toolbar = Self {
            core: WidgetCore::new(point(0, 0), size(400, TOOLBAR_HEIGHT)),
            parts: PartList::new(),
            pending: Vec::new(),
            pending_separator: false,
            items: Vec::new(),
            style: ToolButtonStyle::Auto,
            requests: Vec::new(),
            widths: Vec::new(),
            shown: 0,
            menu_width: MIN_MENU_WIDTH,
        };

        toolbar.set_color(Color::WHITE);
        toolbar
    }

    /// Sets where the toolbar is, relative to its parent.
    ///
    /// # Arguments
    ///
    /// * `x` - The horizontal position.
    /// * `y` - The vertical position.
    ///
    /// # Returns
    ///
    /// The toolbar, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the toolbar's size.
    ///
    /// # Arguments
    ///
    /// * `width` - The width in pixels.
    /// * `height` - The height in pixels; the buttons fill it, inside the border.
    ///
    /// # Returns
    ///
    /// The toolbar, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets what the tool buttons show.
    ///
    /// # Arguments
    ///
    /// * `style` - The style; [`ToolButtonStyle::Auto`] until set.
    ///
    /// # Returns
    ///
    /// The toolbar, for chaining.
    #[must_use]
    pub fn button_style(mut self, style: ToolButtonStyle) -> Self {
        self.style = style;
        self
    }

    /// Adds a tool button for an action at the end of the toolbar, while building it.
    ///
    /// # Arguments
    ///
    /// * `action` - The action, as registered with `Engine::add_action`.
    ///
    /// # Returns
    ///
    /// The toolbar, for chaining.
    #[must_use]
    pub fn action(mut self, action: &Action) -> Self {
        let separator = std::mem::take(&mut self.pending_separator);

        self.pending.push((action.clone(), separator));
        self
    }

    /// Puts a separator line before the next action added with [`Toolbar::action`], to group the
    /// buttons.  A separator before the first button is ignored.
    ///
    /// # Returns
    ///
    /// The toolbar, for chaining.
    #[must_use]
    pub fn separator(mut self) -> Self {
        self.pending_separator = true;
        self
    }

    /// Puts a separator line before a tool button, or takes it away.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache the toolbar is in.
    /// * `bar` - The toolbar.
    /// * `index` - The position of the button the separator comes before.
    /// * `separator` - `true` for a separator, `false` for none.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the separator is set.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist; [`Error::Composite`] if it is not a
    /// `Toolbar` or has no button at `index`.
    pub fn set_separator(
        cache: &mut WidgetCache,
        bar: WidgetId,
        index: usize,
        separator: bool,
    ) -> Result<()> {
        if index >= Self::checked(cache, bar)?.items.len() {
            return Err(Error::composite(bar, format!("has no item {index}")));
        }

        if let Some(owner) = cache.get_as_mut::<Toolbar>(bar) {
            owner.items[index].separator = separator;
            owner.set_invalidated(true);
        }

        cache.arrange_parts(bar)?;
        Ok(())
    }

    /// Returns the tool buttons, left to right.
    ///
    /// # Returns
    ///
    /// The IDs of the [`ImageButton`] parts; empty before the toolbar is added to a
    /// `WidgetCache`.
    pub fn items(&self) -> Vec<WidgetId> {
        self.parts.list(ITEM_LIST)
    }

    /// Returns each tool button with the action it was made from, for
    /// `Engine::bind_widget`.
    ///
    /// # Returns
    ///
    /// Pairs of an action and its button, in toolbar order.
    pub fn bindings(&self) -> Vec<(ActionId, WidgetId)> {
        self.items
            .iter()
            .zip(self.items())
            .map(|(item, button)| (item.action, button))
            .collect()
    }

    /// Returns the action behind a tool button.
    ///
    /// # Arguments
    ///
    /// * `button` - The ID of a tool button.
    ///
    /// # Returns
    ///
    /// The action, or `None` if `button` is not one of this toolbar's tool buttons.
    pub fn action_of(&self, button: WidgetId) -> Option<ActionId> {
        let index = self.items().iter().position(|&item| item == button)?;

        self.items.get(index).map(|item| item.action)
    }

    /// Returns what the tool buttons show.
    ///
    /// # Returns
    ///
    /// The style.
    pub fn get_button_style(&self) -> ToolButtonStyle {
        self.style
    }

    /// Sets what the tool buttons show; the buttons follow the next time the parts are arranged.
    ///
    /// # Arguments
    ///
    /// * `style` - The style.
    pub fn set_button_style(&mut self, style: ToolButtonStyle) {
        self.style = style;
        self.request_arrange_parts();
    }

    /// Returns how many tool buttons are shown in the bar; the rest are in the overflow pop-up.
    ///
    /// # Returns
    ///
    /// The count, as of the last time the parts were arranged.
    pub fn shown_count(&self) -> usize {
        self.shown
    }

    /// Returns whether some tool buttons are in the overflow pop-up.
    ///
    /// # Returns
    ///
    /// `true` if the `>>` button is shown.
    pub fn is_overflowing(&self) -> bool {
        self.shown < self.items.len()
    }

    /// Adds a tool button for an action at the end of a toolbar.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache the toolbar is in.
    /// * `bar` - The toolbar.
    /// * `action` - The action, as registered with `Engine::add_action`.
    ///
    /// # Returns
    ///
    /// The ID of the new tool button.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist; [`Error::Composite`] if it is not a
    /// `Toolbar`.
    pub fn add_action(cache: &mut WidgetCache, bar: WidgetId, action: &Action) -> Result<WidgetId> {
        Self::insert_action(cache, bar, usize::MAX, action)
    }

    /// Inserts a tool button for an action into a toolbar.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache the toolbar is in.
    /// * `bar` - The toolbar.
    /// * `index` - Where the button goes; the end if it is past the last button.
    /// * `action` - The action, as registered with `Engine::add_action`.
    ///
    /// # Returns
    ///
    /// The ID of the new tool button.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist; [`Error::Composite`] if it is not a
    /// `Toolbar`.
    pub fn insert_action(
        cache: &mut WidgetCache,
        bar: WidgetId,
        index: usize,
        action: &Action,
    ) -> Result<WidgetId> {
        let owner = Self::checked(cache, bar)?;
        let index = index.min(owner.items.len());
        let button = tool_button(action, owner.style, owner.button_height());
        let id = cache.insert_list_part(bar, ITEM_LIST, index, Box::new(button))?;

        if let Some(owner) = cache.get_as_mut::<Toolbar>(bar) {
            owner.items.insert(index, ToolItem::of(action));
        }

        cache.arrange_parts(bar)?;
        Ok(id)
    }

    /// Removes a tool button from a toolbar.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache the toolbar is in.
    /// * `bar` - The toolbar.
    /// * `index` - The position of the button.
    ///
    /// # Returns
    ///
    /// The ID of the button that was removed.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist; [`Error::Composite`] if it is not a
    /// `Toolbar` or has no button at `index`.
    pub fn remove_item(cache: &mut WidgetCache, bar: WidgetId, index: usize) -> Result<WidgetId> {
        if index >= Self::checked(cache, bar)?.items.len() {
            return Err(Error::composite(bar, format!("has no item {index}")));
        }

        let id = cache.remove_list_part(bar, ITEM_LIST, index)?;

        if let Some(owner) = cache.get_as_mut::<Toolbar>(bar) {
            owner.items.remove(index);
        }

        cache.arrange_parts(bar)?;
        Ok(id)
    }

    /// Looks up a toolbar in the cache.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache.
    /// * `bar` - The ID of the toolbar.
    ///
    /// # Returns
    ///
    /// The toolbar.
    fn checked(cache: &WidgetCache, bar: WidgetId) -> Result<&Toolbar> {
        if cache.get(bar).is_none() {
            return Err(Error::UnknownWidget { id: bar });
        }

        cache
            .get_as::<Toolbar>(bar)
            .ok_or_else(|| Error::composite(bar, "is not a Toolbar"))
    }

    /// Returns the height of a tool button: the toolbar's, inside its border.
    ///
    /// # Returns
    ///
    /// The height in pixels.
    fn button_height(&self) -> u32 {
        self.get_size().h.saturating_sub(2 * MARGIN_Y)
    }

    /// Works out where each tool button starts, as if all of them were shown: a margin, then
    /// each button followed by a gap, with extra room before a button that has a separator.
    ///
    /// # Returns
    ///
    /// The left edge of each button, relative to the toolbar.
    fn lefts(&self) -> Vec<i32> {
        let mut x = MARGIN_X as i32;
        let mut lefts = Vec::with_capacity(self.widths.len());

        for (i, width) in self.widths.iter().enumerate() {
            if i > 0 && self.items.get(i).is_some_and(|item| item.separator) {
                x += SEPARATOR_WIDTH as i32;
            }

            lefts.push(x);
            x += (*width + BUTTON_GAP) as i32;
        }

        lefts
    }

    /// Counts the tool buttons that fit.  If they do not all fit, the `>>` button takes room too.
    ///
    /// # Returns
    ///
    /// The number of buttons shown, from the left.
    fn count_shown(&self) -> usize {
        let lefts = self.lefts();
        let right = |i: usize| lefts[i] + self.widths[i] as i32;
        let room = self.get_size().w as i32 - MARGIN_X as i32;

        match lefts.len() {
            0 => 0,
            n if right(n - 1) <= room => n,
            _ => (0..lefts.len())
                .take_while(|&i| right(i) <= room - OVERFLOW_WIDTH as i32 - BUTTON_GAP as i32)
                .count(),
        }
    }

    /// Carries out a request.
    ///
    /// # Arguments
    ///
    /// * `cache` - Reaches the parts.
    /// * `ctx` - Queues the events a chosen item generates.
    /// * `parts` - The parts.
    /// * `request` - What was asked.
    fn apply(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        parts: &ToolbarParts,
        request: Request,
    ) {
        match request {
            Request::ToggleOverflow if cache.is_popup_open(parts.overflow_menu) => {
                cache.close_popup(parts.overflow_menu);
            }
            Request::ToggleOverflow => self.open_overflow(cache, parts),
            Request::Choose => {
                let row = cache
                    .get_as_mut::<OverflowMenu>(parts.overflow_menu)
                    .and_then(|menu| menu.chosen.take());

                cache.close_popups();

                if let Some(row) = row {
                    self.choose(cache, ctx, parts, row);
                }
            }
        }
    }

    /// Fills the overflow pop-up with a row for each hidden button, and opens it.
    ///
    /// # Arguments
    ///
    /// * `cache` - Reaches the parts.
    /// * `parts` - The parts.
    fn open_overflow(&mut self, cache: &mut WidgetCache, parts: &ToolbarParts) {
        let height = ROW_HEIGHT;
        let mut width = MIN_MENU_WIDTH;
        let mut rows = Vec::new();

        for &id in parts.items.iter().skip(self.shown) {
            let Some(original) = cache.get_as::<ImageButton>(id) else {
                continue;
            };
            let text = original.get_text();
            let image = original.image().to_string();
            let (checked, enabled) = (original.is_checked(), original.is_enabled());
            let mut row = ImageButton::new(image.clone(), text.clone());

            row.set_position(ImagePosition::Left);
            row.set_checked(checked);
            row.set_enabled(enabled);
            row.set_tooltip(original.tooltip());

            let wanted = 2 * PADDING + 2 * BORDER + text_width(row.get_font().size(), &text);
            let wanted = wanted + if image.is_empty() { 0 } else { ICON_SIZE + GAP };

            width = width.max(wanted);
            rows.push(row.size(width, height));
        }

        self.menu_width = width;

        let menu = parts.overflow_menu;

        while cache.remove_list_part(menu, ROW_LIST, 0).is_ok() {}

        for row in rows {
            // A row that cannot be added is left out; the rest of the menu still builds.
            let _ = cache.insert_list_part(
                menu,
                ROW_LIST,
                usize::MAX,
                Box::new(row.size(width - 2 * BORDER, height)),
            );
        }

        // The pop-up is placed when the parts are arranged, which needs the width just set.
        if let Some(menu) = cache.get_as_mut::<OverflowMenu>(menu) {
            menu.width = width;
        }

        // Arranging fails only when the widget is gone or has no parts; there is then nothing to place.
        let _ = cache.arrange_parts(self.get_id());

        // The toolbar and the pop-up exist, and the pop-up was closed, so opening cannot fail.
        let _ = cache.open_popup(menu, self.get_id());
    }

    /// Does what clicking a hidden button would: emits its click or toggle, then `Triggered`.
    ///
    /// # Arguments
    ///
    /// * `cache` - Reaches the buttons.
    /// * `ctx` - Queues the events.
    /// * `parts` - The parts.
    /// * `row` - The chosen row of the overflow pop-up.
    fn choose(
        &self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        parts: &ToolbarParts,
        row: usize,
    ) {
        let index = self.shown + row;
        let (Some(&id), Some(item)) = (parts.items.get(index), self.items.get(index)) else {
            return;
        };
        let Some(button) = cache.get_as_mut::<ImageButton>(id) else {
            return;
        };

        if !button.is_enabled() {
            return;
        }

        if button.behavior().contains(Behavior::TOGGLE) {
            let checked = !button.is_checked();

            button.set_checked(checked);
            ctx.emit(Event::Toggled { id, checked });
        } else {
            ctx.emit(Event::Clicked {
                id,
                button: MouseButton::Left,
                count: 1,
            });
        }

        ctx.emit(Event::Triggered {
            id,
            action: item.name.clone(),
        });
    }
}

/// The pop-up that lists the tool buttons that do not fit.  Each row is an [`ImageButton`] part;
/// choosing one remembers its number and emits `SelectionChanged`, which the toolbar turns into
/// what clicking the real button does.
#[derive(Debug)]
struct OverflowMenu {
    core: WidgetCore,
    parts: PartList,
    /// The width of the pop-up, set by the toolbar when it opens.
    width: u32,
    /// The row that was chosen, until the toolbar acts on it.
    chosen: Option<usize>,
}

impl OverflowMenu {
    /// Creates a closed, empty pop-up.
    ///
    /// # Returns
    ///
    /// The pop-up.
    fn new() -> Self {
        let core = WidgetCore::new(point(0, 0), size(MIN_MENU_WIDTH, ROW_HEIGHT));
        let mut menu = Self {
            core,
            parts: PartList::new(),
            width: MIN_MENU_WIDTH,
            chosen: None,
        };

        menu.set_color(Color::WHITE);
        menu.set_behavior(Behavior::OVERLAY);
        menu.set_hidden(true);
        menu
    }
}

impl Widget for OverflowMenu {
    /// Returns the pop-up's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the pop-up's shared state, mutably.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the pop-up to assistive technology.
    ///
    /// # Returns
    ///
    /// A group named "More tools".
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group).with_name(&strings::text(strings::MORE_TOOLS))
    }

    /// Draws the pop-up's background and border; the rows draw themselves.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter for the pop-up's texture.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, self.get_color());
        paint::border(p, self.get_size(), Color::BLACK, BORDER as u8);
    }

    /// Returns the pop-up as a [`Composite`].
    ///
    /// # Returns
    ///
    /// The pop-up.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the pop-up as a mutable [`Composite`].
    ///
    /// # Returns
    ///
    /// The pop-up.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for OverflowMenu {
    /// Adds nothing: the toolbar fills the pop-up with rows when it opens.
    ///
    /// # Arguments
    ///
    /// * `_parts` - Unused.
    fn build(&mut self, _parts: &mut PartsBuilder) {}

    /// Returns the parts.
    ///
    /// # Returns
    ///
    /// The part list.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the parts, mutably.
    ///
    /// # Returns
    ///
    /// The part list.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Shows the pop-up only while it is open.
    ///
    /// # Arguments
    ///
    /// * `cache` - Tells whether the pop-up is open.
    /// * `_ctx` - Unused.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        let open = cache.is_popup_open(self.get_id());

        if self.is_hidden() == open {
            self.set_hidden(!open);
        }
    }

    /// Stacks the rows from top to bottom inside the border.
    ///
    /// # Returns
    ///
    /// Each row and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        self.parts
            .list(ROW_LIST)
            .into_iter()
            .enumerate()
            .map(|(i, id)| {
                let y = BORDER as i32 + (i as u32 * ROW_HEIGHT) as i32;

                (
                    id,
                    Rect::new(
                        BORDER as i32,
                        y,
                        self.width.saturating_sub(2 * BORDER),
                        ROW_HEIGHT,
                    ),
                )
            })
            .collect()
    }

    /// Turns a click on a row into `SelectionChanged`, remembering the row.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `ctx` - Queues the event the pop-up generates.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        if !matches!(
            event,
            Event::Clicked {
                button: MouseButton::Left,
                ..
            }
        ) {
            return;
        }

        if let Some(row) = self.parts.list(ROW_LIST).iter().position(|&r| r == part) {
            self.chosen = Some(row);
            ctx.emit(Event::SelectionChanged { id: self.get_id() });
        }
    }
}
