//! The handlers of the `MainWindow` form.  Chassis adds a function here for each event you
//! handle, and never changes what you write inside one.

use crate::AppState;
use pushrod::engine::Ui;

pub fn on_open_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    // Chassis action: show form Settings, modal
    // Chassis wrote this from the Events tab.  Change it, and it is yours: Chassis leaves it alone.
    use crate::generated::{common_actions, ids};

    // Open the Settings form in a window of its own.  `true` makes it modal: this window
    // takes no input until that one closes.
    common_actions::show_form(ui, ids::forms::SETTINGS, true);
}

pub fn on_say_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    // Chassis action: show message "Hello, \"world\"."
    // Chassis wrote this from the Events tab.  Change it, and it is yours: Chassis leaves it alone.
    use pushrod_widgets::alert::{AlertExt, AlertKind};

    // Show a message over this window, with an OK button that closes it.
    ui.alert(
        AlertKind::Info,
        "Hello, \"world\".",
        "",
        &[],
        0,
        |_, _, _| {},
    );
}

pub fn on_fill_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    // Chassis action: set NameLabel.text to "Filled"
    // Chassis wrote this from the Events tab.  Change it, and it is yours: Chassis leaves it alone.
    use crate::generated::{common_actions, ids};
    use pushrod::registry::PropertyValue;

    // Give the `text` of NameLabel a new value.
    common_actions::set_property(
        ui,
        ids::main_window::NAME_LABEL,
        "text",
        &PropertyValue::Text("Filled".to_string()),
    );
}

pub fn on_copy_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    // Chassis action: set NameLabel.text to NameField.text
    // Chassis wrote this from the Events tab.  Change it, and it is yours: Chassis leaves it alone.
    use crate::generated::{common_actions, ids};

    // Give the `text` of NameLabel the `text` of NameField.
    if let Some(value) = common_actions::property(ui, ids::main_window::NAME_FIELD, "text") {
        common_actions::set_property(ui, ids::main_window::NAME_LABEL, "text", &value);
    }
}

pub fn on_save_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    // Chassis action: run action "save"
    // Chassis wrote this from the Events tab.  Change it, and it is yours: Chassis leaves it alone.

    // Run the action, as its menu item, shortcut, or button would.  Nothing happens
    // when no action of that name is registered, or it is disabled.
    if let Some(action) = ui.actions().find_by_name("save") {
        ui.trigger_action(action);
    }
}

pub fn on_help_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    // Chassis action: open URL "https://example.com/help"
    // Chassis wrote this from the Events tab.  Change it, and it is yours: Chassis leaves it alone.

    // Open the page in the system browser once this handler returns.
    ui.open_url("https://example.com/help");
}
