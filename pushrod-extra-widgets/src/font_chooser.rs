// Font Button and Font Chooser Widgets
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

//! # Font button and font chooser
//!
//! A button that shows a font's name in that font and opens a chooser, and the chooser itself.
//!
//! ```text
//!   ┌────────────────┐
//!   │ Sans 11        │
//!   └───────▲────────┘
//!  ┌────────┴──────────────────────────────┐
//!  │ [Filter families ]  Style      Size   │
//!  │ ┌──────────────┬─┐ ┌────────┐ [14   ] │
//!  │ │ Mono         │▲│ │Regular │ ┌─────┐ │
//!  │ │ Sans         │ │ │Italic  │ │ 10  │ │
//!  │ │ Serif        │ │ │Bold    │ │ 11  │ │
//!  │ │ Slab         │▼│ └────────┘ │ 12  │ │
//!  │ └──────────────┴─┘            └─────┘ │
//!  │ ┌───────────────────────────────────┐ │
//!  │ │ The quick brown fox               │ │
//!  │ └───────────────────────────────────┘ │
//!  └───────────────────────────────────────┘
//! ```
//!
//! [`FontChooser`] is a [`Composite`] of a field that filters the families (the `filter` part);
//! three [`ListView`]s, for the family (`families`), the style (`styles`), and common sizes
//! (`sizes`); a field for any other size (`size`); and a line of text in the chosen font, which
//! the user can edit (`preview`).  Place it in a window or a modal dialog.
//!
//! [`FontButton`] is a button (the `button` part) that opens a chooser in a [`Popover`]
//! (`popover`).  While the chooser is open the button keeps showing the font from before.
//!
//! # Where the families come from
//!
//! The lists show the families registered with the engine.  A widget can't reach the engine, so
//! give it the engine's fonts with `.fonts(engine.fonts())`; without them it knows only the
//! built-in font.  Families registered later are listed the next time a font button is opened.
//!
//! # Mouse and keyboard
//!
//! | Input | What happens |
//! |---|---|
//! | Click a font button, or press Space or Return on it | opens its chooser, or closes it |
//! | Escape, or press outside | closes the chooser and keeps the font |
//! | Type in the filter | lists only the families with that text in their name, in any case |
//! | Click a row, or use the arrow, page, Home, and End keys or type a name in a list | chooses a family, a style, or a size |
//! | Type in the size field | changes the size, from 1 to 288 points, as the number is typed |
//! | Return, or leave the size field | puts back the size if the field was left empty |
//! | Type in the preview | changes the sample text only |
//!
//! # Events
//!
//! Each time the user chooses a family, a style, or a size, the widget emits `ValueChanged`, for
//! `Engine::on_value_change`, and posts [`FontChanged`], whose callback
//! ([`FontChooserCallbacks::on_font_change`]) gets the font.  A chooser inside a font button
//! leaves both to the button.  Changing the font from code emits nothing.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Closed
//!     Closed --> Open: click, Space, or Return (PopoverOpened)
//!     Open --> Open: choose a family, style, or size (FontChanged)
//!     Open --> Closed: click, Escape, or outside press (PopoverClosed)
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::font::Font;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::font_chooser::{FontButton, FontChooserCallbacks};
//!
//! let mut engine: Engine<Font> = Engine::new(size(480, 300), 30);
//! let button = FontButton::new(Font::default()).fonts(engine.fonts()).at(56, 12);
//! let body = engine.add_widget(button);
//!
//! engine.on_font_change(body, |chosen, _ui, _id, font| *chosen = font);
//!
//! let button = engine.widgets().get_as::<FontButton>(body).unwrap();
//!
//! assert_eq!(button.get_value().size(), 14);
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::appearance::StateStyle;
use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{
    EngineEvent, Event, EventCtx, EventKind, EventMask, EventTarget, Propagation,
};
use pushrod::font::{DEFAULT_SIZE, Font, FontRegistry};
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::layout::direction::mirror;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_int, expect_text, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::list_view::{ListView, RowStyle, VecModel};
use pushrod_widgets::text_field::validate::Validity;
use pushrod_widgets::text_field::{IntegerField, TextField};

use crate::color_picker::{enable_parts, write_text};
use crate::popover::{NOTCH, Popover};

/// The name of the field that filters the families.
const FILTER_PART: &str = "filter";

/// The name of the list of families.
const FAMILIES_PART: &str = "families";

/// The name of the list of styles.
const STYLES_PART: &str = "styles";

/// The name of the size field.
const SIZE_PART: &str = "size";

/// The name of the list of common sizes.
const SIZES_PART: &str = "sizes";

/// The name of the field with the sample text.
const PREVIEW_PART: &str = "preview";

/// The name of a font button's button part.
const BUTTON_PART: &str = "button";

/// The name of a font button's popover part.
const POPOVER_PART: &str = "popover";

/// The properties a font button and a chooser have besides the core ones.
pub(crate) const PROPERTY_NAMES: [&str; 3] = ["font_family", "font_size", "font_style"];

