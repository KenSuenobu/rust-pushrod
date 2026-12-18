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

//! # Containers, z-order, and tab order
//!
//! How the widgets of a form nest inside each other, which one is drawn on top, and the order
//! the Tab key visits them in.
//!
//! | Gesture | What it does |
//! |---|---|
//! | Drop a widget onto a group box, frame, or panel | Makes it the container's child; its origin becomes relative to the container |
//! | Move a group box | Moves the widgets inside it with it |
//! | **Form ▸ Bring to Front** | Draws the selected widgets over their siblings |
//! | **Form ▸ Send to Back** | Draws the selected widgets under their siblings |
//! | **Form ▸ Tab Order** | Numbers every widget that takes the keyboard; clicking them in sequence sets the order |
//! | Escape, or **Form ▸ Tab Order** again | Finishes setting the tab order |
//!
//! * **Containers.**  Group boxes, frames, and panels ([`CONTAINER_TYPES`]) are marked as
//!   containers in Pushrod design mode ([`mark_containers`]), even while they are empty, so a
//!   widget dragged from the palette or moved on the form drops into the one under the pointer.
//!   Pushrod makes the dropped widget the container's child, with its origin relative to the
//!   container, and the [`selection`] module writes the new parent and origin
//!   back to the resource file.  A child moves with its container, so moving a group box moves
//!   the widgets inside it, and their positions in the file do not change.
//! * **One order for drawing and for Tab.**  The resource file keeps each container's children
//!   in one order.  The form loader builds them in that order, depth first, so a widget later
//!   in it is drawn over the earlier ones, and Pushrod's Tab key visits the widgets in the order
//!   they were built.  Bring to Front moves a widget to the end of its container's children,
//!   and Send to Back moves it to the start ([`stacking_edit`]), so they change the Tab order
//!   too; the Tab Order mode changes the drawing order only as far as the Tab order needs.
//! * **Tab order mode.**  **Form ▸ Tab Order** covers the form with a [`TabOrderLayer`], which
//!   shows a numbered badge on every widget that can take the keyboard focus ([`tab_stops`]),
//!   in the order Tab visits them.  Clicking a widget makes it the next one in its container:
//!   right after the widget clicked before it in the same container, or before every other
//!   widget of that container that takes the keyboard ([`tab_order_edit`]).  The badges of the
//!   widgets clicked are drawn black; the others are white.  When every widget has been
//!   clicked, the next click starts again.  Escape, or **Form ▸ Tab Order** again, finishes.
//! * **One undo step each.**  Bring to Front, Send to Back, and each click in Tab Order mode is
//!   a restack edit on the undo stack, written back to the resource file by the
//!   [`selection`] module as Pushrod reports it.
//!
//! ```mermaid
//! flowchart LR
//!     open[Form opened or widget added] --> mark[mark_containers]
//!     mark --> drop[Pushrod drops into the container]
//!     drop --> reparent[Reparent edit]
//!     front[Bring to Front, Send to Back] --> stacking[stacking_edit]
//!     click[Click in Tab Order mode] --> taborder[tab_order_edit]
//!     reparent --> undo[Undo stack]
//!     stacking --> undo
//!     taborder --> undo
//!     undo -->|DesignChanged| file[write_back: parent, origin, and sibling order]
//!     file --> loader[Form loader builds in sibling order]
//!     loader --> tab[Tab key order at run time]
//! ```

use std::collections::HashSet;

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::design::DesignEdit;
use pushrod::engine::{Engine, Ui};
use pushrod::event::{EngineEvent, EngineEventKind, Event, Propagation};
use pushrod::filter::FilterTarget;
use pushrod::font::Font;
use pushrod::form::{FormFile, FormHandle};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::widget::{Widget, WidgetCore, WidgetId};

use crate::app::{self, ChassisState, Command};
use crate::designer::selection;
use crate::designer::surface::{SurfaceIds, clear_layer};
use crate::editors::references::widget_name;
use crate::resource_commands;

