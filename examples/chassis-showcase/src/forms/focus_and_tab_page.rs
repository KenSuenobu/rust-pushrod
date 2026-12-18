//! The `FocusAndTabPage` form: a small form to move through with the keyboard.
//!
//! The form holds every widget, and which buttons are the default, the cancel, and the toggle
//! button.  A text field's label is not a property yet, so [`setup`] sets the two labels.

use crate::app::{AppState, rebuild};
use crate::generated::ids::focus_and_tab_page as w;
use pushrod::engine::{Engine, Ui};
use pushrod::event::{EngineEvent, Event};
use pushrod::focus::FocusRing;
use pushrod::form::FormHandle;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// Labels the two fields.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();

    for (index, label) in [(w::FIRST_NAME, "First name"), (w::LAST_NAME, "Last name")] {
        if let Some(id) = form.widget(index) {
            rebuild(cache, id, TextField::new(), |field| field.with_label(label));
        }
    }
}

/// "Always show the focus ring" was checked or cleared.
pub fn on_always_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    ui.widgets().set_focus_ring(if checked {
        FocusRing::Always
    } else {
        FocusRing::Keyboard
    });
}

/// Shows the last `FocusRingVisibilityChanged` under the check box.
pub fn event(state: &mut AppState, ui: &mut Ui<AppState>, event: &Event) {
    if let Event::Engine(EngineEvent::FocusRingVisibilityChanged { visible }) = event
        && let Some(line) = state
            .widget(w::READOUT)
            .and_then(|id| ui.get_mut::<Text>(id))
    {
        line.set_text(format!("FocusRingVisibilityChanged({visible})"));
    }
}

/// The page is leaving: the other pages show the focus ring for the keyboard only.
pub fn leave(_state: &mut AppState, ui: &mut Ui<AppState>) {
    ui.widgets().set_focus_ring(FocusRing::Keyboard);
}
