// Paint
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

//! # Paint
//!
//! The backend-neutral drawing API.  A [`Widget`] draws by calling the
//! [`Painter`] it is handed, never an `SDL2` type, so widgets (and widget libraries) work with any
//! backend.  Reusable building blocks compose a `Widget`'s `paint`, all drawing into the `Widget`'s
//! own surface:
//!
//! ```text
//!   RootWidget   = fill
//!   Panel   = fill
//!   Frame    = fill + border
//!   Text   = fill + text
//!   Button = fill + text + border   (+ pressed state)
//! ```
//!
//! The `pushrod-sdl2` crate's `Sdl2Painter` is the default backend: each `Widget` paints
//! into its own GPU texture only when invalidated, and frames are blits of cached textures.  A
//! backend declares its [`CachePolicy`].  The [`RecordingPainter`](crate::backend::headless::RecordingPainter)
//! records calls for unit tests, without a window.

use crate::color::Color;
use crate::error::Error;
use crate::font::Font;
use crate::geometry::{Point, Rect, Size, Vector};
use crate::widget::{VisualState, Widget};
use std::any::Any;
use unicode_segmentation::UnicodeSegmentation;

/// Horizontal alignment of text within its bounds.
///
/// The ends are logical: the leading edge is the left in a left-to-right `Widget` and the right
/// in a right-to-left one (see [`LayoutDirection`](crate::layout::LayoutDirection)), so a label
/// justified [`TextJustify::Leading`] starts at the right in Arabic or Hebrew.  The older names
/// [`TextJustify::Left`] and [`TextJustify::Right`] mean the same as `Leading` and `Trailing`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextJustify {
    /// Aligned to the leading edge: the left, or the right in a right-to-left `Widget`.
    Leading,
    /// Centered horizontally.
    Center,
    /// Aligned to the trailing edge: the right, or the left in a right-to-left `Widget`.
    Trailing,
}

#[allow(non_upper_case_globals)]
impl TextJustify {
    /// Another name for [`TextJustify::Leading`]: the left edge, or the right edge in a
    /// right-to-left `Widget`.
    pub const Left: TextJustify = TextJustify::Leading;

    /// Another name for [`TextJustify::Trailing`]: the right edge, or the left edge in a
    /// right-to-left `Widget`.
    pub const Right: TextJustify = TextJustify::Trailing;
}

thread_local! {
    /// Whether the `Widget` being painted on this thread is right to left; see [`painting_rtl`].
    static PAINTING_RTL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Returns whether the `Widget` being painted is right to left.  The cache sets it around each
/// [`Widget::paint`] call from [`Widget::is_rtl`], so [`align_text`] puts
/// [`TextJustify::Leading`] text at the right; it is `false` outside painting.
///
/// # Returns
///
/// `true` while a right-to-left `Widget` paints.
pub fn painting_rtl() -> bool {
    PAINTING_RTL.with(|rtl| rtl.get())
}

/// Runs a closure with the painting direction set, then restores the one before.  The cache
/// calls it around each `Widget`'s painting; a test that paints a `Widget` by hand calls it to
/// paint right to left.
///
/// # Arguments
///
/// * `rtl` - Whether the `Widget` being painted is right to left.
/// * `paint` - What to run.
///
/// # Returns
///
/// What `paint` returned.
///
/// # Examples
///
/// ```
/// use pushrod::paint::{painting_rtl, with_painting_direction};
///
/// assert!(!painting_rtl());
/// assert!(with_painting_direction(true, painting_rtl));
/// assert!(!painting_rtl());
/// ```
pub fn with_painting_direction<R>(rtl: bool, paint: impl FnOnce() -> R) -> R {
    let before = PAINTING_RTL.with(|cell| cell.replace(rtl));
    let result = paint();

    PAINTING_RTL.with(|cell| cell.set(before));

    result
}

/// What [`text`] does with text that is wider than its rectangle.
///
/// The text is shortened on a grapheme boundary (never inside a character) and an ellipsis (`…`),
/// measured in the same font, marks the cut.  Truncation applies to single-line text; text that
/// contains a newline is left alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Truncate {
    /// Don't shorten the text; it is clipped (or wrapped) as before.
    None,
    /// Keep the start and cut the end: `Quarterly rep…`.
    #[default]
    End,
    /// Keep the end and cut the start: `…report.txt`.
    Start,
    /// Keep both ends and cut the middle: `Quart….txt`, for paths and file names.
    Middle,
}

/// How [`paragraph`] breaks text into lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Wrap {
    /// One line; [`text`] draws it (see [`Truncate`]).
    #[default]
    None,
    /// Break at spaces; a word wider than the width is broken between graphemes.
    Word,
    /// Break between any two graphemes, as late as possible.
    Anywhere,
}

/// The ellipsis drawn where text is cut.
pub const ELLIPSIS: &str = "\u{2026}";

/// The result of [`text`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TextDrawn {
    /// The size of the text drawn; `0` by `0` if nothing was drawn.
    pub size: Size,
    /// Whether the text was shortened to fit (see [`Truncate`]), so a tooltip can show it in full.
    pub truncated: bool,
}

/// How a backend keeps painted `Widget`s between frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum CachePolicy {
    /// Each `Widget` paints into its own cached surface (a GPU texture) when invalidated, and frames
    /// are blits of those surfaces.  Used by GPU backends such as `SDL2`.
    #[default]
    TextureCache,

    /// Invalidated `Widget`s are painted straight to the screen with clipping, with no per-widget
    /// surface.  For memory-poor systems.  Declared by backends that need it; the `SDL2` backend
    /// never uses it.
    DirectDraw,
}

/// The font and alignment used to draw text with [`text`].
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    /// The font: a registered family, size, and style (see [`crate::font`]).
    pub font: Font,

    /// Text color.
    pub font_color: Color,

    /// Horizontal justification.
    pub justification: TextJustify,
}

impl TextStyle {
    /// Creates a `TextStyle`.
    ///
    /// # Arguments
    ///
    /// * `font` - The font handle.
    /// * `font_color` - The text color.
    /// * `justification` - The horizontal alignment.
    ///
    /// # Returns
    ///
    /// The new `TextStyle`.
    pub fn new(font: Font, font_color: Color, justification: TextJustify) -> Self {
        Self {
            font,
            font_color,
            justification,
        }
    }
}

/// One corner of a triangle drawn by [`Painter::draw_mesh`].
///
/// A mesh is how libraries such as egui hand over what they draw: a list of these corners, and a
/// list of indices that joins them three at a time into triangles.  Colors and texture
/// coordinates are blended smoothly across each triangle.
///
/// # Examples
///
/// ```
/// use pushrod::color::Color;
/// use pushrod::geometry::vector;
/// use pushrod::paint::MeshVertex;
///
/// let corner = MeshVertex::new(vector(10.0, 20.0), Color::RED, vector(0.0, 0.0));
///
/// assert_eq!(corner.position, vector(10.0, 20.0));
/// assert_eq!(corner.color, Color::RED);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct MeshVertex {
    /// Where the corner is, in logical pixels from the `Widget`'s upper left-hand corner.
    /// Fractions are kept, so a mesh may be placed between pixels.
    pub position: Vector,

    /// The corner's color, with straight (not premultiplied) alpha.  On a textured mesh the
    /// texture's pixels are multiplied by it, so white shows the texture as it is.
    pub color: Color,

    /// Where the corner falls on the mesh's texture: `(0, 0)` is the texture's upper left-hand
    /// corner and `(1, 1)` its lower right-hand corner.  Ignored when the mesh has no texture.
    pub uv: Vector,
}

impl MeshVertex {
    /// Creates a mesh corner.
    ///
    /// # Arguments
    ///
    /// * `position` - Where the corner is, in logical pixels.
    /// * `color` - The corner's color; white for a textured mesh drawn as it is.
    /// * `uv` - Where the corner falls on the texture, from `0.0` to `1.0` on each axis; any
    ///   value for a mesh with no texture.
    ///
    /// # Returns
    ///
    /// The new `MeshVertex`.
    pub fn new(position: Vector, color: Color, uv: Vector) -> Self {
        Self {
            position,
            color,
            uv,
        }
    }
}

/// A texture that meshes can be drawn with, made by [`Painter::create_mesh_texture`].
///
/// It names pixels the backend keeps until [`Painter::free_mesh_texture`] frees them, so a
/// `Widget` creates it once and draws with it on every paint, through whichever painter it is
/// handed.  It belongs to the window whose painter created it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeshTexture(u64);

impl MeshTexture {
    /// Makes the handle for a backend's texture number.  Only a backend calls it, in its
    /// [`Painter::create_mesh_texture`]; a `Widget` gets its handles from that call.
    ///
    /// # Arguments
    ///
    /// * `id` - The number the backend keeps the texture under.
    ///
    /// # Returns
    ///
    /// The handle.
    pub fn from_id(id: u64) -> Self {
        Self(id)
    }

    /// Returns the number the backend keeps the texture under, as given to
    /// [`MeshTexture::from_id`].
    ///
    /// # Returns
    ///
    /// The number.
    pub fn id(self) -> u64 {
        self.0
    }
}

/// The drawing operations a `Widget`'s `paint` can use.  Kept small: only what the helpers in this
/// module need.
///
/// Coordinates are relative to the `Widget`'s own upper left-hand corner.  A backend decides where
/// the pixels go (a GPU texture, a memory buffer, the screen with clipping).
///
/// Coordinates and sizes are in logical pixels.  On a high-DPI display the backend draws at
/// physical resolution ([`Painter::scale_factor`] physical pixels per logical pixel), so text is
/// rasterized at the larger size and one-pixel lines cover whole physical pixels.
pub trait Painter {
    /// Returns how this backend caches painted `Widget`s.
    ///
    /// # Returns
    ///
    /// The backend's [`CachePolicy`].
    fn cache_policy(&self) -> CachePolicy;

    /// Returns how many physical pixels the backend draws per logical pixel.  A `Widget` rarely
    /// needs it, since every call is already scaled, but it can use it to pick a sharper image
    /// for a 2x display.
    ///
    /// # Returns
    ///
    /// The scale factor: `1.0` on a standard display (the default), `2.0` on a typical high-DPI
    /// display.
    fn scale_factor(&self) -> f32 {
        1.0
    }

    /// Fills the whole drawing surface with a color.  A color that is not opaque (such as a
    /// `Widget`'s default color) lets what is behind the `Widget` show through.
    ///
    /// # Arguments
    ///
    /// * `color` - The fill color.
    fn fill(&mut self, color: Color);

