// Status Bar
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

//! # Status Bar
//!
//! A strip at the bottom of a window for what the application wants to say without interrupting:
//! a message area on the left (`Saved report.txt`) and permanent fields on the right
//! (`Ln 12, Col 4`).
//!
//! A `StatusBar` is a [`Composite`], and every piece of text is a [`Text`] part, so each can be
//! retrieved by ID and restyled (font, color, text):
//!
//! ```text
//!   StatusBar
//!    ├── "message"  Text   the message area; takes the width the fields leave
//!    ├── "field:0"  Text   a permanent field
//!    └── "field:1"  Text   another permanent field
//! ```
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Empty
//!     Empty --> Message: show_message(text, timeout)
//!     Message --> Empty: the timeout passes
//!     Message --> Message: show_message again (the timeout starts over)
//!     Message --> Hint: the pointer enters a widget with a hint
//!     Empty --> Hint: the pointer enters a widget with a hint
//!     Hint --> Message: the pointer leaves, and a message is waiting
//!     Hint --> Empty: the pointer leaves
//! ```
//!
//! # Messages
//!
//! [`StatusBar::show_message`] puts text in the message area.  With a timeout, the message clears
//! itself when the time has passed; with `None`, it stays until the next message.  The timeout is
//! counted by the core's animation ticks (`Event::Tick`), so the bar needs no timer from the
//! application.  [`StatusBar::clear_message`] clears it at once.
//!
//! # Hints
//!
//! A hint is the text shown in the message area while the pointer is over some widget, such as a
//! menu item or a tool button.  Give a widget its hint with [`StatusBar::set_hint`], or use the
//! action's `status_text` with [`StatusBar::set_action_hint`].  Then pass every event to
//! [`StatusBar::follow_hover`] from `Engine::on_event`; it shows the hint on `PointerEntered`
//! and brings the message back (or clears the area) on `PointerExited`.
//!
//! # Fields
//!
//! Fields are permanent: [`StatusBar::field`] adds one while building, [`StatusBar::add_field`]
//! and [`StatusBar::remove_field`] change them later, and [`StatusBar::fields`] lists them.  A
//! field's text is changed like any part's, through its `Text` (see
//! [`StatusBar::set_field_text`]).
//!
//! # Events
//!
//! The status bar displays; it emits no events of its own.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_widgets::status_bar::StatusBar;
//! use std::time::Duration;
//!
//! let mut engine: Engine<()> = Engine::new(size(400, 300), 60);
//! let bar = engine.add_widget(
//!     StatusBar::new()
//!         .at(0, 276)
//!         .size(400, 24)
//!         .field("Ln 12, Col 4", 110),
//! );
//!
//! StatusBar::show_message(
//!     engine.widgets(),
//!     bar,
//!     "Saved report.txt",
//!     Some(Duration::from_secs(3)),
//! )
//! .unwrap();
//!
//! let status = engine.widgets().get_as::<StatusBar>(bar).unwrap();
//!
//! assert_eq!(status.displayed(), "Saved report.txt");
//! assert_eq!(status.fields().len(), 1);
//! ```

use crate::theme::theme;
use pushrod::accessibility::{AccessInfo, Role};
use pushrod::action::Action;
use pushrod::cache::WidgetCache;
use pushrod::composite::{Composite, PartList, PartsBuilder, TypedParts};
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{Rect, point, size};
use pushrod::paint::{self, Painter};
use pushrod::widget::{Widget, WidgetCore, WidgetId};
use std::collections::HashMap;
use std::time::Duration;

use crate::strings;
use crate::text::Text;

/// The default height of a status bar, in pixels.
pub const STATUS_BAR_HEIGHT: u32 = 24;

/// The default width of a permanent field, in pixels.
pub const FIELD_WIDTH: u32 = 110;

/// The name of the message part.
pub const MESSAGE_PART: &str = "message";

/// The name of the list of field parts: `"field:0"`, `"field:1"`, and so on.
pub const FIELD_LIST: &str = "field";

/// The width of the border drawn around the bar, and of each divider, in pixels.
const BORDER: u32 = 1;

/// The space between the border and the message text, in pixels.
const MESSAGE_PADDING: i32 = 7;

/// The space between a divider and the text of the field it starts, in pixels.
const FIELD_PADDING: i32 = 11;

