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

//! # Split View
//!
//! Two or more panes side by side (or stacked) with a divider between each pair, for
//! list-and-detail screens, editors with a sidebar, and browsers with a preview.  Each pane is
//! a [`Panel`] the application adds its widgets to (often a [`Container`](crate::container)).
//!
//! ```text
//!   SplitView (composite, horizontal)
//!    ├── "pane:0"     Panel         the first pane; the application adds widgets to it
//!    ├── "pane:1"     Panel         the second pane
//!    ├── "divider:0"  SplitDivider  between pane 0 and pane 1
//!    └── "outline"    DragOutline   the line shown while dragging in outline mode
//! ```
//!
//! * **Dragging** a divider resizes the two panes next to it, keeping each within its minimum
//!   and maximum ([`Pane::min`], [`Pane::max`]).  No other pane changes.
//! * **Double-clicking** a divider collapses the smaller pane next to it, if that pane is
//!   [collapsible](Pane::collapsible); double-clicking again restores it.
//! * **Resizing** the split view shares the space gained or lost by stretch factor
//!   ([`Pane::stretch`]); when no pane has one, the last pane takes it all.
//! * **Positions** can be read with [`SplitView::positions`] and set with
//!   [`SplitView::set_position`], for example to save and restore them.
//!
//! In **outline mode** only a line follows the pointer while a divider is dragged; the panes are
//! resized once, when the button is released.  Otherwise the panes follow the pointer.  The
//! split view follows the engine's [drawing mode](pushrod::drawing_mode)
//! ([`Engine::set_drawing_mode`](pushrod::engine::Engine::set_drawing_mode)) unless it has one
//! of its own ([`SplitView::set_outline_mode`], or
//! [`Widget::set_drawing_mode`]).  A drag finishes in
//! the mode it started in.
//!
//! It emits `ValueChanged { id }` when the user moves a divider (on release in outline mode)
//! and when a double-click collapses or restores a pane; read the new layout with
//! [`SplitView::positions`].  The setters emit nothing.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Idle
//!     Idle --> Dragging: press on a divider
//!     Dragging --> Dragging: move (live: panes resize, ValueChanged)
//!     Dragging --> Idle: release (outline: panes resize, ValueChanged)
//!     Idle --> Idle: double-click a divider (collapse or restore, ValueChanged)
//! ```

pub mod sizing;

use crate::panel::Panel;
use crate::theme::theme;
use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder, TypedParts};
use pushrod::drawing_mode::DrawingMode;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::MouseButton;
use pushrod::paint::{self, Painter};
use pushrod::pointer::PointerShape;
use pushrod::state::{Persist, WidgetState};
use pushrod::widget::{Widget, WidgetCore, WidgetId};
use sizing::{Pane, PaneState};

/// The thickness of each divider, in pixels.
pub const DIVIDER_THICKNESS: u32 = 6;

/// The divider's color in the classic theme.  The divider is built with the current theme's
/// [`divider`](crate::theme::Theme::divider) color.
pub const DIVIDER_COLOR: Color = Color::RGB(200, 200, 200);

/// The color of the grip dots in the middle of a divider.
pub const GRIP_COLOR: Color = Color::RGB(90, 90, 90);

/// The width of the line drawn while dragging in outline mode, in pixels.
const OUTLINE_WIDTH: u32 = 2;

/// The list of parts that holds the panes (`"pane:0"`, `"pane:1"`, ...).
const PANE_LIST: &str = "pane";

/// The list of parts that holds the dividers (`"divider:0"`, ...).
const DIVIDER_LIST: &str = "divider";

/// The name of the part drawn while dragging in outline mode.
const OUTLINE_PART: &str = "outline";

/// Which way the panes are arranged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SplitDirection {
    /// Side by side, left to right; the dividers are vertical and are dragged left and right.
    #[default]
    Horizontal,
    /// Stacked, top to bottom; the dividers are horizontal and are dragged up and down.
    Vertical,
}

/// A split view's parts, by role.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SplitViewParts {
    /// The panes, in order: each a [`Panel`] to add widgets to.
    pub panes: Vec<WidgetId>,
    /// The dividers, in order: divider `n` sits between pane `n` and pane `n + 1`.
    pub dividers: Vec<WidgetId>,
}

