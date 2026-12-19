// Pointer shapes in the widget cache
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

//! The pointer's shape and visibility: which shape the region under the pointer wants, the
//! shape kept while a `Widget` holds the pointer, drag feedback, busy states, and hiding the
//! pointer while typing.  See [`crate::pointer`] for the model.

use super::WidgetCache;
use crate::event::{EngineEvent, Event};
use crate::geometry::{Point, point};
use crate::input::InputEvent;
use crate::pointer::{Busy, PointerShape, PointerStyle};
use crate::widget::{ROOT_WIDGET_ID, WidgetId};

/// The pointer's position, shape, and visibility, and the busy states.
#[derive(Debug)]
pub(super) struct PointerState {
    /// Where the pointer was at the last mouse event, if there was one.
    position: Option<Point>,
    /// The shape last reported with `PointerShapeChanged`.
    shape: PointerShape,
    /// `false` while the pointer is hidden because text was typed.
    visible: bool,
    /// Whether typing into a text field hides the pointer.
    hide_while_typing: bool,
    /// The shape of the region a button was pressed on, kept while the press lasts.
    pressed_shape: Option<PointerShape>,
    /// The busy state of the whole window.
    busy: Busy,
    /// The busy states of `Widget` subtrees, by subtree root.
    busy_subtrees: Vec<(WidgetId, Busy)>,
    /// How shapes are shown.
    style: PointerStyle,
}

impl Default for PointerState {
    /// Creates the state of a window the pointer has not entered: the arrow, shown, not busy, and
    /// hidden while typing.
    ///
    /// # Returns
    ///
    /// The state.
    fn default() -> Self {
        Self {
            position: None,
            shape: PointerShape::Arrow,
            visible: true,
            hide_while_typing: true,
            pressed_shape: None,
            busy: Busy::Idle,
            busy_subtrees: Vec::new(),
            style: PointerStyle::Pushrod,
        }
    }
}

impl WidgetCache {
    /// Returns the shape the pointer shows now.
    ///
    /// # Returns
    ///
    /// The shape last reported with
    /// [`EngineEvent::PointerShapeChanged`];
    /// [`PointerShape::Arrow`] until the pointer has moved.
    pub fn pointer_shape(&self) -> PointerShape {
        self.pointer.shape
    }

    /// Returns whether the pointer is shown.
    ///
    /// # Returns
    ///
    /// `false` while it is hidden because text was typed into a text field.
    pub fn is_pointer_visible(&self) -> bool {
        self.pointer.visible
    }

    /// Returns the pointer position as of the last mouse event.
    ///
    /// # Returns
    ///
    /// The position in window coordinates, or `None` before the first mouse event.
    pub fn pointer_position(&self) -> Option<Point> {
        self.pointer.position
    }

    /// Sets how pointer shapes are shown; see
    /// [`Engine::set_pointer_style`](crate::engine::Engine::set_pointer_style).  Emits
    /// [`EngineEvent::PointerStyleChanged`] when
    /// the style changes.
    ///
    /// # Arguments
    ///
    /// * `style` - The style.
    pub fn set_pointer_style(&mut self, style: PointerStyle) {
        if self.pointer.style != style {
            self.pointer.style = style;
            self.queue_event(Event::Engine(EngineEvent::PointerStyleChanged { style }));
        }
    }

    /// Returns how pointer shapes are shown.
    ///
    /// # Returns
    ///
    /// The style; [`PointerStyle::Pushrod`] by default.
    pub fn pointer_style(&self) -> PointerStyle {
        self.pointer.style
    }

    /// Sets whether typing into a text field hides the pointer until the mouse moves.  On by
    /// default.  Turning it off shows a hidden pointer at once.
    ///
    /// # Arguments
    ///
    /// * `on` - Whether to hide the pointer while typing.
    pub fn set_hide_pointer_while_typing(&mut self, on: bool) {
        self.pointer.hide_while_typing = on;

        if !on {
            self.show_pointer(true);
        }
    }

    /// Returns whether typing into a text field hides the pointer.
    ///
    /// # Returns
    ///
    /// `true` (the default) if it does.
    pub fn hide_pointer_while_typing(&self) -> bool {
        self.pointer.hide_while_typing
    }

