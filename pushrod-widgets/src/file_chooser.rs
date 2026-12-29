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

//! # File Chooser
//!
//! A modal dialog for choosing a file to open, a name to save under, or a folder, drawn by
//! Pushrod so it looks the same on every platform.  An application may opt in to the operating system's own
//! dialogs instead (see [Native dialogs](#native-dialogs)).
//!
//! [`FileChooserExt::file_chooser`] builds a [`FileChooser`] from existing `Widget`s, centers it
//! in the window, and opens it as a modal dialog ([`Ui::open_modal`]).  When it closes it is
//! removed from the window and the completion closure runs with `Some(path)` for the default
//! button (`Open`, `Save`, or `Choose`) or `None` for `Cancel`.
//!
//! ```text
//!  +---------------------- Open ----------------------+
//!  | Folder: [/home/user/projects                   ] |
//!  | Filter: [*.rs      ] [*.md] [*]                  |
//!  | +----------------------------------------------+ |
//!  | | ..                                           | |
//!  | | src/                                         | |
//!  | | main.rs                                      | |
//!  | +----------------------------------------------+ |
//!  | Name:   [main.rs                               ] |
//!  | [New Folder]                   [[Open]] [Cancel] |
//!  +--------------------------------------------------+
//! ```
//!
//! ```mermaid
//! flowchart TD
//!     A[Default button, Return, or a double-click in the list] --> F{Folder field edited?}
//!     F -->|yes| N[Go to that folder]
//!     F -->|no| D{Is the choice a folder?}
//!     D -->|yes| N
//!     D -->|no| M{Mode}
//!     M -->|Open, file exists| R["Close: Some(path)"]
//!     M -->|Open, no such file| S[Stay open]
//!     M -->|Save, name not empty| R
//!     C[Cancel or Escape] --> X[Close: None]
//! ```
//!
//! # Using it
//!
//! * **Folder**: type a folder and press Return to go there.
//! * **Filter**: patterns with `*` and `?`, separated by commas (`*.png, *.bmp`); the list
//!   follows as it is typed.  Folders are always listed.
//! * **The list**: `..` goes up, a name ending in `/` is a folder.  Selecting a file puts its
//!   name in the Name field; a double-click (or Return) opens a folder or chooses a file.
//! * **Name**: the file to open, or the name to save under.  It may also be a folder or a whole
//!   path.
//! * **Return** presses the default button; **Escape** cancels.
//!
//! # Choosing a folder
//!
//! [`FileChooserMode::Folder`] lists folders only, and the Filter field does nothing.  `Choose`
//! takes the folder named in the Name field (selecting a row puts its name there), or the folder
//! being listed while that field is empty.  A double-click still enters a folder.
//!
//! # Parts
//!
//! Every piece is an ordinary part ([`FileChooserParts`]) that can be retrieved and restyled:
//! `folder`, `filter` and `name` are `TextField`s, `list` is a `ListView`, and each of
//! `button:N` is a `Button`.  The `title` and the `folder_label`, `filter_label` and
//! `name_label` are `Text`s, and each `filter_choice:N` is a `Button`.
//! [`FileChooser::add_button`] adds a button at the lower left (for example `New Folder`), and
//! [`FileChooser::add_filter_choice`] adds a button beside the Filter field that puts its
//! pattern in the field.
//!
//! # Native dialogs
//!
//! With `engine.set_file_chooser_style(FileChooserStyle::NativeWhereAvailable)` (see
//! [`pushrod::file_dialog`]), `ui.file_chooser(..)` shows the system's Open or Save dialog on
//! Windows and macOS, with the same folder, filter, and completion closure.  Every other system,
//! and every backend without native dialogs, still shows Pushrod's chooser.
//! [`FileChooserMode::Folder`] always shows Pushrod's chooser.
//!
//! The parts belong to Pushrod's chooser: while a native dialog is shown they exist but are
//! hidden, so restyling them, [`FileChooser::add_button`], and
//! [`FileChooser::add_filter_choice`] have no visible effect.  They show if the native dialog
//! can't open and Pushrod's chooser takes its place.

pub mod listing;

use crate::alert::set_flag;
use crate::button::{Button, default_button_bounds};
use crate::list_view::{ListView, VecModel};
use crate::strings;
use crate::text::Text;
use crate::text_field::TextField;
use crate::theme::theme;
use listing::{Entry, PARENT, list_folder, patterns};
use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder, TypedParts};
use pushrod::engine::Ui;
use pushrod::error::{Error, Result};
use pushrod::event::{EngineEvent, Event, EventCtx};
use pushrod::file_dialog::{FileChooserStyle, FileDialog, FileDialogAnswer};
use pushrod::geometry::{Rect, point, size};
use pushrod::input::MouseButton;
use pushrod::locale::Locale;
use pushrod::paint::{self, Painter, TextJustify};
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};
use std::path::{Path, PathBuf};

/// The dialog's background color in the classic theme.  The dialog is built with the current
/// theme's [`surface`](crate::theme::Theme::surface) color.
pub const CHOOSER_COLOR: Color = Color::RGB(236, 236, 236);

/// The dialog's width, in pixels.
pub const WIDTH: u32 = 450;

