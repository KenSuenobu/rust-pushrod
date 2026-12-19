//! The `ImageButtonPage` form: a button that shows a picture, with or without a label.
//!
//! The form holds every button, its label, and its picture (the image resource
//! `IMAGE_BUTTON_ICON`).  Where the picture sits, the toggle and activate-on-press behavior, and
//! the pressed picture are not properties yet, so [`setup`] sets them.

use crate::app::{AppState, rebuild};
use crate::generated::ids::image_button_page as w;
use crate::generated::ids::images;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod_widgets::image_button::{ImageButton, ImagePosition};

/// Places each button's picture and sets what the form cannot hold.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    // The picture a pressed button shows when it has its own (white, for the inverted fill).
    let pressed = engine
        .resources()
        .image(images::IMAGE_BUTTON_ICON_PRESSED)
        .map(|image| image.key().to_string());
    let cache = engine.widgets();

    for (index, position) in [
        (w::ONLY, ImagePosition::Only),
        (w::LEFT, ImagePosition::Left),
        (w::RIGHT, ImagePosition::Right),
        (w::ABOVE, ImagePosition::Above),
        (w::BELOW, ImagePosition::Below),
    ] {
        if let Some(button) = form
            .widget(index)
            .and_then(|id| cache.get_as_mut::<ImageButton>(id))
        {
            button.set_position(position);
        }
    }

    if let Some(id) = form.widget(w::TOGGLE) {
        rebuild(cache, id, ImageButton::new("", ""), |button| {
            let mut button = button.toggle();

            button.set_checked(true);
            button
        });
    }

    if let (Some(id), Some(pressed)) = (form.widget(w::PRESSED), pressed) {
        rebuild(cache, id, ImageButton::new("", ""), |button| {
            button.pressed_image(pressed)
        });
    }

    if let Some(id) = form.widget(w::ON_PRESS) {
        rebuild(cache, id, ImageButton::new("", ""), |button| {
            button.activate_on_press()
        });
    }
}
