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

//! # The Live tab
//!
//! What the project drawer shows while an application runs: a **Resources** / **Live** switch
//! above its sections and, in the Live tab, the application, the **Pick Widget** button, and the
//! tree of its widgets.  The switch is only there while there is an application to look into.

use std::collections::BTreeMap;

use pushrod::appearance::StateStyle;
use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::font::Font;
use pushrod::geometry::{Rect, Size, size};
use pushrod::layout::{ChildInfo, Layout, SizeHint};
use pushrod::widget::{VisualState, Widget, WidgetId};
use pushrod_extra_widgets::segmented_control::{
    Segment, SegmentMode, SegmentedControl, SegmentedControlCallbacks,
};
use pushrod_extra_widgets::tree_view::{TreeSource, TreeView};
use pushrod_widgets::button::Button;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;

use super::protocol::{LiveWindow, Target};
use super::{select, show_tab};
use crate::app::ChassisState;
use crate::editors::table::set_hidden;
use crate::project_drawer::{ProjectDrawerIds, SECTION_X};
use crate::workspace::{CAPTION_COLOR, CAPTION_SIZE, DRAWER_W, PANE_COLOR};

/// The switch's segments, in order.
pub const TABS: [&str; 2] = ["Resources", "Live"];

/// The position of the Live segment.
const LIVE: usize = 1;

/// The height of the Resources / Live switch, in pixels.
pub const TABS_H: u32 = 24;

/// The height of the row that names the application, in pixels.
const HEADING_H: u32 = 24;

/// The width of the **Pick Widget** button, in pixels.
const PICK_W: u32 = 90;

/// The space between the tab's parts, in pixels.
const GAP: u32 = 4;

/// The IDs of the Live tab's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LivePaneIds {
    /// The panel that holds the rest.
    pub root: WidgetId,
    /// The application, such as `contacts, pid 4120`.
    pub heading: WidgetId,
    /// The **Pick Widget** button.
    pub pick: WidgetId,
    /// The application's widgets.
    pub tree: WidgetId,
}

/// The application's widgets, as the tree view shows them: each window's root at the top level.
#[derive(Debug, Default)]
struct LiveTree {
    /// The windows' roots.
    roots: Vec<u64>,
    /// Each widget's text and what is in it, by [`Target::item`].
    items: BTreeMap<u64, (String, Vec<u64>)>,
}

impl LiveTree {
    /// Creates the tree of an application's windows.
    fn new(windows: &[LiveWindow]) -> Self {
        let mut tree = Self::default();

        for window in windows {
            let item = |widget| {
                Target {
                    window: window.id,
                    widget,
                }
                .item()
            };

            for node in &window.nodes {
                let children = node.children.iter().copied().map(item).collect();

                if node.parent.is_none() {
                    tree.roots.push(item(node.id));
                }

                tree.items.insert(item(node.id), (node.label(), children));
            }
        }

        tree
    }
}

impl TreeSource for LiveTree {
    /// Returns the widgets in a widget.
    ///
    /// # Arguments
    ///
    /// * `parent` - The widget's item; `None` for the windows' roots.
    ///
    /// # Returns
    ///
    /// Their items.
    fn children(&self, parent: Option<u64>) -> Vec<u64> {
        match parent {
            Some(item) => self
                .items
                .get(&item)
                .map(|(_, children)| children.clone())
                .unwrap_or_default(),
            None => self.roots.clone(),
        }
    }

    /// Returns a widget's text.
    ///
    /// # Arguments
    ///
    /// * `item` - The widget's item.
    /// * `_column` - The view has one column.
    ///
    /// # Returns
    ///
    /// Its name and type, such as `OkButton (Button)`.
    fn text(&self, item: u64, _column: usize) -> String {
        self.items
            .get(&item)
            .map(|(text, _)| text.clone())
            .unwrap_or_default()
    }
}

/// The Live tab's layout: the application and the button in a row, and the tree below them.
#[derive(Debug)]
struct PaneLayout;

impl Layout for PaneLayout {
    /// Measures the tab: whatever size it is given.
    ///
    /// # Arguments
    ///
    /// * `_children` - The visible children.
    /// * `available` - The tab's size.
    ///
    /// # Returns
    ///
    /// A size hint that takes the available size.
    fn measure(&self, _children: &[ChildInfo], available: Size) -> SizeHint {
        SizeHint::new(size(0, 0), available, size(u32::MAX, u32::MAX))
    }

    /// Places the tab's parts.
    ///
    /// # Arguments
    ///
    /// * `children` - The heading, the button, then the tree.
    /// * `bounds` - The tab's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        let x = bounds.x + SECTION_X;
        let inner = bounds.w.saturating_sub(2 * SECTION_X as u32);
        let pick = PICK_W.min(inner);
        let heading = inner.saturating_sub(pick + GAP);
        let top = HEADING_H + GAP;

