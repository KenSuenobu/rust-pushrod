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

//! # pushrod-egui
//!
//! Runs [egui](https://docs.rs/egui) inside a Pushrod `Widget`, on every backend.
//!
//! [`EguiWidget`] calls your closure with an [`egui::Ui`] that fills the `Widget`.  What egui
//! draws goes through [`Painter::draw_mesh`](pushrod::paint::Painter::draw_mesh), and the pointer,
//! keys, text, scrolling, and the clipboard go both ways.
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::{point, size};
//! use pushrod_egui::{EguiWidget, egui};
//!
//! let mut engine: Engine<()> = Engine::new(size(400, 300), 60);
//! let panel = EguiWidget::with_data(point(10, 10), size(200, 120), 0, |ui, count: &mut u32| {
//!     egui::CentralPanel::default().show(ui, |ui| {
//!         ui.label(format!("Clicked {count} times"));
//!
//!         if ui.button("Click me").clicked() {
//!             *count += 1;
//!         }
//!     });
//! });
//!
//! engine.add_widget(panel);
//! ```
//!
//! egui starts with a flat, square, black-on-white style and Pushrod's font.  Change either
//! through [`EguiWidget::context`].

#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod input;
mod meshes;
mod style;
mod widget;

pub use egui;
pub use widget::EguiWidget;

/// The target of this crate's log messages.
const LOG_TARGET: &str = "pushrod::egui";
