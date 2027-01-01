---
sidebar_position: 7.75
title: Hot reload
description: A debug build of your application reads its resource file from disk, and its devtools agent swaps a changed form into the running window, keeping what you typed. Release builds embed the file.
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

## Planned

Chassis does not send `reload_form` itself yet: saving a form to the running application, and offering a rebuild when a new widget needs a handler, come with the next hot reload ticket.
