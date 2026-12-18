//! The `ImagePage` form: a picture centered, stretched, fitted, and tiled, and one that can be
//! clicked.
//!
//! The form holds every image and its path.  How a picture fits its box and whether it reports
//! clicks are not properties yet, so [`setup`] sets them.

use crate::app::{AppState, rebuild};
use crate::generated::ids::image_page as w;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod_widgets::image_widget::{FitMode, ImageWidget};

/// Sets how each picture fits, and makes the last one clickable.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();

    for (index, fit) in [
        (w::CENTER, FitMode::Center),
        (w::STRETCH, FitMode::Stretch),
        (w::FIT, FitMode::Fit),
        (w::TILE, FitMode::Tile),
    ] {
        if let Some(image) = form
            .widget(index)
            .and_then(|id| cache.get_as_mut::<ImageWidget>(id))
        {
            image.set_fit(fit);
        }
    }

    if let Some(id) = form.widget(w::CLICKABLE) {
        rebuild(cache, id, ImageWidget::new(""), ImageWidget::clickable);
    }
}
