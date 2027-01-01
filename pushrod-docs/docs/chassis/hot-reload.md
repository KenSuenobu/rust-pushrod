---
sidebar_position: 7.75
title: Hot reload
description: Saving in Chassis sends a changed form to the running application, which swaps it into its window, keeping what you typed; a change its code can't show asks for a rebuild. Debug builds read the resource file from disk; release builds embed it.
---

# Hot reload

Rebuilding for every change to a form is slow. Projects Chassis makes read their resource file (the `.prsc` next to `Cargo.toml`) from disk in **debug** builds, so the form you saved is the form the next start of the application shows, with no compile in between. **Release** builds embed the file in the program and never touch the disk.

```mermaid
flowchart TD
    start["Application starts"] --> build{"Debug build?"}
    build -->|"no (release)"| embedded["Use the copy built into the program"]
    build -->|yes| env{"PUSHROD_RESOURCES set?"}
    env -->|yes| other["Path from PUSHROD_RESOURCES"]
    env -->|no| project["Project directory: app.prsc"]
    other --> exists{"File exists?"}
    project --> exists
    exists -->|yes| disk["Read the file from disk"]
    exists -->|"no: log a warning"| embedded
```

## What the generated code does

The `resource_file` function in a project's `src/main.rs` (and in `src/generated/windows.rs` and `common_actions.rs` for projects with several windows) calls [`Resources::load_dev`](../forms/resources.md):

```rust
let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(RESOURCE_FILE);
let (resources, source) = Resources::load_dev(path, RESOURCES)?;
```

`RESOURCES` is the copy `include_bytes!` builds into the program. `load_dev` returns which one it used: `ResourceSource::Disk(path)` or `ResourceSource::Embedded`.

| Build | Reads | If the file is missing |
|---|---|---|
| Debug | The project's resource file, or the file named by `PUSHROD_RESOURCES` | Logs a warning and uses the embedded copy |
| Release | Nothing on disk; `PUSHROD_RESOURCES` is ignored | Not applicable |

A resource file on disk that is malformed is an error, not a fall back, so a mistake in an edit shows up at once.

## Pointing at another file

Set `PUSHROD_RESOURCES` to the path of a resource file to have a debug build read that file instead:

```bash
PUSHROD_RESOURCES=/home/user/forms/contacts.prsc cargo run
```

## Projects made before this

Only projects Chassis generates from now on have `resource_file`. Change an older project by hand, or have Chassis regenerate `src/generated/`, and replace `FormFile::from_bytes(RESOURCES)` with a call to `Resources::load_dev`.

## Reloading a form while the application runs

