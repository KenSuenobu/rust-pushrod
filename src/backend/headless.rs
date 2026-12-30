// Headless Backend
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

//! # Headless backend
//!
//! A [`Painter`] that draws nothing and records every call, and a [`HeadlessBackend`] that has no
//! window and records what the engine asks of it, so a `Widget`'s `paint` and a whole `Engine` can
//! be unit tested without a display.
//!
//! ```rust
//! use pushrod::backend::headless::{PaintCall, RecordingPainter};
//! use pushrod::color::Color;
//! use pushrod::paint;
//!
//! let mut p = RecordingPainter::default();
//! paint::fill(&mut p, Color::WHITE);
//! assert_eq!(p.calls, vec![PaintCall::Fill(Color::WHITE)]);
//! ```

use super::mesh::{self, MeshTextures};
use super::raster::RasterPainter;
use super::{Backend, Waker};
use crate::color::Color;
use crate::error::Error;
use crate::event::{EngineEvent, EventMask};
use crate::font::FontRegistry;
use crate::geometry::{Point, Rect, Size, sanitize_scale, to_physical_size};
use crate::image::Image;
use crate::input::{InputEvent, Modifiers, TextInputPurpose};
use crate::paint::{CachePolicy, MeshTexture, MeshVertex, Painter, TextStyle};
use crate::pointer::PointerRequest;
use crate::state::WindowPlacement;
use crate::widget::WidgetId;
use std::collections::{HashMap, VecDeque};
use std::time::Duration;

/// One call made on a [`RecordingPainter`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PaintCall {
    /// `fill(color)`
    Fill(Color),
    /// `fill_rect(bounds, color)`
    FillRect(Rect, Color),
    /// `rect(bounds, color)`
    Rect(Rect, Color),
    /// `line(from, to, color)`
    Line(Point, Point, Color),
    /// `text(bounds, msg, color)`
    Text(Rect, String, Color),
    /// `image(path, bounds)`
    Image(String, Rect),
    /// `image_inverted(path, bounds)`
    ImageInverted(String, Rect),
    /// `image_part(path, source, bounds)`
    ImagePart(String, Option<Rect>, Rect),
    /// `dither(bounds, first, second)`
    Dither(Rect, Color, Color),
    /// `dither_overlay(bounds, color)`
    DitherOverlay(Rect, Color),
    /// `clip(bounds)`
    Clip(Option<Rect>),
    /// `draw_mesh(vertices, indices, texture)`: how many vertices and indices, and the texture.
    Mesh(usize, usize, Option<MeshTexture>),
    /// `create_mesh_texture(size, rgba)`: the texture made, and its size.
    CreateMeshTexture(MeshTexture, Size),
    /// `update_mesh_texture(texture, area, rgba)`: the texture, and the area replaced.
    UpdateMeshTexture(MeshTexture, Rect),
    /// `free_mesh_texture(texture)`
    FreeMeshTexture(MeshTexture),
}

/// A [`Painter`] that records its calls in [`calls`](RecordingPainter::calls).
#[derive(Debug, Default)]
#[non_exhaustive]
pub struct RecordingPainter {
    /// Every call made, in order.
    pub calls: Vec<PaintCall>,
    /// The images this painter pretends exist, by path, with their pixel sizes.  A path not
    /// listed behaves like a missing file: [`Painter::image_size`] and [`Painter::image_part`]
    /// fail with [`Error::Image`].
    pub images: HashMap<String, Size>,
    /// The scale factor [`Painter::scale_factor`] reports; `0.0` (the default) reads as `1.0`.
    pub scale: f32,
    /// The characters [`Painter::has_glyph`] reports as missing from every font; none by
    /// default.
    pub missing_glyphs: Vec<char>,
    /// The mesh textures made through this painter (or handed to it by the
    /// [`HeadlessBackend`]), so a mesh call is checked as a real backend checks it.
    meshes: MeshTextures,
}

impl Painter for RecordingPainter {
    /// Returns the policy of a recording painter.
    ///
    /// # Returns
    ///
    /// [`CachePolicy::DirectDraw`], since nothing is cached.
    fn cache_policy(&self) -> CachePolicy {
        CachePolicy::DirectDraw
    }

    /// Returns the recorded scale factor.
    ///
    /// # Returns
    ///
    /// [`RecordingPainter::scale`], or `1.0` if it is not a usable scale.
    fn scale_factor(&self) -> f32 {
        sanitize_scale(self.scale)
    }

    /// Reports every character as drawable except those in
    /// [`RecordingPainter::missing_glyphs`].
    ///
    /// # Arguments
    ///
    /// * `_style` - The font; ignored.
    /// * `c` - The character.
    ///
    /// # Returns
    ///
    /// `false` if `c` is listed as missing.
    fn has_glyph(&mut self, _style: &TextStyle, c: char) -> bool {
        !self.missing_glyphs.contains(&c)
    }

    /// Records a fill.
    ///
    /// # Arguments
    ///
    /// * `color` - The fill color.
    fn fill(&mut self, color: Color) {
        self.calls.push(PaintCall::Fill(color));
    }

    /// Records a rectangle fill.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `color` - The fill color.
    fn fill_rect(&mut self, bounds: Rect, color: Color) {
        self.calls.push(PaintCall::FillRect(bounds, color));
    }

    /// Records a rectangle outline.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `color` - The line color.
    fn rect(&mut self, bounds: Rect, color: Color) {
        self.calls.push(PaintCall::Rect(bounds, color));
    }

    /// Records a line.
    ///
    /// # Arguments
    ///
    /// * `from` - The start point.
    /// * `to` - The end point.
    /// * `color` - The line color.
    fn line(&mut self, from: Point, to: Point, color: Color) {
        self.calls.push(PaintCall::Line(from, to, color));
    }

    /// Records text.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle to draw within.
    /// * `style` - The font (its size sets the recorded text height).
    /// * `color` - The text color.
    /// * `msg` - The text.
    ///
    /// # Returns
    ///
    /// A deterministic size: half the font size per character wide (at most the width of `bounds`),
    /// one font size tall.
    fn text(&mut self, bounds: Rect, style: &TextStyle, color: Color, msg: &str) -> Size {
        self.calls
            .push(PaintCall::Text(bounds, msg.to_string(), color));

        let width = (msg.chars().count() as u32 * (style.font.size() as u32 / 2)).min(bounds.w);

        Size::new(width, style.font.size() as u32)
    }

