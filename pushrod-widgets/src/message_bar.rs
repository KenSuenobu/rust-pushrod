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

//! # Message Bar
//!
//! A banner at the top of a form for a message that does not need to block the window, such as
//! "Connection lost. Retrying in 5 s."  A modal alert would stop the user; a message bar tells
//! them and stays out of the way.
//!
//! `MessageBar` is a [`Composite`]: an information icon, the message, optional action buttons,
//! and a close box, all ordinary parts (see [`MessageBarParts`]) that can be retrieved and
//! restyled (font, color, text).
//!
//! ```text
//!   MessageBar
//!    ├── "icon"      circled "i"
//!    ├── "message"   Text
//!    ├── "button:0"  Button   (one per action, added with `button` or `add_button`)
//!    └── "close"     Button   ("x")
//! ```
//!
//! The bar **slides in and out by animating its height**, over [`DEFAULT_DURATION`] with
//! ease-out.  Its parts are shown once it is fully open and hidden while it is sliding or
//! closed.  A parent with a layout (such as a `Column`) moves the siblings below it.  With
//! reduced motion on (`Engine::set_reduced_motion`) it opens and closes at once.
//!
//! - [`MessageBar::show`] and [`MessageBar::hide`] slide the bar open or closed.
//! - The close box slides the bar closed.
//! - [`MessageBar::set_open`] and the `open` property change it at once, without animation.
//!
//! A click on an action button or on the close box emits `Clicked { id }` with the ID of that
//! button (the IDs are in [`MessageBarParts`]), so `on_click(id, ..)` on a part's ID runs the
//! application's reaction.  Showing and hiding the bar from the application emit no event.
//!
//! ```mermaid
//! flowchart LR
//!   S[show] --> O[height grows, 180 ms]
//!   O --> P[parts shown]
//!   B[action button] --> C[Clicked]
//!   X[close box] --> C
//!   X --> H[height shrinks, 180 ms]
//!   H --> Q[parts hidden]
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod_widgets::message_bar::MessageBar;
//!
//! let bar = MessageBar::new("Connection lost. Retrying in 5 s.")
//!     .button("Retry now")
//!     .at(10, 10)
//!     .size(420, 36);
//!
//! assert!(bar.is_open());
//! ```

use crate::theme::theme;
use pushrod::accessibility::{AccessInfo, Role};
use pushrod::animation::{DEFAULT_DURATION, Easing};
use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::composite::{Composite, PartList, PartsBuilder, TypedParts};
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx};
use pushrod::font::Font;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::MouseButton;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::widget::{Widget, WidgetCore, WidgetId};

use crate::button::Button;
use crate::radio_button::RadioButton;
use crate::text::Text;

/// The default height of an open message bar, in pixels.
pub const BAR_HEIGHT: u32 = 36;

/// The default background in the classic theme: a pale yellow.  A bar is built with the current
/// theme's [`notice`](crate::theme::Theme::notice) color.
pub const BAR_COLOR: Color = Color::RGBA(255, 244, 200, 255);

/// The width of each action button, in pixels.
pub const BUTTON_WIDTH: u32 = 100;

/// The width and height of the close box, in pixels.
pub const CLOSE_SIZE: u32 = 28;

/// The height of an action button, in pixels.
const BUTTON_HEIGHT: u32 = 24;

/// The space around the contents and between the buttons, in pixels.
const PADDING: i32 = 10;

/// The icon's diameter, in pixels.  Odd, so the circle has a center pixel.
const ICON_SIZE: u32 = 19;

/// The list of parts that holds the action buttons (`"button:0"`, `"button:1"`, ...).
const BUTTON_LIST: &str = "button";