    /// Fills a rectangle with a color.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle to fill.
    /// * `color` - The fill color.
    fn fill_rect(&mut self, bounds: Rect, color: Color);

    /// Makes a rectangle of the surface transparent, so what is behind the `Widget` shows
    /// through it.  A `Widget` that leaves any pixel unpainted must erase it with this, or
    /// first [`fill`](Painter::fill) the whole surface with a transparent color; a transparent
    /// [`fill_rect`](Painter::fill_rect) is not guaranteed to show through.
    ///
    /// The default fills the rectangle with a fully transparent color.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle to erase.
    fn erase_rect(&mut self, bounds: Rect) {
        self.fill_rect(bounds, Color::RGBA(0, 0, 0, 0));
    }

    /// Draws a one-pixel rectangle outline.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle to outline.
    /// * `color` - The line color.
    fn rect(&mut self, bounds: Rect, color: Color);

    /// Draws a one-pixel line.
    ///
    /// # Arguments
    ///
    /// * `from` - The start point.
    /// * `to` - The end point.
    /// * `color` - The line color.
    fn line(&mut self, from: Point, to: Point, color: Color);

    /// Draws text within a rectangle, aligned by `style`, wrapped at the rectangle's width, and
    /// centered vertically when it fits (top-aligned when it doesn't).
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle to draw within.
    /// * `style` - The font and alignment.
    /// * `color` - The text color (overrides `style.font_color`).
    /// * `msg` - The text to draw.
    ///
    /// # Returns
    ///
    /// The size of the text drawn; `0` by `0` if nothing was drawn.
    fn text(&mut self, bounds: Rect, style: &TextStyle, color: Color, msg: &str) -> Size;

    /// Returns the height of one line of text in a font.
    ///
    /// # Arguments
    ///
    /// * `style` - The font.
    ///
    /// # Returns
    ///
    /// The line height in pixels.
    fn line_height(&mut self, style: &TextStyle) -> u32;

    /// Measures how wide text is on one line, without drawing it.
    ///
    /// # Arguments
    ///
    /// * `style` - The font.
    /// * `msg` - The text.
    ///
    /// # Returns
    ///
    /// The width in pixels.
    fn text_width(&mut self, style: &TextStyle, msg: &str) -> u32;

    /// Returns whether a font has a glyph for a character, so a `Widget` can pick a stand-in
    /// when it does not.
    ///
    /// The default says it does, for backends that fall back to other fonts or cannot tell.
    ///
    /// # Arguments
    ///
    /// * `style` - The font.
    /// * `c` - The character.
    ///
    /// # Returns
    ///
    /// `false` if the font cannot draw the character.
    fn has_glyph(&mut self, style: &TextStyle, c: char) -> bool {
        let _ = (style, c);

        true
    }

    /// Draws an image file, scaled to a rectangle.  A `path` that is a key in
    /// [`image_data`](crate::image_data) draws the image held in memory under it.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the image file, or an [`image_data`](crate::image_data) key.
    /// * `bounds` - The rectangle to draw into.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the image is drawn.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Image`] if the image cannot be loaded or drawn.
    fn image(&mut self, path: &str, bounds: Rect) -> Result<(), Error>;

    /// Returns the pixel size of an image file, loading it into the backend's shared image
    /// cache if it is not there yet.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the image file.
    ///
    /// # Returns
    ///
    /// The image's width and height in pixels.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Image`] if the image cannot be loaded, or if the backend draws no
    /// images (the default).
    fn image_size(&mut self, path: &str) -> Result<Size, Error> {
        Err(Error::image(path, "this painter draws no images"))
    }

    /// Draws part of an image file, scaled to a rectangle.  The image comes from the backend's
    /// shared image cache, so repeated calls (for example when tiling) load the file once.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the image file.
    /// * `source` - The part of the image to draw, in image pixels; `None` draws all of it.
    /// * `bounds` - The rectangle to draw into.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the image is drawn.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Image`] if the image cannot be loaded or drawn.  The default draws the
    /// whole image with [`image`](Painter::image), ignoring `source`.
    fn image_part(&mut self, path: &str, source: Option<Rect>, bounds: Rect) -> Result<(), Error> {
        let _ = source;

        self.image(path, bounds)
    }

    /// Draws an image with its colors inverted (each red, green and blue value `v` becomes
    /// `255 - v`; transparency is kept), scaled to a rectangle.  A black icon is drawn white, as
    /// on an inverted, pressed button.  The inverted copy is made once and cached by the backend.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the image file.
    /// * `bounds` - The rectangle to draw into.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the image is drawn.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Image`] if the image cannot be loaded or drawn.  The default draws the
    /// image uninverted with [`image`](Painter::image).
    fn image_inverted(&mut self, path: &str, bounds: Rect) -> Result<(), Error> {
        self.image(path, bounds)
    }

    /// Fills a rectangle with a 50% checkerboard of two colors, for backends and displays with few
    /// colors.  The pixel at the rectangle's upper left-hand corner is `first`.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle to fill.
    /// * `first` - The color of the corner pixel.
    /// * `second` - The other color.
    fn dither(&mut self, bounds: Rect, first: Color, second: Color);

    /// Draws a color over every other pixel of a rectangle (the pixels a [`dither`](Painter::dither)
    /// would draw in `first`), blending with what is already there and leaving the other pixels
    /// untouched.  The pixel at the rectangle's upper left-hand corner is drawn.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle to draw over.
    /// * `color` - The color to blend; its alpha sets the strength.
    fn dither_overlay(&mut self, bounds: Rect, color: Color);

    /// Washes out what the `Widget` drew in a rectangle, as the disabled look does.
    ///
    /// The default is [`dither_overlay`](Painter::dither_overlay).  A backend with transparent
    /// surfaces leaves their unpainted pixels clear.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `color` - The color to blend.
    fn wash(&mut self, bounds: Rect, color: Color) {
        self.dither_overlay(bounds, color);
    }

    /// Limits later drawing to a rectangle, or removes the limit.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle to draw within, or `None` for no limit.
    fn clip(&mut self, bounds: Option<Rect>);

    /// Returns the backend's own drawing target, for a `Widget` that draws with the backend's
    /// native API instead of the `Painter` calls.  A backend crate's canvas `Widget` (such as
    /// `pushrod_sdl2::sdl_canvas::SdlCanvas`) downcasts it to the type that backend documents;
    /// any other `Widget` should draw through the `Painter`.
    ///
    /// The target already draws into this `Widget`'s surface, in physical pixels, clipped to it.
    /// The default is `None`: a backend with no native target (the headless one), or a painter
    /// that can't offer it safely.
    ///
    /// # Returns
    ///
    /// The backend's target, or `None`.
    fn native_target(&mut self) -> Option<&mut dyn Any> {
        None
    }

    /// Draws triangles: the way to draw what a library such as egui hands over as a mesh.
    ///
    /// Each three entries of `indices` name the corners of one triangle in `vertices`.  Colors
    /// and texture coordinates are blended smoothly across each triangle, and each pixel is
    /// blended over what is there by its alpha.  With a `texture`, the texture's pixel at each
    /// point (the nearest one, not smoothed) is multiplied by the color there.  Drawing stays
    /// inside the `Widget` and inside [`clip`](Painter::clip), as every other call does.
    ///
    /// Nothing is drawn when the call fails.  The default draws nothing, for backends that draw
    /// no meshes.
    ///
    /// # Arguments
    ///
    /// * `vertices` - The corners.
    /// * `indices` - Three per triangle, each an index into `vertices`.
    /// * `texture` - The texture to draw with, from
    ///   [`create_mesh_texture`](Painter::create_mesh_texture), or `None` for plain colors.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the triangles are drawn.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Texture`] if the number of indices is not a multiple of three, an index
    /// is past the end of `vertices`, a position or texture coordinate is not a finite number,
    /// `texture` is unknown (never made, or already freed), or the backend fails to draw; and
    /// [`Error::Backend`] if the backend draws no meshes (the default).
    fn draw_mesh(
        &mut self,
        vertices: &[MeshVertex],
        indices: &[u32],
        texture: Option<MeshTexture>,
    ) -> Result<(), Error> {
        let _ = (vertices, indices, texture);

        Err(Error::backend("this painter draws no meshes"))
    }

    /// Creates a texture to draw meshes with, from RGBA pixels.  The backend keeps it, across
    /// paints, until [`free_mesh_texture`](Painter::free_mesh_texture) frees it.
    ///
    /// # Arguments
    ///
    /// * `size` - The texture's width and height in pixels; neither may be zero.
    /// * `rgba` - Four bytes per pixel (red, green, blue, and straight alpha), row by row from
    ///   the top, with no padding: `size.w * size.h * 4` bytes.
    ///
    /// # Returns
    ///
    /// The texture, for [`draw_mesh`](Painter::draw_mesh).
    ///
    /// # Errors
    ///
    /// Returns [`Error::Texture`] if the size is zero, `rgba` is the wrong length, or the
    /// backend cannot make the texture; and [`Error::Backend`] if the backend draws no meshes
    /// (the default).
    fn create_mesh_texture(&mut self, size: Size, rgba: &[u8]) -> Result<MeshTexture, Error> {
        let _ = (size, rgba);

        Err(Error::backend("this painter draws no meshes"))
    }

    /// Replaces part of a mesh texture's pixels, as egui does when it adds glyphs to its font
    /// texture.
    ///
    /// # Arguments
    ///
    /// * `texture` - The texture, from [`create_mesh_texture`](Painter::create_mesh_texture).
    /// * `area` - The pixels to replace; it must lie inside the texture.
    /// * `rgba` - The new pixels, laid out as for `create_mesh_texture`:
    ///   `area.w * area.h * 4` bytes.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the pixels are replaced.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Texture`] if `texture` is unknown, `area` is empty or reaches outside
    /// it, `rgba` is the wrong length, or the backend fails to update it; and
    /// [`Error::Backend`] if the backend draws no meshes (the default).
    fn update_mesh_texture(
        &mut self,
        texture: MeshTexture,
        area: Rect,
        rgba: &[u8],
    ) -> Result<(), Error> {
        let _ = (texture, area, rgba);

        Err(Error::backend("this painter draws no meshes"))
    }

    /// Frees a mesh texture.  Drawing with it afterward fails.  Freeing one that is unknown
    /// does nothing.  The default does nothing.
    ///
    /// # Arguments
    ///
    /// * `texture` - The texture, from [`create_mesh_texture`](Painter::create_mesh_texture).
    fn free_mesh_texture(&mut self, texture: MeshTexture) {
        let _ = texture;
    }
}

