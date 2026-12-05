// Indicator labels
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

//! The focus outline shared by the widgets drawn as an indicator (a box or a circle) followed by
//! a label: [`CheckBox`](crate::check_box::CheckBox) and
//! [`RadioButton`](crate::radio_button::RadioButton).

use pushrod::geometry::{Rect, Size};

/// How far the outline starts before the label text and ends after it, in pixels.
const LABEL_MARGIN: u32 = 3;

/// The margin around the indicator when there is no label to outline, in pixels.
const INDICATOR_MARGIN: u32 = 2;

/// How much shorter than the widget the outline around a label is, in pixels.
const ROW_INSET: u32 = 3;

/// How much taller than the font the outline around a label is at least, in pixels.
const FONT_PADDING: u32 = 4;

/// Returns where the focus outline goes: around the label text as drawn, or around the indicator
/// when no label text was drawn.
///
/// Around a label, the outline runs from 3 px before the text to 3 px after it.  It is the
/// widget's height less 3 px (but at least the font size plus 4 px), centered vertically like the
/// text.  Either outline is clipped to the widget.
///
/// # Arguments
///
/// * `size` - The widget's size.
/// * `indicator` - The box or circle, in widget coordinates.
/// * `label_x` - Where the label text starts.
/// * `label_width` - The width of the label text as drawn (after any truncation); `0` for none.
/// * `font_size` - The size of the label's font.
///
/// # Returns
///
/// The rectangle to outline, or `None` if it falls outside the widget.
pub(crate) fn focus_rect(
    size: Size,
    indicator: Rect,
    label_x: i32,
    label_width: u32,
    font_size: u16,
) -> Option<Rect> {
    let outline = if label_width == 0 {
        Rect::new(
            indicator.x - INDICATOR_MARGIN as i32,
            indicator.y - INDICATOR_MARGIN as i32,
            indicator.w + 2 * INDICATOR_MARGIN,
            indicator.h + 2 * INDICATOR_MARGIN,
        )
    } else {
        let height = size
            .h
            .saturating_sub(ROW_INSET)
            .max(u32::from(font_size) + FONT_PADDING)
            .min(size.h);

        Rect::new(
            label_x - LABEL_MARGIN as i32,
            ((size.h - height) / 2) as i32,
            label_width + 2 * LABEL_MARGIN,
            height,
        )
    };

    outline.intersection(&Rect::new(0, 0, size.w, size.h))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 14 px box in a 24 px row, as a check box places it.
    const INDICATOR: Rect = Rect {
        x: 1,
        y: 5,
        w: 14,
        h: 14,
    };

    #[test]
    fn a_label_is_outlined_three_pixels_out_on_each_side() {
        assert_eq!(
            focus_rect(Size::new(150, 24), INDICATOR, 21, 80, 14),
            Some(Rect::new(18, 1, 86, 21))
        );
    }

    #[test]
    fn a_short_row_keeps_room_for_the_font_but_never_leaves_the_widget() {
        assert_eq!(
            focus_rect(Size::new(150, 20), INDICATOR, 21, 80, 14),
            Some(Rect::new(18, 1, 86, 18))
        );
        assert_eq!(
            focus_rect(Size::new(150, 16), INDICATOR, 21, 80, 14),
            Some(Rect::new(18, 0, 86, 16))
        );
    }

    #[test]
    fn the_outline_is_clipped_to_the_widget() {
        assert_eq!(
            focus_rect(Size::new(100, 24), INDICATOR, 21, 79, 14),
            Some(Rect::new(18, 1, 82, 21))
        );
    }

    #[test]
    fn without_a_label_the_indicator_is_outlined() {
        assert_eq!(
            focus_rect(Size::new(150, 24), INDICATOR, 21, 0, 14),
            Some(Rect::new(0, 3, 17, 18))
        );
    }

    #[test]
    fn a_widget_with_no_area_has_no_outline() {
        assert_eq!(focus_rect(Size::new(0, 0), INDICATOR, 21, 0, 14), None);
    }
}
