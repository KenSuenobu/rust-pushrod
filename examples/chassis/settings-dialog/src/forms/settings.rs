//! The handlers of the `Settings` form.  Chassis adds a function here for each event you
//! handle, and never changes what you write inside one.
//!
//! Cancel has no handler: it closes the dialog and the values are discarded.

use crate::AppState;
use crate::prefs;
use pushrod::engine::Ui;

/// Copies the dialog's values to the application state and shows them in the main window.  The
/// button also closes the dialog, because it is the dialog's default button.
pub fn on_ok_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    state.settings = prefs::read_dialog(state, ui);
    prefs::show_summary(state, ui.widgets());
}

/// Copies the dialog's values to the application state and shows them in the main window.  The
/// dialog stays open.
pub fn on_apply_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    state.settings = prefs::read_dialog(state, ui);
    prefs::show_summary(state, ui.widgets());
}
