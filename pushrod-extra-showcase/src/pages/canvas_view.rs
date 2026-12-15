// Pushrod Extra Showcase
// Canvas View Page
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

//! The Canvas View page, as in the roadmap mockup: a small graph (Load, Filter, Sort, and Save
//! boxes joined by right-angled connectors) on a dotted grid, with a standard button as a fifth
//! item, check boxes for snapping, the line grid, the scroll bars, and outline dragging, a
//! button that resets the view, and a line at the bottom reporting the last event.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::drawing_mode::DrawingMode;
use pushrod::event::Event;
use pushrod::geometry::{point, rect, size};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::canvas_view::{
    CanvasGrid, CanvasItem, CanvasView, ConnectorStyle, DEFAULT_GRID_SPACING, ItemsMoved,
    ViewChanged,
};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::container::ScrollBars;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("canvas_view.rs")));

/// The items' names, by item ID, for the status line.
pub const ITEMS: [&str; 5] = ["Load", "Filter", "Sort", "Save", "Run"];

/// The page's check boxes, in the order they are added.
const OPTIONS: [&str; 4] = ["Snap to grid", "Line grid", "Scroll bars", "Outline drag"];

/// The Canvas View page.
#[derive(Debug)]
pub struct CanvasViewPage;

impl Page for CanvasViewPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Canvas View"`.
    fn name(&self) -> &'static str {
        "Canvas View"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.canvas_view"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.canvas_view"]
    }

    /// Returns the page's group in the list.
    ///
    /// # Returns
    ///
    /// [`Group::Extra`].
    fn group(&self) -> Group {
        Group::Extra
    }

    /// Returns the line shown under the title.
    ///
    /// # Returns
    ///
    /// The description.
    fn description(&self) -> &'static str {
        "A scrollable, zoomable surface of items, with selection, a rubber band, and moving."
    }

    /// Builds the page: the canvas with its graph, the option check boxes, the Reset view
    /// button, and a line reporting the last event.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 300));

        label(
            ui,
            root,
            10,
            10,
            540,
            "Drag items or empty space. Ctrl+wheel zooms; the middle button pans.",
        );

        // An 800 by 600 surface behind a 400 by 200 viewport, with the mockup's dotted grid.
        let mut canvas = CanvasView::new(size(800, 600))
            .grid(CanvasGrid::Dots {
                spacing: DEFAULT_GRID_SPACING,
            })
            .snap(true)
            .at(10, 34)
            .size(402, 202);

        // Custom-painted items: the boxes of the graph, in content coordinates.
        let load = canvas.add_item(rect(20, 20, 84, 34), CanvasItem::labeled("Load"));
        let filter = canvas.add_item(rect(150, 20, 84, 34), CanvasItem::labeled("Filter"));
        let sort = canvas.add_item(rect(150, 90, 84, 34), CanvasItem::labeled("Sort"));
        let save = canvas.add_item(rect(290, 56, 84, 34), CanvasItem::labeled("Save"));

        // Any widget can be an item: the canvas selects and moves it, but never operates it.
        canvas.add_item(rect(290, 130, 84, 26), Button::new("Run"));

        for (from, to) in [(load, filter), (load, sort), (filter, save), (sort, save)] {
            canvas.add_connector(from, to, ConnectorStyle::RightAngle);
        }

        ui.widgets().add_child(root, Box::new(canvas));

        for (row, name) in OPTIONS.into_iter().enumerate() {
            let option = CheckBox::new(name)
                .at(424, 34 + 26 * row as i32)
                .size(126, 20)
                .checked(row == 0);

            ui.widgets().add_child(root, Box::new(option));
        }

        let reset = Button::new("Reset view").at(424, 146).size(126, 24);

        ui.widgets().add_child(root, Box::new(reset));

        let mut status = Text::new("Nothing selected.").at(10, 246).size(540, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Applies the check boxes and the Reset view button to the canvas, and reports each
    /// selection, move, and view change on the status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let Some(canvas) = children
            .iter()
            .copied()
            .find(|&id| ui.get::<CanvasView>(id).is_some())
        else {
            return;
        };

        let message = match event {
            // Only this page's own check boxes drive the canvas.
            Event::Toggled { id, checked } => {
                let option = children
                    .iter()
                    .copied()
                    .filter(|&child| ui.get::<CheckBox>(child).is_some())
                    .position(|child| child == *id);
                let (Some(option), Some(view)) = (option, ui.get_mut::<CanvasView>(canvas)) else {
                    return;
                };
                let spacing = DEFAULT_GRID_SPACING;

                match option {
                    0 => view.set_snap(*checked),
                    1 => view.set_grid(if *checked {
                        CanvasGrid::Lines { spacing }
                    } else {
                        CanvasGrid::Dots { spacing }
                    }),
                    2 => view.set_scroll_bars(if *checked {
                        ScrollBars::Auto
                    } else {
                        ScrollBars::Never
                    }),
                    _ => view.set_drawing_mode(checked.then_some(DrawingMode::Outline)),
                }

                return;
            }
            // The Reset view button is the root's own button; the Run item is the canvas's.
            Event::Clicked { id, .. } if children.contains(id) => {
                if ui.get::<Button>(*id).is_some()
                    && let Some(view) = ui.get_mut::<CanvasView>(canvas)
                {
                    view.set_zoom(1.0);
                    view.scroll_to(point(0, 0));
                }

                return;
            }
            Event::SelectionChanged { id } if *id == canvas => {
                let names: Vec<&str> = ui
                    .get::<CanvasView>(canvas)
                    .map(|view| view.selection().to_vec())
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|item| ITEMS.get(item).copied())
                    .collect();

                if names.is_empty() {
                    "Nothing selected.".to_string()
                } else {
                    format!("Selected {}.", names.join(", "))
                }
            }
            Event::Custom(custom) => {
                if let Some(moved) = custom.payload::<ItemsMoved>()
                    && moved.id == canvas
                {
                    let count = ui
                        .get::<CanvasView>(canvas)
                        .map_or(0, |view| view.selection().len());

                    format!(
                        "Moved {count} item(s) by {}, {}.",
                        moved.delta.x, moved.delta.y
                    )
                } else if let Some(view) = custom.payload::<ViewChanged>()
                    && view.id == canvas
                {
                    format!(
                        "Zoom {:.2}, offset {}, {}.",
                        view.zoom, view.offset.x, view.offset.y
                    )
                } else {
                    return;
                }
            }
            _ => return,
        };

        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(message);
        }
    }

    /// Returns the page's `build` function, for the Source view.
    ///
    /// # Returns
    ///
    /// The code.
    fn source(&self) -> &'static str {
        SOURCE.as_deref().unwrap_or("")
    }
}
