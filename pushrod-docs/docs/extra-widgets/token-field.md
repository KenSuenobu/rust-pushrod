---
sidebar_position: 4.991
title: Token field
description: "A text field whose entries become removable tokens: tags, recipients, or filters, with optional suggestions."
---

# Token field

Tags, recipients, keywords, and filters are short lists of values typed one after another. A plain text field with commas gives no feedback, and no way to remove one entry. `TokenField` (module `pushrod_extra_widgets::token_field`, registered as `extra.token_field`) turns each entry into a token: a flat box with the text and a small x.

![A Tags field in five states: typing "sd" after the tokens rust and gui; a list below the text offering sdl2, highlighted, and sdl3; a new token sdl2 after Return or a comma; that token selected, drawn white on black, after Backspace; and five tokens wrapped onto a second line](/img/screenshots/token-field.png)

```mermaid
stateDiagram-v2
    [*] --> Typing
    Typing --> Typing: Return, Tab, or separator (TokensChanged)
    Typing --> Selected: Backspace or Left at the start, or click a token
    Selected --> Typing: Backspace (TokensChanged)
    Selected --> Typing: type, Escape, or Right past the last token
    Selected --> Selected: Left, Right, or drag (TokensChanged)
```

## Creating one

```rust checked title="src/tags.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::token_field::{TokenField, TokenFieldCallbacks};

/// Adds a field for a note's tags.
///
/// # Arguments
///
/// * `engine` - The engine to add it to, whose state is the tags.
pub fn build(engine: &mut Engine<Vec<String>>) {
    let tags = engine.add_widget(
        TokenField::new()
            .tokens(["rust", "gui"])
            .suggestions(["sdl2", "sdl3", "widgets"])
            .unique(true)
            .at(70, 14),
    );

    engine.on_tokens_change(tags, |saved, ui, id| {
        if let Some(field) = ui.widgets().get_as::<TokenField>(id) {
            *saved = field.get_tokens().to_vec();
        }
    });
}
```

| Method | Does |
|---|---|
| `tokens([..])`, `set_tokens([..])` | Sets the tokens. They are taken as they are, and no event is emitted. |
| `get_tokens()` | The tokens, first to last, without text that is still being typed. |
| `suggestions([..])`, `set_suggestions([..])` | Sets what is offered while typing. |
| `separators(",;")` | The characters that end a token. The default is a comma; with none, only Return and Tab do. |
| `validate(\|text\| ..)` | A rule for what the user can add: return `false` to refuse it. |
| `unique(true)` | Refuses a token that is there already, and stops suggesting it. Upper and lower case differ. |
| `at`, `size` | Position and size. The default is 254 by 32, one line. |

## Using it

| Input | What happens |
|---|---|
| **Return**, **Tab**, or a separator | The text becomes a token, without the spaces around it. Without text, Return and Tab do what they do in any form. |
| Paste | The text is split at the separators. What follows the last one stays as text. |
| **Backspace** with the caret at the start | Selects the last token; again removes it. |
| **Left** and **Right** | Move across the tokens, and back into the text. |
| Click a token | Selects it. **Backspace** or **Delete** removes it. |
| Click a token's x | Removes it. |
| Drag a token | Moves it to where the line shows. **Escape** cancels. |

A refused entry stays in the field as text, to be corrected. Text is also kept when the field loses the focus, and is no token until the user makes it one.

**Suggestions** that start with the text, in upper or lower case, open in a list below it, or above when there is no room below. **Up** and **Down** move the highlight; **Return**, **Tab**, or a click takes the highlighted one; **Escape** closes the list. A separator always takes the text as typed.

**Height.** The tokens wrap onto more lines, and the field grows and shrinks with them. The height given with `size` is the smallest: 32 pixels show one line, and each other line takes 26 more. In a [layout](../layouts/flow.md), the widgets around the field move to make room; elsewhere, leave room below it.

## Forms

| Property | Type | Default |
|---|---|---|
| `separators` | text, the characters that end a token | `,` |
| `unique` | bool | `false` |
| `suggestions` | text, entries separated by a separator | empty |
| `tokens` | text, entries separated by a separator | empty |

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `TokensChanged { id }` | The user adds, removes, or moves a token | `on_tokens_change(id, \|state, ui, id\| ..)`; read the tokens with `get_tokens` |

The text field and the list are the parts `field` and `list`, which an application can retrieve.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Token Field**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: macOS NSTokenField, tag modes of Ant Design's Select and Material's Autocomplete, Fluent's tag picker, Flutter's input chips. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
