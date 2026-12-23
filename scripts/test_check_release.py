#!/usr/bin/env python3
"""Unit tests for scripts/check_release.py.

Usage: python3 scripts/test_check_release.py
"""

import copy
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import check_release  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def package(name, version="0.1.0", dependencies=()):
    """Builds a minimal `cargo metadata` package object with correct metadata.

    Args:
        name: The crate name.
        version: The crate version.
        dependencies: `(name, req)` pairs for its dependencies.

    Returns:
        A dict shaped like one entry of `cargo metadata`'s `packages` list.
    """
    # Every crate's folder is its name, except the root crate and Chassis (`chassis/`).
    folder = {"pushrod": "", "pushrod-chassis": "chassis"}.get(name, name)
    directory = os.path.join(ROOT, folder) if folder else ROOT
    return {
        "name": name,
        "version": version,
        "publish": None,
        "description": f"{name} for tests",
        "license": "Apache-2.0",
        "repository": check_release.REPOSITORY,
        "homepage": check_release.HOMEPAGE,
        "documentation": f"https://docs.rs/{name}",
        "readme": "README.md",
        "manifest_path": os.path.join(directory, "Cargo.toml"),
        "dependencies": [{"name": dep, "req": req} for dep, req in dependencies],
    }


def good_packages():
    """Returns a correct set of the published crates at version 0.1.0."""
    return {
        "pushrod": package("pushrod"),
        "pushrod-widgets": package("pushrod-widgets", dependencies=[("pushrod", "^0.1.0")]),
        "pushrod-sdl2": package(
            "pushrod-sdl2",
            dependencies=[("pushrod", "^0.1.0"), ("pushrod-widgets", "^0.1.0"), ("sdl2", "^0.38")],
        ),
        "pushrod-sdl3": package(
            "pushrod-sdl3",
            dependencies=[("pushrod", "^0.1.0"), ("pushrod-widgets", "^0.1.0"), ("sdl3", "^0.23")],
        ),
    }


class CheckPackagesTest(unittest.TestCase):
    def test_correct_packages_pass(self):
        self.assertEqual(check_release.check_packages(good_packages()), ("0.1.0", []))

    def test_mismatched_version_fails(self):
        packages = good_packages()
        packages["pushrod-sdl2"]["version"] = "0.1.1"
        _, problems = check_release.check_packages(packages)
        self.assertIn("pushrod-sdl2 is 0.1.1; pushrod is 0.1.0", problems)

    def test_stale_dependency_version_fails(self):
        packages = good_packages()
        packages["pushrod-widgets"]["dependencies"][0]["req"] = "^0.0.41"
        _, problems = check_release.check_packages(packages)
        self.assertIn("pushrod-widgets depends on pushrod ^0.0.41, not 0.1.0", problems)

    def test_missing_metadata_fails(self):
        packages = good_packages()
        packages["pushrod"]["homepage"] = None
        _, problems = check_release.check_packages(packages)
        self.assertIn("pushrod has no `homepage`", problems)

    def test_wrong_homepage_fails(self):
        packages = good_packages()
        packages["pushrod"]["homepage"] = "https://example.com"
        _, problems = check_release.check_packages(packages)
        self.assertEqual(len(problems), 1)

    def test_missing_readme_file_fails(self):
        packages = good_packages()
        packages["pushrod-sdl2"]["readme"] = "MISSING.md"
        _, problems = check_release.check_packages(packages)
        self.assertIn("pushrod-sdl2 readme MISSING.md does not exist", problems)

    def test_unpublishable_crate_fails(self):
        packages = good_packages()
        packages["pushrod-widgets"]["publish"] = []
        _, problems = check_release.check_packages(packages)
        self.assertIn("pushrod-widgets has publish = false", problems)

    def test_missing_crate_fails(self):
        packages = good_packages()
        del packages["pushrod-sdl2"]
        self.assertEqual(
            check_release.check_packages(packages),
            (None, ["crate not in the workspace: pushrod-sdl2"]),
        )

    def test_workspace_passes(self):
        packages = check_release.load_packages(ROOT)
        self.assertEqual(check_release.check_packages(copy.deepcopy(packages))[1], [])


