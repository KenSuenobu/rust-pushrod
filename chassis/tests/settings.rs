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
//! last project, its tab, and its form, and the Code tab's editor theme.

use std::path::{Path, PathBuf};
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::assistant::activity::SavedTurn;
use chassis::code::{theme_menu, view as code_view};
use chassis::editor_tabs::EditorTab;
use chassis::project::new_project;
use chassis::settings::{
    self, MAX_RECENT, NO_RECENT, PaneLayout, ProjectSettings, Settings, capture_layout,
    restore_layout,
};
use chassis::workspace;
use chassis_code_editor::{CodeEditor, themes};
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
        editor_theme: Some("solarized-dark".into()),
        ..Settings::default()
    };

    settings.opened(Path::new("/projects/alpha"));
    settings.set_project(
        Path::new("/projects/alpha"),
        ProjectSettings {
            form: Some("Main".into()),
            tab: EditorTab::Code,
            log: vec![SavedTurn {
                request: "add a Help button".into(),
                calls: vec![("add_widget".into(), "Button  HelpButton".into())],
            }],
        },
    );

    let again = Settings::from_json(&settings.to_json()).unwrap();

    assert_eq!(again, settings);
}

#[test]
fn changes_not_downloaded_are_remembered_since_the_first() {
    let (alpha, beta) = (Path::new("/projects/alpha"), Path::new("/projects/beta"));
    let mut settings = Settings::default();

    settings.note_change(alpha, 100);
    settings.note_change(alpha, 200);
    settings.note_change(beta, 300);

    let mut again = Settings::from_json(&settings.to_json()).unwrap();

    assert_eq!(again.changed_since_download(alpha), Some(100));
    assert_eq!(again.changed_since_download(beta), Some(300));

    again.note_download(alpha);
    assert_eq!(again.changed_since_download(alpha), None);

    again.forget(beta);
    assert_eq!(again.changed_since_download(beta), None);
    assert!(!again.to_json().contains("undownloaded"));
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

#[cfg(unix)]
#[test]
fn the_settings_file_is_readable_by_its_owner_only() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new().unwrap();
    let path = dir.path().join("settings.json");
    let temporary = dir.path().join("settings.json.tmp");

    // An older file, and a temporary one left by a crash, both readable by everybody.
    std::fs::write(&path, "{}").unwrap();
    std::fs::write(&temporary, "{}").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    std::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(0o644)).unwrap();

    let mut settings = Settings::load_from(path.clone());

    settings.assistant.token = Some("ab".repeat(32));
    settings.save().unwrap();

    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;

    assert_eq!(mode, 0o600);
    assert!(!temporary.exists());
    assert_eq!(
        Settings::load_from(path).assistant.token,
        Some("ab".repeat(32))
    );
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

/// The theme the Code tab's editor draws with.
fn code_theme(
    engine: &mut Engine<ChassisState>,
    state: &ChassisState,
) -> chassis_code_editor::EditorTheme {
    engine
        .widgets()
        .get_as::<CodeEditor>(state.ids.code)
        .unwrap()
        .get_editor_theme()
}

/// The entries of View ▸ Editor Theme that are marked, by text.
fn checked_themes(engine: &mut Engine<ChassisState>, state: &ChassisState) -> Vec<String> {
    state
        .theme_items
        .iter()
        .filter_map(|&id| {
            let item = engine.widgets().get_as::<MenuItem>(id).unwrap();

            item.is_checked().then(|| item.get_text())
        })
        .collect()
}

/// Every file under a folder, relative to it, sorted.
fn files_under(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut folders = vec![root.to_path_buf()];

    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();

            if path.is_dir() {
                folders.push(path);
            } else {
                files.push(path.strip_prefix(root).unwrap().to_path_buf());
            }
        }
    }

    files.sort();
    files
}

