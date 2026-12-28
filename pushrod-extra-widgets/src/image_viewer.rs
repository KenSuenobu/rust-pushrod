// Image Viewer Widget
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

//! # Image viewer
//!
//! A picture in a scrolling view, with zoom and pan.
//!
//! ```text
//!   ┌──────────────────────────┐
//!   │                          │
//!   │        the picture       │
//!   │                          │
//!   ├──────────────────────────┤
//!   │ [ Fit            ▼ ] 100%│
//!   └──────────────────────────┘
//! ```
//!
//! [`ImageViewer`] shows one image file in a [`Container`], so scroll bars appear when the
//! zoomed picture is larger than the view.  A [`ZoomMode`] says how large the picture is drawn:
//! to **fit** inside the view, to **fill** it, at its **actual** size, or by a **factor**.  A
//! picture smaller than the view is centered in it.  With [`ImageViewer::zoom_bar`] a small bar
//! under the view holds a choice of zoom and the zoom in percent.
//!
//! Only the part of the picture that shows is drawn, and it is drawn in tiles of at most
//! [`TILE_SIZE`] pixels (of the picture) on a side, so one draw never asks for more than a
//! graphics card can hold, however large the picture or the zoom.
//!
//! # Mouse and keyboard
//!
//! | Input | What happens |
//! |---|---|
//! | Ctrl+wheel (Cmd+wheel) | zooms around the pointer |
//! | Wheel | pans up and down (Shift: left and right) |
//! | Drag | pans, with a hand pointer |
//! | Double-click | toggles between fit and 100%, around the pointer |
//! | `+` or `=`, and `-` | zoom in and out, around the middle of the view |
//! | Arrow keys | pan |
//! | The zoom bar's choice | picks fit, fill, or a zoom factor |
//!
//! # Events
//!
//! Whenever the zoom factor changes (the user, the application, or a resize while the zoom
//! fits), the viewer posts [`ZoomChanged`], whose callback is
//! [`ImageViewerCallbacks::on_zoom_change`].
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Fit
//!     Fit --> Factor: Ctrl+wheel, + or -, a factor in the bar (ZoomChanged)
//!     Fit --> Fill: Fill in the bar (ZoomChanged)
//!     Factor --> Fit: Fit in the bar, double-click at 100% (ZoomChanged)
//!     Fit --> Factor: double-click, 100% (ZoomChanged)
//!     Fill --> Factor: Ctrl+wheel, + or - (ZoomChanged)
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::image_viewer::{ImageViewer, ImageViewerCallbacks, ZoomMode};
//!
//! let mut engine: Engine<f32> = Engine::new(size(480, 360), 30);
//! let viewer = engine.add_widget(
//!     ImageViewer::new("assets/photo.png")
//!         .size(420, 300)
//!         .zoom_mode(ZoomMode::Fit)
//!         .zoom_bar(true),
//! );
//!
//! engine.on_zoom_change(viewer, |zoom, _ui, _id, factor| *zoom = factor);
//! ```

use std::cell::Cell;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventPhase, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::pointer::PointerShape;
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_float, expect_text, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use pushrod_widgets::choice_button::{CHOICE_HEIGHT, ChoiceButton};
use pushrod_widgets::container::{Container, ScrollBars};

/// The size of a viewer made by [`ImageViewer::new`].
const DEFAULT_SIZE: Size = Size { w: 400, h: 300 };

/// The smallest zoom factor.
const MIN_ZOOM: f32 = 0.05;

/// The smallest factor [`ZoomMode::Fit`] and [`ZoomMode::Fill`] work out, so that even a very
/// large picture fits.
const MIN_FIT: f32 = 0.001;

/// The largest zoom factor.
const MAX_ZOOM: f32 = 16.0;

/// The factor one wheel step, or one press of `+` or `-`, zooms by.
const ZOOM_STEP: f32 = 1.25;

/// How far one wheel step pans, in pixels.
const WHEEL_STEP: i32 = 60;

/// How far an arrow key pans, in pixels.
const PAN_STEP: i32 = 40;

/// The width of the border, in pixels.
const BORDER: u32 = 1;

/// The width of the zoom bar's choice, in pixels.
const CHOICE_WIDTH: u32 = 100;

/// The height of the zoom bar: a line above the choice, and the choice.
const BAR_HEIGHT: u32 = CHOICE_HEIGHT + 1;

/// The size of the percentage's text.
const TEXT_SIZE: u16 = 12;

/// The color of the percentage's text.
const MID: Color = Color::RGBA(150, 150, 150, 255);

/// The name of the part that scrolls.
const CONTAINER_PART: &str = "container";

/// The name of the zoom bar's choice.
const CHOICE_PART: &str = "zoom";

/// The most pixels of a picture one tile draws along a side.  A picture larger than this is
/// drawn in several tiles, so no single draw is larger than a graphics card's texture limit.
pub const TILE_SIZE: u32 = 2048;

/// The labels of the zoom bar's choice, and the mode each stands for.
const CHOICES: [(&str, ZoomMode); 7] = [
    ("Fit", ZoomMode::Fit),
    ("Fill", ZoomMode::Fill),
    ("25%", ZoomMode::Factor(0.25)),
    ("50%", ZoomMode::Factor(0.5)),
    ("100%", ZoomMode::Actual),
    ("200%", ZoomMode::Factor(2.0)),
    ("400%", ZoomMode::Factor(4.0)),
];

