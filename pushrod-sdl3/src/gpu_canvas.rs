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

//! # GPU Canvas
//!
//! A `Widget` that renders 3D with `SDL3`'s GPU API, and is composed with the rest of the window
//! on the GPU, without a copy through memory.
//!
//! It takes two steps:
//!
//! 1. Before the first window opens, call [`use_gpu_device`] with the shader formats the
//!    application ships.  Every window opened afterward draws with `SDL3`'s GPU renderer, on one
//!    GPU [`Device`] the whole process shares.
//! 2. Add a [`GpuCanvas`].  Its draw closure receives a [`GpuFrame`]: the device, a color texture
//!    and a depth texture the size of the canvas in physical pixels, the canvas's logical size,
//!    and the scale factor.  The closure acquires a command buffer from the device, records its
//!    render passes into the two textures, and submits it.  The canvas then draws the color
//!    texture into the window like any other `Widget`, so other `Widget`s draw over and around
//!    it.
//!
//! The closure creates what it draws with (shaders, pipelines, buffers, textures) the first time
//! it runs, and keeps it: the device does not exist before the window opens.  Shaders come in the
//! format the device takes ([`Device::get_shader_formats`]): SPIR-V on Vulkan, MSL on Metal, DXIL
//! on Direct3D 12.  Pipelines use [`COLOR_FORMAT`] and [`DEPTH_FORMAT`] for their targets.
//!
//! The textures are created again when the canvas is resized or the scale factor changes, and
//! they keep their contents between frames.  The color texture is copied as it is, without
//! blending: clear it with an opaque color.
//!
//! Redraw is on demand by default: the closure runs only when the `Widget` is invalidated.  In
//! continuous mode ([`GpuCanvas::continuous`]) it runs on every frame, at the display rate.  An
//! optional event closure receives pointer, keyboard, text, and focus events like any `Widget`'s,
//! and gives the canvas a place in the Tab order.  All of this works as it does for
//! [`SdlCanvas`](crate::sdl_canvas::SdlCanvas).
//!
//! Where there is no GPU device (the application did not call [`use_gpu_device`], the machine has
//! no driver for it, or the backend is the headless one used in tests) the `Widget` draws a
//! labelled placeholder instead: a white box with a black border and its name, or "GPU canvas",
//! in the middle.

use crate::sdl_canvas::{EventFn, default_events, keep_state, paint_placeholder};
use pushrod::cache::CacheHint;
use pushrod::color::Color;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{Point, Size, to_physical_size};
use pushrod::paint::Painter;
use pushrod::widget::{Behavior, Widget, WidgetCore};
use sdl3::Error;
use sdl3::gpu::{
    Device, SampleCount, ShaderFormat, Texture, TextureCreateInfo, TextureFormat, TextureType,
    TextureUsage,
};
use sdl3::render::Canvas;
use sdl3::sys::blendmode::SDL_BLENDMODE_NONE;
use sdl3::sys::pixels::SDL_PIXELFORMAT_RGBA32;
use sdl3::sys::properties::{
    SDL_CreateProperties, SDL_DestroyProperties, SDL_SetNumberProperty, SDL_SetPointerProperty,
};
use sdl3::sys::render::{
    SDL_CreateGPURenderer, SDL_CreateTextureWithProperties, SDL_DestroyTexture, SDL_FlushRenderer,
    SDL_PROP_TEXTURE_CREATE_ACCESS_NUMBER, SDL_PROP_TEXTURE_CREATE_FORMAT_NUMBER,
    SDL_PROP_TEXTURE_CREATE_GPU_TEXTURE_POINTER, SDL_PROP_TEXTURE_CREATE_HEIGHT_NUMBER,
    SDL_PROP_TEXTURE_CREATE_WIDTH_NUMBER, SDL_RenderTexture, SDL_Renderer, SDL_SetTextureBlendMode,
    SDL_SetTextureScaleMode, SDL_TEXTUREACCESS_STATIC,
};
use sdl3::sys::surface::SDL_SCALEMODE_NEAREST;
use sdl3::video::Window;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};

/// The format of the color texture a [`GpuCanvas`] is drawn into: a pipeline's color target
/// description must name it.
pub const COLOR_FORMAT: TextureFormat = TextureFormat::R8g8b8a8Unorm;

