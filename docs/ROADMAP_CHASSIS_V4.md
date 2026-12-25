# Roadmap: Chassis V4

## Description

> Explore possible upgrades to Chassis and the Pushrod widgets: features not suggested before. Include functionality
> from the "Interface" resource editor and more from the Visual Basic and Delphi form designers to help with the
> design, and perhaps writing code as a flow diagram, if that isn't overkill.

Chassis's MVP, v2 and v3 make it a complete tool. Version 4 is what makes it a tool people talk about: it opens the forms they made thirty years ago, lets them rewind a running program, and gives a command-line tool a window in one line.

**Interface** is the resource construction kit that Shift, a German software company, made for the Atari ST from 1991. It isn't an Atari product. This roadmap takes ideas from it, and from Visual Basic and Delphi, but no names or artwork.

**Status:** approved 2026-12-22, and its issues were created the same day, with the label `chassis-v4` in the milestone **Chassis v4**. They are Part 19 of the [Order of Execution](OOE.md), after Chassis v3. **The form importers (27.1, 27.2, 27.3, 27.5) are part of Chassis v2**: they need only the finished form designer.

## Principles

- **The simple window stays simple.** New panels are closed until asked for; most of these are one menu command.
- **The form describes, Rust decides.** Formulas and actions chosen in Chassis are saved as Rust, never in the form file ([decision 1](decisions/0001-the-form-describes-rust-decides.md)).
- **Never lose anything silently.** Importing, converting and deleting list what will be lost, first.
- **Nothing in a release build** that is for debugging, and **nothing leaves the computer** unless the user agrees.
- **Files from outside are untrusted:** size limits, no panics, and a fuzz target for each reader.
- **Pay for what you use.** Anything that needs a large library is its own crate.
- **Flat and simple**, per the [design philosophy](../DESIGN_PHILOSOPHY.md). Every issue with a user interface starts with a mockup in `docs/mockups/`.

## MVP Definition

With the Chassis v4 MVP (21 of 45 issues), a developer can:

1. Open a Visual Basic, Delphi, Lazarus or GEM form in Chassis and see what came across (27.1 to 27.3, 27.5).
2. Rewind a running program and find the event that changed a value (26.1, 26.2).
3. Give a command-line tool a window (27.6).
4. Protect, find and restyle widgets with one command each, and arrange them in an outline: what is on top, what is inside what, and where Tab goes (23.1, 23.2, 23.5, 23.6, 23.8, 23.10, 23.11, 23.14).
5. See how the forms connect, and see a handler as a diagram (24.1, 25.3).
6. Type a formula in a property and get the Rust for it (25.1, 25.2).
7. Build with a tree table and a message list (28.1, 28.2).

## Epics

Epic numbers carry on from Chassis v3.

