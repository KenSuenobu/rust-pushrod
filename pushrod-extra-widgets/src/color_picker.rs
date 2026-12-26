// Color Well and Color Picker Widgets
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

//! # Color well and color picker
//!
//! A swatch button that opens a color picker, and the picker itself.
//!
//! ```text
//!   ┌──────┐
//!   │ ████ │
//!   └──▲───┘
//!  ┌───┴──────────────────────────┐
//!  │ ■ ■ ■ ■ ■ ■          Recent  │
//!  │ ■ ■ ■ ■ ■ ■          ■ ■     │
//!  │ R ──┃────────────    [ 50 ]  │
//!  │ G ────┃──────────    [ 80 ]  │
//!  │ B ────────┃──────    [160 ]  │
//!  │ Hex [#3250A0]     ███▒▒▒     │
//!  │                before after  │
//!  └──────────────────────────────┘
//! ```
//!
//! [`ColorPicker`] is a [`Composite`] of two [tool palettes](ToolPalette) of colors, the
//! standard ones (the `swatches` part) and those used recently (`recent`); three [`Slider`]s
//! (`slider:0` to `slider:2`), each with a number field (`field:0` to `field:2`); and a field
//! for the color in hexadecimal (`hex`).  The sliders set red, green, and blue, or hue,
//! saturation, and value: see [`ColorModel`].  Every part always shows the same color.
//!
//! [`ColorWell`] is a button filled with its color (the `button` part) that opens a picker in a
//! [`Popover`] (`popover`).  While the picker is open the button keeps showing the color from
//! before, and the picker shows both.
//!
//! Both hold an opaque color: an alpha given to them is dropped.
//!
//! # Mouse and keyboard
//!
//! | Input | What happens |
//! |---|---|
//! | Click a well, or press Space or Return on it | opens its picker, or closes it |
//! | Escape, or press outside | closes the picker and keeps the color |
//! | Drag from a well onto another | gives the other well the color |
//! | Click a swatch, or press Space or Return on it | chooses its color |
//! | Drag a slider, or use the arrow, page, Home, and End keys on it | changes one channel |
//! | Type in a number field or the hex field | changes the color as soon as the text is complete |
//! | Return, or leave a field | puts back the color's own text if it was unfinished |
//!
//! A color joins the recent ones once the user is done with it: a swatch is clicked, a slider is
//! released, Return is pressed, or the slider or field loses the focus.  The newest is last, and
//! the oldest leaves when there are more than eight.
//!
//! A well drags its [`Color`] as the payload, so any drop target that accepts a `Color` can
//! receive one, and a well takes a `Color` dragged from anywhere.
//!
//! # Events
//!
//! Each time the user changes the color, live while a slider moves, the widget emits
//! `ValueChanged`, for `Engine::on_value_change`, and posts [`ColorChanged`], whose callback
//! ([`ColorPickerCallbacks::on_color_change`]) gets the color.  A picker inside a well leaves
//! both to the well.  Changing the color from code emits nothing.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Closed
//!     Closed --> Closed: color dropped (ColorChanged)
//!     Closed --> Open: click, Space, or Return (PopoverOpened)
//!     Open --> Open: choose or edit a color (ColorChanged)
//!     Open --> Closed: click, Escape, or outside press (PopoverClosed)
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::color::Color;
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::color_picker::{ColorPickerCallbacks, ColorWell};
//!
//! let mut engine: Engine<Color> = Engine::new(size(340, 300), 30);
//! let fill = engine.add_widget(ColorWell::new(Color::RGB(70, 120, 70)).at(54, 12));
//!
//! engine.on_color_change(fill, |chosen, _ui, _id, color| *chosen = color);
//!
//! let well = engine.widgets().get_as::<ColorWell>(fill).unwrap();
//!
//! assert_eq!(well.get_value(), Color::RGB(70, 120, 70));
//! ```

use std::cell::Cell;
use std::rc::Rc;

use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::controllers::{ClickController, ControllerEvent};
use pushrod::dnd::{DragPayload, DragSource, DropTarget};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{
    EngineEvent, Event, EventCtx, EventKind, EventMask, EventTarget, Propagation,
};
use pushrod::font::Font;
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::layout::direction::mirror;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_color, expect_text, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::slider::Slider;
use pushrod_widgets::text_field::validate::{IntegerValidator, Validator, Validity};
use pushrod_widgets::text_field::{IntegerField, TextField};

use crate::popover::{NOTCH, Popover};
use crate::property_grid::parse_color;
use crate::tool_palette::{ToolItem, ToolLayout, ToolMode, ToolPalette};

/// The name of the part with the standard colors.
const SWATCHES_PART: &str = "swatches";

/// The name of the part with the colors used recently.
const RECENT_PART: &str = "recent";

/// The names of the sliders, one for each channel.
const SLIDER_PARTS: [&str; 3] = ["slider:0", "slider:1", "slider:2"];

/// The names of the number fields, one for each channel.
const FIELD_PARTS: [&str; 3] = ["field:0", "field:1", "field:2"];

/// The name of the hex field.
const HEX_PART: &str = "hex";

/// The name of a well's button part.
const BUTTON_PART: &str = "button";

/// The name of a well's popover part.
const POPOVER_PART: &str = "popover";

/// The standard colors and their names, in the mockup's order.
const STANDARD: [(&str, Color); 12] = [
    ("Black", Color::RGB(0, 0, 0)),
    ("Dark gray", Color::RGB(90, 90, 90)),
    ("Gray", Color::RGB(150, 150, 150)),
    ("White", Color::RGB(255, 255, 255)),
    ("Red", Color::RGB(170, 40, 40)),
    ("Orange", Color::RGB(200, 120, 40)),
    ("Yellow", Color::RGB(210, 190, 60)),
    ("Green", Color::RGB(70, 120, 70)),
    ("Teal", Color::RGB(60, 140, 160)),
    ("Blue", Color::RGB(50, 80, 160)),
    ("Purple", Color::RGB(110, 70, 150)),
    ("Pink", Color::RGB(160, 70, 120)),
];

/// The most recent colors kept: two rows of four.
const RECENT_LIMIT: usize = 8;

/// The size of a well made by [`ColorWell::new`], as in the mockup.
const WELL_SIZE: Size = Size { w: 46, h: 28 };

/// The room between a well's edge and its color, border included.
const WELL_INSET: u32 = 4;

/// The size of a picker, which is also the inside of a well's popover.
const PICKER_SIZE: Size = Size { w: 294, h: 226 };

