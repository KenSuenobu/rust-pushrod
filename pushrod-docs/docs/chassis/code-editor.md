---
sidebar_position: 3
title: Code editor
description: The chassis-code-editor crate, which Chassis uses to edit code, and its editing core — the Document that holds the text, the Selection, Transactions as the single way the text changes, and the commands that insert, delete, move, and select.
---

# Code editor

Chassis's **Code** tab edits each form's handler file in an embedded code editor. The editor is its own crate, `chassis-code-editor`, so any Pushrod application can use it, not only Chassis.

The crate is built in layers. The first layer, described on this page, is the **editing core**: the text, the selection, and the commands that change them. It has no drawing code and does not depend on Pushrod's engine or on a backend, so it is tested on its own. Later releases add the `CodeEditor` widget on top of it: drawing, keyboard and mouse input, undo, syntax highlighting, find, and the API Chassis uses for generated code.

```mermaid
flowchart LR
    C["Command<br/>(insert, delete, move, select)"] --> E["EditorState"]
    P["Programmatic edit<br/>(Chassis, paste, undo)"] --> T
    E --> T["Transaction<br/>(range replacements)"]
    T --> D["Document<br/>(rope + line index)"]
    D --> A["AppliedEdit<br/>(transaction + inverse)"]
    E --> S["Selection<br/>(anchor, caret, preferred column)"]
```

## The parts