| Epic | Title | Issues | MVP issues |
|---|---|---|---|
| 23 | [Designer comforts: Interface, Visual Basic and Delphi](#epic-23-designer-comforts-interface-visual-basic-and-delphi-895) | 14 | 8 |
| 24 | [Design the whole application](#epic-24-design-the-whole-application-896) | 3 | 1 |
| 25 | [Logic without much typing: formulas and flow](#epic-25-logic-without-much-typing-formulas-and-flow-897) | 3 | 3 |
| 26 | [Rewind: look back at what the program did](#epic-26-rewind-look-back-at-what-the-program-did-898) | 4 | 2 |
| 27 | [Bring what you have](#epic-27-bring-what-you-have-899) | 7 | 5 |
| 28 | [More widgets for real applications](#epic-28-more-widgets-for-real-applications-900) | 9 | 2 |
| 29 | [Finished applications](#epic-29-finished-applications-901) | 5 | 0 |
| | **Total** | **45** | **21** |

## Epic 23: Designer comforts: Interface, Visual Basic and Delphi ([#895](https://github.com/KenSuenobu/rust-pushrod/issues/895))

**Problem.** Chassis already snaps, aligns, distributes, sizes alike and sets the Tab order. What the classic designers still do better is the small, constant work: protecting a finished layout, placing ten of the same thing, keeping your own widgets at hand, finding things, and drawing an icon without leaving the program.

**Scope.** Fourteen small tools. Each one works alone, is one undo step, and adds a menu command rather than a new mode wherever it can.

```mermaid
flowchart LR
  P["Place"] --> A["23.2 keep a tool"] & B["23.3 my palette"] & R["23.4 repeated widgets"]
  T["Tidy"] --> S["23.5 sort"] & K["23.6 copy the look"] & C["23.7 change type"]
  F["Find"] --> I["23.8 find"] & W["23.9 where used"] & O["23.10 outline"]
  Z["Order"] --> TO["23.14 Tab order apart"] --> O
  G["Protect and finish"] --> LK["23.1 lock and hide"] & M["23.11 shortcut check"] & Q["23.12 start position"] & N["23.13 icon painter"]
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [23.1](#231-lock-and-hide-widgets-while-designing) ([#902](https://github.com/KenSuenobu/rust-pushrod/issues/902)) | Lock and hide widgets while designing | Lock finished widgets so a stray drag can't move them, and hide a container to work on what is under it. | `chassis`, `chassis-v4`, `designer`, `usability`, `size/S` | Y | Y | V4.1 | S | `chassis/src/designer/selection.rs`, `structure.rs`, `context_menu.rs`, `docs/mockups`, `pushrod-docs` |
| [23.2](#232-keep-a-palette-tool-to-place-several-widgets) ([#903](https://github.com/KenSuenobu/rust-pushrod/issues/903)) | Keep a palette tool to place several widgets | Hold Shift while choosing a widget, and every click places another until Escape. | `chassis`, `chassis-v4`, `designer`, `usability`, `size/S` | Y | Y | V4.1 | S | `chassis/src/designer/palette.rs`, `placement.rs`, `docs/mockups`, `pushrod-docs` |
| [23.3](#233-my-palette-save-widgets-as-a-template) ([#904](https://github.com/KenSuenobu/rust-pushrod/issues/904)) | My palette: save widgets as a template | Select widgets you have set up, name them, and they appear in the palette for every project. | `chassis`, `chassis-v4`, `designer`, `usability`, `size/M` | Y | N | V4.2 | M | `chassis/src/designer/palette.rs`, `templates.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [23.4](#234-repeated-widgets-with-one-handler) ([#905](https://github.com/KenSuenobu/rust-pushrod/issues/905)) | Repeated widgets with one handler | Turn a widget into a row or grid of numbered copies that share one handler, which is told which one was used. | `chassis`, `chassis-v4`, `designer`, `events`, `codegen`, `size/M` | N | N | V4.2 | M | `chassis/src/designer/repeat.rs (new)`, `chassis/src/code/handlers.rs`, `docs/mockups`, `pushrod-docs` |
| [23.5](#235-set-the-tab-order-from-widget-positions) ([#906](https://github.com/KenSuenobu/rust-pushrod/issues/906)) | Set the Tab order from widget positions | Set a container's Tab order from where its widgets are: top to bottom, or left to right. | `chassis`, `chassis-v4`, `designer`, `usability`, `size/S` | Y | Y | V4.1 | S | `chassis/src/designer/structure.rs`, `docs/mockups`, `pushrod-docs` |
| [23.6](#236-copy-the-look-of-a-widget) ([#907](https://github.com/KenSuenobu/rust-pushrod/issues/907)) | Copy the look of a widget | Copy one widget's appearance and paste it onto others, without touching their text, names or events. | `chassis`, `chassis-v4`, `designer`, `inspector`, `usability`, `size/S` | Y | Y | V4.1 | S | `chassis/src/designer/history.rs`, `chassis/src/inspector/grid.rs`, `docs/mockups`, `pushrod-docs` |
| [23.7](#237-change-a-widget-into-another-type) ([#908](https://github.com/KenSuenobu/rust-pushrod/issues/908)) | Change a widget into another type | Turn a combo box into a list, or a text field into a text area, and keep its name, place, events and matching properties. | `chassis`, `chassis-v4`, `designer`, `codegen`, `size/M` | Y | N | V4.2 | M | `chassis/src/designer/convert.rs (new)`, `chassis/src/code/sync.rs`, `docs/mockups`, `pushrod-docs` |
| [23.8](#238-find-widgets-and-resources) ([#909](https://github.com/KenSuenobu/rust-pushrod/issues/909)) | Find widgets and resources | One search box for widget names, text, handlers and resources in the whole project. | `chassis`, `chassis-v4`, `usability`, `resources`, `size/S` | Y | Y | V4.1 | S | `chassis/src/project_drawer.rs`, `find.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [23.9](#239-where-is-this-used) ([#910](https://github.com/KenSuenobu/rust-pushrod/issues/910)) | Where is this used? | List everything that reads, sets or shows a widget or resource: handlers, bindings, formulas and form states. | `chassis`, `chassis-v4`, `codegen`, `usability`, `size/M` | Y | N | V4.2 | M | `chassis/src/editors/references.rs`, `chassis/src/code/view.rs`, `docs/mockups`, `pushrod-docs` |
| [23.10](#2310-form-outline-arrange-restack-and-nest-widgets) ([#911](https://github.com/KenSuenobu/rust-pushrod/issues/911)) | Form outline: arrange, restack and nest widgets | A tree of the form's containers and widgets, listed front to back: drag to change what is drawn on top, or to move a widget into another container. | `chassis`, `chassis-v4`, `designer`, `usability`, `size/M` | N | Y | V4.1 | M | `chassis/src/designer/outline.rs (new)`, `structure.rs`, `docs/mockups`, `pushrod-docs` |
| [23.11](#2311-shortcut-and-mnemonic-check) ([#912](https://github.com/KenSuenobu/rust-pushrod/issues/912)) | Shortcut and mnemonic check | Warn when two menu items or buttons use the same key, and offer free ones. | `chassis`, `chassis-v4`, `designer`, `accessibility`, `usability`, `size/S` | Y | Y | V4.1 | S | `chassis/src/designer/shortcut_check.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [23.12](#2312-start-position-picker) ([#913](https://github.com/KenSuenobu/rust-pushrod/issues/913)) | Start position picker | Drag a small picture of the window on a small picture of a screen to say where a form opens. | `chassis`, `chassis-v4`, `designer`, `inspector`, `usability`, `size/S` | Y | N | V4.2 | S | `chassis/src/inspector/start_position.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [23.13](#2313-icon-painter) ([#914](https://github.com/KenSuenobu/rust-pushrod/issues/914)) | Icon painter | Draw and touch up icons inside Chassis: pencil, line, box, circle, fill, mirror, shift, and trim to size. | `chassis`, `chassis-v4`, `resources`, `ui`, `size/M` | Y | N | V4.3 | M | `chassis/src/editors/icon_painter.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [23.14](#2314-tab-order-separate-from-drawing-order) ([#915](https://github.com/KenSuenobu/rust-pushrod/issues/915)) | Tab order separate from drawing order | Let a form keep its Tab order apart from the order its widgets are drawn in, so restacking never moves the Tab key. | `chassis-v4`, `forms`, `core`, `accessibility`, `size/S` | Y | Y | V4.1 | S | `src/form/`, `src/focus.rs`, `docs/FORM_FORMAT.md`, `chassis/src/designer/structure.rs`, `docs/mockups`, `pushrod-docs` |

### 23.1: Lock and hide widgets while designing

**Issue:** [#902](https://github.com/KenSuenobu/rust-pushrod/issues/902) · `chassis:` · Complexity **S** · Phase **V4.1** · MVP **Y** · Parallel **Y**

**Problem Statement.** One careless drag spoils a finished layout, and a widget under another can't be reached. Delphi's Lock Controls and the Hide and Unhide commands of Interface solve these.

**Solution / Scope.**

- **Lock** (context menu and Form menu) for the selection or the whole form: locked widgets can be selected and edited in the inspector, but not moved, sized or deleted on the surface. The overlay marks them with square handles that are hollow.
- **Hide while designing** and **Unhide All**: affects the designer only, never the widget's own `visible` property.
- Both are kept in the workspace settings, not in the resource file, so they never change the program.

**Acceptance Criteria.**

- A locked widget can't be moved, sized or deleted with the mouse or keyboard
- Hiding never changes the resource file or the running program
- Each command is undoable

**Parallelism / Dependencies.** Parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

### 23.2: Keep a palette tool to place several widgets

**Issue:** [#903](https://github.com/KenSuenobu/rust-pushrod/issues/903) · `chassis:` · Complexity **S** · Phase **V4.1** · MVP **Y** · Parallel **Y**

**Problem Statement.** A form with eight labels needs eight trips to the palette, because a placement ends after one widget.

**Solution / Scope.**

- Shift+click on a palette entry keeps it armed: each click or drag on the form places another. Escape, or choosing another entry, ends it.
- The palette entry stays inverted while it is kept, and the status bar says how to stop.
- Each placed widget is its own undo step.

**Acceptance Criteria.**

- Eight labels can be placed with one visit to the palette
- Escape returns to selecting
- A plain click still places one

**Parallelism / Dependencies.** Parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

### 23.3: My palette: save widgets as a template

**Issue:** [#904](https://github.com/KenSuenobu/rust-pushrod/issues/904) · `chassis:` · Complexity **M** · Phase **V4.2** · MVP **N** · Parallel **Y**

**Problem Statement.** People build the same address block or OK/Cancel row again and again. Interface let users add their own objects to its object box, and Delphi has component templates.

**Solution / Scope.**

- **Add to My Palette…** on a selection asks for a name. The template holds the widgets, their properties and layout, and optionally their handlers.
- A **Mine** section in the palette, with rename, delete, export and import to a file.
- Placing a template makes an ordinary copy with unique names. It stays independent: the linked version is a frame ([#833](https://github.com/KenSuenobu/rust-pushrod/issues/833)), and the dialog says so.

**Acceptance Criteria.**

- A template made in one project can be placed in another
- Names are unique after placing
- A template can be exported and imported

**Parallelism / Dependencies.** Parallelizable. Depends on: [#833](https://github.com/KenSuenobu/rust-pushrod/issues/833) is related, not required.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

### 23.4: Repeated widgets with one handler

**Issue:** [#905](https://github.com/KenSuenobu/rust-pushrod/issues/905) · `chassis:` · Complexity **M** · Phase **V4.2** · MVP **N** · Parallel **N**

**Problem Statement.** A calculator or a game board needs many near-identical buttons. Visual Basic's control arrays gave them one name, one handler and an index; in Chassis each needs its own handler.

**Solution / Scope.**

- **Repeat…** on a widget asks for rows, columns and spacing, and creates `digit[0]` to `digit[9]`.
- One handler per event for the group, with an `index` argument; a typed accessor `ui.digit(index)`.
- Text can use the index (`{index}`, `{index+1}`). Changing the count keeps the properties of those that stay.

**Acceptance Criteria.**

- A 10-key pad is one handler
- The generated code is plain Rust with no macros the user must learn
- Adding a row keeps existing changes

**Parallelism / Dependencies.** Not parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

### 23.5: Set the Tab order from widget positions

**Issue:** [#906](https://github.com/KenSuenobu/rust-pushrod/issues/906) · `chassis:` · Complexity **S** · Phase **V4.1** · MVP **Y** · Parallel **Y**

**Problem Statement.** Widgets keep the order they were added in, so after moving things around the Tab order jumps about and has to be clicked in by hand. Interface has a Sort command for this.

**Solution / Scope.**

- **Form > Tab Order by Position**: by rows (top to bottom, then left to right), by columns, and reversed. Clicking by hand stays available in Tab Order mode.
- Shows the resulting numbers before applying them.
- Only the Tab order changes (23.14); what is drawn on top stays the same.

**Acceptance Criteria.**

- A shuffled two-column form gets the expected Tab order in one command
- The drawing order doesn't change
- One undo step

**Parallelism / Dependencies.** Parallelizable. Depends on: 23.14.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

### 23.6: Copy the look of a widget

**Issue:** [#907](https://github.com/KenSuenobu/rust-pushrod/issues/907) · `chassis:` · Complexity **S** · Phase **V4.1** · MVP **Y** · Parallel **Y**

**Problem Statement.** Making five buttons match means setting the same font, colors, border and size five times.

**Solution / Scope.**

- **Copy Look** and **Paste Look** in the context menu and Edit menu. Paste works on a multiple selection of different types and applies the properties each one has.
- Appearance only: fonts, colors, borders, alignment, padding. **Paste Look and Size** includes the size.
- Which properties count as appearance comes from the widget registry's property groups.

**Acceptance Criteria.**

- Text, names, bindings and handlers never change
- Works between different widget types
- One undo step

**Parallelism / Dependencies.** Parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

### 23.7: Change a widget into another type

**Issue:** [#908](https://github.com/KenSuenobu/rust-pushrod/issues/908) · `chassis:` · Complexity **M** · Phase **V4.2** · MVP **N** · Parallel **Y**

**Problem Statement.** Changing your mind about a widget means deleting it and losing its name, properties, bindings and handlers.

**Solution / Scope.**

- **Change Into…** lists the types that fit, best match first.
- Keeps the name, bounds, layout slot and Tab position, and every property and event both types have. Before applying, it lists what will be lost.
- Handlers whose event no longer exists become orphans, which Chassis already handles.
- Code that calls methods the new type doesn't have is shown as build errors, not rewritten.

**Acceptance Criteria.**

- Nothing is lost without being listed first
- Undo brings back the original exactly
- Generated accessors have the new type

**Parallelism / Dependencies.** Parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

### 23.8: Find widgets and resources

**Issue:** [#909](https://github.com/KenSuenobu/rust-pushrod/issues/909) · `chassis:` · Complexity **S** · Phase **V4.1** · MVP **Y** · Parallel **Y**

**Problem Statement.** In a project with twenty forms, there's no way to ask where the `Save` button is.

**Solution / Scope.**

- **Find in Project** searches widget names, visible text in every language, handler names, and resource names and IDs.
- Results say the form, container and widget; Return opens the form and selects it.
- Code search stays with the Code tab ([#877](https://github.com/KenSuenobu/rust-pushrod/issues/877)).

**Acceptance Criteria.**

- Typing part of a label's text finds the label
- Choosing a result opens and selects it
- A 50-form project answers as you type

**Parallelism / Dependencies.** Parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

### 23.9: Where is this used?

**Issue:** [#910](https://github.com/KenSuenobu/rust-pushrod/issues/910) · `chassis:` · Complexity **M** · Phase **V4.2** · MVP **N** · Parallel **Y**

**Problem Statement.** Renaming or deleting is a guess unless you can see what depends on it. Resources already list their uses; widgets don't.

**Solution / Scope.**

- **Where Used** on a widget, resource or action: the project's Rust (handlers, bindings and formulas) and form states.
- Delete shows the same list first when it isn't empty.
- Uses the syntax tree Chassis already has; when rust-analyzer is running ([#223](https://github.com/KenSuenobu/rust-pushrod/issues/223)) its answer is used for code.

**Acceptance Criteria.**

- Every binding and handler that names the widget is listed
- Clicking an entry goes to it
- Deleting a used widget warns

**Parallelism / Dependencies.** Parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

### 23.10: Form outline: arrange, restack and nest widgets

**Issue:** [#911](https://github.com/KenSuenobu/rust-pushrod/issues/911) · `chassis:` · Complexity **M** · Phase **V4.1** · MVP **Y** · Parallel **N**

**Problem Statement.** Bring to Front and Send to Back only go all the way, nothing shows which widget is on top, and a covered widget is hard to reach. The breadcrumb shows the way to one widget, not the whole form. Delphi's Structure view shows the nesting, and drawing programs show the stacking.

**Solution / Scope.**

- An optional panel, **closed by default**, so the simple window stays simple. The breadcrumb stays.
- Each container lists its widgets **front to back**: the top row is drawn last, over the others. Dragging a row up or down restacks it; dragging it onto a container moves it inside, and it keeps its place on the form.
- **Bring Forward** and **Send Backward**, one step at a time, join Bring to Front and Send to Back, in the outline and in the menus.
- Selection follows both ways, so a covered widget can be selected here. Several rows can be selected and dragged together.
- Each row shows the widget's type and name, its lock and hide marks (23.1), its position in the Tab order, and a mark when another widget covers it completely. F2 renames.
- In a layout, order decides position, not stacking: there the rows are listed in layout order, and the panel says so.

**Acceptance Criteria.**

- Dragging a row changes what is drawn on top, and leaves the Tab order alone
- Moving a widget to another container keeps its place on the form
- A completely covered widget is marked and can be selected
- Everything works from the keyboard, and each change is one undo step

**Parallelism / Dependencies.** Not parallelizable. Depends on: [#55](https://github.com/KenSuenobu/rust-pushrod/issues/55) Tree view, 23.1, 23.14.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

### 23.11: Shortcut and mnemonic check

**Issue:** [#912](https://github.com/KenSuenobu/rust-pushrod/issues/912) · `chassis:` · Complexity **S** · Phase **V4.1** · MVP **Y** · Parallel **Y**

**Problem Statement.** Two commands on Ctrl+D, or two buttons with the same underlined letter, only show up when a user complains. Interface flags duplicate shortcuts while you design.

**Solution / Scope.**

- Finds duplicates among menus, actions and the form's own shortcuts, and among the underlined letters on one form, in every language.
- Notes shortcuts the operating system keeps for itself.
- **Suggest Letters** fills in unused letters, best letter of each caption first. Nothing is changed without being shown.

**Acceptance Criteria.**

- Two actions with one key are listed, with both places
- Each language is checked separately
- Suggestions never collide

**Parallelism / Dependencies.** Parallelizable. Depends on: [#201](https://github.com/KenSuenobu/rust-pushrod/issues/201) Menu editor, for menu items.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

### 23.12: Start position picker

**Issue:** [#913](https://github.com/KenSuenobu/rust-pushrod/issues/913) · `chassis:` · Complexity **S** · Phase **V4.2** · MVP **N** · Parallel **Y**

**Problem Statement.** Where a window opens is a pair of numbers in most tools. Visual Basic's Form Layout window made it a picture.

**Solution / Scope.**

- An inspector editor: a flat screen with the form drawn to scale. Drag it, or choose centered, centered on its parent, a corner, or wherever it was last time.
- Common screen sizes to check against, including a small laptop. A form larger than the chosen screen is marked.

**Acceptance Criteria.**

- Centered and last-position settings need no code
- A form too big for the chosen screen is marked

**Parallelism / Dependencies.** Parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

### 23.13: Icon painter

**Issue:** [#914](https://github.com/KenSuenobu/rust-pushrod/issues/914) · `chassis:` · Complexity **M** · Phase **V4.3** · MVP **N** · Parallel **Y**

**Problem Statement.** The icon page puts an icon together from images, but the images must be drawn elsewhere. A built-in icon editor was the showpiece of Interface, according to a 1991 review.

**Solution / Scope.**

- A zoomed pixel grid with the real size beside it, on light and dark backgrounds.
- Pencil, eraser, line, rectangle, circle, fill, color picker, select, move, mirror and shift; **Trim** to the smallest size.
- Create the mask and the selected image from the picture.
- Up to 256 by 256 pixels. **Edit in another program** opens the image there and picks up the saved changes.

**Acceptance Criteria.**

- A 32 by 32 icon can be drawn from nothing and used on a button
- Mask and selected image can be made from the picture
- Every stroke undoes

**Parallelism / Dependencies.** Parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

### 23.14: Tab order separate from drawing order

**Issue:** [#915](https://github.com/KenSuenobu/rust-pushrod/issues/915) · `pushrod:` · Complexity **S** · Phase **V4.1** · MVP **Y** · Parallel **Y**

**Problem Statement.** A form file keeps each container's widgets in one order, used both for drawing and for Tab. So Bring to Front also changes where Tab goes, and Tab Order mode can change what is drawn on top.

**Solution / Scope.**

- An optional Tab order table in the form file, allowed by the version 1 format's rules for additions. Without it, a form behaves exactly as today, and older readers still load the file.
- The engine follows it when present; widgets not listed come after, in drawing order. A call sets it for forms built in code.
- In Chassis, Tab Order mode writes this table, and restacking commands leave it alone. The table is first written when the two orders differ.
- Screen readers follow the same order.

**Acceptance Criteria.**

- Bring to Front leaves the Tab order unchanged
- Changing the Tab order leaves the drawing unchanged
- The version 1 sample forms load and Tab exactly as before

**Parallelism / Dependencies.** Parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod.

**Documentation.** The API documentation, a page under `pushrod-docs/`, an example, and a release note.

## Epic 24: Design the whole application ([#896](https://github.com/KenSuenobu/rust-pushrod/issues/896))

**Problem.** Chassis designs one form at a time. How forms lead to each other, and what a form looks like while it loads or when it fails, lives only in code.

**Scope.** A map of the forms, and named states for each form.

```mermaid
flowchart LR
  Main -->|"Settings…"| Settings
  Main -->|"Open"| Picker["File picker"]
  Main -->|"New contact"| Contact
  subgraph ContactStates["Contact, its states"]
    E["empty"] --> LD["loading"] --> R["ready"]
    LD --> ER["error"]
  end
  Contact --> ContactStates
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [24.1](#241-form-map) ([#916](https://github.com/KenSuenobu/rust-pushrod/issues/916)) | Form map | A picture of every form and which one opens which; draw a line to connect two. | `chassis`, `chassis-v4`, `designer`, `usability`, `size/M` | N | Y | V4.2 | M | `chassis/src/designer/form_map.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [24.2](#242-named-form-states) ([#917](https://github.com/KenSuenobu/rust-pushrod/issues/917)) | Named form states | Give a form states such as `empty`, `loading` and `error`; each changes some properties, and one call switches between them. | `chassis-v4`, `forms`, `core`, `size/M` | Y | N | V4.2 | M | `src/form/states.rs (new)`, `src/form/loader.rs`, `docs/mockups`, `pushrod-docs` |
| [24.3](#243-design-each-form-state) ([#918](https://github.com/KenSuenobu/rust-pushrod/issues/918)) | Design each form state | Choose a state above the design surface, and your changes apply to that state only. | `chassis`, `chassis-v4`, `designer`, `inspector`, `size/M` | N | N | V4.3 | M | `chassis/src/designer/states.rs (new)`, `chassis/src/inspector/grid.rs`, `docs/mockups`, `pushrod-docs` |

### 24.1: Form map

**Issue:** [#916](https://github.com/KenSuenobu/rust-pushrod/issues/916) · `chassis:` · Complexity **M** · Phase **V4.2** · MVP **Y** · Parallel **N**

**Problem Statement.** After ten forms, nobody can see the shape of the program, and a form nothing opens goes unnoticed.

**Solution / Scope.**

- Each form is a small live picture on the canvas view. An arrow for each opening found in the handlers, labelled with the widget that does it.
- Drag from a widget to a form to add the **show a form** action ([#624](https://github.com/KenSuenobu/rust-pushrod/issues/624)), modal or not. Chassis writes the handler.
- Forms that nothing opens are marked. Double-click opens the designer. Export as SVG or PNG for documentation.

**Acceptance Criteria.**

- Arrows appear for every handler that opens a form
- Drawing a line writes a handler that works as it is
- Forms nothing opens are marked

**Parallelism / Dependencies.** Not parallelizable. Depends on: [#624](https://github.com/KenSuenobu/rust-pushrod/issues/624).

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

### 24.2: Named form states

**Issue:** [#917](https://github.com/KenSuenobu/rust-pushrod/issues/917) · `pushrod:` · Complexity **M** · Phase **V4.2** · MVP **N** · Parallel **Y**

**Problem Statement.** Showing a spinner, hiding a list and disabling three buttons is a dozen lines repeated in every handler, and one is always forgotten.

**Solution / Scope.**

- A state is a name and the properties it changes. The form's normal look is the default state.
- `form.set_state("loading")`; the engine sets all changes in one frame and emits an engine event. Leaving a state puts the properties back.
- Stored in the resource file; older files load unchanged.

**Acceptance Criteria.**

- Switching changes every listed property in one frame
- Leaving a state restores the values
- Old resource files still load

**Parallelism / Dependencies.** Parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod.

**Documentation.** The API documentation, a page under `pushrod-docs/`, an example, and a release note.

### 24.3: Design each form state

**Issue:** [#918](https://github.com/KenSuenobu/rust-pushrod/issues/918) · `chassis:` · Complexity **M** · Phase **V4.3** · MVP **N** · Parallel **N**

**Problem Statement.** States are only useful if you can see them.

**Solution / Scope.**

- A state picker above the surface, with add, rename and delete. In a state, changed properties are marked in the inspector and can be reset.
- **Show All States** draws them side by side.
- A **set state** action ([#624](https://github.com/KenSuenobu/rust-pushrod/issues/624)), which writes one line of Rust, and typed names in the generated code.

**Acceptance Criteria.**

- Editing in `loading` leaves the normal look alone
- All states can be seen together
- A misspelled state name doesn't compile

**Parallelism / Dependencies.** Not parallelizable. Depends on: 24.2, [#624](https://github.com/KenSuenobu/rust-pushrod/issues/624).

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

## Epic 25: Logic without much typing: formulas and flow ([#897](https://github.com/KenSuenobu/rust-pushrod/issues/897))

**Problem.** Small rules (a total, an enabled button) take a handler each, and nothing shows what a handler does without reading Rust.

**Scope.** Formulas typed in the inspector, which Chassis writes as Rust, and a diagram drawn from a handler's code. **The form describes, Rust decides** ([decision 1](decisions/0001-the-form-describes-rust-decides.md)): no formula and no step is stored in the form file.

```mermaid
flowchart LR
  T["Type =price * quantity"] --> W["Chassis writes a Rust function"]
  W --> B["The build checks it"]
  W --> V["25.3 shows any handler as a diagram"]
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [25.1](#251-formulas-for-properties-written-as-rust) ([#919](https://github.com/KenSuenobu/rust-pushrod/issues/919)) | Formulas for properties, written as Rust | Chassis turns a formula such as `=price * quantity` into a Rust function that runs when its inputs change. | `chassis`, `chassis-v4`, `codegen`, `code`, `size/M` | Y | Y | V4.2 | M | `chassis/src/code/formula.rs (new)`, `chassis/src/code/generate.rs`, `docs/mockups`, `pushrod-docs` |
| [25.2](#252-formula-editor-in-the-inspector) ([#920](https://github.com/KenSuenobu/rust-pushrod/issues/920)) | Formula editor in the inspector | Type `=` in any property to write a formula, with name completion, the current result and plain-language errors. | `chassis`, `chassis-v4`, `inspector`, `usability`, `size/S` | N | Y | V4.2 | S | `chassis/src/inspector/formula.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [25.3](#253-flow-view-see-a-handler-as-a-diagram) ([#921](https://github.com/KenSuenobu/rust-pushrod/issues/921)) | Flow view: see a handler as a diagram | A read-only flow diagram beside the code, drawn from the handler itself. | `chassis`, `chassis-v4`, `code`, `usability`, `size/M` | Y | Y | V4.3 | M | `chassis/src/code/flow.rs (new)`, `docs/mockups`, `pushrod-docs` |

### 25.1: Formulas for properties, written as Rust

**Issue:** [#919](https://github.com/KenSuenobu/rust-pushrod/issues/919) · `chassis:` · Complexity **M** · Phase **V4.2** · MVP **Y** · Parallel **Y**

**Problem Statement.** A total, or a button enabled only when two boxes are ticked, needs a handler for each input and the same line in all of them.

**Solution / Scope.**

- Arithmetic, comparison, `and`/`or`/`not`, `if`, text joining, and a short list of functions (`round`, `sum`, `min`, `max`, `len`, `upper`, `format`). Widgets are named, and their properties read by name.
- The result is one function per formula, called from the change event of each widget it reads. The form file holds nothing about it.
- What Chassis writes is short, commented Rust in the form's own file. Once someone changes it, it is theirs: Chassis shows it as **edited in code** and never overwrites it.
- Formulas that depend on each other are called in order; circular ones are refused with the names involved. A value that isn't a number gives a clear result, never a panic.

**Acceptance Criteria.**

- A total updates as either number changes
- The form file is the same before and after adding a formula
- Circular formulas are refused, naming the widgets
- Renaming a widget updates the function, or the build fails: it never goes on with the wrong widget

**Parallelism / Dependencies.** Parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

### 25.2: Formula editor in the inspector

**Issue:** [#920](https://github.com/KenSuenobu/rust-pushrod/issues/920) · `chassis:` · Complexity **S** · Phase **V4.2** · MVP **Y** · Parallel **N**

**Problem Statement.** Formulas should feel like a spreadsheet cell.

**Solution / Scope.**

- `=` starts a formula; names complete from the form. The result with sample data shows under the field.
- Formula properties have their own mark, and **Show Code** goes to the function. The inspector reads the formula back from that function's comment.
- A function changed by hand is shown as **edited in code**, and the field opens the code instead.

**Acceptance Criteria.**

- Errors say what's wrong and where
- Opening the form again shows the formula
- A function changed by hand is never overwritten

**Parallelism / Dependencies.** Not parallelizable. Depends on: 25.1.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

### 25.3: Flow view: see a handler as a diagram

**Issue:** [#921](https://github.com/KenSuenobu/rust-pushrod/issues/921) · `chassis:` · Complexity **M** · Phase **V4.3** · MVP **Y** · Parallel **Y**

**Problem Statement.** People new to Rust, and anyone returning to old code, find a picture easier to follow than nested `match` and `if`.

**Solution / Scope.**

- **Show Flow** in the Code tab draws the handler from its syntax tree: `if`, `match`, loops, `return`, `?`, and calls. Simple statements in a row share one box.
- Clicking a box selects its lines, and the other way round. Comments above a line become its label.
- Always drawn from the code, so it can't be out of date. Export as Mermaid or SVG.

**Acceptance Criteria.**

- Every branch and early return is in the diagram
- Selecting a box selects its code
- Code that doesn't parse shows the last good diagram, marked as old

**Parallelism / Dependencies.** Parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

## Epic 26: Rewind: look back at what the program did ([#898](https://github.com/KenSuenobu/rust-pushrod/issues/898))

**Problem.** A bug is over by the time you see it. Live inspection ([#819](https://github.com/KenSuenobu/rust-pushrod/issues/819)) shows the program now, and says nothing about the click three seconds ago.

**Scope.** Pushrod sends input, timers and its own actions through one queue as events, so a debug build can record them, together with what each widget looked like. The recording is for looking, not for undoing: files written and messages sent stay sent. **Nothing is recorded in a release build.**

```mermaid
flowchart LR
  A["Running program, debug build"] -->|"events and changes"| B["26.1 recorder, last 60 seconds"]
  B --> T["26.2 timeline in Chassis"]
  B --> F["26.3 recording file"]
  F --> T
  T --> J["Jump to the handler"]
  A <--> IM["26.4 Immediate window"]
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [26.1](#261-session-recorder) ([#923](https://github.com/KenSuenobu/rust-pushrod/issues/923)) | Session recorder | Keep the last minute of events and widget changes in a debug build, within a fixed amount of memory. | `chassis-v4`, `core`, `devtools`, `performance`, `size/M` | Y | Y | V4.1 | M | `src/devtools/recorder.rs (new)`, `src/engine.rs`, `docs/mockups`, `pushrod-docs` |
| [26.2](#262-rewind-timeline) ([#924](https://github.com/KenSuenobu/rust-pushrod/issues/924)) | Rewind timeline | Drag a slider back through the recording and see the window, the widgets and the events at that moment. | `chassis`, `chassis-v4`, `devtools`, `debugger`, `ui`, `size/M` | N | Y | V4.2 | M | `chassis/src/devtools/timeline.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [26.3](#263-save-and-open-recordings) ([#925](https://github.com/KenSuenobu/rust-pushrod/issues/925)) | Save and open recordings | Save a recording to a file, send it with a bug report, and open it in another Chassis. | `chassis`, `chassis-v4`, `devtools`, `testing`, `size/S` | N | N | V4.3 | S | `chassis/src/devtools/recording_file.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [26.4](#264-immediate-window) ([#926](https://github.com/KenSuenobu/rust-pushrod/issues/926)) | Immediate window | Type at the running program: read a property, set one, run an action, or work out a formula. | `chassis`, `chassis-v4`, `devtools`, `debugger`, `usability`, `size/S` | N | N | V4.2 | S | `chassis/src/devtools/immediate.rs (new)`, `docs/mockups`, `pushrod-docs` |

### 26.1: Session recorder

**Issue:** [#923](https://github.com/KenSuenobu/rust-pushrod/issues/923) · `pushrod:` · Complexity **M** · Phase **V4.1** · MVP **Y** · Parallel **Y**

**Problem Statement.** Events and engine events pass by and are gone.

**Solution / Scope.**

- Records each event with its time, the handler that ran and how long it took, and the properties that changed. A full snapshot every second, and changes in between.
- A ring buffer: 60 seconds or 32 MB, whichever comes first; both can be set.
- **Password fields and fields marked private are never recorded**: neither their text nor the keys typed into them.
- Behind a cargo feature that a release build refuses.

**Acceptance Criteria.**

- Any moment in the buffer can be rebuilt exactly
- Recording costs under 5% of frame time in the Showcase
- Password text appears nowhere in the buffer, checked by a test

**Parallelism / Dependencies.** Parallelizable. Depends on: none (sent to Chassis through [#818](https://github.com/KenSuenobu/rust-pushrod/issues/818)).

**Technical Stack.** Rust, Pushrod.

**Documentation.** The API documentation, a page under `pushrod-docs/`, an example, and a release note.

### 26.2: Rewind timeline

**Issue:** [#924](https://github.com/KenSuenobu/rust-pushrod/issues/924) · `chassis:` · Complexity **M** · Phase **V4.2** · MVP **Y** · Parallel **N**

**Problem Statement.** The recording needs a face.

**Solution / Scope.**

- Pausing shows a timeline with a mark for each event. Dragging redraws the form as it was; the inspector shows the values then.
- **When did this change?** on a property jumps to the event that changed it and its handler.
- Filter by widget or event. Slow handlers are marked.
- A clear banner says this is the past, and the program itself has only been paused.

**Acceptance Criteria.**

- Any property can be followed back to the event that set it
- Clicking an event opens its handler
- Resuming carries on from now, not from the past

**Parallelism / Dependencies.** Not parallelizable. Depends on: 26.1, [#818](https://github.com/KenSuenobu/rust-pushrod/issues/818), [#819](https://github.com/KenSuenobu/rust-pushrod/issues/819).

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

### 26.3: Save and open recordings

**Issue:** [#925](https://github.com/KenSuenobu/rust-pushrod/issues/925) · `chassis:` · Complexity **S** · Phase **V4.3** · MVP **N** · Parallel **N**

**Problem Statement.** "It broke when I clicked something" is not a bug report. A recording is.

**Solution / Scope.**

- One file with the recording, the version and the resource file's checksum. Before saving, a dialog shows the text it contains, with **Remove All Text**.
- Opening one needs no running program. **Make a Test** hands its clicks and keys to the UI test recorder ([#846](https://github.com/KenSuenobu/rust-pushrod/issues/846)).

**Acceptance Criteria.**

- A recording opens on another computer
- The text can be reviewed or removed before saving
- A recording can become a UI test

**Parallelism / Dependencies.** Not parallelizable. Depends on: 26.2, [#846](https://github.com/KenSuenobu/rust-pushrod/issues/846).

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

### 26.4: Immediate window

**Issue:** [#926](https://github.com/KenSuenobu/rust-pushrod/issues/926) · `chassis:` · Complexity **S** · Phase **V4.2** · MVP **N** · Parallel **N**

**Problem Statement.** Visual Basic's Immediate window answered a question in seconds. Now it takes a debug print and a rebuild.

**Solution / Scope.**

- `? total.text`, `total.text = "5"`, `run save`, `state loading`, and simple arithmetic on properties. Names complete; Up brings back earlier lines.
- Not Rust: a small, fixed set of commands, and `help` lists them.
- At a moment in the past (26.2), reading works and changing doesn't.

**Acceptance Criteria.**

- Reading and setting a property work without a rebuild
- Unknown commands suggest the nearest one
- Only works with debug builds

**Parallelism / Dependencies.** Not parallelizable. Depends on: [#818](https://github.com/KenSuenobu/rust-pushrod/issues/818).

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

## Epic 27: Bring what you have ([#899](https://github.com/KenSuenobu/rust-pushrod/issues/899))

**Problem.** Thousands of finished forms sit in old projects, and the people who made them are the ones most likely to love Chassis. Others have a command-line tool, or only a drawing.

**Scope.** Importers for four classic form formats, a window for command-line tools, and a form from a picture. An importer brings the form and never claims to translate the program: the old code comes along as comments.

```mermaid
flowchart LR
  VB["Visual Basic .frm"] --> I["27.1 importer"]
  D["Delphi and Lazarus .dfm .lfm"] --> I
  Q["Qt .ui"] --> I
  G["GEM .rsc"] --> I
  I --> F["Chassis form"] & R["Report: what came across"]
  CL["clap program"] --> W["27.6 window for it"]
  S["Sketch or screenshot"] --> AI["27.7 assistant"] --> F
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [27.1](#271-import-forms-the-shared-part) ([#927](https://github.com/KenSuenobu/rust-pushrod/issues/927)) | Import forms: the shared part | File > Import Form…, a common model for imported forms, and a report of what came across. | `chassis`, `chassis-v2`, `resources`, `cli`, `size/M` | Y | Y | V2 | M | `chassis/src/import/ (new)`, `chassis/src/cli.rs`, `docs/mockups`, `pushrod-docs` |
| [27.2](#272-import-visual-basic-forms) ([#928](https://github.com/KenSuenobu/rust-pushrod/issues/928)) | Import Visual Basic forms | Read VB 3 to 6 `.frm` files: controls, menus, properties, pictures and event names. | `chassis`, `chassis-v2`, `resources`, `size/M` | Y | Y | V2 | M | `chassis/src/import/vb.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [27.3](#273-import-delphi-and-lazarus-forms) ([#929](https://github.com/KenSuenobu/rust-pushrod/issues/929)) | Import Delphi and Lazarus forms | Read `.dfm` and `.lfm` files, text and binary, with their components and event names. | `chassis`, `chassis-v2`, `resources`, `size/M` | Y | Y | V2 | M | `chassis/src/import/delphi.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [27.4](#274-import-qt-designer-forms) ([#930](https://github.com/KenSuenobu/rust-pushrod/issues/930)) | Import Qt Designer forms | Read Qt `.ui` files with their layouts, widgets and connections. | `chassis`, `chassis-v4`, `resources`, `size/S` | Y | N | V4.3 | S | `chassis/src/import/qt.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [27.5](#275-import-gem-resource-files) ([#931](https://github.com/KenSuenobu/rust-pushrod/issues/931)) | Import GEM resource files | Read Atari and PC GEM `.rsc` files: dialogs, menus, icons and alerts, with names from their header file. | `chassis`, `chassis-v2`, `resources`, `gem`, `size/S` | Y | Y | V2 | S | `chassis/src/import/gem.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [27.6](#276-a-window-for-a-command-line-tool) ([#932](https://github.com/KenSuenobu/rust-pushrod/issues/932)) | A window for a command-line tool | Give any program that uses `clap` a form for its options, with a Run button and live output. | `chassis-v4`, `forms`, `codegen`, `cli`, `size/M` | Y | Y | V4.2 | M | `pushrod-clap (new crate)`, `examples/clap_window.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [27.7](#277-form-from-a-sketch-or-screenshot) ([#933](https://github.com/KenSuenobu/rust-pushrod/issues/933)) | Form from a sketch or screenshot | Give the assistant a picture, and it builds a draft form with real widgets and a layout. | `chassis`, `chassis-v4`, `assistant`, `designer`, `size/S` | N | N | V4.3 | S | `chassis/src/assistant/picture.rs (new)`, `docs/mockups`, `pushrod-docs` |

### 27.1: Import forms: the shared part

**Issue:** [#927](https://github.com/KenSuenobu/rust-pushrod/issues/927) · `chassis:` · Complexity **M** · Phase **V2** · MVP **Y** · Parallel **Y**

**Problem Statement.** Every importer needs the same steps: read, match widgets, place, name, report.

**Solution / Scope.**

- A model of widgets, properties and event names that each reader fills in, matched to Pushrod's widgets through a table.
- A preview with the report beside it: brought across, changed, and not supported. Widgets with no match become a labelled placeholder, so nothing vanishes.
- Fixed positions stay fixed; **Suggest a Layout** offers rows and columns afterwards.
- Also `chassis import <file>` for whole folders. Files are untrusted: size limits, no panics, and a fuzz target for each reader.

**Acceptance Criteria.**

- Everything in the original is in the form or in the report
- Import is one undo step
- Damaged files give a message, never a crash

**Parallelism / Dependencies.** Parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

**Status:** done (#927). `chassis/src/import/` holds the model a reader fills in (`model.rs`), the table that matches it to Pushrod's widgets and the conversion (`matching.rs`), the report (`report.rs`), the handler code (`code.rs`), and the dialog (`dialog.rs`). A new format is a `Reader` listed in `READERS`, with a fuzz target. Since the classic formats are 27.2 to 27.5, this item reads one small documented format, the form outline (`*.form.json`, `outline.rs`). **Form ▸ Suggest a Layout** is `chassis/src/designer/suggest_layout.rs`. Mockup: `docs/mockups/27.1-1.png`. Tests: `chassis/tests/import.rs` and `chassis/tests/cli.rs`; fuzz target `import_outline`. Documented in `pushrod-docs/docs/chassis/import-forms.md`.

### 27.2: Import Visual Basic forms

**Issue:** [#928](https://github.com/KenSuenobu/rust-pushrod/issues/928) · `chassis:` · Complexity **M** · Phase **V2** · MVP **Y** · Parallel **Y**

**Problem Statement.** Visual Basic is the tool Chassis is most often compared with, and its forms are readable text.

**Solution / Scope.**

- The standard controls, nested frames, menus and control arrays (as numbered widgets sharing one handler; as repeated widgets once 23.4 exists). Twips become pixels. Pictures come from the `.frx` file when it is there.
- `Command1_Click` becomes an empty Rust handler, with the original Basic in a comment above it.
- Third-party controls (OCX) become placeholders. The old binary format of early versions is refused with a hint to save as text.

**Acceptance Criteria.**

- Five freely licensed sample forms import and look right beside the original
- Every event procedure has a handler with its Basic as a comment
- Missing `.frx` files are reported, not fatal

**Parallelism / Dependencies.** Parallelizable. Depends on: 27.1.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

**Status:** done (#928). `chassis/src/import/vb.rs` is the reader, with the file's blocks (`vb/blocks.rs`), the `.frx` records (`vb/frx.rs`), and the procedures (`vb/procedures.rs`); `pictures.rs` turns the pictures into PNG files for this and later importers. The model gained menus, control arrays, colors, and pictures. A form holds no menu bar, so menus become menu resources; events with no match get a function that nothing calls yet. Until 23.4, the widgets of a control array share one function. Samples: `examples/chassis/import/vb6/`. Mockup: `docs/mockups/27.2-1.png`. Tests: `chassis/tests/import_vb.rs`; fuzz target `import_vb`. Documented in `pushrod-docs/docs/chassis/import-visual-basic.md`.

### 27.3: Import Delphi and Lazarus forms

**Issue:** [#929](https://github.com/KenSuenobu/rust-pushrod/issues/929) · `chassis:` · Complexity **M** · Phase **V2** · MVP **Y** · Parallel **Y**

**Problem Statement.** Delphi's forms are the closest thing to Chassis's own, and Lazarus still makes new ones.

**Solution / Scope.**

- Standard, common and button components, panels, page controls, menus and action lists (as Pushrod actions).
- `Align` becomes Pushrod layouts; `Anchors` become layout stretch where that gives the same result, and are reported where it doesn't.
- `OnClick = SaveClick` becomes the handler `save_click`, with the Pascal body as a comment when the `.pas` file is beside it.

**Acceptance Criteria.**

- Text and binary files give the same form
- Aligned panels resize as in the original
- Five sample forms import and look right

**Parallelism / Dependencies.** Parallelizable. Depends on: 27.1.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

**Status:** done (#929). `chassis/src/import/delphi.rs` is the reader, with the components of a file (`delphi/stream.rs` for binary, `delphi/text.rs` for text), the controls (`delphi/controls.rs`), the layouts and anchors (`delphi/align.rs`), and the unit's procedures (`delphi/pascal.rs`). A container in which everything is aligned gets layouts; anywhere else, aligned and anchored controls get Pushrod's anchors, which resize them as the original did. The model gained layouts, anchors, and handlers that any event can name. A form can't store a tab view's pages, so a page control is a tab view with only its tabs and a panel for each page. Samples: `examples/chassis/import/delphi/`. Mockup: `docs/mockups/27.3-1.png`. Tests: `chassis/tests/import_delphi.rs`; fuzz target `import_delphi`. Documented in `pushrod-docs/docs/chassis/import-delphi.md`.

### 27.4: Import Qt Designer forms

**Issue:** [#930](https://github.com/KenSuenobu/rust-pushrod/issues/930) · `chassis:` · Complexity **S** · Phase **V4.3** · MVP **N** · Parallel **Y**

**Problem Statement.** Qt Designer files are XML, use real layouts, and are the largest set of forms still in active use.

**Solution / Scope.**

- Box, grid and form layouts become Pushrod layouts. Standard widgets, menus, toolbars and Tab order.
- Simple signal connections become handlers written the way [#624](https://github.com/KenSuenobu/rust-pushrod/issues/624) writes them; the rest are listed. Style sheets are not imported, and the report says so.

**Acceptance Criteria.**

- Layouts resize like the original
- Tab order comes across
- Unsupported connections are listed

**Parallelism / Dependencies.** Parallelizable. Depends on: 27.1; [#624](https://github.com/KenSuenobu/rust-pushrod/issues/624) for connections.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

### 27.5: Import GEM resource files

**Issue:** [#931](https://github.com/KenSuenobu/rust-pushrod/issues/931) · `chassis:` · Complexity **S** · Phase **V2** · MVP **Y** · Parallel **Y**

**Problem Statement.** Pushrod's look comes from GEM. Opening a real 1980s resource file and seeing it run is both useful and a wonderful demonstration.

**Solution / Scope.**

- Big-endian (Atari) and little-endian (PC) files. Trees become forms, menus become menus, free strings become strings, alerts become alerts, and icons keep their mask.
- Character positions become pixels for the chosen font. Radio groups, default and exit buttons come from the object flags.
- A `.rsc` file has no event names. Object names come from the `.h`, `.hrd` or `.rsd` file beside it when there is one; exit objects get a Clicked handler.
- Extended object types, the kind Interface and MyDials used, are kept as notes on the widget.

**Acceptance Criteria.**

- A dialog made with Interface imports with its radio groups and default button
- Names come from the header file when present
- Both byte orders work

**Parallelism / Dependencies.** Parallelizable. Depends on: 27.1.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

**Status:** done (#931). `chassis/src/import/gem.rs` is the reader, with the file's structures (`gem/rsc.rs`) and the name files (`gem/names.rs`: `.hrd`, `.rsd`, and `.h` whose comments say what each number counts). Trees become forms, menu trees menu bars, free strings and alerts resources; the model gained extra behavior flags, icons with masks, and resources that are no widget's. Color icons and the extended format for files over 64 KB are not read. Samples: `examples/chassis/import/gem/`. Mockup: `docs/mockups/27.5-1.png`. Tests: `chassis/tests/import_gem.rs`; fuzz target `import_gem`. Documented in `pushrod-docs/docs/chassis/import-gem.md`.

### 27.6: A window for a command-line tool

**Issue:** [#932](https://github.com/KenSuenobu/rust-pushrod/issues/932) · `pushrod:` · Complexity **M** · Phase **V4.2** · MVP **Y** · Parallel **Y**

**Problem Statement.** Rust has thousands of good command-line tools whose users would rather have a window. `clap` already knows every option, its type and its help.

**Solution / Scope.**

- `pushrod_clap::window(Cli::command())`: flags become check boxes, choices a choice button, numbers a number field, paths a file button, and subcommands a list. Help becomes the tooltip; required options are checked.
- Run starts the program itself with those arguments and shows its output as it comes, with Stop and the exit code. The exact command line is shown and can be copied.
- Arguments are passed one by one, never through a shell.
- **File > New Window for a Command-Line Tool…** in Chassis makes the same form for editing.

**Acceptance Criteria.**

- A sample tool gets a working window in one line
- A path with spaces or quotes is passed correctly
- Stop ends the program

**Parallelism / Dependencies.** Parallelizable. Depends on: none (builds on [#625](https://github.com/KenSuenobu/rust-pushrod/issues/625)).

**Technical Stack.** Rust, Pushrod.

**Documentation.** The API documentation, a page under `pushrod-docs/`, an example, and a release note.

### 27.7: Form from a sketch or screenshot

**Issue:** [#933](https://github.com/KenSuenobu/rust-pushrod/issues/933) · `chassis:` · Complexity **S** · Phase **V4.3** · MVP **N** · Parallel **N**

**Problem Statement.** The first draft is often a drawing on paper or a screenshot.

**Solution / Scope.**

- **New Form from Picture…** passes the picture to the connected assistant, with the widget list and layout rules. It builds through the existing tools ([#315](https://github.com/KenSuenobu/rust-pushrod/issues/315)), so review and undo work as usual.
- It then compares its form with the picture ([#317](https://github.com/KenSuenobu/rust-pushrod/issues/317)) and corrects it once.
- Says first that the picture goes to the assistant's provider. Without an assistant, the command explains how to connect one.

**Acceptance Criteria.**

- A photographed sketch of a login form gives a usable draft
- The whole draft is one undo step
- Nothing is sent before the user agrees

**Parallelism / Dependencies.** Not parallelizable. Depends on: [#315](https://github.com/KenSuenobu/rust-pushrod/issues/315), [#317](https://github.com/KenSuenobu/rust-pushrod/issues/317), [#318](https://github.com/KenSuenobu/rust-pushrod/issues/318).

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** The feature's page under `pushrod-docs/docs/chassis/`, its screenshots, and a release note.

## Epic 28: More widgets for real applications ([#900](https://github.com/KenSuenobu/rust-pushrod/issues/900))

**Problem.** The extra-widgets roadmap covers the desktop classics. These nine come up in the applications people build now.

**Scope.** Nine widgets in `pushrod-extra-widgets`, each with a mockup first, a Showcase page, keyboard control and accessibility, and a credit for its design inspiration (AGENTS.md). PDF and map drawing need large libraries, so each is a separate crate, and an application that doesn't use them pays nothing.

```mermaid
flowchart LR
  TV["#55 tree view"] --> TT["28.1 tree table"] --> JV["28.4 JSON viewer"]
  RT["rich text view"] --> ML["28.2 message list"]
  DG["#276 data grid"] --> SH["28.3 sheet"]
  CV["canvas view"] --> CE["28.7 curve editor"] & MP["28.9 map view"]
  CB["28.5 card board"]
  TM["28.6 treemap"]
  PD["28.8 PDF view"]
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [28.1](#281-tree-table) ([#934](https://github.com/KenSuenobu/rust-pushrod/issues/934)) | Tree table | A tree with sortable, resizable columns, for files, tasks and processes. | `extra-widgets`, `chassis-v4`, `widget`, `size/M` | N | Y | V4.1 | M | `pushrod-extra-widgets/src/tree_table.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [28.2](#282-message-list) ([#935](https://github.com/KenSuenobu/rust-pushrod/issues/935)) | Message list | A conversation: messages of any height, text that arrives as it is written, and older ones loaded on scrolling up. | `extra-widgets`, `chassis-v4`, `widget`, `text`, `size/M` | Y | Y | V4.1 | M | `pushrod-extra-widgets/src/message_list.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [28.3](#283-sheet) ([#936](https://github.com/KenSuenobu/rust-pushrod/issues/936)) | Sheet | A small spreadsheet: cells, formulas, ranges, and copy and paste with other programs. | `extra-widgets`, `chassis-v4`, `widget`, `data`, `size/L` | N | N | V4.4 | L | `pushrod-extra-widgets/src/sheet.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [28.4](#284-json-viewer) ([#937](https://github.com/KenSuenobu/rust-pushrod/issues/937)) | JSON viewer | Browse JSON as a tree, with search, types, and copying a value or its path. | `extra-widgets`, `chassis-v4`, `widget`, `data`, `size/S` | N | N | V4.2 | S | `pushrod-extra-widgets/src/json_view.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [28.5](#285-card-board) ([#938](https://github.com/KenSuenobu/rust-pushrod/issues/938)) | Card board | Columns of cards that can be dragged between them, for tasks and stages. | `extra-widgets`, `chassis-v4`, `widget`, `size/M` | Y | N | V4.3 | M | `pushrod-extra-widgets/src/card_board.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [28.6](#286-treemap) ([#939](https://github.com/KenSuenobu/rust-pushrod/issues/939)) | Treemap | Nested boxes sized by value: what is taking up the space? | `extra-widgets`, `chassis-v4`, `widget`, `data`, `size/S` | Y | N | V4.3 | S | `pushrod-extra-widgets/src/treemap.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [28.7](#287-curve-editor) ([#940](https://github.com/KenSuenobu/rust-pushrod/issues/940)) | Curve editor | Edit a line by dragging points and handles, for easing, volume and color curves. | `extra-widgets`, `chassis-v4`, `widget`, `media`, `size/M` | Y | N | V4.3 | M | `pushrod-extra-widgets/src/curve_editor.rs (new)`, `docs/mockups`, `pushrod-docs` |
| [28.8](#288-pdf-view) ([#941](https://github.com/KenSuenobu/rust-pushrod/issues/941)) | PDF view | Show a PDF: pages, zoom, search and selecting text. | `extra-widgets`, `chassis-v4`, `widget`, `text`, `size/L` | N | N | V4.4 | L | `pushrod-pdf (new crate)`, `docs/mockups`, `pushrod-docs` |
| [28.9](#289-map-view) ([#942](https://github.com/KenSuenobu/rust-pushrod/issues/942)) | Map view | A map that pans and zooms, with markers, lines and areas. | `extra-widgets`, `chassis-v4`, `widget`, `networking`, `size/M` | N | N | V4.4 | M | `pushrod-map (new crate)`, `docs/mockups`, `pushrod-docs` |

### 28.1: Tree table

**Issue:** [#934](https://github.com/KenSuenobu/rust-pushrod/issues/934) · `extra-widgets:` · Complexity **M** · Phase **V4.1** · MVP **Y** · Parallel **N**

**Problem Statement.** The tree view has no columns and the table has no levels. A file list with sizes, or a task list with owners, needs both.

**Solution / Scope.**

- The tree view's expanding rows in the table's columns: sort within each level, resize and reorder columns, select several, and edit a cell in place.
- Loads children when a row opens, and draws only visible rows.

**Acceptance Criteria.**

- 100,000 rows scroll smoothly
- Sorting keeps each child under its parent
- Screen readers hear the level and column

**Parallelism / Dependencies.** Not parallelizable. Depends on: [#55](https://github.com/KenSuenobu/rust-pushrod/issues/55).

**Technical Stack.** Rust, Pushrod, `pushrod-extra-widgets`.

**Documentation.** The widget's page and specification, its Showcase page, and a release note.

### 28.2: Message list

**Issue:** [#935](https://github.com/KenSuenobu/rust-pushrod/issues/935) · `extra-widgets:` · Complexity **M** · Phase **V4.1** · MVP **Y** · Parallel **Y**

**Problem Statement.** Chat, support and AI applications all need this, and so does Chassis's own assistant drawer ([#320](https://github.com/KenSuenobu/rust-pushrod/issues/320)). A list view has rows of one height.

**Solution / Scope.**

- Messages with a sender, time and rich text; code blocks with Copy; a slot for any widget.
- Text can be added to the last message smoothly. The view follows new text unless the user has scrolled up, and then a button offers to jump down.
- Flat, no bubbles or rounded corners: the sender is shown by alignment and a rule.

**Acceptance Criteria.**

- Adding 50 pieces of text a second stays smooth
- Scrolling up is never interrupted by new text
- Text can be selected across messages

**Parallelism / Dependencies.** Parallelizable. Depends on: none (uses the rich text view).

**Technical Stack.** Rust, Pushrod, `pushrod-extra-widgets`.

**Documentation.** The widget's page and specification, its Showcase page, and a release note.

### 28.3: Sheet

**Issue:** [#936](https://github.com/KenSuenobu/rust-pushrod/issues/936) · `extra-widgets:` · Complexity **L** · Phase **V4.4** · MVP **N** · Parallel **N**

**Problem Statement.** Budgets, estimates and settings tables often want a formula, and embedding a full spreadsheet isn't possible.

**Solution / Scope.**

- Builds on the data grid ([#276](https://github.com/KenSuenobu/rust-pushrod/issues/276)) with a small formula engine of its own, because these formulas belong to the user, not to the program. It has `A1` and `A1:B9` names, fill down, number formats and frozen rows.
- Copy and paste with Excel and LibreOffice as tab-separated text; CSV in and out.
- Not a spreadsheet program: no charts, macros or `.xlsx`. **Size L: split into cells and editing, then formulas and ranges.**

**Acceptance Criteria.**

- Changing a cell updates everything that depends on it
- Copying to and from LibreOffice keeps rows and columns
- 10,000 formulas recalculate in under 50 ms

**Parallelism / Dependencies.** Not parallelizable. Depends on: [#276](https://github.com/KenSuenobu/rust-pushrod/issues/276).

**Technical Stack.** Rust, Pushrod, `pushrod-extra-widgets`.

**Documentation.** The widget's page and specification, its Showcase page, and a release note.

### 28.4: JSON viewer

**Issue:** [#937](https://github.com/KenSuenobu/rust-pushrod/issues/937) · `extra-widgets:` · Complexity **S** · Phase **V4.2** · MVP **N** · Parallel **N**

**Problem Statement.** Every developer tool shows JSON sooner or later.

**Solution / Scope.**

- A tree table with name, value and type; long lists open in parts. Search in names and values.
- Copy the value, or the path as JSON Pointer. An optional edit mode checks the type.

**Acceptance Criteria.**

- A 50 MB file opens without freezing the window
- Search finds names and values
- The copied path leads to the value

**Parallelism / Dependencies.** Not parallelizable. Depends on: 28.1.

**Technical Stack.** Rust, Pushrod, `pushrod-extra-widgets`.

**Documentation.** The widget's page and specification, its Showcase page, and a release note.

### 28.5: Card board

**Issue:** [#938](https://github.com/KenSuenobu/rust-pushrod/issues/938) · `extra-widgets:` · Complexity **M** · Phase **V4.3** · MVP **N** · Parallel **Y**

**Problem Statement.** Task and sales applications are built around this, and drag and drop between scrolling columns is hard to write by hand.

**Solution / Scope.**

- Columns with a title, count and optional limit; cards drawn by the application. Drag within and between columns, and scroll while dragging.
- Moving cards with the keyboard. The application decides whether a move is allowed.

**Acceptance Criteria.**

- Every move can be made with the keyboard
- 1,000 cards scroll smoothly
- A refused move returns the card

**Parallelism / Dependencies.** Parallelizable. Depends on: none (uses drag and drop, [#100](https://github.com/KenSuenobu/rust-pushrod/issues/100)).

**Technical Stack.** Rust, Pushrod, `pushrod-extra-widgets`.

**Documentation.** The widget's page and specification, its Showcase page, and a release note.

### 28.6: Treemap

**Issue:** [#939](https://github.com/KenSuenobu/rust-pushrod/issues/939) · `extra-widgets:` · Complexity **S** · Phase **V4.3** · MVP **N** · Parallel **Y**

**Problem Statement.** Disk usage, build size and spending are all easier to see as areas. Charts ([#474](https://github.com/KenSuenobu/rust-pushrod/issues/474)) don't include one.

**Solution / Scope.**

- Boxes stay close to square; labels appear where they fit. Click to go in, breadcrumb to go out.
- Patterns as well as colors, so it works without color.

**Acceptance Criteria.**

- Areas match values within one pixel's rounding
- Every box can be reached by keyboard and read aloud
- 10,000 items draw in under 50 ms

**Parallelism / Dependencies.** Parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod, `pushrod-extra-widgets`.

**Documentation.** The widget's page and specification, its Showcase page, and a release note.

### 28.7: Curve editor

**Issue:** [#940](https://github.com/KenSuenobu/rust-pushrod/issues/940) · `extra-widgets:` · Complexity **M** · Phase **V4.3** · MVP **N** · Parallel **Y**

**Problem Statement.** Animation, audio and image tools all need one. Pushrod's own animation easing could be designed with it.

**Solution / Scope.**

- Add, move and delete points; straight, smooth and stepped segments; limits and snapping.
- Typing exact values for a point. Common easing curves to start from. Something can be drawn behind it, such as a histogram.

**Acceptance Criteria.**

- A curve can be edited with the keyboard alone
- Values never leave the limits
- The result can be used as an animation easing

**Parallelism / Dependencies.** Parallelizable. Depends on: none (uses the canvas view).

**Technical Stack.** Rust, Pushrod, `pushrod-extra-widgets`.

**Documentation.** The widget's page and specification, its Showcase page, and a release note.

### 28.8: PDF view

**Issue:** [#941](https://github.com/KenSuenobu/rust-pushrod/issues/941) · `extra-widgets:` · Complexity **L** · Phase **V4.4** · MVP **N** · Parallel **N**

**Problem Statement.** Invoices, manuals and reports arrive as PDF, and opening another program breaks the work.

**Solution / Scope.**

- **First a written comparison** of the available PDF libraries by license, size, safety and platforms, and a decision from the project owner. Nothing is built before that.
- Then pages, thumbnails, zoom, search, text selection and links. Reading only.
- PDF files are untrusted: scripts never run, and links ask first.

**Acceptance Criteria.**

- The comparison is written and a library is chosen
- A 500-page file opens in under a second
- Damaged files show a message

**Parallelism / Dependencies.** Not parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod, `pushrod-extra-widgets`.

**Documentation.** The widget's page and specification, its Showcase page, and a release note.

### 28.9: Map view

**Issue:** [#942](https://github.com/KenSuenobu/rust-pushrod/issues/942) · `extra-widgets:` · Complexity **M** · Phase **V4.4** · MVP **N** · Parallel **N**

**Problem Statement.** Delivery, travel and equipment applications need to show places.

**Solution / Scope.**

- Draws map tiles from a source **the application chooses**, or from files on disk. There is no built-in default, because public tile servers have usage rules; the documentation explains them.
- Markers, lines, areas, and a place for the credit line, which can't be hidden. A disk cache with a size limit.

**Acceptance Criteria.**

- Works offline from files
- The credit line is always visible
- Nothing is requested until the application names a source

**Parallelism / Dependencies.** Not parallelizable. Depends on: none (uses the canvas view).

**Technical Stack.** Rust, Pushrod, `pushrod-extra-widgets`.

**Documentation.** The widget's page and specification, its Showcase page, and a release note.

## Epic 29: Finished applications ([#901](https://github.com/KenSuenobu/rust-pushrod/issues/901))

**Problem.** A program that leaves the developer's computer needs updates, crash reports and other ways to be used. Each developer now builds these alone.

**Scope.** Optional parts, all **off by default**. Nothing is sent anywhere unless the developer turns it on and the user agrees.

```mermaid
flowchart LR
  A["Built application"] --> U["29.1 updates"] & C["29.2 crash reports"] & G["29.3 gamepad"] & S["29.4 spell check"] & M["29.5 scripts"]
  U --> SG{"Signature valid?"}
  SG -->|yes| IN["Offer to install"]
  SG -->|no| NO["Refuse"]
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [29.1](#291-check-for-updates) ([#943](https://github.com/KenSuenobu/rust-pushrod/issues/943)) | Check for updates | Tell users about a new version and install it, with signed downloads. | `chassis-v4`, `security`, `packaging`, `size/M` | Y | N | V4.3 | M | `pushrod-update (new crate)`, `docs/mockups`, `pushrod-docs` |
| [29.2](#292-crash-reports-the-user-can-read) ([#944](https://github.com/KenSuenobu/rust-pushrod/issues/944)) | Crash reports the user can read | After a crash, show what happened, let the user read the report, and send it only if they choose to. | `chassis-v4`, `reliability`, `security`, `size/M` | Y | N | V4.3 | M | `pushrod-crash (new crate)`, `docs/mockups`, `pushrod-docs` |
| [29.3](#293-use-an-application-with-a-gamepad) ([#945](https://github.com/KenSuenobu/rust-pushrod/issues/945)) | Use an application with a gamepad | Move between widgets, press, go back and scroll with a controller. | `chassis-v4`, `input`, `accessibility`, `size/S` | Y | N | V4.3 | S | `src/input/gamepad.rs (new)`, `pushrod-sdl2`, `pushrod-sdl3`, `docs/mockups`, `pushrod-docs` |
| [29.4](#294-spell-check-in-text-fields) ([#946](https://github.com/KenSuenobu/rust-pushrod/issues/946)) | Spell check in text fields | Underline misspelled words and suggest others, using the dictionaries already on the computer. | `chassis-v4`, `text`, `localization`, `size/M` | Y | N | V4.3 | M | `src/text/spelling.rs (new)`, `pushrod-widgets`, `docs/mockups`, `pushrod-docs` |
| [29.5](#295-scripts-for-your-users) ([#947](https://github.com/KenSuenobu/rust-pushrod/issues/947)) | Scripts for your users | Let users automate your program: the actions you allow, in a small safe language. | `chassis-v4`, `extensibility`, `security`, `size/M` | N | N | V4.4 | M | `pushrod-script (new crate)`, `docs/mockups`, `pushrod-docs` |

### 29.1: Check for updates

**Issue:** [#943](https://github.com/KenSuenobu/rust-pushrod/issues/943) · `pushrod:` · Complexity **M** · Phase **V4.3** · MVP **N** · Parallel **Y**

**Problem Statement.** Without an updater, users stay on the version with the bug.

**Solution / Scope.**

- Reads a small signed file from an address the developer hosts: version, notes and downloads. GitHub Releases works.
- Downloads are checked against the developer's public key before anything is opened. Older versions are refused.
- Asks first, and can be turned off. Leaves updating to Flatpak and package managers when they installed the program. Chassis's packaging signs the files.

**Acceptance Criteria.**

- A changed download is refused
- An older version is refused
- No request is made before the user agrees

**Parallelism / Dependencies.** Parallelizable. Depends on: none; Chassis packaging for the signing step.

**Technical Stack.** Rust, Pushrod.

**Documentation.** The API documentation, a page under `pushrod-docs/`, an example, and a release note.

### 29.2: Crash reports the user can read

**Issue:** [#944](https://github.com/KenSuenobu/rust-pushrod/issues/944) · `pushrod:` · Complexity **M** · Phase **V4.3** · MVP **N** · Parallel **Y**

**Problem Statement.** A window that disappears tells the developer nothing.

**Solution / Scope.**

- Saves the panic message, the trace, the version and the system. At the next start, a dialog shows the whole report: Send, Save or Delete.
- Sends to an address or an e-mail the developer sets. No field text or file names unless the user adds them.
- Rust panics first. Crashes outside Rust are noted as not covered.

**Acceptance Criteria.**

- The report shown is exactly what is sent
- Nothing is sent without a click
- Works after a crash during start-up

**Parallelism / Dependencies.** Parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod.

**Documentation.** The API documentation, a page under `pushrod-docs/`, an example, and a release note.

### 29.3: Use an application with a gamepad

**Issue:** [#945](https://github.com/KenSuenobu/rust-pushrod/issues/945) · `pushrod:` · Complexity **S** · Phase **V4.3** · MVP **N** · Parallel **Y**

**Problem Statement.** Living-room programs, kiosks ([#802](https://github.com/KenSuenobu/rust-pushrod/issues/802)), handheld computers and game launchers have no keyboard, and SDL already reads the controller.

**Solution / Scope.**

- Directions move to the nearest widget that way; one button presses, one goes back, triggers change tabs, a stick scrolls. The mapping can be changed.
- Text fields open the on-screen keyboard once it exists. The focus ring is always shown while a controller is in use.
- Atari-style one-button joysticks work too.

**Acceptance Criteria.**

- Every page of the Showcase can be used with a controller
- Moving in a direction and back returns to the same widget
- Off unless the application turns it on

**Parallelism / Dependencies.** Parallelizable. Depends on: none; [#802](https://github.com/KenSuenobu/rust-pushrod/issues/802) is related.

**Technical Stack.** Rust, Pushrod.

**Documentation.** The API documentation, a page under `pushrod-docs/`, an example, and a release note.

### 29.4: Spell check in text fields

**Issue:** [#946](https://github.com/KenSuenobu/rust-pushrod/issues/946) · `pushrod:` · Complexity **M** · Phase **V4.3** · MVP **N** · Parallel **Y**

**Problem Statement.** Users expect it wherever they write more than a line.

**Solution / Scope.**

- A `SpellChecker` trait, with one based on Hunspell dictionaries in an optional crate. The language follows the application's.
- A dotted underline, suggestions in the context menu, and the user's own words. Only words that changed are checked, off the drawing thread.
- Never in password, number or code fields. No text leaves the computer.

**Acceptance Criteria.**

- Typing in a 100-page text stays smooth
- Passwords and code are never checked
- Works offline

**Parallelism / Dependencies.** Parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod.

**Documentation.** The API documentation, a page under `pushrod-docs/`, an example, and a release note.

### 29.5: Scripts for your users

**Issue:** [#947](https://github.com/KenSuenobu/rust-pushrod/issues/947) · `pushrod:` · Complexity **M** · Phase **V4.4** · MVP **N** · Parallel **N**

**Problem Statement.** Good programs grow through what their users add: a macro, a batch job, a custom command.

**Solution / Scope.**

- Uses an existing scripting library for Rust. **A short comparison is written first**, with a decision from the project owner.
- Scripts can run the program's actions and read or set the properties the developer allows. No files, network or other programs unless allowed. Time and memory limits.
- **Record a Macro** writes a script from the actions the user runs. Scripts can be put in menus.

**Acceptance Criteria.**

- A script can't do anything not allowed
- An endless script is stopped and the window stays usable
- A recorded macro does the same thing again

**Parallelism / Dependencies.** Not parallelizable. Depends on: none (uses actions, [#97](https://github.com/KenSuenobu/rust-pushrod/issues/97)).

**Technical Stack.** Rust, Pushrod.

**Documentation.** The API documentation, a page under `pushrod-docs/`, an example, and a release note.

## Work Order

### Phase V2: The importers, built in Chassis v2

- 27.1 Import forms: the shared part (M, MVP)
- 27.2 Import Visual Basic forms (M, MVP)
- 27.3 Import Delphi and Lazarus forms (M, MVP)
- 27.5 Import GEM resource files (S, MVP)

### Phase V4.1: Quick comforts, the outline, the recorder, and two widgets

- 23.1 Lock and hide widgets while designing (S, MVP)
- 23.2 Keep a palette tool to place several widgets (S, MVP)
- 23.6 Copy the look of a widget (S, MVP)
- 23.8 Find widgets and resources (S, MVP)
- 23.11 Shortcut and mnemonic check (S, MVP)
- 23.14 Tab order separate from drawing order (S, MVP)
- 23.5 Set the Tab order from widget positions (S, MVP)
- 23.10 Form outline: arrange, restack and nest widgets (M, MVP)
- 26.1 Session recorder (M, MVP)
- 28.1 Tree table (M, MVP)
- 28.2 Message list (M, MVP)

### Phase V4.2: The timeline, formulas, the form map, and command-line windows

- 24.1 Form map (M, MVP)
- 25.1 Formulas for properties, written as Rust (M, MVP)
- 25.2 Formula editor in the inspector (S, MVP)
- 26.2 Rewind timeline (M, MVP)
- 27.6 A window for a command-line tool (M, MVP)
- 23.3 My palette: save widgets as a template (M)
- 23.4 Repeated widgets with one handler (M)
- 23.7 Change a widget into another type (M)
- 23.9 Where is this used? (M)
- 23.12 Start position picker (S)
- 24.2 Named form states (M)
- 26.4 Immediate window (S)
- 28.4 JSON viewer (S)

### Phase V4.3: Flow view, form states in the designer, more widgets, finished applications

- 25.3 Flow view: see a handler as a diagram (M, MVP)
- 23.13 Icon painter (M)
- 24.3 Design each form state (M)
- 26.3 Save and open recordings (S)
- 27.4 Import Qt Designer forms (S)
- 27.7 Form from a sketch or screenshot (S)
- 28.5 Card board (M)
- 28.6 Treemap (S)
- 28.7 Curve editor (M)
- 29.1 Check for updates (M)
- 29.2 Crash reports the user can read (M)
- 29.3 Use an application with a gamepad (S)
- 29.4 Spell check in text fields (M)

### Phase V4.4: The large ones, once the rest has proved itself

- 28.3 Sheet (L)
- 28.8 PDF view (L)
- 28.9 Map view (M)
- 29.5 Scripts for your users (M)

## Considered and left out

| Idea | Why |
|---|---|
| A full visual programming language | It would be a second language to learn, test and keep in step with Rust. Epic 25 keeps the useful part: seeing a handler as a diagram. |
| A flow editor that stores steps in the form (was 25.4, [#922](https://github.com/KenSuenobu/rust-pushrod/issues/922)) | Decision 1: logic lives in Rust. The diagram is drawn from the code instead. |
| Turning imported Basic or Pascal into Rust | It would be wrong often enough to be worse than none. The old code comes along as comments, and the assistant ([#320](https://github.com/KenSuenobu/rust-pushrod/issues/320)) can help with one handler at a time. |
| Comparing translated resource files, as Interface does | Chassis keeps one form with a string table per language, so translated layouts can't drift apart. |
| Editing a form as text, as Delphi does | The canonical text form in Chassis v3 (epic 12) covers reading and comparing. |
| Aligning, equal spacing, same size, Tab order | Already in Chassis. |

## Decisions and open questions

- **Form outline (23.10).** Decided: yes, for arranging widgets, their drawing order and their nesting. It is a panel that is closed by default, and the breadcrumb stays.
- **Importers first.** Decided: Visual Basic, Delphi and GEM forms, with their shared part, move into Chassis v2. Qt stays in version 4.
- **PDF and scripting libraries (28.8, 29.5).** Each starts with a comparison and a decision by the project owner.

## Sources

- [Interface Resource Construction Kit Manual](https://info-coach.fr/atari/documents/_mydoc/Interface2_manual_1994_english.pdf) (Shift, 1994, English; the first part was read): the object box users can add to, Sort, Hide and Unhide, Find, testing a tree, the icon editor, menu shortcuts, and the header formats.
- [Interface 2: Objekte nach Maß](https://www.stcarchiv.de/stc1992/11/interface-2) (ST-Computer, November 1992, German): warnings for duplicate shortcuts, protecting the object order, trimming icons, and comparing translated files.
- [Edel-Outfit: Interface](https://www.stcarchiv.de/tos1991/11/interface) (TOS, November 1991, German): the icon editor as its showpiece.
- [Form Designer](https://docwiki.embarcadero.com/RADStudio/XE8/en/Form_Designer) and [Designing User Interfaces](https://docwiki.embarcadero.com/RADStudio/Florence/en/Designing_User_Interfaces) (RAD Studio documentation): the designer's commands, and Lock Controls.
- Visual Basic's control arrays, Immediate window and Form Layout window, and the form file formats in epic 27, are described from general knowledge. Each importer starts by checking its format against real files.
- Chassis roadmaps: [`ROADMAP_CHASSIS.md`](ROADMAP_CHASSIS.md) and [`ROADMAP_CHASSIS_V3.md`](ROADMAP_CHASSIS_V3.md); widgets: [`ROADMAP_EXTRA_WIDGETS.md`](ROADMAP_EXTRA_WIDGETS.md).
