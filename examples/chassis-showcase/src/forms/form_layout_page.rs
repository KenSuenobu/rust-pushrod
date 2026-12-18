//! The `FormLayoutPage` form: drag the slider to resize the form and watch the labels move
//! above their fields.
//!
//! The form holds the slider and the gray panel, whose rows a form layout arranges.

use crate::app::AppState;
use crate::generated::ids::form_layout_page as w;
use pushrod::engine::Ui;
use pushrod::geometry::size;
use pushrod::widget::Widget;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::slider::Slider;

/// The slider moved: the panel takes the slider's value as its width, and its rows follow.
pub fn on_width_value_changed(state: &mut AppState, ui: &mut Ui<AppState>) {
    let Some(width) = state
        .widget(w::WIDTH)
        .and_then(|id| ui.get::<Slider>(id))
        .map(Slider::get_value)
    else {
        return;
    };

    if let Some(panel) = state.widget(w::FORM).and_then(|id| ui.get_mut::<Panel>(id)) {
        let height = panel.get_size().h;

        panel.set_size(size(width as u32, height));
    }
}