| Type | What it is |
|---|---|
| `Document` | The text, held in a rope ([`ropey`](https://crates.io/crates/ropey)) with a line index. Edits and line lookups stay fast however large the file is: a 100,000-line file opens and edits without delay. |
| `Position` | A line and a column, both counted from zero. The column is a byte offset into the line. |
| `Selection` | The **anchor** (where the selection started) and the **caret** (where it ends and typing goes), as byte offsets. It also keeps the **preferred column** for moving up and down. |
| `Transaction` | A set of range replacements applied together. It is the only way the text changes: typing, paste, undo, and code that Chassis generates all go through one. |
| `EditorState` | A document, its selection, and the page size. It runs `Command`s and reports every change as an `AppliedEdit`. |

## Positions

Every position is a **byte offset** into the UTF-8 text, or a `Position`. `Document::position` and `Document::offset` convert between the two, and `Selection::caret_position` gives the caret as a line and column.

- **Only `\n` starts a new line.** In a `\r\n` line ending, the `\r` belongs to the line ending, so files with Windows line endings read the same as others. `Document::line` returns a line's text without its line ending.
- **Edits must start and end on character boundaries.** A range that splits a multi-byte character is refused. `Document::snap` moves any offset back to the start of the character it falls in.
- **Moving left and right goes one grapheme at a time.** A grapheme is what a reader sees as one character: `é` written as `e` plus an accent, or a flag emoji, is one step. A `\r\n` line ending is also one step.

## Transactions

The ranges in a transaction are offsets into the text **before** the transaction. Changes made together therefore never need to account for each other. `Document::apply` checks every change first, so a transaction that is not valid changes nothing. A valid one is applied in full, and `apply` returns the transaction that undoes it:

```rust checked title="src/main.rs"
use chassis_code_editor::{Document, Transaction};

fn main() {
    let mut document = Document::from_text("let x = 1;\n");
    let edit = Transaction::new()
        .replace(4..5, "größe")
        .insert(11, "// end\n");

    let undo = document.apply(&edit).unwrap();
    assert_eq!(document.text(), "let größe = 1;\n// end\n");
    assert_eq!(document.line_count(), 3);

    document.apply(&undo).unwrap();
    assert_eq!(document.text(), "let x = 1;\n");
}
```

A transaction is refused, with an `EditError`, when a range ends past the end of the document (`OutOfBounds`), starts or ends inside a multi-byte character (`NotCharBoundary`), starts after it ends (`Reversed`), or overlaps another change (`Overlap`). Several inserts at the same offset are allowed; they are applied in the order they were added.

`Transaction::map_offset` tells you where an offset ends up after the transaction. Text before a change keeps its offset, and text after it moves by however much the change grew or shrank. An offset inside a replaced range, or exactly at an insertion, moves to the end of the new text. This is how the selection follows edits it did not make.

## Commands

`EditorState::execute` runs a `Command`:

| Command | Does |
|---|---|
| `Insert(text)` | Replaces the selection with `text` (typing and paste). The caret ends after it. |
| `DeleteBackward` | Deletes the selection, or else the grapheme or line ending before the caret (**Backspace**). |
| `DeleteForward` | Deletes the selection, or else the grapheme or line ending after the caret (**Delete**). |
| `Move(movement)` | Moves the caret and selects nothing. |
| `Select(movement)` | Moves the caret but keeps the anchor, selecting the text between them (**Shift** held). |
| `SelectAll` | Selects the whole document. |

| `Movement` | Moves the caret |
|---|---|
| `CharLeft`, `CharRight` | One grapheme. From the start of a line, `CharLeft` goes to the end of the line before; from the end of a line, `CharRight` goes to the start of the next. When text is selected, `Move` collapses the selection to its start or end instead. |
| `WordLeft`, `WordRight` | Skips spaces, then a run of word characters (letters, digits, and `_`) or a run of punctuation. Stops at line ends. |
| `LineUp`, `LineDown` | One line, at the preferred column. Moving up from the first line goes to the start of the document; moving down from the last line goes to its end. |
| `PageUp`, `PageDown` | `page_lines` lines (20 until the view sets it with `set_page_lines`), at the preferred column. |
| `LineStart`, `LineEnd` | The start of the caret's line, or the end of its text (before the line ending). |
| `DocumentStart`, `DocumentEnd` | The start or end of the document. |

The **preferred column** is counted in graphemes. On its first move up or down, the caret records its column. Later moves up and down aim for that column, so the caret comes back to it after passing through shorter lines. Any other movement or edit clears it.

```rust checked title="src/main.rs"
use chassis_code_editor::{Command, EditorState, Movement, Selection};

fn main() {
    let mut editor = EditorState::from_text("fn main() {\n    run();\n}\n");

    // Go to the end of the second line and type a new line of code.
    editor.execute(Command::Move(Movement::LineDown));
    editor.execute(Command::Move(Movement::LineEnd));
    let edit = editor.execute(Command::Insert("\n    stop();".into())).unwrap();
    assert_eq!(editor.document().line(2), "    stop();");

    // Select the word before the caret, with Shift held.
    editor.execute(Command::Move(Movement::CharLeft));
    editor.execute(Command::Move(Movement::CharLeft));
    editor.execute(Command::Move(Movement::CharLeft));
    editor.execute(Command::Select(Movement::WordLeft));
    assert_eq!(editor.selected_text(), "stop");

    // The edit records the selection around it and how to undo it.
    assert_eq!(edit.selection_before, Selection::caret_at(22));
    editor.apply(edit.inverse).unwrap();
    assert_eq!(editor.document().text(), "fn main() {\n    run();\n}\n");
}
```

Commands that only move the selection return `None`. So do commands with nothing to do, such as **Backspace** at the start of the document. Commands that change the text return an `AppliedEdit` with four fields:

- `transaction`: the change that was made.
- `inverse`: the transaction that undoes it.
- `selection_before` and `selection_after`: the selection on each side of the edit.

Later layers use the `AppliedEdit`: undo and redo store it, and the widget turns it into an engine event.

## Programmatic edits

Chassis inserts generated code, and paste and undo apply their own changes. All of these call `EditorState::apply` with a `Transaction`. The selection moves with the text, so the caret stays on the same code when lines are added above it:

```rust checked title="src/main.rs"
use chassis_code_editor::{EditorState, Selection, Transaction};

fn main() {
    let mut editor = EditorState::from_text("fn on_click() {}\n");
    editor.set_selection(Selection::new(3, 11));
    assert_eq!(editor.selected_text(), "on_click");

    editor
        .apply(Transaction::new().insert(0, "// Generated by Chassis.\n"))
        .unwrap();
    assert_eq!(editor.selected_text(), "on_click");
}
```

## Performance

Lines are found through the rope's line index. Each edit costs about the logarithm of the document's size, not its length. To see the timings on your machine:

```sh
cargo run -p chassis-code-editor --example large_file --release
```

The example opens a 100,000-line file, then makes 20,000 edits in the middle of it. It prints how long each step took. The test `chassis-code-editor/tests/large_file.rs` checks the same work against a time limit on every CI run.
