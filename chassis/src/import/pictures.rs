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

//! # The pictures of imported forms
//!
//! Older tools keep pictures as BMP, GIF, JPEG, or icon files; an image resource is a PNG file.
//! A [`Decoder`] turns one into the other.  The pictures are untrusted: each one's size, and the
//! pixels of all of them together, are limited, since a small file can hold a huge picture.

use std::io::Cursor;
use std::sync::Arc;

use image::{ImageReader, Limits};

/// The widest and highest picture decoded, in pixels.
pub const MAX_SIDE: u32 = 8192;

/// The most pixels decoded for one file.
pub const MAX_PIXELS: u64 = 64 * 1024 * 1024;

/// A picture as a PNG file, with its size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// The PNG file.
    pub png: Arc<[u8]>,
    /// The width, in pixels.
    pub width: u32,
    /// The height, in pixels.
    pub height: u32,
}

/// Decodes the pictures of one imported file.
#[derive(Debug)]
pub struct Decoder {
    /// The pixels that may still be decoded.
    left: u64,
}

impl Default for Decoder {
    /// Creates a decoder that may decode [`MAX_PIXELS`].
    ///
    /// # Returns
    ///
    /// The decoder.
    fn default() -> Self {
        Self { left: MAX_PIXELS }
    }
}

impl Decoder {
    /// Decodes a BMP, GIF, JPEG, PNG, icon, or cursor file.  Of an animation, the first picture is taken.
    ///
    /// # Arguments
    ///
    /// * `bytes` - The file.
    ///
    /// # Returns
    ///
    /// The picture.
    ///
    /// # Errors
    ///
    /// A message, such as `it is a Windows metafile`, that reads after the picture's name.
    pub fn decode(&mut self, bytes: &[u8]) -> Result<Picture, String> {
        // A placeable metafile, a plain one, and an enhanced one.
        if [
            &[0xD7, 0xCD, 0xC6, 0x9A][..],
            &[1, 0, 9, 0],
            &[1, 0, 0, 0, 0x6C, 0, 0, 0],
        ]
        .iter()
        .any(|start| bytes.starts_with(start))
        {
            return Err("it is a Windows metafile, which cannot be drawn".to_string());
        }

        // A cursor file is an icon file with another number for its kind.
        let icon = bytes
            .strip_prefix(&[0, 0, 2, 0])
            .map(|rest| [&[0, 0, 1, 0], rest].concat());
        let bytes = icon.as_deref().unwrap_or(bytes);
        let reader = || {
            ImageReader::new(Cursor::new(bytes))
                .with_guessed_format()
                .ok()
                .filter(|r| r.format().is_some())
                .ok_or_else(|| "it is in a format Chassis does not read".to_string())
        };
        let damaged = |e: image::ImageError| format!("it is damaged: {e}");
        let (width, height) = reader()?.into_dimensions().map_err(damaged)?;
        let pixels = u64::from(width) * u64::from(height);

        if width > MAX_SIDE || height > MAX_SIDE || pixels > self.left {
            return Err(format!("it is too large, at {width} by {height} pixels"));
        }

        self.left -= pixels;

        let mut limits = Limits::default();

        limits.max_image_width = Some(MAX_SIDE);
        limits.max_image_height = Some(MAX_SIDE);
        limits.max_alloc = Some(8 * MAX_PIXELS);

        let mut reader = reader()?;

        reader.limits(limits);

        let rgba = reader.decode().map_err(damaged)?.into_rgba8();
        let (width, height) = rgba.dimensions();
        let png = pushrod::image::Image::new(width, height, rgba.into_raw())
            .ok_or_else(|| "it is empty".to_string())?
            .encode_png()
            .map_err(|e| e.to_string())?;

        Ok(Picture {
            png: png.into(),
            width,
            height,
        })
    }
}
