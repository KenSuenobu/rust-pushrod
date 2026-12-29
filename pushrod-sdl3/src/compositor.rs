// Compositor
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

//! The frame the [`Sdl3Backend`](crate::backend::Sdl3Backend) composes into.
//!
//! Each frame is composed into an offscreen target texture the size of the window, then copied
//! to the window when it is presented.  Keeping the frame in a texture lets a modal backdrop
//! soften everything drawn so far entirely on the GPU: the frame is scaled down by halves into
//! a chain of smaller textures and back up again, with linear filtering, which blurs it.  No
//! pixel is read or written on the CPU.

use sdl3::render::{BlendMode, Canvas, ScaleMode, Texture};
use sdl3::video::Window;

/// The most halvings a backdrop blur uses; more would only waste textures.
const MAX_BLUR: u8 = 6;

/// Makes `texture` the canvas's render target, or the window again for `None`.
///
/// The `sdl3` crate only offers render targets inside a closure, which cannot span the calls
/// that compose one frame (`begin_frame`, `draw_widget`, `present`), so the target is set
/// directly.
///
/// # Arguments
///
/// * `canvas` - The window's canvas.
/// * `texture` - A target texture created by this canvas, or `None` for the window.
///
/// # Returns
///
/// `Ok(())` once the target is set.
///
/// # Errors
///
/// Returns the `SDL3` message if the renderer refuses the target.
fn set_target(canvas: &mut Canvas<Window>, texture: Option<&Texture>) -> Result<(), String> {
    let raw = texture.map_or(std::ptr::null_mut(), |t| t.raw());

    // SAFETY: the renderer is alive for as long as `canvas`, and `texture` (when given) was
    // created by it with target access and has not been destroyed.
    let result = unsafe { sdl3::sys::render::SDL_SetRenderTarget(canvas.raw(), raw) };

    if result {
        Ok(())
    } else {
        Err(sdl3::get_error().to_string())
    }
}

/// Clips every draw to `rect` on the current render target, or stops clipping for `None`.
///
/// The `sdl3` crate panics when the renderer refuses a clip rectangle, so it is set
/// directly and the refusal is returned instead.
///
/// # Arguments
///
/// * `canvas` - The window's canvas.
/// * `rect` - The clip rectangle in physical pixels, or `None` for no clipping.
///
/// # Returns
///
/// `Ok(())` once the clip rectangle is set.
///
/// # Errors
///
/// Returns the `SDL3` message if the renderer refuses it.
fn set_clip(canvas: &mut Canvas<Window>, rect: Option<sdl3::rect::Rect>) -> Result<(), String> {
    let raw = rect.as_ref().map_or(std::ptr::null(), |r| r.raw());

    // SAFETY: the renderer is alive for as long as `canvas`, and `raw` is null or points at
    // `rect`, which outlives the call.
    let result = unsafe { sdl3::sys::render::SDL_SetRenderClipRect(canvas.raw(), raw) };

    if result {
        Ok(())
    } else {
        Err(sdl3::get_error().to_string())
    }
}

/// Creates a target texture that scales with linear filtering and copies without blending.
///
/// # Arguments
///
/// * `canvas` - The window's canvas.
/// * `w` - The width in physical pixels; at least `1`.
/// * `h` - The height in physical pixels; at least `1`.
///
/// # Returns
///
/// The texture.
///
/// # Errors
///
/// Returns the `SDL3` message if the texture cannot be created.
fn create_target(canvas: &mut Canvas<Window>, w: u32, h: u32) -> Result<Texture, String> {
    let mut texture = crate::ledger::track(canvas.create_texture_target(None, w.max(1), h.max(1)))
        .map_err(|e| e.to_string())?;

    texture.set_scale_mode(ScaleMode::Linear);
    texture.set_blend_mode(BlendMode::None);

    Ok(texture)
}

/// Copies a whole texture over the whole render target.
///
/// # Arguments
///
/// * `canvas` - The window's canvas.
/// * `texture` - The texture to copy.
///
/// # Returns
///
/// `Ok(())` once it is drawn.
///
/// # Errors
///
/// Returns the `SDL3` message if the copy fails.
fn copy_all(canvas: &mut Canvas<Window>, texture: &Texture) -> Result<(), String> {
    canvas.copy(texture, None, None).map_err(|e| e.to_string())
}

