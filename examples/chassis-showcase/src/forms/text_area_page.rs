//! The `TextAreaPage` form: multi-line notes and a read-only log.
//!
//! The form holds the labels and a host panel where each text area goes.  A form file cannot
//! hold a text area yet, so [`setup`] puts one in each panel.

use crate::app::{AppState, put};
use crate::generated::ids::text_area_page as w;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod_widgets::text_area::{TextArea, TextPosition};

/// How many entries the log holds.
const LOG_ENTRIES: usize = 10_000;

/// Puts the notes and the log in their host panels.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();
    let mut notes = TextArea::new()
        .placeholder("Notes")
        .with_text("Dear Customer,\nThanks for the quick update\non the release.");

    // "quick update", as in the design mockup.
    notes.select(TextPosition::new(1, 15), TextPosition::new(1, 27));
    put(cache, form, w::NOTES_HOST, notes);

    let mut log = TextArea::new().read_only(true);

    for entry in 1..=LOG_ENTRIES {
        let line = format!(
            "08:{:02}:{:02} Job {entry} finished",
            entry / 60 % 60,
            entry % 60
        );

        log.append(&if entry == 1 {
            line
        } else {
            format!("\n{line}")
        });
    }

    put(cache, form, w::LOG_HOST, log);
}
