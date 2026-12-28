// FindBar Widget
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

//! # Find and replace bar
//!
//! A bar under a text view, table, or document that finds text in it, steps through the
//! matches, and replaces them, without a dialog covering the content.
//!
//! ```text
//!   ┌──────────────────────────────────────────────────────────────────────┐
//!   │ Find:    [item          ] ▲ ▼  2 of 3   ☐ Aa  ☐ Word  ☐ .*        × │
//!   │ Replace: [entry         ] [Replace] [Replace All]                    │
//!   └──────────────────────────────────────────────────────────────────────┘
//! ```
//!
//! [`FindBar::attach`] binds the bar to a `TextArea`; [`FindBar::attach_to`] binds it to any
//! widget that implements [`Searchable`]: find every match, select one, and replace.  The bar
//! does the rest: it builds a [`SearchQuery`] from the field and the options, counts and selects
//! the matches, and keeps the count ("2 of 3") up to date.
//!
//! `FindBar` is a [`Composite`].  Its parts, which an application can retrieve and restyle:
//!
//! | Part | Widget | What it is |
//! |---|---|---|
//! | `"find_label"` | `Text` | `Find:` |
//! | `"find"` | `TextField` | the text to find |
//! | `"previous"`, `"next"` | `GlyphButton` | ▲ and ▼ |
//! | `"count"` | `Text` | `2 of 3`, `No matches`, or `Invalid pattern` |
//! | `"match_case"`, `"whole_word"`, `"regex"` | `CheckBox` | `Aa`, `Word`, and `.*` |
//! | `"close"` | `GlyphButton` | × |
//! | `"replace_label"` | `Text` | `Replace:`, in the replace row |
//! | `"replacement"` | `TextField` | the replacement, in the replace row |
//! | `"replace"`, `"replace_all"` | `Button` | Replace and Replace All, in the replace row |
//!
//! The replace row shows only with [`FindBar::with_replace`] or when Ctrl+H opens the bar; the
//! bar is 38 pixels high without it and 70 with it.
//!
//! | Input | What happens |
//! |---|---|
//! | Type in the find field, or click an option | the matches are counted again and the first one at or after the current match is selected |
//! | Return, or ▼ | selects the next match, going round to the first |
//! | Shift+Return, or ▲ | selects the previous match, going round to the last |
//! | Replace | replaces the selected match and selects the next one |
//! | Replace All | replaces every match, as one undo step in a `TextArea` |
//! | Escape, or × | hides the bar and gives the focus back to the bound widget |
//! | Ctrl+F (Cmd+F on macOS) | opens the bar, with [`FindBarCallbacks::install_find_bars`] |
//! | Ctrl+H (Cmd+Option+F on macOS) | opens the bar with its replace row, the same way |
//!
//! Matching follows the options: **Aa** matches case (it is ignored otherwise), **Word** keeps
//! only matches with no letter, digit, or `_` just before or after them, and **.\*** reads the
//! text as a regular expression ([`regex`](https://docs.rs/regex) syntax).  The replacement is
//! inserted as it is typed, also in regular-expression mode.
//!
//! The count is worked out again when the query or an option changes, and before each step or
//! replacement, so edits made in the bound widget are always taken into account.
//!
//! # Events
//!
//! | Event | When | Callback |
//! |---|---|---|
//! | [`SearchChanged`] | the text to find or an option changed | [`FindBarCallbacks::on_search_change`] |
//! | [`Replaced`] | Replace or Replace All replaced at least one match | [`FindBarCallbacks::on_replace`] |
//!
//! Changes made from code emit nothing.
//!
//! ```mermaid
//! flowchart LR
//!   K[Ctrl+F / Ctrl+H] --> B[FindBar]
//!   T[typing, options] --> B
//!   B -- SearchQuery --> S[Searchable: find_all]
//!   B -- select_match / replace_match / replace_all --> S
//!   B -- SearchChanged / Replaced --> A[application callbacks]
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::find_bar::{FindBar, FindBarCallbacks};
//! use pushrod_widgets::text_area::TextArea;
//!
//! let mut engine: Engine<()> = Engine::new(size(560, 240), 30);
//! let area = engine.add_widget(
//!     TextArea::new().with_text("let total = items.len();").at(10, 10).size(540, 150),
//! );
//! let bar = engine.add_widget(FindBar::attach(area).at(10, 170).width(540));
//!
//! // Ctrl+F and Ctrl+H open the bar whose widget has the focus.
//! engine.install_find_bars();
//! engine.on_search_change(bar, |_, _, changed| println!("{} matches", changed.matches));
//!
//! assert_eq!(engine.widgets().get_as::<FindBar>(bar).unwrap().target(), Some(area));
//! ```