    /// Returns the line height: the font size.
    ///
    /// # Arguments
    ///
    /// * `style` - The font.
    ///
    /// # Returns
    ///
    /// The font size in pixels.
    fn line_height(&mut self, style: &TextStyle) -> u32 {
        style.font.size() as u32
    }

    /// Measures text the way [`text`](Painter::text) sizes it, without recording a call.
    ///
    /// # Arguments
    ///
    /// * `style` - The font (its size sets the width of each character).
    /// * `msg` - The text.
    ///
    /// # Returns
    ///
    /// Half the font size per character.
    fn text_width(&mut self, style: &TextStyle, msg: &str) -> u32 {
        msg.chars().count() as u32 * (style.font.size() as u32 / 2)
    }

    /// Records an image.
    ///
    /// # Arguments
    ///
    /// * `path` - The image path.
    /// * `bounds` - The rectangle.
    ///
    /// # Returns
    ///
    /// `Ok(())`, always.
    ///
    /// # Errors
    ///
    /// Never fails.
    fn image(&mut self, path: &str, bounds: Rect) -> Result<(), Error> {
        self.calls.push(PaintCall::Image(path.to_string(), bounds));
        Ok(())
    }

    /// Returns the size registered for an image in [`images`](RecordingPainter::images), or the
    /// size of a PNG held in [`image_data`](crate::image_data) under that key.
    ///
    /// # Arguments
    ///
    /// * `path` - The image path.
    ///
    /// # Returns
    ///
    /// The registered size.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Image`] if the path is not registered (a missing file).
    fn image_size(&mut self, path: &str) -> Result<Size, Error> {
        self.images
            .get(path)
            .copied()
            .or_else(|| crate::image_data::size(path))
            .ok_or_else(|| Error::image(path, "file not found"))
    }

    /// Records an inverted image.
    ///
    /// # Arguments
    ///
    /// * `path` - The image path.
    /// * `bounds` - The rectangle.
    ///
    /// # Returns
    ///
    /// `Ok(())` for a registered image.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Image`] if the path is not registered (a missing file).
    fn image_inverted(&mut self, path: &str, bounds: Rect) -> Result<(), Error> {
        self.image_size(path)?;
        self.calls
            .push(PaintCall::ImageInverted(path.to_string(), bounds));
        Ok(())
    }

    /// Records part of an image.
    ///
    /// # Arguments
    ///
    /// * `path` - The image path.
    /// * `source` - The part of the image drawn, or `None` for all of it.
    /// * `bounds` - The rectangle drawn into.
    ///
    /// # Returns
    ///
    /// `Ok(())` for a registered image.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Image`] if the path is not registered (a missing file).
    fn image_part(&mut self, path: &str, source: Option<Rect>, bounds: Rect) -> Result<(), Error> {
        self.image_size(path)?;
        self.calls
            .push(PaintCall::ImagePart(path.to_string(), source, bounds));
        Ok(())
    }

    /// Records a dither.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `first` - The corner pixel color.
    /// * `second` - The other color.
    fn dither(&mut self, bounds: Rect, first: Color, second: Color) {
        self.calls.push(PaintCall::Dither(bounds, first, second));
    }

    /// Records a dither overlay.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle.
    /// * `color` - The color to blend.
    fn dither_overlay(&mut self, bounds: Rect, color: Color) {
        self.calls.push(PaintCall::DitherOverlay(bounds, color));
    }

    /// Records a clip change.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The clip rectangle, or `None`.
    fn clip(&mut self, bounds: Option<Rect>) {
        self.calls.push(PaintCall::Clip(bounds));
    }

    /// Checks a mesh as a real backend does and records it as [`PaintCall::Mesh`].
    ///
    /// # Arguments
    ///
    /// * `vertices` - The corners.
    /// * `indices` - Three per triangle.
    /// * `texture` - The texture, or `None`.
    ///
    /// # Returns
    ///
    /// `Ok(())` once recorded.
    ///
    /// # Errors
    ///
    /// [`Error::Texture`] for a mesh that cannot be drawn or an unknown texture; nothing is
    /// recorded then.
    fn draw_mesh(
        &mut self,
        vertices: &[MeshVertex],
        indices: &[u32],
        texture: Option<MeshTexture>,
    ) -> Result<(), Error> {
        mesh::check_mesh(vertices, indices)?;

        if let Some(texture) = texture {
            self.meshes.get(texture)?;
        }

        self.calls
            .push(PaintCall::Mesh(vertices.len(), indices.len(), texture));
        Ok(())
    }

    /// Keeps a new mesh texture and records it as [`PaintCall::CreateMeshTexture`].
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
    /// [`Error::Texture`] for an empty size or the wrong number of bytes.
    fn create_mesh_texture(&mut self, size: Size, rgba: &[u8]) -> Result<MeshTexture, Error> {
        let texture = self.meshes.create(size, rgba)?;

        self.calls.push(PaintCall::CreateMeshTexture(texture, size));
        Ok(texture)
    }

    /// Replaces part of a mesh texture and records it as [`PaintCall::UpdateMeshTexture`].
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
    /// [`Error::Texture`] for an unknown texture, an area outside it, or the wrong number of
    /// bytes.
    fn update_mesh_texture(
        &mut self,
        texture: MeshTexture,
        area: Rect,
        rgba: &[u8],
    ) -> Result<(), Error> {
        self.meshes.update(texture, area, rgba)?;
        self.calls.push(PaintCall::UpdateMeshTexture(texture, area));
        Ok(())
    }

    /// Frees a mesh texture and records it as [`PaintCall::FreeMeshTexture`].
    ///
    /// # Arguments
    ///
    /// * `texture` - The texture.
    fn free_mesh_texture(&mut self, texture: MeshTexture) {
        self.meshes.free(texture);
        self.calls.push(PaintCall::FreeMeshTexture(texture));
    }
}

