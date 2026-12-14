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

//! # Gestures
//!
//! Touch and trackpad gestures, recognized by Pushrod itself so they behave the same on every
//! platform:
//!
//! - [`GestureController`] is an input controller (see the [`controllers`](crate::controllers)
//!   module) any `Widget` can attach.  It watches [`Event::Touch`] and reports
//!   [`ControllerEvent::Pinch`], [`ControllerEvent::Rotate`], [`ControllerEvent::Pan`] (two
//!   fingers), [`ControllerEvent::LongPress`], and [`ControllerEvent::Swipe`].
//! - [`KineticScroller`] gives a scrolling `Widget` smooth (fractional) trackpad scrolling,
//!   one-finger touch scrolling, and coasting after a flick that slows down
//!   ([`KineticSettings`]).  Coasting stops while motion is reduced
//!   ([`EventCtx::reduced_motion`](crate::event::EventCtx::reduced_motion)).
//! - [`GestureRecording`] records touch and wheel input, saves it as text, and replays it into
//!   an [`Engine`] with no window, so a gesture can be tested headless.
//!
//! ```text
//!  backend ── InputEvent::Touch / Wheel ──> engine ── Event::Touch / Scrolled ──> Widget
//!                                                                                   │
//!                                        GestureController ──> Pinch, Rotate, Pan, ...
//!                                        KineticScroller   ──> how far to scroll each frame
//! ```
//!
//! ```rust
//! use pushrod::controllers::ControllerEvent;
//! use pushrod::event::{EventCtx, Propagation};
//! use pushrod::geometry::{point, size};
//! use pushrod::input::gestures::GestureController;
//! use pushrod::paint::{self, Painter};
//! use pushrod::widget::{Invalidation, Widget, WidgetCore};
//!
//! pub struct Zoomable {
//!     core: WidgetCore,
//!     zoom: f32,
//! }
//!
//! impl Zoomable {
//!     pub fn new() -> Self {
//!         let mut core = WidgetCore::new(point(0, 0), size(200, 200));
//!         core.add_controller(GestureController::new());
//!         Self { core, zoom: 1.0 }
//!     }
//! }
//!
//! impl Widget for Zoomable {
//!     fn core(&self) -> &WidgetCore { &self.core }
//!     fn core_mut(&mut self) -> &mut WidgetCore { &mut self.core }
//!     fn paint(&self, p: &mut dyn Painter) { paint::fill(p, self.get_color()); }
//!
//!     fn on_controller_event(&mut self, event: &ControllerEvent, _ctx: &mut EventCtx) -> Propagation {
//!         if let ControllerEvent::Pinch { scale, .. } = event {
//!             self.zoom = (self.zoom * scale).clamp(0.5, 8.0);
//!             self.invalidate(Invalidation::Paint);
//!             return Propagation::Stop;
//!         }
//!
//!         Propagation::Continue
//!     }
//! }
//! ```

use crate::controllers::{Controller, ControllerEvent, LongPressController};
use crate::engine::Engine;
use crate::error::{Error, Result};
use crate::event::{Event, EventMask};
use crate::geometry::{Point, Vector};
use crate::input::{InputEvent, TouchDevice, TouchPhase};
use crate::widget::WidgetId;
use std::collections::VecDeque;
use std::f32::consts::PI;
use std::time::{Duration, Instant};

/// How far, in pixels, a finger on a touch screen may wander and still be a tap or a long
/// press.  Past it, the finger is dragging.
pub const TAP_SLOP: u32 = 8;

/// How far back, in time, finger and wheel movement counts toward a flick's speed.
const VELOCITY_WINDOW: Duration = Duration::from_millis(100);

/// The shortest time span a speed is measured over, so movement that arrived within one frame
/// does not read as infinitely fast.
const MIN_VELOCITY_SPAN: Duration = Duration::from_millis(16);

/// How long the wheel must be quiet before a stream of trackpad scrolling counts as a flick
/// that ended.
const WHEEL_RELEASE_GAP: Duration = Duration::from_millis(60);

/// How many wheel movements a flick needs inside [`VELOCITY_WINDOW`]; one notch of a mouse
/// wheel never coasts.
const MIN_WHEEL_SAMPLES: usize = 3;

/// The slowest a finger may lift, in pixels per second, and still be a swipe.
const SWIPE_MIN_SPEED: f32 = 300.0;

/// The shortest distance, in pixels, a finger must travel to be a swipe.
const SWIPE_MIN_DISTANCE: f32 = 30.0;

/// The smallest change worth reporting as a pinch scale or a rotation.
const GESTURE_EPSILON: f32 = 1e-4;

/// The main direction a swipe moved in; see [`ControllerEvent::Swipe`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SwipeDirection {
    /// Toward the left edge.
    Left,
    /// Toward the right edge.
    Right,
    /// Toward the top edge.
    Up,
    /// Toward the bottom edge.
    Down,
}

impl SwipeDirection {
    /// Returns the main direction of a movement.
    ///
    /// # Arguments
    ///
    /// * `movement` - The movement, in window coordinates (`y` grows downward).
    ///
    /// # Returns
    ///
    /// The direction of the larger component; horizontal on a tie.
    pub fn of(movement: Vector) -> SwipeDirection {
        if movement.x.abs() >= movement.y.abs() {
            if movement.x < 0.0 {
                SwipeDirection::Left
            } else {
                SwipeDirection::Right
            }
        } else if movement.y < 0.0 {
            SwipeDirection::Up
        } else {
            SwipeDirection::Down
        }
    }
}

/// Recent movement, kept for a short time, from which a speed is measured.
#[derive(Debug, Default, Clone)]
struct VelocityTracker {
    /// Each movement and when it happened, oldest first.
    samples: VecDeque<(Duration, Vector)>,
}

impl VelocityTracker {
    /// Adds a movement.
    ///
    /// # Arguments
    ///
    /// * `now` - When it happened.
    /// * `movement` - How far it moved.
    fn push(&mut self, now: Duration, movement: Vector) {
        self.samples.push_back((now, movement));
        self.prune(now);
    }

    /// Forgets movement older than [`VELOCITY_WINDOW`].
    ///
    /// # Arguments
    ///
    /// * `now` - The current time.
    fn prune(&mut self, now: Duration) {
        while let Some((at, _)) = self.samples.front() {
            if now.saturating_sub(*at) > VELOCITY_WINDOW {
                self.samples.pop_front();
            } else {
                break;
            }
        }
    }

    /// Returns how many movements are kept.
    ///
    /// # Returns
    ///
    /// The count.
    fn len(&self) -> usize {
        self.samples.len()
    }

    /// Measures the speed of the movement kept.
    ///
    /// # Returns
    ///
    /// The total movement divided by the time it took (at least [`MIN_VELOCITY_SPAN`]), in units
    /// per second; zero with no movement.
    fn velocity(&self) -> Vector {
        let (Some((first, _)), Some((last, _))) = (self.samples.front(), self.samples.back())
        else {
            return Vector::ZERO;
        };
        let span = last.saturating_sub(*first).max(MIN_VELOCITY_SPAN);
        let total = self
            .samples
            .iter()
            .fold(Vector::ZERO, |sum, (_, movement)| sum + *movement);

        total * (1.0 / span.as_secs_f32())
    }

    /// Forgets every movement.
    fn clear(&mut self) {
        self.samples.clear();
    }
}

/// One finger the [`GestureController`] is following.
#[derive(Debug, Clone, Copy)]
struct Finger {
    /// The backend's number for the finger.
    id: u64,
    /// Where it touched down.
    start: Vector,
    /// Where it is now.
    position: Vector,
}