/// The styles listed, and their names, in the mockup's order.
const STYLES: [(&str, FontStyle); 3] = [
    ("Regular", FontStyle::NORMAL),
    ("Italic", FontStyle::ITALIC),
    ("Bold", FontStyle::BOLD),
];

/// The common sizes listed, in points, as in the mockup.
const SIZES: [u16; 4] = [10, 11, 12, 14];

/// The largest size the size field takes, in points: four inches.
const MAX_SIZE: u16 = 288;

/// The sample text the preview starts with.
const SAMPLE: &str = "The quick brown fox";

/// The size of a font button made by [`FontButton::new`], as in the mockup.
const BUTTON_SIZE: Size = Size { w: 150, h: 28 };

/// The size of the name on a font button, whatever the font's own size, in points.
const NAME_SIZE: u16 = 13;

/// The room between a font button's edge and its text, less the border.
const NAME_INSET: u8 = 7;

/// The size of a chooser, which is also the inside of a font button's popover.
const CHOOSER_SIZE: Size = Size { w: 434, h: 226 };

/// How far a font button's popover reaches past the button's leading edge, as in the mockup.
const POPOVER_OUTSET: i32 = 36;

/// Where each part goes.  A field is two pixels larger than its box, for its focus ring.
const PLACES: [(&str, Rect); 6] = [
    (
        FILTER_PART,
        Rect {
            x: 11,
            y: 9,
            w: 204,
            h: 26,
        },
    ),
    (
        FAMILIES_PART,
        Rect {
            x: 13,
            y: 41,
            w: 200,
            h: 82,
        },
    ),
    (
        STYLES_PART,
        Rect {
            x: 229,
            y: 27,
            w: 110,
            h: 62,
        },
    ),
    (
        SIZE_PART,
        Rect {
            x: 349,
            y: 25,
            w: 74,
            h: 26,
        },
    ),
    (
        SIZES_PART,
        Rect {
            x: 351,
            y: 53,
            w: 70,
            h: 82,
        },
    ),
    // Inside the box the chooser draws, so the text starts ten pixels in as in the mockup.
    (
        PREVIEW_PART,
        Rect {
            x: 17,
            y: 143,
            w: 400,
            h: 64,
        },
    ),
];

/// The box around the preview.
const PREVIEW_BOX: Rect = Rect {
    x: 13,
    y: 139,
    w: 408,
    h: 72,
};

/// The captions over the styles and the sizes.
const CAPTIONS: [(&str, Rect); 2] = [
    (
        "Style",
        Rect {
            x: 229,
            y: 11,
            w: 110,
            h: 16,
        },
    ),
    (
        "Size",
        Rect {
            x: 351,
            y: 11,
            w: 70,
            h: 16,
        },
    ),
];

/// The color of the captions.
const CAPTION_INK: Color = Color::RGB(90, 90, 90);

/// The events a font button and a chooser emit, for the registry.
pub(crate) const FONT_CHOOSER_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "FontChanged",
        "The user chose a family, a style, or a size.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("font", "Font"),
        ],
    )
    .default_event()
    .with_callback("on_font_change"),
    EventInfo::new(
        "ValueChanged",
        "The user chose a family, a style, or a size.",
        EventKind::ValueChanged,
        &[PayloadField::new("id", "WidgetId")],
    )
    .with_callback("on_value_change"),
];

/// Payload of the custom event posted when the user changes the font of a [`FontButton`] or a
/// [`FontChooser`].  Receive it with [`FontChooserCallbacks::on_font_change`], or with
/// `Engine::on_custom::<FontChanged, _>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontChanged {
    /// The font button or chooser.
    pub id: WidgetId,
    /// The font chosen.
    pub font: Font,
}

/// Registers font button and font chooser callbacks, which get the font, on an [`Engine`].
pub trait FontChooserCallbacks<S> {
    /// Registers a callback that runs each time the user chooses a family, a style, or a size.
    ///
    /// # Arguments
    ///
    /// * `id` - The [`FontButton`] or [`FontChooser`].
    /// * `callback` - Called with the application state, a [`Ui`] handle, the widget's ID, and
    ///   the font.
    fn on_font_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, Font) + 'static;
}

impl<S: 'static> FontChooserCallbacks<S> for Engine<S> {
    /// See [`FontChooserCallbacks::on_font_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The font button or chooser.
    /// * `callback` - The callback.
    fn on_font_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, Font) + 'static,
    {
        self.on_custom::<FontChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.font.clone());
            }
        });
    }
}

/// Emits `ValueChanged` and posts [`FontChanged`] for a font button or a chooser.
fn announce(id: WidgetId, font: Font, ctx: &mut EventCtx) {
    ctx.emit(Event::ValueChanged { id });
    ctx.post(EventTarget::ApplicationOnly, FontChanged { id, font });
}

