// Check List Widget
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

//! # Check list
//!
//! A list with a check box on every row, separate from the selection: the features to install,
//! the columns to show, the files to export.
//!
//! A [`CheckList`] shows the rows of a [`ListModel`] in a [`ListView`], with a check box in
//! front of each row's text.
//!
//! - **Clicking a box** checks or clears that row, and leaves the selection as it is.
//! - **Space** checks the selected rows, or clears them when they are all checked.
//! - **Mixed rows:** [`CheckList::set_mixed`] puts a row in the third, partly checked state.
//!   As with a check box, a click then checks it.
//! - **Header:** [`CheckList::header`] adds a row above the list whose check box checks or clears
//!   every row.  It shows the mixed dash while only some are checked.
//!
//! | Event (custom payload) | When | Callback |
//! |---|---|---|
//! | [`CheckChanged`] `{ id, index, checked }` | the user checks or clears a row | [`CheckListCallbacks::on_check_change`] |
//!
//! The check list also emits the standard `SelectionChanged { id }` and `Activated { id }`, as a
//! list view does.  Changing check marks from code emits nothing.
//!
//! # Parts
//!
//! The parts are `list` (the [`ListView`]), `header` (a `CheckBox`, hidden without a header), and
//! `box:0`, `box:1`, and so on (the `CheckBox` of each row in view).  The keyboard focus goes to
//! the header's box and to the list, so give it to the `list` part to focus the rows from code.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::check_list::{CheckList, CheckListCallbacks};
//! use pushrod_widgets::list_view::VecModel;
//!
//! let mut engine: Engine<usize> = Engine::new(size(320, 200), 30);
//! let mut folders = CheckList::new(VecModel::new(["Documents", "Pictures", "Music"]))
//!     .header("Include all");
//!
//! folders.set_checked(0, true);
//!
//! assert_eq!(folders.checked_rows(), [0]);
//!
//! let id = engine.add_widget(folders);
//!
//! engine.on_check_change(id, |changes, _ui, _id, _index, _checked| *changes += 1);
//! ```

use std::any::Any;
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder, TypedParts};
use pushrod::engine::{Engine, Ui};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventPhase, EventTarget, Propagation};
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{Key, Modifiers};
use pushrod::paint::{self, Painter};
use pushrod::properties::{Property, core_properties, set_core_property};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::list_view::{
    DEFAULT_ROW_HEIGHT, ListModel, ListRow, ListView, ModelChange, RowStyle, SelectionMode,
    WHEEL_ROWS,
};

/// The height of the header row, its one-pixel border included.
const HEADER_HEIGHT: u32 = 22;

/// The header's gray.
const HEADER_COLOR: Color = Color::RGB(200, 200, 200);

/// The height of the check box inside the header, which centers its box as the mockup does.
const HEADER_BOX_HEIGHT: u32 = 20;

/// The left edge of the header's check box; its box is drawn one pixel further right.
const HEADER_BOX_X: i32 = 5;

/// The space between a row's left edge and its check box widget.
const BOX_INSET: i32 = 4;

/// The width of a row's check box widget: wide enough for the box, and too narrow for the label,
/// which only names the box for assistive technology.
const BOX_WIDTH: u32 = 20;

/// Where a row's text starts, to leave room for the box.
const TEXT_INDENT: u32 = 27;

/// The events a check list posts, for the widget registry.
pub(crate) const CHECK_LIST_EVENTS: &[EventInfo] = &[EventInfo::new(
    "CheckChanged",
    "The user checked or cleared a row.",
    EventKind::Custom,
    &[
        PayloadField::new("id", "WidgetId"),
        PayloadField::new("index", "usize"),
        PayloadField::new("checked", "bool"),
    ],
)
.default_event()
.with_callback("on_check_change")];

/// Payload of the custom event posted when the user checks or clears a row, one per row changed.
/// Receive it with [`CheckListCallbacks::on_check_change`], or with
/// `Engine::on_custom::<CheckChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckChanged {
    /// The check list.
    pub id: WidgetId,
    /// The row, in the model.
    pub index: usize,
    /// Whether the row is now checked.
    pub checked: bool,
}

