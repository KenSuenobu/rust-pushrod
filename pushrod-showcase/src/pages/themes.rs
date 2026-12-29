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

//! The Themes page: the same widgets built under the classic theme and under a custom one.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::color::Color;
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::frame::Frame;
use pushrod_widgets::link_label::LinkLabel;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text_field::TextField;
use pushrod_widgets::theme::{self, Theme};

/// Themes: the classic look beside a custom "Sand" theme.
pub struct ThemesPage;

/// Returns the custom theme the page shows: warm faces, brown text and borders, two-pixel borders.
///
/// # Returns
///
/// The classic theme with its colors and border width changed.
fn sand() -> Theme {
    let mut sand = Theme::classic();

    sand.background = Color::RGB(250, 240, 220);
    sand.surface = Color::RGB(232, 218, 192);
    sand.text = Color::RGB(60, 40, 20);
    sand.border = Color::RGB(120, 80, 40);
    sand.placeholder = Color::RGB(160, 130, 100);
    sand.link = Color::RGB(0, 100, 120);
    sand.border_width = 2;
    sand
}

/// Adds one column of widgets, built under whatever theme is current.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `parent` - The panel the column goes in.
fn column(ui: &mut ShowcaseUi<'_>, parent: WidgetId) {
    ui.widgets()
        .add_child(parent, Box::new(Button::new("OK").at(10, 10).size(100, 24)));
    ui.widgets().add_child(
        parent,
        Box::new(CheckBox::new("Remember me").at(10, 44).size(160, 20)),
    );
    ui.widgets().add_child(
        parent,
        Box::new(
            TextField::new()
                .placeholder("Your name")
                .at(10, 74)
                .size(200, 26),
        ),
    );
    ui.widgets().add_child(
        parent,
        Box::new(LinkLabel::new("Read the guide").at(10, 110).size(160, 20)),
    );
    ui.widgets()
        .add_child(parent, Box::new(Frame::new().at(10, 140).size(200, 30)));
}

impl Page for ThemesPage {
    fn name(&self) -> &'static str {
        "Themes"
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "The colors and metrics widgets draw with: the classic theme beside a custom one."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 250));

        label(ui, root, 10, 10, 240, "Classic");
        label(ui, root, 270, 10, 240, "Sand (a custom theme)");

        let mut classic = Panel::new().at(10, 34).size(240, 180);

        classic.set_color(Theme::classic().surface);

        let classic = ui.widgets().add_child(root, Box::new(classic));

        column(ui, classic);

        // A widget copies its colors from the theme when it is built, so set the theme, build,
        // and go back to the classic theme for the rest of the Showcase.
        theme::set_theme(sand());

        let mut themed = Panel::new().at(270, 34).size(240, 180);

        themed.set_color(theme::theme().surface);

        let themed = ui.widgets().add_child(root, Box::new(themed));

        column(ui, themed);
        theme::set_theme(Theme::classic());

        label(
            ui,
            root,
            10,
            224,
            500,
            "Same code in both columns: only the theme differs.",
        );

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("themes.rs")
    }
}