/// The registered widget types the designer treats as containers, even while empty: a widget
/// dropped onto one becomes its child.
pub const CONTAINER_TYPES: [&str; 3] = ["pushrod.group_box", "pushrod.frame", "pushrod.panel"];

/// The height of a tab order badge, in pixels.
pub const BADGE_H: u32 = 16;

/// The space on each side of a badge's number, in pixels.
pub const BADGE_PAD: u32 = 4;

/// The point size of a badge's number.
pub const BADGE_TEXT_SIZE: u16 = 11;

/// The fill of the badge of a widget clicked in this Tab Order session, and the ink of the
/// others.
pub const BADGE_INK: Color = Color::BLACK;

/// The fill of the badge of a widget not clicked yet, and the ink of the others.
pub const BADGE_PAPER: Color = Color::WHITE;

/// The status bar's message while Tab Order mode is on.
pub const TAB_ORDER_MESSAGE: &str = "Tab order: click the widgets in order; Escape to finish";

/// Returns whether widgets of a registered type are containers on the design surface.
///
/// # Arguments
///
/// * `type_name` - The registered type name, such as `pushrod.group_box`.
///
/// # Returns
///
/// `true` if it is one of [`CONTAINER_TYPES`].
pub fn is_container_type(type_name: &str) -> bool {
    CONTAINER_TYPES.contains(&type_name)
}

/// Marks every group box, frame, and panel of the form built on the surface as a container in
/// Pushrod design mode, so a widget dropped onto one, even an empty one, becomes its child.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `file` - The resource file.
/// * `form` - The form built on the surface.
///
/// # Returns
///
/// How many widgets are marked.
pub fn mark_containers(cache: &mut WidgetCache, file: &FormFile, form: &FormHandle) -> usize {
    let mut marked = 0;

    for (number, record) in file.objects.iter().enumerate() {
        if let Some(id) = form.id(number as u32)
            && is_container_type(&record.type_name)
        {
            cache.set_design_container(id, true);
            marked += 1;
        }
    }

    marked
}

/// Which way [`stacking_edit`] moves the selection among its siblings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stacking {
    /// To the end of its container's children: drawn over its siblings, and last in Tab order
    /// among them.
    Front,
    /// To the start of its container's children: drawn under its siblings, and first in Tab
    /// order among them.
    Back,
}

/// Builds the edit that brings the selection to the front of its siblings, or sends it to the
/// back.  The selected widgets keep their order among themselves; a widget inside another
/// selected widget moves with it, and a widget its container's layout places is left out,
/// as with the other **Form** menu commands (see [`selection::nudged`]).  A composite's own
/// parts stay where they are.
///
/// # Arguments
///
/// * `cache` - The widget cache, in design mode.
/// * `stacking` - Which way to move.
///
/// # Returns
///
/// One restack per widget that moves, as one undo step; `None` when nothing would move.
pub fn stacking_edit(cache: &WidgetCache, stacking: Stacking) -> Option<DesignEdit> {
    let mut widgets = selection::nudged(cache);

    widgets.sort_by_key(|&id| cache.stacking_index(id));

    // Sending to the back, the selected widget furthest back goes last, so it ends up first.
    if stacking == Stacking::Back {
        widgets.reverse();
    }

    let mut siblings: Vec<(WidgetId, Vec<WidgetId>)> = Vec::new();
    let mut edits = Vec::new();

    for id in widgets {
        let Some(parent) = cache.get(id).map(|widget| widget.get_parent()) else {
            continue;
        };
        let at = match siblings.iter().position(|(p, _)| *p == parent) {
            Some(at) => at,
            None => {
                siblings.push((parent, cache.children_of(parent).to_vec()));
                siblings.len() - 1
            }
        };
        let list = &mut siblings[at].1;
        let Some(before) = list.iter().position(|&child| child == id) else {
            continue;
        };

        list.remove(before);

        let objects = list.iter().map(|&child| !cache.is_part(child));
        let after = match stacking {
            Stacking::Front => objects
                .clone()
                .rposition(|object| object)
                .map_or(before, |last| last + 1)
                .max(before),
            Stacking::Back => objects
                .clone()
                .position(|object| object)
                .map_or(before, |first| first.min(before)),
        };

        list.insert(after, id);

        if before != after {
            edits.push(DesignEdit::Restack { id, before, after });
        }
    }

    match edits.len() {
        0 => None,
        1 => edits.pop(),
        _ => Some(DesignEdit::Group(edits)),
    }
}

