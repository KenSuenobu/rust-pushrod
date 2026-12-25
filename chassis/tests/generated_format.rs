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

//! Chassis lays out the code it generates itself, so it is the same on a desktop and in a browser
//! (issue #958).  Here the result is compared with `rustfmt`'s, for every generator and for names
//! of many lengths, since the length of a name decides where a line is broken.

use std::fs;
use std::path::Path;

use chassis::codegen::format_source;
use chassis::codegen::wiring::generate_wiring;
use chassis::designer::from_struct;
use chassis::inspector::behaviors::common_actions_source;
use chassis::inspector::bindings::convert_source;
use chassis::project::templates::Template;
use chassis::project::windows::windows_source;
use chassis::project::{FolderStorage, new_project_from, open_project, save_project};
use pushrod::form::codegen::generate_ids;
use tempfile::TempDir;

mod rustfmt;

use rustfmt::rustfmt;

/// A fictional struct with a member of each kind, for a form made from a struct.
const MODEL: &str = r#"
pub struct Sprocket {
    #[form(help = "As it appears (on invoices), or as \"known\"")]
    pub gadget: String,
    #[form(min = 18, max = 120)]
    pub sprocket_age: u8,
    pub gadget_fee: Option<f64>,
    pub sprocket_mail: bool,
    #[form(read_only)]
    pub number: u32,
}
"#;

/// The longest name tried.  A longer one leaves a line no layout makes fit, where `rustfmt` gives
/// up on whatever is around it.
const LONGEST: usize = 36;

/// Returns handlers for the two-window template's button, with a common action, a check, and
/// property bindings, so every part of the wiring is generated.
///
/// # Returns
///
/// The source of `src/forms/main_window.rs`.
fn handlers() -> String {
    [
        "open_palette_button_clicked",
        "open_palette_button_focus_gained",
        "open_palette_button_pointer_entered",
        "status_label_clicked",
    ]
    .iter()
    .map(|name| format!("pub fn on_{name}() {{}}\n"))
    .chain(["pub fn bind_properties() {}\n".to_string()])
    .collect::<String>()
        + "fn open() { common_actions::close_form(); }\n"
}

/// Generates every kind of file from a project with two windows, a struct's form, and handlers.
///
/// # Returns
///
/// What each source is, and the source as its generator writes it.
fn sources() -> Vec<(String, String)> {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("sprocket");
    let registry = chassis::app::registry();

    drop(new_project_from(&root, &registry, Template::Windows).unwrap());
    fs::write(root.join("src/model.rs"), MODEL).unwrap();
    fs::write(root.join("src/forms/main_window.rs"), handlers()).unwrap();

    let structs = from_struct::scan(&FolderStorage::new(&root), "sprocket");
    let info = structs.iter().find(|s| s.name == "Sprocket").unwrap();
    let mut project = open_project(&root).unwrap();
    let mut file = project.resource_file().unwrap().clone();
    let (form, id) = from_struct::add_form(&mut file, info).unwrap();

    project.bind(id, &info.path);
    save_project(&mut project, file.clone(), &registry).unwrap();

    let mut out = vec![
        ("ids".to_string(), generate_ids(&file).unwrap()),
        ("convert".to_string(), convert_source()),
        (
            "common actions".to_string(),
            common_actions_source(&file, "../../sprocket.prsc").unwrap(),
        ),
        (
            "windows".to_string(),
            windows_source(&project).unwrap().unwrap(),
        ),
        (
            "binding".to_string(),
            from_struct::binding_source(&file, &form, id, &info.path, Some(info)),
        ),
    ];

    for form in project.forms() {
        let wiring = generate_wiring(&project, &registry, &form.name).unwrap();

        out.push((format!("wiring of {}", form.name), wiring));
    }

    for template in Template::ALL {
        out.push((
            format!("main of {template:?}"),
            template.main_text("sprocket"),
        ));
    }

    out
}

/// Gives the names in a source another length, in each of the cases they are written in.
///
/// # Arguments
///
/// * `source` - The source.
/// * `length` - The length.
///
/// # Returns
///
/// The source with the names `sprocket`, `main_window`, `palette`, and `gadget` replaced.
fn with_names(source: &str, length: usize) -> String {
    let name = |first: char| -> String {
        std::iter::once(first)
            .chain("abcd_efghij_klm2_".chars().cycle())
            .take(length - 1)
            .chain(['z'])
            .collect()
    };
    let mut out = source.to_string();

    for (snake, camel, first) in [
        ("main_window", "MainWindow", 'm'),
        ("palette", "Palette", 'p'),
        ("sprocket", "Sprocket", 's'),
        ("gadget", "Gadget", 'g'),
    ] {
        let new = name(first);

        out = out
            .replace(&snake.to_ascii_uppercase(), &new.to_ascii_uppercase())
            .replace(snake, &new)
            .replace(camel, &name(first.to_ascii_uppercase()));
    }

    out
}

#[test]
fn generated_code_is_laid_out_as_rustfmt_does_for_names_of_any_length() {
    for (what, source) in sources() {
        assert_eq!(
            format_source(&source).unwrap(),
            rustfmt(&source),
            "{what} as generated"
        );

        for length in (2..=LONGEST).step_by(2) {
            let source = with_names(&source, length);

            assert_eq!(
                format_source(&source).unwrap(),
                rustfmt(&source),
                "{what} with names of {length} characters"
            );
        }
    }
}

#[test]
fn wide_characters_take_the_columns_rustfmt_gives_them() {
    let (_, binding) = sources()
        .into_iter()
        .find(|(what, _)| what == "binding")
        .unwrap();
    let help = r#"As it appears (on invoices), or as \"known\""#;

    assert!(binding.contains(help));

    // Japanese, Korean, emoji, and Latin among Japanese.
    for text in ["請求書の製品名", "송장에적힌이름", "🦀📄", "製品name"] {
        for length in 1..=42 {
            let wide: String = text.chars().cycle().take(length).collect();
            let source = binding.replace(help, &wide);

            assert_eq!(
                format_source(&source).unwrap(),
                rustfmt(&source),
                "{length} characters of {text}"
            );
        }
    }
}

#[test]
fn formatting_twice_changes_nothing() {
    for (what, source) in sources() {
        for length in [8, 24, 60, 120] {
            let once = format_source(&with_names(&source, length)).unwrap();

            assert_eq!(format_source(&once).unwrap(), once, "{what}, {length}");
        }
    }
}

#[test]
fn use_lines_and_their_names_are_sorted_as_rustfmt_does() {
    let source = "use pushrod::widget::WidgetId;\n\
                  use pushrod::engine::{Ui, Engine};\n\
                  use crate::forms::main::{on_b10_clicked, on_b9_clicked, on_a_b, on_ab, on_b09_x};\n\
                  use crate::AppState;\n\
                  use super::ids;\n";

    assert_eq!(format_source(source).unwrap(), rustfmt(source));
}

#[test]
fn the_checked_in_examples_are_already_laid_out() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples");
    let mut projects = vec![examples.join("chassis-showcase")];

    projects.extend(
        fs::read_dir(examples.join("chassis"))
            .unwrap()
            .map(|entry| entry.unwrap().path()),
    );

    let mut files = 0;

    for project in projects {
        let Ok(generated) = fs::read_dir(project.join("src/generated")) else {
            continue;
        };

        for entry in generated {
            let path = entry.unwrap().path();
            let text = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");

            assert_eq!(format_source(&text).unwrap(), text, "{}", path.display());
            files += 1;
        }
    }

    assert!(files > 0);
}
