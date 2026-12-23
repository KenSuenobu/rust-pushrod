# Image viewer

Pictures from the resource file, by ID, in a scrollable container. **Previous** and **Next** (or
the **P** and **N** keys) step through the pictures; the caption names the picture and its place in
the set.

```sh
cargo run -p chassis-image-viewer
```

Or open `examples/chassis/image-viewer/Cargo.toml` in Chassis and press **F5**.

| | |
|---|---|
| Form | `Main` (`generated::ids::forms::MAIN`) |
| Images | `HILLS`, `STREET`, `HARBOR` (`generated::ids::images`) |
| Strings | `CAPTION_HILLS`, `CAPTION_STREET`, `CAPTION_HARBOR` (`generated::ids::strings`) |
| Handlers | `on_previous_clicked` and `on_next_clicked` in `src/forms/main.rs`, which step through `ids::images` in order, going round at either end, and update the caption from the string resources |

## What it exercises

**Chassis**

- Creating a project, and its resource file, `image-viewer.prsc`
- Importing images, and adding strings, in the resource editors
- Image and string resources by ID (`ids::images`, `ids::strings`)
- Dropping `Button`, `Text` and `Panel` widgets on a form, and editing their properties
- The default handlers for a button: `on_previous_clicked` and `on_next_clicked`
- `chassis generate` and `chassis check`, which keep `src/generated/` in step with the form and the handlers
- Run (F5)

**Pushrod**

- The `ImageWidget`, shown from an `ImageHandle` key (`Resources::image`)
- A scrollable `Container` for large images: the pictures are larger than the viewport, so its
  scroll bars appear, and each picture starts at the upper left-hand corner
- `Action` with a `Shortcut` (**P** and **N**), and `Engine::on_action`
- `Engine::load_form`, `Engine::set_resources`, and `Engine::on_click`, wired by the generated `main_wiring::wire`
- Driving the window with `Engine::dispatch` on the headless backend (`tests/image_viewer.rs`)

## Files

- `image-viewer.prsc`: the resource file, with the form, the three pictures and the captions.
- `src/forms/main.rs`: the handlers, the only form code written by hand.
- `src/app.rs`: loads the form, and puts the `Container` in the form's `VIEWPORT` panel (a
  `Container` is built in code, not on a form).
- `src/generated/`: written by Chassis; never edit it. Regenerate with
  `cargo run -p pushrod-chassis -- generate examples/chassis/image-viewer`.
- `examples/make_resources.rs`: made the first version of `image-viewer.prsc`, and drew the
  pictures; the project is maintained in Chassis since.
- `tests/image_viewer.rs`: clicks the buttons and presses the keys through `Engine::dispatch`, and
  checks the caption, the picture and the scroll position.

The pictures are flat-color drawings made for this project, so they carry no license. The mockup is
`docs/mockups/chassis-example-image-viewer-1.png`. All text is fictional.
