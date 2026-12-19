//! The default button as the `SDL3` backend composes it (issue #425): the 1 px gap between the
//! ring and the face shows what is behind the button, and pressing inverts the face only.
//!
//! These read exact pixels of solid areas, so they run everywhere, unlike the golden images.

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::geometry::size;
use pushrod::widget::{Behavior, VisualState, Widget};
use pushrod_sdl3::{Sdl3Backend, WindowSettings};
use pushrod_widgets::prelude::*;
use support::golden::load_png;

#[allow(dead_code)] // Only `load_png` is used here.
#[path = "../../pushrod-sdl2/tests/support/mod.rs"]
mod support;

/// The gray of the panel behind the button, as red, green, and blue.
const PANEL: [u8; 3] = [236, 236, 236];

const BLACK: [u8; 3] = [0, 0, 0];

const WHITE: [u8; 3] = [255, 255, 255];

#[test]
fn the_gap_shows_the_parent_and_pressing_inverts_the_face_only() {
    // SAFETY: set before this test starts SDL; it is the only test in this binary.
    unsafe {
        if std::env::var_os("SDL_VIDEODRIVER").is_none() {
            std::env::set_var("SDL_VIDEODRIVER", "dummy");
        }

        if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
            std::env::set_var("SDL_RENDER_DRIVER", "software");
        }
    }

    let mut panel = Panel::new().size(106, 34);

    panel.set_color(Color::RGB(PANEL[0], PANEL[1], PANEL[2]));

    let mut backend =
        Sdl3Backend::new(&WindowSettings::new("default button", size(106, 34))).unwrap();
    let mut cache = WidgetCache::new();
    let root = cache.add(Box::new(panel));
    let button = cache.add_child(
        root,
        Box::new(Button::new("").default_action().size(106, 34)),
    );
    let path = std::env::temp_dir().join(format!("pushrod-default-{}.png", std::process::id()));
    // The colors of the pixels from the left edge inwards, halfway down: ring, ring, gap, face
    // border, face.
    let mut left_edge = |cache: &mut WidgetCache| {
        cache.draw_loop(&mut backend);
        backend.save_screenshot(path.to_str().unwrap()).unwrap();

        let pixels = load_png(&path).unwrap();

        std::fs::remove_file(&path).unwrap();

        (0..5)
            .map(|x| {
                let at = ((17 * pixels.w + x) * 4) as usize;

                [pixels.rgba[at], pixels.rgba[at + 1], pixels.rgba[at + 2]]
            })
            .collect::<Vec<_>>()
    };

    assert_eq!(left_edge(&mut cache), [BLACK, BLACK, PANEL, BLACK, WHITE]);

    cache
        .get_mut(button)
        .unwrap()
        .set_state(VisualState::PRESSED);
    assert_eq!(left_edge(&mut cache), [BLACK, BLACK, PANEL, BLACK, BLACK]);

    // Without the default flag the same texture is opaque again: one border, then the face.
    let widget = cache.get_mut(button).unwrap();

    widget.set_state(VisualState::empty());
    widget.set_behavior(Behavior::empty());
    assert_eq!(left_edge(&mut cache), [BLACK, WHITE, WHITE, WHITE, WHITE]);
}
