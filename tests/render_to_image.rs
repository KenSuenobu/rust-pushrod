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

//! `Engine::render_to_image` and `WidgetCache::render_to_image` (issue #473): a `Widget` and its
//! descendants rendered to RGBA pixels with the headless backend.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::error::Error;
use pushrod::event::{EngineEvent, Event};
use pushrod::geometry::{point, size};
use pushrod::paint::{self, Painter};
use pushrod::root_widget::RootWidget;
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};

/// A widget that fills itself with one color.
#[derive(Debug)]
struct Swatch {
    core: WidgetCore,
    color: Color,
}

impl Widget for Swatch {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, self.color);
    }
}

fn swatch(x: i32, y: i32, w: u32, h: u32, color: Color) -> Box<Swatch> {
    Box::new(Swatch {
        core: WidgetCore::new(point(x, y), size(w, h)),
        color,
    })
}

const RED: Color = Color::RGB(200, 0, 0);
const BLUE: Color = Color::RGB(0, 0, 200);
const GREEN: Color = Color::RGB(0, 200, 0);

/// A cache holding a 20 x 20 red panel at (50, 50) with a 10 x 10 blue child at (5, 5).
fn panel() -> (WidgetCache, WidgetId, WidgetId) {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(100, 100))));

    let parent = cache.add_child(ROOT_WIDGET_ID, swatch(50, 50, 20, 20, RED));
    let child = cache.add_child(parent, swatch(5, 5, 10, 10, BLUE));

    (cache, parent, child)
}

fn rgba(c: Color) -> [u8; 4] {
    [c.r, c.g, c.b, c.a]
}

#[test]
fn a_widget_and_its_children_are_rendered() {
    let (mut cache, parent, _) = panel();
    let mut backend = HeadlessBackend::new(size(100, 100));
    let image = cache.render_to_image(parent, 1.0, &mut backend).unwrap();

    assert_eq!((image.width(), image.height()), (20, 20));
    assert_eq!(image.pixel(0, 0), Some(rgba(RED)));
    assert_eq!(image.pixel(5, 5), Some(rgba(BLUE)));
    assert_eq!(image.pixel(14, 14), Some(rgba(BLUE)));
    assert_eq!(image.pixel(15, 15), Some(rgba(RED)));
}

#[test]
fn scale_two_doubles_the_resolution() {
    let (mut cache, parent, _) = panel();
    let mut backend = HeadlessBackend::new(size(100, 100));
    let image = cache.render_to_image(parent, 2.0, &mut backend).unwrap();

    assert_eq!((image.width(), image.height()), (40, 40));
    assert_eq!(image.pixels().len(), 40 * 40 * 4);
    assert_eq!(image.pixel(9, 9), Some(rgba(RED)));
    assert_eq!(image.pixel(10, 10), Some(rgba(BLUE)));
    assert_eq!(image.pixel(29, 29), Some(rgba(BLUE)));
    assert_eq!(image.pixel(30, 30), Some(rgba(RED)));
}

#[test]
fn an_unusable_scale_counts_as_one() {
    let (mut cache, parent, _) = panel();
    let mut backend = HeadlessBackend::new(size(100, 100));

    for scale in [0.0, -2.0, f32::NAN] {
        let image = cache.render_to_image(parent, scale, &mut backend).unwrap();

        assert_eq!((image.width(), image.height()), (20, 20));
    }
}

#[test]
fn a_hidden_widget_can_be_rendered() {
    let (mut cache, parent, _) = panel();
    let mut backend = HeadlessBackend::new(size(100, 100));

    cache.get_mut(parent).unwrap().set_hidden(true);

    let image = cache.render_to_image(parent, 1.0, &mut backend).unwrap();

    assert_eq!(image.pixel(0, 0), Some(rgba(RED)));
    assert_eq!(image.pixel(5, 5), Some(rgba(BLUE)));
}