/// The format of the depth texture a [`GpuCanvas`] offers: a pipeline that tests depth must name
/// it as its depth stencil format.
pub const DEPTH_FORMAT: TextureFormat = TextureFormat::D16Unorm;

/// The closure that draws the canvas: the frame and the data.
type DrawFn<S> = dyn FnMut(&GpuFrame<'_>, &S) -> Result<(), Box<dyn std::error::Error>>;

/// The label the placeholder shows for a canvas with no name.
const PLACEHOLDER_LABEL: &str = "GPU canvas";

/// The shader formats given to [`use_gpu_device`]; zero until it is called.
static REQUESTED: AtomicU32 = AtomicU32::new(0);

thread_local! {
    /// The GPU device behind each GPU renderer, by the renderer's address, from the moment the
    /// window opens until its backend is dropped.
    static DEVICES: RefCell<HashMap<usize, Device>> = RefCell::new(HashMap::new());
}

/// Asks every window opened from now on to draw with `SDL3`'s GPU renderer, on one GPU device
/// shared by the process, so [`GpuCanvas`] can render 3D into the window.
///
/// Call it once, before the first window opens (before [`run`](crate::run),
/// [`Sdl3Backend::new`](crate::Sdl3Backend::new), or
/// [`Application::open_window`](crate::Application::open_window)).  `formats` names the shader
/// formats the application ships; `SDL3` chooses a GPU driver that takes one of them (and
/// needs SPIR-V, MSL, or DXIL among them for its own drawing).
///
/// If no device can be created (no driver takes those formats, or there is no GPU), a warning is
/// logged, the window opens with `SDL3`'s usual renderer, and every `GpuCanvas` shows its
/// placeholder.
///
/// # Arguments
///
/// * `formats` - The shader formats the application can supply, combined with `|`.
///
/// # Examples
///
/// ```rust
/// use pushrod_sdl3::gpu_canvas::use_gpu_device;
/// use pushrod_sdl3::sdl3::gpu::ShaderFormat;
///
/// // The application ships each shader as SPIR-V, MSL, and DXIL.
/// use_gpu_device(ShaderFormat::SPIRV | ShaderFormat::MSL | ShaderFormat::DXIL);
/// ```
pub fn use_gpu_device(formats: ShaderFormat) {
    REQUESTED.store(formats.0.0, Ordering::Relaxed);
}

/// Returns the shader formats the application asked a GPU device for.
///
/// # Returns
///
/// The formats given to [`use_gpu_device`], or `None` if it was not called.
pub(crate) fn requested_formats() -> Option<ShaderFormat> {
    let bits = REQUESTED.load(Ordering::Relaxed);

    (bits != 0).then_some(ShaderFormat(sdl3::sys::gpu::SDL_GPUShaderFormat(bits)))
}

/// Creates a window's renderer on a GPU device, and remembers the device for the canvases drawn
/// with that renderer.
///
/// # Arguments
///
/// * `device` - The process's GPU device.
/// * `window` - The window to draw into.
///
/// # Returns
///
/// The renderer.
///
/// # Errors
///
/// Returns the window and the `SDL3` message if the renderer cannot be created, so the caller
/// can create the usual renderer instead.
pub(crate) fn create_renderer(
    device: &Device,
    window: Window,
) -> Result<Canvas<Window>, (Window, String)> {
    // SAFETY: the device and the window are alive, and this runs on the thread that created
    // both.
    let raw = unsafe { SDL_CreateGPURenderer(device.raw(), window.raw()) };

    if raw.is_null() {
        return Err((window, sdl3::get_error().to_string()));
    }

    DEVICES.with_borrow_mut(|devices| devices.insert(raw as usize, device.clone()));

    // SAFETY: `raw` is the renderer just created for `window`.
    Ok(unsafe { Canvas::from_window_and_renderer(window, raw) })
}

/// Forgets a renderer's GPU device, when its backend is dropped.
///
/// # Arguments
///
/// * `renderer` - The renderer about to be destroyed.
pub(crate) fn forget_renderer(renderer: *mut SDL_Renderer) {
    DEVICES.with_borrow_mut(|devices| devices.remove(&(renderer as usize)));
}

/// Returns the GPU device a renderer draws with.
///
/// # Arguments
///
/// * `renderer` - The renderer.
///
/// # Returns
///
/// The device, or `None` if the renderer was not created on one.
fn device_of(renderer: *mut SDL_Renderer) -> Option<Device> {
    DEVICES.with_borrow(|devices| devices.get(&(renderer as usize)).cloned())
}

/// What a [`GpuCanvas`]'s draw closure renders one frame with.
///
/// The closure acquires a command buffer from [`GpuFrame::device`], begins a render pass with
/// [`GpuFrame::color`] as its color target (and [`GpuFrame::depth`] as its depth target, if it
/// tests depth), draws, ends the pass, and submits the command buffer.
pub struct GpuFrame<'a> {
    device: &'a Device,
    color: &'a Texture<'static>,
    depth: &'a Texture<'static>,
    size: Size,
    scale: f32,
}

