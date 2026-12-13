// Command Palette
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

//! # Command palette
//!
//! A pop-up search box listing every command: type a few letters, press Return, and it runs.
//!
//! `CommandPalette` is a [`Composite`] with one part, the `"field"` (a standard `TextField`).  It
//! is drawn in the window's overlay layer, at the top center of the window, as a white panel with
//! a two-pixel border: the field, then one row per command with its category, its name, and its
//! shortcut.
//!
//! ```text
//!   CommandPalette     (overlay: drawn above everything, top center of the window)
//!    ├── "field"       TextField: what the user types
//!    └── rows          drawn by the palette: category · name · shortcut
//! ```
//!
//! [`CommandPalette::new`] takes the application's [`Actions`] (`engine.actions()`), and
//! [`CommandPaletteCallbacks::install_command_palette`] registers the shortcut that opens it
//! (Ctrl+Shift+P unless [`CommandPalette::shortcut`] changes it).  Each time it opens it reads
//! the actions again, so labels and enabled states are current.
//!
//! - **Typing** filters by fuzzy match: the letters typed must appear in the name in order.  The
//!   best match comes first ([`fuzzy_match`]), and the matched letters are drawn bold and
//!   underlined.
//! - **With the field empty**, recently run commands come first, most recent first.
//! - **Up / Down** move the selection, **Return** runs the selected command and closes,
//!   **Escape** (or a press outside the palette) closes without running anything.
//! - **Disabled actions** are listed dimmed; Return on one does nothing.
//! - **Sources** ([`CommandPalette::add_source`]) list other things (open files, forms, settings):
//!   typing a source's prefix character first lists that source's items instead of the actions.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Closed
//!     Closed --> Open: Ctrl+Shift+P
//!     Open --> Open: typing filters, Up/Down move
//!     Open --> Closed: Return on an enabled entry (CommandRun)
//!     Open --> Closed: Escape or outside press (PaletteClosed)
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::action::Action;
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::command_palette::{CommandPalette, CommandPaletteCallbacks};
//!
//! let mut engine: Engine<u32> = Engine::new(size(640, 400), 30);
//! let save = engine.add_action(Action::new("Save All"));
//! let palette = engine.add_widget(CommandPalette::new(engine.actions()).category(save, "File"));
//!
//! engine.install_command_palette(palette);
//! engine.on_action(save, |saves, _ui| *saves += 1);
//!
//! CommandPalette::open(engine.widgets(), palette, &[]).unwrap();
//! assert!(engine.widgets().is_popup_open(palette));
//! ```

use pushrod::action::{Action, ActionId, Actions, Shortcut};
use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{Key, Modifiers};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::registry::{EventInfo, PayloadField};
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};
use pushrod_widgets::menu::shortcut_label;
use pushrod_widgets::text_field::TextField;

/// The name of the text field part.
pub const FIELD_PART: &str = "field";

/// The palette's width, in pixels.
pub const WIDTH: u32 = 380;

/// The height of one row, in pixels.
pub const ROW_HEIGHT: u32 = 24;

/// The width of the panel's border, in pixels.
pub const BORDER_WIDTH: u32 = 2;

/// The most rows shown at once; the list scrolls to keep the selection in view.
pub const MAX_ROWS: usize = 10;

/// How many recently run commands are remembered.
pub const MAX_RECENT: usize = 8;

/// The panel's fill.
pub const BACKGROUND: Color = Color::WHITE;

/// The border, the text, and the selected row's fill.
pub const INK: Color = Color::BLACK;

/// The categories, and the text of disabled entries.
pub const DIM: Color = Color::RGB(150, 150, 150);

/// The label of the action [`CommandPaletteCallbacks::install_command_palette`] registers.
pub const OPEN_LABEL: &str = "Command Palette";

/// The space between the border and the field, in pixels: the field's edit area is two pixels
/// further in, inside the room for its focus ring.
const FIELD_INSET: i32 = 6;

/// The field's height, in pixels.
const FIELD_HEIGHT: u32 = 26;

/// Where the first row starts, from the palette's top.
const LIST_TOP: i32 = 38;

/// Where the category column starts.
const CATEGORY_X: i32 = 12;

/// Where the name column starts.
const NAME_X: i32 = 70;

/// The space between the shortcut column and the right border.
const SHORTCUT_MARGIN: i32 = 12;

/// The font size of the names.
const NAME_SIZE: u16 = 13;

/// The font size of the categories and shortcuts.
const SMALL_SIZE: u16 = 12;

/// Where a matched letter's underline is drawn, from the row's top.
const UNDERLINE_Y: i32 = 20;

/// The text shown when nothing matches.
const NO_MATCHES: &str = "No matching commands";

/// The events a command palette emits, for the registry.
pub const COMMAND_PALETTE_EVENTS: &[EventInfo] = &[
    EventInfo {
        name: "CommandRun",
        description: "An entry was chosen: the action runs, or the source item is handed back.",
        kind: EventKind::Custom,
        payload: &[
            PayloadField {
                name: "id",
                type_name: "WidgetId",
            },
            PayloadField {
                name: "action",
                type_name: "PaletteCommand",
            },
        ],
        is_default: true,
        callback: Some("on_command_run"),
    },
    EventInfo {
        name: "PaletteClosed",
        description: "The palette closed without running anything: Escape or an outside press.",
        kind: EventKind::Custom,
        payload: &[PayloadField {
            name: "id",
            type_name: "WidgetId",
        }],
        is_default: false,
        callback: Some("on_close"),
    },
];

