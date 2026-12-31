// Widget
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

//! # Widget
//!
//! A UI element that exists in a window, whether visible or otherwise, that consumes and
//! alternatively generates events.
//!
//! Every `Widget` owns a [`WidgetCore`], which stores the state that all `Widget`s share: the
//! ID, parent ID, origin, size, color, visibility, and invalidation flag.  The
//! `Widget` trait provides default implementations for all of the getters and setters against
//! the `WidgetCore`, so a new `Widget` only needs to implement three functions:
//!
//! ```rust,no_run
//! use pushrod::paint::{self, Painter};
//! use pushrod::widget::{Widget, WidgetCore};
//!
//! pub struct MyWidget {
//!     core: WidgetCore,
//! }
//!
//! impl Widget for MyWidget {
//!     fn core(&self) -> &WidgetCore { &self.core }
//!     fn core_mut(&mut self) -> &mut WidgetCore { &mut self.core }
//!
//!     fn paint(&self, p: &mut dyn Painter) {
//!         paint::fill(p, self.get_color());
//!     }
//! }
//! ```
//!
//! If the compiler is happy, the `Widget` is complete: there are no lists of `Widget` types to
//! update elsewhere in the library.

use crate::accessibility::{AccessInfo, Role};
use crate::appearance::{Appearance, StateStyle};
use crate::cache::CacheHint;
use crate::color::Color;
use crate::composite::Composite;
use crate::controllers::{Controller, ControllerEvent, Controllers};
use crate::drawing_mode::{DrawingMode, DrawingModeState};
use crate::error::Result;
use crate::event::{Event, EventCtx, EventMask, Propagation};
use crate::form::validation::ValidationError;
use crate::geometry::{Point, Rect, Size};
use crate::input::TextInputPurpose;
use crate::layout::{Anchors, Layout, LayoutDirection, LayoutParams, SizeHint};
use crate::paint::Painter;
use crate::pointer::PointerShape;
use crate::properties::{Property, core_properties, set_core_property};
use crate::registry::PropertyValue;
use bitflags::bitflags;
use std::any::Any;

/// The ID of a `Widget`.
///
/// IDs are assigned by the [`WidgetCache`](crate::cache::WidgetCache) in the order in which
/// `Widget`s are added, starting with the window's root `Widget` at ID `0`
/// ([`ROOT_WIDGET_ID`]).  An ID is stable for the lifetime of the `WidgetCache`, which is what
/// allows forms to be designed, stored, and wired to callbacks by ID.
pub type WidgetId = u32;

/// The ID of the window's root `Widget`.
///
/// The root is created by the `Engine` (a [`RootWidget`](crate::root_widget::RootWidget)), fills
/// the window, and is the ancestor of every other `Widget`.  It is its own parent.
pub const ROOT_WIDGET_ID: WidgetId = 0;

bitflags! {
    /// What a `Widget` can do, stored on its [`WidgetCore`].
    ///
    /// Behavior flags describe the `Widget`'s role rather than how it looks right now (that is
    /// [`VisualState`]), so they work the same for every widget and can be saved in a form file.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::widget::Behavior;
    ///
    /// let ok_button = Behavior::FOCUSABLE | Behavior::DEFAULT_ACTION | Behavior::DISMISSES_DIALOG;
    ///
    /// assert!(ok_button.contains(Behavior::DEFAULT_ACTION));
    /// ```
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub struct Behavior: u16 {
        /// The `Widget` can receive keyboard focus.
        const FOCUSABLE = 1 << 0;
        /// The `Widget` stays pressed after a click, until it is clicked again.
        const TOGGLE = 1 << 1;
        /// The `Widget` is activated by the Return key.
        const DEFAULT_ACTION = 1 << 2;
        /// The `Widget` is activated by the Escape key.
        const CANCEL_ACTION = 1 << 3;
        /// Activating the `Widget` closes the enclosing modal dialog and reports itself.
        const DISMISSES_DIALOG = 1 << 4;
        /// The `Widget` fires when the mouse button is pressed, not when it is released.
        const ACTIVATE_ON_PRESS = 1 << 5;
        /// Only one sibling with this flag is checked at a time (a radio group).
        const EXCLUSIVE = 1 << 6;
        /// The `Widget` and its children are not drawn and do not receive input.
        const HIDDEN = 1 << 7;
        /// The `Widget` is an overlay (menu, tooltip, pop-up): it is not clipped to its ancestors'
        /// bounds, though its own children are still clipped to it.
        const OVERLAY = 1 << 8;
        /// A press on the `Widget`, or on a child that cannot take focus, leaves the keyboard focus
        /// where it is, instead of moving it to a focusable ancestor.  For a `Widget` that acts on
        /// the focused one, such as an on-screen keyboard.
        const NO_FOCUS_ON_PRESS = 1 << 9;
    }
}

bitflags! {
    /// How a `Widget` currently looks, stored on its [`WidgetCore`].
    ///
    /// A `Widget` with no flags set is in its normal state.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::widget::VisualState;
    ///
    /// let state = VisualState::CHECKED | VisualState::HOVERED;
    ///
    /// assert!(!state.contains(VisualState::DISABLED));
    /// ```
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub struct VisualState: u16 {
        /// The mouse button is held down on the `Widget`.
        const PRESSED = 1 << 0;
        /// The `Widget` is checked or selected.
        const CHECKED = 1 << 1;
        /// The `Widget` is in a mixed (tri-state) condition.
        const INDETERMINATE = 1 << 2;
        /// The `Widget` is disabled: it is drawn dimmed and receives no input.
        const DISABLED = 1 << 3;
        /// The `Widget` has keyboard focus.
        const FOCUSED = 1 << 4;
        /// The pointer is inside the `Widget`.
        const HOVERED = 1 << 5;
        /// A drag is currently over the `Widget`.
        const DRAG_OVER = 1 << 6;
        /// The `Widget` has focus but its outline is hidden, because the focus came from the
        /// pointer (see [`FocusRing`](crate::focus::FocusRing)).  Set by the engine only; the
        /// state overlay skips the outline while it is set.
        const FOCUS_HIDDEN = 1 << 7;
    }
}

/// How much of a `Widget` must be redone before the next frame.
///
/// The levels are ordered from the least work to the most: each includes the ones below it.
/// Pass one to [`Widget::invalidate`]; [`Widget::invalidation`] returns the highest pending.
///
/// # Examples
///
/// ```rust
/// use pushrod::geometry::{point, size};
/// use pushrod::root_widget::RootWidget;
/// use pushrod::widget::{Invalidation, Widget};
///
/// let mut widget = RootWidget::new(size(100, 50));
///
/// widget.set_invalidated(false);
/// widget.set_origin(point(10, 10));
/// assert_eq!(widget.invalidation(), Some(Invalidation::Composite));
///
/// widget.invalidate(Invalidation::Paint);
/// assert_eq!(widget.invalidation(), Some(Invalidation::Paint));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Invalidation {
    /// Only the `Widget`'s position or visibility changed: its texture is still good and is
    /// copied to the screen again, without repainting.  A `Widget` painted into an ancestor's
    /// texture (see [`CacheHint`]) repaints that texture instead.
    Composite,

    /// The `Widget`'s appearance changed: it is repainted into its texture on the next frame.
    Paint,

    /// The `Widget`'s size, position or text layout changed: its container lays it out again,
    /// then it is repainted.
    Layout,
}

