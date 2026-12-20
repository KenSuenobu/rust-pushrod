//! The handlers of the `Main` form.  Chassis adds a function here for each event you
//! handle, and never changes what you write inside one.

use crate::AppState;
use crate::prefs;
use pushrod::engine::Ui;

/// Opens the Settings dialog.  The dialog first shows what the application has, so a dialog that
/// was cancelled forgets what was changed in it.
pub fn on_settings_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    prefs::load_dialog(state, ui);

    // Cancel closes the dialog and discards: nothing is copied to the state.
    if let Err(error) = ui.open_modal(state.dialog.root, |_, _, _| {}) {
        eprintln!("the Settings dialog did not open: {error}");
    }
}
