// Animation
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

//! # Animation
//!
//! Moves and resizes `Widget`s smoothly over time.  An animation changes one numeric property
//! (`x`, `y`, `width`, `height`, or any `Int` or `Float` property a widget lists; see
//! [`properties`](crate::properties)) from its current value to a target, over a duration, along
//! an [`Easing`] curve.  Each frame the engine sets the property to the next value, which
//! invalidates only the animated `Widget`.  When no animation is running the run loop can sleep
//! again.
//!
//! Start one with [`Ui::animate`](crate::engine::Ui::animate) from a callback,
//! [`Engine::animate`](crate::engine::Engine::animate), or
//! [`EventCtx::animate`](crate::event::EventCtx::animate) from inside a `Widget`.  The returned
//! [`AnimationId`] cancels it with `cancel_animation`; a cancelled animation stops where it is.
//! Starting a new animation of the same property of the same `Widget` cancels the running one,
//! and the new one starts from wherever the old one had reached.
//!
//! Following the [design philosophy](https://pushrod.nobudata.com/docs/design-philosophy), only
//! position and size are animated: there are no fades, because translucency is not allowed.
//! Animations are short: [`DEFAULT_DURATION`] is 180 milliseconds.
//!
//! **Reduced motion.** [`Engine::set_reduced_motion`](crate::engine::Engine::set_reduced_motion)
//! makes every animation finish at once: the property jumps to its target, and the events are
//! still sent.
//!
//! **Events.** Starting emits
//! [`EngineEvent::AnimationStarted`](crate::event::EngineEvent::AnimationStarted); reaching the
//! target, being cancelled, or losing its `Widget` emits
//! [`EngineEvent::AnimationFinished`](crate::event::EngineEvent::AnimationFinished).
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Running: animate (AnimationStarted)
//!     Running --> Running: each frame sets the property
//!     Running --> [*]: target reached (AnimationFinished, cancelled false)
//!     Running --> [*]: cancel_animation, replaced, or Widget removed (AnimationFinished, cancelled true)
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::animation::Easing;
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod::root_widget::RootWidget;
//! use std::time::{Duration, Instant};
//!
//! let mut engine: Engine = Engine::new(size(400, 300), 30);
//! let panel = engine.add_widget(RootWidget::new(size(100, 50)));
//!
//! engine
//!     .animate(panel, "width", 300.0, Duration::from_millis(180), Easing::EaseOut)
//!     .unwrap();
//!
//! // The first frame starts the clock; 180 ms later the width has arrived.
//! let start = Instant::now();
//!
//! engine.advance(start, &mut ());
//! engine.advance(start + Duration::from_millis(180), &mut ());
//!
//! assert_eq!(engine.widgets().get(panel).unwrap().get_size().w, 300);
//! assert!(!engine.widgets().is_animating());
//! ```

use crate::registry::PropertyValue;
use crate::widget::WidgetId;
use std::time::{Duration, Instant};

/// How long an animation takes unless told otherwise: 180 milliseconds.  Pushrod's animations
/// are short, so they show where something went without making anyone wait.
pub const DEFAULT_DURATION: Duration = Duration::from_millis(180);

/// How an animation's progress is spread over its duration.
///
/// The curves are cubic: `EaseOut` starts fast and slows down as it arrives, which suits
/// something opening; `EaseIn` starts slowly and speeds up; `EaseInOut` does both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Easing {
    /// The same speed from start to finish.
    Linear,
    /// Starts slowly, then speeds up.
    EaseIn,
    /// Starts fast, then slows down as it arrives.  The default.
    #[default]
    EaseOut,
    /// Starts slowly, speeds up, and slows down again.
    EaseInOut,
}

impl Easing {
    /// Maps a linear progress to the eased progress.
    ///
    /// # Arguments
    ///
    /// * `t` - How far through the duration the animation is, from `0.0` to `1.0`; values
    ///   outside that range are clamped.
    ///
    /// # Returns
    ///
    /// How far from the start value to the target the property is, from `0.0` to `1.0`.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::animation::Easing;
    ///
    /// assert_eq!(Easing::Linear.apply(0.5), 0.5);
    /// assert!(Easing::EaseOut.apply(0.5) > 0.5);
    /// assert!(Easing::EaseIn.apply(0.5) < 0.5);
    /// assert_eq!(Easing::EaseInOut.apply(1.0), 1.0);
    /// ```
    pub fn apply(self, t: f64) -> f64 {
        let t = if t.is_nan() { 1.0 } else { t.clamp(0.0, 1.0) };

        match self {
            Easing::Linear => t,
            Easing::EaseIn => t * t * t,
            Easing::EaseOut => 1.0 - (1.0 - t).powi(3),
            Easing::EaseInOut => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                }
            }
        }
    }
}

/// A handle identifying one animation, returned by `animate`.
///
/// IDs are unique within an `Engine` and are never reused.  Pass one to
/// [`Ui::cancel_animation`](crate::engine::Ui::cancel_animation) to stop the animation where it
/// is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AnimationId(pub u64);