/// How far a well's popover reaches past the well's leading edge, as in the mockup.
const POPOVER_OUTSET: i32 = 34;

/// Where the standard colors go: 30-pixel cells holding 22-pixel swatches.
const SWATCHES_BOUNDS: Rect = Rect {
    x: 9,
    y: 7,
    w: 181,
    h: 61,
};

/// Where the recent colors go: 24-pixel cells holding 18-pixel swatches.
const RECENT_BOUNDS: Rect = Rect {
    x: 196,
    y: 26,
    w: 97,
    h: 49,
};

/// The top of the first channel's row, and the distance to the next.
const ROWS: (i32, i32) = (75, 30);

/// The height of a row, which is a field's: its 22-pixel box and the room for its focus ring.
const ROW_HEIGHT: u32 = 26;

/// Where a slider starts across, and its width; the knob sticks out 5 pixels past the track.
const SLIDER_SPAN: (i32, u32) = (28, 160);

/// Where a number field starts across, and its width.
const FIELD_SPAN: (i32, u32) = (217, 54);

/// Where the hex field goes.
const HEX_BOUNDS: Rect = Rect {
    x: 47,
    y: 167,
    w: 94,
    h: ROW_HEIGHT,
};

/// Where the labels before the sliders and the hex field start across.
const LABEL_X: i32 = 13;

/// The color the picker started from, and the color now: they share a line.
const PREVIEWS: [Rect; 2] = [
    Rect {
        x: 159,
        y: 169,
        w: 50,
        h: 24,
    },
    Rect {
        x: 208,
        y: 169,
        w: 50,
        h: 24,
    },
];

/// The color of the small captions.
const CAPTION_INK: Color = Color::RGB(90, 90, 90);

/// The events a well and a picker emit, for the registry.
pub(crate) const COLOR_PICKER_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "ColorChanged",
        "The user chose or edited the color.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("color", "Color"),
        ],
    )
    .default_event()
    .with_callback("on_color_change"),
    EventInfo::new(
        "ValueChanged",
        "The user chose or edited the color.",
        EventKind::ValueChanged,
        &[PayloadField::new("id", "WidgetId")],
    )
    .with_callback("on_value_change"),
];

/// Payload of the custom event posted when the user changes the color of a [`ColorWell`] or a
/// [`ColorPicker`].  Receive it with [`ColorPickerCallbacks::on_color_change`], or with
/// `Engine::on_custom::<ColorChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorChanged {
    /// The well or picker.
    pub id: WidgetId,
    /// The color chosen.
    pub color: Color,
}

/// Registers color well and color picker callbacks, which get the color, on an [`Engine`].
pub trait ColorPickerCallbacks<S> {
    /// Registers a callback that runs each time the user chooses or edits the color, live while
    /// a slider moves.
    ///
    /// # Arguments
    ///
    /// * `id` - The [`ColorWell`] or [`ColorPicker`].
    /// * `callback` - Called with the application state, a [`Ui`] handle, the widget's ID, and
    ///   the color.
    fn on_color_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, Color) + 'static;
}

impl<S: 'static> ColorPickerCallbacks<S> for Engine<S> {
    /// See [`ColorPickerCallbacks::on_color_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The well or picker.
    /// * `callback` - The callback.
    fn on_color_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, Color) + 'static,
    {
        self.on_custom::<ColorChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.color);
            }
        });
    }
}

/// What the three sliders of a [`ColorPicker`] set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ColorModel {
    /// Red, green, and blue, each from 0 to 255.
    #[default]
    Rgb,
    /// Hue, from 0 to 359 degrees, then saturation and value, from 0 to 100 percent.
    Hsv,
}

impl ColorModel {
    /// Returns the model's name, as form files store it.
    ///
    /// # Returns
    ///
    /// `rgb` or `hsv`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Rgb => "rgb",
            Self::Hsv => "hsv",
        }
    }

    /// Reads a model's name, as form files store it.
    ///
    /// # Arguments
    ///
    /// * `name` - `rgb` or `hsv`, in any case.
    ///
    /// # Returns
    ///
    /// The model, or `None` for any other name.
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Rgb, Self::Hsv]
            .into_iter()
            .find(|model| model.name().eq_ignore_ascii_case(name.trim()))
    }

    /// Returns the letter before each slider.
    fn labels(self) -> [&'static str; 3] {
        match self {
            Self::Rgb => ["R", "G", "B"],
            Self::Hsv => ["H", "S", "V"],
        }
    }

    /// Returns the largest value of each channel; the smallest is 0.
    fn limits(self) -> [u16; 3] {
        match self {
            Self::Rgb => [255; 3],
            Self::Hsv => [359, 100, 100],
        }
    }
}

/// A color as hue (0 to 360 degrees), saturation, and value (0 to 100 percent).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hsv([f64; 3]);

impl Hsv {
    /// Converts a color.  A gray has hue 0, and black also saturation 0.
    fn of(color: Color) -> Self {
        let [r, g, b] = [color.r, color.g, color.b].map(f64::from);
        let max = r.max(g).max(b);
        let range = max - r.min(g).min(b);
        let hue = if range == 0.0 {
            0.0
        } else if max == r {
            60.0 * ((g - b) / range).rem_euclid(6.0)
        } else if max == g {
            60.0 * ((b - r) / range + 2.0)
        } else {
            60.0 * ((r - g) / range + 4.0)
        };
        let saturation = if max == 0.0 { 0.0 } else { range / max };

        Self([hue, saturation * 100.0, max / 255.0 * 100.0])
    }

    /// Converts back to a color.
    fn color(self) -> Color {
        let [hue, saturation, value] = self.0;
        let (saturation, value) = (saturation / 100.0, value / 100.0);
        let channel = |offset: f64| {
            let k = (offset + hue / 60.0).rem_euclid(6.0);
            let level = value * (1.0 - saturation * k.min(4.0 - k).clamp(0.0, 1.0));

            (level * 255.0).round() as u8
        };

        Color::RGB(channel(5.0), channel(3.0), channel(1.0))
    }

    /// Returns the values for another color.  What that color leaves open is kept, so the hue
    /// survives a trip through gray, and the saturation one through black.
    fn moved_to(self, color: Color) -> Self {
        if self.color() == color {
            return self;
        }

        let mut next = Self::of(color);

        if next.0[1] == 0.0 {
            next.0[0] = self.0[0];
        }

        if next.0[2] == 0.0 {
            next.0[1] = self.0[1];
        }

        next
    }
}

