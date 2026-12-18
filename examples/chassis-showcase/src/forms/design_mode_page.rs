//! The `DesignModePage` form: select, move, and resize a form's widgets without triggering
//! them.
//!
//! The form holds the check box, the button, the sample form, and the readout; the handlers
//! turn design mode on and off and arrange the box.

use crate::app::AppState;
use crate::generated::ids::design_mode_page as w;
use pushrod::design::{DesignEdit, DesignMode};
use pushrod::engine::Ui;
use pushrod::event::{EngineEvent, Event};
use pushrod::form::LayoutSpec;
use pushrod::widget::WidgetId;
use pushrod_widgets::text::Text;

/// The grid a moved widget snaps to, in pixels.
pub const GRID: u32 = 8;

/// The layout the Arrange button gives the box: a column with spacing 4 and margin 6.
const COLUMN: (u8, [i32; 2]) = (1, [4, 6]);

/// Describes the selection for the readout.
///
/// # Arguments
///
/// * `selection` - The selected widgets.
///
/// # Returns
///
/// The readout text, such as `Selected: widget 41` or `Selected: nothing`.
pub fn readout(selection: &[WidgetId]) -> String {
    match selection {
        [] => "Selected: nothing".to_string(),
        [one] => format!("Selected: widget {one}"),
        many => format!("Selected: {} widgets", many.len()),
    }
}

/// "Design mode" was checked or cleared: the sample form is designed, or runs.
pub fn on_design_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    let Some(form) = state.widget(w::FORM) else {
        return;
    };
    let mode = checked.then(|| DesignMode::new(form).with_grid(GRID));

    // The form is part of this page, so it exists.
    let _ = ui.set_design_mode(mode);
}

/// "Arrange box as column" was clicked: the box gets a column layout, or loses it.
pub fn on_arrange_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    let Some(boxed) = state.widget(w::BOX) else {
        return;
    };
    let arranged = ui.widgets().get(boxed).is_some_and(|w| w.has_layout());
    let layout = if arranged {
        LayoutSpec::default()
    } else {
        LayoutSpec::new(COLUMN.0, COLUMN.1.to_vec())
    };

    // The same undoable edit a designer makes when a layout is chosen.
    if let Ok(edit) = DesignEdit::layout(ui.widgets(), boxed, layout)
        && ui.widgets().apply_design_edit(&edit).is_ok()
    {
        ui.record_command(edit);
    }
}

/// Shows the design selection on the readout line when it changes.
pub fn event(state: &mut AppState, ui: &mut Ui<AppState>, event: &Event) {
    if let Event::Engine(EngineEvent::DesignSelectionChanged { selection }) = event
        && let Some(line) = state
            .widget(w::READOUT)
            .and_then(|id| ui.get_mut::<Text>(id))
    {
        line.set_text(readout(selection));
    }
}

/// The page is leaving: the other pages run.
pub fn leave(_state: &mut AppState, ui: &mut Ui<AppState>) {
    let _ = ui.set_design_mode(None);
}
