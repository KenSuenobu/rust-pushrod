// ShortcutsEditor Widget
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

//! # Keyboard shortcuts editor
//!
//! A filterable table of the application's actions and their shortcuts, where the user picks
//! an action and records a new key combination for it.
//!
//! ```text
//!   ┌──────────────────────────────────────────────────────┐
//!   │ [save                     ]                          │
//!   │ ┌──────────────────────────────────────────────────┐ │
//!   │ │ Category    Action            Shortcut           │ │
//!   │ │ File        Save              Ctrl+S             │ │
//!   │ │ File        Save As…          Ctrl+Shift+S       │ │
//!   │ │▓File▓▓▓▓▓▓▓▓Save All▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓│ │
//!   │ └──────────────────────────────────────────────────┘ │
//!   │ Shortcut for Save All:  [Ctrl+Shift+S  ] [Reassign]  │
//!   │                          Used by Save As…            │
//!   │ [Reset] [Reset All]                                  │
//!   └──────────────────────────────────────────────────────┘
//! ```
//!
//! [`ShortcutsEditor::new`] reads the actions (`engine.actions()`): one row per action, with the
//! category set by [`ShortcutsEditor::category`], the action's label, and its shortcut.  The
//! shortcuts the actions have then are the defaults that Reset puts back, unless
//! [`ShortcutsEditor::default_shortcut`] gives others (for an application that saved the
//! user's own shortcuts and put them on the actions at start-up).
//!
//! The editor keeps its own copy of the shortcuts.  Each change posts [`ShortcutsChanged`];
//! [`ShortcutsEditorCallbacks::on_shortcuts_change`] writes the editor's shortcuts to the actions
//! before it calls back, and [`ShortcutsEditor::apply`] does the same from any callback.  Read
//! [`ShortcutsEditor::shortcuts`] to save them.
//!
//! `ShortcutsEditor` is a [`Composite`].  Its parts, which an application can retrieve and
//! restyle:
//!
//! | Part | Widget | What it is |
//! |---|---|---|
//! | `"filter"` | [`FilterField`] | keeps the rows whose action or shortcut contains the text |
//! | `"table"` | `TableView` | Category, Action, and Shortcut; one row per action |
//! | `"shortcut_label"` | `Text` | `Shortcut for Save All:`, or `Shortcut:` with no row selected |
//! | `"shortcut"` | [`ShortcutField`] | records the selected action's new combination |
//! | `"reassign"` | `Button` | takes the combination from the action that has it |
//! | `"reset"`, `"reset_all"` | `Button` | Reset and Reset All |
//!
//! | Input | What happens |
//! |---|---|
//! | Type in the filter | the table keeps the rows whose action or shortcut contains the text, ignoring case: `save`, or `ctrl+shift` |
//! | Click a row, or move to it with the arrow keys | the shortcut field shows the action's combination |
//! | Return or a double click on a row | moves the focus to the shortcut field, which starts recording |
//! | Record a combination nobody uses | the action takes it |
//! | Record a combination another action uses | the field shows it with `Used by` and that action; Reassign becomes available |
//! | Reassign | the selected action takes the combination, and the other action is left without one |
//! | Backspace in the shortcut field | the action is left without a shortcut |
//! | Reset | puts back the selected action's default; an action that has that combination since is left without one |
//! | Reset All | puts back every default |
//!
//! Reassign is enabled only while there is a conflict to settle, Reset only while the selected
//! action's shortcut is not its default, and Reset All only while any shortcut is not.
//!
//! # Events
//!
//! | Event | When | Callback |
//! |---|---|---|
//! | [`ShortcutsChanged`] | the user recorded, cleared, reassigned, or reset a shortcut | [`ShortcutsEditorCallbacks::on_shortcuts_change`] |
//!
//! Changes made from code emit nothing.
//!
//! ```mermaid
//! flowchart LR
//!   A[Actions] -- ShortcutsEditor::new --> E[ShortcutsEditor]
//!   F[filter] --> T[table]
//!   T -- selected action --> S[shortcut field]
//!   S -- combination, or Used by --> E
//!   R[Reassign / Reset / Reset All] --> E
//!   E -- ShortcutsChanged --> C[on_shortcuts_change]
//!   C -- set_action_shortcut --> A
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::action::{Action, Shortcut};
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod::input::{Key, Modifiers};
//! use pushrod_extra_widgets::shortcuts_editor::{ShortcutsEditor, ShortcutsEditorCallbacks};
//!
//! let mut engine: Engine<()> = Engine::new(size(480, 260), 30);
//! let save = engine.add_action(
//!     Action::new("Save").shortcut(Shortcut::new(Key::Char('s'), Modifiers::CTRL)),
//! );
//! let editor = engine.add_widget(
//!     ShortcutsEditor::new(engine.actions()).category(save, "File").at(10, 10),
//! );
//!
//! // The actions take the new shortcuts before the callback runs.
//! engine.on_shortcuts_change(editor, |_, _, _| println!("Shortcuts changed"));
//!
//! let editor = engine.widgets().get_as::<ShortcutsEditor>(editor).unwrap();
//!
//! assert_eq!(
//!     editor.shortcuts(),
//!     vec![(save, Some(Shortcut::new(Key::Char('s'), Modifiers::CTRL)))]
//! );
//! ```

