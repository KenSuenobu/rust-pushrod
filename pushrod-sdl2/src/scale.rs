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

//! Converts logical pixels to physical pixels.  The work is done by the core's
//! [`pushrod::backend::scale`], which every backend shares.

use pushrod::backend::scale as shared;
use pushrod::geometry::{Point, Rect, Size};

/// Returns the scale factor of a window: how many drawable (physical) pixels it has per window
/// (logical) pixel, horizontally.
///
/// # Arguments
///
/// * `window` - The window size in logical pixels, as the windowing library reports it.
/// * `drawable` - The renderer's output size in physical pixels.
///
/// # Returns
///
/// The scale factor; `1.0` if either width is zero.
pub fn window_scale(window: Size, drawable: Size) -> f32 {
    shared::window_scale(window, drawable)
}

/// Returns the point size to rasterize a font at, so its glyphs have physical resolution.
///
/// # Arguments
///
/// * `size` - The font size in points, as the `Widget` asked for it.
/// * `scale` - Physical pixels per logical pixel.
///
/// # Returns
///
/// The size times the scale, rounded, at least `1` and at most `u16::MAX`.
pub fn scaled_font_size(size: u16, scale: f32) -> u16 {
    shared::scaled_font_size(size, scale)
}

/// Splits a rectangle outline into the four filled bars that draw it, each `thickness` physical
/// pixels wide, inside `bounds`.
///
/// # Arguments
///
/// * `bounds` - The outline's outer edge, in physical pixels.
/// * `thickness` - The width of each side, in physical pixels.
///
/// # Returns
///
/// The bars: top, bottom, left, right.  A rectangle too small to have a hole is returned whole;
/// an empty one gives no bars.
pub fn outline_bars(bounds: Rect, thickness: u32) -> Vec<Rect> {
    shared::outline_bars(bounds, thickness)
}

/// Returns the physical rectangle that draws a horizontal or vertical one-pixel line.
///
/// The line covers the logical pixels from `from` to `to`, both ends included, and is
/// [`stroke_width`](pushrod::geometry::stroke_width) physical pixels thick.
///
/// # Arguments
///
/// * `from` - One end, in logical pixels.
/// * `to` - The other end, in logical pixels.
/// * `scale` - Physical pixels per logical pixel.
///
/// # Returns
///
/// The rectangle, or `None` for a diagonal line (see [`diagonal_offsets`]).
pub fn straight_line(from: Point, to: Point, scale: f32) -> Option<Rect> {
    shared::straight_line(from, to, scale)
}

/// Returns the offsets of the parallel one-pixel lines that draw a thick diagonal line: the line
/// is repeated `stroke_width` times, shifted across its main direction.
///
/// # Arguments
///
/// * `from` - One end, in physical pixels.
/// * `to` - The other end, in physical pixels.
/// * `scale` - Physical pixels per logical pixel.
///
/// # Returns
///
/// One `(dx, dy)` offset per repeat; `(0, 0)` first.
pub fn diagonal_offsets(from: Point, to: Point, scale: f32) -> Vec<Point> {
    shared::diagonal_offsets(from, to, scale)
}

/// Returns the physical rectangles of a checkerboard's first-color cells, one per logical pixel,
/// so a dither looks the same at every scale.
///
/// # Arguments
///
/// * `bounds` - The dithered area, in logical pixels.
/// * `scale` - Physical pixels per logical pixel.
///
/// # Returns
///
/// The cells whose logical `(x + y)` is even, relative to `bounds`.
pub fn dither_cells(bounds: Rect, scale: f32) -> Vec<Rect> {
    shared::dither_cells(bounds, scale)
}

/// Converts the source and destination of a texture copy to physical pixels, with the same size
/// so the copy is never stretched, and the source kept inside the texture.
///
/// # Arguments
///
/// * `source` - The part of the `Widget`'s texture to copy, in logical pixels.
/// * `dest` - Where it goes in the window, in logical pixels.
/// * `texture` - The texture's size, in physical pixels.
/// * `scale` - Physical pixels per logical pixel.
///
/// # Returns
///
/// The physical `(source, dest)` pair.
pub fn blit_rects(source: Rect, dest: Rect, texture: Size, scale: f32) -> (Rect, Rect) {
    shared::blit_rects(source, dest, texture, scale)
}
