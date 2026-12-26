// Recent files menu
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

//! # Recent files menu
//!
//! [`RecentFiles`] keeps the list behind an **Open Recent** submenu: the last files opened, the
//! latest first, remembered between runs.  It fills a standard [`Menu`] with one numbered item
//! per file, a separator, and **Clear Menu**.
//!
//! ```text
//!   Open Recent   ▶ ┌──────────────────────────────────┐
//!                   │  1  contacts.prsc                │
//!                   │  2  /home/user/pro…/settings.prsc│
//!                   │  3  old-demo.prsc        (dimmed)│
//!                   │ ──────────────────────────────── │
//!                   │    Clear Menu                    │
//!                   └──────────────────────────────────┘
//! ```
//!
//! `RecentFiles` is a `Widget` that draws nothing.  Add it to the window, put the submenu from
//! [`RecentFiles::menu`] in your menu bar, and tie the two together with
//! [`RecentFilesCallbacks::bind_recent_files`].
//!
//! # The items
//!
//! - An item shows the file's name.  When two files in the list have the same name, those items
//!   show the whole path.  Text longer than 29 characters is shortened in the middle.  If two
//!   items would then read the same, they are cut at the start instead, and if that does not tell
//!   them apart either, they are not shortened.
//! - The first nine items have the mnemonics `1` to `9`, and the tenth `0`.
//! - A file that does not exist is dimmed and cannot be chosen.  It stays in the list, so a file
//!   on a drive that is plugged in again comes back.  Files are looked for again each time a menu
//!   opens.
//! - With no files, the menu holds only a dimmed **Clear Menu**.
//!
//! # Remembering the list
//!
//! Choose one with a builder method; without one the list lasts as long as the window.
//!
//! | Method | Where the list is kept |
//! |---|---|
//! | [`RecentFiles::application`] | `recent-files.txt` in the application's configuration directory |
//! | [`RecentFiles::file`] | a file you name |
//! | [`RecentFiles::store`] | wherever your closure puts it |
//!
//! The file holds one path per line, the latest first.  A path that is not UTF-8, or that has a
//! line break in it, is not written.  A file that cannot be written is logged, not reported.
//!
//! # Events
//!
//! Choosing a file posts [`RecentChosen`]; register a callback with
//! [`RecentFilesCallbacks::on_recent_choose`].  **Clear Menu** empties the list and posts
//! nothing.  Choosing a file does not move it to the top: call [`RecentFiles::add`] once you have
//! opened it.
//!
//! ```mermaid
//! flowchart LR
//!   A[add path] --> L[List, latest first]
//!   L --> M[Submenu rebuilt]
//!   M -->|file chosen| C[RecentChosen]
//!   M -->|Clear Menu| E[List emptied]
//!   C --> O[Application opens the file] --> A
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::recent_files_menu::{RecentFiles, RecentFilesCallbacks};
//! use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};
//!
//! let mut engine: Engine<String> = Engine::new(size(400, 300), 30);
//! let mut recent = RecentFiles::new(10);
//!
//! recent.add("notes.txt");
//!
//! let file = Menu::new("_File").item(MenuItem::new("Open _Recent").submenu(recent.menu()));
//! let bar = engine.add_widget(MenuBar::new().size(400, 24).menu(file));
//! let recent = engine.add_widget(recent);
//!
//! // The File menu's first item opens the submenu.
//! let cache = engine.widgets();
//! let file = cache.get_as::<MenuBar>(bar).unwrap().menus()[0];
//! let item = cache.get_as::<Menu>(file).unwrap().items()[0];
//! let submenu = cache.get_as::<MenuItem>(item).unwrap().submenu_id().unwrap();
//!
//! engine.bind_recent_files(recent, submenu).unwrap();
//! engine.on_recent_choose(recent, |opened, _ui, path| *opened = path.display().to_string());
//! ```

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{EngineEvent, Event, EventCtx, EventKind, EventTarget};
use pushrod::geometry::{Rect, point, size};
use pushrod::paint::{self, Painter, Truncate};
use pushrod::properties::{Property, core_properties, expect_int, set_core_property, track};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::state::state_file_for;
use pushrod::widget::{Widget, WidgetCore, WidgetId};
use pushrod_widgets::menu::{Menu, MenuItem};

