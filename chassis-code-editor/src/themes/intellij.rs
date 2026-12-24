//! Themes with the colors of IntelliJ IDEA Community's color schemes: [`DARCULA`] and
//! [`INTELLIJ_LIGHT`].
//!
//! **Origin:** IntelliJ IDEA Community Edition, <https://github.com/JetBrains/intellij-community>,
//! Copyright JetBrains s.r.o. **License:** Apache-2.0. Only colors are taken: no code, names of
//! products, or logos.
//!
//! The colors come from these files on the `master` branch:
//!
//! * `platform/platform-resources/src/DefaultColorSchemesManager.xml`: the `Darcula` scheme, and
//!   the `Default` scheme the light one inherits from;
//! * `platform/platform-resources/src/themes/Light.xml`: the `IntelliJ Light` scheme.
//!
//! How they map onto the editor:
//!
//! * Syntax: `DEFAULT_KEYWORD` is a keyword, `DEFAULT_STRING` a string, `DEFAULT_NUMBER` a
//!   number, `DEFAULT_LINE_COMMENT` a comment, and `DEFAULT_FUNCTION_DECLARATION` a function
//!   name. Neither scheme colors class names, so types are drawn in the text color (`TEXT`).
//! * The editor's colors: `TEXT` (text and background), `GUTTER_BACKGROUND`, `TEARLINE_COLOR`
//!   (the separator), `LINE_NUMBERS_COLOR`, `LINE_NUMBER_ON_CARET_ROW_COLOR`, `CARET_ROW_COLOR`
//!   (the current line), `CARET_COLOR`, `SELECTION_BACKGROUND`, `MATCHED_BRACE_ATTRIBUTES`,
//!   `IDENTIFIER_UNDER_CARET_ATTRIBUTES` (the highlight band), and
//!   `READONLY_FRAGMENT_BACKGROUND` (the guarded band).
//! * A find match is outlined in the effect color of `TEXT_SEARCH_RESULT_ATTRIBUTES` where the
//!   scheme has one, else in its background color.
//! * Selected text keeps the text color: neither scheme sets `SELECTION_FOREGROUND`.
//! * IntelliJ Light sets no color for the caret row's line number, and IntelliJ then draws it
//!   like the others; Darcula sets no read-only band, so its guarded band is a shade of the
//!   background chosen for Chassis.

use crate::highlight::HighlightTheme;
use crate::theme::EditorTheme;
use pushrod::color::Color;

/// IntelliJ IDEA's Darcula scheme.
pub const DARCULA: EditorTheme = EditorTheme {
    id: "darcula",
    name: "Darcula",
    syntax: HighlightTheme {
        keyword: Color::RGB(0xCC, 0x78, 0x32),
        string: Color::RGB(0x6A, 0x87, 0x59),
        number: Color::RGB(0x68, 0x97, 0xBB),
        comment: Color::RGB(0x80, 0x80, 0x80),
        function: Color::RGB(0xFF, 0xC6, 0x6D),
        type_name: Color::RGB(0xA9, 0xB7, 0xC6),
    },
    background: Color::RGB(0x2B, 0x2B, 0x2B),
    text: Color::RGB(0xA9, 0xB7, 0xC6),
    gutter: Color::RGB(0x31, 0x33, 0x35),
    gutter_separator: Color::RGB(0x55, 0x55, 0x55),
    line_number: Color::RGB(0x60, 0x63, 0x66),
    current_line_number: Color::RGB(0xA4, 0xA3, 0xA3),
    current_line: Color::RGB(0x32, 0x32, 0x32),
    selection: Color::RGB(0x21, 0x42, 0x83),
    selected_text: Color::RGB(0xA9, 0xB7, 0xC6),
    caret: Color::RGB(0xBB, 0xBB, 0xBB),
    find_match: Color::RGB(0x3C, 0x70, 0x4B),
    find_count: Color::RGB(0xA4, 0xA3, 0xA3),
    bracket_match: Color::RGB(0xFF, 0xEF, 0x28),
    guarded: Color::RGB(0x36, 0x36, 0x36),
    highlight: Color::RGB(0x34, 0x41, 0x34),
    marker: Color::RGB(0xA4, 0xA3, 0xA3),
};

/// IntelliJ IDEA's IntelliJ Light scheme.
pub const INTELLIJ_LIGHT: EditorTheme = EditorTheme {
    id: "intellij-light",
    name: "IntelliJ Light",
    syntax: HighlightTheme {
        keyword: Color::RGB(0x00, 0x33, 0xB3),
        string: Color::RGB(0x06, 0x7D, 0x17),
        number: Color::RGB(0x17, 0x50, 0xEB),
        comment: Color::RGB(0x8C, 0x8C, 0x8C),
        function: Color::RGB(0x00, 0x62, 0x7A),
        type_name: Color::RGB(0x08, 0x08, 0x08),
    },
    background: Color::WHITE,
    text: Color::RGB(0x08, 0x08, 0x08),
    gutter: Color::RGB(0xF2, 0xF2, 0xF2),
    gutter_separator: Color::RGB(0xD4, 0xD4, 0xD4),
    line_number: Color::RGB(0xAD, 0xAD, 0xAD),
    current_line_number: Color::RGB(0xAD, 0xAD, 0xAD),
    current_line: Color::RGB(0xFC, 0xFA, 0xED),
    selection: Color::RGB(0xA6, 0xD2, 0xFF),
    selected_text: Color::RGB(0x08, 0x08, 0x08),
    caret: Color::BLACK,
    find_match: Color::RGB(0xFF, 0xE9, 0x59),
    find_count: Color::RGB(0x08, 0x08, 0x08),
    bracket_match: Color::RGB(0x93, 0xD9, 0xD9),
    guarded: Color::RGB(0xCF, 0xE7, 0xFF),
    highlight: Color::RGB(0xED, 0xEB, 0xFC),
    marker: Color::RGB(0x08, 0x08, 0x08),
};
