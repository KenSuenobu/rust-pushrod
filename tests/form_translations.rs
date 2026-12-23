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

//! Tests for the string table's translations (`docs/FORM_FORMAT.md`, "Resource section", tag
//! 9): round trips, the localized copy a program loads, language tags, and damaged or dangling
//! translations.  Sample data is fictional.

use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, Translation, is_language_tag};
use pushrod::resource::{Resources, StringId};

/// Builds a file with two strings, a label that shows one of them, and a French translation of
/// the first string only.
///
/// # Returns
///
/// The file, and the IDs of the two strings.
fn sample() -> (FormFile, u32, u32) {
    let mut file = FormFile::new();
    let mut label = ObjectRecord::new("pushrod.text");
    let save = file
        .resources
        .strings
        .add("SAVE", "Save".to_string())
        .unwrap();
    let quit = file
        .resources
        .strings
        .add("QUIT", "Quit".to_string())
        .unwrap();

    label
        .properties
        .push(Property::named("text", FormValue::String(save)));

    let root = file.add_object(None, label);

    file.add_form("Main", root);

    let mut french = Translation::new("fr");

    french.strings.insert(save, "Enregistrer".to_string());
    file.resources.translations.push(french);
    (file, save, quit)
}

#[test]
fn translations_round_trip() {
    let (mut file, _, quit) = sample();
    let mut german = Translation::new("de-CH");

    german.strings.insert(quit, "Beenden".to_string());
    file.resources.translations.push(german);

    let back = FormFile::from_bytes(&file.to_bytes().unwrap()).unwrap();

    assert_eq!(back, file);
    assert_eq!(back.resources.translations[1].language, "de-CH");
}

#[test]
fn a_language_with_no_strings_round_trips() {
    let mut file = FormFile::new();

    file.resources.translations.push(Translation::new("ja"));

    let back = FormFile::from_bytes(&file.to_bytes().unwrap()).unwrap();

    assert_eq!(back.resources.translations, [Translation::new("ja")]);
}

#[test]
fn localized_strings_fall_back_to_the_default_text() {
    let (file, save, quit) = sample();
    let res = &file.resources;

    assert_eq!(res.localized_string(save, "fr"), Some("Enregistrer"));
    assert_eq!(res.localized_string(save, "FR"), Some("Enregistrer"));
    assert_eq!(res.localized_string(quit, "fr"), Some("Quit"));
    assert_eq!(res.localized_string(save, "es"), Some("Save"));
    assert_eq!(res.localized_string(99, "fr"), None);
}

#[test]
fn a_localized_copy_replaces_only_translated_strings() {
    let (file, save, quit) = sample();
    let french = file.localized("fr");

    assert_eq!(
        french.resources.strings.get(save).unwrap().value,
        "Enregistrer"
    );
    assert_eq!(french.resources.strings.get(quit).unwrap().value, "Quit");
    assert_eq!(file.resources.strings.get(save).unwrap().value, "Save");
    assert_eq!(file.localized("es"), file);
}

#[test]
fn language_tags_are_checked() {
    for good in ["fr", "pt-BR", "zh-Hant", "es-419", "gsw"] {
        assert!(is_language_tag(good), "{good}");
    }

    for bad in [
        "",
        "f",
        "fr_FR",
        "fr-",
        "-fr",
        "123",
        "fr-toolongsubtag",
        "français",
    ] {
        assert!(!is_language_tag(bad), "{bad}");
    }
}

#[test]
fn the_writer_rejects_bad_translations() {
    let (file, save, _) = sample();

    let mut dangling = file.clone();
    dangling.resources.translations[0]
        .strings
        .insert(99, "Nothing".to_string());
    assert!(dangling.to_bytes().is_err(), "a missing string");

    let mut twice = file.clone();
    twice.resources.translations.push(Translation::new("FR"));
    assert!(twice.to_bytes().is_err(), "a language twice");

    let mut bad_tag = file;
    let mut bad = Translation::new("fr_FR");
    bad.strings.insert(save, "Enregistrer".to_string());
    bad_tag.resources.translations = vec![bad];
    assert!(bad_tag.to_bytes().is_err(), "a malformed tag");
}

#[test]
fn damaged_translations_are_errors_not_panics() {
    let (file, _, _) = sample();
    let bytes = file.to_bytes().unwrap();

    for len in 0..bytes.len() {
        assert!(FormFile::from_bytes(&bytes[..len]).is_err(), "length {len}");
    }

    for i in 0..bytes.len() {
        let mut damaged = bytes.clone();

        damaged[i] ^= 0xFF;

        let _ = FormFile::from_bytes(&damaged);
    }
}

#[test]
#[cfg_attr(miri, ignore = "file system access, which Miri's isolation blocks")]
fn resources_load_in_the_language_chosen_at_startup() {
    let (file, save, quit) = sample();
    let bytes = file.to_bytes().unwrap();
    let french = Resources::from_bytes_localized(&bytes, "fr").unwrap();
    let default = Resources::from_bytes(&bytes).unwrap();

    assert_eq!(french.string(StringId(save)), Some("Enregistrer"));
    assert_eq!(french.string(StringId(quit)), Some("Quit"));
    assert_eq!(default.string(StringId(save)), Some("Save"));

    let path =
        std::env::temp_dir().join(format!("pushrod-translations-{}.prsc", std::process::id()));

    std::fs::write(&path, &bytes).unwrap();

    let loaded = Resources::load_localized(&path, "fr");

    std::fs::remove_file(&path).unwrap();
    assert_eq!(loaded.unwrap().string(StringId(save)), Some("Enregistrer"));
    assert!(
        Resources::load_localized(&path, "fr").is_err(),
        "the file is gone"
    );
    assert!(Resources::from_bytes_localized(&bytes[..10], "fr").is_err());
}
