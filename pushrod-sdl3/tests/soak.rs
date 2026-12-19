//! Texture lifetime soak test (issue #454): thousands of frames of adding and removing
//! `Widget`s and dialogs, resizing `Widget`s and the window, changing fonts and scale factors,
//! opening and closing menus and popovers, and GPU resets.  Afterward the backend holds exactly
//! as many textures as before, and the texture ledger agrees with it all along, so no texture
//! was leaked (created and never destroyed) or freed by anything but its holder.
//!
//! Runs on SDL's dummy video driver with the software renderer, so no display is needed (CI
//! also runs it under Xvfb, and under AddressSanitizer).  `PUSHROD_SOAK_ITERATIONS` sets the
//! number of iterations; the default is 5,000.  The checks share one test function because
//! SDL's video subsystem is initialized once, and the ledger counts every backend in the process.

use pushrod::backend::Backend;
use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::font::{BUILT_IN_FAMILY, Font};
use pushrod::geometry::{Size, size};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::Popover;
use pushrod_sdl3::ledger::textures_alive;
use pushrod_sdl3::{Sdl3Backend, WindowSettings};
use pushrod_widgets::menu::{Menu, MenuItem};
use pushrod_widgets::prelude::*;

/// The window's size at the start and the end of the test.
const WINDOW: Size = Size { w: 320, h: 200 };

/// How many iterations run unless `PUSHROD_SOAK_ITERATIONS` says otherwise.
const DEFAULT_ITERATIONS: usize = 5_000;

/// The scale factors the test cycles through; it ends on the first.
const SCALES: [f32; 3] = [1.0, 1.5, 2.0];

/// The window sizes the test cycles through; it ends on the first.
const WINDOW_SIZES: [Size; 3] = [WINDOW, Size { w: 400, h: 260 }, Size { w: 240, h: 160 }];

