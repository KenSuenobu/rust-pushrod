// Window and layout state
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

//! Remembered window and layout state: the window's size and position, and the layout state users
//! change in `Widget`s (split positions, column widths, the selected tab, expanded sections).
//!
//! * A `Widget` with layout state implements [`Persist`]: it writes its state into a
//!   [`WidgetState`] and reads it back.  The engine reaches it through
//!   [`Widget::as_persist`](crate::widget::Widget::as_persist).
//! * State is **keyed by widget name** ([`Widget::name`](crate::widget::Widget::name)).  A form
//!   names its widgets from its ID symbols; code names them with
//!   [`Widget::set_name`](crate::widget::Widget::set_name).  A `Widget` without a name, or with
//!   [`Widget::set_persist(false)`](crate::widget::Widget::set_persist), is not saved.
//! * The window's placement is a [`WindowPlacement`].  [`fit_window`] moves a restored window onto
//!   a display that still exists and clamps its size to the minimum size.
//! * A [`SavedState`] holds the window and every named `Widget`'s state, and reads and writes the
//!   small text file stored in the platform's configuration directory ([`state_file_for`]).
//!
//! The engine saves and restores on its own: see
//! [`Engine::set_application_name`](crate::engine::Engine::set_application_name),
//! [`Engine::save_state`](crate::engine::Engine::save_state) and
//! [`Engine::restore_state`](crate::engine::Engine::restore_state).
//!
//! # Examples
//!
//! ```rust
//! use pushrod::state::{SavedState, WidgetState};
//!
//! let mut split = WidgetState::new();
//! split.set_ints("sizes", vec![140, 260]);
//!
//! let mut saved = SavedState::new();
//! saved.set_widget("main_split", split);
//!
//! // The text form round-trips.
//! let text = saved.to_text();
//! assert_eq!(SavedState::parse(&text), saved);
//! ```

use crate::cache::WidgetCache;
use crate::error::{Error, Result};
use crate::event::{EngineEvent, Event};
use crate::geometry::{Point, Rect, Size};
use crate::widget::{ROOT_WIDGET_ID, WidgetId};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The first line of every state file, naming the format and its version.
const FORMAT_LINE: &str = "pushrod-state 1";

/// The name of the state file inside the application's configuration directory.
pub const STATE_FILE_NAME: &str = "window-state.txt";

/// The largest state file read, in bytes.  A larger file is refused rather than read into memory.
pub const MAX_STATE_FILE_BYTES: u64 = 1024 * 1024;

/// How much of a restored window, in pixels across and down, must be on a display for the window
/// to stay where it was saved.  Less than this, and it is moved onto the nearest display.
pub const VISIBLE_EDGE: u32 = 48;

/// One value in a [`WidgetState`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum StateValue {
    /// A whole number, such as a selected tab's index.
    Int(i64),
    /// A flag, such as whether a section is expanded.
    Bool(bool),
    /// Text, such as a selected item's key.
    Text(String),
    /// A list of whole numbers, such as pane sizes or column widths.
    Ints(Vec<i64>),
}

/// The saved layout state of one `Widget`: named values, written by [`Persist::save_state`] and
/// read by [`Persist::restore_state`].
///
/// Keys are chosen by the `Widget`; they must not be empty or contain `=` or a line break (such
/// keys are dropped when the file is written).
///
/// # Examples
///
/// ```rust
/// use pushrod::state::WidgetState;
///
/// let mut state = WidgetState::new();
///
/// state.set_int("selected", 2);
/// state.set_bool("expanded", true);
///
/// assert_eq!(state.int("selected"), Some(2));
/// assert_eq!(state.bool("expanded"), Some(true));
/// // A missing key, or one of another type, reads as `None`.
/// assert_eq!(state.int("expanded"), None);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WidgetState {
    values: BTreeMap<String, StateValue>,
}

impl WidgetState {
    /// Creates an empty state.
    ///
    /// # Returns
    ///
    /// A `WidgetState` with no values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores a value, replacing any value with the same key.
    ///
    /// # Arguments
    ///
    /// * `key` - The value's name.
    /// * `value` - The value.
    pub fn set(&mut self, key: impl Into<String>, value: StateValue) {
        self.values.insert(key.into(), value);
    }

    /// Returns a value.
    ///
    /// # Arguments
    ///
    /// * `key` - The value's name.
    ///
    /// # Returns
    ///
    /// The value, or `None` if there is none with this key.
    pub fn get(&self, key: &str) -> Option<&StateValue> {
        self.values.get(key)
    }

    /// Removes a value.
    ///
    /// # Arguments
    ///
    /// * `key` - The value's name.
    ///
    /// # Returns
    ///
    /// The value that was removed, if there was one.
    pub fn remove(&mut self, key: &str) -> Option<StateValue> {
        self.values.remove(key)
    }

    /// Stores a whole number.
    ///
    /// # Arguments
    ///
    /// * `key` - The value's name.
    /// * `value` - The number.
    pub fn set_int(&mut self, key: impl Into<String>, value: i64) {
        self.set(key, StateValue::Int(value));
    }

