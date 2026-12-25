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

//! Tests for importing GEM resource files: the sample dialog and menu in both byte orders, and
//! damaged files.

use std::fs;
use std::path::{Path, PathBuf};

use chassis::app;
use chassis::import::gem::Gem;
use chassis::import::matching::Imported;
use chassis::import::report::Outcome;
use chassis::import::{Reader, import_file, reader_for};
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, MenuItem, MenuKind, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::size;
use pushrod::registry::Properties;
use pushrod::widget::Behavior;
use tempfile::TempDir;

/// Returns where a sample file is.
fn sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../examples/chassis/import/gem")
        .join(name)
}

/// Imports a file into an empty resource file.
fn import_path(path: &Path) -> Imported {
    import_file(path, &FormFile::new(), &app::registry(), &|_, _| {
        Ok(String::new())
    })
    .unwrap()
}

/// Returns a widget of the first form by its ID.
fn object<'a>(file: &'a FormFile, id: &str) -> &'a ObjectRecord {
    let symbol = file
        .symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.name == id)
        .unwrap_or_else(|| panic!("no widget {id}"));

    &file.objects[symbol.id as usize]
}

/// Returns a named property of an object.
fn property<'a>(record: &'a ObjectRecord, name: &str) -> Option<&'a FormValue> {
    record.properties.iter().find_map(|p| match p {
        Property::Named { name: n, value, .. } if n == name => Some(value),
        _ => None,
    })
}

/// Returns whether the report has a line with an outcome that holds some text.
fn reports(imported: &Imported, outcome: Outcome, part: &str) -> bool {
    imported.report.of(outcome).any(|e| e.text.contains(part))
}

/// Checks that every form builds.
fn build(imported: &Imported) {
    let mut engine: Engine = Engine::new(size(640, 400), 30);

    pushrod_widgets::register(engine.widget_registry());

    for form in &imported.forms {
        engine
            .load_form(&imported.file, &form.name)
            .unwrap_or_else(|e| panic!("{}: {e}", form.name));
    }
}

#[test]
fn a_dialog_has_its_radio_groups_and_default_button() {
    let imported = import_path(&sample("PREFS.RSC"));
    let file = &imported.file;
    let parent = |id: &str| object(file, id).parent;

    assert_eq!(object(file, "SMALL").type_name, "pushrod.radio_button");
    assert_eq!(parent("SMALL"), parent("MEDIUM"));
    assert_eq!(parent("SMALL"), parent("LARGE"));
    assert_eq!(parent("ON"), parent("OFF"));
    assert_ne!(parent("SMALL"), parent("ON"));
    assert_eq!(
        property(object(file, "MEDIUM"), "checked"),
        Some(&FormValue::Bool(true))
    );

    let ok = Behavior::from_bits_truncate(object(file, "OK").behavior as u16);
    let cancel = Behavior::from_bits_truncate(object(file, "CANCEL").behavior as u16);

    assert!(ok.contains(Behavior::DEFAULT_ACTION | Behavior::DISMISSES_DIALOG));
    let registry = app::registry();
    let plain = registry
        .create("pushrod.button", &Properties::new().with_text("text", "OK"))
        .unwrap()
        .behavior();

    assert!(ok.contains(plain), "it keeps what a button does");
    assert!(cancel.contains(Behavior::DISMISSES_DIALOG));
    assert!(!cancel.contains(Behavior::DEFAULT_ACTION));

    let code = imported.forms[0].code.as_deref().unwrap();

    assert!(code.contains("pub fn on_ok_clicked("), "{code}");
    assert!(code.contains("pub fn on_cancel_clicked("), "{code}");
    assert!(reports(
        &imported,
        Outcome::NotSupported,
        "CANCEL: ExtendedType = 18"
    ));
    build(&imported);
}

#[test]
fn a_formatted_field_becomes_a_label_and_a_text_field() {
    let imported = import_path(&sample("PREFS.RSC"));
    let file = &imported.file;
    let field = object(file, "NAME");

    assert_eq!(field.type_name, "pushrod.text_field");
    assert_eq!(
        property(field, "text"),
        Some(&FormValue::Text("Jane Doe".into()))
    );
    assert_eq!(
        property(object(file, "NAME_label"), "text"),
        Some(&FormValue::Text("Name:".into()))
    );
    // The field starts where the template's `_` do: 6 characters of 9 pixels further.
    assert_eq!(field.x, object(file, "NAME_label").x + 54);
    // A character is 9 by 20 pixels.
    assert_eq!(
        (object(file, "HEADING").x, object(file, "HEADING").y),
        (18, 20)
    );
}

/// Imports the sample dialog after changing the record of one of its objects.
fn import_patched(index: usize, change: impl FnOnce(&mut [u8])) -> Imported {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("PREFS.RSC");
    let mut bytes = fs::read(sample("PREFS.RSC")).unwrap();
    // The header's second word is where the objects start; each takes 24 bytes.
    let objects = usize::from(u16::from_be_bytes([bytes[2], bytes[3]]));
    let at = objects + index * 24;

    change(&mut bytes[at..at + 24]);
    fs::write(&path, bytes).unwrap();
    fs::copy(sample("PREFS.H"), folder.path().join("PREFS.H")).unwrap();
    import_path(&path)
}

#[test]
fn text_inside_a_box_is_widened() {
    // SMALL, inside the box of sizes, gets a width of 4 characters.
    let imported = import_patched(5, |record| record[20..22].copy_from_slice(&[0, 4]));

    assert!(object(&imported.file, "SMALL").width > 36);
    assert!(reports(
        &imported,
        Outcome::Changed,
        "SMALL: its width of 36 is now"
    ));
}

