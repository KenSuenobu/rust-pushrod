// Combo box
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
//! # Combo box
//!
//! A [`ComboBox`] is a text field with a drop-down list of suggestions: the user picks a common
//! value from the list, or types any other text.
//!
//! ```text
//!   Idle                      Typing filters            Chosen
//!   ┌────────────────┬───┐    ┌────────────────┬───┐    ┌────────────────┬───┐
//!   │ Helvetica      │ ▼ │    │ Co|            │ ▼ │    │ Courier        │ ▼ │
//!   └────────────────┴───┘    ├────────────────┴───┤    └────────────────┴───┘
//!                             │████Courier█████████│
//!                             │    Courier New     │
//!                             └────────────────────┘
//! ```
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Closed
//!     Closed --> Open: type (matches), or arrow button, Up, or Down (every item)
//!     Open --> Open: type (TextChanged), Up, or Down
//!     Open --> Closed: choose an item (SelectionChanged)
//!     Open --> Closed: Escape, Tab, a press outside, or no match
//! ```
//!
//! # Filtering
//!
//! While the user types, the list shows the items that start with the text, ignoring case, and
//! closes when there are none.  The item equal to the text is highlighted, or else the first
//! match.  The arrow button always lists every item.
//!
//! # Parts
//!
//! The combo box is a [`Composite`] of a `"field"` ([`TextField`]), a `"button"`
//! ([`GlyphButton`]), and a `"list"` ([`ListView`]), which floats above the other widgets while
//! it is open.  [`ComboBox::typed_parts`](TypedParts::typed_parts) returns their IDs, so each can
//! be restyled like any other widget.  [`ComboBox::add_item`] and [`ComboBox::remove_item`] change
//! the items.
//!
//! # Mouse
//!
//! A click on the arrow button opens the list, or closes it.  A click on an item chooses it: its
//! text fills the field and the list closes.  A press outside closes the list and keeps the text.
//!
//! # Keyboard
//!
//! The field has the keyboard focus the whole time, so its editing keys always work.
//!
//! | List | Key | What it does |
//! |---|---|---|
//! | Closed | Up, Down | Opens the list with every item |
//! | Open | Up, Down, Page Up, Page Down | Move the highlight |
//! | Open | Return | Chooses the highlighted item |
//! | Open | Escape | Closes the list and keeps the text |
//! | Open | Tab | Moves the focus on, closes the list, and keeps the text |
//!
//! # Events
//!
//! - `TextChanged { id }` when the user edits the text; read it with [`ComboBox::text`].
//! - `SelectionChanged { id }` when the user chooses an item from the list; read it with
//!   [`ComboBox::selected`].  The text has changed too, with no `TextChanged`.
//!
//! Both are emitted just before the next frame, once the combo box has read its parts.  Changes
//! from code emit nothing.  Opening and closing the list emit `EngineEvent::MenuOpened` and
//! `EngineEvent::MenuClosed`, and the parts emit their own events under their own IDs (such as
//! the field's `EditingFinished`).
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_widgets::combo_box::ComboBox;
//!
//! let mut engine: Engine<String> = Engine::new(size(400, 300), 60);
//! let font = engine.add_widget(
//!     ComboBox::new(["Courier", "Courier New", "Helvetica"])
//!         .with_text("Helvetica")
//!         .at(60, 14)
//!         .size(180, 26),
//! );
//!
//! engine.on_text_change(font, move |typed, ui| {
//!     if let Some(combo) = ui.widgets().get_as::<ComboBox>(font) {
//!         *typed = combo.text().to_string();
//!     }
//! });
//!
//! let combo = engine.widgets().get_as::<ComboBox>(font).unwrap();
//!
//! assert_eq!(combo.text(), "Helvetica");
//! assert_eq!(combo.selected(), Some(2));
//! ```

