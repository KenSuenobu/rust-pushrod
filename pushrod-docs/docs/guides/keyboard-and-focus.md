---
sidebar_position: 4
title: Keyboard and focus
description: How a widget gets the keyboard, how Tab and the arrow keys move focus, and how Return and Escape press the default and cancel buttons.
---

# Keyboard and focus

One widget at a time has the **keyboard focus**. Key presses and typed text go to it, and a dotted outline is drawn on it (`VisualState::FOCUSED`, drawn by `paint::state_overlay`). It sits just inside the widget's border and is white on an inverted face; a widget can [move it or turn it off](../concepts/widget-behavior-flags-and-visual-states.md#the-focus-outline); a [text field](../widgets/text-field.md#size-and-focus-ring) draws a solid ring instead. With no focus, key presses go to the root widget, so Return and Escape still work in a form.

A widget can take focus when it is `Behavior::FOCUSABLE`, enabled, not hidden (nor inside a hidden parent), and not made inert by an open [modal dialog](#dialogs).

## Moving focus

| Input | What happens |
|---|---|
| **Click** | Focuses the nearest focusable widget at or above the one clicked. A label in a [Form Layout](../layouts/form-layout.md) focuses its field. Clicking something that cannot take focus leaves focus where it is. |
| **Tab** / **Shift-Tab** | Next / previous focus group, in `WidgetId` order (the order the form was designed in). Wraps at the ends. |
| **Arrow keys** | Move within a radio group: Right and Down go forward, Left and Up go back, wrapping at the ends. |
| `set_focus(id)` | Focuses a widget from code. Returns `false` if it cannot take focus. |

A **focus group** is a set of focusable siblings that are all `Behavior::EXCLUSIVE` (a radio group). Tab visits a group once, at its checked member (or its first); arrows move inside it. Every other focusable widget is a group of its own.

Tab and the arrow keys are delivered to the focused widget first, through the [capture, target, and bubble phases](../events/event-propagation.md). If any widget returns `Propagation::Stop`, focus does not move, so a text editor can keep Tab for itself. Tab with Ctrl, Alt, or Cmd held does not move focus.

## Return and Escape

```mermaid
flowchart TD
    K["Return or Escape pressed"] --> D["Delivered to the focused widget, then its parents"]
    D -->|"a widget returns Stop"| X["Nothing else happens"]
    D -->|"nobody stopped it"| F["Search the focused widget's form"]
    F --> A["First enabled, visible widget with<br/>DEFAULT_ACTION (Return) or CANCEL_ACTION (Escape)"]
    A --> E["Event::Activated for that widget<br/>+ EngineEvent::ActionTriggered"]
```

- **Return** (and keypad Enter) activates the `Behavior::DEFAULT_ACTION` widget of the current form, unless the focused widget uses the key, as [a button does](#pressing-the-focused-button).
- **Escape**, and **Cmd-.** on macOS, activates the `Behavior::CANCEL_ACTION` widget.
- The **form** is the nearest ancestor of the focused widget (or the root) that contains such a widget; the lowest `WidgetId` wins. A dialog's OK button is therefore found before the window's own default button.
- Key repeat does not activate a button.

The activated widget receives no key; the application hears `Event::Activated { id }`, so register it with `engine.on_activate(id, ...)`.

## Pressing the focused button

A focused `Button`, `ImageButton`, or `GlyphButton` takes **Space** and **Return** (and keypad Enter) itself, as a click would: it emits `Clicked`, or `Toggled` for a toggle button. Return then does not reach the default button. Buttons are not focusable until you add `Behavior::FOCUSABLE`.

| Key | A button has focus | Anything else, or no focus |
|---|---|---|
| **Space** | Presses that button | Goes to the focused widget |
| **Return** | Presses that button | Presses the default button |
| **Escape** | Presses the cancel button | Presses the cancel button |

A focused default button is the exception: Return reaches it the usual way, so the application also hears `Event::Activated`. Presses with Ctrl, Alt, or Cmd held, and key repeats, do nothing.

## Mnemonics

A label can underline a letter that reaches its widget directly: `Button::new("_Save")`, then Alt+S. See [Keyboard mnemonics](../concepts/keyboard-mnemonics.md).

## Dialogs

While a [modal dialog](../forms/modal-dialogs.md) is open, the keyboard belongs to it:

- Opening the dialog focuses its first focusable widget in Tab order, or clears the focus if it has none.
- Tab, Shift-Tab, and the arrow keys only visit widgets inside the dialog. Widgets outside it cannot take focus, by click or by `set_focus`.
- With no focus, keys go to the dialog's root instead of the window's root.
- Return and Escape search only the dialog for its default and cancel widgets, so the main window's default button is never pressed by mistake.
- Closing the dialog gives focus back to the widget that had it before.

A dialog's default and cancel buttons usually also have `Behavior::DISMISSES_DIALOG` (`Button::dismisses_dialog`), so Return and Escape close it. See [Modal dialogs](../forms/modal-dialogs.md).

An [alert](../widgets/alert.md) opened with `ui.alert(..)` follows the same rules: Return chooses its default button and Escape the last of the buttons it was given.

## Menus and pop-ups

While a [menu](../widgets/menu-bar-and-menus.md) is open, key presses go to the top open menu (the last one opened) instead of the focused widget, and bubble from it to its parents. The focus itself does not move, so when the menu closes the same widget has the keyboard again. The menu uses the arrow keys, Return, Space, Escape, and its items' mnemonics, and keeps every other key from the rest of the window.

Any widget can do the same: `ui.open_popup(popup, owner)` shows a hidden `Behavior::OVERLAY` widget above the others and sends it the keys, and `ui.close_popup(popup)` (or a mouse press outside the pop-up and its owner) closes it. Hiding the owner, or one of its ancestors, closes it too, at the start of the next frame. Opening emits `EngineEvent::MenuOpened` and closing emits `EngineEvent::MenuClosed`.

When the focused widget is **inside** the top pop-up, such as a text field in a [popover](../extra-widgets/popover.md), the keys go to that widget instead and bubble up to the pop-up, so typing works and Escape still reaches the pop-up.

`ui.open_modal_popup(popup, owner)` opens a **modal pop-up**: until it closes, the rest of the window is blocked. A mouse press outside it closes nothing and reaches no widget, and only widgets inside it can take focus, so Tab stays inside. No backdrop is drawn. It closes only through `close_popup` or `close_popups`.

`ui.open_passive_popup(popup, owner)` opens a **passive pop-up**: it floats and closes like any other, but takes no keys. They stay with the focused widget, or with the pop-up beneath it. The list of a [combo box](../widgets/combo-box.md) is one, so the user can keep typing while it is open.

```mermaid
flowchart TD
    Press[Mouse press] --> Inside{Inside a pop-up or its owner?}
    Inside -- yes --> Deliver[Delivered as usual]
    Inside -- no --> Modal{Modal pop-up open?}
    Modal -- yes --> Blocked[Ignored: the window is blocked]
    Modal -- no --> Close[Every pop-up closes, then the press is delivered]
```

## Events

Focus changes deliver `Event::FocusLost` to the old widget, then `Event::FocusGained` to the new one. Both are also sent to the application, so `engine.on_focus_change(id, |state, ui, gained| ...)` works. A widget receives them when `EventMask::FOCUS` is in its mask. Every change also emits `EngineEvent::FocusChanged { old, new }`, and Return or Escape emit `EngineEvent::ActionTriggered { id, cancel }`; see [Engine events](../events/engine-events.md).

## Text input

A widget that edits text overrides `Widget::accepts_text_input` to return `true`. While it has focus the engine starts SDL text input, so typed characters arrive as `Event::TextEntered`; focus moving elsewhere stops it. Input methods for Chinese, Japanese, Korean and other languages work too: see [Text input and IME](text-input-and-ime.md).

## Example

A form with two fields and OK and Cancel. The complete program is `examples/focus.rs`; run it with `cargo run --example focus`.

```rust checked title="src/lib.rs"
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::paint::Painter;
use pushrod::widget::{Behavior, Widget, WidgetCore};

/// A control that can take focus.
pub struct Control {
    core: WidgetCore,
}

impl Widget for Control {
    fn core(&self) -> &WidgetCore { &self.core }
    fn core_mut(&mut self) -> &mut WidgetCore { &mut self.core }
    fn paint(&self, _p: &mut dyn Painter) {}
}

/// Adds a control with the given behavior to the engine.
pub fn add(engine: &mut Engine<u32>, x: i32, behavior: Behavior) -> u32 {
    let id = engine.add_widget(Control {
        core: WidgetCore::new(point(x, 0), size(40, 20)),
    });

    engine
        .widgets()
        .get_mut(id)
        .unwrap()
        .set_behavior(Behavior::FOCUSABLE | behavior);

    id
}

/// Builds the form and focuses the first field.
pub fn build(engine: &mut Engine<u32>) {
    let name = add(engine, 0, Behavior::empty());
    let _email = add(engine, 50, Behavior::empty());
    let ok = add(engine, 100, Behavior::DEFAULT_ACTION);
    let _cancel = add(engine, 150, Behavior::CANCEL_ACTION);

    // Return anywhere in the form arrives here.
    engine.on_activate(ok, |presses, _ui| *presses += 1);

    // From a callback, `ui.set_focus(id)` and `ui.focused()` do the same.
    engine.widgets().set_focus(name);
}
```

## Reference

| Call | Meaning |
|---|---|
| `WidgetCache::focused()` / `Ui::focused()` | The focused widget's ID, or `None`. |
| `WidgetCache::set_focus(id)` / `Ui::set_focus(id)` | Focus a widget; `false` if it cannot take focus. |
| `WidgetCache::clear_focus()` | Remove focus. |
| `WidgetCache::focus_next(backward)` | What Tab (`false`) and Shift-Tab (`true`) call. |
| `WidgetCache::focus_in_group(forward)` | What the arrow keys call. |
