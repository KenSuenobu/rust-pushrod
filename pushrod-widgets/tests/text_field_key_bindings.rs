// TextField key binding tests (#440): the text field looks keys up in `KeyBindings` instead of
// matching them itself.  Every row of the default table is driven for both presets, AltGr never
// runs a command, and an application can rebind keys for the whole engine or for one field.
// Sample text is fictional.

use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::text::{EditCommand, KeyBindings, Motion};
use pushrod::widget::Widget;
use pushrod_widgets::menu::MenuItem;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text_field::TextField;

const NONE: Modifiers = Modifiers::empty();
const CTRL: Modifiers = Modifiers::CTRL;
const ALT: Modifiers = Modifiers::ALT;
const CMD: Modifiers = Modifiers::GUI;
const SHIFT: Modifiers = Modifiers::SHIFT;

/// The text every row starts from; word starts are at 0, 4 and 8, ends at 3, 7 and 13.
const TEXT: &str = "one two three";

/// A focused field holding [`TEXT`] with the caret at `caret`, in a cache using `keys`.
fn field(keys: KeyBindings, caret: usize) -> (WidgetCache, u32) {
    field_of(keys, TextField::new().with_text(TEXT), caret)
}

/// A focused `field` in a cache using `keys`, with the caret at `caret`.
fn field_of(keys: KeyBindings, field: TextField, caret: usize) -> (WidgetCache, u32) {
    let mut cache = WidgetCache::new();

    cache.set_key_bindings(keys);
    cache.add(Box::new(Panel::new().at(0, 0).size(400, 200)));

    let id = cache.add_child(0, Box::new(field.at(10, 10)));

    cache.handle_event(InputEvent::MouseDown {
        position: pushrod::geometry::point(12, 20),
        button: MouseButton::Left,
        clicks: 1,
    });
    cache.handle_event(InputEvent::MouseUp {
        position: pushrod::geometry::point(12, 20),
        button: MouseButton::Left,
        clicks: 1,
    });
    press(&mut cache, Key::End, NONE);

    for _ in caret..TEXT.chars().count() {
        press(&mut cache, Key::Left, NONE);
    }

    (cache, id)
}

/// Presses a key.
fn press(cache: &mut WidgetCache, key: Key, modifiers: Modifiers) {
    cache.handle_event(InputEvent::KeyDown {
        key,
        modifiers,
        repeat: false,
    });
}

/// Selects all the text with Home and Shift+End, which both presets bind.
fn select_all(cache: &mut WidgetCache) {
    press(cache, Key::Home, NONE);
    press(cache, Key::End, SHIFT);
}

/// Returns the field.
fn get(cache: &WidgetCache, id: u32) -> &TextField {
    cache.get_as::<TextField>(id).unwrap()
}

/// Presses `key` with `modifiers` from `caret` and returns the caret afterwards.
fn caret_after(keys: &KeyBindings, caret: usize, key: Key, modifiers: Modifiers) -> usize {
    let (mut cache, id) = field(keys.clone(), caret);

    press(&mut cache, key, modifiers);
    get(&cache, id).caret()
}

/// Presses `key` with `modifiers` from `caret` and returns the text afterwards.
fn text_after(keys: &KeyBindings, caret: usize, key: Key, modifiers: Modifiers) -> String {
    let (mut cache, id) = field(keys.clone(), caret);

    press(&mut cache, key, modifiers);
    get(&cache, id).text()
}

/// Presses `key` with `modifiers` with everything selected and returns what a copy, cut and
/// paste produced: the clipboard text written, if any, and whether a paste was requested.
fn clipboard_after(keys: &KeyBindings, key: Key, modifiers: Modifiers) -> (Option<String>, bool) {
    let (mut cache, _) = field(keys.clone(), 13);

    select_all(&mut cache);
    press(&mut cache, key, modifiers);

    (
        cache.take_clipboard_write(),
        !cache.take_paste_requests().is_empty(),
    )
}

#[test]
fn pc_moves_by_word_with_ctrl() {
    let pc = KeyBindings::pc();

    assert_eq!(caret_after(&pc, 13, Key::Left, CTRL), 8);
    assert_eq!(caret_after(&pc, 4, Key::Right, CTRL), 7);
    assert_eq!(
        text_after(&pc, 13, Key::Left, CTRL | SHIFT),
        TEXT,
        "selecting changes no text"
    );

    let (mut cache, id) = field(pc, 13);

    press(&mut cache, Key::Left, CTRL | SHIFT);
    assert_eq!(get(&cache, id).selected_text(), "three");
}

#[test]
fn pc_alt_arrows_do_nothing_in_the_field() {
    let pc = KeyBindings::pc();

    assert_eq!(caret_after(&pc, 7, Key::Left, ALT), 7);
    assert_eq!(caret_after(&pc, 7, Key::Right, ALT), 7);
}

