//! Golden-image rendering tests (issue #70): every widget, in every visual state, is painted with
//! SDL's software renderer, read back as pixels, and compared with a PNG in `tests/golden/`.
//!
//! * Widgets are drawn the way the engine draws them: `paint`, then `paint::state_overlay`.
//!   Composites (a scroll bar, a list) go through a `WidgetCache` and the SDL2 backend, so their
//!   parts are drawn too.
//! * The software renderer is for tests only, because it is deterministic; applications draw on
//!   the GPU.  The tests run on SDL's `dummy` video driver unless `SDL_VIDEODRIVER` is set, so CI
//!   can run them under Xvfb (`xvfb-run`) with `SDL_VIDEODRIVER=x11`.
//! * `PUSHROD_GOLDEN=1 cargo test -p pushrod-sdl2 --test visual` runs the comparison (plain
//!   `cargo test` skips it, because text antialiasing differs between platforms).
//! * `UPDATE_GOLDEN=1 cargo test -p pushrod-sdl2 --test visual` rewrites the goldens.
//! * A mismatch writes `<name>.actual.png`, `<name>.expected.png` and `<name>.diff.png` to
//!   `$PUSHROD_GOLDEN_DIFF_DIR` (default `target/golden-diff`); CI uploads that directory.
//! * The comparison itself is in `support/golden.rs`, shared with the contacts screens.
//!
//! The SDL checks share one test function because SDL's video subsystem is initialized once.

use pushrod::cache::WidgetCache;
use pushrod::geometry::{Rect, point, size};
use pushrod::paint;
use pushrod::widget::{VisualState, Widget};
use pushrod_sdl2::ImageCache;
use pushrod_sdl2::Sdl2Painter;
use pushrod_sdl2::font::FontCache;
use pushrod_sdl2::{Sdl2Backend, WindowSettings};
use pushrod_widgets::prelude::*;
use sdl2::image::InitFlag;
use sdl2::pixels::{Color, PixelFormatEnum};
use sdl2::render::Canvas;
use sdl2::video::Window;
use support::golden::{Comparison, Pixels, check_golden, compare, diff_image, load_png};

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
        let mut painter = Sdl2Painter::new(canvas, fonts).with_images(images);

        widget.paint(&mut painter);
        paint::state_overlay(&mut painter, widget);
    }

    let bytes = canvas
        .read_pixels(
            Some(sdl2::rect::Rect::new(0, 0, s.w, s.h)),
            PixelFormatEnum::ABGR8888,
        )
        .unwrap();

    Pixels {
        w: s.w,
        h: s.h,
        rgba: bytes,
    }
}

/// Draws a composite widget and its parts as an application would, with a `WidgetCache` and the
/// SDL2 backend in a window the widget's size.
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
    let mut backend = Sdl2Backend::new(&settings).unwrap();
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

/// Goldens that are allowed to look like an earlier one.
const SAME_LOOK: [&str; 2] = [
    // Hover has no look of its own.
    "button-hovered",
    // A checked toggle button inverts, as a pressed button does.
    "button-toggled",
];

/// One widget in one state.
struct Case {
    /// The golden's name.
    name: &'static str,
    /// The widget, already sized and in its state.
    widget: Box<dyn Widget>,
    /// Whether the widget has parts, which only the cache draws.
    composite: bool,
    /// A child drawn inside the widget by the cache, for a widget that shows what is behind it.
    child: Option<Box<dyn Widget>>,
    /// Whether the child has the focus while Caps Lock is on.
    caps_lock: bool,
}

/// Builds a case with a widget in a visual state.
///
/// # Arguments
///
/// * `name` - The golden's name.
/// * `widget` - The widget.
/// * `state` - The visual state flags to add to the widget's own.
///
/// # Returns
///
/// The case.
fn case(name: &'static str, mut widget: impl Widget + 'static, state: VisualState) -> Case {
    widget.set_state(widget.state() | state);

    Case {
        name,
        widget: Box::new(widget),
        composite: false,
        child: None,
        caps_lock: false,
    }
}

/// Builds a case for a widget that shows what is behind it, so the cache draws it on a panel of
/// the mockups' gray.
///
/// # Arguments
///
/// * `name` - The golden's name.
/// * `widget` - The widget.
/// * `state` - The visual state flags to add to the widget's own.
///
/// # Returns
///
/// The case.
fn on_panel(name: &'static str, widget: impl Widget + 'static, state: VisualState) -> Case {
    let child = case(name, widget, state);
    let mut panel = Panel::new().size(child.widget.get_size().w, child.widget.get_size().h);

    panel.set_color(pushrod::color::Color::RGB(236, 236, 236));

    Case {
        composite: true,
        child: Some(child.widget),
        ..case(name, panel, VisualState::empty())
    }
}

