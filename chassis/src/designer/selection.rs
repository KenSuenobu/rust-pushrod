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

//! # Selection, move, and resize
//!
//! How widgets on the [design surface](super::surface) are selected, moved, and resized, and
//! how the inspector and the status bar follow the selection.
//!
//! | Gesture | What it does |
//! |---|---|
//! | Click a widget | Selects it alone |
//! | Shift+click a widget | Adds it to the selection, or removes it |
//! | Drag on the form's empty space | Draws a selection rectangle; selects every widget wholly inside it (Shift adds them) |
//! | Drag a selected widget | Moves the whole selection together |
//! | Drag one of the eight handles | Resizes that widget |
//! | Arrow keys | Nudge the selection one grid step ([`nudge_delta`]) |
//! | Shift+arrow keys | Nudge the selection one pixel |
//!
//! * **Pushrod design mode does the pointer's work.**  The click, Shift+click, the selection
//!   rectangle, moving, and resizing are Pushrod's (see `pushrod::design`).  The surface turns on
//!   [`DesignMode::follow_drawing_mode`](pushrod::design::DesignMode::follow_drawing_mode), so
//!   a drag follows Pushrod's drawing mode: the widgets themselves follow the pointer while it is
//!   live, and a dotted outline does while it is outline.
//! * **The arrow keys nudge.**  While the Designer page is showing, a widget is selected, and
//!   no other widget has the keyboard (a click on the form takes it from them), the arrow keys
//!   move the selection by [`nudge_delta`]: one grid step, or one pixel with Shift.  A nudge is
//!   one undo step ([`nudge_edit`]), and a run of nudges of the same widgets merges into one
//!   ([`NudgeEdit`]).
//! * **Every change goes back to the resource file.**  Each move or resize Pushrod reports
//!   (`EngineEvent::DesignChanged`), from the pointer, a nudge, an undo, or a redo, is written to
//!   the form's object in the resource file ([`write_back`]), which is then marked modified.
//! * **The inspector and the status bar follow the selection.**  A [`SelectionSummary`]
//!   describes it: one widget's name, type, object ID, registry type, position, and size, or how
//!   many widgets are selected and the rectangle around them.  The status bar shows it, and so
//!   does the top of the inspector ([`build_inspector`], [`show_inspector`]), and both update
//!   while a widget is dragged.
//!
//! ```mermaid
//! flowchart LR
//!     pointer[Click, Shift+click, rectangle, drag, handle] --> design[Pushrod design mode]
//!     keys[Arrow keys] --> nudge[nudge_edit]
//!     nudge --> undo[Undo stack]
//!     design --> undo
//!     design -->|DesignSelectionChanged| summary[SelectionSummary]
//!     undo -->|DesignChanged| file[write_back to the resource file]
//!     file --> summary
//!     summary --> status[Status bar]
//!     summary --> inspector[Inspector]
//! ```

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::design::{DESIGN_FILTER, DesignEdit};
use pushrod::engine::{Engine, Ui};
use pushrod::event::{EngineEvent, EngineEventKind, Event, EventKind, Propagation};
use pushrod::filter::FilterTarget;
use pushrod::font::Font;
use pushrod::form::{FormFile, FormHandle, NO_OBJECT};
use pushrod::geometry::{Rect, point};
use pushrod::input::{Key, Modifiers};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::text::Text;

use crate::app::{self, ChassisState, Selection};
use crate::designer::history::NudgeEdit;
use crate::designer::surface;
use crate::editors::references::widget_name;
use crate::resource_commands;
use crate::workspace::{CAPTION_COLOR, CAPTION_H, CAPTION_INSET, CAPTION_SIZE, PANE_COLOR};

/// The point size of the selected widget's name at the top of the inspector.
pub const INSPECTOR_NAME_SIZE: u16 = 20;

/// The point size of the inspector's other lines.
pub const INSPECTOR_TEXT_SIZE: u16 = 13;

/// The color of the inspector's values: the name, the position, and the size.
pub const INSPECTOR_INK: Color = Color::BLACK;

/// How far in from the inspector's left edge its values start, in pixels.
pub const INSPECTOR_VALUE_X: i32 = 96;

