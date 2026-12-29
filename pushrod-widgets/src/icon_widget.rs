// Image Widget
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

//! # IconWidget
//!
//! A picture with a caption underneath, like an icon on a desktop: for launchers, file views, and
//! tool palettes.  The picture comes from an image file (loaded once and cached by the backend,
//! like [`ImageWidget`](crate::image_widget::ImageWidget)); it is drawn at its own size, centered
//! above the caption, and scaled down (keeping its aspect ratio) only when it does not fit.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Idle
//!     Idle --> Selected: click (Clicked)
//!     Selected --> Selected: click again (Clicked)
//!     Idle --> Selected: double-click (Clicked, Activated)
//!     Selected --> Selected: double-click or Return (Activated)
//! ```
//!
//! # Selection
//!
//! A click selects the icon and draws its caption inverted (white on a black box just behind the
//! text).  An icon given a selected-state image ([`IconWidget::selected_image`]) draws that picture
//! instead while it is selected.  The widget does not deselect itself; an application that shows several icons clears the
//! others with [`IconWidget::set_selected`] when it hears `Clicked`.
//!
//! # Events
//!
//! * `Clicked { id, button, count }` for every click of the left button (`count` is 2 for a
//!   double-click).
//! * `Activated { id }` for a double-click, or Return while the icon has the keyboard focus.

use crate::theme::theme;
use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::color::Color;
use pushrod::controllers::{ClickController, ControllerEvent};
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::input::{Key, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_text, set_core_property, track,
};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Behavior, Widget, WidgetCore};

/// Empty space on each side of the caption inside its selection box, in pixels.
const CAPTION_PADDING: u32 = 3;

/// Empty space above and below the caption text, in pixels.
const CAPTION_LEADING: u32 = 2;

/// The side of the box drawn when the picture cannot be loaded, in pixels.
const MISSING_SIDE: u32 = 32;

/// Works out where the picture is drawn: its own size, centered in the picture area, scaled down
/// (keeping the aspect ratio) when it is larger.  Separate from any drawing so it can be tested on
/// its own.
///
/// # Arguments
///
/// * `image` - The picture's size in pixels.
/// * `area` - The space above the caption, in pixels.
///
/// # Returns
///
/// The rectangle to draw into, or `None` if the picture or the area has no pixels.
pub fn picture_bounds(image: Size, area: Size) -> Option<Rect> {
    if image.w == 0 || image.h == 0 || area.w == 0 || area.h == 0 {
        return None;
    }

    let (w, h) = if image.w <= area.w && image.h <= area.h {
        (image.w, image.h)
    } else if u64::from(area.w) * u64::from(image.h) <= u64::from(area.h) * u64::from(image.w) {
        let h = u64::from(image.h) * u64::from(area.w) / u64::from(image.w);

        (area.w, (h as u32).max(1))
    } else {
        let w = u64::from(image.w) * u64::from(area.h) / u64::from(image.h);

        ((w as u32).max(1), area.h)
    };

    Some(Rect::new(
        ((area.w - w) / 2) as i32,
        ((area.h - h) / 2) as i32,
        w,
        h,
    ))
}

/// A picture with a caption that can be selected and activated.
///
/// See the [module documentation](self) for its behavior.
///
/// # Examples
///
/// ```rust
/// use pushrod_widgets::icon_widget::IconWidget;
///
/// let disk = IconWidget::new("assets/disk.png", "Disk A")
///     .at(20, 20)
///     .size(96, 80);
/// ```
#[derive(Debug)]
pub struct IconWidget {
    core: WidgetCore,
    style: TextStyle,
    path: String,
    selected_path: Option<String>,
    caption: String,
    selected: bool,
}

impl Widget for IconWidget {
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

    /// The widget's background does not invert while pressed, so the outline stays black.
    ///
    /// # Returns
    ///
    /// Always `false`.
    fn focus_on_dark(&self) -> bool {
        false
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("path", self.path()));
        list.push(Property::text(
            "selected_image",
            self.selected_image_path().unwrap_or_default(),
        ));
        list.push(Property::text("text", self.caption()));
        list.push(Property::bool("selected", self.selected));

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
    /// property, it is read only, or the value is the wrong kind or out of range.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "path" => {
                let t = expect_text(name, value)?.to_string();

