---
sidebar_position: 6
title: The inspector
description: The Chassis inspector drawer and its property grid, which shows and edits the selected widget, the form, or its layout settings, and collapses with F4.
---

# The inspector

The inspector is the drawer on the right of the Chassis window. It shows what you have selected and leaves the form uncovered: it is a drawer, not a callout, so it stays open between selections and has room for long lists.

![The Chassis window with the inspector on the right](/img/screenshots/chassis-inspector.png)

## What it shows

From the top:

1. The widget's **name**, such as `OkButton`.
2. Its **type**, **ID**, and **registry type name**, such as `Button · ID 7 · pushrod.button`.
3. Two tabs, **Properties** and **Events**. Properties holds the property grid (below); Events names the handler the Code tab's caret is in.

## What it follows

| You are in | The inspector shows |
|---|---|
| The Designer, a widget selected | That widget |
| The Designer, nothing selected | The form's own properties |
| The Code tab, the caret inside a widget's handler | That widget, which is also selected, on the Events tab |
| The Code tab, the caret inside another function | That function |

The inspector switches to **Events** while the Code tab is active, and back to the tab it had when you return to the Designer. See [Events and code](./events-and-code.md).

```mermaid
flowchart LR
    select[Designer selection] --> target[Inspector target]
    caret[Code caret] --> handler[Handler at the caret, and its widget] --> target
    none[Nothing selected] --> form[The form] --> target
    target --> show[Name, details, tabs]
```

## The property grid

The **Properties** tab lists every property of the selected widget, label on the left and value on the right, grouped under headers you can collapse. Nothing is selected? It shows the form's own properties. Several widgets selected, or the Code tab's caret in a function that is no widget's handler? It is empty.

![The property grid for a selected OK button](/img/screenshots/chassis-property-grid.png)

| Header | What is under it |
|---|---|
| **Identity** | The widget's `name` (read-only) and its `text`, `title`, or `label` |
| **Layout** | `x`, `y`, `width`, `height` |
| **Behavior** | `hidden`, `enabled`, `tooltip`, `cursor`, `behavior`, `state`, and the type's true-or-false values |
| **Appearance** | `color`, fonts, and the type's other colors |
| The type's name, such as **Button** or **Rating** | The type's own properties that fit no header above |
| **Row Layout**, **Column Layout**, **Form Layout** | A selected layout's own settings (see below) |
| **In Row**, **In Column**, **In Form** | The selection's settings inside its parent's layout (see below) |

The rows come from Pushrod's property introspection, so any widget appears, including widgets from another library such as `acme.rating`. Values changed from the type's defaults are drawn in bold.

### Editing a value

Click a value to edit it: type and press **Return** for text and numbers, pick from the list for an alignment, or click a check box. The change shows on the form at once, is written to the resource file, and is one step for **Edit ▸ Undo** (Ctrl+Z) and **Redo** (Ctrl+Y). **Escape** cancels an edit; **Delete** sets a value back to its default.

Some rows can't be edited:

- `name`, because renaming a widget renames its handlers too.
- `x` and `y` of the form itself, which the designer places.
- `x`, `y`, `width`, and `height` of a widget inside a layout, which the layout sets.

### Layout sections

Inside a Row, Column, or Form layout, an **In Row** (or **In Column**, **In Form**) section holds the selection's settings there, as in the layout mockups:

| Row | What it does |
|---|---|
| **Stretch** | Its share of the layout's spare space; `0` takes none |
| **Align** | Its alignment across the layout (`start`, `center`, `end`, `fill`): vertical in a row, horizontal in a column or Form layout |
| **Margin** | The space around it, on all four sides |
| **Column**, **Column span** | Form layout only: its cell's column (`0` labels, `1` fields) and how many columns it spans |

A selected layout, or the form when it has one, shows its own settings under **Row Layout** (or **Column Layout**, **Form Layout**):

| Row | Layouts | What it does |
|---|---|---|
| **Spacing** | All | The space between children, or between rows |
| **Margins** | All | The space inside the layout's edges |
| **Align items** | Row, Column | How the children are aligned across it |
| **Column spacing** | Form | The space between the label column and the fields |
| **Label align** | Form | How the labels are aligned |
| **Wrap below** | Form | The width below which labels go above their fields |

```mermaid
flowchart LR
    selection[Selection, or the form] --> grid[Property grid]
    introspection[Widget properties] --> grid
    file[Resource file: layouts] --> grid
    grid -->|edit| edit[One undo step]
    edit --> surface[The form, at once]
    edit --> saved[The resource file]
```

## Collapsing and restoring

Press **F4**, choose **View ▸ Toggle Inspector**, or click the **×** at the top right to collapse the inspector. The editor takes its width. Press **F4** or choose **View ▸ Toggle Inspector** again to restore it at its previous width.

## For developers

The drawer lives in `chassis::inspector`: `InspectorTarget` says what is shown, `target` works it out from the application state, and `refresh` updates the widgets. `chassis::code::view::function_at_caret` finds the function the caret is in.

The property grid lives in `chassis::inspector::grid`, built on the extra-widgets `PropertyGrid`. `DesignedProperties` is its `PropertySource`: it lists the introspected properties under the headers `category_of` chooses, plus `layout_rows` and `in_layout_rows`. Each committed edit becomes an `InspectorEdit` on the undo stack, which writes the value to the object in the resource file (`record_change`) and to the widget on the surface.
