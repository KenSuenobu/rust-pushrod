//! Auto-indent and bracket matching.
//!
//! These are the rules the editing core follows when the user presses Return or types a closing
//! bracket, and how the bracket next to the caret is paired with its partner. They are plain
//! functions of the text, so they are tested without a window.
//!
//! - **Return** ([`new_line`]) starts the new line with the indentation of the current one, one
//!   [`IndentUnit`] deeper after an opening bracket. Between a bracket and its closing partner
//!   (`{|}`) the closing bracket moves to a line of its own, and the caret waits between them.
//! - **A closing bracket** typed on a line that holds only indentation ([`close_bracket`])
//!   outdents the line by one unit.
//! - **Bracket matching** ([`match_bracket`]) pairs the bracket before or after the caret with
//!   its partner. Brackets inside strings and comments never count: the caller says which
//!   offsets are code (the highlighter answers from its parse tree; see
//!   [`Highlighter::is_code`](crate::Highlighter::is_code)).
//!
//! ```
//! use chassis_code_editor::{Command, EditorState, IndentUnit, Movement};
//!
//! let mut editor = EditorState::from_text("fn main() {");
//! editor.set_indent_unit(IndentUnit::Spaces(4));
//! editor.execute(Command::Move(Movement::DocumentEnd));
//! editor.execute(Command::NewLine);
//! assert_eq!(editor.document().text(), "fn main() {\n    ");
//!
//! editor.execute(Command::Type("}".into()));
//! assert_eq!(editor.document().text(), "fn main() {\n}");
//! ```

use crate::buffer::Document;
use crate::transaction::Transaction;
use std::ops::Range;

/// The width of the default indent unit, in spaces.
pub const DEFAULT_INDENT_WIDTH: usize = 4;

/// The most text, in bytes, searched for a bracket's partner: a bracket whose partner is farther
/// away than this is left unmatched, so matching never stalls on a huge file.
pub const MAX_BRACKET_SCAN: usize = 64 * 1024;

/// What one level of indentation is, for a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IndentUnit {
    /// This many spaces (at least one).
    Spaces(usize),
    /// One tab character.
    Tab,
}

impl Default for IndentUnit {
    /// Returns the default unit.
    ///
    /// # Returns
    ///
    /// [`DEFAULT_INDENT_WIDTH`] spaces.
    fn default() -> Self {
        Self::Spaces(DEFAULT_INDENT_WIDTH)
    }
}

impl IndentUnit {
    /// Returns the text of one level.
    ///
    /// # Returns
    ///
    /// The spaces, or `"\t"`.
    pub fn text(&self) -> String {
        match self {
            Self::Spaces(width) => " ".repeat((*width).max(1)),
            Self::Tab => "\t".to_string(),
        }
    }

    /// Returns how many columns one level is.
    ///
    /// # Arguments
    ///
    /// * `tab_width` - The columns a tab stands for.
    ///
    /// # Returns
    ///
    /// The width of the spaces, or `tab_width` for a tab (at least one).
    pub fn columns(&self, tab_width: usize) -> usize {
        match self {
            Self::Spaces(width) => (*width).max(1),
            Self::Tab => tab_width.max(1),
        }
    }
}

/// Returns the closing bracket of an opening one.
///
/// # Arguments
///
/// * `open` - A character.
///
/// # Returns
///
/// The partner of `(`, `[`, or `{`; `None` for any other character.
fn closer(open: char) -> Option<char> {
    match open {
        '(' => Some(')'),
        '[' => Some(']'),
        '{' => Some('}'),
        _ => None,
    }
}

/// Returns the opening bracket of a closing one.
///
/// # Arguments
///
/// * `close` - A character.
///
/// # Returns
///
/// The partner of `)`, `]`, or `}`; `None` for any other character.
fn opener(close: char) -> Option<char> {
    match close {
        ')' => Some('('),
        ']' => Some('['),
        '}' => Some('{'),
        _ => None,
    }
}

/// Returns the indentation a line starts with.
///
/// # Arguments
///
/// * `text` - The text of a line, or the start of one.
///
/// # Returns
///
/// The leading spaces and tabs.
fn leading_whitespace(text: &str) -> &str {
    let end = text
        .find(|c: char| c != ' ' && c != '\t')
        .unwrap_or(text.len());

    &text[..end]
}

