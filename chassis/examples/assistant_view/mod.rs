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

//! The screenshots of the assistant's dialogs: the settings, the alert that asks before a
//! protection is lowered, and the Connect dialog; and of the [chat].  The address, the token, and the project are
//! fictional.

mod chat;

use std::path::Path;

use chassis::app;
use chassis::assistant::settings::ReviewChanges;
use chassis::assistant::{allow_connections, connect_dialog};
use chassis::project;
use pushrod::widget::WidgetId;
use pushrod_sdl2::Sdl2Backend;
use pushrod_widgets::choice_button::ChoiceButton;
use pushrod_widgets::menu::{Menu, MenuBar};

use crate::tutorial::Tutorial;
use crate::{click, open_window, save_window};

/// The port the pictures show, as the documentation does.
const SAMPLE_PORT: u16 = 47821;

/// The token the pictures show; no Chassis takes it.
const SAMPLE_TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// Draws and runs a few frames.
///
/// # Arguments
///
/// * `window` - The window.
fn settle(window: &mut Tutorial<Sdl2Backend>) {
    for _ in 0..3 {
        window.engine.widgets().draw_loop(&mut window.backend);
        window.engine.run_idle(&mut window.state);
    }
}

/// Clicks an item of **Tools ▸ Assistant**.
///
/// # Arguments
///
/// * `window` - The window.
/// * `item` - The item.
///
/// # Errors
///
/// A message when the menu has no such item.
fn choose(window: &mut Tutorial<Sdl2Backend>, item: Option<WidgetId>) -> Result<(), String> {
    let missing = "the Assistant menu has no such item";
    let bar = window.state.ids.menu_bar;
    let cache = window.engine.widgets();
    // Tools is the last menu but Help, and Assistant its first item.
    let index = app::MENUS.len() - 2;
    let bar = cache.get_as::<MenuBar>(bar).ok_or(missing)?;
    let (title, menu) = (bar.titles()[index], bar.menus()[index]);
    let assistant = cache.get_as::<Menu>(menu).ok_or(missing)?.items()[0];

    for id in [title, assistant, item.ok_or(missing)?] {
        click(&mut window.engine, &mut window.state, id);
        settle(window);
    }

    Ok(())
}

/// Renders one of the assistant's dialogs over a new project.
///
/// # Arguments
///
/// * `path` - Where to save the PNG.
/// * `dialog` - `settings`, `review` (the alert that asks before review is turned off),
///   `connect`, `chat` (a conversation), or `key` (the chat before a key is entered).
///
/// # Errors
///
/// A message for another name, or if the project, the window, or the file fails.
pub fn render(path: &str, dialog: &str) -> Result<(), String> {
    let folder = tempfile::tempdir().map_err(|e| e.to_string())?;

    if matches!(dialog, "chat" | "key") {
        return chat::render(path, folder.path(), dialog == "chat");
    }

    let mut window = open_window(folder.path())?;

    open_sample(&mut window, folder.path())?;

    let settings = &mut window.state.settings.assistant;

    settings.port = SAMPLE_PORT;
    settings.token = Some(SAMPLE_TOKEN.to_string());

    match dialog {
        "connect" => {
            allow_connections(&mut window.state, &mut window.engine, true);

            let item = window.state.assistant.connect_item;

            choose(&mut window, item)?;
            connect_dialog::show(&window.state, window.engine.widgets());
        }
        "settings" | "review" => {
            settings.port = 0;

            if dialog == "settings" {
                settings.review_changes = ReviewChanges::FormsOnly;
            }

            let item = window.state.assistant.settings_item;

            choose(&mut window, item)?;
        }
        _ => {
            return Err(format!(
                "`{dialog}` is not settings, review, connect, chat, or key"
            ));
        }
    }

    if dialog == "review" {
        let review = window.state.ids.assistant_settings.review;

        ChoiceButton::show_list(window.engine.widgets(), review).map_err(|e| e.to_string())?;
        settle(&mut window);

        let off = window
            .engine
            .widgets()
            .get_as::<ChoiceButton>(review)
            .and_then(|choice| choice.items().get(ReviewChanges::Off as usize).copied())
            .ok_or("review has no Off")?;

        click(&mut window.engine, &mut window.state, off);
        settle(&mut window);
    }

    settle(&mut window);

    let saved = save_window(&mut window, path);

    window.state.assistant.stop();
    saved
}

/// Creates a project named `contacts` and opens it.
///
/// # Arguments
///
/// * `window` - The window.
/// * `folder` - The folder it is made in.
///
/// # Errors
///
/// A message if it can't be made.
fn open_sample(window: &mut Tutorial<Sdl2Backend>, folder: &Path) -> Result<(), String> {
    let root = folder.join("contacts");

    project::new_project(&root, &app::registry()).map_err(|e| e.to_string())?;

    let opened = project::open_project(&root).map_err(|e| e.to_string())?;

    app::set_project(&mut window.state, &mut window.engine, opened);
    settle(window);
    Ok(())
}
