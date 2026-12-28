// Diff View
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

//! # Diff view
//!
//! A read-only comparison of two texts, or of two folders, with the changes marked and a way to
//! step from one change to the next.
//!
//! `DiffView` compares two texts line by line with Myers's algorithm, then compares the words of
//! each changed line the same way.  It shows them side by side ([`DiffMode::SideBySide`]: the old
//! text on the left, the new on the right, lined up) or inline ([`DiffMode::Inline`]: one column,
//! a changed line shown as its old version then its new one).  It compares two folders the same
//! way, as two trees whose entries are marked new, missing, or changed.
//!
//! ```text
//!   ┌──────────────────────┬──────────────────────┬─┬─┐
//!   │ main.rs (old)        │ main.rs (new)        │ │▲│   header: the two titles
//!   │ 1   fn main() {      │ 1   fn main() {      │ │ │
//!   │ 2 ~ let n = [2];     │ 2 ~ let n = [count]; │█│ │   changed: gray, changed words inverted
//!   │ 3 - old();           │░░░░░░░░░░░░░░░░░░░░░░│ │ │   removed: the other side dithered
//!   │░░░░░░░░░░░░░░░░░░░░░░│ 3 + log(n);          │█│ │   added
//!   │ 4   }                │ 4   }                │ │▼│   minimap of changes, scroll bar
//!   └──────────────────────┴──────────────────────┴─┴─┘
//! ```
//!
//! - **Marks never rely on color alone**: a changed line has a `~` beside its number, a removed
//!   one `-`, an added one `+`; changed lines are gray, the missing side of a removed or added
//!   line is dithered, and changed words are inverted.
//! - **Changes**: each run of differing lines is one change (for folders, each differing entry,
//!   with what a new or missing folder holds).  [`DiffView::next_change`] and
//!   [`DiffView::previous_change`] step through them, as do F7 and Shift+F7, or Alt+Down and
//!   Alt+Up; the current change has a black bar at its left edge, and reaching one with the
//!   keyboard or the mouse posts [`ChangeReached`].
//! - **Minimap**: a strip beside the scroll bar marks where every change is in the whole
//!   comparison and outlines what is in view; clicking it scrolls there.
//! - **Folders** ([`DiffView::set_folders`] for folders on disk, [`DiffView::set_folder_items`]
//!   for listings the application has, such as a remote server's): double-clicking an entry, or
//!   pressing Return on the current change, posts [`EntryActivated`], so the application can open
//!   two files in a text comparison.
//!
//! The view never changes what it compares: the application sets it.  Lines are compared as
//! they are, with tabs shown as four spaces; a line break at the end of a text is not a line.
//!
//! It is a [`Composite`] with one part, the `"scroll"` bar (a standard `ScrollBar`).
//!
//! ```mermaid
//! flowchart LR
//!     T["set_texts(old, new)"] --> L["lines: Myers over lines"] --> W["changed lines: Myers over words"] --> R["rows for the mode"]
//!     F["set_folders / set_folder_items"] --> E["entries: new, missing, changed"] --> R
//!     R --> C["changes"] --> N["next / previous, minimap"]
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::diff_view::{Change, DiffMode, DiffView};
//!
//! let mut engine: Engine<()> = Engine::new(size(600, 300), 30);
//! let view = engine.add_widget(
//!     DiffView::new()
//!         .size(560, 260)
//!         .titles("main.rs (old)", "main.rs (new)")
//!         .texts("let a = 1;\nold();\n", "let a = 2;\n"),
//! );
//! let diff = engine.widgets().get_as_mut::<DiffView>(view).unwrap();
//!
//! assert_eq!(diff.lines()[0].change, Change::Changed);
//! assert_eq!(diff.lines()[1].change, Change::Removed);
//! assert_eq!(diff.change_count(), 1);
//!
//! diff.set_mode(DiffMode::Inline);
//! assert!(diff.next_change());
//! assert_eq!(diff.current_change(), Some(0));
//! ```

mod diff;
mod folder;

use std::cell::Cell;
use std::io;
use std::ops::Range;
use std::path::Path;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::registry::{EventInfo, PayloadField};
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use pushrod_widgets::scroll_bar::{DEFAULT_THICKNESS, ScrollBar};

/// The height of a row, in pixels.
pub const ROW_HEIGHT: u32 = 18;

/// The height of the header that holds the two titles, in pixels.
pub const HEADER_HEIGHT: u32 = 22;

/// The width of the minimap of changes, beside the scroll bar, in pixels.
pub const MINIMAP_WIDTH: u32 = 12;

/// The text color.
const INK: Color = Color::BLACK;

/// The color of line numbers and folder entry tags.
const SOFT: Color = Color::RGB(90, 90, 90);

/// The header's fill.
const HEADER_FILL: Color = Color::RGB(236, 236, 236);

/// The fill of a changed, removed, or added line.
const CHANGE_FILL: Color = Color::RGB(226, 226, 226);

/// The second color of the dither on the missing side of a removed or added line.
const FILLER: Color = Color::RGB(170, 170, 170);

/// The width of the frame, in pixels.
const FRAME: u32 = 1;

/// The font size of the lines.
const FONT_SIZE: u16 = 13;

/// The font size of the line numbers and tags.
const SMALL_SIZE: u16 = 11;

/// The width of the column holding `+`, `-`, or `~`, in pixels.
const MARKER_WIDTH: u32 = 14;

/// The space around a line number, and before a tag, in pixels.
const PAD: u32 = 4;

/// How far each level of a folder tree is indented, in pixels.
const INDENT: u32 = 16;

/// The width of the bar that marks the current change, in pixels.
const CURRENT_BAR: u32 = 3;

/// How many rows are left above a change scrolled into view.
const CONTEXT_ROWS: usize = 2;

/// How many rows one wheel step scrolls.
const WHEEL_ROWS: f32 = 3.0;

/// The width of a digit, in pixels, assumed until the first painting measures it.
const DEFAULT_DIGIT_WIDTH: u32 = 7;

/// The size of a view made by [`DiffView::new`] before the application sizes it.
const DEFAULT_SIZE: Size = Size { w: 560, h: 260 };

/// The events a diff view emits, for the registry.
pub const DIFF_VIEW_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "ChangeReached",
        "A change became the current one through the keyboard or the mouse.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("change", "usize"),
            PayloadField::new("count", "usize"),
        ],
    )
    .default_event()
    .with_callback("on_change_reached"),
    EventInfo::new(
        "EntryActivated",
        "A folder entry was double-clicked, or Return was pressed on the current change.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("path", "String"),
            PayloadField::new("change", "Change"),
        ],
    )
    .with_callback("on_entry_activate"),
];

/// Payload of the custom event posted when the keyboard (F7, Shift+F7, Alt+Down, Alt+Up) or a
/// click makes a change the current one.  Receive it with
/// [`DiffViewCallbacks::on_change_reached`], or with `Engine::on_custom::<ChangeReached, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChangeReached {
    /// The diff view.
    pub id: WidgetId,
    /// The change, counting from 0 at the top.
    pub change: usize,
    /// How many changes there are.
    pub count: usize,
}

