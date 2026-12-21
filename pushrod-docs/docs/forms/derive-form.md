---
sidebar_position: 12
title: "#[derive(Form)]: a form from a struct"
description: The pushrod-derive crate makes an edit form from a Rust struct with one derive. Each member's type picks its field, the fields are laid out in a Form layout and checked with form validation, and the form is bound both ways to a &mut value.
---

# `#[derive(Form)]`: a form from a struct

Delphi's database form wizard made an edit form from a table in one step. Rust programs keep their data in structs, and writing the matching form by hand (a label, a field, a validator and a binding for every member) is the most repetitive code in a GUI application. The **`pushrod-derive`** crate does it with one derive:

```rust
#[derive(Form)]
struct Person {
    name: String,
    #[form(min = 18, max = 120)]
    age: u32,
    role: Role,
    newsletter: bool,
}
```

`Person::form(&mut person)` returns a `StructForm` bound to the value. Its `build` adds a panel with a "Label: field" row per member, in Pushrod's Form layout, then **Cancel** and **OK**. Every number field is checked with [form validation](../concepts/validation.md): a field with a wrong value shows its error, and OK stays disabled until it is fixed.

![The derived form open as a modal dialog: Name, Age, Height (m), a Role choice button showing Editor, an empty Nickname, a checked "Send the newsletter" check box, and Cancel and OK buttons](/img/screenshots/derive-form.png)

```mermaid
flowchart LR
    S["struct Person<br/>#[derive(Form)]"] -->|"Person::form(&mut person)"| F["StructForm"]
    F -->|"build(cache, parent)"| W["Panel in a Form layout<br/>a field per member, Cancel, OK"]
    F -->|"refresh(cache)"| W
    W -->|"handle_event / update"| V["&mut person"]
    W --> C["Form validation:<br/>errors, OK disabled"]
```

## Setting up

Add the derive crate beside the widgets. The generated code uses the run time in `pushrod_widgets::struct_form`, so `pushrod-widgets` is needed too.

```toml title="Cargo.toml"
[dependencies]
pushrod = "1"
pushrod-widgets = "1"
pushrod-derive = { path = "../pushrod-derive" }
```

`pushrod-derive` is built and tested in the workspace, and is not yet published to crates.io.

## The field for each type

| Member type | Field |
| --- | --- |
| `String` | Text field; a text area with `multiline`; masked with `password` |
| `i8` to `i128`, `u8` to `u128`, `isize`, `usize` | Whole number field, limited to the type's range, or to `min` and `max`; a `u128` field stops at `i128::MAX` |
| `f32`, `f64` | Decimal number field, limited to `min` and `max`, with `decimals` digits after the point (2 by default); the member is shown rounded to them, with the locale's decimal separator |
| `bool` | Check box, labelled with the member's label |
| An enum with `#[derive(FormChoice)]` | Choice button, one option per variant |
| `Option<T>` | The field for `T`, with an empty state: empty text, an empty first option, or a check box in its mixed state |

The label comes from the member's name (`team_size` becomes **Team size**), and an option's label from the variant's name (`SiteAdmin` becomes **Site admin**), unless `label` says otherwise.

A number member that is not an `Option` is required. A number must parse and be in range; text grouped the way the locale writes it (`1,234`) is accepted. A `String` may be empty.

## Attributes

On a member:

| Attribute | What it does |
| --- | --- |
| `label = "..."` | The label beside the field |
| `help = "..."` | The tooltip of the label and the field |
| `skip` | No field; the member keeps its value |
| `read_only` | The field shows the member, disabled, and is never written back |
| `multiline` | A `String` is edited in a text area; other members ignore it |
| `password` | A `String` is masked |
| `min = N`, `max = N` | The range of a number field; the error message names it |
| `decimals = N` | The digits a decimal field accepts after the point |

On a variant: `label = "..."`.

