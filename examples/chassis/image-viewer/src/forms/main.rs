//! The handlers of the `Main` form.  Chassis adds a function here for each event you
//! handle, and never changes what you write inside one.

use crate::AppState;
use pushrod::engine::Ui;

/// Shows the previous picture; from the first, it goes round to the last.
pub fn on_previous_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    crate::show_previous(state, ui);
}

/// Shows the next picture; from the last, it goes round to the first.
pub fn on_next_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    crate::show_next(state, ui);
}
