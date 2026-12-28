// Dual List Widget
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

//! # Dual list
//!
//! Picks and orders a subset of some items (the columns to show, the buttons of a toolbar, the
//! fields to export) with both lists in view: what is available on the left, what is chosen on
//! the right.
//!
//! ```text
//!   Available            Shown columns
//!   ┌──────────────┐ ┌────┐ ┌──────────────┐ ┌──┐
//!   │ Size         │ │ >  │ │ Name         │ │ ▲│
//!   │ Type         │ │ >> │ │ Modified     │ │ ▼│
//!   │ Owner        │ │ <  │ │              │ └──┘
//!   └──────────────┘ │ << │ └──────────────┘
//!                    └────┘
//! ```
//!
//! A [`DualList`] holds two [`ListView`]s with a label over each, four buttons between them, and
//! up and down buttons beside the chosen list.  Each list may have a [`FilterField`] over it
//! ([`DualList::filters`]).
//!
//! | Action | What it does |
//! |---|---|
//! | **>** | moves the rows selected in the available list to the end of the chosen list |
//! | **>>** | moves every row the available list shows |
//! | **<** | moves the rows selected in the chosen list back to the available list |
//! | **<<** | moves every row the chosen list shows |
//! | up and down | move the selected chosen rows one place |
//! | double-click, or Return | moves the row with the keyboard cursor to the other list |
//! | drag | drops the selected rows on the other list, or on the chosen list to order them where they land |
//!
//! A button is disabled when it has nothing to do: **>** and **<** with nothing selected,
//! **>>** and **<<** with an empty list, up and down when no selected row has room to move.
//! While a list is filtered, **>>** and **<<** move only the rows that show, and up and down
//! move a row past the next row that shows.
//!
//! | Event (custom payload) | When | Callback |
//! |---|---|---|
//! | [`ChosenChanged`] `{ id }` | the user moves an item across, or orders the chosen list | [`DualListCallbacks::on_chosen_change`] |
//!
//! Changes made from code ([`DualList::set_items`]) emit nothing.
//!
//! # Parts
//!
//! The parts are `available` and `chosen` (the [`ListView`]s, which hold the selections),
//! `available_label` and `chosen_label` (`Text`), `add`, `add_all`, `remove`, and `remove_all`
//! (`Button`), `up` and `down` (`GlyphButton`), and, with filters, `available_filter` and
//! `chosen_filter` (each a [`FilterField`]).
//!
//! ```mermaid
//! flowchart LR
//!   A[available list] -- "> / >> / double-click / drag" --> C[chosen list]
//!   C -- "< / << / double-click / drag" --> A
//!   C -- "up / down / drag" --> C
//!   C -- ChosenChanged --> P[application callbacks]
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::dual_list::{DualList, DualListCallbacks};
//!
//! let mut engine: Engine<usize> = Engine::new(size(440, 180), 30);
//! let columns = DualList::new(["Size", "Type", "Owner"], ["Name", "Modified"])
//!     .at(10, 10)
//!     .available_label("Available")
//!     .chosen_label("Shown columns");
//!
//! assert_eq!(columns.chosen(), ["Name", "Modified"]);
//!
//! let id = engine.add_widget(columns);
//!
//! engine.on_chosen_change(id, |changes, _ui, _id| *changes += 1);
//! ```

use std::cell::{Cell, RefCell};
use std::fmt;
use std::ops::Range;
use std::rc::Rc;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::dnd::{DragPayload, DragSource, DropTarget};
use pushrod::engine::{Engine, Ui};
use pushrod::event::{
    EngineEvent, Event, EventCtx, EventKind, EventMask, EventPhase, EventTarget, Propagation,
};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::paint::{self, Painter};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_text, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::list_view::{ListModel, ListView, ModelChange, SelectionMode};
use pushrod_widgets::text::Text;

use crate::filter_field::{FilterField, FilteredList};

/// The space around the lists, and above the labels.
const MARGIN: i32 = 12;

/// The height of a label, and the distance from the top to the lists below it.
const LABEL_TOP: i32 = 8;
const LABEL_HEIGHT: u32 = 16;
const LIST_TOP: i32 = 26;

/// The height of a filter field, and the space under it.
const FILTER_HEIGHT: u32 = 26;
const FILTER_GAP: i32 = 2;

/// The width and height of the move buttons, the distance from the top of the lists to the
/// first one, and from one to the next.
const MOVE_WIDTH: u32 = 40;
const MOVE_HEIGHT: u32 = 22;
const MOVE_INSET: i32 = 4;
const MOVE_PITCH: i32 = 28;

/// The side of the up and down buttons, and the distance between them.
const ORDER_SIDE: u32 = 20;
const ORDER_PITCH: i32 = 22;

/// The space between the lists and the buttons beside them.
const GAP: i32 = 14;
const ORDER_GAP: i32 = 6;

/// How many times the buttons are checked again after typing in a filter field.
const SETTLE: u8 = 3;

/// The color of the labels.
const LABEL_COLOR: Color = Color::RGBA(90, 90, 90, 255);

