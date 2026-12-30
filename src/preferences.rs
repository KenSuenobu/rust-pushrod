// System preferences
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

//! # System preferences
//!
//! People set display preferences in their operating system because they need them: higher
//! contrast, less motion, larger text, a dark appearance.  A backend reads them
//! ([`Backend::watch_system_preferences`](crate::backend::Backend::watch_system_preferences)) when
//! the run loop starts and delivers each change as
//! [`InputEvent::PreferencesChanged`](crate::input::InputEvent::PreferencesChanged); the engine
//! records the reading as a [`SystemPreferences`] and applies the ones the application follows:
//!
//! | Preference | Flag | What Pushrod does |
//! |---|---|---|
//! | High contrast | [`Preferences::HIGH_CONTRAST`] | Borders are [`HIGH_CONTRAST_BORDER`] pixels, every color is drawn pure black or white ([`high_contrast_color`]), and the focus outline is solid. |
//! | Reduced motion | [`Preferences::REDUCED_MOTION`] | Turns on [`Engine::set_reduced_motion`](crate::engine::Engine::set_reduced_motion): animations finish at once. |
//! | Text scale | [`Preferences::TEXT_SCALE`] | Multiplies every font size ([`scaled_font_size`]) and lays every layout out again. |
//! | Dark | [`Preferences::DARK`] | Reported only, until themes exist. |
//!
//! Every change of the reading queues
//! [`EngineEvent::PreferencesChanged`](crate::event::EngineEvent::PreferencesChanged), followed or
//! not.  An application follows all of them by default; it removes any with
//! [`Engine::follow_preferences`](crate::engine::Engine::follow_preferences).
//!
//! [`system`] reads the preferences from each platform, for backends to use.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod::preferences::{Preferences, SystemPreferences};
//!
//! let mut engine: Engine = Engine::new(size(200, 100), 30);
//!
//! // Follow everything except the text size.
//! engine.follow_preferences(Preferences::all() - Preferences::TEXT_SCALE);
//!
//! // What a backend reports when the user turns on high contrast and larger text.
//! engine.set_system_preferences(
//!     SystemPreferences::new()
//!         .with_high_contrast(true)
//!         .with_text_scale_percent(150),
//! );
//!
//! assert!(engine.high_contrast());
//! assert_eq!(engine.text_scale_percent(), 100);
//! ```

pub mod system;

use crate::appearance::StateStyle;
use crate::color::Color;
use crate::error::Error;
use crate::geometry::{Point, Rect, Size};
use crate::paint::{CachePolicy, MeshTexture, MeshVertex, Painter, TextStyle};
use bitflags::bitflags;

bitflags! {
    /// A set of system preferences: the ones an application follows
    /// ([`Engine::follow_preferences`](crate::engine::Engine::follow_preferences)), or the ones a
    /// change touched ([`EngineEvent::PreferencesChanged`](crate::event::EngineEvent::PreferencesChanged)).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct Preferences: u8 {
        /// High contrast: 2-pixel borders, pure black and white, and a solid focus outline.
        const HIGH_CONTRAST = 1;
        /// Reduced motion: animations finish at once.
        const REDUCED_MOTION = 1 << 1;
        /// Text scale: font sizes are multiplied, and forms laid out again.
        const TEXT_SCALE = 1 << 2;
        /// Dark appearance: reported only, until themes exist.
        const DARK = 1 << 3;
    }
}

impl Default for Preferences {
    /// Follows every preference.
    ///
    /// # Returns
    ///
    /// [`Preferences::all`].
    fn default() -> Self {
        Preferences::all()
    }
}

/// The text scale when the system asks for none: 100 percent.
pub const DEFAULT_TEXT_SCALE: u16 = 100;

/// The smallest text scale Pushrod applies, in percent; smaller readings are raised to it.
pub const MIN_TEXT_SCALE: u16 = 50;

/// The largest text scale Pushrod applies, in percent; larger readings are lowered to it.
pub const MAX_TEXT_SCALE: u16 = 400;

/// The border width, in pixels, of every `Widget` that does not choose its own while high
/// contrast is on.
pub const HIGH_CONTRAST_BORDER: u8 = 2;

