// Sdl3Backend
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

//! The `SDL3` [`Backend`]: window, canvas, input pump, per-widget textures, clipboard, and URLs,
//! plus [`event_loop`], which builds a window and starts the engine's loop on it.

use crate::alpha;
use crate::compositor::Compositor;
use crate::context::SdlContext;
use crate::cursor::PointerCursor;
use crate::font::{FontCache, FontNotice};
use crate::image_cache::{ImageCache, ImageLimits, packed_pixels};
use crate::input::{InputContext, to_input_events, touch_device_type};
use crate::mesh::MeshTextures;
use crate::notify::Notifier;
use crate::painter::{Sdl3Painter, to_sdl_color, to_sdl_frect};
use crate::scale::blit_rects;
use crate::texture::TextureStore;
use crate::tray::SdlTray;
use crate::units::Unit;
use crate::windows::Inbox;
use pushrod::action::ActionId;
use pushrod::backend::{Backend, Waker};
use pushrod::color::Color;
use pushrod::desktop::Tray;
use pushrod::desktop::notify::{Notification, NotificationId};
use pushrod::engine::{Engine, EventLoop};
use pushrod::error::Error;
use pushrod::event::{EngineEvent, EventMask};
use pushrod::geometry::{Rect, Size, sanitize_scale, to_physical, to_physical_size};
use pushrod::image::Image;
use pushrod::input::{InputEvent, TextInputPurpose};
use pushrod::paint::{CachePolicy, Painter};
use pushrod::pointer::PointerRequest;
use pushrod::preferences::SystemPreferences;
use pushrod::state::WindowPlacement;
use pushrod::widget::WidgetId;
use pushrod::window::{WindowId, WindowOptions};
use sdl3::clipboard::ClipboardUtil;
use sdl3::event::{Event, WindowEvent};
use sdl3::image::SaveSurface;
use sdl3::keyboard::{TextInputOptions, TextInputType, TextInputUtil};
use sdl3::pixels::PixelFormat;
use sdl3::render::{BlendMode, Canvas, create_renderer};
use sdl3::sys::clipboard::{SDL_GetClipboardData, SDL_HasClipboardData};
use sdl3::sys::locale::SDL_GetPreferredLocales;
use sdl3::sys::render::SDL_SetRenderVSync;
use sdl3::sys::stdinc::SDL_free;
use sdl3::sys::video::{
    SDL_GetWindowFromID, SDL_GetWindowParent, SDL_GetWindows, SDL_SetWindowParent, SDL_WindowID,
};
use sdl3::video::{Window, WindowPos};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ffi::CStr;
use std::rc::Rc;
use std::time::Duration;

/// How the window is created.
///
/// # Examples
///
/// ```rust
/// use pushrod::geometry::size;
/// use pushrod_sdl3::WindowSettings;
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

/// The `SDL3` [`Backend`].
///
/// Each `Widget` paints into its own GPU texture, only when invalidated, and frames are composed
/// by copying the cached textures into an offscreen frame texture, which is copied to the window
/// when presented.  Modal backdrops darken and blur that frame on the GPU.  Text comes from the glyph atlas in the
/// [`FontCache`].
pub struct Sdl3Backend {
    /// The tray icon, if the application shows one; declared before `context` so it is destroyed
    /// while `SDL3` is running.
    tray: Option<SdlTray>,
    /// The cursor being shown; declared before `context` so it is freed while `SDL3` is running.
    pointer: PointerCursor,
    /// The pointer the engine last asked for, shown again when the mouse comes back from another
    /// window.
    pointer_request: Option<PointerRequest>,
    // Declared before `canvas` so the cached textures are freed while the renderer lives.
    images: ImageCache,
    /// The textures `Widget`s draw meshes with; declared before `canvas` so their GPU copies are
    /// freed while the renderer lives.
    meshes: MeshTextures,
    compositor: Compositor,
    canvas: Canvas<Window>,
    /// The window's `SDL3` ID.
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
    /// Whether the engine wants text input on.
    text_input_active: bool,
    /// The caret rectangle the engine last gave, in logical pixels.
    text_input_rect: Option<Rect>,
    /// Whether secure event input is on (macOS; recorded only elsewhere).
    secure_input: bool,
    clipboard: ClipboardUtil,
    /// How many times the clipboard was written, for [`Backend::clipboard_writes`].
    clipboard_writes: u64,
    textures: HashMap<WidgetId, TextureStore>,
    fonts: FontCache,
    applied_mask: EventMask,
    /// Errors that happened since the last [`Backend::take_notices`].
    errors: Vec<Error>,
    /// Every error reported so far, so a failure that repeats on every repaint (a missing font)
    /// is reported once.
    reported: HashSet<Error>,
    /// Physical pixels per logical pixel, as of the last poll.
    scale: f32,
    /// Window coordinates per logical pixel, as of the last poll.
    unit: Unit,
    /// The size the window was last given, in logical pixels, if the user cannot resize it: it
    /// keeps this size when the unit changes.
    fixed_size: Option<Size>,
    /// The smallest size the engine allows, in logical pixels.
    minimum_size: Option<Size>,
    /// GPU reset events queued by [`Sdl3Backend::simulate_render_reset`], delivered by the next
    /// poll ahead of `SDL3`'s own events.
    simulated: Vec<Event>,
    /// The scale factor set by [`Sdl3Backend::simulate_scale_factor`], used instead of the
    /// window's own until cleared.
    simulated_scale: Option<f32>,
    /// Sends the system's notifications, and collects the clicks they report.
    notifier: Notifier,
}