/// A [`StatusBar`]'s parts by role.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct StatusBarParts {
    /// The message area: a [`Text`].  It is the status bar's own ID before the bar is added to a
    /// `WidgetCache`.
    pub message: WidgetId,
    /// The permanent fields, left to right: [`Text`]s.
    pub fields: Vec<WidgetId>,
}

/// A strip of text at the bottom of a window: a message area and permanent fields.
#[derive(Debug)]
pub struct StatusBar {
    core: WidgetCore,
    parts: PartList,
    /// The fields given to the builder, until the bar is added to a cache.
    pending: Vec<(String, u32)>,
    /// The width of each field, in the same order as the field parts.
    widths: Vec<u32>,
    /// The message, shown unless a hint is.
    message: String,
    /// Time left before the message clears; `None` if it stays.
    remaining: Option<Duration>,
    /// Whether a tick has been seen since the message was shown.  The first tick's elapsed time
    /// is measured from the previous tick anywhere in the engine, so it only starts the clock.
    primed: bool,
    /// The hint shown while the pointer is over `hovered`.
    hints: HashMap<WidgetId, String>,
    /// The widget whose hint is shown, if any.
    hovered: Option<WidgetId>,
    /// Whether the message part needs its text refreshed.
    stale: bool,
}

impl Default for StatusBar {
    /// Creates an empty status bar; the same as [`StatusBar::new`].
    ///
    /// # Returns
    ///
    /// The new status bar.
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for StatusBar {
    /// Returns the status bar's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the status bar's shared state, mutably.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the status bar to assistive technology.
    ///
    /// # Returns
    ///
    /// A group named "Status bar".
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group).with_name(&strings::text(strings::STATUS_BAR))
    }

    /// Draws the background, the border, and a divider before each field; the text parts draw
    /// themselves.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter for the status bar's texture.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();
        let line = style.border_color.unwrap_or(theme().border);
        let bottom = self.get_size().h.saturating_sub(BORDER + 1) as i32;

        paint::fill(p, style.background.unwrap_or(self.get_color()));
        paint::border(
            p,
            self.get_size(),
            line,
            style.border_width.unwrap_or(BORDER as u8),
        );

        for left in self.field_lefts() {
            p.line(point(left, BORDER as i32), point(left, bottom), line);
        }
    }

    /// Counts a message's timeout down on each animation tick.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Requests the next tick while a message is waiting to clear.
    ///
    /// # Returns
    ///
    /// Always [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if let Event::Tick { elapsed } = event
            && let Some(remaining) = self.remaining
        {
            if !self.primed {
                self.primed = true;
            } else if *elapsed >= remaining {
                self.message.clear();
                self.remaining = None;
                self.stale = true;
                self.request_arrange_parts();
                return Propagation::Continue;
            } else {
                self.remaining = Some(remaining - *elapsed);
            }

            ctx.request_animation();
        }

        Propagation::Continue
    }

    /// Returns the status bar as a [`Composite`].
    ///
    /// # Returns
    ///
    /// The status bar.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the status bar as a mutable [`Composite`].
    ///
    /// # Returns
    ///
    /// The status bar.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for StatusBar {
    /// Creates the message part and the fields given to the builder.
    ///
    /// # Arguments
    ///
    /// * `parts` - Receives the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        parts.add(MESSAGE_PART, text_part(&self.message));

        for (text, width) in std::mem::take(&mut self.pending) {
            parts.add(
                format!("{FIELD_LIST}:{}", self.widths.len()),
                text_part(&text),
            );
            self.widths.push(width);
        }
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

    /// Shows the message or hint in the message part when it has changed.
    ///
    /// # Arguments
    ///
    /// * `cache` - Reaches the parts.
    /// * `_ctx` - Unused.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        if !self.stale {
            return;
        }

        self.stale = false;

        if let Some(id) = self.parts.get(MESSAGE_PART)
            && let Some(text) = cache.get_as_mut::<Text>(id)
            && text.get_text() != self.displayed()
        {
            text.set_text(self.displayed().to_string());
        }
    }

    /// Places the message in the space the fields leave, and each field after its divider.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle, relative to the status bar.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let inner = self.get_size().h.saturating_sub(2 * BORDER);
        let lefts = self.field_lefts();
        let mut placed = Vec::new();

        if let Some(id) = self.parts.get(MESSAGE_PART) {
            let right = lefts
                .first()
                .copied()
                .unwrap_or(self.get_size().w as i32 - BORDER as i32);

            placed.push((
                id,
                Rect::new(
                    MESSAGE_PADDING + BORDER as i32,
                    BORDER as i32,
                    (right - MESSAGE_PADDING - 2 * BORDER as i32).max(0) as u32,
                    inner,
                ),
            ));
        }

        for ((id, left), width) in self
            .parts
            .list(FIELD_LIST)
            .into_iter()
            .zip(&lefts)
            .zip(&self.widths)
        {
            placed.push((
                id,
                Rect::new(
                    left + BORDER as i32 + FIELD_PADDING,
                    BORDER as i32,
                    width.saturating_sub(BORDER + FIELD_PADDING as u32 + BORDER),
                    inner,
                ),
            ));
        }

        placed
    }
}

