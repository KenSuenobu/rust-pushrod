---
sidebar_position: 1.5
title: Designing forms
description: How the Designer tab shows the open form exactly as it looks at run time, on a gray canvas with a dotted grid; how to select, move, resize, and nudge its widgets; how they snap to the grid and to each other, and how to align and distribute them; how to change the grid; how the widget palette lists every registered widget type; and how to place widgets from it by drag and drop or click-then-click; and how to nest widgets in group boxes, bring them to the front or send them to the back, and set the Tab order.
---

# Designing forms

The **Designer** tab shows the open form on the **design surface**: a gray canvas with a dotted grid. The form looks exactly as it does when your application runs, but its widgets do not react. A click selects a widget instead of pressing it, and dragging moves and resizes it.

![The Designer tab: ContactDialog in its frame on a gray canvas with a dotted grid; the frame's white title strip reads ContactDialog; the form holds Name, E-mail, and Phone labels with text fields reading Jane Doe, jane.doe@example.com, and 555-0100, a checked Send me product updates check box, a separator, and Cancel and OK buttons; the OK button is selected, with a black outline, eight square handles, and the code indicator's triangle in its corner; the inspector lists its properties; the status bar reads contacts.prsc, ContactDialog · 10 widgets, OkButton (Button) x 320 y 220 90 × 28, and Grid 8 px; below the project drawer, the PALETTE section holds a Search widgets field and the Basic section, expanded, listing Label, Boxed Label, Button, Image Button, Check Box, Radio Button, Text Field, Separator, Glyph Button, Image, Icon, and Validation Summary, each with its icon, followed by the collapsed Values, Containers, Lists, and Layouts sections](/img/screenshots/chassis-designer.png)

## The form, as it runs

Chassis builds the form from the project's resource file, through the same widget registry and form loader the generated application uses. Every widget has the position, size, text, and flags the resource file gives it, so a default button keeps its ring and a checked box stays checked.

The form sits near the canvas's upper left-hand corner, in a frame: a light gray body, a black border, and a white title strip that names the form. The grid's dots continue across the body, lined up with the canvas's, so you can place widgets against them.

A form whose root has no color of its own is drawn on the same light gray when the application runs: the `src/main.rs` that **File ▸ New** generates gives it that color after loading the form.

- **Double-click a form** in the project drawer to show it on the design surface. Opening another form replaces it.
- A widget whose type Chassis doesn't have, such as one your application registers itself, is shown as a plain gray panel. The form file keeps its type and properties.
- If a form cannot be built (for example, a required property is wrong), the design surface stays empty and the status bar says why.

## Widgets don't react

The form is in Pushrod's **design mode** (see [Design mode hooks for Chassis](../forms/design-mode-hooks-for-chassis.md)). Design mode takes every click, key, and wheel turn meant for the form, so a widget is never pressed, toggled, or typed into, and no handler runs. Clicks and drags select, move, and resize instead.

```mermaid
flowchart LR
    click[Click on the form] --> design[Design mode]
    design --> select[The widget is selected]
    design -.->|never| widget[The widget reacts]
    click2[Click or wheel on the gray canvas] --> canvas[The canvas scrolls]
```

## Selecting, moving, and resizing

The selection shows a black outline with eight square handles, drawn over the form.

