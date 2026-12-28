// Accordion Widget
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

//! # Accordion
//!
//! A stack of titled sections where opening one closes the others: tool boxes and option panels
//! with many sections that have to fit in a narrow column.
//!
//! An [`Accordion`] shows a header for each section.  The open section fills the height the
//! headers leave, and scrolls its content when it does not fit.  Add a section's controls to the
//! ID that [`Accordion::content`] returns, with `Engine::add_child_widget`.
//!
//! - **Clicking a header**, or pressing Space or Return while it has the focus, opens its
//!   section and closes the open one.  Clicking the open section's header leaves it open.
//! - **Multiple mode** ([`Accordion::multiple`]): sections open and close independently, and
//!   the open ones share the height equally.
//! - **Up and Down** move the focus between headers.  An `_` before a letter of a title makes
//!   it a mnemonic.
//!
//! | Event (custom payload) | When | Callback |
//! |---|---|---|
//! | [`SectionChanged`] `{ id, index }` | the user opens a section | [`AccordionCallbacks::on_section_change`] |
//!
//! Opening and closing sections from code emits nothing.
//!
//! # Parts
//!
//! For each section, in order: `header:N` (its header) and `section:N` (the
//! [`Container`] that scrolls its content), counting from 0.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::accordion::{Accordion, AccordionCallbacks};
//! use pushrod_widgets::check_box::CheckBox;
//!
//! let mut engine: Engine<usize> = Engine::new(size(320, 240), 30);
//! let id = engine.add_widget(Accordion::new(["Shapes", "Text", "Colors"]).size(220, 180));
//! let colors = engine
//!     .widgets()
//!     .get_as::<Accordion>(id)
//!     .and_then(|accordion| accordion.content(2));
//!
//! if let Some(content) = colors {
//!     engine.add_child_widget(content, CheckBox::new("Web safe").at(8, 8));
//! }
//!
//! engine.on_section_change(id, |opened, _ui, _id, index| *opened = index);
//! ```

use std::fmt;

use pushrod::accessibility::{AccessActions, AccessInfo, Role, Toggled};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::controllers::{ClickController, ControllerEvent};
use pushrod::engine::{Engine, Ui};
use pushrod::error::Error;
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::layout::direction::mirror;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{Property, core_properties, expect_bool, expect_text, set_core_property};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::container::{Container, ContentSize};

/// The height of a section's header, its one-pixel border included.
const HEADER_HEIGHT: u32 = 24;

/// The header of an open section.
const OPEN_COLOR: Color = Color::RGB(200, 200, 200);

/// The background of an open section.
const BODY_COLOR: Color = Color::RGB(236, 236, 236);

/// The width and height of a header's triangle.
const TRIANGLE: i32 = 8;

/// Where the triangle starts, from the header's left and top edges.
const TRIANGLE_AT: (i32, i32) = (6, 8);

/// Where a header's title starts.
const TITLE_INSET: u32 = 20;

/// The events an accordion posts, for the widget registry.
pub(crate) const ACCORDION_EVENTS: &[EventInfo] = &[EventInfo::new(
    "SectionChanged",
    "The user opened a section.",
    EventKind::Custom,
    &[
        PayloadField::new("id", "WidgetId"),
        PayloadField::new("index", "usize"),
    ],
)
.default_event()
.with_callback("on_section_change")];

/// Payload of the custom event posted when the user opens a section.  Receive it with
/// [`AccordionCallbacks::on_section_change`], or with `Engine::on_custom::<SectionChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionChanged {
    /// The accordion.
    pub id: WidgetId,
    /// The section that opened, counting from 0.
    pub index: usize,
}

/// One section's header: a triangle and a title, clicked or keyed to open the section.
struct Header {
    core: WidgetCore,
    style: TextStyle,
    title: String,
    open: bool,
    pressed: bool,
}

