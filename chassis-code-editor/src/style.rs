//! The look the [`CodeEditor`](crate::CodeEditor) shares between its parts: sizes, colors, the
//! monospace font, and tab expansion.
//!
//! The values follow the mockup of the code editor view (`docs/mockups/11.2-1.png`): a light
//! gray gutter with gray line numbers (the current one black), a light band on the current line,
//! and a two-pixel caret.

use pushrod::color::{Color, FontStyle};
use pushrod::font::{Font, FontRegistry};
use std::path::Path;

/// The family name the editor's default font asks for. [`register_monospace`] registers a
/// monospace font from the system under this name.
pub const MONOSPACE_FAMILY: &str = "Chassis Monospace";

/// The size of the code font, in points.
pub const CODE_FONT_SIZE: u16 = 13;

/// The size of the line numbers' font, in points.
pub const NUMBER_FONT_SIZE: u16 = 11;

/// The default height of one line, in pixels.
pub const DEFAULT_LINE_HEIGHT: u32 = 18;

/// The default number of columns a tab advances to.
pub const DEFAULT_TAB_WIDTH: usize = 4;

/// The width of the caret, in pixels.
pub const CARET_WIDTH: u32 = 2;

/// The space between a line's left edge (where the current-line band starts) and its text.
pub const TEXT_PADDING: i32 = 6;

/// The space between the editor's frame and the first line, in pixels.
pub const TOP_PADDING: u32 = 2;

/// How far in from the editor's edges the parts start: room for the two-pixel focused frame.
pub const INSET: u32 = 2;

/// The gutter's background.
pub const GUTTER_COLOR: Color = Color::RGB(236, 236, 236);

/// The line between the gutter and the text.
pub const SEPARATOR_COLOR: Color = Color::RGB(200, 200, 200);

/// The color of every line number but the current line's.
pub const NUMBER_COLOR: Color = Color::RGB(150, 150, 150);

/// The band behind the current line.
pub const CURRENT_LINE_COLOR: Color = Color::RGB(244, 244, 244);

/// The band behind guarded (read-only) text, as in the mockup of the designer API
/// (`docs/mockups/11.8-1.png`). The current line's band is drawn over it.
pub const GUARDED_COLOR: Color = Color::RGB(226, 226, 226);

/// The band behind a highlight decoration's text: a pale, flat yellow.
pub const HIGHLIGHT_COLOR: Color = Color::RGB(255, 241, 168);

/// The color of a gutter marker decoration.
pub const MARKER_COLOR: Color = Color::RGB(90, 90, 90);

/// The width of a gutter marker, in pixels: a bar at the gutter's left edge.
pub const MARKER_WIDTH: u32 = 3;

/// The selection's background: selected text is drawn inverted, white on black, as in the
/// mockup (`docs/mockups/11.3-1.png`).
pub const SELECTION_COLOR: Color = Color::BLACK;

/// The color of selected text.
pub const SELECTED_TEXT_COLOR: Color = Color::WHITE;

/// The color of the outline around each match of the find bar's search.
pub const MATCH_OUTLINE_COLOR: Color = Color::RGB(90, 90, 90);

/// The color of the 1 px box around the bracket next to the caret and its partner, as in the
/// mockup (`docs/mockups/11.7-1.png`).
pub const BRACKET_OUTLINE_COLOR: Color = Color::BLACK;

/// The find bar's width, in pixels.
pub const FIND_WIDTH: u32 = 254;

/// The find bar's height, in pixels.
pub const FIND_HEIGHT: u32 = 30;

/// The space between the find bar and the editor's upper right corner, as `(right, top)`.
pub const FIND_MARGIN: (i32, i32) = (8, 6);

/// The find bar's search field: its left edge and top in the bar, its width, and its height.
pub const FIND_FIELD: (i32, i32, u32, u32) = (6, 4, 140, 22);

/// Where the match count is drawn in the find bar, as `(left, top)`.
pub const FIND_COUNT: (i32, i32) = (152, 7);

/// The side of the find bar's square glyph buttons, in pixels.
pub const FIND_BUTTON: u32 = 18;

/// The left edges of the find bar's previous, next, and close buttons, in the bar.
pub const FIND_BUTTON_X: [i32; 3] = [196, 214, 232];

/// The top edge of the find bar's buttons, in the bar.
pub const FIND_BUTTON_Y: i32 = 6;

/// The size of the font the find bar's match count is drawn in.
pub const FIND_FONT_SIZE: u16 = 12;

/// The longest selection, in bytes, Ctrl+F puts into the search field.
pub const FIND_PREFILL_LIMIT: usize = 100;

/// The thickness of the line under an input method's composition text, in pixels.
pub const COMPOSITION_UNDERLINE: u32 = 1;

/// The color of an error: the line under its text and its gutter marker. Flat red.
pub const ERROR_COLOR: Color = Color::RGB(204, 0, 0);

/// The color of a warning: the line under its text and its gutter marker. Flat amber.
pub const WARNING_COLOR: Color = Color::RGB(214, 140, 0);

/// The thickness of the straight line under an error's or a warning's text, in pixels.
pub const DIAGNOSTIC_UNDERLINE: u32 = 2;

/// The most rows the completion list shows at once; it scrolls to keep the selected one shown.
pub const COMPLETION_ROWS: usize = 8;

