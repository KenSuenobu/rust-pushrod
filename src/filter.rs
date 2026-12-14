// Event filters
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

//! Event filters: code that sees another `Widget`'s input before the `Widget` does, and may
//! swallow it.
//!
//! A filter watches one `Widget`, a `Widget` with its descendants, or the whole application (see
//! [`FilterTarget`]).  Install it with
//! [`Engine::add_event_filter`](crate::engine::Engine::add_event_filter) and take it out again
//! with [`Engine::remove_event_filter`](crate::engine::Engine::remove_event_filter):
//!
//! ```text
//!   input ──> filters, in installation order ──> capture ──> target ──> bubble
//!                  │
//!                  └── Propagation::Stop: the event is swallowed here
//! ```
//!
//! # Which events filters see
//!
//! Every input event on its way to a `Widget`: pointer presses, releases and motion, pointer
//! entry and exit, the wheel, touches, key presses and releases, typed text, and input method
//! composition.  A filter sees an event once, before any `Widget` on the path, even when the
//! target is disabled, hidden, or does not listen for that kind of event.
//!
//! Filters do not see semantic events (`Clicked`, `ValueChanged`), custom events, broadcasts,
//! engine events, or files dropped from the operating system.  Neither do they see input that
//! reaches no `Widget`: events the run loop's [`EventMask`](crate::event::EventMask) excludes,
//! input dropped while the application is busy, and pointer motion and the release that a
//! drag-and-drop in progress takes for itself.
//!
//! # What swallowing an event does
//!
//! [`Propagation::Stop`] also cancels what the engine itself would have done with the event:
//!
//! - A swallowed **key press** runs no action shortcut and no keyboard rule (Tab, the arrow keys,
//!   Return, Escape, mnemonics).
//! - A swallowed **pointer press** moves no focus, shows no pressed look, closes no pop-up, and
//!   starts no drag.  The pointer is still captured by the `Widget` pressed, so the motion and
//!   the release that follow have the same target, and pass through the filters too.
//! - A swallowed **pointer entry** shows no hovered look.
//!
//! Each swallowed event is reported with
//! [`EngineEvent::EventFiltered`].

use crate::cache::WidgetCache;
use crate::engine::Ui;
use crate::event::{EngineEvent, Event, Propagation};
use crate::widget::WidgetId;

/// What an event filter watches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FilterTarget {
    /// The events whose target is this `Widget`.  The parts of a composite are `Widget`s of their
    /// own, so filter a composite with [`FilterTarget::Subtree`].
    Widget(WidgetId),
    /// The events whose target is this `Widget` or any of its descendants.
    Subtree(WidgetId),
    /// Every input event.
    Application,
}

/// Identifies an installed event filter.  IDs are never reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FilterId(pub u64);

/// An event filter: called with the application state, a [`Ui`] handle, and the event.
pub type EventFilter<S> = Box<dyn FnMut(&mut S, &mut Ui<S>, &Event) -> Propagation>;

/// What the cache calls with each input event and its target before delivering it.
pub(crate) type InputFilter<'a> = dyn FnMut(&mut WidgetCache, WidgetId, &Event) -> Propagation + 'a;

/// The installed filters, in installation order.
pub(crate) struct Filters<S> {
    /// The ID the next filter gets.
    next_id: u64,
    /// Each filter with its ID and what it watches.
    entries: Vec<(FilterId, FilterTarget, EventFilter<S>)>,
}

impl<S> Default for Filters<S> {
    /// Creates an empty list.
    ///
    /// # Returns
    ///
    /// A list with no filters.
    fn default() -> Self {
        Self {
            next_id: 0,
            entries: Vec::new(),
        }
    }
}

impl<S> Filters<S> {
    /// Returns whether no filter is installed.
    ///
    /// # Returns
    ///
    /// `true` if the list is empty.
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Installs a filter after the ones already there.
    ///
    /// # Arguments
    ///
    /// * `target` - What the filter watches.
    /// * `filter` - The filter.
    ///
    /// # Returns
    ///
    /// The new filter's ID.
    pub(crate) fn add(&mut self, target: FilterTarget, filter: EventFilter<S>) -> FilterId {
        let id = FilterId(self.next_id);

        self.next_id += 1;
        self.entries.push((id, target, filter));

        id
    }

    /// Takes out a filter.
    ///
    /// # Arguments
    ///
    /// * `id` - The filter.
    ///
    /// # Returns
    ///
    /// `true` if it was installed.
    pub(crate) fn remove(&mut self, id: FilterId) -> bool {
        let before = self.entries.len();

        self.entries.retain(|(filter, _, _)| *filter != id);

        self.entries.len() != before
    }

    /// Takes out the filters that watch a `Widget` or its subtree, once it is removed from the
    /// window.
    ///
    /// # Arguments
    ///
    /// * `widget` - The removed `Widget`.
    ///
    /// # Returns
    ///
    /// The IDs of the filters taken out, in installation order.
    pub(crate) fn forget(&mut self, widget: WidgetId) -> Vec<FilterId> {
        let watched = [FilterTarget::Widget(widget), FilterTarget::Subtree(widget)];
        let forgotten = self
            .entries
            .iter()
            .filter(|(_, target, _)| watched.contains(target))
            .map(|(id, _, _)| *id)
            .collect();

        self.entries
            .retain(|(_, target, _)| !watched.contains(target));

        forgotten
    }

    /// Offers an event to every filter that watches its target, in installation order, until one
    /// swallows it.  A swallowed event queues [`EngineEvent::EventFiltered`].
    ///
    /// # Arguments
    ///
    /// * `widgets` - The `Widget` tree.
    /// * `target` - The `Widget` the event is for.
    /// * `event` - The event.
    /// * `call` - Runs one filter; it supplies the state and [`Ui`] handle.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] if a filter swallowed the event, otherwise
    /// [`Propagation::Continue`].
    pub(crate) fn run(
        &mut self,
        widgets: &mut WidgetCache,
        target: WidgetId,
        event: &Event,
        mut call: impl FnMut(&mut EventFilter<S>, &mut WidgetCache) -> Propagation,
    ) -> Propagation {
        // Input the run loop's mask excludes reaches no one, filters included.
        if !widgets.loop_accepts(event.kind()) {
            return Propagation::Continue;
        }

        // Worked out once, so a filter that edits the tree does not change who else is asked.
        let ancestors = widgets.ancestors(target);

        for (id, watched, filter) in &mut self.entries {
            let applies = match *watched {
                FilterTarget::Widget(widget) => widget == target,
                FilterTarget::Subtree(root) => root == target || ancestors.contains(&root),
                FilterTarget::Application => true,
            };

            if applies && call(filter, widgets) == Propagation::Stop {
                widgets.queue_event(Event::Engine(EngineEvent::EventFiltered {
                    filter: *id,
                    target,
                    kind: event.kind(),
                }));

                return Propagation::Stop;
            }
        }

        Propagation::Continue
    }
}
