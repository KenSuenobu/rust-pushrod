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

//! Source control status (#219): the drawer marks changed and new resources, and the status bar
//! shows the branch; outside a Git repository, nothing changes.

use std::path::Path;
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::project::resources::{self, ResourceKind};
use chassis::project::vcs::{self, Change};
use chassis::project::{Project, new_project};
use git2::{IndexAddOption, Repository, Signature};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod_widgets::list_view::{ListModel, ListView, VecModel};
use pushrod_widgets::status_bar::StatusBar;
use pushrod_widgets::text::Text;
use tempfile::TempDir;

/// Creates a project named `hello` in a new temporary folder.
fn project() -> (TempDir, Project) {
    let dir = TempDir::new().unwrap();
    let project = new_project(dir.path().join("hello"), &app::registry()).unwrap();

    (dir, project)
}

/// Commits everything in the project's folder to a new repository on `trunk`.
fn commit_all(root: &Path) -> Repository {
    let repo = Repository::init(root).unwrap();

    repo.set_head("refs/heads/trunk").unwrap();
    commit(&repo);
    repo
}

/// Commits the working folder.
fn commit(repo: &Repository) {
    let mut index = repo.index().unwrap();

    index.add_all(["*"], IndexAddOption::DEFAULT, None).unwrap();
    index.write().unwrap();

    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let who = Signature::now("Test", "test@example.com").unwrap();
    let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
    let parents: Vec<_> = parent.iter().collect();

    repo.commit(Some("HEAD"), &who, &who, "Test", &tree, &parents)
        .unwrap();
}

/// The first form's name in the project.
fn first_form(project: &Project) -> String {
    project.resource_file().unwrap().forms[0].name.clone()
}

#[test]
fn outside_a_repository_nothing_is_read() {
    let (_dir, project) = project();

    assert!(
        vcs::read(
            project.root(),
            project.resource_path(),
            project.resource_file()
        )
        .is_none()
    );
}

#[test]
fn a_clean_project_shows_the_branch_and_no_marks() {
    let (_dir, project) = project();

    commit_all(project.root());

    let status = vcs::read(
        project.root(),
        project.resource_path(),
        project.resource_file(),
    )
    .unwrap();

    assert_eq!(status.branch, "trunk");
    assert!(status.marks.is_empty());
}

#[test]
fn a_new_resource_is_added_and_an_edited_one_modified() {
    let (_dir, project) = project();

    commit_all(project.root());

    let mut file = project.resource_file().unwrap().clone();
    let form = first_form(&project);

    resources::add(&mut file, ResourceKind::Strings, "Greeting").unwrap();
    resources::add(&mut file, ResourceKind::Forms, "Second").unwrap();

    let status = vcs::read(project.root(), project.resource_path(), Some(&file)).unwrap();

    assert_eq!(
        status.change(ResourceKind::Strings, "Greeting"),
        Some(Change::Added)
    );
    assert_eq!(
        status.change(ResourceKind::Forms, "Second"),
        Some(Change::Added)
    );
    assert_eq!(status.change(ResourceKind::Forms, &form), None);

    // A form whose widgets differ from the committed ones is modified.
    let root = file.form(&form).unwrap().root;

    file.objects[root as usize].width += 10;

    let status = vcs::read(project.root(), project.resource_path(), Some(&file)).unwrap();

    assert_eq!(
        status.change(ResourceKind::Forms, &form),
        Some(Change::Modified)
    );
}

#[test]
fn a_changed_handler_file_marks_its_form() {
    let (_dir, project) = project();
    let form = first_form(&project);
    let handler = project
        .root()
        .join("src/forms")
        .join(format!("{}.rs", chassis::project::form_module(&form)));

    commit_all(project.root());
    std::fs::write(
        &handler,
        format!(
            "{}\n// edited\n",
            std::fs::read_to_string(&handler).unwrap()
        ),
    )
    .unwrap();

    let status = vcs::read(
        project.root(),
        project.resource_path(),
        project.resource_file(),
    )
    .unwrap();

    assert_eq!(
        status.change(ResourceKind::Forms, &form),
        Some(Change::Modified)
    );
}

