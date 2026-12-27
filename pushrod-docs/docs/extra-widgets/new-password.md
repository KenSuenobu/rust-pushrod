---
sidebar_position: 4.78
title: New password
description: "Two password fields with a strength meter and a match check."
---

# New password

Creating a password needs hidden entry, a confirmation, and feedback on strength before the OK button is enabled. `NewPassword` (module `pushrod_extra_widgets::new_password`, registered as `extra.new_password`) does all three.

![Three steps of the widget with an OK button: a four-character password with "At least 10 characters" and OK disabled; a strong password with a partly typed confirmation and "Passwords don't match"; and two matching fields with OK enabled](/img/screenshots/new-password.png)

```mermaid
flowchart LR
    Edit["User edits a field"] --> Rules{"Long enough,<br/>every rule passes?"}
    Rules -->|no| Unmet["Show the first unmet rule"]
    Rules -->|yes| Match{"Fields match?"}
    Match -->|no| Mismatch["Show: Passwords don't match"]
    Match -->|yes| OK["acceptable: true"]
```

## Creating one

```rust checked title="src/account.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::new_password::{NewPassword, NewPasswordCallbacks};
use pushrod_widgets::button::Button;

/// Adds password fields, and an OK button that is enabled once they can be used.
///
/// # Arguments
///
/// * `engine` - The engine to add them to, whose state says whether OK may be pressed.
pub fn build(engine: &mut Engine<bool>) {
    let password = engine.add_widget(
        NewPassword::new()
            .min_length(12)
            .rule("Add a digit", |text| text.chars().any(|c| c.is_ascii_digit()))
            .at(12, 10),
    );
    let ok = engine.add_widget(Button::new("OK").at(230, 120).size(80, 24));

    engine.bind(password, "acceptable", ok, "enabled").build();
    engine.on_password_change(password, |ready, _ui, _id, acceptable| *ready = acceptable);
}
```

| Method | What it does |
|---|---|
| `NewPassword::new()` | Empty, hidden fields, 336 by 108 pixels, that accept 10 characters or more. |
| `.min_length(n)` | The fewest characters accepted. 0 counts as 1: an empty password is never acceptable. |
| `.rule(message, f)` | Adds a test the password must pass, and the line shown while it fails. Rules are checked in order, after the length. |
| `.score(f)` | Replaces the strength score with your own, from 0 to 1. |
| `get_password()` | The password typed, to store once the user presses OK. |
| `is_acceptable()` | `true` when the length and every rule pass and both fields match. |
| `.at(x, y)`, `.size(w, h)` | Position and size. The fields and meter stretch with the width. |

## Strength

The meter is advice: it never makes a password acceptable or not. The built-in score, from 0 to 1, is the sum of:

- **length**: up to 0.6, in equal steps for each of the first 16 characters;
- **variety**: 0.1 each for lowercase letters, uppercase letters, digits, and any other character.

It doesn't know common words or leaked passwords. If that matters, give your own `score`, or a `rule` that refuses them.

## Parts

The widget is a composite; get a part with `part(name)` to change it, such as to translate a label.

| Part | Widget |
|---|---|
| `password_label`, `confirm_label` | `Text` |
| `password`, `confirm` | `TextField` in password mode |
| `show` | `CheckBox` that reveals both fields |
| `strength` | [`LevelIndicator`](level-indicator.md) |
| `message` | `Text`, the unmet rule or mismatch |

The "At least … characters" and "Passwords don't match" lines are in English.

In a form file, `extra.new_password` takes the common properties and `min_length`. The application adds its rules in code. The read-only property `acceptable` is what an OK button binds to. The password is not a property, so it isn't saved in a form or shown by tools.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `PasswordChanged { id, acceptable }` (a custom event) | The user edits either field | `on_password_change(id, \|state, ui, id, acceptable\| ..)`, from `NewPasswordCallbacks` |

The event doesn't carry the password.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **New Password**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: KDE KNewPasswordWidget, the macOS password assistant, account setup screens in GTK and Windows. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