/// Returns only the flags of a style that `of` lists.
fn flags(style: FontStyle, of: [FontStyle; 2]) -> FontStyle {
    of.into_iter()
        .filter(|flag| style.contains(*flag))
        .fold(FontStyle::NORMAL, |all, flag| all | flag)
}

/// Returns whether a style is bold and italic, without the lines the chooser doesn't set.
fn emphasis(style: FontStyle) -> FontStyle {
    flags(style, [FontStyle::BOLD, FontStyle::ITALIC])
}

/// Returns a style's name: one of those listed, or `Bold Italic`, which only code can set.
///
/// # Arguments
///
/// * `style` - The style; an underline or a strikethrough is ignored.
///
/// # Returns
///
/// The name, such as `Bold`.
pub(crate) fn style_name(style: FontStyle) -> &'static str {
    let emphasis = emphasis(style);

    STYLES
        .iter()
        .find(|(_, style)| *style == emphasis)
        .map_or("Bold Italic", |(name, _)| name)
}

/// Reads a style's name, in any case.
fn style_from_name(name: &str) -> Option<FontStyle> {
    STYLES
        .into_iter()
        .chain([("Bold Italic", FontStyle::BOLD | FontStyle::ITALIC)])
        .find(|(known, _)| known.eq_ignore_ascii_case(name.trim()))
        .map(|(_, style)| style)
}

/// Returns a font with another emphasis; an underline or a strikethrough is kept.
fn with_emphasis(font: &Font, emphasis: FontStyle) -> Font {
    let lines = flags(
        font.style(),
        [FontStyle::UNDERLINE, FontStyle::STRIKETHROUGH],
    );

    font.with_style(emphasis | lines)
}

/// Returns a font's name as a font button shows it, such as `Serif Bold 14`.
fn describe(font: &Font, fonts: &FontRegistry) -> String {
    let family = fonts.resolve_family(font);

    match style_name(font.style()) {
        "Regular" => format!("{family} {}", font.size()),
        style => format!("{family} {style} {}", font.size()),
    }
}

/// Returns the style that draws text in a font, or in the default family if the font's own is
/// not registered.
fn drawn_in(font: &Font, fonts: &FontRegistry) -> StateStyle {
    let font = if fonts.source(font).is_some() {
        font.clone()
    } else {
        Font::new("", font.size(), font.style())
    };

    StateStyle::default().with_font(TextStyle::new(font, Color::BLACK, TextJustify::Leading))
}

/// Lists the properties of a font button or a chooser: the core properties, then the font's
/// family, size, and style.
fn font_properties(widget: &dyn Widget, font: &Font) -> Vec<Property> {
    let mut list = core_properties(widget);

    list.push(Property::text("font_family", font.family()));
    list.push(Property::int("font_size", i64::from(font.size())));
    list.push(Property::text(
        "font_style",
        style_name(font.style()).to_ascii_lowercase(),
    ));
    list
}

/// Reads one of [`PROPERTY_NAMES`] into a font.
///
/// # Arguments
///
/// * `font` - The font to start from.
/// * `name` - The property name.
/// * `value` - The property's new value.
///
/// # Returns
///
/// The font with the property changed, or `None` for any other property.
///
/// # Errors
///
/// Returns [`Error::Property`] if the value is the wrong kind, out of range, or not a style.
pub(crate) fn font_with_property(
    font: &Font,
    name: &str,
    value: &PropertyValue,
) -> Result<Option<Font>> {
    Ok(Some(match name {
        "font_family" => Font::new(expect_text(name, value)?, font.size(), font.style()),
        "font_size" => {
            let points = u16::try_from(expect_int(name, value)?)
                .ok()
                .filter(|points| (1..=MAX_SIZE).contains(points))
                .ok_or_else(|| Error::property(name, "must be from 1 to 288"))?;

            font.with_size(points)
        }
        "font_style" => {
            let style = style_from_name(expect_text(name, value)?).ok_or_else(|| {
                Error::property(name, "must be regular, italic, bold, or bold italic")
            })?;

            with_emphasis(font, style)
        }
        _ => return Ok(None),
    }))
}

/// What a chooser has to do the next time its parts are synced (when it can reach them).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChooserRequest {
    /// Read the filter.
    Filter,
    /// Take the family selected.
    Family,
    /// Take the style selected.
    Style,
    /// Take the common size selected.
    Size,
    /// Read the size field while the user types.
    TypedSize,
    /// The user is done with the size field: put back an unfinished size.
    Done,
}

