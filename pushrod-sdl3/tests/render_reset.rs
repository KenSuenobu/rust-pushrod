//! Recovering from GPU resets (issue #452) with the `Sdl3Backend`: after a simulated
//! render-targets reset or device reset, the next frame looks exactly as before, a device reset
//! rebuilds the `Widget` textures, the frame, the glyph atlas and the images without leaking any,
//! and both resets reach the engine as input events.
//!
//! Runs on SDL's dummy video driver with the software renderer, so no display is needed.  The
//! checks share one test function because SDL's video subsystem is initialized once.

use pushrod::backend::Backend;
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::geometry::size;
use pushrod::input::InputEvent;
use pushrod::widget::Widget;
use pushrod_sdl3::{Sdl3Backend, WindowSettings};
use pushrod_widgets::prelude::*;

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

/// Draws a full frame and reads it back.
///
/// # Arguments
///
/// * `backend` - The backend to draw with.
/// * `cache` - The `Widget`s to draw.
///
/// # Returns
///
/// The frame's encoded PNG bytes.
fn frame(backend: &mut Sdl3Backend, cache: &mut WidgetCache) -> Vec<u8> {
    cache.draw_loop(backend);
    backend.present();

    let path = std::env::temp_dir().join(format!("pushrod-reset-{}.png", std::process::id()));

    backend.save_screenshot(path.to_str().unwrap()).unwrap();

    let bytes = std::fs::read(&path).unwrap();

    std::fs::remove_file(&path).unwrap();

    bytes
}

#[test]
fn gpu_resets_rebuild_every_resource_and_redraw_the_same_frame() {
    if std::env::var_os("SDL_VIDEODRIVER").is_none() {
        // SAFETY: set before any other thread in this test binary reads the environment.
        unsafe { std::env::set_var("SDL_VIDEODRIVER", "dummy") };
    }

    if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
        // SAFETY: as above.
        unsafe { std::env::set_var("SDL_RENDER_DRIVER", "software") };
    }

    let mut backend = Sdl3Backend::new(&WindowSettings::new("reset", size(200, 100))).unwrap();
    let mut cache = WidgetCache::new();
    let mut panel = Panel::new().size(200, 100);

    panel.set_color(Color::WHITE);

    let panel = cache.add(Box::new(panel));

    cache.add_child(
        panel,
        Box::new(Text::new("Jane Doe").at(4, 4).size(120, 24)),
    );
    cache.add_child(
        panel,
        Box::new(
            ImageWidget::new(asset("sample.png"))
                .at(130, 4)
                .size(48, 32),
        ),
    );

    let before = frame(&mut backend, &mut cache);
    let textures = backend.texture_count();
    let atlas_pages = backend.fonts().stats().atlas_pages;
    let glyphs = backend.fonts().stats().glyphs_rasterized;

    // The panel's and text's textures, the frame, an atlas page and the image at least.
    assert!(textures >= 5, "{textures} textures");
    assert!(backend.fonts().atlas_page_count() > 0);

    // A targets reset keeps every texture and repaints into them.
    backend.simulate_render_reset(false);
    assert!(
        backend
            .poll_events(None)
            .contains(&InputEvent::RenderTargetsReset)
    );
    assert_eq!(backend.texture_count(), textures);

    cache.repaint_all();
    assert_eq!(frame(&mut backend, &mut cache), before);
    assert_eq!(backend.texture_count(), textures);
    assert_eq!(backend.fonts().stats().atlas_pages, atlas_pages);

    // A device reset forgets every texture before the event is delivered...
    backend.simulate_render_reset(true);
    assert!(
        backend
            .poll_events(None)
            .contains(&InputEvent::RenderDeviceReset)
    );
    assert_eq!(backend.texture_count(), 0);
    assert_eq!(backend.fonts().atlas_page_count(), 0);

    // ...and the next frame rebuilds them all, no more than before, and looks the same.
    cache.repaint_all();
    assert_eq!(frame(&mut backend, &mut cache), before);
    assert_eq!(backend.texture_count(), textures);
    assert_eq!(
        backend.fonts().stats().atlas_pages,
        atlas_pages + backend.fonts().atlas_page_count()
    );
    assert_eq!(backend.fonts().stats().glyphs_rasterized, glyphs * 2);

    // Repeated resets never grow the number of textures.
    for _ in 0..3 {
        backend.simulate_render_reset(true);
        backend.poll_events(None);
        cache.repaint_all();
        frame(&mut backend, &mut cache);
    }

    assert_eq!(backend.texture_count(), textures);

    // A waiting poll, as the run loop makes, delivers a simulated reset without blocking first.
    backend.simulate_render_reset(false);

    let started = std::time::Instant::now();

    assert!(
        backend
            .poll_events(Some(std::time::Duration::from_secs(10)))
            .contains(&InputEvent::RenderTargetsReset)
    );
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}
