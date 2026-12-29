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

//! Layers and invalidation (issue #113): cache hints, the texture memory budget, and the three
//! invalidation levels.

use pushrod::backend::headless::{HeadlessBackend, PaintCall};
use pushrod::cache::{AUTO_SETTLE_PASSES, CacheHint, WidgetCache};
use pushrod::color::Color;
use pushrod::event::{EngineEvent, Event};
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::paint::Painter;
use pushrod::root_widget::RootWidget;
use pushrod::widget::{Behavior, Invalidation, Widget, WidgetCore, WidgetId};

/// An opaque square: the simplest `Widget` a shared texture reproduces exactly.
#[derive(Debug)]
struct Swatch {
    core: WidgetCore,
    /// Whether to draw, then make the whole area transparent, which only a texture of its own
    /// can show.
    erase_after_drawing: bool,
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

        if self.erase_after_drawing {
            p.erase_rect(Rect::new(0, 0, 4, 4));
        }
    }
}

/// Creates a swatch.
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
    Box::new(Swatch {
        core: WidgetCore::new(point(x, y), size(w, h)),
        erase_after_drawing: false,
    })
}

/// Creates a swatch with a cache hint.
///
/// # Arguments
///
/// * `x`, `y` - The origin, relative to the parent.
/// * `hint` - The cache hint.
///
/// # Returns
///
/// A 20 by 20 swatch.
fn hinted(x: i32, y: i32, hint: CacheHint) -> Box<Swatch> {
    let mut widget = swatch(x, y, 20, 20);

    widget.set_cache_hint(hint);
    widget
}

/// Creates a cache with a 200 by 200 root.
///
/// # Returns
///
/// The cache.
fn cache() -> WidgetCache {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(200, 200))));
    cache
}

/// Draws a frame and clears what the backend recorded.
///
/// # Arguments
///
/// * `cache` - The cache.
/// * `backend` - The backend.
///
/// # Returns
///
/// Whether a frame was drawn.
fn frame(cache: &mut WidgetCache, backend: &mut HeadlessBackend) -> bool {
    backend.painted.clear();
    backend.draws.clear();
    backend.draw_sources.clear();
    cache.draw_loop(backend)
}

/// Draws enough frames for every unchanged `Auto` `Widget` to settle.
///
/// # Arguments
///
/// * `cache` - The cache.
/// * `backend` - The backend.
fn settle(cache: &mut WidgetCache, backend: &mut HeadlessBackend) {
    for _ in 0..=AUTO_SETTLE_PASSES {
        frame(cache, backend);
    }
}

/// Returns the IDs painted on the last frame.
///
/// # Arguments
///
/// * `backend` - The backend.
///
/// # Returns
///
/// The IDs in painting order.
fn painted(backend: &HeadlessBackend) -> Vec<WidgetId> {
    backend.painted.iter().map(|(id, _)| *id).collect()
}

/// Returns the IDs drawn on the last frame.
///
/// # Arguments
///
/// * `backend` - The backend.
///
/// # Returns
///
/// The IDs in drawing order.
fn drawn(backend: &HeadlessBackend) -> Vec<WidgetId> {
    backend.draws.iter().map(|(id, _)| *id).collect()
}

/// Returns the engine events the cache queued.
///
/// # Arguments
///
/// * `cache` - The cache.
///
/// # Returns
///
/// The engine events, in order.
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
fn every_widget_starts_with_the_auto_hint() {
    let widget = swatch(0, 0, 10, 10);

    assert_eq!(widget.cache_hint(), CacheHint::Auto);
    assert_eq!(CacheHint::default(), CacheHint::Auto);
}

#[test]
fn invalidation_levels_are_ordered_and_reported() {
    let mut widget = swatch(0, 0, 10, 10);

    widget.set_invalidated(false);
    assert_eq!(widget.invalidation(), None);

    widget.invalidate(Invalidation::Composite);
    assert_eq!(widget.invalidation(), Some(Invalidation::Composite));
    assert!(!widget.is_invalidated());

    widget.invalidate(Invalidation::Paint);
    assert_eq!(widget.invalidation(), Some(Invalidation::Paint));

    widget.invalidate(Invalidation::Layout);
    assert_eq!(widget.invalidation(), Some(Invalidation::Layout));
    assert!(Invalidation::Composite < Invalidation::Paint);
    assert!(Invalidation::Paint < Invalidation::Layout);
}