    /// Makes the whole window busy or idle.
    ///
    /// [`Busy::Wait`] shows [`PointerShape::Wait`] and drops pointer and key input;
    /// [`Busy::Progress`] shows [`PointerShape::Progress`] and keeps input; [`Busy::Idle`] restores
    /// the shape of what is under the pointer.  A subtree with its own state
    /// ([`WidgetCache::set_busy_subtree`]) keeps it.  Emits
    /// [`EngineEvent::BusyChanged`] when the state
    /// changes, then `PointerShapeChanged` if the shape changed.
    ///
    /// # Arguments
    ///
    /// * `busy` - The new state.
    pub fn set_busy(&mut self, busy: Busy) {
        if self.pointer.busy == busy {
            return;
        }

        self.pointer.busy = busy;
        self.queue_event(Event::Engine(EngineEvent::BusyChanged {
            scope: None,
            busy,
        }));
        self.refresh_pointer();
    }

    /// Makes one `Widget` and its descendants busy or idle, as [`WidgetCache::set_busy`] does for
    /// the whole window.  The nearest busy subtree around a `Widget` decides its state; a
    /// `Widget` in no busy subtree follows the window's state.
    ///
    /// # Arguments
    ///
    /// * `root` - The root of the subtree.
    /// * `busy` - The new state; [`Busy::Idle`] removes the subtree's own state.
    ///
    /// # Returns
    ///
    /// `true` if the `Widget` exists.
    pub fn set_busy_subtree(&mut self, root: WidgetId, busy: Busy) -> bool {
        if self.get(root).is_none() {
            return false;
        }

        let old = self.subtree_busy(root);

        if old == Some(busy) || (old.is_none() && busy == Busy::Idle) {
            return true;
        }

        self.pointer.busy_subtrees.retain(|(id, _)| *id != root);

        if busy != Busy::Idle {
            self.pointer.busy_subtrees.push((root, busy));
        }

        self.queue_event(Event::Engine(EngineEvent::BusyChanged {
            scope: Some(root),
            busy,
        }));
        self.refresh_pointer();
        true
    }

    /// Returns the busy state of the whole window.
    ///
    /// # Returns
    ///
    /// The state set with [`WidgetCache::set_busy`].
    pub fn busy(&self) -> Busy {
        self.pointer.busy
    }

    /// Returns the busy state that applies to a `Widget`: that of the nearest busy subtree it is
    /// in, else the window's.
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget`.
    ///
    /// # Returns
    ///
    /// The state.
    pub fn busy_for(&self, id: WidgetId) -> Busy {
        if self.pointer.busy_subtrees.is_empty() {
            return self.pointer.busy;
        }

        std::iter::once(id)
            .chain(self.ancestors(id))
            .find_map(|ancestor| self.subtree_busy(ancestor))
            .unwrap_or(self.pointer.busy)
    }

    /// Returns a subtree root's own busy state.
    fn subtree_busy(&self, root: WidgetId) -> Option<Busy> {
        self.pointer
            .busy_subtrees
            .iter()
            .find(|(id, _)| *id == root)
            .map(|(_, busy)| *busy)
    }

    /// Returns the shape the `Widget`s want at a point, ignoring presses, drags, and busy states.
    ///
    /// The top-most `Widget` at the point is asked first
    /// ([`Widget::pointer_shape`](crate::widget::Widget::pointer_shape), then its `cursor`
    /// property), then each ancestor in turn; a disabled `Widget`, or one outside the open modal
    /// dialog or pop-up, shows [`PointerShape::Arrow`], as does the root.
    ///
    /// # Arguments
    ///
    /// * `position` - The point, in window coordinates.
    ///
    /// # Returns
    ///
    /// The shape.
    pub fn pointer_shape_at(&self, position: Point) -> PointerShape {
        self.shape_in_chain(self.widget_at(position.x, position.y), position)
    }

    /// Returns the shape a `Widget` or its nearest ancestor wants at a point.
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget` under the point.
    /// * `position` - The point, in window coordinates.
    ///
    /// # Returns
    ///
    /// The shape; [`PointerShape::Arrow`] if none wants one.
    fn shape_in_chain(&self, id: WidgetId, position: Point) -> PointerShape {
        if self.is_inert(id) {
            return PointerShape::Arrow;
        }

        let mut current = id;

        while let Some(widget) = self.get(current) {
            if !widget.is_enabled() {
                return PointerShape::Arrow;
            }

            let origin = self.absolute_origin(current);
            let local = point(position.x - origin.x, position.y - origin.y);

            if let Some(shape) = widget.pointer_shape(local).or_else(|| widget.cursor()) {
                return shape;
            }

            let parent = widget.get_parent();

            if parent == current {
                break;
            }

            current = parent;
        }

        PointerShape::Arrow
    }

