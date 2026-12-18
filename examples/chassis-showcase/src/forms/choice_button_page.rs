//! The `ChoiceButtonPage` form: pick one of several options compactly.
//!
//! The form holds the labels and a host panel where each choice button goes.  A form file cannot
//! hold a choice button yet, so [`setup`] puts one in each panel.

use crate::app::{AppState, put};
use crate::generated::ids::choice_button_page as w;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod::widget::Widget;
use pushrod_widgets::choice_button::{ChoiceButton, ChoiceMode};

/// Puts the three choice buttons in their host panels.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();
    let mut disabled = ChoiceButton::new(["Automatic", "Manual"]);

    disabled.set_enabled(false);

    put(
        cache,
        form,
        w::SIZE_HOST,
        ChoiceButton::new(["Small", "Medium", "Large"]).select(1),
    );
    put(
        cache,
        form,
        w::ALIGN_HOST,
        ChoiceButton::new(["Left", "Center", "Right"]).mode(ChoiceMode::Cycle),
    );
    put(cache, form, w::DISABLED_HOST, disabled);
}