/// Returns a color without its alpha.
fn opaque(color: Color) -> Color {
    Color::RGB(color.r, color.g, color.b)
}

/// Writes a color as the hex field shows it, such as `#3250A0`.
fn hex(color: Color) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r, color.g, color.b)
}

/// Lists the properties of a well or a picker: the core properties, then `model` and `value`.
fn color_properties(widget: &dyn Widget, model: ColorModel, value: Color) -> Vec<Property> {
    let mut list = core_properties(widget);

    list.push(Property::text("model", model.name()));
    list.push(Property::color("value", value));
    list
}

/// Reads the `model` property.
fn expect_model(name: &str, value: &PropertyValue) -> Result<ColorModel> {
    ColorModel::from_name(expect_text(name, value)?)
        .ok_or_else(|| Error::property(name, "must be rgb or hsv"))
}

/// Enables or disables parts with their composite.
///
/// # Arguments
///
/// * `cache` - The cache holding the parts.
/// * `parts` - The composite's parts.
/// * `names` - The names of the parts to change.
/// * `enabled` - Whether the composite is enabled.
pub(crate) fn enable_parts<'a>(
    cache: &mut WidgetCache,
    parts: &PartList,
    names: impl IntoIterator<Item = &'a str>,
    enabled: bool,
) {
    for name in names {
        if let Some(part) = parts.get(name).and_then(|id| cache.get_mut(id))
            && part.is_enabled() != enabled
        {
            part.set_enabled(enabled);
            part.set_invalidated(true);
        }
    }
}

/// Accepts a hex color as it is typed: a `#`, which may be left out, and six digits.
#[derive(Debug)]
struct HexValidator;

impl Validator for HexValidator {
    /// Judges the text.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// `Valid` with six digits, `Intermediate` with fewer, and `Invalid` for anything else.
    fn validate(&self, text: &str) -> Validity {
        let digits = text.strip_prefix('#').unwrap_or(text);

        if digits.len() > 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
            Validity::Invalid
        } else if digits.len() == 6 {
            Validity::Valid
        } else {
            Validity::Intermediate
        }
    }
}

/// What a picker has to do the next time its parts are synced (when it can reach them).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PickerRequest {
    /// Take the standard color selected.
    Swatch,
    /// Take the recent color activated.
    Recent,
    /// Read a channel's slider.
    Slider(usize),
    /// Read a channel's field while the user types.
    Field(usize),
    /// Read the hex field while the user types.
    Hex,
    /// The user is done with a slider or field: tidy the fields, and remember the color.
    Done {
        /// The field that has the focus now (by name), which is left as typed.
        focused: Option<&'static str>,
        /// Whether to remember the color now.  Not when the focus went to the recent colors:
        /// showing another one there would lose the click that moved the focus.
        remember: bool,
    },
}

/// A panel for choosing a color.  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod::color::Color;
/// use pushrod_extra_widgets::color_picker::{ColorModel, ColorPicker};
///
/// let picker = ColorPicker::new(Color::RGB(50, 80, 160))
///     .model(ColorModel::Hsv)
///     .recent([Color::RGB(170, 40, 40)])
///     .at(20, 50);
///
/// assert_eq!(picker.get_value(), Color::RGB(50, 80, 160));
/// ```
#[derive(Debug)]
pub struct ColorPicker {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The palettes, sliders, and fields.
    parts: PartList,
    /// The color.
    value: Color,
    /// The color as hue, saturation, and value, which keeps what `value` can't hold.
    hsv: Hsv,
    /// The color the user started from.
    before: Color,
    /// What the sliders set.
    model: ColorModel,
    /// The model the sliders and fields were last set up for.
    shown_model: Option<ColorModel>,
    /// The colors used recently, oldest first.
    recent: Vec<Color>,
    /// Whether the parts must show the color again, after a change from code.
    stale: bool,
    /// Whether the recent colors must be shown again.
    recent_stale: bool,
    /// Whether the user changed the color since it was last remembered.
    edited: bool,
    /// What to do at the next sync.
    requests: Vec<PickerRequest>,
    /// The well the picker belongs to, which announces the color in its place.
    well: Option<WidgetId>,
}

