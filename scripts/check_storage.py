#!/usr/bin/env python3
"""Checks that Chassis reads and writes projects only through its project storage.

Chassis keeps a project in a folder on disk, in memory, or in a browser, behind one interface,
`ProjectStorage` (`chassis/src/project/storage.rs`).  Code that touches the file system itself
would not work in a browser, so this check fails when Chassis's source calls the file system
anywhere else:

* `std::fs`, `fs::`, or `fs` imported from `std`;
* `File::open`, `File::create`, or `OpenOptions`;
* the `Path` methods that read the disk: `canonicalize`, `read_dir`, `metadata`,
  `symlink_metadata`, `read_link`, `exists`, `try_exists`, `is_file`, and `is_dir`.

Comment lines are not checked.  A line that must touch the disk, because what it reads or
writes is not part of the project (a file the user chose to import or export, the folders
above a project), says so with a comment naming the reason, on that line or the line above:

    // storage-check: allow (the file comes from where the user chose, outside the project)

Run from the repository root:

    python3 scripts/check_storage.py
"""

import pathlib
import re
import sys

ROOT = "chassis/src"
ALLOWED_FILES = {"chassis/src/project/storage.rs"}
MARKER = re.compile(r"//\s*storage-check:\s*allow\s*\(\S")
CALLS = re.compile(
    r"\bstd::fs\b"
    r"|(?<![\w:])fs::"
    r"|\buse\s+std::\{[^}]*\bfs\b"
    r"|\bFile::(open|create)\b"
    r"|\bOpenOptions\b"
    r"|\.(canonicalize|read_dir|metadata|symlink_metadata|read_link|try_exists)\("
    r"|\.(exists|is_file|is_dir)\(\)"
)


def code_of(line):
    """Returns a line without its string literals and trailing comment.

    Args:
        line: One line of Rust source.

    Returns:
        The code part of the line.
    """
    line = re.sub(r'"(\\.|[^"\\])*"', '""', line)
    return line.split("//", 1)[0]


def problems_in(path, text):
    """Finds the file-system calls in one source file that are not allowed.

    Args:
        path: The file's path, relative to the repository, with `/` separators.
        text: The file's contents.

    Returns:
        A list of `path:line: text` strings, one per call found.
    """
    if path in ALLOWED_FILES:
        return []

    found = []
    lines = text.splitlines()

    for number, line in enumerate(lines, start=1):
        if not CALLS.search(code_of(line)):
            continue

        previous = lines[number - 2] if number > 1 else ""

        if MARKER.search(line) or MARKER.search(previous):
            continue

        found.append(f"{path}:{number}: {line.strip()}")

    return found


def main():
    """Checks every Rust file under chassis/src.

    Returns:
        0 if no file calls the file system outside the storage, 1 otherwise.
    """
    found = []

    for path in sorted(pathlib.Path(ROOT).rglob("*.rs")):
        found += problems_in(path.as_posix(), path.read_text(encoding="utf-8"))

    if found:
        print("Chassis must read and write projects through ProjectStorage")
        print("(chassis/src/project/storage.rs).  These lines call the file system directly:\n")
        for problem in found:
            print(f"  {problem}")
        print(
            "\nUse the project's storage instead.  If the file is not part of a project, add\n"
            "`// storage-check: allow (<why>)` on the line or the line above."
        )
        return 1

    print(f"Project storage: no direct file-system calls in {ROOT}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
