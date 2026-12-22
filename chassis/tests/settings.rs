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

//! Tests for the workspace settings: the file, the recent projects, and restoring the layout, the
//! last project, its tab, and its form.

use std::path::{Path, PathBuf};
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::editor_tabs::EditorTab;
use chassis::project::new_project;
use chassis::settings::{
    self, MAX_RECENT, NO_RECENT, PaneLayout, ProjectSettings, Settings, capture_layout,
    restore_layout,
};
use chassis::workspace;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod_widgets::menu::MenuItem;
use tempfile::TempDir;

/// Builds the window and lays it out.
fn start() -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);

    settle(&mut engine, &mut state);
    (engine, state)
}

/// Draws and runs a few frames, so layout and parts are up to date.
fn settle(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), state);
    }
}

/// Creates a project named `name` in `dir` and returns its folder.
fn make_project(dir: &Path, name: &str) -> PathBuf {
    let root = dir.join(name);

    new_project(&root, &app::registry()).unwrap();
    root
}

/// The text of each entry of Open Recent.
fn recent_texts(engine: &mut Engine<ChassisState>, state: &ChassisState) -> Vec<String> {
    state
        .recent_items
        .iter()
        .map(|&id| engine.widgets().get_as::<MenuItem>(id).unwrap().get_text())
        .collect()
}

#[test]
fn settings_round_trip_through_json() {
    let mut settings = Settings {
        window: Some((1000, 700)),
        layout: Some(PaneLayout::default()),
        ..Settings::default()
    };

    settings.opened(Path::new("/projects/alpha"));
    settings.set_project(
        Path::new("/projects/alpha"),
        ProjectSettings {
            form: Some("Main".into()),
            tab: EditorTab::Code,
        },
    );

    let again = Settings::from_json(&settings.to_json()).unwrap();

    assert_eq!(again, settings);
}

#[test]
fn a_damaged_file_gives_the_defaults() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("settings.json");

    std::fs::write(&path, "{ not json").unwrap();

    let settings = Settings::load_from(path.clone());

    assert_eq!(settings.window, None);
    assert!(settings.recent.is_empty());
    assert_eq!(settings.path, Some(path));
    assert!(Settings::from_json("[1, 2]").is_none());
}

#[test]
fn a_missing_file_gives_the_defaults_and_saving_creates_it() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("nested").join("settings.json");
    let mut settings = Settings::load_from(path.clone());

    assert!(settings.recent.is_empty());

    settings.window = Some((900, 600));
    settings.save().unwrap();

    assert_eq!(Settings::load_from(path).window, Some((900, 600)));
}

#[test]
fn settings_without_a_path_save_nothing() {
    assert!(Settings::default().save().is_ok());
}

#[test]
fn recent_projects_are_newest_first_without_duplicates_and_capped() {
    let mut settings = Settings::default();

    for n in 0..MAX_RECENT + 3 {
        settings.opened(Path::new(&format!("/p/{n}")));
    }

    assert_eq!(settings.recent.len(), MAX_RECENT);
    assert_eq!(
        settings.recent[0],
        PathBuf::from(format!("/p/{}", MAX_RECENT + 2))
    );

    settings.opened(Path::new(&format!("/p/{}", MAX_RECENT)));

    assert_eq!(settings.recent.len(), MAX_RECENT);
    assert_eq!(
        settings.recent[0],
        PathBuf::from(format!("/p/{MAX_RECENT}"))
    );
    assert_eq!(settings.last_project, Some(settings.recent[0].clone()));

    let gone = settings.recent[0].clone();

    settings.forget(&gone);

    assert!(!settings.recent.contains(&gone));
    assert_eq!(settings.last_project, None);
}

#[test]
fn a_tiny_saved_window_is_ignored() {
    let settings = Settings {
        window: Some((10, 10)),
        ..Settings::default()
    };

    assert_eq!(settings::opening_size(&settings), app::window_size());

    let settings = Settings {
        window: Some((1400, 900)),
        ..Settings::default()
    };

    assert_eq!(settings::opening_size(&settings), size(1400, 900));
}

