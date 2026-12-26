// Editable List Widget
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

//! # Editable list
//!
//! A short list the user maintains, with the buttons that change it underneath: search paths,
//! ignored words, recipients.
//!
//! An [`EditableList`] shows its items in a [`ListView`], with `+` and `-` buttons below at the
//! left and up and down buttons at the right.
//!
//! | Action | What it does |
//! |---|---|
//! | **+** | adds an empty row and starts editing it |
//! | **-** | removes the selected rows |
//! | up and down | move the selected rows one place |
//! | double-click or **F2** | edits a row in place |
//! | drag a row | moves it to where the line shows; Escape cancels |
//! | **Return** while editing | keeps the text, unless it is refused |
//! | **Escape** while editing | leaves the row as it was, and drops a new row |
//!
//! Moving the focus elsewhere while editing keeps the text too; refused text is dropped there.
//! An empty text is always refused, [`EditableList::validate`] refuses what the application
//! says, and [`EditableList::unique`] refuses a text another row has.  Space around the text is
//! removed.  A new row is not an item until its text is kept.
//!
//! | Event (custom payload) | When | Callback |
//! |---|---|---|
//! | [`ItemsChanged`] `{ id }` | the user adds, removes, edits, or moves an item | [`EditableListCallbacks::on_items_change`] |
//!
//! # Parts
//!
//! The parts are `list` (the [`ListView`], which holds the selection), `add`, `remove`, `up`,
//! and `down` (each a `GlyphButton`), `editor` (a `TextField`, shown while editing), and `mark`
//! (the line that shows where a dragged row goes).
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::editable_list::{EditableList, EditableListCallbacks};
//!
//! let mut engine: Engine<usize> = Engine::new(size(320, 200), 30);
//! let paths = EditableList::new(["/usr/share/fonts", "/home/user/fonts"])
//!     .unique(true)
//!     .validate(|path| path.starts_with('/'));
//!
//! assert_eq!(paths.items().len(), 2);
//!
//! let id = engine.add_widget(paths);
//!
//! engine.on_items_change(id, |changes, _ui, _id| *changes += 1);
//! ```

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder, TypedParts};
use pushrod::engine::{Engine, Ui};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventPhase, EventTarget, Propagation};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_text, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::list_view::{ListModel, ListRow, ListView, ModelChange, SelectionMode};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text_field::TextField;

/// The height of the button bar under the list.
const BAR_HEIGHT: u32 = 22;

/// The width of the `+` and `-` buttons, which share a border.
const EDIT_BUTTON_WIDTH: u32 = 26;

/// How far from the right edge the up and down buttons start.
const UP_FROM_END: i32 = 52;
const DOWN_FROM_END: i32 = 29;

/// How far the pointer moves before a press on a row becomes a drag.
const DRAG_DISTANCE: i32 = 4;

/// The room a text field keeps around its edit box for the focus ring.  The editor is this much
/// larger than its row on every side, so the edit box covers the row exactly.
const EDITOR_RING: u32 = 2;

/// The thickness of the line that shows where a dragged row goes.
const MARK_HEIGHT: u32 = 2;

/// The events an editable list posts, for the widget registry.
pub(crate) const EDITABLE_LIST_EVENTS: &[EventInfo] = &[EventInfo::new(
    "ItemsChanged",
    "The user added, removed, edited, or moved an item.",
    EventKind::Custom,
    &[PayloadField::new("id", "WidgetId")],
)
.default_event()
.with_callback("on_items_change")];

/// Payload of the custom event posted when the user adds, removes, edits, or moves items.
/// Receive it with [`EditableListCallbacks::on_items_change`], or with
/// `Engine::on_custom::<ItemsChanged, _>`, and read the new list with [`EditableList::items`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemsChanged {
    /// The editable list.
    pub id: WidgetId,
}

/// The items, shared by the editable list and its list view.
#[derive(Default)]
struct Rows {
    items: Vec<String>,
    /// Changes the list view has not read yet.
    pending: Vec<ModelChange>,
}