#[test]
fn moving_a_widget_recomposites_without_repainting() {
    let mut cache = cache();
    let mut backend = HeadlessBackend::new(size(200, 200));
    let id = cache.add_child(0, hinted(10, 10, CacheHint::Own));

    frame(&mut cache, &mut backend);
    assert!(!frame(&mut cache, &mut backend), "nothing changed");

    cache.get_mut(id).unwrap().set_origin(point(50, 60));
    assert!(cache.needs_draw());
    assert!(frame(&mut cache, &mut backend), "the move draws a frame");

    assert!(painted(&backend).is_empty(), "nothing is repainted");
    assert!(
        backend.draws.contains(&(id, Rect::new(50, 60, 20, 20))),
        "the texture is copied to the new place"
    );
}

#[test]
fn hiding_and_showing_a_widget_recomposites_without_repainting() {
    let mut cache = cache();
    let mut backend = HeadlessBackend::new(size(200, 200));
    let id = cache.add_child(0, hinted(10, 10, CacheHint::Own));

    frame(&mut cache, &mut backend);

    cache.get_mut(id).unwrap().set_hidden(true);
    assert!(frame(&mut cache, &mut backend));
    assert!(painted(&backend).is_empty());
    assert!(!drawn(&backend).contains(&id));

    cache.get_mut(id).unwrap().set_hidden(false);
    assert!(frame(&mut cache, &mut backend));
    assert!(painted(&backend).is_empty());
    assert!(drawn(&backend).contains(&id));
}

#[test]
fn auto_merges_a_settled_leaf_into_its_parent() {
    let mut cache = cache();
    let mut backend = HeadlessBackend::new(size(200, 200));
    let panel = cache.add_child(0, swatch(0, 0, 200, 200));
    let leaf = cache.add_child(panel, swatch(10, 20, 30, 15));

    frame(&mut cache, &mut backend);
    assert!(
        cache.has_own_texture(leaf),
        "a new widget is still changing"
    );
    assert_eq!(cache.texture_count(), 3);
    engine_events(&mut cache);

    settle(&mut cache, &mut backend);

    assert!(!cache.has_own_texture(leaf));
    assert!(
        cache.has_own_texture(panel),
        "a widget with children keeps its own"
    );
    assert_eq!(cache.texture_count(), 2);
    assert!(backend.released.contains(&leaf));
    assert!(!backend.texture_sizes.contains_key(&leaf));
    assert!(engine_events(&mut cache).contains(&EngineEvent::LayersChanged { own: 2, merged: 1 }));

    // The leaf is painted into the panel's texture, at its place within it, and not drawn alone.
    cache.invalidate_all();
    cache.get_mut(panel).unwrap().set_invalidated(true);
    frame(&mut cache, &mut backend);

    let (host, calls) = backend.painted.last().unwrap();

    assert_eq!(*host, panel);
    assert!(calls.contains(&PaintCall::FillRect(
        Rect::new(10, 20, 30, 15),
        Color::RGBA(10, 20, 30, 255)
    )));
    assert!(!drawn(&backend).contains(&leaf));
}

#[test]
fn a_merged_widget_that_changes_gets_its_own_texture_back() {
    let mut cache = cache();
    let mut backend = HeadlessBackend::new(size(200, 200));
    let panel = cache.add_child(0, swatch(0, 0, 200, 200));
    let leaf = cache.add_child(panel, swatch(10, 20, 30, 15));

    settle(&mut cache, &mut backend);
    assert!(!cache.has_own_texture(leaf));

    cache.get_mut(leaf).unwrap().set_invalidated(true);
    frame(&mut cache, &mut backend);

    assert!(cache.has_own_texture(leaf));

    let mut repainted = painted(&backend);

    repainted.sort_unstable();
    assert_eq!(repainted, vec![panel, leaf], "the panel drops the leaf");
    assert!(drawn(&backend).contains(&leaf));
}

#[test]
fn moving_a_merged_widget_repaints_its_host() {
    let mut cache = cache();
    let mut backend = HeadlessBackend::new(size(200, 200));
    let panel = cache.add_child(0, swatch(0, 0, 200, 200));
    let leaf = cache.add_child(panel, hinted(10, 20, CacheHint::Parent));

    frame(&mut cache, &mut backend);
    assert!(!cache.has_own_texture(leaf));

    cache.get_mut(leaf).unwrap().set_origin(point(40, 40));
    assert!(frame(&mut cache, &mut backend));
    assert_eq!(painted(&backend), vec![panel]);
}

#[test]
fn own_never_merges_and_parent_merges_at_once() {
    let mut cache = cache();
    let mut backend = HeadlessBackend::new(size(200, 200));
    let panel = cache.add_child(0, swatch(0, 0, 200, 200));
    let own = cache.add_child(panel, hinted(10, 10, CacheHint::Own));
    let parent = cache.add_child(own, hinted(0, 0, CacheHint::Parent));

    frame(&mut cache, &mut backend);
    assert!(!cache.has_own_texture(parent));

    settle(&mut cache, &mut backend);
    assert!(cache.has_own_texture(own));
}