/// The height of one line of the inspector, in pixels.
const LINE_H: u32 = 20;

/// The height of the name's line, in pixels.
const NAME_H: u32 = 30;

/// The width of every line of the inspector: the narrowest inspector, less the insets.
const LINE_W: u32 = crate::workspace::INSPECTOR_MIN - 2 * CAPTION_INSET.0 as u32;

/// What is selected on the design surface, as the inspector and the status bar describe it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionSummary {
    /// How many widgets are selected; at least 1.
    pub count: usize,
    /// One widget's name from the resource file's symbols (`OK_BUTTON`, or its object number
    /// when it has none); for several, `3 widgets`.
    pub name: String,
    /// One widget's type, such as `Button`; empty for several.
    pub type_name: String,
    /// One widget's registry type name, such as `pushrod.button`; empty for several.
    pub registry_name: String,
    /// One widget's object number in the resource file; `None` for several.
    pub object: Option<u32>,
    /// One widget's position (relative to its container) and size; for several, the rectangle
    /// around them, relative to the form.
    pub bounds: Rect,
}

impl SelectionSummary {
    /// Returns what the status bar shows for the selection.
    ///
    /// # Returns
    ///
    /// The status bar's selection, with this name, type, position, and size.
    pub fn status(&self) -> Selection {
        Selection {
            name: self.name.clone(),
            type_name: self.type_name.clone(),
            x: self.bounds.x,
            y: self.bounds.y,
            width: self.bounds.w,
            height: self.bounds.h,
        }
    }

    /// Returns the line under the name in the inspector.
    ///
    /// # Returns
    ///
    /// `Button · ID 7 · pushrod.button` for one widget, `Multiple selection` for several.
    pub fn details(&self) -> String {
        match self.object {
            Some(object) if self.count == 1 => {
                format!("{} · ID {object} · {}", self.type_name, self.registry_name)
            }
            _ => "Multiple selection".to_string(),
        }
    }
}

/// Returns the type a registry type name stands for, as the inspector shows it.
///
/// # Arguments
///
/// * `registry_name` - The registry type name, such as `pushrod.check_box`.
///
/// # Returns
///
/// The words after the last `.`, each capitalized: `Check Box`.
pub fn display_type(registry_name: &str) -> String {
    let base = registry_name.rsplit('.').next().unwrap_or(registry_name);

    base.split('_')
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();

            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect::<String>()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Returns the object in the resource file a widget on the surface was built from.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `form` - The form built on the surface.
/// * `id` - The widget.
///
/// # Returns
///
/// The object number; `None` if the widget is not one of the form's.
pub fn object_of(file: &FormFile, form: &FormHandle, id: WidgetId) -> Option<u32> {
    (0..file.objects.len() as u32).find(|&number| form.id(number) == Some(id))
}

/// Describes a selection on the surface.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `file` - The resource file.
/// * `form` - The form built on the surface.
/// * `selection` - The selected widgets.
///
/// # Returns
///
/// The summary; `None` when nothing (of the form) is selected.
pub fn summarize(
    cache: &WidgetCache,
    file: &FormFile,
    form: &FormHandle,
    selection: &[WidgetId],
) -> Option<SelectionSummary> {
    let selected: Vec<(WidgetId, u32)> = selection
        .iter()
        .filter_map(|&id| object_of(file, form, id).map(|object| (id, object)))
        .collect();

    match selected[..] {
        [] => None,
        [(id, object)] => {
            let widget = cache.get(id)?;
            let (origin, extent) = (widget.get_origin(), widget.get_size());
            let registry_name = file.objects[object as usize].type_name.clone();

            Some(SelectionSummary {
                count: 1,
                name: widget_name(file, object),
                type_name: display_type(&registry_name),
                registry_name,
                object: Some(object),
                bounds: Rect::new(origin.x, origin.y, extent.w, extent.h),
            })
        }
        _ => {
            let base = cache.absolute_origin(form.root());
            let rects: Vec<Rect> = selected
                .iter()
                .filter_map(|&(id, _)| {
                    let extent = cache.get(id)?.get_size();
                    let at = cache.absolute_origin(id);

                    Some(Rect::new(at.x - base.x, at.y - base.y, extent.w, extent.h))
                })
                .collect();
            let left = rects.iter().map(|r| r.x).min()?;
            let top = rects.iter().map(|r| r.y).min()?;
            let right = rects.iter().map(|r| r.x + r.w as i32).max()?;
            let bottom = rects.iter().map(|r| r.y + r.h as i32).max()?;

            Some(SelectionSummary {
                count: selected.len(),
                name: format!("{} widgets", selected.len()),
                type_name: String::new(),
                registry_name: String::new(),
                object: None,
                bounds: Rect::new(left, top, (right - left) as u32, (bottom - top) as u32),
            })
        }
    }
}

/// Returns how far an arrow key nudges the selection.
///
/// # Arguments
///
/// * `key` - The key pressed.
/// * `modifiers` - The modifier keys held.
/// * `grid` - The grid's spacing, in pixels.
///
/// # Returns
///
/// The distance across and down, in pixels: one grid step, or one pixel with Shift; `None` for
/// any other key, or with Ctrl, Alt, or the command key held.
pub fn nudge_delta(key: Key, modifiers: Modifiers, grid: u32) -> Option<(i32, i32)> {
    if modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) {
        return None;
    }

    let step = if modifiers.intersects(Modifiers::SHIFT) {
        1
    } else {
        grid.max(1) as i32
    };

    match key {
        Key::Left => Some((-step, 0)),
        Key::Right => Some((step, 0)),
        Key::Up => Some((0, -step)),
        Key::Down => Some((0, step)),
        _ => None,
    }
}