/// The widget's own properties, in the order a form sets them.
pub(crate) const PROPERTY_NAMES: [&str; 4] = ["image", "zoom_mode", "zoom", "zoom_bar"];

/// The events an image viewer emits, for the registry.
pub(crate) const IMAGE_VIEWER_EVENTS: &[EventInfo] = &[EventInfo::new(
    "ZoomChanged",
    "The zoom factor changed.",
    EventKind::Custom,
    &[
        PayloadField::new("id", "WidgetId"),
        PayloadField::new("factor", "f32"),
    ],
)
.default_event()
.with_callback("on_zoom_change")];

/// How large a picture is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ZoomMode {
    /// The whole picture, as large as the view allows; the aspect ratio is kept.
    #[default]
    Fit,
    /// The picture as small as will cover the view; the aspect ratio is kept, so the picture
    /// scrolls along one side.
    Fill,
    /// One picture pixel to one screen pixel: the same as a [`Factor`](ZoomMode::Factor) of 1.
    Actual,
    /// The picture's size times this factor.  The viewer keeps it between 0.05 and 16.
    Factor(f32),
}

impl ZoomMode {
    /// Returns the mode with a name: `fit`, `fill`, or `actual`.
    ///
    /// # Arguments
    ///
    /// * `name` - The name, in lower case.
    ///
    /// # Returns
    ///
    /// The mode, or `None` for another name.  (A factor has no name: use [`ZoomMode::Factor`].)
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "fit" => Some(Self::Fit),
            "fill" => Some(Self::Fill),
            "actual" => Some(Self::Actual),
            _ => None,
        }
    }

    /// Returns the factor this mode draws a picture at.
    ///
    /// # Arguments
    ///
    /// * `image` - The picture's size in its own pixels.
    /// * `area` - The size of the view the picture is drawn in.
    ///
    /// # Returns
    ///
    /// The factor.  A chosen factor is kept between 0.05 and 16; fitting and filling may go
    /// lower, so that a very large picture fits.
    pub fn factor(self, image: Size, area: Size) -> f32 {
        let (iw, ih) = (image.w.max(1) as f32, image.h.max(1) as f32);
        let (aw, ah) = (area.w as f32, area.h as f32);

        // A picture is always fitted or filled, however large; a chosen factor is kept in range.
        match self {
            Self::Fit => (aw / iw).min(ah / ih).clamp(MIN_FIT, MAX_ZOOM),
            Self::Fill => (aw / iw).max(ah / ih).clamp(MIN_FIT, MAX_ZOOM),
            Self::Actual => 1.0,
            Self::Factor(factor) => clamp_zoom(factor),
        }
    }
}

/// Payload of the custom event posted when an image viewer's zoom factor changes.  Receive it
/// with [`ImageViewerCallbacks::on_zoom_change`], or with `Engine::on_custom::<ZoomChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoomChanged {
    /// The image viewer.
    pub id: WidgetId,
    /// The new zoom factor: 1 draws a picture pixel as a screen pixel.
    pub factor: f32,
}

/// Registers image viewer callbacks on an [`Engine`].
pub trait ImageViewerCallbacks<S> {
    /// Registers a callback that runs each time the viewer's zoom factor changes.
    ///
    /// # Arguments
    ///
    /// * `id` - The image viewer.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the viewer's ID, and
    ///   the new zoom factor.
    fn on_zoom_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, f32) + 'static;
}

impl<S: 'static> ImageViewerCallbacks<S> for Engine<S> {
    /// See [`ImageViewerCallbacks::on_zoom_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The image viewer.
    /// * `callback` - The callback.
    fn on_zoom_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, f32) + 'static,
    {
        self.on_custom::<ZoomChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.factor);
            }
        });
    }
}

/// A picture in a scrolling view, with zoom and pan.  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::image_viewer::{ImageViewer, ZoomMode};
///
/// let viewer = ImageViewer::new("assets/photo.png")
///     .size(420, 300)
///     .zoom_mode(ZoomMode::Actual)
///     .zoom_bar(true);
/// ```
#[derive(Debug)]
pub struct ImageViewer {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The `container` and `zoom` parts.
    parts: PartList,
    /// The picture: a file path or an image key.
    image: String,
    /// How large the picture is drawn.
    mode: ZoomMode,
    /// Whether the bar with the zoom choice and percentage shows.
    bar: bool,
    /// The picture's size, as the last paint found it; `None` before the first paint, and for a
    /// picture that cannot be loaded.
    seen: Cell<Option<Size>>,
    /// Whether a paint has looked at the picture since it was set.
    painted: Cell<bool>,
    /// The picture's size, as the parts were last arranged.
    image_size: Option<Size>,
    /// The factor the picture is drawn at, as the parts were last arranged.
    factor: f32,
    /// The size of the area the picture scrolls in, less the scroll bars' room.
    area: Size,
    /// The viewport's size: the area less any scroll bars shown.
    view: Size,
    /// The zoomed picture's size.
    scaled: Size,
    /// The point of the zoomed picture shown at the viewport's upper left-hand corner.
    offset: Point,
    /// The offset asked for since the parts were last arranged; the container clamps it.
    wanted: Option<Point>,
    /// `true` to show the middle of the picture the next time the parts are arranged.
    recenter: bool,
    /// The factor last reported with [`ZoomChanged`].
    reported: Option<f32>,
    /// Where the pointer last was over the viewport, in viewport coordinates.
    pointer: Option<Point>,
    /// Where the pointer was in the window at the last step of a pan; `Some` while panning.
    pan: Option<Point>,
    /// `true` while a button pressed outside the viewport (on a scroll bar) is held.
    bar_held: bool,
    /// The choice the user made since the parts were last arranged.
    chosen: bool,
}

