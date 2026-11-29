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

//! # The workspace
//!
//! The area between the toolbar and the status bar: three panes side by side in a Pushrod
//! [`SplitView`].
//!
//! ```text
//!   SplitView (horizontal)
//!    ├── pane 0  the project drawer: a SplitView (vertical)
//!    │            ├── pane 0  PROJECT  the resource file's forms, menus, strings, images, icons
//!    │            └── pane 1  PALETTE  the widgets to place on the form
//!    ├── pane 1  the editor: the open form
//!    └── pane 2  INSPECTOR  the selected widget's details
//! ```
//!
//! * **Dragging** a divider resizes the panes next to it; no pane gets narrower than its
//!   minimum ([`DRAWER_MIN`], [`EDITOR_MIN`], [`INSPECTOR_MIN`], [`PROJECT_MIN`], [`PALETTE_MIN`]).
//! * **Double-clicking** a divider collapses the drawer, the inspector, Project, or Palette;
//!   double-clicking it again restores the pane.  The editor never collapses.
//! * **F4** ([`INSPECTOR_KEY`]) shows or hides the inspector, as **View ▸ Toggle Inspector** does
//!   ([`toggle_inspector`]).
//! * **Resizing** the window gives the extra width to the editor and the extra height to the
//!   Palette; the drawer, the inspector, and Project keep their size.
//!
//! The [project drawer](crate::project_drawer) fills Project, and the [editor
//! tabs](crate::editor_tabs) fill the editor; Palette and the inspector hold only their captions
//! for now, until their issues fill them.
//!
//! ```mermaid
//! flowchart LR
//!     f4[F4 or View menu] --> action[Toggle Inspector action]
//!     action --> toggle[toggle_inspector]
//!     toggle --> collapse[Collapse or restore the inspector pane]
//!     collapse --> editor[The editor takes or gives back the width]
//! ```

use pushrod::appearance::StateStyle;
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::font::Font;
use pushrod::geometry::size;
use pushrod::input::{Key, Modifiers};
use pushrod::layout::{Align, Alignment, Column, LayoutParams, SizeHint};
use pushrod::widget::{VisualState, Widget, WidgetId};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::split_view::sizing::Pane;
use pushrod_widgets::split_view::{DIVIDER_THICKNESS, SplitDirection, SplitView};
use pushrod_widgets::text::Text;

/// The project drawer's width when the window opens, in pixels.
pub const DRAWER_W: u32 = 250;

/// The narrowest the project drawer can be dragged, in pixels.
pub const DRAWER_MIN: u32 = 180;

/// The narrowest the editor can be, in pixels.  The editor takes any width the other panes
/// leave, so it opens wider than this.
pub const EDITOR_MIN: u32 = 320;

/// The inspector's width when the window opens, in pixels.
pub const INSPECTOR_W: u32 = 280;

/// The narrowest the inspector can be dragged, in pixels.
pub const INSPECTOR_MIN: u32 = 200;

/// The Project section's height when the window opens, in pixels.
pub const PROJECT_H: u32 = 210;

/// The shortest the Project section can be dragged, in pixels.
pub const PROJECT_MIN: u32 = 80;

/// The shortest the Palette section can be, in pixels.  The Palette takes any height Project
/// leaves, so it opens taller than this.
pub const PALETTE_MIN: u32 = 120;

/// The index of the project drawer among the workspace's panes.
pub const DRAWER: usize = 0;

/// The index of the editor among the workspace's panes.
pub const EDITOR: usize = 1;

/// The index of the inspector among the workspace's panes.
pub const INSPECTOR: usize = 2;

/// The index of the divider between the editor and the inspector.
pub const INSPECTOR_DIVIDER: usize = 1;

/// The key that shows or hides the inspector.
pub const INSPECTOR_KEY: Key = Key::F(4);

/// The modifiers held with [`INSPECTOR_KEY`]: none.
pub const INSPECTOR_MODIFIERS: Modifiers = Modifiers::empty();

/// The background of the project drawer's sections and the inspector.
pub const PANE_COLOR: Color = Color::WHITE;

/// The background of the editor, behind the form.
pub const EDITOR_COLOR: Color = Color::RGB(228, 228, 228);