/// Destroys every texture in `textures`.
///
/// # Arguments
///
/// * `textures` - Textures created by the canvas that is still alive.
fn destroy_all(textures: impl IntoIterator<Item = Texture>) {
    for texture in textures {
        // SAFETY: with `unsafe_textures` the renderer must outlive its textures; the compositor
        // is declared before the canvas in `Sdl3Backend`, so the renderer is still alive, and
        // each texture is moved in here, so it is freed only once.
        unsafe { crate::ledger::destroy(texture) };
    }
}

/// The offscreen frame and the textures its backdrop blur uses.
#[derive(Default)]
pub(crate) struct Compositor {
    /// The frame being composed, the size of the window's drawing area.
    frame: Option<Texture>,
    /// The frame's size in physical pixels.
    size: (u32, u32),
    /// Successively halved copies of the frame, for the blur: half, quarter, and so on.
    chain: Vec<Texture>,
    /// `true` between `begin` and `present`, while the frame texture is the render target.
    active: bool,
}

impl Compositor {
    /// Starts a frame: makes the offscreen frame (resized to the window if needed) the render
    /// target.
    ///
    /// # Arguments
    ///
    /// * `canvas` - The window's canvas.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the frame is the target.
    ///
    /// # Errors
    ///
    /// Returns the `SDL3` message if the frame cannot be created or targeted; the caller then
    /// draws straight to the window.
    pub(crate) fn begin(&mut self, canvas: &mut Canvas<Window>) -> Result<(), String> {
        let size = canvas.output_size().map_err(|e| e.to_string())?;

        if self.frame.is_none() || self.size != size {
            destroy_all(self.frame.take());
            destroy_all(self.chain.drain(..));
            self.frame = Some(create_target(canvas, size.0, size.1)?);
            self.size = size;
        }

        set_target(canvas, self.frame.as_ref())?;
        set_clip(canvas, None)?;
        self.active = true;

        Ok(())
    }

    /// Starts a frame that redraws only `area`: makes the last frame the render target again,
    /// keeping its pixels, and clips every draw to `area` until [`finish`](Compositor::finish).
    ///
    /// # Arguments
    ///
    /// * `canvas` - The window's canvas.
    /// * `area` - The part of the frame to redraw, in physical pixels.
    ///
    /// # Returns
    ///
    /// `Ok(true)` once the frame is the target and clipped; `Ok(false)` when there is no last
    /// frame to keep (none was drawn yet, the window was resized, or the GPU lost it), and the
    /// whole frame must be drawn with [`begin`](Compositor::begin).
    ///
    /// # Errors
    ///
    /// Returns the `SDL3` message if the frame cannot be targeted or clipped.
    pub(crate) fn begin_partial(
        &mut self,
        canvas: &mut Canvas<Window>,
        area: sdl3::rect::Rect,
    ) -> Result<bool, String> {
        let size = canvas.output_size().map_err(|e| e.to_string())?;

        if self.frame.is_none() || self.size != size {
            return Ok(false);
        }

        set_target(canvas, self.frame.as_ref())?;
        set_clip(canvas, Some(area))?;
        self.active = true;

        Ok(true)
    }

    /// Softens and darkens everything in the frame so far.
    ///
    /// # Arguments
    ///
    /// * `canvas` - The window's canvas.
    /// * `shade` - The color blended over the frame.
    /// * `blur` - How many halvings to blur through; `0` skips the blur.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the backdrop is drawn.
    ///
    /// # Errors
    ///
    /// Returns the `SDL3` message if a texture cannot be created or drawn.
    pub(crate) fn backdrop(
        &mut self,
        canvas: &mut Canvas<Window>,
        shade: sdl3::pixels::Color,
        blur: u8,
    ) -> Result<(), String> {
        if self.active && blur > 0 {
            self.blur(canvas, blur.min(MAX_BLUR) as usize)?;
        }

        if shade.a > 0 {
            canvas.set_blend_mode(BlendMode::Blend);
            canvas.set_draw_color(shade);

            let filled = canvas.fill_rect(None).map_err(|e| e.to_string());

            canvas.set_blend_mode(BlendMode::None);
            filled?;
        }

        Ok(())
    }

