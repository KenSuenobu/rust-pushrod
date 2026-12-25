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

//! # The breadcrumb and Escape
//!
//! A strip above the design surface shows where the selected widget sits: the form, its
//! layout, and each container and layout around the widget, as in the mockups.
//!
//! ```text
//!   ContactDialog ▶ Column ▶ Row ▶ Spacer1                          Esc selects the parent
//! ```
//!
//! | Gesture | What it does |
//! |---|---|
//! | Click a segment | Selects that container, layout, or the form |
//! | Escape | Selects the selected widget's parent: its layout or container, then the form's layout, then the form |
//!
//! * **The path** ([`path`]) starts with the form's name.  When the form has a layout, its kind
//!   (`Column`) follows, standing for the form's layout; then come the containers around the
//!   selected widget, a layout named by its kind and any other widget by its name, and the
//!   widget itself.  With nothing or several widgets selected, the path is the form alone.
//! * **The form's layout** is selected through the breadcrumb or Escape: the form is selected
//!   on the surface, the layout's tag is black, and the path ends with the layout.  Escape from
//!   there selects the form itself.
//! * **Built on the extra-widgets breadcrumb bar** (`BreadcrumbBar`), in a [`PathStrip`] that
//!   draws the white strip, its bottom line, and the `Esc selects the parent` hint.
//! * **Escape belongs to the surface.**  Escape selects the parent only while the Designer page
//!   shows and nothing else wants the key: no text field or menu has the keyboard, no drag or
//!   placement is under way, and Tab Order mode is off ([`escape_applies`]).
//!
//! ```mermaid
//! flowchart LR
//!     selection[Selection changes] --> path[path]
//!     path --> bar[Breadcrumb bar segments]
//!     click[Segment clicked] --> select[Select its widget]
//!     esc[Escape] --> parent[parent_of]
//!     parent --> select
//!     select --> selection
//! ```

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::event::{EngineEvent, EngineEventKind, Event, Propagation};
use pushrod::filter::FilterTarget;
use pushrod::font::Font;
use pushrod::form::{FormFile, FormHandle};
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::input::Key;
use pushrod::layout::{ChildInfo, Layout, SizeHint};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};
use pushrod_extra_widgets::breadcrumb_bar::{BreadcrumbBar, BreadcrumbBarCallbacks, HEIGHT};

use crate::app::ChassisState;
use crate::designer::layouts::{self, LAYOUT_PANEL, LayoutKind};
use crate::designer::selection::object_of;
use crate::designer::structure;
use crate::editors::references::widget_name;

/// The height of the strip above the design surface, in pixels, its bottom line included.
pub const STRIP_H: u32 = HEIGHT + 2;

/// The hint at the right of the strip, as in the mockups.
pub const HINT: &str = "Esc selects the parent";

/// The space between the strip's edges and the path or the hint, in pixels.
pub const STRIP_PAD: u32 = 10;

/// The point size of the hint.
pub const HINT_SIZE: u16 = 12;

/// The strip's background.
pub const STRIP_PAPER: Color = Color::WHITE;

/// The hint's color.
pub const HINT_INK: Color = Color::RGB(140, 140, 140);

/// The line under the strip.
pub const STRIP_LINE: Color = Color::RGB(200, 200, 200);

/// One segment of the path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crumb {
    /// What the segment shows, such as `ContactDialog`, `Column`, or `Spacer1`.
    pub label: String,
    /// The widget a click on it selects.
    pub target: WidgetId,
    /// `true` for the segment standing for the form's own layout.
    pub root_layout: bool,
}

/// Returns what the path calls a widget of the form: a layout by its kind, and any other
/// widget by its name.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `form` - The open form.
/// * `id` - The widget.
///
/// # Returns
///
/// Such as `Row` or `Spacer1`; empty when the widget is not one of the form's.
fn label_of(file: &FormFile, form: &FormHandle, id: WidgetId) -> String {
    let Some(number) = object_of(file, form, id) else {
        return String::new();
    };
    let kind = layouts::kind_of(file, number);

    if kind != LayoutKind::None && file.objects[number as usize].type_name == LAYOUT_PANEL {
        kind.name().to_string()
    } else {
        widget_name(file, number)
    }
}

/// Works out the path for a selection.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `file` - The resource file.
/// * `form` - The open form.
/// * `selection` - The selected widgets.
/// * `root_layout` - `true` while the form's own layout is selected.
///
/// # Returns
///
/// The segments, the form first.
pub fn path(
    cache: &WidgetCache,
    file: &FormFile,
    form: &FormHandle,
    selection: &[WidgetId],
    root_layout: bool,
) -> Vec<Crumb> {
    let root = form.root();
    let mut crumbs = vec![Crumb {
        label: form.name().to_string(),
        target: root,
        root_layout: false,
    }];
    let [selected] = selection else {
        return crumbs;
    };
    let mut chain = Vec::new();
    let mut at = *selected;

    while at != root {
        chain.push(at);

        match cache.get(at).map(|widget| widget.get_parent()) {
            Some(parent) if parent != at => at = parent,
            _ => return crumbs,
        }
    }

    let root_kind = object_of(file, form, root)
        .map_or(LayoutKind::None, |number| layouts::kind_of(file, number));

    if root_kind != LayoutKind::None && (!chain.is_empty() || root_layout) {
        crumbs.push(Crumb {
            label: root_kind.name().to_string(),
            target: root,
            root_layout: true,
        });
    }

    crumbs.extend(chain.into_iter().rev().map(|id| Crumb {
        label: label_of(file, form, id),
        target: id,
        root_layout: false,
    }));
    crumbs
}

