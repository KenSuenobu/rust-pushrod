// Mesh Textures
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

//! # Mesh textures
//!
//! The textures `Widget`s draw meshes with ([`Painter::draw_mesh`](pushrod::paint::Painter::draw_mesh)),
//! and the checks every mesh call makes.
//!
//! Each texture keeps its pixels in memory as well as on the GPU.  The GPU copy is made the first
//! time the texture is drawn, and made again after a GPU device reset has freed it, so a
//! `Widget`'s mesh textures survive a reset without the `Widget` doing anything.

use pushrod::error::Error;
use pushrod::geometry::{Rect, Size};
use pushrod::paint::{MeshTexture, MeshVertex};
use sdl2::pixels::PixelFormatEnum;
use sdl2::render::{BlendMode, Canvas, Texture};
use sdl2::video::Window;
use std::collections::HashMap;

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
fn check_pixels(size: Size, rgba: &[u8]) -> Result<(), Error> {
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

/// One mesh texture.
struct Entry {
    /// The size in pixels.
    size: Size,
    /// Four bytes per pixel, R, G, B, straight A, row by row.
    rgba: Vec<u8>,
    /// The GPU copy, once drawn; `None` before, and after a device reset.
    texture: Option<Texture>,
}

/// The mesh textures of one window, kept across paints.  Declared before the canvas in the
/// backend, so the GPU copies are freed while the renderer lives.
#[derive(Default)]
pub(crate) struct MeshTextures {
    /// The number the last texture got; numbers are never reused.
    last: u64,
    /// The textures, by number.
    entries: HashMap<u64, Entry>,
}

impl std::fmt::Debug for MeshTextures {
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
        f.debug_struct("MeshTextures")
            .field("textures", &self.entries.len())
            .finish()
    }
}

impl MeshTextures {
    /// Keeps a new texture's pixels; its GPU copy is made when it is first drawn.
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
    /// [`Error::Texture`] for an empty size or the wrong number of bytes.
    pub(crate) fn create(&mut self, size: Size, rgba: &[u8]) -> Result<MeshTexture, Error> {
        check_pixels(size, rgba)?;

        self.last += 1;
        self.entries.insert(
            self.last,
            Entry {
                size,
                rgba: rgba.to_vec(),
                texture: None,
            },
        );

        Ok(MeshTexture::from_id(self.last))
    }

    /// Replaces part of a texture, in memory and on the GPU.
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
    /// [`Error::Texture`] for an unknown texture, an area outside it, the wrong number of bytes,
    /// or a GPU copy that cannot be updated.
    pub(crate) fn update(
        &mut self,
        texture: MeshTexture,
        area: Rect,
        rgba: &[u8],
    ) -> Result<(), Error> {
        let entry = self
            .entries
            .get_mut(&texture.id())
            .ok_or_else(|| unknown(texture))?;

        check_area(entry.size, area)?;
        check_pixels(Size::new(area.w, area.h), rgba)?;

        let (row, width) = (area.w as usize * 4, entry.size.w as usize);

        for (y, line) in rgba.chunks_exact(row).enumerate() {
            let at = ((area.y as usize + y) * width + area.x as usize) * 4;

            entry.rgba[at..at + row].copy_from_slice(line);
        }

        if let Some(gpu) = entry.texture.as_mut() {
            let rect = sdl2::rect::Rect::new(area.x, area.y, area.w, area.h);

            gpu.update(Some(rect), rgba, row)
                .map_err(|e| Error::texture(e.to_string()))?;
        }

        Ok(())
    }

    /// Frees a texture and its GPU copy; an unknown one is ignored.
    ///
    /// # Arguments
    ///
    /// * `texture` - The texture.
    ///
    /// # Safety
    ///
    /// The renderer that made the GPU copy must still be alive.
    pub(crate) unsafe fn free(&mut self, texture: MeshTexture) {
        if let Some(gpu) = self
            .entries
            .remove(&texture.id())
            .and_then(|entry| entry.texture)
        {
            // SAFETY: the caller guarantees the renderer is alive; the entry was removed, so the
            // texture is freed only here.
            unsafe { crate::ledger::destroy(gpu) };
        }
    }