/// Returns the widgets of the form that the Tab key visits, in the order it visits them once
/// the form is saved and loaded: depth first through the form, each container's children in
/// their order.  Only the form's own widgets count (not a composite's parts), and only those
/// that can take the keyboard focus.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `form` - The form built on the surface.
///
/// # Returns
///
/// The widgets in Tab order; empty if none takes the keyboard.
pub fn tab_stops(cache: &WidgetCache, form: &FormHandle) -> Vec<WidgetId> {
    let objects: HashSet<WidgetId> = form.widget_ids().into_iter().collect();
    let root = form.root();
    let mut stops = Vec::new();
    let mut stack = vec![root];

    while let Some(id) = stack.pop() {
        let Some(widget) = cache.get(id) else {
            continue;
        };

        if id != root && widget.is_focusable() {
            stops.push(id);
        }

        stack.extend(
            cache
                .children_of(id)
                .iter()
                .rev()
                .filter(|child| objects.contains(child)),
        );
    }

    stops
}

/// Returns the form's widget under a point: the one drawn on top there, inside the innermost
/// container.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `form` - The form built on the surface.
/// * `position` - The point, in window coordinates.
///
/// # Returns
///
/// The widget; `None` over the form's empty space or outside the form.
pub fn object_at(cache: &WidgetCache, form: &FormHandle, position: Point) -> Option<WidgetId> {
    let objects: HashSet<WidgetId> = form.widget_ids().into_iter().collect();

    deepest(cache, &objects, form.root(), position)
}

/// Finds the deepest of the form's widgets under a point, inside a widget.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `objects` - The form's widgets.
/// * `id` - The widget to look inside.
/// * `position` - The point, in window coordinates.
///
/// # Returns
///
/// The widget; `None` if none of the widget's children is under the point.
fn deepest(
    cache: &WidgetCache,
    objects: &HashSet<WidgetId>,
    id: WidgetId,
    position: Point,
) -> Option<WidgetId> {
    for &child in cache.children_of(id).iter().rev() {
        let shown = cache.get(child).is_some_and(|widget| !widget.is_hidden());
        let under = cache
            .visible_rect(child)
            .is_some_and(|visible| visible.contains(position.x, position.y));

        if !(shown && under) {
            continue;
        }

        if let Some(found) = deepest(cache, objects, child, position) {
            return Some(found);
        }

        if objects.contains(&child) {
            return Some(child);
        }
    }

    None
}

/// Builds the edit that makes a widget the next in Tab order within its container: right
/// after the last widget of the same container in `assigned`, and before every other widget
/// of that container that takes the keyboard.  A widget already there is not moved, so the
/// drawing order changes no more than the Tab order needs.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `form` - The form built on the surface.
/// * `assigned` - The widgets clicked before it, in order.
/// * `id` - The widget clicked.
///
/// # Returns
///
/// The restack; `None` if the widget is already in its place, or is not one of the form's.
pub fn tab_order_edit(
    cache: &WidgetCache,
    form: &FormHandle,
    assigned: &[WidgetId],
    id: WidgetId,
) -> Option<DesignEdit> {
    let parent = cache.get(id)?.get_parent();

    if id == form.root() || !form.widget_ids().contains(&id) {
        return None;
    }

    let stops: HashSet<WidgetId> = tab_stops(cache, form).into_iter().collect();
    let siblings = cache.children_of(parent);
    let current = siblings.iter().position(|&child| child == id)?;
    let others: Vec<WidgetId> = siblings
        .iter()
        .copied()
        .filter(|&child| child != id)
        .collect();
    let lower = assigned
        .iter()
        .rev()
        .find_map(|previous| others.iter().position(|child| child == previous))
        .map_or(0, |previous| previous + 1);
    let upper = others
        .iter()
        .enumerate()
        .skip(lower)
        .find(|(_, child)| stops.contains(child) && !assigned.contains(child))
        .map_or(others.len(), |(at, _)| at);
    let target = current.clamp(lower, upper.max(lower));

    (target != current).then_some(DesignEdit::Restack {
        id,
        before: current,
        after: target,
    })
}

