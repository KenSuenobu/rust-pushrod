//! The `MessageBarPage` form: a connection warning with an action button and a close box, and
//! buttons that slide it open and closed again.
//!
//! A message bar is built in code with its action buttons, so [`setup`] puts it in its host
//! panel.

use crate::app::{AppState, put};
use crate::generated::ids::message_bar_page as w;
use pushrod::engine::{Engine, Ui};
use pushrod::form::FormHandle;
use pushrod_widgets::message_bar::MessageBar;

/// The name the bar is recorded under in [`AppState::built`].
const BAR: &str = "message_bar.bar";

/// Puts the message bar in its host panel.
pub fn setup(engine: &mut Engine<AppState>, state: &mut AppState, form: &FormHandle) {
    let bar = MessageBar::new("Connection lost. Retrying in 5 s.").button("Retry now");

    if let Some(bar) = put(engine.widgets(), form, w::BAR_HOST, bar) {
        state.built.insert(BAR, bar);
    }
}

/// Show bar was clicked: the bar slides open.
pub fn on_show_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    if let Some(bar) = state.built(BAR) {
        let _ = MessageBar::show(ui.widgets(), bar);
    }
}

/// Hide bar was clicked: the bar slides closed.
pub fn on_hide_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    if let Some(bar) = state.built(BAR) {
        let _ = MessageBar::hide(ui.widgets(), bar);
    }
}