/// The state that every `Widget` shares.
///
/// Store one `WidgetCore` in each `Widget` structure and return it from [`Widget::core`] and
/// [`Widget::core_mut`]; every getter and setter on the `Widget` trait works against it.  It holds
/// the `Widget`'s ID and parent ID (assigned by the `WidgetCache`), its origin relative to its
/// parent, its size, its background color, its [`Behavior`] flags (including hidden) and [`VisualState`] flags, its [`Appearance`] (a style per state), its [`EventMask`], whether it needs repainting, and
/// the texture its backend paints it into.
///
/// # Examples
///
/// ```rust
/// use pushrod::geometry::{point, size};
/// use pushrod::widget::WidgetCore;
///
/// let core = WidgetCore::new(point(10, 20), size(100, 30));
/// ```
#[derive(Debug)]
pub struct WidgetCore {
    /// The `Widget`'s ID, assigned by the `WidgetCache` when the `Widget` is added.
    pub(crate) id: WidgetId,
    /// The ID of the parent `Widget`; the root `Widget` is its own parent.
    pub(crate) parent: WidgetId,
    origin: Point,
    size: Size,
    color: Color,
    behavior: Behavior,
    state: VisualState,
    appearance: Appearance,
    event_mask: EventMask,
    invalidated: bool,
    /// Whether the `Widget` moved, or was shown or hidden, since the last frame.
    composite_dirty: bool,
    /// Where the `Widget`'s painting is cached; see [`Widget::cache_hint`].
    cache_hint: CacheHint,
    /// The tooltip text; empty for none.
    tooltip: String,
    /// The `Widget`'s name, the key its remembered layout state is saved under; see
    /// [`Widget::name`].
    name: Option<String>,
    /// Whether the `Widget`'s layout state is remembered; see [`Widget::persists`].
    persist: bool,
    /// The pointer shape over the whole `Widget`; see [`Widget::cursor`].
    cursor: Option<PointerShape>,
    controllers: Controllers,
    /// The size the application asked for; unlike `size`, a layout never changes it, so the
    /// default size hint does not depend on where a layout placed the `Widget`.
    requested_size: Size,
    hint_override: Option<SizeHint>,
    layout_params: LayoutParams,
    /// How the `Widget` follows its container's size; see [`Widget::set_anchors`].
    anchors: Anchors,
    /// The container's size when its children's anchors were last applied; `None` until then.
    anchor_basis: Option<Size>,
    layout: Option<LayoutSlot>,
    layout_dirty: bool,
    /// Whether a composite asked for its parts to be laid out again before the next frame.
    arrange_requested: bool,
    /// The point of the child area shown at the `Widget`'s upper left-hand corner; see
    /// [`Widget::child_offset`].
    pub(crate) child_offset: Point,
    /// The size of the area the children are placed on, when it differs from the `Widget`'s own
    /// size; see [`Widget::child_area`].
    pub(crate) child_area: Option<Size>,
    /// The direction the application chose for the `Widget` and its descendants; `None`
    /// follows the parent.  See [`Widget::set_layout_direction`].
    direction: Option<LayoutDirection>,
    /// The `Widget`'s own drawing mode; `None` follows the engine.  See
    /// [`Widget::set_drawing_mode`].
    drawing_mode: Option<DrawingMode>,
    /// Whether the `Widget` is right to left, as the cache last resolved it; see
    /// [`Widget::is_rtl`].
    pub(crate) rtl: bool,
    /// Whether high contrast is on, as the cache last applied it; see
    /// [`Widget::is_high_contrast`].
    pub(crate) high_contrast: bool,
}

/// Holds a container's layout manager, so `WidgetCore` can still derive `Debug`.
struct LayoutSlot(Box<dyn Layout>);

impl std::fmt::Debug for LayoutSlot {
    /// Formats the value for debugging.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Layout")
    }
}

impl WidgetCore {
    /// Applies a rectangle chosen by a layout manager.
    ///
    /// A move alone only marks the `Widget` for compositing ([`Invalidation::Composite`]): its
    /// texture is still good, and the cache only copies it to the new place.  A resize
    /// invalidates it, so it is repainted at the new size, and marks it for layout if it is a
    /// container.  The size the application asked for is left alone.
    ///
    /// # Arguments
    ///
    /// * `rect` - The new origin and size, relative to the parent.
    ///
    /// # Returns
    ///
    /// `(moved, resized)`: whether the origin and the size changed.
    pub(crate) fn place(&mut self, rect: Rect) -> (bool, bool) {
        let origin = Point::new(rect.x, rect.y);
        let size = Size::new(rect.w, rect.h);
        let moved = self.origin != origin;
        let resized = self.size != size;

        self.origin = origin;
        self.size = size;

        if moved {
            self.composite_dirty = true;
        }

        if resized {
            self.invalidated = true;
            // A composite's parts follow its new size.
            self.arrange_requested = true;
        }

        (moved, resized)
    }

    /// Returns the container's size when its children's anchors were last applied.
    ///
    /// # Returns
    ///
    /// The size, or `None` if no anchors have been applied for this container yet.
    pub(crate) fn anchor_basis(&self) -> Option<Size> {
        self.anchor_basis
    }

    /// Sets or clears the size the children's anchors were last applied for.
    ///
    /// # Arguments
    ///
    /// * `basis` - The container's size, or `None` to start over.
    pub(crate) fn set_anchor_basis(&mut self, basis: Option<Size>) {
        self.anchor_basis = basis;
    }

    /// Returns the container's layout manager, if it has one.
    ///
    /// # Returns
    ///
    /// The layout, or `None` for absolute positioning.
    pub(crate) fn layout_ref(&self) -> Option<&dyn Layout> {
        self.layout.as_ref().map(|slot| slot.0.as_ref())
    }

    /// Returns whether the `Widget` changed in a way that needs layout again.
    ///
    /// # Returns
    ///
    /// `true` if layout must run for this `Widget` or its container.
    pub(crate) fn layout_dirty(&self) -> bool {
        self.layout_dirty
    }

    /// Sets or clears the layout-needed flag.
    ///
    /// # Arguments
    ///
    /// * `dirty` - `true` if layout must run.
    pub(crate) fn set_layout_dirty(&mut self, dirty: bool) {
        self.layout_dirty = dirty;
    }

    /// Returns whether the `Widget` (a composite) asked for its parts to be laid out again.
    ///
    /// # Returns
    ///
    /// `true` after [`Widget::request_arrange_parts`], until the `WidgetCache` arranges them.
    pub(crate) fn arrange_requested(&self) -> bool {
        self.arrange_requested
    }

    /// Sets or clears the arrange-parts request.
    ///
    /// # Arguments
    ///
    /// * `requested` - `true` if the parts must be laid out again.
    pub(crate) fn set_arrange_requested(&mut self, requested: bool) {
        self.arrange_requested = requested;
    }

    /// Returns whether the `Widget` moved, or was shown or hidden, since the last frame.
    ///
    /// # Returns
    ///
    /// `true` while an [`Invalidation::Composite`] is pending.
    pub(crate) fn composite_dirty(&self) -> bool {
        self.composite_dirty
    }

    /// Sets or clears the compositing-needed flag.
    ///
    /// # Arguments
    ///
    /// * `dirty` - `true` if the frame must be composed again.
    pub(crate) fn set_composite_dirty(&mut self, dirty: bool) {
        self.composite_dirty = dirty;
    }

    /// Sets the event mask the `Widget` reports from [`Widget::event_mask`].
    ///
    /// Use it while building a `Widget`.  To change a mask after the `Widget` is in a window, use
    /// [`WidgetCache::set_event_mask`](crate::cache::WidgetCache::set_event_mask), which also emits
    /// the change.
    ///
    /// # Arguments
    ///
    /// * `mask` - The classes of events the `Widget` wants.
    pub fn set_event_mask(&mut self, mask: EventMask) {
        self.event_mask = mask;
    }