/// The distance, angle, and midpoint of the first two fingers.
#[derive(Debug, Clone, Copy)]
struct Pair {
    /// The distance between them.
    distance: f32,
    /// The angle of the line from the first to the second, in radians.
    angle: f32,
    /// The point midway between them.
    center: Vector,
}

impl Pair {
    /// Measures two fingers.
    ///
    /// # Arguments
    ///
    /// * `a` - The first finger's position.
    /// * `b` - The second finger's position.
    ///
    /// # Returns
    ///
    /// Their distance, angle, and midpoint.
    fn of(a: Vector, b: Vector) -> Pair {
        let d = b - a;

        Pair {
            distance: d.length(),
            angle: d.y.atan2(d.x),
            center: (a + b) * 0.5,
        }
    }
}

/// Recognizes touch and trackpad gestures: pinch, rotate, and pan with two fingers, and long
/// press and swipe with one finger on a touch screen.
///
/// Attach it with [`WidgetCore::add_controller`](crate::widget::WidgetCore::add_controller), and
/// read the results in [`Widget::on_controller_event`](crate::widget::Widget::on_controller_event).
/// It needs [`EventMask::TOUCH`] (for the fingers) and [`EventMask::TIMER`] (for the long press),
/// which it adds to the `Widget`'s mask.  While a finger is on a touch screen it asks for a tick
/// every frame.
///
/// Every report is a change since the previous report, so a `Widget` applies each one as it
/// arrives:
///
/// | Fingers | Movement | Report |
/// |---|---|---|
/// | 2 | Apart or together | [`ControllerEvent::Pinch`] with the scale and the midpoint |
/// | 2 | Around each other | [`ControllerEvent::Rotate`] with the angle |
/// | 2 | Together in one direction | [`ControllerEvent::Pan`] with the distance |
/// | 1 (touch screen) | Held still for the delay | [`ControllerEvent::LongPress`], once |
/// | 1 (touch screen) | Quick movement, then lifted | [`ControllerEvent::Swipe`] |
///
/// Once a second finger touches, the touch is a two-finger gesture until every finger lifts: no
/// long press or swipe follows.  Touches bubble, so a controller on a container also sees the
/// fingers on its children.
///
/// # Examples
///
/// ```rust
/// use pushrod::controllers::{Controller, ControllerEvent};
/// use pushrod::event::Event;
/// use pushrod::geometry::point;
/// use pushrod::input::{TouchDevice, TouchPhase};
/// use pushrod::input::gestures::GestureController;
///
/// let touch = |finger, phase, x| Event::Touch {
///     id: 1,
///     finger,
///     phase,
///     position: point(x, 100),
///     device: TouchDevice::Direct,
/// };
/// let mut pinch = GestureController::new();
/// let mut out = Vec::new();
///
/// pinch.handle(1, &touch(1, TouchPhase::Down, 90), &mut out);
/// pinch.handle(1, &touch(2, TouchPhase::Down, 110), &mut out);
/// pinch.handle(1, &touch(2, TouchPhase::Moved, 130), &mut out);
///
/// assert!(matches!(out[0], ControllerEvent::Pinch { scale, center }
///     if scale == 2.0 && center == point(110, 100)));
/// ```
#[derive(Debug)]
pub struct GestureController {
    /// How long one finger must be held still for a long press.
    long_press_delay: Duration,
    /// The fingers down, in the order they touched.
    fingers: Vec<Finger>,
    /// The device the fingers are on.
    device: TouchDevice,
    /// The time, advanced by ticks.
    clock: Duration,
    /// When the only finger touched down, while it may still be a long press or swipe.
    single_since: Option<Duration>,
    /// The single finger moved past [`TAP_SLOP`].
    single_moved: bool,
    /// The long press was reported for this touch.
    long_pressed: bool,
    /// A second finger touched during this touch.
    multi: bool,
    /// The first two fingers as last reported.
    pair: Option<Pair>,
    /// The single finger's recent movement, for the swipe speed.
    velocity: VelocityTracker,
}

impl GestureController {
    /// Creates a controller with the default long-press delay
    /// ([`LongPressController::DEFAULT_DELAY`]).
    ///
    /// # Returns
    ///
    /// The controller.
    pub fn new() -> Self {
        Self::with_long_press_delay(LongPressController::DEFAULT_DELAY)
    }

    /// Creates a controller with a long-press delay of your own.
    ///
    /// # Arguments
    ///
    /// * `delay` - How long one finger must be held still.
    ///
    /// # Returns
    ///
    /// The controller.
    pub fn with_long_press_delay(delay: Duration) -> Self {
        Self {
            long_press_delay: delay,
            fingers: Vec::new(),
            device: TouchDevice::Direct,
            clock: Duration::ZERO,
            single_since: None,
            single_moved: false,
            long_pressed: false,
            multi: false,
            pair: None,
            velocity: VelocityTracker::default(),
        }
    }

    /// Returns how many fingers are down.
    ///
    /// # Returns
    ///
    /// The count.
    pub fn fingers(&self) -> usize {
        self.fingers.len()
    }

    /// Measures the first two fingers, if two are down.
    ///
    /// # Returns
    ///
    /// Their distance, angle, and midpoint, or `None`.
    fn current_pair(&self) -> Option<Pair> {
        match self.fingers.as_slice() {
            [a, b, ..] => Some(Pair::of(a.position, b.position)),
            _ => None,
        }
    }

    /// Handles a finger touching down.
    ///
    /// # Arguments
    ///
    /// * `finger` - The finger.
    /// * `position` - Where it touched.
    fn finger_down(&mut self, finger: u64, position: Vector) {
        self.fingers.retain(|f| f.id != finger);
        self.fingers.push(Finger {
            id: finger,
            start: position,
            position,
        });

        if self.fingers.len() == 1 && !self.multi {
            self.single_since = Some(self.clock);
            self.single_moved = false;
            self.long_pressed = false;
            self.velocity.clear();
        } else {
            self.multi = true;
            self.single_since = None;
            self.pair = self.current_pair();
        }
    }

    /// Handles a finger moving, and reports what the movement means.
    ///
    /// # Arguments
    ///
    /// * `finger` - The finger.
    /// * `position` - Where it is now.
    /// * `out` - Where results are pushed.
    fn finger_moved(&mut self, finger: u64, position: Vector, out: &mut Vec<ControllerEvent>) {
        let Some(index) = self.fingers.iter().position(|f| f.id == finger) else {
            return;
        };
        let previous = self.fingers[index].position;

        self.fingers[index].position = position;

        if self.single_since.is_some() {
            self.velocity.push(self.clock, position - previous);

            if (position - self.fingers[index].start).length() > TAP_SLOP as f32 {
                self.single_moved = true;
            }

            return;
        }

        let (Some(before), Some(now)) = (self.pair, self.current_pair()) else {
            return;
        };

        if before.distance > 0.0 {
            let scale = now.distance / before.distance;

            if (scale - 1.0).abs() > GESTURE_EPSILON {
                out.push(ControllerEvent::Pinch {
                    scale,
                    center: now.center.round(),
                });
            }
        }

        let mut angle = now.angle - before.angle;

        if angle > PI {
            angle -= 2.0 * PI;
        } else if angle < -PI {
            angle += 2.0 * PI;
        }

        if angle.abs() > GESTURE_EPSILON {
            out.push(ControllerEvent::Rotate { angle });
        }

        let delta = now.center - before.center;

        if delta.length() > GESTURE_EPSILON {
            out.push(ControllerEvent::Pan { delta });
        }

        self.pair = Some(now);
    }