impl Rows {
    /// Removes a row and records the change.
    fn remove(&mut self, row: usize) -> String {
        self.pending.push(ModelChange::Removed(row..row + 1));
        self.items.remove(row)
    }

    /// Inserts a row and records the change.
    fn insert(&mut self, row: usize, text: String) {
        self.items.insert(row, text);
        self.pending.push(ModelChange::Inserted(row..row + 1));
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

    /// Hands over the changes made since the last call.
    ///
    /// # Returns
    ///
    /// The changes, oldest first.
    fn take_changes(&mut self) -> Vec<ModelChange> {
        std::mem::take(&mut self.0.borrow_mut().pending)
    }
}

/// The row being edited.
#[derive(Debug, Clone, Copy)]
struct Edit {
    row: usize,
    /// The row was added by `+`, and is not an item until its text is kept.
    new: bool,
}

/// A press on a row that may become a drag.
#[derive(Debug, Clone, Copy)]
struct Drag {
    from: usize,
    start: Point,
    /// The gap the row goes to: how many rows come before it.  `None` until the pointer moved.
    to: Option<usize>,
}

/// How editing ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Finish {
    /// Return: refused text keeps the editor open.
    Return,
    /// The focus or the action moved elsewhere: refused text is dropped.
    Leave,
    /// Escape: the text is dropped.
    Cancel,
}

/// What the user asked for, done at the next sync, when the parts can be reached.
#[derive(Debug, Clone, Copy)]
enum Request {
    Add,
    Remove,
    Move {
        up: bool,
    },
    EditCursor,
    Finish(Finish),
    Press {
        part: WidgetId,
        position: Point,
        count: u8,
    },
    Drag(Point),
    Release,
    CancelDrag,
}

/// What [`EditableList::validate`] was given.
type Rule = Box<dyn Fn(&str) -> bool>;

/// A list the user maintains, with buttons to add, remove, and reorder its items.
///
/// See the [module documentation](self) for its behavior.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::editable_list::EditableList;
///
/// let mut words = EditableList::new(["teh", "recieve"]).at(10, 10).size(220, 124);
///
/// words.set_items(["adn"]);
///
/// assert_eq!(words.items(), ["adn"]);
/// ```
pub struct EditableList {
    core: WidgetCore,
    parts: PartList,
    rows: Rc<RefCell<Rows>>,
    rule: Option<Rule>,
    unique: bool,
    requests: Vec<Request>,
    editing: Option<Edit>,
    drag: Option<Drag>,
}

impl fmt::Debug for EditableList {
    /// Formats the list's state; the rule is not shown.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EditableList")
            .field("core", &self.core)
            .field("items", &self.items())
            .field("unique", &self.unique)
            .finish_non_exhaustive()
    }
}

