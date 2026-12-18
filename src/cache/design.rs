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

//! Design mode on the `WidgetCache`: the filter that takes the designed form's input, hit
//! testing, the selection, pointer edits, and the overlay.  See the
//! [`design`](crate::design) module.

use super::WidgetCache;
use crate::backend::Backend;
use crate::color::Color;
use crate::design::{
    DESIGN_FILTER, DRAG_THRESHOLD, DesignEdit, DesignMode, Handle, guide_dots, selection_outline,
    snap_axis, snap_to_grid,
};
use crate::drawing_mode::outline_dots;
use crate::error::{Error, Result};
use crate::event::{EngineEvent, Event, Propagation};
use crate::form::loader::apply_layout;
use crate::geometry::{Point, Rect, Size, make_rect, point};
use crate::input::{Modifiers, MouseButton};
use crate::pointer::PointerShape;
use crate::widget::{VisualState, WidgetId};
use std::collections::HashSet;

/// A press in the designed form that may become a move or a resize.
#[derive(Debug, Clone, Copy)]
struct Drag {
    /// The `Widget` pressed.
    widget: WidgetId,
    /// The handle pressed, or `None` when the `Widget` itself was: a move.
    handle: Option<Handle>,
    /// Where the pointer was pressed, in window coordinates.
    start: Point,
    /// The pressed `Widget`'s rectangle at the press, in window coordinates.
    bounds: Rect,
    /// Where the drag would put that rectangle now; `None` until the pointer has traveled
    /// [`DRAG_THRESHOLD`].  For a marquee, the selection rectangle.
    current: Option<Rect>,
    /// The press was on the form's own background: the drag draws a selection rectangle.
    marquee: bool,
    /// The press was the second of a double-click on the `Widget`, which activates it unless it
    /// becomes a drag.
    activates: bool,
}

/// The design mode settings, the selection, and the drag in progress.
#[derive(Debug, Default)]
pub(super) struct DesignState {
    /// The settings; `None` in run mode.
    mode: Option<DesignMode>,
    /// The selected `Widget`s, in the order selected.
    selection: Vec<WidgetId>,
    /// The `Widget`s the designer marked as containers.
    containers: HashSet<WidgetId>,
    /// The press or drag in progress.
    drag: Option<Drag>,
    /// The alignment guides shown, in window coordinates.
    guides: Vec<Rect>,
    /// The edits the pointer made that nobody has taken yet.
    edits: Vec<DesignEdit>,
    /// The selection a marquee adds to: what was selected when Shift was held at the press,
    /// otherwise nothing.
    marquee_base: Vec<WidgetId>,
    /// The `Widget`s a live drag has moved or resized, with the origin and size each had at the
    /// press; empty while nothing follows the pointer.
    live: Vec<(WidgetId, Point, Size)>,
}

impl WidgetCache {
    /// Returns the design mode settings.
    ///
    /// # Returns
    ///
    /// The settings, or `None` in run mode.
    pub fn design_mode(&self) -> Option<&DesignMode> {
        self.design.mode.as_ref()
    }

    /// Turns design mode on for one form, changes its settings, or turns it off.  See the
    /// [`design`](crate::design) module.
    ///
    /// Turning it on (or moving it to another form) clears the selection, takes the keyboard
    /// focus, hover, and mouse capture away from the form's `Widget`s, and makes them inert.
    /// Turning it off clears the selection and gives the `Widget`s their behavior back.  Queues
    /// [`EngineEvent::DesignModeChanged`] when anything changed.
    ///
    /// # Arguments
    ///
    /// * `mode` - The settings, or `None` for run mode.
    ///
    /// # Returns
    ///
    /// `true` if the mode or its settings changed.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if the root the settings name does not exist.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::cache::WidgetCache;
    /// use pushrod::design::DesignMode;
    /// use pushrod::geometry::size;
    /// use pushrod::root_widget::RootWidget;
    ///
    /// let mut cache = WidgetCache::new();
    /// cache.add(Box::new(RootWidget::new(size(320, 200))));
    /// let form = cache.add(Box::new(RootWidget::new(size(100, 100))));
    /// let field = cache.add_child(form, Box::new(RootWidget::new(size(50, 20))));
    ///
    /// assert!(cache.set_design_mode(Some(DesignMode::new(form))).unwrap());
    /// assert!(cache.in_design_mode(field));
    /// assert!(!cache.in_design_mode(0));
    ///
    /// assert!(cache.set_design_mode(None).unwrap());
    /// assert!(!cache.in_design_mode(field));
    /// ```
    pub fn set_design_mode(&mut self, mode: Option<DesignMode>) -> Result<bool> {
        if let Some(settings) = mode
            && self.get(settings.root()).is_none()
        {
            return Err(Error::UnknownWidget {
                id: settings.root(),
            });
        }

        if self.design.mode == mode {
            return Ok(false);
        }

        let moved = self.design.mode.map(|m| m.root()) != mode.map(|m| m.root());

        if moved || mode.is_none() {
            self.design_restore_live();
        }

        if moved {
            self.design.drag = None;
            self.design.guides.clear();
            self.replace_design_selection(Vec::new());
        }

        if let Some(settings) = mode.filter(|_| moved) {
            self.settle_design_form(settings.root());
        }

        self.design.mode = mode;
        self.needs_full_redraw = true;
        self.queue_event(Event::Engine(EngineEvent::DesignModeChanged {
            root: mode.map(|m| m.root()),
        }));
        self.refresh_pointer();

        Ok(true)
    }

    /// Takes the keyboard focus, hover, pressed look, and mouse capture away from a form that is
    /// about to be designed.
    ///
    /// # Arguments
    ///
    /// * `root` - The form's root.
    fn settle_design_form(&mut self, root: WidgetId) {
        let form = self.subtree(root);

        for &id in &form {
            self.set_state_flag(id, VisualState::HOVERED, false);
            self.set_state_flag(id, VisualState::PRESSED, false);
        }

        if self.focused_widget_id.is_some_and(|id| form.contains(&id)) {
            self.clear_focus();
        }

        if self.captured_widget_id.is_some_and(|id| form.contains(&id)) {
            self.captured_widget_id = None;
        }
    }

    /// Returns the root of the designed form.
    ///
    /// # Returns
    ///
    /// The root, or `None` in run mode or once the root has been removed.
    fn design_root(&self) -> Option<WidgetId> {
        self.design
            .mode
            .map(|mode| mode.root())
            .filter(|&root| self.get(root).is_some())
    }

