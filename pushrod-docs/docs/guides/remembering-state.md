---
sidebar_position: 10
title: Remembering window and layout state
description: Reopen an application the way the user left it - window size and position, split positions, column widths, the selected tab, and expanded sections.
---

# Remembering window and layout state

Users expect an application to reopen the way they left it. Pushrod remembers it for you: the window's size, position, maximized state and display, and the layout state users change in widgets. Name the application once and it works.

```rust
engine.set_application_name("Mail Example");
```

The state is saved when the window closes and restored when the run loop starts and after each form loads. Nothing is drawn differently: it is an API other features use.

## What is remembered

| Widget | Remembered | Restored when |
|---|---|---|
| Window | Size, position, maximized, display | Always (moved onto a display if needed, see below) |
| [Split View](../widgets/split-view.md) | Each pane's size, and which panes are collapsed | The split view still has the same number of panes |
| [Table View](../widgets/table-view.md) | Column widths, and the sort column and direction | Widths: the same number of columns (each kept at or above its minimum width). Sort: the column still exists and is sortable |
| [Tab View](../widgets/tab-view.md) | The selected tab | The page still exists |
| [Expander](../widgets/expander.md) | Whether it is expanded | Always |

A widget's state is **keyed by its name**, so it survives form edits that keep the names. A form names each widget that has an ID symbol after the symbol (`SETTINGS_TABS`). Name a widget built in code with `set_name`:

```rust checked title="src/main.rs"
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::widget::Widget;
use pushrod_widgets::split_view::sizing::Pane;
use pushrod_widgets::split_view::{SplitDirection, SplitView};
use pushrod_widgets::tab_view::TabView;

fn build() -> Engine {
    let mut engine: Engine = Engine::new(size(640, 480), 60);

    // State is kept in the platform's configuration directory, under this name.
    engine.set_application_name("Mail Example");

    let mut split = SplitView::new(SplitDirection::Horizontal)
        .size(620, 300)
        .pane(Pane::new(180).min(80).collapsible())
        .pane(Pane::new(400).min(120));

    split.set_name(Some("main_split"));
    engine.add_widget(split);

    // A named tab view that opts out: it always opens on its first tab.
    let mut tabs = TabView::new()
        .size(620, 160)
        .with_page("Inbox")
        .with_page("Sent")
        .persist(false);

    tabs.set_name(Some("folders"));
    engine.add_widget(tabs);

    engine
}
```

A widget without a name is never saved. Names should be unique in a window. Two widgets with one name (for example the same ID symbol in two forms loaded together) share one entry: when saving, the one later in the widget tree overwrites the other, and when restoring, both are given that one state. Give each widget its own name, with `set_name`, to remember them apart.

## When state is saved and restored

```mermaid
flowchart TD
    A["Engine::run starts"] --> B["on_start callbacks"]
    B --> C["Restore: window and every named widget"]
    C --> D["EngineEvent::StateRestored"]
    D --> E["First frame; the window is placed"]
    E --> F["load_form"]
    F --> G["Restore: the form's widgets"]
    G --> E
    E --> H["Window closes"]
    H --> I["Save: window and every named widget"]
    I --> J["EngineEvent::StateSaved"]
```

- **At start**, after the `on_start` callbacks, every named widget and the window are restored. The window is placed after the first frame, once its minimum size is known.
- **After a form loads**, the form's widgets are restored.
- **On close**, the window and every named widget are saved. Entries for widgets that are not in the window now (a form not loaded this time) are kept, so their state is not lost.
- **The window is restored once per run**, normally at start. Later restores give widgets their state but never move the window under the user.

`StateSaved { path, widgets }` and `StateRestored { path, widgets, window }` are [engine events](../events/engine-events.md). `StateRestored` is not sent on the first launch, when there is no file yet.

### Saving and restoring yourself

Widgets added outside a form after start (a page built on demand) are not restored on their own. Call `ui.restore_state()` after adding them, and `ui.save_state()` before removing them; the [Showcase](showcase.md) does this when it changes pages. Both run at once and return `Result<bool>`: `Ok(false)` when there is no state file.

