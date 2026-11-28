// Pushrod Extra Widgets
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

//! # pushrod-extra-widgets
//!
//! Larger and compound widgets for [Pushrod](https://docs.rs/pushrod): pickers, trees, property
//! grids, panels, and ready-made dialogs.  The standard widgets in `pushrod-widgets` stay
//! deliberately simple; anything bigger lives here, so applications that don't need it never pay
//! for it.
//!
//! The crate follows three rules:
//!
//! - **Only public APIs.** It depends on `pushrod` and `pushrod-widgets` alone, like any
//!   third-party widget library.  Anything it needs that the core doesn't expose is added to the
//!   core first.
//! - **Same look.** Flat fills, one-pixel borders, and text, as in the standard widgets: no
//!   bevels, gradients, shadows, glass, or rounded corners.
//! - **Built from parts.** Compound widgets reuse standard widgets as parts that applications can
//!   retrieve and restyle, rather than redrawing them.
//!
//! Register the standard widgets first, then the extra widgets, so form files can load both:
//!
//! ```rust
//! use pushrod::registry::WidgetRegistry;
//!
//! let mut registry = WidgetRegistry::new();
//!
//! pushrod_widgets::register(&mut registry);
//! pushrod_extra_widgets::register(&mut registry);
//!
//! assert!(registry.contains("pushrod.button"));
//! ```
//!
//! Every extra widget is registered under the `extra.` type-name prefix (`extra.popover`), so it
//! never replaces a standard widget.
//!
//! | Widget | Type name | Module |
//! |---|---|---|
//! | [`Popover`] | `extra.popover` | [`popover`] |

#![warn(
    missing_docs,
    missing_debug_implementations,
    clippy::missing_panics_doc,
    clippy::missing_errors_doc
)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

pub mod popover;

pub use popover::Popover;

use pushrod::registry::WidgetRegistry;
use pushrod_widgets::panel::Panel;

/// Registers every extra widget with a registry, under the `extra.` type-name prefix, so form
/// files and Chassis can load them by type name.
///
/// Call it after `pushrod_widgets::register`.  It only adds `extra.` names, so it never replaces a
/// standard widget or one registered by another library.
///
/// | Type name | Built from | Properties |
/// |---|---|---|
/// | `extra.popover` | [`Popover::new`] with an empty `Panel` as its content | `modal` (bool, default `false`) |
///
/// # Arguments
///
/// * `registry` - The registry to add the extra widgets to, usually
///   `engine.widget_registry()`.
pub fn register(registry: &mut WidgetRegistry) {
    registry.register_with_events("extra.popover", popover::POPOVER_EVENTS, |p| {
        let popover =
            Popover::new(Box::new(Panel::new())).modal(p.get_bool("modal").unwrap_or(false));

        Ok(Box::new(popover))
    });
}
