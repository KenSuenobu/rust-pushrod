// Find Bar Page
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

//! The Find Bar page, as in the roadmap mockup: a text area of code with a find and replace bar
//! under it.  Typing counts the matches, Return and Shift+Return step through them, and Replace
//! and Replace All change them.  Escape hides the bar; Ctrl+F brings it back, and Ctrl+H brings
//! it back with its replace row.  A line at the bottom reports what the bar did.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::find_bar::{FindBar, Replaced, SearchChanged};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_area::TextArea;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("find_bar.rs")));

/// The mockup's code.
const CODE: &str = "let total = items.len();\nfor item in items {\n    total += item.price;\n}";

/// The Find Bar page.
#[derive(Debug)]
pub struct FindBarPage;

impl Page for FindBarPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Find Bar"`.
    fn name(&self) -> &'static str {
        "Find Bar"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.find_bar"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.find_bar"]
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
        "A bar that finds and replaces text, with match options and a match count."
    }

    /// Builds the page: a text area of code, a find bar with its replace row under it, and a
    /// status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 260));

        label(
            ui,
            root,
            10,
            10,
            540,
            "Type item, then Return; Escape hides the bar, Ctrl+F or Ctrl+H shows it",
        );

        let area = TextArea::new().with_text(CODE).at(10, 34).size(540, 100);
        let area = ui.widgets().add_child(root, Box::new(area));
        let bar = FindBar::attach(area)
            .at(10, 140)
            .width(540)
            .with_replace(true);

        ui.widgets().add_child(root, Box::new(bar));

        let mut status = Text::new("Type in the Find field.")
            .at(10, 230)
            .size(540, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports what the bar found or replaced on the status line.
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
        let message = if let Some(changed) = custom.payload::<SearchChanged>() {
            match changed.matches {
                0 => "SearchChanged: no matches".to_string(),
                1 => "SearchChanged: 1 match".to_string(),
                n => format!("SearchChanged: {n} matches"),
            }
        } else if let Some(replaced) = custom.payload::<Replaced>() {
            match replaced.count {
                1 => "Replaced: 1 match".to_string(),
                n => format!("Replaced: {n} matches"),
            }
        } else {
            return;
        };
        // The status line is the page's last text.
        let status = ui
            .widgets()
            .children_of(root)
            .to_vec()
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
