//! Opens a 100,000-line file in the editing core, edits it, and prints how long each step took.
//!
//! ```sh
//! cargo run -p chassis-code-editor --example large_file --release
//! ```

use std::time::Instant;

use chassis_code_editor::{Command, EditorState, Movement, Selection};

fn main() {
    let lines = 100_000;
    let text: String = (0..lines)
        .map(|n| format!("    let value_{n} = \"größe {n}\"; // 日本\n"))
        .collect();

    let started = Instant::now();
    let mut editor = EditorState::from_text(&text);
    println!(
        "opened {} lines ({} bytes) in {:?}",
        editor.document().line_count(),
        editor.document().len(),
        started.elapsed()
    );

    let middle = editor.document().line_start(lines / 2);
    editor.set_selection(Selection::caret_at(middle));
    let started = Instant::now();
    let mut edits = 0;
    for _ in 0..10_000 {
        edits += usize::from(editor.execute(Command::Insert("x".into())).is_some());
        editor.execute(Command::Move(Movement::LineDown));
        edits += usize::from(editor.execute(Command::DeleteBackward).is_some());
    }
    let elapsed = started.elapsed();
    println!(
        "made {edits} edits and 10000 moves in {elapsed:?} ({:?} per edit)",
        elapsed / edits.max(1) as u32
    );

    let caret = editor.selection().caret_position(editor.document());
    println!(
        "caret at line {}, column {}",
        caret.line + 1,
        caret.column + 1
    );
}
