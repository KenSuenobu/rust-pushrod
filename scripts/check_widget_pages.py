#!/usr/bin/env python3
"""Checks that every widget module has a documentation page.

Every module in `pushrod-widgets/src/` needs `pushrod-docs/docs/widgets/<name>.md`, and every
module in `pushrod-extra-widgets/src/` needs `pushrod-docs/docs/extra-widgets/<name>.md`
(`custom_paint.rs` -> `custom-paint.md`), except the modules listed in `PAGE_NAMES`, whose page
covers several widgets (`menu.rs` -> `menu-bar-and-menus.md`).  `lib.rs`, `prelude.rs`, the
shared helpers `indicator.rs` and `smooth_scroll.rs`, the string table `strings.rs`, the
`#[derive(Form)]` run time `struct_form.rs`, and the look modules `theme.rs` and `skin.rs` (which
have pages under Concepts) are not widgets.  Missing pages are listed and the exit status is 1.  Run from anywhere inside the
repository:

    python3 scripts/check_widget_pages.py
"""

import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent

# Each widget crate's source folder, and the documentation folder holding its pages.
CRATES = [
    (ROOT / "pushrod-widgets" / "src", ROOT / "pushrod-docs" / "docs" / "widgets"),
    (ROOT / "pushrod-extra-widgets" / "src", ROOT / "pushrod-docs" / "docs" / "extra-widgets"),
]

# Modules that are not widgets, so need no page.
NOT_WIDGETS = (
    "lib",
    "prelude",
    "indicator",
    "smooth_scroll",
    "strings",
    "struct_form",
    "theme",
    "skin",
)

# Modules whose page is not named after the module: the page documents several widgets.
PAGE_NAMES = {"menu": "menu-bar-and-menus"}


def page_name(module):
    """Returns the name of the page that documents a module, without the extension.

    Args:
        module: The module name, the file name without `.rs`.

    Returns:
        The page name, without `.md`.
    """
    return PAGE_NAMES.get(module, module.replace("_", "-"))


def missing_pages(modules_dir, pages_dir):
    """Lists the widget modules in one crate that have no page.

    Args:
        modules_dir: The crate's `src` folder.
        pages_dir: The documentation folder that holds the crate's widget pages.

    Returns:
        A tuple `(modules, missing)`: every widget module name, and the names without a page.
    """
    modules = sorted(p.stem for p in modules_dir.glob("*.rs") if p.stem not in NOT_WIDGETS)
    missing = [name for name in modules if not (pages_dir / f"{page_name(name)}.md").exists()]
    return modules, missing


def main():
    """Reports each widget module without a page; returns the process exit status."""
    total = 0
    absent = 0

    for modules_dir, pages_dir in CRATES:
        modules, missing = missing_pages(modules_dir, pages_dir)
        pages = pages_dir.relative_to(ROOT).as_posix()

        for name in missing:
            print(f"missing page: {pages}/{page_name(name)}.md (for {name}.rs)")

        total += len(modules)
        absent += len(missing)

    print(f"{total - absent} of {total} widget modules have a page")
    return 1 if absent else 0


if __name__ == "__main__":
    sys.exit(main())