/// Returns the selected widgets a nudge moves: every selected widget of the designed form
/// except the form itself, those inside another selected widget (they move with it), and those
/// a layout places.
///
/// # Arguments
///
/// * `cache` - The widget cache.
///
/// # Returns
///
/// The widgets, in the order selected.
pub fn nudged(cache: &WidgetCache) -> Vec<WidgetId> {
    let Some(root) = cache.design_mode().map(|mode| mode.root()) else {
        return Vec::new();
    };
    let selection = cache.design_selection();
    let parent_of = |id: WidgetId| cache.get(id).map(|widget| widget.get_parent());

    selection
        .iter()
        .copied()
        .filter(|&id| id != root && cache.in_design_mode(id))
        .filter(|&id| {
            // No selected container between the widget and the form.
            let mut at = parent_of(id);

            while let Some(parent) = at.filter(|&parent| parent != root && parent != id) {
                if selection.contains(&parent) {
                    return false;
                }

                at = parent_of(parent).filter(|&up| up != parent);
            }

            true
        })
        .filter(|&id| {
            parent_of(id)
                .and_then(|parent| cache.get(parent))
                .is_some_and(|parent| !parent.has_layout())
        })
        .collect()
}

/// Builds the edit that nudges the selection.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `(dx, dy)` - How far to move, in pixels (see [`nudge_delta`]).
///
/// # Returns
///
/// One move, or a group of moves made as one undo step; `None` when nothing can be nudged.
pub fn nudge_edit(cache: &WidgetCache, (dx, dy): (i32, i32)) -> Option<DesignEdit> {
    let mut edits: Vec<DesignEdit> = nudged(cache)
        .into_iter()
        .filter_map(|id| {
            let origin = cache.get(id)?.get_origin();

            DesignEdit::move_to(cache, id, point(origin.x + dx, origin.y + dy)).ok()
        })
        .collect();

    match edits.len() {
        0 => None,
        1 => edits.pop(),
        _ => Some(DesignEdit::Group(edits)),
    }
}

