//! A 100,000-line file opens and edits without noticeable delay.
//!
//! The limits are generous (the test also runs unoptimized and under load in CI); a rope keeps
//! each operation in microseconds, while copying the whole text per keystroke would take far
//! longer than these limits over a thousand edits.

use std::time::{Duration, Instant};

use chassis_code_editor::{Command, EditorState, Movement, Selection, Transaction};

/// The number of lines in the test file.
const LINES: usize = 100_000;

/// Builds a file of `LINES` lines of Rust-like code with some multi-byte text.
///
/// # Returns
///
/// The text.
fn large_file() -> String {
    (0..LINES)
        .map(|n| format!("    let value_{n} = \"größe {n}\"; // 日本\n"))
        .collect()
}

#[test]
fn a_100k_line_file_opens_and_edits_quickly() {
    let text = large_file();

    let started = Instant::now();
    let mut editor = EditorState::from_text(&text);
    let opened = started.elapsed();
    assert_eq!(editor.document().line_count(), LINES + 1);
    assert!(opened < Duration::from_secs(2), "opening took {opened:?}");

    // Jump to the middle and type, delete, and move a thousand times.
    let middle = editor.document().line_start(LINES / 2);
    editor.set_selection(Selection::caret_at(middle));
    let started = Instant::now();
    for _ in 0..1_000 {
        editor.execute(Command::Insert("x".into()));
        editor.execute(Command::Move(Movement::LineDown));
        editor.execute(Command::DeleteBackward);
        editor.execute(Command::Move(Movement::WordRight));
    }
    editor.execute(Command::Move(Movement::DocumentEnd));
    editor.execute(Command::Insert("// end\n".into()));
    let edited = started.elapsed();
    assert!(edited < Duration::from_secs(5), "editing took {edited:?}");
    assert_eq!(editor.document().line_count(), LINES + 2);
    assert_eq!(editor.document().line(LINES), "// end");

    // A transaction touching the start, middle, and end applies and undoes as quickly.
    let end = editor.document().len();
    let started = Instant::now();
    let transaction = Transaction::new()
        .insert(0, "// head\n")
        .insert(middle, "// middle\n")
        .insert(end, "// tail\n");
    let edit = editor.apply(transaction).unwrap();
    editor.apply(edit.inverse).unwrap();
    let applied = started.elapsed();
    assert!(
        applied < Duration::from_secs(1),
        "the transaction took {applied:?}"
    );
    assert_eq!(editor.document().line_count(), LINES + 2);
}
