//! The text field as the `SDL3` backend composes it (issue #426): the focus ring is solid, the
//! 1 px gap inside it shows what is behind the field, and the built-in font has the password
//! bullet.
//!
//! These read exact pixels of solid areas, so they run everywhere, unlike the golden images.

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::font::Font;
use pushrod::geometry::size;
use pushrod::widget::{VisualState, Widget};
use pushrod_sdl3::font::FontCache;
use pushrod_sdl3::{Sdl3Backend, WindowSettings};
use pushrod_widgets::prelude::*;
use support::golden::load_png;

#[allow(dead_code)] // Only `load_png` is used here.
#[path = "../../pushrod-sdl2/tests/support/mod.rs"]
mod support;

/// The gray of the panel behind the field, as red, green, and blue.
const PANEL: [u8; 3] = [236, 236, 236];

const BLACK: [u8; 3] = [0, 0, 0];

const WHITE: [u8; 3] = [255, 255, 255];

#[test]
fn focus_draws_a_solid_ring_with_a_gap_that_shows_the_parent() {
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

    let mut panel = Panel::new().size(106, 26);

    panel.set_color(Color::RGB(PANEL[0], PANEL[1], PANEL[2]));

    let mut backend = Sdl3Backend::new(&WindowSettings::new("text field", size(106, 26))).unwrap();
    let mut cache = WidgetCache::new();
    let root = cache.add(Box::new(panel));
    let field = cache.add_child(root, Box::new(TextField::new().size(106, 26)));
    let path = std::env::temp_dir().join(format!("pushrod-field-{}.png", std::process::id()));
    // The colors of the pixels from the left edge inwards, halfway down: ring, gap, border,
    // edit area.
    let mut left_edge = |cache: &mut WidgetCache| {
        cache.draw_loop(&mut backend);
        backend.save_screenshot(path.to_str().unwrap()).unwrap();

        let pixels = load_png(&path).unwrap();

        std::fs::remove_file(&path).unwrap();

        (0..4)
            .map(|x| {
                let at = ((13 * pixels.w + x) * 4) as usize;

                [pixels.rgba[at], pixels.rgba[at + 1], pixels.rgba[at + 2]]
            })
            .collect::<Vec<_>>()
    };

    assert_eq!(left_edge(&mut cache), [PANEL, PANEL, BLACK, WHITE]);

    cache
        .get_mut(field)
        .unwrap()
        .set_state(VisualState::FOCUSED);
    assert_eq!(left_edge(&mut cache), [BLACK, PANEL, BLACK, WHITE]);
}

#[test]
fn the_built_in_font_has_the_password_bullet() {
    let mut fonts = FontCache::new();

    assert!(fonts.has_glyph(&Font::default(), '\u{2022}').unwrap());
    assert!(!fonts.has_glyph(&Font::default(), '\u{4E00}').unwrap());
}
