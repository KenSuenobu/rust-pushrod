// Ruler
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

//! # Ruler
//!
//! A [`Ruler`] is the scale along the top or left edge of a work area, as in layout tools, image
//! editors, and text editors.  It has major and minor ticks, a number at each major tick, a line
//! that follows the pointer over the view it belongs to, and triangular markers (margins, tab
//! stops, guides) that the user drags.
//!
//! ```text
//!   ┌0─────────1─────────2─────────3─────────┐
//!   └╵╵╵╵╵╵▼╵╵╵╵╵╵╵╵╵╵╵╵╵╵╵╵╵╵╵╵╵╵╵╵╵╵╵▼╵╵╵╵┘
//! ```
//!
//! # Scale
//!
//! The ruler measures in pixels, points (1/72 inch), millimeters, or inches ([`RulerUnit`]), at
//! 96 pixels to the inch.  A place `v` units along the ruler is drawn
//! `(zero + v × pixels per unit) × scale − offset` pixels from the ruler's start:
//!
//! - [`zero`](Ruler::zero) is where the number 0 sits, such as a page's margin, in unzoomed
//!   pixels;
//! - [`scale`](Ruler::scale) is the zoom factor of what is measured;
//! - [`offset`](Ruler::set_offset) is how far it is scrolled, in zoomed pixels.
//!
//! A ruler that follows a [`CanvasView`] adds the width of the canvas's frame, so that its ticks
//! line up with the content drawn inside it.
//!
//! # Following a view
//!
//! Give the ruler the view it measures with [`view`](Ruler::view), line it up with the view (a
//! horizontal ruler at the view's left edge, a vertical one at its top edge), and call
//! [`install_rulers`](RulerCallbacks::install_rulers) once.  From then on the pointer line
//! follows the pointer over the view, and the ruler takes the scroll offset of a `Container` or
//! the scroll offset and zoom of a [`CanvasView`] whenever the view reports a
//! change and whenever the pointer moves.  Any other view gets the pointer line only; set
//! [`set_scale`](Ruler::set_scale) and [`set_offset`](Ruler::set_offset) yourself.
//!
//! # Mouse
//!
//! Drag a marker to move it, up to the ends of the ruler.  While it is dragged a gray guide line
//! runs from it across the view.  In outline drawing mode the marker moves, but the event waits
//! for the release and there is no guide line.
//!
//! # Events
//!
//! | Event | When | Callback |
//! |---|---|---|
//! | [`MarkerMoved`] `{ id, index, position }` | the user drags a marker | [`RulerCallbacks::on_marker_move`] |
//!
//! # Example
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::{point, size};
//! use pushrod_extra_widgets::ruler::{Ruler, RulerCallbacks, RulerOrientation, RulerUnit};
//! use pushrod_widgets::container::Container;
//!
//! let mut engine: Engine<f64> = Engine::new(size(480, 200), 30);
//! let view = engine.add_widget(Container::new(point(40, 34), size(400, 140), size(900, 600)));
//! let top = engine.add_widget(
//!     Ruler::new(RulerOrientation::Horizontal)
//!         .unit(RulerUnit::Inches)
//!         .markers([0.6, 3.5])
//!         .view(view)
//!         .at(40, 12),
//! );
//!
//! engine.install_rulers();
//! engine.on_marker_move(top, |margin, _ui, _id, index, position| {
//!     if index == 0 {
//!         *margin = position;
//!     }
//! });
//!
//! let ruler = engine.widgets().get_as::<Ruler>(top).unwrap();
//!
//! assert_eq!(ruler.get_markers(), [0.6, 3.5]);
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{
    EngineEvent, EngineEventKind, Event, EventCtx, EventMask, EventTarget, Propagation,
};
use pushrod::filter::FilterTarget;
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::MouseButton;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_float, expect_text, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use pushrod_widgets::container::Container;

use crate::canvas_view::{BORDER, CanvasView, ViewChanged};

/// The length of a horizontal or vertical ruler when it is made.
const LENGTH: u32 = 400;

/// The height of a horizontal ruler, as in the mockup.
const HEIGHT: u32 = 22;

/// The width of a vertical ruler, as in the mockup.
const WIDTH: u32 = 28;

/// The length of a tick at a number.
const MAJOR_TICK: u32 = 10;

/// The length of the tick halfway between two numbers.
const HALF_TICK: u32 = 6;

/// The length of the other ticks.
const MINOR_TICK: u32 = 3;

/// The least distance between two numbers, in pixels.
const MAJOR_SPACING: f64 = 60.0;