/// The dialog's height, in pixels.
pub const HEIGHT: u32 = 310;

/// The height of the title strip, in pixels.
pub const TITLE_HEIGHT: u32 = 24;

/// The width of each button in the bottom row, in pixels.
pub const BUTTON_WIDTH: u32 = 90;

/// The height of each button in the bottom row, in pixels.
pub const BUTTON_HEIGHT: u32 = 26;

/// How many rows of the list show at once.
pub const VISIBLE_ROWS: u32 = 6;

/// The space between the dialog's edge and its contents, in pixels.
const MARGIN: i32 = 16;

/// The width of the `Folder:`, `Filter:` and `Name:` labels, in pixels.
const LABEL_WIDTH: u32 = 62;

/// The height of a text field, in pixels.
const FIELD_HEIGHT: u32 = 22;

/// The room a text field leaves around its edit area for the focus ring.
const FIELD_RING: i32 = 2;

/// The width of the Folder and Name fields, in pixels.
const WIDE_FIELD: u32 = 360;

/// The width of the Filter field, in pixels.
const FILTER_FIELD: u32 = 120;

/// The top of the Folder row, in pixels from the dialog's top.
const FOLDER_Y: i32 = 34;

/// The top of the Filter row.
const FILTER_Y: i32 = 64;

/// The top of the list.
const LIST_Y: i32 = 98;

/// The height of a list row, in pixels.
const ROW_HEIGHT: u32 = 20;

/// The top of the Name row.
const NAME_Y: i32 = 228;

/// The top of the bottom row of buttons.
const BUTTON_Y: i32 = 270;

/// The space between two buttons in the bottom row, in pixels.
const BUTTON_GAP: u32 = 14;

/// The space between the Filter field and its choices, and between two choices, in pixels.
const CHOICE_GAP: u32 = 6;

/// The widest a filter choice gets, in pixels.
const CHOICE_WIDTH: u32 = 70;

/// The list of parts that holds the bottom row's buttons (`"button:0"`, `"button:1"`, ...).
const BUTTON_LIST: &str = "button";

/// The list of parts that holds the filter choices (`"filter_choice:0"`, ...).
const CHOICE_LIST: &str = "filter_choice";

/// What a file chooser is for; it picks the title and the default button's label, and whether
/// the chosen file has to exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum FileChooserMode {
    /// Choose an existing file.
    #[default]
    Open,
    /// Choose a name to save under; the file need not exist.
    Save,
    /// Choose an existing folder.
    Folder,
}

impl FileChooserMode {
    /// Returns the dialog's title, which is also the default button's label, in the current
    /// locale's language (see [`strings`]).
    ///
    /// # Returns
    ///
    /// `Open`, `Save`, or `Choose` in English; `Öffnen`, `Speichern`, or `Wählen` in German.
    pub fn title(self) -> String {
        strings::text(match self {
            FileChooserMode::Open => strings::OPEN,
            FileChooserMode::Save => strings::SAVE,
            FileChooserMode::Folder => strings::CHOOSE,
        })
    }
}

/// The parts showing Pushrod's own text, and the keys of their strings.  The default button
/// takes the mode's title instead.
const LABELS: [(&str, &str); 4] = [
    ("folder_label", strings::FILE_CHOOSER_FOLDER),
    ("filter_label", strings::FILE_CHOOSER_FILTER),
    ("name_label", strings::FILE_CHOOSER_NAME),
    ("button:1", strings::CANCEL),
];

/// A file chooser's parts, by role.
///
/// ```rust
/// use pushrod::cache::WidgetCache;
/// use pushrod::composite::TypedParts;
/// use pushrod::geometry::size;
/// use pushrod::root_widget::RootWidget;
/// use pushrod_widgets::file_chooser::{FileChooser, FileChooserMode};
///
/// let mut cache = WidgetCache::new();
/// cache.add(Box::new(RootWidget::new(size(640, 480))));
///
/// let chooser = cache.add(Box::new(FileChooser::new(FileChooserMode::Open, ".")));
/// let parts = cache.get_as::<FileChooser>(chooser).unwrap().typed_parts();
///
/// assert_eq!(parts.buttons.len(), 2);
/// assert_eq!(cache.part(chooser, "name"), Some(parts.name));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct FileChooserParts {
    /// The Folder field: a `TextField` holding the folder being listed.
    pub folder: WidgetId,
    /// The Filter field: a `TextField` holding the patterns files must match.
    pub filter: WidgetId,
    /// The file list: a `ListView` over a `VecModel`.
    pub list: WidgetId,
    /// The Name field: a `TextField` holding the chosen name.
    pub name: WidgetId,
    /// The bottom row's buttons, each a `Button`: the default button (`Open` or `Save`), then
    /// `Cancel`, then the ones added with [`FileChooser::add_button`].
    pub buttons: Vec<WidgetId>,
}

/// Something a part asked for, kept until the chooser can reach the other parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    /// The list's selection changed.
    Selected,
    /// A row was double-clicked, or Return was pressed in the list.
    RowActivated,
    /// The default button was chosen.
    Accept,
    /// The Filter field's text changed, or the application asked for the folder to be read
    /// again.
    Refilter,
    /// The filter choice with this index was clicked.
    Choice(usize),
}

