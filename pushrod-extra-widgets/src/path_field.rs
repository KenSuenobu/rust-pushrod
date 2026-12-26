// Path Field Widget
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

//! # Path field
//!
//! A text field for the path of a file or folder, with a button that browses for it.
//!
//! ```text
//!   ┌──────────────────────┐ ┌─────┐
//!   │ /home/user/projects  │ │ ... │
//!   └──────────────────────┘ └─────┘
//!    Folder not found
//! ```
//!
//! [`PathField`] is a [`Composite`] of a [`TextField`] (the `field` part) and a [`Button`]
//! (`button`).  The path is typed, chosen in a [`FileChooser`], or dropped on the widget.
//!
//! # Mouse and keyboard
//!
//! | Input | What happens |
//! |---|---|
//! | Type in the field | the path changes with each character |
//! | Press the button | opens Pushrod's file chooser at the current path |
//! | Drop a file or folder on the widget | takes the first one that suits the [`PathKind`] |
//!
//! The chooser is Pushrod's own, also when the application has chosen the system's dialogs.
//! With [`PathField::completion`], typing at the end of the path fills in the rest of the first
//! name that matches, selected, so that typing on replaces it.  With [`PathField::must_exist`],
//! a line under the field says when there is nothing at the path; it needs a field at least 44
//! pixels high.
//!
//! # Events
//!
//! When the user changes the path, the field emits `ValueChanged`, for
//! `Engine::on_value_change`, and posts [`PathChanged`], whose callback
//! ([`PathFieldCallbacks::on_path_change`]) gets the path.  Changing the path from code emits
//! nothing.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Idle
//!     Idle --> Idle: type or drop a path (PathChanged)
//!     Idle --> Browsing: button
//!     Browsing --> Idle: choose (PathChanged)
//!     Browsing --> Idle: cancel
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::path_field::{PathField, PathFieldCallbacks, PathKind};
//! use std::path::{Path, PathBuf};
//!
//! let mut engine: Engine<PathBuf> = Engine::new(size(320, 120), 30);
//! let folder = engine.add_widget(PathField::new().kind(PathKind::Folder).path("projects"));
//!
//! engine.on_path_change(folder, |chosen, _ui, _id, path| *chosen = path);
//!
//! let field = engine.widgets().get_as::<PathField>(folder).unwrap();
//!
//! assert_eq!(field.get_path(), Path::new("projects"));
//! ```

use std::path::{Path, PathBuf, is_separator};

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::dnd::DropTarget;
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{
    EngineEvent, Event, EventCtx, EventKind, EventMask, EventTarget, Propagation,
};
use pushrod::font::Font;
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::input::MouseButton;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_text, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{ROOT_WIDGET_ID, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::file_chooser::listing::{list_folder, matches_filter};
use pushrod_widgets::file_chooser::{FileChooser, FileChooserMode};
use pushrod_widgets::text_field::TextField;

/// The name of the field part.
const FIELD_PART: &str = "field";

/// The name of the button part.
const BUTTON_PART: &str = "button";

/// The size of a path field made by [`PathField::new`]: the mockup's field and button, and the
/// line under them.
const FIELD_SIZE: Size = Size { w: 244, h: 44 };

/// The width of the button, as in the mockup.
const BUTTON_WIDTH: u32 = 30;

/// The height of the field and button when there is room for the line under them.
const ROW_HEIGHT: u32 = 26;

/// The height of the line that says the path is missing.
const MESSAGE_HEIGHT: u32 = 18;

/// The room a text field keeps around its edit area for the focus ring.
const RING: u32 = 2;

/// The size of the message's font.
const MESSAGE_SIZE: u16 = 11;

/// The color of the message.
const DARK: Color = Color::RGBA(90, 90, 90, 255);

/// The text of the message for a missing folder.
const NO_FOLDER: &str = "Folder not found";

/// The text of the message for a missing file.
const NO_FILE: &str = "File not found";

/// The widget's own properties, in the order a form sets them.
pub(crate) const PROPERTY_NAMES: [&str; 5] =
    ["kind", "filters", "must_exist", "completion", "path"];

/// The events a path field emits, for the registry.
pub(crate) const PATH_FIELD_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "ValueChanged",
        "The user typed, chose, or dropped another path.",
        EventKind::ValueChanged,
        &[PayloadField::new("id", "WidgetId")],
    )
    .default_event()
    .with_callback("on_value_change"),
    EventInfo::new(
        "PathChanged",
        "The user typed, chose, or dropped another path.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("path", "PathBuf"),
        ],
    )
    .with_callback("on_path_change"),
];

