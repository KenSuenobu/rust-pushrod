// SDL3 Backend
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

//! # SDL3 backend
//!
//! The `SDL3` [`Painter`]: draws with `SDL3` into the canvas it wraps.  The `WidgetCache` points
//! the canvas at a `Widget`'s own GPU texture while the `Widget` is invalidated, so each `Widget`
//! paints into its own texture only when it changes, and frames are blits of cached textures.
//! This is the only module (with the engine, caches, and font renderer) that touches `SDL3` types
//! for drawing.
//!
//! On a high-DPI window the painter is given the window's scale factor
//! ([`Sdl3Painter::with_scale`]): every logical coordinate is converted to physical pixels, text
//! is rasterized at the scaled font size, and one-pixel lines become whole physical pixels thick
//! (see [`crate::scale`]).  At 1x every call draws exactly as it would without scaling.

use crate::alpha::premultiply;
use crate::font::FontCache;
use crate::image_cache::{ImageCache, packed_pixels};
use crate::mesh::MeshTextures;
use crate::scale::{diagonal_offsets, dither_cells, outline_bars, scaled_font_size, straight_line};
use pushrod::color::{Color, FontStyle};
use pushrod::error::Error;
use pushrod::geometry::{
    Point, Rect, Size, sanitize_scale, stroke_width, to_logical_length, to_physical,
    to_physical_point,
};
use pushrod::paint::{self, CachePolicy, MeshTexture, MeshVertex, Painter, TextStyle};
use sdl3::pixels::PixelFormat;
use sdl3::pixels::{Color as SdlColor, FColor};
use sdl3::rect::Rect as SdlRect;
use sdl3::render::{BlendMode, Canvas, FPoint, FRect, Vertex, VertexIndices};
use sdl3::ttf::FontStyle as SdlFontStyle;
use sdl3::video::Window;

/// Converts a Pushrod [`Color`] to an `SDL3` color.
///
/// # Arguments
///
/// * `c` - The color.
///
/// # Returns
///
/// The `SDL3` color.
pub fn to_sdl_color(c: Color) -> SdlColor {
    SdlColor::RGBA(c.r, c.g, c.b, c.a)
}

/// Converts a Pushrod [`Color`] to the floating-point color `SDL3` gives mesh corners, each
/// channel from `0.0` to `1.0`.
///
/// # Arguments
///
/// * `c` - The color.
///
/// # Returns
///
/// The `SDL3` color.
fn to_sdl_fcolor(c: Color) -> FColor {
    let channel = |v: u8| f32::from(v) / 255.0;

    FColor {
        r: channel(c.r),
        g: channel(c.g),
        b: channel(c.b),
        a: channel(c.a),
    }
}

/// Converts a Pushrod [`Rect`] to an `SDL3` rectangle of whole pixels, used for clipping and
/// reading pixels.
///
/// # Arguments
///
/// * `r` - The rectangle.
///
/// # Returns
///
/// The `SDL3` rectangle.
pub fn to_sdl_rect(r: Rect) -> SdlRect {
    SdlRect::new(r.x, r.y, r.w, r.h)
}

/// Converts a Pushrod [`Rect`] to the floating-point rectangle `SDL3` draws with.
///
/// # Arguments
///
/// * `r` - The rectangle.
///
/// # Returns
///
/// The `SDL3` rectangle.
pub fn to_sdl_frect(r: Rect) -> FRect {
    FRect::new(r.x as f32, r.y as f32, r.w as f32, r.h as f32)
}

/// Converts a Pushrod [`Point`] to the floating-point point `SDL3` draws with.
///
/// # Arguments
///
/// * `p` - The point.
///
/// # Returns
///
/// The `SDL3` point.
fn to_sdl_fpoint(p: Point) -> FPoint {
    FPoint::new(p.x as f32, p.y as f32)
}

/// Converts a Pushrod [`FontStyle`] to an `SDL3_ttf` font style.
///
/// # Arguments
///
/// * `s` - The font style.
///
/// # Returns
///
/// The `SDL3_ttf` style; the flag bits are the same.
pub fn to_sdl_font_style(s: FontStyle) -> SdlFontStyle {
    SdlFontStyle::from_bits_truncate(s.bits() as _)
}

