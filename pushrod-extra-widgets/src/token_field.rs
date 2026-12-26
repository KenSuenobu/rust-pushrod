// Token Field Widget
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

//! # Token field
//!
//! A text field whose entries become removable tokens: tags, recipients, keywords, or filters.
//!
//! ```text
//!   ┌────────────────────────────────────────┐
//!   │ ┌────────┐ ┌───────┐                   │
//!   │ │ rust × │ │ gui × │ sd|               │
//!   │ └────────┘ └───────┘                   │
//!   └────────────────────┬──────────────┬────┘
//!                        │█sdl2█████████│
//!                        │ sdl3         │
//!                        └──────────────┘
//! ```
//!
//! [`TokenField`] is a [`Composite`] of a [`TextField`] (the `field` part) after the tokens, and
//! a [`ListView`] of suggestions (`list`).  The tokens wrap onto more lines, and the widget grows
//! and shrinks with them.
//!
//! # Mouse and keyboard
//!
//! | Input | What happens |
//! |---|---|
//! | Return, Tab, or a separator (a comma by default) | the text becomes a token |
//! | Backspace with the caret at the start | selects the last token; again removes it |
//! | Left and Right | move across the tokens and back into the text |
//! | Delete or Backspace on a selected token | removes it |
//! | Click a token | selects it |
//! | Click a token's x | removes it |
//! | Drag a token | moves it to where the line shows; Escape cancels |
//! | Up and Down with suggestions open | move the highlight |
//! | Return, Tab, or a click with suggestions open | takes the suggestion |
//! | Escape with suggestions open | closes them |
//!
//! Pasted text is split at the separators; what follows the last one stays as text.  Text that
//! [`TokenField::validate`] or [`TokenField::unique`] refuses stays in the field.  Without text,
//! Return and Tab do what they do in any form.
//!
//! # Events
//!
//! When the user adds, removes, or moves a token, the field posts [`TokensChanged`], for
//! [`TokenFieldCallbacks::on_tokens_change`].  Changing the tokens from code emits nothing.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Typing
//!     Typing --> Typing: Return, Tab, or separator (TokensChanged)
//!     Typing --> Selected: Backspace or Left at the start, or click a token
//!     Selected --> Typing: Backspace (TokensChanged)
//!     Selected --> Typing: type, Escape, or Right past the last token
//!     Selected --> Selected: Left, Right, or drag (TokensChanged)
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::token_field::{TokenField, TokenFieldCallbacks};
//!
//! let mut engine: Engine<Vec<String>> = Engine::new(size(320, 120), 30);
//! let tags = engine.add_widget(
//!     TokenField::new()
//!         .tokens(["rust", "gui"])
//!         .suggestions(["sdl2", "sdl3"])
//!         .unique(true),
//! );
//!
//! engine.on_tokens_change(tags, |saved, ui, id| {
//!     if let Some(field) = ui.widgets().get_as::<TokenField>(id) {
//!         *saved = field.get_tokens().to_vec();
//!     }
//! });
//!
//! let field = engine.widgets().get_as::<TokenField>(tags).unwrap();
//!
//! assert_eq!(field.get_tokens(), ["rust", "gui"]);
//! ```

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::appearance::StateStyle;
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::Result;
use pushrod::event::{
    EngineEvent, Event, EventCtx, EventKind, EventMask, EventPhase, EventTarget, Propagation,
};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::layout::direction::mirror;
use pushrod::layout::{ChildInfo, Flow, Layout, Margin, SizeHint, UNBOUNDED};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_text, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::list_view::{ListRow, ListView, VecModel};
use pushrod_widgets::text_field::TextField;

/// The name of the text field part.
const FIELD_PART: &str = "field";

/// The name of the suggestions part.
const LIST_PART: &str = "list";

/// The size of a token field made by [`TokenField::new`]: the mockup's field, with the room for
/// the focus ring around it.
const FIELD_SIZE: Size = Size { w: 254, h: 32 };

/// The room around the frame for the focus ring.
const RING: u32 = 2;

/// The space between tokens, and between lines of them.
const SPACING: u32 = 4;

/// The height of a token.
const TOKEN_HEIGHT: u32 = 22;

/// The space before a token's text.
const TEXT_INSET: u32 = 5;

/// The room after a token's text, with the x in it.
const CROSS_ROOM: u32 = 21;

/// How far the x starts from the token's right edge.
const CROSS_INSET: i32 = 14;

/// The width and height of the x.
const CROSS_SIZE: i32 = 7;

/// How far a press may be from the token's right edge and still be on the x.
const CROSS_REACH: i32 = 19;

/// The narrowest a token gets in a narrow field; its text is then shortened.
const MIN_TOKEN: u32 = 40;

/// The narrowest the text field gets before it goes to the next line.
const MIN_TEXT: u32 = 40;

/// The narrowest a token field a layout may make.
const MIN_WIDTH: u32 = 80;

/// An estimate of the width of a character, to reserve room for text that is not measured.
const CHAR_WIDTH: u32 = 8;

/// The room the text field needs beside its text.
const TEXT_ROOM: u32 = 12;

/// How much taller than a token the text field is, so that its letters are not cut off.
const TEXT_OVERLAP: u32 = 2;

/// The narrowest the list of suggestions gets, as in the mockup.
const LIST_WIDTH: u32 = 110;

/// The room beside a suggestion's text, with the list's frame.
const LIST_ROOM: u32 = 10;

/// The most suggestions shown before the list scrolls.
const LIST_ROWS: usize = 8;

/// The height of the list's frame, top and bottom together.
const LIST_FRAME: u32 = 2;

/// How far the pointer moves before a press on a token becomes a drag.
const DRAG_DISTANCE: i32 = 4;

/// The width of the line that shows where a dragged token goes.
const MARK_WIDTH: u32 = 2;

/// The separator between tokens unless the application chooses others.
const COMMA: char = ',';

/// The fill of a token.
const TOKEN_FILL: Color = Color::RGB(236, 236, 236);

/// The widget's own properties, in the order a form sets them.
pub(crate) const PROPERTY_NAMES: [&str; 4] = ["separators", "unique", "suggestions", "tokens"];

/// The events a token field emits, for the registry.
pub(crate) const TOKEN_FIELD_EVENTS: &[EventInfo] = &[EventInfo::new(
    "TokensChanged",
    "The user added, removed, or moved a token.",
    EventKind::Custom,
    &[PayloadField::new("id", "WidgetId")],
)
.default_event()
.with_callback("on_tokens_change")];

/// Payload of the custom event posted when the user adds, removes, or moves a token.  Receive it
/// with [`TokenFieldCallbacks::on_tokens_change`], or with
/// `Engine::on_custom::<TokensChanged, _>`, and read the tokens with [`TokenField::get_tokens`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokensChanged {
    /// The token field.
    pub id: WidgetId,
}

