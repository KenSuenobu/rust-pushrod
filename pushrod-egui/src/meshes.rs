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

//! Draws what egui hands over: keeps its textures, and turns its meshes into Pushrod's.

use egui::epaint::{ClippedPrimitive, ImageData, ImageDelta, Mesh, Primitive};
use egui::{Color32, TextureId, TexturesDelta};
use pushrod::color::Color;
use pushrod::error::Error;
use pushrod::geometry::{Rect, Size, vector};
use pushrod::paint::{MeshTexture, MeshVertex, Painter};
use std::collections::HashMap;

/// The last thing egui drew, and the textures it draws with.
#[derive(Debug, Default)]
pub(crate) struct Picture {
    /// The meshes, each with its clip rectangle, back to front.
    pieces: Vec<Piece>,
    /// The texture changes no painter has seen yet.
    changes: TexturesDelta,
    /// The textures made, with their sizes, by egui's name.
    textures: HashMap<TextureId, (MeshTexture, Size)>,
}

/// One mesh, ready to draw.
#[derive(Debug)]
struct Piece {
    clip: Rect,
    vertices: Vec<MeshVertex>,
    indices: Vec<u32>,
    texture: TextureId,
}

impl Picture {
    /// Replaces the picture with a new one.
    ///
    /// # Arguments
    ///
    /// * `primitives` - What egui drew, in points.
    /// * `zoom` - Logical pixels per point.
    /// * `size` - The `Widget`'s size in logical pixels.
    pub(crate) fn replace(&mut self, primitives: Vec<ClippedPrimitive>, zoom: f32, size: Size) {
        self.pieces = primitives
            .into_iter()
            .filter_map(|primitive| {
                let clip = clip_rect(primitive.clip_rect, zoom, size)?;

                match primitive.primitive {
                    Primitive::Mesh(mesh) if !mesh.is_empty() => {
                        let vertices = vertices(&mesh, zoom);

                        Some(Piece {
                            clip,
                            indices: indices(&vertices, mesh.indices),
                            vertices,
                            texture: mesh.texture_id,
                        })
                    }
                    Primitive::Mesh(_) => None,
                    Primitive::Callback(_) | Primitive::Clear(_) => {
                        log::debug!(
                            target: crate::LOG_TARGET,
                            "[meshes::replace] egui paint callbacks and embedded views are not drawn"
                        );
                        None
                    }
                }
            })
            .collect();
    }

    /// Adds texture changes to those waiting for the next paint.
    ///
    /// # Arguments
    ///
    /// * `changes` - The changes of one egui pass.
    pub(crate) fn change_textures(&mut self, changes: TexturesDelta) {
        self.changes.append(changes);
    }

    /// Draws the picture.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the `Widget`.
    ///
    /// # Returns
    ///
    /// `Ok(())` once drawn.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Backend`] when the painter draws no meshes, and [`Error::Texture`] when it
    /// fails to draw one.
    pub(crate) fn draw(&mut self, p: &mut dyn Painter) -> Result<(), Error> {
        while let Some(id) = self.changes.set.keys().next().copied() {
            let deltas = self.changes.set.remove(&id).unwrap_or_default();

            for delta in &deltas {
                if let Err(error) = self.upload(p, id, delta) {
                    // Another painter may manage: egui sends each change only once.
                    self.changes.set.insert(id, deltas);
                    return Err(error);
                }
            }
        }

        let result = self.pieces.iter().try_for_each(|piece| {
            // A texture egui has freed, or the application's own number: nothing to draw with.
            let Some((texture, _)) = self.textures.get(&piece.texture) else {
                return Ok(());
            };

            p.clip(Some(piece.clip));
            p.draw_mesh(&piece.vertices, &piece.indices, Some(*texture))
        });

        p.clip(None);

        for id in std::mem::take(&mut self.changes.free) {
            if let Some((texture, _)) = self.textures.remove(&id) {
                p.free_mesh_texture(texture);
            }
        }

        result
    }