        [
            Rect::new(x, bounds.y, heading, HEADING_H),
            Rect::new(x + (inner - pick) as i32, bounds.y, pick, HEADING_H),
            Rect::new(
                bounds.x,
                bounds.y + top as i32,
                bounds.w,
                bounds.h.saturating_sub(top),
            ),
        ]
        .into_iter()
        .cycle()
        .take(children.len())
        .collect()
    }
}

/// Adds the Resources / Live switch to the Project pane, hidden until an application runs.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The Project pane.
///
/// # Returns
///
/// The switch's ID.
pub fn build_tabs<S: 'static>(engine: &mut Engine<S>, pane: WidgetId) -> WidgetId {
    let mut tabs = SegmentedControl::new(
        SegmentMode::One,
        [Segment::new(TABS[0]).selected(true), Segment::new(TABS[1])],
    );

    tabs.set_hidden(true);
    engine.add_child_widget(pane, tabs)
}

/// Adds the Live tab to the Project pane, hidden until it is chosen.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The Project pane.
///
/// # Returns
///
/// The tab's widgets.
pub fn build<S: 'static>(engine: &mut Engine<S>, pane: WidgetId) -> LivePaneIds {
    let mut root = Panel::new().size(DRAWER_W, HEADING_H);

    root.set_color(PANE_COLOR);
    root.set_layout(Box::new(PaneLayout));
    root.set_hidden(true);

    let root = engine.add_child_widget(pane, root);
    let mut heading = Text::new("")
        .font(Font::default().with_size(CAPTION_SIZE))
        .font_color(CAPTION_COLOR);

    heading.set_color(PANE_COLOR);

    let heading = engine.add_child_widget(root, heading);
    let pick = engine.add_child_widget(root, Button::new(""));
    let mut tree = TreeView::new(LiveTree::default());

    // Flat in the pane, as the drawer's other lists are.
    tree.set_style(
        VisualState::empty(),
        StateStyle::default().with_border_width(0),
    );

    LivePaneIds {
        root,
        heading,
        pick,
        tree: engine.add_child_widget(root, tree),
    }
}

/// Shows the application's widgets, keeping what is expanded.  The first time, everything is.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
pub fn show_tree(cache: &mut WidgetCache, state: &ChassisState) {
    let Some(view) = cache.get_as_mut::<TreeView>(state.ids.project_drawer.live.tree) else {
        return;
    };
    let Some(tree) = view.source_mut::<LiveTree>() else {
        return;
    };
    let first = tree.items.is_empty();

    *tree = LiveTree::new(state.live.windows());

    if first {
        view.expand_all();
    }
}

/// Brings the switch, the heading, and the selected row up to date, and shows the resources or
/// the Live tab.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
pub fn show(cache: &mut WidgetCache, state: &ChassisState) {
    let ids = &state.ids.project_drawer;
    let live = &state.live;
    let showing = live.is_showing();

    set_hidden(cache, ids.tabs, live.app().is_none());
    set_hidden(cache, ids.scroller, showing);
    set_hidden(cache, ids.live.root, !showing);

    if let Some(tabs) = cache.get_as_mut::<SegmentedControl>(ids.tabs) {
        tabs.set_selected(if showing { LIVE } else { 0 }, true);
    }

    let heading = live
        .app()
        .map(|app| format!("{}, pid {}", app.name, app.pid))
        .unwrap_or_default();

    if let Some(text) = cache.get_as_mut::<Text>(ids.live.heading)
        && text.get_text() != heading
    {
        text.set_text(heading);
    }

    let mut inside = Vec::new();
    let mut at = live.selected();

    while let Some(target) = at {
        inside.push(target.item());
        at = live
            .node(target)
            .and_then(|node| node.parent)
            .map(|widget| Target { widget, ..target });
    }

    let Some(tree) = cache.get_as_mut::<TreeView>(ids.live.tree) else {
        return;
    };

    match inside.split_first() {
        Some((&item, around)) if tree.selected_items() != [item] => {
            for &parent in around {
                tree.expand(parent);
            }

            tree.select(item);
        }
        None if !tree.selected_items().is_empty() => tree.set_selected_items([]),
        _ => {}
    }
}

/// Makes the switch change tabs, and a row of the tree select its widget.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The drawer's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: &ProjectDrawerIds) {
    engine.on_segment_selected(ids.tabs, |state: &mut ChassisState, ui, _, index| {
        show_tab(state, ui, index == LIVE);
    });
    let tree = ids.live.tree;

    engine.on_selection_change(tree, move |state: &mut ChassisState, ui| {
        let item = ui
            .widgets()
            .get_as::<TreeView>(tree)
            .and_then(|tree| tree.selected_items().first().copied());

        select(state, ui, item.map(Target::of_item));
    });
}
