// Tests for the bundled icon set (issue #622): every icon draws at every size, the list has a 1x
// and 2x image of each, the icons take the text color, and the license ships with the crate.

use pushrod::color::Color;
use pushrod::resource::icon;
use pushrod::resource::image_list::resolve;
use pushrod_icons::{NAMES, SIZES, image_list, install, render};

/// Counts the pixels of an image that are at least half covered.
fn inked(name: &str, pixels: u32) -> usize {
    render(name, pixels)
        .unwrap()
        .pixels()
        .chunks(4)
        .filter(|p| p[3] >= 128)
        .count()
}

#[test]
fn the_set_has_the_common_actions_and_arrows() {
    for name in [
        "new", "open", "save", "cut", "copy", "paste", "undo", "redo", "find", "settings", "add",
        "remove", "edit", "refresh", "info", "warning", "error", "help",
    ] {
        assert!(NAMES.contains(&name), "{name}");
    }
    for direction in ["up", "down", "left", "right"] {
        assert!(NAMES.contains(&format!("arrow-{direction}").as_str()));
    }
    assert_eq!(SIZES, [16, 24]);
}

#[test]
fn every_icon_draws_something_at_every_size_and_scale() {
    for name in NAMES {
        for size in SIZES {
            for pixels in [size, size * 2] {
                let image = render(name, pixels).unwrap();
                let ink = inked(name, pixels);

                assert_eq!((image.width(), image.height()), (pixels, pixels));
                // Line art: some pixels drawn, most left clear.
                assert!(ink > 0, "{name} at {pixels} is empty");
                assert!(
                    ink < (pixels * pixels / 2) as usize,
                    "{name} at {pixels} is mostly filled"
                );
                // A mask: every pixel white, only the alpha varies.
                assert!(image.pixels().chunks(4).all(|p| p[..3] == [255, 255, 255]));
            }
        }
    }
}

#[test]
fn every_icon_is_different() {
    let drawings: Vec<Vec<u8>> = NAMES
        .iter()
        .map(|name| render(name, 16).unwrap().into_pixels())
        .collect();

    for (i, a) in drawings.iter().enumerate() {
        for (j, b) in drawings.iter().enumerate().skip(i + 1) {
            assert_ne!(a, b, "{} and {} look the same", NAMES[i], NAMES[j]);
        }
    }
}

#[test]
fn turned_arrows_are_turned_copies() {
    let up = render("arrow-up", 16).unwrap();
    let right = render("arrow-right", 16).unwrap();

    // Turning clockwise about (7.5, 7.5) maps (x, y) to (15 - y, x).
    for y in 0..15 {
        for x in 0..15 {
            assert_eq!(up.pixel(x, y), right.pixel(14 - y, x), "({x}, {y})");
        }
    }
}

#[test]
fn an_unknown_name_draws_nothing() {
    assert!(render("not-an-icon", 16).is_none());
}

#[test]
fn the_list_has_every_icon_at_1x_and_2x() {
    for size in SIZES {
        let list = image_list(size);

        assert_eq!(list.name(), format!("pushrod-icons-{size}"));
        assert_eq!(list.size(), size);
        assert!(list.is_monochrome());
        assert_eq!(
            list.iter().map(|i| i.name()).collect::<Vec<_>>(),
            NAMES.to_vec()
        );
        assert!(list.iter().all(|i| i.image_2x().is_some()));
    }
}

#[test]
fn installed_icons_follow_the_text_color() {
    install(16);

    let dark_text = resolve(&icon("save"), Color::BLACK, 1.0).unwrap();
    let light_text = resolve(&icon("save"), Color::WHITE, 1.0).unwrap();
    let sharp = resolve(&icon("save"), Color::BLACK, 2.0).unwrap();

    assert_eq!(dark_text.size, 16);
    assert!(dark_text.monochrome);
    assert_ne!(dark_text.key, light_text.key);
    assert_ne!(dark_text.key, sharp.key);
}

#[test]
fn the_license_ships_with_the_crate() {
    let license = include_str!("../LICENSE");
    let manifest = include_str!("../Cargo.toml");

    assert!(license.contains("Apache License"));
    assert!(license.contains("Version 2.0"));
    assert!(manifest.contains("license.workspace = true"));
    assert!(manifest.contains("\"LICENSE\""));
}