#[test]
fn the_editor_theme_menu_lists_every_built_in_theme() {
    let (mut engine, state) = start();
    let texts: Vec<String> = state
        .theme_items
        .iter()
        .map(|&id| engine.widgets().get_as::<MenuItem>(id).unwrap().get_text())
        .collect();
    let expected: Vec<String> = themes::BUILT_IN.iter().map(theme_menu::label).collect();

    assert_eq!(texts, expected);
    assert_eq!(texts[1], "Dark");
    assert_eq!(texts[2], "High contrast");
    // Light is the default, drawn and marked.
    assert_eq!(code_theme(&mut engine, &state), themes::LIGHT);
    assert_eq!(
        checked_themes(&mut engine, &state),
        vec![theme_menu::label(&themes::LIGHT)]
    );
}

#[test]
fn every_built_in_theme_recolors_the_code_tab_at_once() {
    let dir = TempDir::new().unwrap();
    let root = make_project(dir.path(), "themed");
    let (mut engine, mut state) = start();

    app::set_project(
        &mut state,
        &mut engine,
        chassis::project::open_project(&root).unwrap(),
    );
    state.editor.select(EditorTab::Code);
    settle(&mut engine, &mut state);

    let text = engine
        .widgets()
        .get_as::<CodeEditor>(state.ids.code)
        .unwrap()
        .editor()
        .document()
        .text();

    for (slot, theme) in themes::BUILT_IN.iter().enumerate() {
        let chosen = theme_menu::theme_at(slot).unwrap();

        code_view::set_editor_theme(&mut state, &mut engine, chosen);
        settle(&mut engine, &mut state);

        assert_eq!(code_theme(&mut engine, &state), *theme);
        assert_eq!(state.settings.editor_theme.as_deref(), Some(theme.id));
        assert_eq!(
            checked_themes(&mut engine, &state),
            vec![theme_menu::label(theme)]
        );
    }

    // The file stayed open, unchanged.
    let after = engine
        .widgets()
        .get_as::<CodeEditor>(state.ids.code)
        .unwrap()
        .editor()
        .document()
        .text();

    assert_eq!(after, text);
}

#[test]
fn the_editor_theme_comes_back_and_nothing_is_written_to_the_project() {
    let dir = TempDir::new().unwrap();
    let root = make_project(dir.path(), "themed");
    let config = dir.path().join("config").join("settings.json");
    let before = files_under(&root);
    let (mut engine, mut state) = start();

    state.settings = Settings::load_from(config.clone());
    app::set_project(
        &mut state,
        &mut engine,
        chassis::project::open_project(&root).unwrap(),
    );
    code_view::set_editor_theme(&mut state, &mut engine, themes::DARCULA);

    // Choosing saves at once, in the configuration folder.
    assert!(
        std::fs::read_to_string(&config)
            .unwrap()
            .contains("\"editor_theme\": \"darcula\"")
    );
    app::save_settings(&mut state, engine.widgets());

    // A new session.
    let (mut engine, mut state) = start();

    state.settings = Settings::load_from(config);
    app::restore_session(&mut state, &mut engine);
    settle(&mut engine, &mut state);

    assert_eq!(code_theme(&mut engine, &state), themes::DARCULA);
    assert_eq!(
        checked_themes(&mut engine, &state),
        vec!["Darcula (low contrast)"]
    );
    // The IDE's debug configurations are the project's own (issue #815); nothing else is written.
    let written: Vec<PathBuf> = files_under(&root)
        .into_iter()
        .filter(|path| !path.starts_with(".vscode") && !path.starts_with(".idea"))
        .collect();

    assert_eq!(written, before, "the project's files are unchanged");
}

#[test]
fn an_unknown_saved_theme_draws_light() {
    let (mut engine, mut state) = start();

    state.settings.editor_theme = Some("no-such-theme".into());
    app::restore_session(&mut state, &mut engine);

    assert_eq!(code_theme(&mut engine, &state), themes::LIGHT);
    assert_eq!(
        state.settings.editor_theme.as_deref(),
        Some("no-such-theme"),
        "the saved id is kept"
    );
}