impl fmt::Debug for GpuFrame<'_> {
    /// Formats the frame's sizes; the device and the textures cannot be printed.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GpuFrame")
            .field("size", &self.size)
            .field("pixel_size", &self.pixel_size())
            .field("scale", &self.scale)
            .finish_non_exhaustive()
    }
}

impl GpuFrame<'_> {
    /// Returns the GPU device the window is drawn with.  Create shaders, pipelines, buffers, and
    /// textures on it, and acquire the frame's command buffer from it.
    ///
    /// # Returns
    ///
    /// The device.
    pub fn device(&self) -> &Device {
        self.device
    }

    /// Returns the texture the canvas shows: the color target of the closure's render pass.  Its
    /// format is [`COLOR_FORMAT`], and it keeps its contents between frames.
    ///
    /// # Returns
    ///
    /// The color texture, [`GpuFrame::pixel_size`] in size.
    pub fn color(&self) -> &Texture<'static> {
        self.color
    }

    /// Returns a depth buffer the size of the color texture, for a render pass that tests depth.
    /// Its format is [`DEPTH_FORMAT`].
    ///
    /// # Returns
    ///
    /// The depth texture.
    pub fn depth(&self) -> &Texture<'static> {
        self.depth
    }

    /// Returns the canvas's size in logical pixels.
    ///
    /// # Returns
    ///
    /// The size.
    pub fn size(&self) -> Size {
        self.size
    }

    /// Returns the size of the color and depth textures, in physical pixels: the logical size
    /// times the scale factor.
    ///
    /// # Returns
    ///
    /// The width and the height.
    pub fn pixel_size(&self) -> (u32, u32) {
        (self.color.width(), self.color.height())
    }

    /// Returns the window's scale factor: physical pixels per logical pixel.
    ///
    /// # Returns
    ///
    /// The scale factor.
    pub fn scale(&self) -> f32 {
        self.scale
    }
}

/// The textures a canvas renders into, and the device they belong to.
struct Target {
    /// The address of the device that created the textures.
    device: usize,
    /// What the canvas shows.
    color: Texture<'static>,
    /// The depth buffer offered to the draw closure.
    depth: Texture<'static>,
}

impl Target {
    /// Creates the color and depth textures.
    ///
    /// # Arguments
    ///
    /// * `device` - The GPU device.
    /// * `width`, `height` - The size in physical pixels; at least one each.
    ///
    /// # Returns
    ///
    /// The target.
    ///
    /// # Errors
    ///
    /// Returns the `SDL3` error if a texture cannot be created.
    fn new(device: &Device, width: u32, height: u32) -> Result<Self, Error> {
        let texture = |format, usage| {
            device.create_texture(
                TextureCreateInfo::new()
                    .with_type(TextureType::_2D)
                    .with_format(format)
                    .with_usage(usage)
                    .with_width(width)
                    .with_height(height)
                    .with_layer_count_or_depth(1)
                    .with_num_levels(1)
                    .with_sample_count(SampleCount::NoMultiSampling),
            )
        };

        Ok(Self {
            device: device.raw() as usize,
            color: texture(
                COLOR_FORMAT,
                TextureUsage::COLOR_TARGET | TextureUsage::SAMPLER,
            )?,
            depth: texture(DEPTH_FORMAT, TextureUsage::DEPTH_STENCIL_TARGET)?,
        })
    }

    /// Returns whether the textures belong to `device` and have this size.
    ///
    /// # Arguments
    ///
    /// * `device` - The GPU device drawing the window now.
    /// * `width`, `height` - The size wanted, in physical pixels.
    ///
    /// # Returns
    ///
    /// `true` if the textures can be drawn into as they are.
    fn fits(&self, device: &Device, width: u32, height: u32) -> bool {
        self.device == device.raw() as usize
            && self.color.width() == width
            && self.color.height() == height
    }
}

