//! Widgets with a transparent color show their parent's background (issue #428).
//!
//! Each widget is drawn by the `Sdl2Backend` on a panel twice: with its default transparent
//! color, and with the panel's color set on it.  The two frames must match, so there is no box
//! behind the widget and antialiased edges are the ones drawing on that color gives.
//!
//! The software renderer is used by default, which takes the backend's straight-alpha path.  Set
//! `SDL_RENDER_DRIVER` (`opengl`, `metal`) to check the premultiplied path of a GPU renderer.

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::geometry::{point, size};
use pushrod::widget::{VisualState, Widget};
use pushrod_sdl2::{Sdl2Backend, WindowSettings};
use pushrod_widgets::prelude::*;
use sdl2::image::LoadSurface;
use sdl2::pixels::PixelFormatEnum;
use sdl2::surface::Surface;

/// The mockups' gray.
const GRAY: Color = Color::RGB(236, 236, 236);

/// Draws `widget` on a panel of color `parent` and reads the frame.
///
/// # Arguments
///
/// * `backend` - The backend to draw with.
/// * `parent` - The panel's color.
/// * `widget` - The widget, added at the panel's top-left corner.
///
/// # Returns
///
/// The panel's pixels, three bytes (red, green, blue) each.
fn frame(backend: &mut Sdl2Backend, parent: Color, widget: Box<dyn Widget>) -> Vec<u8> {
    let area = widget.get_size();
    let mut panel = Panel::new().size(area.w, area.h);
    let mut cache = WidgetCache::new();

    panel.set_color(parent);

    let panel = cache.add(Box::new(panel));

    cache.add_child(panel, widget);
    cache.draw_loop(backend);

    let path = std::env::temp_dir().join(format!("pushrod-alpha-{}.png", std::process::id()));

    backend.save_screenshot(path.to_str().unwrap()).unwrap();

    let surface = Surface::from_file(&path)
        .unwrap()
        .convert_format(PixelFormatEnum::RGB24)
        .unwrap();
    let scale = surface.width() / backend_width();
    let (w, h) = ((area.w * scale) as usize, (area.h * scale) as usize);
    let pitch = surface.pitch() as usize;
    let pixels = surface.with_lock(|bytes| {
        (0..h)
            .flat_map(|y| bytes[y * pitch..y * pitch + w * 3].to_vec())
            .collect()
    });

    std::fs::remove_file(&path).unwrap();

    pixels
}

/// The test window's width in logical pixels.
///
/// # Returns
///
/// The width.
fn backend_width() -> u32 {
    200
}

/// Builds a widget with a color and a visual state.
///
/// # Arguments
///
/// * `widget` - The widget.
/// * `color` - Its background color, or `None` for its default.
/// * `state` - Visual state flags to add.
///
/// # Returns
///
/// The boxed widget.
fn built(
    mut widget: impl Widget + 'static,
    color: Option<Color>,
    state: VisualState,
) -> Box<dyn Widget> {
    if let Some(color) = color {
        widget.set_color(color);
    }

    widget.set_state(widget.state() | state);

    Box::new(widget)
}

/// Returns the largest difference between two frames of equal size.
///
/// # Arguments
///
/// * `a` - One frame.
/// * `b` - The other.
///
/// # Returns
///
/// The largest channel difference.
fn largest_difference(a: &[u8], b: &[u8]) -> u8 {
    assert_eq!(a.len(), b.len());

    a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap()
}

/// One widget to compare, built with a given color.
type Build = Box<dyn Fn(Option<Color>) -> Box<dyn Widget>>;

#[test]
fn transparent_widgets_show_their_parent() {
    if std::env::var_os("SDL_VIDEODRIVER").is_none() {
        // SAFETY: set before any other thread in this test binary reads the environment.
        unsafe { std::env::set_var("SDL_VIDEODRIVER", "dummy") };
    }

    if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
        // SAFETY: as above.
        unsafe { std::env::set_var("SDL_RENDER_DRIVER", "software") };
    }

    let settings = WindowSettings::new("transparency", size(backend_width(), 40));
    let mut backend = Sdl2Backend::new(&settings).unwrap();
    let plain = VisualState::empty();
    let cases: Vec<(&str, Build)> = vec![
        (
            "text",
            Box::new(move |c| built(Text::new("Name: agjy"), c, plain)),
        ),
        (
            "check box",
            Box::new(move |c| built(CheckBox::new("Remember me"), c, plain)),
        ),
        (
            "radio button",
            Box::new(move |c| built(RadioButton::new("Choice"), c, plain)),
        ),
        (
            "focused check box",
            Box::new(|c| built(CheckBox::new("Remember me"), c, VisualState::FOCUSED)),
        ),
    ];

    for (name, build) in &cases {
        for parent in [GRAY, Color::WHITE, Color::RGB(40, 60, 90)] {
            let transparent = frame(&mut backend, parent, build(None));
            let opaque = frame(&mut backend, parent, build(Some(parent)));
            let difference = largest_difference(&transparent, &opaque);

            assert!(difference <= 3, "{name} on {parent:?}: off by {difference}");
        }
    }

    // A widget with an opaque color still draws it.
    let red = frame(
        &mut backend,
        GRAY,
        built(Text::new("x"), Some(Color::RED), plain),
    );

    assert_eq!(&red[red.len() - 3..], [255, 0, 0]);

    // A disabled widget is washed out where it drew something, not across its whole bounds.
    let disabled = frame(
        &mut backend,
        GRAY,
        built(CheckBox::new("Off"), None, VisualState::DISABLED),
    );

    assert!(
        disabled[disabled.len() - 30..].iter().all(|v| *v == GRAY.r),
        "the empty part of a disabled widget shows the parent"
    );

    // A widget that turns opaque after being transparent is drawn opaque, in the same texture.
    let mut cache = WidgetCache::new();
    let mut text = Text::new("");

    text.set_origin(point(0, 0));

    let id = cache.add(Box::new(text));

    cache.draw_loop(&mut backend);
    cache.get_mut(id).unwrap().set_color(Color::RED);
    cache.get_mut(id).unwrap().set_invalidated(true);
    assert!(cache.draw_loop(&mut backend));
}