/// The operating system's display preferences, as a backend read them.
///
/// Build one with [`SystemPreferences::new`] and the `with_` methods; the default is what a
/// system with no preferences set reports (no high contrast, full motion, 100 percent text,
/// light appearance).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct SystemPreferences {
    /// Whether high contrast is on.
    pub high_contrast: bool,
    /// Whether the user asked for less motion.
    pub reduced_motion: bool,
    /// The text size, in percent of normal: `100` is normal, `150` half again as large.  Always
    /// between [`MIN_TEXT_SCALE`] and [`MAX_TEXT_SCALE`].
    pub text_scale_percent: u16,
    /// Whether the appearance is dark.
    pub dark: bool,
}

impl Default for SystemPreferences {
    /// Returns the preferences of a system with none set.
    ///
    /// # Returns
    ///
    /// No high contrast, full motion, 100 percent text, and a light appearance.
    fn default() -> Self {
        Self {
            high_contrast: false,
            reduced_motion: false,
            text_scale_percent: DEFAULT_TEXT_SCALE,
            dark: false,
        }
    }
}

impl SystemPreferences {
    /// Creates the preferences of a system with none set; the same as
    /// [`SystemPreferences::default`].
    ///
    /// # Returns
    ///
    /// The default preferences.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets whether high contrast is on.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` for high contrast.
    ///
    /// # Returns
    ///
    /// The preferences, changed.
    #[must_use]
    pub fn with_high_contrast(mut self, on: bool) -> Self {
        self.high_contrast = on;
        self
    }

    /// Sets whether the user asked for less motion.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` for reduced motion.
    ///
    /// # Returns
    ///
    /// The preferences, changed.
    #[must_use]
    pub fn with_reduced_motion(mut self, on: bool) -> Self {
        self.reduced_motion = on;
        self
    }

    /// Sets the text size, in percent of normal.
    ///
    /// # Arguments
    ///
    /// * `percent` - The text size; kept between [`MIN_TEXT_SCALE`] and [`MAX_TEXT_SCALE`].
    ///
    /// # Returns
    ///
    /// The preferences, changed.
    #[must_use]
    pub fn with_text_scale_percent(mut self, percent: u16) -> Self {
        self.text_scale_percent = percent.clamp(MIN_TEXT_SCALE, MAX_TEXT_SCALE);
        self
    }

    /// Sets whether the appearance is dark.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` for a dark appearance.
    ///
    /// # Returns
    ///
    /// The preferences, changed.
    #[must_use]
    pub fn with_dark(mut self, on: bool) -> Self {
        self.dark = on;
        self
    }

    /// Returns the text size as a factor.
    ///
    /// # Returns
    ///
    /// `1.0` for normal text, `1.5` for 150 percent.
    pub fn text_scale(&self) -> f32 {
        f32::from(self.text_scale_percent) / 100.0
    }

    /// Lists the preferences that differ between two readings.
    ///
    /// # Arguments
    ///
    /// * `other` - The other reading.
    ///
    /// # Returns
    ///
    /// The flags of the preferences that differ; empty if the readings are the same.
    pub fn differences(&self, other: &SystemPreferences) -> Preferences {
        let mut changed = Preferences::empty();

        changed.set(
            Preferences::HIGH_CONTRAST,
            self.high_contrast != other.high_contrast,
        );
        changed.set(
            Preferences::REDUCED_MOTION,
            self.reduced_motion != other.reduced_motion,
        );
        changed.set(
            Preferences::TEXT_SCALE,
            self.text_scale_percent != other.text_scale_percent,
        );
        changed.set(Preferences::DARK, self.dark != other.dark);
        changed
    }
}

/// Returns the color high contrast draws in place of another: pure black for a dark color, pure
/// white for a light one.  The alpha is kept, so a transparent color stays transparent.
///
/// # Arguments
///
/// * `color` - The color a `Widget` asked for.
///
/// # Returns
///
/// [`Color::BLACK`] or [`Color::WHITE`], with `color`'s alpha.
///
/// # Examples
///
/// ```rust
/// use pushrod::color::Color;
/// use pushrod::preferences::high_contrast_color;
///
/// assert_eq!(high_contrast_color(Color::RGB(236, 236, 236)), Color::WHITE);
/// assert_eq!(high_contrast_color(Color::RGB(96, 96, 96)), Color::BLACK);
/// assert_eq!(high_contrast_color(Color::RGBA(200, 200, 200, 0)).a, 0);
/// ```
pub fn high_contrast_color(color: Color) -> Color {
    let level = if luma(color) >= 128 { 255 } else { 0 };

    Color::RGBA(level, level, level, color.a)
}

