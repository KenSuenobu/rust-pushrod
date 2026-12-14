// Render to Image Example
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

//! Renders a small panel and its children to PNG files at scale 1 and scale 2 without opening a
//! window, then prints each picture's size and where it was saved.
//!
//! Run it with `cargo run --example render_to_image`.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::paint::{self, Painter};
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};

/// A widget that fills itself with one color.
#[derive(Debug)]
struct Swatch {
    core: WidgetCore,
    color: Color,
}

impl Swatch {
    /// Creates a swatch.
    ///
    /// # Arguments
    ///
    /// * `at` - The upper left-hand corner, relative to the parent.
    /// * `w` - The width.
    /// * `h` - The height.
    /// * `color` - The fill color.
    fn new(at: (i32, i32), w: u32, h: u32, color: Color) -> Box<Self> {
        Box::new(Self {
            core: WidgetCore::new(point(at.0, at.1), size(w, h)),
            color,
        })
    }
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

fn main() {
    let mut engine: Engine = Engine::new(size(200, 100), 30);
    let mut backend = HeadlessBackend::new(size(200, 100));
    let widgets = engine.widgets();
    let panel: WidgetId = widgets.add_child(
        ROOT_WIDGET_ID,
        Swatch::new((20, 10), 120, 60, Color::RGB(225, 225, 225)),
    );

    widgets.add_child(
        panel,
        Swatch::new((10, 10), 40, 20, Color::RGB(60, 90, 160)),
    );
    widgets.add_child(
        panel,
        Swatch::new((60, 10), 40, 20, Color::RGB(160, 60, 60)),
    );

    for scale in [1.0_f32, 2.0] {
        let image = engine
            .render_to_image(&mut backend, panel, scale)
            .expect("the panel renders");
        let path = std::env::temp_dir().join(format!("pushrod-panel-{scale}x.png"));

        image.save_png(&path).expect("the PNG is saved");
        println!(
            "scale {scale}: {} x {} pixels, saved to {}",
            image.width(),
            image.height(),
            path.display()
        );
    }
}
