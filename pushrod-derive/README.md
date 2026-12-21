# pushrod-derive

Derive macros for the [Pushrod](https://pushrod.nobudata.com) UI library.

`#[derive(Form)]` makes an edit form from a struct with named fields: one labelled field per
member, chosen from the member's type, laid out in a Form layout, checked with form validation,
and bound both ways to a `&mut` value with `Type::form(&mut value)`. `#[derive(FormChoice)]`
lets an enum whose variants have no fields be a member, edited with a choice button.

```rust
use pushrod_derive::{Form, FormChoice};

#[derive(FormChoice)]
enum Role {
    Viewer,
    Editor,
}

#[derive(Form)]
struct Person {
    #[form(help = "As it appears on badges")]
    name: String,
    #[form(min = 18, max = 120)]
    age: u32,
    role: Role,
    nickname: Option<String>,
    newsletter: bool,
}
```

The generated code uses the run time in `pushrod_widgets::struct_form`, so a crate that derives
`Form` depends on `pushrod-widgets` too.

Run the example with `cargo run -p pushrod-derive --example derive_form`, and see the
documentation page *#[derive(Form)]: a form from a struct* under Forms.

Licensed under the Apache License, Version 2.0.
