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

/// Returns the markers on a surface: the code indicators and the inheritance marks.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `content` - The surface's content.
///
/// # Returns
///
/// The IDs of the content's [`CodeMarker`]s and [`InheritedMarker`]s, in drawing order.
fn markers(cache: &WidgetCache, content: WidgetId) -> Vec<WidgetId> {
    cache
        .children_of(content)
        .iter()
        .copied()
        .filter(|&id| {
            cache.get_as::<CodeMarker>(id).is_some()
                || cache.get_as::<InheritedMarker>(id).is_some()
        })
        .collect()
}

/// Says whether a marker on the surface is the one wanted at a place.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The marker.
/// * `wanted` - The marker wanted: its place, and for an inheritance mark whether it is hollow
///   (`None` for a code indicator).
///
/// # Returns
///
/// `true` when the marker is of the wanted kind, at the wanted place.
fn is_wanted(cache: &WidgetCache, id: WidgetId, wanted: &(Point, Option<bool>)) -> bool {
    let kind = match wanted.1 {
        None => cache.get_as::<CodeMarker>(id).is_some(),
        Some(hollow) => cache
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

            has_code(file, &registry, object, known).then(|| {
                let right = visible.x + visible.w as i32;

                point(
                    right - MARKER_SIZE as i32 - MARKER_INSET - base.x,
                    visible.y + MARKER_INSET - base.y,
                )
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
    let wanted: Vec<(Point, Option<bool>)> = places(cache, state)
        .into_iter()
        .map(|at| (at, None))
        .chain(
            inheritance::places(cache, state)
                .into_iter()
                .map(|(at, hollow)| (at, Some(hollow))),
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

    for (at, hollow) in wanted {
        match hollow {
            None => cache.add_child(content, Box::new(CodeMarker::new(at))),
            Some(hollow) => cache.add_child(content, Box::new(InheritedMarker::new(at, hollow))),
        };
    }
}
