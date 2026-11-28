// Popup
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

//! Pop-ups for the [`WidgetCache`]: menus and other `Widget`s that open above the window's
//! content and close again when the user looks elsewhere.
//!
//! A pop-up is an ordinary hidden `Widget` with [`Behavior::OVERLAY`](crate::widget::Behavior),
//! so it is not clipped by its parent and is drawn in the overlay layer, above every `Widget`
//! that is not an overlay.  The cache keeps a stack of the open pop-ups:
//!
//! ```text
//!   open_popup(file_menu, menu_bar)        stack: [file_menu]
//!   open_popup(recent_menu, file_menu)     stack: [file_menu, recent_menu]   <- gets the keys
//!   close_popup(file_menu)                 stack: []      (closes recent_menu too)
//! ```
//!
//! While a pop-up is open:
//!
//! - **Keys** go to the top pop-up first (and bubble to its parents) instead of the focused
//!   `Widget`.  The focus itself does not move.
//! - **A mouse press outside** every open pop-up and outside every pop-up's owner closes all of
//!   them.  The press is then delivered as usual, so one click both closes a menu and reaches
//!   the `Widget` that was clicked.
//!
//! Opening queues [`EngineEvent::MenuOpened`] and closing queues [`EngineEvent::MenuClosed`].

use super::WidgetCache;
use crate::error::{Error, Result};
use crate::event::{EngineEvent, Event};
use crate::widget::{ROOT_WIDGET_ID, WidgetId};

/// One open pop-up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PopupFrame {
    /// The pop-up's `Widget`.
    popup: WidgetId,
    /// The `Widget` that opened it; presses inside the owner do not close the pop-up.
    owner: WidgetId,
}

impl WidgetCache {
    /// Opens a pop-up: shows it, puts it on top of the stack of open pop-ups, and queues
    /// [`EngineEvent::MenuOpened`].
    ///
    /// Give the pop-up [`Behavior::OVERLAY`](crate::widget::Behavior) so it is drawn above the
    /// other `Widget`s and is not clipped by its parent.  Until it closes, it receives the keys,
    /// and a mouse press outside every open pop-up and their owners closes it.
    ///
    /// # Arguments
    ///
    /// * `popup` - The `Widget` to open, usually hidden until now.
    /// * `owner` - The `Widget` that owns the pop-up (a menu bar, or the menu a submenu belongs
    ///   to).  A press on the owner or inside it leaves the pop-up open, so the owner decides
    ///   what the press does.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the pop-up is open.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `popup` or `owner` does not exist or was removed.
    /// [`Error::Tree`] if `popup` is the window's root `Widget` or is already open.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::cache::WidgetCache;
    /// use pushrod::geometry::size;
    /// use pushrod::root_widget::RootWidget;
    /// use pushrod::widget::{Behavior, Widget};
    ///
    /// let mut cache = WidgetCache::new();
    /// cache.add(Box::new(RootWidget::new(size(320, 200))));
    /// let bar = cache.add(Box::new(RootWidget::new(size(320, 20))));
    ///
    /// let mut menu = RootWidget::new(size(100, 60));
    /// menu.set_behavior(Behavior::OVERLAY);
    /// menu.set_hidden(true);
    /// let menu = cache.add_child(bar, Box::new(menu));
    ///
    /// cache.open_popup(menu, bar).unwrap();
    /// assert_eq!(cache.top_popup(), Some(menu));
    /// assert!(!cache.get(menu).unwrap().is_hidden());
    ///
    /// cache.close_popup(menu);
    /// assert!(cache.get(menu).unwrap().is_hidden());
    /// ```
    pub fn open_popup(&mut self, popup: WidgetId, owner: WidgetId) -> Result<()> {
        if self.get(popup).is_none() {
            return Err(Error::UnknownWidget { id: popup });
        }

        if self.get(owner).is_none() {
            return Err(Error::UnknownWidget { id: owner });
        }

        if popup == ROOT_WIDGET_ID {
            return Err(Error::tree(popup, "the root cannot be a pop-up"));
        }

        if self.is_popup_open(popup) {
            return Err(Error::tree(popup, "already open as a pop-up"));
        }

        self.show_subtree(popup);
        self.popups.push(PopupFrame { popup, owner });
        self.needs_full_redraw = true;
        self.queue_event(Event::Engine(EngineEvent::MenuOpened { id: popup, owner }));

        Ok(())
    }