/// A panel for choosing a font.  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod::color::FontStyle;
/// use pushrod::font::{Font, FontRegistry};
/// use pushrod_extra_widgets::font_chooser::FontChooser;
///
/// // In an application, the engine's: `engine.fonts()`.
/// let fonts = FontRegistry::new();
/// let chooser = FontChooser::new(Font::new("Open Sans", 12, FontStyle::BOLD))
///     .fonts(&fonts)
///     .at(20, 50);
///
/// assert_eq!(chooser.get_value().size(), 12);
/// ```
#[derive(Debug)]
pub struct FontChooser {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The fields and lists.
    parts: PartList,
    /// The font.
    value: Font,
    /// The font the user started from.
    before: Font,
    /// The fonts to choose from.
    fonts: FontRegistry,
    /// The text the families listed have in their names.
    filter: String,
    /// The families listed, shared with the list, which draws each in its own face.
    listed: Rc<RefCell<Vec<String>>>,
    /// Whether the parts must show the font again, after a change from code.
    stale: bool,
    /// Whether the filter must be emptied, for a chooser that opens again.
    restarted: bool,
    /// What to do at the next sync.
    requests: Vec<ChooserRequest>,
    /// The font button the chooser belongs to, which announces the font in its place.
    button: Option<WidgetId>,
}

impl FontChooser {
    /// Creates a chooser that knows only the built-in font, 434 by 226 pixels at the upper
    /// left-hand corner of its parent.  Give it the application's fonts with
    /// [`FontChooser::fonts`].
    ///
    /// # Arguments
    ///
    /// * `font` - The font to start with.
    ///
    /// # Returns
    ///
    /// The new font chooser.
    pub fn new(font: Font) -> Self {
        let mut core = WidgetCore::new(point(0, 0), CHOOSER_SIZE);

        // The focus leaving the size field.
        core.set_event_mask(EventMask::ENGINE);

        Self {
            core,
            parts: PartList::new(),
            before: font.clone(),
            value: font,
            fonts: FontRegistry::new(),
            filter: String::new(),
            listed: Rc::default(),
            stale: true,
            restarted: false,
            requests: Vec::new(),
            button: None,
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
    /// The font chooser, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the fonts to choose from.
    ///
    /// # Arguments
    ///
    /// * `fonts` - The registry whose families are listed: the engine's, `engine.fonts()`.
    ///
    /// # Returns
    ///
    /// The font chooser, for chaining.
    #[must_use]
    pub fn fonts(mut self, fonts: &FontRegistry) -> Self {
        self.set_fonts(fonts);
        self
    }

    /// Changes the fonts to choose from.  The font chosen stays the same, even if its family is
    /// not among them.  Call it again to list families registered since.
    ///
    /// # Arguments
    ///
    /// * `fonts` - The registry whose families are listed: the engine's, `engine.fonts()`.
    pub fn set_fonts(&mut self, fonts: &FontRegistry) {
        self.fonts = fonts.clone();
        self.changed();
    }

    /// Returns the font.
    ///
    /// # Returns
    ///
    /// The font chosen.  An empty family, which only code can set, is the engine's default one.
    pub fn get_value(&self) -> &Font {
        &self.value
    }

    /// Sets the font, and selects it in the lists.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `font` - The font.
    pub fn set_value(&mut self, font: Font) {
        self.before = font.clone();
        self.value = font;
        // What was typed or clicked before this no longer counts.
        self.requests
            .retain(|request| *request == ChooserRequest::Filter);
        self.changed();
    }

    /// Starts again from a font, listing every family: the chooser is about to be opened.
    fn restart(&mut self, font: Font) {
        self.requests.clear();
        self.restarted = true;
        self.set_value(font);
    }

    /// Asks for the parts to show the font again.
    fn changed(&mut self) {
        self.stale = true;
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Records a request and asks for a sync.
    fn push(&mut self, request: ChooserRequest) {
        self.requests.push(request);
        self.request_arrange_parts();
    }

    /// Takes a font the user chose, and announces it if it is another one.
    fn user_value(&mut self, font: Font, ctx: &mut EventCtx) {
        if self.value == font {
            return;
        }

        self.value = font;

        // The font button announces it instead: see `sync_parts`.
        if self.button.is_none() {
            announce(self.get_id(), self.value.clone(), ctx);
        }
    }

    /// Returns a part as its widget type.
    fn part_as<'a, W: Widget>(&self, cache: &'a WidgetCache, name: &str) -> Option<&'a W> {
        cache.get_as::<W>(self.parts.get(name)?)
    }

    /// Returns a part as its widget type, for modification.
    fn part_mut<'a, W: Widget>(&self, cache: &'a mut WidgetCache, name: &str) -> Option<&'a mut W> {
        cache.get_as_mut::<W>(self.parts.get(name)?)
    }

    /// Returns the row selected in one of the lists.
    fn selected(&self, cache: &WidgetCache, list: &str) -> Option<usize> {
        self.part_as::<ListView>(cache, list)?
            .selected_rows()
            .first()
            .copied()
    }

    /// Does one request.
    fn apply(&mut self, cache: &WidgetCache, ctx: &mut EventCtx, request: ChooserRequest) {
        match request {
            ChooserRequest::Filter => {
                if let Some(field) = self.part_as::<TextField>(cache, FILTER_PART) {
                    self.filter = field.text();
                }
            }
            ChooserRequest::Family => {
                let family = self
                    .selected(cache, FAMILIES_PART)
                    .and_then(|row| self.listed.borrow().get(row).cloned());

                // The default family, chosen by its name, is no change.
                if let Some(family) = family
                    && family != self.fonts.resolve_family(&self.value)
                {
                    let font = Font::new(&family, self.value.size(), self.value.style());

                    self.user_value(font, ctx);
                }
            }
            ChooserRequest::Style => {
                if let Some((_, style)) = self
                    .selected(cache, STYLES_PART)
                    .and_then(|row| STYLES.get(row))
                {
                    self.user_value(with_emphasis(&self.value, *style), ctx);
                }
            }
            ChooserRequest::Size => {
                if let Some(points) = self
                    .selected(cache, SIZES_PART)
                    .and_then(|row| SIZES.get(row))
                {
                    self.user_value(self.value.with_size(*points), ctx);
                }
            }
            ChooserRequest::TypedSize => {
                if let Some(points) = self
                    .part_as::<TextField>(cache, SIZE_PART)
                    .filter(|field| field.validity() == Validity::Valid)
                    .and_then(TextField::value_i64)
                    .and_then(|points| u16::try_from(points).ok())
                {
                    self.user_value(self.value.with_size(points), ctx);
                }
            }
            ChooserRequest::Done => {}
        }
    }

    /// Lists the families the filter lets through, if they are others than those listed.
    fn write_families(&self, cache: &mut WidgetCache) {
        let wanted = self.filter.trim().to_lowercase();
        let mut families = self.fonts.families();

        families.retain(|family| family.to_lowercase().contains(&wanted));

        if *self.listed.borrow() == families {
            return;
        }

        self.listed.replace(families.clone());

        if let Some(model) = self
            .part_mut::<ListView>(cache, FAMILIES_PART)
            .and_then(ListView::model_mut::<VecModel>)
        {
            model.reset(families);
        }

        // The list must know its new rows before one is selected and scrolled to.  Arranging
        // fails only when the list is gone.
        if let Some(list) = self.parts.get(FAMILIES_PART) {
            let _ = cache.arrange_parts(list);
        }
    }

    /// Selects a row of a list, or none.
    fn write_row(&self, cache: &mut WidgetCache, list: &str, row: Option<usize>) {
        if self.selected(cache, list) != row
            && let Some(list) = self.part_mut::<ListView>(cache, list)
        {
            match row {
                Some(row) => list.select(row),
                None => list.clear_selection(),
            }
        }
    }

    /// Shows the font in every part, except the size field while it is being typed in.
    fn write_parts(&self, cache: &mut WidgetCache, typing: bool) {
        self.write_families(cache);

        let family = self.fonts.resolve_family(&self.value);
        let family = self.listed.borrow().iter().position(|name| *name == family);
        let emphasis = emphasis(self.value.style());

        self.write_row(cache, FAMILIES_PART, family);
        self.write_row(
            cache,
            STYLES_PART,
            STYLES.iter().position(|(_, style)| *style == emphasis),
        );
        self.write_row(
            cache,
            SIZES_PART,
            SIZES.iter().position(|points| *points == self.value.size()),
        );

        if !typing && let Some(field) = self.part_mut::<TextField>(cache, SIZE_PART) {
            write_text(field, &self.value.size().to_string());
        }

        if let Some(preview) = self.part_mut::<TextField>(cache, PREVIEW_PART) {
            // The chooser draws the box, larger than the field.
            preview.set_style(
                VisualState::empty(),
                drawn_in(&self.value, &self.fonts).with_border_width(0),
            );
        }
    }
}

