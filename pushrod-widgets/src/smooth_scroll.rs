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

//! Smooth and kinetic scrolling shared by the scrolling widgets (`Container`, `ListView`,
//! `TableView`): fractions of a scroll are kept until they add up to a whole step, and a
//! [`KineticScroller`] follows trackpad flicks and touch-screen drags.

use pushrod::event::{Event, EventCtx};
use pushrod::geometry::{Point, Vector};
use pushrod::input::gestures::{KineticScroller, KineticSettings};

/// A kinetic scroller and the fraction of a step not yet scrolled.
#[derive(Debug, Clone, Default)]
pub(crate) struct SmoothScroll {
    /// Follows flicks and drags, and coasts.
    kinetic: KineticScroller,
    /// The part of a step scrolled but not yet applied, in the widget's own units.
    remainder: Vector,
}

impl SmoothScroll {
    /// Returns how scrolling coasts.
    ///
    /// # Returns
    ///
    /// The settings.
    pub(crate) fn settings(&self) -> KineticSettings {
        self.kinetic.settings()
    }

    /// Changes how scrolling coasts.
    ///
    /// # Arguments
    ///
    /// * `settings` - The new settings.
    pub(crate) fn set_settings(&mut self, settings: KineticSettings) {
        self.kinetic.set_settings(settings);
    }

    /// Adds a fractional distance to the remainder and takes out the whole steps.
    ///
    /// # Arguments
    ///
    /// * `units` - The distance, in the widget's units (pixels or rows).
    ///
    /// # Returns
    ///
    /// The whole steps to scroll now; the fractions stay for the next call.
    pub(crate) fn take(&mut self, units: Vector) -> Point {
        let total = self.remainder + units;
        let whole = Vector::new(total.x.trunc(), total.y.trunc());

        self.remainder = total - whole;
        whole.round()
    }

    /// Records a wheel or trackpad scroll the widget is applying, for the flick speed.
    ///
    /// # Arguments
    ///
    /// * `pixels` - How far the offset moves, in pixels.
    pub(crate) fn scrolled(&mut self, pixels: Vector) {
        self.kinetic.scrolled(pixels);
    }

    /// Follows a touch or a tick: how far a finger dragged the content, or how far it coasts
    /// this frame.
    ///
    /// # Arguments
    ///
    /// * `event` - The event the widget received.
    /// * `ctx` - The context, for the reduced-motion setting.
    ///
    /// # Returns
    ///
    /// How far to scroll, in pixels of offset, or `None`.
    pub(crate) fn motion(&mut self, event: &Event, ctx: &EventCtx) -> Option<Vector> {
        match event {
            Event::Touch { .. } => self.kinetic.touch(event),
            Event::Tick { elapsed } => self.kinetic.tick(*elapsed, ctx.reduced_motion()),
            _ => None,
        }
    }

    /// Ends coasting and drops any fraction, when the content reached an end or the widget
    /// scrolled somewhere on its own.
    pub(crate) fn stop(&mut self) {
        self.kinetic.stop();
        self.remainder = Vector::ZERO;
    }

    /// Asks for the next frame's tick while the scroller is following a flick or coasting.
    ///
    /// # Arguments
    ///
    /// * `ctx` - The context to ask with.
    pub(crate) fn keep_ticking(&self, ctx: &mut EventCtx) {
        if self.kinetic.is_active() {
            ctx.request_animation();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pushrod::geometry::{point, vector};

    #[test]
    fn fractions_add_up_to_whole_steps() {
        let mut smooth = SmoothScroll::default();

        assert_eq!(smooth.take(vector(0.4, -0.75)), point(0, 0));
        assert_eq!(smooth.take(vector(0.4, -0.75)), point(0, -1));
        assert_eq!(smooth.take(vector(0.4, 2.0)), point(1, 1));

        smooth.stop();
        assert_eq!(smooth.take(vector(0.5, 0.5)), point(0, 0));
    }
}
