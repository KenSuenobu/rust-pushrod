---
sidebar_position: 4
title: Form file format
description: The versioned, little-endian binary file that stores forms by object number, with property blocks that old readers skip, string and image pools, and a symbol table. Read and write it with FormFile.
---

# Form file format

Designed forms are stored in a compact binary **form file**. A program refers to every object by its **number**, as classic resource files did. `pushrod::form::FormFile` reads and writes the format with the standard library only. The byte-level definition is [`docs/FORM_FORMAT.md`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/FORM_FORMAT.md), and the conformance tests are in `tests/conformance/forms.rs`.

```mermaid
flowchart TB
    H["Header: PRSC, version, section offsets"] --> F["Form table: name to root object"]
    H --> O["Object table: type, parent, child, sibling, origin, size, behavior, state, anchors, property offset"]
    H --> P["Property blocks: tag-length-value"]
    H --> S["String pool"]
    H --> I["Image pool"]
    H --> Y["Symbols: ID and action names"]
    H --> R["Resource tables: strings, images, icons, files, menus, alerts"]
    O -->|"property offset"| P
    O -->|"type name"| S
    P -->|"names, text"| S
```

## What a file holds

| Section | Holds |
| --- | --- |
| Form table | Each form's name and its root object number |
| Object table | One fixed-size record per widget; the record's index is the object number. Widgets form trees through parent, first child, and next sibling numbers |
| Property blocks | Each object's properties: named values (`text`, `value`, ...), the container's **layout** (kind and parameters), the child's **layout parameters** (stretch, alignment, margins, grid cell), a field's **validators**, and a form root's **validation settings** (see [Form validation](../concepts/validation.md#form-files)) |
| String pool | Every string once; other sections store indexes |
| Image pool | Encoded images (for example PNG files), stored untouched |
| Symbol table | Names for object numbers (`OK_BUTTON`) and for actions (`save`) |
| Resource tables | Strings, images, icons, files, menus, and alerts, each entry with a stable ID and a name (optional) |

## Write and read a form

```rust checked title="src/main.rs"
use pushrod::form::{
    FORMAT_VERSION, FormFile, FormValue, LayoutSpec, NO_OBJECT, ObjectRecord, Property, SymbolKind,
};

fn main() {
    let mut file = FormFile::new();

    let mut panel = ObjectRecord::new("pushrod.panel");
    panel.width = 240;
    panel.height = 120;
    panel.properties.push(Property::Layout(LayoutSpec::new(2, vec![8])));
    let root = file.add_object(None, panel);

    let mut button = ObjectRecord::new("pushrod.button");
    button
        .properties
        .push(Property::named("text", FormValue::Text("OK".to_string())));
    let ok = file.add_object(Some(root), button);

    file.add_form("Sample", root);
    file.add_symbol(SymbolKind::Id, ok, "OK_BUTTON");

    let bytes = file.to_bytes().expect("the form is consistent");
    println!("Form file version {FORMAT_VERSION}, {} bytes", bytes.len());

    let loaded = FormFile::from_bytes(&bytes).expect("the bytes were just written");
    assert_eq!(loaded, file);
    assert_eq!(loaded.objects[ok as usize].parent, root);
    assert_eq!(loaded.objects[root as usize].parent, NO_OBJECT);
    println!("OK_BUTTON is object {}", loaded.id_of("OK_BUTTON").unwrap());
}
```

The same program is the `form_format` example: `cargo run --example form_format`.

## Resources

Besides forms, a file carries **resources**: the data an application ships with its forms. Each kind is a `ResourceTable` in `FormFile::resources`, and every entry has a numeric **ID** and a **name**.

| Kind | Table | Entry holds |
| --- | --- | --- |
| Strings | `resources.strings` | UTF-8 text for labels and messages |
| Images | `resources.images` | Encoded image data, such as PNG, decoded on first use |
| Icons | `resources.icons` | An image ID, an optional mask image, an optional selected-state image, and a caption |
| Files | `resources.files` | A MIME type and opaque bytes (license text, templates, sample files) |
| Menus | `resources.menus` | A menu bar or context menu: commands (label with its `_` mnemonic, action name, shortcut, enabled, and check item with `MenuItem::with_check`), separators, and submenus |
| Alerts | `resources.alerts` | A kind (info, warning, error, question) and string IDs for the title, the message, and the buttons |
| Image lists | `resources.image_lists` | A logical size, whether the icons are monochrome, and named icons with 1x and 2x image IDs (see [Image lists and icons](image-lists-and-icons.md)) |
| Translations | `resources.translations` | Not a table: the strings' text in other languages, one `Translation` per language (see [Translations](#translations)) |

**IDs never change.** They start at 1, are assigned once, and are never reused or renumbered. Removing or reordering entries leaves every other ID alone, and the table saves its next ID so a removed ID stays retired. Code and saved settings that hold an ID stay valid.

```mermaid
flowchart LR
    A["Alert SAVE_FAILED"] -->|"title, message, buttons"| S["Strings"]
    I["Icon APP"] -->|"image, mask, selected"| M["Images"]
    U["Menu MAIN_MENU"] -->|"action names"| X["Actions bound by name"]
```

