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

//! # SDL Canvas
//!
//! A `Widget` that hands a closure the `SDL2` renderer, so existing `SDL2` drawing code, and
//! libraries that draw with the `SDL2` renderer, work inside a Pushrod window.
//!
//! The closure receives the `sdl2` [`Canvas`] with the `Widget`'s own texture as its target,
//! the `Widget`'s size in logical pixels, and the window's scale factor.  The texture is the size
//! times the scale factor in physical pixels, and the closure draws in physical pixels from its
//! top left-hand corner; nothing it draws leaves the texture.  The texture is cleared to white
//! before the closure runs, and the renderer's draw color, blend mode, scale, viewport, and clip
//! are put back afterward, so the closure can change them freely.
//!
//! Redraw is on demand by default: the closure runs only when the `Widget` is invalidated.  In
//! continuous mode ([`SdlCanvas::continuous`]) it runs on every frame, at the display rate, and
//! the texture is not reused between frames.
//!
//! An optional event closure receives pointer, keyboard, text, and focus events like any
//! `Widget`'s, and gives the canvas a place in the Tab order.
//!
//! On a backend with no `SDL2` renderer (the headless backend used in tests, or a painter that
//! can't offer it) the `Widget` draws a labelled placeholder instead: a white box with a black
//! border and its name, or "SDL canvas", in the middle.

use pushrod::cache::CacheHint;
use pushrod::color::Color;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{Point, Rect, Size};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::widget::{Behavior, Widget, WidgetCore};
use sdl2::render::Canvas;
use sdl2::video::Window;
use std::fmt;

/// The closure that draws the canvas: the renderer, the `Widget`'s logical size, the scale
/// factor, and the data.
type DrawFn<S> = dyn Fn(&mut Canvas<Window>, Size, f32, &S);

/// The closure that receives events: the data, the event, and the event context.
pub(crate) type EventFn<S> = dyn FnMut(&mut S, &Event, &mut EventCtx) -> Propagation;

/// The label the placeholder shows for a canvas with no name.
const PLACEHOLDER_LABEL: &str = "SDL canvas";

/// Returns the event classes a canvas with an event closure receives unless
/// [`SdlCanvas::with_event_mask`] says otherwise: pointer, scroll, keyboard, text, and focus input.
///
/// # Returns
///
/// The default `EventMask`.
pub(crate) fn default_events() -> EventMask {
    EventMask::POINTER_BUTTONS
        | EventMask::POINTER_MOTION
        | EventMask::HOVER
        | EventMask::SCROLL
        | EventMask::KEYBOARD
        | EventMask::TEXT
        | EventMask::FOCUS
}

/// A `Widget` drawn with the `SDL2` renderer by an application closure.
///
/// `S` is the data the closures share: the draw closure reads it, and the event closure may
/// change it.  [`SdlCanvas::new`] creates a canvas with no data (`S` is `()`);
/// [`SdlCanvas::with_data`] attaches some.
///
/// The canvas always keeps a texture of its own ([`CacheHint::Own`]).
///
/// # Examples
///
/// ```rust
/// use pushrod::geometry::{point, size};
/// use pushrod_sdl2::sdl2::pixels::Color;
/// use pushrod_sdl2::sdl2::rect::Rect;
/// use pushrod_sdl2::sdl_canvas::SdlCanvas;
///
/// // A black square in the middle, drawn with plain SDL2 calls.
/// let canvas = SdlCanvas::new(point(10, 10), size(120, 80), |canvas, size, scale, _| {
///     let (w, h) = ((size.w as f32 * scale) as i32, (size.h as f32 * scale) as i32);
///
///     canvas.set_draw_color(Color::RGB(0, 0, 0));
///     let _ = canvas.fill_rect(Rect::new(w / 2 - 10, h / 2 - 10, 20, 20));
/// });
/// ```
pub struct SdlCanvas<S: 'static = ()> {
    core: WidgetCore,
    data: S,
    draw: Box<DrawFn<S>>,
    on_event: Option<Box<EventFn<S>>>,
    /// The event classes the application chose, before the timer class continuous mode adds.
    events: EventMask,
    continuous: bool,
}

impl<S> fmt::Debug for SdlCanvas<S> {
    /// Formats the canvas's shared state; the closures cannot be printed.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SdlCanvas")
            .field("core", &self.core)
            .field("continuous", &self.continuous)
            .field("has_event_closure", &self.on_event.is_some())
            .finish_non_exhaustive()
    }
}

impl<S> Widget for SdlCanvas<S> {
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