impl Drop for Sdl3Backend {
    /// Frees the `Widget` textures and the glyph atlas while the renderer is still alive (the
    /// compositor and the image cache free their own textures, as they are declared before the
    /// canvas), and turns secure event input off if it is still on, so it never outlives the
    /// window.
    fn drop(&mut self) {
        self.context.remove_window(self.window_id);
        self.release_dialogs();
        crate::gpu_canvas::forget_renderer(self.canvas.raw());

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

/// Returns the `SDL3` text input type for a purpose.
///
/// `SDL3` hands it to the platform when text input starts.  What each platform does with it is
/// recorded in the "Password fields: SDL2 and SDL3" section of the Text input and IME guide.
///
/// # Arguments
///
/// * `purpose` - The kind of text the focused editor takes.
///
/// # Returns
///
/// The type, for the `SDL_PROP_TEXTINPUT_TYPE_NUMBER` property.
fn text_input_type(purpose: TextInputPurpose) -> TextInputType {
    match purpose {
        TextInputPurpose::PasswordHidden => TextInputType::PasswordHidden,
        TextInputPurpose::PasswordVisible => TextInputType::PasswordVisible,
        _ => TextInputType::Text,
    }
}

/// Keeps the Windows input method away from password fields.  `SDL3` ignores the text input type
/// on Windows, so the input method is detached from the window here.
#[cfg(target_os = "windows")]
mod input_method {
    use sdl3::sys::properties::SDL_GetPointerProperty;
    use sdl3::sys::video::{SDL_GetWindowProperties, SDL_PROP_WINDOW_WIN32_HWND_POINTER};
    use sdl3::video::Window;
    use std::ffi::c_void;

    #[link(name = "imm32")]
    unsafe extern "system" {
        /// Associates an input context with a window; a null context turns the input method off.
        /// Returns the previous context.
        fn ImmAssociateContext(window: *mut c_void, context: *mut c_void) -> *mut c_void;
    }

    /// Turns the input method off for the window.  Typed keys still arrive as text.  `SDL3`
    /// turns it on again whenever it starts text input, and when the window gains the focus.
    ///
    /// # Arguments
    ///
    /// * `window` - The window.
    pub(super) fn detach(window: &Window) {
        // SAFETY: the window is alive while borrowed, and its properties are owned by `SDL3`.
        // The handle is null with a video driver other than Windows', and is checked.  `SDL3`
        // keeps the context this call replaces, so nothing is lost.
        unsafe {
            let handle = SDL_GetPointerProperty(
                SDL_GetWindowProperties(window.raw()),
                SDL_PROP_WINDOW_WIN32_HWND_POINTER,
                std::ptr::null_mut(),
            );

            if !handle.is_null() {
                ImmAssociateContext(handle, std::ptr::null_mut());
            }
        }
    }
}

/// Only Windows needs the input method turned off by hand.
#[cfg(not(target_os = "windows"))]
mod input_method {
    use sdl3::video::Window;

    /// Does nothing.  Wayland's input methods act on the text input type; secure event input
    /// limits macOS to Roman input sources; on X11 nothing can turn the input method off without
    /// losing typed text, so the engine's fallback applies (no caret rectangle, and the field
    /// hides the composition).
    ///
    /// # Arguments
    ///
    /// * `_window` - The window.
    pub(super) fn detach(_window: &Window) {}
}

/// macOS secure event input, which keeps other processes from reading the keystrokes and limits
/// typing to Roman input sources while a hidden password field has the focus.  `SDL3` never turns it
/// on, not even for the password text input types, so it comes from the Carbon framework.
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

impl std::fmt::Debug for Sdl3Backend {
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
        f.debug_struct("Sdl3Backend").finish_non_exhaustive()
    }
}

impl Sdl3Backend {
    /// Initializes `SDL3` and opens a high-DPI aware window.
    ///
    /// The window's size is in logical pixels; its drawing area has the display's full physical
    /// resolution, and every `Widget` texture is created at that resolution (see
    /// [`Backend::scale_factor`]).  `SDL3` measures windows in physical pixels on Windows and X11;
    /// the backend converts every size and position, so an application sees logical pixels on
    /// every platform.
    ///
    /// On macOS the OpenGL renderer is preferred unless the `SDL_RENDER_DRIVER` environment
    /// variable is set, as in `pushrod-sdl2`: with the Metal and software renderers the whole
    /// window appears to move one pixel each time a click repaints a widget, and OpenGL does not.
    /// Set `SDL_RENDER_DRIVER` to choose another renderer.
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
    /// Returns [`Error::Backend`] with the `SDL3` message if `SDL3`, its video subsystem, the
    /// window, the canvas or the event pump cannot be created.
    pub fn new(settings: &WindowSettings) -> Result<Self, Error> {
        let context = SdlContext::new().map_err(Error::backend)?;

        Self::open(context, &settings.clone().into(), None).map_err(Error::backend)
    }