    /// Returns whether a `Widget` is being designed: design mode is on, and the `Widget` is the
    /// designed form's root or inside it.  Such a `Widget` receives no input and is inert (see
    /// [`WidgetCache::is_inert`]).
    ///
    /// # Arguments
    ///
    /// * `id` - The ID of the `Widget`.
    ///
    /// # Returns
    ///
    /// `true` if the `Widget` is in the designed form.
    pub fn in_design_mode(&self, id: WidgetId) -> bool {
        self.design_root()
            .is_some_and(|root| id == root || self.ancestors(id).contains(&root))
    }

    /// Returns whether a `Widget` is a composite's part.  Parts are not selected, moved, or
    /// reparented on their own in design mode: the composite owns them.
    ///
    /// # Arguments
    ///
    /// * `id` - The ID of the `Widget`.
    ///
    /// # Returns
    ///
    /// `true` if the `Widget`'s parent is a composite that lists it as a part.
    pub fn is_part(&self, id: WidgetId) -> bool {
        self.owner_of(id).is_some()
    }

    /// Returns the `Widget` of the designed form at a point, for selecting it.
    ///
    /// Unlike input routing, this finds disabled `Widget`s too.  A hit on a composite's part
    /// returns the composite, since parts are not separately selectable.  Hidden `Widget`s are
    /// not found.
    ///
    /// # Arguments
    ///
    /// * `x` - The horizontal window coordinate, in pixels.
    /// * `y` - The vertical window coordinate, in pixels.
    ///
    /// # Returns
    ///
    /// The top-most `Widget` of the designed form at the point (the form's root if no other is
    /// there), or `None` in run mode, outside the form, or where a `Widget` that is not part of
    /// the form covers it.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::cache::WidgetCache;
    /// use pushrod::design::DesignMode;
    /// use pushrod::geometry::size;
    /// use pushrod::root_widget::RootWidget;
    /// use pushrod::widget::Widget;
    ///
    /// let mut cache = WidgetCache::new();
    /// cache.add(Box::new(RootWidget::new(size(320, 200))));
    /// let form = cache.add(Box::new(RootWidget::new(size(100, 100))));
    /// let mut field = RootWidget::new(size(50, 20));
    ///
    /// field.set_enabled(false);
    /// let field = cache.add_child(form, Box::new(field));
    ///
    /// cache.set_design_mode(Some(DesignMode::new(form))).unwrap();
    ///
    /// assert_eq!(cache.design_hit(10, 10), Some(field)); // disabled, still found
    /// assert_eq!(cache.design_hit(80, 80), Some(form));
    /// assert_eq!(cache.design_hit(200, 150), None);
    /// ```
    pub fn design_hit(&self, x: i32, y: i32) -> Option<WidgetId> {
        self.design_hit_skipping(point(x, y), None)
    }

    /// Finds the designed `Widget` at a point, as [`WidgetCache::design_hit`] does, optionally
    /// looking through one `Widget` and its descendants.
    ///
    /// # Arguments
    ///
    /// * `position` - The point, in window coordinates.
    /// * `skip` - A `Widget` to look through (the one being dragged), or `None`.
    ///
    /// # Returns
    ///
    /// The `Widget`, or `None` if the top-most `Widget` at the point is not in the form.
    fn design_hit_skipping(&self, position: Point, skip: Option<WidgetId>) -> Option<WidgetId> {
        let root = self.design_root()?;
        let skipped = |id: WidgetId| {
            skip.is_some_and(|skip| id == skip || self.ancestors(id).contains(&skip))
        };
        let top = self.draw_order().into_iter().rev().find(|&id| {
            !skipped(id)
                && self
                    .visible_rect(id)
                    .is_some_and(|visible| visible.contains(position.x, position.y))
        })?;

        if !self.in_design_mode(top) {
            return None;
        }

        let mut hit = top;

        while hit != root
            && let Some(owner) = self.owner_of(hit)
        {
            hit = owner;
        }

        Some(hit)
    }

    /// Returns the selected `Widget`s.
    ///
    /// # Returns
    ///
    /// Their IDs, in the order they were selected; empty in run mode.
    pub fn design_selection(&self) -> &[WidgetId] {
        &self.design.selection
    }

    /// Selects `Widget`s of the designed form, replacing the selection.  The overlay draws an
    /// outline and handles around each.  Queues [`EngineEvent::DesignSelectionChanged`] when the
    /// selection changed.
    ///
    /// IDs that are not in the designed form, composite parts, and repeats are left out.
    ///
    /// # Arguments
    ///
    /// * `ids` - The `Widget`s to select; empty to select nothing.
    ///
    /// # Returns
    ///
    /// `true` if the selection changed.
    pub fn set_design_selection(&mut self, ids: &[WidgetId]) -> bool {
        let root = self.design_root();
        let mut selection: Vec<WidgetId> = Vec::new();

        for &id in ids {
            let selectable = self.in_design_mode(id) && (Some(id) == root || !self.is_part(id));

            if selectable && !selection.contains(&id) {
                selection.push(id);
            }
        }

        self.replace_design_selection(selection)
    }

    /// Replaces the selection and announces the change.
    ///
    /// # Arguments
    ///
    /// * `selection` - The new selection.
    ///
    /// # Returns
    ///
    /// `true` if the selection changed.
    fn replace_design_selection(&mut self, selection: Vec<WidgetId>) -> bool {
        if self.design.selection == selection {
            return false;
        }

        self.design.selection = selection.clone();
        self.needs_full_redraw = true;
        self.queue_event(Event::Engine(EngineEvent::DesignSelectionChanged {
            selection,
        }));

        true
    }

    /// Marks a `Widget` as a container for design mode, or takes the mark away.  A `Widget`
    /// dragged in design mode can be dropped into a container, which becomes its parent.
    ///
    /// The designed form's root, every `Widget` with a layout, and every `Widget` that already
    /// has children of its own (not parts) are containers without being marked.  Mark the empty
    /// panels, frames, and group boxes of a form, which nothing else tells apart from a label.
    ///
    /// # Arguments
    ///
    /// * `id` - The ID of the `Widget`.
    /// * `container` - `true` to mark it, `false` to take the mark away.
    pub fn set_design_container(&mut self, id: WidgetId, container: bool) {
        if container {
            self.design.containers.insert(id);
        } else {
            self.design.containers.remove(&id);
        }
    }

