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

//! Layers (issue #113): widgets painted into their parent's texture look the same as widgets
//! with textures of their own, with SDL's software renderer, and the texture ledger agrees with
//! the holders as textures are merged away and evicted.
//!
//! Both renders happen on the same machine, so unlike the goldens in `visual.rs` this runs on
//! every `cargo test`.  The SDL checks share one test function because SDL's video subsystem is
//! initialized once.

use pushrod::backend::Backend;
use pushrod::cache::{CacheHint, WidgetCache};
use pushrod::color::Color;
use pushrod::geometry::Size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_sdl3::{Sdl3Backend, WindowSettings};
use pushrod_widgets::prelude::*;
use support::golden::{Pixels, compare, load_png};

#[allow(dead_code)] // Only `compare` and `load_png` are used here.
#[path = "../../pushrod-sdl2/tests/support/mod.rs"]
mod support;

/// The window's size.
const WINDOW: Size = Size { w: 320, h: 200 };

/// Builds a panel of widgets, each leaf with one cache hint.
///
/// # Arguments
///
/// * `cache` - The cache to build in.
/// * `hint` - The leaves' cache hint.
///
/// # Returns
///
/// The leaves' IDs.
fn build(cache: &mut WidgetCache, hint: CacheHint) -> Vec<WidgetId> {
    let mut panel = Panel::new().at(0, 0).size(WINDOW.w, WINDOW.h);

    panel.set_color(Color::RGBA(225, 225, 225, 255));

    let panel = cache.add(Box::new(panel));
    let leaves: Vec<Box<dyn Widget>> = vec![
        Box::new(Text::new("Sample text").at(10, 10).size(200, 18)),
        Box::new(Button::new("Press me").at(10, 36).size(120, 24)),
        Box::new(CheckBox::new("Remember me").at(140, 36).size(150, 24)),
        Box::new(ProgressBar::new(100.0).at(10, 70).size(200, 16).value(40.0)),
        Box::new(Separator::horizontal(200).at(10, 96)),
        Box::new(
            TextField::new()
                .at(10, 110)
                .size(200, 24)
                .with_text("Jane Doe"),
        ),
    ];

    leaves
        .into_iter()
        .map(|mut leaf| {
            leaf.set_cache_hint(hint);
            cache.add_child(panel, leaf)
        })
        .collect()
}

/// Renders the panel and reads the window's pixels.
///
/// # Arguments
///
/// * `hint` - The leaves' cache hint.
///
/// # Returns
///
/// The pixels, the leaves, and how many textures the widgets held.
fn render(hint: CacheHint) -> (Pixels, Vec<WidgetId>, usize) {
    let mut backend = Sdl3Backend::new(&WindowSettings::new("layers", WINDOW)).unwrap();
    let mut cache = WidgetCache::new();
    let leaves = build(&mut cache, hint);
    let path = std::env::temp_dir().join(format!(
        "pushrod-layers-{hint:?}-{}.png",
        std::process::id()
    ));

    cache.draw_loop(&mut backend);
    backend.save_screenshot(path.to_str().unwrap()).unwrap();

    let pixels = load_png(&path).unwrap();

    std::fs::remove_file(&path).unwrap();

    let textures = cache.texture_count();

    // The textures the holders report are all the textures alive: none leaked.
    assert_eq!(
        backend.live_textures(),
        Some(pushrod_sdl3::ledger::textures_alive())
    );

    for &leaf in &leaves {
        assert_eq!(cache.has_own_texture(leaf), hint == CacheHint::Own);
    }

    // Hidden, with a budget that holds only the panel, every leaf texture is evicted.
    for &leaf in &leaves {
        cache.get_mut(leaf).unwrap().set_hidden(true);
    }

    cache.draw_loop(&mut backend);
    cache.set_texture_budget(Some(cache.texture_memory() - 1));
    cache.invalidate_all();
    cache.draw_loop(&mut backend);
    cache.set_texture_budget(Some(u64::from(WINDOW.get_memory_size())));
    cache.invalidate_all();
    cache.draw_loop(&mut backend);

    assert_eq!(cache.texture_count(), 1);
    assert_eq!(
        backend.live_textures(),
        Some(pushrod_sdl3::ledger::textures_alive())
    );

    (pixels, leaves, textures)
}

#[test]
fn merged_widgets_look_the_same_and_free_their_textures() {
    if std::env::var_os("SDL_VIDEODRIVER").is_none() {
        // SAFETY: set before any other thread in this test binary reads the environment.
        unsafe { std::env::set_var("SDL_VIDEODRIVER", "dummy") };
    }

    if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
        // SAFETY: as above.
        unsafe { std::env::set_var("SDL_RENDER_DRIVER", "software") };
    }

    let (own, leaves, own_textures) = render(CacheHint::Own);
    let (merged, _, merged_textures) = render(CacheHint::Parent);
    let result = compare(&merged, &own);

    assert!(
        result.matches,
        "{} pixels differ between merged and own textures",
        result.bad
    );
    assert_eq!(own_textures, 1 + leaves.len());
    assert_eq!(merged_textures, 1);
}
