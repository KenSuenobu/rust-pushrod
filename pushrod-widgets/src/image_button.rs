// ImageButton Widget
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

//! # ImageButton
//!
//! A button that shows a picture, or a picture next to a text label: for toolbars, palettes, and
//! compact dialogs.  The picture comes from an image file (loaded once and cached by the
//! backend, like [`ImageWidget`]), or from an installed image list by name
//! (`ImageButton::new(icon("save"), "Save")`, see [`pushrod::resource::image_list`]): a
//! monochrome icon is drawn in the button's text color.  [`ImagePosition`] says where it goes
//! relative to the label.
//!
//! It behaves exactly like [`Button`](crate::button::Button): `Clicked { id, button, count }`
//! when released inside (or pressed, with [`ImageButton::activate_on_press`]), `Toggled { id,
//! checked }` for a [`toggle`](ImageButton::toggle) button, default and cancel actions, dialog
//! dismissal, and a keyboard mnemonic marked with `_` in the label.
//!
//! # Per-state images
//!
//! Without them, a pressed (or checked) button is drawn inverted, picture included (a black icon
//! turns white; see [`Painter::image_inverted`]), and a disabled button is dithered by the core.  Supply a picture for a state with
//! [`pressed_image`](ImageButton::pressed_image), [`hovered_image`](ImageButton::hovered_image)
//! or [`disabled_image`](ImageButton::disabled_image) to replace the normal picture in that
//! state; a disabled image is also not dithered over.
//!
//! # Parts
//!
//! `ImageButton` is a [`Composite`] with two parts, found with [`TypedParts::typed_parts`] as
//! [`ImageButtonParts`]: `image` (an `ImageWidget`) and `label` (a `Text`).  They are hidden
//! and hold the button's picture path and label, so an application can read or change them
//! through the cache like any part; the button draws them itself, which keeps the whole button
//! one click target.  A part changed through the cache is adopted by the button the next time its
//! parts are arranged (call `WidgetCache::arrange_parts`); a change made with the button's own
//! setters reaches the parts on the next frame.

use crate::button::is_activation_key;
use crate::skin::{self, Skin, SkinPart};
use crate::theme::theme;
use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder, TypedParts};
use pushrod::controllers::{ClickController, ControllerEvent};
use pushrod::error::Result;
use pushrod::event::{EngineEvent, Event, EventCtx, EventMask, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::input::MouseButton;
use pushrod::paint::{self, Badge, BadgePlace, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_text, set_core_property, track,
};
use pushrod::registry::PropertyValue;
use pushrod::resource::image_list;
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};

use crate::image_widget::ImageWidget;
use crate::text::Text;

/// The gap between the picture and the label, in pixels.
pub const GAP: u32 = 4;

/// The space kept free inside the border, in pixels.
pub const PADDING: u32 = 4;

/// The name of the part that holds the picture path.
pub const IMAGE_PART: &str = "image";

/// The name of the part that holds the label.
pub const LABEL_PART: &str = "label";

/// Where the picture goes relative to the label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ImagePosition {
    /// The picture alone; the label is not drawn (it still names the button for a screen reader).
    Only,
    /// The picture to the left of the label.
    #[default]
    Left,
    /// The picture to the right of the label.
    Right,
    /// The picture above the label.
    Above,
    /// The picture below the label.
    Below,
}

/// An image button's parts, by role.  Get it with [`TypedParts::typed_parts`].
///
/// # Examples
///
/// ```rust
/// use pushrod::cache::WidgetCache;
/// use pushrod::composite::TypedParts;
/// use pushrod::geometry::size;
/// use pushrod::root_widget::RootWidget;
/// use pushrod_widgets::image_button::ImageButton;
///
/// let mut cache = WidgetCache::new();
/// cache.add(Box::new(RootWidget::new(size(200, 100))));
///
/// let id = cache.add(Box::new(ImageButton::new("save.png", "Save")));
/// let parts = cache.get_as::<ImageButton>(id).unwrap().typed_parts();
///
/// assert_eq!(cache.part(id, "image"), Some(parts.image));
/// assert_eq!(cache.part(id, "label"), Some(parts.label));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ImageButtonParts {
    /// Holds the picture path: an `ImageWidget`.
    pub image: WidgetId,
    /// Holds the label: a `Text`.
    pub label: WidgetId,
}

