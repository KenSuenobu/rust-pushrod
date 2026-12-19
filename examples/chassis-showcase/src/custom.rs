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
use pushrod::geometry::{Point, Rect, Vector, point, size, vector};
use pushrod::input::gestures::GestureController;
use pushrod::paint::{self, Painter};
use pushrod::pointer::{POINTER_SIZE, PointerShape, artwork};
use pushrod::widget::{Invalidation, Widget, WidgetCore};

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
