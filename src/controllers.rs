// Controllers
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

//! # Controllers
//!
//! Reusable input controllers.  A controller owns one input pattern (click, drag, scroll, hover,
//! long-press, key, and touch gestures), watches the raw [`Event`]s a `Widget` receives, and reports high-level
//! [`ControllerEvent`]s, so a `Widget` never re-implements "press, track, release inside",
//! dragging thresholds, or press timing.
//!
//! A `Widget` keeps its controllers in its [`WidgetCore`](crate::widget::WidgetCore) with
//! [`WidgetCore::add_controller`](crate::widget::WidgetCore::add_controller).  The default
//! [`Widget::handle_event`](crate::widget::Widget::handle_event) feeds every event to them and calls
//! [`Widget::on_controller_event`](crate::widget::Widget::on_controller_event) once per result:
//!
//! ```rust,no_run
//! use pushrod::controllers::{ControllerEvent, DragController};
//! use pushrod::event::{EventCtx, Propagation};
//! use pushrod::geometry::{point, size};
//! use pushrod::paint::{self, Painter};
//! use pushrod::widget::{Widget, WidgetCore};
//!
//! pub struct Handle {
//!     core: WidgetCore,
//! }
//!
//! impl Handle {
//!     pub fn new() -> Self {
//!         let mut core = WidgetCore::new(point(0, 0), size(10, 10));
//!         core.add_controller(DragController::new());
//!         Self { core }
//!     }
//! }
//!
//! impl Widget for Handle {
//!     fn core(&self) -> &WidgetCore { &self.core }
//!     fn core_mut(&mut self) -> &mut WidgetCore { &mut self.core }
//!     fn paint(&self, p: &mut dyn Painter) { paint::fill(p, self.get_color()); }
//!
//!     fn on_controller_event(&mut self, event: &ControllerEvent, _ctx: &mut EventCtx) -> Propagation {
//!         if let ControllerEvent::DragUpdated { offset, .. } = event {
//!             println!("dragged by {}, {}", offset.x, offset.y);
//!             return Propagation::Stop;
//!         }
//!
//!         Propagation::Continue
//!     }
//! }
//! ```
//!
//! Controllers are plain state machines: they never touch the `Widget`, the clock, or SDL2, so
//! they are tested by feeding events in.  Time comes from [`Event::Tick`] only.
//!
//! [`DragController`] follows the [drawing mode](crate::drawing_mode): in outline mode it reports
//! [`ControllerEvent::DragOutline`] while the pointer moves (the engine draws a dotted outline
//! where the `Widget` would go, see [`Widget::drag_outline`](crate::widget::Widget::drag_outline)),
//! and a single [`ControllerEvent::DragUpdated`] on release, so a `Widget` that moves itself on
//! `DragUpdated` gets outline dragging for free.
//!
//! Touch and trackpad gestures (pinch, rotate, two-finger pan, long press, swipe) are recognized
//! by [`GestureController`](crate::input::gestures::GestureController), in the
//! [`gestures`](crate::input::gestures) module.

use crate::drawing_mode::DrawingMode;
use crate::event::{Event, EventMask};
use crate::geometry::{Point, Vector, point};
use crate::input::gestures::SwipeDirection;
use crate::input::{Key, Modifiers, MouseButton};
use crate::widget::WidgetId;
use std::time::Duration;

