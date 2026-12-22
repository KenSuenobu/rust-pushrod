---
sidebar_position: 40
title: Validation Summary
description: A box that lists every error of a validated form; clicking an error focuses its field.
---

# Validation Summary

`ValidationSummary` (module `pushrod_widgets::validation_summary`): a box that lists every error of a [validated form](../concepts/validation.md), under a title such as "Fix these before saving:". It is optional: a form without one still marks each invalid field.

![A summary with a red border and title, Fix these before saving:, listing Name is required and Email is not a whole address, above the two marked fields](/img/screenshots/form-validation-3.png)

## Creating it

Add it inside the form's root, usually first, so it sits above the fields:

```rust checked title="src/summary.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_widgets::validation_summary::ValidationSummary;

/// Adds an error summary at the top of a form.
pub fn add(engine: &mut Engine, form: WidgetId) -> WidgetId {
    engine.add_child_widget(form, ValidationSummary::new().at(10, 10).width(320).with_title("Please fix:"))
}
```

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `ValidationSummary::new()` | none | empty and hidden | Creates the summary. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper left-hand corner, relative to the parent. |
| `width(w)` | `u32` | `300` | The width in pixels. The height follows the list. |
| `with_title(text)` | `impl Into<String>` | `Fix these before saving:` | The title above the errors. |
| `set_color(color)` | `Color` | white | The fill (from `Widget`). |

## How it behaves

- **Hidden until a submit.** The engine gives it the form's errors once the form has been submitted (OK pressed, or `validate_form`), and keeps them up to date from then on. With nothing to list it is hidden, and a layout skips it.
- **Sized to its list:** 20 pixels for the title and 18 for each error. It asks its layout to make room, so the fields below move down.
- **Clicking an error** moves the keyboard focus to that error's field.
- **Each line** shows the validator's summary text (`with_summary`), or its message when it has none.

## Methods

| Method | Does |
|---|---|
| `set_title(text)` / `title()` | Changes / returns the title. |
| `set_error_color(color)` | Changes the color of the border and title (`Color::ERROR` by default). |
| `errors()` | The errors listed, in field order. |
| `error_at(y)` | The error on the line at a height, or `None`. |

## Properties

| Property | Kind | Default | Values |
|---|---|---|---|
| `title` | text | `Fix these before saving:` | The title. |
| `error_color` | color | `RGB(176, 0, 0)` | The border and title color. |

Registered as `pushrod.validation_summary`, with an optional `title`, so form files can hold it.

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md).

## Events and callbacks

It emits no events of its own. A click on an error focuses the field (`FocusChanged`); the form's `ValidationChanged` and `ValidationFailed` engine events report the errors. See [Form validation](../concepts/validation.md#engine-events).

## Accessibility

A group named by its title, whose description lists the errors, so a screen reader reads them in order.

## Design credits

Inspired by: The ASP.NET validation summary; error lists at the top of web forms. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
