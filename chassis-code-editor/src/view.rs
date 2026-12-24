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
//!    ├── "horizontal"         ScrollBar   shown when the widest line does not fit
//!    └── "find:panel", "find:field", "find:previous", "find:next", "find:close"
//!                             the find bar (Ctrl+F): a panel with the match count, a TextField,
//!                             and three GlyphButtons; hidden until it is opened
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
//! * **Input:** the editing keys, mouse selection (click, Shift+click, double- and triple-click,
//!   drag), the clipboard, and the input method's composition, drawn underlined at the caret.
//!   Selected text is drawn inverted, white on black. See the [`input`](crate::input) module.
//!
//! It emits `ViewportChanged { id, offset }` whenever it scrolls: `offset.y` is the first visible
//! line ([`CodeEditor::first_visible_line`]) and `offset.x` the horizontal scroll in pixels. After
//! each edit the user makes it emits `TextChanged { id }` and posts an
//! [`EditorTextChanged`] with the edited range; after the user moves the
//! caret or the selection it emits `SelectionChanged { id }` and posts an
//! [`EditorSelectionChanged`].
//!
//! * **Find:** Ctrl+F (Cmd+F on macOS) opens a find bar in the upper right. The matches update as
//!   the search text changes and are outlined; the current one is selected and scrolled into
//!   view. Return and F3 step to the next match, Shift+Return and Shift+F3 to the previous one,
//!   both wrapping around the file; Alt+C and Alt+W turn "match case" and "whole word" on and
//!   off; Escape closes the bar and returns the focus to the editor at the current match. Each
//!   change of the search posts a [`FindChanged`]. See
//!   [`CodeEditor::open_find`] and the [`find`](crate::find) module.
//! * **Tools such as the Chassis designer** use the [`api`](crate::api) through the editor:
//!   [`CodeEditor::insert_function`], [`CodeEditor::find_function`], [`CodeEditor::reveal_range`],
//!   [`CodeEditor::set_caret`], [`CodeEditor::focus`], guarded ranges (drawn on a light gray band;
//!   the user's edits inside them are refused with a [`GuardedEditBlocked`]), and decorations
//!   (a pale band behind highlighted text, and markers in the gutter). Each of their edits emits
//!   `TextChanged { id }` and posts an [`EditorTextChanged`], and each selection change
//!   `SelectionChanged { id }` and an [`EditorSelectionChanged`], before the next frame.
//!
//! ```mermaid
//! flowchart LR
//!   S[EditorState] -- visible lines only --> E[CodeEditor]
//!   E -- binds line n to slot n % pool --> L[EditorLine textures]
//!   E -- first line, current line --> G[Gutter]
//!   W[wheel / scroll bars] --> E
//!   E -- ViewportChanged --> A[application callbacks]
//! ```

use crate::api::{Anchor, Decoration, DecorationId, DecorationKind, GuardId};
use crate::assist::{
    AssistPopup, CompletionItem, CompletionList, CompletionRequested, HOVER_DELAY, HoverRequested,
    Info, InfoKind, SignatureRequested, name_at, name_start,
};
use crate::buffer::EditError;
use crate::command::{AppliedEdit, Command, EditorState};
use crate::find::{FindOptions, FindState};
use crate::gutter::{Gutter, gutter_width};
use crate::highlight::{HighlightError, HighlightTheme, Highlighter};
use crate::indent::{self, IndentUnit};
use crate::input::{
    Composition, EditorAction, EditorSelectionChanged, EditorTextChanged, FindChanged, FindKey,
    GuardedEditBlocked, find_key, key_action, normalize_paste, offset_in_line,
};
use crate::selection::Selection;
use crate::style::{
    CARET_WIDTH, CHAR_WIDTH_EM, COMPLETION_WIDTH, COMPOSITION_UNDERLINE, DEFAULT_LINE_HEIGHT,
    DEFAULT_TAB_WIDTH, DIAGNOSTIC_UNDERLINE, ERROR_COLOR, FIND_BUTTON, FIND_BUTTON_X,
    FIND_BUTTON_Y, FIND_COUNT, FIND_FIELD, FIND_FONT_SIZE, FIND_HEIGHT, FIND_MARGIN,
    FIND_PREFILL_LIMIT, FIND_WIDTH, INFO_LINES, INFO_WIDTH, INSET, NUMBER_FONT_SIZE, POPUP_PADDING,
    TEXT_PADDING, TOP_PADDING, WARNING_COLOR, code_font, display_columns, expand_tabs,
};
use crate::theme::EditorTheme;
use crate::themes;
use crate::transaction::Transaction;
use pushrod::cache::{CacheHint, WidgetCache};
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder, TypedParts};
use pushrod::event::{Event, EventCtx, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle};
use pushrod::properties::{Property, core_properties, expect_text, set_core_property, track};
use pushrod::registry::PropertyValue;
use pushrod::text::KeyBindings;
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::scroll_bar::{DEFAULT_THICKNESS, ScrollBar};
use pushrod_widgets::text_field::TextField;
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

/// How many lines one notch of the wheel scrolls.
pub const WHEEL_LINES: f32 = 3.0;

/// How many characters a horizontal scroll bar arrow, or a notch of a sideways wheel, scrolls.
pub const HORIZONTAL_STEP_CHARS: u32 = 3;

/// How long the caret stays on, and then off, while it blinks.
pub const BLINK_INTERVAL: Duration = Duration::from_millis(500);

/// The text a line measures at each paint to learn the font's real character width, which the
/// mouse and the input method's candidate window use.
const MEASURE: &str = "0000000000";

/// The part of a line inside the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LineSelection {
    /// The byte column the selection starts at in the line.
    start: usize,
    /// The byte column it ends at, at most the end of the line's text.
    end: usize,
    /// Whether the line ending is selected too: one more character's width is drawn selected.
    newline: bool,
}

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
    /// The part of the line that is selected.
    selection: Option<LineSelection>,
    /// The input method's composition, and the byte column of the caret it is drawn at.
    composition: Option<(usize, Composition)>,
    /// The width of one character, measured at each paint and shared with the editor.
    advance: Rc<Cell<f32>>,
    /// The syntax colors: byte columns of the text and their color; the rest is drawn in the
    /// foreground color.
    colors: Vec<(Range<usize>, Color)>,
    /// The guarded byte columns, and whether the band fills the line's whole width.
    guarded: Vec<(Range<usize>, bool)>,
    /// The highlighted byte columns.
    highlighted: Vec<Range<usize>>,
    /// The byte columns of the find bar's matches, drawn outlined.
    matches: Vec<Range<usize>>,
    /// The byte columns of the brackets boxed: the one next to the caret and its partner.
    brackets: Vec<Range<usize>>,
    /// The byte columns of the errors and warnings, each with the color of its underline.
    underlines: Vec<(Range<usize>, Color)>,
    /// The colors the line is drawn in.
    theme: EditorTheme,
}