    /// Makes a texture, or changes part of one.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `id` - egui's name for the texture.
    /// * `delta` - The new pixels.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the painter has the pixels.
    ///
    /// # Errors
    ///
    /// Returns the painter's error.
    fn upload(
        &mut self,
        p: &mut dyn Painter,
        id: TextureId,
        delta: &ImageDelta,
    ) -> Result<(), Error> {
        let ImageData::Color(image) = &delta.image;
        let size = Size::new(image.resolution()[0] as u32, image.resolution()[1] as u32);
        let rgba: Vec<u8> = image
            .pixels()
            .iter()
            .flat_map(Color32::to_srgba_unmultiplied)
            .collect();
        let known = self.textures.get(&id).copied();

        match (delta.pos, known) {
            (Some([x, y]), Some((texture, _))) => {
                let area = Rect::new(x as i32, y as i32, size.w, size.h);

                return p.update_mesh_texture(texture, area, &rgba);
            }
            (None, Some((texture, old))) if old == size => {
                return p.update_mesh_texture(texture, Rect::new(0, 0, size.w, size.h), &rgba);
            }
            _ => {}
        }

        let texture = p.create_mesh_texture(size, &rgba)?;

        if let Some((old, _)) = self.textures.insert(id, (texture, size)) {
            p.free_mesh_texture(old);
        }

        Ok(())
    }
}

impl Drop for Picture {
    /// Lets go of the texture changes no painter took, as when the `Widget` is removed before its
    /// next paint; egui takes dropping them silently for a mistake.
    fn drop(&mut self) {
        self.changes.clear();
    }
}

/// Converts egui's clip rectangle, cut to the `Widget`.
///
/// # Arguments
///
/// * `clip` - The rectangle, in points.
/// * `zoom` - Logical pixels per point.
/// * `size` - The `Widget`'s size.
///
/// # Returns
///
/// The rectangle in logical pixels, or `None` when nothing is inside.
fn clip_rect(clip: egui::Rect, zoom: f32, size: Size) -> Option<Rect> {
    let edge = |value: f32, most: u32| (value * zoom).round().clamp(0.0, most as f32) as i32;
    let (left, top) = (edge(clip.min.x, size.w), edge(clip.min.y, size.h));
    let (right, bottom) = (edge(clip.max.x, size.w), edge(clip.max.y, size.h));

    (right > left && bottom > top)
        .then(|| Rect::new(left, top, (right - left) as u32, (bottom - top) as u32))
}

/// Converts a mesh's vertices.
///
/// egui blends premultiplied colors, and the painter straight ones.  They agree except where a
/// color fades to nothing, as at every smoothed edge: "nothing" is transparent black, and the
/// black would show halfway.  So a transparent corner takes the color of the triangle it is in.
///
/// # Arguments
///
/// * `mesh` - The mesh, in points.
/// * `zoom` - Logical pixels per point.
///
/// # Returns
///
/// The vertices, in logical pixels.
fn vertices(mesh: &Mesh, zoom: f32) -> Vec<MeshVertex> {
    let mut colors: Vec<[u8; 4]> = mesh
        .vertices
        .iter()
        .map(|vertex| vertex.color.to_srgba_unmultiplied())
        .collect();

    for triangle in mesh.indices.as_chunks::<3>().0 {
        let corners = triangle.map(|index| index as usize);
        let Some([r, g, b, _]) = corners
            .iter()
            .filter_map(|&corner| colors.get(corner).copied())
            .find(|color| color[3] > 0)
        else {
            continue;
        };

        for corner in corners {
            if let Some(color) = colors.get_mut(corner).filter(|color| color[3] == 0) {
                *color = [r, g, b, 0];
            }
        }
    }

    mesh.vertices
        .iter()
        .zip(colors)
        .map(|(vertex, [r, g, b, a])| {
            MeshVertex::new(
                vector(vertex.pos.x * zoom, vertex.pos.y * zoom),
                Color::RGBA(r, g, b, a),
                vector(vertex.uv.x, vertex.uv.y),
            )
        })
        .collect()
}