impl TypedParts for StatusBar {
    type Parts = StatusBarParts;

    /// Returns the status bar's parts by role.
    ///
    /// # Returns
    ///
    /// The message area and the fields; the message is the bar's own ID before the bar is added
    /// to a `WidgetCache`.
    fn typed_parts(&self) -> StatusBarParts {
        StatusBarParts {
            message: self.parts.get(MESSAGE_PART).unwrap_or(self.get_id()),
            fields: self.parts.list(FIELD_LIST),
        }
    }
}

impl StatusBar {
    /// Creates an empty status bar, 460 pixels wide and 24 high, at the window's upper left-hand
    /// corner.  Move it to the bottom with [`StatusBar::at`].
    ///
    /// # Returns
    ///
    /// The new status bar.
    pub fn new() -> Self {
        let mut bar = Self {
            core: WidgetCore::new(point(0, 0), size(460, STATUS_BAR_HEIGHT)),
            parts: PartList::new(),
            pending: Vec::new(),
            widths: Vec::new(),
            message: String::new(),
            remaining: None,
            primed: false,
            hints: HashMap::new(),
            hovered: None,
            stale: false,
        };

        bar.core.set_event_mask(EventMask::TIMER);
        bar.set_color(theme().background);
        bar
    }

    /// Sets where the status bar is, relative to its parent.
    ///
    /// # Arguments
    ///
    /// * `x` - The horizontal position.
    /// * `y` - The vertical position.
    ///
    /// # Returns
    ///
    /// The status bar, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the status bar's size.
    ///
    /// # Arguments
    ///
    /// * `width` - The width in pixels.
    /// * `height` - The height in pixels.
    ///
    /// # Returns
    ///
    /// The status bar, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Starts the bar with a message that stays until it is replaced.
    ///
    /// # Arguments
    ///
    /// * `text` - The message.
    ///
    /// # Returns
    ///
    /// The status bar, for chaining.
    #[must_use]
    pub fn message(mut self, text: &str) -> Self {
        self.message = text.to_string();
        self
    }

    /// Adds a permanent field to the right of the fields added before it, while building.
    ///
    /// # Arguments
    ///
    /// * `text` - The field's text.
    /// * `width` - The field's width in pixels, its divider included.
    ///
    /// # Returns
    ///
    /// The status bar, for chaining.
    #[must_use]
    pub fn field(mut self, text: &str, width: u32) -> Self {
        self.pending.push((text.to_string(), width));
        self
    }

    /// Returns the permanent fields, left to right.
    ///
    /// # Returns
    ///
    /// The IDs of the field [`Text`] parts; empty until the bar is added to a `WidgetCache`.
    pub fn fields(&self) -> Vec<WidgetId> {
        self.parts.list(FIELD_LIST)
    }

    /// Returns the text the message area shows: the hint if the pointer is over a widget that
    /// has one, otherwise the message.
    ///
    /// # Returns
    ///
    /// The text, empty if there is none.
    pub fn displayed(&self) -> &str {
        self.hovered
            .and_then(|id| self.hints.get(&id))
            .map_or(self.message.as_str(), String::as_str)
    }

    /// Returns the message, whether or not a hint is hiding it.
    ///
    /// # Returns
    ///
    /// The message, empty if there is none.
    pub fn current_message(&self) -> &str {
        &self.message
    }

    /// Returns the time left before the message clears.
    ///
    /// # Returns
    ///
    /// The time left; `None` if the message stays (or there is none).
    pub fn time_left(&self) -> Option<Duration> {
        self.remaining
    }

