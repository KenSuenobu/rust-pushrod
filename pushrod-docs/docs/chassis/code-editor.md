---
sidebar_position: 3
title: Code editor
description: The chassis-code-editor crate, which Chassis uses to edit code — its editing core (the Document that holds the text, the Selection, Transactions, and the commands that insert, delete, move, and select) and the CodeEditor widget that draws the gutter, the visible lines, the current line, and the caret, with tree-sitter syntax highlighting.
---

# Code editor

Chassis's **Code** tab edits each form's handler file in an embedded code editor. The editor is its own crate, `chassis-code-editor`, so any Pushrod application can use it, not only Chassis.

The crate is built in layers. The first layer is the **editing core**: the text, the selection, and the commands that change them. It has no drawing code and does not depend on Pushrod's engine or on a backend, so it is tested on its own. The second layer is the **`CodeEditor` widget** (see [The CodeEditor widget](#the-codeeditor-widget) below), which draws the line numbers, the visible lines, the current line, and the caret, with [syntax highlighting](#syntax-highlighting). The [Code editor API](./code-editor-api.md) lets Chassis insert, find, and protect generated code. [Find](#find) searches the text from a bar in the editor's upper right; a later release adds regular expressions and replace.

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
| `DeleteTo(movement)` | Deletes the selection, or else the text from the caret to where `movement` takes it (**Ctrl+Backspace** deletes a word back with `DeleteTo(WordLeft)`). |
| `Indent(unit)` | When the selection spans more than one line, puts `unit` at the start of every line it touches (blank lines are skipped) and keeps the text selected. Otherwise replaces the selection with `unit` (**Tab**). |
| `Outdent(columns)` | Removes up to `columns` leading spaces, or one leading tab, from every line the selection touches (**Shift+Tab**). |
| `NewLine` | Return: replaces the selection with a line ending and the [indentation](#auto-indent-and-bracket-matching) of the line, one level deeper after an opening bracket. |
| `Type(text)` | Typing: the same as `Insert`, except that a closing bracket typed on a line of only indentation outdents the line by one level. |
| `SelectWordAt(offset)` | Selects the word, run of punctuation, or run of spaces at a byte offset (a **double-click**). At the end of a line it takes the word before. |
| `SelectLineAt(offset)` | Selects the line at a byte offset, with its line ending (a **triple-click**). |

A selection that ends at the very start of a line does not touch that line, so selecting whole lines and pressing **Tab** indents only those lines.

| `Movement` | Moves the caret |
|---|---|
| `CharLeft`, `CharRight` | One grapheme. From the start of a line, `CharLeft` goes to the end of the line before; from the end of a line, `CharRight` goes to the start of the next. When text is selected, `Move` collapses the selection to its start or end instead. |
| `WordLeft`, `WordRight` | Skips spaces, then a run of word characters (letters, digits, and `_`) or a run of punctuation. Stops at line ends. |
| `LineUp`, `LineDown` | One line, at the preferred column. Moving up from the first line goes to the start of the document; moving down from the last line goes to its end. |
| `PageUp`, `PageDown` | `page_lines` lines (20 until the view sets it with `set_page_lines`), at the preferred column. |
| `LineStart`, `LineEnd` | The start of the caret's line, or the end of its text (before the line ending). |
| `Home` | The first character of the line that is not a space or a tab. From there, the start of the line, so pressing **Home** again toggles between the two. |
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

The undo history stores each `AppliedEdit` (see [Undo and redo](#undo-and-redo)), and the widget turns it into an engine event.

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

## Undo and redo

`EditorState` keeps every edit in a `History`, so `undo` and `redo` revert and replay them. The history is part of the editing core, so it does not depend on Pushrod's engine; the `CodeEditor` widget runs **Ctrl+Z** and **Ctrl+Y** on it. One undo reverts one **step**:

- **Consecutive typing is one step.** One character after another, with the caret where the last one left it, joins the step before, so typing a word and undoing removes the whole word.
- **These start a new step:** a pause of more than a second (`History::set_pause` changes it), moving the caret or changing the selection, a deletion, a new line, a paste, typing over a selection, and any edit applied with `apply`.
- **A group is one step.** Edits made inside `EditorState::grouped` (or `CodeEditor::grouped`) undo together, whatever they are. Chassis uses it to undo the code it generates along with the designer change that caused it.

Undo puts the selection back as it was before the step, and redo as it was after it. A new edit empties the redo stack, and the history keeps the latest 1,000 steps (`History::set_limit`). In the widget, Ctrl+Z emits `TextChanged` and posts an `EditorTextChanged` for each edit it reverts, like any other edit.

```rust checked title="src/main.rs"
use chassis_code_editor::{Command, EditorState, Selection, Transaction};

fn main() {
    // Typing a word is one step.
    let mut editor = EditorState::from_text("");
    for letter in ["h", "i", "!"] {
        editor.execute(Command::Insert(letter.into()));
    }
    editor.undo();
    assert_eq!(editor.document().text(), "");
    editor.redo();
    assert_eq!(editor.document().text(), "hi!");

    // Generated code and the change that caused it undo together.
    let mut editor = EditorState::from_text("fn main() {}");
    editor.set_selection(Selection::caret_at(12));
    editor.grouped(|editor| {
        editor.apply(Transaction::new().insert(12, "\nfn on_save() {}")).unwrap();
        editor.apply(Transaction::new().insert(0, "// generated\n")).unwrap();
    });
    editor.undo();
    assert_eq!(editor.document().text(), "fn main() {}");
    assert_eq!(editor.selection(), Selection::caret_at(12));
}
```

## Performance

Lines are found through the rope's line index. Each edit costs about the logarithm of the document's size, not its length. To see the timings on your machine:

```sh
cargo run -p chassis-code-editor --example large_file --release
```

The example opens a 100,000-line file, then makes 20,000 edits in the middle of it. It prints how long each step took. The test `chassis-code-editor/tests/large_file.rs` checks the same work against a time limit on every CI run.

### Benchmarks

`chassis-code-editor/benches/editor.rs` measures the widget itself, headless: opening a 100,000-line file and drawing its first frame, scrolling it one line at a time, and jumping from the top to the end and back. Run it with `cargo bench -p chassis-code-editor --bench editor`. CI runs it with the other [performance benchmarks](../contributing/performance-benchmarks-and-budgets.md) and compares the numbers (`editor_open_100k_us`, `editor_scroll_line_100k_us`, `editor_jump_100k_us`) with `benches/baseline.json`. A timing that gets much slower warns.

## The CodeEditor widget

`CodeEditor` shows a document with line numbers, the current line, and a blinking caret, and scrolls through files of any length.

![The example editor scrolled to line 4,096 of a 5,000-line file: a light gray gutter on the left with gray line numbers 4096 to 4114, the number 4100 in black; each line reads let row_n = table.row(n), with let in blue and the numbers in brown; line 4100 has a light gray band and the caret before let; a two-pixel black frame around the editor, which has the focus; a vertical scroll bar on the right with its thumb near the bottom; above the editor, the label First visible line: 4096 of 5000](/img/screenshots/chassis-code-editor.png)

### How it looks

- **The gutter** runs down the left edge on a light gray background. It shows the line numbers of the visible lines, right-aligned, with a gray line between them and the text. The current line's number is black; the others are gray. The gutter is wide enough for the last line's number (at least 34 pixels), so it does not change width as you scroll.
- **The text** is drawn in black in a monospace font, or in [syntax colors](#syntax-highlighting) once a language is set. Tabs advance to the next tab stop: every 4 columns by default.
- **The current line**, the line holding the caret, has a light gray band across the text area.
- **The caret** is a 2-pixel black bar. It blinks (500 ms on, 500 ms off) while the editor has the keyboard focus and is hidden otherwise. In outline [drawing mode](../platforms/drawing-modes.md) it does not blink.
- **The frame** is 1 pixel wide, or 2 pixels while the editor has the focus.
- **Scroll bars** appear only when needed: the vertical one when there are more lines than fit, and the horizontal one when the widest line does not fit.

### Drawing only what is visible

Laying out and drawing every line of a large file would be slow. Redrawing the whole editor on every keystroke would be wasteful. So the editor lays out and draws only the visible lines, and repaints only what changed:

- It keeps a small pool of line widgets: one for each line that fits, whatever the length of the file. Each line widget shows one line of the document and has a texture of its own.
- Typing repaints only the edited line. Moving the caret to another line repaints just two lines: the one it leaves and the one it enters. A caret blink repaints only the caret's line.
- Line `n` always goes to pool slot `n % pool`. When the editor scrolls, the lines still in view keep their textures and only move. Only the lines that scroll into view are drawn.
- The gutter has its own texture. It is repainted only when you scroll, the current line changes, or the number of lines changes.

```mermaid
flowchart LR
    S["EditorState<br/>(document + selection)"] -- "visible lines only" --> E["CodeEditor"]
    E -- "line n to slot n % pool" --> L["EditorLine textures"]
    E -- "first line, current line" --> G["Gutter"]
    W["wheel, scroll bars"] --> E
    E -- "ViewportChanged" --> A["your callback"]
```

The editor's parts are ordinary widgets, like those of every [composite](../guides/composite-widgets.md). You can get them by name, or through these methods:

| Method | Part | Name |
|---|---|---|
| `gutter()` | The `Gutter` with the line numbers | `"gutter"` |
| `text_area()` | The pool of `EditorLine` widgets, one per visible line | `"line:0"`, `"line:1"`, … |
| `scroll_bars()` | The vertical and horizontal `ScrollBar`s | `"vertical"`, `"horizontal"` |

### Using it

The editor's default font is the family `MONOSPACE_FAMILY`. Before the first frame, call `register_monospace(engine.fonts())` to register a monospace font from the system under that name. It looks for DejaVu Sans Mono, Liberation Mono, or FreeMono on Linux, SF Mono or Andale Mono on macOS, and Consolas or Courier New on Windows. If none is found, the default font is registered under the name instead, so text is still drawn. To use your own font, register it under `MONOSPACE_FAMILY`, or pass it to `CodeEditor::font`.

```rust checked title="src/main.rs"
use chassis_code_editor::{CodeEditor, register_monospace};
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod_sdl2::WindowSettings;

fn main() -> Result<(), pushrod::error::Error> {
    let mut engine: Engine = Engine::new(size(620, 420), 60);

    register_monospace(engine.fonts());

    let text: String = (1..=5_000)
        .map(|n| format!("    let row_{n} = table.row({n});\n"))
        .collect();
    let editor = engine.add_widget(
        CodeEditor::from_text(&text)
            .tab_width(4)
            .at(20, 20)
            .size(580, 380),
    );

    // offset.y is the first visible line, counted from zero.
    engine.on_viewport_change(editor, |_, _ui, offset| {
        println!("first visible line: {}", offset.y + 1);
    });

    pushrod_sdl2::run(engine, WindowSettings::new("Editor", size(620, 420)), ())
}
```

| Method | Does |
|---|---|
| `CodeEditor::new()`, `CodeEditor::from_text(text)` | Creates an editor, empty or on some text, with the caret at the start. |
| `at(x, y)`, `size(w, h)` | Places and sizes it. The line pool is sized for the height. |
| `max_visible_lines(n)` | Reserves line widgets for `n` visible lines, so the editor can be made taller later. |
| `tab_width(n)`, `set_tab_width(n)` | Sets the columns between tab stops (4 by default). |
| `font(font)`, `set_font(font)` | Sets the code font. The line numbers use the same family at 11 points. |
| `line_height(px)`, `set_line_height(px)` | Sets the height of each line (18 pixels by default). |
| `execute(command)`, `apply(transaction)`, `set_selection(selection)` | Edits the text or moves the selection (see [Commands](#commands)), then scrolls the caret into view. These emit nothing; only the user's input does. |
| `key_bindings(bindings)` | Gives the editor its own key bindings instead of the application's (`Engine::set_key_bindings`). |
| `composition()` | The input method's composition text, while the user is composing. |
| `set_text(text)`, `text()` | Replaces or reads the whole text. |
| `editor()` | The `EditorState`: the document and the selection. |
| `first_visible_line()`, `visible_lines()`, `scroll_to_line(line)` | Reads or changes the vertical scroll position. |
| `horizontal_offset()`, `set_horizontal_offset(px)` | Reads or changes the horizontal scroll position. |
| `current_line()`, `line_count()` | The caret's line and the number of lines. |
| `language(name)`, `set_language(Some(name))`, `get_language()` | Sets or reads the language the text is highlighted as (see [Syntax highlighting](#syntax-highlighting)). Plain text by default. |
| `highlight_theme(theme)`, `set_highlight_theme(theme)`, `get_highlight_theme()` | Sets or reads the syntax colors. |

### Keyboard and mouse

While the editor has the focus, it takes every standard editing key and mouse gesture. The editing keys come from Pushrod's `KeyBindings`, so the editor follows the same platform conventions as a text field, and the application can change them in one place. The keys only a code editor has are listed in the `chassis_code_editor::input` module. On macOS, **Cmd** takes the place of **Ctrl**, and **Option** moves by word.

| Key | Does |
|---|---|
| **Left**, **Right** | One character. With a selection, to its start or end. |
| **Up**, **Down** | One line, keeping the column. |
| **Ctrl+Left**, **Ctrl+Right** | One word. |
| **Home** | The first non-blank character of the line. Press it again for column 0. |
| **End** | The end of the line. |
| **Page Up**, **Page Down** | One page of lines. The view scrolls with the caret. |
| **Ctrl+Home**, **Ctrl+End** | The start or end of the document (also **Cmd+Up** and **Cmd+Down** on macOS). |
| **Shift** with any of the above | Extends the selection. |
| **Tab**, **Shift+Tab** | Indents or outdents the selected lines. With no selection across lines, **Tab** inserts one indent (the [indent unit](#auto-indent-and-bracket-matching): tab width spaces by default). |
| **Return** | Starts a new line, [indented](#auto-indent-and-bracket-matching) like the one before it. |
| **Backspace**, **Delete** | Deletes the selection, or one character. |
| **Ctrl+Backspace**, **Ctrl+Delete** | Deletes a word. |
| **Ctrl+A** | Selects everything. |
| **Ctrl+C**, **Ctrl+X**, **Ctrl+V** | Copies, cuts, or pastes, through the backend's clipboard. A paste is one edit, and its Windows line endings become `\n`. |
| **Ctrl+Z**, **Ctrl+Y** (or **Ctrl+Shift+Z**) | Undo and redo, on the editor's own history (see [Undo and redo](#undo-and-redo)). |

**Ctrl+F** opens the [find bar](#find). **Ctrl+Space** asks for completions, and while the completion list is open, **Up**, **Down**, **Return**, **Tab**, and **Escape** work on the list; see [Code assistance](./code-editor-api.md#code-assistance). **Ctrl+Tab** is not handled, so the keyboard can always leave the editor, and **Escape** is left to a dialog unless the find bar or a popup is open.

| Mouse | Does |
|---|---|
| Click | Places the caret. |
| **Shift**+click | Extends the selection to the click. |
| Double-click | Selects the word under the pointer. |
| Triple-click | Selects the line, with its line ending. |
| Drag | Selects from the press to the pointer. Dragging above or below the text scrolls. |
| Wheel | Scrolls 3 lines per notch. |

Selected text is drawn inverted, white on black. A selected line ending is drawn as one more selected character.

**Input methods:** while an input method (for Japanese, Chinese, or Korean, for example) is composing, its text is drawn underlined at the caret, inside the line. The composition is not part of the text and sends no event until the input method commits it, which arrives as typed text. The editor reports its caret to the platform, so the candidate window appears next to it.

```mermaid
flowchart LR
  K[keys] --> M[input::key_action]
  B[KeyBindings] --> M
  P[mouse] --> O[offset under the pointer]
  M --> C[Command]
  O --> C
  V[clipboard / input method] --> C
  C --> T[Transaction]
  T --> E1[TextChanged + EditorTextChanged]
  C -- selection only --> E2[SelectionChanged + EditorSelectionChanged]
```

### How it responds

| Event emitted | When | Application callback |
|---|---|---|
| `ViewportChanged { id, offset }` | The editor scrolled: by the wheel, a scroll bar, `scroll_to_line`, or to keep the caret in view. `offset.y` is the first visible line (`first_visible_line()`); `offset.x` is the horizontal scroll in pixels. | `on_viewport_change(..)` |
| `TextChanged { id }` | The user edited the text: typing, deleting, a paste, a cut, or an indent. Each edit is one transaction. | `on_text_change(id, ..)` |
| `SelectionChanged { id }` | The user moved the caret or changed the selection, with no edit. | `on_selection_change(id, ..)`, `on_event(..)` |
| `EditorTextChanged { id, range, replaced }` | Posted with every `TextChanged`. `range` is the byte range of the new text after the edit, and `replaced` is the range it replaced before. | `on_custom::<EditorTextChanged, _>(..)` |
| `FindChanged { id, matches }` | The search text or an option of the [find bar](#find) changed, or editing changed the number of matches. `matches` is the new count. | `on_custom::<FindChanged, _>(..)` |
| `EditorSelectionChanged { id, range, caret }` | Posted with every `SelectionChanged`. `range` is the selected byte range, and `caret` is the end that moved. | `on_custom::<EditorSelectionChanged, _>(..)` |

Pushrod's own `TextChanged` and `SelectionChanged` events carry only the widget's ID, so the editor also posts the two custom events, which carry the range. They go to the application only. Changes made by calling `execute`, `apply`, or `set_selection` emit none of these. The [Code editor API](./code-editor-api.md#how-it-responds) methods report their changes.

```rust checked title="src/main.rs"
use chassis_code_editor::{CodeEditor, EditorSelectionChanged, EditorTextChanged};
use pushrod::engine::Engine;
use pushrod::geometry::size;

fn main() {
    let mut engine: Engine = Engine::new(size(620, 420), 60);
    let editor = engine.add_widget(CodeEditor::from_text("let name = 1;").size(580, 380));

    engine.on_text_change(editor, |_, _ui| println!("edited"));
    engine.on_custom::<EditorTextChanged, _>(|_, _ui, _source, edit| {
        println!("bytes {:?} are new (they replaced {:?})", edit.range, edit.replaced);
    });
    engine.on_custom::<EditorSelectionChanged, _>(|_, _ui, _source, selection| {
        println!("selected bytes {:?}", selection.range);
    });
}
```

`Document::position` turns a byte offset into a line and column.

The wheel scrolls 3 lines per notch, and a trackpad's fractions of a line add up until they make a whole line. At the top or bottom of the file, the wheel event passes on to a scrolling parent.

### The example

```sh
cargo run -p chassis-code-editor --example editor
```

The example opens a 5,000-line file, highlighted as Rust. To open, edit, and save a real file, run `cargo run -p chassis-code-editor --example editor -- --file notes.rs`, edit it, and press **Ctrl+S** (**Cmd+S** on macOS): the text is written back to the same path, and the label above the editor reports the number of bytes saved. Save is an [action](../events/actions-and-keyboard-shortcuts.md) with the standard Save shortcut, so the engine emits `ActionTriggered` when it runs. Without `--file` the example edits its generated sample and saves it to `editor-example.rs` in the temporary directory. Scroll with the wheel or the scroll bars. Type, select with the keys or the mouse, indent with **Tab**, and use the clipboard. The labels above the editor show the first visible line and the range of the last edit or selection. The example answers [code assistance](./code-editor-api.md#code-assistance) itself: **Ctrl+Space**, `.`, or `::` lists the sample's names, resting the pointer on a name shows how often it is used, and `(` shows the name of the call. `ids::NAME_FIELD` is underlined as an error and `retries` as a warning, each with a gutter marker. To save the screenshot above without opening a window, run it with `-- --screenshot code-editor.png`. Add `--top` to show the top of the file, and `--plain` to leave the text unhighlighted: that is how the before and after pictures in [Syntax highlighting](#syntax-highlighting) were taken.

The editor is built by default. To depend on the editing core alone, without Pushrod, turn off the `view` feature: `chassis-code-editor = { version = "0.1", default-features = false }`.

## Find

**Ctrl+F** (**Cmd+F** on macOS) opens a find bar in the editor's upper right corner. It is the same size and in the same place as in the picture below: a [text field](../widgets/text-field.md) for the search text, the match count (`1 of 4`), previous and next [glyph buttons](../widgets/glyph-button.md), and a close button.

![The code editor with the find bar open in its upper right: the search text name in a text field, the count 1 of 4, an up and a down arrow button, and a close button. In the text, the first name, on line 3, is selected in black, and the other three are outlined in gray](/img/screenshots/chassis-code-editor-find.png)

The search runs as you type. Every match is outlined, and the current one is selected and scrolled into view. If text is selected when you press **Ctrl+F**, and it is one short line, it becomes the search text.

| Key | Does |
|---|---|
| **Ctrl+F** | Opens the bar and puts the focus in its field. |
| **Return**, **F3** | The next match. After the last one it wraps to the first. |
| **Shift+Return**, **Shift+F3** | The previous match. Before the first it wraps to the last. |
| **Alt+C** | Turns match case on or off (while the editor has the focus). |
| **Alt+W** | Turns whole word on or off (while the editor has the focus). |
| **Escape** | Closes the bar and puts the focus back in the editor, with the current match still selected. |

Return, F3, and Escape work in the search field and in the editor. In the editor, Return still starts a new line; only the field steps with it. By default the search ignores case and finds parts of words. **Match case** compares letters exactly. **Whole word** keeps a match only when no letter, digit, or `_` touches it. The search text is one line: it never matches across a line ending.

The search runs on the rope one line at a time, so it never copies the document, and it stops at 10,000 matches (`MAX_MATCHES`), so even a one-letter search of a large file stays quick. When the text is edited, the matches are searched again before the next frame.

The editor posts `FindChanged { id, matches }` (to the application only) whenever the search text or an option changes, or an edit changes the number of matches. Moving to a match emits `SelectionChanged` and posts an `EditorSelectionChanged`, as any selection change does.

```mermaid
flowchart LR
  K["Ctrl+F"] --> B[Find bar]
  B -- search text, options --> F["FindState::search"]
  D[Document] --> F
  F --> M["matches"]
  M -- outlined --> L[EditorLine]
  M -- current match --> S[Selection]
  F -- FindChanged --> A[application callbacks]
```

The same find is available from code, for a tool or a test:

```rust checked title="src/main.rs"
use chassis_code_editor::{CodeEditor, FindOptions};

fn main() {
    let mut editor = CodeEditor::from_text("name = name_of(Name)");

    // Opens the bar and searches; the match count is known at once.
    editor.set_find_text("name");
    assert_eq!(editor.find_match_count(), 3);

    // Stepping wraps around, and selects the match.
    assert_eq!(editor.find_next(), Some(7..11));
    assert_eq!(editor.find_previous(), Some(0..4));
    assert_eq!(editor.find_previous(), Some(15..19));

    editor.set_find_options(FindOptions { match_case: true, whole_word: true });
    assert_eq!(editor.find_options(), FindOptions { match_case: true, whole_word: true });

    editor.close_find();
    assert!(!editor.is_find_open());
}
```

`FindState` and `find_all` do the same search without a widget, on a `Document`. The bar's parts are in `CodeEditorParts` (`find_panel`, `find_field`, `find_previous`, `find_next`, `find_close`); the example editor shows the match count in its second label.

## Auto-indent and bracket matching

Return keeps the indentation of the line it is pressed on, and adds one level after an opening bracket (`(`, `[`, or `{`). Between a bracket and its partner, as in `{|}`, the closing bracket moves to a line of its own and the caret waits between them. A closing bracket typed on a line that holds only indentation outdents the line by one level, so `}` lines up with the line that opened the block.

One level is the document's **indent unit**: spaces (four by default) or a tab. `EditorState::set_indent_unit` sets it for a document, and `CodeEditor::set_indent_unit` for the widget. The widget's unit follows `set_tab_width` as spaces until the unit is set to a tab, and the same unit is what **Tab** inserts. Text already in the document is never changed.

When the caret is next to a bracket (just after it, or just before it), the bracket and its partner are outlined with a 1 px black box. Only brackets of the same kind are paired, nested ones are stepped over, and a bracket whose partner is more than 64 KiB away is left alone. With a [language](#syntax-highlighting) set, brackets in strings, character literals, and comments are ignored, both when pairing and when Return decides whether to indent: the parse tree tells which text is code (`Highlighter::is_code`). Without a language, every bracket counts.

![The example editor at the top of its file: on line 4, the caret is after the opening brace of the if statement, and that brace and the closing brace on line 7 each have a thin black box around them](/img/screenshots/chassis-code-editor-brackets.png)

```rust
use chassis_code_editor::{Command, EditorState, IndentUnit, Movement};

let mut editor = EditorState::from_text("fn main() {");

editor.set_indent_unit(IndentUnit::Spaces(2));
editor.execute(Command::Move(Movement::DocumentEnd));
editor.execute(Command::NewLine);
assert_eq!(editor.document().text(), "fn main() {\n  ");

editor.execute(Command::Type("}".into()));
assert_eq!(editor.document().text(), "fn main() {\n}");
```

`Command::NewLine` and `Command::Type` treat every bracket as code. `EditorState::try_execute_in` takes a function that says which offsets are code, as the widget does with its highlighter. `CodeEditor::matching_brackets` returns the two boxed offsets. The rules themselves are plain functions in the `indent` module: `new_line`, `close_bracket`, and `match_bracket`. Return and typing are undone like any edit, in one step.

In the example editor, put the caret after the `{` on line 4 to see the box, press **Return** to indent, and type `}` on the blank line to outdent. Run it with `-- --screenshot code-editor-brackets.png --brackets` to save the picture above.

## Syntax highlighting

The editor highlights code with [tree-sitter](https://tree-sitter.github.io/). Rust, the language Chassis generates, is built in. Other languages can be registered. Text is plain until a language is set:

```rust checked title="src/main.rs"
use chassis_code_editor::{CodeEditor, RUST};

fn main() {
    let mut editor = CodeEditor::from_text("fn main() {\n    let answer = 42;\n}\n").language(RUST);
    assert_eq!(editor.get_language(), Some(RUST));

    // Back to plain text.
    editor.set_language(None).unwrap();
}
```

**Before: plain text**

![The example editor at the top of its file with no language set: every character is black, from the comment on line 1 through fn on_save_clicked, the let and if lines, the string Please enter a name., return, and the 0 on line 8](/img/screenshots/chassis-code-editor-plain.png)

**After: highlighted as Rust**

![The same editor highlighted as Rust: the comment on line 1 is gray; fn, mut, let, if, and return are blue; the function name on_save_clicked is purple; the string Please enter a name. is green; the numbers are brown; names, types, method calls, and punctuation stay black](/img/screenshots/chassis-code-editor-highlighted.png)

### What is colored

Each piece of highlighted text is one of six kinds (`HighlightKind`). A `HighlightTheme` gives each kind one flat text color; everything else stays in the text color (black).

| Kind | Capture | Rust examples | Standard color |
|---|---|---|---|
| `Keyword` | `@keyword` | `fn`, `let`, `if`, `mut`, `return`, `true` | blue, `RGB(30, 60, 140)` |
| `String` | `@string` | `"text"`, `'c'`, `r"raw"` | green, `RGB(40, 110, 50)` |
| `Number` | `@number` | `0`, `4096`, `1.5` | brown, `RGB(150, 60, 40)` |
| `Comment` | `@comment` | `// note`, `/* block */` | gray, `RGB(120, 120, 120)` |
| `Function` | `@function` | the name in `fn on_save_clicked(…)` | purple, `RGB(90, 50, 120)` |
| `Type` | `@type` | `AppState`, `u32` | the text color, black |

In the built-in Rust highlighting, only function names where they are defined are colored. Method calls, variables, constants, and punctuation stay black, so the few colors that remain stand out. To change a color, start from `HighlightTheme::STANDARD` (also `HighlightTheme::default()`):

```rust checked title="src/main.rs"
use chassis_code_editor::{CodeEditor, HighlightKind, HighlightTheme, RUST};
use pushrod::color::Color;

fn main() {
    let theme = HighlightTheme::STANDARD.with(HighlightKind::Type, Color::RGB(0, 100, 100));
    let editor = CodeEditor::from_text("struct AppState;").language(RUST).highlight_theme(theme);

    assert_eq!(editor.get_highlight_theme().type_name, Color::RGB(0, 100, 100));
}
```

### Editor themes

An `EditorTheme` holds every color the editor draws with: the syntax colors (its `syntax` field, a `HighlightTheme`) and the editor's own colors: `background`, `text`, `gutter`, `gutter_separator`, `line_number`, `current_line_number`, `current_line`, `selection`, `selected_text`, `caret`, `find_match`, `find_count`, `bracket_match`, `guarded`, `highlight`, and `marker`. `CodeEditor::set_editor_theme` (or `editor_theme`, for chaining) applies one: the visible lines, the gutter, and the find bar repaint, and the text, the selection, and the scroll position stay as they are. `set_highlight_theme` still changes only the syntax colors.

The `themes` module has the built-in themes, listed in `themes::BUILT_IN` and found by id with `themes::find`:

| Constant | Id | Colors |
|---|---|---|
| `themes::LIGHT` | `light` | The mockups' colors, and the default |
| `themes::DARK` | `dark` | Pushrod's dark theme |
| `themes::HIGH_CONTRAST` | `high-contrast` | White on black, bright syntax colors |
| `themes::DARK_PLUS`, `LIGHT_PLUS`, `MONOKAI`, `SOLARIZED_DARK`, `SOLARIZED_LIGHT` | `dark-plus`, `light-plus`, `monokai`, `solarized-dark`, `solarized-light` | VS Code's themes (MIT) |
| `themes::DARCULA`, `INTELLIJ_LIGHT` | `darcula`, `intellij-light` | IntelliJ IDEA's color schemes (Apache-2.0) |

`EditorTheme::contrast_shortfalls` lists the parts of a theme below WCAG 2 level AA (`ContrastPart::Text`, `LineNumbers`, `Selection`, `FindMatches`), and `meets_aa` says whether there are none; `theme::contrast_ratio` is the WCAG formula. Where the VS Code and IntelliJ colors come from is recorded in the crate's `THIRD_PARTY_NOTICES.md`.

```rust checked title="src/main.rs"
use chassis_code_editor::theme::EditorTheme;
use chassis_code_editor::{CodeEditor, RUST, themes};
use pushrod::color::Color;

fn main() {
    let mut editor = CodeEditor::from_text("fn main() {}").language(RUST);
    assert_eq!(editor.get_editor_theme(), themes::LIGHT);

    editor.set_editor_theme(themes::find("dark").unwrap());
    assert!(editor.get_editor_theme().meets_aa());

    // A theme of your own: Dark with a red caret.
    let mine = EditorTheme {
        id: "dark-red-caret",
        name: "Dark, red caret",
        caret: Color::RGB(220, 40, 40),
        ..themes::DARK
    };
    editor.set_editor_theme(mine);
}
```

**Dark**

![The example editor at the top of its file in the Dark theme: light gray text on near black, a dark gray gutter with gray line numbers and the current line's number in near white, blue keywords such as fn, let, and if, a purple function name on_save_clicked, a green string, an orange 0, and a slightly lighter band on line 3 with the caret after let](/img/screenshots/chassis-code-editor-theme-dark.png)

**Monokai**

![The same editor in the Monokai theme: off-white text on dark olive, pink keywords, a green function name, a yellow string, purple numbers, an olive band on line 4, and the braces on lines 4 and 7 boxed in gray](/img/screenshots/chassis-code-editor-theme-monokai.png)

The example draws any built-in theme: `cargo run -p chassis-code-editor --example editor -- --theme dark` (add `--screenshot dark.png --top` for the picture above).

In Chassis, **View ▸ Editor Theme** chooses the Code tab's theme; see [Editor themes](./events-and-code.md#editor-themes).

### Staying correct while typing

Highlighting has to follow every keystroke, but parsing the whole file at each one would be slow. The editor keeps a `Highlighter` that does three things:

- **Each edit updates the parse tree in place.** Every transaction (typing, paste, undo, and programmatic edits) is applied to the highlighter's copy of the text and to its tree-sitter tree. The copy shares its storage with the editor's rope, so it costs almost nothing.
- **The next frame re-parses incrementally.** tree-sitter reuses every part of the old tree the edit did not touch. A run of edits before the next frame costs one parse. Typing a quote or `/*` correctly turns the rest of the text into a string or a comment, and closing it turns the text back.
- **Only the visible lines are styled.** The highlights query runs over the bytes of the visible lines, not the whole file. Each line's colors are part of what its texture shows, so a line is repainted only when its colors change.

```mermaid
flowchart LR
    T["Transaction"] -- "edit" --> H["Highlighter<br/>(text copy + tree edit)"]
    H -- "next frame" --> P["incremental parse"]
    P -- "query, visible lines only" --> S["HighlightSpans per line"]
    S -- "HighlightTheme" --> L["EditorLine textures"]
```

`Highlighter::stats()` counts the full and incremental parses (`CodeEditor::highlighter()` gives the editor's), which is how the tests check that an edit does not re-parse from scratch. Setting the language or the whole text (`set_text`) parses from scratch.

### Adding a language

Register a language once, at startup, with `register_language(name, grammar, highlights_query)`, then select it by name:

- `grammar` is a tree-sitter `Language`. Grammar crates export one as `LANGUAGE`; turn it into a `Language` with `.into()`.
- `highlights_query` is a [tree-sitter query](https://tree-sitter.github.io/tree-sitter/using-parsers/queries/) whose captures name the kinds in the table above. A dotted capture counts as its first part, so `@function.method` is a function. Other captures, such as `@variable`, are ignored, so a grammar's own `highlights.scm` can often be used as it is.
- Where captures overlap, the innermost node wins; for the same node, the pattern written first wins.

```rust checked title="src/main.rs"
use chassis_code_editor::{CodeEditor, HighlightError, register_language, registered_languages};

fn main() {
    // A second Rust highlighting that colors only comments and strings.
    register_language(
        "rust-quiet",
        tree_sitter_rust::LANGUAGE.into(),
        "(line_comment) @comment\n(block_comment) @comment\n(string_literal) @string",
    )
    .unwrap();
    assert!(registered_languages().contains(&"rust-quiet".to_string()));

    let mut editor = CodeEditor::from_text("// note\nlet greeting = \"hi\";").language("rust-quiet");
    assert_eq!(editor.get_language(), Some("rust-quiet"));

    // An unknown name is an error, and the language stays as it was.
    let error = editor.set_language(Some("cobol")).unwrap_err();
    assert_eq!(error, HighlightError::UnknownLanguage("cobol".into()));
}
```

`register_language` returns `HighlightError::Query` when the query does not compile against the grammar (for example, it names a node the grammar does not have), and `HighlightError::Grammar` when the grammar was built for an incompatible tree-sitter. Registering a name again replaces it; editors already using it keep the old version until their language is set again. The builder `language(name)` logs an unknown name and leaves the text plain; `set_language` returns the error. The built-in Rust query is `chassis_code_editor::highlight::RUST_HIGHLIGHTS`.

Highlighting adds no events: it follows the edits the editor already reports.

## Tests and golden images

Every mockup state of the editor has a golden image in `chassis-code-editor/tests/golden/`. The test `tests/golden.rs` renders each state with SDL2's software renderer and compares it with its golden through Pushrod's [golden-image harness](../contributing/golden-image-rendering-tests.md), allowing a small tolerance for antialiasing. Plain `cargo test` renders every state but skips the comparison, because text antialiasing and the monospace font differ between platforms; the `golden` CI job runs it on Linux under Xvfb. Generate goldens there, or take the `actual` images from a failed CI run.

```sh
PUSHROD_GOLDEN=1 cargo test -p chassis-code-editor --test golden   # compare
UPDATE_GOLDEN=1 cargo test -p chassis-code-editor --test golden    # rewrite the goldens
```

A mismatch writes `<name>.actual.png`, `<name>.expected.png`, and `<name>.diff.png` to `target/golden-diff` (or `$PUSHROD_GOLDEN_DIFF_DIR`), which CI uploads. The states:

| Golden | State |
|---|---|
| `code-editor-view` | The handler file highlighted as Rust: gutter, current line 3, caret |
| `code-editor-scrolled` | A 5,000-line file scrolled to line 4,096, caret on line 4,100 |
| `code-editor-select-word` | A word selected, as a double-click selects it |
| `code-editor-select-lines` | A selection across lines 7 to 9 |
| `code-editor-typed` | Typing `user` replaced the selected word |
| `code-editor-plain` | The handler file, unhighlighted |
| `code-editor-highlighted` | The same file highlighted as Rust |
| `code-editor-find` | The [find bar](#find) open on `name`, four matches, the first selected |
| `code-editor-guarded` | Generated lines 1, 2, and 10 protected from edits (see the [Code editor API](./code-editor-api.md)) |

The bracket-matching states of the roadmap's mockups get their goldens with auto-indent and bracket matching (#148).

```mermaid
flowchart LR
  S["State<br/>(text, selection, find, guards)"] --> E[CodeEditor]
  E -- "render_to_image<br/>(SDL software renderer)" --> P[Pixels]
  G["tests/golden/*.png"] --> C{Compare}
  P --> C
  C -- mismatch --> D["target/golden-diff/<br/>actual, expected, diff"]
```

![The editor with name.is_empty() selected, drawn white on black](/img/screenshots/chassis-code-editor-selection.png)

![The editor with its first two lines, the generated code, protected from edits](/img/screenshots/chassis-code-editor-guarded.png)