/// What a [`PathField`] asks for: which chooser its button opens, and what counts as existing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum PathKind {
    /// A file to open.
    #[default]
    Open,
    /// A file to save under.
    Save,
    /// A folder.
    Folder,
}

impl PathKind {
    /// Returns the kind as forms write it.
    fn name(self) -> &'static str {
        match self {
            PathKind::Open => "open",
            PathKind::Save => "save",
            PathKind::Folder => "folder",
        }
    }

    /// Reads a kind written as [`PathKind::name`] writes it.
    fn from_name(name: &str) -> Option<Self> {
        [PathKind::Open, PathKind::Save, PathKind::Folder]
            .into_iter()
            .find(|kind| kind.name() == name)
    }

    /// Returns the chooser's mode for this kind.
    fn mode(self) -> FileChooserMode {
        match self {
            PathKind::Open => FileChooserMode::Open,
            PathKind::Save => FileChooserMode::Save,
            PathKind::Folder => FileChooserMode::Folder,
        }
    }
}

/// Payload of the custom event posted when the user changes a path field's path.  Receive it
/// with [`PathFieldCallbacks::on_path_change`], or with `Engine::on_custom::<PathChanged, _>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathChanged {
    /// The path field.
    pub id: WidgetId,
    /// The path typed, chosen, or dropped.
    pub path: PathBuf,
}

/// Registers path field callbacks, which get the path, on an [`Engine`].
pub trait PathFieldCallbacks<S> {
    /// Registers a callback that runs each time the user types, chooses, or drops another path.
    ///
    /// # Arguments
    ///
    /// * `id` - The path field.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the field's ID, and
    ///   the path.
    fn on_path_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, PathBuf) + 'static;
}

impl<S: 'static> PathFieldCallbacks<S> for Engine<S> {
    /// See [`PathFieldCallbacks::on_path_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The path field.
    /// * `callback` - The callback.
    fn on_path_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, PathBuf) + 'static,
    {
        self.on_custom::<PathChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.path.clone());
            }
        });
    }
}

/// What a path field has to do the next time its parts are synced (when it can reach them).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Request {
    /// Open the file chooser.
    Browse,
    /// Read the field while the user types.
    Typed,
    /// Take a path dropped on the widget.
    Dropped(Vec<PathBuf>),
}

/// A text field for a file or folder path, with a button that browses for it.  See the
/// [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::path_field::PathField;
///
/// let source = PathField::new()
///     .filters("*.rs, *.toml")
///     .path("Cargo.toml")
///     .must_exist(true);
/// ```
#[derive(Debug)]
pub struct PathField {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The field and the button.
    parts: PartList,
    /// What the path names.
    kind: PathKind,
    /// The path.
    path: PathBuf,
    /// The patterns files must match, separated by commas.
    filters: String,
    /// Whether a path with nothing at it is marked.
    must_exist: bool,
    /// Whether typing completes names.
    completion: bool,
    /// Whether the line under the field says the path is missing.
    missing: bool,
    /// The text as the user last had it, without what completion added.
    typed: String,
    /// The open file chooser.
    chooser: Option<WidgetId>,
    /// What to do at the next sync.
    requests: Vec<Request>,
    /// Whether the field must be written again from the path.
    stale: bool,
    /// Whether the parts have been registered for drops.
    registered: bool,
    /// Whether a drag the field or button accepts is over it.
    drag_over: bool,
}