#[test]
fn a_hidden_and_disabled_field_takes_its_label_with_it() {
    // NAME gets the HIDETREE flag and the DISABLED state.
    let imported = import_patched(12, |record| {
        record[9] |= 0x80;
        record[11] |= 0x08;
    });

    for id in ["NAME", "NAME_label"] {
        let record = object(&imported.file, id);

        assert_eq!(
            property(record, "hidden"),
            Some(&FormValue::Bool(true)),
            "{id}"
        );
        assert_eq!(
            property(record, "enabled"),
            Some(&FormValue::Bool(false)),
            "{id}"
        );
    }
}

#[test]
fn an_icon_keeps_its_mask() {
    let imported = import_path(&sample("PREFS.RSC"));
    let file = &imported.file;
    let icons = &file.resources.icons;
    let Some(FormValue::IconResource(id)) = property(object(file, "DRIVE"), "path") else {
        panic!("the icon shows no icon resource");
    };
    let icon = &icons.get(*id).unwrap().value;

    assert_eq!(icon.caption, "Disk");
    assert!(icon.mask.is_some_and(|mask| mask != icon.image));
}

#[test]
fn menus_strings_and_alerts_become_resources() {
    let imported = import_path(&sample("PREFS.RSC"));
    let resources = &imported.file.resources;
    let menu = &resources.menus.by_name("MENUMenu").unwrap().value;

    assert_eq!(menu.kind, MenuKind::Bar);

    let MenuItem::Submenu { items: desk, .. } = &menu.items[0] else {
        panic!("Desk is no menu");
    };
    let MenuItem::Submenu {
        items: file, label, ..
    } = &menu.items[1]
    else {
        panic!("File is no menu");
    };

    assert_eq!(desk.len(), 1, "the accessories' places are left out");
    assert_eq!(label, "File");
    assert_eq!(
        file[0],
        MenuItem::command("Open...", "OPEN").with_shortcut("Ctrl+O")
    );
    assert_eq!(
        file[1],
        MenuItem::command("Save", "SAVE")
            .with_shortcut("Ctrl+S")
            .with_enabled(false)
    );
    assert_eq!(file[2], MenuItem::Separator);

    let text = |id: u32| resources.strings.get(id).unwrap().value.clone();
    let alert = &resources.alerts.by_name("SURE").unwrap().value;

    assert_eq!(text(alert.message), "Discard your changes?");
    assert_eq!(
        alert.buttons.iter().map(|id| text(*id)).collect::<Vec<_>>(),
        ["Discard", "Cancel"]
    );
    assert_eq!(
        resources.strings.by_name("GREETING").unwrap().value,
        "Welcome"
    );
}

#[test]
fn both_byte_orders_give_the_same_forms() {
    let atari = import_path(&sample("PREFS.RSC"));
    let pc = import_path(&sample("prefs_pc.rsc"));

    assert_ne!(
        fs::read(sample("PREFS.RSC")).unwrap(),
        fs::read(sample("prefs_pc.rsc")).unwrap()
    );
    assert_eq!(atari.file.to_bytes().unwrap(), pc.file.to_bytes().unwrap());
}

#[test]
fn without_a_name_file_names_are_made_up_and_said_so() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("prefs.rsc");

    fs::copy(sample("PREFS.RSC"), &path).unwrap();

    let imported = import_path(&path);

    assert_eq!(imported.forms[0].name, "Dialog_1");
    assert_eq!(imported.forms[1].name, "Menu_2");
    assert!(reports(&imported, Outcome::NotSupported, "made-up names"));
    build(&imported);
}

#[test]
fn an_hrd_file_names_the_objects() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("prefs.rsc");
    let mut hrd = vec![0, 1, 0, 1, 0, 0, 0, 0];

    fs::copy(sample("PREFS.RSC"), &path).unwrap();

    for (kind, object, name) in [(0u8, 0u8, "SETUP"), (5, 1, "TITLE_TEXT")] {
        hrd.extend([kind, 0, 0, 0, 0, object]);
        hrd.extend(name.as_bytes());
        hrd.push(0);
    }

    fs::write(folder.path().join("prefs.hrd"), hrd).unwrap();

    let imported = import_path(&path);

    assert_eq!(imported.forms[0].name, "SETUP");
    assert_eq!(
        object(&imported.file, "TITLE_TEXT").type_name,
        "pushrod.text"
    );
}

#[test]
fn the_file_chooser_takes_resource_files() {
    assert_eq!(
        reader_for(Path::new("OLD.RSC")).map(|r| r.name()),
        Some("GEM resource file")
    );
}

#[test]
fn damaged_files_give_a_message() {
    let good = fs::read(sample("PREFS.RSC")).unwrap();

    assert!(Gem.read(b"").is_err());
    assert!(Gem.read(&[0xAA; 200]).is_err());
    assert!(
        Gem.read(&[0, 3, 0, 0].repeat(20))
            .unwrap_err()
            .0
            .contains("extended")
    );

    // Cut off anywhere, or with any byte changed, it is read or refused, never a panic.
    for length in 0..good.len() {
        let _ = Gem.read(&good[..length]);
    }

    for at in 0..good.len() {
        for value in [0, 1, 0x7F, 0xFF] {
            let mut bad = good.clone();

            bad[at] = value;
            let _ = Gem.read(&bad);
        }
    }
}