    /// Handles a finger lifting or being cancelled, and reports a swipe if it was one.
    ///
    /// # Arguments
    ///
    /// * `finger` - The finger.
    /// * `lifted` - `true` if it lifted, `false` if the system cancelled it.
    /// * `out` - Where results are pushed.
    fn finger_up(&mut self, finger: u64, lifted: bool, out: &mut Vec<ControllerEvent>) {
        let Some(index) = self.fingers.iter().position(|f| f.id == finger) else {
            return;
        };
        let gone = self.fingers.remove(index);

        if self.single_since.take().is_some() && lifted && self.device == TouchDevice::Direct {
            let velocity = self.velocity.velocity();
            let travelled = gone.position - gone.start;

            if velocity.length() >= SWIPE_MIN_SPEED && travelled.length() >= SWIPE_MIN_DISTANCE {
                out.push(ControllerEvent::Swipe {
                    direction: SwipeDirection::of(travelled),
                    velocity,
                });
            }
        }

        self.pair = self.current_pair();

        if self.fingers.is_empty() {
            self.multi = false;
            self.velocity.clear();
        }
    }

    /// Advances the clock, and reports a long press when one finger has been held long enough.
    ///
    /// # Arguments
    ///
    /// * `elapsed` - The time since the previous tick.
    /// * `out` - Where results are pushed.
    fn ticked(&mut self, elapsed: Duration, out: &mut Vec<ControllerEvent>) {
        self.clock += elapsed;
        self.velocity.prune(self.clock);

        let Some(since) = self.single_since else {
            return;
        };

        if self.single_moved || self.long_pressed || self.device != TouchDevice::Direct {
            return;
        }

        if self.clock.saturating_sub(since) >= self.long_press_delay
            && let Some(finger) = self.fingers.first()
        {
            self.long_pressed = true;
            out.push(ControllerEvent::LongPress {
                position: finger.position.round(),
            });
        }
    }
}

impl Default for GestureController {
    /// Creates the controller with its defaults.
    ///
    /// # Returns
    ///
    /// The controller.
    fn default() -> Self {
        Self::new()
    }
}

impl Controller for GestureController {
    /// Examines one event and reports any gesture.
    ///
    /// # Arguments
    ///
    /// * `_widget` - The ID of the owning `Widget` (touches bubble, so any target counts).
    /// * `event` - The event the `Widget` received.
    /// * `out` - Where results are pushed.
    fn handle(&mut self, _widget: WidgetId, event: &Event, out: &mut Vec<ControllerEvent>) {
        match event {
            Event::Touch {
                finger,
                phase,
                position,
                device,
                ..
            } => {
                let position = Vector::from(*position);

                self.device = *device;

                match phase {
                    TouchPhase::Down => self.finger_down(*finger, position),
                    TouchPhase::Moved => self.finger_moved(*finger, position, out),
                    TouchPhase::Up => self.finger_up(*finger, true, out),
                    TouchPhase::Cancelled => self.finger_up(*finger, false, out),
                }
            }
            Event::Tick { elapsed } => self.ticked(*elapsed, out),
            _ => {}
        }
    }

    /// Returns the event classes this controller needs.
    ///
    /// # Returns
    ///
    /// [`EventMask::TOUCH`] and [`EventMask::TIMER`].
    fn event_mask(&self) -> EventMask {
        EventMask::TOUCH | EventMask::TIMER
    }

    /// Asks for ticks while a finger is on a touch screen, to time the long press and the swipe
    /// speed.  Trackpad fingers, which often rest on the pad, need none: they only pinch, rotate,
    /// and pan.
    ///
    /// # Returns
    ///
    /// `true` while any finger is down on a touch screen.
    fn wants_ticks(&self) -> bool {
        !self.fingers.is_empty() && self.device == TouchDevice::Direct
    }
}

/// How a [`KineticScroller`] coasts after a flick.
///
/// # Examples
///
/// ```rust
/// use pushrod::input::gestures::KineticSettings;
///
/// let quick_stop = KineticSettings::new().with_deceleration(10.0);
///
/// assert!(quick_stop.enabled);
/// assert!(!KineticSettings::disabled().enabled);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct KineticSettings {
    /// Whether scrolling coasts after a flick at all.  Smooth scrolling still works without it.
    pub enabled: bool,
    /// How quickly coasting slows: each second the speed is multiplied by `e^-deceleration`, so
    /// higher values stop sooner.  The default, [`KineticSettings::DEFAULT_DECELERATION`], coasts
    /// for a little under a second.
    pub deceleration: f32,
    /// The speed, in pixels per second, below which coasting stops.
    pub min_speed: f32,
    /// The fastest coasting may start, in pixels per second.
    pub max_speed: f32,
}

impl KineticSettings {
    /// The default deceleration.
    pub const DEFAULT_DECELERATION: f32 = 4.0;
    /// The default speed below which coasting stops, in pixels per second.
    pub const DEFAULT_MIN_SPEED: f32 = 20.0;
    /// The default fastest coasting speed, in pixels per second.
    pub const DEFAULT_MAX_SPEED: f32 = 8000.0;

    /// Creates the default settings: coasting on, with the default deceleration.
    ///
    /// # Returns
    ///
    /// The settings.
    pub fn new() -> Self {
        Self {
            enabled: true,
            deceleration: Self::DEFAULT_DECELERATION,
            min_speed: Self::DEFAULT_MIN_SPEED,
            max_speed: Self::DEFAULT_MAX_SPEED,
        }
    }

    /// Creates settings with coasting off.
    ///
    /// # Returns
    ///
    /// The settings.
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            ..Self::new()
        }
    }

    /// Sets how quickly coasting slows.
    ///
    /// # Arguments
    ///
    /// * `deceleration` - See [`KineticSettings::deceleration`]; a value that is not a positive
    ///   finite number keeps the default.
    ///
    /// # Returns
    ///
    /// The settings.
    pub fn with_deceleration(mut self, deceleration: f32) -> Self {
        self.deceleration = if deceleration.is_finite() && deceleration > 0.0 {
            deceleration
        } else {
            Self::DEFAULT_DECELERATION
        };
        self
    }

    /// Turns coasting on or off.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `true` to coast after a flick.
    ///
    /// # Returns
    ///
    /// The settings.
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl Default for KineticSettings {
    /// Creates the default settings; see [`KineticSettings::new`].
    ///
    /// # Returns
    ///
    /// The settings.
    fn default() -> Self {
        Self::new()
    }
}

/// The finger a [`KineticScroller`] is following on a touch screen.
#[derive(Debug, Clone, Copy)]
struct Drag {
    /// The backend's number for the finger.
    finger: u64,
    /// Where it touched down.
    start: Vector,
    /// Where it was last.
    last: Vector,
    /// It moved past [`TAP_SLOP`], so it scrolls.
    scrolling: bool,
}

