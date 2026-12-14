// Drawing Modes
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

//! How moving and resizing look: the content follows the pointer ([`DrawingMode::Live`]), or only
//! a dotted outline does and the content is repainted once, on release
//! ([`DrawingMode::Outline`]).  [`DrawingMode::Auto`] measures how long frames take and picks
//! one of the two.
//!
//! The mode is set for the whole window with
//! [`Engine::set_drawing_mode`](crate::engine::Engine::set_drawing_mode) (or
//! [`Ui::set_drawing_mode`](crate::engine::Ui::set_drawing_mode) from a callback), and for one
//! `Widget` with [`Widget::set_drawing_mode`](crate::widget::Widget::set_drawing_mode).  It can
//! change at any time; an interaction already in progress (a drag, a divider, a column edge, a
//! slider knob) finishes in the mode it started in.  Every change is announced with
//! [`EngineEvent::DrawingModeChanged`](crate::event::EngineEvent::DrawingModeChanged).
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Live
//!     Live --> Outline: set_drawing_mode(Outline)
//!     Outline --> Live: set_drawing_mode(Live)
//!     Live --> Auto: set_drawing_mode(Auto)
//!     state Auto {
//!         [*] --> AutoLive
//!         AutoLive --> AutoOutline: frames slower than the threshold
//!         AutoOutline --> AutoLive: frames faster than half the threshold
//!     }
//! ```
//!
//! While dragging in outline mode, the engine draws the outline over every layer as the frame is
//! composed (see [`EventCtx::show_drag_outline`](crate::event::EventCtx::show_drag_outline)), so
//! no `Widget` is repainted until the button is released.

use crate::geometry::Rect;
use std::collections::VecDeque;
use std::time::Duration;

/// How content looks while it is moved or resized.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum DrawingMode {
    /// The content follows the pointer and is repainted at every position.  The default.
    #[default]
    Live,
    /// Only a dotted outline follows the pointer; the content is moved, resized, and repainted
    /// once, on release.  Value controls (sliders, scroll bars) still move their thumb, but send
    /// `ValueChanged` on release.
    Outline,
    /// Live while frames are fast, outline while they take longer than the threshold (see
    /// [`Engine::set_drawing_mode_threshold`](crate::engine::Engine::set_drawing_mode_threshold)).
    Auto,
}

impl DrawingMode {
    /// Resolves the mode to [`DrawingMode::Live`] or [`DrawingMode::Outline`].
    ///
    /// # Arguments
    ///
    /// * `frames_slow` - Whether frames are currently slower than the Auto threshold.
    ///
    /// # Returns
    ///
    /// `Live` or `Outline`; [`DrawingMode::Auto`] becomes `Outline` while frames are slow.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::drawing_mode::DrawingMode;
    ///
    /// assert_eq!(DrawingMode::Auto.resolve(false), DrawingMode::Live);
    /// assert_eq!(DrawingMode::Auto.resolve(true), DrawingMode::Outline);
    /// assert_eq!(DrawingMode::Live.resolve(true), DrawingMode::Live);
    /// ```
    pub fn resolve(self, frames_slow: bool) -> DrawingMode {
        match self {
            DrawingMode::Auto if frames_slow => DrawingMode::Outline,
            DrawingMode::Auto => DrawingMode::Live,
            mode => mode,
        }
    }

    /// Returns whether this is [`DrawingMode::Outline`].  Resolve [`DrawingMode::Auto`] first.
    ///
    /// # Returns
    ///
    /// `true` only for `Outline`.
    pub fn is_outline(self) -> bool {
        self == DrawingMode::Outline
    }

    /// Returns the mode's name, as used in resource files and property panels.
    ///
    /// # Returns
    ///
    /// `"live"`, `"outline"`, or `"auto"`.
    pub fn name(self) -> &'static str {
        match self {
            DrawingMode::Live => "live",
            DrawingMode::Outline => "outline",
            DrawingMode::Auto => "auto",
        }
    }

    /// Looks a mode up by its [name](DrawingMode::name).
    ///
    /// # Arguments
    ///
    /// * `name` - `"live"`, `"outline"`, or `"auto"`.
    ///
    /// # Returns
    ///
    /// The mode, or `None` for any other name.
    pub fn from_name(name: &str) -> Option<DrawingMode> {
        match name {
            "live" => Some(DrawingMode::Live),
            "outline" => Some(DrawingMode::Outline),
            "auto" => Some(DrawingMode::Auto),
            _ => None,
        }
    }
}

