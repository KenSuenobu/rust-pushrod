---
sidebar_position: 2.5
title: The Extra Showcase
description: "pushrod-extra-showcase: an interactive demo of every extra widget, with the Pushrod Showcase's page list, event log, property panel, and source view."
---

# The Extra Showcase

`pushrod-extra-showcase` is an interactive demo of the widgets in `pushrod-extra-widgets`, so you can try each one and watch what it does. It looks and works like [the Pushrod Showcase](../guides/showcase.md): a searchable page list on the left, the selected page on the right, the event log under the page, and the property panel at the far right.

Run it from the repository root:

```bash
cargo run -p pushrod-extra-showcase
```

```mermaid
flowchart LR
    subgraph Window["Pushrod Extra Showcase"]
        direction LR
        List["Search field<br/>Extra widgets<br/>• Canvas View<br/>• Command Palette<br/>• Drawer<br/>• Popover<br/>• Property Grid<br/>• Tool Palette<br/>• Breadcrumb Bar<br/>• Drag Value<br/>• Log View<br/>• Menu Button<br/>• Rich Text View<br/>• Segmented Control<br/>• Stepper<br/>• Dial<br/>• Level Indicator<br/>• Range Slider<br/>• Calendar<br/>• Date Picker<br/>• Time Field<br/>• Color Picker<br/>• Font Chooser"]
        subgraph Right[" "]
            direction TB
            Page["Title, description, Source<br/>the selected page"]
            Log["Event log"]
        end
        Props["Property panel"]
    end
    List --> Page
```

## Using it

- **Pick a page** in the list on the left, or type in **Search** to filter it by name or description. The last page you opened comes back the next time; it is stored apart from the Pushrod Showcase's.
- **Interact** with the widgets on the page. Every event they emit appears in the **event log**, including the extra widgets' own events, such as `PopoverOpened` and `PopoverClosed` with their reason, `DrawerCollapsed`, `DrawerExpanded`, and `DrawerResized` with the width, `CommandRun` with the command chosen and `PaletteClosed`, `ToolSelectionChanged`, `ToolActivated`, and `ToolDragStarted` with the item's index, `ItemsMoved` with the distance and `ViewChanged` with the zoom and offset, `SegmentActivated` and `SiblingChosen` from the breadcrumb bars, `MenuOpened` from the menu and split buttons, `SegmentSelected` and `SegmentToggled` with the segment's index from the segmented controls, `LineActivated` with the line's number from the log view, `LinkActivated` with the URL from the rich text view, `PropertyChanged` with the name and old and new values from the property grids, and `PropertyRefused` with the name and the text that was not valid.
- **Click a widget** to show its properties in the **property panel**, and change them live.
- **Source** shows the page's `build` function: the code that made what you see.

## Pages

