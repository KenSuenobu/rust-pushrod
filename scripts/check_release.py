#!/usr/bin/env python3
"""Checks that the published crates are ready to release (issue #73).

The crates `pushrod`, `pushrod-widgets`, `pushrod-sdl2`, and `pushrod-sdl3` are released
together, so this script checks that:

1. All four have the same version.
2. Every dependency between them asks for that same version.
3. Each one has the metadata crates.io and docs.rs need: description, license, repository,
   homepage (the documentation site), documentation, and a readme file that exists.

Chassis (`pushrod-chassis`) is published with the crates it needs (issue #206), each at a
version of its own (`CHASSIS`). Each must have the same metadata, must not be `publish = false`,
and must ask for the Pushrod version of every core crate it depends on.

4. CHANGELOG.md has an `## [Unreleased]` section or, with `--tag vX.Y.Z`, an `## [X.Y.Z]`
   section, and the tag matches the crate version.

The crate data comes from `cargo metadata`, so no TOML parser is needed.

With `--base <ref>`, it also checks one pull request against the version at `<ref>`:

5. A pull request that leaves the version alone and changes code adds an entry under
   `## [Unreleased]`. Changes only to documentation, CI, or repository scripts need none.
6. A pull request that changes the version is a release (`scripts/prepare_release.py` writes it).
   The new version is the next patch, minor, or major version, and every entry that was waiting
   under `## [Unreleased]` is in its changelog section. A version smaller than that section calls
   for (`SECTION_LEVELS`) is only a warning: the owner picks the level.

Usage:
    python3 scripts/check_release.py              (CI: every pull request)
    python3 scripts/check_release.py --base REF   (CI: every pull request)
    python3 scripts/check_release.py --tag v0.1.0 (the release workflow, before publishing)

Exit status: 0 when every check passes, 1 when any fails (each problem is printed).
"""

import argparse
import json
import os
import re
import subprocess
import sys

# The crates published to crates.io, in dependency order.
PUBLISHED = ["pushrod", "pushrod-widgets", "pushrod-sdl2", "pushrod-sdl3"]
# Chassis and the crates it needs, also published, each at a version of its own, in dependency
# order (after PUBLISHED).
CHASSIS = ["pushrod-icons", "pushrod-extra-widgets", "chassis-code-editor", "pushrod-chassis"]
HOMEPAGE = "https://pushrod.nobudata.com"
REPOSITORY = "https://github.com/KenSuenobu/rust-pushrod"
# The kinds of release, from the smallest change to the largest.
LEVELS = ["patch", "minor", "major"]
# The release each changelog section calls for, unless the owner picks another level. Ordinary
# releases are patches, and the owner makes a minor one as a milestone (docs/decisions/0002-*.md).
# Only what can stop a program from compiling calls for more. So does a section that isn't here, in
# case it is a misspelled one.
SECTION_LEVELS = {
    "Breaking": "major",
    "Added": "patch",
    "Changed": "patch",
    "Deprecated": "patch",
    # Only what was deprecated, once the date in its warning has passed (docs/decisions/0004-*.md).
    # Anything else that disappears is Breaking.
    "Removed": "minor",
    "Fixed": "patch",
    "Examples, tests, and CI": "patch",
    "Documentation and project": "patch",
}
# A new breaking version of an outside crate, under Changed (docs/decisions/0003-*.md): a minor.
OUTSIDE_BREAK = re.compile(r"^- \[[^\]]*\] Breaking change\b", re.IGNORECASE)
# Changes only to these need no changelog entry.
EXEMPT_DIRECTORIES = (".github/", "docs/", "pushrod-docs/", "scripts/")
EXEMPT_SUFFIXES = (".md", "release.sh")
REQUIRED_FIELDS = ["description", "license", "repository", "homepage", "documentation", "readme"]


def load_packages(root):
    """Returns the workspace packages from `cargo metadata`, keyed by crate name.

    Args:
        root: The repository root, where the workspace `Cargo.toml` is.

    Returns:
        A dict mapping each package name to its `cargo metadata` package object.
    """
    output = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps"],
        cwd=root,
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    return {package["name"]: package for package in json.loads(output)["packages"]}


def check_packages(packages):
    """Checks versions, inter-crate dependencies, and metadata of the published crates.

    Args:
        packages: The dict returned by `load_packages`.

    Returns:
        A tuple `(version, problems)`: the version of `pushrod` (or None when it is missing) and
        a list of problem descriptions, empty when everything is correct.
    """
    problems = []
    missing = [name for name in PUBLISHED if name not in packages]
    if missing:
        return None, [f"crate not in the workspace: {name}" for name in missing]

    version = packages["pushrod"]["version"]
    for name in PUBLISHED:
        package = packages[name]
        if package["version"] != version:
            problems.append(f"{name} is {package['version']}; pushrod is {version}")
        problems += check_publishable(package, version)
    return version, problems


