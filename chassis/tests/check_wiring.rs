//! Tests of custom check wiring: each custom check a form names is bound to a `check_<name>`
//! function by the generated wiring, so a missing function stops the build; saving adds a stub
//! for a new check, and `chassis check` reports a missing one.  No window is involved.

use std::fs;
use std::path::Path;

use chassis::cli::{ProblemKind, check};
use chassis::codegen::wiring::{
    check_function, check_stub, custom_checks, generate_wiring, insert_check_stubs, match_checks,
    wiring_path, write_wiring,
};
use chassis::project::save_project;
use chassis::{Project, ProjectError};
use pushrod::engine::Engine;
use pushrod::form::validation::Validator;
use pushrod::form::{FormFile, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::size;
use pushrod::registry::WidgetRegistry;
use tempfile::TempDir;

/// The generated code under test, as committed.  `CHASSIS_BLESS=1 cargo test -p pushrod-chassis --test
/// check_wiring` rewrites its wiring file from the generator.
#[path = "checked/generated/mod.rs"]
mod generated;

/// The developer's functions, as committed.
#[path = "checked/forms/mod.rs"]
mod forms;

/// The application state the generated wiring names.
#[derive(Default)]
pub struct AppState;

const MANIFEST: &str = "[package]\nname = \"demo\"\nversion = \"1.0.0\"\nedition = \"2024\"\n";

/// The committed handler file.
const HANDLERS: &str = include_str!("checked/forms/login.rs");

/// A registry holding the standard widgets.
fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);

    registry
}

/// Stores a custom check on an object.
///
/// # Arguments
///
/// * `object` - The object.
/// * `name` - The check's name.
fn add_check(object: &mut ObjectRecord, name: &str) {
    object.properties.push(Property::Validator(
        Validator::custom(name, |_| true, "Not accepted").to_record(None, |_| None),
    ));
}

/// Builds the `Login` form: a panel holding a password field with the custom check
/// `strong password`, and a field with a check Chassis's struct binding owns.
fn form_file() -> FormFile {
    let mut file = FormFile::new();
    let mut panel = ObjectRecord::new("pushrod.panel");

    panel.width = 200;
    panel.height = 80;
    let root = file.add_object(None, panel);
    let mut password = ObjectRecord::new("pushrod.text_field");

    password.width = 120;
    password.height = 24;
    add_check(&mut password, "strong password");
    add_check(&mut password, "strong password");
    let password = file.add_object(Some(root), password);
    let mut age = ObjectRecord::new("pushrod.text_field");

    age.y = 30;
    age.width = 120;
    age.height = 24;
    add_check(&mut age, "chassis.member.age");
    file.add_object(Some(root), age);

    file.add_form("Login", root);
    file.add_symbol(SymbolKind::Id, password, "PASSWORD");

    file
}

/// Creates a project from a resource file whose `Login` handler file holds `handlers`, or has
/// none.
fn project_from(file: &FormFile, handlers: Option<&str>) -> (TempDir, Project) {
    let dir = TempDir::new().unwrap();

    fs::write(dir.path().join("Cargo.toml"), MANIFEST).unwrap();
    fs::write(dir.path().join("app.prsc"), file.to_bytes().unwrap()).unwrap();
    fs::create_dir_all(dir.path().join("src/forms")).unwrap();

    if let Some(handlers) = handlers {
        fs::write(dir.path().join("src/forms/login.rs"), handlers).unwrap();
    }

    let project = Project::load(dir.path()).unwrap();

    (dir, project)
}

/// Creates a project from [`form_file`].
fn project_with(handlers: Option<&str>) -> (TempDir, Project) {
    project_from(&form_file(), handlers)
}

#[test]
fn checks_are_listed_without_chassis_own() {
    let file = form_file();

    assert_eq!(
        custom_checks(&file, file.forms[0].root),
        vec!["strong password".to_string()]
    );
    assert_eq!(
        check_function("strong password").as_deref(),
        Some("check_strong_password")
    );
    assert_eq!(
        check_function("StrongPassword").as_deref(),
        Some("check_strong_password")
    );
    assert_eq!(check_function("?!"), None);
}

#[test]
fn the_wiring_binds_each_check_to_its_function() {
    let (_dir, project) = project_with(Some(HANDLERS));
    let checks = match_checks(&project, "Login").unwrap();

    assert_eq!(checks.len(), 1);
    assert_eq!(checks[0].name, "strong password");
    assert_eq!(checks[0].function, "check_strong_password");

    let text = generate_wiring(&project, &registry(), "Login").unwrap();

    assert!(text.contains("use crate::forms::login::{check_strong_password};"));
    assert!(text.contains("validation.bind_custom(\"strong password\", check_strong_password);"));
    assert!(!text.contains("chassis.member.age"));
    assert!(!text.contains("use super::ids;"));
}

