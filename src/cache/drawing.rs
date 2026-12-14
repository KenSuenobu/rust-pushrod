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

//! The drawing mode (live, outline, or auto), the frame time Auto measures, and the dotted drag
//! outline drawn over every layer.  See the [`drawing_mode`](crate::drawing_mode) module.

use super::WidgetCache;
use crate::backend::Backend;
use crate::color::Color;
use crate::drawing_mode::{
    DrawingMode, DrawingModeReason, DrawingModeState, FrameTimer, outline_dots,
};
use crate::event::{EngineEvent, Event};
use crate::geometry::Rect;
use std::time::Duration;

/// The drawing mode setting, the frame timer, and the drag outline.
#[derive(Debug, Default)]
pub(super) struct DrawingState {
    /// The application's setting.
    mode: DrawingMode,
    /// The frame times Auto measures.
    timer: FrameTimer,
    /// The drag outline shown, in window coordinates.
    outline: Option<Rect>,
}

impl DrawingState {
    /// Returns the setting and whether frames are slow.
    ///
    /// # Returns
    ///
    /// The state `Widget`s see.
    pub(super) fn state(&self) -> DrawingModeState {
        DrawingModeState::new(self.mode, self.timer.is_slow())
    }
}

impl WidgetCache {
    /// Returns the drawing mode setting.
    ///
    /// # Returns
    ///
    /// The setting; [`DrawingMode::Live`] until the application changes it.
    pub fn drawing_mode(&self) -> DrawingMode {
        self.drawing.mode
    }

    /// Returns the drawing mode setting and whether frames are slow, from which the mode in
    /// effect is resolved.
    ///
    /// # Returns
    ///
    /// The state.
    pub fn drawing_mode_state(&self) -> DrawingModeState {
        self.drawing.state()
    }

    /// Sets the drawing mode.  See
    /// [`Engine::set_drawing_mode`](crate::engine::Engine::set_drawing_mode).
    ///
    /// Queues [`EngineEvent::DrawingModeChanged`] with [`DrawingModeReason::Application`] and
    /// tells every `Widget` ([`Widget::drawing_mode_changed`](crate::widget::Widget::drawing_mode_changed))
    /// when the setting changes.  Interactions already in progress keep the mode they started in.
    ///
    /// # Arguments
    ///
    /// * `mode` - The new setting.
    ///
    /// # Returns
    ///
    /// `true` if the setting changed.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::cache::WidgetCache;
    /// use pushrod::drawing_mode::DrawingMode;
    ///
    /// let mut cache = WidgetCache::new();
    ///
    /// assert!(cache.set_drawing_mode(DrawingMode::Outline));
    /// assert!(!cache.set_drawing_mode(DrawingMode::Outline));
    /// assert_eq!(cache.drawing_mode(), DrawingMode::Outline);
    /// ```
    pub fn set_drawing_mode(&mut self, mode: DrawingMode) -> bool {
        let old = self.drawing.mode;

        if old == mode {
            return false;
        }

        self.drawing.mode = mode;
        self.queue_event(Event::Engine(EngineEvent::DrawingModeChanged {
            old,
            new: mode,
            reason: DrawingModeReason::Application,
        }));
        self.notify_drawing_mode();
        true
    }

    /// Returns the average frame time above which [`DrawingMode::Auto`] switches to outline.
    ///
    /// # Returns
    ///
    /// The threshold; [`FrameTimer::DEFAULT_THRESHOLD`] unless changed.
    pub fn drawing_mode_threshold(&self) -> Duration {
        self.drawing.timer.threshold()
    }

    /// Sets the average frame time above which [`DrawingMode::Auto`] switches to outline.  It
    /// switches back to live when frames take less than half of it.  The frames measured so far
    /// are kept and judged against the new threshold on the next frame.
    ///
    /// # Arguments
    ///
    /// * `threshold` - The threshold; zero is raised to one millisecond.
    pub fn set_drawing_mode_threshold(&mut self, threshold: Duration) {
        self.drawing.timer.set_threshold(threshold);
    }