use std::fmt;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::action::{ActionId, Actions, Shortcut};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::geometry::{Rect, point, size};
use pushrod::paint::{self, Painter};
use pushrod::properties::{Property, core_properties, set_core_property};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Widget, WidgetCore, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::menu::shortcut_label;
use pushrod_widgets::table_view::{TableColumn, TableModel, TableView, VecTable};
use pushrod_widgets::text::Text;

use crate::filter_field::{FilterField, FilteredTable};
use crate::shortcut_field::ShortcutField;

/// The names of the parts.
const FILTER: &str = "filter";
const TABLE: &str = "table";
const SHORTCUT_LABEL: &str = "shortcut_label";
const SHORTCUT: &str = "shortcut";
const REASSIGN: &str = "reassign";
const RESET: &str = "reset";
const RESET_ALL: &str = "reset_all";

/// The panel's background, as in the mockup.
const PANEL: Color = Color::RGB(236, 236, 236);

/// The size of an editor made by [`ShortcutsEditor::new`]: the mockup's panel.
const DEFAULT_WIDTH: u32 = 434;
const DEFAULT_HEIGHT: u32 = 230;

/// The space around the parts.
const MARGIN: i32 = 12;

/// Where the table starts, under the filter.
const TABLE_TOP: i32 = 42;

/// The room under the table: the shortcut row, its conflict line, and Reset and Reset All.
const BELOW_TABLE: u32 = 100;

/// The height of the table's header and of each row.
const ROW: u32 = 22;

/// The most rows the table can show at once, so a taller editor still fills its table.
const MAX_ROWS: usize = 32;

/// The widths of the Category and Action columns; Shortcut takes the rest.
const CATEGORY_WIDTH: u32 = 110;
const ACTION_WIDTH: u32 = 160;
const SHORTCUT_WIDTH: u32 = 140;

/// The number of columns.
const COLUMNS: usize = 3;

/// The column that holds the shortcut.
const SHORTCUT_COLUMN: usize = 2;

/// The widths of the label before the shortcut field and of the buttons.
const LABEL_WIDTH: u32 = 150;
const REASSIGN_WIDTH: u32 = 96;
const RESET_WIDTH: u32 = 80;
const RESET_ALL_WIDTH: u32 = 90;

/// The height of the filter field and the buttons.
const CONTROL_HEIGHT: u32 = 24;

/// The height of the shortcut field: its box, the ring around it, and the conflict line.
const FIELD_HEIGHT: u32 = 48;

/// The events a shortcuts editor emits, for the widget registry.
pub(crate) const SHORTCUTS_EDITOR_EVENTS: &[EventInfo] = &[EventInfo::new(
    "ShortcutsChanged",
    "The user recorded, cleared, reassigned, or reset a shortcut.",
    EventKind::Custom,
    &[PayloadField::new("id", "WidgetId")],
)
.default_event()
.with_callback("on_shortcuts_change")];

/// Payload of the custom event posted when the user changes a [`ShortcutsEditor`]'s shortcuts:
/// records, clears, reassigns, or resets one, or resets them all.  Receive it with
/// [`ShortcutsEditorCallbacks::on_shortcuts_change`], or with
/// `Engine::on_custom::<ShortcutsChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortcutsChanged {
    /// The [`ShortcutsEditor`].
    pub id: WidgetId,
}