/// The least distance between ten minor ticks to a number, or five, in pixels.
const MINOR_SPACING: f64 = 5.0;

/// Half the width of each row of a marker, from its base to its tip.
const MARKER_ROWS: [i32; 8] = [4, 3, 3, 2, 2, 1, 1, 0];

/// How far from a marker's middle a press still grabs it.
const GRAB: i32 = 5;

/// The font size of the numbers.
const FONT_SIZE: u16 = 11;

/// The room for one number.
const LABEL_SIZE: (u32, u32) = (48, 14);

/// The color of the numbers, as in the mockup.
const LABEL: Color = Color::RGBA(90, 90, 90, 255);

/// The color of the guide line, as in the mockup.
const GUIDE: Color = Color::RGBA(150, 150, 150, 255);

/// The length of the guide line when the view is not known, as in the mockup.
const GUIDE_LENGTH: u32 = 26;

/// The name of the guide line part.
const GUIDE_PART: &str = "guide";

/// The smallest scale.
const MIN_SCALE: f64 = 0.001;

/// The largest scale.
const MAX_SCALE: f64 = 1000.0;

/// How far from zero `zero` and `offset` may be.
const LIMIT: f64 = 1e9;

/// The properties a form may set, in the order they are applied: the unit before the markers.
pub(crate) const PROPERTY_NAMES: [&str; 5] = ["orientation", "unit", "zero", "scale", "markers"];

/// The events a ruler emits, for the registry.
pub(crate) const RULER_EVENTS: &[EventInfo] = &[EventInfo::new(
    "MarkerMoved",
    "The user dragged a marker.",
    pushrod::event::EventKind::Custom,
    &[
        PayloadField::new("id", "WidgetId"),
        PayloadField::new("index", "usize"),
        PayloadField::new("position", "f64"),
    ],
)
.default_event()
.with_callback("on_marker_move")];

/// Which edge of a work area a [`Ruler`] runs along.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RulerOrientation {
    /// Left to right, above the area.
    Horizontal,
    /// Top to bottom, beside the area.
    Vertical,
}

impl RulerOrientation {
    /// Returns the name forms use.
    fn name(self) -> &'static str {
        match self {
            Self::Horizontal => "horizontal",
            Self::Vertical => "vertical",
        }
    }
}

/// What a [`Ruler`]'s numbers count, at 96 pixels to the inch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RulerUnit {
    /// Screen pixels at a scale of 1.
    Pixels,
    /// Printer's points, 72 to the inch.
    Points,
    /// Millimeters, 25.4 to the inch.
    Millimeters,
    /// Inches.
    Inches,
}

impl RulerUnit {
    /// Every unit.
    const ALL: [Self; 4] = [Self::Pixels, Self::Points, Self::Millimeters, Self::Inches];

    /// Returns the name forms use.
    fn name(self) -> &'static str {
        match self {
            Self::Pixels => "pixels",
            Self::Points => "points",
            Self::Millimeters => "millimeters",
            Self::Inches => "inches",
        }
    }

    /// Returns how many pixels one unit takes at a scale of 1.
    fn pixels(self) -> f64 {
        match self {
            Self::Pixels => 1.0,
            Self::Points => 96.0 / 72.0,
            Self::Millimeters => 96.0 / 25.4,
            Self::Inches => 96.0,
        }
    }
}

/// Payload of the custom event posted when the user drags a marker.  Receive it with
/// [`RulerCallbacks::on_marker_move`], or with `Engine::on_custom::<MarkerMoved, _>`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkerMoved {
    /// The ruler.
    pub id: WidgetId,
    /// Which marker, counted from 0 in the order they were given.
    pub index: usize,
    /// Where it is now, in the ruler's unit.
    pub position: f64,
}

/// Registers ruler callbacks on an [`Engine`], and makes rulers follow their views.
pub trait RulerCallbacks<S> {
    /// Registers a callback that runs each time the user drags a marker of a ruler.
    ///
    /// # Arguments
    ///
    /// * `id` - The ruler.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the ruler's ID, the
    ///   marker's index, and its position in the ruler's unit.
    fn on_marker_move<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize, f64) + 'static;

    /// Makes every ruler that has a [`view`](Ruler::view) follow it: its pointer line, scroll
    /// offset, zoom, and the length of its guide line.  Call it once, before the window is
    /// shown; rulers added later follow too.
    fn install_rulers(&mut self);
}

