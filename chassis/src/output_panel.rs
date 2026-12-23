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

//! # The output panel
//!
//! The collapsible panel below the editor, which shows what Cargo and the running application
//! print (see [Build and run](crate::build)).
//!
//! ```text
//!   editor pane, split top to bottom
//!    ├── the editor        Designer and Code tabs, or a resource editor
//!    └── OUTPUT                                              [Stop]
//!         ┌──────────────────────────────────────────────────────┐
//!         │ src/main.rs:4:9  error[E0425]: cannot find value …   │   the error list, while
//!         ├──────────────────────────────────────────────────────┤   there are errors
//!         │ Building contacts…                                   │
//!         │    Compiling contacts v0.1.0                         │   a LogView
//!         │ ■ error[E0425]: cannot find value `total`            │
//!         └──────────────────────────────────────────────────────┘
//! ```
//!
//! The panel is collapsed until the first **Run**, which opens it; a run that fails opens it
//! again.  **View ▸ Toggle Output** ([`toggle`]) or a double-click on the divider above it
//! collapses and restores it, and dragging the divider resizes it.  **Stop** runs the same
//! command as **Run ▸ Stop**.
//!
//! When a build reports errors, the [error list](crate::build::errors) appears above the lines
//! and the caption counts them (`OUTPUT · 2 errors`); clicking an error opens it in the Code tab.
//!
//! **Find in Project…** shows the [search panel](crate::search) over the output panel, in the
//! same pane: it is an [`OVERLAY`] child, which covers the pane while it shows.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Collapsed
//!     Collapsed --> Open: Run, a failure, Toggle Output, or double-click
//!     Open --> Collapsed: Toggle Output or double-click
//! ```

use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::font::Font;
use pushrod::geometry::{Rect, Size, size};
use pushrod::layout::{ChildInfo, Layout, SizeHint};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::log_view::{LogLevel, LogView};
use pushrod_widgets::button::Button;
use pushrod_widgets::list_view::{DEFAULT_ROW_HEIGHT, ListView, VecModel};
use pushrod_widgets::text::Text;

use crate::build::OutputLine;
use crate::commands::Command;
use crate::workspace::{self, WorkspaceIds};

/// The most lines the panel keeps; older ones are dropped.
pub const LOG_LINES: usize = 10_000;

/// The panel's caption.
pub const CAPTION: &str = "OUTPUT";

/// The height of the row with the caption and **Stop**, in pixels.
pub const HEADER_H: u32 = 32;

/// The width of the **Stop** button, in pixels.
pub const STOP_W: u32 = 64;

/// The height of the **Stop** button, in pixels.
pub const STOP_H: u32 = 24;

/// The space between the **Stop** button and the header's edges, in pixels.
const STOP_INSET: u32 = 4;

/// The most height the error list takes, in pixels: four rows.  It takes at most half of the
/// space under the header, so the lines always show.
pub const ERRORS_H: u32 = 4 * DEFAULT_ROW_HEIGHT;

/// The `stretch` value that marks a child of the output pane as an overlay, such as the
/// [search panel](crate::search): it covers the whole pane while it shows, and the rest of the
/// panel is laid out as if it were not there.
pub const OVERLAY: u32 = u32::MAX;

/// The IDs of the output panel's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputPanelIds {
    /// The caption, which counts the errors.
    pub caption: WidgetId,
    /// The **Stop** button, on the right of the caption.
    pub stop: WidgetId,
    /// The lines.
    pub log: WidgetId,
    /// The [error list](crate::build::errors), above the lines; hidden while it is empty.
    pub errors: WidgetId,
}

/// The panel's layout: the caption and **Stop** in a row, the error list under them while it
/// shows, and the lines filling the rest.
#[derive(Debug)]
pub struct OutputLayout;

impl Layout for OutputLayout {
    /// Measures the panel: whatever size it is given.
    ///
    /// # Arguments
    ///
    /// * `_children` - The visible children.
    /// * `available` - The panel's size.
    ///
    /// # Returns
    ///
    /// A size hint that takes the available size.
    fn measure(&self, _children: &[ChildInfo], available: Size) -> SizeHint {
        SizeHint::new(size(0, 0), available, size(u32::MAX, u32::MAX))
    }

    /// Places the caption, **Stop**, the error list, and the lines, and an overlay over them.
    ///
    /// # Arguments
    ///
    /// * `children` - The caption, the button, the error list if it shows, the lines, and any
    ///   [`OVERLAY`], which covers the whole pane.
    /// * `bounds` - The panel's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        let panel: Vec<ChildInfo> = children
            .iter()
            .copied()
            .filter(|child| child.params.stretch != OVERLAY)
            .collect();
        let mut places = Self::arrange_panel(&panel, bounds).into_iter();

        // An overlay covers the pane; the others keep their places, in the children's order.
        children
            .iter()
            .map(|child| {
                if child.params.stretch == OVERLAY {
                    bounds
                } else {
                    places.next().unwrap_or_default()
                }
            })
            .collect()
    }
}

