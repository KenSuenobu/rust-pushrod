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

//! The `Flow` layout in the widget cache: reflow on resize, height for width inside other
//! layouts, the engine event, and right to left.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::WidgetCache;
use pushrod::event::{EngineEvent, Event};
use pushrod::geometry::{Size, point, size};
use pushrod::layout::{Align, Alignment, Column, Flow, LayoutDirection, LayoutParams};
use pushrod::root_widget::RootWidget;
use pushrod::widget::WidgetId;

/// The size of the window.
const WINDOW: Size = Size { w: 400, h: 300 };

/// Runs the layout pass.
///
/// # Arguments
///
/// * `cache` - The widgets.
///
/// # Returns
///
/// The containers that reported `LayoutChanged`, in order.
fn frame(cache: &mut WidgetCache) -> Vec<WidgetId> {
    cache.draw_loop(&mut HeadlessBackend::new(WINDOW));

    cache
        .take_pending_events()
        .into_iter()
        .filter_map(|event| match event {
            Event::Engine(EngineEvent::LayoutChanged { container }) => Some(container),
            _ => None,
        })
        .collect()
}

/// Adds a plain widget of a size.
///
/// # Arguments
///
/// * `cache` - The widgets.
/// * `parent` - The container.
/// * `w` - The width.
/// * `h` - The height.
///
/// # Returns
///
/// The widget's ID.
fn add(cache: &mut WidgetCache, parent: WidgetId, w: u32, h: u32) -> WidgetId {
    cache.add_child(parent, Box::new(RootWidget::new(size(w, h))))
}

/// Builds a window holding a column with a flow of five 60 by 20 children and a footer.
///
/// # Returns
///
/// The cache, the flow, its children, and the footer.
fn column_with_flow() -> (WidgetCache, WidgetId, Vec<WidgetId>, WidgetId) {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(WINDOW)));

    let flow = add(&mut cache, 0, 10, 10);
    let tags = (0..5).map(|_| add(&mut cache, flow, 60, 20)).collect();
    let footer = add(&mut cache, 0, 100, 20);
    let widget = cache.get_mut(flow).unwrap();

    widget.set_layout(Box::new(Flow::new().spacing(10)));
    widget.set_layout_params(LayoutParams {
        alignment: Alignment::new(Align::Fill, Align::Start),
        ..LayoutParams::default()
    });
    cache
        .get_mut(0)
        .unwrap()
        .set_layout(Box::new(Column::new()));

    (cache, flow, tags, footer)
}

#[test]
fn a_column_makes_room_for_the_rows_and_follows_a_resize() {
    let (mut cache, flow, tags, footer) = column_with_flow();

    frame(&mut cache);

    // Five 60 pixel tags and four gaps are 340 pixels: one row.
    assert_eq!(cache.get(flow).unwrap().get_size(), size(400, 20));
    assert_eq!(cache.get(footer).unwrap().get_origin(), point(0, 20));

    cache.get_mut(0).unwrap().set_size(size(190, 300));
    frame(&mut cache);

    assert_eq!(cache.get(flow).unwrap().get_size(), size(190, 80));
    assert_eq!(cache.get(tags[2]).unwrap().get_origin(), point(0, 30));
    assert_eq!(cache.get(footer).unwrap().get_origin(), point(0, 80));
    assert_eq!(cache.measured_hint(flow).unwrap().min, size(60, 80));

    cache.get_mut(0).unwrap().set_size(size(400, 300));
    frame(&mut cache);

    assert_eq!(cache.get(flow).unwrap().get_size(), size(400, 20));
    assert_eq!(cache.get(footer).unwrap().get_origin(), point(0, 20));
}

#[test]
fn each_container_reports_one_layout_change_per_pass() {
    let (mut cache, flow, ..) = column_with_flow();

    frame(&mut cache);
    cache.get_mut(0).unwrap().set_size(size(190, 300));

    // The column is arranged again once the flow's height is known, but reports once.
    assert_eq!(frame(&mut cache), [0, flow]);
    assert!(frame(&mut cache).is_empty());
}

#[test]
fn adding_and_hiding_children_changes_the_height() {
    let (mut cache, flow, tags, footer) = column_with_flow();

    frame(&mut cache);
    add(&mut cache, flow, 60, 20);
    frame(&mut cache);

    assert_eq!(cache.get(footer).unwrap().get_origin(), point(0, 50));

    cache.get_mut(tags[0]).unwrap().set_hidden(true);
    frame(&mut cache);

    assert_eq!(cache.get(footer).unwrap().get_origin(), point(0, 20));
}

#[test]
fn a_flow_nested_two_layouts_deep_gets_its_height() {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(190, 300))));

    let inner = add(&mut cache, 0, 10, 10);
    let flow = add(&mut cache, inner, 10, 10);
    let footer = add(&mut cache, 0, 100, 20);

    for _ in 0..5 {
        add(&mut cache, flow, 60, 20);
    }

    let fill = LayoutParams {
        alignment: Alignment::new(Align::Fill, Align::Start),
        ..LayoutParams::default()
    };

    for (id, layout) in [(flow, true), (inner, false)] {
        let widget = cache.get_mut(id).unwrap();

        widget.set_layout_params(fill);

        if layout {
            widget.set_layout(Box::new(Flow::new().spacing(10)));
        } else {
            widget.set_layout(Box::new(Column::new()));
        }
    }

    cache
        .get_mut(0)
        .unwrap()
        .set_layout(Box::new(Column::new()));
    frame(&mut cache);

    assert_eq!(cache.get(flow).unwrap().get_size(), size(190, 80));
    assert_eq!(cache.get(inner).unwrap().get_size(), size(190, 80));
    assert_eq!(cache.get(footer).unwrap().get_origin(), point(0, 80));
}

#[test]
fn a_right_to_left_flow_runs_from_the_right() {
    let (mut cache, _, tags, _) = column_with_flow();

    cache
        .set_widget_direction(0, Some(LayoutDirection::Rtl))
        .unwrap();
    frame(&mut cache);

    assert_eq!(cache.get(tags[0]).unwrap().get_origin(), point(340, 0));
    assert_eq!(cache.get(tags[1]).unwrap().get_origin(), point(270, 0));
}