impl Default for PathField {
    /// The same as [`PathField::new`].
    ///
    /// # Returns
    ///
    /// The new path field.
    fn default() -> Self {
        Self::new()
    }
}

impl PathField {
    /// Creates an empty field for a file to open, 244 by 44 pixels at the upper left-hand corner
    /// of its parent, with no filters, existence check, or completion.
    ///
    /// # Returns
    ///
    /// The new path field.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), FIELD_SIZE);

        // Drags over the parts, the chooser closing, and the field losing the focus.
        core.set_event_mask(EventMask::ENGINE);

        Self {
            core,
            parts: PartList::new(),
            kind: PathKind::default(),
            path: PathBuf::new(),
            filters: String::new(),
            must_exist: false,
            completion: false,
            missing: false,
            typed: String::new(),
            chooser: None,
            requests: Vec::new(),
            stale: true,
            registered: false,
            drag_over: false,
        }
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
    /// The path field, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height, with the button and the line under the field.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels; under 44 there is no room for the missing-path line.
    ///
    /// # Returns
    ///
    /// The path field, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets what the path names.
    ///
    /// # Arguments
    ///
    /// * `kind` - A file to open, a file to save under, or a folder.
    ///
    /// # Returns
    ///
    /// The path field, for chaining.
    #[must_use]
    pub fn kind(mut self, kind: PathKind) -> Self {
        self.kind = kind;
        self.check();
        self
    }

    /// Sets the path to start with.
    ///
    /// # Arguments
    ///
    /// * `path` - The path.
    ///
    /// # Returns
    ///
    /// The path field, for chaining.
    #[must_use]
    pub fn path(mut self, path: impl Into<PathBuf>) -> Self {
        self.set_path(path);
        self
    }

    /// Sets which files the chooser lists and completion offers.  A path typed or dropped is
    /// not held to them.
    ///
    /// # Arguments
    ///
    /// * `filters` - Patterns separated by commas, such as `*.png, *.bmp`; empty for every
    ///   file.
    ///
    /// # Returns
    ///
    /// The path field, for chaining.
    #[must_use]
    pub fn filters(mut self, filters: impl Into<String>) -> Self {
        self.filters = filters.into();
        self
    }

    /// Says whether to mark a path with no file there, or no folder for [`PathKind::Folder`].
    /// An empty path is not marked.
    ///
    /// # Arguments
    ///
    /// * `required` - `true` to mark it.
    ///
    /// # Returns
    ///
    /// The path field, for chaining.
    #[must_use]
    pub fn must_exist(mut self, required: bool) -> Self {
        self.must_exist = required;
        self.check();
        self
    }

    /// Says whether typing fills in the rest of the first name that matches.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to complete names.
    ///
    /// # Returns
    ///
    /// The path field, for chaining.
    #[must_use]
    pub fn completion(mut self, on: bool) -> Self {
        self.completion = on;
        self
    }

    /// Returns the path.
    ///
    /// # Returns
    ///
    /// The path, empty while none was set, typed, chosen, or dropped.
    pub fn get_path(&self) -> &Path {
        &self.path
    }

    /// Sets the path and writes it in the field.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `path` - The path; empty for none.
    pub fn set_path(&mut self, path: impl Into<PathBuf>) {
        self.path = path.into();
        self.typed = self.text();
        // What was typed before this no longer counts.
        self.requests.clear();
        self.stale = true;
        self.check();
        self.request_arrange_parts();
    }

    /// Returns whether the path is marked as missing.  It is looked for when the path changes
    /// and when the field loses the focus.
    ///
    /// # Returns
    ///
    /// `true` with [`PathField::must_exist`] and nothing of the right kind at a path that isn't
    /// empty.
    pub fn is_missing(&self) -> bool {
        self.missing
    }

