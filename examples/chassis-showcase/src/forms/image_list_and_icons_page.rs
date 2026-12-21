//! The `ImageListAndIconsPage` form: an image list from a resource file, icons by name in a
//! toolbar, a menu, buttons, and a tree, and every icon of the bundled `pushrod-icons` set.
//!
//! The form holds the labels, the buttons (their pictures are icon references such as
//! `icon:save`), the tree's list, and a host panel for the toolbar and the menu bar, which a form
//! file cannot hold yet.  [`setup`] installs the icons, puts the toolbar and the menu bar in their
//! panels, and gives the tree its indents and icons.

use crate::app::{AppState, put};
use crate::generated::ids::image_list_and_icons_page as w;
use pushrod::action::Action;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormHandle, ImageListIcon, ImageListResource, ObjectRecord};
use pushrod::resource::{ImageList, ImageListId, Resources, icon};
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

/// Builds a resource file holding an image list named `EDIT_ICONS`: the bundled cut, copy, and
/// paste icons at 16 pixels, with 2x images.
///
/// # Returns
///
/// The resource file's bytes; empty if it cannot be written.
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

/// Installs the bundled set at 16 pixels, the 24-pixel set as `<name>-24`, and the edit icons
/// from the resource file.
fn install_icons() {
    pushrod_icons::install(16);

    let large = pushrod_icons::image_list(24);
    let mut renamed = ImageList::new("pushrod-icons-24-renamed", 24, true);

    for each in large.iter() {
        let _ = renamed.push_keys(
            &format!("{}-24", each.name()),
            each.image().to_string(),
            each.image_2x().map(str::to_string),
        );
    }
    renamed.install();

    if let Ok(resources) = Resources::from_bytes(&edit_icons_file())
        && let Some(list) = resources
            .find::<ImageListId>("EDIT_ICONS")
            .and_then(|id| resources.image_list(id))
    {
        list.install();
    }
}

/// Installs the icons, puts the toolbar and the menu bar in their host panels, and replaces the
/// tree's list with one whose rows are indented and have icons.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    install_icons();

    let cache = engine.widgets();
    let mut toolbar = Toolbar::new().button_style(ToolButtonStyle::IconOnly);

    for name in [
        "new", "open", "save", "cut", "copy", "paste", "undo", "redo",
    ] {
        toolbar = toolbar.action(&Action::new(name).icon(&icon(name)).tooltip(name));
    }

    put(cache, form, w::TOOLBAR_HOST, toolbar);

    let bar = MenuBar::new().menu(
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

    put(cache, form, w::MENU_BAR_HOST, bar);

    let tree = ListView::new(VecModel::new(TREE.map(|(_, _, text)| text))).row_style(|row| {
        let (level, name, _) = TREE[row % TREE.len()];

        RowStyle::default()
            .with_indent(4 + level * 18)
            .with_icon(icon(name))
    });

    put(cache, form, w::TREE, tree);
}
