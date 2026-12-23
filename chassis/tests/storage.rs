// Pushrod
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Tests of project storage (issue #957): the folder and memory storages behave the same, a
//! whole project is created, saved, and generated in memory, and a project survives a trip
//! through a zip while a hostile zip is refused.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chassis::project::archive::{
    self, ArchiveError, MAX_FILE_BYTES, MAX_FILES, extract_zip, read_zip, write_zip,
};
use chassis::project::storage::{Entry, EntryKind, copy_project};
use chassis::project::templates::Template;
use chassis::project::{
    FolderStorage, GENERATED_DIR, MemoryStorage, Project, ProjectStorage, new_project_from,
    new_project_in, save_project,
};
use chassis::settings::Settings;
use pushrod::registry::WidgetRegistry;
use tempfile::TempDir;

/// The widget registry a new project's wiring is generated with.
fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    registry
}

/// Every file of a storage with its contents, in path order.
fn snapshot(storage: &dyn ProjectStorage) -> Vec<(PathBuf, Vec<u8>)> {
    storage
        .files()
        .unwrap()
        .into_iter()
        .map(|rel| {
            let bytes = storage.read(&rel).unwrap();

            (rel, bytes)
        })
        .collect()
}

/// The same checks for any storage: what one does, the other does.
fn storage_contract(storage: &dyn ProjectStorage) {
    let main = Path::new("src/main.rs");

    assert!(storage.files().unwrap().is_empty());
    assert!(storage.is_dir(Path::new("")));
    assert!(!storage.exists(main));
    assert_eq!(storage.read(main).unwrap_err().kind(), ErrorKind::NotFound);

    storage
        .write(Path::new("Cargo.toml"), b"[package]")
        .unwrap();
    storage.write(main, b"fn main() {}").unwrap();
    storage.write(Path::new("./src/lib.rs"), b"").unwrap();

    assert_eq!(storage.read(main).unwrap(), b"fn main() {}");
    assert_eq!(storage.read_to_string(Path::new("src/lib.rs")).unwrap(), "");
    assert!(storage.is_file(main));
    assert!(storage.is_dir(Path::new("src")));
    assert!(!storage.is_file(Path::new("src")));
    assert!(!storage.is_dir(main));
    assert_eq!(storage.info(main).unwrap().len, 12);
    assert!(storage.modified(main).is_ok());
    assert_eq!(
        storage.list(Path::new("")).unwrap(),
        [
            Entry {
                path: PathBuf::from("Cargo.toml"),
                kind: EntryKind::File,
            },
            Entry {
                path: PathBuf::from("src"),
                kind: EntryKind::Folder,
            },
        ]
    );
    assert_eq!(
        storage.files().unwrap(),
        [
            PathBuf::from("Cargo.toml"),
            PathBuf::from("src/lib.rs"),
            PathBuf::from("src/main.rs"),
        ]
    );

    // Writing replaces; renaming moves, replacing what was there.
    storage.write(main, b"fn main() { run(); }").unwrap();
    assert_eq!(storage.read(main).unwrap(), b"fn main() { run(); }");
    storage.rename(main, Path::new("src/bin/tool.rs")).unwrap();
    assert!(!storage.exists(main));
    assert_eq!(
        storage.read(Path::new("src/bin/tool.rs")).unwrap(),
        b"fn main() { run(); }"
    );
    storage
        .rename(Path::new("src/lib.rs"), Path::new("src/bin/tool.rs"))
        .unwrap();
    assert_eq!(storage.read(Path::new("src/bin/tool.rs")).unwrap(), b"");

    storage.remove(Path::new("src/bin/tool.rs")).unwrap();
    assert_eq!(
        storage
            .remove(Path::new("src/bin/tool.rs"))
            .unwrap_err()
            .kind(),
        ErrorKind::NotFound
    );
    assert_eq!(
        storage
            .rename(Path::new("missing.rs"), Path::new("x.rs"))
            .unwrap_err()
            .kind(),
        ErrorKind::NotFound
    );

    // No path leaves the project.
    for bad in ["../outside", "/etc/passwd", "src/../../outside"] {
        let bad = Path::new(bad);

        assert_eq!(
            storage.read(bad).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );
        assert_eq!(
            storage.write(bad, b"x").unwrap_err().kind(),
            ErrorKind::InvalidInput
        );
        assert!(storage.remove(bad).is_err());
        assert!(storage.rename(Path::new("Cargo.toml"), bad).is_err());
        assert!(storage.list(bad).is_err());
        assert!(!storage.exists(bad));
    }

    assert!(storage.write(Path::new(""), b"x").is_err());
    assert!(storage.read(Path::new("Cargo.toml")).is_ok());

    // A file cannot stand where a folder is, or the other way round.
    assert!(storage.write(Path::new("Cargo.toml/inner"), b"x").is_err());
    storage.write(Path::new("assets/a.txt"), b"a").unwrap();
    assert!(storage.write(Path::new("assets"), b"x").is_err());
    assert!(storage.list(Path::new("nothing")).is_err());
}

