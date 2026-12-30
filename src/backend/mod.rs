// Backend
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

//! # Backends
//!
//! A backend is everything between Pushrod and a screen: the window, input, per-widget textures,
//! the clock, the clipboard, and opening URLs.  The core never names a windowing library; it
//! talks to a [`Backend`], and a backend hands it a [`Painter`] to draw
//! each `Widget`.
//!
//! * [`headless`] - [`HeadlessBackend`](headless::HeadlessBackend) and
//!   [`RecordingPainter`](headless::RecordingPainter), in this crate: no window, records paint
//!   calls, for tests.
//! * `pushrod-sdl2` and `pushrod-sdl3` - the `SDL2` and `SDL3` backends, each in its own crate.
//!
//! [`scale`] and [`preferences::system`](crate::preferences::system) are parts that every
//! windowing backend needs and that depend on no windowing library.
//!
//! An application picks a backend by starting the loop with it, for example
//! `pushrod_sdl2::run(engine, WindowSettings::new("App", size(400, 300)), state)`.  With `SDL3` the
//! call is the same, from `pushrod_sdl3`.

pub mod headless;
mod mesh;
pub mod raster;
pub mod scale;

use crate::accessibility::AccessUpdate;
use crate::action::ActionId;
use crate::color::Color;
use crate::desktop::Tray;
use crate::desktop::notify::{Notification, NotificationId};
use crate::error::Error;
use crate::event::{EngineEvent, EventMask};
use crate::file_dialog::FileDialog;
use crate::font::FontRegistry;
use crate::geometry::{Rect, Size};
use crate::image::Image;
use crate::input::{InputEvent, TextInputPurpose};
use crate::paint::{CachePolicy, Painter};
use crate::pointer::PointerRequest;
use crate::state::WindowPlacement;
use crate::widget::WidgetId;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A function another thread calls to wake a waiting backend; see [`Backend::waker`].
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// The services a windowing system provides to the engine.
///
/// A backend owns the window and one texture per `Widget`.  The engine asks it to paint a
/// `Widget` only when that `Widget` is invalidated, then composes each frame by drawing the
/// cached textures.  Window creation happens when the backend is built (each backend has its own
/// settings); [`Backend::resize_window`] changes it afterward.
///
/// # GPU resets
///
/// A GPU can lose what a backend has drawn.  When only the contents of its render targets are
/// lost, the backend delivers [`InputEvent::RenderTargetsReset`] and keeps its textures.  When the
/// device itself is reset, the backend first forgets every GPU resource it holds (`Widget`
/// textures, frame textures, glyph atlas, images) *without destroying them*, since the device
/// already freed them, then delivers [`InputEvent::RenderDeviceReset`] and creates each resource
/// again when it is next needed.  For both, the engine repaints every `Widget` on the next frame
/// and emits [`EngineEvent::RenderReset`].
///
/// # Growing the trait (1.x compatibility)
///
/// From Pushrod 1.0, a 1.x release adds a method to `Backend` only **with a default
/// implementation**, so a backend written for 1.0 (and an application that uses it) keeps
/// compiling and behaving the same.  The default does nothing, or the closest safe equivalent
/// (`None`, an empty list, an error for a feature the backend lacks), so the engine keeps working
/// without the new feature.  Removing a method, adding a required one, or changing a signature
/// waits for 2.0.  The required methods today are `cache_policy`, `window_size`,
/// `resize_window`, `set_event_mask`, `set_text_input`, `poll_events`, `waker`, `paint_widget`,
/// `measure`, `begin_frame`, `draw_widget`, `present`, `take_notices`, `clipboard_text`,
/// `has_clipboard_text`, `set_clipboard_text`, and `open_url`; `tests/backend_required_only.rs`
/// implements exactly those, so a required method added by mistake fails the build.
///
/// No windowing library's types appear in this trait, the core, or `pushrod-widgets`: a backend
/// such as `pushrod-sdl2` or `pushrod-sdl3` converts its own types at the edge.
pub trait Backend {
    /// Publishes accessibility changes to the platform's assistive technology.
    ///
    /// The `Engine` calls it once per frame, only while assistive technology is active, and only
    /// when something changed.  The default ignores the update; a backend with a platform
    /// adapter converts it (see `AccessUpdate::to_accesskit`, with the `accesskit` feature) and
    /// reports the adapter's requests as [`InputEvent::AccessibilityActivated`] and
    /// [`InputEvent::AccessAction`].
    ///
    /// # Arguments
    ///
    /// * `update` - The nodes that changed.
    fn publish_accessibility(&mut self, update: &AccessUpdate) {
        let _ = update;
    }

