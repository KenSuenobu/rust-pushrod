//! The `RightToLeftLayoutPage` form: one form left to right and right to left.
//!
//! The form holds both copies of the sample form, laid out by rows, columns, and a form layout.
//! [`setup`] adds what a form file cannot hold yet: the menu bars, the second copy's direction,
//! and its field's placeholder.

use crate::app::{AppState, put, rebuild};
use crate::generated::ids::right_to_left_layout_page as w;
use pushrod::engine::{Engine, Ui};
use pushrod::form::FormHandle;
use pushrod::layout::LayoutDirection;
use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};
use pushrod_widgets::text_field::TextField;

/// Builds the menu bar both copies of the form show.
///
/// # Returns
///
/// The menu bar, with a File menu (and its Recent submenu) and an Edit menu.
fn menu_bar() -> MenuBar {
    MenuBar::new()
        .menu(
            Menu::new("_File")
                .item(MenuItem::new("_New"))
                .item(
                    MenuItem::new("_Recent").submenu(
                        Menu::new("Recent")
                            .item(MenuItem::new("Report.txt"))
                            .item(MenuItem::new("Notes.txt")),
                    ),
                )
                .separator()
                .item(MenuItem::new("_Quit")),
        )
        .menu(
            Menu::new("_Edit")
                .item(MenuItem::new("_Undo"))
                .item(MenuItem::new("_Redo")),
        )
}

/// Adds the menu bars and turns the second copy of the form around.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();

    put(cache, form, w::LTR_MENU_HOST, menu_bar());
    put(cache, form, w::RTL_MENU_HOST, menu_bar());

    if let Some(field) = form.widget(w::RTL_NAME) {
        rebuild(cache, field, TextField::new(), |field| {
            field.placeholder("(text runs right to left)")
        });
    }

    // One call turns the form and everything in it around.
    if let Some(rtl) = form.widget(w::RTL_FORM) {
        let _ = cache.set_widget_direction(rtl, Some(LayoutDirection::Rtl));
    }
}

/// "Turn the whole window right to left" was checked or cleared.
pub fn on_whole_window_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    ui.set_layout_direction(if checked {
        LayoutDirection::Rtl
    } else {
        LayoutDirection::FromLocale
    });
}

/// The page is leaving: the other pages follow the locale again.
pub fn leave(_state: &mut AppState, ui: &mut Ui<AppState>) {
    ui.set_layout_direction(LayoutDirection::FromLocale);
}