/// Works out where the picture and the label go inside the button.  This is the layout the
/// widget paints, separate from any drawing so it can be tested on its own.
///
/// The picture and label are placed as one group, centered in the button.  A label too wide for
/// the room left is narrowed to fit (the caller truncates it).  An empty label, or
/// [`ImagePosition::Only`], leaves the picture alone in the middle.
///
/// # Arguments
///
/// * `position` - Where the picture goes relative to the label.
/// * `area` - The button's size.
/// * `image` - The picture's size in pixels (`0` by `0` if there is none).
/// * `label` - The label's natural size in pixels (`0` by `0` if there is none).
///
/// # Returns
///
/// The picture's rectangle and the label's rectangle, in the button's coordinates.  Either is
/// empty (`0` wide) when it is not drawn.
pub fn layout(position: ImagePosition, area: Size, image: Size, label: Size) -> (Rect, Rect) {
    let has_label = label.w > 0 && label.h > 0 && position != ImagePosition::Only;
    let has_image = image.w > 0 && image.h > 0;
    let gap = if has_label && has_image { GAP } else { 0 };
    let room_w = area.w.saturating_sub(PADDING * 2);
    let mut label = if has_label { label } else { size(0, 0) };

    // A label that does not fit gets the room left over, never less than nothing.
    label.w = match position {
        ImagePosition::Left | ImagePosition::Right => {
            label.w.min(room_w.saturating_sub(image.w + gap))
        }
        _ => label.w.min(room_w),
    };

    let (group_w, group_h) = match position {
        ImagePosition::Left | ImagePosition::Right => {
            (image.w + gap + label.w, image.h.max(label.h))
        }
        _ => (image.w.max(label.w), image.h + gap + label.h),
    };
    let left = (area.w as i32 - group_w as i32).max(0) / 2;
    let top = (area.h as i32 - group_h as i32).max(0) / 2;
    let centered = |outer: u32, inner: u32| (outer as i32 - inner as i32).max(0) / 2;

    let (image_at, label_at) = match position {
        ImagePosition::Only => (
            point(centered(area.w, image.w), centered(area.h, image.h)),
            point(0, 0),
        ),
        ImagePosition::Left => (
            point(left, top + centered(group_h, image.h)),
            point(
                left + (image.w + gap) as i32,
                top + centered(group_h, label.h),
            ),
        ),
        ImagePosition::Right => (
            point(
                left + (label.w + gap) as i32,
                top + centered(group_h, image.h),
            ),
            point(left, top + centered(group_h, label.h)),
        ),
        ImagePosition::Above => (
            point(left + centered(group_w, image.w), top),
            point(
                left + centered(group_w, label.w),
                top + (image.h + gap) as i32,
            ),
        ),
        ImagePosition::Below => (
            point(
                left + centered(group_w, image.w),
                top + (label.h + gap) as i32,
            ),
            point(left + centered(group_w, label.w), top),
        ),
    };

    (
        Rect::new(image_at.x, image_at.y, image.w, image.h),
        Rect::new(label_at.x, label_at.y, label.w, label.h),
    )
}

/// A push button that shows a picture, with or without a text label.
///
/// See the [module documentation](self) for its behavior.
///
/// # Examples
///
/// ```rust
/// use pushrod_widgets::image_button::{ImageButton, ImagePosition};
///
/// // A toolbar button: the picture alone, and it stays down when clicked.
/// let bold = ImageButton::new("assets/bold.png", "")
///     .at(10, 10)
///     .size(32, 32)
///     .position(ImagePosition::Only)
///     .toggle();
///
/// // A dialog button: the picture above its label.
/// let save = ImageButton::new("assets/save.png", "_Save")
///     .at(60, 10)
///     .size(64, 56)
///     .position(ImagePosition::Above);
/// ```
#[derive(Debug)]
pub struct ImageButton {
    /// The skin of the theme the widget was built under; see [`crate::skin`].
    skin: Skin,
    core: WidgetCore,
    style: TextStyle,
    label: String,
    image: String,
    pressed_image: Option<String>,
    hovered_image: Option<String>,
    disabled_image: Option<String>,
    position: ImagePosition,
    synced_image: String,
    synced_label: String,
    selected: bool,
    checked: bool,
    truncate: Truncate,
    badge: Option<Badge>,
    parts: PartList,
}