/// The name of the list's file inside an application's configuration directory.
const FILE_NAME: &str = "recent-files.txt";

/// The most characters of a file's name or path an item shows, as in the mockup.
const MAX_LABEL: u32 = 29;

/// How many files a list made from a form holds, unless the form says.
pub(crate) const DEFAULT_MAX: usize = 10;

/// The events a recent files menu emits, for the registry.
pub(crate) const RECENT_FILES_EVENTS: &[EventInfo] = &[EventInfo::new(
    "RecentChosen",
    "A file was chosen from the menu.",
    EventKind::Custom,
    &[
        PayloadField::new("id", "WidgetId"),
        PayloadField::new("path", "PathBuf"),
    ],
)
.default_event()
.with_callback("on_recent_choose")];

/// Payload of the custom event posted when a file is chosen from a [`RecentFiles`] menu.
/// Receive it with [`RecentFilesCallbacks::on_recent_choose`], or with
/// `Engine::on_custom::<RecentChosen, _>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentChosen {
    /// The [`RecentFiles`] whose menu it was.
    pub id: WidgetId,
    /// The file chosen.
    pub path: PathBuf,
}

/// Saves the list whenever it changes.
type Save = Box<dyn FnMut(&[PathBuf])>;

/// The list behind an **Open Recent** submenu.  See the [module documentation](self).
pub struct RecentFiles {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// Always empty: the submenu belongs to another menu, not to this `Widget`.
    parts: PartList,
    /// The most files kept.
    max: usize,
    /// The files, the latest first.
    files: Vec<PathBuf>,
    /// Saves the list; `None` if it is not remembered.
    save: Option<Save>,
    /// The submenu filled with the list, once attached.
    submenu: Option<WidgetId>,
    /// Whether the submenu is behind the list.
    stale: bool,
    /// The submenu's file items and the file each stands for.
    items: Vec<(WidgetId, PathBuf)>,
    /// The submenu's Clear Menu item.
    clear_item: Option<WidgetId>,
}

impl fmt::Debug for RecentFiles {
    /// Writes the list and the submenu; the closure that saves has nothing to show.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RecentFiles")
            .field("core", &self.core)
            .field("max", &self.max)
            .field("files", &self.files)
            .field("submenu", &self.submenu)
            .finish_non_exhaustive()
    }
}

impl RecentFiles {
    /// Creates an empty list that is not remembered between runs.
    ///
    /// # Arguments
    ///
    /// * `max` - The most files kept; `0` is treated as `1`.
    ///
    /// # Returns
    ///
    /// The new list.
    pub fn new(max: usize) -> Self {
        let mut recent = Self {
            core: WidgetCore::new(point(0, 0), size(0, 0)),
            parts: PartList::new(),
            max: max.max(1),
            files: Vec::new(),
            save: None,
            submenu: None,
            stale: false,
            items: Vec::new(),
            clear_item: None,
        };

        recent.set_hidden(true);
        recent
    }

    /// Remembers the list in `recent-files.txt` in the application's configuration directory
    /// (see [`state_file_for`]), and loads what is there.  Without a configuration directory,
    /// or with an empty name, nothing is remembered.
    ///
    /// # Arguments
    ///
    /// * `name` - The application's name, such as `"Sample App"`.
    ///
    /// # Returns
    ///
    /// The list, for chaining.
    #[must_use]
    pub fn application(self, name: &str) -> Self {
        match state_file_for(name) {
            Some(state) => self.file(state.with_file_name(FILE_NAME)),
            None => self,
        }
    }

    /// Remembers the list in a file, and loads what is there.  The file and its directory are
    /// made when the list is first saved.
    ///
    /// # Arguments
    ///
    /// * `path` - The file that holds the list.
    ///
    /// # Returns
    ///
    /// The list, for chaining.
    #[must_use]
    pub fn file(self, path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let saved = load(&path);

        self.store(saved, move |files| {
            if let Err(error) = save(&path, files) {
                log::warn!("cannot save recent files to {}: {error}", path.display());
            }
        })
    }