/// The farthest a mesh corner may be from the surface, in physical pixels, before it is pulled
/// in: the same limit as the headless rasterizer's.
const MESH_FAR: f32 = 16_777_216.0;

/// The `SDL3` [`Painter`], drawing into a canvas (usually targeting a `Widget`'s texture).
pub struct Sdl3Painter<'a> {
    canvas: &'a mut Canvas<Window>,
    fonts: &'a mut FontCache,
    images: Option<&'a mut ImageCache>,
    /// The window's mesh textures; without them every mesh call that names a texture fails.
    meshes: Option<&'a mut MeshTextures>,
    errors: Vec<Error>,
    /// Physical pixels per logical pixel.
    scale: f32,
    /// Whether part of the surface is transparent, so it must be blended when composed.
    see_through: bool,
    /// Whether the canvas is a `Widget`'s own texture, composed over its parent afterward.
    layered: bool,
}

impl<'a> std::fmt::Debug for Sdl3Painter<'a> {
    /// Formats the value for debugging.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sdl3Painter").finish_non_exhaustive()
    }
}

impl Sdl3Painter<'_> {
    /// The cache policy of the `SDL3` backend: per-widget GPU textures.
    pub const CACHE_POLICY: CachePolicy = CachePolicy::TextureCache;
}

impl<'a> Sdl3Painter<'a> {
    /// Creates a painter.
    ///
    /// # Arguments
    ///
    /// * `canvas` - The canvas to draw into.
    /// * `fonts` - The font cache used to render text.
    ///
    /// # Returns
    ///
    /// The new `Sdl3Painter`.
    pub fn new(canvas: &'a mut Canvas<Window>, fonts: &'a mut FontCache) -> Self {
        Self {
            canvas,
            fonts,
            images: None,
            meshes: None,
            errors: Vec::new(),
            scale: 1.0,
            see_through: false,
            layered: false,
        }
    }

    /// Marks the canvas as a `Widget`'s own texture, composed over its parent afterward: a
    /// [`Painter::fill`] with a color that is not opaque then leaves the surface transparent,
    /// with premultiplied alpha, instead of replacing the pixels' color.
    ///
    /// # Returns
    ///
    /// The painter, for chaining.
    #[must_use]
    pub(crate) fn layered(mut self) -> Self {
        self.layered = true;
        self
    }

    /// Returns whether the surface has transparent pixels, from [`Painter::erase_rect`] or a
    /// transparent [`Painter::fill`], and so must be blended onto what is beneath it.
    ///
    /// # Returns
    ///
    /// `true` once anything was made transparent.
    pub(crate) fn is_see_through(&self) -> bool {
        self.see_through
    }

