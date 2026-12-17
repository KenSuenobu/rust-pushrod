//! The `CodeEditor` widget: the gutter, the visible lines, the current line, and the caret,
//! scrolling through files of any length.
//!
//! It is a [composite](pushrod::composite) whose parts are ordinary `Widget`s:
//!
//! ```text
//!   CodeEditor (composite)
//!    ├── "line:0" … "line:n"  EditorLine  one per visible line, each with its own texture
//!    ├── "gutter"             Gutter      the line numbers
//!    ├── "vertical"           ScrollBar   shown when there are more lines than fit
//!    └── "horizontal"         ScrollBar   shown when the widest line does not fit
//! ```
//!
//! * **Only what is visible is laid out and drawn.** The editor keeps a small pool of line
//!   widgets, one per line that fits, whatever the length of the file. Each shows one line of
//!   the [`Document`](crate::Document), and only those lines are ever measured and drawn.
//! * **Only what changed is repainted.** Each line widget has a texture of its own. Typing
//!   repaints the edited line alone; moving the caret repaints the line it leaves and the line it
//!   enters. Line widgets are assigned to lines by line number (line `n` always goes to pool slot
//!   `n % pool`), so scrolling moves the textures of lines still in view and paints only the
//!   lines that scroll in.
//! * **The current line** has a light band and a black line number. The **caret** is a two-pixel
//!   bar that blinks while the editor has the focus; in outline
//!   [drawing mode](pushrod::drawing_mode) it stays on.
//! * **Scrolling:** the wheel scrolls three lines a notch (a trackpad's fractions add up), and
//!   the scroll bars scroll by line vertically and by a few characters horizontally.
//!
//! It emits `ViewportChanged { id, offset }` whenever it scrolls: `offset.y` is the first visible
//! line ([`CodeEditor::first_visible_line`]) and `offset.x` the horizontal scroll in pixels.
//!
//! ```mermaid
//! flowchart LR
//!   S[EditorState] -- visible lines only --> E[CodeEditor]
//!   E -- binds line n to slot n % pool --> L[EditorLine textures]
//!   E -- first line, current line --> G[Gutter]
//!   W[wheel / scroll bars] --> E
//!   E -- ViewportChanged --> A[application callbacks]
//! ```

use crate::buffer::EditError;
use crate::command::{AppliedEdit, Command, EditorState};
use crate::gutter::{Gutter, gutter_width};
use crate::selection::Selection;
use crate::style::{
    CARET_WIDTH, CHAR_WIDTH_EM, CURRENT_LINE_COLOR, DEFAULT_LINE_HEIGHT, DEFAULT_TAB_WIDTH, INSET,
    NUMBER_FONT_SIZE, TEXT_PADDING, TOP_PADDING, code_font, display_columns, expand_tabs,
};
use crate::transaction::Transaction;
use pushrod::cache::{CacheHint, WidgetCache};
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder, TypedParts};
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Rect, point, size};
use pushrod::paint::{self, Painter, TextJustify, TextStyle};
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use pushrod_widgets::scroll_bar::{DEFAULT_THICKNESS, ScrollBar};
use std::time::Duration;

/// How many lines one notch of the wheel scrolls.
pub const WHEEL_LINES: f32 = 3.0;

/// How many characters a horizontal scroll bar arrow, or a notch of a sideways wheel, scrolls.
pub const HORIZONTAL_STEP_CHARS: u32 = 3;

/// How long the caret stays on, and then off, while it blinks.
pub const BLINK_INTERVAL: Duration = Duration::from_millis(500);

/// One visible line of the editor: its text, the current-line band, and the caret.
///
/// The editor keeps a pool of these as its `"line:<n>"` parts and points each at a line of the
/// document as it scrolls. Each has a texture of its own and is repainted only when what it
/// shows changes.
#[derive(Debug)]
pub struct EditorLine {
    core: WidgetCore,
    /// The line shown, from zero; `None` while the widget shows no line (it is hidden).
    index: Option<usize>,
    /// The line's text, without its line ending; tabs are expanded when it is drawn.
    text: String,
    /// Whether this is the current line: the light band is drawn behind it.
    current: bool,
    /// The caret's byte column in the line, while the caret is drawn on it.
    caret: Option<usize>,
    /// The horizontal scroll, in pixels.
    scroll_x: u32,
    tab_width: usize,
    font: Font,
}