    /// Returns whether a dragged `Widget` can be dropped into a `Widget` in design mode.  See
    /// [`WidgetCache::set_design_container`].
    ///
    /// # Arguments
    ///
    /// * `id` - The ID of the `Widget`.
    ///
    /// # Returns
    ///
    /// `true` if the `Widget` is the designed form's root, was marked, has a layout, or has a
    /// child that is not one of its parts.
    pub fn is_design_container(&self, id: WidgetId) -> bool {
        let Some(widget) = self.get(id) else {
            return false;
        };

        self.design_root() == Some(id)
            || self.design.containers.contains(&id)
            || widget.has_layout()
            || self
                .children_of(id)
                .iter()
                .any(|&child| self.owner_of(child).is_none())
    }

    /// Returns a designed `Widget`'s rectangle in window coordinates, where its selection
    /// outline is drawn.
    ///
    /// # Arguments
    ///
    /// * `id` - The ID of the `Widget`.
    ///
    /// # Returns
    ///
    /// The whole rectangle, not cropped to its ancestors; `None` if the `Widget` does not exist
    /// or nothing of it can be seen.
    fn design_bounds(&self, id: WidgetId) -> Option<Rect> {
        self.visible_rect(id)?;

        Some(make_rect(
            self.absolute_origin(id),
            self.get(id)?.get_size(),
        ))
    }

    /// Returns the selection handle at a point.
    ///
    /// # Arguments
    ///
    /// * `x` - The horizontal window coordinate, in pixels.
    /// * `y` - The vertical window coordinate, in pixels.
    ///
    /// # Returns
    ///
    /// The selected `Widget` the handle belongs to and the handle, or `None` if no handle is
    /// there.  Of overlapping handles, the one of the `Widget` selected last wins.  A handle
    /// covered by something drawn over the designed form (a menu, a pop-up, a dialog, or a
    /// `Widget` that comes after the form) is not found there: the press belongs to what
    /// covers it.
    pub fn design_handle_at(&self, x: i32, y: i32) -> Option<(WidgetId, Handle)> {
        self.design_root()?;

        let found = self.design.selection.iter().rev().find_map(|&id| {
            let bounds = self.design_bounds(id)?;

            Handle::ALL
                .into_iter()
                .find(|handle| handle.rect(bounds).contains(x, y))
                .map(|handle| (id, handle))
        })?;

        self.design_overlay_shows_at(x, y).then_some(found)
    }

    /// Returns where in a drawing order the design overlay belongs: after the designed form's
    /// `Widget`s and before everything drawn over them.
    ///
    /// # Arguments
    ///
    /// * `order` - `Widget`s in drawing order: a whole frame's, or one layer's.
    ///
    /// # Returns
    ///
    /// How many of the `Widget`s are drawn before the overlay; `None` in run mode, or if the
    /// form's root is not among them.
    pub(super) fn design_overlay_slot(&self, order: &[WidgetId]) -> Option<usize> {
        let root = self.design_root()?;
        let first = order.iter().position(|&id| id == root)?;

        // The form's `Widget`s follow its root; its pop-ups, drawn later, go over the overlay.
        let form = order[first..]
            .iter()
            .take_while(|&&id| self.in_design_mode(id))
            .count();

        Some(first + form)
    }

    /// Returns whether the design overlay can be seen and pressed at a point: nothing drawn
    /// after the designed form covers it there, and no modal dialog shuts the form out.
    ///
    /// # Arguments
    ///
    /// * `x` - The horizontal window coordinate, in pixels.
    /// * `y` - The vertical window coordinate, in pixels.
    ///
    /// # Returns
    ///
    /// `true` if the top-most `Widget` at the point is in the form or drawn before it.
    fn design_overlay_shows_at(&self, x: i32, y: i32) -> bool {
        let Some(root) = self.design_root() else {
            return false;
        };

        if self
            .top_modal()
            .is_some_and(|modal| root != modal && !self.ancestors(root).contains(&modal))
        {
            return false;
        }

        let order = self.draw_order();
        let Some(slot) = self.design_overlay_slot(&order) else {
            return false;
        };

        order
            .iter()
            .rposition(|&id| {
                self.visible_rect(id)
                    .is_some_and(|visible| visible.contains(x, y))
            })
            .is_none_or(|top| top < slot)
    }

    /// Returns the alignment guides shown while a `Widget` is dragged.
    ///
    /// # Returns
    ///
    /// Each guide as a one-pixel-wide line, in window coordinates; empty when nothing lines up.
    pub fn design_guides(&self) -> &[Rect] {
        &self.design.guides
    }

    /// Shows alignment guides over the designed form while no move or resize is in progress,
    /// such as while a designer drags a new `Widget` from its palette and snaps it to the
    /// form's `Widget`s.  The guides are drawn dotted, as a move's are, and stay until replaced,
    /// cleared with an empty list, or a press in the form starts a drag.
    ///
    /// # Arguments
    ///
    /// * `guides` - Each guide as a one-pixel-wide or one-pixel-high line, in window
    ///   coordinates.
    ///
    /// # Returns
    ///
    /// `true` if the guides were shown; `false` in run mode or while a move or resize is in
    /// progress, whose own guides are kept.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::cache::WidgetCache;
    /// use pushrod::design::DesignMode;
    /// use pushrod::geometry::{Rect, size};
    /// use pushrod::root_widget::RootWidget;
    ///
    /// let mut cache = WidgetCache::new();
    /// cache.add(Box::new(RootWidget::new(size(200, 100))));
    /// let form = cache.add(Box::new(RootWidget::new(size(100, 50))));
    ///
    /// assert!(!cache.show_design_guides(vec![Rect::new(10, 0, 1, 50)]));
    ///
    /// cache.set_design_mode(Some(DesignMode::new(form))).unwrap();
    ///
    /// assert!(cache.show_design_guides(vec![Rect::new(10, 0, 1, 50)]));
    /// assert_eq!(cache.design_guides(), &[Rect::new(10, 0, 1, 50)]);
    /// ```
    pub fn show_design_guides(&mut self, guides: Vec<Rect>) -> bool {
        if self.design_root().is_none() || self.design.drag.is_some_and(|d| d.current.is_some()) {
            return false;
        }

        if self.design.guides != guides {
            self.design.guides = guides;
            self.needs_full_redraw = true;
        }

        true
    }