impl ColorPicker {
    /// Creates a picker with red, green, and blue sliders and no recent colors, 294 by 226
    /// pixels at the upper left-hand corner of its parent.
    ///
    /// # Arguments
    ///
    /// * `color` - The color to start with.
    ///
    /// # Returns
    ///
    /// The new color picker.
    pub fn new(color: Color) -> Self {
        let mut core = WidgetCore::new(point(0, 0), PICKER_SIZE);

        // The focus leaving a field or slider.
        core.set_event_mask(EventMask::ENGINE);

        let color = opaque(color);

        Self {
            core,
            parts: PartList::new(),
            value: color,
            hsv: Hsv::of(color),
            before: color,
            model: ColorModel::default(),
            shown_model: None,
            recent: Vec::new(),
            stale: true,
            recent_stale: true,
            edited: false,
            requests: Vec::new(),
            well: None,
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
    /// The color picker, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets what the sliders set.
    ///
    /// # Arguments
    ///
    /// * `model` - Red, green, and blue, or hue, saturation, and value.
    ///
    /// # Returns
    ///
    /// The color picker, for chaining.
    #[must_use]
    pub fn model(mut self, model: ColorModel) -> Self {
        self.set_model(model);
        self
    }

    /// Sets the recent colors to start with, such as those an application saved.
    ///
    /// # Arguments
    ///
    /// * `colors` - The colors, oldest first; the last eight are kept.
    ///
    /// # Returns
    ///
    /// The color picker, for chaining.
    #[must_use]
    pub fn recent(mut self, colors: impl IntoIterator<Item = Color>) -> Self {
        self.set_recent(colors);
        self
    }

    /// Returns the color.
    ///
    /// # Returns
    ///
    /// The color, always opaque.
    pub fn get_value(&self) -> Color {
        self.value
    }

    /// Sets the color, which also becomes the one shown as "before".  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `color` - The color.
    pub fn set_value(&mut self, color: Color) {
        self.value = opaque(color);
        self.hsv = self.hsv.moved_to(self.value);
        self.before = self.value;
        self.edited = false;
        // What was typed or dragged before this no longer counts.
        self.requests.clear();
        self.changed();
    }

    /// Returns what the sliders set.
    ///
    /// # Returns
    ///
    /// The model.
    pub fn get_model(&self) -> ColorModel {
        self.model
    }

    /// Changes what the sliders set.  The color stays the same.
    ///
    /// # Arguments
    ///
    /// * `model` - Red, green, and blue, or hue, saturation, and value.
    pub fn set_model(&mut self, model: ColorModel) {
        self.model = model;
        self.changed();
    }

    /// Returns the recent colors, to save them for the next time the application runs.
    ///
    /// # Returns
    ///
    /// The colors, oldest first.
    pub fn get_recent(&self) -> &[Color] {
        &self.recent
    }

    /// Replaces the recent colors.
    ///
    /// # Arguments
    ///
    /// * `colors` - The colors, oldest first; the last eight are kept, each once.
    pub fn set_recent(&mut self, colors: impl IntoIterator<Item = Color>) {
        self.recent.clear();

        for color in colors {
            self.add_recent(opaque(color));
        }

        self.recent_stale = true;
        self.changed();
    }

    /// Adds a recent color, unless it is there already, and drops the oldest past the limit.
    fn add_recent(&mut self, color: Color) {
        if self.recent.contains(&color) {
            return;
        }

        self.recent.push(color);

        if self.recent.len() > RECENT_LIMIT {
            self.recent.remove(0);
        }

        self.recent_stale = true;
    }

    /// Adds the color to the recent ones if the user changed it.
    fn remember(&mut self) {
        if std::mem::take(&mut self.edited) {
            self.add_recent(self.value);
        }
    }

    /// Asks for the parts to show the color again.
    fn changed(&mut self) {
        self.stale = true;
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Records a request and asks for a sync.
    fn push(&mut self, request: PickerRequest) {
        self.requests.push(request);
        self.request_arrange_parts();
    }

    /// Returns the three channels as the sliders and fields show them.
    fn channels(&self) -> [u16; 3] {
        let limits = self.model.limits();
        let channels = match self.model {
            ColorModel::Rgb => [self.value.r, self.value.g, self.value.b].map(f64::from),
            ColorModel::Hsv => self.hsv.0,
        };

        std::array::from_fn(|n| (channels[n].round() as u16).min(limits[n]))
    }

    /// Takes a color the user chose, and announces it if it is another one.
    fn user_value(&mut self, color: Color, ctx: &mut EventCtx) {
        if self.value == color {
            return;
        }

        self.value = color;
        self.hsv = self.hsv.moved_to(color);
        self.edited = true;
        self.set_invalidated(true);

        // The well announces it instead: see `sync_parts`.
        if self.well.is_none() {
            announce(self.get_id(), color, ctx);
        }
    }

    /// Takes one channel the user set.
    fn user_channel(&mut self, channel: usize, value: f64, ctx: &mut EventCtx) {
        let value = value.clamp(0.0, f64::from(self.model.limits()[channel]));

        // Setting a channel to what it shows must not round the color off.
        if value == f64::from(self.channels()[channel]) {
            return;
        }

        let color = match self.model {
            ColorModel::Rgb => {
                let mut channels = self.channels().map(|c| c as u8);

                channels[channel] = value.round() as u8;
                Color::RGB(channels[0], channels[1], channels[2])
            }
            ColorModel::Hsv => {
                self.hsv.0[channel] = value;
                self.hsv.color()
            }
        };

        self.user_value(color, ctx);
    }

    /// Returns a part as its widget type.
    fn part_as<'a, W: Widget>(&self, cache: &'a WidgetCache, name: &str) -> Option<&'a W> {
        cache.get_as::<W>(self.parts.get(name)?)
    }

    /// Does one request.
    ///
    /// Returns the field being typed in, whose text must be left alone.
    fn apply(
        &mut self,
        cache: &WidgetCache,
        ctx: &mut EventCtx,
        request: PickerRequest,
    ) -> Option<&'static str> {
        match request {
            PickerRequest::Swatch => {
                let selected = self
                    .part_as::<ToolPalette>(cache, SWATCHES_PART)
                    .and_then(ToolPalette::selected);

                if let Some((_, color)) = selected.and_then(|index| STANDARD.get(index)) {
                    self.user_value(*color, ctx);
                    self.remember();
                }
            }
            PickerRequest::Recent => {
                let activated = self
                    .part_as::<ToolPalette>(cache, RECENT_PART)
                    .and_then(ToolPalette::cursor);

                if let Some(&color) = activated.and_then(|index| self.recent.get(index)) {
                    // The edit made before the click, held back until now: see `Done`.
                    self.remember();
                    self.user_value(color, ctx);
                    self.remember();
                }
            }
            PickerRequest::Slider(n) => {
                if let Some(value) = self
                    .part_as::<Slider>(cache, SLIDER_PARTS[n])
                    .map(Slider::get_value)
                {
                    self.user_channel(n, value, ctx);
                }
            }
            PickerRequest::Field(n) => {
                if let Some(value) = self
                    .part_as::<TextField>(cache, FIELD_PARTS[n])
                    .and_then(TextField::value_i64)
                {
                    self.user_channel(n, value as f64, ctx);
                }

                return Some(FIELD_PARTS[n]);
            }
            PickerRequest::Hex => {
                if let Some(color) = self
                    .part_as::<TextField>(cache, HEX_PART)
                    .and_then(|field| parse_color(&field.text()))
                {
                    self.user_value(color, ctx);
                }

                return Some(HEX_PART);
            }
            PickerRequest::Done { focused, remember } => {
                if remember {
                    self.remember();
                }

                return focused;
            }
        }

        None
    }

