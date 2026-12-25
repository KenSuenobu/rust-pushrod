---
sidebar_position: 6.87
title: Import GEM resource files
description: Open the dialogs, menus, alerts, and icons of Atari and PC GEM resource files in Chassis.
---

# Import GEM resource files

Pushrod's look comes from GEM, and Chassis opens its resource files. It reads `.rsc` files of Atari GEM and PC GEM: each dialog becomes a form, with its radio groups, default button, and exit buttons.

![The Import Form dialog on a GEM resource file: the preview at the left shows a preferences dialog with two groups of radio buttons, a name field, an icon, and Cancel and OK buttons; the report at the right lists each object and the widget it became](/img/screenshots/chassis-import-gem.png)

## Import a file

1. Keep the file's names beside it: its `.hrd`, `.rsd`, or `.h` file, named like the `.rsc` file.
2. Choose **File ▸ Import Form…** and the `.rsc` file, or run `chassis import PREFS.RSC path/to/project`.
3. Look through the preview and the report, and click **Import**.

The dialog, the report, and the command are the same for every format: see [Import forms](./import-forms.md). To try it, use [`PREFS.RSC`](https://github.com/KenSuenobu/rust-pushrod/tree/main/examples/chassis/import/gem) from the repository, or `prefs_pc.rsc`, the same file as PC GEM writes it.

```mermaid
flowchart LR
    rsc[".rsc: trees, strings, icons"] --> import[Import Form]
    names[".hrd, .rsd, or .h beside it: names"] -.-> import
    import --> forms[Forms and menus]
    import --> resources["Strings, alerts, icons, and images"]
    import --> code["Clicked handlers for exit objects"]
    import --> report[Report]
```

## What becomes what

| In the resource file | In Chassis |
|---|---|
| A dialog tree | A form |
| A menu tree | A form, and its menu bar as a menu resource. The places for desk accessories are left out |
| `G_BUTTON` | Button. A check box when it is only selectable |
| An object with the radio button flag | Radio button. The buttons with one parent are a group |
| `G_STRING`, `G_TEXT`, `G_TITLE` | Text |
| `G_BOXTEXT`, `G_BOXCHAR` | Boxed label |
| `G_FTEXT`, `G_FBOXTEXT` | Text field when it is editable, with what comes before its `_` as a text beside it. Else a text or a boxed label |
| `G_BOX`, `G_IBOX` | Frame, panel |
| `G_IMAGE` | Image |
| `G_ICON` | Icon, with an icon resource that keeps its mask |
| A free string | A string resource |
| A free string such as `[2][Really quit?][OK\|Cancel]` | An alert resource |
| A free image | An image resource |
| `G_USERDEF`, `G_CICON` (color icons), and unknown types | A labelled placeholder |

The flags of an object say what it does:

| Flag | In Chassis |
|---|---|
| `DEFAULT` | The button that **Return** chooses |
| `EXIT` | A button or icon that closes its dialog, with a `Clicked` handler |
| `TOUCHEXIT` | A button or icon with a `Clicked` handler. A radio button or check box gets a `Toggled` handler |
| `EDITABLE` | A text field |
| `HIDETREE`, and the `DISABLED` state | Hidden, disabled |

An extended object type, as Interface and MyDials used, is listed in the report on its widget, such as `CANCEL: ExtendedType = 18`. So are states with no match in Pushrod, such as `Crossed` and `Shadowed`, the characters a field accepts, and colors or fill patterns other than black on white: Pushrod draws the widgets flat.

## Positions

GEM places objects in characters, with a pixel offset. A character becomes 9 by 20 pixels, which holds a line of Pushrod's text. A widget whose text still doesn't fit is widened into the free space beside it, and the report says so.

## Names

A `.rsc` file has no names. Chassis takes them from the first of these files it finds beside it:

| File | Written by | What is read |
|---|---|---|
| `.hrd` | Interface | Names of trees, objects, free strings, and images |
| `.rsd` | Editors with the older Digital Research layout | The same, with names of up to 8 characters |
| `.h` | Every editor, for C programs | `#define` lines whose comment says what the number counts |

An `.h` line needs its comment, such as `/* form/dialog */`, `/* BUTTON in tree PREFS */`, `/* Free string */`, or `/* Alert string */`. Lines without one are not used, and the report says how many there are. Without a name file, forms are `Dialog_1`, `Menu_2`, and so on.

Menu shortcuts such as `^O` become `Ctrl+O`. The Atari's Alternate and Shift signs become `Alt` and `Shift`.

## Limits

The extended format, for files over 64 KB, and color icons are not read. A file may have up to 1000 free strings and 1000 free images, and an alert up to three buttons. A damaged file gives a message and changes nothing.