/// Who changed the drawing mode, in
/// [`EngineEvent::DrawingModeChanged`](crate::event::EngineEvent::DrawingModeChanged).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DrawingModeReason {
    /// The application called `set_drawing_mode`.
    Application,
    /// [`DrawingMode::Auto`] switched between live and outline because of the frame time.
    Auto,
}

/// The engine's drawing mode as `Widget`s see it: the setting, and whether frames are slow, so
/// [`DrawingMode::Auto`] (the engine's or a `Widget`'s own) can be resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DrawingModeState {
    mode: DrawingMode,
    frames_slow: bool,
}

impl DrawingModeState {
    /// Creates a state.
    ///
    /// # Arguments
    ///
    /// * `mode` - The engine's setting.
    /// * `frames_slow` - Whether frames are slower than the Auto threshold.
    ///
    /// # Returns
    ///
    /// The state.
    pub fn new(mode: DrawingMode, frames_slow: bool) -> Self {
        Self { mode, frames_slow }
    }

    /// Returns the engine's setting, which may be [`DrawingMode::Auto`].
    ///
    /// # Returns
    ///
    /// The setting.
    pub fn mode(&self) -> DrawingMode {
        self.mode
    }

    /// Returns whether frames are slower than the Auto threshold.
    ///
    /// # Returns
    ///
    /// `true` while Auto would choose outline.
    pub fn frames_slow(&self) -> bool {
        self.frames_slow
    }

    /// Returns the mode in effect for the engine.
    ///
    /// # Returns
    ///
    /// [`DrawingMode::Live`] or [`DrawingMode::Outline`].
    pub fn effective(&self) -> DrawingMode {
        self.mode.resolve(self.frames_slow)
    }

    /// Returns the mode in effect for a `Widget` with an optional mode of its own.
    ///
    /// # Arguments
    ///
    /// * `own` - The `Widget`'s own mode
    ///   ([`Widget::drawing_mode`](crate::widget::Widget::drawing_mode)), or `None` to follow the
    ///   engine.
    ///
    /// # Returns
    ///
    /// [`DrawingMode::Live`] or [`DrawingMode::Outline`].
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::drawing_mode::{DrawingMode, DrawingModeState};
    ///
    /// let state = DrawingModeState::new(DrawingMode::Outline, false);
    ///
    /// assert_eq!(state.effective_for(None), DrawingMode::Outline);
    /// assert_eq!(state.effective_for(Some(DrawingMode::Live)), DrawingMode::Live);
    /// ```
    pub fn effective_for(&self, own: Option<DrawingMode>) -> DrawingMode {
        own.unwrap_or(self.mode).resolve(self.frames_slow)
    }
}

/// Measures frame times for [`DrawingMode::Auto`].
///
/// It averages the last [`FrameTimer::WINDOW`] frames that were drawn.  Frames become *slow*
/// when the average exceeds the threshold, and fast again only when it drops below half of it,
/// so the mode does not flicker around the threshold.
#[derive(Debug, Clone)]
pub struct FrameTimer {
    threshold: Duration,
    samples: VecDeque<Duration>,
    slow: bool,
}

impl FrameTimer {
    /// The default threshold: 50 milliseconds, or 20 frames per second.
    pub const DEFAULT_THRESHOLD: Duration = Duration::from_millis(50);

    /// How many recent frames are averaged.
    pub const WINDOW: usize = 8;

    /// Creates a timer with the default threshold.
    ///
    /// # Returns
    ///
    /// The timer; frames are fast until measured otherwise.
    pub fn new() -> Self {
        Self {
            threshold: Self::DEFAULT_THRESHOLD,
            samples: VecDeque::with_capacity(Self::WINDOW),
            slow: false,
        }
    }

    /// Returns the threshold.
    ///
    /// # Returns
    ///
    /// The average frame time above which frames are slow.
    pub fn threshold(&self) -> Duration {
        self.threshold
    }

