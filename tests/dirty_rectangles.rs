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

//! Dirty-rectangle redraw (issue #24): when one `Widget` changes, the frame is redrawn only
//! where it changed, and only the cached textures that intersect that area are copied.  The
//! pixels are compared with a full redraw in `pushrod-sdl2/tests/dirty_rectangles.rs`.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::{CacheHint, WidgetCache};
use pushrod::color::Color;
use pushrod::event::{EngineEvent, Event};
use pushrod::geometry::{Rect, point, size};
use pushrod::paint::Painter;
use pushrod::root_widget::RootWidget;
use pushrod::widget::{Invalidation, Widget, WidgetCore, WidgetId};

/// An opaque square.
#[derive(Debug)]
struct Swatch {
    core: WidgetCore,
}

impl Widget for Swatch {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, p: &mut dyn Painter) {
        p.fill(Color::RGBA(10, 20, 30, 255));
    }
}

/// Creates a swatch with a texture of its own.
///
/// # Arguments
///
/// * `x`, `y` - The origin, relative to the parent.
/// * `w`, `h` - The size.
///
/// # Returns
///
/// The swatch.
fn swatch(x: i32, y: i32, w: u32, h: u32) -> Box<Swatch> {
    let mut swatch = Box::new(Swatch {
        core: WidgetCore::new(point(x, y), size(w, h)),
    });

    swatch.set_cache_hint(CacheHint::Own);
    swatch
}

/// The test window: a 200 by 200 root with three swatches, `b` overlapping `a`.
struct Window {
    cache: WidgetCache,
    backend: HeadlessBackend,
    a: WidgetId,
    b: WidgetId,
    far: WidgetId,
}

/// Builds the test window and draws its first frame.
///
/// # Arguments
///
/// * `partial` - Whether the backend keeps its last frame.
///
/// # Returns
///
/// The window, with the first frame's records cleared.
fn window(partial: bool) -> Window {
    let mut cache = WidgetCache::new();
    let mut backend = HeadlessBackend::new(size(200, 200));

    backend.partial_redraw = partial;

    let root = cache.add(Box::new(RootWidget::new(size(200, 200))));
    let a = cache.add_child(root, swatch(10, 10, 40, 40));
    let b = cache.add_child(root, swatch(30, 30, 40, 40));
    let far = cache.add_child(root, swatch(140, 140, 40, 40));

    assert!(cache.draw_loop(&mut backend));
    assert!(
        backend.partial_frames.is_empty(),
        "the first frame is whole"
    );
    backend.draws.clear();
    cache.take_pending_events();

    Window {
        cache,
        backend,
        a,
        b,
        far,
    }
}

/// Returns the IDs of the textures copied since the records were last cleared.
///
/// # Arguments
///
/// * `backend` - The backend.
///
/// # Returns
///
/// The IDs, in drawing order.
fn drawn(backend: &HeadlessBackend) -> Vec<WidgetId> {
    backend.draws.iter().map(|&(id, _)| id).collect()
}

/// Returns the engine events waiting in the cache.
///
/// # Arguments
///
/// * `cache` - The cache.
///
/// # Returns
///
/// The engine events.
fn engine_events(cache: &mut WidgetCache) -> Vec<EngineEvent> {
    cache
        .take_pending_events()
        .into_iter()
        .filter_map(|event| match event {
            Event::Engine(engine) => Some(engine),
            _ => None,
        })
        .collect()
}

#[test]
fn one_changed_widget_copies_only_intersecting_textures() {
    let mut w = window(true);

    w.cache
        .get_mut(w.far)
        .unwrap()
        .invalidate(Invalidation::Paint);

    assert!(w.cache.draw_loop(&mut w.backend));
    assert_eq!(w.backend.partial_frames, vec![Rect::new(140, 140, 40, 40)]);
    // The root lies beneath the swatch; `a` and `b` are nowhere near it.
    assert_eq!(drawn(&w.backend), vec![0, w.far]);
    assert_eq!(
        engine_events(&mut w.cache),
        vec![EngineEvent::PartialRedraw {
            area: Rect::new(140, 140, 40, 40)
        }]
    );
}

