// Accordion Page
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

//! The Accordion page, as in the roadmap mockup: a tool box with "Shapes", "Text", "Colors", and
//! "Layers" sections, one open at a time, beside a second one that lets several stay open.  The
//! "Layers" sections scroll.  A line at the bottom reports the last section opened.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::accordion::{Accordion, SectionChanged};
use pushrod_extra_widgets::tool_palette::{DEFAULT_CELL_SIZE, ToolItem, ToolMode, ToolPalette};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("accordion.rs")));

/// The folder holding the tool icons.
macro_rules! icon {
    ($name:literal) => {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/tool-palette/",
            $name,
            ".png"
        )
    };
}

/// The six tools of the mockup, in a row.
fn tool_row() -> ToolPalette {
    // Six cells wide, with the grid's closing line.
    let width = 6 * DEFAULT_CELL_SIZE + 1;
    let mut tools = ToolPalette::new()
        .mode(ToolMode::Click)
        .at(7, 7)
        .size(width, DEFAULT_CELL_SIZE + 1);

    for item in [
        ToolItem::new("Arrow", icon!("arrow")),
        ToolItem::new("Pencil", icon!("pencil")),
        ToolItem::new("Line", icon!("line")),
        ToolItem::new("Rectangle", icon!("rectangle")),
        ToolItem::new("Ellipse", icon!("ellipse")),
        ToolItem::new("Filled Rectangle", icon!("filled-rectangle")),
    ] {
        tools.add_item(item);
    }

    tools
}

/// The Accordion page.
#[derive(Debug)]
pub struct AccordionPage;

impl Page for AccordionPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Accordion"`.
    fn name(&self) -> &'static str {
        "Accordion"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.accordion"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.accordion"]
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
        "A stack of titled sections where opening one closes the others."
    }

    /// Builds the page: the two accordions and a line reporting the last section opened.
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
        let titles = ["Shapes", "Text", "Colors", "Layers"];

        label(ui, root, 10, 10, 220, "One section at a time");
        label(ui, root, 240, 10, 220, "Several at once");

        for (x, multiple) in [(10, false), (240, true)] {
            let accordion = Accordion::new(titles)
                .multiple(multiple)
                .at(x, 34)
                .size(220, 176);
            let id = ui.widgets().add_child(root, Box::new(accordion));
            let Some(contents) = ui
                .get::<Accordion>(id)
                .map(|accordion| [0, 1, 2, 3].map(|section| accordion.content(section)))
            else {
                continue;
            };
            let [Some(shapes), Some(text), Some(colors), Some(layers)] = contents else {
                continue;
            };

            ui.widgets().add_child(shapes, Box::new(tool_row()));
            ui.widgets().add_child(colors, Box::new(tool_row()));

            for (row, name) in ["Bold", "Italic"].into_iter().enumerate() {
                let y = 8 + 24 * row as i32;

                ui.widgets()
                    .add_child(text, Box::new(CheckBox::new(name).at(8, y)));
            }

            let names = ["Background", "Grid", "Shapes", "Labels", "Guides", "Notes"];

            for (row, name) in names.into_iter().enumerate() {
                let y = 8 + 24 * row as i32;

                ui.widgets()
                    .add_child(layers, Box::new(CheckBox::new(name).at(8, y)));
            }
        }

        let mut status = Text::new("No section opened yet.")
            .at(10, 220)
            .size(440, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports each section opened on the status line.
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
        let Some(changed) = custom.payload::<SectionChanged>() else {
            return;
        };
        // The status line is the page's last text.
        let children = ui.widgets().children_of(root).to_vec();
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(format!("Opened section {}.", changed.index + 1));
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