/// A modal file chooser built from parts: three text fields, a list, and buttons.
///
/// Usually opened with [`FileChooserExt::file_chooser`], which also centers it, opens it as a
/// modal dialog, and removes it once it is closed.  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod::widget::Widget;
/// use pushrod_widgets::file_chooser::{FileChooser, FileChooserMode, HEIGHT, WIDTH};
///
/// let chooser = FileChooser::new(FileChooserMode::Save, ".")
///     .filter("*.txt")
///     .name("notes.txt");
///
/// assert_eq!(chooser.get_size().w, WIDTH);
/// assert_eq!(chooser.get_size().h, HEIGHT);
/// assert_eq!(chooser.mode(), FileChooserMode::Save);
/// ```
#[derive(Debug)]
pub struct FileChooser {
    core: WidgetCore,
    parts: PartList,
    mode: FileChooserMode,
    folder: PathBuf,
    filter: String,
    name: String,
    entries: Vec<Entry>,
    choices: Vec<String>,
    requests: Vec<Request>,
    listed: bool,
    result: Option<PathBuf>,
    /// Whether the locale changed, so the parts showing Pushrod's own text are written again.
    relabel: bool,
    /// Whether the operating system's dialog is shown in the chooser's place.  Until the chooser
    /// is shown after all, it doesn't read the folder: on macOS that could ask the user for
    /// permission.
    replaced: bool,
}

impl Widget for FileChooser {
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

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A dialog named by its title, described by the folder it lists.
    fn accessibility(&self) -> AccessInfo {
        let mut info = AccessInfo::of(self, Role::Dialog).with_name(&self.mode.title());

        info.description = self.folder.display().to_string();
        info
    }

    /// Fills the dialog, draws the white title strip with a line under it, and frames the
    /// dialog; the parts draw themselves on top.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the chooser.
    fn paint(&self, p: &mut dyn Painter) {
        let area = self.get_size();
        let style = self.style();
        let frame = style.border_color.unwrap_or(theme().border);

        paint::fill(p, style.background.unwrap_or(self.get_color()));
        p.fill_rect(Rect::new(0, 0, area.w, TITLE_HEIGHT), theme().background);
        p.line(
            point(0, TITLE_HEIGHT as i32 - 1),
            point(area.w as i32 - 1, TITLE_HEIGHT as i32 - 1),
            frame,
        );
        paint::border(p, area, frame, 1);
    }

    /// Notes that the parts showing Pushrod's own text must be written again in the new
    /// language, which [`sync_parts`](Composite::sync_parts) does.
    ///
    /// # Arguments
    ///
    /// * `_old` - Unused; the text is always written in the current locale.
    fn locale_changed(&mut self, _old: &Locale) {
        self.relabel = true;
        self.request_arrange_parts();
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

impl Composite for FileChooser {
    /// Creates the title, the three labelled fields, the list, and the two buttons.  The
    /// default button answers Return; `Cancel` answers Escape and dismisses the dialog.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut title = Text::new(self.mode.title()).justify(TextJustify::Center);

        title.set_color(theme().background);
        parts.add("title", title);

        for (name, key) in &LABELS[..3] {
            let mut label = Text::new(strings::text(key));

            label.set_color(self.get_color());
            parts.add(*name, label);
        }

        // Added in Tab order: folder, filter, list, name, then the buttons.
        let folder = self.folder.display().to_string();

        parts.add("folder", TextField::new().with_text(&folder));
        parts.add("filter", TextField::new().with_text(&self.filter));
        parts.add(
            "list",
            ListView::new(VecModel::new(Vec::<String>::new())).row_height(ROW_HEIGHT),
        );
        parts.add("name", TextField::new().with_text(&self.name));
        parts.add(
            format!("{BUTTON_LIST}:0"),
            Button::new(self.mode.title()).default_action(),
        );
        parts.add(
            format!("{BUTTON_LIST}:1"),
            Button::new(strings::text(strings::CANCEL))
                .dismisses_dialog()
                .cancel_action(),
        );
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

    /// Notes what a part asked for; [`sync_parts`](Composite::sync_parts) acts on it, because
    /// only there can the chooser reach its other parts.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused; the chooser emits nothing of its own here.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        let clicked = matches!(
            event,
            Event::Clicked {
                button: MouseButton::Left,
                ..
            }
        );
        let is = |name: &str| self.parts.get(name) == Some(part);
        let request = match event {
            Event::SelectionChanged { .. } if is("list") => Request::Selected,
            Event::Activated { .. } if is("list") => Request::RowActivated,
            Event::TextChanged { .. } if is("filter") => Request::Refilter,
            _ if clicked && self.parts.list(BUTTON_LIST).first() == Some(&part) => Request::Accept,
            _ if clicked => {
                let choices = self.parts.list(CHOICE_LIST);

                match choices.iter().position(|&choice| choice == part) {
                    Some(index) => Request::Choice(index),
                    None => return,
                }
            }
            _ => return,
        };

        self.requests.push(request);
        self.request_arrange_parts();
    }