    /// Returns the shape the pointer should show now: busy waiting, then drag feedback, then
    /// design mode's handles and drags, then the shape kept by a press, then busy progress, then the shape of the region under it.
    ///
    /// # Returns
    ///
    /// The shape.
    fn effective_pointer_shape(&self) -> PointerShape {
        let under = self
            .pointer
            .position
            .map_or(ROOT_WIDGET_ID, |p| self.widget_at(p.x, p.y));
        let busy = self.busy_for(under);

        if busy == Busy::Wait {
            return PointerShape::Wait;
        }

        if let Some(shape) = self.drag_pointer_shape() {
            return shape;
        }

        if let Some(shape) = self.design_pointer_shape(self.pointer.position) {
            return shape;
        }

        if self.captured_widget_id.is_some()
            && let Some(shape) = self.pointer.pressed_shape
        {
            return shape;
        }

        if busy == Busy::Progress {
            return PointerShape::Progress;
        }

        self.pointer
            .position
            .map_or(PointerShape::Arrow, |p| self.shape_in_chain(under, p))
    }

    /// Works out the pointer's shape again and emits `PointerShapeChanged` if it changed.  The
    /// cache calls it after every input event and busy change; the engine calls it once per pass,
    /// so a shape that changed with the `Widget`s (a `Widget` disabled, a property set) follows.
    pub fn refresh_pointer(&mut self) {
        let shape = self.effective_pointer_shape();

        if shape != self.pointer.shape {
            self.pointer.shape = shape;
            self.queue_event(Event::Engine(EngineEvent::PointerShapeChanged { shape }));
        }
    }

    /// Shows or hides the pointer, emitting `PointerVisibilityChanged` when that changes.
    ///
    /// # Arguments
    ///
    /// * `visible` - Whether the pointer shows.
    fn show_pointer(&mut self, visible: bool) {
        if self.pointer.visible != visible {
            self.pointer.visible = visible;
            self.queue_event(Event::Engine(EngineEvent::PointerVisibilityChanged {
                visible,
            }));
        }
    }

    /// Follows an input event before it is routed: records the pointer position, shows the
    /// pointer on mouse activity and hides it on text typed into a text field, and decides
    /// whether a [`Busy::Wait`] state drops the event.
    ///
    /// # Arguments
    ///
    /// * `event` - The input event.
    ///
    /// # Returns
    ///
    /// `true` if the event must not be delivered.
    pub(super) fn pointer_input(&mut self, event: &InputEvent) -> bool {
        let blocked = self.busy_blocks(event);

        match event {
            InputEvent::MouseMove { position }
            | InputEvent::MouseDown { position, .. }
            | InputEvent::MouseUp { position, .. } => {
                self.pointer.position = Some(*position);
                self.show_pointer(true);
            }
            InputEvent::Wheel { .. } => self.show_pointer(true),
            InputEvent::Text(_)
                if !blocked
                    && self.pointer.hide_while_typing
                    && self
                        .focused_widget_id
                        .and_then(|id| self.get(id))
                        .is_some_and(|w| w.accepts_text_input()) =>
            {
                self.show_pointer(false);
            }
            _ => {}
        }

        blocked
    }

    /// Returns whether a [`Busy::Wait`] state drops an input event: pointer events over a
    /// waiting `Widget`, and key and text events for a waiting focused `Widget`.  A release
    /// that ends a press always goes through, so nothing stays pressed.
    ///
    /// # Arguments
    ///
    /// * `event` - The input event.
    ///
    /// # Returns
    ///
    /// `true` if the event is dropped.
    fn busy_blocks(&self, event: &InputEvent) -> bool {
        if self.pointer.busy == Busy::Idle && self.pointer.busy_subtrees.is_empty() {
            return false;
        }

        let under = |p: &Point| self.widget_at(p.x, p.y);
        let target = match event {
            InputEvent::MouseUp { .. } if self.captured_widget_id.is_some() => return false,
            InputEvent::MouseMove { position }
            | InputEvent::MouseDown { position, .. }
            | InputEvent::MouseUp { position, .. }
            | InputEvent::FilesDropped { position, .. } => under(position),
            InputEvent::Wheel { .. } => self.current_widget_id,
            InputEvent::KeyDown { .. }
            | InputEvent::KeyUp { .. }
            | InputEvent::Text(_)
            | InputEvent::Composition { .. } => self.focused_widget_id.unwrap_or(ROOT_WIDGET_ID),
            _ => return false,
        };

        self.busy_for(target) == Busy::Wait
    }

