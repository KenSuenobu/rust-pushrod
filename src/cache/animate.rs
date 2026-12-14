// Animation in the widget tree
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

//! Running animations against the `Widget`s in the cache: starting them from a property's
//! current value, setting the property each frame, and finishing, cancelling, or dropping them.
//! The timing and easing live in [`animation`](crate::animation).

use super::WidgetCache;
use crate::animation::{Animation, AnimationId, AnimationRequest, Easing};
use crate::error::{Error, Result};
use crate::event::{EngineEvent, Event};
use crate::registry::PropertyValue;
use crate::widget::WidgetId;
use std::time::{Duration, Instant};

impl WidgetCache {
    /// Animates a property of a `Widget`: changes it from its current value to `to` over
    /// `duration`, along `easing`.  Each frame sets the property (which invalidates only that
    /// `Widget`); a running animation of the same property of the same `Widget` is cancelled
    /// first, and the new one starts from wherever it had reached.  Queues
    /// [`EngineEvent::AnimationStarted`].  With reduced motion on, or a zero duration, the
    /// property is set to `to` at once and [`EngineEvent::AnimationFinished`] follows.  See
    /// [`animation`](crate::animation).
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget` to animate.
    /// * `property` - An `Int` or `Float` property, such as `x`, `y`, `width`, or `height`.
    ///   `Int` values are rounded to whole numbers each frame.
    /// * `to` - The value to arrive at.
    /// * `duration` - How long it takes.
    /// * `easing` - The curve it follows.
    ///
    /// # Returns
    ///
    /// The animation's handle, for [`WidgetCache::cancel_animation`].
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if the `Widget` does not exist or was removed;
    /// [`Error::Property`] if it has no such property, the property is not an `Int` or `Float`,
    /// or `to` is not a finite number.
    pub fn animate(
        &mut self,
        id: WidgetId,
        property: &str,
        to: f64,
        duration: Duration,
        easing: Easing,
    ) -> Result<AnimationId> {
        let widget = self.get(id).ok_or(Error::UnknownWidget { id })?;
        let current = widget
            .properties()
            .into_iter()
            .find(|p| p.name == property)
            .ok_or_else(|| Error::property(property, "the widget has no such property"))?;
        let (from, whole) = match current.value {
            PropertyValue::Int(value) => (value as f64, true),
            PropertyValue::Float(value) => (value, false),
            _ => {
                return Err(Error::property(
                    property,
                    "only Int and Float properties can be animated",
                ));
            }
        };

        if !to.is_finite() {
            return Err(Error::property(
                property,
                "the target must be a finite number",
            ));
        }

        let (animation, replaced) = self
            .animations
            .add(id, property, from, to, whole, duration, easing);

        if let Some(old) = replaced {
            self.queue_finished(&old, true);
        }

        self.queue_event(Event::Engine(EngineEvent::AnimationStarted {
            animation,
            id,
            property: property.to_string(),
        }));

        if (self.animations.reduced_motion() || duration.is_zero())
            && let Some(running) = self.animations.remove(animation)
        {
            self.complete(running);
        }

        Ok(animation)
    }

    /// Stops an animation where it is: the property keeps the value the last frame gave it.
    /// Queues [`EngineEvent::AnimationFinished`] with `cancelled: true`.
    ///
    /// # Arguments
    ///
    /// * `animation` - The animation to stop.
    ///
    /// # Returns
    ///
    /// `true` if it was running; `false` if it had already finished or been cancelled.
    pub fn cancel_animation(&mut self, animation: AnimationId) -> bool {
        match self.animations.remove(animation) {
            Some(running) => {
                self.queue_finished(&running, true);
                true
            }
            None => false,
        }
    }

    /// Returns whether an animation is still running.
    ///
    /// # Arguments
    ///
    /// * `animation` - The animation.
    ///
    /// # Returns
    ///
    /// `true` until it finishes or is cancelled.
    pub fn is_animation_running(&self, animation: AnimationId) -> bool {
        self.animations.contains(animation)
    }

    /// Returns whether any animation is running.  While one is, the run loop draws frames
    /// instead of sleeping.
    ///
    /// # Returns
    ///
    /// `true` while at least one animation runs.
    pub fn is_animating(&self) -> bool {
        self.animations.is_running()
    }

    /// Returns whether motion is reduced: every animation finishes at once.
    ///
    /// # Returns
    ///
    /// `true` when reduced motion is on; `false` by default.
    pub fn reduced_motion(&self) -> bool {
        self.animations.reduced_motion()
    }

    /// Turns reduced motion on or off.  Turning it on finishes every running animation at once:
    /// each property jumps to its target and [`EngineEvent::AnimationFinished`] is queued.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to make animations finish at once.
    pub fn set_reduced_motion(&mut self, on: bool) {
        self.animations.set_reduced_motion(on);

        if on {
            for running in self.animations.take_all() {
                self.complete(running);
            }
        }
    }

    /// Starts the animations `Widget`s asked for with
    /// [`EventCtx::animate`](crate::event::EventCtx::animate).  A request that fails is logged
    /// and dropped.
    ///
    /// # Arguments
    ///
    /// * `requests` - The requests, in the order they were made.
    pub(crate) fn start_requested_animations(&mut self, requests: Vec<AnimationRequest>) {
        for request in requests {
            if let Err(error) = self.animate(
                request.widget,
                &request.property,
                request.to,
                request.duration,
                request.easing,
            ) {
                log::warn!("[WidgetCache::animate] Animation not started: {error}");
            }
        }
    }

    /// Advances every running animation to `now`: sets each property to its next value,
    /// finishes the animations that arrived, and drops those whose `Widget` was removed (as
    /// cancelled).  The engine calls this once per frame.
    ///
    /// # Arguments
    ///
    /// * `now` - The frame's time.  The first frame an animation sees starts its clock.
    pub(crate) fn step_animations(&mut self, now: Instant) {
        if !self.animations.is_running() {
            return;
        }

        let mut kept = Vec::new();

        for mut running in self.animations.take_all() {
            let (value, arrived) = running.sample(now);
            let Some(widget) = self.get_mut(running.widget) else {
                // The `Widget` was removed: the animation stops with it.
                self.queue_finished(&running, true);
                continue;
            };

            if let Err(error) = widget.set_property(&running.property, &value) {
                log::warn!("[WidgetCache::step_animations] Animation stopped: {error}");
                self.queue_finished(&running, true);
            } else if arrived {
                self.queue_finished(&running, false);
            } else {
                kept.push(running);
            }
        }

        self.animations.restore(kept);
    }

    /// Finishes an animation at once: sets the property to the target and queues
    /// [`EngineEvent::AnimationFinished`].  An animation whose `Widget` is gone, or whose
    /// property refuses the value, finishes as cancelled.
    ///
    /// # Arguments
    ///
    /// * `running` - The animation, already taken out of the schedule.
    fn complete(&mut self, running: Animation) {
        let applied = self
            .get_mut(running.widget)
            .map(|widget| widget.set_property(&running.property, &running.target()));

        match applied {
            Some(Ok(_)) => self.queue_finished(&running, false),
            Some(Err(error)) => {
                log::warn!("[WidgetCache::animate] Animation stopped: {error}");
                self.queue_finished(&running, true);
            }
            None => self.queue_finished(&running, true),
        }
    }

    /// Queues [`EngineEvent::AnimationFinished`] for an animation.
    ///
    /// # Arguments
    ///
    /// * `running` - The animation.
    /// * `cancelled` - Whether it stopped before its target.
    fn queue_finished(&mut self, running: &Animation, cancelled: bool) {
        self.queue_event(Event::Engine(EngineEvent::AnimationFinished {
            animation: running.id,
            id: running.widget,
            property: running.property.clone(),
            cancelled,
        }));
    }
}