/// Registers token field callbacks on an [`Engine`].
pub trait TokenFieldCallbacks<S> {
    /// Registers a callback that runs each time the user adds, removes, or moves a token.
    ///
    /// # Arguments
    ///
    /// * `id` - The token field.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the field's ID;
    ///   read the tokens with [`TokenField::get_tokens`].
    fn on_tokens_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static;
}

impl<S: 'static> TokenFieldCallbacks<S> for Engine<S> {
    /// See [`TokenFieldCallbacks::on_tokens_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The token field.
    /// * `callback` - The callback.
    fn on_tokens_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static,
    {
        self.on_custom::<TokensChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id);
            }
        });
    }
}

/// The application's rule for which tokens to take.
struct Rule(Box<dyn Fn(&str) -> bool>);

impl fmt::Debug for Rule {
    /// Names the rule; the closure can't be shown.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Rule")
    }
}

/// One token on screen: a flat box with the text and a small x.  The token field handles its
/// input, and reuses it for another token.
#[derive(Debug)]
struct Chip {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The token.
    text: String,
    /// Whether it is drawn inverted.
    selected: bool,
}

impl Chip {
    /// Creates a box without text.
    fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(MIN_TOKEN, TOKEN_HEIGHT));

        core.set_event_mask(EventMask::POINTER_BUTTONS | EventMask::POINTER_MOTION);

        Self {
            core,
            text: String::new(),
            selected: false,
        }
    }

    /// Shows a token, repainting only if something changed.  Returns whether the text did.
    fn bind(&mut self, text: &str, selected: bool) -> bool {
        let changed = self.text != text;

        if changed {
            self.text = text.to_string();
            self.request_layout();
            self.set_invalidated(true);
        }

        if self.selected != selected {
            self.selected = selected;
            self.set_invalidated(true);
        }

        changed
    }

    /// Returns the font: the style's, or the default.
    fn font(&self) -> TextStyle {
        self.style()
            .font
            .unwrap_or_else(|| TextStyle::new(Font::default(), Color::BLACK, TextJustify::Left))
    }
}

impl Widget for Chip {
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

    /// Asks for the room the text and the x take.
    ///
    /// # Arguments
    ///
    /// * `p` - Measures the text.
    ///
    /// # Returns
    ///
    /// The size, narrower than which the text is shortened.
    fn size_hint(&self, p: &mut dyn Painter) -> SizeHint {
        let width = p.text_width(&self.font(), &self.text) + TEXT_INSET + CROSS_ROOM;
        let wanted = size(width, TOKEN_HEIGHT);

        SizeHint::new(size(width.min(MIN_TOKEN), TOKEN_HEIGHT), wanted, wanted)
    }

    /// Describes the token to a screen reader by its text.
    ///
    /// # Returns
    ///
    /// A label with the text as its name.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Label).with_literal_name(&self.text)
    }

    /// Draws the box, the text, and the x, inverted while selected.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the box.
    fn paint(&self, p: &mut dyn Painter) {
        let Size { w, h } = self.get_size();
        let style = self.style();
        let (fill, ink) = paint::pressed_colors(
            self.selected,
            style.background.unwrap_or(TOKEN_FILL),
            style.foreground.unwrap_or(Color::BLACK),
        );
        let place = |rect: Rect| {
            if self.is_rtl() { mirror(rect, w) } else { rect }
        };
        let text = place(Rect::new(
            TEXT_INSET as i32,
            0,
            w.saturating_sub(TEXT_INSET + CROSS_ROOM),
            h,
        ));
        let cross = place(Rect::new(
            w as i32 - CROSS_INSET,
            (h as i32 - CROSS_SIZE) / 2,
            CROSS_SIZE as u32,
            CROSS_SIZE as u32,
        ));
        let (right, bottom) = (cross.x + CROSS_SIZE, cross.y + CROSS_SIZE);

        paint::fill(p, fill);
        paint::border_rect(
            p,
            Rect::new(0, 0, w, h),
            style.border_color.unwrap_or(Color::BLACK),
            style.border_width.unwrap_or(1),
        );
        paint::text(p, text, &self.font(), ink, &self.text, Truncate::End);
        p.line(point(cross.x, cross.y), point(right, bottom), ink);
        p.line(point(right, cross.y), point(cross.x, bottom), ink);
    }
}

/// What the layout needs to know about the token field; the field keeps it up to date.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Arrangement {
    /// The text field.
    field: Option<WidgetId>,
    /// The suggestions.
    list: Option<WidgetId>,
    /// The size of the open list.
    list_size: Size,
    /// Whether the list goes above the field.
    list_above: bool,
    /// The room the text wants.
    text_width: u32,
    /// The size the application asked for.
    asked: Size,
}

/// Places the tokens and then the text field in lines, with a [`Flow`], and the list of
/// suggestions under or above the text.
#[derive(Debug)]
struct TokenLayout(Rc<RefCell<Arrangement>>);

impl TokenLayout {
    /// Returns the flow: the mockup's spacing inside the frame.
    fn flow() -> Flow {
        Flow::new().spacing(SPACING).margins(Margin {
            left: RING + SPACING,
            top: RING + SPACING - 1,
            right: RING + SPACING,
            bottom: RING + SPACING - 1,
        })
    }

    /// Returns the children in lines: the tokens, then the text field.
    fn in_lines(&self, children: &[ChildInfo]) -> Vec<ChildInfo> {
        let arrangement = self.0.borrow();
        let (field, list) = (arrangement.field, arrangement.list);
        let mut lines: Vec<ChildInfo> = children
            .iter()
            .filter(|child| Some(child.id) != field && Some(child.id) != list)
            .copied()
            .collect();

        lines.extend(
            children
                .iter()
                .filter(|child| Some(child.id) == field)
                .map(|child| ChildInfo {
                    hint: SizeHint::new(
                        size(MIN_TEXT, TOKEN_HEIGHT),
                        size(arrangement.text_width, TOKEN_HEIGHT),
                        size(UNBOUNDED, TOKEN_HEIGHT),
                    ),
                    ..*child
                }),
        );
        lines
    }
}

impl Layout for TokenLayout {
    /// Asks for the width the application chose, and the height the lines need in the current
    /// width.
    ///
    /// # Arguments
    ///
    /// * `children` - The tokens, the text field, and the list.
    /// * `available` - The token field's size; a width of 0 stands for the asked one.
    ///
    /// # Returns
    ///
    /// The size.
    fn measure(&self, children: &[ChildInfo], available: Size) -> SizeHint {
        let lines = self.in_lines(children);
        let asked = self.0.borrow().asked;
        let width = if available.w == 0 {
            asked.w
        } else {
            available.w
        };
        let height = Self::flow().height_for_width(&lines, width).max(asked.h);

        SizeHint::new(
            size(MIN_WIDTH.min(asked.w), height),
            size(asked.w, height),
            size(UNBOUNDED, UNBOUNDED),
        )
    }