impl EditorLine {
    /// Creates an empty line.
    ///
    /// # Arguments
    ///
    /// * `advance` - Where to record the width of one character, measured at each paint.
    ///
    /// # Returns
    ///
    /// The line, showing nothing until the editor binds it.
    fn new(advance: Rc<Cell<f32>>) -> Self {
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
            selection: None,
            composition: None,
            advance,
            colors: Vec::new(),
            guarded: Vec::new(),
            highlighted: Vec::new(),
            matches: Vec::new(),
            brackets: Vec::new(),
            underlines: Vec::new(),
            theme: themes::LIGHT,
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
            || self.font != look.font
            || self.selection != look.selection
            || self.composition != look.composition
            || self.colors != look.colors
            || self.guarded != look.guarded
            || self.highlighted != look.highlighted
            || self.matches != look.matches
            || self.brackets != look.brackets
            || self.underlines != look.underlines
            || self.theme != look.theme;

        self.index = Some(index);
        self.text = text;
        self.current = look.current;
        self.caret = look.caret;
        self.scroll_x = look.scroll_x;
        self.tab_width = look.tab_width;
        self.font = look.font;
        self.selection = look.selection;
        self.composition = look.composition;
        self.colors = look.colors;
        self.guarded = look.guarded;
        self.highlighted = look.highlighted;
        self.matches = look.matches;
        self.brackets = look.brackets;
        self.underlines = look.underlines;
        self.theme = look.theme;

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
            self.selection = None;
            self.composition = None;
            self.colors.clear();
            self.guarded.clear();
            self.highlighted.clear();
            self.matches.clear();
            self.brackets.clear();
            self.underlines.clear();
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

    /// Returns the selected part of the line.
    ///
    /// # Returns
    ///
    /// The selected byte columns, and whether the line ending is selected too; `None` when
    /// nothing on the line is selected.
    pub fn selected_columns(&self) -> Option<(std::ops::Range<usize>, bool)> {
        self.selection.map(|s| (s.start..s.end, s.newline))
    }

    /// Returns the input method's composition text drawn on this line.
    ///
    /// # Returns
    ///
    /// The composition text, or `None` when there is none on this line.
    pub fn composition_text(&self) -> Option<&str> {
        self.composition.as_ref().map(|(_, c)| c.text.as_str())
    }

    /// Returns the syntax colors the line is drawn with.
    ///
    /// # Returns
    ///
    /// The highlighted byte columns of the text and their colors, in order; the rest of the
    /// text is drawn in the foreground color. Empty for plain text.
    pub fn syntax_colors(&self) -> &[(Range<usize>, Color)] {
        &self.colors
    }

    /// Returns the guarded (read-only) parts of the line, drawn on a light gray band.
    ///
    /// # Returns
    ///
    /// The guarded byte columns, each with whether the band fills the line's whole width (the
    /// guard covers the whole line). Empty when nothing on the line is guarded.
    pub fn guarded_columns(&self) -> &[(Range<usize>, bool)] {
        &self.guarded
    }

    /// Returns the parts of the line under a highlight decoration.
    ///
    /// # Returns
    ///
    /// The highlighted byte columns, in the order the decorations were added.
    pub fn highlighted_columns(&self) -> &[Range<usize>] {
        &self.highlighted
    }

    /// Returns the matches of the find bar's search on the line, which are drawn outlined; the
    /// current match is the selection and is not among them.
    ///
    /// # Returns
    ///
    /// The matched byte columns, in order.
    pub fn matched_columns(&self) -> &[Range<usize>] {
        &self.matches
    }

    /// Returns the byte columns of the brackets boxed on the line: the one next to the caret
    /// and its partner.
    ///
    /// # Returns
    ///
    /// The columns, in order; empty when no bracket on the line is boxed.
    pub fn bracket_columns(&self) -> &[Range<usize>] {
        &self.brackets
    }

    /// Returns the byte columns of the errors and warnings underlined on the line.
    ///
    /// # Returns
    ///
    /// Each underlined range with its color (red for an error, amber for a warning); an empty
    /// range is drawn one character wide.
    pub fn underlined_columns(&self) -> &[(Range<usize>, Color)] {
        &self.underlines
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
    /// The selected part of the line.
    selection: Option<LineSelection>,
    /// The input method's composition and the caret's byte column, on the caret's line.
    composition: Option<(usize, Composition)>,
    /// The syntax colors of the line's text.
    colors: Vec<(Range<usize>, Color)>,
    /// The guarded byte columns, and whether each band fills the whole width.
    guarded: Vec<(Range<usize>, bool)>,
    /// The highlighted byte columns.
    highlighted: Vec<Range<usize>>,
    /// The byte columns of the find bar's matches.
    matches: Vec<Range<usize>>,
    /// The byte columns of the boxed brackets.
    brackets: Vec<Range<usize>>,
    /// The byte columns of the errors and warnings, with their colors.
    underlines: Vec<(Range<usize>, Color)>,
    /// The colors to draw the line in.
    theme: EditorTheme,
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

    /// Draws the line in its [`EditorTheme`]'s colors: the background (the current line's band on
    /// the current line), the band behind guarded text (not on the current line, whose band is
    /// drawn over it, as in the mockup), the band behind highlighted text, the text in its syntax
    /// colors (the text color where it is plain) with its tabs expanded, a straight red or amber
    /// line under errors and warnings, the selection, the input method's composition underlined
    /// at the caret, and the two-pixel caret. A style set with `set_style` replaces the
    /// background, and its foreground replaces the text and caret colors. The text is never wrapped;
    /// what does not fit is cropped at the line's edges.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the line.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let style = self.style();
        let theme = &self.theme;
        let background = if self.current {
            theme.current_line
        } else {
            style.background.unwrap_or(theme.background)
        };
        let foreground = style.foreground.unwrap_or(theme.text);
        let text_style = TextStyle::new(self.font.clone(), foreground, TextJustify::Left);
        let left = TEXT_PADDING - self.scroll_x as i32;

        paint::fill(p, background);
        self.advance
            .set(p.text_width(&text_style, MEASURE) as f32 / MEASURE.len() as f32);

        // The text as drawn: the composition goes in at the caret until it is committed.
        let text = match &self.composition {
            Some((column, composition)) => {
                let column = (*column).min(self.text.len());
                let mut text = self.text.clone();

                text.insert_str(column, &composition.text);
                text
            }
            None => self.text.clone(),
        };
        let shown = expand_tabs(&text, self.tab_width);
        let columns = |byte: usize| display_columns(&text[..byte.min(text.len())], self.tab_width);
        let x_at = |p: &mut dyn Painter, column: usize| {
            let prefix: String = shown.chars().take(column).collect();

            left + p.text_width(&text_style, &prefix) as i32
        };
        let band = |p: &mut dyn Painter, bytes: &Range<usize>, full: bool, color: Color| {
            let (x0, x1) = if full {
                (0, bounds.w as i32)
            } else {
                (x_at(p, columns(bytes.start)), x_at(p, columns(bytes.end)))
            };

            p.fill_rect(Rect::new(x0, 0, (x1 - x0).max(0) as u32, bounds.h), color);
        };

        if !self.current {
            for (bytes, full) in &self.guarded {
                band(p, bytes, *full, theme.guarded);
            }
        }

        for bytes in &self.highlighted {
            band(p, bytes, false, theme.highlight);
        }

        for bytes in &self.matches {
            let (x0, x1) = (x_at(p, columns(bytes.start)), x_at(p, columns(bytes.end)));
            let outline = Rect::new(
                x0,
                1,
                (x1 - x0).max(1) as u32,
                bounds.h.saturating_sub(2).max(1),
            );

            paint::border_rect(p, outline, theme.find_match, 1);
        }

        for bytes in &self.brackets {
            let (x0, x1) = (x_at(p, columns(bytes.start)), x_at(p, columns(bytes.end)));
            let outline = Rect::new(
                x0,
                1,
                (x1 - x0).max(1) as u32,
                bounds.h.saturating_sub(2).max(1),
            );

            paint::border_rect(p, outline, theme.bracket_match, 1);
        }

        let colors = match &self.composition {
            Some((column, composition)) => {
                shift_colors(&self.colors, *column, composition.text.len())
            }
            None => self.colors.clone(),
        };

        for (bytes, color) in color_runs(&text, &colors, foreground) {
            let (from, to) = (columns(bytes.start), columns(bytes.end));
            let piece: String = shown.chars().skip(from).take(to - from).collect();

            if piece.is_empty() {
                continue;
            }

            // As wide as the text, so it is never wrapped; the texture crops what does not fit.
            let width = p.text_width(&text_style, &piece) + 2;
            let x = x_at(p, from);

            p.text(Rect::new(x, 0, width, bounds.h), &text_style, color, &piece);
        }

        for (bytes, color) in &self.underlines {
            let from = columns(bytes.start);
            let to = columns(bytes.end).max(from + 1);
            let x0 = x_at(p, from);
            let x1 = if to > shown.chars().count() {
                x0 + p.text_width(&text_style, " ").max(1) as i32 * (to - from) as i32
            } else {
                x_at(p, to)
            };

            p.fill_rect(
                Rect::new(
                    x0,
                    bounds.h.saturating_sub(DIAGNOSTIC_UNDERLINE + 1) as i32,
                    (x1 - x0).max(1) as u32,
                    DIAGNOSTIC_UNDERLINE,
                ),
                *color,
            );
        }

        if let (Some(selection), None) = (self.selection, &self.composition) {
            let (from, to) = (columns(selection.start), columns(selection.end));
            let x0 = x_at(p, from);
            let newline = if selection.newline {
                p.text_width(&text_style, " ") as i32
            } else {
                0
            };
            let x1 = x_at(p, to) + newline;

            p.fill_rect(
                Rect::new(x0, 0, (x1 - x0).max(0) as u32, bounds.h),
                theme.selection,
            );

            let piece: String = shown.chars().skip(from).take(to - from).collect();

            if !piece.is_empty() {
                let width = p.text_width(&text_style, &piece) + 2;

                p.text(
                    Rect::new(x0, 0, width, bounds.h),
                    &text_style,
                    theme.selected_text,
                    &piece,
                );
            }
        }

        let mut caret = self.caret;

        if let Some((column, composition)) = &self.composition {
            let column = (*column).min(self.text.len());
            let x0 = x_at(p, columns(column));
            let x1 = x_at(p, columns(column + composition.text.len()));

            p.fill_rect(
                Rect::new(
                    x0,
                    bounds.h.saturating_sub(3) as i32,
                    (x1 - x0).max(0) as u32,
                    COMPOSITION_UNDERLINE,
                ),
                foreground,
            );
            caret = caret.map(|_| column + composition.before_cursor().len());
        }

        if let Some(byte) = caret {
            let x = x_at(p, columns(byte)) - 1;

            p.fill_rect(
                Rect::new(x, 1, CARET_WIDTH, bounds.h.saturating_sub(2)),
                style.foreground.unwrap_or(theme.caret),
            );
        }
    }
}

/// The find bar's background: the panel, its border, and the match count.
#[derive(Debug)]
struct FindPanel {
    core: WidgetCore,
    /// The count shown: `"1 of 4"`.
    label: String,
    /// The colors of the panel and its count.
    theme: EditorTheme,
}

impl FindPanel {
    /// Creates an empty panel.
    ///
    /// # Returns
    ///
    /// The panel; the editor places it.
    fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(FIND_WIDTH, FIND_HEIGHT));

        // It takes the clicks that land on it, so they do not reach the text behind it.
        core.set_event_mask(EventMask::POINTER_BUTTONS);
        Self {
            core,
            label: String::new(),
            theme: themes::LIGHT,
        }
    }

    /// Draws the panel in another theme's colors, repainting if they changed.
    ///
    /// # Arguments
    ///
    /// * `theme` - The colors.
    fn set_theme(&mut self, theme: EditorTheme) {
        if self.theme != theme {
            self.theme = theme;
            self.set_invalidated(true);
        }
    }

    /// Shows another count, repainting if it changed.
    ///
    /// # Arguments
    ///
    /// * `label` - The count's text.
    fn set_label(&mut self, label: &str) {
        if self.label != label {
            self.label = label.to_string();
            self.set_invalidated(true);
        }
    }
}

impl Widget for FindPanel {
    /// Returns the widget core.
    ///
    /// # Returns
    ///
    /// The core.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the widget core for modification.
    ///
    /// # Returns
    ///
    /// The core.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the panel in the theme's gutter color, its black border, and the match count.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the panel.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, self.theme.gutter);
        paint::border(p, self.get_size(), Color::BLACK, 1);

        let style = TextStyle::new(
            Font::default().with_size(FIND_FONT_SIZE),
            self.theme.line_number,
            TextJustify::Left,
        );
        let width = p.text_width(&style, &self.label).max(1) + 2;

        p.text(
            Rect::new(
                FIND_COUNT.0,
                FIND_COUNT.1,
                width,
                FIND_HEIGHT - 2 * FIND_COUNT.1 as u32,
            ),
            &style,
            self.theme.find_count,
            &self.label,
        );
    }
}

/// The work the find bar has waiting for the next arrangement.
#[derive(Debug, Default)]
struct FindWork {
    /// The search field's text changed: read it and search.
    field_changed: bool,
    /// Search again with the stored text and select the first match from the caret.
    search: bool,
    /// The text changed: search again, keeping the selection.
    refresh: bool,
    /// Put the stored search text into the field.
    push_text: bool,
    /// Give the field the keyboard focus.
    focus_field: bool,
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
    /// The find bar's panel, which draws the match count.
    pub find_panel: WidgetId,
    /// The find bar's search field: a `TextField`.
    pub find_field: WidgetId,
    /// The find bar's previous-match button: a `GlyphButton`.
    pub find_previous: WidgetId,
    /// The find bar's next-match button: a `GlyphButton`.
    pub find_next: WidgetId,
    /// The find bar's close button: a `GlyphButton`.
    pub find_close: WidgetId,
    /// The completion list: an [`AssistPopup`], hidden while closed.
    pub completion: WidgetId,
    /// The information popup (hover text and signatures): an [`AssistPopup`], hidden while
    /// closed.
    pub info: WidgetId,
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
    /// The width of one character, as the line widgets last measured it; `0` before any paint.
    advance: Rc<Cell<f32>>,
    /// Whether a drag with the left button is selecting text.
    dragging: bool,
    /// The input method's composition, drawn at the caret until it is committed.
    composition: Option<Composition>,
    /// The editor's own key bindings; `None` uses the application's.
    key_bindings: Option<KeyBindings>,
    /// The syntax highlighter, fed every edit; plain text until a language is set.
    highlighter: Highlighter,
    /// Every color the editor draws with, the highlight kinds' too.
    theme: EditorTheme,
    /// The edits and selection changes made through the API, reported at the next arrangement.
    pending: Vec<Pending>,
    /// A range to scroll into view at the next arrangement, after the caret.
    reveal_target: Option<Range<usize>>,
    /// Ask for the keyboard focus at the next arrangement.
    focus_requested: bool,
    /// The find bar's search, its options, and its matches.
    find: FindState,
    /// Whether the find bar is open.
    find_open: bool,
    /// What the find bar has to do at the next arrangement.
    find_work: FindWork,
    /// The brackets boxed: the one next to the caret and its partner, as byte offsets.
    brackets: Option<(usize, usize)>,
    /// Whether the boxed brackets must be found again at the next arrangement: the text, the
    /// caret, or the language changed.
    brackets_stale: bool,
    /// The open completion list; `None` while it is closed.
    completion: Option<CompletionList>,
    /// The open information popup (hover text or a signature); `None` while it is closed.
    info: Option<Info>,
    /// The offset under the resting pointer, how long it has rested, and whether a
    /// [`HoverRequested`] was posted for it; `None` while the pointer is not over the text.
    hover: Option<(usize, Duration, bool)>,
}

