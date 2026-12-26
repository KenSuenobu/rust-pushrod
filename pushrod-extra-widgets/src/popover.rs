// Popover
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

//! # Popover
//!
//! A floating panel anchored to a control: the panel a date, color, or font picker, a menu
//! button, or an inline editor opens next to the control that opened it.
//!
//! `Popover` is a [`Composite`] with one part, the `"content"` given to [`Popover::new`]: any
//! `Widget`, usually a standard `Panel` the application adds its controls to.  It is drawn in
//! the window's overlay layer, above every other `Widget`, as a white panel with a one-pixel
//! border and a notch pointing at its anchor.  No shadow.
//!
//! ```text
//!   Popover            (overlay: drawn above everything, clipped to the window)
//!    ├── notch strip   (drawn by the popover, on the anchor's side)
//!    └── "content"     any Widget tree
//! ```
//!
//! [`Popover::open`] places it **below** its anchor, or, to stay inside the window, **above**,
//! to the **right**, or to the **left**, in that order; when no side fits it goes below and is
//! moved inside the window.  The focus moves to the first focusable `Widget` in the content.
//!
//! It closes, and the focus returns to the anchor (or, if the anchor cannot take focus, leaves
//! the popover), when:
//!
//! | What happens | [`PopoverCloseReason`] |
//! |---|---|
//! | Escape is pressed | `Escape` |
//! | the mouse is pressed outside it and outside its anchor (modeless only) | `Outside` |
//! | the anchor, or one of its ancestors, is hidden | `AnchorHidden` |
//! | [`Popover::close`] or, from inside the content, [`request_close`] | `Programmatic` |
//!
//! A popover is modeless by default.  [`Popover::modal`] makes it block the rest of the window
//! until it closes: outside presses then do nothing, and Tab stays inside it.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Closed
//!     Closed --> Open: Popover::open (PopoverOpened)
//!     Open --> Closed: Escape, outside press, anchor hidden, close() (PopoverClosed)
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::popover::{Popover, PopoverCallbacks};
//! use pushrod_widgets::button::Button;
//! use pushrod_widgets::panel::Panel;
//!
//! let mut engine: Engine<u32> = Engine::new(size(320, 200), 30);
//! let due = engine.add_widget(Button::new("Due").at(20, 20).size(120, 24));
//! let popover = engine.add_widget(
//!     Popover::new(Box::new(Panel::new()))
//!         .anchor(due)
//!         .size(180, 100),
//! );
//!
//! engine.on_close(popover, |closes, _ui, _id, _reason| *closes += 1);
//!
//! Popover::open(engine.widgets(), popover).unwrap();
//! assert!(engine.widgets().is_popup_open(popover));
//! ```

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::Key;
use pushrod::paint::{self, Painter};
use pushrod::registry::{EventInfo, PayloadField};
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};

/// The name of the content part.
pub const CONTENT_PART: &str = "content";

/// How far the notch sticks out from the panel towards the anchor, in pixels.  The popover's
/// bounds include a strip this deep on the anchor's side.
pub const NOTCH: u32 = 8;

/// The panel's fill.
pub const BACKGROUND: Color = Color::WHITE;

/// The panel's one-pixel border and the notch's outline.
pub const BORDER: Color = Color::BLACK;

/// The size of a popover made by [`Popover::new`] before the application sizes it.
const DEFAULT_SIZE: Size = Size { w: 200, h: 120 };

/// The events a popover emits, for the registry.
pub const POPOVER_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "PopoverOpened",
        "The popover opened.",
        EventKind::Custom,
        &[PayloadField::new("id", "WidgetId")],
    )
    .with_callback("on_open"),
    EventInfo::new(
        "PopoverClosed",
        "The popover closed: Escape, an outside press, its anchor hidden, or close().",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("reason", "PopoverCloseReason"),
        ],
    )
    .default_event()
    .with_callback("on_close"),
];