use std::fmt;
use std::ops::Range;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::action::{Action, Shortcut, StandardShortcut};
use pushrod::appearance::StateStyle;
use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{Key, Modifiers};
use pushrod::paint::{self, Painter};
use pushrod::properties::{Property, core_properties, expect_bool, expect_int, set_core_property};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{ROOT_WIDGET_ID, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_area::{TextArea, TextPosition};
use pushrod_widgets::text_field::TextField;
use regex::{Regex, RegexBuilder};

/// The names of the parts.
const FIND_LABEL: &str = "find_label";
const FIND: &str = "find";
const PREVIOUS: &str = "previous";
const NEXT: &str = "next";
const COUNT: &str = "count";
const MATCH_CASE: &str = "match_case";
const WHOLE_WORD: &str = "whole_word";
const REGEX: &str = "regex";
const CLOSE: &str = "close";
const REPLACE_LABEL: &str = "replace_label";
const REPLACEMENT: &str = "replacement";
const REPLACE: &str = "replace";
const REPLACE_ALL: &str = "replace_all";

/// The parts of the replace row, hidden while it is.
const REPLACE_ROW: [&str; 4] = [REPLACE_LABEL, REPLACEMENT, REPLACE, REPLACE_ALL];

/// The bar's background, as in the mockup.
const PANEL: Color = Color::RGB(236, 236, 236);

/// The color of the match count and the close glyph.
const DARK: Color = Color::RGB(96, 96, 96);

/// The width of a bar made without [`FindBar::width`].
const DEFAULT_WIDTH: u32 = 540;

/// The height of a row of controls, and the space above and between rows.
const ROW: u32 = 26;
const GAP: u32 = 6;

/// The bar's height with one row (find) and with two (find and replace).
const ONE_ROW: u32 = GAP + ROW + GAP;
const TWO_ROWS: u32 = ONE_ROW + ROW + GAP;

/// The font size of the labels and the count.
const LABEL_FONT: u16 = 12;

/// The names of the properties a form can set, besides the core's.
pub(crate) const PROPERTY_NAMES: [&str; 2] = ["target", "replace"];

/// The events a find bar emits, for the widget registry.
pub(crate) const FIND_BAR_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "SearchChanged",
        "The text to find or a match option changed, and the matches were counted.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("matches", "usize"),
        ],
    )
    .default_event()
    .with_callback("on_search_change"),
    EventInfo::new(
        "Replaced",
        "Replace or Replace All replaced matches in the bound widget.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("count", "usize"),
        ],
    )
    .with_callback("on_replace"),
];

/// Payload of the custom event posted when the text to find or a match option of a [`FindBar`]
/// was changed by the user.  Receive it with [`FindBarCallbacks::on_search_change`], or with
/// `Engine::on_custom::<SearchChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchChanged {
    /// The [`FindBar`].
    pub id: WidgetId,
    /// How many matches the bound widget has now; `0` for an empty query or an invalid regular
    /// expression.
    pub matches: usize,
}

/// Payload of the custom event posted when Replace or Replace All of a [`FindBar`] replaced
/// text.  Receive it with [`FindBarCallbacks::on_replace`], or with
/// `Engine::on_custom::<Replaced, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Replaced {
    /// The [`FindBar`].
    pub id: WidgetId,
    /// How many matches were replaced: `1` for Replace, every match for Replace All.
    pub count: usize,
}

/// What to look for, and how: the text typed in a [`FindBar`] and its three options.  A
/// [`Searchable`] widget gets it in [`Searchable::find_all`]; [`SearchQuery::find_in`] does the
/// matching for widgets that search plain text.
///
/// More options may come in later releases, so build one with [`SearchQuery::new`] and set the
/// fields.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct SearchQuery {
    /// The text to find, or the regular expression when [`SearchQuery::regex`] is set.
    pub text: String,
    /// `true` to match upper and lower case exactly; otherwise case is ignored.
    pub match_case: bool,
    /// `true` to keep only matches with no letter, digit, or `_` just before or after them.
    pub whole_word: bool,
    /// `true` to read [`SearchQuery::text`] as a regular expression, in
    /// [`regex`](https://docs.rs/regex) syntax.
    pub regex: bool,
}

impl SearchQuery {
    /// Makes a query for `text` with every option off: case is ignored, matches may be inside
    /// words, and the text is taken literally.
    ///
    /// # Arguments
    ///
    /// * `text` - The text to find.
    ///
    /// # Returns
    ///
    /// The query.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// Tells whether the query can be searched for: `false` for a regular expression that does
    /// not compile, `true` otherwise (an empty query is valid and finds nothing).
    ///
    /// # Returns
    ///
    /// `true` if the query is valid.
    pub fn is_valid(&self) -> bool {
        self.text.is_empty() || self.compile().is_some()
    }

    /// Finds every match of the query in `text`, from the start, without overlaps.  Empty
    /// matches (a regular expression such as `a*`) are left out.
    ///
    /// # Arguments
    ///
    /// * `text` - The text to search.
    ///
    /// # Returns
    ///
    /// The byte range of each match in `text`, in order; empty for an empty or invalid query.
    pub fn find_in(&self, text: &str) -> Vec<Range<usize>> {
        if self.text.is_empty() {
            return Vec::new();
        }

        let Some(pattern) = self.compile() else {
            return Vec::new();
        };

        pattern
            .find_iter(text)
            .map(|found| found.range())
            .filter(|range| !range.is_empty())
            .filter(|range| !self.whole_word || is_whole_word(text, range))
            .collect()
    }

    /// Builds the regular expression for the query.
    ///
    /// # Returns
    ///
    /// The expression, or `None` if it does not compile.
    fn compile(&self) -> Option<Regex> {
        let pattern = if self.regex {
            self.text.clone()
        } else {
            regex::escape(&self.text)
        };

        RegexBuilder::new(&pattern)
            .case_insensitive(!self.match_case)
            .build()
            .ok()
    }
}

/// Tells whether a character is part of a word, for the whole-word option.
///
/// # Arguments
///
/// * `c` - The character.
///
/// # Returns
///
/// `true` for a letter, a digit, or `_`.
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Tells whether a match stands on its own: no word character just before or after it.
///
/// # Arguments
///
/// * `text` - The text searched.
/// * `range` - The match's byte range.
///
/// # Returns
///
/// `true` if the match is a whole word.
fn is_whole_word(text: &str, range: &Range<usize>) -> bool {
    let before = text[..range.start].chars().next_back();
    let after = text[range.end..].chars().next();

    !before.is_some_and(is_word_char) && !after.is_some_and(is_word_char)
}