    /// Shows the color in every part except the field being typed in.
    fn write_parts(&mut self, cache: &mut WidgetCache, typing: Option<&str>) {
        let limits = self.model.limits();
        let channels = self.channels();
        let new_model = self.shown_model.replace(self.model) != Some(self.model);

        for n in 0..3 {
            if let Some(slider) = self
                .parts
                .get(SLIDER_PARTS[n])
                .and_then(|id| cache.get_as_mut::<Slider>(id))
            {
                if new_model {
                    slider.set_range(0.0, f64::from(limits[n]));
                }

                if slider.get_value() != f64::from(channels[n]) {
                    slider.set_value(f64::from(channels[n]));
                    slider.set_invalidated(true);
                }
            }

            if let Some(field) = self
                .parts
                .get(FIELD_PARTS[n])
                .and_then(|id| cache.get_as_mut::<TextField>(id))
            {
                // A field takes its validator when built, so a new model rebuilds it in place.
                if new_model {
                    *field = std::mem::take(field)
                        .with_validator(IntegerValidator::new(0, i64::from(limits[n])));
                }

                if typing != Some(FIELD_PARTS[n]) {
                    write_text(field, &channels[n].to_string());
                }
            }
        }

        if typing != Some(HEX_PART)
            && let Some(field) = self
                .parts
                .get(HEX_PART)
                .and_then(|id| cache.get_as_mut::<TextField>(id))
        {
            write_text(field, &hex(self.value));
        }

        let standard = STANDARD.iter().position(|(_, color)| *color == self.value);

        if let Some(palette) = self
            .parts
            .get(SWATCHES_PART)
            .and_then(|id| cache.get_as_mut::<ToolPalette>(id))
            && palette.selected() != standard
        {
            palette.set_selected(standard);
        }

        if std::mem::take(&mut self.recent_stale)
            && let Some(palette) = self
                .parts
                .get(RECENT_PART)
                .and_then(|id| cache.get_as_mut::<ToolPalette>(id))
        {
            palette.clear();

            for &color in &self.recent {
                palette.add_item(ToolItem::color(hex(color), color));
            }

            // Nothing to stop at with Tab until there is a color.
            palette.set_hidden(self.recent.is_empty());
        }
    }
}

/// Emits `ValueChanged` and posts [`ColorChanged`] for a well or a picker.
fn announce(id: WidgetId, color: Color, ctx: &mut EventCtx) {
    ctx.emit(Event::ValueChanged { id });
    ctx.post(EventTarget::ApplicationOnly, ColorChanged { id, color });
}

/// Writes a field's text if it is another one, so the caret stays where it is otherwise.
///
/// # Arguments
///
/// * `field` - The field.
/// * `text` - The text it must show.
pub(crate) fn write_text(field: &mut TextField, text: &str) {
    if field.text() != text {
        field.set_text(text);
        field.set_invalidated(true);
    }
}

/// Returns a palette of colors, laid out without lines so only the swatches show.
fn color_palette(bounds: Rect, columns: u32, cell: u32) -> ToolPalette {
    ToolPalette::new()
        .layout(ToolLayout::Grid { columns })
        .cell_size(cell)
        .lines(false)
        .at(bounds.x, bounds.y)
        .size(bounds.w, bounds.h)
}

impl Widget for ColorPicker {
    /// Returns the picker's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the picker's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the picker and, before the next frame, its parts.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `true` to enable it, `false` to disable it.
    fn set_enabled(&mut self, enabled: bool) {
        let mut state = self.state();

        state.set(VisualState::DISABLED, !enabled);
        self.set_state(state);
        self.request_arrange_parts();
    }

    /// Lists the widget's properties: the core properties, then `model` and `value`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        color_properties(self, self.model, self.value)
    }

    /// Sets a property by name; the widget's own, or else a core property.  `value` is the
    /// color chosen (`color` is the background), and `model` is the text `rgb` or `hsv`.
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
    /// Returns [`Error::Property`] if there is no such property, it is read only, or the value
    /// is the wrong kind or not a model.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "model" => {
                let model = expect_model(name, value)?;

                track(self, |w| w.set_model(model))
            }
            "value" => {
                let color = expect_color(name, value)?;

                track(self, |w| w.set_value(color))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A group whose value is the color in hexadecimal; the parts describe themselves.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group).with_value(hex(self.value))
    }

    /// Fills the background, which is transparent until set with `set_color`, and draws the
    /// labels and the color before and after.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the picker.
    fn paint(&self, p: &mut dyn Painter) {
        let width = self.get_size().w;
        let place = |rect: Rect| {
            if self.is_rtl() {
                mirror(rect, width)
            } else {
                rect
            }
        };
        let text = |p: &mut dyn Painter, bounds: Rect, points: u16, ink: Color, text: &str| {
            let style =
                TextStyle::new(Font::default().with_size(points), ink, TextJustify::Leading);

            paint::text(p, place(bounds), &style, ink, text, Truncate::End);
        };

        paint::fill(p, self.get_color());
        text(p, Rect::new(199, 9, 90, 16), 11, CAPTION_INK, "Recent");

        for (y, label) in (ROWS.0..).step_by(ROWS.1 as usize).zip(self.model.labels()) {
            text(
                p,
                Rect::new(LABEL_X, y, 14, ROW_HEIGHT),
                13,
                Color::BLACK,
                label,
            );
        }

        text(
            p,
            Rect::new(LABEL_X, HEX_BOUNDS.y, 34, ROW_HEIGHT),
            13,
            Color::BLACK,
            "Hex",
        );

        for (bounds, color, caption) in [
            (PREVIEWS[0], self.before, "before"),
            (PREVIEWS[1], self.value, "after"),
        ] {
            p.fill_rect(place(bounds), color);
            p.rect(place(bounds), Color::BLACK);
            text(
                p,
                Rect::new(bounds.x, bounds.y + 27, bounds.w - 1, 16),
                11,
                CAPTION_INK,
                caption,
            );
        }
    }

    /// Notices the focus leaving a slider or a field, which ends an edit.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `_ctx` - Unused: the work is done when the parts are synced.
    ///
    /// # Returns
    ///
    /// [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, _ctx: &mut EventCtx) -> Propagation {
        // The field's own `EditingFinished` for a lost focus does not reach its composite.
        if let Event::Engine(EngineEvent::FocusChanged {
            old: Some(old),
            new,
        }) = event
            && self.parts.contains(*old)
        {
            let focused = new.and_then(|id| self.parts.name_of(id));

            self.push(PickerRequest::Done {
                // The user may already be typing in the next field.
                focused: FIELD_PARTS
                    .into_iter()
                    .chain([HEX_PART])
                    .find(|name| Some(*name) == focused),
                remember: focused != Some(RECENT_PART),
            });
        }

        Propagation::Continue
    }

    /// Returns the picker as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the picker as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for ColorPicker {
    /// Creates the palettes, the sliders, and the fields.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut swatches = color_palette(SWATCHES_BOUNDS, 6, 30);

        for (name, color) in STANDARD {
            swatches.add_item(ToolItem::color(name, color));
        }

        parts.add(SWATCHES_PART, swatches);
        parts.add(
            RECENT_PART,
            color_palette(RECENT_BOUNDS, 4, 24).mode(ToolMode::Click),
        );

        for n in 0..3 {
            parts.add(SLIDER_PARTS[n], Slider::new(0.0, 255.0).step(1.0));
            parts.add(FIELD_PARTS[n], IntegerField::range(0, 255));
        }

        parts.add(HEX_PART, TextField::new().with_validator(HexValidator));
    }

    /// Returns the picker's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the picker's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Places the parts as in the mockup.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let mut placements = vec![
            (SWATCHES_PART, SWATCHES_BOUNDS),
            (RECENT_PART, RECENT_BOUNDS),
            (HEX_PART, HEX_BOUNDS),
        ];

        for (n, y) in (ROWS.0..).step_by(ROWS.1 as usize).take(3).enumerate() {
            // The slider is two pixels taller, which puts its track where the mockup has it.
            placements.push((
                SLIDER_PARTS[n],
                Rect::new(SLIDER_SPAN.0, y, SLIDER_SPAN.1, ROW_HEIGHT + 2),
            ));
            placements.push((
                FIELD_PARTS[n],
                Rect::new(FIELD_SPAN.0, y, FIELD_SPAN.1, ROW_HEIGHT),
            ));
        }

        placements
            .into_iter()
            .filter_map(|(name, rect)| self.parts.get(name).map(|id| (id, rect)))
            .collect()
    }

    /// Right to left, the labels are at the right.
    ///
    /// # Returns
    ///
    /// Always `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Notes what the user did with a part.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused: the color is announced when the parts are synced.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        let Some(name) = self.parts.name_of(part) else {
            return;
        };
        let channel = |names: [&str; 3]| names.iter().position(|n| *n == name);
        let request = match event {
            Event::SelectionChanged { .. } if name == SWATCHES_PART => PickerRequest::Swatch,
            Event::Activated { .. } if name == RECENT_PART => PickerRequest::Recent,
            Event::ValueChanged { .. } => match channel(SLIDER_PARTS) {
                Some(n) => PickerRequest::Slider(n),
                None => return,
            },
            Event::TextChanged { .. } => match channel(FIELD_PARTS) {
                Some(n) => PickerRequest::Field(n),
                None => PickerRequest::Hex,
            },
            Event::EditingFinished { .. } => PickerRequest::Done {
                focused: None,
                remember: true,
            },
            _ => return,
        };

        self.push(request);
    }

    /// Does what was asked since the last time, and shows the color in every part.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Emits `ValueChanged` and posts [`ColorChanged`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let names = [SWATCHES_PART, RECENT_PART, HEX_PART]
            .into_iter()
            .chain(SLIDER_PARTS)
            .chain(FIELD_PARTS);

        enable_parts(cache, &self.parts, names, self.is_enabled());

        if std::mem::take(&mut self.stale) {
            self.write_parts(cache, None);
        }

        let color = self.value;

        for request in std::mem::take(&mut self.requests) {
            let typing = self.apply(cache, ctx, request);

            // Before the next request, which reads parts that must be up to date.
            self.write_parts(cache, typing);
        }

        if self.value != color
            && let Some(well) = self.well.and_then(|id| cache.get_as_mut::<ColorWell>(id))
        {
            well.picked = Some(self.value);
            well.request_arrange_parts();
        }
    }
}