    /// Closes a pop-up and every pop-up opened after it (its submenus): each is hidden again and
    /// queues [`EngineEvent::MenuClosed`], the last opened first.  Each closed pop-up's owner is
    /// asked to arrange its parts again, so a composite owner can bring itself up to date.
    ///
    /// # Arguments
    ///
    /// * `popup` - The pop-up to close.
    ///
    /// # Returns
    ///
    /// `true` if the pop-up was open.
    pub fn close_popup(&mut self, popup: WidgetId) -> bool {
        let Some(index) = self.popups.iter().position(|frame| frame.popup == popup) else {
            return false;
        };

        for frame in self.popups.split_off(index).into_iter().rev() {
            if let Some(widget) = self.get_mut(frame.popup) {
                widget.set_hidden(true);
            }

            if let Some(owner) = self.get_mut(frame.owner) {
                owner.request_arrange_parts();
            }

            self.queue_event(Event::Engine(EngineEvent::MenuClosed { id: frame.popup }));
        }

        self.needs_full_redraw = true;

        true
    }

    /// Closes every open pop-up.  See [`WidgetCache::close_popup`].
    ///
    /// # Returns
    ///
    /// `true` if any pop-up was open.
    pub fn close_popups(&mut self) -> bool {
        match self.popups.first() {
            Some(frame) => self.close_popup(frame.popup),
            None => false,
        }
    }

    /// Returns the open pop-ups.
    ///
    /// # Returns
    ///
    /// The pop-ups, the first opened first; the last one receives the keys.
    pub fn open_popups(&self) -> Vec<WidgetId> {
        self.popups.iter().map(|frame| frame.popup).collect()
    }

    /// Returns the pop-up that receives the keys.
    ///
    /// # Returns
    ///
    /// The most recently opened pop-up that is still open, or `None` when none is open.
    pub fn top_popup(&self) -> Option<WidgetId> {
        self.popups.last().map(|frame| frame.popup)
    }

    /// Returns whether a `Widget` is open as a pop-up.
    ///
    /// # Arguments
    ///
    /// * `id` - The ID of the `Widget`.
    ///
    /// # Returns
    ///
    /// `true` between [`WidgetCache::open_popup`] and the pop-up's closing.
    pub fn is_popup_open(&self, id: WidgetId) -> bool {
        self.popups.iter().any(|frame| frame.popup == id)
    }

    /// Closes every pop-up when the mouse is pressed outside all of them and their owners.
    ///
    /// # Arguments
    ///
    /// * `target` - The `Widget` under the pointer when the button went down.
    pub(super) fn close_popups_for_press(&mut self, target: WidgetId) {
        if self.popups.is_empty() {
            return;
        }

        let mut path = vec![target];

        path.extend(self.ancestors(target));

        let inside = self
            .popups
            .iter()
            .any(|frame| path.contains(&frame.popup) || path.contains(&frame.owner));

        if !inside {
            self.close_popups();
        }
    }

    /// Forgets a pop-up that was removed from the tree, and the pop-ups a removed `Widget`
    /// owned.  No event is queued: the removal already emitted [`EngineEvent::WidgetRemoved`].
    ///
    /// # Arguments
    ///
    /// * `id` - A removed `Widget`.
    pub(super) fn forget_popup(&mut self, id: WidgetId) {
        self.popups
            .retain(|frame| frame.popup != id && frame.owner != id);
    }
}
