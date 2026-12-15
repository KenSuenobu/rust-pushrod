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
//! | [`BreadcrumbBar`] | `extra.breadcrumb_bar` | [`breadcrumb_bar`] |
//! | [`CommandPalette`] | `extra.command_palette` | [`command_palette`] |
//! | [`Drawer`] | `extra.drawer` | [`drawer`] |
//! | [`Popover`] | `extra.popover` | [`popover`] |

#![warn(
    missing_docs,
    missing_debug_implementations,
    clippy::missing_panics_doc,
    clippy::missing_errors_doc
)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]
// A library never writes to the console; it logs through the `log` facade instead.
#![cfg_attr(not(test), deny(clippy::print_stdout, clippy::print_stderr))]
// Widgets are built on the public, safe APIs of the core and the standard widgets only; `unsafe`
// can never be allowed here.
#![forbid(unsafe_code)]

pub mod breadcrumb_bar;
pub mod command_palette;
pub mod drawer;
pub mod popover;

pub use breadcrumb_bar::BreadcrumbBar;
pub use command_palette::CommandPalette;
pub use drawer::Drawer;
pub use popover::Popover;

use drawer::DrawerSide;
use pushrod::action::Actions;
use pushrod::error::Error;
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
/// | `extra.breadcrumb_bar` | [`BreadcrumbBar::new`] | `segments` (text, one segment per line, outermost first) |
/// | `extra.command_palette` | [`CommandPalette::new`] with no actions; it reads the application's actions each time it opens | `top` (int, default 0) |
/// | `extra.drawer` | [`Drawer::new`] with an empty `Panel` as its content | `side` (text: `left`, `right`, or `bottom`; default `left`), `title` (text), `collapsed` (bool, default `false`), `width` (int, default 160) |
/// | `extra.popover` | [`Popover::new`] with an empty `Panel` as its content | `modal` (bool, default `false`) |
///
/// # Arguments
///
/// * `registry` - The registry to add the extra widgets to, usually
///   `engine.widget_registry()`.
pub fn register(registry: &mut WidgetRegistry) {
    registry.register_with_events(
        "extra.breadcrumb_bar",
        breadcrumb_bar::BREADCRUMB_BAR_EVENTS,
        |p| {
            let segments = p.get_text("segments").unwrap_or_default();

            Ok(Box::new(BreadcrumbBar::new(segments.lines())))
        },
    );
    registry.register_with_events(
        "extra.command_palette",
        command_palette::COMMAND_PALETTE_EVENTS,
        |p| {
            let top = p.get_int("top").map_or(0, |t| {
                t.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
            });

            Ok(Box::new(CommandPalette::new(&Actions::default()).top(top)))
        },
    );
    registry.register_with_events("extra.drawer", drawer::DRAWER_EVENTS, |p| {
        let side = match p.get_text("side") {
            Some(name) => DrawerSide::from_name(name)
                .ok_or_else(|| Error::property("side", "must be left, right, or bottom"))?,
            None => DrawerSide::Left,
        };
        let width = p.get_int("width").map_or(drawer::DEFAULT_WIDTH, |w| {
            w.clamp(0, i64::from(u32::MAX)) as u32
        });
        let drawer = Drawer::new(
            side,
            p.get_text("title").unwrap_or_default(),
            Box::new(Panel::new()),
        )
        .width(width)
        .collapsed(p.get_bool("collapsed").unwrap_or(false));

        Ok(Box::new(drawer))
    });
    registry.register_with_events("extra.popover", popover::POPOVER_EVENTS, |p| {
        let popover =
            Popover::new(Box::new(Panel::new())).modal(p.get_bool("modal").unwrap_or(false));

        Ok(Box::new(popover))
    });
}