    /// Returns how this backend caches painted `Widget`s.
    ///
    /// # Returns
    ///
    /// The backend's [`CachePolicy`].
    fn cache_policy(&self) -> CachePolicy;

    /// Returns the size of the window.
    ///
    /// # Returns
    ///
    /// The window's size in logical pixels.
    fn window_size(&self) -> Size;

    /// Resizes the window.
    ///
    /// # Arguments
    ///
    /// * `size` - The new size in logical pixels.
    fn resize_window(&mut self, size: Size);

    /// Returns how many physical pixels the window has per logical pixel.
    ///
    /// A backend that supports high-DPI displays sizes each `Widget`'s texture at physical
    /// resolution (see [`to_physical_size`](crate::geometry::to_physical_size)), draws with a
    /// [`Painter`] whose [`scale_factor`](Painter::scale_factor) matches, and reports a change
    /// (the window moved to another display) with [`InputEvent::ScaleChanged`].
    ///
    /// # Returns
    ///
    /// The scale factor; `1.0` by default.
    fn scale_factor(&self) -> f32 {
        1.0
    }

    /// Sets the smallest size the user can resize the window to.  The engine calls it with the
    /// root layout's minimum size whenever that changes.  A backend without resizable windows
    /// ignores it (the default).
    ///
    /// # Arguments
    ///
    /// * `size` - The minimum size in logical pixels.
    fn set_minimum_window_size(&mut self, size: Size) {
        let _ = size;
    }

    /// Returns where the window is and how it is shown, for the remembered window state (see the
    /// [`state`](crate::state) module).  A backend that cannot tell returns `None` (the default),
    /// and the window's placement is not saved.
    ///
    /// # Returns
    ///
    /// The window's position, size, maximized state and display, or `None`.
    fn window_placement(&self) -> Option<WindowPlacement> {
        None
    }

    /// Returns the bounds of each display, the main display first, in the desktop's logical
    /// coordinates.  The engine moves a restored window onto one of them (see
    /// [`fit_window`](crate::state::fit_window)).
    ///
    /// # Returns
    ///
    /// The displays; empty (the default) if the backend cannot tell.
    fn displays(&self) -> Vec<Rect> {
        Vec::new()
    }

    /// Moves, resizes, and maximizes (or restores) the window as remembered.  The engine has
    /// already fitted the placement to the displays and the minimum size.  The default only
    /// resizes the window.
    ///
    /// # Arguments
    ///
    /// * `placement` - Where the window goes.
    fn place_window(&mut self, placement: &WindowPlacement) {
        self.resize_window(placement.size);
    }

    /// Changes the window's title, as the title bar shows it.  The engine calls it when the
    /// application sets a new title ([`Engine::set_window_title`](crate::engine::Engine::set_window_title)).
    /// A backend without a title bar ignores it (the default).
    ///
    /// # Arguments
    ///
    /// * `title` - The new title.
    fn set_title(&mut self, title: &str) {
        let _ = title;
    }

    /// Brings the window in front of the others and gives it the keyboard focus.  An application
    /// with several windows calls it to keep a dialog above its parent (see the
    /// [`window`](crate::window) module).  The default does nothing, for a backend with one window.
    fn raise_window(&mut self) {}

    /// Shows a pointer: Pushrod's artwork, a platform cursor, a custom image, or none.  The
    /// engine calls it when the shape, the visibility, the [`PointerStyle`](crate::pointer::PointerStyle),
    /// or the scale factor changes; see the [`pointer`](crate::pointer) module.  A backend without
    /// a pointer ignores it (the default).
    ///
    /// # Arguments
    ///
    /// * `pointer` - What to show.
    fn set_pointer(&mut self, pointer: &PointerRequest) {
        let _ = pointer;
    }

    /// Returns the scale factor Pushrod's pointer artwork should be drawn at.
    ///
    /// Most platforms size a color cursor in physical pixels, so this is the window's
    /// [`scale_factor`](Backend::scale_factor) (the default).  A platform that sizes it in
    /// logical points returns `1.0`.
    ///
    /// # Returns
    ///
    /// Physical pixels per logical pixel for the pointer.
    fn pointer_scale(&self) -> f32 {
        self.scale_factor()
    }

