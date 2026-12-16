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

//! Routing fingers on a touch screen or trackpad, and the reduced-motion setting.
//!
//! Every finger of one touch goes to the `Widget` under the first finger, until the last finger
//! lifts.  On a touch screen the engine also decides, once per touch, what it is:
//!
//! ```text
//!   finger down ──> moves past TAP_SLOP? ── yes ──> Drag (touches only: a list scrolls)
//!        │                  │
//!        │                  no, and lifts ──────> Tap (touches, then a left click)
//!        │
//!        └── second finger ─────────────────────> MultiFinger (pinch, rotate, pan)
//! ```

use super::WidgetCache;
use crate::event::{EngineEvent, Event, EventCtx, TouchGesture};
use crate::filter::InputFilter;
use crate::geometry::{Point, Vector};
use crate::input::gestures::TAP_SLOP;
use crate::input::{InputEvent, MouseButton, TouchDevice, TouchPhase};
use crate::widget::WidgetId;
use std::time::{Duration, Instant};

/// How long one finger must rest on a touch screen to ask for a context menu.
pub const LONG_PRESS_DELAY: Duration = Duration::from_millis(500);

/// The fingers down, and the `Widget` they go to.
#[derive(Debug, Default)]
pub(super) struct TouchState {
    /// The `Widget` every finger of this touch goes to.
    target: Option<WidgetId>,
    /// The fingers down, in the order they touched.
    fingers: Vec<u64>,
    /// The first finger, and where it touched down.
    first: Option<(u64, Point)>,
    /// The touch screen or trackpad the fingers are on.
    device: TouchDevice,
    /// The touch is known to be a drag or a multi-finger gesture, so it is no tap.
    recognized: bool,
    /// When the first finger touched down, while a long press is still possible.
    pressed_at: Option<Instant>,
}

impl WidgetCache {
    /// Returns whether motion is reduced.  See
    /// [`Engine::set_reduced_motion`](crate::engine::Engine::set_reduced_motion).
    ///
    /// # Returns
    ///
    /// `true` while motion is reduced; `false` until it is set.
    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    /// Turns reduced motion on or off: while it is on, every animation finishes at once, and
    /// `Widget`s that animate on their own (such as a list coasting after a flick) jump to the
    /// end instead.  They read it with [`EventCtx::reduced_motion`].  Queues
    /// [`EngineEvent::ReducedMotionChanged`] when the setting changes; turning it on then
    /// finishes the running animations, queuing [`EngineEvent::AnimationFinished`] for each.
    ///
    /// # Arguments
    ///
    /// * `reduced` - `true` to reduce motion.
    ///
    /// # Returns
    ///
    /// `true` if the setting changed.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::cache::WidgetCache;
    ///
    /// let mut cache = WidgetCache::new();
    ///
    /// assert!(cache.set_reduced_motion(true));
    /// assert!(!cache.set_reduced_motion(true));
    /// assert!(cache.reduced_motion());
    /// ```
    pub fn set_reduced_motion(&mut self, reduced: bool) -> bool {
        if self.reduced_motion == reduced {
            return false;
        }

        self.reduced_motion = reduced;
        self.queue_event(Event::Engine(EngineEvent::ReducedMotionChanged { reduced }));

        if reduced {
            self.finish_animations();
        }

        true
    }

    /// Sends one finger's event to the `Widget` its touch belongs to, and decides what the touch
    /// is (see the module documentation).
    ///
    /// # Arguments
    ///
    /// * `finger` - The finger.
    /// * `phase` - Down, moved, up, or cancelled.
    /// * `position` - Where the finger is, in window coordinates.
    /// * `device` - A touch screen or a trackpad.
    /// * `ctx` - The context the `Widget`s handle the event with.
    /// * `filter` - The event filters, which see the touch first.
    ///
    /// # Returns
    ///
    /// The `Widget` and the spot to click, when a single finger on a touch screen lifted
    /// without moving; otherwise `None`.
    pub(super) fn route_touch(
        &mut self,
        finger: u64,
        phase: TouchPhase,
        position: Point,
        device: TouchDevice,
        ctx: &mut EventCtx,
        filter: &mut InputFilter<'_>,
    ) -> Option<(WidgetId, Point)> {
        if phase == TouchPhase::Down {
            self.touch_down(finger, position, device);
        } else if !self.touch.fingers.contains(&finger) {
            // A finger that touched before the window saw it, or after a cancel.
            return None;
        }

        let target = self.touch.target?;

        if phase == TouchPhase::Moved {
            self.touch_moved(finger, position);
        }

        if self.get(target).is_some() {
            self.propagate_filtered(
                target,
                &Event::Touch {
                    id: target,
                    finger,
                    phase,
                    position,
                    device,
                },
                ctx,
                filter,
            );
        }

        match phase {
            TouchPhase::Up | TouchPhase::Cancelled => self.touch_up(finger, phase),
            _ => None,
        }
    }