impl<S: 'static> RulerCallbacks<S> for Engine<S> {
    /// See [`RulerCallbacks::on_marker_move`].
    ///
    /// # Arguments
    ///
    /// * `id` - The ruler.
    /// * `callback` - The callback.
    fn on_marker_move<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize, f64) + 'static,
    {
        self.on_custom::<MarkerMoved, _>(move |state, ui, _source, moved| {
            if moved.id == id {
                callback(state, ui, id, moved.index, moved.position);
            }
        });
    }

    /// See [`RulerCallbacks::install_rulers`].
    fn install_rulers(&mut self) {
        let rulers: Rc<RefCell<Vec<WidgetId>>> = Rc::default();
        let added = Rc::clone(&rulers);
        let moved = Rc::clone(&rulers);
        let scrolled = Rc::clone(&rulers);

        self.on_engine_event_filtered(&[EngineEventKind::WidgetAdded], move |_, ui, event| {
            if let EngineEvent::WidgetAdded { id, .. } = event
                && ui.get::<Ruler>(*id).is_some()
            {
                added.borrow_mut().push(*id);

                let pointer = ui.widgets().pointer_position();

                follow(ui, *id, pointer);
            }
        });
        self.add_event_filter(FilterTarget::Application, move |_, ui, event| {
            if let Event::PointerMoved { position, .. } = event {
                follow_all(ui, &moved, Some(*position));
            }

            Propagation::Continue
        });
        self.on_event(move |_, ui, event| {
            if matches!(event, Event::ViewportChanged { .. })
                || event.payload::<ViewChanged>().is_some()
            {
                let pointer = ui.widgets().pointer_position();

                follow_all(ui, &scrolled, pointer);
            }
        });
    }
}

/// Makes each installed ruler follow its view, forgetting the ones that are gone.
fn follow_all<S>(ui: &mut Ui<S>, rulers: &RefCell<Vec<WidgetId>>, pointer: Option<Point>) {
    let mut rulers = rulers.borrow_mut();

    rulers.retain(|&id| ui.get::<Ruler>(id).is_some());

    for &id in rulers.iter() {
        follow(ui, id, pointer);
    }
}

/// Takes a ruler's scale, offset, pointer line, and guide length from its view.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `id` - The ruler.
/// * `pointer` - Where the pointer is, in window coordinates.
fn follow<S>(ui: &mut Ui<S>, id: WidgetId, pointer: Option<Point>) {
    let Some(ruler) = ui.get::<Ruler>(id) else {
        return;
    };
    let Some(view) = ruler.view else {
        return;
    };
    let across = ruler.orientation;
    // A canvas draws its content inside its frame.
    let inset = ui.get::<CanvasView>(view).map_or(0, |_| BORDER);
    let scrolled = ui
        .get::<CanvasView>(view)
        .map(|canvas| (canvas.offset(), Some(f64::from(canvas.get_zoom()))))
        .or_else(|| {
            ui.get::<Container>(view)
                .map(|container| (container.scroll_offset(), None))
        });
    let cache = ui.widgets();
    let origin = cache.absolute_origin(view);
    let inside = pointer.zip(cache.visible_rect(view)).filter(|(at, area)| {
        at.x >= area.x
            && at.y >= area.y
            && i64::from(at.x) < i64::from(area.x) + i64::from(area.w)
            && i64::from(at.y) < i64::from(area.y) + i64::from(area.h)
    });
    let line = inside.map(|(at, _)| match across {
        RulerOrientation::Horizontal => at.x - origin.x,
        RulerOrientation::Vertical => at.y - origin.y,
    });
    let length = cache.get(view).map(|widget| match across {
        RulerOrientation::Horizontal => widget.get_size().h,
        RulerOrientation::Vertical => widget.get_size().w,
    });
    let Some(ruler) = ui.get_mut::<Ruler>(id) else {
        return;
    };

    if let Some((offset, zoom)) = scrolled {
        ruler.set_offset(f64::from(match across {
            RulerOrientation::Horizontal => offset.x,
            RulerOrientation::Vertical => offset.y,
        }));

        if let Some(zoom) = zoom {
            ruler.set_scale(zoom);
        }
    }

    ruler.set_inset(f64::from(inset));
    ruler.set_pointer(line);
    ruler.guide_length = length.unwrap_or(GUIDE_LENGTH);
}

/// The gray line that runs from a dragged marker across the view.  It is a part of the ruler
/// drawn in the overlay layer, so it shows outside the ruler's own bounds.
#[derive(Debug)]
struct Guide {
    /// Position, size, flags, and state.
    core: WidgetCore,
}

