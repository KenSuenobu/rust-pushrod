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

//! The widgets the pages draw themselves: a form file holds only the widget types registered
//! with the engine, so each of these goes where its form has a host panel (see
//! [`put`](crate::app::put)).

use pushrod::color::Color;
use pushrod::controllers::ControllerEvent;
use pushrod::event::{Event, EventCtx, Propagation};
use pushrod::geometry::{Point, Rect, Size, Vector, point, size, vector};
use pushrod::input::gestures::GestureController;
use pushrod::paint::{self, MeshTexture, MeshVertex, Painter, TextJustify, TextStyle, Truncate};
use pushrod::pointer::{POINTER_SIZE, PointerShape, artwork};
use pushrod::widget::{Invalidation, Widget, WidgetCore};
use std::cell::Cell;

/// The environment variable that asks for 3D, set to `1`.  The tour clears it, so its pictures
/// show the canvases' placeholders.
pub const GPU_VARIABLE: &str = "PUSHROD_SHOWCASE_GPU";

/// The light gray behind the pointer artwork and the gesture panels.
pub const SWATCH: Color = Color::RGB(236, 236, 236);

/// The gesture panels' fill and frame.
const PANEL_FILL: Color = SWATCH;
const PANEL_FRAME: Color = Color::RGB(190, 190, 190);

/// The picture: a light square with a darker disc in the middle, black outlines.
const SQUARE_FILL: Color = Color::RGB(200, 200, 200);
const DISC_FILL: Color = Color::RGB(150, 150, 150);

/// The picture's square side and disc radius at a zoom of 1.
const SQUARE_SIDE: f32 = 32.0;
const DISC_RADIUS: f32 = 8.0;

/// How far the picture may zoom out and in.
const MIN_ZOOM: f32 = 0.5;
const MAX_ZOOM: f32 = 8.0;

/// Draws one shape of Pushrod's pointer set at 1x inside a bordered box.
#[derive(Debug)]
pub struct PointerArt {
    core: WidgetCore,
    shape: PointerShape,
}

impl PointerArt {
    /// Creates the box for a shape; the form's host panel gives it its place.
    ///
    /// # Arguments
    ///
    /// * `shape` - The shape drawn.
    ///
    /// # Returns
    ///
    /// The box, two pixels larger than the artwork on each side.
    pub fn new(shape: PointerShape) -> Self {
        let side = POINTER_SIZE + 4;

        Self {
            core: WidgetCore::new(point(0, 0), size(side, side)),
            shape,
        }
    }
}

impl Widget for PointerArt {
    /// Returns the box's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the box's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Fills the box light gray, draws its border, and draws the shape's 1x artwork pixel by
    /// pixel.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the box.
    fn paint(&self, p: &mut dyn Painter) {
        let art = artwork(self.shape, 1.0);

        paint::fill(p, SWATCH);
        paint::border(p, self.get_size(), Color::RGB(160, 160, 160), 1);

        for y in 0..art.height {
            for x in 0..art.width {
                if let Some([r, g, b, 255]) = art.pixel(x, y) {
                    p.fill_rect(
                        Rect::new(x as i32 + 2, y as i32 + 2, 1, 1),
                        Color::RGB(r, g, b),
                    );
                }
            }
        }
    }
}

/// Fills a disc, one row of pixels at a time.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `center` - The disc's center.
/// * `radius` - Its radius, in pixels.
/// * `color` - Its color.
fn disc(p: &mut dyn Painter, center: Vector, radius: f32, color: Color) {
    let rows = radius.max(0.0).round() as i32;

    for dy in -rows..=rows {
        let half = (radius * radius - (dy * dy) as f32).max(0.0).sqrt();
        let left = (center.x - half).round() as i32;
        let width = ((center.x + half).round() as i32 - left + 1).max(1) as u32;

        p.fill_rect(
            Rect::new(left, center.y.round() as i32 + dy, width, 1),
            color,
        );
    }
}

/// A picture that zooms around the pinch center and pans with two fingers: what an image viewer
/// or canvas view does with a [`GestureController`].
#[derive(Debug)]
pub struct ZoomCanvas {
    core: WidgetCore,
    /// How much the picture is magnified.
    zoom: f32,
    /// Where the picture's center is, in the canvas's own coordinates.
    center: Vector,
    /// Whether to draw two fingers about to pinch, until the first pinch.
    hint: bool,
}

impl ZoomCanvas {
    /// Creates a canvas showing the picture in its middle.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The canvas's place in its panel, and its size.
    /// * `zoom` - The starting zoom.
    /// * `hint` - Whether to draw two fingers about to pinch.
    ///
    /// # Returns
    ///
    /// The canvas.
    pub fn new(bounds: Rect, zoom: f32, hint: bool) -> Self {
        let mut core = WidgetCore::new(point(bounds.x, bounds.y), size(bounds.w, bounds.h));

        core.add_controller(GestureController::new());

        Self {
            core,
            zoom,
            center: vector(bounds.w as f32 / 2.0, bounds.h as f32 / 2.0),
            hint,
        }
    }

    /// Returns how much the picture is magnified.
    ///
    /// # Returns
    ///
    /// The zoom.
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Zooms around a point, so the part of the picture under it stays still.
    ///
    /// # Arguments
    ///
    /// * `scale` - How much to zoom by.
    /// * `around` - The point, in the canvas's own coordinates.
    fn pinch(&mut self, scale: f32, around: Vector) {
        let zoom = (self.zoom * scale).clamp(MIN_ZOOM, MAX_ZOOM);
        let applied = zoom / self.zoom;

        self.center = around + (self.center - around) * applied;
        self.zoom = zoom;
        self.hint = false;
    }
}

