// Sdl2Backend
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

//! The `SDL2` [`Backend`]: window, canvas, input pump, per-widget textures, clipboard, and URLs,
//! plus [`event_loop`], which builds a window and starts the engine's loop on it.

use crate::alpha;
use crate::compositor::Compositor;
use crate::context::SdlContext;
use crate::cursor::PointerCursor;
use crate::font::{FontCache, FontNotice};
use crate::image_cache::{ImageCache, ImageLimits};
use crate::input::{InputContext, to_input_events, touch_device_type};
use crate::mesh::MeshTextures;
use crate::painter::{Sdl2Painter, to_sdl_color, to_sdl_rect};
use crate::scale::{blit_rects, window_scale};
use crate::texture::TextureStore;
use crate::windows::Inbox;
use pushrod::backend::{Backend, Waker};
use pushrod::color::Color;
use pushrod::engine::{Engine, EventLoop};
use pushrod::error::Error;
use pushrod::event::{EngineEvent, EventMask};
use pushrod::file_dialog::FileDialog;
use pushrod::geometry::{Point, Rect, Size, to_physical, to_physical_size};
use pushrod::image::Image;
use pushrod::input::{InputEvent, TextInputPurpose};
use pushrod::paint::{CachePolicy, Painter};
use pushrod::pointer::PointerRequest;
use pushrod::preferences::SystemPreferences;
use pushrod::state::WindowPlacement;
use pushrod::widget::WidgetId;
use pushrod::window::{WindowId, WindowOptions};
use sdl2::clipboard::ClipboardUtil;
use sdl2::event::{Event, WindowEvent};
use sdl2::image::SaveSurface;
use sdl2::keyboard::TextInputUtil;
use sdl2::pixels::PixelFormatEnum;
use sdl2::render::{BlendMode, Canvas};
use sdl2::surface::Surface;
use sdl2::video::{Window, WindowPos};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

/// How the window is created.
///
/// # Examples
///
/// ```rust
/// use pushrod::geometry::size;
/// use pushrod_sdl2::WindowSettings;
///
/// let settings = WindowSettings::new("Inventory", size(640, 480));
///
/// assert_eq!(settings.title, "Inventory");
/// assert!(settings.centered);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct WindowSettings {
    /// The window title.
    pub title: String,
    /// The size of the window's drawing area, in logical pixels.  On a high-DPI display the
    /// drawing area has this size times the scale factor in physical pixels.
    pub size: Size,
    /// Whether the window opens centered on the screen.
    pub centered: bool,
    /// Whether the user can resize the window.  The root `Widget` follows the window's size,
    /// and the root layout's minimum size becomes the window's minimum size.
    pub resizable: bool,
    /// The window this one is a dialog of.  While the dialog is open its parent is inert and the
    /// dialog stays above it.  It applies to windows of an [`Application`](crate::Application);
    /// see [`WindowOptions::parent`].
    pub parent: Option<WindowId>,
}

impl WindowSettings {
    /// Creates settings for a centered, fixed-size window.
    ///
    /// # Arguments
    ///
    /// * `title` - The window title.
    /// * `size` - The size of the drawing area in pixels.
    ///
    /// # Returns
    ///
    /// The settings.
    pub fn new(title: impl Into<String>, size: Size) -> Self {
        Self {
            title: title.into(),
            size,
            centered: true,
            resizable: false,
            parent: None,
        }
    }

    /// Makes the window a dialog of another one.  See [`WindowSettings::parent`].
    ///
    /// # Arguments
    ///
    /// * `parent` - The window the dialog belongs to; a callback's own is
    ///   [`Ui::window`](pushrod::engine::Ui::window).
    ///
    /// # Returns
    ///
    /// The settings.
    pub fn with_parent(mut self, parent: WindowId) -> Self {
        self.parent = Some(parent);
        self
    }
}

impl From<WindowSettings> for WindowOptions {
    /// Converts the settings to the form every backend understands, so they can be given to
    /// [`App::open_window`](pushrod::window::App::open_window).
    ///
    /// # Arguments
    ///
    /// * `settings` - The settings.
    ///
    /// # Returns
    ///
    /// The same title, size, and flags.
    fn from(settings: WindowSettings) -> Self {
        let mut options = WindowOptions::new(settings.title, settings.size);

        options.centered = settings.centered;
        options.resizable = settings.resizable;
        options.parent = settings.parent;
        options
    }
}

/// The `SDL2` [`Backend`].
///
/// Each `Widget` paints into its own GPU texture, only when invalidated, and frames are composed
/// by copying the cached textures into an offscreen frame texture, which is copied to the window
/// when presented.  Modal backdrops darken and blur that frame on the GPU.  Text comes from the glyph atlas in the
/// [`FontCache`].
pub struct Sdl2Backend {
    /// The cursor being shown; declared before `context` so it is freed while `SDL2` is running.
    pointer: PointerCursor,
    /// The pointer the engine last asked for, shown again when the mouse comes back from another
    /// window.
    pointer_request: Option<PointerRequest>,
    // Declared before `canvas` so the cached textures are freed while the renderer lives.
    images: ImageCache,
    /// The textures `Widget`s draw meshes with; declared before `canvas` for the same reason.
    meshes: MeshTextures,
    compositor: Compositor,
    canvas: Canvas<Window>,
    /// The window's `SDL2` ID.
    window_id: u32,
    /// What the window shares with the process's other windows.
    context: Rc<SdlContext>,
    /// The input an application with several windows sorted out for this one; `None` for a
    /// window on its own, which takes everything from the event queue.
    inbox: Option<Rc<RefCell<Inbox>>>,
    /// Files of a drop that has begun but not completed.
    drop_pending: Vec<std::path::PathBuf>,
    text_input: TextInputUtil,
    /// The kind of text the focused editor takes; [`TextInputPurpose::Text`] while text input is
    /// off.
    text_input_purpose: TextInputPurpose,
    /// Whether the engine wants text input on; `None` until it says.
    text_input_active: Option<bool>,
    /// The caret rectangle the engine last gave.
    text_input_rect: Option<Rect>,
    /// Whether secure event input is on (macOS; recorded only elsewhere).
    secure_input: bool,
    clipboard: ClipboardUtil,
    /// How many times the clipboard was written, for [`Backend::clipboard_writes`].
    clipboard_writes: u64,
    textures: HashMap<WidgetId, TextureStore>,
    /// Whether the renderer can copy premultiplied textures (see [`crate::alpha`]).
    premultiplied: bool,
    fonts: FontCache,
    applied_mask: EventMask,
    /// Errors that happened since the last [`Backend::take_notices`].
    errors: Vec<Error>,
    /// Every error reported so far, so a failure that repeats on every repaint (a missing font)
    /// is reported once.
    reported: HashSet<Error>,
    /// Physical pixels per logical pixel, as of the last poll.
    scale: f32,
    /// GPU reset events queued by [`Sdl2Backend::simulate_render_reset`], delivered by the next
    /// poll ahead of `SDL2`'s own events.
    simulated: Vec<Event>,
    /// The scale factor set by [`Sdl2Backend::simulate_scale_factor`], used instead of the
    /// window's own until cleared.
    simulated_scale: Option<f32>,
}

