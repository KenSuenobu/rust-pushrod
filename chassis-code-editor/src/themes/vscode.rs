//! Themes with the colors of VS Code's built-in themes: [`DARK_PLUS`], [`LIGHT_PLUS`],
//! [`MONOKAI`], [`SOLARIZED_DARK`], and [`SOLARIZED_LIGHT`].
//!
//! **Origin:** Visual Studio Code, <https://github.com/microsoft/vscode>, Copyright (c) Microsoft
//! Corporation. **License:** MIT. Only colors are taken: no code, names of products, or logos.
//!
//! The colors come from these files on the `main` branch:
//!
//! * `extensions/theme-defaults/themes/dark_vs.json` and `dark_plus.json` (Dark+);
//! * `extensions/theme-defaults/themes/light_vs.json` and `light_plus.json` (Light+);
//! * `extensions/theme-monokai/themes/monokai-color-theme.json`;
//! * `extensions/theme-solarized-dark/themes/solarized-dark-color-theme.json`;
//! * `extensions/theme-solarized-light/themes/solarized-light-color-theme.json`;
//! * where a theme leaves an editor color unset, VS Code's default for a dark or light theme, from
//!   `src/vs/editor/common/core/editorColorRegistry.ts` and
//!   `src/vs/platform/theme/common/colors/editorColors.ts`.
//!
//! How they map onto the editor:
//!
//! * Syntax: `keyword` is a keyword, `string` a string, `constant.numeric` a number, `comment` a
//!   comment, `entity.name.function` a function name, and `entity.name.type` a type.
//! * The current line's band is `editor.lineHighlightBackground`, or the color of
//!   `editor.lineHighlightBorder` where the theme draws a border instead.
//! * A translucent color (`#878b9180`) is blended over the background, since the editor draws
//!   opaque colors.
//! * A find match is outlined in the opaque color of `editor.findMatchHighlightBackground`
//!   (`#EA5C00`), and the matched bracket in `editorBracketMatch.border`.
//! * Selected text keeps the theme's text color, as VS Code draws it.
//! * VS Code has no read-only band and no line between the gutter and the text: the guarded band
//!   is a shade of the background chosen for Chassis, and the separator is the gutter's color.

use crate::highlight::HighlightTheme;
use crate::theme::EditorTheme;
use pushrod::color::Color;

/// The outline of a find match in every VS Code theme: `editor.findMatchHighlightBackground`
/// (`#EA5C0055`) without its transparency.
const FIND_MATCH: Color = Color::RGB(0xEA, 0x5C, 0x00);

/// VS Code's Dark+ (default dark) theme.
pub const DARK_PLUS: EditorTheme = EditorTheme {
    id: "dark-plus",
    name: "Dark+",
    syntax: HighlightTheme {
        keyword: Color::RGB(0x56, 0x9C, 0xD6),
        string: Color::RGB(0xCE, 0x91, 0x78),
        number: Color::RGB(0xB5, 0xCE, 0xA8),
        comment: Color::RGB(0x6A, 0x99, 0x55),
        function: Color::RGB(0xDC, 0xDC, 0xAA),
        type_name: Color::RGB(0x4E, 0xC9, 0xB0),
    },
    background: Color::RGB(0x1E, 0x1E, 0x1E),
    text: Color::RGB(0xD4, 0xD4, 0xD4),
    gutter: Color::RGB(0x1E, 0x1E, 0x1E),
    gutter_separator: Color::RGB(0x1E, 0x1E, 0x1E),
    line_number: Color::RGB(0x85, 0x85, 0x85),
    current_line_number: Color::RGB(0xC6, 0xC6, 0xC6),
    current_line: Color::RGB(0x28, 0x28, 0x28),
    selection: Color::RGB(0x26, 0x4F, 0x78),
    selected_text: Color::RGB(0xD4, 0xD4, 0xD4),
    caret: Color::RGB(0xAE, 0xAF, 0xAD),
    find_match: FIND_MATCH,
    find_count: Color::RGB(0xC6, 0xC6, 0xC6),
    bracket_match: Color::RGB(0x88, 0x88, 0x88),
    guarded: Color::RGB(0x2A, 0x2A, 0x2A),
    highlight: Color::RGB(0x47, 0x47, 0x47),
    marker: Color::RGB(0xC6, 0xC6, 0xC6),
};

/// VS Code's Light+ (default light) theme.
pub const LIGHT_PLUS: EditorTheme = EditorTheme {
    id: "light-plus",
    name: "Light+",
    syntax: HighlightTheme {
        keyword: Color::RGB(0x00, 0x00, 0xFF),
        string: Color::RGB(0xA3, 0x15, 0x15),
        number: Color::RGB(0x09, 0x86, 0x58),
        comment: Color::RGB(0x00, 0x80, 0x00),
        function: Color::RGB(0x79, 0x5E, 0x26),
        type_name: Color::RGB(0x26, 0x7F, 0x99),
    },
    background: Color::WHITE,
    text: Color::BLACK,
    gutter: Color::WHITE,
    gutter_separator: Color::WHITE,
    line_number: Color::RGB(0x23, 0x78, 0x93),
    current_line_number: Color::RGB(0x0B, 0x21, 0x6F),
    current_line: Color::RGB(0xEE, 0xEE, 0xEE),
    selection: Color::RGB(0xAD, 0xD6, 0xFF),
    selected_text: Color::BLACK,
    caret: Color::BLACK,
    find_match: FIND_MATCH,
    find_count: Color::RGB(0x0B, 0x21, 0x6F),
    bracket_match: Color::RGB(0xB9, 0xB9, 0xB9),
    guarded: Color::RGB(0xF3, 0xF3, 0xF3),
    highlight: Color::RGB(0xD5, 0xD5, 0xD5),
    marker: Color::RGB(0x0B, 0x21, 0x6F),
};

