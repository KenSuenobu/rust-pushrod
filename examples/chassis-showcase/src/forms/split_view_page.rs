//! The `SplitViewPage` form: panes with draggable dividers.
//!
//! The form holds the labels, the "Outline dragging" check box, and a host panel where each
//! split view goes.  A form file cannot hold a split view yet, so [`setup`] puts one in each
//! panel.

use crate::app::{AppState, put, remember};
use crate::generated::ids::split_view_page as w;
use pushrod::drawing_mode::DrawingMode;
use pushrod::engine::{Engine, Ui};
use pushrod::form::FormHandle;
use pushrod_widgets::split_view::sizing::Pane;
use pushrod_widgets::split_view::{SplitDirection, SplitView};
use pushrod_widgets::text::Text;

/// Puts the two split views in their host panels.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();
    let mail = SplitView::new(SplitDirection::Horizontal)
        .pane(Pane::new(140).min(80).collapsible())
        .pane(Pane::new(300).min(120));

    if let Some(mail) = put(cache, form, w::MAIL_HOST, mail) {
        // The name is what the divider's position is remembered under.
        remember(cache, mail, "split_view.mail");

        let panes = cache
            .get_as::<SplitView>(mail)
            .map(SplitView::panes)
            .unwrap_or_default();

        if let [list, detail] = panes[..] {
            for (pane, lines) in [
                (list, &["Inbox", "Drafts", "Sent"][..]),
                (
                    detail,
                    &["Subject: Weekly report", "From: reports@example.com"][..],
                ),
            ] {
                for (row, line) in lines.iter().enumerate() {
                    cache.add_child(
                        pane,
                        Box::new(Text::new(*line).at(8, 4 + row as i32 * 22).size(260, 20)),
                    );
                }
            }
        }
    }

    let stacked = SplitView::new(SplitDirection::Vertical)
        .outline_mode()
        .pane(Pane::new(20).min(10))
        .pane(Pane::new(20).min(10).stretch(1))
        .pane(Pane::new(20).min(10));

    if let Some(stacked) = put(cache, form, w::STACKED_HOST, stacked) {
        remember(cache, stacked, "split_view.stacked");
    }
}

/// "Outline dragging everywhere" was checked or cleared.  This is the engine-wide drawing mode,
/// switched at run time: every split view, table column, slider, and scroll bar then drags in
/// outline mode.
pub fn on_outline_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    ui.set_drawing_mode(if checked {
        DrawingMode::Outline
    } else {
        DrawingMode::Live
    });
}

/// The page is leaving: the other pages drag as the application chose.
pub fn leave(_state: &mut AppState, ui: &mut Ui<AppState>) {
    ui.set_drawing_mode(DrawingMode::Live);
}