impl Drop for Sdl2Backend {
    /// Frees the `Widget` textures and the glyph atlas while the renderer is still alive (the
    /// compositor and the image cache free their own textures, as they are declared before the
    /// canvas), and turns secure event input off if it is still on, so it never outlives the
    /// window.
    fn drop(&mut self) {
        self.context.remove_window(self.window_id);

        for store in self.textures.values_mut() {
            store.destroy();
        }

        // SAFETY: `drop` runs before any field is dropped, so the canvas and its renderer are
        // alive, and a device reset that freed the atlas has already emptied it
        // (`forget_gpu_resources`).
        unsafe { self.fonts.destroy_textures() };

        if self.secure_input
            && let Err(error) = secure_event_input::set(false)
        {
            log::warn!(
                target: crate::LOG_TARGET,
                "[backend::drop] Could not turn secure event input off: {error}"
            );
        }
    }
}

/// The `SDL2` workarounds that keep the platform's input method away from password fields.  How
/// each platform fares is recorded in the "Password fields: SDL2 and SDL3" section of the Text
/// input and IME guide.
mod password_input {
    use sdl2::EventPump;
    use sdl2::keyboard::TextInputUtil;

    /// Turns the input method off for the focused password field while typed keys still arrive
    /// as text.
    ///
    /// Windows: `SDL_StopTextInput` detaches the input method from the window
    /// (`ImmAssociateContext` with no context) but also stops `SDL_TEXTINPUT` events;
    /// re-enabling that event type lets each key's `WM_CHAR` arrive as plain text again, with no
    /// composition and no candidate window.  Replaced by the password text input type in
    /// pushrod-sdl3 (#135).
    ///
    /// # Arguments
    ///
    /// * `text_input` - `SDL2`'s text input switch.
    /// * `pump` - The event pump, to re-enable text events.
    #[cfg(target_os = "windows")]
    pub(super) fn input_method_off(text_input: &TextInputUtil, pump: &mut EventPump) {
        text_input.stop();
        pump.enable_event(sdl2::event::EventType::TextInput);
    }

    /// Leaves the input method on: on these platforms `SDL2` can't turn it off without losing
    /// typed text, so the engine's fallback applies (no caret rectangle, and the field hides the
    /// composition).
    ///
    /// macOS: stopping text input removes the field editor that turns keys into text, so no
    /// text would arrive; secure event input (on while the password is hidden) limits typing to
    /// Roman input sources instead.  Replaced by the password text input type in pushrod-sdl3
    /// (#135).
    ///
    /// Linux (X11 with IBus or Fcitx): `SDL2` sends keys through the input method whenever text
    /// events are on, so resetting or unfocusing the input context doesn't stop composition.
    /// Replaced by the password text input type in pushrod-sdl3 (#135).
    ///
    /// # Arguments
    ///
    /// * `_text_input` - `SDL2`'s text input switch.
    /// * `_pump` - The event pump.
    #[cfg(not(target_os = "windows"))]
    pub(super) fn input_method_off(_text_input: &TextInputUtil, _pump: &mut EventPump) {}
}

/// macOS secure event input, which keeps other processes from reading the keystrokes and limits
/// typing to Roman input sources while a hidden password field has the focus.  `SDL2` has no call
/// for it, so it comes from the Carbon framework.  Replaced by the password text input type in
/// pushrod-sdl3 (#135).
#[cfg(target_os = "macos")]
mod secure_event_input {
    use pushrod::error::Error;

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        /// Turns secure event input on (one more request); returns an `OSStatus`.
        fn EnableSecureEventInput() -> i32;
        /// Turns secure event input off (one request fewer); returns an `OSStatus`.
        fn DisableSecureEventInput() -> i32;
    }

    /// Turns secure event input on or off.  Calls must be paired: the system counts them.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to turn it on.
    ///
    /// # Returns
    ///
    /// `Ok`, or the error the system reported.
    pub(super) fn set(on: bool) -> Result<(), Error> {
        // SAFETY: both functions take no arguments and only change the process's request count.
        let status = unsafe {
            if on {
                EnableSecureEventInput()
            } else {
                DisableSecureEventInput()
            }
        };

        if status == 0 {
            Ok(())
        } else {
            Err(Error::backend(format!(
                "secure event input could not be turned {} (OSStatus {status})",
                if on { "on" } else { "off" }
            )))
        }
    }
}

/// Secure event input exists only on macOS; elsewhere the switch does nothing.
#[cfg(not(target_os = "macos"))]
mod secure_event_input {
    use pushrod::error::Error;

    /// Does nothing: the platform has no secure event input.
    ///
    /// # Arguments
    ///
    /// * `_on` - Ignored.
    ///
    /// # Returns
    ///
    /// Always `Ok`.
    pub(super) fn set(_on: bool) -> Result<(), Error> {
        Ok(())
    }
}

