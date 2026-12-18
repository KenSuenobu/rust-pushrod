//! The `TextFieldPage` form: fictional contact fields, a password with the input method off, a
//! PIN with it kept on, and a field with a key binding of its own.
//!
//! The form holds every field and its text.  A field's label, mask, length limit, password
//! mode, and key bindings are not properties yet, so [`setup`] sets them.

use crate::app::{AppState, rebuild};
use crate::generated::ids::text_field_page as w;
use pushrod::engine::Engine;
use pushrod::form::{FormHandle, FormIndex};
use pushrod::input::{Key, Modifiers};
use pushrod::text::EditCommand;
use pushrod_widgets::text_field::{Accessory, MaskedInputMethod, TextField};

/// Sets on each field what the form cannot hold.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();
    let mut change = |index: FormIndex, change: fn(TextField) -> TextField| {
        if let Some(id) = form.widget(index) {
            rebuild(cache, id, TextField::new(), change);
        }
    };

    change(w::NAME, |field| field.with_label("Name"));
    change(w::CITY, |field| field.with_label("City"));
    change(w::PASSWORD, |field| {
        field
            .with_label("Password")
            .password()
            .with_trailing(Accessory::RevealPassword)
    });
    // A password that keeps the input method, for passwords that need one.
    change(w::PIN, |field| {
        field
            .with_label("PIN")
            .password()
            .masked_input_method(MaskedInputMethod::On)
    });
    // A field with a binding of its own: F2 selects all here, and nowhere else.
    change(w::SHORTCUTS, |field| {
        field.with_label("Shortcuts").bind_key(
            Key::F(2),
            Modifiers::empty(),
            EditCommand::SelectAll,
        )
    });
    change(w::SHIP_TO, |field| field.with_label("Ship to:"));
    change(w::DATE, |field| {
        field.with_label("Date:").with_mask("99/99/9999")
    });
    change(w::ZIP, |field| field.with_label("ZIP:").max_length(5));
    // Characters of several code points each, which Left, Right and Backspace step over whole.
    change(w::CLUSTERS, |field| {
        field.with_label("Clusters").max_length(12)
    });
}
