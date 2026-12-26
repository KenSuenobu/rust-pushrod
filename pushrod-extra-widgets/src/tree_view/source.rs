// Tree Source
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

//! The data behind a tree view: the [`TreeSource`] trait, and [`VecTree`], a ready-made source
//! that keeps its items in memory.

use std::any::Any;
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// The data behind a [`TreeView`](super::TreeView).
///
/// The source names each item with a number of its own choosing, which must be unique in the
/// tree and stay the same while the item exists.  The view asks for the children of an item only
/// when the item is expanded, and for the text of a row only while the row is in view, so a
/// source can read a large tree piece by piece.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::tree_view::TreeSource;
///
/// /// Every number has ten children: 1 has 10 to 19.  Nothing is stored.
/// struct Digits;
///
/// impl TreeSource for Digits {
///     fn children(&self, parent: Option<u64>) -> Vec<u64> {
///         match parent {
///             Some(item) => (item * 10..item * 10 + 10).collect(),
///             None => (1..10).collect(),
///         }
///     }
///
///     fn has_children(&self, item: u64) -> bool {
///         item < 1_000_000
///     }
///
///     fn text(&self, item: u64, _column: usize) -> String {
///         item.to_string()
///     }
/// }
///
/// assert_eq!(Digits.children(Some(4))[2], 42);
/// ```
pub trait TreeSource: Any {
    /// Returns the children of an item, in the order they are shown.  Called when the item is
    /// expanded, not before.
    ///
    /// # Arguments
    ///
    /// * `parent` - The item, or `None` for the items at the top level.
    ///
    /// # Returns
    ///
    /// The children; empty if there are none.
    fn children(&self, parent: Option<u64>) -> Vec<u64>;

    /// Returns whether an item gets a triangle to expand it.  Called for each row in view, so it
    /// must be quick, and needs no exact answer: a folder that turns out to be empty may say
    /// `true`.  The default loads the children; replace it when that is slow.
    ///
    /// # Arguments
    ///
    /// * `item` - The item.
    ///
    /// # Returns
    ///
    /// `true` if the item can be expanded.
    fn has_children(&self, item: u64) -> bool {
        !self.children(Some(item)).is_empty()
    }

    /// Returns the text of one cell.  Called for each row in view.
    ///
    /// # Arguments
    ///
    /// * `item` - The item.
    /// * `column` - The column, `0` for the one that holds the tree; always `0` in a view without
    ///   columns.
    ///
    /// # Returns
    ///
    /// The text; empty if there is none for the column.
    fn text(&self, item: u64, column: usize) -> String;

    /// Returns whether the user may drop an item in a parent.  Called while an item is dragged:
    /// no insertion line is shown where the answer is `false`.  The default allows every place.
    ///
    /// # Arguments
    ///
    /// * `item` - The item dragged.
    /// * `parent` - The item it would become a child of, or `None` for the top level.  It can be
    ///   the parent the item has now.
    ///
    /// # Returns
    ///
    /// `true` to allow the drop.
    fn can_move(&self, item: u64, parent: Option<u64>) -> bool {
        let _ = (item, parent);

        true
    }

    /// Moves an item, with everything in it, to another place.  Called when the user drops it.
    /// The default refuses, which suits a source that cannot be reordered.
    ///
    /// # Arguments
    ///
    /// * `item` - The item to move.
    /// * `parent` - The item it becomes a child of, or `None` for the top level.
    /// * `index` - Its position among the parent's children, counted without the item itself.
    ///
    /// # Returns
    ///
    /// `true` if the item was moved.
    fn move_item(&mut self, item: u64, parent: Option<u64>, index: usize) -> bool {
        let _ = (item, parent, index);

        false
    }

    /// Sorts the children of every item by a column.  Called when the user clicks the header of a
    /// sortable column.  The default does nothing.
    ///
    /// # Arguments
    ///
    /// * `column` - The column.
    /// * `ascending` - `true` for ascending order.
    fn sort(&mut self, column: usize, ascending: bool) {
        let _ = (column, ascending);
    }
}