    /// Does the work of [`Sdl3Backend::new`], with `SDL3`'s own messages as errors.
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
    /// Returns the `SDL3` message if anything cannot be created.
    pub(crate) fn open(
        context: Rc<SdlContext>,
        settings: &WindowOptions,
        inbox: Option<Rc<RefCell<Inbox>>>,
    ) -> Result<Self, String> {
        let video = context.video.clone();
        // A window's unit is known once it is open; until then, the main display's is the best
        // guess.
        let guess = Unit::new(
            video
                .get_primary_display()
                .and_then(|display| display.get_content_scale())
                .unwrap_or(1.0),
        );
        let (w, h) = guess.to_window_size(settings.size);
        let mut builder = video.window(&settings.title, w, h);

        builder.high_pixel_density();

        if settings.centered {
            builder.position_centered();
        }

        if settings.resizable {
            builder.resizable();
        }

        let window = builder.build().map_err(|e| e.to_string())?;

        // The others are there for a video driver without OpenGL, such as `dummy`.
        #[cfg(target_os = "macos")]
        if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
            sdl3::hint::set("SDL_RENDER_DRIVER", "opengl,metal,software");
        }

        // On a GPU device, if the application asked for one and it can be had.
        let gpu =
            crate::gpu_canvas::requested_formats().and_then(|formats| context.gpu_device(formats));
        let mut canvas = match gpu {
            Some(device) => match crate::gpu_canvas::create_renderer(&device, window) {
                Ok(canvas) => canvas,
                Err((window, error)) => {
                    log::warn!(
                        target: crate::LOG_TARGET,
                        "[backend::open] Could not create the GPU renderer, using the usual one: {error}"
                    );
                    create_renderer(window, None).map_err(|e| e.to_string())?
                }
            },
            None => create_renderer(window, None).map_err(|e| e.to_string())?,
        };

        // Present in step with the display: without it, frames drawn during a live resize reach
        // the screen a few events late and the window appears to zoom in and out.
        // SAFETY: the renderer is alive for as long as `canvas`.
        if !unsafe { SDL_SetRenderVSync(canvas.raw(), 1) } {
            log::debug!(
                target: crate::LOG_TARGET,
                "[backend::open] The renderer can't present in step with the display: {}",
                sdl3::get_error()
            );
        }

        // Without this, macOS scales the last frame to fit while the window is being resized,
        // and the contents bounce between that and the frames drawn mid-drag.
        crate::drawable::pin(canvas.window().raw(), canvas.raw());

        let unit = Unit::of(canvas.window());

        // The window opened on a display with another scale than the main one.
        if unit != guess {
            let (w, h) = unit.to_window_size(settings.size);

            canvas
                .window_mut()
                .set_size(w, h)
                .map_err(|e| e.to_string())?;
        }

        canvas.set_draw_color(to_sdl_color(Color::WHITE));
        canvas.clear();
        canvas.present();

