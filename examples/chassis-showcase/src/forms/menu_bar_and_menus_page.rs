//! The `MenuBarAndMenusPage` form: drop-down menus drawn by Pushrod.
//!
//! The form holds the label and a host panel where the menu bar goes.  A form file cannot hold
//! a menu bar yet, so [`setup`] puts one in the panel.

use crate::app::{AppState, put};
use crate::generated::ids::menu_bar_and_menus_page as w;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};

/// Puts the menu bar in its host panel and opens its File menu.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();
    let bar = MenuBar::new()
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

    // The page opens with the File menu showing; a click elsewhere closes it.
    if let Some(bar) = put(cache, form, w::MENU_BAR_HOST, bar) {
        let _ = MenuBar::show_menu(cache, bar, 0);
    }
}
