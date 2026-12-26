// Recent Files Menu Page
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

//! The Recent Files page: the roadmap mockup's File menu with its Open Recent submenu, and a
//! line that reports the file chosen.  The sample files are empty ones made in the system's
//! temporary directory; `old-demo.prsc` is never made, so it is dimmed.

use std::fs;
use std::path::PathBuf;
use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::recent_files_menu::RecentFiles;
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("recent_files_menu.rs")));

/// The Recent Files page.
#[derive(Debug)]
pub struct RecentFilesMenuPage;

impl Page for RecentFilesMenuPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Recent Files"`.
    fn name(&self) -> &'static str {
        "Recent Files"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.recent_files_menu"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.recent_files_menu"]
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
        "An Open Recent submenu: numbered files, missing ones dimmed, and Clear Menu."
    }

    /// Builds the page: the menu bar, the list behind Open Recent, and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 330));

        label(
            ui,
            root,
            10,
            10,
            540,
            "Open File, then Open Recent, and choose a file: it moves to the top.",
        );

        // The list is kept only while the page is shown.
        let recent = RecentFiles::new(10).store(sample_files(), |_| {});
        let file = Menu::new("_File")
            .item(MenuItem::new("_New").shortcut_text("Ctrl+N"))
            .item(MenuItem::new("_Open…").shortcut_text("Ctrl+O"))
            .item(MenuItem::new("Open _Recent").submenu(recent.menu()))
            .separator()
            .item(MenuItem::new("_Save").shortcut_text("Ctrl+S"));
        let bar = MenuBar::new()
            .at(10, 44)
            .size(430, 22)
            .menu(file)
            .menu(Menu::new("_Edit").item(MenuItem::new("_Copy")))
            .menu(Menu::new("_View").item(MenuItem::new("_Zoom In")));

        let cache = ui.widgets();
        let bar = cache.add_child(root, Box::new(bar));
        let recent = cache.add_child(root, Box::new(recent));
        let submenu = cache
            .get_as::<MenuBar>(bar)
            .and_then(|bar| bar.menus().first().copied())
            .and_then(|file| cache.get_as::<Menu>(file)?.items().get(2).copied())
            .and_then(|item| cache.get_as::<MenuItem>(item)?.submenu_id());

        // Both widgets were just made, so attaching cannot fail.
        if let Some(submenu) = submenu {
            let _ = RecentFiles::attach(cache, recent, submenu);
        }

        let mut status = Text::new("Nothing chosen yet.").at(10, 300).size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the file chosen and moves it to the top, as opening it would.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let Some(recent) = children
            .iter()
            .copied()
            .find(|&id| ui.get::<RecentFiles>(id).is_some())
        else {
            return;
        };
        let Some(path) = RecentFiles::follow(ui, recent, event) else {
            return;
        };

        if let Some(list) = ui.get_mut::<RecentFiles>(recent) {
            list.add(&path);
        }

        let shown = path.strip_prefix(sample_folder()).unwrap_or(&path);
        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(format!("Chosen: {}", shown.display()));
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

/// Returns where the sample files are.
///
/// # Returns
///
/// A directory inside the system's temporary directory.
fn sample_folder() -> PathBuf {
    std::env::temp_dir().join("pushrod-showcase-recent")
}

/// Makes the sample files, all but `old-demo.prsc`.  A file that cannot be made is dimmed.
///
/// # Returns
///
/// The files, the latest first.
fn sample_files() -> Vec<PathBuf> {
    let folder = sample_folder();
    let files = [
        ("contacts.prsc", true),
        ("projects/demo/settings.prsc", true),
        ("old-demo.prsc", false),
        ("backup/settings.prsc", true),
    ];

    files
        .into_iter()
        .map(|(name, made)| {
            let path = name
                .split('/')
                .fold(folder.clone(), |path, part| path.join(part));

            if made && let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent).and_then(|()| fs::write(&path, ""));
            }

            path
        })
        .collect()
}
