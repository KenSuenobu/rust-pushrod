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

//! # GL Canvas
//!
//! A `Widget` that renders 3D with OpenGL on `SDL2`, offscreen, and copies each frame into the
//! window.
//!
//! `SDL2`'s renderer can't safely share an OpenGL context with code of its own, so the canvas
//! keeps a separate one: an OpenGL 3.2 core profile context (or a newer one, as the driver
//! gives) on a hidden window of its own.  Its draw closure receives a [`GlFrame`]: a framebuffer
//! object the size of the canvas in physical pixels, with a color and a depth and stencil
//! buffer, already bound and with the viewport set to all of it, and the means to load OpenGL
//! functions ([`GlFrame::get_proc_address`]).  After the closure returns, the canvas reads the
//! picture back to memory and uploads it into the window's renderer, so other `Widget`s draw over
//! and around it, whatever renderer `SDL2` uses (OpenGL, Direct3D, Metal, or software).
//!
//! The copy through memory makes it slower than the `SDL3` GPU canvas, which composes on the GPU:
//! see [`GlCanvas::frame_time`].  Prefer `pushrod-sdl3`'s `GpuCanvas` for a new application; use
//! this canvas where the application stays on `SDL2`, or already has OpenGL code.
//!
//! The context is created the first time the canvas is painted, and kept for as long as the
//! canvas lives, so the closure creates its shaders, buffers, and textures the first time it runs
//! and keeps them.  The framebuffer follows the canvas's size and the scale factor, and keeps its
//! contents between frames.  Its pixels are copied as they are, without blending: clear it with
//! an opaque color.
//!
//! Redraw is on demand by default: the closure runs only when the `Widget` is invalidated.  In
//! continuous mode ([`GlCanvas::continuous`]) it runs on every frame, at the display rate.  An
//! optional event closure receives pointer, keyboard, text, and focus events like any `Widget`'s,
//! and gives the canvas a place in the Tab order.  All of this works as it does for
//! [`SdlCanvas`](crate::sdl_canvas::SdlCanvas).
//!
//! Where there is no OpenGL (the machine has no driver for it, the driver has no OpenGL 3.2, the
//! video driver is `SDL2`'s `dummy` one, or the backend is the headless one used in tests) the
//! `Widget` draws a labelled placeholder instead: a white box with a black border and its name,
//! or "GL canvas", in the middle.  A warning is logged once.

use crate::sdl_canvas::{EventFn, default_events, keep_state, paint_placeholder};
use pushrod::cache::CacheHint;
use pushrod::color::Color;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{Point, Size, to_physical_size};
use pushrod::paint::Painter;
use pushrod::widget::{Behavior, Widget, WidgetCore};
use sdl2::VideoSubsystem;
use sdl2::event::{Event as SdlEvent, WindowEvent};
use sdl2::pixels::PixelFormatEnum;
use sdl2::render::{BlendMode, Canvas};
use sdl2::video::{GLContext, Window};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// The closure that draws the canvas: the frame and the data.
type DrawFn<S> = dyn FnMut(&GlFrame<'_>, &S) -> Result<(), Box<dyn std::error::Error>>;

/// The label the placeholder shows for a canvas with no name.
const PLACEHOLDER_LABEL: &str = "GL canvas";

/// The OpenGL version the canvas's context is created with: 3.2, the core profile, which every
/// desktop driver offers, macOS's among them.
const GL_VERSION: (u8, u8) = (3, 2);

// The OpenGL names the canvas uses itself, from the OpenGL 3.2 core specification.
const GL_FRAMEBUFFER: u32 = 0x8D40;
const GL_READ_FRAMEBUFFER: u32 = 0x8CA8;
const GL_RENDERBUFFER: u32 = 0x8D41;
const GL_RGBA8: u32 = 0x8058;
const GL_DEPTH24_STENCIL8: u32 = 0x88F0;
const GL_COLOR_ATTACHMENT0: u32 = 0x8CE0;
const GL_DEPTH_STENCIL_ATTACHMENT: u32 = 0x821A;
const GL_FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;
const GL_RGBA: u32 = 0x1908;
const GL_UNSIGNED_BYTE: u32 = 0x1401;
const GL_PIXEL_PACK_BUFFER: u32 = 0x88EB;
const GL_PACK_ROW_LENGTH: u32 = 0x0D02;
const GL_PACK_SKIP_ROWS: u32 = 0x0D03;
const GL_PACK_SKIP_PIXELS: u32 = 0x0D04;
const GL_PACK_ALIGNMENT: u32 = 0x0D05;

/// How many canvases' hidden windows are open, across the process.
static HIDDEN_WINDOWS: AtomicUsize = AtomicUsize::new(0);

/// Makes the user closing a window quit, as `SDL2` would, while a canvas's hidden window is open.
///
/// `SDL2` sends `Quit` when the last of its windows is closed, and a canvas's hidden window is one
/// of them, so closing the application's only window would no longer quit.  While a hidden window
/// is open, a close of `window_id` with no `Quit` after it gets one.  An application with several
/// windows ([`Application`](crate::Application)) turns each close into that window's `Quit`
/// already.
///
/// # Arguments
///
/// * `events` - The `SDL2` events of one poll.
/// * `window_id` - The `SDL2` ID of the backend's window.
pub(crate) fn quit_on_close(events: &mut Vec<SdlEvent>, window_id: u32) {
    add_quit(events, window_id, HIDDEN_WINDOWS.load(Ordering::Relaxed));
}

/// Does the work of [`quit_on_close`].
///
/// # Arguments
///
/// * `events` - The `SDL2` events of one poll.
/// * `window_id` - The `SDL2` ID of the backend's window.
/// * `hidden` - How many canvases' hidden windows are open.
fn add_quit(events: &mut Vec<SdlEvent>, window_id: u32, hidden: usize) {
    if hidden == 0
        || events
            .iter()
            .any(|event| matches!(event, SdlEvent::Quit { .. }))
    {
        return;
    }

    let closed = events.iter().find_map(|event| match event {
        SdlEvent::Window {
            timestamp,
            window_id: id,
            win_event: WindowEvent::Close,
        } if *id == window_id => Some(*timestamp),
        _ => None,
    });

    if let Some(timestamp) = closed {
        events.push(SdlEvent::Quit { timestamp });
    }
}

/// How long the last frame of a [`GlCanvas`] took, in two parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct FrameTime {
    /// From the start of the frame until OpenGL finished what the draw closure asked for:
    /// rendering, on the GPU.
    pub render: Duration,
    /// Reading the picture back to memory and uploading it into the window's renderer: what the
    /// `SDL3` GPU canvas does not have to do.
    pub copy: Duration,
}