impl Widget for FontChooser {
    /// Returns the chooser's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the chooser's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the chooser and, before the next frame, its parts.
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

    /// Lists the widget's properties: the core properties, then `font_family`, `font_size`, and
    /// `font_style`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        font_properties(self, &self.value)
    }

    /// Sets a property by name; the widget's own, or else a core property.  `font_family` is
    /// text, empty for the default family; `font_size` is a whole number from 1 to 288; and
    /// `font_style` is the text `regular`, `italic`, `bold`, or `bold italic`.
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
    /// is the wrong kind, out of range, or not a style.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match font_with_property(&self.value, name, value)? {
            Some(font) => track(self, |w| w.set_value(font)),
            None => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A group whose value is the font's name; the parts describe themselves.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group).with_value(describe(&self.value, &self.fonts))
    }

    /// Fills the background, which is transparent until set with `set_color`, and draws the
    /// captions and the box around the preview.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the chooser.
    fn paint(&self, p: &mut dyn Painter) {
        let width = self.get_size().w;
        let place = |rect: Rect| {
            if self.is_rtl() {
                mirror(rect, width)
            } else {
                rect
            }
        };
        let caption = TextStyle::new(
            Font::default().with_size(11),
            CAPTION_INK,
            TextJustify::Leading,
        );

        paint::fill(p, self.get_color());

        for (text, bounds) in CAPTIONS {
            paint::text(p, place(bounds), &caption, CAPTION_INK, text, Truncate::End);
        }

        p.fill_rect(place(PREVIEW_BOX), Color::WHITE);
        p.rect(place(PREVIEW_BOX), Color::BLACK);
    }

    /// Notices the focus leaving the size field, which ends an edit.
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
        if let Event::Engine(EngineEvent::FocusChanged { old: Some(old), .. }) = event
            && self.parts.get(SIZE_PART) == Some(*old)
        {
            self.push(ChooserRequest::Done);
        }

        Propagation::Continue
    }

    /// Returns the chooser as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the chooser as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for FontChooser {
    /// Creates the fields and the lists, in the order Tab visits them.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let listed = Rc::clone(&self.listed);

        for (name, bounds) in PLACES {
            // A list makes its rows for the height it has when it is added.
            let list =
                |rows: Vec<String>| ListView::new(VecModel::new(rows)).size(bounds.w, bounds.h);

            match name {
                FILTER_PART => parts.add(name, TextField::new().placeholder("Filter families")),
                FAMILIES_PART => {
                    let listed = Rc::clone(&listed);

                    parts.add(
                        name,
                        list(Vec::new()).row_style(move |row| {
                            listed
                                .borrow()
                                .get(row)
                                .map_or_else(RowStyle::default, |family| {
                                    RowStyle::default().with_font(Font::new(
                                        family,
                                        DEFAULT_SIZE,
                                        FontStyle::NORMAL,
                                    ))
                                })
                        }),
                    )
                }
                STYLES_PART => parts.add(name, list(STYLES.map(|(name, _)| name.into()).into())),
                SIZES_PART => parts.add(name, list(SIZES.map(|points| points.to_string()).into())),
                SIZE_PART => parts.add(name, IntegerField::range(1, i64::from(MAX_SIZE))),
                _ => parts.add(name, TextField::new().with_text(SAMPLE)),
            };
        }
    }

    /// Returns the chooser's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the chooser's parts for modification.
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
        PLACES
            .into_iter()
            .filter_map(|(name, rect)| self.parts.get(name).map(|id| (id, rect)))
            .collect()
    }

    /// Right to left, the families are at the right.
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
    /// * `_ctx` - Unused: the font is announced when the parts are synced.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        let request = match (event, self.parts.name_of(part)) {
            (Event::SelectionChanged { .. }, Some(FAMILIES_PART)) => ChooserRequest::Family,
            (Event::SelectionChanged { .. }, Some(STYLES_PART)) => ChooserRequest::Style,
            (Event::SelectionChanged { .. }, Some(SIZES_PART)) => ChooserRequest::Size,
            (Event::TextChanged { .. }, Some(FILTER_PART)) => ChooserRequest::Filter,
            (Event::TextChanged { .. }, Some(SIZE_PART)) => ChooserRequest::TypedSize,
            (Event::EditingFinished { .. }, Some(SIZE_PART)) => ChooserRequest::Done,
            _ => return,
        };

        self.push(request);
    }

    /// Does what was asked since the last time, and shows the font in every part.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Emits `ValueChanged` and posts [`FontChanged`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        enable_parts(
            cache,
            &self.parts,
            PLACES.map(|(name, _)| name),
            self.is_enabled(),
        );

        if std::mem::take(&mut self.restarted) {
            self.filter.clear();

            if let Some(field) = self.part_mut::<TextField>(cache, FILTER_PART) {
                write_text(field, "");
            }
        }

        if std::mem::take(&mut self.stale) {
            self.write_parts(cache, false);
        }

        let font = self.value.clone();

        for request in std::mem::take(&mut self.requests) {
            self.apply(cache, ctx, request);
            // Before the next request, which reads parts that must be up to date.
            self.write_parts(cache, request == ChooserRequest::TypedSize);
        }

        if self.value != font
            && let Some(button) = self
                .button
                .and_then(|id| cache.get_as_mut::<FontButton>(id))
        {
            button.picked = Some(self.value.clone());
            button.request_arrange_parts();
        }
    }
}

