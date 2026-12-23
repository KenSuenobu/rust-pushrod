# Hello, Chassis

The smallest Chassis application: one form, a greeting label, a label that shows the click count,
and a **Click Me** button.

```sh
cargo run -p chassis-hello
```

Or open `examples/chassis/hello/Cargo.toml` in Chassis and press **F5**.

| | |
|---|---|
| Form | `Main` (`generated::ids::forms::MAIN`) |
| String | `GREETING` (`generated::ids::strings::GREETING`), the greeting label's text |
| Handler | `on_click_me_clicked` in `src/forms/main.rs`, which updates the count label |

## What it exercises

**Chassis**

- Creating a project, and its resource file, `hello.prsc`
- Dropping a `Text` label and a `Button` on a form, and editing their properties
- A string resource by ID, used as a label's text
- The default handler for a button: `on_click_me_clicked`
- `chassis generate` and `chassis check`, which keep `src/generated/` in step with the form and the handler
- Run (F5)

**Pushrod**

- `Text` and `Button` widgets
- `FormFile::from_bytes` and `Engine::load_form`
- `Engine::on_click`, wired by the generated `main_wiring::wire`
- Driving the window with `Engine::dispatch` on the headless backend (`tests/hello.rs`)

## Files

- `hello.prsc`: the resource file.
- `src/forms/main.rs`: the handler, the only code written by hand.
- `src/generated/`: written by Chassis; never edit it. Regenerate with
  `cargo run -p pushrod-chassis -- generate examples/chassis/hello`.
- `examples/make_resources.rs`: made the first version of `hello.prsc`; the project is maintained in
  Chassis since.
- `tests/hello.rs`: clicks the button through `Engine::dispatch` and checks the label.

The mockup is `docs/mockups/chassis-example-hello-1.png`. All text is fictional.
