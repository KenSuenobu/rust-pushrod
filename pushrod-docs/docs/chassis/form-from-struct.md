---
sidebar_position: 6.7
title: New form from a struct
description: Chassis makes an editable form for one of your program's structs, and generates the code that fills the form from a value and writes it back.
---

# New form from a struct

Your program already describes its data in structs. **File ▸ New Form from Struct…** makes an edit form for one of them, with a labelled field for each member, that you then rearrange and style like any other form.

![The New Form from Struct dialog: the list holds Member and Order; with Member selected, the preview lists a text field, a whole number field, a number field, a check box, and the skipped member tags; Create and Cancel are at the bottom](/img/screenshots/chassis-from-struct.png)

## Make a form

1. Write the struct in your program, such as in `src/model.rs`, with `mod model;` in `src/main.rs`, and save the file:

   ```rust
   pub struct Member {
       pub name: String,
       pub age: u8,
       pub fee: Option<f64>,
       pub newsletter: bool,
       pub tags: Vec<String>,
   }
   ```

2. In Chassis, choose **File ▸ New Form from Struct…**.
3. Choose **Member** in the list. The preview shows its fields, then the members that get none, with the reason.
4. Click **Create**, or press **Return**, or double-click the struct.

The new form is named after the struct (`Member`, or `Member2` if that name is taken) and opens in the designer: a [Form layout](./designing-forms.md) with the labels and fields, then **Cancel** and **OK**. Making it is one undo step. Save the project to generate its binding.

## The fields

The fields, labels, and checks are those [`#[derive(Form)]`](../forms/derive-form.md) gives the same struct, and the `#[form(...)]` attributes `label`, `help`, `skip`, `read_only`, `min`, and `max` are read.

| Member type | Field | Checks |
|---|---|---|
| `String` | Text field | None |
| `i8` to `i128`, `u8` to `u128`, `isize`, `usize` | Text field | A whole number in the type's range, or from `min` to `max`; required unless optional |
| `f32`, `f64` | Text field | A number, from `min` to `max` if given; required unless optional |
| `bool` | Check box | None |
| `Option<T>` of the above | The field for `T` | An empty field means `None` |

These members are listed as skipped:

| Member | Why |
|---|---|
| A collection, tuple, reference, or other type with no field | There is nothing to edit it with |
| A `FormChoice` enum | A form file holds no choice button yet |
| A `multiline` or `password` text | A form file holds no text area or masked field yet |
| A private member, or any member of a private struct, outside the crate root | The generated code cannot reach it; make it `pub` or `pub(crate)` |

Numbers are read in the engine's locale, as a derived form reads them. A form file stores each number check by name, so `show` connects it: until `show` has run, the field checks only that a required number is filled in.

Generic structs, tuple structs, and structs with no members are not listed. Structs in `src/bin` and `src/generated` are not read.

## Use the form in your program

Saving writes `src/generated/<form>_binding.rs` with two functions:

- `show(cache, form, &value)` fills the fields from a value.
- `store(cache, form, &mut value)` writes each changed field that holds a valid value, and returns how many it wrote.

A new project's `src/main.rs` opens only its first form, `MainWindow`. To edit a value in the new form, keep the value and the loaded form in your `AppState`:

```rust
#[derive(Debug, Default)]
pub struct AppState {
    pub member: model::Member,
    pub form: Option<pushrod::form::FormHandle>,
}
```

In `main`, load `Member` in place of `MainWindow`, fill its fields, and keep the handle (with `let mut state = AppState::default();`, and `state` passed to `pushrod_sdl2::run`):

```rust
let form = engine.load_form(&file, "Member").expect("the form Member");

generated::member_binding::show(engine.widgets(), &form, &state.member);
generated::member_wiring::wire(&mut engine, &form);
state.form = Some(form);
```

Then [add a `Clicked` handler](./events-and-code.md) to the **OK** button and write the fields back:

```rust
pub fn on_ok_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    if let Some(form) = &state.form {
        crate::generated::member_binding::store(ui.widgets(), form, &mut state.member);
    }
}
```

`AppState` derives `Debug` and `Default`, so derive both on `Member` too.

A field holding text that is not valid, such as `12` where the smallest age is 18, is not written: the member keeps its value.

## Changing the form or the struct

```mermaid
flowchart LR
    src["Your struct"] --> save["Save"]
    form["The form in the designer"] --> save
    save --> binding["src/generated/member_binding.rs"]
```

Every save writes the binding again from the form and the struct as they are then. The file's first lines record which struct the form belongs to, so keep them; the file is otherwise Chassis's.

- A field is bound while its **ID is the member's name**. Give it another ID, or delete it, and it is no longer bound.
- Move, restyle, or add widgets as you like. A new member of the struct gets no field on its own: add a text field or check box and give it the member's name as its ID.
- Renaming the form renames the binding file and its `ids` module; update the code that names them.
- If the struct is moved or deleted, the binding keeps only its record, and the code that calls it no longer compiles until the struct is back.