    /// Remembers the list wherever the application likes, such as in its own settings.
    ///
    /// # Arguments
    ///
    /// * `saved` - The files saved last time, the latest first; they replace the list.
    /// * `save` - Called with the whole list, the latest first, each time it changes.
    ///
    /// # Returns
    ///
    /// The list, for chaining.
    #[must_use]
    pub fn store(
        mut self,
        saved: impl IntoIterator<Item = PathBuf>,
        save: impl FnMut(&[PathBuf]) + 'static,
    ) -> Self {
        self.files.clear();

        for path in saved {
            if self.files.len() < self.max && !self.files.contains(&path) {
                self.files.push(path);
            }
        }

        self.save = Some(Box::new(save));
        self.changed_menu();
        self
    }

    /// Puts a file at the top of the list, moving it there if it is listed, drops the oldest
    /// files past the maximum, and saves the list.
    ///
    /// # Arguments
    ///
    /// * `path` - The file; a relative path is made absolute, so it means the same next run.  An
    ///   empty path is ignored.
    pub fn add(&mut self, path: impl AsRef<Path>) {
        let path = path.as_ref();

        if path.as_os_str().is_empty() {
            return;
        }

        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());

        self.files.retain(|file| *file != path);
        self.files.insert(0, path);
        self.files.truncate(self.max);
        self.changed();
    }

    /// Empties the list and saves it, as **Clear Menu** does.
    pub fn clear(&mut self) {
        self.files.clear();
        self.changed();
    }

    /// Returns the files listed.
    ///
    /// # Returns
    ///
    /// The files, the latest first.
    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    /// Makes the submenu for the list as it is now, to give to `MenuItem::submenu`.  Once it is
    /// in a window, [`RecentFiles::attach`] keeps it in step with the list.
    ///
    /// # Returns
    ///
    /// The submenu.
    pub fn menu(&self) -> Menu {
        self.entries()
            .into_iter()
            .fold(Menu::new(""), |menu, (item, _)| menu.item(item))
    }

    /// Keeps a submenu filled with the list, from now until the window closes.
    ///
    /// Most applications call [`RecentFilesCallbacks::bind_recent_files`], which does this and
    /// follows the menu too.  Call this where there is no [`Engine`] to hand, and pass the
    /// events to [`RecentFiles::follow`].
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding both.
    /// * `id` - The `RecentFiles`.
    /// * `submenu` - The [`Menu`] to fill; its items are replaced.
    ///
    /// # Returns
    ///
    /// Nothing on success.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `id` is not a `RecentFiles`, [`Error::Composite`] if
    /// `submenu` is not a [`Menu`].
    pub fn attach(cache: &mut WidgetCache, id: WidgetId, submenu: WidgetId) -> Result<()> {
        if cache.get_as::<Menu>(submenu).is_none() {
            return Err(Error::composite(submenu, "is not a Menu"));
        }

        let recent = cache
            .get_as_mut::<RecentFiles>(id)
            .ok_or(Error::UnknownWidget { id })?;

        recent.submenu = Some(submenu);
        recent.stale = true;
        cache.arrange_parts(id)?;
        Ok(())
    }

    /// Acts on an event from the attached submenu: a file chosen posts [`RecentChosen`],
    /// **Clear Menu** empties the list, and a menu opening dims the files that have gone.
    /// Other events are ignored, so every event can be passed here.
    ///
    /// [`RecentFilesCallbacks::bind_recent_files`] calls this for you.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `id` - The `RecentFiles`.
    /// * `event` - The event.
    ///
    /// # Returns
    ///
    /// The file chosen, or `None` if the event chose none.
    pub fn follow<S>(ui: &mut Ui<S>, id: WidgetId, event: &Event) -> Option<PathBuf> {
        match event {
            Event::Triggered { id: item, .. } => {
                let recent = ui.get_mut::<RecentFiles>(id)?;

                if recent.clear_item == Some(*item) {
                    recent.clear();
                    return None;
                }

                let path = recent
                    .items
                    .iter()
                    .find(|(listed, _)| listed == item)
                    .map(|(_, path)| path.clone())?;

                ui.post(
                    EventTarget::ApplicationOnly,
                    RecentChosen {
                        id,
                        path: path.clone(),
                    },
                );
                Some(path)
            }
            Event::Engine(EngineEvent::MenuOpened { .. }) => {
                let recent = ui.get::<RecentFiles>(id)?;
                let (submenu, items) = (recent.submenu?, recent.items.clone());

                for (item, path) in items {
                    let exists = path.exists();

                    if let Some(item) = ui.get_mut::<MenuItem>(item)
                        && item.is_enabled() != exists
                    {
                        item.set_enabled(exists);
                        item.set_invalidated(true);

                        // The menu reads which items can be chosen when it is arranged.
                        if let Some(menu) = ui.get_mut::<Menu>(submenu) {
                            menu.request_arrange_parts();
                        }
                    }
                }

                None
            }
            _ => None,
        }
    }

    /// Marks the submenu as behind the list, and asks for it to be rebuilt.
    fn changed_menu(&mut self) {
        self.stale = true;
        self.request_arrange_parts();
    }

    /// Saves the list and asks for the submenu to be rebuilt.
    fn changed(&mut self) {
        if let Some(save) = &mut self.save {
            save(&self.files);
        }

        self.changed_menu();
    }

    /// Makes the submenu's items.
    ///
    /// # Returns
    ///
    /// Each item, top to bottom, with the file it stands for; `None` for the separator and
    /// **Clear Menu**, which is last.
    fn entries(&self) -> Vec<(MenuItem, Option<PathBuf>)> {
        let mut entries: Vec<_> = labels(&self.files)
            .into_iter()
            .zip(&self.files)
            .map(|(label, path)| {
                let item = MenuItem::new(label).enabled(path.exists());

                (item, Some(path.clone()))
            })
            .collect();

        if !entries.is_empty() {
            entries.push((MenuItem::separator(), None));
        }

        let clear = MenuItem::new("_Clear Menu").enabled(!self.files.is_empty());

        entries.push((clear, None));
        entries
    }
}

