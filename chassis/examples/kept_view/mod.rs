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

//! The `--kept` screenshots: projects kept in the browser.  A project in memory takes the place of
//! one in the browser's storage, with the path it has there, and this program answers for the page.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chassis::app;
use chassis::project::browser_storage::BrowserStorage;
use chassis::project::templates::Template;
use chassis::project::{MemoryStorage, new_project_in};
use chassis::settings::Settings;
use chassis::web::{HOME, projects};
use pushrod::backend::Backend;
use pushrod::engine::Engine;
use pushrod::input::InputEvent;
use pushrod_sdl2::{Sdl2Backend, WindowSettings};
use pushrod_widgets::menu::MenuBar;

/// The fictional projects kept, the open one first.
const PROJECTS: [&str; 3] = ["contacts", "hello", "tip-calculator"];

/// Renders the window with a kept project open, and saves it.
///
/// # Arguments
///
/// * `path` - Where to save the PNG.
/// * `show` - `menu` for the File menu, or `reminder` for the alert that offers a download.
///
/// # Returns
///
/// `Ok` once the file is written.
///
/// # Errors
///
/// A message if `show` is neither, or if the project, the window, or the file fails.
pub fn render(path: &str, show: &str) -> Result<(), String> {
    if !["menu", "reminder"].contains(&show) {
        return Err("--kept takes menu or reminder".to_string());
    }

    let folder = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mailbox = folder.path().join("mailbox");
    let storage = BrowserStorage::new(folder.path().join("home"), mailbox.clone())
        .map_err(|e| e.to_string())?;
    let kept = PROJECTS.map(|name| Path::new(HOME).join(name));
    let project = new_project_in(
        Arc::new(MemoryStorage::new(&kept[0])),
        PROJECTS[0],
        false,
        &app::registry(),
        Template::Empty,
    )
    .map_err(|e| e.to_string())?;

    let window = app::window_size();
    let mut engine = Engine::new(window, 30);
    let mut state = app::build(&mut engine);
    let mut backend =
        Sdl2Backend::new(&WindowSettings::new(app::TITLE, window)).map_err(|e| e.to_string())?;

    backend.set_fonts(engine.fonts().clone());
    engine.dispatch(InputEvent::ScaleChanged(backend.scale_factor()), &mut state);
    state.settings = Settings::load_from(folder.path().join("settings.json"));
    projects::start(&mut state, &mut engine, storage);
    app::set_project(&mut state, &mut engine, project);
    state.settings.recent = kept.to_vec();
    app::show_recent(engine.widgets(), &state);

    if show == "reminder" {
        // Changed long ago, and never downloaded.
        state.settings.note_change(&kept[0], 0);
    }

    // The page's answer: the projects are kept.
    std::fs::write(mailbox.join("kept"), "ok").map_err(|e| e.to_string())?;

    let start = Instant::now();

    for tick in 1..=3 {
        engine.advance(
            start + projects::TICK * tick + Duration::from_millis(50),
            &mut state,
        );
        engine.widgets().draw_loop(&mut backend);
    }

    if show == "menu" {
        MenuBar::show_menu(engine.widgets(), state.ids.menu_bar, 0).map_err(|e| e.to_string())?;
    }

    for _ in 0..3 {
        engine.run_idle(&mut state);
        engine.widgets().draw_loop(&mut backend);
    }

    engine.widgets().invalidate_all();
    engine.widgets().draw_loop(&mut backend);
    backend.save_screenshot(path).map_err(|e| e.to_string())
}
