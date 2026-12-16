// Choice button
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

//! # Choice button
//!
//! A [`ChoiceButton`] picks one of several options compactly.  It shows the selected option in
//! a framed box and works in one of two [`ChoiceMode`]s:
//!
//! - **[`ChoiceMode::Popup`]** (the default): pressing the button opens a list of every option
//!   over it, placed so the selected option sits under the pointer.  A down arrow at the right
//!   marks the button.
//! - **[`ChoiceMode::Cycle`]**: each click shows the next option, and Shift-click the previous
//!   one, without a list.  A small circle at the left marks the button.  It is the most compact
//!   choice for two to five options.
//!
//! ```text
//!   Popup, closed           Popup, open                Cycle
//!   ┌──────────────────┐    ┌──────────────────┐       ┌──────────────┐
//!   │ Medium         ▼ │    │    Small         │       │ ○ Left       │
//!   └──────────────────┘    │████Medium████████│       └──────────────┘
//!                           │    Large         │
//!                           └──────────────────┘
//! ```
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Closed
//!     Closed --> Open: press, Space, Up, or Down (Popup)
//!     Open --> Closed: choose an option (SelectionChanged)
//!     Open --> Closed: Escape, or a press outside
//!     Closed --> Closed: click or Space (Cycle, SelectionChanged)
//! ```
//!
//! # Parts
//!
//! The button is a [`Composite`].  Its `"list"` part is the pop-up [`Menu`], and the menu's
//! rows are [`MenuItem`] parts, one per option, so each option can be retrieved and restyled
//! (font, color, text) like any other widget.  [`ChoiceButton::items`] returns the rows;
//! [`ChoiceButton::add_item`], [`ChoiceButton::insert_item`], [`ChoiceButton::remove_item`],
//! and [`ChoiceButton::set_item_text`] change them.  In cycle mode the list is never shown, but
//! the rows are still the options.
//!
//! # Mouse
//!
//! In popup mode, pressing the button opens the list with the selected option highlighted.
//! Either drag to an option and release, or click the button and then click an option.  A press
//! outside the list closes it without a change.  In cycle mode, a click selects the next option
//! (after the last comes the first) and a Shift-click the previous one; the button is drawn
//! inverted while the mouse button is held down on it.
//!
//! # Keyboard
//!
//! | Mode | Key | What it does |
//! |---|---|---|
//! | Popup | Space, Up, Down | Opens the list with the selected option highlighted |
//! | Popup, list open | Up, Down, Home, End | Move the highlight |
//! | Popup, list open | Return, Space | Choose the highlighted option |
//! | Popup, list open | Escape | Close the list without a change |
//! | Cycle | Space, Down, Right | Select the next option |
//! | Cycle | Shift+Space, Up, Left | Select the previous option |
//!
//! # Events
//!
//! `SelectionChanged { id }` whenever the selected option changes, whether the user, the
//! application ([`ChoiceButton::set_selected`]), or removing the selected option changed it.
//! Read the new selection with [`ChoiceButton::selected`]; register a callback with
//! `Engine::on_selection_change`.  Opening and closing the list emit `EngineEvent::MenuOpened`
//! and `EngineEvent::MenuClosed`, and choosing an option also emits the row's own `Clicked` and
//! `Triggered`, as any menu item does.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_widgets::choice_button::{ChoiceButton, ChoiceMode};
//!
//! let mut engine: Engine<Option<usize>> = Engine::new(size(400, 300), 60);
//! let size_choice = engine.add_widget(
//!     ChoiceButton::new(["Small", "Medium", "Large"])
//!         .select(1)
//!         .at(60, 14)
//!         .size(140, 24),
//! );
//! let align = engine.add_widget(
//!     ChoiceButton::new(["Left", "Center", "Right"])
//!         .mode(ChoiceMode::Cycle)
//!         .at(60, 50)
//!         .size(110, 24),
//! );
//!
//! engine.on_selection_change(size_choice, move |chosen, ui| {
//!     *chosen = ui
//!         .widgets()
//!         .get_as::<ChoiceButton>(size_choice)
//!         .and_then(ChoiceButton::selected);
//! });
//!
//! let choice = engine.widgets().get_as::<ChoiceButton>(size_choice).unwrap();
//!
//! assert_eq!(choice.items().len(), 3);
//! assert_eq!(choice.selected_text().as_deref(), Some("Medium"));
//! assert_eq!(
//!     engine.widgets().get_as::<ChoiceButton>(align).unwrap().get_mode(),
//!     ChoiceMode::Cycle
//! );
//! ```

use crate::menu::{Menu, MenuItem};
use crate::radio_button::RadioButton;
use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder, TypedParts};
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::layout::direction::mirror;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_int, expect_text, set_core_property, track,
};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, VisualState, Widget, WidgetCore, WidgetId};

/// The name of the choice button's pop-up list part.
pub const LIST_PART: &str = "list";

/// The default height of a choice button, in pixels.
pub const CHOICE_HEIGHT: u32 = 24;