/// Payload of the custom event posted when a folder entry is double-clicked, or Return is
/// pressed on the current change of a folder comparison.  Receive it with
/// [`DiffViewCallbacks::on_entry_activate`], or with `Engine::on_custom::<EntryActivated, _>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryActivated {
    /// The diff view.
    pub id: WidgetId,
    /// The entry's path, relative to the two folders, with `/` between names.
    pub path: String,
    /// How the entry differs.
    pub change: Change,
}

/// How a line, or a folder entry, differs between the old and the new side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Change {
    /// The same on both sides.
    #[default]
    Same,
    /// Only on the new side: an added line, or a new entry.
    Added,
    /// Only on the old side: a removed line, or an entry missing from the new folder.
    Removed,
    /// On both sides, but different: a changed line, a file whose contents differ, or a folder
    /// with differences inside it.
    Changed,
}

impl Change {
    /// Returns the mark drawn beside a line or entry.
    ///
    /// # Returns
    ///
    /// `+`, `-`, `~`, or nothing for [`Change::Same`].
    fn marker(self) -> &'static str {
        match self {
            Change::Same => "",
            Change::Added => "+",
            Change::Removed => "-",
            Change::Changed => "~",
        }
    }

    /// Returns the word drawn at the end of a folder entry.
    ///
    /// # Returns
    ///
    /// `new`, `missing`, `changed`, or nothing for [`Change::Same`].
    fn tag(self) -> &'static str {
        match self {
            Change::Same => "",
            Change::Added => "new",
            Change::Removed => "missing",
            Change::Changed => "changed",
        }
    }
}

/// How the two sides are laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DiffMode {
    /// The old side on the left and the new side on the right, lined up row by row.
    #[default]
    SideBySide,
    /// One column: a changed line is shown as its old version, then its new one.  A folder
    /// comparison is one tree.
    Inline,
}

impl DiffMode {
    /// Finds a mode by the name a form file uses.
    ///
    /// # Arguments
    ///
    /// * `name` - `side_by_side` or `inline`.
    ///
    /// # Returns
    ///
    /// The mode, or `None` for any other name.
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name {
            "side_by_side" => Some(DiffMode::SideBySide),
            "inline" => Some(DiffMode::Inline),
            _ => None,
        }
    }
}

/// One row of a side-by-side text comparison: a line of each side, or of one side only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineDiff {
    /// How the line differs.
    pub change: Change,
    /// The line's index in the old text, from 0, or `None` for an added line.
    pub old: Option<usize>,
    /// The line's index in the new text, from 0, or `None` for a removed line.
    pub new: Option<usize>,
    /// For a changed line, the byte ranges of the old line's words that the new line does not
    /// have.  Empty otherwise.
    pub old_words: Vec<Range<usize>>,
    /// For a changed line, the byte ranges of the new line's words that the old line does not
    /// have.  Empty otherwise.
    pub new_words: Vec<Range<usize>>,
}

/// A file or folder of a listing the application gives [`DiffView::set_folder_items`]: a remote
/// server's, an archive's, or any other that is not a folder on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderItem {
    /// The path, relative to the folder compared, with `/` (or `\`) between names.
    pub path: String,
    /// Whether it is a folder.
    pub folder: bool,
    /// For a file, a value that is equal for files with the same contents: a hash, or a size
    /// and modification time when reading the contents costs too much.  Ignored for folders.
    pub fingerprint: u64,
}

impl FolderItem {
    /// Makes a file item.
    ///
    /// # Arguments
    ///
    /// * `path` - The path, relative to the folder compared.
    /// * `fingerprint` - A value equal for files with the same contents.
    ///
    /// # Returns
    ///
    /// The item.
    pub fn file(path: impl Into<String>, fingerprint: u64) -> Self {
        Self {
            path: path.into(),
            folder: false,
            fingerprint,
        }
    }

    /// Makes a folder item.
    ///
    /// # Arguments
    ///
    /// * `path` - The path, relative to the folder compared.
    ///
    /// # Returns
    ///
    /// The item.
    pub fn folder(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            folder: true,
            fingerprint: 0,
        }
    }
}

/// An entry of a folder comparison: a path on either side or both, and how it differs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderEntry {
    /// The path, relative to the two folders, with `/` between names.
    pub path: String,
    /// Whether it is a folder.  A path that is a folder on one side and a file on the other is
    /// a changed file.
    pub folder: bool,
    /// How it differs.
    pub change: Change,
}

impl FolderEntry {
    /// Returns the entry's last name.
    ///
    /// # Returns
    ///
    /// The text after the last `/`.
    fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }

    /// Returns how deep the entry is.
    ///
    /// # Returns
    ///
    /// 0 for an entry at the top of the folders.
    fn depth(&self) -> usize {
        self.path.matches('/').count()
    }
}

/// Which side of a line a row shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    /// Both: every row of a side-by-side view, an unchanged line, or a folder entry.
    Both,
    /// The old line only, in an inline view.
    Old,
    /// The new line only, in an inline view.
    New,
}

/// A row of the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Row {
    /// The line or entry the row shows: an index into the view's lines or entries.
    item: usize,
    /// Which side of it the row shows.
    side: Side,
}

/// A comparison of two texts or two folders.  See the [module documentation](self).
#[derive(Debug)]
pub struct DiffView {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The parts: only `"scroll"`.
    parts: PartList,
    /// How the sides are laid out.
    mode: DiffMode,
    /// The old and the new side's titles.
    titles: (String, String),
    /// The old text's lines, with tabs expanded.
    old_lines: Vec<String>,
    /// The new text's lines, with tabs expanded.
    new_lines: Vec<String>,
    /// The text comparison; empty for folders.
    lines: Vec<LineDiff>,
    /// The folder comparison; empty for texts.
    entries: Vec<FolderEntry>,
    /// Whether the view compares folders.
    folders: bool,
    /// The rows, for the mode.
    rows: Vec<Row>,
    /// The changes, as ranges of rows, top to bottom.
    changes: Vec<Range<usize>>,
    /// The current change.
    current: Option<usize>,
    /// The first row in view.
    top: usize,
    /// The font of the lines.
    font: Font,
    /// The font of the titles and markers.
    bold: Font,
    /// The font of the line numbers and tags.
    small: Font,
    /// The width of a digit of the small font, measured by the last painting.
    digit_width: Cell<u32>,
    /// Whether the user moved the scroll bar since it was last read.
    scroll_moved: bool,
    /// The part of a wheel step not yet scrolled.
    wheel: f32,
}

impl Default for DiffView {
    /// Creates an empty view, as [`DiffView::new`] does.
    ///
    /// # Returns
    ///
    /// The new view.
    fn default() -> Self {
        Self::new()
    }
}

impl DiffView {
    /// Creates an empty view, 560 by 260 pixels, side by side, comparing two empty texts.
    ///
    /// # Returns
    ///
    /// The new view.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), DEFAULT_SIZE);

