// Mesh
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

//! # Mesh
//!
//! What the headless painters need to draw [`Painter::draw_mesh`](crate::paint::Painter::draw_mesh)
//! meshes: the checks every mesh call makes, the mesh textures kept in memory, and the software
//! triangle rasterizer.
//!
//! The rasterizer follows the rules of `SDL`'s software renderer, so a mesh drawn headless matches
//! the same mesh drawn by `pushrod-sdl2` or `pushrod-sdl3`:
//!
//! * each corner lands on a whole physical pixel (its position times the scale, cut toward zero);
//! * a pixel is drawn when its center is inside the triangle, and a center on an edge belongs to
//!   the triangle only for a top or left edge, so two triangles sharing an edge never both draw
//!   a pixel;
//! * colors are blended across the triangle by the barycentric weights of the pixel center, in
//!   whole numbers;
//! * a texture gives the texel nearest the blended texture coordinate, multiplied by the color.

use crate::color::Color;
use crate::error::Error;
use crate::geometry::{Rect, Size};
use crate::paint::{MeshTexture, MeshVertex};
use std::collections::HashMap;

/// The farthest a corner may be from the surface, in physical pixels, before it is pulled in.
/// Keeps every product of the rasterizer inside `i128` with room to spare.
const FAR: f64 = 16_777_216.0;

/// Checks a mesh before it is drawn.
///
/// # Arguments
///
/// * `vertices` - The corners.
/// * `indices` - Three per triangle.
///
/// # Returns
///
/// `Ok(())` when the mesh can be drawn.
///
/// # Errors
///
/// [`Error::Texture`] when the number of indices is not a multiple of three, an index is past the
/// end of `vertices`, or a position or texture coordinate is not finite.
pub(crate) fn check_mesh(vertices: &[MeshVertex], indices: &[u32]) -> Result<(), Error> {
    if !indices.len().is_multiple_of(3) {
        return Err(Error::texture(format!(
            "a mesh needs three indices per triangle, not {}",
            indices.len()
        )));
    }

    if let Some(index) = indices.iter().find(|i| **i as usize >= vertices.len()) {
        return Err(Error::texture(format!(
            "mesh index {index} is past the last of {} vertices",
            vertices.len()
        )));
    }

    if vertices
        .iter()
        .any(|v| !v.position.is_finite() || !v.uv.is_finite())
    {
        return Err(Error::texture(
            "a mesh vertex has a position or texture coordinate that is not a finite number",
        ));
    }

    Ok(())
}

/// Checks that RGBA pixels fill an area exactly.
///
/// # Arguments
///
/// * `size` - The area's size; neither side may be zero.
/// * `rgba` - Four bytes per pixel.
///
/// # Returns
///
/// `Ok(())` when they match.
///
/// # Errors
///
/// [`Error::Texture`] for an empty size or the wrong number of bytes.
pub(crate) fn check_pixels(size: Size, rgba: &[u8]) -> Result<(), Error> {
    if size.w == 0 || size.h == 0 {
        return Err(Error::texture("a mesh texture cannot be empty"));
    }

    let expected = (size.w as usize)
        .checked_mul(size.h as usize)
        .and_then(|pixels| pixels.checked_mul(4));

    if expected != Some(rgba.len()) {
        return Err(Error::texture(format!(
            "a {}x{} mesh texture needs {} bytes of RGBA, not {}",
            size.w,
            size.h,
            expected.map_or_else(|| String::from("too many"), |bytes| bytes.to_string()),
            rgba.len()
        )));
    }

    Ok(())
}

/// One mesh texture held in memory.
#[derive(Debug, Clone)]
pub(crate) struct MeshPixels {
    /// The size in pixels.
    pub(crate) size: Size,
    /// Four bytes per pixel, R, G, B, straight A, row by row.
    pub(crate) rgba: Vec<u8>,
}