    /// Adds an input controller, and adds the event classes it needs to the event mask.
    ///
    /// The default [`Widget::handle_event`] feeds every event to the controllers.  Call
    /// [`WidgetCore::set_event_mask`] before this, not after, or the added classes are replaced.
    ///
    /// # Arguments
    ///
    /// * `controller` - The controller, such as [`ClickController`](crate::controllers::ClickController).
    pub fn add_controller(&mut self, controller: impl Controller + 'static) {
        self.event_mask = self.event_mask | controller.event_mask();
        self.controllers.push(Box::new(controller));
    }

    /// Creates the shared state for a new `Widget`.
    ///
    /// The `Widget` starts visible, invalidated (so it is painted on the first frame), with a
    /// transparent white background color.  Its ID and parent are assigned later, when it is added to
    /// a `WidgetCache`.
    ///
    /// # Arguments
    ///
    /// * `origin` - The upper left-hand corner of the `Widget`, relative to its parent.
    /// * `size` - The width and height of the `Widget` in pixels.
    ///
    /// # Returns
    ///
    /// A new `WidgetCore`, to be stored in a `Widget` structure.
    pub fn new(origin: Point, size: Size) -> Self {
        Self {
            id: 0,
            parent: ROOT_WIDGET_ID,
            origin,
            size,
            color: Color::RGBA(255, 255, 255, 0),
            behavior: Behavior::empty(),
            state: VisualState::empty(),
            appearance: Appearance::default(),
            event_mask: EventMask::NONE,
            invalidated: true,
            composite_dirty: false,
            cache_hint: CacheHint::Auto,
            tooltip: String::new(),
            name: None,
            persist: true,
            cursor: None,
            controllers: Controllers::default(),
            requested_size: size,
            hint_override: None,
            layout_params: LayoutParams::default(),
            anchors: Anchors::empty(),
            anchor_basis: None,
            layout: None,
            layout_dirty: false,
            arrange_requested: false,
            child_offset: Point::new(0, 0),
            child_area: None,
            direction: None,
            drawing_mode: None,
            rtl: false,
            high_contrast: false,
        }
    }
}

/// A drawable, interactive object presented in a window.
///
/// `Widget`s display information (text, images, graphics) and provide controls the user can
/// interact with.  Every `Widget` stores a [`WidgetCore`] and implements three functions:
/// [`core`](Widget::core), [`core_mut`](Widget::core_mut), and [`paint`](Widget::paint).
/// Interactive `Widget`s also implement [`handle_event`](Widget::handle_event).  Every other
/// function has a default implementation that works against the `WidgetCore`.
///
/// `Widget` requires `Any` so that the `WidgetCache` can return a `Widget` as its concrete type
/// ([`WidgetCache::get_as`](crate::cache::WidgetCache::get_as)).
pub trait Widget: Any {
    /// Returns the `Widget`'s shared state.
    ///
    /// # Returns
    ///
    /// A reference to the [`WidgetCore`] stored in the `Widget`.
    fn core(&self) -> &WidgetCore;

    /// Returns the `Widget`'s shared state for modification.
    ///
    /// # Returns
    ///
    /// A mutable reference to the [`WidgetCore`] stored in the `Widget`.
    fn core_mut(&mut self) -> &mut WidgetCore;

    /// Paints the `Widget` into its own texture.
    ///
    /// The painter is already targeting the `Widget`'s surface, so drawing always starts at `(0, 0)`
    /// and is bounded by [`get_size`](Widget::get_size).  Compose the look of the `Widget` with the
    /// functions in the [`paint`](crate::paint) module (`fill`, `border`, `text`).  The `WidgetCache`
    /// only calls this when the `Widget` is invalidated; between repaints, the texture is reused.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting this `Widget`.  It is a Pushrod [`Painter`], never an `SDL2`
    ///   type, so the `Widget` works with any backend.
    fn paint(&self, p: &mut dyn Painter);

