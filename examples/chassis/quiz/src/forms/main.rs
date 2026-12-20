//! The handlers of the `Main` form.  Chassis adds a function here for each event you
//! handle, and never changes what you write inside one.

use crate::AppState;
use pushrod::engine::Ui;

/// Checks the chosen answer and shows the next question; after the last one, shows the score.
/// Nothing happens until an answer is chosen.
pub fn on_next_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    crate::app::next(state, ui);
}