/// A [`Backend`] with no window: input is scripted, drawing is recorded, and nothing needs a
/// display.
///
/// Queue input with [`HeadlessBackend::push_event`]; after the engine runs, read
/// [`painted`](HeadlessBackend::painted), [`draws`](HeadlessBackend::draws) and
/// [`frames`](HeadlessBackend::frames).  Each `Widget` is painted with a [`RecordingPainter`].
///
/// # Examples
///
/// ```rust
/// use pushrod::backend::Backend;
/// use pushrod::backend::headless::HeadlessBackend;
/// use pushrod::geometry::size;
/// use pushrod::input::InputEvent;
///
/// let mut backend = HeadlessBackend::new(size(320, 200));
///
/// backend.push_event(InputEvent::Quit);
/// assert_eq!(backend.poll_events(None), vec![InputEvent::Quit]);
/// ```
#[derive(Debug, Default)]
#[non_exhaustive]
pub struct HeadlessBackend {
    size: Size,
    /// The scripted input; `None` ends a batch (see [`HeadlessBackend::end_batch`]).
    script: VecDeque<Option<InputEvent>>,
    /// Whether the window stays open once the script is empty; by default it closes then
    /// ([`InputEvent::Quit`]), so a run loop ends.  Windows opened by
    /// [`HeadlessWindows`](crate::window::headless::HeadlessWindows) stay open.
    pub stay_open: bool,
    /// How many times the window was brought to the front ([`Backend::raise_window`]).
    pub raised: usize,
    /// Every `Widget` paint, in order: the widget, and the calls it made.
    pub painted: Vec<(WidgetId, Vec<PaintCall>)>,
    /// Every `Widget` texture drawn into a frame, in order, with its bounds.
    pub draws: Vec<(WidgetId, Rect)>,
    /// The part of each texture in [`draws`](HeadlessBackend::draws) that was copied, in the same
    /// order, relative to the widget's upper left-hand corner.
    pub draw_sources: Vec<(WidgetId, Rect)>,
    /// The number of frames presented.
    pub frames: usize,
    /// Whether the pretend window keeps its last frame, so the engine may redraw only the part
    /// that changed ([`Backend::begin_partial_frame`]).  `false` by default: every frame is drawn
    /// whole.  Turn it on to test dirty-rectangle redraw.
    pub partial_redraw: bool,
    /// The area of every frame redrawn only in part, in order, while
    /// [`partial_redraw`](HeadlessBackend::partial_redraw) is on.
    pub partial_frames: Vec<Rect>,
    /// The last mask the engine set.
    pub mask: Option<EventMask>,
    /// Whether text input is currently on.
    pub text_input: bool,
    /// The kind of text the engine last said the focused editor takes.
    pub text_input_purpose: TextInputPurpose,
    /// Every [`Backend::set_text_input`] call, in order: whether text input is on, and the
    /// purpose.
    pub text_input_calls: Vec<(bool, TextInputPurpose)>,
    /// The caret rectangle the engine last gave the backend for the candidate window.
    pub text_input_rect: Option<Rect>,
    /// Every caret rectangle the engine gave the backend, in order.
    pub text_input_rects: Vec<Rect>,
    /// Whether secure event input is currently on.
    pub secure_input: bool,
    /// Every [`Backend::set_secure_input`] call, in order.
    pub secure_input_calls: Vec<bool>,
    /// The clipboard contents.
    pub clipboard: Option<String>,
    /// The picture on the clipboard, as the bytes of an image file, which
    /// [`Backend::clipboard_image`] returns.  Set it to test a `Widget` that pastes pictures.
    pub clipboard_image: Option<Vec<u8>>,
    /// The number of times the engine read the clipboard ([`Backend::clipboard_text`], or a
    /// picture found by [`Backend::clipboard_image`]), so a test can prove it is read only to
    /// paste.
    pub clipboard_reads: usize,
    /// What [`Backend::clipboard_writes`] answers.
    clipboard_writes: u64,
    /// The primary selection contents, as the engine last offered them or a test set them.
    pub primary_selection: Option<String>,
    /// Every [`Backend::set_primary_selection_text`] call, in order.
    pub primary_selection_writes: Vec<String>,
    /// The number of times the engine read the primary selection
    /// ([`Backend::primary_selection_text`]), so a test can prove it is read only on a middle click.
    pub primary_selection_reads: usize,
    /// Whether the pretend keyboard has Caps Lock on.
    pub caps_lock: bool,
    /// The URLs the engine asked to open.
    pub opened_urls: Vec<String>,
    /// The font registry the engine gave the backend when the run loop started.
    pub fonts: Option<FontRegistry>,
    /// The pretend window's scale factor; `0.0` (the default) reads as `1.0`.  Change it with
    /// [`HeadlessBackend::set_scale_factor`].
    scale: f32,
    /// The minimum window size the engine last set.
    pub minimum_size: Option<Size>,
    /// The pretend window's upper left-hand corner on the desktop.
    pub window_position: Point,
    /// Whether the pretend window is maximized.
    pub maximized: bool,
    /// The pretend displays' bounds, the main display first; empty by default (the backend then
    /// cannot tell, and a restored window is only resized).
    pub displays: Vec<Rect>,
    /// Every [`Backend::place_window`] call, in order.
    pub placements: Vec<WindowPlacement>,
    /// The physical size of each `Widget`'s pretend texture, as of its latest paint.  A removed
    /// `Widget`'s entry is dropped when its texture is released.
    pub texture_sizes: HashMap<WidgetId, Size>,
    /// Every `Widget` whose texture was released ([`Backend::release_widget`]), in order.
    pub released: Vec<WidgetId>,
    /// Every modal backdrop drawn ([`Backend::draw_backdrop`]), in order: how many entries
    /// [`draws`](HeadlessBackend::draws) had when it was drawn, the shade, and the blur.
    pub backdrops: Vec<(usize, Color, u8)>,
    /// Every rectangle filled into the frame ([`Backend::fill_frame_rect`]), in order.
    pub frame_fills: Vec<(Rect, Color)>,
    /// The window title the engine last set ([`Backend::set_title`]); `None` until it sets one.
    pub title: Option<String>,
    /// The pretend operating system's locale tag, such as `de-DE`, which
    /// [`Backend::system_locale`] reports; `None` by default, so the locale is left as it is.
    pub system_locale: Option<String>,
    /// The pretend operating system's display preferences, which
    /// [`Backend::watch_system_preferences`] reports; `None` by default, so the engine keeps its
    /// defaults.  Change them while running with [`HeadlessBackend::set_system_preferences`].
    pub system_preferences: Option<crate::preferences::SystemPreferences>,
    /// How many times the engine called [`Backend::watch_system_preferences`].
    pub preference_watches: usize,
    /// The pointer the engine last asked for ([`Backend::set_pointer`]); `None` until it asks.
    pub pointer: Option<PointerRequest>,
    /// How many times the engine asked for a pointer.
    pub pointer_calls: usize,
    /// How many pretend `Widget` textures were created: once for a `Widget`'s first paint, and
    /// again whenever its size changes or a device reset forgot it.
    pub textures_created: usize,
    /// How many pretend textures were destroyed: replaced by a texture of another size, or
    /// released with the `Widget` ([`Backend::release_widget`]).
    pub textures_destroyed: usize,
    /// How many pretend textures a simulated device reset forgot without destroying them
    /// ([`HeadlessBackend::simulate_render_device_reset`]).  A real backend must not destroy a
    /// handle the device already freed, so these never count as destroyed.
    pub textures_forgotten: usize,
    /// Whether the pretend desktop has a system tray, so [`Backend::show_tray`] shows the icon.
    /// `false` by default, as on a backend without a tray.
    pub tray_supported: bool,
    /// Whether the tray icon is showing.
    pub tray_showing: bool,
    /// The image shown each time the tray was shown or updated, in order: the one
    /// [`TrayIcon::image_for_scale`](crate::desktop::TrayIcon::image_for_scale) picked for the
    /// pretend window's scale factor.
    pub tray_images: Vec<String>,
    /// The tray's tooltip, as last shown; `None` until a tray is shown.
    pub tray_tooltip: Option<String>,
    /// The tray's menu, as last shown.
    pub tray_menu: Vec<crate::form::MenuItem>,
    /// Whether the window is hidden ([`Backend::set_window_visible`]).
    pub window_hidden: bool,
    /// The mesh textures `Widget`s made ([`Painter::create_mesh_texture`]), kept across paints
    /// and shared by [`Backend::paint_widget`] and [`Backend::render_to_image`], as a real
    /// backend keeps them.
    meshes: MeshTextures,
}