#[test]
fn textures_drawn_over_the_changed_one_are_copied_again() {
    let mut w = window(true);

    w.cache
        .get_mut(w.a)
        .unwrap()
        .invalidate(Invalidation::Paint);

    assert!(w.cache.draw_loop(&mut w.backend));
    assert_eq!(w.backend.partial_frames, vec![Rect::new(10, 10, 40, 40)]);
    // `b` overlaps `a` and is drawn after it, so it is copied over it again, in order.
    assert_eq!(drawn(&w.backend), vec![0, w.a, w.b]);
}

#[test]
fn a_moved_widget_redraws_where_it_was_and_where_it_is() {
    let mut w = window(true);

    w.cache.get_mut(w.far).unwrap().set_origin(point(100, 150));

    assert!(w.cache.draw_loop(&mut w.backend));
    assert_eq!(w.backend.partial_frames, vec![Rect::new(100, 140, 80, 50)]);
    assert_eq!(drawn(&w.backend), vec![0, w.far]);
}

#[test]
fn a_hidden_widget_redraws_where_it_was() {
    let mut w = window(true);

    w.cache.get_mut(w.far).unwrap().set_hidden(true);

    assert!(w.cache.draw_loop(&mut w.backend));
    assert_eq!(w.backend.partial_frames, vec![Rect::new(140, 140, 40, 40)]);
    assert_eq!(drawn(&w.backend), vec![0]);
}

#[test]
fn a_change_outside_the_window_draws_no_frame() {
    let mut w = window(true);

    w.cache.get_mut(w.far).unwrap().set_origin(point(140, 140));
    w.cache.get_mut(w.far).unwrap().set_hidden(true);
    assert!(w.cache.draw_loop(&mut w.backend));
    w.backend.draws.clear();
    w.backend.partial_frames.clear();

    // A hidden widget moving changes nothing that can be seen.
    w.cache.get_mut(w.far).unwrap().set_origin(point(300, 300));

    assert!(!w.cache.draw_loop(&mut w.backend));
    assert!(w.backend.partial_frames.is_empty());
    assert!(w.backend.draws.is_empty());
}

#[test]
fn an_exposed_window_is_redrawn_whole() {
    let mut w = window(true);

    w.cache.invalidate_all();

    assert!(w.cache.draw_loop(&mut w.backend));
    assert!(w.backend.partial_frames.is_empty());
    assert_eq!(drawn(&w.backend), vec![0, w.a, w.b, w.far]);
    assert_eq!(engine_events(&mut w.cache), vec![]);
}

#[test]
fn a_backend_that_keeps_no_frame_is_redrawn_whole() {
    let mut w = window(false);

    w.cache
        .get_mut(w.far)
        .unwrap()
        .invalidate(Invalidation::Paint);

    assert!(w.cache.draw_loop(&mut w.backend));
    assert!(w.backend.partial_frames.is_empty());
    assert_eq!(drawn(&w.backend), vec![0, w.a, w.b, w.far]);
    assert_eq!(engine_events(&mut w.cache), vec![]);
}

#[test]
fn a_drag_outline_is_drawn_whole_and_so_is_the_frame_after_it() {
    let mut w = window(true);

    w.cache.set_drag_outline(Some(Rect::new(0, 0, 20, 20)));
    assert!(w.cache.draw_loop(&mut w.backend));

    // The outline is gone, but the last frame still shows it, so this frame is whole too.
    w.cache.set_drag_outline(None);
    w.backend.draws.clear();
    assert!(w.cache.draw_loop(&mut w.backend));
    assert_eq!(drawn(&w.backend), vec![0, w.a, w.b, w.far]);

    // After that, a change redraws only its area again.
    w.cache
        .get_mut(w.far)
        .unwrap()
        .invalidate(Invalidation::Paint);
    w.backend.draws.clear();
    assert!(w.cache.draw_loop(&mut w.backend));
    assert_eq!(w.backend.partial_frames, vec![Rect::new(140, 140, 40, 40)]);
    assert_eq!(drawn(&w.backend), vec![0, w.far]);
}

#[test]
fn several_changes_redraw_their_union() {
    let mut w = window(true);

    w.cache
        .get_mut(w.a)
        .unwrap()
        .invalidate(Invalidation::Paint);
    w.cache
        .get_mut(w.far)
        .unwrap()
        .invalidate(Invalidation::Paint);

    assert!(w.cache.draw_loop(&mut w.backend));
    assert_eq!(w.backend.partial_frames, vec![Rect::new(10, 10, 170, 170)]);
    assert_eq!(drawn(&w.backend), vec![0, w.a, w.b, w.far]);
}