/// Builds what Return does.
///
/// The new line gets the indentation of the line the selection starts on (only as far as the
/// selection starts: Return in the middle of the indentation keeps the part before it), and one
/// more `unit` when the text before the selection ends in an opening bracket that is code. When
/// the closing partner follows the selection directly, it moves to its own line at the original
/// indentation and the caret ends between the two.
///
/// # Arguments
///
/// * `document` - The text.
/// * `selection` - The byte range Return replaces; empty for a plain Return.
/// * `unit` - What one level of indentation is.
/// * `is_code` - Says whether a byte offset is code (not inside a string or a comment).
///
/// # Returns
///
/// The transaction, and the caret's offset in the text after it is applied.
pub fn new_line(
    document: &Document,
    selection: Range<usize>,
    unit: IndentUnit,
    is_code: &mut dyn FnMut(usize) -> bool,
) -> (Transaction, usize) {
    let line = document.line_of(selection.start);
    let line_start = document.line_start(line);
    let before = document
        .slice(line_start..selection.start)
        .unwrap_or_default();
    let base = leading_whitespace(&before).to_string();
    let trimmed = before.trim_end_matches([' ', '\t']);
    let opened = trimmed
        .chars()
        .next_back()
        .and_then(|bracket| closer(bracket).map(|partner| (bracket, partner)))
        .filter(|_| is_code(line_start + trimmed.len() - 1));

    let unit_text = unit.text();
    let mut text = format!("\n{base}");
    let mut caret_in_text = text.len();

    if let Some((_, partner)) = opened {
        text.push_str(&unit_text);
        caret_in_text = text.len();

        let after = document
            .slice(selection.end..document.next_grapheme(selection.end))
            .unwrap_or_default();

        if after.starts_with(partner) && is_code(selection.end) {
            text.push('\n');
            text.push_str(&base);
        }
    }

    let caret = selection.start + caret_in_text;

    (Transaction::new().replace(selection, text), caret)
}

/// Builds what typing a closing bracket does on a line of only indentation: the bracket goes
/// in and the line is outdented by one level.
///
/// # Arguments
///
/// * `document` - The text.
/// * `caret` - Where the bracket is typed.
/// * `bracket` - The typed character.
/// * `unit` - What one level of indentation is.
///
/// # Returns
///
/// The transaction and the caret's offset after it, or `None` when `bracket` is not a closing
/// bracket or the text before the caret on its line is not indentation alone (typing then
/// inserts the bracket as it is).
pub fn close_bracket(
    document: &Document,
    caret: usize,
    bracket: char,
    unit: IndentUnit,
) -> Option<(Transaction, usize)> {
    opener(bracket)?;

    let line_start = document.line_start(document.line_of(caret));
    let before = document.slice(line_start..caret).ok()?;

    if before.is_empty() || before.chars().any(|c| c != ' ' && c != '\t') {
        return None;
    }

    let remove = if before.ends_with('\t') {
        1
    } else {
        let spaces = before.len() - before.trim_end_matches(' ').len();

        match unit {
            IndentUnit::Spaces(width) => spaces.min(width.max(1)),
            IndentUnit::Tab => spaces.min(DEFAULT_INDENT_WIDTH),
        }
    };

    Some((
        Transaction::new().replace(caret - remove..caret, bracket.to_string()),
        caret - remove + bracket.len_utf8(),
    ))
}

/// Pairs the bracket next to the caret with its partner.
///
/// The bracket just before the caret is tried first, then the one just after it. Only brackets of
/// the same kind are counted while searching (so `(` skips over `{}`), nested ones are stepped
/// over, and brackets that are not code are ignored, as is a bracket whose partner is more than
/// [`MAX_BRACKET_SCAN`] bytes away.
///
/// # Arguments
///
/// * `document` - The text.
/// * `caret` - The caret's byte offset.
/// * `is_code` - Says whether a byte offset is code (not inside a string or a comment).
///
/// # Returns
///
/// The offsets of the bracket next to the caret and of its partner, in that order, or `None`
/// when the caret is not next to a bracket that has a partner.
pub fn match_bracket(
    document: &Document,
    caret: usize,
    is_code: &mut dyn FnMut(usize) -> bool,
) -> Option<(usize, usize)> {
    let caret = caret.min(document.len());
    let before = document.prev_grapheme(caret);
    let after = document.next_grapheme(caret);
    let candidates = [(before, caret), (caret, after)];

    candidates.into_iter().find_map(|(from, to)| {
        if from >= to {
            return None;
        }

        let text = document.slice(from..to).ok()?;
        let mut chars = text.chars();
        let bracket = chars.next().filter(|_| chars.next().is_none())?;

        if (closer(bracket).is_none() && opener(bracket).is_none()) || !is_code(from) {
            return None;
        }

        partner_of(document, from, bracket, is_code).map(|partner| (from, partner))
    })
}

