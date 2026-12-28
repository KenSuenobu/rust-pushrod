// Dock Layout: geometry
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

//! Where everything in a dock layout goes: the five areas, the dividers between them, the tabs
//! of a group, the drop guides, and the preview of a drop.  Nothing here draws or keeps state.

use pushrod::geometry::{Rect, Size};

use super::DockArea;

/// The space between the layout's edge and the areas, in pixels.
pub(super) const MARGIN: u32 = 6;

/// The space between two areas, which is the divider the user drags, in pixels.
pub(super) const GAP: u32 = 6;

/// The height of a group's strip of tabs, and of a floating pane's title bar, in pixels.
pub(super) const STRIP: u32 = 21;

/// The smallest width or height an area is given, in pixels.
pub(super) const MIN_EXTENT: u32 = 40;

/// The width and height of a drop guide, in pixels.
pub(super) const GUIDE: u32 = 22;

/// The distance from one drop guide to the next, in pixels.
const GUIDE_PITCH: i32 = 28;

/// The narrowest a tab is squeezed, in pixels.
const MIN_TAB: u32 = 24;

/// Shares a length between two optional side areas, keeping [`MIN_EXTENT`] between them.
///
/// # Arguments
///
/// * `total` - The length to share.
/// * `first` - The size asked for by the area at the start, if it is there.
/// * `second` - The size asked for by the area at the end, if it is there.
///
/// # Returns
///
/// The two sizes; 0 for an area that is not there or has no room.
fn fit(total: u32, first: Option<u32>, second: Option<u32>) -> [u32; 2] {
    let gaps = GAP * (u32::from(first.is_some()) + u32::from(second.is_some()));
    let room = total.saturating_sub(gaps.saturating_add(MIN_EXTENT));
    let first = first.map_or(0, |v| v.max(MIN_EXTENT));
    let second = second.map_or(0, |v| v.max(MIN_EXTENT));
    let wanted = first.saturating_add(second);

    if wanted <= room {
        return [first, second];
    }

    let scaled = (u64::from(first) * u64::from(room) / u64::from(wanted)) as u32;

    [scaled, if second == 0 { 0 } else { room - scaled }]
}

/// Lays the five areas out: left and right take the whole height, top and bottom lie between
/// them, and the center takes what is left.
///
/// # Arguments
///
/// * `bounds` - The layout's size.
/// * `present` - Which areas are shown, by [`DockArea::index`]; the center always is.
/// * `extent` - The width of left and right and the height of top and bottom, as asked for.
///
/// # Returns
///
/// Each area's rectangle, relative to the layout, by [`DockArea::index`]; `None` for an area
/// that is not shown or has no room.
pub(super) fn areas(bounds: Size, present: [bool; 5], extent: [u32; 4]) -> [Option<Rect>; 5] {
    let w = bounds.w.saturating_sub(2 * MARGIN);
    let h = bounds.h.saturating_sub(2 * MARGIN);

    if w < MIN_EXTENT || h < MIN_EXTENT {
        return [None; 5];
    }

    let side = |area: usize| present[area].then_some(extent[area]);
    let [l, r] = fit(w, side(0), side(1));
    let [t, b] = fit(h, side(2), side(3));
    let lead = |size: u32| if size > 0 { size + GAP } else { 0 };
    let (x0, y0) = (MARGIN as i32, MARGIN as i32);
    let mid_x = x0 + lead(l) as i32;
    let mid_w = w - lead(l) - lead(r);
    let center_y = y0 + lead(t) as i32;
    let center_h = h - lead(t) - lead(b);

    [
        (l > 0).then(|| Rect::new(x0, y0, l, h)),
        (r > 0).then(|| Rect::new(x0 + (w - r) as i32, y0, r, h)),
        (t > 0).then(|| Rect::new(mid_x, y0, mid_w, t)),
        (b > 0).then(|| Rect::new(mid_x, y0 + (h - b) as i32, mid_w, b)),
        Some(Rect::new(mid_x, center_y, mid_w, center_h)),
    ]
}