/// A change made through the API, reported with engine events at the next arrangement.
#[derive(Debug, Clone)]
enum Pending {
    /// An edit: `TextChanged` and an [`EditorTextChanged`].
    Text(AppliedEdit),
    /// A selection change: `SelectionChanged` and an [`EditorSelectionChanged`].
    Selection,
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
                | EventMask::POINTER_MOTION
                | EventMask::SCROLL
                | EventMask::KEYBOARD
                | EventMask::TEXT
                | EventMask::FOCUS
                | EventMask::TIMER,
        );

        let highlighter = Highlighter::new(state.document());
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
            advance: Rc::new(Cell::new(0.0)),
            dragging: false,
            composition: None,
            key_bindings: None,
            highlighter,
            theme: themes::LIGHT,
            pending: Vec::new(),
            reveal_target: None,
            focus_requested: false,
            find: FindState::new(),
            find_open: false,
            find_work: FindWork::default(),
            brackets: None,
            brackets_stale: true,
            completion: None,
            info: None,
            hover: None,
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

    /// Gives the editor key bindings of its own, in place of the application's
    /// (`Engine::set_key_bindings`).
    ///
    /// # Arguments
    ///
    /// * `bindings` - The bindings; see the [`input`](crate::input) module for the keys a code
    ///   editor adds to them.
    ///
    /// # Returns
    ///
    /// The editor, for chaining.
    #[must_use]
    pub fn key_bindings(mut self, bindings: KeyBindings) -> Self {
        self.key_bindings = Some(bindings);
        self
    }

    /// Returns the input method's composition (pre-edit) text, shown at the caret until it is
    /// committed.
    ///
    /// # Returns
    ///
    /// The composition, or `None` while the input method is not composing.
    pub fn composition(&self) -> Option<&Composition> {
        self.composition.as_ref()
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

    /// Replaces the whole text, puts the caret at its start, and scrolls to the top.  Guarded
    /// ranges, decorations, and the undo history are cleared, and the popups closed.
    ///
    /// # Arguments
    ///
    /// * `text` - The new text.
    pub fn set_text(&mut self, text: &str) {
        let page = self.state.page_lines();

        self.state = EditorState::from_text(text);
        self.state.set_page_lines(page);
        self.highlighter.reset(self.state.document());
        self.find_work.refresh = self.find_open;
        self.brackets_stale = true;
        self.widest = widest_line(text, self.tab_width);
        self.top = 0;
        self.scroll_x = 0;
        self.completion = None;
        self.info = None;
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

        self.follow_edits(edit.iter());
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

        self.follow_edits(std::iter::once(&edit));
        self.after_change();
        Ok(edit)
    }

    /// Undoes the latest step (a word of typing, a deletion, a paste, or a group) and restores
    /// the selection as it was.  Nothing is emitted.
    ///
    /// # Returns
    ///
    /// The edits made, latest first; empty when there is nothing to undo.
    pub fn undo(&mut self) -> Vec<AppliedEdit> {
        let edits = self.state.undo();

        self.follow_edits(edits.iter());
        self.after_change();
        edits
    }

    /// Redoes the step last undone and restores the selection as it was after it.  Nothing is
    /// emitted.
    ///
    /// # Returns
    ///
    /// The edits made, earliest first; empty when there is nothing to redo.
    pub fn redo(&mut self) -> Vec<AppliedEdit> {
        let edits = self.state.redo();

        self.follow_edits(edits.iter());
        self.after_change();
        edits
    }

    /// Runs `edits` as one undo step, so one undo reverts all of them: the code Chassis
    /// generates along with the designer change that caused it.  Nothing is emitted.
    ///
    /// # Arguments
    ///
    /// * `edits` - Makes the edits, with the editor it is given.
    ///
    /// # Returns
    ///
    /// What `edits` returns.
    pub fn grouped<R>(&mut self, edits: impl FnOnce(&mut Self) -> R) -> R {
        self.state.begin_group();
        let result = edits(self);
        self.state.end_group();
        result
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

    /// Sets the language the text is highlighted as, re-parsing it from scratch; `None` shows
    /// plain text. Rust is built in as [`RUST`](crate::RUST); register others with
    /// [`register_language`](crate::register_language). Nothing is emitted.
    ///
    /// # Arguments
    ///
    /// * `name` - A registered language's name, or `None` for plain text.
    ///
    /// # Returns
    ///
    /// Nothing, or why the language cannot be used; the language is then unchanged.
    ///
    /// # Errors
    ///
    /// [`HighlightError::UnknownLanguage`] when nothing is registered under `name`.
    pub fn set_language(&mut self, name: Option<&str>) -> Result<(), HighlightError> {
        self.highlighter.set_language(name)?;
        self.brackets_stale = true;
        self.request_arrange_parts();
        Ok(())
    }

    /// Sets the language the text is highlighted as, for chaining. An unknown name is logged
    /// and leaves the text plain; use [`CodeEditor::set_language`] to see the error.
    ///
    /// # Arguments
    ///
    /// * `name` - A registered language's name, such as [`RUST`](crate::RUST).
    ///
    /// # Returns
    ///
    /// The editor, for chaining.
    #[must_use]
    pub fn language(mut self, name: &str) -> Self {
        if let Err(error) = self.set_language(Some(name)) {
            log::warn!("[CodeEditor::language] {error}");
        }
        self
    }

    /// Returns the language the text is highlighted as.
    ///
    /// # Returns
    ///
    /// The language's name, or `None` for plain text.
    pub fn get_language(&self) -> Option<&str> {
        self.highlighter.language()
    }

    /// Returns the highlighter, to read how often it parsed.
    ///
    /// # Returns
    ///
    /// The highlighter.
    pub fn highlighter(&self) -> &Highlighter {
        &self.highlighter
    }

    /// Sets the colors of the highlight kinds; the visible lines are repainted. Nothing is
    /// emitted.
    ///
    /// # Arguments
    ///
    /// * `theme` - The colors.
    pub fn set_highlight_theme(&mut self, theme: HighlightTheme) {
        self.theme.syntax = theme;
        self.request_arrange_parts();
    }

    /// Sets the colors of the highlight kinds, for chaining.
    ///
    /// # Arguments
    ///
    /// * `theme` - The colors.
    ///
    /// # Returns
    ///
    /// The editor, for chaining.
    #[must_use]
    pub fn highlight_theme(mut self, theme: HighlightTheme) -> Self {
        self.set_highlight_theme(theme);
        self
    }

    /// Returns the colors of the highlight kinds.
    ///
    /// # Returns
    ///
    /// The theme; [`HighlightTheme::STANDARD`] unless it was changed.
    pub fn get_highlight_theme(&self) -> HighlightTheme {
        self.theme.syntax
    }

    /// Draws the editor in another theme's colors: the text, the gutter, the current line, the
    /// selection, the caret, find matches, matched brackets, and the syntax colors. The visible
    /// lines, the gutter, and the find bar repaint; the text, the selection, and the scroll
    /// position stay as they are. Nothing is emitted.
    ///
    /// The scroll bars, the find bar's field and buttons, the completion list, and hover text
    /// keep Pushrod's look.
    ///
    /// # Arguments
    ///
    /// * `theme` - The colors, such as one of the [built-in themes](crate::themes).
    pub fn set_editor_theme(&mut self, theme: EditorTheme) {
        if self.theme != theme {
            self.theme = theme;
            self.set_invalidated(true);
            self.request_arrange_parts();
        }
    }

    /// Draws the editor in a theme's colors, for chaining; see
    /// [`set_editor_theme`](Self::set_editor_theme).
    ///
    /// # Arguments
    ///
    /// * `theme` - The colors.
    ///
    /// # Returns
    ///
    /// The editor, for chaining.
    #[must_use]
    pub fn editor_theme(mut self, theme: EditorTheme) -> Self {
        self.set_editor_theme(theme);
        self
    }

    /// Returns the colors the editor draws with.
    ///
    /// # Returns
    ///
    /// The theme; [`themes::LIGHT`] unless it was changed. Its syntax colors are the
    /// [highlight theme](Self::get_highlight_theme).
    pub fn get_editor_theme(&self) -> EditorTheme {
        self.theme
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

            // Tab and Return indent by a tab's width unless the document indents with tabs.
            if let IndentUnit::Spaces(_) = self.state.indent_unit() {
                self.state.set_indent_unit(IndentUnit::Spaces(columns));
            }

            self.widest = widest_line(&self.state.document().text(), columns);
            self.request_arrange_parts();
        }
    }

    /// Returns what one level of indentation is in the document.
    ///
    /// # Returns
    ///
    /// The indent unit: the tab width in spaces until [`CodeEditor::set_indent_unit`] is called.
    pub fn get_indent_unit(&self) -> IndentUnit {
        self.state.indent_unit()
    }

    /// Sets what one level of indentation is in the document, as spaces or a tab: what Tab
    /// inserts and what Return adds after an opening bracket. Text already in the document is
    /// not changed. [`CodeEditor::set_tab_width`] sets spaces of its own width again.
    ///
    /// # Arguments
    ///
    /// * `unit` - The indent unit.
    pub fn set_indent_unit(&mut self, unit: IndentUnit) {
        self.state.set_indent_unit(unit);
    }

    /// Sets the indent unit, for chaining; call it after [`CodeEditor::tab_width`].
    ///
    /// # Arguments
    ///
    /// * `unit` - The indent unit.
    ///
    /// # Returns
    ///
    /// The editor, for chaining.
    #[must_use]
    pub fn indent_unit(mut self, unit: IndentUnit) -> Self {
        self.set_indent_unit(unit);
        self
    }

    /// Returns the brackets boxed: the one next to the caret and its partner.
    ///
    /// # Returns
    ///
    /// Their byte offsets, the bracket next to the caret first; `None` when the caret is not
    /// next to a bracket with a partner. Brackets in strings and comments never count when a
    /// language is set.
    pub fn matching_brackets(&mut self) -> Option<(usize, usize)> {
        self.refresh_brackets();
        self.brackets
    }

    /// Finds the boxed brackets again when the text, the caret, or the language changed.
    fn refresh_brackets(&mut self) {
        if !std::mem::take(&mut self.brackets_stale) {
            return;
        }

        let selection = self.state.selection();
        let highlighter = &mut self.highlighter;

        self.brackets = if selection.is_empty() {
            indent::match_bracket(self.state.document(), selection.caret(), &mut |offset| {
                highlighter.is_code(offset)
            })
        } else {
            None
        };
    }

    /// Returns the boxed brackets on a line.
    ///
    /// # Arguments
    ///
    /// * `line` - The line, from zero.
    ///
    /// # Returns
    ///
    /// The byte columns of the line's text.
    fn line_brackets(&self, line: usize) -> Vec<Range<usize>> {
        let document = self.state.document();
        let start = document.line_start(line);
        let end = document.line_end(line);

        self.brackets
            .into_iter()
            .flat_map(|(a, b)| [a, b])
            .filter(|offset| (start..end).contains(offset))
            .map(|offset| offset - start..offset - start + 1)
            .collect()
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

    /// Hands the edits just made to the highlighter, in the order they were made, so it
    /// re-parses only what they touched. Should one not apply (it always does: the
    /// highlighter's text is the document's), the highlighter starts over from the document.
    ///
    /// # Arguments
    ///
    /// * `edits` - The edits, in the order they were applied.
    fn follow_edits<'a>(&mut self, edits: impl Iterator<Item = &'a AppliedEdit>) {
        self.find_work.refresh |= self.find_open;
        self.brackets_stale = true;

        for edit in edits {
            if self.highlighter.edit(&edit.transaction).is_err() {
                self.highlighter.reset(self.state.document());
                return;
            }
        }
    }

    /// Restarts the caret's blink and schedules the parts to follow a change to the text or
    /// the selection, scrolling the caret into view.
    fn after_change(&mut self) {
        self.brackets_stale = true;
        self.caret_on = true;
        self.blink = Duration::ZERO;
        self.reveal = true;
        self.request_arrange_parts();
    }

    /// Scrolls so the caret is within the visible lines and, as far as the estimated character
    /// width tells, within the text area's width.
    fn reveal_caret(&mut self) {
        let caret = self.state.selection().caret();

        self.reveal_lines(caret..caret);
        self.reveal_column(caret);
    }

    /// Scrolls the fewest lines that bring a range's lines into view; when they do not all
    /// fit, its first line goes to the top.
    ///
    /// # Arguments
    ///
    /// * `range` - The byte range; it is clamped into the document.
    fn reveal_lines(&mut self, range: Range<usize>) {
        let document = self.state.document();
        let len = document.len();
        let first = document.line_of(range.start.min(len));
        let last = document.line_of(range.end.min(len)).max(first);
        let visible = self.visible_lines();

        if last - first >= visible || first < self.top {
            self.top = first;
        } else if last >= self.top + visible {
            self.top = last + 1 - visible;
        }

        self.top = self.top.min(self.max_top());
    }

    /// Scrolls sideways so an offset is within the text area's width, as far as the estimated
    /// character width tells.
    ///
    /// # Arguments
    ///
    /// * `offset` - The byte offset; it is clamped into the document.
    fn reveal_column(&mut self, offset: usize) {
        let document = self.state.document();
        let offset = offset.min(document.len());
        let line = document.line_of(offset);
        let prefix = document
            .slice(document.line_start(line)..offset)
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

/// The API for tools such as the Chassis designer: edits that report themselves, finding
/// functions, navigation, guarded ranges, and decorations.  See the [`api`](crate::api) module.
impl CodeEditor {
    /// Applies an edit made through the API: the highlighter and the view follow it, and it is
    /// reported with `TextChanged` and an [`EditorTextChanged`] at the next arrangement.
    ///
    /// # Arguments
    ///
    /// * `edit` - The edit just applied to the state.
    fn api_edit(&mut self, edit: &AppliedEdit) {
        self.follow_edits(std::iter::once(edit));
        self.after_change();
        self.pending.push(Pending::Text(edit.clone()));
    }

    /// Reports the edits and selection changes made through the API since the last
    /// arrangement.
    ///
    /// # Arguments
    ///
    /// * `ctx` - Queues the events.
    fn flush_pending(&mut self, ctx: &mut EventCtx) {
        let id = self.get_id();

        for pending in std::mem::take(&mut self.pending) {
            match pending {
                Pending::Text(edit) => {
                    ctx.emit(Event::TextChanged { id });

                    if let Some(change) = EditorTextChanged::new(id, &edit) {
                        ctx.post(EventTarget::ApplicationOnly, change);
                    }
                }
                Pending::Selection => {
                    ctx.emit(Event::SelectionChanged { id });
                    ctx.post(
                        EventTarget::ApplicationOnly,
                        EditorSelectionChanged::new(id, self.state.selection()),
                    );
                }
            }
        }
    }

    /// Inserts text at an offset, as one undo step; see [`EditorState::insert_text`].  Guarded
    /// ranges do not refuse it.  `TextChanged` and an [`EditorTextChanged`] are emitted before
    /// the next frame.
    ///
    /// # Arguments
    ///
    /// * `offset` - The byte offset to insert at.
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// The edit made.
    ///
    /// # Errors
    ///
    /// An [`EditError`] for an offset past the end or inside a character; nothing changes.
    pub fn insert_text(&mut self, offset: usize, text: &str) -> Result<AppliedEdit, EditError> {
        let edit = self.state.insert_text(offset, text)?;

        self.api_edit(&edit);
        Ok(edit)
    }

    /// Replaces the text in a range, as one undo step, such as renaming a handler; see
    /// [`EditorState::replace_range`].  Guarded ranges do not refuse it.  `TextChanged` and an
    /// [`EditorTextChanged`] are emitted before the next frame.
    ///
    /// # Arguments
    ///
    /// * `range` - The byte range to replace.
    /// * `text` - The new text.
    ///
    /// # Returns
    ///
    /// The edit made.
    ///
    /// # Errors
    ///
    /// An [`EditError`] for a range that is not valid; nothing changes.
    pub fn replace_range(
        &mut self,
        range: Range<usize>,
        text: &str,
    ) -> Result<AppliedEdit, EditError> {
        let edit = self.state.replace_range(range, text)?;

        self.api_edit(&edit);
        Ok(edit)
    }

    /// Inserts a function at an anchor, as one undo step, on lines of its own with a blank line
    /// around it; see [`EditorState::insert_function`].  `TextChanged` and an
    /// [`EditorTextChanged`] are emitted before the next frame.
    ///
    /// # Arguments
    ///
    /// * `after` - Where to put it.
    /// * `text` - The function's text.
    ///
    /// # Returns
    ///
    /// The byte range of the function's text after the edit.
    ///
    /// # Errors
    ///
    /// [`EditError::NoSuchFunction`] when the anchor names a function the text does not have;
    /// nothing changes.
    pub fn insert_function(
        &mut self,
        after: Anchor,
        text: &str,
    ) -> Result<Range<usize>, EditError> {
        let offset = match &after {
            Anchor::AfterFunction(name) => {
                let range = self
                    .find_function(name)
                    .ok_or_else(|| EditError::NoSuchFunction { name: name.clone() })?;
                let document = self.state.document();

                document.line_end(document.line_of(range.end))
            }
            anchor => self.state.anchor_offset(anchor)?,
        };
        let (range, edit) = self.state.insert_function_at(offset, text)?;

        self.widest = self.widest.max(widest_line(text, self.tab_width));
        self.api_edit(&edit);
        Ok(range)
    }

    /// Finds a function by name in the parse tree: the highlighter's, when a language is set
    /// (so nothing is parsed again), and otherwise the text parsed as Rust.
    ///
    /// # Arguments
    ///
    /// * `name` - The function's name, such as `on_save_clicked`.
    ///
    /// # Returns
    ///
    /// The function's byte range, or `None` when there is none.
    pub fn find_function(&mut self, name: &str) -> Option<Range<usize>> {
        if self.highlighter.language().is_some() {
            self.highlighter.find_function(name)
        } else {
            self.state.find_function(name)
        }
    }

    /// Scrolls the fewest lines that bring a range into view (its first line to the top when
    /// it does not fit), at the next arrangement and after the caret is revealed, so it wins
    /// over a caret placed outside it.  `ViewportChanged` is emitted if the editor scrolls.
    ///
    /// # Arguments
    ///
    /// * `range` - The byte range; it is clamped into the document.
    pub fn reveal_range(&mut self, range: Range<usize>) {
        self.reveal_target = Some(range);
        self.request_arrange_parts();
    }

    /// Selects a range and scrolls the caret (its end) into view.  `SelectionChanged` and an
    /// [`EditorSelectionChanged`] are emitted before the next frame.
    ///
    /// # Arguments
    ///
    /// * `range` - The byte range; it is clamped into the document.
    pub fn select_range(&mut self, range: Range<usize>) {
        self.state.select_range(range);
        self.after_change();
        self.pending.push(Pending::Selection);
    }

    /// Puts the caret at an offset and scrolls it into view.  `SelectionChanged` and an
    /// [`EditorSelectionChanged`] are emitted before the next frame.
    ///
    /// # Arguments
    ///
    /// * `offset` - The byte offset; it is clamped into the document.
    pub fn set_caret(&mut self, offset: usize) {
        self.state.set_caret(offset);
        self.after_change();
        self.pending.push(Pending::Selection);
    }

    /// Asks for the keyboard focus, as a designer does after a double-click opens a handler.
    /// The engine moves the focus at the next arrangement and sends `FocusGained`.
    pub fn focus(&mut self) {
        self.focus_requested = true;
        self.request_arrange_parts();
    }

    /// Makes a range read-only, drawn on a light gray band; see
    /// [`EditorState::add_guarded_range`].  The user's edits inside it are refused and post a
    /// [`GuardedEditBlocked`].
    ///
    /// # Arguments
    ///
    /// * `range` - The byte range; it is clamped into the document.
    ///
    /// # Returns
    ///
    /// The guard's ID.
    pub fn add_guarded_range(&mut self, range: Range<usize>) -> GuardId {
        let id = self.state.add_guarded_range(range);

        self.request_arrange_parts();
        id
    }

    /// Makes whole lines read-only, so nothing can be typed on them, at their edges either; see
    /// [`EditorState::add_guarded_lines`].  Refused edits post a [`GuardedEditBlocked`].
    ///
    /// # Arguments
    ///
    /// * `range` - The byte range; it is clamped into the document.
    ///
    /// # Returns
    ///
    /// The guard's ID.
    pub fn add_guarded_lines(&mut self, range: Range<usize>) -> GuardId {
        let id = self.state.add_guarded_lines(range);

        self.request_arrange_parts();
        id
    }

    /// Removes a guarded range.
    ///
    /// # Arguments
    ///
    /// * `id` - The guard.
    ///
    /// # Returns
    ///
    /// `true` if it was there.
    pub fn remove_guarded_range(&mut self, id: GuardId) -> bool {
        self.request_arrange_parts();
        self.state.remove_guarded_range(id)
    }

    /// Returns the guarded ranges.
    ///
    /// # Returns
    ///
    /// Each guard and its byte range in the current text.
    pub fn guarded_ranges(&self) -> &[(GuardId, Range<usize>)] {
        self.state.guarded_ranges()
    }

    /// Adds a decoration: a pale band behind a range's text, or a marker in the gutter beside
    /// the line it starts on; see [`EditorState::add_decoration`].
    ///
    /// # Arguments
    ///
    /// * `range` - The byte range; it is clamped into the document.
    /// * `kind` - How it is shown.
    ///
    /// # Returns
    ///
    /// The decoration's ID.
    pub fn add_decoration(&mut self, range: Range<usize>, kind: DecorationKind) -> DecorationId {
        let id = self.state.add_decoration(range, kind);

        self.request_arrange_parts();
        id
    }

    /// Removes a decoration.
    ///
    /// # Arguments
    ///
    /// * `id` - The decoration.
    ///
    /// # Returns
    ///
    /// `true` if it was there.
    pub fn remove_decoration(&mut self, id: DecorationId) -> bool {
        self.request_arrange_parts();
        self.state.remove_decoration(id)
    }

    /// Removes every decoration.
    pub fn clear_decorations(&mut self) {
        self.state.clear_decorations();
        self.request_arrange_parts();
    }

    /// Returns the decorations.
    ///
    /// # Returns
    ///
    /// The decorations, with their ranges in the current text.
    pub fn decorations(&self) -> &[Decoration] {
        self.state.decorations()
    }

    /// Returns the guarded parts of a line, as its widget draws them.
    ///
    /// # Arguments
    ///
    /// * `line` - The line, from zero.
    ///
    /// # Returns
    ///
    /// The guarded byte columns of the line's text, each with whether the guard covers the
    /// whole line (the band then fills the line's width).
    fn line_guards(&self, line: usize) -> Vec<(Range<usize>, bool)> {
        let document = self.state.document();
        let start = document.line_start(line);
        let end = document.line_end(line);

        self.state
            .guarded_ranges()
            .iter()
            .filter_map(|(_, guard)| {
                let full = guard.start <= start && guard.end >= end && guard.end > start;
                let columns = guard.start.max(start) - start..guard.end.min(end).max(start) - start;

                (full || columns.start < columns.end).then_some((columns, full))
            })
            .collect()
    }

    /// Returns the highlighted parts of a line.
    ///
    /// # Arguments
    ///
    /// * `line` - The line, from zero.
    ///
    /// # Returns
    ///
    /// The byte columns of the line's text under a highlight decoration.
    fn line_highlights(&self, line: usize) -> Vec<Range<usize>> {
        let document = self.state.document();
        let start = document.line_start(line);
        let end = document.line_end(line);

        self.state
            .decorations()
            .iter()
            .filter(|decoration| decoration.kind == DecorationKind::Highlight)
            .map(|decoration| {
                let range = &decoration.range;

                range.start.max(start) - start..range.end.min(end).max(start) - start
            })
            .filter(|columns| columns.start < columns.end)
            .collect()
    }

    /// Returns the lines with a gutter marker among some lines, each with its marker's color.
    /// A line with several markers shows the most serious: an error's, then a warning's, then
    /// a plain one.
    ///
    /// # Arguments
    ///
    /// * `lines` - The lines, from zero.
    ///
    /// # Returns
    ///
    /// The marked lines, in order, each once, with the color of its marker.
    fn markers(&self, lines: Range<usize>) -> Vec<(usize, Color)> {
        let document = self.state.document();
        let mut marked: Vec<(usize, u8, Color)> = self
            .state
            .decorations()
            .iter()
            .filter_map(|decoration| {
                let (rank, color) = match decoration.kind {
                    DecorationKind::ErrorMarker => (0, ERROR_COLOR),
                    DecorationKind::WarningMarker => (1, WARNING_COLOR),
                    DecorationKind::GutterMarker => (2, self.theme.marker),
                    _ => return None,
                };

                Some((
                    document.line_of(decoration.range.start.min(document.len())),
                    rank,
                    color,
                ))
            })
            .filter(|(line, _, _)| lines.contains(line))
            .collect();

        marked.sort_unstable_by_key(|(line, rank, _)| (*line, *rank));
        marked.dedup_by_key(|(line, _, _)| *line);
        marked
            .into_iter()
            .map(|(line, _, color)| (line, color))
            .collect()
    }

    /// Returns the underlined parts of a line: its errors and warnings.
    ///
    /// # Arguments
    ///
    /// * `line` - The line, from zero.
    ///
    /// # Returns
    ///
    /// The underlined byte columns and the color of each line, warnings first so an error over
    /// one is drawn on top. An empty range, or one that starts at the end of the line, is
    /// returned empty; the line draws it one character wide.
    fn line_underlines(&self, line: usize) -> Vec<(Range<usize>, Color)> {
        let document = self.state.document();
        let start = document.line_start(line);
        let end = document.line_end(line);
        let mut underlines: Vec<(Range<usize>, Color)> = self
            .state
            .decorations()
            .iter()
            .filter_map(|decoration| {
                let color = match decoration.kind {
                    DecorationKind::ErrorUnderline => ERROR_COLOR,
                    DecorationKind::WarningUnderline => WARNING_COLOR,
                    _ => return None,
                };
                let range = &decoration.range;

                // A range that ends where the line starts, and is not empty, is the line before's.
                if range.start > end
                    || range.end < start
                    || (range.end == start && range.start < start)
                {
                    return None;
                }

                Some((
                    range.start.max(start) - start..range.end.min(end).max(start) - start,
                    color,
                ))
            })
            .collect();

        underlines.sort_by_key(|(_, color)| *color == ERROR_COLOR);
        underlines
    }
}

/// Code assistance: the completion list, hover text, and signature help.  See the
/// [`assist`](crate::assist) module.
impl CodeEditor {
    /// Opens the completion list below the word being typed at the caret, for a
    /// [`CompletionRequested`].  The list shows the items that match what is typed between the
    /// start of the word and the caret, and follows the typing.  Nothing opens when the caret
    /// has since left the line of `offset`, no item matches, or `items` is empty; an open list
    /// is replaced.
    ///
    /// # Arguments
    ///
    /// * `offset` - The offset the completions were asked for, from the request.
    /// * `items` - The completions, in the order to show them.
    pub fn show_completions(&mut self, offset: usize, items: Vec<CompletionItem>) {
        let document = self.state.document();
        let caret = self.state.selection().caret();

        self.completion = None;

        if items.is_empty()
            || offset > document.len()
            || document.line_of(offset) != document.line_of(caret)
            || caret < offset
        {
            self.request_arrange_parts();
            return;
        }

        let (line_start, text) = self.caret_line();
        let start = line_start + name_start(&text, caret - line_start);
        let mut list = CompletionList::new(start, items);

        list.filter(&text[start - line_start..caret - line_start]);

        if !list.is_empty() {
            self.completion = Some(list);
        }

        self.request_arrange_parts();
    }

    /// Closes the completion list.
    pub fn close_completions(&mut self) {
        if self.completion.take().is_some() {
            self.request_arrange_parts();
        }
    }

    /// Returns the completions the open list shows: those that match what is typed.
    ///
    /// # Returns
    ///
    /// The items, in order; empty while the list is closed.
    pub fn completions(&self) -> Vec<&CompletionItem> {
        self.completion
            .as_ref()
            .map_or_else(Vec::new, CompletionList::shown)
    }

    /// Returns the completion that Return or Tab would put in place.
    ///
    /// # Returns
    ///
    /// The chosen item; `None` while the list is closed.
    pub fn selected_completion(&self) -> Option<&CompletionItem> {
        self.completion.as_ref()?.selected()
    }

    /// Opens the information popup with some text: hover text for a [`HoverRequested`], or a
    /// signature for a [`SignatureRequested`].  It is drawn above the line of `offset` (below
    /// when there is no room), and replaces any popup open.  Empty text closes it.
    ///
    /// # Arguments
    ///
    /// * `offset` - The offset it was asked for, from the request.
    /// * `text` - What it says; at most [`INFO_LINES`] lines are shown.
    /// * `kind` - What it shows, which decides when it closes.
    pub fn show_info(&mut self, offset: usize, text: &str, kind: InfoKind) {
        let text = text.trim();

        self.info = (!text.is_empty() && offset <= self.state.document().len()).then(|| Info {
            anchor: offset,
            text: text.to_string(),
            kind,
        });
        self.request_arrange_parts();
    }

    /// Closes the information popup.
    pub fn hide_info(&mut self) {
        if self.info.take().is_some() {
            self.request_arrange_parts();
        }
    }

    /// Returns what the information popup says.
    ///
    /// # Returns
    ///
    /// The text and what it shows; `None` while it is closed.
    pub fn info(&self) -> Option<(&str, InfoKind)> {
        self.info
            .as_ref()
            .map(|info| (info.text.as_str(), info.kind))
    }

    /// Returns the caret's line.
    ///
    /// # Returns
    ///
    /// The byte offset of its start and its text.
    fn caret_line(&self) -> (usize, String) {
        let document = self.state.document();
        let line = document.line_of(self.state.selection().caret());

        (document.line_start(line), document.line(line))
    }

    /// Closes both popups.
    fn close_popups(&mut self) {
        self.close_completions();
        self.hide_info();
    }

    /// Keeps the popups in step with the text and the caret: the completion list follows what
    /// is typed and closes when the caret leaves the word, and a signature closes when the
    /// caret leaves the line or moves before where it was asked.
    fn refresh_assist(&mut self) {
        let caret = self.state.selection().caret();
        let selected = !self.state.selection().is_empty();
        let document = self.state.document();
        let caret_line = document.line_of(caret);

        if let Some(list) = &self.completion {
            let start = list.start;
            let (line_start, text) = self.caret_line();
            let keep = !selected
                && start >= line_start
                && start <= caret
                && document.line_of(start.min(document.len())) == caret_line
                && name_start(&text, caret - line_start) + line_start == start;

            if keep {
                let typed = text[start - line_start..caret - line_start].to_string();

                if let Some(list) = self.completion.as_mut() {
                    if list.typed() != typed {
                        list.filter(&typed);
                    }

                    if list.is_empty() {
                        self.completion = None;
                    }
                }
            } else {
                self.completion = None;
            }
        }

        if let Some(info) = &self.info
            && info.kind == InfoKind::Signature
            && (selected
                || caret < info.anchor
                || info.anchor > document.len()
                || document.line_of(info.anchor) != caret_line)
        {
            self.info = None;
        }

        if let Some(info) = &self.info
            && info.anchor > document.len()
        {
            self.info = None;
        }
    }

    /// Handles a key that belongs to code assistance: Ctrl+Space asks for completions; while
    /// the list is open, the arrows, Page Up and Page Down choose, Return and Tab put the choice
    /// in place, and Escape closes it; Escape also closes the information popup.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifier keys held.
    /// * `ctx` - Queues the events.
    ///
    /// # Returns
    ///
    /// `true` if the key was handled.
    fn assist_key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> bool {
        if key == Key::Char(' ') && modifiers.contains(Modifiers::CTRL) {
            self.request_completions(ctx);
            return true;
        }

        let plain = !modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI);

        if let Some(list) = self.completion.as_mut()
            && plain
        {
            let page = crate::style::COMPLETION_ROWS as isize;

            match key {
                Key::Up => list.step(-1),
                Key::Down => list.step(1),
                Key::PageUp => list.step(-page),
                Key::PageDown => list.step(page),
                Key::Return | Key::KpEnter | Key::Tab if !modifiers.contains(Modifiers::SHIFT) => {
                    self.accept_completion(ctx);
                }
                Key::Escape => self.completion = None,
                _ => return false,
            }

            self.request_arrange_parts();
            return true;
        }

        if key == Key::Escape && self.info.is_some() {
            self.hide_info();
            return true;
        }

        false
    }

    /// Posts a [`CompletionRequested`] for the caret.
    ///
    /// # Arguments
    ///
    /// * `ctx` - Queues the event.
    fn request_completions(&mut self, ctx: &mut EventCtx) {
        ctx.post(
            EventTarget::ApplicationOnly,
            CompletionRequested {
                id: self.get_id(),
                offset: self.state.selection().caret(),
            },
        );
    }

    /// Puts the chosen completion in place of the word being typed, as one edit the user made,
    /// and closes the list.  An edit inside a guarded range is refused, as typing there is.
    ///
    /// # Arguments
    ///
    /// * `ctx` - Queues the events.
    fn accept_completion(&mut self, ctx: &mut EventCtx) {
        let Some(list) = self.completion.take() else {
            return;
        };
        let Some(item) = list.selected().cloned() else {
            return;
        };
        let caret = self.state.selection().caret();

        self.state
            .set_selection(Selection::new(list.start.min(caret), caret));
        self.user_command(Command::Insert(item.insert), ctx);
        self.request_arrange_parts();
    }

    /// Chooses and puts in place the completion under a click on the list.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, in the editor's own coordinates.
    /// * `ctx` - Queues the events.
    fn click_completion(&mut self, at: Point, ctx: &mut EventCtx) {
        let (Some(rect), _) = self.popup_rects() else {
            return;
        };
        let row = (at.y - rect.y - 1).max(0) as usize / self.line_height.max(1) as usize;

        if let Some(list) = self.completion.as_mut() {
            list.select(list.first_row() + row);
        }

        self.accept_completion(ctx);
    }

    /// Asks for completions or a signature after the user typed: `.` and `::` ask for
    /// completions, `(` and `,` for a signature, and `)` closes a signature.  Any typing closes
    /// hover text.
    ///
    /// # Arguments
    ///
    /// * `typed` - What was typed.
    /// * `ctx` - Queues the requests.
    fn after_typing(&mut self, typed: &str, ctx: &mut EventCtx) {
        if self
            .info
            .as_ref()
            .is_some_and(|info| info.kind == InfoKind::Hover)
        {
            self.info = None;
        }

        let caret = self.state.selection().caret();
        let (line_start, text) = self.caret_line();
        let before = &text[..caret - line_start];

        match typed.chars().last() {
            Some('.') => self.request_completions(ctx),
            Some(':') if before.ends_with("::") => self.request_completions(ctx),
            Some('(' | ',') => ctx.post(
                EventTarget::ApplicationOnly,
                SignatureRequested {
                    id: self.get_id(),
                    offset: caret,
                },
            ),
            Some(')')
                if self
                    .info
                    .as_ref()
                    .is_some_and(|info| info.kind == InfoKind::Signature) =>
            {
                self.info = None;
            }
            _ => {}
        }

        self.request_arrange_parts();
    }

    /// Follows the pointer over the text, for hover text: it starts resting over a name, and
    /// hover text about another name closes.
    ///
    /// # Arguments
    ///
    /// * `at` - Where the pointer is, in the editor's own coordinates.
    fn pointer_moved(&mut self, at: Point) {
        let geometry = self.geometry();
        let over_text = self.in_text(at) && at.x >= geometry.text_left;
        let offset = over_text.then(|| self.offset_at(at));
        let word = |offset: usize| self.word_at(offset);
        let left_hover = self.info.as_ref().is_some_and(|info| {
            let anchor = word(info.anchor);

            info.kind == InfoKind::Hover
                && offset.is_none_or(|offset| !(anchor.start..=anchor.end).contains(&offset))
        });
        let hover = match offset {
            Some(offset) if !word(offset).is_empty() => {
                let same = self
                    .hover
                    .is_some_and(|(rested, _, _)| word(rested) == word(offset));

                if same {
                    self.hover
                } else {
                    Some((offset, Duration::ZERO, false))
                }
            }
            _ => None,
        };

        self.hover = hover;

        if left_hover {
            self.hide_info();
        }
    }

    /// Finds the name around an offset of the document.
    ///
    /// # Arguments
    ///
    /// * `offset` - A byte offset on a character boundary.
    ///
    /// # Returns
    ///
    /// The byte range of the name, empty when there is none.
    fn word_at(&self, offset: usize) -> Range<usize> {
        let document = self.state.document();
        let offset = offset.min(document.len());
        let line = document.line_of(offset);
        let start = document.line_start(line);
        let range = name_at(&document.line(line), offset - start);

        start + range.start..start + range.end
    }

    /// Counts how long the pointer has rested, and posts a [`HoverRequested`] once it has
    /// rested for [`HOVER_DELAY`] while the editor has the focus.
    ///
    /// # Arguments
    ///
    /// * `elapsed` - The time since the last tick.
    /// * `ctx` - Queues the request.
    fn rest_pointer(&mut self, elapsed: Duration, ctx: &mut EventCtx) {
        let Some((offset, rested, posted)) = self.hover.as_mut() else {
            return;
        };

        if *posted || !self.focused || self.dragging {
            return;
        }

        *rested += elapsed;

        if *rested >= HOVER_DELAY {
            *posted = true;

            let offset = *offset;

            ctx.post(
                EventTarget::ApplicationOnly,
                HoverRequested {
                    id: self.get_id(),
                    offset,
                },
            );
        }
    }

    /// Says whether a part is one of the popups.
    ///
    /// # Arguments
    ///
    /// * `id` - The part.
    ///
    /// # Returns
    ///
    /// `true` for the completion list and the information popup.
    fn is_popup_part(&self, id: WidgetId) -> bool {
        ["popup:completion", "popup:info"]
            .into_iter()
            .any(|name| self.parts.get(name) == Some(id))
    }

    /// Returns where an offset is drawn, if its line is in view.
    ///
    /// # Arguments
    ///
    /// * `offset` - The byte offset.
    ///
    /// # Returns
    ///
    /// The left edge of the character there and the top of its line, in the editor's own
    /// coordinates; `None` when the line is scrolled out of view.
    fn offset_point(&self, offset: usize) -> Option<Point> {
        let document = self.state.document();
        let offset = offset.min(document.len());
        let line = document.line_of(offset);

        if line < self.top || line >= self.top + self.visible_lines() {
            return None;
        }

        let prefix = document
            .slice(document.line_start(line)..offset)
            .unwrap_or_default();
        let columns = display_columns(&prefix, self.tab_width);
        let x = self.geometry().text_left + TEXT_PADDING - self.scroll_x as i32
            + (columns as f32 * self.advance()).round() as i32;
        let y = (INSET + TOP_PADDING + (line - self.top) as u32 * self.line_height) as i32;

        Some(point(x, y))
    }

    /// Works out where the popups go: the completion list below the word being typed and the
    /// information popup above the line it was asked for, each moved to the other side when
    /// there is no room, and kept inside the editor.
    ///
    /// # Returns
    ///
    /// The completion list's rectangle and the information popup's, each `None` while it is
    /// closed or its line is out of view.
    fn popup_rects(&self) -> (Option<Rect>, Option<Rect>) {
        let geometry = self.geometry();
        let frame = self.get_size();
        let right = (geometry.text_left + geometry.text_width as i32).max(1);
        let bottom = geometry.text_bottom as i32;
        let line = self.line_height as i32;
        let fit_x = |x: i32, width: u32| x.min(right - width as i32).max(geometry.text_left);
        let place = |anchor: Point, width: u32, height: u32, below: bool| {
            let under = anchor.y + line;
            let over = anchor.y - height as i32;
            let y = match (below, under + height as i32 <= bottom, over >= 0) {
                (true, true, _) | (false, true, false) => under,
                (true, false, true) | (false, _, true) => over,
                _ => under.min(bottom - height as i32).max(0),
            };

            Rect::new(fit_x(anchor.x, width), y, width, height)
        };
        let completion = self.completion.as_ref().and_then(|list| {
            let anchor = self.offset_point(list.start)?;
            let width = COMPLETION_WIDTH.min(frame.w.saturating_sub(geometry.gutter));
            let height = list.rows() as u32 * self.line_height + 2;

            Some(place(anchor, width, height, true))
        });
        let info = self.info.as_ref().and_then(|info| {
            let anchor = self.offset_point(info.anchor)?;
            let lines: Vec<&str> = info.text.lines().take(INFO_LINES).collect();
            let longest = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
            let width =
                ((longest as f32 * self.advance()).ceil() as u32 + 2 * POPUP_PADDING as u32 + 2)
                    .min(INFO_WIDTH)
                    .min(geometry.text_width.max(1));
            let height = lines.len().max(1) as u32 * self.line_height + 2;

            Some(place(anchor, width, height, false))
        });

        (completion, info)
    }

    /// Fills the popups with what they show, and hides those that are closed or out of view.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `parts` - The editor's parts.
    fn sync_popups(&self, cache: &mut WidgetCache, parts: &CodeEditorParts) {
        let (completion_rect, info_rect) = self.popup_rects();
        let font = self.font.clone();

        if let Some(popup) = cache.get_as_mut::<AssistPopup>(parts.completion) {
            let (rows, selected) = self.completion.as_ref().map_or((Vec::new(), None), |list| {
                let rows = list
                    .shown()
                    .into_iter()
                    .skip(list.first_row())
                    .take(list.rows())
                    .map(|item| (item.label.clone(), item.detail.clone()))
                    .collect();

                (rows, Some(list.selected_index() - list.first_row()))
            });

            popup.bind(rows, selected, font.clone(), self.line_height);
        }

        if let Some(popup) = cache.get_as_mut::<AssistPopup>(parts.info) {
            let rows = self.info.as_ref().map_or_else(Vec::new, |info| {
                info.text
                    .lines()
                    .take(INFO_LINES)
                    .map(|line| (line.to_string(), String::new()))
                    .collect()
            });

            popup.bind(rows, None, font, self.line_height);
        }

        for (id, rect) in [(parts.completion, completion_rect), (parts.info, info_rect)] {
            if let Some(widget) = cache.get_mut(id)
                && widget.is_hidden() != rect.is_none()
            {
                widget.set_hidden(rect.is_none());
            }
        }
    }
}

/// The find bar.  See the [`find`](crate::find) module.
impl CodeEditor {
    /// Opens the find bar in the editor's upper right and gives its search field the keyboard
    /// focus; Ctrl+F does the same.
    ///
    /// A selection of one short line becomes the search text. The matches are outlined, and the
    /// first one from the caret on is selected and scrolled into view. Calling it again moves
    /// the focus into the field.
    pub fn open_find(&mut self) {
        if !self.find_open {
            self.find_open = true;

            let selected = self.state.selected_text();

            if !selected.is_empty()
                && selected.len() <= FIND_PREFILL_LIMIT
                && !selected.contains(['\n', '\r'])
            {
                let from = self.state.selection().range().start;

                self.find.search(self.state.document(), &selected, from);
                self.find_work.push_text = true;
                self.find_work.search = true;
            } else {
                // The field keeps the text it had when the bar was closed.
                self.find_work.field_changed = true;
            }
        }

        self.find_work.focus_field = true;
        self.request_arrange_parts();
    }

    /// Closes the find bar and returns the keyboard focus to the editor, with the current match
    /// still selected; Escape does the same.
    pub fn close_find(&mut self) {
        if self.find_open {
            self.find_open = false;
            self.find.clear();
            self.find_work = FindWork::default();
            self.focus_requested = true;
            self.request_arrange_parts();
        }
    }

    /// Returns whether the find bar is open.
    ///
    /// # Returns
    ///
    /// `true` while it is shown.
    pub fn is_find_open(&self) -> bool {
        self.find_open
    }

    /// Opens the find bar with some search text and searches for it, selecting the first match
    /// from the caret on. `FindChanged` is posted before the next frame.
    ///
    /// ```
    /// use chassis_code_editor::CodeEditor;
    ///
    /// let mut editor = CodeEditor::from_text("name = name_of(Name)");
    ///
    /// editor.set_find_text("name");
    /// assert_eq!(editor.find_match_count(), 3);
    /// assert_eq!(editor.find_matches()[1], 7..11);
    /// ```
    ///
    /// # Arguments
    ///
    /// * `text` - The search text.
    pub fn set_find_text(&mut self, text: &str) {
        let from = self.state.selection().range().start;

        self.find_open = true;
        self.find.search(self.state.document(), text, from);
        self.find_work.push_text = true;
        self.find_work.search = true;
        self.find_work.focus_field = true;
        self.request_arrange_parts();
    }

    /// Returns the search text.
    ///
    /// # Returns
    ///
    /// The text last searched for; empty while the bar has not been used or is closed.
    pub fn find_text(&self) -> &str {
        self.find.query()
    }

    /// Sets the options of the search (match case, whole word) and searches again.
    ///
    /// # Arguments
    ///
    /// * `options` - The options.
    pub fn set_find_options(&mut self, options: FindOptions) {
        self.find.set_options(options);
        self.find_work.search = self.find_open;
        self.request_arrange_parts();
    }

    /// Returns the options of the search.
    ///
    /// # Returns
    ///
    /// The [`FindOptions`].
    pub fn find_options(&self) -> FindOptions {
        self.find.options()
    }

    /// Returns the matches of the search.
    ///
    /// # Returns
    ///
    /// Their byte ranges, in order; empty while the bar is closed.
    pub fn find_matches(&self) -> &[Range<usize>] {
        self.find.matches()
    }

    /// Returns how many matches the search has.
    ///
    /// # Returns
    ///
    /// The count, at most [`MAX_MATCHES`](crate::MAX_MATCHES).
    pub fn find_match_count(&self) -> usize {
        self.find.match_count()
    }

    /// Selects the next match, wrapping from the last to the first, and scrolls it into view.
    /// `SelectionChanged` is emitted before the next frame.
    ///
    /// # Returns
    ///
    /// The match, or `None` when there are none.
    pub fn find_next(&mut self) -> Option<Range<usize>> {
        self.step_find(true)
    }

    /// Selects the previous match, wrapping from the first to the last, and scrolls it into
    /// view. `SelectionChanged` is emitted before the next frame.
    ///
    /// # Returns
    ///
    /// The match, or `None` when there are none.
    pub fn find_previous(&mut self) -> Option<Range<usize>> {
        self.step_find(false)
    }

    /// Steps to another match and selects it.
    ///
    /// # Arguments
    ///
    /// * `forward` - `true` for the next match, `false` for the previous.
    ///
    /// # Returns
    ///
    /// The match, or `None` when there are none.
    fn step_find(&mut self, forward: bool) -> Option<Range<usize>> {
        let found = self.stepped(forward)?;

        self.select_range(found.clone());
        Some(found)
    }

    /// Moves the current match, first searching again if the text changed since.
    ///
    /// # Arguments
    ///
    /// * `forward` - `true` for the next match, `false` for the previous.
    ///
    /// # Returns
    ///
    /// The match, or `None` when there are none.
    fn stepped(&mut self, forward: bool) -> Option<Range<usize>> {
        if std::mem::take(&mut self.find_work.refresh) {
            let from = self.state.selection().range().start;

            self.find.refresh(self.state.document(), from);
            self.find.select_match(&self.state.selection().range());
        }

        if forward {
            self.find.select_next()
        } else {
            self.find.select_previous()
        }
    }

    /// Does what a find key or button asks.
    ///
    /// # Arguments
    ///
    /// * `action` - What was asked.
    /// * `ctx` - Queues the events.
    fn run_find(&mut self, action: FindKey, ctx: &mut EventCtx) {
        match action {
            FindKey::Open => self.open_find(),
            FindKey::Close => self.close_find(),
            FindKey::Next | FindKey::Previous if self.find_open => {
                if let Some(found) = self.stepped(action == FindKey::Next) {
                    self.user_select(Selection::new(found.start, found.end), ctx);
                }
            }
            FindKey::ToggleMatchCase | FindKey::ToggleWholeWord => {
                let mut options = self.find.options();

                if action == FindKey::ToggleMatchCase {
                    options.match_case = !options.match_case;
                } else {
                    options.whole_word = !options.whole_word;
                }

                self.set_find_options(options);
            }
            _ => {}
        }
    }

    /// Returns whether a widget is one of the find bar's parts.
    ///
    /// # Arguments
    ///
    /// * `id` - The widget.
    ///
    /// # Returns
    ///
    /// `true` for the panel, the field, and the buttons.
    fn is_find_part(&self, id: WidgetId) -> bool {
        self.parts
            .name_of(id)
            .is_some_and(|name| name.starts_with("find:"))
    }

    /// Shows or hides the find bar's parts and does the work waiting for it: reads the search
    /// field, searches, selects the first match, updates the count, and posts `FindChanged`.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `parts` - The editor's parts.
    /// * `ctx` - Queues the events.
    fn sync_find(&mut self, cache: &mut WidgetCache, parts: &CodeEditorParts, ctx: &mut EventCtx) {
        let hide = !self.find_open;

        for id in [
            parts.find_panel,
            parts.find_field,
            parts.find_previous,
            parts.find_next,
            parts.find_close,
        ] {
            if let Some(widget) = cache.get_mut(id)
                && widget.is_hidden() != hide
            {
                widget.set_hidden(hide);
            }
        }

        if hide {
            return;
        }

        let work = std::mem::take(&mut self.find_work);

        if work.push_text
            && let Some(field) = cache.get_as_mut::<TextField>(parts.find_field)
        {
            field.set_text(self.find.query());
        }

        let query = if work.field_changed {
            cache
                .get_as::<TextField>(parts.find_field)
                .map(TextField::text)
        } else if work.search {
            Some(self.find.query().to_string())
        } else {
            None
        };
        let from = self.state.selection().range().start;
        let before = self.find.match_count();
        let mut report = false;

        if let Some(query) = query {
            self.find.search(self.state.document(), &query, from);
            report = true;

            if let Some(found) = self.find.current_match() {
                self.user_select(Selection::new(found.start, found.end), ctx);
            }
        } else if work.refresh {
            self.find.refresh(self.state.document(), from);
            self.find.select_match(&self.state.selection().range());
            report = self.find.match_count() != before;
        }

        if report {
            ctx.post(
                EventTarget::ApplicationOnly,
                FindChanged {
                    id: self.get_id(),
                    matches: self.find.match_count(),
                },
            );
        }

        if let Some(panel) = cache.get_as_mut::<FindPanel>(parts.find_panel) {
            panel.set_label(&self.find.label());
            panel.set_theme(self.theme);
        }

        if work.focus_field {
            ctx.request_focus(parts.find_field);
        }
    }

    /// Returns the matches of the search on a line, outlined as they are drawn; the current
    /// match is the selection and is not outlined.
    ///
    /// # Arguments
    ///
    /// * `line` - The line, from zero.
    ///
    /// # Returns
    ///
    /// The byte columns of the line's text.
    fn line_matches(&self, line: usize) -> Vec<Range<usize>> {
        if !self.find_open {
            return Vec::new();
        }

        let document = self.state.document();
        let start = document.line_start(line);
        let end = document.line_end(line);
        let selected = self.state.selection().range();
        let matches = self.find.matches();
        let first = matches.partition_point(|found| found.end <= start);

        matches[first..]
            .iter()
            .take_while(|found| found.start < end)
            .filter(|found| **found != selected)
            .map(|found| found.start.max(start) - start..found.end.min(end) - start)
            .collect()
    }
}

/// Input: keys, the mouse, the clipboard, and the input method.  See the [`input`](crate::input)
/// module.
impl CodeEditor {
    /// Returns the width of one character: as the lines last measured it, or the estimate before
    /// any line is drawn.
    ///
    /// # Returns
    ///
    /// The width in pixels, more than zero.
    fn advance(&self) -> f32 {
        match self.advance.get() {
            width if width > 0.0 => width,
            _ => self.char_width() as f32,
        }
    }

    /// Returns the part of a line inside the selection.
    ///
    /// # Arguments
    ///
    /// * `line` - The line, from zero.
    ///
    /// # Returns
    ///
    /// The selected byte columns and whether the line ending is selected, or `None` when
    /// nothing on the line is selected.
    fn line_selection(&self, line: usize) -> Option<LineSelection> {
        let selected = self.state.selection().range();
        let document = self.state.document();
        let start = document.line_start(line);
        let end = document.line_end(line);

        if selected.is_empty() || selected.start > end || selected.end < start {
            return None;
        }

        let newline = selected.end > end && line + 1 < document.line_count();
        let from = selected.start.max(start) - start;
        let to = selected.end.min(end) - start;

        (from < to || newline).then_some(LineSelection {
            start: from,
            end: to,
            newline,
        })
    }

    /// Says whether a point is over the text or the gutter, not the scroll bars.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, in the editor's own coordinates.
    ///
    /// # Returns
    ///
    /// `true` when a press there places the caret.
    fn in_text(&self, at: Point) -> bool {
        let geometry = self.geometry();
        let right = geometry.text_left + geometry.text_width as i32;

        at.x >= 0 && at.x < right && at.y >= 0 && at.y < geometry.text_bottom as i32
    }

    /// Returns the place in the text under a point, as a click or a drag finds it.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, in the editor's own coordinates; above or below the visible lines
    ///   it is on the line just outside them, so a drag scrolls.
    ///
    /// # Returns
    ///
    /// A byte offset on a grapheme boundary.
    fn offset_at(&self, at: Point) -> usize {
        let geometry = self.geometry();
        let document = self.state.document();
        let row = (at.y - (INSET + TOP_PADDING) as i32).div_euclid(self.line_height.max(1) as i32);
        let last = document.line_count() as i64 - 1;
        let line = (self.top as i64 + i64::from(row)).clamp(0, last) as usize;
        let x = at.x - geometry.text_left - TEXT_PADDING + self.scroll_x as i32;
        let column = (x.max(0) as f32 / self.advance()).round() as usize;

        document.line_start(line) + offset_in_line(&document.line(line), column, self.tab_width)
    }

    /// Runs a command the user gave and reports it: `TextChanged` and an [`EditorTextChanged`]
    /// for an edit, otherwise `SelectionChanged` and an [`EditorSelectionChanged`] if the
    /// selection moved.
    ///
    /// # Arguments
    ///
    /// * `command` - The command.
    /// * `ctx` - Queues the events.
    fn user_command(&mut self, command: Command, ctx: &mut EventCtx) {
        let before = self.state.selection();

        let highlighter = &mut self.highlighter;

        match self
            .state
            .try_execute_in(command, &mut |offset| highlighter.is_code(offset))
        {
            Ok(edit) => {
                self.follow_edits(edit.iter());
                self.after_change();
                self.report(before, edit.as_ref(), ctx);
            }
            Err(EditError::Guarded { guard, range }) => {
                ctx.post(
                    EventTarget::ApplicationOnly,
                    GuardedEditBlocked {
                        id: self.get_id(),
                        guard,
                        range,
                    },
                );
            }
            // A command's transaction comes from the selection, which is always valid.
            Err(_) => {}
        }
    }

    /// Undoes or redoes as the user asked and reports it: `TextChanged` and one
    /// [`EditorTextChanged`] per edit made, or nothing when there is nothing to undo or redo.
    ///
    /// # Arguments
    ///
    /// * `redo` - `true` to redo, `false` to undo.
    /// * `ctx` - Queues the events.
    fn user_history(&mut self, redo: bool, ctx: &mut EventCtx) {
        let edits = if redo { self.redo() } else { self.undo() };
        let id = self.get_id();

        if edits.is_empty() {
            return;
        }
        ctx.emit(Event::TextChanged { id });

        for change in edits
            .iter()
            .filter_map(|edit| EditorTextChanged::new(id, edit))
        {
            ctx.post(EventTarget::ApplicationOnly, change);
        }
    }

    /// Moves the selection as the user asked and reports it.
    ///
    /// # Arguments
    ///
    /// * `selection` - The new selection.
    /// * `ctx` - Queues the events.
    fn user_select(&mut self, selection: Selection, ctx: &mut EventCtx) {
        let before = self.state.selection();

        self.set_selection(selection);
        self.report(before, None, ctx);
    }

    /// Reports what a user action changed.
    ///
    /// # Arguments
    ///
    /// * `before` - The selection before the action.
    /// * `edit` - The edit it made, if any.
    /// * `ctx` - Queues the events.
    fn report(&self, before: Selection, edit: Option<&AppliedEdit>, ctx: &mut EventCtx) {
        let id = self.get_id();
        let after = self.state.selection();

        if let Some(edit) = edit {
            ctx.emit(Event::TextChanged { id });

            if let Some(change) = EditorTextChanged::new(id, edit) {
                ctx.post(EventTarget::ApplicationOnly, change);
            }
        } else if (before.anchor(), before.caret()) != (after.anchor(), after.caret()) {
            ctx.emit(Event::SelectionChanged { id });
            ctx.post(
                EventTarget::ApplicationOnly,
                EditorSelectionChanged::new(id, after),
            );
        }
    }

    /// Handles a key press.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifier keys held.
    /// * `ctx` - The context: the application's key bindings, the clipboard, undo, and events.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the editor's keys and character keys (their text arrives as
    /// `TextEntered`); [`Propagation::Continue`] for the rest, such as Escape and Ctrl+Tab.
    fn on_key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        if self.assist_key(key, modifiers, ctx) {
            return Propagation::Stop;
        }

        // Return in the editor is a new line: only the search field steps with it.
        match find_key(key, modifiers, self.find_open) {
            Some(FindKey::Next | FindKey::Previous)
                if matches!(key, Key::Return | Key::KpEnter) => {}
            Some(find) => {
                self.run_find(find, ctx);
                return Propagation::Stop;
            }
            None => {}
        }

        let unit = self.state.indent_unit();
        let indent = unit.text();
        let outdent = unit.columns(self.tab_width);
        let action = {
            let bindings = self.key_bindings.as_ref().unwrap_or(ctx.key_bindings());

            key_action(key, modifiers, bindings, &indent, outdent)
        };
        let Some(action) = action else {
            return if matches!(key, Key::Char(_)) {
                Propagation::Stop
            } else {
                Propagation::Continue
            };
        };
        let selected = !self.state.selection().is_empty();

        match action {
            EditorAction::Run(command) => self.user_command(command, ctx),
            EditorAction::Page(command, direction) => {
                let page = self.visible_lines() as isize;

                self.top = self
                    .top
                    .saturating_add_signed(direction * page)
                    .min(self.max_top());
                self.user_command(command, ctx);
            }
            EditorAction::Copy if selected => ctx.set_clipboard_text(self.state.selected_text()),
            EditorAction::Cut if selected => {
                ctx.set_clipboard_text(self.state.selected_text());
                ctx.end_undo_step();
                self.user_command(Command::DeleteBackward, ctx);
                ctx.end_undo_step();
            }
            // The engine reads the clipboard only now, and answers with `Event::PasteText`.
            EditorAction::Paste => ctx.request_paste(),
            EditorAction::Undo => self.user_history(false, ctx),
            EditorAction::Redo => self.user_history(true, ctx),
            _ => {}
        }

        Propagation::Stop
    }

    /// Handles a left-button press: one click places the caret (Shift+click extends the
    /// selection) and starts a drag, two select a word, three a line.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, in the editor's own coordinates.
    /// * `count` - The click count.
    /// * `ctx` - The context: the modifiers held, and the events.
    fn on_press(&mut self, at: Point, count: u8, ctx: &mut EventCtx) {
        let offset = self.offset_at(at);

        self.close_popups();

        match count {
            0 | 1 => {
                let anchor = if ctx.modifiers().contains(Modifiers::SHIFT) {
                    self.state.selection().anchor()
                } else {
                    offset
                };

                self.dragging = true;
                self.user_select(Selection::new(anchor, offset), ctx);
            }
            2 => self.user_command(Command::SelectWordAt(offset), ctx),
            _ => self.user_command(Command::SelectLineAt(offset), ctx),
        }
    }

    /// Replaces the whole text with as small an edit as covers the difference, so the selection
    /// and the view stay where they were (the engine's undo sets the `text` property this way).
    /// Nothing is emitted.
    ///
    /// # Arguments
    ///
    /// * `text` - The new text.
    fn replace_all(&mut self, text: &str) {
        let old = self.state.document().text();

        if old == text {
            return;
        }

        let mut prefix = old
            .bytes()
            .zip(text.bytes())
            .take_while(|(a, b)| a == b)
            .count();

        while !old.is_char_boundary(prefix) {
            prefix -= 1;
        }

        let room = old.len().min(text.len()) - prefix;
        let mut suffix = old
            .bytes()
            .rev()
            .zip(text.bytes().rev())
            .take(room)
            .take_while(|(a, b)| a == b)
            .count();

        while !old.is_char_boundary(old.len() - suffix) {
            suffix -= 1;
        }

        let replacement = &text[prefix..text.len() - suffix];

        self.widest = self.widest.max(widest_line(replacement, self.tab_width));
        // The range comes from the document's own text, on character boundaries, so it applies.
        let _ = self.apply(Transaction::new().replace(prefix..old.len() - suffix, replacement));
    }
}

