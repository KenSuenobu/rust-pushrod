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
//! - **Keys** go to the focused `Widget` instead when it is inside the top pop-up, such as a
//!   text field in a popover; they still bubble to the pop-up.
//! - **A mouse press outside** every open pop-up and outside every pop-up's owner closes all of
//!   them.  The press is then delivered as usual, so one click both closes a menu and reaches
//!   the `Widget` that was clicked.
//! - **A modal pop-up** ([`WidgetCache::open_modal_popup`]) instead blocks the rest of the
//!   window: an outside press closes nothing and reaches no `Widget`, and only the pop-up's
//!   own `Widget`s take focus.  It draws no backdrop; it closes only when it is closed
//!   explicitly (for example on Escape).
//! - **A passive pop-up** ([`WidgetCache::open_passive_popup`]) instead takes no keys: they go
//!   where they would without it, so the user can keep typing in a text field while a list of
//!   suggestions is open under it.
//! - **Hiding the owner** (or one of its ancestors) closes the pop-up at the start of the next
//!   frame.
//! - **Closing** asks both the owner and the pop-up itself to arrange their parts again, so a
//!   composite pop-up notices in `sync_parts` that it was closed by an outside press.
//!
//! Opening queues [`EngineEvent::MenuOpened`] and closing queues [`EngineEvent::MenuClosed`].

use super::WidgetCache;
use crate::error::{Error, Result};
use crate::event::{EngineEvent, Event};
use crate::widget::{ROOT_WIDGET_ID, WidgetId};

/// What an open pop-up does to the input of the rest of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PopupKind {
    /// Takes the keys; an outside press closes it.
    Normal,
    /// Takes the keys and blocks the rest of the window (see
    /// [`WidgetCache::open_modal_popup`]).
    Modal,
    /// Leaves the keys alone; an outside press closes it (see
    /// [`WidgetCache::open_passive_popup`]).
    Passive,
}

