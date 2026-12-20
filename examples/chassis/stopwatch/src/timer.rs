//! The timer's tick handler.  It is not tied to a widget, so it lives outside the form's handler
//! file, and [`crate::app::build`] starts the timer with `Engine::on_timer`.

use crate::AppState;
use pushrod::engine::Ui;
use std::time::Instant;

/// Counts the time that went by, and shows it.  Does nothing to the clock while it is stopped.
pub fn on_tick(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    state.ticks += 1;

    if state.watch.is_running() {
        state.watch.tick(Instant::now());
        crate::refresh(state, ui.widgets());
    }
}
