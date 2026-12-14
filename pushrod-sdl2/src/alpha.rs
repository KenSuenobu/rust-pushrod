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
//! GPU renderers support that blend mode.  `SDL2`'s software renderer does not, so there the
//! finished texture is converted to straight alpha and copied with the ordinary blend mode.

use pushrod::color::Color;
use sdl2::render::{Canvas, Texture};
use sdl2::sys::{SDL_BlendFactor, SDL_BlendOperation, SDL_Texture};
use sdl2::video::Window;
use std::os::raw::c_int;

// `sdl2-sys` types a blend mode as a Rust enum, which cannot hold a composed mode, so the two
// functions that pass one are declared here with the integer SDL actually uses.
#[allow(clashing_extern_declarations)]
unsafe extern "C" {
    fn SDL_ComposeCustomBlendMode(
        source_color: SDL_BlendFactor,
        dest_color: SDL_BlendFactor,
        color_operation: SDL_BlendOperation,
        source_alpha: SDL_BlendFactor,
        dest_alpha: SDL_BlendFactor,
        alpha_operation: SDL_BlendOperation,
    ) -> u32;

    fn SDL_SetTextureBlendMode(texture: *mut SDL_Texture, mode: u32) -> c_int;
}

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
/// `false` if its renderer does not support the blend mode (the software renderer).
pub(crate) fn set_premultiplied_blend(texture: &Texture) -> bool {
    use SDL_BlendFactor::{SDL_BLENDFACTOR_ONE, SDL_BLENDFACTOR_ONE_MINUS_SRC_ALPHA};
    use SDL_BlendOperation::SDL_BLENDOPERATION_ADD;

    // SAFETY: composing only combines its arguments, and `texture` is alive while borrowed.
    unsafe {
        let mode = SDL_ComposeCustomBlendMode(
            SDL_BLENDFACTOR_ONE,
            SDL_BLENDFACTOR_ONE_MINUS_SRC_ALPHA,
            SDL_BLENDOPERATION_ADD,
            SDL_BLENDFACTOR_ONE,
            SDL_BLENDFACTOR_ONE_MINUS_SRC_ALPHA,
            SDL_BLENDOPERATION_ADD,
        );

        SDL_SetTextureBlendMode(texture.raw(), mode) == 0
    }
}

/// Returns whether the canvas's renderer supports the premultiplied blend mode.
///
/// # Arguments
///
/// * `canvas` - The window's canvas.
///
/// # Returns
///
/// `false` if it does not, or if no texture could be created to ask with.
pub(crate) fn supports_premultiplied_blend(canvas: &mut Canvas<Window>) -> bool {
    let Ok(texture) = crate::ledger::track(canvas.create_texture_target(None, 1, 1)) else {
        return false;
    };
    let supported = set_premultiplied_blend(&texture);

    // SAFETY: `canvas` is borrowed, so the renderer that created the texture is alive; the
    // texture was created just above and is freed only here.
    unsafe { crate::ledger::destroy(texture) };

    supported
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
