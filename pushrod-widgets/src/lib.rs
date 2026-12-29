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

//! # pushrod-widgets
//!
//! The standard widgets for [Pushrod](https://docs.rs/pushrod): simple, flat, and predictable.
//! Every widget here is drawn with the core's `paint` helpers (fills, one-pixel borders, and
//! text), following Pushrod's design philosophy: no glass, no bevels, no gradients, no shadows,
//! no rounded corners.
//!
//! The documentation site, <https://pushrod.nobudata.com>, has step-by-step guides for installing
//! Pushrod, writing applications, and writing widgets, and a page for every widget.
//!
//! This crate uses only the public API of the `pushrod` core, so another widget library can do
//! everything it does: extend it with new widgets, or replace it with a more graphically
//! ambitious set, without changing the core.
//!
//! ```rust,ignore
//! use pushrod::prelude::*;
//! use pushrod_widgets::prelude::*;
//!
//! #[derive(Default)]
//! struct AppState {
//!     clicks: u32,
//! }
//!
//! let mut engine: Engine<AppState> = Engine::new(size(400, 200), 30);
//!
//! let label = engine.add_widget(Text::new("Not clicked").at(20, 20).size(200, 20));
//! let button = engine.add_widget(Button::new("Click me").at(20, 60).size(120, 24));
//!
//! engine.on_click(button, move |state, ui| {
//!     state.clicks += 1;
//!     ui.get_mut::<Text>(label)
//!         .unwrap()
//!         .set_text(format!("Clicked {} times", state.clicks));
//! });
//!
//! pushrod_sdl2::run(engine, pushrod_sdl2::WindowSettings::new("app", size(400, 200)), AppState::default());
//! ```

// Every public item is documented, including `# Panics` and `# Errors` sections where they
// apply.  scripts/check_docs.py checks the rest (see CONTRIBUTING.md, "Code documentation").
#![warn(
    missing_docs,
    missing_debug_implementations,
    clippy::missing_panics_doc,
    clippy::missing_errors_doc
)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]
// A library never writes to the console; it logs through the `log` facade instead.
#![cfg_attr(not(test), deny(clippy::print_stdout, clippy::print_stderr))]
// Widgets are built on the public, safe API of the core only; `unsafe` can never be allowed here.
#![forbid(unsafe_code)]

pub mod alert;
pub mod boxed_label;
pub mod button;
pub mod check_box;
pub mod choice_button;
pub mod combo_box;
pub mod container;
pub mod custom_paint;
mod empty_state;
pub mod expander;
pub mod file_chooser;
pub mod frame;
pub mod glyph_button;
pub mod group_box;
pub mod icon_widget;
pub mod image_button;
pub mod image_widget;
mod indicator;
pub mod link_label;
pub mod list_view;
pub mod menu;
pub mod message_bar;
pub mod panel;
pub mod prelude;
pub mod progress_bar;
pub mod radio_button;
pub mod registry;
pub mod scroll_bar;
/// Seals the extension traits this crate implements for `Ui` (`AlertExt`, `FileChooserExt`), so
/// a later release can add methods to them without breaking anyone.
mod sealed {
    use pushrod::engine::Ui;

    /// The supertrait of every sealed trait in this crate.  It is public, so it can appear in a
    /// public trait's bounds, but it lives in a private module, so no other crate can name it.
    pub trait Sealed {}

    impl<S> Sealed for Ui<'_, S> {}
}
pub mod separator;
pub mod skin;
pub mod slider;
mod smooth_scroll;
pub mod spin_box;
pub mod spinner;
pub mod split_view;
pub mod status_bar;
pub mod strings;
pub mod struct_form;
pub mod switch;
pub mod tab_view;
pub mod table_view;
pub mod text;
pub mod text_area;
pub mod text_field;
pub mod theme;
pub mod toolbar;
pub mod tooltip;
pub mod validation_summary;

pub use registry::{register, register_form_types};