use crate::glyph_button::GlyphButton;
use crate::list_view::{ListRow, ListView, VecModel};
use crate::text_field::TextField;
use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::composite::{Composite, PartList, PartsBuilder, TypedParts};
use pushrod::error::Result;
use pushrod::event::{EngineEvent, Event, EventCtx, EventMask, EventPhase, Propagation};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter};
use pushrod::properties::{Property, core_properties, expect_text, set_core_property, track};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, VisualState, Widget, WidgetCore, WidgetId};

/// The name of the combo box's text field part.
pub const FIELD_PART: &str = "field";

/// The name of the combo box's arrow button part.
pub const BUTTON_PART: &str = "button";

/// The name of the combo box's drop-down list part.
pub const LIST_PART: &str = "list";

/// The default height of a combo box, in pixels, with the room for the field's focus ring.
pub const COMBO_HEIGHT: u32 = 26;

/// The default for the most rows the open list shows before it scrolls.
pub const DEFAULT_VISIBLE_ROWS: usize = 8;

/// The width of the arrow button, in pixels.
const BUTTON_WIDTH: u32 = 22;

/// The room around the field's edit area for its focus ring, in pixels.  The button and the list
/// line up with the edit area, so they are inset by it too.
const RING: u32 = 2;

/// The height of the list's frame, top and bottom together, in pixels.
const LIST_FRAME: u32 = 2;

/// A combo box's parts by role.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ComboBoxParts {
    /// The text field: a [`TextField`].
    pub field: WidgetId,
    /// The arrow button: a [`GlyphButton`].
    pub button: WidgetId,
    /// The drop-down list: a [`ListView`] of a [`VecModel`], hidden until it opens.
    pub list: WidgetId,
}

/// How a key moves the highlight in the open list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Up,
    Down,
    PageUp,
    PageDown,
}

impl Step {
    /// Maps a key to the way it moves the highlight.
    ///
    /// # Arguments
    ///
    /// * `key` - The key pressed.
    ///
    /// # Returns
    ///
    /// The step, or `None` for a key that does not move the highlight.
    fn from_key(key: Key) -> Option<Self> {
        match key {
            Key::Up => Some(Self::Up),
            Key::Down => Some(Self::Down),
            Key::PageUp => Some(Self::PageUp),
            Key::PageDown => Some(Self::PageDown),
            _ => None,
        }
    }

    /// Returns the row the highlight moves to.
    ///
    /// # Arguments
    ///
    /// * `from` - The highlighted row, or `None` when no row is highlighted.
    /// * `count` - How many rows the list has, at least `1`.
    /// * `page` - How many rows a page moves.
    ///
    /// # Returns
    ///
    /// The row, always less than `count`.
    fn target(self, from: Option<usize>, count: usize, page: usize) -> usize {
        let last = count.saturating_sub(1);

        match (self, from) {
            (Self::Down | Self::PageDown, None) => 0,
            (Self::Up | Self::PageUp, None) => last,
            (Self::Up, Some(row)) => row.saturating_sub(1),
            (Self::Down, Some(row)) => (row + 1).min(last),
            (Self::PageUp, Some(row)) => row.saturating_sub(page),
            (Self::PageDown, Some(row)) => (row + page).min(last),
        }
    }
}

/// Something that happened to the combo box, applied the next time its parts are synced (when it
/// can reach them through the cache).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    /// The user edited the field's text.
    Typed,
    /// The keyboard focus left the field.
    FieldLeft,
    /// Open the list with every item, unless it is open.
    Open,
    /// Open the list, or close it if it is open.
    Toggle,
    /// Close the list.
    Close,
    /// Move the highlight.
    Move(Step),
    /// Choose the highlighted item.
    Choose,
    /// The left button was released on a part other than the field, at a point in the window.
    Released(WidgetId, Point),
    /// The items changed.
    Refresh,
}