impl Header {
    /// Creates the header of a closed section.
    fn new(title: String) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(200, HEADER_HEIGHT));

        // Set the mask first: adding a controller ORs in its own.
        core.set_event_mask(EventMask::KEYBOARD);
        core.add_controller(ClickController::new());

        let mut header = Self {
            core,
            style: TextStyle::new(Font::default(), Color::BLACK, TextJustify::Left),
            title,
            open: false,
            pressed: false,
        };

        header.set_behavior(Behavior::FOCUSABLE);
        header
    }

    /// Shows the section as open or closed.
    fn set_open(&mut self, open: bool) {
        if self.open != open {
            self.open = open;
            self.set_invalidated(true);
        }
    }

    /// Renames the section, repainting only on a change.
    fn set_title(&mut self, title: &str) {
        if self.title != title {
            title.clone_into(&mut self.title);
            self.set_invalidated(true);
        }
    }

    /// Sets the pressed look, repainting only on a change.
    fn set_pressed(&mut self, pressed: bool) {
        if self.pressed != pressed {
            self.pressed = pressed;
            self.set_invalidated(true);
        }
    }

    /// Tells the accordion the header was clicked or keyed.
    fn click(&self, ctx: &mut EventCtx) {
        ctx.emit(Event::Clicked {
            id: self.get_id(),
            button: MouseButton::Left,
            count: 1,
        });
    }
}

impl fmt::Debug for Header {
    /// Formats the header's state.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Header")
            .field("title", &self.title)
            .field("open", &self.open)
            .finish_non_exhaustive()
    }
}

impl Widget for Header {
    /// Returns the header's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the header's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Says the focus outline is drawn in white while the header is inverted.
    ///
    /// # Returns
    ///
    /// `true` while pressed.
    fn focus_on_dark(&self) -> bool {
        self.pressed
    }

    /// Returns the mnemonic marked with `_` in the title.
    ///
    /// # Returns
    ///
    /// The lowercased character, or `None`.
    fn mnemonic(&self) -> Option<char> {
        paint::mnemonic_of(&self.title)
    }

    /// Describes the header to assistive technology: a button that is expanded or not.
    ///
    /// # Returns
    ///
    /// The role, name, state, and actions.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Button)
            .with_name(&self.title)
            .with_toggled(Toggled::from(self.open))
            .with_actions(AccessActions::CLICK | AccessActions::FOCUS)
    }

    /// Draws the header: white, gray while open, or inverted while pressed, with a one-pixel
    /// border, a triangle pointing right (closed) or down (open), and the title.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the header.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();
        let width = self.get_size().w;
        let foreground = style.foreground.unwrap_or(self.style.font_color);
        let font = style.font.as_ref().unwrap_or(&self.style);
        let fill = style
            .background
            .unwrap_or(if self.open { OPEN_COLOR } else { Color::WHITE });
        let (fill, ink) = if self.pressed {
            (foreground, Color::WHITE)
        } else {
            (fill, foreground)
        };

        paint::fill(p, fill);

        let border = style.border_width.unwrap_or(1);

        if border > 0 {
            paint::border(
                p,
                self.get_size(),
                style.border_color.unwrap_or(Color::BLACK),
                border,
            );
        }

        // Right to left, the triangle and the title are mirrored.
        let place = |rect: Rect| {
            if self.is_rtl() {
                mirror(rect, width)
            } else {
                rect
            }
        };
        let (x, y) = TRIANGLE_AT;

        for line in 0..TRIANGLE {
            // Two pixels shorter every second line, so the triangle stays symmetrical.
            let inset = line / 2;
            let length = (TRIANGLE - 2 * inset) as u32;
            let bar = if self.open {
                Rect::new(x + inset, y + line, length, 1)
            } else {
                Rect::new(x + line, y + inset, 1, length)
            };

            p.fill_rect(place(bar), ink);
        }

        if width > TITLE_INSET + 1 {
            paint::text_with_mnemonic(
                p,
                place(Rect::new(
                    TITLE_INSET as i32,
                    0,
                    width - TITLE_INSET - 1,
                    self.get_size().h,
                )),
                font,
                ink,
                &self.title,
                Truncate::End,
            );
        }
    }

    /// Clicks for Space, Return, or the mnemonic, and feeds the click controller.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the header.
    /// * `ctx` - Queues the click.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys and pointer events handled.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::Activated { id } => {
                if *id == self.get_id() {
                    self.click(ctx);
                }

                return Propagation::Continue;
            }
            Event::KeyPressed {
                key: Key::Char(' ') | Key::Return | Key::KpEnter,
                modifiers,
                repeat,
                ..
            } if !modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) => {
                if !repeat {
                    self.click(ctx);
                }

                return Propagation::Stop;
            }
            _ => {}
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

    /// Follows the click controller: shows the pressed look, and reports a click.
    ///
    /// # Arguments
    ///
    /// * `event` - What the controller reported.
    /// * `ctx` - Queues the click.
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
                self.click(ctx);
            }
            ControllerEvent::ClickCancelled => self.set_pressed(false),
            _ => {}
        }

        Propagation::Continue
    }
}