    /// Tells the backend which input classes the application wants, so it can stop delivering the
    /// rest.  A backend may ignore this; the engine filters as well.
    ///
    /// # Arguments
    ///
    /// * `mask` - The run loop's event mask.
    fn set_event_mask(&mut self, mask: EventMask);

    /// Starts or stops text input to match the focused `Widget`, and says what kind of text it
    /// takes.  The engine calls it again when only the purpose changes (a password field that is
    /// revealed or hidden again).
    ///
    /// For a password purpose ([`TextInputPurpose::is_password`]) the backend turns the
    /// platform's input method off where it can, while still delivering the plain text of each
    /// key as [`InputEvent::Text`]; where it can't, it leaves the input method on.  See
    /// [`TextInputPurpose`] for what each backend does.
    ///
    /// # Arguments
    ///
    /// * `active` - `true` while a text editor has focus.
    /// * `purpose` - The kind of text the focused editor takes; [`TextInputPurpose::Text`] when
    ///   `active` is `false`.
    fn set_text_input(&mut self, active: bool, purpose: TextInputPurpose);

    /// Tells the backend where the text caret is, so the platform's input-method candidate window
    /// appears next to it.  The engine never calls it while a password field has focus.  The
    /// default ignores it.
    ///
    /// # Arguments
    ///
    /// * `rect` - The caret rectangle in window coordinates, in logical pixels.
    fn set_text_input_rect(&mut self, rect: Rect) {
        let _ = rect;
    }

    /// Turns the platform's secure event input on or off.  The engine turns it on while a hidden
    /// password field has the focus in the active window (and
    /// [`Engine::set_secure_input`](crate::engine::Engine::set_secure_input) is on), and off when
    /// the focus leaves, the password is revealed, the window deactivates, and the run loop ends.
    ///
    /// On macOS this is `EnableSecureEventInput` and `DisableSecureEventInput`, which keep other
    /// processes from reading the keystrokes and limit typing to Roman input sources.  Other
    /// platforms have no such switch; the default ignores the call.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to turn secure event input on.
    fn set_secure_input(&mut self, on: bool) {
        let _ = on;
    }

    /// Returns the user's locale, as the operating system reports it.  The engine asks once,
    /// when a run loop starts, and uses the answer unless the application chose a locale with
    /// [`Engine::set_locale`](crate::engine::Engine::set_locale).
    ///
    /// # Returns
    ///
    /// The user's preferred locale tag, such as `de-DE` or `fr_FR`; `None` by default, which
    /// leaves the locale as it is.
    fn system_locale(&self) -> Option<String> {
        None
    }

    /// Reads the operating system's display preferences (high contrast, reduced motion, text
    /// size, dark appearance), and starts watching them: each later change is delivered as
    /// [`InputEvent::PreferencesChanged`] by [`poll_events`](Backend::poll_events), waking a
    /// waiting run loop.  The engine calls it once, when a run loop starts, unless the application
    /// follows no preference ([`Engine::follow_preferences`](crate::engine::Engine::follow_preferences)).
    ///
    /// # Returns
    ///
    /// The preferences now, or `None` (the default) when the backend cannot read them; the
    /// engine then keeps its defaults.
    fn watch_system_preferences(&mut self) -> Option<crate::preferences::SystemPreferences> {
        None
    }

    /// Collects waiting input.
    ///
    /// # Arguments
    ///
    /// * `wait` - How long to block for the first event; `None` returns at once.
    ///
    /// # Returns
    ///
    /// The events that arrived, in order; empty if none did.
    fn poll_events(&mut self, wait: Option<Duration>) -> Vec<InputEvent>;

    /// Collects waiting input like [`Backend::poll_events`], and lets the caller react to
    /// window-resize events *while the user is still dragging the window edge*.
    ///
    /// Some platforms (macOS, Windows) run their own loop during an interactive resize, so
    /// `poll_events` does not return until the mouse is released and the window shows a stretched
    /// copy of the old frame.  A backend that can be called back during that drag does so through
    /// `live`, which receives the backend and the events to apply; the caller dispatches them and
    /// redraws.  The default has no such callback and behaves exactly like `poll_events`.
    ///
    /// # Arguments
    ///
    /// * `wait` - How long to block for the first event; `None` returns at once.
    /// * `live` - Called with the backend and the resize events that arrive mid-drag.
    ///
    /// # Returns
    ///
    /// The events that arrived, as for [`Backend::poll_events`].
    fn poll_events_live(
        &mut self,
        wait: Option<Duration>,
        live: &mut dyn FnMut(&mut dyn Backend, Vec<InputEvent>),
    ) -> Vec<InputEvent> {
        let _ = live;

        self.poll_events(wait)
    }