/// A row's check mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    /// Not checked.
    Off,
    /// Checked.
    On,
    /// Partly checked.
    Mixed,
}

impl Mark {
    /// Returns the mark for a checked or cleared row.
    fn from_checked(checked: bool) -> Self {
        if checked { Self::On } else { Self::Off }
    }

    /// Makes a check box show the mark.
    fn show_on(self, check_box: &mut CheckBox) {
        match self {
            Self::Off => check_box.set_checked(false),
            Self::On => check_box.set_checked(true),
            Self::Mixed => check_box.set_indeterminate(true),
        }
    }
}

/// The application's rows and their check marks, shared by the check list and its list view.
struct Rows {
    source: Box<dyn ListModel>,
    /// One mark per row.
    marks: Vec<Mark>,
    /// Changes the list view has not read yet.
    pending: Vec<ModelChange>,
}

impl Rows {
    /// Reads the source's changes, moving the check marks with their rows.
    fn absorb(&mut self) {
        for change in self.source.take_changes() {
            match &change {
                ModelChange::Inserted(range) => {
                    let at = range.start.min(self.marks.len());

                    self.marks
                        .splice(at..at, std::iter::repeat_n(Mark::Off, range.len()));
                }
                ModelChange::Removed(range) => {
                    let end = range.end.min(self.marks.len());

                    self.marks.drain(range.start.min(end)..end);
                }
                ModelChange::Reset => self.marks.clear(),
                _ => {}
            }

            self.pending.push(change);
        }

        self.marks.resize(self.source.len(), Mark::Off);
    }
}

/// The model the list view reads: the application's, through the shared [`Rows`].
struct SharedModel(Rc<RefCell<Rows>>);

impl ListModel for SharedModel {
    /// Returns the number of rows.
    ///
    /// # Returns
    ///
    /// The row count.
    fn len(&self) -> usize {
        self.0.borrow().source.len()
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
        self.0.borrow().source.item(index)
    }

    /// Hands over the changes made since the last call.
    ///
    /// # Returns
    ///
    /// The changes, oldest first.
    fn take_changes(&mut self) -> Vec<ModelChange> {
        let mut rows = self.0.borrow_mut();

        rows.absorb();
        std::mem::take(&mut rows.pending)
    }
}

/// A list with a check box on every row, separate from the selection.
///
/// See the [module documentation](self) for its behavior.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::check_list::CheckList;
/// use pushrod_widgets::list_view::VecModel;
///
/// let mut columns = CheckList::new(VecModel::new(["Name", "Size", "Modified"]))
///     .at(10, 10)
///     .size(220, 62);
///
/// columns.set_checked(0, true);
/// columns.set_mixed(1);
///
/// assert!(columns.is_checked(0));
/// assert!(columns.is_mixed(1));
/// assert!(!columns.is_checked(2));
/// ```
pub struct CheckList {
    core: WidgetCore,
    parts: PartList,
    rows: Rc<RefCell<Rows>>,
    /// The header's text; `None` for no header.
    header: Option<String>,
    mode: SelectionMode,
    /// The list view's selection, as of the last sync.
    selected: Vec<usize>,
    /// The row each row check box shows, as of the last sync.
    shown: Vec<Option<usize>>,
    /// The list view's first visible row and its largest value, as of the last sync.
    top: usize,
    max_top: usize,
    /// Space was pressed: toggle the selected rows at the next sync.
    toggle_requested: bool,
    /// Wheel travel over the check boxes, in rows, short of a whole row.
    wheel: f32,
    /// Whole rows to scroll at the next sync.
    scroll: isize,
}

impl fmt::Debug for CheckList {
    /// Formats the check list's state; the model is not shown.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CheckList")
            .field("core", &self.core)
            .field("header", &self.header)
            .field("mode", &self.mode)
            .field("selected", &self.selected)
            .finish_non_exhaustive()
    }
}