/// How far the light inner frame sits inside the button's edge, in pixels.
const INNER_FRAME_INSET: i32 = 2;

/// The color of the light inner frame.
const INNER_FRAME_COLOR: Color = Color::RGB(200, 200, 200);

/// How far inside the button's edge the dotted focus outline is drawn, inside the inner frame.
const FOCUS_INSET: u32 = 4;

/// Where the text starts in popup mode, from the left edge.
const POPUP_TEXT_X: i32 = 8;

/// Where the text starts in cycle mode, after the circle.
const CYCLE_TEXT_X: i32 = 28;

/// The width of the down arrow in popup mode.
const ARROW_WIDTH: i32 = 9;

/// Where the down arrow starts, from the right edge.
const ARROW_FROM_RIGHT: i32 = 18;

/// Where the circle starts in cycle mode, from the left edge.
const CIRCLE_X: i32 = 8;

/// The diameter of the circle in cycle mode.
const CIRCLE_SIZE: i32 = 12;

/// How far, in pixels, the pointer must move between pressing the button and releasing it for
/// the release to choose the option under it.  A release closer to the press is a click, which
/// leaves the list open.
const DRAG_SLOP: i32 = 4;

/// How a [`ChoiceButton`] lets the user choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum ChoiceMode {
    /// Pressing the button opens a list of the options over it, with the selected option under
    /// the pointer.
    #[default]
    Popup,
    /// Each click selects the next option, and Shift-click the previous one, without a list.
    Cycle,
}

/// A [`ChoiceButton`]'s parts by role.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChoiceButtonParts {
    /// The pop-up list: a [`Menu`].
    pub list: WidgetId,
    /// The list's rows, one [`MenuItem`] per option, top to bottom.
    pub items: Vec<WidgetId>,
}

/// Something that happened to the button, applied the next time its parts are synced (when the
/// button can reach its list through the cache).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    /// Open the list, or close it if it is open.
    Toggle,
    /// Open the list unless it is open (a key or the application asked).
    Open,
    /// The left button, pressed on the button, was released at a point relative to the button,
    /// far enough from the press to be a drag.
    Release(Point),
}

/// A button that picks one of several options, as a pop-up list or by cycling through them.
///
/// See the [module documentation](self) for the mouse and keyboard behavior, the parts, and the
/// events.
#[derive(Debug)]
pub struct ChoiceButton {
    core: WidgetCore,
    parts: PartList,
    style: TextStyle,
    mode: ChoiceMode,
    /// The options given to the builder, until the button is added to a cache.
    pending: Vec<String>,
    requests: Vec<Request>,
    /// The rows of the list, as of the last sync.
    items: Vec<WidgetId>,
    /// The text of each row without its mnemonic marker, as of the last sync.
    texts: Vec<String>,
    /// The index of the selected option.
    selected: Option<usize>,
    /// The row of the selected option, once the rows exist.  `None` after
    /// [`ChoiceButton::set_selected`] until the next sync, so the index decides.
    selected_id: Option<WidgetId>,
    /// The row last reported with `SelectionChanged` (or selected when the button was built).
    reported: Option<WidgetId>,
    /// Whether the parts have been synced once, so the starting selection is not reported.
    synced: bool,
    /// Where the left button went down, in window coordinates, while it is held in popup mode.
    press_at: Option<Point>,
    /// Whether the list was open at the last sync.
    open: bool,
    /// Whether the left button went down on the button in cycle mode and is still held.
    armed: bool,
}

impl Widget for ChoiceButton {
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