    /// Clears the texture to white and runs the draw closure with the `SDL2` renderer, or draws
    /// the labelled placeholder when the painter has no `SDL2` renderer.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the widget.
    fn paint(&self, p: &mut dyn Painter) {
        let size = self.get_size();
        let scale = p.scale_factor();

        p.fill(Color::WHITE);

        match p
            .native_target()
            .and_then(|target| target.downcast_mut::<Canvas<Window>>())
        {
            Some(canvas) => keep_state(canvas, |canvas| {
                (self.draw)(canvas, size, scale, &self.data);
            }),
            None => paint_placeholder(p, size, self.name().unwrap_or(PLACEHOLDER_LABEL)),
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

impl SdlCanvas<()> {
    /// Creates a canvas with no data, drawn by `draw`.
    ///
    /// # Arguments
    ///
    /// * `origin` - The upper left-hand corner, relative to the parent.
    /// * `size` - The width and height in logical pixels.
    /// * `draw` - Draws the canvas: the renderer (targeting the canvas's texture), the logical
    ///   size, the scale factor, and the (empty) data.  It runs when the canvas is invalidated,
    ///   or on every frame in continuous mode.
    ///
    /// # Returns
    ///
    /// The new `SdlCanvas`.
    pub fn new(
        origin: Point,
        size: Size,
        draw: impl Fn(&mut Canvas<Window>, Size, f32, &()) + 'static,
    ) -> Self {
        Self::with_data(origin, size, (), draw)
    }
}

impl<S> SdlCanvas<S> {
    /// Creates a canvas that carries `data`, drawn by `draw`.
    ///
    /// # Arguments
    ///
    /// * `origin` - The upper left-hand corner, relative to the parent.
    /// * `size` - The width and height in logical pixels.
    /// * `data` - The data the closures share.
    /// * `draw` - Draws the canvas: the renderer (targeting the canvas's texture), the logical
    ///   size, the scale factor, and the data.  It runs when the canvas is invalidated, or on
    ///   every frame in continuous mode.
    ///
    /// # Returns
    ///
    /// The new `SdlCanvas`.
    pub fn with_data(
        origin: Point,
        size: Size,
        data: S,
        draw: impl Fn(&mut Canvas<Window>, Size, f32, &S) + 'static,
    ) -> Self {
        let mut canvas = Self {
            core: WidgetCore::new(origin, size),
            data,
            draw: Box::new(draw),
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
    /// [`SdlCanvas::with_event_mask`]), and makes it focusable, so it takes its place in the Tab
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
    /// [`SdlCanvas::on_event`].  Continuous mode adds the timer class it needs.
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
}

/// Runs `draw` on the renderer, then puts back the draw color, blend mode, scale, viewport, and
/// clip it found, which the `Painter` relies on.
///
/// # Arguments
///
/// * `canvas` - The renderer, targeting the widget's texture.
/// * `draw` - The drawing.
pub(crate) fn keep_state(canvas: &mut Canvas<Window>, draw: impl FnOnce(&mut Canvas<Window>)) {
    let color = canvas.draw_color();
    let blend = canvas.blend_mode();
    let (scale_x, scale_y) = canvas.scale();
    let viewport = canvas.viewport();
    let clip = canvas.clip_rect();

    draw(canvas);

    canvas.set_draw_color(color);
    canvas.set_blend_mode(blend);

    if let Err(error) = canvas.set_scale(scale_x, scale_y) {
        log::warn!(
            target: crate::LOG_TARGET,
            "[sdl_canvas::keep_state] Could not restore the renderer's scale: {error}"
        );
    }

    canvas.set_viewport(viewport);
    canvas.set_clip_rect(clip);
}

/// Draws the placeholder shown where there is no `SDL2` renderer: a white box with a one-pixel
/// black border and `label` in the middle.
///
/// # Arguments
///
/// * `p` - The painter, targeting the widget.
/// * `size` - The widget's size.
/// * `label` - The text in the middle.
pub(crate) fn paint_placeholder(p: &mut dyn Painter, size: Size, label: &str) {
    let style = TextStyle::new(Default::default(), Color::BLACK, TextJustify::Center);
    let inside = Rect::new(4, 0, size.w.saturating_sub(8), size.h);

    paint::text(p, inside, &style, Color::BLACK, label, Truncate::End);
    paint::border(p, size, Color::BLACK, 1);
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
    fn counting() -> (SdlCanvas, Rc<Cell<u32>>) {
        let runs = Rc::new(Cell::new(0));
        let seen = Rc::clone(&runs);
        let canvas = SdlCanvas::new(point(0, 0), size(100, 40), move |_, _, _, _| {
            seen.set(seen.get() + 1);
        });

        (canvas, runs)
    }

    /// A canvas at `x` that counts the letter keys pressed while it has the focus, and lets
    /// the others (Tab) go on.
    fn keyed(x: i32) -> SdlCanvas<u32> {
        SdlCanvas::with_data(point(x, 0), size(40, 40), 0, |_, _, _, _| {}).on_event(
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

        assert_eq!(runs.get(), 0, "the draw closure needs the SDL2 renderer");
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

        canvas.set_name(Some("Scope"));
        canvas.paint(&mut p);

        assert!(
            p.calls
                .iter()
                .any(|c| matches!(c, PaintCall::Text(_, msg, _) if msg == "Scope"))
        );
    }

    #[test]
    fn it_keeps_a_texture_of_its_own() {
        let (canvas, _) = counting();

        assert_eq!(canvas.cache_hint(), CacheHint::Own);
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
            cache.get_as::<SdlCanvas<u32>>(first).map(|c| *c.data()),
            Some(0)
        );
        assert_eq!(
            cache.get_as::<SdlCanvas<u32>>(second).map(|c| *c.data()),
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

        if let Some(canvas) = engine.widgets().get_as_mut::<SdlCanvas>(id) {
            canvas.set_continuous(false);
        }
        engine.advance(start + Duration::from_millis(64), &mut ());
        engine.advance(start + Duration::from_millis(80), &mut ());
        assert!(!engine.widgets().animation_requested());
    }

    #[test]
    fn changing_the_data_invalidates_the_canvas() {
        let mut canvas = SdlCanvas::with_data(point(0, 0), size(10, 10), 1u8, |_, _, _, _| {});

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