#[test]
fn the_layout_comes_back() {
    let (mut engine, mut state) = start();
    let ids = state.ids.workspace;

    // Open the output panel, hide the inspector, and widen the drawer.
    assert!(chassis::output_panel::toggle(engine.widgets(), &ids));
    assert!(workspace::toggle_inspector(engine.widgets(), &ids));
    engine
        .widgets()
        .get_as_mut::<pushrod_widgets::split_view::SplitView>(ids.split)
        .unwrap()
        .set_position(0, 330);
    settle(&mut engine, &mut state);

    let saved = capture_layout(engine.widgets(), &ids);

    assert!(saved.inspector.collapsed);
    assert!(!saved.output.collapsed);
    assert_eq!(saved.drawer.size, Some(330));

    let (mut engine, mut state) = start();
    let ids = state.ids.workspace;

    assert_ne!(capture_layout(engine.widgets(), &ids), saved);

    restore_layout(engine.widgets(), &ids, &saved);
    settle(&mut engine, &mut state);

    let restored = capture_layout(engine.widgets(), &ids);

    assert_eq!(restored.drawer, saved.drawer);
    assert!(restored.inspector.collapsed);
    assert!(!restored.output.collapsed);
    assert_eq!(restored.output.size, saved.output.size);
    assert_eq!(restored.project, saved.project);
}

#[test]
fn restarting_reopens_the_last_project_in_its_tab() {
    let dir = TempDir::new().unwrap();
    let root = make_project(dir.path(), "hello");
    let config = dir.path().join("config").join("settings.json");
    let (mut engine, mut state) = start();

    state.settings = Settings::load_from(config.clone());
    app::set_project(
        &mut state,
        &mut engine,
        chassis::project::open_project(&root).unwrap(),
    );
    state.editor.select(EditorTab::Code);
    app::save_settings(&mut state, engine.widgets());

    assert!(config.exists());

    // A new session.
    let (mut engine, mut state) = start();

    state.settings = Settings::load_from(config);
    assert!(state.settings.window.is_some());
    app::restore_session(&mut state, &mut engine);
    settle(&mut engine, &mut state);

    let project = state.project.as_ref().expect("the last project reopened");

    assert_eq!(project.root(), root.as_path());
    assert_eq!(state.editor.active(), EditorTab::Code);
    assert_eq!(state.settings.recent, vec![root]);
}

#[test]
fn a_project_that_is_gone_is_forgotten_at_start() {
    let dir = TempDir::new().unwrap();
    let (mut engine, mut state) = start();
    let gone = dir.path().join("gone");

    state.settings.opened(&gone);
    app::restore_session(&mut state, &mut engine);

    assert!(state.project.is_none());
    assert!(state.settings.recent.is_empty());
    assert_eq!(state.settings.last_project, None);
}

#[test]
fn open_recent_lists_the_recent_projects() {
    let dir = TempDir::new().unwrap();
    let first = make_project(dir.path(), "first");
    let second = make_project(dir.path(), "second");
    let (mut engine, mut state) = start();

    assert_eq!(state.recent_items.len(), MAX_RECENT);
    assert_eq!(recent_texts(&mut engine, &state)[0], NO_RECENT);

    for root in [&first, &second] {
        app::set_project(
            &mut state,
            &mut engine,
            chassis::project::open_project(root).unwrap(),
        );
    }

    let texts = recent_texts(&mut engine, &state);

    assert_eq!(texts[0], second.to_string_lossy());
    assert_eq!(texts[1], first.to_string_lossy());
}

#[test]
fn closing_the_window_with_nothing_unsaved_saves_the_settings() {
    let dir = TempDir::new().unwrap();
    let config = dir.path().join("config").join("settings.json");
    let (mut engine, mut state) = start();

    state.settings = Settings::load_from(config.clone());
    assert!(!config.exists());

    engine.dispatch(pushrod::input::InputEvent::Quit, &mut state);

    assert!(!engine.is_running(), "the window closed");
    assert!(config.exists(), "closing saved the settings");
}
