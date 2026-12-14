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

//! The Tab View page: three tabs, one with a form, and a tab that is disabled.

use super::{label, page_root, remember};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::composite::TypedParts;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::tab_view::TabView;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// Tab View: a strip of tabs over pages, only one of which shows.
pub struct TabViewPage;

impl Page for TabViewPage {
    fn name(&self) -> &'static str {
        "Tab View"
    }

    fn widget_types(&self) -> &'static [&'static str] {
        &["pushrod.tab_view"]
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "Pages behind a strip of tabs: click a tab, or press Left and Right on a focused tab."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 290));

        label(
            ui,
            root,
            10,
            10,
            480,
            "Click a tab; the Reports tab is disabled",
        );

        let view = ui.widgets().add_child(
            root,
            Box::new(
                TabView::new()
                    .at(10, 36)
                    .size(380, 200)
                    .with_page("Profile")
                    .with_page("Reports")
                    .with_page("About"),
            ),
        );
        remember(ui, view, "tab_view.profile");

        let parts = ui
            .widgets()
            .get_as::<TabView>(view)
            .map(|v| v.typed_parts())
            .expect("the tab view was just added");
        let cache = ui.widgets();

        // The first page holds a small form.
        for (row, (name, value)) in [("Name", "Jane Doe"), ("City", "Anytown")]
            .into_iter()
            .enumerate()
        {
            let y = 14 + row as i32 * 36;

            cache.add_child(
                parts.pages[0],
                Box::new(Text::new(format!("{name}:")).at(12, y + 4).size(70, 18)),
            );
            cache.add_child(
                parts.pages[0],
                Box::new(TextField::new().at(86, y).size(220, 26).with_text(value)),
            );
        }

        cache.add_child(
            parts.pages[0],
            Box::new(CheckBox::new("Send me updates").at(86, 90).size(200, 20)),
        );
        cache.add_child(
            parts.pages[1],
            Box::new(Text::new("Nothing to report yet").at(12, 14).size(300, 18)),
        );
        cache.add_child(
            parts.pages[2],
            Box::new(
                Text::new("Sample application, version 1.0")
                    .at(12, 14)
                    .size(300, 18),
            ),
        );

        if let Some(tab) = cache.get_mut(parts.tabs[1]) {
            tab.set_enabled(false);
        }

        label(
            ui,
            root,
            10,
            246,
            480,
            "Tabs are not closable; remove pages in code",
        );

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("tab_view.rs")
    }
}