#[test]
fn a_folder_storage_keeps_files_on_disk() {
    let dir = TempDir::new().unwrap();
    let storage = FolderStorage::new(dir.path());

    storage_contract(&storage);
    assert_eq!(storage.root(), dir.path());
    assert!(dir.path().join("assets/a.txt").is_file());
    assert!(storage.stays_inside(Path::new("assets/a.txt")));
    assert!(!storage.stays_inside(Path::new("missing")));
}

#[test]
fn a_memory_storage_keeps_files_in_memory() {
    let storage = MemoryStorage::new("/memory/demo");

    assert!(storage.is_empty());
    storage_contract(&storage);
    assert_eq!(storage.root(), Path::new("/memory/demo"));
    assert_eq!(storage.len(), 2);
}

#[test]
fn a_refused_move_in_memory_changes_nothing() {
    let storage = MemoryStorage::new("demo");

    storage.write(Path::new("a.rs"), b"a").unwrap();
    storage.write(Path::new("dir/b.rs"), b"b").unwrap();
    assert!(storage.rename(Path::new("a.rs"), Path::new("dir")).is_err());
    assert_eq!(storage.read(Path::new("a.rs")).unwrap(), b"a");
}

#[test]
fn a_new_project_in_memory_matches_one_in_a_folder() {
    let registry = registry();

    for template in Template::ALL {
        let dir = TempDir::new().unwrap();
        let folder = new_project_from(dir.path().join("demo-app"), &registry, template).unwrap();
        let memory: Arc<dyn ProjectStorage> = Arc::new(MemoryStorage::new("demo-app"));
        let project =
            new_project_in(memory.clone(), "demo-app", false, &registry, template).unwrap();

        assert_eq!(
            snapshot(memory.as_ref()),
            snapshot(folder.storage().as_ref()),
            "{template:?}"
        );
        assert_eq!(project.forms(), folder.forms());
        assert_eq!(project.handlers(), folder.handlers());
        assert_eq!(project.root(), Path::new("demo-app"));
    }
}

#[test]
fn a_project_in_memory_needs_an_empty_storage_and_a_crate_name() {
    let registry = registry();
    let used: Arc<dyn ProjectStorage> = Arc::new(MemoryStorage::new("used"));

    used.write(Path::new("notes.txt"), b"mine").unwrap();
    assert!(new_project_in(used, "used", false, &registry, Template::Empty).is_err());
    assert!(
        new_project_in(
            Arc::new(MemoryStorage::new("x")),
            "My App",
            false,
            &registry,
            Template::Empty
        )
        .is_err()
    );
}

#[test]
fn a_project_in_memory_saves_renames_and_generates() {
    let registry = registry();
    let memory: Arc<dyn ProjectStorage> = Arc::new(MemoryStorage::new("demo"));
    let mut project =
        new_project_in(memory.clone(), "demo", false, &registry, Template::Dialog).unwrap();
    let mut file = project.resource_file().unwrap().clone();
    let old = project.forms()[0].clone();

    file.forms[0].name = "Home".to_string();

    let written = save_project(&mut project, file, &registry).unwrap();

    assert!(!written.is_empty());
    assert!(!memory.exists(&old.handler_file));
    assert!(memory.is_file(Path::new("src/forms/home.rs")));
    assert!(memory.is_file(&Path::new(GENERATED_DIR).join("home_wiring.rs")));
    assert!(
        memory
            .read_to_string(Path::new("src/forms/mod.rs"))
            .unwrap()
            .contains("pub mod home;")
    );

    let again = Project::load_from(memory.clone()).unwrap();

    assert_eq!(again.forms()[0].name, "Home");
    assert_eq!(again.handlers(), project.handlers());
}

#[test]
fn a_project_survives_a_trip_through_a_zip() {
    let registry = registry();
    let dir = TempDir::new().unwrap();
    let folder = new_project_from(dir.path().join("trip"), &registry, Template::Contacts).unwrap();
    let zip = write_zip(folder.storage().as_ref()).unwrap();

    // Into memory, as the browser opens it.
    let memory: Arc<dyn ProjectStorage> = Arc::new(MemoryStorage::new("trip"));

    assert_eq!(
        extract_zip(&zip, memory.as_ref()).unwrap(),
        folder.storage().files().unwrap().len()
    );
    assert_eq!(
        snapshot(memory.as_ref()),
        snapshot(folder.storage().as_ref())
    );

    let opened = Project::load_from(memory.clone()).unwrap();

    assert_eq!(opened.forms(), folder.forms());
    assert_eq!(opened.handlers(), folder.handlers());

    // And back to a folder, as it is downloaded.
    let back = TempDir::new().unwrap();

    extract_zip(
        &write_zip(memory.as_ref()).unwrap(),
        &FolderStorage::new(back.path()),
    )
    .unwrap();
    assert_eq!(
        snapshot(&FolderStorage::new(back.path())),
        snapshot(folder.storage().as_ref())
    );
    assert!(Project::load(back.path()).is_ok());
}

