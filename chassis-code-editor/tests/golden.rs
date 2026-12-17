//! Golden-image tests for the code editor's mockup states (issue #150).
//!
//! Each state is drawn by the `SDL2` backend (the software renderer, which is deterministic)
//! and compared with a PNG in `tests/golden`:
//!
//! * `PUSHROD_GOLDEN=1 cargo test -p chassis-code-editor --test golden` runs the comparison.  A
//!   plain `cargo test` skips it, because text antialiasing differs between platforms; the
//!   `golden` CI job runs it.
//! * `UPDATE_GOLDEN=1 cargo test -p chassis-code-editor --test golden` rewrites the goldens.
//! * A mismatch writes `<name>.actual.png`, `<name>.expected.png` and `<name>.diff.png` to
//!   `$PUSHROD_GOLDEN_DIFF_DIR` (default `target/golden-diff`); CI uploads that directory.
//!
//! The states share one test function because SDL's video subsystem is initialized once.

#![cfg(feature = "view")]

use std::path::{Path, PathBuf};

use chassis_code_editor::{CodeEditor, RUST, Selection, register_monospace};
use pushrod::backend::Backend;
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::input::InputEvent;
use pushrod_sdl2::sdl2::image::{LoadSurface, SaveSurface};
use pushrod_sdl2::sdl2::pixels::PixelFormatEnum;
use pushrod_sdl2::sdl2::surface::Surface;
use pushrod_sdl2::{Sdl2Backend, WindowSettings};

/// The window's width, in pixels.
const WINDOW_W: u32 = 620;

/// The window's height, in pixels.
const WINDOW_H: u32 = 300;

/// The most a color channel may differ from the golden and still count as the same pixel.
const CHANNEL_TOLERANCE: u8 = 3;

/// The share of pixels (in parts per 10,000) that may differ by more than the tolerance.
const MAX_BAD_PER_10K: usize = 20;

/// The number of lines in the large file.
const LARGE_LINES: usize = 5_000;

/// An image as tightly packed RGBA bytes.
struct Pixels {
    /// Width in pixels.
    w: u32,
    /// Height in pixels.
    h: u32,
    /// `w * h * 4` bytes.
    rgba: Vec<u8>,
}

/// Reads a PNG.
///
/// # Arguments
///
/// * `path` - The file.
///
/// # Returns
///
/// The image, or `None` if the file is missing or cannot be decoded.
fn load_png(path: &Path) -> Option<Pixels> {
    let surface = Surface::from_file(path)
        .ok()?
        .convert_format(PixelFormatEnum::ABGR8888)
        .ok()?;
    let (w, h, pitch) = (surface.width(), surface.height(), surface.pitch() as usize);
    let data = surface.without_lock()?;
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);

    for row in 0..h as usize {
        rgba.extend_from_slice(&data[row * pitch..row * pitch + (w * 4) as usize]);
    }

    Some(Pixels { w, h, rgba })
}

/// Writes an image as a PNG, creating parent directories.
///
/// # Arguments
///
/// * `pixels` - The image.
/// * `path` - Where to write it.
fn save_png(pixels: &Pixels, path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();

    let mut bytes = pixels.rgba.clone();

    Surface::from_data(
        &mut bytes,
        pixels.w,
        pixels.h,
        pixels.w * 4,
        PixelFormatEnum::ABGR8888,
    )
    .unwrap()
    .save(path)
    .unwrap();
}

/// Counts the pixels that differ by more than the tolerance.
///
/// # Arguments
///
/// * `actual` - What was drawn.
/// * `golden` - What was expected, the same size as `actual`.
///
/// # Returns
///
/// The number of bad pixels.
fn bad_pixels(actual: &Pixels, golden: &Pixels) -> usize {
    actual
        .rgba
        .chunks(4)
        .zip(golden.rgba.chunks(4))
        .filter(|(a, g)| {
            a.iter()
                .zip(g.iter())
                .any(|(a, g)| a.abs_diff(*g) > CHANNEL_TOLERANCE)
        })
        .count()
}

