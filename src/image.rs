// Rendered Images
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

//! # Rendered images
//!
//! An [`Image`] is a picture held in memory as RGBA pixels, such as the one
//! [`Engine::render_to_image`](crate::engine::Engine::render_to_image) makes of a `Widget`.  Read
//! its pixels with [`Image::pixels`], or write it as a PNG file with [`Image::save_png`] or
//! [`Image::encode_png`].
//!
//! ```rust
//! use pushrod::image::Image;
//!
//! let image = Image::new(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]).unwrap();
//!
//! assert_eq!(image.pixel(1, 0), Some([0, 0, 255, 255]));
//! assert!(image.encode_png().unwrap().starts_with(&[0x89, b'P', b'N', b'G']));
//! ```

use crate::error::Error;
use std::path::Path;

/// A picture: `width * height` pixels of straight (not premultiplied) RGBA, row by row from the
/// top, four bytes per pixel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// Width in pixels.
    width: u32,
    /// Height in pixels.
    height: u32,
    /// `width * height * 4` bytes in R, G, B, A order.
    rgba: Vec<u8>,
}

impl Image {
    /// Creates an image from RGBA pixels.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    /// * `rgba` - `width * height * 4` bytes in R, G, B, A order.
    ///
    /// # Returns
    ///
    /// The image, or `None` if `rgba` is not exactly `width * height * 4` bytes.
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Option<Self> {
        let expected = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?;

        (rgba.len() == expected).then_some(Self {
            width,
            height,
            rgba,
        })
    }

    /// Returns the width.
    ///
    /// # Returns
    ///
    /// The width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Returns the height.
    ///
    /// # Returns
    ///
    /// The height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Returns the raw pixels.
    ///
    /// # Returns
    ///
    /// `width * height * 4` bytes in R, G, B, A order, row by row from the top.
    pub fn pixels(&self) -> &[u8] {
        &self.rgba
    }

    /// Consumes the image and returns its raw pixels.
    ///
    /// # Returns
    ///
    /// The same bytes as [`Image::pixels`].
    pub fn into_pixels(self) -> Vec<u8> {
        self.rgba
    }

    /// Returns one pixel.
    ///
    /// # Arguments
    ///
    /// * `x` - The column, from the left.
    /// * `y` - The row, from the top.
    ///
    /// # Returns
    ///
    /// The pixel as `[r, g, b, a]`, or `None` if it is outside the image.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }

        let at = (y as usize * self.width as usize + x as usize) * 4;

        self.rgba[at..at + 4].try_into().ok()
    }

    /// Encodes the image as a PNG file's bytes.
    ///
    /// # Returns
    ///
    /// The bytes of an 8-bit RGBA PNG.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Image`] if the image is empty (a PNG needs at least one pixel) or the
    /// encoder fails.
    pub fn encode_png(&self) -> Result<Vec<u8>, Error> {
        let mut bytes = Vec::new();
        let fail = |e: png::EncodingError| Error::image("<memory>", e.to_string());

        if self.width == 0 || self.height == 0 {
            return Err(Error::image("<memory>", "the image is empty"));
        }

        let mut encoder = png::Encoder::new(&mut bytes, self.width, self.height);

        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);

        let mut writer = encoder.write_header().map_err(fail)?;

        writer.write_image_data(&self.rgba).map_err(fail)?;
        writer.finish().map_err(fail)?;

        Ok(bytes)
    }

    /// Saves the image as a PNG file.
    ///
    /// # Arguments
    ///
    /// * `path` - Where to write the file; it is created or replaced.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the file is written.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Image`] naming `path` if the image cannot be encoded or the file cannot
    /// be written.
    pub fn save_png(&self, path: impl AsRef<Path>) -> Result<(), Error> {
        let path = path.as_ref();
        let name = path.display().to_string();
        let bytes = self.encode_png().map_err(|e| match e {
            Error::Image { message, .. } => Error::image(name.clone(), message),
            other => other,
        })?;

        std::fs::write(path, bytes).map_err(|e| Error::image(name, e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_checks_the_byte_count() {
        assert!(Image::new(2, 2, vec![0; 16]).is_some());
        assert!(Image::new(2, 2, vec![0; 15]).is_none());
        assert!(Image::new(0, 0, Vec::new()).is_some());
    }

    #[test]
    fn pixel_reads_inside_and_refuses_outside() {
        let image = Image::new(2, 1, vec![1, 2, 3, 4, 5, 6, 7, 8]).unwrap();

        assert_eq!(image.pixel(0, 0), Some([1, 2, 3, 4]));
        assert_eq!(image.pixel(1, 0), Some([5, 6, 7, 8]));
        assert_eq!(image.pixel(2, 0), None);
        assert_eq!(image.pixel(0, 1), None);
    }

    #[test]
    fn png_round_trips() {
        let image = Image::new(2, 1, vec![10, 20, 30, 255, 40, 50, 60, 128]).unwrap();
        let bytes = image.encode_png().unwrap();
        let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        let mut reader = decoder.read_info().unwrap();
        let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buffer).unwrap();

        assert_eq!((info.width, info.height), (2, 1));
        assert_eq!(&buffer[..8], image.pixels());
    }

    #[test]
    fn an_empty_image_cannot_be_encoded() {
        let image = Image::new(0, 0, Vec::new()).unwrap();

        assert!(matches!(image.encode_png(), Err(Error::Image { .. })));
    }

    #[test]
    #[cfg_attr(miri, ignore = "writes to the file system")]
    fn save_png_names_the_path_on_failure() {
        let image = Image::new(1, 1, vec![0; 4]).unwrap();
        let error = image.save_png("/nonexistent-dir/x.png").unwrap_err();

        assert!(error.to_string().contains("/nonexistent-dir/x.png"));
    }
}