/// A high-level result reported by a controller.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ControllerEvent {
    /// [`ClickController`]: the button went down on the `Widget`.
    ClickPressed,
    /// [`ClickController`]: while pressed, the pointer re-entered (`true`) or left (`false`) the
    /// `Widget`.  A release is a click only while armed.
    ClickArmed(bool),
    /// [`ClickController`]: the button was released inside the `Widget` it was pressed on.
    Clicked {
        /// The button used.
        button: MouseButton,
        /// The click count (1 single, 2 double).
        count: u8,
    },
    /// [`ClickController`]: the button was released outside the `Widget`; no click.
    ClickCancelled,

    /// [`DragController`]: the pointer moved past the threshold while pressed.
    DragStarted {
        /// Where the press happened, in window coordinates.
        start: Point,
    },
    /// [`DragController`]: the pointer moved while dragging in live mode.  In outline mode it
    /// is reported once, on release, just before [`ControllerEvent::DragEnded`].
    DragUpdated {
        /// Where the press happened.
        start: Point,
        /// The movement since the press (`x` and `y` can be negative).
        offset: Point,
    },
    /// [`DragController`]: the pointer moved while dragging in outline mode.  The default
    /// [`Widget::feed_controllers`](crate::widget::Widget::feed_controllers) shows the drag
    /// outline at [`Widget::drag_outline`](crate::widget::Widget::drag_outline); the `Widget`
    /// should not move or repaint.
    DragOutline {
        /// Where the press happened.
        start: Point,
        /// The movement since the press.
        offset: Point,
    },
    /// [`DragController`]: the button was released after a drag.
    DragEnded {
        /// Where the press happened.
        start: Point,
        /// The total movement.
        offset: Point,
    },

    /// [`ScrollController`]: the wheel or trackpad scrolled.
    Scrolled {
        /// How far it scrolled, horizontally (`x`) and vertically (`y`), in whole wheel steps.
        delta: Point,
        /// The same distance with fractions kept, for smooth trackpad scrolling.
        precise: Vector,
    },

    /// [`GestureController`](crate::input::gestures::GestureController): two fingers moved
    /// apart or together.  Zoom by multiplying by `scale`, keeping `center` still.
    Pinch {
        /// How much the distance between the fingers changed since the last report: above `1.0`
        /// they spread (zoom in), below `1.0` they pinched (zoom out).
        scale: f32,
        /// The point midway between the fingers, in window coordinates.
        center: Point,
    },
    /// [`GestureController`](crate::input::gestures::GestureController): two fingers turned
    /// around each other.
    Rotate {
        /// How far they turned since the last report, in radians, clockwise on screen.
        angle: f32,
    },
    /// [`GestureController`](crate::input::gestures::GestureController): two fingers moved
    /// together in one direction.
    Pan {
        /// How far the point midway between them moved since the last report, in pixels.
        delta: Vector,
    },
    /// [`GestureController`](crate::input::gestures::GestureController): one finger was held
    /// still on a touch screen for the delay.  (A held mouse button is
    /// [`ControllerEvent::LongPressed`].)
    LongPress {
        /// Where the finger is, in window coordinates.
        position: Point,
    },
    /// [`GestureController`](crate::input::gestures::GestureController): one finger moved
    /// quickly and lifted.
    Swipe {
        /// The main direction it moved in.
        direction: SwipeDirection,
        /// How fast it was moving when it lifted, in pixels per second.
        velocity: Vector,
    },

    /// [`HoverController`]: the pointer entered the `Widget`.
    HoverEntered,
    /// [`HoverController`]: the pointer left the `Widget`.
    HoverExited,

    /// [`LongPressController`]: the button was held, without moving, for the delay.
    LongPressed {
        /// Where the press happened.
        position: Point,
    },

    /// [`KeyController`]: a key went down (or repeated).
    KeyPressed {
        /// The key.
        key: Key,
        /// The modifier keys held.
        modifiers: Modifiers,
        /// `true` if this is an auto-repeat.
        repeat: bool,
    },
    /// [`KeyController`]: a key went up.
    KeyReleased {
        /// The key.
        key: Key,
        /// The modifier keys held.
        modifiers: Modifiers,
    },
}

/// An input pattern that turns raw [`Event`]s into [`ControllerEvent`]s.
///
/// Implement it to add a pattern of your own; the `Widget` side is unchanged.
pub trait Controller {
    /// Examines one event.
    ///
    /// # Arguments
    ///
    /// * `widget` - The ID of the `Widget` that owns the controller.
    /// * `event` - The event the `Widget` received.
    /// * `out` - Where to push the results, in order.
    fn handle(&mut self, widget: WidgetId, event: &Event, out: &mut Vec<ControllerEvent>);

    /// Returns the event classes the controller needs.
    ///
    /// # Returns
    ///
    /// The mask [`WidgetCore::add_controller`](crate::widget::WidgetCore::add_controller) adds to
    /// the `Widget`'s event mask.
    fn event_mask(&self) -> EventMask;

    /// Returns whether the controller is timing something, such as a held press, and needs
    /// [`Event::Tick`] on the next frame.
    ///
    /// The default [`Widget::handle_event`](crate::widget::Widget::handle_event) asks for the
    /// tick ([`EventCtx::request_animation`](crate::event::EventCtx::request_animation)) after
    /// feeding an event whenever a controller answers `true`, so the `Widget` need not.
    ///
    /// # Returns
    ///
    /// `false` unless the controller overrides it.
    fn wants_ticks(&self) -> bool {
        false
    }

    /// Tells the controller the drawing mode in effect for its `Widget`, before each event.
    /// A controller that follows the mode keeps the one in effect when an interaction starts
    /// until it ends.  The default ignores it.
    ///
    /// # Arguments
    ///
    /// * `_mode` - [`DrawingMode::Live`] or [`DrawingMode::Outline`].
    fn set_drawing_mode(&mut self, _mode: DrawingMode) {}
}

/// The list of controllers a `Widget` owns.
#[derive(Default)]
pub struct Controllers {
    list: Vec<Box<dyn Controller>>,
}