    /// Sets the threshold.  A zero threshold is raised to one millisecond.
    ///
    /// # Arguments
    ///
    /// * `threshold` - The average frame time above which frames are slow.
    pub fn set_threshold(&mut self, threshold: Duration) {
        self.threshold = threshold.max(Duration::from_millis(1));
    }

    /// Returns whether frames are slow.
    ///
    /// # Returns
    ///
    /// `true` while the average is above the threshold (or has not yet dropped below half).
    pub fn is_slow(&self) -> bool {
        self.slow
    }

    /// Returns the average of the frames measured.
    ///
    /// # Returns
    ///
    /// The average, or `None` before the first frame.
    pub fn average(&self) -> Option<Duration> {
        let count = self.samples.len() as u32;

        (count > 0).then(|| self.samples.iter().sum::<Duration>() / count)
    }

    /// Records how long one frame took to draw.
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
    /// use pushrod::drawing_mode::FrameTimer;
    /// use std::time::Duration;
    ///
    /// let mut timer = FrameTimer::new();
    ///
    /// for _ in 1..FrameTimer::WINDOW {
    ///     assert!(!timer.record(Duration::from_millis(400)));
    /// }
    ///
    /// assert!(timer.record(Duration::from_millis(400)));
    /// assert!(timer.is_slow());
    /// ```
    pub fn record(&mut self, elapsed: Duration) -> bool {
        if self.samples.len() == Self::WINDOW {
            self.samples.pop_front();
        }

        self.samples.push_back(elapsed);

        let average = self.average().unwrap_or_default();
        let slow = if self.slow {
            average >= self.threshold / 2
        } else {
            average > self.threshold && self.samples.len() == Self::WINDOW
        };
        let changed = slow != self.slow;

        self.slow = slow;
        changed
    }

    /// Forgets the frames measured, and treats frames as fast again.
    ///
    /// # Returns
    ///
    /// `true` if frames were slow.
    pub fn reset(&mut self) -> bool {
        self.samples.clear();
        std::mem::replace(&mut self.slow, false)
    }
}

impl Default for FrameTimer {
    /// Creates a timer with the default threshold; the same as [`FrameTimer::new`].
    ///
    /// # Returns
    ///
    /// The timer.
    fn default() -> Self {
        Self::new()
    }
}

