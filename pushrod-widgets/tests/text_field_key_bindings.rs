// Text field key binding tests: every row of the default table (mockup 1.28) for both presets,
// the AltGr rule, per-field bindings, undo and redo through the engine, and menu labels.  Input
// goes through a `WidgetCache` or a headless `Engine`, so no window is opened.

use pushrod::backend::headless::RecordingPainter;
use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::text::{EditCommand, KeyBindings};
use pushrod::widget::Widget;
use pushrod_widgets::menu::{MenuItem, command_label};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text_field::TextField;

const NONE: Modifiers = Modifiers::empty();
const SHIFT: Modifiers = Modifiers::SHIFT;
const CTRL: Modifiers = Modifiers::CTRL;
const ALT: Modifiers = Modifiers::ALT;
const CMD: Modifiers = Modifiers::GUI;

/// The text every row starts from: 13 characters, three words.
const TEXT: &str = "one two three";

fn press(key: Key, modifiers: Modifiers) -> InputEvent {
    InputEvent::KeyDown {
        key,
        modifiers,
        repeat: false,
    }
}

fn click(cache: &mut WidgetCache, x: i32, y: i32) {
    for event in [
        InputEvent::MouseDown {
            position: point(x, y),
            button: MouseButton::Left,
            clicks: 1,
        },
        InputEvent::MouseUp {
            position: point(x, y),
            button: MouseButton::Left,
            clicks: 1,
        },
    ] {
        cache.handle_event(event);
    }
}

fn field(cache: &WidgetCache, id: u32) -> &TextField {
    cache.get_as::<TextField>(id).unwrap()
}

/// A cache with the application's `bindings` and one focused field holding [`TEXT`], the caret
/// at `caret` and `selected` characters before it selected.
fn setup(bindings: KeyBindings, caret: usize, selected: usize) -> (WidgetCache, u32) {
    let mut cache = WidgetCache::new();

    cache.set_key_bindings(bindings);
    cache.add(Box::new(Panel::new().at(0, 0).size(400, 200)));

    let id = cache.add_child(0, Box::new(TextField::new().with_text(TEXT).at(10, 10)));

    field(&cache, id).paint(&mut RecordingPainter::default());
    click(&mut cache, 12, 20);
    cache.handle_event(press(Key::Home, NONE));

    for _ in 0..caret {
        cache.handle_event(press(Key::Right, NONE));
    }

    for _ in 0..selected {
        cache.handle_event(press(Key::Left, SHIFT));
    }

    (cache, id)
}

/// What a key press did to a field.
#[derive(Debug, PartialEq)]
struct Outcome {
    text: String,
    caret: usize,
    selected: String,
    clipboard: Option<String>,
    pasted: bool,
    history: Vec<EditCommand>,
}

/// Presses a key in a field set up by [`setup`] and reports what happened.
fn outcome(
    bindings: KeyBindings,
    caret: usize,
    selected: usize,
    key: Key,
    modifiers: Modifiers,
) -> Outcome {
    let (mut cache, id) = setup(bindings, caret, selected);

    cache.handle_event(press(key, modifiers));

    let f = field(&cache, id);

    Outcome {
        text: f.text(),
        caret: f.caret(),
        selected: f.selected_text(),
        clipboard: cache.take_clipboard_write(),
        pasted: !cache.take_paste_requests().is_empty(),
        history: cache.take_history_requests(),
    }
}

/// The outcome of a key press that only moved the caret (and maybe selected).
fn moved(caret: usize, selected: &str) -> Outcome {
    Outcome {
        text: TEXT.to_string(),
        caret,
        selected: selected.to_string(),
        clipboard: None,
        pasted: false,
        history: Vec::new(),
    }
}

/// The outcome of a key press that changed the text.
fn edited(text: &str, caret: usize) -> Outcome {
    Outcome {
        text: text.to_string(),
        ..moved(caret, "")
    }
}

/// One row: the caret and selection before, the key press, and the outcome.
type Row = (usize, usize, Key, Modifiers, Outcome);

/// Runs rows against a preset.
fn check(name: &str, bindings: &KeyBindings, rows: Vec<Row>) {
    for (caret, selected, key, modifiers, expected) in rows {
        assert_eq!(
            outcome(bindings.clone(), caret, selected, key, modifiers),
            expected,
            "{name}: {key:?} with {modifiers:?} from caret {caret}, {selected} selected"
        );
    }
}

