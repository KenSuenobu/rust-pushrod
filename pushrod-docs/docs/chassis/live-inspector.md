---
sidebar_position: 7.7
title: Live inspector
description: Look into your running application from Chassis. Browse its widgets, pick one on screen, change its values while it runs, copy them into the form, watch its events, and see what it spends on each frame.
---

# Live inspector

Why is that button disabled? Would 260 pixels be wide enough? While your application runs, Chassis can answer: it shows the application's widgets as they are now, lets you change them without rebuilding, and lists the events they get.

![The Chassis window while the contacts application runs. The project drawer shows the Live tab with contacts, its process ID, the Pick Widget button, and the widget tree with NameField selected. The inspector shows NameField (live), its values with a dot beside the changed text and width, the Apply to form button, and the event log](/img/screenshots/chassis-live-inspector.png)

## Start

1. **Press F5** to [run](./getting-started.md#build-and-run) the project.
2. When the application is up, a **Resources / Live** switch appears in the project drawer. **Click Live**.
3. **Click a widget** in the tree, or [pick it](#pick-a-widget) in the application.

The inspector on the right now shows that widget, with **(live)** after its name, and the application draws an outline around it.

To go back to the project, **click Resources**. The switch goes away when the application ends.

The switch does not appear? See [What you need](#what-you-need).

## The Live tab

The tab names the application and its process ID, and lists its widgets, each inside the widget that holds it. A widget from a form has the name you gave it in the designer, with its type: `SaveButton (Button)`. A widget your code made without a name shows its type alone.

The tree follows the application. A widget it adds or removes appears or goes within a quarter of a second. When the selected widget is removed, the status bar says so.

### Pick a widget

**Press Ctrl+Shift+C** (**Cmd+Shift+C** on macOS), **click Pick Widget** in the Live tab, or **choose Run ▸ Pick Widget**. Then go to your application:

- The widget under the pointer is outlined as you move.
- **Click** one, and it is selected in Chassis. The application doesn't get the click, so picking a **Delete** button deletes nothing.
- **Press Escape** in the application to cancel, or run **Pick Widget** again in Chassis.

A click on a part of a larger widget, such as the scroll bar of a list, picks the larger widget. The parts are in the tree.

## Change values

The inspector lists the widget's values, grouped as in the [property grid](./inspector.md#the-property-grid), and keeps them current. **Change one** and the running application changes at once.

A changed value is **live**: it is in the running application only. Its row has a dot (**•**) and is bold, and the line under the widget's type says `• live: only in the running application`. Your form file is as it was, and the value is gone when the application ends.

- **Press Delete** on a marked row to put its first value back.
- If the widget refuses a value, the row goes back to what the application has, and the status bar says why.
- The `name` can't be changed here: it is how Chassis finds the widget in your form.

### Apply to form

Like what you see? **Click Apply to form**. Chassis opens the widget's form in the Designer, selects the widget, and copies every value marked on it into the form, as if you had typed them there. **Undo** (Ctrl+Z) takes them all back in one step. Save, and the next run starts with them.

Good to know:

- Undo changes the form, not the running application.
- A value the designer can't set stays live, and the status bar names it. Examples are the position of a widget [a layout](./designing-forms.md) places, and a value only your code sets.
- The button is disabled while nothing is marked, and for a widget that is on none of the open project's forms.
- When forms share a widget name, Chassis takes the form the widget is on in the application, if it can tell, or else the open one.

## Watch events

Under the values, **EVENTS** lists what happens to the selected widget as it happens: presses, clicks, keys, focus, changed values. Each line is the event as your code would print it.

**Type in Filter** to show only the events that contain every word you type, in any case: `clicked left`. The list starts empty for each widget you select, and keeps the newest 1,000 events.

Pointer movement and timer ticks are left out, as they would push out everything else.

## Performance

Is the form slow, or holding more memory than you expected? While your application runs, **choose Run ▸ Performance**. The panel opens below the editor, over the output.

![The Chassis window while the contacts application runs, with the Performance panel below the designer: the Flash Repaints check box, the average and longest frame time, the texture count with its memory and budget, the last frame's widget counts, the frame-time chart, and the hot list led by NameField](/img/screenshots/chassis-performance.png)

| It shows | Meaning |
|---|---|
| **frame ms** | The average and the longest time to paint and present a frame, over the last 10 seconds |
| **textures** | How many textures the application holds, their memory, and the [texture budget](../guides/devtools.md#frame-statistics) if there is one |
| **last frame** | How many widgets asked to be repainted, and how many were painted: widgets that share a texture are painted together |
| The chart | The longest frame of each tenth of a second, over the last 10 seconds |
| The hot list | Up to ten widgets that asked to be repainted most often, with how often |

An application that changes nothing draws no frames, so the chart is flat.

- **Turn on Flash Repaints** to see repaints in the application itself: every widget that asks to be repainted gets a dithered orange outline for a quarter of a second. One that keeps flashing repaints all the time.
- **Click a row** of the hot list to select that widget in the [Live tab](#the-live-tab), with its values and events.
- **Click Close**, or run **Performance** again, to close the panel. Flash Repaints goes off, and Chassis stops asking for statistics.

The chart, the hot list, and Flash Repaints need a `pushrod` new enough to report frames. With an older one, the panel shows the texture totals and says to update.

## What you need

The application must run Pushrod's [devtools agent](./debugging.md#the-devtools-agent), and be started by **Run** in Chassis:

| | |
|---|---|
| A project made with this version of Chassis | Nothing to do |
| An older project | [Add the two parts of the agent](./debugging.md#the-devtools-agent) |
| The application started from your IDE or a terminal | Not shown in Chassis |
| A release build | Never: it has no agent |
| [Chassis in a browser](./in-the-browser.md) | Not available, as no program runs there |

**Pick Widget** also needs a `pushrod` with the agent's `pick` method. With an older one, the status bar says to update; everything else works.

## How it works

```mermaid
flowchart LR
    run["Run starts the application"] --> file["target/chassis/devtools.json"]
    file --> worker["Chassis connects"]
    worker <-->|"tree, get_properties, set_property, pick, events, stats, repaint_overlay"| agent["Agent in the application"]
    worker --> tab["Live tab"]
    worker --> inspector["Live inspector"]
    worker --> panel["Performance panel"]
    inspector -->|"Apply to form"| form["Form file, undoable"]
```

Chassis talks to the agent on your computer only, over the messages in the [Devtools guide](../guides/devtools.md). While neither the Live tab nor the Performance panel is showing, it asks the application for nothing, so your application runs as it would without Chassis.