    /// Returns the outline of the move or resize in progress.
    ///
    /// # Returns
    ///
    /// Where the pressed `Widget` would go if the button were released now, in window
    /// coordinates; `None` when no drag is in progress.
    pub fn design_drag_outline(&self) -> Option<Rect> {
        self.design
            .drag
            .filter(|drag| !drag.marquee)
            .and_then(|drag| drag.current)
    }

    /// Returns the selection rectangle being drawn from the form's background.
    ///
    /// # Returns
    ///
    /// The rectangle, in window coordinates; `None` when no selection rectangle is being drawn.
    pub fn design_marquee_rect(&self) -> Option<Rect> {
        self.design
            .drag
            .filter(|drag| drag.marquee)
            .and_then(|drag| drag.current)
    }

    /// Takes the edits the pointer made in design mode since the last call.  The edits have
    /// already been applied.  The `Engine` records them on its undo stack after every input
    /// event; call this only when driving a `WidgetCache` without an `Engine`.
    ///
    /// # Returns
    ///
    /// The edits, in the order made.
    pub fn take_design_edits(&mut self) -> Vec<DesignEdit> {
        std::mem::take(&mut self.design.edits)
    }

    /// Applies a design edit to the tree: sets the state the edit calls "after".  Queues
    /// [`EngineEvent::DesignChanged`] for each `Widget` changed.  Works in run mode too, so an
    /// undo after leaving design mode still takes the edit back.
    ///
    /// Applications normally push the edit with
    /// [`Ui::push_command`](crate::engine::Ui::push_command) instead, which applies it and makes
    /// it undoable.
    ///
    /// # Arguments
    ///
    /// * `edit` - The edit.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the edit is applied.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if a `Widget` the edit names does not exist, [`Error::Tree`] if a
    /// move in the tree is not possible, and [`Error::Property`] if a property or layout is
    /// rejected.  A group stops at its first failing edit; the edits before it stay applied.  A
    /// container whose new layout is rejected keeps the layout it had.
    pub fn apply_design_edit(&mut self, edit: &DesignEdit) -> Result<()> {
        let (id, kind) = match edit {
            DesignEdit::Group(edits) => {
                for edit in edits {
                    self.apply_design_edit(edit)?;
                }

                return Ok(());
            }
            DesignEdit::Geometry { id, after, .. } => {
                self.get(*id).ok_or(Error::UnknownWidget { id: *id })?;
                self.design_place(*id, *after);

                (*id, edit.kind())
            }
            DesignEdit::Reparent { id, after, .. } => {
                self.reparent(*id, after.parent)?;
                self.set_stacking_index(*id, after.index)?;

                // The size too: a layout in the parent it leaves may have resized it.
                self.design_place(*id, make_rect(after.origin, after.size));

                (*id, edit.kind())
            }
            DesignEdit::Restack { id, after, .. } => {
                self.set_stacking_index(*id, *after)?;

                (*id, edit.kind())
            }
            DesignEdit::Property {
                id, name, after, ..
            } => {
                self.set_property(*id, name, after)?;

                (*id, edit.kind())
            }
            DesignEdit::Layout {
                id,
                before,
                after,
                children,
            } => {
                let widget = self.get_mut(*id).ok_or(Error::UnknownWidget { id: *id })?;

                widget.remove_layout();

                if let Err(message) = apply_layout(widget, after) {
                    // Put the old layout back.
                    let _ = apply_layout(widget, before);

                    return Err(Error::property("layout", message));
                }

                // The children go back to where they were when the edit was built.  With no
                // layout now, that takes back what the old one did to them; with one, it
                // arranges them from the same start as the first time.
                for &(child, place) in children {
                    if self.get(child).is_some_and(|w| w.get_parent() == *id) {
                        self.design_place(child, place);
                    }
                }

                (*id, edit.kind())
            }
            DesignEdit::LayoutParams { id, after, .. } => {
                let widget = self.get_mut(*id).ok_or(Error::UnknownWidget { id: *id })?;

                widget.set_layout_params(*after);

                // The container places the child again.
                let parent = widget.get_parent();

                if let Some(parent) = self.get_mut(parent) {
                    parent.request_layout();
                }

                (*id, edit.kind())
            }
        };

        self.needs_full_redraw = true;

        if let Some(kind) = kind {
            self.queue_event(Event::Engine(EngineEvent::DesignChanged { id, kind }));
        }

        Ok(())
    }