    /// Returns a whole number.
    ///
    /// # Arguments
    ///
    /// * `key` - The value's name.
    ///
    /// # Returns
    ///
    /// The number, or `None` if the key is missing or holds another type.
    pub fn int(&self, key: &str) -> Option<i64> {
        match self.get(key) {
            Some(StateValue::Int(value)) => Some(*value),
            _ => None,
        }
    }

    /// Stores a flag.
    ///
    /// # Arguments
    ///
    /// * `key` - The value's name.
    /// * `value` - The flag.
    pub fn set_bool(&mut self, key: impl Into<String>, value: bool) {
        self.set(key, StateValue::Bool(value));
    }

    /// Returns a flag.
    ///
    /// # Arguments
    ///
    /// * `key` - The value's name.
    ///
    /// # Returns
    ///
    /// The flag, or `None` if the key is missing or holds another type.
    pub fn bool(&self, key: &str) -> Option<bool> {
        match self.get(key) {
            Some(StateValue::Bool(value)) => Some(*value),
            _ => None,
        }
    }

    /// Stores text.
    ///
    /// # Arguments
    ///
    /// * `key` - The value's name.
    /// * `value` - The text; line breaks are kept.
    pub fn set_text(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.set(key, StateValue::Text(value.into()));
    }

    /// Returns text.
    ///
    /// # Arguments
    ///
    /// * `key` - The value's name.
    ///
    /// # Returns
    ///
    /// The text, or `None` if the key is missing or holds another type.
    pub fn text(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(StateValue::Text(value)) => Some(value),
            _ => None,
        }
    }

    /// Stores a list of whole numbers.
    ///
    /// # Arguments
    ///
    /// * `key` - The value's name.
    /// * `value` - The numbers.
    pub fn set_ints(&mut self, key: impl Into<String>, value: Vec<i64>) {
        self.set(key, StateValue::Ints(value));
    }

    /// Returns a list of whole numbers.
    ///
    /// # Arguments
    ///
    /// * `key` - The value's name.
    ///
    /// # Returns
    ///
    /// The numbers, or `None` if the key is missing or holds another type.
    pub fn ints(&self, key: &str) -> Option<&[i64]> {
        match self.get(key) {
            Some(StateValue::Ints(value)) => Some(value),
            _ => None,
        }
    }

    /// Returns whether no value is stored.
    ///
    /// # Returns
    ///
    /// `true` for an empty state.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Returns how many values are stored.
    ///
    /// # Returns
    ///
    /// The value count.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Returns every value, ordered by key.
    ///
    /// # Returns
    ///
    /// An iterator of keys and values.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &StateValue)> {
        self.values.iter().map(|(key, value)| (key.as_str(), value))
    }
}

/// Implemented by `Widget`s with layout state the user changes, so it can be saved when the
/// application closes and restored at the next launch.
///
/// A `Widget` that implements it also overrides
/// [`Widget::as_persist`](crate::widget::Widget::as_persist) and
/// [`Widget::as_persist_mut`](crate::widget::Widget::as_persist_mut) to return `Some(self)`.
///
/// `restore_state` must accept any [`WidgetState`]: values may be missing (the state was saved
/// by an older version), of another type, or out of range (the form changed).  Ignore what does
/// not fit and keep the default.
///
/// # Examples
///
/// ```rust
/// use pushrod::state::{Persist, WidgetState};
///
/// struct Zoom {
///     percent: i64,
/// }
///
/// impl Persist for Zoom {
///     fn save_state(&self, state: &mut WidgetState) {
///         state.set_int("percent", self.percent);
///     }
///
///     fn restore_state(&mut self, state: &WidgetState) {
///         if let Some(percent) = state.int("percent").filter(|p| (10..=800).contains(p)) {
///             self.percent = percent;
///         }
///     }
/// }
///
/// let mut saved = WidgetState::new();
/// Zoom { percent: 150 }.save_state(&mut saved);
///
/// let mut zoom = Zoom { percent: 100 };
/// zoom.restore_state(&saved);
/// assert_eq!(zoom.percent, 150);
/// ```
pub trait Persist {
    /// Writes the layout state into `state`.
    ///
    /// # Arguments
    ///
    /// * `state` - An empty state to fill.
    fn save_state(&self, state: &mut WidgetState);

    /// Reads the layout state back from `state`, ignoring values that are missing, of another
    /// type, or out of range.
    ///
    /// # Arguments
    ///
    /// * `state` - The state saved earlier.
    fn restore_state(&mut self, state: &WidgetState);
}

/// Where the window is and how it is shown: the window's own entry in the state file.
///
/// Positions and sizes are in logical pixels, in the desktop's coordinates (the main display's
/// upper left-hand corner is usually `0, 0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WindowPlacement {
    /// The window's upper left-hand corner.
    pub position: Point,
    /// The window's size, not counting the title bar and borders.
    pub size: Size,
    /// Whether the window is maximized.
    pub maximized: bool,
    /// The display the window is on: `0` is the main display.
    pub display: u32,
}

impl WindowPlacement {
    /// Creates a placement.
    ///
    /// # Arguments
    ///
    /// * `position` - The window's upper left-hand corner.
    /// * `size` - The window's size.
    ///
    /// # Returns
    ///
    /// A placement on the main display, not maximized.
    pub fn new(position: Point, size: Size) -> Self {
        Self {
            position,
            size,
            maximized: false,
            display: 0,
        }
    }