        core.set_event_mask(
            EventMask::KEYBOARD | EventMask::POINTER_BUTTONS | EventMask::SCROLL | EventMask::FOCUS,
        );

        let font = Font::default().with_size(FONT_SIZE);
        let mut view = Self {
            core,
            parts: PartList::new(),
            mode: DiffMode::SideBySide,
            titles: ("Old".to_string(), "New".to_string()),
            old_lines: Vec::new(),
            new_lines: Vec::new(),
            lines: Vec::new(),
            entries: Vec::new(),
            folders: false,
            rows: Vec::new(),
            changes: Vec::new(),
            current: None,
            top: 0,
            bold: font.with_style(FontStyle::BOLD),
            small: Font::default().with_size(SMALL_SIZE),
            font,
            digit_width: Cell::new(DEFAULT_DIGIT_WIDTH),
            scroll_moved: false,
            wheel: 0.0,
        };

        view.set_behavior(Behavior::FOCUSABLE);
        view
    }

    /// Sets the view's position, relative to its parent.
    ///
    /// # Arguments
    ///
    /// * `x` - Left edge.
    /// * `y` - Top edge.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the view's size.
    ///
    /// # Arguments
    ///
    /// * `width` - The width, in pixels.
    /// * `height` - The height, in pixels.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets how the two sides are laid out.
    ///
    /// # Arguments
    ///
    /// * `mode` - Side by side or inline.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn mode(mut self, mode: DiffMode) -> Self {
        self.set_mode(mode);
        self
    }

    /// Sets the titles shown above the two sides.
    ///
    /// # Arguments
    ///
    /// * `old` - The old side's title, such as a file name and version.
    /// * `new` - The new side's title.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn titles(mut self, old: &str, new: &str) -> Self {
        self.set_titles(old, new);
        self
    }

    /// Sets the two texts to compare.
    ///
    /// # Arguments
    ///
    /// * `old` - The old text.
    /// * `new` - The new text.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn texts(mut self, old: &str, new: &str) -> Self {
        self.set_texts(old, new);
        self
    }

    /// Compares two texts, line by line and then word by word, and shows the result from the
    /// top with no current change.  Lines end at `\n` or `\r\n`; tabs are shown as four spaces.
    ///
    /// # Arguments
    ///
    /// * `old` - The old text.
    /// * `new` - The new text.
    pub fn set_texts(&mut self, old: &str, new: &str) {
        let split = |text: &str| -> Vec<String> {
            text.lines()
                .map(|line| line.replace('\t', "    "))
                .collect()
        };

        self.old_lines = split(old);
        self.new_lines = split(new);
        self.lines = diff::diff_lines(&self.old_lines, &self.new_lines);
        self.entries.clear();
        self.folders = false;
        self.reset();
    }

    /// Compares two folders on disk, everything inside them at every depth, and shows the result
    /// from the top with no current change.  Files are compared by their contents; links are not
    /// followed but compared by where they point.
    ///
    /// # Arguments
    ///
    /// * `old` - The old (left) folder.
    /// * `new` - The new (right) folder.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the view shows the comparison.
    ///
    /// # Errors
    ///
    /// Returns the first error reading either folder or a file in it; the view is then left as
    /// it was.
    pub fn set_folders(&mut self, old: &Path, new: &Path) -> io::Result<()> {
        let (old, new) = (folder::scan(old)?, folder::scan(new)?);

        self.set_folder_items(&old, &new);
        Ok(())
    }

    /// Compares two folder listings the application already has, such as a remote server's, and
    /// shows the result from the top with no current change.  A file is changed when its
    /// fingerprint differs; a folder when anything inside it differs.
    ///
    /// # Arguments
    ///
    /// * `old` - The old (left) folder's items.  Folders a path is inside are added when the
    ///   listing leaves them out.
    /// * `new` - The new (right) folder's items.
    pub fn set_folder_items(&mut self, old: &[FolderItem], new: &[FolderItem]) {
        self.entries = folder::compare(old, new);
        self.old_lines.clear();
        self.new_lines.clear();
        self.lines.clear();
        self.folders = true;
        self.reset();
    }

    /// Changes how the two sides are laid out.  The current change stays current and in view.
    ///
    /// # Arguments
    ///
    /// * `mode` - Side by side or inline.
    pub fn set_mode(&mut self, mode: DiffMode) {
        if self.mode == mode {
            return;
        }

        self.mode = mode;
        self.rebuild();

        if let Some(range) = self.current.and_then(|c| self.changes.get(c)).cloned() {
            self.reveal(range);
        }

        self.changed();
    }

    /// Returns how the two sides are laid out.
    ///
    /// # Returns
    ///
    /// The mode.
    pub fn get_mode(&self) -> DiffMode {
        self.mode
    }

    /// Changes the titles shown above the two sides.
    ///
    /// # Arguments
    ///
    /// * `old` - The old side's title.
    /// * `new` - The new side's title.
    pub fn set_titles(&mut self, old: &str, new: &str) {
        self.titles = (old.to_string(), new.to_string());
        self.changed();
    }

    /// Returns the titles shown above the two sides.
    ///
    /// # Returns
    ///
    /// The old side's title, then the new side's.
    pub fn get_titles(&self) -> (&str, &str) {
        (&self.titles.0, &self.titles.1)
    }

    /// Returns whether the view compares folders.
    ///
    /// # Returns
    ///
    /// `true` after [`DiffView::set_folders`] or [`DiffView::set_folder_items`], `false` after
    /// [`DiffView::set_texts`].
    pub fn is_folders(&self) -> bool {
        self.folders
    }

    /// Returns the text comparison: one entry per row of the side-by-side view.
    ///
    /// # Returns
    ///
    /// The lines, top to bottom; empty while the view compares folders.
    pub fn lines(&self) -> &[LineDiff] {
        &self.lines
    }

    /// Returns the folder comparison.
    ///
    /// # Returns
    ///
    /// The entries in tree order, each folder before what it holds; empty while the view
    /// compares texts.
    pub fn entries(&self) -> &[FolderEntry] {
        &self.entries
    }

    /// Returns a line of the old text, as shown.
    ///
    /// # Arguments
    ///
    /// * `index` - The line's index, as in [`LineDiff::old`].
    ///
    /// # Returns
    ///
    /// The line with tabs expanded, or `None` past the end.
    pub fn old_line(&self, index: usize) -> Option<&str> {
        self.old_lines.get(index).map(String::as_str)
    }

    /// Returns a line of the new text, as shown.
    ///
    /// # Arguments
    ///
    /// * `index` - The line's index, as in [`LineDiff::new`].
    ///
    /// # Returns
    ///
    /// The line with tabs expanded, or `None` past the end.
    pub fn new_line(&self, index: usize) -> Option<&str> {
        self.new_lines.get(index).map(String::as_str)
    }

    /// Returns how many rows the view has in its mode: in an inline text comparison a changed
    /// line takes two.
    ///
    /// # Returns
    ///
    /// The count.
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// Returns how many changes there are: runs of differing lines, or differing folder
    /// entries.
    ///
    /// # Returns
    ///
    /// The count; 0 when both sides are the same.
    pub fn change_count(&self) -> usize {
        self.changes.len()
    }

    /// Returns the rows a change takes in the view's mode.
    ///
    /// # Arguments
    ///
    /// * `change` - The change, counting from 0 at the top.
    ///
    /// # Returns
    ///
    /// The rows, or `None` past the last change.
    pub fn change_rows(&self, change: usize) -> Option<Range<usize>> {
        self.changes.get(change).cloned()
    }

    /// Returns the current change: the one marked with a bar, that the next and previous
    /// change are counted from.
    ///
    /// # Returns
    ///
    /// The change, or `None` until one is reached.
    pub fn current_change(&self) -> Option<usize> {
        self.current
    }

    /// Makes the change after the current one current, and scrolls it into view.  With no
    /// current change, it goes to the first.
    ///
    /// # Returns
    ///
    /// `true` if it moved; `false` at the last change, or with none.
    pub fn next_change(&mut self) -> bool {
        let next = self.current.map_or(0, |c| c + 1);

        self.go_to_change(next)
    }

    /// Makes the change before the current one current, and scrolls it into view.  With no
    /// current change, it goes to the last.
    ///
    /// # Returns
    ///
    /// `true` if it moved; `false` at the first change, or with none.
    pub fn previous_change(&mut self) -> bool {
        let previous = match self.current {
            Some(0) => return false,
            Some(c) => c - 1,
            None => match self.changes.len().checked_sub(1) {
                Some(last) => last,
                None => return false,
            },
        };

        self.go_to_change(previous)
    }

    /// Makes a change current and scrolls it into view, with a little of what is above it.
    ///
    /// # Arguments
    ///
    /// * `change` - The change, counting from 0 at the top.
    ///
    /// # Returns
    ///
    /// `true` if it moved; `false` past the last change.
    pub fn go_to_change(&mut self, change: usize) -> bool {
        let Some(range) = self.changes.get(change).cloned() else {
            return false;
        };

        self.current = Some(change);
        self.reveal(range);
        self.changed();
        true
    }

    /// Returns the first row in view.
    ///
    /// # Returns
    ///
    /// The row, from 0.
    pub fn first_visible(&self) -> usize {
        self.top.min(self.max_top())
    }

    /// Scrolls so a row is the first in view, as far as the end allows.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, from 0.
    pub fn scroll_to(&mut self, row: usize) {
        self.top = row.min(self.max_top());
        self.changed();
    }

    /// Returns the row under a point.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the view.
    ///
    /// # Returns
    ///
    /// The row, or `None` for the frame, the header, the minimap, the scroll bar, or the space
    /// below the last row.
    pub fn row_at(&self, at: Point) -> Option<usize> {
        let body = self.body();

        if !body.contains(at.x, at.y) {
            return None;
        }

        let row = self.first_visible() + (at.y - body.y) as usize / ROW_HEIGHT as usize;

        (row < self.rows.len()).then_some(row)
    }

    /// Returns where the minimap of changes is, relative to the view.
    ///
    /// # Returns
    ///
    /// The minimap's rectangle, below the header and left of the scroll bar.
    pub fn minimap_rect(&self) -> Rect {
        let body = self.body();

        Rect::new(body.x + body.w as i32, body.y, MINIMAP_WIDTH, body.h)
    }

    /// Returns the part of the view that holds the scroll bar.
    ///
    /// # Returns
    ///
    /// The scroll bar's ID, or `None` before the view is added to a window.
    pub fn scroll_bar(&self) -> Option<WidgetId> {
        self.parts.get("scroll")
    }

    /// Rebuilds the rows and changes after a new comparison, scrolls to the top, and forgets the
    /// current change.
    fn reset(&mut self) {
        self.current = None;
        self.top = 0;
        self.rebuild();
        self.changed();
    }

    /// Rebuilds the rows and changes for the comparison and the mode.  The current change is
    /// kept while it still exists.
    fn rebuild(&mut self) {
        self.rows.clear();

        if self.folders {
            self.rows.extend((0..self.entries.len()).map(|item| Row {
                item,
                side: Side::Both,
            }));
        } else {
            for (item, line) in self.lines.iter().enumerate() {
                let sides: &[Side] = match (self.mode, line.change) {
                    (DiffMode::SideBySide, _) | (DiffMode::Inline, Change::Same) => &[Side::Both],
                    (DiffMode::Inline, Change::Removed) => &[Side::Old],
                    (DiffMode::Inline, Change::Added) => &[Side::New],
                    (DiffMode::Inline, Change::Changed) => &[Side::Old, Side::New],
                };

                self.rows
                    .extend(sides.iter().map(|&side| Row { item, side }));
            }
        }

        self.changes = if self.folders {
            self.folder_changes()
        } else {
            self.text_changes()
        };
        self.current = self.current.filter(|&c| c < self.changes.len());
    }

    /// Finds a text comparison's changes: each run of rows that differ.
    ///
    /// # Returns
    ///
    /// The changes' rows, top to bottom.
    fn text_changes(&self) -> Vec<Range<usize>> {
        let mut changes: Vec<Range<usize>> = Vec::new();

        for (n, row) in self.rows.iter().enumerate() {
            if self.lines[row.item].change == Change::Same {
                continue;
            }

            match changes.last_mut() {
                Some(last) if last.end == n => last.end = n + 1,
                _ => changes.push(n..n + 1),
            }
        }

        changes
    }

    /// Finds a folder comparison's changes: each entry that differs, together with what a new or
    /// missing folder holds.  A folder on both sides that differs only inside is not a change of
    /// its own: what differs inside it is.
    ///
    /// # Returns
    ///
    /// The changes' rows, top to bottom.
    fn folder_changes(&self) -> Vec<Range<usize>> {
        let mut changes = Vec::new();
        let mut n = 0;

        while n < self.entries.len() {
            let entry = &self.entries[n];

            if entry.change == Change::Same || (entry.folder && entry.change == Change::Changed) {
                n += 1;
                continue;
            }

            let mut end = n + 1;

            if entry.folder {
                while end < self.entries.len() && self.entries[end].depth() > entry.depth() {
                    end += 1;
                }
            }

            changes.push(n..end);
            n = end;
        }

        changes
    }

    /// Returns how a row differs.
    ///
    /// # Arguments
    ///
    /// * `row` - The row.
    ///
    /// # Returns
    ///
    /// Its line's or entry's change.
    fn row_change(&self, row: Row) -> Change {
        if self.folders {
            self.entries[row.item].change
        } else {
            self.lines[row.item].change
        }
    }

    /// Returns the change a row is part of.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, from 0.
    ///
    /// # Returns
    ///
    /// The change, or `None` for a row that is the same on both sides.
    fn change_of(&self, row: usize) -> Option<usize> {
        let at = self.changes.partition_point(|range| range.end <= row);

        self.changes
            .get(at)
            .filter(|range| range.contains(&row))
            .map(|_| at)
    }

    /// Notes that what is shown has changed.
    fn changed(&mut self) {
        self.set_invalidated(true);
        self.request_arrange_parts();
    }

    /// Returns the area the rows are drawn in, relative to the view.
    ///
    /// # Returns
    ///
    /// The rectangle below the header, between the frame and the minimap.
    fn body(&self) -> Rect {
        let frame = self.get_size();
        let top = FRAME + HEADER_HEIGHT;

        Rect::new(
            FRAME as i32,
            top as i32,
            frame
                .w
                .saturating_sub(FRAME + DEFAULT_THICKNESS + MINIMAP_WIDTH),
            frame.h.saturating_sub(top + FRAME),
        )
    }

    /// Returns the columns the sides are drawn in.
    ///
    /// # Returns
    ///
    /// The old and new side's columns side by side, a one-pixel line apart; or the whole body,
    /// twice, inline.
    fn panes(&self) -> (Rect, Rect) {
        let body = self.body();

        match self.mode {
            DiffMode::Inline => (body, body),
            DiffMode::SideBySide => {
                let left = body.w / 2;

                (
                    Rect::new(body.x, body.y, left, body.h),
                    Rect::new(
                        body.x + left as i32 + 1,
                        body.y,
                        body.w.saturating_sub(left + 1),
                        body.h,
                    ),
                )
            }
        }
    }

    /// Returns the rows that fit in the view.
    ///
    /// # Returns
    ///
    /// The count, at least 1.
    fn visible_rows(&self) -> usize {
        (self.body().h / ROW_HEIGHT).max(1) as usize
    }

    /// Returns the last row that can be first in view.
    ///
    /// # Returns
    ///
    /// The row.
    fn max_top(&self) -> usize {
        self.rows.len().saturating_sub(self.visible_rows())
    }

    /// Scrolls by rows.
    ///
    /// # Arguments
    ///
    /// * `rows` - How far; positive shows later rows.
    ///
    /// # Returns
    ///
    /// `true` if the view moved.
    fn scroll_by(&mut self, rows: i64) -> bool {
        let before = self.first_visible();
        let top = (before as i64 + rows).clamp(0, self.max_top() as i64) as usize;

        self.top = top;

        if top != before {
            self.changed();
        }

        top != before
    }

    /// Scrolls a change into view when it is not, with [`CONTEXT_ROWS`] rows above it.
    ///
    /// # Arguments
    ///
    /// * `range` - The change's rows.
    fn reveal(&mut self, range: Range<usize>) {
        let top = self.first_visible();

        if range.start < top || range.end > top + self.visible_rows() {
            self.top = range.start.saturating_sub(CONTEXT_ROWS).min(self.max_top());
        }
    }

    /// Makes a change current and posts [`ChangeReached`], when the user reached it.
    ///
    /// # Arguments
    ///
    /// * `change` - The change.
    /// * `ctx` - Posts the event.
    ///
    /// # Returns
    ///
    /// `true` if the change exists.
    fn reach(&mut self, change: usize, ctx: &mut EventCtx) -> bool {
        if !self.go_to_change(change) {
            return false;
        }

        ctx.post(
            EventTarget::ApplicationOnly,
            ChangeReached {
                id: self.get_id(),
                change,
                count: self.changes.len(),
            },
        );
        true
    }

    /// Posts [`EntryActivated`] for a folder comparison's row.
    ///
    /// # Arguments
    ///
    /// * `row` - The row.
    /// * `ctx` - Posts the event.
    fn activate(&self, row: usize, ctx: &mut EventCtx) {
        if !self.folders {
            return;
        }

        if let Some(entry) = self.rows.get(row).map(|r| &self.entries[r.item]) {
            ctx.post(
                EventTarget::ApplicationOnly,
                EntryActivated {
                    id: self.get_id(),
                    path: entry.path.clone(),
                    change: entry.change,
                },
            );
        }
    }

    /// Handles a left button press.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the view.
    /// * `count` - The click count.
    /// * `ctx` - Posts [`ChangeReached`] and [`EntryActivated`].
    fn press(&mut self, at: Point, count: u8, ctx: &mut EventCtx) {
        let minimap = self.minimap_rect();

        if minimap.contains(at.x, at.y) && !self.rows.is_empty() && minimap.h > 0 {
            let row = (at.y - minimap.y) as usize * self.rows.len() / minimap.h as usize;

            self.scroll_to(row.saturating_sub(self.visible_rows() / 2));
            return;
        }

        let Some(row) = self.row_at(at) else {
            return;
        };

        if let Some(change) = self.change_of(row)
            && self.current != Some(change)
        {
            self.reach(change, ctx);
        }

        if count >= 2 {
            self.activate(row, ctx);
        }
    }

    /// Handles a key.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifier keys held.
    /// * `ctx` - Posts [`ChangeReached`] and [`EntryActivated`].
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys the view used.
    fn key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        let shift = modifiers.contains(Modifiers::SHIFT);
        let alt = modifiers.contains(Modifiers::ALT);
        let page = self.visible_rows().saturating_sub(1).max(1) as i64;

        if modifiers.intersects(Modifiers::CTRL | Modifiers::GUI) {
            return Propagation::Continue;
        }

        let next = |view: &Self| view.current.map_or(0, |c| c + 1);
        let previous = |view: &Self| match view.current {
            Some(c) => c.checked_sub(1),
            None => view.changes.len().checked_sub(1),
        };

        match key {
            Key::F(7) if shift => {
                if let Some(change) = previous(self) {
                    self.reach(change, ctx);
                }
            }
            Key::F(7) => {
                self.reach(next(self), ctx);
            }
            Key::Down if alt => {
                self.reach(next(self), ctx);
            }
            Key::Up if alt => {
                if let Some(change) = previous(self) {
                    self.reach(change, ctx);
                }
            }
            _ if alt => return Propagation::Continue,
            Key::Up => {
                self.scroll_by(-1);
            }
            Key::Down => {
                self.scroll_by(1);
            }
            Key::PageUp => {
                self.scroll_by(-page);
            }
            Key::PageDown => {
                self.scroll_by(page);
            }
            Key::Home => self.scroll_to(0),
            Key::End => self.scroll_to(self.rows.len()),
            Key::Return | Key::KpEnter if self.folders => {
                if let Some(range) = self.current.and_then(|c| self.changes.get(c)) {
                    self.activate(range.start, ctx);
                }
            }
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }

    /// Returns the width of the line-number column, wide enough for the longest number.
    ///
    /// # Returns
    ///
    /// The width, in pixels.
    fn number_width(&self) -> u32 {
        let longest = self.old_lines.len().max(self.new_lines.len()).max(1);
        let digits = longest.to_string().len() as u32;

        digits * self.digit_width.get() + 2 * PAD
    }

    /// Draws the header: the two titles, each over its side.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    fn paint_header(&self, p: &mut dyn Painter) {
        let width = self.get_size().w.saturating_sub(FRAME + DEFAULT_THICKNESS);
        let band = Rect::new(FRAME as i32, FRAME as i32, width, HEADER_HEIGHT);
        let style = TextStyle::new(self.bold.clone(), INK, TextJustify::Left);
        let (left, right) = self.panes();
        let (old, new) = match self.mode {
            DiffMode::SideBySide => (self.titles.0.clone(), self.titles.1.clone()),
            DiffMode::Inline => (
                format!("- {}", self.titles.0),
                format!("+ {}", self.titles.1),
            ),
        };
        let (old_rect, new_rect) = match self.mode {
            DiffMode::SideBySide => (
                Rect::new(
                    left.x + PAD as i32,
                    band.y,
                    left.w.saturating_sub(2 * PAD),
                    HEADER_HEIGHT - 1,
                ),
                Rect::new(
                    right.x + PAD as i32,
                    band.y,
                    right.w.saturating_sub(2 * PAD),
                    HEADER_HEIGHT - 1,
                ),
            ),
            DiffMode::Inline => {
                let half = left.w / 2;

                (
                    Rect::new(
                        left.x + PAD as i32,
                        band.y,
                        half.saturating_sub(2 * PAD),
                        HEADER_HEIGHT - 1,
                    ),
                    Rect::new(
                        left.x + (half + PAD) as i32,
                        band.y,
                        half.saturating_sub(2 * PAD),
                        HEADER_HEIGHT - 1,
                    ),
                )
            }
        };

        p.fill_rect(band, HEADER_FILL);
        p.fill_rect(
            Rect::new(band.x, band.y + HEADER_HEIGHT as i32 - 1, band.w, 1),
            INK,
        );
        paint::text(p, old_rect, &style, INK, &old, Truncate::End);
        paint::text(p, new_rect, &style, INK, &new, Truncate::End);
    }

    /// Draws one line of text in a column: its numbers, its mark, the text, and its changed words
    /// inverted.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `cell` - The row's part of the column.
    /// * `numbers` - The line numbers to show, one column each; `None` leaves a column empty.
    /// * `change` - How the line differs: a changed, removed, or added line is gray.
    /// * `marker` - `+`, `-`, `~`, or nothing.
    /// * `text` - The line.
    /// * `words` - The byte ranges of the changed words.
    #[allow(clippy::too_many_arguments)]
    fn paint_line(
        &self,
        p: &mut dyn Painter,
        cell: Rect,
        numbers: &[Option<usize>],
        change: Change,
        marker: &str,
        text: &str,
        words: &[Range<usize>],
    ) {
        let normal = TextStyle::new(self.font.clone(), INK, TextJustify::Left);
        let bold = TextStyle::new(self.bold.clone(), INK, TextJustify::Center);
        let small = TextStyle::new(self.small.clone(), SOFT, TextJustify::Right);
        let number_width = self.number_width();
        let mut x = cell.x;

        if change != Change::Same {
            p.fill_rect(cell, CHANGE_FILL);
        }

        for number in numbers {
            if let Some(number) = number {
                let at = Rect::new(x, cell.y, number_width - PAD, ROW_HEIGHT);

                paint::text(
                    p,
                    at,
                    &small,
                    SOFT,
                    &(number + 1).to_string(),
                    Truncate::None,
                );
            }

            x += number_width as i32;
        }

        paint::text(
            p,
            Rect::new(x, cell.y, MARKER_WIDTH, ROW_HEIGHT),
            &bold,
            INK,
            marker,
            Truncate::None,
        );
        x += MARKER_WIDTH as i32;

        let room = (cell.x + cell.w as i32 - x).max(0) as u32;

        paint::text(
            p,
            Rect::new(x, cell.y, room, ROW_HEIGHT),
            &normal,
            INK,
            text,
            Truncate::None,
        );

        for word in words {
            let (Some(before), Some(changed)) = (text.get(..word.start), text.get(word.clone()))
            else {
                continue;
            };
            let left = x + p.text_width(&normal, before) as i32;
            let width = p.text_width(&normal, changed);

            p.fill_rect(Rect::new(left, cell.y + 1, width, ROW_HEIGHT - 2), INK);
            paint::text(
                p,
                Rect::new(left, cell.y, width + 1, ROW_HEIGHT),
                &normal,
                Color::WHITE,
                changed,
                Truncate::None,
            );
        }
    }

    /// Draws one folder entry in a column: its mark, its indent and icon, its name, and a tag
    /// saying how it differs.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `cell` - The row's part of the column.
    /// * `entry` - The entry.
    fn paint_entry(&self, p: &mut dyn Painter, cell: Rect, entry: &FolderEntry) {
        let normal = TextStyle::new(self.font.clone(), INK, TextJustify::Left);
        let bold = TextStyle::new(self.bold.clone(), INK, TextJustify::Center);
        let small = TextStyle::new(self.small.clone(), SOFT, TextJustify::Right);
        let mut x = cell.x + PAD as i32;
        let y = cell.y;

        if entry.change != Change::Same {
            p.fill_rect(cell, CHANGE_FILL);
        }

        paint::text(
            p,
            Rect::new(x, y, MARKER_WIDTH, ROW_HEIGHT),
            &bold,
            INK,
            entry.change.marker(),
            Truncate::None,
        );
        x += (MARKER_WIDTH + entry.depth() as u32 * INDENT) as i32;

        if entry.folder {
            p.fill_rect(Rect::new(x, y + 4, 6, 2), INK);
            paint::border_rect(p, Rect::new(x, y + 6, 14, 9), INK, 1);
        } else {
            paint::border_rect(p, Rect::new(x + 2, y + 3, 10, 13), INK, 1);
        }

        x += 20;

        let tag = entry.change.tag();
        let tag_width = if tag.is_empty() {
            0
        } else {
            p.text_width(&small, tag) + 2 * PAD
        };
        let room = (cell.x + cell.w as i32 - x - tag_width as i32).max(0) as u32;

        paint::text(
            p,
            Rect::new(x, y, room, ROW_HEIGHT),
            &normal,
            INK,
            entry.name(),
            Truncate::End,
        );

        if !tag.is_empty() {
            let at = Rect::new(
                cell.x + cell.w as i32 - tag_width as i32,
                y,
                tag_width - PAD,
                ROW_HEIGHT,
            );

            paint::text(p, at, &small, SOFT, tag, Truncate::None);
        }
    }

    /// Draws a row's part of one side: the line or entry, or the dither of a missing side.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `cell` - The row's part of the column.
    /// * `row` - The row.
    /// * `old` - `true` for the old side.
    fn paint_side(&self, p: &mut dyn Painter, cell: Rect, row: Row, old: bool) {
        if self.folders {
            let entry = &self.entries[row.item];
            let missing = if old {
                entry.change == Change::Added
            } else {
                entry.change == Change::Removed
            };

            if missing {
                p.dither(cell, Color::WHITE, FILLER);
            } else {
                self.paint_entry(p, cell, entry);
            }

            return;
        }

        let line = &self.lines[row.item];
        let (index, lines, words) = if old {
            (line.old, &self.old_lines, &line.old_words)
        } else {
            (line.new, &self.new_lines, &line.new_words)
        };
        let Some(index) = index else {
            p.dither(cell, Color::WHITE, FILLER);
            return;
        };

        self.paint_line(
            p,
            cell,
            &[Some(index)],
            line.change,
            line.change.marker(),
            &lines[index],
            words,
        );
    }

    /// Draws an inline row: one column, with both line numbers.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `cell` - The row.
    /// * `row` - The row.
    fn paint_inline(&self, p: &mut dyn Painter, cell: Rect, row: Row) {
        if self.folders {
            self.paint_entry(p, cell, &self.entries[row.item]);
            return;
        }

        let line = &self.lines[row.item];

        match row.side {
            Side::Old | Side::Both if line.old.is_some() => {
                let index = line.old.unwrap_or_default();
                let (change, marker, words) = if row.side == Side::Both {
                    (Change::Same, "", &[][..])
                } else {
                    (line.change, "-", &line.old_words[..])
                };

                self.paint_line(
                    p,
                    cell,
                    &[
                        line.old,
                        if row.side == Side::Both {
                            line.new
                        } else {
                            None
                        },
                    ],
                    change,
                    marker,
                    &self.old_lines[index],
                    words,
                );
            }
            _ => {
                let index = line.new.unwrap_or_default();

                self.paint_line(
                    p,
                    cell,
                    &[None, line.new],
                    line.change,
                    "+",
                    self.new_lines.get(index).map_or("", String::as_str),
                    &line.new_words,
                );
            }
        }
    }

    /// Draws the minimap: a mark for every change, the current one full width, and an outline
    /// around what is in view.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    fn paint_minimap(&self, p: &mut dyn Painter) {
        let map = self.minimap_rect();
        let total = self.rows.len();

        p.fill_rect(map, Color::WHITE);
        p.fill_rect(Rect::new(map.x, map.y, 1, map.h), INK);

        if total == 0 || map.h == 0 {
            return;
        }

        let y_of = |row: usize| map.y + (row as u64 * u64::from(map.h) / total as u64) as i32;

        for (n, range) in self.changes.iter().enumerate() {
            let top = y_of(range.start);
            let height = (y_of(range.end) - top).max(2) as u32;
            let (x, width) = if self.current == Some(n) {
                (map.x + 1, map.w.saturating_sub(1))
            } else {
                (map.x + 3, map.w.saturating_sub(5))
            };

            p.fill_rect(Rect::new(x, top, width, height), INK);
        }

        let first = self.first_visible();
        let last = (first + self.visible_rows()).min(total);

        if first > 0 || last < total {
            let top = y_of(first);
            let height = (y_of(last) - top).max(3) as u32;

            paint::border_rect(
                p,
                Rect::new(map.x + 1, top, map.w.saturating_sub(1), height),
                Color::GRAY,
                1,
            );
        }
    }
}