/// Writes a widget's place on the surface back to its object in the resource file: its
/// position and size (the form keeps its own position, since the surface places it), and, if
/// it moved to another container or among its siblings, the order of the objects in its old
/// and new containers.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `file` - The resource file.
/// * `form` - The form built on the surface.
/// * `id` - The widget that changed.
///
/// # Returns
///
/// `true` if the file changed.
pub fn write_back(
    cache: &WidgetCache,
    file: &mut FormFile,
    form: &FormHandle,
    id: WidgetId,
) -> bool {
    let (Some(object), Some(widget)) = (object_of(file, form, id), cache.get(id)) else {
        return false;
    };
    let (origin, extent) = (widget.get_origin(), widget.get_size());
    let parent = widget.get_parent();
    let record = &mut file.objects[object as usize];
    let old_parent = record.parent;
    let mut changed = (record.width, record.height) != (extent.w, extent.h);

    record.width = extent.w;
    record.height = extent.h;

    if id == form.root() {
        return changed;
    }

    changed |= (record.x, record.y) != (origin.x, origin.y);
    record.x = origin.x;
    record.y = origin.y;
    changed |= relink(cache, file, form, parent);

    if let Some(old) = form.id(old_parent).filter(|&old| old != parent) {
        changed |= relink(cache, file, form, old);
    }

    changed
}

/// Makes a container's objects in the resource file match its widgets on the surface: the
/// same children, in the same order.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `file` - The resource file.
/// * `form` - The form built on the surface.
/// * `container` - The container's widget.
///
/// # Returns
///
/// `true` if the file changed.
fn relink(
    cache: &WidgetCache,
    file: &mut FormFile,
    form: &FormHandle,
    container: WidgetId,
) -> bool {
    let Some(parent) = object_of(file, form, container) else {
        return false;
    };
    let children: Vec<u32> = cache
        .children_of(container)
        .iter()
        .filter_map(|&child| object_of(file, form, child))
        .collect();

    if file.children(parent) == children
        && children
            .iter()
            .all(|&child| file.objects[child as usize].parent == parent)
    {
        return false;
    }

    let mut next = NO_OBJECT;

    for &child in children.iter().rev() {
        let record = &mut file.objects[child as usize];

        record.parent = parent;
        record.next_sibling = next;
        next = child;
    }

    file.objects[parent as usize].first_child = next;
    true
}

/// The IDs of the inspector's lines that follow the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InspectorIds {
    /// The selected widget's name, such as `OK_BUTTON`.
    pub name: WidgetId,
    /// Its type, object ID, and registry type, such as `Button · ID 7 · pushrod.button`.
    pub details: WidgetId,
    /// The **Position** line's value, such as `320, 230`.
    pub position: WidgetId,
    /// The **Size** line's value, such as `90 × 28`.
    pub size: WidgetId,
    /// The tab view holding the Properties and Events pages.
    pub tabs: WidgetId,
    /// The Events page's text.
    pub events: WidgetId,
    /// The close button, which collapses the inspector.
    pub close: WidgetId,
}

/// Adds one line of text to the inspector.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The inspector's pane.
/// * `(x, y)` - Where the line goes in the pane, in pixels.
/// * `(width, height)` - The line's size, in pixels.
/// * `font` - The font.
/// * `color` - The text's color.
/// * `text` - The text.
///
/// # Returns
///
/// The line's ID.
fn add_line<S: 'static>(
    engine: &mut Engine<S>,
    pane: WidgetId,
    (x, y): (i32, i32),
    (width, height): (u32, u32),
    font: Font,
    color: Color,
    text: &str,
) -> WidgetId {
    let mut line = Text::new(text)
        .at(x, y)
        .size(width, height)
        .font(font)
        .font_color(color);

    line.set_color(PANE_COLOR);
    engine.add_child_widget(pane, line)
}