    /// Puts the focus outline inside the light inner frame.
    ///
    /// # Returns
    ///
    /// The rectangle, or `None` if the button is too small for one.
    fn focus_rect(&self) -> Option<Rect> {
        paint::inset_rect(self.get_size(), FOCUS_INSET)
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties: `selected` (the option's index, `-1` for none) and `mode` (`popup` or
    /// `cycle`).
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);
        let selected = self.selected.map_or(-1, |index| index as i64);

        list.push(Property::int("selected", selected));
        list.push(Property::text("mode", mode_name(self.mode)));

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
    /// Returns [`Error::Property`] if there is no such property or the value is the wrong kind
    /// or out of range (an index past the last option, or a mode other than `popup` or
    /// `cycle`).
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "selected" => {
                let index = expect_int(name, value)?;
                let selected = match usize::try_from(index) {
                    Ok(index) if index < self.option_count() => Some(index),
                    Err(_) if index == -1 => None,
                    _ => return Err(Error::property(name, "no option has this index")),
                };

                track(self, |w| w.set_selected(selected))
            }
            "mode" => {
                let mode = match expect_text(name, value)? {
                    "popup" => ChoiceMode::Popup,
                    "cycle" => ChoiceMode::Cycle,
                    _ => return Err(Error::property(name, "must be popup or cycle")),
                };

                track(self, |w| w.set_mode(mode))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the button to a screen reader.
    ///
    /// # Returns
    ///
    /// A button whose value is the selected option's text.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Button)
            .with_value(self.selected_text().unwrap_or_default())
            .with_actions(AccessActions::CLICK | AccessActions::FOCUS)
    }

    /// Draws the button: a white box with a one-pixel black frame and a light inner frame, the
    /// selected option's text, and a down arrow (popup mode) or a circle (cycle mode).  While
    /// pressed in cycle mode, the inside is inverted.  Colors and the font set with
    /// [`Widget::set_style`] for the current state override the button's own.  Right to left,
    /// the arrow, circle, and text are mirrored.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the button.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let width = bounds.w;
        let style = self.style();
        let (background, foreground) = paint::pressed_colors(
            self.is_pressed(),
            style.background.unwrap_or(self.get_color()),
            style.foreground.unwrap_or(self.style.font_color),
        );
        let font = style.font.as_ref().unwrap_or(&self.style);
        let place = |rect: Rect| {
            if self.is_rtl() {
                mirror(rect, width)
            } else {
                rect
            }
        };

        paint::fill(p, background);
        paint::border(
            p,
            bounds,
            style.border_color.unwrap_or(Color::BLACK),
            style.border_width.unwrap_or(1),
        );

        let inner = Rect::new(
            INNER_FRAME_INSET,
            INNER_FRAME_INSET,
            width.saturating_sub(2 * INNER_FRAME_INSET as u32),
            bounds.h.saturating_sub(2 * INNER_FRAME_INSET as u32),
        );

        paint::border_rect(p, inner, INNER_FRAME_COLOR, 1);

        let middle = bounds.h as i32 / 2;
        let (text_x, text_right) = match self.mode {
            ChoiceMode::Popup => {
                let arrow_x = width as i32 - ARROW_FROM_RIGHT;

                paint_down_arrow(p, arrow_x, middle, foreground, &place);
                (POPUP_TEXT_X, arrow_x)
            }
            ChoiceMode::Cycle => {
                let radius = CIRCLE_SIZE / 2;
                let circle = place(Rect::new(
                    CIRCLE_X,
                    middle - radius,
                    CIRCLE_SIZE as u32,
                    CIRCLE_SIZE as u32,
                ));
                let (cx, cy) = (circle.x + radius, circle.y + radius);

                RadioButton::fill_disc(p, cx, cy, radius, foreground);
                RadioButton::fill_disc(p, cx, cy, radius - 1, background);
                (CYCLE_TEXT_X, width as i32 - INNER_FRAME_INSET - 2)
            }
        };

        if let Some(text) = self.selected_text()
            && text_right > text_x
        {
            paint::text(
                p,
                place(Rect::new(text_x, 0, (text_right - text_x) as u32, bounds.h)),
                font,
                foreground,
                &text,
                Truncate::End,
            );
        }
    }

    /// Opens the list (popup mode) or steps through the options (cycle mode) on a press, a
    /// release, a key, or the button's activation.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the button.
    /// * `ctx` - Gives the button's position and the modifiers, and emits `SelectionChanged`
    ///   in cycle mode.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events the button handles; otherwise
    /// [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let me = self.get_id();

        match event {
            Event::Activated { id } if *id == me => {
                self.activate(ctx, false);
                Propagation::Continue
            }
            // The list has the keys while it is open; only the ones it passes on get here.
            Event::KeyPressed { id, .. } if *id == me && self.open => Propagation::Continue,
            Event::KeyPressed {
                id, key, modifiers, ..
            } if *id == me => self.handle_key(*key, *modifiers, ctx),
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                ..
            } if *id == me => {
                match self.mode {
                    ChoiceMode::Popup => {
                        self.press_at = Some(*position);
                        self.push(Request::Toggle);
                    }
                    ChoiceMode::Cycle => {
                        self.armed = true;
                        self.set_pressed(true);
                    }
                }

                Propagation::Stop
            }
            Event::PointerReleased {
                id,
                button: MouseButton::Left,
                position,
                ..
            } if *id == me => {
                let origin = ctx.origin();
                let local = point(position.x - origin.x, position.y - origin.y);

                match self.mode {
                    ChoiceMode::Popup => {
                        if let Some(pressed) = self.press_at.take()
                            && ((position.x - pressed.x).abs() > DRAG_SLOP
                                || (position.y - pressed.y).abs() > DRAG_SLOP)
                        {
                            self.push(Request::Release(local));
                        }
                    }
                    ChoiceMode::Cycle => {
                        let inside = Rect::new(0, 0, self.get_size().w, self.get_size().h)
                            .contains(local.x, local.y);

                        if std::mem::take(&mut self.armed) && inside {
                            let back = ctx.modifiers().contains(Modifiers::SHIFT);

                            self.step(if back { -1 } else { 1 }, ctx);
                        }

                        self.set_pressed(false);
                    }
                }

                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }

