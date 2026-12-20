//! The handlers of the `Main` form.  Chassis adds a function here for each event you
//! handle, and never changes what you write inside one.

use crate::AppState;
use pushrod::engine::Ui;
use std::time::Instant;

/// Starts the stopwatch if it is stopped, and stops it if it is running.
pub fn on_start_stop_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    let now = Instant::now();

    if state.watch.is_running() {
        state.watch.stop(now);
    } else {
        state.watch.start(now);
    }

    crate::refresh(state, ui.widgets());
}

/// Records a lap while the stopwatch is running.
pub fn on_lap_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    state.watch.lap(Instant::now());
    crate::refresh(state, ui.widgets());
}

/// Stops the stopwatch and sets it back to zero, forgetting its laps.
pub fn on_reset_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    state.watch.reset();
    crate::refresh(state, ui.widgets());
}