/// One action's row.
#[derive(Debug, Clone, PartialEq)]
struct Entry {
    /// The action.
    action: ActionId,
    /// The category column.
    category: String,
    /// The action's label, without its mnemonic marker.
    label: String,
    /// The shortcut the user gave it, or the one it had.
    shortcut: Option<Shortcut>,
    /// The shortcut Reset puts back.
    default: Option<Shortcut>,
}

impl Entry {
    /// Returns the row the table shows for the entry.
    ///
    /// # Returns
    ///
    /// The category, the label, and the shortcut written such as `Ctrl+S`.
    fn cells(&self) -> [String; COLUMNS] {
        [
            self.category.clone(),
            self.label.clone(),
            shortcut_text(self.shortcut),
        ]
    }
}

/// Writes a shortcut for the table.
///
/// # Arguments
///
/// * `shortcut` - The shortcut, if any.
///
/// # Returns
///
/// The shortcut such as `Ctrl+Shift+S`, or nothing.
fn shortcut_text(shortcut: Option<Shortcut>) -> String {
    shortcut.as_ref().map(shortcut_label).unwrap_or_default()
}

/// What a button asked for; it is done in [`Composite::sync_parts`], which can reach the parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    /// Give the selected action the combination another action has.
    Reassign,
    /// Put back the selected action's default.
    Reset,
    /// Put back every default.
    ResetAll,
}

/// What the table shows: every action's row, through the filter field's filter.
type Rows = FilteredTable<VecTable>;

/// A table of actions and their shortcuts, with a filter and a shortcut field to change the
/// selected one.  See the [module documentation](self).
pub struct ShortcutsEditor {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The parts.
    parts: PartList,
    /// One entry per action, in the order of the actions.
    entries: Vec<Entry>,
    /// The selected entry.
    selected: Option<usize>,
    /// The combination the user recorded that another entry has, and that entry.
    conflict: Option<(Shortcut, usize)>,
    /// What to do on the next [`Composite::sync_parts`].
    pending: Option<Command>,
    /// `true` when the shortcut field's value changed.
    field_changed: bool,
    /// `true` when the table's rows must be made again from the entries.
    rows_stale: bool,
    /// `true` when the shortcut field must show the selected entry again.
    field_stale: bool,
}

impl fmt::Debug for ShortcutsEditor {
    /// Writes the entries and the selection.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ShortcutsEditor")
            .field("core", &self.core)
            .field("entries", &self.entries)
            .field("selected", &self.selected)
            .field("conflict", &self.conflict)
            .finish_non_exhaustive()
    }
}