    /// Blurs the frame by scaling it down `levels` times by half, then back up, each step with
    /// linear filtering.  Leaves the frame as the render target.
    ///
    /// # Arguments
    ///
    /// * `canvas` - The window's canvas.
    /// * `levels` - How many halvings; at least `1`.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the frame holds the blurred image.
    ///
    /// # Errors
    ///
    /// Returns the `SDL3` message if a texture cannot be created or drawn.
    fn blur(&mut self, canvas: &mut Canvas<Window>, levels: usize) -> Result<(), String> {
        while self.chain.len() < levels {
            let shift = self.chain.len() + 1;
            let texture = create_target(canvas, self.size.0 >> shift, self.size.1 >> shift)?;

            self.chain.push(texture);
        }

        let Some(frame) = self.frame.as_ref() else {
            return Ok(());
        };

        // Down: frame -> half -> quarter -> ...
        for i in 0..levels {
            let source = if i == 0 { frame } else { &self.chain[i - 1] };

            set_target(canvas, Some(&self.chain[i]))?;
            copy_all(canvas, source)?;
        }

        // Up: ... -> quarter -> half -> frame.
        for i in (0..levels - 1).rev() {
            set_target(canvas, Some(&self.chain[i]))?;
            copy_all(canvas, &self.chain[i + 1])?;
        }

        set_target(canvas, Some(frame))?;
        copy_all(canvas, &self.chain[0])
    }

    /// Ends the frame: copies it to the window.  The caller presents the window afterward.
    ///
    /// # Arguments
    ///
    /// * `canvas` - The window's canvas.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the frame is on the window, or if no frame was being composed.
    ///
    /// # Errors
    ///
    /// Returns the `SDL3` message if the copy fails.
    pub(crate) fn finish(&mut self, canvas: &mut Canvas<Window>) -> Result<(), String> {
        if !self.active {
            return Ok(());
        }

        self.active = false;
        set_clip(canvas, None)?;
        set_target(canvas, None)?;

        match self.frame.as_ref() {
            Some(frame) => copy_all(canvas, frame),
            None => Ok(()),
        }
    }

    /// Forgets the frame and blur textures *without* destroying them, after a GPU device reset
    /// freed them.  The next [`begin`](Compositor::begin) creates a new frame, and the next blur
    /// a new chain.
    pub(crate) fn forget(&mut self) {
        // With `unsafe_textures`, dropping a texture does not free it, so this only lets go of
        // the dead handles.
        crate::ledger::forgotten(self.texture_count());
        self.frame = None;
        self.chain.clear();
        self.size = (0, 0);
        self.active = false;
    }

    /// Returns how many textures the compositor holds: the frame and its blur chain.
    ///
    /// # Returns
    ///
    /// The number of live textures.
    pub(crate) fn texture_count(&self) -> usize {
        usize::from(self.frame.is_some()) + self.chain.len()
    }

    /// Runs `read` with the last composed frame as the render target, so it can read the
    /// frame's pixels, then restores the target.
    ///
    /// # Arguments
    ///
    /// * `canvas` - The window's canvas.
    /// * `read` - Reads from the canvas.
    ///
    /// # Returns
    ///
    /// What `read` returned.
    ///
    /// # Errors
    ///
    /// Returns the `SDL3` message if the target cannot be changed, or `read`'s error.
    pub(crate) fn read_frame<T>(
        &mut self,
        canvas: &mut Canvas<Window>,
        read: impl FnOnce(&mut Canvas<Window>) -> Result<T, String>,
    ) -> Result<T, String> {
        if self.frame.is_none() {
            return read(canvas);
        }

        set_target(canvas, self.frame.as_ref())?;

        let result = read(canvas);

        if !self.active {
            set_target(canvas, None)?;
        }

        result
    }
}

impl Drop for Compositor {
    /// Frees the frame and blur textures (`unsafe_textures` textures are not freed on drop).
    fn drop(&mut self) {
        destroy_all(self.frame.take());
        destroy_all(self.chain.drain(..));
    }
}
