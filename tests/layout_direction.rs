//! Right-to-left layout (issue #471), through the widget cache on the headless backend: the
//! engine's direction follows the locale, a subtree can choose its own, rows and forms are
//! mirrored, `no_mirror` keeps a subtree left to right, and every change emits
//! `LayoutDirectionChanged`.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, Event};
use pushrod::geometry::{Rect, Size, size};
use pushrod::layout::{
    Align, Alignment, ChildInfo, Column, FormLayout, Layout, LayoutDirection, LayoutParams, Row,
    SizeHint,
};
use pushrod::paint::Painter;
use pushrod::root_widget::RootWidget;
use pushrod::widget::{Widget, WidgetCore, WidgetId};
use std::cell::Cell;
use std::rc::Rc;

/// Adds a plain child of a size.
///
/// # Arguments
///
/// * `cache` - The cache.
/// * `parent` - The parent's ID.
/// * `w` - The width.
/// * `h` - The height.
///
/// # Returns
///
/// The child's ID.
fn add(cache: &mut WidgetCache, parent: WidgetId, w: u32, h: u32) -> WidgetId {
    cache.add_child(parent, Box::new(RootWidget::new(size(w, h))))
}

/// Builds a 300 by 100 window.
///
/// # Returns
///
/// The cache and a backend of the same size.
fn window() -> (WidgetCache, HeadlessBackend) {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(300, 100))));

    (cache, HeadlessBackend::new(size(300, 100)))
}

/// Returns a `Widget`'s rectangle relative to its parent.
///
/// # Arguments
///
/// * `cache` - The cache.
/// * `id` - The `Widget`.
///
/// # Returns
///
/// Its origin and size.
fn rect(cache: &WidgetCache, id: WidgetId) -> Rect {
    let widget = cache.get(id).unwrap();
    let (origin, size) = (widget.get_origin(), widget.get_size());

    Rect::new(origin.x, origin.y, size.w, size.h)
}