/// Splits a line's text into runs drawn in one color each: the syntax colors where they apply,
/// the foreground color elsewhere.
///
/// # Arguments
///
/// * `text` - The line's text as drawn (with the composition in it).
/// * `colors` - The syntax colors: byte ranges of `text`, in order. A range past the text is
///   cut to it; one off a character boundary is ignored.
/// * `foreground` - The color of plain text.
///
/// # Returns
///
/// Byte ranges covering the whole text, in order, each with its color.
fn color_runs(
    text: &str,
    colors: &[(Range<usize>, Color)],
    foreground: Color,
) -> Vec<(Range<usize>, Color)> {
    let mut runs = Vec::new();
    let mut at = 0;

    for (range, color) in colors {
        let start = range.start.max(at).min(text.len());
        let end = range.end.min(text.len());

        if start >= end || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            continue;
        }

        if at < start {
            runs.push((at..start, foreground));
        }

        runs.push((start..end, *color));
        at = end;
    }

    if at < text.len() {
        runs.push((at..text.len(), foreground));
    }

    runs
}

/// Moves syntax colors past an input method's composition, which is drawn plain at the caret.
///
/// # Arguments
///
/// * `colors` - The syntax colors of the line's own text.
/// * `column` - The byte column the composition goes in at.
/// * `len` - The composition's length in bytes.
///
/// # Returns
///
/// The colors as byte ranges of the text with the composition in it.
fn shift_colors(
    colors: &[(Range<usize>, Color)],
    column: usize,
    len: usize,
) -> Vec<(Range<usize>, Color)> {
    let mut out = Vec::with_capacity(colors.len() + 1);

    for (range, color) in colors {
        if range.end <= column {
            out.push((range.clone(), *color));
        } else if range.start >= column {
            out.push((range.start + len..range.end + len, *color));
        } else {
            out.push((range.start..column, *color));
            out.push((column + len..range.end + len, *color));
        }
    }

    out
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

    /// Draws what the parts do not cover: the theme's background, the gutter's color down the
    /// left edge, and the black frame, one pixel wide, or two while the editor has the focus.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the editor.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let gutter = self.geometry().gutter;

        paint::fill(p, self.style().background.unwrap_or(self.theme.background));
        p.fill_rect(Rect::new(0, 0, INSET + gutter, bounds.h), self.theme.gutter);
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

    /// Returns where the caret is (after the composition text before the input method's
    /// cursor), so the platform's candidate window sits next to it.
    ///
    /// # Returns
    ///
    /// The caret rectangle in the editor's own coordinates, or `None` when the caret's line is
    /// scrolled out of view.
    fn text_input_rect(&self) -> Option<Rect> {
        let line = self.current_line();

        if line < self.top || line >= self.top + self.visible_lines() {
            return None;
        }

        let document = self.state.document();
        let prefix = document
            .slice(document.line_start(line)..self.state.selection().caret())
            .unwrap_or_default();
        let composed = self
            .composition
            .as_ref()
            .map_or(0, |c| c.before_cursor().chars().count());
        let columns = display_columns(&prefix, self.tab_width) + composed;
        let x = self.geometry().text_left + TEXT_PADDING - self.scroll_x as i32
            + (columns as f32 * self.advance()).round() as i32;
        let y = (INSET + TOP_PADDING + (line - self.top) as u32 * self.line_height) as i32;

        Some(Rect::new(x, y, CARET_WIDTH, self.line_height))
    }

    /// Returns the editor's properties: the core ones and `text`, the whole text (which the
    /// engine's undo records).
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("text", self.text()));
        list
    }

    /// Sets a property by name: `text` replaces the text with the smallest edit that covers the
    /// difference (the selection stays put), or a core property.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`](pushrod::error::Error::Property) if there is no such property,
    /// it is read only, or the value is the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> pushrod::error::Result<bool> {
        match name {
            "text" => {
                let text = expect_text(name, value)?.to_string();

                track(self, |w| w.replace_all(&text))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Edits for typed text, keys, the clipboard, and the input method; places the caret and
    /// selects with the mouse; scrolls with the wheel; blinks the caret; and follows the focus.
    /// See the [`input`](crate::input) module.
    ///
    /// # Arguments
    ///
    /// * `event` - The event, sent to the editor or bubbling up from a part.
    /// * `ctx` - The context used to emit events, use the clipboard and undo, ask for animation
    ///   ticks, and read the drawing mode.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what the editor handled.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        // What reaches the editor from the find bar's parts (it bubbles up) is not the editor's
        // own input: only the find keys are handled, so Tab, the arrows, and clicks on the bar
        // never edit the text.
        if let Some(target) = event.widget_id()
            && target != self.get_id()
            && self.is_popup_part(target)
        {
            if let Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } = event
                && self.parts.get("popup:completion") == Some(target)
            {
                let at = point(position.x - ctx.origin().x, position.y - ctx.origin().y);

                self.click_completion(at, ctx);
            }

            return Propagation::Stop;
        }

        if let Some(target) = event.widget_id()
            && target != self.get_id()
            && self.is_find_part(target)
        {
            return match event {
                Event::KeyPressed { key, modifiers, .. } => {
                    match find_key(*key, *modifiers, true) {
                        Some(find) => {
                            self.run_find(find, ctx);
                            Propagation::Stop
                        }
                        None => Propagation::Continue,
                    }
                }
                _ => Propagation::Continue,
            };
        }

        match event {
            Event::TextEntered { text, .. } => {
                self.composition = None;

                if !text.chars().all(char::is_control) {
                    self.user_command(Command::Type(text.clone()), ctx);
                    self.after_typing(text, ctx);
                } else {
                    self.request_arrange_parts();
                }

                Propagation::Stop
            }
            Event::TextComposing { text, cursor, .. } => {
                let composition = Composition::new(text, *cursor);

                if composition != self.composition {
                    self.composition = composition;
                    self.after_change();
                }

                Propagation::Stop
            }
            Event::PasteText { text, .. } => {
                // A paste is one undo step of its own.
                ctx.end_undo_step();
                self.state.history_mut().seal();
                self.user_command(Command::Insert(normalize_paste(text)), ctx);
                self.state.history_mut().seal();
                ctx.end_undo_step();
                Propagation::Stop
            }
            Event::KeyPressed { key, modifiers, .. } => self.on_key(*key, *modifiers, ctx),
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                count,
                ..
            } => {
                let at = point(position.x - ctx.origin().x, position.y - ctx.origin().y);

                if !self.in_text(at) {
                    return Propagation::Continue;
                }

                self.on_press(at, *count, ctx);
                Propagation::Stop
            }
            Event::PointerMoved { position, .. } if self.dragging => {
                let at = point(position.x - ctx.origin().x, position.y - ctx.origin().y);
                let offset = self.offset_at(at);
                let anchor = self.state.selection().anchor();

                self.user_select(Selection::new(anchor, offset), ctx);
                Propagation::Stop
            }
            Event::PointerMoved { position, .. } => {
                let at = point(position.x - ctx.origin().x, position.y - ctx.origin().y);

                self.pointer_moved(at);
                Propagation::Continue
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } if self.dragging => {
                self.dragging = false;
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
                self.dragging = false;
                self.composition = None;
                self.completion = None;
                self.info = None;
                self.hover = None;
                self.set_invalidated(true);
                self.request_arrange_parts();
                Propagation::Continue
            }
            Event::Tick { elapsed } => {
                self.rest_pointer(*elapsed, ctx);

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
    /// Creates the line pool, then the gutter, the scroll bars, the find bar, and the popups
    /// (so each is drawn over the ones before).
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        for i in 0..self.pool {
            parts.add(
                format!("line:{i}"),
                EditorLine::new(Rc::clone(&self.advance)),
            );
        }

        parts.add("gutter", Gutter::new());
        parts.add("vertical", ScrollBar::vertical());
        parts.add("horizontal", ScrollBar::horizontal());
        parts.add("find:panel", FindPanel::new());
        parts.add(
            "find:field",
            TextField::new()
                .at(0, 0)
                .size(FIND_FIELD.2, FIND_FIELD.3)
                .with_label("Find"),
        );
        parts.add(
            "find:previous",
            GlyphButton::new('▲').size(FIND_BUTTON, FIND_BUTTON),
        );
        parts.add(
            "find:next",
            GlyphButton::new('▼').size(FIND_BUTTON, FIND_BUTTON),
        );
        parts.add(
            "find:close",
            GlyphButton::new('×').size(FIND_BUTTON, FIND_BUTTON),
        );
        parts.add("popup:info", AssistPopup::new());
        parts.add("popup:completion", AssistPopup::new());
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
        self.flush_pending(ctx);

        if std::mem::take(&mut self.focus_requested) {
            ctx.request_focus(self.get_id());
        }

        if self.parts.is_empty() {
            return;
        }

        let parts = self.typed_parts();

        self.refresh_brackets();

        let (vertical_moved, horizontal_moved) = std::mem::take(&mut self.bar_moved);

        self.sync_find(cache, &parts, ctx);
        self.refresh_assist();

        if vertical_moved && let Some(bar) = cache.get_as::<ScrollBar>(parts.vertical) {
            self.top = (bar.get_value() * self.max_top() as f64).round() as usize;
        }

        if horizontal_moved && let Some(bar) = cache.get_as::<ScrollBar>(parts.horizontal) {
            self.scroll_x = (bar.get_value() * f64::from(self.max_scroll_x())).round() as u32;
        }

        if std::mem::take(&mut self.reveal) {
            self.reveal_caret();
        }

        if let Some(range) = self.reveal_target.take() {
            self.reveal_lines(range.clone());
            self.reveal_column(range.start);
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
        let composition = self.composition.clone().map(|c| (caret_column, c));
        // Only the visible lines are styled.
        let highlights = self
            .highlighter
            .highlight_lines(self.top..self.top + visible);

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
                            selection: self.line_selection(line),
                            composition: composition.clone().filter(|_| line == current),
                            colors: highlights
                                .get(line - self.top)
                                .into_iter()
                                .flatten()
                                .map(|span| {
                                    (span.range.clone(), self.theme.syntax.color(span.kind))
                                })
                                .collect(),
                            guarded: self.line_guards(line),
                            highlighted: self.line_highlights(line),
                            matches: self.line_matches(line),
                            brackets: self.line_brackets(line),
                            underlines: self.line_underlines(line),
                            theme: self.theme,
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

        let markers = self.markers(self.top..self.top + shown);

        if let Some(gutter) = cache.get_as_mut::<Gutter>(parts.gutter) {
            gutter.bind(
                self.top,
                shown,
                Some(current),
                self.line_height,
                self.font.with_size(NUMBER_FONT_SIZE),
                markers,
                self.theme,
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

        self.sync_popups(cache, &parts);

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

        let text_right = if geometry.vertical {
            frame.w.saturating_sub(DEFAULT_THICKNESS)
        } else {
            frame.w
        };
        let bar_left = text_right as i32 - FIND_MARGIN.0 - FIND_WIDTH as i32;
        let bar_top = FIND_MARGIN.1;

        if let Some(id) = self.parts.get("find:panel") {
            placed.push((id, Rect::new(bar_left, bar_top, FIND_WIDTH, FIND_HEIGHT)));
        }

        if let Some(id) = self.parts.get("find:field") {
            placed.push((
                id,
                Rect::new(
                    bar_left + FIND_FIELD.0,
                    bar_top + FIND_FIELD.1,
                    FIND_FIELD.2,
                    FIND_FIELD.3,
                ),
            ));
        }

        for (name, x) in ["find:previous", "find:next", "find:close"]
            .into_iter()
            .zip(FIND_BUTTON_X)
        {
            if let Some(id) = self.parts.get(name) {
                placed.push((
                    id,
                    Rect::new(
                        bar_left + x,
                        bar_top + FIND_BUTTON_Y,
                        FIND_BUTTON,
                        FIND_BUTTON,
                    ),
                ));
            }
        }

        let (completion, info) = self.popup_rects();

        for (name, rect) in [("popup:completion", completion), ("popup:info", info)] {
            if let (Some(id), Some(rect)) = (self.parts.get(name), rect) {
                placed.push((id, rect));
            }
        }

        placed
    }

    /// Notes that the user moved a scroll bar, edited the find bar's search text, or clicked
    /// one of its buttons.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `ctx` - Queues the events a step of the search emits.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        match (event, self.parts.name_of(part)) {
            (Event::ValueChanged { .. }, Some("vertical")) => self.bar_moved.0 = true,
            (Event::ValueChanged { .. }, Some("horizontal")) => self.bar_moved.1 = true,
            (Event::TextChanged { .. }, Some("find:field")) => self.find_work.field_changed = true,
            (Event::Clicked { .. }, Some("find:previous")) => {
                return self.run_find(FindKey::Previous, ctx);
            }
            (Event::Clicked { .. }, Some("find:next")) => {
                return self.run_find(FindKey::Next, ctx);
            }
            (Event::Clicked { .. }, Some("find:close")) => {
                return self.run_find(FindKey::Close, ctx);
            }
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
            find_panel: self.parts.get("find:panel").unwrap_or(own),
            find_field: self.parts.get("find:field").unwrap_or(own),
            find_previous: self.parts.get("find:previous").unwrap_or(own),
            find_next: self.parts.get("find:next").unwrap_or(own),
            find_close: self.parts.get("find:close").unwrap_or(own),
            completion: self.parts.get("popup:completion").unwrap_or(own),
            info: self.parts.get("popup:info").unwrap_or(own),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLUE: Color = Color::RGB(0, 0, 200);

    /// Plain text between colored runs is drawn in the foreground color.
    #[test]
    fn color_runs_cover_the_whole_line() {
        let runs = color_runs(
            "let x = 1;",
            &[(0..3, BLUE), (8..9, Color::RED)],
            Color::BLACK,
        );

        assert_eq!(
            runs,
            vec![
                (0..3, BLUE),
                (3..8, Color::BLACK),
                (8..9, Color::RED),
                (9..10, Color::BLACK)
            ]
        );
    }

    /// Ranges past the text are cut; ranges inside a character are ignored.
    #[test]
    fn color_runs_ignore_ranges_that_do_not_fit() {
        assert_eq!(
            color_runs("é!", &[(1..2, BLUE), (2..9, Color::RED)], Color::BLACK),
            vec![(0..2, Color::BLACK), (2..3, Color::RED)]
        );
        assert!(color_runs("", &[(0..3, BLUE)], Color::BLACK).is_empty());
    }

    /// The composition is drawn plain: colors after it move along, and a run it splits stays
    /// colored on both sides.
    #[test]
    fn colors_move_past_the_composition() {
        assert_eq!(
            shift_colors(&[(0..2, BLUE), (2..6, Color::RED), (6..8, BLUE)], 4, 3),
            vec![
                (0..2, BLUE),
                (2..4, Color::RED),
                (7..9, Color::RED),
                (9..11, BLUE)
            ]
        );
    }
}