/// Returns the shortcut that opens a palette unless [`CommandPalette::shortcut`] changes it.
///
/// # Returns
///
/// Ctrl+Shift+P.
pub fn default_shortcut() -> Shortcut {
    Shortcut::new(Key::Char('p'), Modifiers::CTRL | Modifiers::SHIFT)
}

/// What an entry in the palette stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaletteCommand {
    /// A registered action.
    Action(ActionId),
    /// An item of a source added with [`CommandPalette::add_source`].
    Item {
        /// The source's prefix character.
        prefix: char,
        /// The item's position in the source's list.
        index: usize,
    },
}

/// One thing a source lists: a label and, in the shortcut column, a detail such as a path.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SourceItem {
    /// The text matched and shown in the name column.
    pub label: String,
    /// The text shown on the right, dimmed by nothing; may be empty.
    pub detail: String,
}

impl SourceItem {
    /// Creates an item.
    ///
    /// # Arguments
    ///
    /// * `label` - The text matched and shown in the name column.
    /// * `detail` - The text shown on the right, such as a path; may be empty.
    ///
    /// # Returns
    ///
    /// The item.
    pub fn new(label: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            detail: detail.into(),
        }
    }
}

/// Payload of the custom event posted when an entry is chosen.  Receive it with
/// [`CommandPaletteCallbacks::on_command_run`], or with `Engine::on_custom::<CommandRun, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandRun {
    /// The palette.
    pub id: WidgetId,
    /// The entry chosen.
    pub action: PaletteCommand,
}

/// Payload of the custom event posted when the palette closes without running anything.
/// Receive it with [`CommandPaletteCallbacks::on_close`], or with
/// `Engine::on_custom::<PaletteClosed, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteClosed {
    /// The palette.
    pub id: WidgetId,
}

/// One entry the palette can list: an action or a source item, ready to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteEntry {
    /// What choosing it runs.
    pub command: PaletteCommand,
    /// The category column: the action's category, or the source's name.
    pub category: String,
    /// The name column; what typing is matched against.
    pub label: String,
    /// The right column: the action's shortcut, or the item's detail.
    pub detail: String,
    /// `false` for a disabled action: shown dimmed, never run.
    pub enabled: bool,
}

/// A row being shown: which entry, and which of its label's characters matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteRow {
    /// The entry's position in the list being searched.
    pub entry: usize,
    /// The matched characters' positions in the label, counted in characters.
    pub marks: Vec<usize>,
}

/// A source added with [`CommandPalette::add_source`].
#[derive(Debug, Clone)]
struct Source {
    /// The character that selects it when typed first.
    prefix: char,
    /// The name shown in the category column.
    name: String,
    /// What it lists.
    items: Vec<SourceItem>,
}

/// Why the palette is closing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Closing {
    /// An entry was chosen.
    Run(PaletteCommand),
    /// Escape was pressed.
    Cancel,
}

/// A pop-up search box listing every command.  See the [module documentation](self).
pub struct CommandPalette {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The parts: only `"field"`.
    parts: PartList,
    /// The actions as last read: by [`CommandPalette::new`] or when it opened.
    actions: Vec<PaletteEntry>,
    /// The category of each action, set with [`CommandPalette::category`].
    categories: Vec<(ActionId, String)>,
    /// The sources, in the order added.
    sources: Vec<Source>,
    /// Recently run actions, the most recent first.
    recent: Vec<ActionId>,
    /// The shortcut that opens it.
    shortcut: Shortcut,
    /// The action registered to open it, which it does not list.
    open_action: Option<ActionId>,
    /// The distance from the window's top, in pixels.
    top: i32,
    /// The entries being searched: the actions, or one source's items.
    entries: Vec<PaletteEntry>,
    /// The rows shown, best match first.
    rows: Vec<PaletteRow>,
    /// The selected row.
    selected: usize,
    /// The first row in view.
    first: usize,
    /// `true` from [`CommandPalette::open`] until it closes.
    open: bool,
    /// The focused `Widget` before it opened, to give the focus back.
    focus_before: Option<WidgetId>,
    /// `true` when the field changed and the rows must follow.
    refilter: bool,
    /// Why it is closing, once Return or Escape asked it to.
    closing: Option<Closing>,
}

impl std::fmt::Debug for CommandPalette {
    /// Formats the palette's state.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommandPalette")
            .field("id", &self.get_id())
            .field("open", &self.open)
            .field("actions", &self.actions.len())
            .field("rows", &self.rows.len())
            .field("selected", &self.selected)
            .finish_non_exhaustive()
    }
}