/// A button that shows a font's name in that font, and opens a [`FontChooser`] to change it.
/// See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod::color::FontStyle;
/// use pushrod::font::{Font, FontRegistry};
/// use pushrod_extra_widgets::font_chooser::FontButton;
///
/// // In an application, the engine's: `engine.fonts()`.
/// let fonts = FontRegistry::new();
/// let body = FontButton::new(Font::new("Open Sans", 11, FontStyle::NORMAL))
///     .fonts(&fonts)
///     .at(56, 12);
///
/// assert_eq!(body.get_value().family(), "Open Sans");
/// ```
#[derive(Debug)]
pub struct FontButton {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The button and the popover.
    parts: PartList,
    /// The chooser, inside the popover.
    chooser: Option<WidgetId>,
    /// The font.
    value: Font,
    /// The fonts to choose from.
    fonts: FontRegistry,
    /// Whether the font or the fonts were set from outside the chooser, which must be told.
    stale: bool,
    /// The font the user chose in the chooser since the last sync.
    picked: Option<Font>,
    /// Whether the button was clicked since the last sync.
    clicked: bool,
}

impl FontButton {
    /// Creates a font button that knows only the built-in font, 150 by 28 pixels at the upper
    /// left-hand corner of its parent.  Give it the application's fonts with
    /// [`FontButton::fonts`].
    ///
    /// # Arguments
    ///
    /// * `font` - The font to start with.
    ///
    /// # Returns
    ///
    /// The new font button.
    pub fn new(font: Font) -> Self {
        let mut core = WidgetCore::new(point(0, 0), BUTTON_SIZE);

        // The popover closing.
        core.set_event_mask(EventMask::ENGINE);

        Self {
            core,
            parts: PartList::new(),
            chooser: None,
            value: font,
            fonts: FontRegistry::new(),
            stale: true,
            picked: None,
            clicked: false,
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
    /// The font button, for chaining.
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
    /// The font button, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets the fonts to choose from.
    ///
    /// # Arguments
    ///
    /// * `fonts` - The registry whose families are listed: the engine's, `engine.fonts()`.
    ///
    /// # Returns
    ///
    /// The font button, for chaining.
    #[must_use]
    pub fn fonts(mut self, fonts: &FontRegistry) -> Self {
        self.set_fonts(fonts);
        self
    }

    /// Changes the fonts to choose from, such as for a font button loaded from a form file.  The
    /// font chosen stays the same, even if its family is not among them.
    ///
    /// # Arguments
    ///
    /// * `fonts` - The registry whose families are listed: the engine's, `engine.fonts()`.
    pub fn set_fonts(&mut self, fonts: &FontRegistry) {
        self.fonts = fonts.clone();
        self.changed();
    }

    /// Returns the font.
    ///
    /// # Returns
    ///
    /// The font chosen.  An empty family, which only code can set, is the engine's default one.
    pub fn get_value(&self) -> &Font {
        &self.value
    }

    /// Sets the font, in the chooser too.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `font` - The font.
    pub fn set_value(&mut self, font: Font) {
        // Setting the font a callback was just given must not restart the chooser.
        if self.value != font {
            self.value = font;
            self.picked = None;
            self.changed();
        }
    }

    /// Returns the chooser in the popover, to reach its parts, such as its sample text.
    ///
    /// # Returns
    ///
    /// The [`FontChooser`]'s ID, or `None` before the font button is added to a window.
    pub fn chooser(&self) -> Option<WidgetId> {
        self.chooser
    }

    /// Asks for the button and the chooser to be brought up to date.
    fn changed(&mut self) {
        self.stale = true;
        self.request_arrange_parts();
    }

    /// Returns the chooser for modification.
    fn chooser_mut<'a>(&self, cache: &'a mut WidgetCache) -> Option<&'a mut FontChooser> {
        cache.get_as_mut::<FontChooser>(self.chooser?)
    }