```rust checked title="src/main.rs"
use pushrod::form::{
    AlertKind, AlertResource, FileResource, FormFile, IconResource, MenuItem, MenuKind,
    MenuResource,
};

fn main() {
    let mut file = FormFile::new();
    let r = &mut file.resources;

    let title = r.strings.add("SAVE_TITLE", "Save failed".to_string()).unwrap();
    let message = r.strings.add("SAVE_MESSAGE", "The file could not be saved.".to_string()).unwrap();
    let retry = r.strings.add("RETRY", "Retry".to_string()).unwrap();
    r.alerts
        .add(
            "SAVE_FAILED",
            AlertResource::new(AlertKind::Error, title, message, vec![retry]),
        )
        .unwrap();

    let logo = r.images.add("LOGO", vec![0x89, b'P', b'N', b'G']).unwrap();
    r.icons
        .add(
            "APP",
            IconResource::new(logo, None, None, "Sample".to_string()),
        )
        .unwrap();
    r.files
        .add(
            "LICENSE",
            FileResource::new("text/plain".to_string(), b"Sample license".to_vec()),
        )
        .unwrap();
    r.menus
        .add(
            "MAIN_MENU",
            MenuResource::new(
                MenuKind::Bar,
                vec![MenuItem::submenu("File", vec![MenuItem::command("Quit", "quit")])],
            ),
        )
        .unwrap();

    // Removing an entry never renumbers the others, and its ID is not handed out again.
    r.strings.remove(retry);
    let later = r.strings.add("LATER", "Later".to_string()).unwrap();
    assert_eq!(later, retry + 1);

    let loaded = FormFile::from_bytes(&file.to_bytes().unwrap()).unwrap();
    assert_eq!(loaded, file);
}
```

Names are unique within a table, an icon's and an image list's image IDs and an alert's string IDs must exist, an image list's size is 1 to 256 with unique icon names, and menus nest at most 16 levels; `FormFile::to_bytes` and `FormFile::from_bytes` reject a file that breaks any of these. The `form_format` example prints the resources it writes.

### Translations

The string table holds each string's text in the file's default language. `resources.translations` holds the same strings in other languages: one `Translation` per language, with a language tag such as `fr` or `pt-BR` and the translated text by string ID. A string a language leaves out shows its default text.

`FormFile::localized` returns a copy of the file in a language: each translated string's text is replaced, and alerts and forms, which refer to strings by ID, follow. Load forms from the copy to show them in that language. `Resources::localized_string` reads one string in a language without copying.

```rust checked title="src/main.rs"
use pushrod::form::{FormFile, Translation, is_language_tag};

fn main() {
    let mut file = FormFile::new();
    let save = file.resources.strings.add("SAVE", "Save".to_string()).unwrap();
    let quit = file.resources.strings.add("QUIT", "Quit".to_string()).unwrap();

    assert!(is_language_tag("fr"));

    let mut french = Translation::new("fr");
    french.strings.insert(save, "Enregistrer".to_string());
    file.resources.translations.push(french);

    // QUIT has no French text, so it shows its default text.
    let in_french = file.localized("fr");
    assert_eq!(in_french.resources.strings.get(save).unwrap().value, "Enregistrer");
    assert_eq!(in_french.resources.strings.get(quit).unwrap().value, "Quit");
    assert_eq!(file.resources.localized_string(save, "fr"), Some("Enregistrer"));

    let loaded = FormFile::from_bytes(&file.to_bytes().unwrap()).unwrap();
    assert_eq!(loaded, file);
}
```

A language tag is 2 to 8 letters, then subtags such as `-BR` or `-Hant`. `FormFile::to_bytes` and `FormFile::from_bytes` reject a malformed tag, a language listed twice, and a translation of a string that does not exist. Chassis edits translations in its [string table editor](../chassis/projects-and-resources.md#languages).

## Versions and unknown properties

- The header carries a version. A reader accepts its own version and older, and returns `FormError::UnsupportedVersion` for a newer file.
- Properties are **tag-length-value** entries, so adding a property in a later version does not break older readers: they skip tags (and value kinds) they do not know.
- Resource tables are tag-length-value too, and menu items inside a menu carry their own length, so a reader skips a table or an item kind it does not know. A file with resources has a longer header, which a reader written before resources existed accepts and ignores; a file without resources is unchanged.
- **From Pushrod 1.0, version 1 is frozen.** A 1.x release only adds records and property tags, which older readers skip, and widget types, which older readers cannot load (`load_form` returns an error for a widget type it does not know); larger changes wait for 2.0 and come with a converter from version 1. The version-1 sample forms in `tests/forms/v1/` are read and loaded by the test suite with every change. See [Stability and versioning](../stability-and-versioning.md).
- The record types (`ObjectRecord`, `LayoutSpec`, `IconResource`, `AlertResource`, and the rest) are `#[non_exhaustive]`, so a 1.x field can be added: build them with `new`, `Default`, or `FormFile`'s `add_*` methods.

## Damaged files

`FormFile::from_bytes` checks every offset, length, count, string index, and object number, and returns a `FormError` (`BadMagic`, `UnsupportedVersion`, `Truncated`, `Invalid`) instead of panicking. It also rejects broken tree links, an object listed under two parents, and parent cycles. `FormFile::to_bytes` runs the same consistency check (`FormFile::validate`) before it writes.

Reading a file uses a bounded amount of memory. Entry counts are checked against the bytes that remain, and image and resource data are copied once. A file stores each string once but may refer to it many times, and many objects may share one property block, so the strings and properties the reader copies for those references are limited to `MAX_DECODED_SIZE` (64 MiB) per file. A file that would need more is rejected with `FormError::TooLarge`. The reader is fuzzed every night; see [Fuzzing and property tests](../contributing/fuzzing.md).

This page covers the file format only. Loading a form into widgets, saving a widget subtree, and generating ID constants are separate steps built on it. The format is plain data, so it emits no engine events.