/// Returns the dots of the outline drawn while dragging in outline mode: two dotted one-pixel
/// rings, one just inside the other, each with every other pixel set.
///
/// # Arguments
///
/// * `bounds` - The outlined rectangle, in window coordinates.
///
/// # Returns
///
/// One-pixel rectangles, one per dot.  Empty when `bounds` is empty.
///
/// # Examples
///
/// ```rust
/// use pushrod::drawing_mode::outline_dots;
/// use pushrod::geometry::Rect;
///
/// assert!(outline_dots(Rect::new(0, 0, 0, 10)).is_empty());
/// assert!(outline_dots(Rect::new(0, 0, 4, 4)).contains(&Rect::new(0, 0, 1, 1)));
/// ```
pub fn outline_dots(bounds: Rect) -> Vec<Rect> {
    let mut dots = Vec::new();

    for inset in 0..2_i32 {
        let w = bounds.w as i64 - 2 * inset as i64;
        let h = bounds.h as i64 - 2 * inset as i64;

        if w <= 0 || h <= 0 {
            break;
        }

        let (left, top) = (bounds.x + inset, bounds.y + inset);
        let (right, bottom) = (left + w as i32 - 1, top + h as i32 - 1);

        for x in (left..=right).step_by(2) {
            dots.push(Rect::new(x, top, 1, 1));

            if bottom != top {
                dots.push(Rect::new(x, bottom, 1, 1));
            }
        }

        for y in (top..=bottom).step_by(2) {
            dots.push(Rect::new(left, y, 1, 1));

            if right != left {
                dots.push(Rect::new(right, y, 1, 1));
            }
        }
    }

    dots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_resolve_with_the_frame_time() {
        assert_eq!(DrawingMode::Live.resolve(true), DrawingMode::Live);
        assert_eq!(DrawingMode::Outline.resolve(false), DrawingMode::Outline);
        assert_eq!(DrawingMode::Auto.resolve(false), DrawingMode::Live);
        assert_eq!(DrawingMode::Auto.resolve(true), DrawingMode::Outline);
        assert!(DrawingMode::Outline.is_outline());
        assert!(!DrawingMode::Auto.is_outline());
    }

    #[test]
    fn names_round_trip() {
        for mode in [DrawingMode::Live, DrawingMode::Outline, DrawingMode::Auto] {
            assert_eq!(DrawingMode::from_name(mode.name()), Some(mode));
        }

        assert_eq!(DrawingMode::from_name("fast"), None);
    }

    #[test]
    fn a_widget_mode_overrides_the_engine() {
        let state = DrawingModeState::new(DrawingMode::Auto, true);

        assert_eq!(state.effective(), DrawingMode::Outline);
        assert_eq!(state.effective_for(None), DrawingMode::Outline);
        assert_eq!(
            state.effective_for(Some(DrawingMode::Live)),
            DrawingMode::Live
        );
        assert_eq!(
            DrawingModeState::new(DrawingMode::Live, true).effective_for(Some(DrawingMode::Auto)),
            DrawingMode::Outline
        );
    }

    #[test]
    fn frames_turn_slow_above_the_threshold_and_fast_below_half() {
        let mut timer = FrameTimer::new();
        let ms = Duration::from_millis;

        timer.set_threshold(ms(40));

        assert!(!timer.record(ms(10)));
        assert!(!timer.is_slow());

        // One slow frame among fast ones raises the average above 40 ms only once it dominates.
        for _ in 0..FrameTimer::WINDOW {
            timer.record(ms(100));
        }

        assert!(timer.is_slow());

        // Between half the threshold and the threshold, frames stay slow.
        for _ in 0..FrameTimer::WINDOW {
            timer.record(ms(30));
        }

        assert!(timer.is_slow());

        let mut changed = false;

        for _ in 0..FrameTimer::WINDOW {
            changed |= timer.record(ms(5));
        }

        assert!(changed);
        assert!(!timer.is_slow());
    }

    #[test]
    fn one_slow_frame_does_not_turn_frames_slow() {
        let mut timer = FrameTimer::new();

        // A slow first frame, then fast ones: the average of the window is under 50 ms.
        assert!(!timer.record(Duration::from_millis(200)));
        assert!(!timer.is_slow());

        for _ in 1..FrameTimer::WINDOW {
            timer.record(Duration::from_millis(1));
        }

        assert!(!timer.is_slow());
    }

    #[test]
    fn reset_forgets_the_frames() {
        let mut timer = FrameTimer::new();

        for _ in 0..FrameTimer::WINDOW {
            timer.record(Duration::from_secs(1));
        }

        assert!(timer.reset());
        assert!(!timer.is_slow());
        assert_eq!(timer.average(), None);
        assert!(!timer.reset());
    }

    #[test]
    fn a_zero_threshold_is_raised() {
        let mut timer = FrameTimer::new();

        timer.set_threshold(Duration::ZERO);
        assert_eq!(timer.threshold(), Duration::from_millis(1));
    }

    #[test]
    fn the_outline_is_two_dotted_rings() {
        let dots = outline_dots(Rect::new(10, 20, 6, 4));

        // Outer ring corners.
        assert!(dots.contains(&Rect::new(10, 20, 1, 1)));
        assert!(dots.contains(&Rect::new(10, 23, 1, 1)));
        // Every other pixel along the top.
        assert!(dots.contains(&Rect::new(12, 20, 1, 1)));
        assert!(!dots.contains(&Rect::new(11, 20, 1, 1)));
        // Inner ring.
        assert!(dots.contains(&Rect::new(11, 21, 1, 1)));
        assert!(dots.iter().all(|d| d.w == 1 && d.h == 1));
    }

    #[test]
    fn a_thin_outline_has_one_ring() {
        let dots = outline_dots(Rect::new(0, 0, 1, 5));

        assert!(dots.iter().all(|d| d.x == 0));
        assert!(outline_dots(Rect::new(0, 0, 5, 0)).is_empty());
    }
}
