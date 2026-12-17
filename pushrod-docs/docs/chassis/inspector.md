---
sidebar_position: 6
title: The inspector
description: The Chassis inspector drawer, which shows the selected widget, or the form, or the handler under the code caret, and collapses with F4.
---

# The inspector

The inspector is the drawer on the right of the Chassis window. It shows what you have selected and leaves the form uncovered: it is a drawer, not a callout, so it stays open between selections and has room for long lists.

![The Chassis window with the inspector on the right](/img/screenshots/chassis-inspector.png)

## What it shows

From the top:

1. The widget's **name**, such as `OkButton`.
2. Its **type**, **ID**, and **registry type name**, such as `Button · ID 7 · pushrod.button`.
3. Two tabs, **Properties** and **Events**. Properties holds the layout (position and size); Events names the handler.

## What it follows

| You are in | The inspector shows |
|---|---|
| The Designer, a widget selected | That widget |
| The Designer, nothing selected | The form's own properties |
| The Code tab, the caret inside a handler | That handler |

```mermaid
flowchart LR
    select[Designer selection] --> target[Inspector target]
    caret[Code caret] --> handler[Handler at the caret] --> target
    none[Nothing selected] --> form[The form] --> target
    target --> show[Name, details, tabs]
```

## Collapsing and restoring

Press **F4**, choose **View ▸ Toggle Inspector**, or click the **×** at the top right to collapse the inspector. The editor takes its width. Press **F4** or choose **View ▸ Toggle Inspector** again to restore it at its previous width.

## For developers

The drawer lives in `chassis::inspector`: `InspectorTarget` says what is shown, `target` works it out from the application state, `handler_at` finds the handler a caret is in, and `refresh` updates the widgets.
