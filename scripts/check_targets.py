#!/usr/bin/env python3
"""Checks that every Supported target of Chassis's target catalog is tested in Pushrod's CI.

`chassis/data/targets.toml` lists the targets Chassis offers, per backend (`[[sdl2]]` and
`[[sdl3]]`).  A target of level "supported" names, in `ci`, the GitHub Actions runner that tests
it.  This check fails when that runner is not in a build matrix of `.github/workflows/ci.yml`, or
when a supported target has no `ci`.

Run from the repository root:

    python3 scripts/check_targets.py
"""

import pathlib
import re
import sys
import tomllib

CATALOG = "chassis/data/targets.toml"
WORKFLOW = ".github/workflows/ci.yml"
BACKENDS = ("sdl2", "sdl3")


def matrix_runners(workflow: str) -> set:
    """Returns the runners named by `os:` in the workflow's build matrices.

    Reads both forms: `{ os: ubuntu-24.04, toolchain: stable }` and `os: [macos-latest]`.
    """
    runners = set()
    for match in re.finditer(r"\bos:\s*(\[[^\]]*\]|[^,}\s]+)", workflow):
        for name in re.split(r"[\s,\[\]\"']+", match.group(1)):
            if name:
                runners.add(name)
    return runners


def problems_in(catalog_text: str, workflow: str) -> list:
    """Returns one message per supported target that the CI matrix doesn't test."""
    catalog = tomllib.loads(catalog_text)
    runners = matrix_runners(workflow)
    problems = []
    for backend in BACKENDS:
        for target in catalog.get(backend, []):
            if target.get("level") != "supported":
                continue
            ci = target.get("ci")
            where = f"{backend}: {target.get('triple')}"
            if not ci:
                problems.append(f"{where} is supported but names no `ci` runner")
            elif ci not in runners:
                problems.append(f"{where} is supported but the CI matrix has no runner `{ci}`")
    return problems


def main() -> int:
    """Checks the repository's catalog and workflow; returns the exit status."""
    found = problems_in(pathlib.Path(CATALOG).read_text(), pathlib.Path(WORKFLOW).read_text())
    for message in found:
        print(f"check_targets: {message}")
    if found:
        return 1
    print("check_targets: every supported target is tested in CI")
    return 0


if __name__ == "__main__":
    sys.exit(main())