    /// Gives a `Widget` an origin and a size, touching only what differs.  A `Widget` that does
    /// not exist is left alone.
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget`.
    /// * `place` - Its origin (relative to its parent) and size.
    fn design_place(&mut self, id: WidgetId, place: Rect) {
        let Some(widget) = self.get_mut(id) else {
            return;
        };

        if widget.get_origin() != point(place.x, place.y) {
            widget.set_origin(point(place.x, place.y));
        }

        if widget.get_size() != Size::new(place.w, place.h) {
            widget.set_size(Size::new(place.w, place.h));
        }
    }

    /// Forgets a removed `Widget`: it leaves the selection, and a drag of it ends.
    ///
    /// # Arguments
    ///
    /// * `id` - The removed `Widget`.
    pub(super) fn design_forget(&mut self, id: WidgetId) {
        self.design.containers.remove(&id);

        self.design.live.retain(|&(live, _, _)| live != id);

        if self.design.drag.is_some_and(|drag| drag.widget == id) {
            self.design_restore_live();
            self.design.drag = None;
            self.design.guides.clear();
        }

        if self.design.selection.contains(&id) {
            let selection = self
                .design
                .selection
                .iter()
                .copied()
                .filter(|&selected| selected != id)
                .collect();

            self.replace_design_selection(selection);
        }
    }

    /// The design mode event filter: takes every input event meant for the designed form, and
    /// those of a drag in progress, and turns pointer presses, motion, and releases into
    /// selection and edits.  Each event taken queues [`EngineEvent::EventFiltered`] with
    /// [`DESIGN_FILTER`].
    ///
    /// # Arguments
    ///
    /// * `target` - The `Widget` the event is for.
    /// * `event` - The event.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] if design mode took the event, otherwise
    /// [`Propagation::Continue`].
    pub(super) fn design_filter(&mut self, target: WidgetId, event: &Event) -> Propagation {
        if self.design_root().is_none() || !self.loop_accepts(event.kind()) {
            return Propagation::Continue;
        }

        // A handle straddles the outline, so part of it may lie outside the form.  One that a
        // menu, a dialog, or a neighboring `Widget` covers is not found: the press is theirs.
        let on_handle = matches!(
            event,
            Event::PointerPressed { position, .. }
                if self.design_handle_at(position.x, position.y).is_some()
        );

        if !(self.in_design_mode(target) || on_handle || self.design.drag.is_some()) {
            return Propagation::Continue;
        }

        match *event {
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                count,
                ..
            } => self.design_press(position, count),
            Event::PointerMoved { position, .. } => self.design_motion(position),
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } => self.design_release(),
            // The form owns its input, so the request a right click makes anywhere else is made
            // here: a designer opens its widget menu from it.
            Event::PointerPressed {
                button: MouseButton::Right,
                position,
                ..
            } => {
                // Widgets of a designed form are inert, so only a pop-up can cover them.
                self.close_popups();
                self.queue_event(Event::ContextMenuRequested {
                    id: target,
                    position,
                });
            }
            _ => {}
        }

        self.queue_event(Event::Engine(EngineEvent::EventFiltered {
            filter: DESIGN_FILTER,
            target,
            kind: event.kind(),
        }));

        Propagation::Stop
    }

    /// Handles a press in the designed form: a handle starts a resize; a `Widget` is selected
    /// (Shift adds it to or removes it from the selection) and may then be dragged.  A press on
    /// the form's own background selects the form and may then draw a selection rectangle.
    /// With [`DesignMode::selection_only`], a press only selects: no drag or resize starts,
    /// though a selection rectangle still can.
    ///
    /// # Arguments
    ///
    /// * `position` - The pointer, in window coordinates.
    /// * `count` - The click count (1 single, 2 double).
    fn design_press(&mut self, position: Point, count: u8) {
        self.design_restore_live();
        self.design.drag = None;
        self.design.guides.clear();

        let editable = self.design.mode.is_some_and(|mode| mode.is_editable());

        if editable
            && let Some((widget, handle)) = self.design_handle_at(position.x, position.y)
            && let Some(bounds) = self.design_bounds(widget)
        {
            self.design.drag = Some(Drag {
                widget,
                handle: Some(handle),
                start: position,
                bounds,
                current: None,
                marquee: false,
                activates: false,
            });

            return;
        }

        let Some(hit) = self.design_hit(position.x, position.y) else {
            return;
        };
        let mut selection = self.design.selection.clone();
        let shift = self.held_modifiers.intersects(Modifiers::SHIFT);

        // The form's own background: a drag from here draws a selection rectangle.
        if self.design_root() == Some(hit) {
            self.design.marquee_base = if shift {
                selection.iter().copied().filter(|&id| id != hit).collect()
            } else {
                Vec::new()
            };
            self.design.drag = Some(Drag {
                widget: hit,
                handle: None,
                start: position,
                bounds: Rect::new(position.x, position.y, 0, 0),
                current: None,
                marquee: true,
                activates: count == 2 && !shift,
            });
        }

        if shift {
            match selection.iter().position(|&id| id == hit) {
                Some(index) => {
                    selection.remove(index);
                }
                None => selection.push(hit),
            }

            self.replace_design_selection(selection);

            return;
        }

        if !selection.contains(&hit) {
            self.replace_design_selection(vec![hit]);
        }

        // The form itself stays where the designer put it; its handles resize it.
        if editable
            && self.design_root() != Some(hit)
            && let Some(bounds) = self.design_bounds(hit)
        {
            self.design.drag = Some(Drag {
                widget: hit,
                handle: None,
                start: position,
                bounds,
                current: None,
                marquee: false,
                activates: count == 2,
            });
        } else if count == 2 && self.design_root() != Some(hit) {
            // Nothing can be dragged, so there is no release to wait for.
            self.queue_event(Event::Engine(EngineEvent::DesignActivated { id: hit }));
        }
    }

    /// Follows the pointer during a drag: works out where the move or resize would put the
    /// `Widget`, snaps a move to its siblings, and asks for a frame so the overlay shows it.
    /// While the drawing mode is live and the settings follow it, the `Widget`s themselves are
    /// moved or resized there too.  A marquee selects what it encloses.
    ///
    /// # Arguments
    ///
    /// * `position` - The pointer, in window coordinates.
    fn design_motion(&mut self, position: Point) {
        let Some(drag) = self.design.drag else {
            return;
        };
        let (dx, dy) = (position.x - drag.start.x, position.y - drag.start.y);

        if drag.current.is_none() && dx.unsigned_abs().max(dy.unsigned_abs()) < DRAG_THRESHOLD {
            return;
        }

        if drag.marquee {
            self.design_marquee(drag, position);
            return;
        }

        let mut guides = Vec::new();
        let current = match drag.handle {
            Some(handle) => handle.resize(drag.bounds, dx, dy),
            None => {
                let moved = Rect::new(
                    drag.bounds.x.saturating_add(dx),
                    drag.bounds.y.saturating_add(dy),
                    drag.bounds.w,
                    drag.bounds.h,
                );

                self.design_snap(drag.widget, moved, &mut guides)
            }
        };

        if drag.current != Some(current) || self.design.guides != guides {
            self.design.drag = Some(Drag {
                current: Some(current),
                ..drag
            });
            self.design.guides = guides;
            self.needs_full_redraw = true;
        }

        if self.design_live(&drag) {
            self.design_follow(&drag, current);
        } else {
            self.design_restore_live();
        }
    }

    /// Draws a selection rectangle from the press to the pointer, and selects the `Widget`s it
    /// encloses, added to the selection kept at the press.
    ///
    /// # Arguments
    ///
    /// * `drag` - The marquee's press.
    /// * `position` - The pointer, in window coordinates.
    fn design_marquee(&mut self, drag: Drag, position: Point) {
        let marquee = Rect::new(
            drag.start.x.min(position.x),
            drag.start.y.min(position.y),
            drag.start.x.abs_diff(position.x),
            drag.start.y.abs_diff(position.y),
        );

        if drag.current == Some(marquee) {
            return;
        }

        self.design.drag = Some(Drag {
            current: Some(marquee),
            ..drag
        });
        self.needs_full_redraw = true;

        let mut selection = self.design.marquee_base.clone();

        for id in self.design_enclosed(marquee) {
            if !selection.contains(&id) {
                selection.push(id);
            }
        }

        self.replace_design_selection(selection);
    }

    /// Returns the `Widget`s of the designed form that lie wholly inside a rectangle: the
    /// outermost ones only, since a `Widget` inside another selected one moves with it.  The
    /// form's root, hidden `Widget`s, and the parts of composites are left out.
    ///
    /// # Arguments
    ///
    /// * `area` - The rectangle, in window coordinates.
    ///
    /// # Returns
    ///
    /// The `Widget`s, in tree order.
    pub fn design_enclosed(&self, area: Rect) -> Vec<WidgetId> {
        let Some(root) = self.design_root() else {
            return Vec::new();
        };
        let inside = |id: WidgetId| {
            self.design_bounds(id).is_some_and(|b| {
                b.x >= area.x
                    && b.y >= area.y
                    && b.x + b.w as i32 <= area.x + area.w as i32
                    && b.y + b.h as i32 <= area.y + area.h as i32
            })
        };

        self.subtree(root)
            .into_iter()
            .filter(|&id| id != root && !self.is_part(id) && inside(id))
            .filter(|&id| {
                !self
                    .ancestors(id)
                    .iter()
                    .any(|&ancestor| ancestor != root && ancestor != id && inside(ancestor))
            })
            .collect()
    }

    /// Returns the `Widget`s a drag changes: the resized `Widget`, or every `Widget` that
    /// moves.
    ///
    /// # Arguments
    ///
    /// * `drag` - The drag.
    ///
    /// # Returns
    ///
    /// Their IDs.
    fn design_dragged(&self, drag: &Drag) -> Vec<WidgetId> {
        match drag.handle {
            Some(_) => vec![drag.widget],
            None => self.design_movers(drag.widget),
        }
    }

    /// Returns whether a drag shows itself by moving the `Widget`s rather than an outline: the
    /// settings follow the drawing mode, the mode is live, and no layout places the `Widget`s.
    ///
    /// # Arguments
    ///
    /// * `drag` - The drag.
    ///
    /// # Returns
    ///
    /// `true` for a live drag.
    fn design_live(&self, drag: &Drag) -> bool {
        self.design
            .mode
            .is_some_and(|mode| mode.follows_drawing_mode())
            && !self.drawing.state().effective().is_outline()
            && self.design_dragged(drag).iter().all(|&id| {
                self.get(id).is_some_and(|widget| {
                    let parent = widget.get_parent();

                    parent == id || self.get(parent).is_none_or(|p| !p.has_layout())
                })
            })
    }

    /// Moves or resizes the dragged `Widget`s to follow the pointer, remembering where each was
    /// at the press so the release (or a cancelled drag) can put it back first.
    ///
    /// # Arguments
    ///
    /// * `drag` - The drag.
    /// * `current` - Where the drag puts the pressed `Widget`, in window coordinates.
    fn design_follow(&mut self, drag: &Drag, current: Rect) {
        if self.design.live.is_empty() {
            self.design.live = self
                .design_dragged(drag)
                .into_iter()
                .filter_map(|id| {
                    self.get(id)
                        .map(|widget| (id, widget.get_origin(), widget.get_size()))
                })
                .collect();
        }

        let (dx, dy) = (current.x - drag.bounds.x, current.y - drag.bounds.y);

        for (id, origin, extent) in self.design.live.clone() {
            let place = match drag.handle {
                Some(_) => {
                    let parent = self.get(id).map_or(id, |widget| widget.get_parent());

                    if parent == id {
                        current
                    } else {
                        self.design_local(parent, current)
                    }
                }
                None => Rect::new(origin.x + dx, origin.y + dy, extent.w, extent.h),
            };

            self.design_place(id, place);
        }

        self.needs_full_redraw = true;
    }

    /// Puts every `Widget` a live drag moved or resized back where it was at the press.
    fn design_restore_live(&mut self) {
        let live = std::mem::take(&mut self.design.live);

        for &(id, origin, extent) in &live {
            self.design_place(id, Rect::new(origin.x, origin.y, extent.w, extent.h));
        }

        if !live.is_empty() {
            self.needs_full_redraw = true;
        }
    }

    /// Snaps a moved rectangle to the edges and centers of the `Widget`'s siblings and of its
    /// container, and reports the guides to draw.  Along an axis where nothing is near enough,
    /// the rectangle's corner snaps to the container's grid instead, when the settings have one
    /// ([`DesignMode::with_grid`]).  Nothing snaps inside a container with a layout, where the
    /// layout places the children, or while Alt is held.
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget` being moved.
    /// * `moved` - Where the pointer puts it, in window coordinates.
    /// * `guides` - Receives the alignment guides, in window coordinates.
    ///
    /// # Returns
    ///
    /// The rectangle, shifted to line up where something is near enough.
    fn design_snap(&self, id: WidgetId, moved: Rect, guides: &mut Vec<Rect>) -> Rect {
        let distance = self.design.mode.map_or(0, |mode| mode.snap_distance());
        let grid = self.design.mode.map_or(0, |mode| mode.grid());
        let Some(parent) = self.get(id).map(|widget| widget.get_parent()) else {
            return moved;
        };

        if self.held_modifiers.intersects(Modifiers::ALT)
            || (distance == 0 && grid <= 1)
            || self.get(parent).is_none_or(|p| p.has_layout())
        {
            return moved;
        }

        let mut others: Vec<Rect> = self
            .children_of(parent)
            .iter()
            .filter(|&&child| !self.design.selection.contains(&child) && child != id)
            .filter_map(|&child| self.design_bounds(child))
            .collect();

        others.extend(self.design_bounds(parent));

        let columns: Vec<(i32, u32)> = others.iter().map(|r| (r.x, r.w)).collect();
        let rows: Vec<(i32, u32)> = others.iter().map(|r| (r.y, r.h)).collect();
        let across = snap_axis((moved.x, moved.w), &columns, distance);
        let down = snap_axis((moved.y, moved.h), &rows, distance);
        // Where nothing lines up, the corner snaps to the container's grid.
        let local = self.design_local(parent, moved);
        let to_grid = |value: i32| snap_to_grid(value, grid) - value;
        let snapped = Rect::new(
            moved.x + across.map_or_else(|| to_grid(local.x), |snap| snap.delta),
            moved.y + down.map_or_else(|| to_grid(local.y), |snap| snap.delta),
            moved.w,
            moved.h,
        );

        // Each guide runs from the moved `Widget` to the one it lines up with.
        if let Some(snap) = across {
            let other = others[snap.other];
            let top = snapped.y.min(other.y);
            let bottom = (snapped.y + snapped.h as i32).max(other.y + other.h as i32);

            guides.push(Rect::new(snap.line, top, 1, (bottom - top) as u32));
        }

        if let Some(snap) = down {
            let other = others[snap.other];
            let left = snapped.x.min(other.x);
            let right = (snapped.x + snapped.w as i32).max(other.x + other.w as i32);

            guides.push(Rect::new(left, snap.line, (right - left) as u32, 1));
        }

        snapped
    }

