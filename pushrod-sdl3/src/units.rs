// Units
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

//! Converts between Pushrod's logical pixels and `SDL3`'s window coordinates.
//!
//! What a window coordinate is depends on the platform.  On macOS and Wayland it is a logical
//! pixel: a window on a 200 % display has two physical pixels for each (its *pixel density*).  On
//! Windows and X11 it is a physical pixel, and the display's scale setting is reported apart from
//! it, for the application to apply.  A window's *unit* is the number of window coordinates to
//! one logical pixel, so the rest of the backend works in logical pixels everywhere:
//!
//! | Platform, display at 200 % | Display scale | Pixel density | Unit |
//! |---|---|---|---|
//! | macOS, Wayland | 2 | 2 | 1 |
//! | Windows, X11 | 2 | 1 | 2 |

use pushrod::geometry::{Point, Rect, Size, sanitize_scale};
use sdl3::sys::video::{
    SDL_GetWindowDisplayScale, SDL_GetWindowFromID, SDL_GetWindowPixelDensity, SDL_Window,
    SDL_WindowID,
};
use sdl3::video::Window;

/// How many window coordinates make one logical pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Unit(f32);

impl Unit {
    /// One window coordinate to one logical pixel.
    pub(crate) const ONE: Self = Self(1.0);

    /// Creates a unit.
    ///
    /// # Arguments
    ///
    /// * `unit` - Window coordinates to one logical pixel; an unusable value (zero, negative, not
    ///   finite) reads as `1.0`.
    ///
    /// # Returns
    ///
    /// The unit.
    pub(crate) fn new(unit: f32) -> Self {
        Self(sanitize_scale(unit))
    }

    /// Works out a unit from what `SDL3` reports for a window.
    ///
    /// # Arguments
    ///
    /// * `display_scale` - Physical pixels to one logical pixel (`SDL_GetWindowDisplayScale`).
    /// * `pixel_density` - Physical pixels to one window coordinate (`SDL_GetWindowPixelDensity`).
    ///
    /// # Returns
    ///
    /// The unit; `1.0` if either is zero, which is how `SDL3` reports a failure.
    fn from_scales(display_scale: f32, pixel_density: f32) -> Self {
        Self::new(display_scale / pixel_density)
    }

    /// Reads a window's unit.
    ///
    /// # Arguments
    ///
    /// * `window` - The window.
    ///
    /// # Returns
    ///
    /// The unit now; it changes when the window moves to a display with another scale.
    pub(crate) fn of(window: &Window) -> Self {
        Self::from_scales(window.display_scale(), window.pixel_density())
    }

    /// Reads a window's unit, by its `SDL3` ID.
    ///
    /// # Arguments
    ///
    /// * `id` - The `SDL3` window ID.
    ///
    /// # Returns
    ///
    /// The unit; `1.0` if there is no such window.
    pub(crate) fn of_id(id: u32) -> Self {
        // SAFETY: `SDL_GetWindowFromID` returns null for an unknown ID, which is checked; the
        // other two only read the window, on the thread that owns it.
        unsafe {
            let window: *mut SDL_Window = SDL_GetWindowFromID(SDL_WindowID(id));

            if window.is_null() {
                return Self::ONE;
            }

            Self::from_scales(
                SDL_GetWindowDisplayScale(window),
                SDL_GetWindowPixelDensity(window),
            )
        }
    }

    /// Converts a position of the mouse.
    ///
    /// # Arguments
    ///
    /// * `x`, `y` - The position in window coordinates.
    ///
    /// # Returns
    ///
    /// The logical pixel it is in.
    pub(crate) fn to_logical_point(self, x: f32, y: f32) -> Point {
        Point::new((x / self.0).floor() as i32, (y / self.0).floor() as i32)
    }

    /// Converts a window's size.
    ///
    /// # Arguments
    ///
    /// * `w`, `h` - The size in window coordinates.
    ///
    /// # Returns
    ///
    /// The nearest size in logical pixels.
    pub(crate) fn to_logical_size(self, w: u32, h: u32) -> Size {
        let side = |v: u32| (v as f32 / self.0).round() as u32;

        Size::new(side(w), side(h))
    }