/// A [`MessageBar`]'s parts by role.  Get them with [`TypedParts::typed_parts`].
///
/// # Examples
///
/// ```rust
/// use pushrod::cache::WidgetCache;
/// use pushrod::composite::TypedParts;
/// use pushrod::geometry::size;
/// use pushrod::root_widget::RootWidget;
/// use pushrod_widgets::message_bar::MessageBar;
///
/// let mut cache = WidgetCache::new();
/// cache.add(Box::new(RootWidget::new(size(480, 320))));
///
/// let bar = cache.add(Box::new(MessageBar::new("Saved").button("Undo")));
/// let parts = cache.get_as::<MessageBar>(bar).unwrap().typed_parts();
///
/// assert_eq!(parts.buttons.len(), 1);
/// assert_eq!(cache.part(bar, "close"), Some(parts.close));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MessageBarParts {
    /// The icon: a circled `i`.
    pub icon: WidgetId,
    /// The message: a [`Text`].
    pub message: WidgetId,
    /// The action buttons, left to right: [`Button`]s.
    pub buttons: Vec<WidgetId>,
    /// The close box: a [`Button`] captioned `x`.
    pub close: WidgetId,
}

/// A dismissible banner for a message that does not block the window.
///
/// See the [module documentation](self) for its behavior.
#[derive(Debug)]
pub struct MessageBar {
    core: WidgetCore,
    parts: PartList,
    message: String,
    /// The action captions given to the builder, until the bar is added to a cache.
    pending: Vec<String>,
    /// The height the bar has when open.
    full_height: u32,
    /// Whether the bar is open (or sliding open).
    open: bool,
}

impl Widget for MessageBar {
    /// Returns the message bar's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the message bar's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<pushrod::properties::Property> {
        let mut list = pushrod::properties::core_properties(self);

        list.push(pushrod::properties::Property::text(
            "message",
            self.message.clone(),
        ));
        list.push(pushrod::properties::Property::bool("open", self.open));

        list
    }

    /// Sets a property by name; the widget's own (`message`, `open`), or else a core property.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed, `false` if the widget already had it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`] if there is no such property, it is read only, or the
    /// value is the wrong kind.
    fn set_property(
        &mut self,
        name: &str,
        value: &pushrod::registry::PropertyValue,
    ) -> Result<bool> {
        use pushrod::properties::{expect_bool, expect_text, set_core_property, track};

        match name {
            "message" => {
                let text = expect_text(name, value)?.to_string();

                track(self, |w| w.set_message(text))
            }
            "open" => {
                let open = expect_bool(name, value)?;

                track(self, |w| w.set_open(open))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the bar to assistive technology.
    ///
    /// # Returns
    ///
    /// A group named after the message.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group).with_name(&self.message)
    }

    /// Draws the background and a one-pixel border; the parts draw themselves on top.  A
    /// style's `background`, `border_color`, and `border_width` (zero draws none) restyle it.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the bar.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();

        paint::fill(p, style.background.unwrap_or(self.get_color()));

        let width = style.border_width.unwrap_or(theme().border_width);

        if width > 0 {
            paint::border(
                p,
                self.get_size(),
                style.border_color.unwrap_or(theme().border),
                width,
            );
        }
    }

    /// Returns the bar as a [`Composite`].
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the bar as a mutable [`Composite`].
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for MessageBar {
    /// Creates the icon, the message, the action buttons given to the builder, and the close
    /// box.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let color = self.get_color();
        let mut icon = InfoIcon::new();

        icon.set_color(color);
        parts.add("icon", icon);

        let mut message = Text::new(self.message.clone());

        message.set_color(color);
        parts.add("message", message);

        for (index, label) in std::mem::take(&mut self.pending).into_iter().enumerate() {
            parts.add(format!("{BUTTON_LIST}:{index}"), Button::new(label));
        }

        parts.add("close", Button::new("x"));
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

    /// Shows the parts while the bar is fully open and hides them while it slides or is
    /// closed, and gives the icon and message the bar's color.  A part that held the keyboard
    /// focus when it was hidden loses it.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `_ctx` - Not used.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        let shown = self.get_size().h >= self.full_height;
        let color = self.get_color();
        let ids = self.all_parts();

        for id in ids {
            let focused = cache.focused() == Some(id);

            if let Some(widget) = cache.get_mut(id) {
                if widget.is_hidden() == shown {
                    widget.set_hidden(!shown);
                }

                let tinted =
                    Some(id) == self.parts.get("icon") || Some(id) == self.parts.get("message");

                if tinted && widget.get_color() != color {
                    widget.set_color(color);
                }
            }

            if focused && !shown {
                cache.clear_focus();
            }
        }
    }

    /// Mirrors the parts in a right-to-left bar: the icon moves to the right and the buttons
    /// to the left.
    ///
    /// # Returns
    ///
    /// `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Places the icon at the left, the close box at the right, the action buttons before it,
    /// and the message in the space between.  Everything is centered vertically in the open
    /// bar.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle, relative to the bar.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let height = self.full_height as i32;
        let width = self.get_size().w as i32;
        let centered = |h: u32| (height - h as i32) / 2;
        let mut placed = Vec::new();

        if let Some(id) = self.parts.get("icon") {
            placed.push((
                id,
                Rect::new(PADDING, centered(ICON_SIZE), ICON_SIZE, ICON_SIZE),
            ));
        }

        let mut right = width - PADDING;

        if let Some(id) = self.parts.get("close") {
            right -= CLOSE_SIZE as i32;
            placed.push((
                id,
                Rect::new(right, centered(CLOSE_SIZE), CLOSE_SIZE, CLOSE_SIZE),
            ));
        }

        for id in self.parts.list(BUTTON_LIST).into_iter().rev() {
            right -= PADDING + BUTTON_WIDTH as i32;
            placed.push((
                id,
                Rect::new(right, centered(BUTTON_HEIGHT), BUTTON_WIDTH, BUTTON_HEIGHT),
            ));
        }

        if let Some(id) = self.parts.get("message") {
            let left = 2 * PADDING + ICON_SIZE as i32;

            placed.push((
                id,
                Rect::new(
                    left,
                    centered(22),
                    (right - PADDING - left).max(0) as u32,
                    22,
                ),
            ));
        }

        placed
    }

    /// Slides the bar closed when its close box is clicked.  The click itself reaches the
    /// application as the close box's `Clicked`.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `ctx` - Used to start the animation.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        if self.parts.get("close") == Some(part)
            && matches!(
                event,
                Event::Clicked {
                    button: MouseButton::Left,
                    ..
                }
            )
        {
            self.open = false;
            ctx.animate(
                self.get_id(),
                "height",
                0.0,
                DEFAULT_DURATION,
                Easing::EaseOut,
            );
        }
    }
}

