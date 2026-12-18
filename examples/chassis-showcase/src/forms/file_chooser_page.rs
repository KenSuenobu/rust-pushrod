//! The `FileChooserPage` form: a modal dialog for choosing a file to open or a name to save
//! under.
//!
//! The form holds the two buttons and the result line; each button's handler opens a chooser.

use crate::app::{AppState, float};
use crate::generated::ids::file_chooser_page as w;
use pushrod::engine::Ui;
use pushrod_widgets::file_chooser::{FileChooserExt, FileChooserMode};
use pushrod_widgets::text::Text;

/// Opens a file chooser and shows the chosen path on the result line.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback handle.
/// * `mode` - Whether the chooser opens or saves.
/// * `filter` - The filter it starts with; empty for none.
fn open(state: &AppState, ui: &mut Ui<AppState>, mode: FileChooserMode, filter: &str) {
    let result = state.widget(w::RESULT);
    let mut chooser = ui.file_chooser(mode, ".", filter, move |_, ui, path| {
        if let Some(text) = result.and_then(|id| ui.get_mut::<Text>(id)) {
            text.set_text(match path {
                Some(path) => path.display().to_string(),
                None => "nothing (cancelled)".to_string(),
            });
        }
    });

    // Two filter choices beside the Filter field.
    chooser.add_filter_choice(ui, "*.rs");
    chooser.add_filter_choice(ui, "*");

    // The chooser centers itself; keep the window's row from placing it.
    float(ui.widgets(), chooser.id());
}

/// "Open..." was clicked.
pub fn on_open_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    open(state, ui, FileChooserMode::Open, "*.rs");
}

/// "Save..." was clicked.
pub fn on_save_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    open(state, ui, FileChooserMode::Save, "");
}
