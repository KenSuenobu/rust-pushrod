// TextField password input tests (#439): a password field reports a password text input purpose,
// so the engine sends no caret rectangle and turns secure event input on while the password is
// hidden; `masked_input_method(On)` keeps the input method as in a normal field.  Sample text is
// fictional.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton, TextInputPurpose};
use pushrod::registry::PropertyValue;
use pushrod::widget::Widget;
use pushrod_widgets::text_field::{Accessory, MaskedInputMethod, TextField};

/// Where the password field's text is (the field is at (10, 10), 200 by 26).
const PASSWORD_TEXT: (i32, i32) = (30, 22);

/// Where the password field's reveal eye is: the right-most square of the edit area.
const PASSWORD_EYE: (i32, i32) = (10 + 200 - 12, 22);

/// Where the normal field's text is (the field is at (10, 50)).
const NAME_TEXT: (i32, i32) = (30, 62);

/// Queues a click at a window position, as its own batch.
///
/// # Arguments
///
/// * `backend` - The backend to script.
/// * `at` - The window position.
fn click(backend: &mut HeadlessBackend, at: (i32, i32)) {
    for down in [true, false] {
        let position = point(at.0, at.1);
        let button = MouseButton::Left;

        backend.push_event(if down {
            InputEvent::MouseDown {
                position,
                button,
                clicks: 1,
            }
        } else {
            InputEvent::MouseUp {
                position,
                button,
                clicks: 1,
            }
        });
    }

    backend.end_batch();
}

/// A fictional sign-in form: a password field with a reveal eye at (10, 10), and a name field
/// at (10, 50).
///
/// # Arguments
///
/// * `setting` - The password field's input method setting.
///
/// # Returns
///
/// The engine.
fn sign_in(setting: MaskedInputMethod) -> Engine<()> {
    let mut engine: Engine<()> = Engine::new(size(300, 100), 30);

    engine.add_widget(
        TextField::new()
            .at(10, 10)
            .password()
            .with_trailing(Accessory::RevealPassword)
            .masked_input_method(setting)
            .with_text("sample-pass"),
    );
    engine.add_widget(TextField::new().at(10, 50).with_text("Jane Doe"));
    engine
}

#[test]
fn the_purpose_follows_the_mask_the_reveal_and_the_setting() {
    let normal = TextField::new();
    let hidden = TextField::new().password();
    let kept = TextField::new()
        .password()
        .masked_input_method(MaskedInputMethod::On);

    assert_eq!(normal.text_input_purpose(), TextInputPurpose::Text);
    assert_eq!(
        hidden.text_input_purpose(),
        TextInputPurpose::PasswordHidden
    );
    assert_eq!(kept.text_input_purpose(), TextInputPurpose::Text);
    assert_eq!(hidden.get_masked_input_method(), MaskedInputMethod::Off);
    assert_eq!(kept.get_masked_input_method(), MaskedInputMethod::On);
    // The setting means nothing to a field that isn't a password.
    assert_eq!(
        TextField::new()
            .masked_input_method(MaskedInputMethod::Off)
            .text_input_purpose(),
        TextInputPurpose::Text
    );
}

#[test]
fn a_focused_password_sends_its_purpose_and_no_caret() {
    let mut engine = sign_in(MaskedInputMethod::Off);
    let mut backend = HeadlessBackend::new(size(300, 100));

    click(&mut backend, PASSWORD_TEXT);
    engine.run(&mut backend, ());

    assert_eq!(
        backend.text_input_calls,
        vec![(true, TextInputPurpose::PasswordHidden)]
    );
    assert!(backend.text_input_rects.is_empty());
    assert_eq!(backend.secure_input_calls, vec![true, false]);
}

#[test]
fn revealing_and_leaving_the_password_follow_every_transition() {
    let mut engine = sign_in(MaskedInputMethod::Off);
    let mut backend = HeadlessBackend::new(size(300, 100));

    click(&mut backend, PASSWORD_TEXT);
    click(&mut backend, PASSWORD_EYE);
    click(&mut backend, PASSWORD_EYE);
    click(&mut backend, NAME_TEXT);
    engine.run(&mut backend, ());

    assert_eq!(
        backend.text_input_calls,
        vec![
            (true, TextInputPurpose::PasswordHidden),
            (true, TextInputPurpose::PasswordVisible),
            (true, TextInputPurpose::PasswordHidden),
            (true, TextInputPurpose::Text),
        ]
    );
    // On while hidden, off while revealed, on when hidden again, off in the name field.
    assert_eq!(backend.secure_input_calls, vec![true, false, true, false]);
    // Only the name field's caret is ever sent, and it is in the name field.
    assert!(!backend.text_input_rects.is_empty());
    assert!(backend.text_input_rects.iter().all(|r| r.y >= 50));
}

#[test]
fn the_input_method_kept_on_behaves_as_before() {
    let mut engine = sign_in(MaskedInputMethod::On);
    let mut backend = HeadlessBackend::new(size(300, 100));

    click(&mut backend, PASSWORD_TEXT);
    engine.run(&mut backend, ());

    assert_eq!(
        backend.text_input_calls,
        vec![(true, TextInputPurpose::Text)]
    );
    assert!(!backend.text_input_rects.is_empty());
    assert!(backend.secure_input_calls.is_empty());
}

#[test]
fn the_setting_is_a_property() {
    let mut field = TextField::new().password();
    let listed = |field: &TextField| {
        field
            .properties()
            .into_iter()
            .find(|p| p.name == "masked_input_method")
            .map(|p| p.value)
    };

    assert_eq!(listed(&field), Some(PropertyValue::Text("off".to_string())));
    assert!(
        field
            .set_property(
                "masked_input_method",
                &PropertyValue::Text("on".to_string())
            )
            .unwrap()
    );
    assert_eq!(field.get_masked_input_method(), MaskedInputMethod::On);
    assert_eq!(listed(&field), Some(PropertyValue::Text("on".to_string())));
    assert!(
        !field
            .set_property(
                "masked_input_method",
                &PropertyValue::Text("on".to_string())
            )
            .unwrap()
    );
    assert!(
        field
            .set_property(
                "masked_input_method",
                &PropertyValue::Text("sometimes".to_string())
            )
            .is_err()
    );
    assert!(
        field
            .set_property("masked_input_method", &PropertyValue::Bool(true))
            .is_err()
    );

    field.set_masked_input_method(MaskedInputMethod::Off);
    assert_eq!(field.text_input_purpose(), TextInputPurpose::PasswordHidden);
}

#[test]
fn the_setting_names_round_trip() {
    for setting in [MaskedInputMethod::Off, MaskedInputMethod::On] {
        assert_eq!(MaskedInputMethod::from_name(setting.name()), Some(setting));
    }

    assert_eq!(MaskedInputMethod::from_name("maybe"), None);
    assert_eq!(MaskedInputMethod::default(), MaskedInputMethod::Off);
}
