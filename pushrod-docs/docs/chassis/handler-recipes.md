---
sidebar_position: 7.5
title: Handler recipes
description: The Recipes button in Chassis's Code tab inserts a small, explained task into a handler (show a message, open a file into a text area, fill a list from a Vec), with the form's widget names filled in; and how to add a recipe.
---

# Handler recipes

You may know what a handler should do but not how to say it in Rust and Pushrod. A **recipe** is a small task, explained, that Chassis inserts into a handler for you. Examples are showing a message, asking a yes or no question, opening a file into a text area, and filling a list from a `Vec`. The code comes with the names of your form's widgets filled in.

![The Recipes dialog over the Code tab: the search field holds "label", the list shows Ask a yes or no question (selected), Show text in a label, Use the selected row of a list, and Use what was typed in a field; on the right the recipe's title and summary, its code, and a Label choice reading AnswerLabel (not on this form); Insert and Cancel at the bottom](/img/screenshots/chassis-recipes.png)

## Insert a recipe

1. **Put the caret in a handler** in the Code tab, where the code should go. To add a handler first, double-click its widget or choose one of its events (see [Events and code](./events-and-code.md#create-or-open-a-handler)).
2. **Click Recipes…** on the tab strip, after the **Designer** and **Code** tabs, or choose **Form ▸ Recipes…**. The button shows only while the Code tab does. The menu command works from the Designer too, and switches to the Code tab.
3. **Type in the search field** to narrow the list. A recipe is found when every word you type is in its title or its one-line summary, in any case. For example, `browser` finds *Open a URL*, and `file save` finds *Save a text area to a file*.
4. **Select a recipe** to see what it does and its code.
5. **Choose the widgets** it works on. Each placeholder in the code has a choice listing the form's named widgets of the right type, such as its labels for *Label*. If the form has none, the choice shows the recipe's own name for the widget, marked *(not on this form)*. The code then uses that name, and you can rename it later. When a recipe has two placeholders of the same type, such as two fields, they start on different widgets: the form's first and second.
6. **Click Insert** or press **Return**. **Escape** empties the search field, then closes the dialog.

Insert does three things, as **one undo step**:

- It puts the code **on new lines after the statement the caret is in**, at that statement's indentation, so a statement written over several lines is never split; on an empty line, the code replaces it. With the caret on a function's signature, the code goes at the start of its body.
- It adds the **`use` lines** the code needs and the file lacks, after the file's other `use` lines.
- It adds the **helper functions** the code calls, such as `widget_named`, at the end of the file. A helper the file already has is not added again.

The caret then goes to the first line inserted.

```mermaid
flowchart LR
    caret[Caret in a handler] --> open[Recipes…]
    open --> search[Search the titles and summaries]
    search --> pick[Select a recipe]
    pick --> widgets[Choose the form's widgets]
    widgets --> insert[Insert: code, use lines, helpers; one undo step]
```

When the caret is outside every function, **Insert** is off and the dialog says *Put the caret inside a handler, then insert the recipe*. When the file has syntax errors, the dialog says to fix them first. When the file already uses the name of a type the recipe needs for something else, such as `use std::cmp::Ordering;` for a recipe that needs the atomic `Ordering`, Insert is refused and the dialog names that type.

## How the code finds your widgets

A recipe finds a widget by its **name**: the name the form gives the widget, such as `OkButton`, which you set in the inspector. The `widget_named` helper looks the name up in the window at run time:

```rust
if let Some(label) = widget_named(ui.widgets(), "StatusLabel")
    .and_then(|id| ui.get_mut::<Text>(id))
{
    label.set_text("Ready".to_string());
}
```

So a recipe always compiles, whatever its names are. A widget with no name cannot be found this way, so the dialog does not offer it. If you rename a widget, change the name in the code too.

## The recipes

| Recipe | What it does |
|---|---|
| Ask a yes or no question | Asks a question with Yes and No buttons, and shows the answer in a label. |
| Check the fields before OK | Checks that the fields are filled in, and says which are empty before going on. |
| Clear the fields | Empties text fields, as a Clear or New button does. |
| Close the window | Closes the window at once and ends the application. |
| Confirm before closing | Asks whether to close the window, and closes it on Close. |
| Copy to the clipboard | Copies the text of a field to the clipboard. |
| Enable a button when a field is filled | Enables a button only while a field has text; put it in the field's `TextChanged` handler. |
| Enable a widget with a check box | Enables a widget while a check box is checked; put it in the check box's `Toggled` handler. |
| Fill a list from a Vec | Replaces the rows of a list with the items of a `Vec`. |
| Fill a table from a Vec | Replaces the rows of a table with a `Vec` of rows. |
| Open a URL | Opens a web page in the system's browser. |
| Open a file into a text area | Asks for a text file, then loads its text into a text area. |
| Put the cursor in a field | Moves the keyboard focus to a field. |
| Save a text area to a file | Asks for a file name, then writes the text of a text area to it. |
| Show a message | Opens a message box with an OK button. |
| Show or hide a widget | Hides a widget that is showing, and shows it again on the next click. |
| Show progress in a progress bar | Moves a progress bar to show how much of a task is done. |
| Show text in a label | Changes what a label says. |
| Start and stop a timer | Turns a repeating timer on and off from a button. |
| Switch pages in a tab view | Shows the next page of a tab view. |
| Use the selected row of a list | Shows the text of a list's selected row in a label. |
| Use what was typed in a field | Shows a greeting with a field's text in a label. |

Forms cannot hold text areas or tables yet, so the dialog never offers one for those recipes. Their code uses the recipe's own name, `NotesArea` or `OrdersTable`, for a widget you build in code and give that name.

**Start and stop a timer** also adds a `timer_tick` function, which does the timer's work while it runs. Pushrod starts timers when the window is built, so register it once in `main.rs`, as its comment says:

```rust
engine.on_timer(std::time::Duration::from_secs(1), true, forms::main_window::timer_tick);
```

## Add a recipe

Each recipe is a plain file in `chassis/recipes/`, so adding one is a pull request. AI assistants can read the same files as examples. The file starts with a header of `// key: value` lines, and the rest is the code that goes into the handler:

```rust
// title: Show text in a label
// summary: Changes what a label says.
// use: pushrod_widgets::text::Text
// widget: label pushrod.text StatusLabel
// helper: widget_named
if let Some(label) = widget_named(ui.widgets(), "{{label}}")
    .and_then(|id| ui.get_mut::<Text>(id))
{
    label.set_text("Ready".to_string());
}
```

| Key | Meaning |
|---|---|
| `title` | The name in the list. |
| `summary` | One line that says what the recipe does; search reads it too. |
| `use` | One path the code needs imported per line, such as `pushrod_widgets::text::Text`. |
| `widget` | A placeholder: its name in the code, the widget type it takes (`*` for any), and the name to use when the form has none. At most three per recipe. |
| `helper` | A function from `chassis/recipes/helpers/` that the code calls. |

In the code, `{{name}}` is replaced by the chosen widget's name, and `{{form}}` by the form's module, such as `contact_dialog`. Every placeholder used must be declared, and every one declared must be used.

Then:

1. **List the file** in `BUILT_IN` in `chassis/src/code/recipes.rs`; a test fails for a file that is not listed.
2. **Run** `CHASSIS_BLESS=1 cargo test -p pushrod-chassis --test recipes`. It inserts every recipe into its own handler of a test form and writes the result to `chassis/tests/recipes/test_form.rs`. CI compiles that file and checks it is current, so every recipe builds and passes Clippy.

## For developers

Recipes live in `chassis::code::recipes`, and the dialog in `chassis::code::recipe_dialog`:

| Item | Does |
|---|---|
| `library` | The built-in recipes and helpers, read once and sorted by title. |
| `parse_recipe`, `parse_helper`, `load` | Read recipe and helper files. |
| `search` | Finds the recipes whose title or summary has every word of a search. |
| `candidates` | Lists a form's named widgets of a type, for a placeholder. |
| `fill`, `filled`, `values` | Replace a recipe's placeholders. |
| `plan`, `apply` | Work out the edits that insert a recipe at a caret, and make them to a string. |
| `recipe_dialog::open`, `insert_recipe` | Open the dialog, and insert a recipe in the Code tab as one undo step. |

The mockups are `docs/mockups/22.7-1.png` (the button), `22.7-2.png` (the dialog), and `22.7-3.png` (the inserted code).