```rust checked title="src/main.rs"
use pushrod::cache::WidgetCache;
use pushrod_derive::{Form, FormChoice};
use pushrod_widgets::panel::Panel;

#[derive(FormChoice, Debug, Clone, Copy, PartialEq)]
enum Role {
    Viewer,
    Editor,
    #[form(label = "Site admin")]
    Admin,
}

#[derive(Form)]
struct Person {
    #[form(help = "As it appears on badges")]
    name: String,
    #[form(min = 18, max = 120)]
    age: u32,
    #[form(label = "Height (m)", min = 0.5, max = 2.5)]
    height: f64,
    role: Role,
    nickname: Option<String>,
    #[form(label = "Send the newsletter")]
    newsletter: bool,
    #[form(skip)]
    visits: u32,
}

fn main() {
    let mut person = Person {
        name: "Sample Person".to_string(),
        age: 34,
        height: 1.72,
        role: Role::Editor,
        nickname: None,
        newsletter: true,
        visits: 12,
    };
    let mut cache = WidgetCache::new();
    let parent = cache.add(Box::new(Panel::new().size(400, 360)));
    let mut form = Person::form(&mut person);
    let widgets = form.build(&mut cache, parent);

    // One field per member but `visits`, then Cancel and OK.
    assert_eq!(widgets.fields.len(), 6);
    assert_eq!(form.fields()[4].options.label, "Nickname");
}
```

## Binding both ways

`StructForm` borrows the value only while it is used, so it works in an engine callback, where the value lives in the application state. Keep the `FormWidgets` that `build` returned, and attach a new form to them each time:

| Method | Direction | When |
| --- | --- | --- |
| `build(cache, parent)` | value → widgets | Once: adds the widgets and their validation |
| `refresh(cache)` | value → widgets | Before showing the form again, or after the program changed the value; it clears the errors the fields showed |
| `handle_event(cache, event)` | widgets → value | On every event: the field that sent it is written, if it is valid |
| `update(cache)` | widgets → value | When OK is pressed: every changed, valid field is written |

A field that holds an invalid value is never written: the member keeps its last valid value. A field that shows what its member already holds is left alone, so an untouched `f64` keeps every digit, and an untouched `String` keeps a tab or line break its one-line field can't show.

```rust
// Edit person...: show the current values, then run the dialog until OK or Cancel.
engine.on_click(edit, move |person, ui| {
    Person::form(person).attach(&widgets).refresh(ui.widgets());

    let form = widgets.clone();

    ui.open_modal(dialog, move |person, ui, dismissed_by| {
        if dismissed_by == form.ok {
            Person::form(person).attach(&form).update(ui.widgets());
        }
    })
    .ok();
});
```

To keep the value in step with every keystroke instead, call `handle_event` from `engine.on_event`. Cancel then cannot undo the edits, so keep a copy of the value if it should.

## Errors at compile time

A member whose type has no field fails to compile, with the error at the member:

```text
error: #[derive(Form)] cannot make a field for member `items` of type `Vec<String>`: it holds
       other values. Use String, an integer, a float, bool, an enum with #[derive(FormChoice)],
       or Option of these, or mark the member #[form(skip)]
 --> src/main.rs:4:12
  |
4 |     items: Vec<String>,
  |            ^^^^^^^^^^^
```

Any other type without a field, such as an enum without `#[derive(FormChoice)]`, is reported by the compiler at the member's type: ``error[E0277]: `Size` is not a type `#[derive(Form)]` can edit``. A tuple struct, an enum given to `#[derive(Form)]`, a variant with fields given to `#[derive(FormChoice)]`, and an unknown attribute fail the same way.

## The example

`cargo run -p pushrod-derive --example derive_form` opens a window with a summary of a person and **Edit person...**. Type an age under 18, or clear the height, and leave the field: it shows its error and OK turns off. **OK** writes the edits to the person and the summary shows them; **Cancel** leaves the person as it was.
