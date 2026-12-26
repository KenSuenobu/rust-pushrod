---
sidebar_position: 9.98
title: Recent files menu
description: "An Open Recent submenu that remembers the last files opened, dims the missing ones, and offers Clear Menu."
---

# Recent files menu

`RecentFiles` (module `pushrod_extra_widgets::recent_files_menu`, registered as `extra.recent_files_menu`) keeps the list behind an **Open Recent** submenu: the last files opened, the latest first, remembered between runs.

![A File menu with Open Recent open: "1 contacts.prsc" highlighted, "2 /home/user/pro…/settings.prsc", a dimmed "3 old-demo.prsc", a separator, and Clear Menu](/img/screenshots/recent-files-menu.png)

```mermaid
flowchart LR
  A[add path] --> L[List, latest first]
  L --> M[Submenu rebuilt]
  M -->|file chosen| C[RecentChosen]
  M -->|Clear Menu| E[List emptied]
  C --> O[Application opens the file] --> A
```

## Using it

`RecentFiles` is a widget that draws nothing. Add it to the window, put the submenu from `menu()` in your menu bar, and tie the two together with `bind_recent_files`:

```rust checked title="src/recent.rs"
use pushrod::engine::Engine;
use pushrod::error::Result;
use pushrod_extra_widgets::recent_files_menu::{RecentFiles, RecentFilesCallbacks};
use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};

/// What the application has open.
#[derive(Debug, Default)]
pub struct Opened {
    /// The file shown in the window.
    pub file: Option<std::path::PathBuf>,
}

/// Adds a menu bar whose File menu has an Open Recent submenu.
///
/// # Arguments
///
/// * `engine` - The window's engine.
///
/// # Errors
///
/// The error from binding the submenu.
pub fn add_menu(engine: &mut Engine<Opened>) -> Result<()> {
    let recent = RecentFiles::new(10).application("Sample App");
    let file = Menu::new("_File").item(MenuItem::new("Open _Recent").submenu(recent.menu()));
    let bar = engine.add_widget(MenuBar::new().size(400, 24).menu(file));
    let list = engine.add_widget(recent);

    // The submenu belongs to the File menu's first item.
    let cache = engine.widgets();
    let submenu = cache
        .get_as::<MenuBar>(bar)
        .and_then(|bar| bar.menus().first().copied())
        .and_then(|file| cache.get_as::<Menu>(file)?.items().first().copied())
        .and_then(|item| cache.get_as::<MenuItem>(item)?.submenu_id())
        .expect("the File menu was just made");

    engine.bind_recent_files(list, submenu)?;
    engine.on_recent_choose(list, move |opened, ui, path| {
        opened.file = Some(path.to_path_buf());

        // Opened, so it goes to the top.
        if let Some(recent) = ui.get_mut::<RecentFiles>(list) {
            recent.add(path);
        }
    });
    Ok(())
}
```

Call `add(path)` whenever a file is opened or saved, however it was chosen.

| Method of `RecentFiles` | What it does |
|---|---|
| `new(max)` | An empty list of at most `max` files. |
| `application(name)` | Keeps the list in `recent-files.txt` in the application's configuration directory, and loads it. |
| `file(path)` | Keeps the list in a file you name, and loads it. |
| `store(saved, save)` | Starts from `saved`, and gives `save` the whole list each time it changes. |
| `add(path)` | Moves the file to the top, and drops the oldest past the maximum. A relative path is made absolute. |
| `clear()` | Empties the list, as **Clear Menu** does. |
| `files()` | The files, the latest first. |
| `menu()` | The submenu, to give to `MenuItem::submenu`. |
| `attach(cache, id, submenu)` | Fills the submenu where there is no `Engine` to hand, such as inside a callback. |
| `follow(ui, id, event)` | With `attach`: pass it each event. It returns the file chosen. |

## The menu

- **Numbered items.** The first nine have the mnemonics **1** to **9**, and the tenth **0**.
- **Names and paths.** An item shows the file's name. When two files have the same name, those items show the whole path. Text longer than 29 characters is shortened in the middle. If two items would then read the same, they are cut at the start instead, and if that does not tell them apart either, they are not shortened.
- **Missing files** are dimmed and cannot be chosen. They stay in the list, so a file on a drive that is plugged in again comes back. Files are looked for again each time a menu opens.
- **Clear Menu** is under a separator. With no files it is the only item, and it is dimmed.

The list is saved as one path per line. A path that is not UTF-8, or has a line break in it, is not saved. A file that cannot be written is logged.

## In a form file

`extra.recent_files_menu` takes `max` (default 10) and `application` (the name the list is saved under; without it the list is not saved). The application binds it to a submenu of its menu bar as above.

## Events and callbacks

| Event | When | Callback |
|---|---|---|
| `RecentChosen { id, path }` | A file is chosen | `on_recent_choose(id, ..)` |

**Clear Menu** posts no event.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Recent Files**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: KDE's recent-files action, Open Recent on macOS, most-recently-used lists in Win32 and Delphi, GTK's recent manager. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