/// An animation a `Widget` asked for with [`EventCtx::animate`](crate::event::EventCtx::animate),
/// started by the cache when the event handling ends.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AnimationRequest {
    /// The `Widget` to animate.
    pub(crate) widget: WidgetId,
    /// The property to change.
    pub(crate) property: String,
    /// The value to arrive at.
    pub(crate) to: f64,
    /// How long it takes.
    pub(crate) duration: Duration,
    /// The curve it follows.
    pub(crate) easing: Easing,
}

/// One running animation.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Animation {
    /// The animation's handle.
    pub(crate) id: AnimationId,
    /// The `Widget` being animated.
    pub(crate) widget: WidgetId,
    /// The property being changed.
    pub(crate) property: String,
    /// The value it started from.
    from: f64,
    /// The value it arrives at.
    to: f64,
    /// Whether the property holds whole numbers (`Int`), so values are rounded.
    whole: bool,
    /// How long it takes.
    duration: Duration,
    /// The curve it follows.
    easing: Easing,
    /// When the first frame saw it; `None` until then.
    start: Option<Instant>,
}

impl Animation {
    /// Returns the property value for a number, rounded for whole-number properties.
    ///
    /// # Arguments
    ///
    /// * `value` - The number.
    ///
    /// # Returns
    ///
    /// An `Int` or `Float` property value.
    fn value_of(&self, value: f64) -> PropertyValue {
        if self.whole {
            PropertyValue::Int(value.round() as i64)
        } else {
            PropertyValue::Float(value)
        }
    }

    /// Returns the value the property arrives at.
    ///
    /// # Returns
    ///
    /// The target as a property value.
    pub(crate) fn target(&self) -> PropertyValue {
        self.value_of(self.to)
    }

    /// Works out the value for a frame at `now`.  The first frame starts the clock.
    ///
    /// # Arguments
    ///
    /// * `now` - The frame's time.
    ///
    /// # Returns
    ///
    /// The value to give the property, and whether the animation has arrived.
    pub(crate) fn sample(&mut self, now: Instant) -> (PropertyValue, bool) {
        let start = *self.start.get_or_insert(now);
        let elapsed = now.saturating_duration_since(start);

        if elapsed >= self.duration {
            return (self.target(), true);
        }

        let t = elapsed.as_secs_f64() / self.duration.as_secs_f64();
        let value = self.from + (self.to - self.from) * self.easing.apply(t);

        (self.value_of(value), false)
    }
}

/// The animations that are running, and whether motion is reduced.
#[derive(Debug, Default)]
pub(crate) struct AnimationSchedule {
    next_id: u64,
    running: Vec<Animation>,
    reduced_motion: bool,
}