                track(self, |w| w.set_path(t))
            }
            "selected_image" => {
                let t = expect_text(name, value)?.to_string();

                track(self, |w| w.set_selected_image((!t.is_empty()).then_some(t)))
            }
            "text" => {
                let t = expect_text(name, value)?.to_string();

                track(self, |w| w.set_caption(t))
            }
            "selected" => {
                let b = expect_bool(name, value)?;

                track(self, |w| w.set_selected(b))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the icon to a screen reader: a button named by its caption, "toggled" when
    /// selected.
    ///
    /// # Returns
    ///
    /// The widget's role, name, state, and actions.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Button)
            .with_name(&self.caption)
            .with_toggled(self.selected.into())
            .with_actions(AccessActions::CLICK | AccessActions::FOCUS)
    }

    /// Draws the picture, centered above the caption, and the caption.
    ///
    /// A selected icon's caption is white on a black box just wider than the text.  Colors set
    /// with [`Widget::set_style`] for the current state override the caption's colors.  A picture
    /// that cannot be loaded draws a crossed box.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the icon.
    fn paint(&self, p: &mut dyn Painter) {
        let area = self.get_size();
        let style = self.style();
        let foreground = style.foreground.unwrap_or(self.style.font_color);
        let font = style.font.as_ref().unwrap_or(&self.style);
        let band = p.line_height(font) + 2 * CAPTION_LEADING;

        paint::fill(p, style.background.unwrap_or(self.get_color()));

        if area.w == 0 || area.h == 0 {
            return;
        }

        let top = area.h.saturating_sub(band);

        self.paint_picture(p, Size::new(area.w, top), foreground);

        let caption = Rect::new(0, top as i32, area.w, area.h - top);
        let width = p.text_width(font, &self.caption).min(area.w);

        if self.selected && width > 0 {
            let box_w = (width + 2 * CAPTION_PADDING).min(area.w);
            let box_x = (area.w - box_w) / 2;

            p.fill_rect(
                Rect::new(box_x as i32, caption.y, box_w, caption.h),
                style.border_color.unwrap_or(theme().border),
            );
        }

        let text_color = if self.selected {
            Color::WHITE
        } else {
            foreground
        };

        paint::text(
            p,
            Rect::new(
                caption.x,
                caption.y + CAPTION_LEADING as i32,
                caption.w,
                caption.h.saturating_sub(CAPTION_LEADING),
            ),
            font,
            text_color,
            &self.caption,
            Truncate::End,
        );
    }

    /// Feeds the click controller, and activates on Return.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the icon.
    /// * `ctx` - The context used to emit `Clicked` and `Activated`.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the Return key press it handles; otherwise
    /// [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if let Event::KeyPressed {
            key: Key::Return | Key::KpEnter,
            repeat: false,
            ..
        } = event
        {
            ctx.emit(Event::Activated { id: self.get_id() });
            return Propagation::Stop;
        }

        self.feed_controllers(event, ctx)
    }

    /// Selects the icon on a click and emits `Clicked`; a double-click also emits `Activated`.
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
        if let ControllerEvent::Clicked { button, count } = event
            && *button == MouseButton::Left
        {
            self.set_selected(true);
            ctx.emit(Event::Clicked {
                id: self.get_id(),
                button: *button,
                count: *count,
            });

            if *count >= 2 {
                ctx.emit(Event::Activated { id: self.get_id() });
            }
        }

        Propagation::Continue
    }
}

