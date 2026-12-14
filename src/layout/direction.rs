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

//! # Layout direction
//!
//! Arabic, Hebrew, and other right-to-left languages read a window from right to left: labels
//! sit to the right of their fields, rows start at the right, the vertical scroll bar is on the
//! left, menus open leftward, and dialog buttons are in reverse order.  A [`LayoutDirection`]
//! says which way a window, or part of one, reads.
//!
//! * The engine has a direction, [`LayoutDirection::FromLocale`] by default: right to left for
//!   a right-to-left locale ([`Locale::is_rtl`]), left to right otherwise.  Set it with
//!   [`Engine::set_layout_direction`](crate::engine::Engine::set_layout_direction).
//! * Any `Widget` can override it for itself and its descendants with
//!   [`Widget::set_layout_direction`](crate::widget::Widget::set_layout_direction), or
//!   [`WidgetCache::set_widget_direction`](crate::cache::WidgetCache::set_widget_direction) once
//!   it is in the tree.  A `Widget` without an override follows its parent.
//! * [`Widget::set_no_mirror`](crate::widget::Widget::set_no_mirror) keeps a `Widget` and its
//!   descendants left to right in a right-to-left window: media controls, a clock, a number
//!   pad.
//!
//! The cache resolves each `Widget`'s direction ([`Widget::is_rtl`](crate::widget::Widget::is_rtl))
//! and mirrors in one place: every [`Layout`](super::Layout)'s rectangles are flipped
//! horizontally inside a right-to-left container ([`mirror`]), so a [`Row`](super::Row)'s first
//! child is at the right and a [`FormLayout`](super::FormLayout)'s labels are on the right.
//! [`Align::Start`](super::Align::Start) (also named [`Align::Leading`](super::Align::Leading))
//! is the leading edge, and text justified
//! [`TextJustify::Leading`](crate::paint::TextJustify::Leading) starts at the right.  Images and
//! the digits of numbers are never flipped.
//!
//! ```
//! use pushrod::layout::LayoutDirection;
//! use pushrod::locale::Locale;
//!
//! let arabic = Locale::new("ar-EG").unwrap();
//! let english = Locale::new("en-US").unwrap();
//!
//! assert!(LayoutDirection::FromLocale.is_rtl(&arabic));
//! assert!(!LayoutDirection::FromLocale.is_rtl(&english));
//! assert!(LayoutDirection::Rtl.is_rtl(&english));
//! ```

use crate::geometry::Rect;
use crate::locale::Locale;

/// Which way a window, or a part of one, reads.  See the [module documentation](self).
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq, Hash)]
pub enum LayoutDirection {
    /// Left to right, whatever the locale.
    Ltr,
    /// Right to left, whatever the locale: rows, forms, scroll bars, menus, and dialog buttons
    /// are mirrored.
    Rtl,
    /// Right to left when the user interface's locale is written right to left (Arabic, Hebrew,
    /// and others; see [`Locale::is_rtl`]), left to right otherwise.
    #[default]
    FromLocale,
}

impl LayoutDirection {
    /// Decides whether this direction is right to left.
    ///
    /// # Arguments
    ///
    /// * `locale` - The locale [`LayoutDirection::FromLocale`] follows.
    ///
    /// # Returns
    ///
    /// `true` for [`LayoutDirection::Rtl`], and for [`LayoutDirection::FromLocale`] with a
    /// right-to-left locale.
    pub fn is_rtl(self, locale: &Locale) -> bool {
        match self {
            LayoutDirection::Ltr => false,
            LayoutDirection::Rtl => true,
            LayoutDirection::FromLocale => locale.is_rtl(),
        }
    }
}

/// Flips a rectangle horizontally inside an area that starts at `x = 0`, as a right-to-left
/// container mirrors what its layout placed: the distance from the left edge becomes the
/// distance from the right edge.  The size and the vertical position are kept.
///
/// # Arguments
///
/// * `rect` - The rectangle, relative to the area.
/// * `width` - The width of the area.
///
/// # Returns
///
/// The mirrored rectangle.
///
/// # Examples
///
/// ```
/// use pushrod::geometry::Rect;
/// use pushrod::layout::direction::mirror;
///
/// assert_eq!(mirror(Rect::new(10, 5, 30, 20), 100), Rect::new(60, 5, 30, 20));
/// ```
pub fn mirror(rect: Rect, width: u32) -> Rect {
    let x = i64::from(width) - i64::from(rect.x) - i64::from(rect.w);
    let x = x.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;

    Rect::new(x, rect.y, rect.w, rect.h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_locale_follows_the_locale() {
        let hebrew = Locale::new("he-IL").unwrap();
        let german = Locale::new("de-DE").unwrap();

        assert!(LayoutDirection::FromLocale.is_rtl(&hebrew));
        assert!(!LayoutDirection::FromLocale.is_rtl(&german));
        assert!(!LayoutDirection::Ltr.is_rtl(&hebrew));
        assert!(LayoutDirection::Rtl.is_rtl(&german));
        assert_eq!(LayoutDirection::default(), LayoutDirection::FromLocale);
    }

    #[test]
    fn mirroring_twice_gives_the_rectangle_back() {
        let rect = Rect::new(-4, 7, 25, 3);

        assert_eq!(
            mirror(Rect::new(0, 0, 10, 10), 100),
            Rect::new(90, 0, 10, 10)
        );
        assert_eq!(mirror(mirror(rect, 80), 80), rect);
    }
}