/// The side of the anchor a popover opened on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Below the anchor; the notch points up.
    Below,
    /// Above the anchor; the notch points down.
    Above,
    /// To the right of the anchor; the notch points left.
    Right,
    /// To the left of the anchor; the notch points right.
    Left,
}

/// Why a popover closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopoverCloseReason {
    /// Escape was pressed while it was open.
    Escape,
    /// The mouse was pressed outside it and outside its anchor.
    Outside,
    /// Its anchor, or one of the anchor's ancestors, was hidden.
    AnchorHidden,
    /// [`Popover::close`] or [`request_close`] closed it.
    Programmatic,
}

/// Payload of the custom event posted when a popover opens.  Receive it with
/// [`PopoverCallbacks::on_open`], or with `Engine::on_custom::<PopoverOpened, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PopoverOpened {
    /// The popover.
    pub id: WidgetId,
}

/// Payload of the custom event posted when a popover closes.  Receive it with
/// [`PopoverCallbacks::on_close`], or with `Engine::on_custom::<PopoverClosed, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PopoverClosed {
    /// The popover.
    pub id: WidgetId,
    /// Why it closed.
    pub reason: PopoverCloseReason,
}

/// The private request [`request_close`] posts to a popover.
#[derive(Debug, Clone, Copy)]
struct CloseRequest;

/// Where a popover goes: computed by [`place`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    /// The popover's bounds, notch strip included, in window coordinates.
    pub bounds: Rect,
    /// The side of the anchor it is on.
    pub side: Side,
    /// Where the notch's tip is along the edge facing the anchor, relative to the popover: an
    /// x offset for [`Side::Below`] and [`Side::Above`], a y offset for the other two.
    pub notch: i32,
}

/// A floating panel anchored to a control.  See the [module documentation](self).
pub struct Popover {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The parts: only `"content"`.
    parts: PartList,
    /// The content, until the cache builds the parts.
    content: Option<Box<dyn Widget>>,
    /// The control the popover is attached to.
    anchor: Option<WidgetId>,
    /// `true` to block the rest of the window while open.
    modal: bool,
    /// `true` from [`Popover::open`] until it closes.
    open: bool,
    /// The side it opened on.
    side: Side,
    /// The notch's tip along the edge facing the anchor; see [`Placement::notch`].
    notch: i32,
    /// The color around the notch: the anchor's parent's, so the notch stands on it.
    backdrop: Color,
    /// `true` until the opening has been announced with [`PopoverOpened`].
    announce_open: bool,
    /// Why it is closing, when it was asked to close (Escape, `close`, `request_close`).
    pending_close: Option<PopoverCloseReason>,
}

impl std::fmt::Debug for Popover {
    /// Formats the popover's state; the content, a `dyn Widget`, is shown by its part ID.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Popover")
            .field("id", &self.get_id())
            .field("content", &self.content())
            .field("anchor", &self.anchor)
            .field("modal", &self.modal)
            .field("open", &self.open)
            .field("side", &self.side)
            .finish_non_exhaustive()
    }
}

impl Popover {
    /// Creates a closed popover holding `content`.  Give it an [`anchor`](Popover::anchor) and
    /// a size, add it to the window (usually as a child of the root), then
    /// [`open`](Popover::open) it.
    ///
    /// # Arguments
    ///
    /// * `content` - Any `Widget` tree; it fills the panel inside the border.  To add controls
    ///   later, pass a `Panel` and add children to [`Popover::content`].
    ///
    /// # Returns
    ///
    /// The popover, hidden, 200 by 120 pixels.
    pub fn new(content: Box<dyn Widget>) -> Self {
        let mut core = WidgetCore::new(point(0, 0), DEFAULT_SIZE);

        // Escape arrives as a key press; `request_close` as a custom event.
        core.set_event_mask(EventMask::KEYBOARD | EventMask::CUSTOM);

        let mut popover = Self {
            core,
            parts: PartList::new(),
            content: Some(content),
            anchor: None,
            modal: false,
            open: false,
            side: Side::Below,
            notch: (DEFAULT_SIZE.w / 2) as i32,
            backdrop: BACKGROUND,
            announce_open: false,
            pending_close: None,
        };

        popover.set_behavior(Behavior::OVERLAY);
        popover.set_hidden(true);
        popover
    }