    /// Ends a drag: makes the move, resize, reorder, or move to another container, and keeps
    /// the edit for the undo stack.  A press that never became a drag changes nothing; the
    /// second press of a double-click then queues [`EngineEvent::DesignActivated`].
    fn design_release(&mut self) {
        let Some(drag) = self.design.drag.take() else {
            return;
        };

        // The edit is made from where the `Widget`s were at the press.
        self.design_restore_live();
        self.design.guides.clear();
        self.needs_full_redraw = true;

        if drag.activates && drag.current.is_none() {
            self.queue_event(Event::Engine(EngineEvent::DesignActivated {
                id: drag.widget,
            }));
        }

        if drag.marquee {
            self.design.marquee_base.clear();
            return;
        }

        let Some(current) = drag.current else {
            return;
        };
        let edit = match drag.handle {
            Some(_) => self.design_resize_edit(drag.widget, current),
            None => self.design_move_edit(&drag, current),
        };

        match edit {
            Ok(edit) if !edit.is_noop() => match self.apply_design_edit(&edit) {
                Ok(()) => self.design.edits.push(edit),
                Err(error) => log::warn!("design edit not applied: {error}"),
            },
            Ok(_) => {}
            Err(error) => log::warn!("design edit not made: {error}"),
        }
    }

    /// Converts a rectangle in window coordinates to the coordinates of a container's children.
    ///
    /// # Arguments
    ///
    /// * `container` - The container.
    /// * `window` - The rectangle, in window coordinates.
    ///
    /// # Returns
    ///
    /// The rectangle relative to the container, allowing for how far it has scrolled.
    fn design_local(&self, container: WidgetId, window: Rect) -> Rect {
        let origin = self.absolute_origin(container);
        let offset = self
            .get(container)
            .map_or(point(0, 0), |widget| widget.child_offset());

        Rect::new(
            window.x - origin.x + offset.x,
            window.y - origin.y + offset.y,
            window.w,
            window.h,
        )
    }