impl ImageViewer {
    /// Creates a viewer 400 by 300 pixels at the upper left-hand corner of its parent, that
    /// fits the picture in its view and has no zoom bar.
    ///
    /// # Arguments
    ///
    /// * `image` - The picture: the path of an image file, or an `image_data` key.  It is loaded
    ///   when first drawn, not here; one that cannot be loaded is drawn as a crossed box.
    ///
    /// # Returns
    ///
    /// The viewer.
    pub fn new(image: impl Into<String>) -> Self {
        let mut core = WidgetCore::new(point(0, 0), DEFAULT_SIZE);

        core.set_event_mask(
            EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::SCROLL
                | EventMask::KEYBOARD
                | EventMask::FOCUS
                | EventMask::TIMER,
        );

        let mut viewer = Self {
            core,
            parts: PartList::new(),
            image: image.into(),
            mode: ZoomMode::Fit,
            bar: false,
            seen: Cell::new(None),
            painted: Cell::new(false),
            image_size: None,
            factor: 1.0,
            area: inner_size(DEFAULT_SIZE, 0),
            view: inner_size(DEFAULT_SIZE, 0),
            scaled: size(0, 0),
            offset: point(0, 0),
            wanted: None,
            recenter: false,
            reported: None,
            pointer: None,
            pan: None,
            bar_held: false,
            chosen: false,
        };

        viewer.set_behavior(Behavior::FOCUSABLE);
        viewer.set_color(Color::WHITE);
        viewer
    }

    /// Places the viewer.
    ///
    /// # Arguments
    ///
    /// * `x` - Its left edge, relative to its parent.
    /// * `y` - Its top edge, relative to its parent.
    ///
    /// # Returns
    ///
    /// The viewer, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sizes the viewer: its view, border, and zoom bar on screen, not the picture.
    ///
    /// # Arguments
    ///
    /// * `width` - The width in pixels.
    /// * `height` - The height in pixels.
    ///
    /// # Returns
    ///
    /// The viewer, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets how large the picture is drawn at first.
    ///
    /// # Arguments
    ///
    /// * `mode` - The zoom mode.
    ///
    /// # Returns
    ///
    /// The viewer, for chaining.
    #[must_use]
    pub fn zoom_mode(mut self, mode: ZoomMode) -> Self {
        self.mode = normalize(mode);
        self
    }

    /// Shows or hides the bar under the view: a choice of zoom, and the zoom in percent.
    ///
    /// # Arguments
    ///
    /// * `bar` - `true` to show it.
    ///
    /// # Returns
    ///
    /// The viewer, for chaining.
    #[must_use]
    pub fn zoom_bar(mut self, bar: bool) -> Self {
        self.bar = bar;
        self
    }

    /// Returns the picture.
    ///
    /// # Returns
    ///
    /// The path or key the viewer was given.
    pub fn image(&self) -> &str {
        &self.image
    }

    /// Shows another picture.  The view goes back to the picture's upper left-hand corner.
    ///
    /// # Arguments
    ///
    /// * `image` - The path of an image file, or an `image_data` key.
    pub fn set_image(&mut self, image: impl Into<String>) {
        let image = image.into();

        if image == self.image {
            return;
        }

        self.image = image;
        self.seen.set(None);
        self.painted.set(false);
        self.image_size = None;
        self.reported = None;
        self.wanted = Some(point(0, 0));
        self.touch();
    }

    /// Returns the zoom mode.
    ///
    /// # Returns
    ///
    /// The mode.  After the user zooms with the wheel or the keys it is a
    /// [`ZoomMode::Factor`].
    pub fn get_zoom_mode(&self) -> ZoomMode {
        self.mode
    }

    /// Sets the zoom mode, keeping the middle of the view where it is.  [`ZoomChanged`] is
    /// posted before the next frame if the factor changed.
    ///
    /// # Arguments
    ///
    /// * `mode` - The mode.
    pub fn set_zoom_mode(&mut self, mode: ZoomMode) {
        self.set_mode_at(mode, self.middle());
    }

    /// Returns the zoom factor the picture is drawn at.
    ///
    /// # Returns
    ///
    /// The factor: 1 draws a picture pixel as a screen pixel.  For [`ZoomMode::Fit`] and
    /// [`ZoomMode::Fill`] it is the factor they work out; 1 before the picture is known.
    pub fn get_zoom(&self) -> f32 {
        self.factor
    }

    /// Zooms to a factor, keeping the middle of the view where it is.
    ///
    /// # Arguments
    ///
    /// * `factor` - The zoom factor, kept between 0.05 and 16.
    pub fn set_zoom(&mut self, factor: f32) {
        self.zoom_at(factor, self.middle());
    }

