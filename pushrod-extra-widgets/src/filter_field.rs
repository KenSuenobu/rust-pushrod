// FilterField Widget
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

//! # Filter field
//!
//! A search box that hides the rows of a list, table, or tree that do not match what is typed,
//! so no application has to wire a field to a view by hand.
//!
//! ```text
//!   ┌───────────────────────────┐
//!   │ 🔍 q4                   × │   FilterField::bind(tree)
//!   └───────────────────────────┘
//!   ┌───────────────────────────┐
//!   │ ▼ Documents               │   a match keeps its parents
//!   │   ▼ Reports               │
//!   │       q4.txt              │
//!   └───────────────────────────┘
//! ```
//!
//! A view shows what its model gives it, so the filtering happens in the model.  Wrap the model
//! the view is made from, and give the wrapper the field's [`Filter`]:
//!
//! | View | Wrap its data in | Matches |
//! |---|---|---|
//! | `ListView` | [`FilteredList`] | the text of a row |
//! | `TableView` | [`FilteredTable`] | the cells of a row; all columns, or those from [`FilterField::columns`] |
//! | `TreeView` | [`FilteredTree`] | the text of an item; a match keeps all its parents, and they open |
//!
//! `FilterField` is a [`Composite`] with one part, the `"field"`: a standard `TextField` with a
//! magnifier at its start, the clear button at its end, and the placeholder `Filter`.  It
//! finds the bound view in the window and tells it to read its model again whenever the text
//! changes.
//!
//! | Input | What happens |
//! |---|---|
//! | Type, paste, or click the clear button | the view shows the matching rows |
//! | Down | moves the focus into the view |
//!
//! Matching ignores case and looks for the text anywhere in the row; an empty field matches
//! everything.  [`FilterField::matcher`] replaces the rule.  When nothing matches, the view
//! shows one row with [`FilterField::no_match_text`] (`No matches`); it has no source row, so
//! [`FilteredList::source_index`] and [`FilteredTable::source_index`] return `None` for it.
//!
//! # Events
//!
//! | Event | When | Callback |
//! |---|---|---|
//! | [`FilterChanged`] | the text is edited, once the view has been filtered | [`FilterFieldCallbacks::on_filter_change`] |
//!
//! Changes made from code emit nothing.
//!
//! ```mermaid
//! flowchart LR
//!   T[typing] --> F[FilterField]
//!   F -- query --> S[Filter]
//!   S --> W[FilteredList / FilteredTable / FilteredTree]
//!   F -- read the model again --> V[bound view]
//!   V -- rows --> W
//!   F -- FilterChanged --> A[application callbacks]
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::filter_field::{FilterField, FilteredList};
//! use pushrod_widgets::list_view::{ListView, VecModel};
//!
//! let mut engine: Engine<()> = Engine::new(size(300, 240), 30);
//! // The list needs the field's filter, and the field needs the list's ID: make the field
//! // first, then bind it.
//! let field = FilterField::new().at(12, 12).size(240, 26);
//! let filter = field.filter();
//! let field = engine.add_widget(field);
//!
//! let model = FilteredList::new(VecModel::new(["Ada", "Grace", "Alan"]), filter);
//! let list = engine.add_widget(ListView::new(model).at(12, 48).size(240, 120));
//!
//! engine.widgets().get_as_mut::<FilterField>(field).unwrap().set_view(list);
//!
//! assert_eq!(engine.widgets().get_as::<FilterField>(field).unwrap().view(), Some(list));
//! ```

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::fmt;
use std::rc::Rc;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::input::Key;
use pushrod::paint::Painter;
use pushrod::properties::{Property, core_properties, expect_int, expect_text, set_core_property};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Widget, WidgetCore, WidgetId};
use pushrod_widgets::list_view::{ListModel, ListView, ModelChange};
use pushrod_widgets::table_view::{TableModel, TableView};
use pushrod_widgets::text_field::TextField;

use crate::tree_view::{TreeSource, TreeView};

/// The name of the text field part.
const FIELD_PART: &str = "field";

/// The placeholder the field shows while it is empty.
const PLACEHOLDER: &str = "Filter";

/// What the view shows when nothing matches.
const NO_MATCHES: &str = "No matches";

/// The size of a field made by [`FilterField::new`] before the application sizes it.
const DEFAULT_SIZE: Size = Size { w: 200, h: 26 };

/// The item a [`FilteredTree`] shows when nothing matches.
const NO_MATCH_ITEM: u64 = u64::MAX;

/// The most items a [`FilteredTree`] looks at when it searches, so a tree without an end (a
/// whole disk) cannot keep it busy for ever.
const SCAN_LIMIT: usize = 100_000;

/// How many frames the field waits for the view to read its model before it reports without
/// a count.
const MAX_WAIT: u8 = 3;

/// The names of the properties a form can set, besides the core's.
pub(crate) const PROPERTY_NAMES: [&str; 2] = ["view", "no_match_text"];

/// The events a filter field emits, for the widget registry.
pub(crate) const FILTER_FIELD_EVENTS: &[EventInfo] = &[EventInfo::new(
    "FilterChanged",
    "The text was edited and the bound view shows the matching rows.",
    EventKind::Custom,
    &[
        PayloadField::new("id", "WidgetId"),
        PayloadField::new("text", "String"),
        PayloadField::new("matches", "usize"),
    ],
)
.default_event()
.with_callback("on_filter_change")];