    /// Ties the parts together the first time they are synced: the popover to the button, and
    /// the chooser to the font button.
    fn finish_parts(&mut self, cache: &mut WidgetCache) {
        if self.chooser.is_some() {
            return;
        }

        let (Some(button), Some(popover)) =
            (self.parts.get(BUTTON_PART), self.parts.get(POPOVER_PART))
        else {
            return;
        };

        self.chooser = cache.get_as_mut::<Popover>(popover).and_then(|p| {
            p.set_anchor(button);
            p.content()
        });

        if let Some(chooser) = self.chooser_mut(cache) {
            chooser.button = Some(self.get_id());
        }
    }

    /// Opens the chooser, or closes it if it is open.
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

        if let Some(chooser) = self.chooser_mut(cache) {
            chooser.restart(self.value.clone());
        }

        Popover::open_from_part(cache, popover, self, button, POPOVER_OUTSET);
    }

    /// Shows a font's name in that font on the button, which is black while the chooser is open.
    fn write_button(&self, cache: &mut WidgetCache, font: &Font, open: bool) {
        let Some(button) = self
            .parts
            .get(BUTTON_PART)
            .and_then(|id| cache.get_as_mut::<Button>(id))
        else {
            return;
        };
        let text = describe(font, &self.fonts);
        let mut state = button.state();

        if button.get_text() != text {
            button.set_text(text);
        }

        button.set_style(
            VisualState::empty(),
            drawn_in(&font.with_size(NAME_SIZE), &self.fonts),
        );

        if state.contains(VisualState::PRESSED) != open {
            state.set(VisualState::PRESSED, open);
            button.set_state(state);
            button.set_invalidated(true);
        }
    }
}

impl Widget for FontButton {
    /// Returns the font button's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the font button's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the font button and, before the next frame, its button; a disabled
    /// one closes its chooser.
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