    /// Sets the scale factor: how many physical pixels of the canvas make one logical pixel.
    ///
    /// # Arguments
    ///
    /// * `scale` - The window's scale factor; an unusable value (zero, negative, not finite)
    ///   reads as `1.0`.
    ///
    /// # Returns
    ///
    /// The painter, for chaining.
    #[must_use]
    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale = sanitize_scale(scale);
        self
    }

    /// Returns whether the painter draws at 1x, where logical and physical pixels are the same.
    ///
    /// # Returns
    ///
    /// `true` at a scale factor of exactly `1.0`.
    fn is_unscaled(&self) -> bool {
        self.scale == 1.0
    }

    /// Returns a text style whose font is rasterized at physical resolution.
    ///
    /// # Arguments
    ///
    /// * `style` - The style the `Widget` asked for.
    ///
    /// # Returns
    ///
    /// The style with its font size multiplied by the scale.
    fn physical_style(&self, style: &TextStyle) -> TextStyle {
        let mut scaled = style.clone();

        scaled.font = style
            .font
            .with_size(scaled_font_size(style.font.size(), self.scale));
        scaled
    }

    /// Sets the color of the next drawing call.  On a see-through texture, a color written
    /// without blending is premultiplied, as every pixel of that texture is.
    ///
    /// # Arguments
    ///
    /// * `color` - A straight-alpha color.
    fn set_color(&mut self, color: Color) {
        let raw = self.layered && self.see_through && self.canvas.blend_mode() == BlendMode::None;
        let color = if raw { premultiply(color) } else { color };

        self.canvas.set_draw_color(to_sdl_color(color));
    }

    /// Returns which of `cells` lie over a pixel that something was drawn on.
    ///
    /// # Arguments
    ///
    /// * `area` - The physical rectangle holding every cell.
    /// * `cells` - Physical rectangles; each is judged by its top-left pixel.
    ///
    /// # Returns
    ///
    /// The painted cells.
    ///
    /// # Errors
    ///
    /// Returns the `SDL3` message if the pixels cannot be read.
    fn painted_cells(&mut self, area: Rect, cells: Vec<Rect>) -> Result<Vec<Rect>, String> {
        let pixels = self
            .canvas
            .read_pixels(to_sdl_rect(area))
            .and_then(|surface| surface.convert_format(PixelFormat::RGBA32))
            .map(|surface| packed_pixels(&surface, 4))
            .map_err(|e| e.to_string())?;
        let alpha = |cell: &Rect| {
            let (x, y) = ((cell.x - area.x) as usize, (cell.y - area.y) as usize);

            pixels
                .get((y * area.w as usize + x) * 4 + 3)
                .copied()
                .unwrap_or(0)
        };

        Ok(cells.into_iter().filter(|c| alpha(c) > 0).collect())
    }

    /// Fills physical rectangles with a color, recording any failure.
    ///
    /// # Arguments
    ///
    /// * `rects` - The rectangles, in physical pixels.
    /// * `color` - The fill color.
    fn fill_physical(&mut self, rects: &[Rect], color: Color) {
        let rects: Vec<FRect> = rects.iter().map(|r| to_sdl_frect(*r)).collect();

        self.set_color(color);
        let result = self.canvas.fill_rects(&rects);

        self.check(result);
    }

    /// Gives the painter the shared image cache used by [`Painter::image_size`] and
    /// [`Painter::image_part`].  Without one those calls fail with [`Error::Image`].
    ///
    /// # Arguments
    ///
    /// * `images` - The cache shared by every `Widget`.
    ///
    /// # Returns
    ///
    /// The painter, for chaining.
    #[must_use]
    pub fn with_images(mut self, images: &'a mut ImageCache) -> Self {
        self.images = Some(images);
        self
    }

    /// Gives the painter the window's mesh textures, which [`Painter::create_mesh_texture`] and
    /// the other mesh calls use.  Without them those calls fail with [`Error::Texture`].
    ///
    /// # Arguments
    ///
    /// * `meshes` - The textures, kept by the backend across paints.
    ///
    /// # Returns
    ///
    /// The painter, for chaining.
    #[must_use]
    pub(crate) fn with_mesh_textures(mut self, meshes: &'a mut MeshTextures) -> Self {
        self.meshes = Some(meshes);
        self
    }

    /// Returns the window's mesh textures.
    ///
    /// # Returns
    ///
    /// The textures.
    ///
    /// # Errors
    ///
    /// [`Error::Texture`] if the painter was given none.
    fn mesh_textures(&mut self) -> Result<&mut MeshTextures, Error> {
        self.meshes
            .as_deref_mut()
            .ok_or_else(|| Error::texture("this painter has no mesh textures"))
    }

    /// Removes and returns the drawing failures since the last call.
    ///
    /// The [`Painter`] methods return nothing for shape and text drawing, so a failure is
    /// recorded here and the drawing is skipped.  The backend reports the errors to the engine as
    /// [`EngineEvent::Error`](pushrod::event::EngineEvent::Error).
    ///
    /// # Returns
    ///
    /// The errors, in the order they happened; empty if drawing succeeded.
    pub fn take_errors(&mut self) -> Vec<Error> {
        std::mem::take(&mut self.errors)
    }

    /// Records a failed drawing call as a texture error.
    ///
    /// # Arguments
    ///
    /// * `result` - What `SDL3` returned.
    fn check(&mut self, result: Result<(), sdl3::Error>) {
        if let Err(error) = result {
            self.errors.push(Error::texture(error.to_string()));
        }
    }
}