    /// Outlines the field, or stops.
    fn set_drag_over(&mut self, over: bool) {
        if over != self.drag_over {
            self.drag_over = over;
            self.set_invalidated(true);
        }
    }

    /// Returns the path as the field shows it.
    fn text(&self) -> String {
        self.path.to_string_lossy().into_owned()
    }

    /// Looks for the path again, and repaints if the answer changed.
    fn check(&mut self) {
        let there = match self.kind {
            PathKind::Folder => self.path.is_dir(),
            _ => self.path.is_file(),
        };
        let missing = self.must_exist && !self.path.as_os_str().is_empty() && !there;

        if missing != self.missing {
            self.missing = missing;
            self.set_invalidated(true);
        }
    }

    /// Returns the line that says the path is missing.
    fn message(&self) -> &'static str {
        match self.kind {
            PathKind::Folder => NO_FOLDER,
            _ => NO_FILE,
        }
    }

    /// Returns the height of the field and button.
    fn row_height(&self) -> u32 {
        let height = self.get_size().h;

        if height >= ROW_HEIGHT + MESSAGE_HEIGHT {
            height - MESSAGE_HEIGHT
        } else {
            height
        }
    }

    /// Returns where the field is, mirrored right to left.
    fn field_bounds(&self) -> Rect {
        let width = self.get_size().w.saturating_sub(BUTTON_WIDTH);
        let x = if self.is_rtl() { BUTTON_WIDTH } else { 0 };

        Rect::new(x as i32, 0, width, self.row_height())
    }

    /// Records a request and asks for a sync.
    fn push(&mut self, request: Request) {
        self.requests.push(request);
        self.request_arrange_parts();
    }

    /// Takes a path the user typed, chose, or dropped, and announces it if it is another one.
    fn user_path(&mut self, path: PathBuf, ctx: &mut EventCtx) {
        let changed = self.path != path;

        self.path = path;
        self.check();

        if changed {
            let id = self.get_id();
            let path = self.path.clone();

            ctx.emit(Event::ValueChanged { id });
            ctx.post(EventTarget::ApplicationOnly, PathChanged { id, path });
        }
    }

    /// Writes text in the field.
    fn write_field(&self, cache: &mut WidgetCache, field: WidgetId, text: &str) {
        if let Some(widget) = cache.get_as_mut::<TextField>(field) {
            widget.set_text(text);
            widget.set_invalidated(true);
        }
    }

    /// Reads what the user typed, completing it when asked to.
    fn read_field(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, field: WidgetId) {
        let Some((mut text, caret)) = cache
            .get_as::<TextField>(field)
            .map(|widget| (widget.text(), widget.caret()))
        else {
            return;
        };
        let typed = text.chars().count();
        // Only for characters added at the end, so that deleting never brings a name back.
        let grew = text.len() > self.typed.len() && text.starts_with(&self.typed) && caret == typed;

        self.typed.clone_from(&text);

        if self.completion
            && grew
            && let Some(rest) = completion(&text, self.kind, &self.filters)
        {
            text.push_str(&rest);
            self.write_field(cache, field, &text);

            if let Some(widget) = cache.get_as_mut::<TextField>(field) {
                widget.select(typed..text.chars().count());
            }
        }

        self.user_path(PathBuf::from(text), ctx);
    }

    /// Opens a file chooser at the current path, as a modal dialog.
    fn browse(&mut self, cache: &mut WidgetCache) {
        if self.chooser.is_some() || !self.is_enabled() {
            return;
        }

        let (folder, name) = start_of(&self.path, self.kind);
        let chooser = FileChooser::new(self.kind.mode(), folder)
            .filter(self.filters.clone())
            .name(name);
        let id = cache.add_child(ROOT_WIDGET_ID, Box::new(chooser));

        if cache.open_modal(id).is_ok() {
            self.chooser = Some(id);
        } else {
            // A new child of the root can always be opened; don't leave it behind if not.
            let _ = cache.remove(id);
        }
    }

    /// Takes the closed chooser's answer and removes it.
    fn take_choice(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, field: WidgetId) {
        let Some(chooser) = self.chooser.take() else {
            return;
        };
        let chosen = cache
            .get_as::<FileChooser>(chooser)
            .and_then(|chooser| chooser.result().map(Path::to_path_buf));

        // The chooser may have been removed already.
        let _ = cache.remove(chooser);

        if let Some(path) = chosen {
            self.take(cache, ctx, field, path);
        }
    }

    /// Shows a chosen or dropped path, and announces it.
    fn take(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        field: WidgetId,
        path: PathBuf,
    ) {
        self.typed = path.to_string_lossy().into_owned();
        self.write_field(cache, field, &self.typed);
        self.user_path(path, ctx);
    }

    /// Does one request.
    fn apply(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, request: Request) {
        let Some(field) = self.parts.get(FIELD_PART) else {
            return;
        };

        match request {
            Request::Browse => self.browse(cache),
            Request::Typed => self.read_field(cache, ctx, field),
            Request::Dropped(paths) => {
                let suits = |path: &PathBuf| match self.kind {
                    PathKind::Folder => path.is_dir(),
                    _ => !path.is_dir(),
                };

                if let Some(path) = paths.into_iter().find(suits) {
                    self.take(cache, ctx, field, path);
                }
            }
        }
    }

    /// Passes the enabled state on to the parts, and keeps the button inverted while the
    /// chooser is open.
    fn sync_states(&self, cache: &mut WidgetCache) {
        let enabled = self.is_enabled();

        for name in [FIELD_PART, BUTTON_PART] {
            let Some(part) = self.parts.get(name).and_then(|id| cache.get_mut(id)) else {
                continue;
            };
            let mut state = part.state();

            state.set(VisualState::DISABLED, !enabled);

            if name == BUTTON_PART {
                state.set(VisualState::PRESSED, self.chooser.is_some());
            }

            if state != part.state() {
                part.set_state(state);
            }
        }
    }
}

