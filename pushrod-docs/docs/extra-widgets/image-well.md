---
sidebar_position: 4.991
title: Image Well
description: "A framed slot that takes a picture by drop, paste, or the file chooser."
---

# Image Well

Profile pictures, icons, and document images are set by dropping or choosing a picture into a framed slot. `ImageWell` (module `pushrod_extra_widgets::image_well`, registered as `extra.image_well`) is that slot. It draws its picture scaled to fit inside a frame.

![Four wells: empty with "No image"; outlined with dots while a file is dragged over; holding a picture; and with a square crop over the picture](/img/screenshots/image-well.png)

```mermaid
stateDiagram-v2
    [*] --> Empty
    Empty --> Shown: drop, paste, choose (ImageChanged)
    Shown --> Shown: drop, paste, choose (ImageChanged)
    Shown --> Empty: Delete (ImageChanged)
```

## Creating one

```rust checked title="src/profile.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::image_well::{ImageWell, ImageWellCallbacks};

/// Adds a well for a profile picture.
///
/// # Arguments
///
/// * `engine` - The engine to add it to, whose state is the picture chosen.
pub fn build(engine: &mut Engine<Option<String>>) {
    let well = engine.add_widget(ImageWell::new().square_crop(true).at(20, 20));

    engine.on_image_change(well, |picture, ui, id| {
        *picture = ui
            .get::<ImageWell>(id)
            .and_then(|well| well.get_image())
            .map(str::to_string);
    });
}
```

| Method | What it does |
|---|---|
| `ImageWell::new()` | An empty well, 118 by 118 pixels: the frame, and 4 pixels around it for the outline of a drag. |
| `.image(path)`, `set_image(..)`, `get_image()` | The picture. A file's path; for a pasted picture, a key that `pushrod::image_data::get` returns the bytes of. An empty string clears it, and `get_image` then returns `None`. |
| `.square_crop(on)` | Whether a square shows over the picture. |
| `selection()` | The part inside the square, in the picture's own pixels. `None` without a crop square or a picture, or before the picture is first drawn. |
| `.at(x, y)`, `.size(w, h)` | Position and size. |

The well never changes the picture: cut out `selection()` yourself. Moving the square emits no event, so read it when you need it, such as when the user presses OK.

## Mouse and keyboard

| Input | What happens |
|---|---|
| Drop a `PathBuf` or `Vec<PathBuf>` | Takes the first image file. |
| Double-click, **Return**, or **Space** | Opens Pushrod's file chooser. |
| **Ctrl+V** (**Cmd+V**) | Takes the clipboard's picture, or else the image file whose path is on the clipboard. |
| **Delete** or **Backspace** | Clears the well. |
| Drag inside the square | Moves it. |
| Drag elsewhere on the picture | Draws a new square. |
| Arrow keys, with **Shift** for steps of 10 | Move the square, in picture pixels. |

An image file is one whose name ends in `.png`, `.jpg`, `.jpeg`, `.bmp`, `.gif`, `.tif`, `.tiff`, or `.webp`; other files are ignored. A file that can't be loaded shows a crossed box.

Two limits come from SDL:

- **Pasting a picture** works on the SDL3 backend only. SDL2's clipboard carries text, so on SDL2 copy a file's path instead.
- **The dotted outline** shows for a drag that starts inside the window, and, on SDL3, for files dragged in from the operating system. SDL2 does not report such files before they are dropped, so there they are taken on the drop with no outline first.

A pasted picture is kept in memory for as long as the application runs.

In a form file, `extra.image_well` takes the common properties, `image` (a path), and `square_crop` (a bool). Colors set with `set_style` change the frame and the square (`border_color`), the inside of the frame (`background`), and the text of an empty well (`foreground`).

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ImageChanged { id }` (a custom event) | The user drops, pastes, chooses, or clears a picture | `on_image_change(id, \|state, ui, id\| ..)`, from `ImageWellCallbacks` |

`set_image` from code emits nothing.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Image Well**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: macOS editable NSImageView, the Mac OS 8 image well, KDE KPixmapRegionSelector, avatar pickers in GTK and KDE settings. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