/// A text field with a drop-down list of suggestions.
///
/// See the [module documentation](self) for the mouse and keyboard behavior, the parts, and the
/// events.
#[derive(Debug)]
pub struct ComboBox {
    core: WidgetCore,
    parts: PartList,
    items: Vec<String>,
    /// The field's text, as of the last sync.
    text: String,
    /// Text set from code that the field does not have yet.
    pending_text: Option<String>,
    /// What the listed items start with; empty while every item is listed.
    filter: String,
    /// The index of the item each row of the list shows.
    matches: Vec<usize>,
    max_rows: usize,
    requests: Vec<Request>,
    /// Whether the list was open at the last sync, or was just asked to close.
    open: bool,
    /// Where the list goes while it is open, relative to the combo box.
    list_rect: Rect,
    /// Whether the left button is held after a press on the button or the list.
    pressing: bool,
    /// Whether the parts were enabled at the last sync.
    parts_enabled: bool,
}

impl Widget for ComboBox {
    /// Returns the combo box's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the combo box's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the combo box and, at the next sync, its parts.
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

    /// Lists the widget's properties: the core properties, then `text`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("text", self.text.clone()));
        list
    }

    /// Sets a property by name; `text`, or else a core property.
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
            "text" => {
                let text = expect_text(name, value)?;

                track(self, |w| w.set_text(text))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the combo box to a screen reader.
    ///
    /// # Returns
    ///
    /// A group whose value is the text; the field, the button, and the list inside it describe
    /// themselves.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group).with_value(self.text.clone())
    }

    /// Fills the combo box's background, which shows only around the parts.  It is transparent
    /// until set with `set_color`; the parts draw everything else.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the combo box.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();

        if self.get_color().a == 0 {
            p.erase_rect(Rect::new(0, 0, bounds.w, bounds.h));
        } else {
            paint::fill(p, self.get_color());
        }
    }

    /// Asks for events before the parts get them, so the keys that work the list do not reach
    /// the field.
    ///
    /// # Returns
    ///
    /// `true`.
    fn handles_capture(&self) -> bool {
        true
    }

    /// Takes the keys that work the list before the field sees them, follows the mouse button
    /// over the button and the list, and notes when the focus leaves the field.
    ///
    /// # Arguments
    ///
    /// * `event` - The event on its way to a part, or an engine event.
    /// * `ctx` - Tells the phase of delivery.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys the list uses; otherwise [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let field = self.parts.get(FIELD_PART);

        if let Event::Engine(EngineEvent::FocusChanged { old: Some(old), .. }) = event {
            if Some(*old) == field {
                self.push(Request::FieldLeft);
            }

            return Propagation::Continue;
        }

        if ctx.phase() != EventPhase::Capture {
            return Propagation::Continue;
        }

        match event {
            // Keys for the field's context menu are not the combo box's.
            Event::KeyPressed {
                id, key, modifiers, ..
            } if Some(*id) == field => self.handle_key(*key, *modifiers),
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                ..
            } if Some(*id) != field => {
                self.pressing = true;
                Propagation::Continue
            }
            Event::PointerReleased {
                id,
                button: MouseButton::Left,
                position,
                ..
            } if Some(*id) != field => {
                self.push(Request::Released(*id, *position));
                Propagation::Continue
            }
            _ => Propagation::Continue,
        }
    }

    /// Returns the combo box as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the combo box as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for ComboBox {
    /// Creates the field, the arrow button (drawn over the end of the field's focus ring), and
    /// the hidden list.  The list takes no focus, so the field keeps it.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let text = self.pending_text.take().unwrap_or_default();
        let mut list = ListView::new(VecModel::default()).max_visible_rows(self.max_rows);

        list.set_behavior(Behavior::OVERLAY);
        list.set_hidden(true);

        parts.add(FIELD_PART, TextField::new().with_text(&text));
        parts.add(BUTTON_PART, GlyphButton::new('▼'));
        parts.add(LIST_PART, list);
    }

    /// Returns the combo box's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the combo box's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Brings the parts and the combo box up to date: passes on text set from code and the
    /// enabled state, applies what happened since the last time, and keeps the arrow button
    /// pressed while the list is open.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Emits `TextChanged` and `SelectionChanged`.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        if self.parts.is_empty() {
            return;
        }

        let parts = self.typed_parts();

        self.sync_enabled(cache, &parts);

        if let Some(text) = self.pending_text.take()
            && let Some(field) = cache.get_as_mut::<TextField>(parts.field)
        {
            field.set_text(&text);
        }

        for request in std::mem::take(&mut self.requests) {
            self.apply(cache, ctx, &parts, request);
        }

        self.read_text(cache, parts.field);

        let was_open = std::mem::replace(&mut self.open, cache.is_popup_open(parts.list));

        if self.open || (was_open && !self.pressing) {
            self.show_pressed(cache, parts.button);
        }
    }

    /// Mirrors the parts in a right-to-left combo box: the arrow button is at the left.
    ///
    /// # Returns
    ///
    /// `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Places the field at the left, the arrow button against the right edge of its edit area,
    /// and the open list under both.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        if self.parts.is_empty() {
            return Vec::new();
        }

        let parts = self.typed_parts();
        let bounds = self.get_size();
        let field_width = bounds.w.saturating_sub(BUTTON_WIDTH);
        let button = Rect::new(
            field_width.saturating_sub(RING) as i32,
            RING as i32,
            BUTTON_WIDTH,
            bounds.h.saturating_sub(2 * RING),
        );

        vec![
            (parts.field, Rect::new(0, 0, field_width, bounds.h)),
            (parts.button, button),
            (parts.list, self.list_rect),
        ]
    }

    /// Notes that the user edited the field or clicked the arrow button.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Not used.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        let request = match (self.parts.name_of(part), event) {
            (Some(FIELD_PART), Event::TextChanged { .. }) => Request::Typed,
            (
                Some(BUTTON_PART),
                Event::Clicked {
                    button: MouseButton::Left,
                    ..
                },
            ) => Request::Toggle,
            _ => return,
        };

        self.push(request);
    }
}

