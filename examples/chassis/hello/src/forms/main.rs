//! The handlers of the `Main` form.  Chassis adds a function here for each event you
//! handle, and never changes what you write inside one.

use crate::AppState;
use pushrod::engine::Ui;
use pushrod_widgets::text::Text;

/// Counts a click on the Click Me button and shows the count in the label under the greeting.
pub fn on_click_me_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    state.clicks += 1;

    let message = crate::click_message(state.clicks);

    if let Some(label) = ui.widgets().get_as_mut::<Text>(state.count_label) {
        label.set_text(message);
    }
}
