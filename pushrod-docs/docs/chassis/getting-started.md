---
sidebar_position: 0.5
title: Getting started with Chassis
description: A start-to-finish tutorial that builds a page of the Pushrod Showcase in Chassis; and how to create a project, build and run it with F5, open it again later, and save it without losing changes.
---

# Getting started with Chassis

Chassis works on **projects**: ordinary Cargo crates with a resource file. This page starts with a [tutorial](#tutorial-build-a-page-of-the-showcase) that takes you from an empty project to a running application. After it come the details: creating a project, running it, opening it again later, and saving your work. For what each file of a project is for, see [Projects and resources](./projects-and-resources.md).

## Tutorial: build a page of the Showcase

[The Pushrod Showcase](../guides/showcase.md) has one page for every widget. This tutorial builds its **Button** page in Chassis, from an empty project to a running application: two labels and five buttons, two of them with code. A test follows the same steps and compares the result with the Showcase's page.

```mermaid
flowchart LR
    create["1. Create the project"] --> design["2. Place the widgets<br/>and set their properties"]
    design --> code["3. Write two handlers"] --> run["4. Run it"]
```

### 1. Create the project

1. Choose **File ▸ New**.
2. Go to the folder that will hold the project, type `button-page` in **Name**, and click **Save**.

Chassis opens the project's empty form, `MainWindow`, in the Designer.

![The new project: button-page.prsc in the project drawer with one form, MainWindow, which is empty on the design surface; the palette's Basic section is open below the drawer, and the inspector shows the form's properties](/img/screenshots/chassis-tutorial-create.png)

### 2. Place the widgets

Do this for each row of the table, from top to bottom:

1. **Drag the type** from the palette's **Basic** section onto the form, near where it belongs. The new widget is selected, so the inspector shows it.
2. In the inspector, **double-click the value** of `name`, type the one in the table, and press **Return**. The double-click selects the old value, so what you type replaces it.
3. Do the same for `text`, `x`, `y`, `width`, and `height`.

| | Type | `name` | `text` | `x` | `y` | `width` | `height` |
|---|---|---|---|---|---|---|---|
| 1 | Label | `StatesLabel` | `Normal and disabled` | 10 | 10 | 480 | 18 |
| 2 | Button | `NormalButton` | `Normal` | 10 | 34 | 120 | 24 |
| 3 | Button | `DisabledButton` | `Disabled` | 150 | 34 | 120 | 24 |
| 4 | Label | `ActionsLabel` | `Default, cancel, and toggle` | 10 | 80 | 480 | 18 |
| 5 | Button | `OkButton` | `OK` | 7 | 101 | 86 | 30 |
| 6 | Button | `CancelButton` | `Cancel` | 100 | 104 | 80 | 24 |
| 7 | Button | `BoldButton` | `Bold` | 190 | 104 | 80 | 24 |

Four of the buttons behave differently from a plain one. Select each and click its check boxes under **Behavior**:

| Button | Click | What it does |
|---|---|---|
| `DisabledButton` | **enabled**, to clear it | The button is dimmed and cannot be clicked. |
| `OkButton` | **Default** | **Return** clicks it, and it gets a ring. |
| `CancelButton` | **Cancel** | **Escape** clicks it. |
| `BoldButton` | **Toggle**, then **checked** | It stays pressed until you click it again, and starts pressed. |

![The finished form: the label Normal and disabled above the Normal button and the dimmed Disabled button; below them the label Default, cancel, and toggle above OK with its ring, Cancel, and Bold, which is black because it is pressed; BoldButton is selected, and the inspector shows its Toggle and checked boxes checked](/img/screenshots/chassis-tutorial-design.png)

Made a mistake? **Edit ▸ Undo** takes back one change at a time. See [Designing forms](./designing-forms.md) and [The inspector](./inspector.md) for everything else you can do here.

### 3. Write the handlers

1. **Double-click the OK button** on the form. The Code tab opens with a new handler, `on_ok_button_clicked`, and the caret inside it. Type:

   ```rust
   println!("OK clicked");
   ```

2. **Press F12** to go back to the Designer.
3. **Right-click the Cancel button** and choose **Clicked**, the other way to add a handler. Type:

   ```rust
   println!("Cancel clicked");
   ```

4. Choose **File ▸ Save**.

![The Code tab with main_window.rs: on_ok_button_clicked prints OK clicked and on_cancel_button_clicked prints Cancel clicked; the lines Chassis generated are shaded; the inspector's Events tab shows a dot beside CancelButton's Clicked; the status bar says Saved button-page.prsc](/img/screenshots/chassis-tutorial-code.png)

Chassis wires both handlers to their buttons when it saves; you write no registration code. Bold needs no code to change when it is clicked. See [Events and code](./events-and-code.md).

### 4. Run it

**Press F5.** The output panel shows the build, then your application's window opens:

![The running application: the same labels and buttons as on the form, on a light gray window](/img/screenshots/chassis-tutorial-run.png)

- **Click OK**, or press **Return**: the output panel shows `OK clicked`.
- **Click Cancel**, or press **Escape**: it shows `Cancel clicked`.
- **Click Bold**: it switches between pressed and not pressed.

Close the window, or press **Shift+F5** in Chassis, to end the application. You have built a page of the Showcase. Compare it with the original, from a checkout of Pushrod:

```sh
cargo run -p pushrod-showcase
```

and choose **Button** in its page list.

### The same page in the sample project

The whole Showcase also exists as one Chassis project, `examples/chassis-showcase`: its main window and each of its 48 pages is a form, and the Button page you just built is its form `ButtonPage`. Open it with **File ▸ Open**, or run it:

```sh
cargo run -p chassis-showcase
```

[The sample project](./sample-project.md) explains how it is put together, and walks through adding a page with a handler and a layout.

## Create a project

1. Choose **File ▸ New** (**Ctrl+N**, or **Cmd+N** on macOS), or click **New** on the toolbar.
2. In the file chooser, go to the folder that will hold the project, type the project's name in **Name** (for example `tip-calculator`), and click **Save**.

![New's file chooser: the Save dialog with the folder /home/user/Projects and tip-calculator typed in the Name field](/img/screenshots/chassis-new-project.png)

Chassis creates a folder with that name and a crate inside it. The package is named after the folder, in lowercase with dashes (`Tip Calculator` becomes `tip-calculator`). The folder must be new or empty, and its name must start with a letter.

| File | What it holds |
|---|---|
| `Cargo.toml` | The crate, its Pushrod dependencies (`pushrod`, `pushrod-widgets`, and the backends `pushrod-sdl2` and `pushrod-sdl3`), the `sdl2` and `sdl3` features that choose the backend (SDL2 to start with; see [Choosing the backend](#choosing-the-backend-sdl2-or-sdl3)), and `[package.metadata.chassis] resources = "<name>.prsc"`. |
| `<name>.prsc` | The resource file, with one empty form, `MainWindow` (640 × 480). |
| `src/main.rs` | Loads the resource file, opens `MainWindow` with its event wiring, and runs the window, on the chosen backend, until it is closed. |
| `src/forms/mod.rs`, `src/forms/main_window.rs` | Your handler modules. |
| `src/generated/` | The generated resource IDs and event wiring. |

The new project builds and runs without edits. Press **F5** to see its empty form (see [Build and run](#build-and-run)), or use Cargo in a terminal:

```sh
cd tip-calculator
cargo run
```

A project created inside the folder of another Cargo workspace, such as a checkout of Pushrod, also gets an empty `[workspace]` table in its `Cargo.toml`, unless that workspace already lists the folder in its `members`. Without the table, Cargo would refuse to build the project. Remove it if you add the project to that workspace's `members`.

After this, `src/main.rs` and `src/forms/` are yours: Chassis never changes them again, except to add handler stubs and to save what you type in the [Code tab](./events-and-code.md) (see [Projects and resources](./projects-and-resources.md)).

### Start from a template

Choose **File ▸ New from Template…** to start from a working pattern instead of an empty form. Chassis asks which one, then asks for the project's folder as **New** does.

| Template | What it makes |
|---|---|
| **Empty application** | One empty `MainWindow`: the project **New** creates. |
| **Dialog application** | A `MainWindow` with an **Open dialog…** button. The button opens `DialogWindow` as a modal dialog; **OK** counts in the main window and **Cancel** just closes it. |
| **Contacts sample** | A `MainWindow` with a **New contact…** button and a modal `ContactDialog` with **Name** and **Email** fields. **OK** adds the contact and shows the count and the latest contact in the main window; a contact needs a name. |
| **Two windows** | A `MainWindow` with a **Show palette** button that opens `Palette` as a separate window, with its own engine; the palette's **Close** button closes only the palette. `Cargo.toml` marks both forms as windows and starts with `MainWindow` (see [Windows and dialogs](./projects-and-resources.md#windows-and-dialogs)). |

Every template builds and runs unchanged (press **F5**, or run `cargo run` in the project's folder), and is drawn with Pushrod's flat widgets. The choice works like this:

```mermaid
flowchart LR
    pick["File ▸ New from Template…"] --> choice{Template}
    choice --> empty[Empty application]
    choice --> dialog[Dialog application]
    choice --> contacts[Contacts sample]
    choice --> windows[Two windows]
    empty --> folder[Choose the folder]
    dialog --> folder
    contacts --> folder
    windows --> folder
    folder --> project[Project opens]
```

## Build and run

Press **F5**, click **Run ▶** on the toolbar, or choose **Run ▸ Run**. Chassis:

1. saves your unsaved changes, as **Save** does;
2. builds the project with `cargo build`;
3. launches the application, with the arguments, environment, and working directory chosen in **Run ▸ Debug Settings…** (see [Debugging](./debugging.md#debug-settings)).

The first build also compiles Pushrod, so it takes longer than the ones after it. Chassis stays usable while it builds and while the application runs.

![The output panel below the Code tab after a failed build: the caption OUTPUT · 1 error and a dimmed Stop button, the error list with src/forms/contact_dialog.rs:7:24 saying that ids cannot be found, then the build's lines ending in Build failed, which the status bar repeats. In the inspector, the Clicked event is marked with ! and 1 error](/img/screenshots/chassis-output.png)

### Choosing the backend: SDL2 or SDL3

A project runs on one of Pushrod's backends: **SDL2** (`pushrod-sdl2`) or **SDL3** (`pushrod-sdl3`). The choice sits next to **Run ▶** on the toolbar, as two buttons, **SDL2** and **SDL3**; the project's backend is the one pressed. The **Run** menu has the same two items, with a check mark on the project's backend.

Click the other one to switch. Chassis writes the choice into the project's `Cargo.toml`, the status bar says `Backend: SDL3 (feature sdl3 in Cargo.toml); the next Run builds with it`, and the next **Run** builds with it. The output panel says which backend the build used and where the program is: `Built /home/user/Projects/tip-calculator/target/debug/tip-calculator with SDL3`. The choice is saved with the project, so it opens with the same backend, and `cargo run` in a terminal uses it too. You cannot switch while a build or the application is running.

The choice is a Cargo feature. A new project's `Cargo.toml` has both backends as optional dependencies, and the `default` feature names the chosen one:

```toml
[dependencies]
pushrod-sdl2 = { version = "1.0.85", optional = true }
pushrod-sdl3 = { version = "1.0.85", optional = true }

# The backend: Chassis's choice next to Run writes `default`.
[features]
default = ["sdl2"]
sdl2 = ["dep:pushrod-sdl2"]
sdl3 = ["dep:pushrod-sdl3"]
# Starts Pushrod's devtools agent in the debug builds Chassis makes.
devtools = []
```

The `devtools` feature is not a backend: see [The devtools agent](./debugging.md#the-devtools-agent).

`default` is the only line of `Cargo.toml` the backend choice changes; it keeps the other features `default` names, and the rest of the file, comments included. `src/main.rs`, and the generated code that opens [separate windows](./projects-and-resources.md#windows-and-dialogs), pick the backend crate from the feature:

```rust
#[cfg(not(feature = "sdl3"))]
use pushrod_sdl2 as backend;
#[cfg(feature = "sdl3")]
use pushrod_sdl3 as backend;
```

To build with the other backend once, without changing the choice, pass the feature to Cargo: `cargo run --no-default-features --features sdl3`.

:::note
`pushrod-sdl3` builds SDL3 from source the first time, so that first build needs [CMake](https://cmake.org) and a C compiler, and takes longer.
:::

A project made before Chassis offered the choice has no `sdl2` and `sdl3` features, and its `src/main.rs` names `pushrod_sdl2` itself. It stays on SDL2: clicking **SDL3** changes nothing, and an alert says why (`SDL3 is unavailable`). To let such a project choose, give its `Cargo.toml` the dependencies and features above, and replace `pushrod_sdl2::` in `src/main.rs` with the `backend` lines above and `backend::`.

```mermaid
flowchart LR
    pick["SDL2 or SDL3, next to Run ▶"] --> available{Does Cargo.toml have the sdl2 and sdl3 features?}
    available -->|no| reason["Alert: SDL3 is unavailable, and why"]
    available -->|yes| write["Cargo.toml: default = the chosen feature"]
    write --> run["Next Run: cargo build with that backend"]
    run --> built["Output panel: Built … with SDL3"]
```

### The output panel

Run opens the **output panel** below the editor. It shows Cargo's progress, the compiler's warnings and errors, and whatever the application prints. Warnings are marked with a triangle and errors with a filled square. The panel follows the newest line until you scroll up, and keeps the last 10,000 lines; select lines and press **Ctrl+C** (**Cmd+C** on macOS) to copy them (see [Log view](../extra-widgets/log-view.md)). Each run starts with an empty panel.

- **Collapse or open it** with **View ▸ Toggle Output**, or by double-clicking the divider above it.
- **Resize it** by dragging that divider.

### The error list

When the build fails, its errors are listed at the top of the output panel, one row each, with the file, line, column, and message, such as ``src/forms/contact_dialog.rs:7:24  error[E0433]: cannot find module or crate `ids` in this scope``. The caption counts them (`OUTPUT · 2 errors`). Warnings stay in the lines below, and the list is emptied by the next run.

- **Click an error** in a form's handler file (`src/forms/<form>.rs`) to open that form in the [Code tab](./events-and-code.md) with the caret on the error.
- **An error in any other file**, such as `src/main.rs`, cannot open in the Code tab; the status bar says where it is, so you can open it in your own editor.
- **Errors in a handler are marked on its event.** In the inspector's **Events** tab, the event shows `!` instead of the dot, followed by the number of errors: `!  Clicked   on_ok_button_clicked   1 error`.

```mermaid
flowchart LR
    build[Build fails] --> list[Error list: file, line, message]
    build --> events["Events tab: ! on the handler's event"]
    list -->|click| form{In a form's handler file?}
    form -->|yes| code[Code tab, caret on the error]
    form -->|no| status[Status bar names the place]
```

### Stop

Press **Shift+F5**, click **Stop** in the output panel, or choose **Run ▸ Stop** to end the build or the application. **Run** is dimmed until it has ended. Closing Chassis also ends the application.

:::caution
Stop ends the application at once. It gets no chance to save its work.
:::

### When a run fails

The status bar and the last line of the output panel say what happened, and the panel opens if you had collapsed it.

| Message | What it means |
|---|---|
| `Build failed: the errors are listed above` | The code does not compile, or Cargo reported a problem. Nothing is launched. |
| `Build failed: cargo was not found: …` | Install Rust from [rustup.rs](https://rustup.rs), then start Chassis again. |
| `Build failed: the project has no program to run` | The package has only a library. Chassis launches `src/main.rs`. |
| `<name> could not be started: …` | The project was built, but the system could not start the program. |
| `<name> exited with code 3` | The application ended with an error. What it printed is above. |
| `<name> was ended by a signal` | The application crashed, or another program ended it. |

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Building: Run (saves first)
    Building --> Running: built, application launched
    Building --> Idle: build failed, or Stop
    Running --> Idle: application exited, or Stop
```

If the save fails, an alert says why and nothing is built.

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
