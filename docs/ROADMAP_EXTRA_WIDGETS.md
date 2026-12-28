# Roadmap: pushrod-extra-widgets

> **Crate:** `pushrod-extra-widgets` · **Label:** `extra-widgets` · **Widget roadmaps:** [`docs/extra-widgets/`](extra-widgets/README.md) · **Rules:** [design philosophy](../DESIGN_PHILOSOPHY.md) · **Related:** [Pushrod roadmap](ROADMAP_EXTENSIBLE_WIDGET_LIBRARY.md), [Chassis roadmap](ROADMAP_CHASSIS.md), [Order of Execution](roadmaps/ORDER_OF_EXECUTION.md)

## Description

A deep dive into the Pushrod widgets in the issues list, and a survey of the widgets that Atari GEM, AmigaOS (GadTools, ReAction, MUI), the classic Mac OS Toolbox, macOS AppKit, GTK and libadwaita, Qt, KDE Frameworks, Motif, and other toolkits (Win32 common controls, Delphi VCL, Java Swing, BeOS/Haiku) provide, to find the widgets and compound widgets that are generic enough to be worth building. They go in a separate crate, `pushrod-extra-widgets`, outside the deliberately simple `pushrod-widgets` and outside the Pushrod MVP. Chassis's generic widgets (property grid, breadcrumb bar, tool palette, drawer, drag value, log view, canvas view, command palette) live here too, so any application can use them. A second pass surveyed modern toolkits (egui, Dear ImGui, WinUI, Flutter, Material, Ant Design, and editor-style tools) for popular widgets the classic toolkits lack.

## Why a separate crate

- **The standard set stays simple.** `pushrod-widgets` keeps one-job controls and the small compounds every dialog needs. Anything larger lives here, outside the Pushrod MVP.
- **It proves the extension story.** The crate uses only the public APIs of `pushrod` and `pushrod-widgets` (Pushrod 1.22). Anything it can't do points to a missing core API, which is fixed in the core.
- **Same look.** Extra widgets follow the [design philosophy](../DESIGN_PHILOSOPHY.md): flat fills, one-pixel borders, no bevels, gradients, shadows, glass, or rounded corners. They mix with standard widgets on the same form. The freedom here is in how much a widget does, not in how it looks; graphically ambitious looks belong in skin and theme libraries.
- **Built from parts.** Compound widgets reuse standard widgets as parts (Pushrod 5.2) that applications can retrieve and restyle, rather than redrawing them.
- **Registered for forms and Chassis.** `pushrod_extra_widgets::register` adds every widget to the registry under the `extra.` prefix, so form files and Chassis's palette load them like standard widgets.
- **Chassis's generic widgets live here.** The drawer, tool palette, breadcrumb bar, property grid, drag value, log view, canvas view, and command palette are useful to any application, so Chassis uses them from this crate instead of keeping private copies.
- **One demo for everything.** Every extra widget has a live page in the Pushrod Showcase ([Pushrod Epic 12](ROADMAP_EXTENSIBLE_WIDGET_LIBRARY.md)), next to the standard widgets.

## MVP Definition

The extra-widgets MVP is its first crates.io release: milestones **X1** and **X2**, 38 of 58 issues (label `extra-widgets-mvp`). It is separate from, and comes after, the Pushrod MVP. X1 comes first because the Chassis MVP needs 10 of its issues (label `chassis`): popover, tool palette, drag value, property grid, breadcrumb bar, log view, canvas view, drawer, command palette, and the crate itself. X2 adds the controls, pickers, lists, panels, and dialogs most applications reach for. X3 (specialized views and assistants) follows the MVP.

An application using the MVP can:

- add `pushrod-extra-widgets` beside `pushrod-widgets` and load extra widgets from form files;
- use menu and split buttons, segmented controls, steppers, dials, level indicators, and tool palettes;
- let users pick dates, times, colors, fonts, and paths, through fields that open popovers;
- show trees, check lists, editable lists, property grids, and breadcrumbs, organized with drawers, accordions, and sidebars;
- ask for a value, show progress, and present task dialogs in one call.

| Milestone | Result | Issues | MVP |
|---|---|---|---|
| **Extra widgets 1: crate and Chassis widgets** | The crate, its showcase pages, the popover, and the generic widgets the Chassis MVP uses: tool palette, property grid, breadcrumb bar, drawer, drag value, log view, canvas view, and command palette. | 11 | Yes |
| **Extra widgets 2: everyday controls and pickers** | Controls and pickers most applications reach for: menu and split buttons, segmented control, stepper, dial, level indicator, calendar, date and time pickers, color and font choosers, path field, tree view, check and editable lists, accordion, sidebar, and the common dialogs, sparklines, pagination, ratings, and toasts. | 27 | Yes |
| **Extra widgets 3: specialized views and assistants** | Specialized views and assistants: ruler, shortcut field, image well, new-password, character picker, column browser, icon grid, data grid, dual list, filter field, rule editor, image viewer, document tabs, wizard, settings and about dialogs, find bar, shortcuts editor, charts, and a dock layout. | 20 | No |

## Review of the widgets already in the issues

Every widget issue in the Pushrod roadmap was reviewed against one test: *is it one control with one job and one value?* Those that pass stay in `pushrod-widgets`; compound or specialized widgets move here, keeping their issue numbers.