/// Works out what Escape selects: the parent of the selected widget.  The parent of a widget
/// directly on a form that has a layout is that layout; the parent of the form's layout is the
/// form.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `file` - The resource file.
/// * `form` - The open form.
/// * `selection` - The selected widgets.
/// * `root_layout` - `true` while the form's own layout is selected.
///
/// # Returns
///
/// The widget to select, and whether it stands for the form's layout; `None` when nothing or
/// several widgets are selected, or the form itself is.
pub fn parent_of(
    cache: &WidgetCache,
    file: &FormFile,
    form: &FormHandle,
    selection: &[WidgetId],
    root_layout: bool,
) -> Option<(WidgetId, bool)> {
    let crumbs = path(cache, file, form, selection, root_layout);

    if crumbs.len() < 2 {
        return None;
    }

    crumbs
        .get(crumbs.len() - 2)
        .map(|crumb| (crumb.target, crumb.root_layout))
}

/// The strip above the design surface: white, with a line under it and the Escape hint at its
/// right; the breadcrumb bar sits in it ([`StripLayout`]).
#[derive(Debug)]
pub struct PathStrip {
    /// Position, size, flags, and state.
    core: WidgetCore,
}

impl PathStrip {
    /// Creates the strip.
    ///
    /// # Returns
    ///
    /// The strip, [`STRIP_H`] pixels high.
    pub fn new() -> Self {
        Self {
            core: WidgetCore::new(point(0, 0), size(0, STRIP_H)),
        }
    }
}

impl Default for PathStrip {
    /// Creates the strip.
    ///
    /// # Returns
    ///
    /// The strip.
    fn default() -> Self {
        Self::new()
    }
}

/// Returns the style of the Escape hint.
///
/// # Returns
///
/// The hint's style: small, gray, right-aligned.
fn hint_style() -> TextStyle {
    TextStyle::new(
        Font::default().with_size(HINT_SIZE),
        HINT_INK,
        TextJustify::Right,
    )
}

impl Widget for PathStrip {
    /// Returns the strip's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the strip's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the white strip, the line under it, and the hint at its right.  Flat, as Pushrod
    /// draws everything.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the strip.
    fn paint(&self, p: &mut dyn Painter) {
        let extent = self.get_size();
        let style = hint_style();
        let line = p.line_height(&style).min(extent.h);

        paint::fill(p, STRIP_PAPER);
        p.fill_rect(
            Rect::new(0, extent.h.saturating_sub(1) as i32, extent.w, 1),
            STRIP_LINE,
        );
        paint::text(
            p,
            Rect::new(
                0,
                (extent.h.saturating_sub(line) / 2) as i32,
                extent.w.saturating_sub(STRIP_PAD),
                line,
            ),
            &style,
            HINT_INK,
            HINT,
            Truncate::None,
        );
    }
}

/// The strip's layout: the breadcrumb bar from the left, up to the hint.
#[derive(Debug)]
pub struct StripLayout;

impl Layout for StripLayout {
    /// Measures the strip: as wide as it is given, [`STRIP_H`] high.
    ///
    /// # Arguments
    ///
    /// * `_children` - The breadcrumb bar.
    /// * `available` - The strip's size.
    ///
    /// # Returns
    ///
    /// The hint.
    fn measure(&self, _children: &[ChildInfo], available: Size) -> SizeHint {
        SizeHint::fixed(size(available.w, STRIP_H))
    }

    /// Places the breadcrumb bar at the left of the strip, centered top to bottom, leaving the
    /// right third for the hint.
    ///
    /// # Arguments
    ///
    /// * `children` - The breadcrumb bar.
    /// * `bounds` - The strip's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        let width = (bounds.w * 2 / 3).saturating_sub(STRIP_PAD);
        let y = (bounds.h.saturating_sub(1 + HEIGHT) / 2) as i32;

        children
            .iter()
            .map(|_| Rect::new(STRIP_PAD as i32, y, width, HEIGHT))
            .collect()
    }
}

/// Adds the strip and its breadcrumb bar to the Designer page.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `page` - The Designer page.
///
/// # Returns
///
/// The strip's ID and the bar's.
pub fn build<S: 'static>(engine: &mut Engine<S>, page: WidgetId) -> (WidgetId, WidgetId) {
    let mut strip = PathStrip::new();

    strip.set_layout(Box::new(StripLayout));

    let strip = engine.add_child_widget(page, strip);
    let mut bar = BreadcrumbBar::new(Vec::<String>::new());

    bar.set_color(STRIP_PAPER);

    let bar = engine.add_child_widget(strip, bar);

    (strip, bar)
}