impl CommandPalette {
    /// Creates a closed palette listing the application's actions.  Add it to the window (as a
    /// child of the root), then call
    /// [`install_command_palette`](CommandPaletteCallbacks::install_command_palette) so its
    /// shortcut opens it.
    ///
    /// # Arguments
    ///
    /// * `actions` - The registered actions: `engine.actions()`.  They are read again each time
    ///   the palette opens.
    ///
    /// # Returns
    ///
    /// The palette, hidden.
    pub fn new(actions: &Actions) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(WIDTH, panel_height(1)));

        // Up, Down, Return, and Escape bubble up from the field.
        core.set_event_mask(EventMask::KEYBOARD | EventMask::CUSTOM);

        let mut palette = Self {
            core,
            parts: PartList::new(),
            actions: Vec::new(),
            categories: Vec::new(),
            sources: Vec::new(),
            recent: Vec::new(),
            shortcut: default_shortcut(),
            open_action: None,
            top: 0,
            entries: Vec::new(),
            rows: Vec::new(),
            selected: 0,
            first: 0,
            open: false,
            focus_before: None,
            refilter: false,
            closing: None,
        };

        palette.read_actions(actions.iter());
        palette.set_behavior(Behavior::OVERLAY);
        palette.set_hidden(true);
        palette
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
    /// The palette, for chaining.
    #[must_use]
    pub fn category(mut self, action: ActionId, category: &str) -> Self {
        self.set_category(action, category);
        self
    }

    /// Sets the shortcut that opens the palette.  Takes effect when
    /// [`install_command_palette`](CommandPaletteCallbacks::install_command_palette) is called.
    ///
    /// # Arguments
    ///
    /// * `shortcut` - The shortcut; Ctrl+Shift+P by default.
    ///
    /// # Returns
    ///
    /// The palette, for chaining.
    #[must_use]
    pub fn shortcut(mut self, shortcut: Shortcut) -> Self {
        self.shortcut = shortcut;
        self
    }

    /// Sets how far below the window's top the palette opens, for example to clear a menu bar.
    ///
    /// # Arguments
    ///
    /// * `top` - The distance, in pixels; 0 by default.
    ///
    /// # Returns
    ///
    /// The palette, for chaining.
    #[must_use]
    pub fn top(mut self, top: i32) -> Self {
        self.top = top;
        self
    }

    /// Sets the category shown beside an action, replacing any set before.
    ///
    /// # Arguments
    ///
    /// * `action` - The action.
    /// * `category` - The category.
    pub fn set_category(&mut self, action: ActionId, category: &str) {
        self.categories.retain(|(id, _)| *id != action);
        self.categories.push((action, category.to_string()));

        for entry in &mut self.actions {
            if entry.command == PaletteCommand::Action(action) {
                entry.category = category.to_string();
            }
        }
    }

    /// Adds a source: other things the palette can list, such as open files.  Typing `prefix`
    /// first lists the source's items, filtered by what follows, instead of the actions; choosing
    /// one posts [`CommandRun`] with [`PaletteCommand::Item`].  A source with the same prefix is
    /// replaced.
    ///
    /// # Arguments
    ///
    /// * `prefix` - The character that selects the source, such as `@` or `#`.  Letters, digits,
    ///   and spaces are refused, because commands are searched by them.
    /// * `name` - The name shown in the category column, such as `File`.
    /// * `items` - What the source lists.
    ///
    /// # Returns
    ///
    /// `true` if the source was added; `false` if the prefix was refused.
    pub fn add_source(&mut self, prefix: char, name: &str, items: Vec<SourceItem>) -> bool {
        if prefix.is_alphanumeric() || prefix.is_whitespace() {
            return false;
        }

        self.sources.retain(|source| source.prefix != prefix);
        self.sources.push(Source {
            prefix,
            name: name.to_string(),
            items,
        });
        self.refilter = true;
        true
    }

    /// Replaces the items of a source added with [`CommandPalette::add_source`].
    ///
    /// # Arguments
    ///
    /// * `prefix` - The source's prefix.
    /// * `items` - Its new items.
    ///
    /// # Returns
    ///
    /// `true` if the source exists.
    pub fn set_source_items(&mut self, prefix: char, items: Vec<SourceItem>) -> bool {
        let Some(source) = self.sources.iter_mut().find(|s| s.prefix == prefix) else {
            return false;
        };

        source.items = items;
        self.refilter = true;
        true
    }

    /// Returns the items of a source.
    ///
    /// # Arguments
    ///
    /// * `prefix` - The source's prefix.
    ///
    /// # Returns
    ///
    /// The items, or `None` if no source has that prefix.
    pub fn source_items(&self, prefix: char) -> Option<&[SourceItem]> {
        self.sources
            .iter()
            .find(|s| s.prefix == prefix)
            .map(|s| s.items.as_slice())
    }

    /// Returns the shortcut that opens the palette.
    ///
    /// # Returns
    ///
    /// The shortcut.
    pub fn get_shortcut(&self) -> Shortcut {
        self.shortcut
    }

    /// Returns whether the palette is open.
    ///
    /// # Returns
    ///
    /// `true` from [`CommandPalette::open`] until it closes.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Returns the recently run actions.
    ///
    /// # Returns
    ///
    /// Up to [`MAX_RECENT`] actions, the most recent first.
    pub fn recent(&self) -> &[ActionId] {
        &self.recent
    }

    /// Returns the entries being searched: the actions, or a source's items.
    ///
    /// # Returns
    ///
    /// The entries; [`PaletteRow::entry`] indexes into them.
    pub fn entries(&self) -> &[PaletteEntry] {
        &self.entries
    }

    /// Returns the rows shown, best match first.
    ///
    /// # Returns
    ///
    /// The rows, including those scrolled out of view.
    pub fn rows(&self) -> &[PaletteRow] {
        &self.rows
    }

    /// Returns the selected row.
    ///
    /// # Returns
    ///
    /// Its position in [`CommandPalette::rows`]; 0 when nothing is shown.
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Returns the entry of the selected row.
    ///
    /// # Returns
    ///
    /// The entry, or `None` when nothing matches.
    pub fn selected_entry(&self) -> Option<&PaletteEntry> {
        self.rows
            .get(self.selected)
            .and_then(|row| self.entries.get(row.entry))
    }

    /// Returns the field part.
    ///
    /// # Returns
    ///
    /// The field's `Widget` ID, or `None` before the palette is added to a window.
    pub fn field(&self) -> Option<WidgetId> {
        self.part(FIELD_PART)
    }

    /// Opens a palette: reads the actions again, empties the field, shows it at the top center
    /// of the window, and gives the field the focus.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets: `engine.widgets()` or `ui.widgets()`.
    /// * `id` - The palette's ID.
    /// * `actions` - The registered actions, read again so labels and enabled states are
    ///   current.  An empty slice keeps the ones read before.
    ///
    /// # Returns
    ///
    /// `Ok(())` once it is open.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `id` is not a palette; [`Error::Tree`] if it is already open.
    pub fn open(cache: &mut WidgetCache, id: WidgetId, actions: &[Action]) -> Result<()> {
        let window = cache.get(ROOT_WIDGET_ID).map(|root| root.get_size());
        let focus_before = cache.focused();
        let palette = cache
            .get_as_mut::<CommandPalette>(id)
            .ok_or(Error::UnknownWidget { id })?;

        if palette.open {
            return Err(Error::tree(id, "the command palette is already open"));
        }

        if !actions.is_empty() {
            palette.read_actions(actions.iter());
        }

        palette.focus_before = focus_before;
        palette.closing = None;
        palette.filter("");

        if let Some(window) = window {
            palette.set_origin(point(
                (window.w.saturating_sub(WIDTH) / 2) as i32,
                palette.top,
            ));
        }

        let field = palette.field();

        cache.open_popup(id, id)?;

        if let Some(palette) = cache.get_as_mut::<CommandPalette>(id) {
            palette.open = true;
        }

        if let Some(field) = field {
            if let Some(text) = cache.get_as_mut::<TextField>(field) {
                text.set_text("");
            }

            cache.set_focus(field);
        }

        // Arranging fails only when the widget is gone or has no parts; there is then nothing to place.
        let _ = cache.arrange_parts(id);

        Ok(())
    }

    /// Opens a palette from a callback, reading the actions through the [`Ui`].  See
    /// [`CommandPalette::open`].
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback's `Ui` handle.
    /// * `id` - The palette's ID.
    ///
    /// # Returns
    ///
    /// `Ok(())` once it is open.
    ///
    /// # Errors
    ///
    /// As [`CommandPalette::open`].
    pub fn open_from<S>(ui: &mut Ui<S>, id: WidgetId) -> Result<()> {
        let actions: Vec<Action> = ui.actions().iter().cloned().collect();

        Self::open(ui.widgets(), id, &actions)
    }

    /// Closes a palette without running anything, as Escape does, and posts [`PaletteClosed`].
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `id` - The palette's ID.
    ///
    /// # Returns
    ///
    /// `true` if the palette was open.
    pub fn close(cache: &mut WidgetCache, id: WidgetId) -> bool {
        let Some(palette) = cache.get_as_mut::<CommandPalette>(id) else {
            return false;
        };

        if !palette.open {
            return false;
        }

        palette.closing = Some(Closing::Cancel);
        cache.close_popup(id);
        // Arranging fails only when the widget is gone or has no parts; there is then nothing to place.
        let _ = cache.arrange_parts(id);

        true
    }

    /// Reads the actions into entries, skipping the one that opens the palette.
    ///
    /// # Arguments
    ///
    /// * `actions` - The actions, in registration order.
    fn read_actions<'a>(&mut self, actions: impl Iterator<Item = &'a Action>) {
        let entries = actions
            .filter(|action| Some(action.id) != self.open_action)
            .map(|action| PaletteEntry {
                command: PaletteCommand::Action(action.id),
                category: self
                    .categories
                    .iter()
                    .find(|(id, _)| *id == action.id)
                    .map(|(_, category)| category.clone())
                    .unwrap_or_default(),
                label: paint::parse_mnemonic(&action.label).0,
                detail: action
                    .shortcut
                    .as_ref()
                    .map(shortcut_label)
                    .unwrap_or_default(),
                enabled: action.enabled,
            })
            .collect();

        self.actions = entries;
        self.refilter = true;
    }

    /// Fills the rows for what is typed: a source's items when the text starts with its prefix,
    /// the actions otherwise.  Selects the first row and resizes the palette to fit.
    ///
    /// # Arguments
    ///
    /// * `text` - The field's text.
    fn filter(&mut self, text: &str) {
        let mut chars = text.chars();
        let source = chars
            .next()
            .and_then(|first| self.sources.iter().find(|s| s.prefix == first));

        let (entries, query, recent) = match source {
            Some(source) => (
                source
                    .items
                    .iter()
                    .enumerate()
                    .map(|(index, item)| PaletteEntry {
                        command: PaletteCommand::Item {
                            prefix: source.prefix,
                            index,
                        },
                        category: source.name.clone(),
                        label: item.label.clone(),
                        detail: item.detail.clone(),
                        enabled: true,
                    })
                    .collect(),
                chars.as_str(),
                Vec::new(),
            ),
            None => (
                self.actions.clone(),
                text,
                self.recent
                    .iter()
                    .map(|id| PaletteCommand::Action(*id))
                    .collect(),
            ),
        };

        self.rows = rank(&entries, query, &recent);
        self.entries = entries;
        self.selected = 0;
        self.first = 0;
        self.refilter = false;
        self.set_size(size(WIDTH, panel_height(self.visible_rows())));
        self.set_invalidated(true);
    }

    /// Returns how many rows are in view.
    ///
    /// # Returns
    ///
    /// The number of rows, at most [`MAX_ROWS`].
    fn visible_rows(&self) -> usize {
        self.rows.len().min(MAX_ROWS)
    }

    /// Moves the selection, scrolling to keep it in view.
    ///
    /// # Arguments
    ///
    /// * `down` - `true` to move down, `false` to move up.
    fn move_selection(&mut self, down: bool) {
        let last = self.rows.len().saturating_sub(1);

        self.selected = if down {
            (self.selected + 1).min(last)
        } else {
            self.selected.saturating_sub(1)
        };

        if self.selected < self.first {
            self.first = self.selected;
        } else if self.selected >= self.first + MAX_ROWS {
            self.first = self.selected + 1 - MAX_ROWS;
        }

        self.set_invalidated(true);
    }

    /// Records why the palette is closing and asks the cache to finish the closing in
    /// [`Composite::sync_parts`].
    ///
    /// # Arguments
    ///
    /// * `closing` - Why it closes.
    fn ask_to_close(&mut self, closing: Closing) {
        if self.open && self.closing.is_none() {
            self.closing = Some(closing);
            self.request_arrange_parts();
        }
    }

    /// Puts an action at the front of the recent list.
    ///
    /// # Arguments
    ///
    /// * `action` - The action run.
    fn remember(&mut self, action: ActionId) {
        self.recent.retain(|id| *id != action);
        self.recent.insert(0, action);
        self.recent.truncate(MAX_RECENT);
    }

    /// Paints one row: the selection, the category, the name with its matched letters bold and
    /// underlined, and the shortcut on the right.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `y` - The row's top.
    /// * `row` - The row.
    /// * `selected` - `true` if it is the selected row.
    fn paint_row(&self, p: &mut dyn Painter, y: i32, row: &PaletteRow, selected: bool) {
        let Some(entry) = self.entries.get(row.entry) else {
            return;
        };
        let width = self.get_size().w as i32;
        let border = BORDER_WIDTH as i32;
        let ink = match (selected, entry.enabled) {
            (_, false) => DIM,
            (true, true) => BACKGROUND,
            (false, true) => INK,
        };
        let small = style(SMALL_SIZE, FontStyle::NORMAL);
        let name = style(NAME_SIZE, FontStyle::NORMAL);
        let bold = style(NAME_SIZE, FontStyle::BOLD);
        let small_y = y + (ROW_HEIGHT.saturating_sub(p.line_height(&small)) / 2) as i32;
        let name_y = y + (ROW_HEIGHT.saturating_sub(p.line_height(&name)) / 2) as i32;

        if selected {
            p.fill_rect(
                Rect::new(
                    border,
                    y,
                    WIDTH.saturating_sub(2 * BORDER_WIDTH),
                    ROW_HEIGHT,
                ),
                INK,
            );
        }

        paint::text(
            p,
            Rect::new(
                CATEGORY_X,
                small_y,
                (NAME_X - CATEGORY_X - 4) as u32,
                ROW_HEIGHT,
            ),
            &small,
            if selected { ink } else { DIM },
            &entry.category,
            Truncate::End,
        );

        let detail_width = p.text_width(&small, &entry.detail) as i32;
        let right = width - SHORTCUT_MARGIN;

        if detail_width > 0 {
            p.text(
                Rect::new(
                    right - detail_width,
                    small_y,
                    detail_width as u32,
                    ROW_HEIGHT,
                ),
                &small,
                ink,
                &entry.detail,
            );
        }

        // The name, in runs of matched and unmatched letters.
        let limit = if detail_width > 0 {
            right - detail_width - SHORTCUT_MARGIN
        } else {
            right
        };
        let mut x = NAME_X;

        for (run, marked) in runs(&entry.label, &row.marks) {
            if x >= limit {
                break;
            }

            let font = if marked { &bold } else { &name };
            let run_width = p.text_width(font, &run) as i32;

            p.text(
                Rect::new(x, name_y, (limit - x) as u32, ROW_HEIGHT),
                font,
                ink,
                &run,
            );

            if marked {
                let end = (x + run_width).min(limit);

                p.line(
                    point(x, y + UNDERLINE_Y),
                    point(end - 1, y + UNDERLINE_Y),
                    ink,
                );
            }

            x += run_width;
        }
    }
}