impl HeadlessBackend {
    /// Creates a headless backend.
    ///
    /// # Arguments
    ///
    /// * `size` - The size of the pretend window.
    ///
    /// # Returns
    ///
    /// A new `HeadlessBackend` with no scripted input.
    pub fn new(size: Size) -> Self {
        Self {
            size,
            ..Self::default()
        }
    }

    /// Queues an input event for the next [`Backend::poll_events`].
    ///
    /// # Arguments
    ///
    /// * `event` - The event to deliver.
    pub fn push_event(&mut self, event: InputEvent) {
        self.script.push_back(Some(event));
    }

    /// Ends the current batch of scripted input: the events queued after it arrive on a later
    /// [`Backend::poll_events`], so the run loop finishes a whole pass (and updates the backend)
    /// in between.  Without it, every queued event arrives in one poll.
    pub fn end_batch(&mut self) {
        self.script.push_back(None);
    }

    /// Sets the pretend window's scale factor and queues [`InputEvent::ScaleChanged`], as a real
    /// backend does when its window moves to a display with a different pixel density.
    ///
    /// # Arguments
    ///
    /// * `scale` - Physical pixels per logical pixel; an unusable value reads as `1.0`.
    pub fn set_scale_factor(&mut self, scale: f32) {
        self.scale = sanitize_scale(scale);
        self.push_event(InputEvent::ScaleChanged(self.scale));
    }

    /// Changes the pretend operating system's display preferences and queues
    /// [`InputEvent::PreferencesChanged`], as a real backend does when the user changes them.
    ///
    /// # Arguments
    ///
    /// * `preferences` - The new preferences.
    pub fn set_system_preferences(&mut self, preferences: crate::preferences::SystemPreferences) {
        self.system_preferences = Some(preferences);
        self.push_event(InputEvent::PreferencesChanged(preferences));
    }

    /// Simulates the GPU losing the contents of its render targets, as `SDL2` reports with
    /// `SDL_RENDER_TARGETS_RESET`: queues [`InputEvent::RenderTargetsReset`].  The pretend
    /// textures are kept, as a real backend keeps its textures.
    pub fn simulate_render_targets_reset(&mut self) {
        self.push_event(InputEvent::RenderTargetsReset);
    }

    /// Simulates a GPU device reset, as `SDL2` reports with `SDL_RENDER_DEVICE_RESET`.
    ///
    /// Like a real backend, it forgets every pretend `Widget` texture *before* the event is
    /// delivered, without destroying any (they are counted in
    /// [`HeadlessBackend::textures_forgotten`], never in
    /// [`HeadlessBackend::textures_destroyed`]), then queues [`InputEvent::RenderDeviceReset`].
    /// Each `Widget` gets a new texture when the engine paints it again.
    pub fn simulate_render_device_reset(&mut self) {
        self.textures_forgotten += self.texture_sizes.len();
        self.texture_sizes.clear();
        self.push_event(InputEvent::RenderDeviceReset);
    }

    /// Returns how many pretend `Widget` textures exist now.
    ///
    /// Every texture is accounted for: this always equals
    /// [`textures_created`](HeadlessBackend::textures_created) minus
    /// [`textures_destroyed`](HeadlessBackend::textures_destroyed) and
    /// [`textures_forgotten`](HeadlessBackend::textures_forgotten), so a test can check that a
    /// reset leaks nothing.
    ///
    /// # Returns
    ///
    /// The number of live textures, one per painted `Widget` that was not released.
    pub fn live_textures(&self) -> usize {
        self.texture_sizes.len()
    }

    /// Creates a headless backend whose window starts at a scale factor, like a window opened on a
    /// high-DPI display.
    ///
    /// # Arguments
    ///
    /// * `size` - The size of the pretend window, in logical pixels.
    /// * `scale` - Physical pixels per logical pixel.
    ///
    /// # Returns
    ///
    /// A new `HeadlessBackend` with no scripted input.
    pub fn with_scale_factor(size: Size, scale: f32) -> Self {
        Self {
            scale: sanitize_scale(scale),
            ..Self::new(size)
        }
    }
}

impl Backend for HeadlessBackend {
    /// Counts the pretend textures, as [`HeadlessBackend::live_textures`] does.
    ///
    /// # Returns
    ///
    /// One pretend texture per painted `Widget` that was not released, always `Some`.
    fn live_textures(&self) -> Option<usize> {
        Some(self.texture_sizes.len())
    }

