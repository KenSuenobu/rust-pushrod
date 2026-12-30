// Image Cache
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

//! # ImageCache
//!
//! A GPU texture cache for image files, keyed by path.  An image is decoded with `SDL3_image`
//! once, the first time any `Widget` asks for it; every later draw copies the cached texture.
//! A file that fails to load is not cached, so it is tried again once it exists.  A path that
//! is a key in [`pushrod::image_data`] (an image held in memory, such as an image resource) is
//! decoded from the stored bytes instead of a file.

use pushrod::error::Error;
use pushrod::geometry::Size;
use sdl3::image::{ImageIOStream, LoadSurface, LoadTexture};
use sdl3::iostream::IOStream;
use sdl3::pixels::PixelFormat;
use sdl3::render::{Canvas, Texture, TextureCreator};
use sdl3::surface::Surface;
use sdl3::sys::properties::SDL_GetNumberProperty;
use sdl3::sys::render::{SDL_GetRendererProperties, SDL_PROP_RENDERER_MAX_TEXTURE_SIZE_NUMBER};
use sdl3::video::{Window, WindowContext};
use std::collections::HashMap;

/// Limits on the images the backend will load.
///
/// An image whose header says it has more than `max_decode_pixels` pixels is refused before it
/// is decoded.  An image larger than the renderer's maximum texture size is scaled down to fit
/// when `scale_oversized` is set, and refused otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ImageLimits {
    /// Whether an image larger than the renderer's maximum texture size is scaled down to fit.
    pub scale_oversized: bool,
    /// The most pixels (width times height) an image may have and still be decoded.
    pub max_decode_pixels: u64,
}

impl Default for ImageLimits {
    /// Returns the default limits: oversized images are scaled, and 100 million pixels may be
    /// decoded.
    ///
    /// # Returns
    ///
    /// The default `ImageLimits`.
    fn default() -> Self {
        Self {
            scale_oversized: true,
            max_decode_pixels: 100_000_000,
        }
    }
}

impl ImageLimits {
    /// Sets whether an image larger than the renderer's maximum texture size is scaled down to fit.
    ///
    /// # Arguments
    ///
    /// * `scale` - The value to use.
    ///
    /// # Returns
    ///
    /// The limits, with the field set.
    pub fn with_scale_oversized(mut self, scale: bool) -> Self {
        self.scale_oversized = scale;
        self
    }

    /// Sets the most pixels (width times height) an image may have and still be decoded.
    ///
    /// # Arguments
    ///
    /// * `pixels` - The value to use.
    ///
    /// # Returns
    ///
    /// The limits, with the field set.
    pub fn with_max_decode_pixels(mut self, pixels: u64) -> Self {
        self.max_decode_pixels = pixels;
        self
    }
}

/// Reads the renderer's maximum texture size.
///
/// # Arguments
///
/// * `canvas` - The canvas whose renderer is asked.
///
/// # Returns
///
/// The largest texture width and height; `u32::MAX` for both if the renderer does not report it.
pub fn canvas_max_texture(canvas: &Canvas<Window>) -> (u32, u32) {
    // SAFETY: the renderer is alive for as long as `canvas`; its properties are owned by `SDL3`
    // and are only read.
    let side = unsafe {
        SDL_GetNumberProperty(
            SDL_GetRendererProperties(canvas.raw()),
            SDL_PROP_RENDERER_MAX_TEXTURE_SIZE_NUMBER,
            0,
        )
    };
    let side = match u32::try_from(side) {
        Ok(0) | Err(_) => u32::MAX,
        Ok(side) => side,
    };

    (side, side)
}

/// Reads an image's size from its header, without decoding it.
///
/// # Arguments
///
/// * `path` - The image's path or key.
///
/// # Returns
///
/// The width and height, or `None` when the header cannot be read (the decoder then reports why).
fn header_size(path: &str) -> Option<(u32, u32)> {
    let size = match pushrod::image_data::get(path) {
        Some(data) => imagesize::blob_size(&data),
        None => imagesize::size(path),
    }
    .ok()?;

    Some((
        u32::try_from(size.width).ok()?,
        u32::try_from(size.height).ok()?,
    ))
}

