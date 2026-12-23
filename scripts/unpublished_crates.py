#!/usr/bin/env python3
"""Lists the published crates whose workspace version is not on crates.io yet (issue #206).

The core crates (`check_release.PUBLISHED`) are released at every version bump, but Chassis's
crates (`check_release.CHASSIS`) keep versions of their own: `pushrod-icons` may stay at the
same version for many releases. crates.io refuses a version it already has, so the release
workflow publishes only the crates this script lists, in dependency order.

Usage:
    python3 scripts/unpublished_crates.py

Prints `-p <crate>` for each crate to publish, on one line, ready for `cargo publish`; prints
nothing when every version is published. Exit status: 0, or 1 when crates.io answers with
anything but 200 (published) or 404 (not published).
"""

import os
import sys
import urllib.error
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import check_release  # noqa: E402

# Every crate the release publishes, in the order `cargo publish` must upload them.
ORDER = check_release.PUBLISHED + check_release.CHASSIS


def crates_io_status(name, version):
    """Asks crates.io whether a crate version exists.

    Args:
        name: The crate name.
        version: The version, such as `1.0.83`.

    Returns:
        The HTTP status: 200 when the version is published, 404 when it is not.
    """
    request = urllib.request.Request(
        f"https://crates.io/api/v1/crates/{name}/{version}",
        headers={"User-Agent": "pushrod-release-workflow"},
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return response.status
    except urllib.error.HTTPError as error:
        return error.code


def unpublished(packages, status=crates_io_status):
    """Returns the crates whose version is not on crates.io, in publishing order.

    Args:
        packages: The dict returned by `check_release.load_packages`.
        status: Answers the HTTP status for `(name, version)`; crates.io by default.

    Returns:
        The crate names to publish.

    Raises:
        SystemExit: When crates.io answers with anything but 200 or 404.
    """
    names = []
    for name in ORDER:
        version = packages[name]["version"]
        answer = status(name, version)
        if answer == 404:
            names.append(name)
        elif answer != 200:
            raise SystemExit(f"crates.io answered {answer} for {name} {version}")
    return names


def main():
    """Prints the `cargo publish` arguments for the crates to publish.

    Returns:
        The exit status: 0.
    """
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    names = unpublished(check_release.load_packages(root))
    print(" ".join(f"-p {name}" for name in names))
    return 0


if __name__ == "__main__":
    sys.exit(main())
