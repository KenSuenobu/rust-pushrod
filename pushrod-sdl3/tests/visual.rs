//! Golden-image rendering tests (issue #70): every widget, in every visual state, is painted with
//! SDL's software renderer, read back as pixels, and compared with a PNG in `tests/golden/`.
//!
//! * Widgets are drawn the way the engine draws them: `paint`, then `paint::state_overlay`.
//!   Composites (a scroll bar, a list) go through a `WidgetCache` and the SDL3 backend, so their
//!   parts are drawn too.
//! * The software renderer is for tests only, because it is deterministic; applications draw on
//!   the GPU.  The tests run on SDL's `dummy` video driver unless `SDL_VIDEODRIVER` is set, so CI
//!   can run them under Xvfb (`xvfb-run`) with `SDL_VIDEODRIVER=x11`.
//! * `PUSHROD_GOLDEN=1 cargo test -p pushrod-sdl3 --test visual` runs the comparison (plain
//!   `cargo test` skips it, because text antialiasing differs between platforms).
//! * `UPDATE_GOLDEN=1 cargo test -p pushrod-sdl3 --test visual` rewrites the goldens.
//! * A mismatch writes `<name>.actual.png`, `<name>.expected.png` and `<name>.diff.png` to
//!   `$PUSHROD_GOLDEN_DIFF_DIR` (default `target/golden-diff`); CI uploads that directory.
//! * The widgets are in `support/cases.rs`, which `pushrod-sdl3` draws too, and the comparison
//!   itself in `support/golden.rs`, shared with the contacts screens.
//!
//! The SDL checks share one test function because SDL's video subsystem is initialized once.

use pushrod::cache::WidgetCache;
use pushrod::paint;
use pushrod::widget::Widget;
use pushrod_sdl3::ImageCache;
use pushrod_sdl3::Sdl3Painter;
use pushrod_sdl3::font::FontCache;
use pushrod_sdl3::{Sdl3Backend, WindowSettings};
use sdl3::pixels::Color;
use sdl3::render::Canvas;
use sdl3::video::Window;
use support::cases::{SAME_LOOK, cases};
use support::golden::{Pixels, check_golden, load_png};

#[path = "support/mod.rs"]
mod canvas_support;
#[path = "../../pushrod-sdl2/tests/support/mod.rs"]
mod support;

/// The background every widget is painted over, so transparent widgets show up in the goldens.
const BACKDROP: Color = Color::RGBA(236, 236, 236, 255);

/// Paints one widget and its state overlay over the backdrop and reads its pixels.
///
/// # Arguments
///
/// * `canvas` - The software canvas, at least as large as the widget.
/// * `fonts` - The shared font cache.
/// * `images` - The shared image cache.
/// * `widget` - The widget to paint.
///
/// # Returns
///
/// The widget's pixels.
fn render(
    canvas: &mut Canvas<Window>,
    fonts: &mut FontCache,
    images: &mut ImageCache,
    widget: &dyn Widget,
) -> Pixels {
    let s = widget.get_size();

    canvas.set_clip_rect(None);
    canvas.set_draw_color(BACKDROP);
    canvas.clear();

    {
        let mut painter = Sdl3Painter::new(canvas, fonts).with_images(images);

        widget.paint(&mut painter);
        paint::state_overlay(&mut painter, widget);
    }

    let bytes = canvas_support::read_rgba(canvas, Some(sdl3::rect::Rect::new(0, 0, s.w, s.h)));

    Pixels {
        w: s.w,
        h: s.h,
        rgba: bytes,
    }
}

/// Draws a composite widget and its parts as an application would, with a `WidgetCache` and the
/// SDL3 backend in a window the widget's size.
///
/// # Arguments
///
/// * `widget` - The composite to draw.
/// * `child` - A widget to add inside it, if any.
/// * `caps_lock` - Whether to focus the child with Caps Lock on.
///
/// # Returns
///
/// The window's pixels.
fn render_composite(
    widget: Box<dyn Widget>,
    child: Option<Box<dyn Widget>>,
    caps_lock: bool,
) -> Pixels {
    let settings = WindowSettings::new("golden composite", widget.get_size());
    let mut backend = Sdl3Backend::new(&settings).unwrap();
    let mut cache = WidgetCache::new();
    let path = std::env::temp_dir().join(format!("pushrod-golden-{}.png", std::process::id()));

    let root = cache.add(widget);

    if let Some(child) = child {
        let id = cache.add_child(root, child);

        if caps_lock {
            cache.set_caps_lock(true);
            cache.set_focus(id);
        }
    }

    cache.draw_loop(&mut backend);
    backend.save_screenshot(path.to_str().unwrap()).unwrap();

    let pixels = load_png(&path).unwrap();

    std::fs::remove_file(&path).unwrap();

    pixels
}

#[test]
fn every_widget_and_state_matches_its_golden_image() {
    // Text antialiasing differs between platforms and SDL_ttf builds, so the comparison runs
    // where the goldens were made (the `golden` CI job) and wherever it is asked for.
    if std::env::var_os("PUSHROD_GOLDEN").is_none() && std::env::var_os("UPDATE_GOLDEN").is_none() {
        eprintln!("skipped: set PUSHROD_GOLDEN=1 to compare widgets with tests/golden");

        return;
    }

    if std::env::var_os("SDL_VIDEODRIVER").is_none() {
        // SAFETY: set before any other thread in this test binary reads the environment.
        unsafe { std::env::set_var("SDL_VIDEODRIVER", "dummy") };
    }

    // Composites are drawn by the `Sdl3Backend`; the software renderer keeps them deterministic.
    if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
        // SAFETY: as above.
        unsafe { std::env::set_var("SDL_RENDER_DRIVER", "software") };
    }

    let sdl = sdl3::init().unwrap();
    let mut canvas = canvas_support::software_canvas(&sdl, 240, 160);
    let mut fonts = FontCache::new();
    let mut images = ImageCache::new();
    let mut failures = Vec::new();
    let cases = cases();

    // Rendering is deterministic: the same widget twice gives the same pixels.
    let first = render(
        &mut canvas,
        &mut fonts,
        &mut images,
        cases[0].widget.as_ref(),
    );
    let again = render(
        &mut canvas,
        &mut fonts,
        &mut images,
        cases[0].widget.as_ref(),
    );

    assert_eq!(first, again);

    let mut rendered: Vec<(&str, Pixels)> = Vec::new();

    for case in cases {
        let pixels = if case.composite {
            render_composite(case.widget, case.child, case.caps_lock)
        } else {
            render(&mut canvas, &mut fonts, &mut images, case.widget.as_ref())
        };

        failures.extend(check_golden(case.name, &pixels));

        // A golden that looks like another can't catch a change to the look it is named after.
        if !SAME_LOOK.contains(&case.name)
            && let Some((other, _)) = rendered.iter().find(|(_, seen)| *seen == pixels)
        {
            failures.push(format!("{} looks the same as {other}", case.name));
        }

        rendered.push((case.name, pixels));
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
