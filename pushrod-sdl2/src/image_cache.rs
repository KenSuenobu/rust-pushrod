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
//! A GPU texture cache for image files, keyed by path.  An image is decoded with `SDL2_image`
//! once, the first time any `Widget` asks for it; every later draw copies the cached texture.
//! A file that fails to load is not cached, so it is tried again once it exists.  A path that
//! is a key in [`pushrod::image_data`] (an image held in memory, such as an image resource) is
//! decoded from the stored bytes instead of a file.

use pushrod::error::Error;
use pushrod::geometry::Size;
use sdl2::image::{ImageRWops, LoadSurface, LoadTexture};
use sdl2::pixels::PixelFormatEnum;
use sdl2::render::{Canvas, Texture, TextureCreator};
use sdl2::rwops::RWops;
use sdl2::surface::Surface;
use sdl2::video::{Window, WindowContext};
use std::collections::HashMap;

/// Loads an image into a texture, from [`pushrod::image_data`] when the path is a key held in
/// memory and from the file otherwise.
///
/// # Arguments
///
/// * `creator` - The texture creator of the canvas that will draw it.
/// * `path` - The image's path or key.
///
/// # Returns
///
/// The texture.
///
/// # Errors
///
/// Returns [`Error::Image`] if the image cannot be read or decoded.
pub fn load_texture(creator: &TextureCreator<WindowContext>, path: &str) -> Result<Texture, Error> {
    match pushrod::image_data::get(path) {
        Some(data) => creator.load_texture_bytes(&data),
        None => creator.load_texture(path),
    }
    .map_err(|message| Error::image(path, message))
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
/// Returns the `SDL2` message if the image cannot be read or decoded.
fn load_surface(path: &str) -> Result<Surface<'static>, String> {
    match pushrod::image_data::get(path) {
        Some(data) => RWops::from_bytes(&data)?.load(),
        None => Surface::from_file(path),
    }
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
    /// Returns [`Error::Image`] if the file cannot be read or decoded.
    pub fn load(&mut self, canvas: &Canvas<Window>, path: &str) -> Result<Size, Error> {
        if let Some(entry) = self.entries.get(path) {
            return Ok(entry.size);
        }

        let texture = crate::ledger::track(load_texture(&canvas.texture_creator(), path))?;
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
    /// Returns [`Error::Image`] if the file cannot be read or decoded, or the copy cannot be made.
    pub fn load_inverted(&mut self, canvas: &Canvas<Window>, path: &str) -> Result<Size, Error> {
        let key = inverted_key(path);

        if let Some(entry) = self.entries.get(&key) {
            return Ok(entry.size);
        }

        let fail = |message: String| Error::image(path, message);
        let loaded = load_surface(path).map_err(fail)?;
        let mut surface = loaded
            .convert_format(PixelFormatEnum::RGBA32)
            .map_err(|message| Error::image(path, message))?;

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
