---
sidebar_position: 9.9755
title: Find Bar
description: "A find and replace bar under a text area: match count, next and previous, match case, whole word, regular expressions, Replace and Replace All."
---

# Find Bar

`FindBar` (module `pushrod_extra_widgets::find_bar`, registered as `extra.find_bar`) is a **find and replace bar** that sits under a text area, a table, or a document instead of a dialog covering it. It has a find field, **▲** and **▼** buttons, a match count (`2 of 3`), and three options: **Aa** (match case), **Word** (whole word), and **.\*** (regular expression). An optional second row holds a replacement field and **Replace** and **Replace All**.

![A text area of code with a find bar under it: "item" typed in the Find field, the second match selected, "2 of 3", and the Aa, Word, and .* options; next to it the same bar with its Replace row](/img/screenshots/find-bar.png)

```mermaid
flowchart LR
  K[Ctrl+F / Ctrl+H] --> B[FindBar]
  T[typing, options] --> B
  B -- SearchQuery --> S["Searchable (TextArea)"]
  B -- select / replace --> S
  B -- SearchChanged / Replaced --> A[your callbacks]
```

## Adding one

Bind the bar to a `TextArea` with `FindBar::attach`, and call `install_find_bars` once so **Ctrl+F** and **Ctrl+H** open it:

```rust checked title="src/editor.rs"
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::widget::Widget;
use pushrod_extra_widgets::find_bar::{FindBar, FindBarCallbacks};
use pushrod_widgets::text_area::TextArea;

/// What the application keeps about its searches.
#[derive(Debug, Default)]
pub struct App {
    /// How many matches the last search found.
    pub matches: usize,
    /// How many matches have been replaced.
    pub replaced: usize,
}

/// Builds a window with a text area and a find bar under it.
///
/// # Returns
///
/// The engine.
pub fn editor() -> Engine<App> {
    let mut engine: Engine<App> = Engine::new(size(560, 200), 30);
    let area = engine.add_widget(
        TextArea::new()
            .with_text("let total = items.len();\nfor item in items {\n    total += item.price;\n}")
            .at(10, 10)
            .size(540, 140),
    );
    let mut bar = FindBar::attach(area).at(10, 156).width(540);

    // Closed until Ctrl+F or Ctrl+H opens it.
    bar.set_hidden(true);

    let bar = engine.add_widget(bar);

    engine.install_find_bars();
    engine.on_search_change(bar, |app, _ui, changed| app.matches = changed.matches);
    engine.on_replace(bar, |app, _ui, replaced| app.replaced += replaced.count);
    engine
}
```

| Method | What it does |
|---|---|
| `FindBar::attach(area)` | A bar that searches a `TextArea`. |
| `FindBar::attach_to::<T>(id)` | A bar that searches a widget of type `T` that implements `Searchable` (see below). |
| `FindBar::new()` | A bar bound to nothing; `set_target(area)` binds it later. |
| `at(x, y)` | The upper left-hand corner. |
| `width(w)` | The width; 540 pixels by default. The height follows the rows: 38 pixels, or 70 with the replace row. |
| `with_replace(true)` | Shows the replace row from the start. `set_replace_shown` and `is_replace_shown` change and read it later. |
| `FindBar::open(cache, bar, replace)` | Shows the bar, with or without the replace row, puts the focus in the find field, and selects its text. What Ctrl+F and Ctrl+H do. |
| `FindBar::close(cache, bar)` | Hides the bar and gives the focus back to the text area. What Escape and × do. |

## Using it

| Input | What happens |
|---|---|
| Type in the find field, or click an option | The matches are counted again, and the first one at or after the current match is selected in the text area. |
| **Return**, or **▼** | The next match, going round to the first. |
| **Shift+Return**, or **▲** | The previous match, going round to the last. |
| **Replace** | Replaces the selected match and selects the next one. |
| **Replace All** | Replaces every match; in a `TextArea` it is one undo step. |
| **Escape**, or **×** | Hides the bar; the focus goes back to the text area. |
| **Ctrl+F** (Cmd+F on macOS) | Opens the bar without its replace row. |
| **Ctrl+H** (Cmd+Option+F on macOS) | Opens the bar with its replace row. |

