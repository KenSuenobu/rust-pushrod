// Diff View: text comparison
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

//! The text comparison behind the diff view: Myers's algorithm over the lines, then over the
//! words of each changed line.

use std::ops::Range;

use super::{Change, LineDiff};

/// The most edits Myers's search looks for.  Two texts further apart than this are shown as every
/// differing line removed and every new one added, so a huge, unrelated pair of texts can't take
/// unbounded time or memory.
const MAX_EDITS: usize = 2_000;

/// One step of an edit script.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Op {
    /// The item is in both sequences.
    Equal,
    /// The item is only in the first sequence.
    Delete,
    /// The item is only in the second sequence.
    Insert,
}

/// Finds the shortest edit script that turns one sequence into another, with Myers's O(ND)
/// algorithm.  The common start and end are taken off first, so the search only covers what
/// differs.
///
/// # Arguments
///
/// * `a` - The first (old) sequence.
/// * `b` - The second (new) sequence.
///
/// # Returns
///
/// The steps, in order: each `Equal` and `Delete` uses one item of `a`, each `Equal` and `Insert`
/// one item of `b`.
pub(super) fn edit_script<T: PartialEq>(a: &[T], b: &[T]) -> Vec<Op> {
    let prefix = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let suffix = a[prefix..]
        .iter()
        .rev()
        .zip(b[prefix..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let mut ops = vec![Op::Equal; prefix];

    ops.extend(middle(
        &a[prefix..a.len() - suffix],
        &b[prefix..b.len() - suffix],
    ));
    ops.extend(std::iter::repeat_n(Op::Equal, suffix));
    ops
}

/// Runs Myers's search over two sequences that share no start or end.
///
/// # Arguments
///
/// * `a` - The first sequence.
/// * `b` - The second sequence.
///
/// # Returns
///
/// The edit script; every item deleted then every item inserted when the two are more than
/// [`MAX_EDITS`] apart.
fn middle<T: PartialEq>(a: &[T], b: &[T]) -> Vec<Op> {
    let (n, m) = (a.len() as isize, b.len() as isize);
    let everything = || {
        let mut ops = vec![Op::Delete; a.len()];

        ops.extend(std::iter::repeat_n(Op::Insert, b.len()));
        ops
    };

    if n == 0 || m == 0 {
        return everything();
    }

    let limit = (a.len() + b.len()).min(MAX_EDITS) as isize;
    let offset = limit + 1;
    let mut v = vec![0isize; 2 * limit as usize + 3];
    // `trace[d]` holds `v` for the diagonals -d..=d as it was before round `d`.
    let mut trace: Vec<Vec<isize>> = Vec::new();

    for d in 0..=limit {
        trace.push(v[(offset - d) as usize..=(offset + d) as usize].to_vec());

        for k in (-d..=d).step_by(2) {
            let at = |k: isize| v[(offset + k) as usize];
            let mut x = if k == -d || (k != d && at(k - 1) < at(k + 1)) {
                at(k + 1)
            } else {
                at(k - 1) + 1
            };
            let mut y = x - k;

            while x < n && y < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }

            v[(offset + k) as usize] = x;

            if x >= n && y >= m {
                return backtrack(&trace, n, m);
            }
        }
    }

    everything()
}

/// Walks the search's trace back from the end of both sequences to the start.
///
/// # Arguments
///
/// * `trace` - The diagonals' furthest points before each round, as [`middle`] kept them.
/// * `n` - The length of the first sequence.
/// * `m` - The length of the second sequence.
///
/// # Returns
///
/// The edit script, in order.
fn backtrack(trace: &[Vec<isize>], n: isize, m: isize) -> Vec<Op> {
    let mut ops = Vec::new();
    let (mut x, mut y) = (n, m);

    for (d, v) in trace.iter().enumerate().rev() {
        let d = d as isize;
        let at = |k: isize| v[(k + d) as usize];
        let k = x - y;

        if d == 0 {
            ops.extend(std::iter::repeat_n(Op::Equal, x as usize));
            break;
        }

        let previous = if k == -d || (k != d && at(k - 1) < at(k + 1)) {
            k + 1
        } else {
            k - 1
        };
        let px = at(previous);
        let py = px - previous;

        while x > px && y > py {
            ops.push(Op::Equal);
            x -= 1;
            y -= 1;
        }

        ops.push(if x == px { Op::Insert } else { Op::Delete });
        x = px;
        y = py;
    }

    ops.reverse();
    ops
}

/// Splits a line into the words a changed line is compared by: runs of letters, digits, and
/// underscores, runs of white space, and each other character on its own.
///
/// # Arguments
///
/// * `line` - The line.
///
/// # Returns
///
/// The words' byte ranges, in order, covering the whole line.
pub(super) fn words(line: &str) -> Vec<Range<usize>> {
    #[derive(PartialEq)]
    enum Class {
        Word,
        Space,
        Other,
    }

    let class = |c: char| {
        if c.is_alphanumeric() || c == '_' {
            Class::Word
        } else if c.is_whitespace() {
            Class::Space
        } else {
            Class::Other
        }
    };
    let mut ranges: Vec<Range<usize>> = Vec::new();
    let mut previous: Option<Class> = None;

    for (at, c) in line.char_indices() {
        let this = class(c);
        let joins = this != Class::Other && previous.as_ref() == Some(&this);

        match ranges.last_mut() {
            Some(last) if joins => last.end = at + c.len_utf8(),
            _ => ranges.push(at..at + c.len_utf8()),
        }

        previous = Some(this);
    }

    ranges
}

/// Finds the words that differ between two versions of a line.
///
/// # Arguments
///
/// * `old` - The old line.
/// * `new` - The new line.
///
/// # Returns
///
/// The byte ranges of the old line's removed words and of the new line's added words; next
/// words are joined into one range.
pub(super) fn changed_words(old: &str, new: &str) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
    let (old_words, new_words) = (words(old), words(new));
    let a: Vec<&str> = old_words.iter().map(|r| &old[r.clone()]).collect();
    let b: Vec<&str> = new_words.iter().map(|r| &new[r.clone()]).collect();
    let (mut i, mut j) = (0, 0);
    let (mut removed, mut added) = (Vec::new(), Vec::new());

    for op in edit_script(&a, &b) {
        match op {
            Op::Equal => {
                i += 1;
                j += 1;
            }
            Op::Delete => {
                join(&mut removed, old_words[i].clone());
                i += 1;
            }
            Op::Insert => {
                join(&mut added, new_words[j].clone());
                j += 1;
            }
        }
    }

    (removed, added)
}

