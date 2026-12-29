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

//! # Expander
//!
//! A titled section that shows or hides its contents when its header is clicked.  Advanced
//! options clutter a dialog; hiding them behind a disclosure keeps the simple case simple.
//!
//! `Expander` is a [`Composite`] with one part, a [`Panel`] named `"content"`, below a header
//! that holds a triangle and the title.  Add controls to the content panel like to any other
//! widget (`Engine::add_child_widget(content, ..)`).
//!
//! ```text
//!   Expander
//!    ├── header   (drawn by the expander: triangle + title)
//!    └── "content"  Panel   (hidden while collapsed: its children keep their IDs and state)
//! ```
//!
//! Expanding or collapsing **resizes the expander**: it is as tall as its header when collapsed,
//! and as tall as its header plus its content when expanded.  A parent with a layout (such as a
//! `Column`) moves the siblings that follow it; otherwise move them from the `Toggled` callback.
//! Hidden content is not drawn, receives no mouse events, and is skipped by the Tab key.
//!
//! A click, Space, or the mnemonic **animates** the change: the expander's `height` slides to
//! its new value over [`DEFAULT_DURATION`] (180 ms) with ease-out, and the content stays shown
//! until a collapsing expander is down to its header.  `is_expanded` and `Toggled` report the
//! new state at once.  With reduced motion on (`Engine::set_reduced_motion`) the expander
//! resizes at once.  [`Expander::set_expanded`] and the `expanded` property never animate.
//!
//! A click on the header, Space while the expander has the keyboard focus, or its mnemonic (an
//! `_` before a letter of the title) toggles it and emits `Toggled { id, checked }`, where
//! `checked` is the new *expanded* state.
//!
//! ```mermaid
//! flowchart LR
//!   C[Click the header] --> T[toggle]
//!   K[Space] --> T
//!   M[Mnemonic] --> T
//!   T --> A[animate height, 180 ms]
//!   A --> R[content hidden or shown]
//!   T --> E[Toggled]
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod_widgets::expander::Expander;
//!
//! let advanced = Expander::new("Advanced options").at(10, 10).size(260, 120);
//!
//! assert!(!advanced.is_expanded());
//! ```

use crate::theme::theme;
use pushrod::accessibility::{AccessActions, AccessInfo, Role, Toggled};
use pushrod::animation::{DEFAULT_DURATION, Easing};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::controllers::{ClickController, ControllerEvent};
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::Key;
use pushrod::layout::direction::mirror;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_text, set_core_property, track,
};
use pushrod::registry::PropertyValue;
use pushrod::state::{Persist, WidgetState};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};

use crate::panel::Panel;

/// The height of the header (triangle and title), in pixels.
pub const HEADER_HEIGHT: u32 = 22;

/// The name of the part that holds the expander's contents.
pub const CONTENT_PART: &str = "content";

/// The default background in the classic theme: a light gray.  An expander is built with the
/// current theme's [`surface`](crate::theme::Theme::surface) color.
pub const BACKGROUND: Color = Color::RGBA(236, 236, 236, 255);

/// The triangle's width, in pixels (it is as tall as it is wide, and points right or down).
const TRIANGLE: i32 = 9;

/// Distance from the left edge to the triangle, in pixels.
const TRIANGLE_INSET: i32 = 3;

/// Distance from the left edge to the title, in pixels.
const TITLE_INSET: i32 = 18;

/// A collapsible section: a header with a triangle and a title over a content panel.
///
/// See the [module documentation](self) for its behavior.
#[derive(Debug)]
pub struct Expander {
    core: WidgetCore,
    style: TextStyle,
    parts: PartList,
    title: String,
    expanded: bool,
    content_height: u32,
    pressed: bool,
}