impl ShortcutsEditor {
    /// Makes an editor, 434 by 230 pixels, that lists the actions with their shortcuts.  Their
    /// shortcuts now are the defaults Reset puts back.
    ///
    /// # Arguments
    ///
    /// * `actions` - The registered actions: `engine.actions()`, or `ui.actions()`.
    ///
    /// # Returns
    ///
    /// The new `ShortcutsEditor`.
    pub fn new(actions: &Actions) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(DEFAULT_WIDTH, DEFAULT_HEIGHT));

        // Key releases bubble up from the shortcut field, so a rejected combination is seen.
        core.set_event_mask(EventMask::KEYBOARD);

        let mut editor = Self {
            core,
            parts: PartList::new(),
            entries: Vec::new(),
            selected: None,
            conflict: None,
            pending: None,
            field_changed: false,
            rows_stale: false,
            field_stale: false,
        };

        editor.set_color(PANEL);
        editor.set_actions(actions);
        editor
    }

    /// Sets the category shown beside an action, such as `File` or `Edit`.
    ///
    /// # Arguments
    ///
    /// * `action` - The action.
    /// * `category` - The category.
    ///
    /// # Returns
    ///
    /// The editor, for chaining.
    #[must_use]
    pub fn category(mut self, action: ActionId, category: &str) -> Self {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.action == action) {
            entry.category = category.to_string();
            self.rows_stale = true;
        }

        self
    }

    /// Sets the shortcut Reset and Reset All put back for an action, in place of the one it had
    /// when the editor was made.  Use it when the actions already carry the user's own
    /// shortcuts, read back from where the application saved them.
    ///
    /// # Arguments
    ///
    /// * `action` - The action.
    /// * `shortcut` - Its default shortcut, or `None` for none.
    ///
    /// # Returns
    ///
    /// The editor, for chaining.
    #[must_use]
    pub fn default_shortcut(mut self, action: ActionId, shortcut: Option<Shortcut>) -> Self {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.action == action) {
            entry.default = shortcut;
        }

        self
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
    /// The editor, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.  The table takes what the filter, the shortcut row, and the
    /// buttons leave.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The editor, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Lists the actions again, forgetting the categories, the defaults, and any change not yet
    /// applied.  An editor loaded from a form file starts with no actions; give it them with
    /// this.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `actions` - The registered actions.  Their shortcuts now are the defaults.
    pub fn set_actions(&mut self, actions: &Actions) {
        self.entries = actions
            .iter()
            .map(|action| Entry {
                action: action.id,
                category: String::new(),
                label: paint::parse_mnemonic(&action.label).0,
                shortcut: action.shortcut,
                default: action.shortcut,
            })
            .collect();
        self.selected = None;
        self.conflict = None;
        self.rows_stale = true;
        self.field_stale = true;
        self.request_arrange_parts();
    }

    /// Returns every action's shortcut as the editor has it, to save or to apply.
    ///
    /// # Returns
    ///
    /// Each action and its shortcut (`None` for none), in the order of the actions.
    pub fn shortcuts(&self) -> Vec<(ActionId, Option<Shortcut>)> {
        self.entries
            .iter()
            .map(|e| (e.action, e.shortcut))
            .collect()
    }

    /// Gives the actions the shortcuts an editor has, from a callback.
    /// [`ShortcutsEditorCallbacks::on_shortcuts_change`] does this before it calls back; call
    /// it yourself when you receive [`ShortcutsChanged`] another way.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `id` - The editor.
    ///
    /// # Returns
    ///
    /// How many actions' shortcuts changed; `0` if `id` is no `ShortcutsEditor`.
    pub fn apply<S>(ui: &mut Ui<S>, id: WidgetId) -> usize {
        let Some(shortcuts) = ui
            .widgets()
            .get_as::<ShortcutsEditor>(id)
            .map(ShortcutsEditor::shortcuts)
        else {
            return 0;
        };

        shortcuts
            .into_iter()
            .filter(|&(action, shortcut)| ui.set_action_shortcut(action, shortcut))
            .count()
    }

    /// Asks for a command to be done before the next frame.
    ///
    /// # Arguments
    ///
    /// * `command` - What to do.
    fn ask(&mut self, command: Command) {
        self.pending = Some(command);
        self.request_arrange_parts();
    }

    /// Finds the entry other than `except` that has a combination.
    ///
    /// # Arguments
    ///
    /// * `combo` - The combination.
    /// * `except` - The entry to leave out.
    ///
    /// # Returns
    ///
    /// The entry's index, or `None` if no other entry has it.
    fn owner_of(&self, combo: Shortcut, except: usize) -> Option<usize> {
        self.entries
            .iter()
            .enumerate()
            .find(|&(index, entry)| index != except && entry.shortcut == Some(combo))
            .map(|(index, _)| index)
    }

    /// Gives an entry a shortcut, leaving any other entry that had it without one.
    ///
    /// # Arguments
    ///
    /// * `index` - The entry.
    /// * `shortcut` - Its new shortcut.
    ///
    /// # Returns
    ///
    /// The entries whose shortcut changed.
    fn take(&mut self, index: usize, shortcut: Option<Shortcut>) -> Vec<usize> {
        let mut changed = Vec::new();

        if let Some(other) = shortcut.and_then(|combo| self.owner_of(combo, index)) {
            self.entries[other].shortcut = None;
            changed.push(other);
        }

        if self.entries[index].shortcut != shortcut {
            self.entries[index].shortcut = shortcut;
            changed.push(index);
        }

        changed
    }

    /// Does the command a button asked for.
    ///
    /// # Arguments
    ///
    /// * `command` - What to do.
    ///
    /// # Returns
    ///
    /// The entries whose shortcut changed.
    fn run(&mut self, command: Command) -> Vec<usize> {
        match command {
            Command::Reassign => match (self.selected, self.conflict.take()) {
                (Some(index), Some((combo, _))) => self.take(index, Some(combo)),
                _ => Vec::new(),
            },
            Command::Reset => match self.selected {
                Some(index) => self.take(index, self.entries[index].default),
                None => Vec::new(),
            },
            Command::ResetAll => {
                self.conflict = None;

                self.entries
                    .iter_mut()
                    .enumerate()
                    .filter(|(_, entry)| entry.shortcut != entry.default)
                    .map(|(index, entry)| {
                        entry.shortcut = entry.default;
                        index
                    })
                    .collect()
            }
        }
    }

    /// Returns a part's ID.
    ///
    /// # Arguments
    ///
    /// * `name` - The part's name.
    ///
    /// # Returns
    ///
    /// The ID, or `None` if there is no such part.
    fn id_of(&self, name: &str) -> Option<WidgetId> {
        self.parts.get(name)
    }

    /// Reads which entry the table has selected.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    ///
    /// # Returns
    ///
    /// The entry, or `None` with no row (or the "No matches" row) selected.
    fn read_selection(&self, cache: &WidgetCache) -> Option<usize> {
        let table = self
            .id_of(TABLE)
            .and_then(|id| cache.get_as::<TableView>(id))?;
        let row = *table.selected_rows().first()?;

        table.model::<Rows>()?.source_index(row)
    }

    /// Brings the table's rows up to date with the entries, then selects the selected entry's
    /// row again, since the filter may have rebuilt the rows.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `changed` - The entries whose shortcut changed; ignored when every row is made again.
    fn update_rows(&mut self, cache: &mut WidgetCache, changed: &[usize]) {
        let rebuild = std::mem::take(&mut self.rows_stale);
        let Some(table) = self
            .id_of(TABLE)
            .and_then(|id| cache.get_as_mut::<TableView>(id))
        else {
            return;
        };
        let Some(model) = table.model_mut::<Rows>() else {
            return;
        };

        if rebuild {
            model
                .inner_mut()
                .reset(self.entries.iter().map(Entry::cells));
        } else if changed.is_empty() {
            return;
        } else {
            let rows = model.inner_mut();

            for &index in changed {
                rows.set(
                    index,
                    SHORTCUT_COLUMN,
                    shortcut_text(self.entries[index].shortcut),
                );
            }
        }

        let changes = model.take_changes();
        let row = self.selected.and_then(|selected| {
            (0..model.row_count()).find(|&row| model.source_index(row) == Some(selected))
        });

        for change in changes {
            table.apply_change(change);
        }

        match row {
            Some(row) => table.select(row),
            None => {
                table.clear_selection();
                self.selected = None;
            }
        }
    }

    /// Shows the selected entry in the label and the shortcut field, and tells the field which
    /// combinations the other entries have.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    fn show_selected(&self, cache: &mut WidgetCache) {
        let entry = self.selected.map(|index| &self.entries[index]);
        let text = entry.map_or_else(
            || "Shortcut:".to_string(),
            |entry| format!("Shortcut for {}:", entry.label),
        );

        if let Some(label) = self
            .id_of(SHORTCUT_LABEL)
            .and_then(|id| cache.get_as_mut::<Text>(id))
            && label.get_text() != text
        {
            label.set_text(text);
            label.set_invalidated(true);
        }

        let Some(field) = self
            .id_of(SHORTCUT)
            .and_then(|id| cache.get_as_mut::<ShortcutField>(id))
        else {
            return;
        };
        let others: Vec<(Shortcut, String)> = self
            .entries
            .iter()
            .enumerate()
            .filter(|&(index, _)| Some(index) != self.selected)
            .filter_map(|(_, e)| e.shortcut.map(|combo| (combo, e.label.clone())))
            .collect();

        field.set_value(entry.and_then(|entry| entry.shortcut));
        field.set_conflicts(move |combo| {
            others
                .iter()
                .find(|(other, _)| other == combo)
                .map(|(_, label)| label.clone())
        });
        field.set_enabled(entry.is_some() && self.is_enabled());
    }

    /// Notes the combination the shortcut field just rejected, while it has the focus; once
    /// the focus leaves it (to click Reassign), the conflict is kept.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    fn read_conflict(&mut self, cache: &WidgetCache) {
        let Some((field_id, index)) = self.id_of(SHORTCUT).zip(self.selected) else {
            return;
        };

        if cache.focused() != Some(field_id) {
            return;
        }

        let rejected = cache
            .get_as::<ShortcutField>(field_id)
            .and_then(ShortcutField::rejected);

        self.conflict =
            rejected.and_then(|combo| self.owner_of(combo, index).map(|other| (combo, other)));
    }

    /// Enables Reassign, Reset, and Reset All when they have something to do.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    fn enable_buttons(&self, cache: &mut WidgetCache) {
        let enabled = self.is_enabled();
        let changed = |entry: &Entry| entry.shortcut != entry.default;
        let states = [
            (REASSIGN, self.conflict.is_some()),
            (
                RESET,
                self.selected
                    .is_some_and(|index| changed(&self.entries[index])),
            ),
            (RESET_ALL, self.entries.iter().any(changed)),
        ];

        for (name, wanted) in states {
            if let Some(button) = self.id_of(name).and_then(|id| cache.get_mut(id))
                && button.is_enabled() != (wanted && enabled)
            {
                button.set_enabled(wanted && enabled);
                button.set_invalidated(true);
            }
        }
    }
}