impl std::fmt::Debug for Sdl2Backend {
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
        f.debug_struct("Sdl2Backend").finish_non_exhaustive()
    }
}

impl Sdl2Backend {
    /// Initializes `SDL2` and opens a high-DPI aware window.
    ///
    /// The window's size is in logical pixels; its drawing area has the display's full physical
    /// resolution, and every `Widget` texture is created at that resolution (see
    /// [`Backend::scale_factor`]).  On Windows the `SDL_WINDOWS_DPI_SCALING` hint is turned on
    /// (unless that environment variable is set) so Windows reports logical sizes as macOS does.
    ///
    /// On macOS the OpenGL renderer is requested unless the `SDL_RENDER_DRIVER` environment
    /// variable is set: with the Metal and software renderers the whole window appears to move
    /// one pixel each time a click repaints a widget, and OpenGL does not.  Set
    /// `SDL_RENDER_DRIVER` to choose another renderer.
    ///
    /// # Arguments
    ///
    /// * `settings` - How to create the window.
    ///
    /// # Returns
    ///
    /// The backend, with a hardware-accelerated canvas cleared to white.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Backend`] with the `SDL2` message if `SDL2`, its video subsystem, the
    /// window, the canvas or the event pump cannot be created.
    pub fn new(settings: &WindowSettings) -> Result<Self, Error> {
        let context = SdlContext::new().map_err(Error::backend)?;

        Self::open(context, &settings.clone().into(), None).map_err(Error::backend)
    }

    /// Does the work of [`Sdl2Backend::new`], with `SDL2`'s own messages as errors.
    ///
    /// # Arguments
    ///
    /// * `context` - What the window shares with the process's other windows.
    /// * `settings` - How to create the window.
    /// * `inbox` - Where an application with several windows puts this one's input; `None` to
    ///   take everything from the event queue.
    ///
    /// # Returns
    ///
    /// The backend.
    ///
    /// # Errors
    ///
    /// Returns the `SDL2` message if anything cannot be created.
    pub(crate) fn open(
        context: Rc<SdlContext>,
        settings: &WindowOptions,
        inbox: Option<Rc<RefCell<Inbox>>>,
    ) -> Result<Self, String> {
        let video = context.video.clone();
        let mut builder = video.window(&settings.title, settings.size.w, settings.size.h);

        builder.allow_highdpi();

        if settings.centered {
            builder.position_centered();
        }

        if settings.resizable {
            builder.resizable();
        }

        let window = builder.build().map_err(|e| e.to_string())?;

        #[cfg(target_os = "macos")]
        if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
            sdl2::hint::set("SDL_RENDER_DRIVER", "opengl");
        }

        let mut canvas = window
            .into_canvas()
            .target_texture()
            .accelerated()
            // Present in step with the display: without it, frames drawn during a live resize
            // reach the screen a few events late and the window appears to zoom in and out.
            .present_vsync()
            .build()
            .map_err(|e| e.to_string())?;

        // Without this, macOS scales the last frame to fit while the window is being resized,
        // and the contents bounce between that and the frames drawn mid-drag.
        crate::drawable::pin(canvas.window().raw(), canvas.raw());

        let premultiplied = alpha::supports_premultiplied_blend(&mut canvas);

        canvas.set_draw_color(to_sdl_color(Color::WHITE));
        canvas.clear();
        canvas.present();

        let scale = Self::read_scale(&canvas);
        let mut images = ImageCache::new();
        let (max_width, max_height) = crate::image_cache::canvas_max_texture(&canvas);

        images.set_max_texture(max_width, max_height);

        let window_id = canvas.window().id();

        context.add_window(window_id);