/// A `Widget` that renders 3D with `SDL3`'s GPU API, drawn by an application closure.
///
/// `S` is the data the closures share: the draw closure reads it, and the event closure may
/// change it.  [`GpuCanvas::new`] creates a canvas with no data (`S` is `()`);
/// [`GpuCanvas::with_data`] attaches some.
///
/// The canvas needs the GPU renderer: call [`use_gpu_device`] before the window opens.  It
/// always keeps a texture of its own ([`CacheHint::Own`]).
///
/// # Examples
///
/// ```rust
/// use pushrod::geometry::{point, size};
/// use pushrod_sdl3::gpu_canvas::GpuCanvas;
/// use pushrod_sdl3::sdl3::gpu::{ColorTargetInfo, LoadOp, StoreOp};
/// use pushrod_sdl3::sdl3::pixels::Color;
///
/// // A canvas cleared to gray by a render pass of its own.
/// let canvas = GpuCanvas::new(point(10, 10), size(320, 240), |frame, _| {
///     let device = frame.device();
///     let commands = device.acquire_command_buffer()?;
///     let targets = [ColorTargetInfo::default()
///         .with_texture(frame.color())
///         .with_load_op(LoadOp::CLEAR)
///         .with_store_op(StoreOp::STORE)
///         .with_clear_color(Color::RGB(128, 128, 128))];
///     let pass = device.begin_render_pass(&commands, &targets, None)?;
///
///     // Bind a pipeline and draw here.
///     device.end_render_pass(pass);
///     commands.submit()?;
///     Ok(())
/// });
/// ```
pub struct GpuCanvas<S: 'static = ()> {
    core: WidgetCore,
    data: S,
    draw: RefCell<Box<DrawFn<S>>>,
    /// The textures the draw closure renders into; created by the first paint with a device.
    target: RefCell<Option<Target>>,
    on_event: Option<Box<EventFn<S>>>,
    /// The event classes the application chose, before the timer class continuous mode adds.
    events: EventMask,
    continuous: bool,
}

impl<S> fmt::Debug for GpuCanvas<S> {
    /// Formats the canvas's shared state; the closures and the textures cannot be printed.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GpuCanvas")
            .field("core", &self.core)
            .field("continuous", &self.continuous)
            .field("has_event_closure", &self.on_event.is_some())
            .finish_non_exhaustive()
    }
}

impl<S> Widget for GpuCanvas<S> {
    /// Returns the widget's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the widget's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Runs the draw closure on the GPU device and draws its color texture into the widget, or
    /// draws the labelled placeholder when the painter has no GPU renderer.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the widget.
    fn paint(&self, p: &mut dyn Painter) {
        let size = self.get_size();
        let scale = p.scale_factor();

        p.fill(Color::WHITE);

        let drawn = p
            .native_target()
            .and_then(|target| target.downcast_mut::<Canvas<Window>>())
            .is_some_and(|canvas| self.render(canvas, size, scale));

        if !drawn {
            paint_placeholder(p, size, self.name().unwrap_or(PLACEHOLDER_LABEL));
        }
    }

    /// In continuous mode, repaints on each [`Event::Tick`] and asks for the next one.  Then
    /// passes the event to the event closure, if there is one, and invalidates the canvas so the
    /// draw closure shows whatever the closure changed.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the widget.
    /// * `ctx` - The context the closure uses to emit or post events.
    ///
    /// # Returns
    ///
    /// What the event closure returns; [`Propagation::Continue`] when there is none.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if self.continuous && matches!(event, Event::Tick { .. }) {
            self.set_invalidated(true);
            ctx.request_animation();
        }

        let Some(on_event) = self.on_event.as_mut() else {
            return Propagation::Continue;
        };
        let propagation = on_event(&mut self.data, event, ctx);

        self.set_invalidated(true);
        propagation
    }
}