    /// Returns the window's bounds.
    ///
    /// # Returns
    ///
    /// The rectangle the window covers.
    pub fn bounds(&self) -> Rect {
        Rect::new(self.position.x, self.position.y, self.size.w, self.size.h)
    }

    /// Writes the placement as the values of the file's `[window]` section.
    ///
    /// # Returns
    ///
    /// The values.
    fn to_state(self) -> WidgetState {
        let mut state = WidgetState::new();

        state.set_int("x", i64::from(self.position.x));
        state.set_int("y", i64::from(self.position.y));
        state.set_int("width", i64::from(self.size.w));
        state.set_int("height", i64::from(self.size.h));
        state.set_bool("maximized", self.maximized);
        state.set_int("display", i64::from(self.display));
        state
    }

    /// Reads a placement from the values of the file's `[window]` section.
    ///
    /// # Arguments
    ///
    /// * `state` - The values.
    ///
    /// # Returns
    ///
    /// The placement, or `None` if the position or size is missing or out of range.
    fn from_state(state: &WidgetState) -> Option<Self> {
        let coord = |key| state.int(key).and_then(|v| i32::try_from(v).ok());
        let length = |key| {
            state
                .int(key)
                .and_then(|v| u32::try_from(v).ok())
                .filter(|v| *v > 0)
        };

        Some(Self {
            position: Point::new(coord("x")?, coord("y")?),
            size: Size::new(length("width")?, length("height")?),
            maximized: state.bool("maximized").unwrap_or(false),
            display: state
                .int("display")
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or(0),
        })
    }
}

/// Fits a saved window placement to the displays there are now.
///
/// * The size is raised to `minimum` (and to at least 1 x 1).
/// * A window with at least [`VISIBLE_EDGE`] pixels across and down on some display stays where
///   it was; `display` becomes that display.
/// * Otherwise (its display was unplugged, or it is off-screen) it is moved onto the display
///   nearest to it (the main display when there is only one), shrunk to fit the display but not
///   below `minimum`, and kept inside the display's bounds.
///
/// # Arguments
///
/// * `saved` - The placement read from the state file.
/// * `displays` - The bounds of each display, the main display first.  With none (the backend
///   cannot tell), only the size is clamped.
/// * `minimum` - The window's minimum size, if known.
///
/// # Returns
///
/// The placement to give the window.
///
/// # Examples
///
/// ```rust
/// use pushrod::geometry::{point, rect, size};
/// use pushrod::state::{WindowPlacement, fit_window};
///
/// // Saved on a second display to the right of the main one, which has been unplugged.
/// let mut saved = WindowPlacement::new(point(2200, 100), size(800, 600));
/// saved.display = 1;
///
/// let placed = fit_window(saved, &[rect(0, 0, 1920, 1080)], None);
///
/// assert_eq!(placed.display, 0);
/// assert_eq!(placed.position, point(1120, 100));
/// ```
pub fn fit_window(
    saved: WindowPlacement,
    displays: &[Rect],
    minimum: Option<Size>,
) -> WindowPlacement {
    let minimum = minimum.unwrap_or_default();
    let mut placed = saved;

    placed.size = Size::new(
        saved.size.w.max(minimum.w).max(1),
        saved.size.h.max(minimum.h).max(1),
    );

    if displays.is_empty() {
        return placed;
    }

    let window = placed.bounds();

    if let Some(index) = visible_display(&window, displays) {
        placed.display = index as u32;
        return placed;
    }

    let index = nearest_display(&window, displays);
    let display = displays[index];

    placed.display = index as u32;
    placed.size = Size::new(
        placed.size.w.min(display.w).max(minimum.w).max(1),
        placed.size.h.min(display.h).max(minimum.h).max(1),
    );
    placed.position = Point::new(
        clamp_into(window.x, placed.size.w, display.x, display.w),
        clamp_into(window.y, placed.size.h, display.y, display.h),
    );

    placed
}

/// Finds the display showing the largest part of a window, if enough of it shows.
///
/// # Arguments
///
/// * `window` - The window's bounds.
/// * `displays` - The displays' bounds.
///
/// # Returns
///
/// The display's index, or `None` if no display shows [`VISIBLE_EDGE`] pixels across and down
/// (or the whole window, when it is smaller).
fn visible_display(window: &Rect, displays: &[Rect]) -> Option<usize> {
    let need_w = window.w.min(VISIBLE_EDGE);
    let need_h = window.h.min(VISIBLE_EDGE);

    displays
        .iter()
        .enumerate()
        .filter_map(|(index, display)| {
            let shown = window.intersection(display)?;

            (shown.w >= need_w && shown.h >= need_h)
                .then_some((index, u64::from(shown.w) * u64::from(shown.h)))
        })
        // The largest share wins; on a tie, the lower index (the main display first).
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
        .map(|(index, _)| index)
}