    /// Returns a function other threads call to end a [`Backend::poll_events`] wait early; the
    /// next poll then yields [`InputEvent::Wake`].
    ///
    /// # Returns
    ///
    /// The waker, or `None` if the backend cannot be woken (the loop then notices posted events
    /// within a frame).
    fn waker(&self) -> Option<Waker>;

    /// Returns the current time.
    ///
    /// # Returns
    ///
    /// The backend's clock reading.
    fn now(&self) -> Instant {
        Instant::now()
    }

    /// Paints one `Widget` into its own texture, creating or resizing the texture as needed.
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget` the texture belongs to.
    /// * `size` - The `Widget`'s size in logical pixels; never zero in either dimension.  A
    ///   high-DPI backend makes the texture [`to_physical_size`](crate::geometry::to_physical_size)
    ///   of it.
    /// * `paint` - Draws the `Widget`, given the backend's [`Painter`].
    fn paint_widget(&mut self, id: WidgetId, size: Size, paint: &mut dyn FnMut(&mut dyn Painter));

    /// Draws into a picture instead of the window and returns its pixels.
    ///
    /// [`Engine::render_to_image`](crate::engine::Engine::render_to_image) calls it with the size
    /// of the `Widget` to render.  The backend makes an offscreen surface of `size` times `scale`
    /// (see [`to_physical_size`](crate::geometry::to_physical_size)), clears it to transparent,
    /// calls `paint` with a [`Painter`] whose [`scale_factor`](Painter::scale_factor) is `scale`,
    /// and reads the pixels back as straight RGBA.  It must not touch the window or any `Widget`
    /// texture, so rendering works for a `Widget` that is hidden or outside the window.
    ///
    /// The default fails, for a backend that cannot render offscreen.
    ///
    /// # Arguments
    ///
    /// * `size` - The picture's size in logical pixels; never zero in either dimension.
    /// * `scale` - Physical pixels per logical pixel; a usable scale (finite and above zero).
    /// * `paint` - Draws the picture, given the backend's [`Painter`].
    ///
    /// # Returns
    ///
    /// The rendered [`Image`].
    ///
    /// # Errors
    ///
    /// Returns [`Error::Backend`] if the backend cannot render offscreen, or the error that made
    /// the surface or the read-back fail.
    fn render_to_image(
        &mut self,
        size: Size,
        scale: f32,
        paint: &mut dyn FnMut(&mut dyn Painter),
    ) -> Result<Image, Error> {
        let _ = (size, scale, paint);

        Err(Error::backend("this backend cannot render to an image"))
    }

    /// Destroys a `Widget`'s cached texture.
    /// [`WidgetCache::draw_loop`](crate::cache::WidgetCache::draw_loop) calls it once for each
    /// `Widget` removed from the tree, before the next frame is drawn (the ID is never used
    /// again); for a `Widget` that now paints into an ancestor's texture (see
    /// [`CacheHint`](crate::cache::CacheHint)); and for a texture freed to keep within the
    /// texture budget.  In the last two cases the `Widget` may be painted again later, and
    /// [`Backend::paint_widget`] then creates a new texture.  The default does nothing, for a
    /// backend that keeps no textures.
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget` whose texture to destroy.
    fn release_widget(&mut self, id: WidgetId) {
        let _ = id;
    }

    /// Returns how many GPU textures the backend holds now, for leak tests.
    ///
    /// A backend that frees its textures by hand adds up what each of its texture holders
    /// reports, so a test can run any number of frames, removals, resizes and GPU resets and
    /// check that the count comes back to where it started.  The default returns `None`, for a
    /// backend that does not count its textures.
    ///
    /// # Returns
    ///
    /// The number of live textures, or `None` if the backend does not count them.
    fn live_textures(&self) -> Option<usize> {
        None
    }

