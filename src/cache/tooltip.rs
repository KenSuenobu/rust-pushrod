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

//! Tooltips for the [`WidgetCache`]: when the pointer rests on a `Widget` that has
//! [tooltip text](crate::widget::Widget::tooltip), the text is shown near the pointer.
//!
//! The core decides *when* and *where*; a widget library supplies *what it looks like*, as one
//! `Widget` registered with [`WidgetCache::set_tooltip_box`] (`pushrod-widgets` has `Tooltip`).
//! That box is given the text through its `text` property and reports the size it wants from
//! [`Widget::size_hint`].  It is drawn above everything, dialogs and menus included, never
//! receives input, and takes no part in its parent's layout.
//!
//! ```text
//!   pointer moves ──> hidden, waiting ──(rests for the delay)──> shown
//!                          ▲                                       │
//!                          └───────── moves again ─────────────────┤
//!   press, key, wheel, touch, resize, focus lost ──> hidden <──────┘
//! ```

use super::WidgetCache;
use crate::backend::Backend;
use crate::error::Result;
use crate::event::{EngineEvent, Event};
use crate::geometry::{Point, Size, point, size};
use crate::input::InputEvent;
use crate::registry::PropertyValue;
use crate::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetId};
use std::time::{Duration, Instant};

/// How long the pointer rests before the tooltip appears, unless changed.
const DEFAULT_DELAY: Duration = Duration::from_millis(600);

/// How far left of the pointer a tooltip below it starts.
const OFFSET_LEFT: i32 = 18;

/// How far below the pointer's tip a tooltip starts, clear of the arrow.
const OFFSET_BELOW: i32 = 24;

/// The space left between the pointer's tip and a tooltip above or left of it.
const GAP: i32 = 4;

/// The width of the pointer's arrow, cleared by a tooltip to its right.
const POINTER_WIDTH: i32 = 16;

/// The tooltip box, the delay, and what is being waited for or shown.
#[derive(Debug)]
pub(super) struct TooltipState {
    /// The `Widget` that draws tooltips.
    box_id: Option<WidgetId>,
    /// How long the pointer rests before the tooltip appears.
    delay: Duration,
    /// Where the pointer last was.
    pointer: Option<Point>,
    /// `true` while the pointer's rest is being timed.
    waiting: bool,
    /// When the rest began: the first clock reading after the pointer moved.
    since: Option<Instant>,
    /// The `Widget` whose tooltip is shown, and the text shown.
    shown: Option<(WidgetId, String)>,
    /// `true` when the box must be measured and placed before the next frame.
    unplaced: bool,
}

impl Default for TooltipState {
    /// No box, the default delay, and nothing shown.
    ///
    /// # Returns
    ///
    /// The state.
    fn default() -> Self {
        Self {
            box_id: None,
            delay: DEFAULT_DELAY,
            pointer: None,
            waiting: false,
            since: None,
            shown: None,
            unplaced: false,
        }
    }
}

/// Finds where a tooltip goes: below the pointer, else above it, else beside it, always inside
/// the window and never under the pointer.
///
/// # Arguments
///
/// * `pointer` - The pointer's tip, in window coordinates.
/// * `tip` - The tooltip's size.
/// * `window` - The window's size.
///
/// # Returns
///
/// The tooltip's upper left-hand corner, or `None` if it cannot be shown clear of the pointer.
fn placement(pointer: Point, tip: Size, window: Size) -> Option<Point> {
    let (w, h) = (tip.w as i32, tip.h as i32);
    let (window_w, window_h) = (window.w as i32, window.h as i32);

    if w == 0 || h == 0 || w > window_w || h > window_h {
        return None;
    }

    let x = (pointer.x - OFFSET_LEFT).clamp(0, window_w - w);

    if pointer.y + OFFSET_BELOW + h <= window_h {
        return Some(point(x, pointer.y + OFFSET_BELOW));
    }

    if pointer.y - GAP - h >= 0 {
        return Some(point(x, pointer.y - GAP - h));
    }

    let y = pointer.y.clamp(0, window_h - h);

    if pointer.x + POINTER_WIDTH + w <= window_w {
        Some(point(pointer.x + POINTER_WIDTH, y))
    } else if pointer.x - GAP - w >= 0 {
        Some(point(pointer.x - GAP - w, y))
    } else {
        None
    }
}