#[test]
fn the_pc_preset_drives_every_row_of_the_table() {
    let copied = |cut: bool| Outcome {
        clipboard: Some("two".to_string()),
        ..if cut {
            edited("one  three", 4)
        } else {
            moved(4, "two")
        }
    };
    let pasted = Outcome {
        pasted: true,
        ..moved(7, "")
    };
    let history = |command| Outcome {
        history: vec![command],
        ..moved(7, "")
    };

    check(
        "pc",
        &KeyBindings::pc(),
        vec![
            // Move by word.
            (13, 0, Key::Left, CTRL, moved(8, "")),
            (0, 0, Key::Right, CTRL, moved(3, "")),
            (13, 0, Key::Left, CTRL | SHIFT, moved(8, "three")),
            // Start / end of line.
            (7, 0, Key::Home, NONE, moved(0, "")),
            (7, 0, Key::End, NONE, moved(13, "")),
            (7, 0, Key::Home, SHIFT, moved(0, "one two")),
            // Delete word.
            (13, 0, Key::Backspace, CTRL, edited("one two ", 8)),
            (0, 0, Key::Delete, CTRL, edited(" two three", 0)),
            // Delete to start of line: none.
            (7, 0, Key::Backspace, CMD, moved(7, "")),
            // Select all.
            (7, 0, Key::Char('a'), CTRL, moved(13, TEXT)),
            // Copy / cut / paste, and the older keys.
            (7, 3, Key::Char('c'), CTRL, copied(false)),
            (7, 3, Key::Char('x'), CTRL, copied(true)),
            (7, 0, Key::Char('v'), CTRL, pasted),
            (7, 3, Key::Insert, CTRL, copied(false)),
            (7, 3, Key::Delete, SHIFT, copied(true)),
            (
                7,
                0,
                Key::Insert,
                SHIFT,
                Outcome {
                    pasted: true,
                    ..moved(7, "")
                },
            ),
            // Undo / redo.
            (7, 0, Key::Char('z'), CTRL, history(EditCommand::Undo)),
            (7, 0, Key::Char('y'), CTRL, history(EditCommand::Redo)),
            (
                7,
                0,
                Key::Char('z'),
                CTRL | SHIFT,
                history(EditCommand::Redo),
            ),
            // Emacs keys: none.
            (7, 0, Key::Char('e'), CTRL, moved(7, "")),
            (7, 0, Key::Char('k'), CTRL, moved(7, "")),
            // Option (Alt) and Cmd arrows are not PC conventions.
            (7, 0, Key::Left, ALT, moved(7, "")),
            (7, 0, Key::Right, ALT, moved(7, "")),
            (7, 0, Key::Left, CMD, moved(7, "")),
            (7, 0, Key::Char('a'), CMD, moved(7, "")),
        ],
    );
}

#[test]
fn the_mac_preset_drives_every_row_of_the_table() {
    let copied = |cut: bool| Outcome {
        clipboard: Some("two".to_string()),
        ..if cut {
            edited("one  three", 4)
        } else {
            moved(4, "two")
        }
    };
    let history = |command| Outcome {
        history: vec![command],
        ..moved(7, "")
    };

    check(
        "mac",
        &KeyBindings::mac(),
        vec![
            // Move by word.
            (13, 0, Key::Left, ALT, moved(8, "")),
            (0, 0, Key::Right, ALT, moved(3, "")),
            (13, 0, Key::Left, ALT | SHIFT, moved(8, "three")),
            // Start / end of line.
            (7, 0, Key::Left, CMD, moved(0, "")),
            (7, 0, Key::Right, CMD, moved(13, "")),
            (7, 0, Key::Home, NONE, moved(0, "")),
            (7, 0, Key::End, NONE, moved(13, "")),
            (7, 0, Key::Right, CMD | SHIFT, moved(13, " three")),
            // Delete word: Option+Delete and Fn+Option+Delete.
            (13, 0, Key::Backspace, ALT, edited("one two ", 8)),
            (0, 0, Key::Delete, ALT, edited(" two three", 0)),
            // Delete to start of line.
            (7, 0, Key::Backspace, CMD, edited(" three", 0)),
            // Select all.
            (7, 0, Key::Char('a'), CMD, moved(13, TEXT)),
            // Copy / cut / paste.
            (7, 3, Key::Char('c'), CMD, copied(false)),
            (7, 3, Key::Char('x'), CMD, copied(true)),
            (
                7,
                0,
                Key::Char('v'),
                CMD,
                Outcome {
                    pasted: true,
                    ..moved(7, "")
                },
            ),
            // The older keys: none.
            (7, 3, Key::Insert, CTRL, moved(4, "two")),
            (7, 0, Key::Insert, SHIFT, moved(7, "")),
            // Undo / redo.
            (7, 0, Key::Char('z'), CMD, history(EditCommand::Undo)),
            (
                7,
                0,
                Key::Char('z'),
                CMD | SHIFT,
                history(EditCommand::Redo),
            ),
            // Emacs keys.
            (7, 0, Key::Char('a'), CTRL, moved(0, "")),
            (7, 0, Key::Char('e'), CTRL, moved(13, "")),
            (7, 0, Key::Char('k'), CTRL, edited("one two", 7)),
            // Ctrl arrows are not macOS conventions.
            (7, 0, Key::Left, CTRL, moved(7, "")),
            (7, 0, Key::Char('c'), CTRL, moved(7, "")),
        ],
    );
}