| Call | What it does |
|---|---|
| `engine.set_application_name(name)` | Keeps state in the platform's configuration directory (below). Returns `false` if there is none. |
| `engine.set_state_file(Some(path))` | Keeps state in a file the application chooses; `None` turns remembering state off. |
| `engine.set_auto_state(false)` | Saves and restores only when asked. On by default. |
| `engine.save_state()`, `ui.save_state()` | Writes the file now and emits `StateSaved`. |
| `engine.restore_state()`, `ui.restore_state()` | Reads the file now and restores the named widgets, then emits `StateRestored`. |
| `engine.capture_state()`, `engine.apply_state(&saved)` | The same, in memory, without a file. |

## Opting out

- **One widget:** `.persist(false)` on the split view, table view, tab view and expander builders, or `widget.set_persist(false)` on any widget. It is neither saved nor restored, and its old entry is dropped at the next save.
- **Everything:** never name the application, or call `engine.set_state_file(None)`.

## Safe restore

A window is placed by `pushrod::state::fit_window` before it is shown where it was:

- Its size is raised to the window's minimum size.
- If at least 48 pixels of it, across and down, are on a display, it stays where it was saved.
- Otherwise (the display it was on has been unplugged, or it is off-screen) it moves onto the nearest display, the main display when only one is left. It is shrunk to fit that display, but not below the minimum size.

A backend that cannot tell where the window is (`Backend::window_placement` returns `None`) saves no window entry; one that cannot list displays (`Backend::displays` is empty) only resizes the window.

## Where the file is

| System | Directory |
|---|---|
| Windows | `%APPDATA%\<name>\` |
| macOS | `~/Library/Application Support/<name>/` |
| Linux and others | `$XDG_CONFIG_HOME/<name>/`, or `~/.config/<name>/` |

The file is `window-state.txt`, a short text file:

```text
pushrod-state 1

[window]
display = i 0
height = i 600
maximized = b false
width = i 800
x = i 100
y = i 80

[widget main_split]
collapsed = l -1,-1
sizes = l 180,432
```

Each value line is `key = <type> <value>`, where the type is `i` (number), `b` (flag), `s` (text) or `l` (list of numbers). A damaged line is skipped, so the rest still restores; a renamed widget keeps its defaults. Delete the file to start afresh. It is written to a temporary file first and then moved into place, and a file over 1 MiB is refused.

## Remembering a custom widget

Implement `pushrod::state::Persist`, and return `Some(self)` from `Widget::as_persist` and `Widget::as_persist_mut`:

```rust checked title="src/zoom.rs"
use pushrod::geometry::{point, size};
use pushrod::paint::Painter;
use pushrod::state::{Persist, WidgetState};
use pushrod::widget::{Widget, WidgetCore};

/// A view whose zoom level is remembered.
pub struct ZoomView {
    core: WidgetCore,
    percent: i64,
}

impl ZoomView {
    pub fn new(percent: i64) -> Self {
        Self {
            core: WidgetCore::new(point(0, 0), size(200, 100)),
            percent,
        }
    }
}

impl Widget for ZoomView {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, _p: &mut dyn Painter) {}

    fn as_persist(&self) -> Option<&dyn Persist> {
        Some(self)
    }

    fn as_persist_mut(&mut self) -> Option<&mut dyn Persist> {
        Some(self)
    }
}

impl Persist for ZoomView {
    fn save_state(&self, state: &mut WidgetState) {
        state.set_int("percent", self.percent);
    }

    // Ignore anything missing, of another type, or out of range: keep the default.
    fn restore_state(&mut self, state: &WidgetState) {
        if let Some(percent) = state.int("percent").filter(|p| (10..=800).contains(p)) {
            self.percent = percent;
        }
    }
}
```

`WidgetState` holds numbers (`set_int`), flags (`set_bool`), text (`set_text`) and lists of numbers (`set_ints`).

## See also

- [Application lifecycle](../concepts/application-lifecycle.md): start and close.
- [Engine events](../events/engine-events.md): `StateSaved` and `StateRestored`.
- API reference: `pushrod::state` (`Persist`, `WidgetState`, `SavedState`, `WindowPlacement`, `fit_window`), `Engine::save_state`, `Engine::restore_state`, `Ui::save_state`, `Ui::restore_state`.