/// Finds the display nearest to a window's center.
///
/// # Arguments
///
/// * `window` - The window's bounds.
/// * `displays` - The displays' bounds; not empty.
///
/// # Returns
///
/// The display's index; on a tie, the lower index.
fn nearest_display(window: &Rect, displays: &[Rect]) -> usize {
    let cx = i64::from(window.x) + i64::from(window.w) / 2;
    let cy = i64::from(window.y) + i64::from(window.h) / 2;

    displays
        .iter()
        .enumerate()
        .min_by_key(|(index, display)| {
            let dx = distance_outside(cx, i64::from(display.x), i64::from(display.w));
            let dy = distance_outside(cy, i64::from(display.y), i64::from(display.h));

            (dx * dx + dy * dy, *index)
        })
        .map_or(0, |(index, _)| index)
}

/// Returns how far a coordinate is outside a span.
///
/// # Arguments
///
/// * `value` - The coordinate.
/// * `start` - The span's first coordinate.
/// * `length` - The span's length.
///
/// # Returns
///
/// `0` inside the span, otherwise the distance to its nearest end.
fn distance_outside(value: i64, start: i64, length: i64) -> i64 {
    if value < start {
        start - value
    } else if value >= start + length {
        value - (start + length - 1)
    } else {
        0
    }
}

/// Moves a window edge so the window lies inside a display along one axis.
///
/// # Arguments
///
/// * `value` - The window's start along the axis.
/// * `length` - The window's length along the axis.
/// * `start` - The display's start.
/// * `span` - The display's length.
///
/// # Returns
///
/// The new start: inside the display, or the display's start if the window is longer.
fn clamp_into(value: i32, length: u32, start: i32, span: u32) -> i32 {
    let last = i64::from(start) + i64::from(span) - i64::from(length);

    if last < i64::from(start) {
        return start;
    }

    i64::from(value).clamp(i64::from(start), last) as i32
}

/// Everything remembered about a window: its placement and each named `Widget`'s state.
///
/// [`to_text`](SavedState::to_text) and [`parse`](SavedState::parse) convert it to and from the
/// state file's text; [`load`](SavedState::load) and [`save`](SavedState::save) read and write the
/// file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SavedState {
    window: Option<WindowPlacement>,
    widgets: BTreeMap<String, WidgetState>,
}

impl SavedState {
    /// Creates an empty state.
    ///
    /// # Returns
    ///
    /// A `SavedState` with no window and no `Widget`s.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the window's placement.
    ///
    /// # Returns
    ///
    /// The placement, or `None` if none was saved.
    pub fn window(&self) -> Option<WindowPlacement> {
        self.window
    }

    /// Sets or clears the window's placement.
    ///
    /// # Arguments
    ///
    /// * `window` - The placement, or `None`.
    pub fn set_window(&mut self, window: Option<WindowPlacement>) {
        self.window = window;
    }

    /// Returns a `Widget`'s state.
    ///
    /// # Arguments
    ///
    /// * `name` - The `Widget`'s name.
    ///
    /// # Returns
    ///
    /// The state, or `None` if none was saved under this name.
    pub fn widget(&self, name: &str) -> Option<&WidgetState> {
        self.widgets.get(name)
    }

    /// Stores a `Widget`'s state, replacing any under the same name.
    ///
    /// # Arguments
    ///
    /// * `name` - The `Widget`'s name.
    /// * `state` - Its state.
    pub fn set_widget(&mut self, name: impl Into<String>, state: WidgetState) {
        self.widgets.insert(name.into(), state);
    }

    /// Removes a `Widget`'s state.
    ///
    /// # Arguments
    ///
    /// * `name` - The `Widget`'s name.
    ///
    /// # Returns
    ///
    /// The state that was removed, if there was one.
    pub fn remove_widget(&mut self, name: &str) -> Option<WidgetState> {
        self.widgets.remove(name)
    }

    /// Returns the names of the `Widget`s with saved state, in order.
    ///
    /// # Returns
    ///
    /// An iterator of names.
    pub fn widget_names(&self) -> impl Iterator<Item = &str> {
        self.widgets.keys().map(String::as_str)
    }

    /// Returns how many `Widget`s have saved state.
    ///
    /// # Returns
    ///
    /// The count.
    pub fn widget_count(&self) -> usize {
        self.widgets.len()
    }

    /// Writes the state file's text.
    ///
    /// The format is line based: a version line, then a `[window]` section and a
    /// `[widget <name>]` section per `Widget`, each holding `key = <type> <value>` lines, where the
    /// type is `i` (number), `b` (flag), `s` (text) or `l` (list of numbers).  Line breaks and
    /// backslashes in names and text are escaped.
    ///
    /// # Returns
    ///
    /// The text.
    pub fn to_text(&self) -> String {
        let mut text = String::new();

        text.push_str("# Pushrod window and layout state.  Delete this file to start afresh.\n");
        text.push_str(FORMAT_LINE);
        text.push('\n');

        if let Some(window) = self.window {
            text.push_str("\n[window]\n");
            write_values(&mut text, &window.to_state());
        }

        for (name, state) in &self.widgets {
            text.push_str("\n[widget ");
            text.push_str(&escape(name));
            text.push_str("]\n");
            write_values(&mut text, state);
        }

        text
    }