impl FrameTime {
    /// Returns the whole frame's time: rendering and the copy.
    ///
    /// # Returns
    ///
    /// `render` plus `copy`.
    pub fn total(&self) -> Duration {
        self.render + self.copy
    }
}

/// The OpenGL functions the canvas calls itself, loaded from the driver.
#[derive(Clone, Copy)]
struct Functions {
    gen_framebuffers: unsafe extern "system" fn(i32, *mut u32),
    delete_framebuffers: unsafe extern "system" fn(i32, *const u32),
    bind_framebuffer: unsafe extern "system" fn(u32, u32),
    gen_renderbuffers: unsafe extern "system" fn(i32, *mut u32),
    delete_renderbuffers: unsafe extern "system" fn(i32, *const u32),
    bind_renderbuffer: unsafe extern "system" fn(u32, u32),
    renderbuffer_storage: unsafe extern "system" fn(u32, u32, i32, i32),
    framebuffer_renderbuffer: unsafe extern "system" fn(u32, u32, u32, u32),
    check_framebuffer_status: unsafe extern "system" fn(u32) -> u32,
    bind_buffer: unsafe extern "system" fn(u32, u32),
    viewport: unsafe extern "system" fn(i32, i32, i32, i32),
    read_buffer: unsafe extern "system" fn(u32),
    pixel_storei: unsafe extern "system" fn(u32, i32),
    read_pixels: unsafe extern "system" fn(i32, i32, i32, i32, u32, u32, *mut c_void),
    finish: unsafe extern "system" fn(),
}

/// Loads one OpenGL function.
///
/// # Arguments
///
/// * `video` - The video subsystem, whose OpenGL library is loaded and whose context is current.
/// * `name` - The function's name, such as `"glReadPixels"`.
///
/// # Returns
///
/// The function.
///
/// # Errors
///
/// Returns a message naming the function if the driver does not have it.
///
/// # Safety
///
/// `F` must be the `extern "system"` function pointer type of the function called `name`.
unsafe fn load<F: Copy>(video: &VideoSubsystem, name: &str) -> Result<F, String> {
    let address = video.gl_get_proc_address(name);

    if address.is_null() {
        return Err(format!("the OpenGL driver has no {name}"));
    }

    debug_assert_eq!(size_of::<F>(), size_of::<*const ()>());

    // SAFETY: the address is not null, and the caller guarantees that `F` is the function
    // pointer type of `name`, which is the size of a pointer.
    Ok(unsafe { std::mem::transmute_copy::<*const (), F>(&address) })
}