        let scale = Self::read_scale(&canvas);
        let mut images = ImageCache::new();
        let (max_width, max_height) = crate::image_cache::canvas_max_texture(&canvas);

        images.set_max_texture(max_width, max_height);

        let window_id = canvas.window().id();

        context.add_window(window_id);

        let notifier = Notifier::new(context.waker.clone());

        Ok(Self {
            tray: None,
            pointer: PointerCursor::default(),
            pointer_request: None,
            scale,
            unit,
            fixed_size: (!settings.resizable).then_some(settings.size),
            minimum_size: None,
            window_id,
            context,
            inbox,
            drop_pending: Vec::new(),
            text_input: video.text_input(),
            text_input_purpose: TextInputPurpose::Text,
            text_input_active: false,
            text_input_rect: None,
            secure_input: false,
            clipboard: video.clipboard(),
            clipboard_writes: 0,
            canvas,
            images,
            meshes: MeshTextures::default(),
            compositor: Compositor::default(),
            textures: HashMap::new(),
            fonts: FontCache::new(),
            applied_mask: EventMask::ALL,
            errors: Vec::new(),
            reported: HashSet::new(),
            simulated: Vec::new(),
            simulated_scale: None,
            notifier,
        })
    }

    /// Returns the window's `SDL3` ID, which its `SDL3` events carry.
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
    /// * `parent` - The parent's `SDL3` window ID.
    pub(crate) fn set_parent(&self, parent: u32) {
        // SAFETY: `SDL_GetWindowFromID` returns null for an unknown ID, which is checked; this
        // window is alive as long as `self`, and the parent lets go of it before it is destroyed
        // (see `release_dialogs`).
        let set = unsafe {
            let parent = SDL_GetWindowFromID(SDL_WindowID(parent));

            parent.is_null() || SDL_SetWindowParent(self.canvas.window().raw(), parent)
        };

        if !set {
            log::debug!(
                target: crate::LOG_TARGET,
                "[backend::set_parent] The window manager can't keep the dialog above: {}",
                sdl3::get_error()
            );
        }
    }

    /// Lets go of the windows that are dialogs of this one.  `SDL3` destroys a window's children
    /// with it, and each belongs to a backend of its own, which destroys it.
    fn release_dialogs(&self) {
        let own = self.canvas.window().raw();

        // SAFETY: `SDL_GetWindows` returns null or an array of `count` live windows, which is
        // freed once with `SDL_free`; this window is alive as long as `self`.
        unsafe {
            let mut count = 0;
            let windows = SDL_GetWindows(&mut count);

            if windows.is_null() {
                return;
            }

            for index in 0..usize::try_from(count).unwrap_or(0) {
                let window = *windows.add(index);

                if SDL_GetWindowParent(window) == own {
                    SDL_SetWindowParent(window, std::ptr::null_mut());
                }
            }

            SDL_free(windows.cast());
        }
    }

    /// Returns whether the cursor is this window's to change: with several windows, only the one
    /// under the mouse may.
    ///
    /// # Returns
    ///
    /// `true` if the mouse is over this window, or it was always the only one.
    fn has_mouse(&self) -> bool {
        !self.context.has_several() || self.canvas.window().has_mouse_focus()
    }

    /// Turns the window's text input on or off as the engine last asked.  `SDL3` tells the
    /// platform what kind of text it is only when text input starts, so it is stopped first.
    fn apply_text_input(&mut self) {
        let window = self.canvas.window();

        self.text_input.stop(window);

        if !self.text_input_active {
            return;
        }

        let options = TextInputOptions {
            input_type: Some(text_input_type(self.text_input_purpose)),
            ..TextInputOptions::default()
        };

        if let Err(error) = self.text_input.start_with_options(window, options) {
            self.report(Error::backend(format!("text input: {error}")));
            return;
        }

        if self.text_input_purpose.is_password() {
            input_method::detach(window);
        }

        self.place_text_input();
    }

