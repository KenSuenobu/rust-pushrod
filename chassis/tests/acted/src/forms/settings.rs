//! The handlers of the `Settings` form.  Chassis adds a function here for each event you
//! handle, and never changes what you write inside one.

use crate::AppState;
use pushrod::engine::Ui;

pub fn on_ok_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    // Chassis action: close this form, accepted
    // Chassis wrote this from the Events tab.  Change it, and it is yours: Chassis leaves it alone.
    use crate::generated::common_actions::{self, Outcome};

    // Close this form, and report that it was accepted.  The program reads the report
    // with `common_actions::outcome` and decides what it means.
    common_actions::close_form(ui, Outcome::Accepted);
}

pub fn on_cancel_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    // Chassis action: close this form, canceled
    // Chassis wrote this from the Events tab.  Change it, and it is yours: Chassis leaves it alone.
    use crate::generated::common_actions::{self, Outcome};

    // Close this form, and report that it was canceled.  The program reads the report
    // with `common_actions::outcome` and decides what it means.
    common_actions::close_form(ui, Outcome::Canceled);
}