impl Widget for Guide {
    /// Returns the line's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the line's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Fills the line.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the line.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, GUIDE);
    }
}

/// A drag of a marker in progress.
#[derive(Debug, Clone, Copy)]
struct Drag {
    /// The marker.
    index: usize,
    /// Its middle, less the pointer, in pixels along the ruler.
    grip: i32,
    /// Whether it is in outline mode, so `MarkerMoved` waits for the release.
    outline: bool,
    /// Whether a move is waiting to be announced.
    unannounced: bool,
}

/// A horizontal or vertical scale with a pointer line and draggable markers.  See the
/// [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::ruler::{Ruler, RulerOrientation, RulerUnit};
///
/// let ruler = Ruler::new(RulerOrientation::Vertical)
///     .unit(RulerUnit::Millimeters)
///     .scale(2.0)
///     .markers([20.0]);
///
/// assert_eq!(ruler.get_markers(), [20.0]);
/// ```
#[derive(Debug)]
pub struct Ruler {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The guide line.
    parts: PartList,
    /// Which way the ruler runs.
    orientation: RulerOrientation,
    /// What the numbers count.
    unit: RulerUnit,
    /// Where the number 0 is, in unzoomed pixels.
    zero: f64,
    /// The zoom factor.
    scale: f64,
    /// How far the view is scrolled, in zoomed pixels.
    offset: f64,
    /// How far inside the view's edge its content starts, in pixels.
    inset: f64,
    /// The markers, in units.
    markers: Vec<f64>,
    /// The view that is followed.
    view: Option<WidgetId>,
    /// Where the pointer line is, in pixels along the ruler.
    pointer: Option<i32>,
    /// The drag in progress.
    drag: Option<Drag>,
    /// How far the guide line reaches.
    guide_length: u32,
}

impl Ruler {
    /// Creates a ruler in pixels, 400 by 22 (horizontal) or 28 by 400 (vertical), at the upper
    /// left-hand corner of its parent, with no markers.
    ///
    /// # Arguments
    ///
    /// * `orientation` - Which way it runs.
    ///
    /// # Returns
    ///
    /// The new `Ruler`.
    pub fn new(orientation: RulerOrientation) -> Self {
        let mut core = WidgetCore::new(point(0, 0), Self::starting_size(orientation));

        core.set_event_mask(EventMask::POINTER_BUTTONS | EventMask::POINTER_MOTION);

        Self {
            core,
            parts: PartList::default(),
            orientation,
            unit: RulerUnit::Pixels,
            zero: 0.0,
            scale: 1.0,
            offset: 0.0,
            inset: 0.0,
            markers: Vec::new(),
            view: None,
            pointer: None,
            drag: None,
            guide_length: GUIDE_LENGTH,
        }
    }

    /// Returns the size a new ruler has.
    fn starting_size(orientation: RulerOrientation) -> Size {
        match orientation {
            RulerOrientation::Horizontal => size(LENGTH, HEIGHT),
            RulerOrientation::Vertical => size(WIDTH, LENGTH),
        }
    }

    /// Sets the upper left-hand corner, relative to the parent.
    ///
    /// # Arguments
    ///
    /// * `x` - Horizontal position in pixels.
    /// * `y` - Vertical position in pixels.
    ///
    /// # Returns
    ///
    /// The ruler, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The ruler, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Chooses what the numbers count; see [`set_unit`](Ruler::set_unit).
    ///
    /// # Arguments
    ///
    /// * `unit` - The unit.
    ///
    /// # Returns
    ///
    /// The ruler, for chaining.
    #[must_use]
    pub fn unit(mut self, unit: RulerUnit) -> Self {
        self.set_unit(unit);
        self
    }

    /// Puts the number 0 somewhere other than the start; see [`set_zero`](Ruler::set_zero).
    ///
    /// # Arguments
    ///
    /// * `pixels` - Where, in unzoomed pixels.
    ///
    /// # Returns
    ///
    /// The ruler, for chaining.
    #[must_use]
    pub fn zero(mut self, pixels: f64) -> Self {
        self.set_zero(pixels);
        self
    }

    /// Sets the zoom factor; see [`set_scale`](Ruler::set_scale).
    ///
    /// # Arguments
    ///
    /// * `scale` - The factor.
    ///
    /// # Returns
    ///
    /// The ruler, for chaining.
    #[must_use]
    pub fn scale(mut self, scale: f64) -> Self {
        self.set_scale(scale);
        self
    }

