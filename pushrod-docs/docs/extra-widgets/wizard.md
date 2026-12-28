---
sidebar_position: 9.973
title: Wizard
description: "A step-by-step assistant: pages shown one at a time in a modal dialog, with a step list and Back, Next, Finish, and Cancel."
---

# Wizard

`Wizard` (module `pushrod_extra_widgets::wizard`, registered as `extra.wizard`) is a **step-by-step assistant**: a modal dialog that asks a few questions in order, one page at a time, for a setup, an import, or an export. A step list on the left shows where the user is; Back, Next, Finish, and Cancel move through the pages.

![Three steps of an Import Contacts wizard: Next disabled until a file is chosen; Map fields, with Choose file checked in the step list (PageChanged(1)); and the last page, Ready to import, with Finish in Next's place (completion(finished))](/img/screenshots/wizard.png)

```mermaid
flowchart LR
  O[open] --> P[First page]
  P -->|Next, once the page is complete| N[Next page, or the one next_page picks]
  N -->|Back| P
  N -->|Next| L[Last page]
  L -->|Finish| F[completion: Finished]
  P -->|Cancel or Escape| C[completion: Cancelled]
  N -->|Cancel or Escape| C
  L -->|Cancel or Escape| C
```

## Asking

Each `WizardPage` has a step name (in the step list), a title (above the page), and the page itself: any widget, usually a `Panel` you fill with controls. This wizard keeps Next disabled until a file name is typed, and skips the second page for a vCard:

```rust checked title="src/import.rs"
use pushrod::engine::Ui;
use pushrod_extra_widgets::wizard::{Wizard, WizardOutcome, WizardPage};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text_field::TextField;

/// What the application keeps about importing.
#[derive(Debug, Default)]
pub struct Contacts {
    /// Whether the last import was finished.
    pub imported: bool,
}

/// Opens the import wizard.  Call it from any callback.
///
/// # Arguments
///
/// * `ui` - The callback's handle.
pub fn import(ui: &mut Ui<Contacts>) {
    let file = WizardPage::new(
        "Choose file",
        "Choose a file",
        Box::new(TextField::new().size(240, 24)),
    )
    // Next stays disabled until something is typed.
    .is_complete(|cache, page| {
        cache
            .get_as::<TextField>(page)
            .is_some_and(|field| !field.text().is_empty())
    })
    // A vCard already names its fields: go straight to the last page.
    .next_page(|cache, page| {
        let vcard = cache
            .get_as::<TextField>(page)
            .is_some_and(|field| field.text().ends_with(".vcf"));

        vcard.then_some(2)
    });

    Wizard::new(vec![
        file,
        WizardPage::new("Map fields", "Map fields", Box::new(Panel::new())),
        WizardPage::new("Finish", "Ready to import", Box::new(Panel::new())),
    ])
    .title("Import Contacts")
    .open(ui, |contacts, _ui, outcome| {
        contacts.imported = outcome == WizardOutcome::Finished;
    });
}
```

| Method | What it does |
|---|---|
| `WizardPage::new(step, title, content)` | A page that is always complete and is followed by the next one. |
| `WizardPage::is_complete(check)` | Keeps Next (Finish on the last page) disabled until `check(cache, page)` returns `true`. The wizard asks again whenever something on the page changes. |
| `WizardPage::next_page(rule)` | When Next is pressed, `rule(cache, page)` returns the index of the page to go to, or `None` for the next one. An index that is not ahead of the page, or past the last page, also means the next one. |
| `Wizard::new(pages)` | The wizard, 500 by 230 pixels, with a step list, on its first page. |
| `title(text)` | The text of the title bar. |
| `step_list(false)` | No step list: the page takes the whole width. |
| `size(width, height)` | Another size; the page gets what is left. |
| `open(ui, completion)` | Adds the wizard to the window, centers it, and opens it as a modal dialog. |
| `page(index)` | A page's widget, once the wizard is in the window: add controls to it, read what the user entered, or fill a summary. |
| `current_page()` | The page that shows, counted from zero. |

- **The step list** shows the current step bold, the steps completed checked, and the rest gray.
- **Back** returns along the way taken, so a page `next_page` skipped is skipped going back too. It is disabled on the first page. The pages keep what was typed in them.
- **Finish** takes Next's place on the last page and closes the wizard with `WizardOutcome::Finished`. The last page can be a summary of what is about to happen, or simply the last question: a summary page is optional.
- **Cancel**, or **Escape**, closes the wizard on any page with `WizardOutcome::Cancelled`.
- **Return** presses Next, or Finish on the last page, while it is enabled.
- **The completion closure** runs before the wizard is removed, so read the pages there with `page(index)`.

The parts are ordinary widgets named `title`, `steps`, `heading`, `pages`, `back`, `next`, `finish`, and `cancel`; get one with `ui.widgets().part(wizard, "next")`. A wizard without a step list has no `steps` part. The pages are the children of `pages`, a `Panel` with a [stack layout](../layouts/stack.md).

## In a form file

`extra.wizard` takes `title`, `pages` (one page per line: the step's name, optionally followed by a tab and the page's title), and `step_list` (default `true`). Each page is an empty `Panel`; add controls to `Wizard::page(index)`. The application opens it with `Ui::open_modal`, and in the closure reads how it closed with `Wizard::outcome(dismissed_by)`.

## Events and callbacks

| Event | When | Callback |
|---|---|---|
| `PageChanged { id, index }` | Back or Next shows another page | `on_page_change(id, ..)` (the `WizardCallbacks` trait), or `Engine::on_custom::<PageChanged, _>` |
| (completion) | Finish or Cancel | The closure given to `open` receives `WizardOutcome::Finished` or `WizardOutcome::Cancelled` |

The page container also emits the engine's `PageChanged` engine event with each switch, the buttons emit `Clicked`, and opening and closing emit the engine events (`ModalOpened`, `DialogDismissRequested`, `ModalClosed`).

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Wizard**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: GTK GtkAssistant, Qt QWizard, KDE KAssistantDialog, Windows wizards, Mac OS X setup assistants. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