/// A divider between two panes: a gray bar with three grip dots in the middle.
///
/// It is a part of a [`SplitView`], which handles dragging it.
#[derive(Debug)]
pub struct SplitDivider {
    core: WidgetCore,
    direction: SplitDirection,
}

impl Widget for SplitDivider {
    /// Returns the divider's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the divider's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the divider to a screen reader.
    ///
    /// # Returns
    ///
    /// A separator.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Separator)
    }

    /// Fills the bar and draws three 2-pixel grip dots, 6 pixels apart, across its middle.
    /// Colors set with [`Widget::set_style`] override the bar's (background) and the dots'
    /// (foreground).
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the divider.
    fn paint(&self, p: &mut dyn Painter) {
        let area = self.get_size();
        let style = self.style();
        let dots = style.foreground.unwrap_or(GRIP_COLOR);

        paint::fill(p, style.background.unwrap_or(self.get_color()));

        for step in [-6, 0, 6] {
            let (x, y) = match self.direction {
                SplitDirection::Horizontal => (area.w as i32 / 2 - 1, area.h as i32 / 2 + step),
                SplitDirection::Vertical => (area.w as i32 / 2 + step, area.h as i32 / 2 - 1),
            };

            p.fill_rect(Rect::new(x, y, 2, 2), dots);
        }
    }

    /// Passes every event on to the split view.
    ///
    /// # Arguments
    ///
    /// * `_event` - The event.
    /// * `_ctx` - Unused.
    ///
    /// # Returns
    ///
    /// [`Propagation::Continue`], so the press bubbles to the split view.
    fn handle_event(&mut self, _event: &Event, _ctx: &mut EventCtx) -> Propagation {
        Propagation::Continue
    }

    /// Shows the column-resize pointer over a vertical divider (panes side by side) and the
    /// row-resize pointer over a horizontal one.  The shape stays while the divider is dragged,
    /// even outside it.
    ///
    /// # Arguments
    ///
    /// * `_point` - Unused: the whole divider has one shape.
    ///
    /// # Returns
    ///
    /// [`PointerShape::ColumnResize`] or [`PointerShape::RowResize`].
    fn pointer_shape(&self, _point: Point) -> Option<PointerShape> {
        Some(match self.direction {
            SplitDirection::Horizontal => PointerShape::ColumnResize,
            SplitDirection::Vertical => PointerShape::RowResize,
        })
    }
}

impl SplitDivider {
    /// Creates a divider for panes arranged in a direction.
    ///
    /// # Arguments
    ///
    /// * `direction` - How the panes around it are arranged.
    ///
    /// # Returns
    ///
    /// The new `SplitDivider`, gray, receiving pointer presses and moves.
    pub fn new(direction: SplitDirection) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(DIVIDER_THICKNESS, DIVIDER_THICKNESS));

        core.set_event_mask(EventMask::POINTER_BUTTONS | EventMask::POINTER_MOTION);

        let mut divider = Self { core, direction };

        divider.set_color(theme().divider);
        divider
    }
}

/// The line that marks where a divider will go while it is dragged in outline mode: a black
/// line with a dotted edge on each side.  It is a part of a [`SplitView`], hidden except while
/// dragging.
#[derive(Debug)]
pub struct DragOutline {
    core: WidgetCore,
    direction: SplitDirection,
}

impl Widget for DragOutline {
    /// Returns the outline's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the outline's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the black line down the middle and a dotted pixel line on each side of it, over
    /// whatever the panes show.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the outline.
    fn paint(&self, p: &mut dyn Painter) {
        let area = self.get_size();
        let line = OUTLINE_WIDTH as i32;

        match self.direction {
            SplitDirection::Horizontal => {
                p.fill_rect(Rect::new(1, 0, OUTLINE_WIDTH, area.h), Color::BLACK);
                p.dither_overlay(Rect::new(0, 0, 1, area.h), Color::BLACK);
                p.dither_overlay(Rect::new(line + 1, 0, 1, area.h), Color::BLACK);
            }
            SplitDirection::Vertical => {
                p.fill_rect(Rect::new(0, 1, area.w, OUTLINE_WIDTH), Color::BLACK);
                p.dither_overlay(Rect::new(0, 0, area.w, 1), Color::BLACK);
                p.dither_overlay(Rect::new(0, line + 1, area.w, 1), Color::BLACK);
            }
        }
    }
}