/// Makes the labels of the file items: each numbered, with its mnemonic marked, then the file's
/// name, or its path when another listed file has the same name.
///
/// # Arguments
///
/// * `files` - The files, in menu order.
///
/// # Returns
///
/// One label for each file.
fn labels(files: &[PathBuf]) -> Vec<String> {
    let texts: Vec<String> = files
        .iter()
        .map(|path| {
            let name = path.file_name();
            let repeated = files
                .iter()
                .filter(|other| other.file_name() == name)
                .count()
                > 1;
            let shown = match name {
                Some(name) if !repeated => name.to_string_lossy(),
                _ => path.to_string_lossy(),
            };

            shown
                .chars()
                .map(|c| if c.is_control() { ' ' } else { c })
                .collect()
        })
        .collect();

    texts
        .iter()
        .enumerate()
        .map(|(index, text)| {
            // The first cut that no other item reads the same as; failing that, all the text.
            let shown = [Truncate::Middle, Truncate::Start]
                .into_iter()
                .find_map(|mode| {
                    let cut = shorten(text, mode);
                    let alike = texts.iter().filter(|other| shorten(other, mode) == cut);

                    (alike.count() == 1).then_some(cut)
                })
                .unwrap_or_else(|| text.clone());
            let number = match index + 1 {
                n @ 1..=9 => format!("_{n}"),
                10 => "1_0".to_string(),
                n => n.to_string(),
            };

            // A `_` in a name is a character, not a mnemonic.
            format!("{number}  {}", shown.replace('_', "__"))
        })
        .collect()
}