/// Payload of the custom event posted when the text of a [`FilterField`] was edited and its view
/// filtered.  Receive it with [`FilterFieldCallbacks::on_filter_change`], or with
/// `Engine::on_custom::<FilterChanged, _>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterChanged {
    /// The [`FilterField`] whose text changed.
    pub id: WidgetId,
    /// The text now in the field.
    pub text: String,
    /// How many rows (for a tree, items) match.  The rows kept only because they hold a match
    /// are not counted.  `0` when no view wrapped in a [`FilteredList`], [`FilteredTable`], or
    /// [`FilteredTree`] answered.
    pub matches: usize,
}

/// Decides whether a row's text matches what is typed: called with the text typed, then the text
/// of the row.
type Matcher = Rc<dyn Fn(&str, &str) -> bool>;

/// The default rule: the row holds the text, ignoring case.
///
/// # Arguments
///
/// * `query` - What was typed.
/// * `text` - The text of the row.
///
/// # Returns
///
/// `true` if `text` holds `query`.
fn contains_ignoring_case(query: &str, text: &str) -> bool {
    text.to_lowercase().contains(&query.to_lowercase())
}

/// What the field and the wrappers share.
struct Shared {
    /// What was typed.
    query: String,
    /// The rule.
    matcher: Matcher,
    /// The columns that count, or `None` for all of them.
    columns: Option<Vec<usize>>,
    /// The text of the row shown when nothing matches.
    message: String,
    /// Counts each change of the query, the rule, or the columns.
    version: u64,
    /// The version a wrapper last filtered for.
    applied: u64,
    /// How many rows matched when it did.
    matches: usize,
    /// How many wrappers use it.
    attached: usize,
    /// The items a tree wrapper wants open: those that hold a match.
    expand: Vec<u64>,
}

/// What a [`FilterField`] has typed, and the rule for matching it.  The field gives it out with
/// [`FilterField::filter`]; hand it to a [`FilteredList`], [`FilteredTable`], or
/// [`FilteredTree`].  Clones share the same state.
#[derive(Clone)]
pub struct Filter {
    /// The shared state.
    shared: Rc<RefCell<Shared>>,
}

impl fmt::Debug for Filter {
    /// Writes the text typed; the rule is a closure and has nothing to show.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Filter")
            .field("query", &self.query())
            .finish_non_exhaustive()
    }
}

impl Default for Filter {
    /// Makes a filter that matches everything.
    ///
    /// # Returns
    ///
    /// The filter.
    fn default() -> Self {
        Self::new()
    }
}

/// A copy of the rule, to apply without holding the shared state.
struct Rule {
    /// What was typed.
    query: String,
    /// The rule.
    matcher: Matcher,
    /// The columns that count, or `None` for all.
    columns: Option<Vec<usize>>,
}

impl Rule {
    /// Returns whether everything matches, which is so while nothing is typed.
    ///
    /// # Returns
    ///
    /// `true` for an empty query.
    fn is_all(&self) -> bool {
        self.query.is_empty()
    }

    /// Applies the rule to one text.
    ///
    /// # Arguments
    ///
    /// * `text` - The text of a row or cell.
    ///
    /// # Returns
    ///
    /// `true` if it matches.
    fn accepts(&self, text: &str) -> bool {
        self.is_all() || (self.matcher)(&self.query, text)
    }

    /// Applies the rule to the cells of a row: it matches if one of the columns that count does.
    ///
    /// # Arguments
    ///
    /// * `count` - The number of columns.
    /// * `cell` - Returns the text of a column.
    ///
    /// # Returns
    ///
    /// `true` if the row matches.
    fn accepts_cells(&self, count: usize, cell: impl Fn(usize) -> String) -> bool {
        if self.is_all() {
            return true;
        }

        match &self.columns {
            Some(columns) => columns
                .iter()
                .filter(|&&column| column < count)
                .any(|&column| self.accepts(&cell(column))),
            None => (0..count).any(|column| self.accepts(&cell(column))),
        }
    }
}

impl Filter {
    /// Makes a filter that matches everything until the query is set.
    ///
    /// # Returns
    ///
    /// The filter.
    pub fn new() -> Self {
        Self {
            shared: Rc::new(RefCell::new(Shared {
                query: String::new(),
                matcher: Rc::new(contains_ignoring_case),
                columns: None,
                message: NO_MATCHES.to_string(),
                version: 0,
                applied: 0,
                matches: 0,
                attached: 0,
                expand: Vec::new(),
            })),
        }
    }

    /// Returns what has been typed.
    ///
    /// # Returns
    ///
    /// The text; empty when everything matches.
    pub fn query(&self) -> String {
        self.shared.borrow().query.clone()
    }

    /// Applies the rule to a text, as the wrappers do.  Use it to filter data a view does not
    /// show.
    ///
    /// # Arguments
    ///
    /// * `text` - The text to test.
    ///
    /// # Returns
    ///
    /// `true` if it matches, which every text does while the query is empty.
    pub fn accepts(&self, text: &str) -> bool {
        self.rule().accepts(text)
    }

    /// Copies the rule.
    ///
    /// # Returns
    ///
    /// The rule.
    fn rule(&self) -> Rule {
        let shared = self.shared.borrow();

        Rule {
            query: shared.query.clone(),
            matcher: shared.matcher.clone(),
            columns: shared.columns.clone(),
        }
    }

    /// Returns the version of the rule, which changes whenever the wrappers must filter again.
    ///
    /// # Returns
    ///
    /// The version.
    fn version(&self) -> u64 {
        self.shared.borrow().version
    }

