//! Code assistance in the editor: the completion list, the information popup (hover text and
//! signature help), and the requests the editor posts for them.
//!
//! The editor does not know any language. It asks the application, which may ask a language
//! server such as rust-analyzer, and shows what comes back:
//!
//! * **Completion.** Ctrl+Space, or typing `.` or `::`, posts a [`CompletionRequested`] with the
//!   caret's offset. The application answers with [`CodeEditor::show_completions`]: a list
//!   below the caret, filtered by what is typed after it opens. Up and Down (and Page Up and
//!   Page Down) choose an item, Return or Tab, or a click, puts it in place of the word being
//!   typed, and Escape, or a character that cannot be part of a name, closes it.
//! * **Hover.** When the pointer rests over the text for [`HOVER_DELAY`] while the editor has
//!   the focus, it posts a [`HoverRequested`] with the offset under it. The application answers
//!   with [`CodeEditor::show_info`]; the popup closes when the pointer leaves the word, the text
//!   changes, or Escape is pressed.
//! * **Signature help.** Typing `(` or `,` posts a [`SignatureRequested`]. The answer, shown
//!   with [`CodeEditor::show_info`], stays open while the caret is on the line, after the place
//!   it was asked for, and until `)` is typed.
//!
//! The popups are flat, like the rest of the editor: a white panel with a one-pixel black border,
//! and the chosen completion drawn inverted, white on black, as selected text is.
//!
//! ```mermaid
//! sequenceDiagram
//!     participant U as User
//!     participant E as CodeEditor
//!     participant A as Application
//!     U->>E: types "state."
//!     E->>A: CompletionRequested { offset }
//!     A->>E: show_completions(items)
//!     U->>E: Down, Return
//!     E->>E: replaces the word with the item
//! ```
//!
//! [`CodeEditor::show_completions`]: crate::CodeEditor::show_completions
//! [`CodeEditor::show_info`]: crate::CodeEditor::show_info

use std::ops::Range;
use std::time::Duration;

use pushrod::color::Color;
use pushrod::font::Font;
use pushrod::geometry::{Rect, point, size};
use pushrod::paint::{self, Painter, TextJustify, TextStyle};
use pushrod::widget::{Widget, WidgetCore, WidgetId};

use crate::style::{
    COMPLETION_ROWS, DEFAULT_LINE_HEIGHT, NUMBER_COLOR, POPUP_PADDING, SELECTED_TEXT_COLOR,
    SELECTION_COLOR, code_font,
};
use pushrod::cache::CacheHint;
use pushrod::event::EventMask;

/// How long the pointer must rest over the text before the editor posts a [`HoverRequested`].
pub const HOVER_DELAY: Duration = Duration::from_millis(600);

/// One entry of the completion list.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CompletionItem {
    /// What the list shows, and what typing filters on: a name such as `push_str`.
    pub label: String,
    /// A short description drawn in gray after the label, such as the item's type; may be
    /// empty.
    pub detail: String,
    /// The text that replaces the word being typed when the item is chosen.
    pub insert: String,
}

impl CompletionItem {
    /// Creates an item that inserts its label and has no detail.
    ///
    /// # Arguments
    ///
    /// * `label` - The name shown and inserted.
    ///
    /// # Returns
    ///
    /// The item.
    ///
    /// # Examples
    ///
    /// ```
    /// use chassis_code_editor::CompletionItem;
    ///
    /// let item = CompletionItem::new("push_str").with_detail("fn(&mut self, &str)");
    /// assert_eq!(item.insert, "push_str");
    /// ```
    pub fn new(label: impl Into<String>) -> Self {
        let label = label.into();

        Self {
            insert: label.clone(),
            label,
            detail: String::new(),
        }
    }

    /// Sets the description shown after the label.
    ///
    /// # Arguments
    ///
    /// * `detail` - The description, such as the item's type.
    ///
    /// # Returns
    ///
    /// The item, for chaining.
    #[must_use]
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    /// Sets the text inserted when the item is chosen, when it differs from the label.
    ///
    /// # Arguments
    ///
    /// * `insert` - The text.
    ///
    /// # Returns
    ///
    /// The item, for chaining.
    #[must_use]
    pub fn with_insert(mut self, insert: impl Into<String>) -> Self {
        self.insert = insert.into();
        self
    }
}