/// Adds the top of the inspector, as in the mockup: the selected widget's name, its type, ID,
/// and registry type, then a **LAYOUT** heading with its **Position** and **Size**.  All are
/// empty until something is selected.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The inspector's pane, under its `INSPECTOR` caption.
///
/// # Returns
///
/// The IDs of the lines that follow the selection.
pub fn build_inspector<S: 'static>(engine: &mut Engine<S>, pane: WidgetId) -> InspectorIds {
    let x = CAPTION_INSET.0;
    let small = Font::default().with_size(INSPECTOR_TEXT_SIZE);
    let caption = Font::default().with_size(CAPTION_SIZE);
    let mut y = CAPTION_INSET.1 + CAPTION_H as i32 + 6;

    let name = add_line(
        engine,
        pane,
        (x, y),
        (LINE_W, NAME_H),
        Font::default().with_size(INSPECTOR_NAME_SIZE),
        INSPECTOR_INK,
        "",
    );
    y += NAME_H as i32;

    let details = add_line(
        engine,
        pane,
        (x, y),
        (LINE_W, LINE_H),
        small.clone(),
        CAPTION_COLOR,
        "",
    );
    let panel = crate::inspector::build_panel(engine, pane);
    let pane = panel.properties;
    let mut y = CAPTION_INSET.1;

    add_line(
        engine,
        pane,
        (x, y),
        (LINE_W, LINE_H),
        caption,
        CAPTION_COLOR,
        "LAYOUT",
    );
    y += LINE_H as i32 + 4;

    let label_w = (INSPECTOR_VALUE_X - x) as u32;
    let value_w = LINE_W - label_w;

    add_line(
        engine,
        pane,
        (x, y),
        (label_w, LINE_H),
        small.clone(),
        CAPTION_COLOR,
        "Position",
    );

    let position = add_line(
        engine,
        pane,
        (INSPECTOR_VALUE_X, y),
        (value_w, LINE_H),
        small.clone(),
        INSPECTOR_INK,
        "",
    );
    y += LINE_H as i32 + 4;

    add_line(
        engine,
        pane,
        (x, y),
        (label_w, LINE_H),
        small.clone(),
        CAPTION_COLOR,
        "Size",
    );

    let size = add_line(
        engine,
        pane,
        (INSPECTOR_VALUE_X, y),
        (value_w, LINE_H),
        small,
        INSPECTOR_INK,
        "",
    );

    InspectorIds {
        name,
        details,
        position,
        size,
        tabs: panel.tabs,
        events: panel.events,
        close: panel.close,
    }
}

/// Returns the inspector's lines for a selection.
///
/// # Arguments
///
/// * `summary` - The selection; `None` when nothing is selected.
///
/// # Returns
///
/// The name, the details, the position, and the size; the details say `Nothing selected`, and
/// the rest are empty, when nothing is selected.
pub fn inspector_lines(summary: Option<&SelectionSummary>) -> [String; 4] {
    match summary {
        Some(summary) => [
            summary.name.clone(),
            summary.details(),
            format!("{}, {}", summary.bounds.x, summary.bounds.y),
            format!("{} × {}", summary.bounds.w, summary.bounds.h),
        ],
        None => [
            String::new(),
            "Nothing selected".to_string(),
            String::new(),
            String::new(),
        ],
    }
}

/// Shows a selection at the top of the inspector.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The inspector's lines.
/// * `summary` - The selection; `None` when nothing is selected.
pub fn show_inspector(
    cache: &mut WidgetCache,
    ids: &InspectorIds,
    summary: Option<&SelectionSummary>,
) {
    show_lines(cache, ids, inspector_lines(summary));
}

/// Writes the inspector's four lines.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The inspector's lines.
/// * `lines` - The name, the details, the position, and the size.
pub fn show_lines(cache: &mut WidgetCache, ids: &InspectorIds, lines: [String; 4]) {
    for (id, line) in [ids.name, ids.details, ids.position, ids.size]
        .into_iter()
        .zip(lines)
    {
        if let Some(text) = cache.get_as_mut::<Text>(id)
            && text.get_text() != line
        {
            text.set_text(line);
        }
    }
}

/// Describes the selection on the surface, allowing for a drag in progress, so the numbers
/// follow the pointer while the outline (or the widget itself) does.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
///
/// # Returns
///
/// The summary; `None` when nothing is selected or no form is shown.
pub fn current(cache: &WidgetCache, state: &ChassisState) -> Option<SelectionSummary> {
    let file = state.resources.as_ref()?;
    let form = state.designer.form()?;
    let mut summary = summarize(cache, file, form, cache.design_selection())?;

    // One widget dragged with an outline: show where the outline is.
    if let (Some(outline), [selected]) = (cache.design_drag_outline(), cache.design_selection())
        && summary.count == 1
    {
        let parent = cache
            .get(*selected)
            .map_or(*selected, |widget| widget.get_parent());
        let base = cache.absolute_origin(parent);

        summary.bounds = Rect::new(outline.x - base.x, outline.y - base.y, outline.w, outline.h);
    }

    Some(summary)
}