/// Returns the largest size that fits inside a maximum, keeping the aspect ratio.  A size that
/// already fits is returned unchanged.
///
/// # Arguments
///
/// * `width` - The image's width.
/// * `height` - The image's height.
/// * `max` - The largest width and height allowed, each at least 1.
///
/// # Returns
///
/// The width and height to scale to; neither is ever 0.
pub fn fit_within(width: u32, height: u32, max: (u32, u32)) -> (u32, u32) {
    if width <= max.0 && height <= max.1 {
        return (width, height);
    }

    let ratio = (f64::from(max.0) / f64::from(width)).min(f64::from(max.1) / f64::from(height));
    let scaled = |side: u32, limit: u32| ((f64::from(side) * ratio).round() as u32).clamp(1, limit);

    (scaled(width, max.0), scaled(height, max.1))
}

/// Scales tightly packed RGBA pixels down with a box (area-average) filter.  Each destination
/// pixel is the average of the source pixels it covers, so no detail is skipped.
///
/// # Arguments
///
/// * `source` - Four bytes per pixel, rows without padding.
/// * `from` - The source width and height.
/// * `to` - The destination width and height; neither is larger than the source's.
///
/// # Returns
///
/// The scaled pixels, four bytes each, rows without padding.
pub fn scale_down_rgba(source: &[u8], from: (u32, u32), to: (u32, u32)) -> Vec<u8> {
    let (sw, sh, dw, dh) = (
        from.0 as usize,
        from.1 as usize,
        to.0 as usize,
        to.1 as usize,
    );
    let mut out = vec![0u8; dw * dh * 4];
    let edge = |index: usize, count: usize, total: usize| index * total / count;

    for dy in 0..dh {
        let (y0, y1) = (
            edge(dy, dh, sh),
            edge(dy + 1, dh, sh).max(edge(dy, dh, sh) + 1),
        );

        for dx in 0..dw {
            let (x0, x1) = (
                edge(dx, dw, sw),
                edge(dx + 1, dw, sw).max(edge(dx, dw, sw) + 1),
            );
            let mut sum = [0u64; 4];

            for y in y0..y1.min(sh) {
                for x in x0..x1.min(sw) {
                    let at = (y * sw + x) * 4;

                    for (channel, total) in sum.iter_mut().enumerate() {
                        *total += u64::from(source[at + channel]);
                    }
                }
            }

            let count = ((y1.min(sh) - y0) * (x1.min(sw) - x0)) as u64;
            let at = (dy * dw + dx) * 4;

            for (channel, total) in sum.iter().enumerate() {
                out[at + channel] = ((total + count / 2) / count) as u8;
            }
        }
    }

    out
}

/// Checks an image's header size against the limits.
///
/// # Arguments
///
/// * `path` - The image's path or key.
/// * `limits` - The limits to apply.
/// * `max_texture` - The renderer's maximum texture width and height.
///
/// # Returns
///
/// The size to scale to when the image must be scaled down, or `None` to load it as it is.
///
/// # Errors
///
/// Returns [`Error::ImageTooLarge`] if the image has more than `max_decode_pixels` pixels, or is
/// larger than `max_texture` while `scale_oversized` is off.
fn check_header(
    path: &str,
    limits: &ImageLimits,
    max_texture: (u32, u32),
) -> Result<Option<(u32, u32)>, Error> {
    let Some((width, height)) = header_size(path) else {
        log::debug!("image \"{path}\": header unreadable, size limits not applied");
        return Ok(None);
    };
    let too_large = |limit: u64| Error::ImageTooLarge {
        path: path.to_string(),
        width,
        height,
        limit,
    };

    if u64::from(width) * u64::from(height) > limits.max_decode_pixels {
        return Err(too_large(limits.max_decode_pixels));
    }

    let fitted = fit_within(width, height, max_texture);

    if fitted == (width, height) {
        return Ok(None);
    }

    if !limits.scale_oversized {
        return Err(too_large(u64::from(max_texture.0.min(max_texture.1))));
    }

    log::warn!(
        "image \"{path}\" is {width} x {height}, over the renderer's {} x {} texture limit; scaled to {} x {}",
        max_texture.0,
        max_texture.1,
        fitted.0,
        fitted.1
    );

    Ok(Some(fitted))
}

