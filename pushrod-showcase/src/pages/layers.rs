// Pushrod
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! The Layers page: cache hints, the texture count and memory, moving or hiding a widget
//! without repainting it, and the dirty-rectangle redraw that copies only what changed.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::cache::{CacheHint, WidgetCache};
use pushrod::color::Color;
use pushrod::event::{EngineEvent, Event};
use pushrod::geometry::{Rect, point, size};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;
use std::cell::Cell;

/// The index of the tray among the page's children.
const TRAY: usize = 1;

/// The index of the Move box button among the page's children.
const MOVE: usize = 2;

/// The index of the Hide box button among the page's children.
const HIDE: usize = 3;

/// The index of the Refresh button among the page's children.
const REFRESH: usize = 4;

/// The index of the texture readout among the page's children.
const READOUT: usize = 5;

/// How far each press of Move box moves the box, in pixels.
const STEP: i32 = 60;

/// The widest the box's travel across the tray goes, in pixels.
const TRAVEL: i32 = 420;

/// The index of the redraw readout among the page's children.
const REDRAWS: usize = 7;

thread_local! {
    /// How many frames were redrawn only in part, and the last one's area, from the
    /// [`EngineEvent::PartialRedraw`] events seen so far.
    static PARTIAL_REDRAWS: Cell<(usize, Option<Rect>)> = const { Cell::new((0, None)) };
}

/// Layers: which widgets keep a texture of their own, and what that costs.
pub struct LayersPage;

/// Describes the frames redrawn only in part.
///
/// # Arguments
///
/// * `count` - How many frames were redrawn in part.
/// * `last` - The last one's area, or `None` before the first.
///
/// # Returns
///
/// The readout text, such as `Partial redraws: 3    Last: 100 x 24 at (10, 154)`.
fn redraw_readout(count: usize, last: Option<Rect>) -> String {
    match last {
        Some(area) => format!(
            "Partial redraws: {count}    Last: {} x {} at ({}, {})",
            area.w, area.h, area.x, area.y
        ),
        None => format!("Partial redraws: {count}"),
    }
}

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

impl Page for LayersPage {
    fn name(&self) -> &'static str {
        "Layers"
    }

    fn group(&self) -> Group {
        Group::Core
    }

    fn description(&self) -> &'static str {
        "Cache hints decide which widgets keep a texture of their own."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 284));

        label(
            ui,
            root,
            10,
            10,
            500,
            "A tray of widgets, each with a cache hint",
        );

        let mut tray = Panel::new().at(10, 34).size(500, 110);

        tray.set_color(Color::RGBA(225, 225, 225, 255));

        let tray = ui.widgets().add_child(root, Box::new(tray));

        for (y, hint, text) in [
            (
                8,
                CacheHint::Parent,
                "Parent: painted into the tray at once",
            ),
            (
                30,
                CacheHint::Auto,
                "Auto: joins the tray once it stops changing",
            ),
            (52, CacheHint::Own, "Own: always a texture of its own"),
        ] {
            let mut line = Text::new(text).at(10, y).size(480, 18);

            line.set_cache_hint(hint);
            ui.widgets().add_child(tray, Box::new(line));
        }

        let mut moving = Panel::new().at(10, 78).size(40, 24);

        moving.set_color(Color::RGBA(60, 90, 160, 255));
        moving.set_cache_hint(CacheHint::Own);
        ui.widgets().add_child(tray, Box::new(moving));

        for (x, text) in [(10, "Move box"), (120, "Hide box"), (230, "Refresh")] {
            ui.widgets()
                .add_child(root, Box::new(Button::new(text).at(x, 154).size(100, 24)));
        }

        label(
            ui,
            root,
            10,
            190,
            500,
            "Press Refresh to count the textures",
        );
        label(
            ui,
            root,
            10,
            214,
            500,
            "Moving or hiding the box copies textures again; nothing is repainted.",
        );
        label(ui, root, 10, 238, 500, &redraw_readout(0, None));

        root
    }

    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        // Counted on every frame, but shown only when a button is pressed, so showing it never
        // causes another redraw to count.
        if let Event::Engine(EngineEvent::PartialRedraw { area }) = event {
            PARTIAL_REDRAWS.with(|seen| seen.set((seen.get().0 + 1, Some(*area))));
            return;
        }

        let Event::Clicked { id, .. } = event else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();
        let (Some(&tray), Some(&readout_id)) = (children.get(TRAY), children.get(READOUT)) else {
            return;
        };
        let moving = ui.widgets().children_of(tray).last().copied();

        if let Some(moving) = moving
            && let Some(widget) = ui.widgets().get_mut(moving)
        {
            if children.get(MOVE) == Some(id) {
                let x = (widget.get_origin().x - 10 + STEP) % TRAVEL + 10;

                widget.set_origin(point(x, 78));
            } else if children.get(HIDE) == Some(id) {
                let hidden = widget.is_hidden();

                widget.set_hidden(!hidden);
            } else if children.get(REFRESH) != Some(id) {
                return;
            }
        }

        let text = readout(ui.widgets());

        if let Some(line) = ui.get_mut::<Text>(readout_id) {
            line.set_text(text);
        }

        let (count, last) = PARTIAL_REDRAWS.with(Cell::get);

        if let Some(&redraws) = children.get(REDRAWS)
            && let Some(line) = ui.get_mut::<Text>(redraws)
        {
            line.set_text(redraw_readout(count, last));
        }
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("layers.rs")
    }
}