    /// Reads the state file's text, written by [`to_text`](SavedState::to_text).
    ///
    /// Reading never fails: lines that cannot be read, values of an unknown type, and a window
    /// section without a usable position and size are skipped (and logged), so a damaged file
    /// restores what it still can.
    ///
    /// # Arguments
    ///
    /// * `text` - The file's text.
    ///
    /// # Returns
    ///
    /// The state.
    pub fn parse(text: &str) -> Self {
        let mut saved = Self::new();
        let mut window: Option<WidgetState> = None;
        let mut section: Option<Section> = None;

        for (number, raw) in text.lines().enumerate() {
            // Only the start is trimmed for values, so text keeps its trailing spaces.
            let line = raw.trim_start();
            let trimmed = line.trim_end();

            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed == FORMAT_LINE {
                continue;
            }

            if let Some(header) = trimmed.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                section = if header == "window" {
                    window.get_or_insert_with(WidgetState::new);
                    Some(Section::Window)
                } else if let Some(name) = header.strip_prefix("widget ") {
                    let name = unescape(name);

                    saved.widgets.entry(name.clone()).or_default();
                    Some(Section::Widget(name))
                } else {
                    log::warn!(
                        "[state::parse] Line {}: unknown section skipped",
                        number + 1
                    );
                    None
                };
                continue;
            }

            let Some((key, value)) = parse_value(line) else {
                log::warn!(
                    "[state::parse] Line {}: unreadable value skipped",
                    number + 1
                );
                continue;
            };

            match &section {
                Some(Section::Window) => {
                    if let Some(window) = window.as_mut() {
                        window.set(key, value);
                    }
                }
                Some(Section::Widget(name)) => {
                    if let Some(state) = saved.widgets.get_mut(name) {
                        state.set(key, value);
                    }
                }
                None => {}
            }
        }

        saved.window = window.as_ref().and_then(WindowPlacement::from_state);
        saved
    }

    /// Reads a state file.
    ///
    /// # Arguments
    ///
    /// * `path` - The file's path.
    ///
    /// # Returns
    ///
    /// The state, or `None` if the file does not exist (the first launch).
    ///
    /// # Errors
    ///
    /// [`Error::StateFile`] if the file cannot be read, is not text, or is larger than
    /// [`MAX_STATE_FILE_BYTES`].
    pub fn load(path: &Path) -> Result<Option<Self>> {
        let fail = |message: String| Error::state_file(path.display().to_string(), message);

        match std::fs::metadata(path) {
            Ok(meta) if meta.len() > MAX_STATE_FILE_BYTES => {
                return Err(fail(format!(
                    "{} bytes is larger than the {MAX_STATE_FILE_BYTES} byte limit",
                    meta.len()
                )));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(fail(error.to_string())),
        }

        let text = std::fs::read_to_string(path).map_err(|e| fail(e.to_string()))?;

        Ok(Some(Self::parse(&text)))
    }

    /// Writes a state file, creating its directory if needed.  The text is written to a
    /// temporary file beside it first and then moved into place, so a crash while saving never
    /// leaves half a file.
    ///
    /// # Arguments
    ///
    /// * `path` - The file's path.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the file is in place.
    ///
    /// # Errors
    ///
    /// [`Error::StateFile`] if the directory or the file cannot be written.
    pub fn save(&self, path: &Path) -> Result<()> {
        let fail = |error: std::io::Error| {
            Error::state_file(path.display().to_string(), error.to_string())
        };

        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(fail)?;
        }

        let mut temporary = path.as_os_str().to_owned();

        temporary.push(".tmp");

        let temporary = PathBuf::from(temporary);

        std::fs::write(&temporary, self.to_text()).map_err(fail)?;
        std::fs::rename(&temporary, path).map_err(fail)
    }
}

/// The section a line of the state file belongs to.
enum Section {
    /// `[window]`.
    Window,
    /// `[widget <name>]`, with the unescaped name.
    Widget(String),
}

/// Writes a state's values as `key = <type> <value>` lines.  Keys that cannot be read back
/// (empty, or holding `=` or a line break) are dropped and logged.
///
/// # Arguments
///
/// * `text` - The text to append to.
/// * `state` - The values.
fn write_values(text: &mut String, state: &WidgetState) {
    for (key, value) in state.iter() {
        if key.trim().is_empty() || key.trim() != key || key.contains(['=', '\n', '\r']) {
            log::warn!("[state::write_values] Key {key:?} cannot be saved; skipped");
            continue;
        }

        let value = match value {
            StateValue::Int(v) => format!("i {v}"),
            StateValue::Bool(v) => format!("b {v}"),
            StateValue::Text(v) => format!("s {}", escape(v)),
            StateValue::Ints(v) => format!(
                "l {}",
                v.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
            ),
        };

        text.push_str(key);
        text.push_str(" = ");
        text.push_str(&value);
        text.push('\n');
    }
}