/// Where diff images are written when a golden does not match.
///
/// # Returns
///
/// `$PUSHROD_GOLDEN_DIFF_DIR`, or `target/golden-diff` in the workspace.
fn diff_dir() -> PathBuf {
    std::env::var_os("PUSHROD_GOLDEN_DIFF_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/golden-diff"))
}

/// Checks a drawn state against its golden, or rewrites the golden when `UPDATE_GOLDEN` is set.
///
/// # Arguments
///
/// * `name` - The golden's name, without extension.
/// * `shot` - The PNG the backend saved.
///
/// # Returns
///
/// `None` if it matches (or was updated), otherwise a message saying what is wrong.
fn check_golden(name: &str, shot: &Path) -> Option<String> {
    let actual = load_png(shot).expect("the screenshot was saved");
    let golden_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(format!("{name}.png"));

    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        save_png(&actual, &golden_path);

        return None;
    }

    let dir = diff_dir();
    let Some(golden) = load_png(&golden_path) else {
        save_png(&actual, &dir.join(format!("{name}.actual.png")));

        return Some(format!(
            "{name}: no golden at {} (run with UPDATE_GOLDEN=1)",
            golden_path.display()
        ));
    };

    if (actual.w, actual.h) == (golden.w, golden.h) {
        let bad = bad_pixels(&actual, &golden);

        if bad <= actual.rgba.len() / 4 * MAX_BAD_PER_10K / 10_000 {
            return None;
        }

        let rgba = actual
            .rgba
            .chunks(4)
            .zip(golden.rgba.chunks(4))
            .flat_map(|(a, g)| {
                if a.iter()
                    .zip(g.iter())
                    .any(|(a, g)| a.abs_diff(*g) > CHANNEL_TOLERANCE)
                {
                    [255, 0, 0, 255]
                } else {
                    [a[0] / 4 + 190, a[1] / 4 + 190, a[2] / 4 + 190, 255]
                }
            })
            .collect();

        save_png(
            &Pixels {
                w: actual.w,
                h: actual.h,
                rgba,
            },
            &dir.join(format!("{name}.diff.png")),
        );
        save_png(&actual, &dir.join(format!("{name}.actual.png")));
        save_png(&golden, &dir.join(format!("{name}.expected.png")));

        return Some(format!(
            "{name}: {bad} pixels differ from the golden (diffs in {})",
            dir.display()
        ));
    }

    save_png(&actual, &dir.join(format!("{name}.actual.png")));

    Some(format!("{name}: the size differs from the golden"))
}

/// The handler the mockups show: generated code, then a body the user edits.
const HANDLER: &str = "// Generated by Chassis. Edit inside the function body only.\n\
fn on_save_clicked(state: &mut AppState, ui: &mut Ui) {\n    \
    let name = ui.text(ids::NAME_FIELD);\n    \
    if name.is_empty() {\n        \
        ui.alert(\"Please enter a name.\");\n        \
        return;\n    \
    }\n    \
    state.retries = 0;\n    \
    state.save(name);\n\
}";

