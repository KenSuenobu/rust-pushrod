//! Renders the window to an image without opening it, with SDL's software renderer (the
//! deterministic one the golden tests use).  `chassis-example-temperature --screenshot <file>`
//! writes the same image.

use crate::{build, window_size};
use pushrod::backend::Backend;
use pushrod::engine::Engine;
use pushrod::input::InputEvent;
use pushrod_sdl2::{Sdl2Backend, WindowSettings};
use std::path::Path;

/// Chooses the drivers that make rendering deterministic and windowless, unless the
/// environment already chose.
pub fn prepare_sdl() {
    // SAFETY: called from the main thread before SDL starts, and nothing else reads these.
    unsafe {
        if std::env::var_os("SDL_VIDEODRIVER").is_none() {
            std::env::set_var("SDL_VIDEODRIVER", "dummy");
        }

        if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
            std::env::set_var("SDL_RENDER_DRIVER", "software");
        }
    }
}

/// Renders the window, as it opens, to a PNG file.
///
/// # Arguments
///
/// * `path` - Where to save the PNG; its folder is created when missing.
///
/// # Returns
///
/// `Ok` once the file is written.
///
/// # Errors
///
/// Returns a message when the form, the renderer, or the file fails.
pub fn render(path: &Path) -> Result<(), String> {
    let mut engine: Engine<crate::AppState> = Engine::new(window_size(), 30);
    let mut state = build(&mut engine).map_err(|e| e.to_string())?;
    let mut backend = Sdl2Backend::new(&WindowSettings::new("Temperature", window_size()))
        .map_err(|e| e.to_string())?;

    // Without the run loop, nothing reports the display's scale; tell the engine as it would.
    engine.dispatch(InputEvent::ScaleChanged(backend.scale_factor()), &mut state);
    engine.run_idle(&mut state);

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
    }

    engine.widgets().invalidate_all();
    engine.widgets().draw_loop(&mut backend);

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }

    let path = path
        .to_str()
        .ok_or_else(|| format!("{} is not valid text", path.display()))?;

    backend.save_screenshot(path).map_err(|e| e.to_string())
}
