#!/usr/bin/env python3
"""Checks that every `#[deprecated]` in a published crate says when it ends (issue #989).

From decision 4 (`docs/decisions/0004-deprecate-wait-six-months-remove.md`): a public item
may go in a minor release, after a warning that names the date of its removal, at least six
months after the release. Every `#[deprecated(...)]` in the published crates (`PUBLISHED` in
`check_release.py`) must have:

- `since = "X.Y.Z"`, the version that deprecates the item,
- a `note` that says what to use instead (or that there is nothing) and why, and
- a date in the note, written `YYYY-MM-DD`.

With `--base REF`, a deprecation that is not in `REF` is new, and its date must be at least six
months from today. Deprecations whose date has passed are listed: they are due for removal, and
only they may be removed (the item stays until a person removes it, so the list is not a
failure). Usage, from anywhere inside the repository:

    python3 scripts/check_deprecations.py [--base origin/main] [--today YYYY-MM-DD]

Exit status: 0 when every deprecation passes, 1 when one does not.
"""

import argparse
import calendar
import datetime
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent

# The source folder of each published crate (`check_release.PUBLISHED`).
SOURCES = ["src", "pushrod-widgets/src", "pushrod-sdl2/src", "pushrod-sdl3/src"]

DATE = re.compile(r"\b(\d{4})-(\d{2})-(\d{2})\b")
SINCE = re.compile(r'\bsince\s*=\s*"(\d+\.\d+\.\d+)"')
NOTE = re.compile(r'\bnote\s*=\s*((?:"(?:[^"\\]|\\.)*"\s*)+)', re.S)


def add_months(day, months):
    """Returns the day that many months later, or the month's last day when it has no such day.

    Args:
        day: A `datetime.date`.
        months: How many months to add.

    Returns:
        The later `datetime.date`.
    """
    index = day.year * 12 + day.month - 1 + months
    year, month = divmod(index, 12)
    month += 1
    return datetime.date(year, month, min(day.day, calendar.monthrange(year, month)[1]))


def find_attributes(text):
    """Finds every `#[deprecated ...]` attribute in Rust source.

    Args:
        text: The source text.

    Returns:
        A list of `(line, attribute text)`, the line counted from 1.
    """
    found = []
    for match in re.finditer(r"#\[\s*deprecated\b", text):
        depth, quoted, index = 1, False, match.start() + 2
        while index < len(text) and depth:
            char = text[index]
            if quoted:
                if char == "\\":
                    index += 1
                elif char == '"':
                    quoted = False
            elif char == '"':
                quoted = True
            elif char == "[":
                depth += 1
            elif char == "]":
                depth -= 1
            index += 1
        found.append((text.count("\n", 0, match.start()) + 1, text[match.start():index]))
    return found


def note_of(attribute):
    """Returns a deprecation's note, with its string pieces joined, or `""` when it has none.

    Args:
        attribute: The text of one `#[deprecated(...)]` attribute.

    Returns:
        The note's text.
    """
    match = NOTE.search(attribute)
    if not match:
        return ""
    return "".join(re.findall(r'"((?:[^"\\]|\\.)*)"', match.group(1)))


def check_attribute(attribute, today, new):
    """Checks one deprecation.

    Args:
        attribute: The text of one `#[deprecated(...)]` attribute.
        today: The `datetime.date` of today.
        new: True when the deprecation is added by this change, so its date must be far enough.

    Returns:
        `(problems, date)`: a list of what is wrong, and the removal date or `None`.
    """
    problems = []
    if not SINCE.search(attribute):
        problems.append('no `since = "X.Y.Z"`')
    note = note_of(attribute)
    date, impossible = None, False
    found = DATE.search(note)
    if found:
        try:
            date = datetime.date(*map(int, found.groups()))
        except ValueError:
            impossible = True
            problems.append("the date in the note is not a real date")
    if not note.strip():
        problems.append("no `note` with the reason and the replacement")
    else:
        if not date and not impossible:
            problems.append("no removal date (YYYY-MM-DD) in the note")
        if len(DATE.sub("", note).split()) < 4:
            problems.append("the note gives no reason or replacement")
    if new and date and date < add_months(today, 6):
        problems.append(f"the date {date} is less than six months from {today}")
    return problems, date


def source_files():
    """Returns every Rust file in the published crates."""
    return sorted(path for folder in SOURCES for path in (ROOT / folder).rglob("*.rs"))


def attributes_at(base, relative):
    """Returns the deprecation attributes a file had at a git revision.

    Args:
        base: The revision, such as `origin/main`.
        relative: The file's path from the repository root.

    Returns:
        A set of attribute texts; empty when the file did not exist.
    """
    shown = subprocess.run(["git", "show", f"{base}:{relative}"], cwd=ROOT,
                           capture_output=True, text=True)
    return {text for _, text in find_attributes(shown.stdout)} if shown.returncode == 0 else set()


def main():
    """Runs the check and prints what it found.

    Returns:
        The exit status.
    """
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--base", help="a git revision; deprecations not in it are new")
    parser.add_argument("--today", help="YYYY-MM-DD; the default is the current day")
    args = parser.parse_args()
    today = datetime.date.fromisoformat(args.today) if args.today else datetime.date.today()
    failed, due, count = [], [], 0
    for path in source_files():
        relative = path.relative_to(ROOT).as_posix()
        old = attributes_at(args.base, relative) if args.base else None
        for line, attribute in find_attributes(path.read_text(encoding="utf-8")):
            count += 1
            problems, date = check_attribute(attribute, today, old is not None and attribute not in old)
            failed += [f"{relative}:{line}: {problem}" for problem in problems]
            if date and date < today:
                due.append(f"{relative}:{line}: removal date {date} has passed")
    print(f"{count} deprecation(s) in the published crates.")
    if due:
        print("Due for removal:")
        print("\n".join(f"  {item}" for item in due))
    if failed:
        print("A deprecation must say since, why, what to use instead, and a removal date "
              "at least six months after its release (decision 4):", file=sys.stderr)
        print("\n".join(f"  {item}" for item in failed), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
