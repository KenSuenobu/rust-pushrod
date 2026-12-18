---
sidebar_position: 0.7
title: "The sample project: the Chassis Showcase"
description: The Pushrod Showcase rebuilt as a Chassis project in examples/chassis-showcase — how to open, build, and run it, how its main window and its 46 pages are forms with handler files, where code stands in for what a form file cannot hold yet, and how CI keeps it identical to the hand-written Showcase.
---

# The sample project: the Chassis Showcase

`examples/chassis-showcase/` is the [Pushrod Showcase](../guides/showcase.md) rebuilt as a Chassis project. It is the largest project made with Chassis: one resource file with 48 forms, one handler file per form, and the code Chassis generates from them. Use it to see how a real application is put together, and as a source of examples to copy.

It shows the same 46 pages as the hand-written Showcase in `pushrod-showcase/`, which stays in the repository. A test compares every page of the two, pixel by pixel.

## Open, build, and run it

**In Chassis:**

1. **Choose File ▸ Open** and pick the folder `examples/chassis-showcase`.
2. **Press F5.** Chassis saves, builds the project, and launches it (see [Build and run](./getting-started.md#build-and-run)).

**In a terminal**, from the repository's root:

```sh
cargo run -p chassis-showcase
```

The window opens at 1180 × 640 and can be resized. It works as the hand-written Showcase does:

- **Click a page** in the list on the left, or **type in Search** to filter the list by name and description.
- **Click a widget on the page** to see its properties on the right, and edit them.
- **Watch the event log** below the page. **Kind** filters it, **Pause** stops it, and **Clear** empties it.
- **Click Source** to read the page's handler file, and **Copy** to copy it.
- **Click Reset** to put the page's widgets back as the form has them.

The window's size, the last page, and the position of each divider are remembered between runs.

## What is in the project

| Path | What it holds | Who writes it |
|---|---|---|
| `Cargo.toml` | The crate, and `[package.metadata.chassis] resources = "showcase.prsc"` | You |
| `showcase.prsc` | The forms `MainWindow`, one `<Name>Page` per page, and `ContactForm`; three strings; the images | Chassis |
| `src/forms/<form>.rs` | One handler file per form | You; Chassis adds handler stubs |
| `src/generated/` | `ids.rs` (an ID for every form, named widget, string, and image) and one `<form>_wiring.rs` per form | Chassis (`chassis generate`) |
| `src/main.rs`, `src/app.rs` | Opens the window, loads the forms, and switches pages | You |
| `src/pages.rs` | The list of pages: name, group, description, form, and hooks | You |
| `src/property_panel.rs`, `src/event_log.rs` | The property panel and the event log, with the logic of the hand-written Showcase | You |
| `src/custom.rs` | The three widgets the pages draw themselves | You |
| `import/` | The tool that made the first version of the resource file | You |

```mermaid
flowchart LR
    P["showcase.prsc<br/>48 forms, strings, images"] --> G["chassis generate"]
    H["src/forms/*.rs<br/>handlers"] --> G
    G --> I["src/generated/ids.rs"]
    G --> W["src/generated/*_wiring.rs"]
    P --> A["src/app.rs<br/>loads every form at startup"]
    W --> A
    L["src/pages.rs<br/>the page list"] --> A
    A --> R["The running window"]
```

## The main window

`MainWindow` is one form: a row of three columns.

| Column | Holds | How it resizes |
|---|---|---|
| Left | **Search** and the page list | Fixed width, full height |
| Middle | The title row, the description, the page area, and the event log | Takes the extra width; the page area takes the extra height |
| Right | **Properties**, the property panel, the status line, and **Reset** | Fixed width, full height |

Every container in the form has a Row or Column layout, so nothing overlaps or is cut off from the window's minimum size up to full screen. A page larger than the page area scrolls inside it.

The handlers of the form's own widgets are in `src/forms/main_window.rs`, wired by Chassis:

```rust
pub fn on_search_text_changed(state: &mut AppState, ui: &mut Ui<AppState>) {
    app::apply_filter(state, ui);
}

pub fn on_reset_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    app::reset_page(state, ui);
}
```

## A page

A page is a form and a handler file. `src/pages.rs` lists them:

```rust
page!(
    flow_layout_page,                // src/forms/flow_layout_page.rs
    flow_layout_page_wiring,         // src/generated/flow_layout_page_wiring.rs
    FLOW_LAYOUT_PAGE,                // ids::forms::FLOW_LAYOUT_PAGE
    "Flow Layout",
    Layouts,
    [],
    "Children wrap onto new rows; drag the width slider to see them reflow.",
    setup
),
```

At startup `app::build` loads every page's form onto a hidden shelf, runs the wiring Chassis generated for it, and then runs the page's `setup` function if it has one. Showing a page moves its form from the shelf into the page area; nothing is loaded or built while the window runs.

```mermaid
sequenceDiagram
    participant B as app::build
    participant E as Engine
    participant W as generated wiring
    participant S as page setup
    B->>E: load_resource_form(FLOW_LAYOUT_PAGE)
    E-->>B: FormHandle
    B->>W: wire(engine, form)
    W->>E: on_value_change(WIDTH, on_width_value_changed)
    B->>S: setup(engine, state, form)
    S->>E: set the panels' flow layout
    Note over B,E: Later, a click in the page list moves the form into the page area
```

### Handlers

A function named `on_<widget>_<event>` in the form's handler file handles that event of that widget (see [Events and code](./events-and-code.md)). The Flow Layout page has one, for its slider `Width`:

```rust
pub fn on_width_value_changed(state: &mut AppState, ui: &mut Ui<AppState>) {
    let Some(width) = state
        .widget(w::WIDTH)
        .and_then(|id| ui.get::<Slider>(id))
        .map(Slider::get_value)
    else {
        return;
    };

    if let Some(panel) = state.widget(w::WIDE).and_then(|id| ui.get_mut::<Panel>(id)) {
        let height = panel.get_size().h;

        panel.set_size(size(width as u32, height));
    }
}
```

`w` is the page's module of generated IDs, `generated::ids::flow_layout_page`, and `state.widget` turns an ID into the widget it became.

### Hooks

A page that needs more than handlers defines any of four functions in its handler file, and names them at the end of its `page!` entry:

| Hook | Runs | Use it to |
|---|---|---|
| `setup(engine, state, form)` | Once, after the form is loaded and wired | Set what a form file cannot hold, and add widgets it cannot hold |
| `event(state, ui, event)` | For every event while the page shows | Handle engine events, and the events of widgets `setup` added |
| `enter(state, ui)` | When the page is shown | Start what runs only while the page shows |
| `leave(state, ui)` | Just before another page is shown | Give back what the page changed for the whole window, such as the layout direction |

### Host panels

A form file holds the widget types registered with the engine. For a widget it cannot hold yet (a table view, a split view, a menu bar, a widget the page draws itself), the form has an empty panel where the widget goes, named `..._HOST`. The page's `setup` puts the widget in its place:

```rust
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();

    put(
        cache,
        form,
        w::SAVED_HOST,
        StatusBar::new()
            .message("Saved report.txt")
            .field("Ln 12, Col 4", 110),
    );
}
```

`app::put` gives the widget the panel's position, size, layout parameters, and place among its siblings, then removes the panel. The form decides where the widget is; the code decides only what it is.

`app::rebuild` is for a widget the form does hold, when a setting has only a builder method. It applies the builder to the widget in place, so the widget keeps its ID and its handlers:

```rust
rebuild(cache, id, TextField::new(), |field| field.with_label("Name"));
```

## What the forms hold, and what code adds

| In the form | Added by `setup` |
|---|---|
| Every label, button, check box, radio button, slider, progress bar, separator, frame, group box, panel, image, icon, text field, scroll bar | |
| Position and size, Row, Column, and Form layouts, layout parameters | Flow layouts, and margins that differ per side |
| Text, colors, checked, value, minimum, maximum, step | Fonts; a text's justification, truncation, and wrapping |
| A list's rows (`items`) and selection mode | Which rows start selected |
| A tab view's tabs (`pages`) | What is on each tab's page |
| A text field's text | Its label, placeholder, mask, length limit, and password mode |
| An image button's picture and label | Where the picture sits, toggle mode, the pressed picture |
| Pictures, as image resources | |
| | Table view, split view, expander, menu bar, toolbar, status bar, choice button, text area, and custom-drawn widgets, each in a host panel |
| | Widget names, which the engine remembers state under |

ISSUES_SECTION

## How the forms were made

Chassis cannot yet be driven without a person at the mouse, so the first version of `showcase.prsc` was written by a small tool, `examples/chassis-showcase/import`. It builds each page of the hand-written Showcase without a window and saves the widget tree as a form with Pushrod's form writer, with a host panel for each widget a form cannot hold.

```sh
cargo run -p chassis-showcase-import -- --report   # print what would be written
cargo run -p chassis-showcase-import               # write the resource file
cargo run -p chassis -- generate examples/chassis-showcase
```

:::caution
Running the import tool again rewrites `showcase.prsc`, so changes made in Chassis since are lost. It never changes a handler file that exists. From here on, edit the forms in Chassis.
:::

## Checks

| Check | Command | What it proves |
|---|---|---|
| Generated code is current | `cargo run -p chassis -- check examples/chassis-showcase` | Every handler is wired, and `src/generated/` matches the resource file |
| Pages match the hand-written Showcase | `PUSHROD_GOLDEN=1 cargo test -p chassis-showcase --test tour` | Every page, left to right and right to left, matches `pushrod-showcase/tests/golden` |
| Behavior | `cargo test -p chassis-showcase` | Page selection, search, reset, resizing, and the pages' handlers |

CI runs all three. It also runs `chassis generate` and fails if the result differs from what is checked in.

The tour needs no golden images of its own: the two applications share the hand-written Showcase's. A page that drifts from its twin fails, and the differences are written to `target/golden-diff` as `chassis-<page>.actual.png`, `.expected.png`, and `.diff.png`.

To write one picture per page:

```sh
cargo run -p chassis-showcase -- --screenshots target/chassis-showcase-shots
```

## Add a page

For a worked example in Chassis, see [Build a page of the sample project](./getting-started.md#build-a-page-of-the-sample-project). In short:

1. **Add a form** named `<Name>Page` to the resource file in Chassis, and draw the page.
2. **Name the widgets** your code needs in the inspector.
3. **Add handlers** from the Events tab or by double-clicking a widget. **Save.**
4. **Add a `page!` entry** to `src/pages.rs`, in the place the page list should show it.
5. **Press F5.**
