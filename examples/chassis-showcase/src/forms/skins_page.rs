//! The `SkinsPage` form: the same widgets painted the classic way and with a sample skin's
//! pictures.
//!
//! The form holds the classic column.  A widget copies the skin from the theme that is current
//! when it is built, so [`setup`] builds the other column while the skinned theme is set.

use crate::app::{AppState, put};
use crate::generated::ids::skins_page as w;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod::image_data;
use pushrod::paint::NineSlice;
use pushrod::widget::Widget;
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::progress_bar::ProgressBar;
use pushrod_widgets::skin::{Skin, SkinPart, SkinState};
use pushrod_widgets::text_field::TextField;
use pushrod_widgets::theme::{self, Theme};

/// Embeds one of the sample skin's pictures (`assets/skin/<name>.png`) in the program.
macro_rules! picture {
    ($name:literal) => {
        include_bytes!(concat!("../../../../assets/skin/", $name, ".png")).as_slice()
    };
}

/// Returns "Pebble", the sample skin: rounded, shaded pictures for buttons, check boxes, fields
/// and progress bars, each with the margin its corners keep.
///
/// # Returns
///
/// The skin; a part or state it has no picture for is painted the classic way.
fn pebble() -> Skin {
    use SkinPart::{Button, CheckBox, ProgressFill, ProgressTrack, TextField};
    use SkinState::{Focused, Normal, Pressed};

    let mut skin = Skin::new();

    for (part, state, bytes, margin) in [
        (Button, Normal, picture!("button"), 6),
        (Button, Pressed, picture!("button-pressed"), 6),
        (CheckBox, Normal, picture!("check-box"), 4),
        (CheckBox, Pressed, picture!("check-box-pressed"), 4),
        (TextField, Normal, picture!("text-field"), 4),
        (TextField, Focused, picture!("text-field-focused"), 4),
        (ProgressTrack, Normal, picture!("progress-track"), 5),
        (ProgressFill, Normal, picture!("progress-fill"), 3),
    ] {
        skin.set(
            part,
            state,
            NineSlice::new(image_data::register(bytes), margin),
        );
    }

    skin
}

/// Puts the "Pebble" column in its host panel, then sets the classic theme again for the rest of
/// the window.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();
    let mut skinned = Theme::classic();

    skinned.skin = pebble();
    theme::set_theme(skinned);

    let mut column = Panel::new();

    column.set_color(Theme::classic().surface);

    if let Some(column) = put(cache, form, w::PEBBLE_HOST, column) {
        let widgets: [Box<dyn Widget>; 5] = [
            Box::new(Button::new("OK").at(10, 10).size(100, 26)),
            Box::new(GlyphButton::new('+').at(120, 10).size(26, 26)),
            Box::new(
                CheckBox::new("Remember me")
                    .checked(true)
                    .at(10, 46)
                    .size(160, 20),
            ),
            Box::new(
                TextField::new()
                    .placeholder("Your name")
                    .at(10, 76)
                    .size(200, 26),
            ),
            Box::new(
                ProgressBar::new(100.0)
                    .value(60.0)
                    .at(10, 114)
                    .size(200, 16),
            ),
        ];

        for widget in widgets {
            cache.add_child(column, widget);
        }
    }

    theme::set_theme(Theme::classic());
}
