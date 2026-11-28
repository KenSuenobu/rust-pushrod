// Example Widget Library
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

//! # acme-widgets: an example Pushrod widget library
//!
//! A small widget library that lives outside `pushrod-widgets`, so it is free to break that
//! crate's flat look.  It depends on the `pushrod` core alone and shows both ways a library can
//! work with the standard set:
//!
//! - **Extending:** [`Rating`] is a new widget, registered as `acme.rating` by [`register`].
//! - **Replacing:** [`ShadowButton`] is a restyled button (drop shadow, gradient, rounded
//!   corners).  [`register_replacements`] registers it under the standard name
//!   `pushrod.button`, so existing form files load with its look without being changed.
//!
//! Register the standard widgets first, then the library, so the library's names win:
//!
//! ```rust
//! use pushrod::registry::{Properties, WidgetRegistry};
//!
//! let mut registry = WidgetRegistry::new();
//!
//! // pushrod_widgets::register(&mut registry);  // the standard set, in an application
//! acme_widgets::register(&mut registry);
//! acme_widgets::register_replacements(&mut registry);
//!
//! let stars = registry
//!     .create("acme.rating", &Properties::new().with_int("max", 5).with_int("value", 3))
//!     .unwrap();
//!
//! assert_eq!(stars.get_size().w, 100);
//! assert!(registry.contains("pushrod.button"));
//! ```

#![warn(
    missing_docs,
    missing_debug_implementations,
    clippy::missing_panics_doc,
    clippy::missing_errors_doc
)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

pub mod rating;
pub mod shadow_button;

pub use rating::Rating;
pub use shadow_button::ShadowButton;

use pushrod::error::{Error, Result};
use pushrod::event::EventKind;
use pushrod::form::FormWriter;
use pushrod::registry::{EventInfo, PayloadField, Properties, WidgetRegistry};

/// The `ValueChanged` event of a [`Rating`].
const RATING_EVENTS: &[EventInfo] = &[EventInfo {
    name: "ValueChanged",
    description: "The rating changed.",
    kind: EventKind::ValueChanged,
    payload: &[],
    is_default: true,
    callback: Some("on_value_change"),
}];

/// The `Clicked` event of a [`ShadowButton`], the same event the standard button declares.
const CLICKED: &[EventInfo] = &[EventInfo {
    name: "Clicked",
    description: "The widget was clicked.",
    kind: EventKind::Clicked,
    payload: &[
        PayloadField {
            name: "button",
            type_name: "MouseButton",
        },
        PayloadField {
            name: "count",
            type_name: "u8",
        },
    ],
    is_default: true,
    callback: Some("on_click"),
}];

/// Registers this library's new widgets under the `acme.` prefix.
///
/// | Type name | Properties (besides `x`, `y`, `width`, `height`, `hidden`, `color`) |
/// | --- | --- |
/// | `acme.rating` | `max` (default 5, 1 to 20), `value` (default 0) |
///
/// # Arguments
///
/// * `registry` - The registry to add the widgets to.
pub fn register(registry: &mut WidgetRegistry) {
    registry.register_with_events("acme.rating", RATING_EVENTS, |p| {
        let max = rating_max(p)?;
        let mut w = Rating::new(max);

        if let Some(value) = p.get_int("value") {
            w.set_value(u8::try_from(value).unwrap_or(u8::MAX));
        }

        Ok(Box::new(w))
    });
}

/// Registers this library's restyled widgets under the standard type names, replacing the
/// standard constructors: `pushrod.button` (property `text`) builds a [`ShadowButton`].
///
/// Call it after `pushrod_widgets::register`, because the last registration of a name wins.
///
/// # Arguments
///
/// * `registry` - The registry to replace the standard widgets in.
pub fn register_replacements(registry: &mut WidgetRegistry) {
    registry.register_with_events("pushrod.button", CLICKED, |p| {
        let label = p
            .get_text("text")
            .ok_or_else(|| Error::property("text", "required text property is missing"))?;

        Ok(Box::new(ShadowButton::new(label)))
    });
}

/// Tells a form writer the type names this library's widgets are saved as, the same names
/// [`register`] and [`register_replacements`] use, so a saved form loads again.
///
/// # Arguments
///
/// * `writer` - The writer to teach the library's widget types.
pub fn register_form_types(writer: &mut FormWriter) {
    writer.register_type::<Rating>("acme.rating");
    writer.register_type::<ShadowButton>("pushrod.button");
}

/// Reads the `max` property of a rating.
///
/// # Arguments
///
/// * `props` - The properties.
///
/// # Returns
///
/// The number of stars, 5 when the property is missing.
///
/// # Errors
///
/// Returns [`Error::Property`] if `max` is outside `1..=20`.
fn rating_max(props: &Properties) -> Result<u8> {
    match props.get_int("max") {
        None => Ok(5),
        Some(n) => u8::try_from(n)
            .ok()
            .filter(|n| (1..=rating::MAX_STARS).contains(n))
            .ok_or_else(|| Error::property("max", "expected 1 to 20")),
    }
}
