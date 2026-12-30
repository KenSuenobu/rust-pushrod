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

//! The backend the gallery runs on, the only place it is named: SDL2, or SDL3 with the `sdl3`
//! feature.

#[cfg(all(feature = "sdl2", not(feature = "sdl3")))]
pub use pushrod_sdl2::{
    Sdl2Backend as SdlBackend, WindowSettings, run, sdl_canvas::SdlCanvas, sdl2 as sdl,
};
#[cfg(feature = "sdl3")]
pub use pushrod_sdl3::{
    Sdl3Backend as SdlBackend, WindowSettings, run, sdl_canvas::SdlCanvas, sdl3 as sdl,
};

/// The environment variable that asks the Showcase to draw its window with `SDL3`'s GPU
/// renderer, so the GPU Canvas page shows its cube: set it to `1`.  It has an effect only on the
/// `SDL3` backend.
pub const GPU_VARIABLE: &str = "PUSHROD_SHOWCASE_GPU";

/// Asks for a GPU device before the window opens, if [`GPU_VARIABLE`] is set to `1` and the
/// backend is `SDL3`.  The tour and the screenshots never call it, so their pictures are the same
/// on every machine.
pub fn use_gpu_if_asked() {
    #[cfg(feature = "sdl3")]
    if std::env::var(GPU_VARIABLE).is_ok_and(|value| value == "1") {
        use pushrod_sdl3::sdl3::gpu::ShaderFormat;

        // The formats the cube's shaders ship in.
        pushrod_sdl3::gpu_canvas::use_gpu_device(
            ShaderFormat::SPIRV | ShaderFormat::MSL | ShaderFormat::DXIL,
        );
    }
}

#[cfg(not(any(feature = "sdl2", feature = "sdl3")))]
compile_error!("turn on the `sdl2` or the `sdl3` feature");