    /// Centers the chooser in the window, lists the folder the first time, and then does what
    /// the parts asked for: follows the selection, enters folders, applies the filter, and
    /// closes the dialog once a file is chosen.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Used to ask for the dialog to be dismissed.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        if self.get_parent() == ROOT_WIDGET_ID
            && let Some(root) = cache.get(ROOT_WIDGET_ID)
        {
            let window = root.get_size();
            let area = self.get_size();
            let origin = point(
                (window.w.saturating_sub(area.w) / 2) as i32,
                (window.h.saturating_sub(area.h) / 2) as i32,
            );

            if self.get_origin() != origin {
                self.set_origin(origin);
            }
        }

        if self.relabel {
            self.relabel = false;
            self.relabel_parts(cache);
        }

        // Shown after all: the operating system's dialog could not open.
        self.replaced &= self.is_hidden();

        if !self.listed && !self.replaced && !self.parts.is_empty() {
            self.listed = true;
            self.refresh(cache);
        }

        for request in std::mem::take(&mut self.requests) {
            match request {
                Request::Selected => self.follow_selection(cache),
                Request::RowActivated => self.activate_row(cache, ctx),
                Request::Accept => self.accept(cache, ctx),
                Request::Refilter => self.refresh(cache),
                Request::Choice(index) => {
                    if let Some(pattern) = self.choices.get(index).cloned() {
                        self.set_field(cache, "filter", &pattern);
                        self.refresh(cache);
                    }
                }
            }
        }
    }

    /// Places the parts as in the design: the title strip, the Folder and Filter rows, the
    /// list, the Name row, and the buttons (the chooser's own at the lower right, added ones at
    /// the lower left).
    ///
    /// # Returns
    ///
    /// Each part's ID and rectangle, relative to the chooser.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let width = self.get_size().w;
        let field_x = MARGIN + LABEL_WIDTH as i32;
        let inner = width.saturating_sub(2 * MARGIN as u32);
        let mut placements = Vec::new();
        let mut place = |name: &str, rect: Rect| {
            if let Some(id) = self.parts.get(name) {
                placements.push((id, rect));
            }
        };

        place(
            "title",
            Rect::new(1, 1, width.saturating_sub(2), TITLE_HEIGHT - 2),
        );

        for (label, field, y, field_w) in [
            ("folder_label", "folder", FOLDER_Y, WIDE_FIELD),
            ("filter_label", "filter", FILTER_Y, FILTER_FIELD),
            ("name_label", "name", NAME_Y, WIDE_FIELD),
        ] {
            place(label, Rect::new(MARGIN, y, LABEL_WIDTH, FIELD_HEIGHT));
            // A field insets its edit area to make room for the focus ring, so grow the field
            // to keep the edit area at `FIELD_HEIGHT` and lined up with the label.
            place(
                field,
                Rect::new(
                    field_x - FIELD_RING,
                    y - FIELD_RING,
                    field_w + 2 * FIELD_RING as u32,
                    FIELD_HEIGHT + 2 * FIELD_RING as u32,
                ),
            );
        }

        place(
            "list",
            Rect::new(MARGIN, LIST_Y, inner, VISIBLE_ROWS * ROW_HEIGHT + 2),
        );

        // The filter choices share the space to the right of the Filter field.
        let choices = self.parts.list(CHOICE_LIST);
        let choices_x = field_x + (FILTER_FIELD + CHOICE_GAP) as i32;
        let space = (width as i32 - MARGIN - choices_x).max(0) as u32;
        let count = choices.len().max(1) as u32;
        let choice_w = (space.saturating_sub((count - 1) * CHOICE_GAP) / count).min(CHOICE_WIDTH);

        for (slot, id) in choices.iter().enumerate() {
            let x = choices_x + slot as i32 * (choice_w + CHOICE_GAP) as i32;

            placements.push((*id, Rect::new(x, FILTER_Y, choice_w, FIELD_HEIGHT)));
        }

        let step = (BUTTON_WIDTH + BUTTON_GAP) as i32;
        let right = width as i32 - MARGIN - BUTTON_WIDTH as i32;

        for (slot, id) in self.parts.list(BUTTON_LIST).iter().enumerate() {
            // The default button and Cancel sit at the right; the rest fill in from the left.
            let x = match slot {
                0 => right - step,
                1 => right,
                added => MARGIN + (added as i32 - 2) * step,
            };

            let face = Rect::new(x, BUTTON_Y, BUTTON_WIDTH, BUTTON_HEIGHT);
            // The default button's face fills its slot; its ring reaches outside.
            let rect = if slot == 0 {
                default_button_bounds(face)
            } else {
                face
            };

            placements.push((*id, rect));
        }

        placements
    }
}

impl TypedParts for FileChooser {
    type Parts = FileChooserParts;

    /// Returns the chooser's parts by role.
    ///
    /// # Returns
    ///
    /// The fields, the list, and the buttons; each single part is the chooser's own ID before
    /// the chooser is added to a `WidgetCache`.
    fn typed_parts(&self) -> FileChooserParts {
        let find = |name: &str| self.parts.get(name).unwrap_or(self.get_id());

        FileChooserParts {
            folder: find("folder"),
            filter: find("filter"),
            list: find("list"),
            name: find("name"),
            buttons: self.parts.list(BUTTON_LIST),
        }
    }
}

