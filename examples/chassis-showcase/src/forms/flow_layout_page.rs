//! The `FlowLayoutPage` form: tags wrap to the width of their panel; drag the slider to reflow
//! the wide one.
//!
//! The form holds the two panels, their tags, and the slider.  A form file cannot hold a flow
//! layout yet, so [`setup`] gives each panel its layout.

use crate::app::AppState;
use crate::generated::ids::flow_layout_page as w;
use pushrod::engine::{Engine, Ui};
use pushrod::form::FormHandle;
use pushrod::geometry::size;
use pushrod::layout::{Flow, Margin};
use pushrod::widget::Widget;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::slider::Slider;

/// Gives the two panels their flow layout.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();

    for index in [w::WIDE, w::NARROW] {
        if let Some(panel) = form.widget(index).and_then(|id| cache.get_mut(id)) {
            panel.set_layout(Box::new(Flow::new().spacing(8).margins(Margin {
                left: 12,
                top: 14,
                right: 12,
                bottom: 14,
            })));
        }
    }
}

/// The slider moved: the wide panel takes the slider's value as its width, and its tags reflow.
pub fn on_width_value_changed(state: &mut AppState, ui: &mut Ui<AppState>) {
    let Some(width) = state
        .widget(w::WIDTH)
        .and_then(|id| ui.get::<Slider>(id))
        .map(Slider::get_value)
    else {
        return;
    };

    if let Some(panel) = state.widget(w::WIDE).and_then(|id| ui.get_mut::<Panel>(id)) {
        let height = panel.get_size().h;

        panel.set_size(size(width as u32, height));
    }
}