impl Widget for Expander {
    /// Returns the expander's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the expander's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Returns the expander as [`Persist`], so its expanded state is remembered.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_persist(&self) -> Option<&dyn Persist> {
        Some(self)
    }

    /// Returns the expander as a mutable [`Persist`].
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_persist_mut(&mut self) -> Option<&mut dyn Persist> {
        Some(self)
    }

    /// Only the header inverts while pressed, so the outline turns white only when the header is the
    /// whole widget.
    ///
    /// # Returns
    ///
    /// `true` while a collapsed expander is pressed.
    fn focus_on_dark(&self) -> bool {
        self.pressed && !self.expanded
    }

    /// Returns the keyboard mnemonic marked with `_` in the title (see
    /// [`paint::parse_mnemonic`]).
    ///
    /// # Returns
    ///
    /// The lowercased mnemonic character, or `None` if the title has none.
    fn mnemonic(&self) -> Option<char> {
        paint::mnemonic_of(&self.title)
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("title", self.get_title()));
        list.push(Property::bool("expanded", self.expanded));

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
            "title" => {
                let t = expect_text(name, value)?.to_string();

                track(self, |w| w.set_title(t))
            }
            "expanded" => {
                let b = expect_bool(name, value)?;

                track(self, |w| w.set_expanded(b))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// The widget's role (a group), name, expanded state, and actions.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group)
            .with_name(&self.title)
            .with_toggled(Toggled::from(self.expanded))
            .with_actions(AccessActions::CLICK | AccessActions::FOCUS)
    }

    /// Returns the expander as a [`Composite`].
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the expander as a mutable [`Composite`].
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }

    /// Draws the header: the background, the triangle (pointing right when collapsed, down when
    /// expanded), and the title.  While the mouse button is held down on the header it is inverted:
    /// filled in the title color, with the triangle and title in white.  The one-pixel light gray
    /// border takes a style's `border_color` and `border_width`; a width of zero draws none.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the expander.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();
        let foreground = style.foreground.unwrap_or(self.style.font_color);
        let font = style.font.as_ref().unwrap_or(&self.style);
        let width = self.get_size().w;
        let header = Rect::new(0, 0, width, HEADER_HEIGHT.min(self.get_size().h));
        let background = style.background.unwrap_or(self.get_color());

        paint::fill(p, background);

        // A style can recolor the border, or remove it with a width of zero.
        let border = style.border_width.unwrap_or(theme().border_width);

        if border > 0 {
            paint::border(
                p,
                self.get_size(),
                style.border_color.unwrap_or(theme().divider),
                border,
            );
        }

        // Pressed: the header is inverted, in the title color with white ink.
        let ink = if self.pressed {
            p.fill_rect(header, foreground);
            Color::WHITE
        } else {
            foreground
        };

        // Right to left, the triangle and the title are mirrored: the triangle sits at the
        // right and points left.
        let place = |rect: Rect| {
            if self.is_rtl() {
                mirror(rect, width)
            } else {
                rect
            }
        };

        paint_triangle(p, self.expanded, header.h as i32, ink, &place);

        if width as i32 > TITLE_INSET {
            paint::text_with_mnemonic(
                p,
                place(Rect::new(
                    TITLE_INSET,
                    0,
                    width - TITLE_INSET as u32,
                    header.h,
                )),
                font,
                ink,
                &self.title,
                Truncate::End,
            );
        }
    }

    /// Feeds the click controller, toggles on Space or the mnemonic, and re-emits the pointer
    /// events that land on the header.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the expander.
    /// * `ctx` - The context used to emit `Toggled`.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the pointer events and the Space key press it handles;
    /// otherwise [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        // A mnemonic key (Alt plus the underlined letter) toggles the expander.
        if let Event::Activated { id } = event {
            if *id == self.get_id() {
                self.toggle(ctx);
            }

            return Propagation::Continue;
        }

        if let Event::KeyPressed {
            key: Key::Char(' '),
            repeat: false,
            ..
        } = event
        {
            self.toggle(ctx);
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

    /// Follows the click controller: shows the pressed look, and toggles on a click.
    ///
    /// # Arguments
    ///
    /// * `event` - What the controller reported.
    /// * `ctx` - The context used to emit `Toggled`.
    ///
    /// # Returns
    ///
    /// Always [`Propagation::Continue`].
    fn on_controller_event(&mut self, event: &ControllerEvent, ctx: &mut EventCtx) -> Propagation {
        match event {
            ControllerEvent::ClickPressed => self.set_pressed(true),
            ControllerEvent::ClickArmed(armed) => self.set_pressed(*armed),
            ControllerEvent::Clicked { .. } => {
                self.set_pressed(false);
                self.toggle(ctx);
            }
            ControllerEvent::ClickCancelled => self.set_pressed(false),
            _ => {}
        }

        Propagation::Continue
    }
}