/// Returns the `LayoutDirectionChanged` events queued in a cache, and drops the rest.
///
/// # Arguments
///
/// * `cache` - The cache.
///
/// # Returns
///
/// The widget and new direction of each change.
fn direction_events(cache: &mut WidgetCache) -> Vec<(WidgetId, bool)> {
    cache
        .take_pending_events()
        .into_iter()
        .filter_map(|event| match event {
            Event::Engine(EngineEvent::LayoutDirectionChanged { widget, rtl }) => {
                Some((widget, rtl))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_new_window_is_left_to_right_in_english() {
    let (mut cache, _backend) = window();
    let child = add(&mut cache, 0, 10, 10);

    assert_eq!(cache.layout_direction(), LayoutDirection::FromLocale);
    assert!(!cache.get(0).unwrap().is_rtl());
    assert!(!cache.get(child).unwrap().is_rtl());
}

#[test]
fn a_row_places_its_first_child_on_the_right() {
    let (mut cache, mut backend) = window();
    let first = add(&mut cache, 0, 40, 20);
    let second = add(&mut cache, 0, 60, 20);

    cache
        .get_mut(0)
        .unwrap()
        .set_layout(Box::new(Row::new().spacing(10)));
    cache.draw_loop(&mut backend);

    assert_eq!(rect(&cache, first), Rect::new(0, 0, 40, 20));
    assert_eq!(rect(&cache, second), Rect::new(50, 0, 60, 20));

    assert!(cache.set_layout_direction(LayoutDirection::Rtl));
    cache.draw_loop(&mut backend);

    assert_eq!(rect(&cache, first), Rect::new(260, 0, 40, 20));
    assert_eq!(rect(&cache, second), Rect::new(190, 0, 60, 20));
}

#[test]
fn leading_alignment_follows_the_direction() {
    let (mut cache, mut backend) = window();
    let child = add(&mut cache, 0, 40, 20);
    let params = LayoutParams {
        alignment: Alignment::new(Align::Leading, Align::Start),
        ..LayoutParams::default()
    };

    // A column gives the child the whole width; leading puts it at the right.
    cache.get_mut(child).unwrap().set_layout_params(params);
    cache
        .get_mut(0)
        .unwrap()
        .set_layout(Box::new(Column::new()));
    cache.set_layout_direction(LayoutDirection::Rtl);
    cache.draw_loop(&mut backend);

    assert_eq!(rect(&cache, child), Rect::new(260, 0, 40, 20));
}

#[test]
fn a_form_places_labels_on_the_right_and_fields_to_their_left() {
    let (mut cache, mut backend) = window();
    let label = add(&mut cache, 0, 40, 16);
    let field = add(&mut cache, 0, 120, 24);
    let mut form = FormLayout::new().column_spacing(8);

    form.add_row(label, field);
    cache.get_mut(0).unwrap().set_layout(Box::new(form));
    cache.draw_loop(&mut backend);

    let (label_ltr, field_ltr) = (rect(&cache, label), rect(&cache, field));

    assert!(label_ltr.x < field_ltr.x);

    cache.set_layout_direction(LayoutDirection::Rtl);
    cache.draw_loop(&mut backend);

    let (label_rtl, field_rtl) = (rect(&cache, label), rect(&cache, field));

    assert!(label_rtl.x > field_rtl.x, "the label is right of its field");
    assert_eq!(label_rtl.x + label_rtl.w as i32, 300 - label_ltr.x);
    assert_eq!(field_rtl.x + field_rtl.w as i32, 300 - field_ltr.x);
}

#[test]
fn a_subtree_can_choose_its_own_direction() {
    let (mut cache, _backend) = window();
    let panel = add(&mut cache, 0, 100, 50);
    let inside = add(&mut cache, panel, 10, 10);
    let outside = add(&mut cache, 0, 10, 10);

    direction_events(&mut cache);

    assert!(
        cache
            .set_widget_direction(panel, Some(LayoutDirection::Rtl))
            .unwrap()
    );
    assert!(cache.get(panel).unwrap().is_rtl());
    assert!(cache.get(inside).unwrap().is_rtl());
    assert!(!cache.get(outside).unwrap().is_rtl());
    assert_eq!(direction_events(&mut cache), vec![(panel, true)]);

    // Already right to left: nothing turns around.
    assert!(
        !cache
            .set_widget_direction(panel, Some(LayoutDirection::Rtl))
            .unwrap()
    );
    assert!(direction_events(&mut cache).is_empty());
    assert!(cache.set_widget_direction(999, None).is_err());
}

#[test]
fn no_mirror_keeps_a_subtree_left_to_right() {
    let (mut cache, _backend) = window();
    let mut controls = RootWidget::new(size(100, 20));

    controls.set_no_mirror(true);

    let controls = cache.add_child(0, Box::new(controls));
    let play = add(&mut cache, controls, 20, 20);
    let label = add(&mut cache, 0, 50, 20);

    direction_events(&mut cache);
    cache.set_layout_direction(LayoutDirection::Rtl);

    assert!(cache.get(controls).unwrap().is_no_mirror());
    assert!(!cache.get(controls).unwrap().is_rtl());
    assert!(!cache.get(play).unwrap().is_rtl());
    assert!(cache.get(label).unwrap().is_rtl());
    assert_eq!(direction_events(&mut cache), vec![(0, true)]);
}

#[test]
fn a_widget_added_later_or_moved_follows_its_new_parent() {
    let (mut cache, _backend) = window();
    let ltr = add(&mut cache, 0, 100, 50);

    cache
        .set_widget_direction(ltr, Some(LayoutDirection::Ltr))
        .unwrap();
    cache.set_layout_direction(LayoutDirection::Rtl);

    let late = add(&mut cache, 0, 10, 10);
    let inside = add(&mut cache, ltr, 10, 10);

    assert!(cache.get(late).unwrap().is_rtl());
    assert!(!cache.get(inside).unwrap().is_rtl());

    cache.reparent(inside, late).unwrap();

    assert!(cache.get(inside).unwrap().is_rtl());
}

#[test]
fn a_layout_can_refuse_to_be_mirrored() {
    /// Places every child at the left edge, and is never mirrored.
    #[derive(Debug)]
    struct Absolute;

    impl Layout for Absolute {
        fn measure(&self, _children: &[ChildInfo], _available: Size) -> SizeHint {
            SizeHint::default()
        }

        fn arrange(&self, children: &[ChildInfo], _bounds: Rect) -> Vec<Rect> {
            children
                .iter()
                .map(|c| Rect::new(0, 0, c.hint.preferred.w, c.hint.preferred.h))
                .collect()
        }

        fn mirrors(&self) -> bool {
            false
        }
    }

    let (mut cache, mut backend) = window();
    let child = add(&mut cache, 0, 40, 20);

    cache.get_mut(0).unwrap().set_layout(Box::new(Absolute));
    cache.set_layout_direction(LayoutDirection::Rtl);
    cache.draw_loop(&mut backend);

    assert_eq!(rect(&cache, child), Rect::new(0, 0, 40, 20));
}

/// A `Widget` that counts how often it was told it turned around.
#[derive(Debug)]
struct Turner {
    core: WidgetCore,
    /// How many times `layout_direction_changed` ran, shared with the test.
    turns: Rc<Cell<usize>>,
}

impl Widget for Turner {
    /// Returns the shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Paints nothing.
    ///
    /// # Arguments
    ///
    /// * `_p` - Unused.
    fn paint(&self, _p: &mut dyn Painter) {}

    /// Counts the turn.
    fn layout_direction_changed(&mut self) {
        self.turns.set(self.turns.get() + 1);
    }
}

#[test]
fn from_locale_picks_right_to_left_for_arabic_and_hebrew() {
    let mut engine: Engine = Engine::new(size(200, 100), 30);
    let turns = Rc::new(Cell::new(0));
    let turner = engine.add_widget(Turner {
        core: WidgetCore::new(pushrod::geometry::point(0, 0), size(10, 10)),
        turns: turns.clone(),
    });

    engine.widgets().take_pending_events();

    assert_eq!(engine.layout_direction(), LayoutDirection::FromLocale);
    assert!(!engine.widgets().get(turner).unwrap().is_rtl());

    engine.set_locale("ar-EG").unwrap();

    assert!(engine.widgets().get(turner).unwrap().is_rtl());
    assert_eq!(turns.get(), 1);
    assert_eq!(direction_events(engine.widgets()), vec![(0, true)]);

    // Hebrew is right to left too: nothing turns around.
    engine.set_locale("he-IL").unwrap();

    assert!(engine.widgets().get(turner).unwrap().is_rtl());
    assert!(direction_events(engine.widgets()).is_empty());

    engine.set_locale("de-DE").unwrap();

    assert!(!engine.widgets().get(turner).unwrap().is_rtl());
    assert_eq!(turns.get(), 2);
    assert_eq!(direction_events(engine.widgets()), vec![(0, false)]);
}

#[test]
fn a_chosen_direction_wins_over_the_locale() {
    let mut engine: Engine = Engine::new(size(200, 100), 30);

    assert!(!engine.set_layout_direction(LayoutDirection::Ltr));

    engine.set_locale("he-IL").unwrap();

    assert!(!engine.widgets().get(0).unwrap().is_rtl());
    assert!(engine.set_layout_direction(LayoutDirection::FromLocale));
    assert!(engine.widgets().get(0).unwrap().is_rtl());
}
