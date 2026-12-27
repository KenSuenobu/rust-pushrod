---
sidebar_position: 4.985
title: Character picker
description: "A searchable grid of characters by block, with a preview and code point."
---

# Character picker

Writers and developers need symbols that aren't on the keyboard: arrows, dashes, accented letters, math. `CharacterPicker` (module `pushrod_extra_widgets::character_picker`, registered as `extra.character_picker`) lists them by block, finds them by name, and keeps the ones used last at hand.

![A character picker: the Arrows block chosen, a Search names field, a grid of arrows with the rightwards arrow selected, a Recent row with a dash, an ellipsis, and a bullet, and a preview with a large arrow, RIGHTWARDS ARROW, and U+2192 above an Insert button](/img/screenshots/character-picker.png)

```mermaid
flowchart LR
    Block["Choose a block"] --> Grid
    Search["Search names"] --> Grid
    Grid -->|click or arrow keys| Preview
    Recent -->|click| Preview
    Preview -->|"Insert, Return, Space, or double-click"| Chosen["CharacterChosen"]
    Chosen --> Recent
```

## Creating one

```rust checked title="src/symbols.rs"
use pushrod::engine::Engine;
use pushrod::font::Font;
use pushrod_extra_widgets::character_picker::{CharacterPicker, CharacterPickerCallbacks};

/// Adds a picker that writes the characters inserted at the end of a text.
///
/// # Arguments
///
/// * `engine` - The engine to add it to, whose state is the text.
pub fn build(engine: &mut Engine<String>) {
    let picker = engine.add_widget(
        CharacterPicker::new(Font::default())
            .value('é')
            .recent(['—', '…', '•'])
            .at(20, 20),
    );

    engine.on_character_choose(picker, |text, _ui, _id, ch| text.push(ch));
}
```

| Method | What it does |
|---|---|
| `CharacterPicker::new(font)` | A picker of 480 by 250 pixels that shows Latin-1. The font's family and style draw the characters; its size is not used. |
| `.value(ch)`, `set_value(ch)`, `get_value()` | The character in the preview. Setting it shows its block; a character the picker doesn't have changes nothing. |
| `.recent(characters)`, `get_recent()` | The characters used last, the newest first, at most seven. Keep them when your application closes, and pass them in when it starts. |
| `.at(x, y)`, `.size(w, h)` | Position and size. Each 34 pixels more add a column or a row to the grid. |

## The font

The built-in Open Sans has the letters, but few symbols and no arrows. The cell of a character the font doesn't have stays empty; its name is still shown. To draw the symbols, do one of these:

- [Register a font](../concepts/text-and-fonts.md#using-your-own-font) that has them, such as DejaVu Sans, and pass it to `CharacterPicker::new`.
- Turn on the `parley` feature, which takes missing characters from the system's fonts.

Use the font of the text the characters go into, so that the user sees what they will get.

## Finding a character

The blocks are Latin-1, Latin Extended, Greek, Cyrillic, Punctuation, Superscripts, Currency, Letterlike, Number forms, Arrows, Math, Technical, Box drawing, Block elements, Shapes, Symbols, and Dingbats: about 2200 characters. Only the rows in view are drawn, so a large block costs no more than a small one.

A search looks through **every** block, so the block chooser is empty meanwhile. It finds the names that have each of the words, in any order: `arrow right` finds `RIGHTWARDS ARROW`. Names with the words side by side, as typed, come first, and the first character found is selected, so Return inserts it. Choosing a block, or emptying the field, ends the search.

The names are the official Unicode ones, in English.

## Mouse and keyboard

| Input | What happens |
|---|---|
| Click a character | Shows it in the preview |
| Double-click a character | Inserts it |
| Arrow keys, Page Up, Page Down, Home, End in the grid | Move to another character, and scroll to it |
| Space in the grid or on a recent character | Inserts it |
| Return, or click **Insert** | Inserts the character in the preview |

**Insert** is a default button, so Return works from the search field too. It is disabled while a search finds nothing.

## Parts

The widget is a composite; get a part with `part(name)` to change it, such as to translate the button.

| Part | Widget |
|---|---|
| `blocks` | [`ChoiceButton`](../widgets/choice-button.md) |
| `search` | [`TextField`](../widgets/text-field.md) |
| `grid`, `recent` | The characters, drawn by the picker |
| `scroll` | [`ScrollBar`](../widgets/scroll-bar.md), hidden when every row fits |
| `insert` | [`Button`](../widgets/button.md) |

In a form file, `extra.character_picker` takes the common properties, `font_family`, `font_style` (`regular`, `italic`, `bold`, or `bold italic`), `value` (one character), and `recent` (characters, one after the other).

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `CharacterChosen { id, ch }` (a custom event) | The user inserts a character | `on_character_choose(id, \|state, ui, id, ch\| ..)`, from `CharacterPickerCallbacks` |

Looking through the characters emits nothing.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Character Picker**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: KDE KCharSelect, the Windows Character Map, the macOS character viewer, GTK's emoji chooser. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