impl Widget for CommandPalette {
    /// Returns the palette's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the palette's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Gives the cache the palette as a composite, so it builds and arranges the field.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Gives the cache the palette as a composite, for changing.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }

    /// Draws the palette flat: the white panel with a two-pixel border and the rows below the
    /// field.  When nothing matches, one dimmed row says so.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the palette.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();

        paint::fill(p, BACKGROUND);

        for inset in 0..BORDER_WIDTH {
            p.rect(
                Rect::new(
                    inset as i32,
                    inset as i32,
                    bounds.w.saturating_sub(2 * inset),
                    bounds.h.saturating_sub(2 * inset),
                ),
                INK,
            );
        }

        if self.rows.is_empty() {
            let name = style(NAME_SIZE, FontStyle::NORMAL);
            let name_y = LIST_TOP + (ROW_HEIGHT.saturating_sub(p.line_height(&name)) / 2) as i32;

            p.text(
                Rect::new(NAME_X, name_y, WIDTH - NAME_X as u32, ROW_HEIGHT),
                &name,
                DIM,
                NO_MATCHES,
            );
            return;
        }

        for (slot, index) in (self.first..self.rows.len()).take(MAX_ROWS).enumerate() {
            let y = LIST_TOP + (slot as u32 * ROW_HEIGHT) as i32;

            self.paint_row(p, y, &self.rows[index], index == self.selected);
        }
    }

    /// Moves the selection on Up and Down, runs the selected entry on Return, and closes on
    /// Escape.  The keys bubble up from the field.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `_ctx` - Unused: running and closing are finished in [`Composite::sync_parts`].
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys it handled, [`Propagation::Continue`] otherwise.
    fn handle_event(&mut self, event: &Event, _ctx: &mut EventCtx) -> Propagation {
        let Event::KeyPressed { key, .. } = event else {
            return Propagation::Continue;
        };

        if !self.open {
            return Propagation::Continue;
        }

        match key {
            Key::Up | Key::Down => {
                self.move_selection(*key == Key::Down);
                Propagation::Stop
            }
            Key::Return | Key::KpEnter => {
                if let Some(entry) = self.selected_entry()
                    && entry.enabled
                {
                    self.ask_to_close(Closing::Run(entry.command));
                }

                Propagation::Stop
            }
            Key::Escape => {
                self.ask_to_close(Closing::Cancel);
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }
}

impl Composite for CommandPalette {
    /// Adds the `"field"` part: an empty `TextField`.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        parts.add_boxed(FIELD_PART, Box::new(TextField::new()));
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

    /// Notes that the field's text changed; [`Composite::sync_parts`] reads it and filters.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if matches!(event, Event::TextChanged { .. }) && self.field() == Some(part) {
            self.refilter = true;
            self.request_arrange_parts();
        }
    }

    /// Filters the rows when the field changed, keeps the palette centered, and finishes a
    /// closing: runs the chosen entry (posting [`CommandRun`]) or posts [`PaletteClosed`], and
    /// gives the focus back.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `ctx` - Posts [`CommandRun`] and [`PaletteClosed`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let id = self.get_id();

        if !self.open {
            return;
        }

        if cache.is_popup_open(id) {
            if self.refilter {
                let text = self
                    .field()
                    .and_then(|field| cache.get_as::<TextField>(field))
                    .map(TextField::text)
                    .unwrap_or_default();
                let height = self.get_size().h;

                self.filter(&text);

                // A shorter list leaves the old area behind the overlay to repaint.
                if self.get_size().h != height {
                    cache.invalidate_all();
                }
            }

            if let Some(window) = cache.get(ROOT_WIDGET_ID).map(|root| root.get_size()) {
                let origin = point((window.w.saturating_sub(WIDTH) / 2) as i32, self.top);

                if self.get_origin() != origin {
                    self.set_origin(origin);
                }
            }

            if self.closing.is_none() {
                return;
            }

            cache.close_popup(id);
            // While this runs the palette is out of the cache, so hide it here as well.
            self.set_hidden(true);
        }

        // Closed: by Return, by Escape or `close`, or by the cache (an outside press).
        self.open = false;

        match self.closing.take() {
            Some(Closing::Run(command)) => {
                if let PaletteCommand::Action(action) = command {
                    self.remember(action);
                }

                ctx.post(
                    EventTarget::ApplicationOnly,
                    CommandRun {
                        id,
                        action: command,
                    },
                );
            }
            Some(Closing::Cancel) | None => {
                ctx.post(EventTarget::ApplicationOnly, PaletteClosed { id });
            }
        }

        let restored = self
            .focus_before
            .take()
            .is_some_and(|before| cache.set_focus(before));

        if !restored
            && self
                .field()
                .is_some_and(|field| cache.focused() == Some(field))
        {
            cache.clear_focus();
        }
    }

    /// Places the field across the top, inside the border.
    ///
    /// # Returns
    ///
    /// The field and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        self.field()
            .map(|field| {
                (
                    field,
                    Rect::new(
                        FIELD_INSET,
                        FIELD_INSET,
                        WIDTH - 2 * FIELD_INSET as u32,
                        FIELD_HEIGHT,
                    ),
                )
            })
            .into_iter()
            .collect()
    }
}