impl CheckList {
    /// Creates a check list of the rows in a model, all unchecked.
    ///
    /// It is 200 by 200 pixels at the upper left-hand corner of its parent, with 20-pixel rows,
    /// no header, and [`SelectionMode::Multiple`], so Space can toggle several rows at once.
    ///
    /// # Arguments
    ///
    /// * `source` - The rows, such as a [`VecModel`](pushrod_widgets::list_view::VecModel).
    ///
    /// # Returns
    ///
    /// The new check list.
    pub fn new(source: impl ListModel) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(200, 200));

        core.set_event_mask(EventMask::KEYBOARD | EventMask::SCROLL);

        let marks = vec![Mark::Off; source.len()];

        Self {
            core,
            parts: PartList::new(),
            rows: Rc::new(RefCell::new(Rows {
                source: Box::new(source),
                marks,
                pending: Vec::new(),
            })),
            header: None,
            mode: SelectionMode::Multiple,
            selected: Vec::new(),
            shown: Vec::new(),
            top: 0,
            max_top: 0,
            toggle_requested: false,
            wheel: 0.0,
            scroll: 0,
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
    /// The check list, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height, header included.  Set it before adding the check list: rows are
    /// created for this height.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The check list, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        Widget::set_size(&mut self, size(width, height));
        self
    }

    /// Adds a header above the rows, with a check box that checks or clears them all.
    ///
    /// # Arguments
    ///
    /// * `label` - The header's text, such as `Include all`; empty for no header.
    ///
    /// # Returns
    ///
    /// The check list, for chaining.
    #[must_use]
    pub fn header(mut self, label: impl Into<String>) -> Self {
        self.set_header(label.into());
        self
    }

    /// Sets how rows are selected.  Set it before adding the check list.
    ///
    /// # Arguments
    ///
    /// * `mode` - The mode; [`SelectionMode::Multiple`] by default.
    ///
    /// # Returns
    ///
    /// The check list, for chaining.
    #[must_use]
    pub fn selection_mode(mut self, mode: SelectionMode) -> Self {
        self.mode = mode;
        self
    }

    /// Returns whether a row is checked.  A mixed row is not.
    ///
    /// # Arguments
    ///
    /// * `index` - The row, in the model.
    ///
    /// # Returns
    ///
    /// `true` when checked; `false` past the end.
    pub fn is_checked(&self, index: usize) -> bool {
        self.rows.borrow().marks.get(index) == Some(&Mark::On)
    }

    /// Returns whether a row is in the mixed (partly checked) state.
    ///
    /// # Arguments
    ///
    /// * `index` - The row, in the model.
    ///
    /// # Returns
    ///
    /// `true` while its box shows the mixed dash.
    pub fn is_mixed(&self, index: usize) -> bool {
        self.rows.borrow().marks.get(index) == Some(&Mark::Mixed)
    }

    /// Returns the checked rows.
    ///
    /// # Returns
    ///
    /// Their indexes in the model, in ascending order.
    pub fn checked_rows(&self) -> Vec<usize> {
        let rows = self.rows.borrow();

        (0..rows.marks.len())
            .filter(|&i| rows.marks[i] == Mark::On)
            .collect()
    }

    /// Checks or clears a row, without posting an event.
    ///
    /// # Arguments
    ///
    /// * `index` - The row, in the model; ignored past the end.
    /// * `checked` - The new state.
    pub fn set_checked(&mut self, index: usize, checked: bool) {
        self.set_mark(index, Mark::from_checked(checked));
    }

    /// Puts a row in the mixed (partly checked) state, for a row that stands for several things
    /// of which only some are chosen.  No event is posted.
    ///
    /// # Arguments
    ///
    /// * `index` - The row, in the model; ignored past the end.
    pub fn set_mixed(&mut self, index: usize) {
        self.set_mark(index, Mark::Mixed);
    }

    /// Changes the model's rows.  Check marks stay with their rows as rows are inserted and
    /// removed; a reset model starts unchecked.
    ///
    /// # Arguments
    ///
    /// * `change` - Changes the model, which reports what it did from
    ///   [`ListModel::take_changes`].
    ///
    /// # Returns
    ///
    /// `false`, without calling `change`, if the model is not an `M`.
    pub fn update_model<M: ListModel>(&mut self, change: impl FnOnce(&mut M)) -> bool {
        {
            let mut rows = self.rows.borrow_mut();
            let source: &mut dyn Any = &mut *rows.source;
            let Some(model) = source.downcast_mut::<M>() else {
                return false;
            };

            change(model);
            rows.absorb();
        }

        self.changed();
        true
    }

    /// Sets a row's mark.
    fn set_mark(&mut self, index: usize, mark: Mark) {
        if let Some(old) = self.rows.borrow_mut().marks.get_mut(index) {
            *old = mark;
        }

        self.changed();
    }

    /// Sets the header's text; empty removes the header.
    fn set_header(&mut self, label: String) {
        self.header = Some(label).filter(|text| !text.is_empty());
        self.changed();
    }

    /// Schedules the parts to be brought up to date, and a repaint.
    fn changed(&mut self) {
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Returns the height the header takes.
    fn header_height(&self) -> u32 {
        if self.header.is_some() {
            HEADER_HEIGHT
        } else {
            0
        }
    }

    /// Checks or clears rows for the user, posting [`CheckChanged`] for each row that changes.
    ///
    /// # Arguments
    ///
    /// * `indexes` - The rows.
    /// * `checked` - The new state.
    /// * `ctx` - Posts the events.
    fn user_check(
        &mut self,
        indexes: impl IntoIterator<Item = usize>,
        checked: bool,
        ctx: &mut EventCtx,
    ) {
        let id = self.get_id();
        let mark = Mark::from_checked(checked);

        for index in indexes {
            let changed = self
                .rows
                .borrow_mut()
                .marks
                .get_mut(index)
                .is_some_and(|old| std::mem::replace(old, mark) != mark);

            if changed {
                ctx.post(
                    EventTarget::ApplicationOnly,
                    CheckChanged { id, index, checked },
                );
            }
        }

        self.changed();
    }

    /// Toggles the selected rows: clears them if all are checked, otherwise checks them all.
    fn toggle_selected(&mut self, ctx: &mut EventCtx) {
        let selected = self.selected.clone();
        let check = !selected.iter().all(|&i| self.is_checked(i));

        self.user_check(selected, check, ctx);
    }

    /// Brings the list view up to date now, so the boxes can follow its rows, and reports a
    /// change of selection.
    fn sync_list(&mut self, cache: &mut WidgetCache, list: WidgetId, ctx: &mut EventCtx) {
        let top = self.header_height();
        let bounds = self.get_size();
        let area = size(bounds.w, bounds.h.saturating_sub(top));
        let unread = !self.rows.borrow().pending.is_empty();
        let scroll = std::mem::take(&mut self.scroll);

        if let Some(view) = cache.get_as_mut::<ListView>(list) {
            view.set_origin(point(0, top as i32));
            view.set_size(area);

            if unread {
                // Reaching for the model makes the view read its changes.
                let _ = view.model_mut::<SharedModel>();
            }

            if scroll != 0 {
                view.scroll_to_row(view.top_row().saturating_add_signed(scroll));
            }
        }

        // The list is a part of this check list, so it exists and is a composite.
        let _ = cache.arrange_parts(list);

        let Some(view) = cache.get_as::<ListView>(list) else {
            return;
        };
        let selected = view.selected_rows();

        self.top = view.top_row();
        self.max_top = view.row_count().saturating_sub(view.visible_rows());

        if selected != self.selected {
            self.selected = selected;
            ctx.emit(Event::SelectionChanged { id: self.get_id() });
        }
    }

    /// Places a check box in front of each row in view, and shows the row's mark.
    fn sync_boxes(&mut self, cache: &mut WidgetCache, list: WidgetId) {
        let Some(view) = cache.get_as::<ListView>(list) else {
            return;
        };
        let corner = view.get_origin();
        let row_ids = view.typed_parts().rows;
        let boxes = self.parts.list("box");

        self.shown = vec![None; boxes.len()];

        for (slot, &id) in boxes.iter().enumerate() {
            let row = row_ids
                .get(slot)
                .and_then(|&row| cache.get_as::<ListRow>(row))
                .filter(|row| !row.is_hidden())
                .and_then(|row| {
                    let (origin, height) = (row.get_origin(), row.get_size().h);

                    row.index()
                        .map(|index| (index, row.text().to_string(), origin, height))
                });

            let Some(check_box) = cache.get_as_mut::<CheckBox>(id) else {
                continue;
            };

            check_box.set_hidden(row.is_none());

            let Some((index, text, origin, height)) = row else {
                continue;
            };

            self.shown[slot] = Some(index);
            check_box.set_origin(point(corner.x + origin.x + BOX_INSET, corner.y + origin.y));
            check_box.set_size(size(BOX_WIDTH, height));

            // A lone `_` would make the next letter a mnemonic, which toggles the box.
            let name = text.replace('_', "__");

            if check_box.get_text() != name {
                check_box.set_text(name);
            }

            let mark = self.rows.borrow().marks.get(index).copied();

            mark.unwrap_or(Mark::Off).show_on(check_box);
        }
    }

    /// Places the header's check box, and shows whether all, some, or no rows are checked.
    fn sync_header(&self, cache: &mut WidgetCache) {
        let Some(check_box) = self
            .parts
            .get("header")
            .and_then(|id| cache.get_as_mut::<CheckBox>(id))
        else {
            return;
        };

        check_box.set_hidden(self.header.is_none());

        let Some(label) = &self.header else {
            return;
        };

        if &check_box.get_text() != label {
            check_box.set_text(label.clone());
        }

        let rows = self.rows.borrow();
        let mark = if rows.marks.iter().all(|&m| m == Mark::Off) {
            Mark::Off
        } else if rows.marks.iter().all(|&m| m == Mark::On) {
            Mark::On
        } else {
            Mark::Mixed
        };

        mark.show_on(check_box);
    }

    /// Scrolls for the wheel over a row's check box, which the list view does not see.
    ///
    /// # Arguments
    ///
    /// * `rows` - How far, in rows; positive shows rows further down.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] unless the list is already at that end.
    fn wheel_over_box(&mut self, rows: f32) -> Propagation {
        let can_scroll = (rows > 0.0 && self.top < self.max_top) || (rows < 0.0 && self.top > 0);

        if !can_scroll {
            return Propagation::Continue;
        }

        self.wheel += rows;

        let whole = self.wheel.trunc();

        if whole != 0.0 {
            self.wheel -= whole;
            self.scroll += whole as isize;
            self.request_arrange_parts();
        }

        Propagation::Stop
    }
}

