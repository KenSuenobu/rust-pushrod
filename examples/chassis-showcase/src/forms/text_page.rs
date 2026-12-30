//! The `TextPage` form: static text that is justified, truncated, wrapped, and selectable.
//!
//! The form holds every text and where it sits.  A form file stores a text's words and color,
//! but not how it is justified, truncated, or wrapped, or whether it can be selected, so
//! [`setup`] sets those.

use crate::app::{AppState, rebuild};
use crate::generated::ids::text_page as w;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod::paint::{Truncate, Wrap};
use pushrod_widgets::text::{Text, TextJustify};

/// Justifies, truncates, and wraps the page's samples, and makes the last one selectable.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();

    for (index, justify) in [
        (w::JUSTIFY_CENTER, TextJustify::Center),
        (w::JUSTIFY_RIGHT, TextJustify::Right),
    ] {
        if let Some(id) = form.widget(index) {
            rebuild(cache, id, Text::new(""), |text| text.justify(justify));
        }
    }

    for (index, mode) in [
        (w::TRUNCATE_END, Truncate::End),
        (w::TRUNCATE_START, Truncate::Start),
        (w::TRUNCATE_MIDDLE, Truncate::Middle),
    ] {
        if let Some(text) = form
            .widget(index)
            .and_then(|id| cache.get_as_mut::<Text>(id))
        {
            text.set_truncate(mode);
        }
    }

    if let Some(text) = form
        .widget(w::PARAGRAPH)
        .and_then(|id| cache.get_as_mut::<Text>(id))
    {
        text.set_wrap(Wrap::Word);
        text.set_max_lines(Some(4));
    }

    if let Some(text) = form
        .widget(w::SELECTABLE)
        .and_then(|id| cache.get_as_mut::<Text>(id))
    {
        text.set_selectable(true);
    }
}