    /// Gives `measure` a [`Painter`] that only measures text: nothing is drawn.  Layout calls it
    /// to ask `Widget`s for their size hints.
    ///
    /// # Arguments
    ///
    /// * `measure` - Called once with a painter whose `text_width` and `line_height` are accurate.
    fn measure(&mut self, measure: &mut dyn FnMut(&mut dyn Painter));

    /// Starts a frame by clearing the window.
    ///
    /// # Arguments
    ///
    /// * `clear` - The color to clear to.
    fn begin_frame(&mut self, clear: Color);

    /// Starts a frame that redraws only part of the window, keeping the rest of the last frame
    /// presented: the dirty-rectangle redraw of
    /// [`WidgetCache::draw_loop`](crate::cache::WidgetCache::draw_loop).
    ///
    /// A backend that can do it keeps its last frame (such as in an offscreen target texture),
    /// clips every draw to `area` until [`Backend::present`], which shows the whole frame again,
    /// and clears `area` to `clear`.  The engine then copies, in drawing order, only the
    /// `Widget` textures that intersect `area`, so the pixels inside `area` come out as a full
    /// frame would draw them.  The clipping must happen on the GPU.
    ///
    /// It answers `false` when it has no last frame to keep (the first frame, after the window
    /// was resized, or after the GPU lost its textures); the engine then calls
    /// [`Backend::begin_frame`] and draws the whole frame.  The default answers `false`, for a
    /// backend that does not keep its frames.
    ///
    /// # Arguments
    ///
    /// * `clear` - The color to clear `area` to.
    /// * `area` - The part of the window to redraw, in logical window coordinates; never empty,
    ///   and inside the window.  A high-DPI backend converts it with
    ///   [`to_physical`](crate::geometry::to_physical).
    ///
    /// # Returns
    ///
    /// `true` if the frame was started and only `area` is redrawn; `false` if nothing was
    /// started.
    fn begin_partial_frame(&mut self, clear: Color, area: Rect) -> bool {
        let _ = (clear, area);

        false
    }