        Ok(Self {
            pointer: PointerCursor::default(),
            pointer_request: None,
            scale,
            window_id,
            context,
            inbox,
            drop_pending: Vec::new(),
            text_input: video.text_input(),
            text_input_purpose: TextInputPurpose::Text,
            text_input_active: None,
            text_input_rect: None,
            secure_input: false,
            clipboard: video.clipboard(),
            clipboard_writes: 0,
            canvas,
            images,
            meshes: MeshTextures::default(),
            compositor: Compositor::default(),
            textures: HashMap::new(),
            premultiplied,
            fonts: FontCache::new(),
            applied_mask: EventMask::ALL,
            errors: Vec::new(),
            reported: HashSet::new(),
            simulated: Vec::new(),
            simulated_scale: None,
        })
    }

    /// Returns the window's `SDL2` ID, which its `SDL2` events carry.
    ///
    /// # Returns
    ///
    /// The ID.
    pub fn sdl_window_id(&self) -> u32 {
        self.window_id
    }

    /// Tells the window manager that this window is a dialog of another one, so it keeps it
    /// above.  Not every platform can; the application raises the dialog itself too.
    ///
    /// # Arguments
    ///
    /// * `parent` - The parent's `SDL2` window ID.
    pub(crate) fn set_modal_for(&self, parent: u32) {
        // SAFETY: `SDL_GetWindowFromID` returns null for an unknown ID, which is checked; this
        // window is alive as long as `self`, and `SDL2` forgets the relation when either window
        // is destroyed.
        let set = unsafe {
            let parent = sdl2::sys::SDL_GetWindowFromID(parent);

            parent.is_null()
                || sdl2::sys::SDL_SetWindowModalFor(self.canvas.window().raw(), parent) == 0
        };

        if !set {
            log::debug!(
                target: crate::LOG_TARGET,
                "[backend::set_modal_for] The window manager can't keep the dialog above: {}",
                sdl2::get_error()
            );
        }
    }

    /// Returns whether text input settings apply to this window now.  `SDL2` has one setting for
    /// the process, so with several windows it follows the one with the keyboard focus.
    fn has_keyboard(&self) -> bool {
        !self.context.has_several() || self.canvas.window().has_input_focus()
    }

    /// Returns whether the cursor is this window's to change: with several windows, only the one
    /// under the mouse may.
    fn has_mouse(&self) -> bool {
        !self.context.has_several() || self.canvas.window().has_mouse_focus()
    }

    /// Turns `SDL2`'s text input on or off as the engine last asked, and places its candidate
    /// window.
    fn apply_text_input(&mut self) {
        if self.text_input_active == Some(true) {
            self.text_input.start();

            if self.text_input_purpose.is_password() {
                password_input::input_method_off(
                    &self.text_input,
                    &mut self.context.pump.borrow_mut(),
                );
            }

            if let Some(rect) = self.text_input_rect {
                self.text_input.set_rect(to_sdl_rect(rect));
            }
        } else {
            self.text_input.stop();
        }
    }

    /// Shows the pointer the engine last asked for.
    fn apply_pointer(&mut self) {
        let mouse = self.context.sdl.mouse();

        if let Some(request) = &self.pointer_request
            && let Err(error) = self.pointer.apply(&mouse, request)
        {
            self.report(Error::backend(format!("pointer: {error}")));
        }
    }

    /// Takes over the cursor and text input when the mouse or the keyboard focus comes to this
    /// window from another one.
    ///
    /// # Arguments
    ///
    /// * `events` - The window's events.
    fn follow_focus(&mut self, events: &[Event]) {
        if !self.context.has_several() {
            return;
        }

        let saw = |wanted: &WindowEvent| {
            events.iter().any(
                |event| matches!(event, Event::Window { win_event, .. } if win_event == wanted),
            )
        };

        if saw(&WindowEvent::FocusGained) {
            self.apply_text_input();
        }

        if saw(&WindowEvent::Enter) {
            self.apply_pointer();
        }
    }

    /// Saves the last composed frame (what the window shows once it is presented) as an image.
    ///
    /// # Arguments
    ///
    /// * `path` - Where to save; the format follows the extension (`.png`).
    ///
    /// # Returns
    ///
    /// `Ok` once the file is written.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Image`] with the `SDL2` message if the pixels cannot be read or the file
    /// cannot be written.
    pub fn save_screenshot(&mut self, path: &str) -> Result<(), Error> {
        let (w, h) = self
            .canvas
            .output_size()
            .map_err(|m| Error::image(path, m))?;
        let mut pixels = self
            .compositor
            .read_frame(&mut self.canvas, |canvas| {
                // The window shows no transparency, so the image is saved opaque too.
                canvas.read_pixels(None, PixelFormatEnum::RGB24)
            })
            .map_err(|m| Error::image(path, m))?;
        let surface = Surface::from_data(&mut pixels, w, h, w * 3, PixelFormatEnum::RGB24)
            .map_err(|m| Error::image(path, m))?;

        surface.save(path).map_err(|m| Error::image(path, m))
    }

    /// Reads a window's scale factor from its renderer.
    ///
    /// # Arguments
    ///
    /// * `canvas` - The window's canvas.
    ///
    /// # Returns
    ///
    /// Drawable pixels over window pixels; `1.0` if the renderer cannot report its size.
    fn read_scale(canvas: &Canvas<Window>) -> f32 {
        let (w, h) = canvas.window().size();

        match canvas.output_size() {
            Ok((dw, dh)) => window_scale(Size::new(w, h), Size::new(dw, dh)),
            Err(_) => 1.0,
        }
    }

    /// Queues an error for the engine, unless the same error was reported before.
    ///
    /// # Arguments
    ///
    /// * `error` - What failed.
    fn report(&mut self, error: Error) {
        if self.reported.insert(error.clone()) {
            self.errors.push(error);
        }
    }

    /// Simulates a GPU reset, for testing: the next poll handles it exactly as one reported by
    /// `SDL2` (`SDL_RENDER_TARGETS_RESET` or `SDL_RENDER_DEVICE_RESET`).
    ///
    /// A simulated device reset makes the backend forget its textures as a real one does, but
    /// the device has not actually freed them; `SDL2` frees them when the window closes.
    ///
    /// # Arguments
    ///
    /// * `device` - `true` for a device reset, `false` for a render-targets reset.
    pub fn simulate_render_reset(&mut self, device: bool) {
        self.simulated.push(if device {
            Event::RenderDeviceReset { timestamp: 0 }
        } else {
            Event::RenderTargetsReset { timestamp: 0 }
        });
    }

    /// Simulates a change of the window's scale factor, for testing: from the next poll the
    /// backend draws at `scale` and reports [`InputEvent::ScaleChanged`], exactly as when the
    /// window moves to a display with another pixel density.
    ///
    /// # Arguments
    ///
    /// * `scale` - Physical pixels per logical pixel (sanitized like any scale factor), or `None`
    ///   to go back to the window's own.
    pub fn simulate_scale_factor(&mut self, scale: Option<f32>) {
        self.simulated_scale = scale.map(pushrod::geometry::sanitize_scale);
    }

    /// Returns how many GPU textures the backend holds: one per painted `Widget`, the frame and
    /// its blur chain, the glyph atlas pages, the cached images, and the mesh textures drawn so
    /// far.  A test compares it before
    /// and after a GPU reset to check that nothing leaks.
    ///
    /// The same as [`Backend::live_textures`].
    ///
    /// # Returns
    ///
    /// The number of live textures.
    pub fn texture_count(&self) -> usize {
        let widgets: usize = self
            .textures
            .values()
            .map(TextureStore::texture_count)
            .sum();

        widgets
            + self.compositor.texture_count()
            + self.fonts.texture_count()
            + self.images.texture_count()
            + self.meshes.texture_count()
    }

    /// Forgets every GPU resource after a device reset (`SDL_RENDER_DEVICE_RESET`), *without*
    /// destroying any: the device has already freed them, and with `unsafe_textures` destroying
    /// them again would be a double free.  The `Widget` textures, the compositor's frame, the
    /// glyph atlas, the images and the mesh textures' GPU copies are created again as they are
    /// next needed; the engine repaints every `Widget` when it receives
    /// [`InputEvent::RenderDeviceReset`].
    fn forget_gpu_resources(&mut self) {
        for store in self.textures.values_mut() {
            store.forget();
        }

        self.textures.clear();
        self.compositor.forget();
        self.fonts.forget_textures();
        self.images.forget_textures();
        self.meshes.forget_textures();
    }

    /// Returns the font cache the backend draws text with.
    ///
    /// # Returns
    ///
    /// The `FontCache`; its [`stats`](FontCache::stats) show how many fonts and glyphs it has
    /// loaded.
    pub fn fonts(&self) -> &FontCache {
        &self.fonts
    }
}