/// The face of a color well: a white button with the color inside its border.
#[derive(Debug)]
struct WellButton {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The color shown.
    color: Color,
    /// Whether the picker is open, which turns the button black.
    open: bool,
}

impl WellButton {
    /// Creates a button that can take the focus.
    fn new(color: Color) -> Self {
        let mut core = WidgetCore::new(point(0, 0), WELL_SIZE);

        // Set the mask first: adding a controller ORs in its own classes.
        core.set_event_mask(EventMask::KEYBOARD);
        core.add_controller(ClickController::new());

        let mut button = Self {
            core,
            color,
            open: false,
        };

        button.set_color(Color::WHITE);
        button.set_behavior(Behavior::FOCUSABLE);
        button
    }

    /// Returns whether the button is drawn black: its picker is open, it is pressed, or a color
    /// is dragged over it.
    fn is_dark(&self) -> bool {
        self.open
            || self
                .state()
                .intersects(VisualState::PRESSED | VisualState::DRAG_OVER)
    }

    /// Emits `Clicked`.
    fn click(&self, ctx: &mut EventCtx) {
        ctx.emit(Event::Clicked {
            id: self.get_id(),
            button: MouseButton::Left,
            count: 1,
        });
    }
}

impl Widget for WellButton {
    /// Returns the button's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the button's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Returns whether the focus outline, which is around the color, must be white.
    ///
    /// # Returns
    ///
    /// `true` while the button is black.
    fn focus_on_dark(&self) -> bool {
        self.is_dark()
    }

    /// Describes the button to a screen reader.
    ///
    /// # Returns
    ///
    /// A button whose value is the color in hexadecimal.
    fn accessibility(&self) -> AccessInfo {
        let mut info = AccessInfo::of(self, Role::Button)
            .with_name("Color")
            .with_value(hex(self.color));

        info.actions |= AccessActions::CLICK;
        info
    }

    /// Draws the border and, inside a white gap, the color; the gap is black while the picker
    /// is open.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the button.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let (background, _) = paint::pressed_colors(self.is_dark(), self.get_color(), Color::BLACK);

        paint::fill(p, background);
        paint::border(p, bounds, Color::BLACK, 1);

        if let Some(inside) = paint::inset_rect(bounds, WELL_INSET) {
            p.fill_rect(inside, self.color);
        }
    }

    /// Clicks on Space and Return, and feeds the click controller.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Emits `Clicked`.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys and pointer buttons it uses.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::KeyPressed {
                key: Key::Char(' ') | Key::Return | Key::KpEnter,
                modifiers,
                repeat: false,
                ..
            } if !modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) => {
                self.click(ctx);
                Propagation::Stop
            }
            Event::PointerPressed { .. } | Event::PointerReleased { .. } => {
                self.feed_controllers(event, ctx);
                Propagation::Stop
            }
            _ => self.feed_controllers(event, ctx),
        }
    }

    /// Emits `Clicked` when the mouse button is released inside.  A press that becomes a drag
    /// is never released here.
    ///
    /// # Arguments
    ///
    /// * `event` - What the controller reported.
    /// * `ctx` - Emits `Clicked`.
    ///
    /// # Returns
    ///
    /// Always [`Propagation::Continue`].
    fn on_controller_event(&mut self, event: &ControllerEvent, ctx: &mut EventCtx) -> Propagation {
        if matches!(event, ControllerEvent::Clicked { .. }) {
            self.click(ctx);
        }

        Propagation::Continue
    }
}

