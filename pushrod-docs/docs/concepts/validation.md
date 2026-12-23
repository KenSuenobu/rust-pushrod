---
sidebar_position: 16
title: Form validation
description: Validators on a form's fields, error marks and messages, an error summary, and an OK button that stays off while the form is invalid.
---

# Form validation

A **validator** says whether a field's value is acceptable, and what to tell the user when it is not. A `FormValidation` ties the fields of one form together (usually a dialog): it checks each field at the right moment, marks the invalid ones, lists every error in an optional summary, and keeps OK from accepting bad data. It lives in `pushrod::form::validation`.

| 1. Typing: no errors yet | 2. Leaving an invalid field | 3. OK pressed: summary | 4. All fixed: OK on |
|---|---|---|---|
| ![The Email field holds jo@ and shows no error; OK is enabled](/img/screenshots/form-validation-1.png) | ![The Email field has a red outline and the message Enter a whole address, like jo@example.com below it; OK is disabled](/img/screenshots/form-validation-2.png) | ![A red-bordered summary lists Name is required and Email is not a whole address; both fields are marked; OK is disabled](/img/screenshots/form-validation-3.png) | ![Name holds Jo Example and Email jo@example.com; no marks; OK is enabled](/img/screenshots/form-validation-4.png) |

## Setting it up

Build the form's widgets, then give the engine a `FormValidation` for the form's root:

```rust checked title="src/contact.rs"
use pushrod::engine::Engine;
use pushrod::form::validation::{FormValidation, Validator};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text_field::TextField;
use pushrod_widgets::validation_summary::ValidationSummary;

/// Builds a hidden contact dialog whose OK accepts only a name and a whole email address.
pub fn build(engine: &mut Engine) -> WidgetId {
    let dialog = engine.add_widget(Panel::new().at(40, 40).size(340, 240));
    engine.widgets().get_mut(dialog).unwrap().set_hidden(true);

    let _summary = engine.add_child_widget(dialog, ValidationSummary::new().at(10, 10).width(320));
    let name = engine.add_child_widget(dialog, TextField::new().with_label("Name:").at(10, 90).size(320, 26));
    let email = engine.add_child_widget(dialog, TextField::new().with_label("Email:").at(10, 140).size(320, 26));
    let _ok = engine.add_child_widget(
        dialog,
        Button::new("OK").at(240, 200).size(90, 26).default_action().dismisses_dialog(),
    );

    engine.set_validation(
        FormValidation::new(dialog)
            .field(name, vec![Validator::required("Name is required")])
            .field(
                email,
                vec![
                    Validator::pattern(r"[^@\s]+@[^@\s]+\.[^@\s]+", "Enter a whole address, like jo@example.com")
                        .unwrap()
                        .with_summary("Email is not a whole address"),
                ],
            ),
    );

    dialog
}
```

Open it with `ui.open_modal(dialog, ..)` as any [modal dialog](../forms/modal-dialogs.md). Its callback runs only once OK finds the form valid (or Cancel is pressed), so it can save without checking again.

A field placed by hand needs room below it for the message: the field grows 16 pixels while it shows one. In a [form layout](../layouts/form-layout.md) the rows below move down, and the label stays beside the edit box.

## Validators

Each field has a list of validators, checked in order; the first that fails gives the message. An **empty value passes every validator except `Required`**, so an optional field needs no special case.

| Validator | Accepts | Example |
|---|---|---|
| `Validator::required(msg)` | Anything but an empty or blank value. | `Validator::required("Name is required")` |
| `Validator::length(min, max, msg)` | From `min` to `max` characters. `usize::MAX` means no limit. | `Validator::length(8, usize::MAX, "Use 8 or more characters")` |
| `Validator::pattern(regex, msg)` | A value the regular expression matches **as a whole** (`regex` crate syntax). Returns `Err` for a bad expression. | `Validator::pattern("[0-9]{5}", "Five digits")?` |
| `Validator::range(min, max, msg)` | A number from `min` to `max`. | `Validator::range(1.0, 99.0, "From 1 to 99")` |
| `Validator::matches(other, msg)` | The same value as the `other` field, such as a repeated password. It is checked again when `other` changes. | `Validator::matches(password, "The passwords differ")` |
| `Validator::custom(name, fn, msg)` | Whatever your function accepts. Stored in form files by `name`. | `Validator::custom("even", \|s\| s.len() % 2 == 0, "Even length")` |