impl Sdl2Backend {
    /// Returns the limits applied to images loaded from now on.
    ///
    /// # Returns
    ///
    /// The [`ImageLimits`]; by default oversized images are scaled and 100 million pixels may be
    /// decoded.
    pub fn image_limits(&self) -> ImageLimits {
        self.images.limits()
    }

    /// Sets the limits applied to images loaded from now on; cached images stay as they are.
    ///
    /// # Arguments
    ///
    /// * `limits` - The new [`ImageLimits`].
    pub fn set_image_limits(&mut self, limits: ImageLimits) {
        self.images.set_limits(limits);
    }
}

impl Backend for Sdl2Backend {
    fn cache_policy(&self) -> CachePolicy {
        Sdl2Painter::CACHE_POLICY
    }

    /// Adds up the textures held by every `Widget`'s [`TextureStore`], the compositor, the
    /// [`FontCache`] and the [`ImageCache`]; see [`Sdl2Backend::texture_count`].
    ///
    /// # Returns
    ///
    /// The number of live textures, always `Some`.
    fn live_textures(&self) -> Option<usize> {
        Some(self.texture_count())
    }

    fn window_size(&self) -> Size {
        let (w, h) = self.canvas.window().size();

        Size::new(w, h)
    }

    fn resize_window(&mut self, size: Size) {
        if let Err(error) = self.canvas.window_mut().set_size(size.w, size.h) {
            log::warn!(
                target: crate::LOG_TARGET,
                "[backend::resize_window] Could not resize the window: {error}"
            );
            self.report(Error::backend(error.to_string()));
        }
    }

    fn scale_factor(&self) -> f32 {
        self.scale
    }

    /// The user's first preferred locale, from `SDL_GetPreferredLocales` (the system's language
    /// and region settings), such as `de_DE`.
    fn system_locale(&self) -> Option<String> {
        sdl2::locale::get_preferred_locales()
            .next()
            .map(|locale| locale.to_string())
    }

    /// Reads the system preferences with the platform's settings tool (see the
    /// [`preferences`](crate::preferences) module), and starts a thread that reads them again
    /// every [`WATCH_INTERVAL`](crate::preferences::WATCH_INTERVAL); [`Backend::poll_events`]
    /// delivers each change.  A second call only reads them again.
    fn watch_system_preferences(&mut self) -> Option<SystemPreferences> {
        Some(self.context.watch_preferences())
    }

    /// A failure is reported through [`Backend::take_notices`].
    fn set_minimum_window_size(&mut self, size: Size) {
        if let Err(error) = self
            .canvas
            .window_mut()
            .set_minimum_size(size.w.max(1), size.h.max(1))
        {
            self.report(Error::backend(error.to_string()));
        }
    }

    /// Reads the window's position, size, maximized state and display from `SDL2`.
    ///
    /// # Returns
    ///
    /// The placement, always `Some`; the display is `0` if `SDL2` cannot tell.
    fn window_placement(&self) -> Option<WindowPlacement> {
        let window = self.canvas.window();
        let (x, y) = window.position();
        let (w, h) = window.size();

        Some(WindowPlacement {
            position: Point::new(x, y),
            size: Size::new(w, h),
            maximized: window.is_maximized(),
            display: window
                .display_index()
                .ok()
                .and_then(|i| u32::try_from(i).ok())
                .unwrap_or(0),
        })
    }

    /// Reads every display's bounds from `SDL2`, the main display first.
    ///
    /// # Returns
    ///
    /// The bounds; empty if `SDL2` cannot count the displays.
    fn displays(&self) -> Vec<Rect> {
        let video = self.canvas.window().subsystem();
        let count = video.num_video_displays().unwrap_or(0);

        (0..count)
            .filter_map(|index| video.display_bounds(index).ok())
            .map(|r| Rect::new(r.x(), r.y(), r.width(), r.height()))
            .collect()
    }

    /// Moves and resizes the window, then maximizes it if it was maximized (so restoring it
    /// returns to the remembered bounds).  A failure is reported through
    /// [`Backend::take_notices`].
    ///
    /// # Arguments
    ///
    /// * `placement` - Where the window goes.
    fn place_window(&mut self, placement: &WindowPlacement) {
        let window = self.canvas.window_mut();

        if window.is_maximized() {
            window.restore();
        }

        window.set_position(
            WindowPos::Positioned(placement.position.x),
            WindowPos::Positioned(placement.position.y),
        );

        if let Err(error) = window.set_size(placement.size.w, placement.size.h) {
            log::warn!(
                target: crate::LOG_TARGET,
                "[backend::place_window] Could not resize the window: {error}"
            );
            self.report(Error::backend(error.to_string()));
            return;
        }

        if placement.maximized {
            self.canvas.window_mut().maximize();
        }
    }

    fn set_title(&mut self, title: &str) {
        if let Err(error) = self.canvas.window_mut().set_title(title) {
            self.report(Error::backend(error.to_string()));
        }
    }

    fn raise_window(&mut self) {
        self.canvas.window_mut().raise();
    }

    /// Shows the pointer as an `SDL2` hardware cursor (see [`crate::cursor`]).  A cursor that
    /// cannot be created is reported through [`Backend::take_notices`], and the previous one
    /// stays.
    ///
    /// # Arguments
    ///
    /// * `pointer` - What to show.
    fn set_pointer(&mut self, pointer: &PointerRequest) {
        self.pointer_request = Some(pointer.clone());

        if self.has_mouse() {
            self.apply_pointer();
        }
    }

    /// Returns the scale the pointer artwork is drawn at: the window's, except on macOS, where
    /// `SDL2` sizes cursors in points (see [`crate::cursor::pointer_scale`]).
    ///
    /// # Returns
    ///
    /// Physical pixels per logical pixel for the pointer.
    fn pointer_scale(&self) -> f32 {
        crate::cursor::pointer_scale(self.scale_factor())
    }