impl MeshPixels {
    /// Returns the texel at a column and row, which must be inside the texture.
    ///
    /// # Arguments
    ///
    /// * `x` - The column.
    /// * `y` - The row.
    ///
    /// # Returns
    ///
    /// The texel's color.
    fn texel(&self, x: usize, y: usize) -> Color {
        let at = (y * self.size.w as usize + x) * 4;
        let p = &self.rgba[at..at + 4];

        Color::RGBA(p[0], p[1], p[2], p[3])
    }
}

/// The mesh textures of a headless backend, kept across paints.
#[derive(Debug, Default, Clone)]
pub(crate) struct MeshTextures {
    /// The number the next texture gets; numbers are never reused.
    last: u64,
    /// The textures, by number.
    textures: HashMap<u64, MeshPixels>,
}

impl MeshTextures {
    /// Keeps a new texture.
    ///
    /// # Arguments
    ///
    /// * `size` - Its size.
    /// * `rgba` - Its pixels.
    ///
    /// # Returns
    ///
    /// Its handle.
    ///
    /// # Errors
    ///
    /// As [`check_pixels`].
    pub(crate) fn create(&mut self, size: Size, rgba: &[u8]) -> Result<MeshTexture, Error> {
        check_pixels(size, rgba)?;

        self.last += 1;
        self.textures.insert(
            self.last,
            MeshPixels {
                size,
                rgba: rgba.to_vec(),
            },
        );

        Ok(MeshTexture::from_id(self.last))
    }

    /// Replaces part of a texture.
    ///
    /// # Arguments
    ///
    /// * `texture` - The texture.
    /// * `area` - The part, inside the texture.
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
    pub(crate) fn update(
        &mut self,
        texture: MeshTexture,
        area: Rect,
        rgba: &[u8],
    ) -> Result<(), Error> {
        let pixels = self
            .textures
            .get_mut(&texture.id())
            .ok_or_else(|| unknown(texture))?;

        check_area(pixels.size, area)?;
        check_pixels(Size::new(area.w, area.h), rgba)?;

        let (row, width) = (area.w as usize * 4, pixels.size.w as usize);

        for (y, line) in rgba.chunks_exact(row).enumerate() {
            let at = ((area.y as usize + y) * width + area.x as usize) * 4;

            pixels.rgba[at..at + row].copy_from_slice(line);
        }

        Ok(())
    }

    /// Frees a texture; an unknown one is ignored.
    ///
    /// # Arguments
    ///
    /// * `texture` - The texture.
    pub(crate) fn free(&mut self, texture: MeshTexture) {
        self.textures.remove(&texture.id());
    }

    /// Returns a texture's pixels.
    ///
    /// # Arguments
    ///
    /// * `texture` - The texture.
    ///
    /// # Returns
    ///
    /// The pixels.
    ///
    /// # Errors
    ///
    /// [`Error::Texture`] for an unknown texture.
    pub(crate) fn get(&self, texture: MeshTexture) -> Result<&MeshPixels, Error> {
        self.textures
            .get(&texture.id())
            .ok_or_else(|| unknown(texture))
    }

    /// Returns how many textures are kept.
    ///
    /// # Returns
    ///
    /// The count.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.textures.len()
    }
}

/// The error for a texture that was never made, or was freed.
///
/// # Arguments
///
/// * `texture` - The texture.
///
/// # Returns
///
/// An [`Error::Texture`].
fn unknown(texture: MeshTexture) -> Error {
    Error::texture(format!("mesh texture {} is unknown", texture.id()))
}

/// Checks that an area is inside a texture and not empty.
///
/// # Arguments
///
/// * `size` - The texture's size.
/// * `area` - The area.
///
/// # Returns
///
/// `Ok(())` when it fits.
///
/// # Errors
///
/// [`Error::Texture`] when it is empty or reaches outside.
fn check_area(size: Size, area: Rect) -> Result<(), Error> {
    let fits = area.x >= 0
        && area.y >= 0
        && area.w > 0
        && area.h > 0
        && u64::from(area.x as u32) + u64::from(area.w) <= u64::from(size.w)
        && u64::from(area.y as u32) + u64::from(area.h) <= u64::from(size.h);

    if fits {
        Ok(())
    } else {
        Err(Error::texture(format!(
            "the area {}x{} at {},{} is not inside the {}x{} mesh texture",
            area.w, area.h, area.x, area.y, size.w, size.h
        )))
    }
}

