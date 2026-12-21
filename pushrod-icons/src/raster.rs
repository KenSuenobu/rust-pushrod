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

//! # Drawing icons
//!
//! An icon is a list of [`Shape`]s on a 16 by 16 design grid, where a pixel center of a 16-pixel
//! icon is at `n + 0.5`.  [`render`] draws the shapes at any pixel size as a white mask: every
//! pixel white, its alpha the part of it the shapes cover.  Lines are one design unit wide, scaled
//! to whole pixels, with square ends, and lines along an axis are moved onto whole pixels so they
//! stay sharp at every size.

use pushrod::image::Image;

/// The width and height of the design grid.
pub const GRID: f32 = 16.0;

/// Samples per pixel along each axis; a pixel's coverage is measured at `SAMPLES * SAMPLES`
/// points.
const SAMPLES: u32 = 4;

/// One part of an icon, in design grid units.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A straight line from one point to another, with square ends.
    Line((f32, f32), (f32, f32)),
    /// A filled rectangle: its left, top, width, and height.
    Fill(f32, f32, f32, f32),
    /// A filled polygon through its corners, in order.
    Poly(Vec<(f32, f32)>),
    /// A circle outline: its center and radius.
    Ring((f32, f32), f32),
    /// Part of a circle outline: center, radius, and the angles it runs between, in degrees,
    /// clockwise from the right (`0` right, `90` down).  The second angle is the larger.
    Arc((f32, f32), f32, f32, f32),
}

impl Shape {
    /// Moves every point of the shape, and turns arc angles to match.
    ///
    /// # Arguments
    ///
    /// * `point` - Maps a point to its new place.
    /// * `angles` - Maps an arc's start and end angles to the new start and end.
    ///
    /// # Returns
    ///
    /// The moved shape.
    pub fn map(
        &self,
        point: &dyn Fn((f32, f32)) -> (f32, f32),
        angles: &dyn Fn(f32, f32) -> (f32, f32),
    ) -> Shape {
        match self {
            Shape::Line(a, b) => Shape::Line(point(*a), point(*b)),
            Shape::Fill(x, y, w, h) => {
                let (ax, ay) = point((*x, *y));
                let (bx, by) = point((x + w, y + h));

                Shape::Fill(ax.min(bx), ay.min(by), (bx - ax).abs(), (by - ay).abs())
            }
            Shape::Poly(points) => Shape::Poly(points.iter().map(|p| point(*p)).collect()),
            Shape::Ring(center, r) => Shape::Ring(point(*center), *r),
            Shape::Arc(center, r, from, to) => {
                let (from, to) = angles(*from, *to);

                Shape::Arc(point(*center), *r, from, to)
            }
        }
    }
}

/// Joins points with lines, as a pen drawing without lifting.
///
/// # Arguments
///
/// * `points` - The points, in order.
///
/// # Returns
///
/// One line between each pair of neighboring points.
pub fn polyline(points: &[(f32, f32)]) -> Vec<Shape> {
    points.windows(2).map(|w| Shape::Line(w[0], w[1])).collect()
}

/// Builds an arrowhead: a filled triangle.
///
/// # Arguments
///
/// * `base` - The middle of the triangle's back edge.
/// * `direction` - The direction the arrow points, as a unit vector.
/// * `length` - The distance from the back edge to the tip.
/// * `half` - Half the width of the back edge.
///
/// # Returns
///
/// The triangle.
pub fn head(base: (f32, f32), direction: (f32, f32), length: f32, half: f32) -> Shape {
    let (x, y) = base;
    let (dx, dy) = direction;

    Shape::Poly(vec![
        (x + dx * length, y + dy * length),
        (x - dy * half, y + dx * half),
        (x + dy * half, y - dx * half),
    ])
}

/// A shape scaled to pixels, ready to test points against.
enum Placed {
    /// A line: its start, unit direction, length, and half width.
    Line {
        start: (f32, f32),
        dir: (f32, f32),
        length: f32,
        half: f32,
    },
    /// A rectangle: left, top, right, bottom.
    Fill(f32, f32, f32, f32),
    /// A polygon's corners.
    Poly(Vec<(f32, f32)>),
    /// A circle outline, or part of one: center, radius, half width, and angle range (start and
    /// sweep, in degrees), if only part.
    Ring {
        center: (f32, f32),
        r: f32,
        half: f32,
        range: Option<(f32, f32)>,
    },
}

