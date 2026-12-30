// Software Rasterizer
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

//! # Software rasterizer
//!
//! A [`Painter`] that draws into an RGBA pixel buffer in memory, with no window and no GPU.  The
//! [`HeadlessBackend`](super::headless::HeadlessBackend) uses it to answer
//! [`Backend::render_to_image`](super::Backend::render_to_image), so an application can export a
//! `Widget` as a picture on a machine with no display.
//!
//! It draws fills, rectangles, lines, dithers, washes, and meshes
//! ([`draw_mesh`](Painter::draw_mesh), by the same rules as `SDL`'s software renderer, so a mesh
//! drawn here matches one drawn by `pushrod-sdl2` or `pushrod-sdl3`).  It has no fonts and no
//! image decoder,
//! so [`text`](Painter::text) and [`image`](Painter::image) measure as the
//! [`RecordingPainter`](super::headless::RecordingPainter) does but draw nothing.  Use a backend
//! with a real painter (such as `pushrod-sdl2`'s) when the picture must show text and images.

use super::mesh::{self, MeshTextures};
use crate::color::Color;
use crate::error::Error;
use crate::geometry::{Point, Rect, Size, sanitize_scale, to_physical_size};
use crate::paint::{CachePolicy, MeshTexture, MeshVertex, Painter, TextStyle};

/// The most bytes a [`RasterPainter`] surface may hold (1 GiB, about 16384 x 16384 pixels).
pub const MAX_BYTES: usize = 1 << 30;

/// A [`Painter`] over an RGBA buffer, in logical coordinates scaled to physical pixels.
#[derive(Debug)]
pub struct RasterPainter {
    /// Width in physical pixels.
    width: u32,
    /// Height in physical pixels.
    height: u32,
    /// Physical pixels per logical pixel.
    scale: f32,
    /// `width * height * 4` bytes, R, G, B, A, starting transparent.
    rgba: Vec<u8>,
    /// The clip in physical pixels (`x0, y0, x1, y1`, end exclusive), or `None` for no limit.
    clip: Option<(i64, i64, i64, i64)>,
    /// The mesh textures this painter draws with.
    meshes: MeshTextures,
}