def check_publishable(package, version):
    """Checks one published crate's metadata, and what it asks for of the core crates.

    Args:
        package: The crate's `cargo metadata` package object.
        version: The version of `pushrod`, which every dependency on a core crate must ask for.

    Returns:
        A list of problem descriptions, empty when the crate is ready to publish.
    """
    name = package["name"]
    problems = []
    if package.get("publish") == []:
        problems.append(f"{name} has publish = false")
    for field in REQUIRED_FIELDS:
        if not package.get(field):
            problems.append(f"{name} has no `{field}`")
    if package.get("homepage") and package["homepage"] != HOMEPAGE:
        problems.append(f"{name} homepage is {package['homepage']}, not {HOMEPAGE}")
    if package.get("repository") and package["repository"] != REPOSITORY:
        problems.append(f"{name} repository is {package['repository']}, not {REPOSITORY}")
    if package.get("readme"):
        readme = os.path.join(os.path.dirname(package["manifest_path"]), package["readme"])
        if not os.path.isfile(readme):
            problems.append(f"{name} readme {package['readme']} does not exist")
    for dependency in package["dependencies"]:
        if dependency["name"] in PUBLISHED and dependency["req"] != f"^{version}":
            problems.append(
                f"{name} depends on {dependency['name']} {dependency['req']}, not {version}"
            )
    return problems


def check_chassis(packages, version):
    """Checks Chassis and the crates published with it (`CHASSIS`).

    Args:
        packages: The dict returned by `load_packages`.
        version: The version of `pushrod`.

    Returns:
        A list of problem descriptions, empty when every one is ready to publish.
    """
    problems = []
    for name in CHASSIS:
        if name not in packages:
            problems.append(f"crate not in the workspace: {name}")
        else:
            problems += check_publishable(packages[name], version)
    return problems


def check_changelog(text, version, tag):
    """Checks that the changelog has the section the release needs.

    Args:
        text: The contents of CHANGELOG.md.
        version: The crate version from `check_packages`.
        tag: The release tag (such as `v0.1.0`), or None when not releasing.

    Returns:
        A list of problem descriptions, empty when the changelog is ready.
    """
    if tag is None:
        if not re.search(r"^## \[Unreleased\]", text, re.MULTILINE):
            return ["CHANGELOG.md has no `## [Unreleased]` section"]
        return []
    problems = []
    if tag != f"v{version}":
        problems.append(f"tag {tag} does not match the crate version v{version}")
    if not re.search(rf"^## \[{re.escape(version)}\]", text, re.MULTILINE):
        problems.append(f"CHANGELOG.md has no `## [{version}]` section")
    return problems


def git(root, *arguments):
    """Runs git in the repository and returns its output.

    Args:
        root: The repository root.
        *arguments: The git command and its arguments.

    Returns:
        The command's standard output.
    """
    return subprocess.run(
        ["git", *arguments], cwd=root, check=True, capture_output=True, text=True
    ).stdout


def manifest_version(text):
    """Returns the `[package]` version in the text of a `Cargo.toml`.

    Args:
        text: The contents of the manifest.

    Returns:
        The version string, such as `1.0.1`.
    """
    package = text.split("[package]", 1)[1]
    return re.search(r'^version\s*=\s*"([^"]+)"', package, re.MULTILINE).group(1)


def version_key(version):
    """Returns `(major, minor, patch)` for a release version, for comparing two versions."""
    return tuple(int(part) for part in version.split("."))


def next_version(version, level):
    """Returns the version that follows `version` in a release of the given level.

    Args:
        version: The version before the release, such as `1.0.84`.
        level: `patch`, `minor`, or `major`.

    Returns:
        The next version: `1.0.85`, `1.1.0`, or `2.0.0` for the example.
    """
    major, minor, patch = version_key(version)
    if level == "major":
        return f"{major + 1}.0.0"
    if level == "minor":
        return f"{major}.{minor + 1}.0"
    return f"{major}.{minor}.{patch + 1}"


def changelog_entries(text, heading):
    """Returns the entries of one version's section of the changelog.

    Args:
        text: The contents of CHANGELOG.md.
        heading: `Unreleased`, or a version such as `1.1.0`.

    Returns:
        A list of `(section, entry)` pairs in order, such as `("Added", "- [#40] Slider [kenji]")`;
        empty when the heading isn't there or has no entries.
    """
    entries = []
    inside = False
    section = ""
    for line in text.splitlines():
        if line.startswith("## "):
            inside = line.startswith(f"## [{heading}]")
        elif inside and line.startswith("### "):
            section = line[4:].strip()
        elif inside and line.startswith("- "):
            entries.append((section, line.rstrip()))
    return entries