/// The events a dual list posts, for the widget registry.
pub(crate) const DUAL_LIST_EVENTS: &[EventInfo] = &[EventInfo::new(
    "ChosenChanged",
    "The user moved items between the lists, or ordered the chosen list.",
    EventKind::Custom,
    &[PayloadField::new("id", "WidgetId")],
)
.default_event()
.with_callback("on_chosen_change")];

/// Payload of the custom event posted when the user moves items between the lists of a
/// [`DualList`], or orders the chosen list.  Receive it with
/// [`DualListCallbacks::on_chosen_change`], or with `Engine::on_custom::<ChosenChanged, _>`, and
/// read the new list with [`DualList::chosen`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChosenChanged {
    /// The dual list.
    pub id: WidgetId,
}

/// The payload of a drag from one of the lists; the dual list reads what is selected when the
/// drag ends.
#[derive(Debug, Clone, Copy)]
struct Dragged;

/// One of the two lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Available,
    Chosen,
}

impl Side {
    /// Returns the other list.
    fn other(self) -> Self {
        match self {
            Self::Available => Self::Chosen,
            Self::Chosen => Self::Available,
        }
    }

    /// Returns the name of the list's part.
    fn list(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::Chosen => "chosen",
        }
    }

    /// Returns the name of the list's label part.
    fn label(self) -> &'static str {
        match self {
            Self::Available => "available_label",
            Self::Chosen => "chosen_label",
        }
    }

    /// Returns the name of the list's filter part.
    fn filter(self) -> &'static str {
        match self {
            Self::Available => "available_filter",
            Self::Chosen => "chosen_filter",
        }
    }
}

/// The items of one list, shared by the dual list and its list view.
#[derive(Debug, Default)]
struct Rows {
    items: Vec<String>,
    /// The list view has not read the latest change.
    pending: bool,
}

impl Rows {
    /// Records that the items changed.
    fn changed(&mut self) {
        self.pending = true;
    }
}

/// The model the list view reads, through the shared [`Rows`].
struct SharedModel(Rc<RefCell<Rows>>);

impl ListModel for SharedModel {
    /// Returns the number of rows.
    ///
    /// # Returns
    ///
    /// The row count.
    fn len(&self) -> usize {
        self.0.borrow().items.len()
    }

    /// Returns the text of a row.
    ///
    /// # Arguments
    ///
    /// * `index` - The row.
    ///
    /// # Returns
    ///
    /// The text.
    fn item(&self, index: usize) -> String {
        self.0
            .borrow()
            .items
            .get(index)
            .cloned()
            .unwrap_or_default()
    }

    /// Hands over the changes made since the last call: a reset, if anything changed.
    ///
    /// # Returns
    ///
    /// The changes.
    fn take_changes(&mut self) -> Vec<ModelChange> {
        let mut rows = self.0.borrow_mut();

        if std::mem::take(&mut rows.pending) {
            vec![ModelChange::Reset]
        } else {
            Vec::new()
        }
    }
}

/// What a list view of a dual list shows: the rows, through the field's filter.
type Shown = FilteredList<SharedModel>;

/// What the user asked for, done at the next sync, when the parts can be reached.
#[derive(Debug, Clone, Copy)]
enum Request {
    /// Move the selected rows, or all the rows that show, out of a list.
    Move { from: Side, all: bool },
    /// Move the row with the cursor out of a list.
    Activate(Side),
    /// Move the selected chosen rows one place.
    Nudge { up: bool },
    /// A drag from a list ended on another.
    Drop { from: Side, to: Side, at: Point },
}

/// Removes some rows and returns their texts, in order.
///
/// # Arguments
///
/// * `items` - The items.
/// * `rows` - The rows to take, ascending and in range.
///
/// # Returns
///
/// The texts of the rows taken.
fn take(items: &mut Vec<String>, rows: &[usize]) -> Vec<String> {
    let mut taken = Vec::new();

    for &row in rows.iter().rev() {
        if row < items.len() {
            taken.push(items.remove(row));
        }
    }

    taken.reverse();
    taken
}

/// Moves some rows to the place before another row, keeping their order.
///
/// # Arguments
///
/// * `items` - The items.
/// * `rows` - The rows to move, ascending and in range.
/// * `gap` - How many rows come before the place, counted before the move.
///
/// # Returns
///
/// The row the first moved item is at afterwards.
fn relocate(items: &mut Vec<String>, rows: &[usize], gap: usize) -> usize {
    let before = rows.iter().filter(|&&row| row < gap).count();
    let moved = take(items, rows);
    let at = (gap - before).min(items.len());

    for (offset, text) in moved.into_iter().enumerate() {
        items.insert(at + offset, text);
    }

    at
}

/// Moves every marked item one place, past the unmarked item next to it.
///
/// # Arguments
///
/// * `items` - The items.
/// * `marks` - Which of them move; follows the items.
/// * `up` - `true` toward the first item, `false` toward the last.
///
/// # Returns
///
/// `true` if anything moved.
fn shift(items: &mut [String], marks: &mut [bool], up: bool) -> bool {
    let len = items.len().min(marks.len());
    let mut moved = false;

    for step in 1..len {
        // Upward from the top, or downward from the bottom.
        let (row, next) = if up {
            (step, step - 1)
        } else {
            (len - 1 - step, len - step)
        };

        if marks[row] && !marks[next] {
            items.swap(row, next);
            marks.swap(row, next);
            moved = true;
        }
    }

    moved
}