impl Widget for DiffView {
    /// Returns the view's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the view's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the view to a screen reader.
    ///
    /// # Returns
    ///
    /// A group named "Comparison" whose value says how many changes there are and which is
    /// current, such as `Change 2 of 5`.
    fn accessibility(&self) -> AccessInfo {
        let value = match (self.current, self.changes.len()) {
            (_, 0) => "No differences".to_string(),
            (Some(c), n) => format!("Change {} of {n}", c + 1),
            (None, 1) => "1 change".to_string(),
            (None, n) => format!("{n} changes"),
        };

        AccessInfo::of(self, Role::Group)
            .with_literal_name("Comparison")
            .with_value(value)
    }

    /// Draws the comparison flat: white, a one-pixel frame, a gray header with the titles, the
    /// rows in view with their marks, the minimap, and the bar of the current change.  Only the
    /// rows in view are drawn.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the view.
    fn paint(&self, p: &mut dyn Painter) {
        let small = TextStyle::new(self.small.clone(), SOFT, TextJustify::Left);

        self.digit_width.set(p.text_width(&small, "0").max(1));
        paint::fill(p, Color::WHITE);

        let body = self.body();
        let (left, right) = self.panes();
        let first = self.first_visible();
        let last = (first + self.visible_rows()).min(self.rows.len());
        let current = self.current.and_then(|c| self.changes.get(c)).cloned();

        p.clip(Some(body));

        for n in first..last {
            let row = self.rows[n];
            let y = body.y + ((n - first) as u32 * ROW_HEIGHT) as i32;

            match self.mode {
                DiffMode::SideBySide => {
                    for (pane, old) in [(left, true), (right, false)] {
                        let cell = Rect::new(pane.x, y, pane.w, ROW_HEIGHT);

                        p.clip(Some(cell));
                        self.paint_side(p, cell, row, old);
                    }
                }
                DiffMode::Inline => {
                    let cell = Rect::new(left.x, y, left.w, ROW_HEIGHT);

                    p.clip(Some(cell));
                    self.paint_inline(p, cell, row);
                }
            }

            p.clip(Some(body));

            if current.as_ref().is_some_and(|range| range.contains(&n))
                && self.row_change(row) != Change::Same
            {
                for pane in [left, right] {
                    p.fill_rect(Rect::new(pane.x, y, CURRENT_BAR, ROW_HEIGHT), INK);
                }
            }
        }

        p.clip(None);
        self.paint_header(p);

        if self.mode == DiffMode::SideBySide {
            p.fill_rect(
                Rect::new(right.x - 1, FRAME as i32, 1, body.h + HEADER_HEIGHT),
                INK,
            );
        }

        self.paint_minimap(p);
        paint::border(p, self.get_size(), INK, FRAME as u8);
    }