/// Moves a pixel coordinate so a line of a whole number of pixels centered on it covers whole
/// pixels.
///
/// # Arguments
///
/// * `c` - The coordinate, in pixels.
/// * `width` - The line width, in pixels.
///
/// # Returns
///
/// The nearest such coordinate.
fn snap(c: f32, width: f32) -> f32 {
    (c - width / 2.0).round() + width / 2.0
}

/// Scales a shape from the design grid to pixels.
///
/// # Arguments
///
/// * `shape` - The shape.
/// * `k` - Pixels per design unit.
/// * `width` - The line width, in pixels.
///
/// # Returns
///
/// The placed shape.
fn place(shape: &Shape, k: f32, width: f32) -> Placed {
    let half = width / 2.0;

    match shape {
        Shape::Line((ax, ay), (bx, by)) => {
            let a = (snap(ax * k, width), snap(ay * k, width));
            let b = (snap(bx * k, width), snap(by * k, width));
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let length = (dx * dx + dy * dy).sqrt();
            let dir = if length > 0.0 {
                (dx / length, dy / length)
            } else {
                (1.0, 0.0)
            };

            Placed::Line {
                start: a,
                dir,
                length,
                half,
            }
        }
        Shape::Fill(x, y, w, h) => Placed::Fill(
            (x * k).round(),
            (y * k).round(),
            ((x + w) * k).round(),
            ((y + h) * k).round(),
        ),
        Shape::Poly(points) => Placed::Poly(points.iter().map(|(x, y)| (x * k, y * k)).collect()),
        Shape::Ring((x, y), r) => Placed::Ring {
            center: (x * k, y * k),
            r: r * k,
            half,
            range: None,
        },
        Shape::Arc((x, y), r, from, to) => Placed::Ring {
            center: (x * k, y * k),
            r: r * k,
            half,
            range: Some((*from, to - from)),
        },
    }
}

/// Returns whether a placed shape covers a point.
///
/// # Arguments
///
/// * `shape` - The placed shape.
/// * `p` - The point, in pixels.
///
/// # Returns
///
/// `true` if the point is inside.
fn covers(shape: &Placed, (px, py): (f32, f32)) -> bool {
    match shape {
        Placed::Line {
            start,
            dir,
            length,
            half,
        } => {
            let (vx, vy) = (px - start.0, py - start.1);
            let along = vx * dir.0 + vy * dir.1;
            let across = vx * -dir.1 + vy * dir.0;

            along >= -half && along <= length + half && across.abs() <= *half
        }
        Placed::Fill(left, top, right, bottom) => {
            px >= *left && px < *right && py >= *top && py < *bottom
        }
        Placed::Poly(points) => {
            // Even-odd rule: count the edges a ray to the right crosses.
            let mut inside = false;

            for (i, a) in points.iter().enumerate() {
                let b = points[(i + 1) % points.len()];

                if (a.1 > py) != (b.1 > py) && px < a.0 + (py - a.1) * (b.0 - a.0) / (b.1 - a.1) {
                    inside = !inside;
                }
            }
            inside
        }
        Placed::Ring {
            center,
            r,
            half,
            range,
        } => {
            let (dx, dy) = (px - center.0, py - center.1);

            if ((dx * dx + dy * dy).sqrt() - r).abs() > *half {
                return false;
            }

            range.is_none_or(|(from, sweep)| {
                (dy.atan2(dx).to_degrees() - from).rem_euclid(360.0) <= sweep
            })
        }
    }
}

