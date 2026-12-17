//! Tests for `EditorState` commands: typing, deleting, moving, and selecting, with multi-byte
//! text.

use chassis_code_editor::{Command, EditorState, Movement, Selection, Transaction};

/// Creates an editor on `text` with the caret at `caret`.
///
/// # Arguments
///
/// * `text` - The text.
/// * `caret` - The caret's byte offset.
///
/// # Returns
///
/// The editor.
fn editor(text: &str, caret: usize) -> EditorState {
    let mut editor = EditorState::from_text(text);
    editor.set_selection(Selection::caret_at(caret));
    editor
}

/// Runs `Move(movement)` and returns the caret.
///
/// # Arguments
///
/// * `editor` - The editor.
/// * `movement` - The movement.
///
/// # Returns
///
/// The caret's byte offset afterwards.
fn step(editor: &mut EditorState, movement: Movement) -> usize {
    assert_eq!(editor.execute(Command::Move(movement)), None);
    editor.selection().caret()
}

#[test]
fn typing_inserts_at_the_caret() {
    let mut editor = editor("ab", 1);
    let edit = editor.execute(Command::Insert("日".into())).unwrap();
    assert_eq!(editor.document().text(), "a日b");
    assert_eq!(editor.selection(), Selection::caret_at(4));
    assert_eq!(edit.selection_before, Selection::caret_at(1));
    assert_eq!(edit.selection_after, Selection::caret_at(4));
    assert_eq!(edit.transaction, Transaction::new().insert(1, "日"));
}

#[test]
fn typing_replaces_the_selection() {
    let mut editor = EditorState::from_text("one two");
    editor.set_selection(Selection::new(7, 4));
    editor.execute(Command::Insert("üç".into()));
    assert_eq!(editor.document().text(), "one üç");
    assert_eq!(editor.selection(), Selection::caret_at(8));
}

#[test]
fn empty_insert_with_no_selection_does_nothing() {
    let mut editor = editor("ab", 1);
    assert_eq!(editor.execute(Command::Insert(String::new())), None);
}

#[test]
fn delete_backward_removes_one_grapheme() {
    let mut editor = editor("ae\u{301}🦀", 8);
    editor.execute(Command::DeleteBackward).unwrap();
    assert_eq!(editor.document().text(), "ae\u{301}");
    editor.execute(Command::DeleteBackward).unwrap();
    assert_eq!(editor.document().text(), "a");
    editor.execute(Command::DeleteBackward).unwrap();
    assert_eq!(editor.document().text(), "");
    assert_eq!(editor.execute(Command::DeleteBackward), None);
}

#[test]
fn delete_backward_joins_lines_across_crlf() {
    let mut editor = editor("a\r\nb", 3);
    editor.execute(Command::DeleteBackward).unwrap();
    assert_eq!(editor.document().text(), "ab");
    assert_eq!(editor.selection().caret(), 1);
}

#[test]
fn delete_forward_removes_one_grapheme_or_line_ending() {
    let mut editor = editor("ñ\nx", 0);
    editor.execute(Command::DeleteForward).unwrap();
    assert_eq!(editor.document().text(), "\nx");
    editor.execute(Command::DeleteForward).unwrap();
    assert_eq!(editor.document().text(), "x");
    editor.execute(Command::Move(Movement::DocumentEnd));
    assert_eq!(editor.execute(Command::DeleteForward), None);
}

#[test]
fn delete_removes_the_selection() {
    let mut editor = EditorState::from_text("añb");
    editor.set_selection(Selection::new(1, 3));
    let edit = editor.execute(Command::DeleteForward).unwrap();
    assert_eq!(editor.document().text(), "ab");
    assert_eq!(editor.selection(), Selection::caret_at(1));
    assert_eq!(edit.inverse, Transaction::new().insert(1, "ñ"));

    editor.set_selection(Selection::new(2, 0));
    editor.execute(Command::DeleteBackward).unwrap();
    assert_eq!(editor.document().text(), "");
}