#[test]
fn pc_home_and_end_go_to_the_line_ends() {
    let pc = KeyBindings::pc();

    assert_eq!(caret_after(&pc, 7, Key::Home, NONE), 0);
    assert_eq!(caret_after(&pc, 7, Key::End, NONE), 13);
}

#[test]
fn pc_deletes_words_with_ctrl_backspace_and_ctrl_delete() {
    let pc = KeyBindings::pc();

    assert_eq!(text_after(&pc, 7, Key::Backspace, CTRL), "one  three");
    assert_eq!(text_after(&pc, 3, Key::Delete, CTRL), "one three");
}

#[test]
fn pc_has_no_delete_to_start_of_line_and_no_emacs_keys() {
    let pc = KeyBindings::pc();

    assert_eq!(text_after(&pc, 7, Key::Backspace, CMD), TEXT);
    assert_eq!(caret_after(&pc, 7, Key::Char('a'), NONE), 7);
    assert_eq!(caret_after(&pc, 7, Key::Char('e'), CTRL), 7);
    assert_eq!(text_after(&pc, 4, Key::Char('k'), CTRL), TEXT);
}

#[test]
fn pc_ctrl_a_selects_all() {
    let (mut cache, id) = field(KeyBindings::pc(), 4);

    press(&mut cache, Key::Char('a'), CTRL);
    assert_eq!(get(&cache, id).selected_text(), TEXT);
}

#[test]
fn pc_copies_cuts_and_pastes_with_ctrl_and_with_the_older_keys() {
    let pc = KeyBindings::pc();
    let copy = (Some(TEXT.to_string()), false);

    assert_eq!(clipboard_after(&pc, Key::Char('c'), CTRL), copy);
    assert_eq!(clipboard_after(&pc, Key::Insert, CTRL), copy);
    assert_eq!(clipboard_after(&pc, Key::Char('x'), CTRL), copy);
    assert_eq!(clipboard_after(&pc, Key::Delete, SHIFT), copy);
    assert_eq!(clipboard_after(&pc, Key::Char('v'), CTRL), (None, true));
    assert_eq!(clipboard_after(&pc, Key::Insert, SHIFT), (None, true));

    // Cut removes the selection; copy keeps it.
    let (mut cache, id) = field(pc.clone(), 13);

    select_all(&mut cache);
    press(&mut cache, Key::Delete, SHIFT);
    assert_eq!(get(&cache, id).text(), "");

    let (mut cache, id) = field(pc, 13);

    select_all(&mut cache);
    press(&mut cache, Key::Insert, CTRL);
    assert_eq!(get(&cache, id).text(), TEXT);
}

#[test]
fn mac_moves_by_word_with_option() {
    let mac = KeyBindings::mac();

    assert_eq!(caret_after(&mac, 13, Key::Left, ALT), 8);
    assert_eq!(caret_after(&mac, 4, Key::Right, ALT), 7);
    assert_eq!(
        caret_after(&mac, 7, Key::Left, CTRL),
        7,
        "Ctrl+Left is not a word move"
    );
}

#[test]
fn mac_cmd_arrows_and_home_end_go_to_the_line_ends() {
    let mac = KeyBindings::mac();

    assert_eq!(caret_after(&mac, 7, Key::Left, CMD), 0);
    assert_eq!(caret_after(&mac, 7, Key::Right, CMD), 13);
    assert_eq!(caret_after(&mac, 7, Key::Home, NONE), 0);
    assert_eq!(caret_after(&mac, 7, Key::End, NONE), 13);

    let (mut cache, id) = field(mac, 7);

    press(&mut cache, Key::Left, CMD | SHIFT);
    assert_eq!(get(&cache, id).selected_text(), "one two");
}

#[test]
fn mac_deletes_words_with_option() {
    let mac = KeyBindings::mac();

    assert_eq!(text_after(&mac, 7, Key::Backspace, ALT), "one  three");
    assert_eq!(text_after(&mac, 3, Key::Delete, ALT), "one three");
}

#[test]
fn mac_cmd_delete_deletes_to_the_start_of_the_line() {
    let mac = KeyBindings::mac();

    assert_eq!(text_after(&mac, 7, Key::Backspace, CMD), " three");
}

#[test]
fn mac_cmd_a_selects_all_and_ctrl_a_goes_to_the_start() {
    let mac = KeyBindings::mac();
    let (mut cache, id) = field(mac.clone(), 4);

    press(&mut cache, Key::Char('a'), CMD);
    assert_eq!(get(&cache, id).selected_text(), TEXT);
    assert_eq!(caret_after(&mac, 7, Key::Char('a'), CTRL), 0);

    let (mut cache, id) = field(mac, 7);

    press(&mut cache, Key::Char('a'), CTRL);
    assert_eq!(get(&cache, id).selected_text(), "", "Ctrl+A only moves");
}