/// Returns the dividers: the gap between each side area and the middle of the layout.
///
/// # Arguments
///
/// * `areas` - The areas, from [`areas`].
///
/// # Returns
///
/// Each side area's divider, by [`DockArea::index`]; `None` for an area that is not shown.
pub(super) fn dividers(areas: &[Option<Rect>; 5]) -> [Option<Rect>; 4] {
    [
        areas[0].map(|a| Rect::new(a.x + a.w as i32, a.y, GAP, a.h)),
        areas[1].map(|a| Rect::new(a.x - GAP as i32, a.y, GAP, a.h)),
        areas[2].map(|a| Rect::new(a.x, a.y + a.h as i32, a.w, GAP)),
        areas[3].map(|a| Rect::new(a.x, a.y - GAP as i32, a.w, GAP)),
    ]
}

/// Returns where a group's content goes: under the strip, inside the border.
///
/// # Arguments
///
/// * `group` - The group's rectangle.
///
/// # Returns
///
/// The rectangle, or `None` when the group is too small to show any content.
pub(super) fn body(group: Rect) -> Option<Rect> {
    (group.w > 2 && group.h > STRIP + 1).then(|| {
        Rect::new(
            group.x + 1,
            group.y + STRIP as i32,
            group.w - 2,
            group.h - STRIP - 1,
        )
    })
}

/// Lays a group's tabs out from its upper left-hand corner; neighbors share their one-pixel
/// border.  Tabs too wide for the group are all narrowed by the same share.
///
/// # Arguments
///
/// * `group` - The group's rectangle.
/// * `widths` - The width each tab wants.
///
/// # Returns
///
/// Each tab's rectangle, in order.
pub(super) fn tabs(group: Rect, widths: &[u32]) -> Vec<Rect> {
    let wanted = widths
        .iter()
        .fold(0u32, |sum, w| sum.saturating_add(*w))
        .saturating_sub(widths.len().saturating_sub(1) as u32);
    let right = group.x + group.w as i32;
    let mut x = group.x;

    widths
        .iter()
        .map(|&width| {
            let width = if wanted > group.w {
                ((u64::from(width) * u64::from(group.w) / u64::from(wanted)) as u32).max(MIN_TAB)
            } else {
                width
            };
            let shown = width.min((right - x).max(0) as u32);
            let rect = Rect::new(x, group.y, shown, STRIP.min(group.h));

            x += width as i32 - 1;
            rect
        })
        .collect()
}

/// Returns the five drop guides: a cross of squares in the middle of the center area.
///
/// # Arguments
///
/// * `center` - The center area's rectangle.
///
/// # Returns
///
/// Each guide's rectangle, by the [`DockArea::index`] of the area it drops into.
pub(super) fn guides(center: Rect) -> [Rect; 5] {
    let cx = center.x + center.w as i32 / 2;
    let cy = center.y + center.h as i32 / 2;
    let half = GUIDE as i32 / 2;
    let cell = |dx: i32, dy: i32| {
        Rect::new(
            cx - half + dx * GUIDE_PITCH,
            cy - half + dy * GUIDE_PITCH,
            GUIDE,
            GUIDE,
        )
    };

    [cell(-1, 0), cell(1, 0), cell(0, -1), cell(0, 1), cell(0, 0)]
}

