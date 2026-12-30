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

//! Renders a page of the window to an image without opening a window, with SDL's software
//! renderer (the deterministic one the golden tests use).
//!
//! The golden-image test (`tests/tour.rs`) compares every page with the golden image of the
//! same page of the hand-written Showcase, so the two stay alike page by page.

use crate::app::{self, AppState, WINDOW_H, WINDOW_W};
use crate::pages::PAGES;
use pushrod::backend::Backend;
use pushrod::engine::Engine;
use pushrod::geometry::{Size, size};
use pushrod::input::InputEvent;
use pushrod::layout::LayoutDirection;
use pushrod_sdl2::{Sdl2Backend, WindowSettings};
use std::path::Path;

/// Turns a page name into a file name stem.
///
/// # Arguments
///
/// * `name` - The page's name.
///
/// # Returns
///
/// The stem, for example `"Row and column"` becomes `"row-and-column"`.
pub fn slug(name: &str) -> String {
    let mut out = String::new();

    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }

    out.trim_end_matches('-').to_string()
}

/// Chooses the drivers that make rendering deterministic and windowless, unless the
/// environment already chose, and leaves the 3D canvases on their placeholders.
pub fn prepare_sdl() {
    // SAFETY: called from the main thread before SDL starts, and nothing else reads these.
    unsafe {
        if std::env::var_os("SDL_VIDEODRIVER").is_none() {
            std::env::set_var("SDL_VIDEODRIVER", "dummy");
        }

        if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
            std::env::set_var("SDL_RENDER_DRIVER", "software");
        }

        // The 3D canvases show their placeholders, whatever the shell asked for.
        std::env::remove_var(crate::custom::GPU_VARIABLE);
    }
}

/// Renders one page of the window to an image file.
///
/// # Arguments
///
/// * `name` - The page's name.
/// * `direction` - The window's layout direction.
/// * `window` - The window's size, in pixels.
/// * `path` - Where to save the PNG; its folder is created when missing.
///
/// # Returns
///
/// `Ok` once the file is written.
///
/// # Errors
///
/// Returns a message when no page has that name, or the forms, the window, or the file fails.
pub fn render_page(
    name: &str,
    direction: LayoutDirection,
    window: Size,
    path: &Path,
) -> Result<(), String> {
    let mut engine: Engine<AppState> = Engine::new(window, 30);

    engine.set_layout_direction(direction);

    let mut state = app::build(&mut engine, None).map_err(|e| e.to_string())?;

    if state.find_page(name).is_none() {
        return Err(format!("no page named {name}"));
    }

    state.start_page = Some(name.to_string());

    let mut backend = Sdl2Backend::new(&WindowSettings::new("Chassis Showcase", window))
        .map_err(|e| e.to_string())?;

    // Without the run loop, nothing reports the display's scale; tell the engine as it would.
    engine.dispatch(InputEvent::ScaleChanged(backend.scale_factor()), &mut state);

    // The first idle pass opens the page; the frames after it lay it out.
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

/// Writes one image per page, at the window's starting size.
///
/// # Arguments
///
/// * `dir` - The directory to write `chassis-showcase-<page>.png` files to.
///
/// # Returns
///
/// The number of images written.
///
/// # Errors
///
/// Returns the first message when a page fails to render.
pub fn write_screenshots(dir: &Path) -> Result<usize, String> {
    prepare_sdl();

    for page in PAGES {
        render_page(
            page.name,
            LayoutDirection::FromLocale,
            size(WINDOW_W, WINDOW_H),
            &dir.join(format!("chassis-showcase-{}.png", slug(page.name))),
        )?;
    }

    Ok(PAGES.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_name_becomes_a_file_stem() {
        assert_eq!(slug("Row and Column"), "row-and-column");
        assert_eq!(slug("Right-to-left Layout"), "right-to-left-layout");
        assert_eq!(slug("  Text  "), "text");
    }
}
