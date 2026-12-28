---
sidebar_position: 10.4
title: Record navigator
description: "A bar of glyph buttons to move through the records of a data source and to add, delete, save, or cancel, each enabled or disabled from the source's own state."
---

# Record navigator

A form bound to data needs a standard way to move between records and to save or cancel an edit. `RecordNavigator` (module `pushrod_extra_widgets::record_navigator`, registered as `extra.record_navigator`) is that bar: **First**, **Previous**, **Next**, and **Last**, then **Add**, **Delete**, **Save**, and **Cancel**, each a flat glyph with a tooltip that names it.

![Six frames of the bar: in the middle of the records, with Save and Cancel dimmed; at the first record, with First and Previous dimmed; Next pressed; a tooltip over Add; Save pressed while an edit is pending; and the keyboard outline on Next](/img/screenshots/record-navigator.png)

The bar holds no records. It shows a `RecordSource`, a small trait any data model implements. The bar asks the source which commands it allows and enables each button from the answer; a click runs the command on the source.

```mermaid
flowchart LR
    Source["Your RecordSource<br/>allows(command)"] --> Bar["RecordNavigator<br/>enables or dims each button"]
    Click["Click, Space, or Return"] --> Run["source.run(command)"]
    Run --> Event["RecordCommanded"]
    Event --> App["Your application<br/>shows the record"]
    Run --> Bar
```

## Creating one

```rust checked title="src/customers.rs"
use std::cell::RefCell;
use std::rc::Rc;

use pushrod::engine::Engine;
use pushrod_extra_widgets::record_navigator::{
    RecordCommand, RecordNavigator, RecordNavigatorCallbacks, RecordSource,
};

/// Three records, and the one being shown.
struct Customers {
    at: usize,
}

impl RecordSource for Customers {
    /// Allows moving only where there is somewhere to move to.
    fn allows(&self, command: RecordCommand) -> bool {
        match command {
            RecordCommand::First | RecordCommand::Previous => self.at > 0,
            RecordCommand::Next | RecordCommand::Last => self.at < 2,
            _ => false,
        }
    }

    /// Moves to the record the command names.
    fn run(&mut self, command: RecordCommand) {
        match command {
            RecordCommand::First => self.at = 0,
            RecordCommand::Previous => self.at -= 1,
            RecordCommand::Next => self.at += 1,
            RecordCommand::Last => self.at = 2,
            _ => {}
        }
    }
}

/// Adds a bar over three customers; the state counts the commands run.
///
/// # Arguments
///
/// * `engine` - The engine to add the bar to.
pub fn build(engine: &mut Engine<usize>) {
    let customers = Rc::new(RefCell::new(Customers { at: 0 }));
    let bar = engine.add_widget(RecordNavigator::new(customers.clone()).at(20, 20));

    engine.on_record_command(bar, |count, _ui, _id, _command| *count += 1);
}
```

| Method | What it does |
|---|---|
| `RecordNavigator::new(source)` | A bar over a source held in an `Rc<RefCell<..>>`, 26 pixels high and 246 wide. The application keeps its own clone of the `Rc` to change the data. |
| `refresh()` | Reads the source again and redraws the buttons if what it allows changed. Call it after the source changes any way other than a button of this bar. |
| `is_command_enabled(command)` | Whether a command's button is enabled, as of the last read. |
| `.at(x, y)` | Position. |

## The source

| `RecordSource` method | What it does |
|---|---|
| `allows(command) -> bool` | Whether `command` can run now. `false` dims the button and makes it do nothing. A source returns `false` for First and Previous at the first record, for Next and Last at the last, and for Save and Cancel while no edit is pending. |
| `run(command)` | Does the command. Called only for a command `allows` accepted. |

`RecordCommand` is `First`, `Previous`, `Next`, `Last`, `Add`, `Delete`, `Save`, or `Cancel`; `RecordCommand::label()` gives the name the tooltip shows, such as `Next record`.

The bar reads the source whenever it handles an event and after it runs a command, so the buttons stay current while the user works. A change the bar cannot see, such as a record loaded by a worker, needs `refresh()`.

In a form file, `extra.record_navigator` takes the common properties only. A bar made by a form has a source that allows nothing, so every button is dimmed; build the bar in code over your own source.

## Mouse and keyboard

| Input | What it does |
|---|---|
| Click a button | Runs its command. Pressing and then moving off the button cancels the click. |
| Rest the pointer on a button | Shows its name as a tooltip. |
| Left, Right | Moves the outline to the previous or next enabled button. Left and Right swap in a right-to-left window. |
| Home, End | Moves the outline to the first or last enabled button. |
| Space, Return | Runs the command of the outlined button. |

A screen reader hears the bar as a group whose value is the button the outline is on.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `RecordCommanded { id, command }` | A button ran its command on the source | `on_record_command(id, \|state, ui, id, command\| ..)` |

`RecordCommanded` is a [custom event](../events/custom-events.md); its callback comes from the `RecordNavigatorCallbacks` trait, implemented for `Engine`. The command has already run when the callback does, so it can show the record the source now holds.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Record Navigator**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Delphi's TDBNavigator and Lazarus's DBNavigator, the record buttons of Microsoft Access forms, Visual Basic's Data control, the navigation bar of Qt's data-widget-mapper examples. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour, light and dark; until then the image above is the design mockup.
