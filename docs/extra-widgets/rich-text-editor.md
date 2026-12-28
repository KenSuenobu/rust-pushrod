# Rich text editor: widget roadmap

> **Issue:** [#781](https://github.com/KenSuenobu/rust-pushrod/issues/781) (extra-widgets 7.7) · **Epic 7:** Application widgets · **Milestone:** X4: application widgets · **Size:** L
> **Crate:** `pushrod-extra-widgets` · **User docs:** `pushrod-docs/docs/extra-widgets/rich-text-editor.md` · **Overview:** [extra widgets roadmap](../ROADMAP_EXTRA_WIDGETS.md) · **Rules:** [design philosophy](../../DESIGN_PHILOSOPHY.md)

This file is the specification for this widget: what it is, what it does, how it looks, and how it responds. To change it, edit this file in a pull request (and its mockup in [`docs/mockups/generate_extra_widgets.py`](../mockups/generate_extra_widgets.py) if the picture changes), then bring the issue in line. If this file and the issue disagree, this file wins.

## What it is

An editable rich text area: bold, italic, underline, fonts and sizes, colors, lists, links, images, with undo.

Notes, mail and document apps need formatted editing; the [rich text view](rich-text-view.md) is read-only.

*Ideas from:* Qt's QTextEdit, GTK's text view with tags, the Windows rich edit control and Delphi's TRichEdit, macOS's NSTextView, and the small editors built on them: WordPad and TextEdit. Names, look, and behavior are Pushrod's own.

## What it does

`RichTextEditor` is the rich text view made editable. It is the editing area only: it has no toolbar. An application puts its own buttons or menus beside it and has them call the editor's methods.

- **The document.** A `Document` is a list of `Paragraph`s: body text, a heading, a bulleted or numbered list item (nested up to seven steps), a code block, or a rule, aligned leading, centered, or trailing. A paragraph is a list of `Run`s: text in one `CharStyle` (bold, italic, underline, code, a font family, a size, a color, a link) or an `Image`. `Document::from_blocks` and `to_blocks` convert from and to the rich text view's blocks.
- **Editing.** Typed text goes in at the caret in the style there, replacing the selection. Return starts a paragraph, or the next item in a list; Return in an empty item ends the list. Shift+Return starts a line within the paragraph. Backspace and Delete erase, by word with Ctrl; Backspace at the start of a heading or list item makes it body text.
- **Formatting.** `toggle_bold`, `toggle_italic`, `toggle_underline`, `toggle_code`, `set_font_family`, `set_font_size`, `set_color`, and `set_link` apply to the selection, or with no selection to the text typed next. `set_kind`, `set_alignment`, `indent`, and `outdent` apply to every paragraph the selection touches. Ctrl+B, Ctrl+I, and Ctrl+U work from the keyboard, and Tab and Shift+Tab nest a list item. `format()` and `paragraph()` say what is at the caret, for a toolbar to show.
- **Undo and redo.** Every edit is one step, typed or made by a method; a run of typing is one step. Ctrl+Z undoes, Ctrl+Y or Ctrl+Shift+Z redoes; the last 200 steps are kept.
- **The clipboard.** Ctrl+C and Ctrl+X put the selected text on the system clipboard as plain text, and the application's editors remember its formatting: Ctrl+V in any of them pastes it formatted. Text copied anywhere else, and Ctrl+Shift+V, paste plain.
- **Import and export.** Markdown (`markdown`, `set_markdown`, `to_markdown`) and HTML (`html`, `set_html`, `to_html`). The Markdown subset is headings, bold, italic, code, links, images, nested lists, code blocks, and rules: what the editor writes, it reads back the same. Markdown leaves out underline, fonts, sizes, colors, alignment, and image sizes; HTML keeps them.
- **Moving and selecting.** The arrows, Home and End (the document's ends with Ctrl), Page Up and Page Down, by word with Ctrl, selecting with Shift; a click places the caret, a drag selects, a double-click selects a word, a triple-click a paragraph, and Ctrl+A everything.
- **Read-only.** `read_only(true)` lets the user move, select, and copy, and change nothing.

## How it looks

Each image shows the widget step by step; blue notes name the event emitted. The buttons above the editor are the application's own.

![7.7: Rich text editor](../mockups/xw-7.7-1.png)

Drawn flat, in the standard Pushrod style, as the rich text view is: a white fill, a one-pixel frame, black text, larger bold headings, bullets and numbers for list items, links underlined in the link color, and a standard scroll bar along the right edge; selected text is inverted, and the caret is a one-pixel line. No bevels, gradients, shadows, glass, or rounded corners.

## How it responds

### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `TextChanged { id }` | The user changed the document | `on_text_change(id, ..)` |
| `SelectionChanged { id }` | The caret, the selection, or the format at the caret changed | `on_selection_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

### Shared behavior

Like every Pushrod widget, it gets these from the core rather than implementing them itself:

- behavior flags and visual states ([Pushrod 1.1](https://github.com/KenSuenobu/rust-pushrod/issues/19))
- per-state appearance ([Pushrod 1.17](https://github.com/KenSuenobu/rust-pushrod/issues/104))
- keyboard focus, Tab order, Return/Escape ([Pushrod 1.4](https://github.com/KenSuenobu/rust-pushrod/issues/20))
- callbacks registered by widget ID ([Pushrod 1.6](https://github.com/KenSuenobu/rust-pushrod/issues/22))
- custom application events with payloads ([Pushrod 1.13](https://github.com/KenSuenobu/rust-pushrod/issues/78))
- engine events for every internal action ([Pushrod 9.10](https://github.com/KenSuenobu/rust-pushrod/issues/109))

## Acceptance criteria

- [x] Styles, lists and links can be applied and undone
- [x] Copy and paste keep formatting between two editors
- [x] Markdown round-trips for the supported subset

## Depends on

Extra widgets: 4.15 ([#308](https://github.com/KenSuenobu/rust-pushrod/issues/308)), the rich text view.

## Implementation notes

- **Crate:** `pushrod-extra-widgets`, using only the public APIs of `pushrod` and `pushrod-widgets`.
- **Modules:** `pushrod-extra-widgets/src/rich_text_editor.rs (new)`, with the document, Markdown, HTML, and layout in `src/rich_text_editor/`; `pushrod-docs`
- **Drawing:** paints into its own GPU texture only when invalidated; frames are composed by blitting. No OS-native controls.
- **Documentation:** full doc headers on every non-private item, and the user page in the same pull request.