`.with_summary(msg)` gives a validator a shorter text for the summary; the field keeps the full message.

The value is read as text from the widget's `text` property, else its `value` property, else `checked` (`"true"` when checked, empty when not), so validators work on text fields, sliders, and check boxes alike.

### Translatable messages

A message is text, or a string resource by its `StringId`:

```rust checked title="src/messages.rs"
use pushrod::form::validation::Validator;
use pushrod::resource::StringId;

/// A required check whose message comes from the loaded resources.
pub fn required() -> Validator {
    Validator::required(StringId(12)).with_summary(StringId(13))
}
```

`Engine::set_validation` looks the strings up in the engine's [resources](../forms/resources.md), and `Engine::set_resources` looks them up again, so loading another language's resources changes every message. A string that is not loaded shows `Invalid value`.

## When fields are checked

| Timing | A field is checked |
|---|---|
| `When::OnLeave` (the default) | When the user leaves it (`EditingFinished`) after changing it. Never while the user is still typing, and tabbing through an untouched field marks nothing. |
| `When::OnChange` | After every change, and when the user leaves it. |
| `When::OnSubmit` | Only when the form is submitted. |

Set the form's timing with `.when(When::OnChange)` and a field's own with `.field_when(id, When::OnSubmit)`. Whatever the timing, a field that **shows an error is checked again on every change**, so the error goes away as soon as it is fixed.

## Marking a field

An invalid field gets a two-pixel outline in the error color around its edit box and the message below it in small text. The error color is `Color::ERROR` (dark red, `RGB(176, 0, 0)`); a theme changes it per widget with the `error_color` property. Screen readers hear the message: it is added to the field's accessible description.

Any widget can show errors by overriding `Widget::set_validation_message(Option<&str>)`; the default ignores them.

## The summary and the default button

```mermaid
sequenceDiagram
    participant U as User
    participant C as Core
    participant A as Application
    U->>C: Leaves the Email field
    C->>C: Check Email: invalid
    C->>A: ValidationChanged { id: email, valid: false, message }
    C->>C: Disable OK (disable_default_when_invalid)
    U->>C: Fixes Email
    C->>A: ValidationChanged { id: email, valid: true, message: "" }
    C->>C: Enable OK
    U->>C: Presses OK (Name was never filled in)
    C->>C: Check every field: Name invalid
    C->>A: ValidationFailed { count: 1 }
    Note over C: Mark Name, fill the summary, focus Name, keep the dialog open
```

- **OK is off while the form shows an error.** The form's `DEFAULT_ACTION` widget is disabled while any field shows an error, and enabled again when none does (`disable_default_when_invalid`, on by default).
- **Pressing OK submits.** Every field is checked, whatever its timing. If any is invalid, every error is marked, the summary lists them, the first invalid field takes the focus, `ValidationFailed { count }` is sent, and the dialog stays open. OK's own `on_click` still runs, so save in the dialog's callback, not there.
- **With the setting off** (`.disable_default_when_invalid(false)`), OK stays enabled and every press submits as above.
- **The summary** (`ValidationSummary`, optional) is hidden until the first submit, then lists every error and updates as they are fixed; it hides again when the last one is. Clicking a line focuses its field. Put it inside the form's root. See [Validation Summary](../widgets/validation-summary.md).

A form that is not a dialog is submitted with `engine.widgets().validate_form(root)`, which returns how many fields are invalid (`0` means accept).

## Engine events

| Event | Fires when |
|---|---|
| `EngineEvent::ValidationChanged { id, valid, message }` | A field became valid or invalid, or its message changed. `message` is empty when valid. |
| `EngineEvent::ValidationFailed { count }` | A submit found `count` invalid fields. |

See [Engine events](../events/engine-events.md).

## Form files

Validators are stored with the form, on each field's object (property tag 4), and the form's timing and `disable_default_when_invalid` on its root (tag 5); see [Form file format](../forms/form-file-format.md). `FormWriter::add_form` saves the validation of the widgets it writes, and `Engine::load_form` installs it again.

### Custom checks

A custom validator is stored by name only, so the program gives it its function. **A custom check with no function never accepts a value**, not even an empty one: a forgotten or misspelled check keeps the form from being accepted instead of letting every value through.

