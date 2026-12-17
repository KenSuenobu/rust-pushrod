---
sidebar_position: 0.5
title: Getting started with Chassis
description: Create a Chassis project that builds and runs, open it again later, save it, and how Chassis keeps you from losing unsaved changes.
---

# Getting started with Chassis

Chassis works on **projects**: ordinary Cargo crates with a resource file. This page shows how to create one, open it again later, and save your work. For what each file of a project is for, see [Projects and resources](./projects-and-resources.md).

## Create a project

1. Choose **File ▸ New** (**Ctrl+N**, or **Cmd+N** on macOS), or click **New** on the toolbar.
2. In the file chooser, go to the folder that will hold the project, type the project's name in **Name** (for example `tip-calculator`), and click **Save**.

![New's file chooser: the Save dialog with the folder /home/user/Projects and tip-calculator typed in the Name field](/img/screenshots/chassis-new-project.png)

Chassis creates a folder with that name and a crate inside it. The package is named after the folder, in lowercase with dashes (`Tip Calculator` becomes `tip-calculator`). The folder must be new or empty, and its name must start with a letter.

| File | What it holds |
|---|---|
| `Cargo.toml` | The crate, its Pushrod dependencies (`pushrod`, `pushrod-widgets`, `pushrod-sdl2`), and `[package.metadata.chassis] resources = "<name>.prsc"`. |
| `<name>.prsc` | The resource file, with one empty form, `MainWindow` (640 × 480). |
| `src/main.rs` | Loads the resource file, opens `MainWindow` with its event wiring, and runs the window until it is closed. |
| `src/forms/mod.rs`, `src/forms/main_window.rs` | Your handler modules. |
| `src/generated/` | The generated resource IDs and event wiring. |

The new project builds and runs without edits. It shows the empty form:

```sh
cd tip-calculator
cargo run
```

After this, `src/main.rs` and `src/forms/` are yours: Chassis never changes them again, except to add handler stubs and to save what you type in the [Code tab](./events-and-code.md) (see [Projects and resources](./projects-and-resources.md)).

## Open a project

1. Choose **File ▸ Open** (**Ctrl+O**), or click **Open** on the toolbar.
2. The file chooser lists folders and `Cargo.toml` files. Go to the project's folder, choose its `Cargo.toml`, and click **Open**.

The window title and the status bar show the project's resource file, such as `Chassis — tip-calculator.prsc`, and its first form opens in the editor.

## Save

Choose **File ▸ Save** (**Ctrl+S**), or click **Save** on the toolbar. Chassis writes the resource file and the handler files you edited in the [Code tab](./events-and-code.md), and regenerates everything in `src/generated/`. The status bar says `Saved <name>.prsc`. Opening the project again after saving gives back every resource exactly as it was saved: forms, strings, images, icons, files, menus, and alerts.

## Unsaved changes

Once the resource file has changes that are not saved, a `*` follows its name in the window title (`Chassis — tip-calculator.prsc *`) and in the status bar (`tip-calculator.prsc *`). Saving clears it.

If you close the window, choose **New**, or choose **Open** while there are unsaved changes, Chassis asks first:

![The alert that asks whether to save: Save changes to contacts.prsc? Your changes are lost if you don't save them. Buttons Save, Don't Save, and Cancel; the status bar shows contacts.prsc *](/img/screenshots/chassis-unsaved-changes.png)

| Button | What happens |
|---|---|
| **Save** (or **Return**) | Saves, then goes on. If the save fails, an error says why and nothing else happens. |
| **Don't Save** | Goes on without saving; the changes are lost. |
| **Cancel** (or **Escape**) | Goes back to the project; nothing is lost. |

```mermaid
flowchart TD
    ask[Close the window, New, or Open] --> modified{Unsaved changes?}
    modified -->|no| go[Go on]
    modified -->|yes| alert[Save changes?]
    alert -->|Save| save[Save the project] --> saved{Saved?}
    saved -->|yes| go
    saved -->|no| stay[Stay, showing the error]
    alert -->|Don't Save| go
    alert -->|Cancel| stay
```

## When something goes wrong

If a project cannot be created, opened, or saved, an error alert names the file and the problem, for example `the folder is not empty`. The status bar shows the same message.

## From code

The same operations are in the `chassis` crate's `project::io` module, for tools and tests:

```rust
use chassis::project::{new_project, open_project, save_project};
use pushrod::registry::WidgetRegistry;

let mut registry = WidgetRegistry::new();
pushrod_widgets::register(&mut registry);

let mut project = new_project("tip-calculator", &registry)?;
let file = project.resource_file().unwrap().clone();

save_project(&mut project, file, &registry)?;

let reopened = open_project("tip-calculator/Cargo.toml")?;
```