/// The color of a pane's caption, such as `PROJECT`.
pub const CAPTION_COLOR: Color = Color::RGB(110, 110, 110);

/// The point size of a pane's caption.
pub const CAPTION_SIZE: u16 = 12;

/// Where a caption sits in its pane, from the pane's upper left-hand corner, in pixels.
pub(crate) const CAPTION_INSET: (i32, i32) = (12, 8);

/// A caption's height, in pixels.
pub(crate) const CAPTION_H: u32 = 20;

/// The space a split view's one-pixel border takes, both sides together.
const BORDER: u32 = 2;

/// The IDs of the workspace's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkspaceIds {
    /// The horizontal split view holding the drawer, the editor, and the inspector.
    pub split: WidgetId,
    /// The vertical split view inside the drawer, holding Project and Palette.
    pub drawer: WidgetId,
    /// The Project section's pane.
    pub project: WidgetId,
    /// The Palette section's pane.
    pub palette: WidgetId,
    /// The editor's pane.
    pub editor: WidgetId,
    /// The inspector's pane.
    pub inspector: WidgetId,
}

/// Returns the width the workspace needs with every pane at its opening or minimum width: the
/// drawer, the narrowest editor, the inspector, both dividers, and the border.
///
/// # Returns
///
/// The width in pixels.  The workspace is created at this width so that a wider window only
/// widens the editor.
pub fn base_width() -> u32 {
    DRAWER_W + EDITOR_MIN + INSPECTOR_W + 2 * DIVIDER_THICKNESS + BORDER
}

/// Returns the height the drawer needs with Project at its opening height and the shortest
/// Palette, plus the divider and the border.
///
/// # Returns
///
/// The height in pixels.  The drawer is created at this height so that a taller window only
/// lengthens the Palette.
pub fn base_height() -> u32 {
    PROJECT_H + PALETTE_MIN + DIVIDER_THICKNESS + BORDER
}

/// Lets a widget fill its parent's column: fill alignment, a stretch factor of one, and a size
/// hint that lets it shrink and grow freely.
///
/// # Arguments
///
/// * `widget` - The widget.
pub(crate) fn fill(widget: &mut dyn Widget) {
    let extent = widget.get_size();

    widget.set_size_hint(SizeHint::new(size(0, 0), extent, size(u32::MAX, u32::MAX)));
    widget.set_layout_params(LayoutParams {
        stretch: 1,
        alignment: Alignment::new(Align::Fill, Align::Fill),
        ..LayoutParams::default()
    });
}

/// Sets a pane's background color.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `pane` - The pane.
/// * `color` - Its background.
fn paint_pane(cache: &mut WidgetCache, pane: WidgetId, color: Color) {
    if let Some(panel) = cache.get_as_mut::<Panel>(pane) {
        panel.set_color(color);
    }
}

/// Adds a caption, such as `PROJECT`, to the upper left-hand corner of a pane.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The pane.
/// * `caption` - The caption's text.
/// * `background` - The pane's background, which the caption is drawn on.
fn add_caption<S: 'static>(
    engine: &mut Engine<S>,
    pane: WidgetId,
    caption: &str,
    background: Color,
) {
    let mut text = Text::new(caption)
        .at(CAPTION_INSET.0, CAPTION_INSET.1)
        .size(DRAWER_MIN - 2 * CAPTION_INSET.0 as u32, CAPTION_H)
        .font(Font::default().with_size(CAPTION_SIZE))
        .font_color(CAPTION_COLOR);

    text.set_color(background);
    engine.add_child_widget(pane, text);
}