    /// Adds draggable markers; see [`set_markers`](Ruler::set_markers).
    ///
    /// # Arguments
    ///
    /// * `positions` - Where they are, in the unit chosen so far.
    ///
    /// # Returns
    ///
    /// The ruler, for chaining.
    #[must_use]
    pub fn markers(mut self, positions: impl IntoIterator<Item = f64>) -> Self {
        self.set_markers(positions);
        self
    }

    /// Names the view the ruler measures; see [`set_view`](Ruler::set_view).
    ///
    /// # Arguments
    ///
    /// * `view` - The view.
    ///
    /// # Returns
    ///
    /// The ruler, for chaining.
    #[must_use]
    pub fn view(mut self, view: WidgetId) -> Self {
        self.set_view(Some(view));
        self
    }

    /// Returns the unit.
    ///
    /// # Returns
    ///
    /// What the numbers count.
    pub fn get_unit(&self) -> RulerUnit {
        self.unit
    }

    /// Changes what the numbers count.  Markers stay where they are, so their positions are
    /// converted to the new unit.
    ///
    /// # Arguments
    ///
    /// * `unit` - The unit.
    pub fn set_unit(&mut self, unit: RulerUnit) {
        let ratio = self.unit.pixels() / unit.pixels();

        for marker in &mut self.markers {
            *marker *= ratio;
        }

        self.unit = unit;
        self.changed();
    }

    /// Returns where the number 0 is.
    ///
    /// # Returns
    ///
    /// The distance from the start of the content, in unzoomed pixels.
    pub fn get_zero(&self) -> f64 {
        self.zero
    }

    /// Puts the number 0 somewhere other than the start of the content, such as at a page's
    /// margin.  Markers move with it.
    ///
    /// # Arguments
    ///
    /// * `pixels` - Where, in unzoomed pixels; a number that is not finite becomes 0.
    pub fn set_zero(&mut self, pixels: f64) {
        self.zero = Self::bounded(pixels);
        self.changed();
    }

    /// Returns the zoom factor.
    ///
    /// # Returns
    ///
    /// The factor.
    pub fn get_scale(&self) -> f64 {
        self.scale
    }

    /// Sets the zoom factor of what is measured.
    ///
    /// # Arguments
    ///
    /// * `scale` - The factor, kept between 0.001 and 1000; a number that is not finite
    ///   becomes 1.
    pub fn set_scale(&mut self, scale: f64) {
        let scale = if scale.is_finite() {
            scale.clamp(MIN_SCALE, MAX_SCALE)
        } else {
            1.0
        };

        if scale != self.scale {
            self.scale = scale;
            self.changed();
        }
    }

    /// Returns the scroll offset.
    ///
    /// # Returns
    ///
    /// How far the measured content is scrolled, in zoomed pixels.
    pub fn get_offset(&self) -> f64 {
        self.offset
    }

    /// Sets how far the measured content is scrolled.  A ruler that follows a `Container` or a
    /// `CanvasView` sets this itself.
    ///
    /// # Arguments
    ///
    /// * `pixels` - The distance, in zoomed pixels; a number that is not finite becomes 0.
    pub fn set_offset(&mut self, pixels: f64) {
        let offset = Self::bounded(pixels);

        if offset != self.offset {
            self.offset = offset;
            self.changed();
        }
    }

    /// Returns the markers.
    ///
    /// # Returns
    ///
    /// Their positions in the ruler's unit, in the order they were given.
    pub fn get_markers(&self) -> &[f64] {
        &self.markers
    }

    /// Replaces the markers, ending any drag.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `positions` - Where they are, in the ruler's unit.  Numbers that are not finite are
    ///   left out.
    pub fn set_markers(&mut self, positions: impl IntoIterator<Item = f64>) {
        self.markers = positions.into_iter().filter(|p| p.is_finite()).collect();
        self.drag = None;
        self.changed();
    }

    /// Returns the view the ruler measures.
    ///
    /// # Returns
    ///
    /// The view, or `None`.
    pub fn get_view(&self) -> Option<WidgetId> {
        self.view
    }

    /// Names the view the ruler measures.  It is followed once
    /// [`install_rulers`](RulerCallbacks::install_rulers) has been called.
    ///
    /// # Arguments
    ///
    /// * `view` - The view, or `None` to follow none.
    pub fn set_view(&mut self, view: Option<WidgetId>) {
        self.view = view;
        self.set_pointer(None);
        self.set_inset(0.0);
        self.guide_length = GUIDE_LENGTH;
    }