def entry_level(section, entry):
    """Returns the release one changelog entry calls for.

    Args:
        section: The section the entry is in, such as `Added`.
        entry: The entry's line.

    Returns:
        The level of its section (`SECTION_LEVELS`), or at least `minor` when the entry starts with
        `Breaking change`.
    """
    level = SECTION_LEVELS.get(section, "minor")
    return "minor" if level == "patch" and OUTSIDE_BREAK.match(entry) else level


def needed_level(entries):
    """Returns the release these entries call for: the largest of their levels.

    Args:
        entries: `(section, entry)` pairs from `changelog_entries`.

    Returns:
        `patch`, `minor`, or `major` (see `entry_level`); `patch` when there are no entries.
    """
    levels = [entry_level(section, entry) for section, entry in entries]
    return max(levels, key=LEVELS.index, default="patch")


def check_pull_request(changed, base_version, version, base_changelog, changelog):
    """Checks a pull request: a ticket's needs a changelog entry, a release's the right version.

    Args:
        changed: The paths of the changed files, relative to the repository root.
        base_version: The version of `pushrod` before the change.
        version: The version of `pushrod` after the change.
        base_changelog: The contents of CHANGELOG.md before the change.
        changelog: The contents of CHANGELOG.md after the change.

    Returns:
        A list of problem descriptions, empty when the pull request is right.
    """
    if version != base_version:
        return check_new_version(base_version, version, base_changelog, changelog)
    code = [
        path
        for path in changed
        if not path.startswith(EXEMPT_DIRECTORIES) and not path.endswith(EXEMPT_SUFFIXES)
    ]
    if not code:
        return []
    before = [entry for _, entry in changelog_entries(base_changelog, "Unreleased")]
    if any(entry not in before for _, entry in changelog_entries(changelog, "Unreleased")):
        return []
    return [
        f"code changed ({code[0]}, {len(code)} file(s) in all) with no new entry under "
        "`## [Unreleased]` in CHANGELOG.md"
    ]


def check_new_version(base_version, version, base_changelog, changelog):
    """Checks a pull request that changes the version, which releases it once it is merged.

    A version smaller than its changelog section calls for only prints a warning on standard error.

    Args:
        base_version: The version of `pushrod` before the change.
        version: The version of `pushrod` after the change.
        base_changelog: The contents of CHANGELOG.md before the change.
        changelog: The contents of CHANGELOG.md after the change.

    Returns:
        A list of problem descriptions, empty when the release is right.
    """
    level = next((name for name in LEVELS if next_version(base_version, name) == version), None)
    if level is None:
        choices = ", ".join(next_version(base_version, name) for name in LEVELS)
        return [f"{version} doesn't follow {base_version}: the next version is one of {choices}"]
    problems = check_changelog(changelog, version, f"v{version}")
    if problems:
        return problems
    entries = changelog_entries(changelog, version)
    needed = needed_level(entries)
    if LEVELS.index(level) < LEVELS.index(needed):
        sections = sorted({s for s, e in entries if entry_level(s, e) == needed})
        print(
            f"release check: warning: {version} is a {level} release, but its changelog has "
            f"{', '.join(sections)}, which calls for {next_version(base_version, needed)} ({needed})",
            file=sys.stderr,
        )
    released = [entry for _, entry in entries]
    for _, entry in changelog_entries(base_changelog, "Unreleased"):
        if entry not in released:
            problems.append(f"an entry under Unreleased isn't in the {version} section: {entry}")
    for _, entry in changelog_entries(changelog, "Unreleased"):
        problems.append(f"{version} is being released with an entry left in Unreleased: {entry}")
    return problems


def main():
    """Runs every check and prints the problems.

    Returns:
        The exit status: 0 when every check passes, 1 otherwise.
    """
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--tag", help="the release tag, such as v0.1.0")
    parser.add_argument("--base", help="the commit a pull request is compared against")
    args = parser.parse_args()

    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    packages = load_packages(root)
    version, problems = check_packages(packages)
    if version is not None:
        problems += check_chassis(packages, version)
        with open(os.path.join(root, "CHANGELOG.md"), encoding="utf-8") as changelog:
            text = changelog.read()
        problems += check_changelog(text, version, args.tag)
        if args.base:
            changed = git(root, "diff", "--name-only", f"{args.base}...HEAD").splitlines()
            base_version = manifest_version(git(root, "show", f"{args.base}:Cargo.toml"))
            base_text = git(root, "show", f"{args.base}:CHANGELOG.md")
            problems += check_pull_request(changed, base_version, version, base_text, text)

    for problem in problems:
        print(f"release check: {problem}")
    if problems:
        return 1
    print(f"release check: {', '.join(PUBLISHED)} {version} ready, with {', '.join(CHASSIS)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
