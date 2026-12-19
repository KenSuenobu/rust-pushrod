//! The `PointerShapesPage` form: Pushrod's own pointer set, and how widgets pick shapes.
//!
//! The form holds the grid of cells with their captions, the labels, the drag frames, and the
//! check boxes.  [`setup`] adds what a form file cannot hold yet: each cell's pointer shape and
//! artwork, the split view, the search field, and what is dragged and where it may drop.

use crate::app::{AppState, put, rebuild};
use crate::custom::PointerArt;
use crate::generated::ids::pointer_shapes_page as w;
use pushrod::dnd::{DragPayload, DragSource, DropTarget};
use pushrod::engine::{Engine, Ui};
use pushrod::event::{EngineEvent, Event};
use pushrod::form::FormHandle;
use pushrod::paint::TextJustify;
use pushrod::pointer::{Busy, PointerShape, PointerStyle};
use pushrod_widgets::split_view::sizing::Pane;
use pushrod_widgets::split_view::{SplitDirection, SplitView};
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The name [`setup`] records the split view under.
const SPLIT: &str = "pointer_shapes.split";

/// A file dragged in the drag demonstration.
#[derive(Debug)]
struct SampleFile;

/// Gives each cell its shape and artwork, and adds the split view, the search field, and the
/// drag source and drop targets.
pub fn setup(engine: &mut Engine<AppState>, state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();
    let cells = form
        .widget(w::GRID)
        .map(|grid| cache.children_of(grid).to_vec())
        .unwrap_or_default();

    // The cells are in the order of `PointerShape::ALL`; each holds a host panel for the
    // artwork, then its caption.
    for (cell, shape) in cells.into_iter().zip(PointerShape::ALL) {
        if let Some(panel) = cache.get_mut(cell) {
            panel.set_cursor(Some(shape));
        }

        if let [host, caption] = cache.children_of(cell)[..] {
            rebuild(cache, caption, Text::new(""), |text| {
                text.justify(TextJustify::Center)
            });
            crate::app::replace_host(cache, host, Box::new(PointerArt::new(shape)));
        }
    }

    let split = SplitView::new(SplitDirection::Horizontal)
        .pane(Pane::new(110).min(50))
        .pane(Pane::new(130).min(50));

    if let Some(split) = put(cache, form, w::SPLIT_HOST, split) {
        let panes = cache
            .get_as::<SplitView>(split)
            .map(SplitView::panes)
            .unwrap_or_default();

        for (pane, title) in panes.into_iter().zip(["Files", "Preview"]) {
            cache.add_child(pane, Box::new(Text::new(title).at(8, 6).size(100, 20)));
        }

        state.built.insert(SPLIT, split);
    }

    // A search field is made by `TextField::search`, which a form file cannot ask for.
    put(
        cache,
        form,
        w::SEARCH_HOST,
        TextField::search().with_text("Jane Doe"),
    );

    if let Some(source) = form.widget(w::SOURCE) {
        cache.set_drag_source(source, DragSource::new(|| DragPayload::new(SampleFile)));
    }

    if let Some(trash) = form.widget(w::TRASH) {
        cache.set_drop_target(trash, DropTarget::new().accepts::<SampleFile>());
    }

    if let Some(read_only) = form.widget(w::READ_ONLY) {
        cache.set_drop_target(read_only, DropTarget::new().accepts::<String>());
    }
}

/// "Use system pointers" was checked or cleared.
pub fn on_system_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    ui.set_pointer_style(if checked {
        PointerStyle::System
    } else {
        PointerStyle::Pushrod
    });
}

/// "Hide the pointer while typing" was checked or cleared.
pub fn on_hide_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    ui.widgets().set_hide_pointer_while_typing(checked);
}

/// "Progress over the whole window" was checked or cleared.
pub fn on_progress_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    ui.set_busy(if checked { Busy::Progress } else { Busy::Idle });
}

/// "Wait over the split view" was checked or cleared.
pub fn on_wait_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    if let Some(split) = state.built(SPLIT) {
        ui.set_busy_subtree(split, if checked { Busy::Wait } else { Busy::Idle });
    }
}

/// Shows the last `PointerShapeChanged` on the page's last line.
pub fn event(state: &mut AppState, ui: &mut Ui<AppState>, event: &Event) {
    if let Event::Engine(EngineEvent::PointerShapeChanged { shape }) = event
        && let Some(line) = state
            .widget(w::READOUT)
            .and_then(|id| ui.get_mut::<Text>(id))
    {
        line.set_text(format!("PointerShapeChanged({shape})"));
    }
}

/// The page is leaving: the other pages get the pointer as the application chose.
pub fn leave(state: &mut AppState, ui: &mut Ui<AppState>) {
    if let Some(split) = state.built(SPLIT) {
        ui.set_busy_subtree(split, Busy::Idle);
    }

    ui.set_busy(Busy::Idle);
    ui.set_pointer_style(PointerStyle::Pushrod);
    ui.widgets().set_hide_pointer_while_typing(true);
}