The running application can also take a changed form without a restart. Its [devtools agent](./debugging.md#the-devtools-agent) answers `reload_form`: it builds the changed form, and swaps it into the window in place.

```mermaid
sequenceDiagram
  participant T as Tool (Chassis)
  participant A as Application (devtools agent)
  T->>A: reload_form {path or bytes}
  A->>A: Build the whole new form
  alt the file loads
    A->>A: Match widgets by name, then by number
    A-->>T: kept, added, removed, unbound events
  else the file is broken
    A-->>T: reload_failed (nothing changed)
  end
```

| In the new form, a widget is | In the running application |
|---|---|
| Still there (same ID symbol name, or same object number, and same type) | Kept: what you typed, the checked state, the selection, the scroll position, the focus, and its handlers stay. Only what you changed in the form is applied, such as a label's text or a layout's spacing. |
| New | Added. It has no handlers until the application is rebuilt, unless a widget of that name was there before: then it gets that widget's handlers back. |
| Gone | Removed. If it had the keyboard focus, the focus moves to the next widget of the form. |

A form file that can't be loaded changes nothing: the application keeps showing the form it has, and the reply says what is wrong.

The reply lists the widgets kept, added, and removed, and the events of new widgets that have no handler yet. The messages are described in [Devtools](../guides/devtools.md#reload-a-form), and the same reload is there for your own code as [`Engine::reload_form`](../forms/loading-forms.md#reload-a-form-in-place).

## Saving to the running application

While an application you started with **Run** is running, **Save** (**Ctrl+S**) sends the project to it: the forms you changed appear in its window at once, with what was typed still in them. Nothing is built, and the status bar says how long it took:

```text
contacts.prsc │ ContactDialog · 9 widgets │ … │ Reloaded ContactDialog in 38 ms
```

Some changes need the application's code to change, which only a build does. Before sending, Chassis compares the code your application was built with to the code the change would generate:

| You changed | What happens |
|---|---|
| A property, a layout, a string, an image | Reloaded at once |
| A new handler, such as `on_save_button_clicked` | Rebuild needed |
| A widget renamed while your code uses its old ID constant, or has a handler named after it | Rebuild needed |
| A new ID, such as a string's `ids::strings::GREETING`, that your code uses | Rebuild needed |

A change that needs a rebuild is not sent. The status bar says why, and gains a **Rebuild** field:

![The Chassis window with a running application: the status bar ends with the field Rebuild and the message Rebuild needed: new handler on_save_button_clicked](/img/screenshots/chassis-hot-reload-status.png)

**Click Rebuild**. Chassis stops the application, builds it, and runs it again, as **Run** does. Until then the application keeps running the code it has, and your saves wait with it: an edit that takes the change back (deleting the new handler, say) makes the next save reload again.

```mermaid
flowchart TD
    trigger["Save, or an edit with Live"] --> on{"Hot reload on, and an application running?"}
    on -->|no| nothing[Nothing is sent]
    on -->|yes| classify[Compare with the code the application was built with]
    classify -->|"property, layout, string, image"| send["reload_form: the application swaps the forms"]
    send --> status["Reloaded ContactDialog in 38 ms"]
    classify -->|"new handler, renamed widget, new ID used in code"| rebuild["Rebuild needed, with a Rebuild field"]
    rebuild -->|"click Rebuild, or Rebuild automatically"| run["Stop, build, and run again"]
```

Only an application built with the [devtools agent](./debugging.md#the-devtools-agent) can be reloaded: **Run** builds every project Chassis made with it, and a project made before the agent runs as before, with nothing sent. An application whose Pushrod is older than reloading says so in the status bar: `Hot reload failed: this application's Pushrod can't reload forms: update pushrod in its Cargo.toml`.

### Fast restart

A rebuild would drop you back at the start screen. With fast restart, Chassis asks the running application for a snapshot before it stops it:

- the forms that are open,
- the window's position and size,
- the widget that has the focus, and
- the values of the named widgets that you changed: the text of a field, a slider's value, whether a box is checked.

Once the new build runs, Chassis gives the snapshot to it, and the application puts back what still matches. The status bar says what came back: `Restored 1 form, 2 values, window, focus`. A form that is gone, a widget that was renamed, or a value the widget refuses is left as the new build made it.

```mermaid
sequenceDiagram
    participant C as Chassis
    participant Old as Running application
    participant New as Rebuilt application
    C->>Old: snapshot
    Old-->>C: forms, window, focus, values
    C->>Old: Stop
    C->>C: Build and run
    New-->>C: connected
    C->>New: restore
    New-->>C: what was restored
```

The snapshot is by name: a widget is found again by the name it has in the designer, so a widget without a name is not restored. Your application still opens the form its own code opens; fast restart puts the window, the focus, and the values back on it. If the running application does not answer within five seconds (a hung handler, or a stop at a breakpoint), Chassis stops it anyway and rebuilds without a snapshot. If the build fails, the snapshot waits, and the next build that runs gets it.

An application whose Pushrod is older than fast restart says so in the status bar, and starts as it always did. Fast restart needs the devtools agent, as reloading does.

### Settings

**Choose Run ▸ Debug Settings…**. Its **Hot reload** group has:

| Setting | What it does |
|---|---|
| **Send changes: Off** | Hot reload is off: nothing is sent to the application. |
| **Send changes: On save** | The project goes to the application each time you save it. The default. |
| **Send changes: Live** | Every edit in the designer goes to the application as you make it, as well as each save; the project on disk stays as it was until you save. Choose **On save** or **Off** to stop. |
| **Rebuild automatically when needed** | A change that needs a rebuild stops, builds, and runs the application at once, without waiting for **Rebuild**. Off by default. |
| **Fast restart: return to the same form after a rebuild** | A rebuild brings the application back to where it was. On by default; turn it off for an application that must start clean. |

The settings are yours, not the project's: they are kept with Chassis's [workspace settings](./overview.md#workspace-settings), under `hot_reload`, and survive a restart of Chassis.

```json
"hot_reload": { "trigger": "live", "rebuild_automatically": false, "fast_restart": true }
```

With **Live**, Chassis writes the edited resource file to `target/chassis/live.prsc`, next to the agent's connection file, and has the application read it. A save sends the project's own resource file.