/// Returns the palette's height for a number of rows: the field, the rows (at least one, for
/// the "No matching commands" row), and the border.
///
/// # Arguments
///
/// * `rows` - The rows in view.
///
/// # Returns
///
/// The height, in pixels.
fn panel_height(rows: usize) -> u32 {
    LIST_TOP as u32 + rows.max(1) as u32 * ROW_HEIGHT + BORDER_WIDTH
}

/// Returns the default font at a size and style, left-aligned.
///
/// # Arguments
///
/// * `size` - The size, in points.
/// * `font_style` - Normal or bold.
///
/// # Returns
///
/// The text style.
fn style(size: u16, font_style: FontStyle) -> TextStyle {
    TextStyle::new(
        Font::default().with_size(size).with_style(font_style),
        INK,
        TextJustify::Left,
    )
}

/// Splits a label into runs of matched and unmatched characters.
///
/// # Arguments
///
/// * `label` - The label.
/// * `marks` - The matched characters' positions, ascending.
///
/// # Returns
///
/// Each run's text and whether it is matched, in order.
pub fn runs(label: &str, marks: &[usize]) -> Vec<(String, bool)> {
    let mut runs: Vec<(String, bool)> = Vec::new();

    for (index, c) in label.chars().enumerate() {
        let marked = marks.contains(&index);

        match runs.last_mut() {
            Some((text, last)) if *last == marked => text.push(c),
            _ => runs.push((c.to_string(), marked)),
        }
    }

    runs
}