/// Returns the preview of a drop: the part of the center area, under its strip, that the guide
/// stands for.  A side takes two fifths of it; the center takes all of it.
///
/// # Arguments
///
/// * `center` - The center area's rectangle.
/// * `area` - The area the pane would be dropped into.
///
/// # Returns
///
/// The rectangle to dither.
pub(super) fn preview(center: Rect, area: DockArea) -> Rect {
    let strip = STRIP.min(center.h);
    let whole = Rect::new(
        center.x,
        center.y + strip as i32,
        center.w,
        center.h - strip,
    );
    let (w, h) = (whole.w * 2 / 5, whole.h * 2 / 5);

    match area {
        DockArea::Left => Rect::new(whole.x, whole.y, w, whole.h),
        DockArea::Right => Rect::new(whole.x + (whole.w - w) as i32, whole.y, w, whole.h),
        DockArea::Top => Rect::new(whole.x, whole.y, whole.w, h),
        DockArea::Bottom => Rect::new(whole.x, whole.y + (whole.h - h) as i32, whole.w, h),
        DockArea::Center => whole,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pushrod::geometry::size;

    #[test]
    fn the_mockup_layout_has_a_left_a_center_and_a_bottom_area() {
        let rects = areas(
            size(460, 260),
            [true, false, false, true, true],
            [130, 130, 72, 72],
        );

        assert_eq!(rects[0], Some(Rect::new(6, 6, 130, 248)));
        assert_eq!(rects[1], None);
        assert_eq!(rects[2], None);
        assert_eq!(rects[3], Some(Rect::new(142, 182, 312, 72)));
        assert_eq!(rects[4], Some(Rect::new(142, 6, 312, 170)));
    }

    #[test]
    fn every_area_shown_leaves_gaps_for_the_dividers() {
        let rects = areas(size(460, 260), [true; 5], [100, 80, 50, 60]);

        assert_eq!(rects[1], Some(Rect::new(374, 6, 80, 248)));
        assert_eq!(rects[2], Some(Rect::new(112, 6, 256, 50)));
        assert_eq!(rects[4], Some(Rect::new(112, 62, 256, 126)));
        assert_eq!(
            dividers(&rects),
            [
                Some(Rect::new(106, 6, 6, 248)),
                Some(Rect::new(368, 6, 6, 248)),
                Some(Rect::new(112, 56, 256, 6)),
                Some(Rect::new(112, 188, 256, 6)),
            ]
        );
    }

    #[test]
    fn sides_that_ask_for_too_much_leave_the_center_its_minimum() {
        let rects = areas(
            size(212, 200),
            [true, true, false, false, true],
            [300, 100, 0, 0],
        );
        let center = rects[4].unwrap();

        assert_eq!(center.w, MIN_EXTENT);
        assert_eq!(rects[0].unwrap().w, 111);
        assert_eq!(rects[1].unwrap().w, 37);
        assert_eq!(areas(size(30, 200), [true; 5], [50; 4]), [None; 5]);
    }

    #[test]
    fn tabs_share_borders_and_narrow_when_they_do_not_fit() {
        let group = Rect::new(10, 20, 200, 100);

        assert_eq!(
            tabs(group, &[64, 70]),
            vec![Rect::new(10, 20, 64, STRIP), Rect::new(73, 20, 70, STRIP)]
        );

        let narrow = tabs(group, &[150, 152]);

        assert_eq!(narrow[0].w, 99);
        assert_eq!(narrow[1], Rect::new(108, 20, 100, STRIP));
    }

    #[test]
    fn guides_form_a_cross_and_previews_cover_their_side() {
        let center = Rect::new(100, 0, 300, 221);
        let cross = guides(center);

        assert_eq!(cross[4], Rect::new(239, 99, 22, 22));
        assert_eq!(cross[0], Rect::new(211, 99, 22, 22));
        assert_eq!(cross[3], Rect::new(239, 127, 22, 22));
        assert_eq!(
            preview(center, DockArea::Right),
            Rect::new(280, 21, 120, 200)
        );
        assert_eq!(preview(center, DockArea::Top), Rect::new(100, 21, 300, 80));
        assert_eq!(
            preview(center, DockArea::Center),
            Rect::new(100, 21, 300, 200)
        );
        assert_eq!(body(center), Some(Rect::new(101, 21, 298, 199)));
    }
}