impl OutputLayout {
    /// Places the caption, **Stop**, the error list if it shows, and the lines.
    ///
    /// # Arguments
    ///
    /// * `children` - The caption, the button, the error list if it shows, then the lines;
    ///   no overlay.
    /// * `bounds` - The panel's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child.
    fn arrange_panel(children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        let (inset_x, inset_y) = workspace::CAPTION_INSET;
        let stop_x = bounds.w.saturating_sub(STOP_W + STOP_INSET);
        let body_h = bounds.h.saturating_sub(HEADER_H);
        // Hidden children are not passed in: four children means the error list shows.
        let shows_errors = children.len() > 3;
        let errors_h = if shows_errors {
            ERRORS_H.min(body_h / 2)
        } else {
            0
        };
        let body_y = bounds.y + HEADER_H as i32;
        let log = Rect::new(
            bounds.x,
            body_y + errors_h as i32,
            bounds.w,
            body_h.saturating_sub(errors_h),
        );
        let mut places = vec![
            Rect::new(
                bounds.x + inset_x,
                bounds.y + inset_y,
                stop_x.saturating_sub(2 * inset_x as u32),
                workspace::CAPTION_H,
            ),
            Rect::new(
                bounds.x + stop_x as i32,
                bounds.y + STOP_INSET as i32,
                STOP_W,
                STOP_H,
            ),
        ];

        if shows_errors {
            places.push(Rect::new(bounds.x, body_y, bounds.w, errors_h));
        }

        places.push(log);
        places.into_iter().take(children.len()).collect()
    }
}

/// Adds the caption, the **Stop** button, the error list (hidden), and the lines to the output
/// pane.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The output pane, [`WorkspaceIds::output`].
///
/// # Returns
///
/// The panel's widget IDs.  Bind [`OutputPanelIds::stop`] to the Stop command's action.
pub fn build<S: 'static>(engine: &mut Engine<S>, pane: WidgetId) -> OutputPanelIds {
    if let Some(pane) = engine.widgets().get_mut(pane) {
        pane.set_layout(Box::new(OutputLayout));
    }

    let mut caption = Text::new(CAPTION)
        .size(workspace::EDITOR_MIN, workspace::CAPTION_H)
        .font(Font::default().with_size(workspace::CAPTION_SIZE))
        .font_color(workspace::CAPTION_COLOR);

    caption.set_color(workspace::PANE_COLOR);

    let caption = engine.add_child_widget(pane, caption);

    let stop = Button::new(Command::Stop.label()).size(STOP_W, STOP_H);
    let stop = engine.add_child_widget(pane, stop);
    let mut errors = ListView::new(VecModel::default()).size(workspace::EDITOR_MIN, ERRORS_H);

    errors.set_hidden(true);

    let errors = engine.add_child_widget(pane, errors);
    let log = engine.add_child_widget(
        pane,
        LogView::new(LOG_LINES).size(workspace::EDITOR_MIN, workspace::OUTPUT_MIN),
    );

    OutputPanelIds {
        caption,
        stop,
        log,
        errors,
    }
}

/// Adds lines at the end.  Only the first line of a diagnostic carries its level's mark, so a
/// long explanation shows one mark.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The panel's widgets.
/// * `lines` - The lines.
pub fn append(cache: &mut WidgetCache, ids: &OutputPanelIds, lines: &[OutputLine]) {
    let Some(log) = cache.get_as_mut::<LogView>(ids.log) else {
        return;
    };

    for line in lines {
        match line.text.split_once('\n') {
            Some((first, rest)) => {
                log.append(first, line.level);
                log.append(rest, LogLevel::Plain);
            }
            None => log.append(&line.text, line.level),
        }
    }
}

/// Removes every line.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The panel's widgets.
pub fn clear(cache: &mut WidgetCache, ids: &OutputPanelIds) {
    if let Some(log) = cache.get_as_mut::<LogView>(ids.log) {
        log.clear();
    }
}

/// Returns whether the panel is open.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The workspace's widgets.
///
/// # Returns
///
/// `true` unless the panel is collapsed.
pub fn visible(cache: &WidgetCache, ids: &WorkspaceIds) -> bool {
    workspace::pane_visible(cache, ids.editor_split, workspace::OUTPUT)
}

/// Opens or collapses the panel.  The editor takes its height while it is collapsed.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The workspace's widgets.
/// * `open` - `true` to open it, `false` to collapse it.
///
/// # Returns
///
/// `true` if it changed.
pub fn show(cache: &mut WidgetCache, ids: &WorkspaceIds, open: bool) -> bool {
    visible(cache, ids) != open && toggle(cache, ids)
}

/// Opens the panel if it is collapsed, or collapses it if it is open, as **View ▸ Toggle
/// Output** does.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The workspace's widgets.
///
/// # Returns
///
/// `true` if it changed.
pub fn toggle(cache: &mut WidgetCache, ids: &WorkspaceIds) -> bool {
    workspace::toggle_pane_after(cache, ids.editor_split, workspace::OUTPUT_DIVIDER)
}