/// Returns the rest of the first name in the folder typed so far that starts with what follows
/// its last separator.
fn completion(text: &str, kind: PathKind, filters: &str) -> Option<String> {
    let split = text.rfind(is_separator).map_or(0, |at| at + 1);
    let (folder, stem) = text.split_at(split);

    if stem.is_empty() {
        return None;
    }

    let folder = if folder.is_empty() { "." } else { folder };

    list_folder(Path::new(folder), "")
        .into_iter()
        .filter(|entry| {
            // `..` is not a name to complete: a typed `.` may be the start of a hidden one.
            entry.name != ".."
                && (entry.is_dir
                    || (kind != PathKind::Folder && matches_filter(&entry.name, filters)))
        })
        .find_map(|entry| {
            entry
                .name
                .strip_prefix(stem)
                .filter(|rest| !rest.is_empty())
                .map(str::to_string)
        })
}

/// Returns the folder a chooser for a path starts in, and the name it starts with: the path
/// itself when it is a folder, or else the nearest folder above it and its last part.  A folder
/// chooser gets no name, so that choosing takes the folder it lists.
fn start_of(path: &Path, kind: PathKind) -> (PathBuf, String) {
    if path.is_dir() {
        return (path.to_path_buf(), String::new());
    }

    let folder = path
        .ancestors()
        .skip(1)
        .find(|folder| folder.is_dir())
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    let name = path
        .file_name()
        .filter(|_| kind != PathKind::Folder)
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();

    (folder, name)
}

impl Widget for PathField {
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