impl TypedParts for ComboBox {
    type Parts = ComboBoxParts;

    /// Returns the combo box's parts by role.
    ///
    /// # Returns
    ///
    /// The IDs of the field, the button, and the list; each is [`ROOT_WIDGET_ID`] before the
    /// combo box is added to a `WidgetCache`.
    fn typed_parts(&self) -> ComboBoxParts {
        let id = |name| self.parts.get(name).unwrap_or(ROOT_WIDGET_ID);

        ComboBoxParts {
            field: id(FIELD_PART),
            button: id(BUTTON_PART),
            list: id(LIST_PART),
        }
    }
}

impl ComboBox {
    /// Creates a combo box with an empty field.
    ///
    /// It is 180 by [`COMBO_HEIGHT`] pixels at the upper left-hand corner of its parent, and its
    /// list shows up to [`DEFAULT_VISIBLE_ROWS`] rows before it scrolls.  As in a [`TextField`],
    /// the outer two pixels are room for the focus ring.
    ///
    /// ```rust
    /// use pushrod_widgets::combo_box::ComboBox;
    ///
    /// let font = ComboBox::new(["Courier", "Helvetica"]).at(60, 14);
    ///
    /// assert_eq!(font.items(), ["Courier", "Helvetica"]);
    /// assert_eq!(font.text(), "");
    /// assert_eq!(font.selected(), None);
    /// ```
    ///
    /// # Arguments
    ///
    /// * `items` - The suggestions, top to bottom.
    ///
    /// # Returns
    ///
    /// The new `ComboBox`.
    pub fn new<I, S>(items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let mut core = WidgetCore::new(point(0, 0), size(180, COMBO_HEIGHT));

        // Engine events tell when the focus leaves the field.
        core.set_event_mask(EventMask::KEYBOARD | EventMask::POINTER_BUTTONS | EventMask::ENGINE);

        Self {
            core,
            parts: PartList::new(),
            items: items.into_iter().map(Into::into).collect(),
            text: String::new(),
            pending_text: None,
            filter: String::new(),
            matches: Vec::new(),
            max_rows: DEFAULT_VISIBLE_ROWS,
            requests: Vec::new(),
            open: false,
            list_rect: Rect::new(0, 0, 0, 0),
            pressing: false,
            parts_enabled: true,
        }
    }

