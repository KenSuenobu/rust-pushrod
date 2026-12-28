---
sidebar_position: 10.4
title: Rich text editor
description: "An editable area of formatted text: bold, italic, underline, fonts, sizes, colors, headings, lists, alignment, links, and images, with undo, a formatted clipboard, and Markdown and HTML."
---

# Rich text editor

`RichTextEditor` (module `pushrod_extra_widgets::rich_text_editor`, registered as `extra.rich_text_editor`) is an editable area of formatted text, for notes, mail, and documents. It is the [rich text view](rich-text-view.md) made editable: it draws the same way and reads the same Markdown, and adds typing, formatting, undo, a clipboard that keeps formatting, and export to Markdown and HTML.

It is the editing area only. It has no toolbar: your application puts its own buttons or menus beside it and has them call the editor's methods, such as `toggle_bold()`.

It is drawn flat: white, a one-pixel frame, black text, and a standard [scroll bar](../widgets) along the right edge. Headings are larger and bold, code sits on a light gray fill, rules are a gray line, and links are underlined in the [link label](../widgets)'s blue. Selected text is inverted, and the caret is a one-pixel line that blinks while the editor has the keyboard.

![A rich text editor below an application's Bold, Italic, Underline, Heading, Bullets, Numbers, Link, Undo, and Redo buttons, step by step: a caret in formatted text, a selection made bold, two paragraphs made list items, the change undone, typing over a selection, and bold words copied from one editor into another](/img/screenshots/rich-text-editor.png)

```text
  RichTextEditor (composite)
   └── "scroll"   ScrollBar   the vertical scroll bar
```

```mermaid
flowchart LR
    Markdown -->|markdown, set_markdown| Document
    HTML -->|html, set_html| Document
    Blocks["Rich text view blocks"] -->|Document::from_blocks| Document
    Keys["Typing, keys, methods"] -->|one edit, one undo step| Document
    Document -->|wrapped to the width| Rows["Rows of styled pieces"]
    Rows --> Paint["Painted rows, selection, caret"]
    Document -->|to_markdown, to_html| Out["Markdown, HTML"]
```

## Creating it

Start it empty, or from Markdown, HTML, or a document you build. The buttons are yours: each calls one method.

```rust checked title="src/notes_editor.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::rich_text_editor::{ParagraphKind, RichTextEditor};
use pushrod_widgets::button::Button;

/// What the application keeps about its notes.
#[derive(Debug, Default)]
pub struct Notes {
    /// Whether the notes changed since they were saved.
    pub modified: bool,
    /// The notes as Markdown, written when the user saves.
    pub saved: String,
}

/// Adds a notes editor below Bold, Bullets, Undo, and Save buttons.
///
/// # Arguments
///
/// * `engine` - The engine to add the widgets to.
///
/// # Returns
///
/// The editor's ID.
pub fn build(engine: &mut Engine<Notes>) -> WidgetId {
    let editor = engine.add_widget(
        RichTextEditor::markdown("# Meeting notes\n\nBring the **signed forms**.")
            .at(10, 44)
            .size(480, 240),
    );
    let bold = engine.add_widget(Button::new("Bold").at(10, 10).size(80, 26));
    let bullets = engine.add_widget(Button::new("Bullets").at(94, 10).size(80, 26));
    let undo = engine.add_widget(Button::new("Undo").at(178, 10).size(80, 26));
    let save = engine.add_widget(Button::new("Save").at(262, 10).size(80, 26));

    // The user typed, erased, pasted, or formatted with the keyboard.
    engine.on_text_change(editor, |notes, _ui| notes.modified = true);

    // Bold applies to the selection, or to the text typed next.
    engine.on_click(bold, move |notes, ui| {
        if let Some(editor) = ui.get_mut::<RichTextEditor>(editor) {
            editor.toggle_bold();
            notes.modified = true;
        }

        // Give the editor the keyboard back, so typing goes on.
        ui.set_focus(editor);
    });

    // Bullets makes list items of the paragraphs the selection touches.
    engine.on_click(bullets, move |notes, ui| {
        if let Some(editor) = ui.get_mut::<RichTextEditor>(editor) {
            editor.set_kind(ParagraphKind::Bullet);
            notes.modified = true;
        }

        ui.set_focus(editor);
    });

    engine.on_click(undo, move |_notes, ui| {
        if let Some(editor) = ui.get_mut::<RichTextEditor>(editor) {
            editor.undo();
        }

        ui.set_focus(editor);
    });

    // Markdown out: what `RichTextEditor::markdown` reads back the same.
    engine.on_click(save, move |notes, ui| {
        if let Some(editor) = ui.get::<RichTextEditor>(editor) {
            notes.saved = editor.to_markdown();
            notes.modified = false;
        }
    });

    editor
}
```

| Builder | What it sets | Default |
|---|---|---|
| `RichTextEditor::new()` | An empty document. | (one of the four) |
| `RichTextEditor::markdown(text)` | A document from Markdown (see [Markdown and HTML](#markdown-and-html)). | (one of the four) |
| `RichTextEditor::html(html)` | A document from HTML. | (one of the four) |
| `RichTextEditor::with_document(document)` | A `Document` you build, or one made with `Document::from_blocks` from a rich text view's blocks. | (one of the four) |
| `.at(x, y)` | Where it is in its parent. | 0, 0 |
| `.size(w, h)` | Its size. | 400 × 240 |
| `.font(font)` | The body font; headings use its family at their own sizes. | the default font, 14 points |
| `.code_font(font)` | The font of code blocks and `code` text, such as a monospaced font your application registered. | the body font |
| `.read_only(on)` | Whether the user can only read, select, and copy. Methods still change the document. | `false` |

In a form file, `extra.rich_text_editor` takes the common properties, `markdown` (text, the document), and `read_only` (bool, default `false`).

## The document

The editor holds a `Document`: a list of paragraphs, each a list of styled runs.

| Type | What it is |
|---|---|
| `Document` | The paragraphs. `Document::from_markdown`, `from_html`, `from_blocks`, and `from_paragraphs` make one; `to_markdown`, `to_html`, and `to_blocks` write it out; `text()` is its plain text. |
| `Paragraph` | A `kind` (`ParagraphKind`), an `alignment` (leading, center, or trailing), a `depth` (how far a list item is nested, 0 to 7), and its `runs`. |
| `ParagraphKind` | `Body`, `Heading(level)` (1 to 6), `Bullet`, `Numbered`, `Code`, or `Rule`. |
| `Run` | Text in one `CharStyle`, or an image. |
| `CharStyle` | `bold`, `italic`, `underline`, `code`, and optionally a font `family`, a `size` in points, a `color`, and a `link`. |
| `Image` | A picture in the text: the `path` of an image the application loaded, its `alt` text, and optionally a `size`. It counts as one character. |

A position is a character offset into `text()`: paragraphs are joined by a line break, and an image is one character.

## Methods

| Method | What it does |
|---|---|
| `set_document(document)` / `set_markdown(text)` / `set_html(html)` | Replaces the document. The caret goes to the start, and there is nothing to undo. |
| `document()` / `to_markdown()` / `to_html()` / `text()` | The document, and the document as Markdown, HTML, or plain text. |
| `caret()` / `selection()` / `select(anchor, caret)` / `select_all()` / `selected_text()` | The caret and the selected range, as character offsets into `text()`. |
| `insert_text(text)` / `insert_image(image)` / `delete_selection()` | Types text or places a picture at the caret, replacing the selection; erases the selection. |
| `toggle_bold()` / `toggle_italic()` / `toggle_underline()` / `toggle_code()` | Turns a character style on or off for the selection, or with no selection for the text typed next. |
| `set_font_family(family)` / `set_font_size(size)` / `set_color(color)` / `set_link(url)` | Sets the font, the size in points, the color, or the link of the selection; `None` goes back to the default, or removes the link. |
| `set_kind(kind)` / `set_alignment(alignment)` / `indent()` / `outdent()` | Changes every paragraph the selection touches: body text, a heading, a list item; leading, centered, or trailing; a list item nested a step deeper or less deep. |
| `format()` / `paragraph()` | The character style and the paragraph at the caret: what a toolbar shows as pressed. |
| `copy()` / `cut()` / `paste(text)` | What Ctrl+C, Ctrl+X, and Ctrl+V do. `copy` and `cut` return the plain text for the clipboard; `paste` inserts text, formatted if an editor copied it. |
| `undo()` / `redo()` / `can_undo()` / `can_redo()` | Takes the last edit back, or makes it again. |
| `set_read_only(on)` / `is_read_only()` | The same as the builder, for an editor already added. |
| `scroll_offset()` / `scroll_to(offset)` / `max_scroll()` / `content_height()` / `offset_at(point)` | Scrolling, in pixels, and the character offset under a point. |

Every [common widget method](../widgets) works too.

**Undo.** Every edit is one step, whether it was typed or made by a method; a run of typing is one step. The editor keeps the last 200 steps (`UNDO_LIMIT`).

**The clipboard.** The system clipboard holds plain text. When an editor copies, the application's editors also remember the formatting of that text, so pasting it into any editor of the same application keeps it. Text copied anywhere else pastes plain, in the style at the caret; so does **Ctrl+Shift+V**.

```mermaid
sequenceDiagram
    participant A as Editor A
    participant Memory as Formatting kept by the editors
    participant Clipboard as System clipboard
    participant B as Editor B
    A->>Clipboard: Ctrl+C: "signed forms" as plain text
    A->>Memory: the same words, bold
    B->>Clipboard: Ctrl+V: asks for the text
    Clipboard->>B: "signed forms"
    alt the text is what an editor copied
        Memory->>B: pasted bold
    else it came from somewhere else
        B->>B: pasted plain
    end
```

## Markdown and HTML

Markdown that the editor writes, it reads back the same.

| In the document | Markdown | HTML |
|---|---|---|
| Heading, levels 1 to 6 | `# Heading` to `###### Heading` | `<h1>` to `<h6>` |
| Body text | A paragraph | `<p>` |
| Bold, italic | `**bold**`, `*italic*` | `<b>`, `<i>` |
| Code text | `` `code` `` | `<code>` |
| Link | `[text](url)` | `<a href="url">` |
| Image | `![alt](path)` | `<img src alt width height>` |
| Bulleted and numbered items, nested | `- item`, `1. item`, indented | `<ul>`, `<ol>`, `<li>`, nested |
| Code block | A fenced code block | `<pre>` |
| Rule | `---` | `<hr>` |
| A line break in a paragraph | A hard line break | `<br>` |
| Underline | Left out | `<u>` |
| Font, size, color | Left out | `<span style="font-family; font-size; color">` |
| Centered and trailing alignment | Left out | `style="text-align: ..."` |

Markdown has no way to write underline, fonts, sizes, colors, alignment, an image's size, or an empty paragraph, so `to_markdown` leaves them out; HTML keeps them all. Numbered lists number from 1. Reading is forgiving: Markdown block quotes become paragraphs and tables stay text, and HTML tags the editor does not know are dropped while their text is kept.

## Mouse and keyboard

| Input | What happens |
|---|---|
| Typing | Inserts text at the caret, in the style there, replacing the selection. |
| Return | Starts a paragraph; in a list, the next item. Return in an empty item ends the list. |
| Shift+Return | Starts a line within the paragraph. |
| Backspace / Delete | Erases the selection, or a character; a word with Ctrl. Backspace at the start of a heading or a list item makes it body text. |
| Tab / Shift+Tab | In a list item, nests it a step deeper or less deep. Elsewhere, moves the keyboard to the next widget. |
| Ctrl+B / Ctrl+I / Ctrl+U | Bold, italic, underline. |
| Ctrl+Z / Ctrl+Y or Ctrl+Shift+Z | Undo, redo. |
| Ctrl+X / Ctrl+C / Ctrl+V | Cut, copy, paste with formatting. |
| Ctrl+Shift+V | Pastes plain text. |
| Arrows | Move the caret; by word with Ctrl. |
| Home / End | The start or end of the row; of the document with Ctrl. |
| Page Up / Page Down | Move the caret a page. |
| Shift with any of the moving keys | Selects. |
| Ctrl+A | Selects everything. |
| Click, drag, Shift-click | Places the caret, selects, extends the selection. |
| Double-click / triple-click | Selects a word, a paragraph. |
| Wheel or trackpad | Scrolls three lines a step. |

The pointer is an I-beam over the text. A read-only editor moves, selects, and copies, and changes nothing. A screen reader hears a text input named "Rich text editor" with the document's text and the selection.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `TextChanged { id }` | The user changed the document: typing, erasing, pasting, a formatting key, undo or redo | `on_text_change(id, \|state, ui\| ..)` |
| `SelectionChanged { id }` | The caret, the selection, or the format at the caret changed | `on_selection_change(id, \|state, ui\| ..)` |

These are the engine's own events, the ones a text field emits. They report what the user did: a change your code makes by calling a method emits nothing, since your code already knows. `SelectionChanged` is the moment for a toolbar to read `format()` and `paragraph()` again.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own, and its scroll bar emits the usual engine events.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Rich Text Editor**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Qt's QTextEdit, GTK's text view with tags, the Windows rich edit control and Delphi's TRichEdit, macOS's NSTextView, and the small editors built on them: WordPad and TextEdit. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
- Showing text as it is composed with an input method, and following a link with Ctrl+click.