impl Functions {
    /// Loads the functions from the OpenGL driver.
    ///
    /// # Arguments
    ///
    /// * `video` - The video subsystem, with the canvas's context current.
    ///
    /// # Returns
    ///
    /// The functions.
    ///
    /// # Errors
    ///
    /// Returns a message naming the first function the driver does not have.
    fn load(video: &VideoSubsystem) -> Result<Self, String> {
        // SAFETY: each type below is the signature of the function named beside it in the
        // OpenGL 3.2 core specification, with `GLenum`, `GLuint`, and `GLbitfield` as `u32`,
        // `GLint` and `GLsizei` as `i32`, and the platform's OpenGL calling convention.
        unsafe {
            Ok(Self {
                gen_framebuffers: load(video, "glGenFramebuffers")?,
                delete_framebuffers: load(video, "glDeleteFramebuffers")?,
                bind_framebuffer: load(video, "glBindFramebuffer")?,
                gen_renderbuffers: load(video, "glGenRenderbuffers")?,
                delete_renderbuffers: load(video, "glDeleteRenderbuffers")?,
                bind_renderbuffer: load(video, "glBindRenderbuffer")?,
                renderbuffer_storage: load(video, "glRenderbufferStorage")?,
                framebuffer_renderbuffer: load(video, "glFramebufferRenderbuffer")?,
                check_framebuffer_status: load(video, "glCheckFramebufferStatus")?,
                bind_buffer: load(video, "glBindBuffer")?,
                viewport: load(video, "glViewport")?,
                read_buffer: load(video, "glReadBuffer")?,
                pixel_storei: load(video, "glPixelStorei")?,
                read_pixels: load(video, "glReadPixels")?,
                finish: load(video, "glFinish")?,
            })
        }
    }
}

/// The OpenGL context that was current before the canvas made its own current, so it can be put
/// back: `SDL2`'s OpenGL renderer relies on it.
struct Current {
    window: *mut sdl2::sys::SDL_Window,
    context: sdl2::sys::SDL_GLContext,
}

impl Current {
    /// Reads the window and the context current on this thread.
    ///
    /// # Returns
    ///
    /// Them, either of which may be null.
    fn read() -> Self {
        // SAFETY: both only read `SDL2`'s record of the current context.
        unsafe {
            Self {
                window: sdl2::sys::SDL_GL_GetCurrentWindow(),
                context: sdl2::sys::SDL_GL_GetCurrentContext(),
            }
        }
    }

    /// Makes the window and the context current again, or none if there was none.
    fn restore(&self) {
        // SAFETY: the window and the context were current a moment ago, on this thread, and the
        // canvas destroys neither; null for both releases the current context.
        let failed = unsafe { sdl2::sys::SDL_GL_MakeCurrent(self.window, self.context) } != 0;

        if failed {
            log::warn!(
                target: crate::LOG_TARGET,
                "[gl_canvas::restore] Could not make the renderer's OpenGL context current \
                 again: {}",
                sdl2::get_error()
            );
        }
    }
}

/// The `SDL2` OpenGL attributes the canvas sets to create its context: the version, the core
/// profile, forward compatibility (which macOS requires), and sharing nothing with the renderer's
/// context.
const ATTRIBUTES: [(sdl2::sys::SDL_GLattr, i32); 5] = [
    (
        sdl2::sys::SDL_GLattr::SDL_GL_CONTEXT_MAJOR_VERSION,
        GL_VERSION.0 as i32,
    ),
    (
        sdl2::sys::SDL_GLattr::SDL_GL_CONTEXT_MINOR_VERSION,
        GL_VERSION.1 as i32,
    ),
    (
        sdl2::sys::SDL_GLattr::SDL_GL_CONTEXT_PROFILE_MASK,
        sdl2::sys::SDL_GLprofile::SDL_GL_CONTEXT_PROFILE_CORE as i32,
    ),
    (
        sdl2::sys::SDL_GLattr::SDL_GL_CONTEXT_FLAGS,
        sdl2::sys::SDL_GLcontextFlag::SDL_GL_CONTEXT_FORWARD_COMPATIBLE_FLAG as i32,
    ),
    (sdl2::sys::SDL_GLattr::SDL_GL_SHARE_WITH_CURRENT_CONTEXT, 0),
];

/// The values [`ATTRIBUTES`] had before the canvas set them, so they can be put back for the
/// windows the application opens afterward.
struct Attributes([i32; ATTRIBUTES.len()]);

impl Attributes {
    /// Reads the attributes, then sets those of the canvas's context.
    ///
    /// # Returns
    ///
    /// The attributes as they were.
    fn set_for_canvas() -> Self {
        let mut saved = [0; ATTRIBUTES.len()];

        for ((attribute, value), old) in ATTRIBUTES.iter().zip(&mut saved) {
            // SAFETY: SDL's video subsystem is initialized (a window is open), and `old` is a
            // valid place for one `int`.
            unsafe {
                sdl2::sys::SDL_GL_GetAttribute(*attribute, old);
                sdl2::sys::SDL_GL_SetAttribute(*attribute, *value);
            }
        }

        Self(saved)
    }