    /// Sets the upper left-hand corner, relative to the parent `Widget`.
    ///
    /// # Arguments
    ///
    /// * `x` - Horizontal position in pixels.
    /// * `y` - Vertical position in pixels.
    ///
    /// # Returns
    ///
    /// The combo box, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height, with the arrow button and the room for the focus ring.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The combo box, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets the text to start with; it need not be one of the items.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// The combo box, for chaining.
    #[must_use]
    pub fn with_text(mut self, text: &str) -> Self {
        self.set_text(text);
        self
    }

    /// Sets how many rows the open list shows before it scrolls.  Call it before the combo box is
    /// added to the window.
    ///
    /// # Arguments
    ///
    /// * `rows` - The most rows, at least `1`.
    ///
    /// # Returns
    ///
    /// The combo box, for chaining.
    #[must_use]
    pub fn max_visible_rows(mut self, rows: usize) -> Self {
        self.max_rows = rows.max(1);
        self
    }

    /// Returns the text in the field.
    ///
    /// # Returns
    ///
    /// The text, as of the last time the parts were synced (before each frame that changed it,
    /// and before `TextChanged` and `SelectionChanged` are delivered).
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Replaces the text in the field.  Nothing is emitted, and the list does not open.
    ///
    /// # Arguments
    ///
    /// * `text` - The new text; line breaks and other control characters are dropped.
    pub fn set_text(&mut self, text: &str) {
        self.text = text.chars().filter(|c| !c.is_control()).collect();
        self.pending_text = Some(self.text.clone());
        self.request_arrange_parts();
    }

    /// Returns the item the field shows.
    ///
    /// # Returns
    ///
    /// The index of the first item equal to the text, or `None` for any other text.
    pub fn selected(&self) -> Option<usize> {
        self.items.iter().position(|item| *item == self.text)
    }

    /// Returns the items.
    ///
    /// # Returns
    ///
    /// The suggestions, top to bottom, whether or not the list shows them now.
    pub fn items(&self) -> &[String] {
        &self.items
    }

    /// Adds an item at the end.  An open list is updated.
    ///
    /// ```rust
    /// use pushrod_widgets::combo_box::ComboBox;
    ///
    /// let mut font = ComboBox::new(["Courier", "Helvetica"]);
    ///
    /// font.add_item("Times");
    /// assert_eq!(font.remove_item(0).as_deref(), Some("Courier"));
    /// assert_eq!(font.items(), ["Helvetica", "Times"]);
    /// ```
    ///
    /// # Arguments
    ///
    /// * `text` - The item's text.
    pub fn add_item(&mut self, text: impl Into<String>) {
        self.items.push(text.into());
        self.push(Request::Refresh);
    }

    /// Removes an item.  The field keeps its text, and an open list is updated.
    ///
    /// # Arguments
    ///
    /// * `index` - The item's index.
    ///
    /// # Returns
    ///
    /// The item's text, or `None` if there is no such item.
    pub fn remove_item(&mut self, index: usize) -> Option<String> {
        if index >= self.items.len() {
            return None;
        }

        self.push(Request::Refresh);
        Some(self.items.remove(index))
    }

    /// Returns whether the list is open.
    ///
    /// # Returns
    ///
    /// `true` from the sync after the list opened until it closes.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens the list with every item before the next frame, as the arrow button does, and gives
    /// the field the keyboard focus.  Close it again with `WidgetCache::close_popups`.
    pub fn show_list(&mut self) {
        self.push(Request::Open);
    }

