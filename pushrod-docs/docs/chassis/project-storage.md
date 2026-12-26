---
sidebar_position: 1.2
title: Project storage
description: How Chassis reads and writes a project through one storage interface, a folder on disk or memory, and how a whole project travels as a zip.
---

# Project storage

Chassis reads and writes every file of a project, and its own settings, through one interface: `ProjectStorage`, in the `chassis` crate's `project::storage` module. On the desktop the files are in a folder on disk, as they always were. [In the browser](./in-the-browser.md) the folder is in the page, which copies it to the browser's own storage, so the same code works there unchanged; `MemoryStorage` needs no folder at all.

```mermaid
flowchart LR
    P["Project, settings, code generation"] --> S[ProjectStorage]
    S --> F["FolderStorage<br/>(a folder on disk)"]
    S --> M["MemoryStorage<br/>(memory: tests, archives)"]
    S --> Z["archive<br/>(a whole project as a zip)"]
```

## The interface

| Method | What it does |
|---|---|
| `root()` | The path the project is known by: its folder, or a name for a project with no folder. Files are never read through it. |
| `list(dir)` | The files and folders directly in a folder, sorted. |
| `read(rel)` / `read_to_string(rel)` | A whole file, as bytes or UTF-8 text. |
| `write(rel, bytes)` | A whole file, replacing any earlier copy. The folders it is in are created. |
| `remove(rel)` | Removes a file. |
| `rename(from, to)` | Moves a file, replacing any file at `to`. |
| `info(rel)` / `modified(rel)` | When a file last changed, and its size. |
| `is_file`, `is_dir`, `exists`, `files()` | Built on the methods above; `files()` lists every file of the project. |

Every path is relative to the project and may not leave it. A path with `..`, a leading `/`, or a drive such as `C:` is refused with `std::io::ErrorKind::InvalidInput`.

| Storage | Where the files are | Notes |
|---|---|---|
| `FolderStorage::new(folder)` | A folder on disk | Today's behavior, unchanged. A link to a file is followed; a link to a folder is not listed, so a link back to a parent cannot loop. |
| `MemoryStorage::new(name)` | Memory | A folder exists while it holds a file, as in a zip. For projects that need no disk, such as those in tests. |

## Opening and creating a project in any storage

`Project::load(folder)` opens a project in a folder, as before. `Project::load_from(storage)` opens one from any storage, and the project then reads and writes through it: saving, renaming a form's files, writing handler code, and generating `src/generated/` all go through the storage.

`new_project_in(storage, name, own_workspace, registry, template)` creates a project from a template in an empty storage. It writes the same files, byte for byte, as **File → New Project** writes in a folder.

```rust
use std::sync::Arc;

use chassis::project::{MemoryStorage, Project, ProjectStorage, new_project_in};
use chassis::project::templates::Template;

let storage: Arc<dyn ProjectStorage> = Arc::new(MemoryStorage::new("hello"));
let project = new_project_in(storage.clone(), "hello", false, &registry, Template::Empty)?;

assert!(storage.is_file(std::path::Path::new("src/main.rs")));
assert_eq!(project.forms()[0].name, "MainWindow");
```

Settings work the same way: `Settings::read_from(storage, rel)` and `settings.write_to(storage, rel)` read and write the settings file in any storage. `Settings::load` and `Settings::save` still use the settings folder on disk.

## A whole project as a zip

The `project::archive` module packs a project into a zip and reads one back, so a project can [leave the browser and come back](./in-the-browser.md#take-a-project-home).

| Function | What it does |
|---|---|
| `write_zip(storage)` | Packs every file, in path order, compressed with deflate. Each file keeps the time it last changed. |
| `read_zip(bytes)` | Checks the whole zip, then returns its files. |
| `extract_zip(bytes, storage)` | Checks the whole zip, then writes its files into a storage. |

A project survives the trip unchanged. A zip whose files are all in one folder, with the project's `Cargo.toml` directly in that folder, opens as that folder's contents. A project you zip yourself with your computer's **Compress** opens the same way as one from `write_zip`.

A zip is a stranger's file, so `read_zip` checks all of it before anything is written. If any part of the zip is refused, nothing is written. It refuses:

| What | Limit or rule |
|---|---|
| The zip itself | At most 64 MiB (`MAX_ZIP_BYTES`) |
| Files | At most 10,000 (`MAX_FILES`) |
| One file, unpacked | At most 32 MiB (`MAX_FILE_BYTES`) |
| All files, unpacked | At most 256 MiB (`MAX_TOTAL_BYTES`) |
| Paths | No `..`, leading `/`, drive (`C:`), `\`, or empty part; no path twice; no file where another needs a folder |
| Entries | No links, encrypted files, ZIP64, or zips split over several disks; only stored and deflate compression |
| Contents | Each file must unpack to exactly the size the zip says, never more, and match its checksum |

```mermaid
flowchart LR
    S[ProjectStorage] --> W[write_zip] --> Z[(project.zip)]
    Z --> R["read_zip<br/>limits, paths, checksums"]
    R -->|refused| E[ArchiveError: nothing written]
    R -->|accepted| X[extract_zip] --> S2[ProjectStorage]
```

## Keeping it that way

CI runs `python3 scripts/check_storage.py`, which fails when code in `chassis/src` calls the file system anywhere but `project/storage.rs`. It looks for `std::fs`, `File::open`, `OpenOptions`, and the `Path` methods that read the disk, such as `exists()` and `canonicalize()`. Some lines must touch the disk because what they read or write is not part of the project, such as a file you import or export, or the folders above a project. Each of those lines carries a comment with its reason:

```rust
// storage-check: allow (the file comes from where the user chose, outside the project)
std::fs::read(path)
```

The project model's tests in `chassis/tests/project.rs` run twice, once on each storage. `chassis/tests/storage.rs` checks that the two storages behave the same and that a project survives a zip, and it tries a set of hostile zips.
