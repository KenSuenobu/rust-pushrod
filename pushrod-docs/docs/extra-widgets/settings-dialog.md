---
sidebar_position: 9.974
title: Settings Dialog
description: "An application's settings window: categories in a sidebar or on tabs, a page of options for each, and OK, Cancel, Apply, and Restore Defaults."
---

# Settings Dialog

`SettingsDialog` (module `pushrod_extra_widgets::settings_dialog`, registered as `extra.settings_dialog`) is an application's **settings window**: a list of categories, a page of options for each, and OK, Cancel, Apply, and Restore Defaults. Each page reads the application's settings when the dialog opens and writes them back on OK or Apply, and Apply is enabled only while something changed. A search field finds an option and shows its page.

![The Settings dialog: a search field and a sidebar of General, Editor, Fonts, and Shortcuts with Editor selected; the Editor page with a tab width, Show line numbers checked, Wrap long lines, and Restore Defaults; Apply, Cancel, and OK (Applied on OK or Apply)](/img/screenshots/settings-dialog.png)

```mermaid
stateDiagram-v2
    [*] --> Unchanged: open (load)
    Unchanged --> Changed: a control's value changes
    Changed --> Unchanged: the value changes back
    Unchanged --> Changed: Restore Defaults (DefaultsRestored)
    Changed --> Unchanged: Apply (Applied)
    Changed --> [*]: OK (Applied, accepted)
    Unchanged --> [*]: OK (accepted)
    Changed --> [*]: Cancel or Escape (cancelled)
    Unchanged --> [*]: Cancel or Escape (cancelled)
```

## Pages

Each `SettingsPage` is a category. `controls` adds the page's controls, `load` puts the settings in them, `apply` writes them back, and `defaults` puts the default values in them. The closures get the window's widgets and the page, an empty `Panel`; they usually share the settings through an `Rc<RefCell<..>>`:

```rust checked title="src/settings.rs"
use std::cell::RefCell;
use std::rc::Rc;

use pushrod::cache::WidgetCache;
use pushrod::engine::Ui;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::settings_dialog::{SettingsDialog, SettingsPage};
use pushrod_widgets::check_box::CheckBox;

/// The application's settings.
#[derive(Debug, Default)]
pub struct Settings {
    /// Whether long lines wrap.
    pub wrap: bool,
}

/// Returns the check box on the Editor page.
fn wrap_box(cache: &WidgetCache, page: WidgetId) -> Option<WidgetId> {
    cache.children_of(page).first().copied()
}

/// Opens the settings.  Call it from any callback.
///
/// # Arguments
///
/// * `ui` - The callback's handle.
/// * `settings` - The settings the dialog edits.
pub fn open_settings(ui: &mut Ui<()>, settings: &Rc<RefCell<Settings>>) {
    let (read, write) = (Rc::clone(settings), Rc::clone(settings));
    let editor = SettingsPage::new("Editor")
        .keywords(["wrapping"])
        .controls(|cache, page| {
            cache.add_child(page, Box::new(CheckBox::new("Wrap long lines").size(200, 20)));
        })
        .load(move |cache, page| {
            let wrap = read.borrow().wrap;

            if let Some(check) = wrap_box(cache, page).and_then(|id| cache.get_as_mut::<CheckBox>(id)) {
                check.set_checked(wrap);
            }
        })
        .apply(move |cache, page| {
            if let Some(check) = wrap_box(cache, page).and_then(|id| cache.get_as::<CheckBox>(id)) {
                write.borrow_mut().wrap = check.is_checked();
            }
        })
        .defaults(|cache, page| {
            if let Some(check) = wrap_box(cache, page).and_then(|id| cache.get_as_mut::<CheckBox>(id)) {
                check.set_checked(false);
            }
        });

    SettingsDialog::new(vec![SettingsPage::new("General"), editor]).open(ui, |_, _ui, _outcome| {});
}
```