    /// Returns the text of the row shown when nothing matches.
    ///
    /// # Returns
    ///
    /// The message.
    fn message(&self) -> String {
        self.shared.borrow().message.clone()
    }

    /// Sets what was typed.
    ///
    /// # Arguments
    ///
    /// * `query` - The text.
    ///
    /// # Returns
    ///
    /// `true` if it differs from the one before.
    fn set_query(&self, query: &str) -> bool {
        let mut shared = self.shared.borrow_mut();

        if shared.query == query {
            return false;
        }

        shared.query = query.to_string();
        shared.version += 1;
        true
    }

    /// Changes the rule or the columns and has the wrappers filter again.
    ///
    /// # Arguments
    ///
    /// * `change` - Changes the shared state.
    fn update(&self, change: impl FnOnce(&mut Shared)) {
        let mut shared = self.shared.borrow_mut();

        change(&mut shared);
        shared.version += 1;
    }

    /// Records that a wrapper filtered for a version.
    ///
    /// # Arguments
    ///
    /// * `version` - The version it filtered for.
    /// * `matches` - How many rows matched.
    /// * `expand` - The items to open, for a tree.
    fn applied(&self, version: u64, matches: usize, expand: Vec<u64>) {
        let mut shared = self.shared.borrow_mut();

        shared.applied = version;
        shared.matches = matches;
        shared.expand = expand;
    }

    /// Takes the items a tree wants open.
    ///
    /// # Returns
    ///
    /// The items, the deepest first.
    fn take_expand(&self) -> Vec<u64> {
        std::mem::take(&mut self.shared.borrow_mut().expand)
    }

    /// Notes that a wrapper uses the filter, or stopped.
    ///
    /// # Arguments
    ///
    /// * `added` - `true` for a new wrapper, `false` for one that was dropped.
    fn attach(&self, added: bool) {
        let mut shared = self.shared.borrow_mut();

        shared.attached = if added {
            shared.attached + 1
        } else {
            shared.attached.saturating_sub(1)
        };
    }
}

/// The rows of a list or table that match, kept in step with the filter.
struct RowIndex {
    /// The filter.
    filter: Filter,
    /// The version last filtered for; `None` before the first time.
    seen: Cell<Option<u64>>,
    /// The source row of each row shown.
    rows: RefCell<Vec<usize>>,
    /// `true` while every row is shown, so `rows` is not kept.
    all: Cell<bool>,
    /// `true` while the one row shown is the no-match message.
    message: Cell<bool>,
    /// `true` after the data changed behind the filter's back.
    dirty: Cell<bool>,
    /// `true` when the view has yet to be told to read everything again.
    reset: Cell<bool>,
}

impl RowIndex {
    /// Makes an index that uses a filter.
    ///
    /// # Arguments
    ///
    /// * `filter` - The filter.
    ///
    /// # Returns
    ///
    /// The index, with nothing filtered yet.
    fn new(filter: Filter) -> Self {
        filter.attach(true);

        Self {
            filter,
            seen: Cell::new(None),
            rows: RefCell::new(Vec::new()),
            all: Cell::new(true),
            message: Cell::new(false),
            dirty: Cell::new(true),
            reset: Cell::new(false),
        }
    }

    /// Filters again if the filter or the data changed since the last call.
    ///
    /// # Arguments
    ///
    /// * `total` - The number of rows in the data.
    /// * `accepts` - Tells whether the rule accepts a row of the data.
    fn ensure(&self, total: usize, accepts: impl Fn(&Rule, usize) -> bool) {
        let version = self.filter.version();

        if self.seen.get() == Some(version) && !self.dirty.get() {
            return;
        }

        let rule = self.filter.rule();
        let matches;

        if rule.is_all() {
            self.all.set(true);
            self.message.set(false);
            matches = total;
        } else {
            let rows: Vec<usize> = (0..total).filter(|&row| accepts(&rule, row)).collect();

            matches = rows.len();
            self.all.set(false);
            self.message.set(rows.is_empty());
            *self.rows.borrow_mut() = rows;
        }

        if self.seen.get().is_some() {
            self.reset.set(true);
        }

        self.seen.set(Some(version));
        self.dirty.set(false);
        self.filter.applied(version, matches, Vec::new());
    }

    /// Returns how many rows the view shows.
    ///
    /// # Arguments
    ///
    /// * `total` - The number of rows in the data.
    ///
    /// # Returns
    ///
    /// The count; one for the no-match message.
    fn len(&self, total: usize) -> usize {
        if self.all.get() {
            total
        } else if self.message.get() {
            1
        } else {
            self.rows.borrow().len()
        }
    }

    /// Returns the row of the data that a row of the view shows.
    ///
    /// # Arguments
    ///
    /// * `row` - The row in the view.
    /// * `total` - The number of rows in the data.
    ///
    /// # Returns
    ///
    /// The row, or `None` past the end and for the no-match message.
    fn source(&self, row: usize, total: usize) -> Option<usize> {
        if self.all.get() {
            (row < total).then_some(row)
        } else if self.message.get() {
            None
        } else {
            self.rows.borrow().get(row).copied()
        }
    }

