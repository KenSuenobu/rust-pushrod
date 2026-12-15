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

//! The form format's 1.x compatibility promise (`docs/FORM_FORMAT.md`, "Compatibility promise";
//! #485): every committed version-1 sample form in `tests/forms/v1/` still loads, and still
//! means what it meant when it was written.
//!
//! The samples are frozen: never regenerate or edit them once Pushrod 1.0 is tagged.  A 1.x
//! release that adds to the format adds a *new* sample next to them.  Before the tag they can be
//! written again with:
//!
//! ```text
//! PUSHROD_WRITE_V1_SAMPLES=1 cargo test --test form_v1_samples -- --ignored
//! ```
//!
//! `pushrod-widgets/tests/form_loader.rs` loads the same files into an engine with the standard
//! widgets.  Sample data is fictional.

use pushrod::color::Color;
use pushrod::form::validation::{FormValidation, Validator, When};
use pushrod::form::{
    AlertKind, AlertResource, ChildLayout, FORMAT_VERSION, FileResource, FormFile, FormValue,
    IconResource, LayoutSpec, MenuItem, MenuKind, MenuResource, ObjectRecord, Property, SymbolKind,
};
use std::path::PathBuf;

/// The directory of the committed version-1 samples.
fn samples_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/forms/v1")
}

/// The bytes of a committed sample, built into the test binary so the tests that check them need
/// no file system access (Miri's isolation blocks it).
fn committed(name: &str) -> &'static [u8] {
    match name {
        "minimal.prsc" => include_bytes!("forms/v1/minimal.prsc"),
        "contact_form.prsc" => include_bytes!("forms/v1/contact_form.prsc"),
        "resources.prsc" => include_bytes!("forms/v1/resources.prsc"),
        _ => panic!("{name} is not a committed sample"),
    }
}

/// The smallest useful file: one form holding one empty panel.  It has no resource section, so
/// its header is 56 bytes long.
fn minimal() -> FormFile {
    let mut file = FormFile::new();
    let mut panel = ObjectRecord::new("pushrod.panel");

    panel.width = 200;
    panel.height = 100;
    let root = file.add_object(None, panel);

    file.add_form("main", root);
    file
}

/// A contact form: a column layout holding labels, text fields and an OK button, with child
/// layouts, every kind of named value, an image, symbols, validators and validation settings.
fn contact_form() -> FormFile {
    let mut file = FormFile::new();
    let logo = file.add_image("logo", vec![0x89, b'P', b'N', b'G']);
    let mut panel = ObjectRecord::new("pushrod.panel");

    panel.width = 320;
    panel.height = 240;
    panel
        .properties
        .push(Property::Layout(LayoutSpec::new(1, vec![8, 4])));
    panel.properties.push(Property::ValidationSettings(
        FormValidation::new(0)
            .when(When::OnChange)
            .disable_default_when_invalid(true)
            .settings_record(),
    ));
    let root = file.add_object(None, panel);

    let mut name_label = ObjectRecord::new("pushrod.text");

    name_label.width = 120;
    name_label.height = 20;
    name_label
        .properties
        .push(Property::named("text", FormValue::Text("Name".into())));
    name_label.properties.push(Property::named(
        "color",
        FormValue::Color(Color::RGBA(0, 0, 128, 255)),
    ));
    file.add_object(Some(root), name_label);

    let mut name = ObjectRecord::new("pushrod.text_field");

    name.width = 200;
    name.height = 24;
    name.properties.push(Property::named(
        "placeholder",
        FormValue::Text("Jane Doe".into()),
    ));
    name.properties
        .push(Property::named("max_length", FormValue::Int(40)));
    let mut stretch = ChildLayout::default();
    stretch.stretch = 1;
    stretch.margins = [2, 2, 2, 2];
    name.properties.push(Property::ChildLayout(stretch));
    name.properties.push(Property::Validator(
        Validator::required("Name is required").to_record(None, |_| None),
    ));
    name.properties.push(Property::Validator(
        Validator::length(2, 40, "Use 2 to 40 characters").to_record(None, |_| None),
    ));
    let name = file.add_object(Some(root), name);

    let mut email = ObjectRecord::new("pushrod.text_field");

    email.width = 200;
    email.height = 24;
    email.properties.push(Property::named(
        "placeholder",
        FormValue::Text("jane.doe@example.com".into()),
    ));
    email.properties.push(Property::Validator(
        Validator::pattern(r"^[^@\s]+@[^@\s]+$", "Enter an e-mail address")
            .unwrap()
            .to_record(Some(When::OnLeave), |_| None),
    ));
    let email = file.add_object(Some(root), email);

    let mut ok = ObjectRecord::new("pushrod.button");

    ok.width = 80;
    ok.height = 24;
    ok.properties
        .push(Property::named("text", FormValue::Text("OK".into())));
    ok.properties
        .push(Property::named("enabled", FormValue::Bool(true)));
    ok.properties
        .push(Property::named("icon", FormValue::Image(logo)));
    let ok = file.add_object(Some(root), ok);

    let mut progress = ObjectRecord::new("pushrod.progress_bar");

    progress.width = 200;
    progress.height = 12;
    progress
        .properties
        .push(Property::named("value", FormValue::Float(0.25)));
    file.add_object(Some(root), progress);

    file.add_form("contact", root);
    file.add_symbol(SymbolKind::Id, name, "NAME_FIELD");
    file.add_symbol(SymbolKind::Id, email, "EMAIL_FIELD");
    file.add_symbol(SymbolKind::Id, ok, "OK_BUTTON");
    file.add_symbol(SymbolKind::Action, 1, "submit");
    file
}