    /// Rasterizes into memory with a [`RasterPainter`]: fills, outlines, lines, dithers, and
    /// meshes are drawn; text and images are not.  The picture is not recorded in
    /// [`painted`](HeadlessBackend::painted).
    ///
    /// # Arguments
    ///
    /// * `size` - The picture's size in logical pixels.
    /// * `scale` - Physical pixels per logical pixel.
    /// * `paint` - Draws the picture.
    ///
    /// # Returns
    ///
    /// The picture.
    fn render_to_image(
        &mut self,
        size: Size,
        scale: f32,
        paint: &mut dyn FnMut(&mut dyn Painter),
    ) -> Result<Image, Error> {
        let mut painter =
            RasterPainter::new(size, scale)?.with_mesh_textures(std::mem::take(&mut self.meshes));

        paint(&mut painter);
        self.meshes = painter.take_mesh_textures();

        let (width, height, rgba) = painter.finish();

        Image::new(width, height, rgba)
            .ok_or_else(|| Error::backend("the rasterized picture has the wrong byte count"))
    }

    /// Records the font registry in [`HeadlessBackend::fonts`].
    ///
    /// # Arguments
    ///
    /// * `fonts` - The registry shared with the engine.
    fn set_fonts(&mut self, fonts: FontRegistry) {
        self.fonts = Some(fonts);
    }

    /// Returns the cache policy.
    ///
    /// # Returns
    ///
    /// [`CachePolicy::TextureCache`].
    fn cache_policy(&self) -> CachePolicy {
        CachePolicy::TextureCache
    }

    /// Returns the size of the pretend window.
    ///
    /// # Returns
    ///
    /// The size.
    fn window_size(&self) -> Size {
        self.size
    }

    /// Records a new window size.
    ///
    /// # Arguments
    ///
    /// * `size` - The new size.
    fn resize_window(&mut self, size: Size) {
        self.size = size;
    }

    /// Returns the pretend window's scale factor.
    ///
    /// # Returns
    ///
    /// The scale set by [`HeadlessBackend::with_scale_factor`] or
    /// [`HeadlessBackend::set_scale_factor`]; `1.0` by default.
    fn scale_factor(&self) -> f32 {
        sanitize_scale(self.scale)
    }

    /// Returns the pretend operating system's locale.
    ///
    /// # Returns
    ///
    /// [`HeadlessBackend::system_locale`].
    fn system_locale(&self) -> Option<String> {
        self.system_locale.clone()
    }

    /// Returns the pretend operating system's display preferences, and counts the call in
    /// [`HeadlessBackend::preference_watches`].  Changes arrive through
    /// [`HeadlessBackend::set_system_preferences`].
    ///
    /// # Returns
    ///
    /// [`HeadlessBackend::system_preferences`].
    fn watch_system_preferences(&mut self) -> Option<crate::preferences::SystemPreferences> {
        self.preference_watches += 1;
        self.system_preferences
    }

    /// Records the minimum size in [`HeadlessBackend::minimum_size`].
    ///
    /// # Arguments
    ///
    /// * `size` - The minimum size in logical pixels.
    fn set_minimum_window_size(&mut self, size: Size) {
        self.minimum_size = Some(size);
    }

    /// Returns the pretend window's placement: [`HeadlessBackend::window_position`], its size,
    /// [`HeadlessBackend::maximized`], and the display holding its upper left-hand corner.
    ///
    /// # Returns
    ///
    /// The placement; always known.
    fn window_placement(&self) -> Option<WindowPlacement> {
        let display = self
            .displays
            .iter()
            .position(|d| d.contains(self.window_position.x, self.window_position.y))
            .unwrap_or(0);

        Some(WindowPlacement {
            position: self.window_position,
            size: self.size,
            maximized: self.maximized,
            display: display as u32,
        })
    }

    /// Returns [`HeadlessBackend::displays`].
    ///
    /// # Returns
    ///
    /// The pretend displays.
    fn displays(&self) -> Vec<Rect> {
        self.displays.clone()
    }

    /// Records the placement in [`HeadlessBackend::placements`] and applies it to the pretend
    /// window.  A size change queues [`InputEvent::Resized`], as a real window reports it.
    ///
    /// # Arguments
    ///
    /// * `placement` - Where the window goes.
    fn place_window(&mut self, placement: &WindowPlacement) {
        self.placements.push(*placement);
        self.window_position = placement.position;
        self.maximized = placement.maximized;

        if self.size != placement.size {
            self.size = placement.size;
            self.push_event(InputEvent::Resized(placement.size));
        }
    }

    /// Records the event mask in [`HeadlessBackend::mask`].
    ///
    /// # Arguments
    ///
    /// * `mask` - The run loop's event mask.
    fn set_event_mask(&mut self, mask: EventMask) {
        self.mask = Some(mask);
    }

    /// Records the text input state in [`HeadlessBackend::text_input`] and
    /// [`HeadlessBackend::text_input_purpose`], and the call in
    /// [`HeadlessBackend::text_input_calls`].
    ///
    /// # Arguments
    ///
    /// * `active` - Whether text input is on.
    /// * `purpose` - The kind of text the focused editor takes.
    fn set_text_input(&mut self, active: bool, purpose: TextInputPurpose) {
        self.text_input = active;
        self.text_input_purpose = purpose;
        self.text_input_calls.push((active, purpose));
    }

    /// Records the secure event input state in [`HeadlessBackend::secure_input`], and the call
    /// in [`HeadlessBackend::secure_input_calls`].
    ///
    /// # Arguments
    ///
    /// * `on` - Whether secure event input is on.
    fn set_secure_input(&mut self, on: bool) {
        self.secure_input = on;
        self.secure_input_calls.push(on);
    }

    /// Counts the call in [`HeadlessBackend::raised`].
    fn raise_window(&mut self) {
        self.raised += 1;
    }

    /// Records the tray in [`HeadlessBackend::tray_images`], [`HeadlessBackend::tray_tooltip`],
    /// and [`HeadlessBackend::tray_menu`], when [`HeadlessBackend::tray_supported`] is on.
    ///
    /// # Arguments
    ///
    /// * `tray` - The tray to show.
    ///
    /// # Returns
    ///
    /// [`HeadlessBackend::tray_supported`].
    fn show_tray(&mut self, tray: &crate::desktop::Tray) -> bool {
        if !self.tray_supported {
            return false;
        }

        let scale = self.scale_factor();

        self.tray_images
            .push(tray.icon().image_for_scale(scale).to_string());
        self.tray_tooltip = Some(tray.tooltip());
        self.tray_menu = tray.menu();
        self.tray_showing = true;

        true
    }

