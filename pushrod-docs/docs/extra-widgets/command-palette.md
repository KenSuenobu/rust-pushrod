---
sidebar_position: 5
title: Command palette
description: "A pop-up search box listing every command: Ctrl+Shift+P opens it, typing filters by fuzzy match, Return runs the command, and extra sources list other things behind a prefix."
---

# Command palette

`CommandPalette` (module `pushrod_extra_widgets::command_palette`, registered as `extra.command_palette`) is a pop-up search box listing every command your application offers. Press **Ctrl+Shift+P**, type a few letters, and press **Return**: the command runs. Each row shows the command's category, its name, and its shortcut, so users learn the shortcut as they go. It reads the commands from your [actions](../events/actions-and-keyboard-shortcuts.md), which already know each command's label, shortcut, and enabled state.

The palette is a [composite widget](../guides/composite-widgets.md) drawn in the window's overlay layer at the top center of the window: a white panel with a two-pixel black border, a [text field](../widgets/text-field.md), and the rows. The selected row is inverted; disabled commands are gray. No bevels or shadows.

![Three steps: the palette open under a menu bar with an empty field, listing Save All (selected, Ctrl+Shift+S), Build and Run (F5), Toggle Inspector (F4), and Bring to Front dimmed; after typing "sa", Save All, Save As…, and Select All remain with the matched letters bold and underlined; after Down, Save As… is selected and Return runs it (CommandRun)](/img/screenshots/command-palette.png)

```text
  CommandPalette (composite, overlay)
   ├── "field"   TextField   what the user types
   └── rows      drawn by the palette: category · name · shortcut
```

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Open: Ctrl+Shift+P
    Open --> Open: typing filters, Up / Down move
    Open --> Closed: Return on an enabled entry (CommandRun)
    Open --> Closed: Escape or a click outside (PaletteClosed)
```

## Creating it

```rust checked title="src/palette.rs"
use pushrod::action::{Action, Shortcut};
use pushrod::engine::Engine;
use pushrod::input::{Key, Modifiers};
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::command_palette::{
    CommandPalette, CommandPaletteCallbacks, PaletteCommand, SourceItem,
};

