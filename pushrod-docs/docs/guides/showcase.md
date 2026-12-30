---
sidebar_position: 8
title: The Pushrod Showcase
description: An interactive demo of Pushrod's widgets, with a searchable page list.
---

# The Pushrod Showcase

The showcase is one window that shows what Pushrod can do. The left side has a search field and the list of pages, grouped under **Core**, **Standard widgets**, **Layouts**, **Forms and resources**, and **Extra widgets**. The right side shows the selected page, with its title and a one-line description, inside a scrolling area.

![The showcase: the page list with a search field on the left and the Button page on the right](/img/screenshots/showcase.png)

The widgets in `pushrod-extra-widgets` have a showcase of their own, built on this one's shell: see [The Extra Showcase](../extra-widgets/extra-showcase.md).

The same showcase also exists as a project made with Chassis, with every page a form in a resource file: see [The sample project: the Chassis Showcase](../chassis/sample-project.md).

Run it from the repository root:

```sh
cargo run -p pushrod-showcase
```

It also builds for the browser, as an experimental WebAssembly build: see [The Showcase in the browser](../platforms/web.md).

## Using it

- **Click a page** in the list to open it. The selected page stays pressed.
- **Type in the Search field** to filter the list. A page matches when what you typed (any case) appears in its name or its description. Groups with no match disappear; with no match at all, the list says **No pages match.**
- **Resize the window.** The list keeps its width and the page area takes the rest.
- **Close and reopen it.** The last page is remembered in `$XDG_CONFIG_HOME/pushrod-showcase/last_page` (or `~/.config/pushrod-showcase/last_page`).
- **Resize and move the window, drag a split divider, widen a table column, pick a tab, or fold the expander, then close and reopen it.** All of it comes back: the Showcase names those widgets and calls `engine.set_application_name("Pushrod Showcase")`. See [Remembering window and layout state](remembering-state.md).

## Changing a property live

On the right of the window is the **Properties** panel, a column with the heading at the top, one row per property (name on the left, editor on the right), the status line, and **Reset** at the bottom. It starts empty: *Click a widget on the page to select it.*

![The property panel: a button selected on its page, with its text and disabled flag changed (the design mockup)](/img/screenshots/showcase-property-panel.png)

- **Click any widget on the page** to select it. An outline is drawn around it and the panel lists every property the widget reports through introspection (`Widget::properties`), so it works for any registered widget with no code for that widget.
- **Edit a property.** The editor depends on the kind of value:

| Kind | Editor |
| --- | --- |
| True or false (`enabled`, `hidden`) | A check box. |
| Whole or fractional number (`x`, `width`, `value`) | A text field. The widget changes as soon as the text is a valid number; half-typed text such as `-` is ignored until it is. |
| Text (`tooltip`) | A text field. |
| Text of more than one line, or longer than 200 characters (a [text area](../widgets/text-area.md)'s `text`) | A read-only summary of its size, such as `10,000 lines` or `250 characters`. The panel does not edit it. |
| Color (`color`) | A text field holding `#rrggbb` or `#rrggbbaa`. |
| A choice (`align_horizontal`, `align_vertical`) | A button; each click shows the next of `start`, `center`, `end`, `fill`. |
| A text field's paste settings (`paste_line_breaks`, `paste_overflow`) | A button; each click shows the next of `space`, `first_line`, `remove`, or of `truncate`, `reject`. |

- The status line above **Reset** reports `Set <name>.` after an edit, or the error when the widget refuses the value (for example a width that is out of range).
- **Click Reset** to rebuild the page and clear the selection. Opening another page does the same.

Each edit goes through `Ui::set_widget_property`, so it emits a `PropertyChanged` engine event like any other property change. The panel is `pushrod-showcase/src/property_panel.rs`.

```mermaid
flowchart LR
    C[Press on a page widget] -->|capture phase| R[PageRoot posts PickRequest]
    R --> S[select_widget]
    S -->|properties| L[One editor per property]
    S --> O[Outline]
    L -->|edit| A[Ui::set_widget_property]
    A -->|PropertyChanged| E[Widget redraws]
    X[Reset] --> P[select_page rebuilds the page]
```

The page root (`PageRoot`) sees presses before the widget under the pointer, so a widget that consumes its own press, such as a slider, can still be selected.

## Watching the events

Under the page is the **Events** log. Pushrod's widgets are driven by events, and the log shows which one fires when: each widget event the page emits (`Clicked`, `Toggled`, `ValueChanged`, ...) is added at the bottom with the time, its kind, the ID of the widget, and its payload, such as `12:01:07  Toggled  widget 14  checked: true`. The log keeps the last 200 events.

![The event log under a Check Box page (the design mockup)](/img/screenshots/showcase-event-log.png)

- **Click or type on the page.** `Clicked`, `Activated`, `Toggled`, `ValueChanged`, `SelectionChanged`, `TextChanged`, `EditingFinished`, `FocusGained`, `FocusLost`, `KeyPressed`, `TextEntered`, `Triggered`, and `PropertyChanged` are recorded. Pointer movement is not, and neither are events from the showcase's own controls.
- **Tick *Engine events*** to add the engine events that follow from what you do on the page: `FocusChanged`, `PropertyChanged`, `ActionTriggered`, `MnemonicActivated`, the three `Composition...` events, `ModalOpened`, `ModalClosed`, `FileChooserOpened`, `FileChooserClosed`, the tray events (`TrayUpdated`, `TrayRemoved`, `TrayClicked`, `TrayDoubleClicked`) and `WindowVisibilityChanged`, `NotificationSent`, `NotificationActivated`, `MenuOpened`, `MenuClosed`, `TooltipShown`, `TooltipHidden`, `Error`, and `RenderReset` (a [GPU reset](../platforms/backends.md#gpu-resets), such as Win+L and unlock on Windows). They are drawn in gray. Events the log causes itself (a widget added, layout changed, idle ran) are never offered, because they would fill the log with its own lines.
- **Click *Kind*** to step through the filter: *All*, one kind of event, and *Engine*. The events are kept, so going back to *All* shows them again.
- **Tick *Pause*** to stop recording. Events that happen while paused are dropped, not saved.
- **Click *Clear*** to empty the log.
- **Click a line** to select the widget that emitted it. It is outlined on the page and its properties appear in the property panel. If the page has changed since, nothing is selected.

```mermaid
flowchart LR
    W[Widget on the page] -->|event| E[describe]
    N[Engine] -->|engine event, if switched on| D[describe_engine]
    E --> P{On the page and not paused?}
    D --> P
    P -->|yes| R[record]
    R --> K[Entry kept, last 200]
    K -->|passes the Kind filter| L[Line added to the list]
    L -->|click| S[select_widget outlines the emitter]
```

The log is `pushrod-showcase/src/event_log.rs`.

## Reading the code

Every page can show the code that builds it. **Click *Source*** (at the top right of the page, next to the title) to swap the page for its `build` function; click it again to go back to the live page. Choosing another page while *Source* is on shows that page's code.

- **Scroll** the code with the wheel or the scroll bars; it is in the same scrolling area as the page.
- **Click *Copy*** (it appears next to *Source*) to put the whole snippet on the clipboard. The label reads *Copied* until you next press it.
- **Click the code, then press Ctrl+A (Command+A on macOS)** to select it all, and **Ctrl+C (Command+C)** to copy it. Copying emits an `Activated` event like any other button.

The code is not typed into the showcase: `pushrod-showcase/build.rs` reads each file in `pushrod-showcase/src/pages/` when the showcase is compiled and keeps the text of its `build` function, so what you see is what ran and cannot go stale. The built-in font is proportional, so indentation is kept by position rather than by a monospaced face.

```mermaid
flowchart LR
    F[pages/button.rs] -->|build.rs: extract::build_fn| T[PAGE_SOURCES at compile time]
    T -->|Page::source| V[Code view]
    S[Source toggle] -->|Toggled| V
    V --> C[Copy button / Ctrl+C]
    C -->|set_clipboard_text| B[System clipboard]
```

The same snippets are the ones to quote on a widget's documentation page: copy them from the **Source** view, or from the page's file, and they compile against the current library.

## Core feature pages

Some pages show behavior rather than a widget. They have no `widget_types`, so the completeness test ignores them.

| Page (group) | What to try |
| --- | --- |
| **Text** (Core) | Justify left, center, and right; truncate at the end, start, or middle; wrap by word. |
| **Appearance** (Core) | Normal, checked, mixed, and disabled widgets side by side. **Hover, press, or Tab** to a widget to see those states. |
| **Focus and Tab** (Core) | **Click a field, then press Tab or Shift-Tab** to move. **Space** or **Return** presses the focused button (Bold toggles); with no button focused, **Return** presses OK. **Escape** presses Cancel. |
| **Layers** (Core) | A tray with one line per cache hint and a box with a texture of its own. **Click *Move box*** or ***Hide box***: the box moves or disappears without anything being repainted. **Click *Refresh*** to show how many textures the widgets hold and how much memory they use; wait a moment and refresh again to see the *Auto* line join the tray's texture. |
| **Meshes** (Core) | Triangles drawn with `Painter::draw_mesh`: colors blended from corner to corner, a checkerboard texture made and changed through the painter, a half-transparent square, and drawing cut off by the widget's edge and by a clip rectangle. See [Canvases](./canvases.md). |
| **egui** (Core) | An egui panel beside Pushrod widgets: a text field, a check box, a slider, and an egui window to drag. Type in either text field and copy between them; **Send to egui** changes the panel from outside. See [Canvases](./canvases.md#egui). |
| **Dialogs and Alerts** (Core) | **Click *Information*, *Warning*, or *Question*.** The window behind goes inert; choose a button, or press Return or Escape. The page reports the button chosen. |
| **Localization** (Core) | The same amount, due date, week and buttons in English (United States), German and French, as in the design mockup. **Type `1.234,56` into the German *Amount* field** (it is refused in the English one). **Click a panel's *Open* or *Cancel*** to make its locale the application's: `LocaleChanged` moves under that panel, the event log shows it, and the *Amount* field below is written again (`1,234.56` becomes `1.234,56`). **Click *Show an alert***, or open the File Chooser page, to see Pushrod's own text translated. See [Localization](localization.md). |
| **Gestures** (Core) | A picture to pinch, the same picture zoomed in, and a list to flick, as in the design mockup. **Pinch the first picture with two fingers** on a touch screen or trackpad: it zooms around the point between your fingers, and the note under it shows the zoom. **Flick the list** with two fingers on a trackpad, or one finger on a touch screen: it keeps scrolling, then slows. **Tick *Reduce motion*** and flick again: the list stops where your fingers did; the event log shows `ReducedMotionChanged`, and `TouchRecognized` for each touch-screen touch. See [Gestures](../events/gestures.md). |
| **System Preferences** (Core) | The design mockup's form (Name, Subscribe, OK) and check boxes that pretend the operating system changed. **Tick *High contrast***: the whole window is drawn with 2-pixel borders in pure black and white, check boxes show solid squares, and the note reads `PreferencesChanged(high_contrast)`. **Untick *Its high contrast*** to ignore it. **Tick *Reduced motion***, then **click *Slide***: the square jumps instead of sliding. **Tick *Larger text (150%)***: every label grows and the forms are laid out again. Leaving the page restores the real system's preferences. See [System preferences](system-preferences.md). |
| **Row and Column** (Layouts) | The same three buttons placed left to right and top to bottom, with a `Spacer` (`pushrod.spacer`) pushing Three to the right of the row. |
| **Form Layout** (Layouts) | **Drag the *Form width* slider** left. Labels sit beside their fields while the form is wide, and move above them when it is narrow. |
| **Flow Layout** (Layouts) | Tags wrapped in a wide panel and a narrow one, as in the design mockup. **Drag the *Wide panel width* slider** left: the tags reflow onto more rows. See [Flow](../layouts/flow.md). |
| **Grid Layout** (Layouts) | A calculator keypad at 220 and 320 pixels wide, as in the design mockup: the display spans the four columns and the `0` key two. **Drag the *Wide keypad width* slider** left: every column narrows, and the `0` key stays two columns wide. See [Grid](../layouts/grid.md). |
| **Right-to-left Layout** (Layouts) | The same form left to right and right to left, as in the design mockup: rows, labels, the scroll bar, the menus, and the button order are mirrored. **Click *File* in the right form**: the menu opens under its title's right edge, and *Recent* opens its submenu to the left. **Type in the right form's field**: the text ends at the right. **Tick *Turn the whole window right to left*** to mirror the whole Showcase; the event log shows `LayoutDirectionChanged`. See [Right-to-left layout](../concepts/right-to-left.md). |
| **Form from a Resource File** (Forms and resources) | A contact form (Name, Email, OK, Cancel) loaded from `pushrod-showcase/resources/showcase.prsc` by `FormId(1)`. |
| **Strings and Images by ID** (Forms and resources) | Strings found by `StringId` and by name, and the `LOGO` image's size and cache key found by `ImageId`. |
| **Image List and Icons** (Forms and resources) | An image list loaded from a resource file; icons by name (`icon("save")`) in a toolbar, an Edit menu, normal, checked, and disabled buttons, and a tree of list rows; and every icon of the `pushrod-icons` set with its name, at 16 and 24 pixels. See [Image lists and icons](../forms/image-lists-and-icons.md). |
| **Design Mode** (Forms and resources) | A small form and a **Design mode** check box. **Tick it, then click a widget of the form**: it gets an outline with eight handles and does not react (the check box in the form no longer toggles). **Drag a widget** to move it, **drag a handle** to resize it, **drop it on the white box** to move it into the box, and **press Ctrl+Z** to take each step back. **Arrange box as column** gives the box a column layout as an undoable edit. Turn **Engine events** on in the event log to see `DesignSelectionChanged`, `DesignChanged`, and, when you **double-click a widget**, `DesignActivated`. Leaving the page goes back to run mode. See [Design-mode hooks for Chassis](../forms/design-mode-hooks-for-chassis.md). |
| **Form Validation** (Forms and resources) | **Type `jo@` into Email, then click Name**: Email is outlined in red with its message, and OK turns off. **Fix the address** and OK turns back on; **press OK with Name empty** to see the summary, and **click a summary line** to focus its field. **Clear *Disable OK while the form shows an error*** to keep OK on and check on every press. See [Form validation](../concepts/validation.md). |

The resource file is built by `resources::build` and saved with `cargo run -p pushrod-showcase --example make_resources`; a test fails if the file on disk and the builder disagree. The IDs in `resources.rs` (`FORM_TITLE`, `GREETING`, `LOGO`, `CONTACT_FORM`) are checked against the names in the file by another test.

```mermaid
flowchart LR
    B[resources::build] -->|make_resources example| F[showcase.prsc]
    F -->|include_bytes| R[Resources]
    R -->|StringId, ImageId| P[Strings and Images page]
    R -->|load_resource_form at startup| S[Hidden shelf]
    S -->|FormId 1, borrowed| Q[Form from a Resource File page]
    Q -->|Page::leave| S
```

An alert is added to the window, which lays out its children in a row. The Dialogs page marks the alert as floating (`shell::FLOATING`) so the window's layout leaves it where it centers itself.

## The tour: regression tests and documentation images

The showcase doubles as a regression test and as the source of the documentation's page images. Both run headless: no window is shown, and pages are drawn with SDL's software renderer, which is deterministic.

| Command | What it does |
| --- | --- |
| `cargo run -p pushrod-showcase -- --tour` | Opens every page, renders the whole window, and compares it with `pushrod-showcase/tests/golden/showcase-<page>.png`. Exits with an error when a page differs or has no golden. |
| `cargo run -p pushrod-showcase -- --tour --update-golden` | Rewrites the goldens. **Look at the changed images** before committing them. |
| `cargo run -p pushrod-showcase -- --screenshots <dir>` | Writes `showcase-page-<page>.png` for every page to `<dir>`. |

The file name is the page name in lower case with other characters as `-`: **Row and Column** is `row-and-column`. A pixel matches when every channel is within 3 of the golden, and a page passes when at most 0.2% of its pixels differ; this is the same rule as the [golden-image rendering tests](../contributing/golden-image-rendering-tests.md).

**Refresh the documentation images** after a change to how a page looks, from the repository root:

```sh
cargo run -p pushrod-showcase -- --screenshots pushrod-docs/static/img/screenshots
```

Reference a page's image on its documentation page as `/img/screenshots/showcase-page-<page>.png`, for example `showcase-page-button.png`. Never edit these images by hand.

In CI, the **golden** job runs `pushrod-showcase --tour` under Xvfb on every pull request. A page that differs writes `showcase-<page>.actual.png`, `.expected.png`, and `.diff.png` to `golden-diff/`, which the job uploads as the `golden-diff` artifact. A new page needs its golden in the same pull request: the test `every_page_has_a_golden_image` fails without it.

```mermaid
flowchart LR
    T["--tour"] --> P[Open each page headless]
    P --> R[Render with the software renderer]
    R --> C{Same as tests/golden?}
    C -->|yes| OK[Page passes]
    C -->|no| D[Write actual, expected, and diff images]
    D --> U[CI uploads golden-diff]
    S["--screenshots dir"] --> P
    R -->|screenshots| I[showcase-page-name.png for the docs]
```

## How it fits together

```mermaid
flowchart LR
    R[Registry of pages] -->|matching group, query| L[Page list]
    S[Search field] -->|TextChanged| L
    L -->|click| P[select_page]
    P -->|build| W[Page widgets in the scrolling area]
    P -->|save| F[last_page file]
```

## Adding a page

A page is one small file in `pushrod-showcase/src/pages/` that implements the `Page` trait, plus one registration line.

```rust
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::button::Button;
use pushrod_widgets::panel::Panel;

pub struct HelloPage;

impl Page for HelloPage {
    fn name(&self) -> &'static str {
        "Hello"
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "A single button."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = ui.widgets().add(Box::new(Panel::new().size(520, 80)));

        ui.widgets()
            .add_child(root, Box::new(Button::new("Hello").at(10, 10).size(120, 24)));
        root
    }
}
```

Then, in `pages/mod.rs`, add `mod hello;` and, in `register_all`:

```rust
registry.register(hello::HelloPage);
```

| Method | Purpose |
| --- | --- |
| `name` | The button label in the list, and the key the last page is remembered by. Names must be unique; registering a duplicate panics. |
| `group` | The heading the page is listed under. |
| `description` | The line under the title. Search matches it too. |
| `browser_note` | Optional. What differs on the page in the browser, shown under the description in the [web build](../platforms/web.md); the default is `None`. |
| `build` | Adds the page's widgets and returns the root. Give the root a fixed size so the area knows how far to scroll. |
| `handle_event` | Optional. Reacts to an event while the page is showing: a width slider, or a button that opens a dialog. |
| `leave` | Optional. Runs just before the page's widgets are removed, so a page can give back what it borrowed. |
| `source` | The page's source code, for the source view. Return `crate::source_view::build_source("hello.rs")`, the text of the page's `build` function; the default is an empty string. |

## Every widget has a page

A page lists the registered widget types it demonstrates in `widget_types`, for example `&["pushrod.slider"]`. The completeness test (`pushrod-showcase/tests/completeness.rs`) registers every widget library, then fails and names any type that no page lists:

```mermaid
flowchart LR
    L[Widget libraries register their types] --> T[Completeness test]
    P[Pages list widget_types] --> T
    T -->|a type has no page| F[Test fails, naming the type]
```

**A pull request that adds a widget adds its page**, and adds its library's `register` call to the test when the library is new. A second test in `pushrod-widgets` (`tests/registry_complete.rs`) scans the library for every public type that implements `Widget` and fails when one is neither registered nor listed in `UNREGISTERED` with a reason. The Standard widgets group has a page for every `pushrod.` type: Text, Button, Check Box, Radio Button, Slider, Glyph Button, Image Button, Link Label, Progress Bar, Separator, Status Bar, Icon, File Chooser, Split View, Group Box, Boxed Label, Frame, Image, Panel, List View, Tab View, Scroll Bar, and Text Field. Each page shows the widget's states and options live (normal, selected, disabled, sizes). The Text Field page also has **Ship to**, **Date** (mask `99/99/9999`) and **ZIP** (maximum length 5) fields for trying a paste: Ctrl+V lands as one edit, and Ctrl+Z (the Showcase registers the standard Undo and Redo actions) removes only the paste. The Image page uses a file that does not exist, so it shows the crossed box drawn for a missing file. The Split View page also has an **Outline dragging everywhere** check box: **tick it, then drag a divider, a table column, a slider or a scroll bar** on any page, and only an outline (or the thumb) moves until you release; the event log shows `DrawingModeChanged`. Leaving the page switches back to live. See [Drawing modes](../platforms/drawing-modes.md).

All sample data on the pages is fictional.