impl Widget for ShortcutsEditor {
    /// Returns the editor's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the editor's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Fills the editor's background; the parts draw the rest.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, self.style().background.unwrap_or(self.get_color()));
    }

    /// Describes the editor to a screen reader.
    ///
    /// # Returns
    ///
    /// A group; the filter, the table, the field, and the buttons describe themselves.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group)
    }

    /// Gives the cache the editor as a composite, so it builds and arranges the parts.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Gives the cache the editor as a composite, for changing.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }

    /// Looks at the shortcut field again when a key is let go, since a combination it rejected
    /// emits nothing.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `_ctx` - Unused.
    ///
    /// # Returns
    ///
    /// [`Propagation::Continue`], always.
    fn handle_event(&mut self, event: &Event, _ctx: &mut EventCtx) -> Propagation {
        if matches!(event, Event::KeyReleased { .. }) {
            self.request_arrange_parts();
        }

        Propagation::Continue
    }

    /// Lists the core properties.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        core_properties(self)
    }

    /// Sets a core property by name.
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
    /// property, or a value it cannot have.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        set_core_property(self, name, value)
    }
}

/// Makes a push button part.
///
/// # Arguments
///
/// * `text` - The button's label.
///
/// # Returns
///
/// The button, disabled until it has something to do.
fn button(text: &str) -> Button {
    let mut button = Button::new(text).without_mnemonic();

    button.set_enabled(false);
    button
}