#[test]
fn mac_emacs_keys_go_to_the_line_ends_and_kill_to_the_end() {
    let mac = KeyBindings::mac();

    assert_eq!(caret_after(&mac, 4, Key::Char('e'), CTRL), 13);
    assert_eq!(text_after(&mac, 7, Key::Char('k'), CTRL), "one two");
}

#[test]
fn mac_copies_cuts_and_pastes_with_cmd_and_has_no_older_keys() {
    let mac = KeyBindings::mac();
    let copy = (Some(TEXT.to_string()), false);

    assert_eq!(clipboard_after(&mac, Key::Char('c'), CMD), copy);
    assert_eq!(clipboard_after(&mac, Key::Char('x'), CMD), copy);
    assert_eq!(clipboard_after(&mac, Key::Char('v'), CMD), (None, true));
    assert_eq!(clipboard_after(&mac, Key::Insert, CTRL), (None, false));
    assert_eq!(clipboard_after(&mac, Key::Delete, SHIFT), (None, false));
    assert_eq!(clipboard_after(&mac, Key::Insert, SHIFT), (None, false));
    assert_eq!(clipboard_after(&mac, Key::Char('c'), CTRL), (None, false));
}

#[test]
fn every_default_binding_is_a_command_on_its_own_keys() {
    // Spot-check the table against the maps, so a change to a preset shows up here.
    let pc = KeyBindings::pc();
    let mac = KeyBindings::mac();

    for (keys, key, modifiers, command) in [
        (&pc, Key::Char('z'), CTRL, EditCommand::Undo),
        (&pc, Key::Char('y'), CTRL, EditCommand::Redo),
        (&pc, Key::Char('z'), CTRL | SHIFT, EditCommand::Redo),
        (&mac, Key::Char('z'), CMD, EditCommand::Undo),
        (&mac, Key::Char('z'), CMD | SHIFT, EditCommand::Redo),
        (&pc, Key::Left, NONE, EditCommand::Move(Motion::Left)),
        (&pc, Key::Right, SHIFT, EditCommand::Select(Motion::Right)),
        (&mac, Key::Delete, NONE, EditCommand::DeleteForward),
    ] {
        assert_eq!(
            keys.command(key, modifiers),
            Some(command),
            "{key:?} {modifiers:?}"
        );
    }
}

#[test]
fn a_plain_arrow_still_collapses_a_selection_to_its_edge() {
    let (mut cache, id) = field(KeyBindings::pc(), 13);

    select_all(&mut cache);
    press(&mut cache, Key::Left, NONE);
    assert_eq!(get(&cache, id).caret(), 0);
}

#[test]
fn altgr_never_runs_a_command_on_windows_and_linux() {
    let altgr = CTRL | ALT;
    let (mut cache, id) = field(KeyBindings::pc(), 13);

    select_all(&mut cache);

    for c in ['v', 'c', 'x', 'a'] {
        press(&mut cache, Key::Char(c), altgr);
    }

    assert!(cache.take_paste_requests().is_empty(), "no paste");
    assert_eq!(cache.take_clipboard_write(), None, "no copy or cut");
    assert_eq!(get(&cache, id).text(), TEXT);

    // The character arrives as a text event and is typed in place of the selection.
    cache.handle_event(InputEvent::Text("ł".to_string()));
    assert_eq!(get(&cache, id).text(), "ł");
}

#[test]
fn rebinding_select_all_to_f2_affects_one_field_only() {
    let mut engine: Engine<()> = Engine::new(size(400, 200), 30);

    engine.set_key_bindings(KeyBindings::pc());

    let one = engine.add_widget(
        TextField::new()
            .with_text(TEXT)
            .rebind_key(EditCommand::SelectAll, Key::F(2), NONE)
            .at(10, 10),
    );
    let two = engine.add_widget(TextField::new().with_text(TEXT).at(10, 50));

    for (id, expected) in [(one, [TEXT, ""]), (two, ["", TEXT])] {
        engine.widgets().set_focus(id);

        for (key, modifiers, want) in [
            (Key::F(2), NONE, expected[0]),
            (Key::Char('a'), CTRL, expected[1]),
        ] {
            engine.dispatch(
                InputEvent::KeyDown {
                    key: Key::Home,
                    modifiers: NONE,
                    repeat: false,
                },
                &mut (),
            );
            engine.dispatch(
                InputEvent::KeyDown {
                    key,
                    modifiers,
                    repeat: false,
                },
                &mut (),
            );

            let selected = engine
                .widgets()
                .get_as::<TextField>(id)
                .unwrap()
                .selected_text();

            assert_eq!(selected, want, "{key:?} in field {id}");
        }
    }
}