impl std::fmt::Debug for Controllers {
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
        f.debug_struct("Controllers")
            .field("count", &self.list.len())
            .finish_non_exhaustive()
    }
}

impl Controllers {
    /// Adds a controller.  Controllers see events in the order they were added.
    ///
    /// # Arguments
    ///
    /// * `controller` - The controller to add.
    pub fn push(&mut self, controller: Box<dyn Controller>) {
        self.list.push(controller);
    }

    /// Returns how many controllers there are.
    ///
    /// # Returns
    ///
    /// The count.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Returns whether there are no controllers.
    ///
    /// # Returns
    ///
    /// `true` if the list is empty.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Feeds one event to every controller.
    ///
    /// # Arguments
    ///
    /// * `widget` - The ID of the owning `Widget`.
    /// * `event` - The event it received.
    ///
    /// # Returns
    ///
    /// The results of every controller, in order.  Empty if no controller reacted.
    pub fn feed(&mut self, widget: WidgetId, event: &Event) -> Vec<ControllerEvent> {
        let mut out = Vec::new();

        for controller in &mut self.list {
            controller.handle(widget, event, &mut out);
        }

        out
    }

    /// Returns whether any controller needs [`Event::Tick`] on the next frame (see
    /// [`Controller::wants_ticks`]).
    ///
    /// # Returns
    ///
    /// `true` if at least one controller is timing something.
    pub fn want_ticks(&self) -> bool {
        self.list.iter().any(|controller| controller.wants_ticks())
    }

    /// Tells every controller the drawing mode in effect (see [`Controller::set_drawing_mode`]).
    ///
    /// # Arguments
    ///
    /// * `mode` - [`DrawingMode::Live`] or [`DrawingMode::Outline`].
    pub fn set_drawing_mode(&mut self, mode: DrawingMode) {
        for controller in &mut self.list {
            controller.set_drawing_mode(mode);
        }
    }
}

/// Reports clicks: press, track in and out of the `Widget`, release.
///
/// The press is "captured" by the engine, so the release arrives even when the pointer is outside.
/// Reports [`ControllerEvent::ClickPressed`], [`ControllerEvent::ClickArmed`] as the pointer
/// leaves and re-enters, then [`ControllerEvent::Clicked`] if released while armed, otherwise
/// [`ControllerEvent::ClickCancelled`].  Only events addressed to the owning `Widget` count, so a
/// press that bubbles up from a child is not a click on the parent.
#[derive(Debug)]
pub struct ClickController {
    button: MouseButton,
    pressed: bool,
    armed: bool,
}

impl ClickController {
    /// Creates a controller for the left mouse button.
    ///
    /// # Returns
    ///
    /// The controller.
    pub fn new() -> Self {
        Self::for_button(MouseButton::Left)
    }

    /// Creates a controller for a given mouse button.
    ///
    /// # Arguments
    ///
    /// * `button` - The button to watch.
    ///
    /// # Returns
    ///
    /// The controller.
    pub fn for_button(button: MouseButton) -> Self {
        Self {
            button,
            pressed: false,
            armed: false,
        }
    }
}

impl Default for ClickController {
    /// Creates the controller with its defaults.
    ///
    /// # Returns
    ///
    /// The controller.
    fn default() -> Self {
        Self::new()
    }
}

impl Controller for ClickController {
    /// Examines one event and reports any result.
    ///
    /// # Arguments
    ///
    /// * `widget` - The ID of the owning `Widget`.
    /// * `event` - The event the `Widget` received.
    /// * `out` - Where results are pushed.
    fn handle(&mut self, widget: WidgetId, event: &Event, out: &mut Vec<ControllerEvent>) {
        match event {
            Event::PointerPressed { id, button, .. } if *id == widget && *button == self.button => {
                self.pressed = true;
                self.armed = true;
                out.push(ControllerEvent::ClickPressed);
            }

            Event::PointerEntered { id } if *id == widget && self.pressed && !self.armed => {
                self.armed = true;
                out.push(ControllerEvent::ClickArmed(true));
            }

            Event::PointerExited { id } if *id == widget && self.pressed && self.armed => {
                self.armed = false;
                out.push(ControllerEvent::ClickArmed(false));
            }

            Event::PointerReleased {
                id, button, count, ..
            } if *id == widget && *button == self.button && self.pressed => {
                out.push(if self.armed {
                    ControllerEvent::Clicked {
                        button: *button,
                        count: *count,
                    }
                } else {
                    ControllerEvent::ClickCancelled
                });
                self.pressed = false;
                self.armed = false;
            }

            _ => {}
        }
    }

    /// Returns the event classes this controller needs.
    ///
    /// # Returns
    ///
    /// The mask added to the `Widget`'s event mask.
    fn event_mask(&self) -> EventMask {
        EventMask::POINTER_BUTTONS | EventMask::HOVER
    }
}