impl FileChooser {
    /// Creates a file chooser that starts in a folder, with an empty filter (every file is
    /// listed) and an empty name.
    ///
    /// # Arguments
    ///
    /// * `mode` - [`FileChooserMode::Open`], [`FileChooserMode::Save`], or
    ///   [`FileChooserMode::Folder`].
    /// * `start` - The folder to list first.  It is made absolute when it exists; a folder that
    ///   cannot be read lists nothing but `..`.
    ///
    /// # Returns
    ///
    /// The new `FileChooser`, [`WIDTH`] by [`HEIGHT`] pixels.
    pub fn new(mode: FileChooserMode, start: impl AsRef<Path>) -> Self {
        let start = start.as_ref();
        let mut chooser = Self {
            core: WidgetCore::new(point(0, 0), size(WIDTH, HEIGHT)),
            parts: PartList::new(),
            mode,
            folder: std::fs::canonicalize(start).unwrap_or_else(|_| start.to_path_buf()),
            filter: String::new(),
            name: String::new(),
            entries: Vec::new(),
            choices: Vec::new(),
            requests: Vec::new(),
            listed: false,
            result: None,
            relabel: false,
            replaced: false,
        };

        chooser.set_color(theme().surface);
        chooser
    }

    /// Sets the filter the chooser starts with.
    ///
    /// # Arguments
    ///
    /// * `filter` - Patterns separated by commas, such as `*.png, *.bmp`; see
    ///   [`listing::matches_filter`].
    ///
    /// # Returns
    ///
    /// The chooser, for chaining.
    #[must_use]
    pub fn filter(mut self, filter: impl Into<String>) -> Self {
        self.filter = filter.into();
        self
    }

    /// Sets the name the chooser starts with, such as a suggested name to save under.
    ///
    /// # Arguments
    ///
    /// * `name` - The text of the Name field.
    ///
    /// # Returns
    ///
    /// The chooser, for chaining.
    #[must_use]
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// Returns what the chooser is for.
    ///
    /// # Returns
    ///
    /// The mode.
    pub fn mode(&self) -> FileChooserMode {
        self.mode
    }

    /// Returns the folder being listed.
    ///
    /// # Returns
    ///
    /// The folder's path.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Returns the rows of the list, in order.
    ///
    /// # Returns
    ///
    /// The entries last read from the folder.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Returns the patterns added with [`FileChooser::add_filter_choice`], in order.
    ///
    /// # Returns
    ///
    /// The patterns.
    pub fn filter_choices(&self) -> &[String] {
        &self.choices
    }

    /// Returns the chosen path.
    ///
    /// # Returns
    ///
    /// `Some(path)` once the default button has chosen a file; `None` before that and after
    /// `Cancel`.
    pub fn result(&self) -> Option<&Path> {
        self.result.as_deref()
    }

    /// Hides the chooser while the operating system's dialog is shown in its place.
    ///
    /// # Returns
    ///
    /// The chooser, for chaining.
    fn replaced_by_native(mut self) -> Self {
        self.set_hidden(true);
        self.replaced = true;
        self
    }

    /// Adds a button to the bottom row, at the lower left (for example `New Folder`).  It does
    /// not close the dialog; the application acts on its `Clicked` event (for example in
    /// `Engine::on_event`), and calls [`FileChooser::reload`] if it changed the folder.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the chooser.
    /// * `chooser` - The chooser's ID.
    /// * `label` - The button's label.
    ///
    /// # Returns
    ///
    /// The new button's ID.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnknownWidget`] if `chooser` does not exist, or [`Error::Composite`] if
    /// it is not a file chooser.
    pub fn add_button(
        cache: &mut WidgetCache,
        chooser: WidgetId,
        label: impl Into<String>,
    ) -> Result<WidgetId> {
        Self::checked(cache, chooser)?;

        let id = cache.insert_list_part(
            chooser,
            BUTTON_LIST,
            usize::MAX,
            Box::new(Button::new(label)),
        )?;

        cache.arrange_parts(chooser)?;
        Ok(id)
    }

    /// Adds a filter choice: a button beside the Filter field that, when clicked, puts its
    /// pattern in the field and lists the folder again.  The choices share the space to the
    /// right of the field, so each gets narrower as more are added.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the chooser.
    /// * `chooser` - The chooser's ID.
    /// * `pattern` - The filter the choice sets, such as `*.rs`; it is also the button's label.
    ///
    /// # Returns
    ///
    /// The new button's ID.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnknownWidget`] if `chooser` does not exist, or [`Error::Composite`] if
    /// it is not a file chooser.
    pub fn add_filter_choice(
        cache: &mut WidgetCache,
        chooser: WidgetId,
        pattern: impl Into<String>,
    ) -> Result<WidgetId> {
        Self::checked(cache, chooser)?;

        let pattern = pattern.into();
        // A `_` in a pattern is part of the pattern, not a mnemonic marker.
        let label = pattern.replace('_', "__");
        let id = cache.insert_list_part(
            chooser,
            CHOICE_LIST,
            usize::MAX,
            Box::new(Button::new(label)),
        )?;

        if let Some(owner) = cache.get_as_mut::<FileChooser>(chooser) {
            owner.choices.push(pattern);
        }

        cache.arrange_parts(chooser)?;
        Ok(id)
    }