impl EditorLine {
    /// Creates an empty line.
    ///
    /// # Returns
    ///
    /// The line, showing nothing until the editor binds it.
    fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(100, DEFAULT_LINE_HEIGHT));

        core.set_event_mask(EventMask::POINTER_BUTTONS);

        let mut line = Self {
            core,
            index: None,
            text: String::new(),
            current: false,
            caret: None,
            scroll_x: 0,
            tab_width: DEFAULT_TAB_WIDTH,
            font: code_font(),
        };

        // Each line keeps a texture of its own, so changing one line never repaints another.
        line.set_cache_hint(CacheHint::Own);
        line
    }

    /// Points the line at a line of the document, repainting only if something it shows
    /// changed.
    ///
    /// # Arguments
    ///
    /// * `index` - The line, from zero.
    /// * `text` - Its text, without the line ending.
    /// * `look` - The band, caret, scroll, tab width, and font to draw it with.
    fn bind(&mut self, index: usize, text: String, look: LineLook) {
        let changed = self.index != Some(index)
            || self.text != text
            || self.current != look.current
            || self.caret != look.caret
            || self.scroll_x != look.scroll_x
            || self.tab_width != look.tab_width
            || self.font != look.font;

        self.index = Some(index);
        self.text = text;
        self.current = look.current;
        self.caret = look.caret;
        self.scroll_x = look.scroll_x;
        self.tab_width = look.tab_width;
        self.font = look.font;

        if changed {
            self.set_invalidated(true);
        }
    }

    /// Detaches the line from the document (it is hidden).
    fn unbind(&mut self) {
        if self.index.take().is_some() {
            self.text.clear();
            self.current = false;
            self.caret = None;
            self.set_invalidated(true);
        }
    }

    /// Returns the line shown.
    ///
    /// # Returns
    ///
    /// The line, from zero, or `None` while the widget shows no line.
    pub fn line_index(&self) -> Option<usize> {
        self.index
    }

    /// Returns the text shown.
    ///
    /// # Returns
    ///
    /// The line's text, without its line ending and with its tabs unexpanded.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns whether this is the current line, drawn with the light band.
    ///
    /// # Returns
    ///
    /// `true` for the caret's line.
    pub fn is_current(&self) -> bool {
        self.current
    }

    /// Returns where the caret is drawn on this line.
    ///
    /// # Returns
    ///
    /// The caret's byte column, or `None` when the caret is not drawn here (another line, no
    /// focus, or the off half of a blink).
    pub fn caret_column(&self) -> Option<usize> {
        self.caret
    }
}

/// How a bound line is drawn, apart from its text.
#[derive(Debug, Clone)]
struct LineLook {
    /// Whether the light current-line band is drawn.
    current: bool,
    /// The caret's byte column, when it is drawn on the line.
    caret: Option<usize>,
    /// The horizontal scroll, in pixels.
    scroll_x: u32,
    /// The columns between tab stops.
    tab_width: usize,
    /// The code font.
    font: Font,
}

impl Widget for EditorLine {
    /// Returns the line's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the line's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the line: a white background (the light band on the current line), the text in
    /// black with its tabs expanded, and the two-pixel caret. The text is never wrapped; what
    /// does not fit is cropped at the line's edges.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the line.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let style = self.style();
        let background = if self.current {
            CURRENT_LINE_COLOR
        } else {
            style.background.unwrap_or(Color::WHITE)
        };
        let foreground = style.foreground.unwrap_or(Color::BLACK);
        let text_style = TextStyle::new(self.font.clone(), foreground, TextJustify::Left);
        let left = TEXT_PADDING - self.scroll_x as i32;

        paint::fill(p, background);

        let shown = expand_tabs(&self.text, self.tab_width);

        if !shown.is_empty() {
            // As wide as the text, so it is never wrapped; the texture crops what does not fit.
            let width = p.text_width(&text_style, &shown) + 2;

            p.text(
                Rect::new(left, 0, width, bounds.h),
                &text_style,
                foreground,
                &shown,
            );
        }

        if let Some(column) = self.caret {
            let prefix = self.text.get(..column).unwrap_or(&self.text);
            let before = expand_tabs(prefix, self.tab_width);
            let x = left + p.text_width(&text_style, &before) as i32 - 1;

            p.fill_rect(
                Rect::new(x, 1, CARET_WIDTH, bounds.h.saturating_sub(2)),
                foreground,
            );
        }
    }
}

/// A code editor's parts.  Get it with [`TypedParts::typed_parts`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CodeEditorParts {
    /// The line numbers: a [`Gutter`].
    pub gutter: WidgetId,
    /// The pool of line widgets ([`EditorLine`]), in slot order.  Line `n` of the document is
    /// shown by slot `n % pool`.
    pub lines: Vec<WidgetId>,
    /// The vertical scroll bar: a `ScrollBar`.
    pub vertical: WidgetId,
    /// The horizontal scroll bar: a `ScrollBar`.
    pub horizontal: WidgetId,
}

/// Where the editor's parts go for its current size and content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Geometry {
    /// The gutter's width, separator included.
    gutter: u32,
    /// Whether the vertical scroll bar is shown.
    vertical: bool,
    /// Whether the horizontal scroll bar is shown.
    horizontal: bool,
    /// The left edge of the text, where each line widget starts.
    text_left: i32,
    /// The width of the line widgets.
    text_width: u32,
    /// The bottom edge of the text area (the gutter ends there too).
    text_bottom: u32,
    /// How many whole lines fit.
    fit: usize,
}