/// Reports drags: a press followed by movement past a threshold.
///
/// Reports [`ControllerEvent::DragStarted`] followed by [`ControllerEvent::DragUpdated`] when the
/// pointer first moves `threshold` pixels from the press, then an update per move, then
/// [`ControllerEvent::DragEnded`] on release.  A press and release without crossing the threshold
/// reports nothing, so it can still be a click.
///
/// In outline mode (see [`Controller::set_drawing_mode`]) each move reports
/// [`ControllerEvent::DragOutline`] instead of `DragUpdated`, and the release reports one
/// `DragUpdated` with the final offset before `DragEnded`.  The mode in effect at the press is
/// kept until the release.
#[derive(Debug)]
pub struct DragController {
    button: MouseButton,
    threshold: u32,
    start: Option<Point>,
    dragging: bool,
    /// The drawing mode in effect now.
    mode: DrawingMode,
    /// The drawing mode of the drag in progress, taken at the press.
    drag_mode: DrawingMode,
}

impl DragController {
    /// The default distance, in pixels, the pointer must move before a drag starts.
    pub const DEFAULT_THRESHOLD: u32 = 4;

    /// Creates a controller for the left mouse button and the default threshold.
    ///
    /// # Returns
    ///
    /// The controller.
    pub fn new() -> Self {
        Self::with_threshold(Self::DEFAULT_THRESHOLD)
    }

    /// Creates a controller for the left mouse button.
    ///
    /// # Arguments
    ///
    /// * `threshold` - The distance in pixels, measured in a straight line, that starts a drag.
    ///   `0` starts the drag on the first movement.
    ///
    /// # Returns
    ///
    /// The controller.
    pub fn with_threshold(threshold: u32) -> Self {
        Self {
            button: MouseButton::Left,
            threshold,
            start: None,
            dragging: false,
            mode: DrawingMode::Live,
            drag_mode: DrawingMode::Live,
        }
    }

    /// Returns whether a drag is in progress.
    ///
    /// # Returns
    ///
    /// `true` between `DragStarted` and `DragEnded`.
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// Returns the drawing mode of the drag in progress, or of the last one.
    ///
    /// # Returns
    ///
    /// [`DrawingMode::Live`] or [`DrawingMode::Outline`], as in effect at the press.
    pub fn drag_mode(&self) -> DrawingMode {
        self.drag_mode
    }
}

impl Default for DragController {
    /// Creates the controller with its defaults.
    ///
    /// # Returns
    ///
    /// The controller.
    fn default() -> Self {
        Self::new()
    }
}

impl Controller for DragController {
    /// Examines one event and reports any result.
    ///
    /// # Arguments
    ///
    /// * `widget` - The ID of the owning `Widget`.
    /// * `event` - The event the `Widget` received.
    /// * `out` - Where results are pushed.
    fn handle(&mut self, widget: WidgetId, event: &Event, out: &mut Vec<ControllerEvent>) {
        match event {
            Event::PointerPressed {
                id,
                button,
                position,
                ..
            } if *id == widget && *button == self.button => {
                self.start = Some(*position);
                self.dragging = false;
                self.drag_mode = self.mode;
            }

            Event::PointerMoved { id, position } if *id == widget => {
                let Some(start) = self.start else { return };
                let offset = point(position.x - start.x, position.y - start.y);

                if !self.dragging {
                    let (dx, dy) = (offset.x as i64, offset.y as i64);
                    let limit = self.threshold as i64;

                    if dx * dx + dy * dy < limit * limit || (dx == 0 && dy == 0) {
                        return;
                    }

                    self.dragging = true;
                    out.push(ControllerEvent::DragStarted { start });
                }

                out.push(if self.drag_mode.is_outline() {
                    ControllerEvent::DragOutline { start, offset }
                } else {
                    ControllerEvent::DragUpdated { start, offset }
                });
            }

            Event::PointerReleased {
                id,
                button,
                position,
                ..
            } if *id == widget && *button == self.button => {
                if let (Some(start), true) = (self.start, self.dragging) {
                    let offset = point(position.x - start.x, position.y - start.y);

                    // Outline mode: the one real move happens now.
                    if self.drag_mode.is_outline() {
                        out.push(ControllerEvent::DragUpdated { start, offset });
                    }

                    out.push(ControllerEvent::DragEnded { start, offset });
                }

                self.start = None;
                self.dragging = false;
            }

            _ => {}
        }
    }

    /// Returns the event classes this controller needs.
    ///
    /// # Returns
    ///
    /// The mask added to the `Widget`'s event mask.
    fn event_mask(&self) -> EventMask {
        EventMask::POINTER_BUTTONS | EventMask::POINTER_MOTION
    }