    /// Places the children; the text field takes the rest of its line.
    ///
    /// # Arguments
    ///
    /// * `children` - The tokens, the text field, and the list.
    /// * `bounds` - The token field, from 0, 0.
    ///
    /// # Returns
    ///
    /// Where each child goes, in the order of `children`.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        let lines = self.in_lines(children);
        let placed = Self::flow().arrange(&lines, bounds);
        let arrangement = self.0.borrow();
        let find = |id: WidgetId| {
            lines
                .iter()
                .zip(&placed)
                .find(|(line, _)| line.id == id)
                .map_or(Rect::new(0, 0, 0, 0), |(_, rect)| *rect)
        };
        let right = bounds.w.saturating_sub(RING) as i32;
        let list = arrangement.list_size;

        children
            .iter()
            .map(|child| {
                if Some(child.id) == arrangement.field {
                    let slot = find(child.id);
                    // The text field keeps room before its text; the gap is part of it.
                    let x = slot.x - SPACING as i32;

                    Rect::new(
                        x,
                        slot.y - TEXT_OVERLAP as i32,
                        (right - x).max(0) as u32,
                        TOKEN_HEIGHT + 2 * TEXT_OVERLAP,
                    )
                } else if Some(child.id) == arrangement.list {
                    let start = arrangement.field.map_or(0, |field| find(field).x);
                    let x = start.min(right - list.w as i32).max(RING as i32);
                    let y = if arrangement.list_above {
                        -(list.h as i32)
                    } else {
                        bounds.h as i32
                    };

                    Rect::new(x, y, list.w, list.h)
                } else {
                    find(child.id)
                }
            })
            .collect()
    }

    /// Keeps the focus in the text field when a token or a suggestion is pressed.
    ///
    /// # Arguments
    ///
    /// * `_child` - The child pressed; all give the same answer.
    ///
    /// # Returns
    ///
    /// The text field.
    fn focus_target(&self, _child: WidgetId) -> Option<WidgetId> {
        self.0.borrow().field
    }
}

/// What a token field has to do the next time its parts are synced (when it can reach them).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Request {
    /// Read the text field after an edit.
    Typed,
    /// Make a token of the text.  With `true`, an open list's highlighted suggestion instead.
    Commit(bool),
    /// Add text typed after a commit that is still to be done.
    Insert(String),
    /// Close the suggestions.
    Close,
    /// Move the highlight in the suggestions, down with `true`.
    Highlight(bool),
    /// Remove a token.
    Remove(usize),
    /// The left button went down on a child, at a point in the window.
    Pressed(WidgetId, Point),
    /// The pointer moved with the button held.
    Moved(Point),
    /// The left button went up.
    Released(WidgetId, Point),
}

/// A press on a token that may become a drag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Drag {
    /// The token pressed.
    from: usize,
    /// Where it was pressed, in the window.
    start: Point,
    /// The gap the token goes to, counted from the first, once the pointer moved far enough.
    to: Option<usize>,
}

/// A text field whose entries become removable tokens, with optional suggestions.  See the
/// [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::token_field::TokenField;
///
/// let recipients = TokenField::new()
///     .separators(",;")
///     .validate(|text| text.contains('@'))
///     .unique(true);
///
/// assert!(recipients.get_tokens().is_empty());
/// ```
#[derive(Debug)]
pub struct TokenField {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The text field and the suggestions.
    parts: PartList,
    /// What the layout works from.
    arrangement: Rc<RefCell<Arrangement>>,
    /// The boxes that show the tokens; those past the last token are hidden.
    chips: Vec<WidgetId>,
    /// The tokens.
    tokens: Vec<String>,
    /// What is offered while typing.
    suggestions: Vec<String>,
    /// The characters that end a token.
    separators: Vec<char>,
    /// The application's rule for a token.
    rule: Option<Rule>,
    /// Whether a token can be there only once.
    unique: bool,
    /// The selected token.
    selected: Option<usize>,
    /// The suggestions listed.
    matches: Vec<String>,
    /// Whether the list was open at the last sync.
    open: bool,
    /// The text, as of the last sync.
    text: String,
    /// Whether the caret was before the text, with nothing selected, at the last sync.
    at_start: bool,
    /// Whether the text field got input since the last sync.
    stale: bool,
    /// What to do at the next sync.
    requests: Vec<Request>,
    /// Whether the left button is held after a press outside the text field.
    pressing: bool,
    /// The token whose x is pressed.
    pressed_cross: Option<usize>,
    /// The token pressed or dragged.
    drag: Option<Drag>,
    /// The line that shows where the dragged token goes.
    mark: Option<Rect>,
    /// Whether the text field had the focus at the last sync.
    focused: bool,
    /// Whether the parts were enabled at the last sync.
    parts_enabled: bool,
    /// The smallest height, as the application asked for it.
    min_height: u32,
    /// The height the widget last gave itself.
    fitted: Option<u32>,
}

impl Default for TokenField {
    /// The same as [`TokenField::new`].
    ///
    /// # Returns
    ///
    /// The new token field.
    fn default() -> Self {
        Self::new()
    }
}

impl TokenField {
    /// Creates an empty field, 254 by 32 pixels at the upper left-hand corner of its parent, with
    /// a comma as the separator, and no suggestions or rule.  As in a [`TextField`], the outer
    /// two pixels are room for the focus ring.
    ///
    /// # Returns
    ///
    /// The new token field.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), FIELD_SIZE);

        // Engine events tell when the focus enters or leaves the text field.
        core.set_event_mask(
            EventMask::KEYBOARD
                | EventMask::TEXT
                | EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::ENGINE,
        );

        let arrangement = Rc::new(RefCell::new(Arrangement::default()));
        let mut field = Self {
            core,
            parts: PartList::new(),
            arrangement: Rc::clone(&arrangement),
            chips: Vec::new(),
            tokens: Vec::new(),
            suggestions: Vec::new(),
            separators: vec![COMMA],
            rule: None,
            unique: false,
            selected: None,
            matches: Vec::new(),
            open: false,
            text: String::new(),
            at_start: true,
            stale: false,
            requests: Vec::new(),
            pressing: false,
            pressed_cross: None,
            drag: None,
            mark: None,
            focused: false,
            parts_enabled: true,
            min_height: FIELD_SIZE.h,
            fitted: None,
        };

        field.set_layout(Box::new(TokenLayout(arrangement)));
        field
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
    /// The token field, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width, and the height the field has while its tokens fit in it.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - The smallest height in pixels: 32 for one line, and 26 more for each other
    ///   line.  The field grows past it when the tokens need more lines.
    ///
    /// # Returns
    ///
    /// The token field, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets the tokens to start with.
    ///
    /// # Arguments
    ///
    /// * `tokens` - The tokens, first to last.
    ///
    /// # Returns
    ///
    /// The token field, for chaining.
    #[must_use]
    pub fn tokens<I, T>(mut self, tokens: I) -> Self
    where
        I: IntoIterator<Item = T>,
        T: Into<String>,
    {
        self.set_tokens(tokens);
        self
    }