impl Widget for ZoomCanvas {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the white canvas, the picture at its zoom, and the pinch hint.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the canvas.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();

        paint::fill(p, Color::WHITE);

        let side = SQUARE_SIDE * self.zoom;
        let corner = self.center - vector(side / 2.0, side / 2.0);
        let square = Rect::new(
            corner.x.round() as i32,
            corner.y.round() as i32,
            side.round() as u32,
            side.round() as u32,
        );
        let radius = DISC_RADIUS * self.zoom;

        p.fill_rect(square, SQUARE_FILL);
        p.rect(square, Color::BLACK);
        disc(p, self.center, radius, Color::BLACK);
        disc(p, self.center, radius - 1.0, DISC_FILL);

        if self.hint {
            // Two fingertips on a diagonal, each with the line it moves along.
            for (tip, end) in [
                (vector(-27.0, -7.0), vector(-40.0, -20.0)),
                (vector(29.0, 17.0), vector(40.0, 28.0)),
            ] {
                p.line(
                    (self.center + tip).round(),
                    (self.center + end).round(),
                    Color::BLACK,
                );
                disc(p, self.center + tip, 4.0, Color::BLACK);
            }
        }

        paint::border(p, bounds, Color::BLACK, 1);
    }

    /// Zooms for a pinch and pans for two fingers moving together, then tells the page.
    ///
    /// # Arguments
    ///
    /// * `event` - What the gesture controller recognized.
    /// * `ctx` - The context, for the canvas's position and to emit `ValueChanged`.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for a pinch or pan.
    fn on_controller_event(&mut self, event: &ControllerEvent, ctx: &mut EventCtx) -> Propagation {
        let origin = ctx.origin();

        match event {
            ControllerEvent::Pinch { scale, center } => {
                let around = Point::new(center.x - origin.x, center.y - origin.y);

                self.pinch(*scale, Vector::from(around));
            }
            ControllerEvent::Pan { delta } => self.center += *delta,
            _ => return Propagation::Continue,
        }

        self.invalidate(Invalidation::Paint);
        ctx.emit(Event::ValueChanged { id: self.get_id() });
        Propagation::Stop
    }
}

/// Three short gray lines beside the list: it is still moving.
#[derive(Debug)]
pub struct MotionLines {
    core: WidgetCore,
}

impl MotionLines {
    /// Creates the lines; the form's host panel gives them their place and size.
    ///
    /// # Returns
    ///
    /// The widget.
    pub fn new() -> Self {
        Self {
            core: WidgetCore::new(point(0, 0), size(3, 90)),
        }
    }
}

impl Default for MotionLines {
    /// Creates the lines, as [`MotionLines::new`] does.
    ///
    /// # Returns
    ///
    /// The widget.
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for MotionLines {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the lines on the panel's gray.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the lines.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, PANEL_FILL);

        for top in [0, 36, 72] {
            p.line(point(1, top), point(1, top + 16), PANEL_FRAME);
        }
    }
}

/// Returns whether the environment variable `PUSHROD_SHOWCASE_GPU` is `1`, which asks for 3D, as
/// it does for the hand-written Showcase.
///
/// # Returns
///
/// `true` if the GL Canvas page should render its cube.
pub fn gpu_asked() -> bool {
    std::env::var(GPU_VARIABLE).is_ok_and(|value| value == "1")
}

/// What a 3D canvas draws where it can't render: a white box with a one-pixel black border and
/// the canvas's name in the middle.
#[derive(Debug)]
pub struct CanvasPlaceholder {
    core: WidgetCore,
    label: &'static str,
}

impl CanvasPlaceholder {
    /// Creates the placeholder; the form's host panel gives it its place and size.
    ///
    /// # Arguments
    ///
    /// * `label` - The text in the middle, such as "GPU canvas".
    ///
    /// # Returns
    ///
    /// The widget.
    pub fn new(label: &'static str) -> Self {
        Self {
            core: WidgetCore::new(point(0, 0), size(320, 200)),
            label,
        }
    }
}

impl Widget for CanvasPlaceholder {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the box, its border, and the name.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the placeholder.
    fn paint(&self, p: &mut dyn Painter) {
        let size = self.get_size();
        let style = TextStyle::new(Default::default(), Color::BLACK, TextJustify::Center);
        let inside = Rect::new(4, 0, size.w.saturating_sub(8), size.h);

        p.fill(Color::WHITE);
        paint::text(p, inside, &style, Color::BLACK, self.label, Truncate::End);
        paint::border(p, size, Color::BLACK, 1);
    }
}

/// The light gray behind the meshes.
const MESH_BACKGROUND: Color = Color::RGB(232, 232, 232);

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
pub struct MeshDemo {
    core: WidgetCore,
    /// The checkerboard, made on the first paint and drawn with on every paint after.
    texture: Cell<Option<MeshTexture>>,
}

impl MeshDemo {
    /// Creates the demonstration; the form's host panel gives it its place.
    ///
    /// # Returns
    ///
    /// The widget, 240 by 180 pixels.
    pub fn new() -> Self {
        Self {
            core: WidgetCore::new(point(0, 0), size(240, 180)),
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

impl Default for MeshDemo {
    /// Creates the demonstration, as [`MeshDemo::new`] does.
    ///
    /// # Returns
    ///
    /// The widget.
    fn default() -> Self {
        Self::new()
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
        paint::fill(p, MESH_BACKGROUND);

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