    /// Records a finger touching down.  The first finger of a touch picks the `Widget` the
    /// touch goes to: the one under it on a touch screen, the one under the pointer on a
    /// trackpad.  A second finger on a touch screen makes the touch a multi-finger gesture.
    ///
    /// # Arguments
    ///
    /// * `finger` - The finger.
    /// * `position` - Where it touched.
    /// * `device` - A touch screen or a trackpad.
    fn touch_down(&mut self, finger: u64, position: Point, device: TouchDevice) {
        if self.touch.fingers.is_empty() {
            let target = match device {
                TouchDevice::Indirect => self.current_widget_id,
                _ => self.widget_at(position.x, position.y),
            };

            self.touch = TouchState {
                target: Some(target),
                fingers: Vec::new(),
                first: Some((finger, position)),
                device,
                recognized: false,
                pressed_at: Some(Instant::now()),
            };
        }

        if !self.touch.fingers.contains(&finger) {
            self.touch.fingers.push(finger);
        }

        if self.touch.fingers.len() >= 2 {
            self.recognize(TouchGesture::MultiFinger);
        }
    }

    /// Records a finger moving; the first finger moving past [`TAP_SLOP`] alone on a touch
    /// screen makes the touch a drag.
    ///
    /// # Arguments
    ///
    /// * `finger` - The finger.
    /// * `position` - Where it is now.
    fn touch_moved(&mut self, finger: u64, position: Point) {
        let Some((first, start)) = self.touch.first else {
            return;
        };

        if first == finger
            && self.touch.fingers.len() == 1
            && (Vector::from(position) - Vector::from(start)).length() > TAP_SLOP as f32
        {
            self.recognize(TouchGesture::Drag);
        }
    }

    /// Records a finger lifting or being cancelled, and ends the touch with the last finger.
    ///
    /// # Arguments
    ///
    /// * `finger` - The finger.
    /// * `phase` - [`TouchPhase::Up`] or [`TouchPhase::Cancelled`].
    ///
    /// # Returns
    ///
    /// The `Widget` and the spot to click, when this was a tap.
    fn touch_up(&mut self, finger: u64, phase: TouchPhase) -> Option<(WidgetId, Point)> {
        self.touch.fingers.retain(|f| *f != finger);

        let tap = match (self.touch.target, self.touch.first) {
            (Some(target), Some((first, start)))
                if first == finger
                    && phase == TouchPhase::Up
                    && self.touch.fingers.is_empty()
                    && !self.touch.recognized
                    && self.touch.device == TouchDevice::Direct =>
            {
                Some((target, start))
            }
            _ => None,
        };

        if self.touch.fingers.is_empty() {
            self.touch = TouchState::default();
        }

        tap
    }

    /// Decides what a touch on a touch screen is, once, and queues
    /// [`EngineEvent::TouchRecognized`].  Trackpad touches are left to the system's pointer and
    /// wheel events, so nothing is decided for them.
    ///
    /// # Arguments
    ///
    /// * `gesture` - What the touch turned out to be.
    fn recognize(&mut self, gesture: TouchGesture) {
        if self.touch.recognized || self.touch.device != TouchDevice::Direct {
            return;
        }

        self.touch.recognized = true;

        if let Some(target) = self.touch.target {
            self.queue_event(Event::Engine(EngineEvent::TouchRecognized {
                target,
                gesture,
            }));
        }
    }

    /// Asks for a context menu when one finger has rested on a touch screen for
    /// [`LONG_PRESS_DELAY`]: queues [`Event::ContextMenuRequested`] for the `Widget` under the
    /// finger and [`EngineEvent::TouchRecognized`] with [`TouchGesture::LongPress`].  The touch is
    /// then no tap, so lifting the finger clicks nothing.  The engine calls this every frame.
    ///
    /// # Arguments
    ///
    /// * `now` - The current time.
    pub(crate) fn advance_long_press(&mut self, now: Instant) {
        let (Some(pressed_at), Some(target), Some((_, at))) =
            (self.touch.pressed_at, self.touch.target, self.touch.first)
        else {
            return;
        };

        if self.touch.recognized
            || self.touch.fingers.len() != 1
            || self.touch.device != TouchDevice::Direct
            || now.saturating_duration_since(pressed_at) < LONG_PRESS_DELAY
        {
            return;
        }

        self.touch.pressed_at = None;
        self.recognize(TouchGesture::LongPress);

        if self.get(target).is_some() && self.is_context_target(target) {
            self.queue_event(Event::ContextMenuRequested {
                id: target,
                position: at,
            });
        }
    }