    /// Sets what is offered while the user types: the entries that start with the text, ignoring
    /// case.
    ///
    /// # Arguments
    ///
    /// * `suggestions` - The entries, top to bottom.
    ///
    /// # Returns
    ///
    /// The token field, for chaining.
    #[must_use]
    pub fn suggestions<I, T>(mut self, suggestions: I) -> Self
    where
        I: IntoIterator<Item = T>,
        T: Into<String>,
    {
        self.set_suggestions(suggestions);
        self
    }

    /// Sets the characters that make a token of the text before them.
    ///
    /// # Arguments
    ///
    /// * `separators` - The characters, such as `",;"`; empty leaves only Return and Tab.
    ///
    /// # Returns
    ///
    /// The token field, for chaining.
    #[must_use]
    pub fn separators(mut self, separators: &str) -> Self {
        self.separators = separators.chars().collect();
        self
    }

    /// Sets a rule for what the user can add.  Text it refuses stays in the field, to be
    /// corrected.
    ///
    /// # Arguments
    ///
    /// * `rule` - Gets the text, without spaces around it; returns `true` to take it.
    ///
    /// # Returns
    ///
    /// The token field, for chaining.
    #[must_use]
    pub fn validate(mut self, rule: impl Fn(&str) -> bool + 'static) -> Self {
        self.rule = Some(Rule(Box::new(rule)));
        self
    }

    /// Says whether to refuse a token that is there already.  Such tokens are not suggested
    /// either.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to refuse duplicates; upper and lower case differ.
    ///
    /// # Returns
    ///
    /// The token field, for chaining.
    #[must_use]
    pub fn unique(mut self, on: bool) -> Self {
        self.unique = on;
        self
    }

    /// Returns the tokens.
    ///
    /// # Returns
    ///
    /// The tokens, first to last, without text that is still being typed.
    pub fn get_tokens(&self) -> &[String] {
        &self.tokens
    }

    /// Replaces the tokens.  They are taken as they are, whatever [`TokenField::validate`] and
    /// [`TokenField::unique`] say, and no event is emitted.
    ///
    /// # Arguments
    ///
    /// * `tokens` - The tokens, first to last.
    pub fn set_tokens<I, T>(&mut self, tokens: I)
    where
        I: IntoIterator<Item = T>,
        T: Into<String>,
    {
        self.tokens = tokens.into_iter().map(Into::into).collect();
        self.selected = None;
        self.cancel_press();
        self.request_arrange_parts();
    }

    /// Replaces the suggestions, such as with those a search just found.  An open list is
    /// updated.
    ///
    /// # Arguments
    ///
    /// * `suggestions` - The entries, top to bottom.
    pub fn set_suggestions<I, T>(&mut self, suggestions: I)
    where
        I: IntoIterator<Item = T>,
        T: Into<String>,
    {
        self.suggestions = suggestions.into_iter().map(Into::into).collect();

        // Before the widget is built there is no text to offer them for.
        if !self.parts.is_empty() {
            self.push(Request::Typed);
        }
    }

    /// Records a request and asks for a sync.
    fn push(&mut self, request: Request) {
        self.requests.push(request);
        self.request_arrange_parts();
    }

    /// Selects a token, or none.
    fn select(&mut self, token: Option<usize>) {
        if self.selected != token {
            self.selected = token;
            self.request_arrange_parts();
        }
    }

    /// Forgets a press on a token or its x.
    fn cancel_press(&mut self) {
        self.pressed_cross = None;
        self.drag = None;
        self.set_mark(None);
    }

    /// Moves or hides the line that shows where the dragged token goes.
    fn set_mark(&mut self, mark: Option<Rect>) {
        if self.mark != mark {
            self.mark = mark;
            self.set_invalidated(true);
        }
    }

    /// Returns whether text is waiting to become a token.
    fn commit_pending(&self) -> bool {
        self.requests
            .iter()
            .any(|request| matches!(request, Request::Commit(_)))
    }

    /// Returns whether the user can add a token.
    fn accepts(&self, token: &str) -> bool {
        !(self.unique && self.tokens.iter().any(|t| t == token))
            && self.rule.as_ref().is_none_or(|rule| (rule.0)(token))
    }

    /// Splits text a form holds into entries.
    fn split(&self, text: &str) -> Vec<String> {
        let pieces: Vec<&str> = if self.separators.is_empty() {
            text.split(COMMA).collect()
        } else {
            text.split(self.separators.as_slice()).collect()
        };

        pieces
            .into_iter()
            .map(str::trim)
            .filter(|piece| !piece.is_empty())
            .map(str::to_string)
            .collect()
    }

    /// Returns the separator as text, to join entries with.
    fn joiner(&self) -> String {
        self.separators.first().unwrap_or(&COMMA).to_string()
    }

    /// Handles a key on its way to the text field.
    fn handle_key(&mut self, key: Key, modifiers: Modifiers) -> Propagation {
        let command = Modifiers::SHIFT | Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI;
        // What the caret does meanwhile is known only at the next sync.
        let at_start = self.at_start && !self.stale;
        let has_text = self.stale || !self.text.trim().is_empty();

        self.stale = true;
        self.request_arrange_parts();

        if modifiers.intersects(command) {
            return Propagation::Continue;
        }

        match (key, self.selected) {
            (Key::Escape, _) if self.drag.is_some_and(|drag| drag.to.is_some()) => {
                self.cancel_press();
            }
            (Key::Escape, _) if self.open => {
                self.open = false;
                self.push(Request::Close);
            }
            (Key::Up | Key::Down, _) if self.open => {
                self.push(Request::Highlight(key == Key::Down));
            }
            (Key::Return | Key::KpEnter | Key::Tab, _) if has_text => {
                self.open = false;
                self.push(Request::Commit(true));
            }
            (Key::Backspace | Key::Delete, Some(token)) => {
                self.selected = None;
                self.push(Request::Remove(token));
            }
            // As in the text field, Left goes back also from right to left.
            (Key::Left, Some(token)) => self.select(Some(token.saturating_sub(1))),
            (Key::Right, Some(token)) => {
                self.select(Some(token + 1).filter(|next| *next < self.tokens.len()));
            }
            (Key::Escape, Some(_)) => self.select(None),
            (Key::Backspace | Key::Left, None) if at_start && !self.tokens.is_empty() => {
                self.select(Some(self.tokens.len() - 1));
            }
            (Key::Home | Key::End, Some(_)) => {
                self.select(None);
                return Propagation::Continue;
            }
            _ => return Propagation::Continue,
        }

        // The text field did not get this key.
        self.stale = false;
        Propagation::Stop
    }

    /// Handles text on its way to the text field.
    fn handle_text(&mut self, text: &str) -> Propagation {
        let mut chars = text.chars();
        let single = chars.next().filter(|_| chars.next().is_none());

        self.select(None);
        self.request_arrange_parts();

        if single.is_some_and(|c| self.separators.contains(&c)) {
            self.push(Request::Commit(false));
            return Propagation::Stop;
        }

        // Typed before the last commit was done: it must not join that token.
        if self.commit_pending() {
            self.push(Request::Insert(text.to_string()));
            return Propagation::Stop;
        }

        self.stale = true;
        Propagation::Continue
    }

