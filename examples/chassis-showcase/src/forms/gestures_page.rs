//! The `GesturesPage` form: a zoomable picture and a list that coasts.
//!
//! The form holds the headings, the three panels, the list with its rows, the notes, and the
//! check box.  [`setup`] puts the page's own widgets (the two pictures and the motion lines) in
//! their host panels.

use crate::app::{AppState, put};
use crate::custom::{MotionLines, ZoomCanvas};
use crate::generated::ids::gestures_page as w;
use pushrod::engine::{Engine, Ui};
use pushrod::event::Event;
use pushrod::form::{FormHandle, FormIndex};
use pushrod::geometry::Rect;
use pushrod::paint::Wrap;
use pushrod_widgets::list_view::ListView;
use pushrod_widgets::text::Text;

/// The text under the pinch panel before anything was pinched.
const PINCH_NOTE: &str = "Pinch(scale)";

/// Puts the pictures and the motion lines in their host panels, and scrolls the list.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();

    // Too long for one line over a panel: it wraps.
    if let Some(heading) = form
        .widget(w::FLICK_HEADING)
        .and_then(|id| cache.get_as_mut::<Text>(id))
    {
        heading.set_wrap(Wrap::Word);
    }

    let mut canvas = |host: FormIndex, zoom: f32, hint: bool| {
        // The picture starts in the middle of its host panel.
        let Some(extent) = form
            .widget(host)
            .and_then(|id| cache.get(id))
            .map(|panel| panel.get_size())
        else {
            return;
        };

        put(
            cache,
            form,
            host,
            ZoomCanvas::new(Rect::new(0, 0, extent.w, extent.h), zoom, hint),
        );
    };

    canvas(w::PINCH_HOST, 1.0, true);
    canvas(w::ZOOMED_HOST, 2.0, false);

    if let Some(list) = form
        .widget(w::LIST)
        .and_then(|id| cache.get_as_mut::<ListView>(id))
    {
        list.scroll_to_row(30);
    }

    put(cache, form, w::MOTION_HOST, MotionLines::new());
}

/// "Reduce motion" was checked or cleared: a flick stops at once, or coasts.
pub fn on_reduce_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    ui.set_reduced_motion(checked);
}

/// A picture was pinched: the note under the pinch panel shows its zoom.
pub fn event(state: &mut AppState, ui: &mut Ui<AppState>, event: &Event) {
    let Event::ValueChanged { id } = event else {
        return;
    };
    let Some(zoom) = ui.get::<ZoomCanvas>(*id).map(ZoomCanvas::zoom) else {
        return;
    };

    if let Some(text) = state
        .widget(w::PINCH_NOTE)
        .and_then(|id| ui.get_mut::<Text>(id))
    {
        text.set_text(format!("{PINCH_NOTE}: zoom {zoom:.1}x"));
    }
}

/// The page is leaving: the other pages animate as the application chose.
pub fn leave(_state: &mut AppState, ui: &mut Ui<AppState>) {
    ui.set_reduced_motion(false);
}
