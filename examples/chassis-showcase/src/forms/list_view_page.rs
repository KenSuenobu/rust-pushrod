//! The `ListViewPage` form: rows of text, selected by click or keyboard.
//!
//! The form holds the four lists with their rows (the `items` property) and their selection
//! mode.  Which rows start selected is not a property, so [`setup`] selects them.

use crate::app::AppState;
use crate::generated::ids::list_view_page as w;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod_widgets::list_view::ListView;

/// Selects the rows the page opens with.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();

    if let Some(list) = form
        .widget(w::SINGLE)
        .and_then(|id| cache.get_as_mut::<ListView>(id))
    {
        list.select(1);
    }

    if let Some(list) = form
        .widget(w::MULTIPLE)
        .and_then(|id| cache.get_as_mut::<ListView>(id))
    {
        list.select_range(0..2);
    }
}
