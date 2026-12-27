// New Password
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

//! # Character picker
//!
//! A searchable grid of the characters that aren't on the keyboard: arrows, dashes, accented
//! letters, math, and more.
//!
//! ```text
//!  ┌──────────────┐ ┌───────────────┐
//!  │ Arrows     ▼ │ │ Search names  │
//!  └──────────────┘ └───────────────┘
//!  ┌──┬──┬──┬──┬──┬──┬──┬──┐ ┌──────────────────┐
//!  │← │↑ │→ │↓ │↔ │↕ │↖ │↗ │ │        →         │
//!  ├──┼──┼──┼──┼──┼──┼──┼──┤ │                  │
//!  │↘ │↙ │⇐ │⇑ │⇒ │⇓ │⇔ │⇕ │ │ RIGHTWARDS ARROW │
//!  └──┴──┴──┴──┴──┴──┴──┴──┘ │      U+2192      │
//!  Recent: [—] […] [•]       └──────────────────┘
//!                                    [ Insert ]
//! ```
//!
//! [`CharacterPicker`] is a [`Composite`] of a [`ChoiceButton`] with the blocks (the `blocks`
//! part), a field that searches the names (`search`), the grid (`grid`) and its [`ScrollBar`]
//! (`scroll`), the characters used last (`recent`), and a button (`insert`).  The picker itself
//! draws the preview, with the character's name and code point.
//!
//! The grid draws only the rows in view, however many characters the block has.
//!
//! # Which characters it has
//!
//! The names of about 2200 characters are built in, in English, from the Unicode Character
//! Database.  Whether one can be *drawn* depends on the font: the built-in Open Sans has the
//! letters, but few symbols and no arrows.  Register a font that has them, and pass it to
//! [`CharacterPicker::new`], or turn on the `parley` feature, which borrows missing characters
//! from the system's fonts.  The cell of a character no font has stays empty.
//!
//! # Mouse and keyboard
//!
//! | Input | What happens |
//! |---|---|
//! | Choose a block | lists its characters, and ends a search |
//! | Type in the search field | lists the characters of every block whose name has each of the words, and selects the first |
//! | Click a character, or use the arrow, page, Home, and End keys in the grid | shows it in the preview |
//! | Double-click a character, or press Space on it | inserts it |
//! | Click Insert, or press Return | inserts the character in the preview |
//!
//! # Events
//!
//! Inserting a character posts [`CharacterChosen`], whose callback
//! ([`CharacterPickerCallbacks::on_character_choose`]) gets the character, and puts it first
//! among the recent ones.  Looking through the characters, and setting one from code, emit
//! nothing.
//!
//! ```mermaid
//! flowchart LR
//!     Block[Choose a block] --> Grid
//!     Search[Search names] --> Grid
//!     Grid -->|click or arrow keys| Preview
//!     Recent -->|click| Preview
//!     Preview -->|Insert, Return, Space, or double-click| Chosen[CharacterChosen]
//!     Chosen --> Recent
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::font::Font;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::character_picker::{CharacterPicker, CharacterPickerCallbacks};
//!
//! let mut engine: Engine<String> = Engine::new(size(480, 250), 30);
//! let picker = engine.add_widget(CharacterPicker::new(Font::default()).value('é'));
//!
//! engine.on_character_choose(picker, |text, _ui, _id, ch| text.push(ch));
//!
//! let picker = engine.widgets().get_as::<CharacterPicker>(picker).unwrap();
//!
//! assert_eq!(picker.get_value(), Some('é'));
//! ```

use std::sync::LazyLock;

use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::layout::direction::mirror;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate, Wrap};
use pushrod::properties::{Property, core_properties, expect_text, set_core_property, track};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::choice_button::ChoiceButton;
use pushrod_widgets::scroll_bar::ScrollBar;
use pushrod_widgets::text_field::TextField;

use crate::color_picker::{enable_parts, write_text};
use crate::font_chooser::{font_with_property, style_name};

/// The name of the block chooser part.
const BLOCKS_PART: &str = "blocks";

/// The name of the search field part.
const SEARCH_PART: &str = "search";

/// The name of the grid part.
const GRID_PART: &str = "grid";

/// The name of the scroll bar part.
const SCROLL_PART: &str = "scroll";

/// The name of the part with the characters used last.
const RECENT_PART: &str = "recent";

/// The name of the Insert button part.
const INSERT_PART: &str = "insert";

/// Every part, in the order Tab visits them.
const PARTS: [&str; 6] = [
    BLOCKS_PART,
    SEARCH_PART,
    GRID_PART,
    SCROLL_PART,
    RECENT_PART,
    INSERT_PART,
];

/// The size of a picker made by [`CharacterPicker::new`], as in the mockup.
const SIZE: Size = Size { w: 480, h: 250 };

/// The space at the left of the parts, and where the grid and the preview start.
const LEFT: i32 = 12;

/// The top of the grid and of the preview.
const GRID_TOP: i32 = 48;

/// The grid's cells.
const GRID_CELLS: CellSize = CellSize {
    side: 35,
    pitch: 34,
    points: 18,
};

/// The cells of the characters used last.
const RECENT_CELLS: CellSize = CellSize {
    side: 28,
    pitch: 30,
    points: 14,
};

/// Where the characters used last start, after their label.
const RECENT_LEFT: i32 = 70;

/// How many characters used last are kept: as many as fit under the grid.
const MAX_RECENT: usize = 7;