impl IconWidget {
    /// Creates an icon, 96 by 80 pixels at the upper left-hand corner of its parent, that can take
    /// keyboard focus, is not selected, and has a transparent background until set with
    /// `set_color`.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the picture's image file.  It is loaded when first painted, not here.
    /// * `caption` - The text under the picture.
    ///
    /// # Returns
    ///
    /// The new `IconWidget`.
    pub fn new(path: impl Into<String>, caption: impl Into<String>) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(96, 80));

        // Return arrives as a key press.  Set the mask first: adding a controller ORs in its own.
        core.set_event_mask(EventMask::KEYBOARD);
        core.add_controller(ClickController::new());

        let mut icon = Self {
            core,
            style: TextStyle::new(theme().font.clone(), theme().text, TextJustify::Center),
            path: path.into(),
            selected_path: None,
            caption: caption.into(),
            selected: false,
        };

        icon.set_behavior(Behavior::FOCUSABLE);
        icon
    }

    /// Draws the picture, or a crossed box if it cannot be loaded.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the icon.
    /// * `area` - The space above the caption.
    /// * `color` - The color of the missing-picture marker.
    fn paint_picture(&self, p: &mut dyn Painter, area: Size, color: Color) {
        let path = match (&self.selected_path, self.selected) {
            (Some(selected), true) => selected,
            _ => &self.path,
        };
        let bounds = p
            .image_size(path)
            .ok()
            .and_then(|image| picture_bounds(image, area));

        if let Some(bounds) = bounds
            && p.image(path, bounds).is_ok()
        {
            return;
        }

        let side = MISSING_SIDE.min(area.w).min(area.h);

        if side == 0 {
            return;
        }

        let marker = Rect::new(
            ((area.w - side) / 2) as i32,
            ((area.h - side) / 2) as i32,
            side,
            side,
        );
        let (right, bottom) = (marker.x + side as i32 - 1, marker.y + side as i32 - 1);

        p.rect(marker, color);
        p.line(point(marker.x, marker.y), point(right, bottom), color);
        p.line(point(marker.x, bottom), point(right, marker.y), color);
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
    /// The icon, for chaining.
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
    /// The icon, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets the caption font.
    ///
    /// # Arguments
    ///
    /// * `font` - The font handle.
    ///
    /// # Returns
    ///
    /// The icon, for chaining.
    #[must_use]
    pub fn font(mut self, font: Font) -> Self {
        self.style.font = font;
        self
    }

    /// Sets the caption color.
    ///
    /// # Arguments
    ///
    /// * `color` - The caption color (a selected icon's caption is always white).
    ///
    /// # Returns
    ///
    /// The icon, for chaining.
    #[must_use]
    pub fn font_color(mut self, color: Color) -> Self {
        self.style.font_color = color;
        self
    }

    /// Starts the icon selected or not.
    ///
    /// # Arguments
    ///
    /// * `selected` - The starting state.
    ///
    /// # Returns
    ///
    /// The icon, for chaining.
    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.set_selected(selected);
        self
    }

    /// Selects or deselects the icon.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `selected` - The new state.
    pub fn set_selected(&mut self, selected: bool) {
        if self.selected != selected {
            self.selected = selected;
            self.set_invalidated(true);
        }
    }

    /// Returns whether the icon is selected.
    ///
    /// # Returns
    ///
    /// `true` while selected.
    pub fn is_selected(&self) -> bool {
        self.selected
    }

    /// Changes the picture.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the new image file.
    pub fn set_path(&mut self, path: impl Into<String>) {
        self.path = path.into();
        self.set_invalidated(true);
    }

    /// Returns the picture's path.
    ///
    /// # Returns
    ///
    /// The path.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Sets the picture drawn while the icon is selected.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the selected-state image file.  It is loaded when first painted.
    ///
    /// # Returns
    ///
    /// The `IconWidget`, for chaining.
    pub fn selected_image(mut self, path: impl Into<String>) -> Self {
        self.set_selected_image(Some(path.into()));
        self
    }

    /// Sets or clears the picture drawn while the icon is selected.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the selected-state image file, or `None` to draw the normal picture
    ///   when selected.
    pub fn set_selected_image(&mut self, path: Option<String>) {
        self.selected_path = path;
        self.set_invalidated(true);
    }

    /// Returns the path of the picture drawn while the icon is selected.
    ///
    /// # Returns
    ///
    /// The path, or `None` if the icon draws its normal picture when selected.
    pub fn selected_image_path(&self) -> Option<&str> {
        self.selected_path.as_deref()
    }

    /// Changes the caption.
    ///
    /// # Arguments
    ///
    /// * `caption` - The new caption.
    pub fn set_caption(&mut self, caption: impl Into<String>) {
        self.caption = caption.into();
        self.set_invalidated(true);
    }

    /// Returns the caption.
    ///
    /// # Returns
    ///
    /// The caption.
    pub fn caption(&self) -> &str {
        &self.caption
    }
}