impl Widget for ImageButton {
    /// Returns the button's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the button's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Returns the keyboard mnemonic marked with `_` in the label.
    ///
    /// # Returns
    ///
    /// The lowercased mnemonic character, or `None` if the label has none.
    fn mnemonic(&self) -> Option<char> {
        paint::mnemonic_of(&self.label)
    }

    /// Returns the button as a [`Composite`].
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the button as a mutable [`Composite`].
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("image", self.image.clone()));
        list.push(Property::text("text", self.label.clone()));
        list.push(Property::bool("checked", self.checked));

        list
    }

    /// Sets a property by name; the widget's own, or else a core property.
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
    /// Returns [`Error::Property`](pushrod::error::Error::Property) if there is no such
    /// property, it is read only, or the value is the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "image" => {
                let t = expect_text(name, value)?.to_string();

                track(self, |w| w.set_image(t))
            }
            "text" => {
                let t = expect_text(name, value)?.to_string();

                track(self, |w| w.set_text(t))
            }
            "checked" => {
                let b = expect_bool(name, value)?;

                track(self, |w| w.set_checked(b))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// The widget's role, name (the label without its mnemonic mark, or the tooltip for a
    /// picture-only button), state, and actions.
    fn accessibility(&self) -> AccessInfo {
        let plain = paint::parse_mnemonic(&self.label).0;
        let mut info = AccessInfo::of(self, Role::Button);

        if !plain.is_empty() {
            info.name = plain;
        } else if !info.description.is_empty() {
            info.name = info.description.clone();
        }

        if self.behavior().contains(Behavior::TOGGLE) {
            info = info.with_toggled(self.checked.into());
        }

        info.actions |= AccessActions::CLICK;
        info
    }

    /// Returns where the focus outline goes: inside the face, a pixel clear of the frame, so a
    /// default button's thicker frame does not hide it.
    ///
    /// # Returns
    ///
    /// The rectangle, or `None` if the button is too small.
    fn focus_rect(&self) -> Option<Rect> {
        let border = self.style().border_width.unwrap_or(self.ring_width());

        paint::framed_focus_rect(self.get_size(), border)
    }

    /// Returns whether the face is drawn inverted, which needs a white focus outline.
    ///
    /// # Returns
    ///
    /// `true` while pressed or checked, unless a style sets the background.
    fn focus_on_dark(&self) -> bool {
        (self.selected || self.checked) && self.style().background.is_none()
    }

    /// Draws the button: a fill, the picture and label placed by [`layout`], and a border.
    ///
    /// When pressed or checked the fill and label are inverted (unless the style says
    /// otherwise); the picture is the one for the current state.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the button.
    fn paint(&self, p: &mut dyn Painter) {
        let area = self.get_size();
        let style = self.style();
        let down = self.selected || self.checked;
        // A skin's picture replaces the fill and the border, and shows the press itself, so the
        // picture and the label are not inverted over it.
        let mut skin_state = self.state();

        skin_state.set(VisualState::PRESSED, self.selected);
        skin_state.set(VisualState::CHECKED, self.checked);

        let skinned = skin::paint_part(
            p,
            self,
            &self.skin,
            SkinPart::Button,
            skin_state,
            Rect::new(0, 0, area.w, area.h),
        );
        let down = down && !skinned;
        let (background, foreground) =
            paint::pressed_colors(down, self.get_color(), self.style.font_color);
        let (background, foreground) = (
            style.background.unwrap_or(background),
            style.foreground.unwrap_or(foreground),
        );
        let font = style.font.as_ref().unwrap_or(&self.style);
        let (plain, _) = paint::parse_mnemonic(&self.label);
        let (path, invert) = self.image_for(down);
        let image = image_list::image_size(p, path).unwrap_or(size(0, 0));
        let label = if plain.is_empty() {
            size(0, 0)
        } else {
            size(p.text_width(font, &plain), p.line_height(font))
        };
        let (image_rect, label_rect) = layout(self.position, area, image, label);

        if !skinned {
            paint::fill(p, background);
        }

        if image_rect.w > 0 {
            // A picture that cannot be loaded leaves a gap; the label still draws.  A monochrome
            // icon takes the text color, so it is inverted with the label when pressed.
            let _ = image_list::draw(p, path, image_rect, foreground, invert);
        }

        if label_rect.w > 0 {
            paint::text_with_mnemonic(p, label_rect, font, foreground, &self.label, self.truncate);
        }

        if !skinned {
            paint::border(
                p,
                area,
                style.border_color.unwrap_or(theme().border),
                style.border_width.unwrap_or(self.ring_width()),
            );
        }

        if let Some(badge) = &self.badge {
            paint::badge(
                p,
                Rect::new(0, 0, area.w, area.h),
                BadgePlace::Corner,
                badge,
                Badge::MAX,
                &font.font,
                false,
            );
        }
    }

    /// Feeds the button's [`ClickController`] and re-emits the pointer events.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the button.
    /// * `ctx` - The context used to emit `Clicked` or `Toggled`.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the pointer events the button handles; otherwise
    /// [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        // Return or Escape activated this button (it is the form's default or cancel button).
        if let Event::Activated { id } = event {
            if *id == self.get_id() {
                self.activate(ctx, MouseButton::Left, 1);
            }

            return Propagation::Continue;
        }

        if is_activation_key(event, self.get_id(), self.behavior()) {
            self.activate(ctx, MouseButton::Left, 1);
            return Propagation::Stop;
        }

        self.feed_controllers(event, ctx);

        if matches!(
            event,
            Event::PointerPressed { .. }
                | Event::PointerReleased { .. }
                | Event::PointerEntered { .. }
                | Event::PointerExited { .. }
        ) {
            ctx.emit(event.clone());
            return Propagation::Stop;
        }

        Propagation::Continue
    }

    /// Updates the selected state from the click controller, emitting `Clicked` (or `Toggled`)
    /// on a click, exactly as a [`Button`](crate::button::Button) does.
    ///
    /// # Arguments
    ///
    /// * `event` - What the controller reported.
    /// * `ctx` - The context used to emit events.
    ///
    /// # Returns
    ///
    /// Always [`Propagation::Continue`].
    fn on_controller_event(&mut self, event: &ControllerEvent, ctx: &mut EventCtx) -> Propagation {
        match event {
            ControllerEvent::ClickPressed => {
                self.set_selected(true);

                if self.behavior().contains(Behavior::ACTIVATE_ON_PRESS) {
                    self.activate(ctx, MouseButton::Left, 1);
                }
            }
            ControllerEvent::ClickArmed(armed) => self.set_selected(*armed),
            ControllerEvent::Clicked { button, count } => {
                if !self.behavior().contains(Behavior::ACTIVATE_ON_PRESS) {
                    self.activate(ctx, *button, *count);
                }

                self.set_selected(false);
            }
            ControllerEvent::ClickCancelled => self.set_selected(false),
            _ => {}
        }

        Propagation::Continue
    }
}

