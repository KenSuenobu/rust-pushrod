#!/usr/bin/env python3
"""Prepares a release: picks its version from the changelog and writes it everywhere.

Tickets merge without a version, each with an entry under `## [Unreleased]` in CHANGELOG.md. This
script turns what is waiting there into a release:

1. The version follows from the entries (`check_release.SECTION_LEVELS`): an ordinary
   release is a patch, one that removes something or takes up a breaking version of an outside
   crate is a minor, and a breaking change makes a major. `--level` overrides that, for example to
   make a minor release as a milestone. A level smaller than the entries call for gets a warning.
   With no entries there is nothing to release, unless `--level` asks for one all the same.
2. The core crates (`check_release.PUBLISHED`) get that version, and so does every dependency on
   them and `PUSHROD_VERSION` in Chassis.
3. Chassis, the documentation samples, and the documentation site get their own next version, and
   so does every crate of `OWN_VERSION` whose files changed since the last release (all of them
   when the release is a major one). `--chassis` names Chassis's version instead, for example 2.0.0
   when the work for v2 is done (`./release-chassis.sh`), and the changelog section says so.
4. The entries move under `## [X.Y.Z] - <today>`, below an empty `## [Unreleased]`.

It changes files and nothing else: it doesn't commit, push, or publish. `./release.sh` runs it and
opens the pull request; merging that publishes the release (.github/workflows/release.yml).

Usage:
    python3 scripts/prepare_release.py                  (a patch, unless the entries call for more)
    python3 scripts/prepare_release.py --level minor    (the level you say, whatever the entries)
    python3 scripts/prepare_release.py --chassis 2.0.0  (the version of Chassis you say)
    python3 scripts/prepare_release.py --dry-run        (only says what it would do)

Exit status: 0 when the files are ready, 1 when there is nothing to release and no `--level`, the last release
has no tag because it hasn't finished, or the version for Chassis isn't a later one.
"""

import argparse
import datetime
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import check_release  # noqa: E402

# Crates with a version of their own, and their folder, bumped when their files changed.
OWN_VERSION = {
    "pushrod-icons": "pushrod-icons",
    "pushrod-extra-widgets": "pushrod-extra-widgets",
    "chassis-code-editor": "chassis-code-editor",
    "pushrod-derive": "pushrod-derive",
    "pushrod-showcase": "pushrod-showcase",
    "pushrod-extra-showcase": "pushrod-extra-showcase",
}
# Crates with a version of their own that is bumped at every release: they name the core's version.
EVERY_RELEASE = {"pushrod-chassis": "chassis", "pushrod-doc-samples": "pushrod-doc-samples"}
PUSHROD_VERSION_FILE = "chassis/src/project/io.rs"
# The runs of the workflow that publishes a release, and tags it once it is on crates.io.
RELEASE_RUNS = "https://github.com/KenSuenobu/rust-pushrod/actions/workflows/release.yml"
SITE_FILES = ("pushrod-docs/package.json", "pushrod-docs/package-lock.json")


def own_level(version, level):
    """Returns how far a crate with its own version moves in a release.

    Cargo treats a new minor version of a 0.x crate as a breaking one, so such a crate moves its
    patch number until something breaks, and its minor number then.

    Args:
        version: The crate's version.
        level: The level of the release: `patch`, `minor`, or `major`.

    Returns:
        The level to move the crate by.
    """
    if check_release.version_key(version)[0] > 0:
        return level
    return "minor" if level == "major" else "patch"


def set_package_version(text, version):
    """Sets the `[package]` version in the text of a `Cargo.toml`.

    Args:
        text: The contents of the manifest.
        version: The new version.

    Returns:
        The new contents.
    """
    before, package = text.split("[package]", 1)
    package = re.sub(
        r'^(version\s*=\s*)"[^"]+"', rf'\g<1>"{version}"', package, count=1, flags=re.MULTILINE
    )
    return before + "[package]" + package


def set_dependency_version(text, name, version):
    """Sets the version that a `Cargo.toml` asks for of one crate.

    Args:
        text: The contents of the manifest.
        name: The crate that is depended on.
        version: The new version.

    Returns:
        The new contents. A dependency that names only a path is left alone.
    """
    pattern = rf'^({re.escape(name)}\s*=\s*\{{[^\n]*?\bversion\s*=\s*)"[^"]+"'
    return re.sub(pattern, rf'\g<1>"{version}"', text, flags=re.MULTILINE)


def chassis_version(current, asked):
    """Checks the version asked for Chassis.

    Args:
        current: The version Chassis has now.
        asked: The version to release.

    Returns:
        The version asked for.

    Raises:
        ValueError: It isn't written `X.Y.Z`, or it isn't later than the current one.
    """
    if not re.fullmatch(r"(0|[1-9][0-9]*)(\.(0|[1-9][0-9]*)){2}", asked):
        raise ValueError(f"{asked} isn't a version for Chassis: write it as X.Y.Z, such as 2.0.0")
    if check_release.version_key(asked) <= check_release.version_key(current):
        raise ValueError(f"Chassis is at {current} already: {asked} isn't a later version")
    return asked