/// A surface a mesh can be drawn on.
pub(crate) trait Canvas {
    /// Returns the surface's size in physical pixels.
    ///
    /// # Returns
    ///
    /// The width and height.
    fn extent(&self) -> (i64, i64);

    /// Blends a color over one pixel, inside the surface and its clip.
    ///
    /// # Arguments
    ///
    /// * `x` - The column.
    /// * `y` - The row.
    /// * `color` - The straight-alpha color.
    fn blend(&mut self, x: i64, y: i64, color: Color);
}

/// A mesh corner as the backends hand it to `SDL`: its position in physical pixels.
#[derive(Debug, Clone, Copy)]
struct Scaled {
    /// The column, in physical pixels.
    x: f32,
    /// The row, in physical pixels.
    y: f32,
    /// The color.
    color: Color,
    /// The texture coordinate across.
    u: f32,
    /// The texture coordinate down.
    v: f32,
}

impl Scaled {
    /// Scales a mesh corner to physical pixels, pulled in from far away as the backends do.
    ///
    /// # Arguments
    ///
    /// * `vertex` - The corner.
    /// * `scale` - Physical pixels per logical pixel.
    ///
    /// # Returns
    ///
    /// The corner in physical pixels.
    fn new(vertex: &MeshVertex, scale: f32) -> Self {
        let far = FAR as f32;

        Self {
            x: (vertex.position.x * scale).clamp(-far, far),
            y: (vertex.position.y * scale).clamp(-far, far),
            color: vertex.color,
            u: vertex.uv.x,
            v: vertex.uv.y,
        }
    }
}

/// Cuts a float toward zero, as `SDL`'s `(int)` cast does, pulled in from far away.
///
/// # Arguments
///
/// * `value` - The value.
///
/// # Returns
///
/// The whole number.
fn cut(value: f32) -> i64 {
    f64::from(value).clamp(-FAR, FAR) as i64
}

/// Draws a mesh that [`check_mesh`] passed, as `SDL`'s software renderer draws it.
///
/// Like `SDL`, two triangles in a row that share an edge and make a rectangle with sides along
/// the axes, in one color, are drawn as that rectangle: filled, or copied from the texture.
/// Every other triangle is rasterized.
///
/// # Arguments
///
/// * `canvas` - Where to draw.
/// * `scale` - Physical pixels per logical pixel.
/// * `vertices` - The corners.
/// * `indices` - Three per triangle.
/// * `texture` - The texture, or `None` for plain colors.
pub(crate) fn draw(
    canvas: &mut dyn Canvas,
    scale: f32,
    vertices: &[MeshVertex],
    indices: &[u32],
    texture: Option<&MeshPixels>,
) {
    let corners: Vec<Scaled> = vertices.iter().map(|v| Scaled::new(v, scale)).collect();
    let at = |i: u32| corners[i as usize];
    let mut previous: Option<[u32; 3]> = None;

    for &current in indices.as_chunks::<3>().0 {
        let Some(before) = previous else {
            previous = Some(current);
            continue;
        };

        match rectangle(&corners, before, current, texture.is_some()) {
            Some((a, b)) => {
                quad(canvas, at(a), at(b), at(current[0]).color, texture);
                previous = None;
            }
            None => {
                triangle(canvas, before.map(at), texture);
                previous = Some(current);
            }
        }
    }

    if let Some(last) = previous {
        triangle(canvas, last.map(at), texture);
    }
}