Ctrl+F and Ctrl+H open the bar bound to the widget that has the focus (or one of its parents), or the bar that holds the focus; when neither has it, the first bar in the window.

The count reads `2 of 3`, `No matches`, or `Invalid pattern` for a regular expression that does not compile; it is empty while the find field is. It is worked out again before each step and replacement, so edits made in the text area are taken into account.

### The options

| Option | Off | On |
|---|---|---|
| **Aa** (Match case) | `item` also finds `Item` and `ITEM` | only `item` |
| **Word** (Whole word) | `item` also finds the start of `items` | only matches with no letter, digit, or `_` just before or after them |
| **.\*** (Regular expression) | the text is found as typed | the text is a pattern in [`regex`](https://docs.rs/regex) syntax, such as `tot[a-z]+` |

The replacement is inserted as typed, also with **.\*** on. Empty matches (a pattern such as `a*`) are skipped.

## Searching your own widget

The bar talks to the widget it searches through the `Searchable` trait: find every match, select one, and replace. `TextArea` implements it; implement it for a widget of your own and bind the bar with `FindBar::attach_to::<YourWidget>(id)`. Matches are byte ranges into the text `search_text` returns. Only three methods are needed: `find_all` searches that text with `SearchQuery::find_in`, and `replace_all` replaces the matches one at a time from the last.

```rust checked title="src/names.rs"
use std::ops::Range;

use pushrod::event::EventCtx;
use pushrod_extra_widgets::find_bar::{SearchQuery, Searchable};

/// A list of names, one per line, that a find bar can search.
#[derive(Debug, Default)]
pub struct Names {
    /// The names.
    pub names: Vec<String>,
    /// The match shown selected.
    pub selected: Option<Range<usize>>,
}

impl Searchable for Names {
    /// Returns the names, one per line.
    fn search_text(&self) -> String {
        self.names.join("\n")
    }

    /// Remembers the match to show selected.
    fn select_match(&mut self, range: Range<usize>) {
        self.selected = Some(range);
    }

    /// Replaces a match in the names.
    fn replace_match(&mut self, range: Range<usize>, with: &str, _ctx: &mut EventCtx) -> bool {
        let mut text = self.search_text();

        text.replace_range(range, with);
        self.names = text.split('\n').map(str::to_string).collect();
        true
    }
}

/// Counts the names holding "an", ignoring case.
pub fn count(names: &Names) -> usize {
    names.find_all(&SearchQuery::new("an")).len()
}
```

`SearchQuery` holds the text and the three options (`match_case`, `whole_word`, `regex`); `SearchQuery::new(text)` makes one with every option off, and `is_valid` tells whether a regular expression compiles.

The parts are ordinary widgets named `find_label`, `find`, `previous`, `next`, `count`, `match_case`, `whole_word`, `regex`, `close`, and, in the replace row, `replace_label`, `replacement`, `replace`, and `replace_all`; get one with `ui.widgets().part(bar, "count")`.

## In a form file

`extra.find_bar` takes `target` (the widget ID of a `TextArea`; negative for none, the default) and `replace` (bool, shows the replace row; default `false`).

## Events and callbacks

| Event | When | Callback |
|---|---|---|
| `SearchChanged { id, matches }` | The text to find or an option changed | `on_search_change(id, ..)` |
| `Replaced { id, count }` | Replace or Replace All replaced at least one match | `on_replace(id, ..)` |

Changes made from code emit nothing. The text area emits `TextChanged` for each replacement, and the parts emit their own events (`TextChanged`, `Toggled`, `Clicked`).

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Find Bar**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: KDE's search bars in Kate and Okular, GTK GtkSearchBar, macOS NSTextFinder's find bar, browser find bars. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
