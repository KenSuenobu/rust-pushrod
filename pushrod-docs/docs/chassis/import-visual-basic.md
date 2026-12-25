---
sidebar_position: 6.85
title: Import Visual Basic forms
description: Open the forms of Visual Basic 3 to 6 in Chassis, with their controls, menus, pictures, and event procedures.
---

# Import Visual Basic forms

Chassis reads the forms of Visual Basic 3 to 6: `.frm` files saved as text. The controls become Pushrod widgets where they were, and each event procedure becomes an empty Rust function with its Basic in a comment above it.

![The Import Form dialog on a Visual Basic form: the preview at the left shows a chart area and a matrix of text fields inside a group box; the report at the right lists each control and the widget it became](/img/screenshots/chassis-import-vb.png)

## Import a form

1. Keep the form's `.frx` file, which holds its pictures, in the same folder as the `.frm` file.
2. Choose **File ▸ Import Form…** and the `.frm` file. For a whole program, run `chassis import old-program/ path/to/project`.
3. Look through the preview and the report, and click **Import**.

The dialog, the report, and the command are the same for every format: see [Import forms](./import-forms.md). To try it, use one of the [five sample forms](https://github.com/KenSuenobu/rust-pushrod/tree/main/examples/chassis/import/vb6) in the repository. They are from real programs, under their authors' licenses.

```mermaid
flowchart LR
    frm[".frm: controls, menus, and Basic"] --> import[Import Form]
    frx[".frx beside it: pictures, long texts, lists"] -.-> import
    import --> form[Form, menus, and images]
    import --> code["Handlers, with the Basic as comments"]
    import --> report[Report]
```

## Controls

| Visual Basic | Pushrod | Notes |
|---|---|---|
| `CommandButton` | Button | An image button when it has a picture |
| `Label` | Text | One line |
| `TextBox` | Text field | One line |
| `CheckBox`, `OptionButton` | Check box, Radio button | |
| `ListBox` | List view | With its items and kind of selection |
| `ComboBox`, `DriveListBox` | Text field | A form has no combo box yet: the list goes into the report |
| `DirListBox`, `FileListBox` | List view | Empty: your code fills it |
| `HScrollBar`, `VScrollBar` | Slider | The least value of an upright slider is at the bottom, not the top |
| `Frame` | Group box | With what is inside it |
| `PictureBox` | Frame | With what is inside it, and its picture as an image |
| `Image` | Image | |
| `Line`, level or upright | Separator | A slanted line is a placeholder |
| `Shape`, rectangle or square | Frame | Any other shape is a placeholder |
| `Menu` | A menu resource | See [Menus](#menus) |
| `Timer` | | In the report, with its interval, since it is nothing to see |
| Controls of other makers (OCX) | A labelled placeholder | Titled with its type and name, such as `MSComctlLib.Slider: Slider1` |

Captions, colors, tooltips, and whether a control is enabled and visible come across too, and `&OK` keeps its access key. Everything else, such as fonts, is in the report with its value.

**Positions and sizes** turn from twips into pixels, 15 to 1. Pushrod's text is larger than Visual Basic's, so a control that is too small for its text gets a little more room, and the report says so under **Changed**:

- A label, check box, or radio button is at least 20 pixels high, and a text field 24.
- A label, check box, or radio button whose text is too long is widened into the free space beside it. If there isn't enough, the report says that the text may be cut off.

## Event procedures

`Command1_Click` becomes the handler of the button's **Clicked** event:

```rust
// Imported from Command1_Click
//     Private Sub Command1_Click()
//         MsgBox "Hello, " & Text1.Text
//     End Sub
pub fn on_command1_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    
}
```

| Visual Basic | Pushrod |
|---|---|
| `Click` of a button | Clicked |
| `Click` of a check box or option button | Toggled |
| `Change` of a text box; `Change` and `Click` of a combo box | TextChanged |
| `Validate` of a text box | EditingFinished |
| `Click`, `DblClick` of a list | SelectionChanged, Activated |
| `Change`, `Scroll` of a scroll bar | ValueChanged |
| `GotFocus`, `LostFocus` | FocusGained, FocusLost: one handler, whose `focused` says which |
| `KeyDown`, `KeyPress` | KeyPressed |

Two procedures that become one event share its handler, with both in the comment.

**An event with no match**, such as `Form_Load`, `Timer1_Timer`, or `MouseMove`, gets a function too, named after the procedure: `form_load`. Nothing calls it yet, and the comment says so. Call it from where it belongs, then take away its `#[allow(dead_code)]`.

The rest of the form's code, such as its declarations and helper functions, is a comment at the end of the file. Chassis never translates or runs Basic.

## Control arrays

A control array becomes numbered widgets: `Digit(0)` and `Digit(1)` are `Digit_0` and `Digit_1`. They share one function, which gets the number as `index`, as in Visual Basic:

```rust
// Imported from Digit_Click
//     Private Sub Digit_Click(Index As Integer)
//         Total.Text = Total.Text & Digit(Index).Caption
//     End Sub
pub fn digit_click(state: &mut AppState, ui: &mut Ui<'_, AppState>, index: usize) {
    
}
```

Each widget's own handler only calls it. Write your code in the shared function.

## Menus

The form's menus become one menu resource named after the form, such as `Form1Menu`. A hidden menu, which Visual Basic programs open with `PopupMenu`, becomes a context menu of its own. Labels, access keys, shortcuts, separators, and checked and disabled items come across.

A form holds no menu bar, so add it in code, as [Menus](./projects-and-resources.md#menus) shows. Each command has the menu's name as its action name, such as `mnuOpen`. Its procedure is the function `mnu_open_click`: call it from the action of that name.

## Pictures

Pictures come from the `.frx` file and become image resources of the project, as PNG files. BMP, GIF, JPEG, and icon files are read. Metafiles (`.wmf`, `.emf`) are not, and are reported.

A missing or damaged `.frx` file doesn't stop the import: the report names each picture, text, or list that was in it. Put the file beside the form and import again to get them. Chassis reads only a `.frx` file in the form's own folder, of up to 16 MB.

## Files that are refused

| Message | What to do |
|---|---|
| It is in the binary format of early versions | Open the form in Visual Basic, save it with **Save As Text** chosen, then import it again |
| It is an Office form | Forms of Office macros have the same ending, but their controls are in another, binary file, which Chassis doesn't read |
| It is not a Visual Basic form | Choose a `.frm` file of Visual Basic |
