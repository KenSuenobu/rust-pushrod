//! The `StatusBarPage` form: a strip for a message and permanent fields.
//!
//! The form holds the labels and a host panel where each status bar goes.  A form file cannot
//! hold a status bar yet, so [`setup`] puts one in each panel.

use crate::app::{AppState, put};
use crate::generated::ids::status_bar_page as w;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod_widgets::status_bar::StatusBar;

/// Puts the three status bars in their host panels.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();

    put(
        cache,
        form,
        w::SAVED_HOST,
        StatusBar::new()
            .message("Saved report.txt")
            .field("Ln 12, Col 4", 110),
    );
    put(
        cache,
        form,
        w::EDITOR_HOST,
        StatusBar::new()
            .message("Ready")
            .field("UTF-8", 70)
            .field("LF", 50)
            .field("Ln 12, Col 4", 110),
    );
    put(cache, form, w::EMPTY_HOST, StatusBar::new());
}