/// Posted (to the application only) when the user asks for completions: Ctrl+Space, or typing
/// `.` or `::`. Answer with [`CodeEditor::show_completions`](crate::CodeEditor::show_completions).
///
/// ```no_run
/// use chassis_code_editor::{CodeEditor, CompletionItem, CompletionRequested};
/// use pushrod::engine::Engine;
///
/// let mut engine: Engine = Engine::new(pushrod::geometry::size(400, 300), 60);
///
/// engine.on_custom::<CompletionRequested, _>(|_, ui, _, asked| {
///     if let Some(editor) = ui.widgets().get_as_mut::<CodeEditor>(asked.id) {
///         editor.show_completions(asked.offset, vec![CompletionItem::new("println!")]);
///     }
/// });
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CompletionRequested {
    /// The editor.
    pub id: WidgetId,
    /// The caret's byte offset when it was asked.
    pub offset: usize,
}

/// Posted (to the application only) when the pointer has rested over the text for
/// [`HOVER_DELAY`]. Answer with [`CodeEditor::show_info`](crate::CodeEditor::show_info), or not
/// at all when there is nothing to say.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HoverRequested {
    /// The editor.
    pub id: WidgetId,
    /// The byte offset under the pointer.
    pub offset: usize,
}

/// Posted (to the application only) when typing `(` or `,` may have started or moved through a
/// call's arguments. Answer with [`CodeEditor::show_info`](crate::CodeEditor::show_info), or not
/// at all outside a call.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SignatureRequested {
    /// The editor.
    pub id: WidgetId,
    /// The caret's byte offset when it was asked.
    pub offset: usize,
}

/// What the information popup is showing, which decides when it closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InfoKind {
    /// What the pointer is over: closes when the pointer leaves the word or the text changes.
    Hover,
    /// The signature of the call the caret is in: closes when the caret leaves the line, moves
    /// before where it was asked, or `)` is typed.
    Signature,
}

/// Says whether a character can be part of a name.
///
/// # Arguments
///
/// * `c` - The character.
///
/// # Returns
///
/// `true` for a letter, a digit, or `_`.
pub(crate) fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Finds the start of the name that ends at an offset.
///
/// # Arguments
///
/// * `text` - The text.
/// * `offset` - A byte offset on a character boundary.
///
/// # Returns
///
/// The offset of the first character of the name; `offset` itself when the character before
/// it is not part of a name.
pub fn name_start(text: &str, offset: usize) -> usize {
    let offset = offset.min(text.len());

    text[..offset]
        .char_indices()
        .rev()
        .take_while(|(_, c)| is_name_char(*c))
        .last()
        .map_or(offset, |(at, _)| at)
}

/// Finds the name around an offset.
///
/// # Arguments
///
/// * `text` - The text.
/// * `offset` - A byte offset on a character boundary.
///
/// # Returns
///
/// The byte range of the name the offset is in or touches; empty (at `offset`) when there is
/// none.
pub(crate) fn name_at(text: &str, offset: usize) -> Range<usize> {
    let offset = offset.min(text.len());
    let start = name_start(text, offset);
    let end = text[offset..]
        .char_indices()
        .find(|(_, c)| !is_name_char(*c))
        .map_or(text.len(), |(at, _)| offset + at);

    start..end
}

/// The open completion list: its items, the ones that match what was typed, and the chosen one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CompletionList {
    /// The byte offset of the start of the word being completed.
    pub(crate) start: usize,
    /// Every item, as given.
    items: Vec<CompletionItem>,
    /// The indexes of the items that match the typed prefix, in the order given.
    shown: Vec<usize>,
    /// The chosen entry, an index into `shown`.
    selected: usize,
    /// The first entry of `shown` in view, when there are more than fit.
    first: usize,
    /// The text the items were last filtered by.
    typed: String,
}

impl CompletionList {
    /// Opens a list.
    ///
    /// # Arguments
    ///
    /// * `start` - Where the word being completed starts.
    /// * `items` - The items.
    ///
    /// # Returns
    ///
    /// The list, showing every item, the first chosen.
    pub(crate) fn new(start: usize, items: Vec<CompletionItem>) -> Self {
        let shown = (0..items.len()).collect();

        Self {
            start,
            items,
            shown,
            selected: 0,
            first: 0,
            typed: String::new(),
        }
    }