/// Matches typed letters against a label: each letter must appear, in order, ignoring case.
/// Spaces in the query are ignored.  Letters are matched as early as possible.
///
/// The score favors letters that follow each other, letters that start a word, and an early
/// first letter; gaps between letters cost a little.
///
/// # Arguments
///
/// * `query` - What was typed.
/// * `label` - The label to match.
///
/// # Returns
///
/// The score (higher is better) and the matched characters' positions, or `None` if a letter
/// is missing.  An empty query matches with a score of 0 and no positions.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::command_palette::fuzzy_match;
///
/// let (all, marks) = fuzzy_match("sa", "Save All").unwrap();
/// let (select, _) = fuzzy_match("sa", "Select All").unwrap();
///
/// assert_eq!(marks, vec![0, 1]);
/// assert!(all > select);
/// assert!(fuzzy_match("sz", "Save All").is_none());
/// ```
pub fn fuzzy_match(query: &str, label: &str) -> Option<(i32, Vec<usize>)> {
    let chars: Vec<char> = label.chars().collect();
    let mut marks: Vec<usize> = Vec::new();
    let mut score = 0;
    let mut from = 0;

    for wanted in query.chars().filter(|c| !c.is_whitespace()) {
        let found = (from..chars.len()).find(|&i| same_letter(chars[i], wanted))?;
        let previous = marks.last().copied();
        let starts_word = found == 0
            || !chars[found - 1].is_alphanumeric()
            || (chars[found - 1].is_lowercase() && chars[found].is_uppercase());

        score += 1;

        if previous.is_some_and(|p| p + 1 == found) {
            score += 5;
        }

        if starts_word {
            score += 3;
        }

        let gap = match previous {
            Some(p) => found - p - 1,
            None => found,
        };

        score -= gap.min(5) as i32;
        marks.push(found);
        from = found + 1;
    }

    Some((score, marks))
}