/// Smooth and kinetic scrolling for a scrolling `Widget`.
///
/// The scroller works in pixels of scroll offset: a positive `y` shows content further down.  A
/// `Widget` feeds it every scroll it applies, and every touch it receives, and applies what
/// [`KineticScroller::tick`] returns while the content coasts:
///
/// 1. On [`Event::Scrolled`], scroll by `precise` (converted to pixels) and call
///    [`KineticScroller::scrolled`] with the same distance.
/// 2. On [`Event::Touch`], scroll by what [`KineticScroller::touch`] returns: one finger on a
///    touch screen drags the content with it.
/// 3. While [`KineticScroller::is_active`], ask for a tick
///    ([`EventCtx::request_animation`](crate::event::EventCtx::request_animation)); on
///    [`Event::Tick`] scroll by what [`KineticScroller::tick`] returns.
///
/// When a stream of trackpad scrolling stops, or a finger lifts while moving, the content keeps
/// moving and slows down ([`KineticSettings`]).  It never coasts while motion is reduced, after
/// a single mouse-wheel notch, or with coasting off.  A new scroll, touch, or
/// [`KineticScroller::stop`] ends coasting at once.
///
/// # Examples
///
/// ```rust
/// use pushrod::geometry::vector;
/// use pushrod::input::gestures::{KineticScroller, KineticSettings};
/// use std::time::Duration;
///
/// let frame = Duration::from_millis(16);
/// let mut scroller = KineticScroller::new(KineticSettings::new());
///
/// // A quick trackpad flick: three movements, one per frame.
/// for _ in 0..3 {
///     scroller.scrolled(vector(0.0, 40.0));
///     scroller.tick(frame, false);
/// }
///
/// // The trackpad goes quiet: the content coasts on, slower each frame, then stops.
/// let mut coasted = 0.0;
///
/// while scroller.is_active() {
///     coasted += scroller.tick(frame, false).map_or(0.0, |d| d.y);
/// }
///
/// assert!(coasted > 100.0);
/// ```
#[derive(Debug, Clone)]
pub struct KineticScroller {
    /// How the content coasts.
    settings: KineticSettings,
    /// The time, advanced by ticks.
    clock: Duration,
    /// Recent scrolling, for the flick speed.
    velocity: VelocityTracker,
    /// When the wheel last scrolled, while a stream of wheel scrolling may still become a flick.
    last_wheel: Option<Duration>,
    /// The finger dragging the content.
    drag: Option<Drag>,
    /// How many fingers are on the touch screen.
    fingers: usize,
    /// The coasting speed, in pixels per second, while coasting.
    coasting: Option<Vector>,
}

impl KineticScroller {
    /// Creates a scroller.
    ///
    /// # Arguments
    ///
    /// * `settings` - How the content coasts.
    ///
    /// # Returns
    ///
    /// The scroller, at rest.
    pub fn new(settings: KineticSettings) -> Self {
        Self {
            settings,
            clock: Duration::ZERO,
            velocity: VelocityTracker::default(),
            last_wheel: None,
            drag: None,
            fingers: 0,
            coasting: None,
        }
    }

    /// Returns how the content coasts.
    ///
    /// # Returns
    ///
    /// The settings.
    pub fn settings(&self) -> KineticSettings {
        self.settings
    }

    /// Changes how the content coasts.  Turning coasting off stops it at once.
    ///
    /// # Arguments
    ///
    /// * `settings` - The new settings.
    pub fn set_settings(&mut self, settings: KineticSettings) {
        self.settings = settings;

        if !settings.enabled {
            self.coasting = None;
        }
    }

    /// Records a scroll the `Widget` applied for the wheel or trackpad, and ends any coasting.
    ///
    /// # Arguments
    ///
    /// * `delta` - How far the offset moved, in pixels.  A value that is not a finite number is
    ///   ignored.
    pub fn scrolled(&mut self, delta: Vector) {
        if !delta.is_finite() {
            return;
        }

        self.coasting = None;
        self.velocity.push(self.clock, delta);
        self.last_wheel = Some(self.clock);
    }

    /// Follows a finger on a touch screen.  One finger drags the content with it once it moves
    /// past [`TAP_SLOP`]; when it lifts while moving, the content coasts.  A second finger ends
    /// the drag (it is a pinch or pan for a [`GestureController`]).  Trackpad touches are
    /// ignored: the system scrolls with the wheel for those.
    ///
    /// # Arguments
    ///
    /// * `event` - The event the `Widget` received; anything but [`Event::Touch`] is ignored.
    ///
    /// # Returns
    ///
    /// How far to scroll the offset, in pixels, or `None` when the content does not move.
    pub fn touch(&mut self, event: &Event) -> Option<Vector> {
        let Event::Touch {
            finger,
            phase,
            position,
            device: TouchDevice::Direct,
            ..
        } = event
        else {
            return None;
        };
        let position = Vector::from(*position);

        match phase {
            TouchPhase::Down => {
                self.fingers += 1;
                self.coasting = None;
                self.last_wheel = None;
                self.velocity.clear();
                self.drag = (self.fingers == 1).then_some(Drag {
                    finger: *finger,
                    start: position,
                    last: position,
                    scrolling: false,
                });
                None
            }
            TouchPhase::Moved => {
                let drag = self.drag.as_mut().filter(|d| d.finger == *finger)?;

                if !drag.scrolling {
                    if (position - drag.start).length() <= TAP_SLOP as f32 {
                        return None;
                    }

                    drag.scrolling = true;
                }

                // The content follows the finger, so the offset moves the other way.
                let delta = drag.last - position;

                drag.last = position;
                self.velocity.push(self.clock, delta);
                Some(delta)
            }
            TouchPhase::Up | TouchPhase::Cancelled => {
                self.fingers = self.fingers.saturating_sub(1);

                if let Some(drag) = self.drag.filter(|d| d.finger == *finger) {
                    self.drag = None;

                    if drag.scrolling && *phase == TouchPhase::Up {
                        self.release(1);
                    }
                }

                None
            }
        }
    }

    /// Starts coasting at the speed of the recent movement, if it was a flick.
    ///
    /// # Arguments
    ///
    /// * `min_samples` - How many recent movements a flick needs.
    fn release(&mut self, min_samples: usize) {
        self.last_wheel = None;

        let samples = self.velocity.len();
        let mut speed = self.velocity.velocity();

        self.velocity.clear();

        if !self.settings.enabled || samples < min_samples {
            return;
        }

        let length = speed.length();

        if length > self.settings.max_speed && length > 0.0 {
            speed = speed * (self.settings.max_speed / length);
        }

        if speed.length() >= self.settings.min_speed {
            self.coasting = Some(speed);
        }
    }

    /// Advances the scroller by one frame.
    ///
    /// # Arguments
    ///
    /// * `elapsed` - The time since the previous tick.
    /// * `reduced_motion` - Whether motion is reduced
    ///   ([`EventCtx::reduced_motion`](crate::event::EventCtx::reduced_motion)); coasting stops
    ///   at once while it is.
    ///
    /// # Returns
    ///
    /// How far to scroll the offset this frame, in pixels, while coasting; `None` otherwise.
    pub fn tick(&mut self, elapsed: Duration, reduced_motion: bool) -> Option<Vector> {
        self.clock += elapsed;

        if let Some(last) = self.last_wheel
            && self.drag.is_none()
            && self.clock.saturating_sub(last) >= WHEEL_RELEASE_GAP
        {
            self.release(MIN_WHEEL_SAMPLES);
        }

        self.velocity.prune(self.clock);

        if reduced_motion || !self.settings.enabled {
            self.coasting = None;
        }

        let speed = self.coasting?;
        let seconds = elapsed.as_secs_f32();
        let slowed = speed * (-self.settings.deceleration * seconds).exp();

        self.coasting = (slowed.length() >= self.settings.min_speed).then_some(slowed);

        Some(speed * seconds)
    }

    /// Ends coasting and forgets recent movement, as when the `Widget` scrolls to a new place on
    /// its own.
    pub fn stop(&mut self) {
        self.coasting = None;
        self.last_wheel = None;
        self.velocity.clear();
    }

    /// Returns whether the content is coasting.
    ///
    /// # Returns
    ///
    /// `true` while it coasts.
    pub fn is_coasting(&self) -> bool {
        self.coasting.is_some()
    }