/// Path to a sample image shipped with the examples.
///
/// # Arguments
///
/// * `name` - The file name.
///
/// # Returns
///
/// The full path.
fn asset(name: &str) -> String {
    format!(
        "{}/../pushrod-sdl2/examples/assets/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

/// The number of iterations to run.
///
/// # Returns
///
/// `PUSHROD_SOAK_ITERATIONS` if it is set to a number, or [`DEFAULT_ITERATIONS`].
fn iterations() -> usize {
    std::env::var("PUSHROD_SOAK_ITERATIONS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(DEFAULT_ITERATIONS)
}

/// The font for an iteration: the built-in family at one of several sizes and styles.
///
/// # Arguments
///
/// * `i` - The iteration.
///
/// # Returns
///
/// The font.
fn font_for(i: usize) -> Font {
    let styles = [FontStyle::NORMAL, FontStyle::BOLD, FontStyle::ITALIC];

    Font::new(
        BUILT_IN_FAMILY,
        10 + (i % 7) as u16 * 2,
        styles[i % styles.len()],
    )
}

/// Draws a frame, as one turn of the run loop does after its events, without presenting it:
/// the dummy driver simulates vsync with a sleep in every present, so the test presents once per
/// iteration instead (see [`present`]).
///
/// # Arguments
///
/// * `backend` - The backend to draw with.
/// * `cache` - The `Widget`s to draw.
fn frame(backend: &mut Sdl3Backend, cache: &mut WidgetCache) {
    cache.draw_loop(backend);
}

/// Draws a frame and presents it.
///
/// # Arguments
///
/// * `backend` - The backend to draw with.
/// * `cache` - The `Widget`s to draw.
fn present(backend: &mut Sdl3Backend, cache: &mut WidgetCache) {
    cache.draw_loop(backend);
    backend.present();
}

/// Delivers whatever the backend has queued (a resize, a scale change or a GPU reset) and
/// repaints every `Widget`, as the engine does for those events.
///
/// # Arguments
///
/// * `backend` - The backend to poll.
/// * `cache` - The `Widget`s to repaint.
fn settle(backend: &mut Sdl3Backend, cache: &mut WidgetCache) {
    backend.poll_events(None);
    cache.repaint_all();
    present(backend, cache);
}

/// Checks that the ledger counts exactly the textures the backend holds: a texture created and
/// never destroyed would be counted by the ledger only.
///
/// # Arguments
///
/// * `backend` - The only backend in the process.
/// * `when` - Where the test is, for the failure message.
fn assert_no_leak(backend: &Sdl3Backend, when: &str) {
    let held = backend.live_textures().unwrap();

    assert_eq!(
        textures_alive(),
        held,
        "{when}: the ledger counts {} textures, the backend holds {held}",
        textures_alive()
    );
}

/// The `Widget`s that stay for the whole test.
struct Scene {
    /// The window's root panel.
    root: WidgetId,
    /// The control menus and popovers are opened from.
    anchor: WidgetId,
    /// A label whose font and size change.
    label: WidgetId,
    /// The label's font at the start.
    font: Font,
}

impl Scene {
    /// Adds the permanent `Widget`s: a panel with a button, a label and an image.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's `Widget`s.
    ///
    /// # Returns
    ///
    /// The scene.
    fn new(cache: &mut WidgetCache) -> Self {
        let mut panel = Panel::new().size(WINDOW.w, WINDOW.h);

        panel.set_color(Color::WHITE);

        let root = cache.add(Box::new(panel));
        let anchor = cache.add_child(root, Box::new(Button::new("Open").at(8, 8).size(80, 24)));
        let label = cache.add_child(
            root,
            Box::new(Text::new("Jane Doe").at(8, 40).size(160, 24)),
        );

        cache.add_child(
            root,
            Box::new(
                ImageWidget::new(asset("sample.png"))
                    .at(200, 8)
                    .size(48, 32),
            ),
        );

        let font = cache.get_as::<Text>(label).unwrap().get_font();

        Self {
            root,
            anchor,
            label,
            font,
        }
    }
}

/// Opens a modal dialog with a few controls, draws it over a blurred backdrop, and removes it.
///
/// # Arguments
///
/// * `backend` - The backend to draw with.
/// * `cache` - The window's `Widget`s.
/// * `i` - The iteration.
fn dialog(backend: &mut Sdl3Backend, cache: &mut WidgetCache, i: usize) {
    let dialog = cache.add(Box::new(Panel::new().at(40, 30).size(200, 120)));

    cache.add_child(
        dialog,
        Box::new(Text::new(format!("Order {i}")).at(8, 8).size(180, 24)),
    );
    cache.add_child(
        dialog,
        Box::new(Button::new("Close").at(8, 80).size(80, 24)),
    );
    cache.open_modal(dialog).unwrap();
    frame(backend, cache);
    cache.remove(dialog).unwrap();
    frame(backend, cache);
}

/// Opens a menu from the anchor, draws it, closes it and removes it.
///
/// # Arguments
///
/// * `backend` - The backend to draw with.
/// * `cache` - The window's `Widget`s.
/// * `scene` - The permanent `Widget`s.
fn menu(backend: &mut Sdl3Backend, cache: &mut WidgetCache, scene: &Scene) {
    let menu = cache.add_child(
        scene.root,
        Box::new(
            Menu::new("File")
                .item(MenuItem::new("Open"))
                .separator()
                .item(MenuItem::new("Save as...").shortcut_text("Ctrl+S")),
        ),
    );

    cache.open_popup(menu, scene.anchor).unwrap();
    frame(backend, cache);
    assert!(cache.close_popup(menu));
    frame(backend, cache);
    cache.remove(menu).unwrap();
    frame(backend, cache);
}

/// Opens a popover with a text field below the anchor, draws it, closes it and removes it.
///
/// # Arguments
///
/// * `backend` - The backend to draw with.
/// * `cache` - The window's `Widget`s.
/// * `scene` - The permanent `Widget`s.
/// * `modal` - Whether the popover is modal.
fn popover(backend: &mut Sdl3Backend, cache: &mut WidgetCache, scene: &Scene, modal: bool) {
    let popover = cache.add(Box::new(
        Popover::new(Box::new(TextField::new().at(8, 8).size(120, 24)))
            .anchor(scene.anchor)
            .modal(modal)
            .size(160, 80),
    ));

    Popover::open(cache, popover).unwrap();
    frame(backend, cache);
    assert!(Popover::close(cache, popover));
    frame(backend, cache);
    cache.remove(popover).unwrap();
    frame(backend, cache);
}

/// Changes the label's font and size, and adds and removes a few short-lived `Widget`s.
///
/// # Arguments
///
/// * `backend` - The backend to draw with.
/// * `cache` - The window's `Widget`s.
/// * `scene` - The permanent `Widget`s.
/// * `i` - The iteration.
fn churn(backend: &mut Sdl3Backend, cache: &mut WidgetCache, scene: &Scene, i: usize) {
    let label = cache.get_as_mut::<Text>(scene.label).unwrap();

    label.set_font(font_for(i));
    label.set_size(size(120 + (i % 5) as u32 * 20, 20 + (i % 3) as u32 * 6));

    let added: Vec<WidgetId> = (0..3)
        .map(|n| {
            cache.add_child(
                scene.root,
                Box::new(
                    Text::new(format!("Item {n}"))
                        .font(font_for(i + n))
                        .at(8 + n as i32 * 60, 80)
                        .size(56, 20),
                ),
            )
        })
        .collect();

    frame(backend, cache);

    for id in added {
        cache.remove(id).unwrap();
    }

    frame(backend, cache);
}

#[test]
fn textures_return_to_baseline_after_thousands_of_frames() {
    if std::env::var_os("SDL_VIDEODRIVER").is_none() {
        // SAFETY: set before any other thread in this test binary reads the environment.
        unsafe { std::env::set_var("SDL_VIDEODRIVER", "dummy") };
    }

    if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
        // SAFETY: as above.
        unsafe { std::env::set_var("SDL_RENDER_DRIVER", "software") };
    }

    assert_eq!(textures_alive(), 0, "no texture before the first backend");

    let mut backend = Sdl3Backend::new(&WindowSettings::new("soak", WINDOW)).unwrap();
    let mut cache = WidgetCache::new();
    let scene = Scene::new(&mut cache);

    // The baseline is taken just after a device reset, when the glyph atlas holds only the
    // glyphs on screen; the test ends the same way.
    present(&mut backend, &mut cache);
    backend.simulate_render_reset(true);
    settle(&mut backend, &mut cache);

    let baseline = backend.live_textures().unwrap();

    assert!(baseline >= 5, "{baseline} textures at the start");
    assert_no_leak(&backend, "baseline");

    for i in 0..iterations() {
        churn(&mut backend, &mut cache, &scene, i);

        match i % 4 {
            0 => dialog(&mut backend, &mut cache, i),
            1 => menu(&mut backend, &mut cache, &scene),
            2 => popover(&mut backend, &mut cache, &scene, i % 8 == 2),
            _ => {}
        }

        if i % 10 == 0 {
            backend.resize_window(WINDOW_SIZES[(i / 10) % WINDOW_SIZES.len()]);
            settle(&mut backend, &mut cache);
        }

        if i % 25 == 0 {
            backend.simulate_scale_factor(Some(SCALES[(i / 25) % SCALES.len()]));
            settle(&mut backend, &mut cache);
        }

        if i % 50 == 0 {
            backend.simulate_render_reset(i % 100 == 0);
            settle(&mut backend, &mut cache);
        }

        present(&mut backend, &mut cache);

        if i % 100 == 0 {
            assert_no_leak(&backend, &format!("iteration {i}"));
        }
    }

    // Back to the starting window, scale and label, then the same reset as for the baseline.
    let label = cache.get_as_mut::<Text>(scene.label).unwrap();

    label.set_font(scene.font.clone());
    label.set_size(size(160, 24));
    backend.resize_window(WINDOW);
    backend.simulate_scale_factor(Some(SCALES[0]));
    settle(&mut backend, &mut cache);
    backend.simulate_render_reset(true);
    settle(&mut backend, &mut cache);

    assert_eq!(backend.live_textures().unwrap(), baseline);
    assert_no_leak(&backend, "the end");

    // Dropping the backend frees every texture it still holds.
    drop(backend);
    assert_eq!(
        textures_alive(),
        0,
        "textures left after the backend was dropped"
    );
}
