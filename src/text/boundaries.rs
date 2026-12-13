// Text Boundaries
// Pushrod
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! # Text boundaries
//!
//! Where a caret may stop, and where a word starts and ends, in text held as a slice of `char`s.
//! Every text widget uses these helpers, so they all step, delete and select the same way.
//!
//! A caret stops only between *user-perceived characters*: the extended grapheme clusters of
//! Unicode Standard Annex #29, found with the `unicode-segmentation` crate.  One cluster can be
//! several code points (`char`s):
//!
//! | Text | Code points | Clusters |
//! |---|---|---|
//! | `é` written as `e` + U+0301 | 2 | 1 |
//! | A family emoji (man, ZWJ, woman, ZWJ, girl) | 5 | 1 |
//! | A flag (two regional indicators) | 2 | 1 |
//! | A Hangul syllable written as separate jamo | 2 or 3 | 1 |
//!
//! Every position here is a `char` index into the slice (not a byte index), and every position
//! returned is a cluster boundary.  Word boundaries follow the same annex's word rules, so a word
//! never ends inside a cluster.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::text::boundaries;
//!
//! // "e" + combining acute accent, then "x".
//! let text: Vec<char> = "e\u{301}x".chars().collect();
//!
//! assert_eq!(boundaries::cluster_count(&text), 2);
//! assert_eq!(boundaries::next_boundary(&text, 0), 2);
//! assert_eq!(boundaries::prev_boundary(&text, 3), 2);
//! assert_eq!(boundaries::floor_boundary(&text, 1), 0);
//! ```

use unicode_segmentation::UnicodeSegmentation;

/// What Backspace removes when nothing is selected.  Set it on a field with
/// `TextField::backspace_by`.
///
/// Every platform's Delete (forward delete) and the arrow keys work by whole cluster.  Some
/// platforms delete one code point at a time with Backspace in a few scripts, so a typed accent
/// can be taken back without retyping its letter; `CodePoint` does that where an application
/// wants it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum BackspaceUnit {
    /// Remove the whole user-perceived character before the caret (the default).
    #[default]
    Cluster,
    /// Remove only the last code point before the caret, such as an accent typed after its
    /// letter.  The caret then moves to the nearest cluster boundary at or after it.
    CodePoint,
}

impl BackspaceUnit {
    /// Returns the setting's name, as a `backspace_by` property holds it.
    ///
    /// # Returns
    ///
    /// `"cluster"` or `"code_point"`.
    pub fn name(self) -> &'static str {
        match self {
            BackspaceUnit::Cluster => "cluster",
            BackspaceUnit::CodePoint => "code_point",
        }
    }

    /// Finds the setting with a name.
    ///
    /// # Arguments
    ///
    /// * `name` - `"cluster"` or `"code_point"`.
    ///
    /// # Returns
    ///
    /// The setting, or `None` for any other name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "cluster" => Some(BackspaceUnit::Cluster),
            "code_point" => Some(BackspaceUnit::CodePoint),
            _ => None,
        }
    }
}

/// Returns every cluster boundary in the text, in order.
///
/// # Arguments
///
/// * `chars` - The text.
///
/// # Returns
///
/// The `char` index of each boundary, always starting with `0` and ending with `chars.len()`
/// (one entry, `0`, for empty text).
pub fn cluster_boundaries(chars: &[char]) -> Vec<usize> {
    let text: String = chars.iter().collect();
    let mut stops = Vec::with_capacity(chars.len() + 1);
    let mut at = 0;

    stops.push(0);

    for cluster in text.graphemes(true) {
        at += cluster.chars().count();
        stops.push(at);
    }

    stops
}

/// Returns whether a position is a cluster boundary.
///
/// # Arguments
///
/// * `chars` - The text.
/// * `at` - The `char` index.
///
/// # Returns
///
/// `true` if a caret may stop at `at`; `false` inside a cluster or past the end.
pub fn is_boundary(chars: &[char], at: usize) -> bool {
    cluster_boundaries(chars).binary_search(&at).is_ok()
}