/// Returns the rows to select to keep marked items selected: all of them if they are next to
/// each other, else the first one.
///
/// # Arguments
///
/// * `marks` - Which rows are marked.
///
/// # Returns
///
/// The rows, or `None` if none is marked.
fn selection_of(marks: &[bool]) -> Option<Range<usize>> {
    let first = marks.iter().position(|&marked| marked)?;
    let end = marks[first..]
        .iter()
        .position(|&marked| !marked)
        .map_or(marks.len(), |run| first + run);

    Some(first..end)
}

/// Two lists side by side, with buttons to move items between them and order the chosen list.
///
/// See the [module documentation](self) for its behavior.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::dual_list::DualList;
///
/// let mut columns = DualList::new(["Size", "Owner"], ["Name"]).at(10, 10).size(420, 150);
///
/// columns.set_items(["Owner"], ["Name", "Size"]);
///
/// assert_eq!(columns.available(), ["Owner"]);
/// assert_eq!(columns.chosen(), ["Name", "Size"]);
/// ```
pub struct DualList {
    core: WidgetCore,
    parts: PartList,
    available: Rc<RefCell<Rows>>,
    chosen: Rc<RefCell<Rows>>,
    available_label: String,
    chosen_label: String,
    filters: bool,
    requests: Vec<Request>,
    /// Where the pointer was last, during a drag from one of the lists.
    drag_at: Option<Point>,
    /// The lists were made drag sources and drop targets.
    wired: Cell<bool>,
    /// How many more times to look at the lists after typing in a filter field, which filters
    /// them while its own parts are brought up to date, after this widget's.
    settle: u8,
}

impl fmt::Debug for DualList {
    /// Formats the lists' items.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DualList")
            .field("core", &self.core)
            .field("available", &self.available())
            .field("chosen", &self.chosen())
            .field("filters", &self.filters)
            .finish_non_exhaustive()
    }
}