/// A button filled with a color, which opens a [`ColorPicker`] to change it.  See the
/// [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod::color::Color;
/// use pushrod_extra_widgets::color_picker::{ColorModel, ColorWell};
///
/// let fill = ColorWell::new(Color::RGB(70, 120, 70)).model(ColorModel::Hsv).at(54, 12);
///
/// assert_eq!(fill.get_value(), Color::RGB(70, 120, 70));
/// ```
#[derive(Debug)]
pub struct ColorWell {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The button and the popover.
    parts: PartList,
    /// The picker, inside the popover.
    picker: Option<WidgetId>,
    /// The color.
    value: Color,
    /// What the picker's sliders set.
    model: ColorModel,
    /// Whether the color or the model was set from outside the picker, which must be told.
    stale: bool,
    /// The color the user chose in the picker since the last sync.
    picked: Option<Color>,
    /// Whether the button was clicked since the last sync.
    clicked: bool,
    /// The color a drag carries, shared with the drag source; `None` while disabled.
    dragged: Rc<Cell<Option<Color>>>,
}

impl ColorWell {
    /// Creates a well, 46 by 28 pixels at the upper left-hand corner of its parent, whose picker
    /// has red, green, and blue sliders.
    ///
    /// # Arguments
    ///
    /// * `color` - The color to start with.
    ///
    /// # Returns
    ///
    /// The new color well.
    pub fn new(color: Color) -> Self {
        let mut core = WidgetCore::new(point(0, 0), WELL_SIZE);

        // The popover closing.
        core.set_event_mask(EventMask::ENGINE);

        Self {
            core,
            parts: PartList::new(),
            picker: None,
            value: opaque(color),
            model: ColorModel::default(),
            stale: true,
            picked: None,
            clicked: false,
            dragged: Rc::new(Cell::new(None)),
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
    /// The color well, for chaining.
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
    /// The color well, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets what the picker's sliders set.
    ///
    /// # Arguments
    ///
    /// * `model` - Red, green, and blue, or hue, saturation, and value.
    ///
    /// # Returns
    ///
    /// The color well, for chaining.
    #[must_use]
    pub fn model(mut self, model: ColorModel) -> Self {
        self.set_model(model);
        self
    }

    /// Returns the color.
    ///
    /// # Returns
    ///
    /// The color, always opaque.
    pub fn get_value(&self) -> Color {
        self.value
    }

    /// Sets the color, in the picker too.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `color` - The color.
    pub fn set_value(&mut self, color: Color) {
        let color = opaque(color);

        // Setting the color a callback was just given must not restart the picker.
        if self.value != color {
            self.value = color;
            self.picked = None;
            self.changed();
        }
    }

    /// Returns what the picker's sliders set.
    ///
    /// # Returns
    ///
    /// The model.
    pub fn get_model(&self) -> ColorModel {
        self.model
    }

    /// Changes what the picker's sliders set.  The color stays the same.
    ///
    /// # Arguments
    ///
    /// * `model` - Red, green, and blue, or hue, saturation, and value.
    pub fn set_model(&mut self, model: ColorModel) {
        self.model = model;
        self.changed();
    }

    /// Returns the picker in the popover, to read or set its recent colors.
    ///
    /// # Returns
    ///
    /// The [`ColorPicker`]'s ID, or `None` before the well is added to a window.
    pub fn picker(&self) -> Option<WidgetId> {
        self.picker
    }

    /// Asks for the button and the picker to be brought up to date.
    fn changed(&mut self) {
        self.stale = true;
        self.request_arrange_parts();
    }

    /// Takes a color the user picked or dropped, and announces it if it is another one.
    fn user_value(&mut self, color: Color, ctx: &mut EventCtx) {
        if self.value != color {
            self.value = color;
            self.request_arrange_parts();
            announce(self.get_id(), color, ctx);
        }
    }

    /// Ties the parts together the first time they are synced: the popover to the button, the
    /// picker to the well, and the button to drag and drop.
    fn finish_parts(&mut self, cache: &mut WidgetCache) {
        if self.picker.is_some() {
            return;
        }

        let (Some(button), Some(popover)) =
            (self.parts.get(BUTTON_PART), self.parts.get(POPOVER_PART))
        else {
            return;
        };

        self.picker = cache.get_as_mut::<Popover>(popover).and_then(|p| {
            p.set_anchor(button);
            p.content()
        });

        if let Some(picker) = self
            .picker
            .and_then(|id| cache.get_as_mut::<ColorPicker>(id))
        {
            picker.well = Some(self.get_id());
        }

        let dragged = Rc::clone(&self.dragged);

        cache.set_drag_source(
            button,
            DragSource::new(move || match dragged.get() {
                Some(color) => DragPayload::new(color),
                None => DragPayload::new(()),
            }),
        );
        cache.set_drop_target(button, DropTarget::new().accepts::<Color>());
    }

    /// Opens the picker, or closes it if it is open.
    fn toggle(&mut self, cache: &mut WidgetCache) {
        let (Some(button), Some(popover)) =
            (self.parts.get(BUTTON_PART), self.parts.get(POPOVER_PART))
        else {
            return;
        };

        if cache.is_popup_open(popover) {
            Popover::close(cache, popover);
            return;
        }

        // The color now is the one the picker shows as "before".
        if let Some(picker) = self
            .picker
            .and_then(|id| cache.get_as_mut::<ColorPicker>(id))
        {
            picker.set_value(self.value);
        }

        Popover::open_from_part(cache, popover, self, button, POPOVER_OUTSET);
    }
}

impl Widget for ColorWell {
    /// Returns the well's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the well's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the well and, before the next frame, its button; a disabled well
    /// closes its picker.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `true` to enable it, `false` to disable it.
    fn set_enabled(&mut self, enabled: bool) {
        let mut state = self.state();

        state.set(VisualState::DISABLED, !enabled);
        self.set_state(state);
        self.request_arrange_parts();
    }

    /// Lists the widget's properties: the core properties, then `model` and `value`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        color_properties(self, self.model, self.value)
    }

    /// Sets a property by name; the widget's own, or else a core property.  `value` is the
    /// color in the well (`color` is the background), and `model` is the text `rgb` or `hsv`.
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
    /// Returns [`Error::Property`] if there is no such property, it is read only, or the value
    /// is the wrong kind or not a model.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "model" => {
                let model = expect_model(name, value)?;

                track(self, |w| w.set_model(model))
            }
            "value" => {
                let color = expect_color(name, value)?;

                track(self, |w| w.set_value(color))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A group whose value is the color in hexadecimal; the parts describe themselves.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group).with_value(hex(self.value))
    }

    /// Fills the background, which the button covers.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the well.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, self.get_color());
    }

    /// Notices the popover closing, which turns the button white again.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `_ctx` - Unused: the button is changed when the parts are synced.
    ///
    /// # Returns
    ///
    /// [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, _ctx: &mut EventCtx) -> Propagation {
        if let Event::Engine(EngineEvent::MenuClosed { id }) = event
            && Some(*id) == self.parts.get(POPOVER_PART)
        {
            self.request_arrange_parts();
        }

        Propagation::Continue
    }

    /// Returns the well as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the well as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for ColorWell {
    /// Creates the button and the closed popover with its picker.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut picker = ColorPicker::new(self.value).model(self.model);

        picker.set_color(Color::WHITE);
        parts.add(BUTTON_PART, WellButton::new(self.value));
        parts.add(
            POPOVER_PART,
            // The picker, inside the panel's one-pixel border.
            Popover::new(Box::new(picker)).size(PICKER_SIZE.w + 2, PICKER_SIZE.h + 2 + NOTCH),
        );
    }

    /// Returns the well's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the well's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Makes the button as large as the well.  The popover is placed when it opens.
    ///
    /// # Returns
    ///
    /// The button and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let bounds = self.get_size();

        self.parts
            .get(BUTTON_PART)
            .map(|button| (button, Rect::new(0, 0, bounds.w, bounds.h)))
            .into_iter()
            .collect()
    }

    /// Notes a click on the button, and takes a color dropped on it.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `ctx` - Emits `ValueChanged` and posts [`ColorChanged`].
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        if !self.is_enabled() || self.parts.name_of(part) != Some(BUTTON_PART) {
            return;
        }

        match event {
            Event::Clicked { .. } => {
                self.clicked = true;
                self.request_arrange_parts();
            }
            Event::Dropped { payload, .. } => {
                if let Some(&color) = payload.get::<Color>() {
                    // The picker, if open, did not choose this one.
                    self.stale = true;
                    self.picked = None;
                    self.user_value(opaque(color), ctx);
                }
            }
            _ => {}
        }
    }

    /// Opens or closes the picker after a click, and brings the button and the picker up to
    /// date.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Emits `ValueChanged` and posts [`ColorChanged`] for a color chosen in the picker.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        self.finish_parts(cache);

        if let Some(color) = self.picked.take() {
            self.user_value(color, ctx);
        }

        let enabled = self.is_enabled();

        enable_parts(cache, &self.parts, [BUTTON_PART], enabled);
        self.dragged.set(enabled.then_some(self.value));

        if std::mem::take(&mut self.stale)
            && let Some(picker) = self
                .picker
                .and_then(|id| cache.get_as_mut::<ColorPicker>(id))
        {
            if picker.get_model() != self.model {
                picker.set_model(self.model);
            }

            if picker.get_value() != self.value {
                picker.set_value(self.value);
            }
        }

        if std::mem::take(&mut self.clicked) && enabled {
            self.toggle(cache);
        }

        let Some(popover) = self.parts.get(POPOVER_PART) else {
            return;
        };

        if !enabled {
            Popover::close(cache, popover);
        }

        let open = cache.is_popup_open(popover);
        // As in the mockup, an open well shows the color from before until its picker closes.
        let color = self
            .picker
            .filter(|_| open)
            .and_then(|id| cache.get_as::<ColorPicker>(id))
            .map_or(self.value, |picker| picker.before);

        if let Some(button) = self
            .parts
            .get(BUTTON_PART)
            .and_then(|id| cache.get_as_mut::<WellButton>(id))
            && (button.open, button.color) != (open, color)
        {
            button.open = open;
            button.color = color;
            button.set_invalidated(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_matches_known_colors() {
        for (color, hsv) in [
            (Color::RGB(255, 0, 0), [0.0, 100.0, 100.0]),
            (Color::RGB(255, 255, 0), [60.0, 100.0, 100.0]),
            (Color::RGB(0, 255, 0), [120.0, 100.0, 100.0]),
            (Color::RGB(0, 0, 255), [240.0, 100.0, 100.0]),
            (Color::RGB(255, 0, 255), [300.0, 100.0, 100.0]),
            (Color::WHITE, [0.0, 0.0, 100.0]),
            (Color::BLACK, [0.0, 0.0, 0.0]),
        ] {
            assert_eq!(Hsv::of(color).0, hsv, "{color:?}");
        }
    }

    #[test]
    fn every_color_survives_the_trip_through_hsv() {
        for r in (0..=255).step_by(5) {
            for g in (0..=255).step_by(5) {
                for b in (0..=255).step_by(5) {
                    let color = Color::RGB(r, g, b);

                    assert_eq!(Hsv::of(color).color(), color);
                }
            }
        }
    }

    #[test]
    fn gray_keeps_the_hue_and_black_the_saturation() {
        let blue = Hsv::of(Color::RGB(0, 0, 255));

        assert_eq!(blue.moved_to(Color::WHITE).0, [240.0, 0.0, 100.0]);
        assert_eq!(blue.moved_to(Color::BLACK).0, [240.0, 100.0, 0.0]);
    }

    #[test]
    fn the_hex_field_takes_six_digits_with_or_without_a_mark() {
        for (text, validity) in [
            ("#3250A0", Validity::Valid),
            ("3250a0", Validity::Valid),
            ("", Validity::Intermediate),
            ("#32", Validity::Intermediate),
            ("#3250A0F", Validity::Invalid),
            ("3#", Validity::Invalid),
            ("blue", Validity::Invalid),
        ] {
            assert_eq!(HexValidator.validate(text), validity, "{text}");
        }
    }

    #[test]
    fn recent_colors_are_kept_once_and_the_oldest_leaves() {
        let gray = |n: u8| Color::RGB(n, n, n);
        let picker = ColorPicker::new(Color::BLACK).recent((0..10).chain([5]).map(gray));

        assert_eq!(
            picker.get_recent(),
            (2..10).map(gray).collect::<Vec<_>>().as_slice()
        );
    }

    #[test]
    fn the_color_is_always_opaque() {
        let clear = Color::RGBA(1, 2, 3, 4);

        assert_eq!(ColorPicker::new(clear).get_value(), Color::RGB(1, 2, 3));
        assert_eq!(ColorWell::new(clear).get_value(), Color::RGB(1, 2, 3));
    }
}
