// Diff View Page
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

//! The Diff View page: two versions of a file as in the roadmap mockup, side by side or inline,
//! and two versions of a project's folder.  Buttons choose the layout and what is compared, and
//! step through the changes; a line at the bottom shows the current change, or the folder entry
//! opened last.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::diff_view::{
    ChangeReached, DiffMode, DiffView, EntryActivated, FolderItem,
};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The old version of the file compared: the mockup's.
const OLD_TEXT: &str = "use pushrod::engine::Engine;

fn main() {
    let mut engine = Engine::new(size(400, 300), 30);
    let total = price * 2;
    log(total);
    engine.run();
}
";

/// The new version of the file compared.
const NEW_TEXT: &str = "use pushrod::engine::{Engine, Ui};

fn main() {
    let mut engine = Engine::new(size(640, 480), 60);
    let total = price * count;
    engine.run();
    save(total);
}
";

/// The buttons, left to right: their labels.
const BUTTONS: [&str; 6] = [
    "Side by Side",
    "Inline",
    "Previous",
    "Next",
    "Text",
    "Folders",
];

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("diff_view.rs")));

/// The Diff View page.
#[derive(Debug)]
pub struct DiffViewPage;

impl Page for DiffViewPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Diff View"`.
    fn name(&self) -> &'static str {
        "Diff View"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.diff_view"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.diff_view"]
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
        "Two texts or two folders compared, side by side or inline, with changed lines and words marked and a minimap of changes."
    }

    /// Builds the page: a diff view of the mockup's two versions of a file, the buttons, and a
    /// line reporting the current change.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(660, 320));

        label(
            ui,
            root,
            10,
            10,
            640,
            "Next and Previous, or F7 and Shift+F7, step through the changes; double-click a folder entry.",
        );

        let view = DiffView::new()
            .at(10, 36)
            .size(640, 200)
            .titles("main.rs (old)", "main.rs (new)")
            .texts(OLD_TEXT, NEW_TEXT);

        ui.widgets().add_child(root, Box::new(view));

        for (n, name) in BUTTONS.into_iter().enumerate() {
            let button = Button::new(name).at(10 + n as i32 * 97, 248).size(91, 26);

            ui.widgets().add_child(root, Box::new(button));
        }

        let mut status = Text::new("3 changes.").at(10, 288).size(640, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Follows the buttons, and reports the change reached or the entry opened on the status
    /// line.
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
            .find(|&id| ui.get::<DiffView>(id).is_some())
        else {
            return;
        };
        let status = children
            .iter()
            .copied()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        let line = match event {
            Event::Clicked { id, .. } if children.contains(id) => {
                let Some(name) = ui.get::<Button>(*id).map(Button::get_text) else {
                    return;
                };
                let Some(diff) = ui.get_mut::<DiffView>(view) else {
                    return;
                };

                act(diff, &name);
                summary(diff)
            }
            Event::Custom(custom) => {
                if let Some(reached) = custom.payload::<ChangeReached>() {
                    format!("Change {} of {}.", reached.change + 1, reached.count)
                } else if let Some(activated) = custom.payload::<EntryActivated>() {
                    format!("Open {} ({:?}).", activated.path, activated.change)
                } else {
                    return;
                }
            }
            _ => return,
        };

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

/// Does what a button of the page does to the view.
///
/// # Arguments
///
/// * `diff` - The view.
/// * `name` - The button's label.
fn act(diff: &mut DiffView, name: &str) {
    match name {
        "Side by Side" => diff.set_mode(DiffMode::SideBySide),
        "Inline" => diff.set_mode(DiffMode::Inline),
        "Previous" => {
            diff.previous_change();
        }
        "Next" => {
            diff.next_change();
        }
        "Text" => {
            diff.set_titles("main.rs (old)", "main.rs (new)");
            diff.set_texts(OLD_TEXT, NEW_TEXT);
        }
        "Folders" => {
            let (old, new) = folders();

            diff.set_titles("contact-dialog 1.0", "contact-dialog 1.1");
            diff.set_folder_items(&old, &new);
        }
        _ => {}
    }
}

/// Describes where the view is: the current change, or how many there are.
///
/// # Arguments
///
/// * `diff` - The view.
///
/// # Returns
///
/// The status line's text.
fn summary(diff: &DiffView) -> String {
    match (diff.current_change(), diff.change_count()) {
        (_, 0) => "No differences.".to_string(),
        (Some(change), count) => format!("Change {} of {count}.", change + 1),
        (None, count) => format!("{count} changes."),
    }
}

/// Returns two versions of a project's folder, as a remote listing would give them: a changed
/// README, a missing `docs` folder, a new source file, and a new `tests` folder.
///
/// # Returns
///
/// The old and the new folder's items.
fn folders() -> (Vec<FolderItem>, Vec<FolderItem>) {
    let old = vec![
        FolderItem::file("Cargo.toml", 1),
        FolderItem::file("README.md", 2),
        FolderItem::file("assets/icon.png", 3),
        FolderItem::file("docs/notes.txt", 4),
        FolderItem::file("src/form.rs", 5),
        FolderItem::file("src/main.rs", 6),
    ];
    let new = vec![
        FolderItem::file("Cargo.toml", 1),
        FolderItem::file("README.md", 20),
        FolderItem::file("assets/icon.png", 3),
        FolderItem::file("src/dialog.rs", 7),
        FolderItem::file("src/form.rs", 5),
        FolderItem::file("src/main.rs", 6),
        FolderItem::file("tests/form.rs", 8),
    ];

    (old, new)
}
