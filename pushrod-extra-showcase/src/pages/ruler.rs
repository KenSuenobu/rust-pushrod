// Ruler Page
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

//! The Ruler page: a horizontal and a vertical ruler in inches following a zoomable canvas, as in
//! the roadmap mockup, one in millimeters on its own, and a line that reports the marker moves.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::{rect, size};
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::canvas_view::{CanvasItem, CanvasView};
use pushrod_extra_widgets::ruler::{MarkerMoved, Ruler, RulerOrientation, RulerUnit};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("ruler.rs")));

/// The Ruler page.
#[derive(Debug)]
pub struct RulerPage;

impl Page for RulerPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Ruler"`.
    fn name(&self) -> &'static str {
        "Ruler"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.ruler"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.ruler"]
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
        "A scale with a pointer line and draggable markers."
    }

    /// Builds the page: a canvas with a ruler on two sides, a ruler on its own, and a status
    /// line.  The window calls `install_rulers` once, so the rulers follow the canvas.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 370));

        label(
            ui,
            root,
            10,
            10,
            540,
            "Drag a triangle. Ctrl+wheel zooms the canvas and the wheel scrolls it.",
        );

        let mut canvas = CanvasView::new(size(1200, 900)).at(40, 56).size(440, 200);

        canvas.add_item(rect(58, 30, 270, 40), CanvasItem::labeled("Margins"));

        let canvas = ui.widgets().add_child(root, Box::new(canvas));
        let across = Ruler::new(RulerOrientation::Horizontal)
            .unit(RulerUnit::Inches)
            .markers([0.6, 3.4])
            .view(canvas)
            .at(40, 34)
            .size(440, 22);
        let down = Ruler::new(RulerOrientation::Vertical)
            .unit(RulerUnit::Inches)
            .view(canvas)
            .at(12, 56)
            .size(28, 200);
        let alone = Ruler::new(RulerOrientation::Horizontal)
            .unit(RulerUnit::Millimeters)
            .markers([25.0])
            .at(40, 290)
            .size(440, 22);

        for ruler in [across, down, alone] {
            ui.widgets().add_child(root, Box::new(ruler));
        }

        let mut status = Text::new("No marker moved yet.").at(10, 342).size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the marker just moved.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Some(&MarkerMoved {
            id,
            index,
            position,
        }) = event.payload::<MarkerMoved>()
        else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(&id) {
            return;
        }

        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(format!("Marker {index} moved to {position:.2}."));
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
