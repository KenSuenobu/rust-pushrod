// Sidebar Page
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

//! The Sidebar page, as in the roadmap mockup: "Appearance", "Notifications", "Storage", and
//! "Updates" under two headings, each with its page in a stack beside the sidebar.  A second
//! sidebar has a filter field over a long list.  A line at the bottom reports the item chosen.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::layout::Stack;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::level_indicator::LevelIndicator;
use pushrod_extra_widgets::sidebar::{SelectionChanged, Sidebar, SidebarItem};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::frame::Frame;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::radio_button::RadioButton;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("sidebar.rs")));

/// The mockup's placeholder icon.
const ICON: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/sidebar/square.png");

/// The titles of the pages, in the sidebar's order.
const PAGES: [&str; 4] = ["Appearance", "Notifications", "Storage", "Updates"];

/// Adds a gray, bordered page of the stack, with its title.
fn settings_page(ui: &mut ShowcaseUi<'_>, stack: WidgetId, title: &str) -> WidgetId {
    let mut panel = Panel::new().size(208, 154);

    panel.set_color(Color::RGB(236, 236, 236));

    let page = ui.widgets().add_child(stack, Box::new(panel));

    ui.widgets()
        .add_child(page, Box::new(Frame::new().size(208, 154)));
    label(ui, page, 12, 10, 180, title);

    page
}

/// The Sidebar page.
#[derive(Debug)]
pub struct SidebarPage;

impl Page for SidebarPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Sidebar"`.
    fn name(&self) -> &'static str {
        "Sidebar"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.sidebar"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.sidebar"]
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
        "A list of sections under headings that switches the page beside it."
    }

    /// Builds the page: the sidebar with its pages, a filtered sidebar, and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(540, 222));

        label(ui, root, 10, 10, 360, "Settings");
        label(ui, root, 390, 10, 150, "With a filter");

        let stack = ui
            .widgets()
            .add_child(root, Box::new(Panel::new().at(166, 34).size(208, 154)));
        let pages = PAGES.map(|title| settings_page(ui, stack, title));

        if let Some(stack) = ui.widgets().get_mut(stack) {
            stack.set_layout(Box::new(Stack::new()));
        }

        for (row, name) in ["Light", "Dark"].into_iter().enumerate() {
            let mut radio = RadioButton::new(name).at(12, 40 + 24 * row as i32);

            radio.set_checked(row == 0);
            ui.widgets().add_child(pages[0], Box::new(radio));
        }

        label(ui, pages[1], 12, 42, 180, "No notifications.");
        label(ui, pages[2], 12, 42, 180, "Used: 62 GB");
        ui.widgets().add_child(
            pages[2],
            Box::new(
                LevelIndicator::new(0.0, 100.0)
                    .value(62.0)
                    .warning(70.0)
                    .critical(90.0)
                    .at(12, 66)
                    .size(160, 24),
            ),
        );
        label(ui, pages[3], 12, 42, 180, "3 updates are ready.");

        let item = |name: &str| SidebarItem::new(name).icon(ICON);
        let sidebar = Sidebar::new([
            SidebarItem::heading("Personal"),
            item(PAGES[0]),
            item(PAGES[1]),
            SidebarItem::heading("System"),
            item(PAGES[2]),
            item(PAGES[3]).count(3),
        ])
        .stack(stack)
        .at(10, 34)
        .size(150, 154);

        ui.widgets().add_child(root, Box::new(sidebar));

        let mut items = vec![SidebarItem::heading("Folders")];

        items.extend(["Inbox", "Drafts", "Sent", "Archive", "Junk", "Trash"].map(item));
        items.push(SidebarItem::heading("Labels"));
        items.extend(["Home", "Travel", "Work"].map(item));

        let filtered = Sidebar::new(items)
            .filter_field(true)
            .at(390, 34)
            .size(150, 154);

        ui.widgets().add_child(root, Box::new(filtered));

        let mut status = Text::new("Nothing chosen yet.").at(10, 200).size(520, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports each item chosen on the status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Event::Custom(custom) = event else {
            return;
        };
        let Some(changed) = custom.payload::<SelectionChanged>() else {
            return;
        };
        // The status line is the page's last text.
        let children = ui.widgets().children_of(root).to_vec();
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(format!("Chose item {}.", changed.index + 1));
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