/// Adds a range to a list, joining it to the last one when they touch.
///
/// # Arguments
///
/// * `ranges` - The list.
/// * `range` - The range to add, after every range in the list.
fn join(ranges: &mut Vec<Range<usize>>, range: Range<usize>) {
    match ranges.last_mut() {
        Some(last) if last.end == range.start => last.end = range.end,
        _ => ranges.push(range),
    }
}

/// Compares two texts line by line.  In each run of differing lines, the first removed line is
/// paired with the first added one, the second with the second, and so on: each pair is one
/// changed line with its changed words marked.  The lines left over are removed or added.
///
/// # Arguments
///
/// * `old` - The old text's lines.
/// * `new` - The new text's lines.
///
/// # Returns
///
/// One entry per row of a side-by-side view, in order.
pub(super) fn diff_lines(old: &[String], new: &[String]) -> Vec<LineDiff> {
    let mut rows = Vec::new();
    let (mut i, mut j) = (0, 0);
    let (mut removed, mut added): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());

    for op in edit_script(old, new) {
        match op {
            Op::Equal => {
                flush(old, new, &mut removed, &mut added, &mut rows);
                rows.push(LineDiff {
                    change: Change::Same,
                    old: Some(i),
                    new: Some(j),
                    old_words: Vec::new(),
                    new_words: Vec::new(),
                });
                i += 1;
                j += 1;
            }
            Op::Delete => {
                removed.push(i);
                i += 1;
            }
            Op::Insert => {
                added.push(j);
                j += 1;
            }
        }
    }

    flush(old, new, &mut removed, &mut added, &mut rows);
    rows
}