/// Builds a case for a default button, whose transparent gap shows what is behind it.
///
/// # Arguments
///
/// * `name` - The golden's name.
/// * `state` - The visual state flags to add to the button's own.
///
/// # Returns
///
/// The case.
fn default_button(name: &'static str, state: VisualState) -> Case {
    // The face is 100 x 28; the ring and gap add 3 px on each side.
    on_panel(
        name,
        Button::new("OK").default_action().size(106, 34),
        state,
    )
}

/// Builds a case for a composite widget at rest.
///
/// # Arguments
///
/// * `name` - The golden's name.
/// * `widget` - The widget, whose parts are drawn too.
///
/// # Returns
///
/// The case.
fn composite(name: &'static str, widget: impl Widget + 'static) -> Case {
    Case {
        composite: true,
        ..case(name, widget, VisualState::empty())
    }
}

/// Every widget in every state that changes how it looks.
///
/// # Returns
///
/// The cases, in the order they are checked.
fn cases() -> Vec<Case> {
    let none = VisualState::empty();
    let sample = format!("{}/examples/assets/sample.png", env!("CARGO_MANIFEST_DIR"));
    let mut field = TextField::new().size(160, 26);

    field.set_text("Hello Pushrod");

    let toggled = || {
        let mut button = Button::new("OK").toggle().size(100, 28);

        button.set_checked(true);

        button
    };
    let mut list = ListView::new(VecModel::new(["Apples", "Bananas", "Cherries"])).size(140, 90);

    list.select(1);

    let mut table = TableView::new(VecTable::new([
        ["Apples", "12"],
        ["Bananas", "7"],
        ["Cherries", "30"],
    ]))
    .column(TableColumn::new("Fruit", 110))
    .column(TableColumn::new("Count", 60))
    .size(200, 110);

    table.select(1);

    let mut password = TextField::new().password().size(160, 26);

    password.set_text("sample");

    vec![
        case("button-normal", Button::new("OK").size(100, 28), none),
        case(
            "button-hovered",
            Button::new("OK").size(100, 28),
            VisualState::HOVERED,
        ),
        case(
            "button-pressed",
            Button::new("OK").size(100, 28),
            VisualState::PRESSED,
        ),
        case(
            "button-focused",
            Button::new("OK").size(100, 28),
            VisualState::FOCUSED,
        ),
        case(
            "button-disabled",
            Button::new("OK").size(100, 28),
            VisualState::DISABLED,
        ),
        default_button("button-default", none),
        default_button("button-default-focused", VisualState::FOCUSED),
        case("button-toggled", toggled(), none),
        case("button-toggled-focused", toggled(), VisualState::FOCUSED),
        case(
            "check-box-unchecked",
            CheckBox::new("Remember me").size(140, 24),
            none,
        ),
        case(
            "check-box-checked",
            CheckBox::new("Remember me").checked(true).size(140, 24),
            VisualState::CHECKED,
        ),
        case(
            "check-box-indeterminate",
            CheckBox::new("Remember me").indeterminate().size(140, 24),
            none,
        ),
        case(
            "check-box-focused",
            CheckBox::new("Remember me").size(140, 24),
            VisualState::FOCUSED,
        ),
        case(
            "check-box-disabled",
            CheckBox::new("Remember me").size(140, 24),
            VisualState::DISABLED,
        ),
        case(
            "radio-button-off",
            RadioButton::new("Small").size(120, 24),
            none,
        ),
        case(
            "radio-button-on",
            RadioButton::new("Small").checked(true).size(120, 24),
            VisualState::CHECKED,
        ),
        case(
            "radio-button-focused",
            RadioButton::new("Small").size(120, 24),
            VisualState::FOCUSED,
        ),
        case(
            "radio-button-disabled",
            RadioButton::new("Small").size(120, 24),
            VisualState::DISABLED,
        ),
        case(
            "slider-horizontal",
            Slider::new(0.0, 100.0).value(40.0).size(160, 28),
            none,
        ),
        case(
            "slider-horizontal-ticks",
            Slider::new(0.0, 100.0)
                .value(40.0)
                .ticks(25.0)
                .show_value(true)
                .size(160, 40),
            none,
        ),
        case(
            "slider-vertical",
            Slider::new(0.0, 100.0).value(70.0).vertical().size(28, 120),
            none,
        ),
        case(
            "slider-disabled",
            Slider::new(0.0, 100.0).value(40.0).size(160, 28),
            VisualState::DISABLED,
        ),
        case(
            "progress-empty",
            ProgressBar::new(100.0).value(0.0).size(160, 18),
            none,
        ),
        case(
            "progress-half",
            ProgressBar::new(100.0).value(50.0).size(160, 18),
            none,
        ),
        case(
            "progress-full",
            ProgressBar::new(100.0).value(100.0).size(160, 18),
            none,
        ),
        case(
            "progress-indeterminate",
            ProgressBar::indeterminate().size(160, 18),
            none,
        ),
        composite("scroll-bar-vertical", ScrollBar::vertical().size(16, 120)),
        composite(
            "scroll-bar-horizontal",
            ScrollBar::horizontal().size(160, 16),
        ),
        case("separator-horizontal", Separator::horizontal(140), none),
        case(
            "separator-etched",
            Separator::horizontal(140).etched(),
            none,
        ),
        case("separator-vertical", Separator::vertical(80), none),
        case("frame", Frame::new().size(120, 60), none),
        case("panel", Panel::new().size(120, 60), none),
        case("group-box", GroupBox::new("Options").size(160, 80), none),
        case(
            "boxed-label",
            BoxedLabel::new("Total: 42").size(120, 28),
            none,
        ),
        case("text", Text::new("Hello Pushrod").size(140, 24), none),
        case("glyph-button", GlyphButton::new('+').size(28, 28), none),
        case(
            "glyph-button-pressed",
            GlyphButton::new('+').size(28, 28),
            VisualState::PRESSED,
        ),
        on_panel("text-field", field, none),
        on_panel(
            "text-field-empty",
            TextField::new().placeholder("Name").size(160, 26),
            none,
        ),
        on_panel(
            "text-field-focused",
            TextField::new().placeholder("Name").size(160, 26),
            VisualState::FOCUSED,
        ),
        on_panel(
            "text-field-disabled",
            TextField::new().placeholder("Name").size(160, 26),
            VisualState::DISABLED,
        ),
        Case {
            caps_lock: true,
            ..on_panel("text-field-password-caps-lock", password, none)
        },
        composite("list-view", list),
        composite("table-view", table),
        composite(
            "tab-view",
            TabView::new()
                .with_page("General")
                .with_page("Colors")
                .with_page("Fonts")
                .size(220, 100),
        ),
        case("image", ImageWidget::new(sample).size(96, 64), none),
        case(
            "custom-paint",
            CustomPaint::new(point(0, 0), size(80, 40), |p, s, _| {
                p.fill_rect(
                    Rect::new(0, 0, s.w, s.h),
                    pushrod::color::Color::RGB(30, 120, 200),
                );
            }),
            none,
        ),
    ]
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

    // Composites are drawn by the `Sdl2Backend`; the software renderer keeps them deterministic.
    if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
        // SAFETY: as above.
        unsafe { std::env::set_var("SDL_RENDER_DRIVER", "software") };
    }

    let sdl = sdl2::init().unwrap();
    let _image = sdl2::image::init(InitFlag::PNG).unwrap();
    let window = sdl
        .video()
        .unwrap()
        .window("golden", 240, 160)
        .build()
        .unwrap();
    let mut canvas = window.into_canvas().software().build().unwrap();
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