/// The completion list's width, in pixels.
pub const COMPLETION_WIDTH: u32 = 320;

/// The most lines an information popup (hover text, a signature) shows; the rest is cut.
pub const INFO_LINES: usize = 10;

/// The widest an information popup gets, in pixels; longer lines are cut.
pub const INFO_WIDTH: u32 = 480;

/// The space between a popup's border and its text, in pixels.
pub const POPUP_PADDING: i32 = 4;

/// How the editor estimates a character's width before anything is drawn: this fraction of the
/// font size (a typical monospace advance). Only the horizontal scroll range, and the mouse until
/// the first line is drawn, use it; text and the caret are placed with the font's real
/// measurements.
pub const CHAR_WIDTH_EM: f32 = 0.6;

/// Monospace fonts [`register_monospace`] looks for, in order: Linux, macOS, then Windows.
const SYSTEM_MONOSPACE: &[&str] = &[
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
    "/usr/share/fonts/dejavu/DejaVuSansMono.ttf",
    "/usr/share/fonts/dejavu-sans-mono-fonts/DejaVuSansMono.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
    "/usr/share/fonts/truetype/freefont/FreeMono.ttf",
    "/System/Library/Fonts/SFNSMono.ttf",
    "/System/Library/Fonts/Supplemental/Andale Mono.ttf",
    "C:\\Windows\\Fonts\\consola.ttf",
    "C:\\Windows\\Fonts\\cour.ttf",
];

/// Returns the editor's default code font: [`MONOSPACE_FAMILY`] at [`CODE_FONT_SIZE`] points.
///
/// # Returns
///
/// The font. Call [`register_monospace`] once at startup so the family resolves to a file.
pub fn code_font() -> Font {
    Font::new(MONOSPACE_FAMILY, CODE_FONT_SIZE, FontStyle::NORMAL)
}

/// Registers a monospace font from the system under [`MONOSPACE_FAMILY`], so the editor's
/// default font can be drawn. Call it once, before the first frame, with the engine's registry
/// (`engine.fonts()`).
///
/// The first file found among the usual places on Linux, macOS, and Windows is used. When none
/// exists, the registry's default font is registered under the name instead, so the text is
/// still drawn (in a proportional font). An application that ships its own font registers it
/// under [`MONOSPACE_FAMILY`] instead, or gives the editor another font with
/// [`CodeEditor::set_font`](crate::CodeEditor::set_font).
///
/// # Arguments
///
/// * `fonts` - The registry to add the family to.
///
/// # Returns
///
/// The path of the system font registered, or `None` when the default font stands in.
pub fn register_monospace(fonts: &FontRegistry) -> Option<String> {
    for path in SYSTEM_MONOSPACE {
        if Path::new(path).is_file() && fonts.load(MONOSPACE_FAMILY, path).is_ok() {
            return Some((*path).to_string());
        }
    }

    if let Some(source) = fonts.source(&Font::default()) {
        let registered = match source {
            pushrod::font::FontSource::Path(path) => fonts.load(MONOSPACE_FAMILY, path),
            pushrod::font::FontSource::Bytes(bytes) => {
                fonts.load_bytes(MONOSPACE_FAMILY, bytes.to_vec())
            }
            _ => Ok(()),
        };

        if let Err(error) = registered {
            log::warn!("[style::register_monospace] No monospace font: {error}");
        }
    }

    None
}

/// Expands the tabs in a line to spaces, each tab advancing to the next multiple of
/// `tab_width` columns. Columns are counted in characters.
///
/// # Arguments
///
/// * `line` - The line's text, without its line ending.
/// * `tab_width` - The columns between tab stops; `0` counts as `1`.
///
/// # Returns
///
/// The line as it is drawn.
///
/// # Examples
///
/// ```
/// use chassis_code_editor::style::expand_tabs;
///
/// assert_eq!(expand_tabs("\tx", 4), "    x");
/// assert_eq!(expand_tabs("ab\tc", 4), "ab  c");
/// ```
pub fn expand_tabs(line: &str, tab_width: usize) -> String {
    if !line.contains('\t') {
        return line.to_string();
    }

    let tab_width = tab_width.max(1);
    let mut out = String::with_capacity(line.len() + tab_width);
    let mut column = 0;

    for c in line.chars() {
        if c == '\t' {
            let spaces = tab_width - column % tab_width;

            out.extend(std::iter::repeat_n(' ', spaces));
            column += spaces;
        } else {
            out.push(c);
            column += 1;
        }
    }

    out
}

/// Returns how many columns a line takes once its tabs are expanded.
///
/// # Arguments
///
/// * `line` - The line's text.
/// * `tab_width` - The columns between tab stops; `0` counts as `1`.
///
/// # Returns
///
/// The number of columns, in characters.
pub fn display_columns(line: &str, tab_width: usize) -> usize {
    let tab_width = tab_width.max(1);

    line.chars().fold(0, |column, c| {
        if c == '\t' {
            column + tab_width - column % tab_width
        } else {
            column + 1
        }
    })
}

/// Returns the number of decimal digits in a line number.
///
/// # Arguments
///
/// * `n` - The number.
///
/// # Returns
///
/// The digit count, at least `1`.
pub fn digits(n: usize) -> usize {
    n.checked_ilog10().map_or(1, |d| d as usize + 1)
}