    /// Clears [`HeadlessBackend::tray_showing`].
    fn remove_tray(&mut self) {
        self.tray_showing = false;
    }

    /// Records the visibility in [`HeadlessBackend::window_hidden`].
    ///
    /// # Arguments
    ///
    /// * `visible` - `true` to show the window.
    fn set_window_visible(&mut self, visible: bool) {
        self.window_hidden = !visible;
    }

    /// Records the window title.
    ///
    /// # Arguments
    ///
    /// * `title` - The new title.
    fn set_title(&mut self, title: &str) {
        self.title = Some(title.to_string());
    }

    /// Records the pointer in [`HeadlessBackend::pointer`] and counts the call.
    ///
    /// # Arguments
    ///
    /// * `pointer` - What to show.
    fn set_pointer(&mut self, pointer: &PointerRequest) {
        self.pointer = Some(pointer.clone());
        self.pointer_calls += 1;
    }

    /// Records the caret rectangle in [`HeadlessBackend::text_input_rect`] and
    /// [`HeadlessBackend::text_input_rects`].
    ///
    /// # Arguments
    ///
    /// * `rect` - The caret rectangle in window coordinates.
    fn set_text_input_rect(&mut self, rect: Rect) {
        self.text_input_rect = Some(rect);
        self.text_input_rects.push(rect);
    }

    /// Returns the scripted events up to the end of the current batch (all of them unless
    /// [`HeadlessBackend::end_batch`] was used); it never waits.  With an empty script the
    /// window is treated as closed, so a loop run against this backend always ends.
    ///
    /// # Arguments
    ///
    /// * `_wait` - Ignored.
    ///
    /// # Returns
    ///
    /// The scripted events, or [`InputEvent::Quit`] if there are none.  On key events,
    /// [`Modifiers::CAPS_LOCK`] is set from [`HeadlessBackend::caps_lock`], whatever the script
    /// said, so the two always agree.
    fn poll_events(&mut self, _wait: Option<Duration>) -> Vec<InputEvent> {
        if self.script.is_empty() {
            return if self.stay_open {
                Vec::new()
            } else {
                vec![InputEvent::Quit]
            };
        }

        let caps_lock = self.caps_lock;
        let mut batch = Vec::new();

        while let Some(Some(mut event)) = self.script.pop_front() {
            if let InputEvent::KeyDown { modifiers, .. } | InputEvent::KeyUp { modifiers, .. } =
                &mut event
            {
                modifiers.set(Modifiers::CAPS_LOCK, caps_lock);
            }

            batch.push(event);
        }

        batch
    }

    /// A headless backend cannot be woken.
    ///
    /// # Returns
    ///
    /// `None`.
    fn waker(&self) -> Option<Waker> {
        None
    }

    /// Paints the `Widget` with a [`RecordingPainter`] at the window's scale factor, stores the
    /// calls in [`HeadlessBackend::painted`] and the physical texture size in
    /// [`HeadlessBackend::texture_sizes`].  A new or resized pretend texture is counted in
    /// [`HeadlessBackend::textures_created`] (and the one it replaces in
    /// [`HeadlessBackend::textures_destroyed`]).
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget`.
    /// * `size` - The `Widget`'s size in logical pixels.
    /// * `paint` - Draws the `Widget`.
    fn paint_widget(&mut self, id: WidgetId, size: Size, paint: &mut dyn FnMut(&mut dyn Painter)) {
        let scale = self.scale_factor();
        let mut painter = RecordingPainter {
            scale,
            meshes: std::mem::take(&mut self.meshes),
            ..RecordingPainter::default()
        };

        let physical = to_physical_size(size, scale);

        match self.texture_sizes.insert(id, physical) {
            None => self.textures_created += 1,
            Some(old) if old != physical => {
                self.textures_destroyed += 1;
                self.textures_created += 1;
            }
            Some(_) => {}
        }

        paint(&mut painter);
        self.meshes = painter.meshes;
        self.painted.push((id, painter.calls));
    }

    /// Drops the `Widget`'s pretend texture and records it in [`HeadlessBackend::released`]; a
    /// texture that existed is counted in [`HeadlessBackend::textures_destroyed`].
    ///
    /// # Arguments
    ///
    /// * `id` - The removed `Widget`.
    fn release_widget(&mut self, id: WidgetId) {
        if self.texture_sizes.remove(&id).is_some() {
            self.textures_destroyed += 1;
        }

        self.released.push(id);
    }

    /// Measures with a [`RecordingPainter`], whose text sizes are deterministic.
    ///
    /// # Arguments
    ///
    /// * `measure` - Receives the painter.
    fn measure(&mut self, measure: &mut dyn FnMut(&mut dyn Painter)) {
        measure(&mut RecordingPainter {
            scale: self.scale_factor(),
            ..RecordingPainter::default()
        });
    }

    /// Starts a frame; nothing to clear.
    ///
    /// # Arguments
    ///
    /// * `_clear` - The clear color; ignored.
    fn begin_frame(&mut self, _clear: Color) {}

    /// Starts a partial frame when [`HeadlessBackend::partial_redraw`] is on, and records its
    /// area in [`HeadlessBackend::partial_frames`].
    ///
    /// # Arguments
    ///
    /// * `_clear` - The clear color; ignored.
    /// * `area` - The part of the window redrawn.
    ///
    /// # Returns
    ///
    /// [`HeadlessBackend::partial_redraw`].
    fn begin_partial_frame(&mut self, _clear: Color, area: Rect) -> bool {
        if self.partial_redraw {
            self.partial_frames.push(area);
        }

        self.partial_redraw
    }

    /// Records the draw in [`HeadlessBackend::draws`] and [`HeadlessBackend::draw_sources`].
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget` drawn.
    /// * `source` - The part of its texture copied.
    /// * `dest` - Where it was drawn.
    fn draw_widget(&mut self, id: WidgetId, source: Rect, dest: Rect) {
        self.draw_sources.push((id, source));
        self.draws.push((id, dest));
    }

    /// Records the backdrop in [`HeadlessBackend::backdrops`], with the number of draws before
    /// it, so tests can check what lies beneath each dialog.
    ///
    /// # Arguments
    ///
    /// * `shade` - The color that would be blended over the frame.
    /// * `blur` - How many halvings the frame would be softened by.
    fn draw_backdrop(&mut self, shade: Color, blur: u8) {
        self.backdrops.push((self.draws.len(), shade, blur));
    }