    /// Follows the left button on the tokens and the suggestions, and keeps the focus in the
    /// text field.
    fn handle_pointer(&mut self, event: &Event, field: WidgetId, ctx: &mut EventCtx) {
        match event {
            Event::PointerPressed {
                id,
                button,
                position,
                ..
            } => {
                // A press shows the text field's own ring again; the sync hides it.
                self.request_arrange_parts();

                if *id == field {
                    self.stale = true;
                    self.select(None);
                } else if *button == MouseButton::Left {
                    if *id == self.get_id() {
                        ctx.request_focus(field);
                    }

                    self.pressing = true;
                    self.push(Request::Pressed(*id, *position));
                }
            }
            Event::PointerMoved { position, .. } if self.pressing => {
                self.push(Request::Moved(*position));
            }
            Event::PointerReleased {
                id,
                button: MouseButton::Left,
                position,
                ..
            } if self.pressing => {
                self.pressing = false;
                self.push(Request::Released(*id, *position));
            }
            _ => {}
        }
    }

    /// Announces that the user changed the tokens.
    fn announce(&self, ctx: &mut EventCtx) {
        ctx.post(
            EventTarget::ApplicationOnly,
            TokensChanged { id: self.get_id() },
        );
    }

    /// Returns where a `Widget` inside the token field is in the window.  While the token field
    /// syncs its parts it is out of the cache, which then counts its origin as zero.
    fn absolute(&self, cache: &WidgetCache, id: WidgetId) -> Point {
        let inside = cache.absolute_origin(id);
        let origin = self.get_origin();

        point(inside.x + origin.x, inside.y + origin.y)
    }

    /// Returns where a token is, relative to the token field.
    fn chip_rect(&self, cache: &WidgetCache, token: usize) -> Option<Rect> {
        let chip = cache.get(*self.chips.get(token)?)?;
        let (origin, extent) = (chip.get_origin(), chip.get_size());

        Some(Rect::new(origin.x, origin.y, extent.w, extent.h))
    }

    /// Returns whether a point, relative to the token field, is on a token's x.
    fn on_cross(&self, cache: &WidgetCache, token: usize, at: Point) -> bool {
        self.chip_rect(cache, token).is_some_and(|rect| {
            let from_end = if self.is_rtl() {
                at.x - rect.x
            } else {
                rect.x + rect.w as i32 - 1 - at.x
            };

            rect.contains(at.x, at.y) && from_end < CROSS_REACH
        })
    }

    /// Does one request.
    fn apply(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        (field, list): (WidgetId, WidgetId),
        request: Request,
    ) {
        match request {
            Request::Typed => {
                // Refused text may hold separators.  Correcting it must not split it again, which
                // would move the caret and take what is only half typed.
                let split = cache.get_as::<TextField>(field).is_some_and(|widget| {
                    inserted(&self.text, &widget.text()).contains(self.separators.as_slice())
                });

                if split {
                    self.read_tokens(cache, ctx, field);
                }

                self.show_suggestions(cache, field, list);
            }
            Request::Insert(text) => {
                if let Some(widget) = cache.get_as_mut::<TextField>(field) {
                    widget.set_text(&(widget.text() + &text));
                }

                self.read_tokens(cache, ctx, field);
                self.show_suggestions(cache, field, list);
            }
            Request::Commit(take) => {
                let suggestion = cache
                    .get_as::<ListView>(list)
                    .filter(|_| take && cache.is_popup_open(list))
                    .and_then(|view| view.selected_rows().first().copied());

                match suggestion {
                    Some(row) => self.take_suggestion(cache, ctx, field, row),
                    None => self.commit(cache, ctx, field),
                }

                cache.close_popup(list);
            }
            Request::Close => {
                cache.close_popup(list);
            }
            Request::Highlight(down) => {
                if cache.is_popup_open(list)
                    && let Some(view) = cache.get_as_mut::<ListView>(list)
                {
                    let row = view.selected_rows().first().copied();
                    let last = self.matches.len().saturating_sub(1);

                    view.select(match (row, down) {
                        (Some(row), true) => (row + 1).min(last),
                        (Some(row), false) => row.saturating_sub(1),
                        (None, true) => 0,
                        (None, false) => last,
                    });
                }
            }
            Request::Remove(token) => self.remove(ctx, token),
            Request::Pressed(id, position) => self.press(cache, id, position),
            Request::Moved(position) => self.drag_to(cache, position),
            Request::Released(id, position) => {
                if let Some(row) = self.row_at(cache, id, position) {
                    self.take_suggestion(cache, ctx, field, row);
                    cache.close_popup(list);
                }

                self.release(cache, ctx, position);
            }
        }
    }

    /// Makes tokens of the text up to its last separator, such as after a paste.  What is
    /// refused stays in the text.
    fn read_tokens(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, field: WidgetId) {
        let Some(text) = cache.get_as::<TextField>(field).map(TextField::text) else {
            return;
        };
        let Some((at, separator)) = text
            .char_indices()
            .rfind(|(_, c)| self.separators.contains(c))
        else {
            return;
        };
        let (done, rest) = (&text[..at], &text[at + separator.len_utf8()..]);
        let count = self.tokens.len();
        let mut kept = Vec::new();

        for piece in self.split(done) {
            if self.accepts(&piece) {
                self.tokens.push(piece);
            } else {
                kept.push(piece);
            }
        }

        if !rest.trim().is_empty() {
            kept.push(rest.trim_start().to_string());
        }

        if let Some(widget) = cache.get_as_mut::<TextField>(field) {
            widget.set_text(&kept.join(&self.joiner()));
        }

        if self.tokens.len() > count {
            self.announce(ctx);
        }
    }

    /// Makes a token of the whole text, unless it is refused.
    fn commit(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, field: WidgetId) {
        // Text refused earlier may still hold separators.
        self.read_tokens(cache, ctx, field);

        if let Some(text) = cache.get_as::<TextField>(field).map(TextField::text) {
            self.add(cache, ctx, field, text.trim());
        }
    }

    /// Adds one token and empties the text field, unless the token is refused.
    fn add(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, field: WidgetId, token: &str) {
        if token.is_empty() || !self.accepts(token) {
            return;
        }

        self.tokens.push(token.to_string());

        if let Some(widget) = cache.get_as_mut::<TextField>(field) {
            widget.set_text("");
        }

        self.announce(ctx);
    }

    /// Adds a listed suggestion.
    fn take_suggestion(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        field: WidgetId,
        row: usize,
    ) {
        if let Some(suggestion) = self.matches.get(row).cloned() {
            self.add(cache, ctx, field, &suggestion);
        }
    }