#[test]
fn a_widget_drawn_after_another_texture_keeps_its_own_to_keep_the_order() {
    let mut cache = cache();
    let mut backend = HeadlessBackend::new(size(200, 200));
    let panel = cache.add_child(0, swatch(0, 0, 200, 200));
    let first = cache.add_child(panel, hinted(10, 10, CacheHint::Own));
    let second = cache.add_child(panel, hinted(15, 15, CacheHint::Parent));

    frame(&mut cache, &mut backend);

    // Painted into the panel, `second` would end up beneath `first`.
    assert!(cache.has_own_texture(first));
    assert!(cache.has_own_texture(second));
    assert_eq!(drawn(&backend), vec![0, panel, first, second]);
}

#[test]
fn an_overlay_and_a_big_or_animating_widget_keep_their_own() {
    let mut cache = cache();
    let mut backend = HeadlessBackend::new(size(400, 400));
    let panel = cache.add_child(0, swatch(0, 0, 200, 200));
    let mut overlay = swatch(0, 0, 10, 10);

    overlay.set_behavior(Behavior::OVERLAY);
    overlay.set_cache_hint(CacheHint::Parent);

    let overlay = cache.add_child(panel, overlay);
    let big = cache.add_child(panel, swatch(0, 0, 200, 100));

    frame(&mut cache, &mut backend);
    settle(&mut cache, &mut backend);

    assert!(cache.has_own_texture(overlay));
    assert!(cache.has_own_texture(big));
}

#[test]
fn a_member_whose_painting_a_shared_texture_cannot_show_is_pinned_to_its_own() {
    let mut cache = cache();
    let mut backend = HeadlessBackend::new(size(200, 200));
    let panel = cache.add_child(0, swatch(0, 0, 200, 200));
    let mut eraser = swatch(10, 10, 20, 20);

    eraser.erase_after_drawing = true;

    let eraser = cache.add_child(panel, eraser);

    settle(&mut cache, &mut backend);

    assert!(cache.has_own_texture(eraser));
    settle(&mut cache, &mut backend);
    assert!(cache.has_own_texture(eraser), "it stays pinned");
}

/// A `Widget` that asks its painter for the backend's native target, as a backend's canvas
/// `Widget` does, and draws through the painter only.
#[derive(Debug)]
struct NativeDrawer {
    core: WidgetCore,
}

impl Widget for NativeDrawer {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, p: &mut dyn Painter) {
        p.fill(Color::WHITE);
        let _ = p.native_target();
    }
}

#[test]
fn a_member_that_asks_for_the_native_target_is_pinned_to_its_own_texture() {
    let mut cache = cache();
    let mut backend = HeadlessBackend::new(size(200, 200));
    let panel = cache.add_child(0, swatch(0, 0, 200, 200));
    let mut drawer = NativeDrawer {
        core: WidgetCore::new(point(10, 10), size(20, 20)),
    };

    drawer.set_cache_hint(CacheHint::Parent);

    let drawer = cache.add_child(panel, Box::new(drawer));

    settle(&mut cache, &mut backend);
    assert!(cache.has_own_texture(drawer));
    settle(&mut cache, &mut backend);
    assert!(cache.has_own_texture(drawer), "it stays pinned");
}

#[test]
fn a_merged_member_is_clipped_to_its_visible_part() {
    let mut cache = cache();
    let mut backend = HeadlessBackend::new(size(200, 200));
    let panel = cache.add_child(0, swatch(0, 0, 50, 50));
    let leaf = cache.add_child(panel, hinted(40, 40, CacheHint::Parent));

    frame(&mut cache, &mut backend);
    assert!(!cache.has_own_texture(leaf));

    let (_, calls) = backend.painted.iter().find(|(id, _)| *id == panel).unwrap();

    assert!(calls.contains(&PaintCall::Clip(Some(Rect::new(40, 40, 10, 10)))));
    assert_eq!(calls.last(), Some(&PaintCall::Clip(None)));
}