impl Composite for ImageButton {
    /// Creates the hidden `image` and `label` parts holding the button's picture path and label.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut image = ImageWidget::new(self.image.clone());
        let mut label = Text::new(self.label.clone());

        image.set_hidden(true);
        label.set_hidden(true);
        parts.add(IMAGE_PART, image);
        parts.add(LABEL_PART, label);
    }

    /// Returns the button's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the button's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Keeps the parts and the button in step: a part changed through the cache (its path or
    /// text) is adopted by the button, and a button changed by its own setters is pushed to the
    /// parts.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `_ctx` - Not used.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        let typed = self.typed_parts();
        let mut changed = false;

        if let Some(part) = cache.get_as_mut::<ImageWidget>(typed.image) {
            let (adopted, push) = reconcile(&mut self.image, &mut self.synced_image, part.path());

            if let Some(path) = push {
                part.set_path(path);
            }

            changed |= adopted;
        }

        if let Some(part) = cache.get_as_mut::<Text>(typed.label) {
            let (adopted, push) =
                reconcile(&mut self.label, &mut self.synced_label, &part.get_text());

            if let Some(text) = push {
                part.set_text(text);
            }

            changed |= adopted;
        }

        if changed {
            self.set_invalidated(true);
        }
    }
}

/// Reconciles one value the button shares with a part.
///
/// # Arguments
///
/// * `own` - The button's value.
/// * `synced` - The value both sides had at the last reconcile.
/// * `part` - The part's value now.
///
/// # Returns
///
/// Whether the button adopted the part's value, and the value to write to the part, if the
/// button's own value changed since the last reconcile.  The part wins when both changed.
fn reconcile(own: &mut String, synced: &mut String, part: &str) -> (bool, Option<String>) {
    if part != synced.as_str() {
        *own = part.to_string();
        *synced = part.to_string();

        (true, None)
    } else if *own != *synced {
        *synced = own.clone();

        (false, Some(own.clone()))
    } else {
        (false, None)
    }
}