    /// Shows a message in the message area.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache the status bar is in.
    /// * `bar` - The status bar.
    /// * `text` - The message; it replaces the one shown, if any.
    /// * `timeout` - How long it stays; `None` keeps it until the next message.  A zero timeout
    ///   clears it on the next tick.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the status bar is updated.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist; [`Error::Composite`] if it is not a
    /// `StatusBar`.
    pub fn show_message(
        cache: &mut WidgetCache,
        bar: WidgetId,
        text: &str,
        timeout: Option<Duration>,
    ) -> Result<()> {
        Self::checked(cache, bar)?;

        if let Some(owner) = cache.get_as_mut::<StatusBar>(bar) {
            owner.message = text.to_string();
            owner.remaining = timeout;
            owner.primed = false;
            owner.stale = true;
        }

        if timeout.is_some() {
            cache.request_animation(bar);
        }

        cache.arrange_parts(bar)?;
        Ok(())
    }

    /// Clears the message at once, and cancels its timeout.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache the status bar is in.
    /// * `bar` - The status bar.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the status bar is updated.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist; [`Error::Composite`] if it is not a
    /// `StatusBar`.
    pub fn clear_message(cache: &mut WidgetCache, bar: WidgetId) -> Result<()> {
        Self::show_message(cache, bar, "", None)
    }

    /// Gives a widget a hint: the text shown in the message area while the pointer is over it.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache the status bar is in.
    /// * `bar` - The status bar.
    /// * `widget` - The widget, such as a menu item or a tool button.
    /// * `hint` - The text; an empty one removes the hint.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the status bar is updated.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist; [`Error::Composite`] if it is not a
    /// `StatusBar`.
    pub fn set_hint(
        cache: &mut WidgetCache,
        bar: WidgetId,
        widget: WidgetId,
        hint: &str,
    ) -> Result<()> {
        Self::checked(cache, bar)?;

        if let Some(owner) = cache.get_as_mut::<StatusBar>(bar) {
            if hint.is_empty() {
                owner.hints.remove(&widget);
            } else {
                owner.hints.insert(widget, hint.to_string());
            }

            owner.stale = owner.hovered == Some(widget);
        }

        cache.arrange_parts(bar)?;
        Ok(())
    }

    /// Gives a widget the action's status text as its hint.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache the status bar is in.
    /// * `bar` - The status bar.
    /// * `widget` - The widget, such as the menu item or tool button made from the action.
    /// * `action` - The action; its `status_text` is the hint.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the status bar is updated.
    ///
    /// # Errors
    ///
    /// The same as [`StatusBar::set_hint`].
    pub fn set_action_hint(
        cache: &mut WidgetCache,
        bar: WidgetId,
        widget: WidgetId,
        action: &Action,
    ) -> Result<()> {
        Self::set_hint(cache, bar, widget, &action.status_text)
    }

    /// Shows a widget's hint when the pointer enters it, and takes it away when the pointer
    /// leaves.  Call it with every event from `Engine::on_event`.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache the status bar is in.
    /// * `bar` - The status bar.
    /// * `event` - The event; only `PointerEntered` and `PointerExited` matter.
    ///
    /// # Returns
    ///
    /// `true` if the text in the message area changed.
    pub fn follow_hover(cache: &mut WidgetCache, bar: WidgetId, event: &Event) -> bool {
        let Some(owner) = cache.get_as_mut::<StatusBar>(bar) else {
            return false;
        };
        let before = owner.displayed().to_string();

        match event {
            Event::PointerEntered { id } if owner.hints.contains_key(id) => {
                owner.hovered = Some(*id);
            }
            Event::PointerExited { id } if owner.hovered == Some(*id) => {
                owner.hovered = None;
            }
            _ => return false,
        }

        let changed = owner.displayed() != before;

        owner.stale = changed;

        if changed {
            // Arranging fails only when the widget is gone or has no parts; there is then nothing to place.
            let _ = cache.arrange_parts(bar);
        }

        changed
    }

    /// Adds a permanent field at the end of a status bar.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache the status bar is in.
    /// * `bar` - The status bar.
    /// * `text` - The field's text.
    /// * `width` - The field's width in pixels, its divider included.
    ///
    /// # Returns
    ///
    /// The ID of the new field.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist; [`Error::Composite`] if it is not a
    /// `StatusBar`.
    pub fn add_field(
        cache: &mut WidgetCache,
        bar: WidgetId,
        text: &str,
        width: u32,
    ) -> Result<WidgetId> {
        let count = Self::checked(cache, bar)?.widths.len();
        let id = cache.insert_list_part(bar, FIELD_LIST, count, Box::new(text_part(text)))?;

        if let Some(owner) = cache.get_as_mut::<StatusBar>(bar) {
            owner.widths.push(width);
            owner.set_invalidated(true);
        }

        cache.arrange_parts(bar)?;
        Ok(id)
    }

