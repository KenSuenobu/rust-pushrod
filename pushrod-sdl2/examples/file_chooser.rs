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

//! File choosers opened with `ui.file_chooser`.
//!
//! - **Open...** opens a chooser in the current folder that lists Rust files, with two filter
//!   choices beside the Filter field (`*.rs` and `*`).
//! - **Save...** opens one that asks for a name to save under, with an extra **New Folder**
//!   button that creates `New Folder` in the folder shown and lists the folder again.
//! - The status line shows the path the completion closure got, or that it was cancelled.
//! - While a chooser is open the rest of the window is drawn, darkened, but inert.
//!
//! Run it with `cargo run -p pushrod-sdl2 --example file_chooser`.  Pass
//! `--screenshot <file.png>` to open the chooser on a temporary folder of fictional files, draw
//! one frame, save it, and exit.  This is how the documentation screenshot is made.  All sample
//! data is fictional.

use pushrod::engine::{Engine, Ui};
use pushrod::event::Event;
use pushrod::geometry::{Point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_sdl2::{Sdl2Backend, WindowSettings};
use pushrod_widgets::button::Button;
use pushrod_widgets::file_chooser::{FileChooser, FileChooserExt, FileChooserMode};
use pushrod_widgets::list_view::ListView;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use std::path::{Path, PathBuf};

/// The window size, in pixels.
const WINDOW_W: u32 = 640;
const WINDOW_H: u32 = 480;

/// Where the **Open...** button is, for the screenshot's scripted click.
const OPEN_BUTTON: Point = Point { x: 80, y: 68 };

/// The folder name the screenshot shows instead of the temporary folder's real path.
const SCREENSHOT_FOLDER: &str = "/home/user/projects";

/// The label of the button added to the Save chooser, and the name of the folder it creates.
const NEW_FOLDER: &str = "New Folder";

/// Creates `New Folder` in the folder a chooser shows when its **New Folder** button is clicked,
/// and lists the folder again.  An added button is an ordinary part, so its `Clicked` arrives
/// like any other widget's and the chooser stays open.
///
/// # Arguments
///
/// * `ui` - The callback's `Ui`.
/// * `event` - The event to look at.
fn follow_new_folder(ui: &mut Ui<PathBuf>, event: &Event) {
    let Event::Clicked { id, .. } = event else {
        return;
    };

    if ui.get::<Button>(*id).map(Button::get_text).as_deref() != Some(NEW_FOLDER) {
        return;
    }

    let Some(chooser) = ui.widgets().get(*id).map(|button| button.get_parent()) else {
        return;
    };
    let folder = ui
        .get::<FileChooser>(chooser)
        .map(|chooser| chooser.folder().to_path_buf());

    if let Some(folder) = folder
        && std::fs::create_dir(folder.join(NEW_FOLDER)).is_ok()
    {
        let _ = FileChooser::reload(ui.widgets(), chooser);
    }
}

/// Opens a file chooser and reports the chosen path on the status line.
///
/// # Arguments
///
/// * `ui` - The callback's `Ui`.
/// * `status` - The status line's ID.
/// * `mode` - Open or Save.
/// * `start` - The folder to list first.
///
/// # Returns
///
/// The chooser's ID.
fn open_chooser(
    ui: &mut Ui<PathBuf>,
    status: WidgetId,
    mode: FileChooserMode,
    start: &Path,
) -> WidgetId {
    let filter = if mode == FileChooserMode::Open {
        "*.rs"
    } else {
        ""
    };
    let mut chooser = ui.file_chooser(mode, start, filter, move |_state, ui, path| {
        let line = match path {
            Some(path) => format!("Chose {}", path.display()),
            None => "Cancelled".to_string(),
        };

        if let Some(text) = ui.get_mut::<Text>(status) {
            text.set_text(line);
        }
    });
    let id = chooser.id();

    if mode == FileChooserMode::Open {
        chooser.add_filter_choice(ui, "*.rs");
        chooser.add_filter_choice(ui, "*");
    } else {
        chooser.add_button(ui, NEW_FOLDER);
    }

    id
}

/// Clicks the left mouse button at a point.
///
/// # Arguments
///
/// * `engine` - The application.
/// * `state` - The application state.
/// * `position` - Where to click, in window coordinates.
fn click(engine: &mut Engine<PathBuf>, state: &mut PathBuf, position: Point) {
    for down in [true, false] {
        let event = if down {
            InputEvent::MouseDown {
                position,
                button: MouseButton::Left,
                clicks: 1,
            }
        } else {
            InputEvent::MouseUp {
                position,
                button: MouseButton::Left,
                clicks: 1,
            }
        };

        engine.dispatch(event, state);
    }
}

/// Draws frames and delivers what they queue, until the chooser has settled.
///
/// # Arguments
///
/// * `engine` - The application.
/// * `state` - The application state.
/// * `backend` - The window to draw into.
fn settle(engine: &mut Engine<PathBuf>, state: &mut PathBuf, backend: &mut Sdl2Backend) {
    for _ in 0..3 {
        engine.widgets().draw_loop(backend);
        engine.run_idle(state);
    }
}

/// Opens the chooser on a temporary folder of fictional files, selects `main.rs`, draws one
/// frame, and saves it.  The Folder field shows a fictional path instead of the temporary one.
///
/// # Arguments
///
/// * `engine` - The application, built.
/// * `settings` - The window to draw into.
/// * `path` - Where to save the PNG.
///
/// # Returns
///
/// Nothing on success.
///
/// # Errors
///
/// Returns the backend's error if the window cannot be created or the image cannot be saved.
fn save_screenshot(
    mut engine: Engine<PathBuf>,
    settings: &WindowSettings,
    path: &str,
) -> Result<(), pushrod::error::Error> {
    let sample = std::env::temp_dir().join(format!("pushrod-file-chooser-{}", std::process::id()));
    let _ = std::fs::create_dir_all(sample.join("src"));

    for file in ["main.rs", "lib.rs", "build.rs", "README.md"] {
        let _ = std::fs::write(sample.join(file), "fictional");
    }

    let mut state = sample.clone();
    let mut backend = Sdl2Backend::new(settings)?;

    engine.widgets().draw_loop(&mut backend);
    click(&mut engine, &mut state, OPEN_BUTTON);
    settle(&mut engine, &mut state, &mut backend);

    if let Some(chooser) = engine.widgets().top_modal() {
        let parts = engine
            .widgets()
            .get_as::<FileChooser>(chooser)
            .map(pushrod::composite::TypedParts::typed_parts);

        if let Some(parts) = parts {
            let row = engine
                .widgets()
                .get_as::<FileChooser>(chooser)
                .and_then(|c| c.entries().iter().position(|e| e.name == "main.rs"));

            if let (Some(row), Some(list)) =
                (row, engine.widgets().get_as_mut::<ListView>(parts.list))
            {
                list.select(row);
            }

            for (field, text) in [(parts.folder, SCREENSHOT_FOLDER), (parts.name, "main.rs")] {
                if let Some(field) = engine.widgets().get_as_mut::<TextField>(field) {
                    field.set_text(text);
                }
            }
        }
    }

    engine.widgets().invalidate_all();
    engine.widgets().draw_loop(&mut backend);

    let saved = backend.save_screenshot(path);
    let _ = std::fs::remove_dir_all(sample);

    saved
}

pub fn main() -> Result<(), pushrod::error::Error> {
    let settings = WindowSettings::new("pushrod: file chooser", size(WINDOW_W, WINDOW_H));
    // The state is the folder the choosers start in.
    let mut engine: Engine<PathBuf> = Engine::new(size(WINDOW_W, WINDOW_H), 30);

    engine.add_widget(
        Text::new("Each button opens a file chooser.")
            .at(20, 20)
            .size(600, 20),
    );

    let open = engine.add_widget(Button::new("Open...").at(20, 56).size(120, 24));
    let save = engine.add_widget(Button::new("Save...").at(160, 56).size(120, 24));
    let status = engine.add_widget(Text::new("No choice yet.").at(20, 452).size(600, 20));

    engine.on_click(open, move |start, ui| {
        open_chooser(ui, status, FileChooserMode::Open, &start.clone());
    });
    engine.on_click(save, move |start, ui| {
        open_chooser(ui, status, FileChooserMode::Save, &start.clone());
    });

    engine.on_event(|_start, ui, event| follow_new_folder(ui, event));

    let args: Vec<String> = std::env::args().collect();

    if let Some(index) = args.iter().position(|a| a == "--screenshot")
        && let Some(path) = args.get(index + 1)
    {
        return save_screenshot(engine, &settings, path);
    }

    pushrod_sdl2::run(engine, settings, PathBuf::from("."))?;
    Ok(())
}
