//! The `SpinnerPage` form: a running spinner, two stopped ones, and the outline-mode hourglass.
//!
//! The form holds every spinner.  A running spinner turns only while the engine animates it,
//! which a form file cannot ask for, so [`setup`] does; it also turns outline mode on.

use crate::app::AppState;
use crate::generated::ids::spinner_page as w;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod_widgets::spinner::Spinner;

/// Starts the running spinner's animation, and draws the last one as an hourglass.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();

    if let Some(busy) = form.widget(w::BUSY) {
        cache.request_animation(busy);
    }

    if let Some(spinner) = form
        .widget(w::OUTLINE)
        .and_then(|id| cache.get_as_mut::<Spinner>(id))
    {
        spinner.set_outline_mode(true);
    }
}
