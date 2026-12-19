//! The `ContextMenuPage` form: commands for one object, in a menu where the user clicked.
//!
//! The form holds the list with its rows, the status line, and a host panel for the menu.  A
//! form file cannot hold a menu widget yet, so [`setup`] puts one in the panel.

use crate::app::{AppState, put};
use crate::generated::ids::context_menu_page as w;
use pushrod::engine::{Engine, Ui};
use pushrod::event::Event;
use pushrod::form::FormHandle;
use pushrod::geometry::Point;
use pushrod_widgets::menu::{Menu, MenuItem, open_context_menu};
use pushrod_widgets::text::Text;

/// The page's name in the page list.
const PAGE: &str = "Context Menu";

/// The name [`setup`] records the menu under.
const MENU: &str = "context_menu.menu";

/// The commands in the menu, in order, as the status line names them.
const COMMANDS: [&str; 4] = ["Open", "Rename", "Delete", "Properties"];

/// Puts the menu in its host panel; it shows only when opened.
pub fn setup(engine: &mut Engine<AppState>, state: &mut AppState, form: &FormHandle) {
    let mut menu = Menu::new("");

    for command in COMMANDS {
        menu = menu.item(MenuItem::new(command));

        if command == "Rename" {
            menu = menu.separator();
        }
    }

    if let Some(menu) = put(engine.widgets(), form, w::MENU_HOST, menu) {
        state.built.insert(MENU, menu);
    }
}

/// Opens the menu where it was asked for, and names a chosen command on the status line.
pub fn event(state: &mut AppState, ui: &mut Ui<AppState>, event: &Event) {
    let (Some(menu), Some(root)) = (state.built(MENU), state.page_form_root(PAGE)) else {
        return;
    };

    match event {
        // A request over the page opens its menu there.
        Event::ContextMenuRequested { position, .. } => {
            let origin = ui.widgets().absolute_origin(root);
            let Some(page) = ui.widgets().get(root).map(|w| w.get_size()) else {
                return;
            };
            let Point { x, y } = *position;
            let inside = x >= origin.x
                && y >= origin.y
                && x < origin.x + page.w as i32
                && y < origin.y + page.h as i32;

            if inside {
                // The menu exists, so opening cannot fail.
                let _ = open_context_menu(ui.widgets(), menu, *position);
            }
        }
        // A chosen item names itself on the status line.
        Event::Clicked { id, .. } => {
            let items = ui
                .widgets()
                .get_as::<Menu>(menu)
                .map(Menu::items)
                .unwrap_or_default();

            if let Some(index) = items.iter().position(|item| item == id)
                // The separator is an item too, after "Rename".
                && let Some(command) = COMMANDS.get(index - usize::from(index > 2))
                && let Some(status) = state
                    .widget(w::STATUS)
                    .and_then(|id| ui.get_mut::<Text>(id))
            {
                status.set_text(format!("Chosen: {command}"));
            }
        }
        _ => {}
    }
}