/// What Tab Order mode remembers between clicks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TabOrderState {
    /// The widgets clicked so far in this session, in order.
    pub assigned: Vec<WidgetId>,
}

/// One badge the [`TabOrderLayer`] draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Badge {
    /// The badge's upper left-hand corner, relative to the layer: the widget's corner.
    pub at: Point,
    /// The widget's place in Tab order, from 1.
    pub number: usize,
    /// `true` if the widget was clicked in this session.
    pub assigned: bool,
}

/// The layer Tab Order mode lays over the design surface's content: it draws a numbered badge
/// on the upper left-hand corner of every widget that takes the keyboard, and takes the
/// clicks meant for the form, so they set the order instead of selecting.  It is hidden while
/// Tab Order mode is off.
#[derive(Debug)]
pub struct TabOrderLayer {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The badges, in Tab order.
    badges: Vec<Badge>,
}

impl TabOrderLayer {
    /// Creates a hidden layer with no badges.
    ///
    /// # Returns
    ///
    /// The layer.
    pub fn new() -> Self {
        let mut layer = Self {
            core: WidgetCore::new(point(0, 0), size(0, 0)),
            badges: Vec::new(),
        };

        layer.set_hidden(true);
        layer
    }

    /// Returns the badges.
    ///
    /// # Returns
    ///
    /// The badges, in Tab order.
    pub fn badges(&self) -> &[Badge] {
        &self.badges
    }

    /// Changes the badges, and repaints the layer if they changed.
    ///
    /// # Arguments
    ///
    /// * `badges` - The badges, in Tab order.
    pub fn set_badges(&mut self, badges: Vec<Badge>) {
        if self.badges != badges {
            self.badges = badges;
            self.set_invalidated(true);
        }
    }
}