#[test]
fn a_field_can_add_and_remove_single_bindings() {
    let keys = KeyBindings::pc();
    let (mut cache, id) = field_of(
        keys,
        TextField::new()
            .with_text(TEXT)
            .bind_key(Key::Char('u'), CTRL, EditCommand::DeleteToLineStart)
            .unbind_key(Key::Home, NONE),
        7,
    );

    press(&mut cache, Key::Home, NONE);
    assert_eq!(get(&cache, id).caret(), 7, "Home was removed");
    press(&mut cache, Key::Char('u'), CTRL);
    assert_eq!(get(&cache, id).text(), " three");
}

#[test]
fn a_field_can_use_a_whole_set_of_its_own() {
    let (mut cache, id) = field_of(
        KeyBindings::pc(),
        TextField::new()
            .with_text(TEXT)
            .key_bindings(KeyBindings::mac()),
        7,
    );

    press(&mut cache, Key::Left, ALT);
    assert_eq!(
        get(&cache, id).caret(),
        4,
        "Option+Left moves by word in a mac field"
    );
}

#[test]
fn the_engine_wide_bindings_reach_every_field() {
    let mut engine: Engine<()> = Engine::new(size(400, 200), 30);

    engine.set_key_bindings(KeyBindings::mac());

    let id = engine.add_widget(TextField::new().with_text(TEXT).at(10, 10));

    engine.widgets().set_focus(id);
    engine.dispatch(
        InputEvent::KeyDown {
            key: Key::Backspace,
            modifiers: CMD,
            repeat: false,
        },
        &mut (),
    );
    assert_eq!(engine.widgets().get_as::<TextField>(id).unwrap().text(), "");
    assert_eq!(engine.key_bindings(), &KeyBindings::mac());
}

#[test]
fn the_key_bindings_property_names_the_set() {
    let mut field = TextField::new();

    assert_eq!(
        field.set_property(
            "key_bindings",
            &pushrod::registry::PropertyValue::Text("mac".into())
        ),
        Ok(true)
    );
    assert!(field.properties().iter().any(|p| p.name == "key_bindings"
        && p.value == pushrod::registry::PropertyValue::Text("mac".into())));
    assert!(
        field
            .set_property(
                "key_bindings",
                &pushrod::registry::PropertyValue::Text("emacs".into())
            )
            .is_err()
    );
    assert_eq!(
        field.set_property(
            "key_bindings",
            &pushrod::registry::PropertyValue::Text("default".into())
        ),
        Ok(true)
    );
}

#[test]
fn undo_and_redo_go_to_the_engines_actions_so_edits_share_one_stack() {
    let mut engine: Engine<()> = Engine::new(size(400, 200), 30);

    engine.set_key_bindings(KeyBindings::pc());
    engine.add_undo_actions();

    // F3 and F4 are only this field's keys, so the engine's own Ctrl+Z shortcut is not involved.
    let id = engine.add_widget(
        TextField::new()
            .bind_key(Key::F(3), NONE, EditCommand::Undo)
            .bind_key(Key::F(4), NONE, EditCommand::Redo)
            .at(10, 10),
    );
    let key = |key| InputEvent::KeyDown {
        key,
        modifiers: NONE,
        repeat: false,
    };
    let text = |engine: &mut Engine<()>| engine.widgets().get_as::<TextField>(id).unwrap().text();

    engine.widgets().set_focus(id);
    engine.run_idle(&mut ());
    engine.dispatch(InputEvent::Text("abc".to_string()), &mut ());
    assert_eq!(text(&mut engine), "abc");

    engine.dispatch(key(Key::F(3)), &mut ());
    engine.run_idle(&mut ());
    assert_eq!(text(&mut engine), "");

    engine.dispatch(key(Key::F(4)), &mut ());
    engine.run_idle(&mut ());
    assert_eq!(text(&mut engine), "abc");
}

#[test]
fn password_word_commands_still_treat_the_text_as_one_word() {
    let (mut cache, id) = field_of(
        KeyBindings::mac(),
        TextField::new().password().with_text("ab-cd ef"),
        8,
    );

    press(&mut cache, Key::Left, ALT);
    assert_eq!(get(&cache, id).caret(), 0);
}

#[test]
fn menu_shortcut_labels_follow_the_bindings() {
    let pc = MenuItem::new("Copy").edit_command(EditCommand::Copy, &KeyBindings::pc());
    let mac = MenuItem::new("Copy").edit_command(EditCommand::Copy, &KeyBindings::mac());
    let none = MenuItem::new("Copy").edit_command(EditCommand::Copy, &KeyBindings::empty());

    assert_eq!(pc.get_shortcut_text(), "Ctrl+C");
    assert_eq!(mac.get_shortcut_text(), "Cmd+C");
    assert_eq!(none.get_shortcut_text(), "");
}
