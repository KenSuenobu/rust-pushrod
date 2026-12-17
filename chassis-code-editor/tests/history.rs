//! Tests for the undo history: typing groups, new steps, selection restore, and groups.

use std::time::{Duration, Instant};

use chassis_code_editor::{Command, EditKind, EditorState, Movement, Selection};

/// Types `word` one character at a time.
///
/// # Arguments
///
/// * `editor` - The editor.
/// * `word` - The characters to type.
fn type_word(editor: &mut EditorState, word: &str) {
    for letter in word.chars() {
        editor.execute(Command::Insert(letter.to_string()));
    }
}

#[test]
fn typing_a_word_undoes_as_one_step() {
    let mut editor = EditorState::from_text("");
    type_word(&mut editor, "hello");
    assert_eq!(editor.history().undo_len(), 1);

    assert!(!editor.undo().is_empty());
    assert_eq!(editor.document().text(), "");
    assert!(editor.undo().is_empty());

    editor.redo();
    assert_eq!(editor.document().text(), "hello");
    assert_eq!(editor.selection(), Selection::caret_at(5));
    assert!(editor.redo().is_empty());
}

#[test]
fn a_caret_move_starts_a_new_step() {
    let mut editor = EditorState::from_text("");
    type_word(&mut editor, "ab");
    editor.execute(Command::Move(Movement::CharLeft));
    editor.execute(Command::Move(Movement::CharRight));
    type_word(&mut editor, "cd");
    assert_eq!(editor.history().undo_len(), 2);

    editor.undo();
    assert_eq!(editor.document().text(), "ab");
}

#[test]
fn a_jump_with_set_selection_starts_a_new_step() {
    let mut editor = EditorState::from_text("");
    type_word(&mut editor, "ab");
    editor.set_selection(Selection::caret_at(2));
    type_word(&mut editor, "c");
    assert_eq!(editor.history().undo_len(), 2);
}

#[test]
fn deletion_new_line_and_paste_are_steps_of_their_own() {
    let mut editor = EditorState::from_text("");
    type_word(&mut editor, "ab");
    editor.execute(Command::DeleteBackward);
    editor.execute(Command::DeleteBackward);
    editor.execute(Command::Insert("\n".into()));
    editor.execute(Command::Insert("pasted text".into()));
    type_word(&mut editor, "xy");
    // Typing, two deletions, a new line, a paste, typing.
    assert_eq!(editor.history().undo_len(), 6);

    editor.undo();
    assert_eq!(editor.document().text(), "\npasted text");
    editor.undo();
    assert_eq!(editor.document().text(), "\n");
}

#[test]
fn typing_over_a_selection_is_its_own_step() {
    let mut editor = EditorState::from_text("one two");
    editor.set_selection(Selection::new(4, 7));
    type_word(&mut editor, "ab");
    // The replacement is one step; the next letter, typed at a caret, is another.
    assert_eq!(editor.history().undo_len(), 2);
}

#[test]
fn undo_restores_the_previous_selection() {
    let mut editor = EditorState::from_text("one two three");
    editor.set_selection(Selection::new(4, 7));
    editor.execute(Command::Insert("2".into()));
    assert_eq!(editor.document().text(), "one 2 three");

    editor.undo();
    assert_eq!(editor.document().text(), "one two three");
    assert_eq!(editor.selection(), Selection::new(4, 7));

    editor.redo();
    assert_eq!(editor.selection(), Selection::caret_at(5));
}

#[test]
fn a_new_edit_empties_the_redo_stack() {
    let mut editor = EditorState::from_text("");
    type_word(&mut editor, "ab");
    editor.undo();
    assert!(editor.history().can_redo());

    type_word(&mut editor, "c");
    assert!(!editor.history().can_redo());
    assert_eq!(editor.document().text(), "c");
}

#[test]
fn grouped_edits_undo_as_one_step() {
    let mut editor = EditorState::from_text("fn main() {}");
    editor.set_selection(Selection::caret_at(12));
    editor.grouped(|editor| {
        editor
            .apply(chassis_code_editor::Transaction::new().insert(12, "\nfn on_save() {}"))
            .unwrap();
        editor
            .apply(chassis_code_editor::Transaction::new().insert(0, "// generated\n"))
            .unwrap();
        type_word(editor, "x");
    });
    assert_eq!(editor.history().undo_len(), 1);

    editor.undo();
    assert_eq!(editor.document().text(), "fn main() {}");
    assert_eq!(editor.selection(), Selection::caret_at(12));

    editor.redo();
    assert_eq!(
        editor.document().text(),
        "// generated\nfn main() {}\nfn on_save() {}x"
    );
}

#[test]
fn programmatic_edits_outside_a_group_are_separate_steps() {
    let mut editor = EditorState::from_text("a");
    editor
        .apply(chassis_code_editor::Transaction::new().insert(1, "b"))
        .unwrap();
    editor
        .apply(chassis_code_editor::Transaction::new().insert(2, "c"))
        .unwrap();
    assert_eq!(editor.history().undo_len(), 2);
}

#[test]
fn a_pause_starts_a_new_step() {
    let mut editor = EditorState::from_text("");
    let start = Instant::now();
    let mut scratch = EditorState::from_text("");
    let first = scratch.execute(Command::Insert("a".into())).unwrap();
    let second = scratch.execute(Command::Insert("b".into())).unwrap();
    let third = scratch.execute(Command::Insert("c".into())).unwrap();

    let history = editor.history_mut();
    history.record_at(&first, EditKind::Typing, start);
    history.record_at(
        &second,
        EditKind::Typing,
        start + Duration::from_millis(500),
    );
    history.record_at(&third, EditKind::Typing, start + Duration::from_secs(5));
    assert_eq!(history.undo_len(), 2);
}

#[test]
fn the_history_keeps_at_most_its_limit() {
    let mut editor = EditorState::from_text("");
    editor.history_mut().set_limit(2);
    for _ in 0..5 {
        editor.execute(Command::Insert("\n".into()));
    }
    assert_eq!(editor.history().undo_len(), 2);
}