/// The large file of the mockup (`docs/mockups/11.2-1.png`): numbered rows.
///
/// # Returns
///
/// The text, `LARGE_LINES` lines long.
fn large_text() -> String {
    (1..=LARGE_LINES)
        .map(|n| format!("    let row_{n} = table.row({n});"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// One state to draw: a name, its text, and how to set the editor up.
struct State {
    /// The golden's name.
    name: &'static str,
    /// The editor's text.
    text: String,
    /// Whether the text is highlighted as Rust.
    highlight: bool,
    /// Sets up the editor (selection, scroll, find bar, guards).
    setup: fn(&mut CodeEditor),
}

/// Every mockup state: the file names are the golden images in `tests/golden`.
///
/// # Returns
///
/// The states.
fn states() -> Vec<State> {
    vec![
        State {
            name: "editor-plain",
            text: HANDLER.into(),
            highlight: false,
            setup: |_| {},
        },
        State {
            name: "editor-highlighted",
            text: HANDLER.into(),
            highlight: true,
            setup: |editor| editor.set_caret(HANDLER.find("let name").unwrap() + 4),
        },
        State {
            name: "editor-large-file-scrolled",
            text: large_text(),
            highlight: true,
            setup: |editor| {
                let caret = editor.editor().document().line_start(4_099) + 4;

                editor.set_selection(Selection::caret_at(caret));
                editor.scroll_to_line(4_095);
            },
        },
        State {
            name: "editor-selection",
            text: HANDLER.into(),
            highlight: true,
            setup: |editor| {
                let start = HANDLER.find("name.is_empty").unwrap();

                editor.set_selection(Selection::new(start, start + "name.is_empty()".len()));
            },
        },
        State {
            name: "editor-find",
            text: HANDLER.into(),
            highlight: true,
            setup: |editor| {
                editor.open_find();
                editor.set_find_text("state");
            },
        },
        State {
            name: "editor-guarded",
            text: HANDLER.into(),
            highlight: true,
            setup: |editor| {
                let end = HANDLER.find('{').unwrap() + 1;

                editor.add_guarded_range(0..end);
                editor.set_caret(HANDLER.find("let name").unwrap() + 4);
            },
        },
    ]
}

/// Draws one state and returns the path of the saved screenshot.
///
/// # Arguments
///
/// * `backend` - The window's backend.
/// * `state` - The state to draw.
///
/// # Returns
///
/// The PNG's path in the temporary directory.
fn draw(backend: &mut Sdl2Backend, state: &State) -> PathBuf {
    let window = size(WINDOW_W, WINDOW_H);
    let mut engine: Engine = Engine::new(window, 30);

    register_monospace(engine.fonts());

    let mut editor = CodeEditor::from_text(&state.text)
        .tab_width(4)
        .at(20, 20)
        .size(WINDOW_W - 40, WINDOW_H - 40);

    if state.highlight {
        editor = editor.language(RUST);
    }

    let id = engine.add_widget(editor);

    engine.widgets().set_focus(id);
    backend.set_fonts(engine.fonts().clone());
    engine.dispatch(InputEvent::ScaleChanged(1.0), &mut ());

    if let Some(widget) = engine.widgets().get_as_mut::<CodeEditor>(id) {
        (state.setup)(widget);
    }

    for _ in 0..3 {
        engine.widgets().draw_loop(backend);
        engine.run_idle(&mut ());
    }

    engine.widgets().invalidate_all();
    engine.widgets().draw_loop(backend);

    let path = std::env::temp_dir().join(format!(
        "chassis-editor-{}-{}.png",
        state.name,
        std::process::id()
    ));

    backend.save_screenshot(path.to_str().unwrap()).unwrap();
    path
}

#[test]
fn every_mockup_state_matches_its_golden_image() {
    // Text antialiasing differs between platforms and SDL_ttf builds, so the comparison runs
    // where the goldens were made (the `golden` CI job) and wherever it is asked for.
    if std::env::var_os("PUSHROD_GOLDEN").is_none() && std::env::var_os("UPDATE_GOLDEN").is_none() {
        eprintln!("skipped: set PUSHROD_GOLDEN=1 to compare the editor with tests/golden");

        return;
    }

    // SAFETY: set before this test starts SDL; no other test in this binary reads or writes the
    // environment.
    unsafe {
        if std::env::var_os("SDL_VIDEODRIVER").is_none() {
            std::env::set_var("SDL_VIDEODRIVER", "dummy");
        }

        if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
            std::env::set_var("SDL_RENDER_DRIVER", "software");
        }
    }

    let mut backend = Sdl2Backend::new(&WindowSettings::new(
        "Code editor",
        size(WINDOW_W, WINDOW_H),
    ))
    .unwrap();
    let mut failures = Vec::new();

    for state in states() {
        let shot = draw(&mut backend, &state);
        let result = check_golden(state.name, &shot);

        std::fs::remove_file(&shot).unwrap();
        failures.extend(result);
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