impl DualList {
    /// Creates a dual list of the items still available and the items chosen.
    ///
    /// It is 420 by 150 pixels, at the upper left-hand corner of its parent, with the labels
    /// `Available` and `Chosen` and no filter fields.
    ///
    /// # Arguments
    ///
    /// * `available` - The items not chosen, top to bottom.
    /// * `chosen` - The items chosen, in order.
    ///
    /// # Returns
    ///
    /// The new dual list.
    pub fn new<A, C>(available: A, chosen: C) -> Self
    where
        A: IntoIterator,
        A::Item: Into<String>,
        C: IntoIterator,
        C::Item: Into<String>,
    {
        let mut core = WidgetCore::new(point(0, 0), size(420, 150));

        core.set_event_mask(
            EventMask::ENGINE | EventMask::TEXT | EventMask::KEYBOARD | EventMask::POINTER_BUTTONS,
        );

        Self {
            core,
            parts: PartList::new(),
            available: Rc::new(RefCell::new(Rows {
                items: available.into_iter().map(Into::into).collect(),
                pending: false,
            })),
            chosen: Rc::new(RefCell::new(Rows {
                items: chosen.into_iter().map(Into::into).collect(),
                pending: false,
            })),
            available_label: "Available".to_string(),
            chosen_label: "Chosen".to_string(),
            filters: false,
            requests: Vec::new(),
            drag_at: None,
            wired: Cell::new(false),
            settle: 0,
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
    /// The dual list, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height, buttons and labels included.  The lists share the width left
    /// by the buttons, and take the height left by the labels (and the filter fields).
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels; at least 240 keeps the lists usable.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The dual list, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        Widget::set_size(&mut self, size(width, height));
        self
    }

    /// Puts a filter field over each list, which hides the rows that do not match.  Set it before
    /// adding the dual list: the fields are made with the other parts.
    ///
    /// # Arguments
    ///
    /// * `filters` - `true` for the fields; `false` by default.
    ///
    /// # Returns
    ///
    /// The dual list, for chaining.
    #[must_use]
    pub fn filters(mut self, filters: bool) -> Self {
        self.filters = filters;
        self
    }

    /// Sets the label over the available list.
    ///
    /// # Arguments
    ///
    /// * `text` - The label; `Available` by default.
    ///
    /// # Returns
    ///
    /// The dual list, for chaining.
    #[must_use]
    pub fn available_label(mut self, text: impl Into<String>) -> Self {
        self.available_label = text.into();
        self
    }

    /// Sets the label over the chosen list.
    ///
    /// # Arguments
    ///
    /// * `text` - The label; `Chosen` by default.
    ///
    /// # Returns
    ///
    /// The dual list, for chaining.
    #[must_use]
    pub fn chosen_label(mut self, text: impl Into<String>) -> Self {
        self.chosen_label = text.into();
        self
    }

    /// Returns the items not chosen, such as after [`ChosenChanged`].
    ///
    /// # Returns
    ///
    /// The items, top to bottom, including those a filter hides.
    pub fn available(&self) -> Vec<String> {
        self.available.borrow().items.clone()
    }

    /// Returns the items chosen, such as after [`ChosenChanged`].
    ///
    /// # Returns
    ///
    /// The items, in the order the user gave them, including those a filter hides.
    pub fn chosen(&self) -> Vec<String> {
        self.chosen.borrow().items.clone()
    }

    /// Replaces the items of both lists, clearing the selections.  No event is posted.
    ///
    /// # Arguments
    ///
    /// * `available` - The items not chosen.
    /// * `chosen` - The items chosen.
    pub fn set_items<A, C>(&mut self, available: A, chosen: C)
    where
        A: IntoIterator,
        A::Item: Into<String>,
        C: IntoIterator,
        C::Item: Into<String>,
    {
        for (rows, items) in [
            (
                &self.available,
                available
                    .into_iter()
                    .map(Into::into)
                    .collect::<Vec<String>>(),
            ),
            (
                &self.chosen,
                chosen.into_iter().map(Into::into).collect::<Vec<String>>(),
            ),
        ] {
            let mut rows = rows.borrow_mut();

            rows.items = items;
            rows.changed();
        }

        self.requests.clear();
        self.drag_at = None;
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Returns the rows of a list.
    fn rows(&self, side: Side) -> &Rc<RefCell<Rows>> {
        match side {
            Side::Available => &self.available,
            Side::Chosen => &self.chosen,
        }
    }

    /// Returns a part's ID.
    fn id_of(&self, name: &str) -> Option<WidgetId> {
        self.parts.get(name)
    }

    /// Returns the list a part ID is, if it is one of the two list views.
    fn side_of(&self, part: WidgetId) -> Option<Side> {
        [Side::Available, Side::Chosen]
            .into_iter()
            .find(|side| self.id_of(side.list()) == Some(part))
    }

    /// Queues a request for the next sync.
    fn push(&mut self, request: Request) {
        self.requests.push(request);
        self.request_arrange_parts();
    }

    /// Posts [`ChosenChanged`].
    fn announce(&self, ctx: &mut EventCtx) {
        ctx.post(
            EventTarget::ApplicationOnly,
            ChosenChanged { id: self.get_id() },
        );
    }

    /// Returns where the parts go, for the size of the dual list.
    fn metrics(&self) -> Metrics {
        let bounds = self.get_size();
        let list_width = ((bounds.w as i32 - 10 * MARGIN) / 2).max(40);
        let top = LIST_TOP
            + if self.filters {
                FILTER_HEIGHT as i32 + FILTER_GAP
            } else {
                0
            };
        let buttons = MARGIN + list_width + GAP;
        let chosen = buttons + MOVE_WIDTH as i32 + GAP;

        Metrics {
            list_width: list_width as u32,
            top,
            list_height: (bounds.h as i32 - top - MARGIN).max(24) as u32,
            buttons,
            chosen,
            order: chosen + list_width + ORDER_GAP,
        }
    }

    /// Makes the list view read the changes to the rows now.
    fn read_rows(&self, cache: &mut WidgetCache, list: WidgetId) {
        if let Some(view) = cache.get_as_mut::<ListView>(list) {
            // Reaching for the model makes the view read its changes.
            let _ = view.model_mut::<Shown>();
        }

        // The list is a part of this widget, so it exists and is a composite.
        let _ = cache.arrange_parts(list);
    }

    /// Returns the item each row of a list shows, in order; empty when a filter hides them all.
    fn shown(cache: &WidgetCache, list: WidgetId) -> Vec<usize> {
        let Some(view) = cache.get_as::<ListView>(list) else {
            return Vec::new();
        };
        let Some(model) = view.model::<Shown>() else {
            return Vec::new();
        };

        (0..view.row_count())
            .filter_map(|row| model.source_index(row))
            .collect()
    }

    /// Returns the selected rows of a list as marks on the rows that show.
    fn marks(cache: &WidgetCache, list: WidgetId, shown: usize) -> Vec<bool> {
        let mut marks = vec![false; shown];

        if let Some(view) = cache.get_as::<ListView>(list) {
            for row in view.selected_rows().into_iter().filter(|&row| row < shown) {
                marks[row] = true;
            }
        }

        marks
    }

    /// Returns the items selected in a list, as rows of its items.
    fn selected(cache: &WidgetCache, list: WidgetId) -> Vec<usize> {
        let shown = Self::shown(cache, list);

        Self::marks(cache, list, shown.len())
            .into_iter()
            .zip(shown)
            .filter_map(|(marked, item)| marked.then_some(item))
            .collect()
    }

    /// Selects the rows that show some items, so the user sees what moved.
    fn select_items(cache: &mut WidgetCache, list: WidgetId, items: Range<usize>) {
        let rows: Vec<usize> = Self::shown(cache, list)
            .into_iter()
            .enumerate()
            .filter_map(|(row, item)| items.contains(&item).then_some(row))
            .collect();

        if let (Some(&first), Some(&last)) = (rows.first(), rows.last())
            && let Some(view) = cache.get_as_mut::<ListView>(list)
        {
            view.select_range(first..last + 1);
        }
    }

    /// Does one request.
    fn apply(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, request: Request) {
        match request {
            Request::Move { from, all } => {
                let Some(list) = self.id_of(from.list()) else {
                    return;
                };
                let rows = if all {
                    Self::shown(cache, list)
                } else {
                    Self::selected(cache, list)
                };

                self.transfer(cache, ctx, from, &rows, None);
            }
            Request::Activate(side) => {
                let Some(list) = self.id_of(side.list()) else {
                    return;
                };
                let shown = Self::shown(cache, list);
                let cursor = cache
                    .get_as::<ListView>(list)
                    .and_then(ListView::cursor_row)
                    .and_then(|row| shown.get(row).copied());

                if let Some(item) = cursor {
                    self.transfer(cache, ctx, side, &[item], None);
                }
            }
            Request::Nudge { up } => self.nudge(cache, ctx, up),
            Request::Drop { from, to, at } => {
                let (Some(source), Some(target)) = (self.id_of(from.list()), self.id_of(to.list()))
                else {
                    return;
                };
                let rows = Self::selected(cache, source);

                if from == to {
                    if from == Side::Chosen
                        && let Some(gap) = self.gap_at(cache, target, at)
                    {
                        self.reorder(cache, ctx, &rows, gap);
                    }
                } else {
                    let gap = (to == Side::Chosen)
                        .then(|| self.gap_at(cache, target, at))
                        .flatten();

                    self.transfer(cache, ctx, from, &rows, gap);
                }
            }
        }
    }

    /// Moves items out of a list, to the end of the other or to a place in it, and selects them
    /// there.
    fn transfer(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        from: Side,
        rows: &[usize],
        gap: Option<usize>,
    ) {
        let to = from.other();
        let (Some(source), Some(target)) = (self.id_of(from.list()), self.id_of(to.list())) else {
            return;
        };

        if rows.is_empty() {
            return;
        }

        let (at, count) = {
            let moved = {
                let mut out = self.rows(from).borrow_mut();
                let moved = take(&mut out.items, rows);

                out.changed();
                moved
            };
            let mut into = self.rows(to).borrow_mut();
            let at = gap.map_or(into.items.len(), |gap| gap.min(into.items.len()));
            let count = moved.len();

            for (offset, text) in moved.into_iter().enumerate() {
                into.items.insert(at + offset, text);
            }

            into.changed();
            (at, count)
        };

        self.read_rows(cache, source);
        self.read_rows(cache, target);

        if let Some(view) = cache.get_as_mut::<ListView>(source) {
            view.clear_selection();
        }

        Self::select_items(cache, target, at..at + count);
        self.announce(ctx);
    }

    /// Moves chosen items to before another item, for a drag inside the chosen list.
    fn reorder(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, rows: &[usize], gap: usize) {
        let Some(list) = self.id_of(Side::Chosen.list()) else {
            return;
        };
        let before = self.chosen();
        let at = {
            let mut chosen = self.chosen.borrow_mut();
            let at = relocate(&mut chosen.items, rows, gap);

            chosen.changed();
            at
        };

        if self.chosen() == before {
            return;
        }

        self.read_rows(cache, list);
        Self::select_items(cache, list, at..at + rows.len());
        self.announce(ctx);
    }

    /// Moves the selected chosen items one place, past the next item that shows.
    fn nudge(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, up: bool) {
        let Some(list) = self.id_of(Side::Chosen.list()) else {
            return;
        };
        let shown = Self::shown(cache, list);
        let mut marks = Self::marks(cache, list, shown.len());
        let moved = {
            let mut chosen = self.chosen.borrow_mut();
            let mut texts: Vec<String> = shown
                .iter()
                .map(|&item| chosen.items[item].clone())
                .collect();
            let moved = shift(&mut texts, &mut marks, up);

            if moved {
                for (&item, text) in shown.iter().zip(texts) {
                    chosen.items[item] = text;
                }

                chosen.changed();
            }

            moved
        };

        if !moved {
            return;
        }

        self.read_rows(cache, list);

        // Selecting keeps the moved rows in view; separate rows keep only the first.
        if let Some(rows) = selection_of(&marks)
            && let Some(view) = cache.get_as_mut::<ListView>(list)
        {
            view.select_range(rows);
        }

        self.announce(ctx);
    }

    /// Returns the item of the chosen list a drop at a place goes before.
    fn gap_at(&self, cache: &mut WidgetCache, list: WidgetId, at: Point) -> Option<usize> {
        let inside = cache.absolute_origin(list);
        // While this widget syncs, it is out of the cache, which counts its origin as zero.
        let y = at.y - inside.y - self.get_origin().y;
        let view = cache.get_as::<ListView>(list)?;
        let height = view.get_row_height() as i32;
        let slot = (y - 1 + height / 2).div_euclid(height);
        let slot = slot.clamp(0, view.visible_rows() as i32) as usize;
        let gap = (view.top_row() + slot).min(view.row_count());
        let shown = Self::shown(cache, list);

        Some(match shown.get(gap) {
            Some(&item) => item,
            None => shown
                .last()
                .map_or(self.chosen.borrow().items.len(), |last| last + 1),
        })
    }

    /// Makes the lists drag sources and drop targets, once the parts exist.
    fn wire_drag(&self, cache: &mut WidgetCache) {
        if self.wired.get() {
            return;
        }

        let mut done = true;

        for side in [Side::Available, Side::Chosen] {
            let Some(list) = self.id_of(side.list()) else {
                done = false;
                continue;
            };

            done &= cache.set_drag_source(
                list,
                DragSource::new(|| DragPayload::new(Dragged)).moves(true),
            );
            done &= cache.set_drop_target(list, DropTarget::new().accepts::<Dragged>());
        }

        self.wired.set(done);
    }

    /// Follows the drags that started from the lists.
    fn follow_drag(&mut self, event: &EngineEvent) {
        match event {
            EngineEvent::DragMoved {
                source, position, ..
            } if self.side_of(*source).is_some() => {
                self.drag_at = Some(*position);
            }
            EngineEvent::DragEnded {
                source,
                target,
                dropped,
            } => {
                let Some(from) = self.side_of(*source) else {
                    return;
                };
                let at = self.drag_at.take();
                let to = target.and_then(|target| self.side_of(target));

                if let (true, Some(to), Some(at)) = (*dropped, to, at) {
                    self.push(Request::Drop { from, to, at });
                }
            }
            _ => {}
        }
    }

    /// Enables the buttons that have something to do.
    fn sync_buttons(&self, cache: &mut WidgetCache) {
        let enabled = self.is_enabled();
        let (Some(available), Some(chosen)) = (
            self.id_of(Side::Available.list()),
            self.id_of(Side::Chosen.list()),
        ) else {
            return;
        };
        let available_shown = Self::shown(cache, available);
        let chosen_shown = Self::shown(cache, chosen);
        let marks = Self::marks(cache, chosen, chosen_shown.len());
        let up = (1..marks.len()).any(|row| marks[row] && !marks[row - 1]);
        let down = (0..marks.len().saturating_sub(1)).any(|row| marks[row] && !marks[row + 1]);
        let states = [
            (
                "add",
                Self::marks(cache, available, available_shown.len())
                    .iter()
                    .any(|&marked| marked),
            ),
            ("add_all", !available_shown.is_empty()),
            ("remove", marks.iter().any(|&marked| marked)),
            ("remove_all", !chosen_shown.is_empty()),
            ("up", up),
            ("down", down),
        ];

        for (name, can) in states {
            if let Some(button) = self.id_of(name).and_then(|id| cache.get_mut(id))
                && button.is_enabled() != (enabled && can)
            {
                button.set_enabled(enabled && can);
            }
        }
    }

    /// Brings a label, and its filter field if there is one, up to date.
    fn sync_side(&self, cache: &mut WidgetCache, side: Side) {
        let text = match side {
            Side::Available => &self.available_label,
            Side::Chosen => &self.chosen_label,
        };

        if let Some(label) = self
            .id_of(side.label())
            .and_then(|id| cache.get_as_mut::<Text>(id))
            && label.get_text() != *text
        {
            label.set_text(text.clone());
        }

        let list = self.id_of(side.list());

        if let Some(field) = self
            .id_of(side.filter())
            .and_then(|id| cache.get_as_mut::<FilterField>(id))
        {
            if field.view() != list {
                field.set_view(list);
            }

            if field.is_enabled() != self.is_enabled() {
                field.set_enabled(self.is_enabled());
            }
        }

        if let Some(view) = list.and_then(|id| cache.get_mut(id))
            && view.is_enabled() != self.is_enabled()
        {
            view.set_enabled(self.is_enabled());
        }
    }
}

/// Where the parts go, for one size of the dual list.
struct Metrics {
    /// The width of a list.
    list_width: u32,
    /// The distance from the top to the lists.
    top: i32,
    /// The height of a list.
    list_height: u32,
    /// The left edge of the move buttons.
    buttons: i32,
    /// The left edge of the chosen list.
    chosen: i32,
    /// The left edge of the up and down buttons.
    order: i32,
}

impl Widget for DualList {
    /// Returns the dual list's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the dual list's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the dual list and, before the next frame, its parts.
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

    /// Lists the widget's properties: the core properties, then `available`, `chosen`,
    /// `available_label`, `chosen_label`, and `filters`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("available", self.available().join("\n")));
        list.push(Property::text("chosen", self.chosen().join("\n")));
        list.push(Property::text(
            "available_label",
            self.available_label.clone(),
        ));
        list.push(Property::text("chosen_label", self.chosen_label.clone()));
        list.push(Property::bool("filters", self.filters));
        list
    }

    /// Sets a property by name: `available` and `chosen` (one item per line), the two labels,
    /// `filters` (read when the dual list is added to a window), or else a core property.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed.
    ///
    /// # Errors
    ///
    /// [`Error::Property`](pushrod::error::Error::Property) for an unknown or read-only
    /// property, or a value of the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> pushrod::error::Result<bool> {
        let lines = |text: &str| text.lines().map(str::to_string).collect::<Vec<String>>();

        match name {
            "available" => {
                let items = lines(expect_text(name, value)?);

                if items == self.available() {
                    return Ok(false);
                }

                let chosen = self.chosen();

                self.set_items(items, chosen);
                Ok(true)
            }
            "chosen" => {
                let items = lines(expect_text(name, value)?);

                if items == self.chosen() {
                    return Ok(false);
                }

                let available = self.available();

                self.set_items(available, items);
                Ok(true)
            }
            "available_label" => {
                let text = expect_text(name, value)?.to_string();

                track(self, |w| {
                    w.available_label = text;
                    w.request_arrange_parts();
                })
            }
            "chosen_label" => {
                let text = expect_text(name, value)?.to_string();

                track(self, |w| {
                    w.chosen_label = text;
                    w.request_arrange_parts();
                })
            }
            "filters" => {
                let on = expect_bool(name, value)?;

                track(self, |w| w.filters = on)
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Draws the widget's color behind the parts, if one is set.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the dual list.
    fn paint(&self, p: &mut dyn Painter) {
        if self.get_color().a == 0 {
            p.erase_rect(Rect::new(0, 0, self.get_size().w, self.get_size().h));
        } else {
            paint::fill(p, self.get_color());
        }
    }

    /// Describes the dual list for assistive technology: a group whose value is the chosen
    /// items.
    ///
    /// # Returns
    ///
    /// The role and value.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group).with_value(self.chosen().join(", "))
    }

    /// Lets the dual list see typing and clicks in a filter field before the field does.
    ///
    /// # Returns
    ///
    /// Always `true`.
    fn handles_capture(&self) -> bool {
        true
    }

    /// Follows the drags that started from the lists and ended on one, and, when there are filter
    /// fields, brings the buttons up to date after typing or a click, which may change what the
    /// lists show.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Tells the phase.
    ///
    /// # Returns
    ///
    /// Always [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::Engine(engine) => self.follow_drag(engine),
            Event::TextEntered { .. }
            | Event::PasteText { .. }
            | Event::KeyPressed { .. }
            | Event::PointerPressed { .. }
                if self.filters && ctx.phase() == EventPhase::Capture =>
            {
                self.settle = SETTLE;
                self.request_arrange_parts();
            }
            Event::TextChanged { .. } if self.filters => {
                self.settle = SETTLE;
                self.request_arrange_parts();
            }
            _ => {}
        }

        Propagation::Continue
    }