/// VS Code's Monokai theme.
pub const MONOKAI: EditorTheme = EditorTheme {
    id: "monokai",
    name: "Monokai",
    syntax: HighlightTheme {
        keyword: Color::RGB(0xF9, 0x26, 0x72),
        string: Color::RGB(0xE6, 0xDB, 0x74),
        number: Color::RGB(0xAE, 0x81, 0xFF),
        comment: Color::RGB(0x88, 0x84, 0x6F),
        function: Color::RGB(0xA6, 0xE2, 0x2E),
        type_name: Color::RGB(0xA6, 0xE2, 0x2E),
    },
    background: Color::RGB(0x27, 0x28, 0x22),
    text: Color::RGB(0xF8, 0xF8, 0xF2),
    gutter: Color::RGB(0x27, 0x28, 0x22),
    gutter_separator: Color::RGB(0x27, 0x28, 0x22),
    line_number: Color::RGB(0x90, 0x90, 0x8A),
    current_line_number: Color::RGB(0xC2, 0xC2, 0xBF),
    current_line: Color::RGB(0x3E, 0x3D, 0x32),
    // `#878b9180` over the background.
    selection: Color::RGB(0x57, 0x5A, 0x5A),
    selected_text: Color::RGB(0xF8, 0xF8, 0xF2),
    caret: Color::RGB(0xF8, 0xF8, 0xF0),
    find_match: FIND_MATCH,
    find_count: Color::RGB(0xC2, 0xC2, 0xBF),
    bracket_match: Color::RGB(0x88, 0x88, 0x88),
    guarded: Color::RGB(0x32, 0x33, 0x2C),
    // `editor.wordHighlightBackground`, `#4a4a7680`, over the background.
    highlight: Color::RGB(0x39, 0x39, 0x4C),
    marker: Color::RGB(0xC2, 0xC2, 0xBF),
};

/// VS Code's Solarized Dark theme.
pub const SOLARIZED_DARK: EditorTheme = EditorTheme {
    id: "solarized-dark",
    name: "Solarized Dark",
    syntax: HighlightTheme {
        keyword: Color::RGB(0x85, 0x99, 0x00),
        string: Color::RGB(0x2A, 0xA1, 0x98),
        number: Color::RGB(0xD3, 0x36, 0x82),
        comment: Color::RGB(0x58, 0x6E, 0x75),
        function: Color::RGB(0x26, 0x8B, 0xD2),
        type_name: Color::RGB(0xCB, 0x4B, 0x16),
    },
    background: Color::RGB(0x00, 0x2B, 0x36),
    text: Color::RGB(0x83, 0x94, 0x96),
    gutter: Color::RGB(0x00, 0x2B, 0x36),
    gutter_separator: Color::RGB(0x00, 0x2B, 0x36),
    line_number: Color::RGB(0x85, 0x85, 0x85),
    current_line_number: Color::RGB(0x94, 0x94, 0x94),
    current_line: Color::RGB(0x07, 0x36, 0x42),
    selection: Color::RGB(0x27, 0x46, 0x42),
    selected_text: Color::RGB(0x83, 0x94, 0x96),
    caret: Color::RGB(0xD3, 0x01, 0x02),
    find_match: FIND_MATCH,
    find_count: Color::RGB(0x94, 0x94, 0x94),
    bracket_match: Color::RGB(0x88, 0x88, 0x88),
    guarded: Color::RGB(0x03, 0x31, 0x3D),
    // `editor.wordHighlightBackground`, `#004454AA`, over the background.
    highlight: Color::RGB(0x00, 0x3C, 0x4A),
    marker: Color::RGB(0x94, 0x94, 0x94),
};

/// VS Code's Solarized Light theme.
pub const SOLARIZED_LIGHT: EditorTheme = EditorTheme {
    id: "solarized-light",
    name: "Solarized Light",
    syntax: HighlightTheme {
        keyword: Color::RGB(0x85, 0x99, 0x00),
        string: Color::RGB(0x2A, 0xA1, 0x98),
        number: Color::RGB(0xD3, 0x36, 0x82),
        comment: Color::RGB(0x93, 0xA1, 0xA1),
        function: Color::RGB(0x26, 0x8B, 0xD2),
        type_name: Color::RGB(0xCB, 0x4B, 0x16),
    },
    background: Color::RGB(0xFD, 0xF6, 0xE3),
    text: Color::RGB(0x65, 0x7B, 0x83),
    gutter: Color::RGB(0xFD, 0xF6, 0xE3),
    gutter_separator: Color::RGB(0xFD, 0xF6, 0xE3),
    line_number: Color::RGB(0x23, 0x78, 0x93),
    current_line_number: Color::RGB(0x56, 0x79, 0x83),
    current_line: Color::RGB(0xEE, 0xE8, 0xD5),
    selection: Color::RGB(0xEE, 0xE8, 0xD5),
    selected_text: Color::RGB(0x65, 0x7B, 0x83),
    caret: Color::RGB(0x65, 0x7B, 0x83),
    find_match: FIND_MATCH,
    find_count: Color::RGB(0x56, 0x79, 0x83),
    bracket_match: Color::RGB(0xB9, 0xB9, 0xB9),
    guarded: Color::RGB(0xF5, 0xEE, 0xDA),
    highlight: Color::RGB(0xE6, 0xDD, 0xC1),
    marker: Color::RGB(0x56, 0x79, 0x83),
};
