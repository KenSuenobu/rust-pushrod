// pushrod-sdl3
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

//! # pushrod-sdl3
//!
//! The `SDL3` backend for Pushrod.  The `pushrod` core and `pushrod-widgets` contain no `SDL3`
//! code; this crate implements the core's [`Backend`](pushrod::backend::Backend) and
//! [`Painter`](pushrod::paint::Painter) with `SDL3`: one GPU texture per `Widget`, repainted only
//! when invalidated, frames composed by blitting, and text from a glyph atlas.
//!
//! The documentation site, <https://pushrod.nobudata.com>, has step-by-step guides for installing
//! Pushrod and SDL3 on each platform, writing applications, and writing widgets, with many examples.
//!
//! An application starts the loop through this crate:
//!
//! ```rust,no_run
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_sdl3::{WindowSettings, run};
//!
//! let engine: Engine<u32> = Engine::new(size(400, 300), 60);
//! let clicks = run(engine, WindowSettings::new("My app", size(400, 300)), 0);
//! ```
//!
//! An application with several windows creates an [`Application`] instead and opens each window
//! with its own engine; all of them share one state.
//!
//! Moving an application from `pushrod-sdl2` to this crate is a change of dependency: the types
//! have the same shape, with `Sdl3` in place of `Sdl2` in their names.
//!
//! ## Cargo features
//!
//! | Feature | Effect | Needs on the build machine |
//! |---|---|---|
//! | `bundled` (default) | Builds `SDL3`, `SDL3_ttf`, and `SDL3_image` from source and links them into the executable. | `CMake` and a C compiler; on Linux, also the X11 and Wayland headers |
//! | `parley` | Lays out text with Parley and rasterizes glyphs with swash. | Nothing extra |
//! | `locale` | Formats numbers and dates for every locale with ICU4X. | Nothing extra |
//! | `accesskit` | Converts accessibility updates to AccessKit trees. | Nothing extra |
//! | `notifications` | Sends the operating system's notifications for `ui.notify` while the window is in the background ([`pushrod::desktop::notify`]); without it, every notification is a toast. | Nothing extra (at run time on Linux, a desktop notification server) |
//!
//! With `default-features = false` the system's `SDL3`, `SDL3_ttf`, and `SDL3_image` are used
//! instead, loaded at run time.
//!
//! Pushrod uses the following dependency, and the `unsafe_textures` feature is required:
//!
//! ```ignore
//! [dependencies.sdl3]
//! version = "0.23"
//! features = ["ttf", "image", "unsafe_textures"]
//! ```
//!
//! ## Memory safety
//!
//! With `unsafe_textures` a texture is not freed when its handle is dropped, so this crate frees
//! each one by hand.  The [`ledger`] counts every texture created and not yet freed, and the soak
//! test checks it against [`Backend::live_textures`](pushrod::backend::Backend::live_textures).
//! Every `unsafe` block carries a `// SAFETY:` comment, which `clippy::undocumented_unsafe_blocks`
//! enforces.

#![warn(
    missing_docs,
    missing_debug_implementations,
    clippy::missing_panics_doc,
    clippy::missing_errors_doc,
    clippy::undocumented_unsafe_blocks
)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]
// A library never writes to the console; it logs through the `log` facade instead.
#![cfg_attr(not(test), deny(clippy::print_stdout, clippy::print_stderr))]

mod alpha;
mod application;
mod backend;
mod compositor;
mod context;
pub mod cursor;
mod drawable;
pub mod font;
pub mod gpu_canvas;
pub mod image_cache;
mod input;
pub mod ledger;
mod mesh;
mod notify;
pub mod painter;
pub mod sdl_canvas;
pub mod texture;
mod tray;
pub mod ttf_layout;
mod units;
mod windows;

/// The `log` target of this crate's messages, so `RUST_LOG=pushrod=debug` selects them with the
/// rest of Pushrod.
pub(crate) const LOG_TARGET: &str = "pushrod::sdl3";

pub use application::{Application, run};
pub use backend::{Sdl3Backend, WindowSettings, event_loop};
pub use image_cache::{ImageCache, ImageLimits};
pub use painter::Sdl3Painter;
pub use pushrod::backend::scale;
pub use pushrod::preferences::system as preferences;
pub use ttf_layout::TtfLayout;
pub use windows::Sdl3Windows;

/// The `sdl3` crate, re-exported because this backend's lower-level API (the painter, the image
/// and texture caches) takes and returns its types: code that reaches below [`Sdl3Backend`]
/// through `pushrod_sdl3::sdl3` always uses the version this crate was built with.
pub use sdl3;