| Method | What it does |
|---|---|
| `SettingsPage::new(name)` | A category: its name is in the sidebar or on its tab, and above the page. |
| `controls(build)` | Adds the page's controls when the dialog is added to the window. Give the page a [form layout](../layouts/form-layout.md) here to line them up in label and field rows. |
| `load(load)` | Puts the settings in the controls, once, as the dialog opens. What it leaves counts as unchanged. |
| `apply(apply)` | Writes the controls to the settings, on OK or Apply, when the page has changes. |
| `defaults(defaults)` | Puts the default values in the controls, on Restore Defaults. Without it, Restore Defaults is disabled on the page. |
| `keywords(words)` | More words the search finds the page by. |
| `SettingsDialog::new(pages)` | The dialog, 520 by 260 pixels, titled "Settings", with a sidebar and a search field, on its first page. |
| `title(text)` | The text of the title bar. |
| `layout(SettingsLayout::Tabs)` | A row of tabs over the pages instead of the sidebar (`SettingsLayout::Sidebar`, the default). |
| `search(false)` | No search field. |
| `size(width, height)` | Another size; the page gets what is left. |
| `open(ui, completion)` | Adds the dialog to the window, centers it, and opens it as a modal dialog. |
| `page(index)` | A page's widget, once the dialog is in the window. |
| `current_page()` | The page that shows, counted from zero. |

- **Apply** is enabled only while a page has changes: while a control's value (its text, number, check mark, or choice) differs from what `load` or the last Apply left there. Changing it back disables Apply again. Apply calls `apply` for each page with changes and keeps the dialog open.
- **OK** applies the changes, if there are any, and closes the dialog with `SettingsOutcome::Accepted`. **Return** presses it.
- **Cancel**, or **Escape**, closes the dialog with `SettingsOutcome::Cancelled`. What Apply already wrote stays written.
- **Restore Defaults** calls the shown page's `defaults`. It only changes the controls; OK or Apply writes them.
- **Search**: typing shows the first page whose name, keywords, or the text of a control on it (a label, a check box; not what was typed into a field) contains the text, whatever the case. The shown page stays while it still matches.

The parts are ordinary widgets named `title`, `search`, `sidebar` (or `tabs`, a [`TabView`](../widgets/tab-view.md)), `heading`, `pages`, `restore`, `apply`, `cancel`, and `ok`; get one with `ui.widgets().part(dialog, "apply")`. A dialog without search has no `search` part, and one with tabs has neither `heading` nor `pages`. With a sidebar, the pages are the children of `pages`, a `Panel` with a [stack layout](../layouts/stack.md).

## In a form file

`extra.settings_dialog` takes `title` (default `Settings`), `pages` (one category per line), `layout` (`sidebar` or `tabs`, default `sidebar`), and `search` (default `true`). Each page is empty; add controls to `SettingsDialog::page(index)`. The application opens it with `Ui::open_modal`; in the closure, `SettingsDialog::outcome(dismissed_by)` says how it closed, and for OK, `SettingsDialog::apply_changes(ui, dialog)` does what OK does in a dialog opened with `open`.

## Events and callbacks

| Event | When | Callback |
|---|---|---|
| `Applied { id }` | OK or Apply wrote changes | `on_apply(id, ..)` (the `SettingsDialogCallbacks` trait), or `Engine::on_custom::<Applied, _>` |
| `DefaultsRestored { id, page }` | Restore Defaults | `on_restore_defaults(id, ..)`, or `Engine::on_custom::<DefaultsRestored, _>` |
| (completion) | OK or Cancel | The closure given to `open` receives `SettingsOutcome::Accepted` or `SettingsOutcome::Cancelled` |

The sidebar or the tabs emit `SelectionChanged`, the buttons emit `Clicked`, and opening and closing emit the engine events (`ModalOpened`, `DialogDismissRequested`, `ModalClosed`).

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Settings Dialog**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: KDE KPageDialog and KConfigDialog, libadwaita's preferences dialog, Windows property sheets, macOS Settings windows. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