#[test]
fn the_wiring_names_a_missing_function_so_the_build_stops() {
    // The handler file has no `check_strong_password`: the wiring still imports it, which does
    // not compile.
    let (_dir, project) = project_with(Some("pub fn helper() {}\n"));
    let text = generate_wiring(&project, &registry(), "Login").unwrap();

    assert!(text.contains("check_strong_password"));
}

#[test]
fn generated_files_match_the_committed_ones() {
    let (dir, project) = project_with(Some(HANDLERS));

    write_wiring(&project, &registry(), "Login").unwrap();

    let wiring = fs::read_to_string(dir.path().join(wiring_path("Login"))).unwrap();
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/checked/generated");

    if std::env::var_os("CHASSIS_BLESS").is_some() {
        fs::write(base.join("login_wiring.rs"), &wiring).unwrap();
    }

    assert_eq!(
        fs::read_to_string(base.join("login_wiring.rs")).unwrap(),
        wiring
    );
}

#[test]
fn the_generated_wiring_binds_the_check() {
    let mut engine: Engine<AppState> = Engine::new(size(320, 200), 30);

    pushrod_widgets::register(engine.widget_registry());

    let form = engine.load_form(&form_file(), "Login").unwrap();
    let field = form.named("PASSWORD").unwrap();

    generated::login_wiring::wire(&mut engine, &form);

    let validation = engine.widgets().validation(form.root()).unwrap();

    // Only the struct binding's check is left for its generated `show` to bind.
    assert_eq!(validation.unbound_checks().len(), 1);
    assert_eq!(validation.unbound_checks()[0].1, "chassis.member.age");
    assert_eq!(validation.check(field, "short", None), Some(0));
    assert_eq!(validation.check(field, "long enough now", None), None);
    assert!(forms::login::check_strong_password("twelve chars"));
}

#[test]
fn problems_are_refused_with_the_check_named() {
    let (_dir, project) =
        project_with(Some("fn check_strong_password(_: &str) -> bool { true }\n"));

    match generate_wiring(&project, &registry(), "Login") {
        Err(ProjectError::Handlers { message, .. }) => {
            assert!(message.contains("must be `pub`"), "{message}")
        }
        other => panic!("expected a refusal, got {other:?}"),
    }

    let mut file = form_file();

    add_check(&mut file.objects[1], "Strong Password");

    let (_dir, project) = project_from(&file, Some(HANDLERS));

    match match_checks(&project, "Login") {
        Err(ProjectError::Handlers { message, .. }) => {
            assert!(
                message.contains("would both use `check_strong_password`"),
                "{message}"
            )
        }
        other => panic!("expected a refusal, got {other:?}"),
    }

    let mut file = form_file();

    add_check(&mut file.objects[1], "!!");

    let (_dir, project) = project_from(&file, Some(HANDLERS));

    match match_checks(&project, "Login") {
        Err(ProjectError::Handlers { message, .. }) => {
            assert!(message.contains("cannot name a function"), "{message}")
        }
        other => panic!("expected a refusal, got {other:?}"),
    }

    assert!(match_checks(&project, "Missing").is_err());
}

#[test]
fn a_new_check_gets_a_stub_once() {
    let (dir, mut project) = project_with(Some("//! Login.\n"));

    assert_eq!(
        insert_check_stubs(&mut project, "Login").unwrap(),
        vec!["check_strong_password".to_string()]
    );
    assert!(
        insert_check_stubs(&mut project, "Login")
            .unwrap()
            .is_empty()
    );

    let text = fs::read_to_string(dir.path().join("src/forms/login.rs")).unwrap();

    assert!(text.starts_with("//! Login.\n"));
    assert!(text.contains(&check_stub("strong password", "check_strong_password")));
    assert!(text.contains("pub fn check_strong_password(value: &str) -> bool {"));
}

#[test]
fn a_form_without_a_handler_file_gets_no_stub() {
    let (dir, mut project) = project_with(None);

    assert!(
        insert_check_stubs(&mut project, "Login")
            .unwrap()
            .is_empty()
    );
    assert!(!dir.path().join("src/forms/login.rs").exists());
}

#[test]
fn saving_adds_the_stub_and_check_reports_a_missing_function() {
    let (dir, mut project) = project_with(Some("//! Login.\n"));
    let problems = check(&project, &registry());

    assert!(
        problems.iter().any(|p| p.kind == ProblemKind::Missing
            && p.message.contains("`check_strong_password`")
            && p.message.contains("\"strong password\"")),
        "{problems:?}"
    );

    save_project(&mut project, form_file(), &registry()).unwrap();

    let text = fs::read_to_string(dir.path().join("src/forms/login.rs")).unwrap();

    assert!(text.contains("pub fn check_strong_password(value: &str) -> bool {"));

    let project = Project::load(dir.path()).unwrap();

    assert!(check(&project, &registry()).is_empty());
}
