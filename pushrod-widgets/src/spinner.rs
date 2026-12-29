// Spinner Widget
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

//! # Spinner
//!
//! A small, display-only busy indicator for waits of unknown length: a ring of segments with one
//! dark segment, trailed by lighter ones, that runs around the ring.  It is square, small enough
//! to sit next to a label or inside a button.
//!
//! * [`Spinner::start`] and [`Spinner::stop`] control it.  A stopped spinner draws its ring
//!   still, or nothing at all with [`Spinner::set_hide_when_stopped`].
//! * It animates only while it is running, visible (not hidden), and drawn live.  A spinner that
//!   is stopped, hidden, or in *outline* mode asks for no ticks, so an idle application stays
//!   idle.
//! * In *outline* mode, a static hourglass takes the place of the ring.  The spinner follows
//!   the engine's [drawing mode](pushrod::drawing_mode), unless it has one of its own
//!   ([`Spinner::set_outline_mode`], or [`Widget::set_drawing_mode`]).  When the engine
//!   switches back to live, a running spinner turns again by itself.
//!
//! The animation is driven by the core's animation ticks (`Event::Tick`), so it needs no timer
//! from the application.  The widget cannot start its own animation: after adding a running
//! spinner, or after calling [`Spinner::start`] or showing a hidden one, ask for the first tick
//! with `engine.widgets().request_animation(id)` (or `ctx.request_animation()` from inside event
//! handling).  The spinner keeps requesting ticks by itself while it animates.
//!
//! The spinner emits no events and takes no input.

use crate::theme::theme;
use pushrod::accessibility::{AccessInfo, Role};
use pushrod::color::Color;
use pushrod::drawing_mode::{DrawingMode, DrawingModeState};
use pushrod::error::Result;
use pushrod::event::{EngineEvent, Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{point, size};
use pushrod::paint::{self, Painter};
use pushrod::properties::{Property, core_properties, expect_bool, set_core_property, track};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetCore};
use std::f64::consts::TAU;
use std::time::Duration;

/// How long the highlighted segment takes to go once around the ring.
pub const REVOLUTION: Duration = Duration::from_millis(1200);

/// The number of segments in the ring.
const SEGMENTS: usize = 12;

/// The side of the default spinner, in pixels.
const DEFAULT_SIZE: u32 = 16;

/// The colors of the segments behind the highlighted one, nearest first; every segment further
/// back is [`FAINT`].
const TRAIL: [Color; 3] = [
    Color::RGB(64, 64, 64),
    Color::RGB(128, 128, 128),
    Color::RGB(176, 176, 176),
];

/// The color of a segment far behind the highlighted one.
const FAINT: Color = Color::RGB(208, 208, 208);

/// A busy spinner.
///
/// See the [module documentation](self) for its behavior.
///
/// # Examples
///
/// ```rust
/// use pushrod_widgets::spinner::Spinner;
///
/// let mut busy = Spinner::new().at(10, 10).size(16).running(true);
/// assert!(busy.is_running());
///
/// busy.stop();
/// assert!(!busy.is_running());
/// ```
#[derive(Debug)]
pub struct Spinner {
    core: WidgetCore,
    running: bool,
    hide_when_stopped: bool,
    phase: Duration,
    /// The engine's drawing mode, as last told; see [`Widget::drawing_mode_changed`].
    engine_mode: DrawingModeState,
}

impl Widget for Spinner {
    /// Returns the spinner's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the spinner's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::bool("running", self.running));
        list.push(Property::bool("hide_when_stopped", self.hide_when_stopped));
        list.push(Property::bool("outline", self.is_outline_mode()));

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
    /// property, it is read only, or the value is the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "running" => {
                let b = expect_bool(name, value)?;