/// A widget a [`FindBar`] can search: it finds every match, selects one, and replaces.
///
/// Matches are byte ranges into the text [`Searchable::search_text`] returns.  Only
/// `search_text`, `select_match`, and `replace_match` must be written; `find_all` searches the
/// text with [`SearchQuery::find_in`], and `replace_all` replaces the matches one at a time from
/// the last.  `TextArea` implements it; bind other widgets with [`FindBar::attach_to`].
pub trait Searchable {
    /// Returns the text searched, as one string; a widget with lines joins them with `\n`.
    ///
    /// # Returns
    ///
    /// The text.
    fn search_text(&self) -> String;

    /// Finds every match of a query.
    ///
    /// # Arguments
    ///
    /// * `query` - What to look for.
    ///
    /// # Returns
    ///
    /// The byte range of each match in [`Searchable::search_text`], in order.
    fn find_all(&self, query: &SearchQuery) -> Vec<Range<usize>> {
        query.find_in(&self.search_text())
    }

    /// Selects a match and brings it into view, emitting nothing.
    ///
    /// # Arguments
    ///
    /// * `range` - The match's byte range in [`Searchable::search_text`].
    fn select_match(&mut self, range: Range<usize>);

    /// Replaces one match, as one edit the user can undo.
    ///
    /// # Arguments
    ///
    /// * `range` - The match's byte range in [`Searchable::search_text`].
    /// * `with` - The replacement; may be empty.
    /// * `ctx` - The context used to emit the widget's change events.
    ///
    /// # Returns
    ///
    /// `true` if the text changed; `false` if the widget is read-only.
    fn replace_match(&mut self, range: Range<usize>, with: &str, ctx: &mut EventCtx) -> bool;

    /// Replaces several matches.
    ///
    /// # Arguments
    ///
    /// * `matches` - The byte ranges, in order and not overlapping, as
    ///   [`Searchable::find_all`] returns them.
    /// * `with` - The replacement; may be empty.
    /// * `ctx` - The context used to emit the widget's change events.
    ///
    /// # Returns
    ///
    /// How many matches were replaced.
    fn replace_all(&mut self, matches: &[Range<usize>], with: &str, ctx: &mut EventCtx) -> usize {
        matches
            .iter()
            .rev()
            .filter(|range| self.replace_match((*range).clone(), with, ctx))
            .count()
    }
}

/// Finds the line and column of a byte offset in text whose lines are joined with `\n`.
///
/// # Arguments
///
/// * `text` - The text.
/// * `offset` - The byte offset; past the end means the end.
///
/// # Returns
///
/// The position, with the column in `char`s.
fn position_at(text: &str, offset: usize) -> TextPosition {
    let before = &text[..floor_char_boundary(text, offset)];
    let line = before.matches('\n').count();
    let start = before.rfind('\n').map_or(0, |n| n + 1);

    TextPosition::new(line, before[start..].chars().count())
}

/// Moves a byte offset back to the start of the character it is in.
///
/// # Arguments
///
/// * `text` - The text.
/// * `offset` - The byte offset.
///
/// # Returns
///
/// The offset, at most `text.len()`, on a character boundary.
fn floor_char_boundary(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());

    while !text.is_char_boundary(offset) {
        offset -= 1;
    }

    offset
}

/// Replaces the whole text of a text area as one edit, so it is one undo step and emits
/// `TextChanged`.
///
/// # Arguments
///
/// * `area` - The text area.
/// * `text` - The new text.
/// * `ctx` - The context used to emit `TextChanged`.
fn replace_whole_text(area: &mut TextArea, text: &str, ctx: &mut EventCtx) {
    let old = area.text();

    area.select(TextPosition::new(0, 0), position_at(&old, old.len()));

    // Inserting nothing changes nothing, so emptying the area is done directly.
    if !area.insert_text(text, ctx) {
        area.set_text(text);
        ctx.emit(Event::TextChanged { id: area.get_id() });
    }
}

impl Searchable for TextArea {
    /// Returns the text, with `\n` between lines.
    ///
    /// # Returns
    ///
    /// The text.
    fn search_text(&self) -> String {
        self.text()
    }

    /// Selects a match, with the caret at its end, and scrolls it into view.
    ///
    /// # Arguments
    ///
    /// * `range` - The match's byte range.
    fn select_match(&mut self, range: Range<usize>) {
        let text = self.text();

        self.select(
            position_at(&text, range.start),
            position_at(&text, range.end),
        );
        self.set_invalidated(true);
    }

    /// Replaces a match as one undo step, and leaves the caret after the replacement.  A
    /// read-only area changes nothing.
    ///
    /// # Arguments
    ///
    /// * `range` - The match's byte range.
    /// * `with` - The replacement.
    /// * `ctx` - The context used to emit `TextChanged`.
    ///
    /// # Returns
    ///
    /// `true` if the text changed.
    fn replace_match(&mut self, range: Range<usize>, with: &str, ctx: &mut EventCtx) -> bool {
        let text = self.text();

        if self.is_read_only() || range.start > range.end || range.end > text.len() {
            return false;
        }

        if with.is_empty() {
            let start = floor_char_boundary(&text, range.start);
            let end = floor_char_boundary(&text, range.end);
            let mut changed = text.clone();

            changed.replace_range(start..end, "");
            replace_whole_text(self, &changed, ctx);

            let caret = position_at(&changed, start);

            self.select(caret, caret);
        } else {
            self.select(
                position_at(&text, range.start),
                position_at(&text, range.end),
            );
            self.insert_text(with, ctx);
        }

        self.set_invalidated(true);
        true
    }