class CheckChassisTest(unittest.TestCase):
    """Chassis and the crates published with it keep their own versions (issue #206)."""

    def chassis_packages(self):
        """Returns correct Chassis crates that need the core at 0.1.0."""
        return {
            name: package(name, version="0.2.0", dependencies=[("pushrod", "^0.1.0")])
            for name in check_release.CHASSIS
        }

    def test_correct_chassis_crates_pass(self):
        self.assertEqual(check_release.check_chassis(self.chassis_packages(), "0.1.0"), [])

    def test_unpublishable_chassis_crate_fails(self):
        packages = self.chassis_packages()
        packages["pushrod-chassis"]["publish"] = []
        self.assertEqual(
            check_release.check_chassis(packages, "0.1.0"),
            ["pushrod-chassis has publish = false"],
        )

    def test_stale_core_dependency_fails(self):
        packages = self.chassis_packages()
        self.assertIn(
            "pushrod-icons depends on pushrod ^0.1.0, not 0.1.1",
            check_release.check_chassis(packages, "0.1.1"),
        )

    def test_missing_chassis_crate_fails(self):
        packages = self.chassis_packages()
        del packages["chassis-code-editor"]
        self.assertEqual(
            check_release.check_chassis(packages, "0.1.0"),
            ["crate not in the workspace: chassis-code-editor"],
        )

    def test_workspace_chassis_crates_pass(self):
        packages = check_release.load_packages(ROOT)
        version = packages["pushrod"]["version"]
        self.assertEqual(check_release.check_chassis(packages, version), [])


class CheckChangelogTest(unittest.TestCase):
    UNRELEASED = "# Changelog\n\n## [Unreleased]\n\n- [#73] Release [user]\n"
    RELEASED = "# Changelog\n\n## [Unreleased]\n\n## [0.1.0] - 2026-01-01\n\n- [#73] Release [user]\n"

    def test_unreleased_section_passes_without_tag(self):
        self.assertEqual(check_release.check_changelog(self.UNRELEASED, "0.1.0", None), [])

    def test_no_unreleased_section_fails_without_tag(self):
        self.assertEqual(len(check_release.check_changelog("# Changelog\n", "0.1.0", None)), 1)

    def test_tag_with_version_section_passes(self):
        self.assertEqual(check_release.check_changelog(self.RELEASED, "0.1.0", "v0.1.0"), [])

    def test_tag_without_version_section_fails(self):
        problems = check_release.check_changelog(self.UNRELEASED, "0.1.0", "v0.1.0")
        self.assertEqual(problems, ["CHANGELOG.md has no `## [0.1.0]` section"])

    def test_tag_that_does_not_match_version_fails(self):
        problems = check_release.check_changelog(self.RELEASED, "0.1.0", "v0.2.0")
        self.assertIn("tag v0.2.0 does not match the crate version v0.1.0", problems)

    def test_repository_changelog_passes(self):
        with open(os.path.join(ROOT, "CHANGELOG.md"), encoding="utf-8") as changelog:
            self.assertEqual(check_release.check_changelog(changelog.read(), "0.1.0", None), [])


class CheckBumpTest(unittest.TestCase):
    CHANGELOG = "# Changelog\n\n## [Unreleased]\n\n## [1.0.2] - 2026-01-01\n"

    def test_documentation_ci_and_scripts_need_no_bump(self):
        changed = ["AGENTS.md", "docs/OOE.md", "pushrod-docs/package.json", ".github/a.yml",
                   "scripts/a.py", "pushrod-widgets/README.md"]
        self.assertEqual(check_release.check_bump(changed, "1.0.1", "1.0.1", self.CHANGELOG), [])

    def test_code_change_without_bump_fails(self):
        changed = ["pushrod-extra-widgets/src/lib.rs"]
        problems = check_release.check_bump(changed, "1.0.1", "1.0.1", self.CHANGELOG)
        self.assertEqual(len(problems), 1)
        self.assertIn("was not bumped", problems[0])

    def test_lower_version_fails(self):
        problems = check_release.check_bump(["src/lib.rs"], "1.0.10", "1.0.9", self.CHANGELOG)
        self.assertEqual(len(problems), 1)

    def test_bump_with_changelog_section_passes(self):
        self.assertEqual(
            check_release.check_bump(["src/lib.rs"], "1.0.1", "1.0.2", self.CHANGELOG), []
        )

    def test_bump_without_changelog_section_fails(self):
        problems = check_release.check_bump(["src/lib.rs"], "1.0.2", "1.0.3", self.CHANGELOG)
        self.assertEqual(problems, ["CHANGELOG.md has no `## [1.0.3]` section"])

    def test_manifest_version_reads_the_package_section(self):
        manifest = '[workspace.package]\nedition = "2024"\n[package]\nname = "a"\nversion = "1.2.3"\n'
        self.assertEqual(check_release.manifest_version(manifest), "1.2.3")


if __name__ == "__main__":
    unittest.main()