    /// Converts a size to window coordinates.
    ///
    /// # Arguments
    ///
    /// * `size` - The size in logical pixels.
    ///
    /// # Returns
    ///
    /// The nearest width and height in window coordinates.
    pub(crate) fn to_window_size(self, size: Size) -> (u32, u32) {
        let side = |v: u32| (v as f32 * self.0).round() as u32;

        (side(size.w), side(size.h))
    }

    /// Converts a point to window coordinates.
    ///
    /// # Arguments
    ///
    /// * `point` - The point in logical pixels.
    ///
    /// # Returns
    ///
    /// The nearest x and y in window coordinates.
    pub(crate) fn to_window_point(self, point: Point) -> (i32, i32) {
        let along = |v: i32| (v as f32 * self.0).round() as i32;

        (along(point.x), along(point.y))
    }

    /// Converts a rectangle to window coordinates.
    ///
    /// # Arguments
    ///
    /// * `rect` - The rectangle in logical pixels.
    ///
    /// # Returns
    ///
    /// The rectangle in window coordinates.
    pub(crate) fn to_window_rect(self, rect: Rect) -> sdl3::rect::Rect {
        let (x, y) = self.to_window_point(Point::new(rect.x, rect.y));
        let (w, h) = self.to_window_size(Size::new(rect.w, rect.h));

        sdl3::rect::Rect::new(x, y, w, h)
    }

    /// Converts a rectangle of the desktop, such as a display's bounds.
    ///
    /// # Arguments
    ///
    /// * `rect` - The rectangle in window coordinates.
    ///
    /// # Returns
    ///
    /// The rectangle in logical pixels.
    pub(crate) fn to_logical_rect(self, rect: sdl3::rect::Rect) -> Rect {
        let position = self.to_logical_point(rect.x() as f32, rect.y() as f32);
        let size = self.to_logical_size(rect.width(), rect.height());

        Rect::new(position.x, position.y, size.w, size.h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unit_is_one_where_windows_are_measured_in_logical_pixels() {
        assert_eq!(Unit::from_scales(2.0, 2.0), Unit::ONE);
        assert_eq!(Unit::from_scales(1.0, 1.0), Unit::ONE);
    }

    #[test]
    fn the_unit_is_the_display_scale_where_windows_are_measured_in_physical_pixels() {
        assert_eq!(Unit::from_scales(1.5, 1.0), Unit(1.5));
    }

    #[test]
    fn a_scale_sdl_cannot_report_reads_as_one() {
        assert_eq!(Unit::from_scales(0.0, 0.0), Unit::ONE);
        assert_eq!(Unit::from_scales(1.0, 0.0), Unit::ONE);
        assert_eq!(Unit::from_scales(0.0, 1.0), Unit::ONE);
    }

    #[test]
    fn positions_fall_in_the_logical_pixel_they_are_in() {
        let unit = Unit(1.5);

        assert_eq!(unit.to_logical_point(2.9, 3.0), Point::new(1, 2));
        assert_eq!(unit.to_logical_point(-0.5, 0.0), Point::new(-1, 0));
        assert_eq!(Unit::ONE.to_logical_point(5.75, 6.0), Point::new(5, 6));
    }

    #[test]
    fn sizes_survive_the_round_trip() {
        for unit in [Unit::ONE, Unit(1.25), Unit(1.5), Unit(2.0)] {
            for w in [1, 33, 400, 1279] {
                let size = Size::new(w, w + 1);
                let (ww, wh) = unit.to_window_size(size);

                assert_eq!(unit.to_logical_size(ww, wh), size, "{unit:?}");
            }
        }
    }

    #[test]
    fn rectangles_convert_both_ways() {
        let unit = Unit(2.0);
        let window = unit.to_window_rect(Rect::new(-10, 20, 30, 40));

        assert_eq!(window, sdl3::rect::Rect::new(-20, 40, 60, 80));
        assert_eq!(unit.to_logical_rect(window), Rect::new(-10, 20, 30, 40));
    }
}
