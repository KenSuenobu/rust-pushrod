---
sidebar_position: 1
title: Extra widgets
description: "The pushrod-extra-widgets crate: larger and compound widgets kept out of the simple standard set."
---

# Extra widgets

`pushrod-extra-widgets` is a separate crate of larger and compound widgets: pickers, trees, property grids, panels, and ready-made dialogs. The [standard widgets](../widgets) in `pushrod-widgets` stay deliberately simple; anything bigger lives here, so applications that don't need it never pay for it.

:::note Not released yet
The crate is in the workspace (see [The pushrod-extra-widgets crate](crate.md)) but not on crates.io yet. Each widget gets its own page here when it is implemented. The plan, mockups, and order of work are in the [extra widgets roadmap](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/ROADMAP_EXTRA_WIDGETS.md).
:::

## How it fits

```mermaid
flowchart BT
  core["pushrod (core)"]
  std["pushrod-widgets (standard)"]
  extra["pushrod-extra-widgets"]
  app["your application"]
  std --> core
  extra --> std
  extra --> core
  app --> extra
  app --> std
```

- **Same look.** Extra widgets follow the [design philosophy](../design-philosophy.md): flat fills, one-pixel borders, no bevels, gradients, shadows, glass, or rounded corners. They sit next to standard widgets on the same form.
- **Only public APIs.** The crate uses the public APIs of `pushrod` and `pushrod-widgets`, like any third-party [widget library](../concepts/widget-libraries.md).
- **Built from parts.** Compound widgets reuse standard widgets as parts you can retrieve and restyle.
- **Forms and Chassis.** `pushrod_extra_widgets::register` adds every widget to the widget registry under the `extra.` prefix (`extra.tree_view`), so form files and Chassis load them. Chassis uses the drawer, tool palette, breadcrumb bar, and property grid from this crate.

## Planned widgets

Every widget has a live page in [the Extra Showcase](extra-showcase.md) (`cargo run -p pushrod-extra-showcase`), where it can be tried and tested.

### Crate and foundations

| Widget | What it is | Release |
|---|---|---|
| [The pushrod-extra-widgets crate](crate.md) | The crate, its registration function, its docs section, and its place in CI. Done. | first release |
| [Extra widgets in the Pushrod Showcase](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/gallery.md) | Every extra widget gets its page in the Pushrod Showcase, with the property panel, event log, and source view. | first release |
| [Popover](popover.md) | A framed panel that opens next to a control, holds any widgets, and closes on Escape or a click outside. Done. | first release |

### Buttons and value controls

| Widget | What it is | Release |
|---|---|---|
| [Menu button and split button](menu-button.md) | A button that opens a menu, and a button with a separate arrow part that opens one. Done. | first release |
| [Segmented control](segmented-control.md) | A row of joined buttons: pick one, or toggle several. Done. | first release |
| [Stepper (up and down arrows)](stepper.md) | A pair of small up/down arrows that step a value, attachable to any field. Done. | first release |
| [Dial (rotary knob)](dial.md) | A round control turned by dragging, the wheel, or the keyboard, for values like volume, pan, or angle. Done. | first release |
| [Level indicator (meter)](level-indicator.md) | A bar showing a level against warning and critical thresholds, continuous or in discrete segments. Done. | first release |
| [Sparkline (word-sized trend line)](sparkline.md) | A tiny line or bar trend with no axes, sized for a table cell or a line of text. Done. | first release |
| [Pagination (page navigator)](pagination.md) | Previous and next, first and last pages, and the neighbors of the current page, with an optional rows-per-page field. Done. | first release |
| [Rating (stars)](rating.md) | Flat stars for entering or showing a rating, with half steps and a read-only mode. Done. | first release |
| [Tool palette (grid of tool buttons)](tool-palette.md) | A grid of icon buttons with one-of-many selection and optional drag out, for tools, swatches, or components. Done. | first release |
| [Ruler](ruler.md) | A horizontal or vertical scale in pixels, points, or units, with markers that can be dragged. Done. | later |
| [Shortcut field (key combination recorder)](shortcut-field.md) | A field that records the key combination pressed while it has focus. Done. | later |
| [Drag value](drag-value.md) | A compact number that changes as you drag it sideways, and becomes a text field when clicked. Done. | first release |
| [Range slider (two thumbs)](range-slider.md) | A slider with two thumbs selecting a lower and an upper value. Done. | first release |