    /// Replaces every match at once, so Replace All is one undo step.  A read-only area changes
    /// nothing.
    ///
    /// # Arguments
    ///
    /// * `matches` - The byte ranges, in order and not overlapping.
    /// * `with` - The replacement.
    /// * `ctx` - The context used to emit `TextChanged`.
    ///
    /// # Returns
    ///
    /// How many matches were replaced.
    fn replace_all(&mut self, matches: &[Range<usize>], with: &str, ctx: &mut EventCtx) -> usize {
        if self.is_read_only() || matches.is_empty() {
            return 0;
        }

        let text = self.text();
        let mut changed = String::with_capacity(text.len());
        let mut copied = 0;
        let mut count = 0;

        for range in matches {
            let start = floor_char_boundary(&text, range.start);
            let end = floor_char_boundary(&text, range.end);

            if start < copied || end < start {
                continue;
            }

            changed.push_str(&text[copied..start]);
            changed.push_str(with);
            copied = end;
            count += 1;
        }

        changed.push_str(&text[copied..]);

        if count > 0 {
            replace_whole_text(self, &changed, ctx);
            self.set_invalidated(true);
        }

        count
    }
}

/// Reaches the widget a bar searches, by its type.
type Lookup = for<'a> fn(&'a mut WidgetCache, WidgetId) -> Option<&'a mut dyn Searchable>;

/// Reaches a widget of type `T` as a [`Searchable`].
///
/// # Arguments
///
/// * `cache` - The window's widgets.
/// * `id` - The widget.
///
/// # Returns
///
/// The widget, or `None` if it is gone or of another type.
fn lookup<T: Widget + Searchable>(
    cache: &mut WidgetCache,
    id: WidgetId,
) -> Option<&mut dyn Searchable> {
    cache
        .get_as_mut::<T>(id)
        .map(|widget| widget as &mut dyn Searchable)
}

/// What the bar was asked to do; it is done in [`Composite::sync_parts`], which can reach the
/// bound widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    /// Count the matches again and select the one at or after the current one.
    Refresh,
    /// Select the next match.
    Next,
    /// Select the previous match.
    Previous,
    /// Replace the current match.
    Replace,
    /// Replace every match.
    ReplaceAll,
}

/// A find and replace bar bound to a `TextArea` or another [`Searchable`] widget.  See the
/// [module documentation](self).
pub struct FindBar {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The parts.
    parts: PartList,
    /// The widget searched.
    target: Option<WidgetId>,
    /// Reaches the widget searched by its type.
    lookup: Lookup,
    /// `true` while the replace row shows.
    replace_shown: bool,
    /// The query the matches were last counted for.
    query: SearchQuery,
    /// The matches last found.
    matches: Vec<Range<usize>>,
    /// The selected match, an index into `matches`.
    current: Option<usize>,
    /// Where the selected match starts, so the next search starts there.
    anchor: usize,
    /// What to do on the next [`Composite::sync_parts`].
    pending: Option<Command>,
    /// `true` when the text to find or an option changed.
    query_changed: bool,
}

impl fmt::Debug for FindBar {
    /// Writes the target, the query, and the matches.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FindBar")
            .field("core", &self.core)
            .field("target", &self.target)
            .field("replace_shown", &self.replace_shown)
            .field("query", &self.query)
            .field("matches", &self.matches)
            .field("current", &self.current)
            .finish_non_exhaustive()
    }
}

impl Default for FindBar {
    /// Makes a bar bound to nothing.
    ///
    /// # Returns
    ///
    /// The bar.
    fn default() -> Self {
        Self::new()
    }
}

impl FindBar {
    /// Makes a bar bound to nothing yet; [`FindBar::set_target`] binds it to a `TextArea`.
    ///
    /// # Returns
    ///
    /// The new `FindBar`.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(DEFAULT_WIDTH, ONE_ROW));

        core.set_event_mask(EventMask::KEYBOARD);

        let mut bar = Self {
            core,
            parts: PartList::new(),
            target: None,
            lookup: lookup::<TextArea>,
            replace_shown: false,
            query: SearchQuery::default(),
            matches: Vec::new(),
            current: None,
            anchor: 0,
            pending: None,
            query_changed: false,
        };