impl Default for TabOrderLayer {
    /// Creates a hidden layer with no badges.
    ///
    /// # Returns
    ///
    /// The layer.
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for TabOrderLayer {
    /// Returns the layer's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the layer's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws each badge: a box as wide as its number, black with a white number for a widget
    /// clicked in this session, white with a black border and number for the others.  Flat,
    /// as Pushrod draws everything: no shadow, gradient, or rounding.  Nothing else is drawn,
    /// so the form shows through.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the layer.
    fn paint(&self, p: &mut dyn Painter) {
        clear_layer(p);

        for badge in &self.badges {
            let (paper, ink) = if badge.assigned {
                (BADGE_INK, BADGE_PAPER)
            } else {
                (BADGE_PAPER, BADGE_INK)
            };
            let style = TextStyle::new(
                Font::default().with_size(BADGE_TEXT_SIZE),
                ink,
                TextJustify::Center,
            );
            let number = badge.number.to_string();
            let width = (p.text_width(&style, &number) + 2 * BADGE_PAD).max(BADGE_H);
            let line = p.line_height(&style).min(BADGE_H);
            let bounds = Rect::new(badge.at.x, badge.at.y, width, BADGE_H);

            p.fill_rect(bounds, BADGE_INK);
            p.fill_rect(
                Rect::new(bounds.x + 1, bounds.y + 1, width - 2, BADGE_H - 2),
                paper,
            );
            paint::text(
                p,
                Rect::new(
                    bounds.x,
                    bounds.y + ((BADGE_H - line) / 2) as i32,
                    width,
                    line,
                ),
                &style,
                ink,
                &number,
                Truncate::None,
            );
        }
    }
}

/// Returns whether Tab Order mode is on: its layer is showing.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The design surface's widgets.
///
/// # Returns
///
/// `true` while the layer is shown.
pub fn tab_order_active(cache: &WidgetCache, ids: &SurfaceIds) -> bool {
    cache
        .get(ids.tab_order)
        .is_some_and(|layer| !layer.is_hidden())
}

/// Makes the Tab Order layer cover the surface's content, on top of the form, and draws a
/// badge for every widget of the form that takes the keyboard.  Does nothing while Tab Order
/// mode is off.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state: the surface, its form, and the widgets clicked.
pub fn show_tab_order(cache: &mut WidgetCache, state: &ChassisState) {
    let ids = state.ids.surface;

    if !tab_order_active(cache, &ids) {
        return;
    }

    let Some(form) = state.designer.form() else {
        return;
    };
    let extent = cache.get(ids.content).map_or(size(0, 0), |c| c.get_size());
    let base = cache.absolute_origin(ids.content);
    let badges: Vec<Badge> = tab_stops(cache, form)
        .into_iter()
        .enumerate()
        .map(|(at, id)| {
            let corner = cache.absolute_origin(id);

            Badge {
                at: point(corner.x - base.x, corner.y - base.y),
                number: at + 1,
                assigned: state.tab_order.assigned.contains(&id),
            }
        })
        .collect();
    let last = cache.children_of(ids.content).len().saturating_sub(1);

    // Over the form, which was added to the content after the layer.
    if cache.stacking_index(ids.tab_order) != Some(last) {
        let _ = cache.set_stacking_index(ids.tab_order, last);
    }

    if let Some(layer) = cache.get_as_mut::<TabOrderLayer>(ids.tab_order) {
        if layer.get_origin() != point(0, 0) {
            layer.set_origin(point(0, 0));
        }

        if layer.get_size() != extent {
            layer.set_size(extent);
        }

        layer.set_badges(badges);
    }
}

/// Turns Tab Order mode on: clears the selection, forgets earlier clicks, and shows the layer
/// with its badges.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
///
/// # Returns
///
/// `true` if the mode is now on; `false` when no form is shown.
pub fn start_tab_order(state: &mut ChassisState, ui: &mut Ui<ChassisState>) -> bool {
    if state.designer.form().is_none() {
        return false;
    }

    state.tab_order.assigned.clear();
    ui.widgets().set_design_selection(&[]);

    if let Some(layer) = ui.widgets().get_mut(state.ids.surface.tab_order) {
        layer.set_hidden(false);
    }

    show_tab_order(ui.widgets(), state);
    report(state, ui, TAB_ORDER_MESSAGE);
    true
}

/// Turns Tab Order mode off: hides the layer, so clicks select again.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
///
/// # Returns
///
/// `true` if the mode was on.
pub fn end_tab_order(state: &mut ChassisState, ui: &mut Ui<ChassisState>) -> bool {
    if !tab_order_active(ui.widgets(), &state.ids.surface) {
        return false;
    }

    state.tab_order.assigned.clear();

    if let Some(layer) = ui.widgets().get_mut(state.ids.surface.tab_order) {
        layer.set_hidden(true);
    }

    report(state, ui, "");
    true
}

/// Handles a click in Tab Order mode: makes the widget under the pointer the next in Tab order
/// within its container, as one undo step.  A click on a widget that does not take the
/// keyboard, or on one already clicked, does nothing.  When every widget has been clicked, the
/// click starts the order again.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `position` - The pointer, in window coordinates.
///
/// # Returns
///
/// `true` if the click set a widget's place.
pub fn tab_order_click(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    position: Point,
) -> bool {
    let Some(form) = state.designer.form() else {
        return false;
    };
    let stops = tab_stops(ui.widgets(), form);
    let Some(id) = object_at(ui.widgets(), form, position).filter(|id| stops.contains(id)) else {
        return false;
    };

    if stops
        .iter()
        .all(|stop| state.tab_order.assigned.contains(stop))
    {
        state.tab_order.assigned.clear();
    }

    if state.tab_order.assigned.contains(&id) {
        return false;
    }

    let edit = tab_order_edit(ui.widgets(), form, &state.tab_order.assigned, id);

    state.tab_order.assigned.push(id);

    if let Some(edit) = edit {
        ui.push_command(edit, state);
        resource_commands::sync_history(state, ui);
    }

    show_tab_order(ui.widgets(), state);

    let number = state
        .designer
        .form()
        .map(|form| tab_stops(ui.widgets(), form))
        .and_then(|stops| stops.iter().position(|&stop| stop == id))
        .map_or(0, |at| at + 1);
    let name = match (state.resources.as_ref(), state.designer.form()) {
        (Some(file), Some(form)) => selection::object_of(file, form, id)
            .map(|object| widget_name(file, object))
            .unwrap_or_default(),
        _ => String::new(),
    };

    report(state, ui, &format!("Tab order: {name} is {number}"));
    true
}

/// Returns whether this module runs a command: Bring to Front, Send to Back, or Tab Order.
///
/// # Arguments
///
/// * `command` - The command.
///
/// # Returns
///
/// `true` for the three.
pub fn handles(command: Command) -> bool {
    matches!(
        command,
        Command::BringToFront | Command::SendToBack | Command::TabOrder
    )
}

/// Runs Bring to Front, Send to Back, or Tab Order.  Bring to Front and Send to Back are one
/// undo step each; Tab Order turns Tab Order mode on, or off when it is on.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `command` - The command.
///
/// # Returns
///
/// `true` if anything changed.
pub fn run(state: &mut ChassisState, ui: &mut Ui<ChassisState>, command: Command) -> bool {
    state.last_command = Some(command);

    let stacking = match command {
        Command::BringToFront => Stacking::Front,
        Command::SendToBack => Stacking::Back,
        Command::TabOrder => {
            return if tab_order_active(ui.widgets(), &state.ids.surface) {
                end_tab_order(state, ui)
            } else {
                start_tab_order(state, ui)
            };
        }
        _ => return false,
    };
    let Some(edit) = stacking_edit(ui.widgets(), stacking) else {
        return false;
    };

    ui.push_command(edit, state);
    resource_commands::sync_history(state, ui);
    show_tab_order(ui.widgets(), state);
    true
}

/// Shows a message in the status bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `message` - The message; empty for none.
fn report(state: &mut ChassisState, ui: &mut Ui<ChassisState>, message: &str) {
    if state.message != message {
        state.message = message.to_string();
        app::refresh_status(ui.widgets(), state);
    }
}

/// Connects Tab Order mode to the window: a left click on its layer sets the order, Escape
/// finishes, and the badges follow every change to the form, such as an undo.
///
/// # Arguments
///
/// * `engine` - The engine.
pub fn connect(engine: &mut Engine<ChassisState>) {
    engine.on_engine_event_filtered(
        &[EngineEventKind::DesignChanged],
        |state: &mut ChassisState, ui, event| {
            if let EngineEvent::DesignChanged { .. } = event {
                show_tab_order(ui.widgets(), state);
            }
        },
    );

    engine.add_event_filter(
        FilterTarget::Application,
        |state: &mut ChassisState, ui, event| {
            if !tab_order_active(ui.widgets(), &state.ids.surface) {
                return Propagation::Continue;
            }

            match event {
                Event::PointerPressed {
                    id,
                    button: MouseButton::Left,
                    position,
                    ..
                } if *id == state.ids.surface.tab_order => {
                    tab_order_click(state, ui, *position);
                    Propagation::Stop
                }
                Event::KeyPressed {
                    key: Key::Escape, ..
                } => {
                    end_tab_order(state, ui);
                    Propagation::Stop
                }
                _ => Propagation::Continue,
            }
        },
    );
}
