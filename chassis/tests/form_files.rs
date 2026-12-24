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

//! Save brings a renamed or deleted form's files along: the handler file, `src/forms/mod.rs`,
//! `src/main.rs`, and the generated wiring.

use std::fs;
use std::path::Path;

use chassis::project::form_files::{FormChanges, form_changes, replace_identifier};
use chassis::project::resources::{ResourceKind, add, delete, rename};
use chassis::project::{Project, new_project, open_project, save_project};
use pushrod::registry::WidgetRegistry;
use tempfile::TempDir;

/// The widget registry Chassis saves with.
fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    registry
}

/// A new project in a temporary folder.
fn project(dir: &TempDir) -> Project {
    new_project(dir.path().join("contacts"), &registry()).unwrap()
}

/// Reads a project file.
fn read(project: &Project, rel: &str) -> String {
    fs::read_to_string(project.root().join(rel)).unwrap()
}

/// Renames `MainWindow` to `ContactList` and saves.
fn rename_main_window(project: &mut Project) {
    let mut file = project.resource_file().unwrap().clone();

    rename(&mut file, ResourceKind::Forms, "MainWindow", "ContactList").unwrap();
    save_project(project, file, &registry()).unwrap();
}

#[test]
fn changes_are_found_by_form_id() {
    let dir = TempDir::new().unwrap();
    let project = project(&dir);
    let saved = project.resource_file().unwrap().clone();
    let mut edited = saved.clone();

    add(&mut edited, ResourceKind::Forms, "About").unwrap();
    add(&mut edited, ResourceKind::Forms, "Settings").unwrap();

    let mut base = edited.clone();

    // About is saved; then MainWindow is renamed and Settings is never saved.
    base.remove_form("Settings");
    rename(
        &mut edited,
        ResourceKind::Forms,
        "MainWindow",
        "ContactList",
    )
    .unwrap();
    delete(&mut edited, ResourceKind::Forms, "About").unwrap();

    assert_eq!(
        form_changes(&base, &edited),
        FormChanges {
            renamed: vec![("MainWindow".into(), "ContactList".into())],
            removed: vec!["About".into()],
        }
    );
    assert_eq!(form_changes(&saved, &saved), FormChanges::default());
}

#[test]
fn renaming_a_form_moves_its_handler_file_and_fixes_its_references() {
    let dir = TempDir::new().unwrap();
    let mut project = project(&dir);

    rename_main_window(&mut project);

    let root = project.root().to_path_buf();

    assert!(!root.join("src/forms/main_window.rs").exists());
    assert!(root.join("src/forms/contact_list.rs").exists());
    assert_eq!(
        read(&project, "src/forms/mod.rs")
            .matches("pub mod contact_list;")
            .count(),
        1
    );
    assert!(!read(&project, "src/forms/mod.rs").contains("main_window"));

    let main = read(&project, "src/main.rs");

    assert!(
        main.contains("engine.load_form(&file, \"ContactList\")"),
        "{main}"
    );
    assert!(
        main.contains("generated::contact_list_wiring::wire"),
        "{main}"
    );
    assert!(!main.contains("main_window_wiring"), "{main}");

    // The generated code follows: new wiring, the old one removed, and the new constant.
    assert!(root.join("src/generated/contact_list_wiring.rs").exists());
    assert!(!root.join("src/generated/main_window_wiring.rs").exists());
    assert!(read(&project, "src/generated/mod.rs").contains("pub mod contact_list_wiring;"));
    assert!(
        read(&project, "src/generated/ids.rs")
            .contains("pub const CONTACT_LIST: FormId = FormId(1);")
    );

    // The project model follows too.
    let reopened = open_project(&root).unwrap();

    assert_eq!(reopened.forms()[0].name, "ContactList");
    assert!(reopened.forms()[0].has_handler_file);
}

#[test]
fn only_the_forms_references_change_in_main_rs() {
    let dir = TempDir::new().unwrap();
    let mut project = project(&dir);
    let main = project.root().join("src/main.rs");
    let mut text = fs::read_to_string(&main).unwrap();

    text.push_str("\n// \"MainWindow2\" and my_main_window_wiring are left alone.\n");
    fs::write(&main, &text).unwrap();
    rename_main_window(&mut project);

    let after = fs::read_to_string(&main).unwrap();

    assert!(after.contains("// \"MainWindow2\" and my_main_window_wiring are left alone."));
    assert_eq!(
        after
            .replace("\"ContactList\"", "\"MainWindow\"")
            .replace("contact_list_wiring", "main_window_wiring"),
        text
    );
}