        bar.set_color(PANEL);
        bar
    }

    /// Makes a bar that searches a `TextArea`.
    ///
    /// # Arguments
    ///
    /// * `target` - The text area's ID.
    ///
    /// # Returns
    ///
    /// The new `FindBar`.
    pub fn attach(target: WidgetId) -> Self {
        Self::attach_to::<TextArea>(target)
    }

    /// Makes a bar that searches a widget of type `T`, which implements [`Searchable`]: use it
    /// for a widget of your own, or any other than a `TextArea`.
    ///
    /// # Arguments
    ///
    /// * `target` - The widget's ID.
    ///
    /// # Returns
    ///
    /// The new `FindBar`.
    pub fn attach_to<T: Widget + Searchable>(target: WidgetId) -> Self {
        let mut bar = Self::new();

        bar.target = Some(target);
        bar.lookup = lookup::<T>;
        bar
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
    /// The bar, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width; 540 pixels by default.  The height follows the rows: 38 pixels, or 70
    /// with the replace row.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    ///
    /// # Returns
    ///
    /// The bar, for chaining.
    #[must_use]
    pub fn width(mut self, width: u32) -> Self {
        self.set_size(size(width, self.height()));
        self
    }

    /// Shows or hides the replace row from the start; hidden by default.
    ///
    /// # Arguments
    ///
    /// * `shown` - `true` to show it.
    ///
    /// # Returns
    ///
    /// The bar, for chaining.
    #[must_use]
    pub fn with_replace(mut self, shown: bool) -> Self {
        self.set_replace_shown(shown);
        self
    }

    /// Shows or hides the replace row.
    ///
    /// # Arguments
    ///
    /// * `shown` - `true` to show it.
    pub fn set_replace_shown(&mut self, shown: bool) {
        if self.replace_shown != shown {
            self.replace_shown = shown;
            self.set_size(size(self.get_size().w, self.height()));
            self.request_arrange_parts();
            self.set_invalidated(true);
        }
    }

    /// Tells whether the replace row shows.
    ///
    /// # Returns
    ///
    /// `true` if it shows.
    pub fn is_replace_shown(&self) -> bool {
        self.replace_shown
    }

    /// Returns the widget the bar searches.
    ///
    /// # Returns
    ///
    /// Its ID, or `None` while the bar is bound to nothing.
    pub fn target(&self) -> Option<WidgetId> {
        self.target
    }

    /// Binds the bar to a `TextArea`, or to nothing.  Use [`FindBar::attach_to`] for other
    /// widgets.
    ///
    /// # Arguments
    ///
    /// * `target` - The text area's ID, or `None`.
    pub fn set_target(&mut self, target: impl Into<Option<WidgetId>>) {
        self.target = target.into();
        self.lookup = lookup::<TextArea>;
        self.matches.clear();
        self.current = None;
        self.anchor = 0;
    }

    /// Shows a bar, with or without its replace row, puts the focus in its find field, and
    /// selects the text there so typing replaces it.  The matches are counted again, and the one
    /// at or after the last one selected is selected in the bound widget.  This is what Ctrl+F
    /// and Ctrl+H do once [`FindBarCallbacks::install_find_bars`] has been called.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `id` - The bar.
    /// * `replace` - `true` to show the replace row, `false` to hide it.
    ///
    /// # Returns
    ///
    /// `true` if `id` is a find bar.
    pub fn open(cache: &mut WidgetCache, id: WidgetId, replace: bool) -> bool {
        let Some(bar) = cache.get_as_mut::<FindBar>(id) else {
            return false;
        };

        bar.set_replace_shown(replace);
        bar.set_hidden(false);
        bar.set_invalidated(true);
        bar.pending = Some(Command::Refresh);
        bar.request_arrange_parts();

        if let Some(field) = bar.parts.get(FIND) {
            if let Some(text_field) = cache.get_as_mut::<TextField>(field) {
                let length = text_field.text().chars().count();

                text_field.select(0..length);
            }

            cache.set_focus(field);
        }

        true
    }

    /// Hides a bar and gives the focus back to the widget it searches, as Escape and × do.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `id` - The bar.
    ///
    /// # Returns
    ///
    /// `true` if `id` is a find bar.
    pub fn close(cache: &mut WidgetCache, id: WidgetId) -> bool {
        let Some(bar) = cache.get_as_mut::<FindBar>(id) else {
            return false;
        };
        let target = bar.target;

        bar.set_hidden(true);

        if let Some(target) = target {
            cache.set_focus(target);
        }

        true
    }

    /// Returns the bar's height for the rows it shows.
    ///
    /// # Returns
    ///
    /// 38 pixels, or 70 with the replace row.
    fn height(&self) -> u32 {
        if self.replace_shown {
            TWO_ROWS
        } else {
            ONE_ROW
        }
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

    /// Hides the bar and asks for the focus to go back to the bound widget.
    ///
    /// # Arguments
    ///
    /// * `ctx` - Moves the focus.
    fn hide(&mut self, ctx: &mut EventCtx) {
        self.set_hidden(true);

        if let Some(target) = self.target {
            ctx.request_focus(target);
        }
    }

    /// Reads the text to find and the options from the parts.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    ///
    /// # Returns
    ///
    /// The query the parts describe.
    fn read_query(&self, cache: &WidgetCache) -> SearchQuery {
        let checked = |name: &str| {
            self.parts
                .get(name)
                .and_then(|id| cache.get_as::<CheckBox>(id))
                .is_some_and(CheckBox::is_checked)
        };

        SearchQuery {
            text: self.field_text(cache, FIND),
            match_case: checked(MATCH_CASE),
            whole_word: checked(WHOLE_WORD),
            regex: checked(REGEX),
        }
    }

    /// Reads the text of a field part.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `name` - The part: `"find"` or `"replacement"`.
    ///
    /// # Returns
    ///
    /// The text, empty if the part is missing.
    fn field_text(&self, cache: &WidgetCache, name: &str) -> String {
        self.parts
            .get(name)
            .and_then(|id| cache.get_as::<TextField>(id))
            .map(TextField::text)
            .unwrap_or_default()
    }

    /// Picks the first match starting at or after `from` (after it, when `after` is set), going
    /// round to the first match.
    ///
    /// # Arguments
    ///
    /// * `from` - The byte offset to start at.
    /// * `after` - `true` to skip a match starting exactly at `from`.
    fn pick_forward(&mut self, from: usize, after: bool) {
        let found = self
            .matches
            .iter()
            .position(|m| m.start > from || (!after && m.start == from));

        self.current = found.or(if self.matches.is_empty() {
            None
        } else {
            Some(0)
        });
    }

    /// Picks the last match starting before `from`, going round to the last match.
    ///
    /// # Arguments
    ///
    /// * `from` - The byte offset.
    fn pick_backward(&mut self, from: usize) {
        let found = self.matches.iter().rposition(|m| m.start < from);

        self.current = found.or(self.matches.len().checked_sub(1));
    }

    /// Does the pending command, or a new search, on the bound widget.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `ctx` - Emits the bound widget's change events.
    /// * `command` - What to do; `None` after the query changed.
    ///
    /// # Returns
    ///
    /// How many matches were replaced.
    fn run(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        command: Option<Command>,
    ) -> usize {
        let replacement = self.field_text(cache, REPLACEMENT);
        let had_current = self.current.is_some();
        let Some(target) = self.target.and_then(|target| (self.lookup)(cache, target)) else {
            self.matches.clear();
            self.current = None;
            return 0;
        };

        self.matches = target.find_all(&self.query);
        // An index into the old matches means nothing now; each command picks again.
        self.current = None;

        let mut replaced = 0;

        match command {
            None | Some(Command::Refresh) => self.pick_forward(self.anchor, false),
            Some(Command::Next) => self.pick_forward(self.anchor, had_current),
            Some(Command::Previous) => self.pick_backward(self.anchor),
            Some(Command::Replace) => {
                let current = self
                    .matches
                    .iter()
                    .position(|m| had_current && m.start == self.anchor);

                if let Some(index) = current {
                    let range = self.matches[index].clone();

                    if target.replace_match(range.clone(), &replacement, ctx) {
                        replaced = 1;
                        self.matches = target.find_all(&self.query);
                        self.pick_forward(range.start + replacement.len(), false);
                    } else {
                        // Read-only: the match stays selected.
                        self.current = Some(index);
                    }
                } else {
                    // Nothing selected yet: select the match a Replace would change.
                    self.pick_forward(self.anchor, false);
                }
            }
            Some(Command::ReplaceAll) => {
                let matches = std::mem::take(&mut self.matches);

                replaced = target.replace_all(&matches, &replacement, ctx);
                self.matches = target.find_all(&self.query);

                if replaced == 0 {
                    // Read-only: nothing changed, so the selection stays where it was.
                    self.pick_forward(self.anchor, false);
                } else {
                    self.anchor = 0;
                }
            }
        }

        if let Some(index) = self.current {
            let range = self.matches[index].clone();

            self.anchor = range.start;
            target.select_match(range);
        }

        replaced
    }

    /// Returns what the count shows.
    ///
    /// # Returns
    ///
    /// `2 of 3`, `3 matches`, `No matches`, `Invalid pattern`, or nothing for an empty query.
    fn count_text(&self) -> String {
        if self.query.text.is_empty() {
            String::new()
        } else if !self.query.is_valid() {
            "Invalid pattern".to_string()
        } else if self.matches.is_empty() {
            "No matches".to_string()
        } else if let Some(index) = self.current {
            format!("{} of {}", index + 1, self.matches.len())
        } else if self.matches.len() == 1 {
            "1 match".to_string()
        } else {
            format!("{} matches", self.matches.len())
        }
    }
}

impl Widget for FindBar {
    /// Returns the bar's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the bar's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Fills the bar's background; the parts draw the rest.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, self.style().background.unwrap_or(self.get_color()));
    }

    /// Describes the bar to a screen reader.
    ///
    /// # Returns
    ///
    /// A group; the fields, buttons, and check boxes inside it describe themselves.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group)
    }

    /// Gives the cache the bar as a composite, so it builds and arranges the parts.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Gives the cache the bar as a composite, for changing.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }

    /// Goes to the next match on Return, the previous one on Shift+Return, and hides the bar on
    /// Escape.  The keys bubble up from the parts.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Moves the focus when the bar hides.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for those keys, [`Propagation::Continue`] otherwise.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let Event::KeyPressed { key, modifiers, .. } = event else {
            return Propagation::Continue;
        };

        match key {
            Key::Return | Key::KpEnter if modifiers.contains(Modifiers::SHIFT) => {
                self.ask(Command::Previous);
            }
            Key::Return | Key::KpEnter => self.ask(Command::Next),
            Key::Escape => self.hide(ctx),
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }

    /// Lists the core properties, `target` (`-1` while unbound), and `replace`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::int("target", self.target.map_or(-1, i64::from)));
        list.push(Property::bool("replace", self.replace_shown));
        list
    }

    /// Sets a property by name.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value; a negative `target` unbinds.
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
            "target" => {
                let target = WidgetId::try_from(expect_int(name, value)?).ok();
                let changed = self.target != target;

                if changed {
                    self.set_target(target);
                }

                Ok(changed)
            }
            "replace" => {
                let shown = expect_bool(name, value)?;
                let changed = self.replace_shown != shown;

                self.set_replace_shown(shown);
                Ok(changed)
            }
            _ => set_core_property(self, name, value),
        }
    }
}