/// A section of an accordion.
#[derive(Debug)]
struct Section {
    title: String,
    open: bool,
    /// The panel the application adds the section's controls to, once the accordion is built.
    content: Option<WidgetId>,
}

/// A stack of titled sections where opening one closes the others.
///
/// See the [module documentation](self) for its behavior.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::accordion::Accordion;
///
/// let mut tools = Accordion::new(["Shapes", "Text"]).at(10, 10).size(220, 180);
///
/// assert!(tools.is_open(0));
///
/// tools.set_open(1, true);
///
/// assert!(tools.is_open(1));
/// assert!(!tools.is_open(0));
/// ```
#[derive(Debug)]
pub struct Accordion {
    core: WidgetCore,
    parts: PartList,
    sections: Vec<Section>,
    multiple: bool,
    /// The header to give the keyboard focus at the next sync.
    focus_header: Option<usize>,
}

impl Accordion {
    /// Creates an accordion with one section for each title, the first one open.
    ///
    /// It is 200 by 200 pixels at the upper left-hand corner of its parent, and opens one
    /// section at a time.
    ///
    /// # Arguments
    ///
    /// * `titles` - The sections' titles, from the top.
    ///
    /// # Returns
    ///
    /// The new accordion.
    pub fn new<T: Into<String>>(titles: impl IntoIterator<Item = T>) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(200, 200));

        core.set_event_mask(EventMask::KEYBOARD);

        let sections = titles
            .into_iter()
            .enumerate()
            .map(|(index, title)| Section {
                title: title.into(),
                open: index == 0,
                content: None,
            })
            .collect();

        Self {
            core,
            parts: PartList::new(),
            sections,
            multiple: false,
            focus_header: None,
        }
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
    /// The accordion, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.  Each header takes 24 pixels of the height, and the open
    /// sections get the rest.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The accordion, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        Widget::set_size(&mut self, size(width, height));
        self
    }

    /// Sets whether several sections can be open at once.
    ///
    /// # Arguments
    ///
    /// * `multiple` - `true` to open and close sections independently; `false`, the default,
    ///   for one at a time.
    ///
    /// # Returns
    ///
    /// The accordion, for chaining.
    #[must_use]
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.set_multiple(multiple);
        self
    }

    /// Opens a section, as [`Accordion::set_open`] does, before the accordion is added.
    ///
    /// # Arguments
    ///
    /// * `index` - The section, counting from 0; ignored past the end.
    ///
    /// # Returns
    ///
    /// The accordion, for chaining.
    #[must_use]
    pub fn open(mut self, index: usize) -> Self {
        self.set_open(index, true);
        self
    }

    /// Opens or closes a section, without posting an event.  Unless the accordion allows
    /// [`multiple`](Accordion::multiple) open sections, opening one closes the others.
    ///
    /// # Arguments
    ///
    /// * `index` - The section, counting from 0; ignored past the end.
    /// * `open` - `true` to open it.
    pub fn set_open(&mut self, index: usize, open: bool) {
        if index >= self.sections.len() {
            return;
        }

        let alone = open && !self.multiple;

        for (i, section) in self.sections.iter_mut().enumerate() {
            if i == index {
                section.open = open;
            } else if alone {
                section.open = false;
            }
        }

        self.changed();
    }

    /// Returns whether a section is open.
    ///
    /// # Arguments
    ///
    /// * `index` - The section, counting from 0.
    ///
    /// # Returns
    ///
    /// `true` while open; `false` past the end.
    pub fn is_open(&self, index: usize) -> bool {
        self.sections.get(index).is_some_and(|section| section.open)
    }

    /// Returns where to add a section's controls, with `Engine::add_child_widget`.  Their
    /// positions are relative to the section's upper left-hand corner.
    ///
    /// # Arguments
    ///
    /// * `index` - The section, counting from 0.
    ///
    /// # Returns
    ///
    /// The ID of the section's content panel, or `None` past the end or before the accordion is
    /// added to a window.
    pub fn content(&self, index: usize) -> Option<WidgetId> {
        self.sections.get(index).and_then(|section| section.content)
    }

    /// Allows one or several open sections; going back to one keeps the first open one.
    fn set_multiple(&mut self, multiple: bool) {
        self.multiple = multiple;

        if !multiple {
            let mut found = false;

            for section in &mut self.sections {
                section.open &= !found;
                found |= section.open;
            }
        }

        self.changed();
    }

    /// Returns the first open section.
    fn first_open(&self) -> Option<usize> {
        self.sections.iter().position(|section| section.open)
    }

    /// Takes the titles, one per line.  Once the sections have their parts, they can be renamed
    /// but not added or removed.
    fn set_titles(&mut self, lines: &str) -> pushrod::error::Result<bool> {
        let titles: Vec<&str> = lines.lines().collect();

        if titles
            .iter()
            .copied()
            .eq(self.sections.iter().map(|section| section.title.as_str()))
        {
            return Ok(false);
        }

        if titles.len() != self.sections.len() {
            if !self.parts.is_empty() {
                return Err(Error::property(
                    "sections",
                    "the number of sections cannot change once the accordion is added",
                ));
            }

            self.sections.resize_with(titles.len(), || Section {
                title: String::new(),
                open: false,
                content: None,
            });
        }

        for (section, title) in self.sections.iter_mut().zip(titles) {
            title.clone_into(&mut section.title);
        }

        self.changed();
        Ok(true)
    }

    /// Shows only the section `open`, or none for -1, unless it is the first open one already.
    fn show_only(&mut self, open: i64) -> pushrod::error::Result<bool> {
        let index = usize::try_from(open)
            .ok()
            .filter(|&index| index < self.sections.len());

        if index.is_none() && open != -1 {
            return Err(Error::property("open", "must be a section, or -1 for none"));
        }

        if index == self.first_open() {
            return Ok(false);
        }

        for (i, section) in self.sections.iter_mut().enumerate() {
            section.open = Some(i) == index;
        }

        self.changed();
        Ok(true)
    }

    /// Schedules the parts to be brought up to date, and a repaint.
    fn changed(&mut self) {
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Returns the section whose header is the widget `id`.
    fn header_index(&self, id: WidgetId) -> Option<usize> {
        self.parts
            .name_of(id)?
            .strip_prefix("header:")?
            .parse()
            .ok()
    }

    /// Follows a click on a header, posting [`SectionChanged`] if it opened the section.
    fn user_click(&mut self, index: usize, ctx: &mut EventCtx) {
        let open = self.is_open(index);

        if !open {
            self.set_open(index, true);
            ctx.post(
                EventTarget::ApplicationOnly,
                SectionChanged {
                    id: self.get_id(),
                    index,
                },
            );
        } else if self.multiple {
            self.set_open(index, false);
        }
    }

    /// Stacks the sections: each header, followed by its body when open.  The open sections share
    /// the height the headers leave; the last one takes the odd pixels.
    ///
    /// # Returns
    ///
    /// For each section, its header's rectangle and, when open, its body's, border included.
    fn stack(&self) -> Vec<(Rect, Option<Rect>)> {
        let bounds = self.get_size();
        let headers = HEADER_HEIGHT.saturating_mul(self.sections.len() as u32);
        let free = bounds.h.saturating_sub(headers);
        let mut left = self.sections.iter().filter(|s| s.open).count() as u32;
        let share = free.checked_div(left).unwrap_or(0);
        let mut spare = free;
        let mut y = 0;

        self.sections
            .iter()
            .map(|section| {
                let header = Rect::new(0, y, bounds.w, HEADER_HEIGHT);

                y += HEADER_HEIGHT as i32;

                let body = section.open.then(|| {
                    left -= 1;

                    let height = if left == 0 { spare } else { share };
                    let body = Rect::new(0, y, bounds.w, height);

                    spare -= height;
                    y += height as i32;
                    body
                });

                (header, body)
            })
            .collect()
    }
}

