//! The `GridLayoutPage` form: a calculator keypad at two widths; drag the slider to stretch the
//! wide one.
//!
//! The form holds the two panels, their display and keys, and the slider.  A form file cannot
//! hold a grid layout yet, so [`setup`] gives each panel its grid and places the keys.

use crate::app::AppState;
use crate::generated::ids::grid_layout_page as w;
use pushrod::engine::{Engine, Ui};
use pushrod::form::FormHandle;
use pushrod::geometry::size;
use pushrod::layout::{Align, Alignment, Grid, Margin};
use pushrod::widget::Widget;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::slider::Slider;

/// The column span of each key below the display, row by row: the `0` key spans two columns.
const SPANS: [&[usize]; 4] = [&[1, 1, 1, 1], &[1, 1, 1, 1], &[1, 1, 1, 1], &[2, 1, 1]];

/// Gives the two panels their grid: the display across the four columns, then the keys.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();

    for index in [w::NARROW, w::WIDE] {
        let Some(panel) = form.widget(index) else {
            continue;
        };
        let children = cache.children_of(panel).to_vec();
        let mut grid = Grid::new()
            .spacing(6)
            .margins(Margin::all(12))
            .align(Alignment::new(Align::Fill, Align::Fill));

        for column in 0..4 {
            grid = grid.column_stretch(column, 1);
        }

        let mut children = children.into_iter();

        if let Some(display) = children.next() {
            grid.place(display, 0, 0, 1, 4);
        }

        for (row, spans) in SPANS.iter().enumerate() {
            let mut column = 0;

            for (&span, key) in spans.iter().zip(children.by_ref()) {
                grid.place(key, row + 1, column, 1, span);
                column += span;
            }
        }

        if let Some(widget) = cache.get_mut(panel) {
            widget.set_layout(Box::new(grid));
        }
    }
}

/// The slider moved: the wide keypad takes the slider's value as its width, and its columns
/// stretch or narrow.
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