/// Returns the number of user-perceived characters (clusters) in the text.
///
/// # Arguments
///
/// * `chars` - The text.
///
/// # Returns
///
/// The cluster count; `0` for empty text.
pub fn cluster_count(chars: &[char]) -> usize {
    cluster_boundaries(chars).len() - 1
}

/// Returns the end of the first `count` clusters: where to cut the text to keep that many.
///
/// # Arguments
///
/// * `chars` - The text.
/// * `count` - How many clusters to keep.
///
/// # Returns
///
/// The `char` index after the `count`th cluster, or `chars.len()` if the text has no more than
/// `count` clusters.
pub fn cluster_prefix(chars: &[char], count: usize) -> usize {
    cluster_boundaries(chars)
        .get(count)
        .copied()
        .unwrap_or(chars.len())
}

/// Returns the boundary before a position: where Left and Backspace go.
///
/// # Arguments
///
/// * `chars` - The text.
/// * `at` - The `char` index to step back from; past the end counts as the end.
///
/// # Returns
///
/// The last boundary before `at`, or `0` at the start.
pub fn prev_boundary(chars: &[char], at: usize) -> usize {
    cluster_boundaries(chars)
        .into_iter()
        .rev()
        .find(|&b| b < at)
        .unwrap_or(0)
}

/// Returns the boundary after a position: where Right and Delete go.
///
/// # Arguments
///
/// * `chars` - The text.
/// * `at` - The `char` index to step forward from.
///
/// # Returns
///
/// The first boundary after `at`, or `chars.len()` at the end.
pub fn next_boundary(chars: &[char], at: usize) -> usize {
    cluster_boundaries(chars)
        .into_iter()
        .find(|&b| b > at)
        .unwrap_or(chars.len())
}

/// Snaps a position back to a boundary: the start of the cluster it is inside.
///
/// # Arguments
///
/// * `chars` - The text.
/// * `at` - The `char` index; past the end counts as the end.
///
/// # Returns
///
/// `at` if it is a boundary, otherwise the last boundary before it.
pub fn floor_boundary(chars: &[char], at: usize) -> usize {
    let at = at.min(chars.len());

    cluster_boundaries(chars)
        .into_iter()
        .rev()
        .find(|&b| b <= at)
        .unwrap_or(0)
}

/// Snaps a position forward to a boundary: the end of the cluster it is inside.
///
/// # Arguments
///
/// * `chars` - The text.
/// * `at` - The `char` index; past the end counts as the end.
///
/// # Returns
///
/// `at` if it is a boundary, otherwise the first boundary after it.
pub fn ceil_boundary(chars: &[char], at: usize) -> usize {
    let at = at.min(chars.len());

    cluster_boundaries(chars)
        .into_iter()
        .find(|&b| b >= at)
        .unwrap_or(chars.len())
}

/// One piece of the text between two word boundaries.
#[derive(Debug, Clone, Copy)]
struct Segment {
    /// The `char` index of its first character.
    start: usize,
    /// The `char` index after its last character.
    end: usize,
    /// Whether it is a word (has a letter or digit), not spaces or punctuation.
    word: bool,
}

/// Splits the text at its word boundaries.
fn segments(chars: &[char]) -> Vec<Segment> {
    let text: String = chars.iter().collect();
    let mut at = 0;

    text.split_word_bounds()
        .map(|piece| {
            let start = at;

            at += piece.chars().count();

            Segment {
                start,
                end: at,
                word: piece.chars().any(char::is_alphanumeric),
            }
        })
        .collect()
}

/// Returns the start of the word before a position: where a word-left move or a word-back delete
/// goes.  Spaces and punctuation just before the position are skipped first.
///
/// # Arguments
///
/// * `chars` - The text.
/// * `from` - The `char` index to start from.
///
/// # Returns
///
/// The start of the word, or `0` if there is no word before `from`.
pub fn word_before(chars: &[char], from: usize) -> usize {
    let from = from.min(chars.len());
    let mut at = from;

    for segment in segments(chars).iter().rev().filter(|s| s.start < from) {
        at = segment.start;

        if segment.word {
            break;
        }
    }

    at
}