/// Reads one `key = <type> <value>` line.
///
/// # Arguments
///
/// * `line` - The trimmed line.
///
/// # Returns
///
/// The key and value, or `None` if the line cannot be read.
fn parse_value(line: &str) -> Option<(String, StateValue)> {
    let (key, rest) = line.split_once('=')?;
    let key = key.trim();
    let rest = rest.trim_start();

    if key.is_empty() {
        return None;
    }

    let (kind, value) = rest.split_once(' ').unwrap_or((rest, ""));
    let value = match kind {
        "i" => StateValue::Int(value.trim().parse().ok()?),
        "b" => StateValue::Bool(value.trim().parse().ok()?),
        "s" => StateValue::Text(unescape(value)),
        "l" if value.trim().is_empty() => StateValue::Ints(Vec::new()),
        "l" => StateValue::Ints(
            value
                .split(',')
                .map(|n| n.trim().parse().ok())
                .collect::<Option<Vec<i64>>>()?,
        ),
        _ => return None,
    };

    Some((key.to_string(), value))
}

/// Escapes backslashes and line breaks so text fits on one line.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// The escaped text.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());

    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(c),
        }
    }

    out
}

/// Reverses [`escape`].  An unknown escape keeps its character.
///
/// # Arguments
///
/// * `text` - The escaped text.
///
/// # Returns
///
/// The original text.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();

    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }

        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }

    out
}

/// Returns the platform's directory for per-user application settings.
///
/// * Windows: `%APPDATA%`
/// * macOS: `~/Library/Application Support`
/// * Linux and other systems: `$XDG_CONFIG_HOME`, or `~/.config`
///
/// # Returns
///
/// The directory, or `None` if the environment does not name one.
pub fn config_dir() -> Option<PathBuf> {
    let from_env = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };

    if cfg!(target_os = "windows") {
        from_env("APPDATA")
    } else if cfg!(target_os = "macos") {
        from_env("HOME").map(|home| home.join("Library").join("Application Support"))
    } else {
        from_env("XDG_CONFIG_HOME").or_else(|| from_env("HOME").map(|home| home.join(".config")))
    }
}

/// Returns where an application's state file is kept: [`STATE_FILE_NAME`] in a directory named
/// after the application, inside [`config_dir`].
///
/// # Arguments
///
/// * `application` - The application's name, such as `"Pushrod Showcase"`.  Characters that
///   cannot be in a file name (`/ \ : * ? " < > |` and control characters) become `_`.
///
/// # Returns
///
/// The path, or `None` if the name is empty (or only dots) or there is no configuration
/// directory.
///
/// # Examples
///
/// ```rust
/// use pushrod::state::state_file_for;
///
/// if let Some(path) = state_file_for("Pushrod Showcase") {
///     assert!(path.ends_with("Pushrod Showcase/window-state.txt"));
/// }
///
/// assert_eq!(state_file_for("  "), None);
/// ```
pub fn state_file_for(application: &str) -> Option<PathBuf> {
    let name: String = application
        .trim()
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();

    if name.chars().all(|c| c == '.') {
        return None;
    }

    Some(config_dir()?.join(name).join(STATE_FILE_NAME))
}

/// Returns every `Widget` in the tree, parents first.
///
/// # Arguments
///
/// * `cache` - The widget tree.
///
/// # Returns
///
/// The IDs, starting with the root.
fn all_widgets(cache: &WidgetCache) -> Vec<WidgetId> {
    let mut order = Vec::new();
    let mut stack = vec![ROOT_WIDGET_ID];

    while let Some(id) = stack.pop() {
        order.push(id);
        stack.extend(
            cache
                .children_of(id)
                .iter()
                .rev()
                .filter(|&&child| child != id),
        );
    }

    order
}

/// Writes the state of every named `Widget` that persists into `saved`.  A named `Widget` with
/// persistence turned off has any earlier state removed; state saved for names not in the tree
/// (a form that was not loaded this time) is kept.
///
/// # Arguments
///
/// * `cache` - The widget tree.
/// * `saved` - The state to update.
///
/// # Returns
///
/// How many `Widget`s were saved.
fn capture_widgets(cache: &WidgetCache, saved: &mut SavedState) -> usize {
    let mut count = 0;

    for id in all_widgets(cache) {
        let Some(widget) = cache.get(id) else {
            continue;
        };
        let Some(name) = widget.name() else {
            continue;
        };

        match widget.as_persist().filter(|_| widget.persists()) {
            Some(persist) => {
                let mut state = WidgetState::new();

                persist.save_state(&mut state);
                saved.set_widget(name, state);
                count += 1;
            }
            None => {
                saved.remove_widget(name);
            }
        }
    }

    count
}

/// Gives saved state back to the named `Widget`s that persist.  `Widget`s with no saved state
/// (new, or renamed since) keep their defaults.
///
/// # Arguments
///
/// * `cache` - The widget tree.
/// * `saved` - The saved state.
/// * `only` - Restore only these `Widget`s, or every `Widget` when `None`.
///
/// # Returns
///
/// How many `Widget`s were restored.
fn apply_widgets(cache: &mut WidgetCache, saved: &SavedState, only: Option<&[WidgetId]>) -> usize {
    let ids = match only {
        Some(ids) => ids.to_vec(),
        None => all_widgets(cache),
    };
    let mut count = 0;

    for id in ids {
        let Some(widget) = cache.get_mut(id) else {
            continue;
        };

        if !widget.persists() {
            continue;
        }

        let Some(state) = widget.name().and_then(|name| saved.widget(name)) else {
            continue;
        };
        let state = state.clone();

        if let Some(persist) = widget.as_persist_mut() {
            persist.restore_state(&state);
            count += 1;
        }
    }

    count
}