impl TypedParts for MessageBar {
    type Parts = MessageBarParts;

    /// Returns the bar's parts by role.
    ///
    /// # Returns
    ///
    /// The part IDs; before the bar is added to a `WidgetCache` they are the bar's own ID and
    /// it has no buttons.
    fn typed_parts(&self) -> MessageBarParts {
        let find = |name: &str| self.parts.get(name).unwrap_or(self.get_id());

        MessageBarParts {
            icon: find("icon"),
            message: find("message"),
            buttons: self.parts.list(BUTTON_LIST),
            close: find("close"),
        }
    }
}

impl MessageBar {
    /// Creates an open message bar, 460 pixels wide and [`BAR_HEIGHT`] tall, at the upper
    /// left-hand corner of its parent, in pale yellow ([`BAR_COLOR`]).  Its parts are created
    /// when it is added to a `WidgetCache`.
    ///
    /// # Arguments
    ///
    /// * `message` - The text next to the icon.
    ///
    /// # Returns
    ///
    /// The new `MessageBar`.
    pub fn new(message: impl Into<String>) -> Self {
        let mut bar = Self {
            core: WidgetCore::new(point(0, 0), size(460, BAR_HEIGHT)),
            parts: PartList::new(),
            message: message.into(),
            pending: Vec::new(),
            full_height: BAR_HEIGHT,
            open: true,
        };

        bar.set_color(theme().notice);
        bar
    }