    /// Returns whether the scroller needs ticks: while it coasts, while a stream of trackpad
    /// scrolling may still become a flick, and while a finger drags the content.
    ///
    /// # Returns
    ///
    /// `true` while the `Widget` should ask for the next frame's tick.
    pub fn is_active(&self) -> bool {
        self.coasting.is_some() || self.last_wheel.is_some() || self.drag.is_some()
    }
}

impl Default for KineticScroller {
    /// Creates a scroller with the default settings.
    ///
    /// # Returns
    ///
    /// The scroller.
    fn default() -> Self {
        Self::new(KineticSettings::new())
    }
}

/// One step of a [`GestureRecording`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum RecordedStep {
    /// An input event, delivered as the backend would.
    Input(InputEvent),
    /// Time passing: the engine advances its clock (and delivers a tick) by this much.
    Wait(Duration),
}

/// Touch, wheel, and pointer input with its timing, recorded or scripted, saved as text, and
/// replayed into an [`Engine`] with no window, so a gesture is tested headless the same way every
/// time.
///
/// Record a real session with [`GestureRecording::record`] and [`GestureRecording::wait`], or
/// script one with [`GestureRecording::pinch`], [`GestureRecording::flick`], and
/// [`GestureRecording::trackpad_flick`].  [`GestureRecording::to_text`] and
/// [`GestureRecording::parse`] save and load it, one step per line:
///
/// ```text
/// # pushrod gesture recording 1
/// move 100 120
/// wheel 0 -1 0 -1.25
/// touch 1 down 100 120 direct
/// wait 16
/// ```
///
/// # Examples
///
/// ```rust
/// use pushrod::engine::Engine;
/// use pushrod::geometry::{point, size};
/// use pushrod::input::gestures::GestureRecording;
/// use std::time::{Duration, Instant};
///
/// let pinch = GestureRecording::pinch(point(100, 100), 40, 120, 6, Duration::from_millis(16));
/// let saved = pinch.to_text();
///
/// assert_eq!(GestureRecording::parse(&saved).unwrap(), pinch);
///
/// let mut engine: Engine = Engine::new(size(200, 200), 60);
/// let end = pinch.replay(&mut engine, &mut (), Instant::now());
/// let _ = end;
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GestureRecording {
    /// The steps, in order.
    steps: Vec<RecordedStep>,
}

/// The first line of a saved recording.
const RECORDING_HEADER: &str = "# pushrod gesture recording 1";

impl GestureRecording {
    /// Creates an empty recording.
    ///
    /// # Returns
    ///
    /// The recording.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the steps, in order.
    ///
    /// # Returns
    ///
    /// The steps.
    pub fn steps(&self) -> &[RecordedStep] {
        &self.steps
    }

    /// Records an input event if it belongs to a gesture: a touch, a wheel scroll, or pointer
    /// movement (which decides what the wheel scrolls).  Anything else is left out.
    ///
    /// # Arguments
    ///
    /// * `event` - The event, as the backend delivered it.
    ///
    /// # Returns
    ///
    /// `true` if it was recorded.
    pub fn record(&mut self, event: &InputEvent) -> bool {
        let keep = matches!(
            event,
            InputEvent::Touch { .. } | InputEvent::Wheel { .. } | InputEvent::MouseMove { .. }
        );

        if keep {
            self.steps.push(RecordedStep::Input(event.clone()));
        }

        keep
    }

    /// Records time passing.  Consecutive waits are joined.
    ///
    /// # Arguments
    ///
    /// * `duration` - How long.
    pub fn wait(&mut self, duration: Duration) {
        if let Some(RecordedStep::Wait(last)) = self.steps.last_mut() {
            *last += duration;
        } else {
            self.steps.push(RecordedStep::Wait(duration));
        }
    }

    /// Records one finger event.
    ///
    /// # Arguments
    ///
    /// * `finger` - The finger.
    /// * `phase` - Down, moved, up, or cancelled.
    /// * `position` - Where it is, in window coordinates.
    fn touch(&mut self, finger: u64, phase: TouchPhase, position: Vector) {
        self.record(&InputEvent::Touch {
            finger,
            phase,
            position: position.round(),
            device: TouchDevice::Direct,
        });
    }

    /// Scripts a two-finger pinch on a touch screen: two fingers on a horizontal line through
    /// `center`, moving from one distance apart to another, one step per frame.
    ///
    /// # Arguments
    ///
    /// * `center` - The point midway between the fingers.
    /// * `from` - How far apart the fingers start, in pixels.
    /// * `to` - How far apart they end; larger than `from` spreads (zooms in).
    /// * `steps` - How many movements (at least one).
    /// * `frame` - The time between movements.
    ///
    /// # Returns
    ///
    /// The recording.
    pub fn pinch(center: Point, from: u32, to: u32, steps: u32, frame: Duration) -> Self {
        let mut recording = Self::new();
        let center = Vector::from(center);
        let steps = steps.max(1);
        let at = |distance: f32| {
            let half = Vector::new(distance / 2.0, 0.0);

            (center - half, center + half)
        };
        let (a, b) = at(from as f32);

        recording.touch(1, TouchPhase::Down, a);
        recording.touch(2, TouchPhase::Down, b);

        let (mut a, mut b) = (a, b);

        for step in 1..=steps {
            let distance = from as f32 + (to as f32 - from as f32) * step as f32 / steps as f32;

            (a, b) = at(distance);
            recording.wait(frame);
            recording.touch(1, TouchPhase::Moved, a);
            recording.touch(2, TouchPhase::Moved, b);
        }

        recording.wait(frame);
        recording.touch(1, TouchPhase::Up, a);
        recording.touch(2, TouchPhase::Up, b);
        recording
    }

    /// Scripts a one-finger flick on a touch screen: the finger touches `start`, moves by
    /// `distance` in equal steps, one per frame, and lifts while still moving.
    ///
    /// # Arguments
    ///
    /// * `start` - Where the finger touches down.
    /// * `distance` - How far it moves in all.
    /// * `steps` - How many movements (at least one).
    /// * `frame` - The time between movements.
    ///
    /// # Returns
    ///
    /// The recording.
    pub fn flick(start: Point, distance: Point, steps: u32, frame: Duration) -> Self {
        let mut recording = Self::new();
        let start = Vector::from(start);
        let distance = Vector::from(distance);
        let steps = steps.max(1);
        let mut position = start;

        recording.touch(1, TouchPhase::Down, start);

        for step in 1..=steps {
            position = start + distance * (step as f32 / steps as f32);
            recording.wait(frame);
            recording.touch(1, TouchPhase::Moved, position);
        }

        recording.touch(1, TouchPhase::Up, position);
        recording
    }

    /// Scripts a two-finger trackpad flick: the pointer moves to `position`, then the wheel
    /// scrolls by `step` once per frame, `count` times, with fractions kept.
    ///
    /// # Arguments
    ///
    /// * `position` - Where the pointer is, in window coordinates.
    /// * `step` - How far each scroll moves, in wheel steps (negative `y` scrolls down).
    /// * `count` - How many scrolls.
    /// * `frame` - The time between scrolls.
    ///
    /// # Returns
    ///
    /// The recording.
    pub fn trackpad_flick(position: Point, step: Vector, count: u32, frame: Duration) -> Self {
        let mut recording = Self::new();

        recording.record(&InputEvent::MouseMove { position });

        for _ in 0..count {
            recording.record(&InputEvent::precise_wheel(step));
            recording.wait(frame);
        }

        recording
    }