    /// Returns a finite number within the limit, and anything else as zero.
    fn bounded(number: f64) -> f64 {
        if number.is_finite() {
            number.clamp(-LIMIT, LIMIT)
        } else {
            0.0
        }
    }

    /// Repaints the ruler and places the guide line again.
    fn changed(&mut self) {
        self.set_invalidated(true);
        self.request_arrange_parts();
    }

    /// Sets how far inside the view's edge its content starts.
    fn set_inset(&mut self, pixels: f64) {
        if pixels != self.inset {
            self.inset = pixels;
            self.changed();
        }
    }

    /// Moves or hides the pointer line.
    fn set_pointer(&mut self, at: Option<i32>) {
        if at != self.pointer {
            self.pointer = at;
            self.set_invalidated(true);
        }
    }

    /// Returns the ruler's length in pixels.
    fn length(&self) -> i32 {
        let bounds = self.get_size();
        let length = match self.orientation {
            RulerOrientation::Horizontal => bounds.w,
            RulerOrientation::Vertical => bounds.h,
        };

        length.min(i32::MAX as u32) as i32
    }

    /// Returns how many zoomed pixels one unit takes.
    fn pixels_per_unit(&self) -> f64 {
        self.unit.pixels() * self.scale
    }

    /// Returns how many pixels from the start a position in units is.
    fn pixel_of(&self, position: f64) -> i32 {
        (position * self.pixels_per_unit() + self.zero * self.scale - self.offset + self.inset)
            .round() as i32
    }

    /// Returns the position in units a number of pixels from the start.
    fn position_at(&self, pixel: i32) -> f64 {
        (f64::from(pixel) - self.inset - self.zero * self.scale + self.offset)
            / self.pixels_per_unit()
    }

    /// Returns the units from one number to the next (1, 2, or 5 times a power of ten), and how
    /// many minor ticks divide them.
    fn steps(&self) -> (f64, i64) {
        let per_unit = self.pixels_per_unit();
        let major = (-7..=10)
            .flat_map(|power| [1.0, 2.0, 5.0].map(|n| n * 10f64.powi(power)))
            .find(|major| major * per_unit >= MAJOR_SPACING)
            .unwrap_or(1e11);
        let minors = [10, 5]
            .into_iter()
            .find(|&n| major * per_unit / n as f64 >= MINOR_SPACING)
            .unwrap_or(2);

        (major, minors)
    }

    /// Returns a number as written beside the tick, with the decimals the step needs.
    fn label(position: f64, major: f64) -> String {
        let decimals = (-major.log10().floor()).max(0.0) as usize;

        // Adding zero turns -0 into 0.
        format!("{:.decimals$}", position + 0.0)
    }

    /// Returns a rectangle given along and across the ruler, for either orientation.  `across`
    /// counts from the top or the left.
    fn oriented(&self, along: i32, across: i32, length: u32, depth: u32) -> Rect {
        match self.orientation {
            RulerOrientation::Horizontal => Rect::new(along, across, length, depth),
            RulerOrientation::Vertical => Rect::new(across, along, depth, length),
        }
    }

    /// Returns the ruler's thickness.
    fn thickness(&self) -> u32 {
        match self.orientation {
            RulerOrientation::Horizontal => self.get_size().h,
            RulerOrientation::Vertical => self.get_size().w,
        }
    }

    /// Returns the marker under a pixel along the ruler: the nearest, and of equals the last
    /// drawn.
    fn marker_at(&self, pixel: i32) -> Option<usize> {
        (0..self.markers.len())
            .rev()
            .map(|index| (index, self.pixel_of(self.markers[index])))
            // A marker that isn't drawn can't be grabbed.
            .filter(|&(_, at)| at >= 0 && at < self.length())
            .map(|(index, at)| (index, at.saturating_sub(pixel)))
            .filter(|(_, distance)| distance.unsigned_abs() <= GRAB as u32)
            .min_by_key(|(_, distance)| distance.unsigned_abs())
            .map(|(index, _)| index)
    }

    /// Posts where a marker is.
    fn announce(&self, index: usize, ctx: &mut EventCtx) {
        if let Some(&position) = self.markers.get(index) {
            ctx.post(
                EventTarget::ApplicationOnly,
                MarkerMoved {
                    id: self.get_id(),
                    index,
                    position,
                },
            );
        }
    }