/// Shortens text to [`MAX_LABEL`] characters.
///
/// # Arguments
///
/// * `text` - A file's name or path.
/// * `mode` - Where the text is cut.
///
/// # Returns
///
/// The text, with an ellipsis where characters were left out.
fn shorten(text: &str, mode: Truncate) -> String {
    paint::fit_text(text, MAX_LABEL, mode, &mut |t| {
        u32::try_from(t.chars().count()).unwrap_or(u32::MAX)
    })
    .unwrap_or_else(|| text.to_string())
}

/// Reads a saved list.
///
/// # Arguments
///
/// * `path` - The file that holds it.
///
/// # Returns
///
/// The files listed; empty if there is no list yet or it cannot be read, which is logged.
fn load(path: &Path) -> Vec<PathBuf> {
    match fs::read_to_string(path) {
        Ok(text) => text
            .lines()
            .filter(|line| !line.is_empty())
            .map(PathBuf::from)
            .collect(),
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                log::warn!("cannot read recent files from {}: {error}", path.display());
            }

            Vec::new()
        }
    }
}

/// Writes a list, one path per line, through a temporary file so a failure leaves the old list.
///
/// # Arguments
///
/// * `path` - The file that holds the list.
/// * `files` - The files, the latest first.
///
/// # Returns
///
/// Nothing on success.
///
/// # Errors
///
/// The error from making the directory, writing, or renaming.
fn save(path: &Path, files: &[PathBuf]) -> io::Result<()> {
    let text: String = files
        .iter()
        .filter_map(|file| file.to_str())
        .filter(|file| !file.contains(['\n', '\r']))
        .map(|file| format!("{file}\n"))
        .collect();

    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
    }

    let temporary = path.with_extension("tmp");

    fs::write(&temporary, text)?;
    fs::rename(&temporary, path)
}

impl Widget for RecentFiles {
    /// Returns the shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws nothing: the list is seen only in its submenu.
    ///
    /// # Arguments
    ///
    /// * `_p` - Not used.
    fn paint(&self, _p: &mut dyn Painter) {}

    /// Describes the list to a screen reader, which finds the items in the menu.
    ///
    /// # Returns
    ///
    /// A group.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group)
    }

    /// Lists the core properties and `max`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);
        let max = i64::try_from(self.max).unwrap_or(i64::MAX);

        list.push(Property::int("max", max));
        list
    }

    /// Sets a property by name.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value; a `max` below 1 is treated as 1.
    ///
    /// # Returns
    ///
    /// `true` if the value changed.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`] if there is no such property or the value is the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "max" => {
                let max = usize::try_from(expect_int(name, value)?.max(1)).unwrap_or(usize::MAX);

                track(self, |w| {
                    w.max = max;

                    if w.files.len() > max {
                        w.files.truncate(max);
                        w.changed();
                    }
                })
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Returns the list as a composite, so it can reach its submenu.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the list as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for RecentFiles {
    /// Creates no parts.
    ///
    /// # Arguments
    ///
    /// * `_parts` - Not used.
    fn build(&mut self, _parts: &mut PartsBuilder) {}

    /// Returns the empty part list.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the empty part list for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Replaces the submenu's items if the list changed.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the submenu.
    /// * `_ctx` - Not used.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        let Some(submenu) = self.submenu else {
            return;
        };

        if !std::mem::take(&mut self.stale) {
            return;
        }

        // Fails once the menu is empty.
        while Menu::remove_item(cache, submenu, 0).is_ok() {}

        self.items.clear();
        self.clear_item = None;

        for (item, path) in self.entries() {
            // Fails only if the submenu has been removed, and then there is nothing to fill.
            let Ok(id) = Menu::add_item(cache, submenu, item) else {
                return;
            };

            match path {
                Some(path) => self.items.push((id, path)),
                // Clear Menu is added last.
                None => self.clear_item = Some(id),
            }
        }
    }

    /// Lays nothing out.
    ///
    /// # Returns
    ///
    /// An empty list.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        Vec::new()
    }
}