/// Makes the status bar and the inspector show the selection on the surface, and enables the
/// **Form** menu's align and distribute commands for as many widgets as they would arrange.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn follow(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let summary = current(ui.widgets(), state);

    crate::inspector::refresh(ui.widgets(), state, summary.clone());

    let selection = summary.as_ref().map(SelectionSummary::status);
    let arrangeable = crate::designer::snap::arrangeable(ui.widgets());
    let recount = state.arrangeable != arrangeable;

    state.arrangeable = arrangeable;

    if state.status.selection != selection {
        app::set_selection(state, ui, selection);
    } else if recount {
        app::refresh(ui, state);
    }
}

/// Writes a change Pushrod made on the surface back to the resource file, marks the project
/// modified, fits the frame to the form, and updates the undo commands.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `id` - The widget that changed.
fn changed(state: &mut ChassisState, ui: &mut Ui<ChassisState>, id: WidgetId) {
    let written = match (state.resources.as_mut(), state.designer.form()) {
        (Some(file), Some(form)) => write_back(ui.widgets(), file, form, id),
        _ => false,
    };

    surface::fit(ui.widgets(), &state.ids.surface, &state.designer);

    if written {
        app::set_modified(state, ui, true);
    }

    resource_commands::sync_history(state, ui);
}

/// Returns whether the arrow keys should nudge the selection: the Designer page is showing, a
/// widget is selected, and no widget outside the surface has the keyboard.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
/// * `target` - The widget the key went to: the focused widget, or the window's root.
///
/// # Returns
///
/// `true` to nudge.
fn nudges_keys(cache: &WidgetCache, state: &ChassisState, target: WidgetId) -> bool {
    let canvas = state.ids.surface.canvas;
    let mut at = Some(target);
    let mut on_surface = target == pushrod::widget::ROOT_WIDGET_ID;

    while let Some(id) = at.filter(|_| !on_surface) {
        on_surface = id == canvas;
        at = cache
            .get(id)
            .map(|widget| widget.get_parent())
            .filter(|&parent| parent != id);
    }

    on_surface && cache.visible_rect(canvas).is_some() && !nudged(cache).is_empty()
}

/// Connects the selection to the window: the status bar and the inspector follow it, every
/// change is written back to the resource file, a click on the form takes the keyboard for the
/// surface, and the arrow keys nudge.
///
/// # Arguments
///
/// * `engine` - The engine.
pub fn connect(engine: &mut Engine<ChassisState>) {
    engine.on_engine_event_filtered(
        &[
            EngineEventKind::DesignSelectionChanged,
            EngineEventKind::DesignChanged,
            EngineEventKind::EventFiltered,
        ],
        |state: &mut ChassisState, ui, event| match event {
            EngineEvent::DesignSelectionChanged { .. } => follow(state, ui),
            EngineEvent::DesignChanged { id, .. } => {
                changed(state, ui, *id);
                follow(state, ui);
            }
            EngineEvent::EventFiltered { filter, kind, .. } if *filter == DESIGN_FILTER => {
                match kind {
                    // The arrow keys belong to the surface after a click on the form.
                    EventKind::PointerPressed => ui.widgets().clear_focus(),
                    EventKind::PointerMoved if ui.widgets().design_drag_outline().is_some() => {
                        follow(state, ui)
                    }
                    _ => {}
                }
            }
            _ => {}
        },
    );

    engine.add_event_filter(
        FilterTarget::Application,
        |state: &mut ChassisState, ui, event| {
            let Event::KeyPressed {
                id, key, modifiers, ..
            } = event
            else {
                return Propagation::Continue;
            };
            let Some(delta) = nudge_delta(*key, *modifiers, state.designer.grid()) else {
                return Propagation::Continue;
            };

            if !nudges_keys(ui.widgets(), state, *id) {
                return Propagation::Continue;
            }

            if let Some(edit) = nudge_edit(ui.widgets(), delta) {
                let widgets = nudged(ui.widgets());

                // A run of nudges of the same widgets is one undo step.
                ui.push_command(NudgeEdit::new(widgets, edit), state);
            }

            Propagation::Stop
        },
    );
}