    /// Returns the dual list as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the dual list as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for DualList {
    /// Creates the labels, the lists (and the filter fields over them), and the buttons.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let metrics = self.metrics();

        for side in [Side::Available, Side::Chosen] {
            let text = match side {
                Side::Available => self.available_label.clone(),
                Side::Chosen => self.chosen_label.clone(),
            };
            let mut label = Text::new(text);

            label.set_font_color(LABEL_COLOR);
            parts.add(side.label(), label);

            // The filter field's own filter, which the list's model reads.
            let filter = if self.filters {
                let field = FilterField::new();
                let filter = field.filter();

                parts.add(side.filter(), field);
                filter
            } else {
                crate::filter_field::Filter::new()
            };
            let model = FilteredList::new(SharedModel(Rc::clone(self.rows(side))), filter);
            let list = ListView::new(model)
                .size(metrics.list_width, metrics.list_height)
                .selection_mode(SelectionMode::Multiple);

            parts.add(side.list(), list);
        }

        for (name, label) in [
            ("add", ">"),
            ("add_all", ">>"),
            ("remove", "<"),
            ("remove_all", "<<"),
        ] {
            parts.add(name, Button::new(label));
        }

        for (name, glyph) in [("up", '\u{25B2}'), ("down", '\u{25BC}')] {
            let mut button = GlyphButton::new(glyph);

            // So the keyboard alone can order the list.
            button.set_behavior(button.behavior() | Behavior::FOCUSABLE);
            parts.add(name, button);
        }
    }

    /// Returns the dual list's parts.
    ///
    /// # Returns
    ///
    /// The `PartList`.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the dual list's parts for modification.
    ///
    /// # Returns
    ///
    /// The `PartList`.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Mirrors the parts in a right-to-left layout.
    ///
    /// # Returns
    ///
    /// `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Places the labels, the lists, the move buttons between them, and the up and down buttons
    /// at the right of the chosen list.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let m = self.metrics();
        let order = m.order;
        let mut places = Vec::new();

        for (side, x) in [(Side::Available, MARGIN), (Side::Chosen, m.chosen)] {
            places.push((
                side.label(),
                Rect::new(x, LABEL_TOP, m.list_width, LABEL_HEIGHT),
            ));
            places.push((
                side.filter(),
                Rect::new(x, LIST_TOP, m.list_width, FILTER_HEIGHT),
            ));
            places.push((
                side.list(),
                Rect::new(x, m.top, m.list_width, m.list_height),
            ));
        }

        for (n, name) in ["add", "add_all", "remove", "remove_all"]
            .into_iter()
            .enumerate()
        {
            places.push((
                name,
                Rect::new(
                    m.buttons,
                    m.top + MOVE_INSET + n as i32 * MOVE_PITCH,
                    MOVE_WIDTH,
                    MOVE_HEIGHT,
                ),
            ));
        }

        for (n, name) in ["up", "down"].into_iter().enumerate() {
            places.push((
                name,
                Rect::new(
                    order,
                    m.top + MOVE_INSET + n as i32 * ORDER_PITCH,
                    ORDER_SIDE,
                    ORDER_SIDE,
                ),
            ));
        }

        places
            .into_iter()
            .filter_map(|(name, rect)| self.id_of(name).map(|id| (id, rect)))
            .collect()
    }

    /// Does what was asked since the last time, and brings the lists, the labels, the filter
    /// fields, and the buttons up to date.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Posts [`ChosenChanged`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let (Some(available), Some(chosen)) = (
            self.id_of(Side::Available.list()),
            self.id_of(Side::Chosen.list()),
        ) else {
            return;
        };
        let m = self.metrics();

        self.wire_drag(cache);

        for list in [available, chosen] {
            if let Some(view) = cache.get_as_mut::<ListView>(list) {
                let wanted = size(m.list_width, m.list_height);

                if view.get_size() != wanted {
                    view.set_size(wanted);
                }
            }

            self.read_rows(cache, list);
        }

        for side in [Side::Available, Side::Chosen] {
            self.sync_side(cache, side);
        }

        if !self.is_enabled() {
            self.requests.clear();
        }

        for request in std::mem::take(&mut self.requests) {
            self.apply(cache, ctx, request);
        }

        self.sync_buttons(cache);

        if self.settle > 0 {
            self.settle -= 1;
            self.request_arrange_parts();
        }
    }

    /// Follows the buttons, a double-click or Return on a row, and the lists' selections.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused: the change is announced when the parts are synced.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        let request = match (event, self.parts.name_of(part)) {
            (Event::Clicked { .. }, Some("add")) => Request::Move {
                from: Side::Available,
                all: false,
            },
            (Event::Clicked { .. }, Some("add_all")) => Request::Move {
                from: Side::Available,
                all: true,
            },
            (Event::Clicked { .. }, Some("remove")) => Request::Move {
                from: Side::Chosen,
                all: false,
            },
            (Event::Clicked { .. }, Some("remove_all")) => Request::Move {
                from: Side::Chosen,
                all: true,
            },
            (Event::Clicked { .. }, Some("up")) => Request::Nudge { up: true },
            (Event::Clicked { .. }, Some("down")) => Request::Nudge { up: false },
            (Event::Activated { .. }, _) => match self.side_of(part) {
                Some(side) => Request::Activate(side),
                None => return,
            },
            (
                Event::SelectionChanged { .. } | Event::ViewportChanged { .. },
                Some("available" | "chosen"),
            ) => {
                self.request_arrange_parts();
                return;
            }
            _ => return,
        };

        self.push(request);
    }
}