    /// Sets the control the popover is attached to.
    ///
    /// # Arguments
    ///
    /// * `anchor` - The anchor's `Widget` ID.
    ///
    /// # Returns
    ///
    /// The popover, for chaining.
    #[must_use]
    pub fn anchor(mut self, anchor: WidgetId) -> Self {
        self.anchor = Some(anchor);
        self
    }

    /// Sets the popover's size, notch strip included.
    ///
    /// # Arguments
    ///
    /// * `width` - The width, in pixels.
    /// * `height` - The height, in pixels.
    ///
    /// # Returns
    ///
    /// The popover, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Makes the popover modal or modeless.
    ///
    /// # Arguments
    ///
    /// * `modal` - `true` to block the rest of the window until it closes; `false` (the
    ///   default) to let an outside press close it.
    ///
    /// # Returns
    ///
    /// The popover, for chaining.
    #[must_use]
    pub fn modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }

    /// Changes the control the popover is attached to.  Takes effect the next time it opens.
    ///
    /// # Arguments
    ///
    /// * `anchor` - The anchor's `Widget` ID.
    pub fn set_anchor(&mut self, anchor: WidgetId) {
        self.anchor = Some(anchor);
    }

    /// Returns the control the popover is attached to.
    ///
    /// # Returns
    ///
    /// The anchor's ID, or `None` if none was set.
    pub fn get_anchor(&self) -> Option<WidgetId> {
        self.anchor
    }

    /// Makes the popover modal or modeless.  Takes effect the next time it opens.
    ///
    /// # Arguments
    ///
    /// * `modal` - `true` to block the rest of the window while it is open.
    pub fn set_modal(&mut self, modal: bool) {
        self.modal = modal;
    }

    /// Returns whether the popover blocks the rest of the window while it is open.
    ///
    /// # Returns
    ///
    /// `true` if it is modal.
    pub fn is_modal(&self) -> bool {
        self.modal
    }

    /// Returns whether the popover is open.
    ///
    /// # Returns
    ///
    /// `true` from [`Popover::open`] until it closes.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Returns the side of the anchor the popover opened on most recently.
    ///
    /// # Returns
    ///
    /// The side; [`Side::Below`] before it first opens.
    pub fn side(&self) -> Side {
        self.side
    }

    /// Returns the content part.
    ///
    /// # Returns
    ///
    /// The content's `Widget` ID, or `None` before the popover is added to a window.
    pub fn content(&self) -> Option<WidgetId> {
        self.part(CONTENT_PART)
    }

    /// Opens a popover next to its anchor: places it (see [`place`]), shows it in the overlay
    /// layer, moves the focus to the first focusable `Widget` in its content, and posts
    /// [`PopoverOpened`].
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets: `engine.widgets()` or `ui.widgets()`.
    /// * `id` - The popover's ID.
    ///
    /// # Returns
    ///
    /// `Ok(())` once it is open.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `id` is not a popover or its anchor does not exist;
    /// [`Error::Tree`] if it has no anchor or is already open.
    pub fn open(cache: &mut WidgetCache, id: WidgetId) -> Result<()> {
        let popover = cache
            .get_as::<Popover>(id)
            .ok_or(Error::UnknownWidget { id })?;
        let anchor = popover
            .anchor
            .ok_or_else(|| Error::tree(id, "the popover has no anchor"))?;
        let modal = popover.modal;
        let own_size = popover.get_size();
        let parent = popover.get_parent();

        if popover.open {
            return Err(Error::tree(id, "the popover is already open"));
        }

        let anchor_widget = cache
            .get(anchor)
            .ok_or(Error::UnknownWidget { id: anchor })?;
        let anchor_rect = Rect::new(
            cache.absolute_origin(anchor).x,
            cache.absolute_origin(anchor).y,
            anchor_widget.get_size().w,
            anchor_widget.get_size().h,
        );
        let backdrop = cache
            .get(anchor_widget.get_parent())
            .map_or(BACKGROUND, |p| p.get_color());
        let window = cache
            .get(ROOT_WIDGET_ID)
            .map_or(own_size, |root| root.get_size());
        let placement = place(anchor_rect, own_size, window);
        let offset = if parent == ROOT_WIDGET_ID {
            Point::new(0, 0)
        } else {
            cache.absolute_origin(parent)
        };

        if let Some(popover) = cache.get_as_mut::<Popover>(id) {
            popover.set_origin(point(
                placement.bounds.x - offset.x,
                placement.bounds.y - offset.y,
            ));
            popover.side = placement.side;
            popover.notch = placement.notch;
            popover.backdrop = backdrop;
            popover.open = true;
            popover.announce_open = true;
            popover.pending_close = None;
            popover.set_invalidated(true);
        }

        let opened = if modal {
            cache.open_modal_popup(id, anchor)
        } else {
            cache.open_popup(id, anchor)
        };

        if let Err(error) = opened {
            if let Some(popover) = cache.get_as_mut::<Popover>(id) {
                popover.open = false;
                popover.announce_open = false;
            }

            return Err(error);
        }

        // Place the content for the side chosen, and announce the opening.
        let _ = cache.arrange_parts(id);

        if let Some(content) = cache.get_as::<Popover>(id).and_then(Popover::content) {
            focus_first(cache, content);
        }

        Ok(())
    }

    /// Closes a popover from the application: hides it, gives the focus back to its anchor,
    /// and posts [`PopoverClosed`] with [`PopoverCloseReason::Programmatic`].  Content
    /// `Widget`s, which have no access to the cache, use [`request_close`] instead.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets: `engine.widgets()` or `ui.widgets()`.
    /// * `id` - The popover's ID.
    ///
    /// # Returns
    ///
    /// `true` if the popover was open.
    pub fn close(cache: &mut WidgetCache, id: WidgetId) -> bool {
        let Some(popover) = cache.get_as_mut::<Popover>(id) else {
            return false;
        };

        if !popover.open {
            return false;
        }

        popover.pending_close = Some(PopoverCloseReason::Programmatic);
        cache.close_popup(id);
        // Arranging fails only when the widget is gone or has no parts; there is then nothing to place.
        let _ = cache.arrange_parts(id);

        true
    }

    /// Opens a popover that is a part of a compound widget, lined up with the compound widget's
    /// leading edge and with the notch at another of its parts.  Call it from the compound
    /// widget's [`Composite::sync_parts`].
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `id` - The popover, a part of `owner`.
    /// * `owner` - The compound widget, which is out of the cache while its parts are synced.
    /// * `anchor` - The part the notch points at: the popover's anchor.
    /// * `outset` - How far the popover reaches past the owner's leading edge, in pixels.
    pub(crate) fn open_from_part(
        cache: &mut WidgetCache,
        id: WidgetId,
        owner: &dyn Widget,
        anchor: WidgetId,
        outset: i32,
    ) {
        if Self::open(cache, id).is_err() {
            return;
        }

        // The owner is out of the cache while it syncs, so its place is worked out from itself.
        let parent = owner.get_parent();
        let around = cache.absolute_origin(parent);
        let (scrolled, backdrop) = cache.get(parent).map_or((point(0, 0), BACKGROUND), |p| {
            (p.child_offset(), p.get_color())
        });
        let origin = point(
            around.x + owner.get_origin().x - scrolled.x,
            around.y + owner.get_origin().y - scrolled.y,
        );
        let (Some(own), Some(part)) = (
            cache.get(id).map(|popover| popover.get_size()),
            cache.get(anchor).map(|part| {
                Rect::new(
                    origin.x + part.get_origin().x,
                    origin.y + part.get_origin().y,
                    part.get_size().w,
                    part.get_size().h,
                )
            }),
        ) else {
            return;
        };
        let window = cache
            .get(ROOT_WIDGET_ID)
            .map_or(own, |root| root.get_size());
        let mut placement = place(part, own, window);

        if matches!(placement.side, Side::Below | Side::Above) {
            let width = own.w as i32;
            let center = part.x + part.w as i32 / 2;
            let margin = NOTCH as i32 + 2;
            let lined_up = if owner.is_rtl() {
                origin.x + owner.get_size().w as i32 + outset - width
            } else {
                origin.x - outset
            };
            // The notch must reach the anchor, and the popover stays in the window.
            let x = lined_up
                .clamp(center + margin - width, center - margin)
                .min(window.w as i32 - width)
                .max(0);

            placement.bounds.x = x;
            placement.notch = (center - x).clamp(margin, width - margin);
        }

        // The popover's parent is the owner.
        Self::move_to(cache, id, placement, origin, backdrop);
    }

    /// Moves a popover that just opened, to line it up with more than its anchor.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `id` - The popover's ID.
    /// * `placement` - Where it goes, in window coordinates.
    /// * `parent` - The window position of the popover's parent.
    /// * `backdrop` - The color around the notch.
    fn move_to(
        cache: &mut WidgetCache,
        id: WidgetId,
        placement: Placement,
        parent: Point,
        backdrop: Color,
    ) {
        if let Some(popover) = cache.get_as_mut::<Popover>(id) {
            popover.set_origin(point(
                placement.bounds.x - parent.x,
                placement.bounds.y - parent.y,
            ));
            popover.side = placement.side;
            popover.notch = placement.notch;
            popover.backdrop = backdrop;
            popover.set_invalidated(true);
        }

        // Arranging fails only when the widget is gone; there is then nothing to place.
        let _ = cache.arrange_parts(id);
    }

    /// Records why the popover is closing and asks the cache to finish the closing in
    /// [`Composite::sync_parts`], which has access to the whole window.
    ///
    /// # Arguments
    ///
    /// * `reason` - Why it closes.
    fn ask_to_close(&mut self, reason: PopoverCloseReason) {
        if self.open && self.pending_close.is_none() {
            self.pending_close = Some(reason);
            self.request_arrange_parts();
        }
    }

    /// Returns the panel's rectangle: the bounds without the notch strip.
    ///
    /// # Returns
    ///
    /// The panel, relative to the popover.
    fn panel(&self) -> Rect {
        let Size { w, h } = self.get_size();
        let n = NOTCH.min(w).min(h);

        match self.side {
            Side::Below => Rect::new(0, n as i32, w, h - n),
            Side::Above => Rect::new(0, 0, w, h - n),
            Side::Right => Rect::new(n as i32, 0, w - n, h),
            Side::Left => Rect::new(0, 0, w - n, h),
        }
    }

    /// Paints the notch: a triangle pointing at the anchor, filled with the panel color and
    /// outlined, that replaces the border where it meets the panel.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `panel` - The panel's rectangle.
    fn paint_notch(&self, p: &mut dyn Painter, panel: Rect) {
        let depth = NOTCH as i32;

        // Row `i` of the triangle, counted from its tip: from `tip - i` to `tip + i`.
        for i in 0..=depth {
            let (from, to) = match self.side {
                Side::Below => (point(self.notch - i, i), point(self.notch + i, i)),
                Side::Above => (
                    point(self.notch - i, panel.h as i32 + depth - 1 - i),
                    point(self.notch + i, panel.h as i32 + depth - 1 - i),
                ),
                Side::Right => (point(i, self.notch - i), point(i, self.notch + i)),
                Side::Left => (
                    point(panel.w as i32 + depth - 1 - i, self.notch - i),
                    point(panel.w as i32 + depth - 1 - i, self.notch + i),
                ),
            };

            p.line(from, to, BACKGROUND);
            p.line(from, from, BORDER);
            p.line(to, to, BORDER);
        }
    }
}

