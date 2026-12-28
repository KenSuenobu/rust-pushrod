#!/usr/bin/env python3
"""Unit tests for scripts/prepare_release.py.

Usage: python3 scripts/test_prepare_release.py
"""

import contextlib
import io
import os
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import check_release  # noqa: E402
import prepare_release  # noqa: E402

DATE = "2026-01-02"


def manifest(name, version, dependencies=""):
    """Builds the text of a small `Cargo.toml`.

    Args:
        name: The crate's name.
        version: The crate's version.
        dependencies: The lines of its `[dependencies]` section.

    Returns:
        The manifest's text.
    """
    return f'[package]\nname = "{name}"\nversion = "{version}"\n\n[dependencies]\n{dependencies}'


class TextTest(unittest.TestCase):
    def test_only_the_package_version_changes(self):
        text = '[workspace]\nversion = "9.9.9"\n' + manifest("a", "1.0.0", 'b = { version = "1.0.0" }\n')
        changed = prepare_release.set_package_version(text, "1.1.0")
        self.assertEqual(changed, text.replace('name = "a"\nversion = "1.0.0"', 'name = "a"\nversion = "1.1.0"'))

    def test_a_dependency_is_matched_by_its_whole_name(self):
        text = (
            'pushrod = { path = "..", version = "1.0.0", optional = true }\n'
            'pushrod-widgets = { path = "../w", version = "1.0.0" }\n'
            'pushrod-icons = { path = "../i" }\n'
        )
        changed = prepare_release.set_dependency_version(text, "pushrod", "1.1.0")
        self.assertEqual(changed, text.replace('"..", version = "1.0.0"', '"..", version = "1.1.0"'))
        self.assertEqual(prepare_release.set_dependency_version(text, "pushrod-icons", "2.0.0"), text)

    def test_a_0x_crate_moves_its_patch_until_something_breaks(self):
        self.assertEqual(prepare_release.own_level("0.6.11", "minor"), "patch")
        self.assertEqual(prepare_release.own_level("0.6.11", "major"), "minor")
        self.assertEqual(prepare_release.own_level("1.2.0", "minor"), "minor")