    /// Builds the edit for a finished resize.
    ///
    /// # Arguments
    ///
    /// * `id` - The resized `Widget`.
    /// * `current` - Its new rectangle, in window coordinates.
    ///
    /// # Returns
    ///
    /// The edit.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if the `Widget` is gone.
    fn design_resize_edit(&self, id: WidgetId, current: Rect) -> Result<DesignEdit> {
        let widget = self.get(id).ok_or(Error::UnknownWidget { id })?;
        let parent = widget.get_parent();

        // The window's root has no parent to be relative to.
        let after = if parent == id {
            current
        } else {
            self.design_local(parent, current)
        };

        DesignEdit::geometry(self, id, after)
    }

    /// Returns the selected `Widget`s a drag moves: every selected `Widget` except the form's
    /// root and those inside another selected `Widget`, which move with it.  The form's root
    /// does not move, so being inside it keeps no `Widget` back.
    ///
    /// # Arguments
    ///
    /// * `pressed` - The `Widget` under the pointer, moved even if it is not selected.
    ///
    /// # Returns
    ///
    /// The `Widget`s to move.
    fn design_movers(&self, pressed: WidgetId) -> Vec<WidgetId> {
        let mut selection = self.design.selection.clone();

        if !selection.contains(&pressed) {
            selection.push(pressed);
        }

        let root = self.design_root();

        selection
            .iter()
            .copied()
            .filter(|&id| {
                root != Some(id)
                    && self.in_design_mode(id)
                    && !self
                        .ancestors(id)
                        .iter()
                        .any(|ancestor| Some(*ancestor) != root && selection.contains(ancestor))
            })
            .collect()
    }

    /// Builds the edit for a finished move.  One `Widget` dropped over another container moves
    /// into it; dropped inside a container with a layout it changes place among the children;
    /// otherwise it moves.  Several selected `Widget`s move together, within their own parents;
    /// those a layout places stay where the layout put them.
    ///
    /// # Arguments
    ///
    /// * `drag` - The drag.
    /// * `current` - The pressed `Widget`'s new rectangle, in window coordinates.
    ///
    /// # Returns
    ///
    /// The edit.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if a `Widget` is gone, and [`Error::Tree`] if it cannot be moved
    /// to the container.
    fn design_move_edit(&self, drag: &Drag, current: Rect) -> Result<DesignEdit> {
        let (dx, dy) = (current.x - drag.bounds.x, current.y - drag.bounds.y);
        let movers = self.design_movers(drag.widget);

        // `current` is the pressed `Widget`'s rectangle, so only that `Widget` is dropped by it.
        // A selected ancestor of the pressed `Widget` moves by the distance instead.
        if let [id] = movers[..]
            && id == drag.widget
        {
            return self.design_drop_edit(id, current, point(drag.start.x + dx, drag.start.y + dy));
        }

        let mut edits = Vec::new();

        for id in movers {
            let widget = self.get(id).ok_or(Error::UnknownWidget { id })?;
            let origin = widget.get_origin();

            // A layout places its own children, so a move there would not last.
            if self
                .get(widget.get_parent())
                .is_some_and(|parent| parent.has_layout())
            {
                continue;
            }

            edits.push(DesignEdit::move_to(
                self,
                id,
                point(origin.x + dx, origin.y + dy),
            )?);
        }

        Ok(DesignEdit::Group(edits))
    }