#[test]
fn a_zip_of_the_project_folder_opens_as_the_project() {
    let memory = MemoryStorage::new("demo");

    memory
        .write(Path::new("demo/Cargo.toml"), b"[package]")
        .unwrap();
    memory
        .write(Path::new("demo/src/main.rs"), b"fn main() {}")
        .unwrap();

    let files = read_zip(&write_zip(&memory).unwrap()).unwrap();
    let paths: Vec<&Path> = files.iter().map(|f| f.path.as_path()).collect();

    assert_eq!(paths, [Path::new("Cargo.toml"), Path::new("src/main.rs")]);

    // Without a Cargo.toml in it, the folder is kept.
    let other = MemoryStorage::new("other");

    other.write(Path::new("src/main.rs"), b"").unwrap();
    assert_eq!(
        read_zip(&write_zip(&other).unwrap()).unwrap()[0].path,
        Path::new("src/main.rs")
    );
}

#[test]
fn copy_project_copies_every_file() {
    let from = MemoryStorage::new("a");
    let to = MemoryStorage::new("b");

    from.write(Path::new("Cargo.toml"), b"x").unwrap();
    from.write(Path::new("src/main.rs"), b"y").unwrap();
    assert_eq!(copy_project(&from, &to).unwrap(), 2);
    assert_eq!(snapshot(&from), snapshot(&to));
}

#[test]
fn settings_are_read_and_written_through_a_storage() {
    let memory = MemoryStorage::new("config");
    let mut settings = Settings::default();
    let rel = Path::new("chassis/settings.json");

    settings.opened(Path::new("/projects/demo"));
    settings.write_to(&memory, rel).unwrap();
    assert_eq!(memory.files().unwrap(), [rel]);
    assert_eq!(
        Settings::read_from(&memory, rel).recent,
        [PathBuf::from("/projects/demo")]
    );
    assert_eq!(
        Settings::read_from(&memory, Path::new("missing.json")).recent,
        Vec::<PathBuf>::new()
    );
}

/// One entry of a hand-made zip, to build zips Chassis would never write.
struct Raw {
    /// The name.
    name: &'static str,
    /// The stored data, already compressed if `method` says so.
    data: Vec<u8>,
    /// The compression method.
    method: u16,
    /// The general-purpose flags.
    flags: u16,
    /// The CRC-32 the zip claims.
    crc: u32,
    /// The unpacked size the zip claims.
    size: u32,
    /// The "made by" version: the high byte is the system (3 is Unix).
    made_by: u16,
    /// The Unix mode, in the high half of the external attributes.
    mode: u32,
}

impl Raw {
    /// A plain stored file.
    fn file(name: &'static str, data: &[u8]) -> Raw {
        Raw {
            name,
            data: data.to_vec(),
            method: 0,
            flags: 0,
            crc: crc32fast::hash(data),
            size: data.len() as u32,
            made_by: 3 << 8 | 20,
            mode: 0o100_644,
        }
    }
}

/// Builds a zip from hand-made entries.
fn raw_zip(entries: &[Raw]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    let put16 = |v: &mut Vec<u8>, n: u16| v.extend_from_slice(&n.to_le_bytes());
    let put32 = |v: &mut Vec<u8>, n: u32| v.extend_from_slice(&n.to_le_bytes());

    for e in entries {
        let offset = out.len() as u32;

        put32(&mut out, 0x0403_4b50);
        put16(&mut out, 20);
        put16(&mut out, e.flags);
        put16(&mut out, e.method);
        put32(&mut out, 0);
        put32(&mut out, e.crc);
        put32(&mut out, e.data.len() as u32);
        put32(&mut out, e.size);
        put16(&mut out, e.name.len() as u16);
        put16(&mut out, 0);
        out.extend_from_slice(e.name.as_bytes());
        out.extend_from_slice(&e.data);

        put32(&mut central, 0x0201_4b50);
        put16(&mut central, e.made_by);
        put16(&mut central, 20);
        put16(&mut central, e.flags);
        put16(&mut central, e.method);
        put32(&mut central, 0);
        put32(&mut central, e.crc);
        put32(&mut central, e.data.len() as u32);
        put32(&mut central, e.size);
        put16(&mut central, e.name.len() as u16);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put32(&mut central, e.mode << 16);
        put32(&mut central, offset);
        central.extend_from_slice(e.name.as_bytes());
    }

    let at = out.len() as u32;

    out.extend_from_slice(&central);
    put32(&mut out, 0x0605_4b50);
    put16(&mut out, 0);
    put16(&mut out, 0);
    put16(&mut out, entries.len() as u16);
    put16(&mut out, entries.len() as u16);
    put32(&mut out, central.len() as u32);
    put32(&mut out, at);
    put16(&mut out, 0);
    out
}