impl EditableList {
    /// Creates an editable list of some items.
    ///
    /// It is 220 by 124 pixels, five rows and the buttons, at the upper left-hand corner of its
    /// parent.  The items given here are not checked against the rules.
    ///
    /// # Arguments
    ///
    /// * `items` - The items, top to bottom.
    ///
    /// # Returns
    ///
    /// The new editable list.
    pub fn new<I>(items: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        let mut core = WidgetCore::new(point(0, 0), size(220, 124));

        core.set_event_mask(
            EventMask::KEYBOARD | EventMask::POINTER_BUTTONS | EventMask::POINTER_MOTION,
        );

        Self {
            core,
            parts: PartList::new(),
            rows: Rc::new(RefCell::new(Rows {
                items: items.into_iter().map(Into::into).collect(),
                pending: Vec::new(),
            })),
            rule: None,
            unique: false,
            requests: Vec::new(),
            editing: None,
            drag: None,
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
    /// The editable list, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height, buttons included.  Set it before adding the editable list:
    /// rows are created for this height.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels; at least 103 keeps the buttons apart.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The editable list, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        Widget::set_size(&mut self, size(width, height));
        self
    }

    /// Refuses the texts a rule rejects, when the user adds or edits an item.
    ///
    /// # Arguments
    ///
    /// * `rule` - Returns `true` for a text the list may hold.
    ///
    /// # Returns
    ///
    /// The editable list, for chaining.
    #[must_use]
    pub fn validate(mut self, rule: impl Fn(&str) -> bool + 'static) -> Self {
        self.rule = Some(Box::new(rule));
        self
    }

    /// Sets whether a text another row already has is refused.
    ///
    /// # Arguments
    ///
    /// * `unique` - `true` to reject duplicates; `false` by default.
    ///
    /// # Returns
    ///
    /// The editable list, for chaining.
    #[must_use]
    pub fn unique(mut self, unique: bool) -> Self {
        self.unique = unique;
        self
    }

    /// Returns the items, such as after [`ItemsChanged`].
    ///
    /// # Returns
    ///
    /// The items, top to bottom, without a row `+` added that has no text yet.
    pub fn items(&self) -> Vec<String> {
        let mut items = self.rows.borrow().items.clone();

        if let Some(edit) = self.editing.filter(|edit| edit.new)
            && edit.row < items.len()
        {
            items.remove(edit.row);
        }

        items
    }

    /// Replaces the items, ending any editing.  No event is posted.
    ///
    /// # Arguments
    ///
    /// * `items` - The new items, top to bottom; they are not checked against the rules.
    pub fn set_items<I>(&mut self, items: I)
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        {
            let mut rows = self.rows.borrow_mut();

            rows.items = items.into_iter().map(Into::into).collect();
            rows.pending.push(ModelChange::Reset);
        }

        self.editing = None;
        self.drag = None;
        self.requests.clear();
        self.changed();
    }