#[test]
fn deleting_a_form_keeps_its_handler_file() {
    let dir = TempDir::new().unwrap();
    let mut project = project(&dir);
    let mut file = project.resource_file().unwrap().clone();

    add(&mut file, ResourceKind::Forms, "About").unwrap();
    save_project(&mut project, file.clone(), &registry()).unwrap();
    project
        .create_stub("About", "// The About box's handlers.\n")
        .unwrap();

    let root = project.root().to_path_buf();

    assert!(root.join("src/generated/about_wiring.rs").exists());

    delete(&mut file, ResourceKind::Forms, "About").unwrap();
    save_project(&mut project, file, &registry()).unwrap();

    assert!(
        root.join("src/forms/about.rs").exists(),
        "the developer's code is kept"
    );
    assert!(!root.join("src/generated/about_wiring.rs").exists());
}

#[test]
fn an_existing_handler_file_is_never_overwritten() {
    let dir = TempDir::new().unwrap();
    let mut project = project(&dir);
    let taken = project.root().join("src/forms/contact_list.rs");

    fs::write(&taken, "// Someone else's code.\n").unwrap();

    let mut file = project.resource_file().unwrap().clone();

    rename(&mut file, ResourceKind::Forms, "MainWindow", "ContactList").unwrap();

    let error = save_project(&mut project, file, &registry()).unwrap_err();

    assert!(error.to_string().contains("contact_list.rs"), "{error}");
    assert_eq!(
        fs::read_to_string(&taken).unwrap(),
        "// Someone else's code.\n"
    );
    assert!(project.root().join("src/forms/main_window.rs").exists());
    assert_eq!(
        open_project(project.root()).unwrap().forms()[0].name,
        "MainWindow"
    );
}

#[test]
fn identifiers_are_replaced_as_whole_words() {
    assert_eq!(
        replace_identifier(
            "main_window_wiring::wire; my_main_window_wiring",
            "main_window_wiring",
            "list_wiring"
        ),
        "list_wiring::wire; my_main_window_wiring"
    );
    assert_eq!(
        replace_identifier("pub mod main_window;", "main_window", "list"),
        "pub mod list;"
    );
    assert_eq!(replace_identifier("", "a", "b"), "");
}

/// Builds and checks a project whose first form was renamed, with `cargo`.  Slow: run it with
/// `cargo test -p pushrod-chassis --test form_files -- --ignored`.
#[test]
#[ignore = "builds a whole crate; run by hand with --ignored"]
fn a_project_with_a_renamed_form_still_builds() {
    let dir = TempDir::new().unwrap();
    let mut project = project(&dir);

    rename_main_window(&mut project);

    let root = project.root().to_path_buf();
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .canonicalize()
        .unwrap();
    let mut manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();

    manifest.push_str(&format!(
        "\n[patch.crates-io]\n\
         pushrod = {{ path = {:?} }}\n\
         pushrod-widgets = {{ path = {:?} }}\n\
         pushrod-sdl2 = {{ path = {:?} }}\n\
         pushrod-sdl3 = {{ path = {:?} }}\n\
         \n[workspace]\n",
        workspace,
        workspace.join("pushrod-widgets"),
        workspace.join("pushrod-sdl2"),
        workspace.join("pushrod-sdl3"),
    ));
    fs::write(root.join("Cargo.toml"), manifest).unwrap();

    let output = std::process::Command::new(env!("CARGO"))
        .args(["build", "--message-format", "short"])
        .current_dir(&root)
        .env(
            "CARGO_TARGET_DIR",
            workspace.join("target/chassis-new-project"),
        )
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "the renamed project does not build:\n{stderr}"
    );
    assert!(
        !stderr
            .lines()
            .any(|line| line.starts_with("src/") && line.contains("warning")),
        "the renamed project has warnings:\n{stderr}"
    );
}