#[test]
fn a_widget_outside_the_window_can_be_rendered() {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(100, 100))));

    let far = cache.add_child(ROOT_WIDGET_ID, swatch(5000, -3000, 8, 6, GREEN));
    let mut backend = HeadlessBackend::new(size(100, 100));
    let image = cache.render_to_image(far, 1.0, &mut backend).unwrap();

    assert_eq!((image.width(), image.height()), (8, 6));
    assert_eq!(image.pixel(7, 5), Some(rgba(GREEN)));
}

#[test]
fn a_hidden_child_is_left_out() {
    let (mut cache, parent, child) = panel();
    let mut backend = HeadlessBackend::new(size(100, 100));

    cache.get_mut(child).unwrap().set_hidden(true);

    let image = cache.render_to_image(parent, 1.0, &mut backend).unwrap();

    assert_eq!(image.pixel(5, 5), Some(rgba(RED)));
}

#[test]
fn a_child_is_cropped_to_its_parent() {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(100, 100))));

    let parent = cache.add_child(ROOT_WIDGET_ID, swatch(0, 0, 10, 10, RED));

    cache.add_child(parent, swatch(5, 5, 30, 30, BLUE));

    let mut backend = HeadlessBackend::new(size(100, 100));
    let image = cache.render_to_image(parent, 1.0, &mut backend).unwrap();

    assert_eq!((image.width(), image.height()), (10, 10));
    assert_eq!(image.pixel(9, 9), Some(rgba(BLUE)));
    assert_eq!(image.pixel(4, 4), Some(rgba(RED)));
}

#[test]
fn rendering_changes_nothing_on_screen() {
    let (mut cache, parent, _) = panel();
    let mut backend = HeadlessBackend::new(size(100, 100));

    cache.draw_loop(&mut backend);

    let painted = backend.painted.len();

    cache.render_to_image(parent, 1.0, &mut backend).unwrap();

    assert_eq!(backend.painted.len(), painted);
    assert!(!cache.draw_loop(&mut backend));
}

#[test]
fn an_unknown_widget_and_an_empty_widget_fail() {
    let (mut cache, _, _) = panel();
    let mut backend = HeadlessBackend::new(size(100, 100));
    let empty = cache.add_child(ROOT_WIDGET_ID, swatch(0, 0, 0, 5, RED));

    assert!(matches!(
        cache.render_to_image(99, 1.0, &mut backend),
        Err(Error::UnknownWidget { id: 99 })
    ));
    assert!(matches!(
        cache.render_to_image(empty, 1.0, &mut backend),
        Err(Error::Image { .. })
    ));
}

#[test]
fn rendering_queues_widget_rendered() {
    let (mut cache, parent, _) = panel();
    let mut backend = HeadlessBackend::new(size(100, 100));

    cache.take_pending_events();
    cache.render_to_image(parent, 1.0, &mut backend).unwrap();

    let events = cache.take_pending_events();

    assert!(events.iter().any(|event| matches!(
        event,
        Event::Engine(EngineEvent::WidgetRendered { id }) if *id == parent
    )));
}

#[test]
fn the_engine_renders_the_root_at_any_scale() {
    let mut engine: Engine = Engine::new(size(40, 20), 30);
    let mut backend = HeadlessBackend::new(size(40, 20));
    let image = engine
        .render_to_image(&mut backend, ROOT_WIDGET_ID, 2.0)
        .unwrap();

    assert_eq!((image.width(), image.height()), (80, 40));
}

#[test]
#[cfg_attr(miri, ignore = "writes to the file system")]
fn a_rendered_image_saves_as_a_png() {
    let (mut cache, parent, _) = panel();
    let mut backend = HeadlessBackend::new(size(100, 100));
    let image = cache.render_to_image(parent, 1.0, &mut backend).unwrap();
    let path = std::env::temp_dir().join("pushrod-render-to-image-test.png");

    image.save_png(&path).unwrap();

    let bytes = std::fs::read(&path).unwrap();

    std::fs::remove_file(&path).ok();

    assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));
}
