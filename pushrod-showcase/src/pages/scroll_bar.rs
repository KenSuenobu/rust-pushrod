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

//! The Scroll Bar page: vertical and horizontal bars with different page and step sizes, and a
//! disabled bar.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::scroll_bar::ScrollBar;

/// Scroll Bar: arrows, a track, and a thumb whose length shows how much is visible.
pub struct ScrollBarPage;

impl Page for ScrollBarPage {
    fn name(&self) -> &'static str {
        "Scroll Bar"
    }

    fn widget_types(&self) -> &'static [&'static str] {
        &["pushrod.scroll_bar"]
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "Drag the thumb, press an arrow for one step, or press the track for one page."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 250));

        label(
            ui,
            root,
            10,
            10,
            480,
            "Horizontal: page size 25%, 50%, and a disabled bar",
        );
        ui.widgets().add_child(
            root,
            Box::new(
                ScrollBar::horizontal()
                    .at(10, 36)
                    .size(300, 16)
                    .page_size(0.25)
                    .step(0.05),
            ),
        );
        ui.widgets().add_child(
            root,
            Box::new(
                ScrollBar::horizontal()
                    .at(10, 64)
                    .size(300, 16)
                    .page_size(0.5)
                    .step(0.1)
                    .value(0.5),
            ),
        );

        let mut disabled = ScrollBar::horizontal().at(10, 92).size(300, 16).value(0.3);

        disabled.set_enabled(false);
        ui.widgets().add_child(root, Box::new(disabled));

        label(
            ui,
            root,
            10,
            124,
            480,
            "Vertical: 10% and 40% of the content visible",
        );
        ui.widgets().add_child(
            root,
            Box::new(
                ScrollBar::vertical()
                    .at(10, 148)
                    .size(16, 90)
                    .page_size(0.1)
                    .step(0.02),
            ),
        );
        ui.widgets().add_child(
            root,
            Box::new(
                ScrollBar::vertical()
                    .at(40, 148)
                    .size(16, 90)
                    .page_size(0.4)
                    .value(0.4),
            ),
        );
        label(
            ui,
            root,
            70,
            148,
            420,
            "The thumb's length is the page size",
        );
        label(
            ui,
            root,
            70,
            170,
            420,
            "An arrow moves the value by the step",
        );
        label(ui, root, 70, 192, 420, "The track moves it by one page");

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("scroll_bar.rs")
    }
}
