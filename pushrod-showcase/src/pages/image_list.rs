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

//! The Image List page: an image list loaded from a resource file, icons by name in a toolbar, a
//! menu, buttons, and a tree of list rows, and every icon of the bundled `pushrod-icons` set with
//! its name.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::action::Action;
use pushrod::form::{FormFile, ImageListIcon, ImageListResource, ObjectRecord};
use pushrod::geometry::size;
use pushrod::resource::{ImageList, ImageListId, Resources, icon};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::image_button::{ImageButton, ImagePosition};
use pushrod_widgets::list_view::{ListView, RowStyle, VecModel};
use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};
use pushrod_widgets::toolbar::{ToolButtonStyle, Toolbar};

/// The rows of the tree: indent level, icon, and text.  Fictional sample data.
const TREE: [(u32, &str, &str); 6] = [
    (0, "arrow-down", "Projects"),
    (1, "new", "Notes.txt"),
    (1, "arrow-right", "Drafts"),
    (0, "arrow-down", "Settings"),
    (1, "settings", "General"),
    (1, "info", "About"),
];

/// How many icons the set grid shows per row.
const PER_ROW: usize = 4;

/// Builds a resource file holding an image list named `EDIT_ICONS`: the bundled cut, copy, and
/// paste icons at 16 pixels, with 2x images, stored as image resources.
///
/// # Returns
///
/// The resource file's bytes.
fn edit_icons_file() -> Vec<u8> {
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("pushrod.panel"));
    let mut icons = Vec::new();

    file.add_form("Empty", root);

    for name in ["cut", "copy", "paste"] {
        let png = |pixels| {
            pushrod_icons::render(name, pixels)
                .and_then(|image| image.encode_png().ok())
                .unwrap_or_default()
        };
        let images = &mut file.resources.images;
        let one = images.add(&format!("{name}_16"), png(16));
        let two = images.add(&format!("{name}_32"), png(32));

        if let (Ok(one), Ok(two)) = (one, two) {
            icons.push(ImageListIcon::new(name, one, Some(two)));
        }
    }

    let _ = file
        .resources
        .image_lists
        .add("EDIT_ICONS", ImageListResource::new(16, true, icons));
    file.to_bytes().unwrap_or_default()
}

/// Makes a copy of a list whose icons are named `<name>-<suffix>`, so two sizes of the same set
/// can be installed together.
///
/// # Arguments
///
/// * `list` - The list to copy.
/// * `suffix` - Added to every name, such as `24`.
///
/// # Returns
///
/// The renamed list.
fn renamed(list: &ImageList, suffix: &str) -> ImageList {
    let mut out = ImageList::new(
        format!("{}-{suffix}", list.name()),
        list.size(),
        list.is_monochrome(),
    );

    for each in list.iter() {
        let _ = out.push_keys(
            &format!("{}-{suffix}", each.name()),
            each.image().to_string(),
            each.image_2x().map(str::to_string),
        );
    }
    out
}

/// Image List: an image list from a resource file and the bundled icon set.
pub struct ImageListPage;