impl GpuCanvas<()> {
    /// Creates a canvas with no data, drawn by `draw`.
    ///
    /// # Arguments
    ///
    /// * `origin` - The upper left-hand corner, relative to the parent.
    /// * `size` - The width and height in logical pixels.
    /// * `draw` - Renders the canvas: the frame (the device and the textures to render into) and
    ///   the (empty) data.  It runs when the canvas is invalidated, or on every frame in
    ///   continuous mode.  An error it returns (an `SDL3` error passed on with `?`, or any other)
    ///   is logged, and the frame shows what was drawn before it.
    ///
    /// # Returns
    ///
    /// The new `GpuCanvas`.
    pub fn new(
        origin: Point,
        size: Size,
        draw: impl FnMut(&GpuFrame<'_>, &()) -> Result<(), Box<dyn std::error::Error>> + 'static,
    ) -> Self {
        Self::with_data(origin, size, (), draw)
    }
}

impl<S> GpuCanvas<S> {
    /// Creates a canvas that carries `data`, drawn by `draw`.
    ///
    /// # Arguments
    ///
    /// * `origin` - The upper left-hand corner, relative to the parent.
    /// * `size` - The width and height in logical pixels.
    /// * `data` - The data the closures share.
    /// * `draw` - Renders the canvas: the frame (the device and the textures to render into) and
    ///   the data.  It runs when the canvas is invalidated, or on every frame in continuous
    ///   mode.  An error it returns (an `SDL3` error passed on with `?`, or any other) is logged,
    ///   and the frame shows what was drawn before it.
    ///
    /// # Returns
    ///
    /// The new `GpuCanvas`.
    pub fn with_data(
        origin: Point,
        size: Size,
        data: S,
        draw: impl FnMut(&GpuFrame<'_>, &S) -> Result<(), Box<dyn std::error::Error>> + 'static,
    ) -> Self {
        let mut canvas = Self {
            core: WidgetCore::new(origin, size),
            data,
            draw: RefCell::new(Box::new(draw)),
            target: RefCell::new(None),
            on_event: None,
            events: EventMask::NONE,
            continuous: false,
        };

        // Native drawing can't be moved into a parent's texture.
        canvas.set_cache_hint(CacheHint::Own);
        canvas
    }

    /// Sets the closure that receives the canvas's events, subscribes the canvas to pointer,
    /// scroll, keyboard, text, and focus events (change that with
    /// [`GpuCanvas::with_event_mask`]), and makes it focusable, so it takes its place in the Tab
    /// order.
    ///
    /// The canvas is invalidated after every event it handles, so the draw closure always shows
    /// the closure's changes.
    ///
    /// # Arguments
    ///
    /// * `on_event` - Receives the data, the event, and the context; returns whether the event
    ///   keeps travelling to the canvas's parents.
    ///
    /// # Returns
    ///
    /// The canvas, for chaining.
    #[must_use]
    pub fn on_event(
        mut self,
        on_event: impl FnMut(&mut S, &Event, &mut EventCtx) -> Propagation + 'static,
    ) -> Self {
        self.on_event = Some(Box::new(on_event));
        self.set_behavior(self.behavior() | Behavior::FOCUSABLE);
        self.events = default_events();
        self.apply_event_mask();
        self
    }

    /// Chooses which classes of events the canvas receives.  Call it after
    /// [`GpuCanvas::on_event`].  Continuous mode adds the timer class it needs.
    ///
    /// # Arguments
    ///
    /// * `mask` - The event classes to receive.
    ///
    /// # Returns
    ///
    /// The canvas, for chaining.
    #[must_use]
    pub fn with_event_mask(mut self, mask: EventMask) -> Self {
        self.events = mask;
        self.apply_event_mask();
        self
    }

    /// Turns on continuous mode: the draw closure runs on every frame, at the display rate,
    /// instead of only when the canvas is invalidated.  The first frame still has to be asked
    /// for: call `engine.widgets().request_animation(id)` after adding the canvas.
    ///
    /// # Returns
    ///
    /// The canvas, for chaining.
    #[must_use]
    pub fn continuous(mut self) -> Self {
        self.set_continuous(true);
        self
    }

    /// Starts or stops continuous mode.  After starting it, ask for the first frame with
    /// `ctx.request_animation()` (inside event handling) or
    /// `engine.widgets().request_animation(id)`; stopping it takes effect on the next frame,
    /// and the canvas then redraws only when invalidated.
    ///
    /// # Arguments
    ///
    /// * `continuous` - `true` to redraw on every frame.
    pub fn set_continuous(&mut self, continuous: bool) {
        self.continuous = continuous;
        self.apply_event_mask();
        self.set_invalidated(true);
    }

    /// Returns whether the canvas redraws on every frame.
    ///
    /// # Returns
    ///
    /// `true` in continuous mode.
    pub fn is_continuous(&self) -> bool {
        self.continuous
    }

    /// Returns the data the closures share.
    ///
    /// # Returns
    ///
    /// A reference to the data.
    pub fn data(&self) -> &S {
        &self.data
    }

    /// Returns the data for modification, and invalidates the canvas so the draw closure runs
    /// again.
    ///
    /// # Returns
    ///
    /// A mutable reference to the data.
    pub fn data_mut(&mut self) -> &mut S {
        self.set_invalidated(true);
        &mut self.data
    }

    /// Replaces the data and invalidates the canvas.
    ///
    /// # Arguments
    ///
    /// * `data` - The new data.
    pub fn set_data(&mut self, data: S) {
        self.data = data;
        self.set_invalidated(true);
    }

    /// Sets the widget's event mask: the classes the application chose, plus the timer class in
    /// continuous mode.
    fn apply_event_mask(&mut self) {
        let mask = if self.continuous {
            self.events | EventMask::TIMER
        } else {
            self.events
        };

        self.core.set_event_mask(mask);
    }

    /// Runs the draw closure on the renderer's GPU device, then draws the color texture over the
    /// whole widget.
    ///
    /// # Arguments
    ///
    /// * `canvas` - The renderer, targeting the widget's texture.
    /// * `size` - The widget's size in logical pixels.
    /// * `scale` - Physical pixels per logical pixel.
    ///
    /// # Returns
    ///
    /// `true` if the color texture was drawn; `false` if the renderer has no GPU device or the
    /// textures could not be created, so the placeholder is shown.
    fn render(&self, canvas: &mut Canvas<Window>, size: Size, scale: f32) -> bool {
        let Some(device) = device_of(canvas.raw()) else {
            return false;
        };
        let physical = to_physical_size(size, scale);
        let (width, height) = (physical.w.max(1), physical.h.max(1));
        let mut slot = self.target.borrow_mut();

        if !slot
            .as_ref()
            .is_some_and(|target| target.fits(&device, width, height))
        {
            *slot = match Target::new(&device, width, height) {
                Ok(target) => Some(target),
                Err(error) => {
                    log::warn!(
                        target: crate::LOG_TARGET,
                        "[gpu_canvas::render] Could not create the canvas's textures: {error}"
                    );
                    None
                }
            };
        }

        let Some(target) = slot.as_ref() else {
            return false;
        };

        // SDL requires what the renderer has queued to be flushed before the device is used
        // directly.
        // SAFETY: the renderer is alive for as long as `canvas`.
        unsafe { SDL_FlushRenderer(canvas.raw()) };

        let frame = GpuFrame {
            device: &device,
            color: &target.color,
            depth: &target.depth,
            size,
            scale,
        };

        // `paint` is not re-entered, so the closure is free; if it somehow is not, the frame
        // shows what was drawn before.
        if let Ok(mut draw) = self.draw.try_borrow_mut()
            && let Err(error) = draw(&frame, &self.data)
        {
            log::warn!(
                target: crate::LOG_TARGET,
                "[gpu_canvas::render] The draw closure failed: {error}"
            );
        }

        let mut shown = false;

        keep_state(canvas, |canvas| {
            canvas.set_clip_rect(None);
            canvas.set_viewport(None);

            if canvas.set_scale(1.0, 1.0).is_ok() {
                shown = show(canvas, &target.color);
            }
        });

        shown
    }
}

/// Draws a GPU texture over the renderer's whole target, as it is: the renderer samples the
/// texture on the GPU, so its pixels never pass through memory.
///
/// # Arguments
///
/// * `canvas` - The GPU renderer, with no clip, the whole target as its viewport, and a scale of
///   one.
/// * `color` - A texture of [`COLOR_FORMAT`], created on the renderer's device.
///
/// # Returns
///
/// `true` if the texture was drawn.
fn show(canvas: &mut Canvas<Window>, color: &Texture<'static>) -> bool {
    let renderer = canvas.raw();

    // SAFETY: the renderer is alive for as long as `canvas`, and `color` is a live texture of
    // the renderer's device, in the GPU format of `SDL_PIXELFORMAT_RGBA32`.  The `SDL_Texture`
    // only borrows it: destroying the `SDL_Texture` first flushes the copy queued with it, and
    // leaves the GPU texture alone.
    unsafe {
        let props = SDL_CreateProperties();

        SDL_SetNumberProperty(
            props,
            SDL_PROP_TEXTURE_CREATE_FORMAT_NUMBER,
            i64::from(SDL_PIXELFORMAT_RGBA32.0),
        );
        SDL_SetNumberProperty(
            props,
            SDL_PROP_TEXTURE_CREATE_ACCESS_NUMBER,
            i64::from(SDL_TEXTUREACCESS_STATIC.0),
        );
        SDL_SetNumberProperty(
            props,
            SDL_PROP_TEXTURE_CREATE_WIDTH_NUMBER,
            i64::from(color.width()),
        );
        SDL_SetNumberProperty(
            props,
            SDL_PROP_TEXTURE_CREATE_HEIGHT_NUMBER,
            i64::from(color.height()),
        );
        SDL_SetPointerProperty(
            props,
            SDL_PROP_TEXTURE_CREATE_GPU_TEXTURE_POINTER,
            color.raw().cast(),
        );

        let texture = SDL_CreateTextureWithProperties(renderer, props);

        SDL_DestroyProperties(props);

        if texture.is_null() {
            log::warn!(
                target: crate::LOG_TARGET,
                "[gpu_canvas::show] Could not hand the texture to the renderer: {}",
                sdl3::get_error()
            );

            return false;
        }

        SDL_SetTextureBlendMode(texture, SDL_BLENDMODE_NONE);
        SDL_SetTextureScaleMode(texture, SDL_SCALEMODE_NEAREST);

        let drawn = SDL_RenderTexture(renderer, texture, std::ptr::null(), std::ptr::null());

        SDL_DestroyTexture(texture);
        drawn
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pushrod::backend::headless::{PaintCall, RecordingPainter};
    use pushrod::cache::WidgetCache;
    use pushrod::engine::Engine;
    use pushrod::geometry::{point, size};
    use pushrod::input::{InputEvent, Key, Modifiers};
    use pushrod::root_widget::RootWidget;
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    /// A canvas whose draw closure counts its runs.
    fn counting() -> (GpuCanvas, Rc<Cell<u32>>) {
        let runs = Rc::new(Cell::new(0));
        let seen = Rc::clone(&runs);
        let canvas = GpuCanvas::new(point(0, 0), size(100, 40), move |_, _| {
            seen.set(seen.get() + 1);
            Ok(())
        });

        (canvas, runs)
    }

    /// A canvas at `x` that counts the letter keys pressed while it has the focus, and lets
    /// the others (Tab) go on.
    fn keyed(x: i32) -> GpuCanvas<u32> {
        GpuCanvas::with_data(point(x, 0), size(40, 40), 0, |_, _| Ok(())).on_event(
            |keys, event, _| {
                if let Event::KeyPressed {
                    key: Key::Char(_), ..
                } = event
                {
                    *keys += 1;
                    return Propagation::Stop;
                }

                Propagation::Continue
            },
        )
    }

    /// Presses a key.
    fn press(cache: &mut WidgetCache, key: Key) {
        cache.handle_event(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
    }

    #[test]
    fn without_a_gpu_device_it_draws_a_labelled_placeholder() {
        let (canvas, runs) = counting();
        let mut p = RecordingPainter::default();

        canvas.paint(&mut p);

        assert_eq!(runs.get(), 0, "the draw closure needs the GPU device");
        assert_eq!(p.calls.first(), Some(&PaintCall::Fill(Color::WHITE)));
        assert!(
            p.calls
                .iter()
                .any(|c| matches!(c, PaintCall::Text(_, msg, _) if msg == PLACEHOLDER_LABEL)),
            "{:?}",
            p.calls
        );
        assert!(p.calls.iter().any(|c| matches!(c, PaintCall::Rect(..))));
    }

    #[test]
    fn the_placeholder_shows_the_canvas_name() {
        let (mut canvas, _) = counting();
        let mut p = RecordingPainter::default();

        canvas.set_name(Some("Viewport"));
        canvas.paint(&mut p);

        assert!(
            p.calls
                .iter()
                .any(|c| matches!(c, PaintCall::Text(_, msg, _) if msg == "Viewport"))
        );
    }

    #[test]
    fn it_keeps_a_texture_of_its_own() {
        let (canvas, _) = counting();

        assert_eq!(canvas.cache_hint(), CacheHint::Own);
    }

    #[test]
    fn the_formats_are_the_ones_every_gpu_driver_supports() {
        assert_eq!(COLOR_FORMAT, TextureFormat::R8g8b8a8Unorm);
        assert_eq!(DEPTH_FORMAT, TextureFormat::D16Unorm);
    }

    #[test]
    fn without_an_event_closure_it_hears_nothing_and_takes_no_focus() {
        let (canvas, _) = counting();

        assert_eq!(canvas.event_mask(), EventMask::NONE);
        assert!(!canvas.is_focusable());
    }

    #[test]
    fn an_event_closure_subscribes_to_input_and_makes_the_canvas_focusable() {
        let canvas = keyed(0);

        assert!(canvas.is_focusable());

        for class in [
            EventMask::POINTER_BUTTONS,
            EventMask::KEYBOARD,
            EventMask::TEXT,
            EventMask::FOCUS,
        ] {
            assert!(canvas.event_mask().contains(class));
        }
    }

    #[test]
    fn tab_moves_the_focus_between_canvases_and_keys_reach_the_focused_one() {
        let mut cache = WidgetCache::new();

        cache.add(Box::new(RootWidget::new(size(200, 100))));
        let first = cache.add_child(0, Box::new(keyed(0)));
        let second = cache.add_child(0, Box::new(keyed(50)));

        press(&mut cache, Key::Tab);
        assert_eq!(cache.focused(), Some(first));

        press(&mut cache, Key::Tab);
        assert_eq!(cache.focused(), Some(second));

        press(&mut cache, Key::Char('a'));
        assert_eq!(
            cache.get_as::<GpuCanvas<u32>>(first).map(|c| *c.data()),
            Some(0)
        );
        assert_eq!(
            cache.get_as::<GpuCanvas<u32>>(second).map(|c| *c.data()),
            Some(1)
        );
    }

    #[test]
    fn continuous_mode_adds_the_timer_class_and_keeps_the_chosen_ones() {
        let (canvas, _) = counting();
        let mut canvas = canvas
            .on_event(|_, _, _| Propagation::Continue)
            .with_event_mask(EventMask::KEYBOARD)
            .continuous();

        assert!(canvas.is_continuous());
        assert_eq!(canvas.event_mask(), EventMask::KEYBOARD | EventMask::TIMER);

        canvas.set_continuous(false);

        assert!(!canvas.is_continuous());
        assert_eq!(canvas.event_mask(), EventMask::KEYBOARD);
    }

    #[test]
    fn continuous_mode_repaints_on_every_frame_until_it_stops() {
        let mut engine: Engine<()> = Engine::new(size(200, 100), 60);
        let (canvas, _) = counting();
        let id = engine.add_widget(canvas.continuous());
        let start = Instant::now();

        engine.widgets().request_animation(id);

        for frame in 0..3 {
            engine.advance(start + Duration::from_millis(16 * frame), &mut ());
            assert!(engine.widgets().get(id).is_some_and(|c| c.is_invalidated()));
            assert!(engine.widgets().animation_requested());
            if let Some(canvas) = engine.widgets().get_mut(id) {
                canvas.set_invalidated(false);
            }
        }

        if let Some(canvas) = engine.widgets().get_as_mut::<GpuCanvas>(id) {
            canvas.set_continuous(false);
        }
        engine.advance(start + Duration::from_millis(64), &mut ());
        engine.advance(start + Duration::from_millis(80), &mut ());
        assert!(!engine.widgets().animation_requested());
    }

    #[test]
    fn changing_the_data_invalidates_the_canvas() {
        let mut canvas = GpuCanvas::with_data(point(0, 0), size(10, 10), 1u8, |_, _| Ok(()));

        canvas.set_invalidated(false);
        *canvas.data_mut() = 2;
        assert!(canvas.is_invalidated());
        assert_eq!(*canvas.data(), 2);

        canvas.set_invalidated(false);
        canvas.set_data(3);
        assert!(canvas.is_invalidated());
        assert_eq!(*canvas.data(), 3);
    }
}
