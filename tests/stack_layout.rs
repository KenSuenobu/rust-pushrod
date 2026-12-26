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

//! The `Stack` layout in the widget cache: switching pages, the two size policies, pages that are
//! added and removed, focus, and the engine event.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::WidgetCache;
use pushrod::error::Error;
use pushrod::event::{EngineEvent, Event};
use pushrod::geometry::{Size, point, size};
use pushrod::layout::{Column, Stack, StackSize};
use pushrod::root_widget::RootWidget;
use pushrod::widget::{Behavior, WidgetId};

/// The size of the window.
const WINDOW: Size = Size { w: 400, h: 300 };

/// Draws a frame.
///
/// # Arguments
///
/// * `cache` - The widgets.
///
/// # Returns
///
/// The pages reported by `PageChanged` since the last call, as container and index.
fn frame(cache: &mut WidgetCache) -> Vec<(WidgetId, usize)> {
    cache.draw_loop(&mut HeadlessBackend::new(WINDOW));

    cache
        .take_pending_events()
        .into_iter()
        .filter_map(|event| match event {
            Event::Engine(EngineEvent::PageChanged { container, index }) => {
                Some((container, index))
            }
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

/// Builds a column holding a stack of three pages (100 by 40, 60 by 90, and 80 by 20) with a
/// footer below it.
///
/// # Arguments
///
/// * `layout` - The stack.
///
/// # Returns
///
/// The cache, the stack's container, the pages, and the footer.
fn wizard(layout: Stack) -> (WidgetCache, WidgetId, [WidgetId; 3], WidgetId) {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(WINDOW)));

    let stack = add(&mut cache, 0, 10, 10);
    let pages = [(100, 40), (60, 90), (80, 20)].map(|(w, h)| add(&mut cache, stack, w, h));
    let footer = add(&mut cache, 0, 100, 20);

    cache.get_mut(stack).unwrap().set_layout(Box::new(layout));
    cache
        .get_mut(0)
        .unwrap()
        .set_layout(Box::new(Column::new()));

    (cache, stack, pages, footer)
}

/// Says which of some widgets are shown.
///
/// # Arguments
///
/// * `cache` - The widgets.
/// * `ids` - The widgets to ask about.
///
/// # Returns
///
/// The ones that are not hidden.
fn shown(cache: &WidgetCache, ids: &[WidgetId]) -> Vec<WidgetId> {
    ids.iter()
        .copied()
        .filter(|&id| !cache.get(id).unwrap().is_hidden())
        .collect()
}

#[test]
fn shows_the_first_page_and_reports_nothing_for_it() {
    let (mut cache, stack, pages, _) = wizard(Stack::new());

    assert_eq!(cache.current(stack), Some(0));
    assert_eq!(frame(&mut cache), []);
    assert_eq!(shown(&cache, &pages), [pages[0]]);
}

#[test]
fn switching_hides_the_others_and_keeps_their_state() {
    let (mut cache, stack, pages, _) = wizard(Stack::new());
    let field = add(&mut cache, pages[0], 30, 10);

    frame(&mut cache);
    cache.get_mut(field).unwrap().set_origin(point(7, 9));

    assert_eq!(cache.set_current(stack, 2), Ok(true));
    assert_eq!(shown(&cache, &pages), [pages[2]]);
    assert_eq!(cache.current(stack), Some(2));
    assert_eq!(frame(&mut cache), [(stack, 2)]);
    assert_eq!(cache.set_current(stack, 2), Ok(false));
    assert_eq!(frame(&mut cache), []);

    assert_eq!(cache.set_current(stack, 0), Ok(true));
    frame(&mut cache);

    assert_eq!(shown(&cache, &pages), [pages[0]]);
    assert_eq!(cache.get(field).unwrap().get_origin(), point(7, 9));
    assert!(!cache.get(field).unwrap().is_hidden());
}

#[test]
fn a_page_can_be_chosen_before_the_first_frame() {
    let (mut cache, stack, pages, _) = wizard(Stack::new());

    assert_eq!(cache.set_current(stack, 1), Ok(true));
    assert_eq!(frame(&mut cache), [(stack, 1)]);
    assert_eq!(shown(&cache, &pages), [pages[1]]);
}

#[test]
fn the_largest_policy_makes_room_for_every_page() {
    let (mut cache, stack, pages, footer) = wizard(Stack::new());

    frame(&mut cache);

    assert_eq!(cache.measured_hint(stack).unwrap().preferred, size(100, 90));
    assert_eq!(cache.get(footer).unwrap().get_origin(), point(0, 90));

    for page in pages {
        assert_eq!(cache.get(page).unwrap().get_size(), size(100, 90));
    }

    cache.set_current(stack, 2).unwrap();
    frame(&mut cache);

    assert_eq!(cache.get(footer).unwrap().get_origin(), point(0, 90));

    // A hidden page that grows still makes the stack grow.
    cache
        .get_mut(pages[1])
        .unwrap()
        .set_size_hint(pushrod::layout::SizeHint::fixed(size(60, 120)));
    frame(&mut cache);

    assert_eq!(cache.get(footer).unwrap().get_origin(), point(0, 120));
}

#[test]
fn the_current_policy_follows_the_page_that_shows() {
    let (mut cache, stack, _, footer) = wizard(Stack::new().size_to(StackSize::Current));

    frame(&mut cache);
    assert_eq!(cache.get(footer).unwrap().get_origin(), point(0, 40));

    cache.set_current(stack, 1).unwrap();
    frame(&mut cache);
    assert_eq!(cache.get(footer).unwrap().get_origin(), point(0, 90));

    cache.set_current(stack, 2).unwrap();
    frame(&mut cache);
    assert_eq!(cache.get(footer).unwrap().get_origin(), point(0, 20));
}

#[test]
fn a_page_added_later_is_hidden() {
    let (mut cache, stack, pages, _) = wizard(Stack::new());

    frame(&mut cache);

    let late = add(&mut cache, stack, 10, 10);

    assert_eq!(frame(&mut cache), []);
    assert!(cache.get(late).unwrap().is_hidden());
    assert_eq!(shown(&cache, &pages), [pages[0]]);
}

#[test]
fn the_shown_page_stays_when_pages_before_it_are_removed() {
    let (mut cache, stack, pages, _) = wizard(Stack::new());

    cache.set_current(stack, 1).unwrap();
    frame(&mut cache);
    cache.remove(pages[0]).unwrap();

    assert_eq!(cache.current(stack), Some(0));
    assert_eq!(frame(&mut cache), []);
    assert!(!cache.get(pages[1]).unwrap().is_hidden());
    assert!(cache.get(pages[2]).unwrap().is_hidden());
}

#[test]
fn removing_the_shown_page_shows_its_neighbor_and_reports_it() {
    let (mut cache, stack, pages, _) = wizard(Stack::new());

    cache.set_current(stack, 2).unwrap();
    frame(&mut cache);
    cache.remove(pages[2]).unwrap();

    assert_eq!(frame(&mut cache), [(stack, 1)]);
    assert!(!cache.get(pages[1]).unwrap().is_hidden());
}

#[test]
fn choosing_the_replacement_of_a_removed_page_reports_it() {
    let (mut cache, stack, pages, _) = wizard(Stack::new());

    cache.set_current(stack, 2).unwrap();
    frame(&mut cache);
    cache.remove(pages[2]).unwrap();

    assert_eq!(cache.set_current(stack, 1), Ok(true));
    assert_eq!(frame(&mut cache), [(stack, 1)]);
    assert!(!cache.get(pages[1]).unwrap().is_hidden());
}

#[test]
fn the_stack_decides_which_page_is_hidden() {
    let (mut cache, _, pages, _) = wizard(Stack::new());

    frame(&mut cache);
    cache.get_mut(pages[0]).unwrap().set_hidden(true);
    cache.get_mut(pages[1]).unwrap().set_hidden(false);
    frame(&mut cache);

    assert_eq!(shown(&cache, &pages), [pages[0]]);
}

#[test]
fn focus_leaves_a_page_that_is_hidden() {
    let (mut cache, stack, pages, footer) = wizard(Stack::new());
    let field = add(&mut cache, pages[0], 30, 10);

    for id in [field, footer] {
        cache.get_mut(id).unwrap().set_behavior(Behavior::FOCUSABLE);
    }

    frame(&mut cache);
    assert!(cache.set_focus(field));
    cache.set_current(stack, 1).unwrap();
    assert_eq!(cache.focused(), None);

    // Focus outside the stack stays.
    assert!(cache.set_focus(footer));
    cache.set_current(stack, 0).unwrap();
    assert_eq!(cache.focused(), Some(footer));
}

#[test]
fn a_bad_container_or_page_is_refused() {
    let (mut cache, stack, pages, footer) = wizard(Stack::new());

    assert_eq!(
        cache.set_current(999, 0),
        Err(Error::UnknownWidget { id: 999 })
    );
    assert!(matches!(
        cache.set_current(footer, 0),
        Err(Error::Property { .. })
    ));
    assert!(matches!(
        cache.set_current(stack, 3),
        Err(Error::Property { .. })
    ));
    assert_eq!(cache.current(999), None);
    assert_eq!(cache.current(footer), None);
    assert_eq!(cache.current(pages[0]), None);

    frame(&mut cache);
    assert_eq!(shown(&cache, &pages), [pages[0]]);
}

#[test]
fn an_empty_stack_has_no_page() {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(WINDOW)));
    cache.get_mut(0).unwrap().set_layout(Box::new(Stack::new()));
    frame(&mut cache);

    assert_eq!(cache.current(0), None);
    assert!(cache.set_current(0, 0).is_err());
}