impl Widget for CheckList {
    /// Returns the check list's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the check list's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Lets the check list take Space before the list view uses it for type-ahead.
    ///
    /// # Returns
    ///
    /// Always `true`.
    fn handles_capture(&self) -> bool {
        true
    }

    /// Lists the widget's properties: the core properties, then `header`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text(
            "header",
            self.header.clone().unwrap_or_default(),
        ));
        list
    }

    /// Sets a property by name; `header`, or else a core property.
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
        match (name, value) {
            ("header", PropertyValue::Text(label)) => {
                let changed = self.header.as_deref().unwrap_or_default() != label;

                self.set_header(label.clone());
                Ok(changed)
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Draws the header's gray row and its border.  The list view draws the rows.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the check list.
    fn paint(&self, p: &mut dyn Painter) {
        if self.header.is_some() {
            let band = Rect::new(0, 0, self.get_size().w, HEADER_HEIGHT);

            p.fill_rect(band, self.style().background.unwrap_or(HEADER_COLOR));
            paint::border_rect(p, band, Color::BLACK, 1);
        }
    }

    /// Describes the check list for assistive technology: a group whose value is the checked
    /// rows.
    ///
    /// # Returns
    ///
    /// The role and value.
    fn accessibility(&self) -> AccessInfo {
        let checked = self.checked_rows();
        let rows = self.rows.borrow();
        let value = checked
            .iter()
            .map(|&i| rows.source.item(i))
            .collect::<Vec<_>>()
            .join(", ");

        AccessInfo::of(self, Role::Group).with_value(value)
    }

    /// Takes Space from the list view, and the wheel from the row check boxes.
    ///
    /// # Arguments
    ///
    /// * `event` - The event, on its way to or from a part.
    /// * `ctx` - Tells the phase.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what the check list handled.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::KeyPressed {
                id,
                key: Key::Char(' '),
                modifiers,
                repeat,
            } if ctx.phase() == EventPhase::Capture
                && self.parts.get("list") == Some(*id)
                && !modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) =>
            {
                // The selection is read from the list at the next sync.
                if !repeat {
                    self.toggle_requested = true;
                    self.request_arrange_parts();
                }

                Propagation::Stop
            }
            Event::Scrolled { id, precise, .. } if self.parts.name_of(*id).is_some_and(is_box) => {
                self.wheel_over_box(-precise.y * WHEEL_ROWS as f32)
            }
            _ => Propagation::Continue,
        }
    }

    /// Returns the check list as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the check list as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