/// Builds the workspace: the horizontal split view with the project drawer (itself split into
/// Project and Palette), the editor, and the inspector, ready to be laid out in the window's
/// column, where it fills the space between the toolbar and the status bar.
///
/// # Arguments
///
/// * `engine` - The engine that owns the widget tree.
///
/// # Returns
///
/// The workspace's widget IDs.  [`WorkspaceIds::split`] is the widget to place in the window.
pub fn build<S: 'static>(engine: &mut Engine<S>) -> WorkspaceIds {
    // Tall enough that the drawer's pane, inside the border, fits the drawer's base height:
    // the drawer only ever grows from there, so the extra height goes to the Palette.
    let mut split = SplitView::new(SplitDirection::Horizontal)
        .size(base_width(), base_height() + BORDER)
        .pane(Pane::new(DRAWER_W).min(DRAWER_MIN).collapsible())
        .pane(Pane::new(EDITOR_MIN).min(EDITOR_MIN).stretch(1))
        .pane(Pane::new(INSPECTOR_W).min(INSPECTOR_MIN).collapsible());

    fill(&mut split);

    let split = engine.add_widget(split);
    let panes = panes_of(engine.widgets(), split);
    let (drawer_pane, editor, inspector) = (panes[DRAWER], panes[EDITOR], panes[INSPECTOR]);

    // The drawer's pane lays the Project / Palette split out to fill it.
    if let Some(pane) = engine.widgets().get_mut(drawer_pane) {
        pane.set_layout(Box::new(Column::new()));
    }

    let mut drawer = SplitView::new(SplitDirection::Vertical)
        .size(DRAWER_W, base_height())
        .pane(Pane::new(PROJECT_H).min(PROJECT_MIN).collapsible())
        .pane(
            Pane::new(PALETTE_MIN)
                .min(PALETTE_MIN)
                .stretch(1)
                .collapsible(),
        );

    // The workspace's border already frames the drawer; a second one inside it would double
    // the line, so the drawer's own border is drawn in the panes' color.
    drawer.set_style(
        VisualState::empty(),
        StateStyle {
            border_color: Some(PANE_COLOR),
            ..StateStyle::default()
        },
    );
    fill(&mut drawer);

    let drawer = engine.add_child_widget(drawer_pane, drawer);
    let sections = panes_of(engine.widgets(), drawer);
    let (project, palette) = (sections[0], sections[1]);

    paint_pane(engine.widgets(), project, PANE_COLOR);
    paint_pane(engine.widgets(), palette, PANE_COLOR);
    paint_pane(engine.widgets(), editor, EDITOR_COLOR);
    paint_pane(engine.widgets(), inspector, PANE_COLOR);

    add_caption(engine, project, "PROJECT", PANE_COLOR);
    add_caption(engine, palette, "PALETTE", PANE_COLOR);
    add_caption(engine, inspector, "INSPECTOR", PANE_COLOR);

    WorkspaceIds {
        split,
        drawer,
        project,
        palette,
        editor,
        inspector,
    }
}

/// Returns a split view's panes.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `split` - The split view.
///
/// # Returns
///
/// Its panes, first to last; empty if `split` is not a split view.
fn panes_of(cache: &WidgetCache, split: WidgetId) -> Vec<WidgetId> {
    cache
        .get_as::<SplitView>(split)
        .map(SplitView::panes)
        .unwrap_or_default()
}

/// Returns whether the inspector is showing.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The workspace's widgets.
///
/// # Returns
///
/// `true` unless the inspector is collapsed.
pub fn inspector_visible(cache: &WidgetCache, ids: &WorkspaceIds) -> bool {
    cache
        .get_as::<SplitView>(ids.split)
        .is_some_and(|split| !split.is_collapsed(INSPECTOR))
}

/// Shows the inspector if it is hidden, or hides it if it is showing, as **F4** does.  The
/// editor takes the inspector's width while it is hidden and gives it back when it returns.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The workspace's widgets.
///
/// # Returns
///
/// `true` if the inspector was hidden or shown; `false` if the workspace is missing.
pub fn toggle_inspector(cache: &mut WidgetCache, ids: &WorkspaceIds) -> bool {
    let Some(split) = cache.get_as_mut::<SplitView>(ids.split) else {
        return false;
    };

    if !split.is_collapsed(INSPECTOR) {
        // A divider collapses the smaller of its two panes (the first, the editor, when they
        // are equal), so make sure the inspector is the smaller one first.
        let sizes = split.sizes();
        let (editor, inspector) = (sizes[EDITOR], sizes[INSPECTOR]);

        if inspector >= editor {
            let at = split.positions()[INSPECTOR_DIVIDER];

            split.set_position(
                INSPECTOR_DIVIDER,
                at + ((inspector - editor) / 2 + 1) as i32,
            );
        }
    }

    split.toggle_collapse(INSPECTOR_DIVIDER)
}
