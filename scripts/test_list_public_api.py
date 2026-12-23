#!/usr/bin/env python3
"""Unit tests for scripts/list_public_api.py.

Usage: python3 scripts/test_list_public_api.py
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import list_public_api  # noqa: E402

SOURCE = '''\
//! Shapes.

/// A square.  It has
/// four sides.
///
/// # Examples
#[derive(Debug)]
pub struct Square<T> {
    /// The length of a side.
    pub side: T,
    hidden: u8,
}

impl<T: Copy> Square<T> {
    /// Makes a [`Square`](crate::Square) of [`side`].
    pub const fn new(side: T) -> Self {
        pub_like(side)
    }
    pub(crate) fn inner(&self) {}
    fn private(&self) {}
}

impl<T> Drawn for Square<T> {
    fn draw(&self) {}
}

/// Something that can be drawn.
pub trait Drawn {
    /// Draws it.
    fn draw(&self);
}

pub(crate) struct Hidden;

pub fn xy2() {}

pub struct Unit;

fn free() {}

#[cfg(test)]
mod tests {
    pub fn helper() {}
}

/// After the tests.
pub const LAST: u8 = 1;
'''


class PublicItemsTest(unittest.TestCase):
    def setUp(self):
        self.items = list_public_api.public_items("shapes", SOURCE)

    def test_every_public_item_is_found_and_nothing_else(self):
        self.assertEqual(
            {path: kind for path, (kind, _) in self.items.items()},
            {
                "shapes::Square": "struct",
                "shapes::Square::side": "field",
                "shapes::Square::new": "fn",
                "shapes::Drawn": "trait",
                "shapes::Drawn::draw": "trait method",
                "shapes::xy2": "fn",
                "shapes::Unit": "struct",
                "shapes::LAST": "const",
            },
        )

    def test_the_first_sentence_is_kept_without_link_targets(self):
        self.assertEqual(self.items["shapes::Square"][1], "A square.")
        self.assertEqual(self.items["shapes::Square::new"][1], "Makes a `Square` of `side`.")
        self.assertEqual(self.items["shapes::xy2"][1], "")

    def test_module_paths(self):
        for path, expected in {
            "lib.rs": "a", "form/mod.rs": "a::form", "form/loader.rs": "a::form::loader"
        }.items():
            self.assertEqual(list_public_api.module_path("a", path), expected)


class ReportTest(unittest.TestCase):
    def test_names_worth_a_second_look(self):
        for name in ("xy2", "q", "very_long_named_function_that_combines_words",
                     "AVeryLongTypeNameThatGoesOn"):
            self.assertIsNotNone(list_public_api.second_look(name), name)
        for name in ("x", "id", "new", "set_window_title", "FormValidation"):
            self.assertIsNone(list_public_api.second_look(name), name)

    def test_nothing_new_writes_nothing(self):
        items = {"a::old": ("fn", "Old.")}
        self.assertEqual(list_public_api.report(items, items), "")
        self.assertEqual(list_public_api.report(items, {}), "")

    def test_only_new_items_are_listed_and_the_doubtful_ones_first(self):
        old = {"a::old": ("fn", "Old.")}
        new = {**old, "a::good_name": ("fn", "Does a | b."), "a::xy2": ("fn", "")}
        text = list_public_api.report(old, new)
        self.assertTrue(text.startswith(list_public_api.MARKER))
        self.assertIn("2 items", text)
        self.assertNotIn("a::old", text)
        self.assertIn("- `a::xy2`: says little, no documentation", text)
        self.assertIn("| `a::good_name` | fn | Does a \\| b. |", text)
        self.assertNotIn("- `a::good_name`", text)


if __name__ == "__main__":
    unittest.main()
