//! Finding text in a [`Document`]: the matches of a search, the current one, and stepping
//! through them with wrap-around.
//!
//! The search runs on the rope one line at a time, so it never copies the whole document, and
//! it stops after [`MAX_MATCHES`] so a one-letter search of a huge file stays quick. A search
//! text is one line: it never matches across a line ending.
//!
//! ```
//! use chassis_code_editor::{Document, FindOptions, FindState};
//!
//! let document = Document::from_text("let name = name_of(Name);\nname");
//! let mut find = FindState::new();
//!
//! find.set_options(FindOptions { match_case: true, whole_word: true });
//! find.search(&document, "name", 0);
//! assert_eq!(find.match_count(), 2);
//! assert_eq!(find.label(), "1 of 2");
//!
//! // Stepping wraps around the document.
//! find.select_next();
//! assert_eq!(find.current_match(), Some(26..30));
//! find.select_next();
//! assert_eq!(find.current_match(), Some(4..8));
//! ```

use std::ops::Range;

use crate::buffer::Document;

/// The most matches a search keeps.
pub const MAX_MATCHES: usize = 10_000;

/// The options of a search.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FindOptions {
    /// Match upper and lower case exactly. Off, `a` finds `A` (simple, per-character case
    /// folding).
    pub match_case: bool,
    /// Match only whole words: the match is not next to a letter, a digit, or `_`.
    pub whole_word: bool,
}

/// The state of a find: the search text, its options, its matches, and the current match.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FindState {
    query: String,
    options: FindOptions,
    matches: Vec<Range<usize>>,
    current: Option<usize>,
}

impl FindState {
    /// Creates a find with no search text.
    ///
    /// # Returns
    ///
    /// The empty find.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the search text.
    ///
    /// # Returns
    ///
    /// The text last searched for.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Returns the options.
    ///
    /// # Returns
    ///
    /// The [`FindOptions`].
    pub fn options(&self) -> FindOptions {
        self.options
    }

    /// Sets the options; search again for them to take effect.
    ///
    /// # Arguments
    ///
    /// * `options` - The new options.
    pub fn set_options(&mut self, options: FindOptions) {
        self.options = options;
    }

    /// Searches a document and makes the first match at or after a place the current one.
    ///
    /// # Arguments
    ///
    /// * `document` - The text to search.
    /// * `query` - The search text; empty finds nothing.
    /// * `from` - The byte offset to start from; the search wraps to the first match if none
    ///   lies at or after it.
    pub fn search(&mut self, document: &Document, query: &str, from: usize) {
        self.query = query.to_string();
        self.refresh(document, from);
    }

    /// Searches again with the same text and options, for when the document changed.
    ///
    /// # Arguments
    ///
    /// * `document` - The text to search.
    /// * `from` - The byte offset to start from, as for [`FindState::search`].
    pub fn refresh(&mut self, document: &Document, from: usize) {
        self.matches = find_all(document, &self.query, self.options);
        self.current = if self.matches.is_empty() {
            None
        } else {
            Some(
                self.matches
                    .iter()
                    .position(|found| found.start >= from)
                    .unwrap_or(0),
            )
        };
    }

    /// Forgets the search text and the matches.
    pub fn clear(&mut self) {
        self.query.clear();
        self.matches.clear();
        self.current = None;
    }

    /// Returns the matches.
    ///
    /// # Returns
    ///
    /// The byte ranges, in order.
    pub fn matches(&self) -> &[Range<usize>] {
        &self.matches
    }

    /// Returns how many matches there are.
    ///
    /// # Returns
    ///
    /// The count, at most [`MAX_MATCHES`].
    pub fn match_count(&self) -> usize {
        self.matches.len()
    }

    /// Returns the current match.
    ///
    /// # Returns
    ///
    /// Its byte range, or `None` when there is no match.
    pub fn current_match(&self) -> Option<Range<usize>> {
        self.current.and_then(|n| self.matches.get(n).cloned())
    }

    /// Returns the position of the current match.
    ///
    /// # Returns
    ///
    /// Its index among the matches, from zero.
    pub fn current_index(&self) -> Option<usize> {
        self.current
    }

    /// Makes the next match the current one, wrapping from the last to the first.
    ///
    /// # Returns
    ///
    /// The new current match, or `None` when there are no matches.
    pub fn select_next(&mut self) -> Option<Range<usize>> {
        self.step(1)
    }

    /// Makes the previous match the current one, wrapping from the first to the last.
    ///
    /// # Returns
    ///
    /// The new current match, or `None` when there are no matches.
    pub fn select_previous(&mut self) -> Option<Range<usize>> {
        self.step(self.matches.len().saturating_sub(1))
    }

    /// Moves the current match forward, wrapping.
    ///
    /// # Arguments
    ///
    /// * `by` - How many matches forward.
    ///
    /// # Returns
    ///
    /// The new current match.
    fn step(&mut self, by: usize) -> Option<Range<usize>> {
        let count = self.matches.len();

        if count == 0 {
            return None;
        }

        self.current = Some((self.current.unwrap_or(0) + by) % count);
        self.current_match()
    }

    /// Makes the match at or after an offset the current one, if there is one there.
    ///
    /// # Arguments
    ///
    /// * `range` - A byte range; if it is exactly a match, that match becomes current.
    pub fn select_match(&mut self, range: &Range<usize>) {
        if let Some(n) = self.matches.iter().position(|found| found == range) {
            self.current = Some(n);
        }
    }