    /// Removes a token.
    fn remove(&mut self, ctx: &mut EventCtx, token: usize) {
        if token < self.tokens.len() {
            self.tokens.remove(token);
            self.selected = None;
            self.announce(ctx);
        }
    }

    /// Selects the token pressed, or presses its x.
    fn press(&mut self, cache: &WidgetCache, id: WidgetId, position: Point) {
        let token = self
            .chips
            .iter()
            .position(|chip| *chip == id)
            .filter(|token| *token < self.tokens.len());

        self.cancel_press();
        self.selected = None;

        if let Some(token) = token {
            if self.on_cross(cache, token, self.local(cache, position)) {
                self.pressed_cross = Some(token);
            } else {
                self.selected = Some(token);
                self.drag = Some(Drag {
                    from: token,
                    start: position,
                    to: None,
                });
            }
        }
    }

    /// Returns a point in the window relative to the token field.
    fn local(&self, cache: &WidgetCache, position: Point) -> Point {
        let corner = self.absolute(cache, self.get_id());

        point(position.x - corner.x, position.y - corner.y)
    }

    /// Follows the pointer with the pressed token.
    fn drag_to(&mut self, cache: &WidgetCache, position: Point) {
        let Some(mut drag) = self.drag else {
            return;
        };
        let far = (position.x - drag.start.x).abs() >= DRAG_DISTANCE
            || (position.y - drag.start.y).abs() >= DRAG_DISTANCE;

        if drag.to.is_none() && !far {
            return;
        }

        let rects: Vec<Rect> = (0..self.tokens.len())
            .filter_map(|token| self.chip_rect(cache, token))
            .collect();
        let at = self.local(cache, position);
        let gap = gap_at(&rects, at, self.is_rtl());

        drag.to = Some(gap);
        self.drag = Some(drag);
        self.set_mark(mark_at(&rects, gap, at, self.is_rtl()));
    }

    /// Ends a press: removes the token whose x was clicked, or drops the dragged token.
    fn release(&mut self, cache: &WidgetCache, ctx: &mut EventCtx, position: Point) {
        let (cross, drag) = (self.pressed_cross, self.drag);

        self.cancel_press();

        if let Some(token) = cross
            && self.on_cross(cache, token, self.local(cache, position))
        {
            self.remove(ctx, token);
        }

        if let Some(Drag {
            from,
            to: Some(gap),
            ..
        }) = drag
            && from < self.tokens.len()
        {
            // The token itself leaves a place before the gaps after it.
            let to = if gap > from { gap - 1 } else { gap };

            if to != from {
                let token = self.tokens.remove(from);

                self.tokens.insert(to, token);
                self.selected = Some(to);
                self.announce(ctx);
            }
        }
    }

    /// Finds the suggestion the button was released on.
    fn row_at(&self, cache: &WidgetCache, id: WidgetId, position: Point) -> Option<usize> {
        let row = cache.get_as::<ListRow>(id)?;
        let corner = self.absolute(cache, id);
        let extent = row.get_size();

        Rect::new(corner.x, corner.y, extent.w, extent.h)
            .contains(position.x, position.y)
            .then(|| row.index())
            .flatten()
    }

    /// Lists the suggestions for the text and opens the list, or closes it when there are none.
    fn show_suggestions(&mut self, cache: &mut WidgetCache, field: WidgetId, list: WidgetId) {
        let text = cache
            .get_as::<TextField>(field)
            .map(TextField::text)
            .unwrap_or_default();
        let text = text.trim();

        self.matches = if cache.focused() == Some(field) {
            matching(&self.suggestions, text)
                .filter(|entry| !(self.unique && self.tokens.contains(*entry)))
                .cloned()
                .collect()
        } else {
            Vec::new()
        };

        if self.matches.is_empty() {
            cache.close_popup(list);
            return;
        }

        let highlight = self.matches.iter().position(|entry| entry == text);

        self.place_list(cache, list);

        let extent = self.arrangement.borrow().list_size;

        if let Some(view) = cache.get_as_mut::<ListView>(list) {
            view.set_size(extent);

            if let Some(model) = view.model_mut::<VecModel>() {
                model.reset(self.matches.clone());
            }
        }

        // The list reads its new rows, which clears its selection, before one is highlighted.
        // It exists, so arranging cannot fail.
        let _ = cache.arrange_parts(list);

        if let Some(view) = cache.get_as_mut::<ListView>(list) {
            view.select(highlight.unwrap_or(0));
        }

        let _ = cache.arrange_parts(list);

        if !cache.is_popup_open(list) {
            // Passive: the text field keeps the keys.  The list exists and is closed, so opening
            // cannot fail.
            let _ = cache.open_passive_popup(list, self.get_id());
        }
    }

    /// Works out the list's size, and whether it goes under the field or, when only that side
    /// has the room, above it.
    fn place_list(&self, cache: &WidgetCache, list: WidgetId) {
        let row_height = cache
            .get_as::<ListView>(list)
            .map_or(1, ListView::get_row_height)
            .max(1);
        let bounds = self.get_size();
        let top = self.absolute(cache, self.get_id()).y;
        let window = cache
            .get(ROOT_WIDGET_ID)
            .map_or(0, |root| root.get_size().h as i32);
        let fits =
            |room: i32| ((room.max(0) as u32).saturating_sub(LIST_FRAME) / row_height) as usize;
        let wanted = self.matches.len().min(LIST_ROWS);
        let below = fits(window - top - bounds.h as i32);
        let above = fits(top);
        let up = below < wanted && above > below;
        let rows = wanted.min(if up { above } else { below }).max(1);
        let longest = self
            .matches
            .iter()
            .map(|entry| entry.chars().count())
            .max()
            .unwrap_or(0) as u32;
        let width = (longest * CHAR_WIDTH + LIST_ROOM)
            .max(LIST_WIDTH)
            .min(bounds.w.saturating_sub(2 * RING));
        let mut arrangement = self.arrangement.borrow_mut();

        arrangement.list_size = size(width, rows as u32 * row_height + LIST_FRAME);
        arrangement.list_above = up;
    }

    /// Shows the tokens in the boxes, adding boxes when there are too few.  Returns whether they
    /// need to be laid out again.
    fn show_tokens(&mut self, cache: &mut WidgetCache) -> bool {
        let mut changed = false;

        while self.chips.len() < self.tokens.len() {
            self.chips
                .push(cache.add_child(self.get_id(), Box::new(Chip::new())));
        }

        let enabled = self.is_enabled();

        for (index, id) in self.chips.iter().enumerate() {
            let Some(chip) = cache.get_as_mut::<Chip>(*id) else {
                continue;
            };
            let token = self.tokens.get(index);

            if let Some(token) = token {
                changed |= chip.bind(token, self.selected == Some(index));
            }

            if chip.is_hidden() != token.is_none() {
                chip.set_hidden(token.is_none());
                changed = true;
            }

            if chip.is_enabled() != enabled {
                chip.set_enabled(enabled);
            }
        }

        changed
    }