/// Returns the color high contrast draws text in: white only for text that is nearly white
/// already (light text on a dark fill, such as a pressed button's), black for everything else,
/// so muted gray captions and hints become black and readable.  The alpha is kept.
///
/// # Arguments
///
/// * `color` - The text color a `Widget` asked for.
///
/// # Returns
///
/// [`Color::BLACK`] or [`Color::WHITE`], with `color`'s alpha.
///
/// # Examples
///
/// ```rust
/// use pushrod::color::Color;
/// use pushrod::preferences::high_contrast_text_color;
///
/// assert_eq!(high_contrast_text_color(Color::RGB(160, 160, 160)), Color::BLACK);
/// assert_eq!(high_contrast_text_color(Color::WHITE), Color::WHITE);
/// ```
pub fn high_contrast_text_color(color: Color) -> Color {
    let level = if luma(color) >= LIGHT_TEXT { 255 } else { 0 };

    Color::RGBA(level, level, level, color.a)
}

/// The brightness at or above which high contrast draws text white.
const LIGHT_TEXT: u32 = 224;

/// Returns a color's perceived brightness (ITU-R BT.601 weights).
///
/// # Arguments
///
/// * `color` - The color.
///
/// # Returns
///
/// The brightness, 0 to 255.
fn luma(color: Color) -> u32 {
    (299 * u32::from(color.r) + 587 * u32::from(color.g) + 114 * u32::from(color.b)) / 1000
}

/// Returns a font size multiplied by a text scale.
///
/// # Arguments
///
/// * `size` - The size the `Widget` asked for, in points.
/// * `percent` - The text scale in percent; `100` leaves the size alone.
///
/// # Returns
///
/// The scaled size, rounded, and at least `1`.
///
/// # Examples
///
/// ```rust
/// use pushrod::preferences::scaled_font_size;
///
/// assert_eq!(scaled_font_size(14, 100), 14);
/// assert_eq!(scaled_font_size(14, 150), 21);
/// ```
pub fn scaled_font_size(size: u16, percent: u16) -> u16 {
    let scaled = (u32::from(size) * u32::from(percent) + 50) / 100;

    scaled.clamp(1, u32::from(u16::MAX)) as u16
}

/// Returns the style high contrast puts under a `Widget`'s own appearance: a black border
/// [`HIGH_CONTRAST_BORDER`] pixels wide.  A field the `Widget`'s appearance sets still wins.
///
/// # Returns
///
/// The fallback style.
pub fn high_contrast_style() -> StateStyle {
    StateStyle::default()
        .with_border_color(Color::BLACK)
        .with_border_width(HIGH_CONTRAST_BORDER)
}

/// How the engine adjusts painting for the preferences it applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PaintAdjust {
    /// Whether every color is drawn black or white.
    pub(crate) high_contrast: bool,
    /// The text scale, in percent.
    pub(crate) text_scale_percent: u16,
}

impl Default for PaintAdjust {
    /// Adjusts nothing.
    ///
    /// # Returns
    ///
    /// No high contrast, 100 percent text.
    fn default() -> Self {
        Self {
            high_contrast: false,
            text_scale_percent: DEFAULT_TEXT_SCALE,
        }
    }
}

impl PaintAdjust {
    /// Returns whether painting is left as it is.
    ///
    /// # Returns
    ///
    /// `true` without high contrast and at 100 percent text.
    pub(crate) fn is_identity(&self) -> bool {
        *self == PaintAdjust::default()
    }

    /// Runs a painting closure, through an [`AdjustedPainter`] when anything is adjusted.
    ///
    /// # Arguments
    ///
    /// * `p` - The backend's painter.
    /// * `paint` - Paints or measures.
    ///
    /// # Returns
    ///
    /// What `paint` returned.
    pub(crate) fn run<R>(
        self,
        p: &mut dyn Painter,
        paint: impl FnOnce(&mut dyn Painter) -> R,
    ) -> R {
        if self.is_identity() {
            paint(p)
        } else {
            paint(&mut AdjustedPainter {
                inner: p,
                adjust: self,
            })
        }
    }

