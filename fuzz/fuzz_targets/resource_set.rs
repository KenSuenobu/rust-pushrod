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

//! `resource_set`: bytes into a resource set, then every lookup by typed ID and by name, for the
//! IDs the file holds and for IDs it does not (`0`, the next ID, `u32::MAX`, and IDs taken from
//! the input).
//!
//! A resource set stores each image in the process-wide image store for the life of the process,
//! so the image bytes are cleared before the set is built; otherwise millions of runs would fill
//! memory with images nobody frees.  The image IDs, and so the icon lookups, are kept.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pushrod::form::{FormFile, ResourceTable};
use pushrod::resource::{
    AlertId, FileId, FormId, IconId, ImageId, MenuId, ResourceKind, ResourceSet, StringId,
};

/// The IDs to look up in a table: each entry's, then IDs that name nothing.
fn ids<T>(table: &ResourceTable<T>, extra: &[u32]) -> Vec<u32> {
    let mut out: Vec<u32> = table.iter().map(|e| e.id).collect();

    out.extend([0, table.next_id(), u32::MAX]);
    out.extend_from_slice(extra);
    out
}

/// The names to look up in a table: each entry's, and one that is not there.
fn names<T>(table: &ResourceTable<T>) -> Vec<String> {
    let mut out: Vec<String> = table.iter().map(|e| e.name.clone()).collect();

    out.push("NOT_THERE".to_string());
    out
}

/// Looks every name up by kind and checks the ID found names a resource of the set.
fn find_all<K: ResourceKind + Copy>(set: &ResourceSet, names: &[String], has: impl Fn(K) -> bool) {
    for name in names {
        if let Some(id) = K::find_in(set, name) {
            assert!(has(id), "a name found an ID that names nothing");
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let Ok(mut file) = FormFile::from_bytes(data) else {
        return;
    };
    let image_ids: Vec<u32> = file.resources.images.iter().map(|e| e.id).collect();

    for id in image_ids {
        if let Some(bytes) = file.resources.images.get_mut(id) {
            bytes.clear();
        }
    }

    let extra: Vec<u32> = data
        .as_chunks::<4>()
        .0
        .iter()
        .take(4)
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    let res = file.resources.clone();
    let forms: Vec<(u32, String)> = file.forms.iter().map(|f| (f.id, f.name.clone())).collect();
    let Ok(set) = ResourceSet::from_file(file) else {
        return;
    };

    for id in ids(&res.strings, &extra) {
        assert_eq!(
            set.string(StringId(id)),
            res.strings.get(id).map(|e| e.value.as_str())
        );
    }
    for id in ids(&res.images, &extra) {
        assert_eq!(
            set.image(ImageId(id)).is_some(),
            res.images.get(id).is_some()
        );
    }
    for id in ids(&res.icons, &extra) {
        if let Some(icon) = set.icon(IconId(id)) {
            let stored = &res.icons.get(id).expect("an icon the file holds").value;
            let image = set.image(ImageId(stored.image)).expect("the icon's image");

            assert!(icon.image.is_same(&image), "an icon shows another image");
            assert_eq!(icon.caption, stored.caption);
        }
    }
    for id in ids(&res.files, &extra) {
        assert_eq!(
            set.file_data(FileId(id)),
            res.files.get(id).map(|e| e.value.data.as_slice())
        );
    }
    for id in ids(&res.menus, &extra) {
        assert_eq!(set.menu(MenuId(id)), res.menus.get(id).map(|e| &e.value));
    }
    for id in ids(&res.alerts, &extra) {
        assert_eq!(set.alert(AlertId(id)), res.alerts.get(id).map(|e| &e.value));
    }
    for (id, name) in &forms {
        assert_eq!(set.form_name(FormId(*id)), Some(name.as_str()));
        assert!(FormId::find_in(&set, name).is_some());
    }
    for id in extra {
        let _ = set.form_name(FormId(id));
    }

    find_all::<StringId>(&set, &names(&res.strings), |id| set.string(id).is_some());
    find_all::<ImageId>(&set, &names(&res.images), |id| set.image(id).is_some());
    find_all::<IconId>(&set, &names(&res.icons), |id| {
        res.icons.get(id.get()).is_some()
    });
    find_all::<FileId>(&set, &names(&res.files), |id| set.file_data(id).is_some());
    find_all::<MenuId>(&set, &names(&res.menus), |id| set.menu(id).is_some());
    find_all::<AlertId>(&set, &names(&res.alerts), |id| set.alert(id).is_some());
});