/// Finds the partner of the bracket at an offset.
///
/// # Arguments
///
/// * `document` - The text.
/// * `at` - The offset of the bracket.
/// * `bracket` - The bracket there.
/// * `is_code` - Says whether a byte offset is code.
///
/// # Returns
///
/// The partner's offset, or `None` when there is none within [`MAX_BRACKET_SCAN`] bytes.
fn partner_of(
    document: &Document,
    at: usize,
    bracket: char,
    is_code: &mut dyn FnMut(usize) -> bool,
) -> Option<usize> {
    let mut depth = 1usize;

    if let Some(partner) = closer(bracket) {
        let start = at + 1;
        let end = document.snap((start + MAX_BRACKET_SCAN).min(document.len()));
        let text = document.slice(start..end).ok()?;

        for (index, c) in text.char_indices() {
            if (c == bracket || c == partner) && is_code(start + index) {
                depth = if c == bracket { depth + 1 } else { depth - 1 };

                if depth == 0 {
                    return Some(start + index);
                }
            }
        }
    } else {
        let partner = opener(bracket)?;
        let start = document.snap(at.saturating_sub(MAX_BRACKET_SCAN));
        let text = document.slice(start..at).ok()?;

        for (index, c) in text.char_indices().rev() {
            if (c == bracket || c == partner) && is_code(start + index) {
                depth = if c == bracket { depth + 1 } else { depth - 1 };

                if depth == 0 {
                    return Some(start + index);
                }
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn always(_: usize) -> bool {
        true
    }

    #[test]
    fn unit_text_and_columns() {
        assert_eq!(IndentUnit::Spaces(2).text(), "  ");
        assert_eq!(IndentUnit::Spaces(0).text(), " ");
        assert_eq!(IndentUnit::Tab.text(), "\t");
        assert_eq!(IndentUnit::Tab.columns(8), 8);
        assert_eq!(IndentUnit::Spaces(3).columns(8), 3);
    }

    #[test]
    fn return_keeps_indentation_and_indents_after_a_bracket() {
        let document = Document::from_text("    if x {");
        let (transaction, caret) = new_line(&document, 10..10, IndentUnit::default(), &mut always);
        let mut after = document.clone();

        after.apply(&transaction).unwrap();
        assert_eq!(after.text(), "    if x {\n        ");
        assert_eq!(caret, after.len());
    }

    #[test]
    fn return_between_brackets_splits_them() {
        let document = Document::from_text("  f({})");
        let (transaction, caret) = new_line(&document, 5..5, IndentUnit::Spaces(2), &mut always);
        let mut after = document.clone();

        after.apply(&transaction).unwrap();
        assert_eq!(after.text(), "  f({\n    \n  })");
        assert_eq!(caret, 10);
    }

    #[test]
    fn matching_skips_other_kinds_and_nesting() {
        let document = Document::from_text("a(b{c}(d))e");

        assert_eq!(match_bracket(&document, 2, &mut always), Some((1, 9)));
        assert_eq!(match_bracket(&document, 10, &mut always), Some((9, 1)));
        assert_eq!(match_bracket(&document, 0, &mut always), None);
    }

    #[test]
    fn matching_ignores_what_is_not_code() {
        let document = Document::from_text("{ \"}\" }");
        let mut not_in_string = |at: usize| at != 3;

        assert_eq!(
            match_bracket(&document, 1, &mut not_in_string),
            Some((0, 6))
        );
        assert_eq!(match_bracket(&document, 1, &mut always), Some((0, 3)));
    }

    #[test]
    fn closing_bracket_outdents_only_a_blank_line() {
        let document = Document::from_text("    ");

        assert_eq!(
            close_bracket(&document, 4, '}', IndentUnit::default()).map(|(_, caret)| caret),
            Some(1)
        );
        assert!(close_bracket(&Document::from_text("x "), 2, '}', IndentUnit::default()).is_none());
        assert!(close_bracket(&document, 4, 'x', IndentUnit::default()).is_none());
        assert!(close_bracket(&Document::new(), 0, '}', IndentUnit::default()).is_none());
    }
}