impl TypedParts for ImageButton {
    type Parts = ImageButtonParts;

    /// Returns the button's parts by role.
    ///
    /// # Returns
    ///
    /// The part IDs; before the button is added to a `WidgetCache` they are all the button's own
    /// ID.
    fn typed_parts(&self) -> ImageButtonParts {
        let find = |name: &str| self.parts.get(name).unwrap_or(self.get_id());

        ImageButtonParts {
            image: find(IMAGE_PART),
            label: find(LABEL_PART),
        }
    }
}

impl ImageButton {
    /// Creates an image button with the picture to the left of the label.
    ///
    /// The button is 100 by 24 pixels at the upper left-hand corner of its parent, with the
    /// engine's default font and a black centered label.  Its face is white until set
    /// with `set_color`.  Change the defaults with the chained setters.
    ///
    /// # Arguments
    ///
    /// * `image` - Path to the picture.  It is loaded when first painted, not here.
    /// * `label` - The label; `""` for none.  A `_` marks a keyboard mnemonic.
    ///
    /// # Returns
    ///
    /// The new `ImageButton`.
    pub fn new(image: impl Into<String>, label: impl Into<String>) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(100, 24));

        // Space and Return arrive as key presses.  Set the mask first: adding a controller ORs
        // in its own.
        core.set_event_mask(EventMask::KEYBOARD);
        // The click controller needs presses and releases to click, and hover to follow the
        // pointer in and out of the button's bounds while pressed.
        core.add_controller(ClickController::new());

        let (label, image) = (label.into(), image.into());

        let mut button = Self {
            skin: theme().skin.clone(),
            core,
            style: TextStyle::new(theme().font.clone(), theme().text, TextJustify::Center),
            synced_label: label.clone(),
            synced_image: image.clone(),
            label,
            image,
            pressed_image: None,
            hovered_image: None,
            disabled_image: None,
            position: ImagePosition::Left,
            selected: false,
            checked: false,
            truncate: Truncate::End,
            badge: None,
            parts: PartList::new(),
        };

        // The mockups draw this face white on any parent, so it is not transparent.
        button.set_color(theme().background);
        button
    }

    /// Sets where the picture goes relative to the label.
    ///
    /// # Arguments
    ///
    /// * `position` - The position; the default is [`ImagePosition::Left`].
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn position(mut self, position: ImagePosition) -> Self {
        self.position = position;
        self
    }

    /// Sets the picture shown while the button is pressed or checked.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the picture.
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn pressed_image(mut self, path: impl Into<String>) -> Self {
        self.pressed_image = Some(path.into());
        self
    }

    /// Sets the picture shown while the pointer is over the button.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the picture.
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn hovered_image(mut self, path: impl Into<String>) -> Self {
        self.hovered_image = Some(path.into());
        self
    }

    /// Sets the picture shown while the button is disabled.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the picture.
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn disabled_image(mut self, path: impl Into<String>) -> Self {
        self.disabled_image = Some(path.into());
        self
    }

    /// Makes this the form's default button: drawn with a 2 px border ring, and activated by
    /// Return (sets [`Behavior::DEFAULT_ACTION`]).
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn default_action(self) -> Self {
        self.with_behavior(Behavior::DEFAULT_ACTION)
    }

    /// Makes this the form's cancel button: activated by Escape (sets
    /// [`Behavior::CANCEL_ACTION`]).
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn cancel_action(self) -> Self {
        self.with_behavior(Behavior::CANCEL_ACTION)
    }

    /// Makes this a toggle button: each activation flips it between checked (drawn inverted) and
    /// unchecked, and emits `Toggled { id, checked }` instead of `Clicked` (sets
    /// [`Behavior::TOGGLE`]).
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn toggle(self) -> Self {
        self.with_behavior(Behavior::TOGGLE)
    }

    /// Makes the button activate when the mouse button goes down, not when it is released (sets
    /// [`Behavior::ACTIVATE_ON_PRESS`]).
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn activate_on_press(self) -> Self {
        self.with_behavior(Behavior::ACTIVATE_ON_PRESS)
    }

    /// Makes activating the button ask the enclosing modal dialog to close: it also emits
    /// `EngineEvent::DialogDismissRequested { id }` (sets [`Behavior::DISMISSES_DIALOG`]).
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn dismisses_dialog(self) -> Self {
        self.with_behavior(Behavior::DISMISSES_DIALOG)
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
    /// The button, for chaining.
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
    /// The button, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets the label font.
    ///
    /// # Arguments
    ///
    /// * `font` - The font handle.
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn font(mut self, font: Font) -> Self {
        self.style.font = font;
        self
    }

    /// Returns the label's font.
    ///
    /// # Returns
    ///
    /// The font handle.
    pub fn get_font(&self) -> &Font {
        &self.style.font
    }

    /// Sets the label color.
    ///
    /// # Arguments
    ///
    /// * `color` - The label color.
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn font_color(mut self, color: Color) -> Self {
        self.style.font_color = color;
        self
    }

    /// Returns where the picture goes relative to the label.
    ///
    /// # Returns
    ///
    /// The [`ImagePosition`].
    pub fn get_position(&self) -> ImagePosition {
        self.position
    }

    /// Changes where the picture goes, and invalidates the button.
    ///
    /// # Arguments
    ///
    /// * `position` - The new position.
    pub fn set_position(&mut self, position: ImagePosition) {
        if self.position != position {
            self.position = position;
            self.set_invalidated(true);
        }
    }

    /// Returns the normal picture's path.
    ///
    /// # Returns
    ///
    /// The path.
    pub fn image(&self) -> &str {
        &self.image
    }

    /// Changes the normal picture and invalidates the button.  The new file is loaded on the next
    /// paint (and cached by the backend).
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the picture.
    pub fn set_image(&mut self, path: impl Into<String>) {
        self.image = path.into();
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Sets the label, and invalidates the button.
    ///
    /// # Arguments
    ///
    /// * `label` - The new label.
    pub fn set_text(&mut self, label: String) {
        self.label = label;
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Returns the label.
    ///
    /// # Returns
    ///
    /// A copy of the label.
    pub fn get_text(&self) -> String {
        self.label.clone()
    }

    /// Puts a [`Badge`] on the button's top-right corner: an unread count, a dot, or a short
    /// word.  A `Count(0)` hides it.
    ///
    /// # Arguments
    ///
    /// * `badge` - What to show.
    ///
    /// # Returns
    ///
    /// The button, with the badge.
    pub fn badge(mut self, badge: Badge) -> Self {
        self.badge = Some(badge);
        self
    }

    /// Sets or removes the button's [`Badge`], and invalidates the button if it changed.
    ///
    /// # Arguments
    ///
    /// * `badge` - What to show, or `None` for no badge.
    pub fn set_badge(&mut self, badge: Option<Badge>) {
        if self.badge != badge {
            self.badge = badge;
            self.set_invalidated(true);
        }
    }

    /// Returns the button's [`Badge`].
    ///
    /// # Returns
    ///
    /// The badge, or `None` if it has none.
    pub fn get_badge(&self) -> Option<&Badge> {
        self.badge.as_ref()
    }

    /// Sets how a label that doesn't fit is shortened, and invalidates the button.
    ///
    /// # Arguments
    ///
    /// * `truncate` - The mode; the default is [`Truncate::End`].
    pub fn set_truncate(&mut self, truncate: Truncate) {
        if self.truncate != truncate {
            self.truncate = truncate;
            self.set_invalidated(true);
        }
    }

    /// Returns whether a toggle button is checked.
    ///
    /// # Returns
    ///
    /// `true` while the button is checked; always `false` for a button that is not a toggle.
    pub fn is_checked(&self) -> bool {
        self.checked
    }

    /// Checks or unchecks a toggle button without emitting `Toggled`, and invalidates it.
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

    /// Returns whether the button is drawn selected (pressed, with the pointer inside).
    ///
    /// # Returns
    ///
    /// `true` while the button is selected.
    pub fn is_selected(&self) -> bool {
        self.selected
    }

    /// Chooses the picture for the current state: disabled, then pressed, then hovered, else the
    /// normal one.  A state with no picture of its own uses the normal one; a pressed or checked
    /// button with no pressed picture draws the normal one inverted.
    ///
    /// # Arguments
    ///
    /// * `down` - Whether the button is pressed or checked.
    ///
    /// # Returns
    ///
    /// The path to draw, and whether to draw it inverted.
    fn image_for(&self, down: bool) -> (&str, bool) {
        let visual = self.state();

        if visual.contains(VisualState::DISABLED) {
            return (self.disabled_image.as_deref().unwrap_or(&self.image), false);
        }

        if down {
            return match self.pressed_image.as_deref() {
                Some(path) => (path, false),
                None => (&self.image, true),
            };
        }

        let hovered = visual
            .contains(VisualState::HOVERED)
            .then_some(self.hovered_image.as_deref())
            .flatten();

        (hovered.unwrap_or(&self.image), false)
    }

    fn set_selected(&mut self, state: bool) {
        if self.selected != state {
            let mut visual = self.state();

            visual.set(VisualState::PRESSED, state);
            self.selected = state;
            self.set_state(visual);
            self.set_invalidated(true);
        }
    }

    /// Adds a behavior flag to the ones already set.
    fn with_behavior(mut self, flag: Behavior) -> Self {
        let behavior = self.behavior() | flag;

        self.set_behavior(behavior);
        self
    }

    /// The border width used when the style sets none: 2 px for a default button, else 1 px.
    fn ring_width(&self) -> u8 {
        if self.behavior().contains(Behavior::DEFAULT_ACTION) {
            2
        } else {
            1
        }
    }

    /// Performs the button's action: flips a toggle button and emits `Toggled`, or emits
    /// `Clicked`; then, for a dialog-dismissing button, emits `DialogDismissRequested`.
    ///
    /// # Arguments
    ///
    /// * `ctx` - The context used to emit events.
    /// * `button` - The mouse button reported in `Clicked`.
    /// * `count` - The click count reported in `Clicked`.
    fn activate(&mut self, ctx: &mut EventCtx, button: MouseButton, count: u8) {
        let id = self.get_id();

        if self.behavior().contains(Behavior::TOGGLE) {
            self.set_checked(!self.checked);
            ctx.emit(Event::Toggled {
                id,
                checked: self.checked,
            });
        } else {
            ctx.emit(Event::Clicked { id, button, count });
        }

        if self.behavior().contains(Behavior::DISMISSES_DIALOG) {
            ctx.emit(Event::Engine(EngineEvent::DialogDismissRequested { id }));
        }
    }
}