    /// Records the fill in [`HeadlessBackend::frame_fills`].
    ///
    /// # Arguments
    ///
    /// * `rect` - The area, in logical window coordinates.
    /// * `color` - The fill color.
    fn fill_frame_rect(&mut self, rect: Rect, color: Color) {
        self.frame_fills.push((rect, color));
    }

    /// Counts a presented frame in [`HeadlessBackend::frames`].
    fn present(&mut self) {
        self.frames += 1;
    }

    /// A headless backend loads no fonts, so it has no notices.
    ///
    /// # Returns
    ///
    /// An empty list.
    fn take_notices(&mut self) -> Vec<EngineEvent> {
        Vec::new()
    }

    /// Returns [`HeadlessBackend::caps_lock`].
    ///
    /// # Returns
    ///
    /// The scripted Caps Lock state.
    fn caps_lock(&self) -> bool {
        self.caps_lock
    }

    /// Reads the stored clipboard text and counts the read in
    /// [`HeadlessBackend::clipboard_reads`].
    ///
    /// # Returns
    ///
    /// The text, or `None` if nothing was stored.
    fn clipboard_text(&mut self) -> Option<String> {
        self.clipboard_reads += 1;
        self.clipboard.clone()
    }

    /// Reads the stored picture, counting the read in [`HeadlessBackend::clipboard_reads`] only
    /// when there is one.
    ///
    /// # Returns
    ///
    /// The bytes of [`HeadlessBackend::clipboard_image`].
    fn clipboard_image(&mut self) -> Option<Vec<u8>> {
        if self.clipboard_image.is_some() {
            self.clipboard_reads += 1;
        }

        self.clipboard_image.clone()
    }

    /// Returns whether text is stored, without counting a read.
    ///
    /// # Returns
    ///
    /// `true` if [`HeadlessBackend::clipboard`] holds non-empty text.
    fn has_clipboard_text(&mut self) -> bool {
        self.clipboard
            .as_deref()
            .is_some_and(|text| !text.is_empty())
    }

    /// Stores clipboard text.
    ///
    /// # Arguments
    ///
    /// * `text` - The text to store.
    fn set_clipboard_text(&mut self, text: &str) {
        self.clipboard = Some(text.to_string());
        self.clipboard_writes += 1;
    }

    /// Returns how many times [`Backend::set_clipboard_text`] was called.
    ///
    /// # Returns
    ///
    /// The number of writes.
    fn clipboard_writes(&self) -> u64 {
        self.clipboard_writes
    }

    /// Stores the primary selection and records the write in
    /// [`HeadlessBackend::primary_selection_writes`].
    ///
    /// # Arguments
    ///
    /// * `text` - The text to store.
    fn set_primary_selection_text(&mut self, text: &str) {
        self.primary_selection = Some(text.to_string());
        self.primary_selection_writes.push(text.to_string());
    }

    /// Reads the stored primary selection and counts the read in
    /// [`HeadlessBackend::primary_selection_reads`].
    ///
    /// # Returns
    ///
    /// The text, or `None` if nothing was stored.
    fn primary_selection_text(&mut self) -> Option<String> {
        self.primary_selection_reads += 1;
        self.primary_selection.clone()
    }