    /// Zooms to a factor, keeping the point of the picture under a point of the view where it is,
    /// as far as the picture's edges allow.
    ///
    /// # Arguments
    ///
    /// * `factor` - The zoom factor, kept between 0.05 and 16.
    /// * `anchor` - The point to zoom around, relative to the view's upper left-hand corner.
    pub fn zoom_at(&mut self, factor: f32, anchor: Point) {
        self.set_mode_at(ZoomMode::Factor(factor), anchor);
    }

    /// Returns whether the zoom bar shows.
    ///
    /// # Returns
    ///
    /// `true` if it does.
    pub fn has_zoom_bar(&self) -> bool {
        self.bar
    }

    /// Shows or hides the zoom bar.
    ///
    /// # Arguments
    ///
    /// * `bar` - `true` to show it.
    pub fn set_zoom_bar(&mut self, bar: bool) {
        if bar != self.bar {
            self.bar = bar;
            self.touch();
        }
    }

    /// Returns the scroll offset.
    ///
    /// # Returns
    ///
    /// The point of the zoomed picture shown at the view's upper left-hand corner, in pixels.
    pub fn offset(&self) -> Point {
        self.offset
    }

    /// Pans so that a point of the zoomed picture is at the view's upper left-hand corner, or as
    /// near to it as the picture allows.
    ///
    /// # Arguments
    ///
    /// * `offset` - The point, in pixels of the zoomed picture.
    pub fn scroll_to(&mut self, offset: Point) {
        self.wanted = Some(offset);
        self.touch();
    }

    /// Returns the view's size.
    ///
    /// # Returns
    ///
    /// The size in pixels of the picture's area inside the border, less any scroll bars shown.
    pub fn viewport_size(&self) -> Size {
        self.view
    }

    /// Returns the picture's size.
    ///
    /// # Returns
    ///
    /// The size in the picture's own pixels, or `None` while it is not known (before the first
    /// frame, or when the picture cannot be loaded).
    pub fn image_size(&self) -> Option<Size> {
        self.image_size
    }