/// Makes the breadcrumb bar show the path of the selection on the surface; empty while no form
/// is open.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
pub fn show_path(cache: &mut WidgetCache, state: &ChassisState) {
    let labels: Vec<String> = match (state.resources.as_ref(), state.designer.form()) {
        (Some(file), Some(form)) => path(
            cache,
            file,
            form,
            cache.design_selection(),
            state.layouts.root_layout,
        )
        .into_iter()
        .map(|crumb| crumb.label)
        .collect(),
        _ => Vec::new(),
    };

    if let Some(bar) = cache.get_as_mut::<BreadcrumbBar>(state.ids.surface.breadcrumb)
        && bar.get_segments() != labels.as_slice()
    {
        bar.set_segments(labels);
    }
}

/// Selects a widget of the form, or the form's layout, and brings the path and the layouts'
/// tags up to date.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `target` - The widget.
/// * `root_layout` - `true` to select the form's layout (with `target` the form).
pub fn select(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    target: WidgetId,
    root_layout: bool,
) {
    state.layouts.root_layout = root_layout;
    ui.widgets().set_design_selection(&[target]);
    show_path(ui.widgets(), state);
    layouts::show_marks(ui.widgets(), state);
}

/// Returns whether Escape should select the parent: the Designer page shows a form with a
/// selection, the surface has the keyboard (no widget does, or one on the surface), and no
/// dialog, drag, placement, or Tab Order mode wants the key.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
///
/// # Returns
///
/// `true` to select the parent.
pub fn escape_applies(cache: &WidgetCache, state: &ChassisState) -> bool {
    let canvas = state.ids.surface.canvas;

    if state.designer.form().is_none()
        || cache.top_modal().is_some()
        || cache.visible_rect(canvas).is_none()
        || cache.design_selection().is_empty()
        || cache.design_drag_outline().is_some()
        || state.placement.armed.is_some()
        || state.placement.dragging.is_some()
        || structure::tab_order_active(cache, &state.ids.surface)
    {
        return false;
    }

    let mut at = cache.focused();

    while let Some(id) = at {
        if id == canvas || id == ROOT_WIDGET_ID {
            return true;
        }

        at = cache
            .get(id)
            .map(|widget| widget.get_parent())
            .filter(|&parent| parent != id);
    }

    cache.focused().is_none()
}

/// Selects the parent of the selection, as Escape does.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
///
/// # Returns
///
/// `true` if the selection changed; `false` when the form itself is selected.
pub fn select_parent(state: &mut ChassisState, ui: &mut Ui<ChassisState>) -> bool {
    let selection = ui.widgets().design_selection().to_vec();
    let parent = match (state.resources.as_ref(), state.designer.form()) {
        (Some(file), Some(form)) => parent_of(
            ui.widgets(),
            file,
            form,
            &selection,
            state.layouts.root_layout,
        ),
        _ => None,
    };
    let Some((target, root_layout)) = parent else {
        return false;
    };

    select(state, ui, target, root_layout);
    true
}

/// Connects the breadcrumb to the window: it follows the selection and every change to the
/// form, a click on a segment selects it, and Escape selects the parent.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `bar` - The breadcrumb bar.
pub fn connect(engine: &mut Engine<ChassisState>, bar: WidgetId) {
    engine.on_engine_event_filtered(
        &[
            EngineEventKind::DesignSelectionChanged,
            EngineEventKind::DesignChanged,
        ],
        |state: &mut ChassisState, ui, event| {
            if let EngineEvent::DesignSelectionChanged { .. } = event {
                let root = state.designer.form().map(|form| form.root());

                // Selecting anything but the form leaves its layout.
                if root.is_none_or(|root| ui.widgets().design_selection() != [root]) {
                    state.layouts.root_layout = false;
                }
            }

            show_path(ui.widgets(), state);
        },
    );

    engine.on_segment_activate(bar, |state: &mut ChassisState, ui, _bar, index| {
        let selection = ui.widgets().design_selection().to_vec();
        let crumb = match (state.resources.as_ref(), state.designer.form()) {
            (Some(file), Some(form)) => path(
                ui.widgets(),
                file,
                form,
                &selection,
                state.layouts.root_layout,
            )
            .into_iter()
            .nth(index),
            _ => None,
        };

        if let Some(crumb) = crumb {
            select(state, ui, crumb.target, crumb.root_layout);
        }

        // The arrow keys and Escape go back to the surface.
        ui.widgets().clear_focus();
    });

    engine.add_event_filter(
        FilterTarget::Application,
        |state: &mut ChassisState, ui, event| match event {
            Event::KeyPressed {
                key: Key::Escape, ..
            } if escape_applies(ui.widgets(), state) => {
                if select_parent(state, ui) {
                    Propagation::Stop
                } else {
                    Propagation::Continue
                }
            }
            _ => Propagation::Continue,
        },
    );
}
