//! Editor themes: every color the [`CodeEditor`](crate::CodeEditor) draws with, in one value.
//!
//! An [`EditorTheme`] holds the syntax colors (a [`HighlightTheme`]) and the editor's own colors:
//! the background and plain text, the gutter and its line numbers, the current line's band, the
//! selection, the caret, the outline of the find bar's matches, and the box around matching
//! brackets. [`CodeEditor::set_editor_theme`](crate::CodeEditor::set_editor_theme) applies one;
//! the visible lines and the gutter repaint, and nothing else changes.
//!
//! The built-in themes are in the [`themes`](crate::themes) module: [`LIGHT`](crate::themes::LIGHT)
//! (the mockup's colors, and the default), [`DARK`](crate::themes::DARK),
//! [`HIGH_CONTRAST`](crate::themes::HIGH_CONTRAST), and themes with the colors of well-known
//! editors. [`themes::BUILT_IN`](crate::themes::BUILT_IN) lists them all, and
//! [`themes::find`](crate::themes::find) looks one up by its [`id`](EditorTheme::id), the name a
//! settings file keeps.
//!
//! Every theme is drawn flat: plain fills and one-pixel outlines, no gradients or shadows.
//!
//! # Contrast
//!
//! [`EditorTheme::contrast_shortfalls`] checks a theme against WCAG 2 level AA: plain text, line
//! numbers and selected text need a contrast of at least 4.5:1 ([`AA_TEXT`]) with what is behind
//! them, and the outline of a find match at least 3:1 ([`AA_NON_TEXT`]). An application shows the
//! themes that fall short as such, as Chassis's **View ▸ Editor Theme** does.
//!
//! ```
//! use chassis_code_editor::theme::ContrastPart;
//! use chassis_code_editor::themes;
//!
//! assert!(themes::DARK.contrast_shortfalls().is_empty());
//! assert!(themes::HIGH_CONTRAST.contrast_shortfalls().is_empty());
//! // Light keeps the mockup's colors; its gray line numbers are lighter than AA asks.
//! assert_eq!(themes::LIGHT.contrast_shortfalls(), vec![ContrastPart::LineNumbers]);
//! ```

use crate::highlight::HighlightTheme;
use pushrod::color::Color;

/// The least contrast WCAG 2 level AA asks of text of normal size, such as code and line numbers.
pub const AA_TEXT: f64 = 4.5;

/// The least contrast WCAG 2 level AA asks of the parts of a control that are not text, such as
/// the outline of a find match.
pub const AA_NON_TEXT: f64 = 3.0;

/// Every color the code editor draws with.
///
/// Build one with a struct literal, or start from a built-in theme and change what differs:
///
/// ```
/// use chassis_code_editor::themes;
/// use chassis_code_editor::theme::EditorTheme;
/// use pushrod::color::Color;
///
/// let theme = EditorTheme {
///     id: "dark-red-caret",
///     name: "Dark, red caret",
///     caret: Color::RGB(220, 40, 40),
///     ..themes::DARK
/// };
/// assert_eq!(theme.background, themes::DARK.background);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorTheme {
    /// The theme's lasting name, in lowercase with dashes (`"solarized-dark"`): what a settings
    /// file keeps, and what [`themes::find`](crate::themes::find) looks up.
    pub id: &'static str,
    /// The name a menu shows (`"Solarized Dark"`).
    pub name: &'static str,
    /// The colors of the highlighted kinds of text: keywords, strings, numbers, comments,
    /// function names, and types.
    pub syntax: HighlightTheme,
    /// The text area's background.
    pub background: Color,
    /// The color of plain text: what is not highlighted, and the input method's underline.
    pub text: Color,
    /// The gutter's background, and the find bar's.
    pub gutter: Color,
    /// The line between the gutter and the text.
    pub gutter_separator: Color,
    /// The color of the line numbers, but the current line's.
    pub line_number: Color,
    /// The color of the current line's number.
    pub current_line_number: Color,
    /// The band behind the current line.
    pub current_line: Color,
    /// The background of selected text.
    pub selection: Color,
    /// The color of selected text.
    pub selected_text: Color,
    /// The color of the caret.
    pub caret: Color,
    /// The outline around each match of the find bar's search.
    pub find_match: Color,
    /// The color of the find bar's match count (`"1 of 4"`).
    pub find_count: Color,
    /// The box around the bracket next to the caret and its partner.
    pub bracket_match: Color,
    /// The band behind guarded (read-only) text, such as the lines Chassis generates.
    pub guarded: Color,
    /// The band behind a highlight decoration's text.
    pub highlight: Color,
    /// The bar of a gutter marker decoration.
    pub marker: Color,
}

/// A part of a theme [`EditorTheme::contrast_shortfalls`] checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContrastPart {
    /// Plain text on the background.
    Text,
    /// The line numbers, the current one too, on the gutter.
    LineNumbers,
    /// Selected text on the selection.
    Selection,
    /// The outline of a find match on the background.
    FindMatches,
}