    /// Notes a change that the parts must follow: arranges them before the next frame, and
    /// repaints the viewer.
    fn touch(&mut self) {
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Returns the height of the zoom bar, or 0 without one.
    fn bar_height(&self) -> u32 {
        if self.bar { BAR_HEIGHT } else { 0 }
    }

    /// Returns the middle of the view.
    fn middle(&self) -> Point {
        point(self.view.w as i32 / 2, self.view.h as i32 / 2)
    }

    /// Returns the factor a mode draws the picture at, in the viewer as it is.
    fn factor_of(&self, mode: ZoomMode) -> f32 {
        match self.image_size {
            Some(image) => mode.factor(image, self.area),
            None => match mode {
                ZoomMode::Factor(factor) => clamp_zoom(factor),
                _ => 1.0,
            },
        }
    }

    /// Takes a new zoom mode, so that the point of the picture under `anchor` stays under it.
    fn set_mode_at(&mut self, mode: ZoomMode, anchor: Point) {
        let mode = normalize(mode);
        let target = self.factor_of(mode);

        if mode == self.mode && target == self.factor {
            return;
        }

        match mode {
            ZoomMode::Fill => self.recenter = true,
            ZoomMode::Fit => self.wanted = Some(point(0, 0)),
            _ => {
                let offset = self.wanted.unwrap_or(self.offset);
                let along = |anchor: i32, offset: i32, view: u32, scaled: u32| {
                    let picture = (anchor + offset - margin(view, scaled)) as f32 / self.factor;

                    (picture * target).round() as i32 - anchor
                };

                self.wanted = self.image_size.map(|_| {
                    point(
                        along(anchor.x, offset.x, self.view.w, self.scaled.w),
                        along(anchor.y, offset.y, self.view.h, self.scaled.h),
                    )
                });
            }
        }

        self.mode = mode;
        self.touch();
    }

    /// Clamps a scroll offset to the zoomed picture.
    fn clamp_offset(&self, offset: Point) -> Point {
        let max = point(
            self.scaled.w.saturating_sub(self.view.w) as i32,
            self.scaled.h.saturating_sub(self.view.h) as i32,
        );

        point(offset.x.clamp(0, max.x), offset.y.clamp(0, max.y))
    }

    /// Returns the rectangle of the viewport inside the viewer's border.
    fn viewport(&self) -> Rect {
        Rect::new(BORDER as i32, BORDER as i32, self.view.w, self.view.h)
    }

    /// Returns whether the zoomed picture is larger than the view along either side.
    fn pannable(&self) -> bool {
        self.scaled.w > self.view.w || self.scaled.h > self.view.h
    }

    /// Pans by a distance, keeping the picture in view.
    ///
    /// # Returns
    ///
    /// `true` if the view moved.
    fn pan_by(&mut self, dx: i32, dy: i32) -> bool {
        let offset = self.wanted.unwrap_or(self.offset);
        let target = self.clamp_offset(point(offset.x + dx, offset.y + dy));

        if target == offset {
            return false;
        }

        self.scroll_to(target);
        true
    }

    /// Zooms by a number of steps around the pointer, or the middle of the view.
    fn zoom_steps(&mut self, steps: f32) {
        let anchor = self.pointer.unwrap_or_else(|| self.middle());

        self.zoom_at(self.factor * ZOOM_STEP.powf(steps), anchor);
    }

    /// Handles the wheel: zooms with Ctrl or Cmd, and pans without.
    fn wheel(&mut self, precise: (f32, f32), ctx: &EventCtx) -> Propagation {
        let modifiers = ctx.modifiers();

        if modifiers.intersects(Modifiers::CTRL | Modifiers::GUI) {
            self.zoom_steps(precise.1);
            return Propagation::Stop;
        }

        let step = WHEEL_STEP as f32;
        let (mut dx, mut dy) = (
            (precise.0 * step).round() as i32,
            (-precise.1 * step).round() as i32,
        );

        if modifiers.contains(Modifiers::SHIFT) {
            (dx, dy) = (dy, dx);
        }

        if self.pan_by(dx, dy) {
            Propagation::Stop
        } else {
            Propagation::Continue
        }
    }

    /// Handles a key while the viewer has the focus.
    fn key(&mut self, key: Key) -> Propagation {
        let moved = match key {
            Key::Char('+' | '=') => {
                self.zoom_steps(1.0);
                true
            }
            Key::Char('-') => {
                self.zoom_steps(-1.0);
                true
            }
            Key::Left => self.pan_by(-PAN_STEP, 0),
            Key::Right => self.pan_by(PAN_STEP, 0),
            Key::Up => self.pan_by(0, -PAN_STEP),
            Key::Down => self.pan_by(0, PAN_STEP),
            _ => false,
        };

        if moved {
            Propagation::Stop
        } else {
            Propagation::Continue
        }
    }

    /// Returns the choice's index for the mode now in force, or `None` for a factor the choice
    /// does not list.
    fn choice_index(&self) -> Option<usize> {
        CHOICES
            .iter()
            .position(|(_, mode)| match (self.mode, mode) {
                (ZoomMode::Fit, ZoomMode::Fit) | (ZoomMode::Fill, ZoomMode::Fill) => true,
                (ZoomMode::Fit | ZoomMode::Fill, _) | (_, ZoomMode::Fit | ZoomMode::Fill) => false,
                (_, other) => (self.factor - other.factor(size(1, 1), size(1, 1))).abs() < 0.001,
            })
    }

    /// Takes the zoom the user chose in the bar.
    fn read_choice(&mut self, cache: &WidgetCache) {
        if !std::mem::take(&mut self.chosen) {
            return;
        }

        let selected = self
            .parts
            .get(CHOICE_PART)
            .and_then(|id| cache.get_as::<ChoiceButton>(id))
            .and_then(ChoiceButton::selected);

        if let Some(index) = selected
            && Some(index) != self.choice_index()
            && let Some((_, mode)) = CHOICES.get(index)
        {
            self.set_mode_at(*mode, self.middle());
        }
    }

    /// Draws the zoom bar: a line over it, and the zoom in percent.
    fn paint_bar(&self, p: &mut dyn Painter, ink: Color) {
        let top = (BORDER + self.area.h) as i32;
        let width = self.get_size().w.saturating_sub(2 * BORDER);

        p.fill_rect(Rect::new(BORDER as i32, top, width, 1), ink);

        let style = self.style();
        let font = style.font.as_ref().map_or_else(
            || Font::default().with_size(TEXT_SIZE),
            |style| style.font.clone(),
        );
        let color = style.foreground.unwrap_or(MID);
        let left = (BORDER + CHOICE_WIDTH + 12) as i32;
        let place = Rect::new(
            left,
            top + 1,
            width.saturating_sub(CHOICE_WIDTH + 12),
            BAR_HEIGHT - 1,
        );

        paint::text(
            p,
            place,
            &TextStyle::new(font, color, TextJustify::Left),
            color,
            &percent(self.factor),
            Truncate::End,
        );
    }
}

impl Widget for ImageViewer {
    /// Returns the viewer's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the viewer's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Gives the cache the viewer as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Gives the cache the viewer as a composite, for changing.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }

    /// The viewer sees the pointer and the wheel before its parts do, so that it, not its
    /// container, pans and zooms.
    ///
    /// # Returns
    ///
    /// `true`.
    fn handles_capture(&self) -> bool {
        true
    }

    /// The viewer does not invert while pressed, so the focus outline stays black.
    ///
    /// # Returns
    ///
    /// `false`.
    fn focus_on_dark(&self) -> bool {
        false
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);
        let mode = match self.mode {
            ZoomMode::Fit => "fit",
            ZoomMode::Fill => "fill",
            ZoomMode::Actual => "actual",
            ZoomMode::Factor(_) => "factor",
        };

        list.extend([
            Property::text("image", self.image.clone()),
            Property::text("zoom_mode", mode),
            Property::float("zoom", f64::from(self.factor)),
            Property::bool("zoom_bar", self.bar),
        ]);

        list
    }

    /// Sets a property by name; the widget's own, or else a core property.  `zoom_mode` is
    /// `fit`, `fill`, `actual`, or `factor` (the current factor); setting `zoom` zooms to that
    /// factor.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed, `false` if the widget already had it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`](pushrod::error::Error::Property) if there is no such
    /// property, it is read only, or the value is the wrong kind or out of range.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "image" => {
                let image = expect_text(name, value)?.to_string();