    /// Keeps the items whose label starts with what was typed, ignoring case; when none does,
    /// those that contain it. The first is chosen.
    ///
    /// # Arguments
    ///
    /// * `typed` - The text between the start of the word and the caret.
    pub(crate) fn filter(&mut self, typed: &str) {
        self.typed = typed.to_string();

        let typed = typed.to_lowercase();
        let labels: Vec<String> = self
            .items
            .iter()
            .map(|item| item.label.to_lowercase())
            .collect();
        let mut shown: Vec<usize> = (0..labels.len())
            .filter(|&at| labels[at].starts_with(&typed))
            .collect();

        if shown.is_empty() {
            shown = (0..labels.len())
                .filter(|&at| labels[at].contains(&typed))
                .collect();
        }

        self.shown = shown;
        self.selected = 0;
        self.first = 0;
    }

    /// Returns the text the items were last filtered by.
    ///
    /// # Returns
    ///
    /// The text; empty before the first filter.
    pub(crate) fn typed(&self) -> &str {
        &self.typed
    }

    /// Returns the items that match what was typed.
    ///
    /// # Returns
    ///
    /// The items, in order.
    pub(crate) fn shown(&self) -> Vec<&CompletionItem> {
        self.shown.iter().map(|&at| &self.items[at]).collect()
    }

    /// Returns whether no item matches.
    ///
    /// # Returns
    ///
    /// `true` when there is nothing to show.
    pub(crate) fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }

    /// Returns the chosen item.
    ///
    /// # Returns
    ///
    /// The item; `None` when no item matches.
    pub(crate) fn selected(&self) -> Option<&CompletionItem> {
        self.shown.get(self.selected).map(|&at| &self.items[at])
    }

    /// Returns the index of the chosen entry among those shown.
    ///
    /// # Returns
    ///
    /// The index, from zero.
    pub(crate) fn selected_index(&self) -> usize {
        self.selected
    }

    /// Returns the first entry in view.
    ///
    /// # Returns
    ///
    /// The index among those shown, from zero.
    pub(crate) fn first_row(&self) -> usize {
        self.first
    }

    /// Chooses another entry, keeping it in view.
    ///
    /// # Arguments
    ///
    /// * `by` - How many entries to move: negative moves up. It stops at the first and the last.
    pub(crate) fn step(&mut self, by: isize) {
        let last = self.shown.len().saturating_sub(1);

        self.select(self.selected.saturating_add_signed(by).min(last));
    }

    /// Chooses an entry, keeping it in view.
    ///
    /// # Arguments
    ///
    /// * `index` - The entry, among those shown; past the last chooses the last.
    pub(crate) fn select(&mut self, index: usize) {
        self.selected = index.min(self.shown.len().saturating_sub(1));

        if self.selected < self.first {
            self.first = self.selected;
        } else if self.selected >= self.first + COMPLETION_ROWS {
            self.first = self.selected + 1 - COMPLETION_ROWS;
        }
    }

    /// Returns how many rows the list takes on screen.
    ///
    /// # Returns
    ///
    /// The number of entries shown, at most [`COMPLETION_ROWS`].
    pub(crate) fn rows(&self) -> usize {
        self.shown.len().min(COMPLETION_ROWS)
    }
}

/// The open information popup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Info {
    /// The byte offset it was asked for.
    pub(crate) anchor: usize,
    /// What it says, one or more lines.
    pub(crate) text: String,
    /// What it shows.
    pub(crate) kind: InfoKind,
}

/// One of the editor's popups: the completion list (`"popup:completion"`) or the information
/// popup (`"popup:info"`). The editor fills and places it; it is hidden while closed.
#[derive(Debug)]
pub struct AssistPopup {
    core: WidgetCore,
    /// The rows of text, each with a gray detail drawn after it (empty for none).
    rows: Vec<(String, String)>,
    /// The row drawn inverted; `None` for none.
    selected: Option<usize>,
    /// The font of the text.
    font: Font,
    /// The height of each row, in pixels.
    row_height: u32,
}