/// The width of the scroll bar, between the grid and the preview.
const BAR_WIDTH: u32 = 12;

/// The space the preview takes at the right: its box, and the 14 pixels after it.
const PREVIEW_SPACE: u32 = 180;

/// The size of the preview.
const PREVIEW: Size = Size { w: 166, h: 140 };

/// The size of the character in the preview, in points.
const PREVIEW_POINTS: u16 = 52;

/// The size of the name, the code point, and the "Recent:" label, in points.
const LABEL_POINTS: u16 = 11;

/// The color of the name, the code point, and the "Recent:" label.
const DARK: Color = Color::RGBA(90, 90, 90, 255);

/// How many rows one notch of the wheel scrolls.
const WHEEL_ROWS: f32 = 1.0;

/// The picker's own properties, in the order a form sets them.
pub(crate) const PROPERTY_NAMES: [&str; 4] = ["font_family", "font_style", "value", "recent"];

/// The events a character picker emits, for the registry.
pub(crate) const CHARACTER_PICKER_EVENTS: &[EventInfo] = &[EventInfo::new(
    "CharacterChosen",
    "The user inserted a character.",
    EventKind::Custom,
    &[
        PayloadField::new("id", "WidgetId"),
        PayloadField::new("ch", "char"),
    ],
)
.default_event()
.with_callback("on_character_choose")];

/// The characters and their names; `scripts/generate_character_names.py` writes it.
const NAMES: &str = include_str!("character_names.txt");

/// The blocks, read from [`NAMES`] the first time a picker needs them.
static BLOCKS: LazyLock<Vec<Block>> = LazyLock::new(|| read_blocks(NAMES));

/// Characters that belong together, such as the arrows.
#[derive(Debug)]
struct Block {
    /// The name in the block chooser.
    name: &'static str,
    /// The characters and their names, in the order shown.
    characters: Vec<(char, &'static str)>,
}

/// Reads the table of names: `= Arrows` starts a block, and `2192 RIGHTWARDS ARROW` is a
/// character in it.
fn read_blocks(table: &'static str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();

    for line in table.lines() {
        let Some((code, name)) = line.split_once(' ') else {
            continue;
        };

        if code == "=" {
            blocks.push(Block {
                name,
                characters: Vec::new(),
            });
        } else if let Some(ch) = u32::from_str_radix(code, 16).ok().and_then(char::from_u32)
            && let Some(block) = blocks.last_mut()
        {
            block.characters.push((ch, name));
        }
    }

    blocks
}

/// Returns the block a character is in and its name, or `None` if the table doesn't have it.
fn find(ch: char) -> Option<(usize, &'static str)> {
    BLOCKS.iter().enumerate().find_map(|(index, block)| {
        let (_, name) = block.characters.iter().find(|(known, _)| *known == ch)?;

        Some((index, *name))
    })
}

/// Returns the characters whose names have every one of the words, in any case and order; first
/// those that have them side by side, as typed.
fn search(words: &str) -> Vec<char> {
    let words: Vec<String> = words.split_whitespace().map(str::to_uppercase).collect();
    let phrase = words.join(" ");
    let mut found: Vec<(char, &str)> = BLOCKS
        .iter()
        .flat_map(|block| block.characters.iter().copied())
        .filter(|(_, name)| words.iter().all(|word| name.contains(word.as_str())))
        .collect();

    // A stable sort: each half stays in the order of the blocks.
    found.sort_by_key(|(_, name)| !name.contains(&phrase));
    found.into_iter().map(|(ch, _)| ch).collect()
}

/// Returns a character's code point as the preview shows it, such as `U+2192`.
fn code_point(ch: char) -> String {
    format!("U+{:04X}", u32::from(ch))
}

/// Returns where a key moves to among characters laid out in rows.
///
/// # Arguments
///
/// * `key` - The key.
/// * `at` - The selected character's place, or `None` if none of these is selected.
/// * `count` - How many characters there are.
/// * `columns` - How many are in a row.
/// * `page` - How many rows a page key moves.
/// * `rtl` - Whether the rows run from right to left.
///
/// # Returns
///
/// The new place, or `None` for a key that doesn't move or when there are no characters.
fn moved(
    key: Key,
    at: Option<usize>,
    count: usize,
    columns: usize,
    page: usize,
    rtl: bool,
) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let up = |rows: usize| move |at: usize| at.saturating_sub(rows * columns).max(at % columns);
    let down = |rows: usize| {
        move |at: usize| {
            // The last row may be too short to have the same column.
            let row = (at / columns + rows).min(last / columns);

            (row * columns + at % columns).min(last)
        }
    };
    let place = |step: &dyn Fn(usize) -> usize| at.map_or(0, step);

    Some(match key {
        Key::Home => 0,
        Key::End => last,
        Key::Up => place(&up(1)),
        Key::Down => place(&down(1)),
        Key::PageUp => place(&up(page)),
        Key::PageDown => place(&down(page)),
        Key::Left | Key::Right if (key == Key::Left) == rtl => place(&|at| (at + 1).min(last)),
        Key::Left | Key::Right => place(&|at| at.saturating_sub(1)),
        _ => return None,
    })
}

/// Payload of the custom event posted when the user inserts a character with a
/// [`CharacterPicker`].  Receive it with [`CharacterPickerCallbacks::on_character_choose`], or
/// with `Engine::on_custom::<CharacterChosen, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharacterChosen {
    /// The character picker.
    pub id: WidgetId,
    /// The character to insert.
    pub ch: char,
}

