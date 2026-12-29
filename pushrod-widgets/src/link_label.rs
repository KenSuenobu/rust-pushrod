// LinkLabel Widget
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

//! # LinkLabel
//!
//! Clickable text that looks like a link: underlined, in the link color.  Use it for secondary
//! actions such as "Learn more" or "Forgot password?", which read better as links than as
//! buttons.
//!
//! The pointer becomes a hand ([`PointerShape::Link`]) over it, and it can take the keyboard
//! focus, which draws a dotted outline around the text.  A click, Return, or Space activates it
//! and emits `Activated { id }`, so an application reacts with
//! [`Engine::on_activate`](pushrod::engine::Engine::on_activate).
//!
//! # Targets
//!
//! A link made with [`LinkLabel::with_target`] also opens its URL in the system browser.  The
//! application's `on_activate` callback runs first and can stop the browser from opening by
//! calling [`Ui::cancel_open_url`](pushrod::engine::Ui::cancel_open_url).  A link without a
//! target only emits `Activated`.
//!
//! # Visited
//!
//! After it has been activated a link is drawn in the visited color, until
//! [`set_visited(false)`](LinkLabel::set_visited).  Call [`LinkLabel::track_visited`] with
//! `false` to keep the link from marking itself visited.

use crate::button::is_activation_key;
use crate::theme::theme;
use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::color::Color;
use pushrod::controllers::{ClickController, ControllerEvent};
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::pointer::PointerShape;
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_text, set_core_property, track,
};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Behavior, Widget, WidgetCore};
use std::cell::Cell;

/// The color of a link that has not been visited, in the classic theme.  A link is built with the
/// current theme's [`link`](crate::theme::Theme::link) color.
pub const LINK_COLOR: Color = Color::RGB(30, 80, 170);

/// The color of a link that has been activated, in the classic theme.  A visited link is drawn in
/// the current theme's [`visited_link`](crate::theme::Theme::visited_link) color.
pub const VISITED_COLOR: Color = Color::RGB(110, 60, 150);

/// The distance from the bottom of the text's line box up to its underline, in pixels: just
/// below the baseline.
const UNDERLINE_RISE: i32 = 3;

/// Underlined text in the link color that activates on a click, Return, or Space.
///
/// See the [module documentation](self) for its behavior.
#[derive(Debug)]
pub struct LinkLabel {
    core: WidgetCore,
    style: TextStyle,
    text: String,
    target: Option<String>,
    visited: bool,
    track_visited: bool,
    /// The bounds of the text as the last paint drew it, for the focus outline and hit test.
    text_bounds: Cell<Rect>,
}

impl Widget for LinkLabel {
    /// Returns the link's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the link's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// The link does not invert while pressed, so its outline stays black.
    ///
    /// # Returns
    ///
    /// Always `false`.
    fn focus_on_dark(&self) -> bool {
        false
    }

    /// Outlines the text, with the underline, as last drawn.
    ///
    /// # Returns
    ///
    /// The rectangle, or `None` if the link has not been painted yet or has no text.
    fn focus_rect(&self) -> Option<Rect> {
        let bounds = self.text_bounds.get();

        (bounds.w > 0 && bounds.h > 0).then(|| {
            let size = self.get_size();
            let x = (bounds.x - 3).max(0);
            let y = (bounds.y - 1).max(0);
            let right = (bounds.x + bounds.w as i32 + 3).min(size.w as i32);
            let bottom = (bounds.y + bounds.h as i32 + 1).min(size.h as i32);

            Rect::new(x, y, (right - x).max(0) as u32, (bottom - y).max(0) as u32)
        })
    }

    /// Shows the hand over the link.
    ///
    /// # Arguments
    ///
    /// * `point` - The pointer position, in the link's own coordinates.
    ///
    /// # Returns
    ///
    /// Always [`PointerShape::Link`].
    fn pointer_shape(&self, point: Point) -> Option<PointerShape> {
        let _ = point;
        Some(PointerShape::Link)
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("text", self.text.clone()));
        list.push(Property::text(
            "target",
            self.target.clone().unwrap_or_default(),
        ));
        list.push(Property::bool("visited", self.visited));