/// Loads an image into a texture, from [`pushrod::image_data`] when the path is a key held in
/// memory and from the file otherwise.  The image's header is checked first: an image over the
/// decode limit is refused without decoding, and one larger than the renderer's maximum texture
/// size is scaled down to fit (or refused when `scale_oversized` is off).
///
/// # Arguments
///
/// * `creator` - The texture creator of the canvas that will draw it.
/// * `path` - The image's path or key.
/// * `limits` - The limits to apply.
/// * `max_texture` - The renderer's maximum texture width and height.
///
/// # Returns
///
/// The texture.
///
/// # Errors
///
/// Returns [`Error::Image`] if the image cannot be read or decoded, and [`Error::ImageTooLarge`]
/// if it is over a limit.
pub fn load_texture(
    creator: &TextureCreator<WindowContext>,
    path: &str,
    limits: &ImageLimits,
    max_texture: (u32, u32),
) -> Result<Texture, Error> {
    let fail = |message: String| Error::image(path, message);

    match check_header(path, limits, max_texture)? {
        None => match pushrod::image_data::get(path) {
            Some(data) => creator.load_texture_bytes(&data),
            None => creator.load_texture(path),
        }
        .map_err(|e| fail(e.to_string())),
        Some(target) => {
            let loaded = load_surface(path).map_err(fail)?;
            let surface = loaded
                .convert_format(PixelFormat::RGBA32)
                .map_err(|e| Error::image(path, e.to_string()))?;
            let scaled = scale_surface(&surface, target).map_err(|m| Error::image(path, m))?;

            creator
                .create_texture_from_surface(&scaled)
                .map_err(|message| Error::image(path, message.to_string()))
        }
    }
}

/// Copies a surface's pixels out, without the padding at the end of its rows.
///
/// # Arguments
///
/// * `surface` - The surface.
/// * `bytes` - Bytes per pixel of its format.
///
/// # Returns
///
/// The pixels, row by row.
pub(crate) fn packed_pixels(surface: &Surface<'_>, bytes: usize) -> Vec<u8> {
    let row = surface.width() as usize * bytes;

    surface.with_lock(|pixels| {
        pixels
            .chunks(surface.pitch() as usize)
            .take(surface.height() as usize)
            .flat_map(|line| &line[..row])
            .copied()
            .collect()
    })
}

/// Scales an RGBA32 surface down to a size.
///
/// # Arguments
///
/// * `surface` - The source, in `RGBA32` format.
/// * `target` - The width and height to scale to.
///
/// # Returns
///
/// The scaled surface.
///
/// # Errors
///
/// Returns the `SDL3` message if the surface cannot be created or read.
fn scale_surface(surface: &Surface<'_>, target: (u32, u32)) -> Result<Surface<'static>, String> {
    let (width, height) = surface.size();
    let packed = packed_pixels(surface, 4);
    let scaled = scale_down_rgba(&packed, (width, height), target);
    drop(packed);

    let mut out =
        Surface::new(target.0, target.1, PixelFormat::RGBA32).map_err(|e| e.to_string())?;
    let out_pitch = out.pitch() as usize;
    let out_row = target.0 as usize * 4;

    out.with_lock_mut(|pixels| {
        for y in 0..target.1 as usize {
            pixels[y * out_pitch..y * out_pitch + out_row]
                .copy_from_slice(&scaled[y * out_row..(y + 1) * out_row]);
        }
    });

    Ok(out)
}

/// Loads an image into a surface, from [`pushrod::image_data`] when the path is a key held in
/// memory and from the file otherwise.
///
/// # Arguments
///
/// * `path` - The image's path or key.
///
/// # Returns
///
/// The surface.
///
/// # Errors
///
/// Returns the `SDL3` message if the image cannot be read or decoded.
pub(crate) fn load_surface(path: &str) -> Result<Surface<'static>, String> {
    match pushrod::image_data::get(path) {
        Some(data) => IOStream::from_bytes(&data).and_then(|stream| stream.load()),
        None => Surface::from_file(path),
    }
    .map_err(|e| e.to_string())
}

/// One cached image: its texture and pixel size.
struct Entry {
    texture: Texture,
    size: Size,
}

/// Image textures shared by every `Widget`, keyed by file path.
#[derive(Default)]
pub struct ImageCache {
    entries: HashMap<String, Entry>,
    limits: ImageLimits,
    /// The renderer's maximum texture size; read from the canvas on the first load.
    max_texture: Option<(u32, u32)>,
}

impl std::fmt::Debug for ImageCache {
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
        f.debug_struct("ImageCache")
            .field("images", &self.entries.len())
            .finish()
    }
}

