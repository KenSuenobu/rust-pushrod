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

//! Adding, renaming, duplicating, and deleting resources in memory, their ID constants, and
//! IDs that never change.

use chassis::project::io::starter_resources;
use chassis::project::resources::{
    self, ResourceKind, add, copy_name, delete, duplicate, id_constant, id_of, is_identifier,
    names, rename, validate_name,
};
use pushrod::form::codegen::generate_ids;
use pushrod::form::resources::{AlertKind, AlertResource, ImageListIcon, ImageListResource};
use pushrod::form::{FormFile, ObjectRecord, SymbolKind};

/// The kinds that are resource tables (every kind but forms).
const TABLES: [ResourceKind; 5] = [
    ResourceKind::Menus,
    ResourceKind::Strings,
    ResourceKind::Images,
    ResourceKind::Icons,
    ResourceKind::Files,
];

/// A new project's file (`MainWindow`) with an image, so icons can be added.
fn file() -> FormFile {
    let mut file = starter_resources();

    add(&mut file, ResourceKind::Images, "LOGO").unwrap();
    file
}

#[test]
fn every_kind_can_be_added_with_a_name() {
    let mut file = file();

    add(&mut file, ResourceKind::Forms, "ContactDialog").unwrap();

    for kind in TABLES {
        add(&mut file, kind, "SAMPLE").unwrap();
        assert!(
            names(&file, kind).contains(&"SAMPLE".to_string()),
            "{kind:?}"
        );
    }

    assert_eq!(
        names(&file, ResourceKind::Forms),
        ["MainWindow", "ContactDialog"]
    );

    // The file is still valid and generates its IDs.
    let ids = generate_ids(&file).unwrap();

    assert!(
        ids.contains("pub const CONTACT_DIALOG: FormId = FormId(2);"),
        "{ids}"
    );
    assert!(ids.contains("pub const SAMPLE: IconId"), "{ids}");
}

#[test]
fn a_new_form_is_an_empty_640_by_480_panel() {
    let mut file = file();

    add(&mut file, ResourceKind::Forms, "Settings").unwrap();

    let root = file.form("Settings").unwrap().root as usize;

    assert_eq!(file.objects[root].type_name, "pushrod.panel");
    assert_eq!(
        (file.objects[root].width, file.objects[root].height),
        (640, 480)
    );
    assert!(file.children(root as u32).is_empty());
}

#[test]
fn an_icon_needs_an_image() {
    let mut file = starter_resources();
    let error = add(&mut file, ResourceKind::Icons, "APP_ICON").unwrap_err();

    assert_eq!(error.0, "An icon shows an image: add an image first");
}

#[test]
fn names_must_be_identifiers() {
    assert!(is_identifier("SAVE_FAILED"));
    assert!(is_identifier("ContactDialog2"));
    assert!(!is_identifier(""));
    assert!(!is_identifier("2nd"));
    assert!(!is_identifier("_hidden"));
    assert!(!is_identifier("logo.png"));
    assert!(!is_identifier("two words"));

    let mut file = file();

    assert!(add(&mut file, ResourceKind::Strings, "logo.png").is_err());
    assert!(add(&mut file, ResourceKind::Strings, "").is_err());
}

#[test]
fn names_must_be_unique_as_names_constants_and_modules() {
    let mut file = file();

    add(&mut file, ResourceKind::Strings, "SAVE_FAILED").unwrap();

    let same = add(&mut file, ResourceKind::Strings, "SAVE_FAILED").unwrap_err();

    assert_eq!(same.0, "A string named SAVE_FAILED already exists");

    let constant = add(&mut file, ResourceKind::Strings, "SaveFailed").unwrap_err();

    assert_eq!(
        constant.0,
        "SaveFailed and SAVE_FAILED would both be the constant SAVE_FAILED"
    );

    // The same name in another kind is fine.
    add(&mut file, ResourceKind::Files, "SAVE_FAILED").unwrap();

    // A form may not be named like a keyword or a generated module.
    assert!(add(&mut file, ResourceKind::Forms, "Strings").is_err());
    assert!(add(&mut file, ResourceKind::Forms, "loop").is_err());
    assert!(
        add(&mut file, ResourceKind::Forms, "Main_Window").is_err(),
        "same module"
    );
}

#[test]
fn renaming_keeps_the_id_and_the_place() {
    let mut file = file();

    for name in ["FIRST", "SECOND", "THIRD"] {
        add(&mut file, ResourceKind::Strings, name).unwrap();
    }

    let id = id_of(&file, ResourceKind::Strings, "SECOND").unwrap();

    rename(&mut file, ResourceKind::Strings, "SECOND", "MIDDLE").unwrap();

    assert_eq!(
        names(&file, ResourceKind::Strings),
        ["FIRST", "MIDDLE", "THIRD"]
    );
    assert_eq!(id_of(&file, ResourceKind::Strings, "MIDDLE"), Some(id));
    assert_eq!(id_of(&file, ResourceKind::Strings, "SECOND"), None);
}