    /// Records how long a frame took to draw, for [`DrawingMode::Auto`].  The run loop calls
    /// this after every frame it draws; call it directly to test Auto headless.
    ///
    /// When frames turn slow or fast, every `Widget` is told
    /// ([`Widget::drawing_mode_changed`](crate::widget::Widget::drawing_mode_changed)), and, if
    /// the setting is Auto, [`EngineEvent::DrawingModeChanged`] is queued with
    /// [`DrawingModeReason::Auto`].  Frames are judged once [`FrameTimer::WINDOW`] have been
    /// measured.  While frames are slow and a `Widget` holds the mouse, frames are not
    /// measured: outline frames are cheap and say nothing about a live frame.
    ///
    /// # Arguments
    ///
    /// * `elapsed` - The frame's drawing time.
    ///
    /// # Returns
    ///
    /// `true` if frames changed between fast and slow.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::cache::WidgetCache;
    /// use pushrod::drawing_mode::{DrawingMode, FrameTimer};
    /// use std::time::Duration;
    ///
    /// let mut cache = WidgetCache::new();
    ///
    /// cache.set_drawing_mode(DrawingMode::Auto);
    /// assert_eq!(cache.drawing_mode_state().effective(), DrawingMode::Live);
    ///
    /// for _ in 0..FrameTimer::WINDOW {
    ///     cache.record_frame_time(Duration::from_millis(500));
    /// }
    /// assert_eq!(cache.drawing_mode_state().effective(), DrawingMode::Outline);
    /// ```
    pub fn record_frame_time(&mut self, elapsed: Duration) -> bool {
        let before = self.drawing.state();

        // Frames drawn during a drag in outline mode are cheap by design; they say nothing
        // about how long a live frame would take.
        if before.frames_slow() && self.captured_widget_id.is_some() {
            return false;
        }

        if !self.drawing.timer.record(elapsed) {
            return false;
        }

        let after = self.drawing.state();

        if self.drawing.mode == DrawingMode::Auto {
            self.queue_event(Event::Engine(EngineEvent::DrawingModeChanged {
                old: before.effective(),
                new: after.effective(),
                reason: DrawingModeReason::Auto,
            }));
        }

        self.notify_drawing_mode();
        true
    }

    /// Returns the drag outline being shown.
    ///
    /// # Returns
    ///
    /// Its bounds in window coordinates, or `None` when none is shown.
    pub fn drag_outline(&self) -> Option<Rect> {
        self.drawing.outline
    }

    /// Shows or hides the dotted drag outline.  Changing it asks for a new frame, composed from
    /// the cached textures: no `Widget` is repainted.  `Widget`s call
    /// [`EventCtx::show_drag_outline`](crate::event::EventCtx::show_drag_outline) instead.
    ///
    /// # Arguments
    ///
    /// * `outline` - Its bounds in window coordinates, or `None` to hide it.
    pub fn set_drag_outline(&mut self, outline: Option<Rect>) {
        let outline = outline.filter(|r| r.w > 0 && r.h > 0);

        if self.drawing.outline != outline {
            self.drawing.outline = outline;
            self.needs_full_redraw = true;
        }
    }

    /// Draws the drag outline, if one is shown, over everything already in the frame.
    ///
    /// # Arguments
    ///
    /// * `backend` - The backend composing the frame.
    pub(super) fn draw_drag_outline(&self, backend: &mut dyn Backend) {
        if let Some(bounds) = self.drawing.outline {
            for dot in outline_dots(bounds) {
                backend.fill_frame_rect(dot, Color::BLACK);
            }
        }
    }

