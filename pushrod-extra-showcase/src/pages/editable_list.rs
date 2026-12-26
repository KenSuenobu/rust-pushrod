// Editable List Page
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

//! The Editable List page, as in the roadmap mockup: font folders that must be absolute paths
//! and may not repeat, and a list of ignored words.  A line at the bottom reports the last change.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::editable_list::{EditableList, ItemsChanged};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("editable_list.rs")));

/// The Editable List page.
#[derive(Debug)]
pub struct EditableListPage;

impl Page for EditableListPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Editable List"`.
    fn name(&self) -> &'static str {
        "Editable List"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.editable_list"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.editable_list"]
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
        "A list the user maintains: add, remove, edit, and reorder."
    }

    /// Builds the page: the two editable lists and a line reporting the last change.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(480, 200));

        label(ui, root, 10, 10, 220, "Absolute paths, no repeats");
        label(ui, root, 250, 10, 220, "Ignored words");

        let folders = EditableList::new(["/usr/share/fonts", "/home/user/fonts"])
            .unique(true)
            .validate(|path| path.starts_with('/'))
            .at(10, 34)
            .size(220, 124);

        ui.widgets().add_child(root, Box::new(folders));

        let words = EditableList::new(["adn", "recieve", "seperate", "teh", "wich", "untill"])
            .at(250, 34)
            .size(220, 124);

        ui.widgets().add_child(root, Box::new(words));

        let mut status = Text::new("Nothing changed yet.").at(10, 170).size(460, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports each change on the status line.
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
        let Some(changed) = custom.payload::<ItemsChanged>() else {
            return;
        };
        let Some(list) = ui.get::<EditableList>(changed.id) else {
            return;
        };
        let message = format!("Items: {}", list.items().join(", "));
        // The status line is the page's last text.
        let children = ui.widgets().children_of(root).to_vec();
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
