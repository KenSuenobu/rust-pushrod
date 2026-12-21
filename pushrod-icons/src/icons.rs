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

//! # The icon drawings
//!
//! Each icon is a list of [`Shape`]s on the 16 by 16 design grid, centered on `(7.5, 7.5)`:
//! one-weight lines, plain fills, and arrowheads, flat in Pushrod's style.  The arrows and redo
//! are turned or mirrored copies of the up arrow and undo.

use crate::raster::{Shape, head, polyline};

/// The middle of the design grid's drawing area.
const MID: f32 = 7.5;

/// Returns the drawing of an icon.
///
/// # Arguments
///
/// * `name` - The icon's name, one of [`NAMES`](crate::NAMES).
///
/// # Returns
///
/// The shapes, or `None` for a name the set does not have.
pub fn shapes(name: &str) -> Option<Vec<Shape>> {
    let shapes = match name {
        "new" => new(),
        "open" => open(),
        "save" => save(),
        "cut" => cut(),
        "copy" => copy(),
        "paste" => paste(),
        "undo" => undo(),
        "redo" => mirror(&undo()),
        "find" => find(),
        "settings" => settings(),
        "add" => vec![
            Shape::Line((MID, 2.5), (MID, 12.5)),
            Shape::Line((2.5, MID), (12.5, MID)),
        ],
        "remove" => vec![Shape::Line((2.5, MID), (12.5, MID))],
        "edit" => edit(),
        "refresh" => refresh(),
        "info" => info(),
        "warning" => warning(),
        "error" => error(),
        "help" => help(),
        "arrow-up" => arrow_up(),
        "arrow-right" => turn(&arrow_up(), 1),
        "arrow-down" => turn(&arrow_up(), 2),
        "arrow-left" => turn(&arrow_up(), 3),
        _ => return None,
    };

    Some(shapes)
}

/// A page with its top right corner folded down.
fn new() -> Vec<Shape> {
    let mut s = polyline(&[
        (2.5, 0.5),
        (9.5, 0.5),
        (12.5, 3.5),
        (12.5, 14.5),
        (2.5, 14.5),
        (2.5, 0.5),
    ]);

    s.extend(polyline(&[(9.5, 0.5), (9.5, 3.5), (12.5, 3.5)]));
    s
}

/// A folder, its front flap open.
fn open() -> Vec<Shape> {
    let mut s = polyline(&[
        (0.5, 13.5),
        (0.5, 1.5),
        (4.5, 1.5),
        (6.5, 3.5),
        (12.5, 3.5),
        (12.5, 5.5),
    ]);

    s.extend(polyline(&[
        (0.5, 13.5),
        (3.5, 5.5),
        (14.5, 5.5),
        (11.5, 13.5),
        (0.5, 13.5),
    ]));
    s
}

/// A floppy disk: its shutter at the top and label at the bottom.
fn save() -> Vec<Shape> {
    let mut s = polyline(&[
        (0.5, 0.5),
        (11.5, 0.5),
        (14.5, 3.5),
        (14.5, 14.5),
        (0.5, 14.5),
        (0.5, 0.5),
    ]);

    s.extend(polyline(&[
        (3.5, 0.5),
        (3.5, 4.5),
        (10.5, 4.5),
        (10.5, 0.5),
    ]));
    s.extend(polyline(&[
        (2.5, 14.5),
        (2.5, 8.5),
        (12.5, 8.5),
        (12.5, 14.5),
    ]));
    s
}

/// Scissors: two finger rings and crossed blades.
fn cut() -> Vec<Shape> {
    vec![
        Shape::Ring((3.5, 11.5), 2.5),
        Shape::Ring((11.5, 11.5), 2.5),
        Shape::Line((5.0, 9.5), (11.5, 0.5)),
        Shape::Line((10.0, 9.5), (3.5, 0.5)),
    ]
}

/// Two pages, one in front of the other.
fn copy() -> Vec<Shape> {
    let mut s = polyline(&[
        (4.5, 4.5),
        (14.5, 4.5),
        (14.5, 14.5),
        (4.5, 14.5),
        (4.5, 4.5),
    ]);

    s.extend(polyline(&[
        (10.5, 4.5),
        (10.5, 0.5),
        (0.5, 0.5),
        (0.5, 10.5),
        (4.5, 10.5),
    ]));
    s
}

/// A clipboard with its clip and two lines of text.
fn paste() -> Vec<Shape> {
    let mut s = polyline(&[
        (4.5, 1.5),
        (1.5, 1.5),
        (1.5, 14.5),
        (13.5, 14.5),
        (13.5, 1.5),
        (10.5, 1.5),
    ]);

    s.extend(polyline(&[
        (4.5, 0.5),
        (10.5, 0.5),
        (10.5, 3.5),
        (4.5, 3.5),
        (4.5, 0.5),
    ]));
    s.push(Shape::Line((4.5, 7.5), (10.5, 7.5)));
    s.push(Shape::Line((4.5, 10.5), (10.5, 10.5)));
    s
}