### Pickers and special fields

| Widget | What it is | Release |
|---|---|---|
| [Calendar (month view)](calendar.md) | A month grid for choosing a day or a range of days, usable on its own or in the date picker. Done. | first release |
| [Date picker](date-picker.md) | A date field with a drop-down month calendar. Done. | first release |
| [Time field and date-time field](time-field.md) | A time entry with steppable parts, and a combined date-and-time field. Done. | first release |
| [Color well and color picker](color-picker.md) | A swatch button that opens a color picker with swatches, sliders, and a hex field. Done. | first release |
| [Font chooser](font-chooser.md) | A font button that opens a chooser with family, style, size, and a preview. Done. | first release |
| [Path field (file or folder with Browse)](path-field.md) | A text field for a file or folder path, with a Browse button and drop support. Done. | first release |
| [Image well](image-well.md) | A framed area that shows an image and accepts a new one by drop, paste, or Choose. Done. | later |
| [New password (enter, confirm, strength)](new-password.md) | Two password fields with a strength meter and a match check. Done. | later |
| [Character picker](character-picker.md) | A searchable grid of characters by block, with a preview and code point. Done. | later |
| [Token field (tags in a field)](token-field.md) | A text field whose entries become removable tokens, with optional suggestions. Done. | first release |

### Data views

| Widget | What it is | Release |
|---|---|---|
| [Tree view (outline)](tree-view.md) | A hierarchical list with expand/collapse triangles, backed by a tree data source. Done. | first release |
| [Column browser](column-browser.md) | Columns of lists where selecting an item in one column fills the next, as in NeXTSTEP and the Mac Finder. Done. | later |
| [Icon grid view](icon-grid.md) | A scrolling grid of icons with captions, rubber-band selection, and drag and drop. Done. | later |
| [Data grid (editable table)](data-grid.md) | A table whose cells edit in place with typed editors, with row add and delete. Done. | later |
| [Property grid](property-grid.md) | Categorized name/value rows with an editor per value type. Done. | first release |
| [Check list](check-list.md) | A list with a check box on every row, separate from the selection. Done. | first release |
| [Editable list (add, remove, reorder)](editable-list.md) | A list with + and - buttons underneath, in-place editing, and reordering. Done. | first release |
| [Dual list (list builder)](dual-list.md) | Available and chosen lists side by side, with buttons to move items between them and order the chosen list. Done. | later |
| [Breadcrumb bar](breadcrumb-bar.md) | A row of clickable path segments, with a menu of siblings on each separator. Done. | first release |
| [Filter field (live filter for lists, tables, and trees)](filter-field.md) | A search field bound to a list, table, or tree that hides non-matching rows as you type. Done. | later |
| [Rule editor (query builder)](rule-editor.md) | Rows of "field, operator, value" with add and remove buttons, joined by All or Any. Done. | later |
| [Image viewer (zoom and pan)](image-viewer.md) | An image in a scrollable view with zoom to fit, actual size, zoom by wheel, and drag to pan. Done. | later |
| [Log view](log-view.md) | A read-only, scrolling view of lines that follows the newest line, for build output and logs. Done. | first release |
| [Canvas view (zoomable surface of items)](canvas-view.md) | A scrollable, zoomable surface holding positioned items, with selection, rubber band, and moving. Done. | first release |
| [Rich text view](rich-text-view.md) | Read-only formatted text: headings, bold and italic, lists, code, and links, from Markdown or styled spans. Done. | first release |
| [Charts: line, bar, area, and donut](charts.md) | Line, bar, area, and donut charts with axes, legends, hover values, and monochrome-safe series. Done. | later |

### Panels and navigation