/// One open pop-up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PopupFrame {
    /// The pop-up's `Widget`.
    popup: WidgetId,
    /// The `Widget` that opened it; presses inside the owner do not close the pop-up.
    owner: WidgetId,
    /// What it does to the input of the rest of the window.
    kind: PopupKind,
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
        self.push_popup(popup, owner, PopupKind::Normal)
    }

    /// Opens a pop-up that takes no keys: like [`WidgetCache::open_popup`], but key presses still
    /// go where they would without it, usually to the focused `Widget`.  Use it for a list of
    /// suggestions under a text field, where the user keeps typing while the list is open.  The
    /// owner decides which keys act on the pop-up, for example in the capture phase (see
    /// [`Widget::handles_capture`](crate::widget::Widget::handles_capture)).  Queues
    /// [`EngineEvent::MenuOpened`].
    ///
    /// # Arguments
    ///
    /// * `popup` - The `Widget` to open, usually hidden until now, with
    ///   [`Behavior::OVERLAY`](crate::widget::Behavior::OVERLAY).
    /// * `owner` - The `Widget` that owns it; a press inside the owner leaves the pop-up open.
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
    /// let field = cache.add(Box::new(RootWidget::new(size(120, 20))));
    ///
    /// let mut list = RootWidget::new(size(120, 60));
    /// list.set_behavior(Behavior::OVERLAY);
    /// list.set_hidden(true);
    /// let list = cache.add_child(field, Box::new(list));
    ///
    /// cache.open_passive_popup(list, field).unwrap();
    /// assert!(cache.is_popup_open(list));
    /// ```
    pub fn open_passive_popup(&mut self, popup: WidgetId, owner: WidgetId) -> Result<()> {
        self.push_popup(popup, owner, PopupKind::Passive)
    }

    /// Opens a modal pop-up: like [`WidgetCache::open_popup`], but until it closes the rest of
    /// the window is blocked.  A mouse press outside it closes nothing and reaches no `Widget`,
    /// and only `Widget`s inside it can take focus (see [`WidgetCache::is_inert`]).  No backdrop
    /// is drawn.  It closes only through [`WidgetCache::close_popup`] or
    /// [`WidgetCache::close_popups`].  Queues [`EngineEvent::MenuOpened`].
    ///
    /// # Arguments
    ///
    /// * `popup` - The `Widget` to open, usually hidden until now, with
    ///   [`Behavior::OVERLAY`](crate::widget::Behavior::OVERLAY).
    /// * `owner` - The `Widget` that owns it, such as the control that opened it.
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
    /// let button = cache.add(Box::new(RootWidget::new(size(80, 20))));
    ///
    /// let mut panel = RootWidget::new(size(100, 60));
    /// panel.set_behavior(Behavior::OVERLAY);
    /// panel.set_hidden(true);
    /// let panel = cache.add(Box::new(panel));
    ///
    /// cache.open_modal_popup(panel, button).unwrap();
    /// assert_eq!(cache.top_modal_popup(), Some(panel));
    /// assert!(cache.is_inert(button));
    /// assert!(!cache.is_inert(panel));
    /// ```
    pub fn open_modal_popup(&mut self, popup: WidgetId, owner: WidgetId) -> Result<()> {
        self.push_popup(popup, owner, PopupKind::Modal)
    }

    /// Checks and opens a pop-up of any kind.  See [`WidgetCache::open_popup`].
    ///
    /// # Arguments
    ///
    /// * `popup` - The `Widget` to open.
    /// * `owner` - The `Widget` that owns it.
    /// * `kind` - What it does to the input of the rest of the window.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the pop-up is open.
    ///
    /// # Errors
    ///
    /// As [`WidgetCache::open_popup`].
    fn push_popup(&mut self, popup: WidgetId, owner: WidgetId, kind: PopupKind) -> Result<()> {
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
        self.popups.push(PopupFrame { popup, owner, kind });
        self.needs_full_redraw = true;
        self.queue_event(Event::Engine(EngineEvent::MenuOpened { id: popup, owner }));

        Ok(())
    }

    /// Closes a pop-up and every pop-up opened after it (its submenus): each is hidden again and
    /// queues [`EngineEvent::MenuClosed`], the last opened first.  Each closed pop-up, and its
    /// owner, is asked to arrange its parts again, so a composite can bring itself up to date.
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
                widget.request_arrange_parts();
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
    /// The pop-ups, the first opened first; the last one that is not passive receives the keys.
    pub fn open_popups(&self) -> Vec<WidgetId> {
        self.popups.iter().map(|frame| frame.popup).collect()
    }

    /// Returns the pop-up on top, which receives the keys unless it is passive (see
    /// [`WidgetCache::open_passive_popup`]).
    ///
    /// # Returns
    ///
    /// The most recently opened pop-up that is still open, or `None` when none is open.
    pub fn top_popup(&self) -> Option<WidgetId> {
        self.popups.last().map(|frame| frame.popup)
    }

    /// Returns the modal pop-up that blocks the rest of the window.
    ///
    /// # Returns
    ///
    /// The most recently opened modal pop-up that is still open (see
    /// [`WidgetCache::open_modal_popup`]), or `None` when none is open.
    pub fn top_modal_popup(&self) -> Option<WidgetId> {
        self.popups
            .iter()
            .rev()
            .find(|frame| frame.kind == PopupKind::Modal)
            .map(|frame| frame.popup)
    }

    /// Returns the pop-up that receives the keys.
    ///
    /// # Returns
    ///
    /// The most recently opened pop-up that is still open and is not passive (see
    /// [`WidgetCache::open_passive_popup`]), or `None` when none is open.
    pub(super) fn key_popup(&self) -> Option<WidgetId> {
        self.popups
            .iter()
            .rev()
            .find(|frame| frame.kind != PopupKind::Passive)
            .map(|frame| frame.popup)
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

    /// Closes every pop-up when the mouse is pressed outside all of them and their owners,
    /// unless a modal pop-up is open.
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

        // A modal pop-up is closed only explicitly; the press is blocked by `is_inert` instead.
        if !inside && self.top_modal_popup().is_none() {
            self.close_popups();
        }
    }

    /// Returns whether a context menu can be requested over a `Widget`: it exists, is not
    /// blocked by a modal pop-up (see [`WidgetCache::is_inert`]), and is not inside an open
    /// pop-up (a menu has no context menu of its own).
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget` under the pointer or holding the keyboard.
    ///
    /// # Returns
    ///
    /// `true` if [`Event::ContextMenuRequested`] may be emitted for it.
    pub(super) fn is_context_target(&self, id: WidgetId) -> bool {
        if self.get(id).is_none() || self.is_inert(id) {
            return false;
        }

        let mut path = vec![id];

        path.extend(self.ancestors(id));

        !self.popups.iter().any(|frame| path.contains(&frame.popup))
    }

    /// Closes each pop-up whose owner, or one of the owner's ancestors, is hidden: a pop-up
    /// never outlives the control it belongs to.  The cache calls this at the start of every
    /// frame; with no pop-up open it does nothing.
    pub(crate) fn close_popups_of_hidden_owners(&mut self) {
        let hidden = self.popups.iter().map(|frame| frame.owner).find(|&owner| {
            std::iter::once(owner)
                .chain(self.ancestors(owner))
                .any(|id| self.get(id).is_some_and(|widget| widget.is_hidden()))
        });

        if let Some(owner) = hidden
            && let Some(frame) = self.popups.iter().find(|frame| frame.owner == owner)
        {
            let popup = frame.popup;

            self.close_popup(popup);
            // Closing may have revealed another frame whose owner is hidden too.
            self.close_popups_of_hidden_owners();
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