    fn set_event_mask(&mut self, mask: EventMask) {
        self.context.set_mask(self.window_id, mask);
        self.applied_mask = mask;
    }

    fn set_text_input(&mut self, active: bool, purpose: TextInputPurpose) {
        self.text_input_purpose = if active {
            purpose
        } else {
            TextInputPurpose::Text
        };

        self.text_input_active = Some(active);

        if self.has_keyboard() {
            self.apply_text_input();
        }
    }

    fn set_secure_input(&mut self, on: bool) {
        if on == self.secure_input {
            return;
        }

        // Record the state only once the system call succeeds, so the flag stays
        // in step with the system's secure event input count and `Drop` never
        // makes an unpaired call.
        match secure_event_input::set(on) {
            Ok(()) => self.secure_input = on,
            Err(error) => self.report(error),
        }
    }

    fn set_text_input_rect(&mut self, rect: Rect) {
        self.text_input_rect = Some(rect);

        if self.has_keyboard() {
            self.text_input.set_rect(to_sdl_rect(rect));
        }
    }

    fn poll_events(&mut self, wait: Option<Duration>) -> Vec<InputEvent> {
        let (mut raw, preferences) = match &self.inbox {
            Some(inbox) => {
                let inbox = std::mem::take(&mut *inbox.borrow_mut());

                (inbox.events, inbox.preferences)
            }
            None => {
                // A simulated reset is already waiting, so don't block for the timeout before it.
                let raw = self
                    .context
                    .poll(wait.filter(|_| self.simulated.is_empty()));

                (raw, self.context.take_preferences())
            }
        };

        if !self.simulated.is_empty() {
            raw.splice(0..0, self.simulated.drain(..));
        }

        crate::gl_canvas::quit_on_close(&mut raw, self.window_id);

        // A device reset freed every texture: forget the handles before anything draws again.
        if raw
            .iter()
            .any(|event| matches!(event, Event::RenderDeviceReset { .. }))
        {
            self.forget_gpu_resources();
        }

        // Windows: when the window gains the focus, SDL2 turns the input method back on for
        // active text input, so a focused password field turns it off again.  Replaced by the
        // password text input type in pushrod-sdl3 (#135).
        if self.text_input_purpose.is_password()
            && raw.iter().any(|event| {
                matches!(
                    event,
                    Event::Window {
                        win_event: WindowEvent::FocusGained,
                        ..
                    }
                )
            })
        {
            password_input::input_method_off(&self.text_input, &mut self.context.pump.borrow_mut());
        }

        self.follow_focus(&raw);

        let mouse = self.context.pump.borrow().mouse_state();
        let (w, h) = self.canvas.window().size();
        let context = InputContext {
            pointer: pushrod::geometry::point(mouse.x(), mouse.y()),
            window: Size::new(w, h),
            touch: self.applied_mask.contains(EventMask::TOUCH),
            device: &touch_device_type,
        };
        let mut events = to_input_events(raw, &context, &mut self.drop_pending);

        // Pointer events carry no modifiers, so report the keys held before each press.
        if events
            .iter()
            .any(|e| matches!(e, InputEvent::MouseDown { .. }))
        {
            let pump = self.context.pump.borrow();
            let keys = pump.keyboard_state();
            let held = crate::input::scancode_modifiers(|code| keys.is_scancode_pressed(code));

            events = crate::input::with_modifiers(events, held);
        }

        // SDL2 has no scale-change event: moving the window to a display with another pixel
        // density changes its drawable size, so the scale is compared after every poll.
        let scale = self
            .simulated_scale
            .unwrap_or_else(|| Self::read_scale(&self.canvas));

        if scale != self.scale {
            self.scale = scale;
            events.push(InputEvent::ScaleChanged(scale));
        }

        if let Some(preferences) = preferences {
            events.push(InputEvent::PreferencesChanged(preferences));
        }

        events
    }

    fn poll_events_live(
        &mut self,
        wait: Option<Duration>,
        live: &mut dyn FnMut(&mut dyn Backend, Vec<InputEvent>),
    ) -> Vec<InputEvent> {
        let context = Rc::clone(&self.context);
        let backend: *mut Sdl2Backend = self;

        context.gather(
            // SAFETY: the closure runs only inside `poll_events`, on this thread, while it is
            // blocked in `SDL2` and uses nothing of the backend; `self` outlives the call.
            &mut |_, events| live(unsafe { &mut *backend }, events),
            || self.poll_events(wait),
        )
    }

    fn set_fonts(&mut self, fonts: pushrod::font::FontRegistry) {
        self.fonts.set_fonts(fonts);
    }

    fn waker(&self) -> Option<Waker> {
        self.context.waker.clone()
    }

    fn measure(&mut self, measure: &mut dyn FnMut(&mut dyn Painter)) {
        let scale = self.scale;
        let mut painter = Sdl2Painter::new(&mut self.canvas, &mut self.fonts).with_scale(scale);

        measure(&mut painter);
        // Measuring draws nothing, and the same error is reported when the text is painted, so
        // here it is only logged.
        for error in painter.take_errors() {
            log::warn!(
                target: crate::LOG_TARGET,
                "[backend::measure] Painter error while measuring: {error}"
            );
        }
    }

