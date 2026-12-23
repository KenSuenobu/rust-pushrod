# Settings dialog

A classic preferences dialog: a main window with a **Settings** button that opens a modal dialog
with **OK**, **Cancel**, and **Apply**.

```sh
cargo run -p chassis-settings-dialog
```

Or open `examples/chassis/settings-dialog/Cargo.toml` in Chassis and press **F5**.

| | |
|---|---|
| Forms | `Main` (`generated::ids::forms::MAIN`), `Settings` (`generated::ids::forms::SETTINGS`) |
| Strings | One for every label, such as `OK_BUTTON` and `GENERAL_TITLE` |
| Handlers | `on_settings_clicked` in `src/forms/main.rs`; `on_ok_clicked` and `on_apply_clicked` in `src/forms/settings.rs` |

`Settings` has **General** (two check boxes, the second one mixed), **Appearance** (a Small,
Medium, Large radio group and a Line spacing slider), and the three buttons. OK and Apply copy the
values to the application state (`AppState::settings`); Cancel closes the dialog and discards them,
so the next time the dialog opens it shows what the application has.

## What it exercises

**Chassis**

- Two forms in one project, `Main` and `Settings`, each with its own handler file
- Group boxes holding check boxes and radio buttons, and a slider
- A string resource by ID for every label
- Default and cancel buttons, and a button that dismisses the dialog, set in the inspector
- Keyboard mnemonics (`_Open the last file at startup`) and Tab order, which follows the order the
  widgets were added
- `chassis generate` and `chassis check`, which keep `src/generated/` in step with the forms and
  the handlers
- Run (F5)

**Pushrod**

- Modal dialogs: `Ui::open_modal` runs the form until a dismissing button is chosen
- Button behaviors: default action (Return), cancel action (Escape), dismisses dialog
- `CheckBox` with the indeterminate state, `RadioButton` groups, `GroupBox`, `Slider`
- `Engine::on_click`, wired by the generated `main_wiring::wire` and `settings_wiring::wire`
- Driving the window with `Engine::dispatch` on the headless backend
  (`tests/settings_dialog.rs`)

## Files

- `settings.prsc`: the resource file.
- `src/forms/main.rs` and `src/forms/settings.rs`: the handlers, the only form code written by hand.
- `src/prefs.rs`: the `Settings` values, and copying them between the state and the dialog.
- `src/generated/`: written by Chassis; never edit it. Regenerate with
  `cargo run -p pushrod-chassis -- generate examples/chassis/settings-dialog`.
- `examples/make_resources.rs`: made the first version of `settings.prsc`; the project is
  maintained in Chassis since.
- `tests/settings_dialog.rs`: opens the dialog, changes values, and presses OK, Apply, Cancel,
  Return, Escape, and Tab through `Engine::dispatch`.

The mockup is `docs/mockups/chassis-example-settings-dialog-1.png`. All text is fictional.