/// A code editor: line numbers, the visible lines, the current line, and a blinking caret,
/// scrolling through a document of any length.
///
/// See the [module documentation](self) for how it draws and scrolls.
///
/// # Examples
///
/// ```rust
/// use chassis_code_editor::CodeEditor;
///
/// let text: String = (1..=5_000).map(|n| format!("let row_{n} = table.row({n});\n")).collect();
/// let mut editor = CodeEditor::from_text(&text).at(10, 10).size(560, 196);
///
/// editor.scroll_to_line(4_095);
/// assert_eq!(editor.first_visible_line(), 4_095);
/// assert_eq!(editor.line_count(), 5_001);
/// ```
#[derive(Debug)]
pub struct CodeEditor {
    core: WidgetCore,
    parts: PartList,
    state: EditorState,
    font: Font,
    tab_width: usize,
    line_height: u32,
    /// The number of line widgets the pool was built with.
    pool: usize,
    /// The first visible line.
    top: usize,
    /// The horizontal scroll, in pixels.
    scroll_x: u32,
    /// The most columns any line was seen to take: the whole document when its text is set,
    /// and each line as it is shown.
    widest: usize,
    focused: bool,
    /// Whether the caret is in the on half of its blink.
    caret_on: bool,
    /// The time since the caret last turned on or off.
    blink: Duration,
    /// Fractions of a line (vertically) and of a pixel (horizontally) the wheel has moved and
    /// not yet scrolled.
    wheel: (f32, f32),
    /// The user moved the vertical or the horizontal scroll bar.
    bar_moved: (bool, bool),
    /// Scroll the caret into view at the next arrangement.
    reveal: bool,
    /// The first line and horizontal scroll last reported with `ViewportChanged`.
    reported: (usize, u32),
}

impl Default for CodeEditor {
    /// Creates an empty editor; the same as [`CodeEditor::new`].
    ///
    /// # Returns
    ///
    /// The editor.
    fn default() -> Self {
        Self::new()
    }
}

impl CodeEditor {
    /// Creates an empty editor.
    ///
    /// It is 400 by 200 pixels at the upper left-hand corner of its parent, uses the
    /// [`code_font`] with [`DEFAULT_LINE_HEIGHT`]-pixel lines and a tab width of
    /// [`DEFAULT_TAB_WIDTH`], and can take the keyboard focus.  The line pool holds enough line
    /// widgets for the height it has when it is added; reserve more with
    /// [`CodeEditor::max_visible_lines`] before making it taller.
    ///
    /// # Returns
    ///
    /// The new `CodeEditor`.
    pub fn new() -> Self {
        Self::with_state(EditorState::default())
    }

    /// Creates an editor on some text, with the caret at its start.
    ///
    /// # Arguments
    ///
    /// * `text` - The text to edit.
    ///
    /// # Returns
    ///
    /// The new `CodeEditor`.
    pub fn from_text(text: &str) -> Self {
        let mut editor = Self::with_state(EditorState::from_text(text));

        editor.widest = widest_line(text, editor.tab_width);
        editor
    }