    /// Puts the attributes back.
    fn restore(&self) {
        for ((attribute, _), old) in ATTRIBUTES.iter().zip(self.0) {
            // SAFETY: SDL's video subsystem is initialized.
            unsafe { sdl2::sys::SDL_GL_SetAttribute(*attribute, old) };
        }
    }
}

/// A canvas's hidden window, counted in [`HIDDEN_WINDOWS`] for as long as it is open.
struct HiddenWindow(Window);

impl HiddenWindow {
    /// Counts the window.
    ///
    /// # Arguments
    ///
    /// * `window` - The hidden window just opened.
    ///
    /// # Returns
    ///
    /// The counted window.
    fn new(window: Window) -> Self {
        HIDDEN_WINDOWS.fetch_add(1, Ordering::Relaxed);
        Self(window)
    }
}

impl Drop for HiddenWindow {
    /// Stops counting the window, which is closed right after.
    fn drop(&mut self) {
        HIDDEN_WINDOWS.fetch_sub(1, Ordering::Relaxed);
    }
}

/// The canvas's own OpenGL context, and the framebuffer it renders into.
///
/// The context is declared before the window, so it is deleted first.
struct Offscreen {
    /// The canvas's context, current only while the canvas renders.
    context: GLContext,
    /// The hidden window the context belongs to; nothing is drawn into it.
    window: HiddenWindow,
    /// The OpenGL functions the canvas calls itself.
    gl: Functions,
    /// The framebuffer object the closure renders into.
    framebuffer: u32,
    /// The framebuffer's color buffer: RGBA, eight bits a channel.
    color: u32,
    /// The framebuffer's depth and stencil buffer.
    depth: u32,
    /// The framebuffer's size in physical pixels; zero before the first frame.
    width: u32,
    /// The framebuffer's height in physical pixels.
    height: u32,
    /// The picture read back, bottom row first, as OpenGL gives it.
    pixels: Vec<u8>,
}

impl Offscreen {
    /// Creates the hidden window, its context, and an empty framebuffer, then makes the context
    /// that was current before current again.
    ///
    /// # Arguments
    ///
    /// * `video` - The video subsystem of the window the canvas is drawn in.
    ///
    /// # Returns
    ///
    /// The offscreen target.
    ///
    /// # Errors
    ///
    /// Returns a message if the window, the context, or an OpenGL function is missing.
    fn new(video: &VideoSubsystem) -> Result<Self, String> {
        let previous = Current::read();
        let saved = Attributes::set_for_canvas();
        let created = Self::create(video);

        saved.restore();
        previous.restore();
        created
    }

    /// Does the work of [`Offscreen::new`], leaving the new context current.
    ///
    /// # Arguments
    ///
    /// * `video` - The video subsystem, with the canvas's attributes set.
    ///
    /// # Returns
    ///
    /// The offscreen target.
    ///
    /// # Errors
    ///
    /// Returns a message if the window, the context, or an OpenGL function is missing.
    fn create(video: &VideoSubsystem) -> Result<Self, String> {
        let window = video
            .window("Pushrod GL canvas", 1, 1)
            .opengl()
            .hidden()
            .build()
            .map_err(|error| error.to_string())?;
        let window = HiddenWindow::new(window);
        // Creating the context makes it current.
        let context = window.0.gl_create_context()?;
        let gl = Functions::load(video)?;
        let mut names = [0u32; 3];

        // SAFETY: the canvas's context is current, and each pointer is valid for one name.
        unsafe {
            (gl.gen_framebuffers)(1, &mut names[0]);
            (gl.gen_renderbuffers)(1, &mut names[1]);
            (gl.gen_renderbuffers)(1, &mut names[2]);
        }

        Ok(Self {
            context,
            window,
            gl,
            framebuffer: names[0],
            color: names[1],
            depth: names[2],
            width: 0,
            height: 0,
            pixels: Vec::new(),
        })
    }

