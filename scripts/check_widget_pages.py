#!/usr/bin/env python3
"""Checks that every widget module has a documentation page.

Every `<name>_widget.rs` in `pushrod-widgets/src/` needs `pushrod-docs/docs/widgets/<name>.md`
(`button.rs` -> `button.md`), except the modules listed in `PAGE_NAMES`, whose page covers several
widgets (`menu.rs` -> `menu-bar-and-menus.md`).  Missing pages are listed and the exit status is 1.
Run from anywhere inside the repository:

    python3 scripts/check_widget_pages.py
"""

import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
MODULES = ROOT / "pushrod-widgets" / "src"
PAGES = ROOT / "pushrod-docs" / "docs" / "widgets"

# Modules whose page is not named after the module: the page documents several widgets.
PAGE_NAMES = {"menu": "menu-bar-and-menus"}


def page_name(module):
    """Returns the name of the page that documents a module, without the extension."""
    return PAGE_NAMES.get(module, module.replace("_", "-"))


def main():
    """Reports each widget module without a page; returns the process exit status."""
    modules = sorted(p.stem for p in MODULES.glob("*.rs") if p.stem not in ("lib", "prelude"))
    # A module `custom_paint.rs` is documented by the page `custom-paint.md`.
    missing = [name for name in modules if not (PAGES / f"{page_name(name)}.md").exists()]

    for name in missing:
        print(f"missing page: pushrod-docs/docs/widgets/{page_name(name)}.md (for {name}.rs)")

    print(f"{len(modules) - len(missing)} of {len(modules)} widget modules have a page")
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main())