/// Makes a label part.
///
/// # Arguments
///
/// * `text` - The label.
/// * `color` - The text color.
///
/// # Returns
///
/// The `Text`.
fn label(text: &str, color: Color) -> Text {
    let mut label = Text::new(text)
        .font(Font::new("", LABEL_FONT, FontStyle::NORMAL))
        .font_color(color);

    label.set_color(PANEL);
    label
}

/// Makes an option check box with a tooltip that names the option.
///
/// # Arguments
///
/// * `text` - The short label shown.
/// * `tooltip` - The option's full name.
///
/// # Returns
///
/// The `CheckBox`.
fn option(text: &str, tooltip: &str) -> CheckBox {
    let mut check = CheckBox::new(text);

    check.set_color(PANEL);
    check.set_tooltip(tooltip);
    check
}

impl Composite for FindBar {
    /// Adds the parts: the find row, then the replace row, hidden unless it shows.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        parts.add(FIND_LABEL, label("Find:", Color::BLACK));
        parts.add(FIND, TextField::new());

        let mut previous = GlyphButton::new('▲');
        let mut next = GlyphButton::new('▼');

        previous.set_tooltip("Previous match (Shift+Return)");
        next.set_tooltip("Next match (Return)");
        parts.add(PREVIOUS, previous);
        parts.add(NEXT, next);
        parts.add(COUNT, label("", DARK));
        parts.add(MATCH_CASE, option("Aa", "Match case"));
        parts.add(WHOLE_WORD, option("Word", "Whole word"));
        parts.add(REGEX, option(".*", "Regular expression"));

        let mut close = GlyphButton::new('×').font_color(DARK);
        let mut flat = StateStyle::default();