    /// Records the drawing mode in effect; a drag keeps the one in effect at its press.
    ///
    /// # Arguments
    ///
    /// * `mode` - [`DrawingMode::Live`] or [`DrawingMode::Outline`].
    fn set_drawing_mode(&mut self, mode: DrawingMode) {
        self.mode = mode;
    }
}

/// Reports wheel and trackpad scrolling.
///
/// Scrolls bubble, so a scrolling container sees scrolls over its children too.
#[derive(Default, Debug)]
pub struct ScrollController;

impl ScrollController {
    /// Creates the controller.
    ///
    /// # Returns
    ///
    /// The controller.
    pub fn new() -> Self {
        Self
    }
}

impl Controller for ScrollController {
    /// Examines one event and reports any result.
    ///
    /// # Arguments
    ///
    /// * `_widget` - The ID of the owning `Widget` (unused).
    /// * `event` - The event the `Widget` received.
    /// * `out` - Where results are pushed.
    fn handle(&mut self, _widget: WidgetId, event: &Event, out: &mut Vec<ControllerEvent>) {
        if let Event::Scrolled { delta, precise, .. } = event {
            out.push(ControllerEvent::Scrolled {
                delta: *delta,
                precise: *precise,
            });
        }
    }

    /// Returns the event classes this controller needs.
    ///
    /// # Returns
    ///
    /// The mask added to the `Widget`'s event mask.
    fn event_mask(&self) -> EventMask {
        EventMask::SCROLL
    }
}

/// Reports the pointer entering and leaving the `Widget`.
#[derive(Default, Debug)]
pub struct HoverController {
    hovered: bool,
}

impl HoverController {
    /// Creates the controller.
    ///
    /// # Returns
    ///
    /// The controller.
    pub fn new() -> Self {
        Self::default()
    }
}

impl Controller for HoverController {
    /// Examines one event and reports any result.
    ///
    /// # Arguments
    ///
    /// * `widget` - The ID of the owning `Widget`.
    /// * `event` - The event the `Widget` received.
    /// * `out` - Where results are pushed.
    fn handle(&mut self, widget: WidgetId, event: &Event, out: &mut Vec<ControllerEvent>) {
        match event {
            Event::PointerEntered { id } if *id == widget && !self.hovered => {
                self.hovered = true;
                out.push(ControllerEvent::HoverEntered);
            }

            Event::PointerExited { id } if *id == widget && self.hovered => {
                self.hovered = false;
                out.push(ControllerEvent::HoverExited);
            }

            _ => {}
        }
    }

    /// Returns the event classes this controller needs.
    ///
    /// # Returns
    ///
    /// The mask added to the `Widget`'s event mask.
    fn event_mask(&self) -> EventMask {
        EventMask::HOVER
    }
}

/// Reports a press held in place for a delay.
///
/// Time advances only through [`Event::Tick`], so the `Widget` must receive ticks (the
/// [`EventMask::TIMER`] class).  The press is cancelled by a release, or by moving more than
/// `slop` pixels.  It reports [`ControllerEvent::LongPressed`] at most once per press.
#[derive(Debug)]
pub struct LongPressController {
    button: MouseButton,
    delay: Duration,
    slop: u32,
    press: Option<Point>,
    held: Duration,
    fired: bool,
}

impl LongPressController {
    /// The default hold time.
    pub const DEFAULT_DELAY: Duration = Duration::from_millis(500);
    /// The default distance, in pixels, the pointer may wander during a long press.
    pub const DEFAULT_SLOP: u32 = 6;

    /// Creates a controller for the left mouse button with the default delay and slop.
    ///
    /// # Returns
    ///
    /// The controller.
    pub fn new() -> Self {
        Self::with_delay(Self::DEFAULT_DELAY)
    }

    /// Creates a controller for the left mouse button with the default slop.
    ///
    /// # Arguments
    ///
    /// * `delay` - How long the button must be held.
    ///
    /// # Returns
    ///
    /// The controller.
    pub fn with_delay(delay: Duration) -> Self {
        Self {
            button: MouseButton::Left,
            delay,
            slop: Self::DEFAULT_SLOP,
            press: None,
            held: Duration::ZERO,
            fired: false,
        }
    }
}

impl Default for LongPressController {
    /// Creates the controller with its defaults.
    ///
    /// # Returns
    ///
    /// The controller.
    fn default() -> Self {
        Self::new()
    }
}