impl Composite for Expander {
    /// Creates the content panel, in the expander's color.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut content = Panel::new();

        content.set_color(self.get_color());
        parts.add(CONTENT_PART, content);
    }

    /// Returns the expander's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the expander's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Shows the content while expanded (or while a collapse is still animating) and hides it
    /// while collapsed, and gives it the expander's color.  If the keyboard focus was
    /// inside the content that was just hidden, the focus is cleared.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `_ctx` - Not used.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        let Some(content) = self.content() else {
            return;
        };

        let shown = self.content_shown();

        if let Some(widget) = cache.get_mut(content) {
            if widget.is_hidden() == shown {
                widget.set_hidden(!shown);
            }

            // The content takes the expander's color, so the two look like one surface.
            if widget.get_color() != self.get_color() {
                widget.set_color(self.get_color());
            }
        }

        if !shown
            && let Some(focused) = cache.focused()
            && is_inside(cache, focused, content)
        {
            cache.clear_focus();
        }
    }

    /// Places the content panel under the header, inside the border; while the height is
    /// animating, the panel is only as tall as the room under the header.
    ///
    /// # Returns
    ///
    /// The content panel and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        self.content()
            .map(|id| {
                (
                    id,
                    Rect::new(
                        1,
                        HEADER_HEIGHT as i32,
                        self.get_size().w.saturating_sub(2),
                        self.visible_content_height().saturating_sub(1),
                    ),
                )
            })
            .into_iter()
            .collect()
    }
}