    /// Creates an editor on an editing state.
    ///
    /// # Arguments
    ///
    /// * `state` - The document and selection.
    ///
    /// # Returns
    ///
    /// The new `CodeEditor`.
    fn with_state(state: EditorState) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(400, 200));

        core.set_event_mask(
            EventMask::POINTER_BUTTONS
                | EventMask::SCROLL
                | EventMask::TEXT
                | EventMask::FOCUS
                | EventMask::TIMER,
        );

        let mut editor = Self {
            core,
            parts: PartList::new(),
            state,
            font: code_font(),
            tab_width: DEFAULT_TAB_WIDTH,
            line_height: DEFAULT_LINE_HEIGHT,
            pool: 0,
            top: 0,
            scroll_x: 0,
            widest: 0,
            focused: false,
            caret_on: true,
            blink: Duration::ZERO,
            wheel: (0.0, 0.0),
            bar_moved: (false, false),
            reveal: false,
            reported: (0, 0),
        };

        editor.set_behavior(Behavior::FOCUSABLE);
        editor.pool = editor.pool_lines(200);
        editor
    }

    /// Sets the upper left-hand corner, relative to the parent `Widget`.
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

    /// Sets the width and height, and grows the line pool to fill the height.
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
        Widget::set_size(&mut self, size(width, height));
        self.pool = self.pool.max(self.pool_lines(height));
        self
    }

    /// Reserves a line pool large enough for `lines` visible lines, so the editor can be made
    /// taller later and still fill its height.  The pool never shrinks.
    ///
    /// # Arguments
    ///
    /// * `lines` - The most lines that will be visible.
    ///
    /// # Returns
    ///
    /// The editor, for chaining.
    #[must_use]
    pub fn max_visible_lines(mut self, lines: usize) -> Self {
        self.pool = self.pool.max(lines);
        self
    }

    /// Sets the code font.  Call it before [`CodeEditor::size`] if the line height changes
    /// too, so the pool is sized for it.
    ///
    /// # Arguments
    ///
    /// * `font` - The font; a monospace font keeps the columns aligned.
    ///
    /// # Returns
    ///
    /// The editor, for chaining.
    #[must_use]
    pub fn font(mut self, font: Font) -> Self {
        self.set_font(font);
        self
    }

    /// Sets the number of columns between tab stops.
    ///
    /// # Arguments
    ///
    /// * `columns` - The tab width; `0` counts as `1`.
    ///
    /// # Returns
    ///
    /// The editor, for chaining.
    #[must_use]
    pub fn tab_width(mut self, columns: usize) -> Self {
        self.set_tab_width(columns);
        self
    }

    /// Sets the height of each line.  Call it before [`CodeEditor::size`] so the pool is sized
    /// for it.
    ///
    /// # Arguments
    ///
    /// * `pixels` - The height, at least `1`.
    ///
    /// # Returns
    ///
    /// The editor, for chaining.
    #[must_use]
    pub fn line_height(mut self, pixels: u32) -> Self {
        self.line_height = pixels.max(1);
        self.pool = self.pool.max(self.pool_lines(self.get_size().h));
        self
    }

    /// Returns the editing state: the document and the selection.
    ///
    /// # Returns
    ///
    /// The state; change it with [`CodeEditor::execute`] or [`CodeEditor::apply`].
    pub fn editor(&self) -> &EditorState {
        &self.state
    }

    /// Returns the whole text.
    ///
    /// # Returns
    ///
    /// A copy of the document's text.
    pub fn text(&self) -> String {
        self.state.document().text()
    }

    /// Replaces the whole text, puts the caret at its start, and scrolls to the top.
    ///
    /// # Arguments
    ///
    /// * `text` - The new text.
    pub fn set_text(&mut self, text: &str) {
        let page = self.state.page_lines();

        self.state = EditorState::from_text(text);
        self.state.set_page_lines(page);
        self.widest = widest_line(text, self.tab_width);
        self.top = 0;
        self.scroll_x = 0;
        self.request_arrange_parts();
    }

    /// Runs an editing command (insert, delete, move, select) and scrolls the caret into view.
    /// Only the lines whose text, band, or caret changed are repainted.  Nothing is emitted.
    ///
    /// # Arguments
    ///
    /// * `command` - The command.
    ///
    /// # Returns
    ///
    /// The edit made, or `None` when the command only moved the selection or had nothing to do.
    pub fn execute(&mut self, command: Command) -> Option<AppliedEdit> {
        let edit = self.state.execute(command);

        self.after_change();
        edit
    }

    /// Applies a transaction made elsewhere (code Chassis generates, paste, undo); the selection
    /// moves with the text.  Nothing is emitted.
    ///
    /// # Arguments
    ///
    /// * `transaction` - The changes, as offsets into the current text.
    ///
    /// # Returns
    ///
    /// The edit made.
    ///
    /// # Errors
    ///
    /// Returns an [`EditError`] when the transaction is not valid; the text is then unchanged.
    pub fn apply(&mut self, transaction: Transaction) -> Result<AppliedEdit, EditError> {
        let edit = self.state.apply(transaction)?;

        self.after_change();
        Ok(edit)
    }

    /// Sets the selection and scrolls the caret into view.  Nothing is emitted.
    ///
    /// # Arguments
    ///
    /// * `selection` - The new selection; it is clamped into the document.
    pub fn set_selection(&mut self, selection: Selection) {
        self.state.set_selection(selection);
        self.after_change();
    }

    /// Returns the number of lines in the document.
    ///
    /// # Returns
    ///
    /// The line count, at least `1`.
    pub fn line_count(&self) -> usize {
        self.state.document().line_count()
    }

    /// Returns the caret's line: the current line, drawn with the band and a black number.
    ///
    /// # Returns
    ///
    /// The line, from zero.
    pub fn current_line(&self) -> usize {
        let document = self.state.document();

        document.line_of(self.state.selection().caret())
    }

    /// Returns the first visible line.
    ///
    /// # Returns
    ///
    /// The line at the top of the editor, from zero.
    pub fn first_visible_line(&self) -> usize {
        self.top
    }

    /// Returns how many whole lines fit in the editor (at most the pool's size).
    ///
    /// # Returns
    ///
    /// The count, at least `1`.
    pub fn visible_lines(&self) -> usize {
        self.geometry().fit.min(self.pool.max(1))
    }

    /// Scrolls so a line is the first visible one (clamped so the last page stays full).
    /// `ViewportChanged` is emitted before the next frame.
    ///
    /// # Arguments
    ///
    /// * `line` - The line to show at the top, from zero.
    pub fn scroll_to_line(&mut self, line: usize) {
        self.top = line.min(self.max_top());
        self.request_arrange_parts();
    }

    /// Returns the horizontal scroll.
    ///
    /// # Returns
    ///
    /// How far the text is scrolled to the left, in pixels.
    pub fn horizontal_offset(&self) -> u32 {
        self.scroll_x
    }

    /// Scrolls the text sideways (clamped to the widest line seen).  `ViewportChanged` is
    /// emitted before the next frame.
    ///
    /// # Arguments
    ///
    /// * `pixels` - How far to scroll the text to the left.
    pub fn set_horizontal_offset(&mut self, pixels: u32) {
        self.scroll_x = pixels.min(self.max_scroll_x());
        self.request_arrange_parts();
    }

    /// Returns the code font.
    ///
    /// # Returns
    ///
    /// The font.
    pub fn get_font(&self) -> &Font {
        &self.font
    }

    /// Sets the code font; the line numbers use the same family at [`NUMBER_FONT_SIZE`]
    /// points.  Every visible line is repainted.
    ///
    /// # Arguments
    ///
    /// * `font` - The font; a monospace font keeps the columns aligned.
    pub fn set_font(&mut self, font: Font) {
        self.font = font;
        self.request_arrange_parts();
    }

    /// Returns the number of columns between tab stops.
    ///
    /// # Returns
    ///
    /// The tab width, at least `1`.
    pub fn get_tab_width(&self) -> usize {
        self.tab_width
    }

    /// Sets the number of columns between tab stops.  Every visible line with a tab is
    /// repainted.
    ///
    /// # Arguments
    ///
    /// * `columns` - The tab width; `0` counts as `1`.
    pub fn set_tab_width(&mut self, columns: usize) {
        let columns = columns.max(1);

        if columns != self.tab_width {
            self.tab_width = columns;
            self.widest = widest_line(&self.state.document().text(), columns);
            self.request_arrange_parts();
        }
    }

    /// Returns the height of each line.
    ///
    /// # Returns
    ///
    /// The height in pixels.
    pub fn get_line_height(&self) -> u32 {
        self.line_height
    }

    /// Sets the height of each line and lays the lines out again.  The pool keeps its size;
    /// reserve more with [`CodeEditor::max_visible_lines`] when the lines get shorter.
    ///
    /// # Arguments
    ///
    /// * `pixels` - The height, at least `1`.
    pub fn set_line_height(&mut self, pixels: u32) {
        self.line_height = pixels.max(1);
        self.request_arrange_parts();
    }

    /// Returns the gutter part, which shows the line numbers.
    ///
    /// # Returns
    ///
    /// The [`Gutter`]'s ID; the editor's own ID before it is added to a `WidgetCache`.
    pub fn gutter(&self) -> WidgetId {
        self.typed_parts().gutter
    }

    /// Returns the text area: the pool of line widgets.
    ///
    /// # Returns
    ///
    /// The [`EditorLine`] IDs in slot order; empty before the editor is added to a
    /// `WidgetCache`.
    pub fn text_area(&self) -> Vec<WidgetId> {
        self.typed_parts().lines
    }

    /// Returns the scroll bars.
    ///
    /// # Returns
    ///
    /// The vertical and the horizontal `ScrollBar`'s IDs; the editor's own ID before it is
    /// added to a `WidgetCache`.
    pub fn scroll_bars(&self) -> (WidgetId, WidgetId) {
        let parts = self.typed_parts();

        (parts.vertical, parts.horizontal)
    }

    /// Returns how many line widgets to create for a height.
    ///
    /// # Arguments
    ///
    /// * `height` - The editor's height in pixels.
    ///
    /// # Returns
    ///
    /// The number of line widgets, at least `1`.
    fn pool_lines(&self, height: u32) -> usize {
        ((height / self.line_height.max(1)) as usize).max(1)
    }

    /// Returns the estimated width of one character of the code font, used only for the
    /// horizontal scroll range.
    ///
    /// # Returns
    ///
    /// The width in pixels, at least `1`.
    fn char_width(&self) -> u32 {
        ((f32::from(self.font.size()) * CHAR_WIDTH_EM).ceil() as u32).max(1)
    }

    /// Returns how wide the widest line seen is, padding and caret included.
    ///
    /// # Returns
    ///
    /// The width in pixels.
    fn content_width(&self) -> u32 {
        self.widest as u32 * self.char_width() + 2 * TEXT_PADDING as u32 + CARET_WIDTH
    }

    /// Works out where the parts go for the editor's size: the gutter's width, which scroll
    /// bars are shown, and the text area.
    ///
    /// # Returns
    ///
    /// The geometry.
    fn geometry(&self) -> Geometry {
        let frame = self.get_size();
        let lines = self.line_count();
        let gutter = gutter_width(lines);
        let text_left = INSET + gutter;
        let fit_in = |height: u32| {
            ((height.saturating_sub(INSET + TOP_PADDING) / self.line_height.max(1)) as usize).max(1)
        };
        let wide = |right: u32| self.content_width() > right.saturating_sub(text_left);
        let mut vertical = lines > fit_in(frame.h.saturating_sub(INSET));
        let horizontal =
            wide(
                frame
                    .w
                    .saturating_sub(if vertical { DEFAULT_THICKNESS } else { INSET }),
            );

        if horizontal && !vertical {
            vertical = lines > fit_in(frame.h.saturating_sub(DEFAULT_THICKNESS));
        }

        let right = frame
            .w
            .saturating_sub(if vertical { DEFAULT_THICKNESS } else { INSET });
        let text_bottom =
            frame
                .h
                .saturating_sub(if horizontal { DEFAULT_THICKNESS } else { INSET });

        Geometry {
            gutter,
            vertical,
            horizontal,
            text_left: text_left as i32,
            text_width: right.saturating_sub(text_left),
            text_bottom,
            fit: fit_in(text_bottom),
        }
    }

    /// Returns the largest first visible line.
    ///
    /// # Returns
    ///
    /// The line count less the visible lines; `0` when every line fits.
    fn max_top(&self) -> usize {
        self.line_count().saturating_sub(self.visible_lines())
    }

    /// Returns the largest horizontal scroll.
    ///
    /// # Returns
    ///
    /// The widest line's width less the text area's, in pixels; `0` when every line fits.
    fn max_scroll_x(&self) -> u32 {
        self.content_width()
            .saturating_sub(self.geometry().text_width)
    }

    /// Returns the line a pool slot shows: the visible line `n` with `n % pool == slot`.
    ///
    /// # Arguments
    ///
    /// * `slot` - The slot, from zero.
    ///
    /// # Returns
    ///
    /// The line, or `None` when the slot is not needed (fewer lines are visible than the pool
    /// holds, or the document ends).
    fn slot_line(&self, slot: usize) -> Option<usize> {
        let pool = self.pool.max(1);
        let line = self.top + (slot + pool - self.top % pool) % pool;
        let row = line - self.top;

        (row < self.visible_lines() && line < self.line_count()).then_some(line)
    }

    /// Restarts the caret's blink and schedules the parts to follow a change to the text or
    /// the selection, scrolling the caret into view.
    fn after_change(&mut self) {
        self.caret_on = true;
        self.blink = Duration::ZERO;
        self.reveal = true;
        self.request_arrange_parts();
    }

    /// Scrolls so the caret is within the visible lines and, as far as the estimated character
    /// width tells, within the text area's width.
    fn reveal_caret(&mut self) {
        let line = self.current_line();
        let visible = self.visible_lines();

        if line < self.top {
            self.top = line;
        } else if line >= self.top + visible {
            self.top = line + 1 - visible;
        }

        let document = self.state.document();
        let caret = self.state.selection().caret();
        let prefix = document
            .slice(document.line_start(line)..caret)
            .unwrap_or_default();
        let x = display_columns(&prefix, self.tab_width) as u32 * self.char_width();
        let room = self
            .geometry()
            .text_width
            .saturating_sub(2 * TEXT_PADDING as u32 + CARET_WIDTH);

        if x < self.scroll_x {
            self.scroll_x = x;
        } else if x > self.scroll_x + room {
            self.scroll_x = x - room;
        }
    }

    /// Scrolls by whole lines, keeping the fraction for later.
    ///
    /// # Arguments
    ///
    /// * `lines` - How far; positive shows lines further down.
    ///
    /// # Returns
    ///
    /// `true` if the editor could scroll that way; `false` for no distance (or not a number).
    fn scroll_lines(&mut self, lines: f32) -> bool {
        let max = self.max_top();

        if lines == 0.0 || !lines.is_finite() {
            return false;
        }

        if (lines > 0.0 && self.top >= max) || (lines < 0.0 && self.top == 0) {
            self.wheel.0 = 0.0;
            return false;
        }

        let total = self.wheel.0 + lines;
        let whole = total.trunc();

        self.wheel.0 = total - whole;

        if whole != 0.0 {
            self.top = (self.top as i64 + whole as i64).clamp(0, max as i64) as usize;
            self.request_arrange_parts();
        }

        true
    }

    /// Scrolls sideways by whole pixels, keeping the fraction for later.
    ///
    /// # Arguments
    ///
    /// * `pixels` - How far; positive shows text further right.
    ///
    /// # Returns
    ///
    /// `true` if the editor could scroll that way; `false` for no distance (or not a number).
    fn scroll_pixels(&mut self, pixels: f32) -> bool {
        let max = self.max_scroll_x();

        if pixels == 0.0 || !pixels.is_finite() {
            return false;
        }

        if (pixels > 0.0 && self.scroll_x >= max) || (pixels < 0.0 && self.scroll_x == 0) {
            self.wheel.1 = 0.0;
            return false;
        }

        let total = self.wheel.1 + pixels;
        let whole = total.trunc();

        self.wheel.1 = total - whole;

        if whole != 0.0 {
            self.scroll_x =
                (i64::from(self.scroll_x) + whole as i64).clamp(0, i64::from(max)) as u32;
            self.request_arrange_parts();
        }

        true
    }

    /// Shows or hides a scroll bar and sets its thumb from a position and a range.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the bar.
    /// * `id` - The bar's ID.
    /// * `shown` - Whether the bar is shown.
    /// * `position` - The scroll position, from `0` to `max`.
    /// * `max` - The largest position; `0` when everything fits.
    /// * `visible` - How much is visible, in the same units as `total`.
    /// * `total` - How much there is.
    /// * `step` - How far an arrow moves, in the units of `position`.
    #[allow(clippy::too_many_arguments)]
    fn update_bar(
        cache: &mut WidgetCache,
        id: WidgetId,
        shown: bool,
        position: f64,
        max: f64,
        visible: f64,
        total: f64,
        step: f64,
    ) {
        if let Some(widget) = cache.get_mut(id)
            && widget.is_hidden() == shown
        {
            widget.set_hidden(!shown);
        }

        let Some(bar) = cache.get_as_mut::<ScrollBar>(id) else {
            return;
        };

        bar.set_proportion(visible, total.max(1.0));

        if max <= 0.0 {
            bar.set_step(0.0);
            bar.set_value(0.0);
            return;
        }

        bar.set_step(step / max);

        if (bar.get_value() * max).round() != position {
            bar.set_value(position / max);
        }
    }
}