                track(self, |w| w.set_image(image))
            }
            "zoom_mode" => {
                let text = expect_text(name, value)?;
                let mode = if text == "factor" {
                    ZoomMode::Factor(self.factor)
                } else {
                    ZoomMode::from_name(text).ok_or_else(|| {
                        pushrod::error::Error::property(
                            name,
                            "must be fit, fill, actual, or factor",
                        )
                    })?
                };

                track(self, |w| w.set_zoom_mode(mode))
            }
            "zoom" => {
                let factor = expect_float(name, value)? as f32;

                track(self, |w| w.set_zoom(factor))
            }
            "zoom_bar" => {
                let bar = expect_bool(name, value)?;

                track(self, |w| w.set_zoom_bar(bar))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the viewer to a screen reader: an image whose value is the zoom in percent.
    ///
    /// # Returns
    ///
    /// The role and value.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Image).with_value(percent(self.factor))
    }

    /// Shows the hand over a picture that can be panned, and the closed hand while it is.
    ///
    /// # Arguments
    ///
    /// * `at` - The pointer, in the viewer's coordinates.
    ///
    /// # Returns
    ///
    /// The shape, or `None` over the bar and the scroll bars.
    fn pointer_shape(&self, at: Point) -> Option<PointerShape> {
        if self.pan.is_some() {
            Some(PointerShape::Grabbing)
        } else if self.pannable() && self.viewport().contains(at.x, at.y) {
            Some(PointerShape::Grab)
        } else {
            None
        }
    }

    /// Draws the background, the visible tiles of the picture (or a crossed box if it cannot be
    /// loaded), the border, and the zoom bar.  The scroll bars and the zoom choice are parts,
    /// drawn over these.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the viewer.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();
        let ink = style.border_color.unwrap_or(Color::BLACK);
        let viewport = self.viewport();

        paint::fill(p, self.get_color());

        let image = p
            .image_size(&self.image)
            .ok()
            .filter(|i| i.w > 0 && i.h > 0);

        self.seen.set(image);
        self.painted.set(true);

        p.clip(Some(viewport));

        let drawn = image.is_some_and(|image| {
            let factor = self.mode.factor(image, self.area);

            tiles(image, factor, self.view, self.offset)
                .into_iter()
                .all(|(source, dest)| {
                    let at = Rect::new(viewport.x + dest.x, viewport.y + dest.y, dest.w, dest.h);

                    p.image_part(&self.image, Some(source), at).is_ok()
                })
        });

        if !drawn && viewport.w > 0 && viewport.h > 0 {
            let (right, bottom) = (
                viewport.x + viewport.w as i32 - 1,
                viewport.y + viewport.h as i32 - 1,
            );

            p.line(point(viewport.x, viewport.y), point(right, bottom), ink);
            p.line(point(viewport.x, bottom), point(right, viewport.y), ink);
        }

        p.clip(None);
        paint::border(p, self.get_size(), ink, BORDER as u8);

        if self.bar {
            self.paint_bar(p, ink);
        }
    }

    /// Pans with a drag, zooms with Ctrl+wheel, toggles fit and 100% on a double-click, and
    /// answers the zoom and pan keys.
    ///
    /// Pointer and wheel events are taken on their way down to the parts (the capture phase),
    /// and only over the viewport, so the scroll bars and the zoom choice still work.  While a
    /// button pressed on a scroll bar is held, and until the picture's size is known, the viewer
    /// asks for animation ticks and follows the container on each one.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Gives the viewer's window position, and asks for the focus and ticks.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what the viewer handled.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let origin = ctx.origin();
        let border = BORDER as i32;
        let local = |at: Point| point(at.x - origin.x - border, at.y - origin.y - border);
        let viewport = Rect::new(0, 0, self.view.w, self.view.h);
        let inside = |at: Point| viewport.contains(at.x, at.y);
        let descending = ctx.phase() != EventPhase::Bubble;

        match event {
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                count,
                ..
            } if descending && inside(local(*position)) => {
                let at = local(*position);

                ctx.request_focus(self.get_id());
                self.pointer = Some(at);

                if *count == 2 {
                    let mode = if self.mode == ZoomMode::Fit {
                        ZoomMode::Actual
                    } else {
                        ZoomMode::Fit
                    };

                    self.pan = None;
                    self.set_mode_at(mode, at);
                } else {
                    self.pan = Some(*position);
                    self.set_invalidated(true);
                }

                Propagation::Stop
            }
            Event::PointerPressed { .. } if descending => {
                // A press outside the viewport is on a scroll bar, which pans the container:
                // the viewer follows it when the parts are next arranged.
                self.bar_held = true;
                self.request_arrange_parts();
                ctx.request_animation();
                Propagation::Continue
            }
            Event::Tick { .. } if self.bar_held || self.waiting() => {
                // A held scroll bar arrow repeats on ticks, without the pointer moving; and the
                // picture's size is learned by drawing it, a frame after it is set.
                self.learn();
                self.request_arrange_parts();

                if self.bar_held || self.waiting() {
                    ctx.request_animation();
                }

                Propagation::Continue
            }
            Event::PointerMoved { position, .. } if descending => {
                let at = local(*position);

                self.pointer = inside(at).then_some(at);

                if let Some(last) = self.pan {
                    self.pan = Some(*position);
                    self.pan_by(last.x - position.x, last.y - position.y);
                    Propagation::Stop
                } else {
                    if self.bar_held {
                        self.request_arrange_parts();
                    }

                    Propagation::Continue
                }
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } if descending => {
                if self.pan.take().is_some() {
                    self.set_invalidated(true);
                    Propagation::Stop
                } else {
                    if std::mem::take(&mut self.bar_held) {
                        self.request_arrange_parts();
                    }

                    Propagation::Continue
                }
            }
            Event::Scrolled { precise, .. } if descending && self.pointer.is_some() => {
                self.wheel((precise.x, precise.y), ctx)
            }
            Event::KeyPressed { key, .. } if ctx.phase() == EventPhase::Target => self.key(*key),
            Event::FocusGained { .. } | Event::FocusLost { .. } => {
                self.set_invalidated(true);
                Propagation::Continue
            }
            _ => Propagation::Continue,
        }
    }
}