| Widget | What it is | Release |
|---|---|---|
| [Drawer](drawer.md) | A side panel with a title bar that collapses to a thin strip and remembers its width. Done. | first release |
| [Accordion (one section open at a time)](accordion.md) | A stack of titled sections where opening one closes the others. Done. | first release |
| [Sidebar (navigation list)](sidebar.md) | A list of sections with icons and headings that switches the page beside it. Done. | first release |
| [Document tabs (closable and reorderable)](document-tabs.md) | A tab bar for open documents: close buttons, a modified mark, drag to reorder, and overflow. Done. | later |
| [Dock layout: tabbed panes that can be rearranged and pulled out](dock-layout.md) | Tabbed panes around a central area that users can move to any side, group, or float. Done. | later |

### Dialogs and assistants

| Widget | What it is | Release |
|---|---|---|
| [Input dialog (ask for one value)](input-dialog.md) | A one-call modal dialog asking for a single text, number, or choice. Done. | first release |
| [Progress dialog](progress-dialog.md) | A modal dialog with a message, a progress bar, and Cancel, for long tasks. Done. | first release |
| [Task dialog (alert with details and options)](task-dialog.md) | An alert with a main instruction, expandable details, a "don't ask again" box, and command choices. Done. | first release |
| [Wizard (step-by-step assistant)](wizard.md) | Pages shown one at a time with Back, Next, and Finish, and a list of steps. Done. | later |
| [Settings dialog](settings-dialog.md) | A sidebar of categories, a page per category, and OK, Cancel, and Apply. Done. | later |
| [About dialog](about-dialog.md) | The application's icon, name, version, copyright, website, and credits and license pages. Done. | later |
| [Find and replace bar](find-bar.md) | A bar with find and replace fields, match options, a match count, and next and previous. Done. | later |
| [Keyboard shortcuts editor](shortcuts-editor.md) | A filterable table of actions and their shortcuts, edited with the shortcut field. Done. | later |
| [Command palette](command-palette.md) | A pop-up search box listing every command; type a few letters, press Return, and it runs. Done. | first release |
| [Recent files menu](recent-files-menu.md) | An Open Recent submenu that remembers the last files, with Clear and missing-file handling. Done. | first release |
| [Toast notifications](toasts.md) | Short-lived messages in a corner of the window, with an optional action such as Undo, that stack and clear themselves. Done. | first release |

### Application widgets

| Widget | What it is | Release |
|---|---|---|
| [Terminal view (cell grid, cursor, selection, scrollback)](terminal-view.md) | The cell grid of a terminal: colors, attributes, cursor styles, selection, scrollback, and wide characters, fed by any emulator. Done. | later |
| [Hex view and hex editor](hex-view.md) | Offset, hex, and text columns with selection, find, go to offset, and editing with undo, paged for files of any size. Done. | later |
| [Activity list (jobs with progress)](activity-list.md) | Rows of running jobs, each with progress, speed, time left, and pause, cancel and retry, driven by a model any thread updates. Done. | later |
| [Diff view (text and folders)](diff-view.md) | Side-by-side and inline comparison of two texts, and of two folders, with change markers and navigation. Done. | later |
| [Record navigator](record-navigator.md) | First, previous, next, last, add, delete, save and cancel buttons for any data source, enabled from its state. Done. | later |
| [Help and Markdown view](help-view.md) | Help pages from Markdown with contents, links between pages, Back and Forward, tables, images, and find. Done. | later |
| [Rich text editor](rich-text-editor.md) | An editable rich text area: bold, italic, underline, fonts and sizes, colors, headings, lists, links, and images, with undo, a formatted clipboard, and Markdown and HTML. Done. | later |
| [Scheduler (day, week, month)](scheduler.md) | Events on a day, week or month grid, created, moved and resized by dragging. Done. | later |
| [Timeline and Gantt chart](timeline.md) | Bars over time with dependencies, milestones and progress, on a zoomable time axis. Done. | later |
| [Node graph editor](node-graph.md) | Nodes with input and output ports, connected by wires, on the canvas view. Done. | later |
| [Waveform view and transport bar](waveform.md) | Audio drawn as a waveform with zoom, selection, markers and a playhead, plus play, stop and loop controls. Done. | later |
| [On-screen keyboard and numeric keypad](onscreen-keyboard.md) | Touch keyboards for kiosks and embedded panels: a full keyboard and a numeric keypad. Done. | later |
| [Gauge](gauge.md) | A read-only analog dial with a scale, colored ranges, and a needle, for dashboards and instrument panels. Done. | later |