    /// Schedules the parts to be brought up to date, and a repaint.
    fn changed(&mut self) {
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Queues a request for the next sync.
    fn push(&mut self, request: Request) {
        self.requests.push(request);
        self.request_arrange_parts();
    }

    /// Returns whether a row may hold a text.
    fn accepts(&self, row: usize, text: &str) -> bool {
        let taken = self.unique
            && self
                .rows
                .borrow()
                .items
                .iter()
                .enumerate()
                .any(|(other, item)| other != row && item == text);

        !text.is_empty() && !taken && self.rule.as_ref().is_none_or(|rule| rule(text))
    }

    /// Posts [`ItemsChanged`].
    fn announce(&self, ctx: &mut EventCtx) {
        ctx.post(
            EventTarget::ApplicationOnly,
            ItemsChanged { id: self.get_id() },
        );
    }

    /// Returns a part's ID.
    fn id_of(&self, name: &str) -> Option<WidgetId> {
        self.parts.get(name)
    }

    /// Makes the list view read the changes to the rows now.
    fn read_rows(&self, cache: &mut WidgetCache, list: WidgetId) {
        if let Some(view) = cache.get_as_mut::<ListView>(list) {
            // Reaching for the model makes the view read its changes.
            let _ = view.model_mut::<SharedModel>();
        }

        // The list is a part of this widget, so it exists and is a composite.
        let _ = cache.arrange_parts(list);
    }

    /// Returns the selected rows.
    fn selected(cache: &WidgetCache, list: WidgetId) -> Vec<usize> {
        cache
            .get_as::<ListView>(list)
            .map(ListView::selected_rows)
            .unwrap_or_default()
    }

    /// Does one request.
    fn apply(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        list: WidgetId,
        request: Request,
    ) {
        match request {
            Request::Add => {
                self.finish(cache, ctx, list, Finish::Leave);

                let row = {
                    let mut rows = self.rows.borrow_mut();
                    let row = rows.items.len();

                    rows.insert(row, String::new());
                    row
                };

                self.start(cache, list, Edit { row, new: true });
            }
            Request::Remove => {
                self.finish(cache, ctx, list, Finish::Leave);
                self.remove_selected(cache, ctx, list);
            }
            Request::Move { up } => {
                self.finish(cache, ctx, list, Finish::Leave);
                self.move_selected(cache, ctx, list, up);
            }
            Request::EditCursor => {
                // The row with the keyboard cursor, if anything is selected.
                let row = cache
                    .get_as::<ListView>(list)
                    .filter(|view| !view.selected_rows().is_empty())
                    .and_then(ListView::cursor_row);

                if let Some(row) = row {
                    self.start(cache, list, Edit { row, new: false });
                }
            }
            Request::Finish(how) => {
                // The focus may have come back before this sync.
                let back = how == Finish::Leave
                    && self
                        .id_of("editor")
                        .is_some_and(|id| cache.focused() == Some(id));

                if !back {
                    self.finish(cache, ctx, list, how);
                }
            }
            Request::Press {
                part,
                position,
                count,
            } => self.press(cache, ctx, list, part, position, count),
            Request::Drag(position) => self.drag_to(cache, list, position),
            Request::Release => self.drop_row(cache, ctx, list),
            Request::CancelDrag => self.drag = None,
        }
    }

    /// Selects a row and shows the editor over it, with the keyboard.
    fn start(&mut self, cache: &mut WidgetCache, list: WidgetId, edit: Edit) {
        let Some(editor) = self.id_of("editor") else {
            return;
        };

        self.drag = None;
        self.read_rows(cache, list);

        if let Some(view) = cache.get_as_mut::<ListView>(list) {
            view.select(edit.row);
        }

        let _ = cache.arrange_parts(list);
        let text = self.rows.borrow().items.get(edit.row).cloned();
        let Some(text) = text else {
            return;
        };

        self.editing = Some(edit);

        if let Some(field) = cache.get_as_mut::<TextField>(editor) {
            field.set_text(&text);
            field.select(0..text.chars().count());
            field.set_hidden(false);
        }

        self.place_editor(cache, list);
        cache.set_focus(editor);
    }

    /// Ends editing, keeping the text if the way it ends and the rules allow.
    fn finish(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, list: WidgetId, how: Finish) {
        let (Some(edit), Some(editor)) = (self.editing, self.id_of("editor")) else {
            return;
        };
        let text = cache
            .get_as::<TextField>(editor)
            .map(TextField::text)
            .unwrap_or_default();
        let text = text.trim();
        let old = self.rows.borrow().items.get(edit.row).cloned();
        let Some(old) = old else {
            return;
        };
        let unchanged = !edit.new && text == old;
        let keep = how != Finish::Cancel && !unchanged && self.accepts(edit.row, text);

        if how == Finish::Return && !keep && !unchanged {
            return;
        }

        self.editing = None;

        if keep {
            let mut rows = self.rows.borrow_mut();

            rows.items[edit.row] = text.to_string();
            rows.pending
                .push(ModelChange::Changed(edit.row..edit.row + 1));
            drop(rows);
            self.announce(ctx);
        } else if edit.new {
            self.rows.borrow_mut().remove(edit.row);
        }

        Self::hide_editor(cache, editor, list);
        self.read_rows(cache, list);
    }

    /// Removes the selected rows and selects the one that takes the first one's place.
    fn remove_selected(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, list: WidgetId) {
        let selected = Self::selected(cache, list);
        let Some(&first) = selected.first() else {
            return;
        };
        let left = {
            let mut rows = self.rows.borrow_mut();

            for &row in selected.iter().rev() {
                if row < rows.items.len() {
                    rows.remove(row);
                }
            }

            rows.items.len()
        };

        self.read_rows(cache, list);

        if left > 0
            && let Some(view) = cache.get_as_mut::<ListView>(list)
        {
            view.select(first.min(left - 1));
        }

        self.announce(ctx);
    }

    /// Moves every selected row one place, past the unselected row next to it.  The list view's
    /// selection follows the rows, as it is the unselected ones that are moved.
    fn move_selected(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        list: WidgetId,
        up: bool,
    ) {
        let selected = Self::selected(cache, list);
        let moved = {
            let mut rows = self.rows.borrow_mut();
            let len = rows.items.len();
            let mut marks = vec![false; len];
            let mut moved = false;

            for &row in selected.iter().filter(|&&row| row < len) {
                marks[row] = true;
            }

            for step in 1..len {
                // Upward from the top, or downward from the bottom.
                let (row, next) = if up {
                    (step, step - 1)
                } else {
                    (len - 1 - step, len - step)
                };

                if marks[row] && !marks[next] {
                    let text = rows.remove(next);

                    rows.insert(row, text);
                    marks.swap(row, next);
                    moved = true;
                }
            }

            moved
        };

        if !moved {
            return;
        }

        self.read_rows(cache, list);
        self.reveal_selection(cache, list, up);
        self.announce(ctx);
    }

    /// Scrolls so the first selected row, or the last, is in view.
    fn reveal_selection(&self, cache: &mut WidgetCache, list: WidgetId, first: bool) {
        let Some(view) = cache.get_as_mut::<ListView>(list) else {
            return;
        };
        let selected = view.selected_rows();
        let row = if first {
            selected.first()
        } else {
            selected.last()
        };

        if let Some(&row) = row
            && view.row_origin(row).is_none()
        {
            let top = if first {
                row
            } else {
                (row + 1).saturating_sub(view.visible_rows())
            };

            view.scroll_to_row(top);
            let _ = cache.arrange_parts(list);
        }
    }

    /// Handles a press on a row: a double-click edits it, and a single one may start a drag.
    fn press(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        list: WidgetId,
        part: WidgetId,
        position: Point,
        count: u8,
    ) {
        let Some(row) = cache.get_as::<ListRow>(part).and_then(ListRow::index) else {
            return;
        };

        if self.editing.is_some_and(|edit| edit.row == row) {
            return;
        }

        // A new row is the last one, so dropping it does not move the row pressed.
        self.finish(cache, ctx, list, Finish::Leave);

        if count >= 2 {
            self.start(cache, list, Edit { row, new: false });
        } else {
            self.drag = Some(Drag {
                from: row,
                start: position,
                to: None,
            });
        }
    }

    /// Follows the pointer with the pressed row, scrolling a row when it leaves the list.
    fn drag_to(&mut self, cache: &mut WidgetCache, list: WidgetId, position: Point) {
        let Some(mut drag) = self.drag else {
            return;
        };

        if drag.to.is_none()
            && (position.x - drag.start.x).abs() < DRAG_DISTANCE
            && (position.y - drag.start.y).abs() < DRAG_DISTANCE
        {
            return;
        }

        let inside = cache.absolute_origin(list);
        // While this widget syncs, it is out of the cache, which counts its origin as zero.
        let y = position.y - inside.y - self.get_origin().y;
        let Some(view) = cache.get_as_mut::<ListView>(list) else {
            return;
        };
        let height = view.get_row_height() as i32;

        if y < 0 {
            view.scroll_to_row(view.top_row().saturating_sub(1));
        } else if y >= view.get_size().h as i32 {
            view.scroll_to_row(view.top_row() + 1);
        }

        let slot = (y - 1 + height / 2).div_euclid(height);
        let slot = slot.clamp(0, view.visible_rows() as i32) as usize;

        drag.to = Some((view.top_row() + slot).min(view.row_count()));
        self.drag = Some(drag);
        let _ = cache.arrange_parts(list);
    }

    /// Ends a press, moving a dragged row to the gap it was left at.
    fn drop_row(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, list: WidgetId) {
        let Some(Drag {
            from,
            to: Some(gap),
            ..
        }) = self.drag.take()
        else {
            return;
        };
        // The row itself leaves a place before the gaps after it.
        let to = if gap > from { gap - 1 } else { gap };

        {
            let mut rows = self.rows.borrow_mut();

            if to == from || from >= rows.items.len() || to >= rows.items.len() {
                return;
            }

            let text = rows.remove(from);

            rows.insert(to, text);
        }

        self.read_rows(cache, list);

        if let Some(view) = cache.get_as_mut::<ListView>(list) {
            view.select(to);
        }

        self.announce(ctx);
    }

    /// Keeps the editor over its row, ending the editing when the row is scrolled away, and
    /// hides it when nothing is being edited.
    fn follow_editor(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, list: WidgetId) {
        if self.editing.is_some() {
            if !self.place_editor(cache, list) {
                self.finish(cache, ctx, list, Finish::Leave);
            }
        } else if let Some(editor) = self.id_of("editor") {
            // `set_items` ends the editing without reaching the parts.
            Self::hide_editor(cache, editor, list);
        }
    }

    /// Hides the editor, handing the focus to the list if the editor has it.
    fn hide_editor(cache: &mut WidgetCache, editor: WidgetId, list: WidgetId) {
        if cache.focused() == Some(editor) {
            cache.set_focus(list);
        }

        if let Some(field) = cache.get_mut(editor)
            && !field.is_hidden()
        {
            field.set_hidden(true);
        }
    }

    /// Places the editor over the row being edited.  Returns `false` if the row is out of view.
    fn place_editor(&self, cache: &mut WidgetCache, list: WidgetId) -> bool {
        let (Some(edit), Some(editor)) = (self.editing, self.id_of("editor")) else {
            return false;
        };
        let Some(view) = cache.get_as::<ListView>(list) else {
            return false;
        };
        let Some(origin) = view.row_origin(edit.row) else {
            return false;
        };
        let height = view.get_row_height();
        // The row widgets say where the rows are across: in a right-to-left list the scroll bar
        // is at the left, and `row_origin` does not mirror.
        let (x, width) = view
            .typed_parts()
            .rows
            .first()
            .and_then(|&row| cache.get(row))
            .map_or((origin.x, 0), |row| (row.get_origin().x, row.get_size().w));

        let ring = EDITOR_RING as i32;
        let origin = point(x - ring, origin.y - ring);
        let extent = size(width + 2 * EDITOR_RING, height + 2 * EDITOR_RING);

        if let Some(field) = cache.get_mut(editor) {
            if field.get_origin() != origin {
                field.set_origin(origin);
            }

            if field.get_size() != extent {
                field.set_size(extent);
            }
        }

        true
    }

    /// Shows the line where a dragged row goes, or hides it.
    fn show_mark(&self, cache: &mut WidgetCache, list: WidgetId) {
        let Some(mark) = self.id_of("mark") else {
            return;
        };
        let place = self.drag.and_then(|drag| drag.to).and_then(|gap| {
            let view = cache.get_as::<ListView>(list)?;
            let slot = gap.checked_sub(view.top_row())? as u32;
            let y = (slot * view.get_row_height()).min(view.get_size().h - MARK_HEIGHT);

            Some(Rect::new(
                1,
                y as i32,
                view.get_size().w.saturating_sub(2),
                MARK_HEIGHT,
            ))
        });

        let Some(widget) = cache.get_mut(mark) else {
            return;
        };

        widget.set_hidden(place.is_none());

        if let Some(rect) = place {
            widget.set_origin(point(rect.x, rect.y));
            widget.set_size(size(rect.w, rect.h));
        }
    }

    /// Enables the buttons that have something to do.
    fn sync_buttons(&self, cache: &mut WidgetCache, list: WidgetId) {
        let enabled = self.is_enabled();
        let selected = Self::selected(cache, list);
        let len = self.rows.borrow().items.len();
        let free = |row: usize| row < len && !selected.contains(&row);
        let states = [
            ("add", true),
            ("remove", !selected.is_empty()),
            ("up", selected.iter().any(|&row| row > 0 && free(row - 1))),
            ("down", selected.iter().any(|&row| free(row + 1))),
        ];

        for (name, can) in states {
            if let Some(button) = self.id_of(name).and_then(|id| cache.get_mut(id))
                && button.is_enabled() != (enabled && can)
            {
                button.set_enabled(enabled && can);
            }
        }
    }
}

impl Widget for EditableList {
    /// Returns the editable list's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the editable list's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the editable list and, before the next frame, its parts.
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

