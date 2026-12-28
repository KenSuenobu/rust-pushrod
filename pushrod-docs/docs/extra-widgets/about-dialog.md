---
sidebar_position: 9.975
title: About Dialog
description: "An application's About box: icon, name, version, copyright, a website link, and Credits and License pages."
---

# About Dialog

`AboutDialog` (module `pushrod_extra_widgets::about_dialog`, registered as `extra.about_dialog`) is the **About box** every application needs: its icon and name centered, the version and copyright below, the website as a link, and **Credits** and **License** buttons that switch to pages of scrolling text. **OK**, **Return**, and **Escape** close it.

![An About box for Sample App with its icon, version 1.2.0, copyright, and website, and a Credits page with a Back button](/img/screenshots/about-dialog.png)

```mermaid
flowchart LR
  A[About page] -->|Credits or License| T[Text page]
  T -->|Back| A
  A -->|OK, Return, or Escape| C[completion]
  T -->|OK, Return, or Escape| C
```

## Showing it

Everything but the name is optional; Credits and License appear only when their text is set. The sample data here is made up.

```rust checked title="src/about.rs"
use pushrod::engine::Ui;
use pushrod_extra_widgets::about_dialog::AboutDialog;

/// What the application keeps about its About box.
#[derive(Debug, Default)]
pub struct App {
    /// How many times the About box was shown and closed.
    pub shown: u32,
}

/// Opens the About box.  Call it from any callback.
///
/// # Arguments
///
/// * `ui` - The callback's handle.
pub fn about(ui: &mut Ui<App>) {
    AboutDialog::new("Sample App")
        .version("1.2.0")
        .copyright("(c) 2026 Example Corp.")
        .website("https://www.example.com")
        .credits("Jane Doe: design\nJohn Doe: code")
        .license("Sample App is released under the Example License.")
        .open(ui, |app, _ui| app.shown += 1);
}
```

| Method | What it does |
|---|---|
| `AboutDialog::new(name)` | The dialog, 320 by 270 pixels, with the name only. The title bar reads `About <name>`. |
| `icon(path)` | The picture above the name: an image file. Without one, a plain placeholder square is drawn. |
| `version(text)` | Shown as `Version <text>`. |
| `copyright(text)` | Shown as given. |
| `website(url)` | A link that opens the address in the system browser; it shows the address without `http://` or `https://`. |
| `credits(text)` | The Credits page, one credit per line. Without it there is no Credits button. |
| `license(text)` | The License page: the license's name or its full text. Without it there is no License button. |
| `open(ui, completion)` | Adds the dialog to the window, centers it, and opens it as a modal dialog. `completion` runs once after it closes. |
| `from_metadata(name, version, authors, license, homepage)` | A dialog from package metadata (what `from_cargo!` calls). |

The text pages are read-only, scroll when they are long, and **Back** returns to the first page.

## Values from Cargo

`pushrod_extra_widgets::from_cargo!()` builds the dialog from the calling application's `Cargo.toml`: `name`, `version`, `authors` (the credits, one per line), `license` (the License page), and `homepage` (the website). Add what Cargo does not have, such as the copyright and icon, with the methods above:

```rust checked title="src/about.rs"
use pushrod_extra_widgets::about_dialog::AboutDialog;

/// Builds the About box from this package's `Cargo.toml`.
pub fn from_manifest() -> AboutDialog {
    pushrod_extra_widgets::from_cargo!().copyright("(c) 2026 Example Corp.")
}
```

The values are read when your crate is compiled, so they are your application's, not Pushrod's.

The parts are ordinary widgets named `title`, `icon` (only with an icon), `name`, `version`, `copyright`, `website`, `credits`, `license`, `heading`, `text`, `back`, and `ok`; get one with `ui.widgets().part(dialog, "website")`.

## In a form file

`extra.about_dialog` takes `name` (default `Application`), `version`, `copyright`, `website`, `credits`, `license`, and `icon` (an image path). The application opens it with `Ui::open_modal`.

## Events and callbacks

| Event | When | Callback |
|---|---|---|
| (none) | Closed with OK or Escape | The closure given to `open` runs once |

The buttons emit `Clicked`, the website link emits `Activated`, and opening and closing emit the engine events (`ModalOpened`, `DialogDismissRequested`, `ModalClosed`).

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **About Dialog**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: GTK GtkAboutDialog, KDE's About dialog, the macOS standard about panel, Qt's about box, the Atari and Amiga "About" requesters. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
