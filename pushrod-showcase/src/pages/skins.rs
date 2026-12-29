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

//! The Skins page: the same widgets painted the classic way and with a sample skin's pictures.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::geometry::size;
use pushrod::image_data;
use pushrod::paint::NineSlice;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::progress_bar::ProgressBar;
use pushrod_widgets::skin::{Skin, SkinPart, SkinState};
use pushrod_widgets::text_field::TextField;
use pushrod_widgets::theme::{self, Theme};

/// Skins: the classic look beside "Pebble", a sample skin.
pub struct SkinsPage;

/// Embeds one of the sample skin's pictures (`assets/skin/<name>.png`) in the program.
macro_rules! picture {
    ($name:literal) => {
        include_bytes!(concat!("../../../assets/skin/", $name, ".png")).as_slice()
    };
}

/// Returns "Pebble", the sample skin: rounded, shaded pictures for buttons, check boxes, fields
/// and progress bars.  The pictures are held in memory, as image resources are, so the page
/// needs no files at run time.
///
/// # Returns
///
/// The skin; a part or state it has no picture for is painted the classic way.
fn pebble() -> Skin {
    let mut skin = Skin::new();
    let mut add = |part, state, bytes: &'static [u8], margin| {
        skin.set(
            part,
            state,
            NineSlice::new(image_data::register(bytes), margin),
        );
    };

    add(SkinPart::Button, SkinState::Normal, picture!("button"), 6);
    add(
        SkinPart::Button,
        SkinState::Pressed,
        picture!("button-pressed"),
        6,
    );
    add(
        SkinPart::CheckBox,
        SkinState::Normal,
        picture!("check-box"),
        4,
    );
    add(
        SkinPart::CheckBox,
        SkinState::Pressed,
        picture!("check-box-pressed"),
        4,
    );
    add(
        SkinPart::TextField,
        SkinState::Normal,
        picture!("text-field"),
        4,
    );
    add(
        SkinPart::TextField,
        SkinState::Focused,
        picture!("text-field-focused"),
        4,
    );
    add(
        SkinPart::ProgressTrack,
        SkinState::Normal,
        picture!("progress-track"),
        5,
    );
    add(
        SkinPart::ProgressFill,
        SkinState::Normal,
        picture!("progress-fill"),
        3,
    );
    skin
}

/// Adds one column of widgets, built under whatever theme is current.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `parent` - The panel the column goes in.
fn column(ui: &mut ShowcaseUi<'_>, parent: WidgetId) {
    ui.widgets()
        .add_child(parent, Box::new(Button::new("OK").at(10, 10).size(100, 26)));
    ui.widgets().add_child(
        parent,
        Box::new(GlyphButton::new('+').at(120, 10).size(26, 26)),
    );
    ui.widgets().add_child(
        parent,
        Box::new(
            CheckBox::new("Remember me")
                .checked(true)
                .at(10, 46)
                .size(160, 20),
        ),
    );
    ui.widgets().add_child(
        parent,
        Box::new(
            TextField::new()
                .placeholder("Your name")
                .at(10, 76)
                .size(200, 26),
        ),
    );
    ui.widgets().add_child(
        parent,
        Box::new(
            ProgressBar::new(100.0)
                .value(60.0)
                .at(10, 114)
                .size(200, 16),
        ),
    );
}

impl Page for SkinsPage {
    fn name(&self) -> &'static str {
        "Skins"
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "Pictures in place of painting: the classic look beside a sample nine-slice skin."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 220));

        label(ui, root, 10, 10, 240, "Classic");
        label(ui, root, 270, 10, 240, "Pebble (a sample skin)");

        let mut classic = Panel::new().at(10, 34).size(240, 146);

        classic.set_color(Theme::classic().surface);

        let classic = ui.widgets().add_child(root, Box::new(classic));

        column(ui, classic);

        // A widget copies the skin from the theme when it is built, so set the theme, build,
        // and go back to the classic theme for the rest of the Showcase.
        let mut skinned = Theme::classic();

        skinned.skin = pebble();
        theme::set_theme(skinned);

        let mut pebble = Panel::new().at(270, 34).size(240, 146);

        pebble.set_color(Theme::classic().surface);

        let pebble = ui.widgets().add_child(root, Box::new(pebble));

        column(ui, pebble);
        theme::set_theme(Theme::classic());

        label(
            ui,
            root,
            10,
            190,
            500,
            "Same code in both columns: only the theme's skin differs.",
        );

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("skins.rs")
    }
}