#[test]
fn an_uncommitted_project_is_all_added() {
    let (_dir, project) = project();

    Repository::init(project.root()).unwrap();

    let status = vcs::read(
        project.root(),
        project.resource_path(),
        project.resource_file(),
    )
    .unwrap();
    let form = first_form(&project);

    assert!(!status.branch.is_empty());
    assert_eq!(
        status.change(ResourceKind::Forms, &form),
        Some(Change::Added)
    );
}

#[test]
fn labels_round_trip() {
    assert_eq!(vcs::label("Hello", Some(Change::Modified)), "Hello  M");
    assert_eq!(vcs::label("Hello", Some(Change::Added)), "Hello  A");
    assert_eq!(vcs::label("Hello", None), "Hello");
    assert_eq!(vcs::plain("Hello  M"), "Hello");
    assert_eq!(vcs::plain("Hello"), "Hello");
}

/// Builds the application and settles it.
fn start() -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let state = app::build(&mut engine);
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));
    let mut state = state;

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), &mut state);
    }

    (engine, state)
}

/// The text of the status bar's first field and of the Forms list's first row.
fn shown(engine: &mut Engine<ChassisState>, state: &ChassisState) -> (String, String) {
    let field = engine
        .widgets()
        .get_as::<StatusBar>(state.ids.status_bar)
        .unwrap()
        .fields()[0];
    let status = engine.widgets().get_as::<Text>(field).unwrap().get_text();
    let list = state.ids.project_drawer.section(ResourceKind::Forms).list;
    let row = engine
        .widgets()
        .get_as::<ListView>(list)
        .unwrap()
        .model::<VecModel>()
        .unwrap()
        .item(0);

    (status.to_string(), row)
}

#[test]
fn the_window_shows_the_branch_and_the_marks() {
    let (_dir, project) = project();
    let form = first_form(&project);

    commit_all(project.root());

    let (mut engine, mut state) = start();

    app::set_project(&mut state, &mut engine, project);

    let (status, row) = shown(&mut engine, &state);

    assert!(status.ends_with(" · trunk"), "{status}");
    assert_eq!(row, form);

    // A changed handler file marks the form `M`.
    let handler = root_of(&state)
        .join("src/forms")
        .join(format!("{}.rs", chassis::project::form_module(&form)));

    std::fs::write(&handler, "// edited\n").unwrap();
    app::refresh_vcs(&mut state, &mut engine);

    assert_eq!(shown(&mut engine, &state).1, format!("{form}  M"));

    // A new project that is in no repository shows neither.
    let (_other_dir, other) = project_without_git();
    let form = first_form(&other);

    app::set_project(&mut state, &mut engine, other);

    let (status, row) = shown(&mut engine, &state);

    assert!(
        !status.contains('·') || !status.contains("trunk"),
        "{status}"
    );
    assert_eq!(row, form);
}

/// The open project's folder.
fn root_of(state: &ChassisState) -> std::path::PathBuf {
    state.project.as_ref().unwrap().root().to_path_buf()
}

/// A project in no repository.
fn project_without_git() -> (TempDir, Project) {
    project()
}

#[test]
fn an_edit_marks_the_form_without_a_save() {
    let (_dir, project) = project();
    let form = first_form(&project);

    commit_all(project.root());

    let (mut engine, mut state) = start();

    app::set_project(&mut state, &mut engine, project);

    let handler = root_of(&state)
        .join("src/forms")
        .join(format!("{}.rs", chassis::project::form_module(&form)));

    std::fs::write(&handler, "// edited\n").unwrap();

    // The editors report each change through `set_modified`; the mark follows with no Save.
    app::set_modified(&mut state, &mut engine, true);

    assert_eq!(shown(&mut engine, &state).1, format!("{form}  M"));
}