    /// Removes a permanent field from a status bar.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache the status bar is in.
    /// * `bar` - The status bar.
    /// * `index` - The position of the field, counting from the left.
    ///
    /// # Returns
    ///
    /// The ID of the field that was removed.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist; [`Error::Composite`] if it is not a
    /// `StatusBar` or has no field at `index`.
    pub fn remove_field(cache: &mut WidgetCache, bar: WidgetId, index: usize) -> Result<WidgetId> {
        if index >= Self::checked(cache, bar)?.widths.len() {
            return Err(Error::composite(bar, format!("has no field {index}")));
        }

        let id = cache.remove_list_part(bar, FIELD_LIST, index)?;

        if let Some(owner) = cache.get_as_mut::<StatusBar>(bar) {
            owner.widths.remove(index);
            owner.set_invalidated(true);
        }

        cache.arrange_parts(bar)?;
        Ok(id)
    }

    /// Changes a field's width, its divider included.  The message area and the fields to the
    /// left move to make room.  An application that wants its fields on the left gives the last
    /// field the width the others leave, and calls this again when the bar is resized.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache the status bar is in.
    /// * `bar` - The status bar.
    /// * `index` - The position of the field, counting from the left.
    /// * `width` - The new width in pixels.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the status bar is updated.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist; [`Error::Composite`] if it is not a
    /// `StatusBar` or has no field at `index`.
    pub fn set_field_width(
        cache: &mut WidgetCache,
        bar: WidgetId,
        index: usize,
        width: u32,
    ) -> Result<()> {
        if index >= Self::checked(cache, bar)?.widths.len() {
            return Err(Error::composite(bar, format!("has no field {index}")));
        }

        if let Some(owner) = cache.get_as_mut::<StatusBar>(bar)
            && owner.widths[index] != width
        {
            owner.widths[index] = width;
            owner.set_invalidated(true);
        }

        cache.arrange_parts(bar)?;
        Ok(())
    }

    /// Returns each field's width, its divider included, left to right.
    ///
    /// # Returns
    ///
    /// The widths, in pixels; empty until the bar is added to a `WidgetCache`.
    pub fn field_widths(&self) -> &[u32] {
        &self.widths
    }

    /// Changes a field's text.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache the status bar is in.
    /// * `bar` - The status bar.
    /// * `index` - The position of the field, counting from the left.
    /// * `text` - The new text.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the status bar is updated.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `bar` does not exist; [`Error::Composite`] if it is not a
    /// `StatusBar` or has no field at `index`.
    pub fn set_field_text(
        cache: &mut WidgetCache,
        bar: WidgetId,
        index: usize,
        text: &str,
    ) -> Result<()> {
        let id = *Self::checked(cache, bar)?
            .fields()
            .get(index)
            .ok_or_else(|| Error::composite(bar, format!("has no field {index}")))?;

        if let Some(field) = cache.get_as_mut::<Text>(id) {
            field.set_text(text.to_string());
        }

        Ok(())
    }

    /// Looks up a status bar in the cache.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache.
    /// * `bar` - The ID of the status bar.
    ///
    /// # Returns
    ///
    /// The status bar.
    fn checked(cache: &WidgetCache, bar: WidgetId) -> Result<&StatusBar> {
        if cache.get(bar).is_none() {
            return Err(Error::UnknownWidget { id: bar });
        }

        cache
            .get_as::<StatusBar>(bar)
            .ok_or_else(|| Error::composite(bar, "is not a StatusBar"))
    }

    /// Returns where each field's divider is, counting the fields from the right-hand edge.
    ///
    /// # Returns
    ///
    /// The x position of each field's divider, in the same order as the fields.
    fn field_lefts(&self) -> Vec<i32> {
        let mut right = self.get_size().w as i32 - BORDER as i32;
        let mut lefts: Vec<i32> = self
            .widths
            .iter()
            .rev()
            .map(|width| {
                right -= *width as i32;
                right
            })
            .collect();

        lefts.reverse();
        lefts
    }
}

/// Makes a text part: black on white, left-justified.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// The new `Text`.
fn text_part(text: &str) -> Text {
    let mut part = Text::new(text);

    part.set_color(theme().background);
    part
}