    /// Reads the text field, and keeps its look: no ring of its own, and no caret while a token
    /// is selected.
    fn sync_field(&mut self, cache: &mut WidgetCache, field: WidgetId) {
        let paper = self.style().background.unwrap_or(Color::WHITE);
        let Some(widget) = cache.get_as_mut::<TextField>(field) else {
            return;
        };
        let mut state = widget.state();

        if state.contains(VisualState::FOCUSED) {
            state.set(VisualState::FOCUSED, false);
            widget.set_state(state);
        }

        // The caret takes the border's color, and the text field draws no border here.
        let caret = self.selected.map(|_| paper);
        let mut style = widget.appearance().get(VisualState::empty()).clone();

        if style.border_color != caret {
            style.border_color = caret;
            widget.set_style(VisualState::empty(), style);
        }

        self.text = widget.text();
        self.at_start = widget.caret() == 0 && widget.selected_text().is_empty();
        self.stale = false;
    }

    /// Follows the focus: the ring shows while the text field has it, and without it no token
    /// stays selected and no suggestions stay open.
    fn sync_focus(&mut self, cache: &mut WidgetCache, field: WidgetId, list: WidgetId) {
        let focused = cache.focused() == Some(field);

        if focused != self.focused {
            self.focused = focused;
            self.set_invalidated(true);

            if !focused {
                self.selected = None;
                self.cancel_press();
                cache.close_popup(list);
            }
        }
    }

    /// Passes the enabled state on to the parts when it changed.
    fn sync_enabled(&mut self, cache: &mut WidgetCache, field: WidgetId, list: WidgetId) {
        let enabled = self.is_enabled();

        if enabled == self.parts_enabled {
            return;
        }

        self.parts_enabled = enabled;

        for id in [field, list] {
            if let Some(part) = cache.get_mut(id) {
                part.set_enabled(enabled);
            }
        }

        if !enabled {
            self.requests.clear();
            self.pressing = false;
            self.selected = None;
            self.cancel_press();
            cache.close_popup(list);
        }
    }

    /// Tells the layout what changed, and takes the height it worked out.  A parent with a
    /// layout does that itself.  With `changed`, other tokens are shown than before.
    fn fit(&mut self, cache: &WidgetCache, field: WidgetId, list: WidgetId, changed: bool) {
        let asked = self.requested_size();

        // A height the widget did not choose is the application's.
        if self.fitted != Some(asked.h) {
            self.min_height = asked.h;
        }

        let text_width = (self.text.chars().count() as u32 * CHAR_WIDTH + TEXT_ROOM).max(MIN_TEXT);
        let known = self.arrangement.borrow().clone();
        let now = Arrangement {
            field: Some(field),
            list: Some(list),
            text_width,
            asked: size(asked.w, self.min_height),
            ..known.clone()
        };

        if changed || now != known {
            *self.arrangement.borrow_mut() = now;
            self.request_layout();
            // The layout runs next; its height is read after it.
            self.request_arrange_parts();
            return;
        }

        let laid_out = cache
            .get(self.get_parent())
            .is_some_and(|parent| parent.has_layout());

        if !laid_out
            && let Some(hint) = cache.measured_hint(self.get_id())
            && hint.preferred.h != self.get_size().h
        {
            self.set_size(size(self.get_size().w, hint.preferred.h));
            self.fitted = Some(hint.preferred.h);
        }
    }
}

/// Finds the suggestions that start with a text, ignoring case.
fn matching<'a>(suggestions: &'a [String], text: &str) -> impl Iterator<Item = &'a String> {
    let start = text.to_lowercase();

    suggestions
        .iter()
        .filter(move |entry| !start.is_empty() && entry.to_lowercase().starts_with(&start))
}

/// Returns whether a point is level with a token, counting half the space around it.
fn level(rect: &Rect, at: Point) -> bool {
    let half = SPACING as i32 / 2;

    at.y >= rect.y - half && at.y < rect.y + rect.h as i32 + half
}

/// Returns the gap between tokens nearest a point: how many tokens come before it.
fn gap_at(tokens: &[Rect], at: Point, rtl: bool) -> usize {
    tokens
        .iter()
        .filter(|rect| {
            let center = rect.x + rect.w as i32 / 2;
            let passed = if rtl { at.x < center } else { at.x > center };

            at.y >= rect.y && !level(rect, at) || level(rect, at) && passed
        })
        .count()
}

/// Returns the line that shows a gap: after the token before it if that one is level with the
/// pointer, or else before the token after it.
fn mark_at(tokens: &[Rect], gap: usize, at: Point, rtl: bool) -> Option<Rect> {
    let before = gap.checked_sub(1).and_then(|token| tokens.get(token));
    let after = tokens.get(gap);
    let (rect, at_end) = match (before, after) {
        (Some(before), None) => (before, true),
        (Some(before), Some(_)) if level(before, at) => (before, true),
        (_, Some(after)) => (after, false),
        (None, None) => return None,
    };
    let x = if at_end != rtl {
        rect.x + rect.w as i32 + 1
    } else {
        rect.x - 1 - MARK_WIDTH as i32
    };

    Some(Rect::new(x, rect.y, MARK_WIDTH, rect.h))
}

impl Widget for TokenField {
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