        list
    }

    /// Sets a property by name; the widget's own, or else a core property.  An empty `target`
    /// removes the target.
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
            "text" => {
                let t = expect_text(name, value)?.to_string();

                track(self, |w| w.set_text(t))
            }
            "target" => {
                let t = expect_text(name, value)?.to_string();

                track(self, |w| w.set_target((!t.is_empty()).then_some(t)))
            }
            "visited" => {
                let b = expect_bool(name, value)?;

                track(self, |w| w.set_visited(b))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// The widget's role, name, and actions.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Button)
            .with_name(&self.text)
            .with_actions(AccessActions::CLICK | AccessActions::FOCUS)
    }

    /// Draws the text in the link color, underlined.
    ///
    /// The color is the visited color once the link has been visited; a color set with
    /// [`Widget::set_style`] for the current state overrides it.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the link.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = Rect::new(0, 0, self.get_size().w, self.get_size().h);
        let style = self.style();
        let own = if self.visited {
            theme().visited_link
        } else {
            self.style.font_color
        };
        let color = style.foreground.unwrap_or(own);
        let font = style.font.as_ref().unwrap_or(&self.style);

        paint::fill(p, style.background.unwrap_or(self.get_color()));

        let drawn = paint::text(p, bounds, font, color, &self.text, Truncate::End);

        if drawn.size.w == 0 {
            self.text_bounds.set(Rect::new(0, 0, 0, 0));
            return;
        }

        // Text is left-aligned and centered vertically.
        let top = (bounds.h as i32 - drawn.size.h as i32) / 2;
        let text_bounds = Rect::new(0, top.max(0), drawn.size.w, drawn.size.h);
        let underline =
            (text_bounds.y + text_bounds.h as i32 - UNDERLINE_RISE).clamp(0, bounds.h as i32 - 1);

        p.fill_rect(Rect::new(0, underline, drawn.size.w, 1), color);

        self.text_bounds.set(text_bounds);
    }

    /// Feeds the click controller, and activates on Return or Space.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the link.
    /// * `ctx` - The context used to emit `Activated` and to ask for the URL to be opened.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the pointer events and the keys it handles; otherwise
    /// [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        // The form's default action or a screen reader's click activated this link.  The
        // `Activated` event was already emitted for the application, so only follow the link.
        if let Event::Activated { id } = event {
            if *id == self.get_id() {
                self.follow(ctx);
            }

            return Propagation::Continue;
        }

        if is_activation_key(event, self.get_id(), self.behavior()) {
            self.activate(ctx);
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

    /// Activates the link on a click.
    ///
    /// # Arguments
    ///
    /// * `event` - What the controller reported.
    /// * `ctx` - The context used to emit `Activated`.
    ///
    /// # Returns
    ///
    /// Always [`Propagation::Continue`].
    fn on_controller_event(&mut self, event: &ControllerEvent, ctx: &mut EventCtx) -> Propagation {
        if matches!(event, ControllerEvent::Clicked { .. }) {
            self.activate(ctx);
        }

        Propagation::Continue
    }
}

