// Alpha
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

//! Transparency of widget textures.
//!
//! A see-through widget texture holds *premultiplied* alpha: it starts fully transparent black,
//! and anything blended onto it (antialiased text, images, dithers) leaves each color already
//! multiplied by its coverage.  Copying such a texture with the premultiplied blend mode gives
//! exactly the pixels that drawing straight onto the background would, so text edges look the
//! same on any parent color.
//!
//! Every `SDL3` renderer has that blend mode built in (`SDL_BLENDMODE_BLEND_PREMULTIPLIED`), the
//! software renderer included.

use pushrod::color::Color;
use sdl3::render::Texture;
use sdl3::sys::blendmode::SDL_BLENDMODE_BLEND_PREMULTIPLIED;
use sdl3::sys::render::SDL_SetTextureBlendMode;

/// Multiplies a color's channels by its alpha.
///
/// # Arguments
///
/// * `color` - A straight-alpha color.
///
/// # Returns
///
/// The premultiplied color; an opaque color is unchanged, a fully transparent one is all zero.
pub(crate) fn premultiply(color: Color) -> Color {
    let scale = |c: u8| ((c as u32 * color.a as u32 + 127) / 255) as u8;

    Color::RGBA(scale(color.r), scale(color.g), scale(color.b), color.a)
}

/// Converts premultiplied pixels to straight alpha in place.
///
/// # Arguments
///
/// * `pixels` - Four bytes per pixel, the alpha last in memory (`ARGB8888` on little-endian
///   machines, `RGBA32` on any).
pub(crate) fn unpremultiply(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = pixel[3] as u32;

        if alpha == 0 || alpha == 255 {
            continue;
        }

        for channel in &mut pixel[..3] {
            *channel = ((*channel as u32 * 255 + alpha / 2) / alpha).min(255) as u8;
        }
    }
}

/// Sets `texture` to be copied as premultiplied alpha: `source + dest * (1 - source alpha)`.
///
/// # Arguments
///
/// * `texture` - A live texture.
///
/// # Returns
///
/// `Ok(())` once the blend mode is set.
///
/// # Errors
///
/// Returns the `SDL3` message if its renderer does not support the blend mode.
pub(crate) fn set_premultiplied_blend(texture: &Texture) -> Result<(), String> {
    // SAFETY: `texture` is alive while borrowed.  The `sdl3` crate's own `BlendMode` does not
    // name this mode, so it is set directly.
    if unsafe { SDL_SetTextureBlendMode(texture.raw(), SDL_BLENDMODE_BLEND_PREMULTIPLIED) } {
        Ok(())
    } else {
        Err(sdl3::get_error().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn premultiplies_by_alpha() {
        assert_eq!(
            premultiply(Color::RGBA(255, 100, 0, 128)),
            Color::RGBA(128, 50, 0, 128)
        );
        assert_eq!(
            premultiply(Color::RGBA(255, 255, 255, 0)),
            Color::RGBA(0, 0, 0, 0)
        );
        assert_eq!(premultiply(Color::RGB(1, 2, 3)), Color::RGB(1, 2, 3));
    }

    #[test]
    fn unpremultiply_restores_partial_pixels_only() {
        let mut pixels = [128, 50, 0, 128, 9, 9, 9, 0, 1, 2, 3, 255];

        unpremultiply(&mut pixels);

        assert_eq!(pixels, [255, 100, 0, 128, 9, 9, 9, 0, 1, 2, 3, 255]);
    }
}