    /// Enables or disables the widget and, before the next frame, its parts.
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

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);
        let joiner = self.joiner();

        list.extend([
            Property::text("separators", self.separators.iter().collect::<String>()),
            Property::bool("unique", self.unique),
            Property::text("suggestions", self.suggestions.join(&joiner)),
            Property::text("tokens", self.tokens.join(&joiner)),
        ]);

        list
    }

    /// Sets a property by name; the widget's own, or else a core property.  `suggestions` and
    /// `tokens` are split at the separators (at commas when there are none).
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
    /// property, it is read only, or the value is the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "separators" => {
                let separators = expect_text(name, value)?.chars().collect();

                track(self, |w| w.separators = separators)
            }
            "unique" => {
                let on = expect_bool(name, value)?;

                track(self, |w| w.unique = on)
            }
            "suggestions" => {
                let entries = self.split(expect_text(name, value)?);

                track(self, |w| w.set_suggestions(entries))
            }
            "tokens" => {
                let tokens = self.split(expect_text(name, value)?);

                track(self, |w| w.set_tokens(tokens))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A group whose value is the tokens; the tokens and the text field inside it describe
    /// themselves.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group).with_value(self.tokens.join(", "))
    }

    /// Draws the frame, the ring around it while the text field has the focus, and the line that
    /// shows where a dragged token goes.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the widget.
    fn paint(&self, p: &mut dyn Painter) {
        let Size { w, h } = self.get_size();
        let style = self.style();
        let ink = style.border_color.unwrap_or(Color::BLACK);
        let frame = Rect::new(
            RING as i32,
            RING as i32,
            w.saturating_sub(2 * RING),
            h.saturating_sub(2 * RING),
        );

        if self.get_color().a == 0 {
            p.erase_rect(Rect::new(0, 0, w, h));
        } else {
            paint::fill(p, self.get_color());
        }

        p.fill_rect(frame, style.background.unwrap_or(Color::WHITE));
        paint::border_rect(p, frame, ink, style.border_width.unwrap_or(1));

        if self.focused {
            p.rect(Rect::new(0, 0, w, h), ink);
        }

        if let Some(mark) = self.mark {
            p.fill_rect(mark, ink);
        }
    }

    /// Asks for events before the parts get them, so the keys that work the tokens do not reach
    /// the text field.
    ///
    /// # Returns
    ///
    /// `true`.
    fn handles_capture(&self) -> bool {
        true
    }

    /// Takes the keys that work the tokens and the suggestions before the text field sees them,
    /// and follows the mouse and the focus.
    ///
    /// # Arguments
    ///
    /// * `event` - The event on its way to a part, or an engine event.
    /// * `ctx` - Tells the phase of delivery, and gives the text field the focus.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys and text the token field uses; otherwise
    /// [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let Some(field) = self.parts.get(FIELD_PART) else {
            return Propagation::Continue;
        };

        if ctx.phase() == EventPhase::Bubble {
            return Propagation::Continue;
        }

        match event {
            Event::Engine(EngineEvent::FocusChanged { old, new }) => {
                if *old == Some(field) || *new == Some(field) {
                    self.request_arrange_parts();
                }

                Propagation::Continue
            }
            // Keys for the text field's context menu are not the token field's.
            Event::KeyPressed {
                id, key, modifiers, ..
            } if *id == field => self.handle_key(*key, *modifiers),
            Event::TextEntered { id, text } if *id == field => self.handle_text(text),
            Event::TextComposing { id, .. } if *id == field => {
                self.stale = true;
                self.select(None);
                self.request_arrange_parts();
                Propagation::Continue
            }
            _ => {
                self.handle_pointer(event, field, ctx);
                Propagation::Continue
            }
        }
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

impl Composite for TokenField {
    /// Creates the text field, without a border of its own, and the hidden list.  The list takes
    /// no focus, so the text field keeps it.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut field = TextField::new();
        let mut list = ListView::new(VecModel::default()).max_visible_rows(LIST_ROWS);

        field.set_style(
            VisualState::empty(),
            StateStyle::default().with_border_width(0),
        );
        list.set_behavior(Behavior::OVERLAY);
        list.set_hidden(true);

        parts.add(FIELD_PART, field);
        parts.add(LIST_PART, list);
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

    /// Notes that the user edited the text.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused: the tokens are announced when the parts are synced.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if matches!(event, Event::TextChanged { .. }) && self.parts.get(FIELD_PART) == Some(part) {
            self.stale = true;
            self.select(None);
            self.push(Request::Typed);
        }
    }

    /// Does what was asked since the last time, and brings the tokens on screen, the text field,
    /// and the widget's height up to date.  The parts are placed by the widget's layout.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Posts [`TokensChanged`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let (Some(field), Some(list)) = (self.parts.get(FIELD_PART), self.parts.get(LIST_PART))
        else {
            return;
        };

        self.sync_enabled(cache, field, list);
        self.sync_focus(cache, field, list);

        for request in std::mem::take(&mut self.requests) {
            self.apply(cache, ctx, (field, list), request);
        }

        self.open = cache.is_popup_open(list);

        let changed = self.show_tokens(cache);

        self.sync_field(cache, field);
        self.fit(cache, field, list, changed);
    }
}

/// Returns the part of `after` that an edit of `before` put in: what is left without the start and
/// the end they share.
fn inserted<'a>(before: &str, after: &'a str) -> &'a str {
    let start: usize = before
        .chars()
        .zip(after.chars())
        .take_while(|(old, new)| old == new)
        .map(|(_, new)| new.len_utf8())
        .sum();
    let (before, after) = (&before[start..], &after[start..]);
    let end: usize = before
        .chars()
        .rev()
        .zip(after.chars().rev())
        .take_while(|(old, new)| old == new)
        .map(|(_, new)| new.len_utf8())
        .sum();

    &after[..after.len() - end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inserted_text_is_what_an_edit_put_in() {
        assert_eq!(inserted("", "a,b"), "a,b");
        assert_eq!(inserted("ana,bob", "ana@,bob"), "@");
        assert_eq!(inserted("ana,bob", "an,bob"), "");
        assert_eq!(inserted("a,b", "c;d"), "c;d");
        assert_eq!(inserted("é,é", "éè,é"), "è");
        assert_eq!(inserted("aa", "aaa"), "a");
    }

    /// Two tokens on a line, and one on the next.
    const TOKENS: [Rect; 3] = [
        Rect {
            x: 6,
            y: 5,
            w: 50,
            h: 22,
        },
        Rect {
            x: 60,
            y: 5,
            w: 50,
            h: 22,
        },
        Rect {
            x: 6,
            y: 31,
            w: 50,
            h: 22,
        },
    ];

    #[test]
    fn a_gap_is_counted_from_the_first_token() {
        let gap = |x, y| gap_at(&TOKENS, point(x, y), false);

        assert_eq!(gap(10, 10), 0);
        assert_eq!(gap(50, 10), 1);
        assert_eq!(gap(200, 10), 2);
        assert_eq!(gap(10, 40), 2);
        assert_eq!(gap(200, 40), 3);
        assert_eq!(gap(10, -20), 0);
        assert_eq!(gap(10, 200), 3);
    }

    #[test]
    fn a_gap_at_the_end_of_a_line_is_shown_there() {
        let mark = |x, y| {
            let at = point(x, y);

            mark_at(&TOKENS, gap_at(&TOKENS, at, false), at, false).map(|mark| (mark.x, mark.y))
        };

        assert_eq!(mark(10, 10), Some((3, 5)));
        assert_eq!(mark(200, 10), Some((111, 5)));
        assert_eq!(mark(10, 40), Some((3, 31)));
        assert_eq!(mark(200, 40), Some((57, 31)));
        assert_eq!(mark_at(&[], 0, point(0, 0), false), None);
    }

    #[test]
    fn right_to_left_a_gap_is_counted_from_the_right() {
        let tokens = [TOKENS[1], TOKENS[0]];
        let at = point(100, 10);

        assert_eq!(gap_at(&tokens, at, true), 0);
        assert_eq!(gap_at(&tokens, point(20, 10), true), 2);
        assert_eq!(mark_at(&tokens, 0, at, true).unwrap().x, 111);
    }

    #[test]
    fn suggestions_match_by_their_start_in_any_case() {
        let entries = ["SDL2", "gui", "sdl3"].map(String::from);
        let found = |text| matching(&entries, text).cloned().collect::<Vec<_>>();

        assert_eq!(found("sd"), ["SDL2", "sdl3"]);
        assert!(found("dl").is_empty());
        assert!(found("").is_empty());
    }
}