/// One item of a [`VecTree`].
#[derive(Debug, Clone, Default)]
struct Node {
    /// The text of each column.
    cells: Vec<String>,
    /// The item it is in, or `None` at the top level.
    parent: Option<u64>,
    /// The items in it, in order.
    children: Vec<u64>,
}

/// A ready-made [`TreeSource`] that keeps its items in memory, and lets the user move and sort
/// them.
///
/// Items are numbered from 0 in the order they are added.  Sorting puts numbers first, by
/// value, and then text, without regard to case.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::tree_view::{TreeSource, VecTree};
///
/// let mut tree = VecTree::new();
/// let documents = tree.add(None, ["Documents"]);
/// let report = tree.add(Some(documents), ["q3.txt", "12 KB"]);
///
/// assert_eq!(tree.children(None), [documents]);
/// assert_eq!(tree.text(report, 1), "12 KB");
/// ```
#[derive(Debug, Clone, Default)]
pub struct VecTree {
    nodes: BTreeMap<u64, Node>,
    /// The items at the top level, in order.
    top: Vec<u64>,
    /// The number the next item gets.
    next: u64,
}

impl VecTree {
    /// Creates an empty tree.
    ///
    /// # Returns
    ///
    /// The tree; fill it with [`VecTree::add`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a tree from text: one item per line, with a tab before it for each level it is
    /// down, and a tab between its columns.  An item more than one level below the line before it
    /// becomes that line's child.  Empty lines are skipped.
    ///
    /// # Arguments
    ///
    /// * `text` - The outline.
    ///
    /// # Returns
    ///
    /// The tree, its items numbered from 0 in the order of the lines.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod_extra_widgets::tree_view::{TreeSource, VecTree};
    ///
    /// let tree = VecTree::outline("Documents\n\tq3.txt\t12 KB\nPictures");
    ///
    /// assert_eq!(tree.children(None), [0, 2]);
    /// assert_eq!(tree.children(Some(0)), [1]);
    /// ```
    pub fn outline(text: &str) -> Self {
        let mut tree = Self::new();
        // The last item added at each level, down to the line before.
        let mut path: Vec<u64> = Vec::new();

        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let cells = line.trim_start_matches('\t');

            path.truncate(line.len() - cells.len());

            let item = tree.add(path.last().copied(), cells.split('\t'));

            path.push(item);
        }

        tree
    }

    /// Adds an item after the other children of its parent.
    ///
    /// # Arguments
    ///
    /// * `parent` - The item to add it to; `None`, or an item that does not exist, adds it at the
    ///   top level.
    /// * `cells` - Its text, one for each column.
    ///
    /// # Returns
    ///
    /// The item's number.
    pub fn add<C, S>(&mut self, parent: Option<u64>, cells: C) -> u64
    where
        C: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let item = self.next;
        let parent = parent.filter(|parent| self.nodes.contains_key(parent));

        self.next += 1;
        self.nodes.insert(
            item,
            Node {
                cells: cells.into_iter().map(Into::into).collect(),
                parent,
                children: Vec::new(),
            },
        );
        self.siblings(parent).push(item);
        item
    }

    /// Removes an item and everything in it.  Its number is not used again.
    ///
    /// # Arguments
    ///
    /// * `item` - The item; nothing happens if it does not exist.
    pub fn remove(&mut self, item: u64) {
        let Some(parent) = self.nodes.get(&item).map(|node| node.parent) else {
            return;
        };
        let mut doomed = vec![item];

        self.siblings(parent).retain(|&child| child != item);

        while let Some(item) = doomed.pop() {
            if let Some(node) = self.nodes.remove(&item) {
                doomed.extend(node.children);
            }
        }
    }

    /// Replaces the text of one cell.
    ///
    /// # Arguments
    ///
    /// * `item` - The item; nothing happens if it does not exist.
    /// * `column` - The column; a short item is padded with empty cells.
    /// * `text` - The new text.
    pub fn set_text(&mut self, item: u64, column: usize, text: impl Into<String>) {
        if let Some(node) = self.nodes.get_mut(&item) {
            if node.cells.len() <= column {
                node.cells.resize(column + 1, String::new());
            }

            node.cells[column] = text.into();
        }
    }

    /// Returns the item another one is in.
    ///
    /// # Arguments
    ///
    /// * `item` - The item.
    ///
    /// # Returns
    ///
    /// The parent, or `None` for an item at the top level or one that does not exist.
    pub fn parent(&self, item: u64) -> Option<u64> {
        self.nodes.get(&item)?.parent
    }

    /// Returns the list an item with this parent is in.
    fn siblings(&mut self, parent: Option<u64>) -> &mut Vec<u64> {
        match parent.and_then(|parent| self.nodes.get_mut(&parent)) {
            Some(node) => &mut node.children,
            None => &mut self.top,
        }
    }

    /// Returns whether an item is another one, or somewhere in it.
    fn is_within(&self, item: Option<u64>, outer: u64) -> bool {
        let mut at = item;

        while let Some(item) = at {
            if item == outer {
                return true;
            }

            at = self.parent(item);
        }

        false
    }
}