/// Turns a run of removed and added lines into rows: pairs first, as changed lines, then the
/// lines left over.
///
/// # Arguments
///
/// * `old` - The old text's lines.
/// * `new` - The new text's lines.
/// * `removed` - The run's removed lines, emptied.
/// * `added` - The run's added lines, emptied.
/// * `rows` - Gets the rows.
fn flush(
    old: &[String],
    new: &[String],
    removed: &mut Vec<usize>,
    added: &mut Vec<usize>,
    rows: &mut Vec<LineDiff>,
) {
    let pairs = removed.len().min(added.len());

    for (&o, &n) in removed.iter().zip(added.iter()) {
        let (old_words, new_words) = changed_words(&old[o], &new[n]);

        rows.push(LineDiff {
            change: Change::Changed,
            old: Some(o),
            new: Some(n),
            old_words,
            new_words,
        });
    }

    for &o in &removed[pairs..] {
        rows.push(LineDiff {
            change: Change::Removed,
            old: Some(o),
            new: None,
            old_words: Vec::new(),
            new_words: Vec::new(),
        });
    }

    for &n in &added[pairs..] {
        rows.push(LineDiff {
            change: Change::Added,
            old: None,
            new: Some(n),
            old_words: Vec::new(),
            new_words: Vec::new(),
        });
    }

    removed.clear();
    added.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Applies an edit script to check it: the items kept and inserted must make `b`.
    fn apply<T: PartialEq + Clone>(a: &[T], b: &[T], ops: &[Op]) -> Vec<T> {
        let (mut i, mut j) = (0, 0);
        let mut out = Vec::new();

        for op in ops {
            match op {
                Op::Equal => {
                    assert!(a[i] == b[j]);
                    out.push(a[i].clone());
                    i += 1;
                    j += 1;
                }
                Op::Delete => i += 1,
                Op::Insert => {
                    out.push(b[j].clone());
                    j += 1;
                }
            }
        }

        assert_eq!(i, a.len());
        out
    }

    /// Returns how many steps of a script are not `Equal`.
    fn edits(ops: &[Op]) -> usize {
        ops.iter().filter(|op| **op != Op::Equal).count()
    }

    #[test]
    fn the_script_is_the_shortest_one() {
        let a: Vec<char> = "ABCABBA".chars().collect();
        let b: Vec<char> = "CBABAC".chars().collect();
        let ops = edit_script(&a, &b);

        assert_eq!(apply(&a, &b, &ops), b);
        assert_eq!(edits(&ops), 5);
    }

    #[test]
    fn empty_and_equal_sequences() {
        let none: [u8; 0] = [];

        assert_eq!(edit_script(&none, &none), vec![]);
        assert_eq!(edit_script(&[1, 2], &none), vec![Op::Delete, Op::Delete]);
        assert_eq!(edit_script(&none, &[1]), vec![Op::Insert]);
        assert_eq!(edit_script(&[1, 2], &[1, 2]), vec![Op::Equal, Op::Equal]);
    }

    #[test]
    fn many_scripts_rebuild_the_second_sequence() {
        let cases = [
            ("kitten", "sitting"),
            ("abc", "xyz"),
            ("a", "aaaa"),
            ("abcdef", "abdcef"),
            ("hello world", "hello brave new world"),
        ];

        for (a, b) in cases {
            let a: Vec<char> = a.chars().collect();
            let b: Vec<char> = b.chars().collect();

            assert_eq!(apply(&a, &b, &edit_script(&a, &b)), b);
        }
    }

    #[test]
    fn texts_too_far_apart_are_removed_then_added() {
        let a: Vec<u32> = (0..3_000).collect();
        let b: Vec<u32> = (10_000..13_000).collect();
        let ops = edit_script(&a, &b);

        assert_eq!(ops.len(), 6_000);
        assert!(ops[..3_000].iter().all(|op| *op == Op::Delete));
        assert_eq!(apply(&a, &b, &ops), b);
    }

    #[test]
    fn words_split_runs_of_letters_spaces_and_punctuation() {
        let line = "let x = foo(1);";
        let split: Vec<&str> = words(line).into_iter().map(|r| &line[r]).collect();

        assert_eq!(
            split,
            ["let", " ", "x", " ", "=", " ", "foo", "(", "1", ")", ";"]
        );
        assert!(words("").is_empty());
    }

    #[test]
    fn changed_words_mark_only_what_differs() {
        let (old, new) = ("let total = price * 2;", "let total = price * count;");
        let (removed, added) = changed_words(old, new);

        assert_eq!(
            removed.iter().map(|r| &old[r.clone()]).collect::<Vec<_>>(),
            ["2"]
        );
        assert_eq!(
            added.iter().map(|r| &new[r.clone()]).collect::<Vec<_>>(),
            ["count"]
        );
    }

    #[test]
    fn neighbouring_changed_words_are_joined() {
        let (old, new) = ("x+y", "x-*y");
        let (removed, added) = changed_words(old, new);

        assert_eq!(removed, vec![Range { start: 1, end: 2 }]);
        assert_eq!(added, vec![Range { start: 1, end: 3 }]);
    }
}