/// Registers character picker callbacks, which get the character, on an [`Engine`].
pub trait CharacterPickerCallbacks<S> {
    /// Registers a callback that runs each time the user inserts a character: by a double-click,
    /// Space, Return, or the Insert button.
    ///
    /// # Arguments
    ///
    /// * `id` - The character picker.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the picker's ID, and
    ///   the character.
    fn on_character_choose<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, char) + 'static;
}

impl<S: 'static> CharacterPickerCallbacks<S> for Engine<S> {
    /// See [`CharacterPickerCallbacks::on_character_choose`].
    ///
    /// # Arguments
    ///
    /// * `id` - The character picker.
    /// * `callback` - The callback.
    fn on_character_choose<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, char) + 'static,
    {
        self.on_custom::<CharacterChosen, _>(move |state, ui, _source, chosen| {
            if chosen.id == id {
                callback(state, ui, id, chosen.ch);
            }
        });
    }
}

/// The measures of the cells characters are shown in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CellSize {
    /// The width and height of a cell, its border included.
    side: u32,
    /// The distance from one cell to the next; one less than `side` shares the border.
    pitch: u32,
    /// The size of the characters, in points.
    points: u16,
}

impl CellSize {
    /// Returns how many cells fit in a length, at least one.
    fn fitting(self, length: u32) -> u32 {
        ((length + self.pitch).saturating_sub(self.side) / self.pitch).max(1)
    }

    /// Returns the length of a number of cells side by side.
    fn length(self, count: u32) -> u32 {
        count.saturating_sub(1) * self.pitch + self.side
    }

    /// Returns the rectangle of a cell, among rows that fill a width.
    fn cell(self, index: usize, width: u32, rtl: bool) -> Rect {
        let columns = self.fitting(width);
        let index = u32::try_from(index).unwrap_or(0);
        let rect = Rect::new(
            (index % columns * self.pitch) as i32,
            (index / columns * self.pitch) as i32,
            self.side,
            self.side,
        );

        if rtl { mirror(rect, width) } else { rect }
    }
}

/// The part that draws characters in cells: those in view of the grid, or those used last.  It
/// has only what it draws; the picker decides which those are, and handles the input.
#[derive(Debug)]
struct Cells {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The measures of the cells.
    cells: CellSize,
    /// The characters drawn, row by row.
    shown: Vec<char>,
    /// The character drawn inverted.
    selected: Option<char>,
    /// The font, whose size is not used.
    font: Font,
}

impl Cells {
    /// Creates the part, without characters.
    fn new(cells: CellSize) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(cells.side, cells.side));

        core.set_event_mask(EventMask::KEYBOARD | EventMask::POINTER_BUTTONS | EventMask::SCROLL);

        let mut part = Self {
            core,
            cells,
            shown: Vec::new(),
            selected: None,
            font: Font::default(),
        };

        part.set_behavior(Behavior::FOCUSABLE);
        part
    }

    /// Changes what is drawn.
    fn show(&mut self, shown: &[char], selected: Option<char>, font: &Font) {
        if self.shown != shown || self.selected != selected || self.font != *font {
            self.shown = shown.to_vec();
            self.selected = selected;
            self.font = font.clone();
            self.set_invalidated(true);
        }
    }

    /// Returns the rectangle of a cell.
    fn cell(&self, index: usize) -> Rect {
        self.cells.cell(index, self.get_size().w, self.is_rtl())
    }

    /// Returns the place of the selected character among those drawn.
    fn selected_place(&self) -> Option<usize> {
        self.shown.iter().position(|ch| Some(*ch) == self.selected)
    }
}

impl Widget for Cells {
    /// Returns the part's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the part's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Returns the area inside the selected cell, or the first one.
    ///
    /// # Returns
    ///
    /// The rectangle to outline, or `None` without characters.
    fn focus_rect(&self) -> Option<Rect> {
        if self.shown.is_empty() {
            return None;
        }

        let cell = self.cell(self.selected_place().unwrap_or(0));
        let inside = paint::framed_focus_rect(size(cell.w, cell.h), 1)?;

        Some(Rect::new(
            cell.x + inside.x,
            cell.y + inside.y,
            inside.w,
            inside.h,
        ))
    }

    /// Returns whether the focus outline is on the selected, and so inverted, cell.
    ///
    /// # Returns
    ///
    /// `true` for a white outline.
    fn focus_on_dark(&self) -> bool {
        self.selected_place().is_some()
    }

    /// Describes the part to a screen reader.
    ///
    /// # Returns
    ///
    /// A group whose value is the name of the selected character, if it is among these.
    fn accessibility(&self) -> AccessInfo {
        let name = self
            .selected_place()
            .and_then(|place| find(self.shown[place]))
            .map_or("", |(_, name)| name);

        AccessInfo::of(self, Role::Group)
            .with_value(name)
            .with_actions(AccessActions::FOCUS)
    }

    /// Draws a white cell with a black border for each character, the selected one inverted.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the part.
    fn paint(&self, p: &mut dyn Painter) {
        let style = TextStyle::new(
            self.font.with_size(self.cells.points),
            Color::BLACK,
            TextJustify::Center,
        );

        paint::fill(p, self.get_color());

        for (index, ch) in self.shown.iter().enumerate() {
            let cell = self.cell(index);
            let (ground, ink) =
                paint::pressed_colors(Some(*ch) == self.selected, Color::WHITE, Color::BLACK);

            p.fill_rect(cell, ground);
            p.rect(cell, Color::BLACK);
            paint::text(p, cell, &style, ink, &ch.to_string(), Truncate::None);
        }
    }
}