| Page | What to try |
|---|---|
| [Canvas View](canvas-view.md) | As in the mockup: **Load**, **Filter**, **Sort**, and **Save** boxes joined by right-angled connectors on a dotted grid, and a standard **Run** button as a fifth item. **Click** a box to select it (a black handle appears at each corner); **Shift-click** or **Ctrl-click** another to add it. **Drag on empty space** to draw a dotted rubber band around Filter and Sort. **Drag** a selected box: the whole selection follows, snapping to the grid, and the connectors follow it; the **arrow keys** nudge it by a grid step. Turn the **wheel** to scroll, hold **Ctrl** and turn it to zoom around the pointer, and drag with the **middle button** (or hold **Space** and drag) to pan. Click **Run**: it is selected, not pressed. Untick **Snap to grid** to move freely, tick **Line grid** for lines instead of dots, **Scroll bars** to show them, and **Outline drag** to move dotted outlines instead of the items. **Reset view** returns to actual size at the top left. The line at the bottom of the page reports the last selection, move, or view change. |
| [Command Palette](command-palette.md) | Press **Ctrl+Shift+P** on any page: the palette opens at the top of the window listing six sample commands (and the showcase's **Toggle drawers**), with **Bring to Front** dimmed. Type **sa**: Save All, Save As…, and Select All remain, with the matched letters bold and underlined. Press **Down** and **Return** to run Save As…; run a few and reopen it to see them first. Type **@** to list sample forms instead. **Escape** closes it. The line at the bottom of the page reports the last command. |
| [Drawer](drawer.md) | A **Project** drawer on the left (as in the mockup), an **Inspector** drawer on the right, and an **Output** drawer along the bottom. Click a drawer's **arrow** to collapse it to a strip, and the **strip** to bring it back at its width. **Drag a divider** to resize a drawer. Press **Ctrl+D** (the extra showcase's "Toggle drawers" action) to toggle all three; they slide open and closed. Check **Reduce motion** to make them open and close at once. The line at the bottom of the page reports the last drawer event. |
| [Popover](popover.md) | Click a **▼** button to open its popover; close it with **Escape**, a **click outside**, the **▼** button again, or **Done**. Tick **Modal** and outside clicks do nothing until it closes. The lower field's taller popover opens **above** its button when the window has no room below; make the window shorter to see it flip. The line at the bottom of the page says where each popover opened and why it closed. |
| [Property Grid](property-grid.md) | On the left, the mockup's **SaveButton** properties under **Identity**, **Appearance**, and **Behavior**, with **Text** and **Default** in bold because they differ from their defaults. **Click** the Text value, type, and press **Return** to commit (or **Escape** to cancel); click the **Background** value and type a hex color such as **#FF8000**; click **Align** to choose from its list; click a **check box** to toggle it; type **50** into **Opacity** (a custom percentage editor). **Click a header** to collapse it, **drag the divider** to resize the columns, and select a row and press **Delete** to reset it to its default. On the right, a grid inspecting the **Save** button below it through property introspection: change its **width** or **enabled** and the button follows. The line at the bottom of the page reports the last change, with the old and new values. |
| [Tool Palette](tool-palette.md) | As in the mockup: a two-column **tool box** in Select mode with the arrow selected; click a tool to select it (it turns black), rest the pointer on one to see its name as a tooltip, or click the palette and use the **arrow keys** and **Space**. Next to it, a **Shapes** grid in Click mode: each click reports the tool, nothing stays selected; type in the **field** above it (try **rect**) to narrow it, and tick **Wider** to see it reflow from two columns to four. On the right, Chassis's **widget palette**, a list in Drag mode: **drag** Button onto the **Form**, and a dotted outline with its name follows the pointer. The line at the bottom of the page reports the last selection, click, drag, or drop. |
| [Breadcrumb Bar](breadcrumb-bar.md) | The path to a widget in a form, in a wide bar and in a narrow one that collapses its leading segments into **…**. Click a **segment** to cut the path there, a **separator** to pick another item at that level, or **Tab** to a bar and use **Left**, **Right**, **Return**, and **Down**. **Reset** restores both paths, and the line at the bottom of the page reports the last choice. |
| [Log View](log-view.md) | The mockup's build output: a plain line, a **warning** (triangle and bold) and an **error** (square and bold). Click **Info**, **Warning**, or **Error** to append a line and watch the view follow the tail. **Scroll up** with the wheel: it stops following and a **Jump to end** button appears; click it to follow again. **Double-click** a line to report it on the status line and in the event log, **click** and **Shift-click** to select, and press **Ctrl+C** to copy. **100,000 lines** appends a burst; only the latest 5,000 are kept. **Clear** empties the view. |
| [Menu Button](menu-button.md) | The mockup's **Sort by** menu button and **Save** split button. **Click** Sort by and choose an item; click **Save** to run the default action, or its **arrow** for Save As… and Save a Copy…, shown with their shortcuts. **Tab** to a button and press **Space** or **Alt+Down**. The line at the bottom of the page reports what was chosen. |
| [Segmented Control](segmented-control.md) | As in the mockup: a **Day / Week / Month** switch, **B / I / U / S** toggles, and a switch with **Month** disabled, then a row of segments with icons. **Click** a segment, or **Tab** to a control, move with the **arrow keys**, and press **Space**. The line at the bottom of the page lists what is on. |
| [Stepper](stepper.md) | As in the mockup: a level field with its arrows, one at its maximum with the up arrow disabled, and a page number followed by "of 12". **Click** or **hold** an arrow, or type a number in a field. The line at the bottom of the page shows the value stepped to. |
| [Dial](dial.md) | As in the mockup: a volume dial and a disabled one, with a wrapping angle dial between them. **Drag** up or down, **drag** around the rim, turn the wheel, or use the arrow keys. The line at the bottom of the page shows the value turned to. |
| [Level Indicator](level-indicator.md) | As in the mockup: disk levels that are normal, past the warning, and past critical, **4 of 5** segments, an editable row of segments, and a disabled bar, then text **inside** and **beside** a bar. **Click** a segment of the editable one, or **Tab** to it and use the **arrow keys**. The line at the bottom of the page shows the value set. |
| [Sparkline](sparkline.md) | As in the mockup: **Orders**, **Returns**, and **Signups** rows, each a trend on one scale from 0 to 12 with the last point marked; beside them **bars**, and a line with its **smallest** and **largest** values boxed and a dashed **target**; below, the same trends drawn in a table's cells. **Click** a row of the table to see the line turn white. |
| [Pagination](pagination.md) | A pagination on its **first page**; below, a table of 500 sample records shown a page at a time, starting on page 5 of 20. **Click** a page or an arrow and the table follows; type another number in **Rows per page** and press Return to change the size of a page. |
| [Rating](rating.md) | As in the mockup, **three of five** stars; then half steps, a read-only average of 3.5, ten stars, and a disabled rating. **Point** at a star to preview it, **click** it, or **Tab** to a rating and use the **arrow keys**. The line at the bottom of the page shows the value set. |
| [Range Slider](range-slider.md) | As in the mockup: a slider from **20 to 70**, one whose thumbs keep a gap of 5, a span of years with ticks, and a disabled one. **Drag** a thumb or the filled span, or **Tab** to a thumb and use the **arrow keys**. The line at the bottom of the page shows the values set. |
| [Calendar](calendar.md) | As in the mockup: November 2026 with the **24th** chosen and dots under two days, and a range from the **9th to the 13th**; then one limited to the 5th to the 20th, and one with the real date and weeks from Monday. **Click** a day, **Shift+click** to end the range, press the arrows beside the title, or **Tab** to a calendar and use the **arrow** and **page keys**. The line at the bottom of the page shows what was chosen. |
| [Date Picker](date-picker.md) | As in the mockup: a **Due** field holding 11/24/2026, today being the 25th; one that writes the day first and allows only the 5th to the 20th; and an empty one. **Type** a date, press **Up** or **Down** on the part under the caret, or open the calendar with the button and **click** a day. The line at the bottom of the page shows the date set. |
| [Time Field](time-field.md) | As in the mockup: a **Start** field at 09:30 AM stepping a quarter of an hour, and a **When** date-time field; then a 24-hour field with seconds and a disabled one. **Click** a part, press **Up** or **Down** or the arrows, or **type** digits. The line at the bottom of the page shows the value set. |
| [Color Picker](color-picker.md) | As in the mockup: a **Fill** well holding green, with red among its recent colors; then a **Line** well, a disabled one, and a picker on the page itself with hue, saturation, and value sliders. **Click** a well and choose a swatch, **drag** a slider, or **type** a number or a hex color; **drag** the color of one well onto another. The line at the bottom of the page shows the color set. |
| [Font Chooser](font-chooser.md) | As in the mockup: a **Font** button showing Sans 11; then a disabled one, and a chooser on the page itself with Serif 14. The families are fonts of your system, or the built-in one where it has none. **Click** the button, **type** in the filter, and **click** a family, a style, or a size; **type** another size, or another sample text. The line at the bottom of the page shows the font set. |
| [Path Field](path-field.md) | As in the mockup: a **Folder** field holding /home/user/projects, marked **Folder not found** where there is no such folder; a **Source** file field that completes names; and a **Save as** field. **Type** a path, press **…** to browse, or **drop** a file or folder on a field. The line at the bottom of the page shows the path set. |
| [Token Field](token-field.md) | As in the mockup: a **Tags** field holding rust, gui, and widgets, with suggestions and no duplicates; and a **To** field that takes only addresses, ended by a comma or a semicolon. **Type** `sd` to see the suggestions, and press **Return**, **Tab**, or a comma; press **Backspace** twice, or **click** an x, to remove a token; **drag** a token to move it. Add more to see the field wrap. The line at the bottom of the page shows the tokens. |
| [Tree View](tree-view.md) | The mockup's folders, whose items can be moved; two projects with **Name**, **KB**, and **Kind** columns; and numbers that are made only as they are opened. **Click** a triangle, or press **Right** and **Left**; press `*` to open everything. **Drag** q4.txt up below Documents to see the line, and drag it sideways to change its level. **Shift-click** and **Ctrl-click** files to select several, **click** a header to sort, and **drag** its edge to resize the column. The line at the bottom of the page shows what was opened, closed, activated, or moved. |
| [Check List](check-list.md) | The mockup's folders under **Include all**, and a longer list of features that scrolls, one of them partly checked. **Click** a box, or select rows and press **Space**; **click** the header's box to check or clear them all. The line at the bottom of the page shows what changed. |
| [Accordion](accordion.md) | The mockup's tool box, one section at a time, beside one that lets several stay open. **Click** a header, or focus one and use **Up**, **Down**, **Space**, or **Return**. **Layers** scrolls. The line at the bottom of the page names the section you opened. |
| [Sidebar](sidebar.md) | The mockup's settings window: **click** an item, or focus the list and use **Up** and **Down**, and the page beside it changes. A second sidebar has a **filter field** over a list that scrolls; type **tr** to leave Trash and Travel. The line at the bottom of the page names the item you chose. |
| [Input Dialog](input-dialog.md) | **New Folder...** asks for a name, with **OK** disabled while it is blank; **Print...** asks for a number of copies; **Paper...** for a paper size. **Return** chooses OK and **Escape** cancels. The line at the bottom of the page shows the answer. |
| [Progress Dialog](progress-dialog.md) | **Export...** writes 40 pretend pages and shows the time left; **Prepare...** is busy until it knows how much work there is; **Quick Task** ends before a dialog would appear. **Cancel** stops the task. The line at the bottom of the page shows how it ended. |
| [Task Dialog](task-dialog.md) | **Save changes...** offers **Save** and **Don't save** with a "Don't ask again" box and **Cancel**; **Open file...** reports an error: **click Details**, then **Copy**. The line at the bottom of the page shows the choice. |
| [Toasts](toasts.md) | A button for each kind: **Save** and **Delete** (as in the mockup, **Delete** offers **Undo**), **Export**, **Check Disk**, and **Upload**. **Point** at a toast to keep it, show four to see the oldest leave, and press **F8** to go to the newest with the keyboard. The line at the bottom of the page shows why the last one closed. |
| [Recent Files](recent-files-menu.md) | The mockup's **File** menu: open **Open Recent** and **click** a file, or press its number; it moves to the top. `old-demo.prsc` does not exist, so it is dimmed, and the two `settings.prsc` files show their paths. **Clear Menu** empties the list until the page is opened again. The sample files are empty ones in the temporary directory. The line at the bottom of the page shows the file chosen. |
| [Editable List](editable-list.md) | The mockup's font folders, which must be absolute paths and may not repeat, and a longer list of ignored words. **Click +** and **type** a path, then press **Return**; **double-click** a row or press **F2** to edit it; select rows and **click -**, up, or down; **drag** a row to move it. The line at the bottom of the page shows the items. |
| [Rich Text View](rich-text-view.md) | The mockup's release notes: a **heading**, a paragraph with **bold** text, a bulleted list, a shaded **code block**, and an underlined **link**, then a rule and more to scroll to (a numbered list with `code` and *italic* text). **Click a link**: the status line and the event log report `LinkActivated` with its URL; tick **Open links in the browser** to have it open too. **Drag** across the text to select it, **Shift-click** to extend, and press **Ctrl+A** and **Ctrl+C** to copy. Scroll with the **wheel**, the **scroll bar**, or **Page Up**, **Page Down**, **Home**, and **End**. Use the property panel to make it narrower and watch the text rewrap. |
| [Drag Value](drag-value.md) | Four number boxes: **X** and **Y** positions, an **Opacity** from 0 to 100 shown as `50 %`, and an **Angle** with one decimal shown as `90.0°`. **Drag a number sideways** to change it; hold **Shift** for fine steps and **Ctrl** for coarse ones. **Click without dragging** (or Tab to a box and press **Return**) to type: try `12*4+2`, then **Return** to commit or **Escape** to cancel. The arrow keys step the value. The line at the bottom of the page reports the last change. |