impl RasterPainter {
    /// Creates a transparent surface.
    ///
    /// # Arguments
    ///
    /// * `size` - The surface's size in logical pixels.
    /// * `scale` - Physical pixels per logical pixel; an unusable scale counts as `1.0`.
    ///
    /// # Returns
    ///
    /// The painter, with a surface of [`to_physical_size`] pixels.
    ///
    /// # Errors
    ///
    /// [`Error::Backend`] when the surface would hold more than [`MAX_BYTES`] bytes, or the byte
    /// count overflows, so a huge `scale` fails instead of aborting on allocation.
    pub fn new(size: Size, scale: f32) -> Result<Self, Error> {
        let scale = sanitize_scale(scale);
        let physical = to_physical_size(size, scale);
        let bytes = (physical.w as usize)
            .checked_mul(physical.h as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .filter(|bytes| *bytes <= MAX_BYTES)
            .ok_or_else(|| Error::backend("the picture is too large"))?;

        Ok(Self {
            width: physical.w,
            height: physical.h,
            scale,
            rgba: vec![0; bytes],
            clip: None,
            meshes: MeshTextures::default(),
        })
    }

    /// Hands the painter the mesh textures a backend keeps across paints.
    ///
    /// # Arguments
    ///
    /// * `meshes` - The textures.
    ///
    /// # Returns
    ///
    /// The painter, for chaining.
    #[must_use]
    pub(crate) fn with_mesh_textures(mut self, meshes: MeshTextures) -> Self {
        self.meshes = meshes;
        self
    }

    /// Takes back the mesh textures, with any made, changed, or freed while painting.
    ///
    /// # Returns
    ///
    /// The textures; the painter is left with none.
    pub(crate) fn take_mesh_textures(&mut self) -> MeshTextures {
        std::mem::take(&mut self.meshes)
    }

    /// Consumes the painter and returns what it drew.
    ///
    /// # Returns
    ///
    /// The width and height in physical pixels, and the straight RGBA bytes.
    pub fn finish(self) -> (u32, u32, Vec<u8>) {
        (self.width, self.height, self.rgba)
    }

    /// Converts a logical rectangle to physical pixel edges, `(x0, y0, x1, y1)`.
    ///
    /// # Arguments
    ///
    /// * `r` - The rectangle in logical pixels.
    ///
    /// # Returns
    ///
    /// The edges, rounded to the nearest physical pixel.
    fn physical(&self, r: Rect) -> (i64, i64, i64, i64) {
        let s = f64::from(self.scale);
        let edge = |v: i64| (v as f64 * s).round() as i64;

        (
            edge(i64::from(r.x)),
            edge(i64::from(r.y)),
            edge(i64::from(r.x) + i64::from(r.w)),
            edge(i64::from(r.y) + i64::from(r.h)),
        )
    }

    /// Sets or blends one physical pixel, inside the surface and the clip.
    ///
    /// # Arguments
    ///
    /// * `x` - The column.
    /// * `y` - The row.
    /// * `color` - The color.
    /// * `blend` - `true` to blend by the color's alpha; `false` to replace the pixel.
    fn put(&mut self, x: i64, y: i64, color: Color, blend: bool) {
        if x < 0 || y < 0 || x >= i64::from(self.width) || y >= i64::from(self.height) {
            return;
        }

        if let Some((x0, y0, x1, y1)) = self.clip
            && (x < x0 || y < y0 || x >= x1 || y >= y1)
        {
            return;
        }

        let at = (y as usize * self.width as usize + x as usize) * 4;
        let pixel = &mut self.rgba[at..at + 4];

        if !blend || color.a == 255 {
            pixel.copy_from_slice(&[color.r, color.g, color.b, color.a]);

            return;
        }

        // Source-over, in straight alpha.
        let sa = u32::from(color.a);
        let da = u32::from(pixel[3]);
        let out_a = sa * 255 + da * (255 - sa);

        if out_a == 0 {
            return;
        }

        let mix = |s: u8, d: u8| {
            ((u32::from(s) * sa * 255 + u32::from(d) * da * (255 - sa)) / out_a).min(255) as u8
        };

        pixel[0] = mix(color.r, pixel[0]);
        pixel[1] = mix(color.g, pixel[1]);
        pixel[2] = mix(color.b, pixel[2]);
        pixel[3] = (out_a / 255).min(255) as u8;
    }

    /// Fills physical edges.
    ///
    /// # Arguments
    ///
    /// * `edges` - `(x0, y0, x1, y1)`, end exclusive.
    /// * `color` - The color.
    /// * `blend` - Whether to blend.
    fn fill_edges(&mut self, edges: (i64, i64, i64, i64), color: Color, blend: bool) {
        let (x0, y0, x1, y1) = edges;

        for y in y0.max(0)..y1.min(i64::from(self.height)) {
            for x in x0.max(0)..x1.min(i64::from(self.width)) {
                self.put(x, y, color, blend);
            }
        }
    }

    /// The thickness of a one-logical-pixel line, in physical pixels.
    ///
    /// # Returns
    ///
    /// At least one.
    fn thickness(&self) -> i64 {
        (self.scale.round() as i64).max(1)
    }

    /// Draws every other logical pixel of a rectangle, starting with the corner.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `color` - The color.
    /// * `blend` - Whether to blend.
    fn checker(&mut self, bounds: Rect, color: Color, blend: bool) {
        for y in 0..bounds.h as i32 {
            for x in 0..bounds.w as i32 {
                if (x + y) % 2 == 0 {
                    let cell = Rect::new(bounds.x + x, bounds.y + y, 1, 1);
                    let edges = self.physical(cell);

                    self.fill_edges(edges, color, blend);
                }
            }
        }
    }
}

impl mesh::Canvas for RasterPainter {
    /// Returns the surface's size.
    ///
    /// # Returns
    ///
    /// The width and height in physical pixels.
    fn extent(&self) -> (i64, i64) {
        (i64::from(self.width), i64::from(self.height))
    }

    /// Blends a color over one pixel, inside the surface and the clip.
    ///
    /// # Arguments
    ///
    /// * `x` - The column.
    /// * `y` - The row.
    /// * `color` - The color.
    fn blend(&mut self, x: i64, y: i64, color: Color) {
        self.put(x, y, color, true);
    }
}

impl Painter for RasterPainter {
    /// Returns the policy of a rasterizer.
    ///
    /// # Returns
    ///
    /// [`CachePolicy::DirectDraw`].
    fn cache_policy(&self) -> CachePolicy {
        CachePolicy::DirectDraw
    }

    /// Returns the scale factor of the surface.
    ///
    /// # Returns
    ///
    /// The scale given to [`RasterPainter::new`].
    fn scale_factor(&self) -> f32 {
        self.scale
    }

