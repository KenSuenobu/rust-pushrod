//! Multiple windows per project: the `windows` and `startup` settings of
//! `[package.metadata.chassis]` say which forms are separate windows and which opens first, and
//! code generation writes `src/generated/windows.rs` to open them by form ID.

use std::fs;
use std::path::Path;

use chassis::project::windows::{WINDOWS_FILE, windows_source};
use chassis::project::{FormRole, Package, Project, Template, new_project_from};
use pushrod::registry::WidgetRegistry;
use tempfile::TempDir;

/// A registry holding the standard widgets.
fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    registry
}

/// Creates a project from the two-window template, then replaces its window settings.
///
/// # Arguments
///
/// * `settings` - The lines after `resources` in `[package.metadata.chassis]`.
///
/// # Returns
///
/// The folder (kept alive) and the project, loaded again with the new settings.
fn project_with(settings: &str) -> (TempDir, Project) {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("demo");
    let project = new_project_from(&root, &registry(), Template::Windows).unwrap();
    let manifest = root.join("Cargo.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    let text = text.replace(&Template::Windows.settings(), settings);

    fs::write(&manifest, text).unwrap();
    drop(project);

    let project = Project::load(&root).unwrap();

    (dir, project)
}

/// Returns the message of a failed window plan.
fn plan_error(settings: &str) -> String {
    let (_dir, project) = project_with(settings);

    project.window_plan().unwrap_err().to_string()
}

#[test]
fn the_manifest_reads_windows_and_startup() {
    let package = Package::parse(
        "[package]\nname = \"demo\"\n\n[package.metadata.chassis]\n\
         windows = [\"MainWindow\", \"Palette\"]\nstartup = \"Palette\"\n",
    )
    .unwrap();

    assert_eq!(
        package.windows,
        Some(vec!["MainWindow".to_string(), "Palette".to_string()])
    );
    assert_eq!(package.startup.as_deref(), Some("Palette"));
}

#[test]
fn the_manifest_without_settings_has_none() {
    let package = Package::parse("[package]\nname = \"demo\"\n").unwrap();

    assert_eq!(package.windows, None);
    assert_eq!(package.startup, None);
}

#[test]
fn windows_must_be_a_list_of_names() {
    for bad in ["windows = \"MainWindow\"", "windows = [1, 2]"] {
        let text = format!("[package]\nname = \"demo\"\n\n[package.metadata.chassis]\n{bad}\n");

        assert!(Package::parse(&text).is_err(), "{bad}");
    }
}

#[test]
fn without_settings_the_first_form_is_the_only_window() {
    let (_dir, project) = project_with("");
    let plan = project.window_plan().unwrap();

    assert!(!plan.configured);
    assert_eq!(plan.windows, ["MainWindow"]);
    assert_eq!(plan.startup.as_deref(), Some("MainWindow"));
    assert_eq!(plan.role("MainWindow"), FormRole::Window);
    assert_eq!(plan.role("Palette"), FormRole::Dialog);
    assert_eq!(windows_source(&project).unwrap(), None);
}

#[test]
fn the_template_marks_two_windows_and_starts_with_the_main_window() {
    let (_dir, project) = project_with(&Template::Windows.settings());
    let plan = project.window_plan().unwrap();

    assert!(plan.configured);
    assert_eq!(plan.windows, ["MainWindow", "Palette"]);
    assert_eq!(plan.startup.as_deref(), Some("MainWindow"));
    assert_eq!(plan.role("Palette"), FormRole::Window);
}

#[test]
fn the_startup_window_is_configurable() {
    let (_dir, project) =
        project_with("windows = [\"MainWindow\", \"Palette\"]\nstartup = \"Palette\"\n");

    assert_eq!(
        project.window_plan().unwrap().startup.as_deref(),
        Some("Palette")
    );

    let source = windows_source(&project).unwrap().unwrap();

    assert!(source.contains("pub const STARTUP: FormId = ids::forms::PALETTE;"));
    // The startup window takes the package's name as its title; the others their form's.
    assert!(source.contains("ids::forms::PALETTE => (\"Palette\", \"demo\", 220, 140"));
    assert!(source.contains("ids::forms::MAIN_WINDOW => (\"MainWindow\", \"MainWindow\""));
}

#[test]
fn without_startup_the_first_window_opens_first() {
    let (_dir, project) = project_with("windows = [\"Palette\", \"MainWindow\"]\n");

    assert_eq!(
        project.window_plan().unwrap().startup.as_deref(),
        Some("Palette")
    );
}

#[test]
fn a_window_that_is_not_a_form_is_refused() {
    assert!(plan_error("windows = [\"MainWindow\", \"Toolbox\"]\n").contains("`Toolbox`"));
}

#[test]
fn a_window_named_twice_is_refused() {
    assert!(plan_error("windows = [\"Palette\", \"Palette\"]\n").contains("twice"));
}

#[test]
fn an_empty_window_list_is_refused() {
    assert!(plan_error("windows = []\n").contains("at least one"));
}

#[test]
fn a_startup_that_is_not_a_window_is_refused() {
    let message = plan_error("windows = [\"MainWindow\"]\nstartup = \"Palette\"\n");

    assert!(message.contains("not one of the windows"), "{message}");
}

#[test]
fn a_startup_without_windows_is_refused() {
    assert!(plan_error("startup = \"Palette\"\n").contains("needs a windows list"));
}

#[test]
fn check_reports_a_bad_window_setting() {
    let (_dir, project) = project_with("windows = [\"Toolbox\"]\n");
    let problems = chassis::cli::check(&project, &registry());

    assert!(
        problems.iter().any(|p| p.message.contains("`Toolbox`")),
        "{problems:?}"
    );
}

#[test]
fn the_template_generates_the_windows_module() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("demo");
    let project = new_project_from(&root, &registry(), Template::Windows).unwrap();
    let windows = fs::read_to_string(root.join(WINDOWS_FILE)).unwrap();
    let module = fs::read_to_string(root.join("src/generated/mod.rs")).unwrap();
    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();

    assert!(manifest.contains("windows = [\"MainWindow\", \"Palette\"]"));
    assert!(manifest.contains("startup = \"MainWindow\""));
    assert!(module.contains("pub mod windows;"));
    assert!(windows.contains("include_bytes!(\"../../demo.prsc\")"));
    assert!(windows.contains("const RESOURCE_FILE: &str = \"demo.prsc\";"));
    assert!(windows.contains("Resources::load_dev(path, RESOURCES)"));
    assert!(windows.contains(
        "pub const WINDOWS: &[FormId] = &[ids::forms::MAIN_WINDOW, ids::forms::PALETTE];"
    ));
    assert!(windows.contains("pub const STARTUP: FormId = ids::forms::MAIN_WINDOW;"));
    assert!(windows.contains("pub fn open_window(&mut self, form: FormId)"));
    assert!(windows.contains("super::palette_wiring::wire as Wire"));
    assert!(chassis::cli::check(&project, &registry()).is_empty());

    let main = fs::read_to_string(root.join("src/main.rs")).unwrap();

    assert!(main.contains("app.open_window(generated::windows::STARTUP)"));

    let handlers = fs::read_to_string(root.join("src/forms/main_window.rs")).unwrap();

    assert!(handlers.contains("windows::open_window(ui, ids::forms::PALETTE)"));
}

#[test]
fn generation_is_the_same_every_time() {
    let (_dir, project) = project_with(&Template::Windows.settings());
    let first = windows_source(&project).unwrap();
    let second = windows_source(&project).unwrap();

    assert_eq!(first, second);
    assert!(Path::new(WINDOWS_FILE).starts_with("src/generated"));
}
