//! The built-in [`EditorTheme`]s.
//!
//! * **Pushrod's own**: [`LIGHT`], the colors of the mockup (`docs/mockups/11.5-1.png`) and the
//!   default; [`DARK`]; and [`HIGH_CONTRAST`]. Dark and High contrast meet WCAG 2 level AA (see
//!   [`EditorTheme::contrast_shortfalls`]).
//! * **From VS Code** (MIT): [`DARK_PLUS`], [`LIGHT_PLUS`], [`MONOKAI`], [`SOLARIZED_DARK`], and
//!   [`SOLARIZED_LIGHT`]; see the [`vscode`] module.
//! * **From IntelliJ IDEA Community** (Apache-2.0): [`DARCULA`] and [`INTELLIJ_LIGHT`]; see the
//!   [`intellij`] module.
//!
//! The editor-derived themes keep their source's colors, even where they fall short of AA; their
//! names describe the color scheme only. `THIRD_PARTY_NOTICES.md`, beside the crate's manifest,
//! records where each one comes from and its license.
//!
//! ```
//! use chassis_code_editor::themes;
//!
//! assert_eq!(themes::BUILT_IN[0], themes::LIGHT);
//! assert_eq!(themes::find("monokai"), Some(themes::MONOKAI));
//! assert_eq!(themes::find("no such theme"), None);
//! ```

pub mod intellij;
pub mod vscode;

use crate::highlight::HighlightTheme;
use crate::style::{
    BRACKET_OUTLINE_COLOR, CURRENT_LINE_COLOR, GUARDED_COLOR, GUTTER_COLOR, HIGHLIGHT_COLOR,
    MARKER_COLOR, MATCH_OUTLINE_COLOR, NUMBER_COLOR, SELECTED_TEXT_COLOR, SELECTION_COLOR,
    SEPARATOR_COLOR,
};
use crate::theme::EditorTheme;
use pushrod::color::Color;

pub use intellij::{DARCULA, INTELLIJ_LIGHT};
pub use vscode::{DARK_PLUS, LIGHT_PLUS, MONOKAI, SOLARIZED_DARK, SOLARIZED_LIGHT};

/// The light theme of the mockups (`docs/mockups/11.2-1.png` to `11.8-1.png`): black text on
/// white, a light gray gutter, the selection inverted, and the [standard](HighlightTheme::STANDARD)
/// syntax colors. It is the editor's default.
///
/// Its gray line numbers keep the mockup's color, lighter than WCAG AA asks
/// ([`ContrastPart::LineNumbers`](crate::theme::ContrastPart::LineNumbers)).
pub const LIGHT: EditorTheme = EditorTheme {
    id: "light",
    name: "Light",
    syntax: HighlightTheme::STANDARD,
    background: Color::WHITE,
    text: Color::BLACK,
    gutter: GUTTER_COLOR,
    gutter_separator: SEPARATOR_COLOR,
    line_number: NUMBER_COLOR,
    current_line_number: Color::BLACK,
    current_line: CURRENT_LINE_COLOR,
    selection: SELECTION_COLOR,
    selected_text: SELECTED_TEXT_COLOR,
    caret: Color::BLACK,
    find_match: MATCH_OUTLINE_COLOR,
    find_count: Color::RGB(80, 80, 80),
    bracket_match: BRACKET_OUTLINE_COLOR,
    guarded: GUARDED_COLOR,
    highlight: HIGHLIGHT_COLOR,
    marker: MARKER_COLOR,
};

/// Pushrod's dark theme: light gray text on near black, the selection inverted as in [`LIGHT`],
/// and softened syntax colors. It meets WCAG 2 level AA, the syntax colors included.
pub const DARK: EditorTheme = EditorTheme {
    id: "dark",
    name: "Dark",
    syntax: HighlightTheme {
        keyword: Color::RGB(120, 165, 240),
        string: Color::RGB(140, 200, 120),
        number: Color::RGB(230, 160, 110),
        comment: Color::RGB(150, 150, 150),
        function: Color::RGB(200, 165, 240),
        type_name: Color::RGB(220, 220, 220),
    },
    background: Color::RGB(30, 30, 30),
    text: Color::RGB(220, 220, 220),
    gutter: Color::RGB(40, 40, 40),
    gutter_separator: Color::RGB(70, 70, 70),
    line_number: Color::RGB(150, 150, 150),
    current_line_number: Color::RGB(235, 235, 235),
    current_line: Color::RGB(46, 46, 46),
    selection: Color::RGB(220, 220, 220),
    selected_text: Color::RGB(20, 20, 20),
    caret: Color::RGB(235, 235, 235),
    find_match: Color::RGB(190, 190, 190),
    find_count: Color::RGB(190, 190, 190),
    bracket_match: Color::RGB(235, 235, 235),
    guarded: Color::RGB(54, 54, 54),
    highlight: Color::RGB(90, 78, 24),
    marker: Color::RGB(180, 180, 180),
};

