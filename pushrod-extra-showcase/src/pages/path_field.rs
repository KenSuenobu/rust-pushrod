// Path Field Page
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

//! The Path field page: the roadmap mockup's folder field, a file to open that completes names,
//! a file to save under, and a line that reports what they do.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::path_field::{PathChanged, PathField, PathKind};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("path_field.rs")));

/// The Path field page.
#[derive(Debug)]
pub struct PathFieldPage;

impl Page for PathFieldPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Path Field"`.
    fn name(&self) -> &'static str {
        "Path Field"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.path_field"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.path_field"]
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
        "A field for a file or folder path, with a button that browses for it."
    }

    /// Builds the page: a folder that must exist, a file to open with completion, a file to
    /// save under, and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 320));

        label(
            ui,
            root,
            10,
            10,
            540,
            "Type a path, browse with the button, or drop a file or folder on a field.",
        );

        label(ui, root, 20, 50, 80, "Folder:");
        let folder = PathField::new()
            .kind(PathKind::Folder)
            .must_exist(true)
            .path("/home/user/projects")
            .at(110, 46);

        label(ui, root, 20, 110, 80, "Source:");
        let source = PathField::new()
            .filters("*.rs, *.toml, *.md")
            .must_exist(true)
            .completion(true)
            .size(360, 44)
            .at(110, 106);

        label(ui, root, 20, 170, 80, "Save as:");
        let target = PathField::new().kind(PathKind::Save).at(110, 166);

        for field in [folder, source, target] {
            ui.widgets().add_child(root, Box::new(field));
        }

        let mut status = Text::new("Nothing changed yet.").at(10, 260).size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the path just typed, chosen, or dropped.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Some(PathChanged { id, path }) = event.payload::<PathChanged>() else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(id) {
            return;
        }

        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(format!("Path set to {}", path.display()));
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