        list.extend([
            Property::text("kind", self.kind.name().to_string()),
            Property::text("filters", self.filters.clone()),
            Property::bool("must_exist", self.must_exist),
            Property::bool("completion", self.completion),
            Property::text("path", self.text()),
        ]);

        list
    }

    /// Sets a property by name; the widget's own, or else a core property.  `kind` is `open`,
    /// `save`, or `folder`.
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
    /// Returns [`Error::Property`] if there is no such property, it is read only, or the value
    /// is the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "kind" => {
                let kind = PathKind::from_name(expect_text(name, value)?)
                    .ok_or_else(|| Error::property(name, "must be open, save, or folder"))?;

                track(self, |w| {
                    w.kind = kind;
                    w.check();
                })
            }
            "filters" => {
                let filters = expect_text(name, value)?.to_string();

                track(self, |w| w.filters = filters)
            }
            "must_exist" => {
                let required = expect_bool(name, value)?;

                track(self, |w| {
                    w.must_exist = required;
                    w.check();
                })
            }
            "completion" => {
                let on = expect_bool(name, value)?;

                track(self, |w| w.completion = on)
            }
            "path" => {
                let path = expect_text(name, value)?.to_string();

                track(self, |w| w.set_path(path))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A group whose value is the path, described by the missing-path line when it shows.
    fn accessibility(&self) -> AccessInfo {
        let mut info = AccessInfo::of(self, Role::Group).with_value(self.text());

        if self.missing {
            info.description = self.message().to_string();
        }

        info
    }

    /// Fills the background, writes the missing-path line, and outlines the field while
    /// something that can be dropped is over the widget.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the widget.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();

        if self.get_color().a == 0 {
            p.erase_rect(Rect::new(0, 0, bounds.w, bounds.h));
        } else {
            paint::fill(p, self.get_color());
        }

        let field = self.field_bounds();

        if self.drag_over {
            let Rect { x, y, w, h } = field;
            let ink = self.style().border_color.unwrap_or(Color::BLACK);

            for edge in [
                Rect::new(x, y, w, 1),
                Rect::new(x, y + h as i32 - 1, w, 1),
                Rect::new(x, y, 1, h),
                Rect::new(x + w as i32 - 1, y, 1, h),
            ] {
                p.dither_overlay(edge, ink);
            }
        }

        if self.missing && bounds.h >= ROW_HEIGHT + MESSAGE_HEIGHT {
            let style = self.style();
            let font = style.font.as_ref().map_or_else(
                || Font::default().with_size(MESSAGE_SIZE),
                |style| style.font.clone(),
            );
            let justify = if self.is_rtl() {
                TextJustify::Right
            } else {
                TextJustify::Left
            };
            let area = Rect::new(
                field.x + RING as i32,
                field.h as i32,
                field.w.saturating_sub(2 * RING),
                MESSAGE_HEIGHT,
            );

            paint::text(
                p,
                area,
                &TextStyle::new(font, style.foreground.unwrap_or(DARK), justify),
                style.foreground.unwrap_or(DARK),
                self.message(),
                Truncate::End,
            );
        }
    }

    /// Notices a drag over the parts, the chooser closing, and the field losing the focus.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `_ctx` - Unused: the work is done when the parts are synced.
    ///
    /// # Returns
    ///
    /// [`Propagation::Continue`], so the application hears the event too.
    fn handle_event(&mut self, event: &Event, _ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::Engine(EngineEvent::DragMoved { target, .. }) => {
                let over = target.is_some_and(|id| self.parts.name_of(id).is_some());

                self.set_drag_over(over);
            }
            Event::Engine(EngineEvent::DragEnded { .. }) => self.set_drag_over(false),
            Event::Engine(EngineEvent::ModalClosed { root, .. }) if Some(*root) == self.chooser => {
                self.request_arrange_parts();
            }
            // The path may have been made or removed since it was last looked for.
            Event::Engine(EngineEvent::FocusChanged { old: Some(old), .. })
                if Some(*old) == self.parts.get(FIELD_PART) =>
            {
                self.check();
            }
            _ => {}
        }

        Propagation::Continue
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

