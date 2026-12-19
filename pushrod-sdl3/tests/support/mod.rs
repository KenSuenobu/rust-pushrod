//! Helpers shared by the integration tests that draw into a canvas of their own.

use sdl3::pixels::PixelFormat;
use sdl3::rect::Rect;
use sdl3::render::{Canvas, create_renderer};
use sdl3::video::Window;

/// Opens a window drawn by SDL's software renderer, which gives the same pixels on every machine.
///
/// # Arguments
///
/// * `sdl` - The SDL context.
/// * `w` - The window's width.
/// * `h` - The window's height.
///
/// # Returns
///
/// The window's canvas.
pub fn software_canvas(sdl: &sdl3::Sdl, w: u32, h: u32) -> Canvas<Window> {
    let window = sdl.video().unwrap().window("test", w, h).build().unwrap();

    create_renderer(window, Some(c"software")).unwrap()
}

/// Reads part of the canvas.  A window shows no transparency, but on some platforms (X11) SDL3
/// leaves other values in its alpha channel, so every pixel is returned opaque.
///
/// # Arguments
///
/// * `canvas` - The canvas.
/// * `area` - The part to read; `None` for all of it.
///
/// # Returns
///
/// Four bytes per pixel, in R, G, B, A order, rows without padding.
pub fn read_rgba(canvas: &Canvas<Window>, area: Option<Rect>) -> Vec<u8> {
    let surface = canvas
        .read_pixels(area)
        .unwrap()
        .convert_format(PixelFormat::RGBA32)
        .unwrap();
    let row = surface.width() as usize * 4;

    surface.with_lock(|pixels| {
        pixels
            .chunks(surface.pitch() as usize)
            .flat_map(|line| line[..row].as_chunks::<4>().0)
            .flat_map(|&[r, g, b, _]| [r, g, b, 255])
            .collect()
    })
}