/// Cuts every upright rectangle of one color from its upper left-hand to its lower right-hand
/// corner.
///
/// Every letter is such a rectangle, and egui cuts it the other way.  `SDL` copies a rectangle
/// from the texture pixel for pixel only when it is cut this way, and otherwise maps the texture
/// onto two triangles, which `SDL2` and `SDL3` round differently: letters would be uneven, and
/// not the same on both.
///
/// # Arguments
///
/// * `vertices` - The corners.
/// * `indices` - Three per triangle.
///
/// # Returns
///
/// The indices of the same shapes, in the same order.
fn indices(vertices: &[MeshVertex], mut indices: Vec<u32>) -> Vec<u32> {
    let mut at = 0;

    while let Some(pair) = indices.get_mut(at..at + 6) {
        if let Some(cut) = cut_rectangle(vertices, pair) {
            pair.copy_from_slice(&cut);
            at += 6;
        } else {
            at += 3;
        }
    }

    indices
}

/// Cuts two triangles from the upper left-hand to the lower right-hand corner, if they are an
/// upright rectangle of one color.
///
/// # Arguments
///
/// * `vertices` - The corners.
/// * `pair` - The indices of the two triangles.
///
/// # Returns
///
/// The indices of the two new triangles, or `None` for any other shape.
fn cut_rectangle(vertices: &[MeshVertex], pair: &[u32]) -> Option<[u32; 6]> {
    let (first, second) = pair.split_at(3);
    let mut corners = first.to_vec();

    corners.extend(second.iter().filter(|index| !first.contains(index)));

    let [a, b, c, d] = corners[..] else {
        return None;
    };
    let vertex = |index: u32| vertices.get(index as usize);
    let (mut low, mut high) = (vertex(a)?.position, vertex(a)?.position);

    for index in [b, c, d] {
        let position = vertex(index)?.position;

        low = vector(low.x.min(position.x), low.y.min(position.y));
        high = vector(high.x.max(position.x), high.y.max(position.y));
    }

    let corner = |x: f32, y: f32| {
        corners
            .iter()
            .copied()
            .find(|&index| vertex(index).is_some_and(|v| v.position == vector(x, y)))
    };
    let upper = [corner(low.x, low.y)?, corner(high.x, low.y)?];
    let lower = [corner(low.x, high.y)?, corner(high.x, high.y)?];
    let [ul, ur, ll, lr] = [upper[0], upper[1], lower[0], lower[1]];
    let (from, right, down, to) = (vertex(ul)?, vertex(ur)?, vertex(ll)?, vertex(lr)?);
    let one_color = [right, down, to].iter().all(|v| v.color == from.color);
    // Where the texture is turned, skewed or stretched unevenly, the cut shows.
    let upright = from.uv.x == down.uv.x
        && right.uv.x == to.uv.x
        && from.uv.y == right.uv.y
        && down.uv.y == to.uv.y;

    // Two triangles that share a side instead of a diagonal overlap, and are no rectangle.
    let shares = |x: u32, y: u32| {
        [first, second]
            .iter()
            .all(|t| t.contains(&x) && t.contains(&y))
    };

    (low.x < high.x && low.y < high.y && one_color && upright && (shares(ul, lr) || shares(ur, ll)))
        .then_some([ul, ur, lr, ul, lr, ll])
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{ColorImage, TextureOptions, pos2};
    use pushrod::backend::headless::{PaintCall, RecordingPainter};

    /// A texture change of one color.
    fn delta(size: [usize; 2], pos: Option<[usize; 2]>) -> ImageDelta {
        ImageDelta {
            image: ColorImage::filled(size, Color32::WHITE).into(),
            options: TextureOptions::NEAREST,
            pos,
        }
    }

    #[test]
    fn a_faded_edge_keeps_its_color() {
        let mut mesh = Mesh::default();

        mesh.colored_vertex(pos2(0.0, 0.0), Color32::RED);
        mesh.colored_vertex(pos2(4.0, 0.0), Color32::RED);
        mesh.colored_vertex(pos2(0.0, 4.0), Color32::TRANSPARENT);
        mesh.add_triangle(0, 1, 2);

        let vertices = vertices(&mesh, 2.0);

        assert_eq!(vertices[2].color, Color::RGBA(255, 0, 0, 0));
        assert_eq!(vertices[1].position, vector(8.0, 0.0));
    }

    #[test]
    fn letters_are_cut_the_way_sdl_copies_them() {
        let mut mesh = Mesh::default();
        let area = egui::Rect::from_min_max(pos2(1.0, 2.0), pos2(5.0, 8.0));

        // A triangle first, so the rectangle is not at an even place.
        for position in [pos2(0.0, 0.0), pos2(4.0, 1.0), pos2(1.0, 4.0)] {
            mesh.colored_vertex(position, Color32::RED);
        }

        mesh.add_triangle(0, 1, 2);
        mesh.add_rect_with_uv(area, area, Color32::BLACK);

        let mut corners = vertices(&mesh, 1.0);
        let cut = indices(&corners, mesh.indices.clone());

        assert_eq!(cut[..3], [0, 1, 2]);

        for triangle in cut[3..].as_chunks::<3>().0 {
            let positions = triangle.map(|index| corners[index as usize].position);

            assert!(positions.contains(&vector(1.0, 2.0)), "{positions:?}");
            assert!(positions.contains(&vector(5.0, 8.0)), "{positions:?}");
        }

        // A rectangle that changes color keeps its cut, which decides how the colors blend.
        corners[4].color = Color::RED;
        assert_eq!(indices(&corners, mesh.indices.clone()), mesh.indices);
    }

    #[test]
    fn a_clip_rectangle_is_cut_to_the_widget_and_an_empty_one_dropped() {
        let size = Size::new(100, 50);
        let all = egui::Rect::EVERYTHING;
        let outside = egui::Rect::from_min_max(pos2(200.0, 0.0), pos2(300.0, 10.0));

        assert_eq!(clip_rect(all, 1.0, size), Some(Rect::new(0, 0, 100, 50)));
        assert_eq!(clip_rect(outside, 1.0, size), None);
    }

    #[test]
    fn texture_changes_may_go_unpainted() {
        let mut picture = Picture::default();
        let mut changes = TexturesDelta::default();

        changes.push(TextureId::Managed(0), delta([4, 4], None));
        picture.change_textures(changes);
        drop(picture);
    }

    #[test]
    fn textures_are_made_changed_replaced_and_freed() {
        let mut picture = Picture::default();
        let mut p = RecordingPainter::default();
        let id = TextureId::Managed(0);

        for change in [
            delta([4, 4], None),
            delta([2, 1], Some([1, 1])),
            delta([8, 8], None),
        ] {
            let mut changes = TexturesDelta::default();

            changes.push(id, change);
            picture.change_textures(changes);
            picture.draw(&mut p).unwrap();
        }

        let mut changes = TexturesDelta::default();

        changes.free.insert(id);
        picture.change_textures(changes);
        picture.draw(&mut p).unwrap();

        let calls: Vec<_> = p
            .calls
            .iter()
            .filter(|call| !matches!(call, PaintCall::Clip(_)))
            .collect();

        assert!(
            matches!(
                calls[..],
                [
                    PaintCall::CreateMeshTexture(first, _),
                    PaintCall::UpdateMeshTexture(changed, _),
                    PaintCall::CreateMeshTexture(second, _),
                    PaintCall::FreeMeshTexture(old),
                    PaintCall::FreeMeshTexture(last),
                ] if first == changed && first == old && second == last
            ),
            "{calls:?}"
        );
    }
}
