// Node Graph: Layout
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

//! The measures of a node, and the curve of a wire.

use pushrod::geometry::{Point, Rect, Size, point, size};

/// The width of every node, in content pixels.
pub(super) const NODE_WIDTH: u32 = 140;

/// The height of a node's title bar, in content pixels.
pub(super) const TITLE_HEIGHT: u32 = 22;

/// The height of one row of ports, in content pixels.
pub(super) const ROW_HEIGHT: u32 = 20;

/// The space under a node's last row of ports, in content pixels.
pub(super) const BOTTOM_PAD: u32 = 4;

/// The side of a port's square, in content pixels.
pub(super) const PORT_SIZE: u32 = 9;

/// How far from a port's center, in pixels on screen, a press still takes the port, at least.
pub(super) const PORT_REACH: i32 = 6;

/// How far a wire runs straight out of a port before it turns, at least, in content pixels.
const WIRE_REACH: f32 = 30.0;

/// The length of one straight piece of a wire's curve, in pixels on screen.
const WIRE_STEP: f32 = 10.0;

/// The fewest and the most straight pieces a wire's curve is drawn with.
const WIRE_PIECES: (usize, usize) = (8, 40);

/// Returns the height of a node.
///
/// # Arguments
///
/// * `rows` - The number of ports on the side that has more.
///
/// # Returns
///
/// The height of the title bar, the rows (one at least), and the space under them, in content
/// pixels.
pub(super) fn node_height(rows: usize) -> u32 {
    TITLE_HEIGHT + rows.max(1) as u32 * ROW_HEIGHT + BOTTOM_PAD
}

/// Returns how far below a node's top edge the center of a port is.
///
/// # Arguments
///
/// * `index` - The port's place on its side, from 0 at the top.
///
/// # Returns
///
/// The distance, in content pixels.
pub(super) fn port_offset(index: usize) -> i32 {
    (TITLE_HEIGHT + index as u32 * ROW_HEIGHT + ROW_HEIGHT / 2) as i32
}

/// Returns the points of a wire's curve: a cubic Bézier curve that leaves its start to the
/// right and reaches its end from the left, as a wire from an output to an input does.
///
/// # Arguments
///
/// * `from` - Where the wire starts (an output port).
/// * `to` - Where it ends (an input port).
/// * `zoom` - The zoom factor the points are drawn at.
///
/// # Returns
///
/// The points to join with straight lines, `from` first and `to` last.
pub(super) fn wire_path(from: Point, to: Point, zoom: f32) -> Vec<Point> {
    let (x0, y0) = (from.x as f32, from.y as f32);
    let (x3, y3) = (to.x as f32, to.y as f32);
    let reach = wire_reach(from, to, zoom);
    let (x1, x2) = (x0 + reach, x3 - reach);
    let length = (x3 - x0).abs() + (y3 - y0).abs();
    let pieces = ((length / WIRE_STEP) as usize).clamp(WIRE_PIECES.0, WIRE_PIECES.1);
    let mut path = Vec::with_capacity(pieces + 1);

    path.push(from);

    for piece in 1..pieces {
        let t = piece as f32 / pieces as f32;
        let u = 1.0 - t;
        let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);

        path.push(point(
            (a * x0 + b * x1 + c * x2 + d * x3).round() as i32,
            (a * y0 + b * y0 + c * y3 + d * y3).round() as i32,
        ));
    }

    path.push(to);
    path
}

/// Returns how far a wire's curve runs out of its ports before it turns.
///
/// # Arguments
///
/// * `from` - Where the wire starts.
/// * `to` - Where it ends.
/// * `zoom` - The zoom factor.
///
/// # Returns
///
/// Half the distance across, but [`WIRE_REACH`] (zoomed) at least, in pixels.
fn wire_reach(from: Point, to: Point, zoom: f32) -> f32 {
    ((to.x - from.x).abs() as f32 / 2.0).max(WIRE_REACH * zoom)
}

/// Returns a rectangle that holds a wire's whole curve, to tell whether any of it is visible.
///
/// # Arguments
///
/// * `from` - Where the wire starts.
/// * `to` - Where it ends.
/// * `zoom` - The zoom factor.
///
/// # Returns
///
/// The rectangle around the curve's ends and the points that pull it.
pub(super) fn wire_bounds(from: Point, to: Point, zoom: f32) -> Rect {
    let reach = wire_reach(from, to, zoom).ceil() as i32;
    let left = from.x.min(to.x - reach);
    let right = to.x.max(from.x + reach);
    let top = from.y.min(to.y);
    let bottom = from.y.max(to.y);

    Rect::new(
        left,
        top,
        (right - left) as u32 + 1,
        (bottom - top) as u32 + 1,
    )
}

