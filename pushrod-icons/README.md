# pushrod-icons

A bundled icon set for [Pushrod](https://pushrod.nobudata.com): the common actions (new, open,
save, cut, copy, paste, undo, redo, find, settings, add, remove, edit, refresh, info, warning,
error, help) and four arrows, at 16 and 24 logical pixels, with 1x and 2x images.

The icons are drawn flat in Pushrod's style (see
[DESIGN_PHILOSOPHY.md](https://github.com/KenSuenobu/rust-pushrod/blob/main/DESIGN_PHILOSOPHY.md)):
one-weight lines, no bevels, gradients, shadows, glass, or rounded corners. They are monochrome:
a widget draws them in its own text color, so they suit light and dark themes and the disabled
look.

```rust
use pushrod::resource::icon;
use pushrod_widgets::image_button::ImageButton;

pushrod_icons::install(16);

let save = ImageButton::new(icon("save"), "Save");
```

The icons are original drawings, licensed under the Apache License, Version 2.0 (see
[LICENSE](LICENSE)). The crate is not released yet; it is built and tested in the workspace.