impl ContrastPart {
    /// Every part, in the order [`EditorTheme::contrast_shortfalls`] reports them.
    pub const ALL: [Self; 4] = [
        Self::Text,
        Self::LineNumbers,
        Self::Selection,
        Self::FindMatches,
    ];
}

/// Returns a color's relative luminance, as WCAG 2 defines it.
///
/// # Arguments
///
/// * `color` - The color; its alpha is ignored.
///
/// # Returns
///
/// The luminance, from `0.0` for black to `1.0` for white.
pub fn relative_luminance(color: Color) -> f64 {
    let channel = |value: u8| {
        let c = f64::from(value) / 255.0;

        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };

    0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
}

/// Returns the contrast between two colors, as WCAG 2 defines it. The order of the colors does
/// not matter.
///
/// # Arguments
///
/// * `a` - One color, such as the text's.
/// * `b` - The other, such as the background's.
///
/// # Returns
///
/// The ratio, from `1.0` (the same luminance) to `21.0` (black and white).
///
/// ```
/// use chassis_code_editor::theme::contrast_ratio;
/// use pushrod::color::Color;
///
/// assert!((contrast_ratio(Color::BLACK, Color::WHITE) - 21.0).abs() < 1e-9);
/// assert!((contrast_ratio(Color::WHITE, Color::WHITE) - 1.0).abs() < 1e-9);
/// ```
pub fn contrast_ratio(a: Color, b: Color) -> f64 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    let (light, dark) = if la >= lb { (la, lb) } else { (lb, la) };

    (light + 0.05) / (dark + 0.05)
}

impl EditorTheme {
    /// Returns the parts of the theme whose contrast is below WCAG 2 level AA: plain text, line
    /// numbers, and selected text below [`AA_TEXT`], and find match outlines below
    /// [`AA_NON_TEXT`].
    ///
    /// # Returns
    ///
    /// The parts that fall short, in the order of [`ContrastPart::ALL`]; empty when the theme
    /// meets AA.
    pub fn contrast_shortfalls(&self) -> Vec<ContrastPart> {
        ContrastPart::ALL
            .into_iter()
            .filter(|part| !self.meets(*part))
            .collect()
    }

    /// Returns whether every part of the theme meets WCAG 2 level AA; see
    /// [`contrast_shortfalls`](Self::contrast_shortfalls).
    ///
    /// # Returns
    ///
    /// `true` when no part falls short.
    pub fn meets_aa(&self) -> bool {
        ContrastPart::ALL.into_iter().all(|part| self.meets(part))
    }

    /// Returns whether one part of the theme meets WCAG 2 level AA.
    ///
    /// # Arguments
    ///
    /// * `part` - The part.
    ///
    /// # Returns
    ///
    /// `true` when its contrast is high enough.
    fn meets(&self, part: ContrastPart) -> bool {
        match part {
            ContrastPart::Text => contrast_ratio(self.text, self.background) >= AA_TEXT,
            ContrastPart::LineNumbers => {
                contrast_ratio(self.line_number, self.gutter) >= AA_TEXT
                    && contrast_ratio(self.current_line_number, self.gutter) >= AA_TEXT
            }
            ContrastPart::Selection => {
                contrast_ratio(self.selected_text, self.selection) >= AA_TEXT
            }
            ContrastPart::FindMatches => {
                contrast_ratio(self.find_match, self.background) >= AA_NON_TEXT
            }
        }
    }
}

impl Default for EditorTheme {
    /// Returns the [Light](crate::themes::LIGHT) theme, the mockup's colors.
    ///
    /// # Returns
    ///
    /// The theme.
    fn default() -> Self {
        crate::themes::LIGHT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_follows_wcag() {
        assert!((contrast_ratio(Color::BLACK, Color::WHITE) - 21.0).abs() < 1e-9);
        assert_eq!(
            contrast_ratio(Color::BLACK, Color::WHITE),
            contrast_ratio(Color::WHITE, Color::BLACK)
        );
        // #767676 on white is the well-known lightest gray that passes AA.
        let gray = Color::RGB(0x76, 0x76, 0x76);

        assert!(contrast_ratio(gray, Color::WHITE) >= AA_TEXT);
        assert!(contrast_ratio(Color::RGB(0x77, 0x77, 0x77), Color::WHITE) < AA_TEXT);
    }

    #[test]
    fn shortfalls_name_the_parts_below_aa() {
        let theme = EditorTheme {
            text: Color::RGB(200, 200, 200),
            find_match: Color::RGB(250, 250, 250),
            ..crate::themes::HIGH_CONTRAST
        };

        assert!(crate::themes::HIGH_CONTRAST.meets_aa());
        // High contrast's background is black, so light gray text still passes.
        assert!(theme.meets_aa());

        // On white, the light gray text and the near-white outline fall short.
        let on_white = EditorTheme {
            background: Color::WHITE,
            ..theme
        };

        assert!(!on_white.meets_aa());
        assert_eq!(
            on_white.contrast_shortfalls(),
            vec![ContrastPart::Text, ContrastPart::FindMatches]
        );
    }

    #[test]
    fn default_is_light() {
        assert_eq!(EditorTheme::default(), crate::themes::LIGHT);
    }
}