#[test]
fn the_budget_evicts_the_least_recently_drawn_hidden_textures() {
    let mut cache = cache();
    let mut backend = HeadlessBackend::new(size(200, 200));
    let a = cache.add_child(0, hinted(0, 0, CacheHint::Own));
    let b = cache.add_child(0, hinted(30, 0, CacheHint::Own));

    frame(&mut cache, &mut backend);
    assert_eq!(cache.texture_count(), 3);
    assert_eq!(cache.texture_memory(), (200 * 200 + 2 * 20 * 20) * 4);

    // Hidden in turn, so `a` was drawn least recently.
    cache.get_mut(a).unwrap().set_hidden(true);
    frame(&mut cache, &mut backend);
    cache.get_mut(b).unwrap().set_hidden(true);
    frame(&mut cache, &mut backend);
    engine_events(&mut cache);

    // Room for the root and one swatch.
    cache.set_texture_budget(Some((200 * 200 + 20 * 20) * 4));
    assert_eq!(cache.texture_budget(), Some((200 * 200 + 20 * 20) * 4));
    cache.invalidate_all();
    frame(&mut cache, &mut backend);

    assert!(backend.released.contains(&a));
    assert!(!backend.released.contains(&b));
    assert_eq!(cache.texture_count(), 2);
    assert_eq!(
        engine_events(&mut cache),
        vec![EngineEvent::TextureEvicted {
            id: a,
            bytes: 20 * 20 * 4
        }]
    );

    // Shown again, the evicted widget is painted again.
    cache.get_mut(a).unwrap().set_hidden(false);
    frame(&mut cache, &mut backend);
    assert!(painted(&backend).contains(&a));
}

#[test]
fn the_budget_never_evicts_what_was_drawn() {
    let mut cache = cache();
    let mut backend = HeadlessBackend::new(size(200, 200));

    cache.add_child(0, hinted(0, 0, CacheHint::Own));
    cache.set_texture_budget(Some(1));
    frame(&mut cache, &mut backend);

    assert_eq!(cache.texture_count(), 2);
    assert!(backend.released.is_empty());
}

#[test]
fn auto_reduces_the_texture_count_of_a_gallery() {
    /// Builds a gallery of tiles of four leaves each, all with one hint.
    fn gallery(hint: CacheHint) -> usize {
        let mut cache = cache();
        let mut backend = HeadlessBackend::new(size(200, 200));

        for tile in 0..4 {
            let frame = cache.add_child(0, swatch(0, tile * 50, 200, 50));

            for leaf in 0..4 {
                cache.add_child(frame, hinted(leaf * 50, 0, hint));
            }
        }

        settle(&mut cache, &mut backend);
        cache.texture_count()
    }

    assert_eq!(gallery(CacheHint::Own), 21);
    assert_eq!(gallery(CacheHint::Auto), 5);
}

#[test]
fn a_removed_widget_forgets_its_texture() {
    let mut cache = cache();
    let mut backend = HeadlessBackend::new(size(200, 200));
    let id = cache.add_child(0, hinted(0, 0, CacheHint::Own));

    frame(&mut cache, &mut backend);
    cache.remove(id).unwrap();
    frame(&mut cache, &mut backend);

    assert_eq!(cache.texture_count(), 1);
    assert_eq!(
        cache.texture_memory(),
        u64::from(Size::new(200, 200).get_memory_size())
    );
}

#[test]
fn auto_keeps_the_children_of_a_scrolling_widget_on_their_own() {
    let mut cache = cache();
    let mut backend = HeadlessBackend::new(size(200, 200));
    let viewport = cache.add_child(0, swatch(0, 0, 200, 100));
    let leaf = cache.add_child(viewport, swatch(10, 10, 20, 20));

    cache.set_child_area(viewport, Some(size(200, 400)));
    settle(&mut cache, &mut backend);
    assert!(cache.has_own_texture(leaf));

    // Scrolling only copies the textures again.
    cache.set_child_offset(viewport, point(0, 5));
    assert!(frame(&mut cache, &mut backend));
    assert!(painted(&backend).is_empty());
}

#[test]
fn a_disabled_widget_keeps_its_own_texture_even_with_the_parent_hint() {
    let mut cache = cache();
    let mut backend = HeadlessBackend::new(size(200, 200));
    let panel = cache.add_child(0, swatch(0, 0, 200, 200));
    let leaf = cache.add_child(panel, hinted(10, 10, CacheHint::Parent));

    frame(&mut cache, &mut backend);
    assert!(!cache.has_own_texture(leaf));

    // The disabled look is a wash, which only a texture of its own can show.
    cache.get_mut(leaf).unwrap().set_enabled(false);
    frame(&mut cache, &mut backend);

    assert!(cache.has_own_texture(leaf));
    assert!(painted(&backend).contains(&leaf));
}

#[test]
fn an_empty_widget_does_not_draw_a_frame_on_every_pass() {
    let mut cache = cache();
    let mut backend = HeadlessBackend::new(size(200, 200));

    cache.add_child(0, swatch(10, 10, 0, 0));

    assert!(frame(&mut cache, &mut backend));
    assert!(!frame(&mut cache, &mut backend));
    assert!(!cache.needs_draw());
}