/// A file with one entry of every resource kind, and a form whose widgets refer to them.  It has
/// a resource section, so its header is 64 bytes long.
fn resources() -> FormFile {
    let mut file = FormFile::new();
    let r = &mut file.resources;
    let title = r.strings.add("SAVE_TITLE", "Save failed".into()).unwrap();
    let message = r
        .strings
        .add("SAVE_MESSAGE", "The notes could not be saved.".into())
        .unwrap();
    let retry = r.strings.add("RETRY", "Retry".into()).unwrap();
    let greeting = r.strings.add("GREETING", "Hello".into()).unwrap();
    let image = r
        .images
        .add("NOTE", vec![0x89, b'P', b'N', b'G', 0, 1])
        .unwrap();
    let icon = r
        .icons
        .add(
            "NOTES",
            IconResource::new(image, None, Some(image), "Notes".into()),
        )
        .unwrap();

    r.files
        .add(
            "README",
            FileResource::new("text/plain".into(), b"Sample notes".to_vec()),
        )
        .unwrap();
    r.menus
        .add(
            "MAIN_MENU",
            MenuResource::new(
                MenuKind::Bar,
                vec![MenuItem::submenu(
                    "File",
                    vec![
                        MenuItem::command("Save", "save").with_shortcut("Ctrl+S"),
                        MenuItem::Separator,
                        MenuItem::command("Quit", "quit"),
                    ],
                )],
            ),
        )
        .unwrap();
    r.menus
        .add(
            "NOTE_MENU",
            MenuResource::new(MenuKind::Context, vec![MenuItem::command("Copy", "copy")]),
        )
        .unwrap();
    r.alerts
        .add(
            "SAVE_FAILED",
            AlertResource::new(AlertKind::Error, title, message, vec![retry]),
        )
        .unwrap();

    let mut panel = ObjectRecord::new("pushrod.panel");

    panel.width = 200;
    panel.height = 120;
    let root = file.add_object(None, panel);
    let mut text = ObjectRecord::new("pushrod.text");

    text.width = 120;
    text.height = 20;
    text.properties
        .push(Property::named("text", FormValue::String(greeting)));
    file.add_object(Some(root), text);

    let mut notes = ObjectRecord::new("pushrod.icon");

    notes.y = 30;
    notes.width = 64;
    notes.height = 64;
    notes
        .properties
        .push(Property::named("path", FormValue::IconResource(icon)));
    file.add_object(Some(root), notes);

    file.add_form("notes", root);
    file
}

/// Every sample, by file name, as built in code.
fn samples() -> Vec<(&'static str, FormFile)> {
    vec![
        ("minimal.prsc", minimal()),
        ("contact_form.prsc", contact_form()),
        ("resources.prsc", resources()),
    ]
}

#[test]
fn every_committed_version_1_sample_loads_and_keeps_its_meaning() {
    for (name, built) in samples() {
        let bytes = committed(name);

        assert_eq!(&bytes[0..4], b"PRSC", "{name}: magic");
        assert_eq!(
            u16::from_le_bytes([bytes[4], bytes[5]]),
            1,
            "{name}: a version-1 file"
        );

        let loaded = FormFile::from_bytes(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));

        assert_eq!(loaded, built, "{name}: reads back as written");
    }
}

#[test]
#[cfg_attr(miri, ignore = "file system access, which Miri's isolation blocks")]
fn every_file_in_the_samples_directory_loads() {
    // A sample added later (by a 1.x release) is checked too, even before it gets its own test.
    let mut count = 0;

    for entry in std::fs::read_dir(samples_dir()).unwrap() {
        let path = entry.unwrap().path();

        if path.extension().is_some_and(|e| e == "prsc") {
            let bytes = std::fs::read(&path).unwrap();

            FormFile::from_bytes(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            count += 1;
        }
    }
    assert!(count >= samples().len(), "the samples are committed");
}

#[test]
fn the_samples_cover_both_header_lengths() {
    let header = |name: &str| {
        let bytes = committed(name);

        u16::from_le_bytes([bytes[6], bytes[7]])
    };

    assert_eq!(header("minimal.prsc"), 56, "no resource section");
    assert_eq!(header("resources.prsc"), 64, "a resource section");
}

#[test]
fn the_current_format_version_is_still_1() {
    // Changing it is a 2.0 change, with a converter from version 1.
    assert_eq!(FORMAT_VERSION, 1);
}

#[test]
#[ignore = "writes the committed samples; never run once Pushrod 1.0 is tagged"]
fn write_the_version_1_samples() {
    // Opt-in, so a broad `--include-ignored` run cannot rewrite the frozen samples.
    if std::env::var_os("PUSHROD_WRITE_V1_SAMPLES").is_none() {
        return;
    }
    std::fs::create_dir_all(samples_dir()).unwrap();
    for (name, file) in samples() {
        std::fs::write(samples_dir().join(name), file.to_bytes().unwrap()).unwrap();
    }
}