impl TreeSource for VecTree {
    /// Returns the children of an item.
    ///
    /// # Arguments
    ///
    /// * `parent` - The item, or `None` for the top level.
    ///
    /// # Returns
    ///
    /// The children, in order; none for an item that does not exist.
    fn children(&self, parent: Option<u64>) -> Vec<u64> {
        match parent {
            Some(item) => self
                .nodes
                .get(&item)
                .map(|node| node.children.clone())
                .unwrap_or_default(),
            None => self.top.clone(),
        }
    }

    /// Returns whether there is anything in an item.
    ///
    /// # Arguments
    ///
    /// * `item` - The item.
    ///
    /// # Returns
    ///
    /// `true` if it has children.
    fn has_children(&self, item: u64) -> bool {
        self.nodes
            .get(&item)
            .is_some_and(|node| !node.children.is_empty())
    }

    /// Returns the text of one cell.
    ///
    /// # Arguments
    ///
    /// * `item` - The item.
    /// * `column` - The column.
    ///
    /// # Returns
    ///
    /// The text, or an empty string if the item or the column does not exist.
    fn text(&self, item: u64, column: usize) -> String {
        self.nodes
            .get(&item)
            .and_then(|node| node.cells.get(column))
            .cloned()
            .unwrap_or_default()
    }

    /// Moves an item to another place.
    ///
    /// # Arguments
    ///
    /// * `item` - The item.
    /// * `parent` - Its new parent, or `None` for the top level.
    /// * `index` - Its position among the parent's other children; past the end puts it last.
    ///
    /// # Returns
    ///
    /// `true` if it was moved; `false` if either item does not exist, or the parent is the item
    /// itself or in it.
    fn move_item(&mut self, item: u64, parent: Option<u64>, index: usize) -> bool {
        let known = |item: u64| self.nodes.contains_key(&item);

        if !known(item) || !parent.is_none_or(known) || self.is_within(parent, item) {
            return false;
        }

        let old = self.parent(item);

        self.siblings(old).retain(|&child| child != item);

        let siblings = self.siblings(parent);

        siblings.insert(index.min(siblings.len()), item);

        if let Some(node) = self.nodes.get_mut(&item) {
            node.parent = parent;
        }

        true
    }

    /// Sorts the children of every item by a column.  Items that compare equal keep their order.
    ///
    /// # Arguments
    ///
    /// * `column` - The column.
    /// * `ascending` - `true` for ascending order.
    fn sort(&mut self, column: usize, ascending: bool) {
        let keys: BTreeMap<u64, String> = self
            .nodes
            .keys()
            .map(|&item| (item, self.text(item, column)))
            .collect();
        let lists = self.nodes.values_mut().map(|node| &mut node.children);

        for list in lists.chain([&mut self.top]) {
            list.sort_by(|a, b| {
                let order = compare(&keys[a], &keys[b]);

                if ascending { order } else { order.reverse() }
            });
        }
    }
}