    /// Turns the changes the data reported into the changes of the view.  While every row is
    /// shown they pass unchanged; otherwise the view reads everything again.
    ///
    /// # Arguments
    ///
    /// * `changes` - What the data reported.
    /// * `total` - The number of rows in the data, after the changes.
    /// * `accepts` - Tells whether the rule accepts a row of the data.
    ///
    /// # Returns
    ///
    /// The changes for the view.
    fn changes(
        &self,
        changes: Vec<ModelChange>,
        total: usize,
        accepts: impl Fn(&Rule, usize) -> bool,
    ) -> Vec<ModelChange> {
        let passes = self.all.get() && self.seen.get() == Some(self.filter.version());

        if !changes.is_empty() && !passes {
            self.dirty.set(true);
        }

        self.ensure(total, accepts);

        if self.reset.replace(false) {
            vec![ModelChange::Reset]
        } else {
            changes
        }
    }
}

impl Drop for RowIndex {
    /// Tells the filter one wrapper fewer uses it.
    fn drop(&mut self) {
        self.filter.attach(false);
    }
}

/// A [`ListModel`] that shows only the rows of another that match a [`Filter`].
///
/// ```rust
/// use pushrod_extra_widgets::filter_field::{Filter, FilteredList};
/// use pushrod_widgets::list_view::{ListModel, VecModel};
///
/// let list = FilteredList::new(VecModel::new(["Ada", "Grace"]), Filter::new());
///
/// assert_eq!(list.len(), 2);
/// ```
pub struct FilteredList<M: ListModel> {
    /// The rows being filtered.
    inner: M,
    /// Which of them show.
    index: RowIndex,
}

impl<M: ListModel> fmt::Debug for FilteredList<M> {
    /// Writes the filter; the wrapped data has nothing to show.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilteredList")
            .field("filter", &self.index.filter)
            .finish_non_exhaustive()
    }
}

impl<M: ListModel> FilteredList<M> {
    /// Wraps a model.
    ///
    /// # Arguments
    ///
    /// * `inner` - The model with all the rows.
    /// * `filter` - The filter, from [`FilterField::filter`].
    ///
    /// # Returns
    ///
    /// The model to give a `ListView`.
    pub fn new(inner: M, filter: Filter) -> Self {
        Self {
            inner,
            index: RowIndex::new(filter),
        }
    }

    /// Returns the model with all the rows.
    ///
    /// # Returns
    ///
    /// The model that was wrapped.
    pub fn inner(&self) -> &M {
        &self.inner
    }

    /// Returns the model with all the rows, for changing.  The view filters again afterwards.
    ///
    /// # Returns
    ///
    /// The model that was wrapped.
    pub fn inner_mut(&mut self) -> &mut M {
        self.index.dirty.set(true);
        &mut self.inner
    }

    /// Returns which row of the wrapped model a row of the view shows.
    ///
    /// # Arguments
    ///
    /// * `row` - The row in the view, as `ListView::selected_rows` gives it.
    ///
    /// # Returns
    ///
    /// The row, or `None` for the "No matches" row and past the end.
    pub fn source_index(&self, row: usize) -> Option<usize> {
        self.ensure();
        self.index.source(row, self.inner.len())
    }

    /// Filters again if needed.
    fn ensure(&self) {
        let rule = |rule: &Rule, row: usize| rule.accepts(&self.inner.item(row));

        self.index.ensure(self.inner.len(), rule);
    }
}

impl<M: ListModel> ListModel for FilteredList<M> {
    /// Returns the number of rows that match.
    ///
    /// # Returns
    ///
    /// The count; one while nothing matches, for the message.
    fn len(&self) -> usize {
        self.ensure();
        self.index.len(self.inner.len())
    }

    /// Returns the text of a row that matches.
    ///
    /// # Arguments
    ///
    /// * `index` - The row in the view.
    ///
    /// # Returns
    ///
    /// The text, or the no-match message for the row shown when nothing matches.
    fn item(&self, index: usize) -> String {
        self.ensure();

        match self.index.source(index, self.inner.len()) {
            Some(source) => self.inner.item(source),
            None if self.index.message.get() && index == 0 => self.index.filter.message(),
            None => String::new(),
        }
    }

    /// Hands over the changes, as a reset when the rows shown changed.
    ///
    /// # Returns
    ///
    /// The changes for the view.
    fn take_changes(&mut self) -> Vec<ModelChange> {
        let changes = self.inner.take_changes();
        let rule = |rule: &Rule, row: usize| rule.accepts(&self.inner.item(row));

        self.index.changes(changes, self.inner.len(), rule)
    }
}

/// A [`TableModel`] that shows only the rows of another that match a [`Filter`].  A row matches
/// when one of its cells does; [`FilterField::columns`] chooses which cells count.
///
/// ```rust
/// use pushrod_extra_widgets::filter_field::{Filter, FilteredTable};
/// use pushrod_widgets::table_view::{TableModel, VecTable};
///
/// let table = FilteredTable::new(VecTable::new([["Ada", "1"], ["Grace", "2"]]), 2, Filter::new());
///
/// assert_eq!(table.row_count(), 2);
/// ```
pub struct FilteredTable<M: TableModel> {
    /// The rows being filtered.
    inner: M,
    /// The number of columns.
    columns: usize,
    /// Which rows show.
    index: RowIndex,
}

impl<M: TableModel> fmt::Debug for FilteredTable<M> {
    /// Writes the filter; the wrapped data has nothing to show.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilteredTable")
            .field("filter", &self.index.filter)
            .finish_non_exhaustive()
    }
}

impl<M: TableModel> FilteredTable<M> {
    /// Wraps a model.
    ///
    /// # Arguments
    ///
    /// * `inner` - The model with all the rows.
    /// * `columns` - How many columns it has.
    /// * `filter` - The filter, from [`FilterField::filter`].
    ///
    /// # Returns
    ///
    /// The model to give a `TableView`.
    pub fn new(inner: M, columns: usize, filter: Filter) -> Self {
        Self {
            inner,
            columns,
            index: RowIndex::new(filter),
        }
    }