    /// Replaces every pixel with a color.
    ///
    /// # Arguments
    ///
    /// * `color` - The color.
    fn fill(&mut self, color: Color) {
        self.fill_edges(
            (0, 0, i64::from(self.width), i64::from(self.height)),
            color,
            false,
        );
    }

    /// Replaces the pixels of a rectangle with a color.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `color` - The color.
    fn fill_rect(&mut self, bounds: Rect, color: Color) {
        let edges = self.physical(bounds);

        self.fill_edges(edges, color, false);
    }

    /// Draws a one-pixel rectangle outline.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `color` - The line color.
    fn rect(&mut self, bounds: Rect, color: Color) {
        if bounds.w == 0 || bounds.h == 0 {
            return;
        }

        let (x0, y0, x1, y1) = self.physical(bounds);
        let t = self.thickness();

        self.fill_edges((x0, y0, x1, y0 + t), color, false);
        self.fill_edges((x0, y1 - t, x1, y1), color, false);
        self.fill_edges((x0, y0, x0 + t, y1), color, false);
        self.fill_edges((x1 - t, y0, x1, y1), color, false);
    }

    /// Draws a one-pixel line.
    ///
    /// # Arguments
    ///
    /// * `from` - The start point.
    /// * `to` - The end point.
    /// * `color` - The line color.
    fn line(&mut self, from: Point, to: Point, color: Color) {
        let s = f64::from(self.scale);
        let t = self.thickness();
        let (mut x, mut y) = (
            (f64::from(from.x) * s) as i64,
            (f64::from(from.y) * s) as i64,
        );
        let (x_end, y_end) = ((f64::from(to.x) * s) as i64, (f64::from(to.y) * s) as i64);
        let (dx, dy) = ((x_end - x).abs(), -(y_end - y).abs());
        let (sx, sy) = (
            if x < x_end { 1 } else { -1 },
            if y < y_end { 1 } else { -1 },
        );
        let mut err = dx + dy;

        loop {
            self.fill_edges((x, y, x + t, y + t), color, false);

            if x == x_end && y == y_end {
                break;
            }

            let doubled = 2 * err;

            if doubled >= dy {
                err += dy;
                x += sx;
            }

            if doubled <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    /// Measures text; no glyphs are drawn.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `style` - The font.
    /// * `_color` - Ignored.
    /// * `msg` - The text.
    ///
    /// # Returns
    ///
    /// Half the font size per character, at most the width of `bounds`, by the font size.
    fn text(&mut self, bounds: Rect, style: &TextStyle, _color: Color, msg: &str) -> Size {
        let width = self.text_width(style, msg).min(bounds.w);

        Size::new(width, style.font.size() as u32)
    }

    /// Returns the line height: the font size.
    ///
    /// # Arguments
    ///
    /// * `style` - The font.
    ///
    /// # Returns
    ///
    /// The font size.
    fn line_height(&mut self, style: &TextStyle) -> u32 {
        style.font.size() as u32
    }

    /// Measures text: half the font size per character.
    ///
    /// # Arguments
    ///
    /// * `style` - The font.
    /// * `msg` - The text.
    ///
    /// # Returns
    ///
    /// The width.
    fn text_width(&mut self, style: &TextStyle, msg: &str) -> u32 {
        msg.chars().count() as u32 * (style.font.size() as u32 / 2)
    }

    /// Draws nothing: this painter has no image decoder.
    ///
    /// # Arguments
    ///
    /// * `_path` - Ignored.
    /// * `_bounds` - Ignored.
    ///
    /// # Returns
    ///
    /// `Ok(())`, always.
    fn image(&mut self, _path: &str, _bounds: Rect) -> Result<(), Error> {
        Ok(())
    }

    /// Fills a rectangle with a checkerboard of two colors, `first` at the corner.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `first` - The corner pixel's color.
    /// * `second` - The other color.
    fn dither(&mut self, bounds: Rect, first: Color, second: Color) {
        self.fill_rect(bounds, second);
        self.checker(bounds, first, false);
    }

    /// Blends a color over every other pixel of a rectangle.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `color` - The color; its alpha sets the strength.
    fn dither_overlay(&mut self, bounds: Rect, color: Color) {
        self.checker(bounds, color, true);
    }

    /// Limits later drawing to a rectangle.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle, or `None` for no limit.
    fn clip(&mut self, bounds: Option<Rect>) {
        self.clip = bounds.map(|r| self.physical(r));
    }

    /// Rasterizes a mesh by the rules of `SDL`'s software renderer (see the `mesh` module),
    /// blending each pixel over what is there.
    ///
    /// # Arguments
    ///
    /// * `vertices` - The corners.
    /// * `indices` - Three per triangle.
    /// * `texture` - The texture, or `None`.
    ///
    /// # Returns
    ///
    /// `Ok(())` once drawn.
    ///
    /// # Errors
    ///
    /// [`Error::Texture`] for a mesh that cannot be drawn or an unknown texture; nothing is
    /// drawn then.
    fn draw_mesh(
        &mut self,
        vertices: &[MeshVertex],
        indices: &[u32],
        texture: Option<MeshTexture>,
    ) -> Result<(), Error> {
        mesh::check_mesh(vertices, indices)?;

        let meshes = std::mem::take(&mut self.meshes);
        let scale = self.scale;
        let pixels = texture.map(|t| meshes.get(t)).transpose();
        let result = pixels.map(|pixels| mesh::draw(self, scale, vertices, indices, pixels));

        self.meshes = meshes;

        result
    }

    /// Keeps a new mesh texture in memory.
    ///
    /// # Arguments
    ///
    /// * `size` - Its size.
    /// * `rgba` - Its pixels.
    ///
    /// # Returns
    ///
    /// The texture.
    ///
    /// # Errors
    ///
    /// [`Error::Texture`] for an empty size or the wrong number of bytes.
    fn create_mesh_texture(&mut self, size: Size, rgba: &[u8]) -> Result<MeshTexture, Error> {
        self.meshes.create(size, rgba)
    }

    /// Replaces part of a mesh texture.
    ///
    /// # Arguments
    ///
    /// * `texture` - The texture.
    /// * `area` - The part to replace.
    /// * `rgba` - The new pixels.
    ///
    /// # Returns
    ///
    /// `Ok(())` once replaced.
    ///
    /// # Errors
    ///
    /// [`Error::Texture`] for an unknown texture, an area outside it, or the wrong number of
    /// bytes.
    fn update_mesh_texture(
        &mut self,
        texture: MeshTexture,
        area: Rect,
        rgba: &[u8],
    ) -> Result<(), Error> {
        self.meshes.update(texture, area, rgba)
    }

    /// Frees a mesh texture.
    ///
    /// # Arguments
    ///
    /// * `texture` - The texture.
    fn free_mesh_texture(&mut self, texture: MeshTexture) {
        self.meshes.free(texture);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(p: &RasterPainter, x: usize, y: usize) -> [u8; 4] {
        let at = (y * p.width as usize + x) * 4;

        p.rgba[at..at + 4].try_into().unwrap()
    }

    #[test]
    fn a_new_surface_is_transparent_and_scaled() {
        let p = RasterPainter::new(Size::new(3, 2), 2.0).unwrap();

        assert_eq!((p.width, p.height), (6, 4));
        assert!(p.rgba.iter().all(|b| *b == 0));
    }

    #[test]
    fn an_enormous_surface_is_an_error_not_an_allocation() {
        assert!(RasterPainter::new(Size::new(100, 100), 1.0e6).is_err());
        assert!(RasterPainter::new(Size::new(u32::MAX, u32::MAX), 1.0).is_err());
    }

    #[test]
    fn fill_rect_covers_scaled_pixels_only() {
        let mut p = RasterPainter::new(Size::new(4, 4), 2.0).unwrap();

        p.fill_rect(Rect::new(1, 1, 1, 1), Color::RGB(9, 8, 7));

        assert_eq!(pixel(&p, 2, 2), [9, 8, 7, 255]);
        assert_eq!(pixel(&p, 3, 3), [9, 8, 7, 255]);
        assert_eq!(pixel(&p, 1, 1), [0, 0, 0, 0]);
        assert_eq!(pixel(&p, 4, 4), [0, 0, 0, 0]);
    }

    #[test]
    fn the_clip_limits_drawing() {
        let mut p = RasterPainter::new(Size::new(4, 4), 1.0).unwrap();

        p.clip(Some(Rect::new(0, 0, 2, 2)));
        p.fill(Color::WHITE);
        p.clip(None);

        assert_eq!(pixel(&p, 1, 1), [255, 255, 255, 255]);
        assert_eq!(pixel(&p, 2, 2), [0, 0, 0, 0]);
    }

    #[test]
    fn rect_draws_an_outline() {
        let mut p = RasterPainter::new(Size::new(4, 4), 1.0).unwrap();

        p.rect(Rect::new(0, 0, 4, 4), Color::BLACK);

        assert_eq!(pixel(&p, 0, 2), [0, 0, 0, 255]);
        assert_eq!(pixel(&p, 3, 3), [0, 0, 0, 255]);
        assert_eq!(pixel(&p, 1, 1), [0, 0, 0, 0]);
    }

    #[test]
    fn line_reaches_both_ends() {
        let mut p = RasterPainter::new(Size::new(5, 5), 1.0).unwrap();

        p.line(Point::new(0, 0), Point::new(4, 4), Color::BLACK);

        assert_eq!(pixel(&p, 0, 0)[3], 255);
        assert_eq!(pixel(&p, 2, 2)[3], 255);
        assert_eq!(pixel(&p, 4, 4)[3], 255);
        assert_eq!(pixel(&p, 4, 0)[3], 0);
    }

    #[test]
    fn dither_alternates_from_the_corner() {
        let mut p = RasterPainter::new(Size::new(2, 2), 1.0).unwrap();

        p.dither(Rect::new(0, 0, 2, 2), Color::WHITE, Color::BLACK);

        assert_eq!(pixel(&p, 0, 0), [255, 255, 255, 255]);
        assert_eq!(pixel(&p, 1, 0), [0, 0, 0, 255]);
        assert_eq!(pixel(&p, 1, 1), [255, 255, 255, 255]);
    }

    #[test]
    fn dither_overlay_blends_over_what_is_there() {
        let mut p = RasterPainter::new(Size::new(2, 1), 1.0).unwrap();

        p.fill(Color::WHITE);
        p.dither_overlay(Rect::new(0, 0, 2, 1), Color::RGBA(0, 0, 0, 128));

        let blended = pixel(&p, 0, 0);

        assert!(blended[0] > 100 && blended[0] < 140);
        assert_eq!(blended[3], 255);
        assert_eq!(pixel(&p, 1, 0), [255, 255, 255, 255]);
    }

    /// A square of two triangles from `(x, y)` to `(x + side, y + side)`, white, textured from
    /// corner to corner.
    fn square(x: f32, y: f32, side: f32) -> (Vec<MeshVertex>, Vec<u32>) {
        use crate::geometry::vector;

        let corner = |dx: f32, dy: f32| {
            MeshVertex::new(
                vector(x + dx * side, y + dy * side),
                Color::WHITE,
                vector(dx, dy),
            )
        };

        (
            vec![
                corner(0.0, 0.0),
                corner(1.0, 0.0),
                corner(1.0, 1.0),
                corner(0.0, 1.0),
            ],
            vec![0, 1, 2, 0, 2, 3],
        )
    }

    #[test]
    fn a_mesh_is_drawn_and_stays_inside_the_clip() {
        let mut p = RasterPainter::new(Size::new(6, 6), 1.0).unwrap();
        let (vertices, indices) = square(-2.0, -2.0, 10.0);

        p.clip(Some(Rect::new(1, 1, 3, 3)));
        p.draw_mesh(&vertices, &indices, None).unwrap();

        assert_eq!(pixel(&p, 1, 1), [255, 255, 255, 255]);
        assert_eq!(pixel(&p, 3, 3), [255, 255, 255, 255]);
        assert_eq!(pixel(&p, 0, 0), [0, 0, 0, 0]);
        assert_eq!(pixel(&p, 4, 4), [0, 0, 0, 0]);
    }

    #[test]
    fn a_textured_mesh_shows_its_texture_and_the_texture_can_change() {
        let mut p = RasterPainter::new(Size::new(2, 2), 1.0).unwrap();
        let (vertices, indices) = square(0.0, 0.0, 2.0);
        let texture = p.create_mesh_texture(Size::new(2, 2), &[9; 16]).unwrap();

        p.update_mesh_texture(texture, Rect::new(1, 1, 1, 1), &[1, 2, 3, 255])
            .unwrap();
        p.draw_mesh(&vertices, &indices, Some(texture)).unwrap();

        assert_eq!(pixel(&p, 1, 1), [1, 2, 3, 255]);
        assert_ne!(pixel(&p, 0, 0), [0, 0, 0, 0]);

        p.free_mesh_texture(texture);

        assert!(p.draw_mesh(&vertices, &indices, Some(texture)).is_err());
    }

    #[test]
    fn a_bad_mesh_draws_nothing() {
        let mut p = RasterPainter::new(Size::new(2, 2), 1.0).unwrap();
        let (vertices, _) = square(0.0, 0.0, 2.0);

        assert!(p.draw_mesh(&vertices, &[0, 1, 9], None).is_err());
        assert!(p.draw_mesh(&vertices, &[0, 1], None).is_err());
        assert!(p.rgba.iter().all(|b| *b == 0));
    }
}
