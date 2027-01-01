---
sidebar_position: 7.75
title: Hot reload
description: A debug build of your application reads its resource file from disk, so a form you change in Chassis reaches the running program without a rebuild. Release builds embed the file.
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

## Planned

Watching the file while the application runs (so it reloads a form without a restart) and saving to the running application from Chassis come with the next hot reload tickets.
