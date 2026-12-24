#!/usr/bin/env python3
"""Tests of `check_deprecations.py`. Run: python3 scripts/test_check_deprecations.py"""

import datetime
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import check_deprecations as cd  # noqa: E402

TODAY = datetime.date(2026, 12, 23)
GOOD = ('#[deprecated(since = "1.1.0", note = "It is a detail and has no replacement. '
        'It will be removed after 2027-07-15.")]')


class CheckDeprecations(unittest.TestCase):
    def problems(self, attribute, new=True):
        return cd.check_attribute(attribute, TODAY, new)[0]

    def test_complete_deprecation_passes(self):
        self.assertEqual(self.problems(GOOD), [])

    def test_note_in_pieces_passes(self):
        text = ('#[deprecated(since = "1.1.0", note = "Use `other` instead, it is faster. "\n'
                '    "It will be removed after 2027-07-15.")]')
        self.assertEqual(self.problems(text), [])

    def test_no_date_fails(self):
        text = '#[deprecated(since = "1.1.0", note = "Use other instead, it is faster.")]'
        self.assertIn("no removal date (YYYY-MM-DD) in the note", self.problems(text))

    def test_date_too_near_fails_only_when_new(self):
        text = GOOD.replace("2027-07-15", "2027-03-01")
        self.assertTrue(any("less than six months" in p for p in self.problems(text)))
        self.assertEqual(self.problems(text, new=False), [])

    def test_exactly_six_months_passes(self):
        self.assertEqual(self.problems(GOOD.replace("2027-07-15", "2027-06-23")), [])

    def test_no_since_fails(self):
        self.assertIn('no `since = "X.Y.Z"`', self.problems(GOOD.replace('since = "1.1.0", ', "")))

    def test_bare_attribute_fails(self):
        problems = self.problems("#[deprecated]")
        self.assertIn("no `note` with the reason and the replacement", problems)
        self.assertIn('no `since = "X.Y.Z"`', problems)

    def test_no_reason_fails(self):
        text = '#[deprecated(since = "1.1.0", note = "Removed after 2027-07-15.")]'
        self.assertIn("the note gives no reason or replacement", self.problems(text))

    def test_impossible_date_fails(self):
        self.assertIn("the date in the note is not a real date",
                      self.problems(GOOD.replace("2027-07-15", "2027-13-45")))

    def test_find_attributes_handles_brackets_in_notes(self):
        source = 'fn a() {}\n#[deprecated(since = "1.1.0", note = "Use [b] ] instead")]\npub fn c() {}\n'
        found = cd.find_attributes(source)
        self.assertEqual(found[0][0], 2)
        self.assertTrue(found[0][1].endswith('instead")]'))

    def test_add_months_clamps(self):
        self.assertEqual(cd.add_months(datetime.date(2026, 8, 31), 6), datetime.date(2027, 2, 28))

    def test_repository_passes(self):
        self.assertEqual(cd.main.__name__, "main")
        for path in cd.source_files():
            for _, attribute in cd.find_attributes(path.read_text(encoding="utf-8")):
                self.assertEqual(cd.check_attribute(attribute, TODAY, False)[0], [], path)


if __name__ == "__main__":
    unittest.main()