    /// Moves the dragged marker to follow the pointer at a pixel along the ruler.
    fn follow_pointer(&mut self, pixel: i32, ctx: &mut EventCtx) {
        let Some(mut drag) = self.drag else {
            return;
        };
        let target = pixel
            .saturating_add(drag.grip)
            .clamp(0, (self.length() - 1).max(0));

        if target == self.pixel_of(self.markers[drag.index]) {
            return;
        }

        self.markers[drag.index] = self.position_at(target);

        if drag.outline {
            drag.unannounced = true;
            self.drag = Some(drag);
        } else {
            self.announce(drag.index, ctx);
        }

        self.changed();
    }

    /// Ends a drag, announcing what an outline drag changed.
    fn release(&mut self, ctx: &mut EventCtx) {
        if let Some(drag) = self.drag.take() {
            if drag.unannounced {
                self.announce(drag.index, ctx);
            }

            self.changed();
        }
    }

    /// Draws the ticks and numbers in view.
    fn paint_scale(&self, p: &mut dyn Painter, ink: Color, numbers: Color) {
        let (major, minors) = self.steps();
        let minor = major / minors as f64;
        let first = (self.position_at(0) / minor).floor() as i64;
        let last = (self.position_at(self.length()) / minor).ceil() as i64;
        let thickness = self.thickness();
        let style = TextStyle::new(
            Font::default().with_size(FONT_SIZE),
            numbers,
            TextJustify::Left,
        );

        for index in first..=last {
            let position = index as f64 * minor;
            let at = self.pixel_of(position);
            let number = index.rem_euclid(minors) == 0;
            let tick = if number {
                MAJOR_TICK
            } else if minors % 2 == 0 && index.rem_euclid(minors / 2) == 0 {
                HALF_TICK
            } else {
                MINOR_TICK
            };

            if at >= 0 && at <= self.length() {
                let inside = at.min(self.length() - 1);
                let across = thickness.saturating_sub(tick) as i32;

                p.fill_rect(self.oriented(inside, across, 1, tick), ink);
            }

            // A number that starts before the ruler may still show its end.
            if number && at > -(LABEL_SIZE.0 as i32) && at < self.length() {
                let area = match self.orientation {
                    RulerOrientation::Horizontal => {
                        Rect::new(at + 3, 0, LABEL_SIZE.0, LABEL_SIZE.1)
                    }
                    RulerOrientation::Vertical => Rect::new(2, at + 1, LABEL_SIZE.0, LABEL_SIZE.1),
                };

                paint::text(
                    p,
                    area,
                    &style,
                    numbers,
                    &Self::label(position, major),
                    Truncate::End,
                );
            }
        }
    }
}

impl Widget for Ruler {
    /// Returns the ruler's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the ruler's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);
        let markers: Vec<String> = self.markers.iter().map(f64::to_string).collect();

        list.push(Property::text("orientation", self.orientation.name()));
        list.push(Property::text("unit", self.unit.name()));
        list.push(Property::float("zero", self.zero));
        list.push(Property::float("scale", self.scale));
        list.push(Property::text("markers", markers.join(", ")));