/// Registers dual list callbacks on the [`Engine`].
///
/// # Type Parameters
///
/// * `S` - The application state passed to callbacks.
pub trait DualListCallbacks<S> {
    /// Registers a callback that runs each time the user moves items between the lists or orders
    /// the chosen list.
    ///
    /// # Arguments
    ///
    /// * `id` - The dual list.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the dual list's ID.
    fn on_chosen_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static;
}

impl<S: 'static> DualListCallbacks<S> for Engine<S> {
    /// See [`DualListCallbacks::on_chosen_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The dual list.
    /// * `callback` - Called each time the user changes the chosen items.
    fn on_chosen_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static,
    {
        self.on_custom::<ChosenChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn take_returns_rows_in_order() {
        let mut items = texts(&["a", "b", "c", "d"]);

        assert_eq!(take(&mut items, &[1, 3]), ["b", "d"]);
        assert_eq!(items, ["a", "c"]);
    }

    #[test]
    fn relocate_moves_rows_before_a_gap() {
        let mut items = texts(&["a", "b", "c", "d"]);

        assert_eq!(relocate(&mut items, &[0], 3), 2);
        assert_eq!(items, ["b", "c", "a", "d"]);

        let mut items = texts(&["a", "b", "c", "d"]);

        assert_eq!(relocate(&mut items, &[2, 3], 0), 0);
        assert_eq!(items, ["c", "d", "a", "b"]);
    }

    #[test]
    fn shift_moves_marked_items_past_unmarked_ones() {
        let mut items = texts(&["a", "b", "c", "d"]);
        let mut marks = [false, true, true, false];

        assert!(shift(&mut items, &mut marks, true));
        assert_eq!(items, ["b", "c", "a", "d"]);
        assert_eq!(marks, [true, true, false, false]);
        assert!(!shift(&mut items, &mut marks, true));
        assert!(shift(&mut items, &mut marks, false));
        assert_eq!(items, ["a", "b", "c", "d"]);
    }

    #[test]
    fn selection_of_keeps_a_run() {
        assert_eq!(selection_of(&[false, true, true, false]), Some(1..3));
        assert_eq!(selection_of(&[true, false, true]), Some(0..1));
        assert_eq!(selection_of(&[false, false]), None);
    }
}
