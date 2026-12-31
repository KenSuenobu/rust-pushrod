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

//! # Embedded icons
//!
//! Chassis's own icons (the project drawer's, the palette's, the Events tab's breakpoint marks,
//! and the toolbar's **Run** icon) are
//! compiled into the executable, so an installed or downloaded `chassis` draws them on a machine
//! that has no copy of the source tree.  [`key`] puts them in Pushrod's in-memory image store
//! ([`pushrod::image_data`]) the first time it is called and returns the name a widget draws one
//! by; every painter looks a name up in that store before it opens a file.
//!
//! ```rust
//! use chassis::assets;
//! use pushrod::image_data;
//!
//! let run = assets::key("run.png");
//!
//! assert_eq!(run, "chassis:assets/run.png");
//! assert!(image_data::is_png(&image_data::get(&run).unwrap()));
//! ```

use pushrod::image_data;
use std::sync::Once;

/// The start of every key [`key`] returns.
pub const PREFIX: &str = "chassis:assets/";

/// Embeds a file of `chassis/assets`, paired with its name there.
macro_rules! embed {
    ($name:literal) => {
        ($name, include_bytes!(concat!("../assets/", $name)) as &[u8])
    };
}

/// Every icon in `chassis/assets`, by its path there (such as `palette/button.png`).
pub const ICONS: &[(&str, &[u8])] = &[
    embed!("breakpoint_blank.png"),
    embed!("breakpoint_off.png"),
    embed!("breakpoint_on.png"),
    embed!("file.png"),
    embed!("form.png"),
    embed!("icon.png"),
    embed!("image.png"),
    embed!("menu.png"),
    embed!("run.png"),
    embed!("string.png"),
    embed!("palette/boxed_label.png"),
    embed!("palette/button.png"),
    embed!("palette/check_box.png"),
    embed!("palette/column.png"),
    embed!("palette/form.png"),
    embed!("palette/frame.png"),
    embed!("palette/glyph_button.png"),
    embed!("palette/group_box.png"),
    embed!("palette/icon.png"),
    embed!("palette/image.png"),
    embed!("palette/image_button.png"),
    embed!("palette/label.png"),
    embed!("palette/layout.png"),
    embed!("palette/link_label.png"),
    embed!("palette/list_view.png"),
    embed!("palette/panel.png"),
    embed!("palette/progress_bar.png"),
    embed!("palette/radio_button.png"),
    embed!("palette/row.png"),
    embed!("palette/scroll_bar.png"),
    embed!("palette/separator.png"),
    embed!("palette/slider.png"),
    embed!("palette/spacer.png"),
    embed!("palette/spin_box.png"),
    embed!("palette/spinner.png"),
    embed!("palette/switch.png"),
    embed!("palette/tab_view.png"),
    embed!("palette/table_view.png"),
    embed!("palette/text_field.png"),
    embed!("palette/validation_summary.png"),
    embed!("palette/widget.png"),
];

/// Puts every icon in [`ICONS`] into the image store under [`PREFIX`] and its path, once per
/// process.  [`key`] calls it; call it before drawing a key made some other way, such as
/// [`RUN_ICON`](crate::app::RUN_ICON).
pub fn install() {
    static INSTALLED: Once = Once::new();

    INSTALLED.call_once(|| {
        for (name, data) in ICONS {
            image_data::insert(&format!("{PREFIX}{name}"), *data);
        }
    });
}

/// Returns the name a widget draws one of Chassis's icons by.
///
/// # Arguments
///
/// * `name` - The icon's path in `chassis/assets`, such as `run.png` or `palette/button.png`.
///
/// # Returns
///
/// The image store key, such as `chassis:assets/run.png`.  The icons are in the store before
/// this returns.  A name that is not in [`ICONS`] gives a key with no picture, which draws
/// nothing.
pub fn key(name: &str) -> String {
    install();
    format!("{PREFIX}{name}")
}
