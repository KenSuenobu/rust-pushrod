// Pointer cursors
// Pushrod
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! # Pointer cursors
//!
//! Shows the pointer the engine asks for ([`PointerRequest`]) as an `SDL3` hardware cursor, so
//! it moves as smoothly as a system cursor:
//!
//! * Pushrod's artwork becomes a color cursor (`SDL_CreateColorCursor`).
//! * A custom image resource is decoded with `SDL3_image`, scaled, and becomes a color cursor.
//! * [`PointerStyle::System`](pushrod::pointer::PointerStyle::System) maps each shape to the
//!   closest of `SDL3`'s system cursors ([`system_cursor`]).
//! * Hiding while typing uses `SDL_ShowCursor`.

use pushrod::pointer::{PointerBitmap, PointerRequest, SystemPointer};
use sdl3::Error;
use sdl3::image::ImageIOStream;
use sdl3::iostream::IOStream;
use sdl3::mouse::{Cursor, MouseUtil, SystemCursor};
use sdl3::pixels::PixelFormat;
use sdl3::surface::Surface;
use sdl3::sys::surface::SDL_ScaleMode;

/// Returns the `SDL3` system cursor for a platform cursor.
///
/// # Arguments
///
/// * `pointer` - The platform cursor.
///
/// # Returns
///
/// The `SDL3` cursor; an unknown kind is the arrow.
pub fn system_cursor(pointer: SystemPointer) -> SystemCursor {
    match pointer {
        SystemPointer::IBeam => SystemCursor::IBeam,
        SystemPointer::Wait => SystemCursor::Wait,
        SystemPointer::Crosshair => SystemCursor::Crosshair,
        SystemPointer::WaitArrow => SystemCursor::WaitArrow,
        SystemPointer::SizeNWSE => SystemCursor::SizeNWSE,
        SystemPointer::SizeNESW => SystemCursor::SizeNESW,
        SystemPointer::SizeWE => SystemCursor::SizeWE,
        SystemPointer::SizeNS => SystemCursor::SizeNS,
        SystemPointer::SizeAll => SystemCursor::SizeAll,
        SystemPointer::No => SystemCursor::No,
        SystemPointer::Hand => SystemCursor::Hand,
        _ => SystemCursor::Arrow,
    }
}

/// Returns the scale Pushrod's pointer artwork is drawn at for a window scale.
///
/// `SDL3` on macOS sizes a color cursor in points, not pixels, so the artwork is drawn at 1x
/// there; every other platform sizes it in pixels.
///
/// # Arguments
///
/// * `window_scale` - The window's physical pixels per logical pixel.
///
/// # Returns
///
/// The scale to draw the artwork at.
pub fn pointer_scale(window_scale: f32) -> f32 {
    if cfg!(target_os = "macos") {
        1.0
    } else {
        window_scale
    }
}

/// The cursor being shown.  It must outlive its use by `SDL3`, so it is kept until the next one
/// replaces it.
#[derive(Default)]
pub(crate) struct PointerCursor {
    current: Option<Cursor>,
}

impl std::fmt::Debug for PointerCursor {
    /// Formats the value for debugging.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PointerCursor")
            .field("set", &self.current.is_some())
            .finish()
    }
}

impl PointerCursor {
    /// Shows a pointer.
    ///
    /// # Arguments
    ///
    /// * `mouse` - `SDL3`'s mouse utilities.
    /// * `request` - What to show.
    ///
    /// # Returns
    ///
    /// `Ok` once the cursor is shown.
    ///
    /// # Errors
    ///
    /// Returns `SDL3`'s message when the cursor cannot be created or the image cannot be decoded;
    /// the previous cursor stays.
    pub(crate) fn apply(
        &mut self,
        mouse: &MouseUtil,
        request: &PointerRequest,
    ) -> Result<(), Error> {
        let cursor = match request {
            PointerRequest::Hidden => {
                mouse.show_cursor(false);
                return Ok(());
            }
            PointerRequest::System(pointer) => Cursor::from_system(system_cursor(*pointer))?,
            PointerRequest::Bitmap(bitmap) => bitmap_cursor(bitmap)?,
            PointerRequest::Image {
                data,
                hotspot,
                scale,
            } => image_cursor(data, hotspot.x, hotspot.y, *scale)?,
            _ => Cursor::from_system(SystemCursor::Arrow)?,
        };

        cursor.set();
        mouse.show_cursor(true);
        self.current = Some(cursor);
        Ok(())
    }
}