    /// Records the URL in [`HeadlessBackend::opened_urls`] without opening anything.
    ///
    /// # Arguments
    ///
    /// * `url` - The URL.
    ///
    /// # Returns
    ///
    /// Always `Ok`.
    ///
    /// # Errors
    ///
    /// Never fails.
    fn open_url(&mut self, url: &str) -> Result<(), String> {
        self.opened_urls.push(url.to_string());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::FontStyle;
    use crate::font::Font;

    #[test]
    fn live_textures_counts_painted_widgets_until_they_are_released_or_reset() {
        let mut backend = HeadlessBackend::new(Size::new(10, 10));
        let counted = |backend: &HeadlessBackend| Backend::live_textures(backend);

        assert_eq!(counted(&backend), Some(0));

        backend.paint_widget(1, Size::new(4, 4), &mut |_| {});
        backend.paint_widget(2, Size::new(4, 4), &mut |_| {});
        assert_eq!(counted(&backend), Some(2));
        assert_eq!(counted(&backend), Some(backend.live_textures()));

        backend.release_widget(1);
        assert_eq!(counted(&backend), Some(1));

        backend.simulate_render_device_reset();
        assert_eq!(counted(&backend), Some(0));
    }

    #[test]
    #[cfg_attr(
        miri,
        ignore = "load_bytes keeps its data for the life of the process, which Miri reports as a leak"
    )]
    fn the_engines_font_registry_is_shared_with_the_backend() {
        let engine: crate::engine::Engine = crate::engine::Engine::new(Size::new(10, 10), 30);
        let mut backend = HeadlessBackend::new(Size::new(10, 10));

        engine.fonts().load_bytes("Mem", vec![0, 1, 0, 0]).unwrap();
        backend.set_fonts(engine.fonts().clone());

        let shared = backend.fonts.as_ref().unwrap();
        assert_eq!(shared.families(), engine.fonts().families());
        assert!(shared.families().contains(&String::from("Mem")));
    }
    use crate::paint::TextJustify;

    #[test]
    fn scale_factor_sizes_textures_and_reaches_the_painter() {
        let mut backend = HeadlessBackend::with_scale_factor(Size::new(10, 10), 2.0);
        let mut seen = 0.0;

        backend.paint_widget(4, Size::new(30, 7), &mut |p| seen = p.scale_factor());

        assert_eq!(backend.scale_factor(), 2.0);
        assert_eq!(seen, 2.0);
        assert_eq!(backend.texture_sizes[&4], Size::new(60, 14));

        backend.set_scale_factor(1.5);
        assert_eq!(
            backend.poll_events(None),
            vec![InputEvent::ScaleChanged(1.5)]
        );
        backend.set_minimum_window_size(Size::new(5, 6));
        assert_eq!(backend.minimum_size, Some(Size::new(5, 6)));
        assert_eq!(RecordingPainter::default().scale_factor(), 1.0);
    }

    #[test]
    fn records_every_call_in_order() {
        let mut p = RecordingPainter::default();
        let r = Rect::new(1, 2, 3, 4);

        p.fill(Color::BLACK);
        p.fill_rect(r, Color::RED);
        p.line(Point::new(0, 0), Point::new(5, 5), Color::BLUE);
        p.dither(r, Color::BLACK, Color::WHITE);
        p.clip(Some(r));
        p.clip(None);
        assert!(p.image("a.png", r).is_ok());

        assert_eq!(p.calls.len(), 7);
        assert_eq!(p.calls[0], PaintCall::Fill(Color::BLACK));
        assert_eq!(p.calls[5], PaintCall::Clip(None));
        assert_eq!(p.calls[6], PaintCall::Image(String::from("a.png"), r));
    }

    #[test]
    fn registered_images_have_a_size_and_record_parts() {
        let mut p = RecordingPainter::default();
        let (src, dst) = (Rect::new(0, 0, 2, 2), Rect::new(5, 5, 4, 4));

        p.images.insert("a.png".to_string(), Size::new(8, 6));

        assert_eq!(p.image_size("a.png").unwrap(), Size::new(8, 6));
        assert!(p.image_part("a.png", Some(src), dst).is_ok());
        assert_eq!(
            p.calls,
            vec![PaintCall::ImagePart("a.png".into(), Some(src), dst)]
        );
    }

    #[test]
    fn unregistered_images_fail_like_missing_files() {
        let mut p = RecordingPainter::default();

        assert!(matches!(p.image_size("x.png"), Err(Error::Image { .. })));
        assert!(p.image_part("x.png", None, Rect::new(0, 0, 1, 1)).is_err());
        assert!(p.calls.is_empty());
    }

    #[test]
    fn text_size_is_deterministic_and_clamped() {
        let mut p = RecordingPainter::default();
        let style = TextStyle::new(
            Font::new("f", 10, FontStyle::NORMAL),
            Color::BLACK,
            TextJustify::Left,
        );

        assert_eq!(
            p.text(Rect::new(0, 0, 100, 20), &style, Color::BLACK, "abcd"),
            Size::new(20, 10)
        );
        assert_eq!(
            p.text(Rect::new(0, 0, 8, 20), &style, Color::BLACK, "abcd"),
            Size::new(8, 10)
        );
    }

    #[test]
    fn policy_is_direct_draw() {
        assert_eq!(
            RecordingPainter::default().cache_policy(),
            CachePolicy::DirectDraw
        );
    }

    #[test]
    fn headless_backend_scripts_input_and_records_drawing() {
        let mut b = HeadlessBackend::new(Size::new(10, 10));

        b.push_event(InputEvent::Exposed);
        assert_eq!(b.poll_events(None), vec![InputEvent::Exposed]);
        assert_eq!(b.poll_events(None), vec![InputEvent::Quit]);

        b.push_event(InputEvent::Exposed);
        b.end_batch();
        b.push_event(InputEvent::Wake);
        assert_eq!(b.poll_events(None), vec![InputEvent::Exposed]);
        assert_eq!(b.poll_events(None), vec![InputEvent::Wake]);
        assert_eq!(b.poll_events(None), vec![InputEvent::Quit]);

        b.paint_widget(3, Size::new(4, 4), &mut |p| p.fill(Color::RED));
        b.draw_widget(3, Rect::new(0, 0, 4, 4), Rect::new(0, 0, 4, 4));
        b.present();
        b.set_clipboard_text("hi");

        assert_eq!(b.painted, vec![(3, vec![PaintCall::Fill(Color::RED)])]);
        assert_eq!(b.draws.len(), 1);
        assert_eq!(b.frames, 1);
        assert!(b.has_clipboard_text());
        assert_eq!(b.clipboard_reads, 0, "checking for text is not a read");
        assert_eq!(b.clipboard_text().as_deref(), Some("hi"));
        assert_eq!(b.clipboard_reads, 1);
        assert!(b.open_url("https://example.com").is_ok());
        assert_eq!(b.opened_urls, vec!["https://example.com"]);
    }

    /// A white triangle, textured from corner to corner.
    fn mesh() -> Vec<MeshVertex> {
        use crate::geometry::vector;

        vec![
            MeshVertex::new(vector(0.0, 0.0), Color::WHITE, vector(0.0, 0.0)),
            MeshVertex::new(vector(8.0, 0.0), Color::WHITE, vector(1.0, 0.0)),
            MeshVertex::new(vector(0.0, 8.0), Color::WHITE, vector(0.0, 1.0)),
        ]
    }

    #[test]
    fn meshes_and_their_textures_are_checked_and_recorded() {
        let mut p = RecordingPainter::default();
        let texture = p
            .create_mesh_texture(Size::new(1, 1), &[1, 2, 3, 4])
            .unwrap();

        p.update_mesh_texture(texture, Rect::new(0, 0, 1, 1), &[5, 6, 7, 8])
            .unwrap();
        p.draw_mesh(&mesh(), &[0, 1, 2], Some(texture)).unwrap();
        p.free_mesh_texture(texture);

        assert!(p.draw_mesh(&mesh(), &[0, 1, 2], Some(texture)).is_err());
        assert!(p.draw_mesh(&mesh(), &[0, 1, 5], None).is_err());
        assert!(p.create_mesh_texture(Size::new(2, 2), &[0; 4]).is_err());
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
    fn mesh_textures_last_across_paints_and_reach_render_to_image() {
        let mut backend = HeadlessBackend::new(Size::new(10, 10));
        let mut texture = None;

        backend.paint_widget(1, Size::new(8, 8), &mut |p| {
            texture = p
                .create_mesh_texture(Size::new(1, 1), &[0, 0, 255, 255])
                .ok();
        });
        backend.paint_widget(1, Size::new(8, 8), &mut |p| {
            p.draw_mesh(&mesh(), &[0, 1, 2], texture).unwrap();
        });

        let image = backend
            .render_to_image(Size::new(8, 8), 1.0, &mut |p| {
                p.fill(Color::WHITE);
                p.draw_mesh(&mesh(), &[0, 1, 2], texture).unwrap();
            })
            .unwrap();

        assert_eq!(&image.pixels()[0..4], &[0, 0, 255, 255]);
        assert_eq!(
            &image.pixels()[(7 * 8 + 7) * 4..(7 * 8 + 8) * 4],
            &[255, 255, 255, 255]
        );
        assert_eq!(backend.meshes.len(), 1);
    }
}
