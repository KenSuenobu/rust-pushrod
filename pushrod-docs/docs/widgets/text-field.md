---
sidebar_position: 15
title: Text Field
description: Single-line text entry with a caret, selection, clipboard, paste as one edit, input masks, validators, numeric presets, and accessory buttons.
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
| `max_length(n)` | `usize` | none | The most characters allowed, counted as the user sees them ([clusters](#characters-are-clusters)), so `max_length(3)` takes three emoji. Applies with a validator too (both must accept the text); ignored with a mask, whose length is its own. |
| `paste_line_breaks(setting)` | `PasteLineBreaks` | `Space` | What a paste does with line breaks: `Space` turns each into a space, `FirstLine` keeps only the first line, `Remove` joins the lines. See [Paste is one edit](#paste-is-one-edit). |
| `paste_overflow(setting)` | `PasteOverflow` | `Truncate` | What a paste longer than `max_length` does: `Truncate` keeps what fits, `Reject` changes nothing. |
| `backspace_by(unit)` | `BackspaceUnit` | `Cluster` | What Backspace removes without a selection: `Cluster` the whole character before the caret, `CodePoint` only its last code point (such as an accent typed after its letter). See [Characters are clusters](#characters-are-clusters). |
| `password()` | none | off | Draws each character (cluster) as one bullet `•` (`*` if the font has none); copy and cut do nothing. See [Password fields](#password-fields). The input method is turned off while it has the focus; see [Input methods](#input-methods-ime). |
| `masked_input_method(setting)` | `MaskedInputMethod` | `Off` | Whether a password field keeps the input method: `Off` turns it off, `On` keeps it on as in a normal field (the field still hides the composition). No effect on other fields. Also the `masked_input_method` property (`"off"` or `"on"`). |
| `masked_word_stops(stops)` | `bool` | `false` | `true` lets the word keys and double click stop between words while a password is hidden. |
| `masked_copy(allowed)` | `bool` | `false` | `true` lets Copy and Cut work in a password field, hidden or revealed. |
| `context_menu(on)` | `bool` | `true` | `false` gives the field no [context menu](#context-menu): a right click, long press, Menu key or Shift+F10 opens nothing from the field. Also the `context_menu` property; `has_context_menu()` reads it. |
| `caps_lock_warning(on)` | `bool` | `true` with `password()`, otherwise `false` | Shows the [Caps Lock indicator](#caps-lock-warning) while the field has the focus and Caps Lock is on. Any field may turn it on. |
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
- The indicator has no [tooltip](tooltip.md) of its own yet. A tooltip set on the field shows over the whole field.

`caps_lock_warning(false)` turns it off, and `caps_lock_warning(true)` turns it on for a field that is not a password field. The setting is also the `caps_lock_warning` [property](../forms/property-introspection.md). The state comes from the backend through `EventCtx::caps_lock()`, so your own widgets can use it too.

## Methods

| Method | Does |
|---|---|
| `text()` | The text the user typed (never the bullets of a password). |
| `set_text(&str)` | Replaces the text, puts the caret at the end, emits no event, and skips the mask and validator. |
| `selected_text()` / `caret()` | The selection, and the caret position in `char`s (code points) from the start. The caret is always on a [cluster](#characters-are-clusters) boundary. |
| `select(range)` | Selects these `char` positions and puts the caret at the end of them, emitting no event. With a mask, typing over a selection inside the text overwrites from its start. |
| `get_backspace_by()` | What Backspace removes without a selection (`BackspaceUnit::Cluster` or `CodePoint`). |
| `validity()` | `Valid`, `Intermediate` or `Invalid`, judged by the mask or validator (`Valid` with neither). |
| `value_i64()` / `value_f64()` | The text as a number, read with the locale's separators (`1.234,56` in `de-DE`), or `None`. |
| `set_number(f64)` | Shows a number in a numeric field with the locale's separators (`1,234.56` in `en-US`), emitting nothing. Returns `false`, leaving the text alone, for a field without a numeric validator. See [Localization](../guides/localization.md). |
| `is_revealed()` | Whether a password field is showing its characters. |
| `get_masked_input_method()` / `set_masked_input_method(setting)` | Whether a password field keeps the input method (`MaskedInputMethod::Off` or `On`). |
| `text_input_purpose()` | What the engine passes to the backend: `TextInputPurpose::Text`, or `PasswordHidden` / `PasswordVisible` for a password with the input method off. |
| `key_bindings(KeyBindings)` / `set_key_bindings(Option<KeyBindings>)` / `get_key_bindings()` | The field's own [key bindings](#key-bindings), in place of the application's. `None` (the default) uses the application's. |
| `bind_key(key, modifiers, EditCommand)` / `unbind_key(key, modifiers)` | Changes one key press in this field only. |
| `insert_text(&str, &mut EventCtx)` | Inserts text at the caret as one edit, as a paste does (see [Paste is one edit](#paste-is-one-edit)). Returns `true` if the text changed. |

## Properties

Besides the [core properties](../forms/property-introspection.md), the field lists these through `properties()` and sets them by name with `set_property`:

| Property | Kind | Default | Values |
|---|---|---|---|
| `text` | text | empty | The text, set as `set_text` does. |
| `paste_line_breaks` | text | `space` | `space`, `first_line`, or `remove`. |
| `paste_overflow` | text | `truncate` | `truncate` or `reject`. |
| `backspace_by` | text | `cluster` | `cluster` or `code_point`. |
| `masked_input_method` | text | `off` | `off` or `on`. |
| `masked_word_stops` | bool | `false` | See [Password fields](#password-fields). |
| `masked_copy` | bool | `false` | See [Password fields](#password-fields). |
| `key_bindings` | text | `application` | `application`, `pc` or `mac`. |
| `caps_lock_warning` | bool | `true` with `password()`, otherwise `false` | Whether the [Caps Lock indicator](#caps-lock-warning) can show. |
| `error_color` | color | `RGB(176, 0, 0)` | The color of the [validation error](#validation-errors) outline and message. |
| `context_menu` | bool | `true` | Whether the field has its [context menu](#context-menu). |

## Validation errors

In a [validated form](../concepts/validation.md) an invalid field gets a two-pixel outline in the error color (`Color::ERROR`, dark red) around its edit box and the message below it in small text, and the message is added to its accessible description. While the message shows, the field is 16 pixels taller; in a [form layout](../layouts/form-layout.md) the rows below move down and the label stays beside the edit box. `validation_message()` returns the message shown, and `error_color(color)` changes the color.

These marks are separate from `with_mask` and `with_validator`, which refuse keystrokes while typing: form validation never changes what can be typed.

![The Email field with a red outline and the message Enter a whole address, like jo@example.com below it](/img/screenshots/form-validation-2.png)

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, `is_enabled`/`set_enabled`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md).

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| `Event::TextChanged { id }` | After every edit: typing, deleting, cutting, pasting, and the clear button. A whole paste sends it **once**. Not after `set_text`, and not while an input method is composing (only when the composition is committed). | `engine.on_text_change(id, ..)` |
| `Event::UndoStepEnded { id }` | Before and after a paste or an input method commit, so the engine records it as one undo step of its own. | `engine.on_event(..)` |
| `Event::EditingFinished { id }` | The user presses Return, or the field loses the keyboard focus. Validate here. | `engine.on_editing_finished(id, ..)` |
| `Event::KeyPressed { id, key, modifiers, repeat }` | A key goes down while the field has the focus. | `engine.on_key_press(id, ..)` |
| `Event::AccessoryClicked { id, which }` | A search or custom accessory is clicked; `which` is `AccessorySide::Leading` or `Trailing`. Clear and reveal act on their own and do not send it. | `engine.on_event(..)` |
| `Event::FocusGained` / `FocusLost { id }` | Keyboard focus moves to or from it. | `engine.on_focus_change(id, ..)` |

Return is not consumed, so a default button in the same dialog still activates.

## Input methods (IME)

With an input method (Chinese, Japanese, Korean, ...) the field shows the composition text underlined at the caret, and the input method's own selection with a thicker underline. The composition is not part of `text()` and sends no `TextChanged` until it is committed. A commit of more than one character is inserted like a paste: one `TextChanged` and one undo step. A password field never shows a composition. The field reports its caret so the operating system's candidate window appears beside it and follows it. See [Text input and IME](../guides/text-input-and-ime.md).

A **password field turns the input method off** while it has the focus: it reports `TextInputPurpose::PasswordHidden` (or `PasswordVisible` once revealed), so the engine sends no caret position and the backend turns the input method off where the platform allows it; keys type Latin letters directly. On macOS, secure event input is on while the password is hidden (`Engine::set_secure_input`, on by default). Moving the focus to a normal field turns the input method back on. For passwords that need an input method, use `masked_input_method(MaskedInputMethod::On)`: the field reports `Text` and behaves as before, still hiding the composition. What each platform does under SDL2 and SDL3 is in [Password fields: SDL2 and SDL3](../guides/text-input-and-ime.md#password-fields-sdl2-and-sdl3).

## Keys and mouse

With the keyboard focus (click it, or Tab to it):

| Key | Does |
|---|---|
| Left, Right | Move the caret; with a selection and no Shift, collapse it to that edge. |
| Home, End | Jump to the start or end. |
| Shift with a movement key | Extend the selection. |
| Backspace, Delete | Remove a character (a whole [cluster](#characters-are-clusters)), or the selection. |
| Return | Emits `EditingFinished`. |

The other editing keys depend on the platform; they are in the table under [Key bindings](#key-bindings). In short: on Windows and Linux, Ctrl moves and deletes by word and Ctrl with `A`, `C`, `X`, `V` selects all, copies, cuts and pastes; on macOS, Option moves and deletes by word and Cmd runs the clipboard keys and goes to the line ends.

| Mouse | Does |
|---|---|
| Click | Focuses the field and places the caret, between two characters, never inside one. |
| Drag | Selects from the press to the pointer. |
| Double click | Selects a word (in a hidden password, everything). |
| Triple click | Selects everything. |
| Right click | Moves the caret if outside the selection, then opens the [context menu](#context-menu). |

The pointer is an I-beam over the edit area and an arrow over a shown accessory, such as the clear button. Typing hides it until the mouse moves; see [Pointer shapes](../events/pointer-shapes.md).

## Characters are clusters

The caret moves, deletes and selects by **user-perceived character**: an extended grapheme cluster, as the platforms' own text fields do. One such character can be several code points (`char`s):

| Text | Code points | In the field |
|---|---|---|
| `é` written as `e` + U+0301 | 2 | One character: the caret never stops between the letter and its accent. |
| A family emoji (man, ZWJ, woman, ZWJ, girl) | 5 | One character: Backspace removes the whole family. |
| A flag (two regional indicators) | 2 | One character: Backspace never leaves half a flag. |
| A Hangul syllable written as separate jamo | 2 or 3 | One character: the caret never stops inside the syllable. |

- **Left, Right, Shift selections and clicks** step over a whole character.
- **Delete and Backspace** remove a whole character. `backspace_by(BackspaceUnit::CodePoint)` makes Backspace remove only the last code point, so an accent typed after its letter can be taken back alone; the caret then moves to the end of the character it is in. Delete and the arrow keys still work by whole character.
- **Word movement** and double click follow the Unicode word boundaries (`can't` and `3.14` are one word each). A hidden password still has no word stops ([Password fields](#password-fields)).
- **Counting:** `max_length` counts characters this way, and a password shows one bullet per character.
- **Positions** (`caret()`, the accessibility selection) are still `char` indexes into `text()`; they always fall between two characters.

The boundary helpers are in `pushrod::text::boundaries` for your own text widgets. See [Clusters and code points](../guides/text-input-and-ime.md#clusters-and-code-points).

## Password fields

While a password is hidden, its text counts as **one word**. If the word commands stopped at spaces and symbols, the caret would show through the bullets how long each part of the secret is and where its separators are.

| Action, with `ab-cd ef` hidden | Result |
|---|---|
| Move by word (Ctrl or Option with Left, Right) | The caret goes to the start or end; with Shift, it selects to there. |
| Delete word (Ctrl or Option with Backspace, Delete) | Removes everything before or after the caret, with one `TextChanged`. |
| Double click | Selects everything, like a triple click. |
| Left, Right, Backspace, Delete alone | One character (cluster), as in any field. |
| Copy, Cut | Nothing happens. |

Revealing the password with the `RevealPassword` accessory brings the word stops back until it is hidden again. A screen reader is only ever given one `*` for each hidden character (cluster), and the selection counted the same way.

Two settings relax these rules. Both are off by default, and both are properties (`masked_word_stops` and `masked_copy`) that you can also set by name with `set_property`:

- `masked_word_stops(true)` stops between words even while the password is hidden.
- `masked_copy(true)` lets Copy and Cut put the real characters on the clipboard. Without it a password field refuses both, revealed or not.

A password field also offers nothing as the primary selection (see [Primary selection](#primary-selection)) unless `masked_copy(true)` is set.

A [mask](#masks-and-validators) template combined with `password()` still steps over the template's literals as you type. The application defines the template, not the secret, so this shows nothing about it. A mask's rule that only the end of the text can be deleted still applies.

## Context menu

A right click, a long press on a touch screen, the Menu key, or Shift+F10 opens the field's menu where the pointer is (for a key, at the field's corner). It is a [context menu](context-menu.md), so it stays inside the window and closes on a press elsewhere, on Escape, or when an item is chosen.

```mermaid
flowchart LR
    A[Right click, long press, Menu key, Shift+F10] --> B[ContextMenuRequested]
    B --> C{context_menu on?}
    C -->|no| D[Nothing opens]
    C -->|yes| E[Caret moves if the click is outside the selection]
    E --> F[Items enabled from the selection, the field and the clipboard]
    F --> G[Menu opens at the pointer]
    G --> H[Item runs its EditCommand]
```

The items run the same [`EditCommand`](#key-bindings) as their keys, so Paste is [one edit](#paste-is-one-edit). The shortcut column reads the active key bindings: `Cmd+C` with the Mac bindings, `Ctrl+C` with the PC ones.

| Item | Runs | Enabled when |
|---|---|---|
| Cut | `Cut` | There is a selection and the field is enabled; in a password field also `masked_copy(true)`. |
| Copy | `Copy` | There is a selection; in a password field also `masked_copy(true)`. |
| Paste | `Paste` | The field is enabled and the clipboard holds text. |
| Delete | `DeleteForward` | There is a selection and the field is enabled. |
| Select All | `SelectAll` | The field has text. |

- A right click outside the selection first moves the caret to the click and drops the selection; one inside it keeps it.
- Opening the menu only asks the system whether the clipboard holds text (`Backend::has_clipboard_text`); it never reads the text, so no pasteboard privacy prompt appears. The text is read only when the user chooses Paste.
- The menu is the field's `menu` part (`MENU_PART`); an item is a [`MenuItem`](menu-bar-and-menus.md).
- An application that sets its own menu on the field with `Engine::set_context_menu` or `on_context_menu` replaces this one: the field offers its menu only when nothing else answers the request.

```rust
use pushrod_widgets::text_field::TextField;

// A field with no context menu of its own.
let code = TextField::new().context_menu(false);

assert!(!code.has_context_menu());
```

## Primary selection

On Linux and the BSDs (X11 and Wayland) there are two clipboards: Ctrl+C and Ctrl+V use the clipboard, and selecting text puts it in the **primary selection**, which a middle click pastes. A `TextField` supports both:

- **Select to copy.** A finished selection is offered as the primary selection: on mouse release after a drag, after a double or triple click, after a Shift+key selection, and after Select All. It is never offered on every drag move. Select `Anytown` and `xclip -selection primary -o` prints `Anytown`.
- **Middle click to paste.** A middle click moves the caret to the click and inserts the primary selection there, as one edit (one `TextChanged`, one undo step). The engine reads the primary selection only in answer to that click.
- **Masked fields** never offer their text unless `masked_copy(true)` is set.

`Engine::set_primary_selection(bool)` turns it on or off (`Engine::primary_selection()` reads it). The default is `true` on Linux and the BSDs and `false` elsewhere, where the backend has no primary selection. With it off, nothing is offered and a middle click does nothing. To try it, open the Showcase's Text Field page, select the City field's text, and middle-click in the Name field.

## Key bindings

The field never matches keys itself. It looks each key press up in a `KeyBindings` map (module `pushrod::text`) and runs the `EditCommand` it finds: a movement (character, word, line start and end, each with a selecting form), a deletion (character, word, to the line start or end), `SelectAll`, `Copy`, `Cut`, `Paste`, `Undo` or `Redo`. The defaults follow the platform:

| Action | Windows and Linux (`KeyBindings::pc()`) | macOS (`KeyBindings::mac()`) |
|---|---|---|
| Move by word | Ctrl+Left / Ctrl+Right | Option+Left / Option+Right |
| Start / end of line | Home / End | Cmd+Left / Cmd+Right, Home / End |
| Delete word | Ctrl+Backspace / Ctrl+Delete | Option+Delete / Fn+Option+Delete |
| Delete to start of line | (none) | Cmd+Delete |
| Select all | Ctrl+A | Cmd+A |
| Copy / cut / paste | Ctrl+C / X / V | Cmd+C / X / V |
| ... and the older keys | Ctrl+Insert, Shift+Delete, Shift+Insert | (none) |
| Undo / redo | Ctrl+Z / Ctrl+Y or Ctrl+Shift+Z | Cmd+Z / Cmd+Shift+Z |
| Emacs keys | (none) | Ctrl+A / Ctrl+E / Ctrl+K (start, end, delete to end) |

Every movement also selects with Shift held (Ctrl+Shift+Left, Option+Shift+Left, Cmd+Shift+Right, Shift+Home, ...). On a Mac keyboard the key labelled Delete is `Key::Backspace`, and Fn+Delete is `Key::Delete`.

| Setting | Default | Does |
|---|---|---|
| `Engine::set_key_bindings(KeyBindings)` | `KeyBindings::platform()`: `mac()` on macOS, `pc()` elsewhere | The bindings of every field in the application. |
| `Engine::bind_key(key, modifiers, command)` / `Engine::unbind_key(key, modifiers)` | none | Adds, replaces or removes one key press for the whole application. |
| `TextField::key_bindings(KeyBindings)` | the application's | The bindings of this field only. Also the `key_bindings` [property](../forms/property-introspection.md): `"application"`, `"pc"` or `"mac"` (`"custom"` when read back for other bindings). |
| `TextField::bind_key(..)` / `TextField::unbind_key(..)` | none | Adds, replaces or removes one key press in this field only, on top of its bindings. |

A `KeyBindings` value is built the same way: `KeyBindings::pc().with(key, modifiers, command)`, `.without(key, modifiers)`, or `bind`, `unbind` and `unbind_command` on a mutable one. `KeyBindings::empty()` starts from nothing.

```rust checked title="src/bindings.rs"
use pushrod::engine::Engine;
use pushrod::input::{Key, Modifiers};
use pushrod::text::{EditCommand, KeyBindings};
use pushrod_widgets::text_field::TextField;

/// Mac keys everywhere in the application, and F2 selects all in one field.
pub fn setup(engine: &mut Engine<()>) {
    engine.set_key_bindings(KeyBindings::mac());

    let field = TextField::new()
        .with_label("Name")
        .bind_key(Key::F(2), Modifiers::empty(), EditCommand::SelectAll);

    engine.add_widget(field);
}
```

**AltGr.** On Windows, AltGr arrives as Ctrl+Alt, and on Polish, German and other layouts AltGr with a letter types a character. With `KeyBindings::pc()`, a key held with both Ctrl and Alt is never a command, so AltGr+V types its character and does not paste. (`KeyBindings::altgr_guard(bool)` turns the rule on or off.)

**Undo and redo.** The `Undo` and `Redo` commands go to the engine's one undo stack: the field calls `ctx.request_undo()` or `ctx.request_redo()`, and the engine triggers its Undo or Redo action (`Engine::add_undo_actions`), or undoes directly when none is bound. The actions `add_undo_actions` makes take their shortcuts from the key bindings and follow them when they change.

**Menus.** `menu::command_label(&bindings, EditCommand::Copy)` gives the label a menu shows for a command, `Cmd+C` with the Mac bindings and `Ctrl+C` with the others; a `MenuItem::from_action` of the Undo and Redo actions shows the right keys on its own.

```mermaid
flowchart LR
    K[Key press] --> O{Field's own bind_key / unbind_key?}
    O -- yes --> C[EditCommand]
    O -- no --> B{Field's own KeyBindings?}
    B -- yes --> L[Look up there]
    B -- no --> A[Look up in Engine::key_bindings]
    L --> C
    A --> C
    C --> R[Move, select, delete, clipboard]
    C --> U[Undo / Redo: engine's undo stack]
```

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

`IntegerValidator` and `NumberValidator` (behind `IntegerField` and `NumberField`) read numbers with the current locale's separators: `1,234.56` in `en-US`, `1.234,56` in `de-DE`. Grouping separators are optional while typing. When the locale changes, the field writes its number again for the new locale; a validator of your own does the same by implementing `Validator::format_number` and `Validator::rewrite`. See [Localization](../guides/localization.md).

### Calculations

`accepts_expressions(true)` on a numeric field (`IntegerField`, `NumberField`) lets the user type a calculation. On Return or when the field loses the focus, text such as `730/2`, `48+12`, or `(16+4)*3` (`+`, `-`, `*`, `/`, parentheses, decimals) is replaced by the result, written with the field's decimals, and `ValueChanged` is sent. The result must be a valid number of the field's validator, range included. A calculation that cannot be worked out, or whose result is out of range, is marked with an error outline and the message *Not a valid calculation*, which goes away with the next edit. It is off by default. The [Spin Box](spin-box.md#calculations) has the same option.

```rust checked title="src/width_field.rs"
use pushrod_widgets::text_field::IntegerField;
use pushrod_widgets::text_field::TextField;

/// A fictional "Width" field (0 to 2000) where `730/2` becomes `365`.
pub fn width() -> TextField {
    IntegerField::range(0, 2000).accepts_expressions(true).at(20, 20).size(120, 26)
}
```

## Paste is one edit

A paste (Ctrl or Command with `V`) and an input method commit of more than one character both go through `insert_text`. The text is checked as a whole and lands as **one** edit:

1. **Normalize.** Line breaks at the very end are dropped, since they separate nothing (a copied cell or line ends with one). Other line breaks (`\r\n`, `\n`, `\r`) follow `paste_line_breaks`. Tabs become spaces, and any other control character is removed.
2. **Build the result** by replacing the selection with the text:
   - **With a mask**, the characters are placed the way typing would place them, on a copy. If any character does not fit, nothing is pasted.
   - **With a validator**, an `Invalid` result is refused; `Intermediate` is allowed, as for typing.
   - **With `max_length`**, `PasteOverflow::Truncate` keeps what fits and `PasteOverflow::Reject` changes nothing.
3. **Commit once:** one `TextChanged`, with the caret after the pasted text. The undo step ends before and after, so Ctrl+Z removes the paste and nothing else.

A refused paste changes nothing and emits nothing.

| Clipboard | Field | Result |
|---|---|---|
| `Anytown` and `Suite 4` on two lines | default | `Anytown Suite 4` |
| the same | `paste_line_breaks(PasteLineBreaks::FirstLine)` | `Anytown` |
| the same | `paste_line_breaks(PasteLineBreaks::Remove)` | `AnytownSuite 4` |
| `11/24/2026` | `with_mask("99/99/9999")` | `11/24/2026`, one `TextChanged` |
| `ab` | `with_mask("99/99/9999")` | nothing changes |
| `1234567` | `max_length(5)` | `12345` |
| `1234567` | `max_length(5).paste_overflow(PasteOverflow::Reject)` | nothing changes |

```rust checked title="src/ship_to.rs"
use pushrod_widgets::text_field::{PasteLineBreaks, PasteOverflow, TextField};

/// A fictional address line that keeps only the first line of a paste, and a ZIP field that
/// refuses a paste that is too long.
pub fn fields() -> (TextField, TextField) {
    let ship_to = TextField::new()
        .with_label("Ship to:")
        .paste_line_breaks(PasteLineBreaks::FirstLine);
    let zip = TextField::new()
        .with_label("ZIP:")
        .max_length(5)
        .paste_overflow(PasteOverflow::Reject);

    (ship_to, zip)
}
```

```mermaid
sequenceDiagram
    participant U as User
    participant F as TextField
    participant E as Engine
    U->>F: Ctrl+V with "Anytown\nSuite 4"
    F->>F: normalize to "Anytown Suite 4", check the whole result
    F->>E: UndoStepEnded
    F->>E: TextChanged (once)
    F->>E: UndoStepEnded
    E->>E: records the paste as one undo step
```

The normalizing helper, `text_field::paste::normalize`, and the two settings live in the module `pushrod_widgets::text_field::paste`, so other text widgets can share them.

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

A typed character follows this path. A paste builds its whole result first (see [Paste is one edit](#paste-is-one-edit)), then takes the same checks once.

```mermaid
flowchart TD
    A[Typed character] --> B{Mask or validator?}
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
- Copy and paste go through the engine to the system clipboard. A copy is written when the pass ends. The clipboard is **read only when the user pastes**: the Paste command (Ctrl+V or Cmd+V) calls `ctx.request_paste()`, the engine reads the clipboard once right after that key press (before the next key in the same batch, so Ctrl+V then Return submits the pasted text), and the field inserts the `Event::PasteText` it gets back. A focused field, a password field included, never reads the clipboard in the background, so macOS shows no clipboard access alert. There is no setting for this.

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
- **Long text** paints in time proportional to its length. Up to 256 characters, the field measures every prefix of its text, so the caret and the selection follow the font's kerning exactly. Past that, it measures each character (cluster) once, adds the widths up, and draws only the part in view, so a whole log pasted into a field stays responsive.
- Positions are counted in characters, not bytes. Input-method composition arrives with [1.19](https://github.com/KenSuenobu/rust-pushrod/issues/112); plain typing works now.
- Colors set with `set_style` override the edit area's background, the border, accessories and Caps Lock indicator (`border_color`), and the text (`foreground`). The field draws its own focus ring in the border color, so it has no [dotted focus outline](../concepts/widget-behavior-flags-and-visual-states.md#the-focus-outline); the dimmed look of a disabled field is drawn by the core.
- `Event::AccessoryClicked` and `AccessorySide` are part of the core event vocabulary (see the [event reference](../events/event-reference.md)).

## Design credits

Inspired by: Template-and-validation fields in GEM; numeric fields on AmigaOS; validators and input masks in Qt; combined label+field controls in Haiku. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

This widget does not declare a mnemonic yet. Put a `_` in a [Text](text.md) label beside it to give it one: Alt plus the letter focuses it. See [Keyboard mnemonics](../concepts/keyboard-mnemonics.md).