    /// Returns the model with all the rows.
    ///
    /// # Returns
    ///
    /// The model that was wrapped.
    pub fn inner(&self) -> &M {
        &self.inner
    }

    /// Returns the model with all the rows, for changing.  The view filters again afterwards.
    ///
    /// # Returns
    ///
    /// The model that was wrapped.
    pub fn inner_mut(&mut self) -> &mut M {
        self.index.dirty.set(true);
        &mut self.inner
    }

    /// Returns which row of the wrapped model a row of the view shows.
    ///
    /// # Arguments
    ///
    /// * `row` - The row in the view.
    ///
    /// # Returns
    ///
    /// The row, or `None` for the "No matches" row and past the end.
    pub fn source_index(&self, row: usize) -> Option<usize> {
        self.ensure();
        self.index.source(row, self.inner.row_count())
    }

    /// Filters again if needed.
    fn ensure(&self) {
        let rule = |rule: &Rule, row: usize| {
            rule.accepts_cells(self.columns, |column| self.inner.cell(row, column))
        };

        self.index.ensure(self.inner.row_count(), rule);
    }
}

impl<M: TableModel> TableModel for FilteredTable<M> {
    /// Returns the number of rows that match.
    ///
    /// # Returns
    ///
    /// The count; one while nothing matches, for the message.
    fn row_count(&self) -> usize {
        self.ensure();
        self.index.len(self.inner.row_count())
    }

    /// Returns the text of a cell of a row that matches.
    ///
    /// # Arguments
    ///
    /// * `row` - The row in the view.
    /// * `column` - The column.
    ///
    /// # Returns
    ///
    /// The text; the no-match message in the first column of the row shown when nothing matches.
    fn cell(&self, row: usize, column: usize) -> String {
        self.ensure();

        match self.index.source(row, self.inner.row_count()) {
            Some(source) => self.inner.cell(source, column),
            None if self.index.message.get() && row == 0 && column == 0 => {
                self.index.filter.message()
            }
            None => String::new(),
        }
    }

    /// Sorts the wrapped rows, and filters again.
    ///
    /// # Arguments
    ///
    /// * `column` - The column to sort by.
    /// * `ascending` - `true` for ascending order.
    fn sort(&mut self, column: usize, ascending: bool) {
        self.inner.sort(column, ascending);
        self.index.dirty.set(true);
    }

    /// Hands over the changes, as a reset when the rows shown changed.
    ///
    /// # Returns
    ///
    /// The changes for the view.
    fn take_changes(&mut self) -> Vec<ModelChange> {
        let changes = self.inner.take_changes();
        let rule = |rule: &Rule, row: usize| {
            rule.accepts_cells(self.columns, |column| self.inner.cell(row, column))
        };

        self.index.changes(changes, self.inner.row_count(), rule)
    }
}

/// What a [`FilteredTree`] worked out.
#[derive(Default)]
struct TreeIndex {
    /// The version last filtered for; `None` before the first time.
    seen: Option<u64>,
    /// The items that show: the matches, and everything above them.
    kept: HashSet<u64>,
    /// `true` while every item shows.
    all: bool,
    /// `true` while the one item shown is the no-match message.
    message: bool,
}

/// One item the search of a tree is inside.
struct Visit {
    /// The item, or `None` for the top level.
    item: Option<u64>,
    /// Its children.
    children: Vec<u64>,
    /// The next child to visit.
    next: usize,
    /// Whether it matches.
    own: bool,
    /// Whether something below it matches.
    below: bool,
}

/// A [`TreeSource`] that shows only the items of another that match a [`Filter`], and the items
/// above them.  Finding the matches looks at up to 100 000 items, once for each change of the
/// text.
///
/// ```rust
/// use pushrod_extra_widgets::filter_field::{Filter, FilteredTree};
/// use pushrod_extra_widgets::tree_view::{TreeSource, VecTree};
///
/// let tree = FilteredTree::new(VecTree::outline("Documents\n\tq4.txt"), 1, Filter::new());
///
/// assert_eq!(tree.children(None), [0]);
/// ```
pub struct FilteredTree<S: TreeSource> {
    /// The items being filtered.
    inner: S,
    /// The number of columns.
    columns: usize,
    /// The filter.
    filter: Filter,
    /// What is shown.
    index: RefCell<TreeIndex>,
    /// `true` after the data changed behind the filter's back.
    dirty: Cell<bool>,
}

impl<S: TreeSource> fmt::Debug for FilteredTree<S> {
    /// Writes the filter; the wrapped data has nothing to show.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilteredTree")
            .field("filter", &self.filter)
            .finish_non_exhaustive()
    }
}

impl<S: TreeSource> FilteredTree<S> {
    /// Wraps a source.
    ///
    /// # Arguments
    ///
    /// * `inner` - The source with all the items.
    /// * `columns` - How many columns the view has; `1` for a view without columns.
    /// * `filter` - The filter, from [`FilterField::filter`].
    ///
    /// # Returns
    ///
    /// The source to give a `TreeView`.
    pub fn new(inner: S, columns: usize, filter: Filter) -> Self {
        filter.attach(true);

        Self {
            inner,
            columns: columns.max(1),
            filter,
            index: RefCell::new(TreeIndex::default()),
            dirty: Cell::new(true),
        }
    }