impl ImageCache {
    /// Creates an empty cache.
    ///
    /// # Returns
    ///
    /// The new `ImageCache`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an empty cache with the given limits.
    ///
    /// # Arguments
    ///
    /// * `limits` - The limits to apply to every image loaded.
    ///
    /// # Returns
    ///
    /// The new `ImageCache`.
    pub fn with_limits(limits: ImageLimits) -> Self {
        let mut cache = Self::default();

        cache.limits = limits;
        cache
    }

    /// Returns the limits in force.
    ///
    /// # Returns
    ///
    /// The `ImageLimits`.
    pub fn limits(&self) -> ImageLimits {
        self.limits
    }

    /// Sets the limits for images loaded from now on; images already cached stay as they are.
    ///
    /// # Arguments
    ///
    /// * `limits` - The new limits.
    pub fn set_limits(&mut self, limits: ImageLimits) {
        self.limits = limits;
    }

    /// Overrides the renderer's maximum texture size, which is otherwise read from the canvas
    /// on the first load.  Each side is at least 1.
    ///
    /// # Arguments
    ///
    /// * `width` - The largest texture width.
    /// * `height` - The largest texture height.
    pub fn set_max_texture(&mut self, width: u32, height: u32) {
        self.max_texture = Some((width.max(1), height.max(1)));
    }

    /// Returns the renderer's maximum texture size, reading it from the canvas once.
    ///
    /// # Arguments
    ///
    /// * `canvas` - The canvas whose renderer is asked.
    ///
    /// # Returns
    ///
    /// The largest texture width and height; `u32::MAX` for a side the renderer does not report.
    fn max_texture(&mut self, canvas: &Canvas<Window>) -> (u32, u32) {
        *self
            .max_texture
            .get_or_insert_with(|| canvas_max_texture(canvas))
    }

    /// Returns how many images are cached.
    ///
    /// # Returns
    ///
    /// The number of cached textures.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns whether the cache holds no images.
    ///
    /// # Returns
    ///
    /// `true` when empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns how many GPU textures the cache holds: one per cached image, and one per inverted
    /// copy.
    ///
    /// # Returns
    ///
    /// The number of live textures; the same as [`len`](ImageCache::len).
    pub fn texture_count(&self) -> usize {
        self.entries.len()
    }

    /// Forgets every cached texture *without* destroying it, after a GPU device reset
    /// (`SDL_RENDER_DEVICE_RESET`) freed them; destroying them would free them twice.  Each image
    /// is loaded again the next time it is drawn.
    pub fn forget_textures(&mut self) {
        // With `unsafe_textures`, dropping a texture does not free it, so this only lets go of
        // the dead handles.
        crate::ledger::forgotten(self.entries.len());
        self.entries.clear();
    }

    /// Loads an image into the cache unless it is already there.
    ///
    /// # Arguments
    ///
    /// * `canvas` - The canvas whose renderer owns the texture.
    /// * `path` - Path to the image file.
    ///
    /// # Returns
    ///
    /// The image's size in pixels.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Image`] if the file cannot be read or decoded, and
    /// [`Error::ImageTooLarge`] if it is over a limit.
    pub fn load(&mut self, canvas: &Canvas<Window>, path: &str) -> Result<Size, Error> {
        if let Some(entry) = self.entries.get(path) {
            return Ok(entry.size);
        }

        let max_texture = self.max_texture(canvas);
        let texture = crate::ledger::track(load_texture(
            &canvas.texture_creator(),
            path,
            &self.limits,
            max_texture,
        ))?;
        let query = texture.query();
        let size = Size::new(query.width, query.height);

        self.entries
            .insert(path.to_string(), Entry { texture, size });

        Ok(size)
    }

