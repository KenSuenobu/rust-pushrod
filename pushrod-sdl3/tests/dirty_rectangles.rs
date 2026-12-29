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

//! Dirty-rectangle redraw (issue #24): a frame redrawn only where it changed looks exactly like
//! the same frame redrawn whole, with SDL's software renderer.
//!
//! Both renders happen on the same machine, so unlike the goldens in `visual.rs` this runs on
//! every `cargo test`.  The SDL checks share one test function because SDL's video subsystem is
//! initialized once.

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::event::{EngineEvent, Event};
use pushrod::geometry::{Size, point};
use pushrod::widget::{Invalidation, Widget, WidgetId};
use pushrod_sdl3::{Sdl3Backend, WindowSettings};
use pushrod_widgets::prelude::*;
use support::golden::{Pixels, load_png};

#[allow(dead_code)] // Only `load_png` is used here.
#[path = "../../pushrod-sdl2/tests/support/mod.rs"]
mod support;

/// The window's size.
const WINDOW: Size = Size { w: 320, h: 200 };

/// Builds a panel of widgets.
///
/// # Arguments
///
/// * `cache` - The cache to build in.
///
/// # Returns
///
/// The progress bar and the button, the widgets the test changes.
fn build(cache: &mut WidgetCache) -> (WidgetId, WidgetId) {
    let mut panel = Panel::new().at(0, 0).size(WINDOW.w, WINDOW.h);

    panel.set_color(Color::RGBA(225, 225, 225, 255));

    let panel = cache.add(Box::new(panel));

    cache.add_child(
        panel,
        Box::new(Text::new("Sample text").at(10, 10).size(200, 18)),
    );

    let button = cache.add_child(
        panel,
        Box::new(Button::new("Press me").at(10, 36).size(120, 24)),
    );

    cache.add_child(
        panel,
        Box::new(CheckBox::new("Remember me").at(140, 36).size(150, 24)),
    );

    let progress = cache.add_child(
        panel,
        Box::new(ProgressBar::new(100.0).at(10, 70).size(200, 16).value(40.0)),
    );

    cache.add_child(
        panel,
        Box::new(
            TextField::new()
                .at(10, 110)
                .size(200, 24)
                .with_text("Jane Doe"),
        ),
    );

    (progress, button)
}

/// Reads the window's last frame.
///
/// # Arguments
///
/// * `backend` - The backend.
/// * `name` - A name for the temporary file.
///
/// # Returns
///
/// The pixels.
fn screenshot(backend: &mut Sdl3Backend, name: &str) -> Pixels {
    let path =
        std::env::temp_dir().join(format!("pushrod-dirty-{name}-{}.png", std::process::id()));

    backend.save_screenshot(path.to_str().unwrap()).unwrap();

    let pixels = load_png(&path).unwrap();

    std::fs::remove_file(&path).unwrap();
    pixels
}

/// Returns the areas of the partial redraws the cache reported.
///
/// # Arguments
///
/// * `cache` - The cache.
///
/// # Returns
///
/// The areas, in order.
fn partial_redraws(cache: &mut WidgetCache) -> Vec<pushrod::geometry::Rect> {
    cache
        .take_pending_events()
        .into_iter()
        .filter_map(|event| match event {
            Event::Engine(EngineEvent::PartialRedraw { area }) => Some(area),
            _ => None,
        })
        .collect()
}

#[test]
fn a_partial_redraw_looks_like_a_full_one() {
    if std::env::var_os("SDL_VIDEODRIVER").is_none() {
        // SAFETY: set before any other thread in this test binary reads the environment.
        unsafe { std::env::set_var("SDL_VIDEODRIVER", "dummy") };
    }

    if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
        // SAFETY: as above.
        unsafe { std::env::set_var("SDL_RENDER_DRIVER", "software") };
    }

    let mut backend = Sdl3Backend::new(&WindowSettings::new("dirty rectangles", WINDOW)).unwrap();
    let mut cache = WidgetCache::new();
    let (progress, button) = build(&mut cache);

    assert!(cache.draw_loop(&mut backend));
    assert!(
        partial_redraws(&mut cache).is_empty(),
        "the first frame is whole"
    );

    // One widget repainted, another moved: only their rectangles are redrawn.
    cache
        .get_as_mut::<ProgressBar>(progress)
        .unwrap()
        .set_value(Some(85.0));
    cache
        .get_mut(progress)
        .unwrap()
        .invalidate(Invalidation::Paint);
    cache.get_mut(button).unwrap().set_origin(point(20, 40));

    assert!(cache.draw_loop(&mut backend));
    assert_eq!(
        partial_redraws(&mut cache).len(),
        1,
        "the change is redrawn in part"
    );

    let partial = screenshot(&mut backend, "partial");

    cache.invalidate_all();
    assert!(cache.draw_loop(&mut backend));
    assert!(partial_redraws(&mut cache).is_empty(), "a full redraw");

    let full = screenshot(&mut backend, "full");

    assert_eq!((partial.w, partial.h), (full.w, full.h));
    assert!(
        partial.rgba == full.rgba,
        "the partial redraw differs from the full one"
    );
}