/// Returns whether a part name is a row check box's.
fn is_box(name: &str) -> bool {
    name.starts_with("box:")
}

impl Composite for CheckList {
    /// Creates the list view, then a check box for each row it can show, then the header's.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let bounds = self.get_size();
        let list = ListView::new(SharedModel(Rc::clone(&self.rows)))
            .size(bounds.w, bounds.h)
            .selection_mode(self.mode)
            .row_style(|_| RowStyle::default().with_indent(TEXT_INDENT));

        parts.add("list", list);

        for i in 0..(bounds.h / DEFAULT_ROW_HEIGHT).max(1) {
            let mut check_box = CheckBox::new("");

            // The keyboard stays with the list.
            check_box.set_behavior(Behavior::empty());
            check_box.set_hidden(true);
            parts.add(format!("box:{i}"), check_box);
        }

        parts.add("header", CheckBox::new(""));
    }

    /// Returns the check list's parts.
    ///
    /// # Returns
    ///
    /// The `PartList`.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the check list's parts for modification.
    ///
    /// # Returns
    ///
    /// The `PartList`.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Updates the list view, toggles for a pending Space, and lines the check boxes up with the
    /// rows.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Queues the events.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let Some(list) = self.parts.get("list") else {
            return;
        };

        self.sync_list(cache, list, ctx);

        if std::mem::take(&mut self.toggle_requested) {
            self.toggle_selected(ctx);
        }

        self.sync_boxes(cache, list);
        self.sync_header(cache);
    }

    /// Places the header's check box.  The other parts are placed by
    /// [`Composite::sync_parts`], which needs the list's rows.
    ///
    /// # Returns
    ///
    /// The header's box and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let width = self.get_size().w.saturating_sub(2 * HEADER_BOX_X as u32);

        self.parts
            .get("header")
            .map(|id| (id, Rect::new(HEADER_BOX_X, 0, width, HEADER_BOX_HEIGHT)))
            .into_iter()
            .collect()
    }

    /// Follows clicks on the boxes, and the list view's selection, scrolling, and activation.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `ctx` - Queues the events.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        let Some(name) = self.parts.name_of(part) else {
            return;
        };

        match event {
            Event::Toggled { checked, .. } if name == "header" => {
                let all = 0..self.rows.borrow().marks.len();

                self.user_check(all, *checked, ctx);
            }
            Event::Toggled { checked, .. } => {
                let row = name
                    .strip_prefix("box:")
                    .and_then(|slot| slot.parse::<usize>().ok())
                    .and_then(|slot| self.shown.get(slot).copied().flatten());

                if let Some(index) = row {
                    self.user_check([index], *checked, ctx);
                }
            }
            Event::SelectionChanged { .. } | Event::ViewportChanged { .. } if name == "list" => {
                self.request_arrange_parts();
            }
            Event::Activated { .. } if name == "list" => {
                ctx.emit(Event::Activated { id: self.get_id() });
            }
            _ => {}
        }
    }
}

/// Registers check list callbacks on the [`Engine`].
///
/// # Type Parameters
///
/// * `S` - The application state passed to callbacks.
pub trait CheckListCallbacks<S> {
    /// Registers a callback that runs each time the user checks or clears a row, once for each
    /// row changed.
    ///
    /// # Arguments
    ///
    /// * `id` - The check list.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the check list's ID,
    ///   the row, and whether it is now checked.
    fn on_check_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize, bool) + 'static;
}

impl<S: 'static> CheckListCallbacks<S> for Engine<S> {
    /// See [`CheckListCallbacks::on_check_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The check list.
    /// * `callback` - Called for each row the user checks or clears.
    fn on_check_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize, bool) + 'static,
    {
        self.on_custom::<CheckChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.index, changed.checked);
            }
        });
    }
}
