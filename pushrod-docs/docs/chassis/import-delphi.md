---
sidebar_position: 6.86
title: Import Delphi and Lazarus forms
description: Open the forms of Delphi and Lazarus in Chassis, with their controls, layouts, menus, actions, and Pascal event handlers.
---

# Import Delphi and Lazarus forms

Chassis reads the forms of Delphi (`.dfm`) and Lazarus (`.lfm`), saved as text or as binary. The controls become Pushrod widgets where they were, aligned and anchored controls still follow the size of the form, and each event handler becomes an empty Rust function with its Pascal in a comment above it.

![The Import Form dialog on a Delphi form: the preview at the left shows a page control with two tabs and group boxes of text fields; the report at the right lists each control and the widget it became](/img/screenshots/chassis-import-delphi.png)

## Import a form

1. Keep the form's unit, its `.pas` or `.pp` file, in the same folder as the form.
2. Choose **File ▸ Import Form…** and the `.dfm` or `.lfm` file. For a whole program, run `chassis import old-program/ path/to/project`.
3. Look through the preview and the report, and click **Import**.

The dialog, the report, and the command are the same for every format: see [Import forms](./import-forms.md). To try it, use one of the [five sample forms](https://github.com/KenSuenobu/rust-pushrod/tree/main/examples/chassis/import/delphi) in the repository. They are from real programs, under their authors' licenses.

```mermaid
flowchart LR
    dfm[".dfm or .lfm: controls, menus, actions, pictures"] --> import[Import Form]
    pas[".pas beside it: the code of the handlers"] -.-> import
    import --> form[Form, menus, and images]
    import --> code["Handlers, with the Pascal as comments"]
    import --> report[Report]
```

A missing `.pas` file doesn't stop the import: the handlers are there without their Pascal, and the report says so.

## Controls

| Delphi and Lazarus | Pushrod | Notes |
|---|---|---|
| `TButton`, `TBitBtn`, `TSpeedButton`, `TToolButton`, `TToggleBox` | Button | An image button when a `TBitBtn` or `TSpeedButton` has a picture |
| `TLabel`, `TStaticText`, `TDBText` | Text | One line |
| `TEdit`, `TMaskEdit`, `TButtonedEdit`, date, file, and folder fields | Text field | |
| `TLabeledEdit` | Text field and text | The label is named after the field, such as `Edit1_Label` |
| `TMemo`, `TRichEdit` | Text field | One line: a form has no text area yet |
| `TComboBox`, `TComboBoxEx` | Text field | A form has no combo box yet: the list goes into the report |
| `TSpinEdit`, `TFloatSpinEdit`, `TEdit` with a `TUpDown` | Spin box | |
| `TCheckBox`, `TRadioButton` | Check box, Radio button | |
| `TGroupBox` | Group box | With what is inside it |
| `TRadioGroup`, `TCheckGroup` | Group box | With a button for each choice, such as `Size_1` and `Size_2` |
| `TListBox`, `TCheckListBox`, `TListView`, `TTreeView` | List view | A `TListView` with columns is a table view |
| `TStringGrid`, `TDrawGrid`, `TDBGrid` | Table view | Its columns; your code fills it |
| `TScrollBar`, `TTrackBar` | Slider | |
| `TProgressBar` | Progress bar | |
| `TPanel` | Panel | A frame when it has a border, and a boxed label when it has only a caption |
| `TScrollBox`, `TFlowPanel`, `TGridPanel` | Frame | |
| `TToolBar`, `TCoolBar`, `TControlBar` | Panel | |
| `TStatusBar` | Boxed label | With the texts of its panels |
| `TSplitter` | Panel | A plain bar, which can't be dragged |
| `TPageControl`, `TTabControl` | Tab view and panels | See [Page controls](#page-controls) |
| `TBevel`, `TShape` | Frame, or Separator for a line | A shape that is no rectangle is a placeholder |
| `TImage` | Image | |
| `TMainMenu`, `TPopupMenu` | A menu resource | See [Menus and actions](#menus-and-actions) |
| Dialogs, timers, image lists, data sets | | In the report, since they are nothing to see. Their handlers still become functions |
| Controls of other makers | A labelled placeholder | Titled with its type and name |

The `TDB` controls become the same widgets as the ones they are made from, without their data. Captions, colors, hints, and whether a control is enabled and visible come across too, and `&OK` keeps its access key. Everything else, such as fonts, is in the report with its value.

**Sizes.** A form drawn on a screen with more than 96 dots per inch is scaled down to 96, unless its `Scaled` is off. Pushrod's text is larger than Delphi's, so a control that is too small for its text gets a little more room where there is some, and the report says so under **Changed**.

## Align and anchors

The imported form resizes as the original did.

| In the original | In Pushrod |
|---|---|
| Everything in a container has an `Align` | Column and row layouts, in which the `alClient` control stretches |
| Some controls have an `Align`, and others are placed freely | [Anchors](../concepts/autoresizing.md) to the edges the control filled |
| `Anchors` to opposite edges, such as `[akLeft, akTop, akRight]` | Anchors to both, so the control stretches |
| `Anchors` to the right or the bottom | Anchors to it, so the control moves along |
| Lazarus's `AnchorSide`, which ties a control to another | Anchors to the edges it ends up following |

A form with panels at the top, left, and bottom becomes this:

```mermaid
flowchart TB
    form["Form: a column"] --> top["alTop"]
    form --> middle["Form_Middle: a row"]
    form --> bottom["alBottom"]
    middle --> left["alLeft"]
    middle --> client["alClient: stretches"]
```

Chassis adds the panel named `_Middle` to hold the row, and sometimes one named `_Space` where the original left a gap.

What has no match is under **Changed**: a control anchored to neither of two opposite edges, which Delphi keeps in the middle, stays where it is, and so does one whose anchors made it smaller as the form grew.

## Event handlers

A form names the method that each event calls. `OnClick = SaveClick` becomes the function `save_click`:

```rust
// Imported from SaveClick
pub fn on_save_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    save_click(state, ui);
}

// Imported from SaveClick
//     procedure TForm1.SaveClick(Sender: TObject);
//     begin
//       Orders.Post;
//     end;
pub fn save_click(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    
}
```

Several controls can name the same method, as in the original: each one's own handler only calls it. Write your code in the shared function.

| Delphi and Lazarus | Pushrod |
|---|---|
| `OnClick` of a button | Clicked |
| `OnClick`, `OnChange` of a check box or radio button | Toggled |
| `OnChange` of a field; `OnSelect` of a combo box | TextChanged |
| `OnEditingDone` | EditingFinished |
| `OnClick`, `OnSelectItem`, `OnSelectCell` of a list or grid | SelectionChanged |
| `OnDblClick` of a list or grid | Activated |
| `OnChange` of a spin box, slider, or track bar | ValueChanged |
| `OnChange` of a page control | SelectionChanged |
| `OnEnter`, `OnExit` | FocusGained, FocusLost |
| `OnKeyDown`, `OnKeyPress` | KeyPressed |

**An event with no match**, such as `OnCreate` of the form or `OnTimer`, gets its function too, such as `form_create`. Nothing calls it yet, and the comment says so. Call it from where it belongs, then take away its `#[allow(dead_code)]`.

Only the handlers' Pascal is copied. The rest of the unit stays in the `.pas` file. Chassis never translates or runs Pascal.

## Menus and actions

The form's main menu becomes a menu resource named after the form, such as `Form1Menu`, and each popup menu a context menu of its own. Labels, access keys, shortcuts, separators, and checked and disabled items come across. A form holds no menu bar, so add it in code, as [Menus](./projects-and-resources.md#menus) shows.

An action of a `TActionList` becomes a Pushrod action. Each button and menu item that used it gets:

- the action's name as its own action, such as `actSave`;
- the action's caption, hint, shortcut, and whether it is enabled, visible, and checked, unless it has its own.

Register an action of that name in your program, and call the function made from its `OnExecute`, such as `act_save_execute`, from it. A menu item without an action has its own name as its action name.

## Page controls

A form can't hold the pages of a tab view yet. So a page control becomes a panel, such as `PageControl1_Pages`, with a tab view that has only the tabs and, below it, a panel for each page. All the pages but the first are hidden.

Show the chosen page in the tab view's **SelectionChanged** handler. To work on a hidden page in the designer, turn off its `hidden` property.

## Pictures

The pictures of images and buttons become image resources of the project, as PNG files. BMP, GIF, JPEG, PNG, and icon files are read. Any other kind is reported. A button's `Glyph` often holds several pictures side by side, one for each state: only the first is used.

## Files that are refused

| Message | What to do |
|---|---|
| It is not a Delphi or Lazarus form | Choose a `.dfm` or `.lfm` file. Forms of FireMonkey (`.fmx`) are not read |
| It is damaged: line 12 … | Open the file in a text editor and look at that line, or save the form again in Delphi or Lazarus |
| It is damaged: it ends too early | The binary file is cut off: get another copy |

A form that inherits from another, or a frame placed on it, holds only what it changes. The report says what is missing: import the other form too.