    /// Records a request for the next sync and asks for one.
    ///
    /// # Arguments
    ///
    /// * `request` - What happened.
    fn push(&mut self, request: Request) {
        self.requests.push(request);
        self.request_arrange_parts();
    }

    /// Handles a key on its way to the field.
    ///
    /// # Arguments
    ///
    /// * `key` - The key pressed.
    /// * `modifiers` - The modifiers held.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys that work the list; otherwise
    /// [`Propagation::Continue`], so the field gets the key.
    fn handle_key(&mut self, key: Key, modifiers: Modifiers) -> Propagation {
        if modifiers.intersects(Modifiers::SHIFT | Modifiers::CTRL | Modifiers::GUI) {
            return Propagation::Continue;
        }

        let request = match (key, Step::from_key(key)) {
            (_, Some(step)) if self.open => Request::Move(step),
            (Key::Up | Key::Down, _) => Request::Open,
            (Key::Escape, _) if self.open => Request::Close,
            (Key::Return | Key::KpEnter, _) if self.open => Request::Choose,
            _ => return Propagation::Continue,
        };

        if matches!(request, Request::Close | Request::Choose) {
            // The list closes at the next sync; until then, keys belong to the field.
            self.open = false;
        }

        self.push(request);
        Propagation::Stop
    }

    /// Applies one request.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Emits `TextChanged` and `SelectionChanged`.
    /// * `parts` - The parts.
    /// * `request` - What happened.
    fn apply(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        parts: &ComboBoxParts,
        request: Request,
    ) {
        let open = cache.is_popup_open(parts.list);

        match request {
            Request::Typed => {
                self.read_text(cache, parts.field);

                // Text changed some other way, such as by an undo elsewhere, opens nothing.
                if cache.focused() == Some(parts.field) {
                    self.filter = self.text.to_lowercase();
                    self.show_matches(cache, parts.list);
                }

                ctx.emit(Event::TextChanged { id: self.get_id() });
            }
            Request::FieldLeft if cache.focused() != Some(parts.field) => {
                if self.pressing {
                    // A press on the button or the list moved the focus to a container.
                    cache.set_focus(parts.field);
                } else {
                    cache.close_popup(parts.list);
                }
            }
            Request::Toggle if open => {
                cache.close_popup(parts.list);
            }
            Request::Toggle | Request::Open if !open => {
                cache.set_focus(parts.field);
                self.filter.clear();
                self.show_matches(cache, parts.list);
            }
            Request::Close => {
                cache.close_popup(parts.list);
            }
            Request::Move(step) if open => {
                if let Some(list) = cache.get_as_mut::<ListView>(parts.list)
                    && !self.matches.is_empty()
                {
                    let from = list.selected_rows().first().copied();
                    let page = list.visible_rows().saturating_sub(1).max(1);

                    list.select(step.target(from, self.matches.len(), page));
                }
            }
            Request::Choose if open => {
                let row = cache
                    .get_as::<ListView>(parts.list)
                    .and_then(|list| list.selected_rows().first().copied());

                self.choose(cache, ctx, parts, row);
            }
            Request::Released(id, position) => {
                self.pressing = false;

                if open && let Some(row) = self.row_at(cache, id, position) {
                    self.choose(cache, ctx, parts, Some(row));
                }
            }
            Request::Refresh if open => self.show_matches(cache, parts.list),
            _ => {}
        }
    }

    /// Fills the field with the item a row shows, closes the list, and emits `SelectionChanged`.
    /// With no row, only closes the list.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Emits `SelectionChanged`.
    /// * `parts` - The parts.
    /// * `row` - The row of the list.
    fn choose(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        parts: &ComboBoxParts,
        row: Option<usize>,
    ) {
        cache.close_popup(parts.list);

        let item = row
            .and_then(|row| self.matches.get(row))
            .and_then(|&index| self.items.get(index));

        if let Some(item) = item
            && let Some(field) = cache.get_as_mut::<TextField>(parts.field)
        {
            field.set_text(item);
            cache.set_focus(parts.field);
            self.read_text(cache, parts.field);
            ctx.emit(Event::SelectionChanged { id: self.get_id() });
        }
    }