    /// Returns a texture's GPU copy, making it first if it has none.
    ///
    /// # Arguments
    ///
    /// * `canvas` - The canvas whose renderer draws the mesh.
    /// * `texture` - The texture.
    ///
    /// # Returns
    ///
    /// The GPU texture: blended by its alpha, and sampled at the nearest texel.
    ///
    /// # Errors
    ///
    /// [`Error::Texture`] for an unknown texture, or one the GPU cannot make.
    pub(crate) fn gpu(
        &mut self,
        canvas: &Canvas<Window>,
        texture: MeshTexture,
    ) -> Result<&Texture, Error> {
        let entry = self
            .entries
            .get_mut(&texture.id())
            .ok_or_else(|| unknown(texture))?;

        if entry.texture.is_none() {
            let (max_w, max_h) = crate::image_cache::canvas_max_texture(canvas);

            if entry.size.w > max_w || entry.size.h > max_h {
                return Err(Error::texture(format!(
                    "a {}x{} mesh texture is larger than the GPU's {max_w}x{max_h}",
                    entry.size.w, entry.size.h
                )));
            }

            let mut gpu = crate::ledger::track(canvas.texture_creator().create_texture_static(
                PixelFormatEnum::RGBA32,
                entry.size.w,
                entry.size.h,
            ))
            .map_err(|e| Error::texture(e.to_string()))?;

            gpu.set_blend_mode(BlendMode::Blend);
            gpu.set_scale_mode(sdl2::render::ScaleMode::Nearest);

            if let Err(error) = gpu.update(None, &entry.rgba, entry.size.w as usize * 4) {
                // SAFETY: the renderer is borrowed through `canvas`; the texture was made above
                // and is freed only here.
                unsafe { crate::ledger::destroy(gpu) };

                return Err(Error::texture(error.to_string()));
            }

            entry.texture = Some(gpu);
        }

        entry
            .texture
            .as_ref()
            .ok_or_else(|| Error::texture("the mesh texture was not made"))
    }

    /// Returns how many GPU textures are held.
    ///
    /// # Returns
    ///
    /// The number of mesh textures drawn at least once since they were made or the device was
    /// reset.
    pub(crate) fn texture_count(&self) -> usize {
        self.entries
            .values()
            .filter(|entry| entry.texture.is_some())
            .count()
    }

    /// Forgets every GPU copy *without* destroying it, after a GPU device reset freed them;
    /// the pixels are kept, and each copy is made again when the texture is next drawn.
    pub(crate) fn forget_textures(&mut self) {
        crate::ledger::forgotten(self.texture_count());

        for entry in self.entries.values_mut() {
            entry.texture = None;
        }
    }
}

impl Drop for MeshTextures {
    /// Frees every GPU copy (`unsafe_textures` textures are not freed on drop).
    fn drop(&mut self) {
        for (_, entry) in self.entries.drain() {
            if let Some(gpu) = entry.texture {
                // SAFETY: the backend declares the store before its canvas, so the renderer is
                // still alive here, and each entry is drained, so it is freed only once.
                unsafe { crate::ledger::destroy(gpu) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pushrod::color::Color;
    use pushrod::geometry::vector;

    #[test]
    fn meshes_are_checked() {
        let v = [MeshVertex::new(vector(0.0, 0.0), Color::RED, vector(0.0, 0.0)); 3];

        assert!(check_mesh(&v, &[0, 1, 2]).is_ok());
        assert!(check_mesh(&v, &[0, 1]).is_err());
        assert!(check_mesh(&v, &[0, 1, 3]).is_err());
        assert!(
            check_mesh(
                &[MeshVertex::new(
                    vector(0.0, f32::INFINITY),
                    Color::RED,
                    vector(0.0, 0.0)
                )],
                &[]
            )
            .is_err()
        );
    }

    #[test]
    fn pixels_are_kept_and_updated_in_memory_until_drawn() {
        let mut store = MeshTextures::default();

        assert!(store.create(Size::new(1, 0), &[]).is_err());

        let texture = store.create(Size::new(2, 1), &[0; 8]).unwrap();

        store
            .update(texture, Rect::new(1, 0, 1, 1), &[1, 2, 3, 4])
            .unwrap();
        assert_eq!(store.entries[&texture.id()].rgba, [0, 0, 0, 0, 1, 2, 3, 4]);
        assert!(
            store
                .update(texture, Rect::new(2, 0, 1, 1), &[0; 4])
                .is_err()
        );
        assert_eq!(store.texture_count(), 0);

        // SAFETY: no GPU copy was made, so nothing is destroyed.
        unsafe { store.free(texture) };
        assert!(
            store
                .update(texture, Rect::new(0, 0, 1, 1), &[0; 4])
                .is_err()
        );
    }
}