def release_changelog(text, version, date, chassis=None, unchanged_since=None):
    """Moves the entries waiting under `## [Unreleased]` to a new version's section.

    Args:
        text: The contents of CHANGELOG.md.
        version: The version being released.
        date: The release date, as `YYYY-MM-DD`.
        chassis: The version of Chassis to announce at the top of the section, or None.
        unchanged_since: The last version, when no entries are waiting, so the section says that
            instead of being empty. None when there are entries.

    Returns:
        The new contents.
    """
    note = f"\nThis release includes Chassis {chassis}.\n" if chassis else ""
    if unchanged_since:
        note += f"\nNo changes are recorded since {unchanged_since}.\n"
    return re.sub(
        r"^## \[Unreleased\][^\n]*\n",
        f"## [Unreleased]\n\n## [{version}] - {date}\n{note}",
        text,
        count=1,
        flags=re.MULTILINE,
    )


def changed_since(root, tag, folder):
    """Returns whether any file of a folder changed since a tag.

    Args:
        root: The repository root.
        tag: The tag of the last release.
        folder: The folder, relative to the root.

    Returns:
        True when something changed, in a commit or not committed yet.
    """
    return bool(check_release.git(root, "diff", "--name-only", tag, "--", folder).strip())


def read(root, path):
    """Returns the contents of a file of the repository."""
    with open(os.path.join(root, path), encoding="utf-8", newline="") as file:
        return file.read()


def plan(root, level, date, chassis=None):
    """Works out every file a release changes.

    Args:
        root: The repository root.
        level: The level of the release, or None for the one the changelog calls for. A level
            smaller than that is used as asked, with a warning on standard error.
        date: The release date, as `YYYY-MM-DD`.
        chassis: The version to give Chassis, or None for the one that follows its last.

    Returns:
        A tuple `(version, versions, files)`: the new version of the core, the new version of
        every crate that gets one, and the new contents of every changed file by path.

    Raises:
        ValueError: There is nothing to release and no `level`, the tag is missing, or `chassis`
            isn't a later version.
    """
    changelog = read(root, "CHANGELOG.md")
    entries = check_release.changelog_entries(changelog, "Unreleased")
    if not entries and level is None:
        raise ValueError(
            "nothing is waiting under `## [Unreleased]` in CHANGELOG.md: "
            "to release anyway, say the level, such as `--level minor`"
        )
    needed = check_release.needed_level(entries)
    level = level or needed
    if check_release.LEVELS.index(level) < check_release.LEVELS.index(needed):
        print(
            f"prepare release: warning: the changelog calls for a {needed} release; "
            f"making a {level} one, as asked",
            file=sys.stderr,
        )

    current = check_release.manifest_version(read(root, "Cargo.toml"))
    tag = f"v{current}"
    if not check_release.git(root, "tag", "--list", tag).strip():
        raise ValueError(
            f"{current} hasn't finished releasing: it has no tag {tag}, which it gets once it is on crates.io. "
            f"See whether its Release run failed or is still going: {RELEASE_RUNS} "
            "(if it did finish, run `git fetch --tags`)"
        )
    version = check_release.next_version(current, level)

    versions = {name: version for name in check_release.PUBLISHED}
    for name, folder in {**EVERY_RELEASE, **OWN_VERSION}.items():
        # A breaking release moves them all: a version that asks for the old core can't use the new.
        if level == "major" or name in EVERY_RELEASE or changed_since(root, tag, folder):
            own = check_release.manifest_version(read(root, f"{folder}/Cargo.toml"))
            versions[name] = check_release.next_version(own, own_level(own, level))
            if name == "pushrod-chassis" and chassis:
                versions[name] = chassis_version(own, chassis)

    files = {"CHANGELOG.md": release_changelog(changelog, version, date, chassis, None if entries else current)}
    for path in check_release.git(root, "ls-files", "*Cargo.toml").splitlines():
        before = text = read(root, path)
        package = re.search(r'\[package\].*?^name\s*=\s*"([^"]+)"', text, re.DOTALL | re.MULTILINE)
        if package and package.group(1) in versions:
            text = set_package_version(text, versions[package.group(1)])
        for name, new in versions.items():
            text = set_dependency_version(text, name, new)
        if text != before:
            files[path] = text
    files[PUSHROD_VERSION_FILE] = re.sub(
        r'(PUSHROD_VERSION: &str = )"[^"]+"', rf'\g<1>"{version}"', read(root, PUSHROD_VERSION_FILE)
    )
    site = re.search(r'"version": "([^"]+)"', read(root, SITE_FILES[0])).group(1)
    versions["pushrod-docs"] = check_release.next_version(site, "patch")
    for path, count in zip(SITE_FILES, (1, 2)):
        files[path] = read(root, path).replace(
            f'"version": "{site}"', f'"version": "{versions["pushrod-docs"]}"', count
        )
    return version, versions, files


def main():
    """Prepares the release and prints the new versions.

    Returns:
        The exit status: 0 when the files are ready, 1 otherwise.
    """
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--level", choices=check_release.LEVELS, help="the level to release, whatever the changelog calls for")
    parser.add_argument("--chassis", metavar="X.Y.Z", help="the version to give Chassis, such as 2.0.0")
    parser.add_argument("--dry-run", action="store_true", help="change nothing")
    args = parser.parse_args()

    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    try:
        version, versions, files = plan(root, args.level, datetime.date.today().isoformat(), args.chassis)
    except (ValueError, subprocess.CalledProcessError) as error:
        print(f"prepare release: {error}")
        return 1
    for name, new in versions.items():
        print(f"{name} {new}")
    if args.dry_run:
        print(f"{len(files)} files would change; nothing was written")
        return 0
    for path, text in files.items():
        with open(os.path.join(root, path), "w", encoding="utf-8", newline="") as file:
            file.write(text)
    print(f"{len(files)} files changed for {version}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