/// Returns a body's rectangle inside its one-pixel border, or `None` if there is no room.
fn inside(body: Rect) -> Option<Rect> {
    (body.w > 2 && body.h > 2).then(|| Rect::new(body.x + 1, body.y + 1, body.w - 2, body.h - 2))
}

/// Returns whether a `Widget` is `ancestor` or is below it.
///
/// # Arguments
///
/// * `cache` - The window's widgets.
/// * `widget` - The `Widget` to look for.
/// * `ancestor` - The `Widget` it may be inside.
///
/// # Returns
///
/// `true` if `widget` is `ancestor` or one of its descendants.
pub(crate) fn is_inside(cache: &WidgetCache, widget: WidgetId, ancestor: WidgetId) -> bool {
    let mut at = widget;

    while at != ancestor {
        match cache.get(at).map(Widget::get_parent) {
            Some(parent) if parent != at => at = parent,
            _ => return false,
        }
    }

    true
}

impl Widget for Accordion {
    /// Returns the accordion's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the accordion's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the accordion and its headers.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `false` to stop sections from being opened or closed by the user.
    fn set_enabled(&mut self, enabled: bool) {
        let mut state = self.state();

        state.set(VisualState::DISABLED, !enabled);
        self.set_state(state);
        self.request_arrange_parts();
    }

