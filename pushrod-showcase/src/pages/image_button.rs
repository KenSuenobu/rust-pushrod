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

//! The Image Button page: the five picture positions, a toggle, per-state pictures, and a
//! disabled button.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::color::Color;
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::image_button::{ImageButton, ImagePosition};

/// The picture every button shows (black, on a transparent background).
const ICON: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../assets/image-button-icon.png"
);

/// The picture a pressed button shows when it has its own (white, for the inverted fill).
const ICON_PRESSED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../assets/image-button-icon-pressed.png"
);

/// Image Button: a button that shows a picture, with or without a label.
pub struct ImageButtonPage;

impl Page for ImageButtonPage {
    fn name(&self) -> &'static str {
        "Image Button"
    }

    fn widget_types(&self) -> &'static [&'static str] {
        &["pushrod.image_button"]
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "A button that shows a picture: alone, or left of, right of, above, or below its label."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 250));

        label(
            ui,
            root,
            10,
            10,
            480,
            "Picture only, left, right, above, and below",
        );

        let positions = [
            ("", ImagePosition::Only, 40),
            ("Left", ImagePosition::Left, 100),
            ("Right", ImagePosition::Right, 100),
            ("Above", ImagePosition::Above, 70),
            ("Below", ImagePosition::Below, 70),
        ];
        let mut x = 10;

        for (text, position, width) in positions {
            let mut button = ImageButton::new(ICON, text)
                .at(x, 34)
                .size(width, 44)
                .position(position);

            button.set_color(Color::WHITE);
            ui.widgets().add_child(root, Box::new(button));
            x += width as i32 + 10;
        }

        label(
            ui,
            root,
            10,
            94,
            480,
            "Toggle, own pressed picture, disabled",
        );

        let mut toggle = ImageButton::new(ICON, "Toggle")
            .at(10, 118)
            .size(100, 28)
            .toggle();

        toggle.set_color(Color::WHITE);
        toggle.set_checked(true);
        ui.widgets().add_child(root, Box::new(toggle));

        let mut pressed = ImageButton::new(ICON, "Pressed")
            .at(120, 118)
            .size(100, 28)
            .pressed_image(ICON_PRESSED);

        pressed.set_color(Color::WHITE);
        ui.widgets().add_child(root, Box::new(pressed));

        let mut disabled = ImageButton::new(ICON, "Disabled")
            .at(230, 118)
            .size(100, 28);

        disabled.set_color(Color::WHITE);
        disabled.set_enabled(false);
        ui.widgets().add_child(root, Box::new(disabled));

        label(
            ui,
            root,
            10,
            162,
            480,
            "Mnemonic: Alt+S, and activate on press",
        );

        let mut save = ImageButton::new(ICON, "_Save").at(10, 186).size(100, 28);

        save.set_color(Color::WHITE);
        ui.widgets().add_child(root, Box::new(save));

        let mut fast = ImageButton::new(ICON, "On press")
            .at(120, 186)
            .size(100, 28)
            .activate_on_press();

        fast.set_color(Color::WHITE);
        ui.widgets().add_child(root, Box::new(fast));

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("image_button.rs")
    }
}