/// Makes a color cursor from Pushrod's artwork.
///
/// # Arguments
///
/// * `bitmap` - The artwork.
///
/// # Returns
///
/// The cursor.
///
/// # Errors
///
/// Returns `SDL3`'s message when the surface or cursor cannot be created.
fn bitmap_cursor(bitmap: &PointerBitmap) -> Result<Cursor, Error> {
    let mut bytes = bitmap.rgba.clone();
    let surface = Surface::from_data(
        &mut bytes,
        bitmap.width,
        bitmap.height,
        bitmap.width * 4,
        PixelFormat::RGBA32,
    )?;

    Cursor::from_surface(surface, bitmap.hotspot.x, bitmap.hotspot.y)
}

/// Makes a color cursor from an encoded image, scaled.
///
/// # Arguments
///
/// * `data` - The encoded image (PNG or any format `SDL3_image` reads).
/// * `hot_x` - The hotspot's column in the image.
/// * `hot_y` - The hotspot's row in the image.
/// * `scale` - How much to scale the image.
///
/// # Returns
///
/// The cursor.
///
/// # Errors
///
/// Returns `SDL3`'s message when the image cannot be decoded or the cursor cannot be created.
fn image_cursor(data: &[u8], hot_x: i32, hot_y: i32, scale: f32) -> Result<Cursor, Error> {
    let image = IOStream::from_bytes(data)?.load()?;
    let image = image.convert_format(PixelFormat::RGBA32)?;

    if (scale - 1.0).abs() < 0.01 {
        return Cursor::from_surface(image, hot_x, hot_y);
    }

    let width = ((image.width() as f32 * scale).round() as u32).max(1);
    let height = ((image.height() as f32 * scale).round() as u32).max(1);
    let mut scaled = Surface::new(width, height, PixelFormat::RGBA32)?;

    image.blit_scaled(None, &mut scaled, None, SDL_ScaleMode::NEAREST)?;
    Cursor::from_surface(
        scaled,
        (hot_x as f32 * scale) as i32,
        (hot_y as f32 * scale) as i32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_platform_cursor_maps_to_its_sdl_cursor() {
        let pairs = [
            (SystemPointer::Arrow, SystemCursor::Arrow),
            (SystemPointer::IBeam, SystemCursor::IBeam),
            (SystemPointer::Wait, SystemCursor::Wait),
            (SystemPointer::Crosshair, SystemCursor::Crosshair),
            (SystemPointer::WaitArrow, SystemCursor::WaitArrow),
            (SystemPointer::SizeNWSE, SystemCursor::SizeNWSE),
            (SystemPointer::SizeNESW, SystemCursor::SizeNESW),
            (SystemPointer::SizeWE, SystemCursor::SizeWE),
            (SystemPointer::SizeNS, SystemCursor::SizeNS),
            (SystemPointer::SizeAll, SystemCursor::SizeAll),
            (SystemPointer::No, SystemCursor::No),
            (SystemPointer::Hand, SystemCursor::Hand),
        ];

        for (pointer, cursor) in pairs {
            assert_eq!(system_cursor(pointer) as u32, cursor as u32, "{pointer:?}");
        }
    }

    #[test]
    fn the_pointer_scale_follows_the_platform() {
        let expected = if cfg!(target_os = "macos") { 1.0 } else { 2.0 };

        assert_eq!(pointer_scale(2.0), expected);
        assert_eq!(pointer_scale(1.0), 1.0);
    }
}