impl AssistPopup {
    /// Creates an empty popup.
    ///
    /// # Returns
    ///
    /// The popup, showing nothing until the editor fills it.
    pub(crate) fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(1, 1));

        // It takes the clicks that land on it, so they do not reach the text behind it.
        core.set_event_mask(EventMask::POINTER_BUTTONS);

        let mut popup = Self {
            core,
            rows: Vec::new(),
            selected: None,
            font: code_font(),
            row_height: DEFAULT_LINE_HEIGHT,
        };

        popup.set_cache_hint(CacheHint::Own);
        popup
    }

    /// Shows other rows, repainting only if something it shows changed.
    ///
    /// # Arguments
    ///
    /// * `rows` - The rows, each with its detail.
    /// * `selected` - The row drawn inverted.
    /// * `font` - The font.
    /// * `row_height` - The height of each row, in pixels.
    pub(crate) fn bind(
        &mut self,
        rows: Vec<(String, String)>,
        selected: Option<usize>,
        font: Font,
        row_height: u32,
    ) {
        if self.rows != rows
            || self.selected != selected
            || self.font != font
            || self.row_height != row_height
        {
            self.rows = rows;
            self.selected = selected;
            self.font = font;
            self.row_height = row_height;
            self.set_invalidated(true);
        }
    }

    /// Returns the rows shown.
    ///
    /// # Returns
    ///
    /// Each row's text and detail, top to bottom.
    pub fn rows(&self) -> &[(String, String)] {
        &self.rows
    }

    /// Returns the row drawn inverted.
    ///
    /// # Returns
    ///
    /// The row, from zero, or `None`.
    pub fn selected_row(&self) -> Option<usize> {
        self.selected
    }
}

impl Widget for AssistPopup {
    /// Returns the popup's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the popup's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the white panel, each row's text in black with its detail in gray after it, the
    /// chosen row inverted (white on black), and the one-pixel black border. Text that does not
    /// fit is cropped.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the popup.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let style = TextStyle::new(self.font.clone(), Color::BLACK, TextJustify::Left);

        paint::fill(p, Color::WHITE);

        for (row, (text, detail)) in self.rows.iter().enumerate() {
            let y = 1 + (row as u32 * self.row_height) as i32;
            let chosen = self.selected == Some(row);
            let (color, detail_color) = if chosen {
                p.fill_rect(
                    Rect::new(1, y, bounds.w.saturating_sub(2), self.row_height),
                    SELECTION_COLOR,
                );
                (SELECTED_TEXT_COLOR, SELECTED_TEXT_COLOR)
            } else {
                (Color::BLACK, NUMBER_COLOR)
            };
            let width = p.text_width(&style, text) + 2;

            p.text(
                Rect::new(POPUP_PADDING, y, width, self.row_height),
                &style,
                color,
                text,
            );

            if !detail.is_empty() {
                let x = POPUP_PADDING + width as i32 + 2 * POPUP_PADDING;
                let detail_width = p.text_width(&style, detail) + 2;

                p.text(
                    Rect::new(x, y, detail_width, self.row_height),
                    &style,
                    detail_color,
                    detail,
                );
            }
        }

        paint::border(p, bounds, Color::BLACK, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a list of plain items.
    fn list(labels: &[&str]) -> CompletionList {
        CompletionList::new(0, labels.iter().map(|l| CompletionItem::new(*l)).collect())
    }

    #[test]
    fn names_are_found_around_an_offset() {
        let text = "state.push_str(x)";

        assert_eq!(name_start(text, 10), 6);
        assert_eq!(name_start(text, 6), 6);
        assert_eq!(name_at(text, 8), 6..14);
        assert_eq!(name_at(text, 5), 0..5);
    }

    #[test]
    fn the_list_filters_by_prefix_then_by_substring() {
        let mut list = list(&["push", "push_str", "pop", "len"]);

        list.filter("PU");
        assert_eq!(list.shown().len(), 2);

        list.filter("str");
        assert_eq!(list.selected().map(|i| i.label.as_str()), Some("push_str"));

        list.filter("zzz");
        assert!(list.is_empty());
        assert!(list.selected().is_none());
    }

    #[test]
    fn stepping_keeps_the_choice_in_view() {
        let labels: Vec<String> = (0..20).map(|n| format!("item{n}")).collect();
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let mut list = list(&refs);

        list.step(-1);
        assert_eq!(list.selected_index(), 0);

        list.step(COMPLETION_ROWS as isize);
        assert_eq!(list.selected_index(), COMPLETION_ROWS);
        assert_eq!(list.first_row(), 1);

        list.step(100);
        assert_eq!(list.selected_index(), 19);
        assert_eq!(list.rows(), COMPLETION_ROWS);
    }
}
