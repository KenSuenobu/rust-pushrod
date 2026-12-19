// Texture Ledger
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

//! Counts the GPU textures Pushrod has created and not yet freed.
//!
//! With the `sdl3` crate's `unsafe_textures` feature a texture is not freed when its handle is
//! dropped: Pushrod frees each one by hand.  Every texture Pushrod creates is recorded here
//! (`track`), and every texture it frees (`destroy`) or loses to a GPU device reset
//! (`forgotten`) is taken off again.  A texture that is dropped without either is a leak, and
//! stays in [`textures_alive`].
//!
//! The holders ([`TextureStore`](crate::texture::TextureStore), the compositor, the
//! [`FontCache`](crate::font::FontCache) and the [`ImageCache`](crate::image_cache::ImageCache))
//! each report how many textures they hold, and
//! [`Sdl3Backend::live_textures`](pushrod::backend::Backend::live_textures) adds them up.  When
//! the ledger counts more textures than the holders, a texture was leaked; the soak test
//! (`pushrod-sdl3/tests/soak.rs`) checks that they agree.
//!
//! Recording a texture also sets how it is scaled: `SDL3` filters linearly unless told otherwise,
//! which would blur a `Widget` copied a fraction of a pixel off, so every texture starts with
//! nearest-pixel sampling.

use sdl3::render::{ScaleMode, Texture};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The number of textures created and not yet destroyed or forgotten, across the process.
static ALIVE: AtomicUsize = AtomicUsize::new(0);

/// Records a newly created texture, and sets it to nearest-pixel sampling.
///
/// # Arguments
///
/// * `created` - What creating the texture returned; only an `Ok` is counted.
///
/// # Returns
///
/// `created`.
pub(crate) fn track<E>(created: Result<Texture, E>) -> Result<Texture, E> {
    created.map(|mut texture| {
        ALIVE.fetch_add(1, Ordering::Relaxed);
        texture.set_scale_mode(ScaleMode::Nearest);
        texture
    })
}

/// Frees a texture and takes it off the ledger.
///
/// # Arguments
///
/// * `texture` - A texture recorded with [`track`].
///
/// # Safety
///
/// The renderer that created `texture` must still be alive, and the texture must not have been
/// freed already (by an earlier `destroy`, or by a GPU device reset).
pub(crate) unsafe fn destroy(texture: Texture) {
    // SAFETY: the caller guarantees that the renderer is alive and the texture not yet freed.
    unsafe { texture.destroy() };
    forgotten(1);
}

/// Takes textures off the ledger without freeing them, after a GPU device reset freed them.
///
/// # Arguments
///
/// * `count` - How many textures the device freed.
pub(crate) fn forgotten(count: usize) {
    // Never wraps below zero, even for a texture created before the ledger counted it.
    let _ = ALIVE.try_update(Ordering::Relaxed, Ordering::Relaxed, |alive| {
        Some(alive.saturating_sub(count))
    });
}

/// Returns how many GPU textures Pushrod has created and not yet freed, in every
/// [`Sdl3Backend`](crate::Sdl3Backend) in the process.
///
/// Meant for tests: with one backend, this equals that backend's
/// [`live_textures`](pushrod::backend::Backend::live_textures) unless a texture leaked, and it is
/// back at zero once every backend is dropped.
///
/// # Returns
///
/// The number of textures alive.
///
/// # Examples
///
/// ```rust
/// // No backend exists yet, so no texture does either.
/// assert_eq!(pushrod_sdl3::ledger::textures_alive(), 0);
/// ```
pub fn textures_alive() -> usize {
    ALIVE.load(Ordering::Relaxed)
}