#[test]
fn a_hand_made_zip_is_read() {
    let deflated = miniz_oxide::deflate::compress_to_vec(b"hello hello hello", 6);
    let zip = raw_zip(&[
        Raw::file("src/", b""),
        Raw::file("Cargo.toml", b"[package]"),
        Raw {
            method: 8,
            size: 17,
            crc: crc32fast::hash(b"hello hello hello"),
            data: deflated,
            ..Raw::file("src/main.rs", b"")
        },
    ]);
    let files = read_zip(&zip).unwrap();

    assert_eq!(files.len(), 2);
    assert_eq!(files[1].bytes, b"hello hello hello");
}

#[test]
fn a_hostile_zip_is_refused_and_nothing_is_written() {
    let bomb = vec![0u8; 1 << 20];
    let bomb_data = miniz_oxide::deflate::compress_to_vec(&bomb, 10);
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("a parent folder", raw_zip(&[Raw::file("../evil.rs", b"x")])),
        (
            "a nested parent",
            raw_zip(&[Raw::file("src/../../evil.rs", b"x")]),
        ),
        ("an absolute path", raw_zip(&[Raw::file("/etc/evil", b"x")])),
        ("a drive", raw_zip(&[Raw::file("C:/evil", b"x")])),
        ("a backslash", raw_zip(&[Raw::file("..\\evil", b"x")])),
        (
            "the same file twice",
            raw_zip(&[Raw::file("a.rs", b"x"), Raw::file("a.rs", b"y")]),
        ),
        (
            "a file where a folder is",
            raw_zip(&[Raw::file("src", b"x"), Raw::file("src/main.rs", b"y")]),
        ),
        (
            "a link",
            raw_zip(&[Raw {
                mode: 0o120_777,
                ..Raw::file("link", b"/etc/passwd")
            }]),
        ),
        (
            "an encrypted file",
            raw_zip(&[Raw {
                flags: 1,
                ..Raw::file("secret", b"x")
            }]),
        ),
        (
            "another compression",
            raw_zip(&[Raw {
                method: 12,
                ..Raw::file("a.rs", b"x")
            }]),
        ),
        (
            "a wrong checksum",
            raw_zip(&[Raw {
                crc: 1,
                ..Raw::file("a.rs", b"x")
            }]),
        ),
        (
            "a file larger than it says (a zip bomb)",
            raw_zip(&[Raw {
                method: 8,
                size: 1024,
                crc: crc32fast::hash(&bomb),
                data: bomb_data,
                ..Raw::file("bomb", b"")
            }]),
        ),
        (
            "a file over the size limit",
            raw_zip(&[Raw {
                size: (MAX_FILE_BYTES + 1) as u32,
                ..Raw::file("huge", b"x")
            }]),
        ),
        (
            "too many files",
            raw_zip(
                &(0..=MAX_FILES)
                    .map(|_| Raw::file("a/", b""))
                    .collect::<Vec<_>>(),
            ),
        ),
        ("not a zip", b"just some text, no zip here".to_vec()),
        ("an empty file", Vec::new()),
    ];

    for (what, zip) in cases {
        let storage = MemoryStorage::new("target");

        assert!(read_zip(&zip).is_err(), "{what}");
        assert!(extract_zip(&zip, &storage).is_err(), "{what}");
        assert!(storage.is_empty(), "{what}: something was written");
    }

    // A good file before a bad one is not written either.
    let storage = MemoryStorage::new("target");
    let mixed = raw_zip(&[Raw::file("good.rs", b"x"), Raw::file("../evil", b"y")]);

    assert!(matches!(
        extract_zip(&mixed, &storage),
        Err(ArchiveError::BadPath(_))
    ));
    assert!(storage.is_empty());
}

#[test]
fn a_cut_short_zip_is_refused() {
    let storage = MemoryStorage::new("demo");

    storage
        .write(Path::new("Cargo.toml"), b"[package]")
        .unwrap();

    let zip = write_zip(&storage).unwrap();

    for len in [zip.len() - 1, zip.len() / 2, 10] {
        assert!(read_zip(&zip[..len]).is_err(), "{len}");
    }

    assert!(zip.len() < archive::MAX_ZIP_BYTES);
}