/// Returns whether two triangles make a rectangle that `SDL` draws whole, and if so its
/// upper left-hand and lower right-hand corners.
///
/// # Arguments
///
/// * `corners` - Every corner, in physical pixels.
/// * `before` - The earlier triangle.
/// * `current` - The later triangle.
/// * `textured` - Whether the mesh has a texture, whose coordinates across must then lie
///   between `0` and `1`.
///
/// # Returns
///
/// The indices of the two opposite corners, or `None` to draw the triangles one by one.
fn rectangle(
    corners: &[Scaled],
    before: [u32; 3],
    current: [u32; 3],
    textured: bool,
) -> Option<(u32, u32)> {
    let shared = before.iter().filter(|p| current.contains(p)).count();

    if shared != 2 {
        return None;
    }

    let at = |i: u32| corners[i as usize];
    let [k0, k1, k2] = current;
    let (p0, p1, p2) = (at(k0), at(k1), at(k2));
    let a = if p0.x <= p1.x && p0.y <= p1.y {
        if p0.x <= p2.x && p0.y <= p2.y { k0 } else { k2 }
    } else if p1.x <= p2.x && p1.y <= p2.y {
        k1
    } else {
        k2
    };
    let b = if p0.x >= p1.x && p0.y >= p1.y {
        if p0.x >= p2.x && p0.y >= p2.y { k0 } else { k2 }
    } else if p1.x >= p2.x && p1.y >= p2.y {
        k1
    } else {
        k2
    };
    let other = |three: [u32; 3]| {
        three
            .into_iter()
            .find(|k| *k != a && *k != b)
            .unwrap_or(three[2])
    };
    let (c, c2) = (other(current), other(before));
    let (pa, pb) = (at(a), at(b));
    let square = |pc: Scaled| (pa.x == pc.x && pb.y == pc.y) || (pa.y == pc.y && pb.x == pc.x);

    if !square(at(c)) || !square(at(c2)) {
        return None;
    }

    if [b, c, c2].iter().any(|k| at(*k).color != pa.color) {
        return None;
    }

    if textured
        && [a, b, c, c2]
            .iter()
            .any(|k| !(0.0..=1.0).contains(&at(*k).u))
    {
        return None;
    }

    Some((a, b))
}

/// Draws a rectangle of a mesh as `SDL` does: copied from the part of the texture its corners
/// name, nearest texel, or filled with its color when it has no texture or names no texels.
///
/// # Arguments
///
/// * `canvas` - Where to draw.
/// * `a` - The upper left-hand corner.
/// * `b` - The lower right-hand corner.
/// * `color` - The rectangle's color.
/// * `texture` - The texture, or `None`.
fn quad(canvas: &mut dyn Canvas, a: Scaled, b: Scaled, color: Color, texture: Option<&MeshPixels>) {
    let (x, y) = (cut(a.x), cut(a.y));
    let (w, h) = (cut(b.x - a.x), cut(b.y - a.y));
    let source = texture.map(|pixels| {
        let (tw, th) = (pixels.size.w as f32, pixels.size.h as f32);
        let (sx, sy) = (cut(a.u * tw), cut(a.v * th));

        (
            pixels,
            sx,
            sy,
            cut(b.u * tw - sx as f32),
            cut(b.v * th - sy as f32),
        )
    });

    match source {
        Some((pixels, sx, sy, sw, sh)) if sw != 0 && sh != 0 => {
            if w <= 0 || h <= 0 {
                return;
            }

            // A negative width or height flips the copy.
            let pick = |start: i64, length: i64, i: i64, across: i64, last: u32| {
                let step = (2 * i + 1) * length.abs() / (2 * across);
                let offset = if length < 0 {
                    length.abs() - 1 - step
                } else {
                    step
                };
                let first = if length < 0 { start + length } else { start };

                (first + offset).clamp(0, i64::from(last) - 1) as usize
            };

            for row in 0..h {
                let ty = pick(sy, sh, row, h, pixels.size.h);

                for column in 0..w {
                    let tx = pick(sx, sw, column, w, pixels.size.w);

                    canvas.blend(x + column, y + row, modulate(pixels.texel(tx, ty), color));
                }
            }
        }
        _ => {
            if b.x - a.x == 0.0 || b.y - a.y == 0.0 {
                return;
            }

            for row in y..y + h.max(1) {
                for column in x..x + w.max(1) {
                    canvas.blend(column, row, color);
                }
            }
        }
    }
}