impl Composite for ShortcutsEditor {
    /// Adds the parts: the filter, the table through the filter's filter, the label and the
    /// shortcut field, and the three buttons.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        // The action or the shortcut, not the category.
        let filter = FilterField::new().columns([1, SHORTCUT_COLUMN]);
        let rows = FilteredTable::new(
            VecTable::new(self.entries.iter().map(Entry::cells)),
            COLUMNS,
            filter.filter(),
        );
        let table = TableView::new(rows)
            .column(TableColumn::new("Category", CATEGORY_WIDTH).sortable(false))
            .column(TableColumn::new("Action", ACTION_WIDTH).sortable(false))
            .column(TableColumn::new("Shortcut", SHORTCUT_WIDTH).sortable(false))
            .header_height(ROW)
            .row_height(ROW)
            .max_visible_rows(MAX_ROWS);
        let mut label = Text::new("Shortcut:");
        let mut field = ShortcutField::new();

        label.set_color(PANEL);
        field.set_color(PANEL);
        field.set_enabled(false);

        parts.add(FILTER, filter);
        parts.add(TABLE, table);
        parts.add(SHORTCUT_LABEL, label);
        parts.add(SHORTCUT, field);
        parts.add(REASSIGN, button("Reassign"));
        parts.add(RESET, button("Reset"));
        parts.add(RESET_ALL, button("Reset All"));
        // The rows were made from the entries just now.
        self.rows_stale = false;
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

