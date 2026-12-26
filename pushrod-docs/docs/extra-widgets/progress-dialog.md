---
sidebar_position: 9.96
title: Progress dialog
description: "A modal dialog with a message, a progress bar, and Cancel, for long tasks, shown only when a task takes more than a moment."
---

# Progress dialog

`ProgressDialog` (module `pushrod_extra_widgets::progress_dialog`, registered as `extra.progress_dialog`) is a **modal dialog with a message, a progress bar, and Cancel**, for long tasks such as an export, an import, or a copy. It appears only if the task takes more than a moment.

![Three "Exporting" dialogs: one writing page 12 of 40 with a partly filled bar and "About 1 minute left"; one preparing, with a busy bar; and one cancelling, with Cancel disabled](/img/screenshots/progress-dialog.png)

`ProgressDialog::start(ui, title, message)` returns a `ProgressHandle`. The task reports through the handle, usually from a [timer or idle callback](../concepts/timers-and-idle-callbacks.md), and ends with `finish`.

```mermaid
flowchart LR
  S[start] --> W{finished within the delay?}
  W -->|Yes| Q[No dialog]
  W -->|No| D[Dialog appears]
  D --> P[set_progress and set_message]
  P --> C{Cancel pressed?}
  C -->|Yes| X["Cancelling…: cancelled() is true"]
  C -->|No| P
  X --> F[finish closes the dialog]
  P --> F
```

## Running a task

```rust checked title="src/export.rs"
use std::time::Duration;

use pushrod::engine::{Engine, Ui};
use pushrod_extra_widgets::progress_dialog::{ProgressDialog, ProgressHandle};

/// The export in progress, if any.
#[derive(Debug, Default)]
pub struct Export {
    /// The page to write next, and the dialog's handle.
    task: Option<(u32, ProgressHandle)>,
}

/// Starts an export of 40 pages.  Call it from any callback.
///
/// # Arguments
///
/// * `ui` - The callback's handle.
/// * `export` - The application state.
pub fn start_export(ui: &mut Ui<Export>, export: &mut Export) {
    let progress = ProgressDialog::start(ui, "Exporting", "Preparing...");

    progress.set_time_left(true);
    export.task = Some((0, progress));
}

/// Writes one page on each tick of a timer.  Call it once, at setup.
///
/// # Arguments
///
/// * `engine` - The application's engine.
pub fn install(engine: &mut Engine<Export>) {
    engine.on_timer(Duration::from_millis(50), true, |export, _ui| {
        let Some((page, progress)) = &mut export.task else {
            return;
        };

        if progress.cancelled() || *page == 40 {
            progress.finish();
            export.task = None;
            return;
        }

        // Write the page here.
        *page += 1;
        progress.set_progress(Some(f64::from(*page) / 40.0));
        progress.set_message(format!("Writing page {page} of 40..."));
    });
}
```

| Method of `ProgressHandle` | What it does |
|---|---|
| `set_progress(fraction)` | `Some(0.0)` to `Some(1.0)` fills the bar; `None`, how a task starts, shows a busy bar. |
| `set_message(text)` | The line above the bar. |
| `set_time_left(true)` | Shows an estimate, such as "About 1 minute left", once the task has run for a second and made some progress. Off unless asked for. |
| `set_delay(delay)` | How long the task runs before the dialog appears: 0.5 s unless set. |
| `cancelled()` | Whether Cancel was pressed. |
| `finish()` | Ends the task and closes the dialog. |
| `id()` | The dialog's widget ID. |

- **Cancel** (or **Escape**) does not stop anything by itself. The dialog shows "Cancelling…", disables the button, and waits: the task sees `cancelled()`, stops, and calls `finish`.
- **Always call `finish`**, or the dialog stays open.
- **Don't block the event loop.** The dialog counts time from the frames drawn, so do the work in slices, or on another thread that reports back with `Engine::sender`.
- **Reuse:** a window's finished progress dialog stays in it, hidden, and the next task uses it. A task started right after `finish`, in the same callback, keeps the dialog on screen and shows at once. Two tasks at once get a dialog each.

The parts are ordinary widgets named `title`, `message`, `bar`, `time`, and `cancel`; get one with `ui.widgets().part(progress.id(), "bar")`.

## In a form file

`extra.progress_dialog` takes no properties of its own. It stays hidden until `ProgressDialog::start` uses it, which takes the window's first idle progress dialog that is a child of the root.

## Events and callbacks

| Event | When | Callback |
|---|---|---|
| `CancelRequested { id }` (custom event) | Cancel is pressed | `engine.on_cancel(id, ..)` from `ProgressDialogCallbacks`, and `cancelled()` |

To register `on_cancel` at setup, add the dialog yourself with `engine.add_widget(ProgressDialog::new())` and pass its ID. `start` then uses that dialog when it is idle. Opening and closing emit the usual engine events (`ModalOpened`, `DialogDismissRequested`, `ModalClosed`).

## Notes

- **A window with its own layout:** the dialog is added to the window's root and places itself. A layout on the root must leave it alone, as for an [alert](../widgets/alert.md).

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Progress Dialog**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Qt QProgressDialog, KDE job progress dialogs, the Windows progress dialog, BeOS/Haiku BStatusBar windows. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