    /// Handles clicks on the rows and the minimap, the wheel, and, while focused, the keyboard.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Posts [`ChangeReached`] and [`EntryActivated`], and gives the view's position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events the view used.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                count,
            } if *id == self.get_id() => {
                let origin = ctx.origin();
                let at = point(position.x - origin.x, position.y - origin.y);

                self.press(at, *count, ctx);
                Propagation::Stop
            }
            Event::Scrolled { precise, .. } => {
                self.wheel += -precise.y * WHEEL_ROWS;

                let whole = self.wheel.trunc();

                self.wheel -= whole;

                if whole != 0.0 && self.scroll_by(whole as i64) {
                    self.scroll_moved = false;
                    Propagation::Stop
                } else {
                    Propagation::Continue
                }
            }
            Event::KeyPressed { key, modifiers, .. } => self.key(*key, *modifiers, ctx),
            _ => Propagation::Continue,
        }
    }

    /// Returns the view as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the view as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for DiffView {
    /// Creates the scroll bar part.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        parts.add("scroll", ScrollBar::vertical());
    }

    /// Returns the parts.
    ///
    /// # Returns
    ///
    /// The part list: only `"scroll"`.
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

    /// Places the scroll bar along the right edge, as tall as the view so its border shares the
    /// frame's top, right, and bottom edges.
    ///
    /// # Returns
    ///
    /// The scroll bar and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let frame = self.get_size();

        self.parts
            .get("scroll")
            .map(|id| {
                let x = frame.w.saturating_sub(DEFAULT_THICKNESS) as i32;

                (id, Rect::new(x, 0, DEFAULT_THICKNESS, frame.h))
            })
            .into_iter()
            .collect()
    }

    /// Notes that the user moved the scroll bar.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Not used.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if matches!(event, Event::ValueChanged { .. }) && self.parts.name_of(part) == Some("scroll")
        {
            self.scroll_moved = true;
            self.request_arrange_parts();
        }
    }

    /// Follows the scroll bar if the user moved it, then sets the scroll bar's thumb to what is
    /// in view.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the scroll bar.
    /// * `_ctx` - Not used.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        let Some(id) = self.parts.get("scroll") else {
            return;
        };
        let max = self.max_top();

        if std::mem::take(&mut self.scroll_moved)
            && let Some(bar) = cache.get_as::<ScrollBar>(id)
        {
            self.top = ((bar.get_value() * max as f64).round() as usize).min(max);
            self.set_invalidated(true);
        }

        let top = self.first_visible();
        let len = self.rows.len().max(1) as f64;
        let visible = self.visible_rows() as f64;

        if let Some(bar) = cache.get_as_mut::<ScrollBar>(id) {
            bar.set_proportion(visible, len);

            if max == 0 {
                bar.set_step(0.0);
                bar.set_value(0.0);
            } else {
                bar.set_step(1.0 / max as f64);

                if (bar.get_value() * max as f64).round() as usize != top {
                    bar.set_value(top as f64 / max as f64);
                }
            }
        }
    }
}