    /// Failures (a texture that cannot be created, a drawing call that fails) skip that
    /// `Widget`'s painting and are reported through [`Backend::take_notices`].  The texture has
    /// the `Widget`'s size times the scale factor, so it is drawn at physical resolution.
    fn paint_widget(&mut self, id: WidgetId, size: Size, paint: &mut dyn FnMut(&mut dyn Painter)) {
        let scale = self.scale;
        let store = self.textures.entry(id).or_default();

        if let Err(error) =
            store.create_or_resize_texture(&mut self.canvas, to_physical_size(size, scale))
        {
            self.report(error);

            return;
        }

        let Some(mut texture) = store.take() else {
            return;
        };
        let fonts = &mut self.fonts;
        let images = &mut self.images;
        let meshes = &mut self.meshes;
        let mut painted = Vec::new();
        let mut see_through = false;
        let premultiplied = self.premultiplied;
        let physical = to_physical_size(size, scale);
        let mut straightened = Ok(None);
        let result = self
            .canvas
            .with_texture_canvas(&mut texture, |texture_canvas| {
                let mut painter = Sdl2Painter::new(texture_canvas, fonts)
                    .with_images(images)
                    .with_mesh_textures(meshes)
                    .with_scale(scale)
                    .layered();

                paint(&mut painter);
                see_through = painter.is_see_through();
                painted = painter.take_errors();

                // The software renderer cannot copy premultiplied alpha: read it back.
                if see_through && !premultiplied {
                    let area = sdl2::rect::Rect::new(0, 0, physical.w, physical.h);

                    straightened = texture_canvas
                        .read_pixels(Some(area), PixelFormatEnum::ARGB8888)
                        .map(|mut pixels| {
                            alpha::unpremultiply(&mut pixels);
                            Some(pixels)
                        });
                }
            });

        // Only a `Widget` with transparent pixels is blended; the rest are copied as they are.
        if !see_through {
            texture.set_blend_mode(BlendMode::None);
        } else if !(premultiplied && alpha::set_premultiplied_blend(&texture)) {
            texture.set_blend_mode(BlendMode::Blend);
        }

        match straightened {
            Ok(Some(pixels)) => {
                if let Err(error) = texture.update(None, &pixels, physical.w as usize * 4) {
                    painted.push(Error::texture(error.to_string()));
                }
            }
            Ok(None) => {}
            Err(message) => painted.push(Error::texture(message)),
        }

        // The texture goes back even when drawing failed, so it is not leaked.
        if let Some(store) = self.textures.get_mut(&id) {
            store.restore(texture);
        }

        for error in painted {
            self.report(error);
        }

        if let Err(error) = result {
            self.report(Error::texture(error.to_string()));
        }
    }

    /// Draws into an offscreen target texture of `size` times `scale`, cleared to transparent,
    /// with the same [`Sdl2Painter`] the `Widget` textures use, and reads it back as straight
    /// RGBA.  The window and the `Widget` textures are not touched, so it works for any `Widget`.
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
    ///
    /// # Errors
    ///
    /// Returns [`Error::Texture`] if the target cannot be created or read, or the first error
    /// the painter hit (a missing image, an unreadable font).
    fn render_to_image(
        &mut self,
        size: Size,
        scale: f32,
        paint: &mut dyn FnMut(&mut dyn Painter),
    ) -> Result<Image, Error> {
        let physical = to_physical_size(size, scale);
        let mut texture = crate::ledger::track(self.canvas.create_texture_target(
            PixelFormatEnum::ARGB8888,
            physical.w,
            physical.h,
        ))
        .map_err(|e| Error::texture(e.to_string()))?;
        let fonts = &mut self.fonts;
        let images = &mut self.images;
        let meshes = &mut self.meshes;
        let mut errors = Vec::new();
        let mut see_through = false;
        let mut pixels = Err(String::from("the picture was not drawn"));
        let result = self
            .canvas
            .with_texture_canvas(&mut texture, |texture_canvas| {
                texture_canvas.set_blend_mode(BlendMode::None);
                texture_canvas.set_draw_color(sdl2::pixels::Color::RGBA(0, 0, 0, 0));
                texture_canvas.clear();

                let mut painter = Sdl2Painter::new(texture_canvas, fonts)
                    .with_images(images)
                    .with_mesh_textures(meshes)
                    .with_scale(scale)
                    .layered();

                paint(&mut painter);
                see_through = painter.is_see_through();
                errors = painter.take_errors();

                let area = sdl2::rect::Rect::new(0, 0, physical.w, physical.h);

                pixels = texture_canvas.read_pixels(Some(area), PixelFormatEnum::RGBA32);
            });

        // SAFETY: `self.canvas` is borrowed, so the renderer that created the texture is alive;
        // the texture was created above and is freed only here.
        unsafe { crate::ledger::destroy(texture) };

        result.map_err(|e| Error::texture(e.to_string()))?;

        if let Some(error) = errors.into_iter().next() {
            return Err(error);
        }

        let mut rgba = pixels.map_err(Error::texture)?;

        // A transparent surface holds premultiplied pixels (see `crate::alpha`).
        if see_through {
            alpha::unpremultiply(&mut rgba);
        }

        Image::new(physical.w, physical.h, rgba)
            .ok_or_else(|| Error::texture("the picture has the wrong byte count"))
    }

    /// Destroys the removed `Widget`'s GPU texture and forgets its store.
    fn release_widget(&mut self, id: WidgetId) {
        if let Some(mut store) = self.textures.remove(&id) {
            store.destroy();
        }
    }

    /// The frame is composed offscreen; if its texture cannot be created, the error is reported
    /// through [`Backend::take_notices`] and the frame is drawn straight to the window, without
    /// backdrop blur.
    fn begin_frame(&mut self, clear: Color) {
        if let Err(message) = self.compositor.begin(&mut self.canvas) {
            self.report(Error::texture(message));
        }

        self.canvas.set_draw_color(to_sdl_color(clear));
        self.canvas.clear();
    }

    /// Keeps the offscreen frame of the last pass, clips it to `area` on the GPU, and clears
    /// `area`.  Answers `false` when there is no frame to keep (the first frame, a resized
    /// window, a GPU reset), or when the frame cannot be targeted; that error is reported
    /// through [`Backend::take_notices`].  `area` is converted to physical pixels.
    fn begin_partial_frame(&mut self, clear: Color, area: Rect) -> bool {
        let physical = to_physical(area, self.scale);

        match self
            .compositor
            .begin_partial(&mut self.canvas, to_sdl_rect(physical))
        {
            Ok(true) => {}
            Ok(false) => return false,
            Err(message) => {
                self.report(Error::texture(message));
                return false;
            }
        }

        // Clearing ignores the clip rectangle, so the area is filled instead.
        self.canvas.set_blend_mode(BlendMode::None);
        self.canvas.set_draw_color(to_sdl_color(clear));

        if let Err(message) = self.canvas.fill_rect(to_sdl_rect(physical)) {
            self.report(Error::texture(message));
        }

        true
    }