impl Expander {
    /// Creates a collapsed expander.
    ///
    /// It is 200 pixels wide, its header is [`HEADER_HEIGHT`] tall, and its content is 100
    /// pixels tall once expanded.  It sits at the upper left-hand corner of its parent, can take
    /// keyboard focus, and has a light gray background and border, and `set_color` changes the background.
    ///
    /// # Arguments
    ///
    /// * `title` - The text after the triangle.
    ///
    /// # Returns
    ///
    /// The new `Expander`.
    pub fn new(title: impl Into<String>) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(200, HEADER_HEIGHT));

        // Space arrives as a key press.  Set the mask first: adding a controller ORs in its own.
        core.set_event_mask(EventMask::KEYBOARD);
        core.add_controller(ClickController::new());

        let mut expander = Self {
            core,
            style: TextStyle::new(theme().font.clone(), theme().text, TextJustify::Left),
            parts: PartList::new(),
            title: title.into(),
            expanded: false,
            content_height: 100,
            pressed: false,
        };

        expander.set_color(theme().surface);
        expander.set_behavior(Behavior::FOCUSABLE);
        expander
    }

    /// Sets whether the expander's expanded state is remembered between launches (on by default, for a
    /// named expander); see [`Widget::set_persist`].
    ///
    /// # Arguments
    ///
    /// * `persist` - `false` to opt out.
    ///
    /// # Returns
    ///
    /// The expander, for chaining.
    #[must_use]
    pub fn persist(mut self, persist: bool) -> Self {
        self.set_persist(persist);
        self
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
    /// The expander, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width, and the height the expander has **when expanded**: the header plus the
    /// content.  While collapsed it is only as tall as its header.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Expanded height in pixels, including the header.
    ///
    /// # Returns
    ///
    /// The expander, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.content_height = height.saturating_sub(HEADER_HEIGHT);
        self.apply_size(width);
        self
    }

    /// Sets the title font.
    ///
    /// # Arguments
    ///
    /// * `font` - The font handle.
    ///
    /// # Returns
    ///
    /// The expander, for chaining.
    #[must_use]
    pub fn font(mut self, font: Font) -> Self {
        self.style.font = font;
        self
    }

    /// Sets the title color.
    ///
    /// # Arguments
    ///
    /// * `color` - The title color.
    ///
    /// # Returns
    ///
    /// The expander, for chaining.
    #[must_use]
    pub fn font_color(mut self, color: Color) -> Self {
        self.style.font_color = color;
        self
    }

    /// Starts the expander expanded or collapsed.
    ///
    /// # Arguments
    ///
    /// * `expanded` - The starting state.
    ///
    /// # Returns
    ///
    /// The expander, for chaining.
    #[must_use]
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.set_expanded(expanded);
        self
    }

    /// Expands or collapses the expander, resizes it, and invalidates it.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `expanded` - `true` to show the content.
    pub fn set_expanded(&mut self, expanded: bool) {
        if self.expanded != expanded {
            self.expanded = expanded;

            let mut visual = self.state();

            visual.set(VisualState::CHECKED, expanded);
            self.set_state(visual);
            self.apply_size(self.get_size().w);
        }
    }

    /// Returns whether the content is shown.
    ///
    /// # Returns
    ///
    /// `true` while expanded.
    pub fn is_expanded(&self) -> bool {
        self.expanded
    }

    /// Sets the height of the content, and resizes the expander if it is expanded.
    ///
    /// # Arguments
    ///
    /// * `height` - The content's height in pixels, not counting the header.
    pub fn set_content_height(&mut self, height: u32) {
        self.content_height = height;
        self.apply_size(self.get_size().w);
    }

    /// Returns the height of the content.
    ///
    /// # Returns
    ///
    /// The content's height in pixels, whether or not it is shown.
    pub fn content_height(&self) -> u32 {
        self.content_height
    }

    /// Returns the content panel: add controls to it with `Engine::add_child_widget`.
    ///
    /// # Returns
    ///
    /// The panel's ID, or `None` before the expander is added to a window.
    pub fn content(&self) -> Option<WidgetId> {
        self.parts.get(CONTENT_PART)
    }

    /// Sets the title, and invalidates the expander.
    ///
    /// # Arguments
    ///
    /// * `title` - The new title.
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
        self.set_invalidated(true);
    }

    /// Returns the title.
    ///
    /// # Returns
    ///
    /// A copy of the title.
    pub fn get_title(&self) -> String {
        self.title.clone()
    }

    /// Returns whether the header is drawn pressed (the mouse button is down on it).
    ///
    /// # Returns
    ///
    /// `true` while pressed.
    pub fn is_pressed(&self) -> bool {
        self.pressed
    }

    /// Toggles the expander as a click would, and emits `Toggled { id, checked }` with the new
    /// expanded state.  The height slides to its new value over [`DEFAULT_DURATION`] with
    /// ease-out (at once with reduced motion on); outside an engine it stays where it was until
    /// [`Expander::set_expanded`] is called.
    ///
    /// # Arguments
    ///
    /// * `ctx` - The context used to emit `Toggled`.
    pub fn toggle(&mut self, ctx: &mut EventCtx) {
        let from = self.get_size();

        self.set_expanded(!self.expanded);

        let to = self.get_size().h;

        // Back to where it was, then slide to the new height.  Always asked for, so a toggle
        // made while an earlier one is still sliding replaces it.
        Widget::set_size(self, from);
        ctx.animate(
            self.get_id(),
            "height",
            f64::from(to),
            DEFAULT_DURATION,
            Easing::EaseOut,
        );

        ctx.emit(Event::Toggled {
            id: self.get_id(),
            checked: self.expanded,
        });
    }

    /// Returns the height the state calls for: the header alone when collapsed, the header and
    /// the content when expanded.
    ///
    /// # Returns
    ///
    /// The height in pixels.
    fn target_height(&self) -> u32 {
        if self.expanded {
            HEADER_HEIGHT + self.content_height
        } else {
            HEADER_HEIGHT
        }
    }

    /// Returns how much of the content fits under the header now: all of it once settled, less
    /// while the height is animating.
    ///
    /// # Returns
    ///
    /// The height in pixels.
    fn visible_content_height(&self) -> u32 {
        self.content_height
            .min(self.get_size().h.saturating_sub(HEADER_HEIGHT))
    }

    /// Returns whether the content is shown: while expanded, and while a collapse is still
    /// animating down to the header.
    ///
    /// # Returns
    ///
    /// `true` if the content panel should be visible.
    fn content_shown(&self) -> bool {
        self.expanded || self.get_size().h > HEADER_HEIGHT
    }

    /// Resizes to the width given and the height the state calls for.
    ///
    /// # Arguments
    ///
    /// * `width` - The width in pixels.
    fn apply_size(&mut self, width: u32) {
        Widget::set_size(self, size(width, self.target_height()));
    }

    /// Sets the pressed look, repainting only on a change.
    fn set_pressed(&mut self, pressed: bool) {
        if self.pressed != pressed {
            self.pressed = pressed;
            self.set_invalidated(true);
        }
    }
}