    /// Copies part of a `Widget`'s cached texture into the frame; nothing happens if it has none.
    ///
    /// The parts of a `Widget` outside its ancestors' bounds are cropped away, so `source` and
    /// `dest` are the same size and may be smaller than the `Widget`.
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget` to draw.
    /// * `source` - The part of the `Widget`'s texture to copy, relative to its upper left-hand
    ///   corner, in logical pixels.
    /// * `dest` - Where to draw it, in logical window coordinates.  A high-DPI backend converts
    ///   both with [`to_physical`](crate::geometry::to_physical).
    fn draw_widget(&mut self, id: WidgetId, source: Rect, dest: Rect);

    /// Darkens and softens everything drawn into the frame so far, before a modal dialog's
    /// layer is drawn on top (see [`ModalStyle`](crate::cache::ModalStyle)).  Called once per
    /// open dialog, so nested dialogs stack the effect.
    ///
    /// The work must stay on the GPU: blurring is done by scaling the frame down and back up
    /// with linear filtering, never by touching pixels on the CPU.  The default does nothing,
    /// for a backend that cannot compose effects.
    ///
    /// # Arguments
    ///
    /// * `shade` - A color blended over the whole frame; its alpha sets how much it darkens.
    /// * `blur` - How much to soften, in halvings of resolution; `0` keeps the frame sharp.
    fn draw_backdrop(&mut self, shade: Color, blur: u8) {
        let _ = (shade, blur);
    }

    /// Fills a rectangle of the frame with a color, blending it when the color is translucent.
    /// Used for the borders drawn around modal dialogs.  The default does nothing, for a backend
    /// that cannot draw outside `Widget` textures.
    ///
    /// # Arguments
    ///
    /// * `rect` - The area, in logical window coordinates.
    /// * `color` - The fill color.
    fn fill_frame_rect(&mut self, rect: Rect, color: Color) {
        let _ = (rect, color);
    }

    /// Finishes the frame and shows it.
    fn present(&mut self);

    /// Gives the backend the engine's font registry, so it can resolve each [`Font`](crate::font::Font) to its file
    /// or data.  The engine calls this when a run loop starts; a backend that draws no text
    /// ignores it.
    ///
    /// # Arguments
    ///
    /// * `fonts` - The registry shared with the engine.
    fn set_fonts(&mut self, fonts: FontRegistry) {
        let _ = fonts;
    }

    /// Returns the engine events the backend produced since the last call (fonts loaded, glyph
    /// atlas pages added).
    ///
    /// # Returns
    ///
    /// The events, in order.
    fn take_notices(&mut self) -> Vec<EngineEvent>;

    /// Reads the clipboard.
    ///
    /// The engine calls this only to answer a paste a `Widget` asked for, never in the
    /// background: on some platforms (macOS) a read the user did not ask for alerts them.
    ///
    /// # Returns
    ///
    /// The clipboard text, or `None` if it is empty or unavailable.
    fn clipboard_text(&mut self) -> Option<String>;

    /// Returns whether the clipboard holds text, for enabling a Paste command.
    ///
    /// An implementation should answer without reading the clipboard's contents where the
    /// platform allows it.  Not every platform does: the SDL2 backend reads the whole clipboard on
    /// X11 and macOS, so callers must not poll this, and should call it only when the user acts
    /// (for example, when a menu with Paste opens).
    ///
    /// # Returns
    ///
    /// `true` if the clipboard holds text.
    fn has_clipboard_text(&mut self) -> bool;

    /// Writes the clipboard.
    ///
    /// # Arguments
    ///
    /// * `text` - The text to store.
    fn set_clipboard_text(&mut self, text: &str);

    /// Reads a picture from the clipboard, as the bytes of an image file (PNG, BMP, or JPEG).
    ///
    /// Like [`Backend::clipboard_text`], the engine calls this only to answer a paste a `Widget`
    /// asked for, with [`EventCtx::request_image_paste`](crate::event::EventCtx::request_image_paste).
    /// The default is `None`, for a backend whose clipboard carries only text.
    ///
    /// # Returns
    ///
    /// The image file's bytes, or `None` if the clipboard holds no picture.
    fn clipboard_image(&mut self) -> Option<Vec<u8>> {
        None
    }

    /// Returns how many times [`Backend::set_clipboard_text`] has stored text.  Compare two
    /// answers to learn whether anything was copied in between, even text the clipboard already
    /// held, which reading the clipboard can't show.  The default is always `0`, for a backend
    /// that doesn't count.
    ///
    /// # Returns
    ///
    /// The number of writes since the backend was made.
    fn clipboard_writes(&self) -> u64 {
        0
    }

    /// Offers text as the primary selection, the second clipboard of X11 and Wayland that a
    /// middle click pastes.  The default does nothing, for platforms without one.
    ///
    /// # Arguments
    ///
    /// * `text` - The selected text to offer.
    fn set_primary_selection_text(&mut self, text: &str) {
        let _ = text;
    }

    /// Reads the primary selection.
    ///
    /// The engine calls this only to answer a middle click a `Widget` asked to paste, never in the
    /// background.  The default has no primary selection.
    ///
    /// # Returns
    ///
    /// The selected text, or `None` if there is none or the platform has no primary selection.
    fn primary_selection_text(&mut self) -> Option<String> {
        None
    }

    /// Returns whether Caps Lock is on right now.  The engine reads it on every pass, for
    /// [`EventCtx::caps_lock`](crate::event::EventCtx::caps_lock).
    ///
    /// A backend that answers here must also set
    /// [`Modifiers::CAPS_LOCK`](crate::input::Modifiers::CAPS_LOCK) on its key events to match,
    /// because each key event updates the state too.
    ///
    /// The default is `false`, for a backend that cannot tell.
    ///
    /// # Returns
    ///
    /// `true` while Caps Lock is on.
    fn caps_lock(&self) -> bool {
        false
    }

    /// Opens a URL in the system's default handler.
    ///
    /// # Arguments
    ///
    /// * `url` - The URL to open.
    ///
    /// # Returns
    ///
    /// `Ok` if the request was made.
    ///
    /// # Errors
    ///
    /// Returns the reason the request failed, such as no handler for the URL.
    fn open_url(&mut self, url: &str) -> Result<(), String>;

    /// Returns whether [`Backend::show_file_dialog`] can show the operating system's own Open and
    /// Save dialogs.  The engine asks once, when a run loop starts.
    ///
    /// The default is `false`: the application always gets Pushrod's own chooser.
    ///
    /// # Returns
    ///
    /// `true` if the system has them.
    fn has_native_file_dialog(&self) -> bool {
        false
    }

    /// Shows the operating system's Open or Save dialog, modal to this window, and waits until
    /// the user closes it.  The engine calls this only when the application chose
    /// [`FileChooserStyle::NativeWhereAvailable`](crate::file_dialog::FileChooserStyle::NativeWhereAvailable)
    /// and [`Backend::has_native_file_dialog`] is `true`.
    ///
    /// The default fails, for a backend without such dialogs.
    ///
    /// # Arguments
    ///
    /// * `dialog` - What the dialog shows.
    ///
    /// # Returns
    ///
    /// The chosen path, or `None` if the user cancelled.
    ///
    /// # Errors
    ///
    /// Returns the reason the dialog could not be shown; the engine logs it and opens Pushrod's
    /// own chooser instead.
    fn show_file_dialog(&mut self, dialog: &FileDialog) -> Result<Option<PathBuf>, String> {
        let _ = dialog;

        Err("this backend has no native file dialog".to_string())
    }

    /// Shows the tray icon in the system tray, or updates the one showing to the tray's current
    /// icon, tooltip, and menu.  The engine calls it when the application sets a tray
    /// ([`Engine::set_tray`](crate::engine::Engine::set_tray)) and after each change to it; see
    /// the [`tray`](crate::desktop::tray) module.
    ///
    /// The backend shows the image [`TrayIcon::image_for_scale`](crate::desktop::TrayIcon::image_for_scale)
    /// picks for its scale factor, and builds the menu from [`Tray::menu`](crate::desktop::Tray::menu).
    /// Choosing a menu item is delivered as [`InputEvent::TrayItemChosen`], and clicks on the icon,
    /// where the system reports them, as [`InputEvent::TrayClicked`] and
    /// [`InputEvent::TrayDoubleClicked`].
    ///
    /// The default shows nothing and answers `false`, for a backend without a tray.
    ///
    /// # Arguments
    ///
    /// * `tray` - The tray to show.
    ///
    /// # Returns
    ///
    /// `true` if the icon is showing; `false` if the backend or the desktop has no tray.
    fn show_tray(&mut self, tray: &Tray) -> bool {
        let _ = tray;

        false
    }

    /// Takes the tray icon out of the system tray.  The engine calls it when the application
    /// removes the tray ([`Engine::remove_tray`](crate::engine::Engine::remove_tray)).  The
    /// default does nothing, for a backend without a tray.
    fn remove_tray(&mut self) {}

    /// Hides or shows the window.  A hidden window's application keeps running, reached through
    /// its tray icon.  The engine calls it when the application asks
    /// ([`Engine::set_window_visible`](crate::engine::Engine::set_window_visible)).  The default
    /// does nothing, for a backend whose window can't be hidden.
    ///
    /// # Arguments
    ///
    /// * `visible` - `true` to show the window, `false` to hide it.
    fn set_window_visible(&mut self, visible: bool) {
        let _ = visible;
    }

    /// Returns whether [`Backend::send_notification`] can send the operating system's
    /// notifications.  The engine asks once, when a run loop starts.
    ///
    /// The default is `false`: every notification from
    /// [`Ui::notify`](crate::engine::Ui::notify) is shown as a toast.
    ///
    /// # Returns
    ///
    /// `true` if the backend sends them.
    fn has_system_notifications(&self) -> bool {
        false
    }

    /// Sends the operating system's notification, drawn by the system outside the window, with
    /// the application's icon unless the notification names one.  The engine calls this only
    /// when [`Backend::has_system_notifications`] is `true` and the notification's route (see
    /// the [`notify`](crate::desktop::notify) module) sends it to the system.
    ///
    /// When the user clicks it, or one of its buttons, the backend raises the window and
    /// delivers [`InputEvent::NotificationActivated`] with the same `id`.
    ///
    /// The default fails, for a backend without system notifications.
    ///
    /// # Arguments
    ///
    /// * `id` - The notification's ID, to report back when it is clicked.
    /// * `notification` - The title, body, and icon.  Its `actions` are already resolved into
    ///   `buttons`.
    /// * `buttons` - The buttons to offer, where the system shows them: each action's ID and
    ///   label, without the mnemonic underscore.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the system has the notification.
    ///
    /// # Errors
    ///
    /// Returns the reason it could not be sent; the engine logs it and shows a toast instead.
    fn send_notification(
        &mut self,
        id: NotificationId,
        notification: &Notification,
        buttons: &[(ActionId, String)],
    ) -> Result<(), String> {
        let _ = (id, notification, buttons);

        Err("this backend has no system notifications".to_string())
    }
}