/// Fills the whole drawing surface with a color.
///
/// This is the background of most `Widget`s, and usually the first thing their `paint` draws.
///
/// # Arguments
///
/// * `p` - The painter, targeting the `Widget`.
/// * `color` - The fill color.
pub fn fill(p: &mut dyn Painter, color: Color) {
    p.fill(color);
}

/// Draws a border inside the edges of the surface.
///
/// The border is `width` one-pixel rectangles, each inset one pixel further.  A `width` of `0`
/// draws nothing, and drawing stops early if the border would cover the whole surface.
///
/// # Arguments
///
/// * `p` - The painter, targeting the `Widget`.
/// * `size` - The size of the surface (the `Widget`'s size).
/// * `color` - The border color.
/// * `width` - The border width in pixels.
pub fn border(p: &mut dyn Painter, size: Size, color: Color, width: u8) {
    border_rect(p, Rect::new(0, 0, size.w, size.h), color, width);
}

/// Draws a border inside the edges of a rectangle: [`border`] for a part of a surface, such as
/// a text field's edit box.  Each pixel of width is one more rectangle, one pixel further in.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `bounds` - The rectangle to frame.
/// * `color` - The border color.
/// * `width` - The border width in pixels; `0` draws nothing.
pub fn border_rect(p: &mut dyn Painter, bounds: Rect, color: Color, width: u8) {
    for i in 0..u32::from(width) {
        if i * 2 >= bounds.w || i * 2 >= bounds.h {
            break;
        }

        p.rect(
            Rect::new(
                bounds.x + i as i32,
                bounds.y + i as i32,
                bounds.w - i * 2,
                bounds.h - i * 2,
            ),
            color,
        );
    }
}

/// An image cut into nine parts by four margins, so it can be stretched to any size without
/// distorting its corners: the picture of a button's face, a field's box, or a bar's track.
///
/// ```text
///         left        right
///        ┌────┬──────┬────┐
///   top  │ 1  │  2   │ 3  │   1, 3, 7, 9: corners, drawn at their own size
///        ├────┼──────┼────┤   2, 8: stretched sideways
///        │ 4  │  5   │ 6  │   4, 6: stretched up and down
///        ├────┼──────┼────┤   5: stretched both ways
/// bottom │ 7  │  8   │ 9  │
///        └────┴──────┴────┘
/// ```
///
/// Draw it with [`nine_slice`].  Leave at least one pixel of the image between the margins, so
/// the middle has something to stretch.
///
/// # Examples
///
/// ```rust
/// use pushrod::paint::NineSlice;
///
/// let face = NineSlice::new("assets/button.png", 4);
///
/// assert_eq!((face.left, face.top, face.right, face.bottom), (4, 4, 4, 4));
///
/// let bar = NineSlice::new("assets/bar.png", 0).with_margins(6, 2, 6, 2);
///
/// assert_eq!((bar.left, bar.top), (6, 2));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct NineSlice {
    /// Path to the image file, or an [`image_data`](crate::image_data) key.
    pub image: String,
    /// The width of the left-hand column, in image pixels.
    pub left: u32,
    /// The height of the top row, in image pixels.
    pub top: u32,
    /// The width of the right-hand column, in image pixels.
    pub right: u32,
    /// The height of the bottom row, in image pixels.
    pub bottom: u32,
}

impl NineSlice {
    /// Creates a nine-slice image with the same margin on every side.
    ///
    /// # Arguments
    ///
    /// * `image` - Path to the image file, or an [`image_data`](crate::image_data) key.
    /// * `margin` - The margin on every side, in image pixels: the size of each corner.
    ///
    /// # Returns
    ///
    /// The new `NineSlice`.
    pub fn new(image: impl Into<String>, margin: u32) -> Self {
        Self {
            image: image.into(),
            left: margin,
            top: margin,
            right: margin,
            bottom: margin,
        }
    }

    /// Sets a margin for each side, for an image whose corners are not square.
    ///
    /// # Arguments
    ///
    /// * `left` - The width of the left-hand column, in image pixels.
    /// * `top` - The height of the top row, in image pixels.
    /// * `right` - The width of the right-hand column, in image pixels.
    /// * `bottom` - The height of the bottom row, in image pixels.
    ///
    /// # Returns
    ///
    /// The `NineSlice`, for chaining.
    #[must_use]
    pub fn with_margins(mut self, left: u32, top: u32, right: u32, bottom: u32) -> Self {
        self.left = left;
        self.top = top;
        self.right = right;
        self.bottom = bottom;
        self
    }
}

/// Shrinks two margins that share a length so that together they fit in it, keeping their
/// proportion.
///
/// # Arguments
///
/// * `first` - The margin at the start (left or top).
/// * `second` - The margin at the end (right or bottom).
/// * `total` - The length they share.
///
/// # Returns
///
/// `(first, second)`, unchanged when they fit, and otherwise scaled to add up to `total`.
fn fit_margins(first: u32, second: u32, total: u32) -> (u32, u32) {
    let sum = u64::from(first) + u64::from(second);

    if sum <= u64::from(total) {
        return (first, second);
    }

    let first = (u64::from(first) * u64::from(total) / sum) as u32;

    (first, total - first)
}

/// Draws a [`NineSlice`] image stretched to a rectangle: the corners at their own size, the edges
/// stretched along their length, and the middle stretched both ways.
///
/// The image comes from the backend's shared image cache ([`Painter::image_part`]), so it is
/// loaded and uploaded once however many `Widget`s draw it.  In a rectangle smaller than the
/// margins, the corners shrink to fit.  Nothing is drawn unless the image can be loaded, so a
/// caller can fall back to drawing the shape itself.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `slice` - The image and its margins.
/// * `bounds` - The rectangle to cover.
///
/// # Returns
///
/// `Ok(())` once the image is drawn; an empty rectangle draws nothing.
///
/// # Errors
///
/// Returns [`Error::Image`] if the image cannot be loaded or drawn.
pub fn nine_slice(p: &mut dyn Painter, slice: &NineSlice, bounds: Rect) -> Result<(), Error> {
    let image = p.image_size(&slice.image)?;

    if bounds.w == 0 || bounds.h == 0 {
        return Ok(());
    }

    let (left, right) = fit_margins(slice.left, slice.right, image.w);
    let (top, bottom) = fit_margins(slice.top, slice.bottom, image.h);
    let (to_left, to_right) = fit_margins(left, right, bounds.w);
    let (to_top, to_bottom) = fit_margins(top, bottom, bounds.h);

    // Each band: where it starts and how long it is in the image, then in the rectangle.
    let columns = [
        (0, left, bounds.x, to_left),
        (
            left,
            image.w - left - right,
            bounds.x + to_left as i32,
            bounds.w - to_left - to_right,
        ),
        (
            image.w - right,
            right,
            bounds.x + (bounds.w - to_right) as i32,
            to_right,
        ),
    ];
    let rows = [
        (0, top, bounds.y, to_top),
        (
            top,
            image.h - top - bottom,
            bounds.y + to_top as i32,
            bounds.h - to_top - to_bottom,
        ),
        (
            image.h - bottom,
            bottom,
            bounds.y + (bounds.h - to_bottom) as i32,
            to_bottom,
        ),
    ];

    for (from_y, from_h, y, h) in rows {
        for (from_x, from_w, x, w) in columns {
            if from_w == 0 || from_h == 0 || w == 0 || h == 0 {
                continue;
            }

            p.image_part(
                &slice.image,
                Some(Rect::new(from_x as i32, from_y as i32, from_w, from_h)),
                Rect::new(x, y, w, h),
            )?;
        }
    }

    Ok(())
}

/// The distance, in pixels, from a `Widget`'s edge to its default focus outline: one pixel of
/// border, then a one-pixel gap.
pub const FOCUS_INSET: u32 = 2;

/// Returns the rectangle `inset` pixels inside a surface.
///
/// # Arguments
///
/// * `size` - The size of the surface.
/// * `inset` - The distance from every edge, in pixels.
///
/// # Returns
///
/// The rectangle, in the surface's coordinates, or `None` when nothing is left.
pub fn inset_rect(size: Size, inset: u32) -> Option<Rect> {
    let twice = inset.saturating_mul(2);

    (size.w > twice && size.h > twice)
        .then(|| Rect::new(inset as i32, inset as i32, size.w - twice, size.h - twice))
}

/// Returns the focus outline of a `Widget` with a frame: inside the frame, after a one-pixel gap,
/// and never closer to the edge than [`FOCUS_INSET`].
///
/// # Arguments
///
/// * `size` - The size of the surface.
/// * `border` - The width of the frame the `Widget` draws.
///
/// # Returns
///
/// The rectangle to outline, or `None` when the surface is too small for one.
pub fn framed_focus_rect(size: Size, border: u8) -> Option<Rect> {
    inset_rect(size, (u32::from(border) + 1).max(FOCUS_INSET))
}

/// Draws a dotted one-pixel outline: every other pixel along each edge, starting at the edge's
/// first corner.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `bounds` - The rectangle to outline; its edge pixels are the ones drawn.
/// * `color` - The color of the dots.
fn dotted_rect(p: &mut dyn Painter, bounds: Rect, color: Color) {
    if bounds.w == 0 || bounds.h == 0 {
        return;
    }

    let Rect { x, y, w, h } = bounds;

    p.dither_overlay(Rect::new(x, y, w, 1), color);
    p.dither_overlay(Rect::new(x, y + h as i32 - 1, w, 1), color);
    p.dither_overlay(Rect::new(x, y, 1, h), color);
    p.dither_overlay(Rect::new(x + w as i32 - 1, y, 1, h), color);
}

