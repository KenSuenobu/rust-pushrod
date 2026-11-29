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

//! Renders the Chassis window to a PNG, with the mockup's sample project in the status bar, for
//! the documentation site.  Pass `--menu <index>` to show a menu open (0 is File),
//! `--no-inspector` to hide the inspector, as F4 does, `--code` to show the Code tab, as F12
//! does, and `--palette` to show the command palette open, as Ctrl+Shift+P does.
//!
//! ```text
//! cargo run -p chassis --example screenshot -- chassis-window.png
//! cargo run -p chassis --example screenshot -- chassis-edit-menu.png --menu 1
//! cargo run -p chassis --example screenshot -- chassis-no-inspector.png --no-inspector
//! cargo run -p chassis --example screenshot -- chassis-command-palette.png --palette
//! cargo run -p chassis --example screenshot -- chassis-code-tab.png --code
//! ```

use std::process::ExitCode;

use chassis::app::{self, OpenForm, Selection};
use chassis::editor_tabs;
use chassis::workspace;
use pushrod::backend::Backend;
use pushrod::engine::Engine;
use pushrod::input::InputEvent;
use pushrod_extra_widgets::command_palette::CommandPalette;
use pushrod_sdl2::{Sdl2Backend, WindowSettings};
use pushrod_widgets::menu::MenuBar;

/// Renders the window and saves it.
///
/// # Returns
///
/// Success, or failure with the error printed.
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.first() else {
        eprintln!(
            "usage: screenshot <file.png> [--menu <index>] [--no-inspector] [--code] [--palette]"
        );
        return ExitCode::FAILURE;
    };
    let menu = args
        .iter()
        .position(|a| a == "--menu")
        .and_then(|i| args.get(i + 1))
        .and_then(|i| i.parse::<usize>().ok());

    let hide_inspector = args.iter().any(|a| a == "--no-inspector");
    let palette = args.iter().any(|a| a == "--palette");
    let code = args.iter().any(|a| a == "--code");

    match render(path, menu, hide_inspector, code, palette) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// Renders the window, with a menu or the command palette open, the inspector hidden, or the
/// Code tab shown if asked, to a PNG.
///
/// # Arguments
///
/// * `path` - Where to save the PNG.
/// * `menu` - The menu to open, counting from File; `None` for none.
/// * `hide_inspector` - `true` to hide the inspector first, as F4 does.
/// * `code` - `true` to show the Code tab, as F12 does.
/// * `palette` - `true` to open the command palette, as Ctrl+Shift+P does.
///
/// # Returns
///
/// `Ok` once the file is written.
///
/// # Errors
///
/// A message if the window or the file fails.
fn render(
    path: &str,
    menu: Option<usize>,
    hide_inspector: bool,
    code: bool,
    palette: bool,
) -> Result<(), String> {
    // SAFETY: called from the main thread before SDL starts, and nothing else reads these.
    unsafe {
        if std::env::var_os("SDL_VIDEODRIVER").is_none() {
            std::env::set_var("SDL_VIDEODRIVER", "dummy");
        }

        if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
            std::env::set_var("SDL_RENDER_DRIVER", "software");
        }
    }

    let window = app::window_size();
    let mut engine = Engine::new(window, 30);
    let mut state = app::build(&mut engine);
    let mut backend =
        Sdl2Backend::new(&WindowSettings::new(app::TITLE, window)).map_err(|e| e.to_string())?;

    engine.dispatch(InputEvent::ScaleChanged(backend.scale_factor()), &mut state);

    // The mockup's sample project (fictional).
    app::set_resource_file(&mut state, &mut engine, Some("contacts.prsc"));
    app::set_open_form(
        &mut state,
        &mut engine,
        Some(OpenForm {
            name: "ContactDialog".to_string(),
            widgets: 9,
        }),
    );
    app::set_selection(
        &mut state,
        &mut engine,
        Some(Selection {
            name: "OkButton".to_string(),
            type_name: "Button".to_string(),
            x: 320,
            y: 230,
            width: 90,
            height: 28,
        }),
    );

    engine.run_idle(&mut state);

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
    }

    if hide_inspector {
        workspace::toggle_inspector(engine.widgets(), &state.ids.workspace);
    }

    if code {
        state.editor.switch();
        editor_tabs::show(engine.widgets(), &state.ids.editor_tabs, &state.editor);
        engine.run_idle(&mut state);
    }

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
    }

    if let Some(index) = menu {
        MenuBar::show_menu(engine.widgets(), state.ids.menu_bar, index)
            .map_err(|e| e.to_string())?;

        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
        }
    }

    if palette {
        let actions: Vec<_> = engine.actions().iter().cloned().collect();

        CommandPalette::open(engine.widgets(), state.ids.palette, &actions)
            .map_err(|e| e.to_string())?;
        engine.run_idle(&mut state);

        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
        }
    }

    engine.widgets().invalidate_all();
    engine.widgets().draw_loop(&mut backend);
    backend.save_screenshot(path).map_err(|e| e.to_string())
}