impl Composite for PathField {
    /// Creates the field and the button.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        parts.add(FIELD_PART, TextField::new());
        parts.add(BUTTON_PART, Button::new("…"));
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

    /// Places the field at the left and the button against the right edge.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let width = self.get_size().w;
        let row = self.row_height();
        let field_width = width.saturating_sub(BUTTON_WIDTH);
        let placements = [
            (FIELD_PART, Rect::new(0, 0, field_width, row)),
            (
                BUTTON_PART,
                Rect::new(
                    field_width as i32,
                    RING as i32,
                    BUTTON_WIDTH,
                    row.saturating_sub(2 * RING),
                ),
            ),
        ];

        placements
            .into_iter()
            .filter_map(|(name, rect)| self.parts.get(name).map(|id| (id, rect)))
            .collect()
    }

    /// Right to left, the button is at the left.
    ///
    /// # Returns
    ///
    /// Always `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Notes that the user typed in the field, clicked the button, or dropped on either.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused: the path is announced when the parts are synced.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if !self.is_enabled() {
            return;
        }

        let request = match (self.parts.name_of(part), event) {
            (Some(FIELD_PART), Event::TextChanged { .. }) => Request::Typed,
            (Some(_), Event::Dropped { payload, .. }) => {
                let paths = payload
                    .get::<Vec<PathBuf>>()
                    .cloned()
                    .or_else(|| payload.get::<PathBuf>().map(|path| vec![path.clone()]));

                match paths {
                    Some(paths) => Request::Dropped(paths),
                    None => return,
                }
            }
            (
                Some(BUTTON_PART),
                Event::Clicked {
                    button: MouseButton::Left,
                    ..
                },
            ) => Request::Browse,
            _ => return,
        };

        self.push(request);
    }

    /// Does what was asked since the last time, and writes the path into the field when it is
    /// out of date.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Emits `ValueChanged` and posts [`PathChanged`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        if !self.registered {
            self.registered = true;

            for part in [FIELD_PART, BUTTON_PART] {
                if let Some(id) = self.parts.get(part) {
                    let target = DropTarget::new()
                        .accepts::<Vec<PathBuf>>()
                        .accepts::<PathBuf>();

                    cache.set_drop_target(id, target);
                }
            }
        }

        if self.stale
            && let Some(field) = self.parts.get(FIELD_PART)
        {
            self.stale = false;
            self.write_field(cache, field, &self.text());
        }

        // Looked for here rather than taken from `ModalClosed`, which a disabled widget misses.
        if let Some(chooser) = self.chooser
            && !cache.open_modals().contains(&chooser)
            && let Some(field) = self.parts.get(FIELD_PART)
        {
            self.take_choice(cache, ctx, field);
        }

        for request in std::mem::take(&mut self.requests) {
            self.apply(cache, ctx, request);
        }

        self.sync_states(cache);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_are_read_as_they_are_written() {
        for kind in [PathKind::Open, PathKind::Save, PathKind::Folder] {
            assert_eq!(PathKind::from_name(kind.name()), Some(kind));
        }

        assert_eq!(PathKind::from_name("Folder"), None);
    }

    #[test]
    fn a_chooser_starts_at_the_path_or_the_nearest_folder_above_it() {
        let here = std::env::current_dir().unwrap();

        let missing = here.join("no-such/notes.txt");

        assert_eq!(
            start_of(&here, PathKind::Open),
            (here.clone(), String::new())
        );
        assert_eq!(
            start_of(&missing, PathKind::Open),
            (here.clone(), "notes.txt".to_string())
        );
        assert_eq!(start_of(&missing, PathKind::Folder), (here, String::new()));
        assert_eq!(start_of(Path::new(""), PathKind::Open).0, Path::new("."));
    }
}