/// Draws the generic look of a `Widget`'s visual state on top of what its `paint` drew.
///
/// Call it after `paint` (the `WidgetCache` does this for every `Widget`):
///
/// - [`VisualState::DISABLED`]: a 50% white dither washes out the `Widget`.
/// - [`VisualState::FOCUSED`]: a dotted outline around [`Widget::focus_rect`] (solid while
///   [`Widget::is_high_contrast`]), white when
///   [`Widget::focus_on_dark`] says the `Widget` is drawn inverted and black otherwise.  A
///   `Widget` returning `None` draws its own focus look.  No outline is drawn while
///   [`VisualState::FOCUS_HIDDEN`] is also set (the focus came from the pointer).
/// - [`VisualState::INDETERMINATE`]: a dotted horizontal bar through the middle.
///
/// The other states (`PRESSED`, `CHECKED`, `HOVERED`, `DRAG_OVER`) are drawn by the `Widget`, since
/// their look depends on what the `Widget` is.
///
/// # Arguments
///
/// * `p` - The painter, targeting the `Widget`.
/// * `widget` - The `Widget` that was just painted.
pub fn state_overlay(p: &mut dyn Painter, widget: &dyn Widget) {
    let size = widget.get_size();
    let state = widget.state();

    if size.w == 0 || size.h == 0 {
        return;
    }

    if state.contains(VisualState::INDETERMINATE) && size.h >= 3 {
        let y = (size.h / 2) as i32;

        p.dither_overlay(
            Rect::new(1, y, size.w.saturating_sub(2).max(1), 1),
            Color::BLACK,
        );
    }

    if state.contains(VisualState::FOCUSED)
        && !state.contains(VisualState::FOCUS_HIDDEN)
        && let Some(bounds) = widget.focus_rect()
    {
        let color = if widget.focus_on_dark() {
            Color::WHITE
        } else {
            Color::BLACK
        };

        if widget.is_high_contrast() {
            p.rect(bounds, color);
        } else {
            dotted_rect(p, bounds, color);
        }
    }

    if state.contains(VisualState::DISABLED) {
        p.wash(Rect::new(0, 0, size.w, size.h), Color::WHITE);
    }
}

/// Returns the colors a button-like `Widget` paints with: its own colors, or the two swapped to
/// black on white's inverse (a black fill with white text) while it is pressed or checked.
///
/// This is the shared rule for the pressed look, so every button inverts the same way.
///
/// # Arguments
///
/// * `pressed` - `true` while the `Widget` is pressed or checked.
/// * `background` - The fill color when not pressed.
/// * `foreground` - The text or glyph color when not pressed.
///
/// # Returns
///
/// `(background, foreground)` to paint with.
pub fn pressed_colors(pressed: bool, background: Color, foreground: Color) -> (Color, Color) {
    if pressed {
        (Color::BLACK, Color::WHITE)
    } else {
        (background, foreground)
    }
}

/// Draws a string of text within a rectangle, exactly as given.
///
/// The text is aligned horizontally according to `style`, wraps at the rectangle's width, and is
/// centered vertically when it fits (top-aligned when it doesn't).  If it is wider than the
/// rectangle, `truncate` shortens it with an ellipsis (see [`fit_text`]).  An empty string, or a
/// rectangle with no width, draws nothing.
///
/// Every character is drawn as itself, `_` included: data, names, and labels such as
/// `SAVE_FAILED` show unchanged.  Interactive `Widget`s whose label carries a keyboard mnemonic
/// (a button, a check box, a menu item) draw it with [`text_with_mnemonic`] instead.
///
/// # Arguments
///
/// * `p` - The painter, targeting the `Widget`.
/// * `bounds` - The rectangle to draw within, in `Widget` coordinates.
/// * `style` - The font and alignment.
/// * `color` - The text color (overrides `style.font_color`, so a `Widget` can invert it).
/// * `msg` - The text to draw.
/// * `truncate` - How to shorten text that doesn't fit.
///
/// # Returns
///
/// The size of the text drawn (`0` by `0` if nothing was drawn) and whether it was shortened.
pub fn text(
    p: &mut dyn Painter,
    bounds: Rect,
    style: &TextStyle,
    color: Color,
    msg: &str,
    truncate: Truncate,
) -> TextDrawn {
    draw_text(p, bounds, style, color, msg, None, truncate)
}

/// Draws an interactive `Widget`'s label, with its keyboard mnemonic, within a rectangle.
///
/// The same as [`text`], except that a `_` before a character in `msg` marks it as the keyboard
/// mnemonic: the marker is not drawn and the character is underlined (`__` draws a literal
/// underscore).  See [`parse_mnemonic`].  Only `Widget`s that answer to a mnemonic key (see
/// [`Widget::mnemonic`]) draw with it; everything else draws
/// with [`text`].
///
/// # Arguments
///
/// * `p` - The painter, targeting the `Widget`.
/// * `bounds` - The rectangle to draw within, in `Widget` coordinates.
/// * `style` - The font and alignment.
/// * `color` - The text color (overrides `style.font_color`, so a `Widget` can invert it).
/// * `msg` - The label, possibly with a `_` marker.
/// * `truncate` - How to shorten text that doesn't fit.
///
/// # Returns
///
/// The size of the text drawn (`0` by `0` if nothing was drawn) and whether it was shortened.
pub fn text_with_mnemonic(
    p: &mut dyn Painter,
    bounds: Rect,
    style: &TextStyle,
    color: Color,
    msg: &str,
    truncate: Truncate,
) -> TextDrawn {
    let (plain, mnemonic) = parse_mnemonic(msg);

    draw_text(p, bounds, style, color, &plain, mnemonic, truncate)
}

/// Draws text, underlining one character if asked: the work shared by [`text`] and
/// [`text_with_mnemonic`].
///
/// # Arguments
///
/// * `p` - The painter, targeting the `Widget`.
/// * `bounds` - The rectangle to draw within, in `Widget` coordinates.
/// * `style` - The font and alignment.
/// * `color` - The text color.
/// * `plain` - The text to draw, as it is drawn.
/// * `mnemonic` - The byte offset in `plain` of the character to underline; `None` for none.
/// * `truncate` - How to shorten text that doesn't fit.
///
/// # Returns
///
/// The size of the text drawn and whether it was shortened.
fn draw_text(
    p: &mut dyn Painter,
    bounds: Rect,
    style: &TextStyle,
    color: Color,
    plain: &str,
    mnemonic: Option<usize>,
    truncate: Truncate,
) -> TextDrawn {
    if plain.is_empty() || bounds.w == 0 {
        return TextDrawn {
            size: Size::new(0, 0),
            truncated: false,
        };
    }

    let shortened = fit_text(plain, bounds.w, truncate, &mut |s| p.text_width(style, s));
    let truncated = shortened.is_some();
    let drawn = shortened.as_deref().unwrap_or(plain);

    if drawn.is_empty() {
        return TextDrawn {
            size: Size::new(0, 0),
            truncated,
        };
    }

    let size = p.text(bounds, style, color, drawn);

    if let Some(index) = mnemonic {
        underline_mnemonic(p, bounds, style, color, drawn, index, size);
    }

    TextDrawn { size, truncated }
}

/// Splits a label into the text to draw and the position of its mnemonic.
///
/// A `_` before a character marks it as the keyboard shortcut (`"_Save"`); `__` is a literal
/// underscore.  A `_` at the end of the text, or before a space, is dropped and marks nothing.  If
/// there are several markers, the first one counts.
///
/// # Arguments
///
/// * `label` - The label, possibly with markers.
///
/// # Returns
///
/// The text with the markers removed, and the byte offset in that text of the mnemonic character
/// (`None` if the label has no mnemonic).
pub fn parse_mnemonic(label: &str) -> (String, Option<usize>) {
    if !label.contains('_') {
        return (label.to_string(), None);
    }

    let mut plain = String::with_capacity(label.len());
    let mut mnemonic = None;
    let mut chars = label.chars().peekable();

    while let Some(c) = chars.next() {
        if c != '_' {
            plain.push(c);
            continue;
        }

        match chars.peek().copied() {
            Some('_') => {
                chars.next();
                plain.push('_');
            }
            Some(next) if !next.is_whitespace() && mnemonic.is_none() => {
                mnemonic = Some(plain.len());
            }
            _ => {}
        }
    }

    (plain, mnemonic)
}

/// Returns the keyboard shortcut a label declares.
///
/// # Arguments
///
/// * `label` - The label, possibly with a `_` marker (see [`parse_mnemonic`]).
///
/// # Returns
///
/// The mnemonic character, lowercased so it matches [`Key::Char`](crate::input::Key::Char);
/// `None` if the label has none.
pub fn mnemonic_of(label: &str) -> Option<char> {
    let (plain, index) = parse_mnemonic(label);

    plain[index?..]
        .chars()
        .next()
        .and_then(|c| c.to_lowercase().next())
}

/// Draws a one-pixel line under the mnemonic character of text that [`text`] just drew.
///
/// Skipped when the character is not on the first line, or was cut off by truncation.
fn underline_mnemonic(
    p: &mut dyn Painter,
    bounds: Rect,
    style: &TextStyle,
    color: Color,
    drawn: &str,
    index: usize,
    size: Size,
) {
    let Some(c) = drawn.get(index..).and_then(|rest| rest.chars().next()) else {
        return;
    };

    if drawn[..index].contains('\n') || c == '\n' || size.h > p.line_height(style) * 3 / 2 {
        return;
    }

    let before = p.text_width(style, &drawn[..index]) as i32;
    let width = p
        .text_width(style, &drawn[index..index + c.len_utf8()])
        .max(1);
    let origin = align_text(bounds, size, style.justification);
    let y = origin.y + size.h as i32 - 1;

    p.fill_rect(Rect::new(origin.x + before, y, width, 1), color);
}

/// Shortens text so it fits a width, cutting on grapheme boundaries and marking the cut with an
/// ellipsis.  The ellipsis is measured with the same `measure` function as the text, so the result
/// never overflows `max_width`.
///
/// # Arguments
///
/// * `msg` - The text.
/// * `max_width` - The width in pixels the text must fit.
/// * `mode` - Which part of the text to cut.
/// * `measure` - Returns the width in pixels of a string in the font being drawn.
///
/// # Returns
///
/// `None` if the text fits as is, or if `mode` is [`Truncate::None`] or the text has a newline.
/// Otherwise the shortened text, which is empty if not even the ellipsis fits.
pub fn fit_text(
    msg: &str,
    max_width: u32,
    mode: Truncate,
    measure: &mut dyn FnMut(&str) -> u32,
) -> Option<String> {
    if mode == Truncate::None || msg.contains('\n') || measure(msg) <= max_width {
        return None;
    }

    let graphemes: Vec<&str> = msg.graphemes(true).collect();
    let build = |keep: usize| -> String {
        match mode {
            Truncate::Start => {
                format!("{ELLIPSIS}{}", graphemes[graphemes.len() - keep..].concat())
            }
            Truncate::Middle => {
                let head = keep.div_ceil(2);
                let tail = keep - head;

                format!(
                    "{}{ELLIPSIS}{}",
                    graphemes[..head].concat(),
                    graphemes[graphemes.len() - tail..].concat()
                )
            }
            _ => format!("{}{ELLIPSIS}", graphemes[..keep].concat()),
        }
    };

    // Width grows with the number of kept graphemes, so binary search for the most that fit.
    let (mut low, mut high) = (0, graphemes.len());
    let mut best: Option<String> = None;

    while low <= high {
        let mid = (low + high) / 2;
        let candidate = build(mid);

        if measure(&candidate) <= max_width {
            best = Some(candidate);
            low = mid + 1;
        } else if mid == 0 {
            break;
        } else {
            high = mid - 1;
        }
    }

    Some(best.unwrap_or_default())
}

