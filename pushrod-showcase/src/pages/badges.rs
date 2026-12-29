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

//! The Badges page: a count on image buttons (capped at 99+), a dot on a tab, and counts on list
//! rows, all drawn by the same `paint::badge` helper.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::color::Color;
use pushrod::geometry::size;
use pushrod::paint::Badge;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::image_button::{ImageButton, ImagePosition};
use pushrod_widgets::list_view::{ListView, RowStyle, VecModel};
use pushrod_widgets::tab_view::TabView;

/// The picture on the buttons: one of the library's own icons.
const ICON: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../assets/image-button-icon.png"
);

/// Badges: counts, a dot, and text on buttons, tabs, and list rows.
pub struct BadgesPage;

impl Page for BadgesPage {
    fn name(&self) -> &'static str {
        "Badges"
    }

    fn widget_types(&self) -> &'static [&'static str] {
        &[]
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "A count, dot, or short word on the corner of a button or tab, or at the end of a row."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 190));

        label(ui, root, 10, 10, 150, "Image buttons (99+)");
        label(ui, root, 170, 10, 150, "A dot on a tab");
        label(ui, root, 370, 10, 150, "Counts on rows");

        for (x, badge) in [(10, Badge::Count(3)), (80, Badge::Count(240))] {
            let mut button = ImageButton::new(ICON, "")
                .at(x, 44)
                .size(50, 40)
                .position(ImagePosition::Only)
                .badge(badge);

            button.set_color(Color::WHITE);
            ui.widgets().add_child(root, Box::new(button));
        }

        let view = ui.widgets().add_child(
            root,
            Box::new(
                TabView::new()
                    .at(170, 36)
                    .size(190, 100)
                    .with_page("Inbox")
                    .with_page("Drafts")
                    .with_page("Sent"),
            ),
        );

        TabView::set_page_badge(ui.widgets(), view, 1, Some(Badge::Dot))
            .expect("the tab view has three pages");

        let mut rows = ListView::new(VecModel::new(["Inbox", "Updates", "Archive"]))
            .at(370, 36)
            .size(180, 66)
            .row_style(|row| match row {
                0 => RowStyle::default().with_badge(Badge::Count(12)),
                1 => RowStyle::default().with_badge(Badge::Count(3)),
                _ => RowStyle::default().with_badge(Badge::Count(0)),
            });

        rows.select(1);
        ui.widgets().add_child(root, Box::new(rows));

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("badges.rs")
    }
}