/// Compares two characters ignoring case.
///
/// # Arguments
///
/// * `a` - One character.
/// * `b` - The other.
///
/// # Returns
///
/// `true` if they are the same letter.
fn same_letter(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase())
}

/// Orders the entries for a query.  With an empty query every entry is listed, the recent ones
/// first (most recent first), then the rest in their order.  Otherwise only matching entries are
/// listed, best score first; ties go to recent entries, then to the original order.
///
/// # Arguments
///
/// * `entries` - The entries.
/// * `query` - What was typed.
/// * `recent` - The recently run commands, most recent first.
///
/// # Returns
///
/// The rows, best first.
pub fn rank(entries: &[PaletteEntry], query: &str, recent: &[PaletteCommand]) -> Vec<PaletteRow> {
    let recency = |entry: &PaletteEntry| {
        recent
            .iter()
            .position(|c| *c == entry.command)
            .unwrap_or(usize::MAX)
    };
    let mut scored: Vec<(i32, usize, usize, Vec<usize>)> = entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            fuzzy_match(query, &entry.label)
                .map(|(score, marks)| (score, recency(entry), index, marks))
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    scored
        .into_iter()
        .map(|(_, _, entry, marks)| PaletteRow { entry, marks })
        .collect()
}

/// Callbacks for command palette events, registered by palette ID.
pub trait CommandPaletteCallbacks<S> {
    /// Registers the palette's shortcut (Ctrl+Shift+P unless [`CommandPalette::shortcut`]
    /// changed it) as an action that opens it, and makes choosing an action in the palette
    /// trigger that action, so its own `on_action` callbacks run.  Call it once, after adding
    /// the palette to the window.
    ///
    /// # Arguments
    ///
    /// * `id` - The palette.
    ///
    /// # Returns
    ///
    /// The ID of the action that opens the palette; the palette does not list it.
    fn install_command_palette(&mut self, id: WidgetId) -> ActionId;

    /// Registers a callback that runs each time an entry is chosen.  For an action it runs
    /// after the action was triggered.
    ///
    /// # Arguments
    ///
    /// * `id` - The palette.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the palette's ID,
    ///   and the entry chosen.
    fn on_command_run<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, PaletteCommand) + 'static;

    /// Registers a callback that runs each time the palette closes without running anything.
    ///
    /// # Arguments
    ///
    /// * `id` - The palette.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the palette's ID.
    fn on_close<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static;
}

