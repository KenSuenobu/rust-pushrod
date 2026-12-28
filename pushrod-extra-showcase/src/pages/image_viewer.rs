// Image Well Page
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

//! The Image Viewer page: the mockup's landscape fitted in a view with a zoom bar, and a line
//! that reports the zoom.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::image_viewer::{ImageViewer, ZoomChanged, ZoomMode};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("image_viewer.rs")));

/// The picture the viewer shows.
const LANDSCAPE: &[u8] = include_bytes!("../../assets/landscape.png");

/// The Image Viewer page.
#[derive(Debug)]
pub struct ImageViewerPage;

impl Page for ImageViewerPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Image Viewer"`.
    fn name(&self) -> &'static str {
        "Image Viewer"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.image_viewer"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.image_viewer"]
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
        "A picture in a scrolling view, with zoom to fit, fill, or a factor, and drag to pan."
    }

    /// Builds the page: a viewer with a zoom bar, and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 380));

        label(
            ui,
            root,
            10,
            10,
            500,
            "Ctrl+wheel zooms, drag pans, double-click toggles fit and 100%.",
        );

        let picture = pushrod::image_data::register(LANDSCAPE);
        let viewer = ImageViewer::new(picture)
            .at(10, 40)
            .size(500, 290)
            .zoom_mode(ZoomMode::Fit)
            .zoom_bar(true);

        ui.widgets().add_child(root, Box::new(viewer));

        let mut status = Text::new("Zoom: not changed yet.")
            .at(10, 340)
            .size(500, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the zoom the viewer changed to.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Some(&ZoomChanged { id, factor }) = event.payload::<ZoomChanged>() else {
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
            status.set_text(format!("Zoom: {}%", (factor * 100.0).round() as i64));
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