    /// Returns the color to draw.
    ///
    /// # Arguments
    ///
    /// * `color` - The color asked for.
    ///
    /// # Returns
    ///
    /// Black or white under high contrast, else `color`.
    fn color(&self, color: Color) -> Color {
        if self.high_contrast {
            high_contrast_color(color)
        } else {
            color
        }
    }

    /// Returns the color to draw text in.
    ///
    /// # Arguments
    ///
    /// * `color` - The text color asked for.
    ///
    /// # Returns
    ///
    /// Under high contrast, black or white by [`high_contrast_text_color`], else `color`.
    fn text_color(&self, color: Color) -> Color {
        if self.high_contrast {
            high_contrast_text_color(color)
        } else {
            color
        }
    }

    /// Returns the text style to draw or measure with.
    ///
    /// # Arguments
    ///
    /// * `style` - The style asked for.
    ///
    /// # Returns
    ///
    /// The style with its font size scaled and, under high contrast, its color black or white.
    fn style(&self, style: &TextStyle) -> TextStyle {
        let mut adjusted = style.clone();

        adjusted.font = style
            .font
            .with_size(scaled_font_size(style.font.size(), self.text_scale_percent));
        adjusted.font_color = self.text_color(style.font_color);
        adjusted
    }
}

/// A [`Painter`] that draws through another, with every color made black or white under high
/// contrast and every font size multiplied by the text scale.
struct AdjustedPainter<'a> {
    /// The backend's painter.
    inner: &'a mut dyn Painter,
    /// What to adjust.
    adjust: PaintAdjust,
}