    /// Reads the folder again, for when the application has changed what is in it (for
    /// example after creating a folder from a button added with [`FileChooser::add_button`]).
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the chooser.
    /// * `chooser` - The chooser's ID.
    ///
    /// # Returns
    ///
    /// Nothing on success; the list shows the folder's contents after the next frame.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnknownWidget`] if `chooser` does not exist, or [`Error::Composite`] if
    /// it is not a file chooser.
    pub fn reload(cache: &mut WidgetCache, chooser: WidgetId) -> Result<()> {
        Self::checked(cache, chooser)?;

        if let Some(owner) = cache.get_as_mut::<FileChooser>(chooser) {
            owner.requests.push(Request::Refilter);
            owner.request_arrange_parts();
        }

        Ok(())
    }

    /// Checks that an ID names a file chooser.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache to look in.
    /// * `chooser` - The ID to check.
    ///
    /// # Returns
    ///
    /// The chooser.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnknownWidget`] if there is no such `Widget`, or [`Error::Composite`]
    /// if it is not a file chooser.
    fn checked(cache: &WidgetCache, chooser: WidgetId) -> Result<&FileChooser> {
        cache
            .get(chooser)
            .ok_or(Error::UnknownWidget { id: chooser })?;
        cache
            .get_as::<FileChooser>(chooser)
            .ok_or_else(|| Error::composite(chooser, "is not a file chooser"))
    }

    /// Reads a text field part.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `part` - The part's name.
    ///
    /// # Returns
    ///
    /// The field's text, empty if the part is missing.
    fn field(&self, cache: &WidgetCache, part: &str) -> String {
        self.parts
            .get(part)
            .and_then(|id| cache.get_as::<TextField>(id))
            .map(TextField::text)
            .unwrap_or_default()
    }

    /// Writes the title, the field labels, and the chooser's own buttons again in the current
    /// locale's language.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    fn relabel_parts(&self, cache: &mut WidgetCache) {
        let title = self.mode.title();
        let labels = LABELS
            .iter()
            .map(|(part, key)| (*part, strings::text(key)))
            .chain([("title", title.clone()), ("button:0", title)]);

        for (part, text) in labels {
            let Some(id) = self.parts.get(part) else {
                continue;
            };

            if let Some(label) = cache.get_as_mut::<Text>(id) {
                label.set_text(text);
            } else if let Some(button) = cache.get_as_mut::<Button>(id) {
                button.set_text(text);
            }
        }
    }

    /// Replaces a text field part's text, if it differs.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `part` - The part's name.
    /// * `text` - The new text.
    fn set_field(&self, cache: &mut WidgetCache, part: &str, text: &str) {
        if let Some(field) = self
            .parts
            .get(part)
            .and_then(|id| cache.get_as_mut::<TextField>(id))
            && field.text() != text
        {
            field.set_text(text);
            field.set_invalidated(true);
        }
    }

    /// Returns the entry of the list's selected row.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    ///
    /// # Returns
    ///
    /// The entry, or `None` if no row is selected.
    fn selected_entry(&self, cache: &WidgetCache) -> Option<Entry> {
        let list = cache.get_as::<ListView>(self.parts.get("list")?)?;
        let row = list.selected_rows().first().copied()?;

        self.entries.get(row).cloned()
    }

    /// Reads the folder again with the Filter field's text and shows it: the Folder field gets
    /// the folder's path and the list its entries.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    fn refresh(&mut self, cache: &mut WidgetCache) {
        self.filter = self.field(cache, "filter");
        self.entries = list_folder(&self.folder, &self.filter);

        if self.mode == FileChooserMode::Folder {
            self.entries.retain(|entry| entry.is_dir);
        }
        self.set_field(cache, "folder", &self.folder.display().to_string());

        if let Some(model) = self
            .parts
            .get("list")
            .and_then(|id| cache.get_as_mut::<ListView>(id))
            .and_then(|list| list.model_mut::<VecModel>())
        {
            model.reset(self.entries.iter().map(Entry::label));
        }
    }

    /// Goes to another folder and lists it.  Opening a file starts from an empty name there; a
    /// name to save under is kept.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `folder` - The folder to go to.
    fn navigate(&mut self, cache: &mut WidgetCache, folder: PathBuf) {
        self.folder = std::fs::canonicalize(&folder).unwrap_or(folder);

        if self.mode != FileChooserMode::Save {
            self.set_field(cache, "name", "");
        }

        self.refresh(cache);
    }

    /// Returns the path an entry stands for.
    ///
    /// # Arguments
    ///
    /// * `name` - A name from the list or the Name field: [`PARENT`], a name in the folder, or
    ///   an absolute path.
    ///
    /// # Returns
    ///
    /// The parent folder for [`PARENT`] (the folder itself at the root); otherwise the name
    /// joined to the folder.
    fn resolve(&self, name: &str) -> PathBuf {
        if name == PARENT {
            self.folder
                .parent()
                .map_or_else(|| self.folder.clone(), Path::to_path_buf)
        } else {
            // Joining an absolute path replaces the folder, so a whole path can be typed.
            self.folder.join(name)
        }
    }

    /// Shows the selected row in the Name field.  A file's name always goes there; a folder's
    /// only when opening, so a name typed to save under is not lost by browsing.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    fn follow_selection(&mut self, cache: &mut WidgetCache) {
        let Some(entry) = self.selected_entry(cache) else {
            return;
        };

        if !entry.is_dir || self.mode != FileChooserMode::Save {
            self.set_field(cache, "name", &entry.label());
        }
    }

    /// Acts on a double-click or Return in the list: enters a folder, or chooses a file.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Used to ask for the dialog to be dismissed.
    fn activate_row(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let Some(entry) = self.selected_entry(cache) else {
            return;
        };
        let path = self.resolve(&entry.name);

        if entry.is_dir {
            self.navigate(cache, path);
        } else {
            self.set_field(cache, "name", &entry.name);
            self.finish(cache, ctx, path);
        }
    }

    /// Acts on the default button, in this order: goes to the folder typed in the Folder field
    /// if it was edited; enters the folder the Name field names; otherwise chooses the named
    /// file.  Opening needs a file that exists; saving needs only a name.  Choosing a folder takes
    /// the named folder, or the one listed when no name is given.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Used to ask for the dialog to be dismissed.
    fn accept(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let typed = self.field(cache, "folder");

        if typed != self.folder.display().to_string() {
            let wanted = PathBuf::from(typed.trim());

            if wanted.is_dir() {
                self.navigate(cache, wanted);
            } else {
                // Not a folder: put the real one back.
                self.set_field(cache, "folder", &self.folder.display().to_string());
            }

            return;
        }

        let name = self.field(cache, "name");
        let name = name.trim();

        let folders = self.mode == FileChooserMode::Folder;

        if name.is_empty() {
            if folders {
                self.finish(cache, ctx, self.folder.clone());
            }

            return;
        }

        let path = self.resolve(name.trim_end_matches('/'));

        // `..` is always somewhere to go, not a folder to choose.
        let parent = name.trim_end_matches('/') == PARENT;

        if folders && !parent && path.is_dir() {
            self.finish(cache, ctx, path);
        } else if parent || path.is_dir() {
            self.navigate(cache, path);
        } else if self.mode == FileChooserMode::Save || (!folders && path.is_file()) {
            self.finish(cache, ctx, path);
        }
    }

    /// Records the chosen path and asks for the dialog to be dismissed by the default button.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Used to emit the dismiss request.
    /// * `path` - The chosen path.
    fn finish(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, path: PathBuf) {
        self.result = Some(path);

        if let Some(&button) = self.parts.list(BUTTON_LIST).first() {
            // The default button dismisses only now, so it could enter folders until here.
            set_flag(cache, button, Behavior::DISMISSES_DIALOG, true);
            ctx.emit(Event::Engine(EngineEvent::DialogDismissRequested {
                id: button,
            }));
        }
    }
}