/// Compares two cells: numbers by value and before text, and text without regard to case.
fn compare(a: &str, b: &str) -> Ordering {
    match (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
        (Ok(a), Ok(b)) => a.total_cmp(&b),
        (Ok(_), Err(_)) => Ordering::Less,
        (Err(_), Ok(_)) => Ordering::Greater,
        _ => a.to_lowercase().cmp(&b.to_lowercase()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tree of the mockup: Documents 0, Letters 1, Reports 2, q3.txt 3, q4.txt 4, Pictures 5.
    fn sample() -> VecTree {
        VecTree::outline("Documents\n\tLetters\n\tReports\n\t\tq3.txt\t12\n\t\tq4.txt\t9\nPictures")
    }

    #[test]
    fn an_outline_nests_by_its_tabs() {
        let tree = sample();

        assert_eq!(tree.children(None), [0, 5]);
        assert_eq!(tree.children(Some(0)), [1, 2]);
        assert_eq!(tree.children(Some(2)), [3, 4]);
        assert_eq!(tree.text(3, 0), "q3.txt");
        assert_eq!(tree.text(3, 1), "12");
        assert_eq!(tree.text(3, 2), "");
        assert!(!tree.has_children(1));
    }

    #[test]
    fn an_outline_takes_a_skipped_level_as_one() {
        let tree = VecTree::outline("\t\ta\n\n\t\t\tb\nc");

        assert_eq!(tree.children(None), [0, 2]);
        assert_eq!(tree.children(Some(0)), [1]);
    }

    #[test]
    fn removing_an_item_removes_what_is_in_it() {
        let mut tree = sample();

        tree.remove(2);
        tree.remove(99);

        assert_eq!(tree.children(Some(0)), [1]);
        assert_eq!(tree.text(3, 0), "");
        assert_eq!(tree.add(Some(3), ["new"]), 6);
        assert_eq!(tree.children(None), [0, 5, 6]);
    }

    #[test]
    fn an_item_moves_within_and_between_parents() {
        let mut tree = sample();

        assert!(tree.move_item(3, Some(2), 1));
        assert_eq!(tree.children(Some(2)), [4, 3]);
        assert!(tree.move_item(4, None, 1));
        assert_eq!(tree.children(None), [0, 4, 5]);
        assert_eq!(tree.parent(4), None);
        assert!(tree.move_item(4, Some(1), 50));
        assert_eq!(tree.children(Some(1)), [4]);
    }

    #[test]
    fn an_item_never_moves_into_itself() {
        let mut tree = sample();

        assert!(!tree.move_item(0, Some(0), 0));
        assert!(!tree.move_item(0, Some(3), 0));
        assert!(!tree.move_item(0, Some(99), 0));
        assert!(!tree.move_item(99, None, 0));
        assert_eq!(tree.children(None), [0, 5]);
    }

    #[test]
    fn sorting_orders_every_level() {
        let mut tree = sample();

        tree.sort(1, true);
        assert_eq!(tree.children(Some(2)), [4, 3]);
        tree.sort(0, false);
        assert_eq!(tree.children(None), [5, 0]);
        assert_eq!(tree.children(Some(0)), [2, 1]);
        assert_eq!(tree.children(Some(2)), [4, 3]);
    }

    #[test]
    fn sorting_puts_numbers_before_text() {
        // As text, 10 comes before 1a, and 1a before 9: no order fits that and 9 before 10.
        for outline in ["10\n1a\n9", "1a\n9\n10", "9\n10\n1a"] {
            let mut tree = VecTree::outline(outline);
            let texts = |tree: &VecTree| -> Vec<String> {
                let items = tree.children(None);

                items.into_iter().map(|item| tree.text(item, 0)).collect()
            };

            tree.sort(0, true);
            assert_eq!(texts(&tree), ["9", "10", "1a"]);
            tree.sort(0, false);
            assert_eq!(texts(&tree), ["1a", "10", "9"]);
        }
    }

    #[test]
    fn a_cell_past_the_end_can_be_set() {
        let mut tree = sample();

        tree.set_text(5, 2, "x");
        tree.set_text(99, 0, "x");
        assert_eq!(tree.text(5, 1), "");
        assert_eq!(tree.text(5, 2), "x");
    }
}