impl Painter for Sdl3Painter<'_> {
    /// Returns the `SDL3` backend's cache policy.
    ///
    /// # Returns
    ///
    /// [`CachePolicy::TextureCache`].
    fn cache_policy(&self) -> CachePolicy {
        Self::CACHE_POLICY
    }

    /// Returns the scale factor the painter draws at.
    ///
    /// # Returns
    ///
    /// Physical pixels per logical pixel; `1.0` unless [`Sdl3Painter::with_scale`] set one.
    fn scale_factor(&self) -> f32 {
        self.scale
    }

    /// Fills the whole canvas.  On a `Widget`'s texture, a color that is not opaque lets what
    /// is beneath the `Widget` show through.
    ///
    /// # Arguments
    ///
    /// * `color` - The fill color.
    fn fill(&mut self, color: Color) {
        if self.layered && color.a < 255 {
            self.see_through = true;
        }

        self.set_color(color);
        self.canvas.clear();
    }

    /// Fills a rectangle.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `color` - The fill color.
    fn fill_rect(&mut self, bounds: Rect, color: Color) {
        self.set_color(color);
        let result = self
            .canvas
            .fill_rect(to_sdl_frect(to_physical(bounds, self.scale)));

        self.check(result);
    }

    /// Makes a rectangle transparent, and marks the surface as needing to be blended.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    fn erase_rect(&mut self, bounds: Rect) {
        self.see_through = true;
        self.fill_rect(bounds, Color::RGBA(0, 0, 0, 0));
    }

    /// Draws a rectangle outline.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `color` - The line color.
    fn rect(&mut self, bounds: Rect, color: Color) {
        if !self.is_unscaled() {
            let bars = outline_bars(to_physical(bounds, self.scale), stroke_width(self.scale));

            self.fill_physical(&bars, color);

            return;
        }

        self.set_color(color);
        let result = self.canvas.draw_rect(to_sdl_frect(bounds));

        self.check(result);
    }

    /// Draws a line.
    ///
    /// # Arguments
    ///
    /// * `from` - The start point.
    /// * `to` - The end point.
    /// * `color` - The line color.
    fn line(&mut self, from: Point, to: Point, color: Color) {
        if !self.is_unscaled() {
            if let Some(bar) = straight_line(from, to, self.scale) {
                self.fill_physical(&[bar], color);

                return;
            }

            let (a, b) = (
                to_physical_point(from, self.scale),
                to_physical_point(to, self.scale),
            );

            self.set_color(color);

            for offset in diagonal_offsets(a, b, self.scale) {
                let result = self.canvas.draw_line(
                    to_sdl_fpoint(Point::new(a.x + offset.x, a.y + offset.y)),
                    to_sdl_fpoint(Point::new(b.x + offset.x, b.y + offset.y)),
                );

                self.check(result);
            }

            return;
        }

        self.set_color(color);
        let result = self
            .canvas
            .draw_line(to_sdl_fpoint(from), to_sdl_fpoint(to));

        self.check(result);
    }

    /// Draws text by copying glyphs from the font cache's atlas into the canvas.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle to draw within.
    /// * `style` - The font and alignment.
    /// * `color` - The text color.
    /// * `msg` - The text.
    ///
    /// # Returns
    ///
    /// The size of the text drawn; zero if the font could not be loaded or the text could not be
    /// drawn (the failure is recorded, see [`Sdl3Painter::take_errors`]).
    fn text(&mut self, bounds: Rect, style: &TextStyle, color: Color, msg: &str) -> Size {
        let scale = self.scale;
        let style = &self.physical_style(style);
        let bounds = to_physical(bounds, scale);
        let block = match self.fonts.layout(self.canvas, &style.font, msg, bounds.w) {
            Ok(block) => block,
            Err(error) => {
                self.errors.push(error);

                return Size::new(0, 0);
            }
        };
        let text_size = block.size;
        let dest = paint::align_text(bounds, text_size, style.justification);

        if let Err(error) = self.fonts.draw(
            self.canvas,
            &block,
            Point::new(dest.x, dest.y),
            to_sdl_color(color),
        ) {
            self.errors.push(error);
        }

        Size::new(
            to_logical_length(text_size.w, scale),
            to_logical_length(text_size.h, scale),
        )
    }

    /// Returns the height of one line, as the font cache lays out a single line.
    ///
    /// # Arguments
    ///
    /// * `style` - The font.
    ///
    /// # Returns
    ///
    /// The line height in pixels.
    ///
    ///
    /// Zero if the font cannot be loaded (the failure is recorded, see
    /// [`Sdl3Painter::take_errors`]).
    fn line_height(&mut self, style: &TextStyle) -> u32 {
        let style = self.physical_style(style);

        match self.fonts.layout(self.canvas, &style.font, "A", u32::MAX) {
            Ok(block) => to_logical_length(block.size.h, self.scale),
            Err(error) => {
                self.errors.push(error);

                0
            }
        }
    }

    /// Measures one line of text with the font cache, without drawing it.
    ///
    /// # Arguments
    ///
    /// * `style` - The font.
    /// * `msg` - The text.
    ///
    /// # Returns
    ///
    /// The width in pixels.
    ///
    ///
    /// Zero if the font cannot be loaded (the failure is recorded, see
    /// [`Sdl3Painter::take_errors`]).
    fn text_width(&mut self, style: &TextStyle, msg: &str) -> u32 {
        let style = self.physical_style(style);

        match self.fonts.layout(self.canvas, &style.font, msg, u32::MAX) {
            Ok(block) => to_logical_length(block.size.w, self.scale),
            Err(error) => {
                self.errors.push(error);

                0
            }
        }
    }

    /// Asks the font cache whether the font has a glyph.
    ///
    /// # Arguments
    ///
    /// * `style` - The font.
    /// * `c` - The character.
    ///
    /// # Returns
    ///
    /// `false` if the font has no glyph for `c`, or cannot be loaded (the failure is recorded,
    /// see [`Sdl3Painter::take_errors`]).
    fn has_glyph(&mut self, style: &TextStyle, c: char) -> bool {
        let style = self.physical_style(style);

        match self.fonts.has_glyph(&style.font, c) {
            Ok(found) => found,
            Err(error) => {
                self.errors.push(error);

                false
            }
        }
    }

    /// Draws an image file scaled to a rectangle.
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
    /// Returns [`Error::Image`] if the image cannot be loaded or copied, and
    /// [`Error::ImageTooLarge`] if it is over a limit.
    fn image(&mut self, path: &str, bounds: Rect) -> Result<(), Error> {
        let limits = self.images.as_deref().map(|images| images.limits());
        let texture = crate::ledger::track(crate::image_cache::load_texture(
            &self.canvas.texture_creator(),
            path,
            &limits.unwrap_or_default(),
            crate::image_cache::canvas_max_texture(self.canvas),
        ))?;
        let result = self.canvas.copy(
            &texture,
            None,
            to_sdl_frect(to_physical(bounds, self.scale)),
        );

        // SAFETY: the painter borrows the canvas whose renderer created the texture, so the
        // renderer is alive; the texture was created just above and is freed only here.
        unsafe { crate::ledger::destroy(texture) };

        result.map_err(|e| Error::image(path, e.to_string()))
    }

    /// Returns an image's size, loading it into the shared image cache on first use.  A failure
    /// is also recorded for the backend to report as an engine error event.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the image file.
    ///
    /// # Returns
    ///
    /// The image's size in pixels.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Image`] if there is no image cache or the file cannot be loaded.
    fn image_size(&mut self, path: &str) -> Result<Size, Error> {
        let result = match self.images.as_deref_mut() {
            Some(images) => images.load(self.canvas, path),
            None => Err(Error::image(path, "no image cache")),
        };

        if let Err(error) = &result {
            self.errors.push(error.clone());
        }

        result
    }

    /// Copies part of a cached image texture into a rectangle.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the image file.
    /// * `source` - The part of the image to copy, in image pixels; `None` copies all of it.
    /// * `bounds` - The rectangle to draw into.
    ///
    /// # Returns
    ///
    /// `Ok(())` once drawn.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Image`] if there is no image cache or the file cannot be loaded or drawn.
    fn image_part(&mut self, path: &str, source: Option<Rect>, bounds: Rect) -> Result<(), Error> {
        let Some(images) = self.images.as_deref_mut() else {
            return Err(Error::image(path, "no image cache"));
        };

        images.load(self.canvas, path)?;

        let texture = images
            .texture(path)
            .ok_or_else(|| Error::image(path, "image not cached"))?;

        self.canvas
            .copy(
                texture,
                source.map(to_sdl_frect),
                to_sdl_frect(to_physical(bounds, self.scale)),
            )
            .map_err(|e| Error::image(path, e.to_string()))
    }

    /// Copies an inverted copy of a cached image into a rectangle.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the image file.
    /// * `bounds` - The rectangle to draw into.
    ///
    /// # Returns
    ///
    /// `Ok(())` once drawn.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Image`] if there is no image cache or the file cannot be loaded or drawn.
    fn image_inverted(&mut self, path: &str, bounds: Rect) -> Result<(), Error> {
        let Some(images) = self.images.as_deref_mut() else {
            return Err(Error::image(path, "no image cache"));
        };

        images.load_inverted(self.canvas, path)?;

        let texture = images
            .texture_inverted(path)
            .ok_or_else(|| Error::image(path, "image not cached"))?;

        self.canvas
            .copy(texture, None, to_sdl_frect(to_physical(bounds, self.scale)))
            .map_err(|e| Error::image(path, e.to_string()))
    }

    /// Fills a rectangle with a checkerboard of two colors.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `first` - The corner pixel color.
    /// * `second` - The other color.
    fn dither(&mut self, bounds: Rect, first: Color, second: Color) {
        self.fill_rect(bounds, second);

        if !self.is_unscaled() {
            self.fill_physical(&dither_cells(bounds, self.scale), first);

            return;
        }

        let points: Vec<FPoint> = (0..bounds.h as i32)
            .flat_map(|y| {
                (0..bounds.w as i32)
                    .filter(move |x| (x + y) % 2 == 0)
                    .map(move |x| to_sdl_fpoint(Point::new(bounds.x + x, bounds.y + y)))
            })
            .collect();

        self.set_color(first);
        let result = self.canvas.draw_points(points.as_slice());

        self.check(result);
    }

    /// Blends a color over every other pixel of a rectangle, leaving the rest untouched.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `color` - The color to blend; its alpha sets the strength.
    fn dither_overlay(&mut self, bounds: Rect, color: Color) {
        if !self.is_unscaled() {
            self.canvas.set_blend_mode(BlendMode::Blend);
            self.fill_physical(&dither_cells(bounds, self.scale), color);
            self.canvas.set_blend_mode(BlendMode::None);

            return;
        }

        let points: Vec<FPoint> = (0..bounds.h as i32)
            .flat_map(|y| {
                (0..bounds.w as i32)
                    .filter(move |x| (x + y) % 2 == 0)
                    .map(move |x| to_sdl_fpoint(Point::new(bounds.x + x, bounds.y + y)))
            })
            .collect();

        self.canvas.set_blend_mode(BlendMode::Blend);
        self.set_color(color);
        let result = self.canvas.draw_points(points.as_slice());

        self.check(result);
        self.canvas.set_blend_mode(BlendMode::None);
    }

    /// Washes out what was drawn: a dither over every other pixel.  On a see-through surface
    /// only painted pixels are dithered, so the transparent parts stay clear.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `color` - The color to blend.
    fn wash(&mut self, bounds: Rect, color: Color) {
        if !(self.layered && self.see_through) {
            self.dither_overlay(bounds, color);

            return;
        }

        let area = to_physical(bounds, self.scale);

        match self.painted_cells(area, dither_cells(bounds, self.scale)) {
            Ok(cells) => {
                self.canvas.set_blend_mode(BlendMode::Blend);
                self.fill_physical(&cells, color);
                self.canvas.set_blend_mode(BlendMode::None);
            }
            Err(message) => self.errors.push(Error::texture(message)),
        }
    }

    /// Limits later drawing to a rectangle.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle, or `None` to remove the limit.
    fn clip(&mut self, bounds: Option<Rect>) {
        let scale = self.scale;

        self.canvas
            .set_clip_rect(bounds.map(|b| to_sdl_rect(to_physical(b, scale))));
    }

    /// Returns the `SDL3` canvas this painter draws into: a `sdl3::render::Canvas<Window>`
    /// targeting the `Widget`'s texture.  [`SdlCanvas`](crate::sdl_canvas::SdlCanvas) uses it.
    ///
    /// # Returns
    ///
    /// The canvas.
    fn native_target(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(&mut *self.canvas)
    }

    /// Draws a mesh with `SDL_RenderGeometry`, its positions scaled to physical pixels, blended
    /// by alpha, and limited by the clip.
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
    /// [`Error::Texture`] for a mesh that cannot be drawn, an unknown texture, or a failure in
    /// `SDL3`.
    fn draw_mesh(
        &mut self,
        vertices: &[MeshVertex],
        indices: &[u32],
        texture: Option<MeshTexture>,
    ) -> Result<(), Error> {
        crate::mesh::check_mesh(vertices, indices)?;

        if indices.is_empty() {
            return Ok(());
        }

        let scale = self.scale;
        // Pulled in from far away, as the headless rasterizer does, so `SDL` never casts a value
        // beyond an `int`.
        let far = |value: f32| (value * scale).clamp(-MESH_FAR, MESH_FAR);
        let corners: Vec<Vertex> = vertices
            .iter()
            .map(|v| Vertex {
                position: FPoint::new(far(v.position.x), far(v.position.y)),
                color: to_sdl_fcolor(v.color),
                tex_coord: FPoint::new(v.uv.x, v.uv.y),
            })
            .collect();
        let gpu = match (texture, self.meshes.as_deref_mut()) {
            (Some(texture), Some(meshes)) => Some(meshes.gpu(self.canvas, texture)?),
            (Some(_), None) => return Err(Error::texture("this painter has no mesh textures")),
            (None, _) => None,
        };
        let before = self.canvas.blend_mode();

        self.canvas.set_blend_mode(BlendMode::Blend);

        let result = self
            .canvas
            .render_geometry(&corners, gpu, VertexIndices::U32(indices));

        self.canvas.set_blend_mode(before);

        result.map_err(|error| Error::texture(error.to_string()))
    }

    /// Keeps a new mesh texture with the window's mesh textures.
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
    /// [`Error::Texture`] for an empty size, the wrong number of bytes, or a painter with no
    /// mesh textures.
    fn create_mesh_texture(&mut self, size: Size, rgba: &[u8]) -> Result<MeshTexture, Error> {
        self.mesh_textures()?.create(size, rgba)
    }

    /// Replaces part of a mesh texture, in memory and on the GPU.
    ///
    /// # Arguments
    ///
    /// * `texture` - The texture.
    /// * `area` - The part to replace.
    /// * `rgba` - The new pixels.
    ///
    /// # Returns
    ///
    /// `Ok(())` once replaced.
    ///
    /// # Errors
    ///
    /// [`Error::Texture`] for an unknown texture, an area outside it, the wrong number of
    /// bytes, a painter with no mesh textures, or a failure in `SDL3`.
    fn update_mesh_texture(
        &mut self,
        texture: MeshTexture,
        area: Rect,
        rgba: &[u8],
    ) -> Result<(), Error> {
        self.mesh_textures()?.update(texture, area, rgba)
    }

    /// Frees a mesh texture and its GPU copy.
    ///
    /// # Arguments
    ///
    /// * `texture` - The texture.
    fn free_mesh_texture(&mut self, texture: MeshTexture) {
        if let Some(meshes) = self.meshes.as_deref_mut() {
            // SAFETY: the painter borrows the canvas, so the renderer that made the GPU copy is
            // alive.
            unsafe { meshes.free(texture) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_color() {
        assert_eq!(
            to_sdl_color(Color::RGBA(1, 2, 3, 4)),
            SdlColor::RGBA(1, 2, 3, 4)
        );
    }

    #[test]
    fn converts_rect() {
        let r = to_sdl_rect(Rect::new(-1, 2, 3, 4));
        assert_eq!((r.x(), r.y(), r.width(), r.height()), (-1, 2, 3, 4));
    }

    #[test]
    fn converts_font_style() {
        // The `sdl3` type can't be compared, so its bits are.
        let pairs = [
            (FontStyle::NORMAL, SdlFontStyle::NORMAL),
            (
                FontStyle::BOLD | FontStyle::UNDERLINE,
                SdlFontStyle::BOLD | SdlFontStyle::UNDERLINE,
            ),
            (FontStyle::ITALIC, SdlFontStyle::ITALIC),
            (FontStyle::STRIKETHROUGH, SdlFontStyle::STRIKETHROUGH),
        ];

        for (style, expected) in pairs {
            assert_eq!(to_sdl_font_style(style).bits(), expected.bits());
        }
    }

    #[test]
    fn sdl3_uses_texture_cache() {
        assert_eq!(Sdl3Painter::CACHE_POLICY, CachePolicy::TextureCache);
    }
}