impl Controller for LongPressController {
    /// Examines one event and reports any result.
    ///
    /// # Arguments
    ///
    /// * `widget` - The ID of the owning `Widget`.
    /// * `event` - The event the `Widget` received.
    /// * `out` - Where results are pushed.
    fn handle(&mut self, widget: WidgetId, event: &Event, out: &mut Vec<ControllerEvent>) {
        match event {
            Event::PointerPressed {
                id,
                button,
                position,
                ..
            } if *id == widget && *button == self.button => {
                self.press = Some(*position);
                self.held = Duration::ZERO;
                self.fired = false;
            }

            Event::PointerMoved { id, position } if *id == widget => {
                if let Some(start) = self.press {
                    let (dx, dy) = ((position.x - start.x) as i64, (position.y - start.y) as i64);
                    let limit = self.slop as i64;

                    if dx * dx + dy * dy > limit * limit {
                        self.press = None;
                    }
                }
            }

            Event::PointerReleased { id, button, .. }
                if *id == widget && *button == self.button =>
            {
                self.press = None;
            }

            Event::Tick { elapsed } if !self.fired => {
                if let Some(position) = self.press {
                    self.held += *elapsed;

                    if self.held >= self.delay {
                        self.fired = true;
                        out.push(ControllerEvent::LongPressed { position });
                    }
                }
            }

            _ => {}
        }
    }

    /// Returns the event classes this controller needs.
    ///
    /// # Returns
    ///
    /// The mask added to the `Widget`'s event mask.
    fn event_mask(&self) -> EventMask {
        EventMask::POINTER_BUTTONS | EventMask::POINTER_MOTION | EventMask::TIMER
    }
}

/// Reports key presses and releases, optionally only for chosen keys.
///
/// Key events bubble, so a container can handle keys its focused child ignored.
#[derive(Default, Debug)]
pub struct KeyController {
    keys: Option<Vec<Key>>,
}

impl KeyController {
    /// Creates a controller that reports every key.
    ///
    /// # Returns
    ///
    /// The controller.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a controller that reports only the given keys.
    ///
    /// # Arguments
    ///
    /// * `keys` - The keys to report.
    ///
    /// # Returns
    ///
    /// The controller.
    pub fn for_keys(keys: &[Key]) -> Self {
        Self {
            keys: Some(keys.to_vec()),
        }
    }

    /// Returns whether `key` is reported.
    fn wants(&self, key: Key) -> bool {
        self.keys.as_ref().is_none_or(|keys| keys.contains(&key))
    }
}

impl Controller for KeyController {
    /// Examines one event and reports any result.
    ///
    /// # Arguments
    ///
    /// * `_widget` - The ID of the owning `Widget` (unused).
    /// * `event` - The event the `Widget` received.
    /// * `out` - Where results are pushed.
    fn handle(&mut self, _widget: WidgetId, event: &Event, out: &mut Vec<ControllerEvent>) {
        match event {
            Event::KeyPressed {
                key,
                modifiers,
                repeat,
                ..
            } if self.wants(*key) => out.push(ControllerEvent::KeyPressed {
                key: *key,
                modifiers: *modifiers,
                repeat: *repeat,
            }),

            Event::KeyReleased { key, modifiers, .. } if self.wants(*key) => {
                out.push(ControllerEvent::KeyReleased {
                    key: *key,
                    modifiers: *modifiers,
                })
            }

            _ => {}
        }
    }