    /// Lets the editable list see presses on the rows, and Return and Escape on the editor,
    /// before the parts do.
    ///
    /// # Returns
    ///
    /// Always `true`.
    fn handles_capture(&self) -> bool {
        true
    }

    /// Lists the widget's properties: the core properties, then `items` and `unique`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("items", self.items().join("\n")));
        list.push(Property::bool("unique", self.unique));
        list
    }

    /// Sets a property by name; `items` (one per line), `unique`, or else a core property.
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
        match name {
            "items" => {
                let items: Vec<String> = expect_text(name, value)?
                    .lines()
                    .map(str::to_string)
                    .collect();

                if items == self.items() {
                    return Ok(false);
                }

                self.set_items(items);
                Ok(true)
            }
            "unique" => {
                let on = expect_bool(name, value)?;

                track(self, |w| w.unique = on)
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Draws the widget's color behind the buttons, if one is set.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the editable list.
    fn paint(&self, p: &mut dyn Painter) {
        if self.get_color().a == 0 {
            p.erase_rect(Rect::new(0, 0, self.get_size().w, self.get_size().h));
        } else {
            paint::fill(p, self.get_color());
        }
    }

    /// Describes the editable list for assistive technology: a group whose value is the items.
    ///
    /// # Returns
    ///
    /// The role and value.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group).with_value(self.items().join(", "))
    }

    /// Follows presses and drags on the rows, F2 on the list, and Return and Escape in the
    /// editor.
    ///
    /// # Arguments
    ///
    /// * `event` - The event, on its way to a part.
    /// * `ctx` - Tells the phase.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys the editable list used.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if ctx.phase() != EventPhase::Capture || !self.is_enabled() {
            return Propagation::Continue;
        }