/// Callbacks for diff view events, registered by view ID.
pub trait DiffViewCallbacks<S> {
    /// Registers a callback that runs each time the user reaches a change with the keyboard or
    /// the mouse.
    ///
    /// # Arguments
    ///
    /// * `id` - The view.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the view's ID, the
    ///   change (from 0), and how many changes there are.
    fn on_change_reached<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize, usize) + 'static;

    /// Registers a callback that runs each time a folder entry is activated.
    ///
    /// # Arguments
    ///
    /// * `id` - The view.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the view's ID, the
    ///   entry's path, and how it differs.
    fn on_entry_activate<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &str, Change) + 'static;
}

impl<S: 'static> DiffViewCallbacks<S> for Engine<S> {
    /// See [`DiffViewCallbacks::on_change_reached`].
    ///
    /// # Arguments
    ///
    /// * `id` - The view.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the view's ID, the
    ///   change, and how many changes there are.
    fn on_change_reached<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize, usize) + 'static,
    {
        self.on_custom::<ChangeReached, _>(move |state, ui, _source, reached| {
            if reached.id == id {
                callback(state, ui, id, reached.change, reached.count);
            }
        });
    }

    /// See [`DiffViewCallbacks::on_entry_activate`].
    ///
    /// # Arguments
    ///
    /// * `id` - The view.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the view's ID, the
    ///   entry's path, and how it differs.
    fn on_entry_activate<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &str, Change) + 'static,
    {
        self.on_custom::<EntryActivated, _>(move |state, ui, _source, activated| {
            if activated.id == id {
                callback(state, ui, id, &activated.path, activated.change);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mockup's two versions of a file.
    const OLD: &str = "fn main() {\n    let total = price * 2;\n    log(total);\n    done();\n}\n";
    /// The new version.
    const NEW: &str = "fn main() {\n    let total = price * count;\n    done();\n    exit(0);\n}\n";

    /// Returns each row as its side and change.
    fn rows(view: &DiffView) -> Vec<(Side, Change)> {
        view.rows
            .iter()
            .map(|&row| (row.side, view.row_change(row)))
            .collect()
    }

    #[test]
    fn side_by_side_rows_pair_the_lines() {
        let view = DiffView::new().texts(OLD, NEW);

        assert_eq!(
            rows(&view),
            [
                (Side::Both, Change::Same),
                (Side::Both, Change::Changed),
                (Side::Both, Change::Removed),
                (Side::Both, Change::Same),
                (Side::Both, Change::Added),
                (Side::Both, Change::Same),
            ]
        );
        assert_eq!(view.change_count(), 2);
        assert_eq!(view.change_rows(0), Some(1..3));
    }

    #[test]
    fn inline_rows_show_a_changed_line_twice() {
        let view = DiffView::new().mode(DiffMode::Inline).texts(OLD, NEW);

        assert_eq!(
            rows(&view),
            [
                (Side::Both, Change::Same),
                (Side::Old, Change::Changed),
                (Side::New, Change::Changed),
                (Side::Old, Change::Removed),
                (Side::Both, Change::Same),
                (Side::New, Change::Added),
                (Side::Both, Change::Same),
            ]
        );
        assert_eq!(view.change_rows(0), Some(1..4));
        assert_eq!(view.change_rows(1), Some(5..6));
    }

    #[test]
    fn a_row_knows_its_change() {
        let view = DiffView::new().texts(OLD, NEW);

        assert_eq!(view.change_of(0), None);
        assert_eq!(view.change_of(1), Some(0));
        assert_eq!(view.change_of(2), Some(0));
        assert_eq!(view.change_of(4), Some(1));
        assert_eq!(view.change_of(9), None);
    }

    #[test]
    fn switching_modes_keeps_the_current_change() {
        let mut view = DiffView::new().texts(OLD, NEW);

        assert!(view.go_to_change(1));
        view.set_mode(DiffMode::Inline);

        assert_eq!(view.current_change(), Some(1));
        assert_eq!(view.change_rows(1), Some(5..6));
    }

    #[test]
    fn folder_changes_hold_what_a_new_folder_holds() {
        let mut view = DiffView::new();

        view.set_folder_items(
            &[
                FolderItem::file("a.txt", 1),
                FolderItem::file("src/x.rs", 1),
            ],
            &[
                FolderItem::file("a.txt", 2),
                FolderItem::file("src/x.rs", 1),
                FolderItem::file("src/y.rs", 1),
                FolderItem::file("tests/t.rs", 1),
            ],
        );

        // a.txt, src, src/x.rs, src/y.rs, tests, tests/t.rs
        assert_eq!(view.change_count(), 3);
        assert_eq!(view.change_rows(0), Some(0..1));
        assert_eq!(view.change_rows(1), Some(3..4));
        assert_eq!(view.change_rows(2), Some(4..6));
    }

    #[test]
    fn modes_are_found_by_name() {
        assert_eq!(DiffMode::from_name("inline"), Some(DiffMode::Inline));
        assert_eq!(
            DiffMode::from_name("side_by_side"),
            Some(DiffMode::SideBySide)
        );
        assert_eq!(DiffMode::from_name("split"), None);
    }
}
