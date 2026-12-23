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

With `--base <ref>`, it also checks that a pull request that changes code bumps the version: the
version must be higher than the one at `<ref>`, and CHANGELOG.md must have its `## [X.Y.Z]`
section. Changes only to documentation, CI, or repository scripts need no bump.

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
# Changes only to these need no version bump.
EXEMPT_DIRECTORIES = (".github/", "docs/", "pushrod-docs/", "scripts/")
EXEMPT_SUFFIXES = (".md",)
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


def check_bump(changed, base_version, version, changelog):
    """Checks that a change to code comes with a higher version and its changelog section.

    Args:
        changed: The paths of the changed files, relative to the repository root.
        base_version: The version of `pushrod` before the change.
        version: The version of `pushrod` after the change.
        changelog: The contents of CHANGELOG.md.

    Returns:
        A list of problem descriptions, empty when no bump is needed or the bump is complete.
    """
    code = [
        path
        for path in changed
        if not path.startswith(EXEMPT_DIRECTORIES) and not path.endswith(EXEMPT_SUFFIXES)
    ]
    if not code:
        return []
    if version_key(version) <= version_key(base_version):
        return [
            f"code changed ({code[0]}, {len(code)} file(s) in all) but the version was not "
            f"bumped: it is {version}, and the base has {base_version}"
        ]
    return check_changelog(changelog, version, f"v{version}")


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
            problems += check_bump(changed, base_version, version, text)

    for problem in problems:
        print(f"release check: {problem}")
    if problems:
        return 1
    print(f"release check: {', '.join(PUBLISHED)} {version} ready, with {', '.join(CHASSIS)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