/// The engine's window and layout state settings and what it knows of the window, shared by
/// [`Engine`](crate::engine::Engine) and [`Ui`](crate::engine::Ui) so both can save and restore.
#[derive(Debug)]
pub(crate) struct StateStore {
    /// The state file; `None` until the application names one.
    pub(crate) file: Option<PathBuf>,
    /// Whether state is saved on close and restored at start and after a form loads.
    pub(crate) auto: bool,
    /// The window's placement, as the backend last reported it.
    pub(crate) window: Option<WindowPlacement>,
    /// A restored window placement the backend has not been given yet.
    pub(crate) pending_window: Option<WindowPlacement>,
    /// Whether the window's placement was restored already this run.
    pub(crate) window_restored: bool,
}

impl Default for StateStore {
    /// Creates the default settings: no state file, automatic saving and restoring on.
    ///
    /// # Returns
    ///
    /// The settings.
    fn default() -> Self {
        Self {
            file: None,
            auto: true,
            window: None,
            pending_window: None,
            window_restored: false,
        }
    }
}

impl StateStore {
    /// Returns the window placement to save: one still waiting for the backend, or where the
    /// window is.
    ///
    /// # Returns
    ///
    /// The placement, if known.
    pub(crate) fn current_window(&self) -> Option<WindowPlacement> {
        self.pending_window.or(self.window)
    }

    /// Collects the window and layout state without writing it.
    ///
    /// # Arguments
    ///
    /// * `cache` - The widget tree.
    ///
    /// # Returns
    ///
    /// The state.
    pub(crate) fn capture(&self, cache: &WidgetCache) -> SavedState {
        let mut saved = SavedState::new();

        saved.set_window(self.current_window());
        capture_widgets(cache, &mut saved);
        saved
    }

    /// Gives state back to the window and the named `Widget`s, without reading a file.
    ///
    /// # Arguments
    ///
    /// * `cache` - The widget tree.
    /// * `saved` - The state.
    ///
    /// # Returns
    ///
    /// How many `Widget`s were restored.
    pub(crate) fn apply(&mut self, cache: &mut WidgetCache, saved: &SavedState) -> usize {
        if let Some(window) = saved.window() {
            self.pending_window = Some(window);
            self.window_restored = true;
        }

        apply_widgets(cache, saved, None)
    }

    /// Writes the state file, keeping the entries of named `Widget`s not in the tree, and queues
    /// [`EngineEvent::StateSaved`](crate::event::EngineEvent::StateSaved).
    ///
    /// # Arguments
    ///
    /// * `cache` - The widget tree.
    ///
    /// # Returns
    ///
    /// `true` if the file was written; `false` without a state file.
    ///
    /// # Errors
    ///
    /// [`Error::StateFile`] if the file cannot be written.
    pub(crate) fn save(&mut self, cache: &mut WidgetCache) -> Result<bool> {
        let Some(path) = self.file.clone() else {
            return Ok(false);
        };
        // A damaged or unreadable old file is replaced rather than merged.
        let mut saved = SavedState::load(&path).ok().flatten().unwrap_or_default();

        if let Some(window) = self.current_window() {
            saved.set_window(Some(window));
        }

        let widgets = capture_widgets(cache, &mut saved);

        saved.save(&path)?;
        cache.queue_event(Event::Engine(EngineEvent::StateSaved { path, widgets }));

        Ok(true)
    }