impl Page for ImageListPage {
    fn name(&self) -> &'static str {
        "Image List and Icons"
    }

    fn group(&self) -> Group {
        Group::Forms
    }

    fn description(&self) -> &'static str {
        "An image list loaded from a resource file supplies icons by name to a toolbar, a menu, buttons, and a tree; below, every icon of the bundled pushrod-icons set and its name."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let set = pushrod_icons::install(16);

        renamed(&pushrod_icons::image_list(24), "24").install();

        // The edit icons come from a resource file, as an application's own icons would.
        let resources = Resources::from_bytes(&edit_icons_file()).ok();
        let from_file = resources.as_ref().and_then(|r| {
            r.find::<ImageListId>("EDIT_ICONS")
                .and_then(|id| r.image_list(id))
        });

        if let Some(list) = from_file {
            list.install();
        }

        let rows = set.len().div_ceil(PER_ROW) as i32;
        let root = page_root(ui, size(560, 470 + rows as u32 * 26 + 60));

        label(
            ui,
            root,
            10,
            10,
            540,
            &format!(
                "Image list EDIT_ICONS from a resource file: {} icons at {} pixels",
                from_file.map_or(0, ImageList::len),
                from_file.map_or(0, ImageList::size)
            ),
        );

        let mut toolbar = Toolbar::new()
            .at(10, 34)
            .size(330, 36)
            .button_style(ToolButtonStyle::IconOnly);

        for name in [
            "new", "open", "save", "cut", "copy", "paste", "undo", "redo",
        ] {
            toolbar = toolbar.action(&Action::new(name).icon(&icon(name)).tooltip(name));
        }
        ui.widgets().add_child(root, Box::new(toolbar));

        let bar = MenuBar::new().at(350, 40).size(200, 24).menu(
            Menu::new("_Edit")
                .item(
                    MenuItem::new("Cu_t")
                        .icon(icon("cut"))
                        .shortcut_text("Ctrl+X"),
                )
                .item(
                    MenuItem::new("_Copy")
                        .icon(icon("copy"))
                        .shortcut_text("Ctrl+C"),
                )
                .item(
                    MenuItem::new("_Paste")
                        .icon(icon("paste"))
                        .shortcut_text("Ctrl+V"),
                )
                .item(MenuItem::separator())
                .item(MenuItem::new("_Find...").icon(icon("find")))
                .item(
                    MenuItem::new("_Refresh")
                        .icon(icon("refresh"))
                        .enabled(false),
                ),
        );
        ui.widgets().add_child(root, Box::new(bar));

        label(
            ui,
            root,
            10,
            84,
            540,
            "Buttons: normal, checked, and disabled; the icon follows the text color",
        );

        let save = ImageButton::new(icon("save"), "Save")
            .at(10, 108)
            .size(100, 30)
            .position(ImagePosition::Left);
        let mut bold = ImageButton::new(icon("edit"), "Edit")
            .at(120, 108)
            .size(100, 30)
            .position(ImagePosition::Left)
            .toggle();
        let mut off = ImageButton::new(icon("remove"), "Remove")
            .at(230, 108)
            .size(100, 30)
            .position(ImagePosition::Left);

        bold.set_checked(true);
        off.set_enabled(false);

        for button in [save, bold, off] {
            ui.widgets().add_child(root, Box::new(button));
        }

        label(
            ui,
            root,
            10,
            152,
            540,
            "A tree: indented list rows with icons",
        );

        let tree = ListView::new(VecModel::new(TREE.map(|(_, _, text)| text)))
            .at(10, 176)
            .size(220, 140)
            .row_style(|row| {
                let (level, name, _) = TREE[row % TREE.len()];

                RowStyle::default()
                    .with_indent(4 + level * 18)
                    .with_icon(icon(name))
            });

        ui.widgets().add_child(root, Box::new(tree));

        label(ui, root, 250, 176, 300, "At 24 pixels:");

        for (i, name) in ["save", "find", "warning", "error", "help"]
            .iter()
            .enumerate()
        {
            let big = ImageButton::new(icon(&format!("{name}-24")), "")
                .at(250 + i as i32 * 40, 200)
                .size(36, 36)
                .position(ImagePosition::Only);

            ui.widgets().add_child(root, Box::new(big));
        }

        let grid_top = 340;

        label(
            ui,
            root,
            10,
            grid_top,
            540,
            &format!(
                "The pushrod-icons set: {} icons at {} and {} pixels",
                set.len(),
                pushrod_icons::SIZES[0],
                pushrod_icons::SIZES[1]
            ),
        );

        for (i, each) in set.iter().enumerate() {
            let (column, row) = ((i % PER_ROW) as i32, (i / PER_ROW) as i32);
            let mut cell = ImageButton::new(icon(each.name()), each.name())
                .at(10 + column * 136, grid_top + 24 + row * 26)
                .size(130, 24)
                .position(ImagePosition::Left);

            cell.set_tooltip(each.name());
            ui.widgets().add_child(root, Box::new(cell));
        }

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("image_list.rs")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_resource_file_holds_the_edit_icons() {
        let resources = Resources::from_bytes(&edit_icons_file()).unwrap();
        let id = resources.find::<ImageListId>("EDIT_ICONS").unwrap();
        let list = resources.image_list(id).unwrap();

        assert_eq!(
            list.iter().map(|i| i.name()).collect::<Vec<_>>(),
            ["cut", "copy", "paste"]
        );
        assert!(list.is_monochrome());
    }

    #[test]
    fn renamed_lists_keep_their_images() {
        let list = pushrod_icons::image_list(24);
        let copy = renamed(&list, "24");

        assert_eq!(copy.len(), list.len());
        assert_eq!(copy.get(0).unwrap().name(), "new-24");
        assert_eq!(copy.get(0).unwrap().image(), list.get(0).unwrap().image());
    }
}
