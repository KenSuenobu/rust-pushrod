//! The `IconPage` form: icons idle, selected, and disabled, with pictures from the project's
//! image resources.
//!
//! The form holds every icon, its caption, and its pictures.  The last icon shows a picture
//! held in memory, which only code can put there, so [`setup`] does.

use crate::app::AppState;
use crate::generated::ids::icon_page as w;
use crate::generated::ids::images;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod_widgets::icon_widget::IconWidget;

/// Stores the disk picture's bytes in memory and shows them in the last icon.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let Some(bytes) = engine
        .resources()
        .image(images::ICON_DISK)
        .map(|image| image.data().to_vec())
    else {
        return;
    };
    // The key names the bytes; any widget that is given it draws them.
    let key = pushrod::image_data::register(bytes);

    if let Some(icon) = form
        .widget(w::IN_MEMORY)
        .and_then(|id| engine.widgets().get_as_mut::<IconWidget>(id))
    {
        icon.set_path(key);
    }
}