    /// Reads the state file and restores the named `Widget`s, and the window if it was not
    /// restored yet this run, then queues
    /// [`EngineEvent::StateRestored`](crate::event::EngineEvent::StateRestored).
    ///
    /// # Arguments
    ///
    /// * `cache` - The widget tree.
    /// * `only` - Restore only these `Widget`s, or every `Widget` when `None`.
    ///
    /// # Returns
    ///
    /// `true` if state was restored; `false` without a state file or when it does not exist.
    ///
    /// # Errors
    ///
    /// [`Error::StateFile`] if the file cannot be read.
    pub(crate) fn restore(
        &mut self,
        cache: &mut WidgetCache,
        only: Option<&[WidgetId]>,
    ) -> Result<bool> {
        let Some(path) = self.file.clone() else {
            return Ok(false);
        };
        let Some(saved) = SavedState::load(&path)? else {
            return Ok(false);
        };
        let placement = saved.window().filter(|_| !self.window_restored);

        if placement.is_some() {
            self.pending_window = placement;
            self.window_restored = true;
        }

        let widgets = apply_widgets(cache, &saved, only);

        cache.queue_event(Event::Engine(EngineEvent::StateRestored {
            path,
            widgets,
            window: placement.is_some(),
        }));

        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{point, rect, size};

    #[test]
    fn text_round_trips_every_value_type_and_escapes() {
        let mut state = WidgetState::new();

        state.set_int("n", -42);
        state.set_bool("flag", true);
        state.set_text("label", "two\nlines \\ and [brackets]  ");
        state.set_ints("sizes", vec![1, -2, 3]);
        state.set_ints("empty", Vec::new());

        let mut saved = SavedState::new();

        saved.set_widget("odd ] name\nhere", state);
        saved.set_window(Some(WindowPlacement {
            position: point(-1200, 40),
            size: size(800, 600),
            maximized: true,
            display: 1,
        }));

        assert_eq!(SavedState::parse(&saved.to_text()), saved);
    }

    #[test]
    fn damaged_lines_are_skipped() {
        let text = "pushrod-state 1\n[window]\nx = i 1\ny = i nope\nwidth = i 10\nheight = i 10\n\
                    [widget a]\nok = i 1\nbad line\nweird = z 3\n[mystery]\nlost = i 1\n";
        let saved = SavedState::parse(text);

        // The window lost its y, so it is not restored at all.
        assert_eq!(saved.window(), None);
        assert_eq!(saved.widget("a").and_then(|s| s.int("ok")), Some(1));
        assert_eq!(saved.widget("a").map(WidgetState::len), Some(1));
        assert_eq!(saved.widget_count(), 1);
    }

    #[test]
    fn keys_that_cannot_be_read_back_are_dropped() {
        let mut state = WidgetState::new();

        state.set_int("a=b", 1);
        state.set_int("", 2);
        state.set_int("good", 3);

        let mut saved = SavedState::new();

        saved.set_widget("w", state);

        let parsed = SavedState::parse(&saved.to_text());

        assert_eq!(parsed.widget("w").map(WidgetState::len), Some(1));
        assert_eq!(parsed.widget("w").and_then(|s| s.int("good")), Some(3));
    }

    #[test]
    fn a_visible_window_stays_put() {
        let displays = [rect(0, 0, 1920, 1080), rect(1920, 0, 1280, 1024)];
        let mut saved = WindowPlacement::new(point(2000, 100), size(800, 600));

        saved.display = 0;

        let placed = fit_window(saved, &displays, None);

        assert_eq!(placed.position, point(2000, 100));
        assert_eq!(placed.display, 1);
    }

    #[test]
    fn an_unplugged_displays_window_moves_to_the_main_display() {
        let mut saved = WindowPlacement::new(point(2400, 300), size(800, 600));

        saved.display = 1;

        let placed = fit_window(saved, &[rect(0, 0, 1920, 1080)], None);

        assert_eq!(placed.display, 0);
        assert_eq!(placed.position, point(1120, 300));
        assert_eq!(placed.size, size(800, 600));
    }

    #[test]
    fn an_off_screen_window_moves_onto_the_nearest_display() {
        let displays = [rect(0, 0, 1920, 1080), rect(-1280, 0, 1280, 1024)];
        let saved = WindowPlacement::new(point(-3000, -500), size(400, 300));
        let placed = fit_window(saved, &displays, None);

        assert_eq!(placed.display, 1);
        assert_eq!(placed.position, point(-1280, 0));
    }

    #[test]
    fn a_window_barely_on_screen_is_pulled_in() {
        // Only 10 pixels show on the right edge.
        let saved = WindowPlacement::new(point(1910, 100), size(800, 600));
        let placed = fit_window(saved, &[rect(0, 0, 1920, 1080)], None);

        assert_eq!(placed.position, point(1120, 100));
    }

    #[test]
    fn sizes_are_clamped_to_the_minimum_and_to_the_display() {
        let tiny = WindowPlacement::new(point(10, 10), size(20, 5));
        let placed = fit_window(tiny, &[rect(0, 0, 1920, 1080)], Some(size(320, 200)));

        assert_eq!(placed.size, size(320, 200));

        let huge = WindowPlacement::new(point(5000, 5000), size(4000, 3000));
        let placed = fit_window(huge, &[rect(0, 0, 1920, 1080)], Some(size(320, 200)));

        assert_eq!(placed.size, size(1920, 1080));
        assert_eq!(placed.position, point(0, 0));

        // No display information: only the minimum applies.
        let placed = fit_window(tiny, &[], Some(size(320, 200)));

        assert_eq!(placed.size, size(320, 200));
        assert_eq!(placed.position, point(10, 10));
    }

    #[test]
    fn application_names_become_safe_directory_names() {
        assert_eq!(state_file_for(""), None);
        assert_eq!(state_file_for(".."), None);

        if let Some(path) = state_file_for("a/b:c") {
            assert!(path.ends_with(Path::new("a_b_c").join(STATE_FILE_NAME)));
        }
    }

    #[test]
    #[cfg_attr(miri, ignore)]
    fn save_and_load_round_trip_through_a_file() {
        let dir = std::env::temp_dir().join(format!("pushrod-state-unit-{}", std::process::id()));
        let path = dir.join("nested").join(STATE_FILE_NAME);
        let mut saved = SavedState::new();
        let mut state = WidgetState::new();

        state.set_int("selected", 1);
        saved.set_widget("tabs", state);

        assert_eq!(SavedState::load(&path), Ok(None));

        saved.save(&path).expect("saves");

        assert_eq!(SavedState::load(&path), Ok(Some(saved)));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