    /// Loads an inverted copy of an image into the cache unless it is already there.  The copy is
    /// made once, on first use: each red, green and blue value `v` becomes `255 - v` and the
    /// alpha is kept.  It is stored under its own key (see [`texture_inverted`](Self::texture_inverted)).
    ///
    /// # Arguments
    ///
    /// * `canvas` - The canvas whose renderer owns the texture.
    /// * `path` - Path to the image file.
    ///
    /// # Returns
    ///
    /// The image's size in pixels.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Image`] if the file cannot be read or decoded, or the copy cannot be made,
    /// and [`Error::ImageTooLarge`] if it is over a limit.
    pub fn load_inverted(&mut self, canvas: &Canvas<Window>, path: &str) -> Result<Size, Error> {
        let key = inverted_key(path);

        if let Some(entry) = self.entries.get(&key) {
            return Ok(entry.size);
        }

        let max_texture = self.max_texture(canvas);

        let target = check_header(path, &self.limits, max_texture)?;

        let fail = |message: String| Error::image(path, message);
        let loaded = load_surface(path).map_err(fail)?;
        let mut surface = loaded
            .convert_format(PixelFormat::RGBA32)
            .map_err(|e| Error::image(path, e.to_string()))?;

        if let Some(target) = target {
            surface = scale_surface(&surface, target).map_err(|m| Error::image(path, m))?;
        }

        surface.with_lock_mut(invert_rgba);

        let texture = crate::ledger::track(
            canvas
                .texture_creator()
                .create_texture_from_surface(&surface),
        )
        .map_err(|message| Error::image(path, message.to_string()))?;
        let size = Size::new(surface.width(), surface.height());

        self.entries.insert(key, Entry { texture, size });

        Ok(size)
    }

    /// Returns a cached inverted texture.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the image file, as passed to [`load_inverted`](ImageCache::load_inverted).
    ///
    /// # Returns
    ///
    /// The texture, or `None` if the inverted copy has not been made.
    pub fn texture_inverted(&self, path: &str) -> Option<&Texture> {
        self.entries
            .get(&inverted_key(path))
            .map(|entry| &entry.texture)
    }

    /// Returns a cached texture.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the image file, as passed to [`load`](ImageCache::load).
    ///
    /// # Returns
    ///
    /// The texture, or `None` if the image has not been loaded.
    pub fn texture(&self, path: &str) -> Option<&Texture> {
        self.entries.get(path).map(|entry| &entry.texture)
    }
}

/// The cache key of a path's inverted copy.  A NUL cannot appear in a file path, so it never
/// collides with a real image.
///
/// # Arguments
///
/// * `path` - Path to the image file.
///
/// # Returns
///
/// The key.
fn inverted_key(path: &str) -> String {
    format!("{path}\0inverted")
}

/// Inverts the red, green and blue of every RGBA pixel, keeping the alpha.
///
/// # Arguments
///
/// * `pixels` - Four bytes per pixel, in red, green, blue, alpha order.
pub fn invert_rgba(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel[0] = 255 - pixel[0];
        pixel[1] = 255 - pixel[1];
        pixel[2] = 255 - pixel[2];
    }
}

impl Drop for ImageCache {
    /// Frees every cached texture (`unsafe_textures` textures are not freed on drop).
    fn drop(&mut self) {
        for (_, entry) in self.entries.drain() {
            // SAFETY: the backend declares the cache before its canvas, so the renderer that
            // owns these textures is still alive here, and each entry is drained, so it is freed
            // only once.
            unsafe { crate::ledger::destroy(entry.texture) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::invert_rgba;

    #[test]
    fn inversion_flips_color_and_keeps_alpha() {
        let mut pixels = [0, 10, 255, 77, 255, 255, 255, 0];

        invert_rgba(&mut pixels);

        assert_eq!(pixels, [255, 245, 0, 77, 0, 0, 0, 0]);
    }
}

#[cfg(test)]
mod size_tests {
    use super::{fit_within, scale_down_rgba};

    #[test]
    fn fit_within_keeps_aspect_ratio_and_never_returns_zero() {
        assert_eq!(fit_within(20000, 12000, (16384, 16384)), (16384, 9830));
        assert_eq!(fit_within(100, 50, (200, 200)), (100, 50));
        assert_eq!(fit_within(10000, 1, (100, 100)), (100, 1));
    }

    #[test]
    fn scale_down_averages_the_pixels_it_covers() {
        // A 2 x 2 image of black and white halves averages to mid-gray in one pixel.
        let source = [
            0, 0, 0, 255, 255, 255, 255, 255, //
            0, 0, 0, 255, 255, 255, 255, 255,
        ];

        assert_eq!(
            scale_down_rgba(&source, (2, 2), (1, 1)),
            [128, 128, 128, 255]
        );
        assert_eq!(
            scale_down_rgba(&source, (2, 2), (2, 1)),
            [0, 0, 0, 255, 255, 255, 255, 255]
        );
    }
}