    /// Returns the source with all the items.
    ///
    /// # Returns
    ///
    /// The source that was wrapped.
    pub fn inner(&self) -> &S {
        &self.inner
    }

    /// Returns the source with all the items, for changing.  Call `TreeView::refresh` afterwards.
    ///
    /// # Returns
    ///
    /// The source that was wrapped.
    pub fn inner_mut(&mut self) -> &mut S {
        self.dirty.set(true);
        &mut self.inner
    }

    /// Finds the items that show, if the filter or the data changed since the last time.
    fn ensure(&self) {
        let version = self.filter.version();

        if self.index.borrow().seen == Some(version) && !self.dirty.get() {
            return;
        }

        let rule = self.filter.rule();
        let mut index = TreeIndex {
            seen: Some(version),
            all: rule.is_all(),
            ..TreeIndex::default()
        };
        let mut matches = 0;
        let mut expand = Vec::new();

        if !index.all {
            (matches, expand) = self.search(&rule, &mut index.kept);
            index.message = index.kept.is_empty();
        }

        self.dirty.set(false);
        *self.index.borrow_mut() = index;
        self.filter.applied(version, matches, expand);
    }

    /// Walks the tree, collecting the items that match and the items above them.
    ///
    /// # Arguments
    ///
    /// * `rule` - The rule.
    /// * `kept` - Receives the items to show.
    ///
    /// # Returns
    ///
    /// How many items match, and the items that hold a match, the deepest first.
    fn search(&self, rule: &Rule, kept: &mut HashSet<u64>) -> (usize, Vec<u64>) {
        let mut seen = HashSet::new();
        let mut matches = 0;
        let mut expand = Vec::new();
        let mut stack = vec![Visit {
            item: None,
            children: self.inner.children(None),
            next: 0,
            own: false,
            below: false,
        }];

        while let Some(top) = stack.last_mut() {
            if let Some(&item) = top.children.get(top.next) {
                top.next += 1;

                if seen.len() >= SCAN_LIMIT || !seen.insert(item) {
                    continue;
                }

                let own = rule.accepts_cells(self.columns, |column| self.inner.text(item, column));

                matches += usize::from(own);
                stack.push(Visit {
                    item: Some(item),
                    children: self.inner.children(Some(item)),
                    next: 0,
                    own,
                    below: false,
                });
                continue;
            }

            let Some(done) = stack.pop() else {
                break;
            };
            let keep = done.own || done.below;

            if let Some(item) = done.item {
                if keep {
                    kept.insert(item);
                }

                if done.below {
                    expand.push(item);
                }
            }

            if let Some(parent) = stack.last_mut() {
                parent.below |= keep;
            }
        }

        (matches, expand)
    }
}

impl<S: TreeSource> TreeSource for FilteredTree<S> {
    /// Returns the children of an item that show.
    ///
    /// # Arguments
    ///
    /// * `parent` - The item, or `None` for the top level.
    ///
    /// # Returns
    ///
    /// The children that match or hold a match; the no-match item alone at the top level when
    /// nothing does.
    fn children(&self, parent: Option<u64>) -> Vec<u64> {
        self.ensure();

        let index = self.index.borrow();

        if index.all {
            return self.inner.children(parent);
        }

        match parent {
            Some(NO_MATCH_ITEM) => Vec::new(),
            None if index.message => vec![NO_MATCH_ITEM],
            _ => self
                .inner
                .children(parent)
                .into_iter()
                .filter(|item| index.kept.contains(item))
                .collect(),
        }
    }

    /// Returns whether an item has children that show.
    ///
    /// # Arguments
    ///
    /// * `item` - The item.
    ///
    /// # Returns
    ///
    /// `true` if it has.
    fn has_children(&self, item: u64) -> bool {
        item != NO_MATCH_ITEM && !self.children(Some(item)).is_empty()
    }

    /// Returns the text of a cell.
    ///
    /// # Arguments
    ///
    /// * `item` - The item.
    /// * `column` - The column.
    ///
    /// # Returns
    ///
    /// The text; the no-match message for the item shown when nothing matches.
    fn text(&self, item: u64, column: usize) -> String {
        if item == NO_MATCH_ITEM {
            return if column == 0 {
                self.filter.message()
            } else {
                String::new()
            };
        }

        self.inner.text(item, column)
    }

    /// Asks the wrapped source whether a drop is allowed.
    ///
    /// # Arguments
    ///
    /// * `item` - The item dragged.
    /// * `parent` - Where it would go.
    ///
    /// # Returns
    ///
    /// The source's answer.
    fn can_move(&self, item: u64, parent: Option<u64>) -> bool {
        item != NO_MATCH_ITEM && self.inner.can_move(item, parent)
    }

    /// Moves an item in the wrapped source, and filters again.
    ///
    /// # Arguments
    ///
    /// * `item` - The item to move.
    /// * `parent` - Its new parent.
    /// * `index` - Its place among the parent's children, counting only those that show.
    ///
    /// # Returns
    ///
    /// `true` if it moved.
    fn move_item(&mut self, item: u64, parent: Option<u64>, index: usize) -> bool {
        let moved = item != NO_MATCH_ITEM && self.inner.move_item(item, parent, index);

        self.dirty.set(moved || self.dirty.get());
        moved
    }

    /// Sorts the wrapped source, and filters again.
    ///
    /// # Arguments
    ///
    /// * `column` - The column.
    /// * `ascending` - `true` for ascending order.
    fn sort(&mut self, column: usize, ascending: bool) {
        self.inner.sort(column, ascending);
        self.dirty.set(true);
    }
}