    /// Returns the button as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the button as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for ChoiceButton {
    /// Creates the pop-up list, with a row for each option given to [`ChoiceButton::new`].
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let list = std::mem::take(&mut self.pending)
            .into_iter()
            .fold(Menu::new(""), |menu, text| menu.item(MenuItem::new(text)));

        parts.add(LIST_PART, list);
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

    /// Brings the button up to date: reads the rows, applies what happened since the last time
    /// (presses, releases, keys), follows an option chosen in the list, keeps the selection on
    /// the same row as rows come and go, and emits `SelectionChanged` when the selection
    /// changed.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Emits `SelectionChanged`.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let Some(list) = self.parts.get(LIST_PART) else {
            return;
        };

        self.refresh_items(cache, list);

        for request in std::mem::take(&mut self.requests) {
            self.apply(cache, list, request);
        }

        let chosen = cache.get_as_mut::<Menu>(list).and_then(Menu::take_chosen);

        if let Some(index) = chosen.and_then(|id| self.items.iter().position(|&i| i == id)) {
            self.select_index(Some(index));
        }

        if self.mode == ChoiceMode::Cycle && cache.is_popup_open(list) {
            cache.close_popup(list);
        }

        self.open = cache.is_popup_open(list);

        if self.synced {
            self.report(ctx);
        } else {
            self.synced = true;
            self.reported = self.selected_id;
        }
    }

    /// The list is placed when it opens, so nothing is laid out here.
    ///
    /// # Returns
    ///
    /// An empty list.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        Vec::new()
    }
}

impl TypedParts for ChoiceButton {
    type Parts = ChoiceButtonParts;

    /// Returns the button's parts by role.
    ///
    /// # Returns
    ///
    /// The list and its rows; the list is [`ROOT_WIDGET_ID`] and the rows are empty before the
    /// button is added to a `WidgetCache`.
    fn typed_parts(&self) -> ChoiceButtonParts {
        ChoiceButtonParts {
            list: self.list(),
            items: self.items.clone(),
        }
    }
}

