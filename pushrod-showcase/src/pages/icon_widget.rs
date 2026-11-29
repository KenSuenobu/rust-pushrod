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

//! The Icon page: an idle icon, a selected one, a disabled one, a caption too long to fit, an
//! icon with a selected-state picture, and one whose picture is held in memory.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::icon_widget::IconWidget;

/// The picture every icon shows.
const DISK: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/icon-disk.png");

/// The picture of the icon that changes when selected.
const BELL: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../assets/image-button-icon.png"
);

/// The picture it shows while selected.
const BELL_SELECTED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../assets/image-button-icon-pressed.png"
);

/// The disk picture's bytes, for the icon whose picture is held in memory (as an image resource
/// is) rather than read from a file.
const DISK_BYTES: &[u8] = include_bytes!("../../../assets/icon-disk.png");

/// Icon: a picture with a caption that can be selected and activated.
pub struct IconWidgetPage;

impl Page for IconWidgetPage {
    fn name(&self) -> &'static str {
        "Icon"
    }

    fn widget_types(&self) -> &'static [&'static str] {
        &["pushrod.icon"]
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "A picture with a caption: a click selects it (the caption inverts), a double-click or Return activates it."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 370));

        label(
            ui,
            root,
            10,
            10,
            500,
            "Idle, selected, disabled, and a long caption",
        );

        let icons = [
            ("Disk A", false, true),
            ("Disk B", true, true),
            ("Disk C", false, false),
            ("Backup of the project files", false, true),
        ];

        for (index, (caption, selected, enabled)) in icons.into_iter().enumerate() {
            let mut icon = IconWidget::new(DISK, caption)
                .at(10 + index as i32 * 120, 34)
                .size(110, 80)
                .selected(selected);

            icon.set_enabled(enabled);
            ui.widgets().add_child(root, Box::new(icon));
        }

        label(
            ui,
            root,
            10,
            130,
            500,
            "Click to select, double-click or press Return to activate",
        );
        ui.widgets().add_child(
            root,
            Box::new(IconWidget::new(DISK, "Try me").at(10, 154).size(110, 80)),
        );

        label(
            ui,
            root,
            10,
            250,
            500,
            "A selected-state picture (click it), and a picture held in memory",
        );
        ui.widgets().add_child(
            root,
            Box::new(
                IconWidget::new(BELL, "Alerts")
                    .selected_image(BELL_SELECTED)
                    .at(10, 274)
                    .size(110, 80),
            ),
        );
        ui.widgets().add_child(
            root,
            Box::new(
                IconWidget::new(pushrod::image_data::register(DISK_BYTES), "In memory")
                    .at(130, 274)
                    .size(110, 80),
            ),
        );

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("icon_widget.rs")
    }
}