/// A panel for finding a character and inserting it.  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod::font::Font;
/// use pushrod_extra_widgets::character_picker::CharacterPicker;
///
/// let picker = CharacterPicker::new(Font::default())
///     .value('→')
///     .recent(['—', '…', '•'])
///     .at(20, 20);
///
/// assert_eq!(picker.get_value(), Some('→'));
/// assert_eq!(picker.get_recent(), ['—', '…', '•']);
/// ```
#[derive(Debug)]
pub struct CharacterPicker {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The controls and the cells.
    parts: PartList,
    /// The font the characters are drawn in; its size is not used.
    font: Font,
    /// The block chosen.
    block: usize,
    /// What the search field holds, without spaces around it; empty while the block is listed.
    query: String,
    /// The characters in the grid, in view or not.
    listed: Vec<char>,
    /// The character in the preview.
    value: Option<char>,
    /// The characters inserted last, the newest first.
    recent: Vec<char>,
    /// The first row in view.
    top: usize,
    /// Whether to scroll the selected character into view at the next sync.
    reveal: bool,
    /// Whether the user typed in the search field since the last sync.
    typed: bool,
    /// Whether the user chose a block since the last sync.
    block_chosen: bool,
    /// Whether the user moved the scroll bar since the last sync.
    scroll_moved: bool,
    /// How far the wheel turned, in rows, short of a whole row.
    wheel: f32,
}

