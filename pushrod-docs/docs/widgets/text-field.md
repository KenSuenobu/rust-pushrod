---
sidebar_position: 15
title: Text Field
description: Single-line text entry with a caret, selection, clipboard, input masks, validators, numeric presets, and accessory buttons.
---

# Text Field

`TextField` (module `pushrod_widgets::text_field`): a single line of editable text. It has a blinking caret, a selection, clipboard shortcuts, a maximum length, a placeholder, and a password mode. Input can be restricted with a **mask** (`"99/99/9999"`) or a **validator**, and `IntegerField` and `NumberField` build fields that accept numbers in a range. A field can also show small glyph buttons, called **accessories**, inside its edit area.

![A Text Field tile: a Name field holding Jane, a Date field with a mask, a search field, and a disabled field](/img/screenshots/text-field.png)

![A Text Field tile: a password with its eye, an Age field limited to 0 to 120, and a four-character code with a clear button](/img/screenshots/text-field-restricted.png)

## Creating it

```rust checked title="src/form.rs"
use pushrod_widgets::text_field::{Accessory, IntegerField, TextField};

/// A fictional sign-up form: name, date of birth, age, password and a search box.
pub fn fields() -> Vec<TextField> {
    vec![
        TextField::new().at(20, 20).size(260, 26).with_label("Name:").placeholder("Your name"),
        TextField::new().at(20, 54).size(260, 26).with_label("Born:").with_mask("99/99/9999"),
        IntegerField::range(0, 120).at(20, 88).size(260, 26).with_label("Age:"),
        TextField::new()
            .at(20, 122)
            .size(260, 26)
            .with_label("Password:")
            .password()
            .with_trailing(Accessory::RevealPassword),
        TextField::search().at(20, 156).size(260, 26),
    ]
}
```

Listen for edits with the engine, and read the text with `ui.get`:

```rust checked title="src/listen_field.rs"
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod_widgets::text_field::TextField;

/// The application state: the last text the user finished editing.
#[derive(Default)]
pub struct Form {
    pub name: String,
    pub edits: u32,
}

/// Counts the edits, and keeps the text when editing finishes.
pub fn listen() -> Engine<Form> {
    let mut engine: Engine<Form> = Engine::new(size(300, 100), 30);
    let id = engine.add_widget(TextField::new().at(20, 20).size(240, 26));

    engine.on_text_change(id, |form, _ui| form.edits += 1);
    engine.on_editing_finished(id, move |form, ui| {
        if let Some(field) = ui.get::<TextField>(id) {
            form.name = field.text();
        }
    });
    engine
}
```

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `TextField::new()` | none | an empty field | Creates the field. |
| `TextField::search()` | none | none | The search preset: a magnifier at the leading edge, a clear button at the trailing edge, and the placeholder `Search`. |
| `IntegerField::range(min, max)` | `i64`, `i64` | required | A field that accepts only whole numbers in the range (a `-` only if the range has negatives). Read with `value_i64()`. |
| `NumberField::range(min, max, decimals)` | `f64`, `f64`, `usize` | required | A field that accepts only decimal numbers in the range, with at most `decimals` digits after the point. Read with `value_f64()`. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper left-hand corner, relative to the parent. |
| `size(w, h)` | `u32`, `u32` | `200, 26` | Width and height in pixels, label and focus ring included. See [Size and focus ring](#size-and-focus-ring). |
| `with_label(text)` | `String` | none | A label to the left of the edit area. |
| `placeholder(text)` | `String` | none | Gray text shown while the field is empty. |
| `with_text(text)` | `&str` | empty | The starting text. Skips the mask, validator and events. |
| `max_length(n)` | `usize` | none | The most characters allowed. Ignored with a mask. |
| `password()` | none | off | Draws each character as a bullet `•` (`*` if the font has none); copy and cut do nothing. See [Password fields](#password-fields). The input method is turned off while it has the focus; see [Input methods](#input-methods-ime). |
| `masked_input_method(setting)` | `MaskedInputMethod` | `Off` | Whether a password field keeps the input method: `Off` turns it off, `On` keeps it on as in a normal field (the field still hides the composition). No effect on other fields. Also the `masked_input_method` property (`"off"` or `"on"`). |
| `masked_word_stops(stops)` | `bool` | `false` | `true` lets the word keys and double click stop between words while a password is hidden. |
| `masked_copy(allowed)` | `bool` | `false` | `true` lets Copy and Cut work in a password field, hidden or revealed. |
| `caps_lock_warning(on)` | `bool` | `true` with `password()`, otherwise `false` | Shows the [Caps Lock indicator](#caps-lock-warning) while the field has the focus and Caps Lock is on. Any field may turn it on. |
| `key_bindings(bindings)` | `KeyBindings` | the engine's (`KeyBindings::platform()`) | Gives this field its own [key bindings](#key-bindings), in place of the engine's. Also the `key_bindings` property (`"default"`, `"pc"` or `"mac"`; `"custom"` once changed with the methods below, and read only). |
| `bind_key(key, modifiers, command)` | `Key`, `Modifiers`, `EditCommand` | none | Binds a key to a command in this field only. |
| `unbind_key(key, modifiers)` | `Key`, `Modifiers` | none | Makes a key do nothing in this field only. |
| `rebind_key(command, key, modifiers)` | `EditCommand`, `Key`, `Modifiers` | none | Moves a command to one key in this field only: the command's other keys stop running it here. |
| `with_mask(template)` | `&str` | none | Restricts the text to a mask. Replaces any validator. |
| `with_validator(v)` | `impl Validator` | none | Restricts the text with your own rules. Replaces any mask. |
| `with_leading(accessory)` / `with_trailing(accessory)` | `Accessory` | none | Puts a button inside the edit area, at the left or right edge. |

## Size and focus ring

The edit area is inset two pixels on every side of the field's bounds. While the field has the keyboard focus, a solid one-pixel ring is drawn at the bounds, so you see the edit area's border, a one-pixel gap, and the ring. Focusing never moves the edit area. The ring surrounds the edit area only, not the label.

With the default font a field needs to be at least **26 pixels high** (a 22 pixel edit area); a shorter one clips its text. To put the edit area exactly on a rectangle in a layout of your own, give the field that rectangle grown by two pixels on each side.

With the default (transparent) color, the parent shows in the gap and around the edit area. Set an opaque color with `set_color` to fill them instead.

## Caps Lock warning

While a password field has the keyboard focus and Caps Lock is on, it draws an indicator, an up-pointing triangle over a short bar (14 × 16 pixels, in the dark gray of the accessory pictures), inside the trailing edge of the edit area and before any trailing accessory. The text never runs underneath it.

- It shows as soon as the field gains the focus if Caps Lock is already on, follows the key while the field is focused, and hides when the focus leaves.
- While it shows, the field's accessibility description includes "Caps Lock is on" (after the tooltip text, if there is one).
- A field too narrow to fit it beside its leading accessory, or less than 21 pixels high, goes without.
- A tooltip on the indicator will come with [tooltips](https://github.com/KenSuenobu/rust-pushrod/issues/77); until then it has none.

`caps_lock_warning(false)` turns it off, and `caps_lock_warning(true)` turns it on for a field that is not a password field. The setting is also the `caps_lock_warning` [property](../forms/property-introspection.md). The state comes from the backend through `EventCtx::caps_lock()`, so your own widgets can use it too.

## Methods

| Method | Does |
|---|---|
| `text()` | The text the user typed (never the bullets of a password). |
| `set_text(&str)` | Replaces the text, puts the caret at the end, emits no event, and skips the mask and validator. |
| `selected_text()` / `caret()` | The selection, and the caret position in characters. |
| `validity()` | `Valid`, `Intermediate` or `Invalid`, judged by the mask or validator (`Valid` with neither). |
| `value_i64()` / `value_f64()` | The text as a number, or `None`. |
| `is_revealed()` | Whether a password field is showing its characters. |
| `get_masked_input_method()` / `set_masked_input_method(setting)` | Whether a password field keeps the input method (`MaskedInputMethod::Off` or `On`). |
| `text_input_purpose()` | What the engine passes to the backend: `TextInputPurpose::Text`, or `PasswordHidden` / `PasswordVisible` for a password with the input method off. |

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, `is_enabled`/`set_enabled`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md).

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| `Event::TextChanged { id }` | After every edit: typing, deleting, cutting, pasting, and the clear button. Not after `set_text`, and not while an input method is composing (only when the composition is committed). | `engine.on_text_change(id, ..)` |
| `Event::EditingFinished { id }` | The user presses Return, or the field loses the keyboard focus. Validate here. | `engine.on_editing_finished(id, ..)` |
| `Event::KeyPressed { id, key, modifiers, repeat }` | A key goes down while the field has the focus. | `engine.on_key_press(id, ..)` |
| `Event::AccessoryClicked { id, which }` | A search or custom accessory is clicked; `which` is `AccessorySide::Leading` or `Trailing`. Clear and reveal act on their own and do not send it. | `engine.on_event(..)` |
| `Event::FocusGained` / `FocusLost { id }` | Keyboard focus moves to or from it. | `engine.on_focus_change(id, ..)` |

Return is not consumed, so a default button in the same dialog still activates.

## Input methods (IME)

With an input method (Chinese, Japanese, Korean, ...) the field shows the composition text underlined at the caret, and the input method's own selection with a thicker underline. The composition is not part of `text()` and sends no `TextChanged` until it is committed. A password field never shows a composition. The field reports its caret so the operating system's candidate window appears beside it and follows it. See [Text input and IME](../guides/text-input-and-ime.md).

A **password field turns the input method off** while it has the focus: it reports `TextInputPurpose::PasswordHidden` (or `PasswordVisible` once revealed), so the engine sends no caret position and the backend turns the input method off where the platform allows it; keys type Latin letters directly. On macOS, secure event input is on while the password is hidden (`Engine::set_secure_input`, on by default). Moving the focus to a normal field turns the input method back on. For passwords that need an input method, use `masked_input_method(MaskedInputMethod::On)`: the field reports `Text` and behaves as before, still hiding the composition. What each platform can do under SDL2 is in [Password fields: SDL2 and SDL3](../guides/text-input-and-ime.md#password-fields-sdl2-and-sdl3).

## Keys and mouse

With the keyboard focus (click it, or Tab to it) the field looks each key up in its [key bindings](#key-bindings). These are the defaults:

| Key | Windows and Linux | macOS |
|---|---|---|
| Left, Right | Move the caret; with a selection and no Shift, collapse it to that edge. | Same. |
| Move by word | Ctrl+Left, Ctrl+Right | Option+Left, Option+Right |
| Start or end of line | Home, End | Cmd+Left, Cmd+Right, Home, End; Ctrl+A, Ctrl+E |
| Extend the selection | The same keys with Shift. | Same. |
| Backspace, Delete | Remove a character, or the selection. | Same. |
| Delete a word | Ctrl+Backspace, Ctrl+Delete | Option+Backspace, Option+Delete |
| Delete to the start or end of the line | none | Cmd+Backspace, Ctrl+K (to the end) |
| Select all | Ctrl+A | Cmd+A |
| Copy, cut, paste | Ctrl+C, Ctrl+X, Ctrl+V; Ctrl+Insert, Shift+Delete, Shift+Insert | Cmd+C, Cmd+X, Cmd+V |
| Undo, redo | Ctrl+Z; Ctrl+Y or Ctrl+Shift+Z | Cmd+Z; Cmd+Shift+Z |
| Return | Emits `EditingFinished`. | Same. |

In a hidden password, a word key goes to the start or end, and a word delete removes everything before or after the caret. Keys that are not bound do nothing in the field: Alt+Left on Windows and Linux does not move the caret, and the key goes on to the rest of the window.

| Mouse | Does |
|---|---|
| Click | Focuses the field and places the caret. |
| Drag | Selects from the press to the pointer. |
| Double click | Selects a word (in a hidden password, everything). |
| Triple click | Selects everything. |

## Key bindings

The field does not match keys itself. It asks the key bindings (`pushrod::text::KeyBindings`) which `EditCommand` a key press runs, so each platform keeps its own conventions and an application can change them.

```mermaid
flowchart LR
    K[Key press] --> F{Field has its own bindings or changes?}
    F -- yes --> O[Field bindings, then its bind_key, unbind_key and rebind_key changes]
    F -- no --> E[Engine bindings: KeyBindings::platform or Engine::set_key_bindings]
    O --> L{Ctrl and Alt both held?}
    E --> L
    L -- "yes: AltGr" --> T[Not a command: the text event types the character]
    L -- no --> C[EditCommand]
    C --> R[Move, select, delete, copy, cut, paste]
    C --> U[Undo and redo: the engine's Undo and Redo actions]
```

- **Presets.** `KeyBindings::pc()` (Windows and Linux), `KeyBindings::mac()` (macOS, with the Emacs keys), and `KeyBindings::platform()`, which picks by `target_os` and is the default.
- **Commands.** `EditCommand` is `Move(motion)`, `Select(motion)` (a `Motion` is `Left`, `Right`, `WordLeft`, `WordRight`, `LineStart` or `LineEnd`), `DeleteBack`, `DeleteForward`, `DeleteWordBack`, `DeleteWordForward`, `DeleteToLineStart`, `DeleteToLineEnd`, `SelectAll`, `Copy`, `Cut`, `Paste`, `Undo` and `Redo`.
- **The whole application.** `Engine::set_key_bindings(bindings)` replaces the bindings for every text field. Change a preset with `bind`, `unbind`, `unbind_command` and `rebind` before passing it in.
- **One field.** `key_bindings(..)` gives the field a set of its own; `bind_key`, `unbind_key` and `rebind_key` change single keys, on top of the engine's bindings. Other fields are not affected.
- **AltGr.** On Windows, AltGr arrives as Ctrl+Alt, and on Polish, German and other layouts AltGr+C or AltGr+V types a character. `KeyBindings::pc()` turns the AltGr guard on, so a press with both Ctrl and Alt is never a command and the character from the text event is typed. `KeyBindings::mac()` leaves it off, because Option is not AltGr there. `set_altgr_guard` changes it.
- **Undo and redo.** The field does not keep its own history. `Undo` and `Redo` run the engine's Undo and Redo actions (`Engine::add_undo_actions`), so the field's edits stay on the one undo stack. Without those actions they do nothing.
- **Menus.** `MenuItem::edit_command(command, engine.key_bindings())` fills a menu item's shortcut text from the active bindings, so macOS shows `Cmd+C` and the others show `Ctrl+C`.

```rust
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::input::{Key, Modifiers};
use pushrod::text::{EditCommand, KeyBindings};
use pushrod_widgets::text_field::TextField;

let mut engine: Engine<()> = Engine::new(size(400, 200), 30);

// Every field in the application uses the macOS keys.
engine.set_key_bindings(KeyBindings::mac());

// This one field selects all with F2 instead.
engine.add_widget(
    TextField::new()
        .rebind_key(EditCommand::SelectAll, Key::F(2), Modifiers::empty())
        .at(10, 10),
);
```

Try it on the Showcase **Text Field** page: the *Mac keys* field uses the macOS bindings on any platform, the *F2 selects* field has Select All on F2, and the property panel's `key_bindings` setting cycles a field through `default`, `pc` and `mac`.

## Password fields

While a password is hidden, its text counts as **one word**. If the word commands stopped at spaces and symbols, the caret would show through the bullets how long each part of the secret is and where its separators are.

| Action, with `ab-cd ef` hidden | Result |
|---|---|
| Alt or Ctrl with Left, Right | The caret goes to the start or end; with Shift, it selects to there. |
| Alt or Ctrl with Backspace, Delete | Removes everything before or after the caret, with one `TextChanged`. |
| Double click | Selects everything, like a triple click. |
| Left, Right, Backspace, Delete alone | One character, as in any field. |
| Copy, Cut | Nothing happens. |

Revealing the password with the `RevealPassword` accessory brings the word stops back until it is hidden again. A screen reader is only ever given one `*` for each hidden character.

Two settings relax these rules. Both are off by default, and both are properties (`masked_word_stops` and `masked_copy`) that you can also set by name with `set_property`:

- `masked_word_stops(true)` stops between words even while the password is hidden.
- `masked_copy(true)` lets Copy and Cut put the real characters on the clipboard. Without it a password field refuses both, revealed or not.

A [mask](#masks-and-validators) template combined with `password()` still steps over the template's literals as you type. The application defines the template, not the secret, so this shows nothing about it. A mask's rule that only the end of the text can be deleted still applies.

## Masks and validators

A mask is a template. `9` is a digit, `A` a letter, `X` any character, and any other character is a **literal** that is filled in as you type.

| Typed into `99/99/9999` | Text becomes |
|---|---|
| `12` | `12` |
| `122` | `12/2` (the slash is filled in) |
| `12/` | `12/` (typing the literal is accepted too) |
| `1a` | `1` (the letter is refused) |

Inside a mask a typed character overwrites the one at the caret and hops over literals. Only the end of the text can be deleted.

A validator implements `Validator::validate(&str) -> Validity`:

| Result | Meaning |
|---|---|
| `Valid` | Acceptable as it stands. |
| `Intermediate` | Not acceptable yet but could become so (`1` for a range of 10 to 20). Allowed while typing. |
| `Invalid` | Can never become acceptable. The edit that produced it does not happen. |

```rust checked title="src/validator.rs"
use pushrod_widgets::text_field::TextField;
use pushrod_widgets::text_field::validate::{Validator, Validity};

/// Accepts only lowercase letters.
#[derive(Debug)]
pub struct Lowercase;

impl Validator for Lowercase {
    fn validate(&self, text: &str) -> Validity {
        if text.chars().all(|c| c.is_ascii_lowercase()) {
            Validity::Valid
        } else {
            Validity::Invalid
        }
    }
}

/// A fictional username field.
pub fn username() -> TextField {
    TextField::new().with_validator(Lowercase)
}
```

## Accessories

An `Accessory` is a square button drawn inside the edit area. The text is clipped to the room between the accessories, so it never runs underneath one.

| Accessory | Looks like | Clicking it |
|---|---|---|
| `Clear` | A white cross on a light gray disc, shown only while the field has text | Clears the text and emits `TextChanged`. |
| `Search` | A magnifier: a ring with a thick handle | Emits `AccessoryClicked`; ignore it to leave the magnifier decorative. |
| `RevealPassword` | An almond-shaped eye with a dark iris (struck through while revealed) | Shows or hides a password field's characters. |
| `Custom(char)` | The character | Emits `AccessoryClicked`. |

The pictures are drawn by hand from fills and lines (module `text_field::glyphs`), so they look the same in every font.

## How editing works

```mermaid
flowchart TD
    A[Typed character or paste] --> B{Mask or validator?}
    B -- no --> C[Insert at the caret, replacing the selection]
    B -- mask --> D[Fill literals, check the slot]
    B -- validator --> E[Judge the new text]
    D --> F{Fits?}
    E --> F
    C --> G{Within max length?}
    F -- no --> R[Refused: nothing changes, no event]
    G -- no --> R
    F -- yes --> T[TextChanged]
    G -- yes --> T
```

## Notes

- Losing the keyboard focus releases the selection (the caret position is kept).
- The caret blinks on the core's animation ticks (`Event::Tick`) while the field has the focus, and the field asks for the next tick itself.
- Copy and paste go through the engine to the system clipboard. A copy is written when the pass ends. The clipboard is **read only when the user pastes**: Ctrl+V or Cmd+V calls `ctx.request_paste()`, the engine reads the clipboard once right after that key press (before the next key in the same batch, so Ctrl+V then Return submits the pasted text), and the field inserts the `Event::PasteText` it gets back. A focused field, a password field included, never reads the clipboard in the background, so macOS shows no clipboard access alert. There is no setting for this.

```mermaid
sequenceDiagram
    participant U as User
    participant F as TextField
    participant E as Engine
    participant B as Backend
    U->>F: Ctrl+V or Cmd+V
    F->>E: ctx.request_paste()
    E->>B: clipboard_text(), once
    B-->>E: text
    E->>F: Event::PasteText { id, text }
    F->>F: insert at the caret, TextChanged
```
- Positions are counted in characters, not bytes. Input-method composition arrives with [1.19](https://github.com/KenSuenobu/rust-pushrod/issues/112); plain typing works now.
- Colors set with `set_style` override the edit area's background, the border, accessories and Caps Lock indicator (`border_color`), and the text (`foreground`). The field draws its own focus ring in the border color, so it has no [dotted focus outline](../concepts/widget-behavior-flags-and-visual-states.md#the-focus-outline); the dimmed look of a disabled field is drawn by the core.
- `Event::AccessoryClicked` and `AccessorySide` are part of the core event vocabulary (see the [event reference](../events/event-reference.md)).

## Planned

This widget does not declare a mnemonic yet. Put a `_` in a [Text](text.md) label beside it to give it one: Alt plus the letter focuses it. See [Keyboard mnemonics](../concepts/keyboard-mnemonics.md).