## How it fits together

The extra showcase reuses the Pushrod Showcase's shell instead of copying it. `pushrod_showcase::shell::build_with` builds the same window around any page registry; the extra showcase passes its own pages, registers the standard and extra widgets, and sends the extra widgets' custom events to the event log.

```mermaid
flowchart TD
    Main["pushrod-extra-showcase<br/>main.rs"] --> Build["pushrod_extra_showcase::build"]
    Build --> Pages["pages::register_all<br/>(one page per extra widget)"]
    Build --> Shell["pushrod_showcase::shell::build_with"]
    Build --> Log["on_custom: PopoverOpened, PopoverClosed,<br/>DrawerCollapsed, DrawerExpanded, DrawerResized,<br/>CommandRun, PaletteClosed, ToolSelectionChanged,<br/>ToolActivated, ToolDragStarted, ItemsMoved,<br/>ViewChanged, SegmentActivated, SiblingChosen,<br/>LineActivated, MenuOpened, SegmentSelected,<br/>SegmentToggled, PropertyChanged, PropertyRefused to the event log"]
    Build --> Action["Toggle drawers action (Ctrl+D)"]
    Build --> Palette["Command palette (Ctrl+Shift+P)<br/>sample commands, @ forms"]
    Pages --> Shell
```

## Adding a page

Every new extra widget adds its page in the same pull request:

1. Add `pushrod-extra-showcase/src/pages/<widget>.rs` with a type that implements `pushrod_showcase::page::Page`: its `name`, `group` (`Group::Extra`), `description`, `widget_types` (such as `["extra.popover"]`), `build`, and, for interaction, `handle_event`.
2. Add one line to `pages::register_all` in `pushrod-extra-showcase/src/pages/mod.rs`.

The test `every_extra_widget_has_a_page` fails while a type that `pushrod_extra_widgets::register` adds has no page, and `every_page_is_in_the_extra_group_and_carries_source` checks that each page shows its source.
