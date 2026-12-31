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

//! # Code indicator
//!
//! A small filled triangle set in from the upper right-hand corner of every widget on the
//! [design surface](super::surface) that has at least one event handler, so the form shows at a
//! glance which widgets already have code.
//!
//! * **Drawn by the design surface, not by the widget.**  Each triangle is a [`CodeMarker`],
//!   a small widget added to the surface's content after the form, so it is drawn over the
//!   form and is never saved in the resource file or generated into the application.
//! * **Flat.**  The triangle is black, with no bevel, gradient, shadow, glass, or rounded
//!   corner ([`triangle_rows`] builds it from solid rows), as Pushrod draws everything.
//! * **Event breakpoints.**  A widget with a handler the debugger stops in
//!   ([`event_breakpoints`]) also has a red dot ([`BreakpointMarker`]) left of the triangle.
//! * **Follows the code.**  A widget has a triangle when [`has_code`] is true: at least one of
//!   its events has a handler function in the form's code (the same test as the Events tab's
//!   count).  [`show`] runs again whenever the inspector refreshes or the form changes, so a
//!   triangle appears when a handler is added and disappears when it is removed.
//! * **With the inheritance marks.**  The same pass keeps the squares that mark a derived
//!   form's inherited widgets ([`inheritance`]), so both kinds stay over the form.
//! * **Not in a running form.**  The triangles belong to the design surface, so a form that is
//!   run or previewed does not show them.
//!
//! ```mermaid
//! flowchart LR
//!     code[Handler functions in the code] --> has[has_code per widget]
//!     file[Resource file and registry] --> has
//!     has --> show[show]
//!     show --> marker[CodeMarker in the upper right corner]
//! ```

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::form::FormFile;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::paint::Painter;
use pushrod::registry::WidgetRegistry;
use pushrod::widget::{Widget, WidgetCore, WidgetId};

use crate::app::{self, ChassisState};
use crate::debug::event_breakpoints;
use crate::designer::inheritance::{self, InheritedMarker};
use crate::designer::surface::clear_layer;
use crate::inspector::events;

/// The length of the triangle's two straight sides, in pixels.
pub const MARKER_SIZE: u32 = 8;

/// How far the triangle is set in from the widget's top and right edges, in pixels: one more than
/// the reach of a selection handle (half of [`pushrod::design::HANDLE_SIZE`]), so a selected
/// widget's black outline and handle never run into the triangle and turn it into a square.
pub const MARKER_INSET: i32 = 4;

/// The color of the triangle.
pub const MARKER_INK: Color = Color::BLACK;

/// The color of the breakpoint dot.
pub const BREAKPOINT_INK: Color = Color::RGB(204, 0, 0);

/// The space between the breakpoint dot and the triangle's box, in pixels.
pub const BREAKPOINT_GAP: i32 = 2;

/// The width of each row of the breakpoint dot, from the top down: a disc [`MARKER_SIZE`] pixels
/// across.
const DOT_ROWS: [u32; MARKER_SIZE as usize] = [4, 6, 8, 8, 8, 8, 6, 4];

/// Returns the rows of the triangle: a right angle in the upper right-hand corner, so the
/// triangle is `size` pixels wide on its top row and one pixel wide on its last.
///
/// # Arguments
///
/// * `size` - The length of the two straight sides, in pixels.
///
/// # Returns
///
/// One rectangle per row, relative to the triangle's box, from the top down.
pub fn triangle_rows(size: u32) -> Vec<Rect> {
    (0..size)
        .map(|row| Rect::new(row as i32, row as i32, size - row, 1))
        .collect()
}

/// Returns whether a widget has code: at least one of its events has a handler function.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `registry` - The widget registry that knows each type's events.
/// * `object` - The widget's object number.
/// * `known` - Whether the form's code has a function of a name.
///
/// # Returns
///
/// `true` if any event of the widget has a handler.
pub fn has_code(
    file: &FormFile,
    registry: &WidgetRegistry,
    object: u32,
    known: impl Fn(&str) -> bool,
) -> bool {
    events::count(&events::rows(file, registry, object, known)) > 0
}