    /// Sets where the bar is, relative to its parent.
    ///
    /// # Arguments
    ///
    /// * `x` - The horizontal position.
    /// * `y` - The vertical position.
    ///
    /// # Returns
    ///
    /// The bar, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width, and the height the bar has when open.
    ///
    /// # Arguments
    ///
    /// * `width` - The width in pixels.
    /// * `height` - The open height in pixels.
    ///
    /// # Returns
    ///
    /// The bar, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.full_height = height;
        let target = self.target_height();

        Widget::set_size(&mut self, size(width, target));
        self
    }

    /// Adds an action button after the ones added before it, while building.  A click on it
    /// emits `Clicked { id }` with the button's ID.
    ///
    /// # Arguments
    ///
    /// * `label` - The button's caption.
    ///
    /// # Returns
    ///
    /// The bar, for chaining.
    #[must_use]
    pub fn button(mut self, label: impl Into<String>) -> Self {
        self.pending.push(label.into());
        self
    }

    /// Starts the bar open or closed, without animation.
    ///
    /// # Arguments
    ///
    /// * `open` - `false` to start closed.
    ///
    /// # Returns
    ///
    /// The bar, for chaining.
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.set_open(open);
        self
    }

    /// Adds an action button to a bar already in a `WidgetCache`.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the bar.
    /// * `bar` - The bar's ID.
    /// * `label` - The button's caption.
    ///
    /// # Returns
    ///
    /// The new button's ID.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist; [`Error::Composite`] if it is not a
    /// `MessageBar`.
    pub fn add_button(
        cache: &mut WidgetCache,
        bar: WidgetId,
        label: impl Into<String>,
    ) -> Result<WidgetId> {
        Self::checked(cache, bar)?;

        let id =
            cache.insert_list_part(bar, BUTTON_LIST, usize::MAX, Box::new(Button::new(label)))?;

        cache.arrange_parts(bar)?;
        Ok(id)
    }

    /// Slides the bar open: its height grows to the open height over [`DEFAULT_DURATION`]
    /// with ease-out (at once with reduced motion on).  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the bar.
    /// * `bar` - The bar's ID.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the animation is started.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist; [`Error::Composite`] if it is not a
    /// `MessageBar`.
    pub fn show(cache: &mut WidgetCache, bar: WidgetId) -> Result<()> {
        Self::slide(cache, bar, true)
    }

    /// Slides the bar closed: its height shrinks to nothing over [`DEFAULT_DURATION`] with
    /// ease-out (at once with reduced motion on).  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the bar.
    /// * `bar` - The bar's ID.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the animation is started.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist; [`Error::Composite`] if it is not a
    /// `MessageBar`.
    pub fn hide(cache: &mut WidgetCache, bar: WidgetId) -> Result<()> {
        Self::slide(cache, bar, false)
    }

    /// Opens or closes the bar at once, without animation, and invalidates it.  Emits no
    /// event.
    ///
    /// # Arguments
    ///
    /// * `open` - `true` to open it.
    pub fn set_open(&mut self, open: bool) {
        self.open = open;
        Widget::set_size(self, size(self.get_size().w, self.target_height()));
        self.set_invalidated(true);
    }

    /// Returns whether the bar is open, or sliding open.
    ///
    /// # Returns
    ///
    /// `false` once it has been closed or is sliding closed.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Returns the height the bar has when open.
    ///
    /// # Returns
    ///
    /// The height in pixels.
    pub fn open_height(&self) -> u32 {
        self.full_height
    }

    /// Sets the message, and the text of the message part if the bar is in a cache.  Call
    /// [`MessageBar::set_message_in`] to change it there.
    ///
    /// # Arguments
    ///
    /// * `message` - The new text.
    pub fn set_message(&mut self, message: impl Into<String>) {
        self.message = message.into();
        self.set_invalidated(true);
    }

    /// Returns the message.
    ///
    /// # Returns
    ///
    /// A copy of the message.
    pub fn message(&self) -> String {
        self.message.clone()
    }

    /// Changes the message of a bar in a `WidgetCache`, including the text its message part
    /// shows.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the bar.
    /// * `bar` - The bar's ID.
    /// * `message` - The new text.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the bar shows the new text.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist; [`Error::Composite`] if it is not a
    /// `MessageBar`.
    pub fn set_message_in(
        cache: &mut WidgetCache,
        bar: WidgetId,
        message: impl Into<String>,
    ) -> Result<()> {
        let part = Self::checked(cache, bar)?.parts.get("message");
        let message = message.into();

        if let Some(owner) = cache.get_as_mut::<MessageBar>(bar) {
            owner.set_message(message.clone());
        }

        if let Some(text) = part.and_then(|id| cache.get_as_mut::<Text>(id)) {
            text.set_text(message);
        }

        Ok(())
    }

    /// Returns the height the state calls for: nothing when closed, the open height otherwise.
    ///
    /// # Returns
    ///
    /// The height in pixels.
    fn target_height(&self) -> u32 {
        if self.open { self.full_height } else { 0 }
    }

    /// Lists every part's ID.
    ///
    /// # Returns
    ///
    /// The icon, message, buttons, and close box that exist.
    fn all_parts(&self) -> Vec<WidgetId> {
        let mut ids: Vec<WidgetId> = ["icon", "message"]
            .iter()
            .filter_map(|name| self.parts.get(name))
            .collect();

        ids.extend(self.parts.list(BUTTON_LIST));
        ids.extend(self.parts.get("close"));
        ids
    }

    /// Records the new state and animates the height to its target.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the bar.
    /// * `bar` - The bar's ID.
    /// * `open` - The state to slide to.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the animation is started.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist; [`Error::Composite`] if it is not a
    /// `MessageBar`.
    fn slide(cache: &mut WidgetCache, bar: WidgetId, open: bool) -> Result<()> {
        let target = Self::checked(cache, bar)?.full_height;

        if let Some(owner) = cache.get_as_mut::<MessageBar>(bar) {
            owner.open = open;
        }

        let to = if open { f64::from(target) } else { 0.0 };

        cache.animate(bar, "height", to, DEFAULT_DURATION, Easing::EaseOut)?;
        Ok(())
    }

    /// Returns the message bar with this ID.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the bar.
    /// * `bar` - The bar's ID.
    ///
    /// # Returns
    ///
    /// The bar.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist; [`Error::Composite`] if it is not a
    /// `MessageBar`.
    fn checked(cache: &WidgetCache, bar: WidgetId) -> Result<&MessageBar> {
        cache.get(bar).ok_or(Error::UnknownWidget { id: bar })?;
        cache
            .get_as::<MessageBar>(bar)
            .ok_or_else(|| Error::composite(bar, "is not a message bar"))
    }
}

