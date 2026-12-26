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

//! The pages of containers with a [`Stack`] layout: which one shows, and hiding the others.

use super::WidgetCache;
use crate::error::{Error, Result};
use crate::event::{EngineEvent, Event};
use crate::layout::Stack;
use crate::widget::WidgetId;

impl WidgetCache {
    /// Shows one page of a container with a [`Stack`] layout and hides its other children, which
    /// keep their state.  Call it to move a wizard or a settings window to another page.
    ///
    /// The keyboard focus is cleared if it was on a page that is now hidden, and
    /// [`EngineEvent::PageChanged`] is queued if another page shows than before.
    ///
    /// # Arguments
    ///
    /// * `container` - The container with the stack layout.
    /// * `index` - The page's number: its place among the container's children, from `0`.
    ///
    /// # Returns
    ///
    /// `true` if another page shows now, `false` if that page already did.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnknownWidget`] if there is no `container`, and [`Error::Property`] if it
    /// has no stack layout or no page `index`.
    pub fn set_current(&mut self, container: WidgetId, index: usize) -> Result<bool> {
        if self.get(container).is_none() {
            return Err(Error::UnknownWidget { id: container });
        }

        let pages = self.pages(container);
        let refuse = |message: String| Error::Property {
            name: "current".to_string(),
            message,
        };
        let Some(stack) = self.stack(container) else {
            return Err(refuse(format!("widget {container} has no stack layout")));
        };
        let before = stack
            .shown()
            .or_else(|| stack.index_in(&pages).map(|i| pages[i]));
        let Some(&page) = pages.get(index) else {
            return Err(refuse(format!(
                "widget {container} has no page {index}: it has {}",
                pages.len()
            )));
        };

        stack.record(index, page);
        self.show_page(container, &pages, page);

        let changed = before != Some(page);

        if changed {
            self.queue_event(Event::Engine(EngineEvent::PageChanged { container, index }));
        }

        Ok(changed)
    }

    /// Returns which page a container with a [`Stack`] layout shows.
    ///
    /// # Arguments
    ///
    /// * `container` - The container with the stack layout.
    ///
    /// # Returns
    ///
    /// The page's number, from `0`, or `None` if there is no such container, it has no stack
    /// layout, or it has no children.
    pub fn current(&self, container: WidgetId) -> Option<usize> {
        self.stack(container)?.index_in(&self.pages(container))
    }

    /// Hides every page but the one that shows in each container with a stack layout, so pages
    /// added or removed since the last frame are taken into account.  Queues
    /// [`EngineEvent::PageChanged`] for a container whose shown page was removed.
    pub(super) fn sync_stacks(&mut self) {
        for container in 0..self.len() as WidgetId {
            if self.stack(container).is_none() {
                continue;
            }

            let pages = self.pages(container);
            let Some(stack) = self.stack(container) else {
                continue;
            };
            let Some(index) = stack.index_in(&pages) else {
                continue;
            };
            let page = pages[index];
            let before = stack.shown();

            stack.record(index, page);
            self.show_page(container, &pages, page);

            if before.is_some_and(|before| before != page) {
                self.queue_event(Event::Engine(EngineEvent::PageChanged { container, index }));
            }
        }
    }

    /// Returns the children a stack layout treats as pages: all of them, hidden or not, except
    /// the tooltip box and the drag image, which float by the pointer.
    ///
    /// # Arguments
    ///
    /// * `container` - The container.
    ///
    /// # Returns
    ///
    /// The pages, in order.
    fn pages(&self, container: WidgetId) -> Vec<WidgetId> {
        self.children_of(container)
            .iter()
            .copied()
            .filter(|&id| Some(id) != self.tooltip_box() && Some(id) != self.active_drag_image())
            .collect()
    }

    /// Returns a container's stack layout.
    ///
    /// # Arguments
    ///
    /// * `container` - The container.
    ///
    /// # Returns
    ///
    /// The stack, or `None` if the container has another layout or none.
    pub(super) fn stack(&self, container: WidgetId) -> Option<&Stack> {
        self.get(container)?.core().layout_ref()?.as_stack()
    }

    /// Shows one page and hides the others, taking the keyboard focus off a hidden one.
    ///
    /// # Arguments
    ///
    /// * `container` - The container.
    /// * `pages` - Its pages.
    /// * `shown` - The page to show.
    fn show_page(&mut self, container: WidgetId, pages: &[WidgetId], shown: WidgetId) {
        for &page in pages {
            if let Some(widget) = self.get_mut(page)
                && widget.is_hidden() != (page != shown)
            {
                widget.set_hidden(page != shown);
            }
        }

        let focus_hidden = self.focused().is_some_and(|focused| {
            let mut current = focused;

            while let Some(widget) = self.get(current) {
                let parent = widget.get_parent();

                if parent == container {
                    return current != shown && pages.contains(&current);
                }

                if parent == current {
                    break;
                }

                current = parent;
            }

            false
        });

        if focus_hidden {
            self.clear_focus();
        }
    }
}