/// Ties a [`RecentFiles`] to its submenu on an [`Engine`].
pub trait RecentFilesCallbacks<S> {
    /// Keeps a submenu filled with the list, and follows what is chosen from it.  Call it once
    /// for each list.
    ///
    /// # Arguments
    ///
    /// * `id` - The [`RecentFiles`].
    /// * `submenu` - The [`Menu`] to fill, as found with `MenuItem::submenu_id`.
    ///
    /// # Returns
    ///
    /// Nothing on success.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `id` is not a `RecentFiles`, [`Error::Composite`] if
    /// `submenu` is not a [`Menu`].
    fn bind_recent_files(&mut self, id: WidgetId, submenu: WidgetId) -> Result<()>;

    /// Registers a callback that runs each time a file is chosen.
    ///
    /// # Arguments
    ///
    /// * `id` - The [`RecentFiles`].
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the file.
    fn on_recent_choose<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &Path) + 'static;
}

impl<S: 'static> RecentFilesCallbacks<S> for Engine<S> {
    /// See [`RecentFilesCallbacks::bind_recent_files`].
    ///
    /// # Arguments
    ///
    /// * `id` - The list.
    /// * `submenu` - The submenu.
    ///
    /// # Returns
    ///
    /// Nothing on success.
    ///
    /// # Errors
    ///
    /// See [`RecentFiles::attach`].
    fn bind_recent_files(&mut self, id: WidgetId, submenu: WidgetId) -> Result<()> {
        RecentFiles::attach(self.widgets(), id, submenu)?;
        self.on_event(move |_, ui, event| {
            RecentFiles::follow(ui, id, event);
        });
        Ok(())
    }

    /// See [`RecentFilesCallbacks::on_recent_choose`].
    ///
    /// # Arguments
    ///
    /// * `id` - The list.
    /// * `callback` - The callback.
    fn on_recent_choose<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &Path) + 'static,
    {
        self.on_custom::<RecentChosen, _>(move |state, ui, _source, chosen| {
            if chosen.id == id {
                callback(state, ui, &chosen.path);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(list: &[&str]) -> Vec<PathBuf> {
        list.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn names_are_numbered_and_the_path_shows_when_a_name_repeats() {
        let files = paths(&["/a/contacts.prsc", "/b/settings.prsc", "/c/settings.prsc"]);

        assert_eq!(
            labels(&files),
            [
                "_1  contacts.prsc",
                "_2  /b/settings.prsc",
                "_3  /c/settings.prsc"
            ]
        );
    }

    #[test]
    fn a_long_path_is_shortened_in_the_middle() {
        let files = paths(&[
            "/home/user/projects/demo/settings.prsc",
            "/tmp/settings.prsc",
        ]);

        assert_eq!(
            labels(&files)[0],
            "_1  /home/user/pro\u{2026}/settings.prsc"
        );
    }

    #[test]
    fn paths_that_would_read_the_same_are_cut_at_the_start() {
        let files = paths(&[
            "/home/user/projects/alpha/settings.prsc",
            "/home/user/projects/beta/settings.prsc",
        ]);

        assert_eq!(
            labels(&files),
            [
                "_1  \u{2026}projects/alpha/settings.prsc",
                "_2  \u{2026}/projects/beta/settings.prsc"
            ]
        );
    }

    #[test]
    fn paths_that_no_cut_tells_apart_are_shown_whole() {
        let files = paths(&[
            "/home/user/projects/alpha/application/config/settings.prsc",
            "/home/user/projects/beta/application/config/settings.prsc",
        ]);

        assert_eq!(
            labels(&files),
            [
                "_1  /home/user/projects/alpha/application/config/settings.prsc",
                "_2  /home/user/projects/beta/application/config/settings.prsc"
            ]
        );
    }

    #[test]
    fn underscores_are_kept_and_only_ten_files_get_a_mnemonic() {
        let files: Vec<PathBuf> = (1..=11).map(|n| format!("/a/my_{n}").into()).collect();
        let labels = labels(&files);

        assert_eq!(labels[0], "_1  my__1");
        assert_eq!(labels[9], "1_0  my__10");
        assert_eq!(labels[10], "11  my__11");
        assert_eq!(paint::mnemonic_of(&labels[9]), Some('0'));
        assert_eq!(paint::mnemonic_of(&labels[10]), None);
    }
}