#[test]
fn renaming_a_form_keeps_its_id() {
    let mut file = file();

    add(&mut file, ResourceKind::Forms, "ContactDialog").unwrap();
    rename(
        &mut file,
        ResourceKind::Forms,
        "ContactDialog",
        "PersonDialog",
    )
    .unwrap();

    assert_eq!(file.form("PersonDialog").unwrap().id, 2);

    let ids = generate_ids(&file).unwrap();

    assert!(
        ids.contains("pub const PERSON_DIALOG: FormId = FormId(2);"),
        "{ids}"
    );
    assert!(ids.contains("pub mod person_dialog {}"), "{ids}");
}

#[test]
fn rename_is_validated() {
    let mut file = file();

    add(&mut file, ResourceKind::Strings, "OK_LABEL").unwrap();
    add(&mut file, ResourceKind::Strings, "CANCEL_LABEL").unwrap();

    assert!(rename(&mut file, ResourceKind::Strings, "OK_LABEL", "CANCEL_LABEL").is_err());
    assert!(rename(&mut file, ResourceKind::Strings, "OK_LABEL", "9").is_err());
    assert!(rename(&mut file, ResourceKind::Strings, "MISSING", "OTHER").is_err());

    // Renaming to the same name, or to a new spelling of the same constant, is fine.
    rename(&mut file, ResourceKind::Strings, "OK_LABEL", "OK_LABEL").unwrap();
    rename(&mut file, ResourceKind::Strings, "OK_LABEL", "OkLabel").unwrap();
    assert!(validate_name(&file, ResourceKind::Strings, "OK_LABEL", Some("OkLabel")).is_ok());
}

#[test]
fn duplicates_get_a_free_copy_name() {
    let mut file = file();

    add(&mut file, ResourceKind::Strings, "SAVE_FAILED").unwrap();

    assert_eq!(
        copy_name(&file, ResourceKind::Strings, "SAVE_FAILED"),
        "SAVE_FAILED_COPY"
    );
    assert_eq!(
        duplicate(&mut file, ResourceKind::Strings, "SAVE_FAILED").unwrap(),
        "SAVE_FAILED_COPY"
    );
    assert_eq!(
        duplicate(&mut file, ResourceKind::Strings, "SAVE_FAILED").unwrap(),
        "SAVE_FAILED_COPY2"
    );
    assert_eq!(
        duplicate(&mut file, ResourceKind::Forms, "MainWindow").unwrap(),
        "MainWindowCopy"
    );
}

#[test]
fn a_duplicated_value_is_a_copy() {
    let mut file = file();
    let id = file
        .resources
        .strings
        .add("GREETING", "Hello".to_string())
        .unwrap();

    duplicate(&mut file, ResourceKind::Strings, "GREETING").unwrap();

    let copy = file.resources.strings.by_name("GREETING_COPY").unwrap();

    assert_eq!(copy.value, "Hello");
    assert_ne!(copy.id, id);
}

#[test]
fn a_duplicated_form_copies_its_widgets_and_symbols() {
    let mut file = file();
    let root = file.form("MainWindow").unwrap().root;
    let ok = file.add_object(Some(root), ObjectRecord::new("pushrod.button"));

    file.add_symbol(SymbolKind::Id, ok, "OK_BUTTON");

    let copy = duplicate(&mut file, ResourceKind::Forms, "MainWindow").unwrap();
    let copy_root = file.form(&copy).unwrap().root;
    let children = file.children(copy_root);

    assert_eq!(children.len(), 1);
    assert_ne!(children[0], ok);
    assert_eq!(
        file.objects[children[0] as usize].type_name,
        "pushrod.button"
    );

    let ids = generate_ids(&file).unwrap();

    assert!(ids.contains("pub mod main_window_copy {"), "{ids}");
    assert_eq!(
        ids.matches("pub const OK_BUTTON: FormIndex").count(),
        2,
        "{ids}"
    );
}

#[test]
fn deleting_refuses_what_is_still_used() {
    let mut file = file();

    add(&mut file, ResourceKind::Icons, "APP_ICON").unwrap();

    let image = delete(&mut file, ResourceKind::Images, "LOGO").unwrap_err();

    assert_eq!(
        image.0,
        "LOGO is used by icon APP_ICON; change or delete that first"
    );

    let title = file
        .resources
        .strings
        .add("TITLE", "Sample".into())
        .unwrap();

    file.resources
        .alerts
        .add(
            "ALERT",
            AlertResource::new(AlertKind::Info, title, title, Vec::new()),
        )
        .unwrap();

    assert_eq!(
        resources::users(&file, ResourceKind::Strings, "TITLE"),
        ["alert ALERT"]
    );
    assert!(delete(&mut file, ResourceKind::Strings, "TITLE").is_err());

    delete(&mut file, ResourceKind::Icons, "APP_ICON").unwrap();
    delete(&mut file, ResourceKind::Images, "LOGO").unwrap();
    assert!(delete(&mut file, ResourceKind::Images, "LOGO").is_err());
}