impl DragOutline {
    /// Creates a hidden outline for panes arranged in a direction.
    ///
    /// # Arguments
    ///
    /// * `direction` - How the panes are arranged.
    ///
    /// # Returns
    ///
    /// The new `DragOutline`.  It receives no input, so the pointer reaches what is under it.
    pub fn new(direction: SplitDirection) -> Self {
        let mut outline = Self {
            core: WidgetCore::new(point(0, 0), size(OUTLINE_WIDTH + 2, OUTLINE_WIDTH + 2)),
            direction,
        };

        outline.set_hidden(true);
        outline
    }
}

/// A divider being dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Drag {
    /// The divider's index.
    divider: usize,
    /// The pointer's position along the split when the button went down, in window pixels.
    start: i32,
    /// The size of the pane before the divider when the button went down.
    start_size: u32,
    /// Where the pane before the divider would end now, in outline mode.
    wanted: i64,
    /// Whether the drag is in outline mode, as the drawing mode was at the press.
    outline: bool,
}

/// Panes with draggable dividers between them.  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod_widgets::split_view::{SplitDirection, SplitView};
/// use pushrod_widgets::split_view::sizing::Pane;
///
/// // A list on the left (at least 80 pixels, collapsible) and a detail pane that grows.
/// let split = SplitView::new(SplitDirection::Horizontal)
///     .at(10, 10)
///     .size(442, 142)
///     .pane(Pane::new(125).min(80).collapsible())
///     .pane(Pane::new(100).min(120));
///
/// assert_eq!(split.pane_count(), 2);
/// ```
#[derive(Debug)]
pub struct SplitView {
    core: WidgetCore,
    parts: PartList,
    direction: SplitDirection,
    panes: Vec<PaneState>,
    drag: Option<Drag>,
    /// The length the panes were last fitted to; `None` until the first arrangement.
    fitted: Option<u32>,
}

