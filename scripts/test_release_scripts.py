#!/usr/bin/env python3
"""Unit tests for scripts/unpublished_crates.py and scripts/package_chassis.py (issue #206).

Neither test reaches the network or builds Chassis: crates.io's answers are given by the test,
and the packaging tests cover the parts that do not need a release build.

Usage: python3 scripts/test_release_scripts.py
"""

import os
import sys
import tarfile
import tempfile
import unittest
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import check_release  # noqa: E402
import package_chassis  # noqa: E402
import unpublished_crates  # noqa: E402


def packages(version="1.0.0", chassis_version="0.1.0"):
    """Returns the published crates at a core version and a Chassis-crates version."""
    found = {name: {"version": version} for name in check_release.PUBLISHED}
    found.update({name: {"version": chassis_version} for name in check_release.CHASSIS})
    return found


class UnpublishedCratesTest(unittest.TestCase):
    def test_the_core_publishes_before_chassis(self):
        self.assertEqual(unpublished_crates.ORDER[:4], check_release.PUBLISHED)
        self.assertEqual(unpublished_crates.ORDER[-1], "pushrod-chassis")

    def test_only_new_versions_are_listed(self):
        published = {("pushrod-icons", "0.1.0"), ("pushrod-extra-widgets", "0.1.0")}
        status = lambda name, version: 200 if (name, version) in published else 404  # noqa: E731
        self.assertEqual(
            unpublished_crates.unpublished(packages(), status),
            check_release.PUBLISHED + ["chassis-code-editor", "pushrod-chassis"],
        )

    def test_nothing_is_listed_when_everything_is_published(self):
        self.assertEqual(unpublished_crates.unpublished(packages(), lambda *_: 200), [])

    def test_an_unexpected_answer_stops_the_release(self):
        with self.assertRaises(SystemExit):
            unpublished_crates.unpublished(packages(), lambda *_: 503)


class PackageChassisTest(unittest.TestCase):
    def test_linux_system_libraries_are_left_to_the_system(self):
        for name in ["libc.so.6", "libX11.so.6", "libGL.so.1", "libasound.so.2", "libm.so.6"]:
            self.assertTrue(package_chassis.is_linux_system(name), name)
        for name in ["libSDL2-2.0.so.0", "libSDL2_ttf-2.0.so.0", "libfreetype.so.6",
                     "libpng16.so.16", "libmagic.so.1"]:
            self.assertFalse(package_chassis.is_linux_system(name), name)

    def test_linux_takes_what_chassis_needs_and_not_what_only_the_system_needs(self):
        names = {
            "chassis": ["libSDL2-2.0.so.0", "libc.so.6"],
            "/usr/lib/libSDL2-2.0.so.0": ["libpulse.so.0", "libsamplerate.so.0"],
            "/usr/lib/libpulse.so.0": ["libsndfile.so.1"],
            "/usr/lib/libsamplerate.so.0": ["libc.so.6"],
        }
        found = {
            name: f"/usr/lib/{name}"
            for name in ["libSDL2-2.0.so.0", "libpulse.so.0", "libsamplerate.so.0", "libsndfile.so.1"]
        }
        bundled = package_chassis.linux_to_bundle("chassis", found, names.__getitem__)
        self.assertEqual(sorted(bundled), ["libSDL2-2.0.so.0", "libsamplerate.so.0"])

        del found["libsamplerate.so.0"]
        with self.assertRaises(SystemExit):
            package_chassis.linux_to_bundle("chassis", found, names.__getitem__)

    def test_rpath_names_are_found_in_the_search_folders(self):
        with tempfile.TemporaryDirectory() as folder:
            library = os.path.join(folder, "libSDL3.dylib")
            open(library, "wb").close()
            found = package_chassis.resolve_macos(
                "@rpath/libSDL3.dylib", "/nowhere/chassis", ["/no/such/folder", folder]
            )
            self.assertEqual(found, os.path.realpath(library))
            with self.assertRaises(SystemExit):
                package_chassis.resolve_macos("@rpath/libmissing.dylib", "/x", [folder])

    def test_sdl2_compat_is_recognized(self):
        with tempfile.TemporaryDirectory() as folder:
            compat = os.path.join(folder, "compat.dylib")
            classic = os.path.join(folder, "classic.dylib")
            with open(compat, "wb") as library:
                library.write(b"\0\0sdl2-compat: Failed loading SDL3 library.\0")
            with open(classic, "wb") as library:
                library.write(b"\0\0SDL_Init\0")
            self.assertTrue(package_chassis.is_sdl2_compat(compat))
            self.assertFalse(package_chassis.is_sdl2_compat(classic))

    def test_windows_takes_every_dll_of_each_library_folder(self):
        with tempfile.TemporaryDirectory() as folder:
            sdl, stage = os.path.join(folder, "sdl"), os.path.join(folder, "stage")
            os.makedirs(sdl)
            os.makedirs(stage)
            for name in ["SDL2.dll", "SDL2.lib", "README-SDL.txt"]:
                open(os.path.join(sdl, name), "wb").close()
            package_chassis.bundle_windows(stage, [sdl])
            self.assertEqual(os.listdir(stage), ["SDL2.dll"])

    def test_archives_hold_the_named_folder(self):
        with tempfile.TemporaryDirectory() as out:
            stage = os.path.join(out, "chassis-1.0.0-x86_64-test")
            os.makedirs(os.path.join(stage, "lib"))
            open(os.path.join(stage, "chassis"), "wb").close()

            tarred = package_chassis.archive(stage, out, "Linux")
            self.assertTrue(tarred.endswith("chassis-1.0.0-x86_64-test.tar.gz"))
            with tarfile.open(tarred) as archive:
                self.assertIn("chassis-1.0.0-x86_64-test/chassis", archive.getnames())

            zipped = package_chassis.archive(stage, out, "Windows")
            self.assertTrue(zipped.endswith("chassis-1.0.0-x86_64-test.zip"))
            with zipfile.ZipFile(zipped) as archive:
                self.assertEqual(archive.namelist(), ["chassis-1.0.0-x86_64-test/chassis"])


if __name__ == "__main__":
    unittest.main()