    /// Notes what a part reported; [`Composite::sync_parts`] acts on it, since it can reach the
    /// other parts.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `ctx` - Moves the focus to the shortcut field when a row is activated.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        match (self.parts.name_of(part), event) {
            (Some(TABLE), Event::SelectionChanged { .. }) => self.request_arrange_parts(),
            (Some(TABLE), Event::Activated { .. }) => {
                if let Some(field) = self.id_of(SHORTCUT) {
                    ctx.request_focus(field);
                }
            }
            (Some(SHORTCUT), Event::ValueChanged { .. }) => {
                self.field_changed = true;
                self.request_arrange_parts();
            }
            (Some(REASSIGN), Event::Clicked { .. }) => self.ask(Command::Reassign),
            (Some(RESET), Event::Clicked { .. }) => self.ask(Command::Reset),
            (Some(RESET_ALL), Event::Clicked { .. }) => self.ask(Command::ResetAll),
            _ => {}
        }
    }

    /// Follows the table's selection, takes the combination the shortcut field recorded, notes a
    /// conflict, does the command asked for, updates the rows, and posts [`ShortcutsChanged`].
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `ctx` - Posts the event.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        // The filter field follows the table, whose ID is known only once it is built.
        let table = self.id_of(TABLE);

        if let Some(field) = self
            .id_of(FILTER)
            .and_then(|id| cache.get_as_mut::<FilterField>(id))
            && field.view() != table
        {
            field.set_view(table);
        }

        let mut changed = Vec::new();

        if self.rows_stale {
            self.update_rows(cache, &[]);
        }

        let selected = self.read_selection(cache);

        if selected != self.selected {
            self.selected = selected;
            self.conflict = None;
            self.field_changed = false;
            self.field_stale = true;
        }

        if std::mem::take(&mut self.field_changed)
            && let Some(index) = self.selected
        {
            let value = self
                .id_of(SHORTCUT)
                .and_then(|id| cache.get_as::<ShortcutField>(id))
                .and_then(ShortcutField::get_value);

            self.conflict = None;
            changed.extend(self.take(index, value));
        }

        self.read_conflict(cache);

        if let Some(command) = self.pending.take() {
            changed.extend(self.run(command));
        }

        if !changed.is_empty() {
            changed.sort_unstable();
            changed.dedup();
            self.update_rows(cache, &changed);
            self.field_stale = true;
            ctx.post(
                EventTarget::ApplicationOnly,
                ShortcutsChanged { id: self.get_id() },
            );
        }

        if std::mem::take(&mut self.field_stale) {
            self.show_selected(cache);
        }

        self.enable_buttons(cache);
    }

    /// Places the filter at the top, the table under it, and the shortcut row and the buttons
    /// along the bottom, as in the mockup.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let bounds = self.get_size();
        let inner = bounds.w.saturating_sub(2 * MARGIN as u32);
        let table_height = bounds.h.saturating_sub(TABLE_TOP as u32 + BELOW_TABLE);
        let shortcut_top = TABLE_TOP + table_height as i32 + 10;
        let buttons_top = shortcut_top + 56;
        let reassign_x = MARGIN + inner.saturating_sub(REASSIGN_WIDTH) as i32;
        let field_x = MARGIN + LABEL_WIDTH as i32 + 5;
        let field_width = (reassign_x - 6 - field_x).max(0) as u32;
        let places = [
            (FILTER, Rect::new(MARGIN, MARGIN, 220, CONTROL_HEIGHT)),
            (TABLE, Rect::new(MARGIN, TABLE_TOP, inner, table_height)),
            (
                SHORTCUT_LABEL,
                Rect::new(MARGIN, shortcut_top + 4, LABEL_WIDTH, 18),
            ),
            (
                SHORTCUT,
                Rect::new(field_x, shortcut_top - 1, field_width, FIELD_HEIGHT),
            ),
            (
                REASSIGN,
                Rect::new(reassign_x, shortcut_top, REASSIGN_WIDTH, CONTROL_HEIGHT),
            ),
            (
                RESET,
                Rect::new(MARGIN, buttons_top, RESET_WIDTH, CONTROL_HEIGHT + 2),
            ),
            (
                RESET_ALL,
                Rect::new(
                    MARGIN + RESET_WIDTH as i32 + 8,
                    buttons_top,
                    RESET_ALL_WIDTH,
                    CONTROL_HEIGHT + 2,
                ),
            ),
        ];

        places
            .into_iter()
            .filter_map(|(name, rect)| self.id_of(name).map(|id| (id, rect)))
            .collect()
    }

    /// Mirrors the parts in a right-to-left editor.
    ///
    /// # Returns
    ///
    /// `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }
}