    /// Tells every `Widget` the drawing mode state.
    fn notify_drawing_mode(&mut self) {
        let state = self.drawing.state();

        for widget in &mut self.cache {
            widget.drawing_mode_changed(state);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::size;
    use crate::paint::Painter;
    use crate::root_widget::RootWidget;
    use crate::widget::{Widget, WidgetCore};
    use std::cell::RefCell;
    use std::rc::Rc;

    /// A `Widget` that records each drawing mode state it is told.
    struct Listener {
        core: WidgetCore,
        seen: Rc<RefCell<Vec<DrawingModeState>>>,
    }

    impl Widget for Listener {
        /// Returns the shared state.
        ///
        /// # Returns
        ///
        /// The `WidgetCore`.
        fn core(&self) -> &WidgetCore {
            &self.core
        }

        /// Returns the shared state for modification.
        ///
        /// # Returns
        ///
        /// The `WidgetCore`.
        fn core_mut(&mut self) -> &mut WidgetCore {
            &mut self.core
        }

        /// Draws nothing.
        ///
        /// # Arguments
        ///
        /// * `_p` - The painter.
        fn paint(&self, _p: &mut dyn Painter) {}

        /// Records the state.
        ///
        /// # Arguments
        ///
        /// * `state` - The engine's drawing mode state.
        fn drawing_mode_changed(&mut self, state: DrawingModeState) {
            self.seen.borrow_mut().push(state);
        }
    }

    /// Returns a cache with a root and a listener, and the listener's log.
    fn setup() -> (WidgetCache, Rc<RefCell<Vec<DrawingModeState>>>) {
        let mut cache = WidgetCache::new();
        let seen = Rc::new(RefCell::new(Vec::new()));

        cache.add_child(0, Box::new(RootWidget::new(size(100, 100))));
        cache.add_child(
            0,
            Box::new(Listener {
                core: WidgetCore::new(crate::geometry::point(0, 0), size(10, 10)),
                seen: Rc::clone(&seen),
            }),
        );
        cache.take_pending_events();
        (cache, seen)
    }

    /// Returns the `DrawingModeChanged` events queued.
    fn changes(cache: &mut WidgetCache) -> Vec<EngineEvent> {
        cache
            .take_pending_events()
            .into_iter()
            .filter_map(|e| match e {
                Event::Engine(e @ EngineEvent::DrawingModeChanged { .. }) => Some(e),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_application_change_is_announced_once() {
        let (mut cache, seen) = setup();

        assert!(cache.set_drawing_mode(DrawingMode::Outline));
        assert!(!cache.set_drawing_mode(DrawingMode::Outline));
        assert_eq!(
            changes(&mut cache),
            vec![EngineEvent::DrawingModeChanged {
                old: DrawingMode::Live,
                new: DrawingMode::Outline,
                reason: DrawingModeReason::Application,
            }]
        );
        assert_eq!(
            *seen.borrow(),
            vec![DrawingModeState::new(DrawingMode::Outline, false)]
        );
    }

    #[test]
    fn auto_switches_on_the_frame_time_and_says_so() {
        let (mut cache, seen) = setup();

        cache.set_drawing_mode(DrawingMode::Auto);
        cache.set_drawing_mode_threshold(Duration::from_millis(20));
        changes(&mut cache);

        for _ in 1..FrameTimer::WINDOW {
            assert!(!cache.record_frame_time(Duration::from_millis(200)));
        }

        assert!(cache.record_frame_time(Duration::from_millis(200)));
        assert_eq!(
            changes(&mut cache),
            vec![EngineEvent::DrawingModeChanged {
                old: DrawingMode::Live,
                new: DrawingMode::Outline,
                reason: DrawingModeReason::Auto,
            }]
        );

        for _ in 0..FrameTimer::WINDOW {
            cache.record_frame_time(Duration::from_millis(1));
        }

        assert_eq!(
            changes(&mut cache),
            vec![EngineEvent::DrawingModeChanged {
                old: DrawingMode::Outline,
                new: DrawingMode::Live,
                reason: DrawingModeReason::Auto,
            }]
        );
        assert_eq!(seen.borrow().last().unwrap().effective(), DrawingMode::Live);
    }

    #[test]
    fn outline_frames_during_a_drag_are_not_measured() {
        let (mut cache, _) = setup();

        cache.set_drawing_mode(DrawingMode::Auto);

        for _ in 0..FrameTimer::WINDOW {
            cache.record_frame_time(Duration::from_secs(1));
        }

        changes(&mut cache);
        cache.captured_widget_id = Some(1);

        for _ in 0..FrameTimer::WINDOW {
            assert!(!cache.record_frame_time(Duration::from_millis(1)));
        }

        assert_eq!(cache.drawing_mode_state().effective(), DrawingMode::Outline);
        assert!(changes(&mut cache).is_empty());

        cache.captured_widget_id = None;

        for _ in 0..FrameTimer::WINDOW {
            cache.record_frame_time(Duration::from_millis(1));
        }

        assert_eq!(cache.drawing_mode_state().effective(), DrawingMode::Live);
    }

    #[test]
    fn slow_frames_under_another_setting_are_not_announced() {
        let (mut cache, seen) = setup();

        for _ in 0..FrameTimer::WINDOW {
            cache.record_frame_time(Duration::from_secs(1));
        }

        assert!(changes(&mut cache).is_empty());
        // Widgets with a mode of Auto of their own still hear about it.
        assert!(seen.borrow().last().unwrap().frames_slow());
        assert_eq!(cache.drawing_mode_state().effective(), DrawingMode::Live);
    }

    #[test]
    fn the_outline_asks_for_a_frame_only_when_it_changes() {
        let (mut cache, _) = setup();

        cache.needs_full_redraw = false;
        cache.set_drag_outline(Some(Rect::new(1, 2, 30, 40)));
        assert!(cache.needs_full_redraw);
        assert_eq!(cache.drag_outline(), Some(Rect::new(1, 2, 30, 40)));

        cache.needs_full_redraw = false;
        cache.set_drag_outline(Some(Rect::new(1, 2, 30, 40)));
        assert!(!cache.needs_full_redraw);

        cache.set_drag_outline(Some(Rect::new(1, 2, 0, 40)));
        assert_eq!(cache.drag_outline(), None);
        assert!(cache.needs_full_redraw);
    }

    #[test]
    fn a_widget_added_later_learns_the_mode() {
        let mut cache = WidgetCache::new();
        let seen = Rc::new(RefCell::new(Vec::new()));

        cache.add_child(0, Box::new(RootWidget::new(size(100, 100))));
        cache.set_drawing_mode(DrawingMode::Outline);
        cache.add_child(
            0,
            Box::new(Listener {
                core: WidgetCore::new(crate::geometry::point(0, 0), size(10, 10)),
                seen: Rc::clone(&seen),
            }),
        );

        assert_eq!(seen.borrow()[0].effective(), DrawingMode::Outline);
    }
}