    /// Tells `SDL3` where the caret is, so the input method's candidate window opens next to it.
    /// Where the caret is in a password is never told.
    fn place_text_input(&self) {
        if let Some(rect) = self.text_input_rect
            && !self.text_input_purpose.is_password()
        {
            self.text_input
                .set_rect(self.canvas.window(), self.unit.to_window_rect(rect), 0);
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

    /// Takes over the cursor when the mouse comes to this window from another one.
    ///
    /// # Arguments
    ///
    /// * `events` - The window's events.
    fn follow_mouse(&mut self, events: &[Event]) {
        if self.context.has_several() && saw(events, &WindowEvent::MouseEnter) {
            self.apply_pointer();
        }
    }

    /// Sets the window's size.  A failure is logged and reported through
    /// [`Backend::take_notices`].
    ///
    /// # Arguments
    ///
    /// * `size` - The size in logical pixels.
    ///
    /// # Returns
    ///
    /// `true` if it was set.
    fn set_window_size(&mut self, size: Size) -> bool {
        let (w, h) = self.unit.to_window_size(size);

        if let Err(error) = self.canvas.window_mut().set_size(w, h) {
            log::warn!(
                target: crate::LOG_TARGET,
                "[backend::set_window_size] Could not resize the window: {error}"
            );
            self.report(Error::backend(error.to_string()));
            return false;
        }

        if self.fixed_size.is_some() {
            self.fixed_size = Some(size);
        }

        true
    }

    /// Takes over a changed unit: the window moved to a display with another scale, on a platform
    /// where windows are measured in physical pixels.  A window the user cannot resize keeps its
    /// logical size; another one keeps the size the desktop gave it, which is reported.
    ///
    /// # Arguments
    ///
    /// * `events` - Where the new size is reported.
    fn follow_unit(&mut self, events: &mut Vec<InputEvent>) {
        let unit = Unit::of(self.canvas.window());

        if unit == self.unit {
            return;
        }

        self.unit = unit;

        if let Some(size) = self.minimum_size {
            self.set_minimum_window_size(size);
        }

        match self.fixed_size {
            Some(size) => {
                self.set_window_size(size);
            }
            None => events.push(InputEvent::Resized(self.window_size())),
        }

        self.place_text_input();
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
    /// Returns [`Error::Image`] with the `SDL3` message if the pixels cannot be read or the file
    /// cannot be written.
    pub fn save_screenshot(&mut self, path: &str) -> Result<(), Error> {
        self.compositor
            .read_frame(&mut self.canvas, |canvas| {
                // The window shows no transparency, so the image is saved opaque too.
                canvas
                    .read_pixels(None)
                    .and_then(|surface| surface.convert_format(PixelFormat::RGB24))
                    .and_then(|surface| surface.save(path))
                    .map_err(|e| e.to_string())
            })
            .map_err(|m| Error::image(path, m))
    }

    /// Reads a window's scale factor.
    ///
    /// # Arguments
    ///
    /// * `canvas` - The window's canvas.
    ///
    /// # Returns
    ///
    /// Physical pixels per logical pixel; `1.0` if `SDL3` cannot report it.
    fn read_scale(canvas: &Canvas<Window>) -> f32 {
        sanitize_scale(canvas.window().display_scale())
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
    /// `SDL3` (`SDL_RENDER_TARGETS_RESET` or `SDL_RENDER_DEVICE_RESET`).
    ///
    /// A simulated device reset makes the backend forget its textures as a real one does, but
    /// the device has not actually freed them; `SDL3` frees them when the window closes.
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
        self.simulated_scale = scale.map(sanitize_scale);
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

impl Sdl3Backend {
    /// Brings the window forward for each system notification clicked since the last poll, and
    /// reports the clicks to the engine.
    ///
    /// # Arguments
    ///
    /// * `events` - The poll's events, which the clicks are added to.
    fn report_notification_clicks(&mut self, events: &mut Vec<InputEvent>) {
        let clicks = self.notifier.take_activations();

        if clicks.is_empty() {
            return;
        }

        let window = self.canvas.window_mut();

        window.show();
        window.restore();
        window.raise();

        events.extend(
            clicks
                .into_iter()
                .map(|(id, action)| InputEvent::NotificationActivated { id, action }),
        );
    }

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

impl Backend for Sdl3Backend {
    fn cache_policy(&self) -> CachePolicy {
        Sdl3Painter::CACHE_POLICY
    }

    /// Adds up the textures held by every `Widget`'s [`TextureStore`], the compositor, the
    /// [`FontCache`] and the [`ImageCache`]; see [`Sdl3Backend::texture_count`].
    ///
    /// # Returns
    ///
    /// The number of live textures, always `Some`.
    fn live_textures(&self) -> Option<usize> {
        Some(self.texture_count())
    }

    fn window_size(&self) -> Size {
        let (w, h) = self.canvas.window().size();

        self.unit.to_logical_size(w, h)
    }

    fn resize_window(&mut self, size: Size) {
        self.set_window_size(size);
    }

    fn scale_factor(&self) -> f32 {
        self.scale
    }

    /// The user's first preferred locale, from `SDL_GetPreferredLocales` (the system's language
    /// and region settings), such as `de_DE`.
    fn system_locale(&self) -> Option<String> {
        preferred_locale()
    }

    /// Reads the system preferences with the platform's settings tool (see the
    /// [`preferences`](crate::preferences) module; the dark appearance comes from `SDL3`), and starts a thread that reads them again
    /// every [`WATCH_INTERVAL`](crate::preferences::WATCH_INTERVAL); [`Backend::poll_events`]
    /// delivers each change.  A second call only reads them again.
    fn watch_system_preferences(&mut self) -> Option<SystemPreferences> {
        Some(self.context.watch_preferences())
    }

    /// A failure is reported through [`Backend::take_notices`].
    fn set_minimum_window_size(&mut self, size: Size) {
        self.minimum_size = Some(size);

        let (w, h) = self.unit.to_window_size(size);

        if let Err(error) = self
            .canvas
            .window_mut()
            .set_minimum_size(w.max(1), h.max(1))
        {
            self.report(Error::backend(error.to_string()));
        }
    }

    /// Reads the window's position, size, maximized state and display from `SDL3`.
    ///
    /// # Returns
    ///
    /// The placement, always `Some`; the display is `0` if `SDL3` cannot tell.
    fn window_placement(&self) -> Option<WindowPlacement> {
        let window = self.canvas.window();
        let (x, y) = window.position();
        let displays = window.subsystem().displays().unwrap_or_default();
        let display = window
            .get_display()
            .ok()
            .and_then(|on| displays.iter().position(|d| d.to_ll() == on.to_ll()));

        Some(WindowPlacement {
            position: self.unit.to_logical_point(x as f32, y as f32),
            size: self.window_size(),
            maximized: window.is_maximized(),
            display: display.and_then(|i| u32::try_from(i).ok()).unwrap_or(0),
        })
    }

    /// Reads every display's bounds from `SDL3`, the main display first.
    ///
    /// # Returns
    ///
    /// The bounds; empty if `SDL3` cannot list the displays.
    fn displays(&self) -> Vec<Rect> {
        self.canvas
            .window()
            .subsystem()
            .displays()
            .unwrap_or_default()
            .iter()
            .filter_map(|display| display.get_bounds().ok())
            .map(|bounds| self.unit.to_logical_rect(bounds))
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
        let (x, y) = self.unit.to_window_point(placement.position);
        let window = self.canvas.window_mut();

        if window.is_maximized() {
            window.restore();
        }

        window.set_position(WindowPos::Positioned(x), WindowPos::Positioned(y));

        if self.set_window_size(placement.size) && placement.maximized {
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

    /// Shows the tray icon with `SDL3`'s tray API (`SDL_CreateTray`), or updates the one
    /// showing.  The menu is the system's tray menu, as `SDL3` reports no left click on the icon.
    ///
    /// # Arguments
    ///
    /// * `tray` - What to show.
    ///
    /// # Returns
    ///
    /// `false` when the desktop has no tray.
    fn show_tray(&mut self, tray: &Tray) -> bool {
        let scale = self.scale_factor();

        if let Some(shown) = &mut self.tray {
            shown.update(tray, scale);
            return true;
        }

        match SdlTray::create(tray, scale, self.context.waker.clone()) {
            Ok(created) => {
                self.tray = Some(created);
                true
            }
            Err(error) => {
                log::info!(
                    target: crate::LOG_TARGET,
                    "[backend::show_tray] This desktop has no system tray: {error}"
                );
                false
            }
        }
    }

    fn remove_tray(&mut self) {
        self.tray = None;
    }

    fn set_window_visible(&mut self, visible: bool) {
        let window = self.canvas.window_mut();

        if visible {
            window.show();
        } else {
            window.hide();
        }
    }

    /// Shows the pointer as an `SDL3` hardware cursor (see [`crate::cursor`]).  A cursor that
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
    /// `SDL3` sizes cursors in points (see [`crate::cursor::pointer_scale`]).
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
        let purpose = if active {
            purpose
        } else {
            TextInputPurpose::Text
        };

        // Restarting would end a composition, so it is done only when something changed.
        if (active, purpose) == (self.text_input_active, self.text_input_purpose) {
            return;
        }

        self.text_input_active = active;
        self.text_input_purpose = purpose;
        self.apply_text_input();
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
        self.place_text_input();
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

        // A device reset freed every texture: forget the handles before anything draws again.
        if raw
            .iter()
            .any(|event| matches!(event, Event::RenderDeviceReset { .. }))
        {
            self.forget_gpu_resources();
        }

        // Windows: `SDL3` turns the input method on again when the window gains the focus.
        if self.text_input_purpose.is_password() && saw(&raw, &WindowEvent::FocusGained) {
            input_method::detach(self.canvas.window());
        }

        self.follow_mouse(&raw);

        let mut scaled = Vec::new();

        // Before the events are converted, so they are read in the new unit.
        self.follow_unit(&mut scaled);

        let mouse = self.context.pump.borrow().mouse_state();
        let context = InputContext {
            pointer: self.unit.to_logical_point(mouse.x(), mouse.y()),
            window: self.window_size(),
            unit: self.unit,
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

        events.append(&mut scaled);

        // The scale is compared after every poll, rather than waiting for `SDL3`'s event, so a
        // simulated scale factor takes the same path.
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

        // The tray menu's callbacks ran while `SDL3` pumped the events above.
        if let Some(tray) = &self.tray {
            events.extend(tray.take_events());
        }
        self.report_notification_clicks(&mut events);

        events
    }

    fn poll_events_live(
        &mut self,
        wait: Option<Duration>,
        live: &mut dyn FnMut(&mut dyn Backend, Vec<InputEvent>),
    ) -> Vec<InputEvent> {
        let context = Rc::clone(&self.context);
        let backend: *mut Sdl3Backend = self;

        context.gather(
            // SAFETY: the closure runs only inside `poll_events`, on this thread, while it is
            // blocked in `SDL3` and uses nothing of the backend; `self` outlives the call.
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
        let mut painter = Sdl3Painter::new(&mut self.canvas, &mut self.fonts).with_scale(scale);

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
        let result = self
            .canvas
            .with_texture_canvas(&mut texture, |texture_canvas| {
                // `SDL3` keeps a clipping rectangle for each target, until it is cleared.
                texture_canvas.set_clip_rect(None);

                let mut painter = Sdl3Painter::new(texture_canvas, fonts)
                    .with_images(images)
                    .with_mesh_textures(meshes)
                    .with_scale(scale)
                    .layered();

                paint(&mut painter);
                see_through = painter.is_see_through();
                painted = painter.take_errors();
            });

        // Only a `Widget` with transparent pixels is blended; the rest are copied as they are.
        if !see_through {
            texture.set_blend_mode(BlendMode::None);
        } else if let Err(message) = alpha::set_premultiplied_blend(&texture) {
            texture.set_blend_mode(BlendMode::Blend);
            painted.push(Error::texture(message));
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
    /// with the same [`Sdl3Painter`] the `Widget` textures use, and reads it back as straight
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
            PixelFormat::ARGB8888,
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
                texture_canvas.set_draw_color(sdl3::pixels::Color::RGBA(0, 0, 0, 0));
                texture_canvas.clear();

                let mut painter = Sdl3Painter::new(texture_canvas, fonts)
                    .with_images(images)
                    .with_mesh_textures(meshes)
                    .with_scale(scale)
                    .layered();

                paint(&mut painter);
                see_through = painter.is_see_through();
                errors = painter.take_errors();

                let area = sdl3::rect::Rect::new(0, 0, physical.w, physical.h);

                pixels = texture_canvas
                    .read_pixels(area)
                    .and_then(|surface| surface.convert_format(PixelFormat::RGBA32))
                    .map(|surface| packed_pixels(&surface, 4))
                    .map_err(|e| e.to_string());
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
            .begin_partial(&mut self.canvas, crate::painter::to_sdl_rect(physical))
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

        if let Err(error) = self.canvas.fill_rect(to_sdl_frect(physical)) {
            self.report(Error::texture(error.to_string()));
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
            && let Err(error) = self
                .canvas
                .copy(texture, to_sdl_frect(source), to_sdl_frect(dest))
        {
            self.report(Error::texture(error.to_string()));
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
            .fill_rect(to_sdl_frect(to_physical(rect, self.scale)));

        self.canvas.set_blend_mode(BlendMode::None);

        if let Err(error) = filled {
            self.report(Error::texture(error.to_string()));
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

        if !self.canvas.present() {
            self.report(Error::texture(sdl3::get_error().to_string()));
        }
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

    /// Reads Caps Lock from `SDL3`'s modifier state, which is as of the last events polled.
    ///
    /// # Returns
    ///
    /// `true` while Caps Lock is on.
    fn caps_lock(&self) -> bool {
        self.context
            .sdl
            .keyboard()
            .mod_state()
            .intersects(sdl3::keyboard::Mod::CAPSMOD)
    }

    fn clipboard_text(&mut self) -> Option<String> {
        self.clipboard
            .clipboard_text()
            .ok()
            .filter(|t| !t.is_empty())
    }

    fn clipboard_image(&mut self) -> Option<Vec<u8>> {
        // The formats `SDL3_image` reads that systems put on a clipboard: macOS, Wayland, and
        // X11 offer PNG; Windows offers a bitmap.
        [c"image/png", c"image/bmp", c"image/jpeg"]
            .into_iter()
            .find_map(clipboard_data)
    }

    fn has_clipboard_text(&mut self) -> bool {
        // `SDL3` checks without reading on Windows, macOS and Wayland.  On X11,
        // `SDL_HasClipboardText` reads the whole clipboard, so callers must not poll this.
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

    fn open_url(&mut self, url: &str) -> Result<(), String> {
        sdl3::url::open_url(url).map_err(|e| e.to_string())
    }

    fn has_system_notifications(&self) -> bool {
        Notifier::is_available()
    }

    fn send_notification(
        &mut self,
        id: NotificationId,
        notification: &Notification,
        buttons: &[(ActionId, String)],
    ) -> Result<(), String> {
        self.notifier.send(id, notification, buttons)
    }
}

/// Returns whether one of a window's events is `wanted`.
///
/// # Arguments
///
/// * `events` - The window's events.
/// * `wanted` - The window event to look for.
///
/// # Returns
///
/// `true` if it is among them.
fn saw(events: &[Event], wanted: &WindowEvent) -> bool {
    events
        .iter()
        .any(|event| matches!(event, Event::Window { win_event, .. } if win_event == wanted))
}

/// Reads the clipboard's data of one MIME type.
///
/// # Returns
///
/// A copy of the data, or `None` if the clipboard holds none of that type.
fn clipboard_data(mime: &CStr) -> Option<Vec<u8>> {
    // SAFETY: `mime` is a C string that lives through both calls.  `SDL_GetClipboardData`
    // returns null or a buffer of `size` bytes, which is copied and then freed once with
    // `SDL_free`.
    unsafe {
        if !SDL_HasClipboardData(mime.as_ptr()) {
            return None;
        }

        let mut size = 0;
        let data = SDL_GetClipboardData(mime.as_ptr(), &raw mut size);

        if data.is_null() {
            return None;
        }

        let bytes = std::slice::from_raw_parts(data.cast::<u8>(), size).to_vec();

        SDL_free(data);
        (!bytes.is_empty()).then_some(bytes)
    }
}

/// Asks `SDL3` for the user's first preferred locale.
///
/// # Returns
///
/// The language, and the country if there is one, such as `de_DE`; `None` if the system does not
/// tell.
fn preferred_locale() -> Option<String> {
    // SAFETY: `SDL_GetPreferredLocales` returns null or an array ending in a null pointer, freed
    // once with `SDL_free`; each entry points to C strings that live as long as the array, and
    // the country may be null.
    unsafe {
        let locales = SDL_GetPreferredLocales(std::ptr::null_mut());

        if locales.is_null() {
            return None;
        }

        let text = |raw: *const std::ffi::c_char| {
            (!raw.is_null()).then(|| CStr::from_ptr(raw).to_string_lossy().into_owned())
        };
        let locale = (*locales).as_ref().and_then(|first| {
            let language = text(first.language)?;

            Some(match text(first.country) {
                Some(country) => format!("{language}_{country}"),
                None => language,
            })
        });

        SDL_free(locales.cast());
        locale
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
/// Returns [`Error::Backend`] if the window cannot be created (see [`Sdl3Backend::new`]).
pub fn event_loop<S>(engine: &mut Engine<S>, settings: WindowSettings) -> Result<EventLoop, Error> {
    let backend = Sdl3Backend::new(&settings)?;

    log::info!(
        target: crate::LOG_TARGET,
        "[backend::event_loop] Starting the event loop"
    );

    Ok(engine.event_loop(Box::new(backend)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_has_a_text_input_type_of_its_own() {
        assert_eq!(
            [
                TextInputPurpose::Text,
                TextInputPurpose::PasswordHidden,
                TextInputPurpose::PasswordVisible,
            ]
            .map(text_input_type),
            [
                TextInputType::Text,
                TextInputType::PasswordHidden,
                TextInputType::PasswordVisible,
            ]
        );
    }
}