    /// Writes the recording as text, one step per line (see [`GestureRecording`]).
    ///
    /// # Returns
    ///
    /// The text; [`GestureRecording::parse`] reads it back exactly.
    pub fn to_text(&self) -> String {
        let mut text = String::from(RECORDING_HEADER);

        text.push('\n');

        for step in &self.steps {
            let line = match step {
                RecordedStep::Wait(duration) => format!("wait {}", duration.as_millis()),
                RecordedStep::Input(InputEvent::MouseMove { position }) => {
                    format!("move {} {}", position.x, position.y)
                }
                RecordedStep::Input(InputEvent::Wheel { delta, precise }) => {
                    format!("wheel {} {} {} {}", delta.x, delta.y, precise.x, precise.y)
                }
                RecordedStep::Input(InputEvent::Touch {
                    finger,
                    phase,
                    position,
                    device,
                }) => format!(
                    "touch {finger} {} {} {} {}",
                    phase_name(*phase),
                    position.x,
                    position.y,
                    device_name(*device)
                ),
                // `record` keeps nothing else.
                RecordedStep::Input(_) => continue,
            };

            text.push_str(&line);
            text.push('\n');
        }

        text
    }

    /// Reads a recording written by [`GestureRecording::to_text`].  Blank lines and lines
    /// starting with `#` are skipped.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// The recording.
    ///
    /// # Errors
    ///
    /// [`Error::Recording`] naming the first line that is not a known step or has a bad number.
    pub fn parse(text: &str) -> Result<Self> {
        let mut recording = Self::new();

        for (index, line) in text.lines().enumerate() {
            let line = line.trim();

            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            let number = index + 1;
            let words: Vec<&str> = line.split_whitespace().collect();
            let step = parse_step(&words).map_err(|message| Error::recording(number, message))?;

            recording.steps.push(step);
        }

        Ok(recording)
    }

    /// Replays the recording into an engine: each input event is dispatched
    /// ([`Engine::dispatch`]), and each wait advances the engine's clock ([`Engine::advance`]),
    /// which delivers the ticks gestures and coasting need.
    ///
    /// # Arguments
    ///
    /// * `engine` - The engine, usually with no window.
    /// * `state` - The application state passed to the callbacks.
    /// * `start` - The time the recording starts at.
    ///
    /// # Returns
    ///
    /// The time the recording ended at, to keep advancing the clock from (for example, to let
    /// a flick finish coasting).
    pub fn replay<S>(&self, engine: &mut Engine<S>, state: &mut S, start: Instant) -> Instant {
        let mut now = start;

        engine.advance(now, state);

        for step in &self.steps {
            match step {
                RecordedStep::Input(event) => engine.dispatch(event.clone(), state),
                RecordedStep::Wait(duration) => {
                    now += *duration;
                    engine.advance(now, state);
                }
            }
        }

        now
    }
}

/// Names a touch phase in a saved recording.
///
/// # Arguments
///
/// * `phase` - The phase.
///
/// # Returns
///
/// `down`, `moved`, `up`, or `cancelled`.
fn phase_name(phase: TouchPhase) -> &'static str {
    match phase {
        TouchPhase::Down => "down",
        TouchPhase::Moved => "moved",
        TouchPhase::Up => "up",
        TouchPhase::Cancelled => "cancelled",
    }
}

/// Names a touch device in a saved recording.
///
/// # Arguments
///
/// * `device` - The device.
///
/// # Returns
///
/// `direct` or `indirect`.
fn device_name(device: TouchDevice) -> &'static str {
    match device {
        TouchDevice::Direct => "direct",
        TouchDevice::Indirect => "indirect",
    }
}

/// Reads one number from a saved recording.
///
/// # Arguments
///
/// * `word` - The word, or `None` when the line ended early.
///
/// # Returns
///
/// The number.
///
/// # Errors
///
/// A message when the word is missing or not a number of that type.
fn number<T: std::str::FromStr>(word: Option<&&str>) -> std::result::Result<T, String> {
    let word = word.ok_or("the line ends too soon")?;

    word.parse()
        .map_err(|_| format!("\"{word}\" is not a number"))
}