impl CharacterPicker {
    /// Creates a picker that shows the first block, Latin-1, 480 by 250 pixels at the upper
    /// left-hand corner of its parent.
    ///
    /// # Arguments
    ///
    /// * `font` - The font to draw the characters in, of a family registered with the engine.
    ///   Use the one of the text they go into, if it has the symbols your users need.  Its size
    ///   is not used: the cells and the preview have their own.
    ///
    /// # Returns
    ///
    /// The new character picker.
    pub fn new(font: Font) -> Self {
        let mut core = WidgetCore::new(point(0, 0), SIZE);

        // What the grid and the recent characters pass on.
        core.set_event_mask(EventMask::KEYBOARD | EventMask::POINTER_BUTTONS | EventMask::SCROLL);

        let mut picker = Self {
            core,
            parts: PartList::new(),
            font,
            block: 0,
            query: String::new(),
            listed: Vec::new(),
            value: None,
            recent: Vec::new(),
            top: 0,
            reveal: false,
            typed: false,
            block_chosen: false,
            scroll_moved: false,
            wheel: 0.0,
        };

        picker.list();
        picker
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
    /// The character picker, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.  The grid gets as many whole columns and rows as fit.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels; each 34 more than 480 add a column.
    /// * `height` - Height in pixels; each 34 more than 250 add a row.
    ///
    /// # Returns
    ///
    /// The character picker, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Starts with a character in the preview, and its block in the grid.
    ///
    /// # Arguments
    ///
    /// * `ch` - The character; see [`CharacterPicker::set_value`].
    ///
    /// # Returns
    ///
    /// The character picker, for chaining.
    #[must_use]
    pub fn value(mut self, ch: char) -> Self {
        self.set_value(ch);
        self
    }

    /// Sets the characters under "Recent:", such as those kept from the last run.
    ///
    /// # Arguments
    ///
    /// * `characters` - The characters, the newest first.  Repeated ones, those the picker
    ///   doesn't have, and those after the seventh are left out.
    ///
    /// # Returns
    ///
    /// The character picker, for chaining.
    #[must_use]
    pub fn recent(mut self, characters: impl IntoIterator<Item = char>) -> Self {
        self.set_recent(characters);
        self
    }

    /// Returns the character in the preview, which Insert would insert.
    ///
    /// # Returns
    ///
    /// The character, or `None` when a search found nothing.
    pub fn get_value(&self) -> Option<char> {
        self.value
    }

    /// Shows a character in the preview and its block in the grid, ending a search.  Emits no
    /// event.
    ///
    /// # Arguments
    ///
    /// * `ch` - The character.  One the picker doesn't have changes nothing.
    pub fn set_value(&mut self, ch: char) {
        if let Some((block, _)) = find(ch) {
            self.value = Some(ch);
            self.go_to_block(block);
        }
    }

    /// Returns the characters under "Recent:", to keep them for the next run.
    ///
    /// # Returns
    ///
    /// At most seven characters, the newest first.
    pub fn get_recent(&self) -> &[char] {
        &self.recent
    }

    /// Replaces the characters used last.
    fn set_recent(&mut self, characters: impl IntoIterator<Item = char>) {
        self.recent.clear();

        for ch in characters {
            if self.recent.len() < MAX_RECENT && !self.recent.contains(&ch) && find(ch).is_some() {
                self.recent.push(ch);
            }
        }

        self.changed();
    }

    /// Changes the font.
    fn set_font(&mut self, font: Font) {
        self.font = font;
        self.changed();
    }

    /// Asks for the parts to be brought up to date, and for a repaint.
    fn changed(&mut self) {
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Lists a block, ending a search.
    fn go_to_block(&mut self, block: usize) {
        self.block = block;
        self.query.clear();
        // What was typed or chosen before this no longer counts.
        self.typed = false;
        self.block_chosen = false;
        self.list();
    }

    /// Lists the characters found, or those of the block, and selects the first one unless the
    /// selected one is among them.
    fn list(&mut self) {
        self.listed = if self.query.is_empty() {
            BLOCKS.get(self.block).map_or_else(Vec::new, |block| {
                block.characters.iter().map(|(ch, _)| *ch).collect()
            })
        } else {
            search(&self.query)
        };

        if self.place().is_none() {
            self.value = self.listed.first().copied();
        }

        self.top = 0;
        self.reveal = true;
        self.changed();
    }

    /// Returns the place of the character in the preview among those listed.
    fn place(&self) -> Option<usize> {
        self.listed.iter().position(|ch| Some(*ch) == self.value)
    }

    /// Returns how many columns and whole rows of the grid are in view.
    fn in_view(&self) -> (usize, usize) {
        let Size { w, h } = self.get_size();
        // Under the grid: the characters used last, and the Insert button.
        let below = SIZE.h - GRID_TOP as u32 - GRID_CELLS.length(2);
        let columns = w.saturating_sub(LEFT as u32 + BAR_WIDTH + 3 + PREVIEW_SPACE);
        let rows = h.saturating_sub(GRID_TOP as u32 + below);

        (
            GRID_CELLS.fitting(columns) as usize,
            GRID_CELLS.fitting(rows) as usize,
        )
    }

    /// Returns how many rows can be scrolled past.
    fn max_top(&self) -> usize {
        let (columns, rows) = self.in_view();

        self.listed.len().div_ceil(columns).saturating_sub(rows)
    }

    /// Returns the listed characters whose rows are in view.
    fn shown(&self) -> &[char] {
        let (columns, rows) = self.in_view();
        let first = (self.top * columns).min(self.listed.len());
        let end = (first + rows * columns).min(self.listed.len());

        &self.listed[first..end]
    }

    /// Returns the character of the grid or the recent ones at a point in the picker's own
    /// coordinates.
    fn character_at(&self, part: &str, at: Point) -> Option<char> {
        let (cells, shown) = if part == GRID_PART {
            (GRID_CELLS, self.shown())
        } else {
            (RECENT_CELLS, self.recent.as_slice())
        };
        let (_, bounds) = self.places().into_iter().find(|(name, _)| *name == part)?;
        let left = if self.is_rtl() {
            mirror(bounds, self.get_size().w).x
        } else {
            bounds.x
        };

        (0..shown.len())
            .find(|&index| {
                cells
                    .cell(index, bounds.w, self.is_rtl())
                    .contains(at.x - left, at.y - bounds.y)
            })
            .map(|index| shown[index])
    }

    /// Returns where each part goes, left to right.
    fn places(&self) -> [(&'static str, Rect); 6] {
        let Size { w, h } = self.get_size();
        let (columns, rows) = self.in_view();
        let width = GRID_CELLS.length(columns as u32);
        let height = GRID_CELLS.length(rows as u32);
        // The mockup's 170 pixels, and as much more as the picker is wider.  A field is two
        // pixels larger than its box, for its focus ring.
        let search = (w + 170).saturating_sub(SIZE.w) + 4;
        let recent = self.recent_label();

        [
            (BLOCKS_PART, Rect::new(LEFT, 12, 150, 24)),
            (SEARCH_PART, Rect::new(170, 10, search, 26)),
            (GRID_PART, Rect::new(LEFT, GRID_TOP, width, height)),
            (
                SCROLL_PART,
                Rect::new(LEFT + width as i32 - 1, GRID_TOP, BAR_WIDTH, height),
            ),
            (
                RECENT_PART,
                Rect::new(
                    RECENT_LEFT,
                    recent.y,
                    RECENT_CELLS.length(MAX_RECENT as u32),
                    recent.h,
                ),
            ),
            // Its face is 80 by 26 pixels, inside the ring of a default button.
            (
                INSERT_PART,
                Rect::new(
                    w.saturating_sub(97) as i32,
                    h.saturating_sub(43) as i32,
                    86,
                    32,
                ),
            ),
        ]
    }

    /// Returns where the preview goes.
    fn preview(&self) -> Rect {
        let x = self.get_size().w.saturating_sub(PREVIEW_SPACE) as i32;

        Rect::new(x, GRID_TOP, PREVIEW.w, PREVIEW.h)
    }

    /// Returns where the "Recent:" label goes.
    fn recent_label(&self) -> Rect {
        let (_, rows) = self.in_view();
        let top = GRID_TOP + GRID_CELLS.length(rows as u32) as i32 + 7;

        Rect::new(LEFT, top, (RECENT_LEFT - LEFT) as u32, RECENT_CELLS.side)
    }

    /// Shows a character the user picked in the preview.
    fn select(&mut self, ch: char) {
        self.value = Some(ch);
        self.reveal = true;
        self.changed();
    }

    /// Inserts the character in the preview: announces it, and puts it first among the recent
    /// ones.
    fn insert(&mut self, ctx: &mut EventCtx) {
        let Some(ch) = self.value else {
            return;
        };

        self.recent.retain(|recent| *recent != ch);
        self.recent.insert(0, ch);
        self.recent.truncate(MAX_RECENT);
        self.changed();
        ctx.post(
            EventTarget::ApplicationOnly,
            CharacterChosen {
                id: self.get_id(),
                ch,
            },
        );
    }

    /// Handles a key pressed in the grid or among the recent characters.
    fn on_key(&mut self, key: Key, in_grid: bool, ctx: &mut EventCtx) -> Propagation {
        let (columns, rows) = self.in_view();
        let (characters, first, columns, page) = if in_grid {
            (&self.listed, self.top * columns, columns, rows)
        } else {
            (&self.recent, 0, MAX_RECENT, 1)
        };
        let at = characters.iter().position(|ch| Some(*ch) == self.value);

        if key == Key::Char(' ') {
            // The outline is on the first character in view when none of these is selected.
            if let Some(ch) = characters.get(at.unwrap_or(first)).copied() {
                self.select(ch);
                self.insert(ctx);
            }

            return Propagation::Stop;
        }

        let to = moved(key, at, characters.len(), columns, page, self.is_rtl());

        match to.and_then(|to| characters.get(to).copied()) {
            Some(ch) => {
                self.select(ch);
                Propagation::Stop
            }
            None => Propagation::Continue,
        }
    }

    /// Scrolls for the wheel, unless the grid is already at that end.
    fn on_wheel(&mut self, amount: f32) -> Propagation {
        let max = self.max_top();

        if !((amount > 0.0 && self.top < max) || (amount < 0.0 && self.top > 0)) {
            return Propagation::Continue;
        }

        self.wheel += amount;

        let whole = self.wheel.trunc();

        self.wheel -= whole;
        self.top = self.top.saturating_add_signed(whole as isize).min(max);
        self.request_arrange_parts();
        Propagation::Stop
    }

    /// Returns a part as its widget type, for modification.
    fn part_mut<'a, W: Widget>(&self, cache: &'a mut WidgetCache, name: &str) -> Option<&'a mut W> {
        cache.get_as_mut::<W>(self.parts.get(name)?)
    }

    /// Reads what the user typed, chose, or scrolled to since the last sync.
    fn read_parts(&mut self, cache: &WidgetCache) {
        if std::mem::take(&mut self.block_chosen)
            && let Some(block) = self
                .parts
                .get(BLOCKS_PART)
                .and_then(|id| cache.get_as::<ChoiceButton>(id))
                .and_then(ChoiceButton::selected)
        {
            self.go_to_block(block);
        }

        if std::mem::take(&mut self.typed)
            && let Some(field) = self
                .parts
                .get(SEARCH_PART)
                .and_then(|id| cache.get_as::<TextField>(id))
        {
            let query = field.text().trim().to_string();

            if query != self.query {
                // The best match is selected, even if an earlier one still matches.
                if !query.is_empty() {
                    self.value = None;
                }

                self.query = query;
                self.list();
            }
        }

        if std::mem::take(&mut self.scroll_moved)
            && let Some(bar) = self
                .parts
                .get(SCROLL_PART)
                .and_then(|id| cache.get_as::<ScrollBar>(id))
        {
            self.top = (bar.get_value() * self.max_top() as f64).round() as usize;
        }
    }

    /// Shows the rows in view and where they are.
    fn write_grid(&mut self, cache: &mut WidgetCache) {
        let (columns, rows) = self.in_view();
        let max = self.max_top();

        if std::mem::take(&mut self.reveal)
            && let Some(row) = self.place().map(|place| place / columns)
        {
            self.top = self.top.clamp((row + 1).saturating_sub(rows), row);
        }

        self.top = self.top.min(max);

        // Only the characters in view are drawn, however many are listed.
        if let Some(grid) = self.part_mut::<Cells>(cache, GRID_PART) {
            grid.show(self.shown(), self.value, &self.font);
        }

        if let Some(bar) = self.part_mut::<ScrollBar>(cache, SCROLL_PART) {
            if bar.is_hidden() != (max == 0) {
                bar.set_hidden(max == 0);
            }

            bar.set_proportion(rows as f64, (rows + max) as f64);

            if max > 0 {
                bar.set_step(1.0 / max as f64);
                bar.set_value(self.top as f64 / max as f64);
            }
        }
    }
}

impl Widget for CharacterPicker {
    /// Returns the picker's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the picker's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the picker and, before the next frame, its parts.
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