/// A triangle corner in physical pixels, doubled so a pixel's center is a whole number.
#[derive(Debug, Clone, Copy)]
struct Corner {
    /// Twice the column.
    x: i64,
    /// Twice the row.
    y: i64,
}

impl Corner {
    /// Puts a corner on its whole physical pixel, cutting toward zero as `SDL` does.
    ///
    /// # Arguments
    ///
    /// * `p` - The corner in physical pixels.
    ///
    /// # Returns
    ///
    /// The corner.
    fn new(p: &Scaled) -> Self {
        Self {
            x: cut(p.x) * 2,
            y: cut(p.y) * 2,
        }
    }
}

/// Returns the cross product of `b - a` and `(cx, cy) - a`: twice the signed area of the
/// triangle, positive when it turns clockwise on screen.
///
/// # Arguments
///
/// * `a` - The first corner.
/// * `b` - The second corner.
/// * `cx` - The third point's doubled column.
/// * `cy` - The third point's doubled row.
///
/// # Returns
///
/// The cross product.
fn cross(a: Corner, b: Corner, cx: i64, cy: i64) -> i64 {
    (b.x - a.x) * (cy - a.y) - (b.y - a.y) * (cx - a.x)
}

/// Returns whether the edge from `a` to `b` is a top or left edge, whose pixel centers belong to
/// the triangle.
///
/// # Arguments
///
/// * `a` - The edge's start.
/// * `b` - The edge's end.
/// * `clockwise` - Whether the triangle turns clockwise.
///
/// # Returns
///
/// `true` for a top or left edge.
fn top_left(a: Corner, b: Corner, clockwise: bool) -> bool {
    if clockwise {
        (a.y == b.y && a.x < b.x) || b.y < a.y
    } else {
        (a.y == b.y && b.x < a.x) || a.y < b.y
    }
}

/// Rasterizes one triangle.
///
/// # Arguments
///
/// * `canvas` - Where to draw.
/// * `corners` - The triangle's corners, in physical pixels.
/// * `texture` - The texture, or `None` for plain colors.
fn triangle(canvas: &mut dyn Canvas, corners: [Scaled; 3], texture: Option<&MeshPixels>) {
    let [d0, d1, d2] = corners.map(|p| Corner::new(&p));
    let signed = cross(d0, d1, d2.x, d2.y);

    if signed == 0 {
        return;
    }

    let clockwise = signed > 0;
    let area = i128::from(signed.abs());
    let sign = if clockwise { 1 } else { -1 };
    let bias = |a, b| if top_left(a, b, clockwise) { 0 } else { -1 };
    let (bias0, bias1, bias2) = (bias(d1, d2), bias(d2, d0), bias(d0, d1));
    let (width, height) = canvas.extent();
    let x0 = (d0.x.min(d1.x).min(d2.x) / 2).max(0);
    let x1 = (d0.x.max(d1.x).max(d2.x) / 2).min(width);
    let y0 = (d0.y.min(d1.y).min(d2.y) / 2).max(0);
    let y1 = (d0.y.max(d1.y).max(d2.y) / 2).min(height);
    let colors = corners.map(|p| p.color);
    let texels = texture.map(|pixels| (pixels, texels(corners, pixels.size)));

    for y in y0..y1 {
        for x in x0..x1 {
            let (sx, sy) = (x * 2 + 1, y * 2 + 1);
            let w0 = sign * cross(d1, d2, sx, sy);
            let w1 = sign * cross(d2, d0, sx, sy);
            let w2 = sign * cross(d0, d1, sx, sy);

            if w0 + bias0 < 0 || w1 + bias1 < 0 || w2 + bias2 < 0 {
                continue;
            }

            let weights = [i128::from(w0), i128::from(w1), i128::from(w2)];
            let mix = |channel: fn(&Color) -> u8| {
                let sum: i128 = weights
                    .iter()
                    .zip(&colors)
                    .map(|(w, c)| w * i128::from(channel(c)))
                    .sum();

                (sum / area).clamp(0, 255) as u8
            };
            let color = Color::RGBA(mix(|c| c.r), mix(|c| c.g), mix(|c| c.b), mix(|c| c.a));
            let color = match texels {
                Some((pixels, [s0, s1, s2])) => {
                    let along = |a: i64, b: i64, c: i64| {
                        (weights[0] * i128::from(a - c)
                            + weights[1] * i128::from(b - c)
                            + i128::from(c) * area)
                            / area
                    };
                    let tx = along(s0.0, s1.0, s2.0).clamp(0, i128::from(pixels.size.w) - 1);
                    let ty = along(s0.1, s1.1, s2.1).clamp(0, i128::from(pixels.size.h) - 1);

                    modulate(pixels.texel(tx as usize, ty as usize), color)
                }
                None => color,
            };

            canvas.blend(x, y, color);
        }
    }
}