#[test]
fn with_a_selection_every_delete_command_deletes_the_selection() {
    for (bindings, key, modifiers) in [
        (KeyBindings::pc(), Key::Backspace, CTRL),
        (KeyBindings::mac(), Key::Backspace, CMD),
        (KeyBindings::mac(), Key::Char('k'), CTRL),
    ] {
        assert_eq!(
            outcome(bindings, 7, 3, key, modifiers),
            edited("one  three", 4),
            "{key:?} with {modifiers:?}"
        );
    }
}

#[test]
fn altgr_types_the_character_and_never_pastes() {
    let (mut cache, id) = setup(KeyBindings::pc(), 13, 0);

    // AltGr+V on a Polish layout: the key arrives as Ctrl+Alt+V, then the character as text.
    cache.handle_event(press(Key::Char('v'), CTRL | ALT));
    cache.handle_event(InputEvent::Text("\u{17c}".to_string()));

    assert_eq!(field(&cache, id).text(), "one two three\u{17c}");
    assert!(cache.take_paste_requests().is_empty());

    // AltGr+C copies nothing either.
    cache.handle_event(press(Key::Char('a'), CTRL));
    cache.handle_event(press(Key::Char('c'), CTRL | ALT));
    assert_eq!(cache.take_clipboard_write(), None);
}

#[test]
fn a_field_can_rebind_select_all_without_affecting_others() {
    let mut cache = WidgetCache::new();

    cache.set_key_bindings(KeyBindings::pc());
    cache.add(Box::new(Panel::new().at(0, 0).size(400, 200)));

    let custom = cache.add_child(
        0,
        Box::new(
            TextField::new()
                .with_text("Jane Doe")
                .bind_key(Key::F(2), NONE, EditCommand::SelectAll)
                .unbind_key(Key::Char('a'), CTRL)
                .at(10, 10),
        ),
    );
    let plain = cache.add_child(
        0,
        Box::new(TextField::new().with_text("Anytown").at(10, 50)),
    );

    cache.set_focus(custom);
    cache.handle_event(press(Key::F(2), NONE));
    assert_eq!(field(&cache, custom).selected_text(), "Jane Doe");

    cache.handle_event(press(Key::End, NONE));
    cache.handle_event(press(Key::Char('a'), CTRL));
    assert_eq!(
        field(&cache, custom).selected_text(),
        "",
        "Ctrl+A was moved to F2 here"
    );

    cache.set_focus(plain);
    cache.handle_event(press(Key::F(2), NONE));
    assert_eq!(field(&cache, plain).selected_text(), "");
    cache.handle_event(press(Key::Char('a'), CTRL));
    assert_eq!(field(&cache, plain).selected_text(), "Anytown");
}

#[test]
fn a_fields_own_bindings_replace_the_applications() {
    let mut cache = WidgetCache::new();

    cache.set_key_bindings(KeyBindings::pc());
    cache.add(Box::new(Panel::new().at(0, 0).size(400, 200)));

    let id = cache.add_child(
        0,
        Box::new(
            TextField::new()
                .with_text(TEXT)
                .key_bindings(KeyBindings::mac())
                .at(10, 10),
        ),
    );

    cache.set_focus(id);
    cache.handle_event(press(Key::End, NONE));
    cache.handle_event(press(Key::Left, CTRL));
    assert_eq!(field(&cache, id).caret(), 13, "Ctrl+Left is not a Mac key");
    cache.handle_event(press(Key::Left, ALT));
    assert_eq!(field(&cache, id).caret(), 8);
    assert_eq!(
        field(&cache, id).get_key_bindings(),
        Some(&KeyBindings::mac())
    );
}

#[test]
fn the_application_bindings_can_change_single_keys() {
    let mut cache = WidgetCache::new();

    cache.set_key_bindings(KeyBindings::pc());
    cache.key_bindings_mut().unbind(Key::Left, CTRL);
    cache
        .key_bindings_mut()
        .bind(Key::Left, ALT, EditCommand::MoveWordLeft);
    cache.add(Box::new(Panel::new().at(0, 0).size(400, 200)));

    let id = cache.add_child(0, Box::new(TextField::new().with_text(TEXT).at(10, 10)));

    cache.set_focus(id);
    cache.handle_event(press(Key::End, NONE));
    cache.handle_event(press(Key::Left, CTRL));
    assert_eq!(field(&cache, id).caret(), 13);
    cache.handle_event(press(Key::Left, ALT));
    assert_eq!(field(&cache, id).caret(), 8);
}