#[test]
fn moving_by_character_over_multibyte_text() {
    let mut editor = editor("añ\n🦀", 0);
    assert_eq!(step(&mut editor, Movement::CharRight), 1);
    assert_eq!(step(&mut editor, Movement::CharRight), 3);
    assert_eq!(step(&mut editor, Movement::CharRight), 4);
    assert_eq!(step(&mut editor, Movement::CharRight), 8);
    assert_eq!(step(&mut editor, Movement::CharRight), 8);
    assert_eq!(step(&mut editor, Movement::CharLeft), 4);
    assert_eq!(step(&mut editor, Movement::CharLeft), 3);
    assert_eq!(step(&mut editor, Movement::CharLeft), 1);
    assert_eq!(step(&mut editor, Movement::CharLeft), 0);
    assert_eq!(step(&mut editor, Movement::CharLeft), 0);
}

#[test]
fn moving_collapses_a_selection_to_its_side() {
    let mut editor = EditorState::from_text("abcdef");
    editor.set_selection(Selection::new(1, 4));
    assert_eq!(step(&mut editor, Movement::CharLeft), 1);
    editor.set_selection(Selection::new(4, 1));
    assert_eq!(step(&mut editor, Movement::CharRight), 4);
}

#[test]
fn moving_by_word() {
    let text = "let größe = foo(bar);";
    let mut editor = editor(text, 0);
    let stops: Vec<usize> = (0..7)
        .map(|_| step(&mut editor, Movement::WordRight))
        .collect();
    // let | größe | = | foo | ( | bar | );
    assert_eq!(stops, vec![3, 11, 13, 17, 18, 21, 23]);
    let back: Vec<usize> = (0..7)
        .map(|_| step(&mut editor, Movement::WordLeft))
        .collect();
    assert_eq!(back, vec![21, 18, 17, 14, 12, 4, 0]);
}

#[test]
fn moving_by_word_crosses_lines() {
    let mut editor = editor("ab  \n  cd", 2);
    assert_eq!(
        step(&mut editor, Movement::WordRight),
        4,
        "spaces to the line end"
    );
    assert_eq!(
        step(&mut editor, Movement::WordRight),
        5,
        "the next line's start"
    );
    assert_eq!(step(&mut editor, Movement::WordRight), 9);
    assert_eq!(step(&mut editor, Movement::WordLeft), 7);
    assert_eq!(step(&mut editor, Movement::WordLeft), 5);
    assert_eq!(step(&mut editor, Movement::WordLeft), 4);
    assert_eq!(step(&mut editor, Movement::WordLeft), 0);
}

#[test]
fn moving_up_and_down_keeps_the_preferred_column() {
    // Columns count graphemes, so "日本語" and "abc" line up.
    let mut editor = editor("日本語x\nab\nabcde", 9);
    assert_eq!(
        step(&mut editor, Movement::LineDown),
        13,
        "end of the short line"
    );
    assert_eq!(editor.selection().preferred_column(), Some(3));
    assert_eq!(
        step(&mut editor, Movement::LineDown),
        17,
        "back to column 3"
    );
    assert_eq!(step(&mut editor, Movement::LineUp), 13);
    assert_eq!(step(&mut editor, Movement::LineUp), 9);
    assert_eq!(
        step(&mut editor, Movement::LineUp),
        0,
        "first line: document start"
    );
    assert_eq!(editor.selection().preferred_column(), Some(3));
    editor.execute(Command::Move(Movement::CharRight));
    assert_eq!(editor.selection().preferred_column(), None);
}

#[test]
fn moving_down_from_the_last_line_goes_to_the_end() {
    let mut editor = editor("ab\ncd", 3);
    assert_eq!(step(&mut editor, Movement::LineDown), 5);
}

#[test]
fn moving_to_line_and_document_ends() {
    let mut editor = editor("ab\r\nçd\nef", 6);
    assert_eq!(step(&mut editor, Movement::LineStart), 4);
    assert_eq!(step(&mut editor, Movement::LineEnd), 7);
    assert_eq!(step(&mut editor, Movement::DocumentEnd), 10);
    assert_eq!(step(&mut editor, Movement::DocumentStart), 0);
    assert_eq!(step(&mut editor, Movement::LineEnd), 2, "before the \\r\\n");
}