class PlanTest(unittest.TestCase):
    """Prepares releases of a small repository, last released as 1.0.1."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = folder.name
        core = 'pushrod = { path = "..", version = "1.0.1" }\n'
        self.write("Cargo.toml", manifest("pushrod", "1.0.1"))
        for name in check_release.PUBLISHED[1:]:
            self.write(f"{name}/Cargo.toml", manifest(name, "1.0.1", core))
        for name, folder in {**prepare_release.OWN_VERSION, **prepare_release.EVERY_RELEASE}.items():
            icons = 'pushrod-icons = { path = "../pushrod-icons", version = "0.3.4" }\n'
            self.write(f"{folder}/Cargo.toml", manifest(name, "0.3.4", core + icons))
            self.write(f"{folder}/src/lib.rs", "")
        self.write(prepare_release.PUSHROD_VERSION_FILE, 'pub const PUSHROD_VERSION: &str = "1.0.1";\n')
        self.write("pushrod-docs/package.json", '{ "version": "0.8.1" }')
        self.write("pushrod-docs/package-lock.json", '{ "version": "0.8.1", "": { "version": "0.8.1" }, "x": { "version": "0.8.1" } }')
        self.changelog("")
        self.git("init", "-q")
        self.commit()
        self.git("tag", "v1.0.1")

    def write(self, path, text):
        """Writes a file of the repository, making its folder."""
        full = os.path.join(self.root, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "w", encoding="utf-8") as file:
            file.write(text)

    def changelog(self, waiting):
        """Writes a changelog with the given text under Unreleased."""
        self.write("CHANGELOG.md", f"# Changelog\n\n## [Unreleased]\n{waiting}\n## [1.0.1] - 2026-01-01\n")

    def git(self, *arguments):
        """Runs git in the repository."""
        identity = ["-c", "user.name=ada", "-c", "user.email=ada@example.com"]
        subprocess.run(["git", *identity, *arguments], cwd=self.root, check=True, capture_output=True)

    def commit(self):
        """Commits every change."""
        self.git("add", "-A")
        self.git("commit", "-qm", "change")

    def test_the_result_passes_the_release_check(self):
        self.changelog("\n### Added\n\n- [#2] Two [ada]\n")
        self.write("pushrod-icons/src/lib.rs", "// changed")
        self.commit()
        before = prepare_release.read(self.root, "CHANGELOG.md")
        version, versions, files = prepare_release.plan(self.root, "minor", DATE)
        self.assertEqual(version, "1.1.0")
        self.assertEqual(
            check_release.check_new_version("1.0.1", version, before, files["CHANGELOG.md"]), []
        )
        self.assertIn(f"## [1.1.0] - {DATE}\n\n### Added", files["CHANGELOG.md"])
        # The crate that changed moves, and so does everything that names it; the others don't.
        self.assertEqual(versions["pushrod-icons"], "0.3.5")
        self.assertNotIn("pushrod-derive", versions)
        self.assertIn('version = "0.3.4"', files["pushrod-derive/Cargo.toml"])
        self.assertIn('"../pushrod-icons", version = "0.3.5"', files["pushrod-derive/Cargo.toml"])
        self.assertIn('"..", version = "1.1.0"', files["pushrod-derive/Cargo.toml"])
        self.assertIn('"1.1.0"', files[prepare_release.PUSHROD_VERSION_FILE])
        # In the lock file only the site's own two versions move, not a package's that is equal.
        self.assertEqual(files["pushrod-docs/package-lock.json"].count("0.8.2"), 2)
        self.assertEqual(files["pushrod-docs/package-lock.json"].count("0.8.1"), 1)

    def test_an_ordinary_release_is_a_patch_unless_asked(self):
        self.changelog("\n### Added\n\n- [#2] Two [ada]\n\n### Changed\n\n- [#3] Three [ada]\n")
        self.assertEqual(prepare_release.plan(self.root, None, DATE)[0], "1.0.2")
        self.assertEqual(prepare_release.plan(self.root, "minor", DATE)[0], "1.1.0")

    def test_a_breaking_release_moves_every_crate(self):
        self.changelog("\n### Breaking\n\n- [#2] Two [ada]\n")
        version, versions, _ = prepare_release.plan(self.root, None, DATE)
        self.assertEqual(version, "2.0.0")
        self.assertEqual(versions["pushrod-derive"], "0.4.0")

    def test_a_level_smaller_than_the_entries_call_for_is_used_with_a_warning(self):
        for section, needed in (("Removed", "minor"), ("Breaking", "major")):
            self.changelog(f"\n### {section}\n\n- [#2] Two [ada]\n")
            with contextlib.redirect_stderr(io.StringIO()) as warning:
                version = prepare_release.plan(self.root, "patch", DATE)[0]
            self.assertEqual(version, "1.0.2")
            self.assertIn(f"calls for a {needed} release", warning.getvalue())

    def test_chassis_gets_the_version_asked_for(self):
        self.changelog("\n### Added\n\n- [#2] Two [ada]\n")
        before = prepare_release.read(self.root, "CHANGELOG.md")
        version, versions, files = prepare_release.plan(self.root, None, DATE, "2.0.0")
        self.assertEqual((version, versions["pushrod-chassis"]), ("1.0.2", "2.0.0"))
        self.assertIn('name = "pushrod-chassis"\nversion = "2.0.0"', files["chassis/Cargo.toml"])
        self.assertIn(
            f"## [1.0.2] - {DATE}\n\nThis release includes Chassis 2.0.0.\n\n### Added",
            files["CHANGELOG.md"],
        )
        self.assertEqual(
            check_release.check_new_version("1.0.1", version, before, files["CHANGELOG.md"]), []
        )
        self.assertEqual(prepare_release.plan(self.root, None, DATE)[1]["pushrod-chassis"], "0.3.5")

    def test_a_wrong_version_for_chassis_is_refused(self):
        self.changelog("\n### Added\n\n- [#2] Two [ada]\n")
        for asked in ("0.3.4", "0.3.3"):
            with self.assertRaisesRegex(ValueError, "isn't a later version"):
                prepare_release.plan(self.root, None, DATE, asked)
        for asked in ("2", "v2.0.0", "2.0", "2.0.0-rc.1", "02.0.0"):
            with self.assertRaisesRegex(ValueError, "write it as X.Y.Z"):
                prepare_release.plan(self.root, None, DATE, asked)

    def test_nothing_to_release_is_refused(self):
        with self.assertRaisesRegex(ValueError, "nothing is waiting"):
            prepare_release.plan(self.root, None, DATE)

    def test_a_level_asked_for_releases_with_nothing_waiting(self):
        before = prepare_release.read(self.root, "CHANGELOG.md")
        for level, expected in (("patch", "1.0.2"), ("minor", "1.1.0"), ("major", "2.0.0")):
            version, _, files = prepare_release.plan(self.root, level, DATE)
            after = files["CHANGELOG.md"]
            self.assertEqual(version, expected)
            self.assertIn(
                f"## [{expected}] - {DATE}\n\nNo changes are recorded since 1.0.1.\n", after
            )
            self.assertEqual(check_release.check_new_version("1.0.1", version, before, after), [])

    def test_a_missing_tag_is_refused(self):
        self.changelog("\n### Fixed\n\n- [#2] Two [ada]\n")
        self.git("tag", "-d", "v1.0.1")
        with self.assertRaisesRegex(ValueError, "1.0.1 hasn't finished releasing.*release.yml"):
            prepare_release.plan(self.root, None, DATE)


if __name__ == "__main__":
    unittest.main()