        match event {
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                count,
            } if self.parts.name_of(*id).is_none() => {
                // Not one of this widget's own parts: a row of the list, or its scroll bar.
                self.push(Request::Press {
                    part: *id,
                    position: *position,
                    count: *count,
                });
            }
            Event::PointerMoved { position, .. } if self.drag.is_some() => {
                self.push(Request::Drag(*position));
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } => self.push(Request::Release),
            Event::KeyPressed {
                id, key, modifiers, ..
            } if !modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) => {
                let editor = self.id_of("editor") == Some(*id);
                let request = match key {
                    Key::Return | Key::KpEnter if editor => Request::Finish(Finish::Return),
                    Key::Escape if editor => Request::Finish(Finish::Cancel),
                    Key::Escape if self.drag.is_some_and(|drag| drag.to.is_some()) => {
                        Request::CancelDrag
                    }
                    Key::F(2) if self.id_of("list") == Some(*id) => Request::EditCursor,
                    _ => return Propagation::Continue,
                };

                self.push(request);
                return Propagation::Stop;
            }
            _ => {}
        }

        Propagation::Continue
    }

    /// Returns the editable list as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the editable list as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for EditableList {
    /// Creates the list view, the drag line, the editor, and the four buttons.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let bounds = self.get_size();
        let list = ListView::new(SharedModel(Rc::clone(&self.rows)))
            .size(bounds.w, bounds.h.saturating_sub(BAR_HEIGHT))
            .selection_mode(SelectionMode::Multiple);
        let mut mark = Panel::new();
        let mut editor = TextField::new();

        mark.set_color(Color::BLACK);
        mark.set_hidden(true);
        editor.set_hidden(true);

        parts.add("list", list);
        parts.add("mark", mark);
        parts.add("editor", editor);

        for (name, glyph) in [
            ("add", '+'),
            ("remove", '-'),
            ("up", '\u{25B2}'),
            ("down", '\u{25BC}'),
        ] {
            let mut button = GlyphButton::new(glyph);

            // So the keyboard alone can change the list.
            button.set_behavior(button.behavior() | Behavior::FOCUSABLE);
            parts.add(name, button);
        }
    }

    /// Returns the editable list's parts.
    ///
    /// # Returns
    ///
    /// The `PartList`.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the editable list's parts for modification.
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

    /// Places the list above the button bar, `+` and `-` at its left, and up and down at its
    /// right.  The editor and the drag line are placed by [`Composite::sync_parts`].
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let bounds = self.get_size();
        let list_height = bounds.h.saturating_sub(BAR_HEIGHT);
        let y = list_height as i32;
        let minus = EDIT_BUTTON_WIDTH as i32 - 1;
        let width = bounds.w as i32;
        let after_minus = minus + EDIT_BUTTON_WIDTH as i32;
        let up = (width - UP_FROM_END).max(after_minus);
        let down = up + UP_FROM_END - DOWN_FROM_END;

        [
            ("list", Rect::new(0, 0, bounds.w, list_height)),
            ("add", Rect::new(0, y, EDIT_BUTTON_WIDTH, BAR_HEIGHT)),
            ("remove", Rect::new(minus, y, EDIT_BUTTON_WIDTH, BAR_HEIGHT)),
            ("up", Rect::new(up, y, BAR_HEIGHT, BAR_HEIGHT)),
            ("down", Rect::new(down, y, BAR_HEIGHT, BAR_HEIGHT)),
        ]
        .into_iter()
        .filter_map(|(name, rect)| self.id_of(name).map(|id| (id, rect)))
        .collect()
    }

    /// Does what was asked since the last time, and brings the list, the editor, the drag line,
    /// and the buttons up to date.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Posts [`ItemsChanged`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let Some(list) = self.id_of("list") else {
            return;
        };
        let bounds = self.get_size();

        if let Some(view) = cache.get_as_mut::<ListView>(list) {
            view.set_size(size(bounds.w, bounds.h.saturating_sub(BAR_HEIGHT)));

            if view.is_enabled() != self.is_enabled() {
                view.set_enabled(self.is_enabled());
            }
        }

        if !self.is_enabled() {
            self.requests.clear();
            self.drag = None;
            self.finish(cache, ctx, list, Finish::Cancel);
        }

        self.read_rows(cache, list);

        for request in std::mem::take(&mut self.requests) {
            self.apply(cache, ctx, list, request);
        }

        self.follow_editor(cache, ctx, list);
        self.show_mark(cache, list);
        self.sync_buttons(cache, list);
    }

    /// Follows the buttons, the list's selection and scrolling, and the editor losing the focus.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused: the items are announced when the parts are synced.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        let request = match (event, self.parts.name_of(part)) {
            (Event::Clicked { .. }, Some("add")) => Request::Add,
            (Event::Clicked { .. }, Some("remove")) => Request::Remove,
            (Event::Clicked { .. }, Some("up")) => Request::Move { up: true },
            (Event::Clicked { .. }, Some("down")) => Request::Move { up: false },
            (Event::EditingFinished { .. }, Some("editor")) => Request::Finish(Finish::Leave),
            (Event::SelectionChanged { .. } | Event::ViewportChanged { .. }, Some("list")) => {
                self.request_arrange_parts();
                return;
            }
            _ => return,
        };

        self.push(request);
    }
}

/// Registers editable list callbacks on the [`Engine`].
///
/// # Type Parameters
///
/// * `S` - The application state passed to callbacks.
pub trait EditableListCallbacks<S> {
    /// Registers a callback that runs each time the user adds, removes, edits, or moves items.
    ///
    /// # Arguments
    ///
    /// * `id` - The editable list.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the editable
    ///   list's ID.
    fn on_items_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static;
}

impl<S: 'static> EditableListCallbacks<S> for Engine<S> {
    /// See [`EditableListCallbacks::on_items_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The editable list.
    /// * `callback` - Called each time the user changes the items.
    fn on_items_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static,
    {
        self.on_custom::<ItemsChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id);
            }
        });
    }
}