| Gesture | What it does |
|---|---|
| **Click** a widget | Selects it alone |
| **Double-click** a widget | Opens the handler of its default event in the Code tab, adding it if needed (see [Events and code](./events-and-code.md#create-or-open-a-handler)) |
| **Shift+click** a widget | Adds it to the selection, or takes it out |
| **Drag** on the form's empty space | Draws a dotted selection rectangle; every widget wholly inside it is selected. Hold **Shift** to add them to the selection |
| **Drag** a selected widget | Moves the whole selection together |
| **Drag** one of the eight handles | Resizes that widget, from that side or corner |
| **Arrow keys** | Nudge the selection one grid step (8 pixels on the default grid) |
| **Shift+arrow keys** | Nudge the selection one pixel |

- **Clicking the form's empty space** selects the form itself; its handles resize it, and its frame grows or shrinks with it. The form stays where the surface puts it.
- **Moving follows Pushrod's drawing mode.** While it is live (the default), the widgets follow the pointer; in outline mode a dotted outline follows it, and the widgets jump there when you let go. See [Drawing modes](../platforms/drawing-modes.md).
- **Several widgets move together**, by the same distance, whether you drag them or nudge them. A widget inside a container you also selected moves with the container.
- **The arrow keys belong to the design surface** after you click the form. While another part of the window has the keyboard (the project drawer, say), the arrow keys work there instead. A widget that a layout places is not nudged.
- **Every move and resize is one undo step, and so is a run of nudges** (see [Clipboard and undo](#clipboard-and-undo)), and each is written to the form in the resource file at once, so **File ▸ Save** saves it and the window title shows `*`.

```mermaid
flowchart LR
    gesture[Click, drag, handle, or arrow key] --> design[Pushrod design mode]
    design --> undo[One undo step]
    design --> file[The form in the resource file]
    design --> follow[Inspector and status bar]
```

## Snapping and alignment

Widgets line up without pixel-hunting. While you drag a widget (or a palette type, see [Placing widgets](#placing-widgets)), it snaps:

- **To its neighbors.** When one of its edges or its center comes within **4 pixels** of an edge or the center of another widget in the same container, or of the container itself, it jumps into line, and a **dotted guide** runs from it to the widget it lines up with. Left, right, and center line up across; top, bottom, and middle line up down.
- **To the grid**, along an axis where nothing is near: its upper left-hand corner goes to the nearest grid point of its container. A larger or smaller grid (see [The grid](#the-grid)) changes where it snaps.
- **Not at all while you hold Alt** (**Option** on macOS). The widget then follows the pointer pixel for pixel; let go of Alt and it snaps again at the next move.

Nothing snaps inside a container with a layout, where the layout places the widgets, and resizing with a handle does not snap.

![Dragging a Text Field from the palette: a dotted guide runs down from the fields above along the outline's left edge, and the status bar reads Dragging Text Field x 96 y 248, Snaps to grid and to neighbors](/img/screenshots/chassis-dragging.png)

The **Form** menu lines up and spaces the selected widgets:

| Command | What it does | Needs |
|---|---|---|
| **Form ▸ Align Left** | Moves each widget's left edge to the leftmost one's | 2 widgets |
| **Form ▸ Align Right** | Moves each widget's right edge to the rightmost one's | 2 widgets |
| **Form ▸ Align Top** | Moves each widget's top edge to the topmost one's | 2 widgets |
| **Form ▸ Align Bottom** | Moves each widget's bottom edge to the bottommost one's | 2 widgets |
| **Form ▸ Align Centers** | Lines the widgets' centers up on one vertical line, through the center of the rectangle around them | 2 widgets |
| **Form ▸ Align Middles** | Lines the widgets' centers up on one horizontal line, through the middle of the rectangle around them | 2 widgets |
| **Form ▸ Make Same Width** | Gives every widget the width of the one you selected first | 2 widgets |
| **Form ▸ Make Same Height** | Gives every widget the height of the one you selected first | 2 widgets |
| **Form ▸ Distribute Horizontally** | Leaves the leftmost and rightmost widgets where they are and spaces the others so the gaps between them are equal | 3 widgets |
| **Form ▸ Distribute Vertically** | The same, top to bottom | 3 widgets |

- **The commands are dimmed** until enough widgets are selected. They count only widgets they can move: not the form itself, not a widget inside a container you also selected (it moves with the container), and not a widget a layout places.
- **Each command is one undo step**, however many widgets it moves, and is written to the resource file at once, like a drag.
- **Widgets in different containers** line up by where they appear on the form.

```mermaid
flowchart LR
    drag[Drag a widget or palette type] --> near{An edge or center within 4 px?}
    near -->|yes| neighbor[Snap to it, with a dotted guide]
    near -->|no| grid[Snap to the grid]
    alt[Hold Alt] -.->|no snapping| drag
    menu[Form ▸ Align, Make Same, Distribute] --> edit[One undo step]
    edit --> file[The form in the resource file]
```

## The inspector and the status bar follow the selection

The selection shows in the status bar and at the top of the inspector, and both change as you drag:

| Selection | Status bar | Inspector |
|---|---|---|
| One widget | `OK_BUTTON (Button)  x 200  y 150  90 × 28` | The name, then `Button · ID 1 · pushrod.button`, and its properties, with `x`, `y`, `width`, and `height` under **Layout** |
| Several widgets | `2 widgets  x 100  y 150  190 × 28`, the rectangle around them | `2 widgets`, `Multiple selection`, and the rectangle's position and size |
| Nothing | `No selection` | The form's name and its own properties |

A widget's name is its ID constant in the resource file, or its object number when it has none. Its position is relative to the container it is in. See [The inspector](./inspector.md) for its **Properties**, **Events**, and **Assistant** tabs.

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

Dragged and placed widgets snap to the grid's size, whether or not the grid is shown. The status bar's grid field always shows the size (`Grid 8 px`). The grid commands apply while a form is open.

## The widget palette

The **Palette** section, below the project drawer on the left, lists every widget type you can put on a form, each with its icon and name.

- **Sections** group the types: **Basic** (labels, buttons, check boxes, text fields, and the like), **Values** (slider, progress bar, scroll bar), **Containers** (group box, frame, panel, tab view), **Lists** (list view), and **Layouts** (Column, Row, Form, and Spacer; see [Layout managers](#layout-managers)). A section with no types is left out.
- **Widget libraries** get a section of their own. The palette is built from the widget registry, so a library that registers its types appears without any change to Chassis: its section is titled from its type-name prefix (`acme.rating` is **Rating** in **Acme**, and `acme_charts.pie_chart` is **Pie Chart** in **Acme Charts**). See [Widget libraries](../concepts/widget-libraries.md) for writing one.
- **Click a section's title** to expand or collapse it. **Basic** starts expanded.
- **Type in Search widgets** to keep only the types whose name holds the text, ignoring case. Sections without a match hide and the others open; clearing the field puts every section back as it was.
- **Press a type** to select it, and **drag** it out to carry it onto the form. See [Placing widgets](#placing-widgets).

```mermaid
flowchart LR
    registry[Widget registry] --> sections[Basic, Values, Containers, Lists, Layouts, and one section per library]
    search[Search widgets] --> filter[Only matching types show]
    filter --> hide[Sections without a match hide]
    sections --> drag[Press and drag a type]
```

## Placing widgets

Put a widget on the form by dragging its type from the palette, or by clicking the type and then clicking the form.

![Dragging a Text Field from the palette: its entry is selected, a dotted outline of a text field sits at the bottom of the form, and the name Text Field follows the pointer](/img/screenshots/chassis-dragging.png)

| Gesture | What it does |
|---|---|
| **Drag** a type from the palette over the form | A dotted outline of the new widget, at its default size, follows the pointer and snaps to the grid or to its neighbors. The status bar says `Dragging Text Field  x 96  y 192  ·  Snaps to grid and to neighbors` |
| **Release** over the form | Places the widget where the outline was, and selects it |
| **Click** a type, then **click** the form | The same, without dragging. The outline follows the pointer over the form until you click; it says `Placing` instead of `Dragging` |
| **Escape** | Cancels the drag, or the type clicked in the palette |
| **Edit ▸ Undo** | Takes the placed widget off the form again, in one step. **Redo** puts it back |

- **The outline is centered on the pointer**, then snaps as a dragged widget does (see [Snapping and alignment](#snapping-and-alignment)): to the edges and centers of the widgets already in the container it lands in, and of the container, within 4 pixels, with a dotted guide; otherwise its upper left-hand corner to the grid (8 pixels on the default grid). Hold **Alt** to place it exactly at the pointer; the status bar then leaves out `Snaps to grid and to neighbors`.
- **The widget goes into the container under the pointer**: the form itself, a group box, frame, or panel (even an empty one), or another widget on it that already holds widgets or has a layout. Off the form, the outline hides and a drop places nothing. See [Containers, z-order, and tab order](#containers-z-order-and-tab-order).
- **The widget starts as its type builds it**: at its default size, and with the text its type needs set to the type's name (a new button reads `Button`, a new label `Label`). It is built through the widget registry, so it looks exactly as it will at run time.
- **Each new widget gets a unique name**: its type's name and the first free number, such as `TextField1`, then `TextField2`. The name is its ID constant in the resource file.
- **Placing is written to the resource file at once**, like a move, so **File ▸ Save** saves it, the window title shows `*`, and the status bar counts the new widget.

```mermaid
flowchart LR
    drag[Drag a type] --> outline[Snapped outline follows the pointer]
    click[Click a type] --> outline
    outline -->|release or click on the form| place[Widget built through the registry]
    outline -->|Escape| cancel[Nothing placed]
    place --> file[Object and ID constant in the resource file]
    place --> select[New widget selected]
    file --> undo[One undo step]
```

## Containers, z-order, and tab order

### Group boxes and other containers

**Group boxes, frames, and panels** hold other widgets. Drop a widget onto one, from the palette or by dragging a widget already on the form, and it goes inside: it becomes the container's child, and its position becomes relative to the container's upper left-hand corner. This works for an empty container too.

- **Moving a container moves the widgets inside it.** Their positions inside it, in the resource file and in the inspector, do not change.
- **Dragging a widget out** of a container, onto the form or into another container, makes it a child of the one it lands in.
- **Moving a widget into another container is one undo step**, written to the resource file at once.

### Bring to Front and Send to Back

Widgets that overlap are drawn in order: a widget later among its container's children is drawn over the earlier ones.

| Command | What it does |
|---|---|
| **Form ▸ Bring to Front** | Draws the selected widgets over the other widgets in their containers |
| **Form ▸ Send to Back** | Draws the selected widgets under the other widgets in their containers |

- **The commands apply while a widget is selected.** Several selected widgets keep their order among themselves. A widget a layout places is left out, as for the align commands, and a widget inside a container you also selected moves with the container.
- **Each command is one undo step**, written to the resource file at once.
- **They change the Tab order too.** The resource file keeps one order of each container's widgets, for drawing and for Tab: a widget brought to the front is also the last of its container's widgets that Tab visits.

### Tab order

**Form ▸ Tab Order** sets the order the **Tab** key moves the keyboard through the form's widgets when your application runs.

1. **Choose Form ▸ Tab Order.** Every widget that can take the keyboard (text fields, check boxes, radio buttons, lists, and the like) shows its number in Tab order in a white badge on its upper left-hand corner. The status bar reads `Tab order: click the widgets in order; Escape to finish`.
2. **Click the widgets in the order Tab should visit them.** Each one you click becomes the next in its container, and its badge turns black. The badges renumber as you go, and the status bar says the widget's new number, such as `Tab order: EMAIL_FIELD is 1`.
3. **Press Escape**, or choose **Form ▸ Tab Order** again, to finish. Clicks select widgets again.

- **Tab visits the form one container at a time.** It goes through the form's widgets in order, and through every widget inside a group box when it reaches the group box. So a click orders a widget among the widgets of its own container: click the widgets of each container in sequence.
- **Clicks set the order; they do not select or move.** A click on a widget that does not take the keyboard (a label, a button, or a group box) does nothing, and so does a second click on a widget already clicked. When you have clicked every widget, the next click starts the order again at 1.
- **Each click is one undo step**, written to the resource file at once, so **File ▸ Save** saves the order and the window title shows `*`.
- **The order is the order of the container's widgets in the resource file.** Pushrod builds a form's widgets in that order, and Tab follows the order they were built in. Setting the Tab order moves a widget among its siblings only as far as needed, which can change which of two overlapping widgets is drawn on top.

```mermaid
flowchart LR
    drop[Drop onto a group box, frame, or panel] --> child[The widget becomes its child]
    front[Form ▸ Bring to Front, Send to Back] --> order[The container's order of widgets]
    tab[Form ▸ Tab Order, then click in sequence] --> order
    child --> file[The resource file]
    order --> file
    file --> run[At run time: drawn in that order, and Tab visits in that order]
```

## Layout managers

A layout places a container's widgets for you: one under another, side by side, or as labels and fields. Widgets in a layout have no x and y of their own. They follow the layout when the form is resized, in the designer just as in your running application.

![A form built with layouts: a column holds the heading Contact details, a Form layout of labels and fields, and a row whose spring pushes Cancel and OK to the right. Each layout has a dotted outline and a name tag; the spring is selected, and the breadcrumb above the surface reads ContactDialog ▶ Column ▶ Row ▶ Spacer1](/img/screenshots/chassis-layout.png)

### The layouts

| Layout | What it does | Starts with |
|---|---|---|
| **Column** | Stacks its widgets top to bottom | spacing 8, margins 12, widgets stretched across |
| **Row** | Puts its widgets side by side, left to right | spacing 8, no margins, widgets centered down |
| **Form** | Two columns: a label on the left and its field on the right, one row each. When it is narrower than 280 pixels, each label goes above its field | spacing 8, column spacing 8, labels aligned right |
| **Spacer** | Not a layout, but a spring: in a row or column it takes the space left over, so the widgets after it are pushed to the far end | stretch 1, centered |

Grid, Stack, and Flow layouts are planned for a later release.

### Giving a container a layout

There are three ways:

- **Drag Column, Row, or Form** from the **Layouts** section of the palette onto the form. It is a panel with that layout, named `Column1`, `Row1`, or `Form1`, and you can drop widgets into it at once, even while it is empty.
- **Choose Form ▸ Column Layout, Row Layout, or Form Layout** to give a layout to the selected group box, frame, or panel, or to the form itself when nothing is selected. **Form ▸ No Layout** takes the layout away and leaves every widget exactly where the layout put it.
- **Choose Form ▸ Suggest a Layout** to put widgets that have fixed positions in rows and columns where they already line up (see [Suggest a layout](./import-forms.md#suggest-a-layout)).

Each change is one undo step, written to the resource file at once.

### What the designer shows

- **Each layout has a dotted outline and a name tag** (`Column`, `Row`, `Form`) on its upper left-hand corner. The tag is black while the layout is selected, and white with a gray border otherwise.
- **A spacer is drawn as a spring** across the space it takes.
- **Resizing the form re-runs its layouts as you drag** its edge, so fields stretch, labels move above their fields in a narrow Form layout, and a spring keeps buttons at the right.

### Dropping and reordering

![Dragging a Text Field into the Form layout: a thick black insertion bar with end caps between the Name and E-mail rows shows where the new row goes](/img/screenshots/chassis-layout-insert.png)

- **Drag a widget over a layout** and a thick black **insertion bar** shows where it goes: between two widgets, or after the last. The status bar says `Dragging Text Field into Form: drops insert at the bar; no x/y to set`. **Release** and the widget is put in at the bar.
- **Dropping into a Form layout adds a row.** A text field, slider, list, or other field gets a new label, `Label3` reading `Label:`, on its left, so one drop adds `Label3` and `TextField3`. A check box or radio button goes in the field column on its own, and a heading, button, separator, or container spans the whole row. One **Undo** takes the whole row away.
- **Drag a widget that is already in a layout** to move it to another place in the same layout, or into another layout. The bar shows where it goes, and the move is one undo step.

### What is stored

The layout and its settings are stored on the container, and each widget's settings in its layout (its stretch, alignment, and its column in a Form layout) on the widget, in the resource file. See the [form file format](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/FORM_FORMAT.md).

### The breadcrumb

The strip above the design surface shows where the selected widget is: the form, then each container and layout it is in, such as `ContactDialog ▶ Column ▶ Row ▶ Spacer1`. A layout shows its kind (`Column`) rather than its name.

- **Click a segment** to select that container or layout.
- **Press Escape** to select the parent of the selected widget, one level at a time, up to the form. The form's own layout counts as a level, so from a widget in it Escape selects `Column`, and then `ContactDialog`. The strip reminds you at its right: `Esc selects the parent`.

```mermaid
flowchart LR
    palette[Layouts in the palette] --> panel[A panel with a layout]
    menu[Form ▸ Column, Row, Form Layout] --> layout[A container with a layout]
    panel --> layout
    drop[Drag over a layout] --> bar[Insertion bar]
    bar -->|release| insert[Widget put in at the bar]
    insert --> file[Resource file: order, layout, and child settings]
    resize[Drag the form's edge] --> rerun[Layouts run again, as at run time]
    escape[Escape or a breadcrumb segment] --> parent[The parent is selected]
```

## Previewing the form

**Form ▸ Preview** (**Ctrl+R**, **Cmd+R** on macOS) opens the open form in a window of its own, so you can try it without building the project. In the preview the widgets are live: buttons press, fields take text, check boxes check, and lists scroll. Your handlers don't run.

1. **Open a form and press Ctrl+R.** A window titled `Preview: ContactDialog` opens at the form's size, and the status bar reads `Previewing ContactDialog: handlers don't run; close the preview to return`.
2. **Try the form.** Press **Tab** and **Shift+Tab** to walk through the widgets in their [Tab order](#tab-order). Type into the fields. Drag the window's edge to resize it: the form fills the window, so widgets with anchors move and stretch, and [layouts](#layout-managers) place their widgets again, as in your running application.
3. **Close the preview window** to return to the designer.

- **It is the form as it runs.** Pushrod's form loader builds the preview from the resource file, as your application does, and a form with no color of its own gets the same light gray. Widgets that show [sample data](./sample-data.md) in the designer show it in the preview too.
- **Handlers don't run.** The preview doesn't wire the form's events to your code, so clicking **OK** does nothing more than press the button. Use **Run** (**F5**) to try the code.
- **Unsaved changes are previewed.** The preview shows the form as you see it in the designer, and saves nothing.
- **The designer waits while the preview is open.** The preview is a dialog of the Chassis window: Chassis takes no input until you close the preview, and closing Chassis closes it too. What you type in the preview never changes the form.
- **A form that can't be built isn't previewed.** The status bar says why, such as a required property that is wrong. A widget whose type Chassis doesn't have is previewed as a plain gray panel.

```mermaid
flowchart LR
    key[Form ▸ Preview, Ctrl+R] --> load[Form loader builds the form from the resource file]
    load --> window[Preview window, the form's size]
    window --> live[Live widgets: Tab order, typing, clicks]
    window --> resize[Resizing: anchors and layouts follow]
    live -.->|no handlers| code[Your handler code]
    window -->|close| designer[Back to the designer]
```

## Form inheritance

Dialogs in one application often share a frame: a title area, a logo, a row of **OK** and **Cancel** buttons. Draw the frame once, on a **base form**, and derive the dialogs from it. Each derived form shows the base's widgets and adds its own, and changing the base changes every form derived from it.

1. **Open the base form** in the designer, such as `BaseDialog`.
2. **Choose Project ▸ Add Derived Form…** and type the new form's name, such as `OrderDialog`. The prompt is titled `Add form derived from BaseDialog`, and **OK** is enabled once the name is a form name no other form has.
3. **The new form opens with the base's widgets on it**, each with the same name, place, size, and properties as on the base. Add your own widgets as on any form.

- **Inherited widgets are marked.** Each one has a small gray square in its upper left-hand corner: filled while the widget follows the base, hollow once you've overridden one of its properties. The base form itself, and your own widgets, have no square. The square belongs to the designer: a running or previewed form doesn't show it.
- **The base keeps them up to date.** Change the base (move a button, change its text, add a widget, delete one) and every derived form follows. A widget the base no longer has leaves the derived forms; your own widgets inside it move onto the form, where they were on the screen.
- **Overrides survive base changes.** Inherited widgets are locked to the base until you change them. Change a property of an inherited widget (its text, its place, its name) and that property becomes an **override**: the base no longer changes it, but it still changes the widget's other properties. Set the property back to the base's value, or undo the change, and the override goes: the base changes it again.
- **Inherited widgets can't be deleted or cut** on the derived form. The status bar reads `Inherited widgets belong to the base form: delete them there`. Copying one is fine: the pasted copy is the form's own widget.
- **A base form can't be deleted** while a form derives from it. **Delete Resource…** says which forms do, such as `BaseDialog is used by form OrderDialog`.
- **A derived form can be a base too.** A form derived from `OrderDialog` shows `BaseDialog`'s widgets, `OrderDialog`'s own widgets, and its own.
- **Names stay unique on each form.** An inherited widget has its base widget's name. If the base gains a widget with the name of one of your own, the inherited one gets the first free number, such as `HelpButton2`.

### What is stored

A derived form is a whole form in the resource file, so Pushrod loads it, and the generated code builds it, like any other form. Three named properties, which Pushrod's form loader ignores, tie it to its base:

| Property | On | Holds |
|---|---|---|
| `chassis.base` | the derived form's root | the base form's stable ID |
| `chassis.inherits` | each inherited widget | the object number of the base's widget it copies |
| `chassis.overrides` | an inherited widget with overrides | the overridden properties, separated by commas, such as `text,x` |

- **The base is built first.** In every container, the inherited widgets come before the derived form's own, in the base's order, so the form loader and the generated code build the base's widgets first and yours on top of them.
- **Saved up to date.** Chassis brings every derived form up to date with its base when it opens a project and when it saves, so the saved resource file and the generated code always match the base.
- **Each form has its own ID constants.** The derived form's module of generated constants names its inherited widgets with the base's names, such as `ids::order_dialog::OK_BUTTON`, and its handlers live in its own handler file.

```mermaid
flowchart LR
    base[Base form] -->|every edit, undo, redo, and Save| sync[Derived forms brought up to date]
    sync --> copies[Inherited widgets: gray squares]
    edit[Change an inherited widget] --> override[Override: hollow square]
    override -->|kept| sync
    own[Your own widgets] --> derived[Derived form]
    copies --> derived
    derived --> load[Form loader and generated code: base widgets first]
```

## Accessibility and usability checks

A form that works with the mouse can still fail people who use the keyboard or a screen reader. **Form ▸ Check Accessibility** finds the usual problems while you design, when they are cheapest to fix.

1. **Choose Form ▸ Check Accessibility.** The checks panel opens below the editor, in the output panel's place. Chassis checks every form of the project, unsaved changes included, and lists the problems under one heading per form, such as `ContactDialog · 3`. The caption counts them all, such as `CHECKS · 3 problems`, or reads `CHECKS · No problems`.
2. **Click a problem.** Its form opens in the Designer with the widget selected, so you can fix it in the inspector. A problem of the whole form, such as a missing cancel button, selects the form. The panel stays open for the next problem.
3. **Choose Form ▸ Check Accessibility again** to check the forms as they are now. **Close** brings the output back. **Run**, **View ▸ Toggle Output**, and **Edit ▸ Find in Project…** also bring the output back.

| Check | A problem when | Fix it by |
|---|---|---|
| Label | A widget that takes the keyboard shows no text of its own, and no label comes before it in [Tab order](#tab-order). A screen reader has nothing to read for it. | Placing a label just before it in Tab order, or giving it text, a label, or a placeholder. |
| Tab order | A widget whose type takes the keyboard, such as a check box, has its **Focusable** flag turned off, so **Tab** never reaches it. | Checking **Focusable** under **Behavior** in the inspector again. |
| Mnemonic | Two widgets of the form underline the same letter, such as `_Save` and `_Send`. **Alt+S** reaches only the first. | Choosing another letter for one of them. |
| Default button | A dialog has no widget that **Return** activates. | Checking **Default** under **Behavior** in the inspector, for its OK button. |
| Cancel button | A dialog has no widget that **Escape** activates. | Checking **Cancel** under **Behavior** in the inspector, for its Cancel button. |
| Size | A widget that takes the keyboard is narrower or shorter than 16 pixels, so it is hard to hit and to see when it has the keyboard. | Making it at least 16 × 16 pixels. |

- **A label labels the next widget.** In Pushrod, a label's mnemonic moves the keyboard to the next widget after it in Tab order. So a text field right after its label, or in the field column of a [Form layout](#layout-managers), is labelled.
- **Only dialogs need default and cancel buttons.** Every form that the project settings don't name as a window is a dialog (see [Windows and dialogs](./projects-and-resources.md#windows-and-dialogs)).
- **The forms are checked as they run.** Chassis loads each form, without a window, as your application does, and asks the widgets themselves. A form that can't be loaded, such as one with a widget type that is not registered, is listed as not checked, with the reason.
- **Laid-out widgets keep their size.** A widget inside a container with a [layout manager](#layout-managers) is sized by the layout when the form runs, so the size check leaves it out.
- **`chassis check` reports them too.** The command line prints each problem as a warning, such as `accessibility: ContactDialog ▸ SendButton: mnemonic Alt+S is also SaveButton's`. Warnings don't change its exit code, since a form may leave one out on purpose (see [The command line](./projects-and-resources.md#the-command-line)).

```mermaid
flowchart LR
    command[Form ▸ Check Accessibility] --> load[Each form loaded, no window]
    load --> checks[Label, Tab order, mnemonic, default and cancel buttons, size]
    checks --> panel[Checks panel, grouped by form]
    panel -->|click| select[The form in the Designer, the widget selected]
    checks --> cli[chassis check: accessibility warnings]
```

## Clipboard and undo

Every change you make to the form can be undone with **Edit ▸ Undo** (**Ctrl+Z**, **Cmd+Z** on macOS) and made again with **Edit ▸ Redo**. Each undo brings the form and the resource file back exactly as they were.

| Command | Shortcut | What it does |
|---|---|---|
| **Edit ▸ Cut** | **Ctrl+X** | Copies the selected widgets, then deletes them, as one undo step |
| **Edit ▸ Copy** | **Ctrl+C** | Copies the selected widgets, with their properties and the widgets inside them |
| **Edit ▸ Paste** | **Ctrl+V** | Adds a copy of what you copied, one grid step down and to the right, and selects it |
| **Edit ▸ Delete** | **Del** | Deletes the selected widgets, and the widgets inside them |
| **Edit ▸ Duplicate** | **Ctrl+D** | Copies the selected widgets and pastes them at once. What you copied before stays on the clipboard |

- **Every change is one undo step**: placing, deleting, cutting, pasting, duplicating, moving, resizing, nudging, aligning, distributing, and moving a widget into another container or among its siblings.
- **A run of nudges is one step.** Pressing an arrow key several times in a row to move the same widgets is undone in one go. Any other change, or a nudge of other widgets, starts a new step.
- **Undo brings back the very widgets you deleted**, in the same place among their siblings, with their names. A deleted widget's object stays in the resource file's object table, unused, so no other widget's ID changes.
- **Deleting or cutting a widget that has handlers asks first** whether to keep their code. See [Rename or delete a widget that has handlers](./events-and-code.md#rename-or-delete-a-widget-that-has-handlers).
- **Pasted widgets get unique names**: the copied name without its trailing number, then the first free number. A copy of `TextField1` is `TextField2`; a copy of `OK_BUTTON` is `OK_BUTTON1`. A widget inside a copied container is renamed the same way. A widget with no name is copied without one.
- **Each paste lands one grid step further along**, so pasting several times doesn't stack the copies on top of each other.
- **A pasted widget goes back into the container it was copied from** when that container is on the open form. Otherwise, as when you paste into another form, it goes onto the form itself.
- **Handlers are not copied.** A handler is code named after its widget, so the copy, under its new name, has none until you write one.
- **The form itself is never cut, copied, or deleted.** Selecting it and pressing **Del** does nothing.
- **Typing comes first.** While a text field outside the form (such as the palette's search field) has the keyboard, these commands leave the form alone. Click the form to give the keyboard back to the designer.

```mermaid
flowchart LR
    copy[Copy] --> clip[Clipboard]
    cut[Cut] --> clip
    cut --> remove[Widgets taken off the form]
    del[Delete] --> remove
    clip --> paste[Paste]
    paste --> add[Copies with unique names]
    dup[Duplicate] --> add
    nudge[Arrow keys, again and again] --> merged[One nudge step]
    remove --> undo[One undo step]
    add --> undo
    merged --> undo
    undo --> file[Form and resource file restored exactly]
```
