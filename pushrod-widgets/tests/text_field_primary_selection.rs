// Primary selection tests (X11 and Wayland): a finished selection is offered, a middle click
// pastes it as one edit, masked fields offer nothing, and the setting turns it all off.  Input
// goes through a headless `Engine`, so no window is opened.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::text::KeyBindings;
use pushrod_widgets::text_field::TextField;

fn mouse(button: MouseButton, x: i32, down: bool, clicks: u8) -> InputEvent {
    let position = point(x, 20);

    if down {
        InputEvent::MouseDown {
            position,
            button,
            clicks,
        }
    } else {
        InputEvent::MouseUp {
            position,
            button,
            clicks,
        }
    }
}

fn key(key: Key, modifiers: Modifiers) -> InputEvent {
    InputEvent::KeyDown {
        key,
        modifiers,
        repeat: false,
    }
}

/// An engine with the field focused (clicked) and the primary selection set to `primary`.
fn setup(field: TextField, primary: Option<&str>) -> (Engine<()>, u32, HeadlessBackend) {
    let mut engine: Engine<()> = Engine::new(size(400, 200), 30);

    engine.set_key_bindings(KeyBindings::pc());
    engine.set_primary_selection(true);

    let id = engine.add_widget(field.at(10, 10));
    let mut backend = HeadlessBackend::new(size(400, 200));

    backend.primary_selection = primary.map(str::to_string);
    backend.push_event(mouse(MouseButton::Left, 12, true, 1));
    backend.push_event(mouse(MouseButton::Left, 12, false, 1));
    engine.run(&mut backend, ());
    (engine, id, backend)
}

fn text(engine: &mut Engine<()>, id: u32) -> String {
    engine
        .widgets()
        .get_as::<TextField>(id)
        .unwrap()
        .text()
        .to_string()
}

#[test]
fn select_all_and_shift_selection_offer_the_text() {
    let (mut engine, _, mut backend) = setup(TextField::new().with_text("Anytown"), None);

    backend.push_event(key(Key::Char('a'), Modifiers::CTRL));
    engine.run(&mut backend, ());
    assert_eq!(backend.primary_selection_writes, vec!["Anytown"]);

    backend.push_event(key(Key::Home, Modifiers::empty()));
    backend.push_event(key(Key::Right, Modifiers::SHIFT));
    backend.push_event(key(Key::Right, Modifiers::SHIFT));
    engine.run(&mut backend, ());
    assert_eq!(backend.primary_selection.as_deref(), Some("An"));
}

#[test]
fn a_drag_offers_once_on_release_not_on_every_move() {
    let (mut engine, _, mut backend) = setup(TextField::new().with_text("Anytown"), None);

    backend.push_event(mouse(MouseButton::Left, 12, true, 1));
    backend.push_event(InputEvent::MouseMove {
        position: point(30, 20),
    });
    backend.push_event(InputEvent::MouseMove {
        position: point(60, 20),
    });
    engine.run(&mut backend, ());
    assert!(backend.primary_selection_writes.is_empty());

    backend.push_event(mouse(MouseButton::Left, 60, false, 1));
    engine.run(&mut backend, ());
    assert_eq!(backend.primary_selection_writes.len(), 1);
    assert!(!backend.primary_selection_writes[0].is_empty());
}

#[test]
fn a_double_click_offers_the_word() {
    let (mut engine, _, mut backend) = setup(TextField::new().with_text("Anytown"), None);

    backend.push_event(mouse(MouseButton::Left, 14, true, 2));
    backend.push_event(mouse(MouseButton::Left, 14, false, 2));
    engine.run(&mut backend, ());
    assert_eq!(backend.primary_selection_writes, vec!["Anytown"]);
}

#[test]
fn a_middle_click_pastes_the_primary_selection_as_one_edit() {
    let (mut engine, id, mut backend) = setup(TextField::new().with_text("ab"), Some("Anytown"));

    assert_eq!(
        backend.primary_selection_reads, 0,
        "nothing read until a middle click"
    );
    backend.push_event(mouse(MouseButton::Middle, 12, true, 1));
    backend.push_event(mouse(MouseButton::Middle, 12, false, 1));
    engine.run(&mut backend, ());

    assert_eq!(backend.primary_selection_reads, 1);
    assert_eq!(text(&mut engine, id), "Anytownab");
    assert_eq!(backend.clipboard_reads, 0, "the clipboard is not touched");
}

#[test]
fn a_masked_field_offers_nothing_unless_masked_copy_is_set() {
    let (mut engine, _, mut backend) = setup(
        TextField::new().password().with_text("sample-pass"),
        Some("before"),
    );

    backend.push_event(key(Key::Char('a'), Modifiers::CTRL));
    engine.run(&mut backend, ());
    assert!(backend.primary_selection_writes.is_empty());
    assert_eq!(backend.primary_selection.as_deref(), Some("before"));

    let (mut engine, _, mut backend) = setup(
        TextField::new()
            .password()
            .masked_copy(true)
            .with_text("sample-pass"),
        None,
    );

    backend.push_event(key(Key::Char('a'), Modifiers::CTRL));
    engine.run(&mut backend, ());
    assert_eq!(backend.primary_selection_writes, vec!["sample-pass"]);
}

#[test]
fn with_the_setting_off_nothing_is_offered_and_a_middle_click_does_nothing() {
    let (mut engine, id, mut backend) = setup(TextField::new().with_text("ab"), Some("Anytown"));

    engine.set_primary_selection(false);
    backend.push_event(key(Key::Char('a'), Modifiers::CTRL));
    engine.run(&mut backend, ());
    let field = engine.widgets().get_as::<TextField>(id).unwrap();
    let (caret, selected) = (field.caret(), field.selected_text());

    backend.push_event(mouse(MouseButton::Middle, 12, true, 1));
    backend.push_event(mouse(MouseButton::Middle, 12, false, 1));
    engine.run(&mut backend, ());

    assert!(backend.primary_selection_writes.is_empty());
    assert_eq!(backend.primary_selection_reads, 0);
    assert_eq!(text(&mut engine, id), "ab");

    let field = engine.widgets().get_as::<TextField>(id).unwrap();

    assert_eq!(field.caret(), caret, "the caret does not move");
    assert_eq!(field.selected_text(), selected, "the selection is kept");
}
