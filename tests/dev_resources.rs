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

//! Tests for `Resources::load_dev`: the file on disk in a debug build, the embedded copy when the
//! file is missing, the `PUSHROD_RESOURCES` override, and the embedded copy only in a release
//! build.  One test holds every step that sets the environment variable, because the variable
//! belongs to the whole process.  Sample data is fictional.
#![allow(unsafe_code)]

use pushrod::form::{FormFile, ObjectRecord};
use pushrod::resource::{ResourceSource, Resources, StringId};

/// Builds the bytes of a file whose string 1 is `greeting`.
fn sample(greeting: &str) -> Vec<u8> {
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("pushrod.panel"));

    file.add_form("main", root);
    file.resources
        .strings
        .add("HELLO", greeting.to_string())
        .unwrap();

    file.to_bytes().unwrap()
}

/// Returns a path in the scratch directory that no other test uses.
fn scratch(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "pushrod-dev-resources-{}-{name}",
        std::process::id()
    ))
}

#[test]
#[cfg_attr(miri, ignore = "file system access, which Miri's isolation blocks")]
fn load_dev_reads_the_disk_in_debug_and_the_embedded_copy_in_release() {
    let embedded = sample("Embedded");
    let disk = scratch("disk.prsc");
    let missing = scratch("missing.prsc");
    let other = scratch("other.prsc");

    std::fs::write(&disk, sample("Disk")).unwrap();
    std::fs::write(&other, sample("Override")).unwrap();

    // SAFETY: this is the only test in this process, so nothing else reads the environment.
    unsafe { std::env::remove_var("PUSHROD_RESOURCES") };

    let (resources, source) = Resources::load_dev(&disk, &embedded).unwrap();

    if cfg!(debug_assertions) {
        assert_eq!(source, ResourceSource::Disk(disk.clone()));
        assert_eq!(resources.string(StringId(1)), Some("Disk"));
    } else {
        assert_eq!(source, ResourceSource::Embedded);
        assert_eq!(resources.string(StringId(1)), Some("Embedded"));
    }

    // A missing file uses the embedded copy.
    let (resources, source) = Resources::load_dev(&missing, &embedded).unwrap();

    assert_eq!(source, ResourceSource::Embedded);
    assert_eq!(resources.string(StringId(1)), Some("Embedded"));

    // PUSHROD_RESOURCES replaces the path in a debug build, and is ignored in a release build.
    // SAFETY: as above.
    unsafe { std::env::set_var("PUSHROD_RESOURCES", &other) };

    let (resources, source) = Resources::load_dev(&disk, &embedded).unwrap();

    if cfg!(debug_assertions) {
        assert_eq!(source, ResourceSource::Disk(other.clone()));
        assert_eq!(resources.string(StringId(1)), Some("Override"));
    } else {
        assert_eq!(source, ResourceSource::Embedded);
    }

    // The override pointing at nothing falls back too.
    // SAFETY: as above.
    unsafe { std::env::set_var("PUSHROD_RESOURCES", &missing) };

    let (_, source) = Resources::load_dev(&disk, &embedded).unwrap();

    assert_eq!(source, ResourceSource::Embedded);

    // A malformed file on disk is an error in a debug build, not a silent fall back.
    // SAFETY: as above.
    unsafe { std::env::remove_var("PUSHROD_RESOURCES") };
    std::fs::write(&disk, b"not a resource file").unwrap();

    let result = Resources::load_dev(&disk, &embedded);

    assert_eq!(result.is_err(), cfg!(debug_assertions));

    let _ = std::fs::remove_file(&disk);
    let _ = std::fs::remove_file(&other);
}