    /// Makes the canvas's context current, gives the framebuffer the size asked for, binds it,
    /// and sets the viewport to all of it.
    ///
    /// # Arguments
    ///
    /// * `width`, `height` - The size in physical pixels; at least one each.
    ///
    /// # Errors
    ///
    /// Returns a message if the context can't be made current, or the framebuffer is not
    /// complete at this size.
    fn begin(&mut self, width: u32, height: u32) -> Result<(), String> {
        self.window.0.gl_make_current(&self.context)?;

        let gl = self.gl;
        let (w, h) = (width as i32, height as i32);

        // SAFETY: the canvas's context is current, and the names were created in it.
        unsafe {
            (gl.bind_framebuffer)(GL_FRAMEBUFFER, self.framebuffer);

            if (width, height) != (self.width, self.height) {
                (gl.bind_renderbuffer)(GL_RENDERBUFFER, self.color);
                (gl.renderbuffer_storage)(GL_RENDERBUFFER, GL_RGBA8, w, h);
                (gl.bind_renderbuffer)(GL_RENDERBUFFER, self.depth);
                (gl.renderbuffer_storage)(GL_RENDERBUFFER, GL_DEPTH24_STENCIL8, w, h);
                (gl.bind_renderbuffer)(GL_RENDERBUFFER, 0);
                (gl.framebuffer_renderbuffer)(
                    GL_FRAMEBUFFER,
                    GL_COLOR_ATTACHMENT0,
                    GL_RENDERBUFFER,
                    self.color,
                );
                (gl.framebuffer_renderbuffer)(
                    GL_FRAMEBUFFER,
                    GL_DEPTH_STENCIL_ATTACHMENT,
                    GL_RENDERBUFFER,
                    self.depth,
                );

                let status = (gl.check_framebuffer_status)(GL_FRAMEBUFFER);

                if status != GL_FRAMEBUFFER_COMPLETE {
                    self.width = 0;
                    self.height = 0;

                    return Err(format!(
                        "the framebuffer is not complete at {width} x {height} (status {status:#x})"
                    ));
                }

                self.width = width;
                self.height = height;
                self.pixels.resize((width * height * 4) as usize, 0);
            }

            (gl.viewport)(0, 0, w, h);
        }

        Ok(())
    }

    /// Waits until OpenGL has finished what the closure asked for.
    fn finish(&self) {
        // SAFETY: the canvas's context is current.
        unsafe { (self.gl.finish)() };
    }

    /// Reads the framebuffer's picture into [`Offscreen::pixels`], whatever the closure left
    /// bound.
    fn read_back(&mut self) {
        let gl = self.gl;

        // SAFETY: the canvas's context is current, and `pixels` holds `width` times `height`
        // RGBA pixels, packed as the pack state set here says.
        unsafe {
            (gl.bind_framebuffer)(GL_READ_FRAMEBUFFER, self.framebuffer);
            (gl.read_buffer)(GL_COLOR_ATTACHMENT0);
            (gl.bind_buffer)(GL_PIXEL_PACK_BUFFER, 0);
            (gl.pixel_storei)(GL_PACK_ALIGNMENT, 4);
            (gl.pixel_storei)(GL_PACK_ROW_LENGTH, 0);
            (gl.pixel_storei)(GL_PACK_SKIP_ROWS, 0);
            (gl.pixel_storei)(GL_PACK_SKIP_PIXELS, 0);
            (gl.read_pixels)(
                0,
                0,
                self.width as i32,
                self.height as i32,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
                self.pixels.as_mut_ptr().cast(),
            );
        }
    }
}

impl Drop for Offscreen {
    /// Deletes the framebuffer in the canvas's context, then makes the context that was current
    /// before current again; the context and the window are destroyed after.
    fn drop(&mut self) {
        let previous = Current::read();

        if self.window.0.gl_make_current(&self.context).is_ok() {
            let names = [self.color, self.depth];

            // SAFETY: the canvas's context is current, and the names were created in it.
            unsafe {
                (self.gl.delete_framebuffers)(1, &self.framebuffer);
                (self.gl.delete_renderbuffers)(2, names.as_ptr());
            }
        }

        previous.restore();
    }
}

/// Whether a canvas has its offscreen target yet.
enum State {
    /// Not painted with an `SDL2` renderer yet.
    Untried,
    /// Ready to render.
    Ready(Box<Offscreen>),
    /// OpenGL could not be set up here; the canvas shows its placeholder.
    Failed,
}

/// What a [`GlCanvas`]'s draw closure renders one frame with.
///
/// When the closure runs, the canvas's OpenGL context is current, its framebuffer object
/// ([`GlFrame::framebuffer`]) is bound, and the viewport covers all of it.  The closure clears it,
/// draws, and returns; it never swaps buffers.  The context is an OpenGL 3.2 core profile one
/// (or newer), so shaders are written in GLSL 1.50 (`#version 150`) or later.
pub struct GlFrame<'a> {
    video: &'a VideoSubsystem,
    framebuffer: u32,
    size: Size,
    pixel_size: (u32, u32),
    scale: f32,
}

impl fmt::Debug for GlFrame<'_> {
    /// Formats the frame's framebuffer and sizes.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GlFrame")
            .field("framebuffer", &self.framebuffer)
            .field("size", &self.size)
            .field("pixel_size", &self.pixel_size)
            .field("scale", &self.scale)
            .finish_non_exhaustive()
    }
}