    /// Returns the name of the `Widget`'s Rust type, such as `pushrod_widgets::button::Button`,
    /// even when all the caller has is a `dyn Widget`.
    ///
    /// Use it to tell a person which kind of `Widget` this is: in a log line, or in a tool that
    /// lists the widget tree (the agent of the `devtools` feature does).  It is the text of
    /// [`std::any::type_name`], which is for reading, not for comparing: to test for a type, use
    /// [`WidgetCache::get_as`](crate::cache::WidgetCache::get_as).  There is no reason to
    /// override it.
    ///
    /// # Returns
    ///
    /// The type's name, with its module path.
    fn type_name(&self) -> &'static str {
        std::any::type_name::<Self>()
    }

    /// Handles an event sent to this `Widget`.
    ///
    /// The `WidgetCache` sends mouse events to the `Widget` under the pointer (or the `Widget` that
    /// captured the mouse), and `PointerEntered` and `PointerExited` events when the pointer enters or leaves it.  Events
    /// the `Widget` generates in response, such as `Clicked`, are queued with
    /// [`EventCtx::emit`](crate::event::EventCtx::emit) and delivered to the application after event
    /// processing completes.  The default implementation feeds the event to the `Widget`'s controllers
    /// (see [`Widget::feed_controllers`]) and otherwise ignores it.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to this `Widget`.
    /// * `ctx` - The context used to queue events the `Widget` generates;
    ///   [`EventCtx::phase`](crate::event::EventCtx::phase) says whether the event is being
    ///   captured, handled as the target, or bubbled.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] to end delivery of an input event, or [`Propagation::Continue`] (the
    /// default) to let the next `Widget` in the capture, target, bubble path see it.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        self.feed_controllers(event, ctx)
    }

    /// Feeds an event to the `Widget`'s controllers and calls
    /// [`Widget::on_controller_event`] for each result, in order.  When a controller is timing
    /// something ([`Controller::wants_ticks`]), the
    /// next frame's [`Event::Tick`] is requested for this `Widget`.
    ///
    /// The default [`Widget::handle_event`] is this call.  A `Widget` that overrides `handle_event`
    /// calls it to keep its controllers working.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to this `Widget`.
    /// * `ctx` - The context passed on to `on_controller_event`.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] if any `on_controller_event` call returned it, otherwise
    /// [`Propagation::Continue`].
    fn feed_controllers(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let id = self.get_id();
        let mode = self.effective_drawing_mode(ctx);

        self.core_mut().controllers.set_drawing_mode(mode);

        let results = self.core_mut().controllers.feed(id, event);
        let mut propagation = Propagation::Continue;

        // A controller timing a held finger or button needs the next frame's tick.
        if self.core().controllers.want_ticks() {
            ctx.request_animation();
        }

        for result in &results {
            // Outline mode: the engine draws where the `Widget` would go; nothing is repainted.
            if let ControllerEvent::DragOutline { offset, .. } = result
                && let Some(bounds) = self.drag_outline(*offset, ctx)
            {
                ctx.show_drag_outline(bounds);
            }

            if self.on_controller_event(result, ctx) == Propagation::Stop {
                propagation = Propagation::Stop;
            }
        }

        propagation
    }

    /// Receives a high-level result from one of the `Widget`'s controllers.
    ///
    /// # Arguments
    ///
    /// * `_event` - What the controller reported, such as `ControllerEvent::Clicked`.
    /// * `_ctx` - The context used to queue events the `Widget` generates.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] to end delivery of the raw event that produced it; the default
    /// ignores the result and returns [`Propagation::Continue`].
    fn on_controller_event(
        &mut self,
        _event: &ControllerEvent,
        _ctx: &mut EventCtx,
    ) -> Propagation {
        Propagation::Continue
    }

    /// Returns `true` if this `Widget` wants input events in the capture phase.
    ///
    /// A capturing `Widget` sees pointer and key events *before* its descendants, and can return
    /// [`Propagation::Stop`] to keep them from reaching the target.  Every `Widget` receives
    /// events in the bubble phase regardless.
    ///
    /// # Returns
    ///
    /// `false` by default.
    fn handles_capture(&self) -> bool {
        false
    }

    /// Returns the classes of events this `Widget` wants to receive.
    ///
    /// The `WidgetCache` skips the `Widget` for every event whose class is not in this mask, so a
    /// `Widget` that handles no events costs nothing.  An event is delivered only when it is also
    /// in the run loop's mask.
    ///
    /// # Returns
    ///
    /// The mask; [`EventMask::NONE`] by default.  A `Widget` that handles events calls
    /// `core_mut().set_event_mask(..)` at creation, or an application calls
    /// [`WidgetCache::set_event_mask`](crate::cache::WidgetCache::set_event_mask).
    fn event_mask(&self) -> EventMask {
        self.core().event_mask
    }

    /// Returns the `Widget`'s ID.
    ///
    /// # Returns
    ///
    /// The ID assigned by the `WidgetCache` when the `Widget` was added, or `0` if it has not been
    /// added yet.
    fn get_id(&self) -> WidgetId {
        self.core().id
    }

    /// Returns the ID of the `Widget`'s parent.
    ///
    /// # Returns
    ///
    /// The parent's ID.  The root `Widget` is its own parent.
    fn get_parent(&self) -> WidgetId {
        self.core().parent
    }

    /// Returns the `Widget`'s origin.
    ///
    /// # Returns
    ///
    /// The upper left-hand corner of the `Widget`, relative to its parent.  Use
    /// [`WidgetCache::absolute_origin`](crate::cache::WidgetCache::absolute_origin) for window
    /// coordinates.
    fn get_origin(&self) -> Point {
        self.core().origin
    }

    /// Returns the `Widget`'s size.
    ///
    /// # Returns
    ///
    /// The width and height of the `Widget` in pixels.
    fn get_size(&self) -> Size {
        self.core().size
    }

    /// Returns the `Widget`'s main (background) color.
    ///
    /// # Returns
    ///
    /// The background color.
    fn get_color(&self) -> Color {
        self.core().color
    }

    /// Moves the `Widget`.  Its texture is still good, so it is only copied to the new place
    /// ([`Invalidation::Composite`]), not repainted.
    ///
    /// # Arguments
    ///
    /// * `point` - The new upper left-hand corner, relative to the parent `Widget`.
    fn set_origin(&mut self, point: Point) {
        self.core_mut().origin = point;
        self.invalidate(Invalidation::Composite);
    }

    /// Resizes the `Widget`, and invalidates it.  Its texture is resized on the next repaint.
    /// The new size is also the `Widget`'s default [`size_hint`](Widget::size_hint), and marks
    /// layout as needed.  A composite's parts are laid out again before the next frame, as if
    /// it had called [`request_arrange_parts`](Widget::request_arrange_parts).
    ///
    /// # Arguments
    ///
    /// * `size` - The new width and height in pixels.
    fn set_size(&mut self, size: Size) {
        let core = self.core_mut();

        core.size = size;
        core.requested_size = size;
        core.layout_dirty = true;
        core.arrange_requested = true;
        self.set_invalidated(true);
    }

    /// Sets the `Widget`'s main (background) color, and invalidates it.
    ///
    /// # Arguments
    ///
    /// * `color` - The new background color.
    fn set_color(&mut self, color: Color) {
        self.core_mut().color = color;
        self.set_invalidated(true);
    }

    /// Returns the `Widget`'s tooltip text.
    ///
    /// # Returns
    ///
    /// The text, or an empty string if there is none.
    fn tooltip(&self) -> &str {
        &self.core().tooltip
    }

    /// Sets the `Widget`'s tooltip text.  It does not change how the `Widget` looks.
    ///
    /// # Arguments
    ///
    /// * `text` - The tooltip text; empty for none.
    fn set_tooltip(&mut self, text: &str) {
        self.core_mut().tooltip = text.to_string();
    }

    /// Returns the `Widget`'s name: the key its remembered layout state is saved under (see the
    /// [`state`](crate::state) module).  A form names each widget that has an ID symbol after the
    /// symbol, so state survives form edits that keep the names.
    ///
    /// # Returns
    ///
    /// The name, or `None` if the `Widget` has none (its state is not remembered).
    fn name(&self) -> Option<&str> {
        self.core().name.as_deref()
    }

    /// Names the `Widget`.  Names should be unique in a window; when two `Widget`s share one,
    /// both save to and restore from the same entry.
    ///
    /// # Arguments
    ///
    /// * `name` - The name, or `None` to remove it.
    fn set_name(&mut self, name: Option<&str>) {
        self.core_mut().name = name.map(str::to_string);
    }

    /// Returns whether the `Widget`'s layout state is remembered, when it has a name and
    /// implements [`Persist`](crate::state::Persist).
    ///
    /// # Returns
    ///
    /// `true` by default.
    fn persists(&self) -> bool {
        self.core().persist
    }

    /// Turns remembering the `Widget`'s layout state on or off.  While off, it is neither saved
    /// nor restored, and any state saved earlier is dropped at the next save.
    ///
    /// # Arguments
    ///
    /// * `persist` - `false` to opt out.
    fn set_persist(&mut self, persist: bool) {
        self.core_mut().persist = persist;
    }

    /// Returns this `Widget` as [`Persist`](crate::state::Persist), if it has layout state to
    /// remember.  A `Widget` that implements `Persist` overrides it to return `Some(self)`.
    ///
    /// # Returns
    ///
    /// `None` by default.
    fn as_persist(&self) -> Option<&dyn crate::state::Persist> {
        None
    }

    /// Returns this `Widget` as a mutable [`Persist`](crate::state::Persist), like
    /// [`Widget::as_persist`].
    ///
    /// # Returns
    ///
    /// `None` by default.
    fn as_persist_mut(&mut self) -> Option<&mut dyn crate::state::Persist> {
        None
    }

    /// Returns the pointer shape over the whole `Widget` (its `cursor` property).
    ///
    /// Asked when [`pointer_shape`](Widget::pointer_shape) returns `None`.
    ///
    /// # Returns
    ///
    /// The shape, or `None` (the default) to show the parent's shape.
    fn cursor(&self) -> Option<PointerShape> {
        self.core().cursor
    }

    /// Sets the pointer shape over the whole `Widget` (its `cursor` property).  It does not
    /// change how the `Widget` looks.
    ///
    /// # Arguments
    ///
    /// * `shape` - The shape, or `None` to show the parent's shape.
    fn set_cursor(&mut self, shape: Option<PointerShape>) {
        self.core_mut().cursor = shape;
    }

    /// Returns the pointer shape over one point of the `Widget`, for `Widget`s whose regions want
    /// different shapes (an I-beam over a text field's text, an arrow over its clear button).
    ///
    /// The `WidgetCache` asks this when the pointer moves over the `Widget`, and when a button is
    /// pressed on it (that shape then stays until the button is released, even outside the
    /// `Widget`).  `None` falls back to the [`cursor`](Widget::cursor) property, then to the
    /// parent's shape.  It is not asked while the `Widget` is disabled: disabled `Widget`s show
    /// [`PointerShape::Arrow`].  See the [`pointer`](crate::pointer) module.
    ///
    /// # Arguments
    ///
    /// * `point` - The pointer position, relative to the `Widget`'s upper left-hand corner.
    ///
    /// # Returns
    ///
    /// The shape, or `None` (the default) to fall back.
    fn pointer_shape(&self, point: Point) -> Option<PointerShape> {
        let _ = point;
        None
    }

    /// Lists the `Widget`'s properties: name, kind, and current value.
    ///
    /// The default lists the core properties (see [`properties`](crate::properties)).  A widget
    /// with properties of its own overrides this to add them to [`core_properties`], and
    /// [`set_property`](Widget::set_property) to set them.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        core_properties(self)
    }

    /// Sets a property by name.  Setting it to the value it already has changes nothing.
    ///
    /// To also emit [`EngineEvent::PropertyChanged`](crate::event::EngineEvent::PropertyChanged),
    /// call [`Engine::set_widget_property`](crate::engine::Engine::set_widget_property).
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed, `false` if the `Widget` already had it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`](crate::error::Error::Property) if there is no such property,
    /// it is read only, or the value has the wrong kind or is out of range.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        set_core_property(self, name, value)
    }

    /// Returns whether the `Widget` is hidden.
    ///
    /// Hidden `Widget`s and all of their children are not drawn and do not receive mouse events.
    ///
    /// # Returns
    ///
    /// `true` if the `Widget` is hidden, `false` if it is shown.
    fn is_hidden(&self) -> bool {
        self.core().behavior.contains(Behavior::HIDDEN)
    }

    /// Hides or shows the `Widget` and all of its children, and marks its container for layout.
    /// Its texture is still good, so it is not repainted: the frame is only composed again
    /// ([`Invalidation::Composite`]).
    ///
    /// # Arguments
    ///
    /// * `state` - `true` to hide the `Widget`, `false` to show it.
    fn set_hidden(&mut self, state: bool) {
        let core = self.core_mut();

        core.behavior.set(Behavior::HIDDEN, state);
        core.layout_dirty = true;
        self.invalidate(Invalidation::Composite);
    }

    /// Returns what the `Widget` can do.
    ///
    /// # Returns
    ///
    /// The `Widget`'s [`Behavior`] flags; none are set on a new `Widget`.
    fn behavior(&self) -> Behavior {
        self.core().behavior
    }

    /// Replaces the `Widget`'s behavior flags, and invalidates it.
    ///
    /// Setting or clearing [`Behavior::HIDDEN`] hides or shows the `Widget`, the same as
    /// [`set_hidden`](Widget::set_hidden).
    ///
    /// # Arguments
    ///
    /// * `behavior` - The new flags.
    fn set_behavior(&mut self, behavior: Behavior) {
        self.core_mut().behavior = behavior;
        self.set_invalidated(true);
    }

    /// Returns how the `Widget` currently looks.
    ///
    /// # Returns
    ///
    /// The `Widget`'s [`VisualState`] flags; none are set (the normal state) on a new `Widget`.
    fn state(&self) -> VisualState {
        self.core().state
    }

    /// Replaces the `Widget`'s visual state flags, and invalidates it only if the change can alter
    /// how it looks.
    ///
    /// A change to `PRESSED`, `CHECKED`, `INDETERMINATE`, `DISABLED`, `FOCUSED` or `FOCUS_HIDDEN` always repaints,
    /// since built-in looks and the state overlay depend on them.  A change to `HOVERED` or
    /// `DRAG_OVER` repaints only if the effective style (see [`Widget::style`]) changed.
    ///
    /// # Arguments
    ///
    /// * `state` - The new flags.
    fn set_state(&mut self, state: VisualState) {
        let old = self.core().state;

        if old == state {
            return;
        }

        let built_in = VisualState::PRESSED
            | VisualState::CHECKED
            | VisualState::INDETERMINATE
            | VisualState::DISABLED
            | VisualState::FOCUSED
            | VisualState::FOCUS_HIDDEN;
        let appearance = &self.core().appearance;
        let changed_look = appearance.effective(old) != appearance.effective(state);

        self.core_mut().state = state;

        if changed_look || (old ^ state).intersects(built_in) {
            self.set_invalidated(true);
        }
    }

    /// Returns the rectangle to outline while the `Widget` has keyboard focus (see
    /// [`paint::state_overlay`](crate::paint::state_overlay)).
    ///
    /// Override it to move the outline, or return `None` to draw a focus look of your own in
    /// [`paint`](Widget::paint).
    ///
    /// # Returns
    ///
    /// The rectangle, in the `Widget`'s coordinates: by default its bounds inset by
    /// [`FOCUS_INSET`](crate::paint::FOCUS_INSET) pixels, or `None` if it is too small.
    fn focus_rect(&self) -> Option<Rect> {
        crate::paint::inset_rect(self.get_size(), crate::paint::FOCUS_INSET)
    }

    /// Returns whether the focus outline is on a dark background, so it must be white.
    ///
    /// Override it when the `Widget` does not invert while pressed (return `false`), or also
    /// inverts while checked.
    ///
    /// # Returns
    ///
    /// By default, `true` while [`VisualState::PRESSED`] is set.
    fn focus_on_dark(&self) -> bool {
        self.state().contains(VisualState::PRESSED)
    }

    /// Returns the `Widget`'s per-state appearance.
    ///
    /// # Returns
    ///
    /// The [`Appearance`] holding one [`StateStyle`] per visual state.
    fn appearance(&self) -> &Appearance {
        &self.core().appearance
    }

    /// Returns the `Widget`'s per-state appearance for modification, and invalidates the `Widget`.
    ///
    /// Use [`Widget::set_style`] to change one state and repaint only when it matters.
    ///
    /// # Returns
    ///
    /// The [`Appearance`], to be edited in place.
    fn appearance_mut(&mut self) -> &mut Appearance {
        self.set_invalidated(true);
        &mut self.core_mut().appearance
    }

    /// Sets the style for one visual state, and invalidates the `Widget` only if the effective
    /// style for its current state changed.
    ///
    /// # Arguments
    ///
    /// * `state` - The visual state flag to style, such as [`VisualState::HOVERED`]; an empty set
    ///   styles the normal state.
    /// * `style` - The overrides for that state.
    fn set_style(&mut self, state: VisualState, style: StateStyle) {
        let current = self.core().state;
        let before = self.core().appearance.effective(current);

        self.core_mut().appearance.set(state, style);

        if self.core().appearance.effective(current) != before {
            self.set_invalidated(true);
        }
    }

    /// Returns the effective style for the `Widget`'s current state.
    ///
    /// The style for the highest-priority active state wins, unset fields fall back to `normal`,
    /// then, while high contrast is on ([`Widget::is_high_contrast`]), to
    /// [`high_contrast_style`](crate::preferences::high_contrast_style), and fields still `None`
    /// mean "use the built-in default".  `paint` implementations read this.
    ///
    /// # Returns
    ///
    /// The resolved [`StateStyle`].
    fn style(&self) -> StateStyle {
        let style = self.core().appearance.effective(self.core().state);

        if self.is_high_contrast() {
            style.or(&crate::preferences::high_contrast_style())
        } else {
            style
        }
    }

    /// Returns whether the `Widget` is drawn in high contrast: the system asks for it and the
    /// application follows it (see the [`preferences`](crate::preferences) module).
    ///
    /// The engine already draws every color black or white, gives [`Widget::style`] a
    /// 2-pixel black border where the appearance sets none, and draws the focus outline solid.
    /// A `Widget` reads it for anything else, such as a bolder mark.
    ///
    /// # Returns
    ///
    /// `true` while high contrast is on; `false` until the `Widget` is added.
    fn is_high_contrast(&self) -> bool {
        self.core().high_contrast
    }

    /// Returns whether the `Widget` is enabled.
    ///
    /// Disabled `Widget`s ([`VisualState::DISABLED`]) receive no input and cannot take focus.
    ///
    /// # Returns
    ///
    /// `true` if the `Widget` is enabled, `false` if it is disabled.
    fn is_enabled(&self) -> bool {
        !self.core().state.contains(VisualState::DISABLED)
    }

    /// Enables or disables the `Widget`, and invalidates it if that changed it.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `true` to enable the `Widget`, `false` to disable it.
    fn set_enabled(&mut self, enabled: bool) {
        let mut state = self.core().state;

        state.set(VisualState::DISABLED, !enabled);
        self.set_state(state);
    }

    /// Returns whether the `Widget` can take keyboard focus.
    ///
    /// # Returns
    ///
    /// `true` if the `Widget` is [`Behavior::FOCUSABLE`], enabled, and not hidden.
    fn is_focusable(&self) -> bool {
        self.behavior().contains(Behavior::FOCUSABLE) && self.is_enabled() && !self.is_hidden()
    }

    /// Returns the keyboard mnemonic the `Widget`'s label declares.
    ///
    /// A label marks its shortcut with `_` (`"_Save"`).  Alt plus that letter activates the
    /// `Widget` (see [`Widget::mnemonic_activates`]).  Override it in `Widget`s with a label, usually
    /// with [`paint::mnemonic_of`](crate::paint::mnemonic_of); the default is `None`.
    ///
    /// # Returns
    ///
    /// The lowercased mnemonic character, or `None` if the `Widget` has none.
    fn mnemonic(&self) -> Option<char> {
        None
    }

    /// Returns what the `Widget`'s mnemonic does.
    ///
    /// # Returns
    ///
    /// `true` (the default) if the mnemonic activates the `Widget`, which is sent
    /// [`Event::Activated`] (a button clicks, a check box toggles).  `false` if the `Widget` is a
    /// label, so the mnemonic moves keyboard focus to the next focusable `Widget` after it.
    fn mnemonic_activates(&self) -> bool {
        true
    }

    /// Describes the `Widget` to assistive technology such as a screen reader.
    ///
    /// The default is a [`Role::Generic`] node named by the
    /// tooltip, that is checked when the `Widget` is a [`Behavior::TOGGLE`] in the
    /// [`VisualState::CHECKED`] state, and that accepts focus when it is focusable.  Override it
    /// to give the `Widget` a [`Role`], a name, a value, and the
    /// actions it accepts; keep it cheap and free of side effects, since the `Engine` calls it
    /// to detect changes only while assistive technology is active.
    ///
    /// # Returns
    ///
    /// What a screen reader is told about the `Widget`.
    fn accessibility(&self) -> AccessInfo {
        let mut info = AccessInfo::of(self, Role::Generic);

        info.name = info.description.clone();
        info
    }

    /// Returns whether the `Widget` is a text editor.
    ///
    /// While a `Widget` that returns `true` has the keyboard focus, the `Engine` asks the
    /// operating system for text input, so typed characters arrive as
    /// [`Event::TextEntered`].  Override it in text fields and
    /// editors; the default is `false`.
    ///
    /// # Returns
    ///
    /// `true` if the `Widget` accepts typed text.
    fn accepts_text_input(&self) -> bool {
        false
    }

    /// Returns whether key presses reach the `Widget` even when they are an action's shortcut.
    ///
    /// Normally a press that matches the [`Shortcut`](crate::action::Shortcut) of an enabled
    /// [`Action`](crate::action::Action) triggers the action, and no `Widget` sees it.  While the
    /// `Widget` with the keyboard returns `true`, no action is triggered and the press reaches it
    /// as [`Event::KeyPressed`], after the event filters.  Override it in a `Widget` that records
    /// key combinations, and return `true` only while it is recording; the default is `false`.
    ///
    /// # Returns
    ///
    /// `true` to receive shortcut presses.
    fn captures_shortcuts(&self) -> bool {
        false
    }

    /// Returns where the text caret is, relative to the `Widget`'s upper left-hand corner.
    ///
    /// The `Engine` gives it to the backend while the `Widget` has the keyboard focus, so the
    /// platform's input-method candidate window appears next to the caret and follows it.  A text
    /// editor reports the caret as of its latest paint; the default is `None`.
    ///
    /// # Returns
    ///
    /// The caret rectangle in logical pixels, or `None` if the `Widget` has no caret.
    fn text_input_rect(&self) -> Option<Rect> {
        None
    }

    /// Returns the kind of text the `Widget` takes while it has the keyboard focus.
    ///
    /// The `Engine` passes it to the backend with the start of text input, and again whenever
    /// it changes (a password field that is revealed).  For a password the `Engine` never sends
    /// the caret rectangle, the backend turns the input method off where the platform allows it,
    /// and on macOS secure event input is on while the password is hidden.  Only consulted for a
    /// `Widget` that [accepts text input](Widget::accepts_text_input); the default is
    /// [`TextInputPurpose::Text`].
    ///
    /// # Returns
    ///
    /// The purpose of the text being typed.
    fn text_input_purpose(&self) -> TextInputPurpose {
        TextInputPurpose::Text
    }

    /// Returns whether the `Widget` needs to be repainted.
    ///
    /// # Returns
    ///
    /// `true` if the `Widget` will be repainted into its texture on the next frame.
    fn is_invalidated(&self) -> bool {
        self.core().invalidated
    }

    /// Sets whether the `Widget` needs to be repainted.
    ///
    /// Setters call this automatically.  Call it after changing state that affects how the `Widget`
    /// looks.  An invalidated `Widget` is repainted into its texture on the next frame, and the screen
    /// is refreshed.
    ///
    /// # Arguments
    ///
    /// * `state` - `true` to repaint the `Widget` on the next frame.
    fn set_invalidated(&mut self, state: bool) {
        self.core_mut().invalidated = state;
    }

    /// Marks part of the `Widget` to be redone before the next frame.
    ///
    /// * [`Invalidation::Composite`] - the frame is composed again, copying the `Widget`'s
    ///   texture to its current place; nothing is repainted.
    /// * [`Invalidation::Paint`] - the `Widget` is repainted, as [`set_invalidated(true)`](Widget::set_invalidated) does.
    /// * [`Invalidation::Layout`] - its container lays it out again, then it is repainted.
    ///
    /// # Arguments
    ///
    /// * `level` - How much to redo.
    fn invalidate(&mut self, level: Invalidation) {
        match level {
            Invalidation::Composite => self.core_mut().composite_dirty = true,
            Invalidation::Paint => self.set_invalidated(true),
            Invalidation::Layout => {
                self.core_mut().layout_dirty = true;
                self.set_invalidated(true);
            }
        }
    }

    /// Returns the highest level of work pending for the `Widget`.
    ///
    /// # Returns
    ///
    /// [`Invalidation::Layout`] if layout is needed, [`Invalidation::Paint`] if it must be
    /// repainted, [`Invalidation::Composite`] if it only moved or was shown or hidden, or `None`
    /// if nothing is pending.
    fn invalidation(&self) -> Option<Invalidation> {
        let core = self.core();

        if core.layout_dirty {
            Some(Invalidation::Layout)
        } else if self.is_invalidated() {
            Some(Invalidation::Paint)
        } else if core.composite_dirty {
            Some(Invalidation::Composite)
        } else {
            None
        }
    }

    /// Returns where the `Widget`'s painting is cached.
    ///
    /// # Returns
    ///
    /// The [`CacheHint`]; [`CacheHint::Auto`] for a new `Widget`.
    fn cache_hint(&self) -> CacheHint {
        self.core().cache_hint
    }

    /// Sets where the `Widget`'s painting is cached, from the next frame on.
    ///
    /// # Arguments
    ///
    /// * `hint` - [`CacheHint::Own`] for a texture of its own, [`CacheHint::Parent`] to paint
    ///   into an ancestor's texture, or [`CacheHint::Auto`] to let Pushrod choose.
    fn set_cache_hint(&mut self, hint: CacheHint) {
        let core = self.core_mut();

        core.cache_hint = hint;
        core.composite_dirty = true;
    }

    /// Returns the size the application asked for with [`Widget::set_size`], which a layout
    /// manager does not change.  An overriding [`size_hint`](Widget::size_hint) that adds to the
    /// asked-for size starts from this, so it does not grow with every layout pass.
    ///
    /// # Returns
    ///
    /// The requested width and height in pixels.
    fn requested_size(&self) -> Size {
        self.core().requested_size
    }

    /// Reports the `Widget`'s smallest, preferred, and largest size to a layout manager.
    ///
    /// The default is the override from [`Widget::set_size_hint`] if there is one; otherwise the
    /// size the application asked for ([`Widget::set_size`]) as the minimum and preferred size,
    /// with no maximum.  `Widget`s whose size depends on their content, such as text, override
    /// this and measure with the painter.
    ///
    /// # Arguments
    ///
    /// * `p` - A painter used only to measure text; nothing is drawn.
    ///
    /// # Returns
    ///
    /// The `Widget`'s [`SizeHint`].
    fn size_hint(&self, p: &mut dyn Painter) -> SizeHint {
        let _ = p;

        self.explicit_size_hint()
            .unwrap_or_else(|| SizeHint::fixed(self.core().requested_size))
    }

    /// Returns the hint set with [`Widget::set_size_hint`].  An overriding
    /// [`size_hint`](Widget::size_hint) returns it in preference to a measured one, so the
    /// application can always have the last word.
    ///
    /// # Returns
    ///
    /// The fixed hint, or `None` if none was set.
    fn explicit_size_hint(&self) -> Option<SizeHint> {
        self.core().hint_override
    }

    /// Sets a fixed [`SizeHint`], replacing the default one, and marks layout as needed.
    ///
    /// # Arguments
    ///
    /// * `hint` - The hint to report from now on.
    fn set_size_hint(&mut self, hint: SizeHint) {
        let core = self.core_mut();

        core.hint_override = Some(hint);
        core.layout_dirty = true;
    }

    /// Returns what the `Widget` asks of its container's layout.
    ///
    /// # Returns
    ///
    /// The [`LayoutParams`]; no stretch, start alignment, and no margin by default.
    fn layout_params(&self) -> LayoutParams {
        self.core().layout_params
    }

    /// Sets what the `Widget` asks of its container's layout, and marks layout as needed.
    ///
    /// # Arguments
    ///
    /// * `params` - The stretch, alignment, and margin.
    fn set_layout_params(&mut self, params: LayoutParams) {
        let core = self.core_mut();

        core.layout_params = params;
        core.layout_dirty = true;
    }

    /// Returns how the `Widget` follows its container's size.
    ///
    /// # Returns
    ///
    /// The [`Anchors`]; none by default, which keeps the `Widget` where it is.
    fn anchors(&self) -> Anchors {
        self.core().anchors
    }

    /// Sets how the `Widget` follows its container when the container is resized: it keeps the
    /// margin to an edge, or stretches.  Applies only if the container has no layout manager;
    /// the next frame applies it, and emits [`EngineEvent::AnchorsApplied`](crate::event::EngineEvent::AnchorsApplied).
    ///
    /// # Arguments
    ///
    /// * `anchors` - The edges to keep and the stretching.
    fn set_anchors(&mut self, anchors: Anchors) {
        self.core_mut().anchors = anchors;
    }

    /// Gives the `Widget` a layout manager, so it places its children instead of the application,
    /// and marks layout as needed.  Any container can have one.
    ///
    /// # Arguments
    ///
    /// * `layout` - The layout manager, such as one an application wrote.
    fn set_layout(&mut self, layout: Box<dyn Layout>) {
        let core = self.core_mut();

        core.layout = Some(LayoutSlot(layout));
        core.layout_dirty = true;
    }

    /// Removes the `Widget`'s layout manager.  Its children keep the places they have, and from now
    /// on are positioned absolutely.
    fn remove_layout(&mut self) {
        let core = self.core_mut();

        core.layout = None;
        core.layout_dirty = true;
    }

    /// Returns whether the `Widget` has a layout manager.
    ///
    /// # Returns
    ///
    /// `true` if [`Widget::set_layout`] was called and the layout was not removed.
    fn has_layout(&self) -> bool {
        self.core().layout.is_some()
    }

    /// Tells the engine that something changed the `Widget`'s size hint, such as its text or font.
    /// Layout runs for the nearest container that has a layout before the next frame is painted.
    /// Setters that change a hint call it automatically.
    fn request_layout(&mut self) {
        self.core_mut().layout_dirty = true;
    }

    /// Asks the `WidgetCache` to lay a composite's parts out again with
    /// [`Composite::layout_parts`] before the next frame is drawn, as
    /// [`WidgetCache::arrange_parts`](crate::cache::WidgetCache::arrange_parts) does.
    ///
    /// A composite calls it when its own state moves a part, such as a scroll bar whose value
    /// changed in `handle_event` and whose thumb must follow; it has no access to the cache
    /// there.  Several requests before a frame arrange the parts once.  On a `Widget` that is not
    /// a composite the request is dropped.
    fn request_arrange_parts(&mut self) {
        self.core_mut().arrange_requested = true;
    }

    /// Returns the point of the child area that is shown at the `Widget`'s upper left-hand
    /// corner: how far its children are scrolled.
    ///
    /// A child at `origin` is drawn at `origin - child_offset`, relative to this `Widget`, and
    /// is still cropped to this `Widget`'s rectangle.  The offset moves the children on screen
    /// without repainting them.  Change it with
    /// [`WidgetCache::set_child_offset`](crate::cache::WidgetCache::set_child_offset).
    ///
    /// # Returns
    ///
    /// The offset; `(0, 0)` unless the `Widget` scrolls its children.
    fn child_offset(&self) -> Point {
        self.core().child_offset
    }

    /// Returns the size of the area the `Widget`'s children are placed on, when it differs from
    /// the `Widget`'s own size: a scrolling viewport's content.  A layout manager arranges the
    /// children in this area instead of in the `Widget`'s rectangle.  Change it with
    /// [`WidgetCache::set_child_area`](crate::cache::WidgetCache::set_child_area).
    ///
    /// # Returns
    ///
    /// The area's size, or `None` when the children are placed on the `Widget`'s own rectangle.
    fn child_area(&self) -> Option<Size> {
        self.core().child_area
    }

    /// Tells the `Widget` that something below it changed: a descendant was added, removed,
    /// moved, resized, repainted, or given the keyboard focus.  The `WidgetCache` calls it
    /// before a frame is laid out and drawn, at most once per frame, and when focus moves.
    ///
    /// A `Widget` that tracks its descendants, such as a scrolling container that grows with
    /// its content, overrides it, usually to call
    /// [`request_arrange_parts`](Widget::request_arrange_parts).  The default does nothing.
    fn descendant_changed(&mut self) {}

    /// Shows or clears this field's validation error (see [`crate::form::validation`]).  The
    /// `WidgetCache` calls it when a check of the field fails or passes again.
    ///
    /// A field that can show an error overrides it: a text field draws an error outline and the
    /// message under its edit box, and adds the message to its accessible description.  The
    /// default does nothing.
    ///
    /// # Arguments
    ///
    /// * `message` - The message to show, or `None` when the field is valid.
    fn set_validation_message(&mut self, message: Option<&str>) {
        let _ = message;
    }

    /// Gives this `Widget` the errors of the validated form it belongs to.  The `WidgetCache`
    /// calls it on every `Widget` of the form whenever the errors shown change, with an empty list
    /// until the form has been submitted once.
    ///
    /// An error summary overrides it to list them.  The default does nothing.
    ///
    /// # Arguments
    ///
    /// * `errors` - The form's errors, in field order.
    fn set_validation_errors(&mut self, errors: &[ValidationError]) {
        let _ = errors;
    }

    /// Tells the `Widget` that the user interface's locale changed, or that the application
    /// replaced one of Pushrod's own strings.  The engine calls it on every `Widget` before
    /// repainting them all and emitting
    /// [`EngineEvent::LocaleChanged`](crate::event::EngineEvent::LocaleChanged) or
    /// [`EngineEvent::StringChanged`](crate::event::EngineEvent::StringChanged).
    ///
    /// A `Widget` that reads [`locale::current`](crate::locale::current) while painting needs
    /// nothing more: it is repainted.  One that keeps text made from the locale (a number written
    /// with its separators, a translated caption given to a part) overrides it to write that text
    /// again; a composite usually calls
    /// [`request_arrange_parts`](Widget::request_arrange_parts) and relabels its parts in
    /// [`Composite::sync_parts`].  The default does nothing.
    ///
    /// # Arguments
    ///
    /// * `_old` - The locale before the change; the same as the current one when only a string
    ///   was replaced.
    fn locale_changed(&mut self, _old: &crate::locale::Locale) {}

    /// Returns the direction the application chose for this `Widget` and its descendants.
    ///
    /// # Returns
    ///
    /// The direction, or `None` (the default) when the `Widget` follows its parent, and the
    /// root follows the engine ([`Engine::set_layout_direction`](crate::engine::Engine::set_layout_direction)).
    fn layout_direction(&self) -> Option<LayoutDirection> {
        self.core().direction
    }

    /// Chooses the direction of this `Widget` and its descendants, overriding the engine's.  See
    /// the [`direction`](crate::layout::direction) module.
    ///
    /// Call it before the `Widget` is added; once it is in the tree, call
    /// [`WidgetCache::set_widget_direction`](crate::cache::WidgetCache::set_widget_direction)
    /// instead, which also resolves the descendants, lays them out again, and repaints them.
    ///
    /// # Arguments
    ///
    /// * `direction` - The direction, or `None` to follow the parent.
    fn set_layout_direction(&mut self, direction: Option<LayoutDirection>) {
        self.core_mut().direction = direction;
    }

    /// Returns whether this `Widget` is laid out and painted right to left, as the cache
    /// resolved it from the `Widget`'s own direction, its ancestors', the engine's, and the
    /// locale.  A `Widget` reads it while painting and handling events: a slider's values
    /// increase leftward, a text field's text starts at the right.
    ///
    /// # Returns
    ///
    /// `true` when right to left; `false` until the `Widget` is added.
    fn is_rtl(&self) -> bool {
        self.core().rtl
    }

    /// Keeps this `Widget` and its descendants left to right in a right-to-left window, for
    /// what must not be mirrored: media controls, a clock face, a number pad.  The same as
    /// [`set_layout_direction`](Widget::set_layout_direction) with `Some(LayoutDirection::Ltr)`;
    /// the `Widget`'s own place in its parent is still mirrored.
    ///
    /// # Arguments
    ///
    /// * `no_mirror` - `true` to keep left to right, `false` to follow the parent again.
    fn set_no_mirror(&mut self, no_mirror: bool) {
        self.set_layout_direction(no_mirror.then_some(LayoutDirection::Ltr));
    }

    /// Returns whether this `Widget` is kept left to right; see
    /// [`set_no_mirror`](Widget::set_no_mirror).
    ///
    /// # Returns
    ///
    /// `true` when the `Widget`'s direction is `Some(LayoutDirection::Ltr)`.
    fn is_no_mirror(&self) -> bool {
        self.layout_direction() == Some(LayoutDirection::Ltr)
    }

    /// Tells the `Widget` that it changed between left to right and right to left
    /// ([`is_rtl`](Widget::is_rtl) already returns the new value).  The cache calls it, then
    /// repaints the `Widget`, lays it out again if it is a container, and arranges its parts
    /// if it is a composite.  A `Widget` that keeps positions made from its direction
    /// overrides it to make them again; the default does nothing.
    fn layout_direction_changed(&mut self) {}

    /// Returns this `Widget`'s own drawing mode.  See the
    /// [`drawing_mode`](crate::drawing_mode) module.
    ///
    /// # Returns
    ///
    /// The mode, or `None` (the default) when the `Widget` follows the engine
    /// ([`Engine::set_drawing_mode`](crate::engine::Engine::set_drawing_mode)).
    fn drawing_mode(&self) -> Option<DrawingMode> {
        self.core().drawing_mode
    }

    /// Chooses this `Widget`'s own drawing mode, overriding the engine's: live or outline
    /// feedback while it is dragged, resized, or has its value dragged.  It can change at any
    /// time; an interaction already in progress finishes in the mode it started in.  The
    /// `Widget` is repainted, since its look may depend on the mode.
    ///
    /// # Arguments
    ///
    /// * `mode` - The mode, or `None` to follow the engine.
    fn set_drawing_mode(&mut self, mode: Option<DrawingMode>) {
        self.core_mut().drawing_mode = mode;
        self.set_invalidated(true);
    }

    /// Returns the drawing mode in effect for this `Widget`: its own, or the engine's, with
    /// [`DrawingMode::Auto`] resolved by the measured frame time.  Read it when an interaction
    /// starts (a press), and keep it until the interaction ends.
    ///
    /// # Arguments
    ///
    /// * `ctx` - The event context, which carries the engine's mode.
    ///
    /// # Returns
    ///
    /// [`DrawingMode::Live`] or [`DrawingMode::Outline`].
    fn effective_drawing_mode(&self, ctx: &EventCtx) -> DrawingMode {
        ctx.drawing_mode_for(self.drawing_mode())
    }

    /// Tells the `Widget` that the engine's drawing mode, or whether frames are slow, changed.
    /// The cache calls it on every `Widget`, and on a `Widget` added while the mode is not the
    /// default, before [`EngineEvent::DrawingModeChanged`](crate::event::EngineEvent::DrawingModeChanged)
    /// is delivered.  A `Widget` whose look depends on the mode, such as a progress bar that
    /// stops animating in outline mode, overrides it; resolve its own mode with
    /// [`DrawingModeState::effective_for`].  The default does nothing.
    ///
    /// # Arguments
    ///
    /// * `_state` - The engine's setting and whether frames are slow.
    fn drawing_mode_changed(&mut self, _state: DrawingModeState) {}

    /// Returns where the drag outline goes while a [`DragController`](crate::controllers::DragController)
    /// drags this `Widget` in outline mode.  The default is the `Widget`'s own bounds moved by
    /// the drag; a resize handle overrides it to return the resized bounds instead, and `None`
    /// shows no outline.
    ///
    /// # Arguments
    ///
    /// * `offset` - How far the pointer moved since the press.
    /// * `ctx` - The event context; [`EventCtx::origin`] is the `Widget`'s window position.
    ///
    /// # Returns
    ///
    /// The outline's bounds in window coordinates, or `None`.
    fn drag_outline(&self, offset: Point, ctx: &EventCtx) -> Option<Rect> {
        let size = self.get_size();

        Some(Rect::new(
            ctx.origin().x + offset.x,
            ctx.origin().y + offset.y,
            size.w,
            size.h,
        ))
    }

    /// Returns this `Widget` as a [`Composite`], if it is one.
    ///
    /// The `WidgetCache` calls this to build a composite's parts when it is added, and to route
    /// its parts' events to it.  A composite overrides it to return `Some(self)`; see the
    /// [`composite`](crate::composite) module.
    ///
    /// # Returns
    ///
    /// `None` by default.
    fn as_composite(&self) -> Option<&dyn Composite> {
        None
    }

    /// Returns this `Widget` as a mutable [`Composite`], if it is one.  A composite overrides it
    /// to return `Some(self)`, like [`Widget::as_composite`].
    ///
    /// # Returns
    ///
    /// `None` by default.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        None
    }
}