impl<S: TreeSource> Drop for FilteredTree<S> {
    /// Tells the filter one wrapper fewer uses it.
    fn drop(&mut self) {
        self.filter.attach(false);
    }
}

/// A model with nothing in it: asking a view for its model as one of these marks it changed
/// without needing to know the real type.
struct Untouched;

impl ListModel for Untouched {
    /// Has no rows.
    ///
    /// # Returns
    ///
    /// `0`.
    fn len(&self) -> usize {
        0
    }

    /// Has no text.
    ///
    /// # Arguments
    ///
    /// * `_index` - Not used.
    ///
    /// # Returns
    ///
    /// An empty string.
    fn item(&self, _index: usize) -> String {
        String::new()
    }
}

impl TableModel for Untouched {
    /// Has no rows.
    ///
    /// # Returns
    ///
    /// `0`.
    fn row_count(&self) -> usize {
        0
    }

    /// Has no text.
    ///
    /// # Arguments
    ///
    /// * `_row` - Not used.
    /// * `_column` - Not used.
    ///
    /// # Returns
    ///
    /// An empty string.
    fn cell(&self, _row: usize, _column: usize) -> String {
        String::new()
    }
}

/// A search box bound to a list, table, or tree.  See the [module documentation](self).
pub struct FilterField {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The parts: only `"field"`.
    parts: PartList,
    /// The view it filters.
    view: Option<WidgetId>,
    /// What it shares with the wrappers.
    filter: Filter,
    /// What the field shows while empty.
    placeholder: String,
    /// `true` when the text changed and the view has not been told.
    pending: bool,
    /// `true` while it waits for the view to read its model.
    waiting: bool,
    /// How many frames it has waited.
    waited: u8,
}

impl fmt::Debug for FilterField {
    /// Writes the view and the text; the rule is a closure and has nothing to show.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilterField")
            .field("core", &self.core)
            .field("view", &self.view)
            .field("filter", &self.filter)
            .finish_non_exhaustive()
    }
}

impl Default for FilterField {
    /// Makes a field that is not bound yet.
    ///
    /// # Returns
    ///
    /// The field.
    fn default() -> Self {
        Self::new()
    }
}

impl FilterField {
    /// Makes a field that is not bound to a view yet; call [`FilterField::set_view`] once the
    /// view has an ID.
    ///
    /// # Returns
    ///
    /// The new `FilterField`.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), DEFAULT_SIZE);

        core.set_event_mask(EventMask::KEYBOARD);

        Self {
            core,
            parts: PartList::new(),
            view: None,
            filter: Filter::new(),
            placeholder: PLACEHOLDER.to_string(),
            pending: false,
            waiting: false,
            waited: 0,
        }
    }

    /// Makes a field bound to a view: a `ListView`, `TableView`, or `TreeView` whose data is
    /// wrapped in [`FilteredList`], [`FilteredTable`], or [`FilteredTree`] with
    /// [`FilterField::filter`].
    ///
    /// # Arguments
    ///
    /// * `view` - The view's ID.
    ///
    /// # Returns
    ///
    /// The new `FilterField`.
    pub fn bind(view: WidgetId) -> Self {
        let mut field = Self::new();

        field.view = Some(view);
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
    /// The field, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height; at least 26 pixels high, as for any `TextField`.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets what the field shows while empty; `Filter` by default.  Set it before the field is
    /// added to a window.
    ///
    /// # Arguments
    ///
    /// * `text` - The placeholder.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// Limits a table's or tree's matching to some columns; without it every column counts.
    ///
    /// # Arguments
    ///
    /// * `columns` - The columns, numbered from 0.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn columns(self, columns: impl IntoIterator<Item = usize>) -> Self {
        let columns: Vec<usize> = columns.into_iter().collect();

        self.filter.update(|shared| shared.columns = Some(columns));
        self
    }

    /// Replaces the rule that decides whether a row matches.  The closure gets what was typed and
    /// the text of the row or cell, and is not called while nothing is typed.
    ///
    /// # Arguments
    ///
    /// * `matcher` - Returns `true` for a match.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn matcher(self, matcher: impl Fn(&str, &str) -> bool + 'static) -> Self {
        self.filter
            .update(|shared| shared.matcher = Rc::new(matcher));
        self
    }

    /// Sets the text of the row the view shows when nothing matches; `No matches` by default.
    ///
    /// # Arguments
    ///
    /// * `text` - The message.
    ///
    /// # Returns
    ///
    /// The field, for chaining.
    #[must_use]
    pub fn no_match_text(self, text: impl Into<String>) -> Self {
        let text = text.into();

        self.filter.update(|shared| shared.message = text);
        self
    }

    /// Returns the filter to give to the wrappers of the view's data.
    ///
    /// # Returns
    ///
    /// A handle to the field's filter.
    pub fn filter(&self) -> Filter {
        self.filter.clone()
    }

    /// Returns the view the field filters.
    ///
    /// # Returns
    ///
    /// The view's ID, or `None` while unbound.
    pub fn view(&self) -> Option<WidgetId> {
        self.view
    }

    /// Binds the field to a view, or to none.
    ///
    /// # Arguments
    ///
    /// * `view` - The view's ID.
    pub fn set_view(&mut self, view: impl Into<Option<WidgetId>>) {
        self.view = view.into();
    }

    /// Returns the text field part.
    ///
    /// # Returns
    ///
    /// The part's ID, once the field is in a window.
    pub fn field(&self) -> Option<WidgetId> {
        self.parts.get(FIELD_PART)
    }

    /// Tells the bound view to read its model again, and for a tree opens the items that hold a
    /// match.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    fn touch_view(&self, cache: &mut WidgetCache) {
        let Some(view) = self.view else {
            return;
        };

        if let Some(list) = cache.get_as_mut::<ListView>(view) {
            let _ = list.model_mut::<Untouched>();
        } else if let Some(table) = cache.get_as_mut::<TableView>(view) {
            let _ = table.model_mut::<Untouched>();
        } else if let Some(tree) = cache.get_as_mut::<TreeView>(view) {
            tree.refresh();
            // Expanding an item loads the tree again, which filters it; no item has this ID.
            tree.expand(NO_MATCH_ITEM);

            for item in self.filter.take_expand() {
                tree.expand(item);
            }
        }
    }
}

