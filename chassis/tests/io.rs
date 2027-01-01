//! New, open, and save: a new project's files, opening by folder or `Cargo.toml`, and a save that
//! restores every resource exactly when the project is opened again.

use std::fs;
use std::path::Path;

use chassis::project::io::{
    FIRST_FORM, PUSHROD_VERSION, crate_name, main_text, manifest_text, project_dir,
};
use chassis::project::{GENERATED_DIR, ProjectError, new_project, open_project, save_project};
use pushrod::form::resources::{
    AlertKind, AlertResource, FileResource, IconResource, MenuItem, MenuKind, MenuResource,
};
use pushrod::registry::WidgetRegistry;
use tempfile::TempDir;

fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    registry
}

#[test]
fn folder_names_become_package_names() {
    assert_eq!(crate_name("hello").as_deref(), Some("hello"));
    assert_eq!(crate_name("My App").as_deref(), Some("my-app"));
    assert_eq!(crate_name("tip_calc 2").as_deref(), Some("tip-calc-2"));
    assert_eq!(crate_name("--x--").as_deref(), Some("x"));
    assert_eq!(crate_name("2fast"), None);
    assert_eq!(crate_name("!!!"), None);
}

#[test]
fn the_pushrod_version_is_the_workspace_version() {
    let manifest =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../Cargo.toml")).unwrap();

    assert!(
        manifest.contains(&format!("version = \"{PUSHROD_VERSION}\"")),
        "PUSHROD_VERSION must match the pushrod crate's version"
    );
}

#[test]
fn a_new_project_has_every_file_and_loads() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("hello");
    let project = new_project(&root, &registry()).unwrap();

    for rel in [
        "Cargo.toml",
        "hello.prsc",
        "src/main.rs",
        "src/forms/mod.rs",
        "src/forms/main_window.rs",
        "src/generated/mod.rs",
        "src/generated/ids.rs",
        "src/generated/main_window_wiring.rs",
    ] {
        assert!(root.join(rel).is_file(), "{rel} is missing");
    }

    assert_eq!(project.package().name, "hello");
    assert_eq!(
        project.resource_path().unwrap(),
        root.join("hello.prsc").as_path()
    );

    let forms: Vec<_> = project.forms().iter().map(|f| f.name.as_str()).collect();

    assert_eq!(forms, [FIRST_FORM]);
    assert!(project.forms()[0].has_handler_file);

    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();

    assert_eq!(manifest, manifest_text("hello"));

    let main = fs::read_to_string(root.join("src/main.rs")).unwrap();

    assert!(main.contains("include_bytes!(\"../hello.prsc\")"));
    assert!(main.contains("engine.load_form(&file, \"MainWindow\")"));
    // A debug build reads the resource file from the project directory; a release build embeds it.
    assert!(main.contains("fn resource_file() -> Result<FormFile, String>"));
    assert!(main.contains("const RESOURCE_FILE: &str = \"hello.prsc\";"));
    assert!(main.contains("pushrod::resource::Resources::load_dev(path, RESOURCES)"));
    assert!(!main.contains("FormFile::from_bytes(RESOURCES)"));
    assert!(main.contains("generated::main_window_wiring::wire(&mut engine, &form);"));
    assert!(main_text("hello").contains("pub struct AppState"));
    // A form with no color is drawn on the designer's light gray at run time too.
    assert!(main.contains("root.get_color().a == 0"));
    assert!(main.contains("root.set_color(pushrod::color::Color::RGB(235, 235, 235));"));
}

#[test]
fn a_project_inside_another_workspace_is_its_own_workspace() {
    // The members of the workspace above the project, and whether they list `apps/hello`.
    for (members, listed) in [
        ("", false),
        ("\"core\"", false),
        ("\"apps\"", false),
        ("\"apps/hello/*\"", false),
        ("\"*\"", false),
        ("\"core\", \"apps/hello\"", true),
        ("\"./apps/hello/\"", true),
        ("\"apps/*\"", true),
        ("\"apps/h?l*o\"", true),
        ("\"**/hello\"", true),
    ] {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("apps/hello");

        fs::write(
            dir.path().join("Cargo.toml"),
            format!("[workspace]\nmembers = [{members}]\n"),
        )
        .unwrap();
        new_project(&root, &registry()).unwrap();

        let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();

        assert!(manifest.starts_with(&manifest_text("hello")), "{members}");
        assert_eq!(manifest.contains("\n[workspace]\n"), !listed, "{members}");
    }
}

#[test]
fn a_package_above_a_project_is_not_a_workspace() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("hello");

    fs::write(dir.path().join("Cargo.toml"), manifest_text("outer")).unwrap();
    new_project(&root, &registry()).unwrap();

    assert_eq!(
        fs::read_to_string(root.join("Cargo.toml")).unwrap(),
        manifest_text("hello")
    );
}