/// An arrow that runs right, turns down and back, and points left: go back one step.
fn undo() -> Vec<Shape> {
    vec![
        Shape::Line((4.5, 4.5), (9.5, 4.5)),
        Shape::Arc((9.5, 9.0), 4.5, 270.0, 450.0),
        Shape::Line((9.5, 13.5), (3.5, 13.5)),
        head((5.0, 4.5), (-1.0, 0.0), 4.0, 3.5),
    ]
}

/// A magnifying glass.
fn find() -> Vec<Shape> {
    vec![
        Shape::Ring((6.0, 6.0), 4.5),
        Shape::Poly(vec![(9.0, 10.0), (10.0, 9.0), (15.0, 14.0), (14.0, 15.0)]),
    ]
}

/// A gear: a hub, a rim, and eight teeth.
fn settings() -> Vec<Shape> {
    let mut s = vec![Shape::Ring((MID, MID), 2.0), Shape::Ring((MID, MID), 4.5)];

    for step in 0..8 {
        let angle = (step as f32 * 45.0).to_radians();
        let (dx, dy) = (angle.cos(), angle.sin());
        let (nx, ny) = (-dy * 1.2, dx * 1.2);
        let point = |r: f32, side: f32| (MID + dx * r + nx * side, MID + dy * r + ny * side);

        s.push(Shape::Poly(vec![
            point(4.5, -1.0),
            point(7.0, -1.0),
            point(7.0, 1.0),
            point(4.5, 1.0),
        ]));
    }
    s
}

/// A pencil, point down to the left.
fn edit() -> Vec<Shape> {
    let mut s = polyline(&[
        (0.5, 14.5),
        (1.5, 10.5),
        (10.5, 1.5),
        (13.5, 4.5),
        (4.5, 13.5),
        (0.5, 14.5),
    ]);

    s.push(Shape::Line((8.5, 3.5), (11.5, 6.5)));
    s
}

/// A circular arrow, turning clockwise.
fn refresh() -> Vec<Shape> {
    let (r, end) = (5.5_f32, 300.0_f32);
    let at = end.to_radians();
    let base = (MID + r * at.cos(), MID + r * at.sin());

    vec![
        Shape::Arc((MID, MID), r, 0.0, end),
        head(base, (-at.sin(), at.cos()), 3.0, 3.0),
    ]
}

/// The letter i in a circle.
fn info() -> Vec<Shape> {
    vec![
        Shape::Ring((MID, MID), 6.5),
        Shape::Fill(7.0, 3.0, 1.0, 2.0),
        Shape::Line((MID, 6.5), (MID, 11.5)),
    ]
}

/// An exclamation mark in a triangle.
fn warning() -> Vec<Shape> {
    let mut s = polyline(&[(MID, 0.5), (14.5, 14.5), (0.5, 14.5), (MID, 0.5)]);

    s.push(Shape::Line((MID, 5.5), (MID, 9.5)));
    s.push(Shape::Fill(7.0, 11.0, 1.0, 2.0));
    s
}

/// A cross in a circle.
fn error() -> Vec<Shape> {
    vec![
        Shape::Ring((MID, MID), 6.5),
        Shape::Line((5.0, 5.0), (10.0, 10.0)),
        Shape::Line((10.0, 5.0), (5.0, 10.0)),
    ]
}

/// A question mark in a circle.
fn help() -> Vec<Shape> {
    vec![
        Shape::Ring((MID, MID), 6.5),
        Shape::Arc((MID, 5.5), 2.0, 180.0, 450.0),
        Shape::Line((MID, 7.5), (MID, 9.0)),
        Shape::Fill(7.0, 10.5, 1.0, 2.0),
    ]
}

/// An arrow pointing up.
fn arrow_up() -> Vec<Shape> {
    vec![
        Shape::Line((MID, 5.0), (MID, 14.5)),
        head((MID, 6.5), (0.0, -1.0), 6.0, 5.5),
    ]
}

/// Mirrors a drawing left to right.
///
/// # Arguments
///
/// * `shapes` - The drawing.
///
/// # Returns
///
/// The mirrored drawing.
fn mirror(shapes: &[Shape]) -> Vec<Shape> {
    let point = |(x, y): (f32, f32)| (2.0 * MID - x, y);
    let angles = |from: f32, to: f32| (180.0 - to, 180.0 - from);

    shapes.iter().map(|s| s.map(&point, &angles)).collect()
}

/// Turns a drawing clockwise about the middle of the grid.
///
/// # Arguments
///
/// * `shapes` - The drawing.
/// * `quarters` - How many quarter turns.
///
/// # Returns
///
/// The turned drawing.
fn turn(shapes: &[Shape], quarters: u32) -> Vec<Shape> {
    let mut out = shapes.to_vec();

    for _ in 0..quarters {
        let point = |(x, y): (f32, f32)| (2.0 * MID - y, x);
        let angles = |from: f32, to: f32| (from + 90.0, to + 90.0);

        out = out.iter().map(|s| s.map(&point, &angles)).collect();
    }
    out
}