#[test]
fn moving_by_page() {
    let text: String = (0..50).map(|n| format!("line {n:02}\n")).collect();
    let mut editor = editor(&text, 2);
    editor.set_page_lines(10);
    let caret = step(&mut editor, Movement::PageDown);
    assert_eq!(editor.document().position(caret).line, 10);
    assert_eq!(editor.document().position(caret).column, 2);
    let caret = step(&mut editor, Movement::PageUp);
    assert_eq!(caret, 2);
    assert_eq!(step(&mut editor, Movement::PageUp), 0);
    editor.set_page_lines(0);
    assert_eq!(editor.page_lines(), 1);
    editor.set_page_lines(1000);
    let end = editor.document().len();
    assert_eq!(step(&mut editor, Movement::PageDown), end);
}

#[test]
fn selecting_keeps_the_anchor() {
    let mut editor = editor("héllo wörld", 0);
    editor.execute(Command::Select(Movement::WordRight));
    assert_eq!(editor.selection(), Selection::new(0, 6));
    assert_eq!(editor.selected_text(), "héllo");
    editor.execute(Command::Select(Movement::CharRight));
    editor.execute(Command::Select(Movement::WordRight));
    assert_eq!(editor.selected_text(), "héllo wörld");
    editor.execute(Command::Select(Movement::CharLeft));
    assert_eq!(editor.selected_text(), "héllo wörl");
    editor.execute(Command::Select(Movement::LineStart));
    assert!(editor.selection().is_empty());
    editor.execute(Command::Select(Movement::DocumentEnd));
    assert_eq!(editor.selection(), Selection::new(0, 13));
}

#[test]
fn select_all_and_vertical_select() {
    let mut editor = editor("ab\ncd\nef", 1);
    editor.execute(Command::Select(Movement::LineDown));
    assert_eq!(editor.selection().range(), 1..4);
    assert_eq!(editor.selection().preferred_column(), Some(1));
    editor.execute(Command::Select(Movement::PageDown));
    assert_eq!(editor.selection().range(), 1..7);
    editor.execute(Command::SelectAll);
    assert_eq!(editor.selected_text(), "ab\ncd\nef");
}

#[test]
fn programmatic_edits_move_the_selection_with_the_text() {
    let mut editor = EditorState::from_text("fn a() {}\n");
    editor.set_selection(Selection::new(3, 4));
    let edit = editor
        .apply(Transaction::new().insert(0, "// généré\n"))
        .unwrap();
    assert_eq!(editor.selection(), Selection::new(16, 17));
    assert_eq!(editor.selected_text(), "a");
    assert_eq!(edit.selection_before, Selection::new(3, 4));
    assert_eq!(edit.selection_after, Selection::new(16, 17));

    let error = editor.apply(Transaction::new().delete(0..99)).unwrap_err();
    assert!(error.to_string().contains("past the end"));
    assert_eq!(editor.selected_text(), "a");
}

#[test]
fn set_selection_clamps_into_the_document() {
    let mut editor = EditorState::from_text("ñ");
    editor.set_selection(Selection::new(1, 99));
    assert_eq!(editor.selection(), Selection::new(0, 2));
}

#[test]
fn undoing_every_edit_restores_the_text() {
    let original = "fn main() {\n    println!(\"héllo\");\n}\n";
    let mut editor = EditorState::from_text(original);
    let mut inverses = Vec::new();
    let commands = [
        Command::Move(Movement::LineDown),
        Command::Move(Movement::LineEnd),
        Command::Insert("\n    let ü = 1;".into()),
        Command::Select(Movement::WordLeft),
        Command::DeleteBackward,
        Command::Move(Movement::DocumentStart),
        Command::DeleteForward,
        Command::SelectAll,
        Command::Insert("🦀".into()),
    ];
    for command in commands {
        if let Some(edit) = editor.execute(command) {
            inverses.push(edit.inverse);
        }
    }
    assert_eq!(editor.document().text(), "🦀");
    for inverse in inverses.into_iter().rev() {
        editor.apply(inverse).unwrap();
    }
    assert_eq!(editor.document().text(), original);
}

