//! The `DialogsAndAlertsPage` form: three alerts, and the page reports the button chosen.
//!
//! The form holds the three buttons and the result line; each button's handler opens its alert.

use crate::app::{AppState, float};
use crate::generated::ids::dialogs_and_alerts_page as w;
use pushrod::engine::Ui;
use pushrod_widgets::alert::{AlertExt, AlertKind};
use pushrod_widgets::text::Text;

/// Opens an alert and shows the button chosen on the result line.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback handle.
/// * `kind` - The alert's kind.
/// * `title` - Its title.
/// * `message` - Its message.
/// * `buttons` - Its buttons; the first is the default.
fn open(
    state: &AppState,
    ui: &mut Ui<AppState>,
    kind: AlertKind,
    title: &str,
    message: &str,
    buttons: &'static [&'static str],
) {
    let result = state.widget(w::RESULT);
    let alert = ui.alert(kind, title, message, buttons, 0, move |_, ui, choice| {
        if let Some(text) = result.and_then(|id| ui.get_mut::<Text>(id)) {
            text.set_text(format!("{} (button {choice})", buttons[choice]));
        }
    });

    // The alert centers itself; keep the window's row from placing it.
    float(ui.widgets(), alert.id());
}

/// Information was clicked.
pub fn on_information_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    open(
        state,
        ui,
        AlertKind::Info,
        "Report saved",
        "Your changes to the quarterly report were saved.",
        &["OK"],
    );
}

/// Warning was clicked.
pub fn on_warning_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    open(
        state,
        ui,
        AlertKind::Warning,
        "Delete the report?",
        "This cannot be undone.",
        &["Delete", "Cancel"],
    );
}

/// Question was clicked.
pub fn on_question_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    open(
        state,
        ui,
        AlertKind::Question,
        "Save changes?",
        "Your changes to the quarterly report have not been saved.",
        &["Save", "Don't Save", "Cancel"],
    );
}