/// Returns the end of the word after a position: where a word-right move or a word-forward
/// delete goes.  Spaces and punctuation just after the position are skipped first.
///
/// # Arguments
///
/// * `chars` - The text.
/// * `from` - The `char` index to start from.
///
/// # Returns
///
/// The end of the word, or `chars.len()` if there is no word after `from`.
pub fn word_after(chars: &[char], from: usize) -> usize {
    let from = from.min(chars.len());
    let mut at = from;

    for segment in segments(chars).iter().filter(|s| s.end > from) {
        at = segment.end;

        if segment.word {
            break;
        }
    }

    at
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    /// The table's rows: a combining accent, a ZWJ family, a flag, and Hangul jamo.
    const CLUSTERS: [&str; 4] = [
        "e\u{301}",
        "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}",
        "\u{1F1EF}\u{1F1F5}",
        "\u{1100}\u{1161}\u{11A8}",
    ];

    #[test]
    fn each_row_is_one_cluster() {
        for cluster in CLUSTERS {
            let text = chars(&format!("a{cluster}b"));
            let len = cluster.chars().count();

            assert_eq!(cluster_count(&text), 3, "{cluster:?}");
            assert_eq!(next_boundary(&text, 1), 1 + len);
            assert_eq!(prev_boundary(&text, 1 + len), 1);
            assert_eq!(cluster_boundaries(&text), vec![0, 1, 1 + len, 2 + len]);

            for inside in 2..1 + len {
                assert!(!is_boundary(&text, inside));
                assert_eq!(floor_boundary(&text, inside), 1);
                assert_eq!(ceil_boundary(&text, inside), 1 + len);
            }
        }
    }

    #[test]
    fn ends_and_empty_text() {
        assert_eq!(cluster_boundaries(&[]), vec![0]);
        assert_eq!(cluster_count(&[]), 0);
        assert_eq!(prev_boundary(&[], 0), 0);
        assert_eq!(next_boundary(&[], 0), 0);
        assert_eq!(floor_boundary(&[], 5), 0);
        assert_eq!(ceil_boundary(&[], 5), 0);

        let text = chars("ab");

        assert_eq!(prev_boundary(&text, 0), 0);
        assert_eq!(next_boundary(&text, 2), 2);
        assert_eq!(floor_boundary(&text, 9), 2);
        assert!(!is_boundary(&text, 3));
    }

    #[test]
    fn cluster_prefix_keeps_whole_clusters() {
        let text = chars(&CLUSTERS.concat());

        assert_eq!(cluster_prefix(&text, 0), 0);
        assert_eq!(cluster_prefix(&text, 1), 2);
        assert_eq!(cluster_prefix(&text, 2), 7);
        assert_eq!(cluster_prefix(&text, 9), text.len());
    }

    #[test]
    fn words_follow_word_bounds() {
        let text = chars("can't stop, 3.14 now");

        assert_eq!(word_after(&text, 0), 5);
        assert_eq!(word_after(&text, 5), 10);
        assert_eq!(word_after(&text, 10), 16);
        assert_eq!(word_before(&text, 20), 17);
        assert_eq!(word_before(&text, 17), 12);
        assert_eq!(word_before(&text, 12), 6);
        assert_eq!(word_before(&text, 3), 0);
        assert_eq!(word_after(&text, 18), 20);
    }

    #[test]
    fn words_never_split_a_cluster() {
        let text = chars("cafe\u{301} \u{1F1EF}\u{1F1F5} ok");

        assert_eq!(word_after(&text, 0), 5);
        assert_eq!(word_before(&text, 5), 0);

        for at in 0..=text.len() {
            assert!(is_boundary(&text, word_before(&text, at)));
            assert!(is_boundary(&text, word_after(&text, at)));
        }
    }

    #[test]
    fn backspace_unit_names() {
        for unit in [BackspaceUnit::Cluster, BackspaceUnit::CodePoint] {
            assert_eq!(BackspaceUnit::from_name(unit.name()), Some(unit));
        }

        assert_eq!(BackspaceUnit::from_name("word"), None);
        assert_eq!(BackspaceUnit::default(), BackspaceUnit::Cluster);
    }
}