    /// Returns whether a mouse button pressed in the window is still held.
    ///
    /// # Returns
    ///
    /// `true` from a press until its release.
    pub(crate) fn is_pressing(&self) -> bool {
        self.captured_widget_id.is_some()
    }

    /// Remembers the shape of the region a button was pressed on, so it stays while the press
    /// lasts.
    ///
    /// # Arguments
    ///
    /// * `target` - The `Widget` pressed.
    /// * `position` - Where, in window coordinates.
    pub(super) fn pointer_pressed(&mut self, target: WidgetId, position: Point) {
        self.pointer.pressed_shape = Some(self.shape_in_chain(target, position));
    }

    /// Forgets the shape kept by an earlier press, for a press an event filter swallowed.
    pub(super) fn pointer_press_filtered(&mut self) {
        self.pointer.pressed_shape = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{EventCtx, Propagation};
    use crate::geometry::{Rect, size};
    use crate::input::TextInputPurpose;
    use crate::input::{Key, Modifiers, MouseButton};
    use crate::root_widget::RootWidget;
    use crate::widget::{Behavior, Widget, WidgetCore};

    /// A widget whose left half wants one shape and whose right half wants none.
    struct Halves {
        core: WidgetCore,
        left: PointerShape,
        text: bool,
    }

    impl Widget for Halves {
        /// Returns the shared state.
        ///
        /// # Returns
        ///
        /// The core.
        fn core(&self) -> &WidgetCore {
            &self.core
        }

        /// Returns the shared state for modification.
        ///
        /// # Returns
        ///
        /// The core.
        fn core_mut(&mut self) -> &mut WidgetCore {
            &mut self.core
        }

        /// Paints nothing.
        ///
        /// # Arguments
        ///
        /// * `_p` - Unused.
        fn paint(&self, _p: &mut dyn crate::paint::Painter) {}

        /// Ignores every event.
        ///
        /// # Arguments
        ///
        /// * `_event` - Unused.
        /// * `_ctx` - Unused.
        ///
        /// # Returns
        ///
        /// [`Propagation::Continue`].
        fn handle_event(&mut self, _event: &Event, _ctx: &mut EventCtx) -> Propagation {
            Propagation::Continue
        }

        /// Wants `left` over the left half and nothing over the right.
        ///
        /// # Arguments
        ///
        /// * `point` - The pointer position.
        ///
        /// # Returns
        ///
        /// The shape, or `None`.
        fn pointer_shape(&self, point: Point) -> Option<PointerShape> {
            (point.x < self.get_size().w as i32 / 2).then_some(self.left)
        }

        /// Takes text when built as a text field.
        ///
        /// # Returns
        ///
        /// Whether it takes text.
        fn accepts_text_input(&self) -> bool {
            self.text
        }

        /// Takes plain text.
        ///
        /// # Returns
        ///
        /// [`TextInputPurpose::Text`].
        fn text_input_purpose(&self) -> TextInputPurpose {
            TextInputPurpose::Text
        }
    }

    fn halves(rect: Rect, left: PointerShape) -> Box<Halves> {
        let mut core = WidgetCore::new(point(rect.x, rect.y), size(rect.w, rect.h));

        core.set_event_mask(crate::event::EventMask::ALL);

        Box::new(Halves {
            core,
            left,
            text: false,
        })
    }

    fn cache() -> WidgetCache {
        let mut cache = WidgetCache::new();

        cache.add(Box::new(RootWidget::new(size(200, 100))));
        cache
    }

    fn shape_events(cache: &mut WidgetCache) -> Vec<PointerShape> {
        cache
            .take_pending_events()
            .into_iter()
            .filter_map(|e| match e {
                Event::Engine(EngineEvent::PointerShapeChanged { shape }) => Some(shape),
                _ => None,
            })
            .collect()
    }

    fn press(cache: &mut WidgetCache) {
        cache.handle_event(InputEvent::MouseDown {
            position: point(10, 10),
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    fn pressed(cache: &WidgetCache, id: WidgetId) -> bool {
        cache
            .get(id)
            .unwrap()
            .state()
            .contains(crate::widget::VisualState::PRESSED)
    }

    fn move_to(cache: &mut WidgetCache, x: i32, y: i32) {
        cache.handle_event(InputEvent::MouseMove {
            position: point(x, y),
        });
    }

    #[test]
    fn regions_parents_and_the_cursor_property_decide_the_shape() {
        let mut cache = cache();
        let outer = cache.add_child(0, halves(Rect::new(0, 0, 100, 100), PointerShape::Link));
        let inner = cache.add_child(outer, halves(Rect::new(60, 0, 40, 40), PointerShape::Text));

        move_to(&mut cache, 10, 10);
        assert_eq!(cache.pointer_shape(), PointerShape::Link);

        // The right half of `outer` wants nothing: the root's arrow shows.
        move_to(&mut cache, 55, 60);
        assert_eq!(cache.pointer_shape(), PointerShape::Arrow);

        move_to(&mut cache, 65, 10);
        assert_eq!(cache.pointer_shape(), PointerShape::Text);

        // The right half of `inner` wants nothing, nor does `outer` there: its cursor property
        // answers.
        cache
            .get_mut(outer)
            .unwrap()
            .set_cursor(Some(PointerShape::Crosshair));
        move_to(&mut cache, 90, 10);
        assert_eq!(cache.pointer_shape(), PointerShape::Crosshair);

        cache
            .get_mut(inner)
            .unwrap()
            .set_cursor(Some(PointerShape::Help));
        move_to(&mut cache, 91, 10);
        assert_eq!(cache.pointer_shape(), PointerShape::Help);

        assert_eq!(
            shape_events(&mut cache),
            [
                PointerShape::Link,
                PointerShape::Arrow,
                PointerShape::Text,
                PointerShape::Crosshair,
                PointerShape::Help
            ]
        );
        assert_eq!(cache.pointer_shape_at(point(150, 50)), PointerShape::Arrow);
    }

    #[test]
    fn a_disabled_widget_shows_the_arrow() {
        let mut cache = cache();
        let id = cache.add_child(0, halves(Rect::new(0, 0, 100, 100), PointerShape::Link));

        cache.get_mut(id).unwrap().set_enabled(false);
        move_to(&mut cache, 10, 10);

        assert_eq!(cache.pointer_shape(), PointerShape::Arrow);
        assert!(shape_events(&mut cache).is_empty());
    }

    #[test]
    fn a_press_keeps_its_shape_until_release() {
        let mut cache = cache();

        cache.add_child(
            0,
            halves(Rect::new(0, 0, 100, 100), PointerShape::ColumnResize),
        );
        move_to(&mut cache, 10, 10);
        cache.handle_event(InputEvent::MouseDown {
            position: point(10, 10),
            button: MouseButton::Left,
            clicks: 1,
        });
        move_to(&mut cache, 150, 50);
        assert_eq!(cache.pointer_shape(), PointerShape::ColumnResize);

        cache.handle_event(InputEvent::MouseUp {
            position: point(150, 50),
            button: MouseButton::Left,
            clicks: 1,
        });
        assert_eq!(cache.pointer_shape(), PointerShape::Arrow);
        assert_eq!(
            shape_events(&mut cache),
            [PointerShape::ColumnResize, PointerShape::Arrow]
        );
    }

    #[test]
    fn busy_wait_blocks_input_and_progress_does_not() {
        let mut cache = cache();
        let id = cache.add_child(0, halves(Rect::new(0, 0, 100, 100), PointerShape::Link));

        move_to(&mut cache, 10, 10);
        cache.take_pending_events();

        cache.set_busy(Busy::Wait);
        assert_eq!(cache.pointer_shape(), PointerShape::Wait);
        press(&mut cache);
        assert!(!pressed(&cache, id), "a waiting window drops the press");

        cache.set_busy(Busy::Progress);
        assert_eq!(cache.pointer_shape(), PointerShape::Progress);
        press(&mut cache);
        assert!(
            pressed(&cache, id),
            "a window showing progress takes the press"
        );

        cache.handle_event(InputEvent::MouseUp {
            position: point(10, 10),
            button: MouseButton::Left,
            clicks: 1,
        });
        cache.set_busy(Busy::Idle);
        cache.set_busy(Busy::Idle);
        assert_eq!(cache.pointer_shape(), PointerShape::Link);

        let events = cache.take_pending_events();
        let busy: Vec<Busy> = events
            .iter()
            .filter_map(|e| match e {
                Event::Engine(EngineEvent::BusyChanged { scope: None, busy }) => Some(*busy),
                _ => None,
            })
            .collect();

        assert_eq!(busy, [Busy::Wait, Busy::Progress, Busy::Idle]);
        assert_eq!(cache.busy(), Busy::Idle);
        assert_eq!(cache.busy_for(id), Busy::Idle);
    }

    #[test]
    fn a_busy_subtree_affects_only_its_widgets() {
        let mut cache = cache();
        let left = cache.add_child(0, halves(Rect::new(0, 0, 100, 100), PointerShape::Link));
        let child = cache.add_child(left, halves(Rect::new(0, 0, 50, 50), PointerShape::Text));

        assert!(cache.set_busy_subtree(left, Busy::Wait));
        assert!(!cache.set_busy_subtree(99, Busy::Wait));
        assert_eq!(cache.busy_for(child), Busy::Wait);
        assert_eq!(cache.busy_for(0), Busy::Idle);

        move_to(&mut cache, 10, 10);
        assert_eq!(cache.pointer_shape(), PointerShape::Wait);
        move_to(&mut cache, 150, 10);
        assert_eq!(cache.pointer_shape(), PointerShape::Arrow);

        assert!(cache.set_busy_subtree(left, Busy::Idle));
        move_to(&mut cache, 10, 10);
        assert_eq!(cache.pointer_shape(), PointerShape::Text);
    }

    #[test]
    fn typing_hides_the_pointer_until_the_mouse_moves() {
        let mut cache = cache();
        let mut field = halves(Rect::new(0, 0, 100, 100), PointerShape::Text);

        field.text = true;
        field.set_behavior(Behavior::FOCUSABLE);

        let id = cache.add_child(0, field);

        cache.set_focus(id);
        cache.handle_event(InputEvent::Text("a".into()));
        assert!(!cache.is_pointer_visible());

        cache.handle_event(InputEvent::KeyDown {
            key: Key::Left,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
        assert!(!cache.is_pointer_visible());

        move_to(&mut cache, 5, 5);
        assert!(cache.is_pointer_visible());

        let visible: Vec<bool> = cache
            .take_pending_events()
            .into_iter()
            .filter_map(|e| match e {
                Event::Engine(EngineEvent::PointerVisibilityChanged { visible }) => Some(visible),
                _ => None,
            })
            .collect();

        assert_eq!(visible, [false, true]);

        cache.set_hide_pointer_while_typing(false);
        assert!(!cache.hide_pointer_while_typing());
        cache.handle_event(InputEvent::Text("b".into()));
        assert!(cache.is_pointer_visible());
    }

    #[test]
    fn text_dropped_by_busy_wait_keeps_the_pointer_shown() {
        let mut cache = cache();
        let mut field = halves(Rect::new(0, 0, 100, 100), PointerShape::Text);

        field.text = true;
        field.set_behavior(Behavior::FOCUSABLE);

        let id = cache.add_child(0, field);

        cache.set_focus(id);
        cache.set_busy(Busy::Wait);
        cache.take_pending_events();
        cache.handle_event(InputEvent::Text("a".into()));
        assert!(
            cache.is_pointer_visible(),
            "text dropped while waiting does not hide the pointer"
        );
        assert!(!cache.take_pending_events().iter().any(|e| matches!(
            e,
            Event::Engine(EngineEvent::PointerVisibilityChanged { .. })
        )));

        cache.set_busy(Busy::Idle);
        cache.handle_event(InputEvent::Text("b".into()));
        assert!(!cache.is_pointer_visible());
    }

    #[test]
    fn turning_hiding_off_shows_a_hidden_pointer() {
        let mut cache = cache();
        let mut field = halves(Rect::new(0, 0, 100, 100), PointerShape::Text);

        field.text = true;
        field.set_behavior(Behavior::FOCUSABLE);

        let id = cache.add_child(0, field);

        cache.set_focus(id);
        cache.handle_event(InputEvent::Text("a".into()));
        cache.set_hide_pointer_while_typing(false);
        assert!(cache.is_pointer_visible());
        assert_eq!(cache.pointer_position(), None);
    }
}