impl Widget for SplitView {
    /// Returns the split view's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the split view's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Returns the split view as [`Persist`], so its pane sizes is remembered.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_persist(&self) -> Option<&dyn Persist> {
        Some(self)
    }

    /// Returns the split view as a mutable [`Persist`].
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_persist_mut(&mut self) -> Option<&mut dyn Persist> {
        Some(self)
    }

    /// Describes the split view to a screen reader: a group whose value is the divider
    /// positions.
    ///
    /// # Returns
    ///
    /// The role and value.
    fn accessibility(&self) -> AccessInfo {
        let value = self
            .positions()
            .iter()
            .map(i32::to_string)
            .collect::<Vec<_>>()
            .join(", ");

        AccessInfo::of(self, Role::Group).with_value(value)
    }

    /// Fills the split view and draws its one-pixel border; the panes and dividers draw
    /// themselves inside it.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the split view.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();

        paint::fill(p, style.background.unwrap_or(self.get_color()));
        paint::border(
            p,
            self.get_size(),
            style.border_color.unwrap_or(theme().border),
            1,
        );
    }

    /// Starts, follows, and ends a divider drag, and collapses or restores a pane on a
    /// double-click.  Presses arrive from the dividers, which pass them on.
    ///
    /// # Arguments
    ///
    /// * `event` - The event, from a divider or the split view itself.
    /// * `ctx` - The context used to emit `ValueChanged`.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the presses, moves, and releases of a divider drag.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                count,
            } => {
                let Some(divider) = self.divider_index(*id) else {
                    return Propagation::Continue;
                };

                if *count >= 2 {
                    self.drag = None;

                    if sizing::toggle_collapse(&mut self.panes, divider) {
                        self.changed(ctx);
                    }
                } else {
                    self.drag = Some(Drag {
                        divider,
                        start: self.along(*position),
                        start_size: self.panes[divider].size,
                        wanted: i64::from(self.panes[divider].size),
                        outline: self.effective_drawing_mode(ctx).is_outline(),
                    });
                }

                Propagation::Stop
            }
            Event::PointerMoved { position, .. } => {
                let Some(mut drag) = self.drag else {
                    return Propagation::Continue;
                };
                let wanted =
                    i64::from(drag.start_size) + i64::from(self.along(*position) - drag.start);

                if drag.outline {
                    drag.wanted = wanted;
                    self.drag = Some(drag);
                    self.request_arrange_parts();
                } else if sizing::move_divider(&mut self.panes, drag.divider, wanted) {
                    self.changed(ctx);
                }

                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } => {
                let Some(drag) = self.drag.take() else {
                    return Propagation::Continue;
                };

                if drag.outline && sizing::move_divider(&mut self.panes, drag.divider, drag.wanted)
                {
                    self.changed(ctx);
                } else {
                    // Hide the outline.
                    self.request_arrange_parts();
                }

                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }

    /// Returns the split view as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the split view as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for SplitView {
    /// Creates one white `Panel` per pane, a divider between each pair, and the hidden outline
    /// (last, so it is drawn over the panes).
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        for index in 0..self.panes.len() {
            let mut pane = Panel::new();

            pane.set_color(theme().background);
            parts.add(format!("{PANE_LIST}:{index}"), pane);
        }

        for index in 0..self.panes.len().saturating_sub(1) {
            parts.add(
                format!("{DIVIDER_LIST}:{index}"),
                SplitDivider::new(self.direction),
            );
        }

        parts.add(OUTLINE_PART, DragOutline::new(self.direction));
    }

    /// Returns the split view's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the split view's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Fits the panes to the split view's length (sharing any change by stretch factor), hides
    /// collapsed panes, and shows the outline only while a divider is dragged in outline mode.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `_ctx` - Unused; resizing the split view emits no event.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        self.fit();

        let panes = self.parts.list(PANE_LIST);

        for (id, pane) in panes.iter().zip(&self.panes) {
            set_hidden(cache, *id, pane.collapsed.is_some());
        }

        let dragging = self.drag.is_some_and(|drag| drag.outline);

        if let Some(outline) = self.parts.get(OUTLINE_PART) {
            set_hidden(cache, outline, !dragging);
        }
    }

    /// Places the panes and dividers along the split, inside the one-pixel border, and the
    /// outline where the dragged divider would go.
    ///
    /// # Returns
    ///
    /// Each part's ID and rectangle, relative to the split view.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let across = self.across();
        let mut placed = Vec::new();
        let mut at = 1i32;
        let panes = self.parts.list(PANE_LIST);
        let dividers = self.parts.list(DIVIDER_LIST);

        for (index, pane) in self.panes.iter().enumerate() {
            if let Some(&id) = panes.get(index) {
                placed.push((id, self.slot(at, pane.size, across)));
            }

            at += pane.size as i32;

            if let Some(&id) = dividers.get(index) {
                placed.push((id, self.slot(at, DIVIDER_THICKNESS, across)));
                at += DIVIDER_THICKNESS as i32;
            }
        }

        if let (Some(id), Some(drag)) = (self.parts.get(OUTLINE_PART), self.drag) {
            placed.push((
                id,
                self.slot(self.outline_at(drag), OUTLINE_WIDTH + 2, across),
            ));
        }

        placed
    }
}

impl TypedParts for SplitView {
    type Parts = SplitViewParts;

    /// Returns the panes and dividers.
    ///
    /// # Returns
    ///
    /// The [`SplitViewParts`]; both lists are empty before the split view is added to a
    /// `WidgetCache`.
    fn typed_parts(&self) -> SplitViewParts {
        SplitViewParts {
            panes: self.panes(),
            dividers: self.dividers(),
        }
    }
}