#[test]
fn key_bindings_is_a_property() {
    let mut f = TextField::new();
    let value = |f: &TextField| {
        f.properties()
            .into_iter()
            .find(|p| p.name == "key_bindings")
            .map(|p| p.value)
    };

    assert_eq!(
        value(&f),
        Some(PropertyValue::Text("application".to_string()))
    );
    assert!(
        f.set_property("key_bindings", &PropertyValue::Text("mac".to_string()))
            .unwrap()
    );
    assert_eq!(f.get_key_bindings(), Some(&KeyBindings::mac()));
    assert_eq!(value(&f), Some(PropertyValue::Text("mac".to_string())));
    f.set_property("key_bindings", &PropertyValue::Text("pc".to_string()))
        .unwrap();
    assert_eq!(value(&f), Some(PropertyValue::Text("pc".to_string())));
    f.set_key_bindings(Some(KeyBindings::empty()));
    assert_eq!(value(&f), Some(PropertyValue::Text("custom".to_string())));
    f.set_property(
        "key_bindings",
        &PropertyValue::Text("application".to_string()),
    )
    .unwrap();
    assert_eq!(f.get_key_bindings(), None);
    assert!(
        f.set_property("key_bindings", &PropertyValue::Text("emacs".to_string()))
            .is_err()
    );
}

/// An engine with `bindings` and a focused field, and the field's ID.
fn engine_with(bindings: KeyBindings, field: TextField) -> (Engine<()>, u32) {
    let mut engine: Engine<()> = Engine::new(size(300, 200), 30);

    engine.set_key_bindings(bindings);

    let id = engine.add_widget(field.at(10, 10).size(200, 26));

    engine.widgets().set_focus(id);
    engine.run_idle(&mut ());
    (engine, id)
}

fn text_of(engine: &mut Engine<()>, id: u32) -> String {
    engine.widgets().get_as::<TextField>(id).unwrap().text()
}

#[test]
fn undo_and_redo_keys_use_the_engines_one_stack() {
    // No Undo and Redo actions: the field's request undoes directly.
    let (mut engine, id) = engine_with(KeyBindings::pc(), TextField::new());

    engine.dispatch(InputEvent::Text("Jane".to_string()), &mut ());
    assert_eq!(text_of(&mut engine, id), "Jane");

    engine.dispatch(press(Key::Char('z'), CTRL), &mut ());
    assert_eq!(text_of(&mut engine, id), "");
    engine.dispatch(press(Key::Char('z'), CTRL | SHIFT), &mut ());
    assert_eq!(text_of(&mut engine, id), "Jane");
    engine.dispatch(press(Key::Char('z'), CTRL), &mut ());
    engine.dispatch(press(Key::Char('y'), CTRL), &mut ());
    assert_eq!(text_of(&mut engine, id), "Jane");
}

#[test]
fn a_rebound_undo_key_triggers_the_undo_action() {
    let (mut engine, id) = engine_with(
        KeyBindings::mac(),
        TextField::new().bind_key(Key::F(5), NONE, EditCommand::Undo),
    );
    let (undo, _) = engine.add_undo_actions();
    let fired = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen = fired.clone();

    engine.on_action(undo, move |_, _| seen.set(seen.get() + 1));
    engine.dispatch(InputEvent::Text("Anytown".to_string()), &mut ());
    engine.dispatch(press(Key::F(5), NONE), &mut ());

    assert_eq!(text_of(&mut engine, id), "");
    assert_eq!(fired.get(), 1, "the Undo action ran, not a second stack");
}

#[test]
fn undo_action_shortcuts_and_menu_labels_follow_the_bindings() {
    let mut engine: Engine<()> = Engine::new(size(100, 100), 30);

    engine.set_key_bindings(KeyBindings::mac());

    let (undo, redo) = engine.add_undo_actions();
    let label = |engine: &Engine<()>, id| {
        MenuItem::from_action(engine.action(id).unwrap())
            .get_shortcut_text()
            .to_string()
    };

    assert_eq!(label(&engine, undo), "Cmd+Z");
    assert_eq!(label(&engine, redo), "Shift+Cmd+Z");

    engine.set_key_bindings(KeyBindings::pc());
    assert_eq!(label(&engine, undo), "Ctrl+Z");
    assert_eq!(label(&engine, redo), "Ctrl+Y");

    engine.bind_key(Key::F(9), NONE, EditCommand::Copy);
    assert_eq!(engine.unbind_key(Key::F(9), NONE), Some(EditCommand::Copy));
    assert_eq!(
        command_label(engine.key_bindings(), EditCommand::SelectAll),
        "Ctrl+A"
    );
}
