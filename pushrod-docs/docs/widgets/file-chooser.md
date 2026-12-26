---
sidebar_position: 18.98
title: File Chooser
description: A modal Open, Save, or Choose-folder dialog drawn by Pushrod, with a folder field, a filter, a file list, and a completion closure that gets the chosen path or None. Optionally, the system's own dialogs on Windows and macOS.
---

# File Chooser

`FileChooser` (module `pushrod_widgets::file_chooser`): a modal dialog for choosing a file to open, a name to save under, or a folder. Pushrod draws it from its own widgets, so it looks the same on every platform. An application can opt in to the [system's own dialogs](#native-chooser-on-windows-and-macos) on Windows and macOS. `ui.file_chooser(..)` builds it, opens it as a [modal dialog](../forms/modal-dialogs.md), and removes it when it closes. A completion closure then gets `Some(path)`, or `None` if the user cancelled.

The file chooser is a [composite widget](../guides/composite-widgets.md): its fields are [Text Fields](text-field.md), its list is a [List View](list-view.md), and its buttons are [Buttons](button.md), so each can be retrieved and restyled.

![An Open file chooser over a darkened window: a Folder field showing /home/user/projects, a Filter field showing *.rs with two filter choices beside it, a list with "..", "src/", and three Rust files with main.rs selected, a Name field showing main.rs, and Open and Cancel buttons](/img/screenshots/file-chooser.png)

```mermaid
flowchart TD
    A[Default button, Return, or a double-click in the list] --> F{Folder field edited?}
    F -->|yes| N[Go to that folder]
    F -->|no| D{Is the choice a folder?}
    D -->|yes| N
    D -->|no| M{Mode}
    M -->|Open, file exists| R["Close: Some(path)"]
    M -->|Open, no such file| S[Stay open]
    M -->|Save, name not empty| R
    C[Cancel or Escape] --> X[Close: None]
```

## Creating it

```rust checked title="src/open.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_widgets::button::Button;
use pushrod_widgets::file_chooser::{FileChooserExt, FileChooserMode};
use std::path::PathBuf;

/// Adds an Open... button that asks for a Rust file and remembers the answer.
pub fn build_open_button(engine: &mut Engine<Option<PathBuf>>) -> WidgetId {
    let open = engine.add_widget(Button::new("Open...").at(20, 20).size(120, 24));

    engine.on_click(open, |_chosen, ui| {
        ui.file_chooser(FileChooserMode::Open, ".", "*.rs", |chosen, _ui, path| {
            // `None` means the user cancelled; keep the earlier answer.
            if path.is_some() {
                *chosen = path;
            }
        });
    });

    open
}
```

`ui.file_chooser(mode, start, filter, completion)` takes:

| Argument | Type | Meaning |
|---|---|---|
| `mode` | `FileChooserMode` | `Open` chooses a file that exists; `Save` chooses a name, which need not exist; `Folder` chooses a folder that exists. It sets the title and the default button's label. |
| `start` | a path | The folder listed first. |
| `filter` | `&str` | The patterns files must match; empty lists every file. |
| `completion` | `FnOnce(&mut S, &mut Ui<S>, Option<PathBuf>)` | Runs once after the dialog is removed, with the chosen path or `None`. |

It returns a `FileChooserHandle` (`id()`, `parts()`, `add_button`, `add_filter_choice`). The chooser is 450 by 310 pixels and centers itself in the window.

A chooser can also be built by hand with `FileChooser::new(mode, start).filter("*.txt").name("notes.txt")` and opened with `ui.open_modal`; `name` sets the text the Name field starts with, such as a suggested name to save under.

## Using it

| Part | What the user does |
|---|---|
| Folder | Types a folder and presses Return to go there. A folder that does not exist is replaced by the current one. |
| Filter | Types patterns with `*` (any run of characters) and `?` (one character), separated by commas: `*.png, *.bmp`. Letters match in either case. The list follows as the filter is typed. Folders are always listed. |
| List | `..` goes up; a name ending in `/` is a folder. Clicking a file puts its name in the Name field. A double-click, or Return, enters a folder or chooses a file. Arrow keys and typing a name's first letters move the selection. |
| Name | Types the file to open or the name to save under. A folder name, `..`, or a whole path also works. |
| Default button | `Open`, `Save`, or `Choose`, drawn inside a [ring](./button.md#the-default-button); Return presses it. It enters a folder if the name is one; otherwise it chooses the file. |
| `Cancel` | Closes with `None`; Escape presses it. |

The list shows `..` first (unless the folder is the root), then folders, then files, each sorted by name ignoring case. Nothing is hidden.

In `Save` mode a name that already exists is returned like any other: the application decides whether to ask before overwriting, for example with an [alert](alert.md) from the completion closure. Browsing folders keeps a typed name.

## Choosing a folder

`FileChooserMode::Folder` lists folders only, so the Filter field does nothing. Selecting a row puts its name in the Name field, and `Choose` takes that folder. While the field is empty, `Choose` takes the folder being listed. A double-click still enters a folder. A folder chooser is always Pushrod's own, also with [native dialogs](#native-chooser-on-windows-and-macos) turned on.

## Buttons and filter choices

`add_button` adds a button at the lower left, such as `New Folder`. It does not close the dialog; the application acts on its `Clicked` event and calls `FileChooser::reload` if it changed the folder. `add_filter_choice` adds a button beside the Filter field that puts its pattern in the field.

```rust checked title="src/save.rs"
use pushrod::engine::Ui;
use pushrod::event::Event;
use pushrod::widget::Widget;
use pushrod_widgets::button::Button;
use pushrod_widgets::file_chooser::{FileChooser, FileChooserExt, FileChooserMode};
use std::path::PathBuf;

/// Opens a Save chooser for a fictional report, with filter choices and a New Folder button.
pub fn save_report(ui: &mut Ui<Option<PathBuf>>) {
    let mut chooser = ui.file_chooser(FileChooserMode::Save, ".", "*.txt", |saved, _ui, path| {
        *saved = path;
    });

    chooser.add_filter_choice(ui, "*.txt");
    chooser.add_filter_choice(ui, "*");
    chooser.add_button(ui, "New Folder");
}

/// Call from `Engine::on_event`: creates the folder when New Folder is clicked.
pub fn follow_new_folder(ui: &mut Ui<Option<PathBuf>>, event: &Event) {
    let Event::Clicked { id, .. } = event else {
        return;
    };

    if ui.get::<Button>(*id).map(Button::get_text).as_deref() != Some("New Folder") {
        return;
    }

    // An added button is a part of the chooser, so the chooser is its parent.
    let Some(chooser) = ui.widgets().get(*id).map(|button| button.get_parent()) else {
        return;
    };
    let folder = ui
        .get::<FileChooser>(chooser)
        .map(|chooser| chooser.folder().join("New Folder"));

    if folder.is_some_and(|folder| std::fs::create_dir(folder).is_ok()) {
        let _ = FileChooser::reload(ui.widgets(), chooser);
    }
}
```

## Native chooser on Windows and macOS

Pushrod's chooser is the default on every platform. An application whose users expect the system's Open and Save dialogs (with iCloud, OneDrive, and network locations), or that runs in a sandbox, can opt in to them:

```rust checked title="src/native.rs"
use pushrod::engine::Engine;
use pushrod::file_dialog::FileChooserStyle;

/// Shows the system's dialogs on Windows and macOS, and Pushrod's chooser everywhere else.
pub fn use_native_dialogs<S>(engine: &mut Engine<S>) {
    engine.set_file_chooser_style(FileChooserStyle::NativeWhereAvailable);
}
```

Nothing else changes: `ui.file_chooser(..)` takes the same arguments, and the completion closure gets the same `Some(path)` or `None`. The style counts for every window of the application. A callback can change it with `ui.set_file_chooser_style(..)`, for example from a settings page, and `ui.has_native_file_dialog()` tells whether the choice makes a difference here.

| Platform and backend | `Pushrod` (default) | `NativeWhereAvailable` |
|---|---|---|
| Windows, `pushrod-sdl2` | Pushrod's chooser | The system's dialogs (`IFileOpenDialog`, `IFileSaveDialog`) |
| macOS, `pushrod-sdl2` | Pushrod's chooser | The system's panels (`NSOpenPanel`, `NSSavePanel`), as a sheet of the window |
| Linux, the BSDs, the browser, and every other system | Pushrod's chooser | Pushrod's chooser; no desktop portal, GTK, or Qt dialog is used |
| Any platform, `pushrod-sdl3` | Pushrod's chooser | Pushrod's chooser |

```mermaid
flowchart TD
    A["ui.file_chooser(..)"] --> S{Style}
    S -->|Pushrod| P[Pushrod's chooser]
    S -->|NativeWhereAvailable| B{Does the backend have native dialogs?}
    B -->|no| P
    B -->|yes| N[The system's dialog]
    N -->|could not open| W[A warning is logged] --> P
    N -->|a file, or cancelled| C[Completion closure]
    P -->|a file, or cancelled| C
```

What to know about the native dialogs:

- **They open once the current callbacks have returned,** and the window waits until the user closes them: timers, animations, and the application's other windows stand still.
- **The start folder and the filter are passed on.** Windows offers the filter as the file type. The macOS Open panel grays out files that don't match; its Save panel has no filter.
- **Overwriting.** The macOS Save panel asks before replacing a file, and an application can't turn that off. The Windows dialog doesn't ask, like Pushrod's chooser, so the application still decides.
- **Parts belong to Pushrod's chooser.** Restyling parts, `add_button`, and `add_filter_choice` have no effect on a native dialog. The calls are harmless, and they do show if the native dialog can't open and Pushrod's chooser takes its place.

To try it, run the [Showcase](../guides/showcase.md) on Windows or macOS (`cargo run -p pushrod-showcase`), open the **File Chooser** page, and tick **Use the system's dialogs**.

## Methods

| Method | Does |
|---|---|
| `mode()` | `Open`, `Save`, or `Folder`. |
| `folder()` | The folder being listed. |
| `entries()` | The rows of the list: each an `Entry { name, is_dir }`. |
| `filter_choices()` | The patterns added with `add_filter_choice`. |
| `result()` | The chosen path, once the default button has chosen one. |
| `FileChooser::add_button(cache, chooser, label)` | Adds a button at the lower left; returns its ID. |
| `FileChooser::add_filter_choice(cache, chooser, pattern)` | Adds a filter choice; returns its ID. The choices share the space beside the Filter field, so each gets narrower as more are added. |
| `FileChooser::reload(cache, chooser)` | Reads the folder again. |
| `typed_parts()` | The `FileChooserParts { folder, filter, list, name, buttons }`. |

The functions that take a `cache` return an `Error` if `chooser` does not exist or is not a file chooser. The handle's `add_button` and `add_filter_choice` take the callback's `Ui` instead and return `None` once the chooser is closed.

The module `pushrod_widgets::file_chooser::listing` has the functions the chooser lists with: `list_folder(dir, filter)`, `matches_filter(name, filter)`, and `matches_pattern(name, pattern)`.

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, `is_enabled`/`set_enabled`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md).

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| (completion) | The default button chooses a file, or `Cancel` | The completion closure `FnOnce(&mut S, &mut Ui<S>, Option<PathBuf>)` |

The chooser emits no event of its own. Its parts emit theirs (`SelectionChanged` from the list, `TextChanged` from the fields, `Clicked` from the buttons), and opening and closing it emits the [engine events](../events/engine-events.md) of any modal dialog: `ModalOpened`, `DialogDismissRequested`, `ModalClosed`, and `WidgetRemoved`. `FileChooserOpened { id }` and `FileChooserClosed { id }` are emitted as well, also when a [native dialog](#native-chooser-on-windows-and-macos) is shown. Like every widget it can also receive application-defined custom events in `handle_event`.

## Parts

| Part | Type | Holds |
|---|---|---|
| `title` | `Text` | The title: `Open`, `Save`, or `Choose`. |
| `folder_label`, `filter_label`, `name_label` | `Text` | `Folder:`, `Filter:`, `Name:`. |
| `folder` | `TextField` | The folder being listed. |
| `filter` | `TextField` | The filter. |
| `filter_choice:0`, ... | `Button` | The filter choices. |
| `list` | `ListView` | The folder's entries. |
| `name` | `TextField` | The chosen name. |
| `button:0`, `button:1`, ... | `Button` | The default button, `Cancel`, then the added buttons. |

Every part is a normal widget, so its font, colors, and text can be changed through the cache:

```rust checked title="src/restyle.rs"
use pushrod::engine::Ui;
use pushrod::color::Color;
use pushrod_widgets::button::Button;
use pushrod_widgets::file_chooser::FileChooserHandle;
use pushrod_widgets::text::Text;

/// Renames the default button and shows the Name label in dark red.
pub fn restyle<S>(ui: &mut Ui<S>, chooser: &FileChooserHandle) {
    if let Some(button) = ui.get_mut::<Button>(chooser.parts().buttons[0]) {
        button.set_text("Import".to_string());
    }

    let label = ui.widgets().part(chooser.id(), "name_label");

    if let Some(text) = label.and_then(|id| ui.get_mut::<Text>(id)) {
        text.set_font_color(Color::RGB(160, 0, 0));
    }
}
```

## Notes

- Drawn as in the design mockup: a 450 by 310 dialog with a white title strip, three labelled fields, a six-row list, and two 90 by 26 buttons at the lower right.
- The scroll bar appears in the list only when the folder has more than six entries.
- A folder that cannot be read lists only `..`, and the dialog stays open.
- Pressing Return while the list has the focus acts on the selected row, not on the Name field.
- The folder is read when the chooser opens, when the user goes to another folder, when the filter changes, and on `reload`; it is not watched for changes.

## Design credits

Inspired by: File selectors on TOS, Motif, AmigaOS, Qt, and GTK. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Choosing several files at once.
