//! Image size limits (issue #457): an image larger than the renderer's maximum texture size is
//! scaled down or refused, and an image over the decode limit is refused from its header alone.
//! Images are generated into the temp directory; nothing large is checked in.  Runs on SDL's
//! dummy video driver with the software renderer.

use pushrod::error::Error;
use pushrod::geometry::{Rect, size};
use pushrod::paint::Painter;
use pushrod_sdl2::font::FontCache;
use pushrod_sdl2::{ImageCache, ImageLimits, Sdl2Painter};
use sdl2::pixels::{Color, PixelFormatEnum};
use sdl2::surface::Surface;

/// Writes a solid BMP of the given size and returns its path.
fn generate(name: &str, width: u32, height: u32) -> String {
    let mut surface = Surface::new(width, height, PixelFormatEnum::RGB24).unwrap();

    surface.fill_rect(None, Color::RGB(200, 30, 30)).unwrap();

    let path = std::env::temp_dir().join(format!("pushrod-457-{}-{name}.bmp", std::process::id()));

    surface.save_bmp(&path).unwrap();
    path.to_string_lossy().into_owned()
}

#[test]
fn oversized_images_scale_or_are_refused() {
    // SAFETY: set before any other thread in this test binary reads the environment.
    unsafe { std::env::set_var("SDL_VIDEODRIVER", "dummy") };

    let sdl = sdl2::init().unwrap();
    let window = sdl
        .video()
        .unwrap()
        .window("limits", 64, 64)
        .build()
        .unwrap();
    let mut canvas = window.into_canvas().software().build().unwrap();
    let mut fonts = FontCache::new();
    let wide = generate("wide", 400, 240);
    let huge = generate("huge", 300, 300);
    let small = generate("small", 20, 10);

    // Scaling on (the default): a 400 x 240 image fits a 100 x 100 limit as 100 x 60.
    let mut images = ImageCache::new();

    images.set_max_texture(100, 100);
    {
        let mut painter = Sdl2Painter::new(&mut canvas, &mut fonts).with_images(&mut images);

        assert_eq!(painter.image_size(&wide).unwrap(), size(100, 60));
        assert_eq!(painter.image_size(&small).unwrap(), size(20, 10));
        painter
            .image_part(&wide, None, Rect::new(0, 0, 50, 30))
            .unwrap();
    }

    // Scaling off: the same image is refused, and the painter records the error.
    let mut images = ImageCache::with_limits(ImageLimits {
        scale_oversized: false,
        ..ImageLimits::default()
    });

    images.set_max_texture(100, 100);
    {
        let mut painter = Sdl2Painter::new(&mut canvas, &mut fonts).with_images(&mut images);
        let error = painter.image_size(&wide).unwrap_err();

        assert!(matches!(
            error,
            Error::ImageTooLarge {
                width: 400,
                height: 240,
                limit: 100,
                ..
            }
        ));
        assert_eq!(painter.image_size(&small).unwrap(), size(20, 10));
        assert_eq!(painter.take_errors().len(), 1);
    }
    assert_eq!(images.len(), 1);

    // Over the decode limit: refused by its header, even though it would fit the texture limit.
    let mut images = ImageCache::with_limits(ImageLimits {
        max_decode_pixels: 50_000,
        ..ImageLimits::default()
    });

    images.set_max_texture(10_000, 10_000);
    {
        let mut painter = Sdl2Painter::new(&mut canvas, &mut fonts).with_images(&mut images);

        assert!(matches!(
            painter.image_size(&huge).unwrap_err(),
            Error::ImageTooLarge {
                width: 300,
                height: 300,
                limit: 50_000,
                ..
            }
        ));
    }
    assert!(images.is_empty());

    for path in [wide, huge, small] {
        let _ = std::fs::remove_file(path);
    }
}