    /// Builds the edit for one `Widget` dropped at a point.
    ///
    /// # Arguments
    ///
    /// * `id` - The dropped `Widget`.
    /// * `current` - Its new rectangle, in window coordinates.
    /// * `pointer` - Where it was dropped, in window coordinates.
    ///
    /// # Returns
    ///
    /// A reparent, restack, or geometry edit.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if the `Widget` is gone, and [`Error::Tree`] if it cannot be
    /// moved to the container.
    fn design_drop_edit(&self, id: WidgetId, current: Rect, pointer: Point) -> Result<DesignEdit> {
        let parent = self
            .get(id)
            .ok_or(Error::UnknownWidget { id })?
            .get_parent();
        let container = self.design_container_at(pointer, id).unwrap_or(parent);
        let arranged = self.get(container).is_some_and(|c| c.has_layout());

        if container != parent && !self.is_part(id) {
            let index = arranged.then(|| self.design_drop_index(container, id, pointer));
            let local = self.design_local(container, current);

            return DesignEdit::reparent(self, id, container, index, point(local.x, local.y));
        }

        if arranged {
            return DesignEdit::restack(self, id, self.design_drop_index(parent, id, pointer));
        }

        DesignEdit::geometry(self, id, self.design_local(parent, current))
    }

    /// Finds the container a dragged `Widget` would be dropped into.
    ///
    /// # Arguments
    ///
    /// * `position` - The pointer, in window coordinates.
    /// * `dragged` - The `Widget` being dragged, which is looked through.
    ///
    /// # Returns
    ///
    /// The nearest container at or above the `Widget` under the pointer, or `None` outside the
    /// designed form.
    fn design_container_at(&self, position: Point, dragged: WidgetId) -> Option<WidgetId> {
        let mut current = self.design_hit_skipping(position, Some(dragged))?;

        while !self.is_design_container(current) {
            current = self.get(current)?.get_parent();
        }

        Some(current)
    }

    /// Works out where among a container's children a dropped `Widget` goes: before the first
    /// child whose center lies past the pointer, along a row's width or a column's height.  A
    /// row in a right-to-left container is read from the right.
    ///
    /// # Arguments
    ///
    /// * `container` - The container, which has a layout.
    /// * `dragged` - The dropped `Widget`, which is not counted.
    /// * `pointer` - Where it was dropped, in window coordinates.
    ///
    /// # Returns
    ///
    /// The position among the container's other children.
    fn design_drop_index(&self, container: WidgetId, dragged: WidgetId, pointer: Point) -> usize {
        // Kind 2 is a row (see `docs/FORM_FORMAT.md`); everything else runs top to bottom.
        let across = self
            .get(container)
            .and_then(|widget| widget.core().layout_ref())
            .and_then(|layout| layout.form_spec())
            .is_some_and(|(kind, _)| kind == 2);
        let others: Vec<WidgetId> = self
            .children_of(container)
            .iter()
            .copied()
            .filter(|&child| child != dragged)
            .collect();

        // A right-to-left container arranges a row from the right, so the first child is the
        // rightmost.
        let mirrored = self.get(container).is_some_and(|widget| {
            widget.is_rtl()
                && widget
                    .core()
                    .layout_ref()
                    .is_some_and(|layout| layout.mirrors())
        });

        others
            .iter()
            .position(|&child| {
                self.design_bounds(child).is_some_and(|bounds| {
                    if across {
                        let center = bounds.x + (bounds.w / 2) as i32;

                        if mirrored {
                            pointer.x > center
                        } else {
                            pointer.x < center
                        }
                    } else {
                        pointer.y < bounds.y + (bounds.h / 2) as i32
                    }
                })
            })
            .unwrap_or(others.len())
    }

    /// Returns the pointer shape design mode asks for.
    ///
    /// # Arguments
    ///
    /// * `position` - The pointer, in window coordinates, if it is in the window.
    ///
    /// # Returns
    ///
    /// A resize shape over a handle or during a resize, the move shape during a move, and
    /// `None` otherwise, as over a handle that something drawn over the form covers.
    pub(super) fn design_pointer_shape(&self, position: Option<Point>) -> Option<PointerShape> {
        self.design_root()?;

        if let Some(drag) = self.design.drag.filter(|drag| !drag.marquee) {
            return match drag.handle {
                Some(handle) => Some(handle.pointer_shape()),
                None => drag.current.map(|_| PointerShape::Move),
            };
        }

        let position = position?;

        self.design_handle_at(position.x, position.y)
            .map(|(_, handle)| handle.pointer_shape())
    }

    /// Draws the design overlay over everything already in the frame: the outline and handles
    /// of each selected `Widget`, the dotted outline of a drag, and the alignment guides.  The
    /// frame draws it right after the designed form (see
    /// [`WidgetCache::design_overlay_slot`]), so menus, pop-ups, dialogs, and `Widget`s that
    /// come after the form cover it.
    ///
    /// # Arguments
    ///
    /// * `backend` - The backend composing the frame.
    pub(super) fn draw_design_overlay(&self, backend: &mut dyn Backend) {
        if self.design_root().is_none() {
            return;
        }

        for &id in &self.design.selection {
            let Some(bounds) = self.design_bounds(id) else {
                continue;
            };

            for bar in selection_outline(bounds) {
                backend.fill_frame_rect(bar, Color::BLACK);
            }

            for handle in Handle::ALL {
                backend.fill_frame_rect(handle.rect(bounds), Color::BLACK);
            }
        }

        for dot in self
            .design
            .guides
            .iter()
            .flat_map(|&guide| guide_dots(guide))
        {
            backend.fill_frame_rect(dot, Color::GRAY);
        }

        let Some((drag, current)) = self
            .design
            .drag
            .and_then(|drag| Some((drag, drag.current?)))
        else {
            return;
        };

        if drag.marquee {
            for dot in outline_dots(current) {
                backend.fill_frame_rect(dot, Color::BLACK);
            }

            return;
        }

        // The `Widget`s themselves show a live drag.
        if !self.design.live.is_empty() {
            return;
        }

        // A resize outlines the one `Widget`; a move outlines every `Widget` that moves.
        let outlines = match drag.handle {
            Some(_) => vec![current],
            None => {
                let (dx, dy) = (current.x - drag.bounds.x, current.y - drag.bounds.y);

                self.design_movers(drag.widget)
                    .into_iter()
                    .filter_map(|id| self.design_bounds(id))
                    .map(|bounds| Rect::new(bounds.x + dx, bounds.y + dy, bounds.w, bounds.h))
                    .collect()
            }
        };

        for outline in outlines {
            for dot in outline_dots(outline) {
                backend.fill_frame_rect(dot, Color::BLACK);
            }
        }
    }
}