/// Reads one step of a saved recording.
///
/// # Arguments
///
/// * `words` - The line, split at white space; never empty.
///
/// # Returns
///
/// The step.
///
/// # Errors
///
/// A message saying what is wrong with the line.
fn parse_step(words: &[&str]) -> std::result::Result<RecordedStep, String> {
    let expect = |count: usize| {
        if words.len() == count {
            Ok(())
        } else {
            Err(format!(
                "\"{}\" takes {} values, not {}",
                words[0],
                count - 1,
                words.len() - 1
            ))
        }
    };

    let event = match words[0] {
        "wait" => {
            expect(2)?;
            return Ok(RecordedStep::Wait(Duration::from_millis(number(
                words.get(1),
            )?)));
        }
        "move" => {
            expect(3)?;
            InputEvent::MouseMove {
                position: Point::new(number(words.get(1))?, number(words.get(2))?),
            }
        }
        "wheel" => {
            expect(5)?;
            InputEvent::Wheel {
                delta: Point::new(number(words.get(1))?, number(words.get(2))?),
                precise: Vector::new(number(words.get(3))?, number(words.get(4))?),
            }
        }
        "touch" => {
            expect(6)?;

            let phase = match words[2] {
                "down" => TouchPhase::Down,
                "moved" => TouchPhase::Moved,
                "up" => TouchPhase::Up,
                "cancelled" => TouchPhase::Cancelled,
                other => return Err(format!("\"{other}\" is not a touch phase")),
            };
            let device = match words[5] {
                "direct" => TouchDevice::Direct,
                "indirect" => TouchDevice::Indirect,
                other => return Err(format!("\"{other}\" is not a touch device")),
            };

            InputEvent::Touch {
                finger: number(words.get(1))?,
                phase,
                position: Point::new(number(words.get(3))?, number(words.get(4))?),
                device,
            }
        }
        other => return Err(format!("\"{other}\" is not a recording step")),
    };

    Ok(RecordedStep::Input(event))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{point, vector};

    const FRAME: Duration = Duration::from_millis(16);

    fn touch(finger: u64, phase: TouchPhase, x: i32, y: i32) -> Event {
        Event::Touch {
            id: 1,
            finger,
            phase,
            position: point(x, y),
            device: TouchDevice::Direct,
        }
    }

    fn feed(controller: &mut GestureController, events: &[Event]) -> Vec<ControllerEvent> {
        let mut out = Vec::new();

        for event in events {
            controller.handle(1, event, &mut out);
        }

        out
    }

    fn tick() -> Event {
        Event::Tick { elapsed: FRAME }
    }

    #[test]
    fn spreading_two_fingers_pinches_around_their_midpoint() {
        let mut c = GestureController::new();
        let out = feed(
            &mut c,
            &[
                touch(1, TouchPhase::Down, 80, 50),
                touch(2, TouchPhase::Down, 120, 50),
                touch(1, TouchPhase::Moved, 60, 50),
                touch(2, TouchPhase::Moved, 140, 50),
            ],
        );

        assert_eq!(
            out,
            vec![
                ControllerEvent::Pinch {
                    scale: 60.0 / 40.0,
                    center: point(90, 50)
                },
                ControllerEvent::Pan {
                    delta: vector(-10.0, 0.0)
                },
                ControllerEvent::Pinch {
                    scale: 80.0 / 60.0,
                    center: point(100, 50)
                },
                ControllerEvent::Pan {
                    delta: vector(10.0, 0.0)
                },
            ]
        );
    }

    #[test]
    fn turning_two_fingers_rotates_and_moving_them_together_pans() {
        let mut c = GestureController::new();
        let out = feed(
            &mut c,
            &[
                touch(1, TouchPhase::Down, 0, 0),
                touch(2, TouchPhase::Down, 100, 0),
                touch(2, TouchPhase::Moved, 0, 100),
            ],
        );

        assert!(out.iter().any(|e| matches!(e,
            ControllerEvent::Rotate { angle } if (angle - PI / 2.0).abs() < 1e-4)));

        let out = feed(
            &mut c,
            &[
                touch(1, TouchPhase::Moved, 0, 20),
                touch(2, TouchPhase::Moved, 0, 120),
            ],
        );

        let panned = out.iter().fold(Vector::ZERO, |sum, e| match e {
            ControllerEvent::Pan { delta } => sum + *delta,
            _ => sum,
        });

        assert_eq!(panned, vector(0.0, 20.0));
    }

    #[test]
    fn rotation_across_the_half_turn_is_the_short_way_round() {
        let mut c = GestureController::new();
        let out = feed(
            &mut c,
            &[
                touch(1, TouchPhase::Down, 0, 0),
                touch(2, TouchPhase::Down, -100, 1),
                touch(2, TouchPhase::Moved, -100, -1),
            ],
        );
        let angle = out
            .iter()
            .find_map(|e| match e {
                ControllerEvent::Rotate { angle } => Some(*angle),
                _ => None,
            })
            .unwrap();

        assert!(angle.abs() < 0.1, "{angle}");
    }

    #[test]
    fn a_finger_held_still_long_presses_once() {
        let mut c = GestureController::with_long_press_delay(Duration::from_millis(48));

        assert!(feed(&mut c, &[touch(1, TouchPhase::Down, 10, 10)]).is_empty());
        assert!(c.wants_ticks());
        assert!(feed(&mut c, &[tick(), tick()]).is_empty());
        assert_eq!(
            feed(&mut c, &[touch(1, TouchPhase::Moved, 12, 11), tick()]),
            vec![ControllerEvent::LongPress {
                position: point(12, 11)
            }]
        );
        assert!(feed(&mut c, &[tick(), tick()]).is_empty());

        feed(&mut c, &[touch(1, TouchPhase::Up, 12, 11)]);
        assert!(!c.wants_ticks());
    }

    #[test]
    fn moving_or_a_second_finger_cancels_the_long_press() {
        let mut c = GestureController::with_long_press_delay(Duration::from_millis(32));
        let moved = feed(
            &mut c,
            &[
                touch(1, TouchPhase::Down, 10, 10),
                touch(1, TouchPhase::Moved, 40, 10),
                tick(),
                tick(),
                tick(),
                touch(1, TouchPhase::Up, 40, 10),
            ],
        );
        let second = feed(
            &mut c,
            &[
                touch(1, TouchPhase::Down, 10, 10),
                touch(2, TouchPhase::Down, 50, 10),
                tick(),
                tick(),
                tick(),
            ],
        );

        assert!(
            !moved
                .iter()
                .any(|e| matches!(e, ControllerEvent::LongPress { .. }))
        );
        assert!(second.is_empty());
    }

    #[test]
    fn a_quick_movement_that_lifts_is_a_swipe() {
        let mut c = GestureController::new();
        let mut events = vec![touch(1, TouchPhase::Down, 200, 100)];

        for step in 1..=4 {
            events.push(tick());
            events.push(touch(1, TouchPhase::Moved, 200 - step * 30, 100));
        }

        events.push(touch(1, TouchPhase::Up, 80, 100));

        let out = feed(&mut c, &events);

        assert!(matches!(out.as_slice(), [ControllerEvent::Swipe {
            direction: SwipeDirection::Left,
            velocity
        }] if velocity.x < -SWIPE_MIN_SPEED));
    }

    #[test]
    fn a_slow_drag_or_a_cancelled_finger_is_no_swipe() {
        let mut c = GestureController::new();
        let mut events = vec![touch(1, TouchPhase::Down, 0, 0)];

        for step in 1..=10 {
            events.extend([tick(), tick(), tick()]);
            events.push(touch(1, TouchPhase::Moved, 0, step * 4));
        }

        events.push(touch(1, TouchPhase::Up, 0, 40));
        assert!(feed(&mut c, &events).is_empty());

        let cancelled = feed(
            &mut c,
            &[
                touch(1, TouchPhase::Down, 0, 0),
                tick(),
                touch(1, TouchPhase::Moved, 0, 60),
                touch(1, TouchPhase::Cancelled, 0, 60),
            ],
        );

        assert!(cancelled.is_empty());
    }

    #[test]
    fn trackpad_fingers_pinch_but_never_swipe_or_long_press() {
        let pad = |finger, phase, x| Event::Touch {
            id: 1,
            finger,
            phase,
            position: point(x, 0),
            device: TouchDevice::Indirect,
        };
        let mut c = GestureController::with_long_press_delay(Duration::from_millis(16));
        let single = feed(
            &mut c,
            &[
                pad(1, TouchPhase::Down, 0),
                tick(),
                tick(),
                pad(1, TouchPhase::Moved, 100),
                pad(1, TouchPhase::Up, 100),
            ],
        );
        let pinch = feed(
            &mut c,
            &[
                pad(1, TouchPhase::Down, 0),
                pad(2, TouchPhase::Down, 10),
                pad(2, TouchPhase::Moved, 20),
            ],
        );

        assert!(single.is_empty());
        assert!(matches!(pinch[0], ControllerEvent::Pinch { scale, .. } if scale == 2.0));
        assert!(!c.wants_ticks());
    }

    #[test]
    fn unknown_fingers_and_other_events_are_ignored() {
        let mut c = GestureController::new();

        assert!(
            feed(
                &mut c,
                &[
                    touch(9, TouchPhase::Moved, 1, 1),
                    touch(9, TouchPhase::Up, 1, 1),
                    Event::CloseRequested,
                ]
            )
            .is_empty()
        );
        assert_eq!(c.fingers(), 0);
        assert_eq!(c.event_mask(), EventMask::TOUCH | EventMask::TIMER);
    }

    #[test]
    fn swipe_directions_follow_the_larger_component() {
        assert_eq!(SwipeDirection::of(vector(-5.0, 2.0)), SwipeDirection::Left);
        assert_eq!(SwipeDirection::of(vector(5.0, 5.0)), SwipeDirection::Right);
        assert_eq!(SwipeDirection::of(vector(1.0, -5.0)), SwipeDirection::Up);
        assert_eq!(SwipeDirection::of(vector(1.0, 5.0)), SwipeDirection::Down);
    }

    /// Ticks a scroller until it rests, returning the distance it coasted and the frames taken.
    fn coast(scroller: &mut KineticScroller) -> (Vector, usize) {
        let mut total = Vector::ZERO;
        let mut frames = 0;

        while scroller.is_active() && frames < 10_000 {
            total += scroller.tick(FRAME, false).unwrap_or_default();
            frames += 1;
        }

        (total, frames)
    }

    fn flick(scroller: &mut KineticScroller, step: f32) {
        for _ in 0..4 {
            scroller.scrolled(vector(0.0, step));
            scroller.tick(FRAME, false);
        }
    }

    #[test]
    fn a_trackpad_flick_coasts_and_slows_down() {
        let mut scroller = KineticScroller::default();

        flick(&mut scroller, 30.0);

        let mut steps = Vec::new();

        while scroller.is_active() {
            if let Some(step) = scroller.tick(FRAME, false) {
                steps.push(step.y);
            }
        }

        assert!(steps.len() > 10, "{steps:?}");
        assert!(steps.windows(2).all(|w| w[1] < w[0]), "{steps:?}");
        assert!(steps.iter().all(|s| *s > 0.0));
    }

    #[test]
    fn higher_deceleration_stops_sooner() {
        let mut gentle = KineticScroller::new(KineticSettings::new().with_deceleration(2.0));
        let mut firm = KineticScroller::new(KineticSettings::new().with_deceleration(12.0));

        flick(&mut gentle, 30.0);
        flick(&mut firm, 30.0);

        let (gentle_distance, gentle_frames) = coast(&mut gentle);
        let (firm_distance, firm_frames) = coast(&mut firm);

        assert!(firm_frames < gentle_frames);
        assert!(firm_distance.y < gentle_distance.y);
    }

    #[test]
    fn reduced_motion_or_disabled_coasting_never_coasts() {
        let mut scroller = KineticScroller::default();

        flick(&mut scroller, 30.0);
        assert_eq!(scroller.tick(Duration::from_millis(80), true), None);
        assert!(!scroller.is_active());

        let mut off = KineticScroller::new(KineticSettings::disabled());

        flick(&mut off, 30.0);
        assert_eq!(coast(&mut off).0, Vector::ZERO);
    }

    #[test]
    fn reduced_motion_stops_coasting_already_under_way() {
        let mut scroller = KineticScroller::default();

        flick(&mut scroller, 30.0);
        scroller.tick(Duration::from_millis(80), false);
        assert!(scroller.is_coasting());
        assert_eq!(scroller.tick(FRAME, true), None);
        assert!(!scroller.is_active());
    }

    #[test]
    fn one_wheel_notch_never_coasts() {
        let mut scroller = KineticScroller::default();

        scroller.scrolled(vector(0.0, 120.0));

        assert_eq!(coast(&mut scroller).0, Vector::ZERO);
    }

    #[test]
    fn a_new_scroll_or_stop_ends_coasting() {
        let mut scroller = KineticScroller::default();

        flick(&mut scroller, 30.0);
        scroller.tick(Duration::from_millis(80), false);
        assert!(scroller.is_coasting());

        scroller.scrolled(vector(0.0, 1.0));
        assert!(!scroller.is_coasting());

        flick(&mut scroller, 30.0);
        scroller.tick(Duration::from_millis(80), false);
        scroller.stop();
        assert!(!scroller.is_active());
    }

    #[test]
    fn one_finger_drags_the_content_after_the_slop_and_coasts_when_flicked() {
        let mut scroller = KineticScroller::default();

        assert_eq!(scroller.touch(&touch(1, TouchPhase::Down, 50, 200)), None);
        assert_eq!(scroller.touch(&touch(1, TouchPhase::Moved, 50, 196)), None);
        assert_eq!(
            scroller.touch(&touch(1, TouchPhase::Moved, 50, 180)),
            Some(vector(0.0, 20.0))
        );

        for y in [150, 120, 90] {
            scroller.tick(FRAME, false);
            assert_eq!(
                scroller.touch(&touch(1, TouchPhase::Moved, 50, y)),
                Some(vector(0.0, 30.0))
            );
        }

        assert_eq!(scroller.touch(&touch(1, TouchPhase::Up, 50, 90)), None);
        assert!(scroller.is_coasting());
        assert!(coast(&mut scroller).0.y > 30.0);
    }

    #[test]
    fn a_tap_a_second_finger_or_a_trackpad_never_scrolls() {
        let mut scroller = KineticScroller::default();

        scroller.touch(&touch(1, TouchPhase::Down, 0, 0));
        scroller.touch(&touch(1, TouchPhase::Up, 0, 0));
        assert!(!scroller.is_active());

        scroller.touch(&touch(1, TouchPhase::Down, 0, 0));
        scroller.touch(&touch(2, TouchPhase::Down, 40, 0));
        assert_eq!(scroller.touch(&touch(1, TouchPhase::Moved, 0, 60)), None);
        scroller.touch(&touch(1, TouchPhase::Up, 0, 60));
        scroller.touch(&touch(2, TouchPhase::Up, 40, 0));

        let pad = Event::Touch {
            id: 1,
            finger: 3,
            phase: TouchPhase::Down,
            position: point(0, 0),
            device: TouchDevice::Indirect,
        };

        assert_eq!(scroller.touch(&pad), None);
        assert!(!scroller.is_active());
    }

    #[test]
    fn settings_reject_unusable_decelerations() {
        assert_eq!(
            KineticSettings::new().with_deceleration(-1.0).deceleration,
            KineticSettings::DEFAULT_DECELERATION
        );
        assert_eq!(
            KineticSettings::new()
                .with_deceleration(f32::NAN)
                .deceleration,
            KineticSettings::DEFAULT_DECELERATION
        );
        assert!(!KineticSettings::new().with_enabled(false).enabled);

        let mut scroller = KineticScroller::default();

        flick(&mut scroller, 30.0);
        scroller.tick(Duration::from_millis(80), false);
        scroller.set_settings(KineticSettings::disabled());
        assert!(!scroller.is_coasting());
        scroller.scrolled(vector(f32::NAN, 0.0));
    }

    #[test]
    fn recordings_round_trip_through_text() {
        let mut recording = GestureRecording::pinch(point(50, 60), 20, 80, 3, FRAME);

        recording.wait(FRAME);
        recording.record(&InputEvent::precise_wheel(vector(0.25, -1.5)));
        recording.record(&InputEvent::Touch {
            finger: 4,
            phase: TouchPhase::Cancelled,
            position: point(-1, 2),
            device: TouchDevice::Indirect,
        });
        assert!(!recording.record(&InputEvent::Quit));

        let text = recording.to_text();

        assert!(text.starts_with(RECORDING_HEADER));
        assert_eq!(GestureRecording::parse(&text).unwrap(), recording);
    }

    #[test]
    fn consecutive_waits_are_joined() {
        let mut recording = GestureRecording::new();

        recording.wait(FRAME);
        recording.wait(FRAME);

        assert_eq!(
            recording.steps(),
            &[RecordedStep::Wait(Duration::from_millis(32))]
        );
    }

    #[test]
    fn bad_recording_lines_are_named() {
        let cases = [
            ("jump 1 2", 1, "\"jump\" is not a recording step"),
            ("\n\nwait x", 3, "\"x\" is not a number"),
            ("move 1", 1, "\"move\" takes 2 values, not 1"),
            (
                "touch 1 hover 0 0 direct",
                1,
                "\"hover\" is not a touch phase",
            ),
            ("touch 1 up 0 0 pen", 1, "\"pen\" is not a touch device"),
        ];

        for (text, line, message) in cases {
            assert_eq!(
                GestureRecording::parse(text),
                Err(Error::recording(line, message)),
                "{text}"
            );
        }
    }

    #[test]
    fn scripted_gestures_have_the_expected_shape() {
        let flick = GestureRecording::flick(point(10, 100), point(0, -90), 3, FRAME);
        let touches: Vec<_> = flick
            .steps()
            .iter()
            .filter_map(|s| match s {
                RecordedStep::Input(InputEvent::Touch {
                    phase, position, ..
                }) => Some((*phase, *position)),
                _ => None,
            })
            .collect();

        assert_eq!(
            touches,
            vec![
                (TouchPhase::Down, point(10, 100)),
                (TouchPhase::Moved, point(10, 70)),
                (TouchPhase::Moved, point(10, 40)),
                (TouchPhase::Moved, point(10, 10)),
                (TouchPhase::Up, point(10, 10)),
            ]
        );

        let pad = GestureRecording::trackpad_flick(point(5, 5), vector(0.0, -1.5), 2, FRAME);

        assert_eq!(pad.steps().len(), 5);
    }
}
