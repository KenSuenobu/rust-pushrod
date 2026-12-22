// Rich Text View Page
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

//! The Rich Text View page: the roadmap mockup's release notes, with more below to scroll to,
//! a check box that lets clicked links open in the browser, and a status line reporting the
//! last link clicked.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::rich_text_view::{LinkActivated, RichTextView};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::text::Text;

/// The document the view shows: the mockup's release notes, then more to scroll to.
pub const RELEASE_NOTES: &str = "# Release notes

Version 1.2 adds **wrapped labels** and fixes:

- Text no longer overflows buttons
- Faster list scrolling

```
[dependencies]
pushrod = \"1.2\"
```

See the [upgrade guide](https://example.com/upgrade) for details.

---

## Upgrading

1. Update the version in `Cargo.toml`.
2. Run `cargo update`, then *rebuild* the project.
3. Read the [change log](https://example.com/changelog) for anything else that moved.

Questions? Write to the [mailing list](https://example.com/list).";

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("rich_text_view.rs")));

/// The Rich Text View page.
#[derive(Debug)]
pub struct RichTextViewPage;

impl Page for RichTextViewPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Rich Text View"`.
    fn name(&self) -> &'static str {
        "Rich Text View"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.rich_text_view"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.rich_text_view"]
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
        "Read-only formatted text from Markdown: headings, emphasis, lists, code, rules, and links."
    }

    /// Builds the page: a rich text view of the release notes, a check box that lets links open
    /// in the browser, and a line reporting the last link clicked.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(460, 330));

        label(
            ui,
            root,
            10,
            10,
            440,
            "Click a link; drag to select; Ctrl+C copies; scroll for more.",
        );

        let view = RichTextView::markdown(RELEASE_NOTES)
            .at(10, 36)
            .size(440, 230)
            .open_links(false);

        ui.widgets().add_child(root, Box::new(view));

        let open = CheckBox::new("Open links in the browser")
            .at(10, 276)
            .size(240, 20);

        ui.widgets().add_child(root, Box::new(open));

        let mut status = Text::new("No link clicked yet.").at(10, 304).size(440, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Follows the check box, which lets the view open clicked links in the browser, and
    /// reports each clicked link on the status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let Some(view) = children
            .iter()
            .copied()
            .find(|&id| ui.get::<RichTextView>(id).is_some())
        else {
            return;
        };

        match event {
            Event::Toggled { id, checked }
                if ui.get::<CheckBox>(*id).is_some() && children.contains(id) =>
            {
                if let Some(view) = ui.get_mut::<RichTextView>(view) {
                    view.set_open_links(*checked);
                }
            }
            Event::Custom(custom) => {
                let Some(activated) = custom.payload::<LinkActivated>() else {
                    return;
                };
                let status = children
                    .into_iter()
                    .rev()
                    .find(|&id| ui.get::<Text>(id).is_some());

                if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
                    status.set_text(format!("Link clicked: {}", activated.url));
                }
            }
            _ => {}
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