    /// Lists the widget's properties: the core properties, then `font_family`, `font_style`,
    /// `value`, and `recent`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);
        let value: String = self.value.into_iter().collect();
        let recent: String = self.recent.iter().collect();

        list.push(Property::text("font_family", self.font.family()));
        list.push(Property::text(
            "font_style",
            style_name(self.font.style()).to_ascii_lowercase(),
        ));
        list.push(Property::text("value", value));
        list.push(Property::text("recent", recent));
        list
    }

    /// Sets a property by name; the widget's own, or else a core property.  `font_family` is
    /// text, empty for the default family; `font_style` is the text `regular`, `italic`, `bold`,
    /// or `bold italic`; `value` is one character; and `recent` is the characters used last,
    /// one after the other.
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
    /// is the wrong kind, not a style, or not one character the picker has.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "font_family" | "font_style" => match font_with_property(&self.font, name, value)? {
                Some(font) => track(self, |w| w.set_font(font)),
                None => Ok(false),
            },
            "value" => {
                let mut characters = expect_text(name, value)?.chars();
                let ch = match (characters.next(), characters.next()) {
                    (Some(ch), None) if find(ch).is_some() => ch,
                    _ => return Err(Error::property(name, "must be one character it has")),
                };

                track(self, |w| w.set_value(ch))
            }
            "recent" => {
                let characters = expect_text(name, value)?;

                track(self, |w| w.set_recent(characters.chars()))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A group whose value is the name and code point in the preview; the parts describe
    /// themselves.
    fn accessibility(&self) -> AccessInfo {
        let described = self
            .value
            .and_then(|ch| find(ch).map(|(_, name)| format!("{name} {}", code_point(ch))))
            .unwrap_or_default();

        AccessInfo::of(self, Role::Group).with_value(described)
    }

    /// Fills the background, which is transparent until set with `set_color`, and draws the
    /// preview and the "Recent:" label.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the picker.
    fn paint(&self, p: &mut dyn Painter) {
        let width = self.get_size().w;
        let place = |rect: Rect| {
            if self.is_rtl() {
                mirror(rect, width)
            } else {
                rect
            }
        };
        let label =
            |justify| TextStyle::new(Font::default().with_size(LABEL_POINTS), DARK, justify);

        paint::fill(p, self.get_color());
        paint::text(
            p,
            place(self.recent_label()),
            &label(TextJustify::Leading),
            DARK,
            "Recent:",
            Truncate::End,
        );

        let preview = self.preview();
        let line = |y: i32, height: u32| {
            place(Rect::new(
                preview.x + 4,
                preview.y + y,
                preview.w - 8,
                height,
            ))
        };

        p.fill_rect(place(preview), Color::WHITE);
        p.rect(place(preview), Color::BLACK);

        let Some((ch, (_, name))) = self.value.and_then(|ch| Some((ch, find(ch)?))) else {
            return;
        };
        let small = label(TextJustify::Center);
        let large = TextStyle::new(
            self.font.with_size(PREVIEW_POINTS),
            Color::BLACK,
            TextJustify::Center,
        );

        paint::text(
            p,
            line(2, 72),
            &large,
            Color::BLACK,
            &ch.to_string(),
            Truncate::None,
        );
        // A name of one line is where the mockup has it.  A longer one also takes room from above
        // and, moving the code point down, from below.
        let height = paint::height_for_width(p, &small, name, preview.w - 8, Wrap::Word, Some(3));
        let extra = height.saturating_sub(p.line_height(&small)) as i32 / 2;

        paint::paragraph(
            p,
            line(79 - extra, height),
            &small,
            DARK,
            name,
            Wrap::Word,
            Some(3),
        );
        paint::text(
            p,
            line(98 + extra, 20),
            &small,
            DARK,
            &code_point(ch),
            Truncate::None,
        );
    }

    /// Follows the clicks, keys, and wheel on the characters.
    ///
    /// # Arguments
    ///
    /// * `event` - The event, bubbling up from a part.
    /// * `ctx` - Finds the character clicked, and posts [`CharacterChosen`].
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what the picker handled.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if !self.is_enabled() {
            return Propagation::Continue;
        }

        let name = event.widget_id().and_then(|id| self.parts.name_of(id));

        match (name, event) {
            (
                Some(name @ (GRID_PART | RECENT_PART)),
                Event::PointerPressed {
                    button: MouseButton::Left,
                    position,
                    count,
                    ..
                },
            ) => {
                let at = point(position.x - ctx.origin().x, position.y - ctx.origin().y);

                if let Some(ch) = self.character_at(name, at) {
                    // The second press may be on the cell beside the first one.
                    let again = self.value == Some(ch);

                    self.select(ch);

                    if again && count % 2 == 0 {
                        self.insert(ctx);
                    }
                }

                Propagation::Stop
            }
            (Some(name @ (GRID_PART | RECENT_PART)), Event::KeyPressed { key, modifiers, .. })
                if !modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) =>
            {
                self.on_key(*key, name == GRID_PART, ctx)
            }
            _ => match event {
                Event::Scrolled { id, precise, .. }
                    if self.parts.name_of(*id) == Some(GRID_PART) =>
                {
                    self.on_wheel(-precise.y * WHEEL_ROWS)
                }
                _ => Propagation::Continue,
            },
        }
    }

    /// Returns the picker as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the picker as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for CharacterPicker {
    /// Creates the controls, the grid, and the recent characters, in the order Tab visits them.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let blocks = ChoiceButton::new(BLOCKS.iter().map(|block| block.name)).select(self.block);

        parts.add(BLOCKS_PART, blocks);
        parts.add(SEARCH_PART, TextField::new().placeholder("Search names"));
        parts.add(GRID_PART, Cells::new(GRID_CELLS));
        parts.add(SCROLL_PART, ScrollBar::vertical());
        parts.add(RECENT_PART, Cells::new(RECENT_CELLS));
        parts.add(INSERT_PART, Button::new("Insert").default_action());
    }

    /// Returns the picker's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the picker's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Places the parts as in the mockup, with more columns and rows in a larger picker.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        self.places()
            .into_iter()
            .filter_map(|(name, rect)| self.parts.get(name).map(|id| (id, rect)))
            .collect()
    }

    /// Right to left, the grid is at the right and the preview at the left.
    ///
    /// # Returns
    ///
    /// Always `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Notes what the user did with a control, and inserts the character for the button.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `ctx` - Posts [`CharacterChosen`].
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        match (self.parts.name_of(part), event) {
            (Some(BLOCKS_PART), Event::SelectionChanged { .. }) => self.block_chosen = true,
            (Some(SEARCH_PART), Event::TextChanged { .. }) => self.typed = true,
            (Some(SCROLL_PART), Event::ValueChanged { .. }) => self.scroll_moved = true,
            (Some(INSERT_PART), Event::Clicked { .. }) if self.is_enabled() => self.insert(ctx),
            _ => return,
        }

        self.request_arrange_parts();
    }

    /// Reads the controls the user changed, and shows the characters listed in every part.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `_ctx` - Unused: only inserting a character is announced.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        self.read_parts(cache);
        self.write_grid(cache);

        // A search looks through every block, so none is chosen meanwhile.
        let block = self.query.is_empty().then_some(self.block);

        if let Some(blocks) = self.part_mut::<ChoiceButton>(cache, BLOCKS_PART)
            && blocks.selected() != block
        {
            blocks.set_selected(block);
        }

        if let Some(field) = self.part_mut::<TextField>(cache, SEARCH_PART)
            && field.text().trim() != self.query
        {
            write_text(field, &self.query);
        }

        if let Some(recent) = self.part_mut::<Cells>(cache, RECENT_PART) {
            recent.show(&self.recent, self.value, &self.font);

            // Tab skips it while it is empty.
            if recent.is_hidden() != self.recent.is_empty() {
                recent.set_hidden(self.recent.is_empty());
            }
        }

        let enabled = self.is_enabled();
        let usable = PARTS.into_iter().filter(|name| *name != INSERT_PART);

        enable_parts(cache, &self.parts, usable, enabled);
        enable_parts(
            cache,
            &self.parts,
            [INSERT_PART],
            enabled && self.value.is_some(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_has_named_characters_in_every_block() {
        let names: Vec<_> = BLOCKS.iter().map(|block| block.name).collect();

        for name in ["Latin-1", "Arrows", "Math", "Box drawing"] {
            assert!(names.contains(&name), "{name}");
        }

        for block in BLOCKS.iter() {
            assert!(!block.characters.is_empty(), "{}", block.name);
        }

        // Every line was read, and no character is there twice.
        let mut characters = search("");
        let count = characters.len();

        assert_eq!(count + BLOCKS.len(), NAMES.lines().count());
        characters.sort_unstable();
        characters.dedup();
        assert_eq!(characters.len(), count);
    }

    #[test]
    fn the_arrows_start_as_in_the_mockup() {
        let (block, name) = find('→').unwrap();
        let first: String = BLOCKS[block].characters[..16]
            .iter()
            .map(|(ch, _)| *ch)
            .collect();

        assert_eq!((BLOCKS[block].name, name), ("Arrows", "RIGHTWARDS ARROW"));
        assert_eq!(first, "←↑→↓↔↕↖↗↘↙⇐⇑⇒⇓⇔⇕");
    }

    #[test]
    fn a_search_finds_names_with_every_word_in_any_block() {
        // `₠` is the EURO-CURRENCY SIGN.
        assert_eq!(search("euro sign"), ['€', '₠']);
        assert_eq!(search("  SIGN   euro "), ['₠', '€']);
        assert!(search("rightwards arrow").contains(&'→'));
        assert!(search("no such name").is_empty());
    }

    #[test]
    fn code_points_have_at_least_four_digits() {
        assert_eq!(code_point('→'), "U+2192");
        assert_eq!(code_point('é'), "U+00E9");
    }

    #[test]
    fn keys_move_among_rows_and_stop_at_the_ends() {
        // Two rows of 8 and one of 4.
        let to = |key, at| moved(key, Some(at), 20, 8, 2, false).unwrap();

        assert_eq!(to(Key::Right, 7), 8);
        assert_eq!(to(Key::Right, 19), 19);
        assert_eq!(to(Key::Left, 0), 0);
        assert_eq!(to(Key::Up, 10), 2);
        assert_eq!(to(Key::Up, 2), 2);
        assert_eq!(to(Key::Down, 2), 10);
        assert_eq!(to(Key::Down, 15), 19);
        assert_eq!(to(Key::Down, 17), 17);
        assert_eq!(to(Key::PageDown, 1), 17);
        assert_eq!(to(Key::PageUp, 17), 1);
        assert_eq!(to(Key::End, 3), 19);
        assert_eq!(to(Key::Home, 3), 0);

        assert_eq!(moved(Key::Left, Some(3), 20, 8, 2, true), Some(4));
        assert_eq!(moved(Key::Down, None, 20, 8, 2, false), Some(0));
        assert_eq!(moved(Key::Down, None, 0, 8, 2, false), None);
        assert_eq!(moved(Key::Tab, Some(3), 20, 8, 2, false), None);
    }

    #[test]
    fn a_larger_picker_has_more_columns_and_rows() {
        let picker = |w, h| CharacterPicker::new(Font::default()).size(w, h).in_view();

        assert_eq!(picker(480, 250), (8, 2));
        assert_eq!(picker(480 + 34, 250 + 3 * 34), (9, 5));
        assert_eq!(picker(480 + 33, 250 + 33), (8, 2));
        assert_eq!(picker(1, 1), (1, 1));
    }

    #[test]
    fn only_the_rows_in_view_are_given_to_the_grid() {
        let picker = CharacterPicker::new(Font::default()).value('∀');

        assert_eq!(picker.listed.len(), 256);
        assert_eq!(picker.shown().len(), 16);
    }

    #[test]
    fn recent_characters_are_known_ones_once_and_at_most_seven() {
        let picker = CharacterPicker::new(Font::default()).recent("——a…•←↑→↓↔".chars());

        assert_eq!(picker.get_recent(), ['—', '…', '•', '←', '↑', '→', '↓']);
    }
}