    /// Returns the event classes this controller needs.
    ///
    /// # Returns
    ///
    /// The mask added to the `Widget`'s event mask.
    fn event_mask(&self) -> EventMask {
        EventMask::KEYBOARD
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: WidgetId = 7;

    fn press(position: Point) -> Event {
        Event::PointerPressed {
            id: ID,
            button: MouseButton::Left,
            position,
            count: 1,
        }
    }

    fn release(position: Point, count: u8) -> Event {
        Event::PointerReleased {
            id: ID,
            button: MouseButton::Left,
            position,
            count,
        }
    }

    fn moved(position: Point) -> Event {
        Event::PointerMoved { id: ID, position }
    }

    fn run(controller: &mut dyn Controller, events: &[Event]) -> Vec<ControllerEvent> {
        let mut out = Vec::new();

        for event in events {
            controller.handle(ID, event, &mut out);
        }

        out
    }

    #[test]
    fn click_inside_reports_pressed_then_clicked() {
        let mut c = ClickController::new();
        let out = run(&mut c, &[press(point(1, 1)), release(point(1, 1), 2)]);

        assert_eq!(
            out,
            vec![
                ControllerEvent::ClickPressed,
                ControllerEvent::Clicked {
                    button: MouseButton::Left,
                    count: 2
                }
            ]
        );
    }

    #[test]
    fn click_released_outside_is_cancelled() {
        let mut c = ClickController::new();
        let out = run(
            &mut c,
            &[
                press(point(1, 1)),
                Event::PointerExited { id: ID },
                release(point(99, 99), 1),
            ],
        );

        assert_eq!(
            out,
            vec![
                ControllerEvent::ClickPressed,
                ControllerEvent::ClickArmed(false),
                ControllerEvent::ClickCancelled
            ]
        );
    }

    #[test]
    fn click_rearms_when_pointer_returns() {
        let mut c = ClickController::new();
        let out = run(
            &mut c,
            &[
                press(point(1, 1)),
                Event::PointerExited { id: ID },
                Event::PointerEntered { id: ID },
                release(point(1, 1), 1),
            ],
        );

        assert_eq!(out[2], ControllerEvent::ClickArmed(true));
        assert!(matches!(out[3], ControllerEvent::Clicked { .. }));
    }

    #[test]
    fn click_ignores_other_buttons_other_widgets_and_stray_releases() {
        let mut c = ClickController::new();
        let right = Event::PointerPressed {
            id: ID,
            button: MouseButton::Right,
            position: point(0, 0),
            count: 1,
        };
        let child = Event::PointerPressed {
            id: ID + 1,
            button: MouseButton::Left,
            position: point(0, 0),
            count: 1,
        };

        assert!(run(&mut c, &[right, child, release(point(0, 0), 1)]).is_empty());
    }

    #[test]
    fn drag_starts_past_threshold_and_ends_on_release() {
        let mut c = DragController::with_threshold(5);
        let start = point(10, 10);
        let out = run(
            &mut c,
            &[
                press(start),
                moved(point(12, 12)),
                moved(point(20, 10)),
                moved(point(25, 8)),
                release(point(25, 8), 1),
            ],
        );

        assert_eq!(
            out,
            vec![
                ControllerEvent::DragStarted { start },
                ControllerEvent::DragUpdated {
                    start,
                    offset: point(10, 0)
                },
                ControllerEvent::DragUpdated {
                    start,
                    offset: point(15, -2)
                },
                ControllerEvent::DragEnded {
                    start,
                    offset: point(15, -2)
                },
            ]
        );
        assert!(!c.is_dragging());
    }

    #[test]
    fn an_outline_drag_moves_once_on_release() {
        let mut c = DragController::with_threshold(0);
        let start = point(10, 10);

        c.set_drawing_mode(DrawingMode::Outline);

        let out = run(
            &mut c,
            &[
                press(start),
                moved(point(20, 10)),
                moved(point(30, 15)),
                release(point(30, 15), 1),
            ],
        );

        assert_eq!(
            out,
            vec![
                ControllerEvent::DragStarted { start },
                ControllerEvent::DragOutline {
                    start,
                    offset: point(10, 0)
                },
                ControllerEvent::DragOutline {
                    start,
                    offset: point(20, 5)
                },
                ControllerEvent::DragUpdated {
                    start,
                    offset: point(20, 5)
                },
                ControllerEvent::DragEnded {
                    start,
                    offset: point(20, 5)
                },
            ]
        );
        assert_eq!(c.drag_mode(), DrawingMode::Outline);
    }

    #[test]
    fn a_drag_finishes_in_the_mode_it_started_in() {
        let mut c = DragController::with_threshold(0);
        let start = point(0, 0);

        c.handle(ID, &press(start), &mut Vec::new());
        // The application switches to outline mid-drag.
        c.set_drawing_mode(DrawingMode::Outline);

        let out = run(&mut c, &[moved(point(5, 0)), release(point(5, 0), 1)]);

        assert!(
            out.iter()
                .all(|e| !matches!(e, ControllerEvent::DragOutline { .. }))
        );
        assert_eq!(c.drag_mode(), DrawingMode::Live);

        // The next drag uses the new mode.
        let out = run(&mut c, &[press(start), moved(point(5, 0))]);

        assert!(matches!(out[1], ControllerEvent::DragOutline { .. }));
    }

    #[test]
    fn controllers_pass_the_mode_on() {
        let mut list = Controllers::default();

        list.push(Box::new(DragController::with_threshold(0)));
        list.push(Box::new(ClickController::new()));
        list.set_drawing_mode(DrawingMode::Outline);

        let out = list.feed(ID, &press(point(0, 0)));

        assert_eq!(out, vec![ControllerEvent::ClickPressed]);
        assert!(matches!(
            list.feed(ID, &moved(point(3, 0)))[1],
            ControllerEvent::DragOutline { .. }
        ));
    }

    #[test]
    fn drag_below_threshold_reports_nothing() {
        let mut c = DragController::new();
        let out = run(
            &mut c,
            &[
                press(point(0, 0)),
                moved(point(1, 1)),
                release(point(1, 1), 1),
            ],
        );

        assert!(out.is_empty());
    }

    #[test]
    fn drag_needs_a_press_first() {
        let mut c = DragController::with_threshold(0);

        assert!(run(&mut c, &[moved(point(50, 50))]).is_empty());
    }

    #[test]
    fn drag_with_zero_threshold_starts_on_first_movement_only() {
        let mut c = DragController::with_threshold(0);
        let out = run(
            &mut c,
            &[press(point(0, 0)), moved(point(0, 0)), moved(point(1, 0))],
        );

        assert_eq!(out.len(), 2);
        assert!(matches!(out[0], ControllerEvent::DragStarted { .. }));
    }

    #[test]
    fn scroll_reports_delta_even_for_bubbled_events() {
        let mut c = ScrollController::new();
        let out = run(
            &mut c,
            &[Event::Scrolled {
                id: ID + 5,
                delta: point(0, -3),
                precise: Vector::new(0.0, -3.25),
            }],
        );

        assert_eq!(
            out,
            vec![ControllerEvent::Scrolled {
                delta: point(0, -3),
                precise: Vector::new(0.0, -3.25),
            }]
        );
    }

    #[test]
    fn hover_reports_enter_and_exit_once() {
        let mut c = HoverController::new();
        let out = run(
            &mut c,
            &[
                Event::PointerEntered { id: ID },
                Event::PointerEntered { id: ID },
                Event::PointerExited { id: ID },
                Event::PointerExited { id: ID },
            ],
        );

        assert_eq!(
            out,
            vec![ControllerEvent::HoverEntered, ControllerEvent::HoverExited]
        );
    }

    fn tick(ms: u64) -> Event {
        Event::Tick {
            elapsed: Duration::from_millis(ms),
        }
    }

    #[test]
    fn long_press_fires_once_after_the_delay() {
        let mut c = LongPressController::with_delay(Duration::from_millis(300));
        let out = run(
            &mut c,
            &[press(point(3, 4)), tick(200), tick(100), tick(100)],
        );

        assert_eq!(
            out,
            vec![ControllerEvent::LongPressed {
                position: point(3, 4)
            }]
        );
    }

    #[test]
    fn long_press_is_cancelled_by_release_or_movement() {
        let delay = Duration::from_millis(100);
        let mut released = LongPressController::with_delay(delay);
        let mut wandered = LongPressController::with_delay(delay);

        assert!(
            run(
                &mut released,
                &[press(point(0, 0)), release(point(0, 0), 1), tick(500)]
            )
            .is_empty()
        );
        assert!(
            run(
                &mut wandered,
                &[press(point(0, 0)), moved(point(40, 0)), tick(500)]
            )
            .is_empty()
        );
        assert!(run(&mut LongPressController::new(), &[tick(5000)]).is_empty());
    }

    #[test]
    fn long_press_allows_small_movement() {
        let mut c = LongPressController::with_delay(Duration::from_millis(100));
        let out = run(&mut c, &[press(point(0, 0)), moved(point(2, 2)), tick(100)]);

        assert_eq!(out.len(), 1);
    }

    #[test]
    fn long_press_can_fire_again_on_the_next_press() {
        let mut c = LongPressController::with_delay(Duration::from_millis(10));
        let out = run(
            &mut c,
            &[
                press(point(0, 0)),
                tick(10),
                release(point(0, 0), 1),
                press(point(0, 0)),
                tick(10),
            ],
        );

        assert_eq!(out.len(), 2);
    }

    #[test]
    fn key_reports_all_keys_or_only_the_chosen_ones() {
        let down = |key| Event::KeyPressed {
            id: ID,
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        };
        let up = Event::KeyReleased {
            id: ID,
            key: Key::Return,
            modifiers: Modifiers::empty(),
        };

        assert_eq!(
            run(&mut KeyController::new(), &[down(Key::Char('a'))]).len(),
            1
        );

        let mut only_return = KeyController::for_keys(&[Key::Return]);
        let out = run(
            &mut only_return,
            &[down(Key::Char('a')), down(Key::Return), up],
        );

        assert_eq!(out.len(), 2);
        assert!(matches!(
            out[1],
            ControllerEvent::KeyReleased {
                key: Key::Return,
                ..
            }
        ));
    }

    #[test]
    fn controllers_feed_in_order_and_report_masks() {
        let mut list = Controllers::default();

        assert!(list.is_empty());

        list.push(Box::new(HoverController::new()));
        list.push(Box::new(ClickController::new()));

        assert_eq!(list.len(), 2);
        assert_eq!(
            list.feed(ID, &Event::PointerEntered { id: ID }),
            vec![ControllerEvent::HoverEntered]
        );
        assert!(
            LongPressController::new()
                .event_mask()
                .contains(EventMask::TIMER)
        );
        assert_eq!(ScrollController::new().event_mask(), EventMask::SCROLL);
    }
}