                track(self, |w| w.set_running(b))
            }
            "hide_when_stopped" => {
                let b = expect_bool(name, value)?;

                track(self, |w| w.set_hide_when_stopped(b))
            }
            "outline" => {
                let b = expect_bool(name, value)?;

                track(self, |w| w.set_outline_mode(b))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A progress indicator with no value; it is busy only while the spinner is running.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::ProgressIndicator)
    }

    /// Draws the ring of segments, or the hourglass in outline mode.  A stopped spinner that
    /// hides when stopped draws only its background.
    ///
    /// Colors set with [`Widget::set_style`] for the current state override the background and
    /// the highlighted segment (foreground).
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the spinner.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();
        let ink = style.foreground.unwrap_or(theme().text);

        paint::fill(p, style.background.unwrap_or(self.get_color()));

        if !self.running && self.hide_when_stopped {
            return;
        }

        if self.draws_outline() {
            self.paint_hourglass(p, ink);
        } else {
            self.paint_ring(p, ink);
        }
    }

    /// Advances the ring on each `Tick` and asks for the next one, while it animates.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the spinner.
    /// * `ctx` - The context used to request the next animation tick.
    ///
    /// # Returns
    ///
    /// Always [`Propagation::Continue`]; the spinner handles nothing else.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::Tick { elapsed } if self.is_animating() => {
                self.advance(*elapsed);
                ctx.request_animation();
            }
            // Back to live: a running spinner turns again.
            Event::Engine(EngineEvent::DrawingModeChanged { .. }) if self.is_animating() => {
                ctx.request_animation();
            }
            // A spinner with its own Auto mode gets no event when frames turn fast again, so it
            // keeps ticking while it shows the hourglass.
            Event::Tick { .. }
                if self.running
                    && !self.is_hidden()
                    && self.drawing_mode() == Some(DrawingMode::Auto) =>
            {
                ctx.request_animation();
            }
            _ => {}
        }

        Propagation::Continue
    }

    /// Notes the engine's drawing mode and repaints, since the look depends on it.
    ///
    /// # Arguments
    ///
    /// * `state` - The engine's setting and whether frames are slow.
    fn drawing_mode_changed(&mut self, state: DrawingModeState) {
        if self.engine_mode != state {
            self.engine_mode = state;
            self.set_invalidated(true);
        }
    }
}

impl Default for Spinner {
    /// Creates a stopped spinner; see [`Spinner::new`].
    ///
    /// # Returns
    ///
    /// The new `Spinner`.
    fn default() -> Self {
        Self::new()
    }
}

impl Spinner {
    /// Creates a stopped spinner, 16 pixels square, at the upper left-hand corner of its parent.
    ///
    /// It has the `TIMER` event mask so it can animate, and the `ENGINE` mask so it hears when
    /// the drawing mode changes; it takes no pointer or keyboard input.
    ///
    /// # Returns
    ///
    /// The new `Spinner`.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(DEFAULT_SIZE, DEFAULT_SIZE));

        core.set_event_mask(EventMask::TIMER | EventMask::ENGINE);

        Self {
            core,
            running: false,
            hide_when_stopped: false,
            phase: Duration::ZERO,
            engine_mode: DrawingModeState::default(),
        }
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
    /// The spinner, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the side of the spinner, which is square.
    ///
    /// # Arguments
    ///
    /// * `side` - Width and height in pixels.
    ///
    /// # Returns
    ///
    /// The spinner, for chaining.
    #[must_use]
    pub fn size(mut self, side: u32) -> Self {
        self.set_size(size(side, side));
        self
    }

    /// Starts the spinner running or stopped.
    ///
    /// # Arguments
    ///
    /// * `running` - `true` to start it.
    ///
    /// # Returns
    ///
    /// The spinner, for chaining.
    #[must_use]
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// Makes the spinner draw nothing while it is stopped.
    ///
    /// # Arguments
    ///
    /// * `hide` - `true` to draw nothing while stopped.
    ///
    /// # Returns
    ///
    /// The spinner, for chaining.
    #[must_use]
    pub fn hide_when_stopped(mut self, hide: bool) -> Self {
        self.hide_when_stopped = hide;
        self
    }

    /// Starts the spinner and invalidates the widget.
    ///
    /// This does not start the animation by itself: request a tick (see the
    /// [module documentation](self)).
    pub fn start(&mut self) {
        self.set_running(true);
    }

    /// Stops the spinner and invalidates the widget.  It asks for no more ticks.
    pub fn stop(&mut self) {
        self.set_running(false);
    }

    /// Starts or stops the spinner, and invalidates the widget when that changes it.
    ///
    /// # Arguments
    ///
    /// * `running` - `true` to start, `false` to stop.
    pub fn set_running(&mut self, running: bool) {
        if self.running != running {
            self.running = running;
            self.phase = Duration::ZERO;
            self.set_invalidated(true);
        }
    }

    /// Returns whether the spinner is running.
    ///
    /// # Returns
    ///
    /// `true` after [`Spinner::start`], `false` after [`Spinner::stop`].
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Chooses whether a stopped spinner draws nothing, and invalidates the widget.
    ///
    /// # Arguments
    ///
    /// * `hide` - `true` to draw nothing while stopped, `false` to draw the still ring.
    pub fn set_hide_when_stopped(&mut self, hide: bool) {
        if self.hide_when_stopped != hide {
            self.hide_when_stopped = hide;
            self.set_invalidated(true);
        }
    }

    /// Returns whether a stopped spinner draws nothing.
    ///
    /// # Returns
    ///
    /// `true` when it hides while stopped.
    pub fn hides_when_stopped(&self) -> bool {
        self.hide_when_stopped
    }