    /// A failed copy is reported through [`Backend::take_notices`] and the `Widget` is skipped.
    /// Both rectangles are converted to physical pixels.
    fn draw_widget(&mut self, id: WidgetId, source: Rect, dest: Rect) {
        let scale = self.scale;

        if let Some(store) = self.textures.get_mut(&id)
            && let (source, dest) = blit_rects(source, dest, store.size(), scale)
            && let Some(texture) = store.get_optional_ref()
            && let Err(message) = self
                .canvas
                .copy(texture, to_sdl_rect(source), to_sdl_rect(dest))
        {
            self.report(Error::texture(message));
        }
    }

    /// The blur scales the frame down by halves and back up with linear filtering, all on the
    /// GPU.  A failure is reported through [`Backend::take_notices`].
    fn draw_backdrop(&mut self, shade: Color, blur: u8) {
        if let Err(message) = self
            .compositor
            .backdrop(&mut self.canvas, to_sdl_color(shade), blur)
        {
            self.report(Error::texture(message));
        }
    }

    /// The rectangle is converted to physical pixels.  A failure is reported through
    /// [`Backend::take_notices`].
    fn fill_frame_rect(&mut self, rect: Rect, color: Color) {
        let blend = if color.a < 255 {
            BlendMode::Blend
        } else {
            BlendMode::None
        };

        self.canvas.set_blend_mode(blend);
        self.canvas.set_draw_color(to_sdl_color(color));

        let filled = self
            .canvas
            .fill_rect(to_sdl_rect(to_physical(rect, self.scale)));

        self.canvas.set_blend_mode(BlendMode::None);

        if let Err(message) = filled {
            self.report(Error::texture(message));
        }
    }

    fn present(&mut self) {
        log::trace!(
            target: crate::LOG_TARGET,
            "[backend::present] Presenting the frame"
        );

        if let Err(message) = self.compositor.finish(&mut self.canvas) {
            self.report(Error::texture(message));
        }

        self.canvas.present();
    }

    fn take_notices(&mut self) -> Vec<EngineEvent> {
        let errors = std::mem::take(&mut self.errors)
            .into_iter()
            .map(|error| EngineEvent::Error { error });

        self.fonts
            .take_notices()
            .into_iter()
            .map(|notice| match notice {
                FontNotice::FontLoaded {
                    font_name,
                    font_size,
                } => EngineEvent::FontLoaded {
                    font_name,
                    font_size,
                },
                FontNotice::AtlasPageAdded { pages } => EngineEvent::GlyphAtlasPageAdded { pages },
            })
            .chain(errors)
            .collect()
    }

    /// Reads Caps Lock from `SDL2`'s modifier state, which is as of the last events polled.
    ///
    /// # Returns
    ///
    /// `true` while Caps Lock is on.
    fn caps_lock(&self) -> bool {
        self.context
            .sdl
            .keyboard()
            .mod_state()
            .intersects(sdl2::keyboard::Mod::CAPSMOD)
    }

    fn clipboard_text(&mut self) -> Option<String> {
        self.clipboard
            .clipboard_text()
            .ok()
            .filter(|t| !t.is_empty())
    }

    fn has_clipboard_text(&mut self) -> bool {
        // SDL2 checks without reading only on Windows.  On X11 and macOS, `SDL_HasClipboardText`
        // reads the whole clipboard, so callers must not poll this (macOS may alert the user).
        self.clipboard.has_clipboard_text()
    }

    fn set_clipboard_text(&mut self, text: &str) {
        match self.clipboard.set_clipboard_text(text) {
            Ok(()) => self.clipboard_writes += 1,
            Err(error) => log::warn!(
                target: crate::LOG_TARGET,
                "[backend::set_clipboard_text] Could not set the clipboard: {error}"
            ),
        }
    }

    fn clipboard_writes(&self) -> u64 {
        self.clipboard_writes
    }

    fn set_primary_selection_text(&mut self, text: &str) {
        if let Err(error) = self.clipboard.set_primary_selection_text(text) {
            log::warn!(
                target: crate::LOG_TARGET,
                "[backend::set_primary_selection_text] Could not set the primary selection: {error}"
            );
        }
    }

    fn primary_selection_text(&mut self) -> Option<String> {
        self.clipboard
            .primary_selection_text()
            .ok()
            .filter(|t| !t.is_empty())
    }

    fn has_native_file_dialog(&self) -> bool {
        crate::native_dialogs::AVAILABLE
    }

    fn show_file_dialog(&mut self, dialog: &FileDialog) -> Result<Option<PathBuf>, String> {
        crate::native_dialogs::show(self.canvas.window().raw(), dialog)
    }

    fn open_url(&mut self, url: &str) -> Result<(), String> {
        sdl2::url::open_url(url).map_err(|e| e.to_string())
    }
}

/// Opens a window and starts an application-driven event loop, as an alternative to [`run`](crate::run) and
/// callbacks.  Pass the result to [`Engine::next_event`].  For several windows, use
/// [`Application::next_event`](crate::Application::next_event).
///
/// # Arguments
///
/// * `engine` - The engine holding the `Widget`s.
/// * `settings` - How to create the window.
///
/// # Returns
///
/// The [`EventLoop`] to pass to [`Engine::next_event`].
///
/// # Errors
///
/// Returns [`Error::Backend`] if the window cannot be created (see [`Sdl2Backend::new`]).
pub fn event_loop<S>(engine: &mut Engine<S>, settings: WindowSettings) -> Result<EventLoop, Error> {
    let backend = Sdl2Backend::new(&settings)?;

    log::info!(
        target: crate::LOG_TARGET,
        "[backend::event_loop] Starting the event loop"
    );

    Ok(engine.event_loop(Box::new(backend)))
}