/// Breaks text into lines no wider than a width.
///
/// Explicit `\n` always starts a new line (an empty line stays empty).  With [`Wrap::Word`] lines
/// break at spaces (runs of spaces collapse to one) and a word wider than the width is broken
/// between graphemes; with [`Wrap::Anywhere`] they break between graphemes.  [`Wrap::None`] only
/// splits at `\n`.  If `max_lines` is set and the text needs more lines, the last line is cut
/// and ends in an ellipsis.
///
/// # Arguments
///
/// * `msg` - The text.
/// * `max_width` - The width in pixels each line must fit (a single grapheme wider than this is
///   still put on its own line).
/// * `wrap` - How to break lines.
/// * `max_lines` - The most lines to return (at least one is returned), or `None` for no limit.
/// * `measure` - Returns the width in pixels of a string in the font being drawn.
///
/// # Returns
///
/// The lines, top to bottom, and whether the last line was cut to honor `max_lines`.
pub fn wrap_text(
    msg: &str,
    max_width: u32,
    wrap: Wrap,
    max_lines: Option<usize>,
    measure: &mut dyn FnMut(&str) -> u32,
) -> (Vec<String>, bool) {
    let mut lines: Vec<String> = Vec::new();

    for paragraph in msg.split('\n') {
        match wrap {
            Wrap::None => lines.push(paragraph.to_string()),
            Wrap::Anywhere => break_graphemes(paragraph, max_width, measure, &mut lines),
            Wrap::Word => break_words(paragraph, max_width, measure, &mut lines),
        }
    }

    let Some(limit) = max_lines.map(|n| n.max(1)) else {
        return (lines, false);
    };

    if lines.len() <= limit {
        return (lines, false);
    }

    lines.truncate(limit);

    // Dropping the trailing ellipsis from the candidate is what fit_text does when it must cut, so
    // the result always ends in exactly one ellipsis.
    let last = format!("{}{ELLIPSIS}", lines[limit - 1]);
    let cut = fit_text(&last, max_width, Truncate::End, measure).unwrap_or(last);

    lines[limit - 1] = cut;

    (lines, true)
}

/// Breaks one paragraph between graphemes, as late as possible, appending the lines to `out`.
///
/// # Arguments
///
/// * `text` - The paragraph (no newlines).
/// * `max_width` - The width each line must fit.
/// * `measure` - Measures a string.
/// * `out` - Receives the lines; an empty paragraph adds one empty line.
fn break_graphemes(
    text: &str,
    max_width: u32,
    measure: &mut dyn FnMut(&str) -> u32,
    out: &mut Vec<String>,
) {
    let mut current = String::new();

    for g in text.graphemes(true) {
        let candidate = format!("{current}{g}");

        if current.is_empty() || measure(&candidate) <= max_width {
            current = candidate;
        } else {
            out.push(std::mem::replace(&mut current, g.to_string()));
        }
    }

    out.push(current);
}

/// Breaks one paragraph at spaces, appending the lines to `out`.
///
/// # Arguments
///
/// * `text` - The paragraph (no newlines).
/// * `max_width` - The width each line must fit.
/// * `measure` - Measures a string.
/// * `out` - Receives the lines; an empty paragraph adds one empty line.
fn break_words(
    text: &str,
    max_width: u32,
    measure: &mut dyn FnMut(&str) -> u32,
    out: &mut Vec<String>,
) {
    let mut current = String::new();

    for word in text.split(' ').filter(|w| !w.is_empty()) {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{current} {word}")
        };

        if measure(&candidate) <= max_width {
            current = candidate;
            continue;
        }

        if !current.is_empty() {
            out.push(std::mem::take(&mut current));
        }

        if measure(word) <= max_width {
            current = word.to_string();
        } else {
            // A word wider than the width: break it between graphemes; the last piece may take
            // the next word.
            let mut pieces = Vec::new();

            break_graphemes(word, max_width, measure, &mut pieces);
            current = pieces.pop().unwrap_or_default();
            out.extend(pieces);
        }
    }

    out.push(current);
}

/// Measures the height of wrapped text for a given width, so a layout can give a label the height
/// it needs.
///
/// # Arguments
///
/// * `p` - The painter (it measures).
/// * `style` - The font.
/// * `msg` - The text.
/// * `width` - The width in pixels the text will be drawn at.
/// * `wrap` - How lines break; [`Wrap::None`] is one line per `\n`.
/// * `max_lines` - The most lines, or `None`.
///
/// # Returns
///
/// The height in pixels: the number of lines times the line height.
pub fn height_for_width(
    p: &mut dyn Painter,
    style: &TextStyle,
    msg: &str,
    width: u32,
    wrap: Wrap,
    max_lines: Option<usize>,
) -> u32 {
    if msg.is_empty() {
        return 0;
    }

    let (lines, _) = wrap_text(msg, width, wrap, max_lines, &mut |s| p.text_width(style, s));

    lines.len() as u32 * p.line_height(style)
}

/// Draws wrapped text: a block of lines, each aligned by `style.justification` within the
/// rectangle, centered vertically when the block fits (top-aligned when it doesn't).  Lines that
/// start below the rectangle are not drawn.
///
/// # Arguments
///
/// * `p` - The painter, targeting the `Widget`.
/// * `bounds` - The rectangle to draw within, in `Widget` coordinates.
/// * `style` - The font and alignment.
/// * `color` - The text color.
/// * `msg` - The text; `\n` starts a new line.
/// * `wrap` - How lines break (see [`wrap_text`]).
/// * `max_lines` - The most lines; the last is cut with an ellipsis if the text needs more.
///
/// # Returns
///
/// The size of the block drawn (`0` by `0` if nothing was drawn) and whether the text was cut to
/// honor `max_lines`.
pub fn paragraph(
    p: &mut dyn Painter,
    bounds: Rect,
    style: &TextStyle,
    color: Color,
    msg: &str,
    wrap: Wrap,
    max_lines: Option<usize>,
) -> TextDrawn {
    if msg.is_empty() || bounds.w == 0 {
        return TextDrawn {
            size: Size::new(0, 0),
            truncated: false,
        };
    }

    let (lines, truncated) = wrap_text(msg, bounds.w, wrap, max_lines, &mut |s| {
        p.text_width(style, s)
    });
    let line_h = p.line_height(style);
    let block_h = lines.len() as u32 * line_h;
    let top = if block_h < bounds.h {
        bounds.y + (bounds.h - block_h) as i32 / 2
    } else {
        bounds.y
    };
    let bottom = bounds.y + bounds.h as i32;
    let mut widest = 0;

    for (i, line) in lines.iter().enumerate() {
        let y = top + i as i32 * line_h as i32;

        if y >= bottom {
            break;
        }

        if !line.is_empty() {
            let drawn = p.text(Rect::new(bounds.x, y, bounds.w, line_h), style, color, line);

            widest = widest.max(drawn.w);
        }
    }

    TextDrawn {
        size: Size::new(widest, block_h),
        truncated,
    }
}

/// Computes where text of a given size is drawn within a rectangle.
///
/// Backends use this so every backend aligns text the same way: horizontally by `justification`,
/// and vertically centered when the text fits (top-aligned when it doesn't).  While a
/// right-to-left `Widget` paints ([`painting_rtl`]), leading text goes to the right edge and
/// trailing text to the left.
///
/// # Arguments
///
/// * `bounds` - The rectangle to draw within.
/// * `text_size` - The size of the rendered text.
/// * `justification` - The horizontal alignment.
///
/// # Returns
///
/// The rectangle the text occupies.
pub fn align_text(bounds: Rect, text_size: Size, justification: TextJustify) -> Rect {
    let bounds_width = bounds.w as i32;
    let at_right = bounds_width - text_size.w as i32;
    let x = bounds.x
        + match (justification, painting_rtl()) {
            (TextJustify::Leading, false) | (TextJustify::Trailing, true) => 0,
            (TextJustify::Trailing, false) | (TextJustify::Leading, true) => at_right,
            (TextJustify::Center, _) => at_right / 2,
        };
    let y = if text_size.h < bounds.h {
        bounds.y + (bounds.h - text_size.h) as i32 / 2
    } else {
        bounds.y
    };

    Rect::new(x, y, text_size.w, text_size.h)
}

/// A small marker carried by a control that leads somewhere: an unread count, a pending change,
/// or a "something new here" dot.  Draw it with [`badge`].
///
/// A badge with nothing to show ([`Badge::Count`] of `0`, or [`Badge::Text`] of `""`) is hidden.
///
/// # Examples
///
/// ```rust
/// use pushrod::paint::Badge;
///
/// assert_eq!(Badge::Count(3).label(Badge::MAX), Some("3".to_string()));
/// assert_eq!(Badge::Count(240).label(Badge::MAX), Some("99+".to_string()));
/// assert_eq!(Badge::Count(0).label(Badge::MAX), None);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Badge {
    /// A number, such as unread messages; `0` is hidden.
    Count(u32),
    /// A small square with no text.
    Dot,
    /// A short word, such as `New`.
    Text(String),
}

impl Badge {
    /// The largest count shown as a number: a bigger one reads `99+`.
    pub const MAX: u32 = 99;

    /// Returns the text inside the badge.
    ///
    /// # Arguments
    ///
    /// * `max` - The largest count shown as a number; a bigger one shows as `max` and `+`.
    ///
    /// # Returns
    ///
    /// The text; `Some("")` for a dot, which has none; `None` when the badge is hidden.
    pub fn label(&self, max: u32) -> Option<String> {
        match self {
            Badge::Count(0) => None,
            Badge::Count(n) if *n > max => Some(format!("{max}+")),
            Badge::Count(n) => Some(n.to_string()),
            Badge::Dot => Some(String::new()),
            Badge::Text(t) if t.is_empty() => None,
            Badge::Text(t) => Some(t.clone()),
        }
    }
}