impl<S: 'static> CommandPaletteCallbacks<S> for Engine<S> {
    /// See [`CommandPaletteCallbacks::install_command_palette`].
    ///
    /// # Arguments
    ///
    /// * `id` - The palette.
    ///
    /// # Returns
    ///
    /// The ID of the action that opens the palette.
    fn install_command_palette(&mut self, id: WidgetId) -> ActionId {
        let shortcut = self
            .widgets()
            .get_as::<CommandPalette>(id)
            .map_or_else(default_shortcut, CommandPalette::get_shortcut);
        let open = self.add_action(Action::new(OPEN_LABEL).shortcut(shortcut));

        if let Some(palette) = self.widgets().get_as_mut::<CommandPalette>(id) {
            palette.open_action = Some(open);
            palette
                .actions
                .retain(|entry| entry.command != PaletteCommand::Action(open));
        }

        // A second press while it is open is ignored.
        self.on_action(open, move |_state, ui| {
            // Opening fails only when it is already open or gone; the press is then ignored.
            let _ = CommandPalette::open_from(ui, id);
        });
        self.on_custom::<CommandRun, _>(move |_state, ui, _source, run| {
            if run.id == id
                && let PaletteCommand::Action(action) = run.action
            {
                ui.trigger_action(action);
            }
        });

        open
    }

    /// See [`CommandPaletteCallbacks::on_command_run`].
    ///
    /// # Arguments
    ///
    /// * `id` - The palette.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the palette's ID,
    ///   and the entry chosen.
    fn on_command_run<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, PaletteCommand) + 'static,
    {
        self.on_custom::<CommandRun, _>(move |state, ui, _source, run| {
            if run.id == id {
                callback(state, ui, id, run.action);
            }
        });
    }

    /// See [`CommandPaletteCallbacks::on_close`].
    ///
    /// # Arguments
    ///
    /// * `id` - The palette.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the palette's ID.
    fn on_close<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static,
    {
        self.on_custom::<PaletteClosed, _>(move |state, ui, _source, closed| {
            if closed.id == id {
                callback(state, ui, id);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Makes an enabled action entry.
    fn entry(id: u32, label: &str) -> PaletteEntry {
        PaletteEntry {
            command: PaletteCommand::Action(ActionId(id)),
            category: String::new(),
            label: label.into(),
            detail: String::new(),
            enabled: true,
        }
    }

    #[test]
    fn letters_must_appear_in_order() {
        assert!(fuzzy_match("sa", "Save All").is_some());
        assert!(fuzzy_match("as", "Save").is_none());
        assert!(fuzzy_match("SA", "save all").is_some());
        assert_eq!(fuzzy_match("", "Save").map(|m| m.1), Some(vec![]));
    }

    #[test]
    fn letters_are_matched_as_in_the_mockup() {
        assert_eq!(fuzzy_match("sa", "Save All").unwrap().1, vec![0, 1]);
        assert_eq!(fuzzy_match("sa", "Save As…").unwrap().1, vec![0, 1]);
        assert_eq!(fuzzy_match("sa", "Select All").unwrap().1, vec![0, 7]);
        assert_eq!(fuzzy_match("s a", "Select All").unwrap().1, vec![0, 7]);
    }

    #[test]
    fn word_starts_and_runs_score_higher() {
        let (start, _) = fuzzy_match("tb", "Toggle Bold").unwrap();
        let (middle, _) = fuzzy_match("tb", "Get Bundle").unwrap();
        let (camel, _) = fuzzy_match("sa", "saveAll").unwrap();

        assert!(start > middle);
        assert!(camel > 0);
    }

    #[test]
    fn best_match_first_then_recent_then_order() {
        let entries = vec![
            entry(1, "Select All"),
            entry(2, "Save All"),
            entry(3, "Save As…"),
            entry(4, "Build"),
        ];
        let order = |query: &str, recent: &[PaletteCommand]| -> Vec<usize> {
            rank(&entries, query, recent)
                .into_iter()
                .map(|row| row.entry)
                .collect()
        };

        assert_eq!(order("sa", &[]), vec![1, 2, 0]);
        assert_eq!(
            order("sa", &[PaletteCommand::Action(ActionId(3))]),
            vec![2, 1, 0]
        );
        assert_eq!(
            order("", &[PaletteCommand::Action(ActionId(4))]),
            vec![3, 0, 1, 2]
        );
        assert!(order("zz", &[]).is_empty());
    }

    #[test]
    fn runs_split_marked_letters() {
        assert_eq!(
            runs("Select All", &[0, 7]),
            vec![
                ("S".to_string(), true),
                ("elect ".to_string(), false),
                ("A".to_string(), true),
                ("ll".to_string(), false),
            ]
        );
        assert!(runs("", &[]).is_empty());
    }

    #[test]
    fn the_height_fits_the_rows() {
        assert_eq!(panel_height(3), 40 + 3 * ROW_HEIGHT);
        assert_eq!(panel_height(0), panel_height(1));
    }

    #[test]
    fn sources_refuse_letter_prefixes() {
        let mut palette = CommandPalette::new(&Actions::default());

        assert!(!palette.add_source('f', "File", Vec::new()));
        assert!(!palette.add_source(' ', "File", Vec::new()));
        assert!(palette.add_source('@', "File", vec![SourceItem::new("a.txt", "")]));
        assert!(palette.add_source('@', "Open", Vec::new()));
        assert_eq!(palette.source_items('@').map(<[SourceItem]>::len), Some(0));
        assert!(palette.set_source_items('@', vec![SourceItem::new("b.txt", "/tmp")]));
        assert!(!palette.set_source_items('#', Vec::new()));
    }

    #[test]
    fn a_source_prefix_lists_its_items() {
        let mut actions = Actions::default();

        actions.add(Action::new("Save All"));

        let mut palette = CommandPalette::new(&actions);

        palette.add_source(
            '@',
            "File",
            vec![
                SourceItem::new("contacts.prsc", "~/forms"),
                SourceItem::new("settings.prsc", "~/forms"),
            ],
        );
        palette.filter("@set");

        assert_eq!(palette.rows().len(), 1);
        assert_eq!(
            palette.selected_entry().map(|e| e.command),
            Some(PaletteCommand::Item {
                prefix: '@',
                index: 1
            })
        );

        palette.filter("sa");
        assert_eq!(
            palette.selected_entry().map(|e| e.label.as_str()),
            Some("Save All")
        );
    }

    #[test]
    fn the_selection_scrolls_and_stays_in_range() {
        let mut actions = Actions::default();

        for n in 0..(MAX_ROWS + 4) {
            actions.add(Action::new(&format!("Command {n}")));
        }

        let mut palette = CommandPalette::new(&actions);

        palette.open = true;
        palette.filter("");
        palette.move_selection(false);
        assert_eq!(palette.selected(), 0);

        for _ in 0..(MAX_ROWS + 10) {
            palette.move_selection(true);
        }

        assert_eq!(palette.selected(), MAX_ROWS + 3);
        assert_eq!(palette.first, 4);
        assert_eq!(palette.get_size().h, panel_height(MAX_ROWS));
    }

    #[test]
    fn recent_actions_are_capped_and_deduplicated() {
        let mut palette = CommandPalette::new(&Actions::default());

        for n in 0..(MAX_RECENT as u32 + 3) {
            palette.remember(ActionId(n));
        }

        palette.remember(ActionId(5));

        assert_eq!(palette.recent().len(), MAX_RECENT);
        assert_eq!(palette.recent()[0], ActionId(5));
        assert_eq!(palette.recent().iter().filter(|id| id.0 == 5).count(), 1);
    }

    #[test]
    fn mnemonics_are_removed_from_labels() {
        let mut actions = Actions::default();
        let save = actions.add(Action::new("_Save"));
        let palette = CommandPalette::new(&actions).category(save, "File");

        assert_eq!(palette.actions[0].label, "Save");
        assert_eq!(palette.actions[0].category, "File");
    }
}
