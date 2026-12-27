---
sidebar_position: 5
title: Text Input and IME
description: How typed text and input-method composition (Chinese, Japanese, Korean, and more) reach a text widget, which events report it, and how the candidate window finds the caret.
---

# Text Input and IME

Many languages are typed through an **input method** (IME). Typing "nihon" produces the composition
`にほん`, shown underlined until the user picks a candidate such as `日本` and commits it. The
operating system shows a **candidate window** next to the caret. Pushrod handles both, so
`TextField` works for these languages without any code in your application.

## What the user sees

- The composition text appears **inline at the caret**, underlined. The input method's own cursor
  is drawn inside it, and the part the input method has selected gets a thicker underline.
- Each update **replaces** the composition. Nothing is added to the field yet.
- When the user commits, the final text is **inserted** (replacing any selection) and the
  underline disappears. A commit of more than one character is inserted the way a paste is: as
  **one** edit, checked as a whole by the field's mask, validator and maximum length, with one
  `TextChanged` and one undo step. See
  [Paste is one edit](../widgets/text-field.md#paste-is-one-edit).
- The candidate window appears **beside the caret** and follows it as the text scrolls.
- A **password** field never shows what is being composed, and turns the input method off where
  the platform allows it, so no candidate window shows the secret (see
  [Password fields](#password-fields-sdl2-and-sdl3)). While it is hidden, its word commands and
  double-click also treat the text as one word; see
  [Password fields](../widgets/text-field.md#password-fields).
- A focused password field also [warns that Caps Lock is on](../widgets/text-field.md#caps-lock-warning).
- Moving the focus away cancels the composition.

```mermaid
sequenceDiagram
    participant IME as Input method
    participant E as Engine
    participant F as TextField
    IME->>E: Composition "に"
    E->>F: TextComposing (underlined, not field text)
    E-->>E: CompositionStarted, CompositionUpdated
    IME->>E: Composition "にほん"
    E->>F: TextComposing
    IME->>E: Text "日本" (commit)
    E->>F: TextEntered (inserted as one edit: one TextChanged, one undo step)
    E-->>E: CompositionEnded { committed: true }
```

## Events

| Event | Sent to | When |
|---|---|---|
| `Event::TextComposing { id, text, cursor }` | The focused widget | The composition changed. `cursor` is the input method's `(start, length)` inside `text`, in characters. Empty `text` means it ended. |
| `Event::TextEntered { id, text }` | The focused widget | Text was typed, or the composition was committed. |
| `Event::PasteText { id, text }` | The widget that called `ctx.request_paste()` | The clipboard text it asked for, read once, before the next input event is routed. Not sent when the clipboard holds no text. |
| `EngineEvent::CompositionStarted { id }` | `on_engine_event` | The first non-empty composition text for widget `id`. |
| `EngineEvent::CompositionUpdated { id, text, cursor }` | `on_engine_event` | Each change of the composition text. |
| `EngineEvent::CompositionEnded { id, committed }` | `on_engine_event` | `true` when the final text arrived as `TextEntered`; `false` when the composition was cancelled. |

All of them belong to the `TEXT` class of [event masks](../concepts/event-masks-for-the-run-loop-and-for-widgets.md),
except `PasteText`, which no mask filters because it answers the widget's own request, and the
engine events, which follow the rules in [Engine events](../events/engine-events.md).
`TextChanged` is sent **only when the composition is committed**, never while composing.

A cancelled composition is reported when the next event arrives: platforms clear the composition
text just before they send the committed text, so the engine waits for what follows before it says
whether the composition was committed.

## The context menu

A text field has a context menu with Cut, Copy, Paste, Delete and Select All (see [Text Field](../widgets/text-field.md#context-menu)). It uses the clipboard the same careful way a key does: a widget that shows a Paste command asks the engine with `ctx.request_clipboard_check()`, which calls `Backend::has_clipboard_text` and never reads the text; `WidgetCache::clipboard_has_text()` holds the answer. Choosing Paste then calls `ctx.request_paste()` as the key does, so the paste is one edit.

## Watching a composition

```rust checked title="src/lib.rs"
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, EngineEventKind};
use pushrod::geometry::size;
use pushrod_widgets::text_field::TextField;

/// An engine that records every composition event in its state.
pub fn composition_log() -> Engine<Vec<String>> {
    let mut engine: Engine<Vec<String>> = Engine::new(size(300, 80), 30);

    engine.add_widget(TextField::new().at(20, 20).size(200, 26).with_label("Name:"));
    engine.on_engine_event_filtered(
        &[
            EngineEventKind::CompositionStarted,
            EngineEventKind::CompositionUpdated,
            EngineEventKind::CompositionEnded,
        ],
        |log, _ui, event| match event {
            EngineEvent::CompositionUpdated { text, .. } => log.push(format!("composing {text}")),
            EngineEvent::CompositionEnded { committed, .. } => log.push(format!("ended {committed}")),
            _ => {}
        },
    );
    engine
}
```

## Making your own text widget work with an IME

A widget that edits text needs three things:

1. **Return `true` from `Widget::accepts_text_input`**, so the engine starts text input while the
   widget has the focus.
2. **Handle `Event::TextComposing`**: keep the composition in its own field, separate from the
   text, draw it underlined at the caret, and return `Propagation::Stop`. Clear it on
   `Event::TextEntered` and on `Event::FocusLost`.
3. **Override `Widget::text_input_rect`** to return the caret rectangle (in the widget's own
   coordinates, as of the latest paint). The engine converts it to window coordinates and gives it
   to the backend with `Backend::set_text_input_rect`, once after each paint in which it moved.
4. **For a password, override `Widget::text_input_purpose`** to return
   `TextInputPurpose::PasswordHidden` while the characters are hidden and
   `TextInputPurpose::PasswordVisible` while they are shown. The default is
   `TextInputPurpose::Text`.

To paste, call `ctx.request_paste()` from `handle_event` (on the Paste command) and insert the text
of the `Event::PasteText` that follows. A widget that takes pictures calls `ctx.request_image_paste()` instead, and gets an `Event::PasteImage` when the backend finds a picture (SDL3), or else the `PasteText`. Never read the clipboard any other way: the engine reads it
only to answer a request, so a focused field does not trigger the macOS clipboard access alert.

For the primary selection on X11 and Wayland, call `ctx.set_primary_selection_text(text)` when the
user finishes a selection (never on every drag move), and call `ctx.request_primary_paste()` on a
middle click; the engine reads the primary selection only then and answers with the same
`Event::PasteText`. Skip the offer for hidden passwords. `Engine::set_primary_selection(false)`
turns both off; it is on by default on Linux and the BSDs and off elsewhere.

For the editing keys, don't match keys yourself: look the press up with
`ctx.key_bindings().command(key, modifiers)` and run the `EditCommand` you get. Then your widget
follows the platform (Option moves by word on macOS, Ctrl on Windows and Linux), the
application's changes, and the AltGr rule: on Windows and Linux a key held with both Ctrl and Alt
is never a command, so its character arrives as `Event::TextEntered` and is typed. Send `Undo` and
`Redo` to the engine with `ctx.request_undo()` and `ctx.request_redo()`. See
[Key bindings](../widgets/text-field.md#key-bindings).

`TextField` is the reference implementation (`pushrod-widgets/src/text_field.rs`).

## Clusters and code points

A composition is committed as a string of code points (`char`s), but the user edits
**user-perceived characters**: extended grapheme clusters. One cluster can be several code points:
an `e` followed by a combining accent, a ZWJ emoji such as a family (five code points), a flag (two
regional indicators), or a Hangul syllable an input method commits as separate jamo. A text widget
that steps by `char` stops inside these, and Backspace turns a family into a different emoji or
leaves half a flag.

So the caret only ever sits on a cluster boundary. `pushrod::text::boundaries` has the helpers every
text widget shares; they work on the text as a `&[char]` and take and return `char` indexes:

| Helper | Returns |
|---|---|
| `prev_boundary(chars, at)` / `next_boundary(chars, at)` | Where Left and Backspace, or Right and Delete, go. |
| `floor_boundary(chars, at)` / `ceil_boundary(chars, at)` | A position snapped to the start or end of the cluster it is inside. Snap after any edit that can join code points into one cluster (a typed accent, a jamo). |
| `cluster_boundaries(chars)` / `is_boundary(chars, at)` | Every caret stop, for placing the caret from a click. |
| `cluster_count(chars)` / `cluster_prefix(chars, n)` | How many characters there are, and where to cut to keep `n`: for a length limit and for password bullets. |
| `word_before(chars, at)` / `word_after(chars, at)` | Word starts and ends by the Unicode word boundaries, never inside a cluster. |

```mermaid
flowchart LR
    Key["Left / Backspace"] --> Prev["prev_boundary"]
    Click["Click at x"] --> Stops["cluster_boundaries: nearest stop"]
    Edit["Typed or committed text"] --> Ceil["ceil_boundary"]
    Prev --> Caret["Caret on a cluster boundary"]
    Stops --> Caret
    Ceil --> Caret
```

Delete always removes a whole cluster. Some platforms remove one code point with Backspace in a few
scripts; `BackspaceUnit` (`TextField::backspace_by`) lets an application choose that, with
`BackspaceUnit::Cluster` as the default.

## Password fields: SDL2 and SDL3

The platform's candidate window shows the reading and the candidates in plain text, so a password
typed through an input method would be readable by anyone looking at the screen. GTK, macOS, and
Windows turn the input method off in password fields; Pushrod does the same.

A widget says what kind of text it takes with `Widget::text_input_purpose`, which returns a
`TextInputPurpose` (module `pushrod::input`):

| Purpose | Used for |
|---|---|
| `Text` (default) | Every other text editor. |
| `PasswordHidden` | A password drawn as bullets. |
| `PasswordVisible` | A password the user revealed with the eye. |

The engine passes the purpose to the backend with the start of text input,
`Backend::set_text_input(active, purpose)`, and again whenever it changes. While the purpose is a
password, the engine:

- **never sends the caret rectangle** (`Backend::set_text_input_rect`), so the candidate window
  has nowhere to appear beside the field;
- asks the backend to **turn the input method off** while each key still arrives as plain text
  (`TextEntered`);
- on macOS, turns **secure event input** on while the password is hidden (below).

`TextField` reports `PasswordHidden` for a masked password and `PasswordVisible` once it is
revealed. `TextField::masked_input_method(MaskedInputMethod::On)` keeps the input method on for
passwords that need one: the field reports `Text`, so the caret is sent and the candidate window
opens as in a normal field, while the field itself still hides the composition.

```mermaid
stateDiagram-v2
    [*] --> Off: no text editor focused
    Off --> Text: normal field focused
    Off --> PasswordHidden: password field focused
    Text --> PasswordHidden: focus moves to a password
    PasswordHidden --> Text: focus moves to a normal field
    PasswordHidden --> PasswordVisible: eye clicked
    PasswordVisible --> PasswordHidden: eye clicked again
    PasswordHidden --> Off: focus leaves
    PasswordVisible --> Off: focus leaves
    Text --> Off: focus leaves
    note right of PasswordHidden
        no caret rectangle
        input method off where the platform can
        macOS secure event input on
    end note
```

### Platform by platform

SDL2 has no password text input type, so `pushrod-sdl2` does what each platform allows. SDL3 has
one: `pushrod-sdl3` starts text input with `SDL_StartTextInputWithProperties` and these types, and
starts it again when the purpose changes.

| Purpose | `SDL_PROP_TEXTINPUT_TYPE_NUMBER` |
|---|---|
| `Text` | `SDL_TEXTINPUT_TYPE_TEXT` |
| `PasswordHidden` | `SDL_TEXTINPUT_TYPE_TEXT_PASSWORD_HIDDEN` |
| `PasswordVisible` | `SDL_TEXTINPUT_TYPE_TEXT_PASSWORD_VISIBLE` |

SDL3 passes the type to the input method on Wayland, and ignores it on Windows, macOS and X11. There
`pushrod-sdl3` adds what the platform allows, so a password is never less private than under SDL2:

| Platform | With `pushrod-sdl2` | With `pushrod-sdl3` |
|---|---|---|
| Windows | Input method off; keys type Latin letters directly. `SDL_StopTextInput` detaches the input method from the window, then the `SDL_TEXTINPUT` event type is enabled again so each key still arrives as text. Done again when the window regains the focus. | Input method off; keys type Latin letters directly. SDL3 ignores the type here, so Pushrod detaches the input method from the window (`ImmAssociateContext`) after text input starts, and again when the window regains the focus. |
| macOS | While the password is hidden, secure event input (`EnableSecureEventInput`) limits typing to Roman input sources. With the password revealed, or secure input turned off, the input method stays on but gets no caret position. | The same. SDL3 ignores the type here and doesn't turn secure event input on itself, so the engine's call is the only one. |
| Linux, Wayland | The input method stays on, but the candidate window gets no caret position and the field shows no composition. | The compositor and the input method are told that the text is a password, hidden and sensitive, through the text input protocol. Input methods that honor it stop composing and learning. |
| Linux, X11 with IBus or Fcitx | The input method stays on, but the candidate window gets no caret position and the field shows no composition. SDL2 sends keys through the input method whenever text events are on, so composition can't stop without also stopping typed text. | The same: SDL3 has no way to tell these input methods about the type. |

```mermaid
flowchart TD
    P[TextInputPurpose changes] --> S[SDL3: stop text input, start it with the new type]
    S --> Q{Password?}
    Q -- no --> C[Send the caret rectangle]
    Q -- yes --> N[Never send the caret rectangle]
    N --> W[Windows: detach the input method]
    N --> M[macOS: the engine turns secure event input on]
    N --> L[Wayland: SDL3 tells the input method it is a password]
```

The headless tests check what the engine sends (`tests/ime.rs` and
`pushrod-widgets/tests/text_field_password_input.rs`), and `pushrod-sdl3/tests/text_input.rs` checks
what SDL3 is asked for: when text input runs, that a password's caret is never sent, and that the
clipboard is read once for each paste. The table records how each platform behaves; confirm it by hand with a Japanese or Chinese input method on the Showcase **Text Field**
page, and update a row if a platform behaves differently.

### Secure event input on macOS

On macOS, applications that take passwords turn on **secure event input** while the password field
has the focus, so other processes can't read the keystrokes. Apple asks that it be on only while it
is needed (TN2150). The engine turns it on through `Backend::set_secure_input(true)` while a
`PasswordHidden` field has the focus in the active window, and off when:

- the focus leaves the field,
- the password is revealed (`PasswordVisible`),
- the window deactivates (it comes back on when the window is active again),
- the run loop ends (`Engine::run` returns, or `Engine::next_event` returns `None`).

`Engine::set_secure_input(false)` stops the engine from using it (the default is `true`);
`Engine::secure_input()` reads the setting. Other platforms have no such switch, and their backends
ignore the call.

## Backends

`pushrod-sdl2` and `pushrod-sdl3` turn SDL's text-editing events into `InputEvent::Composition`, give
SDL the caret from `set_text_input_rect` (`SDL_SetTextInputRect` in SDL2, `SDL_SetTextInputArea` in
SDL3), and let the platform draw its own candidate window. For password purposes they do what the
[table above](#platform-by-platform) says. Another backend sends
`InputEvent::Composition { text, start, length }`, implements `Backend::set_text_input(active,
purpose)`, and may implement `Backend::set_text_input_rect` and `Backend::set_secure_input`; the
defaults ignore them.

## Try it

Run the Pushrod Showcase, choose the **Text Field** page, and type in a field with an input
method switched on (for example Japanese Hiragana on macOS):

```bash
cargo run -p pushrod-showcase
cargo run -p pushrod-showcase --no-default-features --features sdl3   # the same on SDL3
```

Type `nihon`: `にほん` appears underlined at the caret. Press Space to see candidates, Return to
commit. The field's text changes only at the commit.

Then click the **Password** field and type: no composition and no candidate window appear, only
bullets (on X11, and on Wayland with SDL2, the input method stays on, but nothing is shown beside the field). Click **Name**
again and the input method is back. The **PIN** field keeps the input method
(`masked_input_method` is `on`); select a password field and cycle **masked_input_method** in the
property panel to switch it.

To see clusters, use the **Clusters** field: it starts with an accented letter written with a
combining mark, a family emoji, a flag and a Hangul syllable written as jamo. Press Left and
Right: the caret steps over each one whole, and Backspace removes each whole. It takes at most
twelve characters (`max_length(12)`), counted the same way.