impl ImageViewer {
    /// Returns whether the viewer is waiting for the picture's size, which a paint finds out.
    fn waiting(&self) -> bool {
        self.image_size.is_none() && !self.image.is_empty() && !self.painted.get()
            || self.seen.get() != self.image_size && self.painted.get()
    }

    /// Takes the picture's size from the last paint.
    fn learn(&mut self) {
        if self.painted.get() && self.seen.get() != self.image_size {
            self.image_size = self.seen.get();
            self.set_invalidated(true);
        }
    }
}

impl Composite for ImageViewer {
    /// Creates the container that scrolls, and the zoom bar's choice.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut container =
            Container::new(point(0, 0), self.area, size(0, 0)).scroll_bars(bars_for(self.mode));
        let mut choice = ChoiceButton::new(CHOICES.iter().map(|(label, _)| *label)).select(0);

        // The viewer takes the focus and the keys; its parts are never Tab stops.
        container.set_behavior(Behavior::empty());
        choice.set_behavior(choice.behavior() - Behavior::FOCUSABLE);
        parts.add(CONTAINER_PART, container);
        parts.add(CHOICE_PART, choice);
    }

    /// Returns the parts.
    ///
    /// # Returns
    ///
    /// The part list.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the parts, for changing.
    ///
    /// # Returns
    ///
    /// The part list.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Brings the parts up to date: reads the zoom the user chose, works out the factor from the
    /// zoom mode, sizes the container's content for it, pans it, shows the choice for the zoom,
    /// and posts [`ZoomChanged`] if the factor changed since it was last reported.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `ctx` - Posts [`ZoomChanged`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let (Some(container_id), Some(choice_id)) =
            (self.parts.get(CONTAINER_PART), self.parts.get(CHOICE_PART))
        else {
            return;
        };

        self.learn();
        self.read_choice(cache);

        let area = inner_size(self.get_size(), self.bar_height());

        self.area = area;
        self.factor = self.factor_of(self.mode);

        let scaled = self
            .image_size
            .map_or(size(0, 0), |image| scaled_size(image, self.factor));
        let wanted = self.wanted.take();

        // The container first follows a scroll bar the user moved, so the offset read below is
        // the one this frame shows.  (The container exists, so arranging it cannot fail.)
        let _ = cache.arrange_parts(container_id);

        let Some(container) = cache.get_as_mut::<Container>(container_id) else {
            return;
        };

        if container.get_size() != area {
            container.set_size(area);
        }

        container.set_scroll_bars(bars_for(self.mode));
        container.set_content_size(scaled);

        if let Some(offset) = wanted {
            container.scroll_to(offset);
        } else if std::mem::take(&mut self.recenter) {
            container.scroll_to(point(
                (scaled.w.saturating_sub(area.w) / 2) as i32,
                (scaled.h.saturating_sub(area.h) / 2) as i32,
            ));
        } else {
            // Clamps the offset to content that shrank.
            container.scroll_by(0, 0);
        }

        let viewport = container.viewport();
        let view = size(viewport.w, viewport.h);

        if point(viewport.x, viewport.y) != self.offset
            || view != self.view
            || scaled != self.scaled
        {
            self.offset = point(viewport.x, viewport.y);
            self.view = view;
            self.scaled = scaled;
            self.set_invalidated(true);
        }

        let bar = self.bar;
        let index = self.choice_index();

        if let Some(choice) = cache.get_as_mut::<ChoiceButton>(choice_id)
            && choice.selected() != index
        {
            choice.set_selected(index);
        }

        if let Some(widget) = cache.get_mut(choice_id)
            && widget.is_hidden() != !bar
        {
            widget.set_hidden(!bar);
        }

        if self.image_size.is_some() {
            if self.reported != Some(self.factor) {
                // The first arrangement is the starting state, not a change.
                if self.reported.is_some() {
                    ctx.post(
                        EventTarget::ApplicationOnly,
                        ZoomChanged {
                            id: self.get_id(),
                            factor: self.factor,
                        },
                    );
                }

                self.reported = Some(self.factor);
            }
        } else if self.waiting() {
            ctx.request_animation();
        }
    }

    /// Places the container inside the border, and the choice in the bar under it.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let border = BORDER as i32;
        let inner = inner_size(self.get_size(), self.bar_height());
        let placements = [
            (CONTAINER_PART, Rect::new(border, border, inner.w, inner.h)),
            (
                CHOICE_PART,
                Rect::new(
                    border,
                    border + inner.h as i32 + 1,
                    CHOICE_WIDTH.min(inner.w),
                    CHOICE_HEIGHT,
                ),
            ),
        ];

        placements
            .into_iter()
            .filter_map(|(name, rect)| self.parts.get(name).map(|id| (id, rect)))
            .collect()
    }

    /// Follows the container when it pans or its viewport changes size by itself (its scroll
    /// bars), and notes a zoom the user chose.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Not used.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        match (self.parts.name_of(part), event) {
            (Some(CONTAINER_PART), Event::ViewportChanged { .. }) => self.touch(),
            (Some(CHOICE_PART), Event::SelectionChanged { .. }) => {
                self.chosen = true;
                self.touch();
            }
            _ => {}
        }
    }
}

