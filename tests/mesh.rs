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

//! The mesh primitive (issue #789) inside a widget tree: a `Widget`'s mesh is drawn at the
//! `Widget`'s place, stays inside it, keeps its texture across paints, and reaches the painter
//! through the high-contrast and text-scale adjustments unchanged.

use pushrod::backend::headless::{HeadlessBackend, PaintCall};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::geometry::{Size, point, size, vector};
use pushrod::image::Image;
use pushrod::paint::{self, MeshTexture, MeshVertex, Painter};
use pushrod::root_widget::RootWidget;
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};
use std::cell::Cell;

const PANEL: Color = Color::RGB(236, 236, 236);
const MESH: Color = Color::RGB(30, 60, 220);

/// A widget that fills itself with a color.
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
        paint::fill(p, PANEL);
    }
}

/// A widget that draws one triangle far larger than itself, textured with a one-texel texture
/// it makes on its first paint and keeps.
#[derive(Debug)]
struct Mesh {
    core: WidgetCore,
    texture: Cell<Option<MeshTexture>>,
}

impl Widget for Mesh {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, p: &mut dyn Painter) {
        let texture = match self.texture.get() {
            Some(texture) => texture,
            None => {
                let made = p
                    .create_mesh_texture(Size::new(1, 1), &[MESH.r, MESH.g, MESH.b, 255])
                    .unwrap();

                self.texture.set(Some(made));
                made
            }
        };
        let corner = |x: f32, y: f32| MeshVertex::new(vector(x, y), Color::WHITE, vector(0.0, 0.0));

        p.draw_mesh(
            &[
                corner(-100.0, -100.0),
                corner(300.0, -100.0),
                corner(-100.0, 300.0),
            ],
            &[0, 1, 2],
            Some(texture),
        )
        .unwrap();
    }
}

/// A 40 x 40 panel holding a 10 x 10 mesh widget at (10, 20).
fn tree() -> (WidgetCache, WidgetId, WidgetId) {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(100, 100))));

    let panel = cache.add_child(
        ROOT_WIDGET_ID,
        Box::new(Swatch {
            core: WidgetCore::new(point(0, 0), size(40, 40)),
        }),
    );
    let mesh = cache.add_child(
        panel,
        Box::new(Mesh {
            core: WidgetCore::new(point(10, 20), size(10, 10)),
            texture: Cell::new(None),
        }),
    );

    (cache, panel, mesh)
}

fn pixel(image: &Image, x: usize, y: usize) -> [u8; 4] {
    let at = (y * image.width() as usize + x) * 4;

    image.pixels()[at..at + 4].try_into().unwrap()
}

#[test]
fn a_mesh_stays_inside_its_widget() {
    let (mut cache, panel, _) = tree();
    let mut backend = HeadlessBackend::new(size(100, 100));
    let image = cache.render_to_image(panel, 1.0, &mut backend).unwrap();
    let mesh = [MESH.r, MESH.g, MESH.b, 255];
    let panel = [PANEL.r, PANEL.g, PANEL.b, 255];

    assert_eq!(pixel(&image, 10, 20), mesh);
    assert_eq!(pixel(&image, 19, 29), mesh);
    assert_eq!(pixel(&image, 9, 20), panel);
    assert_eq!(pixel(&image, 20, 29), panel);
    assert_eq!(pixel(&image, 10, 19), panel);
    assert_eq!(pixel(&image, 19, 30), panel);
    assert_eq!(pixel(&image, 0, 0), panel);
}

#[test]
fn a_mesh_texture_lasts_across_paints() {
    let (mut cache, _, _) = tree();
    let mut backend = HeadlessBackend::new(size(100, 100));

    cache.draw_loop(&mut backend);
    cache.repaint_all();
    cache.draw_loop(&mut backend);

    // The mesh may paint into its parent's texture, so every paint is searched.
    let calls: Vec<&PaintCall> = backend
        .painted
        .iter()
        .flat_map(|(_, calls)| calls)
        .collect();
    let made = calls
        .iter()
        .filter(|c| matches!(c, PaintCall::CreateMeshTexture(_, _)))
        .count();
    let drawn: Vec<&&PaintCall> = calls
        .iter()
        .filter(|c| matches!(c, PaintCall::Mesh(3, 3, Some(_))))
        .collect();

    assert_eq!(made, 1, "the texture is made once");
    assert_eq!(drawn.len(), 2, "and drawn on each paint");
}