    /// Lists the widget's properties: the core properties, then `font_family`, `font_size`, and
    /// `font_style`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        font_properties(self, &self.value)
    }

    /// Sets a property by name; the widget's own, or else a core property.  `font_family` is
    /// text, empty for the default family; `font_size` is a whole number from 1 to 288; and
    /// `font_style` is the text `regular`, `italic`, `bold`, or `bold italic`.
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
    /// is the wrong kind, out of range, or not a style.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match font_with_property(&self.value, name, value)? {
            Some(font) => track(self, |w| w.set_value(font)),
            None => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A group whose value is the font's name; the parts describe themselves.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group).with_value(describe(&self.value, &self.fonts))
    }

    /// Fills the background, which the button covers.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the font button.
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

    /// Returns the font button as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the font button as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for FontButton {
    /// Creates the button and the closed popover with its chooser.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut chooser = FontChooser::new(self.value.clone()).fonts(&self.fonts);

        // A family's name may have a `_`, which marks no mnemonic here.
        let mut button = Button::new("").without_mnemonic().border_width(NAME_INSET);

        chooser.set_color(Color::WHITE);
        button.set_behavior(Behavior::FOCUSABLE);
        parts.add(BUTTON_PART, button);
        parts.add(
            POPOVER_PART,
            // The chooser, inside the panel's one-pixel border.
            Popover::new(Box::new(chooser)).size(CHOOSER_SIZE.w + 2, CHOOSER_SIZE.h + 2 + NOTCH),
        );
    }

    /// Returns the font button's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the font button's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Makes the button as large as the widget.  The popover is placed when it opens.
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

    /// Notes a click on the button.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused: the chooser opens when the parts are synced.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if !self.is_enabled() || self.parts.name_of(part) != Some(BUTTON_PART) {
            return;
        }

        match event {
            Event::Clicked { .. } => self.clicked = true,
            // Letting go of the button draws it white, which is wrong while the chooser is open.
            Event::PointerReleased { .. } => {}
            _ => return,
        }

        self.request_arrange_parts();
    }

    /// Opens or closes the chooser after a click, and brings the button and the chooser up to
    /// date.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Emits `ValueChanged` and posts [`FontChanged`] for a font chosen in the chooser.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        self.finish_parts(cache);

        if let Some(font) = self.picked.take()
            && self.value != font
        {
            self.value = font.clone();
            announce(self.get_id(), font, ctx);
        }

        let enabled = self.is_enabled();

        enable_parts(cache, &self.parts, [BUTTON_PART], enabled);

        if std::mem::take(&mut self.stale)
            && let Some(chooser) = self.chooser_mut(cache)
        {
            chooser.set_fonts(&self.fonts);

            if chooser.get_value() != &self.value {
                chooser.set_value(self.value.clone());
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
        // As in the mockup, the button shows the font from before until its chooser closes.
        let font = self
            .chooser
            .filter(|_| open)
            .and_then(|id| cache.get_as::<FontChooser>(id))
            .map_or(&self.value, |chooser| &chooser.before)
            .clone();

        self.write_button(cache, &font, open);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_font_is_named_by_family_style_and_size() {
        let fonts = FontRegistry::new();
        let bold_italic = FontStyle::BOLD | FontStyle::ITALIC;

        for (font, name) in [
            (Font::new("Serif", 14, FontStyle::NORMAL), "Serif 14"),
            (Font::new("Serif", 9, FontStyle::BOLD), "Serif Bold 9"),
            (Font::new("Mono", 12, bold_italic), "Mono Bold Italic 12"),
            (Font::new("Mono", 12, FontStyle::UNDERLINE), "Mono 12"),
            // The default family, by its name.
            (Font::default(), "Open Sans 14"),
        ] {
            assert_eq!(describe(&font, &fonts), name);
        }
    }

    #[test]
    fn every_style_reads_back_from_its_name() {
        for style in [
            FontStyle::NORMAL,
            FontStyle::ITALIC,
            FontStyle::BOLD,
            FontStyle::BOLD | FontStyle::ITALIC,
        ] {
            assert_eq!(style_from_name(style_name(style)), Some(style));
        }

        assert_eq!(style_from_name(" BOLD "), Some(FontStyle::BOLD));
        assert_eq!(style_from_name("oblique"), None);
    }

    #[test]
    fn choosing_a_style_keeps_an_underline() {
        let font = Font::new("Serif", 14, FontStyle::BOLD | FontStyle::UNDERLINE);

        assert_eq!(
            with_emphasis(&font, FontStyle::ITALIC).style(),
            FontStyle::ITALIC | FontStyle::UNDERLINE
        );
    }

    #[test]
    fn a_family_that_is_not_registered_is_drawn_in_the_default_one() {
        let fonts = FontRegistry::new();
        let drawn = |family: &str| {
            let style = drawn_in(&Font::new(family, 13, FontStyle::BOLD), &fonts);

            style.font.unwrap().font
        };

        assert_eq!(drawn("Open Sans").family(), "Open Sans");
        assert_eq!(drawn("Nowhere"), Font::new("", 13, FontStyle::BOLD));
    }
}