    /// Lists the widget's properties: the core properties, then `sections`, `multiple`, and
    /// `open` (the first open section, or -1).
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        let titles: Vec<&str> = self.sections.iter().map(|s| s.title.as_str()).collect();
        let open = self
            .first_open()
            .and_then(|index| i64::try_from(index).ok())
            .unwrap_or(-1);

        list.push(Property::text("sections", titles.join("\n")));
        list.push(Property::bool("multiple", self.multiple));
        list.push(Property::int("open", open));
        list
    }

    /// Sets a property by name; `sections` (one title per line), `multiple`, `open`, or else a
    /// core property.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed.
    ///
    /// # Errors
    ///
    /// [`Error::Property`] for an unknown or read-only
    /// property, a value of the wrong kind, an `open` that is not a section or -1, or a new
    /// number of `sections` once the accordion is added.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> pushrod::error::Result<bool> {
        match name {
            "sections" => self.set_titles(expect_text(name, value)?),
            "open" => {
                let PropertyValue::Int(open) = *value else {
                    return Err(Error::property("open", "must be a whole number"));
                };

                self.show_only(open)
            }
            "multiple" => {
                let multiple = expect_bool(name, value)?;
                let changed = self.multiple != multiple;

                self.set_multiple(multiple);
                Ok(changed)
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Draws the open sections' backgrounds and borders.  The parts draw the rest.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the accordion.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, self.get_color());

        for body in self.stack().into_iter().filter_map(|(_, body)| body) {
            if body.h > 0 {
                p.fill_rect(body, self.style().background.unwrap_or(BODY_COLOR));
                paint::border_rect(p, body, Color::BLACK, 1);
            }
        }
    }

    /// Describes the accordion to assistive technology: a group.
    ///
    /// # Returns
    ///
    /// The role.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group)
    }

    /// Moves the focus between headers for Up and Down.
    ///
    /// # Arguments
    ///
    /// * `event` - The event, bubbling up from a part.
    /// * `_ctx` - Not used.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for Up and Down on a header.
    fn handle_event(&mut self, event: &Event, _ctx: &mut EventCtx) -> Propagation {
        let Event::KeyPressed {
            id,
            key: key @ (Key::Up | Key::Down),
            modifiers,
            ..
        } = event
        else {
            return Propagation::Continue;
        };
        let Some(index) = self.header_index(*id) else {
            return Propagation::Continue;
        };

        if modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) {
            return Propagation::Continue;
        }

        let next = if *key == Key::Up {
            index.saturating_sub(1)
        } else {
            (index + 1).min(self.sections.len() - 1)
        };

        self.focus_header = Some(next);
        self.request_arrange_parts();

        Propagation::Stop
    }

    /// Returns the accordion as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the accordion as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for Accordion {
    /// Creates each section's header and scrolling container, in Tab order.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        for (index, section) in self.sections.iter().enumerate() {
            parts.add(
                format!("header:{index}"),
                Header::new(section.title.clone()),
            );

            let mut container = Container::new(point(0, 0), size(0, 0), size(0, 0))
                .content_mode(ContentSize::FollowWidth { fit_height: true });

            container.set_color(BODY_COLOR);
            container.set_hidden(true);
            parts.add(format!("section:{index}"), container);
        }
    }

    /// Returns the accordion's parts.
    ///
    /// # Returns
    ///
    /// The `PartList`.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the accordion's parts for modification.
    ///
    /// # Returns
    ///
    /// The `PartList`.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Shows the open sections, hides the closed ones, and moves the keyboard focus: to the
    /// header asked for, or out of a section that closed onto its header.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `_ctx` - Not used.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        let headers = self.parts.list("header");
        let containers = self.parts.list("section");
        let stack = self.stack();
        let enabled = self.is_enabled();

        for (((section, &header), &container), (_, body)) in self
            .sections
            .iter_mut()
            .zip(&headers)
            .zip(&containers)
            .zip(stack)
        {
            if let Some(header) = cache.get_as_mut::<Header>(header) {
                header.set_title(&section.title);
                header.set_open(section.open);

                if header.is_enabled() != enabled {
                    header.set_enabled(enabled);
                }
            }

            let shown = body.and_then(inside).is_some();

            if let Some(container) = cache.get_as::<Container>(container) {
                section.content = Some(container.content());
            }

            if !shown
                && cache
                    .focused()
                    .is_some_and(|focused| is_inside(cache, focused, container))
            {
                cache.set_focus(header);
            }

            if let Some(widget) = cache.get_mut(container)
                && widget.is_hidden() == shown
            {
                widget.set_hidden(!shown);
            }
        }

        if let Some(&header) = self.focus_header.take().and_then(|i| headers.get(i)) {
            cache.set_focus(header);
        }
    }

    /// Places each header, and the open sections' containers inside their borders.
    ///
    /// # Returns
    ///
    /// The parts and their rectangles.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let headers = self.parts.list("header");
        let containers = self.parts.list("section");

        self.stack()
            .into_iter()
            .zip(headers.into_iter().zip(containers))
            .flat_map(|((top, body), (header, container))| {
                let inner = body.and_then(inside);

                [Some((header, top)), inner.map(|rect| (container, rect))]
            })
            .flatten()
            .collect()
    }

    /// Follows clicks on the headers.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `ctx` - Posts [`SectionChanged`].
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        if let Event::Clicked { .. } = event
            && let Some(index) = self.header_index(part)
        {
            self.user_click(index, ctx);
        }
    }
}

/// Registers accordion callbacks on the [`Engine`].
///
/// # Type Parameters
///
/// * `S` - The application state passed to callbacks.
pub trait AccordionCallbacks<S> {
    /// Registers a callback that runs each time the user opens a section.
    ///
    /// # Arguments
    ///
    /// * `id` - The accordion.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the accordion's ID,
    ///   and the section that opened.
    fn on_section_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static;
}

impl<S: 'static> AccordionCallbacks<S> for Engine<S> {
    /// See [`AccordionCallbacks::on_section_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The accordion.
    /// * `callback` - Called for each section the user opens.
    fn on_section_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static,
    {
        self.on_custom::<SectionChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.index);
            }
        });
    }
}