impl Widget for Popover {
    /// Returns the popover's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the popover's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Gives the cache the popover as a composite, so it builds and arranges the content part.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Gives the cache the popover as a composite, for changing.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }

    /// Draws the popover flat: the notch strip in the backdrop color, the white panel with a
    /// one-pixel border, and the notch pointing at the anchor.  No shadow.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the popover.
    fn paint(&self, p: &mut dyn Painter) {
        let panel = self.panel();

        // The strip around the notch takes the color of what the popover opened over.
        paint::fill(p, self.backdrop);
        p.fill_rect(panel, BACKGROUND);
        p.rect(panel, BORDER);
        self.paint_notch(p, panel);
    }

    /// Closes the popover on Escape (sent to it, or bubbling up from its content) and on a
    /// [`request_close`].
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `_ctx` - Unused: closing is finished in [`Composite::sync_parts`].
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events it handled, [`Propagation::Continue`] otherwise.
    fn handle_event(&mut self, event: &Event, _ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::KeyPressed {
                key: Key::Escape,
                repeat: false,
                ..
            } if self.open => {
                self.ask_to_close(PopoverCloseReason::Escape);
                Propagation::Stop
            }
            Event::Custom(custom) if custom.payload::<CloseRequest>().is_some() => {
                self.ask_to_close(PopoverCloseReason::Programmatic);
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }
}

impl Composite for Popover {
    /// Adds the content given to [`Popover::new`] as the `"content"` part.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        if let Some(content) = self.content.take() {
            parts.add_boxed(CONTENT_PART, content);
        }
    }

    /// Returns the parts.
    ///
    /// # Returns
    ///
    /// The part list: only `"content"`.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the parts, for changing.
    ///
    /// # Returns
    ///
    /// The part list.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Announces an opening, finishes a requested close (Escape, [`request_close`]), and
    /// notices a close the cache made (an outside press, a hidden anchor): gives the focus back
    /// to the anchor and posts [`PopoverClosed`] with the reason.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `ctx` - Posts [`PopoverOpened`] and [`PopoverClosed`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let id = self.get_id();

        if self.announce_open {
            self.announce_open = false;
            ctx.post(EventTarget::ApplicationOnly, PopoverOpened { id });
        }

        if !self.open {
            return;
        }

        if cache.is_popup_open(id) {
            // Still open: close it only if Escape or `request_close` asked to.
            if self.pending_close.is_none() {
                return;
            }

            cache.close_popup(id);
            // While this runs the popover is out of the cache, so hide it here as well.
            self.set_hidden(true);
        }

        // Closed, by the request above, by `Popover::close`, or by the cache (an outside press
        // or a hidden anchor).
        let reason = self.pending_close.take().unwrap_or_else(|| {
            if self.anchor.is_some_and(|anchor| is_hidden(cache, anchor)) {
                PopoverCloseReason::AnchorHidden
            } else {
                PopoverCloseReason::Outside
            }
        });

        self.open = false;

        // The focus goes back to the anchor; if the anchor cannot take it, it at least leaves
        // the hidden content.
        let restored = self.anchor.is_some_and(|anchor| cache.set_focus(anchor));

        if !restored
            && cache
                .focused()
                .is_some_and(|focused| is_inside(cache, focused, id))
        {
            cache.clear_focus();
        }

        ctx.post(EventTarget::ApplicationOnly, PopoverClosed { id, reason });
    }

    /// Places the content inside the panel's border, clear of the notch strip.
    ///
    /// # Returns
    ///
    /// The content and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let panel = self.panel();

        // The content fills the panel inside its one-pixel border.
        self.content()
            .map(|content| {
                (
                    content,
                    Rect::new(
                        panel.x + 1,
                        panel.y + 1,
                        panel.w.saturating_sub(2),
                        panel.h.saturating_sub(2),
                    ),
                )
            })
            .into_iter()
            .collect()
    }
}