#[test]
fn home_toggles_between_the_first_non_blank_and_column_zero() {
    let mut editor = editor("x\n    let name = 1;", 12);
    let start = editor.document().line_start(1);

    editor.execute(Command::Move(Movement::Home));
    assert_eq!(editor.selection().caret(), start + 4);
    editor.execute(Command::Move(Movement::Home));
    assert_eq!(editor.selection().caret(), start);
    editor.execute(Command::Move(Movement::Home));
    assert_eq!(editor.selection().caret(), start + 4);

    // With Shift it selects up to the first non-blank.
    editor.set_selection(Selection::caret_at(start + 8));
    editor.execute(Command::Select(Movement::Home));
    assert_eq!(editor.selected_text(), "let ");
}

#[test]
fn delete_to_removes_a_word_or_the_selection() {
    let mut editor = editor("let user_name = 1;", 13);

    let edit = editor
        .execute(Command::DeleteTo(Movement::WordLeft))
        .unwrap();
    assert_eq!(editor.document().text(), "let  = 1;");
    assert_eq!(edit.transaction.changes()[0].range, 4..13);

    editor.execute(Command::DeleteTo(Movement::LineEnd));
    assert_eq!(editor.document().text(), "let ");

    // Nothing to delete at the end.
    assert!(
        editor
            .execute(Command::DeleteTo(Movement::WordRight))
            .is_none()
    );
}

#[test]
fn tab_inserts_an_indent_and_indents_selected_lines() {
    let mut editor = editor("a\nb\n\nc", 0);

    editor.execute(Command::Indent("    ".into()));
    assert_eq!(editor.document().text(), "    a\nb\n\nc");
    assert_eq!(editor.selection(), Selection::caret_at(4));

    // From line 0 to the start of line 3: lines 0 to 2 are indented, the blank one is not.
    let end = editor.document().line_start(3);
    editor.set_selection(Selection::new(4, end));
    let edit = editor.execute(Command::Indent("  ".into())).unwrap();

    assert_eq!(editor.document().text(), "      a\n  b\n\nc");
    assert_eq!(edit.transaction.changes().len(), 2);
    assert_eq!(editor.selected_text(), "a\n  b\n\n");
}

#[test]
fn shift_tab_outdents_spaces_or_one_tab() {
    let mut editor = EditorState::from_text("      a\n\tb\nc");
    editor.execute(Command::SelectAll);

    editor.execute(Command::Outdent(4));
    assert_eq!(editor.document().text(), "  a\nb\nc");
    editor.execute(Command::Outdent(4));
    assert_eq!(editor.document().text(), "a\nb\nc");
    assert!(editor.execute(Command::Outdent(4)).is_none());
    assert_eq!(editor.selected_text(), "a\nb\nc");
}

#[test]
fn a_double_click_selects_a_word_and_a_triple_click_a_line() {
    let mut editor = EditorState::from_text("let name = ui.text(größe);\nnext");

    editor.execute(Command::SelectWordAt(5));
    assert_eq!(editor.selected_text(), "name");

    editor.execute(Command::SelectWordAt(21));
    assert_eq!(editor.selected_text(), "größe");

    // Punctuation runs and spaces are words of their own.
    editor.execute(Command::SelectWordAt(9));
    assert_eq!(editor.selected_text(), "=");

    // At the end of a line, the word before it.
    let end = editor.document().len();
    editor.execute(Command::SelectWordAt(end));
    assert_eq!(editor.selected_text(), "next");

    editor.execute(Command::SelectLineAt(3));
    assert_eq!(editor.selected_text(), "let name = ui.text(größe);\n");
    editor.execute(Command::SelectLineAt(end));
    assert_eq!(editor.selected_text(), "next");
}

#[test]
fn a_double_click_on_an_empty_line_selects_nothing() {
    let mut editor = EditorState::from_text("a\n\nb");

    editor.execute(Command::SelectWordAt(2));
    assert!(editor.selection().is_empty());
    assert_eq!(editor.selection().caret(), 2);
}
