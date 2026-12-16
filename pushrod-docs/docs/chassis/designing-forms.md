---
sidebar_position: 1.5
title: Designing forms
description: How the Designer tab shows the open form exactly as it looks at run time, on a gray canvas with a dotted grid, with its widgets selected instead of operated, how to change the grid, and how the widget palette lists every registered widget type.
---

# Designing forms

The **Designer** tab shows the open form on the **design surface**: a gray canvas with a dotted grid. The form looks exactly as it does when your application runs, but its widgets do not react. A click selects a widget instead of pressing it.

![The Designer tab: ContactDialog in its frame on a gray canvas with a dotted grid; the frame's white title strip reads ContactDialog; the form holds Name, E-mail, and Phone labels with text fields reading Jane Doe, jane.doe@example.com, and 555-0100, a checked Send me product updates check box, a separator, and Cancel and OK buttons; the OK button is selected, with a black outline and eight square handles; the status bar reads contacts.prsc, ContactDialog · 10 widgets, OkButton (Button) x 320 y 220 90 × 28, and Grid 8 px; below the project drawer, the PALETTE section holds a Search widgets field and the Basic section, expanded, listing Label, Boxed Label, Button, Image Button, Check Box, Radio Button, Text Field, Separator, Glyph Button, Image, Icon, and Validation Summary, each with its icon, followed by the collapsed Values, Containers, and Lists sections](/img/screenshots/chassis-designer.png)

## The form, as it runs

Chassis builds the form from the project's resource file, through the same widget registry and form loader the generated application uses. Every widget has the position, size, text, and flags the resource file gives it, so a default button keeps its ring and a checked box stays checked.

The form sits near the canvas's upper left-hand corner, in a frame: a light gray body, a black border, and a white title strip that names the form. The grid's dots continue across the body, lined up with the canvas's, so you can place widgets against them.

A form whose root has no color of its own is drawn on the same light gray when the application runs: the `src/main.rs` that **File ▸ New** generates gives it that color after loading the form.

- **Double-click a form** in the project drawer to show it on the design surface. Opening another form replaces it.
- If a form cannot be built (for example, it uses a widget type that is not registered), the design surface stays empty and the status bar says why.

## Widgets don't react

The form is in Pushrod's **design mode** (see [Design mode hooks for Chassis](../forms/design-mode-hooks-for-chassis.md)). Design mode takes every click, key, and wheel turn meant for the form, so:

- **Click a widget** to select it. It is not pressed, toggled, or typed into, and no handler runs.
- **Shift+click** adds a widget to the selection or takes it out.
- The selection shows a black outline with eight square handles, drawn over the form.
- **Dragging** a widget or a handle does nothing yet: the form is designed in selection-only mode, so it never drifts from the resource file and leaves the undo history alone.

Moving, resizing, and the inspector follow in later releases.

```mermaid
flowchart LR
    click[Click on the form] --> design[Design mode]
    design --> select[The widget is selected]
    design -.->|never| widget[The widget reacts]
    click2[Click or wheel on the gray canvas] --> canvas[The canvas scrolls]
```

## Scrolling

| Gesture | What it does |
|---|---|
| **Wheel** over the gray canvas | Scrolls up and down |
| **Shift+wheel** | Scrolls sideways |
| **Middle button drag**, or **Space** and the left button | Pans |

The surface is shown at 100%. Zooming to 200% needs Pushrod to draw a scaled widget tree, which it cannot do yet, so **Ctrl+wheel** leaves the zoom at 100% and the canvas where it was scrolled to.

## The grid

The grid is a dot every 8 pixels to begin with. Change it from the **View** menu:

| Command | What it does |
|---|---|
| **View ▸ Show Grid** | Hides the grid, on the canvas and across the form, or shows it again. The status bar says `Grid hidden` while it is hidden. |
| **View ▸ Larger Grid** | The next size up: 4, 8, 12, 16, then 24 pixels. |
| **View ▸ Smaller Grid** | The next size down. |

The status bar's grid field always shows the size (`Grid 8 px`). The grid commands apply while a form is open.

## The widget palette

The **Palette** section, below the project drawer on the left, lists every widget type you can put on a form, each with its icon and name.

- **Sections** group the types: **Basic** (labels, buttons, check boxes, text fields, and the like), **Values** (slider, progress bar, scroll bar), **Containers** (group box, frame, panel, tab view), **Lists** (list view), and **Layouts**. A section with no types is left out, so **Layouts** appears once a layout is registered.
- **Widget libraries** get a section of their own. The palette is built from the widget registry, so a library that registers its types appears without any change to Chassis: its section is titled from its type-name prefix (`acme.rating` is **Rating** in **Acme**, and `acme_charts.pie_chart` is **Pie Chart** in **Acme Charts**). See [Widget libraries](../concepts/widget-libraries.md) for writing one.
- **Click a section's title** to expand or collapse it. **Basic** starts expanded.
- **Type in Search widgets** to keep only the types whose name holds the text, ignoring case. Sections without a match hide and the others open; clearing the field puts every section back as it was.
- **Press a type** to select it, and **drag** it out to carry it. Dropping it on the form to create the widget comes with drag and drop placement in a later release.

```mermaid
flowchart LR
    registry[Widget registry] --> sections[Basic, Values, Containers, Lists, Layouts, and one section per library]
    search[Search widgets] --> filter[Only matching types show]
    filter --> hide[Sections without a match hide]
    sections --> drag[Press and drag a type]
```
