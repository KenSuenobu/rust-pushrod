// Help View Page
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

//! The Help View page: the mockup's guide to a made-up drawing program, Sketchpad, with a page
//! of keyboard shortcuts it links to, and a status line reporting the last page opened or
//! external link clicked.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::help_view::{HelpPageOpened, HelpView};
use pushrod_extra_widgets::rich_text_view::LinkActivated;
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The guide's picture: the tool palette drawn in the mockup.
const PALETTE: &[u8] = include_bytes!("../../assets/help-palette.png");

/// The key the picture is held under in `image_data`, as the guide names it.
pub const PALETTE_KEY: &str = "help-palette.png";

/// The guide, as in the mockup.
pub const GUIDE: &str = "# Getting started

Welcome to Sketchpad. This guide covers the basics; see [Keyboard shortcuts](shortcuts) for every key.

## Drawing a shape

1. Choose a tool from the palette.
2. Drag on the canvas.
3. Press Escape to stop.

![The tool palette](help-palette.png)

## Saving your work

Save often: Sketchpad keeps nothing on its own.

| Command | Keys | What it writes |
|---|---|---|
| Save | Ctrl+S | The open drawing |
| Save All | Ctrl+Shift+S | Every open drawing |

```
sketchpad --open drawing.sketch
```

## Getting help

Press F1 anywhere to open this guide, or visit [the website](https://example.com/help).
";

/// The page of keyboard shortcuts the guide links to.
pub const SHORTCUTS: &str = "# Keyboard shortcuts

## Drawing

| Keys | What it does |
|---|---|
| Escape | Stops drawing |
| Shift+drag | Keeps the shape square |

## Files

Back to [Getting started](index), or straight to [Saving your work](index#saving-your-work).
";

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("help_view.rs")));

/// The Help View page.
#[derive(Debug)]
pub struct HelpViewPage;

impl Page for HelpViewPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Help View"`.
    fn name(&self) -> &'static str {
        "Help View"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.help_view"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.help_view"]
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
        "Help pages from Markdown: contents, links between pages, Back and Forward, tables, images, and find."
    }

    /// Builds the page: a help view of the guide and its shortcuts, and a line reporting the
    /// last page opened or link clicked.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(600, 420));

        pushrod::image_data::insert(PALETTE_KEY, PALETTE);
        label(
            ui,
            root,
            10,
            10,
            580,
            "Click a link or a contents entry; Back and Forward; type in Find, then Return.",
        );

        let view = HelpView::new()
            .page("index", GUIDE)
            .page("shortcuts", SHORTCUTS)
            .open_links(false)
            .at(10, 36)
            .size(580, 342);

        ui.widgets().add_child(root, Box::new(view));

        let mut status = Text::new("No page opened yet.").at(10, 388).size(580, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports each page opened and each external link clicked on the status line.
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
        let line = if let Some(opened) = custom.payload::<HelpPageOpened>() {
            match &opened.anchor {
                Some(anchor) => format!("Opened: {}#{anchor}", opened.page),
                None => format!("Opened: {}", opened.page),
            }
        } else if let Some(activated) = custom.payload::<LinkActivated>() {
            format!("Link clicked: {}", activated.url)
        } else {
            return;
        };
        let status = ui
            .widgets()
            .children_of(root)
            .to_vec()
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(line);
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