    /// Finds the row of the list a mouse button was released on.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the list's rows.
    /// * `id` - The `Widget` that was pressed.
    /// * `position` - Where the button was released, in window coordinates.
    ///
    /// # Returns
    ///
    /// The row, or `None` if `id` is not a row or the pointer left it before the release.
    fn row_at(&self, cache: &WidgetCache, id: WidgetId, position: Point) -> Option<usize> {
        let row = cache.get_as::<ListRow>(id)?;
        let corner = self.absolute(cache, id);
        let extent = row.get_size();

        Rect::new(corner.x, corner.y, extent.w, extent.h)
            .contains(position.x, position.y)
            .then(|| row.index())
            .flatten()
    }

    /// Returns where a `Widget` inside the combo box is in the window.  While the combo box syncs
    /// its parts it is out of the cache, which then counts its origin as zero.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache.
    /// * `id` - The `Widget`, or the combo box itself.
    ///
    /// # Returns
    ///
    /// The upper left-hand corner, in window coordinates.
    fn absolute(&self, cache: &WidgetCache, id: WidgetId) -> Point {
        let inside = cache.absolute_origin(id);
        let origin = self.get_origin();

        point(inside.x + origin.x, inside.y + origin.y)
    }

    /// Reads the field's text, so [`ComboBox::text`] returns it.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the field.
    /// * `field` - The field's ID.
    fn read_text(&mut self, cache: &WidgetCache, field: WidgetId) {
        if let Some(field) = cache.get_as::<TextField>(field) {
            self.text = field.text();
        }
    }

    /// Lists the items that start with the filter and opens the list, or closes it when there are
    /// none.  Highlights the item equal to the text, or else, while filtering, the first one.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the list.
    /// * `list` - The list's ID.
    fn show_matches(&mut self, cache: &mut WidgetCache, list: WidgetId) {
        self.matches = matching(&self.items, &self.filter);

        if self.matches.is_empty() {
            cache.close_popup(list);
            return;
        }

        let rows: Vec<String> = self
            .matches
            .iter()
            .filter_map(|&index| self.items.get(index).cloned())
            .collect();
        let exact = self
            .selected()
            .and_then(|item| self.matches.iter().position(|&index| index == item));
        let highlight = exact.or((!self.filter.is_empty()).then_some(0));
        let row_height = cache
            .get_as::<ListView>(list)
            .map_or(1, |view| view.get_row_height());

        self.list_rect = self.place_list(cache, row_height);

        if let Some(view) = cache.get_as_mut::<ListView>(list) {
            view.set_size(size(self.list_rect.w, self.list_rect.h));

            if let Some(model) = view.model_mut::<VecModel>() {
                model.reset(rows);
            }
        }

        // The list reads its new rows, which clears its selection, before one is highlighted.
        // It exists, so arranging cannot fail.
        let _ = cache.arrange_parts(list);

        if let Some(view) = cache.get_as_mut::<ListView>(list)
            && let Some(row) = highlight
        {
            view.select(row);
        }

        let _ = cache.arrange_parts(list);

        if !cache.is_popup_open(list) {
            // Passive: the field keeps the keys, so the user can go on typing.  The list exists
            // and is closed, so opening cannot fail.
            let _ = cache.open_passive_popup(list, self.get_id());
        }
    }