/// Asks a popover to close, from a `Widget` inside its content (which has no access to the
/// cache), for example a Done button's handler.  The popover closes with
/// [`PopoverCloseReason::Programmatic`] when the frame is drawn.
///
/// # Arguments
///
/// * `ctx` - The event context of the `Widget` asking.
/// * `popover` - The popover's ID.
pub fn request_close(ctx: &mut EventCtx, popover: WidgetId) {
    ctx.post(EventTarget::Widget(popover), CloseRequest);
}

/// Works out where a popover goes: below the anchor if it fits in the window, otherwise above,
/// to the right, or to the left, the first side that fits.  When none fits it goes below,
/// moved inside the window.  Along the anchor's edge it is centered on the anchor and kept
/// inside the window; the notch points at the anchor's center.
///
/// # Arguments
///
/// * `anchor` - The anchor's bounds, in window coordinates.
/// * `popover` - The popover's size, notch strip included.
/// * `window` - The window's size.
///
/// # Returns
///
/// The popover's bounds, side, and notch position.
pub fn place(anchor: Rect, popover: Size, window: Size) -> Placement {
    let (w, h) = (popover.w as i32, popover.h as i32);
    let (win_w, win_h) = (window.w as i32, window.h as i32);
    let center = point(
        anchor.x + anchor.w as i32 / 2,
        anchor.y + anchor.h as i32 / 2,
    );
    let across = |pos: i32, length: i32, limit: i32| pos.min(limit - length).max(0);
    let x = across(center.x - w / 2, w, win_w);
    let y = across(center.y - h / 2, h, win_h);
    let below = anchor.y + anchor.h as i32;
    let right = anchor.x + anchor.w as i32;

    let (bounds, side) = if below + h <= win_h {
        (Rect::new(x, below, popover.w, popover.h), Side::Below)
    } else if anchor.y - h >= 0 {
        (
            Rect::new(x, anchor.y - h, popover.w, popover.h),
            Side::Above,
        )
    } else if right + w <= win_w {
        (Rect::new(right, y, popover.w, popover.h), Side::Right)
    } else if anchor.x - w >= 0 {
        (Rect::new(anchor.x - w, y, popover.w, popover.h), Side::Left)
    } else {
        let y = across(below, h, win_h);

        (Rect::new(x, y, popover.w, popover.h), Side::Below)
    };

    // The notch stays clear of the panel's corners.
    let margin = NOTCH as i32 + 2;
    let notch = match side {
        Side::Below | Side::Above => (center.x - bounds.x).clamp(margin, (w - margin).max(margin)),
        Side::Right | Side::Left => (center.y - bounds.y).clamp(margin, (h - margin).max(margin)),
    };

    Placement {
        bounds,
        side,
        notch,
    }
}

