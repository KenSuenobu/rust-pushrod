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

//! Resolving each `Widget`'s layout direction: left to right or right to left.  See the
//! [`direction`](crate::layout::direction) module.

use super::WidgetCache;
use crate::error::{Error, Result};
use crate::event::{EngineEvent, Event};
use crate::layout::LayoutDirection;
use crate::widget::{ROOT_WIDGET_ID, Widget, WidgetId};
use std::collections::HashSet;

impl WidgetCache {
    /// Returns the direction of every `Widget` that chooses none and whose ancestors choose
    /// none.
    ///
    /// # Returns
    ///
    /// The direction; [`LayoutDirection::FromLocale`] until
    /// [`set_layout_direction`](WidgetCache::set_layout_direction) is called.
    pub fn layout_direction(&self) -> LayoutDirection {
        self.direction
    }

    /// Sets the direction of every `Widget` that chooses none and whose ancestors choose none,
    /// then resolves every `Widget` again.  A `Widget` that turned around is told
    /// ([`Widget::layout_direction_changed`]), laid out again, and repainted, and
    /// [`EngineEvent::LayoutDirectionChanged`] is queued for the top of each subtree that
    /// turned around.  The engine's
    /// [`set_layout_direction`](crate::engine::Engine::set_layout_direction) calls it.
    ///
    /// # Arguments
    ///
    /// * `direction` - The new direction.
    ///
    /// # Returns
    ///
    /// `true` if any `Widget` turned around.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::cache::WidgetCache;
    /// use pushrod::geometry::size;
    /// use pushrod::layout::LayoutDirection;
    /// use pushrod::root_widget::RootWidget;
    /// use pushrod::widget::Widget;
    ///
    /// let mut cache = WidgetCache::new();
    /// cache.add(Box::new(RootWidget::new(size(320, 200))));
    /// let panel = cache.add(Box::new(RootWidget::new(size(100, 100))));
    ///
    /// assert!(cache.set_layout_direction(LayoutDirection::Rtl));
    /// assert!(cache.get(panel).unwrap().is_rtl());
    /// ```
    pub fn set_layout_direction(&mut self, direction: LayoutDirection) -> bool {
        self.direction = direction;

        self.resolve_directions(ROOT_WIDGET_ID)
    }

    /// Chooses the direction of one `Widget` and its descendants, overriding the engine's, then
    /// resolves them again like
    /// [`set_layout_direction`](WidgetCache::set_layout_direction).
    ///
    /// # Arguments
    ///
    /// * `id` - The ID of the `Widget`.
    /// * `direction` - The direction, or `None` to follow the parent again.
    ///
    /// # Returns
    ///
    /// `true` if any `Widget` turned around.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `id` does not exist or was removed.
    pub fn set_widget_direction(
        &mut self,
        id: WidgetId,
        direction: Option<LayoutDirection>,
    ) -> Result<bool> {
        let widget = self.get_mut(id).ok_or(Error::UnknownWidget { id })?;

        widget.set_layout_direction(direction);

        Ok(self.resolve_directions(id))
    }

    /// Decides whether a `Widget` is right to left: its own direction if it has one, otherwise
    /// its parent's, and the cache's for the root.
    ///
    /// # Arguments
    ///
    /// * `widget` - The `Widget`.
    /// * `parent` - The ID of its parent; the `Widget`'s own ID for the root.
    ///
    /// # Returns
    ///
    /// `true` when the `Widget` is right to left.
    pub(super) fn resolve_direction(&self, widget: &dyn Widget, parent: WidgetId) -> bool {
        let locale = crate::locale::current();

        match widget.layout_direction() {
            Some(direction) => direction.is_rtl(&locale),
            None if parent == widget.get_id() => self.direction.is_rtl(&locale),
            None => self
                .cache
                .get(parent as usize)
                .is_some_and(|parent| parent.is_rtl()),
        }
    }

    /// Resolves the direction of a `Widget` and its descendants again.  Each `Widget` that
    /// turned around is told, repainted, laid out again if it has a layout, and has its parts
    /// arranged again if it is a composite.  [`EngineEvent::LayoutDirectionChanged`] is queued
    /// for each one whose parent did not turn around.
    ///
    /// # Arguments
    ///
    /// * `start` - The top of the subtree.
    ///
    /// # Returns
    ///
    /// `true` if any `Widget` turned around.
    pub(super) fn resolve_directions(&mut self, start: WidgetId) -> bool {
        if self.get(start).is_none() {
            return false;
        }

        let mut changed = HashSet::new();
        let mut events = Vec::new();
        let mut stack = vec![start];

        while let Some(id) = stack.pop() {
            if self.removed.contains(&id) {
                continue;
            }

            let parent = self.cache[id as usize].get_parent();
            let rtl = self.resolve_direction(self.cache[id as usize].as_ref(), parent);

            if rtl != self.cache[id as usize].is_rtl() {
                let widget = &mut self.cache[id as usize];

                widget.core_mut().rtl = rtl;
                widget.layout_direction_changed();
                widget.set_invalidated(true);

                if widget.has_layout() {
                    widget.request_layout();
                }

                if widget.as_composite().is_some() {
                    widget.request_arrange_parts();
                }

                if id == parent || !changed.contains(&parent) {
                    events.push(Event::Engine(EngineEvent::LayoutDirectionChanged {
                        widget: id,
                        rtl,
                    }));
                }

                changed.insert(id);
            }

            stack.extend(self.children[id as usize].iter().rev());
        }

        if changed.is_empty() {
            return false;
        }

        self.needs_full_redraw = true;

        for event in events {
            self.queue_event(event);
        }

        true
    }
}
