---
sidebar_position: 6
title: The inspector
description: The Chassis inspector drawer and its property grid, which shows and edits the selected widget, the form, or its layout settings, renames a widget with its handlers, binds a property to another as a line of Rust, and collapses with F4.
---

# The inspector

The inspector is the drawer on the right of the Chassis window. It shows what you have selected and leaves the form uncovered: it is a drawer, not a callout, so it stays open between selections and has room for long lists.

![The Chassis window with the OK button of ContactDialog selected; the inspector on the right shows its name, OkButton, its type and ID, and its tabs, with the property grid open](/img/screenshots/chassis-designer.png)

## What it shows

From the top:

1. The widget's **name**, such as `OkButton`.
2. Its **type**, **ID**, and **registry type name**, such as `Button · ID 11 · pushrod.button`.
3. Three tabs, **Properties**, **Events**, and **Assistant**. Properties holds the property grid (below); Events lists every event of the selected widget with its handler (see [Events and code](./events-and-code.md#the-events-tab)), and names the handler the Code tab's caret is in. Assistant opens the [chat](./assistant.md#chatting-inside-chassis) over the inspector; its **×** comes back to Properties.

A selected List View or Table View also has a **Sample Data** section: see [Sample data](./sample-data.md).

## What it follows

| You are in | The inspector shows |
|---|---|
| The Designer, a widget selected | That widget |
| The Designer, nothing selected | The form's own properties |
| The Code tab, the caret inside a widget's handler | That widget, which is also selected, on the Events tab |
| The Code tab, the caret inside another function | That function |

The inspector switches to **Events** while the Code tab is active, and back to the tab it had when you return to the Designer. See [Events and code](./events-and-code.md).

While your application runs, the drawer can also show one of its widgets: see [Live inspector](./live-inspector.md).

```mermaid
flowchart LR
    select[Designer selection] --> target[Inspector target]
    caret[Code caret] --> handler[Handler at the caret, and its widget] --> target
    none[Nothing selected] --> form[The form] --> target
    target --> show[Name, details, tabs]
```

## The property grid

The **Properties** tab lists every property of the selected widget, label on the left and value on the right, grouped under headers you can collapse. Nothing is selected? It shows the form's own properties. Several widgets selected? It shows the properties they share (see [Several widgets at once](#several-widgets-at-once)). The Code tab's caret in a function that is no widget's handler? It is empty.

![The property grid for a selected OK button](/img/screenshots/chassis-property-grid.png)

| Header | What is under it |
|---|---|
| **Identity** | The widget's `name` (see [Names and IDs](#names-and-ids)) and its `text`, `title`, or `label` |
| **Layout** | `x`, `y`, `width`, `height` |
| **Behavior** | `hidden`, `enabled`, `tooltip`, `cursor`, `state`, the behavior flags as check boxes, and the type's true-or-false values |
| **Appearance** | `color`, fonts, and the type's other colors |
| The type's name, such as **Button** or **Rating** | The type's own properties that fit no header above |
| **Row Layout**, **Column Layout**, **Form Layout** | A selected layout's own settings (see below) |
| **In Row**, **In Column**, **In Form** | The selection's settings inside its parent's layout (see below) |

When the rows are taller than the inspector, a scroll bar shows on the right of the grid by itself; the wheel and the scroll bar scroll the rows, and the scroll bar hides again once they fit.

The rows come from Pushrod's property introspection, so any widget appears, including widgets from another library such as `acme.rating`. Values changed from the type's defaults are drawn in bold.

### Editing a value

Click a value to edit it. For text and numbers, type and press **Return**: a click puts the caret at the end of the old value, and a **double-click** selects the word or number under the pointer, so typing replaces it. Or pick from the list for an alignment, or click a check box. The change shows on the form at once, is written to the resource file, and is one step for **Edit ▸ Undo** (Ctrl+Z) and **Redo** (Ctrl+Y). **Escape** cancels an edit; **Delete** sets a value back to its default.

Some rows can't be edited:

- `name` of the form itself: rename a form in the project drawer.
- `x` and `y` of the form itself, which the designer places.
- `x`, `y`, `width`, and `height` of a widget inside a layout, which the layout sets.

### Several widgets at once

Select several widgets (**Shift+click**, or drag a selection rectangle around them; see [Designing forms](./designing-forms.md)) to set a property on all of them in one go, such as the same font or color on a row of buttons.

- **Only the properties they all share are listed:** same name, same header, and same kind of value. A property only some of them have, such as the **In Row** settings of a widget inside a row next to one placed by position, is left out.
- **A value that differs among them is blank.** A check box is empty, a color has no swatch. A value they all have is shown as usual.
- **One edit sets the value on every selected widget,** on the form at once and in the resource file. It is one step for **Edit ▸ Undo**, which gives each widget its own value back.
- **Read-only on one, read-only on all:** if one of them sits inside a layout, `x`, `y`, `width`, and `height` can't be edited.
- **Edited one widget at a time:** `name` (each widget has its own), icons (the icon picker), and a list's **Generate sample...** button are not shown.

```mermaid
flowchart LR
    selected[Several widgets selected] --> shared[Rows every one has]
    shared --> same{Same value on all?}
    same -->|yes| shown[Value shown]
    same -->|no| blank[Value blank]
    shown --> edit[Edit]
    blank --> edit
    edit --> all[Set on every selected widget]
    all --> step[One undo step]
```

### Names and IDs

A widget's name becomes Rust identifiers when you save:

| In | `OkButton` becomes |
|---|---|
| The generated IDs, `src/generated/ids.rs` | The constant `OK_BUTTON` |
| The form's handler file | Handlers such as `on_ok_button_clicked` |

To rename a widget, **click its `name`**, type the new one, such as `SaveButton`, and press **Return**. Its constant becomes `SAVE_BUTTON`, its handlers become `on_save_button_...` in the form's code, its [property bindings](#binding-a-property) name `SAVE_BUTTON`, and **Save** writes both, with their wiring. It is one step for **Edit ▸ Undo** in the Designer, which renames them back.

A name that would break the build is refused: it is marked, nothing changes, and the status bar says why.

![The inspector after OkButton was given the name of the Cancel button: the name row still says OkButton and is marked with a red bar and a red label](/img/screenshots/chassis-name-refused.png)

| Status bar | What to do |
|---|---|
| `` `ok_button` cannot be a name: use a capital letter, ... `` | Use UpperCamelCase: a capital letter, then letters and digits. |
| `Another widget on this form is named OkButton` | Choose another name. Widgets on different forms can have the same one. |
| `OkButton and OK_BUTTON would both be the constant OK_BUTTON` | Choose a name that differs in more than its capitals and underscores. |
| `main_window.rs already has on_save_button_clicked: ...` | Rename or remove that function in the Code tab, or choose another name. |
| `Fix the syntax errors in main_window.rs, then rename the widget` | Correct the code, then try again. |

Chassis changes the names of the handlers, never what is inside a function. If the form's code still uses an old name, such as `ids::main_window::OK_BUTTON` or a call to `on_ok_button_clicked`, the status bar says `Line 18 of main_window.rs still uses OK_BUTTON`: change it there. Chassis does not look in your other files, such as `src/main.rs`.

Renaming handlers starts the Code tab's own undo history again, so undoing in the code can't separate a widget from its handlers.

The widget's **numeric ID**, such as `ID 11` under its name at the top of the inspector, never changes and can't be edited.

```mermaid
flowchart LR
    typed[New name] --> valid{Valid and unique?}
    valid -->|no| refused[Marked; the status bar says why]
    valid -->|yes| step[One undo step]
    step --> symbol[The widget's name]
    step --> handlers[Its handlers in the form's code]
    symbol --> save[Save: ID constant and wiring]
    handlers --> save
```

### Binding a property

Keep a label in step with a slider, or enable a button while a check box is on, without typing code. Each property row of the selected widget has a **bind button**: a small link mark at the right of its name, in gray.

1. Select the widget that follows, such as the label `VolumeLabel`, and click the bind button of its `text` row.
2. The **Bind** dialog asks what it follows: the **Source** widget, such as `VolumeSlider`, its **Property**, such as `value`, and a **Converter**. It lists only what fits: the source's properties whose values the converter can carry to the target, and the converters that fit them.
3. Click **Bind**, or press **Return**. The dialog shows the line of Rust it writes.

| Converter | Carries | Example |
|---|---|---|
| **as is** | A value of the same kind (a whole number also fits a fractional one) | A check box's `checked` to a button's `enabled` |
| **not** | True or false, the other way round | A check box's `checked` to a label's `hidden` |
| **number to text** | A number, as text such as `4` or `2.5` | A slider's `value` to a label's `text` |

The form file does not change: the binding is Rust, one line in the form's handler file, in a function Chassis adds the first time ([decision 1](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/decisions/0001-the-form-describes-rust-decides.md)). It uses Pushrod's [property bindings](../events/property-bindings.md), and the generated wiring calls it, so the binding works as soon as the project is built:

```rust
/// The form's property bindings, one per line.  Chassis writes them from the inspector's
/// bind buttons, and never changes a line you have changed.
pub fn bind_properties(
    engine: &mut pushrod::engine::Engine<crate::AppState>,
    form: &pushrod::form::FormHandle,
) -> Option<()> {
    #[allow(unused_imports)]
    use crate::generated::{convert, ids::main_window::*};

    engine.bind(form.widget(VOLUME_SLIDER)?, "value", form.widget(VOLUME_LABEL)?, "text").transform(convert::number_to_text).build();

    Some(())
}
```

- **Bound properties are marked.** Their link mark is drawn in black, read back from the code, so it is there again when you open the project later.
- **Bind again** to change a binding: its line is replaced. **Unbind** in the dialog takes the line out. Either is one step for **Edit ▸ Undo**.
- **Renaming either widget keeps the binding.** The line follows the new constant, as handlers follow a renamed widget (see [Names and IDs](#names-and-ids)).
- **A line you changed is yours.** Chassis reads a line as its own while it says what Chassis writes, however it is spread over lines (as `cargo fmt` leaves it). Change it in any other way, such as with your own `.transform(...)`, and Chassis still marks the property but never changes or removes the line: the dialog says `Line 14 of main_window.rs was changed in code: change the binding there`. Rename a widget it names, and the line keeps the old constant: the status bar says where, and the build stops on it instead of the binding quietly doing nothing.
- One widget at a time, and it must have a name: the line names its constant. The form itself, and several widgets selected at once, have no bind buttons.

The source is another widget's property. Binding to a field of your application state is not offered: write that in your handlers.

```mermaid
flowchart LR
    button[Bind button] --> dialog[Source, property, converter]
    dialog -->|Bind| line[One line of Rust in the form's code]
    dialog -->|Unbind| gone[The line is removed]
    line --> wiring[Generated wiring calls bind_properties]
    line --> mark[Link mark in the inspector]
    rename[Widget renamed] --> line
    edited[Line changed by hand] -.->|never overwritten| line
```

### Typed editors

Each kind of property has its own editor, and only a valid value can be applied. A value that isn't valid is **marked**: a red bar at the left of its row and its name in red. It is not applied, nothing changes on the form, and no undo step is added. After **Return** the field stays open so you can correct it; **Escape** gives up.

| Kind | Editor | What it accepts |
|---|---|---|
| Text (`text`, `tooltip`, ...) | A text field | Any text, or `@strings.NAME` to use one of the project's strings |
| Position and size (`x`, `y`, `width`, `height`) | A drag value | Drag the number sideways (Shift for fine steps, Ctrl for coarse), or click and type a number or arithmetic such as `12*4+2`. Sizes can't go below `0` |
| Other whole numbers | A number field | Whole numbers; values outside the range are clamped into it |
| Behavior flags | Check boxes, grouped under **Behavior** | **Default**, **Cancel**, **Toggle**, **Focusable**, **Dismisses dialog**, **Activate on press**, **Exclusive** |
| Other true-or-false values (`hidden`, `enabled`, ...) | A check box | On or off |
| Enumerations (`cursor`, alignments) | A choice button | One of the listed names |
| Colors | A swatch and a hex field | `#RRGGBB`, or `#RRGGBBAA` when not opaque |
| Fonts (`font`) | A choice button | A registered font at a listed size, such as `Open Sans 14` |
| Icons (`icon`, a name ending in `_icon`, and an Image Button's `image`) | The [icon picker](#the-icon-picker) | `icon:NAME`, `@images.NAME`, `@icons.NAME`, or nothing |
| Other images (`path`, `selected_image`, ...) | A choice button | `@images.NAME` or `@icons.NAME`: the project's images, then its icons |

The behavior flags are the widget's `behavior` property, one check box per flag: **Default** is activated by Return, **Cancel** by Escape, **Toggle** stays pressed after a click, and so on.

#### Referring to resources

Text and images can refer to a project resource instead of holding a value:

- Type `@strings.OK_TEXT` in a text value to use the string `OK_TEXT`. The form shows the string's text, and follows it when the string changes in the **Strings** editor. A name that isn't one of the project's strings is marked and not applied. Type plain text to stop using the string.
- Choose `@images.LOGO` or `@icons.SAVE` for an image value to use that image or icon's picture, from its list or in the icon picker.

The resource file stores the resource's ID, so renaming the resource keeps the reference. The grid shows the reference (`@strings.OK_TEXT`), and the form shows what it refers to.

```mermaid
flowchart LR
    typed[Typed or chosen value] --> valid{Valid for its editor?}
    valid -->|no| marked[Marked, not applied]
    valid -->|yes| ref{A reference?}
    ref -->|"@strings / @images / @icons"| id[Stored as the resource's ID]
    ref -->|plain value| value[Stored as the value]
    id --> surface[The form shows the string or picture]
    value --> surface
```

### The icon picker

Click an icon property, such as an Image Button's `image`, to choose its picture from a grid. There is no name to type.

![The icon picker open over the Chassis window: a search field above a grid of the bundled icons, the pointer on the save icon with the tooltip save (bundled), and the None, previous, next, and Cancel buttons](/img/screenshots/chassis-icon-picker.png)

- The grid lists the icons of the project's [image lists](../forms/image-lists-and-icons.md), then the bundled `pushrod-icons` set, then the project's images and icons that have a picture. **Rest the pointer** on one to see its name.
- **Search icons** narrows the grid to names that contain what you type, ignoring case. The `<` and `>` buttons turn the pages.
- **Click an icon** to set the property. The form shows it at once.
- **None** clears the property. **Cancel**, or Escape, changes nothing.

Choosing a **bundled** icon adds it to the project's image list `ICONS` (16 pixels, monochrome), which is made if there is none, with its 1x and 2x images `ICON_SAVE` and `ICON_SAVE_2X`. Only the icons you choose are added, and choosing one again adds nothing. Choosing another icon leaves the earlier one in the list, because your code may name it. If `ICONS` is a list of another size or colors, `ICONS_2` is used; if a list already has a different `save`, the icon is added as `save-2`.

The property holds `icon:save`, and the form loader installs the file's image lists, so your application shows the icon without any code. The pick is one step for **Undo** and **Redo**, including what it added to the project.

```mermaid
flowchart LR
    click[Click the icon property] --> grid[Search the grid]
    grid -->|bundled icon| list[Added to the ICONS image list]
    grid -->|list icon, image, or None| set[Property set]
    list --> set
    set --> form[The form shows the icon]
```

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

The property grid lives in `chassis::inspector::grid`, built on the extra-widgets `PropertyGrid`. `DesignedProperties` is its `PropertySource`: it lists the introspected properties under the headers `category_of` chooses, plus `layout_rows` and `in_layout_rows`. Each committed edit becomes an `InspectorEdit` on the undo stack, which writes the value to the object in the resource file (`edit_record`, which uses `record_change` for plain values) and to the widget on the surface. With several widgets selected, the `Snapshot` holds the others in `others`, `shared_rows` keeps the rows they share and marks differing ones `mixed` (the extra-widgets `GridProperty::mixed`), and one `InspectorEdit` lists every changed object in `objects`, each with its value before.

Bindings live in `chassis::inspector::bindings`: `read` finds the bindings in a form's code (`FoundBinding`, `edited` when the line was changed by hand), `set` and `remove` write and take out a `Binding`'s line, `rename` follows a renamed widget, and `convert_source` is the generated `src/generated/convert.rs` with each `Converter`. `chassis::inspector::bind_dialog` holds the dialog: `marks` says which rows have a bind button and which are linked (the extra-widgets `PropertyGrid::set_bindable` and `set_linked`), `open` answers the grid's `PropertyBindRequested`, and `BindingEdit` is the undo step. `chassis::codegen::wiring::has_bindings` tells the wiring to call `bind_properties`.

Names live in `chassis::inspector::names`. `check_name` says whether a widget can have a name, `NameEditor` is the text editor registered on the grid as `NAME_EDITOR`, and `rename` pushes a `RenameWidget`, the undo step that changes the ID symbol and the handlers.

The typed editors live in `chassis::inspector::editors`. `editor_of` chooses each row's `PropertyEditor` from the property and the resource file's names (`ResourceNames`); `flag_rows` lists the behavior flags (`FLAGS`); `Reference` reads, checks, and stores `@strings.`, `@images.`, and `@icons.` references; and `ResourceTextEditor` is the text editor registered on the grid as `TEXT_EDITOR`. Icon properties use the grid's `PropertyEditor::Picker` instead: `chassis::inspector::icon_picker` holds the dialog, `is_icon_property`, `choices`, and `add_bundled`. The grid itself marks values that aren't valid (`PropertyGrid::invalid`) and provides the drag value editor (`PropertyEditor::Drag`).