/// Returns where the minimap is drawn: in the lower right-hand corner of the viewport, in the
/// content's proportions.
///
/// # Arguments
///
/// * `view` - The viewport's size.
/// * `content` - The content's size.
/// * `most` - The largest size the minimap may take.
/// * `margin` - The space between the minimap and the viewport's edges.
///
/// # Returns
///
/// The minimap's rectangle in viewport coordinates, border included; `None` if the viewport is
/// too small to hold it or the content is empty.
pub(super) fn minimap_rect(view: Size, content: Size, most: Size, margin: u32) -> Option<Rect> {
    if content.w == 0 || content.h == 0 {
        return None;
    }

    let scale = (most.w as f32 / content.w as f32).min(most.h as f32 / content.h as f32);
    let map = size(
        ((content.w as f32 * scale).round() as u32).max(4),
        ((content.h as f32 * scale).round() as u32).max(4),
    );

    if view.w < 2 * (map.w + 2 * margin) || view.h < 2 * (map.h + 2 * margin) {
        return None;
    }

    Some(Rect::new(
        (view.w - map.w - margin) as i32,
        (view.h - map.h - margin) as i32,
        map.w,
        map.h,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wire_starts_and_ends_at_its_ports_and_leaves_them_sideways() {
        let (from, to) = (point(100, 40), point(300, 160));
        let path = wire_path(from, to, 1.0);

        assert_eq!(path.first(), Some(&from));
        assert_eq!(path.last(), Some(&to));
        assert!(path.len() > 8, "a curve, not a straight line");

        // Out of the output to the right, and into the input from the left, nearly level.
        let (second, before_last) = (path[1], path[path.len() - 2]);

        assert!(second.x > from.x && (second.y - from.y).abs() < second.x - from.x);
        assert!(before_last.x < to.x && (to.y - before_last.y).abs() < to.x - before_last.x);
        // A wire that runs forward never doubles back.
        assert!(path.windows(2).all(|pair| pair[0].x <= pair[1].x));
        assert!(path.windows(2).all(|pair| pair[0].y <= pair[1].y));
    }

    #[test]
    fn a_wire_that_runs_backward_loops_out_of_both_ports() {
        let (from, to) = (point(300, 40), point(100, 160));
        let path = wire_path(from, to, 1.0);
        let bounds = wire_bounds(from, to, 1.0);

        assert!(path.iter().any(|at| at.x > from.x), "out to the right");
        assert!(path.iter().any(|at| at.x < to.x), "in from the left");
        assert!(
            path.iter().all(|at| bounds.contains(at.x, at.y)),
            "the bounds hold the whole curve"
        );
    }

    #[test]
    fn a_long_wire_has_a_bounded_number_of_pieces() {
        assert_eq!(wire_path(point(0, 0), point(10, 0), 1.0).len(), 9);
        assert_eq!(wire_path(point(0, 0), point(9000, 4000), 1.0).len(), 41);
    }

    #[test]
    fn the_minimap_keeps_the_content_s_proportions_in_the_corner() {
        let map = minimap_rect(size(400, 300), size(4000, 2000), size(120, 90), 6).unwrap();

        assert_eq!(map, Rect::new(274, 234, 120, 60));
        assert_eq!(
            minimap_rect(size(400, 300), size(1000, 3000), size(120, 90), 6),
            Some(Rect::new(364, 204, 30, 90))
        );
        assert_eq!(
            minimap_rect(size(200, 300), size(4000, 2000), size(120, 90), 6),
            None,
            "a viewport under twice the minimap's width shows none"
        );
        assert_eq!(
            minimap_rect(size(400, 300), size(0, 0), size(120, 90), 6),
            None
        );
    }

    #[test]
    fn nodes_grow_by_a_row_for_each_port() {
        assert_eq!(node_height(0), 46);
        assert_eq!(node_height(1), 46);
        assert_eq!(node_height(3), 86);
        assert_eq!(port_offset(0), 32);
        assert_eq!(port_offset(2), 72);
    }
}
