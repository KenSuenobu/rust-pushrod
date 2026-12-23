#!/usr/bin/env python3
"""Unit tests for scripts/check_storage.py.

Usage: python3 scripts/test_check_storage.py
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import check_storage  # noqa: E402

PATH = "chassis/src/example.rs"


class CheckStorageTest(unittest.TestCase):
    """The check finds file-system calls outside the storage, and only those."""

    def test_direct_calls_are_found(self):
        """Each kind of direct call is reported."""
        for line in [
            "let text = std::fs::read_to_string(&path)?;",
            "use std::fs;",
            "use std::{fs, io};",
            "fs::write(&path, bytes)?;",
            "let file = File::open(&path)?;",
            "let out = OpenOptions::new().write(true);",
            "let real = path.canonicalize()?;",
            "for entry in dir.read_dir()? {}",
            "if path.exists() {}",
            "if root.is_dir() {}",
            "if root.join(rel).is_file() {}",
        ]:
            with self.subTest(line=line):
                self.assertEqual(len(check_storage.problems_in(PATH, line)), 1)

    def test_storage_calls_and_comments_pass(self):
        """Calls through the storage, comments, and strings are not reported."""
        text = "\n".join(
            [
                "let text = storage.read_to_string(rel)?;",
                "if project.has_file(&rel) {}",
                "if storage.exists(&rel) {}",
                "// std::fs::write is not used here",
                "/// Reads with `std::fs` no longer.",
                'let message = "std::fs::read";',
                "let x = prefs::value();",
            ]
        )

        self.assertEqual(check_storage.problems_in(PATH, text), [])

    def test_a_reasoned_marker_allows_a_line(self):
        """A marker with a reason, on the line or the line above, allows it."""
        above = "// storage-check: allow (outside the project)\nstd::fs::read(path)"
        same = "std::fs::read(path) // storage-check: allow (outside the project)"
        bare = "// storage-check: allow\nstd::fs::read(path)"

        self.assertEqual(check_storage.problems_in(PATH, above), [])
        self.assertEqual(check_storage.problems_in(PATH, same), [])
        self.assertEqual(len(check_storage.problems_in(PATH, bare)), 1)

    def test_the_storage_itself_is_allowed(self):
        """The storage module may call the file system."""
        self.assertEqual(
            check_storage.problems_in("chassis/src/project/storage.rs", "std::fs::read(p)"),
            [],
        )


if __name__ == "__main__":
    unittest.main()