impl Painter for AdjustedPainter<'_> {
    /// Returns the inner painter's cache policy.
    ///
    /// # Returns
    ///
    /// The policy.
    fn cache_policy(&self) -> CachePolicy {
        self.inner.cache_policy()
    }

    /// Returns the inner painter's scale factor.
    ///
    /// # Returns
    ///
    /// The scale factor.
    fn scale_factor(&self) -> f32 {
        self.inner.scale_factor()
    }

    /// Fills the surface.
    ///
    /// # Arguments
    ///
    /// * `color` - The fill color.
    fn fill(&mut self, color: Color) {
        self.inner.fill(self.adjust.color(color));
    }

    /// Fills a rectangle.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `color` - The fill color.
    fn fill_rect(&mut self, bounds: Rect, color: Color) {
        self.inner.fill_rect(bounds, self.adjust.color(color));
    }

    /// Makes a rectangle transparent.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    fn erase_rect(&mut self, bounds: Rect) {
        self.inner.erase_rect(bounds);
    }

    /// Outlines a rectangle.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `color` - The line color.
    fn rect(&mut self, bounds: Rect, color: Color) {
        self.inner.rect(bounds, self.adjust.color(color));
    }

    /// Draws a line.
    ///
    /// # Arguments
    ///
    /// * `from` - The start.
    /// * `to` - The end.
    /// * `color` - The line color.
    fn line(&mut self, from: Point, to: Point, color: Color) {
        self.inner.line(from, to, self.adjust.color(color));
    }

    /// Draws text at the scaled size.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The text's area.
    /// * `style` - The font and alignment.
    /// * `color` - The text color.
    /// * `msg` - The text.
    ///
    /// # Returns
    ///
    /// The size of the drawn text.
    fn text(&mut self, bounds: Rect, style: &TextStyle, color: Color, msg: &str) -> Size {
        let style = self.adjust.style(style);

        self.inner
            .text(bounds, &style, self.adjust.text_color(color), msg)
    }

    /// Measures a line at the scaled size.
    ///
    /// # Arguments
    ///
    /// * `style` - The font.
    ///
    /// # Returns
    ///
    /// The line height in pixels.
    fn line_height(&mut self, style: &TextStyle) -> u32 {
        let style = self.adjust.style(style);

        self.inner.line_height(&style)
    }

    /// Measures text at the scaled size.
    ///
    /// # Arguments
    ///
    /// * `style` - The font.
    /// * `msg` - The text.
    ///
    /// # Returns
    ///
    /// The width in pixels.
    fn text_width(&mut self, style: &TextStyle, msg: &str) -> u32 {
        let style = self.adjust.style(style);

        self.inner.text_width(&style, msg)
    }

    /// Asks the inner painter whether the scaled font has a glyph.
    ///
    /// # Arguments
    ///
    /// * `style` - The font.
    /// * `c` - The character.
    ///
    /// # Returns
    ///
    /// `true` if the font can draw `c`.
    fn has_glyph(&mut self, style: &TextStyle, c: char) -> bool {
        let style = self.adjust.style(style);

        self.inner.has_glyph(&style, c)
    }

    /// Draws an image, unchanged.
    ///
    /// # Arguments
    ///
    /// * `path` - The image.
    /// * `bounds` - Where to draw it.
    ///
    /// # Returns
    ///
    /// `Ok(())` once drawn.
    ///
    /// # Errors
    ///
    /// Returns the inner painter's error.
    fn image(&mut self, path: &str, bounds: Rect) -> Result<(), Error> {
        self.inner.image(path, bounds)
    }

    /// Measures an image.
    ///
    /// # Arguments
    ///
    /// * `path` - The image.
    ///
    /// # Returns
    ///
    /// The image's size.
    ///
    /// # Errors
    ///
    /// Returns the inner painter's error.
    fn image_size(&mut self, path: &str) -> Result<Size, Error> {
        self.inner.image_size(path)
    }

    /// Draws part of an image, unchanged.
    ///
    /// # Arguments
    ///
    /// * `path` - The image.
    /// * `source` - The part of the image, or `None` for all of it.
    /// * `bounds` - Where to draw it.
    ///
    /// # Returns
    ///
    /// `Ok(())` once drawn.
    ///
    /// # Errors
    ///
    /// Returns the inner painter's error.
    fn image_part(&mut self, path: &str, source: Option<Rect>, bounds: Rect) -> Result<(), Error> {
        self.inner.image_part(path, source, bounds)
    }

    /// Draws an image with its colors inverted, unchanged otherwise.
    ///
    /// # Arguments
    ///
    /// * `path` - The image.
    /// * `bounds` - Where to draw it.
    ///
    /// # Returns
    ///
    /// `Ok(())` once drawn.
    ///
    /// # Errors
    ///
    /// Returns the inner painter's error.
    fn image_inverted(&mut self, path: &str, bounds: Rect) -> Result<(), Error> {
        self.inner.image_inverted(path, bounds)
    }

    /// Fills a rectangle with a checkerboard of two colors.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `first` - The first color.
    /// * `second` - The second color.
    fn dither(&mut self, bounds: Rect, first: Color, second: Color) {
        self.inner
            .dither(bounds, self.adjust.color(first), self.adjust.color(second));
    }

    /// Draws every other pixel of a rectangle in a color.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `color` - The color.
    fn dither_overlay(&mut self, bounds: Rect, color: Color) {
        self.inner.dither_overlay(bounds, self.adjust.color(color));
    }

    /// Washes a rectangle out with a color.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `color` - The color.
    fn wash(&mut self, bounds: Rect, color: Color) {
        self.inner.wash(bounds, self.adjust.color(color));
    }

    /// Limits drawing to a rectangle.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle, or `None` to draw anywhere.
    fn clip(&mut self, bounds: Option<Rect>) {
        self.inner.clip(bounds);
    }

    /// Returns the inner painter's native target.  What is drawn through it is not adjusted.
    ///
    /// # Returns
    ///
    /// The target, or `None`.
    fn native_target(&mut self) -> Option<&mut dyn std::any::Any> {
        self.inner.native_target()
    }

    /// Draws a mesh as it is: like an image, it is another library's picture, so high contrast
    /// leaves its colors alone.
    ///
    /// # Arguments
    ///
    /// * `vertices` - The corners.
    /// * `indices` - Three per triangle.
    /// * `texture` - The texture, or `None`.
    ///
    /// # Returns
    ///
    /// `Ok(())` once drawn.
    ///
    /// # Errors
    ///
    /// Returns the inner painter's error.
    fn draw_mesh(
        &mut self,
        vertices: &[MeshVertex],
        indices: &[u32],
        texture: Option<MeshTexture>,
    ) -> Result<(), Error> {
        self.inner.draw_mesh(vertices, indices, texture)
    }

    /// Creates a mesh texture with the inner painter.
    ///
    /// # Arguments
    ///
    /// * `size` - Its size.
    /// * `rgba` - Its pixels.
    ///
    /// # Returns
    ///
    /// The texture.
    ///
    /// # Errors
    ///
    /// Returns the inner painter's error.
    fn create_mesh_texture(&mut self, size: Size, rgba: &[u8]) -> Result<MeshTexture, Error> {
        self.inner.create_mesh_texture(size, rgba)
    }

    /// Replaces part of a mesh texture with the inner painter.
    ///
    /// # Arguments
    ///
    /// * `texture` - The texture.
    /// * `area` - The part to replace, in texels.
    /// * `rgba` - The new pixels.
    ///
    /// # Returns
    ///
    /// `Ok(())` once replaced.
    ///
    /// # Errors
    ///
    /// Returns the inner painter's error.
    fn update_mesh_texture(
        &mut self,
        texture: MeshTexture,
        area: Rect,
        rgba: &[u8],
    ) -> Result<(), Error> {
        self.inner.update_mesh_texture(texture, area, rgba)
    }

    /// Frees a mesh texture with the inner painter.
    ///
    /// # Arguments
    ///
    /// * `texture` - The texture.
    fn free_mesh_texture(&mut self, texture: MeshTexture) {
        self.inner.free_mesh_texture(texture);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::headless::{PaintCall, RecordingPainter};
    use crate::font::Font;
    use crate::paint::TextJustify;

    fn style(size: u16) -> TextStyle {
        TextStyle::new(
            Font::default().with_size(size),
            Color::RGB(90, 90, 90),
            TextJustify::Left,
        )
    }

    #[test]
    fn default_preferences_follow_everything() {
        assert_eq!(Preferences::default(), Preferences::all());
    }

    #[test]
    fn default_reading_has_nothing_set() {
        let prefs = SystemPreferences::new();

        assert!(!prefs.high_contrast);
        assert!(!prefs.reduced_motion);
        assert!(!prefs.dark);
        assert_eq!(prefs.text_scale_percent, 100);
        assert_eq!(prefs.text_scale(), 1.0);
    }

    #[test]
    fn text_scale_is_clamped() {
        assert_eq!(
            SystemPreferences::new()
                .with_text_scale_percent(5)
                .text_scale_percent,
            MIN_TEXT_SCALE
        );
        assert_eq!(
            SystemPreferences::new()
                .with_text_scale_percent(9000)
                .text_scale_percent,
            MAX_TEXT_SCALE
        );
    }

    #[test]
    fn differences_name_each_changed_preference() {
        let a = SystemPreferences::new();
        let b = a.with_high_contrast(true).with_dark(true);

        assert_eq!(a.differences(&a), Preferences::empty());
        assert_eq!(
            a.differences(&b),
            Preferences::HIGH_CONTRAST | Preferences::DARK
        );
        assert_eq!(
            a.differences(&a.with_reduced_motion(true).with_text_scale_percent(125)),
            Preferences::REDUCED_MOTION | Preferences::TEXT_SCALE
        );
    }

    #[test]
    fn high_contrast_colors_are_black_or_white_and_keep_alpha() {
        assert_eq!(high_contrast_color(Color::WHITE), Color::WHITE);
        assert_eq!(high_contrast_color(Color::BLACK), Color::BLACK);
        assert_eq!(high_contrast_color(Color::GRAY), Color::WHITE);
        assert_eq!(high_contrast_color(Color::BLUE), Color::BLACK);
        assert_eq!(high_contrast_color(Color::YELLOW), Color::WHITE);
        assert_eq!(
            high_contrast_color(Color::RGBA(10, 10, 10, 40)),
            Color::RGBA(0, 0, 0, 40)
        );
    }

    #[test]
    fn high_contrast_text_is_black_unless_nearly_white() {
        assert_eq!(
            high_contrast_text_color(Color::RGB(180, 180, 180)),
            Color::BLACK
        );
        assert_eq!(
            high_contrast_text_color(Color::RGB(240, 240, 240)),
            Color::WHITE
        );
        assert_eq!(
            high_contrast_text_color(Color::RGBA(255, 255, 255, 9)),
            Color::RGBA(255, 255, 255, 9)
        );
    }

    #[test]
    fn scaled_font_sizes_round_and_never_reach_zero() {
        assert_eq!(scaled_font_size(14, 125), 18);
        assert_eq!(scaled_font_size(14, 200), 28);
        assert_eq!(scaled_font_size(0, 200), 1);
        assert_eq!(scaled_font_size(u16::MAX, 400), u16::MAX);
    }

    #[test]
    fn high_contrast_style_is_a_two_pixel_black_border() {
        let style = high_contrast_style();

        assert_eq!(style.border_width, Some(HIGH_CONTRAST_BORDER));
        assert_eq!(style.border_color, Some(Color::BLACK));
        assert_eq!(style.background, None);
    }

    #[test]
    fn identity_adjustment_paints_directly() {
        let mut p = RecordingPainter::default();

        PaintAdjust::default().run(&mut p, |p| p.fill(Color::GRAY));

        assert_eq!(p.calls, vec![PaintCall::Fill(Color::GRAY)]);
    }

    #[test]
    fn high_contrast_maps_every_drawn_color() {
        let mut p = RecordingPainter::default();
        let adjust = PaintAdjust {
            high_contrast: true,
            text_scale_percent: 100,
        };

        adjust.run(&mut p, |p| {
            p.fill(Color::RGB(236, 236, 236));
            p.fill_rect(Rect::new(0, 0, 4, 4), Color::RGB(40, 40, 40));
            p.rect(Rect::new(0, 0, 4, 4), Color::GRAY);
            p.dither(
                Rect::new(0, 0, 2, 2),
                Color::RGB(200, 200, 200),
                Color::BLUE,
            );
            p.text(
                Rect::new(0, 0, 50, 20),
                &style(14),
                Color::RGB(90, 90, 90),
                "Hi",
            );
        });

        assert_eq!(
            p.calls,
            vec![
                PaintCall::Fill(Color::WHITE),
                PaintCall::FillRect(Rect::new(0, 0, 4, 4), Color::BLACK),
                PaintCall::Rect(Rect::new(0, 0, 4, 4), Color::WHITE),
                PaintCall::Dither(Rect::new(0, 0, 2, 2), Color::WHITE, Color::BLACK),
                PaintCall::Text(Rect::new(0, 0, 50, 20), "Hi".to_string(), Color::BLACK),
            ]
        );
    }

    #[test]
    fn high_contrast_draws_meshes_and_their_textures_as_they_are() {
        let mut p = RecordingPainter::default();
        let adjust = PaintAdjust {
            high_contrast: true,
            text_scale_percent: 100,
        };
        let corner = MeshVertex::new(
            crate::geometry::vector(1.0, 2.0),
            Color::RGB(90, 90, 90),
            crate::geometry::vector(0.0, 0.0),
        );

        adjust.run(&mut p, |p| {
            let texture = p
                .create_mesh_texture(Size::new(1, 1), &[1, 2, 3, 4])
                .unwrap();

            p.update_mesh_texture(texture, Rect::new(0, 0, 1, 1), &[5, 6, 7, 8])
                .unwrap();
            p.draw_mesh(&[corner; 3], &[0, 1, 2], Some(texture))
                .unwrap();
            p.free_mesh_texture(texture);
        });

        let texture = MeshTexture::from_id(1);

        assert_eq!(
            p.calls,
            vec![
                PaintCall::CreateMeshTexture(texture, Size::new(1, 1)),
                PaintCall::UpdateMeshTexture(texture, Rect::new(0, 0, 1, 1)),
                PaintCall::Mesh(3, 3, Some(texture)),
                PaintCall::FreeMeshTexture(texture),
            ]
        );
    }

    #[test]
    fn text_scale_multiplies_measured_and_drawn_text() {
        let mut p = RecordingPainter::default();
        let adjust = PaintAdjust {
            high_contrast: false,
            text_scale_percent: 200,
        };

        let (height, width) = adjust.run(&mut p, |p| {
            (p.line_height(&style(14)), p.text_width(&style(14), "abcd"))
        });

        // The recording painter's line is the font size, and each character half of it.
        assert_eq!(height, 28);
        assert_eq!(width, 4 * 14);
    }
}