| Pushrod widgets | Decision |
|---|---|
| Button, glyph button, check box, radio button, text field, boxed label, image, image button, icon, link label, separator, switch, slider, scroll bar, progress bar, spinner, group box, custom paint, tooltip | **Stay.** One control, one job. |
| Text area, menus, context menu, toolbar, status bar, message bar, alert, choice button, combo box, spin box, split view, expander, tab view, list view, container | **Stay.** Small compounds every dialog or main window needs, and Chassis uses most of them. |
| File chooser, table view | **Stay.** Applications need them and Chassis uses them (open/save, error list). The table view stays read-only; in-place editing is the data grid here (4.4). |
| Labeled field rows (#43) | **Stays parked.** Text fields with built-in labels and the form layout cover it. |

| Moved here | Was | Why |
|---|---|---|
| 2.2 ([#50](https://github.com/KenSuenobu/rust-pushrod/issues/50)) Segmented control | #50 | Parked because radio groups cover the choice; as an extra it adds no weight to the standard set. |
| 2.4 ([#127](https://github.com/KenSuenobu/rust-pushrod/issues/127)) Dial (rotary knob) | #127 | Round drawing and angle math go beyond the standard widgets' simple shapes. |
| 2.5 ([#54](https://github.com/KenSuenobu/rust-pushrod/issues/54)) Level indicator (meter) | #54 | Parked because the progress bar approximates it; here it can show thresholds properly. |
| 2.6 ([#42](https://github.com/KenSuenobu/rust-pushrod/issues/42)) Tool palette (grid of tool buttons) | #42 | Parked; returns as the tool palette, which Chassis's widget palette uses. |
| 3.2 ([#91](https://github.com/KenSuenobu/rust-pushrod/issues/91)) Date picker | #91 | A compound of a field, a popover, and a calendar; the calendar becomes its own widget (3.1). |
| 3.4 ([#46](https://github.com/KenSuenobu/rust-pushrod/issues/46)) Color well and color picker | #46 | Parked as rarely needed in dialogs. |
| 3.5 ([#129](https://github.com/KenSuenobu/rust-pushrod/issues/129)) Font chooser | #129 | Parked: most applications don't let users pick fonts. |
| 4.1 ([#55](https://github.com/KenSuenobu/rust-pushrod/issues/55)) Tree view (outline) | #55 | Parked as specialized; extra widgets are its natural home. |
| 4.2 ([#45](https://github.com/KenSuenobu/rust-pushrod/issues/45)) Column browser | #45 | A large compound of list views; Chassis doesn't need it. |

## Survey: what other toolkits provide

Each widget in this table exists, in some form, in at least two of the toolkits reviewed (the column browser, from NeXTSTEP and the Mac Finder, is the one exception; it was already planned). **Mac OS** is the classic Toolbox (including the Mac OS 8 Appearance controls); **macOS** is AppKit (NeXTSTEP's successor); **Amiga** covers GadTools, ReAction, and MUI; **Win/VCL** covers Win32 common controls, Delphi's VCL, and similar. Ideas only: names and behavior are Pushrod's own.

| Widget | GEM | Amiga | Mac OS | macOS | GTK | Qt | KDE | Motif | Win/VCL |
|---|---|---|---|---|---|---|---|---|---|
| [Popover: a floating panel anchored to a control](extra-widgets/popover.md) |  | ✓ |  | ✓ | ✓ |  | ✓ |  |  |
| [Menu button and split button](extra-widgets/menu-button.md) |  |  | ✓ | ✓ | ✓ | ✓ |  |  | ✓ |
| [Segmented control](extra-widgets/segmented-control.md) |  |  |  | ✓ | ✓ | ✓ |  |  | ✓ |
| [Stepper](extra-widgets/stepper.md) |  |  | ✓ | ✓ |  |  |  |  | ✓ |
| [Dial](extra-widgets/dial.md) |  | ✓ |  | ✓ |  | ✓ |  |  |  |
| [Level indicator](extra-widgets/level-indicator.md) |  | ✓ |  | ✓ | ✓ |  | ✓ |  |  |
| [Tool palette](extra-widgets/tool-palette.md) |  | ✓ | ✓ | ✓ |  |  |  |  | ✓ |
| [Ruler](extra-widgets/ruler.md) |  | ✓ |  | ✓ |  |  | ✓ |  |  |
| [Shortcut field](extra-widgets/shortcut-field.md) |  |  |  |  |  | ✓ | ✓ |  | ✓ |
| [Calendar](extra-widgets/calendar.md) |  | ✓ |  | ✓ | ✓ | ✓ | ✓ |  | ✓ |
| [Date picker](extra-widgets/date-picker.md) |  |  | ✓ |  | ✓ | ✓ | ✓ |  | ✓ |
| [Time field and date-time field](extra-widgets/time-field.md) |  |  | ✓ | ✓ |  | ✓ | ✓ |  | ✓ |
| [Color well and color picker](extra-widgets/color-picker.md) |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |  |
| [Font chooser](extra-widgets/font-chooser.md) | ✓ | ✓ |  |  | ✓ | ✓ | ✓ | ✓ |  |
| [Path field](extra-widgets/path-field.md) |  | ✓ |  |  | ✓ |  | ✓ |  | ✓ |
| [Image well](extra-widgets/image-well.md) |  |  | ✓ | ✓ |  |  | ✓ |  |  |
| [New password](extra-widgets/new-password.md) |  |  |  | ✓ |  |  | ✓ |  |  |
| [Character picker](extra-widgets/character-picker.md) |  |  |  | ✓ | ✓ |  | ✓ |  | ✓ |
| [Tree view](extra-widgets/tree-view.md) |  | ✓ |  | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| [Column browser](extra-widgets/column-browser.md) |  |  |  | ✓ |  |  |  |  |  |
| [Icon grid view](extra-widgets/icon-grid.md) | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| [Data grid](extra-widgets/data-grid.md) |  |  |  |  | ✓ | ✓ |  |  | ✓ |
| [Property grid](extra-widgets/property-grid.md) |  |  |  | ✓ |  | ✓ |  |  | ✓ |
| [Check list](extra-widgets/check-list.md) |  |  |  | ✓ |  | ✓ | ✓ |  | ✓ |
| [Editable list](extra-widgets/editable-list.md) |  |  |  | ✓ | ✓ | ✓ | ✓ |  |  |
| [Dual list](extra-widgets/dual-list.md) |  |  |  |  |  |  | ✓ |  | ✓ |
| [Breadcrumb bar](extra-widgets/breadcrumb-bar.md) |  |  |  | ✓ | ✓ |  | ✓ |  | ✓ |
| [Filter field](extra-widgets/filter-field.md) |  |  |  | ✓ | ✓ |  | ✓ |  |  |
| [Rule editor](extra-widgets/rule-editor.md) |  |  |  | ✓ | ✓ |  | ✓ |  | ✓ |
| [Image viewer](extra-widgets/image-viewer.md) |  |  |  | ✓ | ✓ | ✓ | ✓ |  |  |
| [Drawer](extra-widgets/drawer.md) |  |  |  | ✓ | ✓ | ✓ |  |  | ✓ |
| [Accordion](extra-widgets/accordion.md) |  | ✓ |  |  |  | ✓ |  |  | ✓ |
| [Sidebar](extra-widgets/sidebar.md) |  |  |  | ✓ | ✓ |  | ✓ |  | ✓ |
| [Document tabs](extra-widgets/document-tabs.md) |  |  |  | ✓ | ✓ | ✓ | ✓ |  |  |
| [Input dialog](extra-widgets/input-dialog.md) |  |  |  |  |  | ✓ | ✓ | ✓ | ✓ |
| [Progress dialog](extra-widgets/progress-dialog.md) |  |  |  |  |  | ✓ | ✓ |  | ✓ |
| [Task dialog](extra-widgets/task-dialog.md) | ✓ |  |  | ✓ |  | ✓ |  |  | ✓ |
| [Wizard](extra-widgets/wizard.md) |  |  |  | ✓ | ✓ | ✓ | ✓ |  | ✓ |
| [Settings dialog](extra-widgets/settings-dialog.md) |  |  |  | ✓ | ✓ |  | ✓ |  | ✓ |
| [About dialog](extra-widgets/about-dialog.md) | ✓ | ✓ |  | ✓ | ✓ | ✓ | ✓ |  |  |
| [Find and replace bar](extra-widgets/find-bar.md) |  |  |  | ✓ | ✓ |  | ✓ |  |  |
| [Keyboard shortcuts editor](extra-widgets/shortcuts-editor.md) |  |  |  | ✓ | ✓ | ✓ | ✓ |  |  |

### From modern toolkits

A second pass looked at what is popular in newer libraries and tool-style applications and missing above. These are not in the classic toolkits, or only in one.

| Widget | Where it is popular |
|---|---|
| [Command palette](extra-widgets/command-palette.md) | The command palettes of VS Code and Sublime Text, Search Everywhere in JetBrains tools, Blender's operator search, the locator in Qt Creator |
| [Drag value](extra-widgets/drag-value.md) | egui's DragValue, Dear ImGui's drag fields, numeric fields in Blender, Figma, Unity, and Godot inspectors |
| [Log view](extra-widgets/log-view.md) | Output panels in VS Code and Qt Creator, Dear ImGui's console and log examples, plain-text log widgets in Qt |
| [Canvas view](extra-widgets/canvas-view.md) | Tk's Canvas, Qt's Graphics View, JavaFX's scene graph, the node canvases of egui and Dear ImGui add-ons |
| [Token field](extra-widgets/token-field.md) | macOS NSTokenField, tag modes of Ant Design's Select and Material's Autocomplete, Fluent's tag picker, Flutter's input chips |
| [Range slider](extra-widgets/range-slider.md) | Qt Quick's RangeSlider, Flutter's RangeSlider, Material and Ant Design sliders in range mode |
| [Rich text view](extra-widgets/rich-text-view.md) | Qt's text browser, GTK's text view with tags, Tk's text widget, Markdown viewers for egui, WinUI, and Flutter |
| [Recent files menu](extra-widgets/recent-files-menu.md) | KDE's recent-files action, Open Recent on macOS, most-recently-used lists in Win32 and Delphi, GTK's recent manager |

The same pass added behaviors to the core and standard widgets rather than new widgets: text truncation (Pushrod 1.26) and wrapped labels (Pushrod 1.27) in the MVP, then selectable label text (2.23), count badges (2.24), empty-state text for views (4.11), and arithmetic in number fields (4.12).

### Reviewed and not added

| Widget | Why not |
|---|---|
| Print and page-setup dialogs (GEM, Mac OS, GTK, Qt, KDE, Win32) | **Reopened 2026-12-20** as 7.14 ([#788](https://github.com/KenSuenobu/rust-pushrod/issues/788)): Chassis v3 14.6 adds printing. |
| Screen-mode requester (AmigaOS), MDI areas (Qt, Win32) | Pushrod windows are separate OS windows, each with its own engine. |
| Toast notifications (libadwaita, Android-style) | Ruled out at first, then added as 6.11 ([#477](https://github.com/KenSuenobu/rust-pushrod/issues/477)): the message bar (Pushrod 2.20) stays until it is closed. |
| LCD / numeric display (Qt QLCDNumber) | Shelved earlier; a boxed label with a large font covers it. |
| LED indicator (KDE KLed) | Single toolkit; the level indicator's discrete style with one segment covers it. |
| Rating stars (macOS, KDE) | Rare outside media and shopping apps; the level indicator's editable discrete style covers it. |
| Squeezed (elided) label (KDE, Qt, GTK) | Not a widget: text truncation is now a core feature of every widget that draws text (Pushrod 1.26). |
| Docking panels (Qt, Dear ImGui, egui_dock, Visual Studio-style tools) | Popular in tools but a large system of its own; the drawer covers Chassis. Revisit after Chassis v2. |
| Pagination bar (Ant Design, Material, Bootstrap) | Web-centric; desktop lists scroll and draw only visible rows, which the list view already does. |
| Teaching tips, skeleton loaders, one-time-code inputs, floating action buttons (WinUI, Material, web kits) | Covered by the popover and message bar, or phone and web patterns. |
| Settings rows with title, subtitle, and trailing control (libadwaita, iOS, WinUI) | The form layout does the same job in a flatter way. |
| Size grip (Tk, Qt, Win32) | Resizing belongs to the OS window frame. |
| Command console (Motif XmCommand) | A text area plus a text field with history covers it; too specialized. |
| Gradient slider, sketchboard (AmigaOS ReAction) | Specialized drawing controls; the custom paint widget covers one-off needs. |
| Carousel, avatar, banner, status page (libadwaita) | Phone-style or decorative; the image viewer, image well, and message bar cover the useful parts. |
| Splash screen (KDE, Win32) | An application can show a borderless window with an image. |
| Labeled field rows (NeXTSTEP NSForm) | Text fields with built-in labels and the form layout cover it; stays parked. |
| Charts and plots (KDE KPlotting, Qt Charts) | A different kind of work (scales, axes, series); a separate `pushrod-charts` crate later. |

## Epics

| Epic | Title | Summary | Issues | MVP issues |
|---|---|---|---|---|
| 1 ([#246](https://github.com/KenSuenobu/rust-pushrod/issues/246)) | Crate and foundations | The crate, registration, gallery, and the popover every picker uses. | 3 | 3 |
| 2 ([#247](https://github.com/KenSuenobu/rust-pushrod/issues/247)) | Buttons and value controls | Menu and split buttons, segmented control, stepper, dial, level indicator, tool palette, ruler, shortcut field, sparkline, pagination, rating. | 13 | 11 |
| 3 ([#248](https://github.com/KenSuenobu/rust-pushrod/issues/248)) | Pickers and special fields | Calendar, date and time pickers, color and font choosers, path field, image well, new-password, character picker. | 10 | 7 |
| 4 ([#249](https://github.com/KenSuenobu/rust-pushrod/issues/249)) | Data views | Tree view, column browser, icon grid, data grid, property grid, check list, editable list, dual list, breadcrumb bar, filter field, rule editor, image viewer, charts. | 16 | 8 |
| 5 ([#250](https://github.com/KenSuenobu/rust-pushrod/issues/250)) | Panels and navigation | Drawer, accordion, sidebar, document tabs, dock layout. | 5 | 3 |
| 6 ([#251](https://github.com/KenSuenobu/rust-pushrod/issues/251)) | Dialogs and assistants | Input, progress, and task dialogs, wizard, settings and about dialogs, find bar, shortcuts editor, toasts. | 11 | 6 |
| 7 ([#774](https://github.com/KenSuenobu/rust-pushrod/issues/774)) | Application widgets | Terminal view, hex view, activity list, diff view, record navigator, help view, rich text editor, scheduler, timeline, node graph editor, waveform view, on-screen keyboard, gauge, and the print dialogs. | 14 | 0 |

## Epic 1: Crate and foundations ([#246](https://github.com/KenSuenobu/rust-pushrod/issues/246))

The crate, registration, gallery, and the popover every picker uses.

**Problem.** Extra widgets need a home that is clearly separate from the standard set: its own crate, its own documentation section, its own gallery, and one shared way to show a floating panel next to a control.

**Scope.** `pushrod-extra-widgets` in the workspace, depending only on the public API of `pushrod` and `pushrod-widgets`; `register(&mut WidgetRegistry)` under the `extra.` type-name prefix; a gallery example; and the popover, the anchored floating panel used by the date, time, color, and font pickers and by the menu button.

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)) | Create the pushrod-extra-widgets crate | The crate, its registration function, its docs section, and its place in CI. | `chassis`, `extra-widgets`, `extra-widgets-mvp`, `size/S`, `widget` | N | Y | X1 | S | `pushrod-extra-widgets/Cargo.toml (new)`, `pushrod-extra-widgets/src/lib.rs (new)`, `Cargo.toml`, `.github/workflows/ci.yml`, `pushrod-docs` |
| 1.2 ([#253](https://github.com/KenSuenobu/rust-pushrod/issues/253)) | Extra widgets in the Pushrod Showcase | Every extra widget gets its page in the Pushrod Showcase, with the property panel, event log, and source view. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X1 | S | `pushrod-extra-widgets/src/showcase.rs (new)`, `pushrod-showcase/Cargo.toml`, `pushrod-docs` |
| 1.3 ([#254](https://github.com/KenSuenobu/rust-pushrod/issues/254)) | Popover: a floating panel anchored to a control | A borderless panel that opens next to a control, holds any widgets, and closes on Escape or a click outside. | `chassis`, `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/M`, `widget` | Y | Y | X1 | M | `pushrod-extra-widgets/src/popover.rs (new)`, `pushrod-docs` |

### 1.1: Create the pushrod-extra-widgets crate

*Issue [#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)* · *Extra widgets 1: crate and Chassis widgets*

**Widget roadmap:** [`docs/extra-widgets/crate.md`](extra-widgets/crate.md)

**Problem Statement.** The standard widgets stay simple on purpose. Larger and compound widgets need their own crate so they can grow without making `pushrod-widgets` heavier, and so they prove that a widget library can be built from the public API alone (Pushrod 1.22).

**Solution / Scope.** Add `pushrod-extra-widgets/` to the workspace (edition 2024, Rust 1.100, same lints and doc rules as the other crates). It depends only on `pushrod` and `pushrod-widgets`. `pushrod_extra_widgets::register(&mut WidgetRegistry)` registers every widget under the `extra.` prefix (`extra.tree_view`, `extra.property_grid`), so forms and Chassis can load them. Add the crate to CI (fmt, clippy, test, `check_docs`, rustdoc, and `scripts/check_widget_pages.py` extended to `pushrod-docs/docs/extra-widgets/`), add an **Extra widgets** section to the documentation site, and add the crate to *Widget libraries*. Rules for the crate: flat look like the standard widgets (DESIGN_PHILOSOPHY.md); compound widgets reuse standard widgets as parts (Pushrod 5.2) rather than redrawing them; anything missing from the core is a core issue.

*Ideas from:* Third-party widget sets for Qt (KDE Frameworks' KWidgetsAddons) and GTK (libadwaita), which extend the base toolkit without changing it. Names and behavior are Pushrod's own.

![xw-1.1-1.png](mockups/xw-1.1-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| (none) | Infrastructure only | `register(&mut WidgetRegistry)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Workspace builds with the new crate; CI runs fmt, clippy, tests, `check_docs`, and rustdoc on it
- `register` adds widgets under `extra.` and a test loads a form using one
- Documentation site has an Extra widgets section and the crate appears in Widget libraries

**Parallelism / Dependencies.** Not parallelizable. Pushrod: Pushrod 1.21 [#130](https://github.com/KenSuenobu/rust-pushrod/issues/130) Split the standard widgets into the pushrod-widgets crate, Pushrod 1.22 [#131](https://github.com/KenSuenobu/rust-pushrod/issues/131) Widget libraries: extend or replace pushrod-widgets, Pushrod 6.1 [#60](https://github.com/KenSuenobu/rust-pushrod/issues/60) Widget registry and factory, Pushrod 10.6 [#134](https://github.com/KenSuenobu/rust-pushrod/issues/134) Backend crates: keep SDL out of the core and the widgets

**Used by Chassis:** Chassis 1.4 [#170](https://github.com/KenSuenobu/rust-pushrod/issues/170) Commands, menus, and shortcuts, Chassis 2.3 [#173](https://github.com/KenSuenobu/rust-pushrod/issues/173) Project drawer, Chassis 3.1 [#178](https://github.com/KenSuenobu/rust-pushrod/issues/178) Design surface, Chassis 3.2 [#179](https://github.com/KenSuenobu/rust-pushrod/issues/179) Widget palette, Chassis 3.8 [#185](https://github.com/KenSuenobu/rust-pushrod/issues/185) Layout managers in the designer, Chassis 4.1 [#186](https://github.com/KenSuenobu/rust-pushrod/issues/186) Inspector drawer, Chassis 4.2 [#187](https://github.com/KenSuenobu/rust-pushrod/issues/187) Property grid, Chassis 4.3 [#188](https://github.com/KenSuenobu/rust-pushrod/issues/188) Typed property editors, Chassis 6.2 [#196](https://github.com/KenSuenobu/rust-pushrod/issues/196) Build and run, Chassis 9.7 [#318](https://github.com/KenSuenobu/rust-pushrod/issues/318) Assistant activity, review mode, and safety, Chassis 9.9 [#320](https://github.com/KenSuenobu/rust-pushrod/issues/320) Assistant drawer: chat inside Chassis.

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Status:** done (#252). `pushrod-extra-widgets/` is in the workspace (`publish = false` until the extra-widgets MVP release), with `pushrod_extra_widgets::register`, which registers no types until the first widget lands; the test that loads a form using an `extra.` widget comes with the popover (1.3, #254). Tests in `pushrod-extra-widgets/tests/register.rs` check that only `extra.` names are added and standard widgets are untouched. CI covers it through the workspace steps, `scripts/check_docs.py`, and `scripts/check_widget_pages.py` (now also `pushrod-docs/docs/extra-widgets/`). Docs: `pushrod-docs/docs/extra-widgets/crate.md`, and the crate's row in `pushrod-docs/docs/concepts/widget-libraries.md`.

**Documentation.** `pushrod-docs/docs/extra-widgets/crate.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

### 1.2: Extra widgets in the Pushrod Showcase

*Issue [#253](https://github.com/KenSuenobu/rust-pushrod/issues/253)* · *Extra widgets 1: crate and Chassis widgets*

**Widget roadmap:** [`docs/extra-widgets/gallery.md`](extra-widgets/gallery.md)

**Problem Statement.** Each widget needs a place to be seen, tried, and screenshotted. Pushrod already has one: the Showcase (Pushrod 12.1). A second gallery would split the demos in two.

**Solution / Scope.** `pushrod-extra-widgets` exports `showcase_pages()`, and the Showcase lists them in an **Extra widgets** group (behind the showcase's `extra` feature, on by default). The Showcase's completeness test (Pushrod 12.2) walks the registry, so an extra widget registered without a page fails CI; its tour (Pushrod 12.7) produces the golden images and documentation screenshots. Every new extra widget adds its page in the same pull request.

*Ideas from:* Qt's widget gallery, GTK's widget factory, the WinUI Gallery. Names and behavior are Pushrod's own.

![xw-1.2-1.png](mockups/xw-1.2-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| (per widget) | Any interaction | Shown in the Showcase's event log |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- The Showcase has an Extra widgets group with a page for every widget built so far
- The completeness test covers `extra.` types
- Golden images and documentation screenshots come from the Showcase tour

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 12.1 [#295](https://github.com/KenSuenobu/rust-pushrod/issues/295) Showcase application shell, Pushrod 12.2 [#296](https://github.com/KenSuenobu/rust-pushrod/issues/296) Showcase pages for every standard widget, with a completeness test, Pushrod 12.7 [#301](https://github.com/KenSuenobu/rust-pushrod/issues/301) Showcase in CI: scripted tour, golden screenshots, and documentation images

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Status:** done (#253), except golden images for the extra pages, which wait for the Showcase tour to cover them. The pages live in `pushrod-extra-showcase` (the widget crate cannot hold them without depending on the Showcase), and `pushrod_extra_showcase::showcase_pages` registers them under the Extra widgets group; the tests `every_extra_widget_has_a_page` and `showcase_pages_registers_the_same_pages_as_register_all` cover the `extra.` types. Docs: `pushrod-docs/docs/extra-widgets/gallery.md`.

**Documentation.** `pushrod-docs/docs/extra-widgets/gallery.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

### 1.3: Popover: a floating panel anchored to a control

*Issue [#254](https://github.com/KenSuenobu/rust-pushrod/issues/254)* · *Extra widgets 1: crate and Chassis widgets*

**Widget roadmap:** [`docs/extra-widgets/popover.md`](extra-widgets/popover.md)

**Problem Statement.** Pickers (date, time, color, font), menu buttons, and inline editors all need the same thing: a temporary panel next to the control that opened it, above everything else in the window, that goes away when you are done. Building it separately in each widget would give each one different rules.

**Solution / Scope.** `Popover::new(content)` shows `content` (any widget tree) in a framed panel attached to an anchor widget, placed below it by default and flipped above or sideways to stay inside the window. It is drawn in the window's top layer, clipped to the window, with a one-pixel border and no shadow. It closes on Escape, on a click outside, when the anchor is hidden, or when its content calls `close()`. Focus moves into the popover and returns to the anchor on close. Modeless by default; `modal(true)` blocks the rest of the window until it closes.

*Ideas from:* macOS NSPopover, GTK GtkPopover, MUI Popobject, and the pop-up panels of KDE's date and color buttons. Names and behavior are Pushrod's own.

![xw-1.3-1.png](mockups/xw-1.3-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `PopoverOpened { id }` | Shown | `on_open(id, ..)` |
| `PopoverClosed { id, reason }` | Closed (Escape, outside click, programmatic) | `on_close(id, reason, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Placement flips to stay inside the window
- Escape and an outside click close it; focus returns to the anchor
- Any widget tree can be the content
- Modal and modeless modes

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 5.1 [#56](https://github.com/KenSuenobu/rust-pushrod/issues/56) Clip children to their parent's bounds, Pushrod 5.2 [#57](https://github.com/KenSuenobu/rust-pushrod/issues/57) Composite widgets: build widgets from parts that applications can retrieve and modify, Pushrod 9.2 [#94](https://github.com/KenSuenobu/rust-pushrod/issues/94) Event propagation: capture, target, and bubble phases with handled/ignored, Pushrod 1.4 [#20](https://github.com/KenSuenobu/rust-pushrod/issues/20) Keyboard focus, Tab order, and Return/Escape

**Used by Chassis:** Chassis 1.4 [#170](https://github.com/KenSuenobu/rust-pushrod/issues/170) Commands, menus, and shortcuts.

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Status:** done (#254), except its Showcase page, which comes with 1.2 (#253). `pushrod-extra-widgets/src/popover.rs`: `Popover::new(content)` (any `Box<dyn Widget>`, the `"content"` part), `.anchor`, `.modal`, `Popover::open` / `Popover::close` on the `WidgetCache`, `request_close` from content, `place` (below, then above, right, left, else clamped), a notch pointing at the anchor, `PopoverOpened` / `PopoverClosed { reason }` custom events with `on_open` / `on_close` (`PopoverCallbacks`), registered as `extra.popover`. Core additions: modal pop-ups (`WidgetCache::open_modal_popup`, `Ui::open_modal_popup`, `top_modal_popup`), keys to the focused widget inside the top pop-up, pop-ups close when their owner is hidden, and `PartsBuilder::add_boxed`. Tests: `pushrod-extra-widgets/tests/popover.rs`, `tests/register.rs`, `tests/popup.rs`. Docs: `pushrod-docs/docs/extra-widgets/popover.md`.

**Documentation.** `pushrod-docs/docs/extra-widgets/popover.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

## Epic 2: Buttons and value controls ([#247](https://github.com/KenSuenobu/rust-pushrod/issues/247))

Menu and split buttons, segmented control, stepper, dial, level indicator, tool palette, ruler, shortcut field, sparkline, pagination, rating.

**Problem.** Toolkits share a set of small controls beyond the standard button, slider, and spin box: a button that opens a menu, a row of linked choices, bare up/down arrows, a rotary dial, a level meter, a palette of tools, a ruler, and a field that records a key combination.

**Scope.** Each is one control with one job, built from standard widgets where possible and drawn flat.

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| 2.1 ([#258](https://github.com/KenSuenobu/rust-pushrod/issues/258)) | Menu button and split button | A button that opens a menu, and a button with a separate arrow part that opens one. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/menu_button.rs (new)`, `pushrod-docs` |
| 2.2 ([#50](https://github.com/KenSuenobu/rust-pushrod/issues/50)) | Segmented control | A row of joined buttons: pick one, or toggle several. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/segmented_control.rs (new)`, `pushrod-docs` |
| 2.3 ([#259](https://github.com/KenSuenobu/rust-pushrod/issues/259)) | Stepper (up and down arrows) | A pair of small up/down arrows that step a value, attachable to any field. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/stepper.rs (new)`, `pushrod-docs` |
| 2.4 ([#127](https://github.com/KenSuenobu/rust-pushrod/issues/127)) | Dial (rotary knob) | A round control turned by dragging, the wheel, or the keyboard, for values like volume, pan, or angle. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/dial.rs (new)`, `pushrod-docs` |
| 2.5 ([#54](https://github.com/KenSuenobu/rust-pushrod/issues/54)) | Level indicator (meter) | A bar showing a level against warning and critical thresholds, continuous or in discrete segments. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/level_indicator.rs (new)`, `pushrod-docs` |
| 2.6 ([#42](https://github.com/KenSuenobu/rust-pushrod/issues/42)) | Tool palette (grid of tool buttons) | A grid of icon buttons with one-of-many selection and optional drag out, for tools, swatches, or components. | `chassis`, `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/M`, `widget` | Y | Y | X1 | M | `pushrod-extra-widgets/src/tool_palette.rs (new)`, `pushrod-docs` |
| 2.7 ([#270](https://github.com/KenSuenobu/rust-pushrod/issues/270)) | Ruler | A horizontal or vertical scale in pixels, points, or units, with markers that can be dragged. | `extra-widgets`, `parallelizable`, `size/S`, `widget` | Y | N | X3 | S | `pushrod-extra-widgets/src/ruler.rs (new)`, `pushrod-docs` |
| 2.8 ([#271](https://github.com/KenSuenobu/rust-pushrod/issues/271)) | Shortcut field (key combination recorder) | A field that records the key combination pressed while it has focus. | `extra-widgets`, `parallelizable`, `size/S`, `widget` | Y | N | X3 | S | `pushrod-extra-widgets/src/shortcut_field.rs (new)`, `pushrod-docs` |
| 2.9 ([#302](https://github.com/KenSuenobu/rust-pushrod/issues/302)) | Drag value (numeric scrubber) | A compact number that changes as you drag it sideways, and becomes a text field when clicked. | `chassis`, `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X1 | S | `pushrod-extra-widgets/src/drag_value.rs (new)`, `pushrod-docs` |
| 2.10 ([#306](https://github.com/KenSuenobu/rust-pushrod/issues/306)) | Range slider (two thumbs) | A slider with two thumbs selecting a lower and an upper value. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/range_slider.rs (new)`, `pushrod-docs` |
| 2.11 ([#475](https://github.com/KenSuenobu/rust-pushrod/issues/475)) | Sparkline (word-sized trend line) | A tiny line or bar trend with no axes, sized for a table cell or a line of text. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/sparkline.rs (new)`, `pushrod-docs` |
| 2.12 ([#478](https://github.com/KenSuenobu/rust-pushrod/issues/478)) | Pagination (page navigator) | Previous and next, the first and last pages, neighbors of the current page, and gaps, with an optional rows-per-page field. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/pagination.rs (new)`, `pushrod-docs` |
| 2.13 ([#479](https://github.com/KenSuenobu/rust-pushrod/issues/479)) | Rating (stars) | Flat stars for entering or showing a rating. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/rating.rs (new)`, `pushrod-docs` |

### 2.1: Menu button and split button

*Issue [#258](https://github.com/KenSuenobu/rust-pushrod/issues/258)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/menu-button.md`](extra-widgets/menu-button.md)

**Problem Statement.** Some commands have variants (Save / Save As / Save Copy) or a list of related actions, and a plain button can only run one action.

**Solution / Scope.** `MenuButton { label, menu }` shows a down-arrow glyph and opens its menu (Pushrod 2.11) on click or Space. `SplitButton { label, action, menu }` has two parts divided by a line: the label part runs the default action; the arrow part opens the menu. Menu items are actions (Pushrod 9.5), so their shortcuts and enabled state come for free. Keyboard: Alt+Down opens the menu on either kind.

*Ideas from:* Qt QToolButton menu modes, GTK GtkMenuButton and libadwaita's split button, macOS pull-down buttons and NSComboButton, Win32 split buttons, the Mac OS 8 bevel button with a pop-up arrow. Names and behavior are Pushrod's own.

![xw-2.1-1.png](mockups/xw-2.1-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `Clicked { id }` | Split button's main part pressed | `on_click(id, ..)` |
| `MenuOpened { id }` | Menu shown | `on_menu_open(id, ..)` |
| (action) | Menu item chosen | the action's own callback |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Menu button opens its menu by click, Space, and Alt+Down
- Split button: main part runs the default action, arrow part opens the menu
- Menu items are actions with shortcuts and enabled state

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 2.3 [#29](https://github.com/KenSuenobu/rust-pushrod/issues/29) Button behaviors: default, cancel, toggle, activate-on-press, dismiss dialog, Pushrod 2.11 [#37](https://github.com/KenSuenobu/rust-pushrod/issues/37) Menu bar and drop-down menus (drawn by Pushrod), Pushrod 9.5 [#97](https://github.com/KenSuenobu/rust-pushrod/issues/97) Actions and keyboard shortcuts: shared commands for menus, toolbars, and buttons

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/menu-button.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

### 2.2: Segmented control

*Issue [#50](https://github.com/KenSuenobu/rust-pushrod/issues/50)* · *Extra widgets 2: everyday controls and pickers* · *moved from the standard widgets (issue #50 keeps its number)*

**Widget roadmap:** [`docs/extra-widgets/segmented-control.md`](extra-widgets/segmented-control.md)

**Problem Statement.** View switches (Day / Week / Month) and formatting toggles (Bold / Italic / Underline) read better as one joined control than as separate radio buttons or check boxes. Originally parked because radio groups cover the choice; as an extra widget it no longer adds weight to the standard set.

**Solution / Scope.** `SegmentedControl { segments, mode }`: segments share borders and are equal width (or sized to their labels). `mode` is `One` (radio semantics, Pushrod 2.5) or `Many` (each segment toggles). Selected segments are inverted. Segments can show text, an icon, or both, and can be disabled individually. Arrow keys move between segments; Space selects.

*Ideas from:* macOS NSSegmentedControl, GTK linked button boxes and GtkStackSwitcher, Qt exclusive QButtonGroup of tool buttons, Delphi TButtonGroup. Names and behavior are Pushrod's own.

![xw-2.2-1.png](mockups/xw-2.2-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `SelectionChanged { id, index }` | A segment selected (One) | `on_selection_change(id, ..)` |
| `Toggled { id, index, on }` | A segment toggled (Many) | `on_toggle(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- One and Many modes
- Per-segment disabled state, text, and icons
- Keyboard navigation and selection

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 2.3 [#29](https://github.com/KenSuenobu/rust-pushrod/issues/29) Button behaviors: default, cancel, toggle, activate-on-press, dismiss dialog, Pushrod 2.5 [#31](https://github.com/KenSuenobu/rust-pushrod/issues/31) Radio buttons and radio groups, Pushrod 1.17 [#104](https://github.com/KenSuenobu/rust-pushrod/issues/104) Per-state appearance: colors, border, and font for each visual state

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/segmented-control.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

### 2.3: Stepper (up and down arrows)

*Issue [#259](https://github.com/KenSuenobu/rust-pushrod/issues/259)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/stepper.md`](extra-widgets/stepper.md)

**Problem Statement.** The spin box joins a number field and arrows; sometimes the arrows belong next to something else (a time field's hours, a page number, a custom display).

**Solution / Scope.** `Stepper { min, max, step, value, wraps }`: two stacked glyph buttons (Pushrod 2.2). Click steps once; holding repeats after a delay (Pushrod 1.5). `buddy(widget_id)` keeps another widget's value in step through property bindings (Pushrod 9.6). Disabled arrows show when the value is at its limit (unless it wraps).

*Ideas from:* macOS NSStepper, the Mac OS 8 little arrows control, Win32 up-down control, Delphi TUpDown. Names and behavior are Pushrod's own.

![xw-2.3-1.png](mockups/xw-2.3-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `ValueChanged { id, value }` | Each step, including repeats | `on_value_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Click steps; holding repeats with a delay
- Limits disable the matching arrow unless wrapping
- Buddy binding keeps another widget in step

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 2.2 [#28](https://github.com/KenSuenobu/rust-pushrod/issues/28) Glyph button (small single-character button), Pushrod 1.5 [#21](https://github.com/KenSuenobu/rust-pushrod/issues/21) Timers and idle callbacks, Pushrod 9.4 [#96](https://github.com/KenSuenobu/rust-pushrod/issues/96) Reusable input controllers: click, drag, scroll, hover, long-press, key, Pushrod 9.6 [#98](https://github.com/KenSuenobu/rust-pushrod/issues/98) Property bindings: keep two properties in sync

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/stepper.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

### 2.4: Dial (rotary knob)

*Issue [#127](https://github.com/KenSuenobu/rust-pushrod/issues/127)* · *Extra widgets 2: everyday controls and pickers* · *moved from the standard widgets (issue #127 keeps its number)*

**Widget roadmap:** [`docs/extra-widgets/dial.md`](extra-widgets/dial.md)

**Problem Statement.** Some values are naturally rotary (volume, pan, gain, angle), and a dial takes less space than a slider. Moved here from the standard set because its round drawing and angle math go beyond the standard widgets' simple shapes.

**Solution / Scope.** `Dial { min, max, value, step, wrapping, notches }`: a circle with an indicator line and optional notch marks around the rim; drag vertically or around the center to turn; the mouse wheel and arrow keys step; Page Up/Down page. `wrapping` lets the value roll over (angles). Optional value text below. Outline drawing mode defers dependent work to release (Pushrod 10.1).

*Ideas from:* Qt QDial, MUI Knob, macOS circular NSSlider, and audio software. Names and behavior are Pushrod's own.

![xw-2.4-1.png](mockups/xw-2.4-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `ValueChanged { id, value }` | While turning | `on_value_change(id, ..)` |
| `EditingFinished { id }` | Drag released | `on_editing_finished(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Drag, wheel, and keys change the value within range
- Wrapping mode for angles
- Notches and optional value text

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 1.6 [#22](https://github.com/KenSuenobu/rust-pushrod/issues/22) Callback registry for every widget event, Pushrod 9.4 [#96](https://github.com/KenSuenobu/rust-pushrod/issues/96) Reusable input controllers: click, drag, scroll, hover, long-press, key

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/dial.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

### 2.5: Level indicator (meter)

*Issue [#54](https://github.com/KenSuenobu/rust-pushrod/issues/54)* · *Extra widgets 2: everyday controls and pickers* · *moved from the standard widgets (issue #54 keeps its number)*

**Widget roadmap:** [`docs/extra-widgets/level-indicator.md`](extra-widgets/level-indicator.md)

**Problem Statement.** Disk usage, battery, signal strength, and password strength are levels, not progress: they don't move toward done, and they need warning and critical marks. Originally parked because the progress bar can approximate it; as an extra widget it can do the job properly.

**Solution / Scope.** `LevelIndicator { min, max, value, warning, critical, style }`: `Continuous` (a filled bar) or `Discrete(n)` (n separate segments). The fill pattern changes past the warning and critical values (solid, then hatched, then dithered) so it reads without color, with optional colors from per-state appearance (Pushrod 1.17). Optional text inside or beside ("62 GB of 100 GB"). Display only by default; `editable(true)` lets a click or arrow keys set the value.

*Ideas from:* macOS NSLevelIndicator, GTK GtkLevelBar, KDE KCapacityBar, AmigaOS fuelgauge.gadget, MUI Levelmeter. Names and behavior are Pushrod's own.

![xw-2.5-1.png](mockups/xw-2.5-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `ValueChanged { id, value }` | Value set by the user (editable only) | `on_value_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Continuous and discrete styles
- Warning and critical thresholds visible without color
- Optional text and editable mode

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 1.1 [#19](https://github.com/KenSuenobu/rust-pushrod/issues/19) Widget behavior flags and visual states, Pushrod 1.17 [#104](https://github.com/KenSuenobu/rust-pushrod/issues/104) Per-state appearance: colors, border, and font for each visual state, Pushrod 9.4 [#96](https://github.com/KenSuenobu/rust-pushrod/issues/96) Reusable input controllers: click, drag, scroll, hover, long-press, key

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/level-indicator.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

### 2.6: Tool palette (grid of tool buttons)

*Issue [#42](https://github.com/KenSuenobu/rust-pushrod/issues/42)* · *Extra widgets 1: crate and Chassis widgets* · *moved from the standard widgets (issue #42 keeps its number)*

**Widget roadmap:** [`docs/extra-widgets/tool-palette.md`](extra-widgets/tool-palette.md)

**Problem Statement.** Drawing tools, color swatches, and Chassis's widget palette are the same thing: a compact grid of small picture buttons, one selected at a time, with names shown as tooltips. The parked "matrix of cells" issue asked for this.

**Solution / Scope.** `ToolPalette { items, layout, cell_size, mode }`: items are image buttons (Pushrod 2.21) with a name and optional group header rows. `layout` is `Grid { columns }` (icons only, names as tooltips, Pushrod 2.13) or `List` (one item per row: icon and name, as in Chassis's widget palette). Modes: `Select` (one selected item, inverted, like a tool box), `Click` (each click runs an action), or `Drag` (items can be dragged out with drag and drop, Pushrod 9.8, as Chassis's widget palette does). Arrow keys move, Space or Return activates. The grid reflows with the palette's width; a filter field (4.10) can narrow the items.

*Ideas from:* Delphi's component palette, AmigaOS palette.gadget and ReAction speedbar, NeXTSTEP NSMatrix, paint-program tool boxes (GEM paint programs, MacPaint), Win32 toolbars in check-group mode. Names and behavior are Pushrod's own.

![xw-2.6-1.png](mockups/xw-2.6-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `SelectionChanged { id, index }` | Item selected (Select mode) | `on_selection_change(id, ..)` |
| `Activated { id, index }` | Item clicked (Click mode) | `on_activate(id, ..)` |
| `DragStarted { id, index }` | Item dragged out (Drag mode) | `on_drag_start(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Select, Click, and Drag modes
- Grid and List layouts, group header rows, and tooltips
- Grid reflows with width; keyboard navigation

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 2.21 [#125](https://github.com/KenSuenobu/rust-pushrod/issues/125) Image button, Pushrod 2.13 [#77](https://github.com/KenSuenobu/rust-pushrod/issues/77) Tooltips, Pushrod 5.10 [#121](https://github.com/KenSuenobu/rust-pushrod/issues/121) Flow layout (wrapping rows), Pushrod 9.8 [#100](https://github.com/KenSuenobu/rust-pushrod/issues/100) Drag and drop within the application

**Used by Chassis:** Chassis 3.2 [#179](https://github.com/KenSuenobu/rust-pushrod/issues/179) Widget palette.

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/tool-palette.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#42). `pushrod-extra-widgets/src/tool_palette.rs`: `ToolPalette::new()` with `.layout(ToolLayout::Grid { columns } | List)`, `.mode(ToolMode::Select | Click | Drag)`, `.cell_size`, `.item(ToolItem::new(name, image) | ToolItem::text(name, glyph))`, and `.group(name)` header rows; drawn by the palette (no parts), the grid reflowing to as many columns as fit; names as tooltips in a grid; arrow keys move the focus outline, Space or Return activates; `set_filter` narrows the items (and hides empty groups); `ToolSelectionChanged` / `ToolActivated` / `ToolDragStarted { id, index }` custom events plus the standard `SelectionChanged` and `Activated`; `ToolPaletteCallbacks::on_tool_selected`, `on_tool_activated`, `on_drag_start`; Drag mode registers the palette as a drag source carrying a `ToolDrag` payload, with a dotted `ToolDragImage` following the pointer; registered as `extra.tool_palette` (`layout`, `columns`, `cell_size`, `mode`). Showcase: the Tool Palette page in `pushrod-extra-showcase`, with icons in `assets/tool-palette/` (drawn by `scripts/generate_tool_icons.py`). Tests: `pushrod-extra-widgets/tests/tool_palette.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/tool-palette.md`.

### 2.7: Ruler

*Issue [#270](https://github.com/KenSuenobu/rust-pushrod/issues/270)* · *Extra widgets 3: specialized views and assistants*

**Widget roadmap:** [`docs/extra-widgets/ruler.md`](extra-widgets/ruler.md)

**Problem Statement.** Layout tools, image editors, and text editors show a ruler along the edge of their work area, with the pointer's position and draggable markers (margins, tab stops, guides).

**Solution / Scope.** `Ruler { orientation, unit, origin, scale }`: major and minor ticks with labels at major ticks; `unit` is pixels, points, millimeters, or inches; follows a container's scroll offset and zoom when attached to it. A thin line tracks the pointer position over the attached view. `markers` are small triangles that can be dragged along the ruler.

*Ideas from:* macOS NSRulerView, KDE KRuler, MUI Scale, word-processor and layout-program rulers. Names and behavior are Pushrod's own.

![xw-2.7-1.png](mockups/xw-2.7-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `MarkerMoved { id, index, position }` | A marker dragged | `on_marker_move(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Units, origin, and zoom
- Follows an attached container's scroll
- Pointer tracking line and draggable markers

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 2.10 [#36](https://github.com/KenSuenobu/rust-pushrod/issues/36) Custom paint widget (closure-drawn), Pushrod 5.3 [#58](https://github.com/KenSuenobu/rust-pushrod/issues/58) Container: a scrollable viewport onto fixed-size content, Pushrod 9.4 [#96](https://github.com/KenSuenobu/rust-pushrod/issues/96) Reusable input controllers: click, drag, scroll, hover, long-press, key

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/ruler.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#270). `pushrod-extra-widgets/src/ruler.rs`: `Ruler::new(RulerOrientation)` with `.unit`, `.zero`, `.scale`, `.markers`, `.view`, `.at`, and `.size`; `engine.install_rulers()` makes rulers follow a `Container` or `CanvasView`; posts `MarkerMoved` (`on_marker_move`); registered as `extra.ruler`. Showcase: the Ruler page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/ruler.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/ruler.md`.

### 2.8: Shortcut field (key combination recorder)

*Issue [#271](https://github.com/KenSuenobu/rust-pushrod/issues/271)* · *Extra widgets 3: specialized views and assistants*

**Widget roadmap:** [`docs/extra-widgets/shortcut-field.md`](extra-widgets/shortcut-field.md)

**Problem Statement.** Letting users change keyboard shortcuts needs a field that captures a key combination instead of typing text, and warns when the combination is already taken.

**Solution / Scope.** `ShortcutField { value: Option<KeyCombo> }`: click or focus to start recording ("Press keys…"); the next combination with at least one non-modifier key is shown as text ("Ctrl+Shift+S"). Escape cancels, Backspace clears. A `conflicts` closure can reject a combination already used by another action (Pushrod 9.5), shown inline.

*Ideas from:* Qt QKeySequenceEdit, KDE KKeySequenceWidget, Win32 hotkey control, Delphi THotKey. Names and behavior are Pushrod's own.

![xw-2.8-1.png](mockups/xw-2.8-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `ShortcutChanged { id, combo }` | A combination recorded or cleared | `on_shortcut_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Records combinations with modifiers
- Escape cancels, Backspace clears
- Conflicts reported inline

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 2.6 [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) Text field: single-line entry with input masks, validation, and numeric mode, Pushrod 9.5 [#97](https://github.com/KenSuenobu/rust-pushrod/issues/97) Actions and keyboard shortcuts: shared commands for menus, toolbars, and buttons, Pushrod 1.4 [#20](https://github.com/KenSuenobu/rust-pushrod/issues/20) Keyboard focus, Tab order, and Return/Escape

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/shortcut-field.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#271). `pushrod-extra-widgets/src/shortcut_field.rs`: `ShortcutField::new()` with `.value`, `.conflicts`, `.at`, and `.size`; the value is the core's `Shortcut`; posts `ShortcutChanged` (`on_shortcut_change`); registered as `extra.shortcut_field`. Core: `Widget::captures_shortcuts`. Showcase: the Shortcut Field page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/shortcut_field.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/shortcut-field.md`.

### 2.9: Drag value (numeric scrubber)

*Issue [#302](https://github.com/KenSuenobu/rust-pushrod/issues/302)* · *Extra widgets 1: crate and Chassis widgets*

**Widget roadmap:** [`docs/extra-widgets/drag-value.md`](extra-widgets/drag-value.md)

**Problem Statement.** Inspectors are full of numbers (X, Y, width, height, spacing). A spin box per number is wide and slow; tool applications let you drag the number itself.

**Solution / Scope.** `DragValue { value, min, max, speed, decimals, prefix, suffix }`: shows the value as text in a flat box ("X 120", "50 %"). Dragging left or right changes it by `speed` per pixel (Shift for fine steps, Ctrl for coarse); the pointer becomes a horizontal-resize cursor (Pushrod 9.9). A click without dragging, or Return when focused, turns it into a text field for typing (with arithmetic when Pushrod 4.12 is available); Escape restores the old value. Arrow keys step. Outline drawing mode defers dependent work to release (Pushrod 10.1).

*Ideas from:* egui's DragValue, Dear ImGui's drag fields, numeric fields in Blender, Figma, Unity, and Godot inspectors. Names and behavior are Pushrod's own.

![xw-2.9-1.png](mockups/xw-2.9-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `ValueChanged { id, value }` | While dragging, stepping, or on commit | `on_value_change(id, ..)` |
| `EditingFinished { id }` | Drag released or typing committed | `on_editing_finished(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Drag changes the value with fine and coarse modifiers
- Click to type; Escape cancels
- Range, decimals, prefix, and suffix

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 2.6 [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) Text field: single-line entry with input masks, validation, and numeric mode, Pushrod 9.4 [#96](https://github.com/KenSuenobu/rust-pushrod/issues/96) Reusable input controllers: click, drag, scroll, hover, long-press, key, Pushrod 9.9 [#101](https://github.com/KenSuenobu/rust-pushrod/issues/101) Pointer cursor per widget

**Used by Chassis:** Chassis 4.3 [#188](https://github.com/KenSuenobu/rust-pushrod/issues/188) Typed property editors.

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/drag-value.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#302). `pushrod-extra-widgets/src/drag_value.rs`: `DragValue::new(value)` with `.range`, `.speed`, `.decimals`, `.prefix`, `.suffix`, `.at`, and `.size`; drag (Shift fine, Ctrl coarse), click or Return to type with arithmetic (`evaluate`), Escape cancels, arrow keys step; horizontal-resize pointer; `ValueChanged` deferred to release in outline mode; emits the core's `ValueChanged` and `EditingFinished`; registered as `extra.drag_value` (`value`, `min`, `max`, `speed`, `decimals`, `prefix`, `suffix`). Showcase: the Drag Value page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/drag_value.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/drag-value.md`.

### 2.10: Range slider (two thumbs)

*Issue [#306](https://github.com/KenSuenobu/rust-pushrod/issues/306)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/range-slider.md`](extra-widgets/range-slider.md)

**Problem Statement.** Filters such as price from/to, a year span, or a trim range need two bounds on one scale; two separate sliders don't show the span.

**Solution / Scope.** `RangeSlider { min, max, low, high, step, min_gap }` builds on the slider (Pushrod 3.2): two thumbs on one track with the span between them filled. Drag a thumb (they can't cross; `min_gap` keeps them apart), or drag the filled span to move both. Tab moves between thumbs; arrow keys step the focused one. Optional ticks and value labels as on the slider.

*Ideas from:* Qt Quick's RangeSlider, Flutter's RangeSlider, Material and Ant Design sliders in range mode. Names and behavior are Pushrod's own.

![xw-2.10-1.png](mockups/xw-2.10-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `RangeChanged { id, low, high }` | While dragging or stepping | `on_range_change(id, ..)` |
| `EditingFinished { id }` | Drag released | `on_editing_finished(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Two thumbs that cannot cross
- Dragging the span moves both
- Keyboard control of each thumb

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 3.2 [#40](https://github.com/KenSuenobu/rust-pushrod/issues/40) Slider, Pushrod 9.4 [#96](https://github.com/KenSuenobu/rust-pushrod/issues/96) Reusable input controllers: click, drag, scroll, hover, long-press, key

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/range-slider.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#306). `pushrod-extra-widgets/src/range_slider.rs`: `RangeSlider::new(min, max)` with `.values`, `.step`, `.min_gap`, `.ticks`, `.show_value`, `.at`, and `.size`; drag a thumb or the span, Tab between thumbs, arrow, page, Home and End keys; posts `RangeChanged` (`on_range_change`) and emits `EditingFinished`; registered as `extra.range_slider`. Showcase: the Range Slider page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/range_slider.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/range-slider.md`.

### 2.11: Sparkline (word-sized trend line)

*Issue [#475](https://github.com/KenSuenobu/rust-pushrod/issues/475)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/sparkline.md`](extra-widgets/sparkline.md)

**Problem Statement.** A table of figures hides trends; a full chart per row is too big.

**Solution / Scope.** `Sparkline { values }`: a tiny line (or bars) with no axes, sized to fit a table cell or a line of text; the last point marked; optional min and max markers and a reference line. Usable as a cell renderer in table views and data grids. Its accessibility description gives the first, last, min, and max values.

*Ideas from:* Edward Tufte's sparklines, Excel sparklines. Names and behavior are Pushrod's own.

![xw-2.11-1.png](mockups/xw-2.11-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| (none) | Display only: no events of its own | (none) |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Draws at row height as in the mockup
- Works as a table cell renderer
- Bars mode and min/max markers
- Screen readers get first, last, min, and max

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252))

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/sparkline.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#475). `pushrod-extra-widgets/src/sparkline.rs`: `Sparkline::new(values)` with `.bars`, `.min_max`, `.reference`, `.range`, `.at`, and `.size`; `Sparkline::cell_painter()` for the new `TableView::cell_painter`; no events; registered as `extra.sparkline`. Showcase: the Sparkline page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/sparkline.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/sparkline.md`.

### 2.12: Pagination (page navigator)

*Issue [#478](https://github.com/KenSuenobu/rust-pushrod/issues/478)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/pagination.md`](extra-widgets/pagination.md)

**Problem Statement.** Long result sets shown a page at a time (database queries, search results) need a standard page navigator.

**Solution / Scope.** `Pagination { page, pages }`: previous and next buttons, the first and last pages, neighbors of the current page, and gaps shown as …; an optional rows-per-page field. Arrows move between page buttons; Home and End jump to the ends. Works with the data grid (4.4).

*Ideas from:* Web and data-table pagination controls. Names and behavior are Pushrod's own.

![xw-2.12-1.png](mockups/xw-2.12-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `PageChanged { id, page }` | A page is chosen | `on_page_change(id, ..)` |
| `PageSizeChanged { id, rows }` | Rows per page changed | `on_page_size_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- The right page numbers at the start, middle, and end
- Keyboard navigation
- Rows-per-page events
- Works with the data grid

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252))

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/pagination.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#478). `pushrod-extra-widgets/src/pagination.rs`: `Pagination::new(pages)` with `.page`, `.rows_per_page`, `.at`, and `.size`; `PageChanged` and `PageSizeChanged`, received with `PaginationCallbacks`; registered as `extra.pagination`. The data grid (4.4) doesn't exist yet: the pagination works with any table through its events, and the Showcase pages a table view. Showcase: the Pagination page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/pagination.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/pagination.md`.

### 2.13: Rating (stars)

*Issue [#479](https://github.com/KenSuenobu/rust-pushrod/issues/479)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/rating.md`](extra-widgets/rating.md)

**Problem Statement.** Ratings are a common input and display in catalogs, reviews, and media libraries.

**Solution / Scope.** `Rating { value, max }` drawn as flat stars (filled or outlined); hover previews a value, click sets it, arrow keys change it with focus; a read-only mode for display; optional half steps. Screen readers hear "4 of 5".

*Ideas from:* Media library and review ratings across platforms. Names and behavior are Pushrod's own.

![xw-2.13-1.png](mockups/xw-2.13-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `RatingChanged { id, value }` | Click or arrow key | `on_rating_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Draws as in the mockup
- Hover previews; click and arrows set
- Read-only mode
- Accessible value

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252))

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/rating.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#479). `pushrod-extra-widgets/src/rating.rs`: `Rating::new(max)` with `.value`, `.half_steps`, `.read_only`, and `.at`; `RatingChanged`, received with `RatingCallbacks`; registered as `extra.rating`. Showcase: the Rating page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/rating.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/rating.md`.

## Epic 3: Pickers and special fields ([#248](https://github.com/KenSuenobu/rust-pushrod/issues/248))

Calendar, date and time pickers, color and font choosers, path field, image well, new-password, character picker.

**Problem.** Choosing a date, a time, a color, a font, a file, an image, a new password, or a special character is common to almost every toolkit, and each is too large to live in the standard set.

**Scope.** Fields that open a popover or a dialog, plus the standalone views they use (calendar, color picker, font chooser), so applications can embed either.

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| 3.1 ([#260](https://github.com/KenSuenobu/rust-pushrod/issues/260)) | Calendar (month view) | A month grid for choosing a day or a range of days, usable on its own or in the date picker. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/M`, `widget` | Y | Y | X2 | M | `pushrod-extra-widgets/src/calendar.rs (new)`, `pushrod-docs` |
| 3.2 ([#91](https://github.com/KenSuenobu/rust-pushrod/issues/91)) | Date picker | A date field with a drop-down month calendar. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/date_picker.rs (new)`, `pushrod-docs` |
| 3.3 ([#261](https://github.com/KenSuenobu/rust-pushrod/issues/261)) | Time field and date-time field | A time entry with steppable parts, and a combined date-and-time field. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/time_field.rs (new)`, `pushrod-docs` |
| 3.4 ([#46](https://github.com/KenSuenobu/rust-pushrod/issues/46)) | Color well and color picker | A swatch button that opens a color picker with swatches, sliders, and a hex field. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/M`, `widget` | Y | Y | X2 | M | `pushrod-extra-widgets/src/color_picker.rs (new)`, `pushrod-docs` |
| 3.5 ([#129](https://github.com/KenSuenobu/rust-pushrod/issues/129)) | Font chooser | A font button that opens a chooser with family, style, size, and a preview. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/M`, `widget` | Y | Y | X2 | M | `pushrod-extra-widgets/src/font_chooser.rs (new)`, `pushrod-docs` |
| 3.6 ([#262](https://github.com/KenSuenobu/rust-pushrod/issues/262)) | Path field (file or folder with Browse) | A text field for a file or folder path, with a Browse button and drop support. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/path_field.rs (new)`, `pushrod-docs` |
| 3.7 ([#272](https://github.com/KenSuenobu/rust-pushrod/issues/272)) | Image well | A framed area that shows an image and accepts a new one by drop, paste, or Choose. | `extra-widgets`, `parallelizable`, `size/S`, `widget` | Y | N | X3 | S | `pushrod-extra-widgets/src/image_well.rs (new)`, `pushrod-docs` |
| 3.8 ([#273](https://github.com/KenSuenobu/rust-pushrod/issues/273)) | New password (enter, confirm, strength) | Two password fields with a strength meter and a match check. | `extra-widgets`, `parallelizable`, `size/S`, `widget` | Y | N | X3 | S | `pushrod-extra-widgets/src/new_password.rs (new)`, `pushrod-docs` |
| 3.9 ([#274](https://github.com/KenSuenobu/rust-pushrod/issues/274)) | Character picker | A searchable grid of characters by block, with a preview and code point. | `extra-widgets`, `parallelizable`, `size/M`, `widget` | Y | N | X3 | M | `pushrod-extra-widgets/src/character_picker.rs (new)`, `pushrod-docs` |
| 3.10 ([#307](https://github.com/KenSuenobu/rust-pushrod/issues/307)) | Token field (tags in a field) | A text field whose entries become removable tokens, with optional suggestions. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/M`, `widget` | Y | Y | X2 | M | `pushrod-extra-widgets/src/token_field.rs (new)`, `pushrod-docs` |

### 3.1: Calendar (month view)

*Issue [#260](https://github.com/KenSuenobu/rust-pushrod/issues/260)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/calendar.md`](extra-widgets/calendar.md)

**Problem Statement.** Scheduling and booking screens show a month calendar in the window, not only behind a date field. Splitting it out of the date picker lets both use it.

**Solution / Scope.** `Calendar { month, selection, mode, first_weekday, min, max }`: a month title with previous/next glyph buttons, weekday headings, and a 6 x 7 day grid. Today is outlined; the selection is inverted. `mode` is `Single` or `Range` (click a start, then shift-click or click an end). Days outside `min`/`max` are dithered. Arrow keys move by day, Page Up/Down by month; marked days (`marks`) get a dot under the number.

*Ideas from:* GTK GtkCalendar, Qt QCalendarWidget, KDE KDatePicker, AmigaOS datebrowser.gadget, macOS graphical NSDatePicker, Win32 month calendar control. Names and behavior are Pushrod's own.

![xw-3.1-1.png](mockups/xw-3.1-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `SelectionChanged { id, date }` | Day or range chosen | `on_selection_change(id, ..)` |
| `MonthChanged { id, month }` | Month changed | `on_month_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Single and range selection
- Min/max limits and marked days
- Keyboard navigation by day and month

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 2.2 [#28](https://github.com/KenSuenobu/rust-pushrod/issues/28) Glyph button (small single-character button), Pushrod 9.4 [#96](https://github.com/KenSuenobu/rust-pushrod/issues/96) Reusable input controllers: click, drag, scroll, hover, long-press, key, Pushrod 1.4 [#20](https://github.com/KenSuenobu/rust-pushrod/issues/20) Keyboard focus, Tab order, and Return/Escape

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/calendar.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#260). `pushrod-extra-widgets/src/calendar.rs`: `Calendar::new()` with `.date`, `.range`, `.mode`, `.month`, `.first_weekday`, `.min`, `.max`, `.marks`, `.today`, `.at`, and `.size`, and the `Date` type it uses; click or Shift+click a day, the previous and next buttons, arrow, page and Space keys; posts `DateSelected` (`on_date_select`) and `MonthChanged` (`on_month_change`) and emits `SelectionChanged`; registered as `extra.calendar`. Showcase: the Calendar page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/calendar.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/calendar.md`.

### 3.2: Date picker

*Issue [#91](https://github.com/KenSuenobu/rust-pushrod/issues/91)* · *Extra widgets 2: everyday controls and pickers* · *moved from the standard widgets (issue #91 keeps its number)*

**Widget roadmap:** [`docs/extra-widgets/date-picker.md`](extra-widgets/date-picker.md)

**Problem Statement.** Typing dates is error-prone and formats differ; a calendar makes the choice clear. Moved here from the standard set because it is a compound of a field, a popover, and a calendar.

**Solution / Scope.** `DatePicker { value, format, min, max }`: a masked text field (Pushrod 2.6) plus a glyph button that opens a popover (1.3) holding a calendar (3.1). Typing a valid date updates the calendar; choosing a day fills the field and closes the popover. Up/Down in the field step the part under the caret (day, month, year).

*Ideas from:* Qt QDateEdit, KDE KDateComboBox, Win32 date and time picker, GTK date entries, the Mac OS 8 clock control. Names and behavior are Pushrod's own.

![xw-3.2-1.png](mockups/xw-3.2-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `ValueChanged { id, date }` | A valid date typed or chosen | `on_value_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Typed and chosen dates stay in step
- Min/max enforced
- Up/Down steps the date part under the caret

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.3 ([#254](https://github.com/KenSuenobu/rust-pushrod/issues/254)), 3.1 ([#260](https://github.com/KenSuenobu/rust-pushrod/issues/260)); Pushrod: Pushrod 2.6 [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) Text field: single-line entry with input masks, validation, and numeric mode, Pushrod 2.2 [#28](https://github.com/KenSuenobu/rust-pushrod/issues/28) Glyph button (small single-character button)

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/date-picker.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#91). `pushrod-extra-widgets/src/date_picker.rs`: `DatePicker::new()` with `.value`, `.format`, `.min`, `.max`, `.today`, `.at`, and `.size`; emits `ValueChanged` and posts `DateChanged` (`on_date_change`); registered as `extra.date_picker`; `TextField::select` added to the core. Showcase: the Date Picker page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/date_picker.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/date-picker.md`.

### 3.3: Time field and date-time field

*Issue [#261](https://github.com/KenSuenobu/rust-pushrod/issues/261)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/time-field.md`](extra-widgets/time-field.md)

**Problem Statement.** Times (hours, minutes, seconds, AM/PM) are best entered part by part with arrows, and many forms need a date and a time together.

**Solution / Scope.** `TimeField { value, format, step }`: the field shows `hh:mm[:ss] [AM/PM]`; clicking a part selects it, Up/Down or the attached stepper (2.3) changes it, digits type it, Tab or the separator key moves to the next part. `DateTimeField` joins a date picker (3.2) and a time field in one row with one value.

*Ideas from:* Qt QTimeEdit and QDateTimeEdit, KDE KTimeComboBox and KDateTimeEdit, macOS textual NSDatePicker, the Mac OS 8 clock control, Delphi TTimePicker. Names and behavior are Pushrod's own.

![xw-3.3-1.png](mockups/xw-3.3-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `ValueChanged { id, value }` | Any part changed | `on_value_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Part-by-part editing with keys and stepper
- 12- and 24-hour formats
- Date-time field keeps one combined value

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 2.3 ([#259](https://github.com/KenSuenobu/rust-pushrod/issues/259)), 3.2 ([#91](https://github.com/KenSuenobu/rust-pushrod/issues/91)); Pushrod: Pushrod 2.6 [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) Text field: single-line entry with input masks, validation, and numeric mode

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/time-field.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#261). `pushrod-extra-widgets/src/time_field.rs`: `TimeField` with `.value`, `.format`, `.seconds`, `.step`, `.at`, and `.size`, and `DateTimeField` with `.value`, `.date_format`, `.format`, `.seconds`, `.step`, and `.at`; both emit `ValueChanged`; registered as `extra.time_field` and `extra.date_time_field`. A composite's own `ValueChanged` from `sync_parts` now reaches the composite that owns it. Showcase: the Time Field page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/time_field.rs`, `tests/register.rs`, `tests/composite.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/time-field.md`.

### 3.4: Color well and color picker

*Issue [#46](https://github.com/KenSuenobu/rust-pushrod/issues/46)* · *Extra widgets 2: everyday controls and pickers* · *moved from the standard widgets (issue #46 keeps its number)*

**Widget roadmap:** [`docs/extra-widgets/color-picker.md`](extra-widgets/color-picker.md)

**Problem Statement.** Drawing programs, themes, and Chassis's color properties need a way to pick a color. Originally parked as rarely needed in dialogs; it belongs in the extra widgets.

**Solution / Scope.** `ColorWell { color }` is a button filled with its color. Clicking opens a popover (1.3) with a `ColorPicker`: a tool palette (2.6) of swatches (standard plus recently used), red/green/blue (or hue/saturation/value) sliders with numeric fields, a hex field, and a before/after preview. `ColorPicker` can also be placed in a window directly. Colors can be dragged from a well onto another well (Pushrod 9.8).

*Ideas from:* macOS NSColorWell and the color panel, GTK GtkColorButton and GtkColorChooser, Qt QColorDialog, KDE KColorButton, AmigaOS colorwheel.gadget and getcolor.gadget, Motif XmColorSelector. Names and behavior are Pushrod's own.

![xw-3.4-1.png](mockups/xw-3.4-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `ColorChanged { id, color }` | Color chosen or edited | `on_color_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Swatches, recent colors, RGB and HSV sliders, hex field
- Popover and inline use
- Drag a color between wells

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.3 ([#254](https://github.com/KenSuenobu/rust-pushrod/issues/254)), 2.6 ([#42](https://github.com/KenSuenobu/rust-pushrod/issues/42)); Pushrod: Pushrod 3.2 [#40](https://github.com/KenSuenobu/rust-pushrod/issues/40) Slider, Pushrod 2.6 [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) Text field: single-line entry with input masks, validation, and numeric mode, Pushrod 9.8 [#100](https://github.com/KenSuenobu/rust-pushrod/issues/100) Drag and drop within the application

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/color-picker.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#46). `pushrod-extra-widgets/src/color_picker.rs`: `ColorWell` with `.at`, `.size`, and `.model`, and `ColorPicker` with `.at`, `.model`, and `.recent`; both have `set_value` and `get_value`, and emit `ColorChanged { id, color }` and `ValueChanged`; registered as `extra.color_well` and `extra.color_picker`. `ToolItem::color` gives the tool palette color swatches. Showcase: the Color Picker page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/color_picker.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/color-picker.md`.

### 3.5: Font chooser

*Issue [#129](https://github.com/KenSuenobu/rust-pushrod/issues/129)* · *Extra widgets 2: everyday controls and pickers* · *moved from the standard widgets (issue #129 keeps its number)*

**Widget roadmap:** [`docs/extra-widgets/font-chooser.md`](extra-widgets/font-chooser.md)

**Problem Statement.** Editors and settings screens let users pick a font. Originally parked because most applications don't; it belongs in the extra widgets.

**Solution / Scope.** `FontButton { font }` shows the font's name in that font. Clicking opens a popover (1.3) with a `FontChooser`: a filter field, a family list (each name in its own face), a style list, a size field with common sizes, and an editable preview line. Families come from Pushrod's font registry (Pushrod 1.24). `FontChooser` can be used in a window or a modal dialog directly.

*Ideas from:* GTK GtkFontButton and GtkFontChooser, Qt QFontDialog and QFontComboBox, KDE KFontRequester and KFontChooser, AmigaOS getfont.gadget, GEM's font selector (fnts), Motif XmFontSelector. Names and behavior are Pushrod's own.

![xw-3.5-1.png](mockups/xw-3.5-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `FontChanged { id, font }` | Family, style, or size chosen | `on_font_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Family, style, and size lists with filtering
- Preview text editable
- Popover and dialog use

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.3 ([#254](https://github.com/KenSuenobu/rust-pushrod/issues/254)); Pushrod: Pushrod 4.5 [#52](https://github.com/KenSuenobu/rust-pushrod/issues/52) List view, Pushrod 1.24 [#137](https://github.com/KenSuenobu/rust-pushrod/issues/137) Fonts: shared font handles and a built-in default font, Pushrod 2.6 [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) Text field: single-line entry with input masks, validation, and numeric mode, Pushrod 6.7 [#66](https://github.com/KenSuenobu/rust-pushrod/issues/66) Modal dialogs: run a form until a dismissing control is chosen

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/font-chooser.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#129). `pushrod-extra-widgets/src/font_chooser.rs`: `FontButton` with `.fonts`, `.at`, `.size`, and `chooser()`, and `FontChooser` with `.fonts` and `.at`; both have `set_fonts`, `set_value`, and `get_value`, and emit `FontChanged { id, font }` and `ValueChanged`; registered as `extra.font_button` and `extra.font_chooser`. Showcase: the Font Chooser page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/font_chooser.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/font-chooser.md`.

### 3.6: Path field (file or folder with Browse)

*Issue [#262](https://github.com/KenSuenobu/rust-pushrod/issues/262)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/path-field.md`](extra-widgets/path-field.md)

**Problem Statement.** Settings and import screens often ask for a path. A bare text field invites typos; a bare button hides the path. Every toolkit above joins the two.

**Solution / Scope.** `PathField { path, kind, filters }`: a text field plus a "…" button that opens the file chooser (Pushrod 2.12) in Open, Save, or Folder mode starting at the current path. Files can be dropped onto the field (Pushrod 9.8). Optional completion of path segments as you type, and an error mark when `must_exist` is set and the path is missing.

*Ideas from:* KDE KUrlRequester, AmigaOS getfile.gadget and MUI Popasl, GTK file chooser buttons, Delphi TButtonedEdit. Names and behavior are Pushrod's own.

![xw-3.6-1.png](mockups/xw-3.6-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `PathChanged { id, path }` | Path typed, browsed, or dropped | `on_path_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Browse opens the chooser at the current path
- Typed, browsed, and dropped paths
- Missing-path mark when required

**Status:** done (#262). `pushrod-extra-widgets/src/path_field.rs`: `PathField` with `.kind`, `.path`, `.filters`, `.must_exist`, `.completion`, `.at`, and `.size`, plus `set_path`, `get_path`, and `is_missing`; emits `PathChanged { id, path }` and `ValueChanged`; registered as `extra.path_field`. `FileChooserMode::Folder` adds the folder chooser. Showcase: the Path Field page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/path_field.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/path-field.md`.

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 2.6 [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) Text field: single-line entry with input masks, validation, and numeric mode, Pushrod 2.12 [#38](https://github.com/KenSuenobu/rust-pushrod/issues/38) File chooser dialog (drawn by Pushrod), Pushrod 9.8 [#100](https://github.com/KenSuenobu/rust-pushrod/issues/100) Drag and drop within the application

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/path-field.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

### 3.7: Image well

*Issue [#272](https://github.com/KenSuenobu/rust-pushrod/issues/272)* · *Extra widgets 3: specialized views and assistants*

**Widget roadmap:** [`docs/extra-widgets/image-well.md`](extra-widgets/image-well.md)

**Problem Statement.** Profile pictures, icons, and document images are set by dropping or choosing a picture into a framed slot.

**Solution / Scope.** `ImageWell { image }`: an image widget (Pushrod 2.7) scaled to fit inside a frame. Drop an image file (Pushrod 9.8) or double-click to choose with the file chooser; Delete clears it. Pasting an image with Ctrl+V works on the SDL3 backend only (Pushrod 10.5): SDL2's clipboard carries text, not images; on SDL2, pasting a file path loads that file. A dotted outline shows while a drop is over it. Optional square crop with a draggable selection.

*Ideas from:* macOS editable NSImageView, the Mac OS 8 image well, KDE KPixmapRegionSelector, avatar pickers in GTK and KDE settings. Names and behavior are Pushrod's own.

![xw-3.7-1.png](mockups/xw-3.7-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `ImageChanged { id }` | Image dropped, pasted, chosen, or cleared | `on_image_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Drop, choose, and clear; paste of a file path on SDL2 and of image data on SDL3
- Drop feedback outline
- Optional square crop

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 2.7 [#33](https://github.com/KenSuenobu/rust-pushrod/issues/33) Image widget, Pushrod 9.8 [#100](https://github.com/KenSuenobu/rust-pushrod/issues/100) Drag and drop within the application, Pushrod 2.12 [#38](https://github.com/KenSuenobu/rust-pushrod/issues/38) File chooser dialog (drawn by Pushrod)

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/image-well.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#272). `pushrod-extra-widgets/src/image_well.rs`: `ImageWell` with `.image`, `.square_crop`, `.at`, and `.size`, plus `set_image`, `get_image`, and `selection`; posts `ImageChanged` (`on_image_change`); registered as `extra.image_well`. The core adds `EventCtx::request_image_paste`, `Event::PasteImage`, and `Backend::clipboard_image` (SDL3). Showcase: the Image Well page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/image_well.rs`, `tests/register.rs`. Docs: `pushrod-docs/docs/extra-widgets/image-well.md`.

### 3.8: New password (enter, confirm, strength)

*Issue [#273](https://github.com/KenSuenobu/rust-pushrod/issues/273)* · *Extra widgets 3: specialized views and assistants*

**Widget roadmap:** [`docs/extra-widgets/new-password.md`](extra-widgets/new-password.md)

**Problem Statement.** Creating a password needs the same three things everywhere: hidden entry, confirmation, and feedback on strength, before the OK button is enabled.

**Solution / Scope.** `NewPassword { min_length, rules }`: password and confirm fields (Pushrod 2.6, password mode) with a show/hide toggle, a level indicator (2.5) for strength, and a line of text for the first unmet rule or a mismatch. `is_acceptable()` is true only when rules pass and both fields match; dialogs bind OK's enabled state to it. Strength is a simple, documented score (length and character classes), replaceable by a closure.

*Ideas from:* KDE KNewPasswordWidget, the macOS password assistant, account setup screens in GTK and Windows. Names and behavior are Pushrod's own.

![xw-3.8-1.png](mockups/xw-3.8-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `PasswordChanged { id, acceptable }` | Either field edited | `on_password_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Strength meter and rule messages
- Match check and show/hide
- Acceptable state bindable to OK

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 2.5 ([#54](https://github.com/KenSuenobu/rust-pushrod/issues/54)); Pushrod: Pushrod 2.6 [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) Text field: single-line entry with input masks, validation, and numeric mode, Pushrod 9.6 [#98](https://github.com/KenSuenobu/rust-pushrod/issues/98) Property bindings: keep two properties in sync

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/new-password.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#273). `pushrod-extra-widgets/src/new_password.rs`: `NewPassword::new()` with `.min_length`, `.rule`, `.score`, `.at`, and `.size`; the read-only `acceptable` property binds to OK; posts `PasswordChanged` (`on_password_change`); registered as `extra.new_password`. Widgets: `TextField::set_revealed`. Showcase: the New Password page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/new_password.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/new-password.md`.

### 3.9: Character picker

*Issue [#274](https://github.com/KenSuenobu/rust-pushrod/issues/274)* · *Extra widgets 3: specialized views and assistants*

**Widget roadmap:** [`docs/extra-widgets/character-picker.md`](extra-widgets/character-picker.md)

**Problem Statement.** Writers and developers need symbols that aren't on the keyboard (arrows, dashes, accented letters, math).

**Solution / Scope.** `CharacterPicker { font }`: a block chooser (Latin-1, Arrows, Math, Box drawing, ...), a search field matching names, a scrolling grid of characters drawn in the chosen font, and a detail pane with a large preview, name, and code point (U+2192). Double-click or Insert emits the character. Recently used characters row at the top. Character names come from a compact table built into the crate.

*Ideas from:* KDE KCharSelect, the Windows Character Map, the macOS character viewer, GTK's emoji chooser. Names and behavior are Pushrod's own.

![xw-3.9-1.png](mockups/xw-3.9-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `CharacterChosen { id, ch }` | Character activated | `on_character_choose(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Blocks, name search, and recent characters
- Preview with name and code point
- Grid virtualized for large blocks

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 1.18 [#111](https://github.com/KenSuenobu/rust-pushrod/issues/111) Text layout engine: Parley for shaping, bidi, line breaking, and font fallback (with an SDL2 compatibility gate), Pushrod 2.6 [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) Text field: single-line entry with input masks, validation, and numeric mode, Pushrod 5.3 [#58](https://github.com/KenSuenobu/rust-pushrod/issues/58) Container: a scrollable viewport onto fixed-size content, Pushrod 3.6 [#44](https://github.com/KenSuenobu/rust-pushrod/issues/44) Choice button: pop-up list and click-to-cycle modes

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/character-picker.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#274). `pushrod-extra-widgets/src/character_picker.rs`: `CharacterPicker::new(font)` with `.value`, `.recent`, `.at`, and `.size`; 17 blocks, whose names are in `character_names.txt` (written by `scripts/generate_character_names.py`); posts `CharacterChosen` (`on_character_choose`); registered as `extra.character_picker`. As in the mockup, the recent characters are under the grid. Showcase: the Character Picker page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/character_picker.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/character-picker.md`.

### 3.10: Token field (tags in a field)

*Issue [#307](https://github.com/KenSuenobu/rust-pushrod/issues/307)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/token-field.md`](extra-widgets/token-field.md)

**Problem Statement.** Tags, recipients, keywords, and filters are short lists of values typed one after another. A plain text field with commas gives no feedback and no way to remove one entry.

**Solution / Scope.** `TokenField { tokens, suggestions, separators }`: typing then Return, Tab, or a separator (comma by default) turns the text into a token: a flat box with the text and a small x. Tokens flow and wrap inside the field (Pushrod 5.10). Backspace at the start selects the last token, again removes it; arrow keys move across tokens; tokens can be dragged to reorder. Optional suggestions appear in a list below while typing. `validate` can reject a token; `unique(true)` rejects duplicates.

*Ideas from:* macOS NSTokenField, tag modes of Ant Design's Select and Material's Autocomplete, Fluent's tag picker, Flutter's input chips. Names and behavior are Pushrod's own.

![xw-3.10-1.png](mockups/xw-3.10-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `TokensChanged { id }` | A token added, removed, or moved | `on_tokens_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Tokens created by Return, Tab, and separators; removed by x and Backspace
- Wraps to more lines as tokens are added
- Suggestions, validation, and uniqueness

**Status:** done (#307). `pushrod-extra-widgets/src/token_field.rs`: `TokenField` with `.tokens`, `.suggestions`, `.separators`, `.validate`, `.unique`, `.at`, and `.size`, plus `set_tokens`, `get_tokens`, and `set_suggestions`; emits `TokensChanged { id }`; registered as `extra.token_field`. Showcase: the Token Field page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/token_field.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/token-field.md`.

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.3 ([#254](https://github.com/KenSuenobu/rust-pushrod/issues/254)); Pushrod: Pushrod 2.6 [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) Text field: single-line entry with input masks, validation, and numeric mode, Pushrod 5.10 [#121](https://github.com/KenSuenobu/rust-pushrod/issues/121) Flow layout (wrapping rows), Pushrod 4.5 [#52](https://github.com/KenSuenobu/rust-pushrod/issues/52) List view

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/token-field.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

## Epic 4: Data views ([#249](https://github.com/KenSuenobu/rust-pushrod/issues/249))

Tree view, column browser, icon grid, data grid, property grid, check list, editable list, dual list, breadcrumb bar, filter field, rule editor, image viewer, charts.

**Problem.** The standard list and table views cover flat, read-only data. Applications also need hierarchies, editable grids, name/value inspectors, lists with check boxes or add/remove buttons, paths, live filtering, query building, and zoomable images.

**Scope.** Views built on the standard list view, table view, and container, each adding one capability, with the same selection and keyboard rules as the standard views.

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| 4.1 ([#55](https://github.com/KenSuenobu/rust-pushrod/issues/55)) | Tree view (outline) | A hierarchical list with expand/collapse triangles, backed by a tree data source. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/M`, `widget` | Y | Y | X2 | M | `pushrod-extra-widgets/src/tree_view.rs (new)`, `pushrod-docs` |
| 4.2 ([#45](https://github.com/KenSuenobu/rust-pushrod/issues/45)) | Column browser | Columns of lists where selecting an item in one column fills the next, as in NeXTSTEP and the Mac Finder. | `extra-widgets`, `parallelizable`, `size/L`, `widget` | Y | N | X3 | L | `pushrod-extra-widgets/src/column_browser.rs (new)`, `pushrod-docs` |
| 4.3 ([#275](https://github.com/KenSuenobu/rust-pushrod/issues/275)) | Icon grid view | A scrolling grid of icons with captions, rubber-band selection, and drag and drop. | `extra-widgets`, `parallelizable`, `size/M`, `widget` | Y | N | X3 | M | `pushrod-extra-widgets/src/icon_grid.rs (new)`, `pushrod-docs` |
| 4.4 ([#276](https://github.com/KenSuenobu/rust-pushrod/issues/276)) | Data grid (editable table) | A table whose cells edit in place with typed editors, with row add and delete. | `extra-widgets`, `parallelizable`, `size/L`, `widget` | Y | N | X3 | L | `pushrod-extra-widgets/src/data_grid.rs (new)`, `pushrod-docs` |
| 4.5 ([#255](https://github.com/KenSuenobu/rust-pushrod/issues/255)) | Property grid (name and value inspector) | Categorized name/value rows with an editor per value type. | `chassis`, `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/M`, `widget` | Y | Y | X1 | M | `pushrod-extra-widgets/src/property_grid.rs (new)`, `pushrod-docs` |
| 4.6 ([#263](https://github.com/KenSuenobu/rust-pushrod/issues/263)) | Check list | A list with a check box on every row, separate from the selection. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/check_list.rs (new)`, `pushrod-docs` |
| 4.7 ([#264](https://github.com/KenSuenobu/rust-pushrod/issues/264)) | Editable list (add, remove, reorder) | A list with + and - buttons underneath, in-place editing, and reordering. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/editable_list.rs (new)`, `pushrod-docs` |
| 4.8 ([#278](https://github.com/KenSuenobu/rust-pushrod/issues/278)) | Dual list (list builder) | Available and chosen lists side by side, with buttons to move items between them and order the chosen list. | `extra-widgets`, `parallelizable`, `size/S`, `widget` | Y | N | X3 | S | `pushrod-extra-widgets/src/dual_list.rs (new)`, `pushrod-docs` |
| 4.9 ([#256](https://github.com/KenSuenobu/rust-pushrod/issues/256)) | Breadcrumb bar (path control) | A row of clickable path segments, with a menu of siblings on each separator. | `chassis`, `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X1 | S | `pushrod-extra-widgets/src/breadcrumb_bar.rs (new)`, `pushrod-docs` |
| 4.10 ([#277](https://github.com/KenSuenobu/rust-pushrod/issues/277)) | Filter field (live filter for lists, tables, and trees) | A search field bound to a list, table, or tree that hides non-matching rows as you type. | `extra-widgets`, `parallelizable`, `size/S`, `widget` | Y | N | X3 | S | `pushrod-extra-widgets/src/filter_field.rs (new)`, `pushrod-docs` |
| 4.11 ([#279](https://github.com/KenSuenobu/rust-pushrod/issues/279)) | Rule editor (query builder) | Rows of "field, operator, value" with add and remove buttons, joined by All or Any. | `extra-widgets`, `parallelizable`, `size/M`, `widget` | Y | N | X3 | M | `pushrod-extra-widgets/src/rule_editor.rs (new)`, `pushrod-docs` |
| 4.12 ([#280](https://github.com/KenSuenobu/rust-pushrod/issues/280)) | Image viewer (zoom and pan) | An image in a scrollable view with zoom to fit, actual size, zoom by wheel, and drag to pan. | `extra-widgets`, `parallelizable`, `size/S`, `widget` | Y | N | X3 | S | `pushrod-extra-widgets/src/image_viewer.rs (new)`, `pushrod-docs` |
| 4.13 ([#303](https://github.com/KenSuenobu/rust-pushrod/issues/303)) | Log view (append-only output) | A read-only, scrolling view of lines that follows the newest line, for build output and logs. | `chassis`, `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X1 | S | `pushrod-extra-widgets/src/log_view.rs (new)`, `pushrod-docs` |
| 4.14 ([#304](https://github.com/KenSuenobu/rust-pushrod/issues/304)) | Canvas view (zoomable surface of items) | A scrollable, zoomable surface holding positioned items, with selection, rubber band, and moving. | `chassis`, `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/L`, `widget` | Y | Y | X1 | L | `pushrod-extra-widgets/src/canvas_view.rs (new)`, `pushrod-docs` |
| 4.15 ([#308](https://github.com/KenSuenobu/rust-pushrod/issues/308)) | Rich text view (formatted, read-only) | Read-only formatted text: headings, bold and italic, lists, code, and links, from Markdown or styled spans. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/M`, `widget` | Y | Y | X2 | M | `pushrod-extra-widgets/src/rich_text_view.rs (new)`, `pushrod-docs` |
| 4.16 ([#474](https://github.com/KenSuenobu/rust-pushrod/issues/474)) | Charts: line, bar, area, and donut | Line, bar, area, and donut charts with axes, legends, hover values, and monochrome-safe series. | `extra-widgets`, `parallelizable`, `size/L`, `widget` | Y | N | X3 | L | `pushrod-extra-widgets/src/charts.rs (new)`, `pushrod-docs` |

### 4.1: Tree view (outline)

*Issue [#55](https://github.com/KenSuenobu/rust-pushrod/issues/55)* · *Extra widgets 2: everyday controls and pickers* · *moved from the standard widgets (issue #55 keeps its number)*

**Widget roadmap:** [`docs/extra-widgets/tree-view.md`](extra-widgets/tree-view.md)

**Problem Statement.** File trees, outlines, settings categories, and document structure are hierarchical. Parked from the standard set as specialized; the extra widgets are its natural home.

**Solution / Scope.** `TreeView { source }`: rows indented by depth with a disclosure triangle for items with children (expand on click, Right/Left keys, or `*` for all). Single and multiple selection as in the list view (Pushrod 4.5); optional columns as in the table view (Pushrod 4.9). A `TreeSource` trait supplies children lazily, so large trees load only what is visible. Optional drag to reorder or reparent (Pushrod 9.8) with an insertion line.

*Ideas from:* Qt QTreeView, GTK tree views, macOS NSOutlineView, KDE, Motif XmContainer (outline mode), AmigaOS hierarchical listbrowser, Win32 tree view. Names and behavior are Pushrod's own.

![xw-4.1-1.png](mockups/xw-4.1-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `SelectionChanged { id }` | Selection changed | `on_selection_change(id, ..)` |
| `Expanded { id, item }` | Item expanded | `on_expand(id, ..)` |
| `Collapsed { id, item }` | Item collapsed | `on_collapse(id, ..)` |
| `Activated { id, item }` | Double-click or Return | `on_activate(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Expand and collapse by mouse and keyboard
- Lazy children from a data source
- Optional columns and drag to reparent

**Status:** done (#55). `pushrod-extra-widgets/src/tree_view.rs`: `TreeView` with `.selection_mode`, `.column`, `.draggable`, and `.row_height`, plus `expand`, `collapse`, `expand_all`, `select`, and `selected_items`; the `TreeSource` trait and the ready-made `VecTree` in `src/tree_view/source.rs`; emits `SelectionChanged { id }`, `ItemExpanded { id, item }`, `ItemCollapsed { id, item }`, `ItemActivated { id, item }`, and `ItemMoved { id, item, parent, index }`; registered as `extra.tree_view`. Showcase: the Tree View page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/tree_view.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/tree-view.md`.

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 4.5 [#52](https://github.com/KenSuenobu/rust-pushrod/issues/52) List view, Pushrod 4.9 [#92](https://github.com/KenSuenobu/rust-pushrod/issues/92) Table view, Pushrod 5.3 [#58](https://github.com/KenSuenobu/rust-pushrod/issues/58) Container: a scrollable viewport onto fixed-size content, Pushrod 9.8 [#100](https://github.com/KenSuenobu/rust-pushrod/issues/100) Drag and drop within the application

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/tree-view.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

### 4.2: Column browser

*Issue [#45](https://github.com/KenSuenobu/rust-pushrod/issues/45)* · *Extra widgets 3: specialized views and assistants* · *moved from the standard widgets (issue #45 keeps its number)*

**Widget roadmap:** [`docs/extra-widgets/column-browser.md`](extra-widgets/column-browser.md)

**Problem Statement.** Browsing deep hierarchies one level at a time keeps the whole path visible. Moved here from the standard set as a large compound of list views.

**Solution / Scope.** `ColumnBrowser { source, column_width }`: one list view (Pushrod 4.5) per level, side by side in a horizontally scrolling container (Pushrod 5.3); selecting an item with children opens the next column, items with children show a right-arrow glyph. Left/Right move between columns. Optional preview pane for leaf items. Columns are resizable.

*Ideas from:* NeXTSTEP NSBrowser, the macOS Finder's column view, Motif-era file managers. Names and behavior are Pushrod's own.

![xw-4.2-1.png](mockups/xw-4.2-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `SelectionChanged { id, path }` | Selection changed | `on_selection_change(id, ..)` |
| `Activated { id, path }` | Double-click or Return on a leaf | `on_activate(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Selecting fills the next column
- Keyboard navigation across columns
- Horizontal scrolling keeps the selection visible

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 4.5 [#52](https://github.com/KenSuenobu/rust-pushrod/issues/52) List view, Pushrod 5.3 [#58](https://github.com/KenSuenobu/rust-pushrod/issues/58) Container: a scrollable viewport onto fixed-size content, Pushrod 3.1 [#39](https://github.com/KenSuenobu/rust-pushrod/issues/39) Scroll bar

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/column-browser.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#45). `pushrod-extra-widgets/src/column_browser.rs`: `ColumnBrowser::new(source)` over a `TreeSource`, with `.column_width`, `.preview`, `.at`, and `.size`, plus `selected_path`, `selected_item`, `selected_texts`, `select_path`, `column_count`, `column_lists`, `resize_column`, `update_source`, and `refresh`; one `ListView` per level inside the `container` part (a `Container`); posts `PathSelected { id, path }` (`on_path_change`) and `PathActivated { id, path }` (`on_path_activate`, `ColumnBrowserCallbacks`) and emits `SelectionChanged { id }` and `Activated { id }`; registered as `extra.column_browser` (`items`, `column_width`). Core: `RowStyle::with_arrow` in `pushrod-widgets/src/list_view.rs` draws the right-arrow glyph. Showcase: the Column Browser page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/column_browser.rs`, `tests/register.rs`, `pushrod-widgets/tests/list_view.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/column-browser.md`.

### 4.3: Icon grid view

*Issue [#275](https://github.com/KenSuenobu/rust-pushrod/issues/275)* · *Extra widgets 3: specialized views and assistants*

**Widget roadmap:** [`docs/extra-widgets/icon-grid.md`](extra-widgets/icon-grid.md)

**Problem Statement.** File managers, image browsers, and launchers show many items as icons in a grid; the standard icon widget is a single item.

**Solution / Scope.** `IconGrid { source, cell_size }`: icon widgets (Pushrod 2.8) in a reflowing grid inside a container (Pushrod 5.3), only visible cells created. Click, Ctrl-click, Shift-click, and a dotted rubber-band rectangle select; arrow keys move; typing jumps to the first matching caption. Items can be dragged out or reordered (Pushrod 9.8); captions can be renamed in place.

*Ideas from:* macOS NSCollectionView, GTK GtkIconView and GtkGridView, Qt QListView in icon mode, KDE file views, Motif XmContainer (spatial mode), Win32 list view in icon mode, the Atari and Amiga desktops. Names and behavior are Pushrod's own.

![xw-4.3-1.png](mockups/xw-4.3-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `SelectionChanged { id }` | Selection changed | `on_selection_change(id, ..)` |
| `Activated { id, index }` | Double-click or Return | `on_activate(id, ..)` |
| `Renamed { id, index, text }` | Caption edited | `on_rename(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Reflowing, virtualized grid
- Rubber-band and keyboard selection, type-to-find
- Drag and drop and in-place rename

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 2.8 [#34](https://github.com/KenSuenobu/rust-pushrod/issues/34) Icon widget (picture with caption), Pushrod 5.3 [#58](https://github.com/KenSuenobu/rust-pushrod/issues/58) Container: a scrollable viewport onto fixed-size content, Pushrod 9.4 [#96](https://github.com/KenSuenobu/rust-pushrod/issues/96) Reusable input controllers: click, drag, scroll, hover, long-press, key, Pushrod 9.8 [#100](https://github.com/KenSuenobu/rust-pushrod/issues/100) Drag and drop within the application

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/icon-grid.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#275). `pushrod-extra-widgets/src/icon_grid.rs`: `IconGrid::new(source)` over an `IconSource` (implemented for `Vec<IconItem>`), with `.cell_size`, `.at`, and `.size`, plus `selection`, `set_selection`, `cursor`, `start_rename`, `renaming`, `column_count`, `update_source`, and `refresh`; one `IconWidget` per cell in view inside the `container` part (a `Container`), used again as it scrolls; the rubber band is the core's dotted drag outline; icons drag out with an `IconDrag` payload, and dropped on the grid they move with `IconSource::move_items`; F2 renames in the `editor` part (a `TextField`). Emits `SelectionChanged { id }` and `Activated { id }`, and posts `IconActivated { id, index }` (`on_icon_activate`) and `Renamed { id, index, text }` (`on_rename`, `IconGridCallbacks`); registered as `extra.icon_grid` (`items`, `cell_width`, `cell_height`). Showcase: the Icon Grid page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/icon_grid.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/icon-grid.md`.

### 4.4: Data grid (editable table)

*Issue [#276](https://github.com/KenSuenobu/rust-pushrod/issues/276)* · *Extra widgets 3: specialized views and assistants*

**Widget roadmap:** [`docs/extra-widgets/data-grid.md`](extra-widgets/data-grid.md)

**Problem Statement.** The standard table view is read-only on purpose. Data entry screens need cells you can type into, check, or choose from, with keyboard movement like a spreadsheet.

**Solution / Scope.** `DataGrid { source, columns }` builds on the table view (Pushrod 4.9). Each column has an editor kind: text, number, check box, choice (Pushrod 3.6), or date (3.2). Double-click, F2, or typing starts editing; Return commits and moves down, Tab moves right, Escape cancels. A `validate` closure can reject a value (cell marked). Optional new-row line at the bottom and Delete for selected rows. Changes go through the data source, which can refuse them.

*Ideas from:* Delphi TStringGrid and TDBGrid, Qt QTableView with item delegates, Win32 grid controls, GTK editable cell renderers. Names and behavior are Pushrod's own.

![xw-4.4-1.png](mockups/xw-4.4-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `CellEdited { id, row, column }` | A cell committed | `on_cell_edit(id, ..)` |
| `RowAdded { id, row }` / `RowsDeleted { id }` | Rows added or deleted | `on_rows_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Typed cell editors with validation
- Spreadsheet-style keyboard editing
- Add and delete rows through the data source

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 3.2 ([#91](https://github.com/KenSuenobu/rust-pushrod/issues/91)); Pushrod: Pushrod 4.9 [#92](https://github.com/KenSuenobu/rust-pushrod/issues/92) Table view, Pushrod 2.6 [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) Text field: single-line entry with input masks, validation, and numeric mode, Pushrod 2.4 [#30](https://github.com/KenSuenobu/rust-pushrod/issues/30) Check box with indeterminate state, Pushrod 3.6 [#44](https://github.com/KenSuenobu/rust-pushrod/issues/44) Choice button: pop-up list and click-to-cycle modes

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/data-grid.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#276). `pushrod-extra-widgets/src/data_grid.rs`: `DataGrid::new(source)` over a `GridSource` (a `TableModel` with `set_cell`, `add_row`, and `remove_rows`, implemented for `VecTable`), with `.column(GridColumn)`, `.validate`, `.new_row`, `.deletable`, `.at`, and `.size`, plus `row_count`, `cell`, `columns`, `cursor`, `set_cursor`, `editing`, `start_editing`, `refused`, and `update_source`; a `GridColumn` has a `CellEditor` (`Text`, `Number`, `CheckBox`, `Choice`, or `Date`), an alignment, and `read_only`. The rows are shown in the `table` part (a `TableView`, which holds the selected rows); the `editor` (a `TextField`), `choice` (a `ChoiceButton`), and `date` (a `DatePicker`) parts are placed over the cell being edited, and `cursor:0` to `cursor:3` are the sides of the cell cursor. Posts `CellEdited { id, row, column }` (`on_cell_edit`), `RowAdded { id, row }` and `RowsDeleted { id }` (`on_rows_change`), and `CellRefused { id, row, column, message }` (`on_cell_refuse`, `DataGridCallbacks`); registered as `extra.data_grid` (`columns`, `rows`, `new_row`, `deletable`). Showcase: the Data Grid page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/data_grid.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/data-grid.md`.

### 4.5: Property grid (name and value inspector)

*Issue [#255](https://github.com/KenSuenobu/rust-pushrod/issues/255)* · *Extra widgets 1: crate and Chassis widgets*

**Widget roadmap:** [`docs/extra-widgets/property-grid.md`](extra-widgets/property-grid.md)

**Problem Statement.** Chassis's inspector needs it, and so does any application with settings or object properties to edit: debuggers, editors, and configuration tools. Built here, any application can use it, and Chassis proves it.

**Solution / Scope.** `PropertyGrid { source }`: two columns (name, value) with a draggable divider and collapsible category header rows (Identity, Layout, Appearance, ...). Value editors by kind: text, integer with range, boolean (check box), enumeration (choice button), color (3.4 when available, else hex), font (3.5 when available), and custom editors registered by kind. The source can be Pushrod property introspection (Pushrod 6.2), so a widget's properties appear without extra code, or any `PropertySource`. Changed-from-default values are shown in bold; Reset sets the default. Edits apply immediately and report old and new values (for undo).

*Ideas from:* Delphi's Object Inspector and TValueListEditor, the Qt property browser used by Qt Designer, NeXTSTEP Interface Builder inspectors, Visual Studio's property window. Names and behavior are Pushrod's own.

![xw-4.5-1.png](mockups/xw-4.5-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `PropertyChanged { id, name, old, new }` | A value committed | `on_property_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Categories, divider, and changed-from-default marking
- Typed editors and custom editors by kind
- Works from Pushrod property introspection and from any source

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 6.2 [#61](https://github.com/KenSuenobu/rust-pushrod/issues/61) Property introspection: list, get, and set widget properties by name, Pushrod 5.7 [#118](https://github.com/KenSuenobu/rust-pushrod/issues/118) Form layout: aligned label and field rows, Pushrod 2.6 [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) Text field: single-line entry with input masks, validation, and numeric mode, Pushrod 2.4 [#30](https://github.com/KenSuenobu/rust-pushrod/issues/30) Check box with indeterminate state, Pushrod 3.6 [#44](https://github.com/KenSuenobu/rust-pushrod/issues/44) Choice button: pop-up list and click-to-cycle modes, Pushrod 3.10 [#90](https://github.com/KenSuenobu/rust-pushrod/issues/90) Expander (collapsible section)

**Used by Chassis:** Chassis 4.2 [#187](https://github.com/KenSuenobu/rust-pushrod/issues/187) Property grid.

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/property-grid.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#255). `pushrod-extra-widgets/src/property_grid.rs`: `PropertyGrid::new(source)` with `.divider`, `.with_editor`, `.at`, and `.size`; sources `PropertyList` (the application's data), `WidgetProperties` (Pushrod property introspection, with `defaults_from`), or any `PropertySource`; rows `GridProperty { name, category, editor, value, default, read_only }`; editors `PropertyEditor::{Text, Integer { min, max }, Float, Bool, Choice, Color, Font, Custom(kind)}` with `CustomEditor` registered by kind; collapsible categories, a draggable divider, changed-from-default values in bold, `reset` (Delete) and `set_value`; parts `editor` (a standard `TextField`) and `menu` (a standard `Menu`); `PropertyChanged { id, name, old, new }` custom event with `on_property_change` (`PropertyGridCallbacks`); registered as `extra.property_grid` (`divider`). Color and font editors are typed (hex and text) until 3.4 and 3.5 exist. Showcase: the Property Grid page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/property_grid.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/property-grid.md`.

### 4.6: Check list

*Issue [#263](https://github.com/KenSuenobu/rust-pushrod/issues/263)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/check-list.md`](extra-widgets/check-list.md)

**Problem Statement.** Choosing which items to include (features to install, columns to show, files to export) is a list of check boxes too long for a group box.

**Solution / Scope.** `CheckList { source }` builds on the list view (Pushrod 4.5): each row has a check box (Pushrod 2.4) in front of its text. Space toggles the checked state of the selected rows; clicking the box toggles one row. Optional tri-state rows and a header check box that checks or clears all (mixed when some are checked).

*Ideas from:* Delphi TCheckListBox, Qt checkable list items, Win32 list views with check boxes, macOS tables with a check column, KDE settings lists. Names and behavior are Pushrod's own.

![xw-4.6-1.png](mockups/xw-4.6-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `CheckChanged { id, index, checked }` | A row checked or cleared | `on_check_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Check state independent of selection
- Space toggles the selected rows
- Check-all header with mixed state

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 4.5 [#52](https://github.com/KenSuenobu/rust-pushrod/issues/52) List view, Pushrod 2.4 [#30](https://github.com/KenSuenobu/rust-pushrod/issues/30) Check box with indeterminate state

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/check-list.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#263). `pushrod-extra-widgets/src/check_list.rs`: `CheckList::new(source)` over a `ListModel`, with `.header`, `.selection_mode`, `.at`, and `.size`, plus `is_checked`, `is_mixed`, `checked_rows`, `set_checked`, `set_mixed`, and `update_model`; parts `list` (`ListView`), `header`, and `box:N` (`CheckBox`); posts `CheckChanged { id, index, checked }` (`on_check_change`, `CheckListCallbacks`) and emits `SelectionChanged` and `Activated`; registered as `extra.check_list` (`items`, `header`). Showcase: the Check List page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/check_list.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/check-list.md`.

### 4.7: Editable list (add, remove, reorder)

*Issue [#264](https://github.com/KenSuenobu/rust-pushrod/issues/264)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/editable-list.md`](extra-widgets/editable-list.md)

**Problem Statement.** Settings often hold a short list the user maintains: search paths, ignored words, recipients. Every application builds the same list-plus-buttons.

**Solution / Scope.** `EditableList { items }`: a list view (Pushrod 4.5) with a button bar below it: + (adds a row and starts editing it), - (removes the selected rows), and up/down glyph buttons to reorder. Double-click or F2 edits in place; drag reorders (Pushrod 9.8). A `validate` closure can reject an item; `unique(true)` rejects duplicates.

*Ideas from:* KDE KEditListWidget, the macOS add/remove button bar under tables, Qt Designer's string list editor, GTK preferences lists. Names and behavior are Pushrod's own.

![xw-4.7-1.png](mockups/xw-4.7-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `ItemsChanged { id }` | Added, removed, edited, or moved | `on_items_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Add, remove, edit, and reorder
- Validation and uniqueness
- Buttons disabled when not applicable

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 4.5 [#52](https://github.com/KenSuenobu/rust-pushrod/issues/52) List view, Pushrod 2.2 [#28](https://github.com/KenSuenobu/rust-pushrod/issues/28) Glyph button (small single-character button), Pushrod 2.6 [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) Text field: single-line entry with input masks, validation, and numeric mode, Pushrod 9.8 [#100](https://github.com/KenSuenobu/rust-pushrod/issues/100) Drag and drop within the application

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/editable-list.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#264). `pushrod-extra-widgets/src/editable_list.rs`: `EditableList::new(items)` with `.validate`, `.unique`, `.at`, and `.size`, plus `items` and `set_items`; parts `list` (`ListView`), `add`, `remove`, `up`, `down` (`GlyphButton`), `editor` (`TextField`), and `mark`; posts `ItemsChanged { id }` (`on_items_change`, `EditableListCallbacks`); registered as `extra.editable_list` (`items`, `unique`). Showcase: the Editable List page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/editable_list.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/editable-list.md`.

### 4.8: Dual list (list builder)

*Issue [#278](https://github.com/KenSuenobu/rust-pushrod/issues/278)* · *Extra widgets 3: specialized views and assistants*

**Widget roadmap:** [`docs/extra-widgets/dual-list.md`](extra-widgets/dual-list.md)

**Problem Statement.** Picking and ordering a subset (columns to show, toolbar buttons, fields to export) is clearer with both lists visible than with check boxes.

**Solution / Scope.** `DualList { available, chosen }`: two list views (Pushrod 4.5) with labels, and buttons between them: add, add all, remove, remove all; up/down buttons beside the chosen list. Double-click moves an item across; drag works too (Pushrod 9.8). Each list has an optional filter field (4.10).

*Ideas from:* KDE KActionSelector, Windows column choosers, toolbar customizers in many toolkits. Names and behavior are Pushrod's own.

![xw-4.8-1.png](mockups/xw-4.8-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `ChosenChanged { id }` | Items moved or reordered | `on_chosen_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Move items by buttons, double-click, and drag
- Order the chosen list
- Buttons disabled when not applicable

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 4.10 ([#277](https://github.com/KenSuenobu/rust-pushrod/issues/277)); Pushrod: Pushrod 4.5 [#52](https://github.com/KenSuenobu/rust-pushrod/issues/52) List view, Pushrod 2.3 [#29](https://github.com/KenSuenobu/rust-pushrod/issues/29) Button behaviors: default, cancel, toggle, activate-on-press, dismiss dialog, Pushrod 9.8 [#100](https://github.com/KenSuenobu/rust-pushrod/issues/100) Drag and drop within the application

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/dual-list.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#278). `pushrod-extra-widgets/src/dual_list.rs`: `DualList::new(available, chosen)` with `.at`, `.size`, `.filters`, `.available_label`, and `.chosen_label`, `available` and `chosen` to read the items and `set_items` to replace them; two `ListView`s (the available list's selection, and the chosen list's), `>`, `>>`, `<`, and `<<` buttons between them, and up and down beside the chosen list, each disabled when it has nothing to do; double-click or Return moves the row with the cursor across; a drag (the core's drag and drop) moves the selected rows to the other list, or orders them where they land in the chosen list; with `.filters(true)` each list has a `FilterField`, and `>>` and `<<` move only the rows that show. Emits `ChosenChanged { id }` (`on_chosen_change`, `DualListCallbacks`); registered as `extra.dual_list` (`available`, `chosen`, `available_label`, `chosen_label`, `filters`). Not done: a line showing where a dragged row will land. Showcase: the Dual List page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/dual_list.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/dual-list.md`.

### 4.9: Breadcrumb bar (path control)

*Issue [#256](https://github.com/KenSuenobu/rust-pushrod/issues/256)* · *Extra widgets 1: crate and Chassis widgets*

**Widget roadmap:** [`docs/extra-widgets/breadcrumb-bar.md`](extra-widgets/breadcrumb-bar.md)

**Problem Statement.** Chassis's designer shows where the selection sits inside nested layouts; file managers, settings pages, and document outlines show a path the same way. Clicking a segment goes there.

**Solution / Scope.** `BreadcrumbBar { segments }`: segments as flat text buttons separated by right-arrow glyphs; the last is the current location (not a link). Clicking a segment emits its index; clicking a separator opens a menu (Pushrod 2.11) of that level's other items. When the path doesn't fit, leading segments collapse into a "…" menu. Keyboard: Left/Right move, Return activates.

*Ideas from:* macOS NSPathControl, KDE KUrlNavigator, the GTK file chooser's path bar, Windows Explorer's address bar. Names and behavior are Pushrod's own.

![xw-4.9-1.png](mockups/xw-4.9-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `SegmentActivated { id, index }` | Segment clicked | `on_segment_activate(id, ..)` |
| `SiblingChosen { id, level, item }` | Item chosen from a separator menu | `on_sibling_choose(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Clickable segments and sibling menus
- Overflow collapses into a menu
- Keyboard navigation

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 2.3 [#29](https://github.com/KenSuenobu/rust-pushrod/issues/29) Button behaviors: default, cancel, toggle, activate-on-press, dismiss dialog, Pushrod 2.11 [#37](https://github.com/KenSuenobu/rust-pushrod/issues/37) Menu bar and drop-down menus (drawn by Pushrod), Pushrod 1.18 [#111](https://github.com/KenSuenobu/rust-pushrod/issues/111) Text layout engine: Parley for shaping, bidi, line breaking, and font fallback (with an SDL2 compatibility gate)

**Used by Chassis:** Chassis 3.8 [#185](https://github.com/KenSuenobu/rust-pushrod/issues/185) Layout managers in the designer.

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/breadcrumb-bar.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#256). `pushrod-extra-widgets/src/breadcrumb_bar.rs`: `BreadcrumbBar::new(segments)` with `.siblings(level, items)`, `.at`, and `.size`; `set_segments` / `set_siblings`; part `menu` (a standard `Menu`) for the separator and "…" menus; `arrange` (leading segments collapse first); Left/Right, Return/Space, and Down on the keyboard; mirrored right to left; `SegmentActivated { id, index }` and `SiblingChosen { id, level, item }` custom events with `on_segment_activate` / `on_sibling_choose` (`BreadcrumbBarCallbacks`); registered as `extra.breadcrumb_bar` (`segments`). Showcase: the Breadcrumb Bar page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/breadcrumb_bar.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/breadcrumb-bar.md`.

### 4.10: Filter field (live filter for lists, tables, and trees)

*Issue [#277](https://github.com/KenSuenobu/rust-pushrod/issues/277)* · *Extra widgets 3: specialized views and assistants*

**Widget roadmap:** [`docs/extra-widgets/filter-field.md`](extra-widgets/filter-field.md)

**Problem Statement.** Long lists need filtering, and each application otherwise wires a search field to its view by hand, with different matching rules.

**Solution / Scope.** `FilterField::bind(view_id)`: a text field (Pushrod 2.6) with the search and clear glyph accessories, bound to a list, table (all or chosen columns), or tree view (4.1, keeping ancestors of matches). Matching is case-insensitive substring by default, replaceable by a closure; matches can be highlighted. Down arrow moves focus into the view. A "No matches" line shows when nothing matches.

*Ideas from:* KDE KTreeWidgetSearchLine, GTK GtkSearchEntry with filter models, macOS search fields in source lists. Names and behavior are Pushrod's own.

![xw-4.10-1.png](mockups/xw-4.10-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `FilterChanged { id, text, matches }` | Text edited | `on_filter_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Works with list, table, and tree views
- Tree filtering keeps ancestors
- Custom matching and no-match message

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 4.1 ([#55](https://github.com/KenSuenobu/rust-pushrod/issues/55)); Pushrod: Pushrod 2.6 [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) Text field: single-line entry with input masks, validation, and numeric mode, Pushrod 4.5 [#52](https://github.com/KenSuenobu/rust-pushrod/issues/52) List view, Pushrod 4.9 [#92](https://github.com/KenSuenobu/rust-pushrod/issues/92) Table view

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/filter-field.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#277). `pushrod-extra-widgets/src/filter_field.rs`: `FilterField::bind(view)` (or `new` and `set_view`), with `.at`, `.size`, `.placeholder`, `.columns`, `.matcher`, and `.no_match_text`, and `filter` to hand its `Filter` to `FilteredList`, `FilteredTable`, or `FilteredTree`, which wrap a view's model or source and show only the rows that match (a tree keeps the parents of a match, and the field opens them); the `"field"` part is `TextField::search`; Down moves the focus into the view; when nothing matches the view shows one row with the message. Emits `FilterChanged { id, text, matches }` (`on_filter_change`, `FilterFieldCallbacks`); registered as `extra.filter_field` (`view`, `no_match_text`). Not done: highlighting the matched text. Showcase: the Filter Field page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/filter_field.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/filter-field.md`.

### 4.11: Rule editor (query builder)

*Issue [#279](https://github.com/KenSuenobu/rust-pushrod/issues/279)* · *Extra widgets 3: specialized views and assistants*

**Widget roadmap:** [`docs/extra-widgets/rule-editor.md`](extra-widgets/rule-editor.md)

**Problem Statement.** Smart folders, mail filters, and advanced search all let users build conditions without writing a query language.

**Solution / Scope.** `RuleEditor { fields }`: a header choice "Match All / Any of the following" and one row per rule: a field choice, an operator choice suited to the field's type (contains, is, before, greater than, ...), and a value editor (text, number, date 3.2, or choice), with + and - glyph buttons. Nested groups optional. `rules()` returns a plain data structure the application evaluates; serializable with serde.

*Ideas from:* macOS NSPredicateEditor and NSRuleEditor (smart folders), mail-filter editors in KDE and GTK applications, Windows advanced search. Names and behavior are Pushrod's own.

![xw-4.11-1.png](mockups/xw-4.11-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `RulesChanged { id }` | Any rule added, removed, or edited | `on_rules_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Operators follow the field's type
- Add, remove, and optional nested groups
- Rules returned as plain, serializable data

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 3.2 ([#91](https://github.com/KenSuenobu/rust-pushrod/issues/91)); Pushrod: Pushrod 3.6 [#44](https://github.com/KenSuenobu/rust-pushrod/issues/44) Choice button: pop-up list and click-to-cycle modes, Pushrod 2.6 [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) Text field: single-line entry with input masks, validation, and numeric mode, Pushrod 2.2 [#28](https://github.com/KenSuenobu/rust-pushrod/issues/28) Glyph button (small single-character button), Pushrod 5.6 [#117](https://github.com/KenSuenobu/rust-pushrod/issues/117) Row and column layouts

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/rule-editor.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#279). `pushrod-extra-widgets/src/rule_editor.rs`: `RuleEditor::new(fields)` with `.at`, `.size`, and `.groups`, `rules` and `set_rules` for the conditions, and `fields` and `set_fields`; `Field::text`, `number`, `date`, and `choice`; a line "Match All / Any of the following:" and a row per rule with a field choice, an operator choice that follows the field's kind (`FieldKind::operators`), a value editor (a text field, a number field, a `DatePicker`, or a choice of the field's options), and `-` and `+` glyph buttons; choosing another field starts the rule over; `-` on the only rule starts it over; with `.groups(true)`, Alt-click on `+` adds a nested group, "Any of the following", whose line has its own All / Any choice and `-` and `+`. `rules()` returns a `RuleGroup` of `RuleItem`s (`Rule`, with `Operator` and `Value`), all serializable with serde (dates as `"YYYY-MM-DD"`). Emits `RulesChanged { id }` (`on_rules_change`, `RuleEditorCallbacks`); registered as `extra.rule_editor` (`fields`, `groups`). Not done: a scroll bar when the rows are taller than the rule editor. Showcase: the Rule Editor page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/rule_editor.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/rule-editor.md`.

### 4.12: Image viewer (zoom and pan)

*Issue [#280](https://github.com/KenSuenobu/rust-pushrod/issues/280)* · *Extra widgets 3: specialized views and assistants*

**Widget roadmap:** [`docs/extra-widgets/image-viewer.md`](extra-widgets/image-viewer.md)

**Problem Statement.** Showing a photo or diagram larger than its space needs zoom and pan; the standard image widget only fits or tiles.

**Solution / Scope.** `ImageViewer { image }`: the image in a container (Pushrod 5.3) with scroll bars. Zoom modes: fit, fill, actual size, or a factor; Ctrl+wheel or +/- zoom around the pointer; dragging pans (hand cursor, Pushrod 9.9); double-click toggles fit and 100%. Optional zoom choice and percentage in a small bar. Large images are drawn in tiles so the texture stays within GPU limits.

*Ideas from:* Qt QGraphicsView image viewers, GTK GtkPicture in a scrolled window, macOS image views in Preview, KDE Gwenview. Names and behavior are Pushrod's own.

![xw-4.12-1.png](mockups/xw-4.12-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `ZoomChanged { id, factor }` | Zoom changed | `on_zoom_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Fit, fill, 100%, and zoom around the pointer
- Drag to pan
- Tiled drawing for large images

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 2.7 [#33](https://github.com/KenSuenobu/rust-pushrod/issues/33) Image widget, Pushrod 5.3 [#58](https://github.com/KenSuenobu/rust-pushrod/issues/58) Container: a scrollable viewport onto fixed-size content, Pushrod 9.4 [#96](https://github.com/KenSuenobu/rust-pushrod/issues/96) Reusable input controllers: click, drag, scroll, hover, long-press, key, Pushrod 9.9 [#101](https://github.com/KenSuenobu/rust-pushrod/issues/101) Pointer cursor per widget

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/image-viewer.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#280). `pushrod-extra-widgets/src/image_viewer.rs`: `ImageViewer::new(image)` with `.at`, `.size`, `.zoom_mode`, and `.zoom_bar`; `ZoomMode` (`Fit`, `Fill`, `Actual`, `Factor`); a `Container` part for the scroll bars, and a `ChoiceButton` part and a percentage in the optional bar; Ctrl+wheel, `+`, and `-` zoom around the pointer (or the middle), a drag pans with the hand pointer, and a double-click toggles fit and 100%; only the visible part of the picture is drawn, in tiles of at most 2048 pixels. Emits `ZoomChanged { id, factor }` (`on_zoom_change`, `ImageViewerCallbacks`); registered as `extra.image_viewer` (`image`, `zoom_mode`, `zoom`, `zoom_bar`). Showcase: the Image Viewer page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/image_viewer.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/image-viewer.md`.

### 4.13: Log view (append-only output)

*Issue [#303](https://github.com/KenSuenobu/rust-pushrod/issues/303)* · *Extra widgets 1: crate and Chassis widgets*

**Widget roadmap:** [`docs/extra-widgets/log-view.md`](extra-widgets/log-view.md)

**Problem Statement.** Build output, test runs, and application logs arrive line by line, thousands of lines long. A text area is built for editing, not for appending fast and trimming old lines. Chassis needs this for Build and Run.

**Solution / Scope.** `LogView { max_lines }`: `append(line, level)` adds a line (levels: plain, info, warning, error; warnings and errors get a marker in the left margin and bold text, not color alone). Only visible lines are drawn. The view follows the tail while scrolled to the bottom and stops following when the user scrolls up (a "Jump to end" glyph appears). Old lines beyond `max_lines` are dropped. Lines can be selected and copied; `on_activate` reports a double-clicked line (to jump to `file:line`). Optional timestamps and wrapping.

*Ideas from:* Output panels in VS Code and Qt Creator, Dear ImGui's console and log examples, plain-text log widgets in Qt. Names and behavior are Pushrod's own.

![xw-4.13-1.png](mockups/xw-4.13-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `Activated { id, line }` | A line double-clicked | `on_activate(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Appending 100,000 lines stays responsive; old lines trimmed
- Follows the tail unless the user scrolled up
- Select and copy; levels marked without relying on color

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 5.3 [#58](https://github.com/KenSuenobu/rust-pushrod/issues/58) Container: a scrollable viewport onto fixed-size content, Pushrod 1.18 [#111](https://github.com/KenSuenobu/rust-pushrod/issues/111) Text layout engine: Parley for shaping, bidi, line breaking, and font fallback (with an SDL2 compatibility gate), Pushrod 3.1 [#39](https://github.com/KenSuenobu/rust-pushrod/issues/39) Scroll bar

**Used by Chassis:** Chassis 6.2 [#196](https://github.com/KenSuenobu/rust-pushrod/issues/196) Build and run, Chassis 9.7 [#318](https://github.com/KenSuenobu/rust-pushrod/issues/318) Assistant activity, review mode, and safety.

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/log-view.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#303). `pushrod-extra-widgets/src/log_view.rs`: `LogView::new(max_lines)` with `.at`, `.size`, `.timestamps`, and `.wrap`; `append` / `append_stamped` with `LogLevel` (`Plain`, `Info`, `Warning`, `Error`), `clear`, `select`, `selected_text`, `scroll_to`, `jump_to_end`; part `scroll` (a standard `ScrollBar`); only the lines in view are drawn; follows the tail until scrolled up, with a Jump to end button; warnings and errors have a margin marker and bold text; `LineActivated { id, line, text }` custom event with `on_line_activate` (`LogViewCallbacks`, named so because `Engine::on_activate` already exists); registered as `extra.log_view` (`max_lines`, `wrap`, `timestamps`). Showcase: the Log View page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/log_view.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/log-view.md`.

### 4.14: Canvas view (zoomable surface of items)

*Issue [#304](https://github.com/KenSuenobu/rust-pushrod/issues/304)* · *Extra widgets 1: crate and Chassis widgets*

**Widget roadmap:** [`docs/extra-widgets/canvas-view.md`](extra-widgets/canvas-view.md)

**Problem Statement.** Diagram editors, node graphs, floor plans, and form designers all place items on a large surface, select them, and move them. It is the base for a graph view, and Chassis's design surface is one.

**Solution / Scope.** `CanvasView { content_size, zoom, grid }`: items are widgets or `CanvasItem`s (custom-painted shapes) at content coordinates inside a container (Pushrod 5.3). Wheel scrolls, Ctrl+wheel zooms around the pointer, middle-drag or Space-drag pans. Optional grid (dots or lines) and snapping. Click selects (Shift or Ctrl extends), dragging on empty space draws a dotted rubber band, dragging a selection moves it (live or outline, Pushrod 10.1); arrow keys nudge. Hit-testing and z-order are the canvas's; what an item means is the application's. `connectors` draw straight or right-angled lines between items for graphs. Only visible items are painted.

*Ideas from:* Tk's Canvas, Qt's Graphics View, JavaFX's scene graph, the node canvases of egui and Dear ImGui add-ons. Names and behavior are Pushrod's own.

![xw-4.14-1.png](mockups/xw-4.14-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `SelectionChanged { id }` | Selection changed | `on_selection_change(id, ..)` |
| `ItemsMoved { id, delta }` | A drag or nudge finished | `on_items_move(id, ..)` |
| `ViewChanged { id, zoom, offset }` | Zoom or pan | `on_view_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Pan and zoom around the pointer
- Click, extend, and rubber-band selection; move with snapping
- Widgets and custom-painted items; connectors between items
- Only visible items are painted

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 5.3 [#58](https://github.com/KenSuenobu/rust-pushrod/issues/58) Container: a scrollable viewport onto fixed-size content, Pushrod 9.4 [#96](https://github.com/KenSuenobu/rust-pushrod/issues/96) Reusable input controllers: click, drag, scroll, hover, long-press, key, Pushrod 1.8 [#23](https://github.com/KenSuenobu/rust-pushrod/issues/23) Edit the widget tree at run time: remove, reparent, reorder, Pushrod 2.10 [#36](https://github.com/KenSuenobu/rust-pushrod/issues/36) Custom paint widget (closure-drawn)

**Used by Chassis:** Chassis 3.1 [#178](https://github.com/KenSuenobu/rust-pushrod/issues/178) Design surface.

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/canvas-view.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#304). `pushrod-extra-widgets/src/canvas_view.rs`: `CanvasView::new(content_size)` with `.zoom`, `.grid(CanvasGrid::None | Dots { spacing } | Lines { spacing })`, `.snap`, `.scroll_bars`, `.item(bounds, widget)`, and `.connector(from, to, ConnectorStyle::Straight | RightAngle)`. A composite of a core `Container` (each item is a child widget of its content, at content coordinates times the zoom) and an overlay that draws the corner handles, the dotted rubber band, and the outlines of an outline-mode drag; the canvas itself draws the visible grid, the connectors, and the border. Items are any widget or a `CanvasItem` (closure-painted, told the zoom; `CanvasItem::labeled` is the gray labelled box); the canvas takes every press, so items are selected and moved, never operated. Wheel scrolls (Shift sideways), Ctrl+wheel zooms around the pointer, middle-drag or Space-drag pans; click selects, Shift or Ctrl extends, a drag on empty space bands; dragging moves the selection live or as outlines (the widget's or the engine's drawing mode), snapped to the grid; arrow keys nudge; Escape cancels. Items outside the viewport are hidden, so never painted. `bring_to_front` / `send_to_back` set the stacking order. Standard `SelectionChanged { id }`, custom `ItemsMoved { id, delta }` and `ViewChanged { id, zoom, offset }`; `CanvasViewCallbacks::on_items_move`, `on_view_change`; registered as `extra.canvas_view` (`content_width`, `content_height`, `zoom`, `grid`, `grid_spacing`, `snap`). Showcase: the Canvas View page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/canvas_view.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/canvas-view.md`.

### 4.15: Rich text view (formatted, read-only)

*Issue [#308](https://github.com/KenSuenobu/rust-pushrod/issues/308)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/rich-text-view.md`](extra-widgets/rich-text-view.md)

**Problem Statement.** Help pages, release notes, license text, and error explanations need a little structure. Plain labels can't show a heading, a list, or a link in a sentence.

**Solution / Scope.** `RichTextView::markdown(text)` or `::spans(...)`: headings (larger, bold), paragraphs with bold, italic, and `code` spans, bulleted and numbered lists, code blocks in a monospaced font, horizontal rules, and links (underlined; `LinkActivated` or open in the browser like the link label, Pushrod 2.22). Wraps to its width and scrolls in a container; text can be selected and copied. A deliberately small subset: no tables, images optional, no HTML. Markdown is parsed with `pulldown-cmark`; drawing uses the text layout's styled runs (Pushrod 1.18).

*Ideas from:* Qt's text browser, GTK's text view with tags, Tk's text widget, Markdown viewers for egui, WinUI, and Flutter. Names and behavior are Pushrod's own.

![xw-4.15-1.png](mockups/xw-4.15-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `LinkActivated { id, url }` | A link clicked | `on_link_activate(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Headings, emphasis, lists, code, rules, and links render and wrap
- Select and copy
- Links emit an event or open in the browser

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 1.18 [#111](https://github.com/KenSuenobu/rust-pushrod/issues/111) Text layout engine: Parley for shaping, bidi, line breaking, and font fallback (with an SDL2 compatibility gate), Pushrod 1.27 [#290](https://github.com/KenSuenobu/rust-pushrod/issues/290) Wrapped text: multi-line labels that reflow, Pushrod 5.3 [#58](https://github.com/KenSuenobu/rust-pushrod/issues/58) Container: a scrollable viewport onto fixed-size content, Pushrod 2.22 [#126](https://github.com/KenSuenobu/rust-pushrod/issues/126) Link label

**Used by Chassis:** Chassis 9.9 [#320](https://github.com/KenSuenobu/rust-pushrod/issues/320) Assistant drawer: chat inside Chassis.

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/rich-text-view.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#308). `pushrod-extra-widgets/src/rich_text_view.rs`: `RichTextView::markdown(text)`, `::spans(spans)`, and `::blocks(blocks)` with `.at`, `.size`, `.font`, `.code_font`, and `.open_links`; `parse_markdown` (with `pulldown-cmark`) keeps headings, paragraphs, bold, italic, `code` spans, bulleted and numbered lists, code blocks, rules, and links, drops HTML and tables, and shows an image's alternative text; `Span` (`bold`, `italic`, `code`, `link`) and `Block`; text wraps at spaces to the width, measured with the painter, and scrolls with the wheel, keys, and part `scroll` (a standard `ScrollBar`); drag, Shift-click, and Ctrl+A select, Ctrl+C copies; a clicked link posts `LinkActivated { id, url }` (`on_link_activate`, `RichTextViewCallbacks`) and, while `open_links` is on, opens in the browser unless the callback calls `Ui::cancel_open_url`; registered as `extra.rich_text_view` (`markdown`, `open_links`). Showcase: the Rich Text View page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/rich_text_view.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/rich-text-view.md`.

### 4.16: Charts: line, bar, area, and donut

*Issue [#474](https://github.com/KenSuenobu/rust-pushrod/issues/474)* · *Extra widgets 3: specialized views and assistants*

**Widget roadmap:** [`docs/extra-widgets/charts.md`](extra-widgets/charts.md)

**Problem Statement.** Dashboards, reports, and monitoring tools need charts, and there is nothing in Pushrod to draw one; applications fall back to images made elsewhere.

**Solution / Scope.** `Chart` with `LineSeries`, `BarSeries` (grouped or stacked), `AreaSeries`, and `DonutChart`: axes with readable tick values, labels, light gridlines, and a legend. Each series also gets a marker or fill pattern (solid, hollow, dark, light, dithered), so charts read in monochrome and for color-blind users. Hovering shows the value in a tooltip (Pushrod 2.13); series longer than the plot's width are reduced to one point per pixel column with min and max kept; charts export through Pushrod's render-to-image (Pushrod 1.35, #473); the accessibility description lists series and values, and a data table view can be toggled.

*Ideas from:* Qt Charts, Swift Charts, Excel's chart types, Edward Tufte's data-ink guidance. Names and behavior are Pushrod's own.

![xw-4.16-1.png](mockups/xw-4.16-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `PointClicked { id, series, index }` | A point or bar is clicked | `on_point_click(id, ..)` |
| `SliceClicked { id, index }` | A donut slice is clicked | `on_slice_click(id, ..)` |
| `PointHovered { id, series, index }` | Hover over a value | `on_point_hover(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Line, bar, area, and donut charts as in the mockup
- Series distinguishable in pure black and white
- Hover tooltips and click events
- 100,000 points draw in under 16 ms
- Export to PNG
- Values readable by screen readers

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 2.10 [#36](https://github.com/KenSuenobu/rust-pushrod/issues/36) Custom paint widget (closure-drawn), Pushrod 2.13 [#77](https://github.com/KenSuenobu/rust-pushrod/issues/77) Tooltips

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/charts.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#474). `pushrod-extra-widgets/src/charts.rs` (with `charts/scale.rs`, `charts/draw.rs`, and `charts/donut.rs`): `Chart::new()` with `.categories`, `.series` (a `LineSeries`, `BarSeries`, or `AreaSeries`), `.stacked`, `.legend`, `.range`, and `.table`; `DonutChart::new()` with `.slice`, `.legend`, and `.table`. The value axis has ticks 1, 2, or 5 times a power of ten apart, with labels and gridlines. Each line gets a `Marker` (filled or hollow) and each bar series, area, and slice a `Fill` (solid, dark, light, dithered, hollow), so series differ without color; `.marker`, `.fill`, and `.color` choose one. The value under the pointer is the widget's tooltip (`Oct: 30 orders`). A series longer than the plot is wide is reduced to one entry per pixel column, with the column's smallest and largest values kept. Charts export through `Engine::render_to_image` and `Image::save_png`. The accessibility description lists every series and value, and `set_table` shows the values as a table. Emits `PointClicked`, `PointHovered`, and `SliceClicked` (`ChartCallbacks`); registered as `extra.charts` and `extra.donut_chart`. Showcase: the Charts page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/charts.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/charts.md`.

## Epic 5: Panels and navigation ([#250](https://github.com/KenSuenobu/rust-pushrod/issues/250))

Drawer, accordion, sidebar, document tabs, dock layout.

**Problem.** Larger windows organize their content with collapsible side panels, one-open-at-a-time sections, a sidebar of sections, and tabs for open documents that close and reorder.

**Scope.** Panels built on the split view, expander, list view, stack layout, and tab view.

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| 5.1 ([#257](https://github.com/KenSuenobu/rust-pushrod/issues/257)) | Drawer (collapsible side panel) | A side panel with a title bar that collapses to a thin strip and remembers its width. | `chassis`, `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X1 | S | `pushrod-extra-widgets/src/drawer.rs (new)`, `pushrod-docs` |
| 5.2 ([#265](https://github.com/KenSuenobu/rust-pushrod/issues/265)) | Accordion (one section open at a time) | A stack of titled sections where opening one closes the others. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/accordion.rs (new)`, `pushrod-docs` |
| 5.3 ([#266](https://github.com/KenSuenobu/rust-pushrod/issues/266)) | Sidebar (navigation list) | A list of sections with icons and headings that switches the page beside it. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/sidebar.rs (new)`, `pushrod-docs` |
| 5.4 ([#281](https://github.com/KenSuenobu/rust-pushrod/issues/281)) | Document tabs (closable and reorderable) | A tab bar for open documents: close buttons, a modified mark, drag to reorder, and overflow. | `extra-widgets`, `parallelizable`, `size/M`, `widget` | Y | N | X3 | M | `pushrod-extra-widgets/src/document_tabs.rs (new)`, `pushrod-docs` |
| 5.5 ([#476](https://github.com/KenSuenobu/rust-pushrod/issues/476)) | Dock layout: tabbed panes that can be rearranged and pulled out | Tabbed panes around a central area that users can move to any side, group, or float in their own window. | `extra-widgets`, `parallelizable`, `size/L`, `widget` | Y | N | X3 | L | `pushrod-extra-widgets/src/dock_layout.rs (new)`, `pushrod-docs` |

### 5.1: Drawer (collapsible side panel)

*Issue [#257](https://github.com/KenSuenobu/rust-pushrod/issues/257)* · *Extra widgets 1: crate and Chassis widgets*

**Widget roadmap:** [`docs/extra-widgets/drawer.md`](extra-widgets/drawer.md)

**Problem Statement.** Chassis's project and inspector drawers, and the sidebars of many tools, are the same: a resizable panel on one side of a split view that can be hidden to give the work area more room.

**Solution / Scope.** `Drawer { side, title, content, collapsed }`: a pane of a split view (Pushrod 3.9) with a title bar holding the title and a collapse glyph button. Collapsed, it becomes a narrow strip with the title drawn vertically; click or a shortcut (an action, Pushrod 9.5) expands it to its previous width. No animation. Width and collapsed state can be saved and restored by the application.

*Ideas from:* macOS NSDrawer and collapsible split-view sidebars, Delphi TSplitView, Qt QDockWidget, libadwaita's overlay split view. Names and behavior are Pushrod's own.

![xw-5.1-1.png](mockups/xw-5.1-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `Collapsed { id }` / `Expanded { id }` | Collapse or expand | `on_toggle(id, ..)` |
| `Resized { id, width }` | Divider dragged | `on_resize(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Collapses to a strip and restores its width
- Left, right, and bottom sides
- Toggle by button and action shortcut

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 3.9 [#47](https://github.com/KenSuenobu/rust-pushrod/issues/47) Split view (panes with draggable dividers), Pushrod 2.2 [#28](https://github.com/KenSuenobu/rust-pushrod/issues/28) Glyph button (small single-character button), Pushrod 9.5 [#97](https://github.com/KenSuenobu/rust-pushrod/issues/97) Actions and keyboard shortcuts: shared commands for menus, toolbars, and buttons

**Used by Chassis:** Chassis 2.3 [#173](https://github.com/KenSuenobu/rust-pushrod/issues/173) Project drawer, Chassis 4.1 [#186](https://github.com/KenSuenobu/rust-pushrod/issues/186) Inspector drawer, Chassis 9.7 [#318](https://github.com/KenSuenobu/rust-pushrod/issues/318) Assistant activity, review mode, and safety, Chassis 9.9 [#320](https://github.com/KenSuenobu/rust-pushrod/issues/320) Assistant drawer: chat inside Chassis.

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Status:** done (#257). `pushrod-extra-widgets/src/drawer.rs`: `Drawer::new(side, title, content)` with `.width`, `.min_width`, `.collapsed`; parts `header` (`DrawerHeader`: title bar, or the strip with the title drawn letter by letter), `toggle` (`GlyphButton` ← → ↓ ↑), `content`, `divider` (the split view's `SplitDivider`), and `work` (the work-area `Panel`); `DrawerSide::Left` / `Right` / `Bottom`; `get_width` / `set_width` / `is_collapsed` / `set_collapsed` to save and restore without events; `DrawerCollapsed` / `DrawerExpanded` / `DrawerResized { width }` custom events plus the standard `Toggled` (so `Engine::on_toggle` works), `DrawerCallbacks::on_resize` and `toggle_on_action`, `request_toggle` and `post_toggle`; registered as `extra.drawer` (`side`, `title`, `collapsed`, `width`). Showcase: the Drawer page in `pushrod-extra-showcase`, with Ctrl+D (a "Toggle drawers" action). Tests: `pushrod-extra-widgets/tests/drawer.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/drawer.md`.

**Documentation.** `pushrod-docs/docs/extra-widgets/drawer.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

### 5.2: Accordion (one section open at a time)

*Issue [#265](https://github.com/KenSuenobu/rust-pushrod/issues/265)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/accordion.md`](extra-widgets/accordion.md)

**Problem Statement.** Tool boxes and option panels with many sections fit in a narrow column when only one section is open at a time.

**Solution / Scope.** `Accordion { sections }`: expanders (Pushrod 3.10) in a column layout (Pushrod 5.6) where opening a section collapses the open one (or, with `multiple(true)`, behaves like independent expanders). The open section fills the remaining height and scrolls its content. Keyboard: Up/Down between headers, Space or Return opens.

*Ideas from:* Qt QToolBox, Delphi TCategoryPanelGroup, MUI register-style groups, the side panels of many design tools. Names and behavior are Pushrod's own.

![xw-5.2-1.png](mockups/xw-5.2-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `SectionChanged { id, index }` | A section opened | `on_section_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Opening one closes the others (or multiple mode)
- Open section fills the height
- Keyboard navigation between headers

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 3.10 [#90](https://github.com/KenSuenobu/rust-pushrod/issues/90) Expander (collapsible section), Pushrod 5.6 [#117](https://github.com/KenSuenobu/rust-pushrod/issues/117) Row and column layouts

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/accordion.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#265). `pushrod-extra-widgets/src/accordion.rs`: `Accordion::new(titles)` with `.multiple`, `.open`, `.at`, and `.size`, plus `set_open`, `is_open`, and `content`; parts `header:N` and `section:N` (a `Container`); posts `SectionChanged { id, index }` (`on_section_change`, `AccordionCallbacks`); registered as `extra.accordion` (`sections`, `multiple`, `open`). The headers are drawn by the accordion, to match the mockup, rather than being `Expander`s. Showcase: the Accordion page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/accordion.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/accordion.md`.

### 5.3: Sidebar (navigation list)

*Issue [#266](https://github.com/KenSuenobu/rust-pushrod/issues/266)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/sidebar.md`](extra-widgets/sidebar.md)

**Problem Statement.** Settings windows and multi-page tools switch pages from a list of sections on the left, more scalable than tabs when there are many.

**Solution / Scope.** `Sidebar { items }`: a list view (Pushrod 4.5) of items with an icon, a label, and an optional count, grouped under non-selectable heading rows. Bound to a stack layout (Pushrod 5.9) so selecting an item shows its page. Optional filter field (4.10) for long lists.

*Ideas from:* macOS source lists, GTK GtkStackSidebar, KDE KPageWidget's list mode, libadwaita's sidebar, Windows navigation panes. Names and behavior are Pushrod's own.

![xw-5.3-1.png](mockups/xw-5.3-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `SelectionChanged { id, index }` | Item chosen | `on_selection_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Headings, icons, and counts
- Bound to a stack layout
- Keyboard navigation

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 4.5 [#52](https://github.com/KenSuenobu/rust-pushrod/issues/52) List view, Pushrod 5.9 [#120](https://github.com/KenSuenobu/rust-pushrod/issues/120) Stack layout (one child visible at a time)

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/sidebar.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#266). `pushrod-extra-widgets/src/sidebar.rs`: `Sidebar::new(items)` of `SidebarItem::new` and `::heading` (with `.icon` and `.count`), with `.stack`, `.filter_field`, `.at`, and `.size`, plus `selected`, `select`, and `set_count`; parts `filter`, `list`, and `scroll`; emits `SelectionChanged { id }` (`on_selection_change`) and posts `SelectionChanged { id, index }`; registered as `extra.sidebar` (`items`, `selected`, `filter`). The rows are drawn by the sidebar rather than a list view, which has one row height, no headings, and no counts. Showcase: the Sidebar page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/sidebar.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/sidebar.md`.

### 5.4: Document tabs (closable and reorderable)

*Issue [#281](https://github.com/KenSuenobu/rust-pushrod/issues/281)* · *Extra widgets 3: specialized views and assistants*

**Widget roadmap:** [`docs/extra-widgets/document-tabs.md`](extra-widgets/document-tabs.md)

**Problem Statement.** Editors keep many documents open. The standard tab view switches fixed pages; documents need closing, reordering, a modified mark, and a way to reach tabs that don't fit.

**Solution / Scope.** `DocumentTabs { tabs }` builds on the tab view (Pushrod 4.4): each tab has a close glyph (shown on hover and on the active tab) and a dot when modified. Drag to reorder (Pushrod 9.8); middle-click closes; a context menu (Pushrod 2.19) offers Close, Close Others, and Close to the Right. When tabs don't fit, scroll arrows and a menu listing all tabs appear. Closing asks the application first (`can_close`).

*Ideas from:* Qt QTabBar (closable, movable), GTK notebooks and libadwaita's tab bar, KDE editors, macOS window tabs, code editors. Names and behavior are Pushrod's own.

![xw-5.4-1.png](mockups/xw-5.4-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `TabActivated { id, index }` | Tab chosen | `on_tab_activate(id, ..)` |
| `CloseRequested { id, index }` | Close clicked | `on_close_request(id, ..)` |
| `TabMoved { id, from, to }` | Tab dragged | `on_tab_move(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Close buttons, modified marks, middle-click close
- Drag to reorder and context menu
- Overflow arrows and tab list menu

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 4.4 [#51](https://github.com/KenSuenobu/rust-pushrod/issues/51) Tab view, Pushrod 9.8 [#100](https://github.com/KenSuenobu/rust-pushrod/issues/100) Drag and drop within the application, Pushrod 2.19 [#88](https://github.com/KenSuenobu/rust-pushrod/issues/88) Context menus, Pushrod 2.11 [#37](https://github.com/KenSuenobu/rust-pushrod/issues/37) Menu bar and drop-down menus (drawn by Pushrod)

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/document-tabs.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#281). `pushrod-extra-widgets/src/document_tabs.rs`: `DocumentTabs::new(titles)` with `.at` and `.size`; `add_tab`, `remove_tab`, `set_title`, `set_active`, `set_modified`, `overflows`, and `tab_rect`; a × on the active and hovered tab and a dot on a modified one, middle-click close, drag to reorder, a context menu (Close, Close Others, Close to the Right), and ◀ ▶ ▼ buttons with a tab list when the tabs overflow; Ctrl+Tab cycles the tabs. The bar never closes a tab itself: the application's `can_close` answers `CloseRequested` with `remove_tab`. A `page` part (a `Panel`) holds the editor and a `menu` part the menus. Emits `TabActivated { id, index }` (`on_tab_activate`), `CloseRequested { id, index }` (`on_tab_close_request`, since `Engine::on_close_request` is the window's), and `TabMoved { id, from, to }` (`on_tab_move`), all in `DocumentTabsCallbacks`; registered as `extra.document_tabs` (`tabs`, `active`, `modified`). Showcase: the Document Tabs page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/document_tabs.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/document-tabs.md`.

### 5.5: Dock layout: tabbed panes that can be rearranged and pulled out

*Issue [#476](https://github.com/KenSuenobu/rust-pushrod/issues/476)* · *Extra widgets 3: specialized views and assistants*

**Widget roadmap:** [`docs/extra-widgets/dock-layout.md`](extra-widgets/dock-layout.md)

**Problem Statement.** Tool-heavy applications (editors, IDEs, analysis tools) need panes users can arrange: group them as tabs, move them to another side, or pull one out into its own window. Split views and drawers can't be rearranged by the user.

**Solution / Scope.** `DockLayout` holds tabbed pane groups on any side or in the center (tabs from document tabs, 5.4). Dragging a tab shows drop guides (center, left, right, top, bottom) and a dithered preview of where it will land; dropping outside the window floats it in its own window (Pushrod 1.16). Panes can be closed, hidden, and restored from a menu; the layout is saved and restored (Pushrod 1.32, #467), keyed by pane names; Ctrl+Tab cycles panes and every pane can be reached and moved with the keyboard.

*Ideas from:* Qt dock widgets, Visual Studio and JetBrains tool windows, Delphi docking. Names and behavior are Pushrod's own.

![xw-5.5-1.png](mockups/xw-5.5-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `PaneMoved { id, pane, to }` | A pane is dropped in a new place | `on_pane_move(id, ..)` |
| `PaneFloated { id, pane }` | A pane is pulled out | `on_pane_float(id, ..)` |
| `PaneClosed { id, pane }` | A pane is closed | `on_pane_close(id, ..)` |
| `DockPreview { id, target }` | While dragging over a drop guide | (none) |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Tab, move, and float panes
- Drop guides and dithered preview as in the mockup
- Layout restored on the next launch
- Keyboard access to every pane

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 5.4 ([#281](https://github.com/KenSuenobu/rust-pushrod/issues/281)); Pushrod: Pushrod 3.9 [#47](https://github.com/KenSuenobu/rust-pushrod/issues/47) Split view (panes with draggable dividers), Pushrod 9.8 [#100](https://github.com/KenSuenobu/rust-pushrod/issues/100) Drag and drop within the application, Pushrod 1.16 [#82](https://github.com/KenSuenobu/rust-pushrod/issues/82) Multiple windows: separate OS windows, each with its own engine

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/dock-layout.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#476). `pushrod-extra-widgets/src/dock_layout.rs` (with `dock_layout/plan.rs` and `dock_layout/chrome.rs`): `DockLayout::new()` with `.at`, `.size`, `.pane(Pane::new(name, title).area(..).closable(..))`, and `.area_size`. Five areas (`DockArea`: left, right, top, bottom, center), each a group of tabs; `dock_pane`, `float_pane`, `hide_pane`, `close_pane`, `show_pane`, `activate`, `place` (`PanePlace`), `docked`, `active`, `hidden_panes`, `content`, `tab_rect`, `float_rect`, and `set_area_size`. Dragging a tab shows five drop guides and a dithered preview; a drop on a guide or a strip docks the pane, and a drop outside the layout floats it in a frame the layout draws, which is moved by its title bar. The gaps between areas resize them. A menu (right-click or the Menu key) docks, floats, hides, closes, and shows hidden panes; Ctrl+Tab goes from pane to pane and Ctrl+Shift+arrow docks one. The layout implements `Persist`, keyed by pane name. Emits `PaneMoved`, `PaneFloated`, `PaneClosed` (`DockLayoutCallbacks`), `DockPreview`, `PaneActivated`, `PaneHidden`, and `PaneRestored`; registered as `extra.dock_layout` (`panes`, `closable`). Showcase: the Dock Layout page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/dock_layout.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/dock-layout.md`.

## Epic 6: Dialogs and assistants ([#251](https://github.com/KenSuenobu/rust-pushrod/issues/251))

Input, progress, and task dialogs, wizard, settings and about dialogs, find bar, shortcuts editor, toasts.

**Problem.** Every toolkit ships a few ready-made dialogs that applications would otherwise build by hand, each slightly differently.

**Scope.** One-call dialogs and reusable assistants, built from standard widgets and Pushrod's modal dialogs, each returning its result through a completion closure.

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| 6.1 ([#267](https://github.com/KenSuenobu/rust-pushrod/issues/267)) | Input dialog (ask for one value) | A one-call modal dialog asking for a single text, number, or choice. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/input_dialog.rs (new)`, `pushrod-docs` |
| 6.2 ([#268](https://github.com/KenSuenobu/rust-pushrod/issues/268)) | Progress dialog | A modal dialog with a message, a progress bar, and Cancel, for long tasks. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/progress_dialog.rs (new)`, `pushrod-docs` |
| 6.3 ([#269](https://github.com/KenSuenobu/rust-pushrod/issues/269)) | Task dialog (alert with details and options) | An alert with a main instruction, expandable details, a "don't ask again" box, and command choices. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/task_dialog.rs (new)`, `pushrod-docs` |
| 6.4 ([#282](https://github.com/KenSuenobu/rust-pushrod/issues/282)) | Wizard (step-by-step assistant) | Pages shown one at a time with Back, Next, and Finish, and a list of steps. | `extra-widgets`, `parallelizable`, `size/M`, `widget` | Y | N | X3 | M | `pushrod-extra-widgets/src/wizard.rs (new)`, `pushrod-docs` |
| 6.5 ([#283](https://github.com/KenSuenobu/rust-pushrod/issues/283)) | Settings dialog | A sidebar of categories, a page per category, and OK, Cancel, and Apply. | `extra-widgets`, `parallelizable`, `size/M`, `widget` | Y | N | X3 | M | `pushrod-extra-widgets/src/settings_dialog.rs (new)`, `pushrod-docs` |
| 6.6 ([#284](https://github.com/KenSuenobu/rust-pushrod/issues/284)) | About dialog | The application's icon, name, version, copyright, website, and credits and license pages. | `extra-widgets`, `parallelizable`, `size/S`, `widget` | Y | N | X3 | S | `pushrod-extra-widgets/src/about_dialog.rs (new)`, `pushrod-docs` |
| 6.7 ([#285](https://github.com/KenSuenobu/rust-pushrod/issues/285)) | Find and replace bar | A bar with find and replace fields, match options, a match count, and next and previous. | `extra-widgets`, `parallelizable`, `size/M`, `widget` | Y | N | X3 | M | `pushrod-extra-widgets/src/find_bar.rs (new)`, `pushrod-docs` |
| 6.8 ([#286](https://github.com/KenSuenobu/rust-pushrod/issues/286)) | Keyboard shortcuts editor | A filterable table of actions and their shortcuts, edited with the shortcut field. | `extra-widgets`, `parallelizable`, `size/M`, `widget` | Y | N | X3 | M | `pushrod-extra-widgets/src/shortcuts_editor.rs (new)`, `pushrod-docs` |
| 6.9 ([#305](https://github.com/KenSuenobu/rust-pushrod/issues/305)) | Command palette | A pop-up search box listing every command; type a few letters, press Return, and it runs. | `chassis`, `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/M`, `widget` | Y | Y | X1 | M | `pushrod-extra-widgets/src/command_palette.rs (new)`, `pushrod-docs` |
| 6.10 ([#309](https://github.com/KenSuenobu/rust-pushrod/issues/309)) | Recent files menu | An Open Recent submenu that remembers the last files, with Clear and missing-file handling. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/S`, `widget` | Y | Y | X2 | S | `pushrod-extra-widgets/src/recent_files_menu.rs (new)`, `pushrod-docs` |
| 6.11 ([#477](https://github.com/KenSuenobu/rust-pushrod/issues/477)) | Toast notifications | Short-lived messages in a corner of the window, with an optional action such as Undo, that stack and clear themselves. | `extra-widgets`, `extra-widgets-mvp`, `parallelizable`, `size/M`, `widget` | Y | Y | X2 | M | `pushrod-extra-widgets/src/toasts.rs (new)`, `pushrod-docs` |

### 6.1: Input dialog (ask for one value)

*Issue [#267](https://github.com/KenSuenobu/rust-pushrod/issues/267)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/input-dialog.md`](extra-widgets/input-dialog.md)

**Problem Statement.** Asking for one value (a name for a new folder, a number of copies, one item from a list) shouldn't need a form file.

**Solution / Scope.** `InputDialog::text("New folder name", default)`, `::number(label, value, min, max)`, `::choice(label, items, editable)`: a modal dialog (Pushrod 6.7) with a message, the matching field (text field, spin box, or combo box), and OK/Cancel. OK is the default button and is disabled while a `validate` closure rejects the value. The completion closure receives `Option<value>`.

*Ideas from:* Qt QInputDialog, Motif prompt and selection dialogs (XmSelectionBox), KDE input dialogs, Delphi InputBox, Java JOptionPane. Names and behavior are Pushrod's own.

![xw-6.1-1.png](mockups/xw-6.1-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| (completion) | OK or Cancel | Completion closure `FnOnce(&mut S, &mut Ui, Option<T>)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Text, number, and choice forms
- Validation disables OK
- Completion receives None on Cancel

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 6.7 [#66](https://github.com/KenSuenobu/rust-pushrod/issues/66) Modal dialogs: run a form until a dismissing control is chosen, Pushrod 2.6 [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) Text field: single-line entry with input masks, validation, and numeric mode, Pushrod 4.2 [#49](https://github.com/KenSuenobu/rust-pushrod/issues/49) Spin box, Pushrod 4.6 [#53](https://github.com/KenSuenobu/rust-pushrod/issues/53) Combo box

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/input-dialog.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#267). `pushrod-extra-widgets/src/input_dialog.rs`: `InputDialog::text`, `::number`, and `::choice`, with `.title`, `.validate`, `.open`, and `value`; parts `title`, `message`, `field`, `cancel`, and `ok`; registered as `extra.input_dialog`. A choice that is not editable uses a `ChoiceButton`, since a `ComboBox` is always editable. Showcase: the Input Dialog page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/input_dialog.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/input-dialog.md`.

### 6.2: Progress dialog

*Issue [#268](https://github.com/KenSuenobu/rust-pushrod/issues/268)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/progress-dialog.md`](extra-widgets/progress-dialog.md)

**Problem Statement.** Every long task (export, import, copy) needs the same dialog, shown only if the task takes more than a moment.

**Solution / Scope.** `ProgressDialog::start(title, message)` returns a handle; the task calls `set_progress(fraction or None)` and `set_message(text)` from timers or idle callbacks (Pushrod 1.5). The dialog appears only after a short delay (default 0.5 s), so quick tasks never flash it. Cancel sets `cancelled()`; the task checks it and stops. `finish()` closes it. Optional estimated time remaining.

*Ideas from:* Qt QProgressDialog, KDE job progress dialogs, the Windows progress dialog, BeOS/Haiku BStatusBar windows. Names and behavior are Pushrod's own.

![xw-6.2-1.png](mockups/xw-6.2-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `CancelRequested { id }` | Cancel pressed | `on_cancel(id, ..)` and `cancelled()` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Delayed appearance for quick tasks
- Determinate and busy progress
- Cancel reported to the task

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 6.7 [#66](https://github.com/KenSuenobu/rust-pushrod/issues/66) Modal dialogs: run a form until a dismissing control is chosen, Pushrod 4.1 [#48](https://github.com/KenSuenobu/rust-pushrod/issues/48) Progress bar, Pushrod 1.5 [#21](https://github.com/KenSuenobu/rust-pushrod/issues/21) Timers and idle callbacks

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/progress-dialog.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#268). `pushrod-extra-widgets/src/progress_dialog.rs`: `ProgressDialog::start` returns a `ProgressHandle` with `set_progress`, `set_message`, `set_delay`, `set_time_left`, `cancelled`, and `finish`; `CancelRequested` and `on_cancel`; parts `title`, `message`, `bar`, `time`, and `cancel`; registered as `extra.progress_dialog`. Showcase: the Progress Dialog page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/progress_dialog.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/progress-dialog.md`.

### 6.3: Task dialog (alert with details and options)

*Issue [#269](https://github.com/KenSuenobu/rust-pushrod/issues/269)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/task-dialog.md`](extra-widgets/task-dialog.md)

**Problem Statement.** The standard alert covers a message and buttons. Real applications also need error details to copy, a "don't ask again" option, and choices that need a sentence each.

**Solution / Scope.** `TaskDialog { icon, instruction, message, details, check, commands, buttons }`: the main instruction in larger text, an optional message, an expander (Pushrod 3.10) with details in a read-only text area (with Copy), an optional check box ("Don't ask again"), and either buttons or command choices (a large button with a title and one-line description each). The completion closure receives the chosen command and the check box state.

*Ideas from:* Windows task dialogs and command links, Qt QMessageBox detailed text and check box, macOS NSAlert suppression and accessory views, GEM form_alert. Names and behavior are Pushrod's own.

![xw-6.3-1.png](mockups/xw-6.3-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| (completion) | A button or command chosen | Completion closure receives the choice and the check state |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Instruction, message, and copyable details
- Check box state returned
- Command choices with descriptions

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 2.9 [#35](https://github.com/KenSuenobu/rust-pushrod/issues/35) Alert dialog, Pushrod 3.10 [#90](https://github.com/KenSuenobu/rust-pushrod/issues/90) Expander (collapsible section), Pushrod 2.4 [#30](https://github.com/KenSuenobu/rust-pushrod/issues/30) Check box with indeterminate state, Pushrod 2.18 [#87](https://github.com/KenSuenobu/rust-pushrod/issues/87) Multi-line text area, Pushrod 6.7 [#66](https://github.com/KenSuenobu/rust-pushrod/issues/66) Modal dialogs: run a form until a dismissing control is chosen

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/task-dialog.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#269). `pushrod-extra-widgets/src/task_dialog.rs`: `TaskDialog` with `title`, `icon`, `message`, `details`, `check`, `command`, `button`, `default_choice`, `open`, `choice`, and `is_checked`; `TaskChoice`; registered as `extra.task_dialog`. Showcase: the Task Dialog page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/task_dialog.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/task-dialog.md`.

### 6.4: Wizard (step-by-step assistant)

*Issue [#282](https://github.com/KenSuenobu/rust-pushrod/issues/282)* · *Extra widgets 3: specialized views and assistants*

**Widget roadmap:** [`docs/extra-widgets/wizard.md`](extra-widgets/wizard.md)

**Problem Statement.** Setup, import, and export flows ask a few questions in order, and every toolkit ships the same assistant.

**Solution / Scope.** `Wizard { pages }`: a modal dialog (Pushrod 6.7) with an optional step list on the left (current step bold, completed steps checked), the page title and the page in a stack layout (Pushrod 5.9), and Back, Next, Finish, and Cancel. Each page can block Next until it is complete (`is_complete`) and can skip the next page (`next_page`). Finish runs on the last page; a summary page is optional.

*Ideas from:* GTK GtkAssistant, Qt QWizard, KDE KAssistantDialog, Windows wizards, Mac OS X setup assistants. Names and behavior are Pushrod's own.

![xw-6.4-1.png](mockups/xw-6.4-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `PageChanged { id, index }` | Back or Next | `on_page_change(id, ..)` |
| (completion) | Finish or Cancel | Completion closure receives finished or cancelled |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Back, Next, Finish, and Cancel with page validation
- Step list and conditional pages
- Summary page optional

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 5.9 [#120](https://github.com/KenSuenobu/rust-pushrod/issues/120) Stack layout (one child visible at a time), Pushrod 6.7 [#66](https://github.com/KenSuenobu/rust-pushrod/issues/66) Modal dialogs: run a form until a dismissing control is chosen, Pushrod 2.3 [#29](https://github.com/KenSuenobu/rust-pushrod/issues/29) Button behaviors: default, cancel, toggle, activate-on-press, dismiss dialog

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/wizard.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#282). `pushrod-extra-widgets/src/wizard.rs`: `Wizard::new(pages)` with `.title`, `.step_list`, and `.size`, opened with `Wizard::open` (completion gets `WizardOutcome::Finished` or `Cancelled`) or `Ui::open_modal` and `Wizard::outcome`; `WizardPage::new(step, title, content)` with `.is_complete` (keeps Next or Finish disabled, checked again whenever the page changes) and `.next_page` (skips ahead; Back retraces the way taken). The pages sit in a `Panel` with a `Stack` layout; the step list shows the current step bold, completed steps checked, and the rest gray; Finish takes Next's place on the last page, which may be a summary or the last question; Return presses Next or Finish, Escape cancels. Emits `PageChanged { id, index }` (`on_page_change`, `WizardCallbacks`); registered as `extra.wizard` (`title`, `pages`, `step_list`). Showcase: the Wizard page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/wizard.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/wizard.md`.

### 6.5: Settings dialog

*Issue [#283](https://github.com/KenSuenobu/rust-pushrod/issues/283)* · *Extra widgets 3: specialized views and assistants*

**Widget roadmap:** [`docs/extra-widgets/settings-dialog.md`](extra-widgets/settings-dialog.md)

**Problem Statement.** Almost every application has a settings window, and they all work the same: categories, pages of options, and Apply semantics.

**Solution / Scope.** `SettingsDialog { pages }`: a sidebar (5.3) or tabs, a page per category using a form layout (Pushrod 5.7), and OK, Cancel, Apply, and Restore Defaults. Each page reads from and writes to the application's settings through `load`/`apply` closures; Apply is enabled only when something changed. Optional search field that finds an option and shows its page.

*Ideas from:* KDE KPageDialog and KConfigDialog, libadwaita's preferences dialog, Windows property sheets, macOS Settings windows. Names and behavior are Pushrod's own.

![xw-6.5-1.png](mockups/xw-6.5-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `Applied { id }` | OK or Apply | `on_apply(id, ..)` |
| `DefaultsRestored { id, page }` | Restore Defaults | `on_restore_defaults(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Sidebar or tabs layout
- Apply enabled only on changes; OK applies and closes
- Restore Defaults per page and optional search

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 5.3 ([#266](https://github.com/KenSuenobu/rust-pushrod/issues/266)); Pushrod: Pushrod 5.9 [#120](https://github.com/KenSuenobu/rust-pushrod/issues/120) Stack layout (one child visible at a time), Pushrod 5.7 [#118](https://github.com/KenSuenobu/rust-pushrod/issues/118) Form layout: aligned label and field rows, Pushrod 6.7 [#66](https://github.com/KenSuenobu/rust-pushrod/issues/66) Modal dialogs: run a form until a dismissing control is chosen, Pushrod 4.4 [#51](https://github.com/KenSuenobu/rust-pushrod/issues/51) Tab view

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/settings-dialog.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#283). `pushrod-extra-widgets/src/settings_dialog.rs`: `SettingsDialog::new(pages)` with `.title`, `.layout` (`SettingsLayout::Sidebar`, a `Sidebar` beside a `Stack` of pages, or `SettingsLayout::Tabs`, a `TabView`), `.search`, and `.size`, opened with `SettingsDialog::open` (completion gets `SettingsOutcome::Accepted` or `Cancelled`) or `Ui::open_modal` with `SettingsDialog::outcome` and `SettingsDialog::apply_changes`; `SettingsPage::new(name)` with `.controls`, `.load`, `.apply`, `.defaults`, and `.keywords`. Apply is enabled only while a control's value on a page differs from what `load` or the last Apply left; OK applies and closes; Restore Defaults calls the shown page's `defaults`; the search shows the first page whose name, keywords, or control text matches. Emits `Applied { id }` (`on_apply`) and `DefaultsRestored { id, page }` (`on_restore_defaults`), `SettingsDialogCallbacks`; registered as `extra.settings_dialog` (`title`, `pages`, `layout`, `search`). Showcase: the Settings Dialog page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/settings_dialog.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/settings-dialog.md`.

### 6.6: About dialog

*Issue [#284](https://github.com/KenSuenobu/rust-pushrod/issues/284)* · *Extra widgets 3: specialized views and assistants*

**Widget roadmap:** [`docs/extra-widgets/about-dialog.md`](extra-widgets/about-dialog.md)

**Problem Statement.** Every application needs an About box, and the information is always the same.

**Solution / Scope.** `AboutDialog { icon, name, version, copyright, website, credits, license }`: icon and name centered, version and copyright below, the website as a link label (Pushrod 2.22), and Credits and License buttons that switch to scrolling text pages (Pushrod 2.18). Values can come from `Cargo.toml` with a `from_cargo!()` macro. Sample data in examples uses fictional placeholders.

*Ideas from:* GTK GtkAboutDialog, KDE's About dialog, the macOS standard about panel, Qt's about box, the Atari and Amiga "About" requesters. Names and behavior are Pushrod's own.

![xw-6.6-1.png](mockups/xw-6.6-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| (none) | Closed with OK or Escape | None |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Icon, name, version, copyright, and website
- Credits and license pages
- Values from Cargo metadata

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 6.7 [#66](https://github.com/KenSuenobu/rust-pushrod/issues/66) Modal dialogs: run a form until a dismissing control is chosen, Pushrod 2.7 [#33](https://github.com/KenSuenobu/rust-pushrod/issues/33) Image widget, Pushrod 2.22 [#126](https://github.com/KenSuenobu/rust-pushrod/issues/126) Link label, Pushrod 2.18 [#87](https://github.com/KenSuenobu/rust-pushrod/issues/87) Multi-line text area

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/about-dialog.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#284). `pushrod-extra-widgets/src/about_dialog.rs`: `AboutDialog::new(name)` with `.icon`, `.version`, `.copyright`, `.website` (a `LinkLabel`), `.credits`, and `.license`, opened with `AboutDialog::open`; Credits and License switch to read-only `TextArea` pages with Back; OK, Return, and Escape close it. `from_cargo!()` and `AboutDialog::from_metadata` fill it from Cargo metadata. Emits no events; registered as `extra.about_dialog`. Showcase: the About Dialog page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/about_dialog.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/about-dialog.md`.

### 6.7: Find and replace bar

*Issue [#285](https://github.com/KenSuenobu/rust-pushrod/issues/285)* · *Extra widgets 3: specialized views and assistants*

**Widget roadmap:** [`docs/extra-widgets/find-bar.md`](extra-widgets/find-bar.md)

**Problem Statement.** Text views, tables, and documents all need find; a bar that doesn't cover the content is better than a dialog. The Chassis code editor's find (Pushrod 11.6) can reuse it.

**Solution / Scope.** `FindBar::attach(target)`: a find field, previous/next glyph buttons, a match count ("3 of 12"), and Match case, Whole word, and Regular expression check boxes; an optional replace row with Replace and Replace All. Bound through a `Searchable` trait (find all, select a match, replace) implemented for the text area (Pushrod 2.18) and available to others. Ctrl+F opens it, Escape closes it, Return and Shift+Return go next and previous.

*Ideas from:* KDE's search bars in Kate and Okular, GTK GtkSearchBar, macOS NSTextFinder's find bar, browser find bars. Names and behavior are Pushrod's own.

![xw-6.7-1.png](mockups/xw-6.7-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `SearchChanged { id, matches }` | Query or options changed | `on_search_change(id, ..)` |
| `Replaced { id, count }` | Replace or Replace All | `on_replace(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Find, next, previous, and match count
- Case, whole word, and regular expression options
- Replace and Replace All through the Searchable trait

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 2.6 [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) Text field: single-line entry with input masks, validation, and numeric mode, Pushrod 2.4 [#30](https://github.com/KenSuenobu/rust-pushrod/issues/30) Check box with indeterminate state, Pushrod 2.2 [#28](https://github.com/KenSuenobu/rust-pushrod/issues/28) Glyph button (small single-character button), Pushrod 2.18 [#87](https://github.com/KenSuenobu/rust-pushrod/issues/87) Multi-line text area, Pushrod 9.5 [#97](https://github.com/KenSuenobu/rust-pushrod/issues/97) Actions and keyboard shortcuts: shared commands for menus, toolbars, and buttons

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/find-bar.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#285). `pushrod-extra-widgets/src/find_bar.rs`: `FindBar::attach(area)` (or `attach_to::<T>` for any `Searchable` widget) with a find field, ▲ and ▼, a match count, and Aa, Word, and .* options; `with_replace` shows the Replace and Replace All row. `Searchable` (find all, select a match, replace) is implemented for `TextArea`; `SearchQuery` does the matching. Return and Shift+Return go next and previous, Escape hides the bar, and `install_find_bars` makes Ctrl+F and Ctrl+H open it. Emits `SearchChanged` and `Replaced`; registered as `extra.find_bar`. Showcase: the Find Bar page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/find_bar.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/find-bar.md`.

### 6.8: Keyboard shortcuts editor

*Issue [#286](https://github.com/KenSuenobu/rust-pushrod/issues/286)* · *Extra widgets 3: specialized views and assistants*

**Widget roadmap:** [`docs/extra-widgets/shortcuts-editor.md`](extra-widgets/shortcuts-editor.md)

**Problem Statement.** Applications with many commands let users change their shortcuts, and need conflict detection and reset.

**Solution / Scope.** `ShortcutsEditor::new(&actions)`: a table (Pushrod 4.9) of actions with their category, name, and shortcut, a filter field (4.10) that matches names or key combinations, and a shortcut field (2.8) to change the selected action. Conflicts name the other action and offer to reassign. Reset and Reset All restore defaults. Changes are applied to the actions (Pushrod 9.5) and can be saved by the application.

*Ideas from:* KDE KShortcutsEditor, the Qt Creator and GTK keyboard shortcut settings, macOS keyboard shortcut preferences. Names and behavior are Pushrod's own.

![xw-6.8-1.png](mockups/xw-6.8-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `ShortcutsChanged { id }` | Any shortcut changed or reset | `on_shortcuts_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Filter by name or key combination
- Conflict detection with reassign
- Reset one or all

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 2.8 ([#271](https://github.com/KenSuenobu/rust-pushrod/issues/271)), 4.10 ([#277](https://github.com/KenSuenobu/rust-pushrod/issues/277)); Pushrod: Pushrod 4.9 [#92](https://github.com/KenSuenobu/rust-pushrod/issues/92) Table view, Pushrod 9.5 [#97](https://github.com/KenSuenobu/rust-pushrod/issues/97) Actions and keyboard shortcuts: shared commands for menus, toolbars, and buttons

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/shortcuts-editor.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#286). `pushrod-extra-widgets/src/shortcuts_editor.rs`: `ShortcutsEditor::new(&actions)` with a filter field over a table of Category, Action, and Shortcut (the filter matches the action or the shortcut), a shortcut field for the selected action, and Reassign, Reset, and Reset All. A combination another action uses shows `Used by` and that action, and Reassign takes it; Reset takes the default back from an action that has it since. `category` and `default_shortcut` set the categories and what Reset puts back. Emits `ShortcutsChanged`; `on_shortcuts_change` applies the shortcuts to the actions first, through the new `Engine::set_action_shortcut` and `Ui::set_action_shortcut`. Registered as `extra.shortcuts_editor`. Showcase: the Shortcuts Editor page in `pushrod-extra-showcase`, which edits the Showcase's own actions. Tests: `pushrod-extra-widgets/tests/shortcuts_editor.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/shortcuts-editor.md`.

### 6.9: Command palette

*Issue [#305](https://github.com/KenSuenobu/rust-pushrod/issues/305)* · *Extra widgets 1: crate and Chassis widgets*

**Widget roadmap:** [`docs/extra-widgets/command-palette.md`](extra-widgets/command-palette.md)

**Problem Statement.** Applications with many commands bury them in menus. A palette makes every command reachable from the keyboard in a few keystrokes, and shows its shortcut so users learn it. Pushrod's actions (Pushrod 9.5) already know every command's name, shortcut, and enabled state.

**Solution / Scope.** `CommandPalette::new(&actions)`: opened by a shortcut (Ctrl+Shift+P by default), it shows a framed panel at the top center of the window: a text field and a list of actions with category, name, and shortcut. Typing filters by fuzzy match (letters in order), best match first, matched letters bold; recently used commands come first when the field is empty. Up/Down move, Return runs the action and closes, Escape closes. Disabled actions are shown dimmed and don't run. `add_source` lets an application list other things (open files, forms, settings) with a prefix character.

*Ideas from:* The command palettes of VS Code and Sublime Text, Search Everywhere in JetBrains tools, Blender's operator search, the locator in Qt Creator. Names and behavior are Pushrod's own.

![xw-6.9-1.png](mockups/xw-6.9-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `CommandRun { id, action }` | An entry chosen | the action's own callback, and `on_command_run(id, ..)` |
| `PaletteClosed { id }` | Closed without choosing | `on_close(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Lists every action with its shortcut; disabled ones dimmed
- Fuzzy filtering with matched letters marked; recent first
- Keyboard only: open, move, run, close
- Extra sources with a prefix

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.3 ([#254](https://github.com/KenSuenobu/rust-pushrod/issues/254)); Pushrod: Pushrod 9.5 [#97](https://github.com/KenSuenobu/rust-pushrod/issues/97) Actions and keyboard shortcuts: shared commands for menus, toolbars, and buttons, Pushrod 2.6 [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) Text field: single-line entry with input masks, validation, and numeric mode, Pushrod 4.5 [#52](https://github.com/KenSuenobu/rust-pushrod/issues/52) List view

**Used by Chassis:** Chassis 1.4 [#170](https://github.com/KenSuenobu/rust-pushrod/issues/170) Commands, menus, and shortcuts.

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Status:** done (#305). `pushrod-extra-widgets/src/command_palette.rs`: `CommandPalette::new(&actions)` with `.category(action, name)`, `.shortcut` (Ctrl+Shift+P by default), and `.top`; part `field` (`TextField`), rows drawn by the palette (category, name with matched letters bold and underlined, shortcut; disabled dimmed; selection inverted); `fuzzy_match` and `rank` (best first, recent first when empty); `add_source(prefix, name, items)` / `set_source_items`; `CommandRun { id, action: PaletteCommand }` and `PaletteClosed { id }` custom events; `CommandPaletteCallbacks::install_command_palette`, `on_command_run`, `on_close`; `open`, `open_from`, `close`; registered as `extra.command_palette` (`top`). Core: `Actions::iter`, `Engine::actions`, `Ui::actions`. Showcase: the Command Palette page in `pushrod-extra-showcase`, with the palette on every page. Tests: `pushrod-extra-widgets/tests/command_palette.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/command-palette.md`.

**Documentation.** `pushrod-docs/docs/extra-widgets/command-palette.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

### 6.10: Recent files menu

*Issue [#309](https://github.com/KenSuenobu/rust-pushrod/issues/309)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/recent-files-menu.md`](extra-widgets/recent-files-menu.md)

**Problem Statement.** Every document application has an Open Recent menu, and every one rebuilds the same list handling: move to top, cap the length, drop missing files, save and load.

**Solution / Scope.** `RecentFiles { max, store }`: `add(path)` moves a path to the top and trims the list; `menu()` returns a submenu (Pushrod 2.11) with one numbered item per file (file name, with the folder shown when names repeat, long paths truncated in the middle, Pushrod 1.26), then a separator and Clear Menu. Choosing an item emits the path; files that no longer exist are shown dimmed or removed. The list is saved to and loaded from a small file in the user's configuration directory, or through a `store` closure.

*Ideas from:* KDE's recent-files action, Open Recent on macOS, most-recently-used lists in Win32 and Delphi, GTK's recent manager. Names and behavior are Pushrod's own.

![xw-6.10-1.png](mockups/xw-6.10-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `RecentChosen { id, path }` | An item chosen | `on_recent_choose(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Add moves to top and caps the list
- Numbered items with mnemonics; Clear Menu
- Persists across runs; missing files handled

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 2.11 [#37](https://github.com/KenSuenobu/rust-pushrod/issues/37) Menu bar and drop-down menus (drawn by Pushrod), Pushrod 9.5 [#97](https://github.com/KenSuenobu/rust-pushrod/issues/97) Actions and keyboard shortcuts: shared commands for menus, toolbars, and buttons, Pushrod 1.26 [#289](https://github.com/KenSuenobu/rust-pushrod/issues/289) Text truncation: shorten text that doesn't fit with an ellipsis

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/recent-files-menu.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#309). `pushrod-extra-widgets/src/recent_files_menu.rs`: `RecentFiles` with `application`, `file`, `store`, `add`, `clear`, `files`, `menu`, `attach`, and `follow`; `RecentFilesCallbacks`; `RecentChosen`; registered as `extra.recent_files_menu`. Showcase: the Recent Files page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/recent_files_menu.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/recent-files-menu.md`.

### 6.11: Toast notifications

*Issue [#477](https://github.com/KenSuenobu/rust-pushrod/issues/477)* · *Extra widgets 2: everyday controls and pickers*

**Widget roadmap:** [`docs/extra-widgets/toasts.md`](extra-widgets/toasts.md)

**Problem Statement.** Applications need to confirm actions briefly (Saved, Deleted, with Undo) without a dialog the user must dismiss. The message bar (Pushrod 2.20) stays inline until closed; there is nothing transient.

**Solution / Scope.** `ToastHost` in a corner of the window (bottom right by default), drawn by Pushrod: `ui.toast(text)` with an optional action (a Pushrod action, 9.5) and a kind (info, success, warning, error: a colored edge bar, with the text carrying the meaning). Toasts disappear after a timeout (default 5 s, longer with an action), pause while hovered or focused, and close with ×; several stack with the newest at the bottom, up to a maximum (default 3). They slide in using Pushrod animation (1.34, #469), instantly with reduced motion; no fades. A shortcut moves focus to the newest toast; screen readers announce them politely.

*Ideas from:* Android snackbars, Windows and macOS in-app notifications, web toast libraries. Names and behavior are Pushrod's own.

![xw-6.11-1.png](mockups/xw-6.11-1.png)

| Event emitted | When | Application callback |
|---|---|---|
| `ToastShown { id }` | A toast appears | `on_toast_shown(..)` |
| `ToastAction { id, action }` | Its action is chosen | the action's own callback |
| `ToastClosed { id, reason }` | Timeout, × or Escape, replaced, or its action chosen | `on_toast_closed(..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

**Acceptance Criteria.**

- Appears, runs its action, closes after its timeout
- Hover pauses the timeout
- Several stack; the oldest leaves first
- Announced by screen readers
- Keyboard reachable
- No sliding with reduced motion

**Parallelism / Dependencies.** Parallelizable. Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 9.5 [#97](https://github.com/KenSuenobu/rust-pushrod/issues/97) Actions and keyboard shortcuts: shared commands for menus, toolbars, and buttons

**Technical Stack.** Rust (edition 2024, Rust 1.100), `pushrod`, `pushrod-widgets`.

**Documentation.** `pushrod-docs/docs/extra-widgets/toasts.md` (new page in the **Extra widgets** section: what it is, a screenshot from the Showcase, a short example, events and callbacks); rustdoc on every non-private item; a page in the Pushrod Showcase (1.2).

**Status:** done (#477). `pushrod-extra-widgets/src/toasts.rs`: `ToastHost` with `.corner`, `.max`, and `.shortcut`; `Toast` with `.kind`, `.action`, and `.timeout`, shown with `ToastUi::toast`; `ToastShown`, `ToastAction`, and `ToastClosed`, received with `ToastCallbacks`; registered as `extra.toasts`. Core: `AccessInfo::announced`, which has a screen reader read a widget aloud when it appears. Showcase: the Toasts page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/toasts.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`, `pushrod-widgets/tests/accesskit.rs`. Docs: `pushrod-docs/docs/extra-widgets/toasts.md`.

## Epic 7: Application widgets ([#774](https://github.com/KenSuenobu/rust-pushrod/issues/774))

Added 2026-12-20. Widgets the planned applications (the Desktop App Suite, File Transfer, Remote Terminal) and the Delphi-style direction of Chassis need. Phase **X4: application widgets**, after Extra widgets 3; 7.14 is parked until printing exists.

**Problem.** The suite apps would each build a terminal view, a job list or a diff view of their own, and Chassis's data-aware forms, help and reports need standard widgets that no epic covers yet.

**Scope.** Fourteen widgets, each with a mockup, a gallery page and golden images. Four of them are large (7.1, 7.7, 7.8 and 7.10) and are split before they are built.

```mermaid
flowchart LR
  RT["4.15 rich text view"] --> HV["7.6 help view"] & RE["7.7 rich text editor"]
  CV["4.14 canvas view"] --> NG["7.10 node graph"]
  CAL["3.1 calendar"] --> SC["7.8 scheduler"]
  DIAL["2.4 dial"] --> GA["7.13 gauge"]
  TV["7.1 terminal view"] --> S94["Suite 9.4, Remote Terminal 2.1"]
  DV["7.4 diff view"] --> C127["Chassis v3 12.7, File Transfer 4.2"]
  PR["Chassis v3 14.6 printing"] -.-> PD["7.14 print dialogs"]
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| 7.1 ([#775](https://github.com/KenSuenobu/rust-pushrod/issues/775)) | Terminal view (cell grid, cursor, selection, scrollback) | The cell grid of a terminal drawn through the glyph atlas: colors, attributes, cursor styles, selection, scrollback and wide characters, fed by any emulator. | `extra-widgets`, `performance`, `size/L`, `widget` | N | N | X4 | L | `pushrod-extra-widgets/src/terminal_view.rs (new)`, `pushrod-docs` |
| 7.2 ([#776](https://github.com/KenSuenobu/rust-pushrod/issues/776)) | Hex view and hex editor | Offset, hex and text columns with selection, find, go to offset, and optional editing. | `extra-widgets`, `parallelizable`, `size/M`, `widget` | Y | N | X4 | M | `pushrod-extra-widgets/src/hex_view.rs (new)`, `pushrod-docs` |
| 7.3 ([#777](https://github.com/KenSuenobu/rust-pushrod/issues/777)) | Activity list (jobs with progress) | Rows of running jobs, each with progress, speed, time left, and pause, cancel and retry. | `extra-widgets`, `parallelizable`, `size/M`, `widget` | Y | N | X4 | M | `pushrod-extra-widgets/src/activity_list.rs (new)`, `pushrod-docs` |
| 7.4 ([#778](https://github.com/KenSuenobu/rust-pushrod/issues/778)) | Diff view (text and folders) | Side-by-side and inline comparison of two texts, and of two folders, with change markers and navigation. | `extra-widgets`, `parallelizable`, `size/M`, `widget` | Y | N | X4 | M | `pushrod-extra-widgets/src/diff_view.rs (new)`, `pushrod-docs` |
| 7.5 ([#779](https://github.com/KenSuenobu/rust-pushrod/issues/779)) | Record navigator | First, previous, next, last, add, delete, save and cancel for a data source, as Delphi's data navigator did. | `extra-widgets`, `parallelizable`, `size/S`, `widget` | Y | N | X4 | S | `pushrod-extra-widgets/src/record_navigator.rs (new)`, `pushrod-docs` |
| 7.6 ([#780](https://github.com/KenSuenobu/rust-pushrod/issues/780)) | Help and Markdown view | Formatted help pages from Markdown, with links, headings, a table of contents, and search. | `extra-widgets`, `parallelizable`, `size/M`, `widget` | Y | N | X4 | M | `pushrod-extra-widgets/src/help_view.rs (new)`, `pushrod-docs` |
| 7.7 ([#781](https://github.com/KenSuenobu/rust-pushrod/issues/781)) | Rich text editor | An editable rich text area: bold, italic, underline, fonts and sizes, colors, lists, links, images, with undo. | `extra-widgets`, `parallelizable`, `size/L`, `widget` | Y | N | X4 | L | `pushrod-extra-widgets/src/rich_text_editor.rs (new)`, `pushrod-docs` |
| 7.8 ([#782](https://github.com/KenSuenobu/rust-pushrod/issues/782)) | Scheduler (day, week, month) | Events on a day, week or month grid, created, moved and resized by dragging. | `extra-widgets`, `parallelizable`, `size/L`, `widget` | Y | N | X4 | L | `pushrod-extra-widgets/src/scheduler.rs (new)`, `pushrod-docs` |
| 7.9 ([#783](https://github.com/KenSuenobu/rust-pushrod/issues/783)) | Timeline and Gantt chart | Bars over time with dependencies, milestones and progress, on a zoomable time axis. | `extra-widgets`, `parallelizable`, `size/M`, `widget` | Y | N | X4 | M | `pushrod-extra-widgets/src/timeline.rs (new)`, `pushrod-docs` |
| 7.10 ([#784](https://github.com/KenSuenobu/rust-pushrod/issues/784)) | Node graph editor | Nodes with input and output ports, connected by wires, on the canvas view. | `extra-widgets`, `parallelizable`, `size/L`, `widget` | Y | N | X4 | L | `pushrod-extra-widgets/src/node_graph.rs (new)`, `pushrod-docs` |
| 7.11 ([#785](https://github.com/KenSuenobu/rust-pushrod/issues/785)) | Waveform view and transport bar | Audio drawn as a waveform with zoom, selection, markers and a playhead, plus play, stop and loop controls. | `extra-widgets`, `media`, `parallelizable`, `size/M`, `widget` | Y | N | X4 | M | `pushrod-extra-widgets/src/waveform.rs (new)`, `pushrod-docs` |
| 7.12 ([#786](https://github.com/KenSuenobu/rust-pushrod/issues/786)) | On-screen keyboard and numeric keypad | Touch keyboards for kiosks and embedded panels: a full keyboard and a numeric keypad. | `extra-widgets`, `input`, `parallelizable`, `size/M`, `widget` | Y | N | X4 | M | `pushrod-extra-widgets/src/onscreen_keyboard.rs (new)`, `pushrod-docs` |
| 7.13 ([#787](https://github.com/KenSuenobu/rust-pushrod/issues/787)) | Gauge: a read-only style of the dial | An analog dial readout with scale, ranges and a needle, for dashboards and instrument panels. | `extra-widgets`, `parallelizable`, `size/S`, `widget` | Y | N | X4 | S | `pushrod-extra-widgets/src/dial.rs`, `pushrod-docs` |
| 7.14 ([#788](https://github.com/KenSuenobu/rust-pushrod/issues/788)) | Print preview, page setup and print dialogs | Preview pages, choose paper and margins, and print, once Pushrod can print. | `extra-widgets`, `printing`, `size/M`, `widget` | N | N | Parked | M | `pushrod-extra-widgets/src/print/ (new)`, `pushrod-docs` |

### 7.1 ([#775](https://github.com/KenSuenobu/rust-pushrod/issues/775)): Terminal view (cell grid, cursor, selection, scrollback)

**Problem Statement.** The suite plans a terminal view inside its Terminal app (Suite 9.4). Remote Terminal needs the same view, and Chassis's build output would gain colors from it.

**Solution / Scope.**

- A widget that draws a grid of cells (character, foreground and background colors, bold, italic, underline, inverse, dim) through Pushrod's glyph atlas, redrawing only changed rows.
- Cursor styles (block, bar, underline, blinking), mouse selection by character, word and line, and copy.
- Scrollback with the scroll bar; wide (CJK) characters and combining marks.
- It takes cell updates from any emulator (an adapter for `alacritty_terminal` as an example); it does no parsing itself.
- Suite 9.4 uses this widget instead of its own. **Size L: split into grid and drawing, then selection and scrollback, before building.**
- Mockup first in `docs/mockups/`, and a page in the extra widgets gallery and Showcase.

**Acceptance Criteria.**

- A 200×60 grid redraws at 60 fps under heavy output
- Selection by character, word and line copies the right text
- Wide characters and combining marks draw correctly
- Showcase page with a demo feed

**Parallelism / Dependencies.** Not parallelizable. None. Suite 9.4 and Remote Terminal 2.1 build on it.

**Technical Stack.** Rust, Pushrod

**Status:** done (#775). `pushrod-extra-widgets/src/terminal_view.rs`, split as the scope asks into `terminal_view/grid.rs` (the cells, the screen, and the scrollback), `terminal_view/draw.rs` (the drawing calls of a line), and `terminal_view/selection.rs` (selection by character, word, and line). `TerminalView::new(columns, rows)` with `.scrollback`, `.font`, `.cell_size`, `.cursor_style`, and `.blinking`. A `Cell` has a character, its combining marks, and a `CellStyle` (foreground, background, and `CellAttributes`: bold, italic, underline, inverse, dim); a wide character takes two columns. An emulator writes with `put_text`, `set_cell`, `set_row`, `scroll_up`, and `set_cursor`; the view reads no escape sequences, and `ansi_color` gives the 256-color palette. The view keeps each line's drawing calls and works them out again only for a line that changed, and a frame in which nothing changed draws nothing. The cursor is a block, a bar, or an underline (`CursorStyle`), can blink, and is a hollow box without the focus. Dragging selects by character, a double-click by word, a triple-click by line; Ctrl+Shift+C, Ctrl+Insert, or Ctrl+C with a selection copies. The wheel, the scroll bar, and Shift+PageUp and Shift+PageDown show the scrollback. Emits `TextCopied` (`TerminalViewCallbacks::on_copy`) and `SelectionChanged`; registered as `extra.terminal_view`. The `alacritty_terminal` adapter is a sketch in the docs page; the crate depends on no emulator. Mockup: `docs/mockups/xw-7.1-1.png`. Showcase: the Terminal View page in `pushrod-extra-showcase`, with a demo feed. Tests: `pushrod-extra-widgets/tests/terminal_view.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/terminal-view.md`, `docs/extra-widgets/terminal-view.md`.

**Documentation.** A widget page in `pushrod-docs/docs/extra-widgets/`.

### 7.2 ([#776](https://github.com/KenSuenobu/rust-pushrod/issues/776)): Hex view and hex editor

**Problem Statement.** Binary data (serial and raw sessions, file previews, debugging) is read in hex.

**Solution / Scope.**

- Offset, hex bytes and printable text columns, bytes per row adjustable; selection synchronised between columns.
- Find bytes or text, go to offset, copy as hex or text.
- Optional editing (overwrite, insert) with undo; large data loaded in pages.
- Mockup first in `docs/mockups/`, and a page in the extra widgets gallery and Showcase.

**Acceptance Criteria.**

- A 1 GB file scrolls smoothly (paged)
- Find and go to offset work
- Edits undo and redo

**Parallelism / Dependencies.** Parallelizable. None.

**Technical Stack.** Rust, Pushrod

**Status:** done (#776). `pushrod-extra-widgets/src/hex_view.rs`, with `hex_view/source.rs` (`ByteSource`, implemented for `Vec<u8>` and `FileSource`, read through a cache of 32 pages of 64 KiB), `hex_view/buffer.rs` (the edits, as a piece table over the source, with undo and redo), and `hex_view/find.rs` (finding forward and back a megabyte at a time, and `parse_hex`). `HexView::new()` with `.data`, `.bytes_per_row` (1 to 64), `.editable`, and `.edit_mode` (`EditMode::Overwrite` or `Insert`). Offset, hex, and text columns under a header, the cursor and selection drawn in both (inverted in the column with the keyboard, gray in the other), changed bytes red. `find`, `find_previous`, `go_to`, `select`, `selected_hex`, `selected_text`; Ctrl+C copies as the active column shows the selection, Ctrl+Shift+C as the other. Typing overwrites or inserts (Insert switches), Backspace and Delete remove, Ctrl+Z undoes and Ctrl+Y or Ctrl+Shift+Z redoes, the two digits of a byte being one step; `read` gives the edited bytes. Emits `ValueChanged`, `SelectionChanged`, and `BytesCopied` (`HexViewCallbacks::on_bytes_copied`); registered as `extra.hex_view`. Mockup: `docs/mockups/xw-7.2-1.png`. Showcase: the Hex View page in `pushrod-extra-showcase`, with a made-up gigabyte. Tests: `pushrod-extra-widgets/tests/hex_view.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/hex-view.md`, `docs/extra-widgets/hex-view.md`.

**Documentation.** A widget page in `pushrod-docs/docs/extra-widgets/`.

### 7.3 ([#777](https://github.com/KenSuenobu/rust-pushrod/issues/777)): Activity list (jobs with progress)

**Problem Statement.** Transfer queues, file operations and builds all need a list of jobs with live progress, and each app would build its own.

**Solution / Scope.**

- Rows with an icon, a title, a detail line, a progress bar (determinate or busy), speed and time left, and Pause, Resume, Cancel and Retry buttons as the job allows.
- Grouped by state (running, waiting, done, failed); finished rows can be cleared.
- Driven by a model the app updates from any thread through the background-work bridge.
- Mockup first in `docs/mockups/`, and a page in the extra widgets gallery and Showcase.

**Acceptance Criteria.**

- 1,000 rows update live without stutter
- Each button reaches the app's job model
- Failed jobs show their reason and offer Retry

**Parallelism / Dependencies.** Parallelizable. None.

**Technical Stack.** Rust, Pushrod

**Status:** done (#777). `pushrod-extra-widgets/src/activity_list.rs`, with the shared model in `activity_list/model.rs`. `ActivityList::new(model)` shows an `ActivityModel`: a `Clone`, `Send`, and `Sync` model of `Job`s (an icon, a title, a detail line, a progress fraction or `None` for busy, a speed, the time left, and a failure reason) that any thread updates with `add`, `set_progress`, `set_state`, `fail`, `update`, `remove`, and `clear`. `ActivityModel::connect` gives it the engine's `Sender`, the background-work bridge: a change on any thread wakes the run loop, once per frame however many changes there were; while a job is unfinished the list also looks at the model on each animation tick, which moves the busy bars. Rows are grouped under Running (with paused), Waiting, Done (with cancelled), and Failed headers; Done and Failed have a Clear button (`RowsCleared`). Each row offers Pause, Resume, Cancel, and Retry as its `JobState` allows (`Job::pausable`, `Job::retryable`); a button, or Space, Delete, and Return on the selected row, leaves a request in the model for `take_request` and posts `JobRequested` (`ActivityListCallbacks::on_job_request`); the list never changes a job itself. A failed row shows its reason in place of the bar. The list copies the rows only when the model changed and draws only those in view. Registered as `extra.activity_list`. Mockup: `docs/mockups/xw-7.3-1.png`. Showcase: the Activity List page in `pushrod-extra-showcase`, with a demo feed, 1,000 jobs, and a worker thread. Tests: `pushrod-extra-widgets/tests/activity_list.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/activity-list.md`, `docs/extra-widgets/activity-list.md`.

**Documentation.** A widget page in `pushrod-docs/docs/extra-widgets/`.

### 7.4 ([#778](https://github.com/KenSuenobu/rust-pushrod/issues/778)): Diff view (text and folders)

**Problem Statement.** Chassis plans a diff view (v3 12.7), File Transfer compares folders, and any app with versions needs one. Built once as a widget, it serves all of them.

**Solution / Scope.**

- Text: side by side or inline, changed lines and changed words marked, next and previous change, a minimap of changes; computed with a standard diff algorithm (Myers or patience).
- Folders: two trees with new, changed and missing entries marked.
- Chassis v3 12.7 and File Transfer 4.2 use this widget.
- Mockup first in `docs/mockups/`, and a page in the extra widgets gallery and Showcase.

**Acceptance Criteria.**

- Side-by-side and inline views mark lines and words correctly
- Next and previous change navigate
- A folder comparison marks every difference in a test tree

**Parallelism / Dependencies.** Parallelizable. None.

**Technical Stack.** Rust, Pushrod

**Status:** done (#778). `pushrod-extra-widgets/src/diff_view.rs`, with the text comparison in `diff_view/diff.rs` and the folder comparison in `diff_view/folder.rs`. `DiffView::new()` with `.texts(old, new)` (or `set_texts`) compares two texts line by line with Myers's algorithm; in each run of differing lines, removed and added lines are paired as changed lines, whose words are compared the same way (`lines()`: `LineDiff` with the change, the line indexes, and the changed words' byte ranges). `DiffMode::SideBySide` lines the two sides up; `DiffMode::Inline` shows a changed line as its old then its new version. `set_folders(old, new)` compares two folders on disk by contents, and `set_folder_items` two listings of `FolderItem`s with fingerprints (`entries()`: `FolderEntry` new, missing, changed, or the same; a folder is changed when anything inside differs). Marks never rely on color: `~`, `-`, `+`, a gray fill, the missing side dithered, changed words inverted. Each run of differing lines, or each differing entry, is a change: `next_change`, `previous_change`, `go_to_change`, F7 and Shift+F7, Alt+Down and Alt+Up, or a click make one current (a black bar) and scroll it into view, and the keyboard and clicks post `ChangeReached` (`DiffViewCallbacks::on_change_reached`). A minimap beside the scroll bar marks every change and what is in view; clicking it scrolls there. Double-clicking a folder entry, or Return on the current change, posts `EntryActivated` (`on_entry_activate`). Texts more than 2,000 edits apart are shown as removed then added. Registered as `extra.diff_view` (`old`, `new`, `old_title`, `new_title`, `mode`). Mockup: `docs/mockups/xw-7.4-1.png`. Showcase: the Diff View page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/diff_view.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/diff-view.md`, `docs/extra-widgets/diff-view.md`.

**Documentation.** A widget page in `pushrod-docs/docs/extra-widgets/`.

### 7.5 ([#779](https://github.com/KenSuenobu/rust-pushrod/issues/779)): Record navigator

**Problem Statement.** Forms bound to data (Chassis v3 14.4) need a standard way to move between records and save or cancel edits.

**Solution / Scope.**

- A bar of glyph buttons with tooltips, enabled and disabled from the data source's state (at first or last record, edits pending).
- Works with any model that implements a small navigation trait; Chassis's data sources implement it.
- Mockup first in `docs/mockups/`, and a page in the extra widgets gallery and Showcase.

**Acceptance Criteria.**

- Buttons enable and disable from the model's state
- Each button calls the model

**Parallelism / Dependencies.** Parallelizable. None; Chassis v3 14.4 uses it.

**Technical Stack.** Rust, Pushrod

**Status:** done (#779). `pushrod-extra-widgets/src/record_navigator.rs`. `RecordNavigator::new(source)` shows a bar of eight glyph buttons in two joined groups: First, Previous, Next, Last, then Add, Delete, Save, Cancel, each with a tooltip that names it. The `source` is an `Rc<RefCell<..>>` of any `RecordSource`, a two-method trait: `allows(command)` says whether a `RecordCommand` can run now, which enables or disables its button, and `run(command)` does it. A click, or Space or Return on the outlined button, runs the command on the source and posts `RecordCommanded` (`RecordNavigatorCallbacks::on_record_command`); the bar reads the source on every event and after each command, and `refresh()` follows changes made elsewhere. Left, Right, Home, and End move the outline over the enabled buttons. Registered as `extra.record_navigator` (over a source that allows nothing). Mockup: `docs/mockups/xw-7.5-1.png`. Showcase: the Record Navigator page in `pushrod-extra-showcase`, over four sample customers. Tests: `pushrod-extra-widgets/tests/record_navigator.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/record-navigator.md`, `docs/extra-widgets/record-navigator.md`.

**Documentation.** A widget page in `pushrod-docs/docs/extra-widgets/`.

### 7.6 ([#780](https://github.com/KenSuenobu/rust-pushrod/issues/780)): Help and Markdown view

**Problem Statement.** F1 help (Chassis v3 16.4), About boxes, release notes and in-app guides need formatted, linked text.

**Solution / Scope.**

- Render CommonMark (`pulldown-cmark`): headings, paragraphs, lists, code blocks, tables, images from resources, links (internal and external).
- A table of contents and find; Back and Forward between pages.
- Built on the rich text view (4.15).
- Mockup first in `docs/mockups/`, and a page in the extra widgets gallery and Showcase.

**Acceptance Criteria.**

- A Markdown guide renders with headings, lists, code, tables and images
- Internal links navigate with Back and Forward
- Find highlights matches

**Parallelism / Dependencies.** Parallelizable. After 4.15 (#308).

**Technical Stack.** Rust, Pushrod

**Status:** done (#780). `pushrod-extra-widgets/src/help_view.rs`, with `help_view/document.rs` and `help_view/layout.rs`. `HelpView::new().page(name, markdown)` holds named Markdown pages, parsed with `pulldown-cmark` with tables: headings, lists, code, rules, tables (columns as wide as their widest cell, narrowed in proportion to fit), and images (a file or an `image_data` key, on a line of its own; a box of the alternative text when missing), drawn with the rich text view's fonts, colors, and wrapping. The contents column lists headings 1 to 3 and scrolls to one when clicked; the section in view is inverted. Internal links (`page`, `page#anchor`, `#anchor`, anchors in GitHub's style) open pages and post `HelpPageOpened`; external links post the rich text view's `LinkActivated`. ◀ and ▶ (Alt+Left, Alt+Right) step through the history; the find field marks every match, the current one inverted, with `2 of 3`, Return and F3 stepping. Registered as `extra.help_view` (`markdown` becomes the page `index`). Mockup: `docs/mockups/xw-7.6-1.png`. Showcase: the Help View page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/help_view.rs`, the module's unit tests, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/help-view.md`, `docs/extra-widgets/help-view.md`.

**Documentation.** A widget page in `pushrod-docs/docs/extra-widgets/`.

### 7.7 ([#781](https://github.com/KenSuenobu/rust-pushrod/issues/781)): Rich text editor

**Problem Statement.** Notes, mail and document apps need formatted editing; the rich text view is read-only.

**Solution / Scope.**

- Editing on the rich text view's document model: character styles, paragraph styles (headings, lists, alignment), links, images.
- Undo and redo, clipboard with formatting and plain text, and import and export of Markdown and HTML subsets.
- **Size L: split into the document model and editing, then formatting, then clipboard and import and export.**
- Mockup first in `docs/mockups/`, and a page in the extra widgets gallery and Showcase.

**Acceptance Criteria.**

- Styles, lists and links can be applied and undone
- Copy and paste keep formatting between two editors
- Markdown round-trips for the supported subset

**Parallelism / Dependencies.** Parallelizable. After 4.15 (#308).

**Technical Stack.** Rust, Pushrod

**Documentation.** A widget page in `pushrod-docs/docs/extra-widgets/`.

**Status:** done (#781). `pushrod-extra-widgets/src/rich_text_editor.rs`, with the document in `rich_text_editor/document.rs`, Markdown in `markdown.rs`, HTML in `html.rs`, and wrapping in `layout.rs`. `RichTextEditor::new()`, `::markdown(text)`, `::html(html)`, and `::with_document(document)` with `.at`, `.size`, `.font`, `.code_font`, and `.read_only`. The `Document` is paragraphs (`Paragraph`: `ParagraphKind` body, heading, bullet, numbered, code, or rule; alignment; nesting depth) of styled runs (`Run`, `CharStyle`: bold, italic, underline, code, font family, size, color, link) and images (`Image`); `Document::from_blocks` and `to_blocks` convert from and to the rich text view's blocks. Typing, Return, Shift+Return, Backspace, and Delete edit; `toggle_bold`, `toggle_italic`, `toggle_underline`, `toggle_code`, `set_font_family`, `set_font_size`, `set_color`, and `set_link` format the selection or the text typed next (Ctrl+B, Ctrl+I, Ctrl+U); `set_kind`, `set_alignment`, `indent`, and `outdent` format the paragraphs selected (Tab and Shift+Tab nest a list item); `insert_image` places a picture. Every edit is an undo step, a run of typing one step (`undo`, `redo`, Ctrl+Z, Ctrl+Y, up to `UNDO_LIMIT`). Ctrl+C and Ctrl+X put plain text on the clipboard while the application's editors keep its formatting, so Ctrl+V in another editor pastes it formatted; text from elsewhere, and Ctrl+Shift+V, paste plain. `to_markdown` and `to_html` export; the Markdown subset (headings, bold, italic, code, links, images, nested lists, code blocks, rules) round-trips. It emits the engine's `TextChanged` and `SelectionChanged`. Registered as `extra.rich_text_editor` (`markdown`, `read_only`). Built in one pull request; the three parts of the split are the modules. Mockup: `docs/mockups/xw-7.7-1.png`. Showcase: the Rich Text Editor page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/rich_text_editor.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/rich-text-editor.md`, `docs/extra-widgets/rich-text-editor.md`.

### 7.8 ([#782](https://github.com/KenSuenobu/rust-pushrod/issues/782)): Scheduler (day, week, month)

**Problem Statement.** Planning and calendar apps need more than a month picker.

**Solution / Scope.**

- Day and week views with time slots; a month view with event chips; all-day events.
- Create by dragging, move and resize by dragging, with snapping; overlapping events side by side.
- A model the app owns; time zones and locale from Pushrod's locale support.
- **Size L: split into the views, then editing by dragging.**
- Mockup first in `docs/mockups/`, and a page in the extra widgets gallery and Showcase.

**Acceptance Criteria.**

- Each view shows the same events correctly
- Dragging creates, moves and resizes with snapping
- Overlaps are laid out side by side

**Parallelism / Dependencies.** Parallelizable. After 3.1 (#260).

**Technical Stack.** Rust, Pushrod

**Status:** done (#782). `pushrod-extra-widgets/src/scheduler.rs`, with the day arithmetic and the packing of overlapping events in `scheduler/layout.rs`. `Scheduler::new(source)` shows the events of a `ScheduleSource`, the application's own model (`events(first, last)`, `create(event)`, `update(event)`, either of which may refuse), as `ScheduleEvent`s: timed (`ScheduleEvent::new`, minutes of one day) or all-day (`ScheduleEvent::all_day`, whole days). `ScheduleView::Day` and `Week` draw the hours, 40 pixels each and scrolling, with overlapping events side by side (each group's events take the first free column and share the group's width), all-day bars above, today inverted, and a line at the time now; `ScheduleView::Month` draws six weeks with bars, timed events as lines, and `+2 more`, which opens the day. Dragging over empty hours or days creates, dragging an event moves it (to another day too), and dragging a timed event's top or bottom edge, or an all-day bar's left or right edge, resizes it; times snap to `snap` minutes (30 by default), which is also the shortest event, and a timed event stays within its day. An accepted drag posts `ScheduleChanged` (`Created`, `Moved`, `Resized`); Previous, Next, Today, the view buttons, Page Up, Page Down, and Home post `ScheduleViewChanged`; selecting emits `SelectionChanged`. Names, date formats, the first weekday, and right-to-left order come from the locale; times are wall-clock, since the locale has no time zones, with `now(date, time)` for an application that shows another zone, and `time_format` for the 12-hour or 24-hour clock. Registered as `extra.scheduler` (`view`, `date`, `snap`, `time_format`, `first_weekday`; no events until `set_source`). Mockup: `docs/mockups/xw-7.8-1.png`. Showcase: the Scheduler page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/scheduler.rs`, the modules' unit tests, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/scheduler.md`, `docs/extra-widgets/scheduler.md`.

**Documentation.** A widget page in `pushrod-docs/docs/extra-widgets/`.

### 7.9 ([#783](https://github.com/KenSuenobu/rust-pushrod/issues/783)): Timeline and Gantt chart

**Problem Statement.** Project tools show work over time and what depends on what.

**Solution / Scope.**

- Rows with bars (start, end, progress), milestones, and dependency arrows; a time axis zoomable from hours to years; today marked.
- Drag to move and resize bars (optional); a row list on the left shares scrolling.
- Mockup first in `docs/mockups/`, and a page in the extra widgets gallery and Showcase.

**Acceptance Criteria.**

- Bars, milestones and arrows draw correctly at every zoom level
- Dragging moves and resizes when enabled

**Parallelism / Dependencies.** Parallelizable. None.

**Technical Stack.** Rust, Pushrod

**Status:** done (#783). `pushrod-extra-widgets/src/timeline.rs`, with the time arithmetic and the axis's units in `timeline/axis.rs`. `Timeline::new().items(..)` shows rows of `TimelineItem`s it holds: tasks (`TimelineItem::task(id, name, start, end)`, a bar that fills from its start with `progress`) and milestones (`TimelineItem::milestone(id, name, at)`, a diamond), with an arrow from the end of each item named by `after(id)` to the start of the one that waits for it, going around between the rows when the start is before the end. The list of names at the left and the chart share the `"rows"` scroll bar; the `"time"` scroll bar, Shift+wheel, Left, and Right scroll the time. The axis has two bands, from days over hours to decades over years, at `TimelineZoom::Hours`, `Days` (the default), `Weeks`, `Months`, or `Years`; Ctrl+wheel, `+`, and `-` zoom around the time under the pointer. A line marks the time now (`now(date, time)` fixes it). When `editable` (off by default), dragging a bar or a milestone moves it and dragging a bar's edge resizes it, by 15 minutes at hours and by days otherwise, and posts `TimelineChanged` (`Moved`, `Resized`); selecting a row emits `SelectionChanged`. Registered as `extra.timeline` (`zoom`, `editable`, `list_width`; no rows until `set_items`). Mockup: `docs/mockups/xw-7.9-1.png`. Showcase: the Timeline page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/timeline.rs`, the modules' unit tests, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/timeline.md`, `docs/extra-widgets/timeline.md`.

**Documentation.** A widget page in `pushrod-docs/docs/extra-widgets/`.

### 7.10 ([#784](https://github.com/KenSuenobu/rust-pushrod/issues/784)): Node graph editor

**Problem Statement.** Workflow, audio and shader tools, and later a visual way to wire up behaviors in Chassis, need a node editor.

**Solution / Scope.**

- Nodes with a title and typed ports; wires drawn as curves; connect by dragging from port to port, with type checks.
- Select, move, delete, copy and paste nodes; pan and zoom from the canvas view (4.14); a minimap.
- The app owns the graph model; the widget reports edits.
- **Size L: split into drawing and selection, then wiring and editing.**
- Mockup first in `docs/mockups/`, and a page in the extra widgets gallery and Showcase.

**Acceptance Criteria.**

- Wires connect only compatible ports
- Editing undoes and redoes
- A 500-node graph pans and zooms smoothly

**Parallelism / Dependencies.** Parallelizable. After 4.14 (#304).

**Technical Stack.** Rust, Pushrod

**Status:** done (#784). `pushrod-extra-widgets/src/node_graph.rs`, with the nodes, wires, and edits in `node_graph/model.rs` and the measures and the wire curve in `node_graph/layout.rs`. `NodeGraph::new(content_size)` shows `Node`s (`Node::new(id, title).at(x, y).input(name, kind).output(name, kind)`, numbered by the application) and `Wire`s (`Wire::new(from, output, to, input)`), which the application gives it with `add_node` and `add_wire`. It is one self-drawn widget, not a composite over `CanvasView`: the canvas view joins whole items with straight or right-angled connectors and puts an overlay over them, so ports and curved wires could not be layered on it; the node graph takes the canvas view's gestures, zoom limits and steps, `CanvasGrid`, snapping, grid painting, and `ViewChanged` event instead, sharing its code where it can. Dragging from a port to a port connects them only if they are an output and an input of two nodes whose types have the same name (`can_connect`); the ports a dragged wire cannot go to are dithered, and it snaps to one it can. An input takes one wire, so a wire dropped on a wired input replaces it; dragging from a wired input picks its wire up, to move or (on empty space) remove it. Click, Shift or Ctrl, and a rubber band select; dragging moves the selection (live or as outlines), and the arrow keys nudge it; Delete removes it with its wires; Ctrl+C, Ctrl+X, and Ctrl+V copy, cut, and paste nodes with the wires between them (the widget's own clipboard; pasted nodes get free numbers); Ctrl+A selects all. Every user edit is one undo step of `GraphEdit`s (`NodesMoved`, `NodesAdded`, `NodesRemoved`, `WireAdded`, `WireRemoved`), posted as `GraphEdited { id, edits, cause }` for the application's own model; Ctrl+Z and Ctrl+Y or Ctrl+Shift+Z undo and redo (`undo()`, `redo()`, which return the edits), reported with `EditCause::Undo` or `Redo`. Changes from code post nothing and forget the undo steps. The wheel scrolls, Ctrl+wheel zooms around the pointer, and the middle button, Space with the left button, or the minimap pans, posting the canvas view's `ViewChanged`. Only the nodes and wires in the viewport are painted, and text under six points is left out, so a 500-node graph pans and zooms with the work of what is in view. Registered as `extra.node_graph` (`content_width`, `content_height`, `zoom`, `grid`, `grid_spacing`, `snap`, `minimap`; no nodes until `add_node`). Mockup: `docs/mockups/xw-7.10-1.png`. Showcase: the Node Graph page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/node_graph.rs`, the modules' unit tests, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/node-graph.md`, `docs/extra-widgets/node-graph.md`.

**Documentation.** A widget page in `pushrod-docs/docs/extra-widgets/`.

### 7.11 ([#785](https://github.com/KenSuenobu/rust-pushrod/issues/785)): Waveform view and transport bar

**Problem Statement.** Audio editing, sound-library and media apps need to see and select audio.

**Solution / Scope.**

- Waveform from sample data (mono or stereo), with peak caching for long files; zoom and scroll; selection; markers; a playhead.
- A transport bar (play, pause, stop, loop, time display); playback through SDL audio in an example.
- Mockup first in `docs/mockups/`, and a page in the extra widgets gallery and Showcase.

**Acceptance Criteria.**

- A one-hour file zooms from overview to samples smoothly
- Selection and markers report times
- The example plays the selection

**Parallelism / Dependencies.** Parallelizable. None.

**Technical Stack.** Rust, Pushrod

**Status:** done (#785). `pushrod-extra-widgets/src/waveform.rs`, with the peak cache in `waveform/peaks.rs`. `Waveform::new().audio(rate, channels)` draws a lane for each channel (mono or stereo) from a cache of the smallest and largest sample of every block of 64, 128, ... frames, so an hour draws as quickly as a second; it zooms from the whole recording to 32 pixels a sample (Ctrl+wheel, `+`, `-`, `0`, `set_frames_per_pixel`) and scrolls with the `"time"` scroll bar. Dragging selects (`get_selection`, `selected_frames`), `M` adds a numbered marker at the playhead and its flag drags it, and clicking moves the playhead; each posts `WaveformChanged` with times in seconds. The transport bar has Play and Pause, Stop, Loop, and the time; `play()` moves the playhead in real time through the selection, around again when looping, and the buttons, Space, `L`, and reaching the end post `TransportChanged`. Registered as `extra.waveform` (`looping`; no audio until `set_audio`). The example `pushrod-extra-showcase/examples/waveform_player.rs` plays the selection through SDL audio. Mockup: `docs/mockups/xw-7.11-1.png`. Showcase: the Waveform page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/waveform.rs`, the modules' unit tests, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/waveform.md`, `docs/extra-widgets/waveform.md`.

**Documentation.** A widget page in `pushrod-docs/docs/extra-widgets/`.

### 7.12 ([#786](https://github.com/KenSuenobu/rust-pushrod/issues/786)): On-screen keyboard and numeric keypad

**Problem Statement.** Touch kiosks and embedded panels have no physical keyboard.

**Solution / Scope.**

- A full keyboard (layouts from data, starting with US English), shift and symbols pages; a numeric keypad.
- Keys send text and key events to the focused widget, as a physical keyboard would; shows and hides with focus in a text field when enabled.
- Mockup first in `docs/mockups/`, and a page in the extra widgets gallery and Showcase.

**Acceptance Criteria.**

- Typing on the keyboard enters text in the focused field
- The keypad enters numbers
- It shows and hides with focus when enabled

**Parallelism / Dependencies.** Parallelizable. None.

**Technical Stack.** Rust, Pushrod

**Status:** done (#786). `pushrod-extra-widgets/src/onscreen_keyboard.rs`, with the layouts in `onscreen_keyboard/layout.rs`. `OnscreenKeyboard::new(layout)` draws a `KeyboardLayout`: named pages of rows of keys read from text (`KeyboardLayout::parse`), with `us_english()` (`letters`, `shift`, `symbols`) and `numeric_keypad()` (`digits`) built in. A key released over sends the key press, the text, and the release through the new core `EventCtx::send_input`, which the engine routes as typed input, so the focused field, filters, shortcuts, and Tab behave as for a physical keyboard; Back, Return, and Tab send keys only; Shift shows capitals once, then locks, then goes back; `?123` and `ABC` switch to and from the symbols. The keyboard takes no focus and keeps it in the field with the new core `Behavior::NO_FOCUS_ON_PRESS`; with `follow_focus` it shows itself while a text editor has the focus, read with the new core `EventCtx::text_input_wanted`. Posts `KeyTapped` (`OnscreenKeyboardCallbacks::on_key_tap`). Registered as `extra.onscreen_keyboard` (`layout`, `follow_focus`). Mockup: `docs/mockups/xw-7.12-1.png`. Showcase: the On-screen Keyboard page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/onscreen_keyboard.rs`, the layout module's unit tests, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`, and in the core `tests/sent_input.rs` and `tests/focus.rs`. Docs: `pushrod-docs/docs/extra-widgets/onscreen-keyboard.md`, `docs/extra-widgets/onscreen-keyboard.md`.

**Documentation.** A widget page in `pushrod-docs/docs/extra-widgets/`.

### 7.13 ([#787](https://github.com/KenSuenobu/rust-pushrod/issues/787)): Gauge: a read-only style of the dial

**Problem Statement.** Dashboards show values on analog gauges; the dial (2.4) is an input.

**Solution / Scope.**

- A read-only style of the dial: scale with ticks and labels, colored ranges (normal, warning, danger), a needle with optional smoothing, and the value as text.
- Mockup first in `docs/mockups/`, and a page in the extra widgets gallery and Showcase.

**Acceptance Criteria.**

- The gauge shows values and ranges correctly
- It is read-only and announces its value to screen readers

**Parallelism / Dependencies.** Parallelizable. After 2.4 (#127).

**Technical Stack.** Rust, Pushrod

**Status:** done (#787). `Gauge` in `pushrod-extra-widgets/src/dial/gauge.rs`, exposed as `dial::Gauge` and registered as `extra.gauge` (`min`, `max`, `value`, `warning`, `danger`, `ticks`, `label`, `unit`, `smoothing`). It is a type of its own beside `Dial`, takes no input or focus, and emits no events; a screen reader hears a read-only value named by the label, saying when it is past a threshold. With smoothing the needle glides on animation ticks the application requests, and jumps with reduced motion. Mockup: `docs/mockups/xw-7.13-1.png`. Showcase: the Gauge page in `pushrod-extra-showcase`. Tests: `pushrod-extra-widgets/tests/gauge.rs`, `tests/register.rs`, `pushrod-extra-showcase/tests/shell.rs`. Docs: `pushrod-docs/docs/extra-widgets/gauge.md`, `docs/extra-widgets/gauge.md`.

**Documentation.** A widget page in `pushrod-docs/docs/extra-widgets/`.

### 7.14 ([#788](https://github.com/KenSuenobu/rust-pushrod/issues/788)): Print preview, page setup and print dialogs

**Problem Statement.** These were turned down because Pushrod had no printing. Chassis v3 14.6 adds printing (report output), so the dialogs are now needed.

**Solution / Scope.**

- A print preview (pages, zoom, page navigation), a page setup dialog (paper size, orientation, margins), and a print dialog (printer, copies, range).
- The native print dialog where a platform offers one through SDL or the operating system; Pushrod's own elsewhere.
- Mockup first in `docs/mockups/`, and a page in the extra widgets gallery and Showcase.

**Acceptance Criteria.**

- Preview shows the pages the report will print
- Page setup changes are reflected in the preview
- Printing works on Linux, macOS and Windows

**Parallelism / Dependencies.** Not parallelizable. After Chassis v3 14.6 (printing).

**Technical Stack.** Rust, Pushrod

**Documentation.** A widget page in `pushrod-docs/docs/extra-widgets/`.

## Work Order

Work in this order; items in the same milestone can run in parallel unless their dependencies say otherwise. Each item also needs the Pushrod issues it lists; the [Order of Execution](roadmaps/ORDER_OF_EXECUTION.md) places every item after them.

```mermaid
flowchart LR
  P["Pushrod v0.1 and v0.2 (MVP)"] --> X1["Extra widgets 1: crate and Chassis widgets"]
  X1 --> CH["Chassis MVP (uses the X1 widgets)"]
  X1 --> X2["Extra widgets 2: everyday controls and pickers (extra-widgets MVP)"]
  X2 --> X3["Extra widgets 3: specialized views and assistants"]
```

**Extra widgets 1: crate and Chassis widgets** (MVP)

The crate, its showcase pages, the popover, and the generic widgets the Chassis MVP uses: tool palette, property grid, breadcrumb bar, drawer, drag value, log view, canvas view, and command palette.

1. 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)) Create the pushrod-extra-widgets crate — needed by the Chassis MVP
2. 1.2 ([#253](https://github.com/KenSuenobu/rust-pushrod/issues/253)) Extra widgets in the Pushrod Showcase
3. 1.3 ([#254](https://github.com/KenSuenobu/rust-pushrod/issues/254)) Popover: a floating panel anchored to a control — needed by the Chassis MVP
4. 2.6 ([#42](https://github.com/KenSuenobu/rust-pushrod/issues/42)) Tool palette (grid of tool buttons) — needed by the Chassis MVP
5. 2.9 ([#302](https://github.com/KenSuenobu/rust-pushrod/issues/302)) Drag value (numeric scrubber) — needed by the Chassis MVP
6. 4.5 ([#255](https://github.com/KenSuenobu/rust-pushrod/issues/255)) Property grid (name and value inspector) — needed by the Chassis MVP
7. 4.9 ([#256](https://github.com/KenSuenobu/rust-pushrod/issues/256)) Breadcrumb bar (path control) — needed by the Chassis MVP
8. 4.13 ([#303](https://github.com/KenSuenobu/rust-pushrod/issues/303)) Log view (append-only output) — needed by the Chassis MVP
9. 4.14 ([#304](https://github.com/KenSuenobu/rust-pushrod/issues/304)) Canvas view (zoomable surface of items) — needed by the Chassis MVP
10. 5.1 ([#257](https://github.com/KenSuenobu/rust-pushrod/issues/257)) Drawer (collapsible side panel) — needed by the Chassis MVP
11. 6.9 ([#305](https://github.com/KenSuenobu/rust-pushrod/issues/305)) Command palette — needed by the Chassis MVP

**Extra widgets 2: everyday controls and pickers** (MVP)

Controls and pickers most applications reach for: menu and split buttons, segmented control, stepper, dial, level indicator, calendar, date and time pickers, color and font choosers, path field, tree view, check and editable lists, accordion, sidebar, and the common dialogs, sparklines, pagination, ratings, and toasts.

1. 2.1 ([#258](https://github.com/KenSuenobu/rust-pushrod/issues/258)) Menu button and split button
2. 2.2 ([#50](https://github.com/KenSuenobu/rust-pushrod/issues/50)) Segmented control
3. 2.3 ([#259](https://github.com/KenSuenobu/rust-pushrod/issues/259)) Stepper (up and down arrows)
4. 2.4 ([#127](https://github.com/KenSuenobu/rust-pushrod/issues/127)) Dial (rotary knob)
5. 2.5 ([#54](https://github.com/KenSuenobu/rust-pushrod/issues/54)) Level indicator (meter)
6. 2.10 ([#306](https://github.com/KenSuenobu/rust-pushrod/issues/306)) Range slider (two thumbs)
7. 3.1 ([#260](https://github.com/KenSuenobu/rust-pushrod/issues/260)) Calendar (month view)
8. 3.2 ([#91](https://github.com/KenSuenobu/rust-pushrod/issues/91)) Date picker
9. 3.3 ([#261](https://github.com/KenSuenobu/rust-pushrod/issues/261)) Time field and date-time field
10. 3.4 ([#46](https://github.com/KenSuenobu/rust-pushrod/issues/46)) Color well and color picker
11. 3.5 ([#129](https://github.com/KenSuenobu/rust-pushrod/issues/129)) Font chooser
12. 3.6 ([#262](https://github.com/KenSuenobu/rust-pushrod/issues/262)) Path field (file or folder with Browse)
13. 3.10 ([#307](https://github.com/KenSuenobu/rust-pushrod/issues/307)) Token field (tags in a field)
14. 4.1 ([#55](https://github.com/KenSuenobu/rust-pushrod/issues/55)) Tree view (outline)
15. 4.6 ([#263](https://github.com/KenSuenobu/rust-pushrod/issues/263)) Check list
16. 4.7 ([#264](https://github.com/KenSuenobu/rust-pushrod/issues/264)) Editable list (add, remove, reorder)
17. 4.15 ([#308](https://github.com/KenSuenobu/rust-pushrod/issues/308)) Rich text view (formatted, read-only)
18. 5.2 ([#265](https://github.com/KenSuenobu/rust-pushrod/issues/265)) Accordion (one section open at a time)
19. 5.3 ([#266](https://github.com/KenSuenobu/rust-pushrod/issues/266)) Sidebar (navigation list)
20. 6.1 ([#267](https://github.com/KenSuenobu/rust-pushrod/issues/267)) Input dialog (ask for one value)
21. 6.2 ([#268](https://github.com/KenSuenobu/rust-pushrod/issues/268)) Progress dialog
22. 6.3 ([#269](https://github.com/KenSuenobu/rust-pushrod/issues/269)) Task dialog (alert with details and options)
23. 6.10 ([#309](https://github.com/KenSuenobu/rust-pushrod/issues/309)) Recent files menu
24. 2.11 ([#475](https://github.com/KenSuenobu/rust-pushrod/issues/475)) Sparkline (word-sized trend line)
25. 2.12 ([#478](https://github.com/KenSuenobu/rust-pushrod/issues/478)) Pagination (page navigator)
26. 2.13 ([#479](https://github.com/KenSuenobu/rust-pushrod/issues/479)) Rating (stars)
27. 6.11 ([#477](https://github.com/KenSuenobu/rust-pushrod/issues/477)) Toast notifications

**Extra widgets 3: specialized views and assistants**

Specialized views and assistants: ruler, shortcut field, image well, new-password, character picker, column browser, icon grid, data grid, dual list, filter field, rule editor, image viewer, document tabs, wizard, settings and about dialogs, find bar, shortcuts editor, charts, and a dock layout.

1. 2.7 ([#270](https://github.com/KenSuenobu/rust-pushrod/issues/270)) Ruler
2. 2.8 ([#271](https://github.com/KenSuenobu/rust-pushrod/issues/271)) Shortcut field (key combination recorder)
3. 3.7 ([#272](https://github.com/KenSuenobu/rust-pushrod/issues/272)) Image well
4. 3.8 ([#273](https://github.com/KenSuenobu/rust-pushrod/issues/273)) New password (enter, confirm, strength)
5. 3.9 ([#274](https://github.com/KenSuenobu/rust-pushrod/issues/274)) Character picker
6. 4.2 ([#45](https://github.com/KenSuenobu/rust-pushrod/issues/45)) Column browser
7. 4.3 ([#275](https://github.com/KenSuenobu/rust-pushrod/issues/275)) Icon grid view
8. 4.4 ([#276](https://github.com/KenSuenobu/rust-pushrod/issues/276)) Data grid (editable table)
9. 4.10 ([#277](https://github.com/KenSuenobu/rust-pushrod/issues/277)) Filter field (live filter for lists, tables, and trees)
10. 4.8 ([#278](https://github.com/KenSuenobu/rust-pushrod/issues/278)) Dual list (list builder)
11. 4.11 ([#279](https://github.com/KenSuenobu/rust-pushrod/issues/279)) Rule editor (query builder)
12. 4.12 ([#280](https://github.com/KenSuenobu/rust-pushrod/issues/280)) Image viewer (zoom and pan)
13. 5.4 ([#281](https://github.com/KenSuenobu/rust-pushrod/issues/281)) Document tabs (closable and reorderable)
14. 6.4 ([#282](https://github.com/KenSuenobu/rust-pushrod/issues/282)) Wizard (step-by-step assistant)
15. 6.5 ([#283](https://github.com/KenSuenobu/rust-pushrod/issues/283)) Settings dialog
16. 6.6 ([#284](https://github.com/KenSuenobu/rust-pushrod/issues/284)) About dialog
17. 6.7 ([#285](https://github.com/KenSuenobu/rust-pushrod/issues/285)) Find and replace bar
18. 6.8 ([#286](https://github.com/KenSuenobu/rust-pushrod/issues/286)) Keyboard shortcuts editor
19. 4.16 ([#474](https://github.com/KenSuenobu/rust-pushrod/issues/474)) Charts: line, bar, area, and donut
20. 5.5 ([#476](https://github.com/KenSuenobu/rust-pushrod/issues/476)) Dock layout: tabbed panes that can be rearranged and pulled out

## Chassis

The Chassis MVP uses these extra widgets; the Chassis issues list them as requirements and the Order of Execution builds them just before the Chassis phase that first needs them.

| Extra widget | Chassis issues |
|---|---|
| 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)) Create the pushrod-extra-widgets crate | Chassis 1.4 [#170](https://github.com/KenSuenobu/rust-pushrod/issues/170) Commands, menus, and shortcuts, Chassis 2.3 [#173](https://github.com/KenSuenobu/rust-pushrod/issues/173) Project drawer, Chassis 3.1 [#178](https://github.com/KenSuenobu/rust-pushrod/issues/178) Design surface, Chassis 3.2 [#179](https://github.com/KenSuenobu/rust-pushrod/issues/179) Widget palette, Chassis 3.8 [#185](https://github.com/KenSuenobu/rust-pushrod/issues/185) Layout managers in the designer, Chassis 4.1 [#186](https://github.com/KenSuenobu/rust-pushrod/issues/186) Inspector drawer, Chassis 4.2 [#187](https://github.com/KenSuenobu/rust-pushrod/issues/187) Property grid, Chassis 4.3 [#188](https://github.com/KenSuenobu/rust-pushrod/issues/188) Typed property editors, Chassis 6.2 [#196](https://github.com/KenSuenobu/rust-pushrod/issues/196) Build and run, Chassis 9.7 [#318](https://github.com/KenSuenobu/rust-pushrod/issues/318) Assistant activity, review mode, and safety, Chassis 9.9 [#320](https://github.com/KenSuenobu/rust-pushrod/issues/320) Assistant drawer: chat inside Chassis |
| 1.3 ([#254](https://github.com/KenSuenobu/rust-pushrod/issues/254)) Popover: a floating panel anchored to a control | Chassis 1.4 [#170](https://github.com/KenSuenobu/rust-pushrod/issues/170) Commands, menus, and shortcuts |
| 2.6 ([#42](https://github.com/KenSuenobu/rust-pushrod/issues/42)) Tool palette (grid of tool buttons) | Chassis 3.2 [#179](https://github.com/KenSuenobu/rust-pushrod/issues/179) Widget palette |
| 2.9 ([#302](https://github.com/KenSuenobu/rust-pushrod/issues/302)) Drag value (numeric scrubber) | Chassis 4.3 [#188](https://github.com/KenSuenobu/rust-pushrod/issues/188) Typed property editors |
| 4.5 ([#255](https://github.com/KenSuenobu/rust-pushrod/issues/255)) Property grid (name and value inspector) | Chassis 4.2 [#187](https://github.com/KenSuenobu/rust-pushrod/issues/187) Property grid |
| 4.9 ([#256](https://github.com/KenSuenobu/rust-pushrod/issues/256)) Breadcrumb bar (path control) | Chassis 3.8 [#185](https://github.com/KenSuenobu/rust-pushrod/issues/185) Layout managers in the designer |
| 4.13 ([#303](https://github.com/KenSuenobu/rust-pushrod/issues/303)) Log view (append-only output) | Chassis 6.2 [#196](https://github.com/KenSuenobu/rust-pushrod/issues/196) Build and run, Chassis 9.7 [#318](https://github.com/KenSuenobu/rust-pushrod/issues/318) Assistant activity, review mode, and safety |
| 4.14 ([#304](https://github.com/KenSuenobu/rust-pushrod/issues/304)) Canvas view (zoomable surface of items) | Chassis 3.1 [#178](https://github.com/KenSuenobu/rust-pushrod/issues/178) Design surface |
| 5.1 ([#257](https://github.com/KenSuenobu/rust-pushrod/issues/257)) Drawer (collapsible side panel) | Chassis 2.3 [#173](https://github.com/KenSuenobu/rust-pushrod/issues/173) Project drawer, Chassis 4.1 [#186](https://github.com/KenSuenobu/rust-pushrod/issues/186) Inspector drawer, Chassis 9.7 [#318](https://github.com/KenSuenobu/rust-pushrod/issues/318) Assistant activity, review mode, and safety, Chassis 9.9 [#320](https://github.com/KenSuenobu/rust-pushrod/issues/320) Assistant drawer: chat inside Chassis |
| 6.9 ([#305](https://github.com/KenSuenobu/rust-pushrod/issues/305)) Command palette | Chassis 1.4 [#170](https://github.com/KenSuenobu/rust-pushrod/issues/170) Commands, menus, and shortcuts |

## Sources

- [Qt 6: Qt Widgets classes](https://doc.qt.io/qt-6/widget-classes.html)
- [GTK 4: widget gallery (visual index)](https://docs.gtk.org/gtk4/visual_index.html)
- [libadwaita: widget gallery](https://gnome.pages.gitlab.gnome.org/libadwaita/doc/main/widget-gallery.html)
- [KDE Frameworks: KWidgetsAddons class list](https://api.kde.org/frameworks/kwidgetsaddons/html/annotated.html)
- [Apple: AppKit documentation](https://developer.apple.com/documentation/appkit)
- [O'Reilly: Motif Programming Manual (open book)](https://oreilly.com/openbook/motif/vol6a/Vol6a_html/toc.html)
- [AmigaOS documentation wiki: ReAction](https://wiki.amigaos.net/wiki/ReAction)
- [AmigaOS documentation wiki: BOOPSI class reference](https://wiki.amigaos.net/wiki/BOOPSI_Class_Reference)
- [Microsoft: Win32 common controls](https://learn.microsoft.com/en-us/windows/win32/controls/individual-control-info)
- [FreeMiNT: TOS.HYP (Atari GEM AES reference)](https://freemint.github.io/tos.hyp/en/index.html)
- Apple's Mac OS 8 Appearance Manager and Control Manager (classic Mac OS Toolbox) documentation
- MUI (Magic User Interface) class documentation for AmigaOS