impl GlFrame<'_> {
    /// Returns the address of an OpenGL function in the canvas's context, for an OpenGL binding
    /// crate's loader: `glow::Context::from_loader_function(|name| frame.get_proc_address(name))`,
    /// or `gl::load_with`.  Load the functions once, the first time the closure runs: the
    /// context lasts as long as the canvas.
    ///
    /// # Arguments
    ///
    /// * `name` - The function's name, such as `"glDrawElements"`.
    ///
    /// # Returns
    ///
    /// The address, or null if the driver does not have the function.
    pub fn get_proc_address(&self, name: &str) -> *const c_void {
        self.video.gl_get_proc_address(name).cast()
    }

    /// Returns the name of the framebuffer object the canvas shows, which is bound when the
    /// closure runs.  A closure that binds another framebuffer binds this one again before it
    /// draws the picture to show.
    ///
    /// # Returns
    ///
    /// The OpenGL framebuffer name.
    pub fn framebuffer(&self) -> u32 {
        self.framebuffer
    }

    /// Returns the canvas's size in logical pixels.
    ///
    /// # Returns
    ///
    /// The size.
    pub fn size(&self) -> Size {
        self.size
    }

    /// Returns the size of the framebuffer, in physical pixels: the logical size times the scale
    /// factor.  Use it for the aspect ratio, and for a viewport the closure sets itself.
    ///
    /// # Returns
    ///
    /// The width and the height.
    pub fn pixel_size(&self) -> (u32, u32) {
        self.pixel_size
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

/// A `Widget` that renders 3D with OpenGL on `SDL2`, offscreen, drawn by an application closure,
/// and copied into the window each frame.
///
/// `S` is the data the closures share: the draw closure reads it, and the event closure may
/// change it.  [`GlCanvas::new`] creates a canvas with no data (`S` is `()`);
/// [`GlCanvas::with_data`] attaches some.
///
/// The canvas always keeps a texture of its own ([`CacheHint::Own`]).
///
/// # Examples
///
/// ```rust
/// use pushrod::geometry::{point, size};
/// use pushrod_sdl2::gl_canvas::GlCanvas;
///
/// /// `glClearColor` and `glClear`, as an OpenGL binding crate declares them.
/// type ClearColor = unsafe extern "system" fn(f32, f32, f32, f32);
/// type Clear = unsafe extern "system" fn(u32);
///
/// // A canvas cleared to gray: load the functions, then call them.
/// let canvas = GlCanvas::new(point(10, 10), size(320, 240), |frame, _| {
///     let (clear_color, clear) = (
///         frame.get_proc_address("glClearColor"),
///         frame.get_proc_address("glClear"),
///     );
///
///     if clear_color.is_null() || clear.is_null() {
///         return Err("no glClear here".into());
///     }
///
///     // SAFETY: the addresses are OpenGL's `glClearColor` and `glClear`, and the canvas's
///     // context is current while the closure runs.
///     unsafe {
///         let clear_color: ClearColor = std::mem::transmute(clear_color);
///         let clear: Clear = std::mem::transmute(clear);
///
///         clear_color(0.5, 0.5, 0.5, 1.0);
///         clear(0x4000); // GL_COLOR_BUFFER_BIT
///     }
///
///     Ok(())
/// });
/// ```
pub struct GlCanvas<S: 'static = ()> {
    core: WidgetCore,
    data: S,
    draw: RefCell<Box<DrawFn<S>>>,
    /// The context and framebuffer the draw closure renders into; created by the first paint
    /// with an `SDL2` renderer.
    state: RefCell<State>,
    /// How long the last frame took.
    frame_time: Cell<Option<FrameTime>>,
    on_event: Option<Box<EventFn<S>>>,
    /// The event classes the application chose, before the timer class continuous mode adds.
    events: EventMask,
    continuous: bool,
}

impl<S> fmt::Debug for GlCanvas<S> {
    /// Formats the canvas's shared state; the closures and the context cannot be printed.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GlCanvas")
            .field("core", &self.core)
            .field("continuous", &self.continuous)
            .field("has_event_closure", &self.on_event.is_some())
            .field("frame_time", &self.frame_time.get())
            .finish_non_exhaustive()
    }
}

impl<S> Widget for GlCanvas<S> {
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

