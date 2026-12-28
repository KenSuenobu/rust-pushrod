---
sidebar_position: 10.9
title: On-screen Keyboard
description: "Touch keyboards for kiosks and embedded panels: a full keyboard and a numeric keypad."
---

# On-screen Keyboard

Touch kiosks and embedded panels have no physical keyboard. `OnscreenKeyboard` (module `pushrod_extra_widgets::onscreen_keyboard`, registered as `extra.onscreen_keyboard`) is a keyboard drawn on the screen: a full US English keyboard, a numeric keypad, or any layout you write as text. Each key types into the focused `Widget` exactly as a physical key would, and the keyboard can show itself only while a text field has the focus.

![Six frames of the on-screen keyboard: a focused Name field with the letters page below; Shift inverted with the capitals shown; J typed into the field and the a key held, inverted; the symbols page with ABC; the numeric keypad typing 70.5 into an Amount field; and the keyboard gone once the focus moves to a check box](/img/screenshots/onscreen-keyboard.png)

```mermaid
flowchart LR
    Tap["A tap on a key"] -->|"released over it"| Keyboard["OnscreenKeyboard"]
    Keyboard -->|"send_input: KeyDown, Text, KeyUp"| Engine["The engine routes them<br/>as typed keys"]
    Engine --> Field["The focused Widget<br/>(a text field)"]
    Field -->|"TextChanged"| App["The application"]
    Keyboard -->|"KeyTapped"| App
    Focus["FocusChanged"] -->|"follow_focus"| Keyboard
```

## Creating one

```rust checked title="src/kiosk.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::onscreen_keyboard::{
    KeyboardLayout, OnscreenKeyboard, OnscreenKeyboardCallbacks,
};
use pushrod_widgets::text_field::TextField;

/// Adds a field, a keyboard that shows itself while the field has the focus, and a keypad; the
/// state counts the keys tapped.
///
/// # Arguments
///
/// * `engine` - The engine to add them to.
pub fn build(engine: &mut Engine<usize>) {
    engine.add_widget(TextField::new().at(10, 10).size(300, 24));
    engine.add_widget(OnscreenKeyboard::new(KeyboardLayout::numeric_keypad()).at(370, 10));

    let keyboard = engine.add_widget(
        OnscreenKeyboard::new(KeyboardLayout::us_english())
            .follow_focus(true)
            .at(10, 210),
    );

    engine.on_key_tap(keyboard, |taps, _ui, _tapped| *taps += 1);
}
```