impl SplitView {
    /// Creates a split view with no panes yet, 300 by 200 pixels at the upper left-hand corner
    /// of its parent, white, in live mode.  Add at least two panes with [`SplitView::pane`]
    /// before adding it to a `WidgetCache`.
    ///
    /// # Arguments
    ///
    /// * `direction` - [`SplitDirection::Horizontal`] for side by side,
    ///   [`SplitDirection::Vertical`] for stacked.
    ///
    /// # Returns
    ///
    /// The new `SplitView`.
    pub fn new(direction: SplitDirection) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(300, 200));

        core.set_event_mask(EventMask::POINTER_BUTTONS | EventMask::POINTER_MOTION);

        let mut split = Self {
            core,
            parts: PartList::new(),
            direction,
            panes: Vec::new(),
            drag: None,
            fitted: None,
        };

        split.set_color(theme().background);
        split
    }

    /// Sets whether the split view's pane sizes is remembered between launches (on by default, for a
    /// named split view); see [`Widget::set_persist`].
    ///
    /// # Arguments
    ///
    /// * `persist` - `false` to opt out.
    ///
    /// # Returns
    ///
    /// The split view, for chaining.
    #[must_use]
    pub fn persist(mut self, persist: bool) -> Self {
        self.set_persist(persist);
        self
    }

    /// Sets the upper left-hand corner, relative to the parent.
    ///
    /// # Arguments
    ///
    /// * `x` - Horizontal position in pixels.
    /// * `y` - Vertical position in pixels.
    ///
    /// # Returns
    ///
    /// The split view, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The split view, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Adds a pane after the others.  Panes are added before the split view goes into a
    /// `WidgetCache`; its parts are made then.  When the panes do not fill the split view
    /// exactly, the difference is shared as on a resize.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's starting size and limits.
    ///
    /// # Returns
    ///
    /// The split view, for chaining.
    #[must_use]
    pub fn pane(mut self, pane: Pane) -> Self {
        self.panes.push(PaneState::new(pane));
        self.fitted = None;
        self
    }

    /// Starts the split view in outline mode; see [`SplitView::set_outline_mode`].
    ///
    /// # Returns
    ///
    /// The split view, for chaining.
    #[must_use]
    pub fn outline_mode(mut self) -> Self {
        self.set_outline_mode(true);
        self
    }

    /// Switches outline drawing mode.  In outline mode a dragged divider leaves the panes alone
    /// and only a line follows the pointer; the panes are resized, and `ValueChanged` is
    /// emitted, once on release.  Otherwise the panes follow the pointer.  A drag in progress
    /// finishes in the mode it started in.
    ///
    /// This is the split view's own [drawing mode](pushrod::drawing_mode): `true` sets it to
    /// [`DrawingMode::Outline`], and `false` removes it, so the split view follows the engine's
    /// mode again (live unless the application chose otherwise).
    ///
    /// # Arguments
    ///
    /// * `outline` - `true` for outline mode, `false` to follow the engine.
    pub fn set_outline_mode(&mut self, outline: bool) {
        self.set_drawing_mode(outline.then_some(DrawingMode::Outline));
    }

    /// Returns whether the split view has outline mode of its own
    /// ([`SplitView::set_outline_mode`]).  It may still drag in outline mode when it follows an
    /// engine in outline mode.
    ///
    /// # Returns
    ///
    /// `true` when its own drawing mode is [`DrawingMode::Outline`].
    pub fn is_outline_mode(&self) -> bool {
        self.drawing_mode() == Some(DrawingMode::Outline)
    }

    /// Returns which way the panes are arranged.
    ///
    /// # Returns
    ///
    /// The direction.
    pub fn direction(&self) -> SplitDirection {
        self.direction
    }

    /// Returns how many panes there are.
    ///
    /// # Returns
    ///
    /// The count.
    pub fn pane_count(&self) -> usize {
        self.panes.len()
    }

    /// Returns the panes' IDs.  Add widgets to a pane as its children.
    ///
    /// # Returns
    ///
    /// The panes, in order: each a [`Panel`].  Empty before the split view is added to a
    /// `WidgetCache`.
    pub fn panes(&self) -> Vec<WidgetId> {
        self.parts.list(PANE_LIST)
    }

    /// Returns the dividers' IDs.
    ///
    /// # Returns
    ///
    /// The dividers, in order: divider `n` sits between pane `n` and pane `n + 1`.
    pub fn dividers(&self) -> Vec<WidgetId> {
        self.parts.list(DIVIDER_LIST)
    }

    /// Returns the panes' sizes along the split.
    ///
    /// # Returns
    ///
    /// One size per pane, in pixels; `0` for a collapsed pane.
    pub fn sizes(&self) -> Vec<u32> {
        self.panes.iter().map(|pane| pane.size).collect()
    }

    /// Returns where each divider starts, measured from the inside of the split view's left
    /// (or top) border.  With a first pane 140 pixels wide, divider `0` is at `140`.  Save these
    /// and give them back to [`SplitView::set_position`] to restore a layout.
    ///
    /// # Returns
    ///
    /// One position per divider.
    pub fn positions(&self) -> Vec<i32> {
        sizing::positions(&self.panes, DIVIDER_THICKNESS)
    }

    /// Moves a divider as dragging it would, without emitting an event: the panes on either
    /// side change size, within their limits.  Set several dividers first to last.
    ///
    /// # Arguments
    ///
    /// * `divider` - The divider's index.
    /// * `position` - Where it should start, as [`SplitView::positions`] reports it.
    ///
    /// # Returns
    ///
    /// `true` if the divider moved; `false` if there is no such divider, it is already as near
    /// as the limits allow, or a pane next to it is collapsed.
    pub fn set_position(&mut self, divider: usize, position: i32) -> bool {
        let Some(&now) = self.positions().get(divider) else {
            return false;
        };
        let wanted = i64::from(self.panes[divider].size) + i64::from(position - now);
        let moved = sizing::move_divider(&mut self.panes, divider, wanted);

        if moved {
            self.request_arrange_parts();
        }

        moved
    }

    /// Returns whether a pane is collapsed.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    ///
    /// # Returns
    ///
    /// `true` if it is collapsed; `false` if it is open or there is no such pane.
    pub fn is_collapsed(&self, pane: usize) -> bool {
        self.panes.get(pane).is_some_and(|p| p.collapsed.is_some())
    }

    /// Collapses or restores the panes next to a divider, as double-clicking it does, without
    /// emitting an event.
    ///
    /// # Arguments
    ///
    /// * `divider` - The divider's index.
    ///
    /// # Returns
    ///
    /// `true` if a pane was collapsed or restored.
    pub fn toggle_collapse(&mut self, divider: usize) -> bool {
        let changed = sizing::toggle_collapse(&mut self.panes, divider);

        if changed {
            self.request_arrange_parts();
        }

        changed
    }

    /// Returns the index of the divider with an ID.
    ///
    /// # Arguments
    ///
    /// * `id` - A part's ID.
    ///
    /// # Returns
    ///
    /// The divider's index, or `None` if `id` is not a divider.
    fn divider_index(&self, id: WidgetId) -> Option<usize> {
        self.parts.list(DIVIDER_LIST).iter().position(|&d| d == id)
    }

    /// Arranges the parts again and emits `ValueChanged`.
    ///
    /// # Arguments
    ///
    /// * `ctx` - The context used to emit the event.
    fn changed(&mut self, ctx: &mut EventCtx) {
        self.request_arrange_parts();
        ctx.emit(Event::ValueChanged { id: self.get_id() });
    }

    /// Returns a point's coordinate along the split.
    ///
    /// # Arguments
    ///
    /// * `position` - A point.
    ///
    /// # Returns
    ///
    /// Its `x` for side-by-side panes, its `y` for stacked ones.
    fn along(&self, position: Point) -> i32 {
        match self.direction {
            SplitDirection::Horizontal => position.x,
            SplitDirection::Vertical => position.y,
        }
    }

    /// Returns the space inside the border along the split.
    ///
    /// # Returns
    ///
    /// The length the panes and dividers fill, in pixels.
    fn length(&self) -> u32 {
        let area = self.get_size();
        let outer = match self.direction {
            SplitDirection::Horizontal => area.w,
            SplitDirection::Vertical => area.h,
        };

        outer.saturating_sub(2)
    }

    /// Returns the space inside the border across the split.
    ///
    /// # Returns
    ///
    /// The panes' height for side-by-side panes, their width for stacked ones.
    fn across(&self) -> u32 {
        let area = self.get_size();
        let outer = match self.direction {
            SplitDirection::Horizontal => area.h,
            SplitDirection::Vertical => area.w,
        };

        outer.saturating_sub(2)
    }

    /// Returns a rectangle at a place along the split, filling it across.
    ///
    /// # Arguments
    ///
    /// * `at` - The start along the split, in the split view's coordinates.
    /// * `length` - The length along the split.
    /// * `across` - The length across the split.
    ///
    /// # Returns
    ///
    /// The rectangle, inside the border.
    fn slot(&self, at: i32, length: u32, across: u32) -> Rect {
        match self.direction {
            SplitDirection::Horizontal => Rect::new(at, 1, length, across),
            SplitDirection::Vertical => Rect::new(1, at, across, length),
        }
    }

    /// Returns where the outline goes for a drag: where the divider would start, as near as
    /// the two panes' limits allow.
    ///
    /// # Arguments
    ///
    /// * `drag` - The drag.
    ///
    /// # Returns
    ///
    /// The outline's start along the split, in the split view's coordinates.
    fn outline_at(&self, drag: Drag) -> i32 {
        let mut trial = self.panes.clone();

        sizing::move_divider(&mut trial, drag.divider, drag.wanted);

        let position = sizing::positions(&trial, DIVIDER_THICKNESS)[drag.divider];

        // Centered on where the divider will be.
        1 + position + (DIVIDER_THICKNESS as i32 - (OUTLINE_WIDTH as i32 + 2)) / 2
    }

    /// Makes the panes and dividers fill the length inside the border, sharing any change by
    /// stretch factor.
    fn fit(&mut self) {
        let length = self.length();

        if self.fitted == Some(length) || self.panes.is_empty() {
            return;
        }

        let dividers = DIVIDER_THICKNESS * (self.panes.len() as u32 - 1);
        let used: u64 = self.panes.iter().map(|p| u64::from(p.size)).sum();
        let delta = i64::from(length) - i64::from(dividers) - used as i64;

        sizing::distribute(&mut self.panes, delta);
        self.fitted = Some(length);
    }
}

