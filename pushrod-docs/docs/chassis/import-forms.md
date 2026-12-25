---
sidebar_position: 6.8
title: Import forms
description: Bring a form another tool saved into Chassis, with a preview, a report of what came across, and one undo step.
---

# Import forms

**File ▸ Import Form…** brings a form another tool saved into your project. You see the form as it will be, and a report of what came across, before anything changes.

![The Import Form dialog: the preview at the left shows a sign-in form with a labelled placeholder for a clock; the report at the right lists what was brought across, changed, and not supported; Import and Cancel are at the bottom](/img/screenshots/chassis-import-form.png)

## Import a form

1. Open a project, and choose **File ▸ Import Form…**.
2. Choose the file. To try it, use [`examples/chassis/import/login.form.json`](https://github.com/KenSuenobu/rust-pushrod/blob/main/examples/chassis/import/login.form.json) from the repository.
3. Look through the preview and the report. Choose a line of the report to read it in full below; if the file has several forms, the preview turns to that line's form.
4. Click **Import**, or press **Return**.

The form is added to the project and opens in the designer. The import is one undo step: **Undo** takes away every form of the file, with its handlers. Save the project to keep it.

A file that is damaged or too large is refused with a message, and the project stays as it was.

## The report

Everything in the original is in the form or in the report, under one of three headings:

| Heading | What it lists |
|---|---|
| **Brought across** | Each widget that has a match, with the properties and events that came with it |
| **Changed** | What is in the form but not as it was: a new name, a different size, or a widget moved out of one that holds none in Pushrod |
| **Not supported** | What is not in the form: widgets, properties, and events with no match, each with its value |

- **A widget with no match becomes a labelled placeholder**: a group box where the widget was, with its type and name as the title. Replace it with a widget of your own.
- **Positions stay fixed.** Every widget is where the original had it.
- **Names become usable IDs.** `Sign In` is `Sign_In`, and a name that is taken gets a number.

## Events

Each event with a match gets an empty handler in the form's file, with the original code in a comment above it:

```rust
// Imported from signInClick
//     if user == "" then
//       warn("Name?")
//     end
pub fn on_sign_in_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    
}
```

The code of an event with no match is kept as a comment at the end of the file. Original code is never run or compiled. A function the file already has is left alone.

## Suggest a layout

Imported widgets have fixed positions, so they do not follow the window's size. **Form ▸ Suggest a Layout** puts them in rows and columns:

```mermaid
flowchart LR
    fixed[Widgets at fixed positions] --> rows[Cut into rows]
    rows --> columns[Each row cut into columns]
    columns --> layout[Column and Row layouts]
```

It works on the selected group box, frame, or panel, or on the whole form when nothing is selected. The widgets stay close to where they were: larger gaps and indents become spacers. It is one undo step.

It does nothing, and the status bar says why, when two widgets overlap, when there are fewer than two, when the container has a layout already, or when its widgets come from a [base form](./designing-forms.md). It works on any form, not only an imported one.

## From the command line

`chassis import` imports a file, or every file in a folder and the folders in it, and saves the project:

```bash
chassis import login.form.json path/to/project
chassis import old-forms/ path/to/project
```

The project defaults to the current directory. The command prints the whole report:

```text
login.form.json: 5 brought across, 1 changed, 4 not supported
  Brought across (5)
      Login: the form
      UserLabel: label is a text, with text
```

A damaged file is reported and the others are still imported. The project is saved once, at the end. A project whose code cannot be generated, for example because a handler is not `pub`, is refused before anything is written. If only the new forms cause such a problem, they are saved, and the message says to fix it and run `chassis generate`.

| Exit code | Meaning |
|---|---|
| `0` | Every file was imported |
| `1` | Some files could not be imported |
| `2` | Nothing was imported: bad arguments, no file to import, or the project could not be loaded or saved. Also when the forms were imported but the code could not be generated; the message says which |

## Files Chassis reads

| Format | Files |
|---|---|
| Visual Basic 3 to 6 | `*.frm`, saved as text: see [Import Visual Basic forms](./import-visual-basic.md) |
| Delphi and Lazarus | `*.dfm` and `*.lfm`, text or binary: see [Import Delphi and Lazarus forms](./import-delphi.md) |
| GEM, Atari and PC | `*.rsc`: see [Import GEM resource files](./import-gem.md) |
| [Form outline](#form-outlines) | `*.form.json` |

A reader for Qt Designer files is planned, and uses the same preview, report, and command.

A file may be up to 4 MB, with up to 256 forms and 5000 widgets, up to 32 deep inside each other. A folder may hold up to 1000 files. Links in a folder are not followed, and folders whose names start with a dot are passed over.

### Form outlines

A form outline is a small JSON file, for tools whose own format Chassis does not read: a script can write one from anything.

```json
{
  "forms": [
    {
      "name": "Login",
      "width": 320,
      "height": 224,
      "widgets": [
        {
          "type": "button",
          "name": "SignIn",
          "x": 220, "y": 180, "width": 84, "height": 28,
          "properties": { "text": "Sign in" },
          "events": { "click": { "handler": "signInClick", "code": "signIn()" } }
        }
      ]
    }
  ]
}
```

Only `forms` and each widget's `type` are required. Positions are in pixels, from the widget or form the widget is in. Widgets inside a widget go in its `children`. An event's value may be `null`.

| `type` | Pushrod widget | Properties | Events |
|---|---|---|---|
| `button` | Button | `text` | `click` |
| `checkbox` | Check box | `text`, `checked` | `change` |
| `radio` | Radio button | `text`, `checked` | `change` |
| `label` | Text | `text` | |
| `textfield` | Text field | `text` | `change`, `commit` |
| `list` | List view | `items` (a list of texts) | `select`, `open` |
| `slider` | Slider | `min`, `max`, `step`, `value`, `vertical` | `change` |
| `number` | Spin box | `min`, `max`, `step`, `value`, `decimals` | `change` |
| `progress` | Progress bar | `max`, `value` | |
| `separator` | Separator | `vertical` | |
| `group` | Group box | `text` | |
| `panel` | Panel | | |

Every type also takes the properties `enabled`, `visible`, and `tooltip`, and the events `focus`, `blur`, and `key`.
