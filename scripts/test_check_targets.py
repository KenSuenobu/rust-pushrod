#!/usr/bin/env python3
"""Unit tests for scripts/check_targets.py.

Usage: python3 scripts/test_check_targets.py
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import check_targets  # noqa: E402

WORKFLOW = """
      matrix:
        include:
          - { os: ubuntu-24.04, toolchain: stable }
          - { os: macos-latest, toolchain: stable }
      other:
        os: [windows-latest, ubuntu-24.04-arm]
"""

CATALOG = """
[[sdl2]]
triple = "a"
level = "supported"
ci = "{ci}"

[[sdl3]]
triple = "b"
level = "community"
"""


class CheckTargetsTest(unittest.TestCase):
    """The check fails exactly when a supported target isn't in the CI matrix."""

    def test_runners_of_both_forms_are_read(self):
        """Inline and list matrices both count."""
        self.assertEqual(
            check_targets.matrix_runners(WORKFLOW),
            {"ubuntu-24.04", "macos-latest", "windows-latest", "ubuntu-24.04-arm"},
        )

    def test_a_tested_target_passes(self):
        """A supported target whose runner is in the matrix is fine."""
        self.assertEqual(check_targets.problems_in(CATALOG.format(ci="macos-latest"), WORKFLOW), [])

    def test_a_missing_runner_fails(self):
        """A supported target missing from the matrix is reported."""
        found = check_targets.problems_in(CATALOG.format(ci="windows-11-arm"), WORKFLOW)
        self.assertEqual(len(found), 1)
        self.assertIn("windows-11-arm", found[0])

    def test_a_supported_target_without_ci_fails(self):
        """A supported target with no runner is reported."""
        text = CATALOG.format(ci="").replace('ci = ""\n', "")
        self.assertEqual(len(check_targets.problems_in(text, WORKFLOW)), 1)

    def test_the_repository_passes(self):
        """The real catalog and workflow agree."""
        import pathlib

        root = pathlib.Path(__file__).resolve().parent.parent
        self.assertEqual(
            check_targets.problems_in(
                (root / check_targets.CATALOG).read_text(),
                (root / check_targets.WORKFLOW).read_text(),
            ),
            [],
        )


if __name__ == "__main__":
    unittest.main()