/// Callbacks for [`ShortcutsEditor`]s, added to the [`Engine`].
pub trait ShortcutsEditorCallbacks<S> {
    /// Registers a callback that runs each time the user changes an editor's shortcuts.  The
    /// actions already have the new shortcuts when it runs (see [`ShortcutsEditor::apply`]),
    /// so the callback only has to save them, if the application keeps them.
    ///
    /// # Arguments
    ///
    /// * `id` - The [`ShortcutsEditor`].
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the change.
    fn on_shortcuts_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &ShortcutsChanged) + 'static;
}

impl<S: 'static> ShortcutsEditorCallbacks<S> for Engine<S> {
    /// See [`ShortcutsEditorCallbacks::on_shortcuts_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The editor.
    /// * `callback` - The callback.
    fn on_shortcuts_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &ShortcutsChanged) + 'static,
    {
        self.on_custom::<ShortcutsChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                ShortcutsEditor::apply(ui, id);
                callback(state, ui, changed);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pushrod::action::Action;
    use pushrod::input::{Key, Modifiers};

    /// Three actions as in the mockup: Save (Ctrl+S), Save As… (Ctrl+Shift+S), and Save All.
    fn editor() -> ShortcutsEditor {
        let mut actions = Actions::default();

        actions.add(Action::new("_Save").shortcut(Shortcut::new(Key::Char('s'), Modifiers::CTRL)));
        actions.add(Action::new("Save As…").shortcut(Shortcut::new(
            Key::Char('s'),
            Modifiers::CTRL | Modifiers::SHIFT,
        )));
        actions.add(Action::new("Save All"));

        ShortcutsEditor::new(&actions)
    }

    #[test]
    fn rows_show_the_label_without_its_mnemonic_and_the_shortcut() {
        let editor = editor().category(ActionId(1), "File");

        assert_eq!(editor.entries[0].cells(), ["File", "Save", "Ctrl+S"]);
        assert_eq!(editor.entries[2].cells(), ["", "Save All", ""]);
    }

    #[test]
    fn taking_a_combination_leaves_its_owner_without_one() {
        let mut editor = editor();
        let combo = Shortcut::new(Key::Char('s'), Modifiers::CTRL | Modifiers::SHIFT);

        assert_eq!(editor.owner_of(combo, 2), Some(1));
        assert_eq!(editor.take(2, Some(combo)), vec![1, 2]);
        assert_eq!(editor.entries[1].shortcut, None);
        assert_eq!(editor.entries[2].shortcut, Some(combo));
    }

    #[test]
    fn reset_all_puts_back_every_default() {
        let mut editor = editor();

        editor.take(0, None);
        editor.take(2, Some(Shortcut::new(Key::F(2), Modifiers::empty())));

        assert_eq!(editor.run(Command::ResetAll), vec![0, 2]);
        assert_eq!(editor.entries[0].shortcut, editor.entries[0].default);
        assert_eq!(editor.entries[2].shortcut, None);
    }

    #[test]
    fn reset_takes_the_default_back_from_the_action_that_has_it() {
        let mut editor = editor();
        let combo = Shortcut::new(Key::Char('s'), Modifiers::CTRL | Modifiers::SHIFT);

        editor.take(2, Some(combo));
        editor.selected = Some(1);

        assert_eq!(editor.run(Command::Reset), vec![2, 1]);
        assert_eq!(editor.entries[1].shortcut, Some(combo));
        assert_eq!(editor.entries[2].shortcut, None);
    }

    #[test]
    fn a_default_given_by_the_application_is_what_reset_puts_back() {
        let editor = editor().default_shortcut(
            ActionId(3),
            Some(Shortcut::new(Key::F(9), Modifiers::empty())),
        );

        assert_eq!(
            editor.entries[2].default,
            Some(Shortcut::new(Key::F(9), Modifiers::empty()))
        );
        assert_eq!(editor.entries[2].shortcut, None);
    }
}