impl WidgetCache {
    /// Sets the `Widget` that draws tooltips, adding it, hidden, to the root.  Until one is set,
    /// no tooltip is shown.  A box set before is removed.  See
    /// [`Engine::set_tooltip_box`](crate::engine::Engine::set_tooltip_box).
    ///
    /// The box gets the text through its `text` property and is sized to the preferred size of
    /// its [`Widget::size_hint`], narrowed to the window if it is wider.
    ///
    /// # Arguments
    ///
    /// * `widget` - The box.
    ///
    /// # Returns
    ///
    /// The box's ID.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnknownWidget`](crate::error::Error::UnknownWidget) if the cache has
    /// `Widget`s but no root.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::cache::WidgetCache;
    /// use pushrod::geometry::size;
    /// use pushrod::root_widget::RootWidget;
    ///
    /// let mut cache = WidgetCache::new();
    /// cache.add(Box::new(RootWidget::new(size(320, 200))));
    /// let tip = cache
    ///     .set_tooltip_box(Box::new(RootWidget::new(size(100, 20))))
    ///     .unwrap();
    ///
    /// assert_eq!(cache.tooltip_box(), Some(tip));
    /// assert!(cache.get(tip).unwrap().is_hidden());
    /// ```
    pub fn set_tooltip_box(&mut self, mut widget: Box<dyn Widget>) -> Result<WidgetId> {
        self.hide_tooltip();

        if let Some(old) = self.tooltip_box() {
            self.remove(old)?;
        }

        widget.set_behavior(widget.behavior() | Behavior::OVERLAY);
        widget.set_hidden(true);

        let id = self.try_add_child(ROOT_WIDGET_ID, widget)?;

        self.tooltips.box_id = Some(id);
        Ok(id)
    }

    /// Returns the `Widget` that draws tooltips.
    ///
    /// # Returns
    ///
    /// Its ID, or `None` if none was set or it has been removed.
    pub fn tooltip_box(&self) -> Option<WidgetId> {
        self.tooltips.box_id.filter(|id| self.get(*id).is_some())
    }

    /// Returns how long the pointer rests before a tooltip appears.
    ///
    /// # Returns
    ///
    /// The delay; 600 ms unless changed.
    pub fn tooltip_delay(&self) -> Duration {
        self.tooltips.delay
    }

    /// Sets how long the pointer rests before a tooltip appears.
    ///
    /// # Arguments
    ///
    /// * `delay` - The delay; zero shows the tooltip on the next frame.
    pub fn set_tooltip_delay(&mut self, delay: Duration) {
        self.tooltips.delay = delay;
    }

    /// Returns the `Widget` whose tooltip is on screen.
    ///
    /// # Returns
    ///
    /// Its ID, or `None` when no tooltip is shown.
    pub fn tooltip_owner(&self) -> Option<WidgetId> {
        self.tooltips.shown.as_ref().map(|(id, _)| *id)
    }

    /// Hides the tooltip, and waits for the pointer to move before showing one again.  Queues
    /// [`EngineEvent::TooltipHidden`] if one was shown.
    ///
    /// # Returns
    ///
    /// `true` if a tooltip was shown.
    pub fn hide_tooltip(&mut self) -> bool {
        self.tooltips.waiting = false;
        self.tooltips.unplaced = false;

        let Some((id, _)) = self.tooltips.shown.take() else {
            return false;
        };

        if let Some(tip) = self.tooltips.box_id.and_then(|tip| self.get_mut(tip)) {
            tip.set_hidden(true);
            // The box takes no part in layout, so hiding it must not ask for one.
            tip.core_mut().set_layout_dirty(false);
        }

        self.queue_event(Event::Engine(EngineEvent::TooltipHidden { id }));
        true
    }

