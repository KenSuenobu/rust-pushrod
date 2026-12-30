//! The `LayersPage` form: which widgets keep a texture of their own, and what that costs.
//!
//! The form holds the tray, its lines, the box, and the buttons.  A cache hint is not a
//! property yet, so [`setup`] gives each line and the box its hint.

use crate::app::AppState;
use crate::generated::ids::layers_page as w;
use pushrod::cache::{CacheHint, WidgetCache};
use pushrod::engine::{Engine, Ui};
use pushrod::event::{EngineEvent, Event};
use pushrod::form::FormHandle;
use pushrod::geometry::{Rect, point};
use pushrod_widgets::text::Text;

/// How far each press of Move box moves the box, in pixels.
const STEP: i32 = 60;

/// The widest the box's travel across the tray goes, in pixels.
const TRAVEL: i32 = 420;

/// Describes the textures the window's widgets hold.
///
/// # Arguments
///
/// * `cache` - The window's widgets.
///
/// # Returns
///
/// The readout text, such as `Textures: 12    Memory: 3,200 KiB`.
pub fn readout(cache: &WidgetCache) -> String {
    format!(
        "Textures: {}    Memory: {} KiB",
        cache.texture_count(),
        cache.texture_memory() / 1024
    )
}

/// Describes the partial redraws seen so far.
///
/// # Arguments
///
/// * `count` - How many there were.
/// * `last` - The area of the last one.
///
/// # Returns
///
/// The readout text, such as `Partial redraws: 3    Last: 80 x 40 at (262, 180)`.
fn redraw_readout(count: usize, last: Option<Rect>) -> String {
    match last {
        Some(area) => format!(
            "Partial redraws: {count}    Last: {} x {} at ({}, {})",
            area.w, area.h, area.x, area.y
        ),
        None => format!("Partial redraws: {count}"),
    }
}

/// Shows the texture count and memory, and the partial redraws, on the readout lines.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback handle.
fn refresh(state: &AppState, ui: &mut Ui<AppState>) {
    let text = readout(ui.widgets());

    if let Some(line) = state
        .widget(w::READOUT)
        .and_then(|id| ui.get_mut::<Text>(id))
    {
        line.set_text(text);
    }

    let (count, last) = state.page_data.partial_redraws;

    if let Some(line) = state
        .widget(w::REDRAWS)
        .and_then(|id| ui.get_mut::<Text>(id))
    {
        line.set_text(redraw_readout(count, last));
    }
}

/// Gives the three lines and the box their cache hints.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();

    for (index, hint) in [
        (w::PARENT_LINE, CacheHint::Parent),
        (w::AUTO_LINE, CacheHint::Auto),
        (w::OWN_LINE, CacheHint::Own),
        (w::MOVING, CacheHint::Own),
    ] {
        if let Some(widget) = form.widget(index).and_then(|id| cache.get_mut(id)) {
            widget.set_cache_hint(hint);
        }
    }
}

/// Move box was clicked: the box steps across the tray, and the readout counts again.
pub fn on_move_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    if let Some(widget) = state
        .widget(w::MOVING)
        .and_then(|id| ui.widgets().get_mut(id))
    {
        let x = (widget.get_origin().x - 10 + STEP) % TRAVEL + 10;

        widget.set_origin(point(x, 78));
    }

    refresh(state, ui);
}

/// Hide box was clicked: the box hides or shows, and the readout counts again.
pub fn on_hide_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    if let Some(widget) = state
        .widget(w::MOVING)
        .and_then(|id| ui.widgets().get_mut(id))
    {
        let hidden = widget.is_hidden();

        widget.set_hidden(!hidden);
    }

    refresh(state, ui);
}

/// Refresh was clicked: the readout counts the textures.
pub fn on_refresh_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    refresh(state, ui);
}

/// Counts the partial redraws.  They are shown only when a button is pressed, so showing them
/// never causes another one to count.
pub fn event(state: &mut AppState, ui: &mut Ui<AppState>, event: &Event) {
    if let Event::Engine(EngineEvent::PartialRedraw { area }) = event {
        let (count, last) = &mut state.page_data.partial_redraws;

        *count += 1;
        *last = Some(*area);
    }
}