impl AnimationSchedule {
    /// Adds an animation, replacing any running animation of the same property of the same
    /// `Widget`.
    ///
    /// # Arguments
    ///
    /// * `widget` - The `Widget` to animate.
    /// * `property` - The property to change.
    /// * `from` - Its current value.
    /// * `to` - The value to arrive at.
    /// * `whole` - Whether the property holds whole numbers.
    /// * `duration` - How long it takes.
    /// * `easing` - The curve it follows.
    ///
    /// # Returns
    ///
    /// The new animation's ID, and the animation it replaced, if any.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn add(
        &mut self,
        widget: WidgetId,
        property: &str,
        from: f64,
        to: f64,
        whole: bool,
        duration: Duration,
        easing: Easing,
    ) -> (AnimationId, Option<Animation>) {
        let replaced = self
            .running
            .iter()
            .position(|a| a.widget == widget && a.property == property)
            .map(|index| self.running.remove(index));
        let id = AnimationId(self.next_id);

        self.next_id += 1;
        self.running.push(Animation {
            id,
            widget,
            property: property.to_string(),
            from,
            to,
            whole,
            duration,
            easing,
            start: None,
        });

        (id, replaced)
    }

    /// Takes an animation out of the schedule.
    ///
    /// # Arguments
    ///
    /// * `id` - The animation.
    ///
    /// # Returns
    ///
    /// The animation, or `None` if it already finished or was cancelled.
    pub(crate) fn remove(&mut self, id: AnimationId) -> Option<Animation> {
        let index = self.running.iter().position(|a| a.id == id)?;

        Some(self.running.remove(index))
    }

    /// Takes every animation out of the schedule.
    ///
    /// # Returns
    ///
    /// The animations, oldest first.
    pub(crate) fn take_all(&mut self) -> Vec<Animation> {
        std::mem::take(&mut self.running)
    }

    /// Puts animations that are still running back, after a frame.
    ///
    /// # Arguments
    ///
    /// * `animations` - The animations, oldest first.
    pub(crate) fn restore(&mut self, mut animations: Vec<Animation>) {
        // Animations started while the frame ran come after the older ones.
        animations.append(&mut self.running);
        self.running = animations;
    }

    /// Returns whether an animation is still running.
    ///
    /// # Arguments
    ///
    /// * `id` - The animation.
    ///
    /// # Returns
    ///
    /// `true` while it runs.
    pub(crate) fn contains(&self, id: AnimationId) -> bool {
        self.running.iter().any(|a| a.id == id)
    }

    /// Returns whether any animation is running.
    ///
    /// # Returns
    ///
    /// `true` while at least one runs.
    pub(crate) fn is_running(&self) -> bool {
        !self.running.is_empty()
    }

    /// Returns whether motion is reduced.
    ///
    /// # Returns
    ///
    /// `true` when animations finish at once.
    pub(crate) fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    /// Turns reduced motion on or off.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to make animations finish at once.
    pub(crate) fn set_reduced_motion(&mut self, on: bool) {
        self.reduced_motion = on;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn every_easing_starts_at_zero_and_ends_at_one() {
        for easing in [
            Easing::Linear,
            Easing::EaseIn,
            Easing::EaseOut,
            Easing::EaseInOut,
        ] {
            assert_eq!(easing.apply(0.0), 0.0, "{easing:?}");
            assert!((easing.apply(1.0) - 1.0).abs() < 1e-12, "{easing:?}");
            assert_eq!(easing.apply(-1.0), 0.0, "{easing:?}");
            assert!((easing.apply(2.0) - 1.0).abs() < 1e-12, "{easing:?}");
        }
    }

    #[test]
    fn easing_curves_have_their_shape() {
        assert_eq!(Easing::Linear.apply(0.25), 0.25);
        assert!(Easing::EaseIn.apply(0.25) < 0.25);
        assert!(Easing::EaseOut.apply(0.25) > 0.25);
        assert!(Easing::EaseInOut.apply(0.25) < 0.25);
        assert!(Easing::EaseInOut.apply(0.75) > 0.75);
        assert!((Easing::EaseInOut.apply(0.5) - 0.5).abs() < 1e-12);
        assert_eq!(Easing::default(), Easing::EaseOut);
        assert_eq!(Easing::Linear.apply(f64::NAN), 1.0);
    }

    #[test]
    fn sampling_starts_the_clock_and_arrives_on_time() {
        let t0 = Instant::now();
        let mut s = AnimationSchedule::default();
        let (id, replaced) = s.add(1, "width", 100.0, 200.0, true, ms(100), Easing::Linear);

        assert!(replaced.is_none());

        let mut all = s.take_all();
        let a = &mut all[0];

        assert_eq!(a.id, id);
        assert_eq!(a.sample(t0), (PropertyValue::Int(100), false));
        assert_eq!(a.sample(t0 + ms(50)), (PropertyValue::Int(150), false));
        assert_eq!(a.sample(t0 + ms(100)), (PropertyValue::Int(200), true));
    }

    #[test]
    fn float_properties_are_not_rounded() {
        let t0 = Instant::now();
        let mut s = AnimationSchedule::default();

        s.add(1, "value", 0.0, 1.0, false, ms(100), Easing::Linear);

        let mut all = s.take_all();

        all[0].sample(t0);

        assert_eq!(all[0].sample(t0 + ms(25)).0, PropertyValue::Float(0.25));
    }

    #[test]
    fn a_zero_duration_arrives_on_the_first_frame() {
        let mut s = AnimationSchedule::default();

        s.add(1, "x", 0.0, 10.0, true, Duration::ZERO, Easing::EaseOut);

        let mut all = s.take_all();

        assert_eq!(
            all[0].sample(Instant::now()),
            (PropertyValue::Int(10), true)
        );
    }

    #[test]
    fn a_new_animation_of_the_same_property_replaces_the_old_one() {
        let mut s = AnimationSchedule::default();
        let (first, _) = s.add(1, "x", 0.0, 10.0, true, ms(100), Easing::Linear);
        let (other, _) = s.add(1, "y", 0.0, 10.0, true, ms(100), Easing::Linear);
        let (second, replaced) = s.add(1, "x", 0.0, 20.0, true, ms(100), Easing::Linear);

        assert_eq!(replaced.map(|a| a.id), Some(first));
        assert_ne!(first, second);
        assert!(s.contains(other) && s.contains(second) && !s.contains(first));
    }

    #[test]
    fn removing_and_restoring_keep_the_order() {
        let mut s = AnimationSchedule::default();
        let (a, _) = s.add(1, "x", 0.0, 10.0, true, ms(100), Easing::Linear);
        let (b, _) = s.add(2, "x", 0.0, 10.0, true, ms(100), Easing::Linear);

        assert!(s.remove(a).is_some());
        assert!(s.remove(a).is_none());

        let taken = s.take_all();

        assert!(!s.is_running());

        let (c, _) = s.add(3, "x", 0.0, 10.0, true, ms(100), Easing::Linear);

        s.restore(taken);

        let order: Vec<AnimationId> = s.take_all().into_iter().map(|x| x.id).collect();

        assert_eq!(order, vec![b, c]);
    }

    #[test]
    fn reduced_motion_is_remembered() {
        let mut s = AnimationSchedule::default();

        assert!(!s.reduced_motion());
        s.set_reduced_motion(true);
        assert!(s.reduced_motion());
    }
}