impl ChoiceButton {
    /// Creates a choice button in popup mode with the first option selected (or none when
    /// there are no options).
    ///
    /// It is 140 by [`CHOICE_HEIGHT`] pixels at the upper left-hand corner of its parent, white
    /// with black text in the default font, and can take keyboard focus.
    ///
    /// ```rust
    /// use pushrod_widgets::choice_button::ChoiceButton;
    ///
    /// let size = ChoiceButton::new(["Small", "Medium", "Large"]).select(1).at(60, 14);
    ///
    /// assert_eq!(size.selected(), Some(1));
    /// assert_eq!(size.selected_text().as_deref(), Some("Medium"));
    /// ```
    ///
    /// # Arguments
    ///
    /// * `items` - The options, top to bottom; a `_` before a letter marks the option's
    ///   mnemonic in the list.
    ///
    /// # Returns
    ///
    /// The new `ChoiceButton`.
    pub fn new<I, S>(items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let pending: Vec<String> = items.into_iter().map(Into::into).collect();
        let mut core = WidgetCore::new(point(0, 0), size(140, CHOICE_HEIGHT));

        core.set_event_mask(EventMask::KEYBOARD | EventMask::POINTER_BUTTONS);

        let mut button = Self {
            core,
            parts: PartList::new(),
            style: TextStyle::new(Font::default(), Color::BLACK, TextJustify::Left),
            mode: ChoiceMode::Popup,
            texts: pending.iter().map(|text| plain(text)).collect(),
            selected: (!pending.is_empty()).then_some(0),
            pending,
            requests: Vec::new(),
            items: Vec::new(),
            selected_id: None,
            reported: None,
            synced: false,
            press_at: None,
            open: false,
            armed: false,
        };

        button.set_color(Color::WHITE);
        button.set_behavior(Behavior::FOCUSABLE);
        button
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

    /// Sets the width and height.  The list is at least as wide as the button.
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

    /// Sets how the button lets the user choose.
    ///
    /// # Arguments
    ///
    /// * `mode` - [`ChoiceMode::Popup`] or [`ChoiceMode::Cycle`].
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn mode(mut self, mode: ChoiceMode) -> Self {
        self.mode = mode;
        self
    }

    /// Selects an option to start with.  An index past the last option selects nothing.
    ///
    /// # Arguments
    ///
    /// * `index` - The option's index.
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn select(mut self, index: usize) -> Self {
        self.selected = (index < self.option_count()).then_some(index);
        self
    }

    /// Sets the font of the button's text (not of the list's rows, which are parts with fonts
    /// of their own).
    ///
    /// # Arguments
    ///
    /// * `font` - The font.
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn font(mut self, font: Font) -> Self {
        self.set_font(font);
        self
    }

    /// Sets the color of the button's text and its arrow or circle.
    ///
    /// # Arguments
    ///
    /// * `color` - The color.
    ///
    /// # Returns
    ///
    /// The button, for chaining.
    #[must_use]
    pub fn font_color(mut self, color: Color) -> Self {
        self.set_font_color(color);
        self
    }

    /// Returns how the button lets the user choose.
    ///
    /// # Returns
    ///
    /// The mode.
    pub fn get_mode(&self) -> ChoiceMode {
        self.mode
    }

    /// Changes how the button lets the user choose.  Switching to cycle mode closes the list.
    ///
    /// # Arguments
    ///
    /// * `mode` - The new mode.
    pub fn set_mode(&mut self, mode: ChoiceMode) {
        if self.mode != mode {
            self.mode = mode;
            self.set_invalidated(true);
            self.request_arrange_parts();
        }
    }

    /// Returns the index of the selected option.
    ///
    /// # Returns
    ///
    /// The index, or `None` when nothing is selected (the button has no options).
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Selects an option, as the user would; `SelectionChanged` is emitted when the parts are
    /// next synced, if the selection changed.  An index past the last option selects nothing.
    ///
    /// # Arguments
    ///
    /// * `index` - The option's index, or `None` to select nothing.
    pub fn set_selected(&mut self, index: Option<usize>) {
        let index = index.filter(|&i| i < self.option_count());

        if self.selected != index {
            self.select_index(index);
            self.request_arrange_parts();
        }
    }

    /// Returns the selected option's text, as the button shows it (without a mnemonic marker).
    ///
    /// # Returns
    ///
    /// The text, or `None` when nothing is selected.
    pub fn selected_text(&self) -> Option<String> {
        self.selected.and_then(|i| self.texts.get(i)).cloned()
    }

    /// Returns the options' texts, as the button shows them.
    ///
    /// # Returns
    ///
    /// The texts, top to bottom, as of the last time the parts were synced.
    pub fn texts(&self) -> &[String] {
        &self.texts
    }

    /// Returns the pop-up list.
    ///
    /// # Returns
    ///
    /// The ID of the [`Menu`] part, or [`ROOT_WIDGET_ID`] before the button is added to a
    /// `WidgetCache`.
    pub fn list(&self) -> WidgetId {
        self.parts.get(LIST_PART).unwrap_or(ROOT_WIDGET_ID)
    }

    /// Returns the list's rows: one [`MenuItem`] per option.
    ///
    /// # Returns
    ///
    /// The IDs, top to bottom; empty before the button is added to a `WidgetCache`.
    pub fn items(&self) -> Vec<WidgetId> {
        self.items.clone()
    }

    /// Returns whether the pop-up list is open.
    ///
    /// # Returns
    ///
    /// `true` from the sync after the list opened until the sync after it closed.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Returns whether the button is drawn pressed (cycle mode, while the mouse button is held
    /// down on it).
    ///
    /// # Returns
    ///
    /// `true` while pressed.
    pub fn is_pressed(&self) -> bool {
        self.state().contains(VisualState::PRESSED)
    }

    /// Sets the font of the button's text.
    ///
    /// # Arguments
    ///
    /// * `font` - The font.
    pub fn set_font(&mut self, font: Font) {
        self.style = TextStyle::new(font, self.style.font_color, self.style.justification);
        self.set_invalidated(true);
    }

    /// Returns the font of the button's text.
    ///
    /// # Returns
    ///
    /// The font.
    pub fn get_font(&self) -> &Font {
        &self.style.font
    }

    /// Sets the color of the button's text and its arrow or circle.
    ///
    /// # Arguments
    ///
    /// * `color` - The color.
    pub fn set_font_color(&mut self, color: Color) {
        self.style.font_color = color;
        self.set_invalidated(true);
    }

    /// Returns the color of the button's text.
    ///
    /// # Returns
    ///
    /// The color.
    pub fn get_font_color(&self) -> Color {
        self.style.font_color
    }

    /// Adds an option at the end of a choice button.  See [`ChoiceButton::insert_item`].
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the button.
    /// * `choice` - The button's ID.
    /// * `text` - The option's text.
    ///
    /// # Returns
    ///
    /// The new row's ID.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `choice` does not exist, [`Error::Composite`] if it is not a
    /// `ChoiceButton`.
    pub fn add_item(
        cache: &mut WidgetCache,
        choice: WidgetId,
        text: impl Into<String>,
    ) -> Result<WidgetId> {
        Self::insert_item(cache, choice, usize::MAX, text)
    }

    /// Inserts an option into a choice button.  The selection stays on the same option.  A
    /// button with no options selects the first one added.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the button.
    /// * `choice` - The button's ID.
    /// * `index` - The position among the options; past the end means last.
    /// * `text` - The option's text.
    ///
    /// # Returns
    ///
    /// The new row's ID.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `choice` does not exist, [`Error::Composite`] if it is not a
    /// `ChoiceButton`.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::engine::Engine;
    /// use pushrod::geometry::size;
    /// use pushrod_widgets::choice_button::ChoiceButton;
    ///
    /// let mut engine: Engine<()> = Engine::new(size(400, 300), 60);
    /// let choice = engine.add_widget(ChoiceButton::new(["Small", "Large"]));
    ///
    /// ChoiceButton::insert_item(engine.widgets(), choice, 1, "Medium").unwrap();
    ///
    /// let button = engine.widgets().get_as::<ChoiceButton>(choice).unwrap();
    ///
    /// assert_eq!(button.texts(), ["Small", "Medium", "Large"]);
    /// assert_eq!(button.selected(), Some(0));
    /// ```
    pub fn insert_item(
        cache: &mut WidgetCache,
        choice: WidgetId,
        index: usize,
        text: impl Into<String>,
    ) -> Result<WidgetId> {
        let list = Self::checked(cache, choice)?.list();
        let id = Menu::insert_item(cache, list, index, MenuItem::new(text))?;

        if let Some(button) = cache.get_as_mut::<ChoiceButton>(choice)
            && button.selected.is_none()
        {
            button.selected = Some(0);
        }

        cache.arrange_parts(choice)?;
        Ok(id)
    }

    /// Removes an option from a choice button.  Removing the selected option selects the one
    /// that takes its place (or the new last one), and emits `SelectionChanged`.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the button.
    /// * `choice` - The button's ID.
    /// * `index` - The option's index.
    ///
    /// # Returns
    ///
    /// The removed row's ID.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `choice` does not exist; [`Error::Composite`] if it is not a
    /// `ChoiceButton` or has no option `index`.
    pub fn remove_item(
        cache: &mut WidgetCache,
        choice: WidgetId,
        index: usize,
    ) -> Result<WidgetId> {
        let list = Self::checked(cache, choice)?.list();

        if index >= Self::checked(cache, choice)?.items.len() {
            return Err(Error::composite(choice, format!("has no option {index}")));
        }

        let removed = Menu::remove_item(cache, list, index)?;

        cache.arrange_parts(choice)?;
        Ok(removed)
    }

    /// Changes an option's text, in the list and, when it is selected, on the button.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the button.
    /// * `choice` - The button's ID.
    /// * `index` - The option's index.
    /// * `text` - The new text.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the text is changed.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `choice` does not exist; [`Error::Composite`] if it is not a
    /// `ChoiceButton` or has no option `index`.
    pub fn set_item_text(
        cache: &mut WidgetCache,
        choice: WidgetId,
        index: usize,
        text: impl Into<String>,
    ) -> Result<()> {
        let item = *Self::checked(cache, choice)?
            .items
            .get(index)
            .ok_or_else(|| Error::composite(choice, format!("has no option {index}")))?;

        if let Some(row) = cache.get_as_mut::<MenuItem>(item) {
            row.set_text(text);
        }

        cache.arrange_parts(choice)?;
        Ok(())
    }

    /// Opens a choice button's list from code, as a press on it does, unless it is open or
    /// the button is in cycle mode.  Close it again with `WidgetCache::close_popups`.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the button.
    /// * `choice` - The button's ID.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the list is open (or the button is in cycle mode).
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `choice` does not exist, [`Error::Composite`] if it is not a
    /// `ChoiceButton`.
    pub fn show_list(cache: &mut WidgetCache, choice: WidgetId) -> Result<()> {
        Self::checked(cache, choice)?;

        if let Some(button) = cache.get_as_mut::<ChoiceButton>(choice) {
            button.requests.push(Request::Open);
        }

        cache.arrange_parts(choice)?;
        Ok(())
    }

    /// Returns the `ChoiceButton` with an ID.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding it.
    /// * `choice` - The ID.
    ///
    /// # Returns
    ///
    /// The button.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `choice` does not exist, [`Error::Composite`] if it is not a
    /// `ChoiceButton`.
    fn checked(cache: &WidgetCache, choice: WidgetId) -> Result<&ChoiceButton> {
        if cache.get(choice).is_none() {
            return Err(Error::UnknownWidget { id: choice });
        }

        cache
            .get_as::<ChoiceButton>(choice)
            .ok_or_else(|| Error::composite(choice, "is not a ChoiceButton"))
    }

    /// Returns how many options the button has: the rows once it is built, the pending texts
    /// before.
    ///
    /// # Returns
    ///
    /// The number of options.
    fn option_count(&self) -> usize {
        self.texts.len()
    }

    /// Records a request for the next sync and asks for one.
    ///
    /// # Arguments
    ///
    /// * `request` - What happened.
    fn push(&mut self, request: Request) {
        self.requests.push(request);
        self.request_arrange_parts();
    }

    /// Selects an option by index and repaints; the row follows at the next sync if the rows
    /// do not exist yet.
    ///
    /// # Arguments
    ///
    /// * `index` - The option's index, or `None`.
    fn select_index(&mut self, index: Option<usize>) {
        self.selected = index;
        self.selected_id = index.and_then(|i| self.items.get(i).copied());
        self.set_invalidated(true);
    }

    /// Emits `SelectionChanged` if the selected row differs from the one last reported.
    ///
    /// # Arguments
    ///
    /// * `ctx` - Emits the event.
    fn report(&mut self, ctx: &mut EventCtx) {
        if self.selected_id != self.reported {
            self.reported = self.selected_id;
            ctx.emit(Event::SelectionChanged { id: self.get_id() });
        }
    }

    /// Reads the rows and their texts, and keeps the selection on the same row: when rows are
    /// inserted or removed the index follows the row, and when the selected row is gone the
    /// option now in its place (or the last one) is selected.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the rows.
    /// * `list` - The list's ID.
    fn refresh_items(&mut self, cache: &WidgetCache, list: WidgetId) {
        let items = cache
            .get_as::<Menu>(list)
            .map(Menu::items)
            .unwrap_or_default();
        let texts: Vec<String> = items
            .iter()
            .map(|&id| {
                cache
                    .get_as::<MenuItem>(id)
                    .map(|row| plain(&row.get_text()))
                    .unwrap_or_default()
            })
            .collect();

        let kept = self
            .selected_id
            .and_then(|id| items.iter().position(|&i| i == id));
        let selected = match kept {
            Some(index) => Some(index),
            None if items.is_empty() => None,
            None => self.selected.map(|i| i.min(items.len() - 1)),
        };

        if texts != self.texts || items != self.items || selected != self.selected {
            self.set_invalidated(true);
        }

        self.items = items;
        self.texts = texts;
        self.selected = selected;
        self.selected_id = selected.and_then(|i| self.items.get(i).copied());
    }

    /// Applies one request.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the list.
    /// * `list` - The list's ID.
    /// * `request` - What happened.
    fn apply(&mut self, cache: &mut WidgetCache, list: WidgetId, request: Request) {
        let open = cache.is_popup_open(list);

        match request {
            Request::Toggle if open => {
                cache.close_popup(list);
            }
            Request::Toggle | Request::Open => {
                if !open && self.mode == ChoiceMode::Popup {
                    self.open_list(cache, list);
                }
            }
            Request::Release(local) if open => {
                let origin = cache.get(list).map(|w| w.get_origin()).unwrap_or_default();

                if let Some(menu) = cache.get_as_mut::<Menu>(list) {
                    menu.release_at(point(local.x - origin.x, local.y - origin.y));
                }
            }
            Request::Release(_) => {}
        }
    }

    /// Opens the list over the button, with the selected option highlighted and centered on the
    /// button, kept inside the window.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the list.
    /// * `list` - The list's ID.
    fn open_list(&mut self, cache: &mut WidgetCache, list: WidgetId) {
        let bounds = self.get_size();
        let highlight = self.selected_id;

        if let Some(menu) = cache.get_as_mut::<Menu>(list) {
            menu.reset();
            menu.set_min_width(bounds.w.saturating_sub(2));

            match highlight {
                Some(item) => menu.highlight(item),
                None => menu.activate_first(),
            }
        }

        // The list exists and is closed, so opening cannot fail.
        let _ = cache.open_popup(list, self.get_id());
        // Sized to its rows now, so it can be placed.
        let _ = cache.arrange_parts(list);

        let Some(menu) = cache.get_as::<Menu>(list) else {
            return;
        };
        let menu_size = menu.get_size();
        let row_top = highlight.map_or(0, |item| menu.row_top(item));
        let row_height = highlight
            .and_then(|item| cache.get(item))
            .map_or(0, |row| row.get_size().h as i32);

        // The selected row's middle on the button's middle; right to left, the right edges
        // line up.
        let mut x = if self.is_rtl() {
            bounds.w as i32 - menu_size.w as i32
        } else {
            0
        };
        let mut y = (bounds.h as i32 - row_height) / 2 - row_top;

        // Inside the window, as far as it fits.
        let parent = self.get_parent();
        let parent_at = cache.absolute_origin(parent);
        let origin = self.get_origin();
        let here = point(parent_at.x + origin.x, parent_at.y + origin.y);
        let window = cache.get(ROOT_WIDGET_ID).map(|w| w.get_size());

        if let Some(window) = window {
            x = fit(here.x, x, menu_size.w, window.w);
            y = fit(here.y, y, menu_size.h, window.h);
        }

        if let Some(menu) = cache.get_as_mut::<Menu>(list) {
            menu.set_origin(point(x, y));
        }
    }

    /// Opens the list (popup mode) or selects the next option (cycle mode), as a key or the
    /// button's activation does.
    ///
    /// # Arguments
    ///
    /// * `ctx` - Emits `SelectionChanged` in cycle mode.
    /// * `back` - In cycle mode, select the previous option instead.
    fn activate(&mut self, ctx: &mut EventCtx, back: bool) {
        match self.mode {
            ChoiceMode::Popup => self.push(Request::Open),
            ChoiceMode::Cycle => self.step(if back { -1 } else { 1 }, ctx),
        }
    }

    /// Handles a key while the list is closed.
    ///
    /// # Arguments
    ///
    /// * `key` - The key pressed.
    /// * `modifiers` - The modifiers held.
    /// * `ctx` - Emits `SelectionChanged` in cycle mode.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys the button uses; otherwise
    /// [`Propagation::Continue`].
    fn handle_key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        let shift = modifiers.contains(Modifiers::SHIFT);

        match (self.mode, key) {
            (_, Key::Char(' ')) => self.activate(ctx, shift),
            (ChoiceMode::Popup, Key::Up | Key::Down) => self.activate(ctx, false),
            (ChoiceMode::Cycle, Key::Down) => self.step(1, ctx),
            (ChoiceMode::Cycle, Key::Up) => self.step(-1, ctx),
            (ChoiceMode::Cycle, Key::Right) => self.step(if self.is_rtl() { -1 } else { 1 }, ctx),
            (ChoiceMode::Cycle, Key::Left) => self.step(if self.is_rtl() { 1 } else { -1 }, ctx),
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }

    /// Selects the option some places after (or, when negative, before) the selected one,
    /// wrapping around, and emits `SelectionChanged`.
    ///
    /// # Arguments
    ///
    /// * `by` - How many places to move.
    /// * `ctx` - Emits `SelectionChanged`.
    fn step(&mut self, by: i32, ctx: &mut EventCtx) {
        let count = self.option_count();

        if count == 0 {
            return;
        }

        let next = match self.selected {
            Some(index) => (index as i64 + i64::from(by)).rem_euclid(count as i64) as usize,
            None if by < 0 => count - 1,
            None => 0,
        };

        self.select_index(Some(next));

        if self.synced {
            self.report(ctx);
        }
    }

    /// Sets or clears [`VisualState::PRESSED`], which draws the pressed look.
    ///
    /// # Arguments
    ///
    /// * `pressed` - `true` while the mouse button is down on the button.
    fn set_pressed(&mut self, pressed: bool) {
        let mut visual = self.state();

        visual.set(VisualState::PRESSED, pressed);
        self.set_state(visual);
    }
}

/// Returns a mode's name, as the `mode` property spells it.
///
/// # Arguments
///
/// * `mode` - The mode.
///
/// # Returns
///
/// `"popup"` or `"cycle"`.
fn mode_name(mode: ChoiceMode) -> &'static str {
    match mode {
        ChoiceMode::Popup => "popup",
        ChoiceMode::Cycle => "cycle",
    }
}