/// The code indicator of one widget: a filled triangle.  It is a child of the design surface's
/// content, placed over the upper right-hand corner of the widget it marks.
#[derive(Debug)]
pub struct CodeMarker {
    /// Position, size, flags, and state.
    core: WidgetCore,
}

impl CodeMarker {
    /// Creates a marker at a place.
    ///
    /// # Arguments
    ///
    /// * `at` - The marker's upper left-hand corner, relative to the surface's content.
    ///
    /// # Returns
    ///
    /// The marker, [`MARKER_SIZE`] pixels square.
    pub fn new(at: Point) -> Self {
        Self {
            core: WidgetCore::new(at, size(MARKER_SIZE, MARKER_SIZE)),
        }
    }
}

impl Widget for CodeMarker {
    /// Returns the marker's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the marker's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the triangle, flat, in [`MARKER_INK`].  Nothing else is drawn.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the marker.
    fn paint(&self, p: &mut dyn Painter) {
        clear_layer(p);

        for row in triangle_rows(MARKER_SIZE) {
            p.fill_rect(row, MARKER_INK);
        }
    }
}

/// The mark of a widget with an event breakpoint: a flat red dot.  It is a child of the design
/// surface's content, left of the widget's code indicator.
#[derive(Debug)]
pub struct BreakpointMarker {
    /// Position, size, flags, and state.
    core: WidgetCore,
}

impl BreakpointMarker {
    /// Creates a marker at a place.
    ///
    /// # Arguments
    ///
    /// * `at` - The marker's upper left-hand corner, relative to the surface's content.
    ///
    /// # Returns
    ///
    /// The marker, [`MARKER_SIZE`] pixels square.
    pub fn new(at: Point) -> Self {
        Self {
            core: WidgetCore::new(at, size(MARKER_SIZE, MARKER_SIZE)),
        }
    }
}

impl Widget for BreakpointMarker {
    /// Returns the marker's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the marker's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the dot, flat, in [`BREAKPOINT_INK`].  Nothing else is drawn.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the marker.
    fn paint(&self, p: &mut dyn Painter) {
        clear_layer(p);

        for (row, &width) in DOT_ROWS.iter().enumerate() {
            let x = ((MARKER_SIZE - width) / 2) as i32;

            p.fill_rect(Rect::new(x, row as i32, width, 1), BREAKPOINT_INK);
        }
    }
}

/// Returns the markers on a surface: the code indicators, the breakpoint dots, and the
/// inheritance marks.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `content` - The surface's content.
///
/// # Returns
///
/// The IDs of the content's [`CodeMarker`]s, [`BreakpointMarker`]s, and [`InheritedMarker`]s,
/// in drawing order.
fn markers(cache: &WidgetCache, content: WidgetId) -> Vec<WidgetId> {
    cache
        .children_of(content)
        .iter()
        .copied()
        .filter(|&id| {
            cache.get_as::<CodeMarker>(id).is_some()
                || cache.get_as::<BreakpointMarker>(id).is_some()
                || cache.get_as::<InheritedMarker>(id).is_some()
        })
        .collect()
}

/// What a marker on the surface shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The widget has code.
    Code,
    /// The widget has an event breakpoint.
    Breakpoint,
    /// The widget is inherited; `true` when overridden here.
    Inherited(bool),
}

/// Says whether a marker on the surface is the one wanted at a place.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The marker.
/// * `wanted` - The marker wanted: its place and its kind.
///
/// # Returns
///
/// `true` when the marker is of the wanted kind, at the wanted place.
fn is_wanted(cache: &WidgetCache, id: WidgetId, wanted: &(Point, Kind)) -> bool {
    let kind = match wanted.1 {
        Kind::Code => cache.get_as::<CodeMarker>(id).is_some(),
        Kind::Breakpoint => cache.get_as::<BreakpointMarker>(id).is_some(),
        Kind::Inherited(hollow) => cache
            .get_as::<InheritedMarker>(id)
            .is_some_and(|marker| marker.overridden() == hollow),
    };

    kind && cache.get(id).is_some_and(|m| m.get_origin() == wanted.0)
}