        flat.border_width = Some(0);
        flat.background = Some(PANEL);

        close.set_style(VisualState::empty(), flat);
        close.set_tooltip("Close (Escape)");
        parts.add(CLOSE, close);

        let mut replace_label = label("Replace:", Color::BLACK);
        let mut replacement = TextField::new();
        let mut replace = Button::new("Replace").without_mnemonic();
        let mut replace_all = Button::new("Replace All").without_mnemonic();

        replace_label.set_hidden(!self.replace_shown);
        replacement.set_hidden(!self.replace_shown);
        replace.set_hidden(!self.replace_shown);
        replace_all.set_hidden(!self.replace_shown);
        parts.add(REPLACE_LABEL, replace_label);
        parts.add(REPLACEMENT, replacement);
        parts.add(REPLACE, replace);
        parts.add(REPLACE_ALL, replace_all);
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

    /// Notes what a part asked for; [`Composite::sync_parts`] does it, since it can reach the
    /// bound widget.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `ctx` - Moves the focus when × hides the bar.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        match (self.parts.name_of(part), event) {
            (Some(FIND), Event::TextChanged { .. })
            | (Some(MATCH_CASE | WHOLE_WORD | REGEX), Event::Toggled { .. }) => {
                self.query_changed = true;
                self.request_arrange_parts();
            }
            (Some(PREVIOUS), Event::Clicked { .. }) => self.ask(Command::Previous),
            (Some(NEXT), Event::Clicked { .. }) => self.ask(Command::Next),
            (Some(REPLACE), Event::Clicked { .. }) => self.ask(Command::Replace),
            (Some(REPLACE_ALL), Event::Clicked { .. }) => self.ask(Command::ReplaceAll),
            (Some(CLOSE), Event::Clicked { .. }) => self.hide(ctx),
            _ => {}
        }
    }

    /// Searches again after the query changed, does the command asked for, shows the count,
    /// shows or hides the replace row, and posts [`SearchChanged`] and [`Replaced`].
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `ctx` - Posts the events, and emits the bound widget's.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let query_changed = std::mem::take(&mut self.query_changed);
        let command = self.pending.take();

        if query_changed {
            let query = self.read_query(cache);

            if query == self.query {
                // Typed and erased again: nothing to report.
            } else {
                self.query = query;
                self.run(cache, ctx, None);
                ctx.post(
                    EventTarget::ApplicationOnly,
                    SearchChanged {
                        id: self.get_id(),
                        matches: self.matches.len(),
                    },
                );
            }
        }

        if let Some(command) = command {
            let replaced = self.run(cache, ctx, Some(command));

            if replaced > 0 {
                ctx.post(
                    EventTarget::ApplicationOnly,
                    Replaced {
                        id: self.get_id(),
                        count: replaced,
                    },
                );
            }
        }

        let count = self.count_text();

        if let Some(label) = self
            .parts
            .get(COUNT)
            .and_then(|id| cache.get_as_mut::<Text>(id))
            && label.get_text() != count
        {
            label.set_text(count);
            label.set_invalidated(true);
        }

        for name in REPLACE_ROW {
            if let Some(part) = self.parts.get(name).and_then(|id| cache.get_mut(id))
                && part.is_hidden() == self.replace_shown
            {
                part.set_hidden(!self.replace_shown);
                part.set_invalidated(true);
            }
        }

        let wanted = size(self.get_size().w, self.height());

        if self.get_size() != wanted {
            self.set_size(wanted);
        }
    }

    /// Mirrors the parts in a right-to-left bar.
    ///
    /// # Returns
    ///
    /// `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Places the find row along the top, as in the mockup, with × at the right end, and the
    /// replace row under it.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let width = self.get_size().w;
        let top = GAP as i32;
        let second = (GAP + ROW + GAP) as i32;
        let glyph_top = top + 4;
        let check_top = top + 3;
        let places = [
            (FIND_LABEL, Rect::new(10, top + 5, 48, 16)),
            (FIND, Rect::new(60, top, 160, ROW)),
            (PREVIOUS, Rect::new(224, glyph_top, 18, 18)),
            (NEXT, Rect::new(244, glyph_top, 18, 18)),
            (COUNT, Rect::new(270, top + 5, 58, 16)),
            (MATCH_CASE, Rect::new(330, check_top, 56, 20)),
            (WHOLE_WORD, Rect::new(390, check_top, 66, 20)),
            (REGEX, Rect::new(460, check_top, 44, 20)),
            (
                CLOSE,
                Rect::new(width.saturating_sub(30) as i32, glyph_top, 20, 18),
            ),
            (REPLACE_LABEL, Rect::new(10, second + 5, 50, 16)),
            (REPLACEMENT, Rect::new(60, second, 160, ROW)),
            (REPLACE, Rect::new(224, second, 70, ROW)),
            (REPLACE_ALL, Rect::new(300, second, 90, ROW)),
        ];

        places
            .into_iter()
            .filter_map(|(name, rect)| self.parts.get(name).map(|id| (id, rect)))
            .collect()
    }
}

/// Finds the bar Ctrl+F or Ctrl+H opens: the one bound to the focused widget or one of its
/// parents, or holding the focus; otherwise the first bar in the window.
///
/// # Arguments
///
/// * `cache` - The window's widgets.
///
/// # Returns
///
/// The bar, or `None` if the window has none.
fn bar_for_focus(cache: &WidgetCache) -> Option<WidgetId> {
    let bars: Vec<(WidgetId, Option<WidgetId>)> = (0..cache.len() as WidgetId)
        .filter_map(|id| cache.get_as::<FindBar>(id).map(|bar| (id, bar.target)))
        .collect();
    let mut widget = cache.focused();

    // A widget's chain of parents ends at the root; the count guards against a loop.
    for _ in 0..cache.len() {
        let Some(id) = widget else {
            break;
        };

        if let Some(&(bar, _)) = bars
            .iter()
            .find(|&&(bar, target)| bar == id || target == Some(id))
        {
            return Some(bar);
        }

        if id == ROOT_WIDGET_ID {
            break;
        }

        widget = cache.get(id).map(|w| w.get_parent());
    }

    bars.first().map(|&(bar, _)| bar)
}