/// A handle to an open file chooser, returned by [`FileChooserExt::file_chooser`].
///
/// It holds the chooser's ID and a copy of its parts, which its methods keep up to date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChooserHandle {
    id: WidgetId,
    parts: FileChooserParts,
}

impl FileChooserHandle {
    /// Returns the chooser's `Widget` ID.
    ///
    /// # Returns
    ///
    /// The ID of the [`FileChooser`].
    pub fn id(&self) -> WidgetId {
        self.id
    }

    /// Returns the chooser's parts, as of the last change made through this handle.
    ///
    /// # Returns
    ///
    /// The [`FileChooserParts`].
    pub fn parts(&self) -> &FileChooserParts {
        &self.parts
    }

    /// Adds a button to the bottom row; see [`FileChooser::add_button`].
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback's [`Ui`].
    /// * `label` - The button's label.
    ///
    /// # Returns
    ///
    /// The new button's ID, or `None` if the chooser has been closed.
    pub fn add_button<S>(&mut self, ui: &mut Ui<S>, label: impl Into<String>) -> Option<WidgetId> {
        let id = FileChooser::add_button(ui.widgets(), self.id, label).ok();

        if let Some(chooser) = ui.get::<FileChooser>(self.id) {
            self.parts = chooser.typed_parts();
        }

        id
    }

    /// Adds a filter choice; see [`FileChooser::add_filter_choice`].
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback's [`Ui`].
    /// * `pattern` - The filter the choice sets.
    ///
    /// # Returns
    ///
    /// The new button's ID, or `None` if the chooser has been closed.
    pub fn add_filter_choice<S>(
        &mut self,
        ui: &mut Ui<S>,
        pattern: impl Into<String>,
    ) -> Option<WidgetId> {
        FileChooser::add_filter_choice(ui.widgets(), self.id, pattern).ok()
    }
}