#[test]
fn deleting_refuses_an_image_an_image_list_uses() {
    let mut file = file();

    add(&mut file, ResourceKind::Images, "SAVE_2X").unwrap();

    let logo = id_of(&file, ResourceKind::Images, "LOGO").unwrap();
    let save_2x = id_of(&file, ResourceKind::Images, "SAVE_2X").unwrap();

    file.resources
        .image_lists
        .add(
            "EDIT_ICONS",
            ImageListResource::new(16, true, vec![ImageListIcon::new("save", logo, None)]),
        )
        .unwrap();
    file.resources
        .image_lists
        .add(
            "HIDPI_ICONS",
            ImageListResource::new(
                16,
                true,
                vec![ImageListIcon::new("save", logo, Some(save_2x))],
            ),
        )
        .unwrap();

    assert_eq!(
        resources::users(&file, ResourceKind::Images, "LOGO"),
        ["image list EDIT_ICONS", "image list HIDPI_ICONS"]
    );
    assert_eq!(
        resources::users(&file, ResourceKind::Images, "SAVE_2X"),
        ["image list HIDPI_ICONS"]
    );

    let error = delete(&mut file, ResourceKind::Images, "SAVE_2X").unwrap_err();

    assert_eq!(
        error.0,
        "SAVE_2X is used by image list HIDPI_ICONS; change or delete that first"
    );
    assert!(delete(&mut file, ResourceKind::Images, "LOGO").is_err());
    assert!(names(&file, ResourceKind::Images).contains(&"LOGO".to_string()));
    assert!(names(&file, ResourceKind::Images).contains(&"SAVE_2X".to_string()));
}

#[test]
fn ids_never_change_when_other_resources_are_added_or_removed() {
    let mut file = file();

    for kind in TABLES.into_iter().chain([ResourceKind::Forms]) {
        let (a, b, c) = match kind {
            ResourceKind::Forms => ("FormA", "FormB", "FormC"),
            _ => ("ALPHA", "BRAVO", "CHARLIE"),
        };

        add(&mut file, kind, a).unwrap();
        add(&mut file, kind, b).unwrap();

        let a_id = id_of(&file, kind, a).unwrap();
        let b_id = id_of(&file, kind, b).unwrap();

        delete(&mut file, kind, a).unwrap();
        add(&mut file, kind, c).unwrap();
        delete(&mut file, kind, c).unwrap();

        assert_eq!(
            id_of(&file, kind, b),
            Some(b_id),
            "{kind:?}: B keeps its ID"
        );

        // Re-adding A gives it a new ID: deleted IDs are never reused.
        add(&mut file, kind, a).unwrap();
        assert!(id_of(&file, kind, a).unwrap() > a_id, "{kind:?}");
        assert_ne!(id_of(&file, kind, a), Some(b_id));
    }

    // And they survive a save and reload.
    let back = FormFile::from_bytes(&file.to_bytes().unwrap()).unwrap();

    for kind in ResourceKind::ALL {
        for name in names(&file, kind) {
            assert_eq!(
                id_of(&back, kind, &name),
                id_of(&file, kind, &name),
                "{name}"
            );
        }
    }
}

#[test]
fn id_constants_are_the_generated_names() {
    let mut file = file();

    add(&mut file, ResourceKind::Forms, "ContactDialog").unwrap();
    add(&mut file, ResourceKind::Strings, "SAVE_FAILED").unwrap();

    let ids = generate_ids(&file).unwrap();

    for (kind, name, expected) in [
        (ResourceKind::Images, "LOGO", "ids::images::LOGO"),
        (
            ResourceKind::Strings,
            "SAVE_FAILED",
            "ids::strings::SAVE_FAILED",
        ),
        (
            ResourceKind::Forms,
            "ContactDialog",
            "ids::forms::CONTACT_DIALOG",
        ),
    ] {
        let constant = id_constant(kind, name).unwrap();

        assert_eq!(constant, expected);

        // The module and constant appear in the generated code.
        let (module, name) = constant
            .trim_start_matches("ids::")
            .split_once("::")
            .unwrap();

        assert!(ids.contains(&format!("pub mod {module} {{")), "{module}");
        assert!(ids.contains(&format!("pub const {name}:")), "{name}");
    }
}