#[test]
fn an_existing_empty_folder_is_used() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("empty");

    fs::create_dir(&root).unwrap();
    new_project(&root, &registry()).unwrap();

    assert!(root.join("empty.prsc").is_file());
}

#[test]
fn a_folder_that_is_not_empty_is_refused() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("busy");

    fs::create_dir(&root).unwrap();
    fs::write(root.join("notes.txt"), "keep me").unwrap();

    let error = new_project(&root, &registry()).unwrap_err();

    assert!(matches!(error, ProjectError::Io { .. }));
    assert!(error.to_string().contains("not empty"));
    assert_eq!(
        fs::read_to_string(root.join("notes.txt")).unwrap(),
        "keep me"
    );
    assert!(!root.join("Cargo.toml").exists());
}

#[test]
fn a_folder_that_cannot_name_a_crate_is_refused() {
    let dir = TempDir::new().unwrap();
    let error = new_project(dir.path().join("123"), &registry()).unwrap_err();

    assert!(error.to_string().contains("start with a letter"));
}

#[test]
fn open_takes_the_folder_or_its_cargo_toml() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("opener");

    new_project(&root, &registry()).unwrap();

    assert_eq!(project_dir(&root.join("Cargo.toml")), root);
    assert_eq!(project_dir(&root), root);
    assert_eq!(open_project(&root).unwrap().package().name, "opener");
    assert_eq!(
        open_project(root.join("Cargo.toml"))
            .unwrap()
            .package()
            .name,
        "opener"
    );
}

#[test]
fn save_then_reopen_restores_every_resource_exactly() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("roundtrip");
    let registry = registry();
    let mut project = new_project(&root, &registry).unwrap();
    let mut file = project.resource_file().unwrap().clone();
    let res = &mut file.resources;

    let title = res
        .strings
        .add("SAVE_TITLE", "Save changes?".into())
        .unwrap();
    let message = res
        .strings
        .add("SAVE_MESSAGE", "Unsaved work.".into())
        .unwrap();
    let ok = res.strings.add("OK_LABEL", "OK".into()).unwrap();
    let image = res.images.add("LOGO", vec![1, 2, 3, 4]).unwrap();

    res.icons
        .add(
            "APP_ICON",
            IconResource::new(image, None, Some(image), "App".into()),
        )
        .unwrap();
    res.files
        .add(
            "LICENSE",
            FileResource::new("text/plain".into(), b"Sample license text".to_vec()),
        )
        .unwrap();
    res.menus
        .add(
            "MAIN_MENU",
            MenuResource::new(
                MenuKind::Bar,
                vec![
                    MenuItem::command("Quit", "quit").with_shortcut("Ctrl+Q"),
                    MenuItem::Separator,
                ],
            ),
        )
        .unwrap();
    res.alerts
        .add(
            "SAVE_ALERT",
            AlertResource::new(AlertKind::Question, title, message, vec![ok]),
        )
        .unwrap();

    let written = save_project(&mut project, file.clone(), &registry).unwrap();

    assert!(written.iter().all(|p| p.starts_with(GENERATED_DIR)));

    let ids = fs::read_to_string(root.join("src/generated/ids.rs")).unwrap();

    assert!(ids.contains("SAVE_TITLE"), "save regenerates the IDs");
    assert!(ids.contains("MAIN_MENU"));

    let reopened = open_project(&root).unwrap();

    assert_eq!(reopened.resource_file().unwrap(), &file);

    let counts = reopened.resource_counts();

    assert_eq!(
        (counts.strings, counts.images, counts.icons),
        (3, 1, 1),
        "strings, images, icons"
    );
    assert_eq!((counts.files, counts.menus, counts.alerts), (1, 1, 1));
}

/// Builds and runs the checks of a new project with `cargo`, using this workspace's Pushrod in
/// place of the published release.  Slow: run it with `cargo test -p pushrod-chassis --test io --
/// --ignored`.
#[test]
#[ignore = "builds a whole crate; run by hand with --ignored"]
fn a_new_project_builds_without_edits() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("builds");

    new_project(&root, &registry()).unwrap();

    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let workspace = workspace.canonicalize().unwrap();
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

    // Touch nothing that is cached: the project's own crate is always rebuilt, so its warnings
    // are always reported.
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
    let own_warnings: Vec<_> = stderr
        .lines()
        .filter(|line| line.starts_with("src/") && line.contains("warning"))
        .collect();

    assert!(
        output.status.success(),
        "the new project does not build:\n{stderr}"
    );
    assert!(
        own_warnings.is_empty(),
        "the new project has warnings:\n{stderr}"
    );
}
