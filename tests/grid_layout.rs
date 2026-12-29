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

//! The `Grid` layout in the widget cache: a calculator keypad with spanning cells, stretching
//! columns on resize, the measured minimum, the engine event, hidden children, and right to
//! left.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::WidgetCache;
use pushrod::event::{EngineEvent, Event};
use pushrod::geometry::{Size, point, size};
use pushrod::layout::{Align, Alignment, Grid, LayoutDirection, Margin};
use pushrod::root_widget::RootWidget;
use pushrod::widget::WidgetId;

/// The size of the window.
const WINDOW: Size = Size { w: 400, h: 400 };

/// The keys of the keypad below the display, row by row, as `(label, column span)`.
const KEYS: [&[(&str, usize)]; 4] = [
    &[("7", 1), ("8", 1), ("9", 1), ("/", 1)],
    &[("4", 1), ("5", 1), ("6", 1), ("*", 1)],
    &[("1", 1), ("2", 1), ("3", 1), ("-", 1)],
    &[("0", 2), (".", 1), ("+", 1)],
];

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

/// Builds the calculator of the design mockup: a display across four columns and sixteen
/// 40 by 30 keys, the `0` key two columns wide, in a 220 pixel panel.
///
/// # Returns
///
/// The cache, the panel, the display, and the keys by label.
fn calculator() -> (
    WidgetCache,
    WidgetId,
    WidgetId,
    Vec<(&'static str, WidgetId)>,
) {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(WINDOW)));

    let panel = cache.add_child(0, Box::new(RootWidget::new(size(220, 230))));
    let display = cache.add_child(panel, Box::new(RootWidget::new(size(100, 28))));
    let mut grid = Grid::new()
        .spacing(6)
        .margins(Margin::all(12))
        .align(Alignment::new(Align::Fill, Align::Fill));

    for column in 0..4 {
        grid = grid.column_stretch(column, 1);
    }

    grid.place(display, 0, 0, 1, 4);

    let mut keys = Vec::new();

    for (row, line) in KEYS.iter().enumerate() {
        let mut column = 0;

        for &(label, span) in line.iter() {
            let key = cache.add_child(panel, Box::new(RootWidget::new(size(40, 30))));

            grid.place(key, row + 1, column, 1, span);
            keys.push((label, key));
            column += span;
        }
    }

    cache.get_mut(panel).unwrap().set_layout(Box::new(grid));

    (cache, panel, display, keys)
}

/// Finds a key by its label.
///
/// # Arguments
///
/// * `keys` - The keys by label.
/// * `label` - The label.
///
/// # Returns
///
/// The key's ID.
fn key(keys: &[(&str, WidgetId)], label: &str) -> WidgetId {
    keys.iter().find(|(l, _)| *l == label).unwrap().1
}

#[test]
fn the_keypad_lines_up_with_a_spanning_zero_key() {
    let (mut cache, _, display, keys) = calculator();

    frame(&mut cache);

    // 196 pixels inside the margins, less three 6 pixel gaps: columns of 45, 45, 44, and 44.
    assert_eq!(cache.get(display).unwrap().get_origin(), point(12, 12));
    assert_eq!(cache.get(display).unwrap().get_size(), size(196, 28));
    assert_eq!(
        cache.get(key(&keys, "7")).unwrap().get_origin(),
        point(12, 46)
    );
    assert_eq!(
        cache.get(key(&keys, "8")).unwrap().get_origin(),
        point(63, 46)
    );
    assert_eq!(
        cache.get(key(&keys, "/")).unwrap().get_origin(),
        point(164, 46)
    );
    assert_eq!(
        cache.get(key(&keys, "0")).unwrap().get_origin(),
        point(12, 154)
    );
    assert_eq!(cache.get(key(&keys, "0")).unwrap().get_size(), size(96, 30));
    assert_eq!(
        cache.get(key(&keys, ".")).unwrap().get_origin(),
        point(114, 154)
    );
}

#[test]
fn a_wider_panel_stretches_every_column() {
    let (mut cache, panel, display, keys) = calculator();

    frame(&mut cache);
    cache.get_mut(panel).unwrap().set_size(size(320, 230));

    let changed = frame(&mut cache);

    assert_eq!(changed, vec![panel], "one LayoutChanged for the grid");
    assert_eq!(cache.get(display).unwrap().get_size(), size(296, 28));
    assert_eq!(cache.get(key(&keys, "7")).unwrap().get_size(), size(70, 30));
    assert_eq!(
        cache.get(key(&keys, "0")).unwrap().get_size(),
        size(146, 30)
    );
    assert_eq!(
        cache.get(key(&keys, "+")).unwrap().get_origin(),
        point(239, 154)
    );
}

#[test]
fn the_grid_measures_its_cells() {
    let (mut cache, panel, _, _) = calculator();

    frame(&mut cache);

    let hint = cache.measured_hint(panel).unwrap();

    // Four 40 pixel columns, three gaps, two margins; a 28 pixel row and four 30 pixel rows.
    assert_eq!(
        hint.preferred,
        size(12 + 160 + 18 + 12, 12 + 28 + 120 + 24 + 12)
    );
    assert_eq!(hint.min, hint.preferred);
}

#[test]
fn hiding_a_row_of_keys_closes_it_up() {
    let (mut cache, _, _, keys) = calculator();

    frame(&mut cache);

    for label in ["1", "2", "3", "-"] {
        cache.get_mut(key(&keys, label)).unwrap().set_hidden(true);
    }

    frame(&mut cache);

    // The emptied row has no height, but keeps its spacing.
    assert_eq!(
        cache.get(key(&keys, "0")).unwrap().get_origin(),
        point(12, 124)
    );
}

#[test]
fn a_right_to_left_keypad_runs_from_the_right() {
    let (mut cache, _, _, keys) = calculator();

    cache
        .set_widget_direction(0, Some(LayoutDirection::Rtl))
        .unwrap();
    frame(&mut cache);

    assert_eq!(
        cache.get(key(&keys, "7")).unwrap().get_origin(),
        point(163, 46)
    );
    assert_eq!(
        cache.get(key(&keys, "0")).unwrap().get_origin(),
        point(112, 154)
    );
}
