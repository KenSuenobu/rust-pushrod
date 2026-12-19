//! The `ComboBoxPage` form: a text field with a drop-down list of suggestions.
//!
//! The form holds the labels and a host panel where each combo box goes.  A form file cannot
//! hold a combo box yet, so [`setup`] puts one in each panel.

use crate::app::{AppState, put};
use crate::generated::ids::combo_box_page as w;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod::widget::Widget;
use pushrod_widgets::combo_box::ComboBox;

/// Puts the three combo boxes in their host panels.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();
    let mut disabled = ComboBox::new(["Automatic", "Manual"]).with_text("Automatic");

    disabled.set_enabled(false);

    put(
        cache,
        form,
        w::FONT_HOST,
        ComboBox::new(["Courier", "Courier New", "Geneva", "Helvetica", "Times"])
            .with_text("Helvetica"),
    );
    put(
        cache,
        form,
        w::SIZE_HOST,
        ComboBox::new((6..=72).map(|points| points.to_string()))
            .with_text("12")
            .max_visible_rows(5),
    );
    put(cache, form, w::DISABLED_HOST, disabled);
}
