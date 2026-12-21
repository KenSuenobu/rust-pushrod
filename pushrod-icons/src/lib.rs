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

//! # pushrod-icons
//!
//! A bundled icon set for [Pushrod](https://docs.rs/pushrod): the common actions and four arrows
//! ([`NAMES`]), at 16 and 24 logical pixels ([`SIZES`]), each with a 1x and a 2x image.  The
//! icons are drawn flat in Pushrod's style: one-weight lines and plain fills, with no bevels,
//! gradients, shadows, glass, or rounded corners.
//!
//! The set is a monochrome [`ImageList`]: a widget draws each icon in its own text color, so the
//! icons suit light and dark themes, selected rows, pressed buttons, and the disabled look.
//! [`install`] builds the list and makes its icons available by name, so any widget that takes
//! an image path takes `icon("save")`:
//!
//! ```rust
//! use pushrod::resource::icon;
//! use pushrod::resource::image_list::resolve;
//! use pushrod::color::Color;
//!
//! let list = pushrod_icons::install(16);
//!
//! assert_eq!(list.len(), pushrod_icons::NAMES.len());
//! assert_eq!(list.index_of("save"), Some(2));
//! assert!(resolve(&icon("save"), Color::BLACK, 2.0).is_some());
//! ```
//!
//! The icons are original drawings under the Apache License, Version 2.0, like the rest of
//! Pushrod; the license file ships with the crate.

#![warn(
    missing_docs,
    missing_debug_implementations,
    clippy::missing_panics_doc,
    clippy::missing_errors_doc
)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]
// A library never writes to the console.
#![cfg_attr(not(test), deny(clippy::print_stdout, clippy::print_stderr))]
#![forbid(unsafe_code)]

pub mod icons;
pub mod raster;

use pushrod::image::Image;
use pushrod::resource::ImageList;

/// The name of every icon in the set, in list order.
pub const NAMES: [&str; 22] = [
    "new",
    "open",
    "save",
    "cut",
    "copy",
    "paste",
    "undo",
    "redo",
    "find",
    "settings",
    "add",
    "remove",
    "edit",
    "refresh",
    "info",
    "warning",
    "error",
    "help",
    "arrow-up",
    "arrow-down",
    "arrow-left",
    "arrow-right",
];

/// The logical sizes the set is drawn for, in pixels.
pub const SIZES: [u32; 2] = [16, 24];

/// Draws one icon as a white mask.
///
/// # Arguments
///
/// * `name` - The icon's name, one of [`NAMES`].
/// * `pixels` - The image's width and height, such as `32` for a 16-pixel icon at 2x.
///
/// # Returns
///
/// The image: white pixels whose alpha is the drawing, or `None` for a name not in the set.
pub fn render(name: &str, pixels: u32) -> Option<Image> {
    raster::render(&icons::shapes(name)?, pixels)
}

/// Builds the icon set as a monochrome image list named `pushrod-icons-<size>`, every icon with
/// a 1x and a 2x image.
///
/// # Arguments
///
/// * `size` - The icons' logical size: one of [`SIZES`] is the intended use, but any size from 1
///   draws.
///
/// # Returns
///
/// The list, in [`NAMES`] order.  An icon that cannot be drawn (only if memory runs out) is left
/// out.
pub fn image_list(size: u32) -> ImageList {
    let size = size.max(1);
    let mut list = ImageList::new(format!("pushrod-icons-{size}"), size, true);

    for name in NAMES {
        let png = |pixels| render(name, pixels).and_then(|image| image.encode_png().ok());

        if let Some(standard) = png(size) {
            // Every name is unique, so the push cannot fail.
            let _ = list.push(name, standard, size.checked_mul(2).and_then(png));
        }
    }
    list
}

/// Builds the icon set at a size and installs it, so `icon("save")` names its icons.
///
/// # Arguments
///
/// * `size` - The icons' logical size, such as `16`.
///
/// # Returns
///
/// The installed list.
pub fn install(size: u32) -> ImageList {
    let list = image_list(size);

    list.install();
    list
}