| Method | What it does |
|---|---|
| `OnscreenKeyboard::new(layout)` | A keyboard sized for its layout: 48 pixels for each key of the widest row and 46 for each row, plus a 4-pixel margin. The US English keyboard is 556 by 188; the keypad is 196 by 188. |
| `.at(x, y)`, `.size(width, height)` | The position and size; the keys grow or shrink to fill it. |
| `.follow_focus(on)`, `set_follow_focus(..)`, `is_following_focus()` | Whether the keyboard shows itself only while a text editor has the focus; see [Showing with the focus](#showing-with-the-focus). |
| `get_layout()`, `set_layout(..)` | The keys. A new layout shows its first page with Shift off; a keyboard left at its default size is resized for it. |
| `page()`, `set_page(name)` | The name of the page shown, such as `letters`, or show another. Showing `shift` locks Shift. |
| `shift_state()` | `ShiftState::Off`, `Once` (capitals for the next key), or `Locked`. |

The keyboard never takes the keyboard focus, and a tap on it leaves the focus where it is, even inside a focusable container (it has `Behavior::NO_FOCUS_ON_PRESS`). So the field keeps its caret, and its selection, while you type.

## The keys

| Key | What it does |
|---|---|
| A letter, digit, or symbol | Types it: the key press (`Key::Char` of the lowercase character, with Shift for a capital), the text, and the key release. |
| The space bar | Types a space. |
| **Back**, **Return**, **Tab** | Sends Backspace, Return, or Tab, with no text. Tab moves the focus as a typed Tab does, and Return finishes editing a text field. |
| **Shift** | Shows the capitals for the next key, inverted while on. A second tap locks them, with a bar under the label; a third goes back. |
| **?123** / **ABC** | Shows the digits and punctuation, or the letters again. |

A key acts when the button is released over it, as a button does, and is inverted while it is held; sliding off it before releasing types nothing. On a touch screen, a tap is a press and release at once.

Because the keys are sent as typed input (see [Typing from a widget](#typing-from-a-widget)), event filters, action shortcuts, and the focus rules all see them, and the field emits `TextChanged` and its other events as it does for a physical keyboard.

## Layouts

`KeyboardLayout::us_english()` has three pages: `letters`, `shift` (capitals, with `!` and `?` in place of `,` and `.`), and `symbols`. `KeyboardLayout::numeric_keypad()` has one, `digits`: 0 to 9, a minus sign, a decimal point, Back, Tab, and Return.

Any other layout is data. Write it as text and read it with `KeyboardLayout::parse`, which returns an error naming the line when something is wrong:

```text
[letters]
q w e r t y u i o p {backspace*1.5}
{gap*0.5} a s d f g h j k l {return*2}
{shift*1.25} z x c v b n m , . {shift*1.25}
{symbols*1.5} {tab*1.5} {space*7} {symbols*1.5}

[shift]
Q W E R T Y U I O P {backspace*1.5}
...
```

- A `[name]` line starts a page; the first page is shown at first.
- Each line after it is a row of keys, separated by spaces. A word types itself: `q`, `,`, `.com`.
- `{backspace}`, `{return}`, `{tab}`, and `{space}` send those keys. `{shift}` shows the page named `shift`, and `{symbols}` the page named `symbols`, so a layout using them must have those pages. `{gap}` is empty space, to stagger a row.
- `*` and a number sets a key's width, in key widths, from 0.25 to 20: `{space*7}`, or `0*2` for a wide 0. Keys are one wide otherwise. Rows narrower than the widest are centered.

A key that types more than one character, such as `.com`, sends the text only, with no key press.

## Showing with the focus

With `follow_focus(true)`, the keyboard hides at once, then shows itself each time the focus moves to a `Widget` that accepts text input (a text field or text area), and hides again when the focus moves anywhere else. Turning it off shows the keyboard, and it stays. A keypad you always want on screen simply leaves it off.

## Typing from a widget

The keyboard is built on two things the core offers to any `Widget`:

- `EventCtx::send_input(event)` types a key or text as if it came from the keyboard. After the handler returns, the engine routes each `InputEvent::KeyDown`, `InputEvent::KeyUp`, or `InputEvent::Text`, in order, exactly as it routes the backend's, and the events the focused `Widget` generates reach the callbacks. Other input is ignored, and at most 64 keys and texts are routed for one input event, so a `Widget` that answers keys with keys cannot loop forever.
- `EventCtx::text_input_wanted()` says whether the focused `Widget` takes typed text. Read it when `EngineEvent::FocusChanged` arrives.

`Behavior::NO_FOCUS_ON_PRESS` keeps a press from moving the focus to a focusable ancestor.

## Properties

| Property | Kind | What it is |
|---|---|---|
| `layout` | text | `us_english` (the default), `numeric_keypad`, or a layout's text |
| `follow_focus` | bool | Whether the keyboard shows itself only while a text editor has the focus; default `false` |

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `KeyTapped { id, key, text }` (a custom event) | The user tapped a key that types or sends a key: every key but Shift, the symbols key, and gaps. `key` is the `Key` sent, or `None` for a key that types more than one character; `text` is the text typed, or `None` for Back, Return, and Tab | `on_key_tap(id, \|state, ui, tapped\| ..)`, from `OnscreenKeyboardCallbacks` |

The focused `Widget` has already received the key when the event arrives.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **On-screen Keyboard**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: the touch keyboards of iOS, Android, and Windows tablet mode, GNOME's Onboard and Caribou, the Qt Virtual Keyboard, and the numeric keypads of kiosks, ATMs, and point-of-sale terminals. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour, light and dark; until then the image above is the design mockup.
- Holding a key to repeat it, and accented letters on a long press.