/// The texel corners of a triangle, as `SDL` takes them: each coordinate times the texture's
/// size, cut to a whole texel, and pulled in from the far edge of the part of the texture the
/// triangle covers, so a coordinate of `1.0` gives the last texel and not one past it.
///
/// # Arguments
///
/// * `corners` - The triangle's corners.
/// * `size` - The texture's size.
///
/// # Returns
///
/// The three texel corners.
fn texels(corners: [Scaled; 3], size: Size) -> [(i64, i64); 3] {
    let mut s = corners.map(|p| (cut(p.u * size.w as f32), cut(p.v * size.h as f32)));
    let (min_x, max_x) = (
        s.iter().map(|p| p.0).min().unwrap_or(0),
        s.iter().map(|p| p.0).max().unwrap_or(0),
    );
    let (min_y, max_y) = (
        s.iter().map(|p| p.1).min().unwrap_or(0),
        s.iter().map(|p| p.1).max().unwrap_or(0),
    );

    for p in &mut s {
        if max_x > min_x && p.0 == max_x {
            p.0 -= 1;
        }

        if max_y > min_y && p.1 == max_y {
            p.1 -= 1;
        }
    }

    s
}

/// Multiplies a texel by a color, channel by channel.
///
/// # Arguments
///
/// * `texel` - The texture's color.
/// * `by` - The mesh's color there.
///
/// # Returns
///
/// The product.
fn modulate(texel: Color, by: Color) -> Color {
    let times = |a: u8, b: u8| ((u16::from(a) * u16::from(b)) / 255) as u8;

    Color::RGBA(
        times(texel.r, by.r),
        times(texel.g, by.g),
        times(texel.b, by.b),
        times(texel.a, by.a),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::vector;

    /// A surface for the tests: which pixels were drawn, and with what.
    struct Grid {
        w: i64,
        h: i64,
        pixels: HashMap<(i64, i64), Color>,
    }

    impl Canvas for Grid {
        /// Returns the grid's size.
        ///
        /// # Returns
        ///
        /// The width and height.
        fn extent(&self) -> (i64, i64) {
            (self.w, self.h)
        }

        /// Records a pixel, failing the test if it was drawn before.
        ///
        /// # Arguments
        ///
        /// * `x` - The column.
        /// * `y` - The row.
        /// * `color` - The color drawn.
        fn blend(&mut self, x: i64, y: i64, color: Color) {
            assert!(
                self.pixels.insert((x, y), color).is_none(),
                "{x},{y} drawn twice"
            );
        }
    }

    fn grid(w: i64, h: i64) -> Grid {
        Grid {
            w,
            h,
            pixels: HashMap::new(),
        }
    }

    fn at(x: f32, y: f32, color: Color) -> MeshVertex {
        MeshVertex::new(vector(x, y), color, vector(0.0, 0.0))
    }

    #[test]
    fn two_triangles_sharing_an_edge_draw_each_pixel_once() {
        let mut g = grid(8, 8);
        let v = [
            at(1.0, 1.0, Color::RED),
            at(5.0, 1.0, Color::RED),
            at(5.0, 4.0, Color::RED),
            at(1.0, 4.0, Color::RED),
        ];

        draw(&mut g, 1.0, &v, &[0, 1, 2, 0, 2, 3], None);

        assert_eq!(g.pixels.len(), 12, "a 4 by 3 rectangle");
        assert!(g.pixels.contains_key(&(1, 1)));
        assert!(g.pixels.contains_key(&(4, 3)));
        assert!(!g.pixels.contains_key(&(5, 1)));
    }

    #[test]
    fn either_winding_draws_the_same_pixels() {
        let (a, b, c) = (
            at(0.0, 0.0, Color::RED),
            at(6.0, 0.0, Color::RED),
            at(0.0, 6.0, Color::RED),
        );
        let mut clockwise = grid(8, 8);
        let mut anticlockwise = grid(8, 8);

        draw(&mut clockwise, 1.0, &[a, b, c], &[0, 1, 2], None);
        draw(&mut anticlockwise, 1.0, &[a, b, c], &[0, 2, 1], None);

        assert_eq!(clockwise.pixels, anticlockwise.pixels);
        assert!(!clockwise.pixels.is_empty());
    }

    #[test]
    fn colors_blend_across_the_triangle() {
        let mut g = grid(10, 2);
        let v = [
            at(0.0, 0.0, Color::BLACK),
            at(10.0, 0.0, Color::WHITE),
            at(10.0, 2.0, Color::WHITE),
            at(0.0, 2.0, Color::BLACK),
        ];

        draw(&mut g, 1.0, &v, &[0, 1, 2, 0, 2, 3], None);

        let left = g.pixels[&(0, 0)].r;
        let right = g.pixels[&(9, 0)].r;

        assert!(left < 30, "{left}");
        assert!(right > 225, "{right}");
    }

    #[test]
    fn a_flat_triangle_and_one_off_the_surface_draw_nothing() {
        let mut g = grid(4, 4);
        let (a, b, c) = (
            at(0.0, 0.0, Color::RED),
            at(2.0, 2.0, Color::RED),
            at(4.0, 4.0, Color::RED),
        );

        let (d, e, f) = (
            at(-9.0, -9.0, Color::RED),
            at(-5.0, -9.0, Color::RED),
            at(-5.0, -5.0, Color::RED),
        );

        draw(
            &mut g,
            1.0,
            &[a, b, c, d, e, f],
            &[0, 1, 2, 3, 4, 5, 0, 1, 0],
            None,
        );

        assert!(g.pixels.is_empty());
    }

    #[test]
    fn the_scale_multiplies_positions() {
        let mut g = grid(8, 8);
        let (a, b, c) = (
            at(0.0, 0.0, Color::RED),
            at(2.0, 0.0, Color::RED),
            at(2.0, 2.0, Color::RED),
        );

        draw(&mut g, 2.0, &[a, b, c], &[0, 1, 2], None);

        assert!(g.pixels.contains_key(&(3, 0)));
        assert!(!g.pixels.contains_key(&(4, 0)));
    }

    #[test]
    fn a_texture_is_sampled_at_the_nearest_texel_and_multiplied() {
        let pixels = MeshPixels {
            size: Size::new(2, 1),
            rgba: vec![255, 0, 0, 255, 0, 0, 255, 255],
        };
        let corner = |x: f32, y: f32, u: f32, v: f32| {
            MeshVertex::new(vector(x, y), Color::RGBA(255, 255, 255, 128), vector(u, v))
        };
        let v = [
            corner(0.0, 0.0, 0.0, 0.0),
            corner(4.0, 0.0, 1.0, 0.0),
            corner(4.0, 1.0, 1.0, 1.0),
            corner(0.0, 1.0, 0.0, 1.0),
        ];
        let mut g = grid(4, 1);

        draw(&mut g, 1.0, &v, &[0, 1, 2, 0, 2, 3], Some(&pixels));

        assert_eq!(g.pixels.len(), 4);
        assert_eq!(g.pixels[&(0, 0)], Color::RGBA(255, 0, 0, 128));
        assert_eq!(g.pixels[&(3, 0)], Color::RGBA(0, 0, 255, 128));

        // One triangle alone goes through the rasterizer, which takes the texel at the
        // corners' blend, cut toward zero: still the first one near the right-hand end.
        let mut one = grid(4, 1);

        draw(&mut one, 1.0, &v, &[0, 1, 2], Some(&pixels));

        assert_eq!(one.pixels[&(3, 0)], Color::RGBA(255, 0, 0, 128));
    }

    #[test]
    fn a_rectangle_needs_one_color_and_sides_along_the_axes() {
        // Two colors: blended by the rasterizer, not filled.
        let mut g = grid(4, 1);
        let v = [
            at(0.0, 0.0, Color::BLACK),
            at(4.0, 0.0, Color::WHITE),
            at(4.0, 1.0, Color::WHITE),
            at(0.0, 1.0, Color::BLACK),
        ];

        draw(&mut g, 1.0, &v, &[0, 1, 2, 0, 2, 3], None);
        assert_ne!(g.pixels[&(0, 0)], g.pixels[&(3, 0)]);

        // A diamond shares an edge but is no rectangle; drawn as two triangles.
        let mut d = grid(8, 8);
        let v = [
            at(4.0, 0.0, Color::RED),
            at(8.0, 4.0, Color::RED),
            at(4.0, 8.0, Color::RED),
            at(0.0, 4.0, Color::RED),
        ];

        draw(&mut d, 1.0, &v, &[0, 1, 2, 0, 2, 3], None);
        assert!(!d.pixels.contains_key(&(0, 0)));
        assert!(d.pixels.contains_key(&(4, 4)));
    }

    #[test]
    fn meshes_are_checked() {
        let v = [at(0.0, 0.0, Color::RED); 3];

        assert!(check_mesh(&v, &[0, 1, 2]).is_ok());
        assert!(check_mesh(&v, &[]).is_ok());
        assert!(check_mesh(&v, &[0, 1]).is_err());
        assert!(check_mesh(&v, &[0, 1, 3]).is_err());

        let bad = [at(f32::NAN, 0.0, Color::RED); 3];

        assert!(check_mesh(&bad, &[0, 1, 2]).is_err());
    }

    #[test]
    fn textures_are_kept_updated_and_freed() {
        let mut store = MeshTextures::default();

        assert!(store.create(Size::new(0, 1), &[]).is_err());
        assert!(store.create(Size::new(2, 2), &[0; 15]).is_err());

        let texture = store.create(Size::new(2, 2), &[0; 16]).unwrap();

        store
            .update(texture, Rect::new(1, 1, 1, 1), &[1, 2, 3, 4])
            .unwrap();
        assert_eq!(&store.get(texture).unwrap().rgba[12..16], &[1, 2, 3, 4]);
        assert!(
            store
                .update(texture, Rect::new(1, 1, 2, 1), &[0; 8])
                .is_err()
        );
        assert!(
            store
                .update(texture, Rect::new(-1, 0, 1, 1), &[0; 4])
                .is_err()
        );
        assert!(
            store
                .update(texture, Rect::new(0, 0, 1, 1), &[0; 3])
                .is_err()
        );

        let other = store.create(Size::new(1, 1), &[0; 4]).unwrap();

        assert_ne!(texture, other);
        assert_eq!(store.len(), 2);

        store.free(texture);
        store.free(texture);
        assert!(store.get(texture).is_err());
        assert!(
            store
                .update(texture, Rect::new(0, 0, 1, 1), &[0; 4])
                .is_err()
        );
        assert_eq!(store.len(), 1);
    }
}