impl Widget for FilterField {
    /// Returns the field's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the field's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws nothing: the text field part draws everything.
    ///
    /// # Arguments
    ///
    /// * `_p` - Not used.
    fn paint(&self, _p: &mut dyn Painter) {}

    /// Describes the field to a screen reader.
    ///
    /// # Returns
    ///
    /// A group; the text field inside it is the search box.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group)
    }

    /// Gives the cache the field as a composite, so it builds and arranges the text field.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Gives the cache the field as a composite, for changing.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }

    /// Moves the focus into the view on Down.  The key bubbles up from the text field.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Moves the focus.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for Down in a bound field, [`Propagation::Continue`] otherwise.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if let Event::KeyPressed { key: Key::Down, .. } = event
            && let Some(view) = self.view
        {
            ctx.request_focus(view);
            return Propagation::Stop;
        }

        Propagation::Continue
    }

    /// Lists the core properties, `view` (`-1` while unbound), and `no_match_text`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::int("view", self.view.map_or(-1, i64::from)));
        list.push(Property::text("no_match_text", self.filter.message()));
        list
    }

    /// Sets a property by name.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value; a negative `view` unbinds.
    ///
    /// # Returns
    ///
    /// `true` if the value changed.
    ///
    /// # Errors
    ///
    /// [`Error::Property`](pushrod::error::Error::Property) for an unknown or read-only
    /// property, or a value it cannot have.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "view" => {
                let view = WidgetId::try_from(expect_int(name, value)?).ok();
                let changed = self.view != view;

                self.view = view;
                Ok(changed)
            }
            "no_match_text" => {
                let text = expect_text(name, value)?.to_string();
                let changed = self.filter.message() != text;

                if changed {
                    self.filter.update(|shared| shared.message = text);
                }

                Ok(changed)
            }
            _ => set_core_property(self, name, value),
        }
    }
}

impl Composite for FilterField {
    /// Adds the `"field"` part: the search preset of `TextField`, with the placeholder.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        parts.add_boxed(
            FIELD_PART,
            Box::new(TextField::search().placeholder(self.placeholder.clone())),
        );
    }

    /// Returns the parts.
    ///
    /// # Returns
    ///
    /// The part list: only `"field"`.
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

    /// Notes that the text changed; [`Composite::sync_parts`] filters the view.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Not used.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if matches!(event, Event::TextChanged { .. }) && self.field() == Some(part) {
            self.pending = true;
            self.request_arrange_parts();
        }
    }

    /// Hands the new text to the filter, tells the view to read its model, and, once it has,
    /// posts [`FilterChanged`].
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `ctx` - Posts [`FilterChanged`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        if self.pending {
            self.pending = false;

            let text = self
                .field()
                .and_then(|field| cache.get_as::<TextField>(field))
                .map(TextField::text)
                .unwrap_or_default();

            if self.filter.set_query(&text) {
                self.touch_view(cache);
                self.waiting = true;
                self.waited = 0;
            }
        }

        if !self.waiting {
            return;
        }

        let (done, matches) = {
            let shared = self.filter.shared.borrow();

            (
                shared.applied >= shared.version || shared.attached == 0,
                shared.matches,
            )
        };

        if !done && self.waited < MAX_WAIT {
            self.waited += 1;
            self.request_arrange_parts();
            return;
        }

        self.waiting = false;
        ctx.post(
            EventTarget::ApplicationOnly,
            FilterChanged {
                id: self.get_id(),
                text: self.filter.query(),
                matches: if done { matches } else { 0 },
            },
        );
    }

    /// Places the text field over the whole widget.
    ///
    /// # Returns
    ///
    /// The text field and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let bounds = self.get_size();

        self.field()
            .map(|field| (field, Rect::new(0, 0, bounds.w, bounds.h)))
            .into_iter()
            .collect()
    }
}

/// Callbacks for [`FilterField`]s, added to the [`Engine`].
pub trait FilterFieldCallbacks<S> {
    /// Registers a callback that runs each time the text of a field is edited and its view has
    /// been filtered.
    ///
    /// # Arguments
    ///
    /// * `id` - The [`FilterField`].
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the change.
    fn on_filter_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &FilterChanged) + 'static;
}

impl<S: 'static> FilterFieldCallbacks<S> for Engine<S> {
    /// See [`FilterFieldCallbacks::on_filter_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The field.
    /// * `callback` - The callback.
    fn on_filter_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &FilterChanged) + 'static,
    {
        self.on_custom::<FilterChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, changed);
            }
        });
    }
}