/// Draws shapes as a white mask.
///
/// # Arguments
///
/// * `shapes` - The shapes, on the 16 by 16 design grid.
/// * `pixels` - The width and height of the image; `0` is taken as `1`.
///
/// # Returns
///
/// The image: white pixels whose alpha is the part the shapes cover.  `None` only if the image
/// is too large to hold in memory.
pub fn render(shapes: &[Shape], pixels: u32) -> Option<Image> {
    let pixels = pixels.max(1);
    let k = pixels as f32 / GRID;
    let width = k.round().max(1.0);
    let placed: Vec<Placed> = shapes.iter().map(|s| place(s, k, width)).collect();
    let mut rgba = Vec::with_capacity((pixels as usize).checked_pow(2)?.checked_mul(4)?);

    for y in 0..pixels {
        for x in 0..pixels {
            let mut hits = 0;

            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let point = (
                        x as f32 + (sx as f32 + 0.5) / SAMPLES as f32,
                        y as f32 + (sy as f32 + 0.5) / SAMPLES as f32,
                    );

                    if placed.iter().any(|shape| covers(shape, point)) {
                        hits += 1;
                    }
                }
            }

            let alpha = (hits * 255 + SAMPLES * SAMPLES / 2) / (SAMPLES * SAMPLES);

            rgba.extend_from_slice(&[255, 255, 255, alpha as u8]);
        }
    }

    Image::new(pixels, pixels, rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the alpha of a pixel.
    fn alpha(image: &Image, x: u32, y: u32) -> u8 {
        image.pixel(x, y).unwrap()[3]
    }

    #[test]
    fn a_one_unit_line_covers_whole_pixels_at_every_size() {
        let line = [Shape::Line((2.5, 7.5), (12.5, 7.5))];

        for pixels in [16, 24, 32, 48] {
            let image = render(&line, pixels).unwrap();
            let column = pixels / 2;
            let row: Vec<u8> = (0..pixels).map(|y| alpha(&image, column, y)).collect();

            assert!(
                row.iter().all(|a| *a == 0 || *a == 255),
                "{pixels}: {row:?}"
            );
            assert_eq!(
                row.iter().filter(|a| **a == 255).count() as f32,
                (pixels as f32 / GRID).round(),
                "{pixels}"
            );
        }
    }

    #[test]
    fn fills_polygons_rings_and_arcs_cover_their_insides() {
        let fill = render(&[Shape::Fill(2.0, 2.0, 4.0, 4.0)], 16).unwrap();

        assert_eq!(alpha(&fill, 3, 3), 255);
        assert_eq!(alpha(&fill, 7, 7), 0);

        let triangle = render(
            &[Shape::Poly(vec![(0.0, 0.0), (16.0, 0.0), (0.0, 16.0)])],
            16,
        )
        .unwrap();

        assert_eq!(alpha(&triangle, 1, 1), 255);
        assert_eq!(alpha(&triangle, 14, 14), 0);

        let ring = render(&[Shape::Ring((7.5, 7.5), 6.0)], 16).unwrap();

        assert!(alpha(&ring, 13, 7) > 0);
        assert_eq!(alpha(&ring, 7, 7), 0);

        // The right half of a circle: from straight up (270) round to straight down (450).
        let arc = render(&[Shape::Arc((7.5, 7.5), 6.0, 270.0, 450.0)], 16).unwrap();

        assert!(alpha(&arc, 13, 7) > 0);
        assert_eq!(alpha(&arc, 1, 7), 0);
    }

    #[test]
    fn every_pixel_is_white() {
        let image = render(&[Shape::Fill(0.0, 0.0, 8.0, 16.0)], 16).unwrap();

        assert!(image.pixels().chunks(4).all(|p| p[..3] == [255, 255, 255]));
    }

    #[test]
    fn map_moves_points_and_turns_arcs() {
        let flip = |(x, y): (f32, f32)| (15.0 - x, y);
        let angles = |from: f32, to: f32| (180.0 - to, 180.0 - from);
        let arc = Shape::Arc((4.0, 4.0), 2.0, 270.0, 450.0).map(&flip, &angles);

        assert_eq!(arc, Shape::Arc((11.0, 4.0), 2.0, -270.0, -90.0));
        assert_eq!(
            Shape::Fill(1.0, 2.0, 3.0, 4.0).map(&flip, &angles),
            Shape::Fill(11.0, 2.0, 3.0, 4.0)
        );
    }

    #[test]
    fn a_zero_size_draws_one_pixel() {
        assert_eq!(render(&[], 0).unwrap().width(), 1);
    }
}