impl LinkLabel {
    /// Creates a link without a target.
    ///
    /// It is 150 by 20 pixels at the upper left-hand corner of its parent, can take keyboard
    /// focus, and has a transparent background until set with `set_color`.
    ///
    /// ```rust
    /// use pushrod_widgets::link_label::LinkLabel;
    ///
    /// let forgot = LinkLabel::new("Forgot password?").at(20, 20);
    /// ```
    ///
    /// # Arguments
    ///
    /// * `text` - The link's text.
    ///
    /// # Returns
    ///
    /// The new `LinkLabel`.
    pub fn new(text: impl Into<String>) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(150, 20));

        // Return and Space arrive as key presses.  Set the mask first: adding a controller ORs
        // in its own.
        core.set_event_mask(EventMask::KEYBOARD);
        core.add_controller(ClickController::new());

        let mut link = Self {
            core,
            style: TextStyle::new(theme().font.clone(), theme().link, TextJustify::Left),
            text: text.into(),
            target: None,
            visited: false,
            track_visited: true,
            text_bounds: Cell::new(Rect::new(0, 0, 0, 0)),
        };

        link.set_behavior(Behavior::FOCUSABLE);
        link
    }

    /// Creates a link that opens a URL in the system browser when activated.
    ///
    /// ```rust
    /// use pushrod_widgets::link_label::LinkLabel;
    ///
    /// let more = LinkLabel::with_target("Learn more", "https://example.com/docs");
    /// ```
    ///
    /// # Arguments
    ///
    /// * `text` - The link's text.
    /// * `url` - The URL to open.
    ///
    /// # Returns
    ///
    /// The new `LinkLabel`.
    pub fn with_target(text: impl Into<String>, url: impl Into<String>) -> Self {
        let mut link = Self::new(text);

        link.target = Some(url.into());
        link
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
    /// The link, for chaining.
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
    /// The link, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets the text font.
    ///
    /// # Arguments
    ///
    /// * `font` - The font handle.
    ///
    /// # Returns
    ///
    /// The link, for chaining.
    #[must_use]
    pub fn font(mut self, font: Font) -> Self {
        self.style.font = font;
        self
    }

    /// Sets the color of the text while the link is unvisited.
    ///
    /// # Arguments
    ///
    /// * `color` - The link color.
    ///
    /// # Returns
    ///
    /// The link, for chaining.
    #[must_use]
    pub fn font_color(mut self, color: Color) -> Self {
        self.style.font_color = color;
        self
    }

    /// Chooses whether the link marks itself visited when activated (the default).
    ///
    /// # Arguments
    ///
    /// * `track` - `false` to keep the link in its normal color after it is activated.
    ///
    /// # Returns
    ///
    /// The link, for chaining.
    #[must_use]
    pub fn track_visited(mut self, track: bool) -> Self {
        self.track_visited = track;
        self
    }

    /// Sets the link's text.
    ///
    /// # Arguments
    ///
    /// * `text` - The new text.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.set_invalidated(true);
    }

    /// Returns the link's text.
    ///
    /// # Returns
    ///
    /// A copy of the text.
    pub fn get_text(&self) -> String {
        self.text.clone()
    }

    /// Sets, changes or removes the URL opened on activation.
    ///
    /// # Arguments
    ///
    /// * `target` - The URL, or `None` to only emit `Activated`.
    pub fn set_target(&mut self, target: Option<String>) {
        self.target = target;
    }

    /// Returns the URL opened on activation.
    ///
    /// # Returns
    ///
    /// The URL, or `None` if the link has no target.
    pub fn target(&self) -> Option<&str> {
        self.target.as_deref()
    }

    /// Marks the link visited or unvisited, which changes its color.
    ///
    /// # Arguments
    ///
    /// * `visited` - `true` to draw the link in the visited color.
    pub fn set_visited(&mut self, visited: bool) {
        if self.visited != visited {
            self.visited = visited;
            self.set_invalidated(true);
        }
    }

    /// Returns whether the link is drawn as visited.
    ///
    /// # Returns
    ///
    /// `true` once the link was activated (with tracking on) or set visited.
    pub fn is_visited(&self) -> bool {
        self.visited
    }

    /// Activates the link: emits `Activated`, asks for the target URL to be opened (after the
    /// application's callbacks have run), and marks it visited.
    ///
    /// # Arguments
    ///
    /// * `ctx` - The context used to emit the event and to request the URL.
    pub fn activate(&mut self, ctx: &mut EventCtx) {
        ctx.emit(Event::Activated { id: self.get_id() });
        self.follow(ctx);
    }

    /// Requests the target's URL, when there is one, and marks the link visited.
    ///
    /// # Arguments
    ///
    /// * `ctx` - The context used to ask for the URL to be opened.
    fn follow(&mut self, ctx: &mut EventCtx) {
        if let Some(url) = &self.target {
            ctx.request_open_url(url.clone());
        }

        if self.track_visited {
            self.set_visited(true);
        }
    }
}