/// Adds a Save All command and a command palette listing it, with the open forms behind `@`.
///
/// # Arguments
///
/// * `engine` - The engine to add them to.
///
/// # Returns
///
/// The palette's ID.
pub fn build(engine: &mut Engine<Vec<String>>) -> WidgetId {
    let save_all = engine.add_action(
        Action::new("Save All")
            .shortcut(Shortcut::new(Key::Char('s'), Modifiers::CTRL | Modifiers::SHIFT)),
    );
    let mut palette = CommandPalette::new(engine.actions()).category(save_all, "File");

    palette.add_source(
        '@',
        "Form",
        vec![
            SourceItem::new("contacts.prsc", "~/forms"),
            SourceItem::new("settings.prsc", "~/forms"),
        ],
    );

    let palette = engine.add_widget(palette);

    // Ctrl+Shift+P opens it; choosing an action runs the action's own callback.
    engine.install_command_palette(palette);
    engine.on_action(save_all, |log, _ui| log.push("saved".into()));
    engine.on_command_run(palette, |log, _ui, _id, command| {
        if let PaletteCommand::Item { index, .. } = command {
            log.push(format!("open form {index}"));
        }
    });

    palette
}
```

| Builder | What it sets | Default |
|---|---|---|
| `CommandPalette::new(&actions)` | The actions to list: `engine.actions()`. The palette reads them again each time it opens, so labels and enabled states are always current. Mnemonic underscores (`_Save`) are removed. | (required) |
| `.category(action, name)` | The category shown before an action's name, such as `File` or `Edit`. Actions without one show none. | none |
| `.shortcut(shortcut)` | The shortcut that opens the palette. | Ctrl+Shift+P |
| `.top(pixels)` | How far below the window's top it opens, for example to clear a menu bar. | 0 |

In a form file, `extra.command_palette` takes the common properties and `top` (int). It starts with no actions and reads the application's actions when it opens.

## Using it

- **Open:** the shortcut (Ctrl+Shift+P), installed by `install_command_palette`. The field gets the focus; pressing the shortcut again while it is open does nothing.
- **Type:** the list keeps the commands whose name contains the letters typed, **in order** (ignoring case and spaces): `sa` matches **S**ave **A**ll and **S**elect **A**ll. The best match comes first: letters that follow each other, letters that start a word, and an early first letter count for more. Matched letters are drawn **bold and underlined**.
- **Empty field:** every command, the ones run most recently first (up to `MAX_RECENT`, 8), then the rest in the order they were registered.
- **Up / Down** move the selection; the list shows up to `MAX_ROWS` (10) rows and scrolls to keep the selection in view.
- **Return** runs the selected command and closes the palette. On a **disabled** command (shown gray) Return does nothing.
- **Escape**, or a click outside the palette, closes it without running anything.
- When nothing matches, one gray row says **No matching commands**.

When it closes, the focus goes back to the widget that had it before.

## Sources

`add_source(prefix, name, items)` lists other things than commands: open files, forms, settings. Typing the source's **prefix character first** lists its items, filtered by what follows, instead of the actions: with the source above, `@set` lists `settings.prsc`. Each item shows the source's name as its category and its `detail` (such as a folder) on the right. Choosing one posts `CommandRun` with `PaletteCommand::Item { prefix, index }`; your `on_command_run` callback opens it.

| Method | What it does |
|---|---|
| `add_source(prefix, name, items)` | Adds a source, or replaces the one with the same prefix. Letters, digits, and spaces are refused (it returns `false`), because commands are searched by them. |
| `set_source_items(prefix, items)` | Replaces a source's items, for example when a file is opened or closed. |
| `source_items(prefix)` | The items of a source. |

## Methods

| Method | What it does |
|---|---|
| `engine.install_command_palette(id)` | Registers the palette's shortcut as an action that opens it, and makes choosing an action trigger it, so the action's own `on_action` callbacks run. Returns the opening action's ID; the palette does not list it. Call it once. |
| `CommandPalette::open(cache, id, &actions)` / `CommandPalette::open_from(ui, id)` | Opens it from code: from the `Engine` (`engine.widgets()`; pass the actions as a slice, or `&[]` to keep those read before) or from a callback. |
| `CommandPalette::close(cache, id)` | Closes it without running anything, as Escape does. |
| `set_category(action, name)` | Sets an action's category after the palette is added. |
| `is_open()` | Whether it is open. |
| `recent()` | The recently run actions, most recent first. |
| `rows()` / `entries()` / `selected()` / `selected_entry()` | What it shows: the rows (best first), the entries they point to, and the selection. |
| `field()` | The text field part. |
| `fuzzy_match(query, label)` / `rank(entries, query, recent)` | The matching and ordering the palette uses, for widgets that build on it. |

Every [common widget method](../widgets) works too.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `CommandRun { id, action }` | An entry was chosen with Return | the action's own `on_action` callback (through `install_command_palette`), and `on_command_run(id, \|state, ui, id, command\| ..)` |
| `PaletteClosed { id }` | Closed without choosing: Escape, a click outside, or `close` | `on_close(id, \|state, ui, id\| ..)` |

`CommandRun` and `PaletteClosed` are [custom events](../events/custom-events.md) whose payloads are the structs of the same names; `action` is a `PaletteCommand`: `Action(ActionId)` for a command, `Item { prefix, index }` for a source item. `install_command_palette`, `on_command_run`, and `on_close` come from the `CommandPaletteCallbacks` trait, implemented for `Engine`. If you also use the [popover](popover.md)'s `PopoverCallbacks`, call `CommandPaletteCallbacks::on_close(&mut engine, ..)` to say which `on_close` you mean.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own, and every internal action emits an engine event (the field's `TextChanged`, `MenuOpened` and `MenuClosed` as it opens and closes).

## Notes

- **Shortcuts while it is open:** the palette is not modal, so other actions' shortcuts still work while it is open.
- **Categories** belong to the palette, not to the action: set them with `.category` or `set_category`.

## Try it

Run `cargo run -p pushrod-extra-showcase`, pick **Command Palette**, and press **Ctrl+Shift+P**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: The command palettes of VS Code and Sublime Text, Search Everywhere in JetBrains tools, Blender's operator search, the locator in Qt Creator. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
- Chassis's commands, menus, and shortcuts use it: see the [extra widgets roadmap](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/ROADMAP_EXTRA_WIDGETS.md).