/// Gives the focus to the first focusable `Widget` in a subtree, depth first.
///
/// # Arguments
///
/// * `cache` - The window's widgets.
/// * `root` - The subtree's root.
///
/// # Returns
///
/// `true` if a `Widget` took the focus.
fn focus_first(cache: &mut WidgetCache, root: WidgetId) -> bool {
    let focusable = cache
        .get(root)
        .is_some_and(|widget| widget.is_focusable() && widget.is_enabled());

    if focusable && cache.set_focus(root) {
        return true;
    }

    let children = cache.children_of(root).to_vec();

    children.into_iter().any(|child| focus_first(cache, child))
}

/// Returns whether a `Widget` is another `Widget` or inside it.
///
/// # Arguments
///
/// * `cache` - The window's widgets.
/// * `id` - The `Widget` to look for.
/// * `root` - The subtree's root.
///
/// # Returns
///
/// `true` if `id` is `root` or one of its descendants.
fn is_inside(cache: &WidgetCache, mut id: WidgetId, root: WidgetId) -> bool {
    loop {
        if id == root {
            return true;
        }

        match cache.get(id) {
            Some(widget) if id != ROOT_WIDGET_ID => id = widget.get_parent(),
            _ => return false,
        }
    }
}

/// Returns whether a `Widget` is hidden, itself or through one of its ancestors.
///
/// # Arguments
///
/// * `cache` - The window's widgets.
/// * `id` - The `Widget`.
///
/// # Returns
///
/// `true` if it or an ancestor is hidden, or it does not exist.
fn is_hidden(cache: &WidgetCache, mut id: WidgetId) -> bool {
    loop {
        let Some(widget) = cache.get(id) else {
            return true;
        };

        if widget.is_hidden() {
            return true;
        }

        if id == ROOT_WIDGET_ID {
            return false;
        }

        id = widget.get_parent();
    }
}