        list
    }

    /// Sets a property by name; the widget's own, or else a core property.  Changing
    /// `orientation` swaps the width and height; a ruler still
    /// at its starting size takes the other orientation's.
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
    /// Returns [`Error::Property`] if there is no such
    /// property, it is read only, or the value is the wrong kind or not one of the choices.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "orientation" => {
                let text = expect_text(name, value)?;
                let orientation = [RulerOrientation::Horizontal, RulerOrientation::Vertical]
                    .into_iter()
                    .find(|o| o.name() == text)
                    .ok_or_else(|| Error::property(name, "must be horizontal or vertical"))?;

                track(self, |w| {
                    if w.orientation != orientation {
                        let bounds = w.get_size();
                        // A ruler still at its starting size takes the other one's.
                        let turned = if bounds == Self::starting_size(w.orientation) {
                            Self::starting_size(orientation)
                        } else {
                            size(bounds.h, bounds.w)
                        };

                        w.orientation = orientation;
                        w.set_size(turned);
                        w.changed();
                    }
                })
            }
            "unit" => {
                let text = expect_text(name, value)?;
                let unit = RulerUnit::ALL
                    .into_iter()
                    .find(|u| u.name() == text)
                    .ok_or_else(|| {
                        Error::property(name, "must be pixels, points, millimeters, or inches")
                    })?;

                track(self, |w| w.set_unit(unit))
            }
            "zero" => {
                let n = expect_float(name, value)?;

                track(self, |w| w.set_zero(n))
            }
            "scale" => {
                let n = expect_float(name, value)?;

                track(self, |w| w.set_scale(n))
            }
            "markers" => {
                let positions = expect_text(name, value)?
                    .split([',', ' '])
                    .filter(|part| !part.is_empty())
                    .map(str::parse)
                    .collect::<std::result::Result<Vec<f64>, _>>()
                    .map_err(|_| Error::property(name, "must be numbers separated by commas"))?;

                track(self, |w| w.set_markers(positions))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A picture whose value names the unit and the markers.
    fn accessibility(&self) -> AccessInfo {
        let markers: Vec<String> = self.markers.iter().map(|m| format!("{m:.2}")).collect();

        AccessInfo::of(self, Role::Image).with_value(format!(
            "{}; markers: {}",
            self.unit.name(),
            markers.join(", ")
        ))
    }

    /// Draws the ticks, numbers, pointer line, markers, and frame.  Colors set with
    /// [`Widget::set_style`] override the background, the ink (`border_color`), and the numbers
    /// (`foreground`).
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the ruler.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let ink = appearance.border_color.unwrap_or(Color::BLACK);
        let numbers = appearance.foreground.unwrap_or(LABEL);
        let bounds = self.get_size();
        let thickness = self.thickness();

        paint::fill(p, appearance.background.unwrap_or(Color::WHITE));
        self.paint_scale(p, ink, numbers);

        if let Some(at) = self.pointer.filter(|&at| at >= 0 && at < self.length()) {
            p.fill_rect(self.oriented(at, 0, 1, thickness), ink);
        }

        let base = thickness.saturating_sub(MARKER_ROWS.len() as u32) as i32;

        for &marker in &self.markers {
            let at = self.pixel_of(marker);

            if at < 0 || at >= self.length() {
                continue;
            }

            for (row, half) in (0..).zip(MARKER_ROWS) {
                let width = half as u32 * 2 + 1;

                p.fill_rect(self.oriented(at - half, base + row, width, 1), ink);
            }
        }

        p.rect(Rect::new(0, 0, bounds.w, bounds.h), ink);
    }

    /// Drags the markers.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the ruler.
    /// * `ctx` - Posts `MarkerMoved`, and gives the ruler's position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the pointer events of a marker drag; otherwise
    /// [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if !self.is_enabled() {
            if self.drag.take().is_some() {
                self.changed();
            }

            return Propagation::Continue;
        }

        let origin = ctx.origin();
        let orientation = self.orientation;
        let along = |at: &Point| match orientation {
            RulerOrientation::Horizontal => at.x - origin.x,
            RulerOrientation::Vertical => at.y - origin.y,
        };

        match event {
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } => {
                let pixel = along(position);
                let Some(index) = self.marker_at(pixel) else {
                    return Propagation::Continue;
                };

                self.drag = Some(Drag {
                    index,
                    grip: self.pixel_of(self.markers[index]) - pixel,
                    outline: self.effective_drawing_mode(ctx).is_outline(),
                    unannounced: false,
                });
                self.changed();
            }
            Event::PointerMoved { position, .. } if self.drag.is_some() => {
                self.follow_pointer(along(position), ctx);
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } if self.drag.is_some() => self.release(ctx),
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }

    /// Returns the widget as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the widget as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for Ruler {
    /// Creates the hidden guide line.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the part.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut guide = Guide {
            core: WidgetCore::new(point(0, 0), size(1, GUIDE_LENGTH)),
        };

        guide.set_behavior(Behavior::OVERLAY);
        guide.set_hidden(true);
        parts.add(GUIDE_PART, guide);
    }

    /// Returns the widget's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the widget's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Runs the guide line from the dragged marker, out of the ruler's far side.
    ///
    /// # Returns
    ///
    /// The line and its rectangle, or nothing when no marker is dragged.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let Some(&position) = self.drag.and_then(|drag| self.markers.get(drag.index)) else {
            return Vec::new();
        };
        let far = self.thickness().min(i32::MAX as u32) as i32;
        let area = self.oriented(self.pixel_of(position), far, 1, self.guide_length);

        self.parts
            .get(GUIDE_PART)
            .map(|id| (id, area))
            .into_iter()
            .collect()
    }

    /// Shows the guide line while a marker is dragged live.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the line.
    /// * `_ctx` - Unused.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        let shown = self.drag.is_some_and(|drag| !drag.outline);

        if let Some(guide) = self.parts.get(GUIDE_PART).and_then(|id| cache.get_mut(id))
            && guide.is_hidden() == shown
        {
            guide.set_hidden(!shown);
        }
    }
}