    /// Notes what an input event means for the tooltip, before the event is routed: a move hides
    /// it and starts timing a new rest; a press, key, wheel, touch, resize, or lost focus hides
    /// it until the pointer moves again.
    ///
    /// # Arguments
    ///
    /// * `event` - The input event.
    pub(crate) fn tooltip_input(&mut self, event: &InputEvent) {
        match event {
            InputEvent::MouseMove { position } => {
                if self.tooltips.pointer != Some(*position) {
                    self.hide_tooltip();
                    self.tooltips.pointer = Some(*position);
                    self.tooltips.waiting = true;
                    self.tooltips.since = None;
                }
            }
            InputEvent::MouseDown { position, .. } => {
                self.tooltips.pointer = Some(*position);
                self.hide_tooltip();
            }
            InputEvent::Wheel { .. }
            | InputEvent::Touch { .. }
            | InputEvent::KeyDown { .. }
            | InputEvent::Text(_)
            | InputEvent::Composition { .. }
            | InputEvent::FilesDropped { .. }
            | InputEvent::Resized(_)
            | InputEvent::FocusChanged(false) => {
                self.hide_tooltip();
            }
            _ => {}
        }
    }

    /// Returns the tooltip that belongs to a point: that of the `Widget` there, or of its
    /// nearest ancestor with one (so a composite's tooltip covers its parts).  A pop-up does not
    /// take its parent's, and a `Widget` behind a modal dialog shows none.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, in window coordinates.
    ///
    /// # Returns
    ///
    /// The `Widget` and its text.
    fn tooltip_at(&self, at: Point) -> Option<(WidgetId, String)> {
        let window = self.get(ROOT_WIDGET_ID)?.get_size();

        if at.x < 0 || at.y < 0 || at.x >= window.w as i32 || at.y >= window.h as i32 {
            return None;
        }

        let mut id = self.widget_at(at.x, at.y);

        if self.is_inert(id) {
            return None;
        }

        loop {
            let widget = self.get(id)?;

            if !widget.tooltip().is_empty() {
                return Some((id, widget.tooltip().to_string()));
            }

            let parent = widget.get_parent();

            if parent == id || widget.behavior().contains(Behavior::OVERLAY) {
                return None;
            }

            id = parent;
        }
    }

    /// Advances the tooltip to `now`: shows it once the pointer has rested for the delay, and
    /// hides it when the `Widget` it describes is gone, covered, or has other text.  Queues
    /// [`EngineEvent::TooltipShown`] or [`EngineEvent::TooltipHidden`].
    ///
    /// # Arguments
    ///
    /// * `now` - The current time.
    pub(crate) fn advance_tooltip(&mut self, now: Instant) {
        let (Some(tip), Some(pointer)) = (self.tooltip_box(), self.tooltips.pointer) else {
            self.hide_tooltip();
            return;
        };

        if let Some(shown) = &self.tooltips.shown {
            if self.tooltip_at(pointer).as_ref() != Some(shown) {
                self.hide_tooltip();
            }

            return;
        }

        if !self.tooltips.waiting {
            return;
        }

        let since = *self.tooltips.since.get_or_insert(now);

        if now.saturating_duration_since(since) < self.tooltips.delay {
            return;
        }

        self.tooltips.waiting = false;

        // A held button means a press or a drag is in progress, not a rest.
        if self.captured_widget_id.is_some() {
            return;
        }

        let Some((id, text)) = self.tooltip_at(pointer) else {
            return;
        };
        let Some(widget) = self.get_mut(tip) else {
            return;
        };

        if let Err(error) = widget.set_property("text", &PropertyValue::Text(text.clone())) {
            log::warn!("[WidgetCache::advance_tooltip] The tooltip box takes no text: {error}");
            return;
        }

        widget.set_hidden(false);
        widget.set_invalidated(true);
        widget.core_mut().set_layout_dirty(false);

        self.tooltips.shown = Some((id, text));
        self.tooltips.unplaced = true;
        self.queue_event(Event::Engine(EngineEvent::TooltipShown { id }));
    }