/// Callbacks for popover events, registered by popover ID.
pub trait PopoverCallbacks<S> {
    /// Registers a callback that runs each time a popover opens.
    ///
    /// # Arguments
    ///
    /// * `id` - The popover.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the popover's ID.
    fn on_open<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static;

    /// Registers a callback that runs each time a popover closes.
    ///
    /// # Arguments
    ///
    /// * `id` - The popover.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the popover's ID,
    ///   and why it closed.
    fn on_close<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, PopoverCloseReason) + 'static;
}

impl<S: 'static> PopoverCallbacks<S> for Engine<S> {
    /// See [`PopoverCallbacks::on_open`].
    ///
    /// # Arguments
    ///
    /// * `id` - The popover.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the popover's ID.
    fn on_open<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static,
    {
        self.on_custom::<PopoverOpened, _>(move |state, ui, _source, opened| {
            if opened.id == id {
                callback(state, ui, id);
            }
        });
    }

    /// See [`PopoverCallbacks::on_close`].
    ///
    /// # Arguments
    ///
    /// * `id` - The popover.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the popover's ID,
    ///   and why it closed.
    fn on_close<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, PopoverCloseReason) + 'static,
    {
        self.on_custom::<PopoverClosed, _>(move |state, ui, _source, closed| {
            if closed.id == id {
                callback(state, ui, id, closed.reason);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 400 by 300 window.
    const WINDOW: Size = Size { w: 400, h: 300 };

    #[test]
    fn opens_below_when_there_is_room() {
        let placed = place(Rect::new(100, 20, 120, 24), size(160, 100), WINDOW);

        assert_eq!(placed.side, Side::Below);
        assert_eq!(placed.bounds, Rect::new(80, 44, 160, 100));
        assert_eq!(placed.notch, 80);
    }

    #[test]
    fn flips_above_near_the_bottom() {
        let placed = place(Rect::new(100, 260, 120, 24), size(160, 100), WINDOW);

        assert_eq!(placed.side, Side::Above);
        assert_eq!(placed.bounds, Rect::new(80, 160, 160, 100));
    }

    #[test]
    fn goes_sideways_when_neither_above_nor_below_fits() {
        let right = place(Rect::new(20, 100, 60, 24), size(160, 250), WINDOW);
        let left = place(Rect::new(320, 100, 60, 24), size(160, 250), WINDOW);

        assert_eq!(right.side, Side::Right);
        assert_eq!(right.bounds, Rect::new(80, 0, 160, 250));
        assert_eq!(left.side, Side::Left);
        assert_eq!(left.bounds, Rect::new(160, 0, 160, 250));
    }

    #[test]
    fn stays_inside_the_window_when_nothing_fits() {
        let placed = place(Rect::new(150, 100, 100, 24), size(380, 290), WINDOW);

        assert_eq!(placed.side, Side::Below);
        assert_eq!(placed.bounds, Rect::new(10, 10, 380, 290));
    }

    #[test]
    fn is_kept_inside_the_window_horizontally_and_the_notch_follows_the_anchor() {
        let placed = place(Rect::new(360, 20, 30, 24), size(160, 100), WINDOW);

        assert_eq!(placed.bounds.x, 240);
        assert_eq!(placed.notch, 135);
    }

    #[test]
    fn the_notch_stays_clear_of_the_corners() {
        let placed = place(Rect::new(0, 20, 4, 24), size(160, 100), WINDOW);

        assert_eq!(placed.notch, NOTCH as i32 + 2);
    }
}