    /// Works out where the list goes: under the combo box, or above it when only that side has
    /// the room, with as many rows as fit in the window.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache, for the window's size.
    /// * `row_height` - The height of a row, in pixels.
    ///
    /// # Returns
    ///
    /// The list's rectangle, relative to the combo box.
    fn place_list(&self, cache: &WidgetCache, row_height: u32) -> Rect {
        let bounds = self.get_size();
        let top = self.absolute(cache, self.get_id()).y;
        let window = cache
            .get(ROOT_WIDGET_ID)
            .map_or(0, |root| root.get_size().h as i32);
        let wanted = self.matches.len().min(self.max_rows);
        let below = rows_in(window - top - bounds.h as i32, row_height);
        let above = rows_in(top, row_height);
        let up = below < wanted && above > below;
        let rows = wanted.min(if up { above } else { below }).max(1);
        let height = rows as u32 * row_height + LIST_FRAME;
        let y = if up {
            -(height as i32)
        } else {
            bounds.h as i32
        };

        Rect::new(RING as i32, y, bounds.w.saturating_sub(2 * RING), height)
    }

    /// Enables or disables the parts when the combo box was, and closes the list of a disabled
    /// one.  A part the application disabled by itself stays so until the combo box changes.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `parts` - The parts.
    fn sync_enabled(&mut self, cache: &mut WidgetCache, parts: &ComboBoxParts) {
        let enabled = self.is_enabled();

        if self.parts_enabled == enabled {
            return;
        }

        self.parts_enabled = enabled;

        for id in [parts.field, parts.button, parts.list] {
            if let Some(part) = cache.get_mut(id) {
                part.set_enabled(enabled);
            }
        }

        if !enabled {
            self.requests.clear();
            self.pressing = false;
            cache.close_popup(parts.list);
        }
    }

    /// Draws the arrow button pressed while the list is open.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the button.
    /// * `button` - The button's ID.
    fn show_pressed(&self, cache: &mut WidgetCache, button: WidgetId) {
        if let Some(button) = cache.get_mut(button) {
            let mut state = button.state();

            state.set(VisualState::PRESSED, self.open);
            button.set_state(state);
        }
    }
}

/// Finds the items that start with a filter, ignoring case.
///
/// # Arguments
///
/// * `items` - The items.
/// * `filter` - What they must start with, in lower case; empty matches every item.
///
/// # Returns
///
/// The indexes of the matching items, in order.
fn matching(items: &[String], filter: &str) -> Vec<usize> {
    items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.to_lowercase().starts_with(filter))
        .map(|(index, _)| index)
        .collect()
}

/// Returns how many rows of the list fit in a height, inside its frame.
///
/// # Arguments
///
/// * `height` - The height, in pixels; negative when the combo box is outside the window.
/// * `row_height` - The height of a row, in pixels.
///
/// # Returns
///
/// The number of whole rows.
fn rows_in(height: i32, row_height: u32) -> usize {
    (height.max(0) as u32).saturating_sub(LIST_FRAME) as usize / row_height.max(1) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_match_by_their_start_in_any_case() {
        let items: Vec<String> = ["Courier", "Helvetica", "courier new", "Élan"]
            .map(String::from)
            .to_vec();

        assert_eq!(matching(&items, "co"), [0, 2]);
        assert_eq!(matching(&items, "él"), [3]);
        assert_eq!(matching(&items, "our"), Vec::<usize>::new());
        assert_eq!(matching(&items, ""), [0, 1, 2, 3]);
    }

    #[test]
    fn steps_stay_in_the_list() {
        assert_eq!(Step::Down.target(None, 5, 3), 0);
        assert_eq!(Step::Up.target(None, 5, 3), 4);
        assert_eq!(Step::Down.target(Some(4), 5, 3), 4);
        assert_eq!(Step::Up.target(Some(0), 5, 3), 0);
        assert_eq!(Step::PageDown.target(Some(0), 5, 3), 3);
        assert_eq!(Step::PageDown.target(Some(3), 5, 3), 4);
        assert_eq!(Step::PageUp.target(Some(1), 5, 3), 0);
    }

    #[test]
    fn rows_fit_inside_the_frame() {
        assert_eq!(rows_in(42, 20), 2);
        assert_eq!(rows_in(41, 20), 1);
        assert_eq!(rows_in(-10, 20), 0);
    }
}