    /// Returns how long until a tooltip is due, so an idle loop wakes for it.
    ///
    /// # Arguments
    ///
    /// * `now` - The current time.
    ///
    /// # Returns
    ///
    /// The time left, or `None` when no rest is being timed.
    pub(crate) fn tooltip_wait(&self, now: Instant) -> Option<Duration> {
        if !self.tooltips.waiting || self.tooltip_box().is_none() {
            return None;
        }

        let rested = self
            .tooltips
            .since
            .map_or(Duration::ZERO, |since| now.saturating_duration_since(since));

        Some(self.tooltips.delay.saturating_sub(rested))
    }

    /// Measures a newly shown tooltip box and puts it next to the pointer.  Hides it if the
    /// window is too small to show it clear of the pointer.
    ///
    /// # Arguments
    ///
    /// * `backend` - Supplies the painter that measures text.
    pub(super) fn place_tooltip(&mut self, backend: &mut dyn Backend) {
        if !std::mem::take(&mut self.tooltips.unplaced) {
            return;
        }

        let (Some(tip), Some(pointer)) = (self.tooltip_box(), self.tooltips.pointer) else {
            return;
        };
        let window = self.cache[ROOT_WIDGET_ID as usize].get_size();
        let adjust = self.paint_adjust();
        let widget = &self.cache[tip as usize];
        let mut wanted = Size::default();

        backend.measure(&mut |p| {
            adjust.run(p, |p| wanted = widget.size_hint(p).preferred);
        });

        let fitted = size(wanted.w.min(window.w), wanted.h.min(window.h));

        let Some(origin) = placement(pointer, fitted, window) else {
            self.hide_tooltip();
            return;
        };
        let widget = &mut self.cache[tip as usize];

        widget.set_size(fitted);
        widget.set_origin(origin);
        widget.core_mut().set_layout_dirty(false);
        self.needs_full_redraw = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 100 by 20 tooltip in a 300 by 200 window, placed for a pointer at (`x`, `y`).
    fn placed(x: i32, y: i32) -> Option<Point> {
        placement(point(x, y), size(100, 20), size(300, 200))
    }

    #[test]
    fn it_goes_below_the_pointer() {
        assert_eq!(placed(78, 34), Some(point(60, 58)));
    }

    #[test]
    fn it_stays_inside_the_side_edges() {
        assert_eq!(placed(2, 34), Some(point(0, 58)));
        assert_eq!(placed(299, 34), Some(point(200, 58)));
    }

    #[test]
    fn it_goes_above_the_pointer_at_the_bottom() {
        assert_eq!(placed(78, 199), Some(point(60, 175)));
    }

    #[test]
    fn it_goes_beside_the_pointer_in_a_short_window() {
        let window = size(300, 30);

        assert_eq!(
            placement(point(10, 15), size(100, 20), window),
            Some(point(26, 10))
        );
        assert_eq!(
            placement(point(290, 15), size(100, 20), window),
            Some(point(186, 10))
        );
    }

    #[test]
    fn it_is_not_shown_when_it_cannot_clear_the_pointer() {
        assert_eq!(placement(point(50, 15), size(100, 20), size(100, 30)), None);
        assert_eq!(placement(point(5, 5), size(0, 20), size(100, 100)), None);
    }

    #[test]
    fn every_place_is_inside_the_window_and_clear_of_the_pointer() {
        for x in 0..300 {
            for y in 0..200 {
                let at = placed(x, y).expect("the window is large enough");

                assert!(at.x >= 0 && at.y >= 0 && at.x + 100 <= 300 && at.y + 20 <= 200);
                assert!(
                    x < at.x || x >= at.x + 100 || y < at.y || y >= at.y + 20,
                    "covers ({x}, {y})"
                );
            }
        }
    }
}