The recommended way is to register the functions before loading. Loading then binds them, and fails, naming the form, each field and check, if any check of the form is still missing:

```rust checked title="src/register.rs"
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormHandle};
use pushrod::error::Result;

/// Registers the "even" check, then loads the Contact form.  Loading fails if the form names a
/// check that has no registered function.
pub fn load(engine: &mut Engine, file: &FormFile) -> Result<FormHandle> {
    engine.register_check("even", |s| s.len() % 2 == 0);
    engine.load_form(file, "Contact")
}
```

The error reads, for example, `form file "Contact": field PASSWORD: custom check "strong" has no function`. Fields are named by their ID symbol, or `object <number>` when they have none. Checks named `chassis.…` never fail loading: the binding Chassis generates for a form made from a struct binds them once the form is loaded.

A program that registers no check loads as in Pushrod 1.0, and binds each function after loading:

```rust checked title="src/load.rs"
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormHandle};
use pushrod::error::Result;

/// Loads the Contact form and gives its "even" checks their function.
pub fn load(engine: &mut Engine, file: &FormFile) -> Result<FormHandle> {
    let handle = engine.load_form(file, "Contact")?;

    if let Some(validation) = engine.widgets().validation_mut(handle.root()) {
        validation.bind_custom("even", |s| s.len() % 2 == 0);
    }

    Ok(handle)
}
```

Until it is bound, a custom check accepts no value. At the form's first check, Pushrod reports every check still missing a function as an `EngineEvent::Error` (naming the form, the field and the check), the field shows `Check "<name>" is missing`, and the form's OK stays disabled.

```mermaid
flowchart TD
    load[Load the form] --> registered{Any check registered?}
    registered -->|yes| bound{Every check bound?}
    bound -->|no| fail[Loading fails, naming each missing check]
    bound -->|yes| ok[The form loads]
    registered -->|no| loaded[The form loads; bind afterwards]
    loaded --> first{Unbound at the first check?}
    first -->|yes| report[EngineEvent::Error, the field shows the check is missing, OK stays off]
    first -->|no| ok
```

In a Chassis project the generated wiring binds each check to a `check_<name>` function, so a missing one stops the build; see [Custom checks](../chassis/projects-and-resources.md#custom-checks).

Actions are different: a widget whose `action` names no registered action is listed by `FormHandle::unbound_actions()` and reported with `EngineEvent::FormActionUnbound`, but loading does not fail. Such a widget does nothing when used, which is safe; a check with nothing behind it would let a wrong value through.

## Reference

| Call | Meaning |
|---|---|
| `FormValidation::new(root)` | The validation of the form under `root`: no fields, checked on leave, OK disabled while invalid. |
| `.field(id, validators)` / `.field_when(id, when)` | Adds a field's validators / gives it its own timing. |
| `.when(when)` / `.disable_default_when_invalid(on)` | The form's timing / whether OK is disabled while invalid. |
| `FormValidation::bind_custom(name, fn)` | Binds every custom check named `name`. |
| `FormValidation::bind_checks(checks)` / `unbound_checks()` | Binds every check with no function from a `CustomChecks` set / lists the checks still missing one. |
| `Engine::register_check(name, fn)` | Gives a custom check its function before forms are loaded; loading then fails if a check is still missing. |
| `Engine::set_validation(form)` | Validates a form, looking messages up in the resources. |
| `WidgetCache::set_validation(form)` / `remove_validation(root)` | The same without resources / stops validating and clears the marks. |
| `WidgetCache::validation(root)` / `validation_mut(root)` / `validations()` | A form's validation, for reading or changing / every validation. |
| `WidgetCache::validate_form(root)` | Submits a form: checks, marks, fills the summary, focuses the first error. Returns the number of invalid fields. |
| `WidgetCache::validation_errors(root)` | The errors shown now, in field order. |
| `EventCtx::request_focus(id)` | Asks to focus another widget after the event, as the summary does. |

Try it in the Showcase's **Form Validation** page: `cargo run -p pushrod-showcase`.

![The Showcase's Form Validation page: an empty Name and Email form with an OK button, a check box Disable OK while the form shows an error, and a status line](/img/screenshots/form-validation-showcase.png)