/// Returns an option's text without its mnemonic marker, as the button shows it.
///
/// # Arguments
///
/// * `text` - The option's text, maybe with a `_` marker.
///
/// # Returns
///
/// The text to draw.
fn plain(text: &str) -> String {
    paint::parse_mnemonic(text).0
}

/// Moves a list along one axis so it stays inside the window, as far as it fits: off the far
/// edge first, then off the near edge.
///
/// # Arguments
///
/// * `parent_at` - Where the button is, in window coordinates.
/// * `offset` - Where the list is wanted, relative to the button.
/// * `length` - The list's width or height.
/// * `window` - The window's width or height.
///
/// # Returns
///
/// The offset to use, relative to the button.
pub(crate) fn fit(parent_at: i32, offset: i32, length: u32, window: u32) -> i32 {
    let far = window as i32 - length as i32 - parent_at;
    let near = -parent_at;

    offset.min(far).max(near)
}

/// Draws the down arrow: the widest bar at the top, one pixel narrower on each side per row,
/// centered vertically on `middle`.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `x` - The arrow's left edge, left to right.
/// * `middle` - The button's vertical middle.
/// * `color` - The arrow's color.
/// * `place` - Turns each left-to-right rectangle into the one to fill.
fn paint_down_arrow(
    p: &mut dyn Painter,
    x: i32,
    middle: i32,
    color: Color,
    place: &dyn Fn(Rect) -> Rect,
) {
    let rows = ARROW_WIDTH / 2 + 1;
    let top = middle - rows / 2 - 1;

    for row in 0..rows {
        p.fill_rect(
            place(Rect::new(
                x + row,
                top + row,
                (ARROW_WIDTH - 2 * row) as u32,
                1,
            )),
            color,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_is_moved_inside_the_window() {
        // Fits: unchanged.
        assert_eq!(fit(100, -20, 80, 400), -20);
        // Off the top: moved down to the window's edge.
        assert_eq!(fit(10, -40, 80, 400), -10);
        // Off the bottom: moved up.
        assert_eq!(fit(380, 0, 80, 400), -60);
        // Taller than the window: the top stays visible.
        assert_eq!(fit(50, 0, 500, 400), -50);
    }

    #[test]
    fn the_shown_text_has_no_mnemonic_marker() {
        assert_eq!(plain("_Small"), "Small");
        assert_eq!(plain("Medium"), "Medium");
    }

    #[test]
    fn modes_have_property_names() {
        assert_eq!(mode_name(ChoiceMode::Popup), "popup");
        assert_eq!(mode_name(ChoiceMode::Cycle), "cycle");
        assert_eq!(ChoiceMode::default(), ChoiceMode::Popup);
    }
}