    /// Clicks where a finger tapped: moves the pointer there, presses and releases the left
    /// button, then queues [`EngineEvent::TouchRecognized`] with [`TouchGesture::Tap`].
    ///
    /// # Arguments
    ///
    /// * `target` - The `Widget` the touch went to.
    /// * `at` - Where the finger touched down.
    /// * `filter` - The event filters, which see the click's events too.
    ///
    /// # Returns
    ///
    /// The events the `Widget`s generated, in order.
    pub(super) fn tap(
        &mut self,
        target: WidgetId,
        at: Point,
        filter: &mut InputFilter<'_>,
    ) -> Vec<Event> {
        let mut events = Vec::new();

        for input in [
            InputEvent::MouseMove { position: at },
            InputEvent::MouseDown {
                position: at,
                button: MouseButton::Left,
                clicks: 1,
            },
            InputEvent::MouseUp {
                position: at,
                button: MouseButton::Left,
                clicks: 1,
            },
        ] {
            events.extend(self.route_input(input, filter));
        }

        self.queue_event(Event::Engine(EngineEvent::TouchRecognized {
            target,
            gesture: TouchGesture::Tap,
        }));

        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{point, size};
    use crate::root_widget::RootWidget;

    fn cache() -> (WidgetCache, WidgetId) {
        let mut cache = WidgetCache::new();

        cache.add(Box::new(RootWidget::new(size(100, 100))));

        let child = cache.add_child(0, Box::new(RootWidget::new(size(50, 50))));

        (cache, child)
    }

    fn touch(cache: &mut WidgetCache, phase: TouchPhase, at: Point) {
        cache.handle_event(InputEvent::Touch {
            finger: 1,
            phase,
            position: at,
            device: TouchDevice::Direct,
        });
    }

    fn requests(cache: &mut WidgetCache) -> Vec<Event> {
        cache
            .take_pending_events()
            .into_iter()
            .filter(|event| matches!(event, Event::ContextMenuRequested { .. }))
            .collect()
    }

    #[test]
    fn a_finger_held_still_asks_for_a_context_menu_once() {
        let (mut cache, child) = cache();
        let later = Instant::now() + LONG_PRESS_DELAY * 2;

        touch(&mut cache, TouchPhase::Down, point(10, 10));
        cache.advance_long_press(later);
        cache.advance_long_press(later);

        let asked = requests(&mut cache);

        assert_eq!(asked.len(), 1);
        assert!(matches!(
            asked[0],
            Event::ContextMenuRequested { id, position } if id == child && position == point(10, 10)
        ));
    }

    #[test]
    fn a_short_touch_asks_for_nothing() {
        let (mut cache, _) = cache();

        touch(&mut cache, TouchPhase::Down, point(10, 10));
        cache.advance_long_press(Instant::now());

        assert!(requests(&mut cache).is_empty());
    }

    #[test]
    fn a_finger_that_moved_or_lifted_asks_for_nothing() {
        let (mut cache, _) = cache();
        let later = Instant::now() + LONG_PRESS_DELAY * 2;

        touch(&mut cache, TouchPhase::Down, point(10, 10));
        touch(&mut cache, TouchPhase::Moved, point(40, 40));
        cache.advance_long_press(later);
        touch(&mut cache, TouchPhase::Up, point(40, 40));

        touch(&mut cache, TouchPhase::Down, point(10, 10));
        touch(&mut cache, TouchPhase::Up, point(10, 10));
        cache.advance_long_press(later);

        assert!(requests(&mut cache).is_empty());
    }

    #[test]
    fn a_right_click_and_the_menu_key_ask_for_a_context_menu() {
        let (mut cache, child) = cache();

        let events = cache.handle_event(InputEvent::MouseDown {
            position: point(10, 10),
            button: crate::input::MouseButton::Right,
            clicks: 1,
        });

        assert!(events.iter().any(|e| matches!(
            e,
            Event::ContextMenuRequested { id, position } if *id == child && *position == point(10, 10)
        )));

        let events = cache.handle_event(InputEvent::MouseDown {
            position: point(10, 10),
            button: crate::input::MouseButton::Left,
            clicks: 1,
        });

        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::ContextMenuRequested { .. }))
        );
    }
}
