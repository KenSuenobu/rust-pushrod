// Breadcrumb Bar Page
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

//! The Breadcrumb Bar page: the path to a selected widget in a form, as in the roadmap mockup,
//! once in a wide bar and once in a narrow one whose leading segments collapse into a "…" menu.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::breadcrumb_bar::{BreadcrumbBar, SegmentActivated, SiblingChosen};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The path both bars start with.
const PATH: [&str; 4] = ["ContactDialog", "Column", "Row", "Spacer1"];

/// The items each level's separator lists, by level.
const LEVELS: [&[&str]; 4] = [
    &[],
    &["Column", "Grid"],
    &["Row", "Buttons", "Footer"],
    &["Spacer1", "Label1", "TextField1"],
];

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("breadcrumb_bar.rs")));

/// The Breadcrumb Bar page.
#[derive(Debug)]
pub struct BreadcrumbBarPage;

impl Page for BreadcrumbBarPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Breadcrumb Bar"`.
    fn name(&self) -> &'static str {
        "Breadcrumb Bar"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.breadcrumb_bar"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.breadcrumb_bar"]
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
        "A path of clickable segments, with a menu of siblings on each separator."
    }

    /// Builds the page: a wide bar, a narrow bar showing the same path, a "Reset" button, and a
    /// line reporting the last breadcrumb event.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(460, 240));

        label(
            ui,
            root,
            10,
            10,
            440,
            "Click a segment or a separator, or Tab to a bar and use the arrow keys.",
        );

        for (y, width) in [(44, 420), (112, 190)] {
            let mut bar = BreadcrumbBar::new(PATH).at(10, y).size(width, 24);

            for (level, items) in LEVELS.iter().enumerate() {
                bar.set_siblings(level, items.iter().copied());
            }

            ui.widgets().add_child(root, Box::new(bar));
        }

        label(ui, root, 10, 90, 440, "Narrow: leading segments collapse.");

        let reset = Button::new("Reset").at(10, 180).size(80, 26);

        ui.widgets().add_child(root, Box::new(reset));

        let mut status = Text::new("No breadcrumb event yet.")
            .at(10, 216)
            .size(440, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Follows the bars' events, as an application would: activating a segment cuts the path
    /// there, choosing a sibling replaces that level, and "Reset" restores both paths.  Each
    /// bar event is reported on the status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();

        // The "Reset" button is the page's only direct button.
        if let Event::Clicked { id, .. } = *event
            && children.contains(&id)
            && ui.get::<Button>(id).is_some()
        {
            for &child in &children {
                show_path(ui, child, PATH.map(String::from).to_vec());
            }

            return;
        }

        let Event::Custom(custom) = event else {
            return;
        };
        let message = if let Some(activated) = custom.payload::<SegmentActivated>() {
            let Some(mut path) = path_of(ui, activated.id) else {
                return;
            };

            path.truncate(activated.index + 1);
            let name = path.last().cloned().unwrap_or_default();

            show_path(ui, activated.id, path);
            format!("Went to {name}.")
        } else if let Some(chosen) = custom.payload::<SiblingChosen>() {
            let name = LEVELS
                .get(chosen.level)
                .and_then(|items| items.get(chosen.item));
            let (Some(mut path), Some(&name)) = (path_of(ui, chosen.id), name) else {
                return;
            };

            path.truncate(chosen.level);
            path.push(name.to_string());
            show_path(ui, chosen.id, path);
            format!("Chose {name}.")
        } else {
            return;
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

/// Returns the path a bar shows.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `bar` - The bar.
///
/// # Returns
///
/// The segments, or `None` if `bar` is not a breadcrumb bar.
fn path_of(ui: &mut ShowcaseUi<'_>, bar: WidgetId) -> Option<Vec<String>> {
    ui.get::<BreadcrumbBar>(bar)
        .map(|bar| bar.get_segments().to_vec())
}

/// Shows a path in a bar, with each level's siblings.  Does nothing for another widget.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `bar` - The bar.
/// * `path` - The segments.
fn show_path(ui: &mut ShowcaseUi<'_>, bar: WidgetId, path: Vec<String>) {
    let Some(bar) = ui.get_mut::<BreadcrumbBar>(bar) else {
        return;
    };

    bar.set_segments(path);

    for (level, items) in LEVELS.iter().enumerate() {
        bar.set_siblings(level, items.iter().copied());
    }
}
