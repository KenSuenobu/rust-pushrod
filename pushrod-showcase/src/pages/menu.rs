// Pushrod Showcase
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

//! The Menu Bar and Menus page: a menu bar with its File menu open.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};

/// Menu Bar and Menus: drop-down menus drawn by Pushrod.
pub struct MenuPage;

impl Page for MenuPage {
    fn name(&self) -> &'static str {
        "Menu Bar and Menus"
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "A menu bar with drop-down menus drawn by Pushrod: click a title or press Alt+F, then choose with the mouse or the keys."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 240));

        label(
            ui,
            root,
            10,
            10,
            500,
            "Click a title or press Alt+F; then the arrow keys, Return, and Escape",
        );

        let bar = MenuBar::new()
            .at(10, 36)
            .size(500, 24)
            .menu(
                Menu::new("_File")
                    .item(MenuItem::new("_New").shortcut_text("Ctrl+N"))
                    .item(MenuItem::new("_Open...").shortcut_text("Ctrl+O"))
                    .separator()
                    .item(MenuItem::new("_Save").shortcut_text("Ctrl+S"))
                    .item(MenuItem::new("_Revert").enabled(false))
                    .item(
                        MenuItem::new("Recen_t").submenu(
                            Menu::new("Recent")
                                .item(MenuItem::new("notes.txt"))
                                .item(MenuItem::new("report.txt")),
                        ),
                    )
                    .separator()
                    .item(MenuItem::new("_Quit").shortcut_text("Ctrl+Q")),
            )
            .menu(
                Menu::new("_Edit")
                    .item(MenuItem::new("Cu_t").shortcut_text("Ctrl+X"))
                    .item(MenuItem::new("_Copy").shortcut_text("Ctrl+C"))
                    .item(MenuItem::new("_Paste").shortcut_text("Ctrl+V")),
            )
            .menu(
                Menu::new("_View")
                    .item(MenuItem::new("_Word wrap").checkable(true))
                    .separator()
                    .item(MenuItem::new("_Small").radio(false))
                    .item(MenuItem::new("_Medium").radio(true))
                    .item(MenuItem::new("_Large").radio(false)),
            );
        let bar = ui.widgets().add_child(root, Box::new(bar));

        // The page opens with the File menu showing; a click elsewhere closes it.
        let _ = MenuBar::show_menu(ui.widgets(), bar, 0);

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("menu.rs")
    }
}