/// Returns the shortcut that opens a bar with its replace row: Ctrl+H, or Cmd+Option+F on
/// macOS, where Cmd+H hides the application.
///
/// # Returns
///
/// The shortcut.
fn replace_shortcut() -> Shortcut {
    if cfg!(target_os = "macos") {
        Shortcut::new(Key::Char('f'), Modifiers::GUI | Modifiers::ALT)
    } else {
        Shortcut::new(Key::Char('h'), Modifiers::CTRL)
    }
}

/// Callbacks for [`FindBar`]s, added to the [`Engine`].
pub trait FindBarCallbacks<S> {
    /// Registers Ctrl+F (Cmd+F on macOS), which opens a find bar, and Ctrl+H (Cmd+Option+F on
    /// macOS), which opens it with its replace row, as actions.  The bar opened is the one bound
    /// to the widget with the focus (or a parent of it), or holding the focus; without one, the
    /// first bar in the window.  Call it once, after the window is made; bars added later are
    /// found too.
    fn install_find_bars(&mut self);

    /// Registers a callback that runs each time the user changes the text to find or an option
    /// of a bar.
    ///
    /// # Arguments
    ///
    /// * `id` - The [`FindBar`].
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the change.
    fn on_search_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &SearchChanged) + 'static;

    /// Registers a callback that runs each time Replace or Replace All of a bar replaced text.
    ///
    /// # Arguments
    ///
    /// * `id` - The [`FindBar`].
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the replacement.
    fn on_replace<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &Replaced) + 'static;
}

impl<S: 'static> FindBarCallbacks<S> for Engine<S> {
    /// See [`FindBarCallbacks::install_find_bars`].
    fn install_find_bars(&mut self) {
        let find = self.add_action(Action::new("Find").shortcut(StandardShortcut::Find.shortcut()));
        let replace = self.add_action(Action::new("Replace").shortcut(replace_shortcut()));

        for (action, with_replace) in [(find, false), (replace, true)] {
            self.on_action(action, move |_state, ui| {
                let cache = ui.widgets();

                if let Some(bar) = bar_for_focus(cache) {
                    FindBar::open(cache, bar, with_replace);
                }
            });
        }
    }

    /// See [`FindBarCallbacks::on_search_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The bar.
    /// * `callback` - The callback.
    fn on_search_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &SearchChanged) + 'static,
    {
        self.on_custom::<SearchChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, changed);
            }
        });
    }

    /// See [`FindBarCallbacks::on_replace`].
    ///
    /// # Arguments
    ///
    /// * `id` - The bar.
    /// * `callback` - The callback.
    fn on_replace<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &Replaced) + 'static,
    {
        self.on_custom::<Replaced, _>(move |state, ui, _source, replaced| {
            if replaced.id == id {
                callback(state, ui, replaced);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_literal_query_ignores_case_by_default() {
        let query = SearchQuery::new("item");

        assert_eq!(query.find_in("Item item ITEM"), vec![0..4, 5..9, 10..14]);
    }

    #[test]
    fn match_case_keeps_only_the_exact_case() {
        let query = SearchQuery {
            match_case: true,
            ..SearchQuery::new("item")
        };

        assert_eq!(query.find_in("Item item ITEM"), vec![5..9]);
    }

    #[test]
    fn whole_word_skips_matches_inside_words() {
        let query = SearchQuery {
            whole_word: true,
            ..SearchQuery::new("item")
        };

        assert_eq!(
            query.find_in("items item item_x (item)"),
            vec![6..10, 19..23]
        );
    }

    #[test]
    fn a_literal_query_takes_special_characters_literally() {
        assert_eq!(SearchQuery::new("a.b").find_in("a.b axb"), vec![0..3]);
    }

    #[test]
    fn a_regular_expression_matches_its_pattern() {
        let query = SearchQuery {
            regex: true,
            ..SearchQuery::new("i[a-z]+m")
        };

        assert_eq!(query.find_in("item idem i9m"), vec![0..4, 5..9]);
    }

    #[test]
    fn an_invalid_regular_expression_finds_nothing() {
        let query = SearchQuery {
            regex: true,
            ..SearchQuery::new("(unclosed")
        };

        assert!(!query.is_valid());
        assert!(query.find_in("(unclosed").is_empty());
        assert!(SearchQuery::new("(unclosed").is_valid());
    }

    #[test]
    fn empty_matches_and_empty_queries_are_left_out() {
        let query = SearchQuery {
            regex: true,
            ..SearchQuery::new("x*")
        };

        assert_eq!(query.find_in("ab xx"), vec![3..5]);
        assert!(SearchQuery::new("").find_in("anything").is_empty());
    }

    #[test]
    fn positions_count_lines_and_characters() {
        let text = "ab\nçd\n";

        assert_eq!(position_at(text, 0), TextPosition::new(0, 0));
        assert_eq!(position_at(text, 3), TextPosition::new(1, 0));
        assert_eq!(position_at(text, 5), TextPosition::new(1, 1));
        // Inside `ç` (two bytes), the position moves back to its start.
        assert_eq!(position_at(text, 4), TextPosition::new(1, 0));
        assert_eq!(position_at(text, 99), TextPosition::new(2, 0));
    }
}
