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

//! The Image Well page: an empty well, one holding a picture with a square crop, and a line
//! that reports what changed.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::image_well::{ImageChanged, ImageWell};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("image_well.rs")));

/// The picture the second well starts with.
const LANDSCAPE: &[u8] = include_bytes!("../../assets/landscape.png");

/// The Image Well page.
#[derive(Debug)]
pub struct ImageWellPage;

impl Page for ImageWellPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Image Well"`.
    fn name(&self) -> &'static str {
        "Image Well"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.image_well"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.image_well"]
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
        "A framed slot that takes a picture by drop, paste, or the file chooser."
    }

    /// Builds the page: two wells and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 240));

        label(
            ui,
            root,
            10,
            10,
            500,
            "Double-click, paste, or drop a file. Delete clears.",
        );

        let picture = pushrod::image_data::register(LANDSCAPE);

        for well in [
            ImageWell::new().at(20, 44),
            ImageWell::new()
                .image(picture)
                .square_crop(true)
                .at(170, 44),
        ] {
            ui.widgets().add_child(root, Box::new(well));
        }

        let mut status = Text::new("No picture changed yet.")
            .at(10, 190)
            .size(500, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the well just changed.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Some(&ImageChanged { id }) = event.payload::<ImageChanged>() else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(&id) {
            return;
        }

        let message = match ui.get::<ImageWell>(id).and_then(ImageWell::get_image) {
            Some(_) => "A picture was set.",
            None => "The picture was cleared.",
        };
        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(message.to_string());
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