/// Adds [`file_chooser`](FileChooserExt::file_chooser) to [`Ui`], so any callback can open a
/// file chooser.  It is in the [prelude](crate::prelude).  The trait is sealed: only `Ui`
/// implements it.
pub trait FileChooserExt<S>: crate::sealed::Sealed {
    /// Builds a [`FileChooser`], centers it in the window, and opens it as a modal dialog.
    ///
    /// While it is open nothing else in the window receives input.  When it closes it is removed
    /// from the window, and then `completion` runs once: with `Some(path)` when the default
    /// button (or Return, or a double-click on a file) chose a file, or `None` for `Cancel` or
    /// Escape.  `completion` does not run if the chooser is removed another way.
    ///
    /// If the application chose the native style and the system has a dialog, that is shown
    /// instead, once the current callbacks have returned; see the
    /// [module documentation](self#native-dialogs).  `completion` runs the same way.
    ///
    /// Building and closing it emits the usual engine events: `WidgetAdded` for the chooser and
    /// each part, `PartsArranged`, `ModalOpened`, `FileChooserOpened`, `DialogDismissRequested`,
    /// `ModalClosed`, `WidgetRemoved`, and `FileChooserClosed`.  A native dialog leaves out
    /// `ModalOpened`, `DialogDismissRequested`, and `ModalClosed`.
    ///
    /// # Arguments
    ///
    /// * `mode` - [`FileChooserMode::Open`], [`FileChooserMode::Save`], or
    ///   [`FileChooserMode::Folder`].
    /// * `start` - The folder to list first.
    /// * `filter` - The patterns files must match, such as `*.rs`; empty lists every file.
    /// * `completion` - Runs once with the application state, a [`Ui`], and the chosen path.
    ///
    /// # Returns
    ///
    /// A handle for retrieving and changing the chooser's parts.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::engine::Engine;
    /// use pushrod::geometry::size;
    /// use pushrod_widgets::file_chooser::{FileChooserExt, FileChooserMode};
    /// use std::path::PathBuf;
    ///
    /// let mut engine: Engine<Option<PathBuf>> = Engine::new(size(640, 480), 30);
    ///
    /// engine.on_idle(|_, ui| {
    ///     if ui.widgets().top_modal().is_none() {
    ///         ui.file_chooser(FileChooserMode::Open, ".", "*.rs", |chosen, _ui, path| {
    ///             *chosen = path;
    ///         });
    ///     }
    /// });
    ///
    /// let mut chosen = None;
    /// engine.run_idle(&mut chosen);
    /// assert!(engine.widgets().top_modal().is_some());
    /// ```
    fn file_chooser<F>(
        &mut self,
        mode: FileChooserMode,
        start: impl AsRef<Path>,
        filter: &str,
        completion: F,
    ) -> FileChooserHandle
    where
        F: FnOnce(&mut S, &mut Ui<S>, Option<PathBuf>) + 'static;
}

impl<S> FileChooserExt<S> for Ui<'_, S> {
    /// See [`FileChooserExt::file_chooser`].
    ///
    /// # Arguments
    ///
    /// * `mode` - Open, Save, or Folder.
    /// * `start` - The folder to list first.
    /// * `filter` - The patterns files must match.
    /// * `completion` - Runs once with the chosen path.
    ///
    /// # Returns
    ///
    /// A handle to the chooser.
    fn file_chooser<F>(
        &mut self,
        mode: FileChooserMode,
        start: impl AsRef<Path>,
        filter: &str,
        completion: F,
    ) -> FileChooserHandle
    where
        F: FnOnce(&mut S, &mut Ui<S>, Option<PathBuf>) + 'static,
    {
        let start = start.as_ref();
        let mut widget = FileChooser::new(mode, start).filter(filter);

        if mode != FileChooserMode::Folder
            && self.has_native_file_dialog()
            && self.file_chooser_style() == FileChooserStyle::NativeWhereAvailable
        {
            widget = widget.replaced_by_native();
        }

        // Not the chooser's own folder: Windows' dialogs refuse the `\\?\` paths that
        // `canonicalize` returns.
        let folder = std::path::absolute(start).unwrap_or_else(|_| start.to_path_buf());
        let mut dialog = FileDialog::new(mode == FileChooserMode::Save, folder);

        dialog.patterns = patterns(filter).map(str::to_string).collect();
        dialog.pick_folder = mode == FileChooserMode::Folder;

        let id = self.widgets().add_child(ROOT_WIDGET_ID, Box::new(widget));
        let parts = self
            .get::<FileChooser>(id)
            .map(|chooser| chooser.typed_parts())
            .unwrap_or(FileChooserParts {
                folder: id,
                filter: id,
                list: id,
                name: id,
                buttons: Vec::new(),
            });

        let opened = self.open_file_dialog(id, dialog, move |state, ui, answer| {
            let path = match answer {
                FileDialogAnswer::Native(path) => path,
                // Only the default button carries a result; Cancel leaves it out.
                FileDialogAnswer::Dismissed(by) => ui
                    .get::<FileChooser>(id)
                    .filter(|chooser| chooser.parts.list(BUTTON_LIST).first() == Some(&by))
                    .and_then(|chooser| chooser.result.clone()),
                _ => None,
            };

            // The chooser was built for this one use; it is closed, so take it out of the window.
            let _ = ui.widgets().remove(id);

            completion(state, ui, path);
        });

        // A freshly added child of the root can always be opened; if that ever changes, do not
        // leave a chooser in the window that nothing can dismiss.
        if opened.is_err() {
            // The widget may already have been removed; there is nothing left to clean up.
            let _ = self.widgets().remove(id);
        }

        FileChooserHandle { id, parts }
    }
}