    /// Runs the draw closure in the canvas's OpenGL context and copies the picture into the
    /// widget, or draws the labelled placeholder when the painter has no `SDL2` renderer or there
    /// is no OpenGL.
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

impl GlCanvas<()> {
    /// Creates a canvas with no data, drawn by `draw`.
    ///
    /// # Arguments
    ///
    /// * `origin` - The upper left-hand corner, relative to the parent.
    /// * `size` - The width and height in logical pixels.
    /// * `draw` - Renders the canvas with OpenGL: the frame (the framebuffer, bound, and the means
    ///   to load OpenGL functions) and the (empty) data.  It runs when the canvas is
    ///   invalidated, or on every frame in continuous mode.  An error it returns is logged, and
    ///   the frame shows what the framebuffer holds.
    ///
    /// # Returns
    ///
    /// The new `GlCanvas`.
    pub fn new(
        origin: Point,
        size: Size,
        draw: impl FnMut(&GlFrame<'_>, &()) -> Result<(), Box<dyn std::error::Error>> + 'static,
    ) -> Self {
        Self::with_data(origin, size, (), draw)
    }
}

impl<S> GlCanvas<S> {
    /// Creates a canvas that carries `data`, drawn by `draw`.
    ///
    /// # Arguments
    ///
    /// * `origin` - The upper left-hand corner, relative to the parent.
    /// * `size` - The width and height in logical pixels.
    /// * `data` - The data the closures share.
    /// * `draw` - Renders the canvas with OpenGL: the frame (the framebuffer, bound, and the means
    ///   to load OpenGL functions) and the data.  It runs when the canvas is invalidated, or on
    ///   every frame in continuous mode.  An error it returns is logged, and the frame shows what
    ///   the framebuffer holds.
    ///
    /// # Returns
    ///
    /// The new `GlCanvas`.
    pub fn with_data(
        origin: Point,
        size: Size,
        data: S,
        draw: impl FnMut(&GlFrame<'_>, &S) -> Result<(), Box<dyn std::error::Error>> + 'static,
    ) -> Self {
        let mut canvas = Self {
            core: WidgetCore::new(origin, size),
            data,
            draw: RefCell::new(Box::new(draw)),
            state: RefCell::new(State::Untried),
            frame_time: Cell::new(None),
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
    /// [`GlCanvas::with_event_mask`]), and makes it focusable, so it takes its place in the Tab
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
    /// [`GlCanvas::on_event`].  Continuous mode adds the timer class it needs.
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

    /// Returns how long the last frame took: rendering, and the copy through memory into the
    /// window.  Show it, or log it, to see what the fallback costs on the machine at hand.
    ///
    /// # Returns
    ///
    /// The times, or `None` before the first frame is rendered (and always where the canvas shows
    /// its placeholder).
    pub fn frame_time(&self) -> Option<FrameTime> {
        self.frame_time.get()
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

    /// Renders a frame in the canvas's OpenGL context, reads it back, and draws it over the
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
    /// `true` if the picture was drawn; `false` if there is no OpenGL here, so the placeholder is
    /// shown.
    fn render(&self, canvas: &mut Canvas<Window>, size: Size, scale: f32) -> bool {
        let mut state = self.state.borrow_mut();

        if matches!(*state, State::Untried) {
            *state = match Offscreen::new(canvas.window().subsystem()) {
                Ok(offscreen) => State::Ready(Box::new(offscreen)),
                Err(error) => {
                    log::warn!(
                        target: crate::LOG_TARGET,
                        "[gl_canvas::render] No OpenGL {}.{} context for the canvas, so it shows \
                         its placeholder: {error}",
                        GL_VERSION.0,
                        GL_VERSION.1
                    );
                    State::Failed
                }
            };
        }

        let State::Ready(offscreen) = &mut *state else {
            return false;
        };
        let physical = to_physical_size(size, scale);
        let (width, height) = (physical.w.max(1), physical.h.max(1));
        let started = Instant::now();
        let previous = Current::read();

        if let Err(error) = offscreen.begin(width, height) {
            previous.restore();
            log::warn!(
                target: crate::LOG_TARGET,
                "[gl_canvas::render] Could not render the canvas: {error}"
            );

            return false;
        }

        let frame = GlFrame {
            video: offscreen.window.0.subsystem(),
            framebuffer: offscreen.framebuffer,
            size,
            pixel_size: (width, height),
            scale,
        };

        // `paint` is not re-entered, so the closure is free; if it somehow is not, the frame
        // shows what the framebuffer holds.
        if let Ok(mut draw) = self.draw.try_borrow_mut()
            && let Err(error) = draw(&frame, &self.data)
        {
            log::warn!(
                target: crate::LOG_TARGET,
                "[gl_canvas::render] The draw closure failed: {error}"
            );
        }

        offscreen.finish();

        let rendered = Instant::now();

        offscreen.read_back();
        previous.restore();

        let shown = show(canvas, &offscreen.pixels, width, height);

        self.frame_time.set(Some(FrameTime {
            render: rendered - started,
            copy: rendered.elapsed(),
        }));

        shown
    }
}

/// Uploads a picture read back from OpenGL into a texture of the renderer, and draws it over the
/// renderer's whole target, turned the right way up and without blending.  The texture is freed
/// right after, so none outlives the renderer.
///
/// # Arguments
///
/// * `canvas` - The renderer, targeting the widget's texture.
/// * `pixels` - RGBA pixels, eight bits a channel, bottom row first.
/// * `width`, `height` - The picture's size in pixels.
///
/// # Returns
///
/// `true` if the picture was drawn.
fn show(canvas: &mut Canvas<Window>, pixels: &[u8], width: u32, height: u32) -> bool {
    let mut texture = match crate::ledger::track(canvas.create_texture_static(
        PixelFormatEnum::RGBA32,
        width,
        height,
    )) {
        Ok(texture) => texture,
        Err(error) => {
            log::warn!(
                target: crate::LOG_TARGET,
                "[gl_canvas::show] Could not create the texture to upload into: {error}"
            );

            return false;
        }
    };
    let mut shown = false;

    match texture.update(None, pixels, (width * 4) as usize) {
        Ok(()) => {
            texture.set_blend_mode(BlendMode::None);

            keep_state(canvas, |canvas| {
                canvas.set_clip_rect(None);
                canvas.set_viewport(None);

                // OpenGL's rows start at the bottom: flip the picture as it is drawn.
                shown = canvas.set_scale(1.0, 1.0).is_ok()
                    && canvas
                        .copy_ex(&texture, None, None, 0.0, None, false, true)
                        .is_ok();
            });
        }
        Err(error) => log::warn!(
            target: crate::LOG_TARGET,
            "[gl_canvas::show] Could not upload the picture: {error}"
        ),
    }

    // SAFETY: the texture was created by this renderer a moment ago, which is still alive, and
    // nothing else has freed it.
    unsafe { crate::ledger::destroy(texture) };
    shown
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
    use std::rc::Rc;

    /// A canvas whose draw closure counts its runs.
    fn counting() -> (GlCanvas, Rc<Cell<u32>>) {
        let runs = Rc::new(Cell::new(0));
        let seen = Rc::clone(&runs);
        let canvas = GlCanvas::new(point(0, 0), size(100, 40), move |_, _| {
            seen.set(seen.get() + 1);
            Ok(())
        });

        (canvas, runs)
    }

    /// A canvas at `x` that counts the letter keys pressed while it has the focus, and lets
    /// the others (Tab) go on.
    fn keyed(x: i32) -> GlCanvas<u32> {
        GlCanvas::with_data(point(x, 0), size(40, 40), 0, |_, _| Ok(())).on_event(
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
    fn without_a_renderer_it_draws_a_labelled_placeholder() {
        let (canvas, runs) = counting();
        let mut p = RecordingPainter::default();

        canvas.paint(&mut p);

        assert_eq!(runs.get(), 0, "the draw closure needs OpenGL");
        assert_eq!(canvas.frame_time(), None, "no frame was rendered");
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
    fn a_frame_time_adds_its_two_parts() {
        let time = FrameTime {
            render: Duration::from_micros(300),
            copy: Duration::from_micros(900),
        };

        assert_eq!(time.total(), Duration::from_micros(1200));
        assert_eq!(FrameTime::default().total(), Duration::ZERO);
    }

    /// The user closing window `id`.
    fn close(id: u32) -> SdlEvent {
        SdlEvent::Window {
            timestamp: 7,
            window_id: id,
            win_event: WindowEvent::Close,
        }
    }

    #[test]
    fn with_a_hidden_window_open_closing_the_window_quits() {
        let mut events = vec![close(3)];

        add_quit(&mut events, 3, 1);

        assert!(matches!(
            events.as_slice(),
            [_, SdlEvent::Quit { timestamp: 7 }]
        ));
    }

    #[test]
    fn a_quit_is_added_only_when_sdl2_sent_none() {
        let mut events = vec![close(3), SdlEvent::Quit { timestamp: 8 }];

        add_quit(&mut events, 3, 1);
        assert_eq!(events.len(), 2, "SDL2's own Quit is enough");

        let mut events = vec![close(3)];

        add_quit(&mut events, 3, 0);
        assert_eq!(events.len(), 1, "no hidden window: SDL2 sends Quit itself");

        let mut events = vec![close(4)];

        add_quit(&mut events, 3, 1);
        assert_eq!(events.len(), 1, "another window closed");
    }

    #[test]
    fn the_context_asked_for_is_opengl_3_2() {
        assert_eq!(GL_VERSION, (3, 2));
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
            cache.get_as::<GlCanvas<u32>>(first).map(|c| *c.data()),
            Some(0)
        );
        assert_eq!(
            cache.get_as::<GlCanvas<u32>>(second).map(|c| *c.data()),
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

        if let Some(canvas) = engine.widgets().get_as_mut::<GlCanvas>(id) {
            canvas.set_continuous(false);
        }
        engine.advance(start + Duration::from_millis(64), &mut ());
        engine.advance(start + Duration::from_millis(80), &mut ());
        assert!(!engine.widgets().animation_requested());
    }

    #[test]
    fn changing_the_data_invalidates_the_canvas() {
        let mut canvas = GlCanvas::with_data(point(0, 0), size(10, 10), 1u8, |_, _| Ok(()));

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