/// Keeps a mode's factor in range.
fn normalize(mode: ZoomMode) -> ZoomMode {
    match mode {
        ZoomMode::Factor(factor) => ZoomMode::Factor(clamp_zoom(factor)),
        other => other,
    }
}

/// Returns when the container shows scroll bars: not at all while the picture fits.
fn bars_for(mode: ZoomMode) -> ScrollBars {
    if mode == ZoomMode::Fit {
        ScrollBars::Never
    } else {
        ScrollBars::Auto
    }
}

/// Returns the size of the area inside the border, less the zoom bar.
fn inner_size(outer: Size, bar: u32) -> Size {
    size(
        outer.w.saturating_sub(2 * BORDER),
        outer.h.saturating_sub(2 * BORDER + bar),
    )
}

/// Keeps a zoom factor between 0.05 and 16.  A factor that is not a number is 1.
fn clamp_zoom(zoom: f32) -> f32 {
    if zoom.is_nan() {
        1.0
    } else {
        zoom.clamp(MIN_ZOOM, MAX_ZOOM)
    }
}

/// Returns a picture's size at a zoom factor, at least one pixel on a side.
fn scaled_size(image: Size, factor: f32) -> Size {
    size(
        ((image.w as f32 * factor).round() as u32).max(1),
        ((image.h as f32 * factor).round() as u32).max(1),
    )
}

/// Returns the room before a picture that is smaller than the view along one side.
fn margin(view: u32, scaled: u32) -> i32 {
    (view.saturating_sub(scaled) / 2) as i32
}

/// Returns the zoom as a percentage, such as `150%`.
fn percent(factor: f32) -> String {
    format!("{}%", (factor * 100.0).round() as i64)
}

/// Returns how far a picture is moved over, in the view, by the margin a small one is centered
/// with.
fn lead(scaled: Size, view: Size) -> Point {
    point(margin(view.w, scaled.w), margin(view.h, scaled.h))
}

/// Returns the tiles that draw the visible part of a picture.
///
/// Each is the part of the picture to take, in the picture's pixels, and where it goes, relative
/// to the view's upper left-hand corner.  No tile is more than [`TILE_SIZE`] pixels of the
/// picture on a side, and only the picture's visible part is covered.
///
/// # Arguments
///
/// * `image` - The picture's size.
/// * `factor` - The zoom factor.
/// * `view` - The view's size.
/// * `offset` - The point of the zoomed picture shown at the view's upper left-hand corner.
fn tiles(image: Size, factor: f32, view: Size, offset: Point) -> Vec<(Rect, Rect)> {
    let mut tiles = Vec::new();

    if image.w == 0 || image.h == 0 || view.w == 0 || view.h == 0 {
        return tiles;
    }

    let scaled = scaled_size(image, factor);
    let lead = lead(scaled, view);
    // The visible span of the picture along one side, in the picture's pixels.
    let span = |offset: i32, lead: i32, view: u32, scaled: u32, image: u32| {
        let low = i64::from(offset - lead).max(0);
        let high = (i64::from(offset - lead) + i64::from(view)).min(i64::from(scaled));

        (high > low).then(|| {
            let to_image = |at: i64| at * i64::from(image) / i64::from(scaled);

            (to_image(low), (to_image(high) + 1).min(i64::from(image)))
        })
    };
    let (Some((x0, x1)), Some((y0, y1))) = (
        span(offset.x, lead.x, view.w, scaled.w, image.w),
        span(offset.y, lead.y, view.h, scaled.h, image.h),
    ) else {
        return tiles;
    };
    // Where a picture pixel is, in the view.
    let zoomed = |at: i64, scaled: u32, image: u32, lead: i32, offset: i32| {
        at * i64::from(scaled) / i64::from(image) + i64::from(lead) - i64::from(offset)
    };
    let x_at = |at: i64| zoomed(at, scaled.w, image.w, lead.x, offset.x);
    let y_at = |at: i64| zoomed(at, scaled.h, image.h, lead.y, offset.y);
    let step = i64::from(TILE_SIZE);
    let mut top = y0 / step * step;

    while top < y1 {
        let mut left = x0 / step * step;

        while left < x1 {
            let (sx0, sx1) = (left.max(x0), (left + step).min(x1));
            let (sy0, sy1) = (top.max(y0), (top + step).min(y1));
            let dest = Rect::new(
                x_at(sx0) as i32,
                y_at(sy0) as i32,
                (x_at(sx1) - x_at(sx0)) as u32,
                (y_at(sy1) - y_at(sy0)) as u32,
            );

            if dest.w > 0 && dest.h > 0 {
                tiles.push((
                    Rect::new(
                        sx0 as i32,
                        sy0 as i32,
                        (sx1 - sx0) as u32,
                        (sy1 - sy0) as u32,
                    ),
                    dest,
                ));
            }

            left += step;
        }

        top += step;
    }

    tiles
}