/// The bar's icon: a black ring around a white disc holding an `i`.
#[derive(Debug)]
struct InfoIcon {
    core: WidgetCore,
    style: TextStyle,
}

impl InfoIcon {
    /// Creates the icon, [`ICON_SIZE`] pixels square.
    fn new() -> Self {
        Self {
            core: WidgetCore::new(point(0, 0), size(ICON_SIZE, ICON_SIZE)),
            style: TextStyle::new(
                Font::new("", 13, FontStyle::NORMAL),
                theme().text,
                TextJustify::Center,
            ),
        }
    }
}

impl Widget for InfoIcon {
    /// Returns the icon's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the icon's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the icon to assistive technology.
    ///
    /// # Returns
    ///
    /// A label named "Information".
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Label).with_name("Information")
    }

    /// Draws the background, a ring in the border color, a white disc inside it, and the `i`
    /// in the foreground color.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the icon.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();
        let ink = style.border_color.unwrap_or(theme().border);
        let radius = ICON_SIZE as i32 / 2;
        let font = style.font.as_ref().unwrap_or(&self.style);

        paint::fill(p, style.background.unwrap_or(self.get_color()));
        RadioButton::fill_disc(p, radius, radius, radius, ink);
        RadioButton::fill_disc(p, radius, radius, radius - 1, theme().background);
        paint::text(
            p,
            Rect::new(0, 0, ICON_SIZE, ICON_SIZE),
            font,
            style.foreground.unwrap_or(self.style.font_color),
            "i",
            Truncate::End,
        );
    }
}