/// Hides or shows a part, if it exists and differs.
///
/// # Arguments
///
/// * `cache` - The cache holding the part.
/// * `id` - The part's ID.
/// * `hidden` - Whether it should be hidden.
fn set_hidden(cache: &mut WidgetCache, id: WidgetId, hidden: bool) {
    if let Some(widget) = cache.get_mut(id)
        && widget.is_hidden() != hidden
    {
        widget.set_hidden(hidden);
    }
}

/// Remembers each pane's size along the split, and which panes are collapsed.
///
/// The state holds `sizes` (one per pane) and `collapsed` (the size before collapsing, or `-1`
/// for an open pane).  It is restored only when the split view still has the same number of
/// panes; each size is clamped to the pane's limits, and a pane that is no longer collapsible
/// opens.
impl Persist for SplitView {
    /// Writes the pane sizes and collapsed panes.
    ///
    /// # Arguments
    ///
    /// * `state` - The state to fill.
    fn save_state(&self, state: &mut WidgetState) {
        state.set_ints(
            "sizes",
            self.panes.iter().map(|p| i64::from(p.size)).collect(),
        );
        state.set_ints(
            "collapsed",
            self.panes
                .iter()
                .map(|p| p.collapsed.map_or(-1, i64::from))
                .collect(),
        );
    }

    /// Gives the panes their remembered sizes.  The panes are fitted to the split view's length
    /// again at the next arrangement.
    ///
    /// # Arguments
    ///
    /// * `state` - The remembered state.
    fn restore_state(&mut self, state: &WidgetState) {
        let Some(sizes) = state.ints("sizes").filter(|s| s.len() == self.panes.len()) else {
            return;
        };
        let collapsed = state
            .ints("collapsed")
            .filter(|c| c.len() == self.panes.len());

        for (index, pane) in self.panes.iter_mut().enumerate() {
            let before = collapsed.and_then(|c| u32::try_from(c[index]).ok());

            pane.collapsed = None;

            let (min, max) = pane.limits();
            let clamp = |wanted: i64| wanted.clamp(i64::from(min), i64::from(max)) as u32;

            match before.filter(|_| pane.pane.is_collapsible()) {
                Some(before) => {
                    pane.collapsed = Some(clamp(i64::from(before)));
                    pane.size = 0;
                }
                None => pane.size = clamp(sizes[index]),
            }
        }

        self.fitted = None;
        self.request_arrange_parts();
    }
}