/// Where [`badge`] puts the badge inside its area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgePlace {
    /// The top-right corner, for a button or a tab (the top-left in a right-to-left `Widget`).
    Corner,
    /// The right edge, centered vertically, for a list row (the left edge in a right-to-left
    /// `Widget`).
    Row,
}

/// The height of a [`badge`] with text, in pixels.
const BADGE_HEIGHT: u32 = 16;

/// The side of a [`Badge::Dot`], in pixels.
const BADGE_DOT: u32 = 7;

/// The room left on each side of a badge's text, in pixels.
const BADGE_PAD: u32 = 4;

/// The distance from the edge of a row to its badge, in pixels.
const BADGE_ROW_MARGIN: i32 = 4;

/// The size of the badge's text, in points.
const BADGE_FONT_SIZE: u16 = 11;

/// Draws a [`Badge`]: a flat, square-cornered box of the text color with inverted text.  Every
/// control draws its badge with this, so they all look alike.
///
/// # Arguments
///
/// * `p` - The painter, targeting the `Widget`.
/// * `area` - The rectangle the badge sits in, usually the whole `Widget`.
/// * `place` - Where in `area` the badge goes.
/// * `badge` - What to show.
/// * `max` - The largest count shown as a number (see [`Badge::label`]).
/// * `font` - The font family and style; the badge draws it small.
/// * `inverted` - `true` when the badge sits on a black background (a selected row), so it is
///   drawn white with black text.
///
/// # Returns
///
/// The rectangle drawn, or `None` if the badge is hidden or `area` has no room for it.
pub fn badge(
    p: &mut dyn Painter,
    area: Rect,
    place: BadgePlace,
    badge: &Badge,
    max: u32,
    font: &Font,
    inverted: bool,
) -> Option<Rect> {
    let label = badge.label(max)?;
    let (back, front) = if inverted {
        (Color::WHITE, Color::BLACK)
    } else {
        (Color::BLACK, Color::WHITE)
    };
    let style = TextStyle::new(font.with_size(BADGE_FONT_SIZE), front, TextJustify::Center);
    let (w, h) = if label.is_empty() {
        (BADGE_DOT, BADGE_DOT)
    } else {
        (
            (p.text_width(&style, &label) + BADGE_PAD * 2).max(BADGE_HEIGHT),
            BADGE_HEIGHT,
        )
    };
    let (w, h) = (w.min(area.w), h.min(area.h));

    if w == 0 || h == 0 {
        return None;
    }

    let margin = if place == BadgePlace::Row {
        BADGE_ROW_MARGIN.min((area.w - w) as i32)
    } else {
        0
    };
    let x = if painting_rtl() {
        area.x + margin
    } else {
        area.x + area.w as i32 - w as i32 - margin
    };
    let y = match place {
        BadgePlace::Corner => area.y,
        BadgePlace::Row => area.y + (area.h - h) as i32 / 2,
    };
    let bounds = Rect::new(x, y, w, h);

    p.fill_rect(bounds, back);

    if !label.is_empty() {
        p.text(bounds, &style, front, &label);
    }

    Some(bounds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::headless::{PaintCall, RecordingPainter};
    use crate::color::FontStyle;
    use crate::geometry::point;
    use crate::widget::WidgetCore;

    fn style(justification: TextJustify) -> TextStyle {
        TextStyle::new(
            Font::new("font", 10, FontStyle::NORMAL),
            Color::BLACK,
            justification,
        )
    }

    #[test]
    fn a_badge_label_caps_big_counts_and_hides_empty_ones() {
        assert_eq!(Badge::Count(0).label(99), None);
        assert_eq!(Badge::Count(99).label(99), Some("99".into()));
        assert_eq!(Badge::Count(100).label(99), Some("99+".into()));
        assert_eq!(Badge::Count(7).label(5), Some("5+".into()));
        assert_eq!(Badge::Dot.label(99), Some(String::new()));
        assert_eq!(Badge::Text(String::new()).label(99), None);
        assert_eq!(Badge::Text("New".into()).label(99), Some("New".into()));
    }

    #[test]
    fn a_count_badge_is_a_black_box_in_the_corner_with_white_text() {
        let mut p = RecordingPainter::default();
        let area = Rect::new(0, 0, 40, 34);
        let at = badge(
            &mut p,
            area,
            BadgePlace::Corner,
            &Badge::Count(3),
            Badge::MAX,
            &Font::default(),
            false,
        )
        .unwrap();

        assert_eq!((at.y, at.x + at.w as i32, at.h), (0, 40, 16));
        assert_eq!(p.calls[0], PaintCall::FillRect(at, Color::BLACK));
        assert!(matches!(&p.calls[1], PaintCall::Text(_, t, c) if t == "3" && *c == Color::WHITE));
    }

    #[test]
    fn an_inverted_row_badge_is_white_and_centered_at_the_right() {
        let mut p = RecordingPainter::default();
        let at = badge(
            &mut p,
            Rect::new(0, 0, 100, 20),
            BadgePlace::Row,
            &Badge::Text("New".into()),
            Badge::MAX,
            &Font::default(),
            true,
        )
        .unwrap();

        assert_eq!((at.y, at.h), (2, 16));
        assert_eq!(at.x + at.w as i32, 96);
        assert_eq!(p.calls[0], PaintCall::FillRect(at, Color::WHITE));
    }

    #[test]
    fn a_dot_badge_has_no_text_and_a_hidden_badge_draws_nothing() {
        let mut p = RecordingPainter::default();
        let area = Rect::new(0, 0, 50, 24);
        let dot = badge(
            &mut p,
            area,
            BadgePlace::Corner,
            &Badge::Dot,
            99,
            &Font::default(),
            false,
        )
        .unwrap();

        assert_eq!((dot.w, dot.h), (7, 7));
        assert_eq!(p.calls.len(), 1);

        let mut q = RecordingPainter::default();

        assert!(
            badge(
                &mut q,
                area,
                BadgePlace::Corner,
                &Badge::Count(0),
                99,
                &Font::default(),
                false
            )
            .is_none()
        );
        assert!(q.calls.is_empty());
    }

    #[test]
    fn a_right_to_left_badge_sits_at_the_left() {
        let mut p = RecordingPainter::default();
        let at = with_painting_direction(true, || {
            badge(
                &mut p,
                Rect::new(0, 0, 40, 34),
                BadgePlace::Corner,
                &Badge::Dot,
                99,
                &Font::default(),
                false,
            )
        })
        .unwrap();

        assert_eq!(at.x, 0);
    }

    #[test]
    fn pressed_colors_invert_only_when_pressed() {
        assert_eq!(
            pressed_colors(false, Color::WHITE, Color::RED),
            (Color::WHITE, Color::RED)
        );
        assert_eq!(
            pressed_colors(true, Color::WHITE, Color::RED),
            (Color::BLACK, Color::WHITE)
        );
    }

    /// A bare widget that keeps the default focus methods.
    struct Plain {
        core: WidgetCore,
    }

    impl Widget for Plain {
        /// Returns the shared state.
        ///
        /// # Returns
        ///
        /// The `WidgetCore`.
        fn core(&self) -> &WidgetCore {
            &self.core
        }

        /// Returns the shared state for modification.
        ///
        /// # Returns
        ///
        /// The `WidgetCore`.
        fn core_mut(&mut self) -> &mut WidgetCore {
            &mut self.core
        }

        /// Draws nothing.
        ///
        /// # Arguments
        ///
        /// * `_` - The painter, unused.
        fn paint(&self, _: &mut dyn Painter) {}
    }

    /// Returns the overlay drawn for a `Plain` widget of a size in a state.
    fn overlay(w: u32, h: u32, state: VisualState) -> Vec<PaintCall> {
        let mut widget = Plain {
            core: WidgetCore::new(point(0, 0), crate::geometry::size(w, h)),
        };
        let mut p = RecordingPainter::default();

        widget.set_state(state);
        state_overlay(&mut p, &widget);
        p.calls
    }

    /// The four dotted edges of an outline 2 px inside a 40 x 20 widget.
    fn edges(color: Color) -> Vec<PaintCall> {
        [
            Rect::new(2, 2, 36, 1),
            Rect::new(2, 17, 36, 1),
            Rect::new(2, 2, 1, 16),
            Rect::new(37, 2, 1, 16),
        ]
        .map(|r| PaintCall::DitherOverlay(r, color))
        .to_vec()
    }

    #[test]
    fn state_overlay_draws_nothing_for_the_normal_state() {
        assert!(overlay(40, 20, VisualState::empty()).is_empty());
        assert!(overlay(40, 20, VisualState::CHECKED | VisualState::HOVERED).is_empty());
    }

    #[test]
    fn state_overlay_dims_disabled_widgets_last() {
        let calls = overlay(40, 20, VisualState::DISABLED | VisualState::FOCUSED);

        assert_eq!(
            calls.last(),
            Some(&PaintCall::DitherOverlay(
                Rect::new(0, 0, 40, 20),
                Color::WHITE
            ))
        );
        assert_eq!(calls.len(), 5, "four focus edges, then the dim");
    }

    #[test]
    fn the_focus_outline_is_two_pixels_inside_and_white_while_pressed() {
        assert_eq!(overlay(40, 20, VisualState::FOCUSED), edges(Color::BLACK));
        assert_eq!(
            overlay(40, 20, VisualState::FOCUSED | VisualState::PRESSED),
            edges(Color::WHITE)
        );
        // `CHECKED` alone does not mean the widget is drawn inverted.
        assert_eq!(
            overlay(40, 20, VisualState::FOCUSED | VisualState::CHECKED),
            edges(Color::BLACK)
        );
    }

    #[test]
    fn state_overlay_draws_an_indeterminate_bar() {
        assert_eq!(
            overlay(40, 20, VisualState::INDETERMINATE),
            vec![PaintCall::DitherOverlay(
                Rect::new(1, 10, 38, 1),
                Color::BLACK
            )]
        );
    }

    #[test]
    fn state_overlay_ignores_empty_and_tiny_surfaces() {
        assert!(overlay(0, 10, VisualState::DISABLED).is_empty());
        assert!(overlay(2, 2, VisualState::FOCUSED | VisualState::INDETERMINATE).is_empty());
        assert!(overlay(4, 20, VisualState::FOCUSED).is_empty());
    }

    #[test]
    fn framed_focus_rect_leaves_a_gap_after_the_frame() {
        let size = Size::new(40, 20);

        assert_eq!(framed_focus_rect(size, 0), Some(Rect::new(2, 2, 36, 16)));
        assert_eq!(framed_focus_rect(size, 1), Some(Rect::new(2, 2, 36, 16)));
        assert_eq!(framed_focus_rect(size, 2), Some(Rect::new(3, 3, 34, 14)));
        assert_eq!(framed_focus_rect(size, u8::MAX), None);
    }

    #[test]
    fn fill_records_one_call() {
        let mut p = RecordingPainter::default();
        fill(&mut p, Color::RED);
        assert_eq!(p.calls, vec![PaintCall::Fill(Color::RED)]);
    }

    #[test]
    fn border_insets_each_ring() {
        let mut p = RecordingPainter::default();
        border(&mut p, Size::new(10, 10), Color::BLUE, 2);
        assert_eq!(
            p.calls,
            vec![
                PaintCall::Rect(Rect::new(0, 0, 10, 10), Color::BLUE),
                PaintCall::Rect(Rect::new(1, 1, 8, 8), Color::BLUE),
            ]
        );
    }

    /// A recording painter that knows one 10 by 8 image, `face.png`.
    fn with_face() -> RecordingPainter {
        let mut p = RecordingPainter::default();

        p.images.insert("face.png".to_string(), Size::new(10, 8));
        p
    }

    /// The `(source, bounds)` of every image part drawn.
    fn parts(p: &RecordingPainter) -> Vec<(Rect, Rect)> {
        p.calls
            .iter()
            .filter_map(|call| match call {
                PaintCall::ImagePart(path, Some(source), bounds) if path == "face.png" => {
                    Some((*source, *bounds))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn nine_slice_keeps_the_corners_and_stretches_the_rest() {
        let mut p = with_face();
        let slice = NineSlice::new("face.png", 3).with_margins(3, 2, 4, 1);

        nine_slice(&mut p, &slice, Rect::new(5, 6, 40, 20)).unwrap();

        assert_eq!(
            parts(&p),
            vec![
                (Rect::new(0, 0, 3, 2), Rect::new(5, 6, 3, 2)),
                (Rect::new(3, 0, 3, 2), Rect::new(8, 6, 33, 2)),
                (Rect::new(6, 0, 4, 2), Rect::new(41, 6, 4, 2)),
                (Rect::new(0, 2, 3, 5), Rect::new(5, 8, 3, 17)),
                (Rect::new(3, 2, 3, 5), Rect::new(8, 8, 33, 17)),
                (Rect::new(6, 2, 4, 5), Rect::new(41, 8, 4, 17)),
                (Rect::new(0, 7, 3, 1), Rect::new(5, 25, 3, 1)),
                (Rect::new(3, 7, 3, 1), Rect::new(8, 25, 33, 1)),
                (Rect::new(6, 7, 4, 1), Rect::new(41, 25, 4, 1)),
            ]
        );
    }

    #[test]
    fn nine_slice_with_no_margins_stretches_the_whole_image() {
        let mut p = with_face();

        nine_slice(
            &mut p,
            &NineSlice::new("face.png", 0),
            Rect::new(0, 0, 30, 30),
        )
        .unwrap();

        assert_eq!(
            parts(&p),
            vec![(Rect::new(0, 0, 10, 8), Rect::new(0, 0, 30, 30))]
        );
    }

    #[test]
    fn nine_slice_shrinks_its_corners_in_a_small_rectangle() {
        let mut p = with_face();

        nine_slice(
            &mut p,
            &NineSlice::new("face.png", 3),
            Rect::new(0, 0, 4, 4),
        )
        .unwrap();

        // No room for a middle: the four corners share the rectangle.
        assert_eq!(
            parts(&p),
            vec![
                (Rect::new(0, 0, 3, 3), Rect::new(0, 0, 2, 2)),
                (Rect::new(7, 0, 3, 3), Rect::new(2, 0, 2, 2)),
                (Rect::new(0, 5, 3, 3), Rect::new(0, 2, 2, 2)),
                (Rect::new(7, 5, 3, 3), Rect::new(2, 2, 2, 2)),
            ]
        );
    }

    #[test]
    fn nine_slice_margins_larger_than_the_image_are_cut_to_it() {
        let mut p = with_face();

        nine_slice(
            &mut p,
            &NineSlice::new("face.png", 50),
            Rect::new(0, 0, 20, 16),
        )
        .unwrap();

        assert_eq!(
            parts(&p),
            vec![
                (Rect::new(0, 0, 5, 4), Rect::new(0, 0, 5, 4)),
                (Rect::new(5, 0, 5, 4), Rect::new(15, 0, 5, 4)),
                (Rect::new(0, 4, 5, 4), Rect::new(0, 12, 5, 4)),
                (Rect::new(5, 4, 5, 4), Rect::new(15, 12, 5, 4)),
            ]
        );
    }

    #[test]
    fn nine_slice_draws_nothing_for_a_missing_image_or_an_empty_rectangle() {
        let mut p = with_face();

        assert!(matches!(
            nine_slice(
                &mut p,
                &NineSlice::new("gone.png", 2),
                Rect::new(0, 0, 9, 9)
            ),
            Err(Error::Image { .. })
        ));
        assert!(
            nine_slice(
                &mut p,
                &NineSlice::new("face.png", 2),
                Rect::new(0, 0, 0, 9)
            )
            .is_ok()
        );
        assert!(p.calls.is_empty());
    }

    #[test]
    fn border_zero_width_draws_nothing() {
        let mut p = RecordingPainter::default();
        border(&mut p, Size::new(10, 10), Color::BLUE, 0);
        assert!(p.calls.is_empty());
    }

    #[test]
    fn border_stops_when_it_covers_the_surface() {
        let mut p = RecordingPainter::default();
        border(&mut p, Size::new(4, 10), Color::BLUE, 9);
        assert_eq!(p.calls.len(), 2);
    }

    #[test]
    fn empty_text_or_zero_width_draws_nothing() {
        let mut p = RecordingPainter::default();
        let s = style(TextJustify::Left);
        assert_eq!(
            text(
                &mut p,
                Rect::new(0, 0, 50, 20),
                &s,
                Color::BLACK,
                "",
                Truncate::End
            )
            .size,
            Size::new(0, 0)
        );
        assert_eq!(
            text(
                &mut p,
                Rect::new(0, 0, 0, 20),
                &s,
                Color::BLACK,
                "hi",
                Truncate::End
            )
            .size,
            Size::new(0, 0)
        );
        assert!(p.calls.is_empty());
    }

    #[test]
    fn text_is_recorded() {
        let mut p = RecordingPainter::default();
        let s = style(TextJustify::Left);
        let drawn = text(
            &mut p,
            Rect::new(0, 0, 100, 20),
            &s,
            Color::WHITE,
            "hi",
            Truncate::End,
        );
        assert_ne!(drawn.size, Size::new(0, 0));
        assert!(!drawn.truncated, "text that fits is drawn unchanged");
        assert_eq!(
            p.calls,
            vec![PaintCall::Text(
                Rect::new(0, 0, 100, 20),
                String::from("hi"),
                Color::WHITE
            )]
        );
    }

    #[test]
    fn align_text_justifies_and_centers() {
        let bounds = Rect::new(10, 20, 100, 40);
        let t = Size::new(30, 10);
        assert_eq!(
            align_text(bounds, t, TextJustify::Left),
            Rect::new(10, 35, 30, 10)
        );
        assert_eq!(
            align_text(bounds, t, TextJustify::Right),
            Rect::new(80, 35, 30, 10)
        );
        assert_eq!(
            align_text(bounds, t, TextJustify::Center),
            Rect::new(45, 35, 30, 10)
        );
    }

    #[test]
    fn align_text_swaps_the_ends_while_painting_right_to_left() {
        let bounds = Rect::new(10, 20, 100, 40);
        let t = Size::new(30, 10);

        with_painting_direction(true, || {
            assert!(painting_rtl());
            assert_eq!(
                align_text(bounds, t, TextJustify::Leading),
                Rect::new(80, 35, 30, 10)
            );
            assert_eq!(
                align_text(bounds, t, TextJustify::Trailing),
                Rect::new(10, 35, 30, 10)
            );
            assert_eq!(
                align_text(bounds, t, TextJustify::Center),
                Rect::new(45, 35, 30, 10)
            );
        });

        assert!(!painting_rtl());
        assert_eq!(TextJustify::Left, TextJustify::Leading);
        assert_eq!(TextJustify::Right, TextJustify::Trailing);
    }

    #[test]
    fn align_text_top_aligns_when_too_tall() {
        let bounds = Rect::new(0, 5, 100, 10);
        assert_eq!(
            align_text(bounds, Size::new(20, 30), TextJustify::Left),
            Rect::new(0, 5, 20, 30)
        );
    }

    #[test]
    fn cache_policy_defaults_to_texture_cache() {
        assert_eq!(CachePolicy::default(), CachePolicy::TextureCache);
    }

    /// Draws `msg` in a 50-pixel-wide box (ten characters at 5 pixels each) and returns what the
    /// painter recorded, plus whether the text was shortened.
    fn drawn_text(msg: &str, mode: Truncate) -> (String, bool) {
        let mut p = RecordingPainter::default();
        let s = style(TextJustify::Left);
        let drawn = text(&mut p, Rect::new(0, 0, 50, 20), &s, Color::BLACK, msg, mode);
        let recorded = match p.calls.first() {
            Some(PaintCall::Text(_, t, _)) => t.clone(),
            _ => String::new(),
        };

        (recorded, drawn.truncated)
    }

    #[test]
    fn text_that_fits_is_unchanged_in_every_mode() {
        for mode in [
            Truncate::None,
            Truncate::End,
            Truncate::Start,
            Truncate::Middle,
        ] {
            assert_eq!(
                drawn_text("0123456789", mode),
                (String::from("0123456789"), false)
            );
        }
    }

    #[test]
    fn end_start_and_middle_cut_with_an_ellipsis() {
        let msg = "Quarterly report.txt";

        assert_eq!(
            drawn_text(msg, Truncate::End),
            (String::from("Quarterly\u{2026}"), true)
        );
        assert_eq!(
            drawn_text(msg, Truncate::Start),
            (String::from("\u{2026}eport.txt"), true)
        );
        assert_eq!(
            drawn_text(msg, Truncate::Middle),
            (String::from("Quart\u{2026}.txt"), true)
        );
    }

    #[test]
    fn none_leaves_long_text_for_the_backend_to_clip() {
        assert_eq!(
            drawn_text("Quarterly report.txt", Truncate::None),
            (String::from("Quarterly report.txt"), false)
        );
    }

    #[test]
    fn truncated_text_never_overflows() {
        let mut measure = |s: &str| s.chars().count() as u32 * 5;

        for mode in [Truncate::End, Truncate::Start, Truncate::Middle] {
            for width in 0..60 {
                let cut = fit_text("The quick brown fox jumps", width, mode, &mut measure).unwrap();
                assert!(measure(&cut) <= width, "{mode:?} at {width}: {cut:?}");
            }
        }
    }

    #[test]
    fn a_width_too_small_for_the_ellipsis_draws_nothing() {
        let mut p = RecordingPainter::default();
        let s = style(TextJustify::Left);
        let drawn = text(
            &mut p,
            Rect::new(0, 0, 4, 20),
            &s,
            Color::BLACK,
            "hello",
            Truncate::End,
        );

        assert!(drawn.truncated);
        assert_eq!(drawn.size, Size::new(0, 0));
        assert!(p.calls.is_empty());
    }

    #[test]
    fn cuts_fall_on_grapheme_boundaries() {
        // "e" + combining acute, a flag (two scalars), and a family emoji (a ZWJ sequence).
        let msg = "e\u{301}e\u{301}e\u{301}\u{1F1FA}\u{1F1F8}\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}ab";
        let mut by_graphemes = |s: &str| s.graphemes(true).count() as u32;

        for mode in [Truncate::End, Truncate::Start, Truncate::Middle] {
            let cut = fit_text(msg, 4, mode, &mut by_graphemes).unwrap();
            assert_eq!(cut.graphemes(true).count(), 4, "{mode:?}: {cut:?}");
        }

        let end = fit_text(msg, 4, Truncate::End, &mut by_graphemes).unwrap();
        assert_eq!(end, "e\u{301}e\u{301}e\u{301}\u{2026}");
    }

    #[test]
    fn text_with_a_newline_is_not_truncated() {
        let mut measure = |s: &str| s.chars().count() as u32 * 5;

        assert_eq!(
            fit_text("a long first line\nb", 10, Truncate::End, &mut measure),
            None
        );
    }

    #[test]
    fn end_is_the_default_mode() {
        assert_eq!(Truncate::default(), Truncate::End);
    }

    /// Five pixels per character, like the recording painter at font size 10.
    fn five(s: &str) -> u32 {
        s.chars().count() as u32 * 5
    }

    #[test]
    fn word_wrap_breaks_at_spaces_and_reflows() {
        let msg = "the quick brown fox jumps";
        let (wide, _) = wrap_text(msg, 100, Wrap::Word, None, &mut five);
        let (narrow, _) = wrap_text(msg, 50, Wrap::Word, None, &mut five);

        assert_eq!(wide, vec!["the quick brown fox", "jumps"]);
        assert_eq!(narrow, vec!["the quick", "brown fox", "jumps"]);
        assert!(narrow.iter().all(|l| five(l) <= 50));
    }

    #[test]
    fn explicit_newlines_are_kept_and_blank_lines_stay() {
        let (lines, _) = wrap_text("a\n\nb c", 100, Wrap::Word, None, &mut five);

        assert_eq!(lines, vec!["a", "", "b c"]);
    }

    #[test]
    fn a_word_wider_than_the_width_is_broken() {
        let (lines, _) = wrap_text("abcdefghij kl", 20, Wrap::Word, None, &mut five);

        assert_eq!(lines, vec!["abcd", "efgh", "ij", "kl"]);
    }

    #[test]
    fn anywhere_breaks_between_graphemes() {
        let (lines, _) = wrap_text("abcdefghij", 25, Wrap::Anywhere, None, &mut five);

        assert_eq!(lines, vec!["abcde", "fghij"]);

        let (lines, _) = wrap_text(
            "e\u{301}e\u{301}e\u{301}",
            5,
            Wrap::Anywhere,
            None,
            &mut |s| s.graphemes(true).count() as u32 * 5,
        );

        assert_eq!(
            lines,
            vec!["e\u{301}", "e\u{301}", "e\u{301}"],
            "accents stay with their letter"
        );
    }

    #[test]
    fn max_lines_cuts_the_last_line_with_an_ellipsis() {
        let (lines, cut) = wrap_text(
            "the quick brown fox jumps",
            50,
            Wrap::Word,
            Some(2),
            &mut five,
        );

        assert!(cut);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], "the quick");
        assert_eq!(lines[1], "brown fox\u{2026}");
        assert!(lines.iter().all(|l| five(l) <= 50));

        let (lines, cut) = wrap_text("a\nb", 100, Wrap::Word, Some(1), &mut five);

        assert!(cut, "an explicit break past the limit also cuts");
        assert_eq!(lines, vec!["a\u{2026}"]);

        let (_, cut) = wrap_text("a b", 100, Wrap::Word, Some(2), &mut five);

        assert!(!cut, "text that fits is not cut");
    }

    #[test]
    fn paragraph_aligns_each_line_and_reports_height() {
        let mut p = RecordingPainter::default();
        let s = style(TextJustify::Right);
        let drawn = paragraph(
            &mut p,
            Rect::new(0, 0, 50, 40),
            &s,
            Color::BLACK,
            "the quick brown fox",
            Wrap::Word,
            None,
        );

        assert_eq!(drawn.size.h, 20, "two lines of ten pixels");
        assert!(!drawn.truncated);
        assert_eq!(
            p.calls,
            vec![
                PaintCall::Text(
                    Rect::new(0, 10, 50, 10),
                    String::from("the quick"),
                    Color::BLACK
                ),
                PaintCall::Text(
                    Rect::new(0, 20, 50, 10),
                    String::from("brown fox"),
                    Color::BLACK
                ),
            ],
            "each line gets its own rectangle, so the justification applies per line"
        );
    }

    #[test]
    fn paragraph_skips_lines_below_the_bounds() {
        let mut p = RecordingPainter::default();
        let s = style(TextJustify::Left);

        paragraph(
            &mut p,
            Rect::new(0, 0, 50, 15),
            &s,
            Color::BLACK,
            "a\nb\nc",
            Wrap::Word,
            None,
        );

        assert_eq!(
            p.calls.len(),
            2,
            "lines at y 0 and 10 start inside; y 20 does not"
        );
    }

    #[test]
    fn height_for_width_grows_as_the_width_shrinks() {
        let mut p = RecordingPainter::default();
        let s = style(TextJustify::Left);
        let msg = "the quick brown fox jumps";

        assert_eq!(height_for_width(&mut p, &s, msg, 100, Wrap::Word, None), 20);
        assert_eq!(height_for_width(&mut p, &s, msg, 50, Wrap::Word, None), 30);
        assert_eq!(
            height_for_width(&mut p, &s, msg, 50, Wrap::Word, Some(2)),
            20
        );
        assert_eq!(height_for_width(&mut p, &s, "", 50, Wrap::Word, None), 0);
    }

    #[test]
    fn a_marker_is_removed_and_the_character_after_it_is_the_mnemonic() {
        assert_eq!(parse_mnemonic("_Save"), ("Save".to_string(), Some(0)));
        assert_eq!(parse_mnemonic("Save _as"), ("Save as".to_string(), Some(5)));
        assert_eq!(parse_mnemonic("Plain"), ("Plain".to_string(), None));
    }

    #[test]
    fn a_double_underscore_is_a_literal_underscore() {
        assert_eq!(parse_mnemonic("a__b"), ("a_b".to_string(), None));
        assert_eq!(parse_mnemonic("__x _y"), ("_x y".to_string(), Some(3)));
    }

    #[test]
    fn a_stray_marker_marks_nothing() {
        assert_eq!(parse_mnemonic("end_"), ("end".to_string(), None));
        assert_eq!(parse_mnemonic("a _ b"), ("a  b".to_string(), None));
    }

    #[test]
    fn only_the_first_marker_counts() {
        assert_eq!(
            parse_mnemonic("_One _two"),
            ("One two".to_string(), Some(0))
        );
    }

    #[test]
    fn mnemonics_are_lowercased_and_may_be_multibyte() {
        assert_eq!(mnemonic_of("_Save"), Some('s'));
        assert_eq!(mnemonic_of("Caf_é"), Some('é'));
        assert_eq!(mnemonic_of("Save"), None);
        assert_eq!(mnemonic_of(""), None);
    }

    #[test]
    fn text_with_mnemonic_draws_the_label_without_its_marker_and_underlines_the_letter() {
        let mut p = RecordingPainter::default();
        let drawn = text_with_mnemonic(
            &mut p,
            Rect::new(0, 0, 100, 20),
            &style(TextJustify::Left),
            Color::BLACK,
            "_Save",
            Truncate::None,
        );

        assert!(drawn.size.w > 0);
        assert!(
            p.calls
                .iter()
                .any(|c| matches!(c, PaintCall::Text(_, t, _) if t == "Save"))
        );
        assert_eq!(
            p.calls
                .iter()
                .filter(|c| matches!(c, PaintCall::FillRect(r, _) if r.h == 1))
                .count(),
            1
        );
    }

    #[test]
    fn text_without_a_mnemonic_draws_no_underline() {
        let mut p = RecordingPainter::default();

        text(
            &mut p,
            Rect::new(0, 0, 100, 20),
            &style(TextJustify::Left),
            Color::BLACK,
            "Save",
            Truncate::None,
        );

        assert!(!p.calls.iter().any(|c| matches!(c, PaintCall::FillRect(..))));
    }

    #[test]
    fn a_mnemonic_cut_off_by_truncation_is_not_underlined() {
        let mut p = RecordingPainter::default();

        text_with_mnemonic(
            &mut p,
            Rect::new(0, 0, 30, 20),
            &style(TextJustify::Left),
            Color::BLACK,
            "Some long labe_l",
            Truncate::End,
        );

        assert!(!p.calls.iter().any(|c| matches!(c, PaintCall::FillRect(..))));
    }

    #[test]
    fn text_draws_underscores_as_themselves() {
        let mut p = RecordingPainter::default();

        text(
            &mut p,
            Rect::new(0, 0, 200, 20),
            &style(TextJustify::Left),
            Color::BLACK,
            "SAVE_FAILED __x",
            Truncate::None,
        );

        assert!(
            p.calls
                .iter()
                .any(|c| matches!(c, PaintCall::Text(_, t, _) if t == "SAVE_FAILED __x"))
        );
        assert!(!p.calls.iter().any(|c| matches!(c, PaintCall::FillRect(..))));
    }
}
