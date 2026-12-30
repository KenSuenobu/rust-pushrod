//! The `ThemesPage` form: the same widgets under the classic theme and under a custom one.
//!
//! The form holds the classic column.  A widget copies its look from the theme that is current
//! when it is built, so [`setup`] builds the other column while the custom theme is set.

use crate::app::{AppState, put};
use crate::generated::ids::themes_page as w;
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod::widget::Widget;
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::frame::Frame;
use pushrod_widgets::link_label::LinkLabel;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text_field::TextField;
use pushrod_widgets::theme::{self, Theme};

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

/// Puts the "Sand" column in its host panel, then sets the classic theme again for the rest of
/// the window.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();

    theme::set_theme(sand());

    let mut column = Panel::new();

    column.set_color(theme::theme().surface);

    if let Some(column) = put(cache, form, w::SAND_HOST, column) {
        let widgets: [Box<dyn Widget>; 5] = [
            Box::new(Button::new("OK").at(10, 10).size(100, 24)),
            Box::new(CheckBox::new("Remember me").at(10, 44).size(160, 20)),
            Box::new(
                TextField::new()
                    .placeholder("Your name")
                    .at(10, 74)
                    .size(200, 26),
            ),
            Box::new(LinkLabel::new("Read the guide").at(10, 110).size(160, 20)),
            Box::new(Frame::new().at(10, 140).size(200, 30)),
        ];

        for widget in widgets {
            cache.add_child(column, widget);
        }
    }

    theme::set_theme(Theme::classic());
}
