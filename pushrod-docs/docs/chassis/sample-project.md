---
sidebar_position: 0.7
title: "The sample project: the Chassis Showcase"
description: The Pushrod Showcase rebuilt as a Chassis project in examples/chassis-showcase — how to open, build, and run it, how its main window and its 63 pages are forms with handler files, where code stands in for what a form file cannot hold yet, and how CI keeps it identical to the hand-written Showcase.
---

# The sample project: the Chassis Showcase

`examples/chassis-showcase/` is the [Pushrod Showcase](../guides/showcase.md) rebuilt as a Chassis project. It is the largest project made with Chassis: one resource file with 65 forms, one handler file per form, and the code Chassis generates from them. Use it to see how a real application is put together, and as a source of examples to copy.

It shows the same 63 pages as the hand-written Showcase in `pushrod-showcase/`, which stays in the repository. A test compares every page of the two, pixel by pixel.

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
| `src/custom.rs` | The five widgets the pages draw themselves | You |
| `import/` | The tool that made the first version of the resource file | You |

```mermaid
flowchart LR
    P["showcase.prsc<br/>65 forms, strings, images"] --> G["chassis generate"]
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

Every container in the form has a Row or Column layout, so nothing overlaps or is cut off from the window's minimum size (991 × 308, which the layouts work out themselves) up to full screen. A page larger than the page area scrolls inside it.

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

At startup `app::build` loads every page's form onto a hidden shelf, runs the wiring Chassis generated for it, and then runs the page's `setup` function if it has one. Showing a page moves its form from the shelf into the page area; nothing is loaded or built while the window runs. A page therefore keeps what you did on it (typed text, a dragged divider) when you come back to it, until you click **Reset**.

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
| | Table view, split view, expander, menu bar, toolbar, status bar, choice button, combo box, text area, and custom-drawn widgets, each in a host panel |
| | Widget names, which the engine remembers state under |

## Where code stands in for Chassis

Each row is something Chassis or the form format could not do while this project was built. Each is filed as an issue; when one is fixed, the code named here can move into the form.

| What the project does in code | Issue |
|---|---|
| Builds table views, split views, expanders, message bars, canvases, menus, toolbars, status bars, choice buttons, combo boxes, and text areas in host panels | [#590](https://github.com/KenSuenobu/rust-pushrod/issues/590) |
| Builds its own widgets (`src/custom.rs`) in host panels | [#591](https://github.com/KenSuenobu/rust-pushrod/issues/591) |
| Sets text field labels, placeholders, masks, and password mode with `app::rebuild` | [#592](https://github.com/KenSuenobu/rust-pushrod/issues/592) |
| Sets fonts, and a text's justification, truncation, and wrapping | [#593](https://github.com/KenSuenobu/rust-pushrod/issues/593) |
| Sets an image button's picture position, an image's fit, a slider's ticks | [#594](https://github.com/KenSuenobu/rust-pushrod/issues/594) |
| Selects list rows and fills tab pages; the import tool adds `items` and `pages` to the form file | [#595](https://github.com/KenSuenobu/rust-pushrod/issues/595) |
| Sets Flow layouts | [#596](https://github.com/KenSuenobu/rust-pushrod/issues/596) |
| Names widgets so their state is remembered; sets direction, cursors, and drag and drop | [#597](https://github.com/KenSuenobu/rust-pushrod/issues/597) |
| Loads all 63 pages at startup, because a handler cannot load a form | [#598](https://github.com/KenSuenobu/rust-pushrod/issues/598) |
| Keeps a map from form object to widget (`AppState::widget`), and one handler per widget for shared actions | [#599](https://github.com/KenSuenobu/rust-pushrod/issues/599) |
| Has an `event` hook per page for engine events and menu items | [#600](https://github.com/KenSuenobu/rust-pushrod/issues/600) |
| Loads `ContactForm` into a host panel; sets validation on panels inside a form | [#601](https://github.com/KenSuenobu/rust-pushrod/issues/601) |
| Made its first forms with the import tool | [#602](https://github.com/KenSuenobu/rust-pushrod/issues/602) |
| Sorts `src/forms/mod.rs` so `cargo fmt --check` passes | [#603](https://github.com/KenSuenobu/rust-pushrod/issues/603) |
| Loads spare resource sets in the tour, so an image key matches the golden | [#604](https://github.com/KenSuenobu/rust-pushrod/issues/604) |

## How the forms were made

Chassis cannot yet be driven without a person at the mouse, so the first version of `showcase.prsc` was written by a small tool, `examples/chassis-showcase/import`. It builds each page of the hand-written Showcase without a window and saves the widget tree as a form with Pushrod's form writer, with a host panel for each widget a form cannot hold.

```sh
cargo run -p chassis-showcase-import -- --report   # print what would be written
cargo run -p chassis-showcase-import               # write the resource file
cargo run -p pushrod-chassis -- generate examples/chassis-showcase
```

:::caution
Running the import tool again rewrites `showcase.prsc`, so changes made in Chassis since are lost. It never changes a handler file that exists. From here on, edit the forms in Chassis.
:::

## Checks

| Check | Command | What it proves |
|---|---|---|
| Generated code is current | `cargo run -p pushrod-chassis -- check examples/chassis-showcase` | Every handler is wired, and `src/generated/` matches the resource file |
| Pages match the hand-written Showcase | `PUSHROD_GOLDEN=1 cargo test -p chassis-showcase --test tour` | Every page, left to right and right to left, matches `pushrod-showcase/tests/golden` |
| Behavior | `cargo test -p chassis-showcase` | Page selection, search, Source, Reset, resizing from the minimum size to 3840 × 2160, and the pages' handlers |

CI runs all three. It also runs `chassis generate` and fails if the result differs from what is checked in.

The tour needs no golden images of its own: the two applications share the hand-written Showcase's. A page that drifts from its twin fails, and the differences are written to `target/golden-diff` as `chassis-<page>.actual.png`, `.expected.png`, and `.diff.png`.

To write one picture per page:

```sh
cargo run -p chassis-showcase -- --screenshots target/chassis-showcase-shots
```

## Add a page: a worked example

The [getting-started tutorial](./getting-started.md#tutorial-build-a-page-of-the-showcase) builds the Showcase's **Button** page as a project of its own. This example goes one step further and builds the **Flow Layout** page inside this project, from an empty form to a running page. It uses every part of the project once: a form, named widgets, a handler Chassis wires for you, a `setup` hook, and an entry in the page list.

The page shows two gray panels of tags. A slider under them changes the first panel's width, and the tags wrap onto new rows.

```mermaid
flowchart LR
    A["1. Add the form"] --> B["2. Draw the page"]
    B --> C["3. Name the widgets"]
    C --> D["4. Add the handler"]
    D --> E["5. Add the layout in setup"]
    E --> F["6. List the page"]
    F --> G["7. Press F5"]
