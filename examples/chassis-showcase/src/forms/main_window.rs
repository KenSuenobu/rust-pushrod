//! The handlers of the `MainWindow` form: the search field above the page list, the event log's
//! controls, and the property panel's **Reset** button.
//!
//! Chassis wires each `on_<widget>_<event>` function to its widget
//! (`src/generated/main_window_wiring.rs`).  The page list, the page area, the log's lines, and
//! the property rows are scrolling containers, which a form file cannot hold: `app::build` puts
//! them in place of the form's `..._HOST` panels.

use crate::app::{self, AppState};
use crate::event_log;
use pushrod::engine::Ui;

/// Filters the page list as the search text changes.
pub fn on_search_text_changed(state: &mut AppState, ui: &mut Ui<AppState>) {
    app::apply_filter(state, ui);
}

/// Shows the next kind of event in the log: all, one kind, or the engine's.
pub fn on_kind_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    event_log::next_filter(state, ui);
}

/// Records engine events, or stops recording them.
pub fn on_engine_events_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    event_log::set_engine_on(state, checked);
}

/// Pauses or resumes the log.
pub fn on_pause_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    event_log::set_paused(state, checked);
}

/// Empties the log.
pub fn on_clear_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    event_log::clear_entries(state, ui);
}

/// Puts the page back as its form describes it.
pub fn on_reset_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    app::reset_page(state, ui);
}