/// Works out where the markers go: the upper right-hand corner of each visible widget of the
/// open form that has code.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
///
/// # Returns
///
/// The markers' upper left-hand corners, relative to the surface's content; empty when no
/// form is open.
pub fn places(cache: &WidgetCache, state: &ChassisState) -> Vec<Point> {
    widgets(cache, state)
        .into_iter()
        .map(|(at, _)| at)
        .collect()
}

/// Works out where the breakpoint dots go: left of the code indicator of each widget with an
/// event breakpoint.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
///
/// # Returns
///
/// The dots' upper left-hand corners, relative to the surface's content.
pub fn breakpoint_places(cache: &WidgetCache, state: &ChassisState) -> Vec<Point> {
    widgets(cache, state)
        .into_iter()
        .filter(|&(_, breaks)| breaks)
        .map(|(at, _)| point(at.x - MARKER_SIZE as i32 - BREAKPOINT_GAP, at.y))
        .collect()
}

/// Lists the visible widgets of the open form that have code.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
///
/// # Returns
///
/// For each, where its code indicator goes, and whether one of its handlers has a breakpoint.
fn widgets(cache: &WidgetCache, state: &ChassisState) -> Vec<(Point, bool)> {
    let (Some(file), Some(form)) = (state.resources.as_ref(), state.designer.form()) else {
        return Vec::new();
    };
    let registry = app::registry();
    let known = |name: &str| {
        state
            .code
            .buffer()
            .is_some_and(|buffer| buffer.functions.iter().any(|f| f.name == name))
    };
    let base = cache.absolute_origin(state.ids.surface.content);

    (0..file.objects.len() as u32)
        .filter_map(|object| {
            let id = form.id(object)?;
            let visible = cache.visible_rect(id)?;

            let rows = events::rows(file, &registry, object, known);

            (events::count(&rows) > 0).then(|| {
                let right = visible.x + visible.w as i32;
                let at = point(
                    right - MARKER_SIZE as i32 - MARKER_INSET - base.x,
                    visible.y + MARKER_INSET - base.y,
                );
                let breaks = rows
                    .iter()
                    .any(|row| row.has_code && event_breakpoints::is_set(state, &row.handler));

                (at, breaks)
            })
        })
        .collect()
}

/// Brings the triangles up to date: one in the corner of every widget with code, none for a
/// widget without.  The markers are added last, so they are drawn over the form, and are left
/// alone when nothing changed.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
pub fn show(cache: &mut WidgetCache, state: &ChassisState) {
    let content = state.ids.surface.content;
    let wanted: Vec<(Point, Kind)> = places(cache, state)
        .into_iter()
        .map(|at| (at, Kind::Code))
        .chain(
            breakpoint_places(cache, state)
                .into_iter()
                .map(|at| (at, Kind::Breakpoint)),
        )
        .chain(
            inheritance::places(cache, state)
                .into_iter()
                .map(|(at, hollow)| (at, Kind::Inherited(hollow))),
        )
        .collect();
    let current = markers(cache, content);
    let last = cache.children_of(content).len();
    let unchanged = current.len() == wanted.len()
        && current
            .iter()
            .zip(&wanted)
            .all(|(&id, wanted)| is_wanted(cache, id, wanted))
        // Still over the form: they are the last children.
        && current.iter().enumerate().all(|(n, &id)| {
            cache.stacking_index(id) == Some(last - current.len() + n)
        });

    if unchanged {
        return;
    }

    for id in current {
        let _ = cache.remove(id);
    }

    for (at, kind) in wanted {
        match kind {
            Kind::Code => cache.add_child(content, Box::new(CodeMarker::new(at))),
            Kind::Breakpoint => cache.add_child(content, Box::new(BreakpointMarker::new(at))),
            Kind::Inherited(hollow) => {
                cache.add_child(content, Box::new(InheritedMarker::new(at, hollow)))
            }
        };
    }
}