```

The sample project already has this page. To follow along, give yours another name, such as `TagsPage`, wherever the steps say `FlowLayoutPage`.

### 1. Add the form

1. **Choose File ▸ Open** and pick the folder `examples/chassis-showcase`.
2. **Choose Project ▸ Add Form…**, type `FlowLayoutPage`, and click **OK**. The empty form opens in the Designer.
3. With nothing selected, the inspector shows the form. **Set `width` to `520` and `height` to `390`.**

### 2. Draw the page

Drag each widget from the palette onto the form (see [Placing widgets](./designing-forms.md#placing-widgets)), then set its values in the inspector.

| Widget (palette section) | `x`, `y` | `width`, `height` | Other values |
|---|---|---|---|
| Label (Basic) | 10, 10 | 200, 18 | `text`: `Wide` |
| Panel (Containers) | 10, 34 | 420, 120 | `color`: 236, 236, 236 |
| Label (Basic) | 10, 170 | 200, 18 | `text`: `Narrow (wraps)` |
| Panel (Containers) | 10, 194 | 220, 120 | `color`: 236, 236, 236 |
| Label (Basic) | 10, 330 | 420, 18 | `text`: `Wide panel width (drag the slider)` |
| Slider (Values) | 10, 354 | 300, 24 | `min`: 220, `max`: 420, `step`: 10, `value`: 420 |

Then **drag eight Boxed Labels** (Basic) into each panel. Give each a `height` of `24`, and these texts and widths:

| `text` | `rust` | `gui` | `sdl2` | `atari` | `retro` | `widgets` | `layout` | `gpu` |
|---|---|---|---|---|---|---|---|---|
| `width` | 45 | 39 | 46 | 49 | 52 | 70 | 60 | 44 |

Where you drop them in the panel does not matter: the layout of step 5 places them. To fill the second panel quickly, select the eight labels of the first, **copy**, select the second panel, and **paste**.

### 3. Name the widgets

Your code refers to a widget by its name. **Select each widget, click its `name` in the inspector, type the new name, and press Return** (see [Names and IDs](./inspector.md#names-and-ids)):

| Widget | Name | Constant in `generated::ids::flow_layout_page` |
|---|---|---|
| The first panel | `Wide` | `WIDE` |
| The second panel | `Narrow` | `NARROW` |
| The slider | `Width` | `WIDTH` |

### 4. Add the handler

1. **Double-click the slider.** Chassis switches to the Code tab and adds the handler of the slider's default event, `ValueChanged` (see [Events and code](./events-and-code.md)):

   ```rust
   pub fn on_width_value_changed(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
       // write your code here
   }
   ```

2. **Type its body.** It reads the slider's value and makes the first panel that wide:

   ```rust
   pub fn on_width_value_changed(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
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

3. **Add the `use` lines** at the top of the file:

   ```rust
   use crate::generated::ids::flow_layout_page as w;
   use pushrod::geometry::size;
   use pushrod::widget::Widget;
   use pushrod_widgets::panel::Panel;
   use pushrod_widgets::slider::Slider;
   ```

4. **Press Ctrl+S.** Save writes `src/forms/flow_layout_page.rs` and regenerates `src/generated/`: `ids.rs` gains the three constants, and `flow_layout_page_wiring.rs` connects the slider to your handler.

### 5. Add the layout in setup

Chassis has Row, Column, and Form layouts; the Flow layout is planned. Until then the page sets it in code. In the same file, add a `setup` function, which the sample project runs once after it loads the form:

```rust
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod::layout::{Flow, Margin};

pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();

    for index in [w::WIDE, w::NARROW] {
        if let Some(panel) = form.widget(index).and_then(|id| cache.get_mut(id)) {
            panel.set_layout(Box::new(Flow::new().spacing(8).margins(Margin {
                left: 12,
                top: 14,
                right: 12,
                bottom: 14,
            })));
        }
    }
}
```

`setup` is not a handler, so Chassis leaves it alone: only functions named `on_...` belong to a widget's event.

### 6. List the page

The sample project shows the pages listed in `src/pages.rs`. **Add an entry** where the page list should show the page:

```rust
page!(
    flow_layout_page,
    flow_layout_page_wiring,
    FLOW_LAYOUT_PAGE,
    "Flow Layout",
    Layouts,
    [],
    "Children wrap onto new rows; drag the width slider to see them reflow.",
    setup
),
```

The arguments are the handler module, its generated wiring module, the form's ID constant, the page's name, its group, the widget types it demonstrates, its description, and then the hooks the module defines (here `setup`).

### 7. Run it

**Press F5.** In the running window, **click Flow Layout** in the page list, then **drag the slider**: the first panel narrows and its tags wrap.

| If | Then |
|---|---|
| The build fails with `cannot find value WIDTH` | A widget is not named as in step 3. Name it and save. |
| The slider moves but nothing happens | The handler is not wired. Its name must be `on_width_value_changed`; `cargo run -p pushrod-chassis -- check examples/chassis-showcase` lists handlers that match no widget. |
| The tags overlap in a corner | `setup` is missing from the `page!` entry. |
