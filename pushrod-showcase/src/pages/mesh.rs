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

//! The Meshes page: triangles drawn with `Painter::draw_mesh`, the way libraries such as egui
//! draw: blended colors, a texture made and changed through the painter, and clipping.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::color::Color;
use pushrod::geometry::{Rect, Size, point, size, vector};
use pushrod::paint::{self, MeshTexture, MeshVertex, Painter};
use pushrod::widget::{Widget, WidgetCore, WidgetId};
use std::cell::Cell;

/// The light gray behind the meshes.
const BACKGROUND: Color = Color::RGB(232, 232, 232);

/// A corner with no texture coordinate.
///
/// # Arguments
///
/// * `x`, `y` - The position, relative to the widget.
/// * `color` - The color.
///
/// # Returns
///
/// The corner.
fn plain(x: f32, y: f32, color: Color) -> MeshVertex {
    MeshVertex::new(vector(x, y), color, vector(0.0, 0.0))
}

/// A white corner with a texture coordinate, so the texture shows as it is.
///
/// # Arguments
///
/// * `x`, `y` - The position, relative to the widget.
/// * `u`, `v` - Where the corner falls on the texture.
///
/// # Returns
///
/// The corner.
fn textured(x: f32, y: f32, u: f32, v: f32) -> MeshVertex {
    MeshVertex::new(vector(x, y), Color::WHITE, vector(u, v))
}

/// The 8 by 8 texture: a black and white checkerboard of 2 by 2 squares, with a red texel in the
/// upper left-hand corner.
///
/// # Returns
///
/// The texture's RGBA bytes.
fn checkerboard() -> Vec<u8> {
    (0..8)
        .flat_map(|y| {
            (0..8).flat_map(move |x| match (x, y) {
                (0, 0) => [220, 40, 40, 255],
                _ if (x / 2 + y / 2) % 2 == 0 => [20, 20, 20, 255],
                _ => [250, 250, 250, 255],
            })
        })
        .collect()
}

/// Draws meshes: a triangle whose colors blend from corner to corner, a textured diamond, the
/// texture copied at twice its size, a half-transparent square, a triangle that reaches past the
/// widget, and a fan cut by a clip rectangle.
#[derive(Debug)]
struct MeshDemo {
    core: WidgetCore,
    /// The checkerboard, made on the first paint and drawn with on every paint after.
    texture: Cell<Option<MeshTexture>>,
}

impl MeshDemo {
    /// Creates the demonstration.
    ///
    /// # Arguments
    ///
    /// * `x`, `y` - The upper left-hand corner, relative to the parent.
    ///
    /// # Returns
    ///
    /// The widget, 240 by 180 pixels.
    fn new(x: i32, y: i32) -> Self {
        Self {
            core: WidgetCore::new(point(x, y), size(240, 180)),
            texture: Cell::new(None),
        }
    }

    /// Returns the checkerboard, making it through the painter the first time.  The texel at
    /// (1, 1) is then changed to blue with `update_mesh_texture`.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    ///
    /// # Returns
    ///
    /// The texture, or `None` if the painter draws no meshes.
    fn texture(&self, p: &mut dyn Painter) -> Option<MeshTexture> {
        if let Some(texture) = self.texture.get() {
            return Some(texture);
        }

        let texture = p
            .create_mesh_texture(Size::new(8, 8), &checkerboard())
            .ok()?;

        p.update_mesh_texture(texture, Rect::new(1, 1, 1, 1), &[30, 60, 220, 255])
            .ok()?;
        self.texture.set(Some(texture));

        Some(texture)
    }
}

impl Widget for MeshDemo {
    /// Returns the widget's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the widget's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the meshes over a light gray background, inside a one-pixel border.  A painter that
    /// draws no meshes leaves the background empty.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the widget.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, BACKGROUND);

        let shaded = [
            plain(12.0, 78.0, Color::RGB(220, 30, 30)),
            plain(66.0, 9.0, Color::RGB(30, 180, 60)),
            plain(105.0, 87.0, Color::RGB(40, 60, 220)),
        ];
        let _ = p.draw_mesh(&shaded, &[0, 1, 2], None);

        if let Some(texture) = self.texture(p) {
            let diamond = [
                textured(165.0, 6.0, 0.0, 0.0),
                textured(225.0, 51.0, 1.0, 0.0),
                textured(165.0, 96.0, 1.0, 1.0),
                textured(114.0, 51.0, 0.0, 1.0),
            ];
            let square = [
                textured(16.0, 100.0, 0.0, 0.0),
                textured(32.0, 100.0, 1.0, 0.0),
                textured(32.0, 116.0, 1.0, 1.0),
                textured(16.0, 116.0, 0.0, 1.0),
            ];

            let _ = p.draw_mesh(&diamond, &[0, 1, 2, 0, 2, 3], Some(texture));
            let _ = p.draw_mesh(&square, &[0, 1, 2, 0, 2, 3], Some(texture));
        }

        let tint = Color::RGBA(250, 200, 0, 128);
        let overlay = [
            plain(45.0, 45.0, tint),
            plain(90.0, 45.0, tint),
            plain(90.0, 105.0, tint),
            plain(45.0, 105.0, tint),
        ];
        let _ = p.draw_mesh(&overlay, &[0, 1, 2, 0, 2, 3], None);

        // Reaches past the widget's lower right-hand corner: the widget cuts it off.
        let past = [
            plain(180.0, 120.0, Color::RGB(40, 40, 40)),
            plain(300.0, 150.0, Color::RGB(40, 40, 40)),
            plain(195.0, 240.0, Color::RGB(160, 160, 160)),
        ];
        let _ = p.draw_mesh(&past, &[0, 1, 2], None);

        // A fan of four triangles, cut by a clip rectangle.
        let fan = [
            plain(108.0, 141.0, Color::BLACK),
            plain(60.0, 108.0, Color::RGB(200, 60, 60)),
            plain(156.0, 108.0, Color::RGB(60, 200, 60)),
            plain(156.0, 174.0, Color::RGB(60, 60, 200)),
            plain(60.0, 174.0, Color::RGB(200, 200, 60)),
        ];

        p.clip(Some(Rect::new(72, 117, 72, 48)));
        let _ = p.draw_mesh(&fan, &[0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 1], None);
        p.clip(None);

        paint::border(p, self.get_size(), Color::RGB(160, 160, 160), 1);
    }
}

/// Meshes: triangles with blended colors and a texture, drawn through the painter.
pub struct MeshPage;

impl Page for MeshPage {
    fn name(&self) -> &'static str {
        "Meshes"
    }

    fn group(&self) -> Group {
        Group::Core
    }

    fn description(&self) -> &'static str {
        "Triangles with blended colors and a texture, as libraries such as egui draw them."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 250));

        label(
            ui,
            root,
            10,
            10,
            500,
            "Blended colors, a texture, and drawing cut off by the widget and a clip",
        );
        ui.widgets()
            .add_child(root, Box::new(MeshDemo::new(10, 40)));
        label(
            ui,
            root,
            10,
            226,
            500,
            "The same mesh draws the same with SDL2, SDL3, and headless.",
        );

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("mesh.rs")
    }
}