/// Draws the disclosure triangle in the header: pointing right when collapsed, down when
/// expanded, centered vertically in a header `height` pixels tall.  `place` mirrors it in a
/// right-to-left expander, so it sits at the right and points left.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `expanded` - Which way it points.
/// * `height` - The header's height.
/// * `color` - The triangle's color.
/// * `place` - Turns each left-to-right rectangle into the one to fill.
fn paint_triangle(
    p: &mut dyn Painter,
    expanded: bool,
    height: i32,
    color: Color,
    place: &dyn Fn(Rect) -> Rect,
) {
    let top = (height - TRIANGLE) / 2;
    let half = TRIANGLE / 2;

    if expanded {
        // Down: the widest bar at the top, one pixel narrower each row.
        for row in 0..=half {
            p.fill_rect(
                place(Rect::new(
                    TRIANGLE_INSET + row,
                    top + 2 + row,
                    (TRIANGLE - 2 * row) as u32,
                    1,
                )),
                color,
            );
        }
    } else {
        // Right: the tallest bar at the left, one pixel shorter each column.
        for col in 0..=half {
            p.fill_rect(
                place(Rect::new(
                    TRIANGLE_INSET + col,
                    top + col,
                    1,
                    (TRIANGLE - 2 * col) as u32,
                )),
                color,
            );
        }
    }
}

/// Returns whether a `Widget` is `ancestor` or is below it.
///
/// # Arguments
///
/// * `cache` - The cache holding the widgets.
/// * `widget` - The `Widget` to look for.
/// * `ancestor` - The `Widget` it may be inside.
///
/// # Returns
///
/// `true` if `widget` is `ancestor` or one of its descendants.
fn is_inside(cache: &WidgetCache, widget: WidgetId, ancestor: WidgetId) -> bool {
    let mut at = widget;

    for _ in 0..=cache.len() {
        if at == ancestor {
            return true;
        }

        let Some(found) = cache.get(at) else {
            return false;
        };
        let parent = found.get_parent();

        if parent == at {
            return false;
        }

        at = parent;
    }

    false
}

/// Remembers whether the expander is expanded, as `expanded`.
impl Persist for Expander {
    /// Writes whether the content shows.
    ///
    /// # Arguments
    ///
    /// * `state` - The state to fill.
    fn save_state(&self, state: &mut WidgetState) {
        state.set_bool("expanded", self.expanded);
    }

    /// Expands or collapses the expander as remembered.
    ///
    /// # Arguments
    ///
    /// * `state` - The remembered state.
    fn restore_state(&mut self, state: &WidgetState) {
        if let Some(expanded) = state.bool("expanded") {
            self.set_expanded(expanded);
        }
    }
}