/// Builds a solid image.
///
/// # Arguments
///
/// * `w` - Width.
/// * `h` - Height.
/// * `rgba` - The color of every pixel.
///
/// # Returns
///
/// The image.
fn solid(w: u32, h: u32, rgba: [u8; 4]) -> Pixels {
    Pixels {
        w,
        h,
        rgba: rgba.repeat((w * h) as usize),
    }
}

#[test]
fn identical_images_match() {
    let a = solid(10, 10, [10, 20, 30, 255]);

    assert_eq!(
        compare(&a, &a),
        Comparison {
            bad: 0,
            matches: true
        }
    );
}

#[test]
fn a_difference_within_the_tolerance_matches() {
    let a = solid(10, 10, [10, 20, 30, 255]);
    let b = solid(10, 10, [13, 17, 30, 255]);

    assert!(compare(&a, &b).matches);
}

#[test]
fn a_difference_beyond_the_tolerance_does_not_match() {
    let a = solid(10, 10, [10, 20, 30, 255]);
    let b = solid(10, 10, [10, 20, 40, 255]);
    let result = compare(&a, &b);

    assert_eq!(result.bad, 100);
    assert!(!result.matches);
}

#[test]
fn a_few_bad_pixels_in_a_large_image_are_allowed() {
    let a = solid(100, 100, [0, 0, 0, 255]);
    let mut b = a.clone();

    // 20 of 10,000 pixels is the allowed share; one more is a failure.
    for px in b.rgba.chunks_mut(4).take(20) {
        px[0] = 200;
    }

    assert!(compare(&a, &b).matches);

    b.rgba[80] = 200;

    assert!(!compare(&a, &b).matches);
}

#[test]
fn images_of_different_sizes_never_match() {
    assert!(!compare(&solid(4, 4, [0; 4]), &solid(4, 5, [0; 4])).matches);
}

#[test]
fn the_diff_image_marks_only_the_bad_pixels_red() {
    let a = solid(2, 1, [0, 0, 0, 255]);
    let mut b = a.clone();

    b.rgba[0] = 255;

    let diff = diff_image(&a, &b);

    assert_eq!(&diff.rgba[0..4], &[255, 0, 0, 255]);
    assert_ne!(&diff.rgba[4..8], &[255, 0, 0, 255]);
}