/// Pushrod's high contrast theme: white text on black, a yellow selection with black text, and
/// bright syntax colors. Every color it draws text in has a contrast of at least 7:1 (WCAG AAA)
/// with the background.
pub const HIGH_CONTRAST: EditorTheme = EditorTheme {
    id: "high-contrast",
    name: "High contrast",
    syntax: HighlightTheme {
        keyword: Color::RGB(120, 190, 255),
        string: Color::RGB(130, 255, 130),
        number: Color::RGB(255, 190, 110),
        comment: Color::RGB(200, 200, 200),
        function: Color::RGB(255, 170, 255),
        type_name: Color::RGB(255, 255, 140),
    },
    background: Color::BLACK,
    text: Color::WHITE,
    gutter: Color::BLACK,
    gutter_separator: Color::WHITE,
    line_number: Color::RGB(200, 200, 200),
    current_line_number: Color::WHITE,
    current_line: Color::RGB(36, 36, 36),
    selection: Color::RGB(255, 255, 0),
    selected_text: Color::BLACK,
    caret: Color::WHITE,
    find_match: Color::RGB(0, 255, 255),
    find_count: Color::WHITE,
    bracket_match: Color::RGB(255, 255, 0),
    guarded: Color::RGB(44, 44, 44),
    highlight: Color::RGB(90, 70, 0),
    marker: Color::WHITE,
};

/// Every built-in theme, in the order a menu lists them: Pushrod's own first, then VS Code's,
/// then IntelliJ's.
pub const BUILT_IN: [EditorTheme; 10] = [
    LIGHT,
    DARK,
    HIGH_CONTRAST,
    DARK_PLUS,
    LIGHT_PLUS,
    MONOKAI,
    SOLARIZED_DARK,
    SOLARIZED_LIGHT,
    DARCULA,
    INTELLIJ_LIGHT,
];

/// Returns the built-in theme with an [`id`](EditorTheme::id).
///
/// # Arguments
///
/// * `id` - The theme's id, such as `"dark"`; case matters.
///
/// # Returns
///
/// The theme, or `None` when no built-in theme has that id.
pub fn find(id: &str) -> Option<EditorTheme> {
    BUILT_IN.into_iter().find(|theme| theme.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::highlight::HighlightKind;
    use crate::theme::{AA_TEXT, contrast_ratio};
    use std::collections::HashSet;

    #[test]
    fn ids_and_names_are_unique() {
        let ids: HashSet<_> = BUILT_IN.iter().map(|t| t.id).collect();
        let names: HashSet<_> = BUILT_IN.iter().map(|t| t.name).collect();

        assert_eq!(ids.len(), BUILT_IN.len());
        assert_eq!(names.len(), BUILT_IN.len());

        for theme in BUILT_IN {
            assert_eq!(find(theme.id), Some(theme));
            assert!(
                theme
                    .id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{}",
                theme.id
            );
        }
    }

    #[test]
    fn light_keeps_the_mockup_colors() {
        assert_eq!(LIGHT.syntax, HighlightTheme::STANDARD);
        assert_eq!(LIGHT.background, Color::WHITE);
        assert_eq!(LIGHT.text, Color::BLACK);
        assert_eq!(LIGHT.gutter, GUTTER_COLOR);
        assert_eq!(LIGHT.line_number, NUMBER_COLOR);
        assert_eq!(LIGHT.selection, SELECTION_COLOR);
        assert_eq!(LIGHT.find_match, MATCH_OUTLINE_COLOR);
    }

    #[test]
    fn dark_and_high_contrast_meet_aa_syntax_included() {
        for theme in [DARK, HIGH_CONTRAST] {
            assert!(
                theme.meets_aa(),
                "{}: {:?}",
                theme.name,
                theme.contrast_shortfalls()
            );

            for kind in HighlightKind::ALL {
                let ratio = contrast_ratio(theme.syntax.color(kind), theme.background);

                assert!(ratio >= AA_TEXT, "{} {kind:?}: {ratio:.2}", theme.name);
            }
        }

        for kind in HighlightKind::ALL {
            assert!(contrast_ratio(HIGH_CONTRAST.syntax.color(kind), Color::BLACK) >= 7.0);
        }
    }
}