/// Returns the most columns any line of a text takes, with its tabs expanded.
///
/// # Arguments
///
/// * `text` - The text.
/// * `tab_width` - The columns between tab stops.
///
/// # Returns
///
/// The widest line's column count.
fn widest_line(text: &str, tab_width: usize) -> usize {
    text.split('\n')
        .map(|line| display_columns(line.strip_suffix('\r').unwrap_or(line), tab_width))
        .max()
        .unwrap_or(0)
}

impl Widget for CodeEditor {
    /// Returns the editor's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the editor's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws what the parts do not cover: the white background, the gutter's color down the
    /// left edge, and the frame, one pixel wide, or two while the editor has the focus.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the editor.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let gutter = self.geometry().gutter;

        paint::fill(p, self.style().background.unwrap_or(Color::WHITE));
        p.fill_rect(
            Rect::new(0, 0, INSET + gutter, bounds.h),
            crate::style::GUTTER_COLOR,
        );
        paint::border(p, bounds, Color::BLACK, if self.focused { 2 } else { 1 });
    }

    /// The editor draws its own focus look: the two-pixel frame.
    ///
    /// # Returns
    ///
    /// Always `None`.
    fn focus_rect(&self) -> Option<Rect> {
        None
    }

    /// Returns `true`: the engine asks the system for text input while the editor has the
    /// focus.
    ///
    /// # Returns
    ///
    /// `true`.
    fn accepts_text_input(&self) -> bool {
        true
    }

    /// Inserts typed text, scrolls with the wheel, blinks the caret, and follows the focus.
    ///
    /// # Arguments
    ///
    /// * `event` - The event, sent to the editor or bubbling up from a part.
    /// * `ctx` - The context used to ask for animation ticks and read the drawing mode.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what the editor handled.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::TextEntered { text, .. } => {
                self.execute(Command::Insert(text.clone()));
                Propagation::Stop
            }
            Event::Scrolled { precise, .. } => {
                let down = self.scroll_lines(-precise.y * WHEEL_LINES);
                let right = self
                    .scroll_pixels(precise.x * (HORIZONTAL_STEP_CHARS * self.char_width()) as f32);

                if down || right {
                    Propagation::Stop
                } else {
                    // At the end already: let a scrolling parent have it.
                    Propagation::Continue
                }
            }
            Event::FocusGained { .. } => {
                self.focused = true;
                self.caret_on = true;
                self.blink = Duration::ZERO;
                self.set_invalidated(true);
                self.request_arrange_parts();
                ctx.request_animation();
                Propagation::Continue
            }
            Event::FocusLost { .. } => {
                self.focused = false;
                self.set_invalidated(true);
                self.request_arrange_parts();
                Propagation::Continue
            }
            Event::Tick { elapsed } => {
                if self.focused {
                    if self.effective_drawing_mode(ctx).is_outline() {
                        // No blinking in outline mode: the caret stays on.
                        if !self.caret_on {
                            self.caret_on = true;
                            self.request_arrange_parts();
                        }
                    } else {
                        self.blink += *elapsed;

                        if self.blink >= BLINK_INTERVAL {
                            self.blink = Duration::ZERO;
                            self.caret_on = !self.caret_on;
                            self.request_arrange_parts();
                        }
                    }

                    ctx.request_animation();
                }

                Propagation::Continue
            }
            _ => self.feed_controllers(event, ctx),
        }
    }

    /// Returns the editor as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the editor as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for CodeEditor {
    /// Creates the line pool, then the gutter and the scroll bars (so they are drawn over the
    /// lines).
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        for i in 0..self.pool {
            parts.add(format!("line:{i}"), EditorLine::new());
        }

        parts.add("gutter", Gutter::new());
        parts.add("vertical", ScrollBar::vertical());
        parts.add("horizontal", ScrollBar::horizontal());
    }

    /// Returns the editor's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the editor's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Follows the scroll bars, scrolls the caret into view after a change, points each line
    /// widget at the visible line it shows and the gutter at the visible numbers, and updates
    /// the scroll bars.  Emits `ViewportChanged` if the editor scrolled.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Queues the events.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        if self.parts.is_empty() {
            return;
        }

        let parts = self.typed_parts();
        let (vertical_moved, horizontal_moved) = std::mem::take(&mut self.bar_moved);

        if vertical_moved && let Some(bar) = cache.get_as::<ScrollBar>(parts.vertical) {
            self.top = (bar.get_value() * self.max_top() as f64).round() as usize;
        }

        if horizontal_moved && let Some(bar) = cache.get_as::<ScrollBar>(parts.horizontal) {
            self.scroll_x = (bar.get_value() * f64::from(self.max_scroll_x())).round() as u32;
        }

        if std::mem::take(&mut self.reveal) {
            self.reveal_caret();
        }

        self.top = self.top.min(self.max_top());

        // The lines about to be shown may be wider than any seen so far, which can bring in the
        // horizontal scroll bar and so change how many lines fit: measure them first.
        for line in self.top..(self.top + self.pool).min(self.line_count()) {
            let columns = display_columns(&self.state.document().line(line), self.tab_width);

            self.widest = self.widest.max(columns);
        }

        self.top = self.top.min(self.max_top());

        let visible = self.visible_lines();

        self.state.set_page_lines(visible);

        let current = self.current_line();
        let caret = self.state.selection().caret();
        let caret_column = caret - self.state.document().line_start(current);
        let show_caret = self.focused && self.caret_on;

        for (slot, &id) in parts.lines.iter().enumerate() {
            let line = self.slot_line(slot);

            if let Some(line) = line {
                let text = self.state.document().line(line);

                if let Some(widget) = cache.get_as_mut::<EditorLine>(id) {
                    widget.bind(
                        line,
                        text,
                        LineLook {
                            current: line == current,
                            caret: (show_caret && line == current).then_some(caret_column),
                            scroll_x: self.scroll_x,
                            tab_width: self.tab_width,
                            font: self.font.clone(),
                        },
                    );
                }
            } else if let Some(widget) = cache.get_as_mut::<EditorLine>(id) {
                widget.unbind();
            }

            if let Some(widget) = cache.get_mut(id)
                && widget.is_hidden() != line.is_none()
            {
                widget.set_hidden(line.is_none());
            }
        }

        self.scroll_x = self.scroll_x.min(self.max_scroll_x());

        let shown = self.line_count().saturating_sub(self.top).min(visible);

        if let Some(gutter) = cache.get_as_mut::<Gutter>(parts.gutter) {
            gutter.bind(
                self.top,
                shown,
                Some(current),
                self.line_height,
                self.font.with_size(NUMBER_FONT_SIZE),
            );
        }

        let geometry = self.geometry();
        let max_top = self.max_top();
        let max_x = self.max_scroll_x();

        Self::update_bar(
            cache,
            parts.vertical,
            geometry.vertical,
            self.top as f64,
            max_top as f64,
            visible as f64,
            self.line_count() as f64,
            1.0,
        );
        Self::update_bar(
            cache,
            parts.horizontal,
            geometry.horizontal,
            f64::from(self.scroll_x),
            f64::from(max_x),
            f64::from(geometry.text_width),
            f64::from(self.content_width()),
            f64::from(HORIZONTAL_STEP_CHARS * self.char_width()),
        );

        if self.reported != (self.top, self.scroll_x) {
            self.reported = (self.top, self.scroll_x);
            ctx.emit(Event::ViewportChanged {
                id: self.get_id(),
                offset: point(self.scroll_x as i32, self.top as i32),
            });
        }
    }

    /// Places the gutter down the left edge, each line widget at its line's row right of the
    /// gutter, and the scroll bars along the right and bottom edges.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let frame = self.get_size();
        let geometry = self.geometry();
        let lines = self.parts.list("line");
        let mut placed = Vec::with_capacity(lines.len() + 3);
        let first_row = (INSET + TOP_PADDING) as i32;

        for (slot, id) in lines.into_iter().enumerate() {
            let row = self.slot_line(slot).map_or(0, |line| line - self.top);

            placed.push((
                id,
                Rect::new(
                    geometry.text_left,
                    first_row + (row as u32 * self.line_height) as i32,
                    geometry.text_width,
                    self.line_height,
                ),
            ));
        }

        if let Some(id) = self.parts.get("gutter") {
            placed.push((
                id,
                Rect::new(
                    INSET as i32,
                    INSET as i32,
                    geometry.gutter,
                    geometry.text_bottom.saturating_sub(INSET),
                ),
            ));
        }

        let bars_bottom = if geometry.horizontal {
            frame.h.saturating_sub(DEFAULT_THICKNESS)
        } else {
            frame.h
        };

        if let Some(id) = self.parts.get("vertical") {
            placed.push((
                id,
                Rect::new(
                    frame.w.saturating_sub(DEFAULT_THICKNESS) as i32,
                    0,
                    DEFAULT_THICKNESS,
                    bars_bottom,
                ),
            ));
        }

        if let Some(id) = self.parts.get("horizontal") {
            let width = if geometry.vertical {
                frame.w.saturating_sub(DEFAULT_THICKNESS)
            } else {
                frame.w
            };

            placed.push((
                id,
                Rect::new(
                    0,
                    frame.h.saturating_sub(DEFAULT_THICKNESS) as i32,
                    width,
                    DEFAULT_THICKNESS,
                ),
            ));
        }

        placed
    }

    /// Notes that the user moved a scroll bar.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Not used.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if !matches!(event, Event::ValueChanged { .. }) {
            return;
        }

        match self.parts.name_of(part) {
            Some("vertical") => self.bar_moved.0 = true,
            Some("horizontal") => self.bar_moved.1 = true,
            _ => return,
        }

        self.request_arrange_parts();
    }
}

impl TypedParts for CodeEditor {
    type Parts = CodeEditorParts;

    /// Returns the editor's parts by role.
    ///
    /// # Returns
    ///
    /// The part IDs; before the editor is added to a `WidgetCache` the lines are empty and the
    /// others are the editor's own ID.
    fn typed_parts(&self) -> CodeEditorParts {
        let own = self.get_id();

        CodeEditorParts {
            gutter: self.parts.get("gutter").unwrap_or(own),
            lines: self.parts.list("line"),
            vertical: self.parts.get("vertical").unwrap_or(own),
            horizontal: self.parts.get("horizontal").unwrap_or(own),
        }
    }
}