    /// Switches outline drawing mode.  In outline mode the spinner draws a static hourglass and
    /// stops requesting animation ticks.  Invalidates the widget.
    ///
    /// This is the spinner's own [drawing mode](pushrod::drawing_mode): `true` sets it to
    /// [`DrawingMode::Outline`], and `false` removes it, so the spinner follows the engine's
    /// mode again.
    ///
    /// # Arguments
    ///
    /// * `outline` - `true` for the static look, `false` to follow the engine.
    pub fn set_outline_mode(&mut self, outline: bool) {
        self.set_drawing_mode(outline.then_some(DrawingMode::Outline));
        self.set_invalidated(true);
    }

    /// Returns whether the spinner has outline mode of its own
    /// ([`Spinner::set_outline_mode`]).  It is also drawn as an hourglass while it follows an
    /// engine in outline mode; see [`Spinner::is_animating`].
    ///
    /// # Returns
    ///
    /// `true` when its own drawing mode is [`DrawingMode::Outline`].
    pub fn is_outline_mode(&self) -> bool {
        self.drawing_mode() == Some(DrawingMode::Outline)
    }

    /// Returns whether the spinner is animating: running, visible, and not drawn in outline
    /// mode (its own or the engine's).
    ///
    /// # Returns
    ///
    /// `true` while it wants ticks.
    pub fn is_animating(&self) -> bool {
        self.running && !self.is_hidden() && !self.draws_outline()
    }

    /// Returns whether the spinner is drawn as the static hourglass: the drawing mode in
    /// effect, the spinner's own or the engine's, is outline.
    fn draws_outline(&self) -> bool {
        self.engine_mode
            .effective_for(self.drawing_mode())
            .is_outline()
    }

    /// Moves the ring on by `elapsed` and invalidates the widget.  The position wraps after one
    /// [`REVOLUTION`].
    fn advance(&mut self, elapsed: Duration) {
        let total = self.phase.as_nanos() + elapsed.as_nanos();

        self.phase = Duration::from_nanos((total % REVOLUTION.as_nanos()) as u64);
        self.set_invalidated(true);
    }

    /// The index of the highlighted segment, counted clockwise from the top.
    fn head(&self) -> usize {
        let step = REVOLUTION.as_nanos() / SEGMENTS as u128;

        ((self.phase.as_nanos() / step) as usize).min(SEGMENTS - 1)
    }

    /// The color of segment `index`, given the highlighted one: `ink` for the head, then the
    /// trail, then faint.  A stopped spinner has all segments faint.
    fn segment_color(&self, index: usize, ink: Color) -> Color {
        if !self.running {
            return FAINT;
        }

        let age = (self.head() + SEGMENTS - index) % SEGMENTS;

        match age {
            0 => ink,
            n if n <= TRAIL.len() => TRAIL[n - 1],
            _ => FAINT,
        }
    }

    /// Draws the ring: each segment a two-pixel-wide line pointing at the center.
    fn paint_ring(&self, p: &mut dyn Painter, ink: Color) {
        let bounds = self.get_size();
        let side = bounds.w.min(bounds.h) as f64;
        let center = side / 2.0;
        let outer = center - 1.0;
        let inner = (outer * 0.5).max(1.0);

        for index in 0..SEGMENTS {
            let angle = TAU * index as f64 / SEGMENTS as f64;
            let (sin, cos) = angle.sin_cos();
            let color = self.segment_color(index, ink);
            let at = |radius: f64, dx: i32| {
                point(
                    (center + sin * radius).round() as i32 + dx,
                    (center - cos * radius).round() as i32,
                )
            };

            p.line(at(inner, 0), at(outer, 0), color);
            p.line(at(inner, 1), at(outer, 1), color);
        }
    }

    /// Draws the static hourglass: a bar at the top and bottom, and two triangles meeting at
    /// the neck.
    fn paint_hourglass(&self, p: &mut dyn Painter, ink: Color) {
        use pushrod::geometry::Rect;

        let bounds = self.get_size();
        let side = bounds.w.min(bounds.h) as i32;
        let bar = 2;

        if side < 2 * bar + 2 {
            return;
        }

        let center = (side as f64 - 1.0) / 2.0;
        let span = center - bar as f64;

        p.fill_rect(Rect::new(0, 0, side as u32, bar as u32), ink);
        p.fill_rect(Rect::new(0, side - bar, side as u32, bar as u32), ink);

        for y in bar..side - bar {
            let reach = ((y as f64 - center).abs() / span).min(1.0);
            let width = ((side as f64 - 2.0) * reach).round().max(1.0) as i32;
            let x = (side - width) / 2;

            p.fill_rect(Rect::new(x, y, width as u32, 1), ink);
        }
    }
}