    /// Returns the text of the match count: `"1 of 4"`, or `"No results"` for a search text
    /// with no match, or empty for no search text.
    ///
    /// # Returns
    ///
    /// The label.
    pub fn label(&self) -> String {
        match (self.current, self.matches.len()) {
            _ if self.query.is_empty() => String::new(),
            (Some(n), count) => format!("{} of {count}", n + 1),
            (None, _) => "No results".to_string(),
        }
    }
}

/// Returns whether a character is part of a word: a letter, a digit, or `_`.
///
/// # Arguments
///
/// * `c` - The character.
///
/// # Returns
///
/// `true` for a word character.
fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Folds a character for a search that ignores case.
///
/// # Arguments
///
/// * `c` - The character.
/// * `match_case` - Whether case matters.
///
/// # Returns
///
/// The character itself, or its lower case form.
fn fold(c: char, match_case: bool) -> char {
    if match_case {
        c
    } else {
        c.to_lowercase().next().unwrap_or(c)
    }
}

/// Finds every match of a search text in a document, without overlaps.
///
/// # Arguments
///
/// * `document` - The text to search.
/// * `query` - The search text; empty, or holding a line ending, finds nothing.
/// * `options` - Match case and whole word.
///
/// # Returns
///
/// The byte ranges, in order, at most [`MAX_MATCHES`].
pub fn find_all(document: &Document, query: &str, options: FindOptions) -> Vec<Range<usize>> {
    let needle: Vec<char> = query.chars().map(|c| fold(c, options.match_case)).collect();
    let mut found = Vec::new();

    if needle.is_empty() || query.contains(['\n', '\r']) {
        return found;
    }

    for line in 0..document.line_count() {
        let text = document.line(line);
        let start = document.line_start(line);
        let chars: Vec<(usize, char)> = text.char_indices().collect();
        let mut at = 0;

        while at + needle.len() <= chars.len() {
            let same = chars[at..at + needle.len()]
                .iter()
                .zip(&needle)
                .all(|((_, c), n)| fold(*c, options.match_case) == *n);
            let end = at + needle.len();
            let whole = !options.whole_word
                || (at == 0 || !is_word(chars[at - 1].1))
                    && (end == chars.len() || !is_word(chars[end].1));

            if same && whole {
                let to = chars.get(end).map_or(text.len(), |(byte, _)| *byte);

                found.push(start + chars[at].0..start + to);

                if found.len() >= MAX_MATCHES {
                    return found;
                }

                at = end;
            } else {
                at += 1;
            }
        }
    }

    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(text: &str, query: &str, match_case: bool, whole_word: bool) -> Vec<Range<usize>> {
        find_all(
            &Document::from_text(text),
            query,
            FindOptions {
                match_case,
                whole_word,
            },
        )
    }

    #[test]
    fn finds_every_match_across_lines() {
        assert_eq!(all("ab ab\nab", "ab", false, false), [0..2, 3..5, 6..8]);
    }

    #[test]
    fn empty_and_multiline_queries_find_nothing() {
        assert!(all("abc", "", false, false).is_empty());
        assert!(all("a\nb", "a\nb", false, false).is_empty());
    }

    #[test]
    fn case_is_ignored_unless_asked() {
        assert_eq!(all("Name name NAME", "name", false, false).len(), 3);
        assert_eq!(all("Name name NAME", "name", true, false).len(), 1);
        assert_eq!(all("Name name NAME", "name", true, false)[0], 5..9);
    }

    #[test]
    fn whole_word_skips_parts_of_words() {
        let text = "name names _name name_x (name)";

        assert_eq!(all(text, "name", true, false).len(), 5);
        assert_eq!(all(text, "name", true, true), [0..4, 25..29]);
    }

    #[test]
    fn offsets_are_bytes_with_multibyte_text() {
        assert_eq!(all("héllo héllo", "llo", false, false), [3..6, 10..13]);
        assert_eq!(all("ÉCOLE école", "école", false, false), [0..6, 7..13]);
    }

    #[test]
    fn matches_do_not_overlap() {
        assert_eq!(all("aaaa", "aa", false, false), [0..2, 2..4]);
    }

    #[test]
    fn the_search_stops_at_the_limit() {
        let text = "a".repeat(MAX_MATCHES + 50);

        assert_eq!(all(&text, "a", false, false).len(), MAX_MATCHES);
    }

    #[test]
    fn search_picks_the_first_match_from_the_caret_and_wraps() {
        let document = Document::from_text("x ab ab");
        let mut find = FindState::new();

        find.search(&document, "ab", 3);
        assert_eq!(find.current_match(), Some(5..7));
        find.search(&document, "ab", 6);
        assert_eq!(find.current_match(), Some(2..4));
    }

    #[test]
    fn stepping_wraps_in_both_directions() {
        let document = Document::from_text("ab ab ab");
        let mut find = FindState::new();

        find.search(&document, "ab", 0);
        assert_eq!(find.select_previous(), Some(6..8));
        assert_eq!(find.select_next(), Some(0..2));
        assert_eq!(find.select_next(), Some(3..5));
        assert_eq!(find.label(), "2 of 3");
    }

    #[test]
    fn labels() {
        let document = Document::from_text("abc");
        let mut find = FindState::new();

        assert_eq!(find.label(), "");
        find.search(&document, "zz", 0);
        assert_eq!(find.label(), "No results");
        assert_eq!(find.select_next(), None);
        assert_eq!(find.select_previous(), None);
        find.clear();
        assert_eq!(find.label(), "");
    }

    #[test]
    fn select_match_follows_an_exact_range() {
        let document = Document::from_text("ab ab");
        let mut find = FindState::new();

        find.search(&document, "ab", 0);
        find.select_match(&(3..5));
        assert_eq!(find.current_index(), Some(1));
        find.select_match(&(0..1));
        assert_eq!(find.current_index(), Some(1));
    }
}
